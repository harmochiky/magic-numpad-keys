//! The A1843, US ANSI, measured on Apple's MQ052 product photo. Ported from docs/ui/app.js.
//! Every number is a photo pixel. The chassis is 1980 x 540. Caps sit on an 89.85 x 87.4 grid,
//! 79 x 77 for a 1u cap, with a 10.85 gap.

use crate::icons::Icon;
use std::sync::OnceLock;

pub const CHASSIS_W: f32 = 1980.0;
pub const CHASSIS_H: f32 = 540.0;
pub const CHASSIS_R: f32 = 24.0;
pub const CAP_R: f32 = 9.0;
pub const X0: f32 = 14.0;
pub const Y0: f32 = 13.0;
const PX: f32 = 89.85;
const PY: f32 = 87.4;
const GAP: f32 = 10.85;
const CAP_H: f32 = 77.0;
const NAV_U: f32 = 14.68;
const PAD_U: f32 = 17.86;
/// 100% draws the chassis at 960 x 262 logical pixels.
pub const BASE_SCALE: f32 = 960.0 / CHASSIS_W;

/// Index into `all()`.
pub type K = u8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cluster {
    Function,
    Typing,
    Navigation,
    Keypad,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    System,
    Apps,
    Media,
    Function,
    Modifiers,
    Navigation,
    Keypad,
    Typing,
}

impl Group {
    pub const ALL: [Group; 8] = [
        Group::System,
        Group::Apps,
        Group::Media,
        Group::Function,
        Group::Modifiers,
        Group::Navigation,
        Group::Keypad,
        Group::Typing,
    ];
    pub fn title(self) -> &'static str {
        match self {
            Group::System => "System keys",
            Group::Apps => "App keys",
            Group::Media => "Media keys",
            Group::Function => "Function keys",
            Group::Modifiers => "Modifiers",
            Group::Navigation => "Navigation",
            Group::Keypad => "Keypad",
            Group::Typing => "Typing keys",
        }
    }
    pub fn range(self) -> &'static str {
        match self {
            Group::System => "F13-F15",
            Group::Apps => "F16-F19",
            Group::Media => "F7-F12",
            Group::Function => "esc, F1-F6, eject",
            _ => "",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// What is printed on a cap, and where.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Legend {
    Blank,
    /// One large character in the middle.
    Big(&'static str),
    /// Two characters, one above the other.
    Dual(&'static str, &'static str),
    /// A word in the bottom left or bottom right corner.
    Corner(&'static str, Side),
    /// A word in the middle.
    Word(&'static str),
    /// Two words in the middle, one above the other.
    Lines(&'static str, &'static str),
    /// A symbol above a word, both centred.
    IconWord(Icon, &'static str),
    /// A symbol at the top and a word at the bottom, on one side.
    Modifier(&'static str, Icon, Side),
    /// The F label, with a symbol above it on some keys.
    FKey(&'static str, Option<Icon>),
    Symbol(Icon),
    Arrow(Icon),
    /// The word at the bottom centre: keypad enter.
    Low(&'static str),
}

#[derive(Debug)]
pub struct Key {
    pub id: &'static str,
    pub name: &'static str,
    pub cluster: Cluster,
    pub group: Group,
    pub legend: Legend,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// The cap dips a little, which shows as a shade at the top. Flat caps don't have it.
    pub dished: bool,
    /// Raised bar on F, J and keypad 5.
    pub bump: bool,
}

pub fn all() -> &'static [Key] {
    static KEYS: OnceLock<Vec<Key>> = OnceLock::new();
    KEYS.get_or_init(build)
}
pub fn get(k: K) -> &'static Key {
    &all()[k as usize]
}
pub fn find(id: &str) -> Option<K> {
    all().iter().position(|k| k.id == id).map(|i| i as K)
}
/// For ids written in the source.
pub fn by_id(id: &str) -> K {
    find(id).unwrap_or_else(|| panic!("no key called {id}"))
}

fn build() -> Vec<Key> {
    use Cluster::*;
    use Icon::*;
    use Legend::*;
    let mut v: Vec<Key> = Vec::with_capacity(109);

    let mut add = |id, name, cluster, group, legend, u: f32, row: u8, wide: f32| {
        let dished = matches!(legend, Big(_) | Dual(..) | Word(_) | Lines(..) | IconWord(..))
            && !matches!(id, "grave" | "bslash" | "np0" | "npdot");
        v.push(Key {
            id,
            name,
            cluster,
            group,
            legend,
            x: X0 + u * PX,
            y: Y0 + f32::from(row) * PY,
            w: wide * PX - GAP,
            h: if id == "npenter" { PY + CAP_H } else { CAP_H },
            dished,
            bump: matches!(id, "kf" | "kj" | "np5"),
        });
    };

    // Row 0: esc, F1-F12 and eject across the typing block. All six rows are full height.
    add("esc", "esc", Function, Group::Function, Corner("esc", Side::Left), 0.0, 0, 1.5);
    let f_row: [(&str, &str, Option<Icon>); 12] = [
        ("f1", "F1", Some(SunSmall)),
        ("f2", "F2", Some(SunLarge)),
        ("f3", "F3", Some(MissionControl)),
        ("f4", "F4", Some(Launchpad)),
        ("f5", "F5", None),
        ("f6", "F6", None),
        ("f7", "F7", Some(Rewind)),
        ("f8", "F8", Some(PlayPause)),
        ("f9", "F9", Some(Forward)),
        ("f10", "F10", Some(MuteSpeaker)),
        ("f11", "F11", Some(SpeakerLow)),
        ("f12", "F12", Some(SpeakerHigh)),
    ];
    for (i, (id, name, icon)) in f_row.into_iter().enumerate() {
        let group = if i >= 6 { Group::Media } else { Group::Function };
        add(id, name, Function, group, Legend::FKey(name, icon), 1.5 + i as f32, 0, 1.0);
    }
    add("eject", "eject", Function, Group::Function, Symbol(Eject), 13.5, 0, 1.0);
    for (i, (id, name)) in [("f13", "F13"), ("f14", "F14"), ("f15", "F15")].into_iter().enumerate() {
        add(id, name, Function, Group::System, Legend::FKey(name, None), NAV_U + i as f32, 0, 1.0);
    }
    for (i, (id, name)) in [("f16", "F16"), ("f17", "F17"), ("f18", "F18"), ("f19", "F19")].into_iter().enumerate() {
        add(id, name, Function, Group::Apps, Legend::FKey(name, None), PAD_U + i as f32, 0, 1.0);
    }

    // Typing block. Each row is (id, width, legend, name); modifiers get their own group below.
    type Row = &'static [(&'static str, f32, Legend, &'static str)];
    const NUMBERS: Row = &[
        ("grave", 1.0, Dual("~", "`"), "`"),
        ("d1", 1.0, Dual("!", "1"), "1"),
        ("d2", 1.0, Dual("@", "2"), "2"),
        ("d3", 1.0, Dual("#", "3"), "3"),
        ("d4", 1.0, Dual("$", "4"), "4"),
        ("d5", 1.0, Dual("%", "5"), "5"),
        ("d6", 1.0, Dual("^", "6"), "6"),
        ("d7", 1.0, Dual("&", "7"), "7"),
        ("d8", 1.0, Dual("*", "8"), "8"),
        ("d9", 1.0, Dual("(", "9"), "9"),
        ("d0", 1.0, Dual(")", "0"), "0"),
        ("minus", 1.0, Dual("_", "-"), "-"),
        ("equal", 1.0, Dual("+", "="), "="),
        ("bksp", 1.5, Corner("delete", Side::Right), "delete"),
    ];
    const TOP: Row = &[
        ("tab", 1.5, Corner("tab", Side::Left), "tab"),
        ("kq", 1.0, Big("Q"), "Q"),
        ("kw", 1.0, Big("W"), "W"),
        ("ke", 1.0, Big("E"), "E"),
        ("kr", 1.0, Big("R"), "R"),
        ("kt", 1.0, Big("T"), "T"),
        ("ky", 1.0, Big("Y"), "Y"),
        ("ku", 1.0, Big("U"), "U"),
        ("ki", 1.0, Big("I"), "I"),
        ("ko", 1.0, Big("O"), "O"),
        ("kp", 1.0, Big("P"), "P"),
        ("lbr", 1.0, Dual("{", "["), "["),
        ("rbr", 1.0, Dual("}", "]"), "]"),
        ("bslash", 1.0, Dual("|", "\\"), "\\"),
    ];
    const HOME: Row = &[
        ("caps", 1.75, Corner("caps lock", Side::Left), "caps lock"),
        ("ka", 1.0, Big("A"), "A"),
        ("ks", 1.0, Big("S"), "S"),
        ("kd", 1.0, Big("D"), "D"),
        ("kf", 1.0, Big("F"), "F"),
        ("kg", 1.0, Big("G"), "G"),
        ("kh", 1.0, Big("H"), "H"),
        ("kj", 1.0, Big("J"), "J"),
        ("kk", 1.0, Big("K"), "K"),
        ("kl", 1.0, Big("L"), "L"),
        ("semi", 1.0, Dual(":", ";"), ";"),
        ("quote", 1.0, Dual("\"", "'"), "'"),
        ("enter", 1.75, Corner("return", Side::Right), "return"),
    ];
    const BOTTOM: Row = &[
        ("lshift", 2.25, Corner("shift", Side::Left), "Left shift"),
        ("kz", 1.0, Big("Z"), "Z"),
        ("kx", 1.0, Big("X"), "X"),
        ("kc", 1.0, Big("C"), "C"),
        ("kv", 1.0, Big("V"), "V"),
        ("kb", 1.0, Big("B"), "B"),
        ("kn", 1.0, Big("N"), "N"),
        ("km", 1.0, Big("M"), "M"),
        ("comma", 1.0, Dual("<", ","), ","),
        ("period", 1.0, Dual(">", "."), "."),
        ("slash", 1.0, Dual("?", "/"), "/"),
        ("rshift", 2.25, Corner("shift", Side::Right), "Right shift"),
    ];
    // control carries its symbol at the outer corner, option and command toward the space bar.
    const SPACE: Row = &[
        ("lctrl", 1.5, Modifier("control", Control, Side::Left), "Left control"),
        ("lopt", 1.25, Modifier("option", OptionKey, Side::Right), "Left option"),
        ("lcmd", 1.5, Modifier("command", Command, Side::Right), "Left command"),
        ("space", 6.0, Blank, "space"),
        ("rcmd", 1.5, Modifier("command", Command, Side::Left), "Right command"),
        ("ropt", 1.25, Modifier("option", OptionKey, Side::Left), "Right option"),
        ("rctrl", 1.5, Modifier("control", Control, Side::Right), "Right control"),
    ];
    for (r, row) in [NUMBERS, TOP, HOME, BOTTOM, SPACE].into_iter().enumerate() {
        let mut u = 0.0;
        for &(id, wide, legend, name) in row {
            let group = match id {
                "caps" | "lshift" | "rshift" | "lctrl" | "lopt" | "lcmd" | "rcmd" | "ropt" | "rctrl" => Group::Modifiers,
                _ => Group::Typing,
            };
            add(id, name, Typing, group, legend, u, r as u8 + 1, wide);
            u += wide;
        }
    }

    // Navigation block and the inverted T.
    let nav = Group::Navigation;
    add("fn", "fn", Navigation, Group::Modifiers, Word("fn"), NAV_U, 1, 1.0);
    add("home", "home", Navigation, nav, Word("home"), NAV_U + 1.0, 1, 1.0);
    add("pgup", "page up", Navigation, nav, Lines("page", "up"), NAV_U + 2.0, 1, 1.0);
    add("del", "Forward delete", Navigation, nav, IconWord(ForwardDelete, "delete"), NAV_U, 2, 1.0);
    add("end", "end", Navigation, nav, Word("end"), NAV_U + 1.0, 2, 1.0);
    add("pgdn", "page down", Navigation, nav, Lines("page", "down"), NAV_U + 2.0, 2, 1.0);
    add("up", "Up arrow", Navigation, nav, Arrow(ArrowUp), NAV_U + 1.0, 4, 1.0);
    add("left", "Left arrow", Navigation, nav, Arrow(ArrowLeft), NAV_U, 5, 1.0);
    add("down", "Down arrow", Navigation, nav, Arrow(ArrowDown), NAV_U + 1.0, 5, 1.0);
    add("right", "Right arrow", Navigation, nav, Arrow(ArrowRight), NAV_U + 2.0, 5, 1.0);

    // Numeric keypad.
    let pad: [(&str, &str, Legend, f32, u8, f32); 18] = [
        ("clear", "clear", Word("clear"), 0.0, 1, 1.0),
        ("npeq", "Numpad =", Big("="), 1.0, 1, 1.0),
        ("npdiv", "Numpad /", Big("/"), 2.0, 1, 1.0),
        ("npmul", "Numpad *", Big("*"), 3.0, 1, 1.0),
        ("np7", "Numpad 7", Big("7"), 0.0, 2, 1.0),
        ("np8", "Numpad 8", Big("8"), 1.0, 2, 1.0),
        ("np9", "Numpad 9", Big("9"), 2.0, 2, 1.0),
        ("npsub", "Numpad -", Big("\u{2212}"), 3.0, 2, 1.0),
        ("np4", "Numpad 4", Big("4"), 0.0, 3, 1.0),
        ("np5", "Numpad 5", Big("5"), 1.0, 3, 1.0),
        ("np6", "Numpad 6", Big("6"), 2.0, 3, 1.0),
        ("npadd", "Numpad +", Big("+"), 3.0, 3, 1.0),
        ("np1", "Numpad 1", Big("1"), 0.0, 4, 1.0),
        ("np2", "Numpad 2", Big("2"), 1.0, 4, 1.0),
        ("np3", "Numpad 3", Big("3"), 2.0, 4, 1.0),
        ("npenter", "Numpad enter", Low("enter"), 3.0, 4, 1.0),
        ("np0", "Numpad 0", Big("0"), 0.0, 5, 2.0),
        ("npdot", "Numpad .", Big("."), 2.0, 5, 1.0),
    ];
    for (id, name, legend, u, row, wide) in pad {
        add(id, name, Keypad, Group::Keypad, legend, PAD_U + u, row, wide);
    }
    v
}

/// A key the user pressed, as far as Windows can tell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seen {
    Key(K),
    /// It arrived as another key, because the driver or the helper changed it on the way.
    Via(K, &'static str),
    /// Not a key on this keyboard.
    Other(&'static str),
}

/// Finds the physical key for a Windows key message. Scan codes come first, because they follow the
/// position on the board and not the keyboard layout in Windows.
pub fn from_windows(vk: u32, scan: u8, extended: bool) -> Seen {
    let via = |id, name| Seen::Via(by_id(id), name);
    match vk {
        // Apple's driver sends these for F14-F16.
        0x2C => return via("f14", "Print Screen"),
        0x91 => return via("f15", "Scroll Lock"),
        0x13 => return via("f16", "Pause"),
        0xB1 => return via("f7", "Previous track"),
        0xB3 => return via("f8", "Play/Pause"),
        0xB0 => return via("f9", "Next track"),
        0xAD => return via("f10", "Mute"),
        0xAE => return via("f11", "Volume down"),
        0xAF => return via("f12", "Volume up"),
        0x2D if extended => return Seen::Other("Insert"),
        0x5D => return Seen::Other("Menu key"),
        0x70..=0x82 => {
            const F: [&str; 19] = [
                "f1", "f2", "f3", "f4", "f5", "f6", "f7", "f8", "f9", "f10", "f11", "f12", "f13", "f14", "f15", "f16", "f17",
                "f18", "f19",
            ];
            return Seen::Key(by_id(F[(vk - 0x70) as usize]));
        }
        _ => {}
    }
    by_scan(scan, extended).or_else(|| by_vk(vk)).map_or(Seen::Other("Another key"), |id| Seen::Key(by_id(id)))
}

/// Finds the physical key for one the hook swallowed. It only takes these from the A1843, so a key
/// the driver renamed is simply that key.
pub fn from_hook(vk: u32) -> Seen {
    match crate::mapping::SLOTS.iter().find(|s| s.driver_vk == Some(vk)) {
        Some(s) => Seen::Key(by_id(s.id)),
        None => from_windows(vk, 0, false),
    }
}

fn by_scan(scan: u8, extended: bool) -> Option<&'static str> {
    if extended {
        return Some(match scan {
            0x1C => "npenter",
            0x1D => "rctrl",
            0x35 => "npdiv",
            0x36 => "rshift",
            0x38 => "ropt",
            0x45 => "clear",
            0x47 => "home",
            0x48 => "up",
            0x49 => "pgup",
            0x4B => "left",
            0x4D => "right",
            0x4F => "end",
            0x50 => "down",
            0x51 => "pgdn",
            0x53 => "del",
            0x5B => "lcmd",
            0x5C => "rcmd",
            _ => return None,
        });
    }
    // Scan codes 0x01-0x53 in order. Empty = not on this keyboard, or handled above.
    const PLAIN: [&str; 0x53] = [
        "esc", "d1", "d2", "d3", "d4", "d5", "d6", "d7", "d8", "d9", "d0", "minus", "equal", "bksp", "tab", "kq", "kw", "ke",
        "kr", "kt", "ky", "ku", "ki", "ko", "kp", "lbr", "rbr", "enter", "lctrl", "ka", "ks", "kd", "kf", "kg", "kh", "kj", "kk",
        "kl", "semi", "quote", "grave", "lshift", "bslash", "kz", "kx", "kc", "kv", "kb", "kn", "km", "comma", "period", "slash",
        "rshift", "npmul", "lopt", "space", "caps", "f1", "f2", "f3", "f4", "f5", "f6", "f7", "f8", "f9", "f10", "clear", "",
        "np7", "np8", "np9", "npsub", "np4", "np5", "np6", "npadd", "np1", "np2", "np3", "np0", "npdot",
    ];
    match scan {
        0x57 => Some("f11"),
        0x58 => Some("f12"),
        0x59 => Some("npeq"),
        _ => PLAIN.get(usize::from(scan).checked_sub(1)?).copied().filter(|s| !s.is_empty()),
    }
}

// For keys that arrive without a scan code: the hook's hand-over, and software that leaves it out.
fn by_vk(vk: u32) -> Option<&'static str> {
    Some(match vk {
        0x14 => "caps",
        0x5B => "lcmd",
        0x5C => "rcmd",
        0xA0 => "lshift",
        0xA1 => "rshift",
        0xA2 => "lctrl",
        0xA3 => "rctrl",
        0xA4 => "lopt",
        0xA5 => "ropt",
        0x90 => "clear",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_matches_the_prototype() {
        assert_eq!(all().len(), 109);
        let near = |a: f32, b: f32| (a - b).abs() < 0.02;
        for (id, x, y, w, h) in [
            ("esc", 14.0, 13.0, 123.92, 77.0),
            ("f13", 1333.0, 13.0, 79.0, 77.0),
            ("f19", 1888.27, 13.0, 79.0, 77.0),
            ("bksp", 1182.05, 100.4, 123.92, 77.0),
            ("rshift", 1114.66, 362.6, 191.31, 77.0),
            ("space", 395.86, 450.0, 528.25, 77.0),
            ("npenter", 1888.27, 362.6, 79.0, 164.4),
            ("np0", 1618.72, 450.0, 168.85, 77.0),
        ] {
            let k = get(by_id(id));
            assert!(near(k.x, x) && near(k.y, y) && near(k.w, w) && near(k.h, h), "{k:?}");
        }
        for k in all() {
            assert!(k.x >= X0 && k.y >= Y0 && k.x + k.w < CHASSIS_W && k.y + k.h < CHASSIS_H, "{} is on the chassis", k.id);
        }
    }

    #[test]
    fn keys_never_overlap() {
        for (i, a) in all().iter().enumerate() {
            for b in &all()[i + 1..] {
                let apart = a.x + a.w < b.x || b.x + b.w < a.x || a.y + a.h < b.y || b.y + b.h < a.y;
                assert!(apart, "{} and {}", a.id, b.id);
                assert_ne!(a.id, b.id);
            }
        }
    }

    #[test]
    fn windows_keys_find_their_cap() {
        let k = |id| Seen::Key(by_id(id));
        for (vk, scan, ext, want) in [
            (0x41, 0x1E, false, k("ka")),
            (0x10, 0x2A, false, k("lshift")),
            (0x10, 0x36, false, k("rshift")),
            (0x11, 0x1D, false, k("lctrl")),
            (0x11, 0x1D, true, k("rctrl")),
            (0x12, 0x38, true, k("ropt")),
            (0x5B, 0x5B, true, k("lcmd")),
            (0x0D, 0x1C, false, k("enter")),
            (0x0D, 0x1C, true, k("npenter")),
            (0x24, 0x47, true, k("home")),
            (0x24, 0x47, false, k("np7")), // Num Lock off
            (0x67, 0x47, false, k("np7")),
            (0x6E, 0x53, false, k("npdot")),
            (0x90, 0x45, true, k("clear")),
            (0x79, 0x44, false, k("f10")),
            (0x82, 0x6A, false, k("f19")),
            (0x7C, 0, false, k("f13")),
            (0x5B, 0, false, k("lcmd")),
            (0x14, 0x3A, false, k("caps")),
            (0xBB, 0x59, false, k("npeq")),
            (0x13, 0x45, false, Seen::Via(by_id("f16"), "Pause")),
            (0xB3, 0x22, true, Seen::Via(by_id("f8"), "Play/Pause")),
            (0x2D, 0x52, true, Seen::Other("Insert")),
            (0xE2, 0x56, false, Seen::Other("Another key")),
        ] {
            assert_eq!(from_windows(vk, scan, ext), want, "vk {vk:#x} scan {scan:#x} extended {ext}");
        }
        for (vk, want) in [
            (0x2C, k("f14")),
            (0x91, k("f15")),
            (0x13, k("f16")),
            (0x7C, k("f13")),
            (0x80, k("f17")),
            (0xB3, Seen::Via(by_id("f8"), "Play/Pause")),
        ] {
            assert_eq!(from_hook(vk), want, "swallowed {vk:#x}");
        }
    }
}
