//! Direct2D and DirectWrite, drawing into a bitmap in memory that is then copied to the window.
//! All coordinates are logical pixels. The bitmap only exists while the window is visible.

use numpad_core::icons::{Icon, Step, parse};
use std::collections::HashMap;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::*;
use windows::core::{HSTRING, Result, w};
use windows_numerics::{Matrix3x2, Vector2};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }
    pub fn inset(&self, dx: f32, dy: f32) -> Rect {
        Rect::new(self.x + dx, self.y + dy, self.w - 2.0 * dx, self.h - 2.0 * dy)
    }
    pub fn intersect(&self, o: &Rect) -> Rect {
        let (x, y) = (self.x.max(o.x), self.y.max(o.y));
        Rect::new(x, y, (self.right().min(o.right()) - x).max(0.0), (self.bottom().min(o.bottom()) - y).max(0.0))
    }
    pub fn is_empty(&self) -> bool {
        self.w <= 0.0 || self.h <= 0.0
    }
    fn d2d(&self) -> D2D_RECT_F {
        D2D_RECT_F { left: self.x, top: self.y, right: self.right(), bottom: self.bottom() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const fn hex(v: u32) -> Color {
        Color::rgba((v >> 16) & 255, (v >> 8) & 255, v & 255, 1.0)
    }
    pub const fn rgba(r: u32, g: u32, b: u32, a: f32) -> Color {
        Color { r: r as f32 / 255.0, g: g as f32 / 255.0, b: b as f32 / 255.0, a }
    }
    /// `self` painted over an opaque colour.
    pub fn over(self, under: Color) -> Color {
        under.mix(Color { a: 1.0, ..self }, self.a)
    }
    /// Goes from `self` (0) to `to` (1).
    pub fn mix(self, to: Color, t: f32) -> Color {
        let m = |a: f32, b: f32| a + (b - a) * t;
        Color { r: m(self.r, to.r), g: m(self.g, to.g), b: m(self.b, to.b), a: m(self.a, to.a) }
    }
    fn d2d(self) -> D2D1_COLOR_F {
        D2D1_COLOR_F { r: self.r, g: self.g, b: self.b, a: self.a }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Font {
    Ui,
    Cap,
}

/// A text style. Sizes are kept in 1/64 px so styles can be compared and cached.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Style {
    pub font: Font,
    size64: u32,
    pub semibold: bool,
}

impl Style {
    pub const fn ui(size: u32, semibold: bool) -> Style {
        Style { font: Font::Ui, size64: size * 64, semibold }
    }
    pub fn cap(size: f32) -> Style {
        Style { font: Font::Cap, size64: (size * 64.0).round() as u32, semibold: false }
    }
    pub fn size(self) -> f32 {
        self.size64 as f32 / 64.0
    }
    /// Height of one line.
    pub fn line(self) -> f32 {
        if self.font == Font::Ui { self.size() * 1.4 } else { self.size() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

struct Format {
    format: IDWriteTextFormat,
    /// Distance from the middle of the line down to the baseline.
    baseline: f32,
}

struct Target {
    rt: ID2D1DCRenderTarget,
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    width: i32,
    height: i32,
    brush: ID2D1SolidColorBrush,
    gradients: HashMap<[u32; 5], ID2D1LinearGradientBrush>,
}

impl Drop for Target {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

type LayoutKey = (Style, u32, bool, String);

pub struct Gfx {
    factory: ID2D1Factory,
    dwrite: IDWriteFactory,
    collection: IDWriteFontCollection,
    ellipsis: HashMap<Style, IDWriteInlineObject>,
    formats: HashMap<Style, Format>,
    layouts: HashMap<LayoutKey, IDWriteTextLayout>,
    icons: HashMap<Icon, ID2D1PathGeometry>,
    round: ID2D1StrokeStyle,
    ui_family: HSTRING,
    cap_family: HSTRING,
    target: Option<Target>,
    scale: f32,
}

impl Gfx {
    pub fn new() -> Result<Gfx> {
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let mut collection = None;
            dwrite.GetSystemFontCollection(&mut collection, false)?;
            let collection = collection.expect("the system font collection");
            let caps = D2D1_CAP_STYLE_ROUND;
            let props = D2D1_STROKE_STYLE_PROPERTIES {
                startCap: caps,
                endCap: caps,
                dashCap: caps,
                lineJoin: D2D1_LINE_JOIN_ROUND,
                miterLimit: 10.0,
                ..Default::default()
            };
            let round = factory.CreateStrokeStyle(&props, None)?;
            let first = |names: &[&str]| {
                let has = |n: &&&str| {
                    let (mut i, mut found) = (0, false.into());
                    collection.FindFamilyName(&HSTRING::from(**n), &mut i, &mut found).is_ok() && found.as_bool()
                };
                HSTRING::from(*names.iter().find(has).unwrap_or(&"Segoe UI"))
            };
            let ui_family = first(&["Segoe UI Variable Text"]);
            let cap_family = first(&["SF Pro Text", "Helvetica Neue", "Inter", "Arial"]);
            Ok(Gfx {
                factory,
                dwrite,
                ellipsis: HashMap::new(),
                formats: HashMap::new(),
                layouts: HashMap::new(),
                icons: HashMap::new(),
                round,
                ui_family,
                cap_family,
                collection,
                target: None,
                scale: 1.0,
            })
        }
    }

    pub fn ui_family(&self) -> &HSTRING {
        &self.ui_family
    }

    /// For another scale: everything that was made for the old one goes.
    pub fn set_scale(&mut self, scale: f32) {
        self.target = None;
        self.scale = scale;
    }

    /// Device pixels per logical pixel.
    pub fn pixels(&self) -> f32 {
        self.scale
    }

    /// Rounds to a whole device pixel, so edges stay sharp at any scaling.
    pub fn snap(&self, v: f32) -> f32 {
        (v * self.scale).round() / self.scale
    }
    pub fn snap_rect(&self, r: Rect) -> Rect {
        let (x, y) = (self.snap(r.x), self.snap(r.y));
        Rect::new(x, y, self.snap(r.right()) - x, self.snap(r.bottom()) - y)
    }
    /// One logical pixel as a whole number of device pixels.
    pub fn hairline(&self) -> f32 {
        self.scale.floor().max(1.0) / self.scale
    }

    // ---- Frame ----

    /// Draws with `paint` inside each of `dirty` (device pixels) and copies the result to the window.
    pub fn frame(&mut self, window: HWND, to: HDC, dirty: &[RECT], paint: impl Fn(&mut Gfx, Rect)) -> Result<()> {
        unsafe {
            let mut client = RECT::default();
            windows::Win32::UI::WindowsAndMessaging::GetClientRect(window, &mut client)?;
            let (w, h) = (client.right.max(1), client.bottom.max(1));
            let mut dirty = dirty;
            if self.target.as_ref().is_none_or(|t| t.width != w || t.height != h) {
                self.target = None;
                self.target = Some(self.make_target(to, w, h)?);
                dirty = std::slice::from_ref(&client); // the new bitmap is blank
            }
            let (rt, dc) = self.target.as_ref().map(|t| (t.rt.clone(), t.dc)).expect("just made");
            rt.BindDC(dc, &client)?;
            rt.BeginDraw();
            rt.SetTransform(&Matrix3x2::scale(self.scale, self.scale));
            rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let s = self.scale;
            for d in dirty {
                let (x, y) = (d.left as f32 / s, d.top as f32 / s);
                let area = Rect::new(x, y, (d.right - d.left) as f32 / s, (d.bottom - d.top) as f32 / s);
                rt.PushAxisAlignedClip(&area.d2d(), D2D1_ANTIALIAS_MODE_ALIASED);
                paint(self, area);
                rt.PopAxisAlignedClip();
            }
            if let Err(e) = rt.EndDraw(None, None) {
                self.target = None;
                return Err(e);
            }
            for d in dirty {
                BitBlt(to, d.left, d.top, d.right - d.left, d.bottom - d.top, Some(dc), d.left, d.top, SRCCOPY)?;
            }
            if self.layouts.len() > 700 {
                self.layouts.clear();
            }
            Ok(())
        }
    }

    fn make_target(&self, like: HDC, width: i32, height: i32) -> Result<Target> {
        unsafe {
            // Drawn by the CPU. The window is small and repaints only what changed, so a graphics
            // device would cost far more memory than it saves time.
            let props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE },
                dpiX: 96.0,
                dpiY: 96.0,
                ..Default::default()
            };
            let rt = self.factory.CreateDCRenderTarget(&props)?;
            let brush = rt.CreateSolidColorBrush(&D2D1_COLOR_F::default(), None)?;
            let (dc, bitmap) = memory_bitmap(like, width, height)?;
            let old = SelectObject(dc, bitmap.into());
            Ok(Target { rt, dc, bitmap, old, width, height, brush, gradients: HashMap::new() })
        }
    }

    fn t(&self) -> &Target {
        self.target.as_ref().expect("only drawn inside a frame")
    }
    fn solid(&self, c: Color) -> &ID2D1SolidColorBrush {
        let b = &self.t().brush;
        unsafe { b.SetColor(&c.d2d()) };
        b
    }

    // ---- Shapes ----

    pub fn push_clip(&self, r: Rect) {
        unsafe { self.t().rt.PushAxisAlignedClip(&self.snap_rect(r).d2d(), D2D1_ANTIALIAS_MODE_ALIASED) }
    }
    pub fn pop_clip(&self) {
        unsafe { self.t().rt.PopAxisAlignedClip() }
    }

    pub fn fill(&self, r: Rect, c: Color) {
        unsafe { self.t().rt.FillRectangle(&self.snap_rect(r).d2d(), self.solid(c)) }
    }

    pub fn fill_round(&self, r: Rect, radius: f32, c: Color) {
        let rr = D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: radius, radiusY: radius };
        unsafe { self.t().rt.FillRoundedRectangle(&rr, self.solid(c)) }
    }

    /// A border just inside the edge of `r`.
    pub fn border(&self, r: Rect, radius: f32, width: f32, c: Color) {
        let radius = (radius - width / 2.0).max(0.0);
        let rr = D2D1_ROUNDED_RECT { rect: r.inset(width / 2.0, width / 2.0).d2d(), radiusX: radius, radiusY: radius };
        unsafe { self.t().rt.DrawRoundedRectangle(&rr, self.solid(c), width, None) }
    }

    pub fn circle(&self, x: f32, y: f32, r: f32, c: Color) {
        let e = D2D1_ELLIPSE { point: Vector2 { X: x, Y: y }, radiusX: r, radiusY: r };
        unsafe { self.t().rt.FillEllipse(&e, self.solid(c)) }
    }
    pub fn ring(&self, x: f32, y: f32, r: f32, width: f32, c: Color) {
        let e = D2D1_ELLIPSE { point: Vector2 { X: x, Y: y }, radiusX: r - width / 2.0, radiusY: r - width / 2.0 };
        unsafe { self.t().rt.DrawEllipse(&e, self.solid(c), width, None) }
    }

    /// Fills a rounded box from `top` to `bottom`. The fade ends at `until` (0-1) of the height.
    pub fn fill_round_fade(&mut self, r: Rect, radius: f32, top: Color, bottom: Color, until: f32) {
        let stops = [(0.0, top), (until, bottom)];
        if let Some(b) = self.gradient(&stops, (r.x, r.y), (r.x, r.bottom())) {
            let rr = D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: radius, radiusY: radius };
            unsafe { self.t().rt.FillRoundedRectangle(&rr, &b) }
        }
    }

    fn gradient(&mut self, stops: &[(f32, Color)], from: (f32, f32), to: (f32, f32)) -> Option<ID2D1LinearGradientBrush> {
        let pack = |c: Color| [c.r, c.g, c.b, c.a].iter().fold(0u32, |v, p| v << 8 | (p * 255.0).round() as u32);
        let mut key = [0u32; 5];
        key.iter_mut().zip(stops).for_each(|(k, s)| *k = pack(s.1));
        key[4] = (stops.last()?.0 * 1000.0) as u32;
        let (p0, p1) = (Vector2 { X: from.0, Y: from.1 }, Vector2 { X: to.0, Y: to.1 });
        let t = self.target.as_mut()?;
        if let Some(b) = t.gradients.get(&key) {
            unsafe {
                b.SetStartPoint(p0);
                b.SetEndPoint(p1);
            }
            return Some(b.clone());
        }
        let list: Vec<_> = stops.iter().map(|(p, c)| D2D1_GRADIENT_STOP { position: *p, color: c.d2d() }).collect();
        let brush = unsafe {
            let set = t.rt.CreateGradientStopCollection(&list, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP).ok()?;
            let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: p0, endPoint: p1 };
            t.rt.CreateLinearGradientBrush(&props, None, &set).ok()?
        };
        if t.gradients.len() > 200 {
            t.gradients.clear();
        }
        t.gradients.insert(key, brush.clone());
        Some(brush)
    }

    /// The soft shadow under a box, in rows one device pixel high. Only the part below `from_y` is
    /// drawn, because the box itself hides the rest.
    pub fn shadow(&mut self, r: Rect, sigma: f32, strength: f32, from_y: f32) {
        let cover = |v: f32| 0.5 * (1.0 + erf(v / (sigma * std::f32::consts::SQRT_2)));
        let reach = sigma * 2.6;
        let px = 1.0 / self.scale;
        let steps = 12;
        let clear = Color::rgba(0, 0, 0, 0.0);
        let mut y = self.snap(from_y);
        while y < r.bottom() + reach {
            let mid = y + px / 2.0;
            let a = strength * cover(mid - r.y) * cover(r.bottom() - mid);
            let c = |x: f32| Color { a: a * cover(x - r.x) * cover(r.right() - x), ..clear };
            let row = |x0: f32, x1: f32, col: Color| self.fill_raw(Rect::new(x0, y, x1 - x0, px), col);
            let (l, rgt) = (r.x + reach, r.right() - reach);
            row(l, rgt, c((l + rgt) / 2.0));
            for i in 0..steps * 2 {
                let w = reach / steps as f32;
                let (a, b) = (r.x - reach + i as f32 * w, r.right() + reach - (i + 1) as f32 * w);
                row(a, a + w, c(a + w / 2.0));
                row(b, b + w, c(b + w / 2.0));
            }
            y += px;
        }
    }
    fn fill_raw(&self, r: Rect, c: Color) {
        unsafe { self.t().rt.FillRectangle(&r.d2d(), self.solid(c)) }
    }

    pub fn icon(&mut self, icon: Icon, at: Rect, stroke: f32, c: Color) {
        let Some(shape) = self.icon_shape(icon) else { return };
        let d = icon.drawing();
        let k = at.w / d.size.0;
        let s = self.scale;
        let m = Matrix3x2 { M11: k * s, M12: 0.0, M21: 0.0, M22: k * s, M31: at.x * s, M32: at.y * s };
        unsafe {
            let rt = &self.t().rt;
            rt.SetTransform(&m);
            if d.filled {
                rt.FillGeometry(&shape, self.solid(c), None);
            } else {
                rt.DrawGeometry(&shape, self.solid(c), stroke, &self.round);
            }
            rt.SetTransform(&Matrix3x2::scale(s, s));
        }
    }

    fn icon_shape(&mut self, icon: Icon) -> Option<ID2D1PathGeometry> {
        if let Some(g) = self.icons.get(&icon) {
            return Some(g.clone());
        }
        let steps = parse(icon.drawing().path)?;
        let made = unsafe {
            let g = self.factory.CreatePathGeometry().ok()?;
            let sink = g.Open().ok()?;
            let mut open = false;
            let begin = if icon.drawing().filled { D2D1_FIGURE_BEGIN_FILLED } else { D2D1_FIGURE_BEGIN_HOLLOW };
            for s in steps {
                let p = |x, y| Vector2 { X: x, Y: y };
                match s {
                    Step::Move(x, y) => {
                        if open {
                            sink.EndFigure(D2D1_FIGURE_END_OPEN);
                        }
                        sink.BeginFigure(p(x, y), begin);
                        open = true;
                    }
                    Step::Line(x, y) => sink.AddLine(p(x, y)),
                    Step::Arc { r, large, sweep, x, y } => sink.AddArc(&D2D1_ARC_SEGMENT {
                        point: p(x, y),
                        size: D2D_SIZE_F { width: r, height: r },
                        rotationAngle: 0.0,
                        sweepDirection: if sweep {
                            D2D1_SWEEP_DIRECTION_CLOCKWISE
                        } else {
                            D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE
                        },
                        arcSize: if large { D2D1_ARC_SIZE_LARGE } else { D2D1_ARC_SIZE_SMALL },
                    }),
                    Step::Close => {
                        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                        open = false;
                    }
                }
            }
            if open {
                sink.EndFigure(D2D1_FIGURE_END_OPEN);
            }
            sink.Close().ok()?;
            g
        };
        self.icons.insert(icon, made.clone());
        Some(made)
    }

    // ---- Text ----

    fn format(&mut self, s: Style) -> Option<&Format> {
        if !self.formats.contains_key(&s) {
            let family = if s.font == Font::Ui { &self.ui_family } else { &self.cap_family };
            let weight = if s.semibold { DWRITE_FONT_WEIGHT_SEMI_BOLD } else { DWRITE_FONT_WEIGHT_NORMAL };
            let (style, stretch) = (DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL);
            let made = unsafe {
                let format = self.dwrite.CreateTextFormat(family, None, weight, style, stretch, s.size(), w!("en-us")).ok()?;
                let (mut i, mut found) = (0, false.into());
                self.collection.FindFamilyName(family, &mut i, &mut found).ok()?;
                let mut m = DWRITE_FONT_METRICS::default();
                self.collection.GetFontFamily(i).ok()?.GetFirstMatchingFont(weight, stretch, style).ok()?.GetMetrics(&mut m);
                let em = f32::from(m.designUnitsPerEm);
                let baseline = (f32::from(m.ascent) - f32::from(m.descent)) / em / 2.0 * s.size();
                let dots = self.dwrite.CreateEllipsisTrimmingSign(&format).ok()?;
                self.ellipsis.insert(s, dots);
                Format { format, baseline }
            };
            self.formats.insert(s, made);
        }
        self.formats.get(&s)
    }

    fn layout(&mut self, text: &str, s: Style, width: f32, wrap: bool) -> Option<IDWriteTextLayout> {
        let key = (s, (width * 16.0) as u32, wrap, text.to_owned());
        if let Some(l) = self.layouts.get(&key) {
            return Some(l.clone());
        }
        let f = self.format(s)?;
        let (format, baseline) = (f.format.clone(), s.line() / 2.0 + f.baseline);
        let chars: Vec<u16> = text.encode_utf16().collect();
        let made = unsafe {
            let l = self.dwrite.CreateTextLayout(&chars, &format, width, 10000.0).ok()?;
            l.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, s.line(), baseline).ok()?;
            if wrap {
                l.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP).ok()?;
            } else {
                l.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP).ok()?;
                let trim = DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() };
                l.SetTrimming(&trim, self.ellipsis.get(&s)?).ok()?;
            }
            l
        };
        self.layouts.insert(key, made.clone());
        Some(made)
    }

    fn metrics(&mut self, text: &str, s: Style, width: f32, wrap: bool) -> DWRITE_TEXT_METRICS {
        let mut m = DWRITE_TEXT_METRICS::default();
        if let Some(l) = self.layout(text, s, width, wrap) {
            let _ = unsafe { l.GetMetrics(&mut m) };
        }
        m
    }

    /// Width of one line, rounded up so it never gets cut off at its own size.
    pub fn width(&mut self, text: &str, s: Style) -> f32 {
        if text.is_empty() {
            return 0.0;
        }
        (self.metrics(text, s, 10000.0, false).widthIncludingTrailingWhitespace * 2.0).ceil() / 2.0 + 0.5
    }
    pub fn wrapped_height(&mut self, text: &str, s: Style, width: f32) -> f32 {
        self.metrics(text, s, width, true).lineCount as f32 * s.line()
    }

    /// One line of text in the middle of `r`, cut off with dots when it doesn't fit.
    pub fn text(&mut self, text: &str, s: Style, r: Rect, align: Align, c: Color) {
        if text.is_empty() {
            return;
        }
        let y = r.y + (r.h - s.line()) / 2.0;
        // Legends may be wider than the space between their insets, so only UI text gets cut.
        let room = if s.font == Font::Ui { r.w.max(1.0) } else { 10000.0 };
        let w = self.metrics(text, s, room, false).width;
        let x = match align {
            Align::Left => r.x,
            Align::Center => r.x + (r.w - w) / 2.0,
            Align::Right => r.right() - w,
        };
        self.draw_layout(text, s, room, false, x, y, c);
    }
    pub fn paragraph(&mut self, text: &str, s: Style, r: Rect, c: Color) {
        self.draw_layout(text, s, r.w, true, r.x, r.y, c);
    }
    fn draw_layout(&mut self, text: &str, s: Style, width: f32, wrap: bool, x: f32, y: f32, c: Color) {
        if let Some(l) = self.layout(text, s, width, wrap) {
            let at = Vector2 { X: x, Y: y };
            unsafe { self.t().rt.DrawTextLayout(at, &l, self.solid(c), D2D1_DRAW_TEXT_OPTIONS_NONE) }
        }
    }
}

unsafe fn memory_bitmap(like: HDC, width: i32, height: i32) -> Result<(HDC, HBITMAP)> {
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height, // top row first
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    unsafe {
        let dc = CreateCompatibleDC(Some(like));
        let mut bits = std::ptr::null_mut();
        match CreateDIBSection(Some(like), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
            Ok(b) => Ok((dc, b)),
            Err(e) => {
                let _ = DeleteDC(dc);
                Err(e)
            }
        }
    }
}

/// The error function, close enough for a shadow (Abramowitz and Stegun 7.1.26).
fn erf(x: f32) -> f32 {
    let t = 1.0 / (1.0 + 0.3275911 * x.abs());
    let p = t * (0.2548296 + t * (-0.28449674 + t * (1.4214137 + t * (-1.453152 + t * 1.0614054))));
    (1.0 - p * (-x * x).exp()).copysign(x)
}
