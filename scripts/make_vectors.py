#!/usr/bin/env python3
"""Writes protocol/vectors.json, or with --check fails if the file differs from what this script makes."""

import json
import pathlib
import sys

import cmflab


def player(playback, title, artist, player="spotify", volume=40, speed=10, position=84, duration=210):
    return {"player": player, "playback": playback, "volume": volume, "speed": speed, "position": position,
            "duration": duration, "title": title, "artist": artist}


PATH = pathlib.Path(__file__).parent.parent / "protocol" / "vectors.json"

VALID = [
    ("sync music", "sync", {"topic": "music", "player": "metrolist"}),
    ("sync nothing", "sync", {"topic": "none"}),
    ("command play", "command", {"id": 1, "action": "play", "player": "spotify"}),
    ("command next, highest id", "command", {"id": 65535, "action": "next", "player": "metrolist"}),
    ("command volume", "command", {"id": 2, "action": "volume", "player": "spotify", "level": 100}),
    ("command end of the trip", "command", {"id": 5, "action": "end_trip"}),
    ("ping", "ping", {}),
    ("ack done", "ack", {"id": 1, "result": "done"}),
    ("ack no target", "ack", {"id": 258, "result": "no_target"}),
    ("pong", "pong", {}),
    ("nothing to play", "player", player("none", "", "", volume=255, speed=0, position=0, duration=0)),
    ("two-byte characters", "player", player("playing", "Però!", "Ado", player="metrolist")),
    ("longest player", "player", player("paused", "t" * 56, "a" * 37, volume=100, speed=255, position=65535, duration=65535)),
    ("sync the second page of chats", "sync", {"topic": "messages", "page": 1}),
    ("sync one chat", "sync", {"topic": "chat", "chat": 513, "page": 0}),
    ("sync an old page of a chat", "sync", {"topic": "chat", "chat": 513, "page": 255}),
    ("command reply", "command", {"id": 3, "action": "reply", "chat": 513, "text": "Sì, arrivo!"}),
    ("longest reply", "command", {"id": 4, "action": "reply", "chat": 65535, "text": "r" * 96}),
    ("no chats", "no_chats", {}),
    ("chat", "chat", {"index": 1, "count": 3, "chat": 513, "name": "Zoë", "preview": "Ci vediamo lì? 👍"}),
    ("longest chat", "chat", {"index": 39, "count": 40, "chat": 1, "name": "n" * 32, "preview": "p" * 64}),
    ("chat without a text", "chat", {"index": 0, "count": 1, "chat": 1, "name": "Ada", "preview": ""}),
    ("chat gone", "chat_gone", {"chat": 513}),
    ("text in one part", "chat_text", {"chat": 513, "page": 0, "pages": 1, "part": 0, "parts": 1, "text": "Uno\ndue"}),
    ("longest text", "chat_text", {"chat": 513, "page": 15, "pages": 16, "part": 1, "parts": 2, "text": "x" * 96}),
    ("chat without an answer", "replies", {"open": False, "texts": []}),
    ("only typed replies", "replies", {"open": True, "texts": []}),
    ("longest replies", "replies", {"open": True, "texts": ["a" * 24, "b" * 24, "c" * 24, "d" * 24]}),
    ("no destination", "directions", {"state": "idle", "turn": "straight", "distance": 0, "remaining": 0, "minutes": 0, "street": ""}),
    ("under way", "directions", {"state": "underway", "turn": "slight_right", "distance": 120, "remaining": 70000, "minutes": 65, "street": "Via Nicolò Tartaglia"}),
    ("longest directions", "directions", {"state": "off_route", "turn": "arrive", "distance": 65535, "remaining": 4294967295, "minutes": 65535, "street": "s" * 48}),
    ("only words", "directions", {"state": "underway", "turn": "unknown", "distance": 0, "remaining": 0, "minutes": 65535, "street": "Take the stairs"}),
    ("empty map", "map", {"part": 0, "parts": 0, "lines": []}),
    ("map", "map", {"part": 1, "parts": 3, "lines": [
        {"route": True, "points": [[0, 0], [0, -20], [35, -101]]}, {"route": False, "points": [[-117, 40], [127, -128]]}]}),
    ("fullest map", "map", {"part": 2, "parts": 3, "lines": [{"route": False, "points": [[i, -i] for i in range(50)]}]}),
    ("sync a cover", "sync", {"topic": "cover", "player": "metrolist", "part": 72}),
    ("no cover", "no_cover", {}),
    ("cover", "cover", {"number": 513, "part": 74, "squares": bytes(range(96)).hex()}),
]

INVALID = [
    ("empty", "", "bad_length"),
    ("unknown kind", "7f", "unknown_kind"),
    ("sync without a topic", "01", "bad_length"),
    ("sync with an unknown topic", "01ff", "bad_value"),
    ("command without an id", "02000001", "bad_id"),
    ("command without an action", "020100", "bad_length"),
    ("unknown action", "020100ff", "bad_value"),
    ("ping with extra bytes", "0300", "bad_length"),
    ("unknown result", "81010009", "bad_value"),
    ("sync music without a player", "0101", "bad_length"),
    ("sync an unknown player", "010103", "bad_value"),
    ("command without a player", "02010001", "bad_length"),
    ("command to an unknown player", "0201000100", "bad_value"),
    ("volume without a level", "0201000601", "bad_length"),
    ("volume above 100", "020100060165", "bad_value"),
    ("end of the trip with a player", "0201000701", "bad_length"),
    ("unknown player", "830001280a" + "00" * 6, "bad_value"),
    ("unknown playback", "830109280a" + "00" * 6, "bad_value"),
    ("volume that does not exist", "830101650a" + "00" * 6, "bad_value"),
    ("title length past the end", "830102280a00000000" + "0541", "bad_length"),
    ("title longer than allowed", "830102280a00000000" + "39" + "41" * 57 + "00", "bad_length"),
    ("title is not UTF-8", "830102280a00000000" + "01ff00", "bad_text"),
    ("extra byte after the artist", "830102280a00000000" + "01410000", "bad_length"),
    ("sync one chat without its number", "0104", "bad_length"),
    ("sync one chat without a page", "01040102", "bad_length"),
    ("sync the chats without a page", "0102", "bad_length"),
    ("sync chat 0", "0104000000", "bad_id"),
    ("sync music with a chat", "0101010100", "bad_length"),
    ("empty reply", "020100050102" + "00", "bad_length"),
    ("reply to chat 0", "0201000500000141", "bad_id"),
    ("reply longer than allowed", "02010005010261" + "41" * 97, "bad_length"),
    ("chat past the count", "84010101000000", "bad_value"),
    ("more chats than allowed", "84002901000000", "bad_value"),
    ("no chats, but an index", "840100", "bad_value"),
    ("no chats, but one follows", "840000010000" + "00", "bad_length"),
    ("text page past the end", "8501000101000100", "bad_value"),
    ("more text pages than allowed", "8501000011000100", "bad_value"),
    ("text part past the end", "8501000001010100", "bad_value"),
    ("more text parts than allowed", "8501000001000300", "bad_value"),
    ("page of text without a part", "85010000010000", "bad_value"),
    ("chat gone, but a text", "85010000000141", "bad_length"),
    ("more replies than allowed", "860105" + "0141" * 5, "bad_value"),
    ("fewer replies than announced", "8601020141", "bad_length"),
    ("reply in the list is empty", "86010100", "bad_length"),
    ("replies for a chat that takes none", "8600010141", "bad_value"),
    ("neither open nor closed", "860200", "bad_value"),
    ("unknown navigation state", "8706" + "00" * 10, "bad_value"),
    ("unknown turn", "87020b" + "00" * 9, "bad_value"),
    ("directions without a street", "870200" + "00" * 8, "bad_length"),
    ("map with too many parts", "880004" + "0200000101", "bad_value"),
    ("map part without lines", "880001", "bad_length"),
    ("empty map with a line", "880000" + "0200000101", "bad_length"),
    ("line with one point", "880001" + "010000", "bad_value"),
    ("line past the end", "880001" + "0300000101", "bad_length"),
    ("sync a cover without a part", "010501", "bad_length"),
    ("cover with fewer parts than all", "89004a0102" + "00" * 96, "bad_value"),
    ("cover part past the end", "894b4b0102" + "00" * 96, "bad_value"),
    ("cover part that is too short", "89004b0102" + "00" * 95, "bad_length"),
    ("cover part that is too long", "89004b0102" + "00" * 97, "bad_length"),
    ("no cover, but a number", "8900000102", "bad_length"),
]


def codes():
    good = [cmflab.with_check_digits(d) for d in ("1234567890123456789012", "0" * 22, "9" * 22)]
    return {
        "valid": [{"code": c, "key": cmflab.pairing_key(c).hex()} for c in good],
        "invalid": [
            {"code": good[0][:-1] + "0", "error": "checksum"},
            {"code": "2" + "1" + good[0][2:], "error": "checksum"},
            {"code": good[0][:-1], "error": "format"},
            {"code": good[0][:-1] + "x", "error": "format"},
        ],
    }


def session():
    """A whole session with fixed secrets. They protect nothing: real ones never go in this file."""
    key = cmflab.pairing_key(cmflab.with_check_digits("1234567890123456789012"))
    epoch, number, nonce = 7, 2, bytes(range(16))
    hello = cmflab.make_hello(key, epoch, number)
    to_phone, to_watch = cmflab.session_keys(key, hello, nonce)
    sides = {"watch": cmflab.Channel(to_phone, to_watch), "phone": cmflab.Channel(to_watch, to_phone)}
    frames = []
    for sender, kind, fields in [
        ("watch", "sync", {"topic": "music", "player": "spotify"}),
        ("phone", "player", player("playing", "Però!", "Ado")),
        ("watch", "command", {"id": 1, "action": "next", "player": "spotify"}),
        ("phone", "ack", {"id": 1, "result": "done"}),
        ("phone", "player", player("paused", "t" * 56, "a" * 37)),
    ]:
        plain = cmflab.encode(kind, **fields)
        frames.append({"from": sender, "plain": plain.hex(), "frame": sides[sender].seal(plain).hex()})

    # what an attacker, or a bug, could deliver to the watch after that
    genuine = sides["phone"].seal(cmflab.encode("pong"))
    last = genuine[:-1] + bytes([genuine[-1] ^ 1])
    skipped = genuine[:4] + b"\xff\xff\xff\xff" + genuine[8:]
    refused = [
        ("the last frame again", bytes.fromhex(frames[4]["frame"]), "replayed"),
        ("an older frame", bytes.fromhex(frames[1]["frame"]), "replayed"),
        ("changed tag", last, "forged"),
        ("changed counter", skipped, "forged"),
        ("the watch's own next frame", sides["watch"].seal(cmflab.encode("ping")), "replayed"),
        ("too short", genuine[:23], "not_sealed"),
        ("version 1", b"CL\x01" + genuine[3:], "not_sealed"),
    ]
    return {
        "key": key.hex(), "epoch": epoch, "number": number, "hello": hello.hex(),
        "nonce": nonce.hex(), "welcome": cmflab.make_welcome(key, hello, nonce).hex(),
        "frames": frames,
        "refused_by_watch": [{"name": n, "frame": f.hex(), "error": e} for n, f, e in refused],
        "still_accepted": {"plain": cmflab.encode("pong").hex(), "frame": genuine.hex()},
    }


def transport():
    key = bytes(range(0x40, 0x50))
    message = b"CL\x02\x02" + bytes(124)
    frames = [("ping", 0x90A7, b"\0"), ("ping reply", 0xB0A7, b"\0\x03\x01"),
              ("longest message", 0x90A5, b"\x03" + message), ("event", 0xB0A6, b"\x07\x03" + message[:30])]
    return {"key": key.hex(), "frames": [
        {"name": n, "opcode": o, "plain": p.hex(), "frame": cmflab.stub_frame(key, o, p).hex()} for n, o, p in frames]}


def main():
    vectors = {
        "messages": {
            "valid": [{"name": n, "hex": cmflab.encode(k, **f).hex(), "kind": k, **f} for n, k, f in VALID],
            "invalid": [{"name": n, "hex": h, "error": e} for n, h, e in INVALID],
        },
        "codes": codes(),
        "session": session(),
        "transport": transport(),
    }
    made = json.dumps(vectors, indent=1, ensure_ascii=False) + "\n"
    if "--check" in sys.argv:
        if PATH.read_text() != made:
            sys.exit(f"{PATH} is out of date: run scripts/make_vectors.py")
        print("vectors are up to date")
    else:
        PATH.write_text(made)
        print("wrote", PATH)


if __name__ == "__main__":
    main()
