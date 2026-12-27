#!/usr/bin/env python3
"""Writes protocol/vectors.json, or with --check fails if the file differs from what this script makes."""

import json
import pathlib
import sys

import cmflab

PATH = pathlib.Path(__file__).parent.parent / "protocol" / "vectors.json"

VALID = [
    ("sync music", "sync", {"topic": "music"}),
    ("sync nothing", "sync", {"topic": "none"}),
    ("command play", "command", {"id": 1, "action": "play"}),
    ("command next, highest id", "command", {"id": 65535, "action": "next"}),
    ("ping", "ping", {}),
    ("ack done", "ack", {"id": 1, "result": "done"}),
    ("ack no target", "ack", {"id": 258, "result": "no_target"}),
    ("pong", "pong", {}),
    ("nothing to play", "player", {"playback": "none", "title": "", "artist": ""}),
    ("two-byte characters", "player", {"playback": "playing", "title": "Però!", "artist": "Ado"}),
    ("longest player", "player", {"playback": "paused", "title": "t" * 60, "artist": "a" * 40}),
    ("sync one chat", "sync", {"topic": "chat", "chat": 513}),
    ("command reply", "command", {"id": 3, "action": "reply", "chat": 513, "text": "Sì, arrivo!"}),
    ("longest reply", "command", {"id": 4, "action": "reply", "chat": 65535, "text": "r" * 24}),
    ("no chats", "no_chats", {}),
    ("chat", "chat", {"index": 1, "count": 3, "chat": 513, "name": "Zoë", "preview": "Ci vediamo lì? 👍"}),
    ("longest chat", "chat", {"index": 3, "count": 4, "chat": 1, "name": "n" * 32, "preview": "p" * 64}),
    ("chat without a text", "chat", {"index": 0, "count": 1, "chat": 1, "name": "Ada", "preview": ""}),
    ("chat gone", "chat_gone", {"chat": 513}),
    ("text in one part", "chat_text", {"chat": 513, "part": 0, "parts": 1, "text": "Uno\ndue"}),
    ("longest text", "chat_text", {"chat": 513, "part": 1, "parts": 2, "text": "x" * 96}),
    ("no replies", "replies", {"texts": []}),
    ("longest replies", "replies", {"texts": ["a" * 24, "b" * 24, "c" * 24, "d" * 24]}),
    ("no destination", "directions", {"state": "idle", "turn": "straight", "distance": 0, "remaining": 0, "minutes": 0, "street": ""}),
    ("under way", "directions", {"state": "underway", "turn": "slight_right", "distance": 120, "remaining": 70000, "minutes": 65, "street": "Via Nicolò Tartaglia"}),
    ("longest directions", "directions", {"state": "off_route", "turn": "arrive", "distance": 65535, "remaining": 4294967295, "minutes": 65535, "street": "s" * 48}),
    ("empty map", "map", {"part": 0, "parts": 0, "lines": []}),
    ("map", "map", {"part": 1, "parts": 3, "lines": [
        {"route": True, "points": [[0, 0], [0, -20], [35, -101]]}, {"route": False, "points": [[-117, 40], [127, -128]]}]}),
    ("fullest map", "map", {"part": 2, "parts": 3, "lines": [{"route": False, "points": [[i, -i] for i in range(50)]}]}),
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
    ("unknown playback", "83090000", "bad_value"),
    ("title length past the end", "83020541", "bad_length"),
    ("title longer than allowed", "83023d" + "41" * 61 + "00", "bad_length"),
    ("title is not UTF-8", "830201ff00", "bad_text"),
    ("extra byte after the artist", "830201410000", "bad_length"),
    ("sync one chat without its number", "0104", "bad_length"),
    ("sync chat 0", "01040000", "bad_id"),
    ("sync music with a chat", "01010100", "bad_length"),
    ("empty reply", "020100050102" + "00", "bad_length"),
    ("reply to chat 0", "0201000500000141", "bad_id"),
    ("reply longer than allowed", "02010005010219" + "41" * 25, "bad_length"),
    ("chat past the count", "84010101000000", "bad_value"),
    ("more chats than allowed", "84000501000000", "bad_value"),
    ("no chats, but an index", "840100", "bad_value"),
    ("no chats, but one follows", "840000010000" + "00", "bad_length"),
    ("text part past the end", "850100010100", "bad_value"),
    ("more text parts than allowed", "850100000300", "bad_value"),
    ("chat gone, but a text", "85010000000141", "bad_length"),
    ("more replies than allowed", "8605" + "0141" * 5, "bad_value"),
    ("fewer replies than announced", "86020141", "bad_length"),
    ("reply in the list is empty", "860100", "bad_length"),
    ("unknown navigation state", "8706" + "00" * 10, "bad_value"),
    ("unknown turn", "87020a" + "00" * 9, "bad_value"),
    ("directions without a street", "870200" + "00" * 8, "bad_length"),
    ("map with too many parts", "880004" + "0200000101", "bad_value"),
    ("map part without lines", "880001", "bad_length"),
    ("empty map with a line", "880000" + "0200000101", "bad_length"),
    ("line with one point", "880001" + "010000", "bad_value"),
    ("line past the end", "880001" + "0300000101", "bad_length"),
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
        ("watch", "sync", {"topic": "music"}),
        ("phone", "player", {"playback": "playing", "title": "Però!", "artist": "Ado"}),
        ("watch", "command", {"id": 1, "action": "next"}),
        ("phone", "ack", {"id": 1, "result": "done"}),
        ("phone", "player", {"playback": "paused", "title": "t" * 60, "artist": "a" * 40}),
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
