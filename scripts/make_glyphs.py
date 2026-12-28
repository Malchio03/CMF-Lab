#!/usr/bin/env python3
"""Draws the letters and symbols of the watch app into watch/app/src/glyphs.rs.

    python3 scripts/make_glyphs.py <folder with Inter-Regular.otf and Inter-SemiBold.otf>

Needs Pillow. The JetBrains Runtime that builds the companion has the fonts in lib/fonts. Every pixel has one of four
strengths, so edges look smooth. A row that repeats is stored once: letters are full of upright strokes, and one tall
rectangle is also quicker to draw than many flat ones. Letters share their rows: those of "À" end with those of "A".
"""

import math
import pathlib
import sys

from PIL import Image, ImageChops, ImageDraw, ImageFont, ImageOps

DESIGN = pathlib.Path(__file__).parent.parent / "watch/design/symbols.webp"
# Noto Color Emoji, drawn by watch/design/emoji.html
EMOJI_SHEET = pathlib.Path(__file__).parent.parent / "watch/design/emoji.png"
EMOJI = "😂🤣😊😍🥰😘😄😅😆😉😎🙂😋😜🤔🙄😏😴😢😭😱😡😳🥺😔😇🤗🤦🤷👍👎👏🙏💪👌✌👋🤞🫶👀🔥✨🎉💯✅❌⭐🎂💋🌹☀"
EMOJI_SIZE = 18
TARGET = pathlib.Path(__file__).parent.parent / "watch/app/src/glyphs.rs"
ASCII = [chr(c) for c in range(0x20, 0x7F)]
LATIN = [chr(c) for c in range(0xC0, 0x100) if c not in (0xD7, 0xF7)]
SIGNS = list("¡¿«»‹›°·–—’“”•…€♥□")    # □ stands for all others
EXTENDED = list("ĀāĂăĄąĆćČčĎďĐđĒēĘęĚěĞğĢģĪīĮįİıĶķĹĺĻļĽľŁłŃńŅņŇňŌōŐőŒœŔŕŘřŚśŞşŠšŢţŤťŪūŮůŰűŲųŸŹźŻżŽžȘșȚțẞ")
ITALIAN = list("àèéìòùÀÈÉÌÒÙ")
FONTS = [
    ("BODY", "Inter-Regular.otf", 22, ASCII + LATIN + SIGNS + EXTENDED),
    ("LARGE", "Inter-SemiBold.otf", 36, ASCII + ITALIAN + list("’…–")),  # a text with other letters is shown in BODY
]


def encode(image):
    """(width, height, bytes): for each different row its number of repetitions, then two bits for each pixel."""
    rows = []
    for y in range(image.height):
        levels = [(image.getpixel((x, y)) * 3 + 127) // 255 for x in range(image.width)]
        packed = bytes(sum(level << 2 * i for i, level in enumerate(levels[x:x + 4])) for x in range(0, len(levels), 4))
        if rows and rows[-1][1] == packed:
            rows[-1][0] += 1
        else:
            rows.append([1, packed])
    return image.width, image.height, b"".join(bytes([count]) + packed for count, packed in rows)


def trimmed(image):
    box = image.point(lambda v: 255 if v > 42 else 0).getbbox()
    return (image.crop(box), box) if box else (Image.new("L", (0, 0)), (0, 0, 0, 0))


def emoji(character):
    """In one colour: what is bright stays bright."""
    column, row = EMOJI.index(character) % 10, EMOJI.index(character) // 10
    cell = Image.open(EMOJI_SHEET).convert("RGB").crop((100 * column, 100 * row, 100 * column + 100, 100 * row + 100))
    grey = cell.convert("L")
    box = grey.point(lambda v: 255 if v > 20 else 0).getbbox()
    red, green, blue = cell.split()
    if character == "✅":    # white on green, which is nearly as bright
        image = red
    else:    # red is dark to the eye, but a rose is not a shadow
        image = Image.blend(grey, ImageChops.lighter(ImageChops.lighter(red, green), blue), 0.35)
    image = image.crop(box)
    values = sorted(v for v in image.getdata() if v > 25)
    dark, bright = values[len(values) * 3 // 100], values[len(values) * 3 // 4]
    if character == "✅":
        dark, bright = 0, 255
    image = image.point(lambda v: 0 if v < 12 else max(0, min(255, 50 + (v - dark) * 205 // (bright - dark))))
    scale = EMOJI_SIZE / max(image.size)
    return image.resize((round(image.width * scale), round(image.height * scale)), Image.Resampling.LANCZOS)


def shared(pieces):
    """One array with all of them in it, and where each begins."""
    chains = []
    for piece in sorted(set(pieces), key=lambda piece: (-len(piece), piece)):
        if not any(piece in longer for longer in chains):
            chains.append(piece)
    # joins the two that overlap most, again and again; the shortest array of all would take far too long to find
    for overlap in range(max(map(len, chains)), 0, -1):
        starts = {}
        for i, chain in enumerate(chains):
            if len(chain) > overlap:
                starts.setdefault(chain[:overlap], []).append(i)
        for i in range(len(chains)):
            while chains[i]:
                following = next((j for j in starts.get(chains[i][-overlap:], []) if j != i and chains[j]), None)
                if following is None:
                    break
                chains[i] += chains[following][overlap:]
                chains[following] = b""
    data = b"".join(chains)
    return data, [data.index(piece) for piece in pieces]


def font(name, file, size, characters):
    face = ImageFont.truetype(file, size, layout_engine=ImageFont.Layout.BASIC)
    capital = -face.getbbox("H", anchor="ls")[1]
    glyphs = []
    for character in sorted(characters):
        canvas = Image.new("L", (3 * size, 3 * size))
        ImageDraw.Draw(canvas).text((size, 2 * size), character, 255, face, anchor="ls")
        cut, (left, top, _, _) = trimmed(canvas)
        width, height, rows = encode(cut)
        advance = round(face.getlength(character))
        # y counts from the top of the capitals
        y = top - 2 * size + capital if width else 0
        glyphs.append((ord(character), rows, left - size if width else 0, y, width, height, advance))
    if name == "BODY":
        for character in EMOJI:
            width, height, rows = encode(trimmed(emoji(character))[0])
            room = EMOJI_SIZE + 2
            # the table has 16 bits for a code: 1F602 becomes F602, where Unicode has nothing that a font would show
            glyphs.append((ord(character) & 0xFFFF, rows, (room - width) // 2, (capital - height) // 2, width, height, room))
    glyphs.sort()
    data, places = shared([rows for _, rows, *_ in glyphs])
    glyphs = [(code, at, *rest) for (code, _, *rest), at in zip(glyphs, places)]
    lines = [f"    Glyph {{ code: 0x{c:X}, at: {at}, x: {x}, y: {y}, w: {w}, h: {h}, advance: {a} }}," for c, at, x, y, w, h, a in glyphs]
    print(f"{name}: {len(glyphs)} glyphs, {len(data)} bytes and {12 * len(glyphs)} for the table")
    return (f"/// {file.stem} {size} px.\npub static {name}: Font = Font {{ capital: {capital}, glyphs: &{name}_GLYPHS, rows: &{name}_ROWS }};\n"
            f"static {name}_GLYPHS: [Glyph; {len(glyphs)}] = [\n" + "\n".join(lines) + "\n];\n" + array(f"{name}_ROWS", data))


def array(name, data):
    lines = ["    " + ", ".join(map(str, data[i:i + 24])) + "," for i in range(0, len(data), 24)]
    return f"static {name}: [u8; {len(data)}] = [\n" + "\n".join(lines) + "\n];\n"


FINE = 8    # symbols are drawn this many times larger


class Pen:
    def __init__(self, width, height):
        self.image = Image.new("L", (width * FINE, height * FINE))
        self.draw = ImageDraw.Draw(self.image)

    def disc(self, x, y, r, value=255):
        self.draw.ellipse([(x - r) * FINE, (y - r) * FINE, (x + r) * FINE, (y + r) * FINE], value)

    def shape(self, *points, value=255):
        self.draw.polygon([(x * FINE, y * FINE) for x, y in points], value)

    def line(self, *points, width, value=255):
        """With round ends and bends."""
        for (x0, y0), (x1, y1) in zip(points, points[1:]):
            length = math.hypot(x1 - x0, y1 - y0) or 1
            dx, dy = (y1 - y0) / length * width / 2, (x0 - x1) / length * width / 2
            self.shape((x0 + dx, y0 + dy), (x1 + dx, y1 + dy), (x1 - dx, y1 - dy), (x0 - dx, y0 - dy), value=value)
        for x, y in points:
            self.disc(x, y, width / 2, value)

    def arc(self, x, y, r, start, end, width, value=255):
        """Degrees clockwise from straight up."""
        turns = [math.radians(start + (end - start) * i / 60) for i in range(61)]
        self.line(*[(x + r * math.sin(t), y - r * math.cos(t)) for t in turns], width=width, value=value)

    def done(self):
        return self.image.resize((self.image.width // FINE, self.image.height // FINE), Image.Resampling.LANCZOS)


def cut(box, height, invert=False):
    """A symbol from the design. Orange counts as much as white: the watch chooses the colour."""
    left, top, right, bottom = box
    red, green, blue = Image.open(DESIGN).convert("RGB").crop((left - 3, top - 3, right + 3, bottom + 3)).split()
    image = ImageChops.lighter(ImageChops.lighter(red, green), blue)
    if invert:
        image = ImageChops.invert(image)
    image = image.point(lambda v: min(255, max(0, (v - 40) * 255 // 175)))
    scale = height / (bottom - top)
    return image.resize((round(image.width * scale), round(image.height * scale)), Image.Resampling.LANCZOS)


# What the design does not have, in its style: even strokes with round ends.
STROKE = 11


def arrow(*way, head):
    """A way that ends in an arrowhead in the direction `head`, in degrees."""
    pen = Pen(76, 76)
    pen.line(*way, width=STROKE)
    x, y = way[-1]
    for side in (head + 135, head - 135):
        t = math.radians(side)
        pen.line((x, y), (x + 23 * math.sin(t), y - 23 * math.cos(t)), width=STROKE)
    return pen.done()


def roundabout():
    """The way they turn where one drives on the left; the watch mirrors it."""
    pen = Pen(76, 76)
    pen.line((36, 50), (36, 69), width=STROKE)
    pen.arc(36, 30, 20, 180, 450, STROKE)
    for end in ((43, 24), (69, 24)):
        pen.line((56, 37), end, width=STROKE)
    return pen.done()


def user():
    pen = Pen(36, 40)
    pen.line((18, 4), (32, 35), (18, 28), (4, 35), (18, 4), width=4)
    pen.shape((18, 4), (32, 35), (18, 28), (4, 35))
    return pen.done()


def gear():
    pen = Pen(28, 28)
    for i in range(8):
        t = math.radians(45 * i)
        pen.line((14, 14), (14 + 11 * math.sin(t), 14 - 11 * math.cos(t)), width=5)
    pen.disc(14, 14, 9.5)
    pen.disc(14, 14, 4.5, 0)
    return pen.done()


SYMBOLS = {
    "WHATSAPP": lambda: cut((59, 102, 144, 187), 64),
    "SPOTIFY": lambda: cut((223, 114, 308, 175), 48),
    "METROLIST": lambda: cut((388, 102, 472, 186), 64),
    "MAPS": lambda: cut((565, 105, 624, 185), 64),
    "BACK": lambda: cut((903, 111, 944, 182), 22),
    "BLUETOOTH": lambda: cut((239, 260, 287, 344), 26),
    "DELETE": lambda: cut((222, 430, 305, 489), 24),
    "PLAY": lambda: cut((84, 590, 121, 631), 42, invert=True),
    "PAUSE": lambda: cut((238, 582, 289, 640), 40),
    "PREVIOUS": lambda: cut((401, 583, 455, 641), 42),
    "SPEAKER": lambda: cut((721, 579, 763, 644), 28),
    "LOUDER": lambda: cut((721, 579, 802, 644), 44),
    "QUIETER": lambda: cut((887, 579, 966, 644), 44),
    "STRAIGHT": lambda: cut((570, 728, 622, 800), 72),
    "RIGHT": lambda: cut((890, 728, 962, 798), 70),
    "U_TURN": lambda: cut((60, 879, 124, 951), 72),
    "POSITION": lambda: cut((225, 878, 303, 957), 72),
    "DESTINATION": lambda: cut((405, 880, 455, 955), 70),
    "SLIGHT": lambda: arrow((24, 70), (24, 46), (56, 14), head=45),
    "SHARP": lambda: arrow((18, 70), (18, 12), (58, 52), head=135),
    "ROUNDABOUT": roundabout, "USER": user, "GEAR": gear,
}


def main():
    folder = pathlib.Path(sys.argv[1])
    parts = [
        "//! Written by scripts/make_glyphs.py: change that.\n"
        "//!\n//! The letters are Inter, copyright (c) 2020 The Inter Project Authors, under the SIL Open Font License 1.1:\n"
        "//! LICENSES/Inter-OFL.txt. The emoji are Noto Color Emoji, copyright 2022 Google Inc., under the same license:\n"
        "//! LICENSES/Noto-Emoji-OFL.txt. The symbols are from watch/design/symbols.webp.\n\nuse crate::paint::{Font, Glyph, Symbol};\n",
    ]
    parts += [font(name, folder / file, size, characters) for name, file, size, characters in FONTS]
    total = 0
    for name, draw in SYMBOLS.items():
        width, height, rows = encode(trimmed(draw())[0])
        total += len(rows)
        parts.append(f"pub static {name}: Symbol = Symbol {{ w: {width}, h: {height}, rows: &{name}_ROWS }};\n" + array(f"{name}_ROWS", rows))
    print("symbols:", total, "bytes")
    TARGET.write_text("\n".join(parts))
    if len(sys.argv) > 2:    # a picture of the symbols, to look at
        sheet = Image.new("L", (80 * len(SYMBOLS), 110))
        for i, draw in enumerate(SYMBOLS.values()):
            sheet.paste(draw(), (80 * i + 2, 2))
        for i, character in enumerate(EMOJI):
            sheet.paste(emoji(character), (24 * i + 2, 86))
        sheet.save(sys.argv[2])


if __name__ == "__main__":
    main()
