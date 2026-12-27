//! What the encrypted bytes mean. Encryption has already refused strangers, but a decoder still trusts nothing: the
//! other side may run a different version, or have a bug.

use crate::{
    ARTIST_MAX, CHATS_MAX, NAME_MAX, PARTS_MAX, PLAIN_MAX, PREVIEW_MAX, Plain, REPLIES_MAX, REPLY_MAX, TEXT_MAX,
    TITLE_MAX, Text,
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

const TOPIC_CHAT: u8 = 4;
const REPLY: u8 = 5;

// The longest message of each kind has to fit.
const _: () = {
    assert!(1 + 1 + 1 + TITLE_MAX + 1 + ARTIST_MAX <= PLAIN_MAX);
    assert!(1 + 1 + 1 + 2 + 1 + NAME_MAX + 1 + PREVIEW_MAX <= PLAIN_MAX);
    assert!(1 + 2 + 1 + 1 + 1 + TEXT_MAX <= PLAIN_MAX);
    assert!(1 + 1 + REPLIES_MAX * (1 + REPLY_MAX) <= PLAIN_MAX);
};

/// What the watch shows, so that the phone sends that and nothing else.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Topic {
    /// Nothing the phone has to feed: the launcher, the settings.
    None,
    Music,
    /// The list of chats.
    Messages,
    Map,
    /// One chat, by the number that the phone gave it.
    Chat(u16),
}

/// What the user asked for. There is no toggle: see "Delivery rules" in the specification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Play,
    Pause,
    Next,
    Previous,
    /// Carries the text that the user saw, not its place in the list.
    Reply {
        chat: u16,
        text: Text<REPLY_MAX>,
    },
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlayerState<'a> {
    pub playback: Playback,
    pub title: &'a str,
    pub artist: &'a str,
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
    texts: [&'a str; REPLIES_MAX],
    count: usize,
}

impl<'a> Replies<'a> {
    /// Keeps the first [`REPLIES_MAX`].
    pub fn new(texts: &[&'a str]) -> Self {
        let mut new = Replies { texts: [""; REPLIES_MAX], count: texts.len().min(REPLIES_MAX) };
        new.texts[..new.count].copy_from_slice(&texts[..new.count]);
        new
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
    ChatText { chat: u16, part: u8, parts: u8, text: &'a str },
    /// Phone to watch.
    Replies(Replies<'a>),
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
                    Topic::Music => out.push(&[1]),
                    Topic::Messages => out.push(&[2]),
                    Topic::Map => out.push(&[3]),
                    Topic::Chat(chat) => {
                        out.push(&[TOPIC_CHAT]);
                        out.push(&chat.to_le_bytes());
                    }
                }
            }
            Message::Command { id, action } => {
                out.push(&[COMMAND]);
                out.push(&id.to_le_bytes());
                match action {
                    Action::Play => out.push(&[1]),
                    Action::Pause => out.push(&[2]),
                    Action::Next => out.push(&[3]),
                    Action::Previous => out.push(&[4]),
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
                out.push(&[PLAYER, state.playback as u8]);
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
            Message::ChatText { chat, part, parts, text } => {
                out.push(&[CHAT_TEXT]);
                out.push(&chat.to_le_bytes());
                out.push(&[part, parts]);
                push_text(&mut out, text, TEXT_MAX);
            }
            Message::Replies(replies) => {
                out.push(&[REPLIES, replies.count as u8]);
                for text in replies.as_slice() {
                    push_text(&mut out, text, REPLY_MAX);
                }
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
                playback: playback(bytes.byte()?)?,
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
                match bytes.place(PARTS_MAX)? {
                    (_, 0) => Message::ChatGone { chat },
                    (part, parts) => Message::ChatText { chat, part, parts, text: bytes.text(TEXT_MAX)? },
                }
            }
            REPLIES => {
                let count = usize::from(bytes.byte()?);
                let mut replies = Replies { count, ..Replies::default() };
                for text in replies.texts.get_mut(..count).ok_or(DecodeError::BadValue)? {
                    *text = bytes.reply()?;
                }
                Message::Replies(replies)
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

    fn id(&mut self) -> Result<u16, DecodeError> {
        let bytes = self.take(2)?;
        match u16::from_le_bytes([bytes[0], bytes[1]]) {
            0 => Err(DecodeError::BadId),
            id => Ok(id),
        }
    }

    fn topic(&mut self) -> Result<Topic, DecodeError> {
        Ok(match self.byte()? {
            0 => Topic::None,
            1 => Topic::Music,
            2 => Topic::Messages,
            3 => Topic::Map,
            TOPIC_CHAT => Topic::Chat(self.id()?),
            _ => return Err(DecodeError::BadValue),
        })
    }

    fn action(&mut self) -> Result<Action, DecodeError> {
        Ok(match self.byte()? {
            1 => Action::Play,
            2 => Action::Pause,
            3 => Action::Next,
            4 => Action::Previous,
            REPLY => Action::Reply { chat: self.id()?, text: Text::of(self.reply()?) },
            _ => return Err(DecodeError::BadValue),
        })
    }

    /// An index and the number of things it counts, which may be none.
    fn place(&mut self, max: usize) -> Result<(u8, u8), DecodeError> {
        let (index, count) = (self.byte()?, self.byte()?);
        let fits = usize::from(count) <= max && (index < count || (index, count) == (0, 0));
        if fits { Ok((index, count)) } else { Err(DecodeError::BadValue) }
    }

    fn reply(&mut self) -> Result<&'a str, DecodeError> {
        match self.text(REPLY_MAX)? {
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
        let state = PlayerState { playback: Playback::Playing, title: &title, artist: &artist };
        let plain = Message::Player(state).encode();

        let Ok(Message::Player(state)) = Message::decode(plain.as_bytes()) else { panic!("not a player") };
        assert_eq!(state.title, "a".repeat(TITLE_MAX - 1));
        assert_eq!(state.artist, "b".repeat(ARTIST_MAX));
    }

    fn samples() -> Vec<Plain> {
        let state = PlayerState { playback: Playback::Playing, title: "Perché", artist: "Mina" };
        let line = ChatLine { index: 0, count: 2, chat: 7, name: "Zoë", preview: "Sì" };
        [
            Message::Player(state),
            Message::Chat(line),
            Message::ChatText { chat: 7, part: 0, parts: 1, text: "Sì" },
            Message::Replies(Replies::new(&["Sì", "No"])),
            Message::Command { id: 1, action: Action::Reply { chat: 7, text: Text::of("Sì") } },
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
