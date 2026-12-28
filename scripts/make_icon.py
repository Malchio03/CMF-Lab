#!/usr/bin/env python3
"""Draws the app's icon for the watch's menu: watch/design/icon.png, and watch/app/icon.wp2icon in the SDK's format.

    python3 scripts/make_icon.py

Needs Pillow. A white flask, for "Lab", on the orange of the app. It fills a circle of 96 pixels, like the icons of the
SDK's examples.
"""

import pathlib

from PIL import Image, ImageDraw

import sdk

SIDE = 96
FINE = 8    # drawn this much larger, then reduced: smooth edges
TOP, BOTTOM = (0xFF, 0x92, 0x4A), (0xEE, 0x4E, 0x0C)
WATCH = pathlib.Path(__file__).parent.parent / "watch"


def scaled(*points):
    return [(x * FINE, y * FINE) for x, y in points]


def line(draw, points, width, fill):
    """With round ends and corners."""
    draw.line(scaled(*points), fill, width * FINE, joint="curve")
    for x, y in points:
        r = width / 2
        draw.ellipse(scaled((x - r, y - r), (x + r, y + r)), fill)


def icon():
    size = SIDE * FINE
    column = Image.new("RGB", (1, size))
    for y in range(size):
        column.putpixel((0, y), tuple(round(a + (b - a) * y / size) for a, b in zip(TOP, BOTTOM)))
    disc = Image.new("L", (size, size))
    ImageDraw.Draw(disc).ellipse((0, 0, size - 1, size - 1), 255)

    flask = Image.new("L", (size, size))
    draw = ImageDraw.Draw(flask)
    line(draw, [(41, 25), (41, 42), (27, 65), (30, 71), (66, 71), (69, 65), (55, 42), (55, 25)], 5, 255)
    line(draw, [(37, 25), (59, 25)], 5, 255)
    draw.polygon(scaled((33, 56), (63, 56), (69, 65), (66, 71), (30, 71), (27, 65)), 255)
    for x, y, r in ((44, 62, 2.6), (53, 65, 1.8)):    # bubbles
        draw.ellipse(scaled((x - r, y - r), (x + r, y + r)), 0)

    image = column.resize((size, size)).convert("RGBA")
    image.paste((255, 255, 255, 255), mask=flask)
    image.putalpha(disc)
    return image.resize((SIDE, SIDE), Image.Resampling.LANCZOS)


def main():
    sdk.load()
    from wp2apps.icon import encode
    image = icon()
    image.save(WATCH / "design/icon.png")
    (WATCH / "app/icon.wp2icon").write_bytes(encode(*image.size, image.tobytes()))


main()
