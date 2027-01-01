//! Opens Explorer, Calculator and Notepad, away from the keyboard hook.

use numpad_core::mapping::App;
use std::path::PathBuf;
use std::sync::mpsc::{Sender, channel};
use windows::Win32::System::SystemInformation::{GetSystemDirectoryW, GetWindowsDirectoryW};

/// Fixed targets only. Nothing here comes from a file, the registry or the command line.
pub fn path_for(app: App) -> PathBuf {
    let mut buf = [0u16; 260];
    let (len, file) = match app {
        App::Explorer => (unsafe { GetWindowsDirectoryW(Some(&mut buf)) }, "explorer.exe"),
        App::Calculator => (unsafe { GetSystemDirectoryW(Some(&mut buf)) }, "calc.exe"),
        App::Notepad => (unsafe { GetSystemDirectoryW(Some(&mut buf)) }, "notepad.exe"),
    };
    PathBuf::from(String::from_utf16_lossy(&buf[..(len as usize).min(buf.len())])).join(file)
}

/// Starts the thread that opens apps. The hook only drops a request in the channel.
pub fn start_worker() -> Sender<App> {
    let (send, receive) = channel::<App>();
    let _ = std::thread::Builder::new().name("launcher".into()).spawn(move || {
        for app in receive {
            let mut command = std::process::Command::new(path_for(app));
            if let Some(home) = std::env::var_os("USERPROFILE") {
                command.current_dir(home);
            }
            let _ = command.spawn();
        }
    });
    send
}
