//! Typing the 24 digits that the phone shows.

use crate::ui::{ACCENT, BACKGROUND, BUTTON, MUTED, TEXT, WARNING, clear, line};
use cmf_wp2_ui::{C, ONE, Surface, draw as shape, font};
use cmflab_protocol::{CODE_LEN, PairingCode, PairingKey};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Digit(u8),
    Delete,
}

/// What was typed so far.
pub struct Entry {
    digits: [u8; CODE_LEN],
    len: usize,
}

impl Entry {
    pub const fn new() -> Self {
        Entry { digits: [0; CODE_LEN], len: 0 }
    }

    /// The key, as soon as 24 digits with right check digits are there.
    pub fn press(&mut self, key: Key) -> Option<PairingKey> {
        match key {
            Key::Delete => self.len = self.len.saturating_sub(1),
            Key::Digit(_) if self.is_full() => {}
            Key::Digit(digit) => {
                self.digits[self.len] = b'0' + digit;
                self.len += 1;
            }
        }
        PairingCode::parse(&self.digits[..self.len]).ok().map(|code| PairingKey::from_code(&code))
    }

    fn is_full(&self) -> bool {
        self.len == CODE_LEN
    }
}

const COLUMNS: [i32; 3] = [C - 100, C, C + 100];
const ROWS: [i32; 4] = [168, 238, 308, 378];
const KEY_W: i32 = 90;
const KEY_H: i32 = 60;
const KEYS: [[Option<Key>; 3]; 4] = [
    [Some(Key::Digit(1)), Some(Key::Digit(2)), Some(Key::Digit(3))],
    [Some(Key::Digit(4)), Some(Key::Digit(5)), Some(Key::Digit(6))],
    [Some(Key::Digit(7)), Some(Key::Digit(8)), Some(Key::Digit(9))],
    [None, Some(Key::Digit(0)), Some(Key::Delete)],
];

fn keys() -> impl Iterator<Item = (Key, i32, i32)> {
    let row = |r: usize| (0..3).filter_map(move |c| Some((KEYS[r][c]?, COLUMNS[c], ROWS[r])));
    (0..4).flat_map(row)
}

pub fn key_at(x: i32, y: i32) -> Option<Key> {
    // the gaps belong to the nearest key: 24 taps on a small screen need all the room there is
    keys().find(|&(_, kx, ky)| (x - kx).abs() < 50 && (y - ky).abs() < 35).map(|(key, ..)| key)
}

pub fn draw(s: &mut impl Surface, entry: &Entry, pressed: Option<Key>) {
    clear(s);
    // The entry is only ever full while it is wrong: a right code leaves this screen.
    let (hint, colour) =
        if entry.is_full() { ("Wrong digit, check them", WARNING) } else { ("Code from the phone", MUTED) };
    line(s, 48, hint, 260, colour);
    for half in 0..2 {
        code_line(s, 80 + 26 * half as i32, entry, half * CODE_LEN / 2);
    }
    for (key, x, y) in keys() {
        let fill = if pressed == Some(key) { BUTTON.mix(TEXT, ONE / 4) } else { BUTTON };
        shape::rrect(s, x - KEY_W / 2, y - KEY_H / 2, KEY_W, KEY_H, KEY_H / 2, fill, BACKGROUND);
        let digit;
        let label = match key {
            Key::Digit(n) => {
                digit = [b'0' + n];
                core::str::from_utf8(&digit).unwrap_or_default()
            }
            Key::Delete => "Del",
        };
        font::centre(s, x, y - font::HEIGHT / 2 + 2, label, TEXT.rgb565());
    }
}

/// Twelve places in groups of four, as the phone shows them.
fn code_line(s: &mut impl Surface, y: i32, entry: &Entry, from: usize) {
    const STEP: i32 = 15;
    const GAP: i32 = 14;
    let mut x = C - (12 * STEP + 2 * GAP) / 2;
    for at in from..from + 12 {
        let digit = [entry.digits[at]];
        let (text, colour) = if at < entry.len {
            (core::str::from_utf8(&digit).unwrap_or_default(), if entry.is_full() { WARNING } else { TEXT })
        } else {
            ("-", if at == entry.len { ACCENT } else { MUTED })
        };
        font::centre(s, x + STEP / 2, y, text, colour.rgb565());
        x += STEP + if at % 4 == 3 { GAP } else { 0 };
    }
}

#[cfg(test)]
pub(crate) fn centre_of(key: Key) -> (i32, i32) {
    keys().find(|k| k.0 == key).map(|(_, x, y)| (x, y)).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::assert_on_the_panel;

    const CODE: &str = "123456789012345678901235";

    fn typed(code: &str) -> (Entry, Option<PairingKey>) {
        let mut entry = Entry::new();
        let key = code.bytes().map(|d| entry.press(Key::Digit(d - b'0'))).last().flatten();
        (entry, key)
    }

    #[test]
    fn a_right_code_gives_its_key() {
        let expected = PairingKey::from_code(&PairingCode::parse(CODE.as_bytes()).ok().unwrap());
        assert!(typed(CODE).1 == Some(expected));
        assert!(typed(&CODE[..23]).1.is_none());
    }

    #[test]
    fn a_wrong_code_can_be_corrected() {
        let (mut entry, key) = typed("123456789012345678901239");
        assert!(key.is_none() && entry.is_full());
        assert!(entry.press(Key::Digit(5)).is_none(), "a full entry takes no more digits");
        assert!(entry.press(Key::Delete).is_none());
        assert!(entry.press(Key::Digit(5)).is_some());
    }

    #[test]
    fn deleting_nothing_is_harmless() {
        assert!(Entry::new().press(Key::Delete).is_none());
    }

    #[test]
    fn every_key_is_under_its_drawing() {
        for (key, x, y) in keys() {
            assert_eq!(key_at(x, y), Some(key));
        }
        assert_eq!(keys().count(), 11);
        assert_eq!(key_at(C, 90), None);
    }

    #[test]
    fn everything_stays_on_the_round_panel() {
        assert_on_the_panel(|s| draw(s, &typed("000000000000000000000000").0, None));
    }
}
