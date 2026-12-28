> Historical: describes the old Hub host and themes deleted 2026-12-19; copy in ~/Documents/Foyer-shelved-themes-reference

# Phase perf, part views (spec 8.3)

_2026-11-28, label pperf-views. Branch `phaseperf-views`, cut from `phaseperf` at a601d75 (`phaseperf` has not moved since). Lean process: this record and its Self-check replace a review. Everything below ran hidden, on fixtures, with `nice -n 15` and at most 3 jobs._

## 1 What was built

1. **`crates/lco-ui/src/viewwork.rs`, the thread `lco-view`** (`viewwork::Worker`, started on first use the way `query::Worker` is). A `ViewReq` goes in: generation, route and tab (`TabDef`), sort and direction, the grouping (`GroupReq`: none, a phase 3 mode, the engine's sections with the collapsed ids, or cleared), the search text, show-hidden, the engine's list with organizing on (`OrgReq`), the selection and its index, the selected section's id, the lists shown last as diff bases (`Bases`), `Deps::cover_of`, the art epoch, a reload flag, and an `Arc<Lib>` snapshot (the library with an index by id) with the row context (`RowCtx`: identity, stale categories, badges, run states, the clock). A `ViewOut` comes back on the hub's queue (`Bg::View`): a `ViewList` for `Library.games`, each section, Home's recent games, the favourites and the search results; the counts (visible, Hidden, each tab, each Lutris category); where the selected game is (`sel_index`, `sel_section`); the cover files near the focus with their modification times (`ArtPath`); the held art files that changed on disk. Only the newest queued request is built; an answer older than the last request sent is dropped (`ViewState::dropped`). The builders of `Hub::rebuild` moved there unchanged in what they compute: `visible`, `home_games`, `hidden_count`, `search_games`, `view_games`, `rows` (with `games_of_tab` and `tab_counts`). Each calls `ViewStats::builder()`: `debug_assert!(!uithread::is_ui())` and a call counter (`calls`, `on_ui`, `rows`, `rows_ui`, `compared`, `views`, `lookups`, `lookups_on_ui`, `stamps`, `stamps_on_ui`). Cover lookups and file stamps run there too (`ArtCache`, `ArtReq`, `Worker::send_art`, `send_recheck`). `build_now`, `art_now` and `recheck_now` serve `Deps::view_inline` (tests, `--snapshot`) on a scoped thread named `lco-view` when the caller is the UI thread. A worker that panics ends its thread (`serve` catches the panic); the hub starts it once more with a warning (`ViewState::restarted`), a second death leaves the shown lists (`gave_up`).
2. **`ViewList`** (`crates/lco-ui/src/api/lazy.rs`): `ids`, `rows` (built on the worker, no picture), `revs` (FNV-1a over every field of the row), `pos` (by id), `key_pos`, `version` (ids and revisions), `order` (ids only), `compared` (revisions compared), and `diff` against the list of the same slot shown last: `Diff::Splices { base, splices }` of `Remove`, `Insert` and `Change` runs (at most one moved row), or `Diff::Reset` for a reorder, more than `MAX_SPLICES` (64) splices or no base.
3. **`LazyRows`** (`api/lazy.rs`): a `slint::Model<Data = Value>` over a `ViewList`. `row_data(i)` builds row i's value when it is read (`RowSource::value`), with the cover the art store holds at that moment; a read that finds no cover asks for it (`RowSource::take_wanted`). `begin(list)` answers `Same` (the version shown: nothing), `Steps` (a diff from the shown version: the splices wait for `step()`) or `Reset` (one `reset()`). `step()` applies one whole splice and sends its row notifications; when the last one is applied the model reads the new list (`settle`). `patch` and `patch_view_id` notify one row through the positions. `Library.games`, `recent`, `favourites`, the Search results, the Hidden view and every section's `games` are `LazyRows` (`GameList::View`); `groups` and `shelves` keep a section's `LazyRows` while its id stays (`SectionsView`). The mock and `HubLite` keep plain rows (`GameList::Plain`).
4. **`api/host.rs` and `api/fill.rs`:** `set_game_list` / `set_view_games` and `set_view_sections` return at once when the version is the one shown (compared in O(1); `list_skips`); `patch_game` reaches view lists through their positions; `group_push` compares one revision per row, not 20,000 rows (`row_compares` counts it). `apply_steps(over)` runs the pending splices of every model until `over()` says the step is full; `view_pending`; `set_selection_index`, `set_section_selection` and `sync_selection` put `selected-index`, `selected-section-index` and `selected-in-section` where the shown models hold the selected game. `keyed.rs` is unchanged: its `patch_keyed` still serves the keyed lists of values (tabs, collections); the keyed diff of game lists is `ViewList::build`, on the worker. Found by the slice bench: a plain or keyed list pushed from the same rows as its last push builds no values (`ApiHost::sources`, `source_skips`).
5. **The hub** (`hub.rs`, `hub_*.rs`): `rebuild()` builds a `ViewReq` and sends it (`send_view`), or builds it at once with `Deps::view_inline`. `drain()` applies a `ViewOut` (`apply_view`: the lists, counts, tabs, the selection by id, the art near the focus) and the models begin to show the new lists. `select_index(i)` and `Library.select(i)` read the id at `i` (`list_id_at`, `ApiHost::view_id_at`) and build no list. `Library.selected-index` follows the selected game by id after each apply. The art store's keep set reads the current `ViewList`. Found by the slice bench: the tab list is built once per change of what it is made of (`organize::TabMemo`; a category tab carries `TabCat`, the registry id and the pga.db name, not the whole registry row with its member keys), and `org_recent_view` reads it once instead of twice. A tab's count comes from the answer by tab id (`ViewOut::tab_ids`); a tab that came since the request shows no count. A tab press marks the tab at once (`mark_active_tab`; the list follows with the answer).
6. **The step meter** (`Hub::step_open`, `step_close` around `pump`, `drain`, `view_continue` and, in `e2e` builds, `Hub::metered`): `view_steps` applies whole splices until the running UI-thread step has worked `STEP_BUDGET` (3 ms, counted from the start of the step; at least one splice per step), then arms a zero timer (`arm_step_timer`, armed again when the hub is borrowed) whose `view_continue` is the next step. The selection indices are pushed in the step that moves the selected game. `Deps::meter` is the clock (a fake one in the tests), `Deps::step_budget` is `Some(STEP_BUDGET)` in the app and the bench and `None` (everything at once) in `Deps::fake()`. `ViewState` counts `steps`, `busy` and `longest`.
7. **`crates/lco-ui/src/art.rs`**, moved out of `hub.rs` (covers, heroes, their age, files and sizes, the requests on their way; `hold`, `trim`, `drop_games`, `forget_unanswered`, `wanted`): `ART_BUDGET_BYTES` (96 MiB, width x height x 4 per held picture) for everything outside the keep set (the selection, 12 games before and 36 after the focus in the current list, Home's first 24), oldest first; heroes also at most `HERO_CAP` (6) outside it; the keep set is never dropped. `Deps::cover_of` and the file stamps run on `lco-view`; the checks of `drop_changed_art` run there on a reload (`ViewReq.reload`, `recheck`).
8. **Theme API 1.3** (3.3): the exact text in `themes/lco/api.slint` (`api-minor: 3`, `Library.selected-section-index` and `Library.selected-in-section`), `lco_themes::vocab::API_MINOR` = 3, `LibraryState::selected_section_index` / `selected_in_section` pushed with `groups` and `selected-section` (`fill.rs`), their values in `api/mock.rs` and in `crates/lco-themes/src/mock.rs` (beside `selected-section`, consistent with it), `themes/_golden-api12/members-1.2.txt` (the 1.2 snapshot), `themes/_golden-api13/` (reads the two members), `docs/themes/api-reference.md` regenerated (`scripts/gen-theme-api-doc.py --check` passes).
9. **`crates/lco-ui/src/bench.rs`:** the bench id `bench_ui_slice_5000` (nine cases, the p95 of the longest UI-thread step of each run, 4 ms); the phase 4 cases time the UI-thread work after the workers' answers (the sum of the step meter's steps; the wait is not timed; `STUCK` still fails a run after 20 s); `group_push` on view lists at 2.0 ms. Section 4 says what each case measures.
10. **`docs/api.md`:** the section "Phase perf: the views part": the UI thread, `lco-view`, the art store, what is unchanged, the new API and 1.3.

Phase 4 tests changed only in types (fields now in an `Arc`: `ident`, `cats_stale_ids`; `c.set_lib(..)` for `c.lib = ..`; `(*old_list).clone()`) and two `OrgWorld` rigs set `view_inline = true`; no assertion changed.

## 2 Reuse

- `query::Worker` (`crates/lco-ui/src/query.rs`, phase 4): the start, the channel and the "newest request wins" of `lco-view` follow it (spec 8.3 (1)).
- `uithread::mark_ui` / `is_ui` (`crates/lco-ui/src/uithread.rs`, phase 4): the builders' and lookups' assertions.
- Slint 1.19.0 library API (GPL-3.0, pinned): `slint::Model`, `ModelNotify` (`row_added`, `row_removed`, `row_changed`, `reset`), `ModelRc`, `VecModel` for the section headers. Spec section 2: Slint issue 12481 (the maintainers' advice for big grids: rows over a custom model) is the same idea as `LazyRows`.
- The kinds of change of phase 4's `api/keyed.rs` `patch_keyed` (an insert, a removal, a changed row, one moved row; a reorder is one reset): `ViewList::build` makes the same kinds of splices on the worker, from revisions instead of value compares.
- FNV-1a as `crates/lco-ui/src/identity.rs` already uses it (`fnv`), for revisions and versions.
- The list builders and the art functions were moved from `Hub::rebuild` and `hub.rs`, not rewritten.

## 3 Tests, and how each failed with its code broken

Every test below passes on this branch (`cargo test -p lco-ui`: 979 passed, 4 ignored, and 10). Each was run once with the named hunk broken (applied by a script, the file restored from git after each run; logs `mutations.log`, `mutations2.log` in the scratch folder):

| Test | Checks | Hunk broken | How it failed |
|---|---|---|---|
| `ui_selection_no_list_work` (`hub_tests_views.rs`) | 48 Right/Down presses on 5000 games: no builder call, no row built or compared, no list written | `select_at` calls `rebuild()` | "a focus move did list work" (10 views, 93 builder calls, 50,090 rows built) |
| `ui_view_off_ui_thread` | filter, sort, group-by, search, tab, reload: each answered by `lco-view`, `on_ui` stays 0 | `rebuild` calls `req.hidden_count()` on the UI thread | the builder's assertion: "a list builder ran on the UI thread" |
| `ui_lazy_rows_on_demand` | 72 reads build 72 rows; after a rename 48 more build 48 | the new model reads every row | "rows were built before a read" (5010) |
| `ui_list_version_skips` | refresh, refresh and a rebuild with nothing changed: no write, no compare, 18 lists skipped | `LazyRows::begin` without its same-version answer | "a model was written" (games, recent, favourites, results reset) |
| `ui_row_rev_diff` | a rename: 4 row writes, 0 resets, no row compare; other sections compare 0 revisions | the diff ignores revisions | 4 resets where 0 were allowed |
| `ui_stale_view_dropped` | an old answer, before or after the newer one, is dropped | `apply_view` without the generation check | "the older answer was not dropped" |
| `ui_apply_slices` | fake clock 1 ms a splice: 1 to 3 splices a step, shown rows match the splices, `selected-index` follows, no step over 3 ms | `view_steps` never ends a step | "1 steps for 19 splices of 1 ms each" |
| `ui_grouped_position` | `selected-section-index` / `selected-in-section` through group, regroup, collapse, reload, ungroup | `section_position` off by one | "grouped by runner: (1, 1) do not name g1-..." |
| `ui_art_no_ui_thread_io` | no `cover_of` call on the UI thread through selects, reads, sort, reloads | art lookups inline on the UI thread (two hunks) | "a cover lookup ran on the UI thread" |
| `ui_cover_resolved_at_read` | a read wants its cover; after a trim the row shows no cover and wants it again; it comes back | `RowSource::value` does not ask | "never: the cover of row 100" |
| `a_dead_view_worker_is_started_again_once` | a worker that panicked is started once more and answers | the restart does not send | `gave_up` set after the restart (`assert!(!c.view.gave_up)`) |
| `ui_tab_list_built_once_per_change` | ten reads build nothing; each of nine changes (rename, off the strip, gone, pga.db name, new row, row gone, playlist pinned, renamed, unpinned) builds once and gives a fresh build's list | no memo / the memo ignores names | "read ten times, built again" (12 vs 2) / "after a rename: not the list a fresh build gives" |
| `ui_tab_counts_by_id` | a tab that came after the request shows no count; the next answer counts it | counts taken by place | "a count for Gamma" (`has_count` true, Beta's place) |
| `ui_tab_press_marks_the_tab_at_once` | `active-tab` names the pressed tab before the answer | no `mark_active_tab` | `active_tab` 0, not 1 |
| `ui_views_with_0_and_1_games` | 0 and 1 games: sort, group, ungroup, tab, reload, a press past the end, search | a press past the end selects id 0 | "0 games: the selection" |
| `a_list_pushed_from_its_last_rows_is_skipped_and_a_change_still_lands` (`api/host.rs`) | the same rows again: skipped; a changed row and a change back reach the theme's model | no skip / a skip that compares only lengths | "the same rows again were not skipped" / the model kept "Cat 7" |
| `ui_art_budget_bytes` (`art.rs`) | a focus walk over 5000 covers (264x352) and a hero every 50 games: the keep set and Home's 24 are never dropped, the bytes outside stay at most 96 MiB, at most 6 heroes outside, the budget stays used | `trim` ignores the byte budget | "100881408 bytes outside the keep set at game 295" |
| `a_dropped_cover_is_wanted_again_and_a_held_one_is_not` | a held cover is not asked for, a dropped one is | `wanted` ignores held covers | "a held cover asked for again" |
| `a_row_is_the_game_the_old_row_builder_made` (`api/lazy.rs`) | every field of a row reaches its own field of the game | `playtime_text` takes `last_played_text` | `(3600, 99, "yesterday", "yesterday")` |
| `revisions_follow_every_field_and_versions_follow_ids_and_revisions` | each of 21 fields alone changes the revision; versions and order | `rev` skips `store` | "store" |
| `splices_turn_the_shown_list_into_the_new_one` | the shown ids after every splice match the splices' meaning | an insert of 3 rows in reverse order | "after splice 1 of [Insert { at: 2, from: 2, n: 3 }, ...]" |
| `more_than_64_splices_are_one_reset` | 200 and 65 runs reset, 64 go as rows | `MAX_SPLICES` 128 | "65 splices": `Steps` |
| `random_edits_always_end_with_the_new_rows` | random edits end on the new rows, no game twice | a removal one row too long | "a game shown twice after a splice" |
| `a_diff_from_another_version_is_a_reset` | a diff whose base is not the shown version resets | `begin` ignores the base | `Steps` |

Five tests passed at first with their hunk broken (`a_row_is_the_game...`, `revisions_follow...`, `splices_turn...`, `more_than_64...`, `a_dropped_cover...`): they were made stronger (every field, the exact limit with 65 runs, the shown ids after every splice, a held cover with no request) and then failed as the table says.

## 4 Bench numbers and what each case measures

All on the 5000-game fixture (`build_fixture.py --games 5000`, seed 4242, 204 categories), release with `e2e`, hidden (`tests/bench/run-hidden.sh`). Every case: 20 runs after 2 untimed ones, p95.

**`bench_ui_slice_5000`** (the longest UI-thread step of each run, limit 4 ms):

| Case | First run (c6b75e0, load 4.5) | Final (1378dfe, load 3.1 to 3.2) |
|---|---|---|
| `apply_filter` | 7.903 FAIL | 1.320 |
| `apply_filter_result` | 8.074 FAIL | 3.822 |
| `filter_after_play_bump` | 5.985 FAIL | 1.193 |
| `open_filter_panel` | 3.196 | 1.340 |
| `hide_one_game` | 6.058 FAIL | 3.919 |
| `open_library` | 36.023 FAIL | 34.876 FAIL (open item 1) |
| `toggle_group` | 5.134 FAIL | 1.895 |
| `tab_switch` | 3.304 | 1.175 |
| `search_type` | 3.849 | 1.674 |

Between the two runs a temporary step trace (scratch `trace1.log` to `trace6.log`, removed from the code) showed each step building the tab list 5 to 10 times (about 0.2 ms each: the 204 registry rows were copied with their member keys and sorted again) and pushing `Library.tabs` (207 rows) and `Library.collections` (204) again with nothing changed (about 1 ms). The tab list memo and the same-rows skip took both out. `open_library`'s last run: UI thread 62.3 ms in 12 steps, longest 37.3 ms, 152.2 ms until the lists were shown.

**Phase 4 benches** at 1378dfe through `make JOBS=3 bench ARGS="bench_ui_5000 bench_ui_apply_5000 bench_open_library bench_group_push"` (load 3.4 to 3.8; the sum of a run's UI-thread steps; all PASS):

| Bench / case | p95 ms | limit |
|---|---|---|
| `bench_ui_5000/apply_filter` | 3.800 | 60 |
| `bench_ui_5000/filter_after_play_bump` | 3.775 | 60 |
| `bench_ui_5000/open_filter_panel` | 3.372 | 100 |
| `bench_ui_5000/hide_confirm` | 4.542 | 100 |
| `bench_ui_5000/editor_count` | 2.818 | 150 |
| `bench_ui_5000/key_while_locked` | 0.086 | 8 |
| `bench_ui_apply_5000/apply_filter_result` | 7.589 | 60 |
| `bench_ui_apply_5000/hide_one_game` | 8.892 | 100 |
| `bench_ui_apply_5000/toggle_group` | 2.187 | 60 |
| `bench_ui_apply_5000/selection_change` | 3.301 | 60 |
| `bench_open_library/open_library` | 54.390 | 150 |
| `bench_group_push/group_push` | 0.040 | 2 (D-10 met) |

**What each case measures now** (`bench.rs` header): the work the UI thread does for the operation, from the event to the last splice applied, measured by the step meter (a pump, a drain of the workers' answers, a step of splices, a call the bench makes); not the time it waits for `lco-query`, `lco-view` or the writer (`STUCK` fails a run that waits over 20 s). A phase 4 id reads the sum of the run's steps, `bench_ui_slice_5000` the longest step. `key_while_locked` and `selection_change` (a key and the pass that handles it, theme included) and `group_push` (the push and its splices) wait for nothing and are timed with a clock. The cases: `open_library` an empty snapshot (untimed) then the 5000 games, to the lists shown; `apply_filter` a runner facet on, then off, through `lco-query` and `lco-view`; `filter_after_play_bump` the same after a play session written to state.db (untimed); `open_filter_panel` the filter layer to its facets answered; `hide_confirm` Hide through its question; `editor_count` a changed rule to its match count; `key_while_locked` Right while another process holds both databases locked; `apply_filter_result` the filter's list applied to the models; `hide_one_game` Hide in the view grouped by runner to the row gone (at most 4 model writes, no reset); `toggle_group` a section collapsed and opened; `selection_change` Right in the Library (no model row written); `tab_switch` the second tab and back; `search_type` a letter typed into the search and taken back; `group_push` one renamed game in 20 sections of 5000 games, the view lists built off the timed part as `lco-view` builds them.

## 5 Defaults chosen

- **V-1** `Deps::view_inline` is true in `Deps::fake()` (unit tests) and `--snapshot`, false in the app and the bench; an inline build on the UI thread runs on a scoped thread named `lco-view`, so the assertions hold in every mode.
- **V-2** The 3 ms of a step count from the start of the whole UI-thread step (the pump or drain that applied the answer), not from the first splice; every step applies at least one splice, so a long apply still moves on.
- **V-3** A reorder (more than one moved row), more than 64 splices, or a diff from a version that is not the shown one is one reset.
- **V-4** Revisions are FNV-1a over every field of the row, stable within a run and never stored.
- **V-5** The keep set is phase 4's: the selection, 12 before and 36 after the focus, Home's first 24; heroes at most 6 outside it.
- **V-6** A dead `lco-view` is started once more with a warning; a second death keeps the shown lists until the app restarts.
- **V-7** The tab list memo and the same-rows skip of plain and keyed lists: added after the first slice run (section 4), both exact (they compare the inputs or rows, no hash).
- **V-8** `open_library` keeps phase 4's empty-then-full cycles (open item 1 says what that costs).

## 6 Open items

1. **`open_library` misses its 4 ms** (p95 34.876 ms). Its longest step is `Hub::set_library`'s identity work on the UI thread (phase 4, spec 9: the keys of a new snapshot at once). A temporary trace of the step (scratch `trace4.log`): in the first cycle `Identity::provisional` with the key map took 3.87 ms (5000 interim keys), `request_identity` 0.66 ms (it copies the 5000 games twice for the scan job), the push 0.20 ms; the step 5.6 ms. The bench repeats phase 4's empty-then-full cycle 22 times, and `keys_used` keeps every interim key the session gave out, so cycle k probes k keys per game: the provisional keys took 3.9 ms in the first cycle, 14.7 ms in the ninth and 33.7 ms in the last, which is the p95. A session opens its library once, so its `set_library` step is the first cycle's 5.6 ms; the first two steps of the trace (41.7 and 26.8 ms, the first cycles) were not split up (open item 4's reset is the likely cause). Not fixed here (it changes the order of phase 4's identity steps); the fix proposed: compute `provisional` and the key map on `lco-view` with the snapshot (the answer applies the keys, the remap and the rest of `set_library` in one step, dropped when a write landed since, as `set_library_at` does), and give the scan job the `Arc<Lib>` instead of two copies.
2. A library reload in which a game changed runs the same `set_library` work (every old and new game's fingerprint, the keys, the map, the two copies) on the UI thread. No case of this part measures it (the slice cases end before the 2 s reload).
3. `request_identity` calls `std::fs::canonicalize` on pga.db's path on the UI thread at every library load (phase 4 code, one `realpath`): file work on the UI thread, not moved.
4. With this branch's base theme a model reset (more than 64 splices, a sort, a tab with another list) costs 23 to 41 ms in the push (base's `GameGrid` makes an item per game; `trace1.log`). The grids part's slot window is the fix; the numbers of section 4 are without it, and the integrator takes the slice numbers again after the grids merge.
5. `selection_change` is 3.301 ms (wall clock around the key and its pass, the theme's key handling included); the spec aims under 1 ms. Not traced; base's per-game `GameGrid` is in that pass too.
6. `apply_filter_result` (3.822) and `hide_one_game` (3.919) pass within 0.2 ms of the 4 ms limit at load 3.2 (earlier runs: 3.804 and 3.545; at load 6 `hide_one_game` measured 4.449 once, FAIL). Not traced: what their longest step does beyond `apply_filter`'s (1.320) is not known.
7. `bench_ui_slice_5000` is not in `tests/lint/ids.py --list bench` on this branch, so the suite's `make bench ARGS="... bench_ui_slice_5000 ..."` exits 2 ("no bench matched bench_ui_slice_5000") before it measures anything; the bench part's `ids.py` reads the id table of section 5 (spec 8.1 (5)). The slice numbers here come from `tests/bench/ui-bench.sh --run bench_ui_slice_5000` right after `make bench` (the same binary and fixture, hidden, without `bench.sh`'s load check; load 3.1 to 3.2), the other ids from `make bench`.
8. The exact text of section 9 (two files of the grids part) and the binding text of section 8: `make check` and `cargo test` fail on this branch until section 9 is applied (both texts were tried in place and the files restored: `check-docs.py` and `--strict` pass, `validate` passes 18 of 18).

## 7 Self-check (spec 8, lean list)

- Task delivered: items (1) to (10) are built; missing: `open_library` within 4 ms (open item 1); the texts for the grids part's files wait for the integrator (sections 8 and 9).
- No write to real Lutris or console data: the tests, benches and e2e scripts ran on fixtures with the `.lco-fixture` marker (the bench on its copy in `target/bench/fixture-5000/bench-run`); the app ran only inside `tests/bench/run-hidden.sh` (the benches and the e2e targets); no other run of the app binary.
- No file, database or network work on the UI thread: the builders and the cover lookups assert it and count it (`ui_view_off_ui_thread`, `ui_art_no_ui_thread_io`, debug builds); the exception found is phase 4's `canonicalize` in `request_identity` (open item 3). `set_library`'s identity work is CPU work on the UI thread (open items 1 and 2).
- No panic on bad input: 0 and 1 games, a press past the end (`ui_views_with_0_and_1_games`), stale answers (`ui_stale_view_dropped`), a missing cover (`ui_cover_resolved_at_read`, the art tests), lists from and to empty (`splices_turn...`), a worker that panics (`a_dead_view_worker...`).
- No made-up value, no key: a missing cover shows the generated tile (`has-cover` false), a tab with no count from an answer shows none (`ui_tab_counts_by_id`; before it, a tab that came since the request took the count at its place); no API key is read, logged or printed by this part.
- Every shipped theme still draws every screen: `make theme-check` passes (base: check, `conformance --bundled`, `screens --require 1.2`); `lco-theme conformance` passes on `_probe-handheld`, `_probe-orbit`, `_probe-flow` and `_probe-blades` (without `--bundled`: they take screens from a parent). `make golden`, `golden-api` and `golden-real` pass with every picture unchanged (0 px differ; 26 and 15 scenarios agree).
- Focus is never lost and B goes back: `make e2e-library` LIBRARY E2E PASS (scroll, open and Back keep the focused game, tabs, End/Home, B goes Home); `make e2e-phase4` 34 of 34 (the first run failed `e2e_tabs_lutris_category`: its `expect tab favourites` came before the worker's answer; fixed by `mark_active_tab`); `make e2e-startup` STARTUP E2E PASS.
- Each new test failed once with its code reverted: section 3 (hunk and failure for each).

## 8 Binding text of 3.3 (for the integrator, files of the grids part)

At the views merge, when the members exist: in `themes/base/components/libview.slint` and in `screens/library.slint` of `_probe-handheld`, `_probe-orbit`, `_probe-flow` and `_probe-blades`, inside `GroupedRows`, after the line `        want-key: Library.has-selected ? Library.selected.game.key : "";` add

```slint
        want-section-index: Library.selected-section-index;
        want-in-section: Library.selected-in-section;
```

In the `theme.toml` of those five themes `api = "1.2"` becomes `api = "1.3"`; in `crates/lco-themes/tests/theme_base.rs` the manifest test's `assert_eq!(m["api"].as_str(), Some("1.2"), "{t}");` expects `Some("1.3")`; in `crates/lco-themes/tests/api_merge.rs` the list `OLDER` gains `"_golden-api13"` after `"_golden-api12"`. Until then a grouped view of base or a probe look finds a far selection only by section (D-4).

## 9 Exact text for files this part does not own

Both files belong to the grids part (spec 8.2). Until they are applied, `make check` fails on this branch at its first step (`check-docs`: "[guide-version] docs/themes/guide.md says theme API 1.2, api.slint is 1.3") and `cargo test` fails `api_version_rules` in `crates/lco-themes/tests/validate.rs` (a theme with `api = "1.3"` is no longer newer than the app). Phase 6a, which makes the API 1.4, then uses 1.5 in the same test.

**`crates/lco-themes/tests/validate.rs`**, in `fn api_version_rules`, the second block:

```rust
    let d = fx.child("api14", "base");
    let t = std::fs::read_to_string(d.join("theme.toml"))
        .unwrap()
        .replace("api = \"1.0\"", "api = \"1.4\"");
    fx.file(&d, "theme.toml", &t);
    let a = fx.check(&d);
    // a newer minor than the app has is an error that names what the theme needs
    assert!(!a.report.ok);
    let d = a.report.first(code::API_MINOR_NEWER).unwrap();
    assert_eq!(d.level, Level::Error);
    assert!(
        d.message.contains("needs an app with theme API 1.4"),
        "{}",
        d.message
    );
```

(it replaces the block that begins `let d = fx.child("api13", "base");`; only `api13`, `1.3` and `1.3` change to `api14`, `1.4` and `1.4`).

**`docs/themes/guide.md`**: on line 3, the text

```text
Status: theme API 1.2 (`themes/lco/api.slint`; 1.2 is the phase 4 contract, see section 3.1).
```

becomes (the rest of the line stays)

```text
Status: theme API 1.3 (`themes/lco/api.slint`; 1.2 is the phase 4 contract, see section 3.1; 1.3 is phase perf, see section 3.2).
```

Before `## 4. What a theme must draw` add:

```markdown
### 3.2 Theme API 1.3 (phase perf: grouped views)

1.3 only adds two members to `Library`: `selected-section-index`, the index in `groups` of the section that holds the
selected game, and `selected-in-section`, the selected game's index in that section's `games` (both -1 when the view is
not grouped or nothing is selected). Rust pushes them in the same step as `groups` and `selected-section`, so they never
name another `groups` list. A grouped view puts its focus there without searching the sections (base's `GroupedRows`
binds them to `want-section-index` and `want-in-section`). A theme without the two bindings still works: its grouped
view finds the selected section, and the game only when that tile is built.
```
