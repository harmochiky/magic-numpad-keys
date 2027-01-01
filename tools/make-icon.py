#!/usr/bin/env python3
"""Draws the app icon (a white key with "fn" on aluminium) and the four tray icons. Needs Pillow.

Only for changing the icons. The build uses the .ico files that are in assets/.
Usage: python3 tools/make-icon.py <a bold sans-serif .ttf>
"""
import sys
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

SIZES = [16, 20, 24, 32, 40, 48, 64, 128, 256]


def draw(size):
    s = size * 4  # drawn large, then scaled down for smooth edges
    im = Image.new("RGBA", (s, s))
    d = ImageDraw.Draw(im)
    u = s / 256
    small = size <= 24
    d.rounded_rectangle((4 * u, 4 * u, 252 * u, 252 * u), 46 * u, fill="#b3b4b8")
    m = 26 if small else 34
    d.rounded_rectangle((m * u, (m + 4) * u, (256 - m) * u, (256 - m + 6) * u), 26 * u, fill="#85868c")
    d.rounded_rectangle((m * u, m * u, (256 - m) * u, (256 - m) * u), 26 * u, fill="#fafafb")
    font = ImageFont.truetype(sys.argv[1], round((150 if small else 124) * u))
    d.text((128 * u, 122 * u), "fn", font=font, anchor="mm", fill="#2d2d32")
    return im.resize((size, size), Image.LANCZOS)


def tray(size, back):
    s = size * 8
    im = Image.new("RGBA", (s, s))
    d = ImageDraw.Draw(im)
    d.ellipse((2, 2, s - 3, s - 3), fill=back)
    font = ImageFont.truetype(sys.argv[1], round(s * 0.62))
    d.text((s / 2, s * 0.47), "fn", font=font, anchor="mm", fill="white")
    return im.resize((size, size), Image.LANCZOS)


def save(name, sizes, picture):
    images = [picture(s) for s in sizes]
    out = Path(__file__).resolve().parent.parent / "assets" / f"{name}.ico"
    images[-1].save(out, format="ICO", sizes=[(s, s) for s in sizes], append_images=images[:-1])


save("app", SIZES, draw)
for name, back in [("idle", "#69696e"), ("active", "#2d2d32"), ("fnlock", "#0078d4"), ("paused", "#be7814")]:
    save(f"tray-{name}", SIZES[:7], lambda s: tray(s, back))
