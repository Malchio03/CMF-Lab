//! The messages: the list of chats, one chat, and the replies to choose from.

use crate::launcher::describe;
use crate::link::{Link, Notice, Status};
use crate::ui::{ACCENT, BACKGROUND, BUTTON, MUTED, Pill, TEXT, WARNING, clear, line};
use cmf_wp2_ui::{C, ONE, Surface, draw as shape, font};
use cmflab_protocol::{
    AckResult, Action, CHATS_MAX, Message, NAME_MAX, PARTS_MAX, PREVIEW_MAX, REPLIES_MAX, REPLY_MAX, TEXT_MAX, Text,
};

/// What the phone told about the chats.
pub struct Chats {
    lines: [Line; CHATS_MAX],
    count: usize,
    /// Whether the list has arrived: an empty list and no list yet look different.
    known: bool,
    open: Open,
    replies: [Text<REPLY_MAX>; REPLIES_MAX],
    reply_count: usize,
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
        self.reply_count = 0;
    }

    /// The number of the open chat.
    pub fn current(&self) -> u16 {
        self.open.chat
    }

    /// The reply for the open chat, as the user reads it.
    pub fn reply(&self, index: usize) -> Option<Action> {
        self.replies().get(index).map(|text| Action::Reply { chat: self.open.chat, text: *text })
    }

    fn lines(&self) -> &[Line] {
        &self.lines[..self.count]
    }

    fn replies(&self) -> &[Text<REPLY_MAX>] {
        &self.replies[..self.reply_count]
    }

    /// The phone sends no replies for a chat that does not take them.
    pub fn can_reply(&self) -> bool {
        self.reply_count > 0
    }

    /// The chat under a finger.
    pub fn chat_at(&self, x: i32, y: i32) -> Option<u16> {
        self.lines().iter().enumerate().find(|(row, _)| row_pill(*row).contains(x, y)).map(|(_, line)| line.chat)
    }

    /// The reply under a finger.
    pub fn reply_at(&self, x: i32, y: i32) -> Option<usize> {
        (0..self.reply_count).find(|row| row_pill(*row).contains(x, y))
    }
}

/// The rows of the list and of the replies.
fn row_pill(row: usize) -> Pill {
    Pill { y: 126 + 78 * row as i32, w: 330, h: 70 }
}

/// Opens the replies, below the text of a chat.
pub const REPLY: Pill = Pill { y: 392, w: 180, h: 54 };

const LINES: usize = 9;
const LINE_H: i32 = 27;
const TEXT_Y: i32 = 98;
const TEXT_W: i32 = 330;
const NOTICE_Y: i32 = 342;

pub fn draw_list(s: &mut impl Surface, link: &Link, chats: &Chats, pressed: Option<u16>) {
    clear(s);
    heading(s, link, "Messages");
    if link.status() == Status::Ready && chats.known && chats.count == 0 {
        line(s, C - font::HEIGHT / 2, "No new messages", 300, MUTED);
    }
    for (row, chat) in chats.lines().iter().enumerate() {
        let pill = row_pill(row);
        let fill = if pressed == Some(chat.chat) { BUTTON.mix(TEXT, ONE / 4) } else { BUTTON };
        shape::rrect(s, C - pill.w / 2, pill.y - pill.h / 2, pill.w, pill.h, 24, fill, BACKGROUND);
        let (x, w) = (C - pill.w / 2 + 24, pill.w - 48);
        font::fitted(s, x, pill.y - 26, chat.name.as_str(), w, ACCENT.rgb565());
        font::fitted(s, x, pill.y + 4, chat.preview.as_str(), w, TEXT.rgb565());
    }
}

pub fn draw_chat(s: &mut impl Surface, link: &Link, chats: &Chats, pressed: bool) {
    clear(s);
    heading(s, link, chats.open.name.as_str());
    let mut lines = [""; LINES];
    let count = font::wrap(chats.open.text.as_str(), TEXT_W, &mut lines);
    for (row, text) in lines[..count].iter().enumerate() {
        font::fitted(s, C - TEXT_W / 2, TEXT_Y + LINE_H * row as i32, text, TEXT_W, TEXT.rgb565());
    }
    let notice = match link.notice() {
        Some(Notice::Busy) => ("Busy, try again", WARNING),
        Some(Notice::Requested(Action::Reply { .. })) => ("Sending the reply", MUTED),
        // the messenger has it; whether it reached the other person, only the messenger knows
        Some(Notice::Done(Action::Reply { .. })) => ("Reply handed to the messenger", ACCENT),
        Some(Notice::Unknown(Action::Reply { .. })) => ("No answer: check on the phone", WARNING),
        Some(Notice::Refused(AckResult::NoTarget)) => ("The chat is gone", WARNING),
        Some(Notice::Refused(_)) => ("The phone could not reply", WARNING),
        _ => ("", MUTED),
    };
    line(s, NOTICE_Y, notice.0, 310, notice.1);
    if chats.can_reply() && link.status() == Status::Ready {
        REPLY.draw(s, "Reply", "", pressed);
    }
}

pub fn draw_replies(s: &mut impl Surface, link: &Link, chats: &Chats, pressed: Option<usize>) {
    clear(s);
    heading(s, link, chats.open.name.as_str());
    for (row, text) in chats.replies().iter().enumerate() {
        row_pill(row).draw(s, text.as_str(), "", pressed == Some(row));
    }
}

/// The title, or what is wrong with the connection.
fn heading(s: &mut impl Surface, link: &Link, title: &str) {
    match link.status() {
        Status::Ready => line(s, 52, title, 240, ACCENT),
        status => {
            let (text, colour) = describe(status);
            line(s, 52, text, 240, colour);
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::ui::tests::assert_on_the_panel;
    use cmflab_protocol::{ChatLine, Replies};

    pub(crate) fn row_centre(row: usize) -> (i32, i32) {
        (C, row_pill(row).y)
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
        let (link, chats) = (Link::new(), full());
        assert_on_the_panel(|s| draw_list(s, &link, &chats, Some(10)));
        assert_on_the_panel(|s| draw_chat(s, &link, &chats, true));
        assert_on_the_panel(|s| draw_replies(s, &link, &chats, Some(0)));
        assert_on_the_panel(|s| REPLY.draw(s, "Reply", "", false));
    }

    #[test]
    fn a_shorter_list_replaces_a_longer_one() {
        let mut chats = full();
        let line = ChatLine { index: 0, count: 1, chat: 99, name: "Zoë", preview: "Sì" };
        chats.take(&Message::Chat(line));
        assert_eq!(chats.lines().len(), 1);
        assert_eq!(chats.chat_at(C, row_pill(0).y), Some(99));
        assert_eq!(chats.chat_at(C, row_pill(1).y), None);
        chats.take(&Message::NoChats);
        assert_eq!(chats.chat_at(C, row_pill(0).y), None);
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
