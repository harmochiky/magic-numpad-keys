//! Key mapping. Pure logic with no Windows calls, so every rule here has a test.
//!
//! `SLOTS` lists the keys that can be mapped and what each does out of the box. `Config` holds what
//! the user changed. `KeyRemapper` turns both into decisions for the keyboard hook.

/// A key to send, with its real scan code so apps that read scan codes see the right key.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeyOut {
    pub vk: u16,
    pub scan: u16,
    pub extended: bool,
}

const fn key(vk: u16, scan: u16, extended: bool) -> KeyOut {
    KeyOut { vk, scan, extended }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeyEvent {
    pub key: KeyOut,
    pub up: bool,
}

/// Incoming virtual-key codes.
pub mod vk {
    pub const CAPS: u32 = 0x14;
    pub const LWIN: u32 = 0x5B;
    pub const RWIN: u32 = 0x5C;
    pub const F7: u32 = 0x76;
    pub const F8: u32 = 0x77;
    pub const F9: u32 = 0x78;
    pub const F10: u32 = 0x79;
    pub const F11: u32 = 0x7A;
    pub const F12: u32 = 0x7B;
    pub const PRINT_SCREEN: u32 = 0x2C;
    pub const SCROLL_LOCK: u32 = 0x91;
    pub const PAUSE: u32 = 0x13;
    pub const F13: u32 = 0x7C;
    pub const F14: u32 = 0x7D;
    pub const F15: u32 = 0x7E;
    pub const F16: u32 = 0x7F;
    pub const F17: u32 = 0x80;
    pub const F18: u32 = 0x81;
    pub const F19: u32 = 0x82;
    pub const LCTRL: u32 = 0xA2;
    pub const RCTRL: u32 = 0xA3;
    pub const LALT: u32 = 0xA4;
    pub const RALT: u32 = 0xA5;
    pub const VOL_MUTE: u32 = 0xAD;
    pub const VOL_DOWN: u32 = 0xAE;
    pub const VOL_UP: u32 = 0xAF;
    pub const MEDIA_NEXT: u32 = 0xB0;
    pub const MEDIA_PREV: u32 = 0xB1;
    pub const MEDIA_PLAY: u32 = 0xB3;
}

const L_CTRL: KeyOut = key(0xA2, 0x1D, false);
const L_SHIFT: KeyOut = key(0xA0, 0x2A, false);
const L_WIN: KeyOut = key(0x5B, 0x5B, true);

/// Programs a key can open. Fixed targets only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum App {
    Explorer,
    Calculator,
    Notepad,
}

/// What an action sends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Out {
    /// Pressed and released together with the physical key.
    Key {
        key: KeyOut,
        repeats: bool,
    },
    /// Tapped once on press, released in reverse order.
    Combo(&'static [KeyOut]),
    Launch(App),
    /// The key is swallowed and nothing is sent.
    Nothing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    PrintScreen,
    ScrollLock,
    Pause,
    Insert,
    Menu,
    PreviousTrack,
    PlayPause,
    NextTrack,
    Mute,
    VolumeDown,
    VolumeUp,
    Explorer,
    Calculator,
    Notepad,
    TaskManager,
    Snip,
    ShowDesktop,
    TaskView,
    Ctrl,
    Alt,
    Win,
    CapsLock,
    Esc,
    Nothing,
}

impl Action {
    /// (action, id in the settings file, name on screen)
    const ALL: &'static [(Action, &'static str, &'static str)] = &[
        (Action::PrintScreen, "print-screen", "Print Screen"),
        (Action::ScrollLock, "scroll-lock", "Scroll Lock"),
        (Action::Pause, "pause", "Pause"),
        (Action::Insert, "insert", "Insert"),
        (Action::Menu, "menu", "Menu key"),
        (Action::PreviousTrack, "previous-track", "Previous track"),
        (Action::PlayPause, "play-pause", "Play/Pause"),
        (Action::NextTrack, "next-track", "Next track"),
        (Action::Mute, "mute", "Mute"),
        (Action::VolumeDown, "volume-down", "Volume down"),
        (Action::VolumeUp, "volume-up", "Volume up"),
        (Action::Explorer, "explorer", "File Explorer"),
        (Action::Calculator, "calculator", "Calculator"),
        (Action::Notepad, "notepad", "Notepad"),
        (Action::TaskManager, "task-manager", "Task Manager"),
        (Action::Snip, "snip", "Snip the screen"),
        (Action::ShowDesktop, "show-desktop", "Show desktop"),
        (Action::TaskView, "task-view", "Task View"),
        (Action::Ctrl, "ctrl", "Ctrl"),
        (Action::Alt, "alt", "Alt"),
        (Action::Win, "win", "Win"),
        (Action::CapsLock, "caps-lock", "Caps Lock"),
        (Action::Esc, "esc", "Esc"),
        (Action::Nothing, "nothing", "Nothing"),
    ];

    fn entry(self) -> &'static (Action, &'static str, &'static str) {
        Self::ALL.iter().find(|e| e.0 == self).expect("every action is listed in ALL")
    }
    pub fn id(self) -> &'static str {
        self.entry().1
    }
    pub fn name(self) -> &'static str {
        self.entry().2
    }
    pub fn from_id(id: &str) -> Option<Action> {
        Self::ALL.iter().find(|e| e.1 == id).map(|e| e.0)
    }

    pub fn out(self) -> Out {
        const TASK_MANAGER: &[KeyOut] = &[L_CTRL, L_SHIFT, key(0x1B, 0x01, false)];
        const SNIP: &[KeyOut] = &[L_WIN, L_SHIFT, key(0x53, 0x1F, false)];
        const DESKTOP: &[KeyOut] = &[L_WIN, key(0x44, 0x20, false)];
        const TASK_VIEW: &[KeyOut] = &[L_WIN, key(0x09, 0x0F, false)];
        let once = |vk, scan, ext| Out::Key { key: key(vk, scan, ext), repeats: false };
        let repeat = |vk, scan, ext| Out::Key { key: key(vk, scan, ext), repeats: true };
        match self {
            Action::PrintScreen => once(0x2C, 0x37, true),
            Action::ScrollLock => once(0x91, 0x46, false),
            Action::Pause => once(0x13, 0x45, false),
            Action::Insert => once(0x2D, 0x52, true),
            Action::Menu => once(0x5D, 0x5D, true),
            Action::PreviousTrack => once(0xB1, 0x10, true),
            Action::PlayPause => once(0xB3, 0x22, true),
            Action::NextTrack => once(0xB0, 0x19, true),
            Action::Mute => once(0xAD, 0x20, true),
            Action::VolumeDown => repeat(0xAE, 0x2E, true),
            Action::VolumeUp => repeat(0xAF, 0x30, true),
            Action::Explorer => Out::Launch(App::Explorer),
            Action::Calculator => Out::Launch(App::Calculator),
            Action::Notepad => Out::Launch(App::Notepad),
            Action::TaskManager => Out::Combo(TASK_MANAGER),
            Action::Snip => Out::Combo(SNIP),
            Action::ShowDesktop => Out::Combo(DESKTOP),
            Action::TaskView => Out::Combo(TASK_VIEW),
            Action::Ctrl => Out::Key { key: L_CTRL, repeats: false },
            Action::Alt => once(0xA4, 0x38, false),
            Action::Win => Out::Key { key: L_WIN, repeats: false },
            Action::CapsLock => once(0x14, 0x3A, false),
            Action::Esc => once(0x1B, 0x01, false),
            Action::Nothing => Out::Nothing,
        }
    }
}

/// Menu choices for a slot, in groups. The window puts a line between groups.
const KEY_CHOICES: &[&[Action]] = &[
    &[Action::PrintScreen, Action::ScrollLock, Action::Pause, Action::Insert, Action::Menu],
    &[Action::Explorer, Action::Calculator, Action::Notepad, Action::TaskManager],
    &[Action::Snip, Action::ShowDesktop, Action::TaskView],
    &[Action::PreviousTrack, Action::PlayPause, Action::NextTrack, Action::Mute, Action::VolumeDown, Action::VolumeUp],
    &[Action::Nothing],
];
const MOD_CHOICES: &[&[Action]] =
    &[&[Action::Ctrl, Action::Alt, Action::Win], &[Action::CapsLock, Action::Esc], &[Action::Nothing]];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotKind {
    /// F13-F19: always mapped.
    Extra,
    /// F7-F12: mapped while Function Lock is on. The value is the media key and the plain F key
    /// that the driver's fn combination turns back into.
    FnLock { media_vk: u32, plain: KeyOut },
    /// control, option, command and caps lock: left alone unless the user picks something.
    Modifier,
}

#[derive(Debug)]
pub struct Slot {
    /// Key id on the board, see keys.rs. Also the name in the settings file.
    pub id: &'static str,
    pub vk: u32,
    /// What Apple's driver turns the key into before the helper sees it. From `Keymap` in its
    /// Keymagic2.inf: F14 is Print Screen, F15 Scroll Lock and F16 Pause. This keyboard has no
    /// other key that sends those, so they can only be F14-F16.
    pub driver_vk: Option<u32>,
    pub kind: SlotKind,
    /// What the key does by default. For modifiers this is what Windows gets anyway.
    pub default: Action,
}

impl Slot {
    pub fn choices(&self) -> &'static [&'static [Action]] {
        if self.kind == SlotKind::Modifier { MOD_CHOICES } else { KEY_CHOICES }
    }
}

const fn extra(id: &'static str, vk: u32, driver_vk: Option<u32>, default: Action) -> Slot {
    Slot { id, vk, driver_vk, kind: SlotKind::Extra, default }
}
const fn media(id: &'static str, vk: u32, default: Action, media_vk: u32, scan: u16) -> Slot {
    Slot { id, vk, driver_vk: None, kind: SlotKind::FnLock { media_vk, plain: key(vk as u16, scan, false) }, default }
}
const fn modifier(id: &'static str, vk: u32, default: Action) -> Slot {
    Slot { id, vk, driver_vk: None, kind: SlotKind::Modifier, default }
}

pub const SLOT_COUNT: usize = 20;
pub static SLOTS: [Slot; SLOT_COUNT] = [
    extra("f13", vk::F13, None, Action::PrintScreen),
    extra("f14", vk::F14, Some(vk::PRINT_SCREEN), Action::ScrollLock),
    extra("f15", vk::F15, Some(vk::SCROLL_LOCK), Action::Pause),
    extra("f16", vk::F16, Some(vk::PAUSE), Action::Explorer),
    extra("f17", vk::F17, None, Action::Calculator),
    extra("f18", vk::F18, None, Action::Notepad),
    extra("f19", vk::F19, None, Action::TaskManager),
    media("f7", vk::F7, Action::PreviousTrack, vk::MEDIA_PREV, 0x41),
    media("f8", vk::F8, Action::PlayPause, vk::MEDIA_PLAY, 0x42),
    media("f9", vk::F9, Action::NextTrack, vk::MEDIA_NEXT, 0x43),
    media("f10", vk::F10, Action::Mute, vk::VOL_MUTE, 0x44),
    media("f11", vk::F11, Action::VolumeDown, vk::VOL_DOWN, 0x57),
    media("f12", vk::F12, Action::VolumeUp, vk::VOL_UP, 0x58),
    modifier("lctrl", vk::LCTRL, Action::Ctrl),
    modifier("lopt", vk::LALT, Action::Alt),
    modifier("lcmd", vk::LWIN, Action::Win),
    modifier("rcmd", vk::RWIN, Action::Win),
    modifier("ropt", vk::RALT, Action::Alt),
    modifier("rctrl", vk::RCTRL, Action::Ctrl),
    modifier("caps", vk::CAPS, Action::CapsLock),
];

pub fn slot_of(id: &str) -> Option<usize> {
    SLOTS.iter().position(|s| s.id == id)
}

/// What the user picked for one slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice {
    pub enabled: bool,
    pub action: Action,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    slots: [Choice; SLOT_COUNT],
}

impl Default for Config {
    fn default() -> Self {
        Config { slots: std::array::from_fn(|i| Choice { enabled: true, action: SLOTS[i].default }) }
    }
}

impl Config {
    pub fn get(&self, slot: usize) -> Choice {
        self.slots[slot]
    }
    pub fn set_action(&mut self, slot: usize, action: Action) {
        self.slots[slot].action = action;
    }
    pub fn set_enabled(&mut self, slot: usize, enabled: bool) {
        self.slots[slot].enabled = enabled;
    }
    pub fn restore(&mut self, slot: usize) {
        self.slots[slot] = Config::default().slots[slot];
    }
    pub fn is_default(&self, slot: usize) -> bool {
        self.slots[slot] == Config::default().slots[slot]
    }

    /// The action the helper performs for this slot, or None when it leaves the key alone.
    pub fn active(&self, slot: usize) -> Option<Action> {
        let c = self.slots[slot];
        let leaves_alone = SLOTS[slot].kind == SlotKind::Modifier && c.action == SLOTS[slot].default;
        (c.enabled && !leaves_alone).then_some(c.action)
    }

    /// True when command and option are swapped on both sides, so the keys follow the PC order.
    pub fn command_option_swapped(&self) -> bool {
        Self::swap_pairs().all(|(slot, action)| self.active(slot) == Some(action))
    }
    pub fn swap_command_option(&mut self, on: bool) {
        for (slot, action) in Self::swap_pairs() {
            self.restore(slot);
            if on {
                self.set_action(slot, action);
            }
        }
    }
    fn swap_pairs() -> impl Iterator<Item = (usize, Action)> {
        [("lopt", Action::Win), ("lcmd", Action::Alt), ("rcmd", Action::Alt), ("ropt", Action::Win)]
            .into_iter()
            .map(|(id, a)| (slot_of(id).expect("known slot"), a))
    }
}

#[derive(Clone, Copy, Debug)]
struct Mapping {
    from: u32,
    out: Out,
    fn_lock_only: bool,
    /// Only when Ctrl, Alt, Shift and Win are all up.
    no_modifiers: bool,
}

/// Up to this many key events come out of one decision. `release_all` is the largest user: one per
/// mapping, and there are 26 of those.
const MAX_EVENTS: usize = 32;

#[derive(Clone, Copy, Debug)]
pub struct Decision {
    pub swallow: bool,
    pub launch: Option<App>,
    buf: [KeyEvent; MAX_EVENTS],
    len: usize,
}

impl Decision {
    fn new() -> Self {
        Decision { swallow: false, launch: None, buf: [KeyEvent::default(); MAX_EVENTS], len: 0 }
    }
    fn add(&mut self, key: KeyOut, up: bool) {
        debug_assert!(self.len < MAX_EVENTS);
        if self.len < MAX_EVENTS {
            self.buf[self.len] = KeyEvent { key, up };
            self.len += 1;
        }
    }
    pub fn keys(&self) -> &[KeyEvent] {
        &self.buf[..self.len]
    }
}

#[derive(Clone, Copy)]
struct Held {
    /// None = passed through untouched.
    out: Option<Out>,
    tick: i32,
}

pub const LAUNCH_COOLDOWN_MS: i32 = 1000;
/// A "repeat" arriving this long after the last event for the key means its release was lost, for
/// example because it went to an elevated window the hook can't see. Treat it as a new press.
pub const STALE_MS: i32 = 1500;

pub struct KeyRemapper {
    pub fn_lock: bool,
    table: Vec<Mapping>,
    candidates: [bool; 256],
    held: [Option<Held>; 256],
    last_launch: [Option<i32>; 3],
}

impl KeyRemapper {
    pub fn new(config: &Config) -> Self {
        let mut r = KeyRemapper {
            fn_lock: false,
            table: Vec::new(),
            candidates: [false; 256],
            held: [None; 256],
            last_launch: [None; 3],
        };
        r.set_config(config);
        r
    }

    /// Swaps in a new config. The result lets go of every key the old one was holding down.
    pub fn set_config(&mut self, config: &Config) -> Decision {
        let held = self.held;
        let released = self.release_all();
        // A finger can still be on the key. Without this its next repeat would count as a new press.
        for (now, was) in self.held.iter_mut().zip(held) {
            *now = was.map(|h| Held { out: h.out.map(|_| Out::Nothing), ..h });
        }
        self.table.clear();
        for (i, slot) in SLOTS.iter().enumerate() {
            let Some(action) = config.active(i) else { continue };
            let out = action.out();
            let fn_lock_only = matches!(slot.kind, SlotKind::FnLock { .. });
            let no_modifiers = fn_lock_only || matches!(out, Out::Combo(_) | Out::Launch(_));
            for from in [Some(slot.vk), slot.driver_vk].into_iter().flatten() {
                self.table.push(Mapping { from, out, fn_lock_only, no_modifiers });
            }
            if let SlotKind::FnLock { media_vk, plain } = slot.kind {
                // The driver's fn + F key arrives as a media key. Turn it back into the plain F key.
                let out = Out::Key { key: plain, repeats: true };
                self.table.push(Mapping { from: media_vk, out, fn_lock_only: true, no_modifiers: false });
            }
        }
        self.candidates = [false; 256];
        for m in &self.table {
            self.candidates[m.from as usize] = true;
        }
        released
    }

    /// Fast check the hook makes before anything else.
    pub fn is_candidate(&self, vk: u32) -> bool {
        let i = vk as usize;
        i < 256 && (self.candidates[i] || self.held[i].is_some())
    }

    /// `tick` is in milliseconds, on the clock of KBDLLHOOKSTRUCT.time, which wraps around.
    pub fn on_key(&mut self, vk: u32, down: bool, from_a1843: bool, modifiers: bool, tick: i32) -> Decision {
        let mut d = Decision::new();
        if !self.is_candidate(vk) {
            return d;
        }
        let held = self.held[vk as usize];

        if !down {
            // No press on record means the hook was installed late: leave the release alone.
            let Some(h) = held else { return d };
            self.held[vk as usize] = None;
            if let Some(out) = h.out {
                d.swallow = true;
                if let Out::Key { key, .. } = out {
                    d.add(key, true);
                }
            }
            return d;
        }

        if let Some(h) = held {
            if tick.wrapping_sub(h.tick) <= STALE_MS {
                // Auto-repeat: keep doing what the first press did.
                self.held[vk as usize] = Some(Held { tick, ..h });
                if let Some(out) = h.out {
                    d.swallow = true;
                    if let Out::Key { key, repeats: true } = out {
                        d.add(key, false);
                    }
                }
                return d;
            }
            // The release was lost: close the old press before starting a new one.
            if let Some(Out::Key { key, .. }) = h.out {
                d.add(key, true);
            }
        }

        let out = self.find(vk, from_a1843, modifiers);
        self.held[vk as usize] = Some(Held { out, tick });
        let Some(out) = out else { return d };
        d.swallow = true;
        match out {
            Out::Key { key, .. } => d.add(key, false),
            Out::Combo(keys) => {
                keys.iter().for_each(|k| d.add(*k, false));
                keys.iter().rev().for_each(|k| d.add(*k, true));
            }
            Out::Launch(app) => {
                let last = &mut self.last_launch[app as usize];
                if last.is_none_or(|t| tick.wrapping_sub(t) >= LAUNCH_COOLDOWN_MS) {
                    d.launch = Some(app);
                }
                // Counted from the last press, launch or not. F16 arrives as Pause, which can go down
                // and up again and again while it is held.
                *last = Some(tick);
            }
            Out::Nothing => {}
        }
        d
    }

    /// Lets go of every key this remapper is still holding down. Call before unhooking.
    pub fn release_all(&mut self) -> Decision {
        let mut d = Decision::new();
        for h in &mut self.held {
            if let Some(Held { out: Some(Out::Key { key, .. }), .. }) = h.take() {
                d.add(key, true);
            }
        }
        d
    }

    fn find(&self, vk: u32, from_a1843: bool, modifiers: bool) -> Option<Out> {
        self.table
            .iter()
            .filter(|_| from_a1843)
            .find(|m| m.from == vk && (self.fn_lock || !m.fn_lock_only) && !(m.no_modifiers && modifiers))
            .map(|m| m.out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOWN: bool = true;
    const UP: bool = false;
    const MAGIC: bool = true;
    const OTHER: bool = false;
    const MODS: bool = true;
    const NO_MODS: bool = false;

    /// "2Cv" = vk 0x2C down, "2C^" = vk 0x2C up.
    fn seq(d: &Decision) -> String {
        let one = |e: &KeyEvent| format!("{:02X}{}", e.key.vk, if e.up { '^' } else { 'v' });
        d.keys().iter().map(one).collect::<Vec<_>>().join(" ")
    }

    #[track_caller]
    fn expect(d: Decision, swallow: bool, keys: &str, launch: Option<App>, name: &str) {
        assert_eq!((d.swallow, seq(&d).as_str(), d.launch), (swallow, keys, launch), "{name}");
    }

    fn new() -> KeyRemapper {
        KeyRemapper::new(&Config::default())
    }

    #[test]
    fn only_mapped_keys_are_looked_at() {
        let r = new();
        for (vk, name) in [
            (0x41, "letter A"),
            (0x70, "F1"),
            (0xB2, "media stop"),
            (0x1FF, "out of range"),
            (vk::LWIN, "command, until it is remapped"),
            (vk::CAPS, "caps lock, until it is remapped"),
        ] {
            assert!(!r.is_candidate(vk), "{name}");
        }
        assert!(r.is_candidate(vk::F13));
    }

    #[test]
    fn a_held_key_survives_a_config_change() {
        let mut r = new();
        let f16 = slot_of("f16").unwrap();
        r.on_key(vk::F13, DOWN, MAGIC, NO_MODS, 1000);
        r.on_key(vk::F16, DOWN, MAGIC, NO_MODS, 1000);
        let mut c = Config::default();
        c.set_enabled(f16, false);
        assert_eq!(seq(&r.set_config(&c)), "2C^", "Print Screen is let go");
        expect(r.on_key(vk::F13, DOWN, MAGIC, NO_MODS, 1030), true, "", None, "the repeat is not a new press");
        expect(r.on_key(vk::F13, UP, MAGIC, NO_MODS, 1060), true, "", None, "Windows already got the release");
        expect(r.on_key(vk::F13, DOWN, MAGIC, NO_MODS, 1200), true, "2Cv", None, "the next press works");
        assert!(r.is_candidate(vk::F16), "turned off, but the finger is still on it");
        expect(r.on_key(vk::F16, UP, MAGIC, NO_MODS, 1210), true, "", None, "its release is swallowed like its press");
        assert!(!r.is_candidate(vk::F16));
    }

    #[test]
    fn f13_to_f15() {
        let mut r = new();
        expect(r.on_key(vk::F13, DOWN, MAGIC, NO_MODS, 1000), true, "2Cv", None, "F13 press -> Print Screen down");
        expect(r.on_key(vk::F13, DOWN, MAGIC, NO_MODS, 1500), true, "", None, "auto-repeat is swallowed");
        expect(r.on_key(vk::F13, DOWN, MAGIC, NO_MODS, 1530), true, "", None, "second auto-repeat too");
        expect(r.on_key(vk::F13, UP, MAGIC, NO_MODS, 1600), true, "2C^", None, "F13 release -> Print Screen up");

        expect(r.on_key(vk::F13, DOWN, MAGIC, MODS, 2000), true, "2Cv", None, "Alt+F13 still maps, Alt stays held");
        expect(r.on_key(vk::F13, UP, MAGIC, MODS, 2100), true, "2C^", None, "Alt+F13 release");

        expect(r.on_key(vk::F14, DOWN, MAGIC, NO_MODS, 3000), true, "91v", None, "F14 -> Scroll Lock down");
        expect(r.on_key(vk::F14, UP, MAGIC, NO_MODS, 3050), true, "91^", None, "F14 -> Scroll Lock up");
        expect(r.on_key(vk::F15, DOWN, MAGIC, NO_MODS, 4000), true, "13v", None, "F15 -> Pause down");
        expect(r.on_key(vk::F15, UP, MAGIC, NO_MODS, 4050), true, "13^", None, "F15 -> Pause up");

        expect(r.on_key(vk::F13, DOWN, OTHER, NO_MODS, 5000), false, "", None, "F13 from another keyboard passes");
        expect(r.on_key(vk::F13, UP, MAGIC, NO_MODS, 5050), false, "", None, "its release passes, whatever the last key was");

        expect(r.on_key(vk::F13, DOWN, MAGIC, NO_MODS, 6000), true, "2Cv", None, "F13 press");
        expect(r.on_key(vk::F13, DOWN, MAGIC, NO_MODS, 9000), true, "2C^ 2Cv", None, "a lost release is closed first");
        expect(r.on_key(vk::F13, UP, MAGIC, NO_MODS, 9050), true, "2C^", None, "and releases normally");
        expect(r.on_key(vk::F13, UP, MAGIC, NO_MODS, 9100), false, "", None, "release with no press passes");
    }

    #[test]
    fn keys_the_driver_renames() {
        let mut r = new();
        for (from, down, up, name) in [
            (vk::PRINT_SCREEN, "91v", "91^", "F14 arrives as Print Screen -> Scroll Lock"),
            (vk::SCROLL_LOCK, "13v", "13^", "F15 arrives as Scroll Lock -> Pause"),
        ] {
            expect(r.on_key(from, DOWN, OTHER, NO_MODS, 0), false, "", None, "another keyboard keeps its own key");
            expect(r.on_key(from, UP, OTHER, NO_MODS, 10), false, "", None, "and its release");
            expect(r.on_key(from, DOWN, MAGIC, MODS, 20), true, down, None, name);
            expect(r.on_key(from, UP, MAGIC, MODS, 30), true, up, None, name);
        }
        expect(r.on_key(vk::PAUSE, DOWN, MAGIC, NO_MODS, 1000), true, "", Some(App::Explorer), "F16 arrives as Pause");
        expect(r.on_key(vk::PAUSE, UP, MAGIC, NO_MODS, 1001), true, "", None, "release");
        for t in 1..60 {
            let at = 1000 + t * 33;
            expect(r.on_key(vk::PAUSE, DOWN, MAGIC, NO_MODS, at), true, "", None, "held, as a row of short presses");
            expect(r.on_key(vk::PAUSE, UP, MAGIC, NO_MODS, at + 1), true, "", None, "release");
        }
        expect(r.on_key(vk::PAUSE, DOWN, MAGIC, NO_MODS, 5000), true, "", Some(App::Explorer), "the next real press");

        let mut c = Config::default();
        c.set_enabled(slot_of("f14").unwrap(), false);
        assert!(!KeyRemapper::new(&c).is_candidate(vk::PRINT_SCREEN), "turned off, the driver's Print Screen stays");
    }

    #[test]
    fn launches() {
        let mut r = new();
        expect(r.on_key(vk::F16, DOWN, MAGIC, NO_MODS, 0), true, "", Some(App::Explorer), "F16 -> Explorer");
        expect(r.on_key(vk::F16, DOWN, MAGIC, NO_MODS, 500), true, "", None, "holding F16 does not launch again");
        expect(r.on_key(vk::F16, UP, MAGIC, NO_MODS, 600), true, "", None, "F16 release is swallowed");
        expect(r.on_key(vk::F16, DOWN, MAGIC, NO_MODS, 700), true, "", None, "second tap inside 1 s does not launch");
        expect(r.on_key(vk::F16, UP, MAGIC, NO_MODS, 750), true, "", None, "second tap release");
        expect(r.on_key(vk::F16, DOWN, MAGIC, NO_MODS, 2000), true, "", Some(App::Explorer), "tap after 1 s launches again");
        expect(r.on_key(vk::F16, UP, MAGIC, NO_MODS, 2050), true, "", None, "release");

        expect(r.on_key(vk::F17, DOWN, MAGIC, NO_MODS, 3000), true, "", Some(App::Calculator), "F17 -> Calculator");
        expect(r.on_key(vk::F17, UP, MAGIC, NO_MODS, 3050), true, "", None, "release");
        expect(r.on_key(vk::F18, DOWN, MAGIC, NO_MODS, 3100), true, "", Some(App::Notepad), "F18 -> Notepad, own cooldown");
        expect(r.on_key(vk::F18, UP, MAGIC, NO_MODS, 3150), true, "", None, "release");

        expect(r.on_key(vk::F17, DOWN, MAGIC, MODS, 5000), false, "", None, "Ctrl+F17 passes as Ctrl+F17");
        expect(r.on_key(vk::F17, DOWN, MAGIC, NO_MODS, 5500), false, "", None, "letting go of Ctrl mid-hold does not launch");
        expect(r.on_key(vk::F17, UP, MAGIC, NO_MODS, 5600), false, "", None, "release passes");
        expect(r.on_key(vk::F18, DOWN, OTHER, NO_MODS, 6000), false, "", None, "F18 from another keyboard passes");
        expect(r.on_key(vk::F18, UP, OTHER, NO_MODS, 6050), false, "", None, "release passes");

        expect(r.on_key(vk::F16, DOWN, MAGIC, NO_MODS, 10000), true, "", Some(App::Explorer), "F16 press");
        expect(
            r.on_key(vk::F16, DOWN, MAGIC, NO_MODS, 20000),
            true,
            "",
            Some(App::Explorer),
            "press after a lost release launches",
        );
        expect(r.on_key(vk::F16, UP, MAGIC, NO_MODS, 20050), true, "", None, "release");

        let mut w = new();
        expect(
            w.on_key(vk::F16, DOWN, MAGIC, NO_MODS, i32::MAX - 100),
            true,
            "",
            Some(App::Explorer),
            "launch just before the tick wraps",
        );
        expect(w.on_key(vk::F16, UP, MAGIC, NO_MODS, i32::MAX - 50), true, "", None, "release");
        expect(
            w.on_key(vk::F16, DOWN, MAGIC, NO_MODS, i32::MIN + 2000),
            true,
            "",
            Some(App::Explorer),
            "cooldown survives the wrap",
        );
    }

    #[test]
    fn task_manager() {
        let mut r = new();
        expect(r.on_key(vk::F19, DOWN, MAGIC, NO_MODS, 0), true, "A2v A0v 1Bv 1B^ A0^ A2^", None, "F19 -> Ctrl+Shift+Esc tap");
        expect(r.on_key(vk::F19, DOWN, MAGIC, NO_MODS, 500), true, "", None, "holding F19 does not repeat it");
        expect(r.on_key(vk::F19, UP, MAGIC, NO_MODS, 600), true, "", None, "F19 release is swallowed");
        expect(r.on_key(vk::F19, DOWN, MAGIC, MODS, 1000), false, "", None, "Alt+F19 passes");
        expect(r.on_key(vk::F19, UP, MAGIC, MODS, 1050), false, "", None, "release passes");
    }

    #[test]
    fn function_lock() {
        let mut r = new();
        expect(r.on_key(vk::F11, DOWN, MAGIC, NO_MODS, 0), false, "", None, "off: F11 passes");
        expect(r.on_key(vk::F11, UP, MAGIC, NO_MODS, 50), false, "", None, "off: F11 release passes");
        expect(r.on_key(vk::MEDIA_PLAY, DOWN, MAGIC, NO_MODS, 100), false, "", None, "off: fn+F8 play passes");
        expect(r.on_key(vk::MEDIA_PLAY, UP, MAGIC, NO_MODS, 150), false, "", None, "release passes");

        // Every pair, both ways, so a mixed-up row in the table can't slip through.
        let mut all = new();
        all.fn_lock = true;
        let f_keys = [vk::F7, vk::F8, vk::F9, vk::F10, vk::F11, vk::F12];
        let media = [vk::MEDIA_PREV, vk::MEDIA_PLAY, vk::MEDIA_NEXT, vk::VOL_MUTE, vk::VOL_DOWN, vk::VOL_UP];
        for (f, m) in f_keys.into_iter().zip(media) {
            let down = |vk| format!("{vk:02X}v");
            let up = |vk| format!("{vk:02X}^");
            expect(all.on_key(f, DOWN, MAGIC, NO_MODS, 0), true, &down(m), None, "F key -> its media key");
            expect(all.on_key(f, UP, MAGIC, NO_MODS, 50), true, &up(m), None, "F key release");
            expect(all.on_key(m, DOWN, MAGIC, NO_MODS, 100), true, &down(f), None, "fn + F key -> F key");
            expect(all.on_key(m, UP, MAGIC, NO_MODS, 150), true, &up(f), None, "fn + F key release");
        }

        r.fn_lock = true;
        expect(r.on_key(vk::F11, DOWN, MAGIC, NO_MODS, 1000), true, "AEv", None, "on: F11 -> volume down");
        expect(r.on_key(vk::F11, DOWN, MAGIC, NO_MODS, 1500), true, "AEv", None, "holding F11 keeps lowering volume");
        expect(r.on_key(vk::F11, UP, MAGIC, NO_MODS, 1600), true, "AE^", None, "F11 release");
        expect(r.on_key(vk::F7, DOWN, MAGIC, NO_MODS, 2000), true, "B1v", None, "on: F7 -> previous track");
        expect(r.on_key(vk::F7, DOWN, MAGIC, NO_MODS, 2500), true, "", None, "holding F7 does not skip again");
        expect(r.on_key(vk::F7, UP, MAGIC, NO_MODS, 2600), true, "B1^", None, "F7 release");
        expect(r.on_key(vk::F10, DOWN, MAGIC, NO_MODS, 2700), true, "ADv", None, "on: F10 -> mute");
        expect(r.on_key(vk::F10, DOWN, MAGIC, NO_MODS, 3200), true, "", None, "holding F10 does not toggle mute again");
        expect(r.on_key(vk::F10, UP, MAGIC, NO_MODS, 3300), true, "AD^", None, "F10 release");

        expect(r.on_key(vk::F7, DOWN, MAGIC, MODS, 4000), false, "", None, "on: Ctrl+F7 stays Ctrl+F7");
        expect(r.on_key(vk::F7, UP, MAGIC, MODS, 4050), false, "", None, "release passes");
        expect(r.on_key(vk::F12, DOWN, OTHER, NO_MODS, 4100), false, "", None, "on: F12 from another keyboard passes");
        expect(r.on_key(vk::F12, UP, OTHER, NO_MODS, 4150), false, "", None, "release passes");
        expect(r.on_key(vk::VOL_UP, DOWN, MAGIC, MODS, 5100), true, "7Bv", None, "on: Shift+fn+F12 -> Shift+F12");
        expect(r.on_key(vk::VOL_UP, UP, MAGIC, MODS, 5150), true, "7B^", None, "release");

        expect(r.on_key(vk::F12, DOWN, MAGIC, NO_MODS, 6000), true, "AFv", None, "F12 -> volume up");
        r.fn_lock = false;
        expect(
            r.on_key(vk::F12, DOWN, MAGIC, NO_MODS, 6500),
            true,
            "AFv",
            None,
            "turning it off mid-hold keeps the press consistent",
        );
        expect(r.on_key(vk::F12, UP, MAGIC, NO_MODS, 6600), true, "AF^", None, "and the release still lifts volume up");
        expect(r.on_key(vk::F12, DOWN, MAGIC, NO_MODS, 7000), false, "", None, "the next F12 press is plain F12");
        expect(r.on_key(vk::F12, UP, MAGIC, NO_MODS, 7050), false, "", None, "release passes");
    }

    #[test]
    fn releases() {
        let mut r = new();
        r.fn_lock = true;
        expect(r.on_key(vk::F14, DOWN, MAGIC, NO_MODS, 0), true, "91v", None, "F14 held");
        expect(r.on_key(vk::F11, DOWN, MAGIC, NO_MODS, 10), true, "AEv", None, "F11 held");
        expect(r.on_key(vk::F16, DOWN, MAGIC, NO_MODS, 20), true, "", Some(App::Explorer), "F16 held");
        expect(r.release_all(), false, "AE^ 91^", None, "pause and exit let go of every key they pressed");
        expect(r.on_key(vk::F14, UP, MAGIC, NO_MODS, 100), false, "", None, "the later physical release passes");
        expect(r.on_key(vk::F16, UP, MAGIC, NO_MODS, 110), false, "", None, "F16 release passes after reset");
        assert!(r.release_all().keys().is_empty(), "nothing left to release");
        expect(r.on_key(0x41, DOWN, MAGIC, NO_MODS, 200), false, "", None, "normal typing passes");
    }

    #[test]
    fn every_key_held_at_once_can_be_released() {
        let mut c = Config::default();
        for i in 0..SLOT_COUNT {
            c.set_action(i, if SLOTS[i].default == Action::Esc { Action::Alt } else { Action::Esc });
        }
        let mut r = KeyRemapper::new(&c);
        r.fn_lock = true;
        let froms: Vec<u32> = r.table.iter().map(|m| m.from).collect();
        froms.iter().for_each(|vk| assert!(r.on_key(*vk, DOWN, MAGIC, NO_MODS, 0).swallow));
        assert_eq!(r.release_all().keys().len(), froms.len());
    }

    #[test]
    fn customised_and_disabled_keys() {
        let f = |id| slot_of(id).unwrap();
        let mut c = Config::default();
        c.set_action(f("f13"), Action::Calculator);
        c.set_enabled(f("f14"), false);
        c.set_action(f("f15"), Action::Nothing);
        c.set_action(f("f16"), Action::PrintScreen);
        c.set_enabled(f("f8"), false);
        c.set_action(f("f9"), Action::Snip);
        let mut r = KeyRemapper::new(&c);
        r.fn_lock = true;
        expect(r.on_key(vk::F13, DOWN, MAGIC, NO_MODS, 0), true, "", Some(App::Calculator), "F13 opens Calculator");
        expect(r.on_key(vk::F13, UP, MAGIC, NO_MODS, 10), true, "", None, "release is swallowed");
        expect(r.on_key(vk::F13, DOWN, MAGIC, MODS, 20), false, "", None, "an app key needs modifiers up");
        expect(r.on_key(vk::F14, DOWN, MAGIC, NO_MODS, 30), false, "", None, "a disabled key passes");
        expect(r.on_key(vk::F15, DOWN, MAGIC, MODS, 40), true, "", None, "Nothing blocks the key");
        expect(r.on_key(vk::F15, UP, MAGIC, MODS, 50), true, "", None, "and its release");
        expect(r.on_key(vk::F16, DOWN, MAGIC, MODS, 60), true, "2Cv", None, "a plain key keeps modifiers");
        expect(r.on_key(vk::F8, DOWN, MAGIC, NO_MODS, 70), false, "", None, "disabled F8 stays F8 under Function Lock");
        expect(r.on_key(vk::MEDIA_PLAY, DOWN, MAGIC, NO_MODS, 80), false, "", None, "and fn+F8 stays Play/Pause");
        expect(r.on_key(vk::F9, DOWN, MAGIC, NO_MODS, 90), true, "5Bv A0v 53v 53^ A0^ 5B^", None, "F9 snips");
        expect(r.on_key(vk::MEDIA_NEXT, DOWN, MAGIC, NO_MODS, 95), true, "78v", None, "fn+F9 is still F9");
    }

    #[test]
    fn modifiers() {
        let mut c = Config::default();
        c.swap_command_option(true);
        assert!(c.command_option_swapped());
        let mut r = KeyRemapper::new(&c);
        expect(r.on_key(vk::LWIN, DOWN, MAGIC, MODS, 0), true, "A4v", None, "command -> Alt");
        expect(r.on_key(vk::LWIN, DOWN, MAGIC, MODS, 500), true, "", None, "holding it doesn't repeat");
        expect(r.on_key(vk::LALT, DOWN, MAGIC, MODS, 600), true, "5Bv", None, "option -> Win");
        expect(r.on_key(vk::LWIN, UP, MAGIC, MODS, 700), true, "A4^", None, "command release");
        expect(r.on_key(vk::LALT, UP, OTHER, NO_MODS, 800), true, "5B^", None, "option release, whoever typed last");
        expect(r.on_key(vk::LWIN, DOWN, OTHER, NO_MODS, 900), false, "", None, "another keyboard's Win key is left alone");
        assert!(!r.is_candidate(vk::LCTRL), "control is not looked at");
        c.swap_command_option(false);
        assert_eq!(c, Config::default());
    }

    #[test]
    fn changing_the_config_lets_go_of_held_keys() {
        let mut c = Config::default();
        c.swap_command_option(true);
        let mut r = KeyRemapper::new(&c);
        r.on_key(vk::LWIN, DOWN, MAGIC, NO_MODS, 0);
        assert_eq!(seq(&r.set_config(&Config::default())), "A4^");
        expect(r.on_key(vk::LWIN, UP, MAGIC, NO_MODS, 50), true, "", None, "Windows never saw the press, so it gets no release");
    }

    #[test]
    fn slots_and_actions_are_consistent() {
        for s in &SLOTS {
            assert!(s.choices().concat().contains(&s.default), "{} offers its own default", s.id);
            for a in s.choices().concat() {
                assert_eq!(Action::from_id(a.id()), Some(a));
            }
        }
        assert_eq!(Action::from_id("format-disk"), None);
    }
}
