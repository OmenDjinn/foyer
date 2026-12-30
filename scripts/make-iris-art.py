#!/usr/bin/env python3
"""Make the few pictures of Iris (themes/iris/assets/art): original pictures, computed from nothing but this file and the signs of the theme.
Needs numpy, PIL and rsvg-convert. The same file gives the same bytes. SPDX-License-Identifier: GPL-3.0-only"""
import io
import subprocess
from pathlib import Path

import numpy as np
from PIL import Image

THEME = Path(__file__).resolve().parent.parent / "themes/iris"
OUT = THEME / "assets/art"

# what stands for a page or a program where only a picture can: over a game, and while it starts. The colours are those of
# components/door-art.slint
TILES = {
    "youtube": ("door-video", 0xCF3B48), "browser": ("door-web", 0x2A72D4), "spotify": ("door-music", 0x1C8A4C), "gallery": ("door-captures", 0x7450E6),
    "downloads": ("door-downloads", 0x0F8F80), "extensions": ("door-extensions", 0x2B8F43), "performance": ("door-speed", 0xB8690A),
    "shaders": ("door-shaders", 0xA043C4), "saves": ("door-saves", 0x3B62C9),
}

# the colours of the ring (components/ring.slint, Wheel.flower-low), clockwise from 3 o'clock in steps of 30 degrees
FLOWER = [0x5F3FD8, 0x7A53EA, 0xA17BF2, 0xC791E2, 0xEEAB62, 0xF1B43C, 0xF59A46, 0xF3765A, 0xE6597A, 0xC74CAB, 0x934ACC, 0x6C43D6, 0x5F3FD8]


def sign(name, size):
    """a sign of the theme in white, as an alpha channel"""
    svg = THEME / "icons" / f"{name}.svg"
    data = subprocess.run(["rsvg-convert", "-w", str(size), "-h", str(size), str(svg)], capture_output=True, check=True).stdout
    return np.asarray(Image.open(io.BytesIO(data)).convert("RGBA"))[..., 3].astype(np.float64) / 255


def tile(name, colour, n=320):
    """a plain colour, a little lighter at the top, with the sign in the middle"""
    y = np.linspace(0, 1, n)[:, None, None]
    c = np.array([colour >> 16 & 255, colour >> 8 & 255, colour & 255], np.float64)
    img = np.broadcast_to(c + (255 - c) * 0.10 * (1 - y), (n, n, 3)).copy()
    s = 132
    a = sign(name, s)[..., None]
    o = (n - s) // 2
    img[o:o + s, o:o + s] += (255 - img[o:o + s, o:o + s]) * a
    return Image.fromarray(np.clip(np.round(img), 0, 255).astype(np.uint8), "RGB")


def mote(n=64):
    """a soft white spot"""
    y, x = np.mgrid[0:n, 0:n] - (n - 1) / 2
    r = np.hypot(x, y) / (n / 2)
    out = np.full((n, n, 4), 255, np.uint8)
    out[..., 3] = np.round(255 * np.clip(1 - r, 0, 1) ** 2 * (1 + 2 * np.clip(r, 0, 1))).astype(np.uint8)
    return Image.fromarray(out, "RGBA")


def entrance(n=216):
    """the ring of the theme, which stands on the ground while the console starts again"""
    y, x = np.mgrid[0:n, 0:n] - (n - 1) / 2
    r = np.hypot(x, y)
    a = np.clip(np.minimum(r - (n / 2 - 18), (n / 2 - 2) - r) + 0.5, 0, 1)
    turn = (np.arctan2(y, x) / (2 * np.pi)) % 1
    stops = np.linspace(0, 1, len(FLOWER))
    rgb = np.dstack([np.interp(turn, stops, [c >> shift & 255 for c in FLOWER]) for shift in (16, 8, 0)])
    return Image.fromarray(np.dstack([np.round(rgb), np.round(a * 255)]).astype(np.uint8), "RGBA")


# the shade a figure stands on
FLOOR = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 60" width="800" height="240"><defs><radialGradient id="g">\
<stop offset="0" stop-color="#000000" stop-opacity="0.30"/><stop offset="0.5" stop-color="#000000" stop-opacity="0.10"/>\
<stop offset="1" stop-color="#000000" stop-opacity="0"/></radialGradient></defs><ellipse cx="100" cy="30" rx="100" ry="30" fill="url(#g)"/></svg>
"""


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    for name, (icon, colour) in TILES.items():
        tile(icon, colour).save(OUT / f"tile-{name}.png", optimize=True)
    mote().save(OUT / "mote.png", optimize=True)
    entrance().save(OUT / "entrance.png", optimize=True)
    (OUT / "floor.svg").write_text(FLOOR)
    for f in sorted(OUT.iterdir()):
        print(f.name, f.stat().st_size)


if __name__ == "__main__":
    main()
