//! Colours and shapes the screens share.

use crate::glyphs::{BACK, BODY};
use crate::link::Status;
use crate::paint::Ink;
use crate::words;
use cmf_wp2_ui::{C, ONE, Rgb, SIZE, Surface, color, draw as shape};
use cmflab_protocol::Text;

pub const BACKGROUND: Rgb = color::BLACK;
pub const TEXT: Rgb = color::WHITE;
pub const MUTED: Rgb = Rgb(0x9C, 0x9C, 0x9C);
pub const BUTTON: Rgb = Rgb(0x29, 0x29, 0x29);
/// The part of a bar that is not filled.
pub const TRACK: Rgb = Rgb(0x3A, 0x3A, 0x3A);
pub const ACCENT: Rgb = Rgb(0xFF, 0x6B, 0x26);
pub const WARNING: Rgb = Rgb(0xFF, 0xC4, 0x5C);

/// A button, by its centre and size.
#[derive(Clone, Copy, Debug)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// How a button looks.
#[derive(Clone, Copy, Debug)]
pub enum Look {
    /// The one that the screen is about.
    Main,
    Plain,
    /// Ends something.
    Final,
    /// Cannot be used now.
    Off,
}

impl Area {
    pub fn contains(&self, x: i32, y: i32) -> bool {
        (x - self.x).abs() <= self.w / 2 && (y - self.y).abs() <= self.h / 2
    }

    /// The rounded shape without words. Returns the ink for what lies on it.
    pub fn fill(&self, s: &mut impl Surface, look: Look, radius: i32, pressed: bool) -> Ink {
        let (fill, text) = match look {
            Look::Main => (ACCENT, BACKGROUND),
            Look::Plain => (BUTTON, TEXT),
            Look::Final => (BUTTON, ACCENT),
            Look::Off => (BUTTON, MUTED.scale(ONE / 2)),
        };
        let fill = if pressed { fill.mix(TEXT, ONE / 4) } else { fill };
        shape::rrect(s, self.x - self.w / 2, self.y - self.h / 2, self.w, self.h, radius, fill, BACKGROUND);
        Ink(text, fill)
    }

    pub fn pill(&self, s: &mut impl Surface, label: &str, look: Look, pressed: bool) {
        let ink = self.fill(s, look, self.h / 2, pressed);
        let room = self.w - self.h / 2;
        BODY.fitted(s, self.x - BODY.width(label).min(room) / 2, self.y, label, room, ink);
    }
}

pub fn clear(s: &mut impl Surface) {
    s.rect(0, 0, SIZE, SIZE, BACKGROUND.rgb565());
}

/// One centred line at most `max` px wide; a text that does not fit ends in "…".
pub fn line(s: &mut impl Surface, y: i32, text: &str, max: i32, colour: Rgb) {
    BODY.line(s, y, text, max, Ink(colour, BACKGROUND));
}

const HEADER_Y: i32 = 40;

/// The way back and the title, or what is wrong with the connection.
pub fn header(s: &mut impl Surface, status: Status, title: &str) {
    match trouble(status) {
        None => heading(s, title, TEXT),
        Some((text, colour)) => heading(s, text, colour),
    }
}

pub fn heading(s: &mut impl Surface, title: &str, colour: Rgb) {
    const ROOM: i32 = 172;
    const SIGN: i32 = 24;
    let x = C - (BODY.width(title).min(ROOM) + SIGN) / 2;
    BACK.centred(s, x + 6, HEADER_Y, Ink(TEXT, BACKGROUND));
    BODY.fitted(s, x + SIGN, HEADER_Y, title, ROOM, Ink(colour, BACKGROUND));
}

/// Whether a finger is on the header, which leads back.
pub fn is_header(y: i32) -> bool {
    y < 60
}

/// The connection in words, unless all is well.
pub fn trouble(status: Status) -> Option<(&'static str, Rgb)> {
    match status {
        Status::Off => Some((words::NO_PAIRING, MUTED)),
        Status::NoPhone => Some((words::NO_PHONE, WARNING)),
        Status::Searching => Some((words::SEARCHING, MUTED)),
        Status::Ready => None,
    }
}

pub const BAR_HALF: i32 = 166;

/// How far the wave of [`bar`] swings to each side, and its room.
const SWING: i32 = 5;
pub const WAVE_HALF: i32 = SWING + 4;
/// A quarter of the wave, in 16ths of its swing: one pixel each. The rest of it is the same, the other way round.
const QUARTER: [i32; 10] = [0, 3, 5, 8, 10, 12, 14, 15, 16, 16];

/// A bar that is filled up to `part` of `whole`. The filled part is a wave if it is something that moves. Every pixel is
/// drawn once: on the one buffer of the screen, clearing first would flicker.
pub fn bar(s: &mut impl Surface, y: i32, part: i32, whole: i32, moves: bool) {
    const THICK: i32 = 40; // 16ths of a pixel
    let filled = 2 * BAR_HALF * part.clamp(0, whole) / whole.max(1);
    // in 16ths of a pixel, downwards
    let height = |x: i32| {
        let (step, half) = (x % 18, x / 18 % 2);
        let up = QUARTER[step.min(18 - step) as usize];
        // it calms down where it meets the rest
        let swing = if moves { SWING * (filled - x).clamp(0, 16) } else { 0 };
        up * swing / 16 * (1 - 2 * half)
    };
    let top = y - WAVE_HALF;
    for x in 0..2 * BAR_HALF {
        let left = C - BAR_HALF + x;
        let played = x < filled;
        let (middle, colour) = if played { (height(x), ACCENT) } else { (0, TRACK) };
        let slope = if played { height(x + 1) - middle } else { 0 };
        // a stroke is cut longer where it is steep, and shorter at its round ends
        let end = 3 - x.min(2 * BAR_HALF - 1 - x).min(3);
        let half = if played { THICK } else { THICK * 2 / 3 } + slope * slope / 12 - 6 * end;
        let (from, to) = (WAVE_HALF * 16 + middle - half, WAVE_HALF * 16 + middle + half);
        let (first, last) = (from / 16, to / 16);
        let edge = |covered: i32| BACKGROUND.mix(colour, ONE * covered / 16).rgb565();
        s.rect(left, top, 1, first, BACKGROUND.rgb565());
        s.rect(left, top + first, 1, 1, edge(16 - from % 16));
        s.rect(left, top + first + 1, 1, last - first - 1, colour.rgb565());
        s.rect(left, top + last, 1, 1, edge(to % 16));
        s.rect(left, top + last + 1, 1, 2 * WAVE_HALF - last, BACKGROUND.rgb565());
    }
}

/// Holds the longest text that a screen puts together: "Arrivo 22:03 • 18 h 12 min".
pub type Label = Text<32>;

/// Adds a number to a text.
pub fn number(text: &mut Label, value: u32) {
    // from the front, and with a loop: how deep a function calls itself would count against the small stack
    let mut unit = 1;
    while value / unit >= 10 {
        unit *= 10;
    }
    while unit > 0 {
        text.push(DIGITS[(value / unit % 10) as usize]);
        unit /= 10;
    }
}

const DIGITS: [&str; 10] = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"];

pub fn two_digits(text: &mut Label, value: u32) {
    if value < 10 {
        text.push("0");
    }
    number(text, value);
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use cmf_wp2_ui::Fb;

    /// Draws a screen and fails if it puts anything where the round panel cuts it off.
    pub(crate) fn assert_on_the_panel(draw: impl FnOnce(&mut Fb)) {
        let mut pixels = vec![0u16; (SIZE * SIZE) as usize];
        let mut screen = Fb::new(&mut pixels);
        draw(&mut screen);
        assert!(screen.px.iter().any(|&p| p != 0), "nothing was drawn");
        for y in 0..SIZE {
            for x in 0..SIZE {
                let outside = (x - C).pow(2) + (y - C).pow(2) > C * C;
                assert!(!outside || screen.at(x, y) == BACKGROUND.rgb565(), "pixel at {x}, {y} is cut off");
            }
        }
    }

    #[test]
    fn the_wave_stays_in_its_room_and_replaces_what_was_there() {
        for (part, moves) in [(0, true), (1, true), (50, true), (50, false), (100, true)] {
            let mut pixels = vec![0xFFFF; (SIZE * SIZE) as usize];
            let mut screen = Fb::new(&mut pixels);
            bar(&mut screen, 200, part, 100, moves);
            let rows = |x: i32| (0..SIZE).filter(move |y| (x, *y) != (0, 0)).map(move |y| (y, x));
            for (y, x) in (C - BAR_HALF..C + BAR_HALF).flat_map(rows) {
                let inside = (200 - WAVE_HALF..=200 + WAVE_HALF).contains(&y);
                assert_eq!(screen.at(x, y) != 0xFFFF, inside, "{part}: {x}, {y}");
            }
            let edge = |y| (C - BAR_HALF..C + BAR_HALF).all(|x| screen.at(x, y) == BACKGROUND.rgb565());
            assert!(edge(200 - WAVE_HALF) && edge(200 + WAVE_HALF), "{part}: cut off");
        }
    }

    #[test]
    fn numbers_are_written_in_full() {
        for value in [0, 7, 10, 99, 100, 1005, u32::MAX] {
            let mut text = Label::new();
            number(&mut text, value);
            assert_eq!(text.as_str(), value.to_string());
        }
    }

    #[test]
    fn a_long_title_and_every_trouble_fit_beside_the_way_back() {
        assert_on_the_panel(|s| heading(s, &"W".repeat(40), TEXT));
        for status in [Status::Off, Status::NoPhone, Status::Searching] {
            assert!(BODY.width(trouble(status).unwrap().0) <= 172);
        }
    }
}
