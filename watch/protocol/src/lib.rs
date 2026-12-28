//! Pairing, encryption and messages between the CMF Lab watch app and the phone. The specification is
//! `protocol/README.md`.
//!
//! - [`PairingCode`] and [`PairingKey`]: the secret both sides share.
//! - [`Greeting`] and [`answer`]: the handshake that opens a session.
//! - [`Channel`]: encrypts, decrypts and refuses replays within a session.
//! - [`Message`]: what the encrypted bytes mean.
//! - [`CommandTracker`]: what became of the commands that were sent.
//!
//! No allocation and no panics on any input: the bytes come from a radio that anyone in range can write to.
#![cfg_attr(not(test), no_std)]

mod channel;
mod frame;
mod handshake;
mod message;
mod pairing;
mod text;
mod tracker;

pub use channel::{Channel, OpenError};
pub use frame::{Bytes, Frame, Plain};
pub use handshake::{Greeting, HelloId, NONCE_LEN, answer, read_hello};
pub use message::{
    AckResult, Action, ChatLine, Control, DecodeError, Directions, Lines, MINUTES_UNKNOWN, Message, Navigation,
    Playback, PlayerId, PlayerState, Replies, Topic, Turn,
};
pub use pairing::{CODE_LEN, CodeError, PairingCode, PairingKey};
pub use text::Text;
pub use tracker::{CommandTracker, Outcome, TRACKED_MAX, Tracked};

/// Longest app message the SDK carries (`cmf_wp2_app::MSG_MAX`).
pub const MAX_LEN: usize = 128;
/// Clear bytes at the start of an encrypted frame: magic, version, type and counter.
pub const HEADER_LEN: usize = 8;
/// Authentication tag, in every kind of frame.
pub const TAG_LEN: usize = 16;
/// What is left for a message once it is encrypted.
pub const PLAIN_MAX: usize = MAX_LEN - HEADER_LEN - TAG_LEN;
pub const TITLE_MAX: usize = 56;
pub const ARTIST_MAX: usize = 37;
/// How many chats the phone lists, and how many of them at a time.
pub const CHATS_MAX: usize = 40;
pub const CHATS_ON_PAGE: usize = 4;
pub const NAME_MAX: usize = 32;
pub const PREVIEW_MAX: usize = 64;
/// The text of a chat has at most [`PAGES_MAX`] pages, and a page comes in at most [`PARTS_MAX`] parts of this length.
pub const TEXT_MAX: usize = 96;
pub const PAGES_MAX: usize = 16;
pub const PARTS_MAX: usize = 2;
pub const REPLIES_MAX: usize = 4;
/// A reply, typed or chosen.
pub const REPLY_MAX: usize = 96;
/// One of the replies to choose from.
pub const QUICK_REPLY_MAX: usize = 24;
pub const STREET_MAX: usize = 48;
/// The map comes in at most so many parts, of at most [`LINES_MAX`] bytes.
pub const MAP_PARTS_MAX: usize = 3;
pub const LINES_MAX: usize = PLAIN_MAX - 3;

/// Pixels along a side of a cover, and the bytes of its picture: 8 for each square of 4 by 4 pixels.
pub const COVER_SIDE: usize = 120;
pub const COVER_LEN: usize = COVER_SIDE * COVER_SIDE / 2;
/// A cover comes in so many parts, all of the same length.
pub const COVER_PARTS: usize = 75;
pub const COVER_PART_LEN: usize = COVER_LEN / COVER_PARTS;
/// How many of them answer one SYNC.
pub const COVER_PARTS_AT_ONCE: usize = 3;

const MAGIC: [u8; 2] = *b"CL";
const VERSION: u8 = 2;

const HELLO: u8 = 0x01;
const SEALED: u8 = 0x02;
const WELCOME: u8 = 0x81;
