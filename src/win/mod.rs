//! Everything that talks to Windows.

pub mod a11y;
pub mod device;
pub mod engine;
pub mod gfx;
pub mod launch;
pub mod scene;
pub mod startup;
pub mod tray;
pub mod ui;
pub mod view;
pub mod window;

use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{KF_FLAG_DEFAULT, SHGetKnownFolderPath};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
use windows::core::GUID;

/// Null-terminated UTF-16, for passing to Windows.
pub fn wide(s: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain([0]).collect()
}

/// Text up to the first null.
pub fn from_wide(s: &[u16]) -> String {
    String::from_utf16_lossy(&s[..s.iter().position(|c| *c == 0).unwrap_or(s.len())])
}

/// Copies text into a fixed-size field, cut to fit and null-terminated.
pub fn copy_wide(to: &mut [u16], s: &str) {
    let room = to.len() - 1;
    to.fill(0);
    to.iter_mut().zip(s.encode_utf16().take(room)).for_each(|(a, b)| *a = b);
}

pub fn known_folder(id: &GUID) -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        s.map(PathBuf::from)
    }
}

/// Posts a message by raw window handle. Never waits. False when it could not be queued.
pub fn post(hwnd: isize, msg: u32, w: usize, l: isize) -> bool {
    hwnd != 0 && unsafe { PostMessageW(Some(HWND(hwnd as _)), msg, WPARAM(w), LPARAM(l)) }.is_ok()
}
