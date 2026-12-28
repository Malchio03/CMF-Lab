"""Runs the watch app in the SDK's simulator, with Python playing the phone. Used by tests/test_*.py."""

import json
import os
import pathlib
import shutil
import socket
import subprocess
import sys
import threading
import time

ROOT = pathlib.Path(__file__).parent.parent
sys.path.insert(0, str(ROOT / "scripts"))

import cmflab  # noqa: E402
from fake_phone import Pairing, Phone  # noqa: E402

CODE = cmflab.with_check_digits("1234567890123456789012")
# Centres of what the tests tap: watch/app/src/{pairing,launcher,music,settings,chats,map,keyboard}.rs
KEYS = {str(d): (133 + 100 * ((d - 1) % 3), 168 + 70 * ((d - 1) // 3)) for d in range(1, 10)} | {"0": (233, 378)}
PLACES = {
    "messages": (149, 134), "music": (317, 134), "metrolist": (149, 270), "map": (317, 270), "open": (233, 392), "settings": (233, 440),
    "previous": (110, 304), "play": (233, 304), "next": (356, 304), "volume": (233, 392), "less": (143, 304), "more": (323, 304),
    "phone": (233, 294),
    "row 1": (233, 114), "row 2": (233, 192), "row 3": (233, 270), "row 4": (233, 348), "quick": (159, 388), "write": (307, 388),
    "heart": (206, 412), "hands": (314, 412),
    "end": (233, 401),
    "page": (99, 348), "space": (233, 348), "delete": (367, 348), "send": (233, 408),
}
LETTERS = ["abcà", "defèé", "ghiì", "jkl", "mnoò", "pqr", "stuù", "vwx", "yz"]
AGAIN = 950    # ms after which the same key starts a new letter


def tap(place):
    x, y = KEYS.get(place) or PLACES[place]
    return f"t {x} {y} 40; wait 90"


def written(text):
    """Taps that write lower-case words on the keypad."""
    steps, before = [], None
    for character in text:
        key = None if character == " " else next(i for i, letters in enumerate(LETTERS) if character in letters)
        if key is None:
            steps.append(tap("space"))
        else:
            if key == before:
                steps.append(f"wait {AGAIN}")
            x, y = 107 + 126 * (key % 3), 177 + 57 * (key // 3)
            steps += [f"t {x} {y} 40; wait 90"] * (LETTERS[key].index(character) + 1)
        before = key
    return "; ".join(steps)


def typed(code):
    return "; ".join(tap(digit) for digit in code)


def free_port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def connect(port):
    """A connection to a simulator that is perhaps still starting."""
    for _ in range(300):
        try:
            return socket.create_connection(("127.0.0.1", port))
        except ConnectionRefusedError:
            time.sleep(0.02)
    raise AssertionError("the simulator did not start")


class Watch:
    """One run of the simulated watch. `script` uses the simulator's commands (scripts/sim cmflab --help)."""

    def __init__(self, folder, script, fresh=False, name="watch"):
        self.folder, self.port, self.name = pathlib.Path(folder), free_port(), name
        # scripts/e2e has just built it; running it directly spares four simultaneous Cargo start-ups
        program, = ROOT.glob("watch/target/simulated/*/debug/cmflab")
        command = [program, "--headless", "--realtime", "--tcp", str(self.port),
                   "--store", self.folder, "--frames", self.folder / "frames", "--do", script]
        self.process = subprocess.Popen(command + (["--fresh"] if fresh else []), stdout=subprocess.PIPE, stderr=subprocess.STDOUT)

    def stop(self):
        """Also ends a watch that a failed test left running."""
        self.process.kill()
        self.process.communicate()

    def finish(self):
        output, _ = self.process.communicate(timeout=60)
        assert self.process.returncode == 0, output.decode()
        if target := os.environ.get("SHOTS"):    # a folder, for those who want to look at them
            shutil.copytree(self.folder / "frames", pathlib.Path(target) / self.name, dirs_exist_ok=True)
        return [json.loads(line) for line in (self.folder / "frames/log.jsonl").read_text().splitlines()]


class Peer:
    """The fake phone on a background thread, with a record of the decrypted messages in both directions."""

    def __init__(self, port, phone):
        self.phone, self.port = phone, port
        self.heard, self.frames = [], []
        answer = phone.answer
        phone.answer = lambda plain: self.heard.append(plain) or answer(plain)
        self.link = None
        self.connect()

    def connect(self):
        self.link = connect(self.port)
        self.thread = threading.Thread(target=self.serve, args=(self.link,), daemon=True)
        self.thread.start()

    def serve(self, link):
        try:
            for line in link.makefile("r", encoding="ascii"):
                data = bytes.fromhex(line)
                self.frames.append(data)
                for frame in self.phone.receive(data):
                    link.sendall(frame.hex().encode() + b"\n")
        except OSError:
            pass  # the test, or the simulator, closed the connection

    def say(self, frames):
        """What the phone sends by itself."""
        for frame in frames:
            self.link.sendall(frame.hex().encode() + b"\n")

    def disconnect(self):
        """As a Bluetooth link that drops: the phone forgets its sessions."""
        self.link.shutdown(socket.SHUT_RDWR)
        self.link.close()
        self.thread.join()
        self.phone.current = self.phone.pending = None

    def commands(self):
        return [m[3] for m in self.heard if m[0] == cmflab.COMMAND]


def new_phone(folder):
    return Phone(Pairing(pathlib.Path(folder) / "phone.json", CODE))
