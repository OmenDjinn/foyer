#!/usr/bin/python3
"""Run INSIDE tests/bench/isolate.sh on a fixture: use Lutris's own Game API on the fixture's pga.db.

    lutris_flags.py FIXTURE read  ID...           print {"id": [is_favorite, is_hidden]}
    lutris_flags.py FIXTURE write ACTION ID       ACTION = fav-on|fav-off|hide-on|hide-off (Lutris writes)
    lutris_flags.py FIXTURE cats  ID...           print {"id": sorted Game(id).get_categories()}
    lutris_flags.py FIXTURE cat add GAME NAME     Game(GAME).add_category(NAME) (makes NAME when missing)
    lutris_flags.py FIXTURE cat remove GAME NAME  Game(GAME).remove_category(NAME), then
                                                  remove_unused_categories() (what Lutris does at its
                                                  next refresh: an emptied category goes)
    lutris_flags.py FIXTURE cat rename CID NEW    categories.redefine_category(CID, NEW)
    lutris_flags.py FIXTURE cat delete CID        categories.remove_category(CID)
    lutris_flags.py FIXTURE cat prune             categories.remove_unused_categories() (Lutris's sidebar
                                                  refresh: empty categories and orphan links go)

Refuses (exit 3) before it imports Lutris unless FIXTURE has the .lco-fixture marker and HOME and every
XDG_* folder lie inside it; after the import, unless Lutris's database lies inside it too.
"""
import json
import os
import sys

NAME = "lutris_flags.py"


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

from lutris import settings  # noqa: E402

if not os.path.realpath(settings.DB_PATH).startswith(fixture + os.sep):
    refuse(f"Lutris's database {settings.DB_PATH} is outside the fixture")

from lutris.game import Game  # noqa: E402

mode = sys.argv[2]
if mode == "read":
    out = {}
    for i in sys.argv[3:]:
        g = Game(int(i))
        out[i] = [g.is_favorite, g.is_hidden]
    print(json.dumps(out))
elif mode == "cats":
    print(json.dumps({i: sorted(Game(int(i)).get_categories()) for i in sys.argv[3:]}))
elif mode == "cat":
    from lutris.database import categories as categories_db  # noqa: E402

    action = sys.argv[3]
    if action == "add":
        Game(int(sys.argv[4])).add_category(sys.argv[5], no_signal=True)
    elif action == "remove":
        Game(int(sys.argv[4])).remove_category(sys.argv[5], no_signal=True)
        categories_db.remove_unused_categories()
    elif action == "rename":
        categories_db.redefine_category(int(sys.argv[4]), sys.argv[5], no_signal=True)
    elif action == "delete":
        categories_db.remove_category(int(sys.argv[4]), no_signal=True)
    elif action == "prune":
        categories_db.remove_unused_categories()
    else:
        sys.exit(f"lutris_flags.py: unknown cat action {action}")
    print("ok")
elif mode == "write":
    action, gid = sys.argv[3], int(sys.argv[4])
    g = Game(gid)
    {"fav-on": lambda: g.mark_as_favorite(True), "fav-off": lambda: g.mark_as_favorite(False),
     "hide-on": lambda: g.mark_as_hidden(True), "hide-off": lambda: g.mark_as_hidden(False)}[action]()
    print("ok")
