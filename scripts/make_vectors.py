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
