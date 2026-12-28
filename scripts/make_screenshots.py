#!/usr/bin/env python3
"""Makes the pictures of the watch in docs/images: the real watch app in the simulator, with made-up chats and music.

    python3 scripts/make_screenshots.py    # needs the packages `cryptography` and `Pillow`
"""

import pathlib
import subprocess
import sys
import tempfile

from PIL import Image, ImageDraw

ROOT = pathlib.Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))

from tests.simulator import CODE, Peer, Watch, new_phone, tap, typed, written  # noqa: E402

import fake_phone  # noqa: E402

OUT = ROOT / "docs/images"
RIM = 14    # pixels of grey around the round screen
SWIPE = "down 330 200; wait 40; move 280 205; wait 40; move 220 205; wait 40; up 220 205"
# Nobody in here exists. The names of the chats, then the text, the newest first.
fake_phone.CHATS = {
    1: ("Emma", ["Are you still coming tonight? 😊\n› Yes, leaving now\nGreat, table for 4 at eight 🎉"]),
    2: ("Hiking group", ["Leo: Sunday at 9?\nMia: I'm in 👍"]),
    3: ("Noah", ["Did you find the keys?\n› On the table\nThanks! 🙏"]),
    4: ("Dad", ["Call me when you can ❤️"]),
}
fake_phone.REPLIES = ["Yes", "No", "On my way!", "Call you later"]


def take(folder):
    """The app's screens, as files in folder/frames."""
    script = "; ".join([
        f"wait 200; {tap('music')}; {typed(CODE)}; wait 1500; shot home",
        f"{tap('music')}; wait 1200; shot music; {SWIPE}; wait 7500; shot cover; b; wait 300; b; wait 300",
        f"{tap('messages')}; wait 1200; shot chats; {tap('row 1')}; wait 1200; shot chat",
        f"{tap('quick')}; wait 500; shot replies; b; wait 500",
        f"{tap('write')}; wait 500; {written('on my way')}; wait 1000; shot keypad; b; wait 300; b; wait 300; b; wait 300",
        f"{tap('map')}; wait 1500; shot map",
    ])
    watch = Watch(folder, script, fresh=True)
    try:
        Peer(watch.port, new_phone(folder))
        watch.finish()
    finally:
        watch.stop()


def round_screen(path):
    """The picture as the round screen shows it, on a transparent ground."""
    screen = Image.open(path).convert("RGB")
    size, big = screen.width + 2 * RIM, 4    # drawn larger, for smooth edges

    def disc(inset):
        mask = Image.new("L", (size * big, size * big))
        ImageDraw.Draw(mask).ellipse([inset * big, inset * big, (size - inset) * big - 1, (size - inset) * big - 1], fill=255)
        return mask.resize((size, size), Image.Resampling.LANCZOS)

    face = Image.new("RGB", (size, size), (70, 72, 76))
    inside = Image.new("RGB", (size, size))
    inside.paste(screen, (RIM, RIM))
    face.paste(inside, mask=disc(RIM))
    face.putalpha(disc(0))
    return face


def main():
    subprocess.run([ROOT / "scripts/sim", "cmflab", "--help"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)    # builds it
    OUT.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as folder:
        take(folder)
        for name in ("home", "music", "cover", "chats", "chat", "replies", "keypad", "map"):
            round_screen(pathlib.Path(folder) / "frames" / f"{name}.png").save(OUT / f"{name}.png", optimize=True)


main()
