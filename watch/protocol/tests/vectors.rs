//! Checks the codec against `protocol/vectors.json`, which the Android side will share.

use cmflab_protocol::{AckResult, Action, DecodeError, Message, Playback, PlayerState};
use serde_json::Value;

fn vectors(group: &str) -> Vec<Value> {
    let all: Value = serde_json::from_str(include_str!("../../../protocol/vectors.json")).unwrap();
    let group = all[group].as_array().unwrap().clone();
    assert!(!group.is_empty());
    group
}

fn text<'a>(vector: &'a Value, field: &str) -> &'a str {
    vector[field].as_str().unwrap_or_else(|| panic!("{vector}: no text field {field}"))
}

fn number(vector: &Value, field: &str) -> u64 {
    vector[field].as_u64().unwrap_or_else(|| panic!("{vector}: no number field {field}"))
}

fn bytes(vector: &Value) -> Vec<u8> {
    let hex = text(vector, "hex");
    assert!(hex.len().is_multiple_of(2), "{vector}: odd number of hex digits");
    (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect()
}

fn expected(vector: &Value) -> Message<'_> {
    let session = || number(vector, "session") as u32;
    let id = || number(vector, "id") as u16;
    match text(vector, "kind") {
        "hello" => Message::Hello,
        "welcome" => Message::Welcome { session: session() },
        "command" => Message::Command {
            session: session(),
            id: id(),
            action: match text(vector, "action") {
                "play" => Action::Play,
                "pause" => Action::Pause,
                "next" => Action::Next,
                "previous" => Action::Previous,
                other => panic!("unknown action {other}"),
            },
        },
        "ack" => Message::Ack {
            session: session(),
            id: id(),
            result: match text(vector, "result") {
                "done" => AckResult::Done,
                "unsupported" => AckResult::Unsupported,
                "no_player" => AckResult::NoPlayer,
                "failed" => AckResult::Failed,
                other => panic!("unknown result {other}"),
            },
        },
        "state" => Message::State {
            session: session(),
            state: PlayerState {
                playback: match text(vector, "playback") {
                    "none" => Playback::None,
                    "paused" => Playback::Paused,
                    "playing" => Playback::Playing,
                    other => panic!("unknown playback {other}"),
                },
                title: text(vector, "title"),
                artist: text(vector, "artist"),
            },
        },
        other => panic!("unknown kind {other}"),
    }
}

#[test]
fn valid_vectors_decode_and_encode() {
    for vector in vectors("valid") {
        let (bytes, message) = (bytes(&vector), expected(&vector));
        assert_eq!(Message::decode(&bytes), Ok(message), "decode {}", vector["name"]);
        assert_eq!(message.encode().as_bytes(), bytes, "encode {}", vector["name"]);
    }
}

#[test]
fn invalid_vectors_are_refused() {
    for vector in vectors("invalid") {
        let error = match text(&vector, "error") {
            "too_short" => DecodeError::TooShort,
            "bad_magic" => DecodeError::BadMagic,
            "unsupported_version" => DecodeError::UnsupportedVersion,
            "unknown_kind" => DecodeError::UnknownKind,
            "bad_session" => DecodeError::BadSession,
            "bad_id" => DecodeError::BadId,
            "bad_length" => DecodeError::BadLength,
            "bad_value" => DecodeError::BadValue,
            "bad_text" => DecodeError::BadText,
            other => panic!("unknown error {other}"),
        };
        assert_eq!(Message::decode(&bytes(&vector)), Err(error), "{}", vector["name"]);
    }
}
