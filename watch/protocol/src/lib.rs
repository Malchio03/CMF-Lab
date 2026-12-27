//! Messages between a CMF Lab watch app and the phone. The specification is `protocol/README.md`.
//!
//! No allocation and no panics on any input: the bytes come from a radio that anyone in range can write to.
#![cfg_attr(not(test), no_std)]

mod frame;
mod message;
mod tracker;

pub use frame::Frame;
pub use message::{AckResult, Action, DecodeError, Message, Playback, PlayerState};
pub use tracker::{CommandTracker, Outcome, TRACKED_MAX, Tracked};

/// Longest app message the SDK carries (`cmf_wp2_app::MSG_MAX`).
pub const MAX_LEN: usize = 128;
pub const HEADER_LEN: usize = 10;
pub const TITLE_MAX: usize = 64;
pub const ARTIST_MAX: usize = 48;

// The longest message, a STATE with full texts, has to fit in one frame.
const _: () = assert!(HEADER_LEN + 3 + TITLE_MAX + ARTIST_MAX <= MAX_LEN);
