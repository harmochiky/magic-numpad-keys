//! The keyboard hook, Raw Input and the mapping, on a thread of their own. Drawing happens on the
//! window's thread, so a slow repaint never holds up a key press.
//!
//! Threads talk by posted messages. The hook never takes a lock and never waits.
//!
//! Only key presses that come from the A1843 are changed. The hook is removed while the keyboard is
//! disconnected or the helper is paused. No key is ever logged or stored.

use super::device::{self, BatteryReader, Driver};
use super::{launch, post};
use numpad_core::battery::Battery;
use numpad_core::device_id::Link;
use numpad_core::mapping::{App, Config, Decision, KeyRemapper};
use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::Duration;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Input::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

/// Marks what the helper sends, so the keyboard view can tell it from a real key.
pub const SENT_BY_US: usize = 0x4D4E_4B31;

/// To the window: something in `status()` changed.
pub const MSG_STATUS: u32 = WM_APP + 1;
/// To the window: the helper swallowed a key. wParam is a packed `Handed`.
pub const MSG_KEY: u32 = WM_APP + 2;

const CMD_CONFIG: u32 = WM_APP + 20;
const CMD_FN_LOCK: u32 = WM_APP + 21;
const CMD_PAUSE: u32 = WM_APP + 22;
const CMD_REFRESH: u32 = WM_APP + 23;
const CMD_RELEASE: u32 = WM_APP + 24;
const CMD_QUIT: u32 = WM_APP + 25;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Hook {
    #[default]
    Off,
    On,
    Failed,
    /// A development build that leaves the keyboard alone.
    Disabled,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Status {
    pub link: Option<Link>,
    pub hook: Hook,
    pub paused: bool,
    pub fn_lock: bool,
    pub battery: Option<Battery>,
    pub driver: Driver,
}

/// A key the hook swallowed, for the keyboard view.
pub struct Handed {
    pub vk: u32,
    pub down: bool,
}

impl Handed {
    fn pack(&self) -> usize {
        self.vk as usize | usize::from(self.down) << 8
    }
    pub fn unpack(w: usize) -> Handed {
        Handed { vk: (w & 0xFF) as u32, down: w & 0x100 != 0 }
    }
}

static STATUS: Mutex<Option<Status>> = Mutex::new(None);
static NEXT_CONFIG: Mutex<Option<Config>> = Mutex::new(None);
static ENGINE: AtomicIsize = AtomicIsize::new(0);
static WINDOW: AtomicIsize = AtomicIsize::new(0);
/// The keyboard view is open, in front and listening.
pub static VIEW_ACTIVE: AtomicBool = AtomicBool::new(false);
/// A hand-over could not be posted. The view clears its board, because it may have missed a release.
pub static OVERFLOW: AtomicBool = AtomicBool::new(false);
/// The keyboard Raw Input heard from last was the A1843.
pub static LAST_WAS_A1843: AtomicBool = AtomicBool::new(false);
/// Raw Input heard from any keyboard since the A1843 connected. Until then the line above is a guess.
pub static HEARD_A_KEY: AtomicBool = AtomicBool::new(false);
/// Raw key events since the hook last ran. See `Engine::raw_input`.
static UNHOOKED_EVENTS: AtomicU32 = AtomicU32::new(0);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
pub fn status() -> Status {
    lock(&STATUS).clone().unwrap_or_default()
}
fn change_status(f: impl FnOnce(&mut Status)) {
    let changed = {
        let mut guard = lock(&STATUS);
        let s = guard.get_or_insert_default();
        let before = s.clone();
        f(s);
        *s != before
    };
    if changed {
        post(WINDOW.load(Relaxed), MSG_STATUS, 0, 0);
    }
}

pub fn set_config(c: Config) {
    *lock(&NEXT_CONFIG) = Some(c);
    post(ENGINE.load(Relaxed), CMD_CONFIG, 0, 0);
}
pub fn set_fn_lock(on: bool) {
    post(ENGINE.load(Relaxed), CMD_FN_LOCK, on.into(), 0);
}
pub fn set_paused(on: bool) {
    post(ENGINE.load(Relaxed), CMD_PAUSE, on.into(), 0);
}
/// Lets go of everything the helper holds down. For when releases can have gone missing.
pub fn release_keys() {
    post(ENGINE.load(Relaxed), CMD_RELEASE, 0, 0);
}
pub fn refresh() {
    post(ENGINE.load(Relaxed), CMD_REFRESH, 0, 0);
}

pub struct Handle(Option<JoinHandle<()>>);

impl Handle {
    /// Lets go of held keys, removes the hook and waits for the thread to end.
    pub fn stop(&mut self) {
        if let Some(t) = self.0.take()
            && post(ENGINE.load(Relaxed), CMD_QUIT, 0, 0)
        {
            let _ = t.join();
        }
    }
}

/// Starts the engine and waits until it can take commands. None when it could not start. With
/// `use_hook` off, nothing is changed or swallowed.
pub fn start(window: HWND, config: Config, fn_lock: bool, use_hook: bool) -> Option<Handle> {
    WINDOW.store(window.0 as isize, Relaxed);
    let (ready, wait) = channel();
    let thread = std::thread::Builder::new().name("keyboard".into()).spawn(move || run(config, fn_lock, use_hook, ready)).ok();
    wait.recv().ok()?;
    Some(Handle(thread))
}

struct Engine {
    window: HWND,
    remap: KeyRemapper,
    hook: Option<HHOOK>,
    hook_failed: bool,
    /// Raw Input tells which keyboard a key came from. Without it no key may be changed.
    listening: bool,
    use_hook: bool,
    paused: bool,
    link: Option<Link>,
    devices: Vec<isize>,
    launcher: Sender<App>,
    worker: Sender<Job>,
}

thread_local! {
    static CURRENT: RefCell<Option<Engine>> = const { RefCell::new(None) };
}

fn with_engine<R>(f: impl FnOnce(&mut Engine) -> R) -> Option<R> {
    CURRENT.with(|c| c.try_borrow_mut().ok()?.as_mut().map(f))
}

fn run(config: Config, fn_lock: bool, use_hook: bool, ready: Sender<()>) {
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
        let Ok(module) = GetModuleHandleW(None) else { return };
        let class = w!("MagicNumpadKeysEngine");
        let wc =
            WNDCLASSW { lpfnWndProc: Some(window_proc), hInstance: module.into(), lpszClassName: class, ..Default::default() };
        RegisterClassW(&wc);
        let parent = Some(HWND_MESSAGE);
        let Ok(window) = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            w!(""),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            parent,
            None,
            Some(module.into()),
            None,
        ) else {
            return;
        };
        let mut remap = KeyRemapper::new(&config);
        remap.fn_lock = fn_lock;
        let engine = Engine {
            window,
            remap,
            hook: None,
            hook_failed: false,
            listening: false,
            use_hook,
            paused: false,
            link: None,
            devices: Vec::new(),
            launcher: launch::start_worker(),
            worker: start_worker(),
        };
        CURRENT.with(|c| *c.borrow_mut() = Some(engine));
        ENGINE.store(window.0 as isize, Relaxed);
        let _ = ready.send(());
        with_engine(|e| e.find_devices(true));

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            DispatchMessageW(&msg);
        }
        ENGINE.store(0, Relaxed);
    }
}

impl Engine {
    fn find_devices(&mut self, force: bool) {
        let found = device::enumerate(RIM_TYPEKEYBOARD);
        let link = found.first().map(|f| f.link);
        let changed = link != self.link;
        if link.is_some() != self.link.is_some() {
            // Nothing updates this while the A1843 is away, so it can't stay on.
            LAST_WAS_A1843.store(link.is_some(), Relaxed);
            HEARD_A_KEY.store(false, Relaxed);
        }
        self.devices = found.iter().map(|f| f.handle).collect();
        self.link = link;
        if changed || force {
            // Key events are only asked for while the A1843 is there. This is the one Raw Input
            // registration in the process: a second one would replace it.
            let sink = if link.is_some() { RIDEV_INPUTSINK } else { RAWINPUTDEVICE_FLAGS(0) };
            self.listening = self.register(sink | RIDEV_DEVNOTIFY, self.window);
            let _ = self.worker.send(Job::Keyboard(found.into_iter().next().map(|f| f.path)));
            self.sync_hook();
        }
    }

    fn register(&self, flags: RAWINPUTDEVICE_FLAGS, target: HWND) -> bool {
        let d = RAWINPUTDEVICE { usUsagePage: 0x01, usUsage: 0x06, dwFlags: flags, hwndTarget: target };
        unsafe { RegisterRawInputDevices(&[d], size_of::<RAWINPUTDEVICE>() as u32) }.is_ok()
    }

    /// The hook is installed only while the A1843 is connected and the helper is not paused.
    fn sync_hook(&mut self) {
        let want = self.link.is_some() && !self.paused && self.use_hook;
        if want && !self.listening {
            self.unhook();
            self.hook_failed = true;
        } else if want && self.hook.is_none() {
            UNHOOKED_EVENTS.store(0, Relaxed);
            self.hook = unsafe {
                let module = GetModuleHandleW(None).ok().map(Into::into);
                SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), module, 0).ok()
            };
            self.hook_failed = self.hook.is_none();
        } else if !want {
            self.unhook();
            self.hook_failed = false;
        }
        self.publish();
    }

    fn unhook(&mut self) {
        send(&self.remap.release_all());
        if let Some(h) = self.hook.take() {
            let _ = unsafe { UnhookWindowsHookEx(h) };
        }
    }

    fn publish(&self) {
        change_status(|s| {
            s.link = self.link;
            s.paused = self.paused;
            s.fn_lock = self.remap.fn_lock;
            s.hook = match () {
                _ if !self.use_hook => Hook::Disabled,
                _ if self.hook.is_some() => Hook::On,
                _ if self.hook_failed => Hook::Failed,
                _ => Hook::Off,
            };
            if self.link.is_none() {
                s.battery = None;
                s.driver = Driver::default();
            }
        });
    }

    /// Reads which keyboard a key event came from. Only the header is read, never the key.
    fn raw_input(&mut self, input: LPARAM) {
        let mut header = RAWINPUTHEADER::default();
        let mut size = size_of::<RAWINPUTHEADER>() as u32;
        let to = Some(&mut header as *mut _ as _);
        let got = unsafe { GetRawInputData(HRAWINPUT(input.0 as _), RID_HEADER, to, &mut size, size) };
        // Input sent by software has no device handle.
        if got != size_of::<RAWINPUTHEADER>() as u32 || header.dwType != RIM_TYPEKEYBOARD.0 || header.hDevice.is_invalid() {
            return;
        }
        LAST_WAS_A1843.store(self.devices.contains(&(header.hDevice.0 as isize)), Relaxed);
        HEARD_A_KEY.store(true, Relaxed);
        // Windows drops a hook it finds too slow, and tells no one. Keys that keep arriving while
        // the hook never runs give it away. Put it back.
        if self.hook.is_some() && UNHOOKED_EVENTS.fetch_add(1, Relaxed) >= 20 {
            self.unhook();
            self.sync_hook();
        }
    }
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let handled = catch_unwind(AssertUnwindSafe(|| {
        match msg {
            WM_INPUT => {
                with_engine(|e| e.raw_input(l));
                return false; // Windows cleans up in the default handler
            }
            WM_INPUT_DEVICE_CHANGE => {
                with_engine(|e| e.find_devices(false));
            }
            CMD_CONFIG => {
                if let Some(c) = lock(&NEXT_CONFIG).take() {
                    with_engine(|e| send(&e.remap.set_config(&c)));
                }
            }
            CMD_FN_LOCK => {
                with_engine(|e| {
                    e.remap.fn_lock = w.0 != 0;
                    e.publish();
                });
            }
            CMD_PAUSE => {
                with_engine(|e| {
                    e.paused = w.0 != 0;
                    e.sync_hook();
                });
            }
            CMD_RELEASE => {
                with_engine(|e| send(&e.remap.release_all()));
            }
            CMD_REFRESH => {
                with_engine(|e| {
                    e.unhook();
                    e.find_devices(true);
                });
            }
            CMD_QUIT => {
                with_engine(|e| {
                    e.unhook();
                    e.register(RIDEV_REMOVE, HWND::default());
                });
                CURRENT.with(|c| c.borrow_mut().take()); // ends both worker threads
                unsafe { PostQuitMessage(0) };
            }
            _ => return false,
        }
        true
    }));
    if handled.unwrap_or(false) { LRESULT(0) } else { unsafe { DefWindowProcW(hwnd, msg, w, l) } }
}

unsafe extern "system" fn hook_proc(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code >= 0 {
        UNHOOKED_EVENTS.store(0, Relaxed);
        let k = unsafe { &*(l.0 as *const KBDLLHOOKSTRUCT) };
        // Skip everything software sent, so the helper never reacts to its own output.
        if !k.flags.contains(LLKHF_INJECTED) && catch_unwind(|| on_key(k, w.0 as u32)).unwrap_or(false) {
            return LRESULT(1);
        }
    }
    unsafe { CallNextHookEx(None, code, w, l) }
}

/// Returns true to swallow the key.
fn on_key(k: &KBDLLHOOKSTRUCT, msg: u32) -> bool {
    let down = matches!(msg, WM_KEYDOWN | WM_SYSKEYDOWN);
    if !down && !matches!(msg, WM_KEYUP | WM_SYSKEYUP) {
        return false;
    }
    let decision = with_engine(|e| {
        if !e.remap.is_candidate(k.vkCode) {
            return None;
        }
        let d = e.remap.on_key(k.vkCode, down, LAST_WAS_A1843.load(Relaxed), any_modifier_held(), k.time as i32);
        if let Some(app) = d.launch {
            let _ = e.launcher.send(app);
        }
        Some(d)
    });
    let Some(Some(d)) = decision else { return false };
    send(&d);
    if d.swallow && VIEW_ACTIVE.load(Relaxed) {
        let key = Handed { vk: k.vkCode, down };
        if !post(WINDOW.load(Relaxed), MSG_KEY, key.pack(), 0) {
            OVERFLOW.store(true, Relaxed);
        }
    }
    d.swallow
}

pub fn is_down(vk: u32) -> bool {
    unsafe { GetAsyncKeyState(vk as i32) as u16 & 0x8000 != 0 }
}
fn any_modifier_held() -> bool {
    [0x10, 0x11, 0x12, 0x5B, 0x5C].into_iter().any(is_down)
}

fn send(d: &Decision) {
    let keys = d.keys();
    if keys.is_empty() {
        return;
    }
    let mut inputs = [INPUT::default(); 32];
    for (i, e) in inputs.iter_mut().zip(keys) {
        let mut flags = KEYBD_EVENT_FLAGS(0);
        if e.key.extended {
            flags |= KEYEVENTF_EXTENDEDKEY;
        }
        if e.up {
            flags |= KEYEVENTF_KEYUP;
        }
        i.r#type = INPUT_KEYBOARD;
        i.Anonymous.ki =
            KEYBDINPUT { wVk: VIRTUAL_KEY(e.key.vk), wScan: e.key.scan, dwFlags: flags, time: 0, dwExtraInfo: SENT_BY_US };
    }
    unsafe { SendInput(&inputs[..keys.len()], size_of::<INPUT>() as i32) };
}

enum Job {
    /// The keyboard came, went or should be looked at again. The path is its raw input device.
    Keyboard(Option<String>),
}

const BATTERY_POLL: Duration = Duration::from_secs(120);

/// Reads the battery and the driver, which can take a while. Ends when the engine does.
fn start_worker() -> Sender<Job> {
    let (send, receive) = channel();
    let _ = std::thread::Builder::new().name("device".into()).spawn(move || device_worker(receive));
    send
}

fn device_worker(jobs: Receiver<Job>) {
    let mut battery = BatteryReader::default();
    let mut connected = false;
    let mut wait = BATTERY_POLL;
    loop {
        match jobs.recv_timeout(wait) {
            Ok(Job::Keyboard(path)) => {
                battery.forget();
                connected = path.is_some();
                if let Some(p) = path {
                    let driver = device::driver(&p);
                    change_status(|s| s.driver = if s.link.is_some() { driver } else { Driver::default() });
                }
                wait = Duration::from_secs(2); // a keyboard that just connected needs a moment
            }
            Err(RecvTimeoutError::Timeout) => {
                if connected {
                    let b = battery.read();
                    change_status(|s| s.battery = b.filter(|_| s.link.is_some()));
                }
                wait = BATTERY_POLL;
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}
