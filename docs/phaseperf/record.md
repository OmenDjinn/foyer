> Historical: describes the old Hub host and themes deleted 2026-12-19; copy in ~/Documents/Foyer-shelved-themes-reference

# Phase perf build record

The record of how phase perf is put together: the merges of the four parts (bench, grids, views, covers, in that
order), what each merge brought and checked, what is open, and the numbers that "Done when" 4 of
[the phase perf spec](../phaseperf-spec.md) asks for. Each part's own record is `docs/phaseperf/<part>.md` and comes
with its merge ([bench.md](bench.md) is the first). **Later agents append to it** (a merge section, lines under the
lists) and never rewrite a line another agent wrote. Plain words, short; what was not verified is said.

## Frame-count method

From [bench.md](bench.md) ("Exact text for files this part does not own"), applied at the bench merge:

Frames are counted in the app by the rendering notifier (`AfterRendering`, `ThemeHost::frames_total`), read by the
script words `segment start` and `segment end`; run A sets `SLINT_DEBUG_PERFORMANCE=refresh_full_speed,console` so
Slint redraws on every vsync (its console line is not used); the hidden session presents at 60 Hz.

## Before numbers

The tables of [bench.md](bench.md) ("Before numbers"), copied at the bench merge. They are the frame bench on the
code before any fix of this phase (the bench part's branch); the after numbers come from the integrator after the
last merge.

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

## Open items

Carried from the merges; each part's record has the full text.

- Bench merge, from [bench.md](bench.md) "Open items": O-1 (before any fix `tab_switch` is under D-8's 54 fps on base,
  probe-handheld and probe-flow; the provisional floors are before / 1.5, and the integrator sets 54 from the after
  numbers), O-2 (every Library case of every look is over the 4.17 ms of a 240 Hz frame before the fixes; the bounds
  hold the before state), O-3 (the frame numbers move with the machine's load; the after numbers need a quiet
  machine), O-5 (idle CPU resolves 0.033 % of a core per 30 s segment), O-6 (wgpu's MAPPABLE_PRIMARY_BUFFERS warning
  in every run's log, not looked into), O-7 (not verified by the part: `make bench` with no argument, the full
  `SLOW=1 make check-all`, the live S-26). O-4 is closed by the S-26 text applied at this merge.
- Bench merge, from the bench part's result: spec 8.2's suite runs `lco-theme conformance <probe> --bundled` on the
  probe looks; on the unchanged themes that reports dialog, osk and pause as missing, because the probes take them
  from base. Without `--bundled` all four pass. For the grids merge and the integrator.
- Bench merge: `tests/bench/frame-limits.toml` holds provisional bounds from the before numbers; the integrator
  replaces them by D-8 on the after numbers, sets `tab_switch_fps` to `{ min = 54 }` and drops the PROVISIONAL
  paragraph (bench.md's text for the end, not applied at this merge).
- Grids merge, from [grids.md](grids.md) "Open items": the binding text of spec 3.3 (base's `libview.slint`, the
  four probe looks' `library.slint`, `api = "1.3"`, the test lines) waits for the views merge; until then a grouped
  view of base or a probe look finds a far selection by section only (D-4). After grids alone, on base at 5000 games
  (the part's sandbox kit, run A, 60 Hz), `scroll` (3.25 ms per frame, aim 2.5) and `tab_switch` (8.16 ms at
  49.5 fps, aim 4 ms and 59 fps) miss their aims; what is left includes the UI-thread list work that part views
  moves, and the integrator judges the aims on the merged tree. A 41-game library costs 0.2 to 0.5 ms per frame
  more than before (still 60 fps; Q-59 would take back about half of it in motion). The hint bar and the tab bar are
  not cached (Q-58). The frame numbers come from the nested KWin at 60 Hz; T-1 stays the real 240 Hz check.
- Grids merge: the bench line on `--bundled` above, checked on the merged tree: each probe look fails
  `lco-theme conformance <probe> --bundled` with the same 23 lines `bundled theme: screens/<id>.slint is missing (it
  would come from a parent)` (home to pause; dialog, osk and pause are the last three), as at a601d75; without
  `--bundled` all four pass, `items-per-game` included. The gate's `theme-check` runs `--bundled` on base only, and
  base passes. For the integrator: run the probe looks without `--bundled`, or change the suite line of spec 8.2.
- Grids merge: `docs/themes/api-reference.md` is regenerated again at the views merge, which changes `api.slint`
  (`the_api_reference_doc_is_the_one_made_from_api_slint` fails until then). The swap test's bound is 4 since
  7d318fd; the views branch at 1c2f599 still has 3 there and does not change the test, so the views merge keeps 4
  and runs the test with views' lazy rows.
- Views merge, from [views.md](views.md) section 6, items 1 to 6 as they are: (1) in `bench_ui_slice_5000`,
  `open_library` misses its 4 ms (p95 34.876 ms on the part's branch; its longest step is `Hub::set_library`'s
  identity work on the UI thread, phase 4 code, which the bench's 22 empty-then-full cycles make longer; views.md gives
  the fix it proposes), so `make bench` fails that case until it is fixed; (2) a library reload with a changed game
  runs the same `set_library` work on the UI thread, and no case measures it; (3) `request_identity` calls
  `std::fs::canonicalize` on the UI thread at every library load; (4) the slice numbers were taken with base's
  per-game grid, where a model reset cost 23 to 41 ms in the push; grids' slot window is in the tree now, and the
  numbers were not taken again at this merge; (5) `selection_change` is 3.301 ms, the spec aims under 1 ms, not
  traced; (6) `apply_filter_result` (3.822 ms) and `hide_one_game` (3.919 ms) pass within 0.2 ms of the 4 ms limit.
- Views merge, closed: views' item 7 (on the merged tree `tests/lint/ids.py --list bench --step bench` names
  `bench_ui_slice_5000`, because views.md is in the tree, so `make bench ARGS=bench_ui_slice_5000` finds it; not run
  here) and item 8 (section 9 applied; `make check` passes); the two grids lines above on the binding text of spec 3.3
  (applied, with a test) and on `api-reference.md` (the generator's `--check` passes on the merged tree; nothing to
  write). The swap test still needs its bound of 4 with views' lazy rows: with 3 it fails `swap 2: 4 owners of
  Library.games` (`swap-bound3.log` in the merge's scratch), as on the grids branch.
- Views merge: spec 8.3's suite names `make JOBS=3 api-doc`, which is no make rule: `api-doc` is a step of
  `tests/check-all.sh` (`python3 scripts/gen-theme-api-doc.py --check`), and `make check` runs the same command (it
  passes). For the integrator: change the suite line or add the rule.
- Views merge, for the integrator: the 6a migration text of spec 3.3 ("For phase 6a") is not written yet. views.md
  section 9 adds that 6a, which makes the API 1.4, then tests a `1.5` theme in `api_version_rules`.
- Covers merge, from [covers.md](covers.md) "Open items", 1 to 4 as they are: (1) the GPU driver's memory
  (`/dev/nvidiactl` 22 MB at Home and 46 MB after a scroll; the NVIDIA libraries 80 to 100 MB of file pages) and
  Mesa's `libLLVM` and `libgallium` (about 28 MB of file pages, loaded by the EGL vendor probing) are outside the
  console's code; (2) on the part's branch the hub's `COVER_CAP` = 400 kept about 146 MB of decoded covers after a
  full scroll, until views' art store landed; (3) a trim holds each arena's lock for up to 1.9 ms (the first one; later
  ones 0.2 to 0.7 ms), about 15 times per full scroll, so a UI-thread allocation can wait that long: the frame bench
  should look for a missed frame at a trim, and the fallback is to trim only after the focus rests; (4) not verified:
  non-glibc builds (no trim there, by design) and the numbers on the merged tree.
- Covers merge, item 2 on the merged tree: `COVER_CAP` is gone; views' art store holds the covers (`art.rs`:
  `ART_BUDGET_BYTES` = 96 MiB beyond the keep set, `HERO_CAP` = 6). On the part's branch the aim of spec 1 (after a
  full scroll at most settled + 150 MB) was missed by 64 MB: settled + 214 MB of anonymous memory, +83 MB for opening
  the Library and +131 MB from the scroll, nearly all covers. Grids' slot window and views' lazy rows and art store
  address both; what they save is the integrator's run (next line), not measured at this merge.
- Covers merge, for the integrator (spec 8.4 (4)): the merged-tree run is
  `tests/bench/mem-probe.sh --fixture ~/Dev/sandbox/lco-phases/pperf-covers/fx5000 --label merged`, compared
  with `python3 -I tests/bench/mem/report.py target/bench/mem/merged ~/Dev/sandbox/lco-phases/pperf-covers/runs/after-1`.
  Compare the anon+sw column, not RSS (zram swaps idle pages). The part's after runs gave 269/351/482/482 and
  267/351/481/481 MB (settled, library, scrolled, idle60), its before runs 285/404/545/545 and 285/404/549/547. A run
  takes about 3.5 minutes. `--downs 760` assumes base's 6 columns at 2560x1440 (747 rows); a scroll that falls short
  fails the end-of-list check (`FAIL expect selection-same`): raise `--downs` then. Since a251939 the probe brings
  `target/bench/release/lutris-console` up to date at every run; before, it built that binary only when missing, and
  this worktree holds the bench part's build of 2026-11-27 21:02 there, so the run above would have measured it.
- Covers merge, two findings for views without exact text (covers.md "Exact text for other parts' files"): every
  focus move asks the loader for the selected game's hero (760 hero jobs in a full scroll, of which the hub kept 6;
  on the merged tree through `rebuild_selected`, `want_selected_art` and `art_arrived`): asking once the focus rests
  (about 150 ms) would save worker time and churn, not memory held. The generated placeholder tiles cost a fixed
  28.1 MiB (192 variants of 160x240, `api/media.rs`); smaller ones would change the pictures of art-less games
  (goldens), so not in this phase.
- Gate: its open items G-o1 to G-o9 (the missed CPU aims among them) are under "Open items of the gate" in the gate's
  section at the end; the items above that it closed are listed there too.

## Merges

### Merge 1: bench (the phase lead, label pperf-merge-bench, 2026-11-28)

**Merge.** `git merge --no-ff phaseperf-bench` (head d0bc453) into `phaseperf` at a601d75 gave merge commit d67d9a9.
The part was cut from a601d75 and `phaseperf` had not moved, so there were no conflicts, and the merged tree is the
part's tree at d0bc453: 27 files, +2776 -138 (the frame bench with its scripts, report checker and bounds, the script
words in `e2e.rs` and `FrameClock` in `host.rs`, `make_covers.py` and `build_fixture.py --covers`, the perf ids in the
lint and gate tools, `scripts/live-frames.sh` with its self-test, and [bench.md](bench.md)). `Cargo.lock` is unchanged
by `cargo check --workspace --all-targets` (no `Cargo.toml` changed).

**Exact text applied**, from bench.md's "Exact text for files this part does not own":

- 1e7b8ed: the two middle cells of the S-26 row of [../final-round.md](../final-round.md) (about a minute instead of
  about 3 minutes, `--output DP-2`, run from `.worktrees/installed`, the longest gap in the table). This closes the
  part's O-4. The row's time (10 min) and the sitting totals are unchanged.
- This record: the frame-count method and the before numbers (the two sections above).
- Not applied: the part's text for `tests/bench/frame-limits.toml`. It is for the integrator after the last merge
  (bounds from the after numbers).

No other part sent text for this merge. Grids sent none for `drawn.rs` (spec 8.1 item 7); if it sends one, it is
applied at the grids merge. Covers' record says it has no exact text.

**Golden pictures.** None re-blessed. No theme and no picture changed at this merge; the golden steps are not part of
`make check` and were not rendered here.

**Check.** JOBS=6, with `WAYLAND_DISPLAY` and `DISPLAY` unset. The logs are in
`~/Dev/sandbox/lco-phases/pperf-merge-bench/` (`check1.log`, `lint1.log`).

| Command | Result |
|---|---|
| `make JOBS=6 check` at d67d9a9 with the S-26 edit (00:01 to 00:19) | exit 0 in 17 min 34 s. The doc scripts and their self-tests ok; `cargo fmt --check` ok; both clippy runs (plain, and `-p lco-ui --features e2e`, `--all-targets -D warnings`) ok; `cargo test` with `LCO_REQUIRE_SANDBOX=1`: 73 test binaries, 2271 passed, 0 failed, 21 ignored. The part's new tests are among them: `script_segment_report`, `script_key_gap`, `script_first_frame_reported`, `fixture_covers_built` and `frame_clock_keeps_the_first_frame_and_the_longest_gap_since_the_mark` |
| `make JOBS=6 lint` (00:19 to 00:21) | LINT PASS (18 scripts, 40 PASS lines), with `bench_frame_selftest_bounds`, `bench_frame_selftest_selfwatch`, `bench_frame_selftest_busy`, `ids-perf-table-self-test` and `lint_test_ids` |
| `python3 scripts/check-docs.py --strict` with this record | ok |

The merge broke nothing, so there is no fix commit. Not run here: `make bench` (the part ran
`make bench ARGS=bench_frame_base` and `frame-bench.sh --looks` green on this tree's code, see bench.md "Suite"),
`make check-slow`, the e2e and golden steps, `SLOW=1 make check-all` (the integrator's, after the last merge), and the
live S-26 (yours). The grids agent's A/B frame runs share the GPU, so no frame numbers were taken at this merge.

**Open items carried:** the "Bench merge" lines under "Open items" above. For the final round: the new S-26 text;
this merge adds no question and no live test.

**User data.** The listings of the four lutris-console user folders before the check (00:01) and at the end of this
merge (00:22) are the same (`user-data-start.txt`, `user-data-end.txt` in the scratch folder, 151 entries each).
`~/.local/share/lutris/pga.db` kept its size and mtime (135168, 1795710700), `~/.local/bin/lutris-console` and
`~/.local/bin/lco-theme` theirs (60941304 and 45839224 bytes, mtime 1795794403), and `~/.config/lutris` does not
exist. No app binary was run by hand; the check and the lint ran with no display in their environment, so no window
could open on the desktop. Nothing was installed.

**Clean-up.** Before the check, the part's cargo build folders were moved into this worktree's target: `target/debug`
(45 GB), `target/release` (2.4 GB) and `target/bench/release` (2.5 GB). This was a rename on the same disk; nothing
was copied. So the check reused the part's builds of the dependencies instead of a cold build, which would also have
downloaded the Skia binaries again (`skia-bindings` fetches them on a cold build). After the check, the part's
worktree `.worktrees/pperf-bench` (clean at d0bc453) was removed with the rest of its target (fixtures, frame run
folders and logs: 317 MB with the worktree). The branch `phaseperf-bench` is kept, and so is the part's scratch with
the before reports, `~/Dev/sandbox/lco-phases/pperf-bench/`. This worktree's target is 67 GB after the check.

### Merge 2: grids (the phase lead, label pperf-merge-grids, 2026-11-28)

**Merge.** `git merge --no-ff phaseperf-grids` (head 108ba77) into `phaseperf` at b03df17 gave merge commit b84da98.
The part was cut from a601d75 and the two sides change no file in common (the bench merge's 29 files, grids' 11),
so there were no conflicts. The merge brings 11 files, +2378 -131: the slot window in base's `GameGrid` and in
`HRow`, `VGrid` and `GroupedRows` with three `NavMath` helpers, `items-per-game` in `conformance.rs` with the item
walk `items.rs`, the windowed tests in `crates/lco-themes/tests/windowed.rs`, one grown test in `theme_fix_tests.rs`,
the guide's "Long lists", and [grids.md](grids.md). The merged `themes/` folder is the part's at 0bf3d68 (the bench
merge changed no theme). `Cargo.lock` is unchanged by `cargo check --workspace --all-targets` (no `Cargo.toml`
changed).

**Exact text applied**, from grids.md's "Exact text for files this part does not own" and its questions:

- 2f4ff60, item 1: `docs/themes/api-reference.md` regenerated with `python3 scripts/gen-theme-api-doc.py` (its
  `--check` failed before). The diff is the one grids.md names, all in the widget library: the doc comments of
  `HRow`, `VGrid` and `GroupedRows`, the notes of `HRow`'s `snapping` and `GroupedRows`' `restore`, and the rows
  `want-section-index`, `want-in-section`, `in-reach`, `restore-wanted` and `to-named` (10 lines in, 5 out).
- 7d318fd, item 4: in `crates/lco-ui/src/api/contract_tests.rs` the bound of
  `a_hundred_swaps_keep_one_live_instance_and_ignore_the_old_one` goes from 3 to 4, with the new comment. On the
  merged tree, with the bound put back to 3 once, the test fails with `swap 2: 4 owners of Library.games`
  (`swap-bound3.log`), as grids.md says; the file was restored at once. The leak checks at the test's end are
  unchanged and pass.
- e3f658b: the part's three questions in [../final-round.md](../final-round.md) section 1, each with the part's
  default: Q-57 (grids' Q-g1, a far return in the grouped view lands at once), Q-58 (Q-g2, `cache-rendering-hint` on
  the hint bar and the tab bar, not set) and Q-59 (Q-g3, a margin of 1 instead of 2, not set).
- Not applied here: item 2 (the binding text of spec 3.3, for the views merge) and item 3 (`drawn.rs`: no change, see
  grids.md "Paint order").

**Fix commit.** 6197177: `cargo fmt` on `crates/lco-themes/tests/windowed.rs` (line wrapping in 8 places). The first
`make check` stopped at `cargo fmt --check` on them (`check1.log`); the part's suite has no fmt step. Nothing else
needed fixing.

**Golden pictures.** None re-blessed. The part rendered `make golden`, `golden-api` and `golden-real` at 0 px on
0bf3d68 (grids.md "Goldens"), whose themes are the merged ones; the golden steps were not rendered on the merged tree
here (they are not part of `make check`).

**Check.** JOBS=6, with `WAYLAND_DISPLAY` and `DISPLAY` unset. The logs are in
`~/Dev/sandbox/lco-phases/pperf-merge-grids/`.

| Command | Result |
|---|---|
| `make JOBS=6 check` at 7d318fd (02:58) | stopped at `cargo fmt --check` on `windowed.rs` (`check1.log`); fixed in 6197177 |
| `make JOBS=6 check` at 6197177 (02:59 to 03:17) | exit 0 in 17 min 51 s (`check2.log`). The doc scripts and their self-tests ok, `gen-theme-api-doc.py --check` included; `cargo fmt --check` ok; both clippy runs (plain, and `-p lco-ui --features e2e`, `--all-targets -D warnings`) ok; `cargo test` with `LCO_REQUIRE_SANDBOX=1`: 74 test binaries, 2280 passed, 0 failed, 21 ignored (the bench merge had 73 and 2271). Among them the nine tests of `windowed.rs`, the two lco-ui tests that failed on the part's branch (`the_api_reference_doc_is_the_one_made_from_api_slint`, `a_hundred_swaps_keep_one_live_instance_and_ignore_the_old_one`) and the grown `the_base_grid_rows_really_glide_one_row_and_really_jump_more_than_one` |
| `make JOBS=6 lint` (03:17 to 03:19) | LINT PASS (18 scripts, 40 PASS lines), `lint_test_ids` and `ids-perf-table-self-test` among them |
| `make JOBS=6 theme-check` (03:19 to 03:20) | exit 0: `lco-theme check` and `conformance --bundled` on base ok (`items-per-game` included), `base: screens ok for 1.2` |
| `make JOBS=6 e2e-library` (03:20) | `LIBRARY E2E PASS`: the hidden Library test, where grids' windowed grid meets bench's script words |
| `target/debug/lco-theme conformance themes/<probe> --builtin themes --lib themes/lco` on the four probe looks (03:20 to 03:26) | `conformance ok` on all four; with `--bundled` each exits 1 with the 23 lines of the open item above |
| `python3 scripts/check-docs.py --strict` with Q-57 to Q-59 and this record | ok |

Not run here: the golden steps and `e2e-phase4` (the part ran them green on 0bf3d68), `make bench` and the frame bench
(the after numbers are the integrator's, after the last merge), `make check-slow` and `SLOW=1 make check-all`. The
part's Self-check is in grids.md ("Self-check").

**Open items carried:** the "Grids merge" lines under "Open items" above. Closed at this merge: grids.md's two failing
lco-ui `api::` tests (exact text applied, both pass) and its out-of-date `api-reference.md` (regenerated; once more at
the views merge). For the final round: Q-57 to Q-59; this merge adds no live test.

**User data.** The listings of the four lutris-console user folders before the merge (02:57) and after the clean-up
(03:27) are the same (`user-data-start.txt`, `user-data-end.txt` in the scratch folder, 151 entries each, sizes and
mtimes included). `~/.local/share/lutris/pga.db` kept its size and mtime (135168, 1795710700),
`~/.local/bin/lutris-console` and `~/.local/bin/lco-theme` theirs (60941304 and 45839224 bytes, mtime 1795794403),
and `~/.config/lutris` does not exist. No app binary was run by hand: the check, the lint and the e2e test ran
through the make targets (the e2e test inside the hidden harness) with no display in their environment, and
`lco-theme` (the theme checker, not the app) only with `conformance` on the repo's themes. Nothing was installed.

**Clean-up.** After the checks, the part's worktree `.worktrees/pperf-grids` (clean at 108ba77) was removed with its
target (26 GB: `target/debug` 25 GB, the golden and e2e runs about 0.6 GB). Nothing of it was moved into this
worktree's target, whose builds were warm from the bench merge. The branch `phaseperf-grids` is kept, and so is the
part's scratch `~/Dev/sandbox/lco-phases/pperf-grids/` (218 MB: the kit with the fixtures `fx5000-pristine`
and `fx40-pristine`, the logs and the theme snapshots). No second target folder was made. This worktree's target is
71 GB after the checks.

### Merge 3: views (the phase lead, label pperf-merge-views, 2026-11-28)

**Merge.** `git merge --no-ff phaseperf-views` (head 1c2f599, 14 commits) into `phaseperf` at f4499d1 gave merge
commit cad6329. The part was cut from a601d75; since then `phaseperf` had taken the bench and grids merges (34
commits). One file changed on both sides, the generated `docs/themes/api-reference.md`: git merged it without a
conflict, and `python3 scripts/gen-theme-api-doc.py --check` passes on the merged tree, so the merged file is the one
the generator writes (grids.md item 1, "again after the views merge": nothing to write). The merge brings 35 files,
+7409 -1011: the view worker `lco-view` (`viewwork.rs`), `ViewList` and `LazyRows` (`api/lazy.rs`), the host and
fill changes, the hub on the worker with the step meter, the art store with its byte budget (`art.rs`), theme API 1.3
(`api.slint`, `API_MINOR`, both mocks, the 1.2 snapshot, `_golden-api13`), `bench_ui_slice_5000` in `bench.rs`,
`docs/api.md`'s section on threads, and [views.md](views.md). `Cargo.lock` is unchanged by
`cargo check --workspace --all-targets` and by `cargo check -p lco-ui --features e2e --all-targets` (views changed no
`Cargo.toml`).

**Exact text applied**, from views.md sections 8 and 9 and grids.md item 4:

- 0cc82dc, section 8 (the binding text of spec 3.3): the lines `want-section-index: Library.selected-section-index;`
  and `want-in-section: Library.selected-in-section;` after the `want-key` line of `GroupedRows` in
  `themes/base/components/libview.slint` and in the four `themes/_probe-*/screens/library.slint`; `api = "1.3"` in
  the five `theme.toml`; the manifest test of `theme_base.rs` expects `Some("1.3")`; `OLDER` in `api_merge.rs` gains
  `"_golden-api13"` (rustfmt then writes the list one name per line).
- b55b53a, section 9: `api_version_rules` in `validate.rs` checks that a `1.4` theme (`api14`) is newer than the app;
  `docs/themes/guide.md` says theme API 1.3 on line 3 and has the new "3.2 Theme API 1.3 (phase perf: grouped views)"
  before section 4.
- grids.md item 4: the swap test's bound of 4 stays (views did not change `contract_tests.rs`), and the test passes
  with views' lazy rows.
- Not applied here: bench.md's text for `tests/bench/frame-limits.toml` (the integrator's, after the last merge).
  Covers' text comes with the covers merge.

**Fix commits** (what the checks after `make check` found):

- edebb22: a line for `write_the_1_2_snapshot` in `tests/lint/ignore.allow`, as the 1.0 and 1.1 writers have. Views
  added that `#[ignore]`d hand-run writer of the 1.2 snapshot to `golden_members.rs`, and its suite has no `make lint`,
  so `lint_no_ignore` failed on the merged tree (`extra-lint.log`). `tests/lint/no_ignore.sh` fails without the line
  and passes with it.
- 04de902: `tests/e2e/library.sh` takes its row 3 picture after `wait settle`, as it takes its other two. On the
  merged tree the picture taken at once after the two Down presses showed base's 200 ms glide 25 px short of its end
  (the focus ring at y 718 to 1245 instead of 693 to 1242), so `focus-ring.py` found the ring's bottom side 5 %
  present (`extra-e2e-library.log`); every script line passed, and the picture after Back was right. Two probe runs
  (`probe/g1`, `probe/g2`: pictures one after the other from that moment) gave the same 25 px, then the end position;
  their log has one `LibrarySelect` and one `NavRemember` per press, so no stale `selected-index` came back and the
  strip did not bounce. The part's own run (base's grid before the slot window) took that picture 1 px short of the
  end, and the grids merge (the hub before views) passed it too. With the settle the test passes
  (`e2e-library-2.log`).
- 565bf13: a test for the binding text, which spec 5 has no id for: `the_shipped_grouped_views_take_the_1_3_indices`
  in `crates/lco-themes/tests/windowed.rs` opens base and the four probe looks through the mock (`MockRig`), grouped
  in the 20 sections of 5000 games of `theme_grouped_restore_far` (`sections20`), and sets the selection the way the
  app pushes it, game 250 of section 17: `Tile: Game 17-250` must be drawn and `Tile: Game 17-0` must not. With the
  two lines taken out of one theme at a time it fails for that theme, which then shows section 17's first tiles;
  restored, it passes (`mutate-bind.out`).

**Golden pictures.** None re-blessed: on the merged tree with the binding text every picture is unchanged.
`make golden` (rendered twice): 116 state lines, 106 pictures at 0 px; `make golden-api`: 52 pictures at 0 px, 26
scenarios agree; `make golden-real`: 7 states, 8 pictures at 0 px, 15 scenarios agree.

**Check.** JOBS=6, with `WAYLAND_DISPLAY` and `DISPLAY` unset. The logs are in
`~/Dev/sandbox/lco-phases/pperf-merge-views/`.

| Command | Result |
|---|---|
| `make JOBS=6 check` at b55b53a (03:34 to 03:52) | exit 0 in 17 min 51 s (`check1.log`): the doc scripts and their self-tests ok, `gen-theme-api-doc.py --check` included; `cargo fmt --check` ok; both clippy runs ok; `cargo test` with `LCO_REQUIRE_SANDBOX=1`: 74 test binaries, 2306 passed, 0 failed, 22 ignored (the grids merge had 2280 and 21). Each views id of spec 5 has its `... ok` line (`ui_selection_no_list_work`, `ui_view_off_ui_thread`, `ui_lazy_rows_on_demand`, `ui_list_version_skips`, `ui_row_rev_diff`, `ui_stale_view_dropped`, `ui_apply_slices`, `ui_grouped_position`, `ui_art_no_ui_thread_io`, `ui_art_budget_bytes`, `ui_cover_resolved_at_read`), and so do `api_version_rules`, the manifest test, `theme_api_merge_compiles`, the swap test, the api-reference test and the golden-members tests |
| `make JOBS=6 lint` at b55b53a (03:53) | LINT FAIL at `lint_no_ignore`; fixed in edebb22 |
| `make JOBS=6 theme-check` (03:55) | exit 0: `lco-theme check` and `conformance --bundled` on base ok, `items-per-game` included; `screens ok for 1.2` on base and the four probe looks |
| `target/debug/lco-theme conformance themes/<probe> --builtin themes --lib themes/lco` on the four probe looks (03:55 to 04:00) | `conformance ok` on all four; with `--bundled` each exits 1 with the 23 missing-screen lines, as before |
| `make JOBS=6 e2e-library` (04:00) | LIBRARY E2E FAIL on the row 3 picture; fixed in 04de902, then LIBRARY E2E PASS (04:26) |
| `make JOBS=6 e2e-phase4` (04:01 to 04:10) | `phase4: 34 passed, 0 failed` |
| `make JOBS=6 e2e-startup` (04:10 to 04:13) | STARTUP E2E PASS |
| `make JOBS=6 golden`, `golden-api`, `golden-real` (04:13 to 04:52) | exit 0, every picture at 0 px (above) |
| the binding test on five mutants and on the restored tree (04:52) | each mutant fails naming its theme; restored: ok |
| `make JOBS=6 check` at 565bf13 (04:53 to 05:10) | exit 0 in 17 min 18 s (`final-check.log`): 74 test binaries, 2307 passed (the new test), 0 failed, 22 ignored |
| `make JOBS=6 lint` at 565bf13 (05:10 to 05:11) | LINT PASS (18 scripts, 40 PASS lines); `test_ids`: 667 required ids, each with a test |
| `python3 scripts/check-docs.py --strict` with this record | ok |

Not run here: `make bench` (the slice and phase 4 benches and the frame bench; the after numbers are the
integrator's, after the covers merge), `make check-slow` and `SLOW=1 make check-all`. The part's own runs are in
views.md (sections 4 and 7).

**Open items carried:** the "Views merge" lines under "Open items" above. For the final round: views sent no question
and no live test, and this merge adds none.

**User data.** The listings of the four lutris-console user folders before the merge (03:32) and after the clean-up
(05:12) are the same (`user-data-start.txt`, `user-data-end.txt` in the scratch folder, 151 entries each, sizes and
mtimes included). `~/.local/share/lutris/pga.db` kept its size and mtime (135168, 1795710700),
`~/.local/bin/lutris-console` and `~/.local/bin/lco-theme` theirs (60941304 and 45839224 bytes, mtime 1795794403),
and `~/.config/lutris` does not exist. No app binary was run by hand: the checks, the e2e tests and the goldens ran
through the make targets, and the two probe runs through `tests/bench/run-hidden.sh` on fixtures in the scratch
folder (each with its `.lco-fixture` marker), with no display in their environment; `lco-theme` (the theme checker,
not the app) ran only with `conformance` on the repo's themes. Nothing was installed.

**Clean-up.** After the checks, the part's worktree `.worktrees/pperf-views` (clean at 1c2f599) was removed with its
target (788 MB with the worktree: the part had already deleted its builds, about 54 GB; what was left were the
fixtures, the e2e and golden runs and logs). The branch `phaseperf-views` is kept, and so is the part's scratch
`~/Dev/sandbox/lco-phases/pperf-views/` (the logs and the mutation scripts). The probe runs' fixtures were
deleted; their pictures and logs stay in this merge's scratch (11 MB in all). No second target folder was made. This
worktree's target is 71 GB after the checks.

### Merge 4: covers (the phase lead, label pperf-merge-covers, 2026-11-28)

**Merge.** `git merge --no-ff phaseperf-covers` (head 4482afd, 3 commits) into `phaseperf` at 1dfeaed gave merge
commit 02883ab. The part was cut from a601d75; since then `phaseperf` had taken the bench, grids and views merges.
The part changed only its own files (`crates/lco-ui/src/images.rs`, `tests/bench/mem-probe.sh`, `tests/bench/mem/`
and [covers.md](covers.md)), and none of the three merges before had touched them, so there were no conflicts. The
merge brings 6 files, +1347 -72: the loader's cache bounded by bytes (`LOADER_BUDGET_BYTES` = 32 MiB, least recently
used first) instead of `CACHE_CAP` = 200 entries, the private `heap` module (`trim()`, `rss_bytes()`, `TrimPolicy`:
at most one trim per drained queue, after 16 MiB of growth, glibc only), three new tests and one changed, the memory
probe (`mem-probe.sh`, `mem/probe-inner.sh`, `mem/scroll.script`, `mem/report.py`) and covers.md with the before and
after numbers and the memory by cause. The loader's API is unchanged, and so are its users on the merged tree: the
hub's `Loader::new(3)`, `request` (from `Hub::load_art`, which views' art store goes through) and `pending`.
`Cargo.lock` is unchanged by `cargo check --workspace --all-targets` and by
`cargo check -p lco-ui --features e2e --all-targets` (no `Cargo.toml` changed).

**Exact text applied:** none. covers.md "Exact text for other parts' files" says none, and no earlier record left text
for this merge; its two findings for views are under "Open items" above. Still not applied, for the integrator after
this last merge: bench.md's text for `tests/bench/frame-limits.toml`.

**Fix commits** (nothing in `make check` or `make lint` failed on the merge commit; these two came from reading the
merged tree):

- 4740a93: a section "Phase perf: the covers part" at the end of [../api.md](../api.md): what the image loader's
  threads do now (the byte budget, the trim after a drained queue, never on the UI thread). Views' section on the
  threads, written before this merge, says they "decode as before", and "Done when" 5 asks that `docs/api.md` say
  what the code does.
- a251939: `tests/bench/mem-probe.sh` without `--binary` now runs the cargo build of its default binary
  (`target/bench/release/lutris-console`, the frame bench's options) at every run, as `ui-bench.sh --build` does; it
  built it only when missing. This worktree's target holds there the bench part's build of 2026-11-27 21:02 (from
  before the grids, views and covers merges; `--version` says only `0.1.0+e2e`), so the merged-tree run of spec
  8.4 (4), as the part's result gives it, would have measured that old code. The new `mem-probe-build-self-test` in
  `tests/lint/tools_selftest.sh` (run by `make lint`) runs a copy of the script in a scratch root with a stand-in
  cargo: with an old build there it must build once with those options, with `--binary` not at all, and a failed
  build must stop the run with exit 1 (an `--out` under `/tmp` makes the script stop right after the build step,
  before it copies, starts or writes anything). On the script before the fix it failed (`old-build: 0 builds, want
  1`, `build-fails: exit 2, want 1`; `memprobe-selftest-unfixed.log`); with the fix it passes.

**Golden pictures.** None re-blessed. The merge changes no theme, screen, model path or picture; the golden steps were
not rendered here (they are not part of `make check`). No frame bench ran: no screen, theme or model path changed.

**Check.** JOBS=6, with `WAYLAND_DISPLAY` and `DISPLAY` unset. The logs are in
`~/Dev/sandbox/lco-phases/pperf-merge-covers/`.

| Command | Result |
|---|---|
| `cargo check --workspace --all-targets`, and `-p lco-ui --features e2e --all-targets` (05:16) | ok, about 5 s each on the warm target; `Cargo.lock` unchanged |
| `make JOBS=6 check` at 02883ab (05:16 to 05:34) | exit 0 in 17 min 37 s (`check1.log`): the doc scripts and their self-tests ok, `gen-theme-api-doc.py --check` included; `cargo fmt --check` ok; both clippy runs (plain, and `-p lco-ui --features e2e`, `--all-targets -D warnings`) ok; `cargo test` with `LCO_REQUIRE_SANDBOX=1`: 74 test binaries, 2310 passed, 0 failed, 22 ignored (the views merge had 2307 and 22). The 3 new ones are the part's `ui_loader_cache_bytes`, `ui_heap_trim_policy` and `heap_trim_hands_free_pages_back`; all 10 `images::tests` pass, the changed `lru_evicts_oldest_and_cache_hits` included |
| `make JOBS=6 lint` at 02883ab (05:34 to 05:35) | LINT PASS (18 scripts, 40 PASS lines); `test_ids`: 669 required ids, each with a test (667 at the views merge: with covers.md in the tree, `ui_loader_cache_bytes` and `ui_heap_trim_policy` are required) |
| `bash -n` on `mem-probe.sh` and `mem/probe-inner.sh`; `python3 -I tests/bench/mem/report.py` on the part's runs `after-1` and `after-2` side by side (05:36) | ok; the table gives the part's numbers (269/351/482/482 and 267/351/481/481 MB); the side-by-side form writes nothing |
| `tests/lint/tools_selftest.sh mem-probe-build-self-test` before and after the fix (05:42) | FAIL, then PASS (`memprobe-selftest-unfixed.log`, `memprobe-selftest-fixed.log`) |
| `make JOBS=6 lint` at a251939 (05:43 to 05:44) | LINT PASS (18 scripts, 41 PASS lines: the new self-test) |
| `python3 scripts/check-docs.py --strict`, `python3 scripts/test-check-docs.py` and `python3 -I scripts/check-secrets.py` with this record | ok |

`make check` was not run again after the fix commits: they change only `docs/api.md`, `tests/bench/mem-probe.sh` and
`tests/lint/tools_selftest.sh`, which no cargo test reads; the doc scripts of `make check` ran on them (last row). Not
run here: `mem-probe.sh` on the merged tree (spec 8.4 (4), the integrator's step; the command is under "Open items"),
`make bench` and the frame bench (the after numbers and the bounds of D-8 are the integrator's), the e2e and golden
steps, `make check-slow` and `SLOW=1 make check-all`. The part's suite, its mutations and its Self-check are in
covers.md ("Tests, and how each failed first", "Self-check"); the mutations were not repeated here.

**Open items carried:** the "Covers merge" lines under "Open items" above. For the final round: covers sent no
question and no live test (its budget default is Q-56, written with the spec), and this merge adds none.

**User data.** The listings of the four lutris-console user folders before the merge (05:15) and at the end of this
merge (05:45) are the same (`user-data-start.txt`, `user-data-end.txt` in the scratch folder, 151 entries each, sizes
and mtimes included). `~/.local/share/lutris/pga.db` kept its size and mtime (135168, 1795710700),
`~/.local/bin/lutris-console` and `~/.local/bin/lco-theme` theirs (60941304 and 45839224 bytes, mtime 1795794403),
and `~/.config/lutris` does not exist. No app binary was run by hand: the check and the lint ran through the make
targets with no display in their environment, nothing ran in the hidden harness at this merge, and the self-test's
stand-in app is a script that only answers `--version` (it is never run). Nothing was installed.

**Clean-up.** After the checks, the part's worktree `.worktrees/pperf-covers` (clean at 4482afd, no untracked or
ignored files) was removed: 123 MB of sources; it had no `target` folder. The branch `phaseperf-covers` is kept, and
so is the part's scratch `~/Dev/sandbox/lco-phases/pperf-covers/` (about 805 MB: the fixture `fx5000` and
the runs the merged-tree run compares with, the before and after binaries in `bin/`, the Skia tarball for offline
builds in `skia/`, the logs). No second target folder was made. This worktree's target is 72 GB after the checks.

## The gate (the phase lead, label pperf-gate, 2026-11-28)

After the four merges the gate fixed the one bench case that failed, set the bounds from the after numbers (D-8),
took the after numbers and the merged-tree memory run, went through "Done when" of [the spec](../phaseperf-spec.md)
section 6, and wrote the docs. Every log named here is in the gate's scratch,
`~/Dev/sandbox/lco-phases/pperf-gate/`.

### What the gate built

- **bcbb050, a library snapshot is made off the UI thread** (views' open items 1 to 3). On the merged tree at 0a78092
  `bench_ui_slice_5000/open_library` failed with p95 32.544 ms against 4 (`bench1.log`). Its long step was
  `Hub::set_library` (phase 4 code): the new `Lib` with its indexes over 5000 games, the comparison with the shown
  games and the interim keys, and then, when the identity scan answered, the re-keying of 5000 games (the alias and
  given-out tables grow by every key of a re-keyed library). Now:
  - `set_library_at` sends the snapshot to a short thread, `lco-library` (new file
    `crates/lco-ui/src/hub_library.rs`), which builds the `Lib`, compares it and works out the interim keys and the
    key map. Its answer (`Bg::Library`) is applied only when it is the newest snapshot, when no write happened since
    the library was read (else it is dropped and a reload follows, as before), and when the shown library, identity
    and given-out keys are still the ones it was made from (else it is made again, at most twice, then on the spot).
    `--snapshot`, the unit tests' fake deps and a thread that fails to start build it on the spot, as before, and so
    does `adopt_real_world` (the real library replacing the demo fallback at start).
  - The identity scan shares the snapshot (`Arc<Lib>`) instead of a copy of its game list, finds pga.db's folder
    (`std::fs::canonicalize`, views' item 3) on its worker, and makes the key plan there too (`plan_keys`: the keys
    of new games, the changed games, the new alias and given-out tables). The UI thread swaps the plan in when nothing
    changed since the scan started (`KeyPlan::fits`, four pointer checks), else it runs the old loops.
  - Old snapshots and tables are freed on one thread, `lco-drop`, not on the UI thread.
  - A drain step ends after it applied a library snapshot; the view built from it comes in the next step (each answer
    has its own wake-up).
  - Result: `open_library` p95 3.314 and 3.486 ms in two slice runs (`slice-ol-2.log`, `slice-ol-3.log`) and 3.501 ms
    in `make bench` (`after-bench.log`); the sum of its UI-thread steps (`bench_open_library`) went from 52.961 to
    10.612 ms. A first try that moved only the snapshot gave 14.839 ms (`slice-ol-1.log`); a trace showed the scan
    answer's re-keying as the rest (the trace was removed again, the files compared with their copies).
  - Tests: six new ones in `hub_library.rs` (the Self-check below, each failed with its code broken). Changed: the
    three `IdentityJob`s of `hub_tests_p4.rs` take the snapshot, the `apply_identity` calls of `hub_tests_v2.rs` and
    `hub_tests_v3.rs` pass no plan, and `quiet()` and `ui_apply_slices` in `hub_tests_views.rs` also wait for the
    snapshot (the second failed without it: it read the view before the snapshot had arrived).
- **5473b41, the bounds.** `tests/bench/frame-limits.toml` by D-8 from the after numbers below, each from the higher of
  a case's two runs; the per-theme `tab_switch_fps` floors are gone, so every theme takes the 54 fps of `[default]`,
  and the PROVISIONAL paragraph is gone (bench.md's text for the end). The phase 4 ids in `crates/lco-ui/src/bench.rs`
  by G-2. Checked: `frame_report.py` passes the saved after runs of all five themes with the new bounds, and
  `make bench ARGS="bench_ui_5000 bench_ui_apply_5000 bench_open_library"` passed with them at 06:44
  (`bench-bounds-check.log`; `hide_confirm` 4.160 of 6.3, `selection_change` 0.685 of 1.2).
- **0bf27fc and the docs commit:** [../api.md](../api.md) section "Phase perf: the gate", this section, README,
  PLAN.md's perf row, [../final-round.md](../final-round.md) (Q-60 and a line in S-26) and the memory probe in
  `tests/bench/README.md`.
- **Checked, nothing to change:** `lco-theme check` and `lco-theme conformance` without `--bundled` on the four probe
  looks, `items-per-game` included: each ok with 0 errors (06:45 to 06:49, `probe-conf.log`); base runs in the gate's
  `theme-check`. The guide and `docs/themes/api-reference.md` stay as the views merge left them: the gate changes no
  theme API (`gen-theme-api-doc.py --check` passes in `make check`).

### After numbers

The merged tree, release build with `e2e`, hidden, 2560x1440 at 60 Hz, Skia over wgpu, 5009 games with covers, each
run on a fresh copy of the fixture, nothing of mine running beside it; load at the start of each run 0.88 to 2.96.
Base: run 1 at 0a78092 (05:50, the merged tree before the gate's fix, which changes only the library load) and run 2
at bcbb050 (06:31); each probe look twice at bcbb050 (06:34 and 06:37). Reports: `after-frame-*/report.txt`,
`bench1.log`, `after-bench.log`, `after-looks.log`, `after-looks2.log`.

**Run A** (CPU ms per frame / fps / missed / longest gap ms / 240 Hz cost in cores, "fits" when CPU per frame is at
most 4.17 ms), run 1 above run 2:

| Case | base | probe-handheld | probe-orbit | probe-flow | probe-blades |
|---|---|---|---|---|---|
| home_rest | 0.825 / 60.0 / 0 / 18 / 0.198 fits<br>0.858 / 60.0 / 1 / 27 / 0.206 fits | 0.825 / 60.0 / 1 / 28 / 0.198 fits<br>0.792 / 60.0 / 0 / 23 / 0.190 fits | 0.825 / 60.0 / 0 / 18 / 0.198 fits<br>0.822 / 60.2 / 0 / 18 / 0.197 fits | 0.858 / 60.0 / 0 / 18 / 0.206 fits<br>0.792 / 60.0 / 0 / 18 / 0.190 fits | 0.825 / 60.0 / 0 / 18 / 0.198 fits<br>0.825 / 60.0 / 0 / 18 / 0.198 fits |
| library_rest | 2.475 / 59.9 / 0 / 20 / 0.594 fits<br>2.475 / 59.9 / 0 / 18 / 0.594 fits | 1.881 / 60.0 / 0 / 18 / 0.451 fits<br>1.881 / 60.0 / 0 / 18 / 0.451 fits | 2.277 / 59.9 / 0 / 18 / 0.547 fits<br>2.277 / 60.0 / 0 / 18 / 0.547 fits | 1.848 / 60.0 / 0 / 18 / 0.444 fits<br>1.848 / 59.9 / 0 / 18 / 0.444 fits | 1.947 / 59.9 / 0 / 18 / 0.467 fits<br>1.980 / 59.9 / 0 / 18 / 0.475 fits |
| focus_moves | 4.042 / 58.5 / 6 / 94 / 0.970 fits<br>4.077 / 58.5 / 7 / 94 / 0.978 fits | 2.857 / 59.8 / 4 / 35 / 0.686 fits<br>3.014 / 59.6 / 7 / 60 / 0.723 fits | 3.483 / 59.1 / 5 / 74 / 0.836 fits<br>3.574 / 59.4 / 5 / 67 / 0.858 fits | 3.014 / 59.4 / 6 / 62 / 0.723 fits<br>2.619 / 60.0 / 3 / 27 / 0.629 fits | 3.174 / 59.3 / 5 / 74 / 0.762 fits<br>3.106 / 59.3 / 6 / 74 / 0.745 fits |
| scroll | 5.699 / 60.0 / 0 / 24 / 1.368<br>5.645 / 60.0 / 0 / 23 / 1.355 | 4.086 / 60.0 / 1 / 30 / 0.981 fits<br>4.194 / 60.0 / 1 / 33 / 1.006 | 4.919 / 59.6 / 2 / 34 / 1.181<br>4.731 / 60.0 / 1 / 26 / 1.135 | 4.086 / 60.0 / 1 / 31 / 0.981 fits<br>3.925 / 60.0 / 0 / 19 / 0.942 fits | 4.086 / 60.0 / 0 / 18 / 0.981 fits<br>4.086 / 60.0 / 0 / 19 / 0.981 fits |
| tab_switch | 7.348 / 58.4 / 5 / 86 / 1.764<br>7.213 / 59.0 / 6 / 47 / 1.731 | 7.333 / 58.1 / 3 / 77 / 1.760<br>7.017 / 58.4 / 3 / 95 / 1.684 | 1.828 / 60.0 / 1 / 32 / 0.439 fits<br>1.935 / 60.0 / 1 / 31 / 0.465 fits | 7.389 / 58.1 / 4 / 93 / 1.773<br>7.278 / 58.1 / 3 / 114 / 1.747 | 1.882 / 60.0 / 1 / 33 / 0.452 fits<br>1.882 / 60.0 / 1 / 32 / 0.452 fits |

Against the before numbers above (the bench part's runs 1 and 2), the Library at rest, moving the focus and scrolling
costs 2.8 to 6 times less CPU per frame in every look, and a tab switch 2.2 to 3.4 times less (1.3 to 1.6 times on
orbit and blades, whose switches were cheap already); every look scrolls at 59.6 to 60 fps instead of 40 to 59. Everything fits one 240 Hz frame
(4.17 ms) except base's scroll, orbit's scroll, handheld's second scroll (4.194) and the tab switches of base,
handheld and flow; the tab switches of orbit and blades fit because their 20 presses land mostly on short tabs.

**Run B** (base, run 1 then run 2): `first_frame` 609 and 639 ms; RSS 495 and 494 MB settled, 558 and 558 MB on the
Library, 607 and 617 MB after the full scroll (760 Down presses to the last row); idle CPU 0.033 % of one core on Home
and 0.033 % on the Library in both runs.

**Headless benches** (5000 games, p95 over 20 runs, run 1 at 0a78092, 05:50 to 05:53, then run 2 at bcbb050, 06:29
to 06:31; `bench1.log`, `after-bench.log`): `bench_group_push` 0.036 and 0.043 ms; `bench_open_library` 52.961
(before the fix) and 10.612; `bench_ui_5000`: `apply_filter` 3.870 and 3.769, `filter_after_play_bump` 3.792 and
4.068, `open_filter_panel` 3.218 and 3.144, `hide_confirm` 4.172 and 3.910, `editor_count` 2.732 and 2.793,
`key_while_locked` 0.081 and 0.119; `bench_ui_apply_5000`: `apply_filter_result` 6.874 and 6.817, `hide_one_game`
8.576 and 8.354, `toggle_group` 2.253 and 2.256, `selection_change` 0.675 and 0.678; `bench_ui_slice_5000` (the
longest single UI-thread step) in run 2: `apply_filter` 1.193, `apply_filter_result` 3.842, `filter_after_play_bump`
1.181, `open_filter_panel` 1.224, `hide_one_game` 3.396, `open_library` 3.501, `toggle_group` 1.947, `tab_switch`
1.264, `search_type` 1.696 (run 1 the same within 0.15 ms, except `open_library` 32.544, FAIL). The rules bench
passes in both runs; `pga_rebuild` 4.44 and 4.41 ms against its limit of 5 (phase 4's bench, unchanged here).

**The aims of section 1**, base (the looks are in the table above):

| Aim | Before: speed check of 2026-11-26 | Before: this phase (the bench part's 3 runs unless named) | After: 2 runs | Aim | Met |
|---|---|---|---|---|---|
| Library at rest, CPU per frame | 8.3 ms | 8.553 to 9.373 ms | 2.475, 2.475 ms | at most 1.5 ms | **no**, 0.98 ms over |
| Focus moves | 9.6 to 10.7 ms | 11.123 to 12.509 ms | 4.042, 4.077 ms | at most 2.5 ms | **no**, 1.58 ms over |
| Scrolling | 10.9 to 11.2 ms | 17.077 to 18.521 ms | 5.699, 5.645 ms | at most 2.5 ms | **no**, 3.2 ms over |
| Tab switch | 16.8 to 18.4 ms, 36 of 60 fps | 23.711 to 27.222 ms, 28.2 to 30.6 fps | 7.348 ms at 58.4 fps, 7.213 ms at 59.0 fps | at most 4 ms, 59 or more fps | **no** for the CPU (3.2 to 3.3 ms over); the fps in run 2 only |
| Home at rest | 0.8 ms | 0.858 to 1.122 ms | 0.825, 0.858 ms | no worse | yes |
| `selection_change` p95 | 6.29 ms | 3.301 ms (views' branch) | 0.675, 0.678 ms | under 1 ms | yes |
| Longest single UI-thread apply | 40 to 66 ms | 32.544 ms (`open_library`, the merged tree before the fix) | at most 3.842 ms (`apply_filter_result`) | at most 4 ms | yes, three cases within 0.6 ms of it |
| `group_push` p95 | 2.67 ms | 0.036 ms (merged tree) | 0.043 ms | passes at 2 ms | yes |
| RSS after a full scroll | 789 MB, settled 380 to 450 | 819 to 847 MB, settled 471 to 509 (+335 to +348) | 607 and 617 MB, settled 495 and 494 (+112, +123) | at most settled + 150 MB | yes |
| First frame (warm) | 474 to 487 ms | 709 to 759 ms | 609, 639 ms | no worse | yes against the bench part's runs; the speed check took its number from its own kit's log, a different start point |
| Idle CPU | 0.03 to 0.1 % of a core | 0.033 to 0.1 % | 0.033 % on Home and on the Library | no worse | yes |

The misses are open items G-o1 to G-o3 below. What is left per frame was not traced to a cause in this phase: the
headless benches measure the UI-thread work of an apply (all under 4 ms), the frame bench the whole process per frame
(drawing included), and grids.md's numbers show the slot window's share.

### Memory on the merged tree (spec 8.4 (4))

`tests/bench/mem-probe.sh --fixture ~/Dev/sandbox/lco-phases/pperf-covers/fx5000 --label merged` at bcbb050
(06:39 to 06:42, load 1.27 at the start; copied to `mem-merged/`, log `mem-merged.log`; the script's 9 checks
passed, app exit 0). MB:

| Checkpoint | RSS | anon+swap | `[heap]` | other anonymous | GPU mappings | file |
|---|---|---|---|---|---|---|
| settled | 498 | 268 | 93 | 160 | 132 | 208 |
| library | 569 | 296 | 122 | 159 | 152 | 230 |
| scrolled | 620 | 325 | 121 | 189 | 164 | 240 |
| idle60 | 620 | 325 | 121 | 189 | 164 | 240 |

Side by side with the covers part's runs (`python3 -I tests/bench/mem/report.py`, anon+swap at settled, library,
scrolled): merged 268, 296, 325 (+57 from settled to scrolled); covers' after-1 269, 351, 482 (+213); covers'
before-1 285, 404, 545 (+260). By cause, from settled to scrolled:

| Cause | Before (covers.md) | Merged tree | Who acted |
|---|---|---|---|
| Opening the Library: an item per game, the rows of 4482 games | +119 anon | +28 anon (`[heap]` +29) | grids' slot window, views' lazy rows |
| Decoded covers and heroes kept after the scroll | +146 | +29 (the image threads' arenas) | views' art store (96 MiB beyond the keep set), covers' byte budget and trims |
| Memory freed but kept by glibc | 36 to 65 | 27 trims gave back 505 MB in all, the longest 2.0 ms | covers' heap trim |
| The GPU driver's mappings | 60 at scrolled (before-1) | 132 settled, 164 scrolled (`libnvidia-gpucomp` 66.6, `/dev/nvidiactl` 54.4, `libnvidia-eglcore` 12.9, `libnvidia-rtcore` 10.9, `libnvidia-glvkspirv` 7.8, `libnvidia-glcore` 7.2) | nobody: outside the console's code (G-o5) |
| Files: binary, libraries, fonts | 190 to 230 RSS | 208 to 240 | nobody |

Peak VmRSS of the run 621 MB (covers' after runs 760, before 823). Idle for 60 s after the scroll frees nothing and
grows nothing.

### Exact text for phase 6a (spec 3.3)

For the phase 6a builders, applied when 6a's branch takes phase perf (6a's spec and branches are not changed here):

1. `themes/lco/api.slint`: in `Lco`, `in property <int> api-minor: 3;` becomes `in property <int> api-minor: 4;`.
   6a's new members (`Motion.idle`, `Params.aspect`) are 1.4: each doc comment starts with `1.4:` (the 1.3 members
   keep `1.3:`).
2. `crates/lco-themes/src/vocab.rs`: `API_MINOR` becomes 4.
3. Snapshots: `themes/_golden-api13/members-1.3.txt` is written as the snapshot of 1.3 (as
   `themes/_golden-api12/members-1.2.txt` is of 1.2), 6a's golden theme is `themes/_golden-api14/` and reads the 1.4
   members, then `LCO_BLESS_GOLDEN=1 cargo test -p lco-ui golden_members`.
4. `crates/lco-themes/tests/api_merge.rs`: the list `OLDER` gains `"_golden-api14"` after `"_golden-api13"`.
5. `crates/lco-themes/tests/validate.rs`, `fn api_version_rules`: the block that begins
   `let d = fx.child("api14", "base");` checks 1.5 instead: `api14`, `1.4` and `1.4` become `api15`, `1.5` and `1.5`
   (views.md section 9 made the same step from 1.3 to 1.4).
6. `crates/lco-themes/tests/theme_base.rs`: the manifest test (it reads base and the four probe looks) keeps
   `Some("1.3")` unless those themes move to `api = "1.4"`.
7. `docs/themes/guide.md`: the status line says theme API 1.4 and names 6a's section; `docs/themes/api-reference.md`
   is regenerated with `python3 scripts/gen-theme-api-doc.py` (the gate's `api-doc` step runs it with `--check`).
8. Each of 6a's looks: inside its `GroupedRows` (if it uses one), after
   `want-key: Library.has-selected ? Library.selected.game.key : "";`, the two lines
   `want-section-index: Library.selected-section-index;` and `want-in-section: Library.selected-in-section;`; its
   `theme.toml` declares `api = "1.3"`, or `api = "1.4"` when it uses `Motion.idle` or `Params.aspect`; it passes
   `lco-theme check` and `lco-theme conformance` (now with `items-per-game`; without `--bundled` when it takes
   screens from a parent); and it gets a table in `tests/bench/frame-limits.toml` (`id`, `dir`, `runs = "a"`, a bound
   per run A case by D-8 from its after numbers) with its id in `looks`, so `tests/bench/frame-bench.sh --looks` and
   `make check-slow` run it; its numbers go into 6a's record.
9. (Added by the review fixes, pperf-rv-safety-4.) `themes/lco/api.slint` line 1: `version 1.3` becomes
   `version 1.4`, a sentence `1.4 adds, never changes: Motion.idle and Params.aspect; see the "1.4" comments.` goes
   before `Versions in this file:`, and that list ends `1.2, 1.3, 1.4.`; `scripts/gen-theme-api-doc.py` (and its
   `--check` in `make check` and the gate's `api-doc` step) fails while line 1 and `api-minor` name different
   versions.

### Defaults chosen

The spec's D-1 to D-12 (section 7), as built:

- **D-1** a slot window, not `ListView` (grids); **D-2** two rows or columns of margin, Q-59 asks about 1 (grids);
  **D-3** lists of values keep their repeaters (grids); **D-4** theme API 1.3, the binding text applied at the views
  merge (grids, views); **D-5** one new worker, `lco-view` (views); **D-6** up to 64 splices as row notifications,
  more as one reset, a step stops after 3 ms (views); **D-7** 96 MiB of decoded art beyond the keep set, 32 MiB in the
  loader, a trim after 16 MiB of growth (views, covers; Q-56); **D-8** the bounds, set by the gate (above); **D-9** the
  rendering notifier counts the frames (bench); **D-10** `group_push` back to 2 ms, met (0.043 ms); **D-11** no
  `cache-rendering-hint`, Q-58 (grids); **D-12** `items-per-game` is a conformance failure (grids).
- The parts' own defaults: bench.md "Defaults chosen" (D-B1 to D-B16), grids.md "Defaults chosen", views.md section 5
  (V-1 to V-8), covers.md "Defaults chosen".

The gate's own:

- **G-1** The library snapshot is made on a short thread, `lco-library`, one per snapshot, not on `lco-view`: snapshots
  are rare (the start, a reload after pga.db changed), and `lco-view` keeps one kind of job, where the newest request
  wins; a snapshot must never be dropped for a view request.
- **G-2** The phase 4 bench ids get D-8's rule for CPU: the larger of the after p95 x 1.5 and the after p95 + 0.5 ms,
  rounded up to 0.1 ms, from the higher of two `make bench` runs (`open_library` from run 2 alone, run 1 was before
  the fix). The spec says only that the integrator sets them from the after numbers; spec 9's old limits (60 to
  150 ms) would no longer catch a regression.
- **G-3** The frame bounds come from the higher of each case's two after runs (the lower fps); every theme takes the
  54 fps floor of `[default]`.
- **G-4** A drain step ends after a library snapshot, so a snapshot and the view of it are never applied in one step.
- **G-5** A snapshot whose inputs changed while it was made is made again at most twice on the worker (`MAX_RETRIES`
  in `hub_library.rs`), then on the spot, so a burst of changes cannot starve it.
- **G-6** Big old values (the old `Lib`, the old identity, alias and key tables) are freed on one thread, `lco-drop`;
  when it cannot start, where they are.
- **G-7** The scan's key plan is used only when the four tables are still the ones the scan started from; otherwise
  the old UI-thread loops run (right, only slower).
- **G-8** `adopt_real_world` keeps applying the library on the spot: it runs once at start, before the real library's
  first frame.
- **G-9** The probe looks are checked with `lco-theme conformance` without `--bundled` (they take screens from base);
  spec 8.2's suite line is left as it is, and the gate's `theme-check` runs base with `--bundled` as before.
- **G-10** No `make api-doc` rule: the gate's `api-doc` step and `make check` run
  `python3 scripts/gen-theme-api-doc.py --check` themselves (spec 8.3's suite line names a rule that does not exist).
- **G-11** The misses of section 1 stay open items, not gate failures, as the spec says; Q-60 asks whether more speed
  work comes before 6a.

### Self-checks

The four parts' Self-checks, in short (each record has the full list):

- **bench** ([bench.md](bench.md) "Self-check"): items 1 to 7 of 8.1 delivered; every app run hidden on marked
  fixtures; the new script words read `/proc` on the UI thread in script runs only, the production path gains one
  `Instant::now()` and three `Cell` updates per frame; bad script input gives FAIL lines, never a panic; `unknown` and
  `none` instead of numbers; conformance ok on base and the probe looks; `make e2e-library` passes; each test failed
  first (its "Tests" table).
- **grids** ([grids.md](grids.md) "Self-check"): the seven points of 8.2 delivered, the binding text left to the views
  merge; only `lco-theme` ran outside the harness; no Rust code that runs in the app; edge cases tested (0, 1,
  `cols - 1`, `cols * R + 1` games, stale indices); goldens at 0 px; `e2e-library` and `e2e-phase4` pass; 30
  mutations each failed their test.
- **views** ([views.md](views.md) section 7): items 1 to 10 delivered, `open_library` missed (fixed by the gate);
  fixtures and the hidden harness only; the builders and the cover lookups assert and count that they are off the UI
  thread (`canonicalize` was the exception, moved by the gate); 0 and 1 games, stale answers, a missing cover and a
  dead worker tested; goldens unchanged; `e2e-library`, `e2e-phase4` and `e2e-startup` pass; each test failed first.
- **covers** ([covers.md](covers.md) "Self-check"): delivered in full, (4) being the gate's run above; runs hidden on a
  copy of its fixture; the statm read and the trim only on a loader thread; bad input gives `None` or no trim; the
  report prints `-` for what it did not see; each new test failed first.

The gate's own (the lean list of spec 8):

- **Delivered:** the fix of views' items 1 to 3, the bounds, the after numbers of every aim for base and the four looks,
  the memory run, the 6a text, the docs; the misses are open items G-o1 to G-o3.
- **No write to real Lutris or console data:** every app run went through `tests/bench/run-hidden.sh` on fixtures
  (`make bench`, `frame-bench.sh --looks`, `mem-probe.sh`, the gate); outside it only `lco-theme check` and
  `conformance` ran, on the repo's themes, with `WAYLAND_DISPLAY` and `DISPLAY` unset; the listing of the user's
  folders is compared at the end ("User data" below).
- **No file, database or network work on the UI thread:** the snapshot work asserts `!uithread::is_ui()`
  (`ui_library_snapshot_off_ui_thread`), and the `canonicalize` of every library load moved to the scan's worker.
  Left on the UI thread (phase 4 code, G-o6): the 2 s tick's stat of pga.db and the tracker's copy of the game list.
- **No panic on bad input:** an empty snapshot and a duplicate fingerprint (the tests' session), stale answers, a write
  during the load, changed keys during the load, a thread that fails to start, a panicking identity scan (logged; the
  session's keys stay, as for a failed scan).
- **No made-up value, no key:** no value is shown or written by the new code; no key anywhere.
- **Every shipped theme draws every screen:** conformance on the four probe looks (above) and base (`theme-check` in
  the gate); no theme file changed.
- **Focus and B:** the gate changes no navigation; `e2e-library` and `e2e-phase4` run in the gate.
- **Each new test failed with its code broken** (`mut/run.py` restores each file after its mutant; logs in `mut/`):

| Mutant (hunk) | Test | Failure |
|---|---|---|
| the snapshot built on the calling thread | `ui_library_snapshot_off_ui_thread` | "a library snapshot is prepared off the UI thread" (the debug assertion) |
| the shown snapshot's keys not added to the given-out keys | `ui_library_snapshot_matches_inline` | "snapshot 0: 900001's key ... is not given out" |
| no newest-snapshot check | `ui_library_snapshot_stale_answers` | an older snapshot is made again instead of dropped |
| no write check | `ui_library_snapshot_stale_answers` | "the snapshot from before the write is dropped" (left 1) |
| no freshness check | `ui_library_snapshot_stale_answers` | "made again against the new keys" (left 0) |
| no end of step after a snapshot | `ui_snapshot_ends_its_step` | "the next answer waits for the next step" |
| the key plan used even when it does not fit | `ui_identity_plan_matches_inline` | "spoil true": keys differ from the plain path |
| the plan's alias table not re-pointed | `ui_identity_plan_matches_inline` | "spoil false": keys differ from the plain path |
| `drop_later` drops where it is called | `drop_later_frees_on_its_thread` | the drop ran on the test's thread |

### Data, reuse, extensions

- **New fields and their sources:** none. Phase perf adds no field, setting or data write; no game lacks anything new.
- **Reused, with licences:** see section 2 of the spec and each part's "Reuse": Slint 1.19.0 (GPL-3.0, pinned),
  `i-slint-backend-testing` 1.19.0, heaptrack 1.5.0 (LGPL-2.1-or-later, run from outside, nothing linked), glibc's
  `malloc_trim` through the `libc` crate (already a dependency), jemalloc (BSD-2-Clause, `LD_PRELOAD` in one A/B run
  only), our own speed-check kit and phase 4's bench harness and worker pattern. The gate adds only Rust standard
  library code (threads, channels, `Arc`). No new crate or dependency: `Cargo.lock` and every `Cargo.toml` are
  unchanged since 0a78092.
- **Extensions:** none; no feature of this phase is an extension.

### Check

`SLOW=1 make JOBS=6 check-all` at cfbd1c2 (the docs commit: the gated head; this result is added after it in a
record-only commit), 07:05 to 08:36, `gate1.log`, with `WAYLAND_DISPLAY` and `DISPLAY` unset and nothing of mine
running beside it: **CHECK-ALL PASS**, all 26 steps green in 5491 s of steps (92 min). Seconds: check 1048 (fmt, both
clippy runs, the workspace's tests with `LCO_REQUIRE_SANDBOX=1`: 74 test binaries, 2316 passed, 0 failed, 22 ignored,
the six new tests and `ui_secret_env_masked` among the passed), lint 80 (LINT PASS, 18 scripts, 41 PASS lines),
helper-test 45 (66 tests), run-hidden-test 16, e2e 105, e2e-startup 166, e2e-library 24, e2e-themes 76, e2e-ext 106,
e2e-focus 39, e2e-phase4 588 (34 passed, 0 failed), nested-activate 17, input-idle 46, golden 2021, golden-api 149,
golden-real 246 (every picture 0 px; `git status` was clean after the run, so nothing was re-blessed), theme-check 47,
release 96, install-test 14, core-readback 9, core-integration 89 (ALL GREEN), api-doc 0, check-docs-strict 1,
check-slow 275 (PERF PASS, HOSTED SWAP PASS and its self-test, then the four probe looks' frame benches), bench 187
(every harness PASS; the load was 0.87 to 1.49, so it never waited), ids 1 ("all 669 required ids ran; no baseline
allow line is left"). No `self-watch` line in the bench or check-slow logs.

The gate's own bench numbers, a third run of each, every case inside its bound:

- Frame bench, base: run A `home_rest` 0.792, `library_rest` 2.508, `focus_moves` 4.132, `scroll` 5.455 and
  `tab_switch` 7.011 ms per frame at 59.4 fps; run B `first_frame` 619 ms, RSS 495, 557 and 620 MB, idle CPU 0.067 %
  of a core on Home and 0.033 % on the Library. Within 5 % of the two after runs above.
- The probe looks (run A, the same five cases): handheld 0.792, 1.848, 2.945, 4.301 and 7.278 at 58.1 fps; orbit
  0.825, 2.244, 3.288, 4.839 and 1.828 at 60 fps; flow 0.888, 1.848, 3.048, 4.086 and 7.374 at 57.7 fps; blades 0.825,
  1.947, 3.140, 4.086 and 1.935 at 60 fps. Within 0.3 ms of the two after runs.
- Headless: `bench_ui_slice_5000` `apply_filter` 1.175, `apply_filter_result` 3.793, `filter_after_play_bump` 1.181,
  `open_filter_panel` 1.170, `hide_one_game` 3.125, `open_library` 3.223, `toggle_group` 1.874, `tab_switch` 1.171,
  `search_type` 1.661; `bench_open_library` 10.255; `bench_group_push` 0.036; `selection_change` 0.664;
  `hide_confirm` 4.275 of 6.3; the rules bench's `pga_rebuild` 4.38 of 5.

"Done when" of the spec, section 6: (1) the `theme_*` tests pass (in check), conformance passes on base (theme-check,
`--bundled`) and on the four probe looks (without `--bundled`, above), and the three golden steps show 0 px; (2) the
`ui_*` tests pass; (3) `make bench` passes with the new bounds, `bench_group_push` at 2 ms, `make check-slow` passes the
four looks, and no run has a `self-watch` line; (4) this record has the before and after numbers of every aim for base
and the four looks with the 240 Hz cost of each case, the frame-count method, the memory breakdown, the 6a text, the
defaults and the four Self-checks; (5) this run, `check-docs.py --strict` (its step), and the docs: the guide and
`docs/themes/api-reference.md` as the views merge left them (the generator's check passes), [../api.md](../api.md),
PLAN.md's perf row marked built. The aims missed are G-o1 to G-o3, open items as the spec says, not gate failures.

### User data

The listing of the four lutris-console user folders (names, sizes and mtimes; no file opened; `userdata.sh` in the
scratch) at 05:47 (before the gate's work), 07:05 (before the full gate) and 08:37 (after it): the last two are the
same. Between 05:47 and 07:05, 14 entries changed or appeared (`app.lock`, state.db's `-wal` and `-shm` and a new daily
backup `state.db.daily-20261128`, cache.db's `-shm`, `config.toml`, `themes/base.toml`, `theme-boot.json` and the
theme cache), all with times from 06:10:39 to 06:10:54. The journal shows your own start of the installed console at
06:10:39 from the desktop (its app unit, your PS5 pad, fullscreen on DP-2) and its end at 06:11:12 by SIGKILL (your
Alt+F4), so these are yours: the gate's app runs at that time were hidden bench runs on fixtures, which see an empty
home. `~/.local/share/lutris/pga.db` kept its size and mtime (135168, 1795710700), `~/.local/bin/lutris-console` and
`~/.local/bin/lco-theme` theirs (60941304 and 45839224 bytes, mtime 1795794403), and `~/.config/lutris` does not exist.
Outside the hidden harness only `lco-theme check` and `conformance` ran, on the repo's themes. Nothing was installed.

### Clean-up

No second target folder was made, no target was copied, and no fixture was deleted (the phase's clean-up after the
install does that). In the scratch I deleted my own copies of source files (the trace's `*.pretrace` copies and the
mutation runner's `mut/*.keep`, 1.2 MB); the logs, reports and run copies stay, with the full gate's step logs copied
to `gate1-logs/` (2.1 MB in all). This worktree's target is
71 GB (66 GB of it `target/debug`, 12 GB of that incremental builds) and stays for the install's copy test; the Dev
folder holds 153 GiB in all at 08:38. No process of mine is left running.

### Open items of the gate

- **G-o1** Library at rest costs 2.475 ms of CPU per frame on base (aim 1.5); the looks 1.85 to 2.28.
- **G-o2** Focus moves 4.04 to 4.08 ms and scrolling 5.65 to 5.70 ms on base (aim 2.5); the looks 2.6 to 3.6 and 3.9
  to 4.9 ms. Base's scroll, orbit's scroll and one of handheld's do not fit one 240 Hz frame.
- **G-o3** A tab switch costs 7.2 to 7.3 ms at 58.4 to 59.0 fps on base (aim 4 ms at 59 fps), 7.0 to 7.4 ms at 58.1
  to 58.4 fps on handheld and flow; it does not fit one 240 Hz frame. Q-60 asks whether more speed work comes first;
  T-1 and S-26 measure it on your screen.
- **G-o4** Close to their limits, so a busy machine can fail them: the slice cases `apply_filter_result` 3.842,
  `open_library` 3.501 and `hide_one_game` 3.396 of 4 ms, and the rules bench's `pga_rebuild` 4.41 to 4.44 of 5 ms.
  The bench waits for the load to fall below 4 first.
- **G-o5** The GPU driver's mappings are 132 MB settled and 164 MB after the scroll (covers' before run 60); outside
  the console's code, not looked into.
- **G-o6** Still on the UI thread (phase 4 code, in no measured case): the 2 s library tick's stat of pga.db and the
  tracker's copy of the game list at each reload (`crates/lco-ui/src/main.rs`, `t.set_games(lib.games().to_vec())`).
- **G-o7** `Arc::make_mut` on the given-out keys and the interim set copies them on the UI thread when a running scan
  holds the same tables; a re-keying grows the alias and given-out tables by up to 5000 keys (made off the UI thread
  now, but never trimmed).
- **G-o8** A trim holds the allocator's arena locks up to 2.0 ms (covers' item 3); at 60 Hz no missed frame showed at a
  trim; at 240 Hz it is not checked (T-1, S-26).
- **G-o9** Carried, not looked into: wgpu's `MAPPABLE_PRIMARY_BUFFERS` warning (bench O-6); the hero request on every
  focus move (covers' finding for views); `ui_secret_env_masked` (`hub_tests_props.rs`) failed once in a full
  `cargo test -p lco-ui` run of the gate and passed alone three times and in the next full run (not related to this
  phase's code, not traced).
- Closed by the gate: views' items 1 to 3 (above); the frame bounds and the 54 fps floor (bench O-1, O-2); bench O-7
  once the full gate below has run (it runs `make bench` with no argument and `SLOW=1 make check-all`; the live S-26
  stays yours); the probe looks'
  `--bundled` line (G-9); `make api-doc` (G-10); the 6a migration text; the memory run on the merged tree; README's
  missing memory probe (now in `tests/bench/README.md`).

## Review (the phase lead's fix task, label pperf-fix, 2026-11-28)

The review of phase perf (label pperf-rv-safety) confirmed six findings: one medium, five low. All six are fixed,
each with a test that failed on the code before its fix; none is left open, so the phase perf section of your
checklist gets no "Known small issues" line. Logs and the mutation runs: `~/Dev/sandbox/lco-phases/pperf-fix/`
(`before-messages.log`, `mut/result.txt`, `mut/secret-result.txt`).

| Id | Outcome | What changed | Test |
|---|---|---|---|
| pperf-rv-safety-1 (medium): a reused Lutris id kept the old game's cover and hero | fixed | `viewwork::ArtCache` keeps each file with the fingerprint of the game it was found for (`Found`) and looks an id up again when the id holds another game; `ArtPath` carries that fingerprint; `Hub::art_arrived` drops a file found for another game than the one its id holds now, the guard `Bg::Image` has; `load_art` takes the checked fingerprint instead of making it again | `ui_reused_id_takes_its_own_cover` (new; Alpha is id 1, then Bravo): before the fix it failed with "the file found for Alpha was taken for Bravo (id 1)". With only the cache check removed it fails with "Bravo (id 1) took the cover file of the game that had id 1 before", with only the guard removed with the first message (`mut/M1.log`, `mut/M2.log`) |
| pperf-rv-safety-2 (low): a late demo cover answer landed on the real game | fixed | `ArtPath` carries the art epoch of its request; `Hub::art_arrived` drops a file found under an earlier epoch (the demo world before `adopt_real_world`) | `ui_demo_art_answer_dropped_after_the_switch` (new; the late answer is made by `viewwork::art_now` under the demo world and sent as `Bg::Art` after the switch): before the fix it failed with "the real game 1 (Same Game) took the demo world's cover". Its game 1 has the demo game's fingerprint, so only the epoch tells them apart: with the epoch check removed it fails the same way (`mut/M3.log`) |
| pperf-rv-safety-3 (low): `live-frames.sh` deleted fx/, themes/ and run.script* in any `--scratch` folder | fixed | `scripts/live-frames.sh` checks `--scratch` before anything else: a folder that holds files and no `.live-frames` mark, or a file, is refused (exit 2) and nothing in it is touched; a run writes the mark into the folder it uses; the help text and the exit codes say so | `live-frames-scratch-self-test` (new, `tests/lint/tools_selftest.sh`, so in `make lint`): an unmarked folder with files, named in full or as `.`, is refused with its files kept; a file is refused; a new, an empty and a marked folder pass the check (the run then stops at a theme folder without `lco/api.slint`, so nothing runs). It failed on the old script (both unmarked folders went through); with the not-a-folder check removed it fails (`mut/M5-no-folder-check.log`) |
| pperf-rv-safety-4 (low): the theme API header said 1.2 under a 1.3 API | fixed | `themes/lco/api.slint` line 1 says version 1.3, what 1.3 adds (`Library.selected-section-index` and `selected-in-section`) and the versions 1.0 to 1.3; `docs/themes/api-reference.md` regenerated; `scripts/gen-theme-api-doc.py` fails, also with `--check`, and writes nothing when line 1 names another version than `api-major`.`api-minor` or does not list every version up to it (`--src` for its self-test); item 9 of the 6a text above | `scripts/test-gen-theme-api-doc.py` (in `make check`): it failed on the old header ("does not name version 1.3"); two broken copies of api.slint (an older version, a short list) make the generator fail with and without `--check` |
| pperf-rv-safety-5 (low): one busy hook timer stopped covers of rows read away from the focus | fixed | the cover hook's zero timer is `arm_want_timer`, which arms itself again when the hub is busy, as `arm_step_timer` does | `ui_cover_hook_survives_a_busy_hub` (new; goes through the hook and its timer, not `want_read_covers`): before the fix it failed with "row 300's cover was never asked for: the hook's timer gave up on a busy hub"; with the re-arm removed it fails the same way (`mut/M4.log`) |
| pperf-rv-safety-7 (low): the flake of `ui_secret_env_masked` (G-o9) | fixed (tests only) | `ui_secret_env_masked` and `ui_props_pair_menu_pad` replace the game key by `<game key>` before they look for the secret "abc", as `ui_properties_log_masks_secrets` does | with every minted key made to hold "abc" (a mutant of `mint_key`), the old `ui_secret_env_masked` failed with "the secret left the form" and the new one passes; with the secret put into the pair's `error` field the new check fails (`mut/M6a-*`, `M6b-*`, `M7-*` logs). The confirm request of `ui_props_pair_menu_pad` holds no key today (its old check passed with those keys); it is masked so that a later field with the key cannot raise the same false alarm. G-o9's third point is closed: no secret leaked |

**Self-check** (lean mode):

- **Delivered:** the six fixes above and their tests; `docs/api.md` (the art guard, the hook timer); the 6a text's
  item 9. No feature and no look changed: a cover is shown for the same games as before, and only a file found for
  another game or the demo world is dropped.
- **No write to real Lutris or console data:** the new tests use temporary folders and fake deps; the new self-test
  gives `live-frames.sh` its own HOME, XDG folders and stand-in console and unsets the session bus, and stops it before
  it copies or starts anything. Every app run (the gate, the live-frames self-test) went through
  `tests/bench/run-hidden.sh`; outside it only cargo's tests and clippy, the generator and the self-tests ran.
- **No file, database or network work on the UI thread:** the UI thread gains one fingerprint (a short `format!`)
  per arriving cover file and per selected game; the cache's lookups and stamps stay on `lco-view`
  (`ui_art_no_ui_thread_io` passes).
- **No panic on bad input:** a file for a gone id, another game or an old epoch is dropped with a line in the hub's
  event log; a busy hub gets the timer again.
- **No made-up value, no key:** nothing new is shown; no key anywhere.
- **Every shipped theme draws every screen:** no theme file changed except api.slint's comment line.
- **Focus and B:** no navigation changed.
- **Each new test fails with its code broken:** the mutants above (`mut/run.py` and `mut/secret_demo.py` restore each
  file with a new mtime, so cargo builds it again).

**Check.** `make JOBS=6 check-all` at 699e648 (the commit with the table above; this paragraph is added after it in a
record-only commit), 09:52 to 11:18, with `WAYLAND_DISPLAY` and `DISPLAY` unset and nothing of mine running beside
it (`gate.log`, `gate-logs/` in the scratch): **CHECK-ALL PASS**, all 25 steps green in 5202 s of steps (87 min).
Seconds: check 1031 (fmt, both clippy runs, the workspace's tests with `LCO_REQUIRE_SANDBOX=1`: 75 test binaries, 2319
passed, 0 failed, 22 ignored, the three new tests among them), lint 105 (42 PASS lines, `live-frames-scratch-self-test`
among them), helper-test 44, run-hidden-test 16, e2e 101, e2e-startup 165, e2e-library 23, e2e-themes 74, e2e-ext 103,
e2e-focus 31, e2e-phase4 588 (34 passed), nested-activate 17, input-idle 46, golden 1947, golden-api 136, golden-real
239 (every picture 0 px; `git status` was clean after the run, nothing was re-blessed), theme-check 48, release 99,
install-test 14, core-readback 9, core-integration 89, api-doc 0 (with the new header check), check-docs-strict 1,
bench 276 (every harness PASS, no `self-watch` line), ids 0 ("all 669 required ids ran; no baseline allow line is
left"). Not run: `SLOW=1` (the probe looks' frame benches); no theme file changed but api.slint's comment line.

The frame bench of base (the cover path changed), from the gate's bench step: run A `home_rest` 0.825,
`library_rest` 2.442, `focus_moves` 4.014, `scroll` 5.645 and `tab_switch` 6.923 ms of CPU per frame at 58.71 fps;
run B `first_frame` 627 ms, RSS 499, 563 and 625 MB, idle 0.033 % of a core on Home and on the Library. Each case is
inside the range of the gate's three base runs above or up to 1.3 % under it, so the fingerprint per arriving cover
file costs nothing measurable. Headless: `bench_ui_slice_5000` at most 3.685 ms (`apply_filter_result`),
`open_library` 3.458; `selection_change` 0.679; `bench_open_library` 10.899; `pga_rebuild` 4.38 of 5.

Outside the gate: `tests/live/selftest.sh live_frames_script_reports` (the hidden run of `live-frames.sh` on a
300-game fixture, the spec's bench suite) passed at 11:19: its first run marks its folder, the later runs reuse it.

**User data.** The listing of the four lutris-console user folders, pga.db, the two installed programs and
`~/.config/lutris` (names, sizes and mtimes, no file opened; `userdata.sh`) at 09:51 and 11:19: the same. Nothing was
installed.

**Clean-up.** No second target folder, no target copied, no fixture deleted (the phase's clean-up after the install
does that). The mutation runners' `.keep` copies are gone; the scratch holds logs and scripts (under 1 MB). This
worktree's target is 71 GB and stays for the install. No process of mine is left running.

## After the install (2026-11-28, label pperf-after-build)

Two fixes of the installed speed build 010e970, on branch `phaseperf-after`. Logs, the mutation runs and the probes:
`~/Dev/sandbox/lco-phases/pperf-after-build/` (`fail-first/`, `mut/`, `probe/`).

### Fix 1: B from a game's page in a grouped Library came back on another game

**The cause.** In 535f307 a page's lists were built on the UI thread before the page opened. Since phase perf they come
from `lco-view` a little later, so on B (or Home's Library entry) the Library page opens while the hub still holds the
lists of the page that was left: the game page's, which are never organized (name order, no sections). Base's Library
page puts its grid on `Nav.recall("library")` when it opens (`init` in `themes/base/screens/library.slint`), and the
grid reports that index back (`changed current` calls `Nav.remember`). 010e970 read the index against the lists it
held, so it remembered the game at that index of the game page's list, and when the view came, `follow_ring` put the
ring on that game. Only a Library whose order differs from the game page's shows it: grouped, filtered, or sorted by
the engine. Reproduced with the installed release build on a synthetic fixture grouped by runner (marked 901010, came
back on 901040; then 901028 came back on 901020). A debug build hid it: there the game page's own lists were not in yet
when the script pressed B, so both pages held the same lists.

**The fix** (`crates/lco-ui/src/hub.rs`, `Hub::theme_remember`):
- While a Library-type page (`library`, `collection`, `hidden`) that just opened waits for its view (a `FollowRing` is
  queued and the worker has not given up), `Nav.remember` for such a screen changes nothing; the hub notes it in its
  event log ("the page's view is on its way"). `follow_ring` puts the ring on the remembered game when the view is
  applied, as 535f307 did.
- `follow_ring` then pushes the index even when it is the value pushed last (`ApiHost::forget`): the grid wrote its
  own index into the two-way `Library.selected-index` meanwhile, and the host's cache would have skipped the push (seen
  after a library reload while the game page was open: the theme stayed one place off).
- Otherwise `Nav.remember` reads its index in the rows the theme's model shows (`ApiHost::view_key_at`,
  `LazyRows::key_at`), as `Library.select(i)` does since phase perf; between two steps of an apply they are not the
  hub's list yet. 010e970 read the hub's list.

**What was checked** (each place where a position becomes a game or a game a position, against 535f307):

| Place | Result |
|---|---|
| `Nav.remember` on a page that opens (B, `Nav.go`, Home's Library entry) | the bug; fixed above |
| `follow_ring` (B, go) | as 535f307, plus the forced push |
| `select_index`, `list_id_at`, `select_at` | the same list as 535f307 (the hub's), read by id instead of a copied list |
| `Library.select(i)` (`select_shown`) | reads the shown rows, right between apply steps; unchanged |
| `select_in`, `refocus`, `pick_focus` (grouped view, filter, sort, search, hide, unhide, Undo, reload) | same logic on the new list type; `select_in` also pushes the section fields of API 1.3 |
| `TabSelected` (a tab switch) | runs when the tab's view is applied, as 535f307 ran it after its inline rebuild. The grid's `Nav.remember(0)` before that is filed under the old tab's view, which nothing reads after the switch. This row said "no difference a user can see, no change": wrong (the review, pperf-after-review-1 below). When the place the hub selects has the index it pushed last, the push was skipped and base's grid stayed on the first card, where `pick-tab` puts it: A opened that card and B came back on the selected game. Fixed: the push is forced, as in `follow_ring` |
| `resolve_by` in `apply_view` (the place kept across a rebuild) | the same rule as 535f307's `resolve`, by key |
| `want_focus_covers` | pictures only, no selection |
| Categories (a collection page) and the Hidden view | base does not restore `Nav.recall` there, so base never met the bug; a theme that does would, on a collection page whose id is also the Library's selected tab (Favourites) with an engine sort. Fixed by the same rule; the Hidden view's id never names a tab, so it was right in 010e970 too |
| A collapsed section | covered by the grouped test |

**Tests** (each run first against 010e970's logic, `fail-first/hub-tests-010e970-logic.log`; the first five also on
the 010e970 tree itself, `fail-first/hub-tests-on-010e970.log`):

| Test | Failed before the fix with |
|---|---|
| `ui_back_to_a_grouped_view_keeps_the_game` (grouped by runner, two games, then a collapsed section) | Echo instead of Bravo |
| `ui_back_to_a_filtered_view_keeps_the_game` | Charlie instead of Echo |
| `ui_library_from_home_keeps_the_game_of_a_sorted_view` | Echo instead of Foxtrot |
| `ui_back_after_a_reload_tells_the_theme_the_new_place` | Echo instead of Foxtrot; with only the `forget` line removed, the theme told 5 instead of 6 (`mut/m4.log`) |
| `ui_remember_reads_the_shown_rows` | the hub's game at 245 instead of the shown one |
| `ui_back_to_a_collection_page_keeps_the_game` (Favourites tab and collection, sorted by platform) | Echo instead of Foxtrot |
| `ui_back_to_the_hidden_view_keeps_the_game` | a guard, not a regression: passes on 010e970 (see the table above) |
| e2e, `tests/e2e/library.sh` second run: Library grouped by runner, B from two game pages, every list answer held back 400 ms | with the rule off (`mut/e2e-m2.log`) and with 010e970's logic (`mut/e2e-m1.log`): 901010 came back on 901040 and 901028 on 901020, as the installed build did, and "view is on its way" is missing |

With the new rule alone switched off (`if listed && opening && false`), the grouped, filtered, from-Home, reload and
collection tests fail (`mut/m2.log`); with the shown-rows read alone off, `ui_remember_reads_the_shown_rows` fails
(`mut/m3.log`).

**The test hook.** For the e2e run the page must open before its lists every time: `LCO_E2E_VIEW_DELAY_MS` (read only
in a `--script` run, 1 to 10000 ms, `app::view_delay` and `Deps::view_delay`) makes `lco-view` hold every list answer
back that long, and the run logs `test hook: view answers held back N ms`. The grouped run waits for the game page's
own lists (`wait sections 0`) before B, and checks the hub's "view is on its way" line, so it fails if the race did not
happen. Tests: `ui_view_delay_hook_holds_the_answer_back` (failed with the sleep removed: the answer came at 6 ms,
`mut/h1.log`), `the_view_delay_hook_needs_a_script_run` (failed with the gate removed, `mut/h2.log`), and
`tests/e2e/startup.sh` run `hook` now also checks that a start without `--script` never arms it.

### Fix 2: the boot guard counts a start as good once it has run 30 s

`GOOD_AFTER` in `crates/lco-ui/src/app.rs` is 30 s, was 120 s; the conditions are the same (focus delivered, the loop
heartbeat ticking, a frame drawn since the theme was built where the renderer reports frames). The timer moved into
`app::good_start_timer` so a test can run it; nothing else changed: two unfinished starts in a row start `base` (or
safe mode for `base`), the clean exit and the SIGTERM, SIGHUP and SIGINT paths, the 30 s watchdog and the boot report.
Your Alt+F4 (kill -9) is untouched: a start you kill before the first good tick still counts as unfinished, one you
kill later does not. A theme that hangs or crashes on its first frame is still caught: a crash ends the run before the
tick, and a stuck UI thread runs no timer, so the watchdog aborts it with the record still there.

Tests: `the_boot_guard_counts_a_start_as_good_after_30_s` (record there at 29 s, gone at 31 s, verdict `good`, timer
stopped; with `GOOD_AFTER` back at 120 s it fails, the record still there at 31 s, `fail-first/guard-test-at-120s.log`),
`the_boot_guard_keeps_the_record_of_a_theme_without_focus` (no focus: `kept-no-focus`, record kept, two such starts
then give `base`). The existing ones pass: `boot_guard_sequence`, `startup_with_boot_guard_uses_base_after_two_unfinished_starts`,
the two-starts runs 5 and 6 of `tests/e2e/themes.sh`. The production run of `tests/e2e/startup.sh` waits for the good
tick 60 s at most (was 150 s, its run limit 150 s, was 240 s); the good line came 32 s after the start, and the whole
step took 75 s instead of about 2 min 50 s.

Changed with it: `crates/lco-ui/src/e2e.rs` (the `wait boot-guard` help), the module text of
`crates/lco-themes/src/boot_guard.rs`, `docs/phase3-spec.md` (the old text kept, a dated note), `docs/themes/guide.md`,
`docs/final-round.md` (S-7 now also checks two starts closed at about 40 s, S-25's time, the defaults table, Q-61, the
totals), `docs/phase4/realrun.md` and `docs/phaseperf-spec.md` (dated notes), `docs/api.md`. Left as they are: the
hardening records (`docs/hardening/`, r6-ST-2 and the round 2 rows) and `ledger-snapshot.json`, which say what was true
in their round. `tests/install-test.sh` never waited for the tick (its 120 s is a run limit; its production run quits
after a few steps), so it is unchanged.

### Defaults chosen

- **A-1** `NO_FRAME_GOOD_TICKS` stays 3 ticks, so a renderer that reports no frames (an occluded or powered-off output)
  is forgiven at 90 s instead of 6 minutes; Q-61 asks.
- **A-2** The rule that drops `Nav.remember` covers all three Library-type pages, not only `library`: on the other two
  the index names no game of the held lists either.
- **A-3** S-7's time goes from 6 to 7 minutes (the 40 s closes added, the silent theme's wait cut to 1 minute); the
  totals follow.

### Self-check (lean mode)

- **Delivered:** both fixes with tests that failed first, the hidden grouped run and its test hook, the docs named
  above and this section.
- **No write to real Lutris or console data:** the unit tests use temporary folders, `OrgWorld` and fake deps; every
  app run went through `tests/bench/run-hidden.sh` on a fixture with the marker. The installed release build was only
  run that way, on a synthetic fixture in the scratch, to reproduce the bug. The user-data listing did not change
  (below).
- **No file, database or network work on the UI thread:** `Nav.remember` reads one row of the shown model, in memory;
  the hook's sleep is on `lco-view`, and only in a `--script` run with the variable set.
- **No panic on bad input:** an index past the shown rows names no game, and only the index is remembered, as before.
- **No made-up value, no key:** nothing new is shown; no key changed.
- **Every shipped theme draws every screen:** no theme file changed.
- **Focus and B:** the fix: B goes back to the same game in a grouped, filtered, sorted or collection view, and the
  theme is told its index.
- **Each new test fails with its code broken:** the tables above.
- **Frame cost:** no screen, theme or model path changed (a page that opens gets one more push of `selected-index`), so
  the frame bench was not run.

### Check

At 09e5394 (both fixes), with `WAYLAND_DISPLAY` and `DISPLAY` unset and nothing of mine running beside each step
(logs in `suite/` and `check.log` of the scratch):

| Command | Result |
|---|---|
| `make JOBS=4 check` | exit 0 in 17 min: fmt, both clippy runs, check-docs and the self-tests, the workspace's tests with `LCO_REQUIRE_SANDBOX=1` (75 test binaries, 2330 passed, 0 failed, 22 ignored) |
| `make e2e-startup` | STARTUP E2E PASS in 78 s; the good line 32 s after the start |
| `make e2e-library` | LIBRARY E2E PASS in 44 s; the grouped run kept 901010 and 901034, "view is on its way" both times |
| `make e2e-themes` | THEMES E2E PASS in 74 s (the boot guard runs 5 and 6) |
| `make e2e` | E2E PASS in 102 s |
| `make e2e-focus` | FOCUS E2E PASS in 47 s |
| `make e2e-phase4` | 34 passed, 0 failed in 583 s (grouping, the Hidden view, categories, tabs, the ways in) |
| `make golden-api` | 0 px on every sheet, 134 s |
| `make golden-real` | PASS, 249 s |
| `make golden` | PASS in 33 min: the self-tests, then `--twice`, every scenario 0 px |

`git status` was clean after the goldens: nothing was re-blessed. Not run: the rest of `check-all` (lint, helper-test,
e2e-ext, nested-activate, input-idle, bench, theme-check, release, install-test, core-readback, core-integration, ids).

**Not verified:** your desktop. B in your grouped Library on the installed console, and the boot guard with your
Alt+F4 (S-7 and S-25 say what to look at). The hidden run forces the page to open before its lists with the hook; on
your machine the release build did that by itself. The fixed release build was not run (the e2e runs the debug build).

### Open items (found, not fixed)

- **A-o1** In a grouped view base cuts the top side of the focus ring of a card in a section's first row; 535f307 does
  the same (its grouped pictures in `probe/out-old1/` fail `tests/e2e/focus-ring.py` on the top side). The grouped run
  does not run that check for this reason.
- **A-o2** Between B and the page's view (a few ms in a release build, 400 ms with the hook) the Library page shows the
  game page's list, flat. A key pressed then moves on that list, and `follow_ring` then puts the ring back on the
  remembered game. 535f307 had no such moment: its lists were built before the page opened.
- **A-o3** `Library.select(i)` on a row whose game a reload removed, between two steps of that apply, selects the gone
  game at the index the theme gave (`select_shown` falls back to `i`) until the next refocus. Rare; the same in 010e970.

### User data

The listing of the four lutris-console user folders, pga.db, the two installed programs and `~/.config/lutris`
(names, sizes and mtimes, no file opened; `userdata.sh`) at 17:12 and 18:26: the same. Nothing was installed.

### Clean-up

No second target folder, no fixture deleted (the phase's clean-up after the install does that). The mutation copies
of `hub.rs`, the extracted 535f307 sources and the copy of the 535f307 binary in the scratch are deleted; the logs,
scripts and pictures stay. No process of mine is left running.

### Review (label pperf-after-fix, 2026-11-28)

The review of this section (label pperf-after-review) confirmed one finding, a medium one. It is fixed, with tests that
failed on 6c25f2f; nothing is left open. Logs, the mutation run and the pictures:
`~/Dev/sandbox/lco-phases/pperf-after-fix/` (`fail-first/`, `mut/`, `shots-fixed/`, `suite/`).

| Id | Outcome | What changed | Test |
|---|---|---|---|
| pperf-after-review-1 (medium): after a tab switch in a flat Library, A opened another game than the selected one and B came back on the selected one | fixed | `Hub::run_after`, `AfterView::TabSelected`: after it selects the D82 place it forgets the value pushed last for `Library.selected-index` (`ApiHost::forget`, as `follow_ring` does), so the index goes out even when it is the one pushed last. Base's `pick-tab` puts its grid on the first card after `select-tab-id`. When the place had the index pushed last (the focused game at the same index in both tabs, or, at the old index, a game the old tab does not list), the push was skipped: the ring stayed on the first card while the hub's selection and the tab's memory named the other game. The ring now goes to the selected game, as it did in both builds when the index changed. 535f307 also left the ring on the first card in this case, but filed that card as the tab's place, so B came back on it. The `TabSelected` row above and `docs/api.md` are corrected | `ui_tab_switch_to_the_same_index_moves_the_theme` (Bravo at 1 in All and in Favourites) and `ui_tab_switch_to_the_game_at_the_old_index_moves_the_theme` (Delta at 1 in Favourites, then Recent, where Alpha is at 1; first a switch to a new index, which was right before). On 6c25f2f both failed with "B came back on another game than A opened: after the switch the theme was told 0" (Alpha opened, back on Bravo; Charlie opened, back on Alpha; `fail-first/hub-tests-6c25f2f.log`). e2e, `tests/e2e/library.sh`, first run: a click on Tab: Recent with Blue Harbor (900003) at 2 in All and in Recent, then base's counter (`expect drawn 3 / 6`: the grid's own index, which the other checks do not read), A (`game-is-marked`) and B (`selection-same`, the counter again). On 6c25f2f `game-is-marked` (900001 opened) and `selection-same` (back on 900003) failed (`fail-first/e2e-library-6c25f2f.log`; `fail-first/shots-6c25f2f/tab-click.png` has the ring on Bench Sleeper at 1 / 6); with only the `forget` line removed the counter check after the switch failed too (`mut/e2e-library-no-forget.log`) |

The second unit test also shows where the review's second case ends: when the old tab lists the new place at another
index, the hub's push before the splices names that index and the one after them the new index, so the theme followed
(from All, Bravo at 1, to Recent, Alpha at 1, was right on 6c25f2f).

**Defaults chosen:** none. The ring after a tab switch goes where D82 (spec 6.0) puts the selection.

**Self-check** (lean mode):

- **Delivered:** the fix, its two unit tests and the e2e step; the `TabSelected` row above, `docs/api.md`, the
  comments of `tests/e2e/library.sh` and of the Makefile's `e2e-library`.
- **No write to real Lutris or console data:** the unit tests use `OrgWorld`'s temporary folders and fake deps; every
  app run went through `tests/bench/run-hidden.sh` (the make targets) on fixtures with the marker.
- **No file, database or network work on the UI thread:** one entry leaves the host's map of pushed values per applied
  tab view.
- **No panic on bad input:** nothing new is read; forgetting a value that was never pushed does nothing.
- **No made-up value, no key:** nothing new is shown; no key.
- **Every shipped theme draws every screen:** no theme file changed. The probe looks do not move their grid on a tab
  switch, so the forced push sends them the index they already hold.
- **Focus and B:** after a tab switch the ring is on the selected game, A opens it and B comes back on it.
- **Each new test fails with its code broken:** the table above.
- **Frame cost:** no screen, theme or model path changed (at most one more push of `selected-index` per tab switch), so
  the frame bench was not run.

**Check.** At 608356d (the fix, its tests and the table above; this paragraph is added after it in a record-only
commit), with `WAYLAND_DISPLAY` and `DISPLAY` unset and nothing of mine running beside each step, 19:29 to 20:40 (logs
in `suite/` of the scratch):

| Command | Result |
|---|---|
| `make JOBS=4 check` | exit 0 in 17 min: fmt, both clippy runs, check-docs and the self-tests, the workspace's tests with `LCO_REQUIRE_SANDBOX=1` (75 test binaries, 2332 passed, 0 failed, 22 ignored; the two new tests among them) |
| `make e2e-startup` | STARTUP E2E PASS in 76 s |
| `make e2e-library` | LIBRARY E2E PASS in 51 s; the tab click: 3 / 6, A on 900003, B back on it (58 PASS lines in the long run) |
| `make e2e-themes` | THEMES E2E PASS in 74 s |
| `make e2e` | E2E PASS in 102 s |
| `make e2e-focus` | FOCUS E2E PASS in 31 s |
| `make e2e-phase4` | 34 passed, 0 failed in 582 s |
| `make golden-api` | 0 px on every sheet, 130 s |
| `make golden-real` | PASS, 237 s |
| `make golden` | PASS in 32 min: the self-tests, then `--twice`, every scenario 0 px |

`git status` was clean after the goldens: nothing was re-blessed. Not run: the rest of `check-all` (lint,
helper-test, e2e-ext, nested-activate, input-idle, bench, theme-check, release, install-test, core-readback,
core-integration, ids).

**Not verified:** your desktop: LB, RB or a click on a tab, then A and B, on the installed console (the hidden run
clicks with the pointer in a nested session). The release build was not run (the e2e runs the debug build).

**User data.** The listing of the four lutris-console user folders, pga.db, the two installed programs and
`~/.config/lutris` (names, sizes and mtimes, no file opened; `userdata.sh`) at 19:27 and 20:40: the same. Nothing was
installed.

**Clean-up.** No second target folder, no target copied, no fixture deleted (the phase's clean-up after the install
does that). The mutation copy of `hub.rs` is deleted; the logs, scripts and pictures stay (2.5 MB). This worktree's
target is 37 GB and stays for the install. No process of mine is left running.
