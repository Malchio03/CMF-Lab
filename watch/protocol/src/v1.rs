//! Version 1, without encryption. Only `music` still uses it, and both go away together.

use crate::{Frame, MAX_LEN};

pub const HEADER_LEN: usize = 10;
pub const TITLE_MAX: usize = 64;
pub const ARTIST_MAX: usize = 48;

const _: () = assert!(HEADER_LEN + 3 + TITLE_MAX + ARTIST_MAX <= MAX_LEN);

const MAGIC: [u8; 2] = *b"CL";
const VERSION: u8 = 1;

const HELLO: u8 = 0x01;
const COMMAND: u8 = 0x02;
const WELCOME: u8 = 0x81;
const ACK: u8 = 0x82;
const STATE: u8 = 0x83;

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
    NoPlayer = 2,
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
    Hello,
    Command { session: u32, id: u16, action: Action },
    Welcome { session: u32 },
    Ack { session: u32, id: u16, result: AckResult },
    State { session: u32, state: PlayerState<'a> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeError {
    TooShort,
    BadMagic,
    UnsupportedVersion,
    UnknownKind,
    BadSession,
    BadId,
    BadLength,
    BadValue,
    BadText,
}

impl<'a> Message<'a> {
    /// Texts longer than the protocol allows are cut at a character boundary.
    pub fn encode(&self) -> Frame {
        match *self {
            Message::Hello => header(HELLO, 0, 0),
            Message::Command { session, id, action } => with_byte(header(COMMAND, session, id), action as u8),
            Message::Welcome { session } => header(WELCOME, session, 0),
            Message::Ack { session, id, result } => with_byte(header(ACK, session, id), result as u8),
            Message::State { session, state } => {
                let mut frame = with_byte(header(STATE, session, 0), state.playback as u8);
                push_text(&mut frame, state.title, TITLE_MAX);
                push_text(&mut frame, state.artist, ARTIST_MAX);
                frame
            }
        }
    }

    pub fn decode(bytes: &'a [u8]) -> Result<Self, DecodeError> {
        let (head, payload) = bytes.split_at_checked(HEADER_LEN).ok_or(DecodeError::TooShort)?;
        if head[..2] != MAGIC {
            return Err(DecodeError::BadMagic);
        }
        if head[2] != VERSION {
            return Err(DecodeError::UnsupportedVersion);
        }
        let kind = head[3];
        let session = u32::from_le_bytes([head[4], head[5], head[6], head[7]]);
        let id = u16::from_le_bytes([head[8], head[9]]);

        if !matches!(kind, HELLO | COMMAND | WELCOME | ACK | STATE) {
            return Err(DecodeError::UnknownKind);
        }
        if (kind == HELLO) != (session == 0) {
            return Err(DecodeError::BadSession);
        }
        if matches!(kind, COMMAND | ACK) != (id != 0) {
            return Err(DecodeError::BadId);
        }

        let mut payload = Reader(payload);
        let message = match kind {
            HELLO => Message::Hello,
            COMMAND => Message::Command { session, id, action: action(payload.byte()?)? },
            WELCOME => Message::Welcome { session },
            ACK => Message::Ack { session, id, result: ack_result(payload.byte()?)? },
            _ => Message::State {
                session,
                state: PlayerState {
                    playback: playback(payload.byte()?)?,
                    title: payload.text(TITLE_MAX)?,
                    artist: payload.text(ARTIST_MAX)?,
                },
            },
        };
        if payload.0.is_empty() { Ok(message) } else { Err(DecodeError::BadLength) }
    }
}

fn header(kind: u8, session: u32, id: u16) -> Frame {
    let mut frame = Frame::new();
    frame.push(&MAGIC);
    frame.push(&[VERSION, kind]);
    frame.push(&session.to_le_bytes());
    frame.push(&id.to_le_bytes());
    frame
}

fn with_byte(mut frame: Frame, byte: u8) -> Frame {
    frame.push(&[byte]);
    frame
}

fn push_text(frame: &mut Frame, text: &str, max: usize) {
    let text = &text[..text.floor_char_boundary(max)];
    frame.push(&[text.len() as u8]);
    frame.push(text.as_bytes());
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
        2 => AckResult::NoPlayer,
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

/// Takes fields off the front of a payload; running past the end is `BadLength`.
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
        // 63 one-byte characters, then a two-byte one that would end at byte 65
        let title = "a".repeat(63) + "è";
        let artist = "b".repeat(100);
        let state = PlayerState { playback: Playback::Playing, title: &title, artist: &artist };
        let frame = Message::State { session: 7, state }.encode();

        let Ok(Message::State { state, .. }) = Message::decode(frame.as_bytes()) else { panic!("not a state") };
        assert_eq!(state.title, "a".repeat(63));
        assert_eq!(state.artist, "b".repeat(ARTIST_MAX));
    }

    #[test]
    fn the_longest_state_fits_in_one_frame() {
        let (title, artist) = ("t".repeat(TITLE_MAX), "a".repeat(ARTIST_MAX));
        let state = PlayerState { playback: Playback::Paused, title: &title, artist: &artist };
        assert!(Message::State { session: 1, state }.encode().as_bytes().len() <= MAX_LEN);
    }

    #[test]
    fn every_truncation_of_a_message_is_refused() {
        let state = PlayerState { playback: Playback::Playing, title: "Title", artist: "Artist" };
        let frame = Message::State { session: 1, state }.encode();
        let bytes = frame.as_bytes();
        for len in 0..bytes.len() {
            assert!(Message::decode(&bytes[..len]).is_err(), "{len} bytes were accepted");
        }
    }

    #[test]
    fn changing_any_single_byte_never_panics() {
        let state = PlayerState { playback: Playback::Playing, title: "Perché", artist: "Mina" };
        let frame = Message::State { session: 1, state }.encode();
        for at in 0..frame.as_bytes().len() {
            for value in 0..=u8::MAX {
                let mut bytes = frame.as_bytes().to_vec();
                bytes[at] = value;
                let _ = Message::decode(&bytes);
            }
        }
    }
}
