//! Battery input report 0x90: [0x90, flags, percent]. Bit 0 = cable connected, bit 1 = charging.
//! Confirmed on the A1843 over Bluetooth with the Apple driver.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Battery {
    pub percent: u8,
    pub plugged: bool,
    pub charging: bool,
}

pub fn parse(report: &[u8]) -> Option<Battery> {
    match *report {
        [0x90, flags, percent, ..] if percent <= 100 => {
            let charging = flags & 0x02 != 0;
            Some(Battery { percent, plugged: charging || flags & 0x01 != 0, charging })
        }
        _ => None,
    }
}

/// Decides when to warn. One warning per discharge: it rearms on the cable or 5% above the level.
#[derive(Default)]
pub struct LowBattery {
    told: bool,
}

impl LowBattery {
    pub fn reset(&mut self) {
        self.told = false;
    }

    /// `battery` is None when a read failed. That says nothing, so it doesn't rearm the warning.
    pub fn should_warn(&mut self, battery: Option<Battery>, threshold: u8) -> bool {
        let Some(b) = battery else { return false };
        if b.plugged || b.percent >= threshold.saturating_add(5) {
            self.told = false;
            false
        } else if b.percent <= threshold && !self.told {
            self.told = true;
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports() {
        let b = |percent, plugged, charging| Some(Battery { percent, plugged, charging });
        assert_eq!(parse(&[0x90, 0x03, 85]), b(85, true, true));
        assert_eq!(parse(&[0x90, 0x01, 100, 0, 0]), b(100, true, false), "full on cable, longer report");
        assert_eq!(parse(&[0x90, 0x00, 15]), b(15, false, false));
        assert_eq!(parse(&[0x90, 0x00, 101]), None, "over 100%");
        assert_eq!(parse(&[0x91, 0x00, 50]), None, "wrong report id");
        assert_eq!(parse(&[0x90, 0x00]), None, "short report");
        assert_eq!(parse(&[]), None);
    }

    #[test]
    fn warns_once_per_discharge() {
        let at = |percent| Some(Battery { percent, plugged: false, charging: false });
        let mut low = LowBattery::default();
        assert!(!low.should_warn(at(21), 20));
        assert!(low.should_warn(at(20), 20));
        assert!(!low.should_warn(at(19), 20), "no second warning");
        assert!(!low.should_warn(None, 20));
        assert!(!low.should_warn(at(19), 20), "a failed read in between doesn't bring it back");
        assert!(!low.should_warn(at(24), 20), "a small bounce doesn't rearm it");
        assert!(!low.should_warn(at(20), 20));
        assert!(!low.should_warn(at(25), 20), "5% above rearms it");
        assert!(low.should_warn(at(20), 20));
        assert!(!low.should_warn(Some(Battery { percent: 10, plugged: true, charging: true }), 20));
        assert!(low.should_warn(at(10), 20), "the cable rearms it too");
    }
}
