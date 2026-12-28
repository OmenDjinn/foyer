> Historical: describes the old Hub host and themes deleted 2026-12-19; copy in ~/Documents/Foyer-shelved-themes-reference

# Phase perf, part bench

Branch `phaseperf-bench`, cut from a601d75 (the spec commit), worktree `.worktrees/pperf-bench`, 2026-11-27. The part
of section 8.1 of [the phase perf spec](../phaseperf-spec.md): the frame bench, its script words and its fixture, the
gate wiring of the new ids, and the live frame table. No fix of any other part is on this branch, so every number below
is a **before** number.

## What was built

1. **Script words** in `crates/lco-ui/src/e2e.rs` (documented in its header):
   - `segment start` / `segment end CASE`: writes
     `SEGMENT CASE cpu_ms=N frames=N wall_ms=N rss_mb=N max_gap_ms=N missed=N` to `<script>.result`, all since the
     start: process CPU (`/proc/self/stat`), frames from the rendering notifier, wall time, resident memory now, the
     longest gap between two frames and the gaps over 25 ms. An end without a start, or a bad case name, is a FAIL
     line; an unreadable RSS is `rss_mb=unknown`.
   - `key-gap MS` (16 to 1000): from there on `keys`, `kbd` and `pad` send one input every MS ms on an exact pace
     (the script timer ticks every MS ms while inputs are queued, counted from tick to tick, 4 ms slack). Without
     it the old 150 ms gap stays, so no older script changes.
   - `go ROUTE [PARAMS]`: goes to a page the way a theme's `Nav.go` does (the bench opens the Library with it in
     every theme; base's `MDA` keys mean other things in the probe looks).
   - `boot report` ends with `first-frame-ms=N` (ms from the process start, `/proc/self/stat` field 22 against
     `/proc/uptime`, to the first frame), `none` before any frame, `unknown` when /proc cannot be read.
2. **`crates/lco-themes/src/host.rs`:** `FrameClock` next to `frames_total`: the first frame's instant, the longest
   gap since a mark and the gaps over 25 ms, in `Cell`s (no allocation per frame), fed by the rendering notifier's
   `AfterRendering` (and by `pretend_frames` in tests).
3. **Fixture:** `tests/fixture/make_covers.py` (ported, see Reuse) and `build_fixture.py --covers` (synthetic mode
   only): a 264x352 JPEG cover and a 184x69 banner per game, the same bytes for the same seed, refused in a folder
   without the `.lco-fixture` marker or in a safety copy of real data.
4. **The frame bench** (spec 5.1): `tests/bench/frame-bench.sh`, `tests/bench/frame/run-a.script`,
   `tests/bench/frame/run-b.script`, `tests/bench/frame_report.py`, `tests/bench/frame-limits.toml`, and
   `tests/bench/load-lib.sh` (bench.sh's load check, moved there unchanged and shared). `bench.sh` routes
   `bench_frame_*` to it, accepts its case lines and treats its exit 75 as the busy machine; with no argument it runs
   the ids of the bench step (`ids.py --list bench --step bench`: phase 4's five and `bench_frame_base`). A run that
   fails while the machine got busy during it is made once more (D-B16); a failed run's reasons are shown at once, so
   they are not lost when the machine is busy before the next run.
   `make check-slow` is now `check-slow-suites` (the old three suites) and then `frame-bench.sh --looks`; `SLOW=1
   make check-all` runs the two halves itself, so the frame bench's exit 75 reaches it and is "not measured" (make
   would turn 75 into 2). Times: `tests/check-all.sh` header, `tests/bench/README.md` ("The benchmarks"), Makefile.
5. **Ids:** `tests/lint/ids.py` reads the id table of section 5 of the phase perf spec beside phase 4's spec (rules
   under "Defaults chosen" D-B12), `--list ... --step STEP`; `tests/lint/lib/run-lint.sh` requires the PASS line of
   every lint-step id (`bench_frame_selftest_*` too); `test_ids.py` and `tests/gate/run_id.py` know the four perf
   merges and the frame ids; 33 rows in `tests/gate/owners.txt`; the self-tests `bench_frame_selftest_bounds`,
   `_selfwatch` and `_busy` in `tests/lint/tools_selftest.sh`, `ids-perf-table-self-test` in
   `tests/lint/ids_selftest.sh`; `bench-self-test` and `check-all-self-test` extended.
6. **`scripts/live-frames.sh`** (S-26) and its self-test `live_frames_script_reports` in `tests/live/selftest.sh`
   and `selftest-inner.sh`.
7. **`crates/lco-ui/src/drawn.rs`:** no exact text from grids reached this part; nothing changed.

## Before numbers

Release build with `e2e`, hidden, 2560x1440 at 60 Hz, Skia over wgpu, 5009 games with covers, `LCO_E2E_NOW` fixed,
each run on a fresh copy of the fixture. 2026-11-27 20:31 to 20:38, nothing of mine running beside it; load at the
start of each run 2.2 to 3.8, after it up to 5.3 (other parts' builds; probe-handheld was measured while it rose from
3.1 to 5.3). Run A redraws on every frame (`refresh_full_speed`). CPU per frame = CPU ms / frames of the segment;
"missed" = gaps over 25 ms; 240 Hz cost = CPU per frame x 0.24 cores, fits when CPU per frame is at most 4.17 ms.

**Run A** (CPU ms per frame / fps / missed / longest gap ms / 240 Hz cost in cores):

| Case | base | probe-handheld | probe-orbit | probe-flow | probe-blades |
|---|---|---|---|---|---|
| home_rest | 0.924 / 60.0 / 0 / 18 / 0.222 fits | 1.287 / 60.0 / 0 / 18 / 0.309 fits | 0.924 / 60.0 / 0 / 23 / 0.222 fits | 0.924 / 60.0 / 0 / 18 / 0.222 fits | 0.792 / 60.0 / 0 / 18 / 0.190 fits |
| library_rest | 8.812 / 59.9 / 0 / 19 / 2.115 | 10.099 / 60.0 / 0 / 21 / 2.424 | 9.274 / 59.9 / 0 / 20 / 2.226 | 8.647 / 59.9 / 0 / 19 / 2.075 | 8.383 / 60.0 / 0 / 21 / 2.012 |
| focus_moves (48, 100 ms) | 11.503 / 58.1 / 9 / 96 / 2.761 | 15.673 / 49.5 / 56 / 81 / 3.762 | 13.190 / 56.6 / 52 / 54 / 3.166 | 12.021 / 58.4 / 32 / 71 / 2.885 | 11.856 / 58.6 / 49 / 72 / 2.845 |
| scroll (60 Down, 50 ms) | 17.769 / 41.9 / 57 / 39 / 4.265 | 24.453 / 40.4 / 62 / 44 / 5.869 | 21.875 / 41.0 / 61 / 33 / 5.250 | 18.759 / 46.7 / 59 / 40 / 4.502 | 15.870 / 59.3 / 58 / 31 / 3.809 |
| tab_switch (20, 150 ms) | 24.947 / 29.8 / 19 / 181 / 5.987 | 19.189 / 35.4 / 19 / 113 / 4.605 | 2.857 / 58.7 / 1 / 80 / 0.686 fits | 16.404 / 36.4 / 19 / 104 / 3.937 | 2.459 / 59.0 / 1 / 76 / 0.590 fits |

Only `home_rest` (and the tab switches of orbit and blades, whose 20 presses mostly land on short tabs) fit one 240 Hz
frame; the Library costs 8 to 10 ms per frame at rest and 12 to 25 ms while moving, in every look.

**Run B** (base): `first_frame` 739 ms; `rss_settled` 488 MB (Home, 10 s after settling); `idle_cpu_home` 0.033 %
and `idle_cpu_library` 0.033 % of one core (10 ms of CPU in each 30 s); `rss_library` 682 MB; `rss_after_scroll`
823 MB (after 760 Down presses to the last of 716 rows, settled, 5 s).

Repeatability: the two earlier base runs of the same build (20:26 and 20:30, while the scripts were being finished)
gave home_rest 0.792, library_rest 8.482, focus_moves 11.394, scroll 18.527, tab_switch 25.158 ms per frame and
29.8 fps; first_frame 779 ms; RSS 486, 680, 827 MB; idle 0.1 % and 0.033 %.

**Second run** (the suite after the resume, same code, 2026-11-27 23:33 to 23:40: `make bench ARGS=bench_frame_base`
and `frame-bench.sh --looks`; load at the start of each run 2.49 to 3.95, at the end of base's run B 6.92 from other
parts' tests). Run A, CPU ms per frame / fps / missed / longest gap ms:

| Case | base | probe-handheld | probe-orbit | probe-flow | probe-blades |
|---|---|---|---|---|---|
| home_rest | 1.122 / 60.0 / 0 / 18 | 0.858 / 60.0 / 0 / 18 | 0.855 / 60.2 / 0 / 18 | 0.825 / 60.0 / 1 / 28 | 0.792 / 60.0 / 1 / 28 |
| library_rest | 9.373 / 60.0 / 0 / 19 | 8.779 / 59.9 / 0 / 22 | 9.208 / 59.9 / 0 / 25 | 8.614 / 60.0 / 0 / 21 | 8.449 / 59.9 / 0 / 19 |
| focus_moves | 12.509 / 57.9 / 14 / 97 | 12.230 / 58.4 / 36 / 71 | 13.032 / 56.0 / 53 / 87 | 12.168 / 58.1 / 47 / 53 | 12.710 / 52.9 / 52 / 68 |
| scroll | 18.521 / 45.8 / 58 / 45 | 18.038 / 50.9 / 57 / 40 | 18.634 / 51.1 / 49 / 35 | 18.442 / 49.4 / 58 / 41 | 19.429 / 45.2 / 60 / 39 |
| tab_switch | 27.222 / 28.2 / 19 / 183 | 16.870 / 36.7 / 19 / 105 | 2.637 / 58.7 / 1 / 78 | 16.239 / 37.4 / 19 / 104 | 2.678 / 59.0 / 1 / 77 |

Run B (base): `first_frame` 759 ms; RSS 471 MB settled, 666 MB on the Library, 819 MB after the scroll; idle
0.033 % on Home and 0.1 % on the Library. From the first set to the second, most cases moved by at most 9 %; the
others: probe-handheld 12 to 33 % lower in every case (its first run had the load rising to 5.3), base's `home_rest`
21 % higher, probe-blades' `scroll` 22 % higher (59.3 then 45.2 fps), probe-orbit's `scroll` 15 % and probe-flow's
`home_rest` 11 % lower.

**Third base run** (`make bench ARGS=bench_frame_base` on b16de8d, 23:50, load 2.38 at the start, 1.40 at the end):
run A `home_rest` 0.858 / 60.0 / 1 / 26, `library_rest` 8.553 / 59.9 / 0 / 25, `focus_moves` 11.123 / 58.0 / 14 / 92,
`scroll` 17.077 / 41.9 / 59 / 39, `tab_switch` 23.711 / 30.6 / 19 / 172; run B `first_frame` 709 ms, RSS 509, 703 and
847 MB, idle 0.033 % on Home and on the Library. On the quietest machine of the four runs the three moving cases
were the lowest of the four, the two at rest within 9 % of the lowest, and the RSS numbers the highest (20 to 40 MB
over the others).

All numbers of this section are in `~/Dev/sandbox/lco-phases/pperf-bench/` (`before-1-*-report.txt`,
`before-2-*-report.txt`, `before-3-base-report.txt`, `frame-try1.log`, `frame-try2.log`).

## Bounds (provisional)

`tests/bench/frame-limits.toml`, by D-8's rules on the highest before number of each case (the lowest fps) over all
the runs above: CPU per frame the larger of before x 1.5 and before + 0.5 ms; RSS before + 100 MB; first frame
before x 1.5; idle CPU 0.2 %; `tab_switch_fps` at least 54, or before / 1.5 where the before code misses 54 (base
18.80, probe-handheld 23.56, probe-flow 24.25; orbit and blades keep 54). The integrator replaces them from the after
numbers (D-8). Every before run passes them (the second and third sets checked with `frame_report.py` on their
folders, the third also by its own `make bench` run before its RSS went into the bounds; the first set passed the
earlier, tighter bounds made from it alone).

## Reuse

- `tests/fixture/make_covers.py`: ported from our own speed-check kit of 2026-11-26,
  `~/Dev/sandbox/lco-perf-2026-11-26/scripts/make_covers.py` (its notice line says so): the drawing is the
  same; the marker check, the arguments, the per-file skip and the read-only open of pga.db are new. Pillow 13.0.0 of
  the system Python draws.
- The frame count: phase 4's rendering-notifier counter of `ThemeHost` (`frames_total`, `expect frames-counted on`,
  pa-realrun), read in-process (D-9). The new `FrameClock` hangs on the same `AfterRendering` callback.
- `SLINT_DEBUG_PERFORMANCE`: Slint 1.19's own switch (`i-slint-core-1.19.0/graphics/rendering_metrics_collector.rs`,
  `RenderingMetricsCollector::new`): `refresh_full_speed` marks an animation after every frame, but the collector
  is only built when an output mode (`console` or `overlay`) is named too; without one Slint ignores the variable.
  Run A therefore sets `refresh_full_speed,console`; the once-a-second console line is in the app's log and not read.
- `/proc/self/stat` (fields 14, 15 for CPU; 22 for the start time) and `/proc/uptime`, as `proc(5)` documents them;
  `sysconf(_SC_CLK_TCK)` for the tick.
- The hidden harness `tests/bench/run-hidden.sh` and `isolate.sh` (phases 1 to 4), the binary of
  `tests/bench/ui-bench.sh --build`, bench.sh's load check, and `scripts/live-lib.sh` (`live_busy`, `live_is_copy`)
  for live-frames.sh's refusals, which follow `scripts/live-run.sh`.

## Tests, and how each failed first

Each was shown red once with its code broken, then green (the break reverted with `git checkout`):

| Test | Step | Break | Red |
|---|---|---|---|
| `frame_clock_keeps_the_first_frame_and_the_longest_gap_since_the_mark` (lco-themes) | check | `mark()` kept the last frame; then `longest` never set | 430 ms gap across the mark; longest 0 instead of 37 ms |
| `script_segment_report` | check | `cpu_ms=` the total, not the difference | `cpu_ms=5600` for 600 |
| `script_key_gap` | check | no 4 ms slack; then the range from 1 | jittered ticks sent 3 of 5 keys; `key-gap 15` accepted |
| `script_first_frame_reported` | check | the first frame taken as now | 800 for 500 |
| `fixture_covers_built` | check | make_covers.py without the marker check; then banners 184x72 | the unmarked folder written; (184, 72) |
| `bench_frame_selftest_bounds` | lint | the ceiling let twice the bound pass; then a missing SEGMENT counted as 0 | over-bound case passed, bench.sh passed it; `value=none` missing |
| `bench_frame_selftest_selfwatch` | lint | the self-watch line not looked for | the run with the line passed |
| `bench_frame_selftest_busy` | lint | busy always 75; then no load check before a run; then bench.sh ignoring the harness's 75 | exit 75 after a failure; runs measured on a busy machine; exit 1 for 75 |
| `bench_frame_selftest_busy` (D-B16, after the resume) | lint | the busy branch never taken; then a failed run's reasons not printed; then no limit on the tries | the retried pass and the still-busy machine exit 1, and the run that fails twice is made only once (2 runs, not 3); "not exit 1 with its reasons shown"; a run that failed twice passed on a third try (exit 0) |
| `check-all-self-test` (busy check-slow) | lint | check-slow's 75 not in check-all's list | exit 1, RED |
| `ids-perf-table-self-test` | lint | a perf id required without its part's record | grids and views ids listed with bench.md alone |
| `live_frames_script_reports` | bench suite | live-frames.sh without its busy check | ran while a stand-in console ran and while the app lock was held |

Not covered by a test of their own: the `go ROUTE` word (the frame bench and the live test fail without it:
`wait screen library` would time out; no hunk revert was run for it), and the two lines that set the script
timer's interval to the key gap (`Pace::tick` is tested; the bench's gaps of 50, 100 and 150 ms are multiples of the
50 ms tick, so the bench does not depend on those lines).

## Suite (2026-11-27, after the resume, on 1dc77a5; the bounds of 9d818de checked on the same run folders)

| Command | Result |
|---|---|
| `nice -n 15 cargo test -j 3 -p lco-ui script_` | ok: 7 passed (unit) and 1 (`script_other_root_writers_off`) |
| `nice -n 15 cargo test -j 3 -p lco-themes` | ok: every test binary passed (297 tests), exit 0 |
| `tests/lint/tools_selftest.sh` | the 10 PASS lines, `bench_frame_selftest_bounds`, `_selfwatch`, `_busy` among them |
| `make JOBS=3 lint` | LINT PASS (18 scripts, 40 PASS lines) |
| `make JOBS=3 bench ARGS=bench_frame_base` | PASS bench_frame_base (12 cases ok), make exit 0, at 23:33 on 1dc77a5 and again at 23:50 on b16de8d. The first try, before the resume (21:02), failed when the load rose from 3.9 to 14 during run A: the reason for D-B16 |
| `tests/bench/frame-bench.sh --looks` | PASS for the four probe looks, exit 0 (after a 150 s wait for the load) |
| `tests/live/selftest.sh live_frames_script_reports` | PASS (12 checks) |
| `python3 scripts/check-docs.py` | ok (also with `--strict`) |

Beside the suite: `cargo test -p lco-ui fixture_covers_built` ok; `make e2e-library` LIBRARY E2E PASS; the clippy
runs of `make check` (plain and `--features e2e`, `-D warnings`) passed before the resume (20:47) and no Rust file
changed since.

## Defaults chosen

- **D-B1** `idle_cpu` is two cases, `idle_cpu_home` and `idle_cpu_library` (30 s each), one line each.
- **D-B2** `tab_switch_fps` is a case of its own with unit `fps` (spec 5.1's unit list has no fps; D-8's floor needs
  a line). bench.sh accepts `fps`.
- **D-B3** A FAIL case line may say `value=none` (no measure: no SEGMENT line, no frame) or `limit=none` (no bound);
  bench.sh rejects `none` on an ok line.
- **D-B4** SEGMENT lines also carry `missed=N` (the gaps over 25 ms the report shows).
- **D-B5** Run A sets `SLINT_DEBUG_PERFORMANCE=refresh_full_speed,console` (see Reuse).
- **D-B6** `key-gap` switches to the exact pace; scripts without it keep the 150 ms gap counted from the previous
  input, as before.
- **D-B7** The bench opens the Library with the new `go library` word, the same in every theme.
- **D-B8** Every run starts from a fresh copy of the fixture: no console state, no caches, so before and after runs
  start alike (the first start's own work is in `first_frame` and `rss_settled`).
- **D-B9** `rss_library` is a 1 s segment after the Library's `idle_cpu_library` segment; `rss_after_scroll` uses 760 Down presses
  (`downs` in the bounds file: 7 columns at 2560x1440, 716 rows, and a margin), and the run checks that one more
  Down leaves the selection where it was.
- **D-B10** Provisional bounds as under "Bounds".
- **D-B11** A case line's `load=` is the 1-minute load right after the run (it covers the run).
- **D-B12** A phase perf id is required once its part's record `docs/phaseperf/<part>.md` exists (each part writes it
  on its branch), so the bench merge does not require grids', views' and covers' tests; a `check-slow` id only when
  `check-slow.log` exists; the `live_*` row never. The merges `perf-bench`, `perf-grids`, `perf-views`,
  `perf-covers` follow `e2e` in `test_ids.py` and `run_id.py`; the Makefile's `MERGES` and `partial_steps.sh` are
  unchanged (no `check-partial` for phase perf). `bench_ui_5000`, `bench_ui_apply_5000`, `bench_open_library` and
  `bench_group_push` keep their phase 4 rows.
- **D-B13** `make check-slow` = `check-slow-suites` + `frame-bench.sh --looks`; check-all runs both halves itself.
- **D-B14** live-frames.sh: the built-in themes default to the checkout's `themes/` (nothing of your console data is
  read); `--output NAME` writes the copy's `config.toml`; refusal exits as live-run.sh (3 another console, 1 a test
  build), 2 a folder that is no fixture; a 300 s limit on the console.
- **D-B15** A case with no bound in the file fails (`limit=none`), never passes silently.
- **D-B16** A run that fails while the 1-minute load right after it is not below the limit (4) is not counted: the
  machine got busy while it ran (on 2026-11-27 at 21:02 other builds took the load from 3.9 to 14 during base's run A,
  and every Library case went 20 to 200 % over its bound). Its FAIL lines are shown with the prefix
  `frame: (busy, not counted)`, its folder is kept as `run-<x>.busy`, and the run is made once more after the load
  check (exit 75 when the machine stays busy and nothing failed before). The second try counts whatever the load, so
  a slow app cannot hide behind the load it makes itself. A failure on a quiet machine counts at once, as before.
  The spec (5.1) names only the check before a run; this adds the one after a failed run.

## Open items

- **O-1** Before any fix, `tab_switch` runs at 29.8 fps on base (36.4 flow, 35.4 handheld), under D-8's 54; the
  provisional floors are before / 1.5. The integrator sets 54 from the after numbers.
- **O-2** Every Library case of every look is over the 4.17 ms of a 240 Hz frame before the fixes (8.4 to 24.5 ms);
  the bounds hold the before state, not the aim.
- **O-3** probe-handheld was first measured while the load rose to 5.3: its second run (load 3.4 to 4.0) was 12 to
  33 % lower, so its bounds, made from the higher run, are loose. The frame numbers move with the machine's load
  (base's `home_rest` 0.79 to 1.12 ms per frame over three runs); the integrator's after numbers want a quiet machine.
- **O-4** The S-26 row of `docs/final-round.md` says the script drives the console "for about 3 minutes"; it takes
  about a minute (run A is about 30 s). Text below.
- **O-5** Idle CPU counts 10 ms ticks: an `idle_cpu_*` segment (30000 ms) resolves 0.033 % of a core, so 0.2 % is 6 ticks.
- **O-6** Every run's log has wgpu's warning "Feature MAPPABLE_PRIMARY_BUFFERS enabled on a discrete gpu. This is a
  massive performance footgun"; not looked into (Skia's wgpu backend; for the covers or views part, or the
  integrator).
- **O-7** Not verified here: `make bench` with no argument and the full `SLOW=1 make check-all` (the integrator's);
  the live run on the real 240 Hz screen (S-26, yours).

## Self-check (lean list)

- **Task delivered:** items 1 to 7 of 8.1; drawn.rs had no text to apply. The open items above are what is missing.
- **No real data:** every app run was hidden (run-hidden.sh, nested KWin, isolate.sh); live-frames.sh ran only in its
  self-test inside run-hidden.sh, where HOME is a fixture; the fixtures carry `.lco-fixture`; outside the harness no
  app binary ran (the live test's `--version` call runs inside the sandbox). `make_covers.py` refuses unmarked folders.
- **UI thread:** the new words read `/proc/self/stat`, `/proc/self/statm` and `/proc/uptime` on the UI thread, in
  script runs only (as phase 4's `cpu mark` and `expect rss-mb` do); the production path gains one `Instant::now()`
  and three `Cell` updates per frame, no I/O.
- **Bad input:** a `segment end` without start, a bad case name, a key gap out of range or not a number are FAIL lines,
  never a panic; an unreadable /proc gives `unknown`; the report fails a missing or unreadable SEGMENT line.
- **No made-up value:** `rss_mb=unknown`, `first-frame-ms=none|unknown`, `value=none` instead of numbers; no key
  anywhere.
- **Every shipped theme draws:** no theme or theme API changed; the bench drew Home and the Library of base and the
  four probe looks without a FAIL line; `lco-theme conformance` passes on base (`--bundled`) and on the four probe
  looks (without `--bundled`: they take dialog, osk and pause from base, so `--bundled` reports those three as
  missing, on the unchanged themes too).
- **Focus and B:** navigation code unchanged; the `go` word and the key pace are script-only; `make e2e-library`
  passes on this branch (LIBRARY E2E PASS, 2026-11-27 23:43), so the older scripts still run on the changed runner.
- **Tests fail without their code:** the table under "Tests".

## Exact text for files this part does not own

**`docs/final-round.md`, row S-26** (replace the two middle cells of the row):

> The frame numbers on DP-2 (phase perf). Close the installed console, then run `scripts/live-frames.sh --output DP-2`
> from the checkout the console was installed from (`.worktrees/installed`): it starts the installed console on a
> copy of the 5000-game test library (not yours, nothing of yours is read or written) and drives it by itself for
> about a minute: Home, Library, focus moves, scrolling, tab switches. Keep your hands off the pad and the keyboard
> meanwhile, then read the table it prints. | One row per case with CPU per frame, frames per second, missed frames
> (gaps over 25 ms), the longest gap and the 240 Hz cost. Every row at or under 4.17 ms of CPU per frame (one 240 Hz
> frame), 236 or more of 240 fps while moving, no "self-watch" line; the builder compares the rows with the hidden
> numbers in `docs/phaseperf/record.md`

The T-1 note on the 60 Hz hidden session is already in the row; no change.

**`docs/phaseperf/record.md`** (the integrator's), the frame-count method: "Frames are counted in the app by the
rendering notifier (`AfterRendering`, `ThemeHost::frames_total`), read by the script words `segment start` and
`segment end`; run A sets `SLINT_DEBUG_PERFORMANCE=refresh_full_speed,console` so Slint redraws on every vsync (its
console line is not used); the hidden session presents at 60 Hz." And the before numbers: the tables of this file.

**`tests/bench/frame-limits.toml`** (owned here; for the integrator at the end): replace each provisional bound by
D-8 on the after numbers, `tab_switch_fps` at `{ min = 54 }` (delete the theme lines so `[default]` applies), and
drop the PROVISIONAL paragraph of the header.
