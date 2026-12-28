//! The messages: the list of chats, one chat, and the replies to choose from.

use crate::glyphs::BODY;
use crate::link::{Link, Notice, Status};
use crate::paint::Ink;
use crate::ui::{ACCENT, Area, BACKGROUND, Label, Look, MUTED, TEXT, WARNING, clear, header, line, number};
use crate::words;
use cmf_wp2_ui::{C, Rgb, Surface};
use cmflab_protocol::{
    AckResult, Action, CHATS_ON_PAGE, Message, NAME_MAX, PARTS_MAX, PREVIEW_MAX, QUICK_REPLY_MAX, REPLIES_MAX,
    TEXT_MAX, Text, Topic,
};

/// What the phone told about the chats.
pub struct Chats {
    /// One page of the list.
    lines: [Line; CHATS_ON_PAGE],
    count: usize,
    pages: Pages,
    /// Whether the list has arrived: an empty list and no list yet look different.
    known: bool,
    open: Open,
    replies: [Text<QUICK_REPLY_MAX>; REPLIES_MAX],
    reply_count: usize,
    /// Whether the open chat takes a reply at all.
    takes_reply: bool,
    /// Whether the phone said that it takes none.
    read_only: bool,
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
    pages: Pages,
    text: Text<{ TEXT_MAX * PARTS_MAX }>,
}

/// Where the user is in something that does not fit on the screen.
#[derive(Clone, Copy)]
struct Pages {
    /// The one that the user wants to see. Page 0 is the newest.
    wanted: u8,
    count: u8,
}

impl Pages {
    const FIRST: Pages = Pages { wanted: 0, count: 1 };

    fn turn(&mut self, pages: i32) -> bool {
        let wanted = (i32::from(self.wanted) + pages).clamp(0, i32::from(self.count) - 1) as u8;
        core::mem::replace(&mut self.wanted, wanted) != wanted
    }

    /// Whether this page is to be shown. Another one than the wanted is late, unless the wanted one is gone.
    fn accept(&mut self, page: u8, count: u8) -> bool {
        if page != self.wanted && self.wanted < count {
            return false;
        }
        *self = Pages { wanted: page, count };
        true
    }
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
            lines: [LINE; CHATS_ON_PAGE],
            count: 0,
            pages: Pages::FIRST,
            known: false,
            open: Open { chat: 0, name: Text::new(), pages: Pages::FIRST, text: Text::new() },
            replies: [Text::new(); REPLIES_MAX],
            reply_count: 0,
            takes_reply: false,
            read_only: false,
        }
    }

    pub fn take(&mut self, message: &Message) -> Change {
        match *message {
            Message::NoChats => (self.count, self.known, self.pages) = (0, true, Pages::FIRST),
            Message::Chat(line) => {
                const ON_PAGE: u8 = CHATS_ON_PAGE as u8;
                if !self.pages.accept(line.index / ON_PAGE, line.count.div_ceil(ON_PAGE)) {
                    return Change::Nothing;
                }
                let index = usize::from(line.index % ON_PAGE);
                let place = &mut self.lines[index];
                *place = Line { chat: line.chat, name: Text::of(line.name), preview: Text::of(line.preview) };
                // the lines come in order; until the last one is here, the list ends at the newest
                (self.count, self.known) = (index + 1, true);
            }
            Message::ChatGone { chat } if chat == self.open.chat => return Change::Gone,
            Message::ChatText { chat, page, pages, part, text, .. } if chat == self.open.chat => {
                if !self.open.pages.accept(page, pages) {
                    return Change::Nothing;
                }
                if part == 0 {
                    self.open.text = Text::new();
                }
                self.open.text.push(text);
            }
            Message::Replies(replies) => {
                (self.takes_reply, self.read_only) = (replies.open, !replies.open);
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
        self.open = Open { chat, name: name.unwrap_or_default(), pages: Pages::FIRST, text: Text::new() };
        (self.reply_count, self.takes_reply, self.read_only) = (0, false, false);
    }

    /// The list begins at the newest chat again.
    pub fn rewind(&mut self) {
        self.pages.wanted = 0;
    }

    /// Down the list, towards older chats.
    pub fn turn_list(&mut self, clicks: i32) -> bool {
        self.pages.turn(clicks)
    }

    /// Down the text, towards newer messages.
    pub fn turn_text(&mut self, clicks: i32) -> bool {
        self.open.pages.turn(-clicks)
    }

    /// Back to the newest messages, which a reply answers.
    pub fn show_newest(&mut self) {
        if core::mem::take(&mut self.open.pages.wanted) != 0 {
            self.open.text = Text::new(); // an old message must not look like the one that is answered
        }
    }

    pub fn list_topic(&self) -> Topic {
        Topic::Messages { page: self.pages.wanted }
    }

    pub fn chat_topic(&self) -> Topic {
        Topic::Chat { chat: self.open.chat, page: self.open.pages.wanted }
    }

    /// The name of the open chat.
    pub fn name(&self) -> &str {
        self.open.name.as_str()
    }

    /// The newest messages that fit, as lines: the user opened the chat for the last one.
    fn newest<'a>(&'a self, lines: &mut [&'a str; LINES + 1]) -> usize {
        let mut text = self.open.text.as_str();
        loop {
            let count = BODY.wrap(text, TEXT_W, lines);
            match text.split_once('\n') {
                _ if count <= LINES => return count,
                Some((_, newer)) => text = newer,
                None => return BODY.wrap(text, TEXT_W, &mut lines[..LINES]),
            }
        }
    }

    /// The last line of the open chat: what a reply answers.
    pub fn question(&self) -> &str {
        let text = self.open.text.as_str();
        &text[text.bytes().rposition(|b| b == b'\n').map_or(0, |at| at + 1)..]
    }

    /// The reply for the open chat, as the user reads it.
    pub fn reply(&self, index: usize) -> Option<Action> {
        let text = match index.checked_sub(REPLIES_MAX) {
            Some(emoji) => EMOJI.get(emoji)?,
            None => self.replies().get(index)?.as_str(),
        };
        Some(Action::Reply { chat: self.open.chat, text: Text::of(text) })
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

    /// The reply under a finger. The emoji come after the places of all texts.
    pub fn reply_at(&self, x: i32, y: i32) -> Option<usize> {
        self.answers().map(|(index, _)| index).find(|index| answer_area(*index).contains(x, y))
    }

    fn answers(&self) -> impl Iterator<Item = (usize, &str)> {
        let texts = self.replies().iter().map(Text::as_str).enumerate();
        texts.chain((REPLIES_MAX..).zip(EMOJI))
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

/// One tap sends them. The texts above them are the user's own, from the phone.
const EMOJI: [&str; 4] = ["👍", "❤", "😂", "🙏"];

fn answer_area(index: usize) -> Area {
    match index.checked_sub(REPLIES_MAX) {
        Some(emoji) => Area { x: C - 81 + 54 * emoji as i32, y: 412, w: 50, h: 46 },
        None => row_area(index),
    }
}

/// The rows of the list and of the replies.
fn row_area(row: usize) -> Area {
    Area { x: C, y: 114 + 78 * row as i32, w: 330, h: 70 }
}

const LINES: usize = 9;
const LINE_H: i32 = 27;
const TEXT_Y: i32 = 88;
const TEXT_W: i32 = 330;
const NOTICE_Y: i32 = 340;
const LIST_NOTICE_Y: i32 = 406;
const PAGE_Y: i32 = 436;

/// "2/5", if there is more than one page.
fn draw_page(s: &mut impl Surface, page: u8, count: u8) {
    if count > 1 {
        let mut text = Label::new();
        number(&mut text, page.into());
        text.push("/");
        number(&mut text, count.into());
        line(s, PAGE_Y, text.as_str(), 100, MUTED);
    }
}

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
    if let Some((notice, colour)) = failure(link) {
        line(s, LIST_NOTICE_Y, notice, 280, colour);
    }
    draw_page(s, chats.pages.wanted + 1, chats.pages.count);
}

pub fn draw_chat(s: &mut impl Surface, link: &Link, chats: &Chats, pressed: Option<Way>) {
    clear(s);
    header(s, link.status(), chats.name());
    let mut lines = [""; LINES + 1];
    let count = chats.newest(&mut lines);
    for (row, text) in lines[..count].iter().enumerate() {
        BODY.fitted(s, C - TEXT_W / 2, TEXT_Y + LINE_H * row as i32, text, TEXT_W, Ink(TEXT, BACKGROUND));
    }
    let about = |action: &Action| matches!(action, Action::Reply { chat, .. } if *chat == chats.open.chat);
    if let Some((notice, colour)) = link.notice(about).map(in_words).or_else(|| failure(link)) {
        line(s, NOTICE_Y, notice, 300, colour);
    }
    if chats.read_only {
        line(s, WAY_Y, words::READ_ONLY, 280, MUTED);
    }
    for &(way, area) in chats.ways() {
        let (label, look) = match way {
            Way::Quick => (words::QUICK, Look::Plain),
            Way::Write => (words::WRITE, Look::Main),
        };
        let look = if link.status() == Status::Ready { look } else { Look::Off };
        area.pill(s, label, look, pressed == Some(way));
    }
    // the last page is the newest: the text reads downwards
    let Pages { wanted, count } = chats.open.pages;
    draw_page(s, count - wanted, count);
}

/// Whatever the user looks at by then, they must hear that a reply did not arrive.
fn failure(link: &Link) -> Option<(&'static str, Rgb)> {
    link.notice(|action| matches!(action, Action::Reply { .. })).map(in_words).filter(|(_, colour)| *colour == WARNING)
}

fn in_words(notice: Notice) -> (&'static str, Rgb) {
    match notice {
        Notice::Busy => (words::BUSY, WARNING),
        Notice::Requested => (words::SENDING, MUTED),
        Notice::Done => (words::SENT, ACCENT),
        Notice::Unknown => (words::MAYBE_SENT, WARNING),
        Notice::Refused(AckResult::NoTarget) => (words::CHAT_GONE, WARNING),
        Notice::Refused(_) => (words::NOT_SENT, WARNING),
    }
}

pub fn draw_replies(s: &mut impl Surface, link: &Link, chats: &Chats, pressed: Option<usize>) {
    clear(s);
    header(s, link.status(), chats.name());
    let look = if link.status() == Status::Ready { Look::Plain } else { Look::Off };
    for (index, text) in chats.answers() {
        answer_area(index).pill(s, text, look, pressed == Some(index));
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::link::tests::{connected, ordered, ready};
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
            let line = ChatLine { index, count: 40, chat: 10 + u16::from(index), name: &name, preview: &preview };
            assert_eq!(chats.take(&Message::Chat(line)), Change::Content);
        }
        chats.open(10);
        let text = "W".repeat(TEXT_MAX);
        for part in 0..2 {
            chats.take(&Message::ChatText { chat: 10, page: 0, pages: 16, part, parts: 2, text: &text });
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
        chats.take(&Message::Replies(Replies::closed()));
        assert!(chats.read_only);
        assert_on_the_panel(|s| draw_chat(s, &link, &chats, None));
        chats.open(11);
        assert!(!chats.read_only, "not known yet");
    }

    #[test]
    fn an_emoji_is_an_answer_too() {
        let mut chats = full();
        chats.take(&Message::Replies(Replies::new(&["Sì"])));
        let sent = |x, y| chats.reply(chats.reply_at(x, y)?);
        assert_eq!(sent(C, 114), Some(Action::Reply { chat: 10, text: Text::of("Sì") }));
        assert_eq!(sent(C, 192), None, "no such text");
        assert_eq!(sent(C - 81, 412), Some(Action::Reply { chat: 10, text: Text::of("👍") }));
        assert_eq!(sent(C + 81, 412), Some(Action::Reply { chat: 10, text: Text::of("🙏") }));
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
        chats.take(&Message::ChatText {
            chat: 10,
            page: 0,
            pages: 1,
            part: 0,
            parts: 1,
            text: "Ada: chi porta il dolce?\nUgo: io",
        });
        assert_eq!(chats.question(), "Ugo: io");
    }

    #[test]
    fn of_many_messages_the_newest_are_shown() {
        let mut chats = full();
        let text = "Ciao\nCi sei?\nOh\nEhi\nAllora\nDai\nUffa\nBeh\nMah\nBoh\nOk\nVengo a prenderti alle otto?";
        chats.take(&Message::ChatText { chat: 10, page: 0, pages: 1, part: 0, parts: 1, text });
        let mut lines = [""; LINES + 1];
        let count = chats.newest(&mut lines);
        assert_eq!((count, lines[0], lines[LINES - 1]), (LINES, "Ehi", "Vengo a prenderti alle otto?"));
        let mut lines = [""; LINES + 1];
        chats.take(&Message::ChatText { chat: 10, page: 0, pages: 1, part: 0, parts: 1, text: "Ciao" });
        assert_eq!(chats.newest(&mut lines), 1);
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
    fn a_failure_is_told_everywhere_and_a_success_only_in_its_chat() {
        let reply = Action::Reply { chat: 11, text: Text::of("Ok") };
        for (result, elsewhere) in [(AckResult::Failed, true), (AckResult::Done, false)] {
            let (mut link, mut phone) = connected();
            let id = ordered(&mut link, &mut phone, reply, 0);
            link.receive(phone.say(Message::Ack { id, result }).as_bytes(), 0);
            assert!(link.notice(|action| *action == reply).is_some());
            assert_eq!(failure(&link).is_some(), elsewhere);
        }
    }

    #[test]
    fn text_for_another_chat_is_not_shown() {
        let mut chats = full();
        chats.open(11);
        assert_eq!(
            chats.take(&Message::ChatText { chat: 10, page: 0, pages: 1, part: 0, parts: 1, text: "late" }),
            Change::Nothing
        );
        assert_eq!(chats.take(&Message::ChatGone { chat: 10 }), Change::Nothing);
        assert_eq!(chats.open.text.as_str(), "");
        assert_eq!(chats.take(&Message::ChatGone { chat: 11 }), Change::Gone);
    }

    #[test]
    fn a_page_that_comes_late_is_not_shown_unless_the_wanted_one_is_gone() {
        let mut chats = full();
        assert!(!chats.turn_list(-1));
        assert!(chats.turn_list(2));
        assert_eq!(chats.list_topic(), Topic::Messages { page: 2 });
        let line = |index, count| Message::Chat(ChatLine { index, count, chat: 50, name: "Zoë", preview: "Sì" });
        assert_eq!(chats.take(&line(0, 16)), Change::Nothing);
        assert_eq!(chats.take(&line(8, 16)), Change::Content);
        assert_eq!(chats.chat_at(C, row_area(0).y), Some(50));
        // the list got shorter
        assert_eq!(chats.take(&line(4, 6)), Change::Content);
        assert_eq!(chats.list_topic(), Topic::Messages { page: 1 });
        assert!(!chats.turn_list(5));
        chats.rewind();
        assert_eq!(chats.list_topic(), Topic::Messages { page: 0 });
    }

    #[test]
    fn the_text_turns_upwards_to_older_messages() {
        let mut chats = full();
        assert!(!chats.turn_text(1), "the newest are shown first");
        assert!(chats.turn_text(-1));
        assert_eq!(chats.chat_topic(), Topic::Chat { chat: 10, page: 1 });
        let page = |page, text| Message::ChatText { chat: 10, page, pages: 3, part: 0, parts: 1, text };
        assert_eq!(chats.take(&page(0, "late")), Change::Nothing);
        assert_eq!(chats.take(&page(1, "older")), Change::Content);
        assert_eq!(chats.open.text.as_str(), "older");
        chats.open(10);
        assert_eq!(chats.chat_topic(), Topic::Chat { chat: 10, page: 0 });
    }

    /// The phone fills a page with 9 lines of 19 characters: core/TextPages.kt.
    #[test]
    fn a_page_from_the_phone_fits_without_losing_a_line() {
        let sentence = "QUANDO ARRIVI DAVANTI AL CINEMA MANDAMI UN MESSAGGIO COSÌ SCENDO SUBITO E ANDIAMO INSIEME A PRENDERE \
                        GLI ALTRI, MA RICORDATI DI PORTARE I BIGLIETTI PERCHÉ IO NON LI HO";
        let page: String = sentence.chars().take(9 * 19).collect();
        let mut lines = [""; LINES + 1];
        assert!(BODY.wrap(&page, TEXT_W, &mut lines) <= LINES);
    }
}
