//! The settings file: plain `name = value` lines next to the exe. It holds choices only, never
//! anything about what was typed. A line that makes no sense is skipped and keeps its default.

use crate::mapping::{Action, Config, SLOTS, slot_of};
use std::fmt::Write;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputSource {
    Keyboard,
    Screen,
    Both,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FnLockStart {
    Off,
    On,
    Last,
}

pub const THRESHOLDS: [u8; 5] = [10, 15, 20, 25, 30];

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub start_minimized: bool,
    pub close_to_tray: bool,
    pub battery_alert: bool,
    pub battery_threshold: u8,
    pub fn_lock_start: FnLockStart,
    /// Only used with FnLockStart::Last.
    pub fn_lock_last: bool,
    pub dim_others: bool,
    pub keep_zoom: bool,
    /// Percent, or None for Fit. Only used with keep_zoom.
    pub zoom: Option<u16>,
    pub source: InputSource,
    pub latch: bool,
    pub magic_only: bool,
    pub window_pos: Option<(i32, i32)>,
    pub config: Config,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            start_minimized: true,
            close_to_tray: true,
            battery_alert: true,
            battery_threshold: 20,
            fn_lock_start: FnLockStart::Off,
            fn_lock_last: false,
            dim_others: true,
            keep_zoom: false,
            zoom: None,
            source: InputSource::Both,
            latch: false,
            magic_only: false,
            window_pos: None,
            config: Config::default(),
        }
    }
}

const SOURCES: [(InputSource, &str); 3] =
    [(InputSource::Keyboard, "keyboard"), (InputSource::Screen, "screen"), (InputSource::Both, "both")];
const FN_LOCK: [(FnLockStart, &str); 3] = [(FnLockStart::Off, "off"), (FnLockStart::On, "on"), (FnLockStart::Last, "last")];

fn name_of<T: PartialEq + Copy>(list: &[(T, &'static str)], v: T) -> &'static str {
    list.iter().find(|e| e.0 == v).map_or("", |e| e.1)
}
fn value_of<T: Copy>(list: &[(T, &'static str)], name: &str) -> Option<T> {
    list.iter().find(|e| e.1 == name).map(|e| e.0)
}
fn on_off(v: bool) -> &'static str {
    if v { "on" } else { "off" }
}
fn flag(v: &str) -> Option<bool> {
    match v {
        "on" => Some(true),
        "off" => Some(false),
        _ => None,
    }
}

impl Settings {
    /// Fn Lock state to start with.
    pub fn fn_lock_at_start(&self) -> bool {
        match self.fn_lock_start {
            FnLockStart::Off => false,
            FnLockStart::On => true,
            FnLockStart::Last => self.fn_lock_last,
        }
    }

    pub fn parse(text: &str) -> Settings {
        let mut s = Settings::default();
        for line in text.trim_start_matches('\u{feff}').lines() {
            let line = line.trim();
            if line.starts_with('#') {
                continue;
            }
            if let Some((name, value)) = line.split_once('=') {
                s.read(name.trim(), value.trim());
            }
        }
        s
    }

    fn read(&mut self, name: &str, value: &str) -> Option<()> {
        match name {
            "start-minimized" => self.start_minimized = flag(value)?,
            "close-to-tray" => self.close_to_tray = flag(value)?,
            "battery-alert" => self.battery_alert = flag(value)?,
            "battery-threshold" => self.battery_threshold = value.parse().ok().filter(|v| THRESHOLDS.contains(v))?,
            "function-lock-at-start" => self.fn_lock_start = value_of(&FN_LOCK, value)?,
            "function-lock-last" => self.fn_lock_last = flag(value)?,
            "dim-other-keys" => self.dim_others = flag(value)?,
            "keep-zoom" => self.keep_zoom = flag(value)?,
            "zoom" => self.zoom = value.parse().ok().filter(|z| (40..=300).contains(z)),
            "input-source" => self.source = value_of(&SOURCES, value)?,
            "latch" => self.latch = flag(value)?,
            "a1843-only" => self.magic_only = flag(value)?,
            "window" => {
                let (x, y) = value.split_once(',')?;
                self.window_pos = Some((x.trim().parse().ok()?, y.trim().parse().ok()?));
            }
            _ => {
                let slot = slot_of(name.strip_prefix("map.")?)?;
                let mut words = value.split_whitespace().peekable();
                let enabled = words.next_if_eq(&"off").is_none();
                if let Some(id) = words.next() {
                    let action = Action::from_id(id).filter(|a| SLOTS[slot].choices().concat().contains(a))?;
                    self.config.set_action(slot, action);
                }
                self.config.set_enabled(slot, enabled);
            }
        }
        Some(())
    }

    /// Mappings are only written when they differ from the default.
    pub fn to_text(&self) -> String {
        let mut t = String::from("# magic-numpad-keys settings. Delete this file to go back to the defaults.\r\n");
        let mut line = |name: &str, value: &str| {
            let _ = write!(t, "{name} = {value}\r\n");
        };
        line("start-minimized", on_off(self.start_minimized));
        line("close-to-tray", on_off(self.close_to_tray));
        line("battery-alert", on_off(self.battery_alert));
        line("battery-threshold", &self.battery_threshold.to_string());
        line("function-lock-at-start", name_of(&FN_LOCK, self.fn_lock_start));
        line("function-lock-last", on_off(self.fn_lock_last));
        line("dim-other-keys", on_off(self.dim_others));
        line("keep-zoom", on_off(self.keep_zoom));
        line("zoom", &self.zoom.map_or("fit".into(), |z| z.to_string()));
        line("input-source", name_of(&SOURCES, self.source));
        line("latch", on_off(self.latch));
        line("a1843-only", on_off(self.magic_only));
        if let Some((x, y)) = self.window_pos {
            line("window", &format!("{x}, {y}"));
        }
        for (i, slot) in SLOTS.iter().enumerate().filter(|(i, _)| !self.config.is_default(*i)) {
            let c = self.config.get(i);
            line(&format!("map.{}", slot.id), &format!("{}{}", if c.enabled { "" } else { "off " }, c.action.id()));
        }
        t
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        assert_eq!(Settings::parse(&Settings::default().to_text()), Settings::default());
        let mut s = Settings {
            start_minimized: false,
            battery_threshold: 30,
            fn_lock_start: FnLockStart::Last,
            fn_lock_last: true,
            zoom: Some(150),
            source: InputSource::Screen,
            latch: true,
            window_pos: Some((-1500, 40)),
            ..Settings::default()
        };
        s.config.set_action(0, Action::Snip);
        s.config.set_enabled(1, false);
        s.config.swap_command_option(true);
        assert_eq!(Settings::parse(&s.to_text()), s);
        assert!(s.fn_lock_at_start());
    }

    #[test]
    fn bad_lines_keep_the_default() {
        let bad = "\u{feff}# note\nbattery-threshold = 99\nclose-to-tray = maybe\nmap.f13 = format-disk\nmap.ka = esc\n\
                   map.f14 = ctrl\nwindow = 5\nzoom = 9000\nnonsense\n= \ninput-source =";
        assert_eq!(Settings::parse(bad), Settings::default());
        let s = Settings::parse("map.f13 = off\nclose-to-tray=off");
        assert!(!s.config.get(0).enabled && !s.close_to_tray);
        assert_eq!(s.config.get(0).action, Action::PrintScreen);
    }
}
