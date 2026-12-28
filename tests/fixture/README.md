# tests/fixture: a fake Lutris world

    python3 tests/fixture/build_fixture.py FIXTURE-DIR [--mode synthetic|copy-real] [--sleep N] [--epoch N] [--bench-games]
                                       [--extra-games N] [--games N] [--seed N] [--yml-shapes] [--covers] [--force]
    make fixture            # synthetic fixture in target/fixture

FIXTURE-DIR is the folder you hand to `tests/bench/isolate.sh` / `run-hidden.sh --fixture`
(it becomes HOME; the XDG_*_HOME folders sit next to it). Lutris's data is in
`FIXTURE-DIR/data/lutris` (point `LCO_LUTRIS_DATA_DIR` there). Paths of the fake games are
absolute, so a fixture cannot be moved after it is built. The script writes a `.lco-fixture` marker file into the folder; `--force` deletes only a folder that has the marker (or holds nothing but the folders an older run made), and refuses any other (`isolate-guard-test.sh` tries it on a folder with a file in it).

- **synthetic**: games 900001-900008 (linux runner) and 900009 (a Steam-runner game, service steam,
  never launched by tests) created with Lutris's own code
  (`seed_lutris.py`). 900001 "Bench Sleeper" writes `markers/bench-sleeper.started.json`
  (argv, pid, ppid, whole environment) and sleeps `$LGUI_SLEEP_SECONDS` (default 30), or the
  number in `markers/bench-sleeper.sleep` when a test wrote one (to make a run last long enough
  for Stop); SIGTERM writes `...ended.json` with `"signal": 15`. 900005 is hidden, 900001/900007 are in
  "Bench", 900006 is a real favourite (Lutris's `favorite` category), 900002 is in a user category
  named "Favorites" (not a favourite), the rest have last-played and playtime values (900004 and
  900008 were never played), generated gradient covers and banners. Safe `system.yml`,
  `auto_update_runtime = False`.
- **`--games N`** (synthetic, phase 4): N more games from a fixed seed (`--seed`, default 4242), ids 901001 and up,
  runners linux, wine, steam, dosbox and libretro, about 10 percent hidden and 5 percent favourite (Lutris's
  `.hidden` and `favorite` categories), `min(200, N // 25)` user categories; the first is "Local Multiplayer"
  with exactly 12 games. The same N, seed and `--epoch` give the same rows (only `installed_at` differs). The
  rows are written with Lutris's own insert in one transaction (5000 games take about 8 s); the game files with
  `LutrisConfig.save`. No covers.
- **`--covers`** (synthetic, phase perf): after the games are made, `make_covers.py` draws a 264x352 JPEG cover
  (`data/lutris/coverart/<slug>.jpg`) and a 184x69 banner (`data/lutris/banners/<slug>.jpg`) for every game that has
  none, from the slug and the name alone, so the same games give the same bytes. The frame bench
  (`tests/bench/frame-bench.sh`) uses a 5000-game fixture with covers. `make_covers.py FIXTURE-DIR` alone refuses a
  folder without the `.lco-fixture` marker and a safety copy of real data (`keep=1` or `mode=copy` in the marker).
  Checked by the cargo test `fixture_covers_built` (crates/lco-ui/src/e2e.rs).
- **`--yml-shapes`** (phase 4, the helper tests): games 900201 to 900205, one per shape: `wine`, `linux` and
  `steam` written by Lutris's own `LutrisConfig.save`, `steam-junk` (`system: {}` and `null: {}`) and
  `comment` (a comment, keys out of Lutris's order) written raw, because Lutris would drop those parts. The
  game files are in `data/lutris/games/`, a pristine copy of each is `yml-shapes/<shape>.yml`, and
  `yml-shapes/shapes.json` lists id, runner, configpath, `made_by` (`lutris` or `raw`), the game file and its
  sha256. The expected files after a Lutris save are written by hand by the helper's owner
  (`helper/tests/fixtures/expected/<shape>.yml`), never generated.
- Both are checked by `tests/lint/fixture_selftest.sh` (run by `make lint`).
- **copy-real**: read-only copy of pga.db (sqlite backup on a `mode=ro` connection),
  games/*.yml, system.yml, lutris.conf, runners/*.yml, coverart/, banners/, icons/ and the
  `lutris_*` icons of the icon theme. Never `steamgrid/`, no runner or runtime binaries.
  Do not launch games from it; `--bench-games` adds the fake games on top.

The `LGUI_*` environment names (`LGUI_SLEEP_SECONDS`, `LGUI_MARKER_DIR`, `LGUI_FIXTURE`) are
test-harness variables kept from the original tooling; they are deliberately NOT scrubbed
by the launcher (`LCO_*` is).

The Lutris part runs inside `isolate.sh`, so it sees neither the real HOME nor the network.
`~/.config/lutris` is checked before and after (it must stay absent).
