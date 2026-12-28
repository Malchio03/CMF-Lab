//! What the encrypted bytes mean. Encryption has already refused strangers, but a decoder still trusts nothing: the
//! other side may run a different version, or have a bug.

use crate::{
    ARTIST_MAX, CHATS_MAX, COVER_PART_LEN, COVER_PARTS, MAP_PARTS_MAX, NAME_MAX, PAGES_MAX, PARTS_MAX, PLAIN_MAX,
    PREVIEW_MAX, Plain, QUICK_REPLY_MAX, REPLIES_MAX, REPLY_MAX, STREET_MAX, TEXT_MAX, TITLE_MAX, Text,
};

const SYNC: u8 = 0x01;
const COMMAND: u8 = 0x02;
const PING: u8 = 0x03;
const ACK: u8 = 0x81;
const PONG: u8 = 0x82;
const PLAYER: u8 = 0x83;
const CHAT: u8 = 0x84;
const CHAT_TEXT: u8 = 0x85;
const REPLIES: u8 = 0x86;
const DIRECTIONS: u8 = 0x87;
const MAP: u8 = 0x88;
const COVER: u8 = 0x89;

const TOPIC_MUSIC: u8 = 1;
const TOPIC_MESSAGES: u8 = 2;
const TOPIC_CHAT: u8 = 4;
const TOPIC_COVER: u8 = 5;

const REPLY: u8 = 5;
const VOLUME: u8 = 6;
const END_TRIP: u8 = 7;

/// The volume of a player whose volume cannot be changed.
const VOLUME_FIXED: u8 = 0xFF;

// The longest message of each kind has to fit.
const _: () = {
    assert!(1 + 4 + 2 * 2 + 1 + TITLE_MAX + 1 + ARTIST_MAX <= PLAIN_MAX);
    assert!(1 + 2 + 1 + 2 + 1 + REPLY_MAX <= PLAIN_MAX);
    assert!(1 + 1 + 1 + 2 + 1 + NAME_MAX + 1 + PREVIEW_MAX <= PLAIN_MAX);
    assert!(1 + 2 + 2 + 2 + 1 + TEXT_MAX <= PLAIN_MAX);
    assert!(1 + 2 + 2 + COVER_PART_LEN <= PLAIN_MAX);
    assert!(1 + 1 + 1 + REPLIES_MAX * (1 + QUICK_REPLY_MAX) <= PLAIN_MAX);
};

/// What the watch shows, so that the phone sends that and nothing else.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Topic {
    /// Nothing the phone has to feed: the launcher, the settings.
    None,
    Music(PlayerId),
    /// A page of the list of chats.
    Messages {
        page: u8,
    },
    Map,
    /// A page of one chat, by the number that the phone gave it. Page 0 has the newest messages.
    Chat {
        chat: u16,
        page: u8,
    },
    /// A player and the picture of its track, from this part on.
    Cover {
        player: PlayerId,
        part: u8,
    },
}

/// The players that the watch knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayerId {
    Spotify = 1,
    Metrolist = 2,
}

/// There is no toggle: see "Delivery rules" in the specification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Play = 1,
    Pause = 2,
    Next = 3,
    Previous = 4,
}

/// What the user asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Music(PlayerId, Control),
    /// From 0 to 100.
    Volume(PlayerId, u8),
    /// Carries the text that the user saw, not its place in the list.
    Reply {
        chat: u16,
        text: Text<REPLY_MAX>,
    },
    EndTrip,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AckResult {
    Done = 0,
    Unsupported = 1,
    /// Nothing to act on: no player, or the conversation is gone.
    NoTarget = 2,
    Failed = 3,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Playback {
    /// No app on the phone has anything to play.
    #[default]
    None = 0,
    Paused = 1,
    Playing = 2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerState<'a> {
    pub player: PlayerId,
    pub playback: Playback,
    /// From 0 to 100, or `None` if it cannot be changed.
    pub volume: Option<u8>,
    /// How fast the position moves, in tenths; 0 stands still.
    pub speed: u8,
    /// Seconds.
    pub position: u16,
    /// Seconds, or 0 if it is unknown.
    pub duration: u16,
    pub title: &'a str,
    pub artist: &'a str,
}

impl PlayerState<'_> {
    /// A player that has nothing to play.
    pub const fn none(player: PlayerId) -> Self {
        let (volume, playback) = (None, Playback::None);
        PlayerState { player, playback, volume, speed: 0, position: 0, duration: 0, title: "", artist: "" }
    }
}

pub const MINUTES_UNKNOWN: u16 = u16::MAX;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Navigation {
    /// No destination.
    #[default]
    Idle = 0,
    Searching = 1,
    Underway = 2,
    OffRoute = 3,
    Arrived = 4,
    Failed = 5,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Turn {
    #[default]
    Straight = 0,
    SlightLeft = 1,
    Left = 2,
    SharpLeft = 3,
    SlightRight = 4,
    Right = 5,
    SharpRight = 6,
    UTurn = 7,
    Roundabout = 8,
    Arrive = 9,
    /// The phone does not know it; `street` then has all there is to say.
    Unknown = 10,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Directions<'a> {
    pub state: Navigation,
    pub turn: Turn,
    /// Metres to the turn, and to the destination. A distance of 0 is "here", or unknown.
    pub distance: u16,
    pub remaining: u32,
    /// [`MINUTES_UNKNOWN`] if the phone cannot tell.
    pub minutes: u16,
    pub street: &'a str,
}

/// The lines of a map, still as they came: one byte with the number of points, then the points.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lines<'a>(&'a [u8]);

const ROUTE: u8 = 0x80;

impl<'a> Lines<'a> {
    pub fn parse(bytes: &'a [u8]) -> Result<Self, DecodeError> {
        let mut rest = Reader(bytes);
        while !rest.0.is_empty() {
            let points = usize::from(rest.byte()? & !ROUTE);
            if points < 2 {
                return Err(DecodeError::BadValue);
            }
            rest.take(2 * points)?;
        }
        Ok(Lines(bytes))
    }

    pub fn as_bytes(&self) -> &'a [u8] {
        self.0
    }

    /// Whether each line is the route, and its points.
    pub fn iter(&self) -> impl Iterator<Item = (bool, impl Iterator<Item = (i8, i8)> + 'a)> + 'a {
        let mut rest = self.0;
        core::iter::from_fn(move || {
            let (&head, after) = rest.split_first()?;
            let (points, after) = after.split_at_checked(2 * usize::from(head & !ROUTE))?;
            rest = after;
            Some((head & ROUTE != 0, points.as_chunks().0.iter().map(|&[x, y]| (x as i8, y as i8))))
        })
    }
}

/// One line in the list of chats.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChatLine<'a> {
    pub index: u8,
    pub count: u8,
    pub chat: u16,
    pub name: &'a str,
    pub preview: &'a str,
}

/// What the user can answer with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Replies<'a> {
    /// Whether the chat takes a reply. If so there can still be none to choose from.
    pub open: bool,
    texts: [&'a str; REPLIES_MAX],
    count: usize,
}

impl<'a> Replies<'a> {
    /// For a chat that takes a reply. Keeps the first [`REPLIES_MAX`].
    pub fn new(texts: &[&'a str]) -> Self {
        let mut new = Replies { open: true, texts: [""; REPLIES_MAX], count: texts.len().min(REPLIES_MAX) };
        new.texts[..new.count].copy_from_slice(&texts[..new.count]);
        new
    }

    /// For a chat that takes none.
    pub fn closed() -> Self {
        Replies::default()
    }

    pub fn as_slice(&self) -> &[&'a str] {
        &self.texts[..self.count]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Message<'a> {
    /// Watch to phone: send me the present state of this topic, then its changes.
    Sync(Topic),
    /// Watch to phone.
    Command { id: u16, action: Action },
    /// Watch to phone: are you still there?
    Ping,
    /// Phone to watch.
    Ack { id: u16, result: AckResult },
    /// Phone to watch.
    Pong,
    /// Phone to watch.
    Player(PlayerState<'a>),
    /// Phone to watch: the list of chats is empty.
    NoChats,
    /// Phone to watch.
    Chat(ChatLine<'a>),
    /// Phone to watch: the chat the watch shows does not exist any more.
    ChatGone { chat: u16 },
    /// Phone to watch.
    ChatText { chat: u16, page: u8, pages: u8, part: u8, parts: u8, text: &'a str },
    /// Phone to watch.
    Replies(Replies<'a>),
    /// Phone to watch.
    Directions(Directions<'a>),
    /// Phone to watch. No parts at all are an empty map.
    Map { part: u8, parts: u8, lines: Lines<'a> },
    /// Phone to watch: the track has no picture.
    NoCover,
    /// Phone to watch. Another picture has another number.
    Cover { number: u16, part: u8, squares: &'a [u8; COVER_PART_LEN] },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeError {
    UnknownKind,
    BadId,
    BadLength,
    BadValue,
    BadText,
}

impl<'a> Message<'a> {
    /// Texts longer than the protocol allows are cut at a character boundary.
    pub fn encode(&self) -> Plain {
        let mut out = Plain::new();
        match *self {
            Message::Sync(topic) => {
                out.push(&[SYNC]);
                match topic {
                    Topic::None => out.push(&[0]),
                    Topic::Music(player) => out.push(&[TOPIC_MUSIC, player as u8]),
                    Topic::Messages { page } => out.push(&[TOPIC_MESSAGES, page]),
                    Topic::Map => out.push(&[3]),
                    Topic::Chat { chat, page } => {
                        out.push(&[TOPIC_CHAT]);
                        out.push(&chat.to_le_bytes());
                        out.push(&[page]);
                    }
                    Topic::Cover { player, part } => out.push(&[TOPIC_COVER, player as u8, part]),
                }
            }
            Message::Command { id, action } => {
                out.push(&[COMMAND]);
                out.push(&id.to_le_bytes());
                match action {
                    Action::Music(player, control) => out.push(&[control as u8, player as u8]),
                    Action::Volume(player, level) => out.push(&[VOLUME, player as u8, level]),
                    Action::EndTrip => out.push(&[END_TRIP]),
                    Action::Reply { chat, text } => {
                        out.push(&[REPLY]);
                        out.push(&chat.to_le_bytes());
                        push_text(&mut out, text.as_str(), REPLY_MAX);
                    }
                }
            }
            Message::Ping => out.push(&[PING]),
            Message::Ack { id, result } => {
                out.push(&[ACK]);
                out.push(&id.to_le_bytes());
                out.push(&[result as u8]);
            }
            Message::Pong => out.push(&[PONG]),
            Message::Player(state) => {
                out.push(&[PLAYER, state.player as u8, state.playback as u8]);
                out.push(&[state.volume.unwrap_or(VOLUME_FIXED), state.speed]);
                out.push(&state.position.to_le_bytes());
                out.push(&state.duration.to_le_bytes());
                push_text(&mut out, state.title, TITLE_MAX);
                push_text(&mut out, state.artist, ARTIST_MAX);
            }
            Message::NoChats => out.push(&[CHAT, 0, 0]),
            Message::Chat(line) => {
                out.push(&[CHAT, line.index, line.count]);
                out.push(&line.chat.to_le_bytes());
                push_text(&mut out, line.name, NAME_MAX);
                push_text(&mut out, line.preview, PREVIEW_MAX);
            }
            Message::ChatGone { chat } => {
                out.push(&[CHAT_TEXT]);
                out.push(&chat.to_le_bytes());
                out.push(&[0, 0]);
            }
            Message::ChatText { chat, page, pages, part, parts, text } => {
                out.push(&[CHAT_TEXT]);
                out.push(&chat.to_le_bytes());
                out.push(&[page, pages, part, parts]);
                push_text(&mut out, text, TEXT_MAX);
            }
            Message::Replies(replies) => {
                out.push(&[REPLIES, replies.open.into(), replies.count as u8]);
                for text in replies.as_slice() {
                    push_text(&mut out, text, QUICK_REPLY_MAX);
                }
            }
            Message::Directions(d) => {
                out.push(&[DIRECTIONS, d.state as u8, d.turn as u8]);
                out.push(&d.distance.to_le_bytes());
                out.push(&d.remaining.to_le_bytes());
                out.push(&d.minutes.to_le_bytes());
                push_text(&mut out, d.street, STREET_MAX);
            }
            Message::Map { part, parts, lines } => {
                out.push(&[MAP, part, parts]);
                out.push(lines.0);
            }
            Message::NoCover => out.push(&[COVER, 0, 0]),
            Message::Cover { number, part, squares } => {
                out.push(&[COVER, part, COVER_PARTS as u8]);
                out.push(&number.to_le_bytes());
                out.push(squares);
            }
        }
        out
    }

    pub fn decode(bytes: &'a [u8]) -> Result<Self, DecodeError> {
        let mut bytes = Reader(bytes);
        let message = match bytes.byte()? {
            SYNC => Message::Sync(bytes.topic()?),
            COMMAND => Message::Command { id: bytes.id()?, action: bytes.action()? },
            PING => Message::Ping,
            ACK => Message::Ack { id: bytes.id()?, result: ack_result(bytes.byte()?)? },
            PONG => Message::Pong,
            PLAYER => Message::Player(PlayerState {
                player: bytes.player()?,
                playback: playback(bytes.byte()?)?,
                volume: match bytes.byte()? {
                    VOLUME_FIXED => None,
                    level => Some(volume(level)?),
                },
                speed: bytes.byte()?,
                position: bytes.u16()?,
                duration: bytes.u16()?,
                title: bytes.text(TITLE_MAX)?,
                artist: bytes.text(ARTIST_MAX)?,
            }),
            CHAT => match bytes.place(CHATS_MAX)? {
                (_, 0) => Message::NoChats,
                (index, count) => Message::Chat(ChatLine {
                    index,
                    count,
                    chat: bytes.id()?,
                    name: bytes.text(NAME_MAX)?,
                    preview: bytes.text(PREVIEW_MAX)?,
                }),
            },
            CHAT_TEXT => {
                let chat = bytes.id()?;
                match bytes.place(PAGES_MAX)? {
                    (_, 0) => Message::ChatGone { chat },
                    (page, pages) => match bytes.place(PARTS_MAX)? {
                        (_, 0) => return Err(DecodeError::BadValue),
                        (part, parts) => {
                            Message::ChatText { chat, page, pages, part, parts, text: bytes.text(TEXT_MAX)? }
                        }
                    },
                }
            }
            REPLIES => {
                let (open, count) = (bytes.byte()?, usize::from(bytes.byte()?));
                if open > 1 || (open == 0 && count > 0) {
                    return Err(DecodeError::BadValue);
                }
                let mut replies = Replies { open: open == 1, count, ..Replies::default() };
                for text in replies.texts.get_mut(..count).ok_or(DecodeError::BadValue)? {
                    *text = bytes.reply(QUICK_REPLY_MAX)?;
                }
                Message::Replies(replies)
            }
            DIRECTIONS => Message::Directions(Directions {
                state: navigation(bytes.byte()?)?,
                turn: turn(bytes.byte()?)?,
                distance: bytes.u16()?,
                remaining: u32::from(bytes.u16()?) | u32::from(bytes.u16()?) << 16,
                minutes: bytes.u16()?,
                street: bytes.text(STREET_MAX)?,
            }),
            MAP => {
                let (part, parts) = bytes.place(MAP_PARTS_MAX)?;
                let lines = if parts == 0 { Lines::default() } else { Lines::parse(bytes.take(bytes.0.len())?)? };
                if parts > 0 && lines.0.is_empty() {
                    return Err(DecodeError::BadLength);
                }
                Message::Map { part, parts, lines }
            }
            COVER => {
                let (part, parts) = bytes.place(COVER_PARTS)?;
                match usize::from(parts) {
                    0 => Message::NoCover,
                    COVER_PARTS => {
                        let number = bytes.u16()?;
                        let (squares, rest) = bytes.0.split_first_chunk().ok_or(DecodeError::BadLength)?;
                        bytes.0 = rest;
                        Message::Cover { number, part, squares }
                    }
                    _ => return Err(DecodeError::BadValue),
                }
            }
            _ => return Err(DecodeError::UnknownKind),
        };
        if bytes.0.is_empty() { Ok(message) } else { Err(DecodeError::BadLength) }
    }
}

fn push_text(out: &mut Plain, text: &str, max: usize) {
    let text = &text[..text.floor_char_boundary(max)];
    out.push(&[text.len() as u8]);
    out.push(text.as_bytes());
}

fn ack_result(byte: u8) -> Result<AckResult, DecodeError> {
    Ok(match byte {
        0 => AckResult::Done,
        1 => AckResult::Unsupported,
        2 => AckResult::NoTarget,
        3 => AckResult::Failed,
        _ => return Err(DecodeError::BadValue),
    })
}

fn volume(byte: u8) -> Result<u8, DecodeError> {
    if byte <= 100 { Ok(byte) } else { Err(DecodeError::BadValue) }
}

fn navigation(byte: u8) -> Result<Navigation, DecodeError> {
    use Navigation::*;
    let all = [Idle, Searching, Underway, OffRoute, Arrived, Failed];
    all.get(usize::from(byte)).copied().ok_or(DecodeError::BadValue)
}

fn turn(byte: u8) -> Result<Turn, DecodeError> {
    use Turn::*;
    let all =
        [Straight, SlightLeft, Left, SharpLeft, SlightRight, Right, SharpRight, UTurn, Roundabout, Arrive, Unknown];
    all.get(usize::from(byte)).copied().ok_or(DecodeError::BadValue)
}

fn playback(byte: u8) -> Result<Playback, DecodeError> {
    Ok(match byte {
        0 => Playback::None,
        1 => Playback::Paused,
        2 => Playback::Playing,
        _ => return Err(DecodeError::BadValue),
    })
}

/// Takes fields off the front of a message; running past the end is `BadLength`.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], DecodeError> {
        let (taken, rest) = self.0.split_at_checked(n).ok_or(DecodeError::BadLength)?;
        self.0 = rest;
        Ok(taken)
    }

    fn byte(&mut self) -> Result<u8, DecodeError> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<u16, DecodeError> {
        let bytes = self.take(2)?;
        Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
    }

    fn id(&mut self) -> Result<u16, DecodeError> {
        match self.u16()? {
            0 => Err(DecodeError::BadId),
            id => Ok(id),
        }
    }

    fn topic(&mut self) -> Result<Topic, DecodeError> {
        Ok(match self.byte()? {
            0 => Topic::None,
            TOPIC_MUSIC => Topic::Music(self.player()?),
            TOPIC_MESSAGES => Topic::Messages { page: self.byte()? },
            3 => Topic::Map,
            TOPIC_CHAT => Topic::Chat { chat: self.id()?, page: self.byte()? },
            TOPIC_COVER => Topic::Cover { player: self.player()?, part: self.byte()? },
            _ => return Err(DecodeError::BadValue),
        })
    }

    fn action(&mut self) -> Result<Action, DecodeError> {
        let control = match self.byte()? {
            1 => Control::Play,
            2 => Control::Pause,
            3 => Control::Next,
            4 => Control::Previous,
            REPLY => return Ok(Action::Reply { chat: self.id()?, text: Text::of(self.reply(REPLY_MAX)?) }),
            VOLUME => return Ok(Action::Volume(self.player()?, volume(self.byte()?)?)),
            END_TRIP => return Ok(Action::EndTrip),
            _ => return Err(DecodeError::BadValue),
        };
        Ok(Action::Music(self.player()?, control))
    }

    fn player(&mut self) -> Result<PlayerId, DecodeError> {
        match self.byte()? {
            1 => Ok(PlayerId::Spotify),
            2 => Ok(PlayerId::Metrolist),
            _ => Err(DecodeError::BadValue),
        }
    }

    /// An index and the number of things it counts, which may be none.
    fn place(&mut self, max: usize) -> Result<(u8, u8), DecodeError> {
        let (index, count) = (self.byte()?, self.byte()?);
        let fits = usize::from(count) <= max && (index < count || (index, count) == (0, 0));
        if fits { Ok((index, count)) } else { Err(DecodeError::BadValue) }
    }

    fn reply(&mut self, max: usize) -> Result<&'a str, DecodeError> {
        match self.text(max)? {
            "" => Err(DecodeError::BadLength),
            text => Ok(text),
        }
    }

    fn text(&mut self, max: usize) -> Result<&'a str, DecodeError> {
        let len = usize::from(self.byte()?);
        if len > max {
            return Err(DecodeError::BadLength);
        }
        core::str::from_utf8(self.take(len)?).map_err(|_| DecodeError::BadText)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_texts_are_cut_at_a_character_boundary() {
        // one byte short of the limit, then a two-byte character
        let title = "a".repeat(TITLE_MAX - 1) + "è";
        let artist = "b".repeat(100);
        let state = PlayerState { title: &title, artist: &artist, ..PlayerState::none(PlayerId::Spotify) };
        let plain = Message::Player(state).encode();

        let Ok(Message::Player(state)) = Message::decode(plain.as_bytes()) else { panic!("not a player") };
        assert_eq!(state.title, "a".repeat(TITLE_MAX - 1));
        assert_eq!(state.artist, "b".repeat(ARTIST_MAX));
    }

    fn samples() -> Vec<Plain> {
        let state = PlayerState { title: "Perché", artist: "Mina", ..PlayerState::none(PlayerId::Metrolist) };
        let line = ChatLine { index: 0, count: 2, chat: 7, name: "Zoë", preview: "Sì" };
        [
            Message::Player(state),
            Message::Chat(line),
            Message::ChatText { chat: 7, page: 0, pages: 1, part: 0, parts: 1, text: "Sì" },
            Message::Replies(Replies::new(&["Sì", "No"])),
            Message::Directions(Directions { street: "Via Nicolò", ..Directions::default() }),
            Message::Map { part: 0, parts: 1, lines: Lines(&[0x82, 0, 0, 5, 250]) },
            Message::Command { id: 1, action: Action::Reply { chat: 7, text: Text::of("Sì") } },
            Message::Command { id: 1, action: Action::Music(PlayerId::Spotify, Control::Next) },
            Message::Command { id: 1, action: Action::Volume(PlayerId::Metrolist, 40) },
        ]
        .map(|m| m.encode())
        .to_vec()
    }

    #[test]
    fn every_truncation_of_a_message_is_refused() {
        for plain in samples() {
            for len in 0..plain.as_bytes().len() {
                assert!(Message::decode(&plain.as_bytes()[..len]).is_err(), "{len} bytes were accepted");
            }
        }
    }

    #[test]
    fn changing_any_single_byte_never_panics() {
        for plain in samples() {
            for at in 0..plain.as_bytes().len() {
                for value in 0..=u8::MAX {
                    let mut bytes = plain.as_bytes().to_vec();
                    bytes[at] = value;
                    let _ = Message::decode(&bytes);
                }
            }
        }
    }
}
