#!/usr/bin/python3
"""Changes a fixture library with Lutris's OWN code, the way Lutris does it (r6-SE-15).

Runs INSIDE the fixture environment, started through tests/bench/isolate.sh (see
tests/integration-core/run.sh and the `identity` test in crates/lco-ui). It refuses to run with
a HOME outside the fixture.

usage: lutris_ops.py FIXTURE-DIR mark | reinstall | reuse

  mark       puts game 900009 (the newest id) in the `favorite` category and in a user category
  reinstall  Game(900001).uninstall() (Lutris keeps the row: installed=0, runner="") and then
             games_db.add_or_update(...) with a NEW config name: the same row id comes back
  reuse      Game(900009).uninstall() and .delete(), then add_or_update(...) for another game:
             SQLite gives the new row the freed id 900009; Lutris leaves the category rows behind

Prints one JSON line with what happened.
"""

import json
import os
import sys

import gi

gi.require_version("Gtk", "3.0")

from gi.repository import Gtk  # noqa: E402,F401

fixture, op = os.path.realpath(sys.argv[1]), sys.argv[2]
home = os.path.realpath(os.path.expanduser("~"))
if not home.startswith(fixture + os.sep):
    sys.exit(f"lutris_ops.py: HOME={home} is not inside the fixture {fixture}; refusing")
for var in ("XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME"):
    if not os.path.realpath(os.environ.get(var, "")).startswith(fixture + os.sep):
        sys.exit(f"lutris_ops.py: {var} is not inside the fixture; refusing")

from lutris import settings  # noqa: E402
from lutris.database import categories, games as games_db  # noqa: E402
from lutris.game import Game  # noqa: E402
from lutris.startup import init_lutris  # noqa: E402

if not (settings.DATA_DIR + os.sep).startswith(fixture + os.sep):
    sys.exit("lutris_ops.py: Lutris data dir is outside the fixture; refusing")
init_lutris()


def category(name):
    found = categories.get_category_by_name(name)
    return found["id"] if found else categories.add_category(name, no_signal=True)


if op == "mark":
    categories.add_game_to_category(900009, category("favorite"))
    categories.add_game_to_category(900009, category("Shooters"))
    print(json.dumps({"op": op}))
elif op == "reinstall":
    Game(900001).uninstall()
    row = games_db.get_game_by_field(900001, "id")
    new_id = games_db.add_or_update(
        name="Bench Sleeper",
        slug="bench-sleeper",
        runner="linux",
        platform="Linux",
        installed=1,
        configpath="bench-sleeper-reinstalled",
    )
    print(json.dumps({"op": op, "after_uninstall": {"installed": row["installed"], "runner": row["runner"]}, "id": new_id}))
elif op == "reuse":
    game = Game(900009)
    game.uninstall()
    game.delete()
    new_id = games_db.add_or_update(
        name="New Thing",
        slug="new-thing",
        runner="wine",
        platform="Windows",
        installed=1,
        configpath="new-thing-2",
    )
    print(json.dumps({"op": op, "id": new_id}))
else:
    sys.exit(f"unknown op {op}")
