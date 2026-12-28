#!/usr/bin/env python3
"""Build a self-contained Lutris world for tests.

    build_fixture.py FIXTURE-DIR [--mode synthetic|copy-real] [--sleep N] [--epoch N]
                     [--bench-games] [--extra-games N] [--games N] [--seed N] [--yml-shapes] [--covers] [--force]

FIXTURE-DIR is the same folder you give tests/bench/isolate.sh. Layout (all inside it):
  home/ config/ data/ cache/ state/   HOME and the XDG_*_HOME folders
  data/lutris/                        Lutris's data (config falls back here, as there is no
                                      config/lutris): pga.db, games/*.yml, system.yml,
                                      lutris.conf, coverart/, banners/
  bench/<slug>.py                     the fake games' executables
  markers/<slug>.started.json         written by a fake game when it runs

synthetic  fake games 900001-900008 (linux runner), made with Lutris's own code.
           900001 "Bench Sleeper" writes a marker (argv, pid, ppid, env) and sleeps
           $LGUI_SLEEP_SECONDS (default --sleep, 30).
--games N  synthetic: N more games from the fixed seed (--seed, default 4242), ids 901001 and up,
           runners linux, wine, steam, dosbox and libretro, 10 percent hidden, 5 percent favourite,
           min(200, N // 25) Lutris categories, the first one "Local Multiplayer" with exactly 12 games.
           The same N, seed and --epoch give the same rows (installed_at aside).
--covers   synthetic: after the games are made, tests/fixture/make_covers.py draws a 264x352 JPEG cover and a
           184x69 banner for every game that has none (data/lutris/coverart/, banners/; phase perf 5.1, the
           frame bench). The same games give the same bytes.
--yml-shapes  the synthetic game files of the helper tests (spec 10.1, 10.7): games 900201-900205
           (shapes wine, linux and steam made by Lutris's LutrisConfig.save; steam-junk with
           `system: {}` and `null: {}` and comment with a comment, both written raw), their pristine
           copies in yml-shapes/<shape>.yml and the list in yml-shapes/shapes.json.
copy-real  copies, READ-ONLY, from ~/.local/share/lutris: pga.db (through the
           sqlite backup API on a mode=ro connection), games/*.yml, system.yml,
           lutris.conf, runners/*.yml (no runner or runtime binaries), coverart/,
           banners/, icons/ and the lutris_* icons of the icon theme. Never steamgrid/.
           --bench-games adds the fake games on top.

The Lutris part (seed_lutris.py) runs through tests/bench/isolate.sh, so it can not see
the real HOME, the network or the desktop.
"""

import argparse
import configparser
import os
import pwd
import pathlib
import shutil
import sqlite3
import subprocess
import sys
import time

HERE = pathlib.Path(__file__).resolve().parent
ISOLATE = HERE.parent / "bench" / "isolate.sh"
REAL_HOME = pathlib.Path(pwd.getpwuid(os.getuid()).pw_dir)  # the real home, even when HOME is a fixture
REAL_DATA = REAL_HOME / ".local/share/lutris"
REAL_ICONS = REAL_HOME / ".local/share/icons/hicolor/128x128/apps"
REAL_CONFIG = REAL_HOME / ".config/lutris"
PATH_KEYS = ("runner_dir", "runtime_dir", "pga_path", "game_path", "cache_dir")


def copy_tree_readonly(src: pathlib.Path, dst: pathlib.Path, suffixes=None):
    if not src.is_dir():
        return 0
    dst.mkdir(parents=True, exist_ok=True)
    count = 0
    for item in sorted(src.iterdir()):
        if not item.is_file():
            continue
        if suffixes and item.suffix not in suffixes:
            continue
        shutil.copyfile(item, dst / item.name)
        count += 1
    return count


def copy_real(data: pathlib.Path, icons: pathlib.Path):
    if not REAL_DATA.is_dir():
        sys.exit(f"{REAL_DATA} does not exist")
    data.mkdir(parents=True, exist_ok=True)
    source = sqlite3.connect(f"file:{REAL_DATA / 'pga.db'}?mode=ro", uri=True)
    try:
        target = sqlite3.connect(data / "pga.db")
        with target:
            source.backup(target)
        target.close()
    finally:
        source.close()
    report = {"pga.db": 1}
    for name in ("system.yml", "lutris.conf"):
        if (REAL_DATA / name).is_file():
            shutil.copyfile(REAL_DATA / name, data / name)
            report[name] = 1
    report["games"] = copy_tree_readonly(REAL_DATA / "games", data / "games", {".yml"})
    report["runners"] = copy_tree_readonly(REAL_DATA / "runners", data / "runners", {".yml"})
    for folder in ("coverart", "banners", "icons"):
        report[folder] = copy_tree_readonly(REAL_DATA / folder, data / folder)
    if REAL_ICONS.is_dir():
        dst = icons
        dst.mkdir(parents=True, exist_ok=True)
        n = 0
        for item in sorted(REAL_ICONS.glob("lutris_*")):
            if item.is_file():
                shutil.copyfile(item, dst / item.name)
                n += 1
        report["theme icons"] = n
    # the copy must not point back at the real folders
    conf = data / "lutris.conf"
    if conf.is_file():
        parser = configparser.ConfigParser()
        parser.read(conf)
        changed = False
        for section in parser.sections():
            for key in PATH_KEYS:
                if parser.has_option(section, key):
                    parser.remove_option(section, key)
                    changed = True
        if changed:
            with open(conf, "w") as handle:
                parser.write(handle)
    return report


MARKER = ".lco-fixture"
# what an older run of this script left in a fixture folder (before the marker file existed)
_OLD_NAMES = {"home", "config", "data", "cache", "state", "markers", "bench"}


def is_our_fixture(path: pathlib.Path) -> bool:
    """--force deletes only a folder this script made: it has the marker (and the marker does not say `keep=1`), or holds nothing but the folders an older run made."""
    marker = path / MARKER
    if marker.is_file():
        # a safety copy of the user's data (scripts/live-backup.sh writes `keep=1`) is never ours to delete (spec 11, L0)
        try:
            return "keep=1" not in marker.read_text().split()
        except OSError:
            return False
    names = {p.name for p in path.iterdir()}
    return bool(names) and names <= _OLD_NAMES and "data" in names


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("fixture")
    parser.add_argument("--mode", choices=("synthetic", "copy-real"), default="synthetic")
    parser.add_argument("--sleep", type=int, default=30)
    parser.add_argument("--epoch", type=int, default=int(time.time()))
    parser.add_argument("--bench-games", action="store_true", help="copy-real: also add the fake games")
    parser.add_argument("--extra-games", type=int, default=0, help="synthetic: N more filler games (ids 900101..)")
    parser.add_argument("--games", type=int, default=0, help="synthetic: N more seeded games (ids 901001..)")
    parser.add_argument("--seed", type=int, default=4242, help="seed of --games (default 4242)")
    parser.add_argument("--yml-shapes", action="store_true", help="the helper tests' game files (900201..)")
    parser.add_argument("--covers", action="store_true", help="synthetic: a cover and a banner for every game")
    parser.add_argument("--force", action="store_true", help="delete an existing fixture first")
    args = parser.parse_args()
    if args.games < 0 or args.extra_games < 0:
        parser.error("--games and --extra-games take a count of 0 or more")
    if args.games and args.mode != "synthetic":
        parser.error("--games needs --mode synthetic")
    if args.covers and args.mode != "synthetic":
        parser.error("--covers needs --mode synthetic")

    fixture = pathlib.Path(args.fixture).resolve()
    real = REAL_HOME.resolve()
    if fixture == real or real in fixture.parents and fixture.is_relative_to(real / ".local") \
            or fixture.is_relative_to(real / ".config") or fixture.is_relative_to(real / ".steam") \
            or str(fixture) in ("/", str(REAL_DATA)):
        sys.exit(f"refusing fixture inside real user data: {fixture}")
    if fixture.exists() and any(fixture.iterdir()):
        if not args.force:
            sys.exit(f"{fixture} is not empty (use --force to rebuild it)")
        if not is_our_fixture(fixture):
            sys.exit(f"refusing to delete {fixture}: it has no {MARKER} file and does not look like a fixture this script made")
        shutil.rmtree(fixture)
    existed = REAL_CONFIG.exists()
    fixture.mkdir(parents=True, exist_ok=True)
    (fixture / MARKER).write_text("made by tests/fixture/build_fixture.py; --force may delete this folder\n")

    for sub in ("home", "config", "data", "cache", "state", "markers", "bench"):
        (fixture / sub).mkdir(parents=True, exist_ok=True)
    data = fixture / "data" / "lutris"
    report = {}
    if args.mode == "copy-real":
        report = copy_real(data, fixture / "data" / "icons" / "hicolor" / "128x128" / "apps")
        print("copied:", report)

    # /tmp is an empty tmpfs inside the sandbox: a checkout that lives there (a scratch
    # worktree) has to be bound in to be visible
    rw = ["--rw", str(HERE.parent.parent)] if str(HERE).startswith("/tmp/") else []
    cmd = [
        str(ISOLATE), *rw, str(fixture), "clean", "--",
        "/usr/bin/python3", "-I", str(HERE / "seed_lutris.py"), str(fixture),
        "--mode", args.mode, "--epoch", str(args.epoch), "--sleep", str(args.sleep),
        "--extra-games", str(args.extra_games), "--games", str(args.games), "--seed", str(args.seed),
    ]
    if args.yml_shapes:
        cmd.append("--yml-shapes")
    if args.bench_games:
        cmd.append("--bench-games")
    # -I would drop the system site-packages path? it does not; it ignores PYTHON* env and user site
    rc = subprocess.run(cmd).returncode
    if rc != 0:
        sys.exit(f"seed_lutris.py failed (exit {rc})")
    if REAL_CONFIG.exists() and not existed:
        sys.exit(f"FATAL: {REAL_CONFIG} appeared")
    if args.covers:
        rc = subprocess.run([sys.executable, "-I", str(HERE / "make_covers.py"), str(fixture)]).returncode
        if rc != 0:
            sys.exit(f"make_covers.py failed (exit {rc})")
    print(f"fixture ready: {fixture}  (mode {args.mode})")


if __name__ == "__main__":
    main()
