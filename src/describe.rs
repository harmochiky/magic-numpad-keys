//! What each key does, in words. Helper rows are read from the mapping config, so they can't drift
//! from what the hook does. Driver rows come from setup/Read me.txt and still need a hand check.

use crate::holds::{Hold, Modifier, Origin, effective_modifier, physical_modifier};
use crate::icons::Icon;
use crate::keys::{self, Group, K, Legend};
use crate::mapping::{Action, Config, Out, SLOTS, SlotKind, slot_of};

/// Who decides what a key does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    Helper,
    Driver,
    Pass,
    /// It arrived as something else, probably from this key.
    Received,
}

impl By {
    pub fn text(self) -> &'static str {
        match self {
            By::Helper => "Helper",
            By::Driver => "Apple driver",
            By::Pass => "Unchanged",
            By::Received => "Received",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Info {
    pub by: By,
    pub windows_gets: String,
    pub result: String,
    pub detail: String,
    pub when: &'static str,
    /// F7-F12: [Fn Lock, key alone, with fn] for off and on.
    pub table: Option<[[&'static str; 3]; 2]>,
    /// Set for keys the user can change.
    pub slot: Option<usize>,
    pub customised: bool,
    pub turned_off: bool,
}

/// The name Windows uses for a key it gets unchanged.
fn windows_name(k: K) -> &'static str {
    let key = keys::get(k);
    match key.id {
        "esc" => "Esc",
        "bksp" => "Backspace",
        "tab" => "Tab",
        "caps" => "Caps Lock",
        "enter" => "Enter",
        "lshift" => "Left Shift",
        "rshift" => "Right Shift",
        "lctrl" => "Left Ctrl",
        "rctrl" => "Right Ctrl",
        "lopt" => "Left Alt",
        "ropt" => "Right Alt",
        "lcmd" => "Left Windows",
        "rcmd" => "Right Windows",
        "space" => "Space",
        "home" => "Home",
        "end" => "End",
        "pgup" => "Page Up",
        "pgdn" => "Page Down",
        "del" => "Delete",
        "up" => "Up",
        "down" => "Down",
        "left" => "Left",
        "right" => "Right",
        "clear" => "Num Lock",
        "npenter" => "Numpad Enter",
        "npeq" => "Driver decides",
        "fn" => "Nothing on its own",
        "eject" => "Nothing the helper sees",
        // Apple's driver renames these, see `Slot::driver_vk`.
        "f14" => "Print Screen",
        "f15" => "Scroll Lock",
        "f16" => "Pause",
        _ => key.name,
    }
}

fn action_detail(a: Action) -> &'static str {
    match a {
        Action::TaskManager => "Sends Ctrl + Shift + Esc once per press.",
        Action::Snip => "Sends Win + Shift + S once per press.",
        Action::ShowDesktop => "Sends Win + D once per press.",
        Action::TaskView => "Sends Win + Tab once per press.",
        Action::Nothing => "The key is blocked.",
        _ => match a.out() {
            Out::Launch(_) => "Opens once per press, at most once a second.",
            _ => "Modifiers stay held.",
        },
    }
}

pub fn info(k: K, config: &Config, fn_lock: bool) -> Info {
    let key = keys::get(k);
    let slot = slot_of(key.id);
    let choice = slot.map(|s| config.get(s));
    let mut r = Info {
        by: By::Pass,
        windows_gets: windows_name(k).into(),
        result: "Unchanged".into(),
        detail: String::new(),
        when: "",
        table: None,
        slot,
        customised: slot.is_some_and(|s| !config.is_default(s)),
        turned_off: choice.is_some_and(|c| !c.enabled),
    };
    match slot.map(|s| (&SLOTS[s], config.active(s))) {
        Some((s, active)) if s.kind != SlotKind::Modifier => {
            let media = matches!(s.kind, SlotKind::FnLock { .. });
            if media {
                r.windows_gets = format!("{}, or {} with fn", key.name, s.default.name());
            }
            let renamed = s.driver_vk.map(|_| format!("Apple's driver turns {} into {}.", key.name, windows_name(k)));
            let Some(a) = active else {
                r.detail = "This mapping is turned off.".into();
                if let Some(t) = renamed {
                    r.by = By::Driver;
                    r.result = windows_name(k).into();
                    r.detail = format!("{} {t}", r.detail);
                }
                return r;
            };
            r.by = By::Helper;
            if media {
                r.when = "A1843, Function Lock on, no modifiers";
                r.table = Some([["Off", key.name, s.default.name()], ["On", a.name(), key.name]]);
                if fn_lock {
                    r.result = a.name().into();
                    r.detail = format!("{0} gives {1}, and fn + {0} sends {0}.", key.name, a.name());
                } else {
                    r.detail = "Function Lock is off, so the helper leaves it alone.".into();
                }
            } else {
                r.result = a.name().into();
                r.detail = action_detail(a).into();
                if let Some(t) = renamed {
                    r.detail = format!("{t} The helper changes that. {}", r.detail);
                }
                r.when = if matches!(a.out(), Out::Launch(_) | Out::Combo(_)) { "A1843, no modifiers" } else { "A1843 only" };
            }
        }
        Some((_, Some(a))) => {
            r.by = By::Helper;
            r.result = a.name().into();
            r.when = "A1843 only";
            r.detail = match a {
                Action::Nothing => "The key is blocked.".into(),
                _ => format!("Works as {} for as long as you hold it.", a.name()),
            };
        }
        _ => describe_rest(key.id, &mut r),
    }
    r
}

fn describe_rest(id: &str, r: &mut Info) {
    let mut driver = |result: &str, detail: &str| {
        r.by = By::Driver;
        r.result = result.into();
        r.detail = detail.into();
    };
    match id {
        "fn" => {
            driver("Handled in the driver", "Apple's driver turns fn + key into another key. Windows never sees fn on its own.")
        }
        "eject" => driver("Not mapped", "The helper never sees eject."),
        "clear" => driver("Num Lock", "Apple's driver sends Num Lock."),
        "npeq" => driver("Unknown", "Windows has no standard keypad = key. Not checked on this PC yet."),
        "caps" => {}
        "left" => r.detail = "fn + Left is Home, from Apple's driver.".into(),
        "right" => r.detail = "fn + Right is End, from Apple's driver.".into(),
        _ => {
            if let Some(m) = physical_modifier(id) {
                r.by = if m == Modifier::Shift { By::Pass } else { By::Driver };
                r.result = m.name().into();
                r.detail = "Holding it turns off the app keys and the Function Lock media keys.".into();
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub key: String,
    pub out: String,
    pub by: By,
    pub note: &'static str,
}

/// What Windows ends up with for the keys held now. `helper_on` is false while the helper is
/// paused: then every key goes through as it is.
pub fn predict<'a>(holds: impl Iterator<Item = &'a Hold> + Clone, config: &Config, fn_lock: bool, helper_on: bool) -> Vec<Line> {
    let config_for = |h: &Hold| (helper_on && h.origin != Origin::Other).then_some(config);
    let mut mods: Vec<Modifier> = Vec::new();
    let mut fn_held = false;
    for h in holds.clone() {
        let Some(k) = h.key else { continue };
        fn_held |= keys::get(k).id == "fn";
        mods.extend(effective_modifier(keys::get(k).id, config_for(h)));
    }
    let mods: Vec<&str> = Modifier::ALL.iter().filter(|m| mods.contains(m)).map(|m| m.name()).collect();
    let with_mods = |out: &str| mods.iter().copied().chain([out]).collect::<Vec<_>>().join(" + ");

    let mut lines = Vec::new();
    for (i, key) in keys::all().iter().enumerate() {
        let mut on_key = holds.clone().filter(|h| h.key == Some(i as K));
        let Some(first) = on_key.next() else { continue };
        if key.id == "fn" || effective_modifier(key.id, config_for(first)).is_some() {
            continue;
        }
        let h = [first].into_iter().chain(on_key).find(|h| h.via.is_some()).unwrap_or(first);
        let (out, by, note) = result_of(h, key.id, i as K, config_for(h), fn_lock, fn_held, !mods.is_empty(), &with_mods);
        lines.push(Line { key: key.name.into(), out, by, note });
    }
    if lines.is_empty() && (!mods.is_empty() || fn_held) {
        let key = mods.iter().copied().chain(fn_held.then_some("fn")).collect::<Vec<_>>().join(" + ");
        lines.push(Line { key, out: "Waiting for a key".into(), by: By::Pass, note: "" });
    }
    lines
}

fn result_of(
    h: &Hold,
    id: &str,
    k: K,
    config: Option<&Config>,
    fn_lock: bool,
    fn_held: bool,
    any_mod: bool,
    with_mods: &dyn Fn(&str) -> String,
) -> (String, By, &'static str) {
    let name = keys::get(k).name;
    if let Some(via) = h.via {
        return if h.swallowed {
            (with_mods(name), By::Helper, "The driver's fn combination, turned back by Function Lock.")
        } else {
            (with_mods(via), By::Received, "Apple's driver changed it before Windows got it.")
        };
    }
    let slot = slot_of(id).map(|s| (&SLOTS[s], config.and_then(|c| c.active(s))));
    let renamed = slot_of(id).is_some_and(|s| SLOTS[s].driver_vk.is_some());
    let plain =
        |note| (with_mods(if renamed { windows_name(k) } else { name }), if renamed { By::Driver } else { By::Pass }, note);
    match slot {
        Some((s, action)) if s.kind != SlotKind::Modifier => {
            let media = matches!(s.kind, SlotKind::FnLock { .. });
            if fn_held {
                return match (media, fn_lock && action.is_some()) {
                    (true, true) => (with_mods(name), By::Helper, ""),
                    (true, false) => (with_mods(s.default.name()), By::Driver, ""),
                    (false, _) => ("Unknown".into(), By::Driver, "Not checked on this PC."),
                };
            }
            let Some(a) = action else {
                return plain(match (config, h.origin) {
                    (Some(_), _) => "This mapping is turned off.",
                    (None, Origin::Other) => "Probably from another keyboard.",
                    (None, _) => "The helper is paused.",
                });
            };
            if media && !fn_lock {
                return plain("");
            }
            let taps = matches!(a.out(), Out::Launch(_) | Out::Combo(_));
            if any_mod && (media || taps) {
                return plain("A modifier is held.");
            }
            match (a, a.out()) {
                (Action::Nothing, _) => ("Nothing".into(), By::Helper, "The key is blocked."),
                (Action::TaskManager, _) => ("Ctrl + Shift + Esc".into(), By::Helper, "Opens Task Manager."),
                (_, Out::Launch(_)) => (format!("Opens {}", a.name()), By::Helper, ""),
                (_, Out::Combo(_)) => (a.name().into(), By::Helper, ""),
                _ => (with_mods(a.name()), By::Helper, ""),
            }
        }
        // A modifier set to something that isn't one, such as caps lock as Esc.
        Some((_, Some(a))) => (with_mods(a.name()), By::Helper, ""),
        _ if fn_held => match id {
            "left" => (with_mods("Home"), By::Driver, ""),
            "right" => (with_mods("End"), By::Driver, ""),
            _ => ("Unknown".into(), By::Driver, "Not checked on this PC."),
        },
        _ => {
            let by = if matches!(id, "clear" | "npeq" | "eject") { By::Driver } else { By::Pass };
            (with_mods(windows_name(k)), by, "")
        }
    }
}

/// Which mapping rows to show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    All,
    Helper,
    Driver,
    Pass,
}

/// `query` is matched against everything the row says, ignoring case.
pub fn matches(k: K, config: &Config, fn_lock: bool, filter: Filter, query: &str) -> bool {
    let r = info(k, config, fn_lock);
    let wanted = match filter {
        Filter::All => true,
        // A mapping that is turned off still belongs to the helper, or you couldn't find it again.
        Filter::Helper => r.by == By::Helper || r.turned_off,
        Filter::Driver => r.by == By::Driver,
        Filter::Pass => r.by == By::Pass && !r.turned_off,
    };
    let q = query.trim().to_lowercase();
    if !wanted || q.is_empty() {
        return wanted;
    }
    let key = keys::get(k);
    let tag = if r.customised { "custom" } else { "" };
    [key.name, key.id, &r.windows_gets, &r.result, &r.detail, key.group.title(), r.by.text(), tag]
        .join(" ")
        .to_lowercase()
        .contains(&q)
}

/// The small cap in a mapping row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ShortCap {
    Text(&'static str),
    Icon(Icon),
}

pub fn short_cap(k: K) -> ShortCap {
    use ShortCap::Text;
    let key = keys::get(k);
    match (key.id, key.legend) {
        ("caps", _) => Text("\u{21EA}"),
        ("pgup", _) => Text("pg\u{2191}"),
        ("pgdn", _) => Text("pg\u{2193}"),
        ("enter", _) => Text("\u{21A9}"),
        ("bksp", _) => Text("\u{232B}"),
        ("lshift" | "rshift", _) => Text("\u{21E7}"),
        ("tab", _) => Text("\u{21E5}"),
        ("clear", _) => Text("clr"),
        ("npenter", _) => Text("\u{2324}"),
        ("space", _) => Text("\u{2423}"),
        (_, Legend::Big(a) | Legend::Word(a) | Legend::Corner(a, _) | Legend::FKey(a, _) | Legend::Low(a)) => Text(a),
        (_, Legend::Dual(_, b)) => Text(b),
        (_, Legend::Modifier(_, i, _) | Legend::IconWord(i, _) | Legend::Symbol(i) | Legend::Arrow(i)) => ShortCap::Icon(i),
        (_, Legend::Lines(a, _)) => Text(a),
        (_, Legend::Blank) => Text(""),
    }
}

/// Key combinations to load onto the board from the Live tab. The bool turns Function Lock on.
pub const EXAMPLES: [(&str, &[&str], bool); 6] = [
    ("option + F13", &["lopt", "f13"], false),
    ("F11 with Function Lock", &["f11"], true),
    ("command + F17", &["lcmd", "f17"], false),
    ("fn + F10", &["fn", "f10"], false),
    ("control + shift + F19", &["lctrl", "lshift", "f19"], false),
    ("F16", &["f16"], false),
];

pub fn in_group(g: Group) -> impl Iterator<Item = K> {
    keys::all().iter().enumerate().filter(move |(_, k)| k.group == g).map(|(i, _)| i as K)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::holds::Holds;
    use crate::keys::{Seen, by_id};

    fn latched(ids: &[&str]) -> Holds {
        let mut h = Holds::default();
        ids.iter().for_each(|id| h.toggle_latch(by_id(id)));
        h
    }
    #[track_caller]
    fn check(ids: &[&str], config: &Config, fn_lock: bool, out: &str, by: By) {
        let l = predict(latched(ids).iter(), config, fn_lock, true);
        assert_eq!((l[0].out.as_str(), l[0].by), (out, by), "{ids:?}");
    }

    #[test]
    fn predictions_match_the_prototype() {
        let c = Config::default();
        check(&["lopt", "f13"], &c, false, "Alt + Print Screen", By::Helper);
        check(&["f11"], &c, true, "Volume down", By::Helper);
        check(&["f11"], &c, false, "F11", By::Pass);
        check(&["lcmd", "f17"], &c, false, "Win + F17", By::Pass);
        check(&["fn", "f10"], &c, false, "Mute", By::Driver);
        check(&["fn", "f10"], &c, true, "F10", By::Helper);
        check(&["lctrl", "lshift", "f19"], &c, false, "Ctrl + Shift + F19", By::Pass);
        check(&["f19"], &c, false, "Ctrl + Shift + Esc", By::Helper);
        check(&["f16"], &c, false, "Opens File Explorer", By::Helper);
        check(&["fn", "left"], &c, false, "Home", By::Driver);
        check(&["fn", "ka"], &c, false, "Unknown", By::Driver);
        check(&["lshift", "ka"], &c, false, "Shift + A", By::Pass);
        check(&["clear"], &c, false, "Num Lock", By::Driver);
        check(&["lctrl", "fn"], &c, false, "Waiting for a key", By::Pass);
        assert!(predict(Holds::default().iter(), &c, false, true).is_empty());
    }

    #[test]
    fn predictions_follow_the_config() {
        let mut c = Config::default();
        c.swap_command_option(true);
        c.set_action(slot_of("caps").unwrap(), Action::Esc);
        c.set_action(slot_of("f13").unwrap(), Action::Snip);
        c.set_enabled(slot_of("f14").unwrap(), false);
        c.set_action(slot_of("f15").unwrap(), Action::Nothing);
        check(&["lcmd", "tab"], &c, false, "Alt + Tab", By::Pass);
        check(&["caps"], &c, false, "Esc", By::Helper);
        check(&["f13"], &c, false, "Snip the screen", By::Helper);
        check(&["lcmd", "f13"], &c, false, "Alt + F13", By::Pass);
        check(&["f14"], &c, false, "Print Screen", By::Driver);
        let f14 = info(by_id("f14"), &c, false);
        assert_eq!((f14.by, f14.result.as_str(), f14.turned_off), (By::Driver, "Print Screen", true));
        check(&["f15"], &c, false, "Nothing", By::Helper);
        let paused = predict(latched(&["lcmd", "f13"]).iter(), &c, false, false);
        assert_eq!((paused[0].out.as_str(), paused[0].note), ("Win + F13", "The helper is paused."));
    }

    #[test]
    fn real_keys() {
        let c = Config::default();
        let mut h = Holds::default();
        h.key_down(1, 0x7C, Seen::Key(by_id("f13")), Origin::Other, false);
        assert_eq!(predict(h.iter(), &c, false, true)[0].out, "F13", "the helper leaves other keyboards alone");
        h.clear();
        h.key_down(2, 0xB3, Seen::Via(by_id("f8"), "Play/Pause"), Origin::Magic, false);
        assert_eq!(predict(h.iter(), &c, false, true)[0].by, By::Received);
        h.clear();
        h.key_down(2, 0xB3, Seen::Via(by_id("f8"), "Play/Pause"), Origin::Magic, true);
        let l = predict(h.iter(), &c, true, true);
        assert_eq!((l[0].out.as_str(), l[0].by), ("F8", By::Helper));
    }

    /// The prediction and the hook must agree for every mappable key, with and without a modifier.
    #[test]
    fn predictions_agree_with_the_remapper() {
        use crate::mapping::KeyRemapper;
        let mut custom = Config::default();
        for (id, a) in [("f13", Action::Explorer), ("f16", Action::Insert), ("f9", Action::Nothing), ("f17", Action::Snip)] {
            custom.set_action(slot_of(id).unwrap(), a);
        }
        custom.set_enabled(slot_of("f18").unwrap(), false);
        custom.set_enabled(slot_of("f7").unwrap(), false);
        for config in [Config::default(), custom] {
            for fn_lock in [false, true] {
                for with_ctrl in [false, true] {
                    for s in SLOTS.iter().filter(|s| s.kind != SlotKind::Modifier) {
                        let mut r = KeyRemapper::new(&config);
                        r.fn_lock = fn_lock;
                        let swallowed = r.on_key(s.driver_vk.unwrap_or(s.vk), true, true, with_ctrl, 0).swallow;
                        let ids: &[&str] = if with_ctrl { &["lctrl", s.id] } else { &[s.id] };
                        let l = predict(latched(ids).iter(), &config, fn_lock, true);
                        assert_eq!(l[0].by == By::Helper, swallowed, "{} lock {fn_lock} ctrl {with_ctrl}", s.id);
                    }
                }
            }
        }
    }

    #[test]
    fn search_and_filters() {
        let c = Config::default();
        let count = |c: &Config, lock, f, q: &str| (0..109).filter(|k| matches(*k, c, lock, f, q)).count();
        assert_eq!(count(&c, false, Filter::All, ""), 109);
        assert_eq!(count(&c, false, Filter::Helper, ""), 13);
        assert_eq!(count(&c, false, Filter::Driver, ""), 10);
        assert_eq!(count(&c, false, Filter::Pass, ""), 86);
        assert_eq!(count(&c, true, Filter::All, "Volume"), 2);
        assert_eq!(count(&c, false, Filter::All, "xyzzy"), 0);
        let mut off = Config::default();
        off.set_enabled(0, false);
        assert_eq!(count(&off, false, Filter::Helper, ""), 13, "a turned off mapping stays under Helper");
        assert_eq!(count(&off, false, Filter::All, "custom"), 1);
    }

    #[test]
    fn inspector_text() {
        let c = Config::default();
        let f13 = info(by_id("f13"), &c, false);
        assert_eq!((f13.result.as_str(), f13.when, f13.detail.as_str()), ("Print Screen", "A1843 only", "Modifiers stay held."));
        let f11 = info(by_id("f11"), &c, true);
        assert_eq!(f11.table, Some([["Off", "F11", "Volume down"], ["On", "Volume down", "F11"]]));
        assert_eq!(info(by_id("lcmd"), &c, false).by, By::Driver);
        assert_eq!(info(by_id("ka"), &c, false).slot, None);
        for (_, ids, _) in EXAMPLES {
            ids.iter().for_each(|id| assert!(keys::find(id).is_some()));
        }
        assert_eq!(Group::ALL.iter().map(|g| in_group(*g).count()).sum::<usize>(), 109);
    }
}
