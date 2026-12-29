"""Draws the sign of the program into crates/app/assets, as a picture and as an icon for Windows.

    python tools/icon.py
"""
import math
from pathlib import Path

from PIL import Image, ImageDraw

OUT = Path(__file__).resolve().parent.parent / "crates/app/assets"


def doodle():
    """The line of the ghost, in the units of the sign (17 wide). The same as in crates/ui/src/icons.rs."""
    out = [(4.4, 13.2)]
    for i in range(65):
        t = math.pi * (1 - i / 64)
        out.append((8.5 + 4.1 * math.cos(t), 7.9 - 4.4 * math.sin(t)))
    return out + [(12.6, 13.2), (10.6, 11.6), (8.5, 13.2), (6.4, 11.6), (4.4, 13.2)]


def sign(n):
    s = max(1, 2048 // n)
    big = n * s
    im = Image.new("RGBA", (big, big), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    d.rounded_rectangle((0, 0, big - 1, big - 1), big * 0.18, fill=(0x1D, 0x1D, 0x1D, 255))
    # Small pictures need thicker lines and less air around them.
    small = n <= 24
    air = 0.06 if small else 0.15
    k = big * (1 - 2 * air) / 17
    at = lambda p: (big * air + p[0] * k, big * air + p[1] * k)

    def line(points, w, colour):
        points = [at(p) for p in points]
        d.line(points, fill=colour, width=round(w))
        for x, y in points:
            d.ellipse((x - w / 2, y - w / 2, x + w / 2, y + w / 2), fill=colour)

    if not small:
        # Four dashes a side, corners included
        for a, b in [((1, 1), (16, 1)), ((16, 1), (16, 16)), ((16, 16), (1, 16)), ((1, 16), (1, 1))]:
            p = lambda t: (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t)
            for lo, hi in [(0, 0.14), (0.29, 0.43), (0.57, 0.71), (0.86, 1)]:
                line([p(lo), p(hi)], k * 1.1, (0xC8, 0xC8, 0xC8, 255))
    line(doodle(), k * (2.2 if small else 1.7), (0xF4, 0xC6, 0x4E, 255))
    return im.resize((n, n), Image.LANCZOS)


OUT.mkdir(exist_ok=True)
sign(256).save(OUT / "icon.png", optimize=True)
sizes = [16, 20, 24, 32, 48, 64, 256]
all = [sign(n) for n in sizes]
all[-1].save(OUT / "doodlewright.ico", sizes=[(n, n) for n in sizes], append_images=all[:-1])
