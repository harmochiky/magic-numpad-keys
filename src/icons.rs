//! Every icon, as small vector shapes. Drawn for this project: nothing here comes from a font.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    // Window
    Glyph,
    Bluetooth,
    Usb,
    Battery,
    Keyboard,
    Pointer,
    Pin,
    Pause,
    Play,
    Search,
    ChevronRight,
    ChevronDown,
    Plus,
    Minus,
    Close,
    // Key legends
    SunSmall,
    SunLarge,
    MissionControl,
    Launchpad,
    Rewind,
    Forward,
    PlayPause,
    MuteSpeaker,
    SpeakerLow,
    SpeakerHigh,
    Eject,
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    Control,
    OptionKey,
    Command,
    ForwardDelete,
}

pub struct Drawing {
    /// Width and height of the coordinate space.
    pub size: (f32, f32),
    pub path: &'static str,
    pub filled: bool,
}

impl Icon {
    pub fn drawing(self) -> Drawing {
        use Icon::*;
        let ui = |path| Drawing { size: (16.0, 16.0), path, filled: false };
        let key = |path| Drawing { size: (24.0, 24.0), path, filled: false };
        let solid = |path| Drawing { size: (24.0, 24.0), path, filled: true };
        match self {
            Glyph => ui(
                "M2.9 4.5h10.2a1.4 1.4 0 0 1 1.4 1.4v4.7a1.4 1.4 0 0 1-1.4 1.4H2.9a1.4 1.4 0 0 1-1.4-1.4V5.9a1.4 1.4 0 0 1 1.4-1.4z\
                 M4 7h.01M6 7h.01M8 7h.01M10 7h.01M12 7h.01M5.5 9.5h5",
            ),
            Bluetooth => ui("M4.6 5.2l6.6 5.8L8 13.8V2.2l3.2 2.8-6.6 5.8"),
            Usb => ui("M8 13.5V2.8M6.4 4.6L8 2.5l1.6 2.1M8 10.6L4.8 8.8V6.6M8 9L11.2 7.2V5.4"),
            Battery => Drawing {
                size: (20.0, 16.0),
                path: "M3.1 4.5h11.8a1.6 1.6 0 0 1 1.6 1.6v3.8a1.6 1.6 0 0 1-1.6 1.6H3.1a1.6 1.6 0 0 1-1.6-1.6V6.1a1.6 1.6 0 0 1 1.6-1.6z\
                       M18.4 6.8v2.4",
                filled: false,
            },
            Keyboard => ui(
                "M2.9 4.5h10.2a1.4 1.4 0 0 1 1.4 1.4v4.7a1.4 1.4 0 0 1-1.4 1.4H2.9a1.4 1.4 0 0 1-1.4-1.4V5.9a1.4 1.4 0 0 1 1.4-1.4z\
                 M5.5 9.5h5",
            ),
            Pointer => ui("M4 2.5l8.4 4.4-3.6 1.2-1.5 3.8z"),
            Pin => ui("M6 2.5h4l-.7 3.7 2 2H4.7l2-2zM8 8.2v5.3"),
            Pause => ui("M6 4v8M10 4v8"),
            Play => ui("M5.5 3.8v8.4L12 8z"),
            Search => ui("M2.8 7a4.2 4.2 0 0 1 8.4 0a4.2 4.2 0 0 1-8.4 0zM10.2 10.2l3.3 3.3"),
            ChevronRight => ui("M6 4l4 4-4 4"),
            ChevronDown => ui("M4 6l4 4 4-4"),
            Plus => ui("M8 4v8M4 8h8"),
            Minus => ui("M4 8h8"),
            Close => ui("M3.5 3.5l9 9M12.5 3.5l-9 9"),

            SunSmall => key("M9.4 12a2.6 2.6 0 0 1 5.2 0a2.6 2.6 0 0 1-5.2 0z\
                 M12 6.6v1M12 16.4v1M6.6 12h1M16.4 12h1M8.2 8.2l.7.7M15.1 15.1l.7.7M15.8 8.2l-.7.7M8.9 15.1l-.7.7"),
            SunLarge => key("M8.8 12a3.2 3.2 0 0 1 6.4 0a3.2 3.2 0 0 1-6.4 0z\
                 M12 4v2.2M12 17.8V20M4 12h2.2M17.8 12H20M6.3 6.3l1.6 1.6M16.1 16.1l1.6 1.6M17.7 6.3l-1.6 1.6M7.9 16.1l-1.6 1.6"),
            // One wide window, one low, one tall, as printed on the keyboard.
            MissionControl => key("M1.5 5.5h11.5v6.5H1.5zM5 14.5h8v4H5zM15.8 6.5h6.4v8.5h-6.4z"),
            Launchpad => key("M4 6.5h4v4H4zM10 6.5h4v4h-4zM16 6.5h4v4h-4zM4 13.5h4v4H4zM10 13.5h4v4h-4zM16 13.5h4v4h-4z"),
            Rewind => key("M11.2 7.5L5 12l6.2 4.5zM19.2 7.5L13 12l6.2 4.5z"),
            Forward => key("M4.8 7.5L11 12l-6.2 4.5zM12.8 7.5L19 12l-6.2 4.5z"),
            PlayPause => key("M4 7.5v9l6.2-4.5zM14.5 7.5v9M18.5 7.5v9"),
            MuteSpeaker => key("M8 10h2.8L15 6.6v10.8L10.8 14H8z"),
            SpeakerLow => key("M5 10h2.8L12 6.6v10.8L7.8 14H5zM15.2 9.6a3.4 3.4 0 0 1 0 4.8"),
            SpeakerHigh => key(
                "M2 10h2.8L9 6.6v10.8L4.8 14H2zM12.2 9.6a3.4 3.4 0 0 1 0 4.8M14.9 7.9a5.8 5.8 0 0 1 0 8.2M17.6 6.2a8.2 8.2 0 0 1 0 11.6",
            ),
            Eject => key("M12 5.5l6.5 7.5h-13zM5.5 15.8h13v2.6h-13z"),
            ArrowUp => solid("M12 7.5l5 8H7z"),
            ArrowDown => solid("M12 16.5l5-8H7z"),
            ArrowLeft => solid("M7.5 12l8-5v10z"),
            ArrowRight => solid("M16.5 12l-8-5v10z"),
            Control => key("M3.5 16L12 8l8.5 8"),
            OptionKey => key("M2 6.5h5.8l8.4 11H22M14.5 6.5H22"),
            Command => key("M8.5 8.5h7v7h-7z\
                 M8.5 8.5H5.7a2.8 2.8 0 1 1 2.8-2.8zM15.5 8.5V5.7a2.8 2.8 0 1 1 2.8 2.8z\
                 M15.5 15.5h2.8a2.8 2.8 0 1 1-2.8 2.8zM8.5 15.5v2.8a2.8 2.8 0 1 1-2.8-2.8z"),
            ForwardDelete => key("M2.5 6h12.3l6.7 6-6.7 6H2.5zM7 9.4l5.2 5.2M12.2 9.4L7 14.6"),
        }
    }

    #[cfg(test)]
    const ALL: [Icon; 34] = {
        use Icon::*;
        [
            Glyph,
            Bluetooth,
            Usb,
            Battery,
            Keyboard,
            Pointer,
            Pin,
            Pause,
            Play,
            Search,
            ChevronRight,
            ChevronDown,
            Plus,
            Minus,
            Close,
            SunSmall,
            SunLarge,
            MissionControl,
            Launchpad,
            Rewind,
            Forward,
            PlayPause,
            MuteSpeaker,
            SpeakerLow,
            SpeakerHigh,
            Eject,
            ArrowUp,
            ArrowDown,
            ArrowLeft,
            ArrowRight,
            Control,
            OptionKey,
            Command,
            ForwardDelete,
        ]
    };
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Move(f32, f32),
    Line(f32, f32),
    /// Circular arc to (x, y).
    Arc {
        r: f32,
        large: bool,
        sweep: bool,
        x: f32,
        y: f32,
    },
    Close,
}

/// Reads the part of SVG path syntax the icons use: M L H V A Z in both cases.
pub fn parse(path: &str) -> Option<Vec<Step>> {
    let mut p = Reader { s: path.as_bytes(), i: 0 };
    let mut out = Vec::new();
    let (mut x, mut y, mut start) = (0.0, 0.0, (0.0, 0.0));
    let mut cmd = 0u8;
    while p.skip_space() {
        if p.s[p.i].is_ascii_alphabetic() {
            cmd = p.s[p.i];
            p.i += 1;
        }
        let (dx, dy) = if cmd.is_ascii_lowercase() { (x, y) } else { (0.0, 0.0) };
        match cmd.to_ascii_lowercase() {
            b'm' => {
                (x, y) = (dx + p.number()?, dy + p.number()?);
                start = (x, y);
                out.push(Step::Move(x, y));
                cmd -= 1; // further pairs are lines: 'm' -> 'l', 'M' -> 'L'
            }
            b'l' => {
                (x, y) = (dx + p.number()?, dy + p.number()?);
                out.push(Step::Line(x, y));
            }
            b'h' => {
                x = dx + p.number()?;
                out.push(Step::Line(x, y));
            }
            b'v' => {
                y = dy + p.number()?;
                out.push(Step::Line(x, y));
            }
            b'a' => {
                let r = p.number()?;
                let (_ry, _turn) = (p.number()?, p.number()?);
                let (large, sweep) = (p.number()? != 0.0, p.number()? != 0.0);
                (x, y) = (dx + p.number()?, dy + p.number()?);
                out.push(Step::Arc { r, large, sweep, x, y });
            }
            b'z' => {
                (x, y) = start;
                out.push(Step::Close);
                cmd = 0;
            }
            _ => return None,
        }
    }
    Some(out)
}

struct Reader<'a> {
    s: &'a [u8],
    i: usize,
}

impl Reader<'_> {
    fn skip_space(&mut self) -> bool {
        while self.s.get(self.i).is_some_and(|c| c.is_ascii_whitespace() || *c == b',') {
            self.i += 1;
        }
        self.i < self.s.len()
    }
    fn number(&mut self) -> Option<f32> {
        self.skip_space();
        let from = self.i;
        let mut dot = false;
        while let Some(&c) = self.s.get(self.i) {
            let ok = c.is_ascii_digit() || (c == b'-' && self.i == from) || (c == b'.' && !dot);
            if !ok {
                break;
            }
            dot |= c == b'.';
            self.i += 1;
        }
        std::str::from_utf8(&self.s[from..self.i]).ok()?.parse().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_compact_paths() {
        assert_eq!(
            parse("M4 7h.25v-2l-.5.5 1 1z"),
            Some(vec![
                Step::Move(4.0, 7.0),
                Step::Line(4.25, 7.0),
                Step::Line(4.25, 5.0),
                Step::Line(3.75, 5.5),
                Step::Line(4.75, 6.5),
                Step::Close
            ])
        );
        assert_eq!(
            parse("M0 0a2 2 0 1 0 3-1"),
            Some(vec![Step::Move(0.0, 0.0), Step::Arc { r: 2.0, large: true, sweep: false, x: 3.0, y: -1.0 }])
        );
        assert_eq!(parse("M0 0C1 1 2 2 3 3"), None, "curves are not supported");
        assert_eq!(parse("M0"), None);
    }

    #[test]
    fn every_icon_parses_and_stays_in_its_box() {
        for icon in Icon::ALL {
            let d = icon.drawing();
            for s in parse(d.path).unwrap_or_else(|| panic!("{icon:?} has a bad path")) {
                if let Step::Move(x, y) | Step::Line(x, y) | Step::Arc { x, y, .. } = s {
                    assert!((0.0..=d.size.0).contains(&x) && (0.0..=d.size.1).contains(&y), "{icon:?} at {x} {y}");
                }
            }
        }
    }
}
