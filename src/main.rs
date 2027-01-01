//! magic-numpad-keys: maps the extra keys of an Apple Magic Keyboard with Numeric Keypad (A1843)
//! on Windows, and shows the keyboard live. The mapping itself is in the library next to this file.

#![windows_subsystem = "windows"]

#[cfg(windows)]
mod win;

#[cfg(windows)]
fn main() {
    use numpad_core::settings::Settings;
    use win::window::{self, Options};
    use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, GetLastError};
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx};
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::core::w;

    // A crash report could hold key codes, so don't write one.
    std::panic::set_hook(Box::new(|_| {}));

    let mut options = Options::default();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--show" => options.show = true,
            "--dev" => options.dev = true,
            "--as-focused" => options.as_focused = true,
            "--scale" => options.scale = args.next().and_then(|v| v.parse().ok()).filter(|s| (1.0..=4.0).contains(s)),
            "--pos" => {
                options.pos = args.next().and_then(|v| {
                    let (x, y) = v.split_once(',')?;
                    Some((x.parse().ok()?, y.parse().ok()?))
                })
            }
            _ => {}
        }
    }
    if !options.dev {
        options = Options { show: options.show, ..Options::default() };
    }

    // One copy at a time. The name is the one older versions use, so two never fight over the keys.
    // A development build doesn't touch the keys, so it may run next to the real one.
    let name = if options.dev { w!("Local\\MagicNumpadKeys_Dev") } else { w!("Local\\MagicNumpadKeys_SingleInstance") };
    let mutex = unsafe { CreateMutexW(None, true, name) };
    let running = match &mutex {
        Ok(_) => (unsafe { GetLastError() }) == ERROR_ALREADY_EXISTS,
        // The other copy runs as administrator, so this one may not even look at its mutex.
        Err(e) => e.code() == ERROR_ACCESS_DENIED.to_hresult(),
    };
    if running {
        if !window::show_running(options.dev) {
            window::message("Another copy or an older version is already running. Exit it from its tray icon first.");
        }
        return;
    }

    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
    let file = std::env::current_exe().unwrap_or_default().with_file_name("settings.ini");
    // Lossy, so one odd character in a file edited by hand doesn't throw every choice away.
    let settings = Settings::parse(&String::from_utf8_lossy(&std::fs::read(&file).unwrap_or_default()));
    if let Err(e) = window::run(settings, file, options) {
        window::message(&format!("Magic Keyboard could not start. {}", e.message()));
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("This program only runs on Windows. `cargo test` works here.");
}
