> Historical: describes the old Hub host and themes deleted 2026-12-19; copy in ~/Documents/Foyer-shelved-themes-reference

# Phase perf, part grids: the slot window and `items-per-game`

_2026-11-27 and 28, label pperf-grids. Branch `phaseperf-grids` in `.worktrees/pperf-grids`, cut
from a601d75 (the phase perf spec). Spec: `docs/phaseperf-spec.md` 3.2, 5 and 8.2. Lean process: no
review, the Self-check below. The work was cut off by two reboots on 2026-11-27 (about 21:11 and
22:15); it was checked and finished after them from the commits on the branch._

## What was built

- **The slot window (3.2)** in base's `GameGrid` (`themes/base/components/grid.slint`) and in `HRow`,
  `VGrid` (`themes/lco/widgets-lists.slint`) and `GroupedRows` (`themes/lco/widgets-organize.slint`):
  `R = ceil(L / p) + 2 * 2` slots (rows, or columns for `HRow` and a grouped section's row) instead of
  one element per game. `first` follows the strip's animated offset (`-strip.y`, `-strip.x`), so the
  window moves with a glide; slot `r` shows row `first + mod(r - first, R)` with the double
  `Math.mod`; slot `(r, c)` shows game `row * cols + c`; a slot past the last game draws nothing and
  its `TouchArea` is disabled. Position, size, focus test, `Tile`/`Card`, badge slot, runner mark and
  `TouchArea` moved from the per-game element into the slot unchanged, and the pointer handlers use
  the slot's game index. The snapping rules are kept (`GameGrid` and `VGrid`: more than one row;
  `HRow`: more than three tiles). Each slot has `z: <its game index>`, so the slots paint (and the
  search API finds them) in game order whatever order the window reuses them in (see "Paint order").
- **Copy on change:** each slot keeps the row (or game) it shows in a plain property that `init` and
  a `changed` handler copy from the computed one (`r-now` to `r` in `GameGrid` and `VGrid`, `i-now`
  to `i` in `HRow`, `k-now` to `k` in a grouped row). Slint 1.19 marks every binding that depends on
  a changed property dirty, all the way down, without comparing values (`mark_dependencies_dirty` in
  `i-slint-core` `properties.rs`), and the window follows the animated strip, so with the slot's row
  bound straight to the window every slot read its game again, and redid its tile, on every frame of
  a glide (one step of a 4-column `GameGrid` in a 1280x720 window read a game 360 times; at most 9
  are allowed). A `changed` handler runs only when the value differs, and a plain property that is
  set to the value it has marks nothing (`Property::set`), so now only a slot whose row changes reads
  its game (`theme_window_glide_reads_few_rows`). The grouped row's name line reads the focused game
  through one property (`nlr.fg`) for the same reason. The window start itself stays a binding: a
  copy of it as well made no test fail, so it was taken out again (4a92b16).
- **Base's `GameGrid` lands a far move at once whatever reads the strip first:** the slots' copies
  read the strip while the `changed` handlers run, possibly before `changed current` has set
  `snapping`, and a glide keeps the duration it started with
  (`AnimatedBindingCallable::evaluate` in `i-slint-core` `properties/properties_animations.rs`). With
  the copies alone a focus set from outside 6 rows away glided for 200 ms (the lco-ui test below
  failed on 2ac4ccf: `a jump of several rows lands at once: 71.28 -> -544.28 -> -2061.72`). The
  strip's duration now comes from `lands`: a change the handlers have not seen yet (the stored first
  row `fr` still behind `fe`) is judged from `fe`, `fr` and the column count as they will judge it,
  a seen one keeps their `snapping`; `go()` (the keys) sets `snapping` itself before it moves the
  focus. The list's length is left out: the app changes the rows of the same model
  (`ApiHost::set_keyed_list`), which no `changed` handler sees. `HRow` and `VGrid` already set
  `snapping` in the function that moves the focus, and `GroupedRows` in `restore()`, before the
  target moves.
- **Three helpers in `NavMath`** (`themes/lco/nav.slint`): `window-rows(view, pitch, margin)`,
  `window-first(offset, pitch, margin, rows, slots)` and `window-row(r, first, slots)`, used by all
  four widgets and by the guide's example.
- **`GroupedRows` (3.2):** every section keeps one empty `Rectangle` of its height in the layout; its
  header, name line and tile row exist only while the section is within one viewport of the visible
  area, where the view is now in its glide (`if secr.near`); a built section's tiles are a slot window
  of `ceil(width / pitch) + 4` columns placed with today's `shift`. The per-game `wanted` bindings are
  gone except inside the built slots (the -1 fallback onto `want-key`); the restore reads the two new
  inputs `want-section-index` and `want-in-section` (exact text of 3.2, after `want-key`). A restore
  that jumps more than one section lands at once (`snapping`, cleared by any key or pointer action).
- **`items-per-game` (D-12)** in `crates/lco-themes/src/conformance.rs`: on Home, the Library (grid,
  and grouped by runner), Hidden games and Search, the theme gets 200 and then 2000 games (copies of
  the mock's first game with keys `perf-<i>` and names `Perf Game <i>`, set after `MockApp::wire`;
  `mock.rs` is not changed), and fails with the message of 3.2 when a place builds more than 64
  items more. Home's recent row stays at the app's 10 games (`HOME_RECENT`); the favourites get the
  whole library (a list as long as the user makes it). The grouped Library has 4 sections (copies of
  the mock's first section, open). `Options::items_per_game` (default on) lets a test leave it out.
- **The item walk** `crates/lco-themes/src/items.rs`: counts every item Slint built (every repeater
  and `if` instance), drawn or clipped away. The testing crate's `ElementHandle` search cannot do
  this: it skips items outside their parents' clip (a grid with 2000 per-game rectangles of which 12
  are in view looks like 12 there). The walk reads Slint's item tree through
  `slint::private_unstable_api` (Slint is pinned at =1.19.0).
- **Tests** `crates/lco-themes/tests/windowed.rs`: the seven of section 5,
  `theme_window_glide_reads_few_rows` (the copies above) and `the_item_walk_counts_what_a_clip_hides`
  (see below).
- **Guide** `docs/themes/guide.md`: section "Long lists" in section 5 (the rule, the helpers, copy on
  change, deciding a jump before the strip moves, the paint order, an example list, the two inputs,
  the check), the conformance bullet and the command table name `items-per-game`. The guide's
  example is compiled and measured by `theme_items_check_flags_per_game`.
- **lco-ui widget tests:** none of `widget_tests.rs`, `theme_fix_tests.rs`, `geometry_tests.rs` and
  `drawn_tests.rs` reads a replaced internal (`first`, `span`, `first-row` and `row-span` of `VGrid`,
  `wanted`): `theme_fix_tests.rs` reads `GameGrid`'s outputs `first-row`, `rows`, `columns`,
  `strip-y`, `cur` and `snapping`, which are kept, and the `first-row` that `widget_tests.rs` calls is
  the form helper of `NavMath`, not a list's. One test grew: `theme_fix_tests.rs`'
  `the_base_grid_rows_really_glide_one_row_and_really_jump_more_than_one` also checks that the
  one-row step after a jump glides (the landing rule above).

## Numbers

### Frames: the sandbox kit's run A, base

The kit of `~/Dev/sandbox/lco-perf-2026-11-26` copied into
`~/Dev/sandbox/lco-phases/pperf-grids/kit` (its `run.sh` changed only in paths, a fresh copy
of the fixture per run, `$BIN` and `$THEMES`; `analyze.py`, `probe.sh`, `frames.script` and
`libidle.script` as they are): hidden KWin at 2560x1440 and 60 Hz, Skia over wgpu (`winit-skia`) on the
NVIDIA GPU, `SLINT_DEBUG_PERFORMANCE=refresh_full_speed,console` (a redraw on every vsync),
`LCO_E2E_NOW` fixed. CPU per frame = process CPU of the segment divided by the frames Slint reported
in it. One binary for every column: this branch's `lutris-console` built `--release --features e2e`
into `target/bench` (this part changes no app code, so it is a601d75's app; the folder is deleted
again); only `LCO_BUILTIN_THEMES` differs: a601d75's `themes/` (copied to `themes-before/`, checked
equal to `git show a601d75:themes/...`) against this branch's themes at 0bf3d68 (`themes-final3/`,
from `git archive`). Runs 21 and 22 of each, interleaved (before, after; the order reversed in run 22;
`kit/final3run.sh`, `kit/final3run.log`), 2026-11-28 01:33 to 01:41, load1 1.7 to 3.6 at their
starts. `python3 -I kit/summary.py kit/out` prints every run; each run's files are in `kit/out/<run>/`.

5009 games with a 264x352 cover each (`fx5000-pristine`):

| Case (kit segment) | Before: CPU ms per frame (runs) | fps | After: CPU ms per frame (runs) | fps | Aim (spec 1) | 240 Hz after: cores (fits 4.17 ms) |
|---|---|---|---|---|---|---|
| `home_rest` (Home, 6 s idle) | 0.80 (0.82, 0.79) | 60.0 | 0.79 (0.79, 0.79) | 60.2 | no worse | 0.19 (yes) |
| `library_rest` (All tab, 6 s idle, `libidle.script`) | 7.54 (7.57, 7.51) | 60.0 | 1.45 (1.45, 1.45) | 60.0 | at most 1.5 | 0.35 (yes) |
| `focus_moves` (48 moves in a square) | 8.75 (8.69, 8.82) | 59.9 | 2.40 (2.39, 2.41) | 60.2 | at most 2.5 | 0.58 (yes) |
| `scroll` (60 Down) | 9.54 (9.49, 9.58) | 59.8 | 3.25 (3.20, 3.30) | 60.0 | at most 2.5 | 0.78 (yes) |
| `tab_switch` (20 next-tab presses) | 19.86 (19.75, 19.97) | 35.2 | 8.16 (8.32, 8.00) | 49.5 | at most 4, 59 fps | 1.96 (no) |

RSS (kit samples): settled 427 and 448 MB before, 449 and 421 after; after the tab switches 722 and
780 MB before, 688 and 662 after; after the scroll 705 and 761 before, 666 and 641 after. First frame
457 and 435 ms before, 453 and 454 after. With the slot window alone, base meets the aims for the
Library at rest, focus moves and Home at rest; scrolling and tab switches stay above theirs. What
is left of those includes the UI-thread list work that part views moves to the view worker (spec 1,
point 2); the integrator judges the aims on the merged tree. Two earlier sessions agree: 00:33 to
00:49 (4a92b16, before the landing rule; runs 11 and 12) gave 7.62 before and 1.47 after at rest,
8.79 and 2.42 for focus moves, 9.58 and 3.17 for the scroll and 19.63 and 8.24 (47.5 fps) for tab
switches; 2026-11-27 (544bb91, before the copies; runs 1 and 2) gave 8.56 and 1.60, 9.05 and 2.95,
10.54 and 4.37, and 20.45 and 8.82.

41 games with covers (`fx40-pristine`, built with `tests/fixture/build_fixture.py` and the kit's
`make_covers.py`), the same session:

| Case | Before: CPU ms per frame (runs) | fps | After: CPU ms per frame (runs) | fps |
|---|---|---|---|---|
| `home_rest` | 0.93 (0.87, 0.98) | 60.1 | 0.86 (0.85, 0.87) | 60.1 |
| `library_rest` | 1.48 (1.45, 1.50) | 60.0 | 1.81 (1.72, 1.91) | 60.0 |
| `focus_moves` | 2.49 (2.38, 2.60) | 59.3 | 2.67 (2.73, 2.62) | 59.4 |
| `scroll` | 1.39 (1.31, 1.47) | 60.0 | 1.89 (1.79, 1.99) | 60.0 |
| `tab_switch` | 1.89 (1.80, 1.97) | 60.0 | 2.00 (1.97, 2.02) | 60.0 |

A small library costs more than before: about 0.3 ms per frame at rest, 0.2 for focus moves and 0.5
for the scroll (the 00:33 session: 0.24, 0.37 and 0.44). Before, `GameGrid` built a card only in rows
`fe - 1` to `fe + 3` (at most 30 cards here); the window builds one in each of its 7 rows of 6 slots,
so all 41 games have a card, and Slint visits every built item on every frame, also the ones clipped
away (spec 2). At 544bb91, without the copies, it was 3.27 to 3.87 ms for focus moves and 1.95 to
2.41 ms for the scroll (`smallafter-1` to `-4`, 2026-11-27 23:54 to 2026-11-28 00:06): the copies
took about 0.8 ms of it back on focus moves. Settled RSS 396 and 382 MB before, 378 and 406 after.

### Margin 1 against 2 (D-2)

The session of 00:33 to 00:49 (runs 11 and 12, `kit/finalrun.sh`, `kit/finalrun.log`): the themes
of 4a92b16 (`themes-final/`) against the same with the margin argument of the eight
`NavMath.window-rows` and `NavMath.window-first` calls set to 1 (`themes-m1/`,
`R = ceil(L / p) + 2`). The landing rule that came after changes only how a far move animates, not
what is built:

| Case | 5000 games, margin 2 (after) | Margin 1 (runs) | 41 games, margin 2 (after) | Margin 1 (runs) |
|---|---|---|---|---|
| `home_rest` | 0.78 | 0.81 (0.76, 0.87) | 0.84 | 0.85 (0.85, 0.85) |
| `library_rest` | 1.47 | 1.32 (1.36, 1.28) | 1.65 | 1.57 (1.53, 1.61) |
| `focus_moves` | 2.42 | 2.25 (2.23, 2.28) | 2.74 | 2.55 (2.53, 2.58) |
| `scroll` | 3.17 | 2.92 (2.95, 2.89) | 1.80 | 1.56 (1.55, 1.58) |
| `tab_switch` | 8.24 (47.5 fps) | 7.50 (7.53, 7.46; 51.8 fps) | 2.05 | 2.10 (2.02, 2.19) |

A margin of 1 is 0.15 to 0.25 ms per frame cheaper at rest and in motion, 0.74 ms on tab switches at
5000 games, and takes back about half of the small library's extra cost in motion (a third at
rest). The window follows the strip where it is now, so a slide re-binds one row whatever the
margin; the margin only decides how many rows are built ahead. All nine windowed tests pass with
margin 1 (`m1test.sh`: the edit applied in the worktree, the tests run, the edit reverted;
`m1test.log`). The spec's 2 is kept (D-2); question Q-g3.

### Items: `items-per-game` on base (1920x1080)

Through this branch's `lco-theme conformance` (it has the check) on a601d75's base and on this
branch's base (`conf-ab.log` in the scratch folder); after, from `theme_items_bounded` (printed
again on 0bf3d68, `suite2-items-counts.log`):

| Place | Before, 200 games | Before, 2000 games | After, 200 | After, 2000 |
|---|---|---|---|---|
| home | passes | passes | 1273 | 1273 |
| library | 2481 | 6081 | 3191 | 3191 |
| library (grouped by runner) | 4542 | 9942 | 5396 | 5396 |
| hidden | 2416 | 6016 | 3126 | 3126 |
| search | 2413 | 6013 | 3123 | 3123 |

With 200 games the window builds more items than before (3191 against 2481 on the Library): before,
`GameGrid` built a `Rectangle` and a `TouchArea` per game but a `Card` only in rows `fe - 1` to
`fe + 3`; the window builds a card in every slot of `R` rows (the two margin rows on each side of
D-2). Before, the Library grew by 2 items per game (2081 + 2n), so from about 560 games on (base,
1920x1080) the window builds fewer; with a small library see the frame numbers above. The four
probe looks and `_test-widgets` build the same count at 200 and 2000 games on every place
(`theme_items_bounded` prints them: for example `_probe-handheld` library 1205, grouped 2270,
search 2755).

## cache-rendering-hint (D-11)

Tried on two static parts of base that are on screen in the kit's cases: the hint bar (`ContextBar`,
`themes/base/components/parts.slint`) and the Library's tab bar (`themes/base/screens/library.slint`),
one line each (exact text in Q-g2). Measured with the kit, 5000 games, one binary: the themes of
544bb91 with only those two lines added (`themes-hint/` in the scratch folder, checked against `git
archive 544bb91 themes`) against the branch's themes of 544bb91 (the copies came later, in 051a72f).
Four interleaved pairs, the order alternating, on a quiet machine (`kit/hintpairs.sh`: before each
run it waits until load1 is under 4 and the 10 s CPU pressure under 5 %; load1 1.5 to 4.0 at the
starts), the Library at rest for 15 s (`libidle-long.script`):

| Case | Without: CPU ms per frame (runs 5 to 8) | With the hint | Difference |
|---|---|---|---|
| `library_rest` | 1.55 (1.49, 1.46, 1.51, 1.72) | 1.29 (1.29, 1.26, 1.36, 1.25) | -0.26 |
| `scroll` | 4.27 (4.33, 4.25, 4.27, 4.22) | 4.12 (4.05, 3.98, 3.98, 4.47) | -0.15 |
| `focus_moves` | 2.81 (2.75, 2.82, 2.82, 2.84) | 2.66 (2.57, 2.59, 2.59, 2.89) | -0.15 |
| `home_rest` | 0.83 (0.87, 0.82, 0.82, 0.79) | 0.74 (0.68, 0.68, 0.68, 0.90) | -0.09 |
| `tab_switch` | 8.14 (8.22, 7.99, 8.06, 8.28) | 8.21 (8.15, 7.78, 8.07, 8.82) | +0.07 |

A first session (`kit/hintrun.sh`, hint runs 1 and 2 against runs 3 and 4 without) ran on a busy
machine (load1 up to 6.3) and is not used. The gain passes the bound of D-11 on `library_rest` and
on `scroll`. But the cached layer changes the picture. Slint draws a cached layer at its origin
rounded to whole pixels (`render_and_blend_layer` and `pixel_align_origin_auto_restore` in
`i-slint-renderer-skia` 1.19.0 `itemrenderer.rs`), and base's hint bar starts at y = 1324.44 px at
2560x1440 (`Tk.bar-top` = 1440 - 81 - 1.2 * 28.8), so the bar moves up by 0.44 px: `home-3` rendered
with the hint differs from its golden in 9513 pixels, all in the bar and its shadow (y 1324 to 1405),
5277 of them by at most 4 of 255 and 1358 by more than 64 (the edges of the bar, of the buttons'
rings and boxes, and the glyphs). Side by side the two bars look the same
(`golden-hint/home-3-bar-left.png` in the scratch folder: the golden above, the hint below). Only
`home-3` was rendered with the hint; the bar is on every route but the splash, so the other goldens
would differ the same way (not rendered). This part keeps the goldens at 0 px and does not re-bless
them, so the hint is not set: question Q-g2.

## Goldens

No difference: every golden is unchanged at 0 px on the branch head 0bf3d68 (`make JOBS=3
theme-check golden golden-api golden-real e2e-library e2e-phase4`, `suite2-make.log` in the scratch
folder): `make golden` passes its self-tests, renders the 53 scenarios twice (`53 scenarios and
goldens agree`, each `0 px differ`) and the states of every theme (116 `PASS golden:<state>
<theme>` lines); `make golden-api` `26 scenarios and goldens agree`; `make golden-real` `15
scenarios and goldens agree` and `7 real states`. Nothing was re-blessed (`tests/golden/` and
`UPDATED.txt` untouched). The only rendering that differed was the `cache-rendering-hint` trial
above, which is not set.

## Paint order

The slots are reused in any order once the window slid: slot 0 may show row 8 while slots 1 to 7 show
rows 1 to 7. Slint paints siblings in tree order unless they have a `z`, so without it a lifted card
and its shadow (base), a grown focused tile (`VGrid`, `HRow`) or a badge slot would overlap its
neighbours the other way round from before, and the testing crate's search, which visits items back to
front as the renderer paints them (`ItemRc::visit_descendants`, `TraversalOrder::BackToFront` in
i-slint-core 1.19 `item_tree.rs`), would find tiles out of game order. Every slot has `z: <its game
index>`; Slint 1.19 orders a repeater's instances by a non-constant `z` one by one
(`mark_per_instance_z` in i-slint-compiler `passes/z_order.rs`, `visit_item_tree_z_sorted` at run
time, used by the interpreter). `check_drawn` in `windowed.rs` asserts that the drawn tiles come out
of the search in game order, at every step of the 500-game walks of `theme_window_slots_keep_games`
(mid-glide and at rest); it fails without the `z` of each widget (table below). The e2e script word
`pointer tile N` (`crates/lco-ui/src/drawn.rs`, `nth_centre`) counts drawn tiles of the same name in
that search order, so it keeps picking the n-th game of that name: `drawn.rs` needs no change.

## Reuse

- **Slint 1.19.0** (GPL-3.0, pinned): the `ListView` path of `i-slint-core` `repeater.rs`
  (`ensure_updated_listview`, rows for the viewport only) is the idea, as design only; `ListView`
  itself is not used (D-1). Slint issue 12481 (rows over a custom model for big grids) is the same
  idea. `slint::private_unstable_api` (item tree, sub-trees, accessible label) is read by
  `items.rs`; per-instance `z` (above) keeps the paint order. Checked in the source: `Math.mod` in
  1.19 is Euclidean at run time (`Math.mod(-3, 5)` is 2, measured; `rem_euclid` in `i-slint-compiler`
  `const_propagation.rs`), so the outer `Math.mod` of the spec's rule changes nothing in 1.19; it is
  kept as written (a later Slint that keeps the sign needs it).
- **Slint 1.19.0's property system**, read for the copy on change: `mark_dependencies_dirty` and
  `Property::set` in `i-slint-core` `properties.rs` (every dependent binding is marked dirty without
  a value comparison; a set to the same value marks nothing), and the change tracker
  (`properties/change_tracker.rs`, `ChangeTracker::run_change_handlers_once`, called from
  `ensure_tree_instantiated` in `window.rs` before a frame is drawn). Slint's own `changed` handler
  is the copy; no new code in Slint. For the landing rule: `AnimatedBindingCallable::evaluate` in
  `properties/properties_animations.rs` (a glide reads its duration once, when it starts) and the
  change tracker's queue order (`DependencyListHead::append` in `properties.rs` puts a handler in
  front, so the last one marked runs first).
- **Slint 1.19.0's Skia renderer**, read for D-11: `render_and_blend_layer` and
  `pixel_align_origin_auto_restore` in `i-slint-renderer-skia` `itemrenderer.rs` (a cached layer is
  drawn at its origin rounded to whole pixels).
- **Our own code:** `NavMath` (`row-of`, `row-count`, `clamp-index`, `visible-count`) for the
  window helpers; the inline compile and mock-time pattern of `crates/lco-ui/src/api/theme_fix_tests.rs`
  and `crates/lco-themes/tests/theme_base.rs` for `windowed.rs`; `MockApp` and `ApiSchema` for the
  check; the speed-check kit of `~/Dev/sandbox/lco-perf-2026-11-26` (copied into the scratch,
  never edited) for the frame numbers.

## Tests, and how each failed first

All in `crates/lco-themes/tests/windowed.rs` but the last two rows. "Reverted" is the hunk put back to
a601d75 or broken on purpose (`~/Dev/sandbox/lco-phases/pperf-grids/mut.py`, run by
`mutrun.sh`, each run reverted with `git checkout`), then the test run; the logs are `mut-<name>.log`
there. All 28 were run on 2ac4ccf (`mutfinal.sh`, `mutfinal.log`, 2026-11-28 00:50 to 00:57) and the
six that change `grid.slint` again on 0bf3d68 (`mutgg.sh`, `mutgg.log`), each with the result below;
the worktree was clean after each batch.

| Test | Hunk reverted (mutation) | How it failed |
|---|---|---|
| `theme_items_bounded` | `grid.slint` back to a601d75 (`grid-old`) | `base: library builds 2481 items with 200 games and 6081 with 2000` |
| `theme_items_bounded` | `widgets-lists.slint` back to a601d75 (`lists-old`) | `_probe-handheld: library builds 1470 items with 200 games and 5070 with 2000` |
| `theme_items_check_flags_per_game` | `items.rs` without the sub-tree recursion (`items-no-subtrees`) | the per-game theme was not flagged (every place 1 item) |
| `theme_items_check_flags_per_game` | `run_inner` not calling the check (`&& false`, `conf-not-wired`) | `conformance::run` reported no failure (`[]`) |
| `theme_items_check_flags_per_game` | the guide's example with `for k in root.games.length` (`guide-per-game`) | `the guide's GameList builds a window`: library 5804 items with 200 games, 58004 with 2000 |
| `theme_window_slots_keep_games` | `grid.slint` back to a601d75 (`grid-old`) | `GameGrid down step 1: 20 tiles built, 16 at the start` |
| `theme_window_slots_keep_games` | `window-row` with one sign-keeping remainder (`trunc-mod`) | `GameGrid down step 5, gliding: the focused game 24 is not drawn` |
| `theme_window_slots_keep_games` | `GameGrid` `wfirst: 0` (`gg-wfirst-zero`) | `GameGrid down step 5, gliding: the focused game 24 is not drawn` |
| `theme_window_slots_keep_games` | `HRow` `wfirst: 0` (`hrow-wfirst-zero`) | `HRow down step 9, gliding: the focused game 10 is not drawn` |
| `theme_window_slots_keep_games` | `VGrid` `wfirst: 0` (`vgrid-wfirst-zero`) | `VGrid down step 5, gliding: the focused game 24 is not drawn` |
| `theme_window_slots_keep_games` | `GroupedRows` `cfirst: 0` (`cfirst-zero`) | `Grouped down step 13, gliding: the focused game 14 is not drawn` |
| `theme_window_slots_keep_games` | `GameGrid`'s slot without its `z` (`gg-no-z`) | `GameGrid down step 5, gliding: tiles painted out of game order: [24, 25, 26, 27, 16, ...]` |
| `theme_window_slots_keep_games` | `HRow`'s slot without its `z` (`hrow-no-z`) | `HRow down step 5, gliding: tiles painted out of game order: [10, 4, 5, ...]` |
| `theme_window_slots_keep_games` | `VGrid`'s slot without its `z` (`vgrid-no-z`) | `VGrid down step 4, gliding: tiles painted out of game order: [24, 25, 26, 27, 16, ...]` |
| `theme_window_slots_keep_games` | `GroupedRows`' slot without its `z` (`gr-no-z`) | `Grouped down step 8, gliding: tiles painted out of game order: [14, 4, 5, ...]` |
| `theme_window_glide_reads_few_rows` | `GameGrid`'s `r` bound to `r-now`, no copy (`gg-r-bound`) | `GameGrid step 0: one step read a game 360 times over 12 moving frames (a row is 4 games, at most 9 reads)` |
| `theme_window_glide_reads_few_rows` | `VGrid`'s `r` bound to `r-now` (`vgrid-r-bound`) | `VGrid step 0: one step read a game 360 times over 12 moving frames` |
| `theme_window_glide_reads_few_rows` | `HRow`'s `i` bound to `i-now` (`hrow-i-bound`) | `HRow step 0: one step read a game 160 times over 5 moving frames (a row is 1 games, at most 3 reads)` |
| `theme_window_glide_reads_few_rows` | `GroupedRows`' `k` bound to `k-now` (`gr-k-bound`) | `Grouped step 0: one step read a game 16 times` |
| `theme_window_glide_reads_few_rows` | the name line reading `sc.games[root.ci]` in its four bindings instead of `nlr.fg` (`gr-fg-off`) | `Grouped step 0: one step read a game 5 times` |
| `theme_window_pointer_targets_game` | `GameGrid` handlers on the slot number `k` (`pointer-gg`) | `GameGrid: hover on game 1196` |
| `theme_window_pointer_targets_game` | `VGrid` handlers on `k` (`pointer-vg`) | `VGrid: hover on game 1201` |
| `theme_window_pointer_targets_game` | `GroupedRows` handlers on `sc.games[c]` (`pointer-gr`) | `Grouped: hover on game 296` |
| `theme_window_edges` | `GameGrid` `real: true` (`real-true`) | a slot past the end drew an empty game (`GameGrid: odd label Tile: `) |
| `theme_window_edges` | `window-row` with one sign-keeping remainder (`trunc-mod`) | `GameGrid n=25 with the focus set past the end: the focused game 24 is not built` |
| `theme_grouped_restore_far` | `restore()` without `snapping` (`no-snap-restore`) | `one step draws the tile`: only sections 0 to 2 drawn |
| `theme_grouped_restore_far` | `want-found` without the key test (`stale-accepted`) | `stale indices do not move the focus` |
| `theme_grouped_restore_far` | `want-found: false && ...` (`want-found-false`) | `one step puts the focus on (17, 250)` |
| `theme_grouped_restore_far` | no `to-named` (`no-fallback`) | `-1 falls back to the section named` |
| `theme_grouped_far_sections_unbuilt` | `if true` instead of `if secr.near` (`near-true`) | `at the top: section 7 is far from the visible 0..2 but built (header true, tiles true)` |
| `the_item_walk_counts_what_a_clip_hides` | `items.rs` without the sub-tree recursion (`items-no-subtrees`) | `every built row, clipped or not` |
| `the_base_grid_rows_really_glide_one_row_and_really_jump_more_than_one` (lco-ui `theme_fix_tests.rs`) | `GameGrid`'s strip duration from `snapping` alone (`lands-off`; also the state of 2ac4ccf) | `a jump of several rows lands at once: 71.28 -> -544.28 -> -2061.72` |
| the same | `go()` without its own `snapping` (`go-no-snap`) | `the step after a jump glides: -2061.72 -> -2488.32 -> -2488.32` |

The last two are run by `mutgrid.sh` (`mutgrid.log`) on 0bf3d68.

What the tests do:

- `theme_items_bounded`: `items_per_game` on base, the four probe looks (through `analyze`) and
  `_test-widgets` (its entry file, it has no manifest); no place may grow by more than 64 items.
- `theme_items_check_flags_per_game`: a theme with `for g in Library.games : Rectangle { }` is flagged
  with the exact message; the same screen with `VGrid` and the guide's example pass;
  `conformance::run` on the fixture base of `tests/common` reports it as a failure, and not with
  `items_per_game: false`.
- `theme_window_slots_keep_games`: each widget with 500 games in a 1280x720 window, walked first to
  last and back one row per step; mid-glide (40 ms in) and at rest (every fourth step, a check walks
  every element) every drawn `Tile: Game NNNN` is placed by its own index relative to the others, the
  drawn tiles come in game order (paint order) and the focused game is drawn; one step re-binds at
  most one row of slots (slots identified by their sub-tree); never more tiles than at the start;
  fewer than 80 built.
- `theme_window_pointer_targets_game`: `GameGrid`, `VGrid` and `GroupedRows` with 2000 games, 300 rows
  (or 300 games) in; a hover, a click and a right-click on tiles that are wholly drawn report the
  game drawn there (game indices around 1200 and 300, far from any slot number). `HRow` has no
  pointer area.
- `theme_window_edges`: 0, 1, `cols - 1` and `cols * R + 1` games; the first and the last game (End,
  or Right steps in the grouped row where End moves to the next header), a focus set past the end
  (clamped as `NavMath.clamp-index` does), 3 columns instead of 4 for the grids, and Home; no slot
  shows a game past the end, the focused game is built, drawn games sit at their places.
- `theme_grouped_restore_far`: 20 sections, 5000 games (250 each, 260 in section 17, 240 in section
  19); the inputs (17, 250) focus and draw `Game 17-250` and its header after one 16 ms step; stale
  indices (3, 10) with the key of game 20 of section 5 do not move the focus; -1 goes to the section
  named (onto `want-key` when built, else its first game); then the indices find a game in it.
- `theme_grouped_far_sections_unbuilt`: the same 20 sections at the top, the middle and the end; no
  section more than `ceil(720 / section height) + 1` sections from the drawn ones has a header or
  tile item; every drawn section has its header; fewer than 200 tiles built.
- `theme_window_glide_reads_few_rows`: each widget with 500 games behind a model that counts its
  `row_data` calls; 20 steps in, then 6 steps of 20 frames of 16 ms, every built item walked on
  each frame as the renderer walks it (`items::labels`). One step may read at most `2 * cols + 1`
  games (the row that enters, at most twice, and the focused game once more), and the grids and
  `HRow` must have glided (a neighbour of the focused tile moved over more than one frame).
- `the_item_walk_counts_what_a_clip_hides`: 100 rows in a 100 px clip: the walk sees 100, the search
  API fewer than 10; dropping 90 rows drops 90 items.

The whole `windowed.rs` run takes about 75 s in a debug build (3.4 GB peak RSS: the 5000-game grouped
rigs and the 2000-game conformance instances run in parallel test threads).

## Defaults chosen

- **D-1, D-2 of the spec:** a slot window in the widgets' own code, not `ListView`; 2 margin rows (or
  columns) on each side; a grouped section is built while it is within one viewport of the visible
  area where the view is now (the animated offset, as the spec says), not where its glide ends.
- **`L` is the widget's own size:** `GameGrid` and `VGrid` take their height, `HRow` its whole width
  (its side padding included, so one slot more than the tiles in view at most), a grouped section its
  width.
- **`GameGrid` draws a card in every slot that shows a game.** Before, the per-game rectangles were
  all built and a card only in rows `fe - 1` to `fe + 3`; the slot window replaces that rule (its
  margin rows lie outside the grid's clip at rest). See the item counts above for what that costs
  with a small library.
- **`HRow`'s PageUp and PageDown** step `visible-count - 1` tiles, the number `span - 7` gave before
  (`span` is gone).
- **`GroupedRows` lands at once on a far restore:** a restore that moves the focus more than one section
  sets `snapping` (no glide), as the grids jump more than a row; any key, click or hover clears it.
  This is new for the grouped view: its far sections are not built, so a glide would slide empty
  sections past (question Q-g1 below).
- **`GroupedRows`' fallback:** with -1 indices the section named `want-section` takes the focus on its
  first game, and a built tile with `want-key` in it then takes it (the old per-tile `wanted` rule,
  now only inside the built slots and only with -1 indices); with indices, `want-found` checks that
  the game at (index, index) has `want-key`, so stale indices are ignored.
- **`items-per-game`** runs at the first conformance size (1920x1080) only, on Home, the Library, the
  grouped Library (4 sections), Hidden games and Search; Home's recent row stays at the app's 10
  games and the favourites get the whole library; a global the theme does not export is skipped (it
  is not read).
- **The item walk** reads Slint's item tree (`slint::private_unstable_api`, Slint pinned at =1.19.0),
  not the testing crate's search, which skips clipped items.
- **`Math.mod(Math.mod(a, b) + b, b)`** as the spec writes it, although 1.19's `Math.mod` is already
  Euclidean.
- **No `cache-rendering-hint`** (D-11): the gain passes the bound, but the cached hint bar moves by
  0.44 px and changes the goldens (see above); question Q-g2.
- **A far move lands at once whoever reads the strip first** (base's `GameGrid`, `lands`), judged
  from `fe`, the stored `fr` and the column count; not from the list's length, because the app
  changes the rows of the same model (`ApiHost::set_keyed_list`) and no handler sees that. A grid
  given another model object one row away may glide that row when the slots' handlers run before
  `changed games`; base binds one model per grid (`Library.games`, `Search.results`), so the app
  does not do this.
- **Margin 2 (D-2), as the spec says.** Margin 1 is cheaper ("Margin 1 against 2" above), and since
  the window follows the glide, D-2's reason for 2 (fewer re-binds on a fast scroll) does not apply
  here; an agreed default stays until you answer question Q-g3.

## Open items

- **`lco-theme conformance <probe look> --bundled`** (the suite of spec 8.2) fails on all four probe
  looks with 23 lines `bundled theme: screens/<id>.slint is missing (it would come from a parent)`,
  before this part as after it (a601d75's checker on a601d75's themes gives the same lines,
  `baseline.log`): the probe looks take those screens from base, and `--bundled` requires every
  screen in the theme's own folder. Without `--bundled` all four pass, `items-per-game` included. The
  gate's `theme-check` runs `--bundled` on base only. The integrator should run the probe looks
  without `--bundled` (or the spec's suite line changes).
- **`docs/themes/api-reference.md` is out of date on this branch:** its widget-library section is
  generated from `themes/lco/widgets-*.slint` (this part's files), so
  `api::contract_tests::the_api_reference_doc_is_the_one_made_from_api_slint` fails here until the doc
  is regenerated. The doc belongs to part views; exact text below.
- **The binding text of spec 3.3** (base's `libview.slint`, the four probe looks' `library.slint`) is
  not applied here: the members `Library.selected-section-index` and `selected-in-section` exist only
  after the views merge. Until the integrator applies it, base's and the probes' grouped views find a
  far selection by section only (D-4); `theme_grouped_restore_far` shows the widget side works.
- **The frame numbers are from the nested KWin at 60 Hz** (the kit's run A); the real 240 Hz check
  stays live test T-1. The scroll (3.25 ms) fits a 240 Hz frame but misses its 2.5 ms aim, and the
  tab switch (8.16 ms) fits neither (part views).
- **A small library costs a little more than before** (41 games, two sessions: 0.2 to 0.3 ms per
  frame more at rest, 0.2 to 0.4 for focus moves, about 0.5 for the scroll; still 60 fps; see the
  41-game table). Margin 1 (Q-g3) takes back about half of it in motion.
- **The hint bar and the tab bar are not cached** although the gain passes D-11's bound, because the
  goldens would change: Q-g2.
- **Two lco-ui `api::` tests fail on this branch, both in files of part views:**
  `the_api_reference_doc_is_the_one_made_from_api_slint` (the generated `api-reference.md` lists
  this part's widget files) and `a_hundred_swaps_keep_one_live_instance_and_ignore_the_old_one`
  (one more owner of `Library.games` with the copies). Exact text for both below; the integrator
  applies it at the grids merge.

## Exact text for files this part does not own

1. **`docs/themes/api-reference.md` (part views):** regenerate it on the merged tree with
   `python3 scripts/gen-theme-api-doc.py` at the grids merge (and again after the views merge, which
   changes `api.slint`). On this branch the regenerated file differs from a601d75's only in the widget
   library section: the doc comments of `HRow`, `VGrid` and `GroupedRows`, `HRow`'s `snapping`
   comment, `GroupedRows`' `restore` comment, and the new rows `in property <int>
   want-section-index: -1;`, `in property <int> want-in-section: -1;`, `pure function in-reach(y:
   length, h: length) -> bool;`, `function restore-wanted();` and `function to-named(i: int);`. The
   generator writes all of it; nothing is written by hand.
2. **The binding text of spec 3.3** for this part's `themes/base/components/libview.slint` and the four
   `themes/_probe-*/screens/library.slint`, the `api = "1.3"` lines of the five `theme.toml`, and the
   test lines of `theme_base.rs` and `api_merge.rs`: as spec 3.3 writes them, applied by the integrator
   at the views merge. Nothing to add.
3. **`crates/lco-ui/src/drawn.rs` (part bench):** no change (see "Paint order").
4. **`crates/lco-ui/src/api/contract_tests.rs` (part views), the bound of
   `a_hundred_swaps_keep_one_live_instance_and_ignore_the_old_one`:** with the slots' copies a kept
   previous `_test-widgets` instance holds one more owner of `Library.games` once its `changed`
   handlers have run: the test fails here with `swap 2: 4 owners of Library.games`. Measured with a
   debug line (not kept): 2, 3 and 4 owners at swaps 0, 1 and 2, two instances alive at swap 2; with
   `VGrid`'s `changed r-now` taken out the bound of 3 holds again (the themes of 544bb91 pass it, those
   of 051a72f fail it); with the bound at 4 all 100 swaps pass and so do the checks at the end (one
   instance alive, none leaked after the drop). Replace, at the grids merge:

   ```rust
           // host + the current and the kept previous instance, never more
           assert!(
               games_refs <= 3,
   ```

   with:

   ```rust
           // host + the current and the kept previous instance, never more: one owner each, and one
           // more once a kept `_test-widgets` has run its slots' `changed` handlers (perf grids: the
           // slot windows copy their rows on change)
           assert!(
               games_refs <= 4,
   ```

## Final-round questions (for the integrator to add to `docs/final-round.md`)

- **Q-g1 (grouped view, a far return):** back from a game page, after a reload, or when the app moves
  the selection to a game more than one section away, the grouped Library now lands on it at once
  instead of gliding past the sections between (those are no longer built, so a glide would slide
  empty sections past). Default: land at once. Answer only if you want the glide back (it would then
  glide over blank sections).
- **Q-g2 (a cached hint bar and tab bar, D-11):** `cache-rendering-hint: true` on base's hint bar
  and on the Library's tab bar saves 0.26 ms of CPU per frame with the Library at rest and 0.15 ms
  while scrolling or moving the focus (5000 games, 60 Hz), but Slint draws a cached layer on whole
  pixels, so the hint bar moves up by 0.44 px at 2560x1440 and every golden with the bar changes
  (9513 pixels on `home-3`; side by side it looks the same). Default: not set, the goldens stay.
  Answer only if you want it: the integrator then adds the line `    cache-rendering-hint: true;`
  after `    border-radius: 0.75 * u;` in `ContextBar` (`themes/base/components/parts.slint`) and the
  line `        cache-rendering-hint: true;` before `        background: Tk.bg; border-radius:
  Tk.radius-panel;` in `themes/base/screens/library.slint`, and re-blesses the goldens after looking.
- **Q-g3 (margin 1 instead of 2, D-2):** the slot window builds 2 spare rows (or columns) on each
  side of the visible ones, as the spec says. Because the window follows the glide frame by frame, 1
  is enough: the nine windowed tests pass with it, gliding included. It saves 0.15 ms per frame
  with the Library at rest, 0.17 for focus moves, 0.25 for the scroll and 0.74 ms (4 fps) for tab
  switches at 5000 games, and about half of the extra cost of a 41-game library in motion. Default:
  2. Answer only if you want 1: the integrator sets the margin argument `2` to `1` in the eight
  calls `NavMath.window-rows(..., 2)` and `NavMath.window-first(..., 2, ...)`
  (`themes/base/components/grid.slint` 2, `themes/lco/widgets-lists.slint` 4,
  `themes/lco/widgets-organize.slint` 2) and in the guide's "Long lists" (`M` = 1, its two formulas
  and its example), then runs the goldens (not rendered with margin 1 here).

## Suite

On the branch head 0bf3d68, 2026-11-28 01:41 to 02:52 (`suite2.sh`, `suite2.log` and
`suite2-<step>.log` in the scratch folder), each command in the foreground, one after the other:

| Command | Result |
|---|---|
| `nice -n 15 cargo build -j 3 -p lco-themes --bin lco-theme` | ok |
| `target/debug/lco-theme check <theme> --builtin themes --lib themes/lco`, base and the four probe looks | all five ok (base 0 warnings; each probe look 1 warning, `id-mismatch` of its folder name, as at a601d75) |
| `target/debug/lco-theme conformance <theme> --bundled --builtin themes --lib themes/lco` | base: `conformance ok`; each probe look fails with the 23 `bundled theme: screens/<id>.slint is missing` lines it had at a601d75 (open item); without `--bundled` all four `conformance ok`, `items-per-game` included |
| `nice -n 15 cargo test -j 3 -p lco-themes` | 305 passed, 0 failed |
| `nice -n 15 cargo test -j 3 -p lco-ui api::` | 348 passed, 2 failed, 2 ignored: the two tests of part views' files in the open items (exact text below) |
| `make JOBS=3 theme-check golden golden-api golden-real e2e-library e2e-phase4` | exit 0 in 50 min: theme-check ok, goldens at 0 px (above), `LIBRARY E2E PASS`, `phase4: 34 passed, 0 failed` |

`theme_items_bounded` printed the item counts of the table above again (`suite2-items-counts.log`).

## Self-check

- **Task delivered:** all seven points of 8.2: the slot window in the four widgets with
  `GroupedRows`' two inputs and its far sections unbuilt, `items-per-game`, the tests (and one lco-ui
  test grown), `cache-rendering-hint` measured (passes D-11, not set because of the goldens: Q-g2),
  the guide's "Long lists", the goldens at 0 px, the before and after numbers. Open: the probe looks'
  `--bundled`, two lco-ui tests in views' files (exact text), the binding text of 3.3 (views merge).
- **No write to real Lutris or console data:** every app run went through `run-hidden.sh` and
  `isolate.sh` on fixtures with the `.lco-fixture` marker (the kit, the make targets); the tests use
  mock data; outside the harness only `target/debug/lco-theme check` and `conformance` ran, on the
  repo's themes, with `WAYLAND_DISPLAY` and `DISPLAY` unset. No `lutris-console` outside the harness.
- **No file, database or network work on the UI thread:** this part adds no Rust code that runs in
  the app (themes, the checker's `conformance.rs` and `items.rs`, tests); the debug-build e2e runs
  (`e2e-library`, `e2e-phase4`) pass with the `uithread::is_ui` assertions on.
- **No panic on bad input:** `theme_window_edges` (0, 1, `cols - 1` and `cols * R + 1` games, a focus
  past the end), `theme_grouped_restore_far` (stale indices, -1), and the checker's mock cases
  (empty, one game, no art, 5000 games) on base and the probe looks.
- **No made-up value, no key:** every number here is in a named log or run folder in
  `~/Dev/sandbox/lco-phases/pperf-grids/`; no key in code, logs or test output.
- **Every shipped theme draws every screen:** `lco-theme check` and `conformance` pass on base and
  the four probe looks (the probe looks without `--bundled`, as at a601d75); `_test-widgets` through
  `theme_items_bounded` and the lco-ui tests.
- **Focus never lost, B always goes back:** `make e2e-library` (`LIBRARY E2E PASS`) and
  `make e2e-phase4` (34 passed).
- **Each new test failed once with its code reverted:** the table in "Tests": 28 mutations on
  2ac4ccf (the six of `grid.slint` again on 0bf3d68) and two more on 0bf3d68, each failing the test
  named with the message shown.
