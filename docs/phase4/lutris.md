> Historical: describes the old Hub host and themes deleted 2026-12-19; copy in ~/Documents/Foyer-shelved-themes-reference

# Phase 4, row "lutris" (spec 12.1)

The build record of the lutris row: the category writer, the write policy, the helper, `cats restore`, the
Lutris-open detector and their scripts. The spec is [../phase4-spec.md](../phase4-spec.md) (revision 4); the
phase record is [record.md](record.md). Branch `phase4-lutris`, worktree `.worktrees/p4-lutris`, cut from
`phase4` at af53271. Plain words; what was not verified is said.

## Step 1 of 3 (labels p4-lutris-s1, resumed after the 2026-11-23 pause)

The step: the dispatch block in `main.rs`, 4.3 (category writes in pga.db), the snapshot rule (4.8, D47,
D74), 4.9 (`WritePolicy`), the existing `backup_before_write` kept, and the `core_*` tests of these parts.

The first agent of this label committed 3b845b5, 94f3606 and 3b321a6 and was stopped with the writer
uncommitted and unbuilt (about 1000 lines in `categories.rs`, and a `#[path = "categories_tests.rs"]` line
for a test file that was never written). The resumed agent read that work, kept its shape (the `Writer`,
`CatRef`, the plain registry arguments), fixed what is listed under "Fixes to the left-over work", wrote the
tests and the Lutris comparisons, and committed.

### What was built, by spec section

| Spec | What | Commit |
|---|---|---|
| 12.1 | `cli_cats::dispatch` called right after the `--version` early return of `main()`, before `Config::load_read_only`, `select_backend` and `slint::set_xdg_app_id`; no Slint, no backend. The four entries `cats`, `--check-helper`, `--identity-probe`, `--helper-path` are recognised and each exits 2 ("not built yet in this version") until steps 2 and 3 give them bodies | 3b845b5 |
| 4.9 | `lco_core::policy`: `WritePolicy` (`Real`, `Fixture(FixtureRoot)`, `Off(why)`) with `check_db` and `check_game`; `find_marker` (R2-2: nearest first, a regular file only, the walk stops before the passwd home and `/`); `is_test_mode` (the one predicate, with `lco_desktop::fakes_required()`); `resolve` (the app's table); `resolve_cli` and `pga_has_lutris_tables` (R2-3, `cats restore`); `state_db_arg_allowed` (`--state-db` only under `Fixture` and a marked folder); `discover_paths` (test mode needs the variable and the marker) | 94f3606 |
| 4.8, D47, D74 | `categories::snapshot(pga, dir, reason)`: `VACUUM INTO` a unique `.tmp`, put in place with `hard_link` under `pga-snap.<hash>.<UTC stamp>.<NNN>` (the lowest free sequence; a name is never replaced, R3-4), no debounce, 20 kept, never counted with the `pga.db.<hash>.` backups. `clear_game_categories` with a backup folder takes an `id-reuse` snapshot before the clear and is refused when it fails. A backup or snapshot failure is `Error::Backup` ("Backup failed, nothing changed") | 3b321a6 |
| 4.3 | `categories::Writer` (paths, backup folder, policy, busy timeout, clock): `add_game`, `remove_game`, `undo_add`, `rename`, `merge`, `delete`, `undo_delete`, `set_flag`, `clear_game_categories`, `snapshot`, `pga_categories`. Each write: the policy first, the first-write backup (`backup_before_write`, unchanged), one `BEGIN IMMEDIATE`, the precondition on the id **and** the exact pga text (`lutris_name`), then a read-back in a fresh connection. Add: the game must exist, the category by id and exact name, else by fold (adopted with its exact text), else inserted (a UNIQUE failure adopts the row), the link only if absent, repeated once when Lutris pruned the category between commit and read-back (`Refusal::Pruned` on a second miss). Remove: every link row of the pair goes; the emptied category goes in the same transaction. Rename: D19, the precondition, then a fold match with another category returns `Renamed::Merge` and writes nothing. Merge: a snapshot, both preconditions, links moved without duplicates, the old row deleted. Delete: a snapshot, the precondition, the member ids kept for the Undo, links and row deleted. Undo of a delete: refused when the fold is taken; links only games that still exist. The D19 rules (`normalize_name`, `check_name`, `NameError` with the five texts of 6.3) and the create plan for the registry (`plan_create`, `CreatePlan::{New, Revive, ReplaceDeleted}`). `error_kind` gives the line of the 4.3 error table (`WriteErrorKind`) | 24968df, 36f756f, 847aa7b |
| 10.1 | The comparisons with Lutris's own Python API (`lutris_flags.py` gains `cat add/remove/rename/delete` and `cats`) and `readback.sh` running them | 7bc2ab4 |

`lco-core` does not open state.db (12.1, F6). Every writer call takes the registry's view of a category as a
plain `CatRef { name, lutris_id, lutris_name }` and returns what the caller writes back into
`console_category` (`Added`, `Removed`, `Renamed`, `Merged`, `Deleted`, `Restored`). Create writes nothing in
pga.db; `plan_create` tells the caller whether to insert, revive a `gone-in-lutris` row in place or purge a
`deleted` row first. The registry half of 4.3 (pending, pinned, `attention`, the 10 s Undo state, rules
rewritten on a merge) is the data and ui agents'.

### Test ids delivered by this step

All in `crates/lco-core` (`tests/run-id.sh lco-core <id>`). "Shown to fail" names the mutant that made the
test fail (the runner and logs are in `~/Dev/sandbox/lco-p4/p4-lutris-s1/mut2/`); the earlier
agent's log for the policy and snapshot ids is `~/Dev/sandbox/lco-p4/p4-lutris-s1/mut/`.

| Id | Where | Status | Shown to fail by |
|---|---|---|---|
| `core_cat_create_assign` | `tests/fixture_db.rs`, ignored, run by `tests/readback.sh` (core-readback) | pass | the category inserted in lower case (the rows differ from Lutris's) |
| `core_cat_rename` | same | pass | a case-only rename of itself treated as a merge |
| `core_cat_delete` | same | pass | the row kept (read-back off): rows differ from Lutris's |
| `core_cat_unassign` | same | pass | the emptied category kept |
| `core_cat_nfd_name` | `categories_tests.rs` | pass | the add's fold search off (an NFC twin is made) |
| `core_cat_create_after_gone` | same | pass | `gone-in-lutris` rows counted as duplicates |
| `core_cat_no_duplicate_link` | same | pass | the `WHERE NOT EXISTS` of the link insert removed |
| `core_cat_add_rechecks_category` | same | pass | the add not repeated; the UNIQUE branch not adopting |
| `core_cat_merge` | same | pass | rename never offering a merge |
| `core_cat_delete_undo` | same (pga half) | pass | the Undo not checking the fold of the name |
| `core_cat_precondition` | same | pass | delete without its precondition |
| `core_cat_prune_race` | same (pga half) | pass | the emptied category kept |
| `core_cat_remove_delete_precondition_name` | same | pass | remove, delete or the merge target without the precondition |
| `core_cat_create_and_assign_undo` | same (pga half) | pass | a second Undo not a no-op |
| `core_snapshot_before_destructive` | same (delete, merge, clear) | pass | delete without its snapshot |
| `core_snapshot_contains_latest_links` | same | pass | the delete snapshot reusing a backup (a debounce) |
| `core_persist_reopen` | same (member of `core_persist_*`) | pass | rename not committed |
| `core_busy_timeout` | same | pass | the writer ignoring its busy timeout |
| `core_snapshot_same_second`, `core_snapshot_rotation_keeps_session_backup` | `categories.rs` tests | pass | earlier agent: a same-name file replaced, a fixed name, no rotation, rotation counting session backups |
| `core_backup_created_reused_and_pruned`, `core_backup_first_write_makes_one_backup` (renamed, tests-7), `core_backup_failure_aborts_write` | same | pass | earlier agent: the backup error not wrapped |
| `core_flag_favorite`, `core_flag_hidden` | same | pass | flag off clearing every link of the game |
| `core_policy_marker_ancestor`, `core_policy_missing_var_is_off`, `core_policy_marker_required`, `core_policy_real_only_when_loaded`, `core_policy_data_dir_ignored_outside_test_mode`, `core_policy_copy_marker_all_ids`, `core_policy_fixture_home_allowed`, `core_policy_testmode_predicate`, `core_policy_cli_real_needs_lutris_tables` | `policy.rs` | pass | earlier agent, nine mutants killed (m1 to m10 but m8); m8 "missing var falls back" survived and its exact text was not kept, so it was not re-checked (a fallback root is refused by the real-folder and marker rules anyway; not proven) |

Tests of this step without a spec id: `every_write_reads_back_in_a_fresh_connection` (seven read-back
mutants killed), `writer_follows_the_policy` (the add without its policy check), `reserved_lutris_categories_are_not_user_categories`,
`rename_checks_the_name_rules`, `name_rules_texts`, `write_errors_map_to_the_toast_table`.

Parts of ids that are not in lco-core (the registry is state.db): the "same registry row" and "after 10 s the
row is gone" of `core_cat_delete_undo`, the pending registry row of `core_cat_prune_race` and
`reconcile_remove_last_member_stays_pending`, the registry row of `core_cat_create_and_assign_undo`. They
need a test in lco-state or lco-ui (data, ui). `core_snapshot_before_destructive` gets its `cats restore`
case in step 3.

### Decisions (this step)

| # | Decision | Spec place |
|---|---|---|
| L1-1 | `lco-core` never opens state.db: writer calls take `CatRef` and return what the registry stores; `plan_create` is pure | 4.3, 12.1, F6 |
| L1-2 | A delete or merge whose category has no pga row changes nothing in pga.db and takes no snapshot (`Deleted.snapshot` and `Merged.snapshot` are `Option<PathBuf>`); a snapshot that could only fail would otherwise block a registry-only delete | 4.3 Delete, D47 |
| L1-3 | The Undo of a delete makes no pga row when no member game is left (Lutris would prune an empty one); it returns `lutris_id: None` and the registry row comes back pending | 4.3 Delete, Undo |
| L1-4 | `undo_add` is a no-op when the add made no link (the game was in already) or the link is gone (a second Undo); a link still there under a category renamed outside the console is `Refusal::Changed` | 6.4, D35 |
| L1-5 | Rename checks the precondition before the merge check, so a category changed in Lutris is refused, never offered for a merge | 4.3 Rename |
| L1-6 | Read-backs compare the id **and** the exact name: a row Lutris made under a reused id with another name is not read as ours (no false "changed" after a remove or delete that worked) | 4.3 Verification, r28-LD-2 |
| L1-7 | D19's "collapse runs of spaces" collapses every white-space run (tab, no-break space) into one space; Lutris's `strip_category_name` does ASCII spaces only, which would allow look-alike twins | D19 |
| L1-8 | The D19 rules live in `lco_core::categories` for now (`normalize_name`, `check_name`, `NameError`, `builtin_names`, `RESERVED_FOLDS`, `NAME_MAX_CHARS`); `core_cat_names` (the fold table) runs in lco-base by 10.6 and is not claimed by this step | D19, D44, 10.6 |
| L1-9 | The id-reuse snapshot is inside `clear_game_categories` (when a backup folder is given), so no caller can forget it (4.8). `clean_stale_categories` in `lco-ui` needs no own `snapshot` call: it already passes the folder, and an `Error::Backup` from the clear means "skip, retry on the next load" | 4.7, 4.8, D74, 12.1 ui row |
| L1-10 | The four ids that compare with Lutris's Python are `#[ignore]`d tests in `tests/fixture_db.rs` (they need the sandbox), run by `readback.sh` in the core-readback step; each puts the fixture's pga.db back when it ends and uses its own backup folder (`home/backups-cats`) | 10.1, 10.7 runner table |
| L1-11 | The UNIQUE branch of the add's insert cannot happen inside `BEGIN IMMEDIATE` after the fold search missed; it is kept as a defence (the spec asks for it) and tested on the insert function itself (`insert_or_adopt`) | 4.3 Add |
| L1-12 | `readback.sh` takes the real Lutris config path from the passwd home and builds with `JOBS` (default 3) | 10.7 |

### Fixes to the left-over work (before the first commit of the writer)

* The read-back of remove, delete and merge looked a category up by id only, so a row Lutris re-made under the
  same id would have turned a write that worked into "changed" (L1-6).
* Delete and merge took a snapshot even when nothing in pga.db changes (L1-2); undo of a delete inserted an
  empty category when no member was left (L1-3).
* Rename returned a merge before checking that the category was unchanged (L1-5).
* No Undo of an add existed (6.4 "one Undo covers both"): `undo_add` (L1-4).
* No test seam for "Lutris prunes between commit and read-back": a test-only thread-local hook
  (`AFTER_COMMIT`, compiled only under `cfg(test)`).
* A merge into itself is refused.

### Files outside the row's list that this step changed

* `crates/lco-ui/src/hub.rs` (ui): the test `a_game_that_took_over_an_id_does_not_inherit_the_old_games_categories`
  now expects the first-write backup **and** the id-reuse snapshot (3b321a6 added the snapshot; the test
  counted one file). Test only.
* `crates/lco-ui/src/identity.rs` (ui): the same change in `identity_with_real_lutris_operations` (an
  ignored test run by `tests/integration-core/run.sh identity`). Test only.
* `crates/lco-core/tests/fixture_db.rs` and `crates/lco-core/tests/readback.sh`: the comparison tests and their
  runner (lco-core is the row's crate; listed because 12.1 names files one by one).
* `tests/integration-core/run.sh` (the row's): the `db` scenario skips the four `core_cat_*` comparison tests
  (they need `LCO_FIXTURE_RW`), and the builds use `JOBS` (default 3).

### What was reused

`rusqlite` (in the lock file), the existing `backup_before_write`, `set_flag`, `clear_game_categories`,
`list_backups` and `utc_stamp` of `categories.rs`; `icu_normalizer` 2.4.0 (already a workspace dependency, the
crate `lco_base::fold` uses) for NFC; `lco_base::fold` for every duplicate and adopt check; the
`lutris_flags.py` / `isolate.sh` / `build_fixture.py` path of phase 2 for the Lutris comparisons; Lutris
0.5.22's own `Game.add_category`, `Game.remove_category`, `categories.redefine_category`,
`categories.remove_category` and `remove_unused_categories` as the reference. No new crate.

### Runs of this step

* `cargo test -p lco-core -p lco-desktop -p lco-ui -j 3`: exit 0 (lco-core 147 passed; lco-ui 603 passed,
  3 ignored).
* `cargo clippy -p lco-core -p lco-desktop -p lco-ui --all-targets -j 3 -- -D warnings`: exit 0; `cargo fmt --all -- --check`: clean.
* `crates/lco-core/tests/readback.sh`: "readback ok" (the four comparisons and the flag round trip).
* `tests/integration-core/run.sh db identity`: ALL GREEN; `run.sh cold gui stubborn f5_cold f5_gui` (hidden,
  nested KWin through `run-hidden.sh`): ALL GREEN. `run.sh` now builds with `JOBS` (default 3) instead of
  `-j4`; `run.sh db` passed again after that change.
* Not run in this step: `make helper-test` (the gate branch is not merged here and no helper exists yet),
  `tests/install-test.sh` (`install.sh` is untouched in this step).
* Before and after each Lutris-touching run: `~/.config/lutris` absent, the real `pga.db` 135168 bytes,
  mtime 1795467432, unchanged. User data listings: `user-data-start-2.txt` and `user-data-end-2.txt` in the
  scratch folder.

### Contract notes (for the lead and the gate agent)

* `tests/lint/ignore.allow` (gate) needs four lines for the ignored comparison tests, each read from
  `core-readback.log`: `crates/lco-core/tests/fixture_db.rs core_cat_create_assign core-readback`, and the
  same for `core_cat_rename`, `core_cat_delete` and `core_cat_unassign` (the line format is the gate's;
  this is the content).
* Spec 4.3 "Delete" could say: "A category that has no pga row changes nothing in pga.db and takes no
  snapshot" (L1-2); and "Undo with no member game left makes no pga row" (L1-3).
* Proposal: move the D19 rules (`normalize_name`, `check_name`, `NameError`) to `lco-base` (a `names`
  module), so `lco-state` uses the same normalisation for tags, statuses and enum options and
  `core_cat_names` tests one function with its exact texts in lco-base. Until then they are
  `lco_core::categories::*`.

### For the final round

* L1 (live): a category made, renamed, filled, emptied and deleted by the console is seen by a running Lutris
  window after its refresh or restart (no hidden test can show the real window).

### Open items (steps 2 and 3, and others)

* Step 2 and 3 of this row: `helper/` (4.4), `lutris_helper.rs`, the journal reconcile, `LutrisProbe` and
  `procinfo`, `cats restore` (`restore_plan` with `lco_base::detail_suffix`) and `cli_cats.rs` bodies,
  `scripts/install.sh`, `tests/install-test.sh`, `scripts/check-real-ymls.sh`, `scripts/live-*.sh`,
  `tests/live/`, `tests/integration-core/cats-restore.sh` and `identity-real-lutris.sh`,
  `docs/phase4/api-lutris.md` (M1 exit).
* `core_cat_id_never_reused` (D78: `console_category.id` is AUTOINCREMENT, state.db) has no test yet; it is a
  `core_` id about a state.db table, so its owner should be settled (data's 0005 or a lco-ui test).
* `crates/lco-ui/src/snapshot.rs:157` has `name.rsplit('-')`, which `lint_one_witness` (10.9) may flag; it
  is not the identity witness (ui's file, not touched).

## Step 2 of 3 (label p4-lutris-s2)

The step: the Python helper of 4.4 (`helper/`), `crates/lco-core/src/lutris_helper.rs`, the journal reconcile
at start, the `helper_*` tests, `helper/README`, and the bodies of `--check-helper` and `--helper-path`.
The gate branch was merged first (a6dc798) for `build_fixture.py --yml-shapes`, `tests/helper-test.sh`
and `tests/lint/helper_guard.sh`.

### What was built, by spec section

| Spec | What | Commit |
|---|---|---|
| 4.4 component, protocol | `helper/lco_lutris_helper.py` and the package `helper/lco_helper/` (wire, places, store, mask, pga, lutris_side, methods, main). One JSON request on stdin (4 MiB at most); the real stdout is moved aside before anything imports gi or Lutris and fd 1 points at stderr, so the reply is the one `LCO1 <json>` line; progress lines `LCO1 {"phase":...}` on stderr (`committing`; tests also see `waiting-lutris-save` and `stopped`); exit 0 reply, 2 refusal, 1 crash (`internal`, traceback on stderr) | 09ae88d |
| 4.4 setup rules | `gi.require_version` Gtk and Gdk 3.0 before `import lutris`; `init_lutris` never called (an AST check in `helper_info`); the helper's own `XDG_CACHE_HOME` (`<data home>/lutris-console/helper-cache`, 0700) set by the helper itself as well as by the console; `cache_dir_custom` reported; `~/.config/lutris` checked before and after each call (`config-dir-appeared`); `steamgrid/` never read; pga.db opened with its own `file:...?mode=ro` connection and refused when missing | 09ae88d |
| 4.4 `root`, 4.9 | `wrong-root` unless the request's `root` is `settings.DATA_DIR` (realpath). In test mode (the `fakes_required` predicate: `LCO_TEST_MODE` 1/true or `LGUI_FIXTURE`) the root and the console folder each need a `.lco-fixture` marker (the lookup mirrors `policy::find_marker_with`), and an id below 900000 is refused unless the marker says `mode=copy` | 09ae88d, cf03304 |
| 4.4 methods | `info`, `schema` (Lutris's option lists as its Configure window builds them: `game_options`, `get_runner_options()`, `sysoptions.with_runner_overrides`, minus options whose `scope` leaves out "game"; every row with Lutris's own `type`, choices and defaults evaluated like `WidgetGenerator`, `raw` only when the file holds the key, `inherited_from`, and `inherited` per entry for mappings), `apply`, `restore`, `list-backups`, plus `journal` and `option-table` (L2-1, L2-7) | 09ae88d |
| 4.4 `apply` steps 0 to 8 | the flock per game (busy-other-save); the pga row and the file checks (not-installed, symlinked-config, read-only-config, config-dir-not-writable); the `.tmp` rule (older than 10 s removed and reported `stale_tmp_removed`, D56; a fresh one: 300 ms once, then lutris-saving); the strict read (corrupt-config); the sha256 precondition (changed-outside); unknown-option and the strict type check per Lutris type (bad-value with `key` and `expected`); env-copy-inherited; 5b unchanged with no backup; 5c the loaded-sections and sha check before the backup; the backup (O_EXCL, lowest free NNN, 0600 in 0700 folders, the oldest and the newest 10 kept); the journal `begin`; the sha check again right before `save()`; set or pop only the changed raw keys and `LutrisConfig.save()`; the verify (strict reread and a fresh `LutrisConfig`, falsy top-level keys dropped on both sides) and on failure the old bytes put back (verify-failed); the journal `done` | 09ae88d |
| 4.4 `restore` steps 0 to 10 | the lock; the backup name rule on the resolved path (bad-value, key `backup`); the current configpath as the destination; the suffix rule (other-install); the apply step 1 refusals and the `.tmp` rule; the sha precondition (a corrupt current file allowed, a missing one refused not-installed); the backup parsed strictly (corrupt-backup); a backup of the current file and the journal `begin` with `target_sha256`; `<yml>.lco.tmp`, fsync, `os.replace`, fsync of the folder; the verify and the put-back; the journal `done` | 09ae88d |
| 4.4 step 9, D40 | masking of every key and of `NAME=value`, `--NAME=value` and `--NAME value` tokens in free text, in replies and the journal; the masked compare (`differs`, `unknown` for a value that is equal only after masking, `equal`) | 09ae88d |
| 4.4 step 6, D56 | the journal reconcile: the helper call `journal` takes each game's lock with `LOCK_NB` (busy: every open `begin` is reported `live` and left alone), decides each open `begin` (file missing: interrupted; sha equal to `before_sha256`: dropped and the line removed; a restore whose file equals `target_sha256`: recovered; an apply whose file holds every asked value by masked compare: recovered; else interrupted) and appends `done` with the result | 09ae88d |
| 4.4, 12.1 (`lutris_helper.rs`) | `HELPER_REL` (the one path constant), `helper_path()`, `console_data_dir()` (and `categories::backup_dir()` now uses it: one data-home rule); `HelperCmd` (python, script, data home, env; `installed(python)`), `run`/`call`: `python -I <script>` in its own process group with `XDG_CACHE_HOME` = the helper cache (made 0700 here), the request written by a thread, stdout and stderr read by threads, the `committing` line seen on stderr; killed (the whole group, before the child is reaped) when there is no `committing` within 10 s; after `committing` never killed: 30 s more, then left to finish with a reaper thread (`Timeout { committing: true }`); exactly one `LCO1` line and an exit code that agrees with it, else `NoReply` or `BadReply`. Typed replies `Info`, `Schema`/`OptionInfo` (absent `raw` kept apart from `null`), `ApplyReply`, `RestoreReply`, `BackupEntry`, `JournalEntry`; `Refusal`; `HelperError::cause()` gives the cause lines of D73 | 332ae14 |
| 4.4 (`--check-helper`, `--helper-path`), D73 | `check_helper(cmd)` gives `ok helper <v> lutris <v> python <path>` or the cause; `cli_cats`: `--helper-path` prints `helper_path()` (exit 0), `--check-helper [--python <path>]` prints the line (exit 0) or the cause (exit 1), a bad `--python` is exit 2 | 332ae14 |
| D56 (console side) | `journal_has_open_begins` (a scan of the jsonl files, so a clean start starts no Python), `reconcile_journal(cmd, root, game_key)`, `rows_of_entries` and `EditRow` (the `properties_edit` row, with `EditResult` = the CHECK list of 0005; `from_apply`, `from_restore`); the caller inserts the rows and shows the interrupted notice (lco-core does not open state.db) | 332ae14 |
| 10.1 helper | 65 `test_<id>` methods in `helper/tests/` on throwaway ymls of `helper/tests/fixtures/` (the shapes of the gate's `--yml-shapes`) with hand-written expected files, `golden/option-table.json`, an audit-hook runner (`audit_run.py`) for the no-network, no-steamgrid and no-log-write checks | 0518f9a, b511682, cf03304 |
| 12.1 | `helper/README`; `tests/integration-core/run.sh helper` (the binary's two entries on the real helper and the real Lutris inside isolate.sh); `tests/install-test.sh` builds with `JOBS` (default 3) | e372d6b, the record commit |

### Test ids delivered by this step

Helper ids (`tests/run-id.sh helper <id>`, `make helper-test`): all 65 pass on the gate's fixture
(`build_fixture.py --yml-shapes --epoch 1795210000`, isolate.sh `clean`). Each was shown to fail by a mutant of
the helper (a copy of `helper/` with one text change, run with `LCO_HELPER_ROOT=<copy> tests/helper-test.sh
--reuse -k test_<id>`; runner and results in `~/Dev/sandbox/lco-p4/p4-lutris-s2/mut/`, `run.py`,
`results-run1.txt`, 66 mutants, all killed; `helper_fixture_marker_required` survived the first run (two
marker checks hid each other) and was strengthened in cf03304, then both checks were killed one at a time).
`helper_apply_*` is the prefix of the `helper_apply_*` ids below.

| Id | File | Status | Shown to fail by |
|---|---|---|---|
| `helper_info` | test_info.py | pass | `cache_dir_custom` not reported |
| `helper_untested_version_banner` | test_info.py | pass | `tested` always true |
| `helper_import_fails_unavailable` | test_info.py | pass | ok:true on an import failure |
| `helper_log_noise_tolerated` | test_info.py | pass | stdout not moved aside |
| `helper_cache_not_lutris`, `helper_no_lutris_log_write` | test_info.py | pass | the helper's own `XDG_CACHE_HOME` not set |
| `helper_no_network` | test_info.py | pass | an injected socket connect |
| `helper_never_reads_steamgrid` | test_info.py | pass | an injected open of `steamgrid/config.json` |
| `helper_no_config_dir` | test_info.py | pass | the `~/.config/lutris` guard off |
| `helper_wrong_root_refused` | test_info.py | pass | the root check always true; the fixture-id rule off |
| `helper_fixture_marker_required` | test_info.py | pass | the root's marker check off; the console folder's marker check off |
| `helper_fixtures_have_no_real_data` | test_info.py | pass | a `~` path added to a fixture yml |
| `helper_pga_missing_not_created` | test_info.py | pass | a plain read-write sqlite connect |
| `helper_schema_wine` | test_schema.py | pass | the scope filter off |
| `helper_schema_linux` | test_schema.py | pass | the system branch of `inherited_from` removed |
| `helper_schema_steam` | test_schema.py | pass | no runner options |
| `helper_schema_env_raw_inherited` | test_schema.py | pass | the runner level of the env skipped |
| `helper_schema_walk_gate` | test_schema.py | pass | the system section left out of the table |
| `helper_not_in_pga` | test_schema.py | pass | `WHERE id = ? OR 1` |
| `helper_not_installed_refused` | test_schema.py | pass | the `installed = 0` check removed |
| `helper_apply_roundtrip`, `helper_reset_inherits` | test_apply.py | pass | a `null` not popped |
| `helper_env_semantics`, `helper_env_no_edit_unchanged` | test_apply.py | pass | the inherited env merged into the file |
| `helper_env_override_disable` | test_apply.py | pass | `explicit_env` ignored |
| `helper_env_copy_inherited_refused` | test_apply.py | pass | the env-copy check off |
| `helper_runner_mapping_raw` | test_apply.py | pass | a runner mapping merged with the level below |
| `helper_apply_bad_value` | test_apply.py | pass | a bool coerced; a bool taken as a range integer |
| `helper_corrupt_refuses` | test_apply.py | pass | a lenient read (`{}` on a parse error) |
| `helper_changed_outside` | test_apply.py | pass | step 4 off |
| `helper_tmp_exists` | test_apply.py | pass | every `.tmp` treated as stale |
| `helper_unknown_option` | test_apply.py | pass | unknown keys skipped |
| `helper_race_before_save` | test_apply.py | pass | the 5c check off; the step 7 sha check off |
| `helper_symlink_refused` | test_apply.py | pass | the link check off |
| `helper_readonly_yml`, `helper_readonly_dir` | test_apply.py | pass | each access check off |
| `helper_unchanged_makes_no_backup` | test_apply.py | pass | 5b off |
| `helper_refused_save_makes_no_backup` | test_apply.py | pass | the backup taken before step 4; 5c off |
| `helper_save_junk_steam_yml` | test_apply.py | pass | the verify keeps falsy top-level keys |
| `helper_lutris_save_roundtrip_expected_diff` | test_apply.py | pass | an expected file changed (key order) |
| `helper_verify_failure_restores` | test_apply.py | pass | no put-back on a failed verify |
| `helper_stale_gui_overwrite` | test_apply.py | pass | the compare always "equal" |
| `helper_overwritten_detected` | test_apply.py | pass | the compare always "equal"; a missing key counted as equal |
| `helper_overwritten_masked_compare` | test_apply.py | pass | no "unknown" result |
| `helper_backup_prune` | test_backups.py | pass | 11 newest kept |
| `helper_backup_original_has_comments` | test_backups.py | pass | the oldest pruned too |
| `helper_backup_by_game_key` | test_backups.py | pass | restorable by configpath equality |
| `helper_backup_modes` | test_backups.py | pass | folders 0777 and not chmodded |
| `helper_backup_same_second` | test_backups.py | pass | always sequence 001 |
| `helper_two_writers_lock` | test_concurrency.py | pass | no 300 ms wait for a fresh `.tmp` |
| `helper_stale_tmp_removed` | test_concurrency.py | pass | stale after 60 s |
| `helper_two_applies_one_game` | test_concurrency.py | pass | a busy lock counted as taken |
| `helper_lock_released_on_kill` | test_concurrency.py | pass | a lock file made with O_EXCL instead of flock |
| `helper_journal_kill_before_write` | test_concurrency.py | pass | no `before_sha256` check |
| `helper_journal_kill_after_write` | test_concurrency.py | pass | never recovered |
| `helper_journal_interrupted` | test_concurrency.py | pass | recovered without the value compare |
| `helper_journal_skips_live_helper` | test_concurrency.py | pass | the lock ignored |
| `helper_restore_after_rename` | test_restore.py | pass | the destination from the backup's name |
| `helper_restore_other_install_refused` | test_restore.py | pass | the suffix check off |
| `helper_restore_sha_precondition` | test_restore.py | pass | the `expect` check off |
| `helper_restore_atomic_replace` | test_restore.py | pass | the destination written in place |
| `helper_restore_bad_name` | test_restore.py | pass | a linked backup accepted |
| `helper_restore_corrupt_backup` | test_restore.py | pass | the backup read leniently |
| `helper_restore_journal` | test_restore.py | pass | no `done` line |
| `helper_restore_missing_yml_refused` | test_restore.py | pass | the missing-file check off |

Rust (`crates/lco-core/src/lutris_helper/tests.rs`, `tests/run-id.sh lco-core <id>`):

| Id | Status | Shown to fail by |
|---|---|---|
| `core_check_helper_reports_cause` (missing file, missing python as a path and as a bare name, an import failure through a stub `lutris` that raises, a timeout, and the ok line through a stub with `__version__`) | pass | the missing-file check removed; `NotFound` at spawn not mapped to the python cause; `info.ok` ignored; the timeout off |

Tests without a spec id, each shown to fail (runner `rust_mut.py`, results `rust-results.txt`):
`noise_around_the_reply_is_ignored` (any `phase` taken for `committing`; the cache variable not passed; the
cache folder 0755), `reply_lines_follow_the_protocol` (the first of two reply lines taken),
`exit_codes_must_match_the_reply` (exit code ignored when the reply has no code),
`killed_before_committing_with_what_it_started` (`kill` of the pid instead of `killpg`: the helper's child
lives; the timeout off), `never_killed_after_committing` and `left_to_finish_after_the_wait` (the deadline
after `committing` kept at the kill timeout; a kill when the wait ends), `paths_follow_the_data_home` (a
relative `XDG_DATA_HOME` accepted), `journal_open_begins_cheap_check` (a closed `begin` counted; any
`.jsonl` name read), `reconcile_starts_python_only_for_an_open_begin` (the helper started on every start),
`journal_entries_become_rows` (`dropped` not counted; a `live` key not kept; a `live` key listed twice),
`edit_results_are_the_table_check_list` (`verify_failed` spelled with an underscore),
`typed_replies_keep_absent_apart_from_null` (`raw: null` read as absent; a row for `unchanged`); in
`cli_cats`: `helper_path_prints_the_one_path_and_exits_0` (exit 1),
`check_helper_reads_python_and_reports_a_cause_with_exit_1` (a cause with exit 0; `--python` ignored).
25 Rust mutants in all (`rust_mut.py`, `rust-results-run1.txt` and `-run2.txt`), all killed: in the first run
`left_to_finish_after_the_wait` alone did not catch "deadline kept at the kill timeout" (its time limit was
loose) and one mutant did not compile; the test was tightened (4136f40) and the mutants rerun.

### Decisions (this step)

| # | Decision | Spec place |
|---|---|---|
| L2-1 | The journal reconcile is a helper call (`journal`) and the console writes the rows. Deciding "the file now holds the new values" needs the YAML and the masked compare, and Cargo.lock has no YAML crate; one implementation of the compare serves the reconcile and `helper_overwritten_*`. Rust only scans the jsonl files for an open `begin`, so a clean start starts no Python | 4.4 step 6, D56 |
| L2-2 | Known window: the helper closes a `begin` (its `done` line with the result) before the console writes the `properties_edit` row, so a console crash between the two loses that one row (the backup and the journal line stay). A second "ack" call would double the start cost for a rare case | D56 |
| L2-3 | A landed save whose asked value holds a secret cannot be compared (only the mask is kept): the reconcile says `interrupted`, never a guessed `recovered` | 4.4 step 6, D40, D79 |
| L2-4 | The helper sets its own `XDG_CACHE_HOME` too (not only the console), so a helper started by hand or by a test can never write the live `lutris.log` | 4.4 setup rules |
| L2-5 | The helper applies 4.9 itself in test mode: the same test-mode predicate and marker walk as the Rust side; root and console folder both need a marker; ids below 900000 need `mode=copy` | 4.9 |
| L2-6 | Test hooks `LCO_HELPER_STOP`, `_RELEASE`, `_FAIL`, `_NOW`, `_PYPATH`, honoured only in test mode under markers; stderr phases `stopped` and `waiting-lutris-save` besides `committing` (tests wait for a phase, never sleep) | 10.1 |
| L2-7 | `option-table` method: the static option table of every runner for `helper_schema_walk_gate`, compared with `helper/tests/golden/option-table.json`; a diff prints what to copy | 4.4 command-like keys |
| L2-8 | Lutris's option `validator` callbacks are not run; the strict type check of step 5 is the check | 4.4 step 5 |
| L2-9 | Options whose Lutris `scope` leaves out "game" (e.g. `runner.visible_in_side_panel`) are not in `schema`: Lutris does not show them in a game's Configure window | 4.4 schema |
| L2-10 | An empty yml or a non-mapping top level is `corrupt-config` | 4.4 step 3 |
| L2-11 | The helper runs as `python3 -I <file>` (isolated: no `PYTHONPATH`, no user site-packages, no current folder on `sys.path`), so a stray `json.py` or a `PYTHONPATH` cannot change what it imports. Cost: a Lutris installed only in the user's site-packages is not found (Arch's Lutris is a system package). The entry file puts its own folder last on `sys.path` (Lutris finds its data through `sys.path[0]`, `L/util/datapath.py`) | 4.4 component |
| L2-12 | A game missing from pga.db and a missing pga.db are `not-installed` (no new code); a bad backup name is `bad-value` with `key: backup` | 4.4, 6.2 |
| L2-13 | `--check-helper` prints both the ok line and the cause on stdout (one line, what `install.sh` captures); it takes `--python <path>` because the entries run before the config is loaded, so the setting `lutris_python` is not read there; a bad `--python` is a usage error (exit 2) | 4.4, D73, 12.1 |
| L2-14 | The kill before `committing` goes to the helper's own process group (`process_group(0)`), sent while the child is not reaped (its id cannot be reused); after `committing` nothing is ever signalled | D56 |
| L2-15 | A reply counts only when the exit code agrees with it (0 and no `code`; 2 and a `code`; 1 and `internal`) and stdout has exactly one `LCO1` line; stdout is capped at 8 MiB, stderr at 256 KiB, and the readers get 2 s after the exit (a grandchild holding a pipe cannot hang the console) | 4.4 protocol |
| L2-16 | `properties_edit.backup_path` holds the full path of the backup; a recovered restore is logged `recovered` (the entry's `kind` says it was a restore) | 0005, 4.4 step 9 |
| L2-17 | `categories::backup_dir()` calls `lutris_helper::console_data_dir()`: one data-home rule for the category backups and the helper | 4.4, 4.8 |
| L2-18 | `HelperCmd::installed` computes paths only; nothing is created before the helper file is found (a missing helper creates no folder) | 4.4 |

### What was reused

* Lutris 0.5.22's own code, run by the helper: `LutrisConfig` (levels, `raw_*_config`, `save()` with its
  `.tmp` and rename), the option lists (`runner.game_options`, `get_runner_options()`,
  `sysoptions.with_runner_overrides`) and the GUI's evaluation rule of `WidgetGenerator`; in the tests
  `rename_config`, `Game.uninstall`, `schema.syncdb` and `games.get_game_by_field`.
* The phase 2/3 prototype `lco_props.py` (the option-evaluation pattern), read and rewritten.
* PyYAML (system, what Lutris uses) for the strict read; Python's stdlib (`fcntl`, `sqlite3`, `json`,
  `unittest`, `sys.addaudithook` for the no-network and no-read checks). No pip package, no pytest.
* The gate's `build_fixture.py --yml-shapes`, `tests/helper-test.sh`, `tests/bench/isolate.sh`,
  `tests/lint/helper_guard.sh`, `tests/run-id.sh`.
* Rust: `serde`/`serde_json`, `nix` (killpg, already a dependency with the `signal` feature), `std::process`;
  no new crate (no YAML crate and no wait-timeout crate in Cargo.lock: the wait is a `try_wait` poll on a
  channel).
* Nothing found to reuse for the protocol itself: Lutris has no machine interface for its game options
  (its `lutris -l -j` lists games only).

### Runs of this step

* `make JOBS=3 helper-test`: "helper-test: PASS (Ran 65 tests in 54.062s)" (fresh fixture, every id of
  `tests/lint/ids.py --list helper` has its `ok` line). `tests/lint/helper_guard.sh`: PASS
  (helper-guard-self-test, `lint_helper_guard_import` on 6 files, `helper_tests_refuse_real_home`).
* Mutants: the helper 66 (two runs, `run.py`), the Rust side 25 (`rust_mut.py`): all killed (above).
* `cargo test -p lco-core -p lco-desktop -p lco-ui -j 3 --no-fail-fast`: exit 0 (lco-core 160 passed, 7 and 5
  ignored in the integration files as before; lco-desktop 18 + 2; lco-ui 605 passed, 3 ignored). The first
  run had one failure outside this row: `lco-desktop/tests/private_bus.rs` `real_code_paths_against_stand_in_services`
  panicked at line 415 with `Busy` after 0.04 s; three runs of that file alone and the full rerun passed
  (open item: flaky under load, not this row's code).
* `cargo clippy -p lco-core -p lco-desktop -p lco-ui --all-targets -j 3 -- -D warnings`: clean;
  `cargo fmt --all -- --check`: clean; `scripts/check-secrets.py`: ok; `scripts/check-docs.py`: ok.
* `make JOBS=3 lint-partial`: every lint passes but two baselines of the gate: `lint_no_ignore` (the four
  ignored `core_cat_*` comparisons of step 1) and `lint_write_sites` (the two `cli_cats` entries); the exact
  allow lines are in the contract notes. A third hit, the word `skip` as a parameter name in
  `helper/tests/hlib.py`, was this step's and is fixed (`leave_out`).
* `tests/integration-core/run.sh helper db`: ALL GREEN. `helper` (new): `--helper-path` prints the fixture's
  helper path; `--check-helper` gives `ok helper 1.0.0 lutris 0.5.22 python /usr/bin/python3` with the real
  Lutris; helper-cache 0700; the fixture's `~/.cache` unchanged and Lutris's log in helper-cache; a missing
  python and a missing helper give their cause with exit 1. `db`: 1 passed.
* `JOBS=3 tests/install-test.sh` (fake home; `install.sh` is unchanged in this step, run to show the binary with
  the new entries still installs and runs): exit 0, 37 `ok` lines, no `FAIL`. Its release build now uses
  `JOBS` (default 3) instead of `-j 4`.
* Before and after every Lutris-touching run: `~/.config/lutris` absent; the real `pga.db` 135168 bytes,
  mtime 1795467432, unchanged. User data listings `user-data-start.txt` and `user-data-end.txt` in
  `~/Dev/sandbox/lco-p4/p4-lutris-s2/`: no difference.

### Contract notes (for the lead and the gate agent)

* 6.2 error table, three more helper codes, all shown as "Lutris options are not available" followed by the
  cause line: `import-failed` (cause `import lutris failed: <text>`), `config-dir-appeared` (`~/.config/lutris`
  appeared during the call; the helper stopped) and `internal` (a bug of the helper, exit 1). Exact text to
  add after the `not-installed` entry: "`import-failed`, `config-dir-appeared`, `internal`: "Lutris options
  are not available" followed by the cause line."
* 4.4 Methods table, two more rows: `journal` | `{root, game_key?}` | `{entries: [{game_key, id, result
  (dropped|recovered|interrupted|live), lutris_id, configpath, backup, kind, changes, before_sha256,
  after_sha256, helper_version, lutris_version, at}]}`; `option-table` | `{}` | `{table: {runner: {game|runner|system:
  [{key, type, choices}]}}}`. And `info` carries `cause` when `ok` is false.
* 4.4 component: "run with the interpreter (`python3 -I <file>`)" (L2-11); "`lutris-console --check-helper
  [--python <path>]`" (L2-13).
* 4.4 step 1: "the game missing from pga.db, or pga.db missing" are `not-installed` (L2-12).
* The setting `lutris_python` does not exist yet in `Config` (not this row's file): its owner adds it; the
  Properties page passes it to `HelperCmd::installed(Some(path))`.
* `docs/api.md`: one line for `lco_core::lutris_helper` (helper path, `HelperCmd`, typed replies,
  `check_helper`, `reconcile_journal`, `EditRow`).
* For the Properties page (ui): call the helper off the UI thread; show "Saving..." and after 3 s "Taking
  longer than usual"; `HelperError::Timeout { committing: false }` is "Lutris options did not answer,
  nothing was changed"; `Timeout { committing: true }` should say the save is still finishing (the next
  journal reconcile writes its row); write the `properties_edit` row from `EditRow::from_apply` /
  `from_restore`; at start, `reconcile_journal` only on a real, accepted library (D70), and again for one
  game when its Properties opens and the game key was `live`.
* `tests/lint/write_sites.allow` (gate) needs two lines for the entries of 4.4 that start the helper or
  name its path (`lint_write_sites` counts every `lutris_helper::` outside `lutris_helper.rs`):
  `crates/lco-ui/src/cli_cats.rs | run | --helper-path prints the one helper path and --check-helper builds the installed HelperCmd (spec 4.4, D73, 12.1); no Lutris write | permanent`
  and
  `crates/lco-ui/src/cli_cats.rs | check_helper_line | --check-helper runs the helper's info call (spec 4.4, D73); no Lutris write | permanent`.
  The Properties page (ui) will add more such sites; the lint's own text says "the helper spawn", so it
  may be simpler for the gate to allow read-only calls (`helper_path`, `check_helper`, `info`, `schema`,
  `list_backups`) by name.
* Still open from step 1, exact text for `tests/lint/ignore.allow` (gate; `lint_no_ignore` fails without
  them): `crates/lco-core/tests/fixture_db.rs | core_cat_create_assign | needs a writable synthetic fixture and Lutris; run by crates/lco-core/tests/readback.sh (step=core-readback) | permanent`,
  and the same line with `core_cat_rename`, `core_cat_delete` and `core_cat_unassign`.
* G-22 (`LCO_IT_PART` in `tests/integration-core/run.sh` is this row's, step 3).

### For the final round

* L4 (live): an overwritten edit with a real Lutris Configure window open (the scripted stale save is
  `helper_stale_gui_overwrite`; no hidden test can show the real window).
* A first `--check-helper` on the user's machine after `install.sh` (step 3): the real data home, the real
  `lutris.conf`; only `helper-cache/` may appear under `~/.local/share/lutris-console`.

### Open items

* Step 3 of this row: `scripts/install.sh` (helper install, `--helper-path`, the `+e2e` refusal, the roots and
  `uninstall --purge` keeping `backups/` and `helper-cache/`) with `tests/install-test.sh` and
  `core_helper_path_single_source`; `LutrisProbe`, `procinfo` and the D-Bus read; `cats restore` and
  `--identity-probe`; `scripts/check-real-ymls.sh`, `scripts/live-*.sh`, `tests/live/`,
  `tests/integration-core/cats-restore.sh` and `identity-real-lutris.sh`; `docs/phase4/api-lutris.md`.
* `core_yaml_watch_tick` (lutris, lco-core) is not built: the 2 s tick on the game file and the compare of the
  remembered (masked) texts with a fresh `schema` reply. It needs the D40 mask rule in Rust (the helper has it
  in Python, `lco_helper/mask.py`); proposed for step 3 next to `LutrisProbe`.
* The Properties page itself (ui) and the `properties_edit` insert (data, `lco-state`) use this module; not
  this row's.

## Step 3 of 3 (label p4-lutris-s3)

The step: `LutrisProbe` (the D-Bus read in `lco-desktop`, `procinfo`), the live-round guard, the `cats restore`
function of 4.8 and its subcommand file `crates/lco-ui/src/cli_cats.rs`, `--identity-probe`, `scripts/install.sh`
(the helper, `--helper-path`, the `+e2e` refusal, the helper root) with `tests/install-test.sh`, the live-round
scripts with `tests/live/`, `tests/integration-core/cats-restore.sh` and `identity-real-lutris.sh` (basic part),
`lutris_reads_console_writes.py`, `scripts/check-real-ymls.sh`, and the M1 exit `docs/phase4/api-lutris.md`.

### What was built, by spec section

| Spec | What | Commit |
|---|---|---|
| 6.2, 4.6, D55 | `lco_desktop::lutris`: `lutris_on_session_bus()` and `name_has_owner_at(address, name)` (zbus `DBusProxy::name_has_owner`, 2 s limit through `bus::block_within`; `Err` when the bus cannot be reached, never a "no"). `procinfo::cmdline_is_lutris` and `lutris_pid` (this user's processes, not this one). `lco_core::lutris_probe`: the trait `LutrisProbe`, `ProcScan`, `BusThenProc` (the bus first, the `/proc` scan only on `Err`; `probe()` says which answered), `FixedProbe` | a5804f1, 9400313 |
| 4.9, 11 L0 (safety-11e, safety-9) | `policy::LiveGuard` (`LCO_LIVE_GAME_ID`: unset, `none`, one id, anything else refuses every save) and `WritePolicy::check_yml_save(root, game_id, &LiveGuard)`; `HelperCmd::apply` and `restore` take the policy and check it with the guard before any process starts (`HelperError::NotWritten`) | 88ffb60 |
| 4.8 | `categories::restore_plan` (dry run: both databases read-only) and `Writer::restore` (`--yes`): the identity rows are a plain argument (`IdentityRow`); a snapshot link maps to a current game by identity (the identity at the same id first, else exactly one candidate, a tie broken only when fingerprint and config suffix both match) and only when the game at that id now is the same game (`OtherGameAtId`); only missing links come back, a gone category is created by name; user categories only, `favorite` and `.hidden` only when `--category` names them; one `BEGIN IMMEDIATE` after the first-write backup and a `pga-snap.` snapshot, the plan made again inside it, a read-back after; nothing missing writes nothing and takes no snapshot; `service_id` read as integer or text | a7ba697, dd72bf7 |
| 4.8, 4.9, F6 (`cli_cats.rs`) | `lutris-console cats restore <snapshot> [--category NAME] [--yes] [--state-db FILE]`: the policy of `resolve_cli`; state.db `<fixture root>/state.db` under `Fixture`, else the console's; `--state-db` through `state_db_arg_allowed`; `game_identity` read through `lco-state` (`open_no_migrate(path, true)`), retired identities left out and counted; the plan, the summary lines, exit 0/1/2. `--identity-probe <pga.db> [--state-db FILE]` (test mode only): `Library::load`, `Identity::scan_state` on the scratch state.db (made on the first run) or an in-memory one, one line per game with its key and op (`kept`, `minted`, `rebound`, `revived`), `cats_stale`, the retired and missing keys | dd72bf7, 33e5f0d |
| 12.1 (`install.sh`), 9 | the helper (`lco_lutris_helper.py`, `lco_helper/**/*.py`) installed at `$DATA/lutris-console/helper/` with `DATA` = `XDG_DATA_HOME` only when absolute; `--helper-path`; the binary's own `--helper-path` must name the same file, else refused; a binary whose `--version` ends in `+e2e` refused before anything is written; the helper folder joins the install roots of `install.sh` and `uninstall.sh`; uninstall also removes the helper's `__pycache__` and the empty helper folders; the closing line names `lutris-console --check-helper` | 837c693 |
| 12.1 (`install-test.sh`) | install and upgrade keep `state.db` (with `-wal`, `-shm`), `backups/` (snapshots, yml backups, journal, locks), `helper-cache/` and the user's files; a plain uninstall keeps them and takes the helper with its byte-code; `uninstall --purge --yes` keeps `backups/`; an upgrade removes a helper module an older install shipped; `+e2e` refused with nothing written (and a control stub installs); a stub naming another helper path refused; the installed binary's `--check-helper` in a fixture home says ok, and with the helper deleted gives its cause | 837c693, 33e5f0d |
| 11 (L6 is gone), 10.8 | `tests/integration-core/identity-real-lutris.sh [basic\|rename\|all]` with the driver `identity_real_lutris.py`: Lutris 0.5.22's own `Game.uninstall`, the Configure window's runner-change save (`_switch_runner` then `on_save`), `Game.delete`, categories, and the Add Game save that reuses the freed id, each followed by `--identity-probe` on one scratch state.db; the driver checks HOME and every XDG_* folder before it imports Lutris (three negative controls). `rename` is a stub until the data merge (R3-2) | c87cbd4, 33e5f0d |
| 10.1 | `tests/integration-core/cats-restore.sh` (`it_cats_restore_cli`) with the driver `crates/lco-core/examples/cats_op.rs` (the console's own writer, `Fixture` policy only); `run.sh` scenarios `cats_restore` and `identity_real`, `LCO_IT_PART` (G-22) | b62b8ed, c87cbd4 |
| 10.1 | `crates/lco-core/tests/lutris_reads_console_writes.py` and its driver test in `fixture_db.rs`; `it_cat_lutris_readback`; both run by `readback.sh` (step core-readback); `lutris_flags.py cat prune` | 1881c73, f30140b |
| 11 L0 to L2, D87 | `scripts/live-backup.sh`, `live-restore.sh`, `live-check.sh`, `live-run.sh` (shared `live-lib.sh`), `tests/live/throwaway.sh`; hidden tests `tests/live/selftest.sh` (runs the scripts inside isolate.sh through `selftest-inner.sh`) | b9c51a7, 33e5f0d |
| 11 M1, 10.5 item 3 | `scripts/check-real-ymls.sh [--folder DIR] \| --from-fixture DIR`: the copy (`build_fixture.py --mode copy-real`) and, inside isolate.sh, `hlib.World.lutris_save` (the code of `helper_lutris_save_roundtrip_expected_diff`) on each file; the count found and checked, `known removal`, `unexpected change` with a diff, `not checked` | b9c51a7 |
| M1 exit | `docs/phase4/api-lutris.md`: every public item of `policy`, `categories` (with the restore types), `lutris_helper`, `lutris_probe` and `lco_desktop::lutris`, copied from the source at f30140b (each line checked against `git show`), the rules for callers, the command-line entries and the scripts | 7f0671d |

### Test ids delivered by this step

Every id below exists under its spec name, runs in the step the spec names, and was shown to fail by a mutant
(`~/Dev/sandbox/lco-p4/p4-lutris-s3/mut/mut.py`, one mutant at a time, the file put back with `git checkout`;
53 mutants, all killed; the logs are in `mut/logs/`). The first run left 15 alive: 7 were runner mistakes (a
test path, a mutant of the wrong copy of `lutris_fingerprint`, a mutant that did not build, a mutant the
console's own read-back already caught) and 8 were weak tests, strengthened in 33e5f0d and f30140b.

| Id | Where | Step | Status | Mutants killed |
|---|---|---|---|---|
| `procinfo_lutris_real_cmdline` | `procinfo.rs` | cargo (lco-core) | pass | Python running anything counts; own pid counted |
| `lutris_probe_dbus_name` | `crates/lco-core/tests/lutris_probe.rs` (private dbus-daemon, a `Gio.Application` claims the name) | cargo (lco-core) | pass | the bus never asked |
| `core_policy_live_game_guard` | `policy.rs` | cargo | pass | `+7` accepted; guard not checked; another game allowed |
| `core_helper_path_single_source` | `lutris_helper/tests.rs` (runs `install.sh --helper-path` with absolute, relative, empty and unset `XDG_DATA_HOME`) | cargo | pass | `install.sh` takes a relative `XDG_DATA_HOME` |
| `core_cats_restore_missing_links_only` | `categories_tests.rs` | cargo | pass | flags restored without `--category`; present links inserted again |
| `core_cats_restore_remaps_reused_id` | same | cargo | pass | the same-id rule gone; `OtherGameAtId` gone; integer `service_id` not read |
| `core_cats_restore_dry_run_writes_nothing` | same | cargo | pass | the plan opens read-write and creates a missing file |
| `core_snapshot_before_destructive` (restore part added) | same | cargo | pass | the restore's snapshot removed |
| `ui_cats_restore_state_db_choice` | `cli_cats.rs` (owners.txt says ui, see contract notes) | cargo (lco-ui) | pass | the `Fixture` state.db rule gone |
| `ui_cats_restore_ignores_retired` | same | cargo | pass | retired identities kept; the dry run writes |
| `ui_cats_restore_after_runner_change` | same | cargo | pass | only the config suffix matches |
| `ui_identity_probe_keeps_keys_between_runs` | same | cargo | pass | the probe uses an in-memory state.db |
| `it_cats_restore_cli` | `tests/integration-core/cats-restore.sh` | core-integration | pass | the dry run writes; the created category not reported |
| `it_identity_real_lutris` (basic) | `tests/integration-core/identity-real-lutris.sh basic` | core-integration (`LCO_IT_PART=basic`) | pass | fingerprint by config name; reuse never "clearly another game"; probe in memory; the driver's HOME guard off; its XDG guard off |
| `it_cat_lutris_readback` | `fixture_db.rs` | core-readback | pass | an emptied category left behind; a merge keeps its source |
| `lutris_reads_console_writes.py` | `crates/lco-core/tests/` and its driver test `lutris_reads_console_writes` in `fixture_db.rs` | core-readback | pass | `.hidden` spelt otherwise (and the script itself fails on a wrong expectation, checked in the test) |
| `install_refuses_e2e_binary` | `tests/install-test.sh` | install-test | pass | the `+e2e` case removed |
| `install_test_helper_runs` | same | install-test | pass | helper not an install root (install); not a root (uninstall) |
| `live_backup_script_roundtrip` | `tests/live/selftest.sh` | its own command | pass | marker written into the real folder; `steamgrid/` copied |
| `live_restore_script_roundtrip` | same | its own command | pass | the console scan off; sidecars not moved; the copy not checked; the state.db loss line gone |
| `live_backup_refuses_while_running` | same | its own command | pass | the app lock ignored; the bus answer ignored; a wrapper run by bash not seen |
| `live_run_sets_game_id` | same | its own command | pass | the variable not exported; any id accepted |
| `live_throwaway_script_writes_out` | same | its own command | pass | `LCO_PROP_TEST` not written |
| `live_check_undo_list` (extra id) | same | its own command | pass | any column of a real game allowed; a removed link allowed |
| `check_real_ymls_shapes` (extra id) | same | its own command | pass | any change counted as known; fewer checked than found allowed |

Extra tests that are not spec ids: `lutris_probe_bus_answer_wins_over_the_proc_scan`,
`lutris_probe_falls_back_to_proc_when_the_bus_is_unreachable` (both killed by mutants),
`lutris_probe_is_a_trait_object`, `an_unreachable_bus_is_an_error_not_a_no`, `a_bad_name_is_an_error`,
`yml_writes_follow_the_policy_and_the_live_guard` (killed: the guard off in `apply`, in `restore`),
`core_cats_restore_in_one_transaction`, `cats_and_the_probe_answer_usage_errors_with_2` (killed: the probe
outside test mode).

Not built: `core_yaml_watch_tick` (open item). Not this step: `it_identity_real_lutris_rename` (data).

### Decisions (this step)

| # | Decision | Spec place |
|---|---|---|
| L3-1 | The D55 command-line rule is narrower than "a process named lutris": the program is `lutris` or `lutris-steamgrid`, or a Python interpreter running one of them; `lutris-wrapper` (a running game), `lutris-console` and a program with a `lutris` path argument are not Lutris | 6.2, D55 |
| L3-2 | `BusThenProc` scans `/proc` only when the bus cannot be reached; a "no" from the bus is final. The live scripts are stricter: they refuse when the bus or the scan sees Lutris (a refusal costs a retry) | D55, 11 L0 |
| L3-3 | The live guard applies under every policy and to the helper's `restore` as well as `apply`; an invalid value refuses every save. `HelperCmd::apply` and `restore` take the `WritePolicy` (the caller cannot forget the check) | 4.9, 11 |
| L3-4 | `cats restore` restores `favorite` and `.hidden` links only when `--category` names them | 4.8 |
| L3-5 | A restore with nothing missing writes nothing and takes no snapshot (`snapshot: None`) | 4.8, D47 |
| L3-6 | The restore mapping: the identity at the snapshot's id first; else exactly one candidate; a tie broken only when fingerprint and suffix both match; the game now at the picked id must itself match the snapshot row | 4.8, r28-LD-7 |
| L3-7 | `cats restore` exits 0 (done or dry run), 1 (refused: `Off` in test mode, no state.db, an old state.db, a bad snapshot), 2 (usage, or `--state-db` not allowed). Outside test mode under `Off` the dry run still reads the console's state.db | 4.8, 4.9 |
| L3-8 | `cli_cats` passes the stored detail as the suffix and lco-core cuts it (`detail_suffix` on both sides), so lco-ui needs no `lco-base` dependency | 4.7, 4.8 |
| L3-9 | `--identity-probe` makes its scratch state.db with `open_no_migrate(file, false)` (current version, never migrated); without `--state-db` an in-memory one | 4.9 |
| L3-10 | `ui_identity_probe_keeps_keys_between_runs`'s "renamed game" is a display-name rename plus a runner change; the slug rename is `it_identity_real_lutris_rename` (data, R3-2) | 4.9, R3-2 |
| L3-11 | `it_identity_real_lutris` runs Lutris's own save paths: the Configure window's runner change (without `extract_icon`, which writes no row) and the Add Game save for the reused id; a delete of a lower id (900005) shows "missing after the second scan". The [unverified] of 10.8 is settled: `Game.uninstall` and `Game.delete` run headless in isolate.sh | 10.8, 11 |
| L3-12 | `identity-real-lutris.sh rename` is a stub that prints `FAIL it_identity_real_lutris_rename` and exits 2 until data writes it; `run.sh` passes `LCO_IT_PART` (default `all`), so `all` fails before the data merge | R3-2, G-22 |
| L3-13 | `install.sh` asks the binary for its helper path and refuses a mismatch (one source of the path); it does not run `--check-helper` itself (its last line names the command; final round) | 12.1, 4.4 |
| L3-14 | `uninstall.sh` removes the helper's `__pycache__` and empty helper folders (Python's byte-code, never the user's) | 12.1 |
| L3-15 | The live scripts use the folders Lutris and the console use in this environment (`XDG_DATA_HOME` when absolute, else `~/.local/share`) and refuse when `~/.config/lutris` exists. There is no override variable; the hidden tests run them inside isolate.sh, where those folders are a fixture's and `/proc` shows only the sandbox | 11 L0 |
| L3-16 | `live-backup.sh` reads a closed WAL database as immutable: a plain read-only open makes `-wal` and `-shm` files beside the user's state.db (measured with sqlite3 3.54.1); with a `-wal` present the normal read-only open | 11 L0 |
| L3-17 | The copy's layout: `pga.db`, `state.db`, `games/`, `system.yml`, `console-backups/`, `.lco-fixture` (`mode=copy`, `keep=1`), `live-backup.info`, `SHA256SUMS`; so `LCO_TEST_MODE=1 LCO_LUTRIS_DATA_DIR=<copy> lutris-console cats restore` reads `<copy>/state.db` (the L0b step of L1). It refuses a folder in the home, in Lutris's or the console's folder, a non-empty folder and a name with a quote or a line break | 11 L0, L1 |
| L3-18 | `live-restore.sh` checks the whole copy against `SHA256SUMS` and that it was made from these folders before it writes anything; files go back through a temp file and a rename; game files made after the copy are listed and left alone | 11 L0 |
| L3-19 | `live-check.sh` (b): a real game's row may differ only in `playtime` and `lastplayed` (the user may play during the round); the throwaway is an added row. (e): one added `.hidden` link allowed, any removed link an error. `--expect-category` gives the round's names (the rename of L1) | 11 |
| L3-20 | `live-run.sh` lets a running Lutris through (L1, L2 and L4 need it), refuses another console, the app or host lock, a `+e2e` build and an id that is not `^[1-9][0-9]{0,17}$`, replaces an `LCO_LIVE_GAME_ID` already set | 11 L0 |
| L3-21 | The console scan of the live scripts: `comm`, the program's name, or a shell or Python running a script named `lutris-console` | 11 L0 |
| L3-22 | `check-real-ymls.sh`: Lutris reads a yml it cannot parse as empty and saves `{}`, reported as an unexpected change; a file it cannot read is "not checked" | 11 M1 |
| L3-23 | `lutris_reads_console_writes.py` is driven by a Rust test of the same name: Lutris's view before is the start of a model, the console writes, the model takes the same changes, the script checks Lutris's `Game.get_categories()`, `is_hidden`, `is_favorite`, the window's query per sidebar row, the Show hidden switch and the sidebar's list | 10.1 |

### Deviations (with reasons)

* `core_yaml_watch_tick` is not built (proposed for this step in step 2): it needs the D40 mask rule in Rust and a
  file tick; the step's own list came first.
* The `live_*` ids run through `tests/live/selftest.sh <id>` (the spec's table names `scripts/live-*.sh` as the
  command); the scripts run real data and cannot test themselves.
* Two extra script ids, `live_check_undo_list` and `check_real_ymls_shapes`: the spec has none for
  `live-check.sh` and `check-real-ymls.sh`, and every piece of code needs a test.
* The four `ui_cats_restore_*`/`ui_identity_probe_*` ids are written in `cli_cats.rs` (this row's file); owners.txt
  lists them under ui.
* Files outside the row's list touched: `scripts/uninstall.sh` (the helper root), `crates/lco-core/Cargo.toml`
  (`libc` dev-dependency for the probe test's `PR_SET_PDEATHSIG`), `crates/lco-core/src/lib.rs`
  (`pub mod lutris_probe`), `crates/lco-desktop/src/bus.rs` (`block_within`) and `lib.rs` (`pub mod lutris`).

### What was reused

* Lutris 0.5.22's own code in every test that needs Lutris's view: `Game.uninstall`, `delete`, `save`,
  `LutrisConfig`, `make_game_config_id`, `rename_config`, `categories.*`, the window's
  `get_game_ids_for_categories`, the sidebar's `remove_unused_categories`; `Gio.Application` to own
  `net.lutris.Lutris` the way Lutris does.
* `tests/bench/isolate.sh`, `build_fixture.py` (synthetic, `--yml-shapes`, `copy-real`), the pattern of
  `tests/fixture/lutris_ops.py`, `helper/tests/hlib.py` (`World.lutris_save`), `lutris_flags.py`, `readback.sh` and
  the `fixture_writer`/`cat_rows` helpers of `fixture_db.rs`.
* zbus's `fdo::DBusProxy`, `bus::block_within`; `sqlite3 .backup`, `flock`, `dbus-send`, `sha256sum`.
* The step-2 mutation runner, rewritten for scripts (`mut/mut.py`).

### Runs of this step

* `cargo test -p lco-core -p lco-desktop -p lco-ui -j 3 --no-fail-fast`: exit 0 (lco-core 171 passed and
  `lutris_probe` 1; `fixture_db` 9 and `hidden_launch` 5 ignored, run by their scripts; lco-desktop 20 + 2;
  lco-ui 609 passed, 3 ignored).
* `make JOBS=3 helper-test`: "helper-test: PASS (Ran 65 tests in 59.880s)".
* `JOBS=3 tests/install-test.sh`: exit 0, 54 `ok` lines, `PASS install_refuses_e2e_binary`,
  `PASS install_test_helper_runs`.
* `LCO_IT_PART=basic tests/integration-core/run.sh` (every default scenario, hidden): `identity`, `helper`,
  `cats_restore` (`PASS it_cats_restore_cli`), `identity_real basic` (`PASS it_identity_real_lutris`), `cold`,
  `gui`, `stubborn`, `f5_cold`, `f5_gui` passed; `db` failed because its `--include-ignored` picked up the two new
  readback tests (no `LCO_FIXTURE_RW`); fixed in dfd1da6 (they are skipped there, `readback.sh` runs them) and
  `run.sh db` then gave ALL GREEN. The whole run was not repeated after that one-line fix.
* `crates/lco-core/tests/readback.sh`: "readback ok" (the four `core_cat_*`, `lutris_reads_console_writes`,
  `it_cat_lutris_readback`, `categories_roundtrip_with_lutris_api`).
* `tests/live/selftest.sh`: the seven PASS lines (60 and more `ok` lines), all on fixtures inside isolate.sh.
  The live scripts were never run on the real data.
* `cargo clippy -p lco-core -p lco-desktop -p lco-ui --all-targets -j 3 -- -D warnings`: clean;
  `cargo fmt --all -- --check`: clean; `scripts/check-secrets.py`: ok; `scripts/check-docs.py`: ok.
* `make JOBS=3 lint-partial`: every lint passes but three baselines of the gate's allow files:
  `lint_no_ignore` (six `#[ignore]` tests of `fixture_db.rs` run by `readback.sh`), `lint_ui_no_db` and
  `lint_write_sites` (`cli_cats.rs`, `examples/cats_op.rs`); the exact lines are in the contract notes.
  `lint_one_witness` and `lint_state_open_callers` pass.
* Mutants: 53, all killed (above).
* Before and after every Lutris-touching run: `~/.config/lutris` absent; the real `pga.db` 135168 bytes, mtime
  1795467432, unchanged. User data listings `user-data-start.txt` and `user-data-end.txt` in
  `~/Dev/sandbox/lco-p4/p4-lutris-s3/`: identical (94 entries).

### Contract notes (for the lead and the gate agent)

* `tests/lint/write_sites.allow` (gate), replacing the two `cli_cats.rs` lines proposed in step 2:
  `crates/lco-ui/src/cli_cats.rs | * | the command-line entries of 4.4, 4.8 and 12.1 run before the app, with no UI thread: --helper-path, --check-helper (the helper's info call), cats restore through Writer::restore under the 4.9 policy (--yes only) | permanent`
  and
  `crates/lco-core/examples/cats_op.rs | * | the test driver of tests/integration-core/cats-restore.sh (it_cats_restore_cli); writes only under WritePolicy::Fixture and refuses any other policy | permanent`.
* `tests/lint/ui_no_db.allow` (gate):
  `crates/lco-ui/src/cli_cats.rs | * | the command-line entries run before the app, with no UI thread: cats restore reads state.db read-only; --identity-probe (test mode only) writes only a scratch state.db under a .lco-fixture marker or an in-memory one (4.8, 4.9) | permanent`.
* `tests/lint/ignore.allow` (gate), six lines of the form
  `crates/lco-core/tests/fixture_db.rs | <test> | needs a writable synthetic fixture and Lutris; run by crates/lco-core/tests/readback.sh (step=core-readback) | permanent`
  for `core_cat_create_assign`, `core_cat_rename`, `core_cat_delete`, `core_cat_unassign` (step 1),
  `lutris_reads_console_writes` and `it_cat_lutris_readback` (this step).
* `tests/gate/owners.txt`: `ui_cats_restore_state_db_choice`, `ui_cats_restore_ignores_retired`,
  `ui_cats_restore_after_runner_change` and `ui_identity_probe_keeps_keys_between_runs` are written in
  `crates/lco-ui/src/cli_cats.rs` by this row: the rows should say `lutris lco-ui`, and the ui agent should not
  write them again.
* `lutris_reads_console_writes.py` has no owners.txt row (the id grammar of 10.1 does not take a `.py` name); it
  runs as the Rust test `lutris_reads_console_writes` in step core-readback.
* Two extra ids for 10.9 (lutris, script, command `tests/live/selftest.sh <id>`): `live_check_undo_list`
  (`scripts/live-check.sh`: the round's changes pass, stray changes are errors, it writes nothing) and
  `check_real_ymls_shapes` (`scripts/check-real-ymls.sh` on the `--yml-shapes` fixture: the comment shape fails,
  `steam-junk` is a known removal, an unreadable file or no file fails).
* 10.6 table: the command of the `live_*` ids is `tests/live/selftest.sh <id>` (last line `PASS <id>`).
* G-22: `tests/integration-core/run.sh` runs the scenarios `cats_restore` and `identity_real` in its default list;
  `identity_real` passes `LCO_IT_PART` (`basic`, `rename` or `all`; default `all`) to
  `identity-real-lutris.sh`; `partial.txt`'s `core-integration:basic` sets `LCO_IT_PART=basic`. Until the data
  agent writes the rename part, `all` ends with `FAIL it_identity_real_lutris_rename` and exit 2.
* Spec text for the decisions: 6.2/D55 "the program is `lutris` or `lutris-steamgrid`, or a Python interpreter
  running one of them" (L3-1); 4.8 "`favorite` and `.hidden` links come back only when `--category` names
  them; with nothing missing nothing is written and no snapshot is taken; exit 0 done or dry run, 1 refused,
  2 usage" (L3-4, L3-5, L3-7); 11 L0 the copy's layout of L3-17 and "`live-run.sh` lets a running Lutris
  through" (L3-20); 11 (b) "a real game's row may differ only in `playtime` and `lastplayed`" (L3-19).
* `docs/api.md`: one line each for `lco_core::lutris_probe` (`LutrisProbe`, `BusThenProc`, `ProcScan`,
  `FixedProbe`), `lco_desktop::lutris` (`lutris_on_session_bus`), `lco_core::categories::restore_plan` and
  `Writer::restore`, and `lco_core::policy::LiveGuard`; the full list is `docs/phase4/api-lutris.md`.
* 12.1 lutris row, files this step added: `scripts/live-lib.sh` (sourced by the four scripts),
  `tests/live/selftest.sh`, `tests/live/selftest-inner.sh`, `tests/integration-core/identity_real_lutris.py`,
  `crates/lco-core/examples/cats_op.rs`, `crates/lco-core/tests/lutris_probe.rs`.
* For ui (D55 line): build the detector once as
  `Box<dyn LutrisProbe>` = `BusThenProc::new(lco_desktop::lutris::lutris_on_session_bus)` (`FixedProbe` in the
  fake world) and poll `lutris_open()` every 5 s on a worker thread while one of the four Lutris pages is open.

### For the final round

* L0 to L5 on the user's machine with these scripts: `live-backup.sh` with the installed console and Lutris
  closed, `live-run.sh` for every step, `live-check.sh` at the end, `live-restore.sh` only if something went
  wrong.
* M1: `scripts/check-real-ymls.sh` once before L2 (it copies the real `games/*.yml` read-only into
  `~/Dev/sandbox/lco-check-ymls`); its count and list go into the live-round record.
* The first `lutris-console --check-helper` after `install.sh` on the real data home (step 2's item).
* L1 `live_lutris_sees_changes` and L4 (a real Lutris window).

### Open items

* `core_yaml_watch_tick` (lutris, lco-core) is not built.
* `core_cat_id_never_reused` (D78, a state.db table) has no test and no settled owner.
* `it_identity_real_lutris_rename`: the data agent's part of `identity-real-lutris.sh` (`part_rename`).
* `lco-state` still has its own `lutris_fingerprint` (the probe uses it, not `lco_base::ident`); data removes
  the copy (D53).
* The UI of D55 (the footer line, the poll) and of `cats restore` (no screen in phase 4) are not this row's.

## Verification 1 (label p4-lutris-fix1)

The fixes of the twelve findings verification 1 confirmed on this row (2026-11-24). Each test below was run on
the code before the fix (or with the fix taken out again by a mutant) and failed; the logs and the mutant
runner are in `~/Dev/sandbox/lco-p4/p4-lutris-fix1/` (`*-before.log`, `mut/mut.py`, `mut/logs/`).
Several findings name the same gap twice (spec and defects); each has its own row.

| id | outcome | what changed | test |
|---|---|---|---|
| p4-lutris-v1-defects-1 | fixed (370d69e) | `Writer::restore` passes its source to the snapshot rotation (`snapshot_keeping`, by device and inode, any spelling of the path); that file is never pruned by the restore's own snapshot, so a second `--category` restore from it works | `core_cats_restore_keeps_its_source_snapshot` (extra test; failed before: "the snapshot the user restored from was deleted") |
| p4-lutris-v1-spec-1 | fixed (90c53f2) | `lco_core::yaml_watch`: `SaveWatch` keeps the last 50 saves (game key, id, path, whole-file sha256, per key the masked text and "had a secret"); `changed` stats on the 2 s tick and hashes only a moved file; `judge` compares by masked text with a `schema` reply; `check_now` for page open and before a launch; `forget` after a restore; `Overwritten::resend` never re-sends a secret row. `lco_core::mask` is the D40 rule in Rust | `core_yaml_watch_tick`, with `yaml_watch_compares_secrets_by_masked_text`, `yaml_watch_merges_saves_and_keeps_fifty`, `mask_matches_the_helper` (the port against `mask.py` on 24 cases), `mask_texts_of_d40`; 11 mutants killed |
| p4-lutris-v1-defects-3 | fixed (90c53f2, 6415ae9) | the same gaps as spec-1 and spec-3 | as spec-1 and spec-3 |
| p4-lutris-v1-spec-2 | fixed (7445a07) | `fixture_marker_present` and `core_playtime_unit` written in `crates/lco-core/tests/fixture_built.rs`: each builds its own fixture with `build_fixture.py` (synthetic, under 1 s) in the cargo target's tmp folder | `fixture_marker_present` (Rust `resolve`, `resolve_cli`, `discover_paths_with` and the helper's `places.find_marker` say Fixture; without the marker all say no; killed: the marker never found), `core_playtime_unit` (Alpha Strike's 12.25 h from Lutris's `games_db.add_game` is 44100 s in `play`, one row, after two baseline writes; killed: hours read as minutes in lco-core, the baseline multiplied by 60 in lco-state) |
| p4-lutris-v1-defects-2 | fixed (7445a07) | the same gap as spec-2 | as spec-2 |
| p4-lutris-v1-spec-3 | fixed (6415ae9): written here, not moved | `core_cat_id_never_reused` in `categories_tests.rs` applies `docs/state-db/0001` to `0005` in memory and checks create, delete the highest, create (higher), an emptied table, and the Undo's explicit id; Lutris's own table gives a freed id again | `core_cat_id_never_reused` (killed: AUTOINCREMENT taken out of 0005) |
| p4-lutris-v1-spec-4 | fixed (17fe2d6) | `policy::discover_paths(test_mode)` is the one resolver: outside test mode `LCO_LUTRIS_DATA_DIR` is ignored (the XDG folders), in test mode, and always under this crate's `cfg(test)`, the variable and a marker are needed; `discover_paths_with` takes the lookup; `PolicyInput::from_env` reads the variable only in test mode; `CliEnv::with` uses the resolver and `CliEnv.paths` is `None` in test mode without a fixture (the restore is refused) | `core_policy_data_dir_ignored_outside_test_mode` (extended: the default root outside test mode, the variable's root in test mode, no variable or no marker fails; failed before: "the default root") and a case in `ui_cats_restore_state_db_choice` (failed before: the variable read outside test mode; a mutant with the old paths: the pga.db of the variable) |
| p4-lutris-v1-defects-6 | fixed (17fe2d6) | the same root cause as spec-4: `cats restore` no longer plans against the variable's pga.db outside test mode | as spec-4 |
| p4-lutris-v1-spec-5 | fixed (e238a5f, 17fe2d6) | `cats restore` reads state.db through `categories::open_read_only_quiet` (immutable when neither `-wal` nor `-journal` is there, else the normal read-only open, which reads the rows still in the `-wal`); the version check stays in `cli_cats.rs` with the same text. e238a5f named `rusqlite` in lco-ui, which has it only as a dev-dependency (the binary did not build outside tests); 17fe2d6 moved the open into lco-core | `ui_cats_restore_state_db_choice` (closed: nothing beside state.db, failed before with `state.db-shm`, `state.db-wal`; open console: the identity still in the `-wal` is read), `quiet_read_only_open_writes_nothing_beside_the_file` (an odd folder name; killed: always immutable, never immutable, no escaping) |
| p4-lutris-v1-spec-6 | fixed (60fde8f): reworded | the line of `identity-real-lutris.sh` claimed the clean-up switch, which the probe never reads; it now says what it checks ("the scan itself deletes nothing") and the stale count is exact (`stale category ids: 1 (blocked 0)`). The switch itself is ui's and is run off and on by ui's hub tests (`with_the_clean_up_switched_off_a_reused_id_keeps_its_rows_and_gets_a_new_key` and the switch-on tests in `hub.rs`) | `it_identity_real_lutris` (basic) |
| p4-lutris-v1-defects-7 | fixed (ebedf76) | `live_sqlite_uri` is immutable only with neither `-wal` nor `-journal`; `live-backup.sh` refuses (exit 3, nothing copied) while `pga.db-journal` or `state.db-journal` exists; `live-restore.sh` moves both `-journal` files aside with the WAL sidecars | `live_backup_script_roundtrip` and `live_restore_script_roundtrip` (new cases; both failed on the old scripts: the copy made, the URI immutable, the journals left beside the restored files) |
| p4-lutris-v1-defects-8 | fixed (7445a07) | `lutris_flags.py` and `lutris_reads_console_writes.py` check the marker, HOME and every XDG folder before `import gi` and any `lutris` import (the guard of `identity_real_lutris.py`, exit 3); the DB_PATH check stays after the import | `lutris_scripts_check_the_fixture_before_importing_lutris` (extra test, in the sandbox: an XDG_CACHE_HOME or HOME outside or an XDG_*_DIRS refuses with exit 3 and no `<cache>/lutris`; failed before: `rc=0 made`); `readback.sh` still passes |

### Decisions (Verification 1)

| # | Decision | Spec place |
|---|---|---|
| V1-1 | A restore protects only its own source, by file identity, and only in its own rotation; right after it there may be 21 snapshots (the newest 20 and the source), and the next ordinary snapshot rotates the source out as before | 4.8, D47 |
| V1-2 | `cats restore` reads state.db through `lco_core::categories::open_read_only_quiet`, so lco-ui needs no `rusqlite` dependency; the immutable read shares L3-16's limit: a console that starts during the read could checkpoint under it (seconds, by hand, accepted) | 4.9, L3-16 |
| V1-3 | `LutrisPaths::discover()` stays as the raw resolution (it cannot see the arguments of test mode, so making it ignore the variable would send a `--script` run with the variable to the real folder); everything that may run outside test mode uses `policy::discover_paths` | 4.9 F7 |
| V1-4 | The watch remembers from the request's `changes` (the reply holds only masked pairs, so "had a secret" could not be told); saves of one game merge (the newer value of a key wins, so two saves never give a false prompt); a key reported as changed stops being watched (the prompt comes once; Save again remembers it anew); a secret with the same masked text ("cannot compare") is listed in a prompt but never raises one alone; a set secret that is gone is a change; a gone file is reported once; a failed `schema` is logged and the next file change or the page-open check tries again. The stat key holds the inode and ctime (Lutris renames a new file into place) | 6.2, D55, 4.5 |
| V1-5 | The mask port uses `regex` 1.13.2 (in the lock through jsonschema; added to the workspace and lco-core) and `sha2` (workspace); Python's `\s` also takes U+001C to U+001F, so the Rust classes add them. Left as is: Python's `1 == 1.0 == True` against serde_json's distinct values (the helper and the form send typed values) | D40 |
| V1-6 | `fixture_marker_present` and `core_playtime_unit` are ordinary cargo tests (not `#[ignore]`d): they build their fixture themselves, so they run in `cargo test` and the gate's `check` step, and need no `ignore.allow` line; `core_playtime_unit` uses lco-state as a dev-dependency of lco-core (h3's `set_lutris_baseline` and the `play` view are data's code, unchanged) | 4.9, 5.5, 10.1 |
| V1-7 | `core_cat_id_never_reused` stays in lco-core (owners.txt) and tests the table as `docs/state-db/0005` makes it, without the Rust fold step (an empty table needs none) | 4.2, D78 |
| V1-8 | With a `-journal` beside a database, `live-backup.sh` refuses instead of opening read-write to roll back (that would write the user's file) | 11 L0, D87 |
| V1-9 | The guard of the two Python scripts is the guard of `identity_real_lutris.py` (exit 3); both are run only through `isolate.sh` | 10.7, r28-TG-16 |

### Runs of this fix

All on the final code (acb2955 and this record), in the worktree, `nice -n 15`, at most 3 jobs, GUI runs only
through `run-hidden.sh`; logs in `~/Dev/sandbox/lco-p4/p4-lutris-fix1/`.

| run | result |
|---|---|
| `cargo test -p lco-core -p lco-desktop -p lco-ui -j 3` | rc 0: lco-core 179 + `fixture_built` 3 + `lutris_probe` 1, lco-desktop 20 + 2, lco-ui 609 passed (3 ignored, as before) |
| `make helper-test` | PASS, 65 tests |
| `tests/install-test.sh` | rc 0, 54 ok, PASS `install_refuses_e2e_binary`, `install_test_helper_runs` |
| `LCO_IT_PART=basic JOBS=3 tests/integration-core/run.sh` (fixture) | rc 0, ALL GREEN: helper, `cats_restore`, `identity_real basic`, cold, gui, stubborn, `f5_cold`, `f5_gui`; 112 PASS lines, no FAIL |
| `tests/run-id.sh --id core_yaml_watch_tick fixture_marker_present core_playtime_unit core_cat_id_never_reused` | 4 ok, 0 matched no test |
| `tests/live/selftest.sh` (inside `isolate.sh`) | 7 PASS, with the new `-journal` cases |
| `readback.sh` (`it_cat_lutris_readback`) | ok |
| `lint_test_ids` | no id that `owners.txt` gives to lutris lacks a test (the 451 missing ids belong to later rows) |
| the mutants of the table above | every one killed (`mut/logs/`) |
| `~/.config/lutris` | absent at the start, after each fixture build and at the end |
| real `~/.local/share/lutris/pga.db` | 135168 bytes, mtime 1795467432 at the start and the end |
| user data (`find` of the four lutris-console folders) | start and end lists equal (94 entries) |

### Contract notes (Verification 1)

* Spec 4.9 (F7), text for the lead: "The folder is resolved by one function, `lco_core::policy::discover_paths(test_mode)`;
  `LutrisPaths::discover()` reads `LCO_LUTRIS_DATA_DIR` in every mode and is used only where test mode is certain."
* Spec 6.2 and D55, the watch's rules of V1-4, and its calls: `remember` after `apply`, `changed` on the 2 s tick,
  `judge` with a `schema` reply on the worker, `check_now` on page open and before a launch, `forget` after `restore`.
* Spec 4.8: "a restore never deletes the snapshot it restores from (kept beyond the 20 until the next ordinary
  snapshot)" (V1-1). Spec 11 L0: "`live-backup.sh` refuses while `pga.db-journal` or `state.db-journal` exists;
  `live-restore.sh` moves them aside with the WAL sidecars" (V1-8).
* Spec 11 (`it_identity_real_lutris`): the clause "with the clean-up switch off nothing is deleted, with option B
  the dialog's question is raised" belongs to ui's tests of the switch (`hub.rs`); the probe has no switch. The
  script now checks only that the scan deletes nothing.
* `tests/gate/partial.txt`, `owns lutris`: add `crates/lco-core/src/mask.rs crates/lco-core/src/yaml_watch.rs
  crates/lco-core/src/yaml_watch/ crates/lco-core/src/policy.rs crates/lco-core/src/categories_restore.rs
  crates/lco-core/src/categories_tests.rs crates/lco-core/src/lutris_probe.rs crates/lco-core/src/lutris_helper/`.
* `docs/api.md`: one line each for `lco_core::yaml_watch` (`SaveWatch`, the overwritten-edit watch), `lco_core::mask`
  (D40 in Rust), `lco_core::policy::discover_paths` (the only folder resolver) and
  `lco_core::categories::open_read_only_quiet`; the signatures are in `docs/phase4/api-lutris.md`.
* Workspace `Cargo.toml`: `regex = "=1.13.2"` added to `[workspace.dependencies]` (already in the lock).
* For ui: `real_world` in `crates/lco-ui/src/main.rs` (line 416 at 06d12a6) calls `LutrisPaths::discover()`; it should
  call `lco_core::policy::discover_paths(test)` (an `Err` in test mode is the demo fallback with policy `Off`). The
  Properties page wires one `SaveWatch` as in `api-lutris.md`.
* Extra tests that are not spec ids (10.9): `core_cats_restore_keeps_its_source_snapshot`,
  `quiet_read_only_open_writes_nothing_beside_the_file`, `mask_matches_the_helper`, `mask_texts_of_d40`,
  `yaml_watch_compares_secrets_by_masked_text`, `yaml_watch_merges_saves_and_keeps_fifty`,
  `lutris_scripts_check_the_fixture_before_importing_lutris`.

### For the final round (added)

* L4 with the watch wired by ui: a real Lutris Configure window opened before a console save and saved after it
  raises "Your change was overwritten, saved again?" within two ticks (`core_yaml_watch_tick` shows it on a
  scripted save only).

### Not verified

* The ui wiring of the watch (none yet) and its cost on the app's tick (one `stat` per remembered file, a hash only
  when a stat moved; not measured in the app).
* The immutable state.db read while a console starts at the same moment (V1-2).
* The live scripts on real data (never run on it; the selftests use fixtures inside `isolate.sh`).

## Verification 2 (label p4-lutris-fix2)

The fixes of the four findings verification 2 confirmed on this row (2026-11-24; spec-1 and defects-2 are one
defect). Each test below failed on the code before the fix, or with the fix taken out again by a mutant; the logs
are in `~/Dev/sandbox/lco-p4/p4-lutris-fix2/` (`defects1-before.log`, `mut/m*.log`).

| id | outcome | what changed | test |
|---|---|---|---|
| p4-lutris-v2-defects-1 | fixed (288aa41) | `map_game` follows 4.7: rule 1, an identity at the snapshot row's own id with its fingerprint or config suffix; rule 2, else exactly one identity with its fingerprint, the suffix only breaking a tie; the game now at the picked id must match by fingerprint or suffix at the same id and by fingerprint at another id. One import batch gives all its games one suffix, so a suffix alone never counts across ids. Replaces L3-6 | `core_cats_restore_batch_suffix_is_not_a_match_across_ids` (a deleted batch game is skipped with `NoIdentity`, nothing written; failed before: the link planned and written on 900008) and `core_cats_restore_reinstalled_batch_game_by_fingerprint` (restored at 900030; a stale identity at the id of another batch game is `OtherGameAtId`; two fingerprint matches, the one with the suffix wins; failed before: `Ambiguous(2)`); mutants killed: the last check by suffix across ids (m1), the suffix across ids (m2), no tie-break (m3). `core_cats_restore_remaps_reused_id` unchanged and green |
| p4-lutris-v2-defects-3 | fixed (6df5243) | `Writer::restore` returns `Err` only when nothing was written; after the commit a failed read-back (pga.db cannot be opened or queried, or a written link or category is gone) is `CatsRestored::check_failed`, with the links, categories and snapshot of the write. `cats restore --yes` prints the snapshot and what was restored, then on stderr "written, but the check after the write failed: ..." and exits 3 (0 dry run or done, 1 nothing written, 2 usage) | `core_cats_restore_reports_a_committed_write` (the `AFTER_COMMIT` hook deletes the category, or moves pga.db away; mutant m4, the old `Err` after the commit, fails it) and `ui_cats_restore_reports_a_committed_write` (the report: exit 3, the snapshot and counts, no "nothing written"; mutant m5, the failed check ignored, fails it) |
| p4-lutris-v2-spec-1 | fixed (fbabe6f, e02636c) | `WritePolicy::backup_dir()` (an `impl` block in `categories.rs`, e02636c, so `policy.rs` has no `categories::` call for `lint_write_sites`): `Fixture` gives `<root>/backups`, `Real` and `Off` the console's `backups/` (`categories::backup_dir`). `backup_dir_for(&paths)` (kept for the phase-3 callers without a policy) counts `LCO_LUTRIS_DATA_DIR` only when it names the folder of `paths` and that is not the passwd home's Lutris folder, so the paths of `discover_paths(false)` always get the console's folder. Old-style backup names are pruned only when the backup folder is the console's own (`legacy_prune_allowed(dir, backup_dir())`), not by the variable. `cats_op` uses the policy's folder; `api-lutris.md` says `Writer::new(paths, policy.backup_dir(), policy)` | `core_backups_never_land_in_the_lutris_folder_outside_test_mode` (new file `crates/lco-core/tests/backup_dir_outside_test_mode.rs`: the test runs itself as a child with a clean environment, HOME in the target's tmp folder and the variable set; it uses only items that existed before, and with `categories.rs` of cab6b7f it fails: "a backup folder inside Lutris's own data folder: pga.db.60660780...", m6; with the legacy prune by the variable: "old-style names are pruned in the console's folder", m7), `core_policy_data_dir_ignored_outside_test_mode` (extended: the policy's folder in both modes and `backup_dir_for` with the variable set; m10, `Fixture` with the console's folder, fails it), `a_test_world_keeps_its_backups_next_to_the_fixture_database` and `old_style_backups_are_pruned_only_in_the_console_folder` (rewritten for the new rules; m8, no real-folder guard, and m9, the variable naming any folder, fail the first) |
| p4-lutris-v2-defects-2 | fixed (fbabe6f, e02636c) | the same defect as spec-1 | as spec-1 |

### Decisions (Verification 2)

| # | Decision | Spec place |
|---|---|---|
| V2-1 | `cats restore` matches games by 4.7 exactly (rule 1 at the snapshot's id, rule 2 by fingerprint elsewhere); replaces L3-6. A pre-0004 `cfg:` fingerprint still compares by suffix (4.7, D53), at any id; the last check keeps such a candidate off another game, because the game at another id must have the snapshot row's `svc:` or `slug:` fingerprint | 4.7, 4.8 |
| V2-2 | After the commit `Writer::restore` never returns `Err`; `check_failed` carries the reason as text (`lco_core::Error` is neither `Clone` nor `Eq`). No new `Error` variant, so no other row's `match` on `Error` changes. `cats restore` exit 3 means written, check failed | 4.8 |
| V2-3 | The backup folder is the policy's (`WritePolicy::backup_dir`). `backup_dir_for` stays (ui's phase-3 callers at `desktop.rs:158`, `hub.rs:3656`, `hub_ext.rs:463` compile unchanged) and is safe with either resolver | 4.8, 4.9 F7 |
| V2-4 | Old-style names (`pga.db.<stamp>`) are pruned only in the console's own folder, compared by `canonicalize` (any spelling); a missing folder or any other folder keeps them | 4.8 |

### Runs of this fix

All on the final code, in the worktree, `nice -n 15`, at most 3 jobs, GUI runs only through `run-hidden.sh`; logs
in `~/Dev/sandbox/lco-p4/p4-lutris-fix2/`.

| run | result |
|---|---|
| `cargo test -p lco-core -p lco-desktop -p lco-ui -j 3` (e02636c) | rc 0: lco-core 182 + `backup_dir_outside_test_mode` 1 + `fixture_built` 3 + `lutris_probe` 1, lco-desktop 20 + 2, lco-ui 610 passed (3 ignored, as before) |
| `make helper-test` (fbabe6f) | PASS, 65 tests |
| `tests/install-test.sh` (fbabe6f) | 54 ok, no FAIL, PASS `install_refuses_e2e_binary`, `install_test_helper_runs` |
| `LCO_IT_PART=basic JOBS=3 tests/integration-core/run.sh` (fixture, fbabe6f) | ALL GREEN: helper, `cats_restore` (PASS `it_cats_restore_cli`), `identity_real basic` (PASS `it_identity_real_lutris`), cold, gui, stubborn, `f5_cold`, `f5_gui`; 112 PASS lines, no FAIL |
| `make lint-partial` (e02636c) | the same FAIL lines as on cab6b7f (run in a detached worktree of cab6b7f, removed afterwards), minus one: `cats_op.rs` no longer imports `backup_dir_for`. Before e02636c `WritePolicy::backup_dir` in `policy.rs` added one `write_sites` line; the move took it out. The FAIL lines that remain were there before this fix (see the contract notes) |
| the mutants m1 to m10 | every one killed (`mut/m*.log`) |
| `~/.config/lutris` | absent at the start, after helper-test, before and after the integration run, and at the end |
| real `~/.local/share/lutris/pga.db` | 135168 bytes, mtime 1795467432 at the start and the end |
| user data (`find` of the four lutris-console folders) | start and end lists equal (94 entries) |

The move in e02636c only changes where `WritePolicy::backup_dir` is written; helper-test, install-test and the
integration run were not repeated after it (the cargo suite and the lints were).

### Contract notes (Verification 2)

* Spec 4.8, the backups paragraph, text for the lead: "The pga.db backups and snapshots go to the folder of the
  write's policy, `WritePolicy::backup_dir()`: `Fixture` beside its fixture database (`<root>/backups`), `Real` and
  `Off` the console's `~/.local/share/lutris-console/backups/` (`backup_dir()`). `LCO_LUTRIS_DATA_DIR` never chooses
  it outside test mode; `backup_dir_for(&paths)` stays for callers without a policy and gives the same folder.
  Old-style names `pga.db.<stamp>` are pruned only in the console's own folder."
* Spec 4.8, `cats restore`, text for the lead: replace "the same rules as 4.7; a game with no single match is
  skipped and listed" with "the same rules as 4.7: at the snapshot row's own id an identity with its fingerprint or
  config suffix; else exactly one identity with its fingerprint (the suffix only breaks a tie; one import batch
  gives all its games one suffix); a game with no single match is skipped and listed", and "must itself match the
  snapshot row's fingerprint or suffix" with "must itself match the snapshot row (fingerprint or suffix at the same
  id, the fingerprint at another id)". Add: "Exit codes: 0 a dry run or a restore that worked, 1 refused or failed
  (nothing written), 2 a usage error, 3 written but the check after the write failed (the snapshot and what was
  written are printed)." The same exit codes go into the README's `cats restore` lines (12.3) when the lead writes
  them.
* For ui: the three phase-3 callers of `backup_dir_for(&paths)` (`desktop.rs:158`, `hub.rs:3656`,
  `hub_ext.rs:463`) keep working and are safe with `discover_paths`; when the `WritePolicy` is at hand there, use
  `policy.backup_dir()` (api-lutris.md: `Writer::new(paths, policy.backup_dir(), policy)`).
* `docs/api.md`: one line for `lco_core::policy::WritePolicy::backup_dir` (the backup folder of a write, chosen by
  the policy; defined in `categories.rs`).
* Lint baselines (owner e2e-gate), lines that already failed at cab6b7f and are this row's code, for
  `tests/lint/write_sites.allow`:
  `crates/lco-ui/src/cli_cats.rs | (top level) | cats restore's imports (restore_plan, Writer, open_read_only_quiet) | never: the command line runs before the window, no bg job`,
  `crates/lco-ui/src/cli_cats.rs | run | --helper-path prints helper_path() | never`,
  `crates/lco-ui/src/cli_cats.rs | check_helper_line | --check-helper runs the helper's check | never`,
  `crates/lco-ui/src/cli_cats.rs | with | CliEnv reads the data home | never`,
  `crates/lco-ui/src/cli_cats.rs | read_state_identities | the read-only state.db open of cats restore | never`;
  and for `tests/lint/ui_no_db.allow` the same `cli_cats.rs` `(top level)` and `read_state_identities` lines plus
  `crates/lco-ui/src/cli_cats.rs | identity_probe | --identity-probe opens the --state-db file or memory | never`.
  The six `no_ignore` lines of `crates/lco-core/tests/fixture_db.rs` (the readback tests run by `readback.sh`) need
  their `tests/lint/ignore.allow` lines. None of these is from this fix.
* Extra tests that are not spec ids (10.9): `core_cats_restore_batch_suffix_is_not_a_match_across_ids`,
  `core_cats_restore_reinstalled_batch_game_by_fingerprint`, `core_cats_restore_reports_a_committed_write`,
  `ui_cats_restore_reports_a_committed_write`, `core_backups_never_land_in_the_lutris_folder_outside_test_mode`,
  `old_style_backups_are_pruned_only_in_the_console_folder` (was `old_style_backups_are_pruned_only_outside_a_test_world`).

### For the final round (added)

* None: the four fixes have automatic tests; `cats restore` on the user's real data stays as in L1 (a dry run first).

### Not verified (Verification 2)

* A real Steam-sync batch in the user's own library restored with `cats restore` (the batch shape is from the
  finding's scratch copy: 24 of 42 games share one suffix; the tests build that shape themselves).
* Exit 3 from the real binary: the post-commit failure is made with a test-only hook in lco-core, so the CLI's
  report is tested on its own (`ui_cats_restore_reports_a_committed_write`), not end to end.

## Verification 3 (label p4-lutris-fix3)

The fixes of the five findings verification 3 confirmed on this row (2026-11-24). Each test below failed on
0704791 (the code before the fix), or, where the old code had no place for the test hook, with the fix taken
out again by a mutant; the logs are in `~/Dev/sandbox/lco-p4/p4-lutris-fix3/` (`defects-before.log`,
`spec1-lint-*.log`, `mut/mut.py`, `mut/logs/`).

| id | outcome | what changed | test |
|---|---|---|---|
| p4-lutris-v3-spec-1 | fixed (2a55365) | `world()` in `crates/lco-core/tests/hidden_launch.rs` builds `LutrisPaths::for_data_dir($LGUI_FIXTURE/data/lutris)` instead of `LutrisPaths::discover()`; its check "data dir is inside the fixture" would now always hold, so it became two checks that can fail: `XDG_DATA_HOME` is `$LGUI_FIXTURE/data` (the folder the Lutris it starts reads) and the fixture's pga.db is there. The baseline line of `tests/lint/no_discover.allow` (G-7, "removed by lutris") is removed in the same commit | `lint_no_discover_in_tests`: on the old file without the baseline line it fails (`hidden_launch.rs:172: LutrisPaths::discover() in a test in world`); after the fix it passes with 0 hits, and with the old line kept it fails ("stale line, its hit is gone"). The five `hidden_launch` scenarios (cold, gui, stubborn, `f5_cold`, `f5_gui`) pass in `core-integration` with the two new checks |
| p4-lutris-v3-spec-2 | fixed (ab11588) | `clear_game_categories` (the free function `identity.rs` calls, and so `Writer::clear_game_categories`) runs the `AFTER_COMMIT` test hook and then reads back in a fresh read-only connection: no link of the game (`only = None`), or none of the listed pairs, may be there. A link that is back is `Refusal::Changed`, a failed read its `Error::Db`; either way `clean_stale_categories` keeps the id's mark and the clear runs again at the next load (V3-2) | `every_write_reads_back_in_a_fresh_connection` gains four clear cases (a link put back after the commit, for all links and for the flagged set: `Changed`; a link of a category outside the flagged set: `Ok(1)`; pga.db moved away: `Error::Db`, the clear committed). Not run on 0704791: the old clear calls no hook between its commit and a read, so the same test has nothing to hook there. Mutants: the read-back taken out (m1) and the flagged-set read ignoring a hit (m2) both fail it |
| p4-lutris-v3-spec-3 | fixed (this record) | `docs/phase4/record.md`, "For the final round", gains an "Added by lutris" block with the three live items that were only here: `check-real-ymls.sh` once before L2 (10.5 item 3), the first `--check-helper` after `install.sh` on the real data home, and L4 needing ui's tick wired to `yaml_watch` | none (a record change) |
| p4-lutris-v3-defects-1 | fixed (ab11588) | `Added`, `Removed`, `Renamed::Done`, `Merged`, `Deleted` and `Restored` carry `check_failed: Option<String>` (as `CatsRestored` since V2-2). After `tx.commit()` every write's read-back goes through `Writer::check_after_commit`, which never returns an error: a mismatch or a pga.db that cannot be opened or queried is the text in `check_failed` (and a `warn` log line); the result keeps what was written (the delete's members and snapshot for the Undo, the merge's target, the remove's `category_deleted`, the rename's name, the Undo's new id). `add_game` keeps its one retry when the category vanished (4.3 "Add") and its `Refusal::Pruned` on a second miss; only a read-back that cannot read pga.db is `check_failed`. `Removed` is no longer `Copy` | `core_cat_write_reports_a_committed_write` (extra test): pga.db locked by a second connection from right after the commit until the call returns (busy timeout 300 ms), or moved away, for delete, the delete's Undo, merge, remove of the last member, rename, add and the add's Undo; each result is `Ok` with its data and `check_failed` says why; with the check holding it is `None`. On 0704791 it failed: "the delete was committed: its result, not Busy: Db { ... database is locked }", and a probe there got an `Err` for all seven cases (`defects-before.log`). `every_write_reads_back_in_a_fresh_connection` now asserts the committed result with `check_failed` for each mismatch case. Mutants m3 (the check always holds), m4 (an unreadable pga.db counts as held), m5 (a mismatch counts as held), m6 (the add's unreadable check an `Err` again) all fail them |
| p4-lutris-v3-defects-2 | fixed (ab11588) | `Writer::check_members` runs the policy's game rule on every game linked to a category. `delete` and `merge` (the games of `from`) call it on a read-only connection before the first-write backup and the snapshot, so a refused write leaves no file, and again inside the transaction after the preconditions (a game linked in between); `undo_delete` checks every saved member before anything. Under a `Fixture` policy without `mode=copy` a member below 900000 refuses the whole write with `NotWritten`, as add, remove and `restore` do | `core_cat_fixture_policy_checks_member_games` (extra test): delete of a category with game 42, merge of a category with game 42 into a pga category and into a registry-only one, and the Undo of a delete with member 42 are each refused with `NotWritten` naming game 42, pga.db unchanged and no snapshot; game 42 linked through the `BEFORE_BEGIN` hook between the snapshot and the transaction refuses delete and merge inside it; `mode=copy` and fixture-only members go through. On 0704791 it failed ("delete: ()"; a probe there: all four calls `Ok` and pga.db changed). Mutants m7 to m12 (each member check taken out, or `check_db` in place of `check_game`) all fail it |

### Decisions (Verification 3)

| # | Decision | Spec place |
|---|---|---|
| V3-1 | Once a category write of `Writer` is committed it returns `Ok`; a failed check after the commit is the result's `check_failed` (text, as `CatsRestored::check_failed`, V2-2), never an `Err`, so an `Err` from `add_game`, `remove_game`, `undo_add`, `rename`, `merge`, `delete`, `undo_delete` or `restore` means nothing was written. No new `Error` variant (no other row's `match` on `Error` changes). Spec 4.3's "on mismatch, return an error and ask the Library to reload" is met by the caller: on `check_failed` it shows the "changed outside the console, reloaded" line of the error table and reloads, after doing the registry side of the write (contract note) | 4.3 |
| V3-2 | The id-reuse clear keeps an `Err` that can follow its commit (`Refusal::Changed` for a cleared link that is back, as the finding asks, else the read's `Error::Db`): its result is a row count with nothing to keep, a second run deletes only what is still there, and `clean_stale_categories` keeps the mark on any `Err`. `set_flag` (h3's code, its own read-back after the commit) is left as it is for the same reason; neither is in the list of V3-1 | 4.3, D39, D74 |
| V3-3 | The member check of delete and merge runs twice: before the backup and snapshot (nothing is left behind by a refusal) and inside the transaction (a game linked in between). A refusal inside the transaction leaves the snapshot already taken, as `restore` does. Merge checks the games of `from` only (the target's own links are not written), also when `from`'s row takes the target's name. Rename writes no link and keeps `check_db` only | 4.9 |
| V3-4 | Under `Real` the first member check costs one read-only query per delete and merge (every id passes); it is not skipped, so the id rule stays in `WritePolicy::check_game` alone | 4.9 |
| V3-5 | `hidden_launch.rs` names the folder from `LGUI_FIXTURE` (`for_data_dir`), the layout `run.sh` and `isolate.sh` build; the fixture has no `lutris.conf`, so `discover()` gave the same paths there. The allow line goes in the same commit, because the lint fails on a stale line | 4.9, G-7 |
| V3-6 | The live items of this row stay in full in lutris.md; `record.md` lists them once under "Added by lutris" so the end-of-phase report reads them from the index | 12.3, build rules |

### Runs of this fix

All on the final code (2a55365 and this record), in the worktree, `nice -n 15`, at most 3 build jobs, GUI runs
only through `run-hidden.sh`; logs in `~/Dev/sandbox/lco-p4/p4-lutris-fix3/`.

| run | result |
|---|---|
| `cargo test -p lco-core -p lco-desktop -p lco-ui -j 3` | rc 0: lco-core 184 + `backup_dir_outside_test_mode` 1 + `fixture_built` 3 + `lutris_probe` 1 (`fixture_db` 9 and `hidden_launch` 5 ignored, as before), lco-desktop 20 + 2, lco-ui 610 passed (3 ignored, as before) |
| `cargo clippy -p lco-core --all-targets -- -D warnings` | rc 0 (a needless borrow in the test `a_test_world_keeps_its_backups_next_to_the_fixture_database`, from fbabe6f, failed it before; fixed in ab11588) |
| `make helper-test` | PASS, 65 tests |
| `tests/install-test.sh` | rc 0, 54 ok, PASS `install_refuses_e2e_binary`, `install_test_helper_runs` |
| `LCO_IT_PART=basic JOBS=3 tests/integration-core/run.sh` (fixture) | ALL GREEN: db, identity (`identity_with_real_lutris_operations`, the clear through real Lutris operations), helper, `cats_restore` (PASS `it_cats_restore_cli`), `identity_real basic` (PASS `it_identity_real_lutris`), cold, gui, stubborn, `f5_cold`, `f5_gui`; 117 PASS lines, no FAIL |
| `crates/lco-core/tests/readback.sh` (core-readback) | rc 0: `core_cat_create_assign`, `core_cat_rename`, `core_cat_delete`, `core_cat_unassign`, `lutris_reads_console_writes`, `it_cat_lutris_readback`, `categories_roundtrip_with_lutris_api` ok |
| `make lint-partial` | `lint_no_discover_in_tests` PASS (0 hits); `lint_api_sigs_match` PASS; the FAIL lines that remain are exactly those listed in the Verification 2 contract notes (`write_sites` and `ui_no_db` lines of `cli_cats.rs`, the six `no_ignore` lines of `fixture_db.rs`), none in a file this fix changed |
| `tests/lint/api_sigs.sh` on a copy of `api-lutris.md` with a "Settled" line | PASS: every line of its code blocks is in the source |
| the mutants m1 to m12 (`mut/mut.py`) | every one killed (`mut/logs/`) |
| `~/.config/lutris` | absent at the start, after each run and at the end |
| real `~/.local/share/lutris/pga.db` | 135168 bytes, mtime 1795467432 at the start, after each run and at the end |
| user data (`find` of the four lutris-console folders) | start and end lists equal (94 entries) |

### Contract notes (Verification 3)

* Spec 4.3, the sentence "Verification after each write: ...", text for the lead: "Verification after each write:
  re-read the affected rows (`SELECT` in a fresh connection). Once the transaction is committed the write returns
  its result; a mismatch, or a read that cannot open or query pga.db, is the result's `check_failed`, and the
  caller does the registry side of the write all the same (keeps the Undo, rewrites a merge's rules, sets
  `lutris_id = NULL` and `last_count = 0` after the last member's remove), shows 'changed outside the console,
  reloaded' and asks the Library to reload. An error means nothing was written, except for the id-reuse clear
  and `set_flag`, which can be run again safely: their error can follow the commit and the caller tries again."
* Spec 4.9, the `Fixture` line, add: "delete, merge (the games of the old category) and the delete's Undo check
  every member game; one below 900000 refuses the whole write, before the snapshot when it is already there."
* `crates/lco-core/src/lib.rs`, the doc of `Error::Refused` ("Nothing was written."), text for the lead (lib.rs
  is this row's only for its module lines): "Nothing was written, except for `clear_game_categories`, whose
  `Refused(Changed)` comes after its commit when a cleared link is back."
* `tests/lint/no_discover.allow`: its one line is removed in 2a55365 on `phase4-lutris`; the file keeps its header.
  If the merge with the gate brings the line back, delete it (the lint fails on a stale line). Spec 10.1
  "Baselines" (gate contract note 4) may then say the file is empty, or drop it.
* For ui (the category handlers): every `Ok` from a `Writer` category write may carry `check_failed`; on `Some`,
  do the state.db side as for `None` (`Deleted` kept for the 10 s Undo, D46 rules rewrite after `merge`, F2 row
  update after a `remove_game` with `category_deleted`, the new name after `Renamed::Done`, the Undo's
  `lutris_id`), then the toast "changed outside the console, reloaded" and `Library::reload`. A pattern on
  `Renamed::Done { name, lutris_name }` needs `..` or the new field. `Removed` is no longer `Copy`.
* For data: `lco-state/src/category.rs` names `Added`, `Renamed::Done` and `Restored` in docs only; nothing to
  change.
* `docs/api.md`: one line, "category write results carry `check_failed` (a write committed whose check failed;
  an `Err` means nothing was written)".
* Extra tests that are not spec ids (10.9): `core_cat_write_reports_a_committed_write`,
  `core_cat_fixture_policy_checks_member_games`.

### For the final round (added)

* None new: the three items listed again in `record.md` were already in this file (steps 2 and 3, Verification 1).

### Not verified (Verification 3)

* ui's handling of `check_failed` (no ui code calls the writer yet); the toast and the reload are its.
* A real Lutris holding pga.db past the 5 s busy timeout right after a console commit: the tests make the lock
  with a second connection in the test process and a 300 ms timeout.
