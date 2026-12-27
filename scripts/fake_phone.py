#!/usr/bin/env python3
"""A stand-in for the Android companion: plays a made-up playlist for the simulated watch.

    scripts/sim music --tcp 7070          (first terminal)
    python3 scripts/fake_phone.py 7070    (second terminal)

It follows the phone's side of protocol/README.md. The simulator carries each message as a line of hex over TCP.
Stop it with Ctrl+C and start it again to see how the watch handles a lost connection.
"""

import secrets
import socket
import struct
import sys

MAGIC, VERSION = b"CL", 1
HELLO, COMMAND, WELCOME, ACK, STATE = 0x01, 0x02, 0x81, 0x82, 0x83
PLAY, PAUSE, NEXT, PREVIOUS = 1, 2, 3, 4
DONE, UNSUPPORTED = 0, 1
PAUSED, PLAYING = 1, 2
HEADER = struct.Struct("<2sBBIH")

PLAYLIST = [
    ("First Light", "The Placeholders"),
    ("Perché no?", "Banda di Prova"),
    ("A Title Long Enough That It Does Not Fit on One Line", "Test Ensemble"),
]


def message(kind, session, command_id=0, payload=b""):
    return HEADER.pack(MAGIC, VERSION, kind, session, command_id) + payload


def text(value, limit):
    data = value.encode()[:limit].decode(errors="ignore").encode()
    return bytes([len(data)]) + data


class Phone:
    def __init__(self):
        self.track = 0
        self.playing = True
        self.new_session()

    def new_session(self):
        self.session = secrets.randbelow(2**32 - 1) + 1
        self.answered = {}  # command id -> result, so that a repeated command does not run twice

    def state(self):
        title, artist = PLAYLIST[self.track]
        payload = bytes([PLAYING if self.playing else PAUSED]) + text(title, 64) + text(artist, 48)
        return message(STATE, self.session, payload=payload)

    def greeting(self):
        return [message(WELCOME, self.session), self.state()]

    def run(self, action):
        if action in (PLAY, PAUSE):
            self.playing = action == PLAY
        elif action in (NEXT, PREVIOUS):
            self.track = (self.track + (1 if action == NEXT else -1)) % len(PLAYLIST)
        else:
            return UNSUPPORTED
        return DONE

    def answer(self, data):
        """The messages to send back for one message from the watch."""
        if len(data) < HEADER.size:
            return []
        magic, version, kind, session, command_id = HEADER.unpack_from(data)
        payload = data[HEADER.size:]
        if (magic, version) != (MAGIC, VERSION):
            return []
        if kind == HELLO and session == 0 and not payload:
            return self.greeting()
        if kind != COMMAND or session != self.session or command_id == 0 or len(payload) != 1:
            return []
        if command_id not in self.answered:
            self.answered[command_id] = self.run(payload[0])
        return [message(ACK, session, command_id, bytes([self.answered[command_id]])), self.state()]


def main():
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 7070
    phone = Phone()
    with socket.create_connection(("127.0.0.1", port)) as link, link.makefile("rw", encoding="ascii") as lines:
        print(f"connected, session {phone.session:08x}", flush=True)

        def send(messages):
            for data in messages:
                print("  phone >", data.hex(), flush=True)
                lines.write(data.hex() + "\n")
            lines.flush()

        send(phone.greeting())
        for line in lines:
            data = bytes.fromhex(line.strip())
            print("watch >", data.hex(), flush=True)
            send(phone.answer(data))
    print("the watch closed the connection")


if __name__ == "__main__":
    try:
        main()
    except ConnectionRefusedError:
        sys.exit("fake_phone: no simulator is listening; start scripts/sim with --tcp first")
    except KeyboardInterrupt:
        pass
