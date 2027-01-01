//! What is held right now. It lives in memory only while a key is down: no history, no timing.

use crate::keys::{self, K, Seen};
use crate::mapping::{Action, Config, slot_of};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// A key on a keyboard, by its position: the scan code and extended bit.
    Keyboard(u32),
    /// A mouse button, pen or finger.
    Pointer(u32),
    Latch(K),
}

/// Which keyboard Windows heard from last when the key came in. A guess, never certain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Magic,
    Other,
    Screen,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hold {
    pub source: Source,
    /// The Windows code it went down with. 0 for keys on screen.
    pub vk: u32,
    pub key: Option<K>,
    /// The name it arrived under, when the driver or helper changed it on the way.
    pub via: Option<&'static str>,
    pub label: &'static str,
    pub origin: Origin,
    /// The helper swallowed this key and sent its own result.
    pub swallowed: bool,
}

/// Held keys grouped for the strip: one entry per key, however many inputs hold it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chip {
    pub key: Option<K>,
    pub label: &'static str,
    pub via: Option<&'static str>,
    pub count: usize,
    pub keyboard: bool,
    pub pointer: bool,
    pub latch: bool,
}

#[derive(Default)]
pub struct Holds(Vec<Hold>);

/// More than anyone can hold, and a stop for a stream of key-downs whose releases never come.
const MAX: usize = 64;

impl Holds {
    pub fn iter(&self) -> std::slice::Iter<'_, Hold> {
        self.0.iter()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    /// Every method that changes something returns whether it did.
    pub fn clear(&mut self) -> bool {
        let had = !self.0.is_empty();
        self.0.clear();
        had
    }

    fn add(&mut self, h: Hold) -> bool {
        // Holding a key makes Windows repeat the key-down. Those change nothing.
        if self.0.len() >= MAX || self.0.iter().any(|o| o.source == h.source) {
            return false;
        }
        self.0.push(h);
        true
    }
    fn remove(&mut self, source: Source) -> bool {
        self.retain(|h| h.source != source)
    }
    fn retain(&mut self, keep: impl Fn(&Hold) -> bool) -> bool {
        let before = self.0.len();
        self.0.retain(keep);
        self.0.len() != before
    }

    pub fn key_down(&mut self, code: u32, vk: u32, seen: Seen, origin: Origin, swallowed: bool) -> bool {
        let (key, via, label) = match seen {
            Seen::Key(k) => (Some(k), None, keys::get(k).name),
            // Another keyboard has its own Print Screen, so don't blame F14 for it.
            Seen::Via(_, name) if origin == Origin::Other => (None, None, name),
            Seen::Via(k, name) => (Some(k), Some(name), name),
            Seen::Other(name) => (None, None, name),
        };
        self.add(Hold { source: Source::Keyboard(code), vk, key, via, label, origin, swallowed })
    }

    pub fn key_up(&mut self, code: u32, vk: u32) -> bool {
        // Start opens when the Windows key goes up and takes the focus, so other releases can go
        // missing. Drop every keyboard hold with it.
        if matches!(vk, 0x5B | 0x5C) { self.drop_keyboard() } else { self.remove(Source::Keyboard(code)) }
    }

    pub fn has_keyboard(&self) -> bool {
        self.0.iter().any(|h| matches!(h.source, Source::Keyboard(_)))
    }
    pub fn drop_keyboard(&mut self) -> bool {
        self.retain(|h| !matches!(h.source, Source::Keyboard(_)))
    }
    /// Drops keyboard holds that Windows says are up. Catches releases that never reached the window.
    /// `is_down` gets the code and the Windows code of a hold.
    pub fn drop_stale(&mut self, is_down: impl Fn(u32, u32) -> bool) -> bool {
        self.retain(|h| match h.source {
            Source::Keyboard(code) => h.swallowed || is_down(code, h.vk),
            _ => true,
        })
    }

    pub fn pointer_down(&mut self, id: u32, k: K) -> bool {
        self.add(on_screen(Source::Pointer(id), k))
    }
    pub fn pointer_up(&mut self, id: u32) -> bool {
        self.remove(Source::Pointer(id))
    }
    pub fn toggle_latch(&mut self, k: K) {
        if !self.remove(Source::Latch(k)) {
            self.add(on_screen(Source::Latch(k), k));
        }
    }
    pub fn is_latched(&self, k: K) -> bool {
        self.0.iter().any(|h| h.source == Source::Latch(k))
    }
    pub fn is_held(&self, k: K) -> bool {
        self.0.iter().any(|h| h.key == Some(k))
    }

    /// Modifiers first, then board order, then keys that aren't on this keyboard.
    pub fn chips(&self) -> Vec<Chip> {
        let mut out: Vec<Chip> = Vec::new();
        for h in &self.0 {
            let same = |c: &&mut Chip| c.key == h.key && c.via == h.via && (h.key.is_some() || c.label == h.label);
            let i = match out.iter_mut().find(same) {
                Some(c) => {
                    c.count += 1;
                    out.iter().position(|c| c.key == h.key && c.via == h.via && (h.key.is_some() || c.label == h.label))
                }
                None => {
                    out.push(Chip {
                        key: h.key,
                        label: h.label,
                        via: h.via,
                        count: 1,
                        keyboard: false,
                        pointer: false,
                        latch: false,
                    });
                    Some(out.len() - 1)
                }
            };
            let c = &mut out[i.expect("found or just added")];
            match h.source {
                Source::Keyboard(_) => c.keyboard = true,
                Source::Pointer(_) => c.pointer = true,
                Source::Latch(_) => c.latch = true,
            }
        }
        out.sort_by_key(|c| c.key.map_or(i32::MAX, rank));
        out
    }
}

/// Whether the key at a position is still down. `vk` is the Windows code it went down with, `mapped`
/// the one Windows gives that position now, or 0 when it doesn't know. `is_down` asks about one code.
pub fn still_down(scan: u32, vk: u32, mapped: u32, is_down: impl Fn(u32) -> bool) -> bool {
    // A keypad key goes by one of two codes, depending on Num Lock.
    const PAD: [(u32, u32); 11] = [
        (0x47, 0x67),
        (0x48, 0x68),
        (0x49, 0x69),
        (0x4B, 0x64),
        (0x4C, 0x65),
        (0x4D, 0x66),
        (0x4F, 0x61),
        (0x50, 0x62),
        (0x51, 0x63),
        (0x52, 0x60),
        (0x53, 0x6E),
    ];
    // Shift, control and alt share one code for left and right, so that one says nothing about
    // this key. Every other code does. Pause needs it: Windows calls its position Num Lock.
    let either_side = matches!(vk, 0x10..=0x12) && mapped != 0;
    (mapped != 0 && is_down(mapped))
        || (!either_side && is_down(vk))
        || PAD.iter().any(|(s, digit)| *s == scan && is_down(*digit))
}

fn on_screen(source: Source, k: K) -> Hold {
    Hold { source, vk: 0, key: Some(k), via: None, label: keys::get(k).name, origin: Origin::Screen, swallowed: false }
}

fn rank(k: K) -> i32 {
    let id = keys::get(k).id;
    if id == "fn" {
        return -10;
    }
    match physical_modifier(id) {
        Some(m) => m as i32 - 8,
        None => i32::from(k),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Modifier {
    Ctrl,
    Alt,
    Shift,
    Win,
}

impl Modifier {
    pub const ALL: [Modifier; 4] = [Modifier::Ctrl, Modifier::Alt, Modifier::Shift, Modifier::Win];
    pub fn name(self) -> &'static str {
        match self {
            Modifier::Ctrl => "Ctrl",
            Modifier::Alt => "Alt",
            Modifier::Shift => "Shift",
            Modifier::Win => "Win",
        }
    }
}

pub fn physical_modifier(id: &str) -> Option<Modifier> {
    Some(match id {
        "lctrl" | "rctrl" => Modifier::Ctrl,
        "lopt" | "ropt" => Modifier::Alt,
        "lshift" | "rshift" => Modifier::Shift,
        "lcmd" | "rcmd" => Modifier::Win,
        _ => return None,
    })
}

/// The modifier a key acts as once the helper is done with it.
pub fn effective_modifier(id: &str, config: Option<&Config>) -> Option<Modifier> {
    let mapped = config.and_then(|c| c.active(slot_of(id)?));
    match mapped {
        Some(Action::Ctrl) => Some(Modifier::Ctrl),
        Some(Action::Alt) => Some(Modifier::Alt),
        Some(Action::Win) => Some(Modifier::Win),
        Some(_) => None,
        None => physical_modifier(id),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::by_id;

    fn key(id: &str) -> Seen {
        Seen::Key(by_id(id))
    }

    #[test]
    fn repeats_and_two_inputs() {
        let (mut h, a) = (Holds::default(), by_id("ka"));
        assert!(h.key_down(1, 0x41, key("ka"), Origin::Magic, false));
        assert!(!h.key_down(1, 0x41, key("ka"), Origin::Magic, false), "a repeat changes nothing");
        assert!(h.pointer_down(7, a));
        assert_eq!((h.chips().len(), h.chips()[0].count), (1, 2));
        assert!(h.key_up(1, 0x41));
        assert!(h.is_held(a), "the finger still holds it");
        assert!(h.pointer_up(7));
        assert!(!h.is_held(a) && h.is_empty());
        assert!(!h.pointer_up(7));
    }

    #[test]
    fn windows_key_release_drops_keyboard_holds_only() {
        let mut h = Holds::default();
        h.key_down(1, 0x5B, key("lcmd"), Origin::Magic, false);
        h.key_down(2, 0x41, key("ka"), Origin::Magic, false);
        h.toggle_latch(by_id("f13"));
        assert!(h.key_up(1, 0x5B));
        assert_eq!(h.iter().count(), 1);
        assert!(h.is_latched(by_id("f13")));
        h.toggle_latch(by_id("f13"));
        assert!(h.is_empty());
    }

    #[test]
    fn missed_releases_are_dropped() {
        let mut h = Holds::default();
        h.key_down(1, 0x41, key("ka"), Origin::Magic, false);
        h.key_down(2, 0x42, key("kb"), Origin::Magic, false);
        h.key_down(3, 0x7C, key("f13"), Origin::Magic, true);
        h.pointer_down(0, by_id("kc"));
        assert!(h.drop_stale(|code, vk| code == 2 && vk == 0x42));
        let left: Vec<_> = h.iter().map(|h| h.label).collect();
        assert_eq!(left, ["B", "F13", "C"], "Windows never saw F13 go down, so it can't vouch for it");
    }

    #[test]
    fn asks_windows_about_the_right_code() {
        let only = |down: u32| move |vk: u32| vk == down;
        assert!(still_down(0x1E, 0x41, 0x41, only(0x41)));
        assert!(!still_down(0x1E, 0x41, 0x41, only(0x42)));
        assert!(still_down(0x45, 0x13, 0x90, only(0x13)), "Pause sits where Windows looks for Num Lock");
        assert!(still_down(0x47, 0x24, 0x24, only(0x67)), "keypad 7, Num Lock changed while it was down");
        assert!(!still_down(0x2A, 0x10, 0xA0, only(0x10)), "right shift doesn't keep left shift down");
        assert!(still_down(0x2A, 0x10, 0xA0, only(0xA0)));
        assert!(still_down(0x7F, 0xFF, 0, only(0xFF)) && !still_down(0x7F, 0xFF, 0, only(0x41)), "unknown position");
    }

    #[test]
    fn order_and_names() {
        let mut h = Holds::default();
        h.key_down(1, 0xFF, Seen::Other("Insert"), Origin::Other, false);
        h.key_down(2, 0x41, key("ka"), Origin::Magic, false);
        h.key_down(3, 0x10, key("lshift"), Origin::Magic, false);
        h.key_down(4, 0x11, key("lctrl"), Origin::Magic, false);
        h.toggle_latch(by_id("fn"));
        h.key_down(5, 0xFF, Seen::Via(by_id("f14"), "Print Screen"), Origin::Magic, false);
        h.key_down(6, 0xFF, Seen::Via(by_id("f15"), "Scroll Lock"), Origin::Other, false);
        let names: Vec<_> = h.chips().iter().map(|c| (c.label, c.key.is_some())).collect();
        assert_eq!(
            names,
            [
                ("fn", true),
                ("Left control", true),
                ("Left shift", true),
                ("Print Screen", true),
                ("A", true),
                ("Insert", false),
                ("Scroll Lock", false)
            ]
        );
    }

    #[test]
    fn never_grows_without_end() {
        let mut h = Holds::default();
        (0..500).for_each(|i| {
            h.key_down(i, 0xFF, Seen::Other("Another key"), Origin::Other, false);
        });
        assert_eq!(h.iter().count(), MAX);
    }
}
