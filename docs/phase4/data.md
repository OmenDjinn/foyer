> Historical: describes the old Hub host and themes deleted 2026-12-19; copy in ~/Documents/Foyer-shelved-themes-reference

# Phase 4 row "data": `lco-state` (M1)

Spec 12.1 (data row), 4.2, 4.6, 4.7, 4.8, 10.1, 10.8, 10.9. Branch `phase4-data` (worktree `.worktrees/p4-data`),
cut from `phase4` at af53271; commits `p4 data: ...`. **Step 1 of 2**, label p4-data-s1: the first agent with this
label made the first commit (a8baebb) on 2026-11-23 and was stopped mid-step without a report (the user paused the
project); the second (2026-11-24) read what it left (uncommitted `db.rs`, `identity.rs`, `lib.rs`, `store.rs`,
`tests/state.rs`, new `applock.rs` and `names.rs`), kept it, fixed and finished it. No GUI and no user data were
used: every test here is a cargo test on temporary folders. The only Lutris code that ran is the one function
`rename_config`, taken from its source file without importing Lutris (research table).

**Result:** identity compares the config-name suffix (D53) and has the mass-reuse guard (R1-9); the migration
runner has the post-step hook, `PRAGMA foreign_key_check` and `LATEST = 5`; migration 0005 and its Rust name step
run; the copy before a migration is never skipped (R3-4); a failed migration is an error that names the copy
(R1-10); `AppLock` exists with its check switched off (4.6); the fold re-run of 4.2 runs at open. What is left
for step 2 is listed under "Open items".

## Research first (what exists, what was reused)

| What | Found | Used |
|---|---|---|
| A file lock for `app.lock` | `std::fs::File::try_lock` (stable since Rust 1.89; the toolchain is 1.99.1, `rust-version` 1.95): `flock(LOCK_EX \| LOCK_NB)` on Linux, released when the file is closed. `lco-ext`'s `take_host_lock` calls `libc::flock` in an `unsafe` block; `fs2`, `fs4` and `fd-lock` are not in `Cargo.lock` | std, no new crate and no `unsafe` (DA-9); the test checks it against util-linux `flock(1)` in another process |
| A consistent copy of a live SQLite file | h3's `daily_backup` body: `VACUUM INTO` a `.tmp`, then rename (reads the newest commit, WAL included, while a reader holds an older snapshot) | moved into `copy_database` and used by the daily copy, the copy before a migration and the fold copy |
| The fold and its version | `lco_base::fold` and `lco_base::FOLD_VERSION` on `phase4-base` (the real fold, f27faa3) | merged `phase4-base` into this branch (90fd64c, DA-12) |
| The identity witness | `lco_base::ident` (the lead's M0 code) | re-exported by `lco-state` (`detail_suffix`, `lutris_fingerprint`, `LutrisFingerprint`), the copies deleted (a8baebb) |
| Lutris's own `rename_config` | `/usr/lib/python3.14/site-packages/lutris/config.py`, run on its own source without importing Lutris (scratch `evidence/rename_config_check.py`): `rename_config('army-1794921589', 'armyx')` gives `armyx-1794921589` | the values of `identity_slug_rename_keeps_key` |
| JSON rewriting of stored rules | `serde_json` (already a dependency) | `rewrite_rule` |

## What was built (by spec section)

* **12.1 first commit, D53, D75 (a8baebb, the first agent):** `identity.rs` re-exports the witness from
  `lco-base` and deletes its own `LutrisFingerprint` and `lutris_fingerprint`; `plan` rule 1 (and rule 2's
  tie-break), `clearly_another_game`, `same_game` and `matches_any` compare the suffix of both sides
  (`same_detail`, `legacy_cfg_matches`); `apply_ops` stores the suffix, so an older whole name is rewritten by
  the first scan; `identities()` selects no slug. A suffix match at the same id counts only when no other
  unclaimed row carries the identity's fingerprint (Lutris gives every game made in one second the same
  timestamp; without this, `shifted_ids_keep_every_key` and the two swap tests failed, scratch
  `green-identity-after.log` of the first agent).
* **4.7 mass reuse (b41023a):** `Plan.mass_reuse`, `identity::mass_reuse(&Plan)`, `MASS_REUSE_MIN_IDS = 3`,
  `MASS_REUSE_MIN_PERCENT = 25`. When true: no `cats_stale` flag, keys still minted, and the replaced identities
  get `Op::Miss { now_missing: true }` instead of `Op::Retire`, so rule 2 re-claims them when the rows return.
* **4.2 runner (ad09d9a):** `MIGRATIONS` entries are `(version, name, sql, Option<PostStep>)`,
  `PostStep = fn(&Transaction) -> Result<()>`; `apply_one` runs SQL, post-step, `foreign_key_problems` (any row
  fails) and commits, per entry; `LATEST = 5`. The copy `state.db.bak-v<old>` is `copy_database` (VACUUM INTO
  `<copy>.tmp`, renamed over an older copy), before the transaction; a failed copy aborts. A failure is
  `Error::MigrationFailed { failed, at, backup, reason }` and `StateDb::open` returns it (the console runs with
  state unavailable, ui's part); the next open tries again.
* **4.2 migration 0005 (ad09d9a):** the fifth entry `include_str!`s `docs/state-db/0005_phase4.sql` (the tag
  rebuild with the `game_tag` copy is in that file); `names::migrate_0005_names` is its post-step: fold of
  every tag and status (`name_fold` = `lco_base::fold` of the cleaned name), twins merged (lowest id kept, links
  and statuses move), every stored rule rewritten (`rewrite_stored_rules`; JSON that does not parse is left
  byte-identical and counted), the two unique indexes, `kv fold.version`; the merge counts go to
  `kv migrate.0005.merged` (`StateDb::take_name_merge`). The fold example comment is on the function and the
  module. `create_tag` looks the name up by fold (`ON CONFLICT(name_fold)`), since the old `NOCASE` unique is gone.
* **4.2 fold copies (ad09d9a):** `fold_backup_name`, `prune_backups` keeps three `bak-fold-` copies apart from
  the `bak-v` ones, `backup_candidates` never lists them.
* **4.6 app lock (4aff498):** `applock::{AppLock, held, enforce, enforced, may_own_schema, test_owner, LOCK_FILE}`.
  `StateDb::open` without ownership (check on, no lock) behaves as `open_no_migrate`: `Error::NeedsOwner` for an
  older or missing file, nothing created, moved or copied. `enforce` is off by default.
* **4.2 fold re-run (2a74cf4):** `StateDb::open` (the owner's) calls `rerun_fold_if_needed` when
  `kv fold.version` is not `FOLD_VERSION`: copy `state.db.bak-fold-<old>-<new>` first, then steps (1) to (6) in
  one transaction; category twins are marked, never merged; the result is `names::FoldNotice` in
  `kv fold.rerun.notice` (`StateDb::take_fold_notice`, `FoldNotice::text`). A failure rolls back, keeps the old
  version, leaves `FoldNotice::Failed` and does not fail the open.
* **10.9 `identity_survives_reopen` (557453f)** and the pin test `identity_reinstall_rebinds_unique` (3015bbe).
* **4.7, the user is still told (edb7a6d):** `Plan.replaced` lists the source ids whose row is clearly another
  game. Under `mass_reuse` nothing is flagged, so lco-ui's cap (`too_many_stale`) never saw those ids and its
  toast "Lutris changed the owner of N game ids at once; ..." was gone (`cargo test --workspace` found it:
  `many_ids_changing_owner_at_once_*`); `Identity::scan_state` now puts `plan.replaced` in `stale_blocked` when
  `mass_reuse` is true, so the same toast shows. The 4.7 (d) notice text and the skipped reconcile stay the ui
  agent's.
* **Outside `crates/lco-state/`** (files of the ui row, each touched minimally because the data change breaks
  them and the merge must pass): `crates/lco-ui/src/identity.rs`: one assertion of the ignored phase 2 HOME
  test (`to: 4` becomes `lco_state::db::LATEST`, ad09d9a; it runs in `core-integration`), the `mass_reuse` lines
  above, and the config names of two tests (`old-1`/`new-1` and `old-2`/`new-2` share a suffix, which D53 reads
  as the same game; now each install has its own stamp, edb7a6d); `crates/lco-ui/src/hub.rs`: the same stamp fix
  in the test helper `eight_games` (edb7a6d).

## Test ids

All run by `cargo test -p lco-state` (the gate claims them from `check.log` by last name segment, 10.7). "Red"
means the test failed with the change named and passed again after it was put back; logs in
`~/Dev/sandbox/lco-p4/p4-data-s1/run2/mut/` (`m<n>-<what>.log`) unless said otherwise.

| Id (full name) | Status | Shown red by |
|---|---|---|
| `identity_slug_rename_keeps_key` (`identity::tests::`) | ok | the code at de0bbb8 (first agent, scratch `red-identity-before.log`); whole-name compare again (m16) |
| `identity_legacy_cfg_fingerprint_by_suffix` | ok | the code at de0bbb8 (`red-identity-before.log`) |
| `identity_runner_change_keeps_key`, `identity_reinstall_other_runner_keeps_key`, `identity_id_reuse_flag`, `identity_service_rename_keeps_key` | ok; pin tests (green at de0bbb8 by design, 4.7) | the first agent's mutations (scratch `mut/`: `clearly-whole-name`, `store-whole-name`, `matches_any-whole-name`, `guard-removed`) |
| `identity_mass_reuse_guard` | ok | the guard off (m1); `Retire` kept under the guard (m2) |
| `identity_mass_reuse_roundtrip` (R1-9, was [unverified]) | ok: rule 2 does re-claim a `missing` identity at the same id; the keys minted for the other games are parked `missing` too | m1, m2 |
| `identity_survives_reopen` | ok | whole-name compare (m16) |
| `identity_reinstall_rebinds_unique` | ok; pin test | rule 2 takes no unique candidate (m24, run in a second target folder while the workspace run held the first) |
| `state_migration_0005_fresh` (`migrate_tests::`) | ok | no post-step (m6) |
| `state_migration_0005_populated` | ok | no post-step (m6), rules not rewritten (m8), links not moved (m9), `game_tag` copy removed from the SQL (m10) |
| `state_migration_failure_rolls_back` | ok (errors in the SQL, in the Rust step, and a foreign key row) | no `foreign_key_check` (m5), no post-step (m6), step error ignored (m7) |
| `state_corrupt_then_restore` | ok (a daily copy; and a `bak-v4` copy restored and migrated) | m6, m9, m10 |
| `state_open_requires_app_lock` (`tests/applock.rs`, a binary of its own) | ok | the check off (m14); the drop keeps ownership (m15) |
| lco-ui `many_ids_changing_owner_at_once_delete_nothing`, `many_ids_changing_owner_at_once_toast_and_delete_nothing` (h3 tests, not spec ids) | ok | the ui's `mass_reuse` lines off (m25) |
| `state_attach_pga_read_only` (`tests/state.rs`, was `attach_pga_is_read_only`) | ok; renamed only | not re-run red (unchanged body) |
| `migrate_0005_keeps_game_tag` | ok | `game_tag` copy removed from the SQL (m10), no post-step (m6) |
| `migrate_merge_rewrites_rules` (both halves: 0005 and a fold-version bump) | ok; "the playlist still lists its games" is checked as the games of its tags (the rule evaluator is rules') | m8, m9, no fold re-run (m17), indexes not dropped (m22), junk rule overwritten (m21) |
| `migrate_backup_with_held_reader` | ok | the de0bbb8 copy (checkpoint, then `fs::copy` of the main file) (m3) |
| `migrate_backup_overwrites_stale_copy` (both halves: `bak-v4` and the fold copy) | ok | a copy skipped when the file exists (m4); step error ignored (m7); fold copy after the commit (m18); no re-run (m17) |
| `migrate_fold_backup_pruned_to_three` | ok | no fold prune (m12); `recover` offers fold copies (m13) |
| `migrate_fold_version_bump_populated` | ok | m17, m22 |
| `migrate_fold_rerun_backup_first` | ok | copy after the commit (m18), m17 |
| `migrate_fold_rerun_skips_unparsable_rule` | ok | m21, m17 |
| `migrate_fold_rerun_console_twin_suffix` | ok | twins merged instead of marked (m20), m17 |
| `migrate_fold_rerun_failure_starts` | ok | no failure notice kept (m19; a first, wrong m19 that still wrote the notice passed and is not counted) |
| `migrate_copy_failure_aborts` (not a spec id; R3-4) | ok | a failed copy ignored (m11) |

Also still green: the 31 older tests of `tests/state.rs` (one helper, `damage_but_keep_openable`, writes a bad page
type instead of cutting an index out of `sqlite_master`, which does not show in `integrity_check` on the
`VACUUM INTO` copy of a version 5 file: checked by putting the old helper back, scratch `run2/`) and the older
identity tests.

## Suite results (2026-11-24, on 67f465d)

| Command | Result |
|---|---|
| `cargo test -p lco-state -p lco-base -j 3` | ok: lco-base 34, lco-state unit 63, `tests/applock.rs` 1, `tests/state.rs` 31; 0 failed (three runs in a row) |
| `cargo clippy -p lco-state --all-targets -- -D warnings` | clean (also `-p lco-ui`, because two of its files changed) |
| `cargo test --workspace -j 3` | ok: 1487 passed, 0 failed, 15 ignored (the ignores were there before). The first run, before edb7a6d and 67f465d, stopped on 3 failed lco-ui tests (the mass-reuse toast and two config-name stamps) and was fixed as said above |
| `cargo fmt --all -- --check`, `scripts/check-docs.py --strict`, `scripts/check-secrets.py` | ok |
| User data | `find` listings of the four lutris-console folders before (`user-data-start-2.txt`) and after (`user-data-end-2.txt`) are equal; `~/.local/share/lutris/pga.db` size and mtime unchanged; `~/.config/lutris` does not exist (scratch `~/Dev/sandbox/lco-p4/p4-data-s1/`) |

Not run: the ignored lco-ui phase 2 HOME test whose assertion changed (it runs in the gate step
`core-integration`, `tests/integration-core/run.sh`), `make check-partial MERGE=data` (no gate on this branch),
anything hidden or on a desktop (nothing here needs it).

## Decisions

| # | Decision | Spec place |
|---|---|---|
| DA-1 | `PRAGMA foreign_key_check` runs after **every** migration entry, not only 0005 (a file built by the runner has foreign keys on, so earlier entries cannot be hit by it; any row fails the entry) | 4.2 |
| DA-2 | New `Error::MigrationFailed { failed, at, backup, reason }`: the version kept and the copy's path, in the message too ("the file stays at version 4, a copy from before is .../state.db.bak-v4"); a failed copy is the same error with `backup: None` | 4.2, 4.8 (R1-10), R3-4 |
| DA-3 | New `Error::NeedsOwner { found, needs }` (text unchanged from the old `Invalid` message): `open_no_migrate` on an older file, and `open` without ownership on an older or missing file (`found` 0) | 4.6 |
| DA-4 | 0005's merge notice is `kv migrate.0005.merged` (`NameMerge` JSON: tags, statuses, rules, rules_skipped), taken once by `StateDb::take_name_merge`; the toast text is the ui's | 4.2 item 3 |
| DA-5 | The fold re-run runs inside the owner's `StateDb::open` (no separate call to forget); its result is `kv fold.rerun.notice` (`FoldNotice::Compared` or `Failed`), taken once by `StateDb::take_fold_notice`; `FoldNotice::text()` gives the 4.2 toast and, for a failure, "Names could not be compared again; nothing was changed. It is tried again at the next start." | 4.2 |
| DA-6 | A category twin of the re-run keeps its name and gets the suffix on `name_fold` only: `#<lutris id>` for a Lutris category (as reconcile's `cafe#12`, 4.5), ` (<registry id>)` for a console-only one; `attention = 'twin-name'`; the lower id keeps the plain fold | 4.2, 4.5 |
| DA-7 | Fold copies are pruned by modification time (newest three), apart from `bak-v`; a stored version is written into the file name with characters other than `A-Z a-z 0-9 . _ -` as `_`; an empty stored version is `none` | 4.2, 4.8 |
| DA-8 | `mass_reuse`: replaced ids `>= 3` and `replaced * 100 >= active * 25`, `active` = active identities of the source before the scan; under it the keys minted for the other games are parked `missing` on the way back too, so a second swap also returns them | 4.7 |
| DA-9 | `AppLock` uses `std::fs::File::try_lock`, holds the open file, writes the pid into `app.lock` for people (nothing reads it); a second take in the same process is refused too (flock is per open file) | 4.6 |
| DA-10 | The failure points of the tests (`db::fail`, thread-local, `#[cfg(test)]`) are `migration-<n>-sql`, `0005-names`, `copy` and `fold-rerun-step4`; the tests that use them are unit tests in `src/migrate_tests.rs` | 10 |
| DA-11 | `create_tag` keeps returning the existing id for a twin (as before, now by fold); "refused" for statuses and custom field options (`state_names_fold`) is step 2 | 4.2, 10.1 |
| DA-12 | `phase4-base` merged (90fd64c): 12.1 puts base before data, and 0005 stores `lco_base::FOLD_VERSION` | 12.1 |
| DA-13 | The two `applock` unit tests run one at a time (a mutex): a child spawned by one holds every open file of the process between fork and exec, so a lock dropped then is still held (67f465d; 6 of 6 runs failed before, 8 of 8 pass). The console holds its lock for life, so this is a test matter only | 4.6 |
| DA-14 | Under `mass_reuse` the ui keeps h3's toast through `stale_blocked` fed from `Plan.replaced` until the ui agent writes the 4.7 (d) notice | 4.7 |

## Deviations from the spec (the code is followed)

* 4.2 says the fold re-run "shows one notice"; the state crate keeps it (`kv fold.rerun.notice`) and the ui shows
  it. The failure text is not in the spec (DA-5).
* 4.2 says the later category twin "gets the Lutris-id suffix" without naming the column; 4.5 puts it on
  `name_fold`; done so for both kinds (DA-6).
* The migration runner checks foreign keys over the whole file. A user file with an orphan row from an earlier
  bug would fail 0005 every start (state unavailable) although 0005 made no orphan. The lead's M0 check found none
  on a runner-built file; the final round checks the user's safety copy (below).

## Contract notes (exact text for the lead)

* Spec 4.2, at the end of the fold re-run paragraph, add: "The re-run runs inside the owner's `StateDb::open`;
  its result is kept in `kv fold.rerun.notice` and taken once with `StateDb::take_fold_notice` (`FoldNotice`,
  data step 1). The failure notice says: 'Names could not be compared again; nothing was changed. It is tried
  again at the next start.' A category twin keeps its name; the suffix (`#<lutris id>` or ` (<registry id>)`)
  is on `name_fold` (DA-6)."
* Spec 4.8, row "A migration fails", add after "the log names the `.bak-v4` copy": "(`lco_state::Error::MigrationFailed`
  carries `failed`, `at` and `backup`; its text names the copy)".
* `docs/state-db/0005_phase4.sql`: none; the file is applied as it is (M0-10).

## For the final round

* Before L0 migrates the user's real `state.db` 4 to 5: run `PRAGMA foreign_key_check` on the safety copy (with
  `sqlite3`); any row makes migration 0005 fail on every start and the console runs with state unavailable
  (DA-1). Then open the copy once with the phase 4 build under the fixture rules of 4.9 and check
  `schema_version` 5, `state.db.bak-v4` beside it and `kv migrate.0005.merged` for twins merged.
* The fold re-run on real data happens only when `FOLD_VERSION` changes in a later release; phase 4 runs it on
  test files only.

## Open items (step 2 of the data row, and hand-offs)

* `it_identity_real_lutris_rename` (R3-2): done in verification 2 (8af6b5f, after merging `phase4-lutris`,
  231945b). At step 1 the lutris row's script did not exist on `phase4-lutris` (3b321a6, 2026-11-24).
* Not written yet (step 2): `state_tags_crud`, `state_tags_cascade`, `state_status_crud`,
  `state_status_order_default_none`, `state_names_fold` (statuses and custom field options refuse twins),
  `state_tag_id_never_reused` (the id half is shown in `migrate_0005_keeps_game_tag`; the `missing` half needs
  rules), `state_tag_undo_restores_id`, `state_epoch_every_table`, `state_epoch_trigger_cost`,
  `state_two_writers_epoch`, `state_no_busy_between_inproc_writers`, every `reconcile_*`, `identity_stale_is_unknown`,
  `identity_uninstalled_keeps_key` (its `t_game` half is rules', its `Library::games()` half lco-core's: step 2
  decides where it lives), `migrate_phase2_home`, the `console_category` store, the other stores of the row and
  `docs/phase4/api-data.md` (M1 exit).
* ui: `AppLock::take` and `applock::enforce(true)` in `main.rs`; show `take_name_merge`, `take_fold_notice` and a
  `MigrationFailed` open as 4.8 says; under `identity::mass_reuse(&plan)` replace the h3 toast fed by
  `stale_blocked` (DA-14) with the notice of 4.7 (d) and skip the reconcile of that load.
* ext: `ExtHost::new` takes `owner` from `applock::held()` (R3-3); `open_no_migrate` now returns
  `Error::NeedsOwner` (same text) for an older file.
* Not verified: anything on a real desktop or with the user's files; `cargo test --workspace` ran (Suite
  results) but the gate (`make check-partial MERGE=data`) did not, because `phase4-gate` is not merged here.

# Step 2 of 2 (label p4-data-s2, 2026-11-24): the stores, the registry, reconcile, epochs, M1 exit

Commits on `phase4-data`: 7026c43 (stores), e8065c3 (registry, reconcile, `epoch.rs`, `LutrisFacts`), 6e7095b (SQL
text as literals), ae3c8ad (epoch, writer, uninstalled, stale and phase 2 HOME tests), 61cc8be (a deleted row holds
its name during the Undo), de1c6aa (three more assertions found by mutation), and the commit that adds
`docs/phase4/api-data.md` and this section. No merge in this step. No GUI, no user data, no Lutris code ran: every
test is a cargo test on temporary folders; `tests/home.rs` reads Lutris-shaped pga.db files it writes itself with
lco-core's own `Library`.

## Research first (step 2)

| What | Found | Used |
|---|---|---|
| Lutris's reserved category names | `L/database/categories.py` `is_reserved_category`: empty, a leading dot, `all`, `favorite` (read in the installed Lutris 0.5.22 source) | `category::is_lutris_reserved`, the same four rules, case as Lutris has it |
| NFC for names and custom text | `icu_normalizer` (already in `Cargo.lock` through `lco-base`'s fold) | a direct dependency of `lco-state` (`normalize_name`, custom text values); no new crate in the lock file |
| Reading pga.db in the HOME tests | lco-core's `Library::load`, `categories::game_links`, `LutrisPaths::for_data_dir`, `config::Config::load_from` | dev-dependency `lco-core` of `lco-state` (lco-core does not depend on lco-state, so no cycle) |
| Rename detection by members | the spec's Jaccard rule (4.5); no crate needed (two `HashSet`s) | `category::overlap` |
| A rule-file walker for "who uses this" | the step 1 `rewrite_rule` walker (`names.rs`) | `rule_names` walks the same shape (`all`, `any`, `none`, `field`, `value`) |
| Name rules (D19) | lco-core has the category checks for pga (`plan_create`), but lco-state cannot depend on lco-core | own copy in `names.rs` (`normalize_name`, `check_name`, `NameError`, `RESERVED_FOLDS`); contract note below proposes one copy in `lco-base` |

## What was built (by spec section)

* **4.1, 6.3, 6.9 tags (7026c43):** `create_tag` normalises (trim, one space, NFC, 1 to 60 characters) and looks the
  fold up (`ON CONFLICT(name_fold)`): a twin returns the existing id. `rename_tag` refuses another tag's fold.
  `delete_tag` returns `TagUndo` (the tag and its games); `undo_delete_tag` puts the tag back with **the same id**
  and the links of games whose identity still exists; refused (`NameError::Duplicate`) when the id or the fold is
  taken. Live check `check_tag_name`. Counts, lists, tag and untag.
* **6.9 statuses:** `create_status` (key = slug of the label, made unique with `-2`, `-3`; goes last), `rename_status`
  (label only, the key rules hold never changes), `set_status_completed`, `move_status` (renumbers 10, 20, ...),
  `delete_status` (built-in refused; its games get no status) and `undo_delete_status` (same id, key, order and flag;
  only games that still have no status get it back). No status is set by default (D23).
* **5.3, 6.12 custom fields (M0-9):** `custom_field_defs` returns `lco_base::CustomFieldDef` in the user's order;
  create, rename (label only), show in filters, move, options (1 to 50, no fold twins; removing an option clears the
  values that held it, one Undo restores both), delete with Undo (same id, values and members).
  **Write-time kind check** in `set_custom`: text NFC 1 to 1000 characters, date `YYYY`, `YYYY-MM` or a real
  `YYYY-MM-DD`, enum one option (stored in the option's spelling, matched by fold), multi_enum a list of options
  (duplicates dropped, an empty list clears), number finite, rating 0 to 10, duration 0 or more, bool. A refused
  value leaves the stored one.
* **5.1, D37 presets and smart playlists:** save, update, rename, list, delete with Undo (same id when still free:
  these tables have no `AUTOINCREMENT`); a smart playlist is created pinned (D17), its limit is `None` or 0 for no
  limit, else 1 to 5000; tab names refuse a leading dot and the built-in tab titles; `update_playlist` refuses a
  manual (phase 3) playlist; a manual playlist's delete and Undo keep its items in order.
* **5.8 badges:** `badge_defs`, the seven core rows by `importance` (rules evaluate them).
* **4.4 delete windows:** `rule_users(&RuleTarget)` counts the presets, playlists and badge rules that name a tag
  id, a status key, a category id or a custom field key.
* **4.3, 4.5, D80 the `console_category` registry and `reconcile_categories` (e8065c3, 61cc8be):**
  `reconcile_categories(&ReconcileInput)` is a pure function (pga rows, registry rows, `accepted`, `mass_reuse`,
  `now`) that returns `Reconcile { actions, skipped, toast }`; `StateDb::apply_reconcile` writes the actions in one
  transaction; `reconcile_console_categories` does both. Guards, in this order: root not accepted (D70), pga read
  failed (`None`), a mass-reuse load (4.7 (c)), mass vanish (3 or more linked rows vanish and more than half of the
  linked rows: nothing changes, toast "Lutris shows far fewer categories than before. Nothing was changed.").
  Rows marked `deleted` are skipped (the 10 s Undo), and while one is there its name is held: a pga row of that
  fold that no registry row holds gets no row and no link that load (the Undo links it, DA-29). Per pga row: same id
  and same text = seen (counts and members, a gone mark cleared); same id and another text = rename when the member
  overlap (Jaccard of game keys) is 0.5 or more, rename marked `maybe-renamed` above 0, else the old row is detached
  (marked gone, loses the id) and a new row is made; no row with the id = a free row of the same fold takes it, else
  a new row (origin `lutris`, pinned by the column default 1, never re-pinned); a fold twin gets `#<lutris id>` on
  `name_fold` and `attention = 'twin-name'`. Registry rows whose pga row is missing: emptied and pruned (`last_count`
  0) = pending (link dropped, row kept); else gone (`gone_loads + 1`, `gone_since` set on the first), deleted when
  both two loads and 7 days from the first missed load are reached; one summary toast for the rows deleted in a
  load. The registry writes for the ui: `create_console_category` (D19 against live rows; a gone row of the same
  name is revived in place, a `deleted` row of the same name is purged and replaced), `set_category_lutris`,
  `category_emptied` (F2), `rename_console_category`, `merge_console_category` (rules rewritten to the kept id,
  D41, D46), `mark_category_deleted`, `undo_category_delete`, `purge_deleted_categories`, `set_category_pinned`
  (the only writer of `pinned` after creation).
* **9, D71 epochs (e8065c3):** `Epochs { state, play, field }`, `StateDb::epochs()` (one read transaction) and
  `data_version()`.
* **D64 stale is unknown:** `identity::LutrisFacts::read(cats_stale, favourite, hidden, categories)` gives `None` for
  all three while the mark is set; `in_default_view` (only a known not-hidden game), `in_hidden_view` (hidden or
  unknown), `note` ("Status unknown"); `identity::stale_keys`.
* **D39 option B:** not built (M0-15: the clean-up is off by default and option B is not chosen; there is no
  `tests/lint/option-b`).
* **10.1 `lint_no_sql_format` (6e7095b):** the column lists are `macro_rules!` used with `concat!`, so every SQL text
  in `crates/lco-state/src/` is a literal; `move_row` takes its two statements. One test function builds SQL from
  table names read from `sqlite_master` (contract note 1).
* **M1 exit:** `docs/phase4/api-data.md`, generated from the code at `HEAD` by
  `~/Dev/sandbox/lco-p4/p4-data-s2/gen_api.py`; the logic of the gate's `tests/lint/api_sigs.sh` run on a
  settled copy of it against this tree passes.

## Test ids (step 2)

All run by `cargo test -p lco-state`. "Red" means the test failed with the change named and passed again after
`git checkout` put the file back; the runner and every log are in `~/Dev/sandbox/lco-p4/p4-data-s2/mut/`
(`run.py`, `muts.py`, `<id>.log`, `summary.txt`): 88 changes in 94 runs. Five changes first survived (r09,
x09, x12, x15, x16): each gap got code (61cc8be, DA-27) or an assertion (de1c6aa), and the re-run was red.

| Id (file) | Status | Shown red by |
|---|---|---|
| `state_tags_crud` (`tests/stores.rs`) | ok | no fold (s01), no duplicate check (s03), length in bytes (s04), no space collapse (x13), wrong counts (x22) |
| `state_tags_cascade` | ok | 0005 `game_tag.tag_id` without `ON DELETE CASCADE` (s05), `game_key` without it (s06) |
| `state_status_crud` | ok | s03; rename changes the key (s12); Undo overwrites a newer status (s13); built-in deletable (s14); new status sort 0 (s16); slug keeps case (x14) |
| `state_status_order_default_none` | ok | order by id (s15), s16, move past the end (s17), a default status written with the game state (s18) |
| `state_names_fold` | ok | s01, s03, fold that drops accents (s02) |
| `state_tag_id_never_reused` | ok; the `missing` rule node is rules' (5.6) | 0005 `tag_new` without `AUTOINCREMENT` (s07); rule walker blind to groups (s28) |
| `state_tag_undo_restores_id` | ok | Undo with a new id (s08), without links (s09), without the identity check (s10), ignoring a fold twin (s11) |
| `state_console_category_reconcile_new_pga_row`, `_same_name_updates_counts`, `_rename_by_overlap`, `_pruned_empty_pending`, `_gone_marked`, `_links_same_fold`, `_twin_names_suffixed`, `_reserved_skipped` (`tests/reconcile.rs`) | ok | no creates (r19); seen count 0 (r20); rename keeps the old name (r22); pending branch off (r08); gone not marked (r21); no link by fold (r12); no twin suffix (r10); reserved names read (r11) |
| `reconcile_skips_empty_read` | ok | a failed read taken as empty (r04) |
| `reconcile_skips_signature_change` (the real `identity::check_signature`) | ok | `accepted` ignored (r03); signature check always true (r24) |
| `reconcile_skips_mass_vanish` | ok | guard off (r06) |
| `reconcile_gone_needs_two_loads` | ok | deleted after two loads without the 7 days (r07) |
| `reconcile_id_reuse_not_rename`, `reconcile_reuse_detaches_old_row` | ok | no detach at zero overlap (r02) |
| `reconcile_rename_plus_adds_while_closed` | ok | overlap not Jaccard (r18), r22 |
| `reconcile_maybe_renamed_keeps_rules` | ok | rename threshold above 0 (r01) |
| `reconcile_recreate_gone_name_revives` | ok | no revive (r17) |
| `reconcile_gone_has_no_tab` | ok | a gone row on the strip (r15), r17 |
| `reconcile_one_summary_toast` | ok | toast of the first name only (r16) |
| `reconcile_remove_last_member_stays_pending` | ok | `category_emptied` keeps the count (r08b) or the link (r08c) |
| `reconcile_skips_deleted_during_undo` | ok | deleted rows read (r09); a deleted row's name not held (r09b); Undo without the count (x17); purge ignores the time (x18) |
| `reconcile_lutris_category_pinned_by_default` | ok | 0005 `pinned DEFAULT 0` (r13) |
| `reconcile_does_not_repin` | ok | a seen load re-pins (r14) |
| `reconcile_skips_unaccepted_root` | ok | r03 |
| `state_epoch_every_table` (`tests/epoch.rs`: one write to each of the tables, on the writer, seen by the reader's state epoch; the trigger tables bump only their own epoch) | ok | state epoch not read (e01); 0005 without `field_value_epoch_d` (e02); a play trigger that bumps field too (e03) |
| `state_epoch_trigger_cost` (20,000 `field_value` rows in one transaction: 74 ms best of 3, debug build; limit 300 ms) | ok | e02 (the per-row count) |
| `state_two_writers_epoch` | ok | e01 |
| `state_no_busy_between_inproc_writers` (4 writer threads x 200 transactions through one `Arc<Mutex<StateDb>>`, a reader thread on its own connection) | ok | rollback journal and no busy wait (e04) |
| `identity_stale_is_unknown` (`tests/home.rs`) | ok | facts known while marked (h01); unknown in the default view (h02); every key stale (h03); unknown not in the Hidden view (x20); no note (x21) |
| `identity_uninstalled_keeps_key` (lco-core reads the pga.db; the `t_game` half is rules' `rules_uninstalled_kept_not_listed`) | ok | uninstalled rows skipped by the scan (h04), h03 |
| `migrate_phase2_home` (a phase 2 HOME: config.toml with the keys of bf97005, a Lutris 0.5.22 pga.db with installed, uninstalled and service games, the backups folder; no state.db; then state.db versions 1 to 4 in the same HOME) | ok | 0005 that drops `game_tag` (h05); no copy before a migration (h06) |
| not spec ids: `custom_fields_define_rename_move_options_delete`, `custom_values_are_checked_at_write`, `presets_save_update_rename_delete_undo`, `smart_playlists_create_pin_update_delete_undo`, `badges_are_the_seven_core_rows_by_importance`, `rule_users_count_presets_playlists_and_badges`, `registry_rename_merge_and_pin`, `reconcile_skips_a_mass_reuse_load`, `baseline_bumps_the_play_epoch_only_when_it_changes` | ok | s19 to s28, x01 to x16, r05, r23, e05 |

Two changes did not turn a test red and are not counted as proof: r07 run against `reconcile_one_summary_toast`
too (that test is not about the 7 days; it is red by r16), and x19 (`rename_console_category` without its own
duplicate list): the unique index on `name_fold` refuses the same rename with the same error, so the change cannot
be seen (an equivalent change). Also equivalent: dropping the "two loads" half of the delete rule, because
`gone_since` is set by the first counted load, so 7 days after it is always a second load or later.

Still green: the 63 unit tests, `tests/applock.rs` and the 31 tests of `tests/state.rs` (one test changed only its
calls: `custom_fields_presets_playlists` uses `create_custom_field` with `CustomKind`, `save_preset` with four
arguments, and a manual playlist by SQL).

## Suite results (2026-11-24)

Run on de1c6aa (code and tests as committed; this commit adds only documents). Logs in
`~/Dev/sandbox/lco-p4/p4-data-s2/suite/`.

| Command | Result |
|---|---|
| `cargo test -p lco-state -p lco-base -j 3` | ok: 176 passed, 0 failed (lco-base 34; lco-state unit 63, `applock` 1, `epoch` 5, `home` 3, `reconcile` 26, `state` 31, `stores` 13) |
| `cargo clippy -p lco-state --all-targets -- -D warnings` | clean |
| `cargo test --workspace -j 3` | ok: 1534 passed, 0 failed, 15 ignored (the 15 that were ignored before) |
| `cargo fmt --all -- --check`, `scripts/check-docs.py --strict`, `scripts/check-secrets.py` | ok |
| gate lints from `.worktrees/p4-gate` against this tree: `rustlints.py no_sql_format`, `write_sites`, `ui_no_db`, `one_witness`, `state_open_callers`, `no_discover_in_tests`, `no_ignore`; the `api_sigs.sh` logic on a settled copy of `api-data.md` | pass, except `no_sql_format` (one test function, contract note 1) and `one_witness` (the stale allow line the gate record expects the integrator to remove) |
| `state_epoch_trigger_cost` measured | 77 ms for 20,000 rows (debug build, best of 3; 74 ms in an earlier run) |
| User data | `find` listings of the four lutris-console folders before (`user-data-start.txt`) and after (`user-data-end.txt`) are equal (94 entries); `~/.local/share/lutris/pga.db` 135168 bytes, mtime 1795467432, unchanged; `~/.config/lutris` does not exist (scratch `~/Dev/sandbox/lco-p4/p4-data-s2/`) |

## Decisions (step 2)

| # | Decision | Spec place |
|---|---|---|
| DA-15 | The leading-dot and built-in-name rules apply to tabs only (categories and smart playlists); tags, statuses, custom fields, options and presets refuse empty, too long and duplicates (D19 names tabs; 6.3 says "the same five apply") | D19, 6.3 |
| DA-16 | Name rules live in `lco-state` (`names.rs`); `lco-core` keeps its own pga checks. One copy in `lco-base` is proposed (contract note 3) | D19 |
| DA-17 | Custom text values: trimmed, NFC, 1 to 1000 characters; enum values stored in the option's own spelling, matched by fold; a multi_enum list drops duplicates and an empty list clears the field | 6.12, 5.3 |
| DA-18 | A playlist limit of 0 or `None` is no limit; 1 to 5000 else (`Error::Limit`) | D37 |
| DA-19 | The Undo of a preset or playlist delete gets the same id when it is still free and says which id it used (these tables have no `AUTOINCREMENT`; 0005 adds it only to `tag` and `console_category`) | D78, D35 |
| DA-20 | A new status key is the slug of its label (fold, letters and digits, other runs one `-`), made unique with `-2`, `-3`; the new status goes last (`sort` = highest + 10); a move renumbers 10, 20, ... | 6.9 |
| DA-21 | The Undo of a status delete gives the status back only to games that still have none | 6.9, D35 |
| DA-22 | `update_playlist` refuses a manual playlist; manual playlists keep phase 3's `playlist_add`, `playlist_remove`, `playlist_items` | D37 |
| DA-23 | `ReconcileInput` carries `accepted` (D70) and `mass_reuse` (4.7 (c)); every guard returns `skipped` with no action, so a skipped load changes nothing | 4.5, 4.7, D70 |
| DA-24 | Mass vanish: 3 or more linked rows vanish and more than half of the linked rows | 4.5 |
| DA-25 | Delete after two loads and 7 days, counted from the first missed load ("whichever is later"); a gone row keeps its `lutris_id`, so its return is an ordinary seen load that clears the mark | 4.5 |
| DA-26 | The overlap is Jaccard of game keys; the registry keeps the keys of the last load (`member_keys`, sorted, one per line) | 4.5 |
| DA-27 | A pga row is skipped while a `deleted` registry row has its fold (the Undo window): no new row and no link, so an Undo that re-makes the pga row before the registry half never leaves two rows for one category (61cc8be) | 4.3, 4.5 |
| DA-28 | `create_console_category` revives a gone row of the same name in place (same id, `origin` console, pinned) and replaces a `deleted` row of the same name (purged, then a new row); the result says which | 4.3 |
| DA-29 | `epochs()` reads the three numbers in one read transaction; `data_version()` is the state epoch alone | 9, D71 |
| DA-30 | D64 is helpers, not a view: `LutrisFacts` and `stale_keys`; the ui builds its lists and notes from them | D64 |
| DA-31 | `lco-core` is a dev-dependency of `lco-state` (the HOME tests read pga.db with the app's own reader) | 10 |
| DA-32 | The every-table epoch test writes by taking one row out and putting it back in one transaction, foreign keys off on the writer for it (an UPDATE to the same value writes no page, so the state epoch does not move); the foreign key check is empty afterwards | 9, 10 |
| DA-33 | SQL column lists are `macro_rules!` with `concat!` (10.1 `lint_no_sql_format`) | 10.1 |

## Deviations (the code is followed)

* 6.3 "the same five apply" to every name: only tabs refuse a leading dot and a built-in name (DA-15).
* 4.5 names no rule for a pga row whose fold a `deleted` row holds; DA-27 adds one.
* `state_tag_id_never_reused`: the `missing` half (a rule node on a deleted id) is a rules test; here the stored rule
  keeps the id byte for byte, `rule_users` still counts it and no new tag gets the id, before and after a reopen.

## Reuse

Lutris's `is_reserved_category` rules (copied as four conditions, not imported); `icu_normalizer` (already locked);
lco-core's `Library`, `categories::game_links`, `LutrisPaths::for_data_dir` and `Config::load_from` in tests;
step 1's rule walker shape and `rewrite_stored_rules` (the merge).

## Contract notes (exact text for the lead)

1. `tests/lint/sql_format.allow` (the gate's file; at the data merge): add the line
   `crates/lco-state/tests/epoch.rs | state_epoch_every_table | identifier from a constant (the test writes one row of every table named in sqlite_master) | permanent`.
   And, as `docs/phase4/gate.md` already says, remove the stale `one_witness.allow` line of
   `crates/lco-state/src/identity.rs | lutris_fingerprint` (its hit went in a8baebb).
2. Spec 6.3, after "the same five apply": add "(the leading dot and the built-in tab names only for the two kinds
   that become tabs, categories and smart playlists, D19; data DA-15)".
3. Spec D19 (or 12.1, rules row): "The name rules (`normalize_name`, `check_name`, `NameError`, `NameKind`,
   `RESERVED_FOLDS`, `NAME_MAX_CHARS`) move to `lco-base::names` in phase 5 so lco-core's pga checks and lco-state
   share one copy; phase 4 keeps them in `lco-state::names` (data DA-16)."
4. Spec 4.5, after "Reconcile skips every row with `attention = 'deleted'`": add "and, while such a row exists, a
   pga row of its fold that no registry row holds gets no row and no link in that load (the Undo links it; data
   DA-27)".
5. Spec 4.5, the gone row: add "the row keeps its `lutris_id` while it is gone, so a load in which it is back is an
   ordinary seen load (data DA-25)".
6. `docs/state-db/*`: none.

## For the final round

* After L0 migrates the user's state.db (step 1's item), the first start runs `reconcile_console_categories` on the
  user's real categories: check on the safety copy that the registry has one row per pga category (reserved ones
  skipped), that twins have `#<id>` folds and that no toast says anything was deleted.
* `state_epoch_trigger_cost` measured 74 and 77 ms (debug build, best of 3) on this machine; the spec's 108 ms for 100,000
  rows is a release-build number and was not measured here.

## Open items (after step 2)

* `it_identity_real_lutris_rename` (R3-2): done in verification 2 (8af6b5f, after merging `phase4-lutris`,
  231945b). Correction: this line said `--identity-probe` was ui's; spec 12.1 gives that dispatch to the lutris
  row, and it is in `crates/lco-ui/src/cli_cats.rs` on `phase4-lutris`. The script came to `phase4-lutris` at
  c87cbd4, after this step's last commit.
* `make check-partial MERGE=data` not run (the gate is not merged into this branch); the gate's
  `lint_no_sql_format`, the other source lints and the `api_sigs` logic were run from the gate worktree against
  this tree: all pass but the two allow-file lines of contract note 1.
* Option B (D39) is not built.
* ui (M2): call `reconcile_console_categories` after every load with `accepted` and `identity::mass_reuse(&plan)`,
  `purge_deleted_categories` at the end of each 10 s Undo and at start, the `check_*` functions for live text entry,
  `LutrisFacts` for the default and Hidden views and the "Status unknown" note, `take_name_merge` and
  `take_fold_notice` once after open.
* Not verified: anything on a real desktop or with the user's files.

# Verification 1 (label p4-data-fix1, 2026-11-24): the category registry fixes

Six findings of verification 1 on the data row, all on `console_category` and its reconcile (spec 4.5). All six
were real; the fix is afa2169. DA-25 stands (a gone row keeps its `lutris_id`, so a load in which it is back by
the same id is a seen load); the bugs came from counting and holding that id, not from keeping it.

| id | outcome | what changed | test |
|---|---|---|---|
| p4-data-v1-spec-1 | fixed | The mass-vanish guard counts only the rows that were in pga.db at the last load: `lutris_id` set and not `gone-in-lutris`, for both `vanished` and `linked` (DA-34). A row marked gone in an earlier load is not counted again, so deletes spread over several loads never trip it | `reconcile_mass_vanish_counts_one_load` (2 then 1 of 5 deleted: no skip; a category made in Lutris later gets a row with a tab; A, B and C deleted after two loads and 7 days, one summary toast; a real mass vanish is still caught: `MassVanish { vanished: 4, linked: 6 }` when 4 of the 6 live rows go after 1 of 7 went earlier); `reconcile_random_loads_keep_invariants` |
| p4-data-v1-defects-1 | fixed (same cause as spec-1) | As spec-1. The single-load case (3 of 5 really deleted while the console is closed: the guard fires at every later load) is what the spec's text asks for; it is left as it is and asked of the lead (contract note 10) | as spec-1 |
| p4-data-v1-spec-2 | fixed | One registry row per Lutris id (DA-35): `set_category_lutris`, `undo_category_delete` and `merge_console_category` first take the id from any other row (`lutris_id` and `lutris_name` NULL, marked `gone-in-lutris`; a row already gone keeps its count and clock, any other starts counting at the next load). Reconcile keeps one holder per pga id (a live row with the exact pga text first, then the lowest id) and detaches any other in the same load. Signatures unchanged | `reconcile_gone_row_reused_id_one_row` (the e4 sequence, with the gone row named before and after the new one), `reconcile_set_lutris_releases_stale_holder` (the registry not yet reconciled), `reconcile_undo_and_merge_release_stale_holder`, `reconcile_two_holders_keep_one` (pure, both row orders) |
| p4-data-v1-defects-3 | fixed (same cause as spec-2) | As spec-2, plus a Detach keeps an already gone row's `gone_loads` and `gone_since` (DA-36), so a reused id does not push the delete back by 7 days | `reconcile_gone_row_reused_id_one_row` (the "Abc" case: the gone row is deleted 7 days after its first missed load), `reconcile_detach_keeps_gone_clock` |
| p4-data-v1-defects-2 | fixed | After a Detach the pga row is matched like one that no row holds: the Link search first, then a Create (DA-37) | `reconcile_reused_id_links_pending_row` (actions `Seen, Detach{Old}, Link{X, 5}`; one row named X) |
| p4-data-v1-defects-4 | fixed | `names::free_fold`: a twin's suffixed fold takes `-2`, `-3`, ... when another row holds it, in reconcile's `fold_for` (the row's own fold is not counted as taken) and in the fold re-run's `mark_category_twins` (DA-38). The Link search compares the fold of the row's name, not the stored `name_fold`, and among several candidates takes the one with most members in common, then the lowest id (DA-37) | `reconcile_twin_suffix_never_collides` (a category named `x#5`: the twin gets `x#5-2`), `reconcile_links_twin_by_name` (the finding's UNIQUE probe: a pending twin is linked back), `reconcile_link_prefers_member_overlap`, `reconcile_twin_rename_keeps_its_fold`, `migrate_fold_rerun_twin_suffix_unique` (a category named `rpg#9`: the re-run is no longer rolled back) |

**Shown red.** The 13 new tests were written first and run on the code of 647fb23: 11 of the 12 reconcile tests
and the migrate test failed (`~/Dev/sandbox/lco-p4/p4-data-fix1/red-reconcile.log`, `red-migrate.log`);
`reconcile_twin_rename_keeps_its_fold` passes there by design (it guards the own-fold exception of the new loop).
Then each of the 14 hunks of the fix was reverted alone and its test went red, every one
(`~/Dev/sandbox/lco-p4/p4-data-fix1/mut/run_mut.py`, logs `M1` to `M14` beside it). The random test was
also run with 1500 seeds of 300 steps (release build, once, not kept): green.

**Suite (2026-11-24, on afa2169).** `cargo test -p lco-state -p lco-base -j 3`: all pass (reconcile 38, lib 64).
`cargo clippy -p lco-state --all-targets -- -D warnings`: clean. `cargo test --workspace -j 3 --no-fail-fast`:
1547 passed, 0 failed, 15 ignored. A first workspace run without `--no-fail-fast` stopped on
`lco-desktop` `real_code_paths_against_stand_in_services` (`PowerError::Busy` while the machine was building);
`lco-desktop` does not use `lco-state`, the test passed three times alone and in the full run. `api-data.md`
regenerated from afa2169 (doc comments of `CategoryAction::Detach`, `Skip::MassVanish`,
`ConsoleCategory::name_fold`, `reconcile_categories`, `set_category_lutris`, `merge_console_category`,
`undo_category_delete`; no signature changed); the `api_sigs` logic on a settled copy: `PASS`.

## Decisions (verification 1)

| id | decision | spec |
|---|---|---|
| DA-34 | The mass-vanish guard counts over the rows that were in pga.db at the last load: `lutris_id` set and `attention` not `gone-in-lutris` (`linked`), and of those the ones whose id is not in this load (`vanished`) | 4.5 |
| DA-35 | One row per Lutris id. The writers that store an id a pga write gave (`set_category_lutris`, `undo_category_delete`, `merge_console_category`) first take it from any other row, which is marked `gone-in-lutris` (as a Detach; they take no `now`, so a row that was live starts counting at the next load). Reconcile keeps one holder per id (live, exact text, lowest id) and detaches the others; its own Create, Link and Rename never store an id another row holds | 4.5, 4.3 |
| DA-36 | A Detach keeps an already gone row's `gone_loads` and `gone_since` (DA-25: counted from the first missed load) | 4.5 |
| DA-37 | After a Detach the pga row goes through the Link search before a Create. The Link search compares `name_fold(name)`, not the stored fold, and takes the candidate with most members in common (Jaccard), then the lowest id | 4.5 |
| DA-38 | A twin's suffixed fold gets `-2`, `-3`, ... when it is taken (`free_fold`), in reconcile and in the fold re-run; a row's own fold is not taken | 4.5, 4.2 |

## Contract notes (verification 1, exact text for the lead)

7. Spec 4.5, guards: replace "or more than half of the registry's categories (and at least 3) vanished in one
   load" with "or more than half of the registry's categories that were in pga.db at the last load (linked and not
   already `gone-in-lutris`), and at least 3, vanished in this load (rows marked gone in an earlier load are not
   counted again; data DA-34)".
8. Spec 4.5, after the paragraph of the gone row (with contract note 5): add "**One row per Lutris id.** Lutris
   gives a deleted category's id to the next category, so a gone row can still hold an id that pga.db now uses for
   another one. Every write that stores a `lutris_id` (`set_category_lutris`, the Undo of a delete, the merge)
   first takes it from any other registry row, which is marked `gone-in-lutris` (a row already gone keeps its
   clock), and reconcile keeps one row per id and detaches the others (data DA-35, DA-36)."
9. Spec 4.5, the row "Overlap 0 and the old row had members, or the old row had none": replace "and then create a
   new row for the pga row" with "and then match the pga row as one that no row holds: a registry row of the same
   name with no live pga row is linked (most members in common first), else a new row is created (data DA-37)".
   In the twin row, after "`cafe#12`" add "(then `cafe#12-2` when a category is really named `cafe#12`; data
   DA-38)". In the Link row, after "same fold exists in pga" add "(the fold of its name, not its stored fold, which
   may carry a twin suffix)".
10. Question (defects-1, the single-load case): when 3 or more of 5 categories are really deleted in Lutris while
    the console is closed, the guard fires at every later load, the toast repeats and new Lutris categories get no
    row and no tab, for good. The spec's text asks for this, so the code follows it. A way out needs your decision,
    for example: accept the vanish once the same set of pga category ids has been seen on 3 loads in a row over at
    least one day (one `kv` entry with a hash of the ids and a count; no schema change), or an "Accept" action on
    the toast. Not built.

## For the final round (verification 1)

* With the item above (the first reconcile on the user's real categories, on the safety copy): also check that
  `SELECT lutris_id, count(*) FROM console_category WHERE lutris_id IS NOT NULL GROUP BY lutris_id HAVING
  count(*) > 1` returns nothing and that no `name_fold` ends in `-2` unless a real category name explains it.

# Verification 2 (label p4-data-fix2, 2026-11-24): identity rule 1, the rename test, twins, options

Thirteen findings of verification 2 on the data row; all were real and all are fixed. Commits on `phase4-data`:
231945b (merge of `phase4-lutris`, see below), 05880cf (identity rule 1), 8af6b5f (`part_rename`), 189ea00 (fold
re-run marks), 0c874b9 (category create, rename, `set_category_lutris`), 9b4998e (custom field options), 6144f81
(two more test cases), e7df8e1 (`api-data.md` regenerated), 2a11150 (cats restore after the merge), 481839e (open
items corrected), and the commit that adds this section.

**Merge.** `phase4-lutris` merged into `phase4-data` (231945b): the task gives `it_identity_real_lutris_rename` to
this row once lutris's script exists, and lutris comes before data in the 12.1 order. The script and
`--identity-probe` came with it (and `phase4-gate`, which lutris had merged, a6dc798). One conflict, in
`docs/phase4/record.md` (both sides appended lines under "M1/M2/M3 rows"): both kept, no line changed.

| id | outcome | what changed | test |
|---|---|---|---|
| p4-data-v2-spec-1 | fixed | `part_rename` of `tests/integration-core/identity-real-lutris.sh` written (8af6b5f), with a `rename` op in `identity_real_lutris.py` that runs Lutris's own Configure save after an identifier change (`rename_config`, then `Game.save()`; the media download and icon extraction of `on_save` are left out: network, no pga.db row). Open items corrected: `--identity-probe` is the lutris row's (`crates/lco-ui/src/cli_cats.rs`), not ui's (481839e). The 12.5 item holds: `Identity::scan_state` still passes the whole config name (`detail: g.configpath`, `crates/lco-ui/src/identity.rs`) and the rename part passes | `it_identity_real_lutris_rename`: `identity-real-lutris.sh rename` PASS, 15 ok lines; `tests/integration-core/run.sh identity_real` (both parts) PASS; `tests/run-id.sh script it_identity_real_lutris_rename` ok. Red with the whole-name compare of de0bbb8 put back in `same_detail` (game 900003 `minted cats_stale=1`) and with the guard of 480d089 put back (game 900004 lost its key to the new game 900010, `rebound`) |
| p4-data-v2-defects-4 | fixed (same as spec-1) | as spec-1 | as spec-1 |
| p4-data-v2-defects-1 | fixed | Rule 1's suffix pass at the same id is blocked only by another unclaimed row with the identity's fingerprint **and** its config suffix, i.e. games made in the same second (DA-39, 05880cf) | `a_rename_and_a_new_game_with_the_old_slug_keep_their_own_keys` (red on 480d089: `Mint` for 7, `Rebind` of the key to 9); step 3 of `it_identity_real_lutris_rename` (real Lutris: a rename plus an Add Game with the old slug). Still green: `same_second_games_keep_their_keys_when_ids_shift`, `shifted_ids_keep_every_key`, the swap tests, all 43 identity unit tests |
| p4-data-v2-spec-2 | fixed | DA-39 written down; contract note 11 gives the lead the exact 4.7 text | as defects-1 |
| p4-data-v2-spec-3 | fixed | The fold re-run gives a later twin its unique fold but marks it `twin-name` only when it had no mark: `gone-in-lutris`, `deleted` and `maybe-renamed` stay (DA-40, 189ea00). A live twin of a gone or deleted lower row gets its plain fold back when that row is deleted or purged (DA-42) | `migrate_fold_rerun_keeps_gone_and_deleted_marks` (the probe's rows plus a maybe-renamed and an unmarked twin; red on 480d089: the gone row back on the strip) |
| p4-data-v2-spec-4 | fixed | `create_console_category` purges a `deleted` row of the fold first on both paths, then revives; new result `CategoryCreated::RevivedAfterPurge { purged, id }`; every write mapped through `dup_fold` (DA-41, 0c874b9) | `reconcile_create_revive_purges_deleted_row_of_the_fold` (red: raw UNIQUE 2067) |
| p4-data-v2-defects-6 | fixed | (a) the revive takes the gone row that holds the plain fold, else the lowest id; (b) as spec-4; (c) a row whose stored fold is the new name's fold but whose name folds otherwise (a twin suffix such as `x#5`) moves to its next free suffix and keeps its mark (`move_fold_holder`, DA-41) | `reconcile_create_revives_the_gone_row_that_holds_the_fold` (a; red: raw UNIQUE), `reconcile_create_revive_purges_deleted_row_of_the_fold` (b), `reconcile_create_name_of_a_twin_suffix` (c; red: `Duplicate`) |
| p4-data-v2-defects-3 | fixed | `rename_console_category`: a gone row of the new name moves to a suffixed fold and keeps its mark and clock; a `deleted` row of the name (10 s Undo) still refuses (DA-41). `settle_twins` runs after reconcile, purge, rename and merge: a twin whose plain fold no row holds takes it back and loses `twin-name`; a suffixed live row with no mark (a gone twin back in Lutris) is marked `twin-name` (DA-42). Reviving the gone row as a merge is the other way; contract note 12 asks the lead | `reconcile_rename_onto_a_gone_name` (Lutris-backed and pending; red: `Duplicate`), `reconcile_twin_mark_cleared_when_the_other_twin_goes` (reconcile delete, purge, console rename, merge; red: `bar#2` and `twin-name` after the delete). `reconcile_links_twin_by_name` now expects `twin-name` for the twin back next to X (it read `""`, which left a suffixed twin unmarked) |
| p4-data-v2-defects-5 | fixed | `set_category_lutris` refuses, writing nothing, when a live row (not gone, not deleted) holds the id with the same exact text: `Error::Invalid("Lutris category <l> is held by category <id>")`. A holder with another text or a gone one is released as before (DA-35, DA-44). The pga side (lco-core's step 2 adopts a fold match) is the lutris row's: contract note 13 | `reconcile_set_lutris_refuses_a_live_twin_holder` (red: the twin marked gone); `reconcile_set_lutris_releases_stale_holder` still green; `reconcile_random_loads_keep_invariants` accepts the refusal and checks that nothing was written |
| p4-data-v2-spec-5 | fixed | Options are compared by fold: new `organize::removed_options(old, new)`; `set_custom_field_options` clears only the values of removed options (found by fold) and rewrites the values of a respelled option to the new spelling; its Undo gives the old spelling back; `custom_option_users` counts by fold (DA-43, 9b4998e) | `custom_option_respelled_keeps_values` (enum and multi_enum, a respelling with a removal, a value stored in another spelling; red: `custom_option_users("RPG")` 0, and the values cleared) |
| p4-data-v2-defects-2 | fixed (same as spec-5) | as spec-5 | as spec-5 |
| p4-data-v2-spec-7 | fixed | The line below | reading only (12.5) |
| also found: the merge broke lco-ui `ui_cats_restore_state_db_choice` | fixed | `cats restore` matched `Error::Invalid(..)` with "needs" for an older state.db; on this branch `open_no_migrate` returns `Error::NeedsOwner` (DA-3, same text). One match arm added in `crates/lco-ui/src/cli_cats.rs` (the lutris row's file; touched because the data change breaks it and the merge must pass; 2a11150) | `ui_cats_restore_state_db_choice`: failed in the first workspace run after the merge, passes now |

**12.5, set_lutris_baseline.** `set_lutris_baseline` read at 481839e (`crates/lco-state/src/store.rs`, unchanged
since 7026c43): no Steam exception (12.5, R2-1); it skips only a game whose `play_external` row has another
source than `lutris`, and the write-only-on-change rule of 4.2 item 7 is pinned by
`baseline_bumps_the_play_epoch_only_when_it_changes`.

**Shown red.** Every new test was written first and run on the unfixed code (logs in
`~/Dev/sandbox/lco-p4/p4-data-fix2/red/`). Then each of the 20 hunks of the fixes was reverted alone and
its test went red, every one (`~/Dev/sandbox/lco-p4/p4-data-fix2/mut/run_mut.py`, `summary.txt` and one log
per mutant `M01` to `M20`). Not caught by a test of its own: the `dup_fold` mapping of the revive `UPDATE` (with
`move_fold_holder` before it, no constraint error is left to map; kept as a guard). The real-Lutris script was shown
red twice (above; logs `red/it-rename-red-whole-name.log`, `red/it-rename-red-old-guard.log`).

**Suite (2026-11-24).** Logs in `~/Dev/sandbox/lco-p4/p4-data-fix2/suite/`.

| Command | Result |
|---|---|
| `cargo test -p lco-state -p lco-base -j 3` (on e7df8e1) | ok: 198 passed (lco-base 34; lco-state unit 66, `applock` 1, `epoch` 5, `home` 3, `reconcile` 44, `state` 31, `stores` 14) |
| `cargo clippy -p lco-state --all-targets -- -D warnings` | clean (also `-p lco-ui`, for 2a11150) |
| `cargo test --workspace -j 3 --no-fail-fast` (on 2a11150) | ok: 1628 passed, 0 failed, 21 ignored (the 15 of before plus lco-core tests the lutris merge brought, which say to run `readback.sh` or `run.sh`). The first run, on e7df8e1, had 1 failure: `ui_cats_restore_state_db_choice` (fixed in 2a11150) |
| `tests/integration-core/run.sh identity_real` (both parts) | PASS `it_identity_real_lutris`, PASS `it_identity_real_lutris_rename` |
| `tests/lint/api_sigs.sh` on a settled copy of the regenerated `api-data.md` | PASS |
| `tests/integration-core/run.sh` (the whole `core-integration` step, hidden, on 481839e) | ALL GREEN: db, identity (`identity_with_real_lutris_operations`), helper, cats_restore, identity_real (both parts), cold, gui, stubborn, f5_cold, f5_gui |
| `make check-partial MERGE=data` | not run: another worktree's gate held the shared lock (`.git/lco-gate.lock`) at 06:49 and still at the end. Its `lint-partial` scripts were run one by one: `api_sigs`, `docs_phase4`, `no_sleep`, `state_open_callers`, `no_discover_in_tests`, `partial_steps` pass; `no_sql_format` and `one_witness` fail on the two allow lines of contract note 1 (step 2); `no_ignore`, `ui_no_db` and `write_sites` fail on lutris row files (`fixture_db.rs`, `cli_cats.rs`, `cats_op.rs`) with the same 6, 5 and 5 hits on a copy of `phase4-lutris` itself, so not from this row |
| `cargo fmt --all -- --check`, `scripts/check-docs.py --strict`, `scripts/check-secrets.py` | ok |
| User data | `find` listings of the four lutris-console folders before (`user-data-start.txt`) and after (`user-data-end.txt`) are equal (94 entries); `~/.local/share/lutris/pga.db` 135168 bytes, mtime 1795467432, unchanged; `~/.config/lutris` does not exist (scratch `~/Dev/sandbox/lco-p4/p4-data-fix2/`) |

## Decisions (verification 2)

| id | decision | spec |
|---|---|---|
| DA-39 | Identity rule 1, second pass: an active identity at the same id claims a row by config suffix unless another unclaimed row of the scan has both the identity's fingerprint and that suffix (games made in one second, after shifted ids). A row with the old fingerprint and another suffix (a new install with the renamed game's old slug) does not block it | 4.7, D53 |
| DA-40 | The fold re-run marks a later category twin `twin-name` only when its `attention` is empty; `gone-in-lutris`, `deleted` and `maybe-renamed` stay (a gone row keeps no tab and its clock, a deleted row is still purged) | 4.2, 4.5 |
| DA-41 | Create and rename ignore gone rows in the name check (4.3). Create purges a `deleted` row of the fold first on both paths, then revives the gone row of the name that holds the plain fold (else the lowest id). Any other row that holds the fold being written (a gone row of the name, or a twin whose suffix is the new name) moves to its next free suffix (`<fold>#<lutris id>` or `<fold> (<id>)`, then `-2`, ...) and keeps its mark. A rename onto a `deleted` row's name (its 10 s Undo) is refused (`Duplicate`). New `CategoryCreated::RevivedAfterPurge` | 4.3, D19 |
| DA-42 | After reconcile, purge, rename and merge (`settle_twins`): a live row whose stored fold is not its name's fold takes the plain fold back when no row holds it (losing `twin-name`; `maybe-renamed` stays), else, with no mark, it is marked `twin-name`; a `twin-name` row with its plain fold loses the mark | 4.5 |
| DA-43 | Custom field options are compared by fold (`removed_options`). A respelling keeps the values and rewrites them to the new spelling; only values of removed options are cleared (matched by fold); the Undo restores options, spelling and values; `custom_option_users` counts by fold | 6.12, D19 |
| DA-44 | `set_category_lutris` refuses when a live registry row holds the id with the same exact text (a fold twin's own pga row), with `Error::Invalid` and no write. Other holders (another text, or gone) are released as DA-35 says. `undo_category_delete` and `merge_console_category` keep releasing any holder | 4.3, 4.5 |

## Contract notes (verification 2, exact text for the lead)

11. Spec 4.7, rule 1: replace "same id AND (same fingerprint OR same detail)" with "same id AND (same fingerprint,
    OR the same config suffix when no other row of the scan has both this identity's fingerprint and that suffix:
    games made in one second share the suffix; data DA-39)". Decision for the lead: the spec's rule has no guard; the
    code keeps the same-second guard because without it `shifted_ids_keep_every_key` and the swap tests fail.
12. Spec 4.3, Create row, after "its Undo is cancelled": add "This holds on both paths: a deleted row of the fold is
    purged before a gone row is revived. Of two gone rows of the name, the one whose `name_fold` is the plain fold is
    revived. Any other row that holds the fold (a twin whose suffix equals the new name, e.g. `x#5`) moves to its next
    free suffix and keeps its mark (data DA-41)." Rename row, after "If the only fold match is the category itself,
    it is a plain rename.": add "Rows marked `gone-in-lutris` are ignored as in Create: such a row of the new name
    moves to a suffixed fold, keeps its mark and is deleted on its own clock; a `deleted` row of the name (10 s
    Undo) refuses the rename (data DA-41)." Question: the other way is to merge the gone row into the renamed one
    (its rules then match again); the code does not, because nothing the user did names the gone row.
13. Spec 4.3, Add game to category, step 2, after "adopt that id **and its exact text**": add "unless another
    registry row that is not `gone-in-lutris` already holds that id with that exact text (a fold twin's own
    category, 4.5: twins are never merged); then go on as if nothing matched (`INSERT INTO categories(name)` with the
    display name). `StateDb::set_category_lutris` refuses such an id (data DA-44)." This is `lco_core::categories`
    (lutris row).
14. Spec 4.5, after the twin row (with contract note 9): add "A twin whose plain fold no row holds any more (the other
    twin was deleted, purged, merged or renamed) takes it back and loses `twin-name`; a suffixed row back from
    `gone-in-lutris` is marked `twin-name` again (data DA-42)." Spec 4.2, the re-run's step (3): after "gets the
    Lutris-id suffix" add "and, when it has no other mark, `attention = 'twin-name'` (a `gone-in-lutris`, `deleted`
    or `maybe-renamed` row keeps its mark; data DA-40)".
15. Spec 6.12, options: add "Options are compared by fold (D19): changing only the case or form of an option is a
    respelling, not a removal; the values follow the new spelling and the window '<option> is used' asks only for
    options whose fold is gone (`organize::removed_options`; data DA-43)."
16. Spec 12.1, lutris row, files: add "`tests/integration-core/identity_real_lutris.py` has a `rename` op and
    `identity-real-lutris.sh` a `part_rename`, written by the data agent at the data merge (R3-2; data verification
    2)". `crates/lco-ui/src/cli_cats.rs` (lutris) got one match arm for `lco_state::Error::NeedsOwner` (2a11150).

## For the final round (verification 2)

* `it_identity_real_lutris_rename` runs Lutris's own functions (`rename_config`, `Game.save`) the way the Configure
  window's `on_save` does, not the GTK window itself. Live check: in the live round, change the identifier of the
  throwaway game in Lutris's Configure window, start the console, and check the game kept its tags and status.

## Open items (after verification 2)

* None of the findings is left open. The lead decides contract notes 11 to 16; note 13 needs a change in
  `lco_core::categories` (lutris row) so that a twin's pga category is never adopted by the fold.
* Not verified: anything on a real desktop or with the user's files.

# Verification 3 (label p4-data-fix3, 2026-11-24): Undo ids of statuses and fields, respelled options in rules, `Plan.wrote`

Three findings of verification 3 on the data row; all were real and all are fixed. Commits on `phase4-data`:
d35c364 (`Plan.wrote`), 7489eb5 (status and field Undo, rules follow a respelled option), 51b8292 (the same-id
case of the new tests made sharper), 9c86ed1 (`api-data.md` regenerated), and the commit that adds this section.
No branch was merged.

| id | outcome | what changed | test |
|---|---|---|---|
| p4-data-v3-spec-1 | fixed | `undo_delete_status` and `undo_delete_custom_field` refuse only on a taken key or label fold, no longer on a taken id. They insert with the old id when it is free, else SQLite gives a new one, and the games' `game_state` rows, the values and the members point at the id used. Both now return `Result<i64>`, the id (as the preset and playlist Undo of DA-19). Rules name statuses and fields by key (D46), so a new id breaks no rule; lco-rules reads the field id from the registry, which the ui rebuilds after a field Undo (5.3). The module comment, the two doc comments and the Undo bullet of `api-data.md` say which id comes back (DA-45). AUTOINCREMENT on `completion_status` and `custom_field_def` is the other way; it needs a table rebuild in a new migration, so contract note 17 leaves it to the lead | `state_status_undo_after_id_reused`, `custom_field_undo_after_id_reused` (`tests/stores.rs`): delete the newest one, make another that takes its id, Undo: back under a new id with its games, values and members, the other one untouched; a free id comes back the same even when a newer row holds the highest id; a taken label or key refuses and writes nothing. Red: M01 and M05 (the old `id=?1 OR ...` check: `Err(Name { kind: Status / Field, error: Duplicate })`, the finding's own failure), M02 to M04 and M06 to M09 below |
| p4-data-v3-spec-2 | fixed | `set_custom_field_options` rewrites, in the same transaction, every stored rule (saved filters, smart playlists, badge rules) whose `custom.<key>` value is a respelled option of that field: the value takes the new spelling, in a single value or a list, at any depth. Its Undo maps them back. Only options in both lists with another spelling are mapped; a removed option stays in the rule (6.12 asks before a removal), an option that was not respelled is left even when a rule spells it otherwise, a rule that does not parse is left byte for byte. `RuleIdMap` has a new field `options` (field key to option fold to spelling) and `rewrite_rule` handles `custom.<key>`; `OptionsUndo.rules` counts the rewritten rules (DA-46). Contract note 18 extends note 15 | `custom_option_respelled_rewrites_rules` (`tests/stores.rs`: an enum and a multi_enum field, a preset, a playlist with `has`, `has_all` inside `none`, a badge rule with `in`, another field's rule with the same text, a damaged rule; Undo back), `respelled_options_are_rewritten_in_their_field_only` (`names.rs` unit). Red: M10 to M15 |
| p4-data-v3-spec-3 | fixed | `identity::Plan` has `wrote: bool`, set by `plan()` (so `scan` and `scan_plan` both return it): true when the plan mints, retires or rebinds a key, makes an identity `missing`, or makes a `missing` identity active again at its own id (a `Touch` that `plan()` marks itself); false for a `Touch` of an active identity, a first `Miss` and `Uninstalled`, and when `skipped`. These are the changes to the columns `t_game` copies from `game_identity` (`state`, `source_id`, `cats_stale`, a new `game_key`; read on `phase4-rules`, `crates/lco-rules/src/conn.rs`, `PGA_STEPS`). `Plan` and `scan` are now in `api-data.md` with a rule for the caller (DA-47). Contract note 19 gives the 5.4 text; the bump itself is `lco-library`'s (ui), see Open items | `scan_wrote_only_when_a_row_t_game_reads_changes` (a fresh scan, the same scan again, an uninstall mark, a moved id, a first and a second miss, a missing game back, an id reuse, a skipped scan), `every_op_kind_says_whether_it_writes_a_t_game_row` (`identity.rs` unit: each variant, since a Retire never comes alone in a real plan). Red: M16 to M23 |

**Shown red.** The new store tests do not compile at f6ec3af (the Undo functions returned `()` and `OptionsUndo` had
no `rules`), so each hunk of the fixes was reverted alone and its test run
(`~/Dev/sandbox/lco-p4/p4-data-fix3/mut/run_mut.py`, one log per mutant, `run-all.log`): 23 of 23 red.
M01 status Undo refuses on a taken id again; M02 always inserts the old id (UNIQUE); M03 always takes a new id (got
11, wanted 9); M04 links the games to the old id; M05 to M09 the same five for fields (values and members apart);
M10 the options write leaves the rules; M11 the Undo leaves them; M12 every option mapped, respelled or not (a rule
with `tense` rewritten); M13 a value already in the new spelling counted as changed; M14 `is_empty` ignores the
option maps; M15 `rewrite_node` ignores `custom.*`; M16 `wrote` ignores the ops; M17 a missing game back is not
counted; M18 to M20 a Retire, Rebind or Mint not counted; M21 to M23 every Miss, a Touch or an Uninstalled
counted. M03 and M07 first survived (the deleted row had the highest id, so a new id was the same number): the
test now makes a newer row first (51b8292) and the re-run is red. The verifier's probe log
(`~/Dev/sandbox/lco-p4/p4-data-v3-spec/probe/e1-e2.log`) is the same failure on f6ec3af.

**Suite (2026-11-24).** Logs in `~/Dev/sandbox/lco-p4/p4-data-fix3/suite/`.

| Command | Result |
|---|---|
| `cargo test -p lco-state -p lco-base -j 3` (on 9c86ed1) | ok: 204 passed (lco-base 34; lco-state unit 69, `applock` 1, `epoch` 5, `home` 3, `reconcile` 44, `state` 31, `stores` 17) |
| `cargo clippy -p lco-state --all-targets -- -D warnings` | clean |
| `cargo fmt --all -- --check` | ok |
| `cargo test --workspace -j 3 --no-fail-fast` (on 9c86ed1) | ok: 1634 passed (1628 of verification 2 plus the 6 new tests), 0 failed, 21 ignored (as many as in verification 2); callers still build |
| `tests/lint/api_sigs.sh` on a settled copy of the regenerated `api-data.md` | PASS |
| `scripts/check-docs.py --strict`, `scripts/check-secrets.py`, `tests/lint/docs_phase4.py`, `no_sleep.sh`, `state_open_callers.sh` | ok |
| `tests/lint/no_sql_format.sh`, `tests/lint/one_witness.sh` | fail on the same lines as at f6ec3af (`tests/epoch.rs` and the stale allow line of contract note 1); nothing of this fix |
| User data | the `find` listings of the four lutris-console folders before and after (`user-data-start.txt`, `user-data-end.txt`) are equal; `~/.local/share/lutris/pga.db` 135168 bytes, mtime 1795467432, unchanged; `~/.config/lutris` does not exist (scratch `~/Dev/sandbox/lco-p4/p4-data-fix3/`) |

## Decisions (verification 3)

| id | decision | spec |
|---|---|---|
| DA-45 | The Undo of a status or custom field delete puts it back under its old id when that is free, else under a new id (SQLite's next), and returns the id; the games' statuses, the values and the members follow that id. It is refused only when the key or the label's fold is taken. Tags and categories keep their always-same id (`AUTOINCREMENT`, D78) | 6.9, 6.12, D35, D46, D78 |
| DA-46 | A respelled option (DA-43) is rewritten in the stored rules too: a value of `custom.<key>` whose fold is an option of both lists with another spelling takes the new spelling (`RuleIdMap.options`); the Undo maps back. Removed options and options not respelled are not touched; `OptionsUndo.rules` is the count | 6.12, 4.2 (RL-4), D19 |
| DA-47 | `Plan.wrote` is true for `Mint`, `Retire`, `Rebind`, a `Miss` with `now_missing`, and a `Touch` of an identity that was not active; else false (also when `skipped`). It is a field set by `plan()`, not a function of `ops`, because a `Touch` does not say whether the identity was active | 5.4 |

## Contract notes (verification 3, exact text for the lead)

17. Spec 6.9, Manage tags and statuses: replace "The 10 s Undo restores the status, its id and the games' links
    (D35, D78)" with "The 10 s Undo restores the status and the games' links (D35, D78), under its id when that is
    still free (`completion_status.id` has no `AUTOINCREMENT`: a status made after the delete may hold it, and then
    the status gets a new id; rules hold the key, D46; data DA-45)". Spec 6.12, Later edits, Delete: after "Undo
    restores the definition and its values, D78" add "(under its id when still free, else a new one: rules name a
    field by key; data DA-45)". Question for the lead: the other way is `AUTOINCREMENT` on `completion_status` and
    `custom_field_def`, which needs a table rebuild in a new migration; the data row did not do it.
18. Spec 6.12, options (extends note 15): add "The stored rules (saved filters, smart playlists, badge rules) whose
    `custom.<key>` value is a respelled option take the new spelling in the same transaction, and its Undo gives the
    old one back, as 4.2 (RL-4) does for a tag or status merge, because lco-rules compares enum values exactly. A
    rule that names a removed option is left as it is (data DA-46)." Question for the lead: the other way is that
    lco-rules compares custom enum values by fold (rules row); the data row rewrote the rules because that needs no
    change in another row.
19. Spec 5.4, "What each table is keyed on": replace "(a key minted, retired or re-linked; the scan returns
    `wrote: bool`)" with "(a key minted, retired or re-linked, an identity made `missing`, or a `missing` one active
    again at its id; the scan returns it as `Plan.wrote`, `lco_state::identity::Plan`, also from `scan_plan`; data
    DA-47)".

## For the final round (verification 3)

* Nothing new: the three fixes are in `lco-state` and are covered by unit and store tests; no part needs a real
  desktop, pad or Lutris window.

## Open items (after verification 3)

* ui (`lco-library`): bump `identity_gen` when `Plan.wrote` is true, after the whole plan is applied, and write
  `rules_identity_epoch_bumps_on_wrote`'s other half (RU-11 on `phase4-rules`). The library-source scan of lco-ext
  (`crates/lco-ext/src/host.rs`, `scan_plan` then `apply_ops` in slices) gets the same flag from `scan_plan`.
  Not verified here: `clear_cats_stale` (called by lco-ui's clean-up, `crates/lco-ui/src/identity.rs`) changes
  `cats_stale`, which `t_game` copies, outside a scan; when it writes nothing to pga.db (the many-stale path) the
  pga stamp does not move either. The ui should bump `identity_gen` after it too, or the lead says otherwise.
* ui: `undo_delete_status` and `undo_delete_custom_field` now return the id (`Result<i64>`); a caller that kept the
  old id (a selected row, the registry) uses the returned one and rebuilds the registry after a field Undo.
* The lead decides contract notes 17 to 19.
* Not verified: anything on a real desktop or with the user's files.

## Verification 3, resumed run (p4-data-fix3, 2026-11-24)

The first fixer of this round was stopped after 7fdcf1e, before it reported. This run checked each finding against
d35c364..7fdcf1e and found nothing left to change in the code:

* p4-data-v3-spec-1: both Undo functions refuse only on a taken key or label fold and insert with the old id only
  when it is free; `game_state`, `custom_field_val` and `custom_field_multi` are the only tables that hold these
  ids (0002, 0004, 0005), and all three follow the id used.
* p4-data-v3-spec-2: `rewrite_stored_rules` covers `filter_preset.rules`, `playlist.rules` and `badge_def.rule`;
  lco-rules names a custom field `custom.<key>` (`phase4-rules`, `crates/lco-rules/src/registry.rs`), the prefix
  `rewrite_node` matches.
* p4-data-v3-spec-3: `t_game` reads `game_key`, `source`, `source_id`, `state` and `cats_stale` of
  `game_identity` (spec 5.4); every op that changes one of them inside a scan sets `wrote`. `cats_stale` is also
  written by `clear_cats_stale` outside a scan; that hand-off stays under Open items above.
* No other branch (`phase4`, `phase4-ui`, `phase4-ext`, `phase4-rules`, `phase4-lutris`) calls
  `undo_delete_status` or `undo_delete_custom_field` or builds `identity::Plan`, `RuleIdMap` or `OptionsUndo` by
  hand, so the new return types and fields break no caller there.
* Shown red again: mutants M01, M05, M10, M11, M16 and M22 of `mut/run_mut.py` (the finding's own failure for
  each kind, the rules in both directions, and both sides of `wrote`); log `resume/mut-sample.txt`.

Suite on 7fdcf1e (logs in `~/Dev/sandbox/lco-p4/p4-data-fix3/resume/`): `cargo test -p lco-state -p lco-base -j 3`
204 passed; `cargo clippy -p lco-state --all-targets -- -D warnings` clean; `cargo fmt --all -- --check` ok;
`cargo test --workspace -j 3 --no-fail-fast` 1634 passed, 0 failed, 21 ignored. `api-data.md` is byte for byte
what `gen_api.py` makes from the code, and `tests/lint/api_sigs.sh` passes on a copy with the settled line.
`check-docs.py --strict`, `check-secrets.py`, `docs_phase4.py`, `no_sleep.sh` and `state_open_callers.sh` pass;
`no_sql_format.sh` and `one_witness.sh` fail with the same output as the first run (`tests/epoch.rs` and the stale
allow line of contract note 1; neither file changed since f6ec3af). User data, `pga.db` (135168 bytes, mtime
1795467432) and the absent `~/.config/lutris` are unchanged. Not verified: anything on a real desktop or with the
user's files.
