//! Draws the letters and symbols of [`crate::glyphs`], whose edges are smooth: the SDK's own font has hard ones.

use cmf_wp2_ui::{C, ONE, Rgb, Surface};

/// Rows of pixels. For each different row there is one byte that says how often it repeats, then two bits for each
/// pixel, which are its strength from 0 to 3.
#[derive(Clone, Copy)]
pub struct Symbol {
    pub w: u8,
    pub h: u8,
    pub rows: &'static [u8],
}

pub struct Glyph {
    pub code: u16,
    /// Where its rows begin.
    pub at: u16,
    /// From the pen, and from the top of the capitals.
    pub x: i8,
    pub y: i8,
    pub w: u8,
    pub h: u8,
    pub advance: u8,
}

pub struct Font {
    /// Height of the capitals.
    pub capital: i32,
    /// Sorted by code.
    pub glyphs: &'static [Glyph],
    pub rows: &'static [u8],
}

/// A colour and the one it lies on.
#[derive(Clone, Copy)]
pub struct Ink(pub Rgb, pub Rgb);

impl Symbol {
    pub fn centred(&self, s: &mut impl Surface, x: i32, y: i32, ink: Ink) {
        draw_rows(s, (x - i32::from(self.w) / 2, y - i32::from(self.h) / 2), (self.w, self.h), self.rows, ink, false);
    }

    /// The other way round: a turn to the left is one to the right in a mirror.
    pub fn mirrored(&self, s: &mut impl Surface, x: i32, y: i32, ink: Ink) {
        draw_rows(s, (x - i32::from(self.w) / 2, y - i32::from(self.h) / 2), (self.w, self.h), self.rows, ink, true);
    }
}

fn draw_rows(
    s: &mut impl Surface,
    (x, y): (i32, i32),
    (w, h): (u8, u8),
    rows: &[u8],
    Ink(colour, under): Ink,
    mirror: bool,
) {
    let w = usize::from(w);
    let inks = [1, 2, 3].map(|strength| under.mix(colour, ONE * strength / 3).rgb565());
    let mut top = y;
    for row in rows.chunks_exact(1 + w.div_ceil(4)) {
        if top >= y + i32::from(h) {
            break; // the rows of the next glyph
        }
        let (repeats, pixels) = (i32::from(row[0]), &row[1..]);
        let strength = |x: usize| usize::from(pixels[x / 4] >> (x % 4 * 2) & 3);
        let mut from = 0;
        while from < w {
            let level = strength(from);
            let to = (from + 1..w).find(|&x| strength(x) != level).unwrap_or(w);
            if level > 0 {
                let left = if mirror { w - to } else { from };
                s.rect(x + left as i32, top, (to - from) as i32, repeats, inks[level - 1]);
            }
            from = to;
        }
        top += repeats;
    }
}

const ELLIPSIS: char = '…';

impl Font {
    /// None for what takes no room, such as the joiners, skins and hair inside an emoji. Unknown characters become a box: a "?" would say something else.
    pub(crate) fn glyph(&self, character: char) -> Option<&'static Glyph> {
        let find = |c: char| {
            // see EMOJI in scripts/make_glyphs.py
            let code = match u32::from(c) {
                code @ 0..0xF000 => code as u16,
                code @ 0x1F000..0x20000 => (code - 0x10000) as u16,
                _ => return None,
            };
            self.glyphs.binary_search_by_key(&code, |glyph| glyph.code).ok()
        };
        match character {
            '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{2069}'
            | '\u{20E3}'
            | '♀'
            | '♂'
            | '\u{FE0E}'
            | '\u{FE0F}'
            | '\u{1F3FB}'..='\u{1F3FF}'
            | '\u{1F9B0}'..='\u{1F9B3}' => return None,
            '\u{A0}' | '\n' | '\t' | '\u{202F}' => find(' '),
            '‘' => find('’'),
            '❤' | '❣' | '🧡' | '💛' | '💚' | '💙' | '💜' | '🖤' | '🤍' | '🤎' => find('♥'),
            '💓'..='💟' | '🩵'..='🩷' => find('♥'),
            '😀' | '😃' | '😁' => find('😄'),
            _ => find(character),
        }
        .or_else(|| find('□'))
        .map(|at| &self.glyphs[at])
    }

    /// Whether it has every letter of the text.
    pub fn has(&self, text: &str) -> bool {
        let known = |c| self.glyphs.binary_search_by_key(&u32::from(c), |glyph| glyph.code.into()).is_ok();
        text.chars().all(known)
    }

    pub fn width(&self, text: &str) -> i32 {
        text.chars().filter_map(|c| self.glyph(c)).map(|glyph| i32::from(glyph.advance)).sum()
    }

    /// Draws from `x` with the middle of the capitals at `y`. Returns where the next text would begin.
    pub fn draw(&self, s: &mut impl Surface, x: i32, y: i32, text: &str, ink: Ink) -> i32 {
        let top = y - self.capital / 2;
        let mut pen = x;
        for glyph in text.chars().filter_map(|c| self.glyph(c)) {
            let at = (pen + i32::from(glyph.x), top + i32::from(glyph.y));
            draw_rows(s, at, (glyph.w, glyph.h), &self.rows[glyph.at.into()..], ink, false);
            pen += i32::from(glyph.advance);
        }
        pen
    }

    /// As much of the text as fits in `max` px, with "…" if that is not all.
    pub fn fitted(&self, s: &mut impl Surface, x: i32, y: i32, text: &str, max: i32, ink: Ink) {
        if self.width(text) <= max {
            self.draw(s, x, y, text, ink);
            return;
        }
        let mut dots = [0; 4];
        let dots = ELLIPSIS.encode_utf8(&mut dots);
        let start = self.start(text, max - self.width(dots)).trim_ascii_end();
        let end = self.draw(s, x, y, start, ink);
        self.draw(s, end, y, dots, ink);
    }

    /// One line in the middle of the screen.
    pub fn line(&self, s: &mut impl Surface, y: i32, text: &str, max: i32, ink: Ink) {
        self.fitted(s, C - self.width(text).min(max) / 2, y, text, max, ink);
    }

    pub fn centred(&self, s: &mut impl Surface, x: i32, y: i32, text: &str, ink: Ink) {
        self.draw(s, x - self.width(text) / 2, y, text, ink);
    }

    /// The longest beginning that fits in `max` px.
    fn start<'a>(&self, text: &'a str, max: i32) -> &'a str {
        let mut width = 0;
        let fits = |(_, c): &(usize, char)| {
            width += self.width(c.encode_utf8(&mut [0; 4]));
            width <= max
        };
        let end = text.char_indices().take_while(fits).last().map_or(0, |(at, c)| at + c.len_utf8());
        &text[..end]
    }

    /// The longest end that fits in `max` px: what somebody who types wants to see.
    pub fn end<'a>(&self, text: &'a str, max: i32) -> &'a str {
        let mut width = self.width(text);
        let mut rest = text;
        while width > max {
            let Some(first) = rest.chars().next() else { break };
            width -= self.width(first.encode_utf8(&mut [0; 4]));
            rest = &rest[first.len_utf8()..];
        }
        rest
    }

    /// Breaks the text into lines, at spaces where possible. The last line gets all the rest. Returns how many there are.
    pub fn wrap<'a>(&self, text: &'a str, max: i32, lines: &mut [&'a str]) -> usize {
        let mut rest = text.trim_ascii();
        let count = lines.len();
        for (at, line) in lines.iter_mut().enumerate() {
            if rest.is_empty() {
                return at;
            }
            // bytes: what searches for characters takes 1 KB
            let paragraph = &rest[..rest.bytes().position(|b| b == b'\n').unwrap_or(rest.len())];
            let mut taken = self.start(paragraph, max);
            if at + 1 == count {
                taken = rest;
            } else if taken.len() < paragraph.len() && !paragraph[taken.len()..].starts_with(' ') {
                taken = match taken.bytes().rposition(|b| b == b' ') {
                    Some(space) if space > 0 => &taken[..space],
                    _ if taken.is_empty() => &rest[..rest.chars().next().map_or(0, char::len_utf8)],
                    _ => taken, // one long word
                };
            }
            *line = taken.trim_ascii_end();
            rest = rest[taken.len()..].trim_start_matches(' ');
            rest = rest.strip_prefix('\n').unwrap_or(rest);
        }
        count
    }
}

#[cfg(test)]
mod tests {
    use crate::glyphs::{BODY, LARGE};

    #[test]
    fn every_glyph_has_all_its_rows() {
        for font in [&BODY, &LARGE] {
            assert!(font.glyphs.is_sorted_by_key(|g| g.code));
            for glyph in font.glyphs {
                let row = 1 + usize::from(glyph.w).div_ceil(4);
                let rows = font.rows[glyph.at.into()..].chunks_exact(row);
                let heights = rows.scan(0, |sum, row| {
                    Some(*sum).filter(|&s| s < i32::from(glyph.h)).inspect(|_| *sum += i32::from(row[0]))
                });
                let last = heights.last().unwrap_or(0);
                assert!(glyph.h == 0 || last < i32::from(glyph.h), "{:x}", glyph.code);
            }
        }
    }

    #[test]
    fn a_long_text_breaks_at_spaces_and_loses_nothing() {
        let text = "Ci vediamo alle otto davanti al cinema?\nSe piove andiamo da me.";
        let mut lines = [""; 9];
        let count = BODY.wrap(text, 200, &mut lines);
        assert!(count > 3);
        assert!(lines[..count].iter().all(|line| BODY.width(line) <= 200), "{lines:?}");
        assert_eq!(lines[..count].join(" "), text.replace('\n', " "));
        let mut two = [""; 2];
        assert_eq!(BODY.wrap(text, 200, &mut two), 2);
        assert!(two[1].ends_with("da me."), "the last line has the rest");
    }

    #[test]
    fn a_word_wider_than_the_line_is_cut() {
        let mut lines = [""; 9];
        let count = BODY.wrap("Supercalifragilistico", 60, &mut lines);
        assert!(lines[..count].iter().all(|line| !line.is_empty() && BODY.width(line) <= 60));
        assert_eq!(lines[..count].concat(), "Supercalifragilistico");
        assert_eq!(BODY.wrap("WW", 1, &mut lines), 2, "never an endless loop");
    }

    #[test]
    fn typed_text_shows_its_end() {
        assert_eq!(BODY.end("abc", 1000), "abc");
        let end = BODY.end("Perché così lontano", 80);
        assert!("Perché così lontano".ends_with(end) && !end.is_empty() && BODY.width(end) <= 80);
        assert_eq!(BODY.end("è", 0), "");
    }

    #[test]
    fn an_emoji_is_one_character_and_never_a_question() {
        let shown = |text: &str| text.chars().filter_map(|c| BODY.glyph(c)).map(|glyph| glyph.code).collect::<Vec<_>>();
        assert_eq!(shown("👍🏽"), [0xF44D]);
        assert_eq!(shown("🤷🏻‍♀️"), shown("🤷"));
        assert_eq!(shown("😀💕"), shown("😄♥"));
        assert_eq!(shown("✅"), [0x2705]);
        // not on the watch, and a private character that has the place of 👍 in the table
        assert_eq!(shown("🍰\u{F44D}"), shown("□□"));
        assert_eq!(BODY.width("5️⃣"), BODY.width("5"));
        assert_eq!(BODY.width("❤️"), BODY.width("♥"));
        assert_eq!(BODY.width("\u{2068}Ada\u{2069}"), BODY.width("Ada"), "marks of direction are not there to be seen");
    }

    #[test]
    fn the_font_has_the_marks_of_the_phone() {
        for mark in ['›', '…', '•', '’', '€'] {
            assert_ne!(BODY.width(mark.encode_utf8(&mut [0; 4])), BODY.width("□"), "{mark}");
        }
    }
}
