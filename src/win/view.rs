//! Where everything goes. Sizes come from docs/ui/styles.css, in logical pixels, for a window of
//! 1000 x 640. On a smaller screen the lower pane gives up height first.

use super::engine::{self, Hook};
use super::gfx::{Align, Color, Gfx, Rect, Style};
use super::scene::{palette::*, *};
use super::ui::*;
use numpad_core::describe::{self, By, EXAMPLES};
use numpad_core::icons::Icon;
use numpad_core::keys::{self, Group, K};
use numpad_core::mapping::{SLOTS, SlotKind, slot_of};
use std::sync::atomic::Ordering::Relaxed;

/// Space around the board: left/right and top. The bottom has two more.
pub const BOARD_PAD: (f32, f32) = (19.0, 7.0);
const BOARD_BOTTOM: f32 = 9.0;
const TITLE_H: f32 = 36.0;
const STAGE_BAR_H: f32 = 30.0;
const STRIP_H: f32 = 34.0;
const TABS_H: f32 = 34.0;
const PAD: f32 = 14.0;
pub const CAPTION_W: f32 = 46.0;

fn board_h(h: f32) -> f32 {
    if h < 600.0 { 220.0 } else { 278.0 }
}
fn body_top(h: f32) -> f32 {
    TITLE_H + STAGE_BAR_H + board_h(h) + 1.0 + STRIP_H + TABS_H
}
fn inspector_w(w: f32) -> f32 {
    if w < 900.0 { 260.0 } else { 300.0 }
}
/// Room for the board inside its padding.
pub fn board_room(view: Rect) -> (f32, f32) {
    (view.w - 2.0 * BOARD_PAD.0, view.h - BOARD_PAD.1 - BOARD_BOTTOM)
}

const LINE_H: f32 = 16.8;
const TOOLS_H: f32 = 24.0;
const COLS_H: f32 = 21.0;
const GROUP_H: f32 = 26.0;
const ROW_H: f32 = 25.0;

pub fn mapping_list_height(size: (f32, f32)) -> f32 {
    size.1 - 10.0 - (body_top(size.1) + 10.0 + TOOLS_H + 8.0 + COLS_H)
}

/// Every group and row in the mapping list: id, y inside the list, height.
pub fn mapping_rows(a: &App) -> Vec<(Id, f32, f32)> {
    let mut out = Vec::new();
    let mut y = 0.0;
    for (n, g) in Group::ALL.iter().enumerate() {
        let mut shown = describe::in_group(*g).filter(|k| a.matches(*k)).peekable();
        if shown.peek().is_none() {
            continue;
        }
        out.push((Id::Group(n as u8), y, GROUP_H));
        y += GROUP_H;
        if a.is_open(n) {
            for k in shown {
                out.push((Id::Row(k), y, ROW_H));
                y += ROW_H;
            }
        }
    }
    out
}

struct Builder<'a> {
    a: &'a App,
    g: &'a mut Gfx,
    s: Scene,
    part: usize,
    clip: Rect,
}

pub fn build(a: &App, g: &mut Gfx) -> Scene {
    let (w, h) = a.size;
    let window = Rect::new(0.0, 0.0, w, h);
    let mut b = Builder { a, g, s: Scene::default(), part: 0, clip: window };
    b.title(w);
    b.part = 1;
    b.stage(Rect::new(0.0, TITLE_H, w, STAGE_BAR_H + board_h(h) + 1.0));
    b.part = 2;
    b.strip(Rect::new(0.0, TITLE_H + STAGE_BAR_H + board_h(h) + 1.0, w, STRIP_H));
    b.part = 3;
    b.tab_bar(Rect::new(0.0, body_top(h) - TABS_H, w, TABS_H));
    let side = inspector_w(w);
    let (top, left) = (body_top(h), w - side);
    b.part = 4;
    b.fill(Rect::new(0.0, top, left, h - top), PANE);
    let body = Rect::new(PAD, top + 10.0, left - 2.0 * PAD, h - top - 20.0);
    match a.tab {
        MAPPINGS => b.mappings(body),
        SOURCE => b.source(body),
        DEVICE => b.device(body),
        SETTINGS => b.settings(body),
        _ => b.live(body),
    }
    b.part = 5;
    b.inspector(Rect::new(left, top, side, h - top));
    b.s
}

impl Builder<'_> {
    // ---- Building blocks ----

    fn add(&mut self, id: Option<Id>, rect: Rect, draw: Draw) -> &mut Item {
        let is = |x: Option<Id>| id.is_some() && x == id;
        let item = Item {
            id,
            rect,
            clip: self.clip,
            draw,
            enabled: true,
            hot: is(self.a.hot),
            down: is(self.a.down) && is(self.a.hot),
            focus: self.a.focus_shown && is(self.a.focus),
            label: String::new(),
        };
        let list = &mut self.s.parts[self.part];
        list.push(item);
        list.last_mut().expect("just added")
    }
    fn fill(&mut self, r: Rect, c: Color) {
        self.add(None, r, Draw::Fill(c));
    }
    fn hline(&mut self, x: f32, y: f32, w: f32, c: Color) {
        let h = self.g.hairline();
        self.fill(Rect::new(x, y, w, h), c);
    }
    fn text(&mut self, t: impl Into<String>, style: Style, r: Rect, align: Align, color: Color) {
        self.add(None, r, Draw::Text { text: t.into(), style, color, align });
    }
    /// Text at its own width. Returns where it ends.
    fn run(&mut self, t: &str, style: Style, x: f32, y: f32, h: f32, color: Color) -> f32 {
        let w = self.g.width(t, style);
        self.text(t, style, Rect::new(x, y, w, h), Align::Left, color);
        x + w
    }
    fn button(&mut self, id: Id, t: &str, x: f32, y: f32) -> &mut Item {
        let w = (self.g.width(t, BODY) + 22.0).round();
        self.add(Some(id), Rect::new(x, y, w, 24.0), Draw::Button { text: t.into(), icon: None })
    }
    fn switch(&mut self, id: Id, right: f32, middle: f32, on: bool, label: &str) -> &mut Item {
        let i = self.add(Some(id), Rect::new(right - 30.0, middle - 8.0, 30.0, 16.0), Draw::Switch { on });
        i.label = label.into();
        i
    }
    fn segments(&mut self, x: f32, y: f32, pad: f32, names: &[&'static str], on: u8, id: fn(u8) -> Id) -> f32 {
        let line = self.g.hairline();
        let widths: Vec<f32> = names.iter().map(|n| (self.g.width(n, BODY) + pad).round()).collect();
        let total: f32 = widths.iter().sum::<f32>() + 2.0 * line;
        self.add(None, Rect::new(x, y, total, 24.0), Draw::Frame);
        let mut at = x + line;
        for (i, w) in widths.iter().enumerate() {
            let r = Rect::new(at, y + line, *w, 24.0 - 2.0 * line);
            self.add(Some(id(i as u8)), r, Draw::Segment { text: names[i], on: on as usize == i, first: i == 0 });
            at += w;
        }
        x + total
    }
    /// Label on the left, value on the right, with a line under it.
    fn fact(&mut self, r: Rect, y: f32, name: &str, dot: Option<Color>, value: impl Into<String>) -> f32 {
        let h = 25.8;
        self.text(name, BODY, Rect::new(r.x + 1.0, y, 96.0, h - 1.0), Align::Left, MUTED);
        let mut x = r.x + 105.0;
        if let Some(c) = dot {
            self.add(None, Rect::new(x, y + (h - 7.0) / 2.0, 6.0, 6.0), Draw::Dot(c));
        }
        x += 13.0;
        self.text(value, BODY, Rect::new(x, y, r.right() - x, h - 1.0), Align::Left, TEXT);
        self.hline(r.x, y + h - 1.0, r.w, ROW_LINE);
        y + h
    }
    /// Opens a scroll area. Everything added until `end_scroll` moves with it. Returns its offset.
    fn begin_scroll(&mut self, area: u8, view: Rect) -> f32 {
        self.clip = view;
        self.a.scroll[area as usize]
    }
    fn end_scroll(&mut self, area: u8, view: Rect, content: f32) {
        let max = (content - view.h).max(0.0);
        self.clip = Rect::new(0.0, 0.0, self.a.size.0, self.a.size.1);
        self.s.scrollers.push(Scroller { index: area, view, content, max });
        if max > 0.0 {
            let h = (view.h * view.h / content).max(24.0);
            let y = view.y + (view.h - h) * (self.a.scroll[area as usize].min(max) / max);
            self.add(Some(Id::Thumb(area)), Rect::new(view.right() + 1.0, y, 10.0, h), Draw::Thumb);
        }
    }

    // ---- Title row ----

    fn title(&mut self, w: f32) {
        let h = TITLE_H - 1.0;
        self.hline(0.0, h, w, LINE);
        self.add(None, Rect::new(14.0, 10.0, 16.0, 16.0), Draw::Icon { icon: Icon::Glyph, stroke: 1.1, color: TEXT_2 });
        let x = self.run("Magic Keyboard", STRONG, 38.0, 0.0, h, TEXT);
        let x = self.run("A1843", BODY, x + 7.5, 0.0, h, MUTED);
        if self.a.dev {
            self.run("Development build", BODY, x + 8.0, 0.0, h, FAINT);
        }

        self.add(Some(Id::Close), Rect::new(w - CAPTION_W, 0.0, CAPTION_W, h), Draw::Caption(Icon::Close)).label = "Close".into();
        self.add(Some(Id::Minimize), Rect::new(w - 2.0 * CAPTION_W, 0.0, CAPTION_W, h), Draw::Caption(Icon::Minus)).label =
            "Minimize".into();

        // Readouts, from the right.
        let mut right = w - 2.0 * CAPTION_W - PAD;
        let s = &self.a.status;
        let mut texts: Vec<(Draw, f32, String)> = Vec::new();
        if s.link.is_some() {
            let text = match s.battery {
                Some(b) if b.charging => format!("{}%, charging", b.percent),
                Some(b) => format!("{}%", b.percent),
                None => "Battery unknown".into(),
            };
            texts.push((Draw::Battery { percent: s.battery.map(|b| b.percent), color: MUTED }, 20.0, text));
        }
        let icon = if s.link == Some(numpad_core::device_id::Link::Usb) { Icon::Usb } else { Icon::Bluetooth };
        let color = if s.link.is_some() { MUTED } else { FAINT };
        let text = if s.link.is_some() { "Connected" } else { "Not connected" };
        texts.push((Draw::Icon { icon, stroke: 1.3, color }, 16.0, text.into()));
        for (draw, icon_w, text) in texts {
            let tw = self.g.width(&text, BODY);
            self.text(text, BODY, Rect::new(right - tw, 0.0, tw, h), Align::Left, MUTED);
            right -= tw + 5.0 + icon_w;
            self.add(None, Rect::new(right, 10.0, icon_w, 16.0), draw);
            right -= PAD;
        }
    }

    // ---- Keyboard ----

    fn stage(&mut self, r: Rect) {
        let a = self.a;
        self.fill(r, PANE);
        self.hline(0.0, r.bottom() - 1.0, r.w, LINE);
        let y = r.y + 3.0;
        let names = CLUSTERS.map(|c| c.0);
        self.segments(PAD, y, 21.0, &names, a.cluster, Id::Cluster);

        let view = Rect::new(0.0, r.y + STAGE_BAR_H, r.w, r.h - STAGE_BAR_H - 1.0);
        let (room_w, room_h) = board_room(view);
        let fit = (room_w / keys::CHASSIS_W).min(room_h / keys::CHASSIS_H).clamp(0.12, 1.5);
        let scale = match a.zoom {
            Zoom::Fit => fit,
            Zoom::Scale(s) => s,
        };
        let (bw, bh) = (keys::CHASSIS_W * scale, keys::CHASSIS_H * scale);
        let (max_x, max_y) = ((bw - room_w).max(0.0), (bh - room_h).max(0.0));
        // Fit rounds to a hair over the room it has. That is not something to scroll.
        let (max_x, max_y) = (if max_x < 1.0 { 0.0 } else { max_x }, if max_y < 1.0 { 0.0 } else { max_y });
        let place = |start: f32, pad: f32, room: f32, size: f32, max: f32, scroll: f32| {
            start + pad + if max > 0.0 { -scroll.clamp(0.0, max) } else { (room - size) / 2.0 }
        };
        let x = place(view.x, BOARD_PAD.0, room_w, bw, max_x, a.scroll[AREA_BOARD_X as usize]);
        let y0 = place(view.y, BOARD_PAD.1, room_h, bh, max_y, a.scroll[AREA_BOARD_Y as usize]);
        self.s.board = Board { view, x, y: y0, scale, fit, max_x, max_y };

        // Zoom buttons.
        let zoom = |icon| Draw::Quiet { text: "", icon: Some(icon), on: false };
        let right = r.w - PAD;
        let fit_on = a.zoom == Zoom::Fit;
        self.add(
            Some(Id::ZoomFit),
            Rect::new(right - 32.0, y, 32.0, 24.0),
            Draw::Quiet { text: "Fit", icon: None, on: fit_on },
        )
        .label = "Fit the keyboard".into();
        self.add(Some(Id::ZoomIn), Rect::new(right - 58.0, y, 24.0, 24.0), zoom(Icon::Plus)).label = "Zoom in".into();
        let percent = format!("{}%", (scale / keys::BASE_SCALE * 100.0).round());
        self.text(percent, BODY, Rect::new(right - 100.0, y, 40.0, 24.0), Align::Center, MUTED);
        self.add(Some(Id::ZoomOut), Rect::new(right - 126.0, y, 24.0, 24.0), zoom(Icon::Minus)).label = "Zoom out".into();

        // The board.
        self.clip = view;
        // The shadow falls outside the chassis, and has to be repainted with whatever is there.
        let around = Rect::new(x, y0, bw, bh).inset(-CHASSIS_SHADOW, -CHASSIS_SHADOW);
        self.add(None, around, Draw::Chassis { scale });
        let cluster = CLUSTERS[a.cluster as usize].1;
        let searching = a.tab == MAPPINGS && a.filtering();
        for (i, k) in keys::all().iter().enumerate() {
            let i = i as K;
            let outside = cluster.is_some_and(|c| c != k.cluster) || (searching && !a.matches(i));
            let look = KeyLook {
                held: a.holds.is_held(i),
                selected: a.selected == Some(i),
                dim: outside && a.settings.dim_others,
                fn_lock: a.status.fn_lock,
                depth: (k.y + k.h / 2.0) / keys::CHASSIS_H,
                alone: false,
            };
            let at = Rect::new(x + k.x * scale, y0 + k.y * scale, k.w * scale, k.h * scale);
            self.add(Some(Id::Key(i)), at, Draw::Key { key: i, scale, look }).label = k.name.into();
        }
        self.clip = Rect::new(0.0, 0.0, a.size.0, a.size.1);
        if max_x > 0.0 {
            let w = view.w * room_w / bw;
            let at = (view.w - w) * (a.scroll[AREA_BOARD_X as usize] / max_x).clamp(0.0, 1.0);
            self.add(Some(Id::Thumb(AREA_BOARD_X)), Rect::new(at, view.bottom() - 9.0, w, 9.0), Draw::Thumb);
            self.s.scrollers.push(Scroller {
                index: AREA_BOARD_X,
                view: Rect::new(0.0, view.bottom() - 9.0, view.w, 9.0),
                content: bw + 2.0 * BOARD_PAD.0,
                max: max_x,
            });
        }
        if max_y > 0.0 {
            let h = view.h * room_h / bh;
            let at = view.y + (view.h - h) * (a.scroll[AREA_BOARD_Y as usize] / max_y).clamp(0.0, 1.0);
            self.add(Some(Id::Thumb(AREA_BOARD_Y)), Rect::new(view.right() - 10.0, at, 10.0, h), Draw::Thumb);
            let track = Rect::new(view.right() - 10.0, view.y, 10.0, view.h);
            self.s.scrollers.push(Scroller { index: AREA_BOARD_Y, view: track, content: bh + 16.0, max: max_y });
        }
    }

    // ---- Held keys ----

    fn strip(&mut self, r: Rect) {
        let a = self.a;
        let h = r.h - 1.0;
        self.hline(0.0, r.y + h, r.w, LINE);
        let chips = a.holds.chips();
        let x = self.run("Held", BODY, PAD, r.y, h, MUTED);
        let count = chips.len().to_string();
        let x = self.run(&count, BODY, x + 7.5, r.y, h, if chips.is_empty() { FAINT } else { TEXT }).max(x + 21.5) + 8.0;

        let clear_w = self.g.width("Clear", BODY) + 22.0;
        let empty = a.holds.is_empty();
        self.button(Id::Clear, "Clear", r.w - PAD - clear_w.round(), r.y + 4.5).enabled = !empty;
        let mut right = r.w - PAD - clear_w - 8.0;

        // What it adds up to, next to Clear.
        let lines = describe::predict(a.holds.iter(), &a.settings.config, a.status.fn_lock, a.helper_on());
        if let Some(main) = lines.first() {
            let more = if lines.len() > 1 { format!("+{}", lines.len() - 1) } else { String::new() };
            let by = if main.by == By::Pass { "" } else { main.by.text() };
            for t in [more.as_str(), by] {
                if !t.is_empty() {
                    let w = self.g.width(t, BODY);
                    self.text(t, BODY, Rect::new(right - w, r.y, w, h), Align::Left, MUTED);
                    right -= w + 6.0;
                }
            }
            let w = self.g.width(&main.out, STRONG).min(r.w * 0.36);
            self.text(main.out.as_str(), STRONG, Rect::new(right - w, r.y, w, h), Align::Left, TEXT);
            right -= w + 6.0;
            let w = self.g.width("\u{2192}", BODY);
            self.text("\u{2192}", BODY, Rect::new(right - w, r.y, w, h), Align::Left, FAINT);
            right -= w + 8.0;
        }

        if chips.is_empty() {
            let t = match () {
                _ if a.paused => "Paused",
                _ if a.keyboard_state() == "off" => "Press an on-screen key",
                _ => "Press a key or hold a combination",
            };
            self.text(t, BODY, Rect::new(x, r.y, right - x, h), Align::Left, FAINT);
            return;
        }
        self.clip = Rect::new(x, r.y, (right - x).max(0.0), h);
        let mut x = x;
        for c in chips {
            let note = match c.key {
                Some(k) if c.via.is_some() => format!("on {}", keys::get(k).name),
                _ => String::new(),
            };
            let icons = [
                c.keyboard.then_some(Icon::Keyboard),
                if c.latch {
                    Some(Icon::Pin)
                } else if c.pointer {
                    Some(Icon::Pointer)
                } else {
                    None
                },
            ];
            let mut w = 16.0 + 16.0 * icons.iter().flatten().count() as f32 + self.g.width(c.label, BODY);
            if !note.is_empty() {
                w += self.g.width(&note, BODY) + 4.0;
            }
            if c.count > 1 {
                w += self.g.width(&format!("\u{D7}{}", c.count), BODY) + 4.0;
            }
            let selected = c.key.is_some() && c.key == a.selected;
            let draw = Draw::Chip { text: c.label.into(), note, count: c.count, icons, selected };
            self.add(c.key.map(Id::Chip), Rect::new(x, r.y + 5.5, w.round(), 22.0), draw).label = c.label.into();
            x += w.round() + 4.0;
        }
        self.clip = Rect::new(0.0, 0.0, a.size.0, a.size.1);
    }

    // ---- Tabs ----

    fn tab_bar(&mut self, r: Rect) {
        let a = self.a;
        self.hline(0.0, r.bottom() - 1.0, r.w, LINE);
        let mut x = 8.0;
        for (i, t) in TABS.into_iter().enumerate() {
            let w = (self.g.width(t, BODY) + 21.5).round();
            self.add(Some(Id::Tab(i as u8)), Rect::new(x, r.y, w, r.h), Draw::Tab { text: t, on: a.tab as usize == i });
            x += w;
        }
        let (h, middle) = (r.h - 1.0, r.y + (r.h - 1.0) / 2.0);
        let (icon, text) = if a.paused { (Icon::Play, "Resume") } else { (Icon::Pause, "Pause") };
        let w = (self.g.width(text, BODY) + 41.0).round();
        let mut right = r.w - PAD - w;
        self.add(Some(Id::Pause), Rect::new(right, r.y + 4.5, w, 24.0), Draw::Button { text: text.into(), icon: Some(icon) });
        right -= PAD;
        self.switch(Id::FnLock, right, middle, a.status.fn_lock, "Function Lock").enabled = a.fn_lock_available();
        right -= 38.0;
        let w = self.g.width("Function Lock", BODY);
        self.text("Function Lock", BODY, Rect::new(right - w, r.y, w, h), Align::Left, TEXT_2);
        right -= w + PAD;

        let (text, c) = match () {
            _ if a.paused => ("Paused", WARN),
            _ if a.status.paused => ("Helper paused", WARN),
            _ if a.keyboard_state() == "off" => ("On-screen only", OK),
            _ if !a.active => ("Not focused", OFF_DOT),
            _ if a.searching => ("Typing in search", OFF_DOT),
            _ => ("Listening", OK),
        };
        let w = self.g.width(text, BODY);
        self.text(text, BODY, Rect::new(right - w, r.y, w, h), Align::Left, MUTED);
        self.add(None, Rect::new(right - w - 12.0, middle - 3.0, 6.0, 6.0), Draw::Dot(c));
    }

    // ---- Live ----

    fn live(&mut self, r: Rect) {
        let a = self.a;
        self.text("Predicted output", STRONG, Rect { h: LINE_H, ..r }, Align::Left, TEXT);
        let inputs = format!("Keyboard {} \u{B7} On-screen {}", a.keyboard_state(), a.screen_state());
        self.text(inputs, BODY, Rect { h: LINE_H, ..r }, Align::Right, MUTED);
        let top = r.y + 22.8;
        self.hline(r.x, top, r.w, LINE);

        let foot = r.bottom() - 24.0;
        let list = Rect::new(r.x, top + 1.0, r.w, foot - 8.0 - top - 1.0);
        let offset = self.begin_scroll(AREA_TAB, list);
        let mut y = list.y - offset;
        let lines = describe::predict(a.holds.iter(), &a.settings.config, a.status.fn_lock, a.helper_on());
        if lines.is_empty() {
            self.text("No keys held", BODY, Rect::new(r.x + 2.0, y, r.w, 27.0), Align::Left, MUTED);
            self.hline(r.x, y + 27.0, r.w, ROW_LINE);
        }
        for l in &lines {
            let row = Rect::new(r.x + 2.0, y, r.w - 4.0, 26.8);
            let by = self.g.width(l.by.text(), BODY);
            self.text(l.key.as_str(), STRONG, Rect { w: 120.0, ..row }, Align::Left, TEXT);
            self.text("\u{2192}", BODY, Rect { x: row.x + 128.0, w: 14.0, ..row }, Align::Left, FAINT);
            let out = Rect { x: row.x + 150.0, w: row.w - 158.0 - by, ..row };
            self.text(l.out.as_str(), BODY, out, Align::Left, TEXT);
            self.text(l.by.text(), BODY, row, Align::Right, MUTED);
            y += 26.8;
            if !l.note.is_empty() {
                self.text(l.note, BODY, Rect::new(out.x, y - 5.0, row.right() - out.x, LINE_H), Align::Left, MUTED);
                y += LINE_H;
            }
            self.hline(r.x, y, r.w, ROW_LINE);
            y += 1.0;
        }
        self.end_scroll(AREA_TAB, list, y + offset - list.y);

        let x = self.run("Example", BODY, r.x, foot, 24.0, MUTED) + 7.5;
        let select = Rect::new(x, foot, 172.0, 24.0);
        self.add(Some(Id::Example), select, Draw::Select(EXAMPLES[a.example].0.into())).label =
            format!("Example, {}", EXAMPLES[a.example].0);
        let load = self.button(Id::Load, "Load", select.right() + 8.0, foot).rect;
        let x = load.right() + 8.0;
        self.text(a.flash, BODY, Rect::new(x, foot, r.right() - x, 24.0), Align::Left, WARN);
    }

    // ---- Mappings ----

    fn mappings(&mut self, r: Rect) {
        let a = self.a;
        // On a narrow window the search box shrinks and the count goes.
        let tight = r.w < 640.0;
        let search = Rect::new(r.x, r.y, if tight { 120.0 } else { 160.0 }, TOOLS_H);
        let i = self.add(Some(Id::Search), search, Draw::SearchBox);
        i.label = "Search keys or actions".into();
        i.focus = a.searching;
        self.s.search = Some(Rect::new(search.x + 25.0, search.y + 4.0, search.w - 31.0, 16.0));
        let names = FILTERS.map(|f| f.0);
        let x = self.segments(search.right() + 10.0, r.y, if tight { 11.0 } else { 21.0 }, &names, a.filter, Id::Filter);
        let mut right = r.right();
        for (id, t) in [(Id::CollapseAll, "Collapse all"), (Id::ExpandAll, "Expand all")] {
            let w = self.g.width(t, BODY) + 5.0;
            self.add(Some(id), Rect::new(right - w, r.y + 3.0, w, 18.0), Draw::Link(t));
            right -= w + 6.0;
        }
        let rows = mapping_rows(a);
        if !tight {
            let all = keys::all().len();
            let shown = (0..all).filter(|k| a.matches(*k as K)).count();
            let t = if a.filtering() { format!("{shown} of {all} keys") } else { format!("{all} keys") };
            self.text(t, BODY, Rect::new(x + 6.0, r.y, right - 4.0 - x - 6.0, TOOLS_H), Align::Right, MUTED);
        }

        let head = Rect::new(r.x, r.y + TOOLS_H + 8.0, r.w, COLS_H);
        for ((x, w), t) in row_columns(head).into_iter().zip(["Key", "Windows gets", "Result", "By"]) {
            self.text(t, BODY, Rect::new(x, head.y, w, LINE_H), Align::Left, MUTED);
        }
        self.hline(r.x, head.bottom() - 1.0, r.w, LINE);

        let list = Rect::new(r.x, head.bottom(), r.w, r.bottom() - head.bottom());
        let offset = self.begin_scroll(AREA_TAB, list);
        if rows.is_empty() {
            let q = a.query.trim();
            let t = if q.is_empty() { "No keys here.".into() } else { format!("No keys match \u{201C}{q}\u{201D}.") };
            self.text(t, BODY, Rect::new(r.x + 4.0, list.y + 10.0, r.w, LINE_H), Align::Left, MUTED);
        }
        let content = rows.last().map_or(0.0, |r| r.1 + r.2);
        for (id, y, h) in rows {
            let at = Rect::new(r.x, list.y + y - offset, r.w, h);
            match id {
                Id::Group(n) => {
                    let g = Group::ALL[n as usize];
                    let keys: Vec<K> = describe::in_group(g).filter(|k| a.matches(*k)).collect();
                    let info = |k: &K| describe::info(*k, &a.settings.config, a.status.fn_lock);
                    let helper = keys.iter().filter(|k| info(k).by == By::Helper).count();
                    let count =
                        if helper > 0 { format!("{} \u{B7} {helper} changed", keys.len()) } else { keys.len().to_string() };
                    let open = a.is_open(n as usize);
                    self.add(Some(id), at, Draw::Group { title: g.title(), range: g.range(), count, open }).label =
                        g.title().into();
                }
                Id::Row(k) => {
                    let i = describe::info(k, &a.settings.config, a.status.fn_lock);
                    let by = match () {
                        _ if i.turned_off => "Turned off",
                        _ if i.customised => "Custom",
                        _ => i.by.text(),
                    };
                    let strong = i.by == By::Helper;
                    let name = keys::get(k).name;
                    let label = format!("{name}: {}, {by}", i.result);
                    let draw = Draw::Row {
                        cap: describe::short_cap(k),
                        cells: [name.into(), i.windows_gets, i.result, by.into()],
                        strong,
                        selected: a.selected == Some(k),
                        held: a.holds.is_held(k),
                    };
                    self.add(Some(id), at, draw).label = label;
                }
                _ => {}
            }
        }
        self.end_scroll(AREA_TAB, list, content);
    }

    // ---- Source ----

    fn source(&mut self, r: Rect) {
        let a = self.a;
        let offset = self.begin_scroll(AREA_TAB, r);
        let (w, y) = ((r.w - 20.0) / 2.0, r.y - offset);
        let left = Rect::new(r.x, y, w, r.h);
        self.text("Input source", STRONG, Rect { h: LINE_H, ..left }, Align::Left, TEXT);
        self.switch(Id::MagicOnly, left.right(), y + LINE_H / 2.0, a.settings.magic_only, "Only show keys from this A1843")
            .enabled = a.settings.source != numpad_core::settings::InputSource::Screen;
        let lw = self.g.width("A1843 only", BODY);
        self.text("A1843 only", BODY, Rect::new(left.right() - 38.0 - lw, y, lw, LINE_H), Align::Left, TEXT_2);

        let row_h = 45.6;
        let frame = Rect::new(left.x, y + 22.8, w, 3.0 * row_h + 2.0);
        self.add(None, frame, Draw::Frame);
        for (i, (s, title, note)) in SOURCES.into_iter().enumerate() {
            let at = Rect::new(frame.x + 1.0, frame.y + 1.0 + i as f32 * row_h, w - 2.0, row_h);
            let draw = Draw::Radio { title, note, on: a.settings.source == s, last: i == 2 };
            self.add(Some(Id::Source(i as u8)), at, draw).label = format!("{title}. {note}");
        }
        let y2 = frame.bottom() + 8.0;
        self.text("Latch on-screen keys", STRONG, Rect::new(left.x + 1.0, y2, w - 40.0, LINE_H), Align::Left, TEXT);
        let note = "Click once to hold, again to let go";
        self.text(note, BODY, Rect::new(left.x + 1.0, y2 + LINE_H, w - 40.0, LINE_H), Align::Left, MUTED);
        self.switch(Id::Latch, left.right() - 1.0, y2 + LINE_H, a.settings.latch, "Latch on-screen keys");
        let content = y2 + 2.0 * LINE_H - y;

        let right = Rect::new(r.x + w + 20.0, y, w, r.h);
        self.text("Status", STRONG, Rect { h: LINE_H, ..right }, Align::Left, TEXT);
        self.hline(right.x, y + 22.8, w, LINE);
        let mark = |state: &str| match state {
            "listening" | "on" | "latching" => OK,
            "paused" => WARN,
            _ => OFF_DOT,
        };
        let held = a.holds.chips().len();
        let held_text = match held {
            0 => "None".into(),
            1 => "1 key".into(),
            n => format!("{n} keys"),
        };
        let (k, s) = (a.keyboard_state(), a.screen_state());
        let mut at = y + 23.8;
        at = self.fact(
            right,
            at,
            "Window",
            Some(if a.active { OK } else { OFF_DOT }),
            if a.active { "Focused" } else { "Not focused" },
        );
        at = self.fact(right, at, "Keyboard", Some(mark(k)), capital(k));
        at = self.fact(right, at, "On-screen", Some(mark(s)), capital(s));
        at = self.fact(right, at, "Held", Some(if held > 0 { OK } else { OFF_DOT }), held_text);
        at = self.fact(right, at, "Saved or sent", Some(OK), "Nothing");
        let empty = a.holds.is_empty();
        let b = self.button(Id::ClearHeld, "Clear held keys", right.x, at + 10.0);
        b.enabled = !empty;
        let x = b.rect.right() + 6.0;
        self.button(Id::ResetView, "Reset view", x, at + 10.0);
        self.end_scroll(AREA_TAB, r, content);
    }

    // ---- Device ----

    fn device(&mut self, r: Rect) {
        let a = self.a;
        let s = &a.status;
        let offset = self.begin_scroll(AREA_TAB, r);
        let (w, y) = ((r.w - 20.0) / 2.0, r.y - offset);
        let columns = [Rect::new(r.x, y, w, r.h), Rect::new(r.x + w + 20.0, y, w, r.h)];
        for (c, t) in columns.iter().zip(["Keyboard", "Driver and helper"]) {
            self.text(t, STRONG, Rect { h: LINE_H, ..*c }, Align::Left, TEXT);
            self.hline(c.x, y + 22.8, w, LINE);
        }
        let known = |t: Option<&str>| t.unwrap_or(if s.link.is_some() { "Unknown" } else { "Not connected" }).to_owned();
        let on = |ok: bool| Some(if ok { OK } else { OFF_DOT });

        let c = columns[0];
        let mut at = y + 23.8;
        at = self.fact(c, at, "Model", None, "Magic Keyboard with keypad, A1843");
        at = self.fact(c, at, "Connection", on(s.link.is_some()), known(s.link.map(|l| l.text())));
        let battery = s.battery.map(|b| match (b.charging, b.plugged) {
            (true, _) => format!("{}%, charging", b.percent),
            (_, true) => format!("{}%, on the cable", b.percent),
            _ => format!("{}%", b.percent),
        });
        let low = s.battery.is_some_and(|b| !b.plugged && b.percent <= a.settings.battery_threshold);
        at = self.fact(
            c,
            at,
            "Battery",
            Some(if low {
                WARN
            } else if s.battery.is_some() {
                OK
            } else {
                OFF_DOT
            }),
            known(battery.as_deref()),
        );
        at = self.fact(c, at, "Device ID", None, known(s.link.map(|l| l.ids())));
        let last = match () {
            _ if !engine::HEARD_A_KEY.load(Relaxed) => "No key yet",
            _ if engine::LAST_WAS_A1843.load(Relaxed) => "Probably this keyboard",
            _ => "Probably another keyboard",
        };
        at = self.fact(c, at, "Last key from", None, known(s.link.map(|_| last)));
        self.button(Id::Refresh, "Refresh", c.x, at + 10.0);

        let c = columns[1];
        let mut at = y + 23.8;
        let driver = s.driver.name.as_ref().map(|n| match &s.driver.version {
            Some(v) => format!("{n} {v}"),
            None => n.clone(),
        });
        at = self.fact(c, at, "Driver", None, known(driver.as_deref()));
        at = self.fact(c, at, "Made by", None, known(s.driver.provider.as_deref()));
        let fn_key =
            s.driver.fn_behavior.map(|b| if b == 0 { "F keys first, fn for media" } else { "Media first, fn for F keys" });
        at = self.fact(c, at, "Fn key", None, known(fn_key));
        let (mark, helper) = match s.hook {
            _ if s.paused => (WARN, "Paused"),
            Hook::On => (OK, "Running"),
            Hook::Failed => (WARN, "Windows refused the key hook"),
            Hook::Disabled => (OFF_DOT, "Off in this development build"),
            Hook::Off => (OFF_DOT, "Waiting for the keyboard"),
        };
        at = self.fact(c, at, "Helper", Some(mark), helper);
        at = self.fact(c, at, "Function Lock", on(s.fn_lock), if s.fn_lock { "On" } else { "Off" });
        self.button(Id::PauseHelper, if s.paused { "Resume helper" } else { "Pause helper" }, c.x, at + 10.0);
        self.end_scroll(AREA_TAB, r, at + 34.0 - y);
    }

    // ---- Settings ----

    fn settings(&mut self, r: Rect) {
        let a = self.a;
        let s = &a.settings;
        let offset = self.begin_scroll(AREA_TAB, r);
        let (w, y) = ((r.w - 24.0) / 2.0, r.y - offset);
        let columns = [Rect::new(r.x, y, w, r.h), Rect::new(r.x + w + 24.0, y, w, r.h)];
        for (c, t) in columns.iter().zip(["App", "Keyboard"]) {
            self.text(t, STRONG, Rect { h: LINE_H, ..*c }, Align::Left, TEXT);
            self.hline(c.x, y + 22.8, w, LINE);
        }
        enum Control {
            Switch(bool),
            Select(String),
        }
        use Control::*;
        let fn_start = FN_LOCK_CHOICES.iter().find(|c| c.0 == s.fn_lock_start).map_or("", |c| c.1);
        let caps = slot_of("caps").map_or("", |c| s.config.get(c).action.name());
        let rows: [(&str, Control, bool); 10] = [
            ("Start with Windows", Switch(a.with_windows), !a.dev),
            ("Start minimized to the tray", Switch(s.start_minimized), true),
            ("Close to the tray", Switch(s.close_to_tray), true),
            ("Warn when the battery is low", Switch(s.battery_alert), true),
            ("Warn at", Select(format!("{}%", s.battery_threshold)), s.battery_alert),
            ("Function Lock at start", Select(fn_start.into()), true),
            ("Swap command and option", Switch(s.config.command_option_swapped()), true),
            ("Caps lock works as", Select(caps.into()), true),
            ("Dim keys that don't match", Switch(s.dim_others), true),
            ("Remember the zoom", Switch(s.keep_zoom), true),
        ];
        let row_h = 27.0;
        for (i, (label, control, enabled)) in rows.into_iter().enumerate() {
            let (c, at) = (columns[i / 5], y + 23.8 + (i % 5) as f32 * row_h);
            let color = if enabled { TEXT } else { DISABLED };
            self.text(label, BODY, Rect::new(c.x + 1.0, at, w - 110.0, row_h - 1.0), Align::Left, color);
            let id = Id::Setting(i as u8);
            let item = match control {
                Switch(on) => self.switch(id, c.right() - 1.0, at + (row_h - 1.0) / 2.0, on, label),
                Select(text) => {
                    let full = format!("{label}, {text}");
                    let i = self.add(Some(id), Rect::new(c.right() - 110.0, at + 2.0, 110.0, 22.0), Draw::Select(text));
                    i.label = full;
                    i
                }
            };
            item.enabled = enabled;
            self.hline(c.x, at + row_h - 1.0, w, ROW_LINE);
        }
        let at = y + 23.8 + 5.0 * row_h + 10.0;
        self.button(Id::RestoreSettings, "Restore default settings", columns[0].x, at);
        let changed = s.config != Default::default();
        self.button(Id::RestoreMappings, "Restore default mappings", columns[1].x, at).enabled = changed;
        self.end_scroll(AREA_TAB, r, at + 24.0 - y);
    }

    // ---- Inspector ----

    fn inspector(&mut self, r: Rect) {
        let a = self.a;
        self.fill(r, PANE);
        let line = self.g.hairline();
        self.fill(Rect::new(r.x, r.y, line, r.h), LINE);
        let Some(k) = a.selected else {
            let t = "Select a key to inspect its mapping.";
            self.text(t, BODY, Rect::new(r.x + PAD, r.y + 16.0, r.w - 2.0 * PAD, LINE_H), Align::Left, MUTED);
            return;
        };
        let key = keys::get(k);
        let info = describe::info(k, &a.settings.config, a.status.fn_lock);
        let inner = Rect::new(r.x + PAD, r.y, r.w - 2.0 * PAD, r.h);

        // Head: the cap itself, its name, and a switch when the mapping can be turned off.
        let scale = 0.62f32.min(96.0 / key.w).min(50.0 / key.h);
        let (cw, ch) = (key.w * scale, key.h * scale);
        let slot_w = cw.max(50.0);
        let cap = Rect::new(inner.x + (slot_w - cw) / 2.0, r.y + 6.0 + (50.0 - ch) / 2.0, cw, ch);
        let look = KeyLook { held: a.holds.is_held(k), alone: true, ..Default::default() };
        self.add(None, cap, Draw::Key { key: k, scale, look });
        let slot = info.slot.map(|s| (s, SLOTS[s].kind));
        let can_disable = slot.filter(|s| s.1 != SlotKind::Modifier);
        let tx = inner.x + slot_w + 12.0;
        let title_w = inner.right() - tx - if can_disable.is_some() { 90.0 } else { 0.0 };
        self.text(key.name, HEADING, Rect::new(tx, r.y + 12.8, title_w, 19.6), Align::Left, TEXT);
        self.text(key.group.title(), BODY, Rect::new(tx, r.y + 32.4, title_w, LINE_H), Align::Left, MUTED);
        if let Some((s, _)) = can_disable {
            let on = a.settings.config.get(s).enabled;
            self.switch(Id::Enabled, inner.right(), r.y + 22.6, on, &format!("Map {}", key.name));
            let t = if on { "On" } else { "Off" };
            self.text(t, BODY, Rect::new(inner.right() - 70.0, r.y + 14.2, 32.0, LINE_H), Align::Right, MUTED);
        }

        // Body.
        let foot = r.bottom() - 41.0;
        let body = Rect::new(inner.x, r.y + 62.0, inner.w, foot - r.y - 62.0);
        let offset = self.begin_scroll(AREA_INSPECTOR, body);
        let mut y = body.y - offset;
        let select = |b: &mut Self, y: f32, slot: usize| {
            let c = a.settings.config.get(slot);
            let at = Rect::new(inner.x + 94.0, y, inner.w - 94.0, 22.0);
            let i = b.add(Some(Id::Action), at, Draw::Select(c.action.name().into()));
            i.enabled = c.enabled;
            i.label = format!("{} does, {}", key.name, c.action.name());
        };
        if let Some(table) = info.table {
            self.text("A1843 \u{B7} No modifiers held", BODY, Rect::new(inner.x, y + 2.0, inner.w, LINE_H), Align::Left, TEXT_2);
            y += 22.0;
            let head = ["Fn Lock".into(), key.name.into(), format!("fn + {}", key.name)];
            self.add(None, Rect::new(inner.x, y, inner.w, 20.4), Draw::TableRow { cells: head, head: true, now: false });
            for (i, row) in table.into_iter().enumerate() {
                y += 20.4;
                let now = (i == 1) == a.status.fn_lock;
                let cells = row.map(String::from);
                self.add(None, Rect::new(inner.x, y, inner.w, 20.4), Draw::TableRow { cells, head: false, now });
            }
            y += 26.4;
            self.text("With Fn Lock", BODY, Rect::new(inner.x, y, 90.0, 22.0), Align::Left, MUTED);
            if let Some((s, _)) = slot {
                select(self, y, s);
            }
            y += 26.0;
        } else {
            self.hline(inner.x, y, inner.w, LINE);
            y += 6.0;
            let mut fact = |b: &mut Self, name: &str, value: &str, style| {
                b.text(name, BODY, Rect::new(inner.x, y, 90.0, LINE_H), Align::Left, MUTED);
                b.text(value, style, Rect::new(inner.x + 94.0, y, inner.w - 94.0, LINE_H), Align::Left, TEXT);
                y += 18.8;
            };
            fact(self, "Windows gets", &info.windows_gets, BODY);
            if slot.is_none() {
                fact(self, "Result", &info.result, STRONG);
            }
            if let Some((s, _)) = slot {
                y += 1.0;
                self.text("Result", BODY, Rect::new(inner.x, y, 90.0, 22.0), Align::Left, MUTED);
                select(self, y, s);
                y += 25.0;
            }
            let mut fact = |b: &mut Self, name: &str, value: &str| {
                b.text(name, BODY, Rect::new(inner.x, y, 90.0, LINE_H), Align::Left, MUTED);
                b.text(value, BODY, Rect::new(inner.x + 94.0, y, inner.w - 94.0, LINE_H), Align::Left, TEXT);
                y += 18.8;
            };
            let by = if info.customised && !info.turned_off { "Helper, your choice" } else { info.by.text() };
            fact(self, "Changed by", by);
            if !info.when.is_empty() {
                fact(self, "When", info.when);
            }
            if !info.detail.is_empty() {
                y += 2.0;
                let h = self.g.wrapped_height(&info.detail, BODY, inner.w);
                self.add(None, Rect::new(inner.x, y, inner.w, h), Draw::Paragraph { text: info.detail, color: TEXT_2 });
                y += h + 4.0;
            }
        }
        self.end_scroll(AREA_INSPECTOR, body, y + offset - body.y);

        // Foot.
        self.hline(r.x, foot, r.w, LINE);
        let text = if a.holds.is_latched(k) { "Let go" } else { "Hold on board" };
        let can = a.screen_on();
        let b = self.button(Id::Hold, text, inner.x, foot + 9.0);
        b.enabled = can;
        let x = b.rect.right() + 6.0;
        self.button(Id::ShowMapping, "Show in mappings", x, foot + 9.0);
    }
}

fn capital(s: &str) -> String {
    s[..1].to_uppercase() + &s[1..]
}
