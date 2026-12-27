//! Colours and shapes the screens share.

use cmf_wp2_ui::{C, ONE, Rgb, SIZE, Surface, color, draw as shape, font};

pub const BACKGROUND: Rgb = color::BLACK;
pub const TEXT: Rgb = color::WHITE;
pub const MUTED: Rgb = Rgb(0x9A, 0xA4, 0xA0);
pub const BUTTON: Rgb = Rgb(0x26, 0x2C, 0x2A);
pub const ACCENT: Rgb = Rgb(0x7D, 0xE2, 0xC3);
pub const WARNING: Rgb = Rgb(0xF2, 0xB2, 0x5C);

/// Centre and size of a pill-shaped button.
#[derive(Clone, Copy, Debug)]
pub struct Pill {
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Pill {
    pub fn contains(&self, x: i32, y: i32) -> bool {
        (x - C).abs() <= self.w / 2 && (y - self.y).abs() <= self.h / 2
    }

    /// The label on the left and, if there is one, a value on the right; a label alone is centred.
    pub fn draw(&self, s: &mut impl Surface, label: &str, value: &str, pressed: bool) {
        let fill = if pressed { BUTTON.mix(TEXT, ONE / 4) } else { BUTTON };
        shape::rrect(s, C - self.w / 2, self.y - self.h / 2, self.w, self.h, self.h / 2, fill, BACKGROUND);
        let (text_y, inner) = (self.y - font::HEIGHT / 2 + 2, self.w - self.h);
        if value.is_empty() {
            line(s, text_y, label, inner, TEXT);
        } else {
            let width = font::width(value);
            font::fitted(s, C - inner / 2, text_y, label, inner - width - 12, TEXT.rgb565());
            font::draw(s, C + inner / 2 - width, text_y, value, ACCENT.rgb565());
        }
    }
}

pub fn clear(s: &mut impl Surface) {
    s.rect(0, 0, SIZE, SIZE, BACKGROUND.rgb565());
}

/// One centred line at most `max` px wide; a text that does not fit ends in "…".
pub fn line(s: &mut impl Surface, y: i32, text: &str, max: i32, colour: Rgb) {
    font::fitted(s, C - font::width(text).min(max) / 2, y, text, max, colour.rgb565());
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
}
