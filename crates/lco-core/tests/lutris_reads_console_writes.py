#!/usr/bin/python3
"""lutris_reads_console_writes.py (spec 10.1, lco-core; the hidden part of the live check L1): Lutris's own
Python, on a fixture copy, sees the categories, hidden games and favourites the console wrote.

Run INSIDE tests/bench/isolate.sh on a fixture (crates/lco-core/tests/fixture_db.rs
`lutris_reads_console_writes` runs it, through crates/lco-core/tests/readback.sh):

    lutris_reads_console_writes.py FIXTURE dump
        prints {"categories": {"<id>": [sorted Game(id).get_categories()]}} for every game
    lutris_reads_console_writes.py FIXTURE check EXPECTED-JSON
        EXPECTED = {"categories": {"<id>": [names]},     Game(id).get_categories()
                    "hidden": [ids], "favorite": [ids],   the ids whose Game.is_hidden / is_favorite is true
                    "views": {"<category or all>": [ids]}, the library window's query for that sidebar row
                                                          (lutriswindow.py: hidden games left out unless
                                                          the row is .hidden)
                    "sidebar": [names],                   the sidebar's category rows (sidebar.py: after
                                                          remove_unused_categories, reserved names left out)
                    "show_hidden": bool}                  the Show hidden games switch is sensitive
        prints one line per difference and exits 1, or prints PASS lutris_reads_console_writes.py.
        The sidebar's remove_unused_categories is a Lutris write: it runs last, on the copy.

Refuses (exit 3) before it imports Lutris unless FIXTURE has the .lco-fixture marker and HOME and every
XDG_* folder lie inside it; after the import, unless Lutris's database lies inside it too.
"""
import json
import os
import sys

NAME = "lutris_reads_console_writes.py"


def refuse(msg):
    print(f"{NAME}: {msg}; refusing", file=sys.stderr)
    sys.exit(3)


# Before the first `lutris` import (its logger makes <cache>/lutris/lutris.log at import; r28-TG-16): the
# marker, HOME and every XDG_* folder inside the fixture, as identity_real_lutris.py checks them.
fixture = os.path.realpath(sys.argv[1])
if not os.path.isfile(os.path.join(fixture, ".lco-fixture")):
    refuse(f"{fixture} has no .lco-fixture marker")
home = os.path.realpath(os.path.expanduser("~"))
if not home.startswith(fixture + os.sep):
    refuse(f"HOME={home} is not inside the fixture {fixture}")
for var in ("XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME", "XDG_STATE_HOME"):
    if var not in os.environ:
        refuse(f"{var} is not set")
for var, value in sorted(os.environ.items()):
    if not var.startswith("XDG_"):
        continue
    if var == "XDG_RUNTIME_DIR":
        if value != "/run/lgui/rt":
            refuse(f"XDG_RUNTIME_DIR={value} is not the sandbox's /run/lgui/rt")
    elif var.endswith("_DIRS"):
        refuse(f"{var} is set ({value})")
    elif value.startswith("/") and not os.path.realpath(value).startswith(fixture + os.sep):
        refuse(f"{var}={value} is not inside the fixture")

import gi  # noqa: E402

gi.require_version("Gtk", "3.0")
from gi.repository import Gtk  # noqa: E402,F401

mode = sys.argv[2]
from lutris import settings  # noqa: E402

if not os.path.realpath(settings.DB_PATH).startswith(fixture + os.sep):
    refuse(f"Lutris's database {settings.DB_PATH} is outside the fixture")

from lutris.database import categories as categories_db  # noqa: E402
from lutris.database import games as games_db  # noqa: E402
from lutris.game import Game  # noqa: E402

ids = sorted(int(g["id"]) for g in games_db.get_games())
seen = {str(i): sorted(Game(i).get_categories()) for i in ids}

if mode == "dump":
    print(json.dumps({"categories": seen}))
    sys.exit(0)
if mode != "check" or len(sys.argv) != 4:
    sys.exit("usage: lutris_reads_console_writes.py FIXTURE dump | check EXPECTED-JSON")

want = json.loads(sys.argv[3])
diffs = []


def same(what, got, expected):
    if got != expected:
        diffs.append(f"{what}: Lutris sees {got!r}, the console wrote {expected!r}")


same("the games", sorted(seen), sorted(want["categories"]))
for gid, names in sorted(want["categories"].items()):
    same(f"Game({gid}).get_categories()", seen.get(gid), sorted(names))
games = {i: Game(i) for i in ids}
same("Game.is_hidden", sorted(i for i, g in games.items() if g.is_hidden), sorted(want["hidden"]))
same("Game.is_favorite", sorted(i for i, g in games.items() if g.is_favorite), sorted(want["favorite"]))
for row, expected in sorted(want["views"].items()):
    # LutrisWindow.get_games_from_filters: the category row's games, .hidden left out unless it is the row
    included = [row] if row != "all" else None
    excluded = [".hidden"] if row != ".hidden" else []
    got = [int(i) for i in categories_db.get_game_ids_for_categories(included, excluded)]
    same(f"the library view of {row!r}", sorted(got), sorted(expected))
same("Show hidden games", bool(categories_db.get_game_ids_for_categories([".hidden"])), want["show_hidden"])
# LutrisSidebar.update_rows (last: remove_unused_categories writes the copy)
categories_db.remove_unused_categories()
rows = sorted(c["name"] for c in categories_db.get_categories() if not categories_db.is_reserved_category(c["name"]))
same("the sidebar's categories", rows, sorted(want["sidebar"]))

for line in diffs:
    print("DIFF " + line)
if diffs:
    print("FAIL lutris_reads_console_writes.py")
    sys.exit(1)
print("PASS lutris_reads_console_writes.py")
