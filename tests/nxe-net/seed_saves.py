#!/usr/bin/env python3
"""Seed the page Save backups (Theme API 1.54): save backups switched on, a folder of backups as Ludusavi leaves one, and what the
stand-in `fake-ludusavi` says of the saves that are there now.
Usage: seed_saves.py FIXTURE EPOCH. Writes config/lutris-console/saves.toml, data/lutris-console/saves/<game>/ (a mapping.yaml each, one
real picture in the newest backup of Blue Harbor) and FIXTURE/ludusavi (the folder LCO_LUDUSAVI_CONFIG names): games.json, a list of games
with an age, and Ludusavi's settings. No file of a save is really there: the page reads names, sizes and hashes out of the lists.
A few games of the library get another store (whole stores can be left out), and one is made a game that was added to Steam by hand.
The games are those of tests/fixture/build_fixture.py; so all states of the page are in it: needs a backup (never, changed), safe,
nothing found, not known to Ludusavi, left out (one by its name, one by the folder of its saves), and a backup of a game that is not in the
library."""
import json
import os
import pathlib
import sqlite3
import sys
import time

from PIL import Image, ImageDraw

fx, epoch = pathlib.Path(sys.argv[1]).resolve(), int(sys.argv[2])
shelf, own = fx / "data/lutris-console/saves", fx / "ludusavi"
for d in (shelf, own, fx / "config/lutris-console"):
    d.mkdir(parents=True, exist_ok=True)
(fx / "config/lutris-console/saves.toml").write_text('on = true\nafter = true\nplace = "console"\nfull = 4\nsmall = 0\nzip = false\n')

H, D, MB = 3600, 86400, 1 << 20
HOME = "/home/player"
# title here -> what Ludusavi calls it, where its saves are, the ages of its backups (the newest first), MB of the newest, files, what the
# saves are now: same | other N | new | none, and the note and the lock of one of the backups (its place in the list)
GAMES = {
    "Blue Harbor": ("Blue Harbor", ".local/share/BlueHarbor/saves", [5 * H, 26 * H, 3 * D, 6 * D], 84, 46, "same", (1, True, "Before the storm")),
    "Alpha Strike": ("Alpha Strike", ".config/alpha-strike", [26 * H, 2 * D + 5 * H, 9 * D], 12, 9, "other 3", None),
    "Gamma Rift": ("Gamma Rift: Deluxe Edition", "Games/gamma/drive_c/users/player/Documents/GammaRift", [2 * D, 3 * D + H, 4 * D, 5 * D], 152, 31, "same", (0, False, "New game plus")),
    "Echo Valley": ("Echo Valley", ".local/share/EchoValley", [5 * D, 13 * D], 3, 4, "same", None),
    "Bench Sleeper": ("Bench Sleeper", ".config/bench-sleeper", [], 1, 2, "new", None),
    "Delta Quarry": ("Delta Quarry", ".config/delta-quarry", [], 7, 12, "new", None),
    "Steam Sample": ("Steam Sample", ".local/share/Steam/userdata/1/99999/remote", [3 * D + 4 * H], 40, 17, "same", None),
    "Lunar Junction 0016": ("Lunar Junction", ".local/share/LunarJunction", [19 * D, 21 * D], 26, 8, "same", None),
    "Lunar Garden 0011": ("Lunar Garden", "Games/lunar-garden/drive_c/users/player/Saved Games", [], 0, 0, "none", None),
    "Frozen Trail 0008": ("Frozen Trail", ".local/share/FrozenTrail", [], 4, 5, "new", None),
    "Broken Summit 0034": ("Broken Summit", ".config/broken-summit", [], 5, 3, "new", None),
}
# backups of a game that is not in the library any more
GONE = ("Old Lighthouse", ".local/share/OldLighthouse", [24 * D], 9, 6)


def when(t):
    return time.strftime("%Y-%m-%dT%H:%M:%S.000000000Z", time.gmtime(t))


def picture(file):
    """What a game would keep of the place it was saved at: an evening over water, a boat."""
    w, h = 1280, 720
    im = Image.new("RGB", (w, h))
    d = ImageDraw.Draw(im)
    for y in range(h):
        t = min(1, y / (h * 0.62))
        d.line([(0, y), (w, y)], fill=tuple(round(a + (b - a) * t) for a, b in zip((22, 40, 92), (244, 158, 96))))
    d.ellipse([760, 330, 880, 450], fill=(255, 236, 190))
    d.rectangle([0, 446, w, h], fill=(20, 62, 92))
    for i in range(26):
        y = 456 + i * i * 0.42
        d.line([(820 - 60 - i * 9, y), (820 + 60 + i * 9, y)], fill=(236 - i * 5, 170 - i * 3, 120), width=2)
    d.polygon([(250, 520), (470, 520), (430, 566), (290, 566)], fill=(34, 26, 34))
    d.polygon([(356, 300), (356, 510), (468, 510)], fill=(246, 240, 226))
    d.polygon([(346, 340), (346, 510), (268, 510)], fill=(224, 214, 200))
    d.line([(352, 286), (352, 522)], fill=(34, 26, 34), width=6)
    # a little grain: a flat drawing is so small as a file that the page takes it for an icon (under 8 KB)
    at = 1
    for _ in range(9000):
        at = at * 48271 % 2147483647
        x, y = at % w, at // w % h
        c = im.getpixel((x, y))
        im.putpixel((x, y), tuple(min(255, v + 7) for v in c))
    file.parent.mkdir(parents=True, exist_ok=True)
    im.save(file)


def listing(title, folder, ages, mb, files, mark):
    """The mapping.yaml of one game: every backup a whole one; from one to the next a file or two came and some changed."""
    out = [f'---\nname: "{title}"', 'drives:\n  drive-0: ""', "backups:"]
    n = len(ages)
    for i in range(n - 1, -1, -1):                       # the oldest first, as Ludusavi keeps them
        at = epoch - ages[i]
        id = "backup-" + time.strftime("%Y%m%dT%H%M%SZ", time.gmtime(at))
        have = max(1, files - i * 2)
        out.append(f'  - name: {id}\n    when: "{when(at)}"\n    os: linux')
        if mark and mark[0] == i:
            if mark[1]:
                out.append("    locked: true")
            if mark[2]:
                out.append(f'    comment: "{mark[2]}"')
        out.append("    files:")
        each = mb * MB * (100 - 4 * i) // 100 // have
        for f in range(have):
            changed = n - i if f % 3 == 0 else 0         # every third file is another one in each backup
            out.append(f"      {HOME}/{folder}/save{f:02}.dat:\n        hash: h{f}x{changed}\n        size: {each}")
        out.append("    registry:\n      hash: ~\n    children: []")
    d = shelf / title.replace(":", "_")
    d.mkdir(parents=True, exist_ok=True)
    (d / "mapping.yaml").write_text("\n".join(out) + "\n")
    return d, "backup-" + time.strftime("%Y%m%dT%H%M%SZ", time.gmtime(epoch - ages[0]))


# game of the library -> the store it is from (Lutris' word)
STORES = {"Distant Trail 0010": "gog", "Golden Drift 0012": "gog", "Pale Garden 0014": "gog", "Jade Meridian 0025": "egs"}
BY_HAND = "Cobalt Echo 0031"
db = sqlite3.connect(fx / "data/lutris/pga.db")
for name, store in STORES.items():
    assert db.execute("UPDATE games SET service = ?, service_id = id WHERE name = ?", (store, name)).rowcount == 1, name
(config,), = db.execute("SELECT configpath FROM games WHERE name = ?", (BY_HAND,)).fetchall()
db.execute("UPDATE games SET service = NULL, service_id = NULL WHERE name = ?", (BY_HAND,))
db.commit()
db.close()
# Steam gives such a game a number of its own, 2^31 or more; Lutris has it in the game's file
yml = fx / f"data/lutris/games/{config}.yml"
assert "appid:" in yml.read_text()
yml.write_text("game:\n  appid: '3000000031'\n")

table = {}
for name, (title, folder, ages, mb, files, now, mark) in GAMES.items():
    table[title] = {"name": name, "folder": f"{HOME}/{folder}", "mb": mb, "files": files, "now": now}
    if ages:
        d, newest = listing(title, folder, ages, mb, files, mark)
        if name == "Blue Harbor":
            p = d / newest / "drive-0" / "home/player" / folder / "photo.png"
            picture(p)
            os.utime(p, (epoch - ages[0], epoch - ages[0]))
listing(*GONE, None)
(own / "games.json").write_text(json.dumps({"epoch": epoch, "games": table}, indent=1))
# Ludusavi's own settings: one game is left out of the backups, and the folder of another one's saves; and its list of games, fetched four
# days ago
(own / "config.yaml").write_text(f"""---
backup:
  ignoredGames:
    - Broken Summit
  filter:
    ignoredPaths:
      - {HOME}/.local/share/FrozenTrail
roots: []
""")
(own / "manifest.yaml").write_text("--- {}\n")
os.utime(own / "manifest.yaml", (epoch - 4 * D, epoch - 4 * D))
print("saves:", len(table), "games,", len(list(shelf.iterdir())), "with backups")
