//! The window as a list of items. The layout makes a new list after every change, and only items
//! that differ from the last one are painted again.

use super::gfx::{Align, Color, Gfx, Rect, Style};
use numpad_core::describe::ShortCap;
use numpad_core::icons::Icon;
use numpad_core::keys::{self, K, Legend, Side};

pub mod palette {
    use super::Color;
    pub const WIN: Color = Color::hex(0xF3F3F3);
    pub const PANE: Color = Color::hex(0xFAFAFA);
    pub const SURFACE: Color = Color::hex(0xFFFFFF);
    pub const LINE: Color = Color::hex(0xE2E2E2);
    pub const LINE_2: Color = Color::hex(0xD0D0D0);
    pub const ROW_LINE: Color = Color::hex(0xECECEC);
    pub const TEXT: Color = Color::hex(0x1B1B1B);
    pub const TEXT_2: Color = Color::hex(0x3D3D3D);
    pub const MUTED: Color = Color::hex(0x646464);
    pub const FAINT: Color = Color::hex(0x8C8C8C);
    pub const DISABLED: Color = Color::hex(0xA3A3A3);
    pub const HOVER: Color = Color::hex(0xEBEBEB);
    pub const PRESSED: Color = Color::hex(0xE2E2E2);
    pub const ACCENT: Color = Color::hex(0x0A5FCF);
    pub const ACCENT_TINT: Color = Color::hex(0xF2F6FD);
    pub const FOCUS: Color = Color::hex(0x0091FF);
    pub const OK: Color = Color::hex(0x3B8F4A);
    pub const WARN: Color = Color::hex(0xB06A00);
    pub const OFF_DOT: Color = Color::hex(0xB3B3B3);
    pub const CONTROL: Color = Color::hex(0x8A8A8A);
    // Keyboard
    pub const ALU_TOP: Color = Color::hex(0xD1D1D3);
    pub const ALU_BOTTOM: Color = Color::hex(0xB5B5B8);
    pub const CUT: Color = Color::rgba(46, 46, 52, 0.84);
    pub const CUT_HOVER: Color = Color::rgba(30, 30, 36, 0.82);
    pub const FACE: Color = Color::hex(0xF7F8FB);
    pub const DISH: Color = Color::rgba(30, 32, 40, 0.115);
    pub const LEGEND: Color = Color::hex(0x62646A);
    pub const LEGEND_FAINT: Color = Color::hex(0xA3A6AD);
    pub const LEGEND_STRONG: Color = Color::hex(0x1D1E22);
    pub const LED: Color = Color::hex(0x9A9CA2);
    pub const HELD_TOP: Color = Color::hex(0x4285E6);
    pub const HELD_BOTTOM: Color = Color::hex(0x2B6DD6);
    pub const HELD_EDGE: Color = Color::hex(0x1A55BB);
    pub const HELD_SELECTED: Color = Color::hex(0x0B3A8C);
}
use palette::*;

pub const BODY: Style = Style::ui(12, false);
pub const STRONG: Style = Style::ui(12, true);
pub const HEADING: Style = Style::ui(14, true);
pub const SMALL: Style = Style::ui(11, false);
pub const SMALL_STRONG: Style = Style::ui(11, true);

/// Everything that can be clicked or focused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Id {
    Minimize,
    Close,
    Cluster(u8),
    ZoomOut,
    ZoomIn,
    ZoomFit,
    Key(K),
    Chip(K),
    Clear,
    Tab(u8),
    FnLock,
    Pause,
    Example,
    Load,
    Search,
    Filter(u8),
    ExpandAll,
    CollapseAll,
    Group(u8),
    Row(K),
    Source(u8),
    MagicOnly,
    Latch,
    ClearHeld,
    ResetView,
    Refresh,
    PauseHelper,
    Setting(u8),
    RestoreMappings,
    RestoreSettings,
    Enabled,
    Action,
    Hold,
    ShowMapping,
    /// The thumb of a scroll area.
    Thumb(u8),
}

impl Id {
    /// Controls that share a tab stop. Arrow keys move inside the group.
    pub fn tab_group(self) -> Option<u8> {
        match self {
            Id::Key(_) => Some(1),
            Id::Tab(_) => Some(2),
            Id::Source(_) => Some(3),
            Id::Group(_) | Id::Row(_) => Some(4),
            _ => None,
        }
    }
    /// A number for the accessibility tree. Unique per id.
    pub fn number(self) -> u64 {
        let (kind, n) = match self {
            Id::Minimize => (1, 0),
            Id::Close => (2, 0),
            Id::Cluster(n) => (3, n),
            Id::ZoomOut => (4, 0),
            Id::ZoomIn => (5, 0),
            Id::ZoomFit => (6, 0),
            Id::Key(n) => (7, n),
            Id::Chip(n) => (8, n),
            Id::Clear => (9, 0),
            Id::Tab(n) => (10, n),
            Id::FnLock => (11, 0),
            Id::Pause => (12, 0),
            Id::Example => (13, 0),
            Id::Load => (14, 0),
            Id::Search => (15, 0),
            Id::Filter(n) => (16, n),
            Id::ExpandAll => (17, 0),
            Id::CollapseAll => (18, 0),
            Id::Group(n) => (19, n),
            Id::Row(n) => (20, n),
            Id::Source(n) => (21, n),
            Id::MagicOnly => (22, 0),
            Id::Latch => (23, 0),
            Id::ClearHeld => (24, 0),
            Id::ResetView => (25, 0),
            Id::Refresh => (26, 0),
            Id::PauseHelper => (27, 0),
            Id::Setting(n) => (28, n),
            Id::RestoreMappings => (29, 0),
            Id::RestoreSettings => (30, 0),
            Id::Enabled => (31, 0),
            Id::Action => (32, 0),
            Id::Hold => (33, 0),
            Id::ShowMapping => (34, 0),
            Id::Thumb(n) => (35, n),
        };
        kind << 8 | u64::from(n)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Draw {
    Fill(Color),
    Text {
        text: String,
        style: Style,
        color: Color,
        align: Align,
    },
    Paragraph {
        text: String,
        color: Color,
    },
    Icon {
        icon: Icon,
        stroke: f32,
        color: Color,
    },
    Battery {
        percent: Option<u8>,
        color: Color,
    },
    Dot(Color),
    /// Box around a row of segments or a list of choices.
    Frame,
    Button {
        text: String,
        icon: Option<Icon>,
    },
    /// No border until it is hovered.
    Quiet {
        text: &'static str,
        icon: Option<Icon>,
        on: bool,
    },
    Link(&'static str),
    Segment {
        text: &'static str,
        on: bool,
        first: bool,
    },
    Tab {
        text: &'static str,
        on: bool,
    },
    Switch {
        on: bool,
    },
    Select(String),
    /// The box behind the search field. The field itself is a real Windows edit control.
    SearchBox,
    Caption(Icon),
    Chassis {
        scale: f32,
    },
    Key {
        key: K,
        scale: f32,
        look: KeyLook,
    },
    Chip {
        text: String,
        note: String,
        count: usize,
        icons: [Option<Icon>; 2],
        selected: bool,
    },
    Group {
        title: &'static str,
        range: &'static str,
        count: String,
        open: bool,
    },
    Row {
        cap: ShortCap,
        cells: [String; 4],
        strong: bool,
        selected: bool,
        held: bool,
    },
    Radio {
        title: &'static str,
        note: &'static str,
        on: bool,
        last: bool,
    },
    TableRow {
        cells: [String; 3],
        head: bool,
        now: bool,
    },
    Thumb,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct KeyLook {
    pub held: bool,
    pub selected: bool,
    pub dim: bool,
    pub fn_lock: bool,
    /// Cap y position (0-1) on the chassis, for fading it into the aluminium behind it.
    pub depth: f32,
    /// Shown alone in the inspector, not on the board.
    pub alone: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: Option<Id>,
    pub rect: Rect,
    pub clip: Rect,
    pub draw: Draw,
    pub enabled: bool,
    pub hot: bool,
    pub down: bool,
    pub focus: bool,
    /// What a screen reader says, when the text on screen isn't enough.
    pub label: String,
}

impl Item {
    pub fn visible(&self) -> Rect {
        self.rect.intersect(&self.clip)
    }
}

/// Areas that scroll on their own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scroller {
    pub index: u8,
    pub view: Rect,
    pub content: f32,
    pub max: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Board {
    pub view: Rect,
    pub x: f32,
    pub y: f32,
    pub scale: f32,
    pub fit: f32,
    pub max_x: f32,
    pub max_y: f32,
}

/// Parts of the window. A change in one never makes another repaint.
pub const SECTIONS: usize = 6;

#[derive(Default)]
pub struct Scene {
    pub parts: [Vec<Item>; SECTIONS],
    pub board: Board,
    pub scrollers: Vec<Scroller>,
    /// Where the search field goes, when it is on screen.
    pub search: Option<Rect>,
}

impl Scene {
    pub fn items(&self) -> impl DoubleEndedIterator<Item = &Item> {
        self.parts.iter().flatten()
    }
    pub fn hit(&self, x: f32, y: f32) -> Option<&Item> {
        self.items().rev().find(|i| i.id.is_some() && i.visible().contains(x, y))
    }
    pub fn find(&self, id: Id) -> Option<&Item> {
        self.items().find(|i| i.id == Some(id))
    }

    /// Calls `f` with every area that looks different from `old`.
    pub fn changes(&self, old: &Scene, mut f: impl FnMut(Rect)) {
        for (new, old) in self.parts.iter().zip(&old.parts) {
            if new.len() == old.len() {
                for (a, b) in new.iter().zip(old).filter(|(a, b)| a != b) {
                    f(a.visible());
                    f(b.visible());
                }
                continue;
            }
            let same = new.iter().zip(old).take_while(|(a, b)| a == b).count();
            let tail = new[same..].iter().rev().zip(old[same..].iter().rev()).take_while(|(a, b)| a == b).count();
            new[same..new.len() - tail].iter().for_each(|i| f(i.visible()));
            old[same..old.len() - tail].iter().for_each(|i| f(i.visible()));
        }
    }

    pub fn paint(&self, g: &mut Gfx, dirty: Rect) {
        g.fill(dirty, WIN);
        for i in self.items() {
            if i.visible().intersect(&dirty).is_empty() {
                continue;
            }
            let clipped = i.rect != i.visible();
            if clipped {
                g.push_clip(i.clip);
            }
            i.paint(g);
            if clipped {
                g.pop_clip();
            }
        }
    }
}

impl Item {
    fn edge(&self, normal: Color) -> Color {
        if self.focus { FOCUS } else { normal }
    }

    fn paint(&self, g: &mut Gfx) {
        let r = g.snap_rect(self.rect);
        let line = g.hairline();
        let ink = |c: Color| if self.enabled { c } else { DISABLED };
        let bottom_line = |g: &Gfx, c| g.fill(Rect::new(r.x, r.bottom() - line, r.w, line), c);
        match &self.draw {
            Draw::Fill(c) => g.fill(r, *c),
            Draw::Text { text, style, color, align } => g.text(text, *style, self.rect, *align, *color),
            Draw::Paragraph { text, color } => g.paragraph(text, BODY, self.rect, *color),
            Draw::Icon { icon, stroke, color } => g.icon(*icon, self.rect, *stroke, *color),
            Draw::Battery { percent, color } => {
                g.icon(Icon::Battery, self.rect, 1.3, *color);
                if let Some(p) = percent {
                    let w = (12.0 * f32::from(*p) / 100.0).max(1.0);
                    let c = if *p <= 10 { WARN } else { *color };
                    g.fill_round(Rect::new(self.rect.x + 3.0, self.rect.y + 6.0, w, 4.0), 0.6, c);
                }
            }
            Draw::Dot(c) => g.circle(self.rect.x + self.rect.w / 2.0, self.rect.y + self.rect.h / 2.0, self.rect.w / 2.0, *c),
            Draw::Frame => {
                g.fill_round(r, 4.0, SURFACE);
                g.border(r, 4.0, line, LINE_2);
            }
            Draw::Button { text, icon } => {
                let face = match () {
                    _ if !self.enabled => Color::hex(0xF6F6F6),
                    _ if self.down => PRESSED,
                    _ if self.hot => Color::hex(0xF5F5F5),
                    _ => Color::hex(0xFDFDFD),
                };
                g.fill_round(r, 4.0, face);
                g.border(r, 4.0, line, self.edge(LINE_2));
                let mut t = self.rect;
                if let Some(i) = icon {
                    let at = Rect::new(r.x + 11.0, r.y + (r.h - 14.0) / 2.0, 14.0, 14.0);
                    g.icon(*i, at, 1.5, ink(TEXT));
                    t = Rect::new(at.right() + 5.0, t.y, r.right() - at.right() - 5.0, t.h);
                    g.text(text, BODY, t, Align::Left, ink(TEXT));
                } else {
                    g.text(text, BODY, t, Align::Center, ink(TEXT));
                }
            }
            Draw::Quiet { text, icon, on } => {
                if *on || self.down {
                    g.fill_round(r, 4.0, PRESSED);
                } else if self.hot {
                    g.fill_round(r, 4.0, HOVER);
                }
                if self.focus {
                    g.border(r, 4.0, line, FOCUS);
                }
                match icon {
                    Some(i) => {
                        let at = Rect::new(r.x + (r.w - 16.0) / 2.0, r.y + (r.h - 16.0) / 2.0, 16.0, 16.0);
                        g.icon(*i, at, 1.3, ink(TEXT_2));
                    }
                    None => g.text(text, BODY, self.rect, Align::Center, ink(TEXT_2)),
                }
            }
            Draw::Link(text) => {
                g.text(text, BODY, self.rect, Align::Center, ink(if self.hot { TEXT } else { TEXT_2 }));
                if self.hot {
                    g.fill(Rect::new(r.x + 2.5, r.y + r.h / 2.0 + 6.0, r.w - 5.0, line), TEXT_2);
                }
                if self.focus {
                    g.border(r, 3.0, line, FOCUS);
                }
            }
            Draw::Segment { text, on, first } => {
                if *on || self.down {
                    g.fill(r, PRESSED);
                } else if self.hot {
                    g.fill(r, Color::hex(0xF4F4F4));
                }
                if !first {
                    g.fill(Rect::new(r.x, r.y, line, r.h), LINE);
                }
                if self.focus {
                    g.border(r, 0.0, line, FOCUS);
                }
                g.text(text, BODY, self.rect, Align::Center, if *on { TEXT } else { TEXT_2 });
            }
            Draw::Tab { text, on } => {
                let c = if *on || self.hot { TEXT } else { MUTED };
                g.text(text, BODY, Rect { h: self.rect.h - 1.0, ..self.rect }, Align::Center, c);
                if *on {
                    g.fill(Rect::new(r.x, r.bottom() - 2.0 * line, r.w, 2.0 * line), ACCENT);
                }
                if self.focus {
                    g.border(r, 0.0, line, FOCUS);
                }
            }
            Draw::Switch { on } => {
                let (fill, edge, knob) = match (*on, self.enabled) {
                    (true, true) => (ACCENT, ACCENT, SURFACE),
                    (true, false) => (LINE_2, LINE_2, SURFACE),
                    (false, true) => (SURFACE, CONTROL, Color::hex(0x5C5C5C)),
                    (false, false) => (SURFACE, LINE_2, LINE_2),
                };
                g.fill_round(r, r.h / 2.0, fill);
                g.border(r, r.h / 2.0, line, self.edge(edge));
                let x = if *on { r.right() - 8.0 } else { r.x + 8.0 };
                g.circle(x, r.y + r.h / 2.0, 4.0, knob);
            }
            Draw::Select(text) => {
                g.fill_round(r, 4.0, if self.enabled { SURFACE } else { Color::hex(0xF6F6F6) });
                g.border(r, 4.0, line, self.edge(if self.hot && self.enabled { FAINT } else { LINE_2 }));
                let t = Rect::new(self.rect.x + 8.0, self.rect.y, self.rect.w - 28.0, self.rect.h);
                g.text(text, BODY, t, Align::Left, ink(TEXT));
                let at = Rect::new(r.right() - 19.0, r.y + (r.h - 13.0) / 2.0, 13.0, 13.0);
                g.icon(Icon::ChevronDown, at, 1.5, ink(MUTED));
            }
            Draw::SearchBox => {
                g.fill_round(r, 4.0, SURFACE);
                g.border(r, 4.0, line, self.edge(LINE_2));
                g.icon(Icon::Search, Rect::new(r.x + 6.0, r.y + 4.5, 15.0, 15.0), 1.5, FAINT);
            }
            Draw::Caption(icon) => {
                let close = self.id == Some(Id::Close);
                let (fill, c) = match (self.hot, self.down, close) {
                    (true, true, true) => (Some(Color::hex(0xB22A1B)), SURFACE),
                    (true, false, true) => (Some(Color::hex(0xC42B1C)), SURFACE),
                    (true, true, false) => (Some(Color::hex(0xDDDDDD)), TEXT),
                    (true, false, false) => (Some(Color::hex(0xE7E7E7)), TEXT),
                    _ => (None, TEXT),
                };
                if let Some(f) = fill {
                    g.fill(r, f);
                }
                let s = 12.0;
                g.icon(*icon, Rect::new(g.snap(r.x + (r.w - s) / 2.0), g.snap(r.y + (r.h - s) / 2.0), s, s), 1.35, c);
            }
            Draw::Chassis { scale } => {
                let r = g.snap_rect(self.rect.inset(CHASSIS_SHADOW, CHASSIS_SHADOW));
                paint_chassis(g, r, *scale)
            }
            Draw::Key { key, scale, look } => paint_key(g, r, *key, *scale, *look, self.hot && self.enabled, self.focus),
            Draw::Chip { text, note, count, icons, selected } => {
                g.fill_round(r, 3.0, if self.hot { Color::hex(0xF8F8F8) } else { SURFACE });
                g.border(
                    r,
                    3.0,
                    line,
                    if self.focus {
                        FOCUS
                    } else if *selected {
                        ACCENT
                    } else {
                        LINE_2
                    },
                );
                let mut x = self.rect.x + 8.0;
                for i in icons.iter().flatten() {
                    g.icon(*i, Rect::new(x, r.y + 5.0, 12.0, 12.0), 1.4, FAINT);
                    x += 16.0;
                }
                let mut put = |s: &str, c| {
                    let w = g.width(s, BODY);
                    g.text(s, BODY, Rect::new(x, self.rect.y, w, self.rect.h), Align::Left, c);
                    x += w + 4.0;
                };
                put(text, if self.id.is_some() { TEXT } else { MUTED });
                if !note.is_empty() {
                    put(note, FAINT);
                }
                if *count > 1 {
                    put(&format!("\u{D7}{count}"), MUTED);
                }
            }
            Draw::Group { title, range, count, open } => {
                g.fill(r, Color::hex(if self.hot { 0xECECEC } else { 0xF1F1F1 }));
                bottom_line(g, LINE);
                let chevron = if *open { Icon::ChevronDown } else { Icon::ChevronRight };
                g.icon(chevron, Rect::new(r.x + 7.0, r.y + 7.0, 12.0, 12.0), 1.6, MUTED);
                let mut t = Rect::new(self.rect.x + 25.0, self.rect.y, self.rect.w - 32.0, self.rect.h);
                g.text(count, BODY, t, Align::Right, MUTED);
                g.text(title, STRONG, t, Align::Left, TEXT);
                t.x += g.width(title, STRONG) + 5.5;
                g.text(range, BODY, t, Align::Left, MUTED);
                if self.focus {
                    g.border(r, 0.0, line, FOCUS);
                }
            }
            Draw::Row { cap, cells, strong, selected, held } => {
                if *selected {
                    g.fill(r, ACCENT_TINT);
                } else if self.hot {
                    g.fill(r, WIN);
                }
                bottom_line(g, ROW_LINE);
                if *selected || self.focus {
                    g.border(r, 0.0, line, if self.focus { FOCUS } else { ACCENT });
                }
                let cols = row_columns(self.rect);
                let cell = |i: usize| Rect::new(cols[i].0, self.rect.y, cols[i].1, self.rect.h - 1.0);
                let style = Style::cap(11.0);
                let cap_w = match cap {
                    ShortCap::Text(t) => (g.width(t, style) + 10.0).max(22.0),
                    ShortCap::Icon(_) => 22.0,
                };
                let c = g.snap_rect(Rect::new(cell(0).x, r.y + 3.0, cap_w, 18.0));
                g.fill_round(c, 3.0, SURFACE);
                g.border(c, 3.0, line, Color::hex(0xC4C4C8));
                match cap {
                    ShortCap::Text(t) => g.text(t, style, c, Align::Center, LEGEND),
                    ShortCap::Icon(i) => {
                        g.icon(*i, Rect::new(c.x + (c.w - 13.0) / 2.0, c.y + (c.h - 13.0) / 2.0, 13.0, 13.0), 1.7, LEGEND)
                    }
                }
                let x = c.right() + 7.0;
                let name = Rect::new(x, cell(0).y, (cell(0).right() - x).max(0.0), cell(0).h);
                g.text(&cells[0], BODY, name, Align::Left, TEXT);
                if *held {
                    let x = x + g.width(&cells[0], BODY) + 6.0;
                    g.text("held", BODY, Rect { x, w: (cell(0).right() - x).max(1.0), ..name }, Align::Left, ACCENT);
                }
                g.text(&cells[1], BODY, cell(1), Align::Left, TEXT);
                g.text(&cells[2], BODY, cell(2), Align::Left, TEXT);
                let (s, c) = if *strong { (STRONG, TEXT) } else { (BODY, MUTED) };
                g.text(&cells[3], s, cell(3), Align::Left, c);
            }
            Draw::Radio { title, note, on, last } => {
                if self.hot {
                    g.fill_round(r.inset(line, line), 3.0, Color::hex(0xF6F6F6));
                }
                if !last {
                    bottom_line(g, ROW_LINE);
                }
                if self.focus {
                    g.border(r, 3.0, line, FOCUS);
                }
                let (x, y) = (r.x + 16.5, r.y + 14.5);
                g.circle(x, y, 6.5, SURFACE);
                g.ring(x, y, 6.5, line, if *on { ACCENT } else { CONTROL });
                if *on {
                    g.circle(x, y, 3.2, ACCENT);
                }
                let t = Rect::new(self.rect.x + 32.0, self.rect.y + 6.0, self.rect.w - 40.0, BODY.line());
                g.text(title, STRONG, t, Align::Left, TEXT);
                g.text(note, BODY, Rect { y: t.y + t.h, ..t }, Align::Left, MUTED);
            }
            Draw::TableRow { cells, head, now } => {
                if *now {
                    g.fill(r, Color::hex(0xEFEFEF));
                }
                bottom_line(g, ROW_LINE);
                let (s, c) = if *now { (SMALL_STRONG, TEXT) } else { (SMALL, if *head { MUTED } else { TEXT }) };
                let x = [3.0, 0.23 * self.rect.w, 0.63 * self.rect.w, self.rect.w];
                for (i, text) in cells.iter().enumerate() {
                    let at = Rect::new(self.rect.x + x[i], self.rect.y, x[i + 1] - x[i] - 4.0, self.rect.h - 1.0);
                    g.text(text, s, at, Align::Left, c);
                }
            }
            Draw::Thumb => {
                let c = if self.hot || self.down { Color::hex(0x8A8A8A) } else { Color::hex(0xC2C2C2) };
                let bar = if r.w < r.h { r.inset((r.w - 4.0) / 2.0, 1.0) } else { r.inset(1.0, (r.h - 4.0) / 2.0) };
                g.fill_round(bar, 2.0, c);
            }
        }
    }
}

/// Left edge and width of the four columns in the mapping list.
pub fn row_columns(r: Rect) -> [(f32, f32); 4] {
    const LAST: f32 = 82.0;
    const GAP: f32 = 10.0;
    let share = (r.w - 18.0 - LAST - 3.0 * GAP) / 3.6;
    let (a, b, c) = (share * 1.25, share * 1.35, share);
    let x = r.x + 9.0;
    [(x, a), (x + a + GAP, b), (x + a + b + 2.0 * GAP, c), (x + a + b + c + 3.0 * GAP, LAST)]
}

/// How far the shadow under the board can reach.
pub const CHASSIS_SHADOW: f32 = 28.0;

fn paint_chassis(g: &mut Gfx, r: Rect, s: f32) {
    let radius = keys::CHASSIS_R * s;
    let line = g.hairline();
    // The board floats a little above the desk.
    g.shadow(Rect::new(r.x + 14.0, r.y + 24.0, r.w - 28.0, r.h - 28.0), 9.0, 0.40, r.bottom() - radius);
    g.fill_round(Rect { y: r.y + line, ..r }, radius, Color::rgba(0, 0, 0, 0.14));
    g.fill_round_fade(r, radius, ALU_TOP, ALU_BOTTOM, 1.0);
    // A light line along the top edge, and a fine darker one all around.
    g.push_clip(Rect { h: radius, ..r });
    g.border(Rect { y: r.y + line, ..r }, radius, line, Color::rgba(255, 255, 255, 0.45));
    g.pop_clip();
    g.border(r, radius, line, Color::rgba(0, 0, 0, 0.13));
}

fn paint_key(g: &mut Gfx, r: Rect, k: K, s: f32, look: KeyLook, hot: bool, focus: bool) {
    let key = keys::get(k);
    let radius = keys::CAP_R * s;
    let line = g.hairline();
    // A dimmed cap is the cap at 36% over the aluminium behind it.
    let behind = ALU_TOP.mix(ALU_BOTTOM, look.depth);
    let tone = |c: Color| if look.dim { behind.mix(c, 0.36) } else { c };

    let face = match () {
        _ if look.held => HELD_BOTTOM,
        _ if look.selected => ACCENT_TINT,
        _ if hot => SURFACE,
        _ => FACE,
    };
    if look.held {
        g.fill_round_fade(r, radius, tone(HELD_TOP), tone(HELD_BOTTOM), 1.0);
    } else {
        g.fill_round(r, radius, tone(face));
        if key.dished {
            g.fill_round_fade(r, radius, tone(DISH.over(face)), tone(face), 0.42);
        }
        // The lower edge catches a little shade.
        let edge = (1.6 * s).max(0.5);
        g.fill(
            Rect::new(r.x + radius / 2.0, r.bottom() - line - edge, r.w - radius, edge),
            tone(Color::rgba(0, 0, 0, 0.05).over(face)),
        );
    }
    let (width, edge) = match () {
        _ if look.held && (look.selected || focus) => (2.0 * line, HELD_SELECTED),
        _ if focus => (2.0 * line, FOCUS),
        _ if look.selected => (2.0 * line, ACCENT),
        _ if look.held => (line, HELD_EDGE),
        _ if hot => (line, CUT_HOVER.over(face)),
        _ => (line, CUT.over(face)),
    };
    g.border(r, radius, width, tone(edge));

    let white = Color::hex(0xFFFFFF);
    let ink = tone(if look.held { white } else { LEGEND });
    // With Function Lock on, the media symbols lead and the F labels step back.
    let lead = look.fn_lock && key.group == keys::Group::Media && !look.held;
    let (symbol, label) = if lead { (tone(LEGEND_STRONG), tone(LEGEND_FAINT)) } else { (ink, ink) };
    let mark = if look.held { tone(HELD_BOTTOM.mix(white, 0.7)) } else { tone(LEGEND_FAINT) };

    let (big, word) = (Style::cap(25.0 * s), Style::cap(16.0 * s));
    // The F labels and the signs above the digits are printed smaller than the rest. That is too small
    // to read at 100%, so they only take their real size once there are enough pixels for it.
    let fine = |real: f32, readable: f32, pixels: f32| Style::cap((readable * s).min((real * s).max(pixels / g.pixels())));
    let (f_label, sign) = (fine(12.5, 16.0, 11.0), fine(17.0, 21.0, 14.0));
    let pad = 11.0 * s;
    let low = Rect::new(r.x + pad, r.bottom() - 11.0 * s - word.line(), r.w - 2.0 * pad, word.line());
    let align = |side| if side == Side::Left { Align::Left } else { Align::Right };
    let middle = |size: f32| Rect::new(r.x + (r.w - size) / 2.0, r.y + (r.h - size) / 2.0, size, size);
    match key.legend {
        Legend::Blank => {}
        Legend::Big(t) => g.text(t, big, Rect { y: r.y - 0.5 * s, ..r }, Align::Center, ink),
        Legend::Dual(a, b) => {
            let digit = b.starts_with(|c: char| c.is_ascii_digit());
            let (top, gap) = (if digit { sign } else { Style::cap(21.0 * s) }, 6.0 * s);
            let y = r.y + (r.h - top.line() - gap - big.line()) / 2.0;
            g.text(a, top, Rect::new(r.x, y, r.w, top.line()), Align::Center, ink);
            g.text(b, big, Rect::new(r.x, y + top.line() + gap, r.w, big.line()), Align::Center, ink);
        }
        Legend::Corner(t, side) => {
            g.text(t, word, low, align(side), ink);
            if key.id == "caps" {
                let c = if look.held { mark } else { tone(LED) };
                g.circle(r.x + pad + 3.0 * s, r.y + pad + 3.0 * s, (3.2 * s).max(1.0), c);
            }
        }
        Legend::Word(t) => g.text(t, word, r, Align::Center, ink),
        Legend::Lines(a, b) => {
            let h = 19.2 * s;
            let y = r.y + r.h / 2.0 - h;
            g.text(a, word, Rect::new(r.x, y, r.w, h), Align::Center, ink);
            g.text(b, word, Rect::new(r.x, y + h, r.w, h), Align::Center, ink);
        }
        Legend::IconWord(i, t) => {
            let size = 23.0 * s;
            g.icon(i, Rect::new(r.x + (r.w - size) / 2.0, r.y + 15.0 * s, size, size), 1.5, ink);
            g.text(t, word, Rect { y: low.y - 5.0 * s, ..low }, Align::Center, ink);
        }
        Legend::Modifier(t, i, side) => {
            let size = 20.0 * s;
            let x = if side == Side::Left { r.x + pad - 1.0 * s } else { r.right() - pad - size + 1.0 * s };
            g.icon(i, Rect::new(x, r.y + 8.0 * s, size, size), 1.5, ink);
            g.text(t, word, low, align(side), ink);
        }
        Legend::FKey(t, i) => {
            if let Some(i) = i {
                let size = 25.0 * s;
                g.icon(i, Rect::new(r.x + (r.w - size) / 2.0, r.y + 13.0 * s, size, size), 1.5, symbol);
            }
            g.text(t, f_label, low, Align::Center, label);
        }
        Legend::Symbol(i) => g.icon(i, middle(25.0 * s), 1.5, ink),
        Legend::Arrow(i) => g.icon(i, middle(19.0 * s), 1.5, ink),
        Legend::Low(t) => g.text(t, f_label, low, Align::Center, ink),
    }
    if key.bump {
        let (w, h) = (g.snap(12.0 * s), g.snap((2.2 * s).max(1.0)));
        g.fill(Rect::new(r.x + (r.w - w) / 2.0, r.bottom() - 12.0 * s - h, w, h), mark);
    }
}
