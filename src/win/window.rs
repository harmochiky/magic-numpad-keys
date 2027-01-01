//! The window: messages in, painting out. What a click or key means is decided in ui.rs.
//!
//! The app state is borrowed while a message is handled. Anything that can send messages back to
//! this window (menus, focus, showing and hiding) waits in `effects` until the borrow is over.

use super::a11y::{self, Actions, Ready};
use super::engine::{self, Handed, Handle};
use super::gfx::{Gfx, Rect};
use super::scene::{Id, palette};
use super::tray::{self, Pick, Tray};
use super::ui::{App, Effect, Entry};
use super::wide;
use numpad_core::battery::LowBattery;
use numpad_core::settings::Settings;
use numpad_core::{holds, keys};
use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::atomic::Ordering::Relaxed;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::RemoteDesktop::{NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification};
use windows::Win32::UI::Controls::{EM_SETCUEBANNER, SetWindowTheme, WM_MOUSELEAVE};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Input::Pointer::{GetPointerInfo, POINTER_INFO};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Error, HSTRING, PCWSTR, Result, w};

pub const CLASS: PCWSTR = w!("MagicNumpadKeysWindow");
/// From a second copy that was started: come to the front.
pub const MSG_SHOW: u32 = WM_APP + 5;
/// To itself: leave the taskbar after Windows minimised the window.
const MSG_HIDE: u32 = WM_APP + 6;

const SIZE: (f32, f32) = (1000.0, 640.0);
const TITLE_H: f32 = 36.0;
const STALE_TIMER: usize = 1;
const EDIT_ID: usize = 100;

// Not in the windows crate.
const EM_SETSEL: u32 = 0xB1;
const EM_LIMITTEXT: u32 = 0xC5;
const NIN_KEYSELECT: u32 = WM_USER + 1;

/// How to start. Everything but the default is for development builds.
#[derive(Clone, Default)]
pub struct Options {
    pub dev: bool,
    pub show: bool,
    /// Act as if the window has focus, for pictures taken without taking it from the user.
    pub as_focused: bool,
    pub scale: Option<f32>,
    pub pos: Option<(i32, i32)>,
}

struct Win {
    app: App,
    /// Only there while the window is open. In the tray it would cost memory for nothing.
    gfx: Option<Gfx>,
    hwnd: HWND,
    edit: HWND,
    edit_font: HFONT,
    edit_brush: HBRUSH,
    edit_at: Option<RECT>,
    tray: Tray,
    engine: Handle,
    low: LowBattery,
    options: Options,
    file: PathBuf,
    saved: String,
    taskbar_created: u32,
    tracking: bool,
    timer: bool,
    touch: Vec<Touch>,
    reader: Option<accesskit_windows::Adapter>,
    /// News for the screen reader. Telling it can call back into the window, so it waits as well.
    news: Vec<accesskit_windows::QueuedEvents>,
}

/// A finger or pen on the screen.
struct Touch {
    id: u32,
    start: (f32, f32),
    last: (f32, f32),
    scrolling: bool,
    on_key: bool,
}

thread_local! {
    static WIN: RefCell<Option<Win>> = const { RefCell::new(None) };
}

fn with_win<R>(f: impl FnOnce(&mut Win) -> R) -> Option<R> {
    WIN.with(|w| w.try_borrow_mut().ok()?.as_mut().map(f))
}

fn lo(v: isize) -> i32 {
    i32::from(v as i16)
}
fn hi(v: isize) -> i32 {
    i32::from((v >> 16) as i16)
}

/// Runs the app until the user exits it.
pub fn run(settings: Settings, file: PathBuf, options: Options) -> Result<()> {
    unsafe {
        let module: HINSTANCE = GetModuleHandleW(None)?.into();
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(window_proc),
            hInstance: module,
            hIcon: LoadIconW(Some(module), PCWSTR(1 as _)).unwrap_or_default(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: CLASS,
            ..Default::default()
        };
        RegisterClassExW(&wc);
        let style = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
        let extra = if options.as_focused { WS_EX_NOACTIVATE } else { WINDOW_EX_STYLE(0) };
        let hwnd = CreateWindowExW(extra, CLASS, title(options.dev), style, 0, 0, 0, 0, None, None, Some(module), None)?;
        let edit_style = WS_CHILD | WINDOW_STYLE(ES_AUTOHSCROLL as u32);
        let id = Some(HMENU(EDIT_ID as _));
        let edit =
            CreateWindowExW(WINDOW_EX_STYLE(0), w!("EDIT"), None, edit_style, 0, 0, 0, 0, Some(hwnd), id, Some(module), None)?;
        let _ = SetWindowTheme(edit, w!(""), w!(""));
        SendMessageW(edit, EM_SETCUEBANNER, Some(WPARAM(1)), Some(LPARAM(w!("Search keys or actions").as_ptr() as _)));
        SendMessageW(edit, EM_LIMITTEXT, Some(WPARAM(60)), None);

        // The window never changes size, so the system menu shouldn't offer it.
        let menu = GetSystemMenu(hwnd, false);
        for c in [SC_SIZE, SC_MAXIMIZE] {
            let _ = DeleteMenu(menu, c, MF_BYCOMMAND);
        }
        let _ = DwmExtendFrameIntoClientArea(
            hwnd,
            &windows::Win32::UI::Controls::MARGINS { cyBottomHeight: 1, ..Default::default() },
        );
        let corners = DWMWCP_ROUND;
        let _ =
            DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &corners as *const _ as _, size_of_val(&corners) as u32);
        let _ = WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);

        let engine = engine::start(hwnd, settings.config.clone(), settings.fn_lock_at_start(), !options.dev)
            .ok_or_else(|| Error::new(E_FAIL, "The part that listens to the keyboard did not start."))?;
        let show = options.show || !settings.start_minimized;
        let saved = settings.to_text();
        let win = Win {
            app: App::new(settings, options.dev),
            gfx: None,
            hwnd,
            edit,
            edit_font: HFONT::default(),
            edit_brush: CreateSolidBrush(COLORREF(0xFFFFFF)),
            edit_at: None,
            tray: Tray::new(hwnd),
            engine,
            low: LowBattery::default(),
            options,
            file,
            saved,
            taskbar_created: RegisterWindowMessageW(w!("TaskbarCreated")),
            tracking: false,
            timer: false,
            touch: Vec::new(),
            reader: None,
            news: Vec::new(),
        };
        WIN.with(|w| *w.borrow_mut() = Some(win));
        let _ = SetWindowPos(hwnd, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        with_win(Win::status_changed);
        run_effects();
        if show {
            open();
        }

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            if msg.hwnd == edit {
                if edit_key(&msg) {
                    continue;
                }
                let _ = TranslateMessage(&msg);
            }
            DispatchMessageW(&msg);
        }
        Ok(())
    }
}

/// Keys that leave the search field. True when the field should not get them.
fn edit_key(msg: &MSG) -> bool {
    if msg.message != WM_KEYDOWN {
        return false;
    }
    let done = with_win(|w| {
        match VIRTUAL_KEY(msg.wParam.0 as u16) {
            VK_TAB => w.app.tab_to_next(engine::is_down(0x10)),
            VK_RETURN => {}
            VK_ESCAPE if w.app.query.is_empty() => w.app.effects.push(Effect::FocusWindow),
            VK_ESCAPE => {
                w.app.set_query(String::new());
                w.app.effects.push(Effect::SetSearch(String::new()));
            }
            _ => return false,
        }
        w.update();
        true
    });
    run_effects();
    done.unwrap_or(false)
}

// ---- Showing, hiding and placing ----

fn dpi_scale(hwnd: HWND) -> f32 {
    unsafe { GetDpiForWindow(hwnd).max(96) as f32 / 96.0 }
}

fn monitor(at: HMONITOR) -> RECT {
    let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = unsafe { GetMonitorInfoW(at, &mut m) };
    m.rcWork
}

/// The fixed size at a scale, or smaller when the work area has less room.
fn size_in(work: &RECT, s: f32) -> (i32, i32) {
    (((SIZE.0 * s).round() as i32).min(work.right - work.left), ((SIZE.1 * s).round() as i32).min(work.bottom - work.top))
}

/// The window came to a screen with another scale. Windows says where it belongs. Moving it further
/// into the screen would pull it away from the pointer in the middle of a drag.
fn rescale(hwnd: HWND, to: &RECT, forced: Option<f32>) {
    unsafe {
        let work = monitor(MonitorFromRect(to, MONITOR_DEFAULTTONEAREST));
        let (w, h) = size_in(&work, forced.unwrap_or_else(|| dpi_scale(hwnd)));
        let _ = SetWindowPos(hwnd, None, to.left, to.top, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

/// Puts the window on screen, all of it inside the work area.
fn place(hwnd: HWND, at: Option<(i32, i32)>, forced: Option<f32>) {
    unsafe {
        let mut now = RECT::default();
        let _ = GetWindowRect(hwnd, &mut now);
        let point = at.map_or(POINT { x: now.left, y: now.top }, |(x, y)| POINT { x, y });
        // Look a little inside the window, so a corner just off the edge still finds its screen.
        let m = MonitorFromPoint(POINT { x: point.x + 40, y: point.y + 20 }, MONITOR_DEFAULTTONEAREST);
        let work = monitor(m);
        // Move first: the scale belongs to the screen the window is on.
        let _ = SetWindowPos(hwnd, None, point.x, point.y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        let s = forced.unwrap_or_else(|| dpi_scale(hwnd));
        let (w, h) = size_in(&work, s);
        let (x, y) = match at {
            Some(_) => (point.x.min(work.right - w).max(work.left), point.y.min(work.bottom - h).max(work.top)),
            None => ((work.left + work.right - w) / 2, (work.top + work.bottom - h) / 2),
        };
        let _ = SetWindowPos(hwnd, None, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

fn open() {
    let Some((hwnd, at, options, visible)) =
        with_win(|w| (w.hwnd, w.options.pos.or(w.app.settings.window_pos), w.options.clone(), w.app.visible))
    else {
        return;
    };
    unsafe {
        if !visible {
            place(hwnd, at, options.scale);
            let ready = with_win(|w| {
                match Gfx::new() {
                    Ok(g) => w.gfx = Some(g),
                    Err(e) => {
                        w.app.effects.push(Effect::Warn(format!("Windows could not start drawing. {}", e.message())));
                        return false;
                    }
                }
                if w.reader.is_none() {
                    let actions = Actions(hwnd.0 as isize);
                    w.reader = Some(accesskit_windows::Adapter::new(accesskit_windows::HWND(hwnd.0), false, actions));
                }
                w.app.visible = true;
                w.app.active = options.as_focused;
                w.resized();
                true
            });
            if ready != Some(true) {
                run_effects();
                return;
            }
        }
        if options.as_focused {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        } else {
            let _ = ShowWindow(hwnd, if IsIconic(hwnd).as_bool() { SW_RESTORE } else { SW_SHOW });
            let _ = SetForegroundWindow(hwnd);
        }
        with_win(Win::update);
    }
    run_effects();
}

fn hide() {
    let Some(hwnd) = with_win(|w| {
        w.remember_place();
        w.app.set_active(false);
        w.app.visible = false;
        w.update();
        w.gfx = None;
        w.app.scene = Default::default();
        w.hwnd
    }) else {
        return;
    };
    unsafe {
        let _ = ShowWindow(hwnd, SW_HIDE);
        if IsIconic(hwnd).as_bool() {
            // Leave the minimised state too, or the next open would start from it.
            let _ = SetWindowPlacement(hwnd, &WINDOWPLACEMENT { showCmd: SW_HIDE.0 as u32, ..placement(hwnd) });
        }
    }
    run_effects();
}

fn placement(hwnd: HWND) -> WINDOWPLACEMENT {
    let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    let _ = unsafe { GetWindowPlacement(hwnd, &mut p) };
    p
}

fn exit() {
    if let Some(hwnd) = with_win(|w| {
        w.remember_place();
        w.save();
        w.hwnd
    }) {
        let _ = unsafe { DestroyWindow(hwnd) };
    }
}

// ---- Effects ----

fn run_effects() {
    tell_reader();
    while let Some(e) = with_win(|w| if w.app.effects.is_empty() { None } else { Some(w.app.effects.remove(0)) }).flatten() {
        let Some((hwnd, edit)) = with_win(|w| (w.hwnd, w.edit)) else { return };
        unsafe {
            match e {
                Effect::Menu(id, at, list) => {
                    if let Some(v) = popup(hwnd, at, &list) {
                        with_win(|w| w.app.choose(id, v));
                    }
                    with_win(|w| {
                        w.app.hot = None;
                        w.update();
                    });
                }
                Effect::FocusSearch => {
                    let _ = SetFocus(Some(edit));
                    SendMessageW(edit, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
                }
                Effect::FocusWindow => {
                    if GetFocus() == edit {
                        let _ = SetFocus(Some(hwnd));
                    }
                }
                Effect::SetSearch(t) => {
                    let _ = SetWindowTextW(edit, &HSTRING::from(t));
                }
                Effect::Save => {
                    with_win(Win::save);
                }
                Effect::Hide => hide(),
                Effect::Close => {
                    if with_win(|w| w.app.settings.close_to_tray).unwrap_or(false) {
                        hide();
                    } else {
                        exit();
                        return;
                    }
                }
                Effect::Warn(t) => {
                    MessageBoxW(Some(hwnd), &HSTRING::from(t), w!("Magic Keyboard"), MB_OK | MB_ICONWARNING);
                }
            }
        }
        tell_reader();
    }
}

fn tell_reader() {
    for n in with_win(|w| std::mem::take(&mut w.news)).unwrap_or_default() {
        n.raise();
    }
}

fn popup(hwnd: HWND, at: Rect, list: &[Entry]) -> Option<u16> {
    let s = with_win(|w| w.app.pixel)?;
    unsafe {
        let m = CreatePopupMenu().ok()?;
        for e in list {
            if e.line {
                let _ = AppendMenuW(m, MF_SEPARATOR, 0, PCWSTR::null());
            }
            // 0 means that nothing was picked, so values start at 1.
            let id = usize::from(e.value) + 1;
            let _ = AppendMenuW(m, MF_STRING, id, &HSTRING::from(e.text.as_str()));
            if e.checked {
                let id = id as u32;
                let _ = CheckMenuRadioItem(m, id, id, id, MF_BYCOMMAND.0);
            }
        }
        let mut p = [
            POINT { x: (at.x * s).round() as i32, y: (at.y * s).round() as i32 },
            POINT { x: (at.right() * s).round() as i32, y: (at.bottom() * s).round() as i32 + 1 },
        ];
        MapWindowPoints(Some(hwnd), None, &mut p);
        let keep = RECT { left: p[0].x, top: p[0].y, right: p[1].x, bottom: p[1].y };
        let params = TPMPARAMS { cbSize: size_of::<TPMPARAMS>() as u32, rcExclude: keep };
        let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_LEFTALIGN | TPM_TOPALIGN | TPM_VERTICAL;
        let picked = TrackPopupMenuEx(m, flags.0, p[0].x, p[1].y, hwnd, Some(&params)).0;
        let _ = DestroyMenu(m);
        (picked > 0).then(|| (picked - 1) as u16)
    }
}

fn tray_menu() {
    let Some((hwnd, status, line, config)) =
        with_win(|w| (w.hwnd, w.app.status.clone(), w.app.status_line(), w.app.settings.config.clone()))
    else {
        return;
    };
    match tray::menu(hwnd, &status, line, &config) {
        Some(Pick::Open) => open(),
        Some(Pick::FnLock) => {
            with_win(|w| w.app.toggle_fn_lock());
            run_effects();
        }
        Some(Pick::Pause) => {
            with_win(|w| w.app.toggle_helper());
        }
        Some(Pick::Exit) => exit(),
        None => {}
    }
}

/// The separate areas that need painting. A key press changes a cap, the strip and the list, and
/// one box around all three would be most of the window. None when one box will do.
fn update_areas(hwnd: HWND) -> Option<Vec<RECT>> {
    const MOST: usize = 24;
    #[repr(C)]
    struct Data {
        head: RGNDATAHEADER,
        areas: [RECT; MOST],
    }
    unsafe {
        let mut data = Data { head: RGNDATAHEADER::default(), areas: [RECT::default(); MOST] };
        let region = CreateRectRgn(0, 0, 0, 0);
        GetUpdateRgn(hwnd, region, false);
        let got = GetRegionData(region, size_of::<Data>() as u32, Some(&mut data as *mut _ as _));
        let _ = DeleteObject(region.into());
        let n = data.head.nCount as usize;
        (got != 0 && (1..=MOST).contains(&n)).then(|| data.areas[..n].to_vec())
    }
}

impl Win {
    // ---- Keeping up ----

    /// Lays out again, and asks Windows to repaint what changed.
    fn update(&mut self) {
        engine::VIEW_ACTIVE.store(self.app.keyboard_on(), Relaxed);
        self.watch_holds();
        if !self.app.visible {
            return;
        }
        let Some(gfx) = &mut self.gfx else { return };
        let old = self.app.rebuild(gfx);
        let s = self.app.pixel;
        let hwnd = self.hwnd;
        self.app.scene.changes(&old, |r| {
            if !r.is_empty() {
                // Selection borders reach a little outside their item.
                let r = r.inset(-2.0, -2.0);
                let px = RECT {
                    left: (r.x * s).floor() as i32,
                    top: (r.y * s).floor() as i32,
                    right: (r.right() * s).ceil() as i32,
                    bottom: (r.bottom() * s).ceil() as i32,
                };
                let _ = unsafe { InvalidateRect(Some(hwnd), Some(&px), false) };
            }
        });
        self.place_edit();
        if let Some(r) = &mut self.reader {
            let app = &self.app;
            self.news.extend(r.update_if_active(|| a11y::tree(app)));
        }
    }

    /// A slow timer checks that held keys are still down. It only runs while there are any.
    fn watch_holds(&mut self) {
        let want = self.app.holds.has_keyboard();
        if want != self.timer {
            self.timer = want;
            unsafe {
                if want {
                    SetTimer(Some(self.hwnd), STALE_TIMER, 250, None);
                } else {
                    let _ = KillTimer(Some(self.hwnd), STALE_TIMER);
                }
            }
        }
    }

    fn place_edit(&mut self) {
        let s = self.app.pixel;
        let at = self.app.scene.search.map(|r| RECT {
            left: (r.x * s).round() as i32,
            top: (r.y * s).round() as i32,
            right: (r.right() * s).round() as i32,
            bottom: (r.bottom() * s).round() as i32,
        });
        if at == self.edit_at {
            return;
        }
        self.edit_at = at;
        unsafe {
            let _ = match at {
                Some(r) => {
                    let (w, h) = (r.right - r.left, r.bottom - r.top);
                    SetWindowPos(self.edit, None, r.left, r.top, w, h, SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW)
                }
                None => ShowWindow(self.edit, SW_HIDE).ok(),
            };
        }
    }

    /// Takes over the size and scale Windows gave the window.
    fn resized(&mut self) {
        let mut c = RECT::default();
        let _ = unsafe { GetClientRect(self.hwnd, &mut c) };
        if c.right <= 0 || c.bottom <= 0 {
            return;
        }
        let s = self.options.scale.unwrap_or_else(|| dpi_scale(self.hwnd));
        let Some(gfx) = &mut self.gfx else { return };
        gfx.set_scale(s);
        if s != self.app.pixel || self.edit_font.is_invalid() {
            self.app.pixel = s;
            let mut font = LOGFONTW {
                lfHeight: -(12.0 * s).round() as i32,
                lfWeight: 400,
                lfQuality: ANTIALIASED_QUALITY,
                ..Default::default()
            };
            super::copy_wide(&mut font.lfFaceName, &gfx.ui_family().to_string());
            unsafe {
                let new = CreateFontIndirectW(&font);
                SendMessageW(self.edit, WM_SETFONT, Some(WPARAM(new.0 as usize)), Some(LPARAM(1)));
                let _ = DeleteObject(self.edit_font.into());
                self.edit_font = new;
            }
        }
        self.app.size = (c.right as f32 / s, c.bottom as f32 / s);
        self.edit_at = None;
        self.app.scene = Default::default();
        self.update();
        let _ = unsafe { InvalidateRect(Some(self.hwnd), None, false) };
    }

    fn remember_place(&mut self) {
        let mut r = RECT::default();
        unsafe {
            if self.app.visible && !IsIconic(self.hwnd).as_bool() && GetWindowRect(self.hwnd, &mut r).is_ok() {
                self.app.settings.window_pos = Some((r.left, r.top));
                self.save();
            }
        }
    }

    /// Writes the settings, if they changed. A new file replaces the old one in one step.
    fn save(&mut self) {
        let text = self.app.settings.to_text();
        if text == self.saved {
            return;
        }
        let new = self.file.with_extension("ini.new");
        if std::fs::write(&new, &text).and_then(|()| std::fs::rename(&new, &self.file)).is_err() {
            let _ = std::fs::remove_file(&new);
            if self.app.visible {
                self.app.effects.push(Effect::Warn(format!("Could not save the settings to {}.", self.file.display())));
            }
        }
        self.saved = text; // on failure too, so the same change isn't reported twice
    }

    fn status_changed(&mut self) {
        self.app.set_status(engine::status());
        // The icon first: the battery notice hangs off it.
        self.tray.update(&self.app.status, self.app.status_line());
        let (s, set) = (&self.app.status, &self.app.settings);
        if s.link.is_none() || !set.battery_alert {
            self.low.reset();
        } else if self.low.should_warn(s.battery, set.battery_threshold)
            && !s.battery.is_some_and(|b| self.tray.warn_battery(b.percent))
        {
            self.low.reset(); // not shown, so try again next time
        }
        self.update();
    }

    fn paint(&mut self) {
        unsafe {
            let areas = update_areas(self.hwnd);
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(self.hwnd, &mut ps);
            if self.app.visible && ps.rcPaint.right > ps.rcPaint.left {
                let scene = &self.app.scene;
                if let Some(gfx) = &mut self.gfx {
                    let _ = gfx.frame(self.hwnd, dc, areas.as_deref().unwrap_or(&[ps.rcPaint]), |g, dirty| scene.paint(g, dirty));
                }
            }
            let _ = EndPaint(self.hwnd, &ps);
        }
    }

    // ---- Input ----

    fn at(&self, l: LPARAM) -> (f32, f32) {
        (lo(l.0) as f32 / self.app.pixel, hi(l.0) as f32 / self.app.pixel)
    }
    fn at_screen(&self, l: LPARAM) -> (f32, f32) {
        let mut p = POINT { x: lo(l.0), y: hi(l.0) };
        let _ = unsafe { ScreenToClient(self.hwnd, &mut p) };
        (p.x as f32 / self.app.pixel, p.y as f32 / self.app.pixel)
    }

    fn track_leave(&mut self, flags: TRACKMOUSEEVENT_FLAGS) {
        if !self.tracking {
            self.tracking = true;
            let mut t = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: flags,
                hwndTrack: self.hwnd,
                dwHoverTime: 0,
            };
            let _ = unsafe { TrackMouseEvent(&mut t) };
        }
    }

    fn mouse_move(&mut self, x: f32, y: f32) {
        let (hot, scroll) = (self.app.hot, self.app.scroll);
        self.app.mouse_move(x, y);
        if hot != self.app.hot || scroll != self.app.scroll {
            self.update();
        }
    }

    fn key(&mut self, w: WPARAM, l: LPARAM, down: bool) {
        let vk = w.0 as u32 & 0xFF;
        let scan = (l.0 >> 16 & 0xFF) as u32;
        let extended = l.0 >> 24 & 1 != 0;
        if unsafe { GetMessageExtraInfo() }.0 as usize == engine::SENT_BY_US {
            return;
        }
        // The position on the board names a held key. The Windows code can change while it is down,
        // when Num Lock or shift changes.
        let code = if scan == 0 { BY_VK | vk } else { scan | u32::from(extended) << 8 };
        if !down {
            self.app.holds.key_up(code, vk);
            return;
        }
        let repeat = l.0 >> 30 & 1 != 0;
        if !repeat {
            self.app.key_down(code, vk, keys::from_windows(vk, scan as u8, extended), false);
        }
        let chord = [0x11, 0x12, 0x5B, 0x5C].into_iter().any(engine::is_down);
        if !chord && (!repeat || matches!(vk, 0x25..=0x28)) {
            self.app.navigate(vk, engine::is_down(0x10));
        }
    }

    fn swallowed(&mut self, k: Handed) {
        if engine::OVERFLOW.swap(false, Relaxed) {
            self.app.holds.clear();
        }
        let code = BY_VK | k.vk;
        if k.down {
            self.app.key_down(code, k.vk, keys::from_hook(k.vk), true);
        } else {
            self.app.holds.key_up(code, k.vk);
        }
    }

    // ---- Touch and pen ----

    fn touch_down(&mut self, id: u32, x: f32, y: f32) {
        let key = self.app.key_at(x, y);
        self.app.focus_shown = false;
        if self.app.searching {
            self.app.effects.push(Effect::FocusWindow);
        }
        if let Some(k) = key {
            self.app.select(k);
            if self.app.screen_on() && !self.app.settings.latch {
                self.app.holds.pointer_down(id, k);
            }
        }
        self.touch.push(Touch { id, start: (x, y), last: (x, y), scrolling: false, on_key: key.is_some() });
    }
    fn touch_move(&mut self, id: u32, x: f32, y: f32) {
        let Some(t) = self.touch.iter_mut().find(|t| t.id == id) else { return };
        // A finger always wobbles a bit. Only a clear drag scrolls.
        let far = (x - t.start.0).abs().max((y - t.start.1).abs());
        if !t.scrolling && far > if t.on_key { 16.0 } else { 8.0 } {
            t.scrolling = true;
        }
        if t.scrolling {
            let (dx, dy) = (t.last.0 - x, t.last.1 - y);
            t.last = (x, y);
            let start = t.start;
            if self.app.scroll_at(start.0, start.1, dx, dy) {
                self.app.holds.pointer_up(id);
            }
        }
    }
    fn touch_up(&mut self, id: u32, cancelled: bool) {
        self.app.holds.pointer_up(id);
        let Some(i) = self.touch.iter().position(|t| t.id == id) else { return };
        let t = self.touch.remove(i);
        if t.scrolling || cancelled {
            return;
        }
        let (x, y) = t.start;
        match self.app.key_at(x, y).filter(|_| t.on_key) {
            Some(k) if self.app.settings.latch && self.app.screen_on() => self.app.holds.toggle_latch(k),
            Some(_) => {}
            None if !t.on_key => {
                self.app.mouse_down(x, y);
                self.app.mouse_up(x, y);
            }
            None => {}
        }
        self.app.hot = None;
    }

    // ---- Messages ----

    fn message(&mut self, msg: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        const DONE: Option<LRESULT> = Some(LRESULT(0));
        if msg == self.taskbar_created && msg != 0 {
            self.tray.forget();
            self.status_changed();
            return DONE;
        }
        match msg {
            WM_PAINT => self.paint(),
            WM_SIZE => {
                if w.0 == SIZE_MINIMIZED as usize {
                    super::post(self.hwnd.0 as isize, MSG_HIDE, 0, 0);
                } else if self.app.visible {
                    self.resized();
                }
            }
            WM_ACTIVATE => {
                let on = w.0 & 0xFFFF != 0 || self.options.as_focused;
                if on != self.app.active {
                    self.app.set_active(on);
                    self.touch.clear();
                    self.update();
                }
                return None;
            }
            WM_WTSSESSION_CHANGE => {
                // Keys let go on the lock screen never reach the hook. Back at the desktop, let go of
                // what the helper still holds. While locked that would go nowhere.
                if matches!(w.0 as u32, WTS_SESSION_UNLOCK | WTS_CONSOLE_CONNECT | WTS_REMOTE_CONNECT) {
                    engine::release_keys();
                }
                self.app.holds.clear();
                self.update();
            }
            WM_EXITSIZEMOVE => {
                self.remember_place();
                return None;
            }

            // ---- Title bar ----
            WM_NCHITTEST => {
                let (x, y) = self.at_screen(l);
                let hit = self.app.scene.hit(x, y).and_then(|i| i.id);
                let code = match hit {
                    Some(Id::Minimize) => HTMINBUTTON,
                    Some(Id::Close) => HTCLOSE,
                    _ if (0.0..TITLE_H).contains(&y) => HTCAPTION,
                    _ => HTCLIENT,
                };
                return Some(LRESULT(code as isize));
            }
            WM_NCMOUSEMOVE => {
                self.track_leave(TME_LEAVE | TME_NONCLIENT);
                let (x, y) = self.at_screen(l);
                self.mouse_move(x, y);
                return None;
            }
            WM_NCLBUTTONDOWN if matches!(w.0 as u32, HTMINBUTTON | HTCLOSE) => {
                self.app.down = Some(if w.0 as u32 == HTCLOSE { Id::Close } else { Id::Minimize });
                self.update();
            }
            WM_NCLBUTTONUP if matches!(w.0 as u32, HTMINBUTTON | HTCLOSE) => {
                let (x, y) = self.at_screen(l);
                self.app.mouse_up(x, y);
                self.app.hot = None;
                self.update();
            }
            WM_NCLBUTTONUP => {
                self.app.down = None;
                self.update();
                return None;
            }
            WM_NCLBUTTONDBLCLK => {} // would maximise
            WM_NCMOUSELEAVE | WM_MOUSELEAVE => {
                self.tracking = false;
                self.app.hot = None;
                if msg == WM_NCMOUSELEAVE {
                    self.app.down = None;
                }
                self.update();
            }

            // ---- Mouse ----
            WM_MOUSEMOVE => {
                self.track_leave(TME_LEAVE);
                let (x, y) = self.at(l);
                self.mouse_move(x, y);
            }
            WM_LBUTTONDOWN => {
                let (x, y) = self.at(l);
                unsafe { SetCapture(self.hwnd) };
                self.app.mouse_move(x, y);
                self.app.mouse_down(x, y);
                self.update();
            }
            WM_LBUTTONUP => {
                let (x, y) = self.at(l);
                self.app.mouse_up(x, y);
                self.app.mouse_move(x, y);
                self.update();
                // After the click is handled. Letting go first would cancel it.
                let _ = unsafe { ReleaseCapture() };
            }
            WM_CAPTURECHANGED | WM_CANCELMODE => {
                self.app.mouse_cancel();
                self.update();
                return None;
            }
            WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
                let (x, y) = self.at_screen(l);
                let step = hi(w.0 as isize) as f32 / 120.0;
                if msg == WM_MOUSEHWHEEL {
                    self.app.scroll_at(x, y, step * 60.0, 0.0);
                } else if w.0 & MK_CONTROL_BIT != 0 {
                    if self.app.scene.board.view.contains(x, y) && step != 0.0 {
                        self.app.zoom_by(step > 0.0);
                    }
                } else {
                    self.app.scroll_at(x, y, 0.0, -step * 60.0);
                }
                self.app.mouse_move(x, y);
                self.update();
            }

            // ---- Touch and pen ----
            WM_POINTERDOWN | WM_POINTERUPDATE | WM_POINTERUP | WM_POINTERCAPTURECHANGED => {
                let pointer = w.0 as u32 & 0xFFFF;
                let mut info = POINTER_INFO::default();
                let kind = unsafe { GetPointerInfo(pointer, &mut info) }.map_or(PT_TOUCH, |()| info.pointerType);
                if !matches!(kind, PT_TOUCH | PT_PEN) {
                    return None;
                }
                let id = pointer + 1; // 0 is the mouse
                let (x, y) = self.at_screen(l);
                match msg {
                    WM_POINTERDOWN => self.touch_down(id, x, y),
                    WM_POINTERUPDATE => {
                        if !self.touch.iter().any(|t| t.id == id) {
                            return DONE; // a pen above the screen
                        }
                        self.touch_move(id, x, y);
                    }
                    WM_POINTERUP => self.touch_up(id, false),
                    _ => self.touch_up(id, true),
                }
                self.update();
            }

            // ---- Keys ----
            WM_KEYDOWN | WM_SYSKEYDOWN | WM_KEYUP | WM_SYSKEYUP => {
                self.key(w, l, matches!(msg, WM_KEYDOWN | WM_SYSKEYDOWN));
                self.update();
                // Alt+F4 still closes. Nothing else may open a menu: these keys are being looked at.
                if msg == WM_SYSKEYDOWN && w.0 as u16 == VK_F4.0 {
                    return None;
                }
            }
            engine::MSG_KEY => {
                self.swallowed(Handed::unpack(w.0));
                self.update();
            }
            WM_TIMER if w.0 == STALE_TIMER => {
                if self.app.holds.drop_stale(still_down) {
                    self.update();
                }
            }

            // ---- The search field ----
            WM_COMMAND if w.0 & 0xFFFF == EDIT_ID => {
                match (w.0 >> 16) as u32 {
                    EN_SETFOCUS => {
                        self.app.searching = true;
                        self.app.focus = Some(Id::Search);
                        self.app.holds.clear();
                    }
                    EN_KILLFOCUS => {
                        self.app.searching = false;
                        if self.app.focus == Some(Id::Search) {
                            self.app.focus = None;
                        }
                    }
                    EN_CHANGE => {
                        let mut text = [0u16; 64];
                        let n = unsafe { GetWindowTextW(self.edit, &mut text) };
                        self.app.set_query(String::from_utf16_lossy(&text[..n.max(0) as usize]));
                    }
                    _ => return DONE,
                }
                self.update();
            }
            WM_CTLCOLOREDIT => unsafe {
                let dc = HDC(w.0 as _);
                let c = palette::TEXT;
                SetTextColor(dc, COLORREF((c.r * 255.0) as u32 | ((c.g * 255.0) as u32) << 8 | ((c.b * 255.0) as u32) << 16));
                SetBkColor(dc, COLORREF(0xFFFFFF));
                return Some(LRESULT(self.edit_brush.0 as isize));
            },

            // ---- System ----
            engine::MSG_STATUS => self.status_changed(),
            a11y::MSG_ACTION => {
                let id = self.app.scene.items().filter(|i| i.enabled).filter_map(|i| i.id).find(|i| i.number() == w.0 as u64);
                if let Some(id) = id {
                    if l.0 == 1 {
                        self.app.focus = Some(id);
                        self.app.focus_shown = true;
                        // The search field is the one control with a focus of its own.
                        self.app.effects.push(if id == Id::Search { Effect::FocusSearch } else { Effect::FocusWindow });
                    } else if let Id::Key(k) = id {
                        self.app.select(k);
                        if self.app.screen_on() {
                            self.app.holds.toggle_latch(k);
                        }
                    } else {
                        self.app.activate(id);
                    }
                    self.update();
                }
            }
            WM_SYSCOMMAND => match w.0 as u32 & 0xFFF0 {
                SC_MINIMIZE => self.app.effects.push(Effect::Hide),
                SC_CLOSE => self.app.effects.push(Effect::Close),
                SC_MAXIMIZE | SC_SIZE | SC_KEYMENU => {}
                _ => return None,
            },
            WM_CLOSE => self.app.effects.push(Effect::Close),
            WM_ENDSESSION if w.0 != 0 => {
                self.remember_place();
                self.save();
                self.engine.stop();
            }
            WM_DESTROY => {
                self.engine.stop();
                self.tray.remove();
                unsafe { PostQuitMessage(0) };
            }
            _ => return None,
        }
        DONE
    }
}

/// Marks a hold that has no position on the board, only a Windows code.
const BY_VK: u32 = 0x1_0000;
const MK_CONTROL_BIT: usize = 8;

/// Asks Windows whether the key behind a hold is still down.
fn still_down(code: u32, vk: u32) -> bool {
    if code & BY_VK != 0 {
        return engine::is_down(vk);
    }
    let scan = if code & 0x100 != 0 { 0xE000 | code & 0xFF } else { code & 0xFF };
    let mapped = unsafe { MapVirtualKeyW(scan, MAPVK_VSC_TO_VK_EX) };
    holds::still_down(code, vk, mapped, engine::is_down)
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let done = catch_unwind(AssertUnwindSafe(|| {
        match msg {
            WM_NCCALCSIZE if w.0 != 0 => return Some(LRESULT(0)), // the whole window is ours to draw
            WM_ERASEBKGND => return Some(LRESULT(1)),
            WM_NCACTIVATE => return Some(unsafe { DefWindowProcW(hwnd, msg, w, LPARAM(-1)) }), // no classic frame
            MSG_SHOW => {
                open();
                return Some(LRESULT(0));
            }
            MSG_HIDE => {
                hide();
                return Some(LRESULT(0));
            }
            tray::MSG_TRAY => {
                match (l.0 & 0xFFFF) as u32 {
                    WM_LBUTTONDBLCLK | NIN_KEYSELECT => open(),
                    WM_CONTEXTMENU => tray_menu(),
                    _ => {}
                }
                return Some(LRESULT(0));
            }
            WM_DPICHANGED => {
                let r = unsafe { *(l.0 as *const RECT) };
                let forced = with_win(|w| w.options.scale).flatten();
                rescale(hwnd, &r, forced);
                with_win(Win::resized);
                run_effects();
                return Some(LRESULT(0));
            }
            // Of all the settings that can change, only the work area matters here.
            WM_DISPLAYCHANGE | WM_SETTINGCHANGE if msg == WM_DISPLAYCHANGE || w.0 as u32 == SPI_SETWORKAREA.0 => {
                let mut r = RECT::default();
                if with_win(|w| w.app.visible).unwrap_or(false) && unsafe { GetWindowRect(hwnd, &mut r) }.is_ok() {
                    place(hwnd, Some((r.left, r.top)), with_win(|w| w.options.scale).flatten());
                }
                return None;
            }
            WM_GETOBJECT => {
                let answer = with_win(|win| {
                    let mut ready = Ready(Some(a11y::tree(&win.app)));
                    win.reader.as_mut()?.handle_wm_getobject(
                        accesskit_windows::WPARAM(w.0),
                        accesskit_windows::LPARAM(l.0),
                        &mut ready,
                    )
                });
                // This can call back into the window, so the borrow has to be over.
                return answer.flatten().map(|a| {
                    let r: accesskit_windows::LRESULT = a.into();
                    LRESULT(r.0)
                });
            }
            WM_SETFOCUS | WM_KILLFOCUS => {
                let events = with_win(|w| w.reader.as_mut()?.update_window_focus_state(msg == WM_SETFOCUS)).flatten();
                if let Some(e) = events {
                    e.raise();
                }
                return None;
            }
            _ => {}
        }
        let r = with_win(|win| win.message(msg, w, l)).flatten();
        run_effects();
        if msg == WM_DESTROY {
            WIN.with(|w| w.try_borrow_mut().ok().and_then(|mut w| w.take()));
        }
        r
    }));
    match done {
        Ok(Some(r)) => r,
        _ => unsafe { DefWindowProcW(hwnd, msg, w, l) },
    }
}

fn title(dev: bool) -> PCWSTR {
    if dev { w!("Magic Keyboard (development)") } else { w!("Magic Keyboard") }
}

/// Finds a copy that is already running and asks it to open its window.
pub fn show_running(dev: bool) -> bool {
    unsafe {
        let Ok(other) = FindWindowW(CLASS, title(dev)) else { return false };
        let mut pid = 0;
        GetWindowThreadProcessId(other, Some(&mut pid));
        let _ = AllowSetForegroundWindow(pid);
        PostMessageW(Some(other), MSG_SHOW, WPARAM(0), LPARAM(0)).is_ok()
    }
}

pub fn message(text: &str) {
    let text = wide(text);
    unsafe { MessageBoxW(None, PCWSTR(text.as_ptr()), w!("Magic Keyboard"), MB_OK | MB_ICONINFORMATION) };
}
