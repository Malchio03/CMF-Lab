//! The picture of the track. It comes in small parts, so it builds up from the top while it is on the screen.
//!
//! Each square of 4 by 4 pixels has two colours of its own and two between them, as in the DXT1 format of graphics
//! cards. That is a sixth of the bytes of a plain picture, and takes only a few lines to read.

use crate::ui::{BACKGROUND, BUTTON, MUTED, line};
use crate::words;
use cmf_wp2_ui::{C, Surface};
use cmflab_protocol::{COVER_LEN, COVER_PART_LEN, COVER_PARTS, COVER_PARTS_AT_ONCE, COVER_SIDE, Message};

const SQUARES: usize = COVER_SIDE / 4;
/// A pixel of the picture is a square of so many pixels of the screen.
const ZOOM: i32 = 2;
const SIDE: i32 = COVER_SIDE as i32;
const LEFT: i32 = C - SIDE * ZOOM / 2;
const TOP: i32 = 66;
/// Where the picture ends.
pub const BOTTOM: i32 = TOP + SIDE * ZOOM;
/// How much of its first rows the round corners take; the last rows are the same.
const CORNER: [i32; 8] = [6, 4, 3, 2, 1, 1, 0, 0];

pub struct Cover {
    /// Memory that the loader lends: the app's own has no room for it. Without it there are no covers.
    store: Option<&'static mut [u8]>,
    number: u16,
    /// How many parts are here, from the first one on, and how many of those are on the screen.
    parts: usize,
    drawn: usize,
    /// The phone said that there is no picture.
    none: bool,
}

impl Cover {
    pub const fn new() -> Self {
        Cover { store: None, number: 0, parts: 0, drawn: 0, none: false }
    }

    pub fn set_store(&mut self, store: &'static mut [u8]) {
        self.store = Some(store).filter(|store| store.len() >= COVER_LEN);
    }

    /// Another player has another picture.
    pub fn forget(&mut self) {
        (self.parts, self.none) = (0, false);
    }

    pub fn is_possible(&self) -> bool {
        self.store.is_some()
    }

    /// Whether the screen has to be drawn anew. More of the same picture does not need that: see [`Cover::is_behind`].
    pub fn take(&mut self, message: &Message) -> bool {
        match *message {
            Message::NoCover => {
                (self.parts, self.none) = (0, true);
                true
            }
            Message::Cover { number, part, squares } => {
                let other = self.none || self.number != number;
                if other {
                    (self.number, self.parts, self.drawn, self.none) = (number, 0, 0, false);
                }
                // what came before a message that got lost is asked for again
                if usize::from(part) == self.parts
                    && let Some(place) =
                        self.store.as_mut().and_then(|store| store.get_mut(self.parts * COVER_PART_LEN..))
                    && let Some(place) = place.first_chunk_mut()
                {
                    *place = *squares;
                    self.parts += 1;
                }
                other
            }
            _ => false,
        }
    }

    /// The part to ask for. When all are here it stays at the last ones, so that the phone tells when they change.
    pub fn wanted(&self) -> u8 {
        let next = self.parts.min(COVER_PARTS - 1);
        (next - next % COVER_PARTS_AT_ONCE) as u8
    }

    /// Whether enough is here that is not on the screen yet.
    pub fn is_behind(&self) -> bool {
        self.parts >= self.drawn + COVER_PARTS_AT_ONCE
    }

    pub fn draw(&mut self, s: &mut impl Surface) {
        for y in 0..SIDE {
            let (from, to) = row(y);
            s.rect(LEFT + from * ZOOM, TOP + y * ZOOM, (to - from) * ZOOM, ZOOM, BUTTON.rgb565());
        }
        if self.none {
            // the placeholder is grey, so the words go below it
            line(s, BOTTOM + 84, words::NO_COVER, 240, MUTED);
        }
        self.drawn = 0;
        self.draw_new(s);
    }

    pub fn draw_new(&mut self, s: &mut impl Surface) {
        let Some(store) = &self.store else { return };
        let squares = store.as_chunks::<8>().0;
        let each = COVER_PART_LEN / 8;
        for (at, square) in squares.iter().enumerate().take(self.parts * each).skip(self.drawn * each) {
            draw_square(s, (at % SQUARES * 4) as i32, (at / SQUARES * 4) as i32, square);
        }
        self.drawn = self.parts;
    }
}

/// The first pixel of a row, and the one after its last.
fn row(y: i32) -> (i32, i32) {
    let cut = CORNER.get(y.min(SIDE - 1 - y) as usize).copied().unwrap_or(0);
    (cut, SIDE - cut)
}

fn draw_square(s: &mut impl Surface, x: i32, y: i32, square: &[u8; 8]) {
    let [a, b, c, d, rows @ ..] = *square;
    let (first, second) = (u16::from_le_bytes([a, b]), u16::from_le_bytes([c, d]));
    let colours = [first, second, between(first, second), between(second, first)];
    for (line, bits) in rows.into_iter().enumerate() {
        let colour = |column: i32| usize::from(bits >> (2 * column) & 3);
        let y = y + line as i32;
        let (start, end) = row(y);
        let mut from = 0;
        while from < 4 {
            let to = (from + 1..4).find(|&column| colour(column) != colour(from)).unwrap_or(4);
            let (left, right) = ((x + from).max(start), (x + to).min(end));
            s.rect(LEFT + left * ZOOM, TOP + y * ZOOM, (right - left) * ZOOM, ZOOM, colours[colour(from)]);
            from = to;
        }
    }
}

/// Two parts of one colour and one of the other, in RGB565.
fn between(more: u16, less: u16) -> u16 {
    let mix = |mask: u32| ((2 * (u32::from(more) & mask) + (u32::from(less) & mask)) / 3) & mask;
    (mix(0xF800) | mix(0x07E0) | mix(0x001F)) as u16
}

const _: () = assert!(BACKGROUND.0 == 0, "the corners show the background");

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use cmf_wp2_ui::{Fb, SIZE};

    pub(crate) fn store() -> &'static mut [u8] {
        vec![0; COVER_LEN].leak()
    }

    fn part(number: u16, part: u8, squares: &[u8; COVER_PART_LEN]) -> Message<'_> {
        Message::Cover { number, part, squares }
    }

    fn cover() -> Cover {
        let mut cover = Cover::new();
        assert!(!cover.is_possible());
        cover.set_store(store());
        cover
    }

    #[test]
    fn it_asks_for_one_part_after_another() {
        let (mut cover, squares) = (cover(), [0; COVER_PART_LEN]);
        assert!(cover.take(&part(7, 0, &squares)), "a new picture");
        assert_eq!((cover.wanted(), cover.is_behind()), (0, false));
        assert!(!cover.take(&part(7, 2, &squares)), "part 1 got lost");
        assert_eq!((cover.parts, cover.wanted()), (1, 0));
        for at in 0..COVER_PARTS as u8 {
            cover.take(&part(7, at, &squares));
        }
        assert_eq!((cover.parts, cover.wanted(), cover.is_behind()), (75, 72, true));
        cover.take(&part(7, 74, &squares));
        assert_eq!(cover.parts, 75, "said again");
        assert!(cover.take(&part(8, 72, &squares)), "the next track");
        assert_eq!((cover.parts, cover.wanted()), (0, 0));
        assert!(cover.take(&Message::NoCover));
        assert!(cover.take(&part(8, 0, &squares)));
        assert_eq!(cover.parts, 1);
    }

    #[test]
    fn a_square_has_its_two_colours_and_two_between() {
        let mut cover = cover();
        // red, blue, more red, more blue from left to right
        let square = [0x00, 0xF8, 0x1F, 0x00, 0b11_10_01_00, 0b11_10_01_00, 0b11_10_01_00, 0b11_10_01_00];
        let squares: [u8; COVER_PART_LEN] = core::array::from_fn(|i| square[i % 8]);
        cover.take(&part(1, 0, &squares));
        cover.take(&part(1, 1, &squares));
        let mut pixels = vec![0u16; (SIZE * SIZE) as usize];
        let mut screen = Fb::new(&mut pixels);
        cover.draw(&mut screen);
        let at = |x: i32, y: i32| screen.at(LEFT + x, TOP + y);
        assert_eq!([at(16, 0), at(18, 7), at(20, 6), at(22, 6)], [0xF800, 0x001F, 0xA00A, 0x5014]);
        assert_eq!(at(0, 0), 0, "a round corner");
        assert_eq!(at(16, 8), BUTTON.rgb565(), "not here yet");
    }

    #[test]
    fn without_memory_nothing_happens() {
        let mut cover = Cover::new();
        cover.take(&part(1, 0, &[0; COVER_PART_LEN]));
        assert_eq!(cover.parts, 0);
        cover.set_store(vec![0; COVER_LEN - 1].leak());
        assert!(!cover.is_possible());
    }
}
