#!/usr/bin/env python3
"""Seed four captures for the guide's Share tab (n88...): two clips and two screenshots of three made-up games, newest first
in the order below, with their thumbnails ready in the cache, so that no ffmpeg runs in the walk.
Usage: seed_captures.py FIXTURE EPOCH [--more]. `--more` makes the older captures of the Captures page (n101...)
instead, in FIXTURE/more, named and keyed as if they stood in FIXTURE; the walk's step `captures ../more` brings them
in, so the pictures before it keep their four. A clip's file is not a video: with the clock stopped (LCO_FROZEN_NOW) a clip shows
its thumbnail and no player starts. A thumbnail is named after the file's path, time and size, as `id` does in
crates/lco-core/src/captures.rs; if that rule changes, the strip shows cards without pictures."""
import hashlib
import os
import pathlib
import struct
import sys
import time

from PIL import Image, ImageDraw

fx, epoch = pathlib.Path(sys.argv[1]).resolve(), int(sys.argv[2])
more = sys.argv[3:] == ["--more"]
# where the files are written; their names and keys are always those of the place under FIXTURE itself
out = fx / "more" if more else fx
cache = out / "cache/lutris-console/captures"
cache.mkdir(parents=True, exist_ok=True)

# kind, game, seconds before the epoch, size of the picture, two colours, length of a clip in seconds
CAPTURES = [
    ("clip", "Blue Harbor", 9 * 60, (1920, 1080), (24, 74, 120), (240, 170, 90), 30.0),
    ("shot", "Alpha Strike", 3 * 3600, (2560, 1080), (96, 28, 36), (250, 210, 120), None),
    ("clip", "Mystery Quest", 26 * 3600, (1920, 1080), (38, 92, 58), (210, 235, 150), 312.0),
    ("shot", "Blue Harbor", 9 * 86400, (1440, 1080), (60, 44, 110), (190, 160, 250), None),
]


def picture(size, dark, light):
    """A sky from dark to light over a dark ground, a sun, and a white frame just inside the edge (a cropped picture
    loses it, so the goldens show a crop)."""
    w, h = size
    img = Image.new("RGB", size)
    d = ImageDraw.Draw(img)
    for y in range(h):
        t = y / (h - 1)
        d.line([(0, y), (w, y)], fill=tuple(round(a + (b - a) * t) for a, b in zip(dark, light)))
    r = h // 7
    d.ellipse([w * 2 // 3 - r, h // 2 - r, w * 2 // 3 + r, h // 2 + r], fill=(255, 250, 230))
    d.polygon([(0, h), (0, h * 3 // 4), (w // 4, h * 3 // 5), (w // 2, h * 4 // 5), (w, h * 7 // 10), (w, h)], fill=tuple(c // 3 for c in dark))
    e = h // 60
    d.rectangle([e, e, w - 1 - e, h - 1 - e], outline=(255, 255, 255), width=max(2, h // 200))
    return img

# nine clips and three screenshots, all older than the four above: two pages of videos
MORE = [
    ("clip" if n < 9 else "shot", ("Blue Harbor", "Alpha Strike", "Mystery Quest" if n < 9 else "Alpha Strike")[n % 3],
     (10 + n) * 86400 + n * 3607, (1920, 1080), ((n * 67) % 90 + 20, (n * 31) % 70 + 30, (n * 113) % 100 + 30),
     ((n * 53) % 90 + 160, (n * 97) % 90 + 150, (n * 29) % 110 + 130), 20.0 + n * 23 if n < 9 else None)
    for n in range(12)
]

for kind, game, ago, size, dark, light, length in MORE if more else CAPTURES:
    when = epoch - ago
    rel = pathlib.Path("home") / ("Videos" if kind == "clip" else "Pictures") / "Foyer" / game
    folder = out / rel
    folder.mkdir(parents=True, exist_ok=True)
    stamp = time.strftime("%Y-%m-%d %H-%M-%S", time.gmtime(when))
    path = folder / f"{game} {stamp}.{'mp4' if kind == 'clip' else 'png'}"
    img = picture(size, dark, light)
    if kind == "clip":
        path.write_bytes(b"not a video: a made-up clip of the picture net\n" * 64)
    else:
        img.save(path)
    os.utime(path, ns=(when * 10**9, when * 10**9))
    size_on_disk = path.stat().st_size
    key = hashlib.sha256(os.fsencode(fx / rel / path.name) + b"\0" + struct.pack("<QIQ", when, 0, size_on_disk)).digest()[:16].hex()
    small = img.copy()
    small.thumbnail((320, 180), Image.LANCZOS)
    small.save(cache / f"{key}.jpg", quality=95)
    if length is not None:
        (cache / f"{key}.len").write_text(f"{length}\n")
    print(key, path)
