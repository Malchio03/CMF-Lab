//! The messages: the list of chats, one chat, and the replies to choose from.

use crate::glyphs::BODY;
use crate::link::{Link, Notice, Status};
use crate::paint::Ink;
use crate::ui::{ACCENT, Area, BACKGROUND, Look, MUTED, TEXT, WARNING, clear, header, line};
use crate::words;
use cmf_wp2_ui::{C, Rgb, Surface};
use cmflab_protocol::{
    AckResult, Action, CHATS_MAX, Message, NAME_MAX, PARTS_MAX, PREVIEW_MAX, QUICK_REPLY_MAX, REPLIES_MAX, TEXT_MAX,
    Text,
};

/// What the phone told about the chats.
pub struct Chats {
    lines: [Line; CHATS_MAX],
    count: usize,
    /// Whether the list has arrived: an empty list and no list yet look different.
    known: bool,
    open: Open,
    replies: [Text<QUICK_REPLY_MAX>; REPLIES_MAX],
    reply_count: usize,
    /// Whether the open chat takes a reply at all.
    takes_reply: bool,
}

#[derive(Clone, Copy)]
struct Line {
    /// 0 is never the number of a chat.
    chat: u16,
    name: Text<NAME_MAX>,
    preview: Text<PREVIEW_MAX>,
}

struct Open {
    chat: u16,
    name: Text<NAME_MAX>,
    text: Text<{ TEXT_MAX * PARTS_MAX }>,
}

/// What a message changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Nothing,
    Content,
    /// The chat on the screen does not exist any more.
    Gone,
}

impl Chats {
    pub const fn new() -> Self {
        const LINE: Line = Line { chat: 0, name: Text::new(), preview: Text::new() };
        Chats {
            lines: [LINE; CHATS_MAX],
            count: 0,
            known: false,
            open: Open { chat: 0, name: Text::new(), text: Text::new() },
            replies: [Text::new(); REPLIES_MAX],
            reply_count: 0,
            takes_reply: false,
        }
    }

    pub fn take(&mut self, message: &Message) -> Change {
        match *message {
            Message::NoChats => (self.count, self.known) = (0, true),
            Message::Chat(line) => {
                let index = usize::from(line.index);
                let Some(place) = self.lines.get_mut(index) else { return Change::Nothing };
                *place = Line { chat: line.chat, name: Text::of(line.name), preview: Text::of(line.preview) };
                // the lines come in order; until the last one is here, the list ends at the newest
                (self.count, self.known) = (index + 1, true);
            }
            Message::ChatGone { chat } if chat == self.open.chat => return Change::Gone,
            Message::ChatText { chat, part, text, .. } if chat == self.open.chat => {
                if part == 0 {
                    self.open.text = Text::new();
                }
                self.open.text.push(text);
            }
            Message::Replies(replies) => {
                self.takes_reply = replies.open;
                self.reply_count = replies.as_slice().len();
                for (place, text) in self.replies.iter_mut().zip(replies.as_slice()) {
                    place.set(text);
                }
            }
            _ => return Change::Nothing,
        }
        Change::Content
    }

    /// Opens a chat from the list. Its text comes from the phone.
    pub fn open(&mut self, chat: u16) {
        let name = self.lines().iter().find(|line| line.chat == chat).map(|line| line.name);
        self.open = Open { chat, name: name.unwrap_or_default(), text: Text::new() };
        (self.reply_count, self.takes_reply) = (0, false);
    }

    /// The name of the open chat.
    pub fn name(&self) -> &str {
        self.open.name.as_str()
    }

    /// The last line of the open chat: what a reply answers.
    pub fn question(&self) -> &str {
        self.open.text.as_str().rsplit('\n').next().unwrap_or_default()
    }

    /// The number of the open chat.
    pub fn current(&self) -> u16 {
        self.open.chat
    }

    /// The reply for the open chat, as the user reads it.
    pub fn reply(&self, index: usize) -> Option<Action> {
        self.replies().get(index).map(|text| Action::Reply { chat: self.open.chat, text: Text::of(text.as_str()) })
    }

    fn lines(&self) -> &[Line] {
        &self.lines[..self.count]
    }

    fn replies(&self) -> &[Text<QUICK_REPLY_MAX>] {
        &self.replies[..self.reply_count]
    }

    /// The button under a finger, below the text of the chat.
    pub fn way_at(&self, x: i32, y: i32) -> Option<Way> {
        self.ways().iter().find(|(_, area)| area.contains(x, y)).map(|(way, _)| *way)
    }

    fn ways(&self) -> &[(Way, Area)] {
        match (self.takes_reply, self.reply_count) {
            (false, _) => &[],
            (true, 0) => &ONLY_WRITE,
            (true, _) => &BOTH,
        }
    }

    /// The chat under a finger.
    pub fn chat_at(&self, x: i32, y: i32) -> Option<u16> {
        self.lines().iter().enumerate().find(|(row, _)| row_area(*row).contains(x, y)).map(|(_, line)| line.chat)
    }

    /// The reply under a finger.
    pub fn reply_at(&self, x: i32, y: i32) -> Option<usize> {
        (0..self.reply_count).find(|row| row_area(*row).contains(x, y))
    }
}

/// How to answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Quick,
    Write,
}

const WAY_Y: i32 = 388;
const ONLY_WRITE: [(Way, Area); 1] = [(Way::Write, Area { x: C, y: WAY_Y, w: 190, h: 50 })];
const BOTH: [(Way, Area); 2] = [
    (Way::Quick, Area { x: C - 74, y: WAY_Y, w: 138, h: 50 }),
    (Way::Write, Area { x: C + 74, y: WAY_Y, w: 138, h: 50 }),
];

/// The rows of the list and of the replies.
fn row_area(row: usize) -> Area {
    Area { x: C, y: 114 + 78 * row as i32, w: 330, h: 70 }
}

const LINES: usize = 9;
const LINE_H: i32 = 27;
const TEXT_Y: i32 = 88;
const TEXT_W: i32 = 330;
const NOTICE_Y: i32 = 340;

pub fn draw_list(s: &mut impl Surface, link: &Link, chats: &Chats, pressed: Option<u16>) {
    clear(s);
    header(s, link.status(), words::WHATSAPP);
    if link.status() == Status::Ready && chats.known && chats.count == 0 {
        line(s, C, words::NO_CHATS, 300, MUTED);
    }
    for (row, chat) in chats.lines().iter().enumerate() {
        let area = row_area(row);
        let Ink(text, fill) = area.fill(s, Look::Plain, 24, pressed == Some(chat.chat));
        let (x, w) = (C - area.w / 2 + 24, area.w - 48);
        BODY.fitted(s, x, area.y - 14, chat.name.as_str(), w, Ink(text, fill));
        BODY.fitted(s, x, area.y + 15, chat.preview.as_str(), w, Ink(MUTED, fill));
    }
}

pub fn draw_chat(s: &mut impl Surface, link: &Link, chats: &Chats, pressed: Option<Way>) {
    clear(s);
    header(s, link.status(), chats.name());
    let mut lines = [""; LINES];
    let count = BODY.wrap(chats.open.text.as_str(), TEXT_W, &mut lines);
    for (row, text) in lines[..count].iter().enumerate() {
        BODY.fitted(s, C - TEXT_W / 2, TEXT_Y + LINE_H * row as i32, text, TEXT_W, Ink(TEXT, BACKGROUND));
    }
    if let Some((notice, colour)) = notice(link) {
        line(s, NOTICE_Y, notice, 300, colour);
    }
    for &(way, area) in chats.ways() {
        let (label, look) = match way {
            Way::Quick => (words::QUICK, Look::Plain),
            Way::Write => (words::WRITE, Look::Main),
        };
        let look = if link.status() == Status::Ready { look } else { Look::Off };
        area.pill(s, label, look, pressed == Some(way));
    }
}

fn notice(link: &Link) -> Option<(&'static str, Rgb)> {
    Some(match link.notice()? {
        Notice::Busy => (words::BUSY, WARNING),
        Notice::Requested(_) => (words::SENDING, MUTED),
        Notice::Done(_) => (words::SENT, ACCENT),
        Notice::Unknown(_) => (words::MAYBE_SENT, WARNING),
        Notice::Refused(AckResult::NoTarget) => (words::CHAT_GONE, WARNING),
        Notice::Refused(_) => (words::NOT_SENT, WARNING),
    })
}

pub fn draw_replies(s: &mut impl Surface, link: &Link, chats: &Chats, pressed: Option<usize>) {
    clear(s);
    header(s, link.status(), chats.name());
    for (row, text) in chats.replies().iter().enumerate() {
        row_area(row).pill(s, text.as_str(), Look::Plain, pressed == Some(row));
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::link::tests::ready;
    use crate::ui::tests::assert_on_the_panel;
    use cmflab_protocol::{ChatLine, Replies};

    pub(crate) fn row_centre(row: usize) -> (i32, i32) {
        (C, row_area(row).y)
    }

    pub(crate) fn way_centre(way: Way) -> (i32, i32) {
        BOTH.iter().find(|(w, _)| *w == way).map(|(_, area)| (area.x, area.y)).unwrap()
    }

    fn full() -> Chats {
        let mut chats = Chats::new();
        let (name, preview) = ("W".repeat(NAME_MAX), "W".repeat(PREVIEW_MAX));
        for index in 0..4 {
            let line = ChatLine { index, count: 4, chat: 10 + u16::from(index), name: &name, preview: &preview };
            assert_eq!(chats.take(&Message::Chat(line)), Change::Content);
        }
        chats.open(10);
        let text = "W".repeat(TEXT_MAX);
        for part in 0..2 {
            chats.take(&Message::ChatText { chat: 10, part, parts: 2, text: &text });
        }
        chats.take(&Message::Replies(Replies::new(&["WWWWWWWWWWWWWWWWWWWWWWWW"; 4])));
        chats
    }

    #[test]
    fn the_fullest_screens_stay_on_the_round_panel() {
        let (link, mut chats) = (ready(), full());
        assert_on_the_panel(|s| draw_list(s, &link, &chats, Some(10)));
        assert_on_the_panel(|s| draw_chat(s, &link, &chats, Some(Way::Write)));
        assert_on_the_panel(|s| draw_replies(s, &link, &chats, Some(0)));
        chats.take(&Message::Replies(Replies::new(&[])));
        assert_on_the_panel(|s| draw_chat(s, &Link::new(), &chats, None));
    }

    #[test]
    fn writing_needs_no_quick_replies_but_a_chat_that_takes_an_answer() {
        let mut chats = full();
        assert_eq!(chats.way_at(C - 74, WAY_Y), Some(Way::Quick));
        assert_eq!(chats.way_at(C + 74, WAY_Y), Some(Way::Write));
        chats.take(&Message::Replies(Replies::new(&[])));
        assert_eq!(chats.way_at(C, WAY_Y), Some(Way::Write));
        chats.take(&Message::Replies(Replies::closed()));
        assert_eq!(chats.way_at(C, WAY_Y), None);
    }

    #[test]
    fn a_reply_answers_the_last_line() {
        let mut chats = full();
        chats.take(&Message::ChatText { chat: 10, part: 0, parts: 1, text: "Ada: chi porta il dolce?\nUgo: io" });
        assert_eq!(chats.question(), "Ugo: io");
    }

    #[test]
    fn a_shorter_list_replaces_a_longer_one() {
        let mut chats = full();
        let line = ChatLine { index: 0, count: 1, chat: 99, name: "Zoë", preview: "Sì" };
        chats.take(&Message::Chat(line));
        assert_eq!(chats.lines().len(), 1);
        assert_eq!(chats.chat_at(C, row_area(0).y), Some(99));
        assert_eq!(chats.chat_at(C, row_area(1).y), None);
        chats.take(&Message::NoChats);
        assert_eq!(chats.chat_at(C, row_area(0).y), None);
    }

    #[test]
    fn text_for_another_chat_is_not_shown() {
        let mut chats = full();
        chats.open(11);
        assert_eq!(chats.take(&Message::ChatText { chat: 10, part: 0, parts: 1, text: "late" }), Change::Nothing);
        assert_eq!(chats.take(&Message::ChatGone { chat: 10 }), Change::Nothing);
        assert_eq!(chats.open.text.as_str(), "");
        assert_eq!(chats.take(&Message::ChatGone { chat: 11 }), Change::Gone);
    }
}
