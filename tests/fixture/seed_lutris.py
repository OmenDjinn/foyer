#!/usr/bin/python3
"""Runs INSIDE the fixture environment (HOME and XDG_*_HOME in the fixture folder).

Creates the Lutris database, configs and fake games with Lutris's own code. Started
by build_fixture.py through tests/bench/isolate.sh; do not run it with your real HOME.

usage: seed_lutris.py FIXTURE-DIR --mode synthetic|copy-real --epoch N --sleep N [--bench-games]
                     [--extra-games N] [--games N] [--seed N] [--yml-shapes]
"""

import argparse
import hashlib
import json
import os
import random
import sys
import time

import gi

gi.require_version("Gtk", "3.0")  # before any lutris import, as lutris_wrapper.py does

from gi.repository import Gtk  # noqa: E402,F401  (loads Gdk 3 too; lutris would pick Gdk 4 otherwise)

parser = argparse.ArgumentParser()
parser.add_argument("fixture")
parser.add_argument("--mode", choices=("synthetic", "copy-real"), required=True)
parser.add_argument("--epoch", type=int, required=True)
parser.add_argument("--sleep", type=int, default=30)
parser.add_argument("--bench-games", action="store_true")
parser.add_argument("--extra-games", type=int, default=0)
parser.add_argument("--games", type=int, default=0)
parser.add_argument("--seed", type=int, default=4242)
parser.add_argument("--yml-shapes", action="store_true")
args = parser.parse_args()

FIXTURE = os.path.realpath(args.fixture)
HOME = os.path.realpath(os.path.expanduser("~"))
if not HOME.startswith(FIXTURE + os.sep):
    sys.exit(f"seed_lutris.py: HOME={HOME} is not inside the fixture {FIXTURE}; refusing")
for var in ("XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME"):
    if not os.path.realpath(os.environ.get(var, "")).startswith(FIXTURE + os.sep):
        sys.exit(f"seed_lutris.py: {var} is not inside the fixture; refusing")

from lutris import settings  # noqa: E402
from lutris.config import LutrisConfig  # noqa: E402
from lutris.database import categories, games as games_db, sql  # noqa: E402
from lutris.startup import init_lutris  # noqa: E402
from lutris.util.strings import slugify  # noqa: E402

if not (settings.DATA_DIR + os.sep).startswith(FIXTURE + os.sep):
    sys.exit(f"seed_lutris.py: Lutris data dir {settings.DATA_DIR} is outside the fixture; refusing")

MARKER_DIR = os.path.join(FIXTURE, "markers")
BENCH_DIR = os.path.join(FIXTURE, "bench")

SLEEPER_SCRIPT = '''#!/usr/bin/python3
"""Fixture game: writes a marker with argv, pid, ppid and the whole environment, then sleeps.

Sleep seconds: the number in <marker dir>/<slug>.sleep if that file exists (a test writes it to make
one run last long enough for Stop), else $LGUI_SLEEP_SECONDS (default __SLEEP__).
SIGTERM writes an "ended" marker with "signal": 15.
"""
import json
import os
import signal
import sys
import time

marker_dir = os.environ.get("LGUI_MARKER_DIR", "__MARKERS__")
name = "__SLUG__"
os.makedirs(marker_dir, exist_ok=True)


def write(kind, extra=None):
    data = {"kind": kind, "time": time.time(), "slug": name, "game_id": __ID__}
    data.update(extra or {})
    tmp = os.path.join(marker_dir, f".{name}.{kind}.tmp")
    with open(tmp, "w") as handle:
        json.dump(data, handle, indent=1, sort_keys=True)
    os.replace(tmp, os.path.join(marker_dir, f"{name}.{kind}.json"))


def on_term(signum, _frame):
    write("ended", {"signal": signum})
    sys.exit(0)


if os.environ.get("LGUI_STUBBORN"):
    # ignores SIGTERM and leaves a double-forked daemon child that ignores it too, the way a
    # game with wineserver/winedevice leftovers does (tests/integration-core `stubborn`)
    signal.signal(signal.SIGTERM, signal.SIG_IGN)
    if os.fork() == 0:
        os.setsid()
        if os.fork() == 0:
            write("stubborn-child", {"pid": os.getpid()})
            time.sleep(300)
        os._exit(0)
    os.wait()
else:
    signal.signal(signal.SIGTERM, on_term)
seconds = float(os.environ.get("LGUI_SLEEP_SECONDS", "__SLEEP__"))
try:
    with open(os.path.join(marker_dir, name + ".sleep")) as handle:
        seconds = float(handle.read().strip())
except (OSError, ValueError):
    pass
write("started", {
    "argv": sys.argv, "pid": os.getpid(), "ppid": os.getppid(), "pgid": os.getpgrp(),
    "cwd": os.getcwd(), "env": dict(os.environ), "sleep": seconds,
})
time.sleep(seconds)
write("ended", {"signal": None})
'''

# id, name, slug-less description: (lastplayed offset seconds or None, playtime hours, year,
# categories, hidden, sleeper script?)
GAMES = [
    (900001, "Bench Sleeper", 100, 1.5, 2020, ["Bench"], False),
    (900002, "Alpha Strike", 3600, 12.25, 2018, ["Favorites"], False),
    (900003, "Blue Harbor", 86400, 0.5, 2021, [], False),
    (900004, "Crimson Tides", None, 0.0, 2019, [], False),
    (900005, "Delta Quarry", 7200, 3.0, 2017, [], True),
    # a real favourite: Lutris keeps favourites in the category named "favorite" (900002's "Favorites"
    # is an ordinary user category with a confusing name, which the console must not treat as one)
    (900006, "Echo Valley", 7 * 86400, 40.0, 2022, ["favorite"], False),
    (900007, "Gamma Rift", 2 * 86400, 7.75, 2023, ["Bench"], False),
    (900008, "Harbor Lights", None, 0.0, 2016, [], False),
]

# A game of the Steam runner (900009): shown with the Steam chip, Play says "Starting in Steam", and the
# tracker never offers Stop for it. It has no sleeper script: tests must not launch it.
STEAM_GAME = (900009, "Steam Sample", 5 * 86400, 2.0, 2015, [], False)


def make_cover(slug, title, width, height, path):
    from PIL import Image, ImageDraw, ImageFont

    digest = hashlib.sha256(slug.encode()).digest()
    top = tuple(40 + digest[i] % 160 for i in range(3))
    bottom = tuple(20 + digest[3 + i] % 120 for i in range(3))
    image = Image.new("RGB", (width, height))
    draw = ImageDraw.Draw(image)
    for y in range(height):
        t = y / max(1, height - 1)
        draw.line([(0, y), (width, y)], fill=tuple(int(top[i] * (1 - t) + bottom[i] * t) for i in range(3)))
    font = ImageFont.load_default(size=max(14, width // 9))
    words, lines, line = title.split(), [], ""
    for word in words:
        trial = (line + " " + word).strip()
        if draw.textlength(trial, font=font) > width * 0.86 and line:
            lines.append(line)
            line = word
        else:
            line = trial
    lines.append(line)
    line_height = font.size + 6
    y = (height - line_height * len(lines)) // 2
    for text in lines:
        x = (width - draw.textlength(text, font=font)) / 2
        draw.text((x + 2, y + 2), text, font=font, fill=(0, 0, 0))
        draw.text((x, y), text, font=font, fill=(245, 245, 245))
        y += line_height
    os.makedirs(os.path.dirname(path), exist_ok=True)
    image.save(path, "JPEG", quality=88)


def add_steam_game(game_id, name, lastplayed_offset, playtime, year, cats, hidden, db_ids):
    slug = slugify(name)
    config = LutrisConfig(runner_slug="steam", level="game")
    config.game_config_id = f"{slug}-{args.epoch}"
    config.game_level = {"game": {"appid": "99999"}}
    config.save()
    games_db.add_game(
        id=game_id,
        name=name,
        slug=slug,
        runner="steam",
        platform="Linux",
        installed=1,
        # as Lutris's steam sync creates the row: installer_slug is its dedupe key, no year
        installer_slug="steam-99999",
        configpath=config.game_config_id,
        directory="",
        service="steam",
        service_id="99999",
        playtime=playtime,
        lastplayed=args.epoch - lastplayed_offset,
        has_custom_coverart_big=1,
        has_custom_banner=1,
    )
    make_cover(slug, name, 264, 352, os.path.join(settings.COVERART_PATH, f"{slug}.jpg"))
    make_cover(slug, name, 184, 69, os.path.join(settings.BANNER_PATH, f"{slug}.jpg"))
    return slug


def write_system_yml():
    """Safe system options: nothing that touches the host session."""
    config = LutrisConfig()
    config.system_level = {
        "system": {
            "gamemode": False,
            "mangohud": False,
            "disable_compositor": False,
            "disable_screen_saver": False,
            "gamescope": False,
            "prefer_system_libs": True,
            "single_cpu": False,
            "pulse_latency": False,
            "use_us_layout": False,
            "disable_runtime": True,
            "killswitch": "",
            "prelaunch_command": "",
            "postexit_command": "",
        }
    }
    config.save()


def add_game(game_id, name, lastplayed_offset, playtime, year, cats, hidden, db_ids):
    slug = slugify(name)
    script = os.path.join(BENCH_DIR, f"{slug}.py")
    os.makedirs(BENCH_DIR, exist_ok=True)
    body = (
        SLEEPER_SCRIPT.replace("__SLEEP__", str(args.sleep))
        .replace("__MARKERS__", MARKER_DIR)
        .replace("__SLUG__", slug)
        .replace("__ID__", str(game_id))
    )
    with open(script, "w") as handle:
        handle.write(body)
    os.chmod(script, 0o755)

    config = LutrisConfig(runner_slug="linux", level="game")
    config.game_config_id = f"{slug}-{args.epoch}"
    config.game_level = {"game": {"exe": script, "working_dir": BENCH_DIR}, "system": {"disable_runtime": True}}
    config.save()

    games_db.add_game(
        id=game_id,
        name=name,
        slug=slug,
        runner="linux",
        platform="Linux",
        installed=1,
        year=year,
        configpath=config.game_config_id,
        directory=BENCH_DIR,
        playtime=playtime,
        lastplayed=(args.epoch - lastplayed_offset) if lastplayed_offset is not None else 0,
        has_custom_coverart_big=1,
        has_custom_banner=1,
    )
    make_cover(slug, name, 264, 352, os.path.join(settings.COVERART_PATH, f"{slug}.jpg"))
    make_cover(slug, name, 184, 69, os.path.join(settings.BANNER_PATH, f"{slug}.jpg"))
    for cat in cats + ([".hidden"] if hidden else []):
        if cat not in db_ids:
            db_ids[cat] = categories.add_category(cat, no_signal=True)
        categories.add_game_to_category(game_id, db_ids[cat])
    return slug


# --games N (spec 10 intro, 5.9): N seeded games on top of the base set, ids from GEN_FIRST_ID up, with
# Lutris categories. The same seed and epoch give the same games, names, runners, times and links.
GEN_FIRST_ID = 901001
GEN_RUNNERS = (("linux", 50), ("wine", 30), ("steam", 10), ("dosbox", 5), ("libretro", 5))
GEN_WORDS_A = ("Amber", "Broken", "Cobalt", "Distant", "Ember", "Frozen", "Golden", "Hollow", "Iron", "Jade",
               "Kinetic", "Lunar", "Molten", "Neon", "Obsidian", "Pale", "Quiet", "Rusted", "Silent", "Tidal")
GEN_WORDS_B = ("Anchor", "Bastion", "Canyon", "Drift", "Echo", "Forge", "Garden", "Harbor", "Isle", "Junction",
               "Keep", "Lantern", "Meridian", "Nexus", "Orchard", "Pinnacle", "Quarry", "Ridge", "Summit", "Trail")
GEN_CATEGORY_WORDS = ("Couch", "Retro", "Backlog", "Weekend", "Puzzle", "Racing", "Co-op", "Story", "Arcade",
                      "Strategy", "Platformer", "Shooter", "Indie", "Classics", "Short", "Long", "Kids", "Party")
LOCAL_MULTIPLAYER = "Local Multiplayer"  # e2e_tabs_lutris_category: a category with exactly 12 games


def generated_specs(count, seed, epoch):
    """The rows of --games: a pure function of (count, seed, epoch), so tests can recompute them."""
    rng = random.Random(seed)
    runners = [r for r, weight in GEN_RUNNERS for _ in range(weight)]
    games = []
    for index in range(count):
        game_id = GEN_FIRST_ID + index
        name = f"{rng.choice(GEN_WORDS_A)} {rng.choice(GEN_WORDS_B)} {index + 1:04d}"
        runner = rng.choice(runners)
        played = rng.random() >= 0.3  # 30 percent never played (playtime 0, no last-played date)
        playtime = round(rng.uniform(0.1, 200.0), 2) if played else 0.0
        lastplayed = epoch - rng.randrange(60, 400 * 86400) if played else 0
        year = rng.randrange(1990, 2026)
        games.append({"id": game_id, "name": name, "runner": runner, "playtime": playtime,
                      "lastplayed": lastplayed, "year": year, "categories": []})
    n_cats = min(200, max(1, count // 25)) if count else 0
    names = [LOCAL_MULTIPLAYER] if n_cats else []
    while len(names) < n_cats:
        candidate = f"{rng.choice(GEN_CATEGORY_WORDS)} {len(names):03d}"
        names.append(candidate)
    order = list(range(count))
    rng.shuffle(order)
    if n_cats:
        for i in order[:12]:
            games[i]["categories"].append(LOCAL_MULTIPLAYER)
    for i in range(count):
        # 10 percent hidden, 5 percent favourite (Lutris's own category names), 0 to 3 user categories
        if rng.random() < 0.10:
            games[i]["categories"].append(".hidden")
        if rng.random() < 0.05:
            games[i]["categories"].append("favorite")
        if n_cats > 1:
            for name in rng.sample(names[1:], k=min(len(names) - 1, rng.choice((0, 1, 1, 2, 2, 3)))):
                games[i]["categories"].append(name)
    return games, names


def _insert(cursor, table, fields):
    """The insert of Lutris's sql.db_insert, on one cursor, so thousands of rows are one transaction."""
    columns = ", ".join(fields)
    marks = ", ".join("?" for _ in fields)
    sql.cursor_execute(cursor, f"insert into {table}({columns}) values ({marks})", tuple(fields.values()))
    return cursor.lastrowid


def add_generated_games(count, db_ids):
    games, names = generated_specs(count, args.seed, args.epoch)
    script = os.path.join(BENCH_DIR, "generated-game.sh")
    os.makedirs(BENCH_DIR, exist_ok=True)
    with open(script, "w") as handle:
        handle.write("#!/bin/sh\n# a --games fixture game: does nothing\nexit 0\n")
    os.chmod(script, 0o755)
    installed_at = int(time.time())  # as games_db.add_game sets it
    with sql.db_cursor(settings.DB_PATH) as cursor:
        for name in names:  # every category exists, also one that ends up with no member
            if name not in db_ids:
                db_ids[name] = _insert(cursor, "categories", {"name": name})
        for g in games:
            slug = slugify(g["name"])
            config = LutrisConfig(runner_slug=g["runner"], level="game")
            config.game_config_id = f"{slug}-{args.epoch}"
            row = dict(id=g["id"], name=g["name"], slug=slug, runner=g["runner"], platform="Linux",
                       installed=1, year=g["year"], configpath=config.game_config_id,
                       playtime=g["playtime"], lastplayed=g["lastplayed"])
            if g["runner"] == "steam":
                appid = str(400000 + g["id"] - GEN_FIRST_ID)
                config.game_level = {"game": {"appid": appid}}
                row.update(service="steam", service_id=appid, installer_slug=f"steam-{appid}", directory="")
            elif g["runner"] == "linux":
                config.game_level = {"game": {"exe": script}, "system": {"disable_runtime": True}}
                row.update(directory=BENCH_DIR)
            else:
                config.game_level = {"game": {"main_file": os.path.join(BENCH_DIR, f"{slug}.bin")}}
                row.update(directory=BENCH_DIR)
            config.save()
            row["installed_at"] = installed_at
            _insert(cursor, "games", row)
            for cat in g["categories"]:
                if cat not in db_ids:
                    db_ids[cat] = _insert(cursor, "categories", {"name": cat})
                _insert(cursor, "games_categories", {"game_id": g["id"], "category_id": db_ids[cat]})
    return len(games), len(names)


# --yml-shapes (spec 10.1 helper_lutris_save_roundtrip_expected_diff, 10.7): the synthetic game files of
# the helper tests. Three are made by Lutris's own LutrisConfig.save, two are written raw because Lutris
# would drop their parts. Each shape is also a game in pga.db (ids 900201..) and its pristine bytes are
# kept in <fixture>/yml-shapes/<shape>.yml, listed in <fixture>/yml-shapes/shapes.json.
SHAPES_DIR = os.path.join(FIXTURE, "yml-shapes")


def shape_files():
    prefix = os.path.join(FIXTURE, "prefixes", "shape-wine")
    exe_wine = os.path.join(BENCH_DIR, "shape-wine.exe")
    exe_linux = os.path.join(BENCH_DIR, "shape-linux.sh")
    return [
        # (shape, id, name, runner, made_by, content: dict for Lutris, str for raw)
        ("wine", 900201, "Shape Wine", "wine", "lutris", {
            "game": {"exe": exe_wine, "prefix": prefix, "args": "-windowed -lang en"},
            "wine": {"version": "lutris-fixture-1.0", "dxvk": True, "esync": False},
            "system": {"env": {"DXVK_HUD": "fps", "SHAPE_LEVEL": "game"}},
        }),
        ("linux", 900202, "Shape Linux", "linux", "lutris", {
            "game": {"exe": exe_linux, "args": "--fullscreen --width 1280", "working_dir": BENCH_DIR},
            "system": {"disable_runtime": True, "env": {"SDL_VIDEODRIVER": "wayland"}},
        }),
        ("steam", 900203, "Shape Steam", "steam", "lutris", {
            "game": {"appid": "99901", "args": "-novid -console"},
            "steam": {"args": "-silent"},
        }),
        ("steam-junk", 900204, "Shape Steam Junk", "steam", "raw",
         "game:\n  appid: '99902'\nnull: {}\nsystem: {}\n"),
        ("comment", 900205, "Shape Comment", "linux", "raw",
         "# written by hand: a comment, and keys not in Lutris's order\n"
         "system:\n  env:\n    B_SHAPE: two\n    A_SHAPE: one\n"
         f"game:\n  working_dir: {BENCH_DIR}\n  exe: {exe_linux}\n  args: -x\n"),
    ]


def write_yml_shapes():
    os.makedirs(SHAPES_DIR, exist_ok=True)
    os.makedirs(BENCH_DIR, exist_ok=True)
    for path in (os.path.join(BENCH_DIR, "shape-wine.exe"), os.path.join(BENCH_DIR, "shape-linux.sh")):
        with open(path, "w") as handle:
            handle.write("#!/bin/sh\nexit 0\n")
        os.chmod(path, 0o755)
    manifest = {}
    for shape, game_id, name, runner, made_by, content in shape_files():
        slug = slugify(name)
        configpath = f"{slug}-{args.epoch}"
        target = os.path.join(settings.GAME_CONFIG_DIR, configpath + ".yml")
        if made_by == "lutris":
            config = LutrisConfig(runner_slug=runner, level="game")
            config.game_config_id = configpath
            config.game_level = content
            config.save()
        else:
            os.makedirs(settings.GAME_CONFIG_DIR, exist_ok=True)
            with open(target, "w", encoding="utf-8") as handle:
                handle.write(content)
        row = dict(id=game_id, name=name, slug=slug, runner=runner, platform="Linux", installed=1,
                   configpath=configpath, directory=BENCH_DIR)
        if runner == "steam":
            appid = "99901" if shape == "steam" else "99902"
            row.update(service="steam", service_id=appid, installer_slug=f"steam-{appid}", directory="")
        games_db.add_game(**row)
        with open(target, "rb") as handle:
            data = handle.read()
        with open(os.path.join(SHAPES_DIR, shape + ".yml"), "wb") as handle:
            handle.write(data)
        manifest[shape] = {"id": game_id, "runner": runner, "configpath": configpath, "made_by": made_by,
                           "game_file": target, "sha256": hashlib.sha256(data).hexdigest()}
    with open(os.path.join(SHAPES_DIR, "shapes.json"), "w") as handle:
        json.dump(manifest, handle, indent=1, sort_keys=True)
        handle.write("\n")
    return sorted(manifest)


def main():
    for name in ("DB_PATH", "RUNNER_DIR", "RUNTIME_DIR", "COVERART_PATH", "BANNER_PATH", "ICON_PATH", "CACHE_DIR"):
        value = getattr(settings, name)
        if not os.path.realpath(value).startswith(FIXTURE + os.sep):
            sys.exit(f"seed_lutris.py: settings.{name}={value} is outside the fixture; refusing")
    init_lutris()  # dirs and database, with Lutris's own code
    settings.write_setting("auto_update_runtime", False)  # never download runtime or components
    if args.mode == "synthetic":
        write_system_yml()
    if args.mode == "synthetic" or args.bench_games:
        db_ids = {c["name"]: c["id"] for c in categories.get_categories()}
        slugs = {}
        for spec in GAMES:
            slugs[spec[0]] = add_game(*spec, db_ids)
        slugs[STEAM_GAME[0]] = add_steam_game(*STEAM_GAME, db_ids)
        # Filler games 900101.. (never played, no category): only so the "All Games" shelf is
        # long enough to wrap onto several grid rows (UI golden screenshots).
        for index in range(1, args.extra_games + 1):
            spec = (900100 + index, f"Filler Game {index:02d}", None, 0.0, 2000 + index % 20, [], False)
            slugs[spec[0]] = add_game(*spec, db_ids)
        print(json.dumps({"added": slugs}))
    if args.games:
        if args.mode != "synthetic":
            sys.exit("seed_lutris.py: --games needs --mode synthetic")
        db_ids = {c["name"]: c["id"] for c in categories.get_categories()}
        n_games, n_cats = add_generated_games(args.games, db_ids)
        print(json.dumps({"generated_games": n_games, "generated_categories": n_cats, "seed": args.seed}))
    if args.yml_shapes:
        print(json.dumps({"yml_shapes": write_yml_shapes()}))
    print(json.dumps({"data_dir": settings.DATA_DIR, "db": settings.DB_PATH, "config_dir": settings.CONFIG_DIR}))


main()
