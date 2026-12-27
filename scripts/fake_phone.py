#!/usr/bin/env python3
"""A stand-in for the Android companion: plays a made-up playlist for the simulated watch.

    scripts/sim cmflab --tcp 7070         (first terminal)
    python3 scripts/fake_phone.py 7070    (second terminal)

It follows the phone's side of protocol/README.md. The simulator carries each message as a line of hex over TCP.
The first run shows a pairing code to type on the watch. The key is kept in runs/fake-phone.json, which git ignores;
`--new-code` pairs again. Stop it with Ctrl+C and start it again to see how the watch handles a lost connection.
"""

import argparse
import json
import pathlib
import secrets
import socket
import sys

import cmflab

STATE = pathlib.Path(__file__).parent.parent / "runs" / "fake-phone.json"

PLAYLIST = [
    ("First Light", "The Placeholders"),
    ("Perché no?", "Banda di Prova"),
    ("A Title Long Enough That It Does Not Fit on One Line", "Test Ensemble"),
]


CHATS = {
    301: ("Zoë", "Ci vediamo alle otto davanti al cinema? Se piove andiamo da me."),
    302: ("Gruppo di prova", "Ada: chi porta il dolce?\nUgo: io 🍰"),
}
REPLIES = ["Sì", "No", "Arrivo tra 5 minuti", "Ti chiamo dopo"]


class Pairing:
    """The key, and the newest HELLO it accepted."""

    def __init__(self, path, code=None):
        self.path = path
        if code:
            self.key, self.last = cmflab.pairing_key(code), (0, 0)
            self.save()
        else:
            stored = json.loads(path.read_text())
            self.key, self.last = bytes.fromhex(stored["key"]), tuple(stored["last"])

    def save(self):
        self.path.parent.mkdir(parents=True, exist_ok=True)
        self.path.touch(mode=0o600)
        self.path.write_text(json.dumps({"key": self.key.hex(), "last": self.last}))


class Phone:
    def __init__(self, pairing):
        self.pairing = pairing
        self.current = self.pending = None  # sessions
        self.topic, self.chat = "none", None
        self.chats, self.sent = dict(CHATS), []
        self.track, self.playing = 0, True

    def receive(self, data):
        """The frames to send back for one frame from the watch."""
        hello = cmflab.read_hello(self.pairing.key, data)
        if hello:
            if hello <= self.pairing.last:
                return []
            self.pairing.last = hello
            self.pairing.save()
            nonce = secrets.token_bytes(16)
            to_phone, to_watch = cmflab.session_keys(self.pairing.key, data, nonce)
            self.pending = cmflab.Channel(to_watch, to_phone)
            return [cmflab.make_welcome(self.pairing.key, data, nonce)]
        for channel in (self.pending, self.current):
            plain = channel and channel.open(data)
            if plain:
                self.current = channel
                if channel is self.pending:
                    self.pending = None
                return [channel.seal(answer) for answer in self.answer(plain)]
        return []

    def answer(self, plain):
        match plain[0], plain[1:]:
            case cmflab.PING, b"":
                return [cmflab.encode("pong")]
            case cmflab.SYNC, body if len(body) in (1, 3):
                self.topic = {n: t for t, n in cmflab.TOPICS.items()}.get(body[0], "none")
                self.chat = int.from_bytes(body[1:], "little")
                return self.state()
            case cmflab.COMMAND, body if len(body) >= 3:
                action = {n: a for a, n in cmflab.ACTIONS.items()}.get(body[2])
                result = self.reply(body[3:]) if action == "reply" else self.run(action)
                return [cmflab.encode("ack", id=int.from_bytes(body[:2], "little"), result=result)] + self.state()
        return []

    def state(self):
        if self.topic == "music":
            title, artist = PLAYLIST[self.track]
            playback = "playing" if self.playing else "paused"
            return [cmflab.encode("player", playback=playback, title=title, artist=artist)]
        if self.topic == "messages":
            return [
                cmflab.encode("chat", index=i, count=len(self.chats), chat=chat, name=name, preview=text.replace("\n", " "))
                for i, (chat, (name, text)) in enumerate(self.chats.items())
            ] or [cmflab.encode("no_chats")]
        if self.topic == "chat":
            if self.chat not in self.chats:
                return [cmflab.encode("chat_gone", chat=self.chat)]
            text = self.chats[self.chat][1]
            return [cmflab.encode("chat_text", chat=self.chat, part=0, parts=1, text=text), cmflab.encode("replies", texts=REPLIES)]
        return [cmflab.encode("pong")]

    def reply(self, body):
        chat, text = int.from_bytes(body[:2], "little"), body[3:].decode()
        if chat not in self.chats:
            return "no_target"
        self.sent.append((self.chats[chat][0], text))
        return "done"

    def run(self, action):
        if action in ("play", "pause"):
            self.playing = action == "play"
        elif action in ("next", "previous"):
            self.track = (self.track + (1 if action == "next" else -1)) % len(PLAYLIST)
        else:
            return "unsupported"
        return "done"


def main():
    parser = argparse.ArgumentParser(description="A stand-in for the Android companion.")
    parser.add_argument("port", type=int, nargs="?", default=7070)
    parser.add_argument("--new-code", action="store_true", help="pair again")
    args = parser.parse_args()

    if args.new_code or not STATE.exists():
        code = cmflab.new_code()
        print("pairing code:", " ".join(code[i:i + 4] for i in range(0, 24, 4)), flush=True)
        pairing = Pairing(STATE, code)
    else:
        pairing = Pairing(STATE)

    phone = Phone(pairing)
    with socket.create_connection(("127.0.0.1", args.port)) as link, link.makefile("rw", encoding="ascii") as lines:
        print("connected", flush=True)
        for line in lines:
            data = bytes.fromhex(line.strip())
            print("watch >", data.hex(), flush=True)
            for frame in phone.receive(data):
                print("  phone >", frame.hex(), flush=True)
                lines.write(frame.hex() + "\n")
            lines.flush()
    print("the watch closed the connection")


if __name__ == "__main__":
    try:
        main()
    except ConnectionRefusedError:
        sys.exit("fake_phone: no simulator is listening; start scripts/sim with --tcp first")
    except KeyboardInterrupt:
        pass
