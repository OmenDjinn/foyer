#!/usr/bin/env python3
"""Write themes/lumen/NOTICE.md: where every file of the theme comes from, and its licence.

    scripts/make-lumen-notice.py [--check]

Run it again after a file was added to the theme or taken out of it: the lists come from the folder. `--check` writes nothing and
exits 1 when the notice is not up to date. A file of a kind this script does not know fails: it needs a source and a licence first.
SPDX-License-Identifier: GPL-3.0-only"""
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent / "themes/lumen"
HEAD = """# Lumen: where its files come from

The theme is part of Foyer, GPL-3.0-only, with the exception of the fonts. How it is laid out and how it moves was built from
measurements of the system pages of a console of 2020; nothing in this folder was copied or traced from it. There is no picture, sign,
word mark, logo, sound, music or font of any console or store in it. (`scripts/make-lumen-notice.py` writes this file.)
"""
PARTS = [
    ("Fonts (fonts/)", "fonts/*.ttf", """Noto Sans 2.015, Copyright 2022 The Noto Project Authors (https://github.com/notofonts/latin-greek-cyrillic). Licensed under the SIL Open
Font License, Version 1.1: `fonts/OFL.txt`. The files are unchanged."""),
    ("Signs (icons/)", "icons/*.svg", """Own work, GPL-3.0-only: thin line signs, drawn from numbers by `scripts/make-lumen-icons.py`. That script holds every one of them; nothing
was taken from an icon set."""),
    ("Pictures (assets/art/)", "assets/art/*", """Own work, GPL-3.0-only: computed by `scripts/make-lumen-art.py` (`entrance.png`: `scripts/make-entrance.py`) from nothing but
its own numbers."""),
    ("Sounds (assets/sounds/)", "assets/sounds/*.flac", """Own work, GPL-3.0-only: computed by `scripts/make-lumen-sounds.py`. No recording is in them."""),
    ("Music (assets/music/)", "assets/music/**/*.ogg", """Own work, GPL-3.0-only: five loops, computed by `scripts/make-lumen-music.py`. No recording is in them."""),
    ("Preview", "preview.png", """A picture of the theme itself, GPL-3.0-only. The game on it and the others in the row do not exist: their pictures are
made-up art, drawn by a program of our own."""),
]


def text() -> str:
    left = {p.relative_to(ROOT).as_posix() for p in ROOT.rglob("*") if p.is_file()}
    left = {p for p in left if not p.endswith((".slint", ".toml", ".md")) and p != "fonts/OFL.txt"}
    out = [HEAD]
    for title, glob, words in PARTS:
        files = sorted(p.relative_to(ROOT).as_posix() for p in ROOT.glob(glob) if p.is_file() and p.name != "OFL.txt")
        left -= set(files)
        if files:
            out.append(f"\n## {title}\n{words}\n" + "".join(f"* `{f}`\n" for f in files))
    if left:
        sys.exit("no source and licence is known for: " + ", ".join(sorted(left)))
    return "".join(out)


if __name__ == "__main__":
    f, t = ROOT / "NOTICE.md", text()
    if "--check" in sys.argv[1:]:
        sys.exit(0 if f.exists() and f.read_text() == t else "themes/lumen/NOTICE.md is not up to date: run scripts/make-lumen-notice.py")
    f.write_text(t)
    print(f"{f}: {t.count(chr(10) + '* ')} files")
