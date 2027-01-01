//! The tray icon, its menu and the low battery notice.

use super::copy_wide;
use super::engine::{Hook, Status};
use numpad_core::mapping::{Config, SLOTS, SlotKind};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForSystem, GetSystemMetricsForDpi};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR};

pub const MSG_TRAY: u32 = WM_APP + 3;

#[derive(Clone, Copy, PartialEq)]
enum Face {
    // The numbers are resource ids in assets/app.rc.
    Idle = 11,
    Active = 12,
    FnLock = 13,
    Paused = 14,
}

pub enum Pick {
    Open,
    FnLock,
    Pause,
    Exit,
}

pub struct Tray {
    window: HWND,
    face: Option<Face>,
    icon: HICON,
    tip: String,
}

fn battery_text(s: &Status) -> Option<String> {
    s.battery.map(|b| format!("{}%{}", b.percent, if b.charging { " charging" } else { "" }))
}

impl Tray {
    pub fn new(window: HWND) -> Tray {
        Tray { window, face: None, icon: HICON::default(), tip: String::new() }
    }

    fn data(&self) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: self.window, uID: 1, ..Default::default() }
    }

    /// Explorer restarted, so the icon has to be added again.
    pub fn forget(&mut self) {
        self.face = None;
        self.tip.clear();
    }

    pub fn update(&mut self, s: &Status, state: &str) {
        let face = match s.hook {
            _ if s.link.is_none() => Face::Idle,
            _ if s.paused => Face::Paused,
            Hook::Failed => Face::Paused,
            _ if s.fn_lock => Face::FnLock,
            _ => Face::Active,
        };
        let mut tip = format!("magic-numpad-keys: {state}");
        if let Some(b) = battery_text(s) {
            tip.push_str(&format!(" | battery {b}"));
        }
        if self.face == Some(face) && self.tip == tip {
            return;
        }
        let mut d = self.data();
        d.uFlags = NIF_ICON | NIF_TIP | NIF_SHOWTIP | NIF_MESSAGE;
        d.uCallbackMessage = MSG_TRAY;
        let old = self.icon;
        if self.face != Some(face) || old.is_invalid() {
            self.icon = load_icon(face).unwrap_or_default();
        }
        d.hIcon = self.icon;
        copy_wide(&mut d.szTip, &tip);
        unsafe {
            // Adding fails while Explorer is still starting. It says when it is ready.
            let shown = if self.face.is_none() {
                let _ = Shell_NotifyIconW(NIM_DELETE, &self.data()); // left behind by a crash
                let added = Shell_NotifyIconW(NIM_ADD, &d).as_bool();
                d.Anonymous.uVersion = NOTIFYICON_VERSION_4;
                let _ = Shell_NotifyIconW(NIM_SETVERSION, &d);
                added
            } else {
                Shell_NotifyIconW(NIM_MODIFY, &d).as_bool()
            };
            if old != self.icon && !old.is_invalid() {
                let _ = DestroyIcon(old);
            }
            self.face = shown.then_some(face);
        }
        self.tip = tip;
    }

    /// False when there was no icon to show it on.
    pub fn warn_battery(&self, percent: u8) -> bool {
        let mut d = self.data();
        d.uFlags = NIF_INFO;
        d.dwInfoFlags = NIIF_NONE | NIIF_RESPECT_QUIET_TIME;
        copy_wide(&mut d.szInfoTitle, "Magic Keyboard battery low");
        copy_wide(&mut d.szInfo, &format!("Battery is at {percent}%. Connect the Lightning cable to charge it."));
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &d) }.as_bool()
    }

    pub fn remove(&mut self) {
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &self.data());
            if !self.icon.is_invalid() {
                let _ = DestroyIcon(std::mem::take(&mut self.icon));
            }
        }
        self.face = None;
    }
}

// Ready-made pictures, so the helper can sit in the tray without loading Direct2D.
fn load_icon(face: Face) -> windows::core::Result<HICON> {
    unsafe {
        let size = GetSystemMetricsForDpi(SM_CXSMICON, GetDpiForSystem());
        let module = GetModuleHandleW(None)?.into();
        let h = LoadImageW(Some(module), PCWSTR(face as usize as _), IMAGE_ICON, size, size, LR_DEFAULTCOLOR)?;
        Ok(HICON(h.0))
    }
}

/// The lines in the menu that say what the F13-F19 keys do now.
pub fn summary(config: &Config) -> Vec<String> {
    let on: Vec<String> = SLOTS
        .iter()
        .enumerate()
        .filter(|(_, s)| s.kind == SlotKind::Extra)
        .filter_map(|(i, s)| Some(format!("{} {}", s.id.to_uppercase(), config.active(i)?.name())))
        .collect();
    on.chunks(if on.len() > 4 { on.len().div_ceil(2) } else { 4 }).map(|c| c.join(", ")).collect()
}

/// Opens the menu at the pointer and waits for a choice.
pub fn menu(window: HWND, s: &Status, state: &str, config: &Config) -> Option<Pick> {
    unsafe {
        let m = CreatePopupMenu().ok()?;
        let add = |flags: MENU_ITEM_FLAGS, id: usize, text: &str| {
            let _ = AppendMenuW(m, flags, id, &HSTRING::from(text));
        };
        let line = || {
            let _ = AppendMenuW(m, MF_SEPARATOR, 0, PCWSTR::null());
        };
        let check = |on: bool| if on { MF_CHECKED } else { MF_UNCHECKED };
        let usable = s.link.is_some() && !s.paused;
        add(MF_GRAYED, 0, &format!("A1843: {state}{}", battery_text(s).map(|b| format!(", battery {b}")).unwrap_or_default()));
        line();
        add(MF_STRING, 1, "Open");
        add(check(s.fn_lock) | if usable { MF_ENABLED } else { MF_GRAYED }, 2, "Function Lock (F7-F12 as media keys)");
        add(check(s.paused), 3, "Pause helper");
        line();
        let lines = summary(config);
        for l in &lines {
            add(MF_GRAYED, 0, l);
        }
        if !lines.is_empty() {
            line();
        }
        add(MF_STRING, 4, "Exit");
        let _ = SetMenuDefaultItem(m, 1, 0);
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        // Without this the menu stays open when you click somewhere else.
        let _ = SetForegroundWindow(window);
        let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN;
        let picked = TrackPopupMenuEx(m, flags.0, p.x, p.y, window, None);
        let _ = PostMessageW(Some(window), WM_NULL, Default::default(), Default::default());
        let _ = DestroyMenu(m);
        match picked.0 {
            1 => Some(Pick::Open),
            2 => Some(Pick::FnLock),
            3 => Some(Pick::Pause),
            4 => Some(Pick::Exit),
            _ => None,
        }
    }
}
