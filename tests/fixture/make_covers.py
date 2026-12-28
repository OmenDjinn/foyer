#!/usr/bin/env python3
"""Draw a cover and a banner for every game of a fixture that has none (phase perf spec 5.1, the frame bench).

    make_covers.py FIXTURE-DIR [--jobs N]

FIXTURE-DIR is a folder tests/fixture/build_fixture.py made: it must hold the .lco-fixture marker, and never the
marker of a safety copy of real data (`keep=1` or `mode=copy`, scripts/live-backup.sh). For each game of
FIXTURE-DIR/data/lutris/pga.db (opened read-only) it writes data/lutris/coverart/<slug>.jpg, a 264x352 JPEG, and
data/lutris/banners/<slug>.jpg, a 184x69 JPEG cut from it, unless the file is there already (the synthetic games
900001 and up get theirs from seed_lutris.py). Each picture is drawn from the slug and the name alone, so the same
games give the same bytes. `build_fixture.py --covers` runs it after the games are made.

Ported from our own speed-check kit of 2026-11-26 (~/Dev/sandbox/lco-perf-2026-11-26/scripts/make_covers.py):
the marker check, the arguments, the per-file skip and the read-only open are new; the drawing is the same.
"""

import argparse
import hashlib
import os
import pathlib
import sqlite3
import sys
from multiprocessing import Pool

MARKER = ".lco-fixture"
COVER = (264, 352)
BANNER = (184, 69)


def refuse(msg):
    print(f"make_covers.py: {msg}", file=sys.stderr)
    sys.exit(2)


def fixture_ok(root: pathlib.Path) -> str | None:
    """None when root is a fixture this script may write into, else why not."""
    marker = root / MARKER
    if not marker.is_file():
        return f"{root} has no {MARKER} file: not a fixture of tests/fixture/build_fixture.py"
    words = marker.read_text(errors="replace").split()
    if "keep=1" in words or "mode=copy" in words:
        return f"{root} is a safety copy of real data ({MARKER} says keep=1 or mode=copy)"
    return None


def draw(job):
    """Write the missing cover and banner of one game; returns how many files it wrote."""
    lutris, slug, name = job
    cover = os.path.join(lutris, "coverart", slug + ".jpg")
    banner = os.path.join(lutris, "banners", slug + ".jpg")
    if os.path.exists(cover) and os.path.exists(banner):
        return 0
    from PIL import Image, ImageDraw, ImageFont

    h = hashlib.sha256(slug.encode()).digest()
    top = tuple(40 + h[i] % 160 for i in range(3))
    bottom = tuple(20 + h[3 + i] % 120 for i in range(3))
    g = Image.new("RGB", (1, 2))
    g.putpixel((0, 0), top)
    g.putpixel((0, 1), bottom)
    img = g.resize(COVER, Image.BILINEAR)
    d = ImageDraw.Draw(img)
    d.text((14, 150), name[:14], font=ImageFont.load_default(size=28), fill=(255, 255, 255))
    d.ellipse((60 + h[6] % 100, 230, 140 + h[6] % 100, 310), outline=(255, 255, 255), width=4)
    wrote = 0
    if not os.path.exists(cover):
        img.save(cover, "JPEG", quality=88)
        wrote += 1
    if not os.path.exists(banner):
        img.resize((BANNER[0], 245)).crop((0, 88, BANNER[0], 88 + BANNER[1])).save(banner, "JPEG", quality=88)
        wrote += 1
    return wrote


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("fixture")
    p.add_argument("--jobs", type=int, default=min(6, os.cpu_count() or 1))
    a = p.parse_args()
    root = pathlib.Path(a.fixture).resolve()
    why = fixture_ok(root)
    if why:
        refuse(why)
    lutris = root / "data" / "lutris"
    db = lutris / "pga.db"
    if not db.is_file():
        refuse(f"no {db}")
    con = sqlite3.connect(f"file:{db}?mode=ro", uri=True)
    try:
        rows = con.execute("SELECT slug, name FROM games WHERE slug IS NOT NULL AND slug != '' ORDER BY id").fetchall()
    finally:
        con.close()
    for sub in ("coverart", "banners"):
        (lutris / sub).mkdir(exist_ok=True)
    jobs = [(str(lutris), slug, name or slug) for slug, name in rows]
    with Pool(max(1, a.jobs)) as pool:
        wrote = sum(pool.map(draw, jobs, chunksize=100))
    print(f"make_covers.py: {len(rows)} games, {wrote} files written")


if __name__ == "__main__":
    main()
