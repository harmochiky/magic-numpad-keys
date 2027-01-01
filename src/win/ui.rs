//! What the window knows and what every control does. It never draws and never touches the window:
//! that is left in `effects` for window.rs. The helper and the startup shortcut are called directly.

use super::engine::{self, Hook, Status};
use super::gfx::{Gfx, Rect};
use super::scene::{Board, Id, Scene};
use super::{startup, view};
use numpad_core::describe::{self, EXAMPLES, Filter};
use numpad_core::holds::{Holds, Origin};
use numpad_core::keys::{self, Cluster, Group, K, Seen};
use numpad_core::mapping::{Action, SLOTS, slot_of};
use numpad_core::settings::{FnLockStart, InputSource, Settings, THRESHOLDS};
use std::sync::atomic::Ordering::Relaxed;

pub const LIVE: u8 = 0;
pub const MAPPINGS: u8 = 1;
pub const SOURCE: u8 = 2;
pub const DEVICE: u8 = 3;
pub const SETTINGS: u8 = 4;
pub const TABS: [&str; 5] = ["Live", "Mappings", "Source", "Device", "Settings"];

pub const CLUSTERS: [(&str, Option<Cluster>); 5] = [
    ("All", None),
    ("Function", Some(Cluster::Function)),
    ("Typing", Some(Cluster::Typing)),
    ("Navigation", Some(Cluster::Navigation)),
    ("Keypad", Some(Cluster::Keypad)),
];
pub const FILTERS: [(&str, Filter); 4] =
    [("All", Filter::All), ("Helper", Filter::Helper), ("Driver", Filter::Driver), ("Unchanged", Filter::Pass)];
pub const SOURCES: [(InputSource, &str, &str); 3] = [
    (InputSource::Keyboard, "Keyboard", "While this window has focus"),
    (InputSource::Screen, "On-screen keys", "Mouse, pen or touch"),
    (InputSource::Both, "Both", "Keyboard and on-screen input"),
];

/// Rows on the Settings tab, in order. The first column holds the first five.
pub mod set {
    pub const WITH_WINDOWS: u8 = 0;
    pub const MINIMIZED: u8 = 1;
    pub const TO_TRAY: u8 = 2;
    pub const BATTERY: u8 = 3;
    pub const THRESHOLD: u8 = 4;
    pub const FN_LOCK: u8 = 5;
    pub const SWAP: u8 = 6;
    pub const CAPS: u8 = 7;
    pub const DIM: u8 = 8;
    pub const ZOOM: u8 = 9;
}

/// Scroll areas. The board uses its own pair.
pub const AREA_TAB: u8 = 0;
pub const AREA_INSPECTOR: u8 = 1;
pub const AREA_BOARD_X: u8 = 2;
pub const AREA_BOARD_Y: u8 = 3;

const ZOOM_STEPS: [f32; 9] = [0.4, 0.5, 0.75, 1.0, 1.25, 1.5, 2.0, 2.5, 3.0];
/// Menu value that puts a mapping back to its default.
const RESTORE: u16 = 999;

pub struct Entry {
    pub text: String,
    pub value: u16,
    pub checked: bool,
    /// Draw a line above this entry.
    pub line: bool,
}

pub enum Effect {
    /// Open a menu under this rectangle and pass the answer to `choose`.
    Menu(Id, Rect, Vec<Entry>),
    FocusSearch,
    /// Take the keyboard focus back from the search field.
    FocusWindow,
    SetSearch(String),
    Save,
    Hide,
    Close,
    Warn(String),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Zoom {
    Fit,
    Scale(f32),
}

pub struct App {
    pub settings: Settings,
    pub status: Status,
    pub holds: Holds,
    pub tab: u8,
    pub selected: Option<K>,
    /// The view stops listening. The helper keeps working.
    pub paused: bool,
    pub cluster: u8,
    pub zoom: Zoom,
    pub scroll: [f32; 4],
    pub query: String,
    pub filter: u8,
    open: [bool; 8],
    /// Which groups are open while a search is typed. A new search opens them all.
    search_open: [bool; 8],
    pub example: usize,
    pub flash: &'static str,
    pub hot: Option<Id>,
    pub down: Option<Id>,
    pub focus: Option<Id>,
    /// Focus is only shown, and only reacts to Space and Enter, once Tab has been used. Otherwise
    /// testing the space bar would press the last button you clicked.
    pub focus_shown: bool,
    pub active: bool,
    pub visible: bool,
    pub searching: bool,
    pub size: (f32, f32),
    /// Device pixels per logical pixel.
    pub pixel: f32,
    pub with_windows: bool,
    pub dev: bool,
    pub scene: Scene,
    pub effects: Vec<Effect>,
    drag: Option<(u8, f32, f32)>,
}

impl App {
    pub fn new(settings: Settings, dev: bool) -> App {
        let zoom = match settings.zoom.filter(|_| settings.keep_zoom) {
            Some(percent) => Zoom::Scale(f32::from(percent) / 100.0 * keys::BASE_SCALE),
            None => Zoom::Fit,
        };
        App {
            settings,
            status: Status::default(),
            holds: Holds::default(),
            tab: LIVE,
            selected: None,
            paused: false,
            cluster: 0,
            zoom,
            scroll: [0.0; 4],
            query: String::new(),
            filter: 0,
            open: Group::ALL.map(|g| matches!(g, Group::System | Group::Apps | Group::Media)),
            search_open: [true; 8],
            example: 0,
            flash: "",
            hot: None,
            down: None,
            focus: None,
            focus_shown: false,
            active: false,
            visible: false,
            searching: false,
            size: (1000.0, 640.0),
            pixel: 1.0,
            with_windows: !dev && startup::is_on(),
            dev,
            scene: Scene::default(),
            effects: Vec::new(),
            drag: None,
        }
    }

    /// Lays the window out again and returns the old scene for comparing.
    pub fn rebuild(&mut self, g: &mut Gfx) -> Scene {
        let mut scene = view::build(self, g);
        let before = self.scroll;
        for s in &scene.scrollers {
            self.scroll[s.index as usize] = self.scroll[s.index as usize].clamp(0.0, s.max);
        }
        if self.scroll != before {
            scene = view::build(self, g); // the content got shorter under the scroll position
        }
        std::mem::replace(&mut self.scene, scene)
    }

    // ---- What is on ----

    pub fn helper_on(&self) -> bool {
        !self.status.paused
    }
    pub fn fn_lock_available(&self) -> bool {
        self.status.link.is_some() && !self.status.paused
    }
    fn keyboard_wanted(&self) -> bool {
        !self.paused && self.settings.source != InputSource::Screen
    }
    /// Keys typed now show on the board.
    pub fn keyboard_on(&self) -> bool {
        self.keyboard_wanted() && self.active && self.visible && !self.searching
    }
    pub fn screen_on(&self) -> bool {
        !self.paused && self.settings.source != InputSource::Keyboard
    }
    pub fn keyboard_state(&self) -> &'static str {
        match () {
            _ if self.paused => "paused",
            _ if self.settings.source == InputSource::Screen => "off",
            _ if self.keyboard_on() => "listening",
            _ if self.searching && self.active => "typing in search",
            _ => "waiting for focus",
        }
    }
    pub fn screen_state(&self) -> &'static str {
        match () {
            _ if self.paused => "paused",
            _ if self.settings.source == InputSource::Keyboard => "off",
            _ if self.settings.latch => "latching",
            _ => "on",
        }
    }
    pub fn is_open(&self, group: usize) -> bool {
        if self.query.trim().is_empty() { self.open[group] } else { self.search_open[group] }
    }
    fn open_groups(&mut self) -> &mut [bool; 8] {
        if self.query.trim().is_empty() { &mut self.open } else { &mut self.search_open }
    }
    pub fn filtering(&self) -> bool {
        self.filter != 0 || !self.query.trim().is_empty()
    }
    pub fn matches(&self, k: K) -> bool {
        describe::matches(k, &self.settings.config, self.status.fn_lock, FILTERS[self.filter as usize].1, &self.query)
    }

    // ---- Changes from outside ----

    pub fn set_status(&mut self, s: Status) {
        let lost = self.status.link.is_some() && s.link.is_none();
        if lost || self.status.paused != s.paused || self.status.hook != s.hook {
            self.holds.clear();
        }
        self.status = s;
    }

    pub fn set_active(&mut self, on: bool) {
        self.active = on;
        if !on {
            self.holds.clear();
            self.down = None;
            self.drag = None;
        }
    }

    pub fn key_down(&mut self, code: u32, vk: u32, seen: Seen, swallowed: bool) {
        if !self.keyboard_on() {
            return;
        }
        let magic = swallowed || engine::LAST_WAS_A1843.load(Relaxed);
        if self.settings.magic_only && !magic {
            return;
        }
        self.holds.key_down(code, vk, seen, if magic { Origin::Magic } else { Origin::Other }, swallowed);
    }

    pub fn save(&mut self) {
        self.effects.push(Effect::Save);
    }
    fn config_changed(&mut self) {
        engine::set_config(self.settings.config.clone());
        self.holds.clear();
        self.save();
    }

    pub fn toggle_fn_lock(&mut self) {
        if self.fn_lock_available() {
            let on = !self.status.fn_lock;
            engine::set_fn_lock(on);
            self.settings.fn_lock_last = on;
            self.save();
        }
    }
    pub fn toggle_helper(&mut self) {
        engine::set_paused(!self.status.paused);
    }

    pub fn set_query(&mut self, q: String) {
        // The search field also reports text the app put there. That must not undo the scrolling.
        if q == self.query {
            return;
        }
        if q.trim() != self.query.trim() {
            self.search_open = [true; 8];
        }
        self.query = q;
        self.scroll[AREA_TAB as usize] = 0.0;
    }

    // ---- Controls ----

    pub fn activate(&mut self, id: Id) {
        if self.scene.find(id).is_some_and(|i| !i.enabled) {
            return;
        }
        match id {
            Id::Minimize => self.effects.push(Effect::Hide),
            Id::Close => self.effects.push(Effect::Close),
            Id::Cluster(c) => self.show_cluster(c),
            Id::ZoomIn => self.zoom_by(true),
            Id::ZoomOut => self.zoom_by(false),
            Id::ZoomFit => {
                self.set_zoom(Zoom::Fit);
                self.scroll[AREA_BOARD_X as usize] = 0.0;
                self.scroll[AREA_BOARD_Y as usize] = 0.0;
            }
            Id::Key(k) => self.select(k),
            Id::Chip(k) | Id::Row(k) => {
                self.select(k);
                self.reveal_key(k);
            }
            Id::Clear | Id::ClearHeld => {
                self.holds.clear();
            }
            Id::Tab(t) => self.show_tab(t),
            Id::FnLock => self.toggle_fn_lock(),
            Id::Pause => {
                self.paused = !self.paused;
                self.flash = "";
                self.holds.clear();
            }
            Id::Load => self.load_example(),
            Id::Search => self.effects.push(Effect::FocusSearch),
            Id::Filter(f) => {
                self.filter = f;
                self.scroll[AREA_TAB as usize] = 0.0;
            }
            Id::ExpandAll => *self.open_groups() = [true; 8],
            Id::CollapseAll => *self.open_groups() = [false; 8],
            Id::Group(g) => self.open_groups()[g as usize] ^= true,
            Id::Source(s) => {
                self.settings.source = SOURCES[s as usize].0;
                self.flash = "";
                self.holds.clear();
                self.save();
            }
            Id::MagicOnly => {
                self.settings.magic_only ^= true;
                self.holds.clear();
                self.save();
            }
            Id::Latch => {
                self.settings.latch ^= true;
                self.holds.clear();
                self.save();
            }
            Id::ResetView => self.reset_view(),
            Id::Refresh => {
                self.holds.clear();
                engine::refresh();
            }
            Id::PauseHelper => self.toggle_helper(),
            Id::RestoreMappings => {
                self.settings.config = Default::default();
                self.config_changed();
            }
            Id::RestoreSettings => self.restore_settings(),
            Id::Setting(n) => self.setting(n),
            Id::Enabled => {
                if let Some(s) = self.selected_slot() {
                    self.settings.config.set_enabled(s, !self.settings.config.get(s).enabled);
                    self.config_changed();
                }
            }
            Id::Example | Id::Action => self.open_menu(id),
            Id::Hold => {
                if let Some(k) = self.selected.filter(|_| self.screen_on()) {
                    self.holds.toggle_latch(k);
                }
            }
            Id::ShowMapping => self.show_in_mappings(),
            Id::Thumb(_) => {}
        }
    }

    fn selected_slot(&self) -> Option<usize> {
        slot_of(keys::get(self.selected?).id)
    }

    fn setting(&mut self, n: u8) {
        let s = &mut self.settings;
        match n {
            set::WITH_WINDOWS => {
                if let Err(e) = startup::set(!self.with_windows) {
                    self.effects.push(Effect::Warn(e));
                }
                self.with_windows = startup::is_on();
                return;
            }
            set::MINIMIZED => s.start_minimized ^= true,
            set::TO_TRAY => s.close_to_tray ^= true,
            set::BATTERY => s.battery_alert ^= true,
            set::DIM => s.dim_others ^= true,
            set::ZOOM => {
                s.keep_zoom ^= true;
                let zoom = self.zoom;
                self.set_zoom(zoom);
                self.save();
                return;
            }
            set::SWAP => {
                let on = !s.config.command_option_swapped();
                s.config.swap_command_option(on);
                self.config_changed();
                return;
            }
            _ => {
                self.open_menu(Id::Setting(n));
                return;
            }
        }
        self.save();
    }

    fn restore_settings(&mut self) {
        // Mappings have their own button, and the window stays where it is.
        self.settings = Settings {
            config: self.settings.config.clone(),
            window_pos: self.settings.window_pos,
            fn_lock_last: self.settings.fn_lock_last,
            ..Settings::default()
        };
        self.holds.clear();
        self.save();
    }

    fn open_menu(&mut self, id: Id) {
        let entry = |text: &str, value: usize, checked| Entry { text: text.into(), value: value as u16, checked, line: false };
        let action_menu = |slot: usize| {
            let config = &self.settings.config;
            let mut list = Vec::new();
            let mut value = 0;
            for (n, group) in SLOTS[slot].choices().iter().enumerate() {
                for (i, a) in group.iter().enumerate() {
                    let mut e = entry(a.name(), value, config.get(slot).action == *a);
                    if *a == SLOTS[slot].default {
                        e.text.push_str(" (default)");
                    }
                    e.line = n > 0 && i == 0;
                    list.push(e);
                    value += 1;
                }
            }
            if !config.is_default(slot) {
                list.push(Entry { line: true, ..entry("Restore default", RESTORE.into(), false) });
            }
            list
        };
        let list: Vec<Entry> = match id {
            Id::Example => EXAMPLES.iter().enumerate().map(|(i, e)| entry(e.0, i, i == self.example)).collect(),
            Id::Action => self.selected_slot().map(action_menu).unwrap_or_default(),
            Id::Setting(set::CAPS) => slot_of("caps").map(action_menu).unwrap_or_default(),
            Id::Setting(set::THRESHOLD) => {
                let on = |t| t == self.settings.battery_threshold;
                THRESHOLDS.iter().map(|t| entry(&format!("{t}%"), usize::from(*t), on(*t))).collect()
            }
            Id::Setting(set::FN_LOCK) => {
                FN_LOCK_CHOICES.iter().enumerate().map(|(i, c)| entry(c.1, i, c.0 == self.settings.fn_lock_start)).collect()
            }
            _ => return,
        };
        if let Some(i) = self.scene.find(id) {
            let at = i.rect;
            self.holds.clear(); // key releases go to the menu while it is open
            self.effects.push(Effect::Menu(id, at, list));
        }
    }

    /// The answer from a menu.
    pub fn choose(&mut self, id: Id, value: u16) {
        let slot = match id {
            Id::Action => self.selected_slot(),
            Id::Setting(set::CAPS) => slot_of("caps"),
            _ => None,
        };
        if let Some(s) = slot {
            if value == RESTORE {
                self.settings.config.restore(s);
            } else if let Some(a) = SLOTS[s].choices().concat().get(value as usize) {
                let a: Action = *a;
                self.settings.config.set_action(s, a);
            }
            self.config_changed();
            return;
        }
        match id {
            Id::Example => {
                self.example = usize::from(value);
                self.flash = "";
            }
            Id::Setting(set::THRESHOLD) => {
                self.settings.battery_threshold = value as u8;
                self.save();
            }
            Id::Setting(set::FN_LOCK) => {
                self.settings.fn_lock_start = FN_LOCK_CHOICES[usize::from(value)].0;
                self.save();
            }
            _ => {}
        }
    }

    fn load_example(&mut self) {
        if !self.screen_on() {
            self.flash = if self.paused { "Resume first." } else { "Turn on on-screen keys under Source." };
            return;
        }
        let (_, ids, needs_lock) = EXAMPLES[self.example];
        // This switch is the real one, so an example never flips it by itself.
        self.flash = if needs_lock && !self.status.fn_lock { "Function Lock is off." } else { "" };
        self.holds.clear();
        for id in ids {
            self.holds.toggle_latch(keys::by_id(id));
        }
        self.select(keys::by_id(ids[ids.len() - 1]));
    }

    pub fn show_tab(&mut self, t: u8) {
        if self.tab == MAPPINGS && t != MAPPINGS && self.searching {
            self.effects.push(Effect::FocusWindow);
        }
        self.tab = t;
        self.flash = "";
        self.scroll[AREA_TAB as usize] = 0.0;
        if t == SETTINGS && !self.dev {
            self.with_windows = startup::is_on();
        }
        if t == MAPPINGS
            && let Some(k) = self.selected
        {
            self.reveal_row(k);
        }
    }

    pub fn select(&mut self, k: K) {
        if self.selected == Some(k) {
            return;
        }
        self.selected = Some(k);
        self.scroll[AREA_INSPECTOR as usize] = 0.0;
        if self.tab == MAPPINGS {
            let g = group_index(k);
            self.open_groups()[g] = true;
            self.reveal_row(k);
        }
    }

    fn show_in_mappings(&mut self) {
        let Some(k) = self.selected else { return };
        // Clear the search, then the filter, only as far as needed to show the key.
        if !self.matches(k) && !self.query.is_empty() {
            self.query.clear();
            self.effects.push(Effect::SetSearch(String::new()));
        }
        if !self.matches(k) {
            self.filter = 0;
        }
        self.open_groups()[group_index(k)] = true;
        self.tab = MAPPINGS;
        self.reveal_row(k);
    }

    /// Scrolls the mapping list, only when the row is out of sight.
    fn reveal_row(&mut self, k: K) {
        let list = view::mapping_list_height(self.size);
        if let Some((_, y, h)) = view::mapping_rows(self).into_iter().find(|r| r.0 == Id::Row(k)) {
            let s = &mut self.scroll[AREA_TAB as usize];
            if y < *s || y + h > *s + list {
                *s = (y - (list - h) / 2.0).max(0.0);
            }
        }
    }

    fn reset_view(&mut self) {
        self.query.clear();
        self.effects.push(Effect::SetSearch(String::new()));
        self.filter = 0;
        self.selected = None;
        self.settings.latch = false;
        self.flash = "";
        self.holds.clear();
        self.show_cluster(0);
        self.save();
    }

    // ---- Zoom ----

    fn set_zoom(&mut self, z: Zoom) {
        self.zoom = z;
        let percent = match z {
            Zoom::Scale(s) if self.settings.keep_zoom => Some((s / keys::BASE_SCALE * 100.0).round() as u16),
            _ => None,
        };
        if percent != self.settings.zoom {
            self.settings.zoom = percent;
            self.save();
        }
    }

    /// Zooms and keeps the middle of the view in the middle.
    fn zoom_to(&mut self, s: f32) {
        let b = self.scene.board;
        let (mx, my) = (b.view.x + b.view.w / 2.0, b.view.y + b.view.h / 2.0);
        self.set_zoom(Zoom::Scale(s));
        self.scroll[AREA_BOARD_X as usize] = (mx - b.x) / b.scale * s + view::BOARD_PAD.0 - b.view.w / 2.0;
        self.scroll[AREA_BOARD_Y as usize] = (my - b.y) / b.scale * s + view::BOARD_PAD.1 - b.view.h / 2.0;
    }
    pub fn zoom_by(&mut self, closer: bool) {
        let now = self.scene.board.scale / keys::BASE_SCALE;
        let next = if closer {
            ZOOM_STEPS.into_iter().find(|z| *z > now + 0.01)
        } else {
            ZOOM_STEPS.into_iter().rev().find(|z| *z < now - 0.01)
        };
        if let Some(z) = next {
            self.zoom_to(z * keys::BASE_SCALE);
        }
    }

    /// Zooms in as far as the whole height of the cluster still fits, then scrolls to it.
    fn show_cluster(&mut self, c: u8) {
        self.cluster = c;
        let b = self.scene.board;
        let Some(cluster) = CLUSTERS[c as usize].1 else {
            self.set_zoom(Zoom::Fit);
            return;
        };
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, 0.0f32, 0.0f32);
        for k in keys::all().iter().filter(|k| k.cluster == cluster) {
            (x0, y0) = (x0.min(k.x), y0.min(k.y));
            (x1, y1) = (x1.max(k.x + k.w), y1.max(k.y + k.h));
        }
        let (w, h) = view::board_room(b.view);
        let mut s = (w / (x1 - x0 + 2.0 * keys::X0)).min(b.fit.max(h / (y1 - y0 + 2.0 * keys::Y0)));
        if let Zoom::Scale(mine) = self.zoom {
            s = s.max(mine); // keep a closer zoom the user picked
        }
        if s < b.fit * 1.06 {
            self.set_zoom(Zoom::Fit);
        } else {
            self.set_zoom(Zoom::Scale(s));
        }
        self.scroll_board_to((x0 + x1) / 2.0, (y0 + y1) / 2.0, s);
    }
    fn scroll_board_to(&mut self, x: f32, y: f32, s: f32) {
        let v = self.scene.board.view;
        self.scroll[AREA_BOARD_X as usize] = (x * s + view::BOARD_PAD.0 - v.w / 2.0).max(0.0);
        self.scroll[AREA_BOARD_Y as usize] = (y * s + view::BOARD_PAD.1 - v.h / 2.0).max(0.0);
    }
    fn reveal_key(&mut self, k: K) {
        let Board { view: v, x, y, scale: s, .. } = self.scene.board;
        let key = keys::get(k);
        let r = Rect::new(x + key.x * s, y + key.y * s, key.w * s, key.h * s);
        if r.x < v.x || r.right() > v.right() || r.y < v.y || r.bottom() > v.bottom() {
            self.scroll_board_to(key.x + key.w / 2.0, key.y + key.h / 2.0, s);
        }
    }

    // ---- Pointer ----

    pub fn key_at(&self, x: f32, y: f32) -> Option<K> {
        match self.scene.hit(x, y)?.id {
            Some(Id::Key(k)) => Some(k),
            _ => None,
        }
    }

    pub fn mouse_down(&mut self, x: f32, y: f32) {
        self.focus_shown = false;
        let id = self.scene.hit(x, y).and_then(|i| i.id);
        if self.searching && id != Some(Id::Search) {
            self.effects.push(Effect::FocusWindow);
        }
        self.down = id;
        self.focus = id.filter(|i| !matches!(i, Id::Thumb(_) | Id::Minimize | Id::Close));
        match id {
            Some(Id::Key(k)) => {
                self.select(k);
                if self.screen_on() {
                    if self.settings.latch {
                        self.holds.toggle_latch(k);
                    } else {
                        self.holds.pointer_down(0, k);
                    }
                }
            }
            Some(Id::Thumb(a)) => self.drag = Some((a, if a == AREA_BOARD_X { x } else { y }, self.scroll[a as usize])),
            // These open or take focus on press, as Windows' own controls do.
            Some(i @ (Id::Search | Id::Example | Id::Action | Id::Setting(set::THRESHOLD | set::FN_LOCK | set::CAPS))) => {
                self.down = None;
                self.activate(i);
            }
            _ => {}
        }
    }
    pub fn mouse_move(&mut self, x: f32, y: f32) {
        self.hot = self.scene.hit(x, y).and_then(|i| i.id);
        if let Some((area, from, start)) = self.drag {
            let at = if area == AREA_BOARD_X { x } else { y };
            if let Some(s) = self.scene.scrollers.iter().find(|s| s.index == area) {
                let track = if area == AREA_BOARD_X { s.view.w } else { s.view.h };
                self.scroll[area as usize] = (start + (at - from) * s.content / track).clamp(0.0, s.max);
            }
            self.hot = Some(Id::Thumb(area));
        }
    }
    pub fn mouse_up(&mut self, x: f32, y: f32) {
        self.holds.pointer_up(0);
        self.drag = None;
        let down = self.down.take();
        let over = self.scene.hit(x, y).and_then(|i| i.id);
        if let Some(id) = down.filter(|d| Some(*d) == over && !matches!(d, Id::Key(_))) {
            self.activate(id);
        }
    }
    pub fn mouse_cancel(&mut self) {
        self.holds.pointer_up(0);
        self.down = None;
        self.drag = None;
    }

    /// Scrolls whatever is at (x, y). Steps are logical pixels. Returns whether anything can scroll.
    pub fn scroll_at(&mut self, x: f32, y: f32, dx: f32, dy: f32) -> bool {
        let b = self.scene.board;
        if b.view.contains(x, y) {
            // A wide board with nothing to scroll down to moves sideways on a plain wheel.
            let (dx, dy) = if b.max_y <= 0.0 && dx == 0.0 { (dy, 0.0) } else { (dx, dy) };
            let (sx, sy) = (AREA_BOARD_X as usize, AREA_BOARD_Y as usize);
            self.scroll[sx] = (self.scroll[sx] + dx).clamp(0.0, b.max_x);
            self.scroll[sy] = (self.scroll[sy] + dy).clamp(0.0, b.max_y);
            return b.max_x > 0.0 || b.max_y > 0.0;
        }
        let Some(s) = self.scene.scrollers.iter().find(|s| s.view.contains(x, y)) else { return false };
        let v = &mut self.scroll[s.index as usize];
        *v = (*v + dy).clamp(0.0, s.max);
        s.max > 0.0
    }

    // ---- Keyboard use of the window itself ----

    /// Handles Tab, arrows, Space and Enter. The key also shows on the board like any other.
    pub fn navigate(&mut self, vk: u32, shift: bool) {
        match vk {
            0x09 => self.tab_to_next(shift),
            0x20 | 0x0D if self.focus_shown => {
                if let Some(id) = self.focus {
                    self.activate(id);
                }
            }
            0x25..=0x28 => self.arrow(vk),
            _ => {}
        }
    }

    pub fn tab_to_next(&mut self, back: bool) {
        let mut stops: Vec<Id> = Vec::new();
        for i in self.scene.items().filter(|i| i.enabled) {
            let Some(id) = i.id else { continue };
            let skip = matches!(id, Id::Minimize | Id::Close | Id::Thumb(_));
            if !skip && (id.tab_group().is_none() || self.stop_for(id.tab_group()) == Some(id)) {
                stops.push(id);
            }
        }
        let here = self
            .focus
            .and_then(|f| stops.iter().position(|s| *s == f || (s.tab_group().is_some() && s.tab_group() == f.tab_group())));
        let n = stops.len();
        let next = match here {
            _ if n == 0 => return,
            Some(i) => (i + if back { n - 1 } else { 1 }) % n,
            None => {
                if back {
                    n - 1
                } else {
                    0
                }
            }
        };
        self.focus = Some(stops[next]);
        self.focus_shown = true;
        self.effects.push(if stops[next] == Id::Search { Effect::FocusSearch } else { Effect::FocusWindow });
        if let Id::Row(k) = stops[next] {
            self.reveal_row(k);
        }
    }

    /// The control that stands for its whole group when you tab to it.
    fn stop_for(&self, group: Option<u8>) -> Option<Id> {
        match group? {
            1 => Some(Id::Key(self.selected.unwrap_or(0))),
            2 => Some(Id::Tab(self.tab)),
            3 => SOURCES.iter().position(|s| s.0 == self.settings.source).map(|i| Id::Source(i as u8)),
            _ => {
                let rows = view::mapping_rows(self);
                let has = |id: Id| rows.iter().any(|r| r.0 == id);
                let in_list = self.focus.filter(|f| f.tab_group() == Some(4) && has(*f));
                in_list.or(self.selected.map(Id::Row).filter(|r| has(*r))).or(rows.first().map(|r| r.0))
            }
        }
    }

    fn arrow(&mut self, vk: u32) {
        let Some(focus) = self.focus else { return };
        let (ahead, vertical) = (matches!(vk, 0x27 | 0x28), matches!(vk, 0x26 | 0x28));
        let step = |i: u8, n: usize| ((i as usize + if ahead { 1 } else { n - 1 }) % n) as u8;
        match focus {
            Id::Key(k) => {
                if let Some(n) = neighbour(k, vk) {
                    self.select(n);
                    self.focus = Some(Id::Key(n));
                    self.reveal_key(n);
                }
            }
            Id::Tab(t) if !vertical && self.focus_shown => {
                let next = step(t, TABS.len());
                self.show_tab(next);
                self.focus = Some(Id::Tab(next));
            }
            Id::Source(s) if self.focus_shown => {
                let next = step(s, SOURCES.len());
                self.activate(Id::Source(next));
                self.focus = Some(Id::Source(next));
            }
            Id::Group(g) if !vertical => self.open_groups()[g as usize] = ahead,
            Id::Row(_) | Id::Group(_) if vertical => {
                let rows = view::mapping_rows(self);
                let Some(i) = rows.iter().position(|r| r.0 == focus) else { return };
                let next = if ahead { rows.get(i + 1) } else { i.checked_sub(1).and_then(|i| rows.get(i)) };
                let Some(&(id, y, h)) = next else { return };
                self.focus = Some(id);
                if let Id::Row(k) = id {
                    self.select(k);
                    self.reveal_key(k);
                }
                let list = view::mapping_list_height(self.size);
                let s = &mut self.scroll[AREA_TAB as usize];
                *s = s.min(y).max(y + h - list);
            }
            _ => {}
        }
    }

    pub fn status_line(&self) -> &'static str {
        match self.status.hook {
            _ if self.status.link.is_none() => "keyboard not connected",
            _ if self.status.paused => "paused",
            Hook::Failed => "key hook failed",
            Hook::Disabled => "development build",
            _ if self.status.fn_lock => "Fn Lock on",
            _ => "active",
        }
    }
}

pub const FN_LOCK_CHOICES: [(FnLockStart, &str); 3] =
    [(FnLockStart::Off, "Off"), (FnLockStart::On, "On"), (FnLockStart::Last, "As I left it")];

fn group_index(k: K) -> usize {
    Group::ALL.iter().position(|g| *g == keys::get(k).group).unwrap_or(0)
}

/// The nearest key in the direction of an arrow.
fn neighbour(from: K, vk: u32) -> Option<K> {
    let a = keys::get(from);
    let middle = |k: &keys::Key| (k.x + k.w / 2.0, k.y + k.h / 2.0);
    let (ax, ay) = middle(a);
    let mut best = None;
    for (i, k) in keys::all().iter().enumerate() {
        let (dx, dy) = (middle(k).0 - ax, middle(k).1 - ay);
        let (along, across) = match vk {
            0x27 => (dx, dy),
            0x25 => (-dx, dy),
            0x28 => (dy, dx),
            _ => (-dy, dx),
        };
        let d = along + across.abs() * 3.0;
        if along > 5.0 && best.is_none_or(|(b, _)| d < b) {
            best = Some((d, i as K));
        }
    }
    best.map(|b| b.1)
}
