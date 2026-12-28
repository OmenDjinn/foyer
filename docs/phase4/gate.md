> Historical: describes the old Hub host and themes deleted 2026-12-19; copy in ~/Documents/Foyer-shelved-themes-reference

# Phase 4 gate row: build record

Branch `phase4-gate`, worktree `.worktrees/p4-gate`, cut from `phase4` at af53271. Row "gate" of spec 12.1 (M1,
e2e-gate). The spec ([../phase4-spec.md](../phase4-spec.md), revision 4) is the source of truth; this file records
what the row built, its tests, decisions and what is left. Plain words; what was not verified is said.

## Step 1 (label p4-gate-s1, 2026-11-24)

The first agent with this label was stopped by the pause of 2026-11-23 after commit f02b8a9 (the fixture), with four
files uncommitted (`tests/helper-test.sh`, `tests/lint/helper_guard.sh`, `tests/lint/ids.exempt`, `tests/lint/ids.py`).
They were read, checked against 10.7 and kept with the fixes below; nothing was started over.

### What was built, by spec section

| Spec | What | Files |
|---|---|---|
| 10 intro, 10.1, 10.7 "The fixture" | `build_fixture.py --games N` (seed 4242, ids 901001 and up, Lutris categories, "Local Multiplayer" with exactly 12 games) and `--yml-shapes` (wine, linux and steam by `LutrisConfig.save`; steam-junk and comment written raw; pristine copies and `shapes.json`) | `tests/fixture/build_fixture.py`, `seed_lutris.py`, `README.md`, `tests/lint/fixture_selftest.sh` (commit f02b8a9, first agent) |
| 10.7 "Targets", "Helper test names and the guard" | `tests/helper-test.sh` (isolate.sh, fresh fixture with `--yml-shapes`, "no helper yet, skipped" before `helper/lco_lutris_helper.py` exists; fails on exit 5 "no test ran", on `skipped=` and `expected failures=`, and on a helper id of `ids.py --list helper` without its `test_<id> (...) ... ok` line; `-k` repeatable for run-id.sh), `make helper-test` (fixture `target/fixture-helper`), `tests/lint/helper_guard.sh` (`lint_helper_guard_import`: `import _guard` is the first import, no docstring under `def test_`; `helper_tests_refuse_real_home`: the real discover command under a scratch HOME without a marker, then inside a fixture; its own self-test on stand-in suites runs first every time) | `tests/helper-test.sh`, `tests/lint/helper_guard.sh`, `Makefile` |
| 10 "The id grammar", "Scope of the id check" | `tests/lint/ids.py`: `--list [PREFIX]`, `--ran DIR`, `--undefined`, `--defined`, `--fake-logs DIR`; reads the last column of 1.2, the last cell of 3.4, every id-shaped token of 10.1, 10.2, 10.8 and 10.9; `ids.exempt`, `spike.ids` (M0-17), `[optionB]` and `tests/lint/option-b`; expands `golden_negative_control_*` from the `without` keys of the state files; ignored cargo tests are proved from the step their `ignore.allow` line names | `tests/lint/ids.py`, `tests/lint/ids.exempt` |
| 10.7 runner table | `tests/run-id.sh <crate\|helper\|script> <id>...`, `--id <id>...`, `--merge <name>`: last path segment, exact or by prefix; `cargo test -p <crate> -- --list`, then `-- --exact <full names>`; exit 1 "cargo failed", 2 "no test matched", 75 busy bench | `tests/run-id.sh`, `tests/gate/run_id.py` |
| 10.7, 12.1 | `tests/gate/owners.txt`: 605 rows `<id> <merge> <place>`, built from the spec (decisions G-11 to G-14) | `tests/gate/owners.txt` |
| 10.7, R2-10 | `tests/gate/partial.txt` (rows per merge and the `owns` lines of 12.1), `tests/gate/step_files.txt`, `tests/gate/partial-steps.sh`; `make check-partial MERGE=<name>` (exit 2 without MERGE; the plan lists check, lint-partial, helper-test, the row and merge-ids) | those files, `Makefile` |
| 10.7 | `make lint` and `make lint-partial` (every `tests/lint/*.sh` and `*.py` once, `ids.py` left out as a tool; lint-partial without `test_ids.py`; a `PASS <id>` line required for every `lint_*` id of the spec) | `Makefile`, `tests/lint/lib/run-lint.sh` |
| 10.1 "Lints", 4.6, 4.7, 4.9, 10.9 | `write_sites.sh`, `no_sql_format.sh`, `ui_no_db.sh`, `one_witness.sh`, `state_open_callers.sh`, `no_discover_in_tests.sh`, `no_ignore.sh` (one checker, `tests/lint/lib/rustlints.py`, which masks comments and strings, knows `#[cfg(test)]` items, test files, fn bodies and `bg(...)` closures; each lint runs its bad sample first), `no_sleep.sh`, `invoke_on.sh`, `docs_phase4.py`, `api_sigs.sh`, `test_ids.py`, `partial_steps.sh` | `tests/lint/` |
| 10.1 "Baselines", R1-8 | the baseline allow files seeded from the tree, `path \| what \| reason \| removed by`, one line per hit, a line whose hit is gone fails: `write_sites.allow` (4), `ui_no_db.allow` (8), `sql_format.allow` (5), `ignore.allow` (15), `one_witness.allow` (4), and `no_discover.allow` (1, G-7) | `tests/lint/*.allow` |
| 10.7 "Tests of the gate itself" | `gate_selftest.sh` (`run_id_zero_match_fails`, `helper_test_zero_match_fails`, `bench_filter_unmatched_exits_2`, `bench_line_has_profile_and_load`), `ids_selftest.sh` (five `lint_ids_*` and `lint_test_ids_fails_on_undefined`) | `tests/lint/` |
| 9, 10.6 | `tests/bench/bench.sh` (harness from the id, "no bench matched", `--list`, the case line format, the load check with the 5-minute wait and exit 75) and `tests/bench/ui-bench.sh` (`--release --features e2e --target-dir target/bench`, 5000-game fixture, run hidden); `make bench ARGS=<id>` | `tests/bench/`, `Makefile` |
| 10.7 | `tests/check-all.sh`: the 20 steps with lint and helper-test after check, e2e-phase4 after e2e-focus, bench second to last, ids last; every log in `target/gate/<step>.log` through a pipe with pipefail; old logs removed at the start; bench exit 75 stops the gate with 75; `make check-all` and `check-partial` set `KEEP_GOING=1`; an inherited make jobserver is dropped | `tests/check-all.sh`, `Makefile` |

### Test ids of this step

| Id | Where | Status | Shown to fail |
|---|---|---|---|
| `lint_write_sites`, `lint_no_sql_format`, `lint_ui_no_db`, `lint_one_witness`, `lint_state_open_callers`, `lint_no_discover_in_tests`, `lint_no_ignore` | `tests/lint/<name>.sh` | PASS | each: its own bad sample, a stale allow line and a line without a reason (self-test); on the tree: an allow line removed, an allow line made stale, a new `StateDb::open(` in lco-ui, a `configpath.rsplit('-')` in lco-core, a bare `#[ignore]` in lco-base |
| `lint_no_ignore_fails_on_ignore` | `no_ignore.sh` (its self-test) | PASS | the self-test requires the temp crate's `#[ignore]` and a temp helper skip to fail |
| `lint_e2e_no_sleep` | `no_sleep.sh` | PASS (no folder yet) | a temp script with `sleep`; on the tree: `tests/e2e/phase4/e2e_mut_x.sh` with `sleep 2` |
| `lint_invoke_on_args` | `invoke_on.sh` | PASS (13 calls read) | self-test samples; on the tree: a doc with the old wrong form (an `<id>` placeholder as the second argument) |
| `lint_docs_phase4` | `docs_phase4.py` | PASS | seven broken copies (self-test); on the tree: "Add them by hand." in the PLAN row, a `{q:}` key without its 12.3 row |
| `lint_api_sigs_match` | `api_sigs.sh` | PASS (no settled file yet) | self-test; on the tree: a settled `docs/phase4/api-mut.md` with a changed signature |
| `lint_helper_guard_import` | `helper_guard.sh` | PASS (0 test files) | four sample folders; on the tree: `helper/tests/test_mut.py` without `import _guard` |
| `helper_tests_refuse_real_home` | `helper_guard.sh` | not run: no helper yet (owners: lutris) | the stand-in self-test: a suite without a guard FAILs the check, a guarded one passes |
| `lint_test_ids_fails_on_undefined`, `lint_ids_reads_section_10`, `lint_ids_ran_fails_on_missing`, `lint_ids_prefix_and_optionb`, `lint_ids_expands_negative_controls` | `ids_selftest.sh` | PASS | mutations of `ids.py`: `--undefined` always 0, 10.1 not read, a FAILED line accepted, option B always on, no control expansion, a missing log line accepted: each turned its id FAIL |
| `lint_check_partial_steps_by_merge`, `lint_check_partial_runs_without_ids` | `partial_steps.sh` | PASS | broken copies (self-test); on the tree: ext row without e2e-ext, data row without install-test, a plan with an extra step, the plan showing test_ids.py, an owners row missing, an owners row in the wrong crate |
| `lint_test_ids` | `test_ids.py` | FAIL as expected: 575 of 603 ids have no test yet (owners: the e2e merge, the full gate) | five broken copies of owners.txt and ids.exempt (self-test); on the tree: a stale exempt line |
| `run_id_zero_match_fails` | `gate_selftest.sh` | PASS | run_id.py with a substring match, zero as exit 1, a cargo failure counted as zero: each FAILs it |
| `helper_test_zero_match_fails` | `gate_selftest.sh` | PASS | helper-test.sh without the exit 5 check, without the skip check, without the id check: each FAILs it |
| `bench_filter_unmatched_exits_2` | `gate_selftest.sh` | PASS | bench.sh exiting 1 for an unknown id; `make bench` without `$(ARGS)` |
| `bench_line_has_profile_and_load` | `gate_selftest.sh` | not run: needs the lco-rules harness and `lutris-console --bench` (owners: ui) | not shown (the harnesses do not exist) |

Also checked: `tests/lint/lib/run-lint.sh` with one script fails with 20 `lint_*` ids without a PASS line; `tests/check-all.sh` with a failing step is RED and `CHECK-ALL FAIL`, and the same with `pipefail` removed was green (the reason the pipe needs it). Logs: `~/Dev/sandbox/lco-p4/p4-gate-s1/mut2/`.

### Decisions (spec places)

| # | Decision | Spec place |
|---|---|---|
| G-1 | `tests/run-id.sh` is a bash wrapper of `tests/gate/run_id.py`; it takes several ids, `--id` and `--merge`. The runner table (list, then `--exact` per full name) is followed; the older sentence "runs `cargo test -p <crate> <id>` ... sums the N passed lines" is not | 10.7 |
| G-2 | `identity_clear_only_after_dialog` is option B by the grammar sentence, though its 10.1 line has no `[optionB]` marker (first agent's choice, kept); the marker is read in single or double backticks | 10 grammar, 10.1 |
| G-3 | `ids.exempt` also lists code names, dropped ids and group names in prose that 10.9 does not list (`reconcile_categories`, `core_ro_attach`, `e2e_marking_bulk`, `hints_for`, `lutris_helper`, and prefix groups such as `ui_worker_*`); without them rule 3 fails on the spec as it is | 10.9 |
| G-4 | `make lint` runs every `tests/lint/*.sh` and `*.py` except `ids.py` (a tool); shared code is in `tests/lint/lib/`; the runner requires `PASS <id>` for every `lint_*` id of the spec, which is the "no script row" check of 10.7 done on the output | 10.7 |
| G-5 | The production lints (`write_sites`, `ui_no_db`, `one_witness`, `state_open_callers`) skip test code: `#[cfg(test)]` items, `tests/` folders, files with `_tests` in the name and files a `#[cfg(test)] #[path]` mod includes. `no_sql_format` and `no_ignore` read test code too (the spec's baselines name test files); `no_discover_in_tests` reads only test code | 10.1, 10.9 |
| G-6 | `lint_state_open_callers` allows `StateDb::open(` in `crates/lco-state/src/`, `crates/lco-ui/src/main.rs` and `app.rs` (the start-up path) and `crates/lco-ext/src/host.rs` (the host attach), built in, no allow file | 4.6 |
| G-7 | A sixth baseline, `tests/lint/no_discover.allow`: the tree already has `LutrisPaths::discover()` in `crates/lco-core/tests/hidden_launch.rs` (`world`, an ignored sandbox test); removed by lutris | 4.9, 10.1 |
| G-8 | `ignore.allow` has one line per ignored test fn (15), not per file, so a new `#[ignore]` in a listed file still fails; the line carries the reason of a bare `#[ignore]` (`exec_orphan.rs`) and `step=<name>` for the gate step that runs it | 10.1 |
| G-9 | `lint_invoke_on_args` does not read `docs/phase4-spec-history.md` and `docs/hardening/` (records that quote the old wrong form; phase 4 edits none of them) and `themes/_golden-api*/` (generated compile-only themes that pass empty strings); a second argument that is a bare word (`kind`, `string`) is a signature and is accepted, a quoted non-kind or an `<id>` placeholder as the second argument fails | 10.1 |
| G-10 | `lint_api_sigs_match` has no row in the 10.7 table; `tests/lint/api_sigs.sh` prints it (contract note) | 10.7, 10.9 |
| G-11 | owners.txt: ids that pass at af53271 (`theme_api_merge_compiles`, `ui_drawn_spike_app_build_reads_labels_and_takes_a_click`) are under gate; `lint_test_ids` is under e2e (it needs every test; only the full gate claims it) | 10.7 |
| G-12 | owners.txt rows by writer, not prefix: `core_cat_names` and `core_play_unknown_predicate` base/lco-base (written on phase4-base); `core_sort_playtime_steam_unknown_last` and `search_matching_unchanged` rules/lco-core (5.7: the rules agent changes `sort_games`); `it_identity_real_lutris_rename` data/script; `golden:confirm-delete-category` and every `golden:real:*` ui; the other `golden:<state>`, the probe tests, `theme_runner_glyphs_complete` and `theme_api11_falls_back` theme-base (they need the probe and base screens); `theme_check_warns_no_zone`, `theme_mock_touched_nondefault`, `theme_confirm_palette_contrast` and the golden harness self-tests themekit; `bench_rules_5000` rules, the other benches ui | 10.6, 10.9, 12.1 |
| G-13 | `helper_tests_refuse_real_home` is under lutris (the script is the gate's, but it passes only once the helper and its `_guard.py` exist) | 10.7 |
| G-14 | `bench_line_has_profile_and_load` is under ui: it needs the lco-rules harness and `lutris-console --bench`; until both exist `gate_selftest.sh` says so and prints no PASS (not a skip that passes: the ids step and the ui merge's merge-ids fail without the line) | 10.7 |
| G-15 | partial.txt rows hold the steps 10.7 names plus every step that reads a path the merge owns (`step_files.txt`, `owns` lines); the gate's row has every hidden step, because the gate owns the step runner, the Makefile, `run-hidden.sh`, `isolate.sh` and the fixture; base has none (no crate links lco-base at af53271) | 10.7 |
| G-16 | `test_ids.py` finds helper tests with `ast` (importing a test module runs `_guard`, which ends the process outside a fixture), and script ids by their file or the script that prints them | 10 "One naming rule" |
| G-17 | The prefix-member rule applies to the prefix ids of 1.2 and 3.4 and reads members from 10.1, 10.2, 10.8 and 10.9: the grammar says "in 10.1", but its own example `ui_focus_after_hide_in_all` is in 10.8; three prefix ids of 10.1 (`rules_ext_field_*`, `state_console_category_reconcile_*`, `ui_forms_properties_*`) have no named member and are claimed by any test of the prefix | 10 grammar |
| G-18 | `run-id.sh script <lint id>` runs only the script that prints the id (the 10.7 table), not the whole of `make lint`; a script runs once per call however many of its ids are asked | 10.7 |
| G-19 | `run-id.sh` proves an `#[ignore]`d test from `target/gate/<step>.log` of the step its `ignore.allow` line names, written by the same gate run (check-all.sh removes old logs first). Corrected in verification 3: a partial gate has that log only when its merge's row in `partial.txt` has the step, so every merge from the id's owner on has it, and `lint_check_partial_steps_by_merge` checks that (G-50); the old text said "the partial gate runs that step before merge-ids", which held only for the lutris, data and rules rows | 10.7 |
| G-20 | `run-id.sh script golden:<state>` fails while the state row is `pending`; partial gates list each golden state under the merge after which it must render | 10.3, 12.1 |
| G-21 | `check-all.sh` removes `target/gate/*.log` first (the ids step reads one run), calls bench and the ids step directly (make turns exit 75 into 2), stops at bench exit 75 with exit 75, and unsets `MAKEFLAGS`, `MFLAGS` and `CARGO_MAKEFLAGS` (an alias `make='make -j16'` made cargo ignore `-j 3` in the first run of this step) | 9, 10.7, 12.1 |
| G-22 | `core-integration:basic` in partial.txt runs `tests/integration-core/run.sh` with `LCO_IT_PART=basic` (the full gate passes `all`); the lutris agent's run.sh reads it (contract note) | R3-2 |
| G-23 | `lint_one_witness` matches the receiver of `.rsplit('-')` by name (config, detail or path), so `crates/lco-ui/src/snapshot.rs` `name.rsplit('-')` is not a hit and has no line (10.9 named it); `sql_format.allow` has a fifth line the spec did not name, `crates/lco-ext/tests/lifecycle.rs` (a trigger per table name) | 10.9, 10.1 |
| G-24 | Bench harness contract (rules and ui): `--list <filter>` prints the cases and exits 2 when none match; `LCO_BENCH_FAKE=1` prints one case line made by the real formatter; `ui-bench.sh` waits for the app's own exit through run-hidden's marker loop (`--marker` never written, `--timeout 1200`) | 9, 10.7 |
| G-25 | `make helper-test` builds its fixture in `target/fixture-helper` (`HELPER_FIXTURE_DIR`), not `FIXTURE_DIR` (`target/fixture`, used by `make run-hidden`) | 10.7 |
| G-26 | State files as `ids.py` reads them (themekit's `states.toml`, theme-base's `states-base.toml`, ui's `real-states.toml`): `[[state]]` rows with `name`, `themes` (default: base and the four probes, base only for `*-base.toml` and the real states), `without` and `pending`, or one table per state | 10.3 |

### Reused (research before building)

The repo's own tooling, nothing new from outside: `tests/bench/isolate.sh` and `run-hidden.sh` (sandbox, marker loop, `--clean-exit`), the fixture builder and Lutris's own `LutrisConfig.save` and `sql` module for the seeded games, Python's `unittest` (pytest is not installed for the system Python 3.14), `ast`, `tomllib` and `argparse`, libtest's `--list` and `--exact` with several filters, `cargo metadata`. No crate was added. A Rust parser (`syn`) for the lints was considered and not used: the lints are Python scripts that must not build anything, and the masking scanner (comments, strings, raw strings, chars, `#[cfg(test)]`, fn bodies, `bg(...)` closures) covers what the lints need; each lint's self-test is its check.

### Contract notes (for the lead; exact text)

1. Spec 10.7, table "Which script prints which `PASS <id>` line", add the row `| `api_sigs.sh` | `lint_api_sigs_match` |`, and in the row of `gate_selftest.sh <id>` add `bench_line_has_profile_and_load` (the runner table above it already lists it).
2. Spec 10.1, the line of D39 option B: after `` `identity_clear_only_after_dialog` `` add `` `` `[optionB]` `` `` so the marker is where the grammar says.
3. Spec 10, "The id grammar", "each has at least one named member in 10.1" becomes "each has at least one named member in 10.1, 10.2, 10.8 or 10.9" (`ui_focus_after_hide_in_all` is in 10.8).
4. Spec 10.1 "Baselines": "The files:" gains `tests/lint/no_discover.allow` (`lint_no_discover_in_tests`; the tree has `LutrisPaths::discover()` in `crates/lco-core/tests/hidden_launch.rs`, removed by lutris); `sql_format.allow` also lists `crates/lco-ext/tests/lifecycle.rs`. Spec 10.9 `lint_one_witness`: the `crates/lco-ui/src/snapshot.rs` line is not needed (`name.rsplit('-')` is not on a config, detail or path identifier).
5. Spec 10.7, "`tests/run-id.sh <crate|helper> <id>` runs `cargo test -p <crate> <id>` (or the unittest `-k`), sums the `N passed` lines (or the unittest count) and exits 2 when the sum is 0" becomes "`tests/run-id.sh <crate|helper|script> <id>...` follows the runner table above and exits 2 when cargo or the runner ran and no test matched".

### Suite results (2026-11-24, at 4d1f120)

| Command | Result |
|---|---|
| `make JOBS=3 check-partial MERGE=gate` | exit 0, `CHECK-ALL PASS` in 28 min 50 s (98% of one core on average, so `-j 3` held): all 20 steps green, check 198 s, lint-partial 19 s (16 scripts, 26 PASS lines), helper-test 0 s ("no helper yet, skipped"), the 16 hidden steps, core-integration 78 s, merge-ids 16 s (25 ok, 0 failed, 0 matched no test) |
| `make lint` | exit 2 as expected: every gate self-test and every `lint_*` id prints PASS except `lint_test_ids` (603 required ids, 28 have a test, 575 do not, 0 other failures); `bench_line_has_profile_and_load` and `helper_tests_refuse_real_home` say "not run" (G-13, G-14) |
| `tests/lint/helper_guard.sh` | exit 0: `PASS helper-guard-self-test`, 0 test files checked, `PASS lint_helper_guard_import`, `helper_tests_refuse_real_home` not run (no helper yet) |
| `make -n bench ARGS=x` | `tests/bench/bench.sh x` |

The first run of the partial gate was stopped by hand: an alias `make='make -j16'` gave cargo a jobserver, so it ignored `-j 3` (G-21). Its check step had also failed once in `lco-desktop` `private_bus::real_code_paths_against_stand_in_services` (an unwrap on `Err(Busy)`), a race the base agent already noted; the second run passed it. Nothing under the four lutris-console user folders changed, `~/.local/share/lutris/pga.db` kept its size and mtime, and `~/.config/lutris` does not exist.

### For the final round

Nothing from this step: every check here is hidden and automatic.

### Open items (step 2 and other rows)

* Step 2 of the gate row: `tests/e2e/lib.sh` (`run_script`, `e2e_lib_fails_on_rc`), `tests/e2e/lockdb.py`, `tests/e2e/phase4.sh` (the `e2e-phase4` target calls it; it does not exist yet), the `FEATURES` variable of the Makefile (9), the `e2e-spike` target (SP-4), and changes to the phase 3 scripts `run-hidden.sh`, `isolate.sh`, `clean-exit-test.sh`, `isolate-guard-test.sh` if any are needed.
* Allow lines go when their hit goes: data's first commit (`lutris_fingerprint`) and ui's M2 commits (`ui_no_db.allow`, `write_sites.allow`) make the lint fail until the line is removed; the integrator removes it at the merge (the files are the gate's).
* `bench_line_has_profile_and_load` and `helper_tests_refuse_real_home` print no PASS until their harnesses exist (G-13, G-14).
* Not verified: `ui-bench.sh --build/--run` (no `--bench` yet), `bench.sh` with a real harness, the `core-integration:basic` path (needs lutris's run.sh), golden and e2e runners of `run-id.sh` (the scripts do not exist yet).

## Step 2 (label p4-gate-s2, 2026-11-24)

Continued from 61f5e11 (step 1). `phase4` had not moved (still af53271), so nothing was merged in. Step 1 had already
built `bench.sh`, `ui-bench.sh`, every `lint_*` script of 10.7 and `step_files.txt`; this step reworked the two
bench scripts and added the rest of the row. Nothing of step 1 was redone.

### What was built, by spec section

| Spec | What | Files |
|---|---|---|
| 9, R3-7 | The `FEATURES` variable: empty by default, set to `--features e2e` on `build`, the target every step that runs the app builds first (e2e*, golden, golden-real, run-hidden, perf, check-slow, theme-check); `release` and `install-test` never read it; `make build FEATURES=` builds without it (G-27) | `Makefile` |
| 12.5, SP-4 | `make e2e-spike` (the spike's hand-off text): builds with the feature and runs `tests/e2e/winit-spike.sh`; not a gate step | `Makefile` |
| 10.2 "Script rules" | `tests/e2e/lib.sh`: `e2e_init`, `run_script` with (a) to (d), `e2e_pass`, `e2e_fail`, `e2e_lutris_config_absent`, `e2e_sql`, `lockdb_start`, `lockdb_wait` (G-28) | `tests/e2e/lib.sh` |
| 10.2, 9 `key_while_locked` | `tests/e2e/lockdb.py DB... [--cap S]` and its `--self-test` (G-31) | `tests/e2e/lockdb.py` |
| 10.6, 10.7 | `tests/e2e/phase4.sh [<id>...]`: one script per id, exact; prints `PASS <id>` itself only for a script that exited 0 with that last line (G-30); `make e2e-phase4` (exists since step 1) now has its runner | `tests/e2e/phase4.sh` |
| 10.2 | `e2e_lib_fails_on_rc`, the test of `lib.sh` (G-29) | `tests/e2e/phase4/e2e_lib_fails_on_rc.sh` (outside this row's paths: see G-29) |
| 9, 10.6, R2-10 | `bench.sh` reworked: the lco-rules bench executable run directly from a `--target-dir target/bench` build, each run checked, the harness's `PASS` lines held back and `PASS <bench-id>` printed by `bench.sh` after the checks, no PASS for a one-case run, load check after the build and before each bench, `--list` that builds only to check a case (G-32); `ui-bench.sh`: fixture stamp, output folder bug fixed, `--list --if-built` (G-35) | `tests/bench/bench.sh`, `tests/bench/ui-bench.sh` |
| 10.7, R2-10 | `e2e-phase4` in the gate's partial row and in `step_files.txt`; the `owns` rule of `lint_check_partial_steps_by_merge` skips the e2e merge (G-33) | `tests/gate/partial.txt`, `tests/gate/step_files.txt`, `tests/lint/partial_steps.sh` |
| 10.7 | `tests/lint/tools_selftest.sh`: `features-self-test`, `bench-self-test`, `lockdb-self-test`, `phase4-runner-self-test` (G-34), run by `make lint` | `tests/lint/tools_selftest.sh` |
| 10.7 | `owners.txt`: `e2e_lib_fails_on_rc` moved from e2e to gate (G-29) | `tests/gate/owners.txt` |

### Test ids and self-tests of this step

| Id or self-test | Where | Status | Shown to fail (mutation, then reverted; logs in `~/Dev/sandbox/lco-p4/p4-gate-s2/mut/`) |
|---|---|---|---|
| `e2e_lib_fails_on_rc` | `tests/e2e/phase4.sh e2e_lib_fails_on_rc` (gate step `e2e-phase4`, and `merge-ids` of the gate) | PASS (8 s, hidden) | `lib.sh` without `--clean-exit`; the run-hidden exit ignored; `e2e_fail` returning instead of exiting (first missed: the test's own verdict used `e2e_fail`; it now prints its verdict itself); no FAIL-line check; no result-file check; the `~/.config/lutris` check always true; `e2e_stop_fixture` that kills nothing |
| `lockdb-self-test` | `tools_selftest.sh`, `lockdb.py --self-test` | PASS | `BEGIN` instead of `BEGIN EXCLUSIVE`; the release file ignored; no marker check; a stale release file kept; the real home not refused |
| `phase4-runner-self-test` | `tools_selftest.sh` | PASS | the last line not checked; the script output not indented (a stray PASS line reaches the log); exit 1 for an unknown id; no time limit |
| `bench-self-test` | `tools_selftest.sh` (stand-in harnesses) | PASS | a case line without `load=` accepted; a run without cases accepted; the harness's PASS lines passed through; no load check before a bench; the PASS order not checked; the harness exit ignored; a no-match run exiting 0; a PASS line for a failed run accepted |
| `features-self-test` | `tools_selftest.sh` (`make -n` plans) | PASS | the `build: FEATURES` line removed; `build` without `$(FEATURES)`; `release` with `--features e2e`; also three broken Makefile copies inside the self-test |
| `bench_filter_unmatched_exits_2` | `gate_selftest.sh` (step 1) | PASS with the new `bench.sh` | step 1's proofs |
| `bench_line_has_profile_and_load` | `gate_selftest.sh` (step 1) | not run: needs the lco-rules harness (rules) and `lutris-console --bench` (ui); owners: ui (G-14) | the same check on stand-in harnesses is part of `bench-self-test` |

Also checked by hand, not as a test: `make e2e-spike` (WINIT SPIKE PASS, 15 s, hidden); a scratch script that
sources `lib.sh` and runs the real e2e build twice (`e2e_init` with a fixture, `run_script` with `expect drawn Main
menu`, `e2e_sql` reading 9 games from the fixture's pga.db, `lockdb_start` on that pga.db, the app writing
`pga.db.release` through its `marker` command, `lockdb_wait`: released by the file), all PASS
(`~/Dev/sandbox/lco-p4/p4-gate-s2/demo/`). A run whose result had no PASS line failed `run_script`, as (b) says.

### Decisions (spec places)

| # | Decision | Spec place |
|---|---|---|
| G-27 | `FEATURES` is a target-specific value on `build` only. Every step that runs the app builds `build` first, so the spec's list (build, e2e*, golden*, perf) gets the feature; the same value on `e2e*` or `golden*` themselves changed no plan (a mutation that removed it was not caught), so it is not there. nested-activate, input-idle and golden-api build no app binary (their builds are examples or tests of crates without an `e2e` feature). `make build` therefore makes a testing binary in `target/debug`; the installer builds `--release` itself | 9 |
| G-28 | `run_script` exits (does not return) on any failure, so a script cannot go on after a failed run; it waits for the app's own exit (`--marker` that never appears, `--timeout`, default 300 s), copies the script into the fixture (the app writes `<script>.result` next to it, and only the fixture is writable in the sandbox), passes `SLINT_BACKEND=winit-skia-software`, `LCO_LUTRIS_DATA_DIR`, `LCO_E2E_NOW` and `--path-mode session` as `library.sh` does, and refuses a binary whose `--version` lacks `+e2e`. (d) finds the run's processes by `LGUI_FIXTURE` in their environment (the same test `run-hidden.sh` makes) and stops them by PID | 10.2 |
| G-29 | `tests/e2e/phase4/e2e_lib_fails_on_rc.sh` is written by e2e-gate although `tests/e2e/phase4/` is the e2e row's: it is the test of the gate's `lib.sh`, and `lib.sh` must not merge untested. Its owners row moved from e2e to gate, so `check-partial MERGE=gate` runs it. It uses a stand-in app (the spec's "an app command"), plus a passing control and three more cases | 10.2, 12.1 |
| G-30 | `phase4.sh` shows a script's output indented and prints `PASS <id>` itself only when the script exited 0 and its last non-empty line is exactly `PASS <id>`; with no argument it runs `tests/e2e/phase4/e2e_*.sh` and names other files without running them (a sourced helper); each script runs under `timeout` (900 s, `LCO_E2E_SCRIPT_TIMEOUT`), which stops the script's process group when the time is up (corrected in verification 3: GNU timeout keeps that group apart from the gate's, so a stopped gate reaches the script only through phase4.sh's trap, G-53); with no script it exits 0 ("passes with the scripts that exist") | 10.2, 10.6, 10.7 |
| G-31 | `lockdb.py` takes several databases (the bench holds state.db and pga.db), prints `locked` once it holds all, releases each by its own `<db>.release`, exits 3 when the 60 s cap released one, removes a stale release file first, and refuses a database outside a fixture or inside the real home. `BEGIN EXCLUSIVE` blocks readers and writers of a rollback-journal database (pga.db) and writers of a WAL database (state.db) | 10.2, 9 |
| G-32 | `bench.sh` builds the lco-rules bench with `cargo bench -p lco-rules --no-run --target-dir target/bench` and runs the executables cargo reports, directly (`cargo bench -- <filter>` would add `--bench` and also run the library's test harness); it holds the harness's `PASS` lines back and prints `PASS <bench-id>` after checking the run (format, at least one case, no FAIL, exit 0, exactly one harness PASS after the last case), so a broken run leaves no proof line in `bench.log`; a `<bench-id>/<case>` run prints no PASS; the load check runs before each bench id (one timed group = one harness run of one bench); `--list <id>` builds nothing, `--list <id>/<case>` builds to check the case | 9, 10.6, 10.7 |
| G-33 | `e2e-phase4` is in the gate's partial row; `step_files.txt` lists only the runner, `lib.sh`, `lockdb.py`, the fixture and the scripts' folder for it (until the e2e merge the only script runs no app); the `owns` rule skips the e2e merge, which runs `make check-all` and no partial gate | 10.7, 12.1 |
| G-34 | Gate tools without a spec id get self-tests with hyphenated names (not ids) in `tests/lint/tools_selftest.sh`, as `helper-guard-self-test` | 10.7 |
| G-35 | `ui-bench.sh` rebuilds its 5000-game fixture when a `tests/fixture/*.py` file or the options change (a stamp), and removes `target/bench/run.png.d` before a run: step 1 removed `run.d`, so a `command.rc` of an earlier run could be read after a failed start | 9 |

### Reused

`tests/bench/run-hidden.sh --clean-exit` and its marker loop, the `LGUI_FIXTURE` leftover test of `run-hidden.sh`,
`build_fixture.py`, the app's own `--script` commands (`marker` writes the release file), the spike's
`winit-spike.sh` and hand-off text, cargo's JSON build messages for the bench executables, Python's `sqlite3` and
GNU `timeout` (it stops the script's process group). No crate or package was added.

### Contract notes (for the lead; exact text)

6. Spec 9, the `FEATURES` sentence: "one `Makefile` variable `FEATURES` (empty by default) that e2e-gate sets to `--features e2e` for `build`, `e2e*`, `golden*`, `nested-activate`, `input-idle` and `perf`" becomes "one `Makefile` variable `FEATURES` (empty by default) that the `Makefile` sets to `--features e2e` for `build`, which every step that runs the app (`e2e*`, `golden`, `golden-real`, `run-hidden`, `perf`, `check-slow`, `theme-check`) builds first (`nested-activate`, `input-idle` and `golden-api` build no app binary)".
7. Spec 9, "Ids, output and the command": after "it picks the harness from the id (`bench_rules_*` to cargo, the others to the binary)" add "; the lco-rules bench is built with `cargo bench -p lco-rules --no-run --target-dir target/bench` and its executable is run directly, so it never sees cargo's `--bench` argument; each harness takes `<filter>`, `--list <filter>` and `LCO_BENCH_FAKE=1` and exits 2 when the filter matches no case; `bench.sh` checks each run and prints the `PASS <bench-id>` line itself, and a `<bench-id>/<case>` run prints none".
8. Spec 12.1, the row of the phase 3 scripts: "e2e-gate owns `tests/e2e/lib.sh` and `lockdb.py`, e2e only `tests/e2e/phase4/*`" becomes "e2e-gate owns `tests/e2e/lib.sh`, `lockdb.py`, `phase4.sh` and `tests/e2e/phase4/e2e_lib_fails_on_rc.sh` (the test of `lib.sh`), e2e the other `tests/e2e/phase4/*`".
9. Spec 10.2, the `lockdb.py` sentence: after "with a hard cap of 60 s so a dead script cannot keep it" add "; it takes several databases, prints `locked` once it holds all, releases each by its own `<db>.release`, exits 3 when the cap released one and refuses a database outside a fixture".

### Suite results (2026-11-24, at 343a99e; logs in `~/Dev/sandbox/lco-p4/p4-gate-s2/`)

| Command | Result |
|---|---|
| `make JOBS=3 check-partial MERGE=gate` | run 3 (load 3 to 6): exit 0, `CHECK-ALL PASS`, all 21 steps green in 21 min 50 s; `e2e-phase4` 8 s (`PASS e2e_lib_fails_on_rc`); merge-ids 26 ok, 0 failed, 0 matched no test (step 1's 25 and `e2e_lib_fails_on_rc`). Runs 1 and 2, while other agents kept the load at 15 to 23, were red on steps this row does not own: `e2e-themes` (both), `golden-api` (run 1), `e2e-library` (run 2); see below |
| `make lint` | exit 2 as expected: only `lint_test_ids` fails (603 required ids, 29 have a test, 574 do not, 0 other failures); every other `lint_*` id, the gate self-tests and the four tools self-tests print PASS; `bench_line_has_profile_and_load` and `helper_tests_refuse_real_home` say "not run" (G-13, G-14) |
| `tests/lint/helper_guard.sh` | exit 0 (`PASS helper-guard-self-test`, `PASS lint_helper_guard_import`, `helper_tests_refuse_real_home` not run: no helper yet) |
| `make -n bench ARGS=x` | `tests/bench/bench.sh x` |
| `make JOBS=3 check-all`, run 1 (load 2 to 20) | every step of de0bbb8 green except `check` (the known race in `lco-desktop` `private_bus::real_code_paths_against_stand_in_services`, `Err(Busy)` for `Err(Blocked)`; it passed in all three partial runs) and `e2e-themes` (load, below). New steps: `helper-test` and `e2e-phase4` green; `lint`, `bench` and `ids` red as expected |
| `make JOBS=3 check-all`, run 2 (load 3 to 9) | every step of de0bbb8 green except `e2e-library` (below; green in run 1). New steps: `helper-test` and `e2e-phase4` green; `lint` red (only `lint_test_ids`), `bench` red at once (exit 1: "crates/lco-rules is not in the tree yet", "lutris-console has no --bench yet"; no load wait, no 75), `ids` red: 577 of 603 ids without a proof line, the 574 that have no test plus `lint_test_ids` (e2e merge), `helper_tests_refuse_real_home` (lutris merge) and `bench_line_has_profile_and_load` (ui merge) |
| `make JOBS=3 e2e-spike` | WINIT SPIKE PASS (15 s) |

The red steps outside this row, looked at one by one:

* `e2e-themes` (`tests/e2e/themes.sh`, t1, "base again"): `wait layer confirm` times out. Its snapshot `bad-refused.png` shows "validation did not finish in 5 s; the theme may hang": under load the `lco-theme` validator child takes longer than its 5 s limit, so the switch to base is refused and no confirmation comes. It failed the same way with a build without the feature (`make e2e-themes FEATURES=`), so the feature is not the cause; it passed alone twice and in every run at load under 6.
* `golden-api` (run 1): the twice-render check (`compare.py --exact`) found the game scene's chip at 594-724 x 417-441 (1080) different between the two renders: an animated part outside the boxes of `tests/golden/api/ignore.txt`. It builds its own `api_gallery` example (no feature); it passed in the four later runs.
* `e2e-library` (`tests/e2e/library.sh`): the focus-ring check of `row3.png` found the card cut (9 % and 25 % of the bottom side). The script takes that snapshot right after `keys DD` with no `wait settle`, so a scroll still moving can be photographed. Red in 2 of 5 gate runs, green in 14 runs alone (7 with the feature, 7 without, load 3 to 21).
* `check` (check-all run 1): the race step 1 and the base agent noted.

Nothing under the four lutris-console user folders changed (the listing at the start and at the end are equal), `~/.local/share/lutris/pga.db` kept its size and mtime, and `~/.config/lutris` does not exist.

### For the final round

Nothing from this step: every check here is hidden and automatic.

### Open items

* `bench.sh` with a real harness, `ui-bench.sh --build`, `--run` and `--list`, and `bench_line_has_profile_and_load` stay unverified until the rules merge (the lco-rules bench) and the ui merge (`lutris-console --bench`); `bench-self-test` covers `bench.sh` itself with stand-ins.
* No phase 4 e2e script of the e2e row exists yet; `run_script` with the real app, `e2e_sql`, `lockdb_start` and `lockdb_wait` were run only by the scratch check above. When the e2e row's scripts arrive, `step_files.txt` gets the app's crates on the `e2e-phase4` line.
* The full gate's `bench` step fails until the rules and ui merges (no harness), and `lint` and `ids` fail until every row's tests exist (`lint_test_ids`: 574 of 603 ids have no test).
* For the owners of the phase 3 scripts (ui, 12.1): `tests/e2e/library.sh` snapshots `row3.png` without `wait settle`, and `tests/e2e/themes.sh` t1 depends on the 5 s validator limit under load (above); `golden-api`'s game scene has an animated part outside its ignore boxes (themekit). Each passed alone and at low load; none is changed here (not this row's files).

## Verification 1 (2026-11-24, label p4-gate-fix1)

Nine findings (two pairs are the same defect: spec-1 and defects-2, spec-4 and defects-7). All fixed, each with a
test that was run red first (the new case against the old code, or the fix reverted in a scratch copy). `phase4` had
not moved (af53271), so nothing was merged in. Commits e281947, d614bd6, 71f15bb, 73cbd14, 737510b, 40aa6ac and
d7b8d2f. Logs: `~/Dev/sandbox/lco-p4/p4-gate-fix1/` (`before/` holds the red runs).

| Id | Outcome | What changed | Test |
|---|---|---|---|
| p4-gate-v1-spec-1 | fixed | `lint_api_sigs_match` compares whole items, not lines (`tests/lint/lib/apisigs.py`, called by `api_sigs.sh`): each item of a `rust` block (a fn up to its `{` or `;` with its attributes; a struct, enum or const whole; an impl, trait or mod header, with the items inside looked for inside that block of the source) must be in the source of the crate the file is about, as a token sequence (whitespace and comments do not count), outside test code (G-39). The reproduction (`play_total_unknown` with `store` before `runner`) now fails | the script's self-test, 18 cases on its own temp crates: swapped, retyped and dropped parameters, a changed return type, a derive taken away, a retyped field, a method under another impl, a fn of another crate, a fn of a `#[cfg(test)]` module and prose fail; the real items, the one-line form, a const with `//` in its string and a const whose value the doc cuts pass. Shown red: line-set matching, the impl context ignored, test ranges kept, every crate read (each turned a case FAIL). On the real docs of `phase4-rules`, `phase4-data` and `phase4-lutris`, marked settled in a scratch copy: all pass (347, 360 and 220 items); five edits of api-lutris.md (two parameters swapped, a return type, a derive, a const value, a method's parameter) each fail |
| p4-gate-v1-defects-2 | fixed | the same change (duplicate of spec-1) | as above |
| p4-gate-v1-spec-2 | fixed | the `ids` step (`ids.py --ran`, the full gate's last step) also fails on a line of `tests/lint/*.allow` whose `removed by` is not `permanent`, so the baselines must be gone after the last merge (G-37). Partial gates never run the ids step; `make lint` is unchanged | `lint_ids_ran_fails_on_missing` (`ids_selftest.sh`): a baseline line added to a copy of the allow files fails `--ran`; the full fake-log run reads a copy with only the permanent lines. Red before: exit 0 with the baseline line. `lint_check_partial_runs_without_ids` now passes `--allow-dir` of an empty folder (its check is about the logs; it went red in the first `make lint` after the change, which is how that was found) |
| p4-gate-v1-spec-3 | fixed (gate side) | `ids.py` accepts the three script ids (`it_cats_restore_cli`, `it_identity_real_lutris`, `it_identity_real_lutris_rename`) as an indented `PASS <id>` line, the form `tests/integration-core/run.sh` prints (its scripts' output indented by three spaces, `sed 's/^/   /'`); an indented `FAIL <id>` fails them; every other id still needs `PASS <id>` at the start of the line (G-36). No change is needed on the lutris side (contract note 10 records the form) | `lint_ids_ran_fails_on_missing`: core-integration.log written the run.sh way proves the three ids; an indented `FAIL it_cats_restore_cli` next to it fails; a whitespace-indented `PASS <e2e id>` in e2e-phase4.log fails. Red before: the run.sh form gave `MISSING` for the three ids. Accepting indented lines for every id (a mutation) turned the e2e case red |
| p4-gate-v1-spec-4 | fixed | `run_id.py` `run_helper`: a run with a `helper-test: FAIL:` line (no suite, the fixture build, `~/.config/lutris` appeared), a `unittest.loader._FailedTest` line (a test module that cannot be imported) or no `Ran N tests` line is "the helper suite failed to run", exit 1, not "no test matched", exit 2 (G-41) | `helper_test_zero_match_fails`: a stand-in suite with a SyntaxError and a fixture folder that cannot be built (`/proc/lco-no-such-fixture`) each exit 1 with "helper suite failed to run". Red before: both exited 2 |
| p4-gate-v1-defects-7 | fixed | the same change (duplicate of spec-4) | as above |
| p4-gate-v1-defects-1 | fixed | `tests/e2e/lib.sh`: `E2E_ROOT` is canonical (`pwd -P`); `e2e_fixture_pids` and `e2e_sql` compare canonical paths (`readlink -m`), so from `~/Dev` (a link to `~/Dev`) `e2e_sql` reads the fixture's database and step (d) finds the processes isolate.sh started with the canonical `LGUI_FIXTURE`. `phase4.sh` also uses `pwd -P` (G-42) | `e2e_lib_fails_on_rc`, new case (e): through a symbolic link to the repo, `E2E_ROOT` is canonical, `e2e_sql` of the fixture's own database (an `e2e_init` through the link) returns its row, and `e2e_stop_fixture` given the path through the link stops a process that carries the canonical path. Red before: all four checks failed. Also run from `~/Dev/...`: PASS |
| p4-gate-v1-defects-3 | fixed | `rustlints.py` `_bgs`: only the body of a closure passed straight to `bg` (`bg(move \|\| { .. })`, `bg(\|\| expr)`) is exempt; an argument expression or a block that builds the closure runs on the UI thread and is a hit (G-43). The tree still has the same 13 hits, all in `ui_no_db.allow`; the 13 real call sites are all `bg(move \|\| ..)` or `bg(\|\| ..)` | `lint_ui_no_db` self-test sample: `h.bg(job_for(h.with_state(..)))` and `h.bg({ let v = h.with_state(..); move \|\| .. })` are hits, `h.bg(\|\| with_state(..))` is not (want 3 hits). Red before: 1 hit. The verifier's probe tree now gives 2 failures |
| p4-gate-v1-defects-4 | fixed | `make check` runs a second clippy, `-p lco-ui --features e2e --all-targets -- -D warnings`, so code behind the feature is held to `-D warnings`; no unit test may sit behind the feature (`tests/lint/lib/feature_tests.py`: a `#[test]` or `#[cfg(test)]` inside `#[cfg(feature = "e2e")]` code, a gated `mod x;` file or a file with `#![cfg(feature = "e2e")]`), because `cargo test` in `check` runs without it (G-38). The tree has none | `features-self-test` (`tools_selftest.sh`): `check` must have that clippy line and the plain one, and no other `--features`; a Makefile without the line fails the checker; `feature_tests.py --self-test` (five samples) and the tree check. Red before: the real Makefile failed the new rule. Also: an unused variable added to the gated `pointer` fn of `e2e.rs` passed the plain clippy (exit 0) and failed the feature clippy (exit 101); reverted |
| p4-gate-v1-defects-6 | fixed | `run_id.py` `run_scripts` applies the pass rule of 10.6 per command: `it_*` need exit 0 and the last non-empty line `PASS <id>` ("last"); a command that proves only one id (a one-id lint script, a gate self-test, `phase4.sh <id>`, `bench.sh <id>`, the golden harness, `install-test.sh`) needs exit 0 ("rc"); a script that prints several ids' lines (`no_ignore.sh`, `ids_selftest.sh`, `partial_steps.sh`, `helper_guard.sh`) passes an id by its own line and no FAIL line ("line"). `LCO_RUN_ID_STANDINS=<dir>` lets the self-test stand in for a script (G-40) | `run_id_zero_match_fails`, five stand-in cases: `cats-restore.sh` that prints PASS and exits 1, and one whose last line is not PASS, fail (exit 1); one with PASS last and exit 0 passes; a `write_sites.sh` that prints PASS and exits 1 fails; a `no_ignore.sh` that prints `PASS lint_no_ignore`, a FAIL line of its other id and exits 1 passes `lint_no_ignore`. Red before: the three failing cases exited 0 |

### Decisions (spec places)

| # | Decision | Spec place |
|---|---|---|
| G-36 | The ids step accepts the three script ids' `PASS <id>` lines indented (the run.sh form) and fails on an indented `FAIL <id>`; every other id keeps the unindented rule, so a nested PASS line in `e2e-phase4.log` still proves nothing. The gate side was picked: the lutris row's run.sh needs no change, and the `core-integration` step already fails when a script exits non-zero | 10.6, 10.7 |
| G-37 | The baseline rule of 10.1 ("empty or only permanent lines when `make check-all` runs after the last merge") is checked by the ids step, which only the full gate runs and which is red until the last merge anyway; `make lint` and the partial gates keep passing while a row's baseline lines are still due | 10.1 |
| G-38 | `make check` has a second clippy, of lco-ui with `--features e2e`; instead of a second `cargo test` with the feature, no unit test may sit behind the feature (checked by `features-self-test`), so `cargo test` without it runs every test | 9, R3-7 |
| G-39 | `lint_api_sigs_match` compares token sequences of whole items (whitespace and comments aside; a trailing comma counts) in the crate the file is about: api-rules.md lco-rules and lco-core (its `sort.rs` and `search.rs`, which 12.1 gives the rules row, are in that file), api-data.md lco-state, api-lutris.md lco-core and lco-desktop; another `api-*.md` that is settled fails until it is added to `CRATES`. An item inside an impl, trait or mod block must be inside a block of the same header in the source. A const whose value the doc cuts after its first line is checked up to the cut. A doc block's `{` after a fn ends the signature (bodies left out); a body the doc shows is part of the item | 12.1 M1 exit, 10.9 |
| G-40 | `run-id.sh script` applies the pass rule of 10.6 per command ("last", "rc", "line" above). `install-test.sh` proves two ids, so it gets "rc", not "last". `LCO_RUN_ID_STANDINS` is for the gate's self-tests only | 10.6, 10.7 |
| G-41 | `run-id.sh helper` calls a run broken (exit 1) when helper-test.sh printed its own FAIL line, a test module could not be imported, or unittest printed no `Ran N tests` line; exit 2 stays for a run that happened and matched nothing | 10.7 |
| G-42 | lib.sh and phase4.sh work with canonical paths; the e2e scripts get canonical `E2E_*` paths. (Corrected in verification 2: run-hidden.sh did not then; since verification 2 every shell script the gate owns takes its folder with `pwd -P`, see below) | 10.2 |
| G-43 | `lint_ui_no_db` exempts the body of a closure that is `bg`'s argument, nothing else in the parentheses; a closure built in a block or passed through another call is not exempt (none exists in the tree) | 10.1, 9 |

### Contract notes (for the lead; exact text)

10. Spec 10.7, after the runner table's last row ("a step's own script"): add "The three `it_*` ids of `tests/integration-core/` are proved in `core-integration.log` by their `PASS <id>` line as `run.sh` prints it (indented by three spaces); every other proof line starts its line."
11. Spec 10.1 "Baselines", after "the list is empty or only permanent lines when `make check-all` runs after the last merge": add "(the `ids` step fails on a line of `tests/lint/*.allow` whose `removed by` is not `permanent`)".
12. Spec 12.1 "M1 exit", after "`lint_api_sigs_match` (e2e-gate, 10.9) fails when a signature in a settled file is not in the crate source byte for byte": add "(whole items as token sequences, whitespace and comments aside, in the crate each file is about: api-rules.md lco-rules and lco-core's `sort.rs` and `search.rs`, api-data.md lco-state, api-lutris.md lco-core and lco-desktop; outside test code; a method inside its impl block)". The three api files say the lint "checks every non-comment line": when settling them, that sentence is out of date (their owners' files; not changed here).
13. Spec 9, the `FEATURES` sentence (after note 6): add "`make check` also runs clippy `-D warnings` on lco-ui with `--features e2e`; no unit test sits behind the feature".

### Suite results (2026-11-24)

At f01c404 (the fixes above; `phase4` had not moved, af53271). The first fixer was stopped while running this suite
(its check-partial run was cut off, not failed); the suite below is a fresh run by the same label. Logs in
`~/Dev/sandbox/lco-p4/p4-gate-fix1/suite2/`.

| Command | Result |
|---|---|
| `make JOBS=3 check-partial MERGE=gate` | run 2 (load 3 to 6): exit 0, `CHECK-ALL PASS`, all 21 steps green in 22 min 16 s; `check.log` shows both clippy lines (the plain one and `-p lco-ui --features e2e`); `e2e-phase4` `PASS e2e_lib_fails_on_rc`; merge-ids 26 ok, 0 failed, 0 matched no test. Run 1 (load 3 to 7) was red only on `golden-api`, see below |
| `make lint` | exit 2 as expected: only `lint_test_ids` fails (603 required ids, 29 have a test, 574 do not, 0 other failures); the other 30 PASS lines are there, every `lint_*` id of this row, the four gate self-tests that can run before the rules and ui merges, `ids_selftest.sh`'s five ids and the four tools self-tests; `bench_line_has_profile_and_load` and `helper_tests_refuse_real_home` say "not run" (G-13, G-14) |
| `tests/lint/helper_guard.sh` | exit 0 (`PASS helper-guard-self-test`, `PASS lint_helper_guard_import`, `helper_tests_refuse_real_home` not run: no helper yet) |
| `make -n bench ARGS=x` | exit 0, `tests/bench/bench.sh x` |
| `tests/e2e/phase4.sh e2e_lib_fails_on_rc` from `~/Dev/...` (the link) | exit 0, `PASS e2e_lib_fails_on_rc`; the verifier's two reproductions from there: `e2e_sql` of the fixture's database returns its row, and `e2e_stop_fixture` stops the process that carries the canonical path (rc 1, process gone) |

Rechecked by this run against the findings (not only by the self-tests): the defects-2 probe (`set_flag` with
`flag` and `on` swapped, the wrong return type), named `api-lutris.md`, fails; the verifier's `api-probe.md` fails
("no crate is named"); the real api docs at the current heads of `phase4-rules` (99c23a3), `phase4-data` (7fdcf1e)
and `phase4-lutris` (cab6b7f), marked settled in a scratch copy, pass against their own trees (179, 174 and 220
items), and `set_flag` with two parameters swapped in the lutris copy fails. Mutations, each reverted at once: the
apisigs check by line groups (the old idea) turns 3 self-test cases red; ids.py without the run.sh form, and without
the baseline check, each turn `lint_ids_ran_fails_on_missing` red; run_id.py without the broken-run check turns
`helper_test_zero_match_fails` red, and without the exit-0 rule turns `run_id_zero_match_fails` red; the old
whole-span `bg(...)` exemption turns the `ui_no_db` self-test red (1 hit, want 3). The verifier's `lintprobe` tree
gives 2 failures.

`golden-api` in run 1: `osk-symbols-1440` had 64 px different between the two renders (`compare.py --exact` of
`out` and `out.2`): a 2 x 32 px bar at 1010,930 (2560 x 1440), Dracula pink in run 1 and in the golden, the
background in run 2. It is the text caret of the on-screen keyboard's field, caught in another blink phase; it is
outside `tests/golden/api/ignore.txt`. Run 1's picture matches the golden, and `make golden-api` alone passed
right after (2 min 10 s), as did run 2. This row changes no theme, example or picture.

Nothing under the four lutris-console user folders changed (the listing at the start of this run and at the end
are equal; the newest entry is from 2026-11-23 23:57, before this round began), `~/.local/share/lutris/pga.db` kept
its size and mtime (135168, 1795467432), and `~/.config/lutris` does not exist. No process of this run is left.

### For the final round

Nothing from this round: every check here is hidden and automatic.

### Open items

* For the owner of `golden-api` (themekit, as in step 2's note): the on-screen keyboard's caret in
  `osk-symbols-1440` blinks between the two renders (above); a box in `ignore.txt` or a caret that does not blink
  in the gallery would end it. Not changed here (not this row's file).
* Contract notes 10 to 13 above wait for the lead.

## Verification 2 (2026-11-24, label p4-gate-fix2)

Nine findings, all fixed; none was answered as wrong (spec-3 and defects-2 are one cause, logical paths, and are fixed
together). Each new test was run red first: against the old code, or with the fix reverted or mutated in place and
restored. `phase4` had not moved (af53271), so nothing was merged in. Commits ab28b0d, 020f6b9, 73e1861, 1f5cc7b,
fcd7941, 4f9ad2a and f2dd1ee, and the record commit. Logs: `~/Dev/sandbox/lco-p4/p4-gate-fix2/` (`before/`
holds the red runs).

| Id | Outcome | What changed | Test |
|---|---|---|---|
| p4-gate-v2-spec-1 | fixed | `run_id.py`: in a run for a merge (`--merge`, or `LCO_GATE_MERGE`, which `make check-partial` sets) the prefix ids `golden_negative_control_*` and `golden_negative_control_real_*` leave out a member whose state is `control_pending` for a later merge (`ui-confirm` names ui) and print that it waits; from that merge on it runs, and a harness `SKIP <id>: pending ..` line for it fails it as "still pending at the merge ..". `ids.py` reads `control_pending` from the state files; owners.txt keeps one prefix row under theme-base (G-44). With themekit's `states.toml` the theme-base expansion is the five controls without confirm-command; the ui expansion adds it | `run_id_zero_match_fails`, two new stand-in cases (`LCO_RUN_ID_STATES` gives a state file, a stand-in `run.sh` prints the SKIP line themekit's harness prints): at `MERGE=theme-base`, `golden_negative_control_*` with a state `control_pending = "ui-confirm"` exits 0 and says the control waits for ui; at `MERGE=ui` it exits 1 "still pending". Red before: the theme-base case exited 1 with the verifier's `no line PASS golden_negative_control_selftest-later` (`before/spec1/`); the filter turned off again turned the case red |
| p4-gate-v2-spec-2 | fixed | `apisigs.py`: a struct whose shown body has no field (`pub struct X {` with only a comment, such as `// private fields`, then `}`) is checked by its attributes and header up to `{`, and the struct in the source must have no `pub` field (`pub(crate)` is private to the ui); a struct with fields shown, and every enum and union, is still compared whole (G-45). No row has to change its api file (contract note 14) | the script's self-test, 7 new cases (25 in all): the opaque form of a plain and a generic struct passes; a derive or a type parameter the source lacks, a struct with a `pub` field shown as private fields, and an enum shown without variants fail; the struct shown whole still passes. Red before: the two opaque cases failed as `pub struct X { }`. Mutations: no `pub` check, and enums allowed the opaque form, each turned a case red. The verifier's reproduction, `phase4-rules:docs/phase4/api-rules.md` marked settled in a scratch copy: 8 FAIL lines before (at 3ac52d7, the branch's head now), `PASS lint_api_sigs_match` after (233 items); api-data.md (174 items, b791d08) and api-lutris.md (222 items, 0704791) still pass |
| p4-gate-v2-spec-3 | fixed | every shell script the gate owns takes its folder with `pwd -P` (`run-hidden.sh`'s `HERE`, `ui-bench.sh`, `bench.sh`, `gate_selftest.sh`, `check-all.sh`, `helper-test.sh`, `partial-steps.sh`, every `tests/lint` script, `clean-exit-test.sh`, `isolate-guard-test.sh`, `nested-outer.sh`), so what they hand to isolate.sh's sandbox exists there. G-42's wording is corrected | `tests/bench/clean-exit-test.sh` (the `run-hidden-test` step), new case: `run-hidden.sh --clean-exit -- bash -c 'exit 0'` called through a link to the repo in `/tmp` (isolate.sh mounts an empty `/tmp`, as it hides `~/Dev` under the empty home) exits 0. Red before: exit 1, `dbus-run-session: failed to exec '/tmp/lco-link.../tests/bench/nested-outer.sh'`, the verifier's message. `link-self-test` (`tools_selftest.sh`): no shell script the gate owns has a plain `pwd` (red before: 21 lines). Also run from `~/Dev/...`: `run-hidden.sh --clean-exit -- /bin/true` exits 0. `ui-bench.sh` itself cannot run before the ui merge (no `--bench`), so its `pwd -P` is covered by the static check only |
| p4-gate-v2-defects-2 | fixed | the same change; `fixture_selftest.sh` and `helper_guard.sh` also resolve their self-test folder (`LCO_SELFTEST_DIR`) with `readlink -m` | `link-self-test`: `fixture_selftest.sh` and `helper_guard.sh --self-test` run through the `/tmp` link, with `LCO_SELFTEST_DIR` through the link too, pass. Red before: fixture_selftest.sh exited 1 with the verifier's `game file outside the fixture` (all five shapes), helper_guard.sh exited 1 `a guarded suite failed`. From `~/Dev/...` both scripts now exit 0 |
| p4-gate-v2-spec-4 | fixed | `bench.sh`: when the load stays high before a bench, the run exits 1 if a bench measured before failed and 2 if one matched nothing, saying the benches after it were not measured; 75 only when nothing before was red (G-46). `LCO_BENCH_LOADAVG=<file>` lets the self-test give the load | `bench-self-test`, three new cases: a stand-in rules harness that fails and leaves the load high (the stand-in file) before the ui bench exits 1; one that matched nothing exits 2; one that passed exits 75 with its PASS line. Red before: the first two exited 75 (`before/bench-*-then-busy.out`) |
| p4-gate-v2-defects-1 | fixed | `check-all.sh`: a step `bench` or `merge-ids` that exits 75 stops the gate and is shown `not measured (exit 75)` in the table, never RED; the verdict is CHECK-ALL FAIL, exit 1, when any step before was red, else CHECK-ALL NOT MEASURED, exit 75 (G-46). `run_id.py`: a run with a failure exits 1 and one with an id that matched nothing exits 2 even when a bench was busy (75 only when every other id passed) | `check-all-self-test` (`tools_selftest.sh`), a copy of check-all.sh in a scratch root that is not a git checkout (its own lock) with stand-in steps: red then a busy bench is CHECK-ALL FAIL, exit 1, with bench `not measured`; a busy merge-ids is NOT MEASURED, exit 75; red then a busy merge-ids is exit 1; a busy bench alone is exit 75 with no RED line; one green step passes. Red before: the verifier's three wrong verdicts and `RED (exit 75)` in the table. `run_id_zero_match_fails`: a stand-in bench.sh that exits 75 gives exit 75 alone and exit 2 next to `golden:selftest-no-such-state`; red before: 75 |
| p4-gate-v2-defects-3 | fixed | `feature_tests.py`: any `#[cfg(..)]` or `#![cfg(..)]` whose predicate is false for `cargo test` without the feature and true with it is gated: `feature = "e2e"`, `all(test, feature = "e2e")`, `all(feature = "e2e", unix)` (other names count as on); `any(test, ..)` and `not(feature = "e2e")` are not. A `[[test]]` or `[[bench]]` target with `e2e` in its required-features fails too (G-47). The tree has none | `feature_tests.py --self-test` (in `features-self-test`), 8 new samples (13 in all): a module, a fn, a `mod x;` file and an inner attribute behind `all(test, feature)` or `all(feature, unix)` each give 1 hit; `not(..)` forms give none; a `[[test]]` and a `[[bench]]` target with the feature in required-features give 1 hit, targets without it none. Red before: the six gated samples gave 0 hits |
| p4-gate-v2-defects-4 | fixed | `make check-partial` stops with exit 2 "no step list for MERGE=.." when `tests/gate/partial-steps.sh` gives nothing, before check-all.sh starts; `check-all.sh` refuses an `LCO_GATE_STEPS` that is set but empty (exit 2, nothing run) (G-49) | `lint_check_partial_steps_by_merge` (`partial_steps.sh`): `make check-partial MERGE=gate` on a copy of the Makefile with a stand-in partial-steps.sh that fails exits 2 and never starts the stand-in check-all.sh; with a stand-in that lists two steps, check-all gets exactly those. Red before: exit 0, the stand-in check-all ran with `LCO_GATE_STEPS=[]`. `check-all-self-test`: `LCO_GATE_STEPS=""` exits 2 with no step run; red before: exit 1 after starting the full step list |
| p4-gate-v2-defects-5 | fixed | `no_sleep.sh`: a comment starts only at a `#` that begins a word (the line's start, or after a blank, `;`, `&`, `\|`, `(` or `)`) outside quotes, so `$#`, `${#a[@]}` and `"a # b"` hide nothing after them (G-48) | the script's self-test: `[[ $# -gt 0 ]] && sleep 1`, the `${#ids[@]}` loop, `echo "a # b"; sleep 1` and a quoted `'..#..'` before `sleep` each fail; a sleep inside a trailing comment and `"#"` in quotes still pass. Red before: the `$#` line passed. The verifier's probe file fails both lines |

### Decisions (spec places)

| # | Decision | Spec place |
|---|---|---|
| G-44 | A negative control belongs to the merge its state's `control_pending` names (the merge, or `<merge>-<part>`: `ui-confirm` is ui's). `run-id.sh` leaves it out of `golden_negative_control_*` (and `_real_*`) in a run for an earlier merge and says so; from that merge on a harness SKIP line for it fails it. One prefix row stays under theme-base: themekit's states file, not owners.txt, says which control waits (an explicit row per control was the other choice; it would need a new row each time a state gains a `without`) | 10.3, 12.1 M1 |
| G-45 | `lint_api_sigs_match`: a struct shown with no field (only a comment in its braces) is checked by its attributes and header up to `{`, and the source struct must have no `pub` field; a struct with fields shown, and every enum and union, is compared whole. So a private field can change without a new settle line, and a doc cannot hide a field the ui could use | 12.1 M1 exit, 10.9 |
| G-46 | Exit 75 means "not measured" only when nothing else is red. `bench.sh`: a failure before the busy machine is exit 1, a bench that matched nothing exit 2. `run-id.sh`: 1 before 2 before 75. `check-all.sh`: `bench` and `merge-ids` may exit 75 (both stop the gate and show `not measured`); a red step before them makes the gate CHECK-ALL FAIL, exit 1 | 9, 10.6, 12.1 M4 |
| G-47 | "Behind the feature" (G-38) means a cfg predicate that is false for `cargo test` without `e2e` and true with it, whatever its form; `[[test]]` and `[[bench]]` targets may not require `e2e` | 9, R3-7 |
| G-48 | `lint_e2e_no_sleep` reads a shell comment as bash does for the cases that matter: a `#` at the start of a word, outside quotes; quotes are tracked within a line | 10.1, 10.2 |
| G-49 | An empty step list is an error (exit 2) in `make check-partial` and in `check-all.sh` (`LCO_GATE_STEPS` set but empty); it never runs the full gate under a partial label | 10.7 |

### Contract notes (for the lead; exact text)

14. Spec 12.1 "M1 exit", after the text of note 12: add "A struct whose fields are all private to other crates may be shown as `pub struct X { // private fields }`: its attributes and header are checked, and the source struct must have no `pub` field; any other struct, and every enum, is compared whole." (api-rules.md already uses this form; api-data.md and api-lutris.md show their fields whole. No row needs to change its file.)
15. Spec 10.3, the `without` paragraph (or 12.1 M1, where the confirmation states wait for ui): add "A negative control whose state is marked `control_pending = "<merge>"` or `"<merge>-<part>"` runs in the partial gates from that merge on; before it, `run-id.sh` leaves it out of `golden_negative_control_*`."
16. Spec 9 "Release build and the load check", after "exit 75": add "only when nothing measured before failed: a bench that failed, or matched nothing, and then a busy machine is exit 1 (or 2)"; spec 12.1 M4: add "merge-ids exits 75 like bench when a bench id was not measured; a red step before either makes the gate fail (exit 1), busy or not."
17. Spec 9, the `FEATURES` sentence (after note 13): replace "no unit test sits behind the feature" with "no unit test sits behind the feature: no `#[cfg(..)]` that is false for `cargo test` without `e2e` and true with it, and no `[[test]]` or `[[bench]]` target that requires it".

### Suite results (2026-11-24)

At ca602a1 (the fixes and this record; `phase4` had not moved, af53271). Logs in
`~/Dev/sandbox/lco-p4/p4-gate-fix2/suite/`.

| Command | Result |
|---|---|
| `make JOBS=3 check-partial MERGE=gate` | exit 0, `CHECK-ALL PASS`, all 21 steps green in 21 min 40 s (load 1 to 6); `check.log` has both clippy lines; `run-hidden-test` has the new `through-a-link` case ok; `lint-partial` has `PASS check-all-self-test` and `PASS link-self-test`; `e2e-phase4` `PASS e2e_lib_fails_on_rc`; merge-ids 26 ok, 0 failed, 0 matched no test, 0 not measured |
| `make lint` | exit 2 as expected: only `lint_test_ids` fails (the same 574 ids with no test yet, rows not merged); the other 32 PASS lines are there: every `lint_*` id of this row, the three gate self-tests that can run before the rules and ui merges, `ids_selftest.sh`'s five ids and the six tools self-tests (`check-all-self-test` and `link-self-test` are new); `bench_line_has_profile_and_load` and `helper_tests_refuse_real_home` say "not run" (G-13, G-14) |
| `tests/lint/helper_guard.sh` | exit 0 (`PASS helper-guard-self-test`, `PASS lint_helper_guard_import`, `helper_tests_refuse_real_home` not run: no helper yet) |
| `make -n bench ARGS=x` | exit 0, `tests/bench/bench.sh x` |
| from `~/Dev/...` (the link) | `fixture_selftest.sh` exit 0 (both PASS lines), `helper_guard.sh` exit 0, `run-hidden.sh --clean-exit -- /bin/true` exit 0 |

Rechecked against the findings, not only by the self-tests: the verifier's run-id reproduction with themekit's
`states.toml` (theme-base: five controls, confirm-command left for ui); the rules api file at 3ac52d7 marked settled
passes (233 items); the verifier's `$#` probe now fails `lint_e2e_no_sleep` on both lines. Each fix was reverted or
mutated once and its test turned red (see the table), then restored.

Nothing under the four lutris-console user folders changed (the listing at the start and at the end of this run are
equal; the newest entry is from 2026-11-23 23:57, before this round), `~/.local/share/lutris/pga.db` kept its size
and mtime (135168, 1795467432), and `~/.config/lutris` does not exist. No process of this run is left, and no
`/tmp/lco-link.*` folder.

### For the final round

Nothing from this round: every check here is hidden and automatic.

### Open items

* The phase 3 scripts other rows own (`tests/e2e/*.sh`, `tests/golden/*.sh`, `tests/integration-core/run.sh`,
  `tests/install-test.sh`, `tests/hosted-swap.sh`, `tests/input-idle.sh`, `tests/perf/script-measure.sh`) still take
  their folder as typed and hand paths such as `$ROOT/target/debug/lutris-console` to run-hidden.sh; run from
  `~/Dev` their steps are likely to fail inside the sandbox (not run from there). The gate is run from
  `~/...`, where they pass. `pwd -P` in each is a one-line change for their owners (ui, themekit, lutris).
* `ui-bench.sh` and `bench_line_has_profile_and_load` stay unverified until the rules and ui merges, as before.
* Contract notes 10 to 17 wait for the lead.

## Verification 3 (2026-11-24, label p4-gate-fix3)

Four findings, all fixed; none was answered as wrong. spec-2 had one refuter who called it not worth a change (no row
uses the form today); the change is small and closes a way for a test to never run, so it is made. Each new test was
run red first: against the old code (`git show HEAD:<file>` swapped in and restored), or with the fix turned off in
place and restored. `phase4` had not moved (af53271), so nothing was merged in. Commits cb87b48, 76cf5bc, d7d5389 and
ed0d10a, and the record commits. Logs: `~/Dev/sandbox/lco-p4/p4-gate-fix3/` (`before/` holds the red runs).

| Id | Outcome | What changed | Test |
|---|---|---|---|
| p4-gate-v3-spec-1 | fixed | `partial.txt`: the ext and theme-base rows gain `core-readback` and `core-integration`, the ui row `core-readback`, so merge-ids there finds the logs that prove the ignored lutris id `it_cat_lutris_readback` (10.1 makes it ignored; 10.7 proves it from `core-readback.log` or `core-integration.log`). `lint_check_partial_steps_by_merge` gains a rule: for every `ignore.allow` line with `step=<s>` whose test is a cargo id of owners.txt (exact or prefix) owned by merge X, and for `it_cat_lutris_readback` with both steps, every merge from X to ui has `<s>` in its row (G-50). `run_id.py` names a missing step log in the failure (`<dir>/<step>.log does not exist: this run did not run that step ...`); `LCO_RUN_ID_GATE_LOGS` lets the self-test give the log folder. G-19's wording is corrected | `lint_check_partial_steps_by_merge`: on the old `partial.txt` the new rule gives 5 FAIL lines (ext and theme-base lack both steps, ui lacks core-readback; `before/partial_steps-spec1.out`), none after. Broken copies: ext without core-readback and ui without core-integration must give this rule's own message, and an `ignore.allow` line of a rules id with `step=e2e-ext` must fail the rules row; with the rule turned off all three checks fail (`before/partial_steps-mutated.out`). `run_id_zero_match_fails`, new case: the first crate line of `ignore.allow` with `step=` (today `synthetic_fixture_library`, lco-core, core-integration) exits 1 naming the missing log when the log folder is empty, and 0 with its `... ok` line in that log. Red before: the old `run_id.py` printed no such text and exited 1 on the second case (`before/gate_selftest-runid-oldcode.out`) |
| p4-gate-v3-spec-2 | fixed | `rustlints.py`: `lint_no_ignore` counts an `ignore` (bare or `ignore = ".."`) inside `#[cfg_attr(<pred>, ..)]`, also nested, and names the predicate in the hit; commas in the reason string do not split the arguments. `feature_tests.py`: a `cfg_attr` ignore whose predicate is true for `cargo test` without `e2e` and false with it (`not(feature = "e2e")` and the like) is a test behind the feature (G-51). The tree has none (still 15 ignore hits) | `no_ignore.sh` self-test: the bad sample gains the plain, the reason (with a comma) and the nested cfg_attr form and a `cfg_attr(test, allow(..))`, 5 hits wanted; with the cfg_attr scan turned off it gave 2, red (`before/no_ignore-selftest-mutated.out`). `feature_tests.py --self-test` (in `features-self-test`): 4 new samples (17 in all); with the check turned off the three gated ones gave 0 hits (`before/feature-selftest-mutated.out`). The verifier's probe (two `assert!(false)` tests under `cfg_attr(not(feature = "e2e"), ignore..)`): the old scripts pass it (0 hits, exit 0), the new ones fail it (2 failures; 2 hits, exit 1) |
| p4-gate-v3-defects-1 | fixed | `lib.sh`: `e2e_fail` in a subshell (`$BASHPID` is not `$$`: `rows=$(e2e_sql ..)`, a pipeline) prints its FAIL line to stderr, which is the script's log and not the variable, and sends TERM to the script; the trap of `e2e_init` cleans up and exits 143 before the next line runs (without `e2e_init` the TERM ends the script anyway). The doc lines of `e2e_fail` and `e2e_sql` say so and name `rows=$(e2e_sql ..)` as the form to use (G-52). `run_script` and `lockdb_*` in a pipeline get the same | `e2e_lib_fails_on_rc`, case (f): child scripts that call `e2e_init`, then a readback (`[[ $rows != *7* ]] \|\| e2e_fail ..`) and `e2e_pass`, as a script would. `rows=$(e2e_sql ..)` on a failed query, on `/etc/hostname`, and `e2e_sql .. \| cat` each exit non-zero, never run the next line, never print PASS, and print the FAIL reason; a good query in a subshell gives its row and the script goes on. Red before: with the old `lib.sh` 11 wrong cases (`before/e2e_lib-oldlib.out`). The verifier's probe now exits 143 with the FAIL line and no PASS (it printed PASS and exited 0) |
| p4-gate-v3-defects-2 | fixed | `phase4.sh`: `timeout` runs in the background; traps on INT, TERM and HUP send TERM to it (GNU timeout passes it to the script's process group, and KILLs it 20 s later), wait for it, then say what was stopped and exit 130, 143 or 129. The kill comes before the message: in the gate the runner's stdout is a pipe to `tee`, which the same signal ends, and a first version that printed first died of SIGPIPE and left the script running (seen in the verifier's lock reproduction). Header and G-30 corrected (G-53) | `phase4-runner-self-test`, two new cases: `phase4.sh` in a session of its own runs a stand-in that waits; after a TERM to that group the stand-in must be gone. Output to a file: also exit 143 and the line `phase4: stopped (TERM) during e2e_wait`. Output to a pipe whose reader is stopped first (the gate's order). Red before: the old runner left the stand-in in both cases (`before/p4runner-oldcode.out`), the print-first version in the pipe case (`before/p4runner-echo-first.out`). The verifier's reproduction (`ca-tmo`, a scratch copy of check-all.sh and phase4.sh, not a git checkout): after `kill -TERM` to the gate's group the script is gone and a second check-all takes the lock and passes; with the print-first version the script stayed |

### Decisions (spec places)

| # | Decision | Spec place |
|---|---|---|
| G-50 | A partial gate runs every step whose log proves an `#[ignore]`d id of its merge or of an earlier one, since merge-ids runs the ids of every earlier merge and the gate removes old logs first: from lutris on, `core-readback` and `core-integration` (for `it_cat_lutris_readback`, whose owner may name either). `lint_check_partial_steps_by_merge` reads `ignore.allow` and owners.txt for this. Running the missing step inside run-id.sh was the other choice; it would hide a step from the row and from the step table | 10.1, 10.7, 12.1 M4 |
| G-51 | `#[cfg_attr(<pred>, ignore)]` is an `#[ignore]` for `lint_no_ignore` (it needs its `ignore.allow` line, whatever the predicate); when the predicate holds only without `e2e`, the test is also "behind the feature" (G-38, G-47) | 9, 10.1 |
| G-52 | `e2e_fail` ends the whole script also from a subshell: the FAIL line goes to stderr and a TERM to the script runs its trap (exit 143). A form that fills a variable in the calling shell (`e2e_sql_into VAR ..`) was the other choice; it would leave `$(..)` and pipelines unsafe | 10.2 "Script rules" |
| G-53 | `phase4.sh` passes INT, TERM and HUP on to the script's process group through `timeout` and waits for it; it stops the script before it prints anything, because its stdout may be a pipe whose reader is already gone | 10.2, 10.7 |

### Contract notes (for the lead; exact text)

18. Spec 12.1 M4 (the partial gate), after "every merge after lutris has e2e and install-test": add "and every merge from lutris on runs `core-readback` and `core-integration`, the steps whose logs prove `it_cat_lutris_readback` and any other `#[ignore]`d id (10.7): merge-ids runs the ids of every earlier merge, and a log the partial gate did not write fails the id."
19. Spec 10.1 "Lints", in the `lint_no_ignore` parenthesis, after "a line in `tests/lint/ignore.allow`": add "; an `ignore` inside `#[cfg_attr(..)]` counts, and one that holds only without the `e2e` feature also counts as a test behind the feature (9)".
20. Spec 10.2 "Script rules (D86)", after "(d) stops the app by PID": add "; a failure inside a subshell (`rows=$(e2e_sql ..)`, a pipeline) ends the whole script too".

### For the lutris row (not a gate change)

Spec 10.1 (the paragraph after the lint list) says `core_cat_*`, `core_persist_*` and the other `core_*` ids run in
plain `cargo test` on an in-process temporary database, with no `#[ignore]`; only `it_cat_lutris_readback` and the
`fixture_db.rs` tests are ignored. On `phase4-lutris` (abd4b7c) `core_cat_create_assign`, `core_cat_rename`,
`core_cat_delete` and `core_cat_unassign` are `#[ignore]` in `crates/lco-core/tests/fixture_db.rs` and run by
`readback.sh`, and `tests/lint/ignore.allow` there has no line for them, for `it_cat_lutris_readback` or for the
ignored `lutris_reads_console_writes` (not a spec id), so `lint_no_ignore` fails at the lutris merge. `it_cat_lutris_readback` stays ignored, with a line that names
`step=core-readback` or `step=core-integration` (both now run in every partial gate from lutris on). I did not message
the lutris agent (workflow agents are not messaged); this note and the structured result carry it.

### Suite results (2026-11-24)

At b243094 (the fixes and the record; `phase4` had not moved, af53271). Logs in
`~/Dev/sandbox/lco-p4/p4-gate-fix3/suite/` (the first run's in `suite/run1/`).

| Command | Result |
|---|---|
| `make JOBS=3 check-partial MERGE=gate` | first run: CHECK-ALL FAIL, only `check` red: `real_code_paths_against_stand_in_services` (crates/lco-desktop/tests/private_bus.rs:414, `Err(Busy)`), a race in existing code that none of these changes touch (see Open items); every other step green. Second run: exit 0, `CHECK-ALL PASS`, all 21 steps green in about 22 min (load 1 to 2); `lint-partial` has the PASS lines of `lint_check_partial_steps_by_merge`, `lint_no_ignore`, `run_id_zero_match_fails`, `features-self-test` and `phase4-runner-self-test`; `e2e-phase4` `PASS e2e_lib_fails_on_rc` with the four sql cases; merge-ids 26 ok, 0 failed |
| `make lint` | exit 2 as expected: only `lint_test_ids` fails (574 ids with no test yet, rows not merged, as before); the other 32 PASS lines are there; `bench_line_has_profile_and_load` and `helper_tests_refuse_real_home` say "not run" (G-13, G-14) |
| `tests/lint/helper_guard.sh` | exit 0 (`PASS helper-guard-self-test`, `PASS lint_helper_guard_import`; `helper_tests_refuse_real_home` not run: no helper yet) |
| `make -n bench ARGS=x` | exit 0, `tests/bench/bench.sh x` |
| `python3 scripts/check-docs.py --strict` | exit 0 (the new gate.md text) |

`make check-all` was not run in this round (the suite above is the round's); the partial gate of the gate runs every
hidden step of de0bbb8, and `release`, `api-doc` and `check-docs-strict` are unchanged by these commits.

Nothing under the four lutris-console user folders changed (the listings at the start and at the end are equal; the
newest entry is from 2026-11-23 23:57, before this round), `~/.local/share/lutris/pga.db` kept its size and mtime
(135168, 1795467432), and `~/.config/lutris` does not exist. No process of this run is left (the stand-ins of the
runner self-test and of the lock reproduction were stopped by PID or by their own process group).

### For the final round

Nothing from this round: every check here is hidden and automatic. A Ctrl-C typed in a terminal was not tried; the
INT trap takes the same path as the TERM one that the self-test covers.

### Open items

* A race in `crates/lco-desktop/src/power.rs` (`RealPower::perform`, in the tree since h4, at de0bbb8): the caller gets
  its answer through the oneshot before the spawned task drops the `Pending` guard, so a `perform` right after it can
  still see `pending` and return `Busy`. `real_code_paths_against_stand_in_services` failed once in `check` here;
  pinned to one CPU (`taskset -c 3`) it failed 48 of 60 runs, unpinned at load 1 it passed 40 of 40. No row changes
  this file; in phase 4 `crates/lco-desktop/` is the lutris row's (partial.txt `owns`). Not fixed here (not this row's
  code).
* The lutris row note above (`core_cat_*` must not be ignored; `ignore.allow` lines for its ignored tests).
* Contract notes 10 to 20 wait for the lead.
