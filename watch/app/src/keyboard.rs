//! Writing a reply with nine keys, as on the phones that had only those: tapping a key again changes its letter.

use crate::glyphs::{BODY, DELETE};
use crate::link::Status;
use crate::paint::Ink;
use crate::ui::{ACCENT, Area, Look, MUTED, WARNING, clear, header, line};
use crate::words;
use cmf_wp2_ui::{C, Surface};
use cmflab_protocol::{REPLY_MAX, Text};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// From 0 to 8, by rows; 9 is the place of the space bar on the page of digits.
    Character(usize),
    Space,
    /// The next page.
    Page,
    Delete,
    Send,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Letters,
    Marks,
    Digits,
    Emoji,
}

/// What a key says, and what it types one after the other.
type Face = (&'static str, &'static str);

const LETTERS: [Face; 9] = [
    ("ABC", "abcà"),
    ("DEF", "defèé"),
    ("GHI", "ghiì"),
    ("JKL", "jkl"),
    ("MNO", "mnoò"),
    ("PQR", "pqr"),
    ("STU", "stuù"),
    ("VWX", "vwx"),
    ("YZ", "yz"),
];
const MARKS: [Face; 9] =
    [(".", ".…"), (",", ",;"), ("?", "?"), ("!", "!"), ("'", "'\""), (":", ":"), ("-", "-"), ("€", "€"), ("@", "@/")];
const DIGITS: [Face; 10] = [
    ("1", "1"),
    ("2", "2"),
    ("3", "3"),
    ("4", "4"),
    ("5", "5"),
    ("6", "6"),
    ("7", "7"),
    ("8", "8"),
    ("9", "9"),
    ("0 :", "0:."),
];
/// A key shows all that it types. Each of them has a picture in the small font.
const EMOJI: [Face; 9] = [
    same("😂🤣😄😅😆"),
    same("😊😍🥰😘🙂"),
    same("😉😎😋😜😏"),
    same("😢😭🥺😔😱"),
    same("😡🙄😳🤔😴"),
    same("👍👎👏🙏💪"),
    same("👌✌👋🤞🫶"),
    same("❤🔥✨🎉🎂"),
    same("🤗🤦🤷👀💋"),
];

const fn same(characters: &'static str) -> Face {
    (characters, characters)
}

impl Page {
    fn faces(self) -> &'static [Face] {
        match self {
            Page::Letters => &LETTERS,
            Page::Marks => &MARKS,
            Page::Digits => &DIGITS,
            Page::Emoji => &EMOJI,
        }
    }

    /// The page that the key at the lower left opens, and what the key says.
    fn next(self) -> (Page, &'static str) {
        match self {
            Page::Letters => (Page::Marks, "?123"),
            Page::Marks => (Page::Digits, "123"),
            Page::Digits => (Page::Emoji, "😊"),
            Page::Emoji => (Page::Letters, "ABC"),
        }
    }
}

/// How long another tap on the same key still changes the letter.
const AGAIN_MS: u32 = 900;

/// The letter that another tap would change.
#[derive(Clone, Copy)]
struct Open {
    key: usize,
    choice: usize,
    until: u32,
}

/// A reply that is being written. It stays when the user looks at the chat in between.
pub struct Draft {
    pub chat: u16,
    text: Text<REPLY_MAX>,
    page: Page,
    open: Option<Open>,
}

impl Draft {
    pub const fn new(chat: u16) -> Self {
        Draft { chat, text: Text::new(), page: Page::Letters, open: None }
    }

    /// What would be sent.
    pub fn text(&self) -> &str {
        self.text.as_str().trim_ascii()
    }

    /// Everything but [`Key::Send`]. A letter can change until [`Draft::settle`] is called after its time.
    pub fn press(&mut self, key: Key, now: u32) {
        match key {
            Key::Character(key) => self.character(key, now),
            Key::Space => {
                self.close();
                self.text.push(" ");
            }
            Key::Page => {
                self.open = None;
                self.page = self.page.next().0;
            }
            Key::Delete => {
                self.open = None;
                self.text.pop();
            }
            Key::Send => {}
        }
    }

    fn character(&mut self, key: usize, now: u32) {
        let Some(&(_, choices)) = self.page.faces().get(key) else { return };
        let again = self.open.filter(|open| open.key == key && choices.len() > 1);
        let choice = again.map_or(0, |open| (open.choice + 1) % choices.chars().count());
        let mut text = self.text;
        if again.is_some() {
            text.pop();
        }
        let Some(character) = choices.chars().nth(choice) else { return };
        let character = if starts_sentence(text.as_str()) { capital(character) } else { character };
        let mut utf8 = [0; 4];
        let bytes = character.encode_utf8(&mut utf8);
        if text.as_str().len() + bytes.len() > REPLY_MAX {
            return; // full
        }
        text.push(bytes);
        self.text = text;
        self.open = Some(Open { key, choice, until: now.wrapping_add(AGAIN_MS) });
    }

    /// The letter is final. After a mark the user goes on with letters.
    fn close(&mut self) {
        if self.open.take().is_some() && self.page == Page::Marks {
            self.page = Page::Letters;
        }
    }

    /// Whether something looks different because time went by.
    pub fn settle(&mut self, now: u32) -> bool {
        let over = self.next_in(now) == 0;
        if over {
            self.close();
        }
        over
    }

    /// Milliseconds until [`Draft::settle`] has something to do.
    pub fn next_in(&self, now: u32) -> u32 {
        self.open.map_or(u32::MAX, |open| (open.until.wrapping_sub(now) as i32).max(0) as u32)
    }
}

fn starts_sentence(before: &str) -> bool {
    let words = before.trim_end_matches(' ');
    words.is_empty() || (words.len() < before.len() && words.ends_with(['.', '!', '?', '…']))
}

/// Only for the letters of the keys. The one in `core` knows all alphabets, which costs kilobytes.
fn capital(character: char) -> char {
    match character {
        'a'..='z' => character.to_ascii_uppercase(),
        'à'..='ö' | 'ø'..='þ' => char::from_u32(u32::from(character) - 0x20).unwrap_or(character),
        _ => character,
    }
}

const FIELD: Area = Area { x: C, y: 118, w: 340, h: 48 };
const SEND: Area = Area { x: C, y: 408, w: 190, h: 50 };
const ROW_Y: i32 = 177;
const ROW_STEP: i32 = 57;
const COLUMN_STEP: i32 = 126;
const KEY_H: i32 = 49;
/// Where the lowest row of keys is divided.
const SPLIT: i32 = 90;

fn area(key: Key) -> Area {
    let low = ROW_Y + 3 * ROW_STEP;
    match key {
        Key::Character(index @ 0..9) => {
            let (column, row) = (index as i32 % 3, index as i32 / 3);
            Area { x: C + COLUMN_STEP * (column - 1), y: ROW_Y + ROW_STEP * row, w: 116, h: KEY_H }
        }
        Key::Character(_) | Key::Space => Area { x: C, y: low, w: 170, h: KEY_H },
        Key::Page => Area { x: C - 134, y: low, w: 82, h: KEY_H },
        Key::Delete => Area { x: C + 134, y: low, w: 82, h: KEY_H },
        Key::Send => SEND,
    }
}

/// The key under a finger. The gaps belong to the nearest key.
pub fn key_at(draft: &Draft, x: i32, y: i32) -> Option<Key> {
    let row = (y - ROW_Y + ROW_STEP / 2).div_euclid(ROW_STEP);
    match row {
        0..3 => Some(Key::Character((3 * row + ((x - C + COLUMN_STEP * 3 / 2) / COLUMN_STEP).clamp(0, 2)) as usize)),
        3 if x < C - SPLIT => Some(Key::Page),
        3 if x > C + SPLIT => Some(Key::Delete),
        3 if draft.page == Page::Digits => Some(Key::Character(9)),
        3 => Some(Key::Space),
        _ => SEND.contains(x, y).then_some(Key::Send),
    }
}

/// `question` is what the user answers, or `None` if the chat is gone.
pub fn draw(
    s: &mut impl Surface,
    status: Status,
    name: &str,
    question: Option<&str>,
    draft: &Draft,
    pressed: Option<Key>,
) {
    clear(s);
    header(s, status, name);
    match question {
        Some(question) => line(s, 74, question, 300, MUTED),
        None => line(s, 74, words::CHAT_GONE, 300, WARNING),
    }
    draw_field(s, draft);
    for index in 0..9 {
        let key = Key::Character(index);
        let ink = area(key).fill(s, Look::Plain, RADIUS, pressed == Some(key));
        BODY.centred(s, area(key).x, area(key).y, draft.page.faces()[index].0, ink);
    }
    let ink = area(Key::Page).fill(s, Look::Plain, RADIUS, pressed == Some(Key::Page));
    BODY.centred(s, area(Key::Page).x, area(Key::Page).y, draft.page.next().1, ink);
    let ink = area(Key::Delete).fill(s, Look::Plain, RADIUS, pressed == Some(Key::Delete));
    DELETE.centred(s, area(Key::Delete).x, area(Key::Delete).y, ink);

    let bar = if draft.page == Page::Digits { Key::Character(9) } else { Key::Space };
    let ink = area(bar).fill(s, Look::Plain, RADIUS, pressed == Some(bar));
    let (x, y) = (area(bar).x, area(bar).y);
    if draft.page == Page::Digits {
        BODY.centred(s, x, y, DIGITS[9].0, ink);
    } else {
        for (x, y, w, h) in [(x - 25, y + 3, 50, 3), (x - 25, y - 4, 3, 10), (x + 22, y - 4, 3, 10)] {
            s.rect(x, y, w, h, ink.0.rgb565());
        }
    }
    let can_send = status == Status::Ready && question.is_some() && !draft.text().is_empty();
    SEND.pill(s, words::SEND, if can_send { Look::Main } else { Look::Off }, pressed == Some(Key::Send));
}

const RADIUS: i32 = 12;

fn draw_field(s: &mut impl Surface, draft: &Draft) {
    let Ink(text, fill) = FIELD.fill(s, Look::Plain, FIELD.h / 2, false);
    let shown = BODY.end(draft.text.as_str(), FIELD.w - FIELD.h);
    // the letter that can still change has the colour of the cursor
    let last = shown.chars().next_back().filter(|_| draft.open.is_some()).map_or(0, char::len_utf8);
    let (settled, open) = shown.split_at(shown.len() - last);
    let x = BODY.draw(s, FIELD.x - FIELD.w / 2 + 20, FIELD.y, settled, Ink(text, fill));
    let x = BODY.draw(s, x, FIELD.y, open, Ink(ACCENT, fill));
    s.rect(x + 2, FIELD.y - 13, 2, 26, ACCENT.rgb565());
}

#[cfg(test)]
pub(crate) fn centre_of(key: Key) -> (i32, i32) {
    (area(key).x, area(key).y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::assert_on_the_panel;

    /// Presses keys at an ordinary pace: `(key, how many times)`, with a pause after each.
    fn write(draft: &mut Draft, keys: &[(Key, u32)], now: &mut u32) {
        for &(key, times) in keys {
            for _ in 0..times {
                *now += 200;
                draft.press(key, *now);
            }
            *now += AGAIN_MS;
            draft.settle(*now);
        }
    }

    const fn k(index: usize) -> Key {
        Key::Character(index)
    }

    #[test]
    fn a_whole_answer() {
        let (mut draft, mut now) = (Draft::new(7), 0);
        // Sì, è qui. Ok
        write(&mut draft, &[(k(6), 1), (k(2), 4), (Key::Page, 1), (k(1), 1)], &mut now);
        assert_eq!(draft.page, Page::Letters, "after a mark come letters");
        write(&mut draft, &[(Key::Space, 1), (k(1), 4), (Key::Space, 1), (k(5), 2), (k(6), 3), (k(2), 3)], &mut now);
        write(&mut draft, &[(Key::Page, 1), (k(0), 1), (Key::Space, 1), (k(4), 3), (k(3), 2)], &mut now);
        assert_eq!(draft.text(), "Sì, è qui. Ok");
    }

    #[test]
    fn a_pause_or_another_key_starts_a_new_letter() {
        let mut draft = Draft::new(7);
        for now in [0, 100, 200, 300, 400] {
            draft.press(k(0), now);
        }
        assert_eq!(draft.text(), "A", "once round");
        draft.settle(400 + AGAIN_MS);
        draft.press(k(0), 400 + AGAIN_MS);
        assert_eq!(draft.text(), "Aa");
        draft.press(k(3), 1400);
        draft.press(k(0), 1500);
        assert_eq!(draft.text(), "Aaja");
        assert_eq!(draft.next_in(1600), AGAIN_MS - 100);
        assert!(!draft.settle(1600));
        assert!(draft.settle(1500 + AGAIN_MS));
        assert_eq!(draft.next_in(9999), u32::MAX);
    }

    #[test]
    fn the_clock_may_wrap_between_two_taps() {
        let mut draft = Draft::new(7);
        draft.press(k(0), u32::MAX - 100);
        draft.press(k(0), 100);
        assert_eq!(draft.text(), "B");
    }

    #[test]
    fn a_time_and_marks_that_repeat() {
        let (mut draft, mut now) = (Draft::new(7), 0);
        // 18:30 needs no other page
        write(&mut draft, &[(Key::Page, 2), (k(0), 1), (k(7), 1), (k(9), 2), (k(2), 1), (k(9), 1)], &mut now);
        assert_eq!(draft.text(), "18:30");
        write(&mut draft, &[(Key::Page, 3), (k(3), 3)], &mut now);
        assert_eq!(draft.text(), "18:30!!!", "a key with one mark repeats it");
    }

    #[test]
    fn emoji_are_chosen_like_letters_and_have_a_picture() {
        let (mut draft, mut now) = (Draft::new(7), 0);
        write(&mut draft, &[(Key::Page, 3), (k(5), 1), (k(5), 4), (k(7), 1)], &mut now);
        assert_eq!(draft.text(), "👍🙏❤");
        assert_eq!(draft.page, Page::Emoji, "often more than one is wanted");
        write(&mut draft, &[(Key::Delete, 1), (Key::Page, 1), (k(0), 1)], &mut now);
        assert_eq!(draft.text(), "👍🙏a");
        for character in EMOJI.iter().flat_map(|(_, all)| all.chars()) {
            assert_ne!(BODY.glyph(character).unwrap().code, '□' as u16, "{character}");
        }
        assert!(EMOJI.iter().all(|(label, _)| BODY.width(label) <= area(k(0)).w));
    }

    #[test]
    fn delete_takes_whole_characters() {
        let (mut draft, mut now) = (Draft::new(7), 0);
        write(&mut draft, &[(k(4), 1), (k(4), 4), (Key::Delete, 1)], &mut now);
        assert_eq!(draft.text(), "M");
        write(&mut draft, &[(Key::Delete, 3), (k(4), 1)], &mut now);
        assert_eq!(draft.text(), "M", "a capital again");
    }

    #[test]
    fn a_full_message_takes_no_more_and_loses_nothing() {
        let (mut draft, mut now) = (Draft::new(7), 0);
        draft.text = Text::of(&"x".repeat(REPLY_MAX - 1));
        write(&mut draft, &[(k(0), 4)], &mut now);
        // à takes two bytes and there is room for one: the letter stays what it was
        assert_eq!(draft.text().len(), REPLY_MAX);
        assert!(draft.text().ends_with('c'));
        write(&mut draft, &[(k(3), 1), (Key::Space, 1)], &mut now);
        assert!(draft.text().ends_with('c'));
    }

    #[test]
    fn every_key_is_under_its_centre_and_the_gaps_have_no_holes() {
        let mut draft = Draft::new(7);
        let low = [Key::Page, Key::Space, Key::Delete, Key::Send];
        for key in (0..9).map(k).chain(low) {
            assert_eq!(key_at(&draft, area(key).x, area(key).y), Some(key));
        }
        for y in ROW_Y - KEY_H / 2..ROW_Y + 3 * ROW_STEP + KEY_H / 2 {
            assert!((60..406).all(|x| key_at(&draft, x, y).is_some()));
        }
        assert_eq!(key_at(&draft, FIELD.x, FIELD.y), None);
        draft.page = Page::Digits;
        assert_eq!(key_at(&draft, area(Key::Space).x, area(Key::Space).y), Some(k(9)));
    }

    #[test]
    fn every_page_stays_on_the_round_panel() {
        let wide = "W".repeat(REPLY_MAX);
        for page in [Page::Letters, Page::Marks, Page::Digits, Page::Emoji] {
            for key in (0..10).map(k).chain([Key::Page, Key::Space, Key::Delete, Key::Send]) {
                let mut draft = Draft::new(7);
                draft.page = page;
                draft.text = Text::of(&wide);
                draft.press(k(0), 0);
                assert_on_the_panel(|s| draw(s, Status::Ready, &wide, Some(&wide), &draft, Some(key)));
            }
        }
        assert_on_the_panel(|s| draw(s, Status::NoPhone, "", None, &Draft::new(7), None));
    }

    #[test]
    fn a_screen_full_of_letters_is_drawn_in_time() {
        let mut count = cmf_wp2_ui::Count::default();
        let mut draft = Draft::new(7);
        draft.text = Text::of("Arrivo tra cinque minuti");
        draft.page = Page::Emoji; // the page with most to draw
        draw(&mut count, Status::Ready, "Luca", Some("Ci vediamo alle 18?"), &draft, None);
        // the SDK's guide: about 1.8 us a rectangle; a key must answer at once
        assert!(count.rects * 18 / 10 < 20_000, "{} rectangles", count.rects);
    }
}
