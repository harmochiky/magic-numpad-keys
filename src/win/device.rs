//! Finds the A1843, reads its battery and looks up its driver. Everything here only reads.

use super::{from_wide, wide};
use numpad_core::battery::{self, Battery};
use numpad_core::device_id::{Link, a1843};
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::HumanInterfaceDevice::*;
use windows::Win32::Devices::Properties::*;
use windows::Win32::Foundation::{CloseHandle, DEVPROPKEY, ERROR_SUCCESS, GENERIC_READ, HANDLE};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_BINARY, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::UI::Input::*;
use windows::core::{PCWSTR, w};

pub struct Found {
    pub handle: isize,
    pub path: String,
    pub link: Link,
}

/// Lists the A1843's raw input devices of one kind: RIM_TYPEKEYBOARD or RIM_TYPEHID.
pub fn enumerate(kind: RID_DEVICE_INFO_TYPE) -> Vec<Found> {
    let size = size_of::<RAWINPUTDEVICELIST>() as u32;
    // The list can grow between asking for its size and reading it.
    for _ in 0..3 {
        let mut count = 0;
        if unsafe { GetRawInputDeviceList(None, &mut count, size) } == u32::MAX || count == 0 {
            return Vec::new();
        }
        let mut list = vec![RAWINPUTDEVICELIST::default(); count as usize + 4];
        let mut room = list.len() as u32;
        let got = unsafe { GetRawInputDeviceList(Some(list.as_mut_ptr()), &mut room, size) };
        if got != u32::MAX {
            list.truncate(got as usize);
            return list.iter().filter(|d| d.dwType == kind).filter_map(|d| found(d.hDevice)).collect();
        }
    }
    Vec::new()
}

fn found(device: HANDLE) -> Option<Found> {
    let mut len = 0;
    if unsafe { GetRawInputDeviceInfoW(Some(device), RIDI_DEVICENAME, None, &mut len) } == u32::MAX || len == 0 {
        return None;
    }
    let mut name = vec![0u16; len as usize + 1];
    let mut room = name.len() as u32;
    let got = unsafe { GetRawInputDeviceInfoW(Some(device), RIDI_DEVICENAME, Some(name.as_mut_ptr() as _), &mut room) };
    if got == u32::MAX || got == 0 {
        return None;
    }
    let path = from_wide(&name);
    let link = a1843(&path)?;
    Some(Found { handle: device.0 as isize, path, link })
}

struct File(HANDLE);

impl File {
    fn open(path: &str, access: u32) -> Option<File> {
        let path = wide(path);
        let share = FILE_SHARE_READ | FILE_SHARE_WRITE;
        unsafe { CreateFileW(PCWSTR(path.as_ptr()), access, share, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None) }
            .ok()
            .map(File)
    }
}
impl Drop for File {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// Remembers which collection answered, so later reads go straight to it.
#[derive(Default)]
pub struct BatteryReader {
    path: Option<String>,
}

impl BatteryReader {
    pub fn forget(&mut self) {
        self.path = None;
    }

    pub fn read(&mut self) -> Option<Battery> {
        if let Some(b) = self.path.as_deref().and_then(read_battery) {
            return Some(b);
        }
        let mut paths: Vec<String> = enumerate(RIM_TYPEHID).into_iter().map(|f| f.path).collect();
        // Col02 is the most likely place for the report, so try it first.
        paths.sort_by_key(|p| !p.to_ascii_uppercase().contains("COL02"));
        for p in paths {
            if let Some(b) = read_battery(&p) {
                self.path = Some(p);
                return Some(b);
            }
        }
        self.path = None;
        None
    }
}

fn read_battery(path: &str) -> Option<Battery> {
    let len = usable_report_length(path)?;
    let file = File::open(path, GENERIC_READ.0)?;
    let mut report = vec![0u8; len];
    report[0] = 0x90;
    unsafe { HidD_GetInputReport(file.0, report.as_mut_ptr() as _, len as u32) }.then(|| battery::parse(&report))?
}

// Opens with no access rights, just to read what the collection is. Skips keyboard, consumer and
// generic desktop collections, so the battery poll never touches typing or media input.
fn usable_report_length(path: &str) -> Option<usize> {
    let file = File::open(path, 0)?;
    unsafe {
        let mut data = PHIDP_PREPARSED_DATA::default();
        if !HidD_GetPreparsedData(file.0, &mut data) {
            return None;
        }
        let mut caps = HIDP_CAPS::default();
        let ok = HidP_GetCaps(data, &mut caps) == HIDP_STATUS_SUCCESS;
        HidD_FreePreparsedData(data);
        let len = usize::from(caps.InputReportByteLength);
        (ok && !matches!(caps.UsagePage, 0x01 | 0x07 | 0x0C) && (3..=256).contains(&len)).then_some(len)
    }
}

/// Every field is None when Windows doesn't say.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Driver {
    pub name: Option<String>,
    pub version: Option<String>,
    pub provider: Option<String>,
    /// OSXFnBehavior of Apple's driver: 0 = F keys first, 1 = media keys first.
    pub fn_behavior: Option<u32>,
}

/// Looks up the driver for the keyboard at this device path. The keyboard itself runs on Windows'
/// own driver, so this walks up to the first parent that someone else's driver runs.
pub fn driver(path: &str) -> Driver {
    let mut d = Driver::default();
    let Some(mut node) = device_node(path) else { return d };
    for _ in 0..4 {
        let provider = text_property(node, &DEVPKEY_Device_DriverProvider);
        if provider.as_deref().is_some_and(|p| p != "Microsoft") {
            // The filter is what does the work, so its name says more than the description.
            d.name =
                text_property(node, &DEVPKEY_Device_LowerFilters).or_else(|| text_property(node, &DEVPKEY_Device_DriverDesc));
            d.version = text_property(node, &DEVPKEY_Device_DriverVersion);
            d.provider = provider;
            break;
        }
        let mut parent = 0;
        if unsafe { CM_Get_Parent(&mut parent, node, 0) } != CR_SUCCESS {
            break;
        }
        node = parent;
    }
    if d.name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case("KeyMagic2")) {
        d.fn_behavior = fn_behavior();
    }
    if d.provider.is_none() {
        d.name = Some("Windows standard driver".into());
    }
    d
}

fn device_node(path: &str) -> Option<u32> {
    let path = wide(path);
    let mut buf = [0u16; 512];
    let mut size = size_of_val(&buf) as u32;
    let mut kind = DEVPROPTYPE::default();
    let mut node = 0;
    unsafe {
        let r = CM_Get_Device_Interface_PropertyW(
            PCWSTR(path.as_ptr()),
            &DEVPKEY_Device_InstanceId,
            &mut kind,
            Some(buf.as_mut_ptr() as _),
            &mut size,
            0,
        );
        (r == CR_SUCCESS && CM_Locate_DevNodeW(&mut node, PCWSTR(buf.as_ptr()), CM_LOCATE_DEVNODE_NORMAL) == CR_SUCCESS)
            .then_some(node)
    }
}

// For a list, this gives the first entry.
fn text_property(node: u32, key: &DEVPROPKEY) -> Option<String> {
    let mut buf = [0u16; 512];
    let mut size = size_of_val(&buf) as u32 - 2;
    let mut kind = DEVPROPTYPE::default();
    let r = unsafe { CM_Get_DevNode_PropertyW(node, key, &mut kind, Some(buf.as_mut_ptr() as _), &mut size, 0) };
    (r == CR_SUCCESS && matches!(kind, DEVPROP_TYPE_STRING | DEVPROP_TYPE_STRING_LIST))
        .then(|| from_wide(&buf))
        .filter(|s| !s.is_empty())
}

// Apple's installer stores this as four raw bytes, others as a number.
fn fn_behavior() -> Option<u32> {
    let (mut value, mut size) = (0u32, 4u32);
    let key = w!(r"SYSTEM\CurrentControlSet\Services\KeyMagic2");
    let out = Some(&mut value as *mut u32 as _);
    let r = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            key,
            w!("OSXFnBehavior"),
            RRF_RT_REG_DWORD | RRF_RT_REG_BINARY,
            None,
            out,
            Some(&mut size),
        )
    };
    (r == ERROR_SUCCESS).then_some(value)
}
