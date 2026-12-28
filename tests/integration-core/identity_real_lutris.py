#!/usr/bin/python3
"""Changes a fixture library with Lutris's OWN code, for it_identity_real_lutris (spec 11, "L6 is gone").

Runs INSIDE tests/bench/isolate.sh (see identity-real-lutris.sh). Lutris's own code is not behind the
helper's guard, so before the first `lutris` import this script checks that HOME and every XDG_* folder
lie under the fixture (XDG_RUNTIME_DIR: the sandbox's private /run/lgui/rt) and exits 3 otherwise.

usage: identity_real_lutris.py FIXTURE-DIR OP [ARG...]

  uninstall ID            Game(ID).uninstall(): Lutris keeps the row (installed=0, runner="")
  runner ID RUNNER        the Configure window's save path after a runner change
                          (gui/config/game_common.py: _switch_runner, then on_save)
  delete ID               Game(ID).uninstall() then Game(ID).delete()
  mark ID CATEGORY...     categories.add_game_to_category (made by name when missing)
  add NAME SLUG RUNNER    the Add Game window's save path (on_save with no game): Game(), a new
                          LutrisConfig, Game.save(); SQLite gives the new row max(id)+1
  rename ID SLUG          the Configure window's save after the identifier (slug) changed
                          (gui/config/game_common.py on_save): rename_config moves games/<old>.yml to
                          <SLUG>-<the same timestamp>.yml, then Game.save() (it_identity_real_lutris_rename,
                          added by the data agent, R3-2)

Prints one JSON line with what Lutris wrote (the pga.db row after the step).
"""

import json
import os
import sys
import time

fixture = os.path.realpath(sys.argv[1])
op, args = sys.argv[2], sys.argv[3:]


def refuse(msg):
    print(f"identity_real_lutris.py: {msg}; refusing", file=sys.stderr)
    sys.exit(3)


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
from lutris.config import LutrisConfig, make_game_config_id, rename_config  # noqa: E402
from lutris.database import categories, games as games_db  # noqa: E402
from lutris.game import Game  # noqa: E402
from lutris.startup import init_lutris  # noqa: E402

if not (settings.DATA_DIR + os.sep).startswith(fixture + os.sep):
    refuse(f"Lutris's data folder {settings.DATA_DIR} is outside the fixture")
init_lutris()

KEYS = ("id", "name", "slug", "runner", "configpath", "installed", "service", "service_id")


def row(game_id):
    found = games_db.get_game_by_field(game_id, "id")
    return {k: found.get(k) for k in KEYS} if found else None


def wait_for_next_second(config_id):
    """make_game_config_id is `<slug>-<int(time)>`: wait until it cannot repeat config_id."""
    stamp = config_id.rsplit("-", 1)[-1]
    if stamp.isdigit():
        while int(time.time()) <= int(stamp):
            time.sleep(0.05)


if op == "uninstall" and len(args) == 1:
    Game(int(args[0])).uninstall()
    print(json.dumps({"op": op, "row": row(int(args[0]))}))
elif op == "runner" and len(args) == 2:
    game_id, runner = int(args[0]), args[1]
    game = Game(game_id)
    before = row(game_id)
    wait_for_next_second(game.game_config_id)
    # _switch_runner: a new game-level config for the new runner
    config = LutrisConfig(runner_slug=runner, level="game")
    # on_save
    if not config.game_config_id:
        config.game_config_id = make_game_config_id(game.slug)
    game.is_installed = True
    game.config = config
    new_config_id = rename_config(game.config.game_config_id, game.slug)
    if new_config_id:
        game.config.game_config_id = new_config_id
    game.runner_name = runner
    # (on_save also extracts an icon for the runner; that writes no pga.db row and is left out)
    game.save()
    print(json.dumps({"op": op, "before": before, "row": row(game_id)}))
elif op == "delete" and len(args) == 1:
    game = Game(int(args[0]))
    game.uninstall()
    game.delete()
    print(json.dumps({"op": op, "row": row(int(args[0]))}))
elif op == "mark" and len(args) >= 2:
    game_id = int(args[0])
    for name in args[1:]:
        found = categories.get_category_by_name(name)
        cat_id = found["id"] if found else categories.add_category(name, no_signal=True)
        categories.add_game_to_category(game_id, cat_id)
    print(json.dumps({"op": op, "categories": categories.get_categories_in_game(game_id)}))
elif op == "add" and len(args) == 3:
    name, slug, runner = args
    game = Game()
    config = LutrisConfig(runner_slug=runner, level="game")
    config.game_config_id = make_game_config_id(slug)
    game.name = name
    game.slug = slug
    game.is_installed = True
    game.config = config
    game.runner_name = runner
    game.save()
    print(json.dumps({"op": op, "row": row(int(game.id))}))
elif op == "rename" and len(args) == 2:
    game_id, slug = int(args[0]), args[1]
    game = Game(game_id)
    before = row(game_id)
    # on_save with a new identifier; the runner is unchanged, so the game keeps its loaded config
    game.slug = slug
    game.is_installed = True
    if new_config_id := rename_config(game.config.game_config_id, game.slug):
        game.config.game_config_id = new_config_id
    # (on_save also starts download_lutris_media for the new slug, which needs the network, and extracts
    # an icon; neither writes a pga.db row and both are left out)
    game.save()
    print(json.dumps({"op": op, "before": before, "row": row(game_id)}))
else:
    print(f"identity_real_lutris.py: bad arguments: {op} {args}", file=sys.stderr)
    sys.exit(2)
