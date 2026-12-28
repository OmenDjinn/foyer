> Historical: describes the old Hub host and themes deleted 2026-12-19; copy in ~/Documents/Foyer-shelved-themes-reference

# Phase perf spec: speed fixes

_2026-11-27, label pperf-spec. Branch `phaseperf`, cut from `phase4` at 535f307 (the end of phase 4, with the realrun fixes). **Lean process:** this short spec, one build pass per part, a "Self-check" in each part record instead of a review, the gate once. You asked for this phase on 2026-11-26 after a speed check; it runs after phase 4 and before the console looks of phase 6a are merged. The numbers, run scripts and fixture builder of that check are in `~/Dev/sandbox/lco-perf-2026-11-26` (`out/analysis.txt`, `bench-results.txt`, `scripts/`): copy from it, never edit it. Nothing in this spec is built yet; every path below that does not exist is planned. No new feature and no look change: golden pictures stay the same unless a difference is explained. Phases 10, 14 and 15 and the features you dropped on 2026-11-26 are not planned here (PLAN.md, docs/final-round.md section 8)._

Words: a **slot window** is a fixed set of item slots that show the visible rows of a list plus a margin (3.2); the **view worker** is the new thread `lco-view` (D-5); the **integrator** is the merge-and-gate task after the four parts (section 8).

## 1 What you get, by request point

| Request point (lead's brief, 2026-11-26) | What perf delivers | Proof (section 5) |
|---|---|---|
| 1. Windowed grids and lists | Every list of games in every shipped theme (base, the four probe looks, `_test-widgets`) builds tiles only for the visible rows plus two rows on each side: base's `GameGrid`, and `HRow`, `VGrid` and `GroupedRows` of `themes/lco`. Focus, scroll position, focus memory, the pointer, touch, the pad and the look stay as they are. Theme API 1.3 adds two numbers so a grouped view finds the selected game without looking at every game. | `theme_items_bounded`, `theme_window_*`, `theme_grouped_*`, goldens unchanged |
| 2. UI thread | Filters, sorts, groups, searches, tab switches, library reloads and their row diffs are computed on the view worker. The UI thread applies prepared changes in steps of at most 3 ms (a 240 Hz frame is 4.17 ms) and a focus move reads one row. Cover files are found and checked off the UI thread. | `ui_*` of section 5, `bench_ui_slice_5000`, `bench_group_push` |
| 3. Cover memory | Why resident memory grows to 789 MB is measured and written down (MB per cause); decoded art is held to a byte budget and the heap is handed back after big drops. | `ui_art_budget_bytes`, `ui_loader_cache_bytes`, frame bench case `rss_after_scroll` |
| 4. Frame bench | A hidden frame bench on a 5000-game fixture with covers and the default renderer (Skia over wgpu): CPU per frame and fps for Home at rest, Library at rest, focus moves, scrolling and tab switches, the 240 Hz cost they imply, first frame, settled RSS, RSS after a full scroll and idle CPU, next to the headless UI benches. `--theme <id>` runs it on any theme (phase 6a's looks). Base runs in `make bench`, the four probe looks in `make check-slow`. | `bench_frame_base`, `bench_frame_probe_*`, `bench_frame_selftest_*` |
| Live, for you | The hidden session presents at 60 Hz only, so the real 240 Hz check stays live test T-1; the new side check S-26 reads the same frame numbers on DP-2. | `docs/final-round.md` T-1, S-26 |

**Aims.** Before: the speed check of 2026-11-26 (installed build phase4-ui 4a64e39, hidden KWin at 2560x1440 and 60 Hz, Skia over wgpu on the NVIDIA GPU, 5009-game fixture with a 264x352 cover per game, 4482 games on the All tab; CPU per frame = process CPU divided by the frames Slint drew). After: the integrator's frame bench and headless benches on the merged tree, in `docs/phaseperf/record.md`. A missed aim is an open item with its number, not a gate failure.

| Aim | Before | Aim |
|---|---|---|
| Library at rest, CPU per frame | 8.3 ms | at most 1.5 ms |
| Focus moves, scrolling | 9.6 to 10.7 ms, 10.9 to 11.2 ms | at most 2.5 ms |
| Tab switch | 16.8 to 18.4 ms, 36 of 60 fps | at most 4 ms, 59 or more of 60 fps |
| Home at rest | 0.8 ms | no worse |
| `selection_change` p95 (headless, 5000 games) | 6.29 ms | under 1 ms |
| Longest single UI-thread apply | 40 to 66 ms (`apply_filter` to `hide_one_game`) | at most 4 ms |
| `group_push` p95 | 2.67 ms (fails 2 ms) | passes at 2 ms |
| RSS after a full scroll | 789 MB, settled 380 to 450 MB | at most settled + 150 MB |
| First frame (warm), idle CPU | 0.48 s, 0.03 to 0.1 % of a core | no worse |

## 2 Reuse, and what is new

Searched: Slint 1.19.0's source (the `ListView` path in `i-slint-core` `repeater.rs`, std-widgets `ListView`, `item_rendering`), the slint-ui issue tracker, the sandbox's `interp-bench` (interpreted against compiled, 48 to 5000 rows), the phase 4 bench harness and worker threads, and the memory tools installed on this PC.

- **Slint 1.19.0** (the console's toolkit, used under GPL-3.0, pinned): `slint::Model`, `ModelNotify` and `ModelRc` carry the lazy row model (library API, no port). In 1.19 only `ListView` creates rows for the viewport alone (`repeater.rs`, `ensure_updated_listview`); the slot window does the same in the widgets' own code (design only). **`ListView` itself is not used** (D-1): it is a `ScrollView` with its own scroll bars and `Flickable` input, which would change the look, the pointer and touch behaviour and the focus glide, and the widgets already own their scroll math. Issue 12481 (the maintainers' advice for big grids: rows over a custom model) is the same row-model idea. The renderer walks every instantiated item on every frame (`item_rendering`, `filter_item`), and the interpreter reads each item's geometry through a map: interpreted against compiled is 1.2x at 48 rows, 2.5x at 500 and 5 to 7x at 5000 (sandbox `bench-results.txt`). Fewer items is the fix, not a compiled theme.
- **`cache-rendering-hint`** (Slint 1.19, a cached layer in the Skia renderer): only on a static subtree where the frame bench shows a gain (D-11).
- **`i-slint-backend-testing` 1.19.0** (already a dev-dependency of `lco-themes` and `lco-ui`): `ElementHandle` queries count instantiated items in tests.
- **The speed-check kit** (our own scripts in the sandbox's `scripts/`: `run.sh`, `probe.sh`, `frames.script`, `libidle.script`, `memidle-*.script`, `make_covers.py`, `analyze.py`): ported into `tests/bench/` and `tests/fixture/`.
- **The phase 4 bench harness** (`tests/bench/bench.sh`, `ui-bench.sh`, `run-hidden.sh`: the harness contract, the load check, exit 75): the frame bench is a third harness under the same contract. The rendering-notifier frame count of 535f307 (`frames_total` in `crates/lco-themes/src/host.rs`) and its script words (`wait frames`, `frames mark`, `expect frames-counted`, `boot report`) count the frames.
- **The `lco-query` worker pattern** (`crates/lco-ui/src/query.rs`: one thread, the newest request wins, the answer on the hub's queue) and **`crate::uithread::is_ui`** (the debug assertion that blocking work stays off the UI thread): reused for the view worker and the art lookups.
- **heaptrack 1.5.0** (installed, LGPL-2.1-or-later, run from outside; nothing linked), **glibc `malloc_trim`** through the `libc` crate (already a dependency of `lco-ui`), **jemalloc** (installed system library, BSD-2-Clause; `LD_PRELOAD` in one A/B run only, not shipped in this phase; it became the allocator on 2026-12-20, `crates/lco-ui/src/alloc.rs`).

New: the slot window in four widgets and base's grid, the `items-per-game` conformance check, the view worker with keyed diffs and per-row revisions, the lazy row model, the step meter, the art store with a byte budget and its file checks off the UI thread, the loader's byte budget and heap trim, the frame bench with its script words, and `scripts/live-frames.sh`. No new crate, no new dependency.

Risks, and what checks them:

- A slot that reads `root.games[i]` in many bindings makes the interpreter fetch the row many times: each slot reads its game once (`property <Game> g: root.games[i];`) and binds the rest to `g` (frame bench `scroll`).
- A model `reset()` drops state kept in items (hover, a running animation): only a list that changes in more than 64 places resets, and the focus is an index the hub keeps, not item state (`ui_apply_slices`, `make e2e-library`).
- Only built tiles carry a `Tile: <name>` label, as today (the tiles were already windowed); the script word `pointer tile N` needs N inside the window (`make e2e-library`, `make e2e-phase4`).
- With a worker the Library's first list arrives one answer later: Home does not wait for it, so the first frame does not move (frame bench `first_frame`); `open_library` measures the wait.
- Memory held outside the console's code (Skia's GPU resource cache, the NVIDIA driver) cannot be fixed here: it is measured and written down as an open item with its MB.

## 3 Screens and API

### 3.1 Screens

No new screen, route, layer, zone or hint. Every shipped theme keeps drawing what it draws today; the goldens and the frame bench show that the look did not change.

### 3.2 The slot window (widget library and base's grid; no API change)

Windowed: `GameGrid` (`themes/base/components/grid.slint`: base's Library, Hidden games and collection pages through `LibView`, and its Search page), `HRow` and `VGrid` (`themes/lco/widgets-lists.slint`), `GroupedRows` (`themes/lco/widgets-organize.slint`), and through them every screen that shows games with them (Library, Hidden games, Search, the probes' screens, `_test-widgets`). Not windowed (D-3): lists of values (tabs, categories, tags, facet values, menus, form rows, toasts) and Home's recent row (at most `HOME_RECENT` = 10).

Today `GameGrid` and `VGrid` build a `Rectangle` and a `TouchArea` for every game (only the tile inside is windowed), `HRow` a `Rectangle` for every game, and `GroupedRows` a `Rectangle` with a `wanted` binding for every game of every section. The rule, the same in every widget (`cols` = 1 for a list and for `HRow`, whose rows run along x):

- `R = ceil(L / p) + 2 * M` slot rows, with `L` the viewport, `p` the row pitch and `M` = 2 margin rows on each side (D-2).
- `first = clamp(floor(s / p) - M, 0, max(0, rows - R))`, with `rows = ceil(n / cols)` and `s` the strip's **current** offset: the animated `y` (or `x`), not its target, so the window follows a glide.
- Slot row `r` (0 to R - 1) shows row `first + mod(r - first, R)`, where `mod(a, b) = Math.mod(Math.mod(a, b) + b, b)` (Slint's `Math.mod` keeps the sign). Each row of the window is in exactly one slot, and a slot keeps its row while the window slides: only the slot that leaves takes the row that enters. Slot `(r, c)` shows game `row * cols + c`; a slot past the last game draws nothing and takes no pointer input.
- The position, size, focus test, `Tile`, badge slot, runner mark and `TouchArea` move from the per-game `Rectangle` into the slot unchanged; the pointer acts on the slot's game index, never on the slot number. A jump of more than one row keeps today's `snapping` (no glide).
- `GroupedRows`: every section keeps one empty `Rectangle` in the layout (the layout needs its height); its header and its tile row exist only while the section is within one viewport of the visible area. A built section's tiles are a slot window of `ceil(width / pitch) + 2 * M` columns over its games, placed with today's `shift`. The per-game `wanted` bindings go; the restore reads two new inputs instead (exact text, after `want-key`):

```slint
    /// perf: where the app's selection is, as indices into `sections` and into that section's
    /// `games` (Library.selected-section-index and Library.selected-in-section); -1 = not known.
    /// The focus moves there when the game at those indices has `want-key` (stale indices are
    /// ignored); with -1 it goes to the section named `want-section`, onto `want-key` when that
    /// tile is built, else onto the section's first game
    in property <int> want-section-index: -1;
    in property <int> want-in-section: -1;
```

**The check** (`crates/lco-themes/src/conformance.rs`): `lco-theme conformance` gains the check `items-per-game`, a conformance failure like a missing screen (D-12). On Home, the Library (grid, and grouped by runner), Hidden games and Search results it instantiates the theme with 200 and with 2000 mock games and reports when the item count grows by more than 64: `items-per-game: <route> builds <a> items with 200 games and <b> with 2000; build only the visible rows (guide: "Long lists")`. `docs/themes/guide.md` gains the section "Long lists": the rule above, the two inputs and the check.

`cache-rendering-hint: true` goes on a static subtree of a shipped theme (a background, a header, the hint bar) only where the frame bench shows at least 0.1 ms less CPU per frame on `library_rest` or `scroll`; each one is listed with its numbers in `docs/phaseperf/grids.md`.

### 3.3 Theme API 1.3 (exact text, `themes/lco/api.slint`)

In `Lco`, `in property <int> api-minor: 2;` becomes `in property <int> api-minor: 3;`. In `Library`, after `in property <string> selected-section;`:

```slint
    /// 1.3: the index in `groups` of the section that holds the selected game; -1 when group-by
    /// is none or nothing is selected (a grouped view puts its focus there without searching)
    in property <int> selected-section-index: -1;
    /// 1.3: the index of the selected game in that section's `games`; -1 when none
    in property <int> selected-in-section: -1;
```

Rust pushes both in the same step as `groups` and `selected-section`, so a theme never sees indices for another `groups` list. Also: `lco_themes::vocab::API_MINOR` is 3; `themes/_golden-api12/members-1.2.txt` is the snapshot of 1.2 and `themes/_golden-api13/` reads the two new members (`LCO_BLESS_GOLDEN=1 cargo test -p lco-ui golden_members`); `docs/themes/api-reference.md` is regenerated with `scripts/gen-theme-api-doc.py`. No new callback, struct, global, route or feature string.

**Binding text** (files of the grids part, applied by the integrator at the views merge, when the members exist): in `themes/base/components/libview.slint` and in `screens/library.slint` of `_probe-handheld`, `_probe-orbit`, `_probe-flow` and `_probe-blades`, inside `GroupedRows`, after the line `        want-key: Library.has-selected ? Library.selected.game.key : "";` add

```slint
        want-section-index: Library.selected-section-index;
        want-in-section: Library.selected-in-section;
```

in the `theme.toml` of those five themes `api = "1.2"` becomes `api = "1.3"`; in `crates/lco-themes/tests/theme_base.rs` the manifest test's `assert_eq!(m["api"].as_str(), Some("1.2"), "{t}");` expects `Some("1.3")`; and in `crates/lco-themes/tests/api_merge.rs` the list `OLDER` gains `"_golden-api13"` after `"_golden-api12"`. Until this text is applied a grouped view of base or a probe look finds a far selection only by section (D-4); everything else works.

**For phase 6a** (the integrator writes this as exact migration text in `docs/phaseperf/record.md`): 6a's additions (`Motion.idle`, `Params.aspect`) become 1.4: `api-minor: 4`, their comments say "1.4:", `API_MINOR` is 4, 6a's golden theme is `themes/_golden-api14` with a `members-1.3.txt` snapshot in `themes/_golden-api13`. Each look adds the two binding lines to its `GroupedRows`, declares `api = "1.3"` (or "1.4" when it uses `Motion.idle` or `Params.aspect`), passes `lco-theme conformance` (now with `items-per-game`) and records `tests/bench/frame-bench.sh --theme <id>`.

## 4 Data, storage and safety

- **No data writes:** no state.db change, no migration, no `pga.db` or game-file write, no new setting, no key, no network, no internet switch. Nothing in this phase reads your library; the live check S-26 runs on a copy of the test fixture.
- **Threads:** one new thread, `lco-view`. The UI thread does no file, database or process work (phase 4 spec 9): the cover lookup (`Deps::cover_of`, a stat per candidate file, today on the UI thread) and the art file stamps (`note_art_file`, `drop_changed_art`, today on the UI thread) move to `lco-view`; the loader already reads files on its own threads. Worker code has `debug_assert!(!crate::uithread::is_ui())`.
- **Answers:** each carries the generation of its request; an older one is dropped, never applied. A dead worker is restarted once with a warning in the log; until its next answer the last applied view stays on screen. Bad input (an unknown id, an empty list, a game gone between request and answer) gives an empty or shorter list, never a panic.
- **Memory:** 96 MiB of decoded art in the store beyond the keep set, 32 MiB in the loader (D-7); `malloc_trim(0)` in this process only, on a loader thread, at most once per drained queue (glibc builds only).
- **Tests and benches:** fixtures with the `.lco-fixture` marker, the hidden harness (`tests/bench/run-hidden.sh`), the fake power backend, no network. Covers are generated into the fixture folder under `target/`, never `/tmp`. `scripts/live-frames.sh` (planned) runs the installed console on a copy of the 5000-game fixture under a scratch HOME (as `tests/bench/isolate.sh` sets it up), refuses while another console runs, starts no game and writes nothing of yours.
- **Kept from 535f307:** games in their own systemd user scope (`Launcher`, `LCO_GAME_SCOPE`), Slint's `unstable-wgpu-30`, the boot guard's report, the default log filter, the self-watch thread (`crates/lco-ui/src/selfwatch.rs`), and `HelperCmd::installed` with its one call site (`installed_helper` in `crates/lco-ui/src/main.rs`; this phase adds no use).

## 5 Tests

Gate steps: `check` (cargo tests; proof `test <name> ... ok` in `check.log`), `lint` (the harness self-tests; `PASS <id>`), `theme-check` (conformance on base, now with `items-per-game`), `golden`, `golden-api`, `golden-real` (pictures unchanged), `bench` (`make bench`: phase 4's benches, `bench_ui_slice_5000` and `bench_frame_base`; exit 75 when the machine is busy), `check-slow` (only with `SLOW=1`: the four probe looks' frame benches), `ids` (`tests/lint/ids.py` also reads the table below). Everything is hidden, on fixtures. Each test is shown to fail once with its code reverted (written in the part's Self-check).

| Id | Where (owner) | Fails when | Step |
|---|---|---|---|
| `theme_items_bounded` | `crates/lco-themes/tests/windowed.rs` (grids) | in base, a probe look or `_test-widgets`, Home, the Library grid, the grouped Library, Hidden games or Search builds more than 64 items more with 2000 mock games than with 200 | check |
| `theme_items_check_flags_per_game` | `windowed.rs` (grids) | `items-per-game` passes a test theme with `for g in Library.games : Rectangle {}`, or flags the same screen built with a slot window | check |
| `theme_window_slots_keep_games` | `windowed.rs` (grids) | walking 500 games first to last and back in `GameGrid`, `VGrid`, `HRow` and `GroupedRows`, a drawn `Tile: <name>` is not the game at its index, or one step re-binds more than one row of slots | check |
| `theme_window_pointer_targets_game` | `windowed.rs` (grids) | after scrolling 300 rows, a hover, click or right-click on a tile acts on another game than the one drawn | check |
| `theme_window_edges` | `windowed.rs` (grids) | with 0, 1, `cols - 1` and `cols * R + 1` games, at the first and the last row and after the column count changes, a slot draws a game past the end, or the focus is not clamped as today | check |
| `theme_grouped_restore_far` | `windowed.rs` (grids) | with 20 sections and 5000 games, the inputs (17, 250) do not focus and draw that tile in one step; stale indices (another key) move the focus; -1 does not fall back to `want-section` | check |
| `theme_grouped_far_sections_unbuilt` | `windowed.rs` (grids) | a section more than one viewport away from the visible area has header or tile items | check |
| `ui_selection_no_list_work` | `crates/lco-ui` (views) | a Right or Down press on the 5000-game Library builds a view or a row, or compares rows, on the UI thread (counters), or writes a model row | check |
| `ui_view_off_ui_thread` | `crates/lco-ui` (views) | a filter, sort, group-by, search, tab switch or library reload runs `view_games`, `rows`, `visible`, `search_games` or `hidden_count` on the thread marked by `uithread::mark_ui` | check |
| `ui_lazy_rows_on_demand` | `crates/lco-ui` (views) | applying a 5000-game view builds more rows than the theme reads, or a row read shows the data of another revision | check |
| `ui_list_version_skips` | `crates/lco-ui` (views) | a push with no list change compares a row or writes a model | check |
| `ui_row_rev_diff` | `crates/lco-ui` (views) | renaming one game of a 20-section grouped view notifies rows other than its own 4, or compares rows whose revision did not change | check |
| `ui_stale_view_dropped` | `crates/lco-ui` (views) | an answer to an older request is applied after a newer request was sent | check |
| `ui_apply_slices` | `crates/lco-ui` (views) | with a fake clock, a step works past 3 ms, a splice is split between steps, the models disagree with the applied splices between steps, or `selected-index` does not follow the selected game | check |
| `ui_grouped_position` | `crates/lco-ui` (views) | `Library.selected-section-index` and `selected-in-section` do not name the selected game in `groups` after `select-in`, a regroup, a collapse and a library reload, are not -1 when ungrouped, or reach the theme in another step than `groups` | check |
| `ui_art_no_ui_thread_io` | `crates/lco-ui` (views) | selecting, scrolling or rebuilding runs the cover lookup or a file stamp on the UI thread (a fake lookup that records its thread) | check |
| `ui_art_budget_bytes` | `crates/lco-ui` (views) | after visiting 5000 games the store holds more than 96 MiB outside the keep set, or drops a cover of the keep set | check |
| `ui_cover_resolved_at_read` | `crates/lco-ui` (views) | a row read after its cover was dropped still holds that image, or does not ask for it again | check |
| `ui_loader_cache_bytes` | `crates/lco-ui/src/images.rs` (covers) | the loader cache holds more than 32 MiB, counts a 600x900 cover like a 264x352 one, or evicts out of LRU order | check |
| `ui_heap_trim_policy` | `images.rs` (covers) | the trim hook (a fake) runs on the UI thread, before the queue drained, twice for one drained queue, or after RSS grew by less than 16 MiB | check |
| `script_segment_report` | `crates/lco-ui/src/e2e.rs` (bench) | `segment end <case>` does not write one `SEGMENT` line with the CPU, frames (fake counter), wall time, RSS and longest frame gap since `segment start`, or a `segment end` without a start is not a FAIL line | check |
| `script_key_gap` | `e2e.rs` (bench) | `key-gap MS` does not set the time between `keys` letters (fake clock), or accepts a value under 16 or over 1000 | check |
| `script_first_frame_reported` | `e2e.rs`, `crates/lco-themes/src/host.rs` (bench) | `boot report` lacks `first-frame-ms=` with the time from process start to the first frame, or gives a number before any frame (it must say `none`) | check |
| `fixture_covers_built` | `tests/fixture/` (bench) | `build_fixture.py --covers` does not make one 264x352 cover and one 184x69 banner per game, differs between two runs with one seed, or writes into a folder without the `.lco-fixture` marker | check |
| `bench_frame_selftest_bounds` | `tests/lint/` (bench) | the report checker passes a case over its bound, fails one under it, or passes a missing `SEGMENT` line | lint |
| `bench_frame_selftest_selfwatch` | `tests/lint/` (bench) | a fake app log with a `self-watch:` line does not fail the run | lint |
| `bench_frame_selftest_busy` | `tests/lint/` (bench) | a load over the limit does not give exit 75 with nothing measured, or a failure before it does not give exit 1 | lint |
| `bench_frame_base` | `tests/bench/frame-bench.sh` (bench) | anything section 5.1 lists as a failure, for base, runs A and B | bench |
| `bench_frame_probe_handheld`, `bench_frame_probe_orbit`, `bench_frame_probe_flow`, `bench_frame_probe_blades` | `frame-bench.sh --looks` (bench) | the same, run A only | check-slow |
| `bench_ui_slice_5000` | `crates/lco-ui/src/bench.rs` (views) | for `apply_filter`, `apply_filter_result`, `filter_after_play_bump`, `open_filter_panel`, `hide_one_game`, `open_library`, `toggle_group`, `tab_switch` and `search_type`, the p95 over 20 runs of the longest single UI-thread step is over 4 ms | bench |
| `bench_ui_5000`, `bench_ui_apply_5000`, `bench_open_library` | `bench.rs` (views) | as in phase 4, now timing the UI-thread work after the worker's answer arrived; bounds set by the integrator from the after numbers (`selection_change` aims under 1 ms) | bench |
| `bench_group_push` | `bench.rs` (views) | `group_push` p95 over 2 ms (phase 4's target; the limit was raised to 3 ms after phase 4) | bench |
| `live_frames_script_reports` | `tests/live/selftest.sh` (bench) | `scripts/live-frames.sh` on a 300-game fixture in the hidden harness does not print one row per case with CPU per frame, fps and the 240 Hz cost, or does not refuse while another console runs | not in the gate (`live_*`); the bench suite |

Existing tests stay green, changed only where they read an internal the window replaces (`theme_fix_tests.rs` reads `first-row` and `row-span`; each change is listed in `docs/phaseperf/grids.md`): `crates/lco-ui/src/api/widget_tests.rs`, `theme_fix_tests.rs`, `geometry_tests.rs`, `drawn_tests.rs`, `crates/lco-themes/tests/probe.rs` and `theme_base.rs`, `make e2e-library`, `make e2e-phase4`, and all goldens at 0 px difference.

### 5.1 The frame bench (exact behaviour)

`tests/bench/frame-bench.sh [--theme ID] [--looks] [--list] [--fake-line]` (`--theme` defaults to base; `--looks` runs the four probe looks, run A only; `make bench` reaches it through `tests/bench/bench.sh` for the ids `bench_frame_*`). `bench.sh` with no argument runs `bench_frame_base` only; the probe looks run from `make check-slow`, whose log proves their ids. Phase 6a adds its looks to `--looks`.

- **Build and fixture:** the release binary with the `e2e` feature that `ui-bench.sh` builds into `target/bench`; the fixture `build_fixture.py --games 5000 --seed 4242 --covers` (a 264x352 JPEG cover and a 184x69 banner per game in the fixture's Lutris `coverart/` and `banners/`, drawn from the slug as `make_covers.py` does; built once per seed).
- **Two hidden runs per theme** through `tests/bench/run-hidden.sh` at 2560x1440 (the nested KWin presents at 60 Hz), default renderer (Skia over wgpu), `LCO_E2E_NOW` fixed:
  - **Run A**, with `SLINT_DEBUG_PERFORMANCE=refresh_full_speed` (a redraw on every vsync, so "at rest" measures a full redraw): `home_rest` (5 s after `wait settle`), `library_rest` (All tab, 5 s after `wait settle`), `focus_moves` (48 moves in a square, `key-gap 100`), `scroll` (60 Down, `key-gap 50`), `tab_switch` (20 next-tab presses, `key-gap 150`).
  - **Run B**, without it: `first_frame` (`first-frame-ms` of `boot report`), `rss_settled` (Home, 10 s after `wait settle`), `idle_cpu` (30 s on Home and 30 s on the Library without input, percent of one core), `rss_library` (Library at rest), `rss_after_scroll` (Down from the first row to the last at `key-gap 50`, then `wait settle` and 5 s).
- **Frame count** (D-9): the rendering notifier, read in-process by `segment start` and `segment end`; `expect frames-counted on` must hold, else the run fails. `SLINT_DEBUG_PERFORMANCE`'s `console` output is not used.
- **Output:** each segment writes `SEGMENT <case> cpu_ms=<n> frames=<n> wall_ms=<n> rss_mb=<n> max_gap_ms=<n>`. The report (`target/bench/frame/<theme>/report.txt`) gives per case CPU per frame, fps, missed frames (gaps over 25 ms), and the 240 Hz cost: `at240=<CPU ms per frame x 0.24> cores` and `fits240=yes|no` (CPU per frame at most 4.17 ms). Its case lines go into the bench log next to the headless benches: `ok|FAIL bench_frame_<theme>/<case> value=<v> unit=<ms/frame|ms|MB|%> limit=<v> profile=release load=<n>`, and `PASS bench_frame_<theme>` after the last case when all passed (`bench.sh` checks this format as it checks the p95 lines).
- **Bounds:** `tests/bench/frame-limits.toml`, per theme and case. The bench part writes provisional bounds from the before numbers (its branch has no fix); the integrator replaces them from the after numbers (D-8).
- **Fails:** a case over its bound; a missing `SEGMENT` line; frames not counted; any line with `self-watch` in the app's log; the app's exit status not 0. Exit 75 (not measured) when the load check of `bench.sh` finds the machine busy before a run; exit 2 for an unknown theme.
- **Time:** about 4 minutes per theme with both runs (base, in `make bench`); the four probe looks, run A only, about 6 minutes in `make check-slow`. With `e2e-startup` now about 2 min 50 s, a full `SLOW=1 make check-all` grows by about 12 minutes over phase 4's 80. _(2026-11-28, after the install: the boot guard's first tick is 30 s now, and `e2e-startup` takes about 75 s.)_

## 6 Done when

All hidden, on fixtures:

1. The `theme_*` tests of section 5 pass; `lco-theme conformance` passes, `items-per-game` included, on base and the four probe looks (`_test-widgets`, which has no manifest, through `theme_items_bounded`); `golden`, `golden-api` and `golden-real` show 0 px difference, or each changed picture is explained in `docs/phaseperf/grids.md` and re-blessed after looking.
2. The `ui_*` tests pass: the UI thread runs no view function and no file check, and worker answers are versioned.
3. `make bench` passes: phase 4's benches with their new bounds, `bench_ui_slice_5000`, `bench_group_push` at 2 ms (or 3 ms with an open item, D-10) and `bench_frame_base`; `make check-slow` passes the four probe looks' frame benches; no run has a `self-watch` line.
4. `docs/phaseperf/record.md` has the before and after numbers of every aim of section 1 for base and the four probe looks (a miss is an open item with its number), the frame-count method, the 240 Hz cost of each case, the memory breakdown, the 6a migration text of 3.3, the defaults of section 7, and the four parts' Self-checks.
5. `SLOW=1 make check-all` is green, with `ids` reading section 5 of this spec (a busy machine's exit 75 is re-run when idle); `python3 scripts/check-docs.py --strict` passes; `docs/themes/guide.md`, `docs/themes/api-reference.md` and `docs/api.md` say what the code does; PLAN.md's perf row says built.

## 7 Defaults chosen, questions and live tests

Defaults chosen (each also goes under "Defaults chosen" in `docs/phaseperf/record.md`):

- **D-1 A slot window, not `ListView`:** the look, the pointer, touch and the glide stay; `ListView` would change them (section 2).
- **D-2 Margin:** two rows (or columns) on each side of the visible ones; grouped sections are built within one viewport of the visible area. More margin means fewer re-binds on a fast scroll but more items each frame.
- **D-3 Lists of values keep their repeaters:** tabs, categories, tags, facet values, menus, form rows, toasts and Home's 10 recent games grow with your values, not your games.
- **D-4 Theme API 1.3** carries the grouped view's indices (3.3); 6a's additions become 1.4. A theme without the two bindings still works: its grouped view finds the selected section, and the game only when that tile is built.
- **D-5 One new worker, `lco-view`,** not `lco-query`: `lco-query` keeps its one database connection busy with rules, `lco-view` needs none; with organizing on, `lco-query`'s ids go to `lco-view`, which builds the rows.
- **D-6 Applying changes:** up to 64 splices as row notifications, more as one model reset (the window then re-reads only its rows); one step stops after 3 ms of work, leaving about 1 ms of the 240 Hz frame for drawing.
- **D-7 Art budget:** 96 MiB of decoded covers and heroes in the store beyond the keep set, 32 MiB in the loader; the heap is trimmed once the loader's queue drains and RSS grew 16 MiB or more since the last trim (glibc only). Covers keep their decoded size (at most 600x900): your library of about 40 games fits whole (Q-56).
- **D-8 Frame bench placement and bounds:** base in `make bench` (so in `check-all`, about 4 minutes), the four probe looks in `make check-slow` (about 6 minutes). Bounds: the larger of the after number times 1.5 and the after number plus 0.5 ms per frame; RSS the after number plus 100 MB; first frame times 1.5; idle CPU at most 0.2 % of a core (T-1's target); fps at least 54 of 60 in `tab_switch`. Exit 75 when busy.
- **D-9 Frame count:** the rendering notifier, read in-process (exact); `refresh_full_speed` only forces a redraw per vsync in run A.
- **D-10 `group_push` limit back to 2 ms** (phase 4's target); a miss keeps 3 ms and becomes an open item with its number.
- **D-11 `cache-rendering-hint` only with a measured gain** of at least 0.1 ms per frame (each cached layer costs GPU memory).
- **D-12 `items-per-game` is a conformance failure.** `lco-theme conformance` is what the gate and theme authors run; the app does not run it when it loads a theme, so a third-party theme with a per-game list still loads (it is only slow with a big library).

Added to `docs/final-round.md`: question Q-56 (D-7); a note on T-1 that the hidden session presents at 60 Hz only, so T-1 stays the real 240 Hz check; side check S-26 (10 minutes, Sitting 1 Block A after S-25): `scripts/live-frames.sh` drives the installed console on a copy of the 5000-game fixture on DP-2 and prints the frame table; and section 8, "Dropped at your request (2026-11-26)".

## 8 Parts and merge order

Four parts, built at once from this commit by different agents, each on its own branch `phaseperf-<part>` cut from this commit in its own worktree `.worktrees/pperf-<part>` (its own cargo target there; the first build is cold).

**Merge order: bench, grids, views, covers.** Bench first, so every later merge can run the frame bench. Grids before views: the binding text of 3.3 needs both the windowed `GroupedRows` and the 1.3 members, and the integrator applies it at the views merge. Covers last: it measures on top of the others, and any exact text it sends for another part's file is applied at its merge. After the last merge the integrator applies the exact texts the records list, sets the frame bounds from the after numbers (D-8), runs `SLOW=1 make check-all`, writes `docs/phaseperf/record.md`, and marks PLAN.md's perf row built. Every part writes `docs/phaseperf/<part>.md` (what it built, its numbers, exact text for files it does not own, a Self-check with the lean list, open items) and sends exact text for any file it does not own. Only the integrator writes `PLAN.md`, `docs/final-round.md`, `docs/phaseperf/record.md` and `tests/golden/UPDATED.txt`. Every part: `nice -n 15`, at most 3 jobs, scratch in `~/Dev/sandbox/lco-phases/<label>/`, GUI only through `tests/bench/run-hidden.sh`.

The Self-check of each part record answers, one line each:

- the part's task of this section is delivered in full (or what is missing is an open item);
- no write to real Lutris or console data; nothing ran outside the hidden harness except `--version`-style calls;
- no file, database or network work on the UI thread (the `uithread::is_ui` assertions hold in a debug build);
- no panic on bad input (empty lists, stale answers, 0 and 1 games, a missing cover file);
- no made-up value, and no key in code, logs or test output;
- every shipped theme still draws every screen (`lco-theme conformance` on base and the four probe looks);
- focus is never lost and B always goes back (the e2e Library tests);
- each new test failed once with its code reverted (which hunk, which test).

### 8.1 bench (needs_phase4_ui: yes)

**Owns:** `crates/lco-ui/src/e2e.rs`, `crates/lco-ui/src/drawn.rs`, `crates/lco-themes/src/host.rs`, `tests/bench/` except `mem-probe.sh` and `mem/`, `tests/fixture/`, `tests/lint/`, `tests/gate/`, `tests/run-id.sh`, `tests/check-all.sh`, `Makefile`, `scripts/live-frames.sh` (new), `tests/live/selftest.sh`, `tests/live/selftest-inner.sh`, `docs/phaseperf/bench.md`.

**Task:** (1) Script words in `e2e.rs` (documented in its header): `segment start`; `segment end <case>`, which writes the `SEGMENT` line of 5.1 to `<script>.result` (process CPU from `/proc/self/stat`, frames from the rendering notifier since the start, wall time, RSS, longest gap between two frames); `key-gap <ms>` (16 to 1000; the default stays 150 ms); and `first-frame-ms=<n>|none` in `boot report`. In `host.rs`, next to `frames_total`, keep the instant of the first frame and the longest gap since a mark (no allocation per frame); the process start comes from `/proc/self/stat`. (2) `tests/fixture/make_covers.py` (ported from the sandbox, a notice line naming it) and `build_fixture.py --covers`. (3) `tests/bench/frame-bench.sh`, the scripts `tests/bench/frame/*.script`, the report checker `tests/bench/frame_report.py`, `tests/bench/frame-limits.toml`, all as 5.1 says; `bench.sh` routes `bench_frame_*` to it and accepts its case lines; `make check-slow` runs `--looks`; the step table of `tests/check-all.sh` and `tests/bench/README.md` give the new times. (4) Before any fix exists, run it on base and the four probe looks and write the before numbers in `docs/phaseperf/bench.md`; set the provisional bounds from them. (5) `ids.py` reads the id table of section 5 of this spec beside phase 4's (prefixes `theme`, `ui`, `script`, `fixture`, `bench`, `live` exist; the probe ids only when `check-slow.log` exists); rows in `tests/gate/owners.txt`; the self-tests `bench_frame_selftest_*` in `tests/lint/tools_selftest.sh`. (6) `scripts/live-frames.sh`: refuses while another `lutris-console` runs (as `live-run.sh` does) and on a test build; copies the 5000-game fixture into a scratch folder, sets HOME and the XDG folders there as `tests/bench/isolate.sh` does, starts the installed `~/.local/bin/lutris-console` (or `--binary`) with `--script` and run A's segments on your desktop, and prints one row per case (CPU per frame, fps, missed frames, the 240 Hz cost); its self-test `live_frames_script_reports` runs it inside `run-hidden.sh` (it needs a display, so not inside `isolate.sh` alone) with a 300-game fixture and `--binary` pointing at a release build without `e2e`. (7) If a window change of grids needs a change in `drawn.rs` (`pointer tile N`), apply grids' exact text at the grids merge.

**Suite:** `nice -n 15 cargo test -j 3 -p lco-ui script_`; `nice -n 15 cargo test -j 3 -p lco-themes`; `tests/lint/tools_selftest.sh`; `make JOBS=3 lint`; `make JOBS=3 bench ARGS=bench_frame_base` (exit 75 on a busy machine: wait and re-run); `tests/bench/frame-bench.sh --looks`; `tests/live/selftest.sh live_frames_script_reports`; `python3 scripts/check-docs.py`.

### 8.2 grids (needs_phase4_ui: yes)

**Owns:** `themes/lco/` except `api.slint`; `themes/base/`, `themes/_probe-handheld/`, `themes/_probe-orbit/`, `themes/_probe-flow/`, `themes/_probe-blades/`, `themes/_test-widgets/` (the binding text of 3.3 arrives at the views merge); `crates/lco-themes/` except `src/host.rs`, `src/vocab.rs` and `src/mock.rs`; `crates/lco-ui/src/api/widget_tests.rs`, `theme_fix_tests.rs`, `geometry_tests.rs`, `drawn_tests.rs`; `docs/themes/guide.md`; `docs/phaseperf/grids.md`.

**Task:** (1) The slot window of 3.2 in `GameGrid`, `HRow`, `VGrid` and `GroupedRows`, with `GroupedRows`' two inputs (exact text of 3.2) and its far sections unbuilt. Keep every other property, callback, zone, label and number of these widgets; read the code before changing it (the `snapping`, `first-row` and `row-span` logic of `VGrid` is today's partial window). (2) `items-per-game` in `conformance.rs`. Its 200 and 2000 games are made in `conformance.rs` itself, from copies of the mock's first game with new keys and names, set on the instance after `MockApp::wire` (`mock.rs` belongs to views in this phase; if you need a change there, send exact text). (3) The `theme_*` tests of section 5 in `crates/lco-themes/tests/windowed.rs`; update the four lco-ui widget test files only where they read a replaced internal, and list each change. (4) `cache-rendering-hint` per D-11, measured with a copy of the sandbox kit in your scratch (the repo's frame bench exists only after the bench merge). (5) The guide's "Long lists" section (3.2). (6) Goldens: render `make golden`, `make golden-api` and `make golden-real` and expect 0 px; do not re-bless; explain any difference in your record. (7) Before and after numbers from the sandbox kit's run A on base at 5000 games, in your record.

**Suite:** `nice -n 15 cargo build -j 3 -p lco-themes --bin lco-theme`; for base and each probe look: `target/debug/lco-theme check <theme> --builtin themes --lib themes/lco` and `target/debug/lco-theme conformance <theme> --bundled --builtin themes --lib themes/lco`; `nice -n 15 cargo test -j 3 -p lco-themes`; `nice -n 15 cargo test -j 3 -p lco-ui api::`; `make JOBS=3 theme-check golden golden-api golden-real e2e-library e2e-phase4`.

### 8.3 views (needs_phase4_ui: yes)

**Owns:** `crates/lco-ui/` except `src/e2e.rs`, `src/drawn.rs`, `src/images.rs` and the four widget test files of grids: in particular `src/hub.rs` and every `src/hub_*.rs`, `src/query.rs`, `src/snapshot.rs`, `src/main.rs`, `src/bench.rs`, `src/uithread.rs`, `src/api/` (with `fill.rs`, `host.rs`, `keyed.rs`, `value.rs`, `mirror.rs`, `mock.rs`, `hub_lite.rs`, `models_tests.rs`, `contract_tests.rs`, `golden_members.rs`), the new `src/viewwork.rs`, `src/api/lazy.rs` and `src/art.rs`, and `crates/lco-ui/Cargo.toml`; `themes/lco/api.slint`, `crates/lco-themes/src/vocab.rs`, `crates/lco-themes/src/mock.rs`, `themes/_golden-api12/members-1.2.txt`, `themes/_golden-api13/`; `docs/themes/api-reference.md`, `docs/api.md`; `docs/phaseperf/views.md`.

**Task:** (1) `viewwork.rs`: the thread `lco-view`, started like `query::Worker`. A `ViewReq` (generation, tab, sort and direction, group-by, search text, show-hidden, and with organizing on `lco-query`'s ids) and an `Arc` snapshot of the library and the sets the hub filters with, made once per change, go in; a `ViewOut` (generation; a `ViewList` for the Library, each section, Search results, Hidden, Home's recent and favourites; the counts; the selected game's `(section, index)`; the cover paths and file stamps of the games near the focus) comes back on the hub's queue. The code that builds them today in `Hub::rebuild` (`view_games`, `rows`, `visible`, `search_games`, `hidden_count`, `home_games`) moves there; it is not rewritten. The newest request wins. (2) `ViewList`: `ids`, `rows` (built on the worker, `cover` left empty), a per-row revision (a hash of the row's fields), positions by game id, a `version` that changes when ids or any revision change, and the keyed diff against the last list of the same slot (splices), all computed on the worker. (3) `api/lazy.rs`: `LazyRows`, a `slint::Model<Data = Value>` over a `ViewList`: `row_data(i)` builds row i's value on demand and takes its cover from the art store at that moment; up to 64 splices arrive as row notifications, more as one `reset()`; `patch(id)` notifies one row through the positions. `Library.games`, `recent`, `favourites`, the Search and Hidden lists and each section's `games` are `LazyRows`; `groups` is a keyed model of sections that keeps a section's `LazyRows` while its id stays. (4) `api/host.rs`, `keyed.rs`, `fill.rs`: `set_games` and `set_sections` take a `ViewList` and return at once when its version is the one shown; `patch_game` goes through the positions; per-row revisions replace the 20,000-row compare of `group_push` (phase 4's open item spec-10). (5) `hub.rs` and the `hub_*.rs` files: `rebuild()` sends a `ViewReq` and returns; `pump()` applies a `ViewOut` with the step meter; `select_index(i)` reads `ids[i]`; `ensure_covers` and the keep set of the art store read the current `ViewList`; none of the functions named in (1) runs on the UI thread (each has `debug_assert!(!uithread::is_ui())` and a call counter for the tests); `Library.selected-index` follows the selected game by id after each apply. (6) The step meter: one step applies whole splices until 3 ms have passed, then re-arms the hub's zero timer; `selected-index`, `selected-section-index` and `selected-in-section` are set in the step that moves the selected game; tests use a fake clock. (7) `art.rs`, moved out of `hub.rs` (`covers`, `heroes`, `art_age`, `art_file`, `requested`, `trim_art`, `note_art_file`, `drop_changed_art`, `request_cover`, `request_hero`, `ensure_covers`): a byte budget (`ART_BUDGET_BYTES` = 96 MiB, width x height x 4 per held image) for everything outside the keep set (12 games before and 36 after the focus in the current list, and Home's first 24, as today); the keep set is never dropped; `Deps::cover_of` and the stamps run on `lco-view` and arrive with the `ViewOut`; `drop_changed_art`'s checks run there on a library reload. (8) API 1.3 as 3.3 says: the text in `api.slint`, `API_MINOR` 3, `selected_section_index` and `selected_in_section` in `fill.rs` pushed with `groups`, their values in `api/mock.rs` and in the theme mock `crates/lco-themes/src/mock.rs` (beside its `selected-section`, consistent with it; `the_mock_sets_every_in_property_of_the_contract_except_a_listed_few` in `crates/lco-themes/tests/misc.rs` needs them), the contract tests, the 1.2 snapshot and `_golden-api13`, `api-reference.md` regenerated; put the binding text of 3.3 in your record for the integrator. (9) `bench.rs`: the bench id `bench_ui_slice_5000` (the step meter reports the longest step of an operation); the phase 4 cases time the UI-thread work after the worker's answer (the wait is not timed; `STUCK` still fails a case after 20 s); `group_push`'s limit is 2.0 ms. Say in your record what each case now measures. (10) `docs/api.md`: the threads and what runs where.

**Suite:** `nice -n 15 make JOBS=3 check` (fmt, clippy with `-D warnings`, every cargo test with `LCO_REQUIRE_SANDBOX=1`); `make JOBS=3 api-doc`; `make JOBS=3 bench ARGS="bench_ui_5000 bench_ui_apply_5000 bench_ui_slice_5000 bench_open_library bench_group_push"` (exit 75 on a busy machine: wait and re-run); `make JOBS=3 e2e-library e2e-phase4 e2e-startup`.

### 8.4 covers (needs_phase4_ui: yes)

**Owns:** `crates/lco-ui/src/images.rs`, `tests/bench/mem-probe.sh` and `tests/bench/mem/` (new), `docs/phaseperf/covers.md`.

**Task:** (1) Measure before changing anything, with `tests/bench/mem-probe.sh` (new; built from the sandbox's `run.sh`, `probe.sh` and `memidle-*.script`; `--fixture DIR` takes any fixture with covers, made in your scratch with a copy of `make_covers.py` until the bench merge; `--binary`, `--env K=V`): RSS and `/proc/<pid>/smaps_rollup` (anonymous, file, shared) and the GPU driver's mappings at settled, Library at rest, after a full scroll and 60 s later; one heaptrack run of the scroll (top peak allocation sites); A/B runs with `MALLOC_ARENA_MAX=2`, with `LD_PRELOAD=/usr/lib/libjemalloc.so.2`, without covers, and with the software renderer. Write the breakdown, MB per cause, in your record. (2) In `images.rs`: bound the loader cache by bytes (`LOADER_BUDGET_BYTES` = 32 MiB, width x height x 4 per entry, LRU order kept) instead of `CACHE_CAP` = 200 entries; a private `heap` module with `trim()` (`malloc_trim(0)` through `libc` under `cfg(all(target_os = "linux", target_env = "gnu"))`, a no-op elsewhere) and its policy: when a worker finds the queue empty after a job and RSS (`/proc/self/statm`) grew 16 MiB or more since the last trim, it trims once. Keep `Loader`'s public API (`new`, `request`, `pending`, `cached`) as it is. Decoded size stays at most 600x900 (D-7). (3) A cause outside `images.rs` (for example rows that hold images, which views' lazy rows address) gets exact text for that file in your record, with the A/B numbers that justify it; the integrator applies it at your merge. (4) After the integrator's last merge, `mem-probe.sh` runs again on the merged tree (the integrator's step).

**Suite:** `nice -n 15 cargo test -j 3 -p lco-ui images::`; `nice -n 15 cargo clippy -j 3 -p lco-ui -- -D warnings`; `tests/bench/mem-probe.sh --fixture <your 5000-game fixture>` before and after your change (numbers in your record).
