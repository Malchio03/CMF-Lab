//! What the encrypted bytes mean. Encryption has already refused strangers, but a decoder still trusts nothing: the
//! other side may run a different version, or have a bug.

use crate::{ARTIST_MAX, PLAIN_MAX, Plain, TITLE_MAX};

const SYNC: u8 = 0x01;
const COMMAND: u8 = 0x02;
const PING: u8 = 0x03;
const ACK: u8 = 0x81;
const PONG: u8 = 0x82;
const PLAYER: u8 = 0x83;

// The longest message, a PLAYER with full texts, has to fit.
const _: () = assert!(1 + 1 + 1 + TITLE_MAX + 1 + ARTIST_MAX <= PLAIN_MAX);

/// What the watch shows, so that the phone sends that and nothing else.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Topic {
    /// Nothing the phone has to feed: the launcher, the settings.
    None = 0,
    Music = 1,
    Messages = 2,
    Map = 3,
}

/// What the user asked for. There is no toggle: see "Delivery rules" in the specification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Play = 1,
    Pause = 2,
    Next = 3,
    Previous = 4,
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
            Message::Sync(topic) => out.push(&[SYNC, topic as u8]),
            Message::Command { id, action } => {
                out.push(&[COMMAND]);
                out.push(&id.to_le_bytes());
                out.push(&[action as u8]);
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
        }
        out
    }

    pub fn decode(bytes: &'a [u8]) -> Result<Self, DecodeError> {
        let mut bytes = Reader(bytes);
        let message = match bytes.byte()? {
            SYNC => Message::Sync(topic(bytes.byte()?)?),
            COMMAND => Message::Command { id: bytes.id()?, action: action(bytes.byte()?)? },
            PING => Message::Ping,
            ACK => Message::Ack { id: bytes.id()?, result: ack_result(bytes.byte()?)? },
            PONG => Message::Pong,
            PLAYER => Message::Player(PlayerState {
                playback: playback(bytes.byte()?)?,
                title: bytes.text(TITLE_MAX)?,
                artist: bytes.text(ARTIST_MAX)?,
            }),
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

fn topic(byte: u8) -> Result<Topic, DecodeError> {
    Ok(match byte {
        0 => Topic::None,
        1 => Topic::Music,
        2 => Topic::Messages,
        3 => Topic::Map,
        _ => return Err(DecodeError::BadValue),
    })
}

fn action(byte: u8) -> Result<Action, DecodeError> {
    Ok(match byte {
        1 => Action::Play,
        2 => Action::Pause,
        3 => Action::Next,
        4 => Action::Previous,
        _ => return Err(DecodeError::BadValue),
    })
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

    #[test]
    fn every_truncation_of_a_message_is_refused() {
        let state = PlayerState { playback: Playback::Playing, title: "Title", artist: "Artist" };
        let plain = Message::Player(state).encode();
        for len in 0..plain.as_bytes().len() {
            assert!(Message::decode(&plain.as_bytes()[..len]).is_err(), "{len} bytes were accepted");
        }
    }

    #[test]
    fn changing_any_single_byte_never_panics() {
        let state = PlayerState { playback: Playback::Playing, title: "Perché", artist: "Mina" };
        let plain = Message::Player(state).encode();
        for at in 0..plain.as_bytes().len() {
            for value in 0..=u8::MAX {
                let mut bytes = plain.as_bytes().to_vec();
                bytes[at] = value;
                let _ = Message::decode(&bytes);
            }
        }
    }
}
