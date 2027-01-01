//! Recognises the A1843 from its Windows device path.
//!   Bluetooth: VID&0001004C PID&026C    USB: VID_05AC PID_026C

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Link {
    Bluetooth,
    Usb,
}

impl Link {
    pub fn text(self) -> &'static str {
        match self {
            Link::Bluetooth => "Bluetooth",
            Link::Usb => "USB",
        }
    }
    pub fn ids(self) -> &'static str {
        match self {
            Link::Bluetooth => "004C:026C",
            Link::Usb => "05AC:026C",
        }
    }
}

/// How the A1843 at this path is connected, or None for any other device.
pub fn a1843(path: &str) -> Option<Link> {
    let p = path.to_ascii_uppercase();
    if has_id(&p, "VID&0001004C") && has_id(&p, "PID&026C") {
        Some(Link::Bluetooth)
    } else if has_id(&p, "VID_05AC") && has_id(&p, "PID_026C") {
        Some(Link::Usb)
    } else {
        None
    }
}

// The id must not be followed by another hex digit, so PID&026C never matches a longer id.
fn has_id(path: &str, token: &str) -> bool {
    path.match_indices(token).any(|(i, _)| !path.as_bytes().get(i + token.len()).is_some_and(u8::is_ascii_hexdigit))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_ids() {
        assert_eq!(
            a1843(
                r"\\?\HID#{00001124-0000-1000-8000-00805f9b34fb}_VID&0001004c_PID&026c&Col01#9&2a1b3c4d&0&0000#{884b96c3-56ef-11d1-bc8c-00a0c91405dd}"
            ),
            Some(Link::Bluetooth)
        );
        assert_eq!(
            a1843(r"\\?\HID#VID_05AC&PID_026C&MI_01&Col02#8&1a2b3c&0&0001#{4d1e55b2-f16f-11cf-88cb-001111000030}"),
            Some(Link::Usb)
        );
        for (path, why) in [
            (r"\\?\HID#{00001124-0000-1000-8000-00805f9b34fb}_VID&0001004c_PID&0267&Col01#9&1&0&0000#{x}", "A1644"),
            (r"\\?\HID#VID_05AC&PID_0267&MI_01#8&1&0&0000#{x}", "A1644 over USB"),
            (r"\\?\HID#VID_05AC&PID_026C1&MI_01#x", "longer PID"),
            (r"\\?\HID#VID_046D&PID_026C#x", "other vendor with the same PID"),
            (r"\\?\ACPI#PNP0303#4&1&0#{x}", "laptop keyboard"),
            ("", "empty path"),
        ] {
            assert_eq!(a1843(path), None, "{why} must not match");
        }
    }
}
