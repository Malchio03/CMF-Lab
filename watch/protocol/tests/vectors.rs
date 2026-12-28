//! Checks this implementation against `protocol/vectors.json`, which the Android companion shares. A third
//! implementation, `scripts/cmflab.py`, wrote the file.

use cmflab_protocol::{
    AckResult, Action, ChatLine, CodeError, Control, DecodeError, Directions, Greeting, HelloId, Lines, Message,
    Navigation, OpenError, PairingCode, PairingKey, Playback, PlayerId, PlayerState, Replies, Text, Topic, Turn,
    answer, read_hello,
};
use serde_json::{Value, json};

fn vectors() -> Value {
    serde_json::from_str(include_str!("../../../protocol/vectors.json")).unwrap()
}

fn list<'a>(value: &'a Value, group: &str) -> &'a [Value] {
    let list = value[group].as_array().unwrap_or_else(|| panic!("no list {group}"));
    assert!(!list.is_empty());
    list
}

fn text<'a>(vector: &'a Value, field: &str) -> &'a str {
    vector[field].as_str().unwrap_or_else(|| panic!("{vector}: no text field {field}"))
}

fn number(vector: &Value, field: &str) -> u32 {
    vector[field].as_u64().and_then(|n| n.try_into().ok()).unwrap_or_else(|| panic!("{vector}: no number {field}"))
}

fn hex(vector: &Value, field: &str) -> Vec<u8> {
    let hex = text(vector, field);
    assert!(hex.len().is_multiple_of(2), "{vector}: odd number of hex digits");
    (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect()
}

fn expected(vector: &Value) -> Message<'_> {
    let id = || number(vector, "id") as u16;
    let chat = || number(vector, "chat") as u16;
    let small = |field| number(vector, field) as u8;
    let player = || match text(vector, "player") {
        "spotify" => PlayerId::Spotify,
        "metrolist" => PlayerId::Metrolist,
        other => panic!("unknown player {other}"),
    };
    match text(vector, "kind") {
        "sync" => Message::Sync(match text(vector, "topic") {
            "none" => Topic::None,
            "music" => Topic::Music(player()),
            "messages" => Topic::Messages { page: small("page") },
            "map" => Topic::Map,
            "chat" => Topic::Chat { chat: chat(), page: small("page") },
            "cover" => Topic::Cover { player: player(), part: small("part") },
            other => panic!("unknown topic {other}"),
        }),
        "command" => Message::Command {
            id: id(),
            action: match text(vector, "action") {
                "play" => Action::Music(player(), Control::Play),
                "pause" => Action::Music(player(), Control::Pause),
                "next" => Action::Music(player(), Control::Next),
                "previous" => Action::Music(player(), Control::Previous),
                "volume" => Action::Volume(player(), small("level")),
                "end_trip" => Action::EndTrip,
                "reply" => Action::Reply { chat: chat(), text: Text::of(text(vector, "text")) },
                other => panic!("unknown action {other}"),
            },
        },
        "ping" => Message::Ping,
        "ack" => Message::Ack {
            id: id(),
            result: match text(vector, "result") {
                "done" => AckResult::Done,
                "unsupported" => AckResult::Unsupported,
                "no_target" => AckResult::NoTarget,
                "failed" => AckResult::Failed,
                other => panic!("unknown result {other}"),
            },
        },
        "pong" => Message::Pong,
        "player" => Message::Player(PlayerState {
            playback: match text(vector, "playback") {
                "none" => Playback::None,
                "paused" => Playback::Paused,
                "playing" => Playback::Playing,
                other => panic!("unknown playback {other}"),
            },
            player: player(),
            volume: Some(small("volume")).filter(|&volume| volume != 255),
            speed: small("speed"),
            position: number(vector, "position") as u16,
            duration: number(vector, "duration") as u16,
            title: text(vector, "title"),
            artist: text(vector, "artist"),
        }),
        "no_chats" => Message::NoChats,
        "chat" => Message::Chat(ChatLine {
            index: small("index"),
            count: small("count"),
            chat: chat(),
            name: text(vector, "name"),
            preview: text(vector, "preview"),
        }),
        "no_cover" => Message::NoCover,
        "chat_gone" => Message::ChatGone { chat: chat() },
        "chat_text" => Message::ChatText {
            chat: chat(),
            page: small("page"),
            pages: small("pages"),
            part: small("part"),
            parts: small("parts"),
            text: text(vector, "text"),
        },
        "replies" => {
            let texts: Vec<_> = vector["texts"].as_array().unwrap().iter().map(|t| t.as_str().unwrap()).collect();
            Message::Replies(if vector["open"] == true { Replies::new(&texts) } else { Replies::closed() })
        }
        "directions" => Message::Directions(Directions {
            state: match text(vector, "state") {
                "idle" => Navigation::Idle,
                "underway" => Navigation::Underway,
                "off_route" => Navigation::OffRoute,
                other => panic!("unknown state {other}"),
            },
            turn: match text(vector, "turn") {
                "straight" => Turn::Straight,
                "slight_right" => Turn::SlightRight,
                "arrive" => Turn::Arrive,
                "unknown" => Turn::Unknown,
                other => panic!("unknown turn {other}"),
            },
            distance: number(vector, "distance") as u16,
            remaining: number(vector, "remaining"),
            minutes: number(vector, "minutes") as u16,
            street: text(vector, "street"),
        }),
        other => panic!("unknown kind {other}"),
    }
}

#[test]
fn every_line_of_a_map_comes_back() {
    for vector in list(&vectors()["messages"], "valid").iter().filter(|v| v["kind"] == "map") {
        let bytes = hex(vector, "hex");
        let Ok(Message::Map { part, parts, lines }) = Message::decode(&bytes) else { panic!("{vector}") };
        assert_eq!((u32::from(part), u32::from(parts)), (number(vector, "part"), number(vector, "parts")));
        let lines: Vec<Value> =
            lines.iter().map(|(route, points)| json!({"route": route, "points": points.collect::<Vec<_>>()})).collect();
        assert_eq!(Value::from(lines), vector["lines"]);
        assert_eq!(Message::Map { part, parts, lines: Lines::parse(&bytes[3..]).unwrap() }.encode().as_bytes(), bytes);
    }
}

#[test]
fn valid_messages_decode_and_encode() {
    for vector in list(&vectors()["messages"], "valid").iter().filter(|v| v["kind"] != "map" && v["kind"] != "cover") {
        let (bytes, message) = (hex(vector, "hex"), expected(vector));
        assert_eq!(Message::decode(&bytes), Ok(message), "decode {}", vector["name"]);
        assert_eq!(message.encode().as_bytes(), bytes, "encode {}", vector["name"]);
    }
}

#[test]
fn covers_are_read_and_written() {
    for vector in list(&vectors()["messages"], "valid").iter().filter(|v| v["kind"] == "cover") {
        let (bytes, picture) = (hex(vector, "hex"), hex(vector, "squares"));
        let (number, part) = (number(vector, "number") as u16, number(vector, "part") as u8);
        let message = Message::Cover { number, part, squares: picture.as_array().expect("96 bytes") };
        assert_eq!(Message::decode(&bytes), Ok(message), "{vector}");
        assert_eq!(message.encode().as_bytes(), bytes, "{vector}");
    }
}

#[test]
fn invalid_messages_are_refused() {
    for vector in list(&vectors()["messages"], "invalid") {
        let error = match text(vector, "error") {
            "unknown_kind" => DecodeError::UnknownKind,
            "bad_id" => DecodeError::BadId,
            "bad_length" => DecodeError::BadLength,
            "bad_value" => DecodeError::BadValue,
            "bad_text" => DecodeError::BadText,
            other => panic!("unknown error {other}"),
        };
        assert_eq!(Message::decode(&hex(vector, "hex")), Err(error), "{}", vector["name"]);
    }
}

#[test]
fn codes_give_the_expected_keys() {
    let vectors = vectors();
    for vector in list(&vectors["codes"], "valid") {
        let Ok(code) = PairingCode::parse(text(vector, "code").as_bytes()) else { panic!("refused: {vector}") };
        assert_eq!(PairingKey::from_code(&code).to_bytes().as_slice(), hex(vector, "key"));
    }
    for vector in list(&vectors["codes"], "invalid") {
        let error = match text(vector, "error") {
            "format" => CodeError::Format,
            "checksum" => CodeError::Checksum,
            other => panic!("unknown error {other}"),
        };
        assert_eq!(PairingCode::parse(text(vector, "code").as_bytes()).err(), Some(error), "{vector}");
    }
}

#[test]
fn the_recorded_session_is_reproduced_from_both_sides() {
    let session = &vectors()["session"];
    let key = PairingKey::from_bytes(hex(session, "key").try_into().unwrap());
    let id = HelloId { epoch: number(session, "epoch"), number: number(session, "number") };
    let (hello, welcome) = (hex(session, "hello"), hex(session, "welcome"));

    let greeting = Greeting::new(&key, id);
    assert_eq!(greeting.frame().as_bytes(), hello);
    assert_eq!(read_hello(&key, &hello), Some(id));
    let (answered, mut phone) = answer(&key, &hello, &hex(session, "nonce").try_into().unwrap());
    assert_eq!(answered.as_bytes(), welcome);
    let mut watch = greeting.finish(&key, &welcome).expect("welcome refused");

    for vector in list(session, "frames") {
        let (plain, frame) = (hex(vector, "plain"), hex(vector, "frame"));
        let message = Message::decode(&plain).unwrap().encode();
        let (sender, receiver) =
            if text(vector, "from") == "watch" { (&mut watch, &mut phone) } else { (&mut phone, &mut watch) };
        assert_eq!(sender.seal(&message).unwrap().as_bytes(), frame);
        assert_eq!(receiver.open(&frame).unwrap().as_bytes(), plain);
    }

    for vector in list(session, "refused_by_watch") {
        let error = match text(vector, "error") {
            "not_sealed" => OpenError::NotSealed,
            "replayed" => OpenError::Replayed,
            "forged" => OpenError::Forged,
            other => panic!("unknown error {other}"),
        };
        assert_eq!(watch.open(&hex(vector, "frame")).err(), Some(error), "{}", vector["name"]);
    }
    let last = &session["still_accepted"];
    assert_eq!(watch.open(&hex(last, "frame")).unwrap().as_bytes(), hex(last, "plain"));
}
