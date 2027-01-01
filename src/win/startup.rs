//! Start with Windows, through the same shortcut the original setup made. Nothing here runs unless
//! the user flips the switch.

use super::{known_folder, wide};
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::Storage::FileSystem::WIN32_FIND_DATAW;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile, STGM_READ};
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::{FOLDERID_Startup, IShellLinkW, ShellLink};
use windows::core::{Interface, PCWSTR, Result, w};

const NAME: &str = "magic-numpad-keys.lnk";
/// Where Task Manager keeps its own on/off choice for startup shortcuts.
const APPROVED: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder");

fn link_path() -> Option<PathBuf> {
    Some(known_folder(&FOLDERID_Startup)?.join(NAME))
}

pub fn is_on() -> bool {
    link_path().is_some_and(|p| p.exists()) && !turned_off_in_task_manager()
}

pub fn set(on: bool) -> std::result::Result<(), String> {
    let link = link_path().ok_or("Windows didn't say where the Startup folder is.")?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    if on {
        if !target_of(&link).is_some_and(|t| same_file(&t, &exe)) {
            create(&link, &exe).map_err(|e| e.message())?;
        }
        allow_in_task_manager();
    } else if link.exists() {
        // Another copy may own this shortcut. Leave that one alone.
        if !target_of(&link).is_some_and(|t| same_file(&t, &exe)) {
            return Err("The startup shortcut belongs to another copy of this app.".into());
        }
        std::fs::remove_file(&link).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

fn shell_link() -> Result<IShellLinkW> {
    unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) }
}

fn create(link: &Path, exe: &Path) -> Result<()> {
    let (exe_w, dir) = (wide(exe), wide(exe.parent().unwrap_or(exe)));
    unsafe {
        let s = shell_link()?;
        s.SetPath(PCWSTR(exe_w.as_ptr()))?;
        s.SetWorkingDirectory(PCWSTR(dir.as_ptr()))?;
        s.SetDescription(w!("Magic Keyboard helper"))?;
        s.cast::<IPersistFile>()?.Save(PCWSTR(wide(link).as_ptr()), true)
    }
}

fn target_of(link: &Path) -> Option<PathBuf> {
    let mut buf = [0u16; 1024];
    unsafe {
        let s = shell_link().ok()?;
        s.cast::<IPersistFile>().ok()?.Load(PCWSTR(wide(link).as_ptr()), STGM_READ).ok()?;
        s.GetPath(&mut buf, &mut WIN32_FIND_DATAW::default(), 0).ok()?;
    }
    Some(PathBuf::from(super::from_wide(&buf))).filter(|p| !p.as_os_str().is_empty())
}

// The value is 12 bytes. An odd first byte means off.
fn turned_off_in_task_manager() -> bool {
    let mut data = [0u8; 32];
    let mut size = data.len() as u32;
    let name = wide(NAME);
    let out = Some(data.as_mut_ptr() as _);
    let r = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, APPROVED, PCWSTR(name.as_ptr()), RRF_RT_REG_BINARY, None, out, Some(&mut size))
    };
    r == ERROR_SUCCESS && data[0] & 1 == 1
}

fn allow_in_task_manager() {
    if turned_off_in_task_manager() {
        let name = wide(NAME);
        let _ = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, APPROVED, PCWSTR(name.as_ptr())) };
    }
}
