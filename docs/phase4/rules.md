> Historical: describes the old Hub host and themes deleted 2026-12-19; copy in ~/Documents/Foyer-shelved-themes-reference

# Phase 4 row "rules", step 1: the rule language core (M1)

Spec sections 5.1 to 5.6 (and the parts of 5.4 that build and run a list query), D30, D44, D46, D60, D63,
D64, D71, D76, D77, r28-RQ-2, r28-RQ-3. Branch `phase4-rules` (worktree `.worktrees/p4-rules`), cut from
`phase4-base` at f84c4ce (so `lco-base` has the real `fold` and `natural_cmp`); commits `p4 rules: ...`.
Label p4-rules-s1, 2026-11-24. No GUI ran and no Lutris code ran: every test is a Rust test on temporary
databases in a `tempfile` directory (under the system temp directory, a few hundred KB each, removed at the
end of each test).

**Result:** a new crate `crates/lco-rules` (workspace member, `lco-rules` in `[workspace.dependencies]`):
the JSON form, the types and operators, the field registry, the validator with its caps, the compiler to
fixed SQL templates with every value bound, the query connection with the temp tables and the lazily built
`t_play` and field tables, the list predicate, the Hidden view and the 250 ms budget. 73 tests in the
crate (59 spec ids and 14 module unit tests), all pass (about 6 s in a debug build). `lco-core`'s `search.rs` and `sort.rs` are not touched in
this step (step 2).

## Research first (what exists, what was reused)

| What | Found | Used |
|---|---|---|
| `lco-base` (base row, merged into this branch by being its base) | `fold` (D44), `natural_cmp`, `masked_for_steam`, `play_total_unknown`, `fields.rs` (`ExtFieldDecl`, `SourcePriority`, `ExtFieldSource`, `CustomFieldDef`, `CustomKind`) | all; `fold` and `natural_cmp` are the bodies of the SQL function `fold` and the collation `LCO_NAT`; `masked_for_steam` is the SQL function `lco_masked_for_steam` that builds `t_play`, so `t_play` and the Rust rule cannot disagree |
| `lco-state` (phase 3) | `db::attach_pga` (read-only `mode=ro` attach), `db::MIGRATIONS` and `db::LATEST`, `StateDb::open_no_migrate`, `StateDb::set_lutris_baseline` (h3's real play baseline) | `attach_pga` in `QueryConn::open`; the test fixture runs the real migration texts 0001 to 0005 with plain `rusqlite` and h3's real baseline (RU-12) |
| A local time zone library | `chrono` 0.4.45 is in the lock, but it has no zone database without `chrono-tz` (not in the lock), so a named daylight-saving zone cannot be tested. `jiff` 0.2.18 (Unlicense OR MIT, in the local cargo cache, current 0.2 line) reads the system zoneinfo with `std`, `tz-system` and `tzdb-zoneinfo` only (no bundled database, no network) | `jiff = "=0.2.18"`, default features off (RU-13) |
| An `ArcSwap` cell for `RegistryHandle` | `arc-swap` 1.9.5 is in the local cache, not in the lock | no: `std::sync::RwLock<Arc<Registry>>` (RU-1) |
| Random trees for `rules_compile_params_only` and `rules_reference_model` | `fastrand` 2.5.0 is already in the lock (through `tempfile`) | yes, as a dev-dependency pinned `=2.5.0`, fixed seeds |
| SQLite pieces | `rusqlite` 0.43 (workspace): `functions`, `collation`, `hooks` (progress handler) features; SQLite's `json_valid`, `json_each`, window functions | yes |

## What was built (by spec section)

* **5.1, the JSON form** (`compile.rs`): a group is an object with exactly one of `all`, `any`, `none`
  holding a list and no `field` or `op`; a leaf has a string `field` and a string `op` and no group key;
  anything else is a bad node (NULL with a warning); unknown keys are kept and ignored; `v` missing or 1 is
  this version, any other `v` is `RuleState::Newer` (read as far as understood, `can_save()` false).
* **5.2, types, operators and stored forms** (`types.rs`, `value.rs`, `dates.rs`): `FieldType` (8 types)
  with the operator table of 5.2 (`default_ops`); `Op` (17 operators, JSON names); dates as half-open local
  ranges `[S, E)` for `YYYY`, `YYYY-MM`, `YYYY-MM-DD` (`Zone::period`), `age_*` bounds at the local midnight
  `n` calendar days before today (`Zone::midnight_days_before`), a timestamp field as `[t, t+1)` with the
  simplified forms; `parse_number_text` (a typed `,` is the decimal mark, nothing else), `number_json`;
  `best_value`, the Rust twin of `t_field_best` for the Details page.
* **5.3, the field registry** (`registry.rs`): `FieldDef` as the spec writes it, `Source` (`Column`,
  `Func` with the `?ID` place for the one bound id, `FieldValue`, `Custom`, `Members`), `Registry::build`,
  `get`, `fields` (namespace, then label in `natural_cmp` order, then id; custom fields in `custom_field_def.sort`
  order since verification 2, RU-39), `skipped`, `generation`,
  `RegistryHandle::{new, current, publish}`. The phase 4 core, state, play and lutris fields with
  `known_empty` only on `state.tag` and `lutris.category` and `stale_gate` on `lutris.category` and
  `lutris.uncategorized` (D77); custom fields from `CustomFieldDef`; extension fields only in their own
  namespace `x.<ext id>.<name>`, kind mapped to a type, `list` skipped when it claims filterable or
  groupable and left out otherwise (D76).
* **5.4, compilation** (`compile.rs`): `compile(rule, &Registry, &CompileCtx) -> Compiled` never fails
  and never panics; the SQL text is made only of fixed templates and `?N`; field ids are looked up, never
  placed; tag and category values are ids checked against `Ids` (D46), a status key is bound as its id;
  `Needs {play, field}` says which lazy tables the rule reads; `day_key` is the local day for a rule with
  an `age_*` leaf (result-cache key).
* **5.4, the query connection** (`conn.rs`): `QueryConn::open` (state.db read-only, pga.db attached
  read-only, the functions `fold`, `lco_date_start`, `lco_date_end`, `lco_masked_for_steam` and the
  collation `LCO_NAT`), the temp tables `t_game`, `t_link` (a de-duplicated set), `t_hidden`, `t_fav`,
  `t_cat_reserved` (`favorite`, `all`), `visible`, `search`, the view `v_game` with `cats_stale`;
  `refresh(identity_gen)` copies the pga facts in one read transaction with the stamp read before and after
  (D63) and one more copy when it moved; `t_game_gen` moves only when the sorted `(game_key, runner,
  store)` changed (r28-RQ-2); `ensure(needs, ..)` builds `t_play` on (play epoch, `t_game_gen`) and
  `t_source_prio`, `t_set_field`, `t_field_best`, `t_field_member` on (field epoch, `ext_prio_gen`,
  `t_game_gen`, set fields, priorities), each in one transaction (D60, D71); `run` (the list predicate,
  the rule, `LCO_NAT` name order, `limit_n` or 5000 plus one row to set `more`), `run_hidden`,
  `steam_without_playtime`, `set_search`, `clear_search`, `set_visible`.
* **5.4 / 5.7, the one list predicate** `list_predicate(show_hidden, search_active)`: `g.installed = 1`
  (R3-1), `g.cats_stale = 0`, not hidden unless shown, the search keys when a search is active; and
  `HIDDEN_VIEW_PREDICATE` (installed, and hidden or stale).
* **5.5, three-valued logic**: no `COALESCE` anywhere; `none` is `NOT (a OR b)`; empty `all` and `none`
  are 1, empty `any` 0; `known_empty` sets answer `is_null` with 0; custom `multi_enum` and metadata sets
  are wrapped `CASE WHEN <known> THEN <test> END`; the stale gate wraps every leaf on a gated field in
  `CASE WHEN v.cats_stale = 1 THEN NULL ELSE .. END` and `is_null` on it asks "unknown because stale";
  `t_play` masks a Steam game without a `steam` row (D76, `lco_base::masked_for_steam`), a console session
  count of 0 is unknown, `played` is 0 only for a known 0 with no start; `text::steam_hint(n)` is the
  hint text.
* **5.6, caps and bad input**: depth 6 (root is 1), 64 nodes (root counted), 200 values in one list,
  400 in all lists, 200 characters, 32 KiB: over any of them, not JSON, or a root that is not a group is
  `RuleState::Damaged` and the constant `NULL`; a missing field or id, a bad operator, a wrong value shape,
  a reversed `between` or bad `age_*` days make that node alone NULL with a `NodeDiag` (path, kind, message
  of `text.rs`); no node is ever dropped; the query budget is 250 ms on an injected `Clock`.

## Test ids

All in `crates/lco-rules`, run by `cargo test -p lco-rules` (the `check` step of the gate). "Shown red"
names the change of the code that made the test fail; each change was applied alone, the whole crate's
tests were run, and the file was put back (script and results:
`~/Dev/sandbox/lco-p4/p4-rules-s1/mutate.py`, `mutations.json`, `mutations.log`). The other
tests a change also failed are in `mutations.json`.

| Id | Module | Status | Shown red by (the change made for this test first) |
|---|---|---|---|
| `rules_ext_field_rule_field_and_skips` | `registry::tests` | ok | extension namespace not checked |
| `rules_age_bounds` | `tests::bad_input` | ok | fractional `age_*` days accepted; 36501 days accepted |
| `rules_bad_op` | `tests::bad_input` | ok | operator not checked against the type; a failed node as 0 instead of NULL |
| `rules_bad_value` | `tests::bad_input` | ok | empty list accepted |
| `rules_between_reversed` | `tests::bad_input` | ok | reversed number `between` accepted; reversed date `between` accepted |
| `rules_compile_params_only` | `tests::bad_input` | ok | a text value written into the SQL instead of bound; `none` as `NOT COALESCE(.., 0)`; `ne` on a number wrapped in `COALESCE(x, 0)`; `lt` on a number wrapped in `COALESCE(x, 0)`; and 3 more |
| `rules_damaged_json` | `tests::bad_input` | ok | a root that is not a group accepted |
| `rules_injection` | `tests::bad_input` | ok | a text value written into the SQL instead of bound; `contains` without `fold` |
| `rules_missing_field` | `tests::bad_input` | ok | every tag id exists; every category id exists; `deleted` and `gone-in-lutris` categories usable; a failed node as 0 instead of NULL; and 1 more |
| `rules_newer_version` | `tests::bad_input` | ok | `v` 2 read as version 1 |
| `rules_overcap_is_damaged` | `tests::bad_input` | ok | depth cap 7; node cap 65; list cap 201; all-lists cap 401; and 3 more |
| `rules_validate_caps` | `tests::bad_input` | ok | depth cap 7; node cap 65; list cap 201; all-lists cap 401; and 3 more |
| `rules_age_boundary_dst` | `tests::dates_play` | ok | `age_gt` on a timestamp with `<=`; `age_lt` with `>` instead of `>=`; day starts in UTC; `age_*` bound as `86400 * n` seconds; and 1 more |
| `rules_age_day_bucket` | `tests::dates_play` | ok | no `day_key` for `age_*` rules; `Needs.play` never set; day starts in UTC |
| `rules_build_abort_keeps_old_table` | `tests::dates_play` | ok | the `t_play` build committed after each statement; `Needs.play` never set; 0 sessions known; `played` NULL instead of 0; and 1 more |
| `rules_dates_local_zone` | `tests::dates_play` | ok | timestamp `eq` with `> S` instead of `>= S`; text date `eq` with `E < pe` instead of `<=`; day starts in UTC; `age_lt` with `>` instead of `>=`; and 1 more |
| `rules_lazy_build_only_when_needed` | `tests::dates_play` | ok | `Needs.play` never set; `t_play` built on every `ensure`; the `t_play` key not stored; `ensure` builds `t_play` for every rule |
| `rules_play_after_new_game` | `tests::dates_play` | ok | `t_play` key without `t_game_gen`; `played` NULL instead of 0; `Needs.play` never set |
| `rules_play_epoch_not_bumped_by_tag` | `tests::dates_play` | ok | `t_play` built on every `ensure`; `t_play` keyed on `PRAGMA data_version` instead of the play epoch; `Needs.play` never set; the `t_play` key not stored; and 1 more |
| `rules_play_gen_stable_on_flag_write` | `tests::dates_play` | ok, partial: the 30 ms answer is the bench case of step 2 | `t_game_gen` bumped on every copy; `t_play` built on every `ensure`; `Needs.play` never set; the `t_play` key not stored; and 1 more |
| `rules_play_lutris_time_once` | `tests::dates_play` | ok | the Lutris total counted twice |
| `rules_play_rebuild_waits` | `tests::dates_play` | ok | the `t_play` key not stored; `Needs.play` never set; `t_play` built on every `ensure`; `played` NULL instead of 0 |
| `rules_play_recipes` | `tests::dates_play` | ok | `lco_masked_for_steam` always false; `played` NULL instead of 0; `none` as `NOT COALESCE(.., 0)`; `lt` on a number wrapped in `COALESCE(x, 0)`; and 2 more |
| `rules_play_runner_change_remasks` | `tests::dates_play` | ok | `t_game_gen` hash without the runner; `t_play` key without `t_game_gen`; `is_null` on a scalar always false; `Needs.play` never set; and 1 more |
| `rules_play_sessions_unknown` | `tests::dates_play` | ok, partial: the group-by half is step 2 | 0 sessions known; `lt` on a number wrapped in `COALESCE(x, 0)`; `is_null` on a scalar always false; `Needs.play` never set |
| `rules_play_steam_masked` | `tests::dates_play` | ok | `lco_masked_for_steam` always false; `played` NULL instead of 0; the Lutris total counted twice |
| `rules_play_steam_note_count` | `tests::dates_play` | ok | `lco_masked_for_steam` always false; hint N counts `store = steam` only; a hint text for N = 0 |
| `rules_play_steam_uninstalled` | `tests::dates_play` | ok | `t_game` copies installed games only; hint N counts installed games only; `lt` on a number wrapped in `COALESCE(x, 0)`; `lco_masked_for_steam` always false; and 2 more |
| `rules_reference_model` | `tests::reference` | ok | `ne` on a number wrapped in `COALESCE(x, 0)`; `lt` on a number wrapped in `COALESCE(x, 0)`; `is_null` on a scalar always false; `known_empty` off for `state.tag` and `lutris.category`; and 20 more |
| `rules_custom_field_delete_missing` | `tests::semantics` | ok | a failed node as 0 instead of NULL; `none` as `NOT COALESCE(.., 0)` |
| `rules_empty_groups` | `tests::semantics` | ok | empty `any` as 1 |
| `rules_fold_contains` | `tests::semantics` | ok | `contains` without `fold`; `starts_with` without `fold` |
| `rules_is_null` | `tests::semantics` | ok | `is_null` on a scalar always false; `Needs.play` never set |
| `rules_known_empty_tags` | `tests::semantics` | ok | `known_empty` off for `state.tag` and `lutris.category`; `has`/`has_all` joined with OR |
| `rules_name_ops_fold_vs_exact` | `tests::semantics` | ok | `contains` without `fold`; text `eq` folded |
| `rules_none_unknown_hint_semantics` | `tests::semantics` | ok | `none` as `NOT COALESCE(.., 0)`; `Needs.play` never set; the Lutris total counted twice |
| `rules_set_custom_multi` | `tests::semantics` | ok, partial: the group-by half is step 2 | `has`/`has_all` joined with OR; custom `multi_enum` set without the known wrap |
| `rules_set_field_genre` | `tests::semantics` | ok, partial: the group-by half is step 2 | metadata set without the known wrap; `has`/`has_all` joined with OR; sets over 50 members known; set members over 200 characters known; and 1 more |
| `rules_stale_cats_unknown` | `tests::semantics` | ok, partial: the group-by half is step 2 | the stale gate removed from the compiler; `v_game.favourite` known on a stale game; the Hidden view without the stale games; `none` as `NOT COALESCE(.., 0)`; and 1 more |
| `rules_survive_category_rename` | `tests::semantics` | ok | category member test by the name the rule was saved with; category member test on the pga id instead of the registry id |
| `rules_survive_tag_rename` | `tests::semantics` | ok | tag lookup by the name the rule was saved with |
| `rules_temp_tables_dirty_links` | `tests::semantics` | ok | `t_link` filled with plain `INSERT`; category member test on the pga id instead of the registry id |
| `rules_uncategorized_reserved_links` | `tests::semantics` | ok | `.hidden` in `t_cat_reserved`; `lutris.uncategorized` reads `pga.categories` |
| `rules_uninstalled_kept_not_listed` | `tests::semantics` | ok, partial: the tab, facet, group and Runner "Unknown" counts are step 2 | list predicate without `installed = 1`; `t_game` copies installed games only; category member test on the pga id instead of the registry id |
| `rules_unknown_bool_custom` | `tests::semantics` | ok | custom number or bool read with `COALESCE(.., 0)`; `is_null` on a scalar always false |
| `rules_unknown_lt` | `tests::semantics` | ok | `lt` on a number wrapped in `COALESCE(x, 0)`; `Needs.play` never set; the Lutris total counted twice |
| `rules_unknown_ne` | `tests::semantics` | ok | `ne` on a number wrapped in `COALESCE(x, 0)` |
| `rules_unknown_none` | `tests::semantics` | ok | `none` as `NOT COALESCE(.., 0)` |
| `rules_unknown_set_custom` | `tests::semantics` | ok | custom `multi_enum` set without the known wrap |
| `rules_ext_field_cached_values_offline` | `tests::tables` | ok | `t_field_best` only for sources with a priority row; `is_null` on a scalar always false |
| `rules_ext_value_over_200_unknown` | `tests::tables` | ok | texts over 200 characters known; `is_null` on a scalar always false; `t_field_best` only for sources with a priority row |
| `rules_field_best_after_ext_disable` | `tests::tables` | ok, partial: the facet count half is step 2 (5.7) | `t_field_best` without the priority; field tables never rebuilt; `best_value` without the priority |
| `rules_field_best_override` | `tests::tables` | ok | `t_field_best` without the override; `t_field_best` only for sources with a priority row |
| `rules_field_best_priority` | `tests::tables` | ok, partial: the facet and group halves are step 2 (5.7) | `t_field_best` without the priority; `best_value` without the priority |
| `rules_identity_epoch_bumps_on_wrote` | `tests::tables` | ok, partial: the bump after a scan that wrote is `lco-library`'s (RU-11) | `identity_gen` left out of the pga key |
| `rules_query_abort_250ms` | `tests::tables` | ok, partial: the `RuleNode.warning` and the kept previous result and cache key are step 2 and ui | the budget never runs out; `contains` without `fold` |
| `rules_rebuild_failure_keeps_tables` | `tests::tables` | ok | the pga copy committed after each statement; a failed stamp retried |
| `rules_temp_tables_consistent_under_write` | `tests::tables` | ok | the pga copy committed after each statement; the stamp after the copy ignored |
| `rules_numbers_invariant` | `value::tests` | ok | `,` not a decimal mark |

Not separate ids, also in the crate and passing: 14 unit tests of the modules (`compile::tests` 3,
`dates::tests` 4, `registry::tests` 4, `types::tests` 2, `value::tests::best_value_order`); 6 of them
failed under some change above. Two changes failed no test and are equivalent (the code means the same
with them): taking back the parameters of a failed node (a leaf binds only after every check, so that line
was dead code and was removed) and dropping the `IS NOT NULL` filter of the `t_link` copy (the columns are
`NOT NULL` and the insert is `OR IGNORE`, so a NULL row is dropped either way; the filter is kept as the
explicit form). Three tests were made stronger after their first mutation run, and the change was run again
and failed them: `rules_validate_caps` and `rules_overcap_is_damaged` used the constant `MAX_JSON_BYTES`
instead of the spec's 32768, and `rules_dates_local_zone` computed its instants with the zone code under
test (now with the UTC offsets written in the test).

## Suite results (this step, on the commit that adds this file; logs in the scratch)

| Command | Result |
|---|---|
| `nice -n 15 cargo test --offline -j 3 -p lco-rules -p lco-core -p lco-base` | ok: `lco-base` 36 passed, `lco-core` 112 passed (its two integration files: 3 and 5 ignored, as on `phase4-base`), `lco-rules` 73 passed in 6.0 s; exit 0 |
| `nice -n 15 cargo clippy --offline -j 3 -p lco-rules -p lco-core --all-targets -- -D warnings` | ok, no warning; exit 0 |
| `cargo fmt -p lco-rules --check` | ok |
| `nice -n 15 cargo bench --offline -j 3 -p lco-rules --no-run` | ok: builds the crate in the bench profile; there is no bench target yet (`bench_rules_5000` is step 2) |
| `tests/bench/bench.sh` (rules ids) | not run: the gate is not merged into this branch, and the machine's 1-minute load was 7 to 12 during the work (the task allows it only under 4) |
| `make check-partial MERGE=rules` | not run: no `check-partial` without the gate |

## Decisions

| # | Decision | Spec place |
|---|---|---|
| RU-1 | `RegistryHandle` is `std::sync::RwLock<Arc<Registry>>`, not `arc-swap` (not in the lock). `current()` takes the read lock for one `Arc` clone; `publish` is rare (a custom field edit, an extension change). `Registry::generation()` comes from a process-wide counter, so two builds never share a number | 5.3 |
| RU-2 | The clock is `&Arc<dyn Clock>` in `QueryConn::run(&Compiled, &ListOpts, &Arc<dyn Clock>)`, not `run_query(.., clock: &dyn Clock)`: rusqlite's progress handler needs a `'static` closure, which keeps a clone of the `Arc`. The test clock is injected the same way (contract note 2) | 5.4 step 5 |
| RU-3 | Date fields also take `ne`: the date table of 5.2 defines it ("not eq; NULL when the stored value is unknown"), the operator list of the `date` row does not name it. `ne` is `CASE WHEN S IS NULL THEN NULL ELSE NOT (inside) END` (contract note 3) | 5.2 |
| RU-4 | `play.played` in `t_play`: NULL when the game is masked (`masked_for_steam`), 1 when the total is above 0 or a last-played date is known, else 0. `play.total_seconds` and `play.last_played` are NULL when masked | 5.5, D76 |
| RU-5 | An empty list in `in`, `has_all` or `has_none` is a wrong value shape (the node is NULL with "wrong value" warning), not "matches all" or "matches none": the editor cannot build one, so only a hand-edited or old rule has it | 5.2, 5.6 |
| RU-6 | A category registry row in its Undo window (`attention = 'deleted'`) or gone from Lutris (`'gone-in-lutris'`) is missing for rules until it comes back (`Ids::load`); a rule naming it is NULL with the missing warning and matches again after Undo or reconcile with the same id | D46, D61 |
| RU-7 | An extension field's registry `label` is the manifest label. The "<extension name>: " prefix of 5.3 "Labels" is added where the lists are made (step 2), and needs the extension's display name, which `ExtFieldDecl` does not carry (contract note 1) | 5.3 |
| RU-8 | `t_field_best` and `best_value` order: override, priority (0 for a source with no priority row; `lutris` is 0), newest `as_of` (none is oldest), newest `fetched_at`, then the source name, so a full tie still gives one answer | 5.4, protocol 11.4 |
| RU-9 | A scalar extension or metadata text is known only with 1 to 200 characters: an empty text is unknown like no value, over 200 is unknown (10.8). A set value is known only as a valid JSON array of at most 50 text members of at most 200 characters (r28-RQ-3); `[]` is a known empty | 5.2, 5.4 |
| RU-10 | N of the Steam hint counts every Steam game of `t_game` (installed or not) whose total is unknown, because `rules_play_steam_uninstalled` says "the hint count N includes it" | 5.5 |
| RU-11 | `rules_identity_epoch_bumps_on_wrote` is written here for its `lco-rules` half: the same pga stamp with the old `identity_gen` keeps the tables, a bumped one copies them again. The bump after a scan that wrote is `lco-library`'s (not in this crate); the test id may need a second half there (open item) | 5.4, F02 |
| RU-12 | Test databases: the real migration texts `lco_state::db::MIGRATIONS[0..4]` with plain `rusqlite`, then h3's real `StateDb::set_lutris_baseline`, then `0005` (while `LATEST` is 4; after the data merge, `LATEST` 5, the fixture runs `0005` first and the baseline after, by itself). The pga.db has Lutris's table layout (`games`, `categories`, `games_categories` with no key and no NOT NULL, as Lutris makes it, and the other Lutris tables empty) | task, 12.1 |
| RU-13 | The zone is `jiff`'s system zone (`TZ`, `/etc/localtime`), fixed for the life of a query connection; UTC when the system has none. A local midnight swallowed by a DST gap starts the day at the first instant after the gap | 5.2 "Dates" |
| RU-14 | The pga copy is one deferred read transaction on the query connection (the temp writes are inside it). Under Lutris's rollback journal the copy's shared lock makes a Lutris write wait for the copy (SQLite busy timeout); under WAL the writer commits and the stamp after the copy makes one more copy. The copy time on 5000 games is a bench question (step 2) | 5.4, D63 |
| RU-15 | A failed pga copy is rolled back, `last_error()` is "Library data could not be refreshed: <error, with the failing statement's first line>", and there is no retry until the stamp or `identity_gen` changes | 5.4, 10.8 |
| RU-16 | A leaf binds its values only after every check passed, so a failed node leaves no bound value, `?N` stays dense and a damaged rule binds nothing | 5.4 |

## Deviations from the spec (with reasons)

* 5.4 step 5 names `run_query(.., clock: &dyn Clock)`; built: `QueryConn::run(.., clock: &Arc<dyn Clock>)`
  (RU-2, a rusqlite limit).
* 5.3's `Source::Func(&'static str, id)`: built `Source::Func(&'static str)` whose template has one `?ID`
  place; the id is the leaf's value, bound at compile time (the template stays fixed text from the source).
* 5.2's operator list for `date` gains `ne` (RU-3).

## Contract notes (exact text for the lead)

1. `crates/lco-base/src/fields.rs`, `ExtFieldDecl`: add after `pub ext_id: String,` the member
   `/// The extension's display name (manifest `name`), for the "<extension name>: " label prefix (5.3).`
   `pub ext_name: String,`. Without it the prefix of 5.3 "Labels" cannot be made from the registry (RU-7).
2. `docs/phase4-spec.md` 5.4 step 5: replace "`run_query(.., clock: &dyn Clock)`" with
   "`QueryConn::run(.., clock: &Arc<dyn Clock>)` (an `Arc` because the progress handler keeps the clock)".
3. `docs/phase4-spec.md` 5.2, the `date` row of the types table: replace "`eq lt le gt ge between age_gt
   age_lt is_null is_not_null`" with "`eq ne lt le gt ge between age_gt age_lt is_null is_not_null`" (the
   date table below already defines `ne`).
4. `docs/phase4-spec.md` 5.3, the `Source` table, first cell of the `Func` row: replace "`Func(&'static
   str, id)`" with "`Func(&'static str)` (a fixed template with one `?ID` place; the leaf's id is bound
   there)".
5. `docs/phase4-spec.md` 5.4 `t_field_best`: after "then the newest `fetched_at`" add "then the source
   name (so a full tie is one answer)" (RU-8); and after the 200-character rule add "an empty text is
   unknown too" (RU-9).
6. `docs/phase4-spec.md` 5.5, the Steam hint: after "the hint count N includes it" nothing changes; in
   the hint's own paragraph add "N counts the Steam games of `t_game`, installed or not" (RU-10), if the
   lead agrees that the hint may count a game no list shows.
7. `tests/gate/owners.txt` (e2e-gate's file, through the lead): every id of the test table above is
   `rules | lco-rules`; `rules_numbers_invariant` and `rules_ext_field_*` are unit tests inside the crate's
   modules (`value::tests`, `registry::tests`).

## For the final round

Nothing new to ask. For the end report, in plain words: a rule never counts an unknown value as zero or
"no"; Steam games without Steam's own playtime are in none of the play lists and the hint says how many;
dates and "N days ago" follow the local calendar, a daylight-saving day included.

## Open items

* Step 2 of the rules row (not built here): 5.7 grouping, facets, sorts and counts on the one list
  predicate, 5.8 badges, the field picker counts, `bench_rules_5000`, `lco-core` `search.rs` and
  `sort.rs` (`core_sort_playtime_steam_unknown_last`, `search_matching_unchanged`), and
  `docs/phase4/api-rules.md` (M1 exit).
* Ids written here for their step 1 half (the table says which half is left): `rules_field_best_after_ext_disable`,
  `rules_field_best_priority`, `rules_play_sessions_unknown`, `rules_query_abort_250ms`, `rules_set_custom_multi`,
  `rules_set_field_genre`, `rules_stale_cats_unknown`, `rules_uninstalled_kept_not_listed`,
  `rules_play_gen_stable_on_flag_write`, `rules_identity_epoch_bumps_on_wrote`.
* Ids of 5.7 and 5.8 not written (step 2): `rules_counts_equal_list_len`, `rules_category_registry_id_differs`,
  `rules_custom_field_types_filter_sort_group`, `rules_ext_facet_unknown_count`,
  `rules_facet_counts_own_filter_removed`, `rules_facet_unknown_or_range`, `rules_group_auto_ranges`,
  `rules_group_by_every_field`, `rules_hidden_uninstalled_count_equals_list`,
  `rules_lists_only_fields_with_values`, `rules_playlist_missing_node` (its compiler half is
  `rules_missing_field`), `rules_playlist_smart_eval`, `rules_preset_roundtrip`, `rules_sort_nulls_last`,
  `rules_sort_steam_unknown_last`, `rules_value_text_not_parsed`, `bench_rules_5000`.
* `make JOBS=3 check-partial MERGE=rules` and `tests/bench/bench.sh` were not run: the gate
  (`phase4-gate`) is not merged into this branch.
* `rules_survive_category_delete_undo` and `rules_category_merge_rewrites_ids` need data's and lutris's
  writers (delete with Undo, merge rewriting rule JSON); not written here.
* Not measured: the time of the pga copy and of the `t_play` and field builds on 5000 games (step 2
  bench); the 250 ms budget was tested only with a fake clock.


---

# Step 2: groups, facets, counts, sorts, presets, playlists, badges, the bench (M1 exit)

Spec 5.7, 5.8, 5.9 (`bench_rules_5000`), 6.10 (the rule editor's rows), 9 (result cache, bench targets), 12.1
(M1 exit: `docs/phase4/api-rules.md`) and the two `lco-core` files of the rules row (`search.rs`, `sort.rs`).
Label p4-rules-s2, 2026-11-24, branch `phase4-rules`. Commits: d6be9f2, fcc069e, 78268ad (the step 2 code
and tests), a459f7e (`lco-core`), 720d50b (the bench and a faster pga copy), 17caf6e (stronger tests after
the mutation run), ceddc7d (merge of `phase4-gate` at 3b35667), db4f65d (`api-rules.md`), bd8b12b (merge of
`phase4-data` at 480d089), 8710853 (the two writer tests), and the commit that adds this section. No GUI ran
and no Lutris code ran. Test databases live in temp folders (the unit tests under the system temp folder, a
few hundred KB each; the bench under cargo's `CARGO_TARGET_TMPDIR` on the build disk, about 16 MB).

**Result:** every `rules_*` and `badges_*` id of the spec now exists in `crates/lco-rules` and passes (78
spec ids, 19 module unit tests; 97 tests in about 6.4 s), `core_sort_playtime_steam_unknown_last` and
`search_matching_unchanged` pass in `lco-core`, and `bench_rules_5000` passes all 17 cases through
`tests/bench/bench.sh` (`PASS bench_rules_5000`). `docs/phase4/api-rules.md` lists the public signatures
the ui will call. One id stays partial (`rules_identity_epoch_bumps_on_wrote`: the bump is `lco-library`'s).

## Merges (12.1 order)

* `phase4-gate` into `phase4-rules` at ceddc7d (the merged gate head is 3b35667, one record commit after
  343a99e; the merge commit's message names 343a99e, the head when this step began): to run `tests/bench/bench.sh` (the harness
  contract of the bench) and the gate's lints (`api_sigs.sh` on a settled copy of `api-rules.md`,
  `one_witness.sh`, `no_sql_format.sh`). Conflict only in `docs/phase4/record.md` (both added lines under
  "M1/M2/M3 rows"): both kept.
* `phase4-data` (480d089) at bd8b12b: `rules_survive_category_delete_undo` and
  `rules_category_merge_rewrites_ids` run against data's real registry writers (`mark_category_deleted`,
  `undo_category_delete`, `purge_deleted_categories`, `merge_console_category`). Same `record.md` conflict,
  every line kept. With data merged `lco_state::db::LATEST` is 5 and the test fixture runs 0005 before h3's
  baseline (RU-12 foresaw it); every test passed unchanged.

## Research first (step 2)

| What | Found | Used |
|---|---|---|
| Phase 2 `lco-core` `sort.rs` and `search.rs` (commit 3cde603, unchanged until this step) | `sort_games` ranked Playtime by Lutris hours for every game; `search.rs` lowercases and has four tiers plus fuzzy | `search.rs` kept byte for byte and pinned by a table; `sort.rs` now calls `lco_base::natural_cmp`, `play_total_unknown` and `masked_for_steam` |
| data's API (`phase4-data` 480d089, `docs/phase4/api-data.md`) | `Preset {rules, group_by, sort}`, `Playlist {rules, sort, limit_n}`, `BadgeDef {.., rule, source}`, `PLAYLIST_LIMIT_MAX` 5000, the category writers | `FilterState::from_preset` takes the three preset columns; `BadgeSpec` has `BadgeDef`'s fields; `playlist_limit` caps at 5000; the writer tests call data's code |
| The gate's `tests/bench/bench.sh` (343a99e, unchanged at 3b35667) | the harness contract (FILTER prefix, `--list`, `LCO_BENCH_FAKE=1`, the case line, `PASS <id>`, exit 2 for no match) | implemented by the bench's own `main` |
| A bench framework (`criterion`, `divan`) | neither is in the lock or the local cargo cache; the spec wants its own line format, a p95 of 20 runs and a fail exit | no: `std::time::Instant` and a 40-line `main` |
| data's `gen_api.py` / `extract_sigs.py` (`~/Dev/sandbox/lco-p4/p4-data-s2/`) | copies signatures from `git show HEAD:<file>` | adapted as `~/Dev/sandbox/lco-p4/p4-rules-s2/gen_api.py` (traits and type aliases added) |

## What was built (by spec section)

* **5.7 sort** (`sort.rs`): `Sort {field, desc}` stored as `{"field": "<id>", "dir": "asc"|"desc"}`
  (`to_json`, `parse`; the old keys `name`, `recent`, `last_played`, `playtime`, `installed` are read;
  anything unreadable is the name order); `next_x` is the fixed X cycle Name, Last played, Playtime,
  Installed on (a sort outside it goes to Name ascending, inside it keeps its direction); `resolve(&Registry)`
  gives a `SortKey` for `ListOpts.sort`. `ORDER BY (x) IS NULL, (x) DIR, v.sort_name COLLATE LCO_NAT,
  v.game_key`: unknown last in both directions; `core.name` sorts by Lutris's sort name, text and enum
  fields by `LCO_NAT`, a status by its place in the status list, a partial-date text by its local start.
* **5.7 one predicate for lists, counts, groups and facets** (`conn.rs`, `query.rs`): `ListOpts.scope`
  (`All`, `Category(registry id)`, `Favourites`); `prepare` (ids, compile, refresh, the lazy tables the rule
  and the sort need); `count`; `collection_counts` (All, Favourites, the Hidden view's count, and every
  category in one `GROUP BY` over `t_link` joined to the registry); a `gone-in-lutris` or `deleted`
  registry row is no tab, no count and no group (`CATEGORY_LIVE`).
* **5.7 group-by** (`groups`, D54): one group per scalar value, per year of a date, fixed buckets for
  playtime and sessions, decades for the year, whole points for ratings, five equal ranges over the whole
  library for any other number, duration or rating (whole edges when every value is whole; one group per
  value below five distinct whole values; durations shown in hours); a set field repeats a game in each of
  its groups; "No value" last; at most 500 groups, the rest in "More"; the order inside a group is the sort.
* **5.7 facets** (`facets`): one query per facet over the current rule **with the facet's own children of
  the root `all` removed** (`without_field`), the list predicate, the scope and the search kept; values by
  count with labels (tags, categories and statuses by name, Yes before No), at most 100 and `more`; an
  Unknown row last ("No data yet" for an extension field) except for `state.tag` and `lutris.category`; a
  number, date or duration facet gives `min`, `max` and a step (date one day, duration one hour, whole
  numbers 1, else 0.1) and its Unknown row.
* **5.3 field lists** (`known_counts`, `rule_fields`, `group_fields`, `sort_fields`, `facet_fields`): the
  number of listed games with a known value per field; the picker lists every rule field with its count
  (0 is "no data yet"); group, sort and facet lists only fields with a value; `play.sessions` is never in
  them before phase 10 (RU-20); an extension field's label is "<extension name>: <label>", cut to 60
  characters (`Registry::display_label`, the name from the caller).
* **5.8 smart playlists and presets**: `smart_playlist(rule, sort, limit_n, ..)` evaluated now, never
  stored as member rows (`limit_n` 0 or none is the 5000 cap); a deleted tag, status or category is a
  `missing` node that does not block Save (RU-17); `FilterState` (`from_preset`, `to_preset`, `is_dirty` by
  JSON value).
* **5.8 badges** (`badges.rs`): the seven core badges, each from one source line, present only on a known
  true (`installed`, `favourite` NULL while stale, `hidden`, `running` from the caller's tracker keys, `new`
  = installed on or after the local midnight 14 days back, `completed` = a status with `is_completed`,
  `achievements` = an `achievement_summary` row); extension badges by their rule, at most 20 per extension,
  a rule naming a field outside its own namespace and `core.`, `play.`, `state.`, `lutris.` is never shown
  (`check_badge_rule`); per game core first, then extension badges, each by importance.
* **6.10 the rule editor's rows** (`view.rs`): `view(rule, &compiled, ..)` gives one `NodeView` per node
  (mode, field label, operator words, value kind and words, error, warning, missing, hint) and the sentence;
  `value_text` is made from the JSON and never read back; `mark_too_slow` puts `text::TOO_SLOW` on the root.
* **9 result cache** (`cache.rs`): `CacheKey` = hash of the compiled text, the bound values and the view
  options, the state epoch (`PRAGMA data_version`), `ext_prio_gen`, the pga key and the day of an `age_*`
  rule; `ResultCache<T>` is an LRU of 16.
* **5.9 / 9 `bench_rules_5000`** (`benches/bench_rules_5000.rs`, `harness = false`): the fixed fixture of
  5.9 (seed 4242: 5000 installed games, 200 categories, 10 percent hidden, 15 percent favourite, 5000
  identities, 100,076 `field_value` rows of 20 extension fields from two sources, `play_external` with the
  Lutris baseline and Steam rows, sessions, tags, statuses, ratings), 17 cases, 20 timed runs after one
  untimed run, p95 = the 19th of 20. The play bumps are real writes (a `play_external` and a `field_value`
  update fire 0005's triggers); the Favourite case toggles a Lutris link.
* **The pga copy is faster** (`conn.rs`): `pga_rebuild` was 7 ms at 5000 games (limit 5). The `cat_id` index
  of `t_link` cost 2 ms and no query used it (every read starts from the game); `t_hidden` and `t_fav` are
  now filled with `cat_id IN (SELECT id FROM pga.categories WHERE name = ..)`; the query connection keeps its
  temp tables in memory (`PRAGMA temp_store = MEMORY`, about 0.15 ms of the commit); the `t_game` hash of
  `t_game_gen` is computed when `t_play` or the field tables are checked, not in every copy (0.7 ms). Now
  about 4 ms.
* **`lco-core`**: `sort_games_in(games, mode, reverse)`: names by `natural_cmp` then id; for Playtime a
  game whose total is unknown by `play_total_unknown` (a Steam game, a game with no time and no start), for
  Last played a game with no start or a Steam game, come after the known ones in both directions;
  `sort_games` is `sort_games_in(.., false)`. `search.rs` is unchanged; its new test pins the phase 2 answers.

## Test ids (step 2)

All `rules_*` and `badges_*` ids run by `cargo test -p lco-rules`; the two `lco-core` ids by `cargo test -p
lco-core`; `bench_rules_5000` by `tests/bench/bench.sh` (the gate's `bench` step). "Shown red" is as in step
1: one change at a time, the whole crate's tests run, the file put back (script, list and results:
`~/Dev/sandbox/lco-p4/p4-rules-s2/mutate2.py`, `mutations2.json`, `rerun2.json`, `rerun3.json`,
`table2.py`; 53 changes).

New in step 2:

| Id | Module | Status | Shown red by (the change made for this test first) |
|---|---|---|---|
| `badges_source_table` | `tests::uses` | ok | `completed` for any status; `new` within 16 days; a core badge shown on an unknown source |
| `rules_category_merge_rewrites_ids` | `tests::writers` | ok | data's merge not rewriting `badge_def.rule` (lco-state, put back); the category leaf by the pga id |
| `rules_category_registry_id_differs` | `tests::counts` | ok | a category tab by the pga id instead of the registry id; category counts keyed by the pga id; gone and deleted registry rows counted and grouped; "No value" first instead of last; and 2 more |
| `rules_counts_equal_list_len` | `tests::counts` | ok | the All count without the list predicate; the count with hidden games shown; a category tab by the pga id instead of the registry id; category counts keyed by the pga id; and 1 more |
| `rules_custom_field_types_filter_sort_group` | `tests::counts` | ok | a custom rating field not groupable; "No value" first instead of last; five ranges also for fewer than five whole values; unknown not sorted last (`IS NULL` key dropped) |
| `rules_ext_facet_unknown_count` | `tests::counts` | ok | "Unknown" and "No data yet" swapped; no Unknown row |
| `rules_facet_counts_own_filter_removed` | `tests::counts` | ok | a facet counted with its own filter; a facet's own toggle group not removed; no Unknown row |
| `rules_facet_unknown_or_range` | `tests::counts` | ok | duration facet step 1 s instead of 1 h; no Unknown row; the unknown count of a set facet left at 0 |
| `rules_group_auto_ranges` | `tests::views` | ok | a sixth range for the largest real value; automatic range edges one short; five ranges also for fewer than five whole values; "No value" first instead of last |
| `rules_group_by_every_field` | `tests::views` | ok | "No value" first instead of last; group cap 501; group-by of a set field with an inner join (a game with no member lost); five ranges also for fewer than five whole values |
| `rules_hidden_uninstalled_count_equals_list` | `tests::counts` | ok | the Hidden count without the Hidden view predicate; a category tab by the pga id instead of the registry id; category counts keyed by the pga id; the category leaf by the pga id |
| `rules_lists_only_fields_with_values` | `tests::counts` | ok | `play.sessions` listed before phase 10; a set field counted known for every game; fields with no value in the group, sort and facet lists; labels cut at 61 characters |
| `rules_playlist_missing_node` | `tests::uses` | ok | Save blocked by any diag (a missing node too); a `deleted` registry row still usable by rules; the category leaf by the pga id |
| `rules_playlist_smart_eval` | `tests::uses` | ok | a playlist's `limit_n` ignored; a playlist's stored sort ignored |
| `rules_preset_roundtrip` | `tests::uses` | ok | "dirty" by text, not by JSON value; group-by `none` kept as a field |
| `rules_sort_nulls_last` | `tests::views` | ok | the name sort on `name` instead of Lutris's sort name; ties by the sort name in binary order, not `LCO_NAT`; unknown not sorted last (`IS NULL` key dropped) |
| `rules_sort_steam_unknown_last` | `tests::views` | ok | unknown not sorted last (`IS NULL` key dropped) |
| `rules_survive_category_delete_undo` | `tests::writers` | ok | a `deleted` registry row still usable by rules; the category leaf by the pga id |
| `rules_value_text_not_parsed` | `tests::uses` | ok | `age_gt` words "is after"; list words "and N others"; no hint under a `none` group |
| `core_sort_playtime_steam_unknown_last` | `lco-core` `sort::tests` | ok | Playtime known for every game; Last played without the Steam mask; unknown games following the direction (`mutations-lco-core.txt`) |
| `search_matching_unchanged` | `lco-core` `search::tests` | ok | `score` with `lco_base::fold` for the query and the name (fails on "café": the NFD name matched) |
| `bench_rules_5000` | `crates/lco-rules/benches` | ok, `PASS bench_rules_5000` | the `cat_id` index of `t_link` back: `FAIL .../pga_rebuild p95=5.80 limit=5`, exit 1; every pga copy moving `t_game_gen`: `FAIL .../play_rule_after_favourite` ("t_play builds 1, want 0"), exit 1 (`mutations-bench.txt`) |

The halves left by step 1, now written:

| Id | Step 2 half | Shown red by |
|---|---|---|
| `rules_field_best_priority` | the facet and group-by use the same winner as the rule | step 1's `t_field_best` without the priority (the shared table) |
| `rules_field_best_after_ext_disable` | the facet count follows the disable at once | step 1's "field tables never rebuilt" |
| `rules_play_sessions_unknown` | group-by: no session is "No value" | "No value" first instead of last |
| `rules_set_custom_multi`, `rules_set_field_genre` | group-by repeats a game, no member is "No value" | inner join for a set field; "No value" first |
| `rules_stale_cats_unknown` | group-by category has no group with a stale game | the list predicate (`cats_stale = 0`) already leaves every stale game out of groups and facets, so dropping the gate on the group value fails no test: an equivalent change (the gate stays so the group value is the same text as the rule's leaf) |
| `rules_uninstalled_kept_not_listed` | tab, facet, group and Runner Unknown counts | category counts keyed by the pga id; no Unknown row |
| `rules_query_abort_250ms` | count, groups and facets answer `TooSlow`; the cache key and the cached result stay; the root row warns | the count without the budget; the root row not marked |
| `rules_age_day_bucket` | the cache key changes with the local day | step 1's `day_key` and UTC-day changes. Dropping only the day from the key fails no test: the `age_*` bound is a bound value that moves at local midnight, so the hashed values already change (equivalent; the day stays as spec 9 writes the key) |
| `rules_play_gen_stable_on_flag_write` | the 30 ms answer: bench case `play_rule_after_favourite` | every pga copy moving `t_game_gen` (bench FAIL) |
| `rules_identity_epoch_bumps_on_wrote` | still partial: the bump after a scan that wrote is `lco-library`'s | |

Not spec ids, also new and passing: `cache_key_moves_with_its_parts` (the state epoch, `ext_prio_gen`, the
pga stamp, the LRU of 16), `declarative_badges_follow_core_and_their_limits`,
`sort_text_natural_and_status_by_place`, `sort::tests` (2); `core`'s `name_order_is_natural`. Five changes
first survived and the tests were made stronger, then each failed them (`rerun2.json`): ties in binary
order and the name sort on `name` (`rules_sort_nulls_last` now has "Tie 9"/"Tie 10" and a sort name), gone
and deleted registry rows (`rules_category_registry_id_differs` now has a gone row holding a reused pga id),
group-by `none` (`rules_preset_roundtrip`), an unchecked badge rule (the foreign field now exists in the
registry), and the cache key parts (the new `cache_key_moves_with_its_parts`). Two changes stay equivalent
(above). The changes of the pga copy were shown red too: no `t_game_gen` bump at all
(`rules_play_after_new_game`, `rules_play_runner_change_remasks`), `t_fav` or `t_hidden` from every link (5
and 8 tests) (`mutations-step2-conn.txt`).

## Suite results (step 2)

| Command | Result |
|---|---|
| `nice -n 15 cargo test --offline -j 3 -p lco-rules -p lco-core -p lco-base` | ok: `lco-base` 36, `lco-core` 115 (its integration files 3 and 5 ignored, as before), `lco-rules` 97 in 6.4 s; exit 0 |
| `nice -n 15 cargo clippy --offline -j 3 -p lco-rules -p lco-core --all-targets -- -D warnings` | ok, exit 0 |
| `cargo fmt --check -p lco-rules -p lco-core -p lco-base` | ok |
| `nice -n 15 cargo bench --offline -j 3 -p lco-rules --no-run` | ok, builds `bench_rules_5000` |
| `tests/bench/bench.sh bench_rules_5000` (after the build it waited about 140 s for the load to fall below 4) | `PASS bench_rules_5000`, all 17 cases ok, exit 0 (at 8710853, load 3.9; numbers within 0.4 ms of the run below except where noted) |
| `nice -n 15 cargo test -p lco-ui` (not in the suite; the old sort path changed under it) | 599 passed, 3 ignored, exit 0 (headless testing backend, display variables unset) |
| `tests/lint/api_sigs.sh` on a copy of `api-rules.md` marked settled | `PASS lint_api_sigs_match`; with one invented signature it fails |
| `tests/lint/one_witness.sh`, `no_sql_format.sh`, `no_ignore.sh`, `state_open_callers.sh`, `write_sites.sh`, `ui_no_db.sh` | PASS each (`one_witness` failed first on the bench fixture's `"slug:..."` text: it now calls `lco_base::lutris_fingerprint`) |
| `make check-partial MERGE=rules` | not run (not asked; the gate is merged now, the lead's merge runs it) |

The bench numbers (p95 in ms, release, `tests/bench/bench.sh` at ceddc7d, load 3.4): default_view 3.7,
category_has 2.1, uncategorized 1.7, group_by_category 10.6, counts_200 4.0, rule_20_nodes 2.3, facets_8
16.5 (limit 60), sort_5000 4.0, pga_rebuild 4.2 (limit 5), play_one_leaf 3.3, play_four_leaves 2.7,
meta_five_leaves 4.4, group_auto_range 11.7, play_field_build 104 (limit 250), play_rule_after_bump 9.9
(limit 280), play_rule_after_favourite 8.9, play_build_with_queries_arriving 3.4. The final run at 8710853 (load 3.9) gave the same within 0.4 ms (sort_5000 4.3, pga_rebuild 4.25, play_field_build 104). The 5000-row `LCO_NAT`
sort is 4 ms, so the `temp.cur` fallback of 5.9 is not needed. `pga_rebuild` has the least room (about 1 ms):
on a busy machine (load 5) it was 4.0 to 4.6.

## Decisions (step 2)

| # | Decision | Spec place |
|---|---|---|
| RU-17 | `Compiled::can_save()` is false only for a damaged or newer rule and for the two error kinds (`Reversed`, `AgeRange`); a missing node, a bad operator or value (warnings) do not block Save (6.10 step 5: a missing node "does not block saving") | 5.6, 6.10 |
| RU-18 | The stored sort is `{"field": "<field id>", "dir": "asc"|"desc"}`; the old keys of `Config::library_sort` and the preset text `"{}"` are read; anything unreadable is Name ascending | 5.7, 5.8 |
| RU-19 | A facet removes its own filter by recompiling the rule without the root `all`'s children that are a leaf on the field or a group whose leaves are all on it (a toggle's `none` group); a rule whose root is `any` or `none` keeps every node (nothing can be removed without widening or narrowing it) | 5.7 |
| RU-20 | `play.sessions` is in no group, sort or facet list in phase 4 even when a session exists (the bold rule of 5.3); it stays in the rule picker | 5.3, 5.7 |
| RU-21 | Core badge `new` = `installed_at` at or after the local midnight 14 days before today (`age_lt` 14 days; `NEW_DAYS`); "absent for 15 days, present for 13" | 5.8 |
| RU-22 | An extension's badges are evaluated in its order, the first 20 definitions with a rule only (a refused rule still counts toward the 20; a definition with no rule is not evaluated and does not count, corrected in verification 2, RU-41); the badge key is `<extension id>/<key>` | 5.8, 8.2 |
| RU-23 | Group order: fixed buckets and statuses by rank, Yes before No, years, decades and ranges by number, names by `LCO_NAT`; group ids `<field>:<value>`, `<field>!none`, `<field>!more` | 5.7 |
| RU-24 | Facet steps: date one day, duration one hour, a number field whose values are all whole 1, else 0.1 | 5.7 |
| RU-25 | `CATEGORY_LIVE` (`attention` not `deleted` or `gone-in-lutris`) filters tabs, counts, groups and facets; a rule's category leaf needs no filter because such an id is missing for rules (RU-6) | 5.7, D17 |
| RU-26 | The Hidden count of `collection_counts` is the Hidden view's (installed, hidden or stale) and ignores search, as the view does | 5.7, 6.6 |
| RU-27 | The pga copy: no `cat_id` index on `t_link`, temp tables in memory, `t_game_gen` computed lazily (above); 7 ms to about 4 ms | 5.4, 9 |
| RU-28 | The bench: all fixture games installed (the 5000-row sort needs 5000 listed games; the fixture of 5.9 names no uninstalled share), the fixture under `CARGO_TARGET_TMPDIR`, one untimed run per case, a case whose answer is wrong (an empty list, the wrong count of groups or facets, a rebuild that did or did not happen) fails with its reason on stderr; a debug build measures nothing and exits 1 ("not a release build"; exit 2 stays "no case matched") | 5.9, 9 |
| RU-29 | `play_build_with_queries_arriving` runs a query thread of the shape of 9 inside the bench (a channel, a `QueryConn` on its own thread; the build is never cancelled; after it only the newest of the three queued requests runs) and reports the time from the end of the build to the newest result against 30 ms ("the build time + 30 ms"). The real `lco-query` thread is the ui's and must keep that loop (contract note 9) | 9 |
| RU-30 | `lco-core` old path: `sort_games_in(.., reverse)`; unknown games follow the known ones by name in both directions; names by `natural_cmp`, then id | 5.7 |
| RU-31 | `search_matching_unchanged`: 40 ordinary names plus the Turkish dotted I, an NFD "Café", "ß", "CAFÉ" and a 61-character name; 26 queries; the expected answers were made once from the phase 2 code and checked by hand where `fold` would differ | 10.8, D44 |

## Deviations from the spec (with reasons)

* 5.3/5.7: `play.sessions` never in the group, sort and facet lists (RU-20); the test text of
  `rules_play_sessions_unknown` speaks of a group-by on it, which `groups()` still answers when asked.
* 9: "under 20 ms for the rebuild of either after a single-game change if the build agent makes it
  incremental": the builds are not incremental (a full `t_play` and field build is about 100 ms), so there is
  no such case.
* 10.8 `search_matching_unchanged` says "the same 40 names"; no 40-name list exists elsewhere in the spec or
  the code, so the test has its own 40 plus the five special names (RU-31).

## Contract notes (exact text for the lead; numbering goes on from step 1)

8. `crates/lco-ui/src/hub.rs` (ui's file, a hand-off, read at bd8b12b): `view_games` reverses the whole
   list of `view_games_asc()` when `self.sort_desc`, so in a descending Playtime or Last played sort the
   unknown games come first, which `core_sort_playtime_steam_unknown_last` forbids. Replace the `reverse()`
   with the direction given to the sort: the Library and the Hidden view sort with
   `lco_core::sort::sort_games_in(&mut v, self.sort_mode(), self.sort_desc)`, and a search sorts its input
   that way before `search::filter` (which keeps the input order within one score). `Library::visible`
   (lco-core `library.rs`) still calls `sort_games` in the mode's own direction. Until the registry sort is
   wired (5.7), this is the old path's only change.
9. `docs/phase4-spec.md` section 9, the `lco-query` row: after "only the newest runs afterwards" add
   "(the drain loop that `bench_rules_5000/play_build_with_queries_arriving` times: the ui's thread keeps it)".
10. `docs/phase4-spec.md` 5.7 "Sort": after "Sort fields are the registry's `sortable` fields." add "A stored
    sort (preset, playlist) is `{"field": "<field id>", "dir": "asc"|"desc"}`; the old keys `name`, `recent`,
    `last_played`, `playtime` and `installed` are read as before." (RU-18)
11. `docs/phase4-spec.md` 5.9, the bench paragraph: after "Cases:" give the case names the bench prints:
    "`default_view`, `category_has`, `uncategorized`, `group_by_category`, `counts_200`, `rule_20_nodes`,
    `facets_8`, `sort_5000`, `pga_rebuild`, `play_one_leaf`, `play_four_leaves`, `meta_five_leaves`,
    `group_auto_range`, `play_field_build`, `play_rule_after_bump`, `play_rule_after_favourite`,
    `play_build_with_queries_arriving`".
12. `docs/phase4-spec.md` 10.8 `search_matching_unchanged`: replace "the same 40 names" with "40 names".
13. `docs/phase4-spec.md` 5.8, the `new` row of the badge table: "installed on or after the local midnight
    14 days before today (`age_lt` 14 days, a constant in code)" (RU-21).
14. `tests/gate/owners.txt`: `rules | lco-rules` for every new id of the step 2 table and
    `rules_survive_category_delete_undo`, `rules_category_merge_rewrites_ids`; `rules | lco-core` for
    `core_sort_playtime_steam_unknown_last` and `search_matching_unchanged`; `bench_rules_5000` is
    claimed from the `bench` step (10.7).
15. Contract note 1 of step 1 (`ExtFieldDecl.ext_name`) is still open: `Registry::display_label` takes the
    extension's display name from the caller (`ext_name: &dyn Fn(&str) -> Option<String>`) until then.

## For the final round (step 2)

Nothing new to ask. For the end report, in plain words: sorting by playtime or last played puts games whose
time is unknown (Steam games until phase 5) at the end in both directions, in the Library, the Hidden view
and search; group headers and filter counts count exactly the games the list shows; badges appear only
when the console knows they are true; Library search finds the same games as before.

## Open items (step 2)

* `rules_identity_epoch_bumps_on_wrote`: the bump of `identity_gen` after an identity scan that wrote is
  `lco-library`'s (ui or data), not in this crate.
* The ui wires the query thread (`prepare`/`run`/`count`/`groups`/`facets`, the cache, the drain loop of
  RU-29), the field lists, the badges of the visible window and the rule editor rows; and contract note 8
  in `hub.rs`.
* Not measured: the bench on an idle machine (every run had a 1-minute load of 3.4 to 5); the time of a
  `t_play` plus field build on a real library (the user's data was not read).
* `make check-partial MERGE=rules` not run.

# Verification 1 (label p4-rules-fix1, 2026-11-24): fixes

Eleven findings of verification 1 on the rules row (two pairs are the same defect: spec-1 and defects-2, spec-2
and defects-4). All were real; every one is fixed. Each code fix has a test that was shown red first: on the
parent code (the test written before the fix) or, where the fix changed a signature, by taking the fix back
out (logs `red-*.log` in `~/Dev/sandbox/lco-p4/p4-rules-fix1/`). Branch `phase4-rules`, commits
4bdf2f2 to 086cd9b and the commit that adds this section. No GUI ran, no Lutris code ran, no user data was
read; test databases are the usual temp folders.

| id | outcome | what changed | test |
|---|---|---|---|
| p4-rules-v1-spec-1 | fixed, 0d1b0b9 | `set_search` keeps a hash of the sorted, de-duplicated keys (`search_hash`, which replaces the `search_active` flag); `cache_key` hashes it, so two searches give two keys and the same set in another order gives one (RU-33). `api-rules.md` "Cache" says to take the key after `set_search`/`clear_search` | `cache_key_moves_with_its_parts`: two searches, the same keys in another order, an empty search, the end of a search. Red on the parent (equal keys, `red-cache-search.log`) and with only "a search is on" hashed (`red-cache-search-mut.log`) |
| p4-rules-v1-defects-2 | fixed with spec-1, 0d1b0b9 | the search half as spec-1. The group-by half: new `CacheKey::with_part(field)`; `api-rules.md`: "For groups add the field: `cache_key(..)?.with_part(field)`" | same test: two group-by fields give two keys, groups and the list differ, a repeat is equal. Red with `with_part` doing nothing (`red-cache-part.log`) |
| p4-rules-v1-spec-2 | fixed, 9d64020 | `run_hidden_sorted(sort, &Registry, &dyn ExtFieldSource, clock)` calls `ensure(sort.needs())` before its query, as `prepare` does for a list (RU-34); `run_hidden` (name order) builds nothing. `api-rules.md` has a "Hidden view" caller rule | `rules_sort_steam_unknown_last`: the Hidden view by Playtime and by Last played on a fresh connection, then again after a play bump. Red without the `ensure` (`["Steam Game", "Wine One", "Wine Three"]`, the name order) and with an `ensure` on the first call only (the stale order after the bump) (`red-hidden-sorted.log`) |
| p4-rules-v1-defects-4 | fixed with spec-2, 9d64020 | as spec-2 | as spec-2 |
| p4-rules-v1-spec-3 | fixed, 6eff816 | the rules half of `field_write_rejects_text_in_number` written in `lco-rules` (RU-38). The refusal at write time is ext's (`typed::field_row`, tested by `typed::tests::rows_follow_the_registry_kind` on `phase4-ext` f19c9f3); contract note 18 asks the lead to say so in 10.8 | `field_write_rejects_text_in_number`: `v_num` holding the text `abc` and a `v_text` with no `v_num` are unknown in `t_field_best`; `gt 5` lists only the 7, `is_null` lists both texts. Red with the `typeof` check of `FIELD_BEST` dropped (`gt 5` listed "Text In Num", `red-field-write.log`). `tests/run-id.sh lco-rules field_write_rejects_text_in_number`: `ok`, exit 0 |
| p4-rules-v1-spec-4 | fixed, 82c6e09 and 086cd9b | `BUILD_LIMIT` (2 s): every `t_play` and field build runs in `limited()`, a progress handler on the connection's build clock (one look per 1000 steps). Over the limit the build's transaction rolls back, the old tables and their key stay, one warning line is logged and the call returns `Error::BuildTooSlow { table }`; the caller answers it as `TooSlow` (RU-35, `api-rules.md` "The 2 s build limit"). Contract note 17 | `build_limit_2s_keeps_old_tables` (a hand clock jumps 2.1 s before the `t_play` INSERT and before `t_field_best`: `BuildTooSlow`, old tables, no build counted; a name list still answers; jumps of 1.9 s build). Red without the handler, with a 1 s limit (the 1.9 s build fails) and with the field build outside the limit (`red-build-limit.log`, `red-build-limit-2.log`) |
| p4-rules-v1-spec-9 | fixed, 4bdf2f2 | `registry.rs` `CATEGORY_LIVE` cites RU-25, `sort.rs` the stored sort RU-18. The other decision ids cited in the crate (RU-3, 5, 6, 8, 9, 10, 11, 17) were checked: right | comments only, no test |
| p4-rules-v1-defects-1 | fixed, 01e6fad | `pga_stamp` no longer opens pga.db with `std::fs::File` to read the header (the close dropped every POSIX lock of the process on pga.db). The stamp is the stat of `pga.db` and `-wal` plus `PRAGMA pga.data_version`, which moves on every commit by another connection of any process (SQLite compares the change counter at offset 24 at the start of each read transaction) (RU-32). Contract note 16 for the 5.4 stamp text. No other code of the workspace opens pga.db outside SQLite (checked: two hits, a test of `lco-core` and the state.db backup copy) | `pga_stamp_keeps_the_process_locks`: another connection holds `BEGIN IMMEDIATE` on pga.db; this process's locks on its inode (`/proc/locks`) stay the same across `pga_stamp` and `refresh`. Red on the parent (2 locks, then 0 after `pga_stamp`, `red-pga-lock.log`). Its last part, a commit with the file size and mtime put back is still seen, is red with `data_version` taken out of the stamp (`red-pga-data-version.log`) |
| p4-rules-v1-defects-3 | fixed, e269975 | whole-number ranges only while the smallest and largest value are within 2^53 (exact in `f64`, no `i64` overflow); beyond, the real ranges. The real ranges are computed in halves (exact), so `max - min` and `v - min` stay finite: no infinity, no NaN title; other values get the same edges bit for bit (RU-36) | `rules_group_auto_ranges`: 0, 1, 2, 3, 4e18 give "0 to 800000000000000000" (4) and "3200000000000000000 to 4000000000000000000" (1); -1e18, 0, 1, 2, 1e18 three true ranges; -1.5e308, 0.5, 1.5e308 finite titles. Red on the parent ("attempt to multiply with overflow", query.rs:889) and with the old real-range arithmetic ("NaN to NaN") (`red-auto-ranges.log`) |
| p4-rules-v1-defects-6 | fixed, 28312d1 | `count` is cut at `opts.limit` (a playlist's `limit_n`, at most 5000) as the list is, so a playlist tab and its count agree; without a limit it is not cut at 5000 (the list says `more`) (RU-37) | `rules_playlist_smart_eval`: count with limit 3 is 3 (4 match), with 10 is 4. Red on the parent (4, `red-count-limit.log`) |
| p4-rules-v1-defects-9 | fixed, ed3cb51 | the `try_lock` assertion on the test's own mutex is gone. The wait is the borrow rule (every `QueryConn` method takes `&mut self`) plus the ui's `lco-query` loop (RU-29); the test now checks what can fail here: inside the held build `(autocommit, t_play rows)` is `(false, 0)` (one transaction, half built), and the query that waited reads the new table (2 played) with no second build | `rules_play_rebuild_waits`. Red with the `t_play` build outside a transaction (`(true, 0)`, `red-rebuild-waits.log`) |

## Decisions (verification 1)

| # | Decision | Spec place |
|---|---|---|
| RU-32 | The pga stamp is the mtime and size of `pga.db` and `-wal` (stat, no handle) and `PRAGMA pga.data_version`; the header's change counter is in it through `data_version`. No code of the console opens and closes its own handle on pga.db while SQLite connections to it exist (SQLite "How To Corrupt Your Database Files", 2.2) | 5.4, D63 |
| RU-33 | The cache key holds a hash of the sorted, de-duplicated search keys (none without a search). Groups add their field with `CacheKey::with_part`; one `ResultCache` can then hold the groups of several fields | 9, r28-RQ-5 |
| RU-34 | `run_hidden_sorted` takes the registry and the extension source and builds the lazy tables its sort reads; the caller still calls `refresh` first, as for `collection_counts` | 5.7, 6.6 |
| RU-35 | The build limit runs on a clock the `QueryConn` holds (`SystemClock`; a test sets its own), not on a parameter: `ensure` and the calls that build take no clock, and the limit has to cover every one of them. One look at the clock per 1000 SQLite steps in a build (per 100 it cost about 5 of the 105 ms of `play_field_build`). Over the limit: rollback, old tables and key kept, one warning line, `Error::BuildTooSlow`; the next request builds again (no retry loop) | 9, r28-RQ-10 |
| RU-36 | Automatic ranges: whole edges only within 2^53; beyond, the real ranges, computed in halves | 5.7, D54 |
| RU-37 | `count` is cut at `opts.limit` as the list is; without a limit it counts every match (the 5000-row cap of the list is not applied, the list's `more` says it is cut) | 5.7, 5.8 |
| RU-38 | `field_write_rejects_text_in_number` is written in `lco-rules` for the half a query can see (unknown, `gt 5` does not match, `is_null` does); the write-time refusal is ext's and has its own test there | 5.4, 10.8 |

## Contract notes (verification 1; numbering goes on from step 2)

16. `docs/phase4-spec.md` 5.4, "The copy is one consistent snapshot", step (1): replace "**plus** the file
    change counter in the 4-byte header field at offset 24 of `pga.db` and `PRAGMA pga.data_version` (mtime
    alone is coarse on some file systems; pga's journal mode is `delete`, so the counter changes with every
    commit)" with "**plus** `PRAGMA pga.data_version` (mtime alone is coarse on some file systems; SQLite
    compares the file change counter at offset 24 at the start of every read transaction, so
    `data_version` moves with every commit of another connection of any process). The header is never read
    through a file handle of the console's own: on Linux closing any handle on pga.db drops every POSIX lock
    the process holds on it, the console's own pga writer's included (SQLite "How To Corrupt Your Database
    Files", 2.2)" (RU-32).
17. `docs/phase4-spec.md` 9, the `lco-query` row: replace "[unverified until `play_field_build` is measured;
    over it the build fails with one log line and the rule shows "too slow" once]" with "(`lco_rules::BUILD_LIMIT`;
    `play_field_build` measured about 105 ms at 5000 games; over it the build is rolled back with one log
    line, the call returns `Error::BuildTooSlow` and the rule shows "too slow" once)" (RU-35).
18. `docs/phase4-spec.md` 10.8, `field_write_rejects_text_in_number`: replace "(a text in a `number` field is
    not stored; `gt 5` does not match it)" with "(the rules half: a text that reaches a `number` field is
    unknown in `t_field_best`, `gt 5` does not match it and `is_null` does; the refusal at write time is
    ext's `typed::field_row`, tested by `rows_follow_the_registry_kind`)" (RU-38). `tests/gate/owners.txt`
    keeps the id as `rules lco-rules`.
19. `docs/phase4/api-rules.md` was regenerated at 086cd9b (new: `BUILD_LIMIT`, `Error::BuildTooSlow`,
    `CacheKey::with_part`, `run_hidden_sorted` with `registry` and `ext`, the caller rules "The 2 s build
    limit", "Cache" and "The Hidden view"). It is not settled yet; the lead settles it.

## Suite results (verification 1)

On 086cd9b (logs in `~/Dev/sandbox/lco-p4/p4-rules-fix1/`):

| Command | Result |
|---|---|
| `nice -n 15 cargo test --offline -j 3 -p lco-rules -p lco-core -p lco-base` | ok: `lco-base` 36, `lco-core` 115 (its integration files 3 and 5 ignored, as before), `lco-rules` 100 (97 plus `pga_stamp_keeps_the_process_locks`, `field_write_rejects_text_in_number`, `build_limit_2s_keeps_old_tables`) in 6.5 s; exit 0 |
| `nice -n 15 cargo clippy --offline -j 3 -p lco-rules -p lco-core --all-targets -- -D warnings` | ok, exit 0 |
| `cargo fmt --check -p lco-rules -p lco-core -p lco-base` | ok |
| `nice -n 15 cargo bench --offline -j 3 -p lco-rules --no-run` | ok, exit 0 |
| `tests/bench/bench.sh bench_rules_5000` (load 3.41) | `PASS bench_rules_5000`, all 17 cases ok, exit 0: default_view 3.59, category_has 2.12, uncategorized 1.65, group_by_category 10.54, counts_200 3.93, rule_20_nodes 2.27, facets_8 16.97, sort_5000 4.05, pga_rebuild 3.99 (limit 5; was 4.2 with the header read), play_one_leaf 3.26, play_four_leaves 2.76, meta_five_leaves 4.33, group_auto_range 11.71, play_field_build 106.88 (limit 250), play_rule_after_bump 10.26, play_rule_after_favourite 9.79, play_build_with_queries_arriving 3.72 |
| `play_field_build` alone, A/B at load 3.7 to 4.2 | no clock look 104.3 and 106.6; a look per 100 steps 109.5 and 111.7; a look per 1000 steps (kept) 105.9, 107.5 and 106.6. One run at load 6.5 gave 198 ms (the case's limit is 250) |
| `tests/run-id.sh lco-rules field_write_rejects_text_in_number` | `ok`, exit 0 |
| `tests/lint/api_sigs.sh` on a copy of `api-rules.md` marked settled | `PASS lint_api_sigs_match` |
| `tests/lint/no_ignore.sh`, `state_open_callers.sh`, `write_sites.sh`, `ui_no_db.sh` | PASS each |
| `tests/lint/one_witness.sh`, `no_sql_format.sh` | FAIL, the same on the parent 27935f5 (checked on a `git archive` copy), and not in rules files: `one_witness.allow:5` is a stale line for `crates/lco-state/src/identity.rs`, and `no_sql_format` finds `format!` SQL in `crates/lco-state/tests/epoch.rs` (`state_epoch_every_table`). Both came with the `phase4-data` merge (bd8b12b); they are data's and the gate's to settle |

## For the final round (verification 1)

Nothing new to ask or test live. The Hidden view's X sort by Playtime or Last played (the user's way back to
hidden games, 6.6) now orders by the console's own play data on the first try; the live check is the ui's
when it wires `run_hidden_sorted`.

## Open items (verification 1)

* The ui answers `Error::BuildTooSlow` as "too slow" and adds the field to the cache key of groups
  (`with_part`); both are in `api-rules.md`, neither is wired (the ui row is not built).
* Not verified: a build that really runs over 2 s (only the hand clock was used); the cost of the limit on
  a real library (the user's data was not read).

# Verification 2 (label p4-rules-fix2, 2026-11-24): fixes

Eight findings of verification 2 on the rules row (spec-4's second half and defects-3 are the same defect). All
were real; every one is fixed (spec-3 in the record: the code was right, RU-22 said something else). Each code
fix has a test that was shown red first, on the parent code or, where the fix added a public item, on the
parent plus that item alone; tests that pin a record change are shown red by a mutation of the code (logs
`red-*.log` in `~/Dev/sandbox/lco-p4/p4-rules-fix2/`). Branch `phase4-rules`, commits 2f651aa to
edee47b and the commit that adds this section. No GUI ran, no Lutris code ran, no user data was read; test
databases are the usual temp folders.

## Verification 2

| id | outcome | what changed | test |
|---|---|---|---|
| p4-rules-v2-spec-1 | fixed, 2f651aa | `Registry::build` orders the custom fields by `custom_field_def.sort`, then id (6.12: Move up and Move down), whatever order the inputs come in; every other namespace keeps label order (RU-39). So `rule_fields`, `facet_fields`, `group_fields` and `sort_fields` follow a move. Contract note 20 for the 5.3 comment | new `rules_custom_field_order_follows_sort` (a member of `rules_custom_field_*`): three custom number fields; after each `sort` change all four lists follow, an equal sort falls back to the id. `fields_are_ordered_by_namespace_then_label_custom_by_sort` (renamed from `fields_are_ordered_by_namespace_then_label`, now with a sort that differs from the label order). Both red on the parent (label order, `red-custom-sort.log`) |
| p4-rules-v2-spec-2 | fixed, this commit | `api-rules.md` regenerated at edee47b by `p4-rules-fix2/gen_api.py`. New section "Values, operators and types": `FieldType` and `Op` with their helpers, the operator lists, `parse_number_text`, `number_json`, `FieldRow`, `best_value`, `AGE_MAX_DAYS`, `Zone` with `day_start`, `date_of`, `period`, `midnight_days_before`, and `is_period`. Also new: the caps (`MAX_TEXT_CHARS` and the others), `Bucket`, `Buckets`, `EnumOption`, `Registry`, `QueryConn`, `PgaStamp`, `SystemClock`, the `SKIP_*` texts, `Ns::as_str`, `pga_stamp`, `EMPTY_TEXT`, `Grouped.more`. A struct whose fields are all private shows `// private fields`. New caller rules: "The editor's chain", "Number entry", "Date entry", "The Details page", "Groups and the limit", "Cache and the lazy tables", and the field order (RU-45). Contract note 24 | The generator now exits 1 when a public item of `crates/lco-rules/src` (test modules left out) is neither in the file nor in its list of nine left-out SQL and bucket constants, which the file names. With `best_value` taken out of its block list it exits 1 and names `value.rs 62 fn best_value` (`gen-mut.err`). `tests/lint/api_sigs.sh` on a copy marked settled: `PASS lint_api_sigs_match` |
| p4-rules-v2-spec-3 | fixed in the record, 73497b9 (test) and this commit (RU-22) | RU-22 said a definition with no rule counts toward the 20; the code does not count it, which fits 5.8 ("at most 20 badges per extension are evaluated"; a rule-less definition is never evaluated). RU-22 now says so (RU-41). A refused rule still counts | `declarative_badges_follow_core_and_their_limits`: 20 rule-less definitions, then one with a rule: shown; 20 refused rules, then an allowed one: not evaluated. Green on the parent (only the record changed); red with the counter moved before the rule check (RU-22's old text) and with a refused rule not counted (`red-badge-count.log`) |
| p4-rules-v2-spec-4 | fixed, edee47b | `text::REVERSED` is "From is after To" (6.10). The empty-text half is defects-3 | `rules_between_reversed` asserts the text and the editor row's `error`. Red with the old text (`red-empty-text.log`) |
| p4-rules-v2-defects-3 | fixed with spec-4, edee47b | new `DiagKind::EmptyText`, an error (blocks Save, `RuleNode.error`), text `text::EMPTY_TEXT` "Type the text to look for": `contains` or `starts_with` with `""` is a NULL node and never matches every game (RU-43). `rules_reference_model` no longer gives `""` to those two operators | `rules_bad_value`: both operators give `[EmptyText]`, `can_save()` false, no game listed, the row's `error` set and no warning; `"a"` compiles clean. Red on the parent plus the new kind alone (no diag, `red-empty-text.log`) |
| p4-rules-v2-defects-1 | fixed, a626752 | `groups` keeps the rows of the first `limit` games in list order (a playlist's `limit_n`, else 5000), as `run` does; new `Grouped.more` (as `Outcome::Rows.more`). Facets are not cut (RU-40) | `rules_playlist_smart_eval`: "top 2 by playtime" grouped by runner and by tag (a set field: C in two groups, A past the limit) holds exactly the listed C and B, with `more`; limit 10 cuts nothing. New `groups_are_cut_at_the_list_cap`: 5001 games, the sections hold the 5000 listed ones, `more` is true. Red on the parent plus `more` alone (all four games, `red-groups-limit.log`), with no cut and with `more` always false (`red-groups-cap.log`) |
| p4-rules-v2-defects-2 | fixed, 5104f84 | `CacheKey` holds what `t_play` (play epoch, `t_game_gen`) and the field tables (a hash of their key) were built for, read inside the builds, when the rule or the sort reads them (RU-44). A commit between `prepare` and `cache_key` now gives the next request another key | `cache_key_moves_with_its_parts`: a write between `prepare` and `cache_key` for a play rule, a metadata rule and a Playtime sort: the run reads the old table, the next request rebuilds it and has another key and no stale hit, a repeat keeps its key. Red on the parent (equal keys), with the field part left out and with the sort's needs left out (`red-cache-build-epoch.log`) |
| p4-rules-v2-defects-4 | fixed, 73497b9 | `check_badge_rule` splits an `x.` field id at its last dot, as lco-ext and `docs/extensions/protocol.md` do: only `x.<ext-id>.<name>` with a non-empty name is the extension's own (RU-42) | `declarative_badges_follow_core_and_their_limits`: for the extension `lco`, `x.lco.demo.tier` is refused and `badges()` shows no `lco` badge with it; for `lco.demo` it is allowed; for `acme`, `x.acme.tracker.secret` and `x.acme.` are refused and `x.acme.score` is allowed. Red on the parent (`red-badge-nested.log`) and with an empty name accepted |

## Decisions (verification 2)

| # | Decision | Spec place |
|---|---|---|
| RU-39 | Within Custom the field order is `custom_field_def.sort`, then the definition id (6.12, the order `custom_field_defs()` returns); every other namespace is ordered by label (5.3). 6.12 is the more specific text (it names the filter panel and the rule editor), so it wins over 5.3's comment | 5.3, 6.12 |
| RU-40 | `groups` is cut at the list's limit (`limit_n`, else `DEFAULT_LIMIT`) by the same order, so the sections hold the cards of the list; `Grouped.more` says the list was cut. Facets are not cut: a facet counts the result with its own filter removed, which is not the cut list (a "top 10" with one filter removed is another top 10) | 5.7, 5.8, D30 |
| RU-41 | Corrects RU-22: a `[[badge]]` with no rule is never evaluated and does not count toward the 20; a refused rule counts (it was checked). The extension schema already refuses more than 20 `[[badge]]`, so this counter is a second guard | 5.8, 8.2 |
| RU-42 | An extension field id in a badge rule is split at its last dot; the part before must be exactly `x.<ext-id>` and the name after it must not be empty | 8.2 |
| RU-43 | `contains` and `starts_with` with the empty text are the error `EmptyText` (blocks Save, `RuleNode.error`, 6.10); only exactly `""` is empty here (a text of spaces is a text: the editor trims every entry, D19, so only a hand-edited rule has one). RU-17's error kinds are now `Reversed`, `AgeRange` and `EmptyText` | 6.10, 5.6 |
| RU-44 | The result-cache key holds the build keys of `t_play` and the field tables when the rule or the sort reads them (read inside each build, with its rows) | 9, D71 |
| RU-45 | `api-rules.md` lists every public item of the crate except seven SQL fragments and two bucket lists, which it names; a struct with only private fields shows `// private fields` (a comment line, which `lint_api_sigs_match` skips); the generator refuses to write the file when another public item is missing | 12.1 M1 exit |

## Contract notes (verification 2; numbering goes on from verification 1)

20. `docs/phase4-spec.md` 5.3, the `Registry` block: replace the comment of `fields()` "// stable order: namespace,
    then label" with "// stable order: namespace, then label; custom fields in custom_field_def.sort order, then
    id (6.12)" (RU-39).
21. `docs/phase4-spec.md` 5.7, the group-by bullets: after "Cap: 500 groups shown; the rest fold into "More". A group
    header carries `count`." add "Group-by holds the games of the list: a playlist's `limit_n`, else the 5000 cap of
    D30, cuts the sections as it cuts the cards (`Grouped.more`). Facets are not cut: a facet counts the result with
    its own filter removed." (RU-40)
22. `docs/phase4-spec.md` 9, "Caches:", and 5.7, "Cached by key": after "local calendar day when the rule has an
    `age_*` leaf" (9) and "local day for `age_*` rules" (5.7) add ", and the play and field epochs that `t_play`
    and `t_field_best` were built at when the rule or the sort reads them" (RU-44).
23. `docs/phase4-spec.md` 5.8: after "At most 20 badges per extension are evaluated" add "(a definition with no
    rule is not evaluated and does not count; a refused rule counts)" (RU-41).
24. `docs/phase4/api-rules.md` was regenerated at edee47b (new section "Values, operators and types", the caps,
    the opaque structs, `Grouped.more`, `DiagKind::EmptyText`, six new caller rules; the completeness check in the
    generator). It is not settled yet; the lead settles it.

## Suite results (verification 2)

On edee47b (code; the record commit changes only docs; logs in `~/Dev/sandbox/lco-p4/p4-rules-fix2/`):

| Command | Result |
|---|---|
| `nice -n 15 cargo test --offline -j 3 -p lco-rules -p lco-core -p lco-base` | ok: `lco-base` 36, `lco-core` 115 (its integration files 3 and 5 ignored, as before), `lco-rules` 102 (100 plus `rules_custom_field_order_follows_sort` and `groups_are_cut_at_the_list_cap`) in 6.5 s; exit 0 (`test.log`) |
| `nice -n 15 cargo clippy --offline -j 3 -p lco-rules -p lco-core --all-targets -- -D warnings` | ok, exit 0 |
| `cargo fmt --check -p lco-rules -p lco-core -p lco-base` | ok |
| `nice -n 15 cargo bench --offline -j 3 -p lco-rules --no-run` | ok, exit 0 |
| `tests/bench/bench.sh bench_rules_5000` (load 3.57 at the start) | `PASS bench_rules_5000`, all 17 cases ok, exit 0: default_view 5.25, category_has 2.16, uncategorized 1.64, group_by_category 11.18 (10.54 before the group cut), counts_200 4.10, rule_20_nodes 2.27, facets_8 16.51, sort_5000 3.99, pga_rebuild 4.18 (limit 5), play_one_leaf 3.29, play_four_leaves 2.76, meta_five_leaves 4.38, group_auto_range 11.96 (11.71 before), play_field_build 108.95 (limit 250), play_rule_after_bump 9.86, play_rule_after_favourite 8.27, play_build_with_queries_arriving 3.47 (`bench.log`) |
| `tests/lint/api_sigs.sh` on a copy of `api-rules.md` marked settled | `PASS lint_api_sigs_match` |

## For the final round (verification 2)

Nothing new to ask. The live checks are the ui's when it wires these: Move up and Move down on a custom field
change the filter panel and the rule editor's field list (`ui_field_move_and_flag`); a grouped smart playlist with
a limit shows as many games as its tab count.

## Open items (verification 2)

* RU-5 (an empty list in `in`, `has_all` or `has_none` is a warning, Save allowed) differs from 6.10 ("needs at
  least one value, else `RuleNode.error`"). The editor's multi-toggle picker cannot accept an empty list, so only a
  hand-edited rule has one. Not part of this verification's findings; left as recorded, for the lead to confirm.
* The ui wires none of this yet: it must not sort the field lists again (RU-39), and it reads `Grouped.more`.
* Not verified: the group cut on a real library (the user's data was not read); `make check-partial MERGE=rules`
  not run.

# Verification 3 (label p4-rules-fix3, 2026-11-24): fixes

Four findings of verification 3 on the rules row (defects-3 and the part (b) of spec-4 are the same defect). All
were real; every one is fixed, spec-4's parts (a) and (c) too, each with a decision. The badge fix's tests were
shown red on the parent code; the other fixes add a public item or change a signature, so their tests were shown
red by putting the parent's behaviour back into the new code (logs `red-*.log` in
`~/Dev/sandbox/lco-p4/p4-rules-fix3/`, made by `mutate.py` there, which restores the file after each
run). Branch `phase4-rules`, commits 90e41af and 28b6e50 and the commit that adds this section. No GUI ran, no
Lutris code ran, no user data was read; test databases are the usual temp folders.

## Verification 3

| id | outcome | what changed | test |
|---|---|---|---|
| p4-rules-v3-spec-1 | fixed, 28b6e50 | new `editor_ops(def: &FieldDef) -> Vec<Op>` (`view.rs`, exported): `FieldDef.ops` without `in` on a text, number, duration or rating field (6.10: a typed list is Later), and only `contains` and `starts_with` on `core.name` (D44); an enum keeps `in` (the multi-toggle picker), sets, dates and flags keep their list. `FieldDef.ops` stays the validator's list, so a stored text or number `in` still compiles (RU-46). `api-rules.md` "The editor's chain" now says: the picker lists `editor_ops`; a stored leaf whose operator is not in it is shown read-only and changes only when the user picks another operator. Contract note 28 for the 5.3 comment | new `editor_ops_follow_6_10_and_d44`: `core.name` gives `[Contains, StartsWith]`; `core.year` the nine number operators without `in`; `core.runner` keeps `in`; a custom text field and a duration and a rating have no `in`; for every field of the registry the list is a part of `ops` in its order and has `in` only on an enum; the validator still compiles and matches `core.name eq`, a custom text `in` and `core.year in`. Red with `editor_ops` returning `FieldDef.ops` (the parent's caller rule), with `core.name` not treated apart, and with the enum `in` dropped (`red-mutations.log`) |
| p4-rules-v3-spec-4 | fixed, 28b6e50 | (b) is defects-3. (a) new `Ns::group_label()`: Game (`core.*` and `state.*`), Play, Metadata, Custom, Extension, Lutris, the six words of 6.10; the doc of `Ns::as_str` now says it is the id prefix and is never shown; the doc of `FieldChoice.ns` and `api-rules.md` "Field lists" say the field picker is grouped by `ns.group_label()` (RU-48). (c) `value_text` keeps `.` as the decimal mark: phase 4 has one display locale, English (`Lco.locale` is always "en": `push_lco` in `lco-ui/src/api/fill.rs` falls back to "en" and no code of the app sets another), and every number the app shows already has `.` (`hub.rs` `fmt_hours`, `forms.rs` `format_num`); the module doc of `view.rs` no longer says the ui may format the numbers again, which D84 forbids (RU-49). Contract note 26 for the words "the user's locale" in 6.10, 5.2 and the `RuleNode` comment | `namespace_group_words_are_those_of_6_10`: the word of each of the seven namespaces, and in the registry's order (with a custom and an extension field) each word is one run: Game, Play, Custom, Extension, Lutris. Red with `state.*` as "State" (`red-mutations.log`). (c) changes a comment and the record only: no test |
| p4-rules-v3-defects-3 | fixed, 28b6e50 | `view(rule, c, reg, names, steam_n, ext_name)`: the walker keeps `ext_name` and labels a leaf with `display_label(field, ext_name)`, as `rule_fields` does, so a row and the sentence read "<extension name>: <label>" (5.3 "Labels"; RU-47). A signature change: `api-rules.md` regenerated (the "Rule editor" caller rule passes the same `ext_name` as `rule_fields`); contract note 25 | new `view_labels_an_extension_field_as_the_picker_does`: with `ext_name` giving "ProtonDB", the row's `field_label` equals the picker's "ProtonDB: tier", a core field keeps "Runner", and the sentence is "All of: ProtonDB: tier is one of gold; Runner is wine"; with no name both show the id. Red with the parent's `&\|_\| None` in the walker ("lco.protondb: tier", `red-mutations.log`) |
| p4-rules-v3-defects-1 | fixed, 90e41af | `badges()`: in one call, a failed build of `t_play` or of the field tables (`Error::Build`, or `BuildTooSlow` over the 2 s limit) marks that table failed: one log line, every extension badge whose rule reads it is absent for the call, and the build is not tried again in the same call (twenty badges could otherwise cost 2 s each); a prepare or query error of one badge's SQL leaves that badge out with a log line. The core badges and the other extension badges are answered; `badges()` never returns `BuildTooSlow`, and the next call builds again (RU-50). `api-rules.md` "The 2 s build limit" says so. Contract note 27 for 5.8 and 9 | `declarative_badges_follow_core_and_their_limits`, new last part: a hook fails `Stage::Field(2)` with "disk I/O error"; game 1 has favourite, installed and an extension badge on `core.runner` (no lazy table), game 2 running and installed; two badges that read the field tables cause one try; with the hook gone the next call shows them. New `declarative_badges_skip_a_build_over_the_limit`: 100 games, the build clock jumps 2.1 s inside the field build; the core badges come back, no extension badge, one try, no build counted; the next call builds and shows both. Both red on the parent (`Err(Build { table: "t_field_best", .. "disk I/O error" })` and `Err(BuildTooSlow { table: "t_field_best" })`, `red-badges-failed-build.log`); red with the build tried for each badge and with no skip after a failed build (the old tables were read, `red-mutations.log`) |

## Decisions (verification 3)

| # | Decision | Spec place |
|---|---|---|
| RU-46 | `FieldDef.ops` is the validator's list (default from the type) and is never narrowed for the editor; the editor's operator picker is `editor_ops(def)`: no `in` on a text, number, duration or rating field, only `contains` and `starts_with` on `core.name`. `core.sort_name` is a text field like any other (D44 names only `core.name`). A stored leaf with an operator the editor does not offer keeps working and is shown read-only | 5.3, 6.10, D44 |
| RU-47 | `view()` takes the same `ext_name` as the field lists; the registry still holds no extension name of its own (contract note 1 is open), so the caller supplies it | 5.3 "Labels", 6.10 |
| RU-48 | The field picker's group word is `Ns::group_label()`: Game for `core.*` and `state.*`, then Play, Metadata, Custom, Extension, Lutris (6.10). `Ns::as_str` is the id prefix (`core`, ..., `x`, `lutris`) and is not shown | 6.10, 5.3, D85 |
| RU-49 | `RuleNode.value-text` writes numbers with `.` as the decimal mark. Phase 4 has one display locale, English (`Lco.locale` is "en"; no code sets another), and every number the app shows uses `.`; the ui shows the text as it is (D84). When a locale with another mark comes (Later), `view` takes a number formatter then | 6.10, 5.2, D84 |
| RU-50 | In `badges()` an extension badge whose rule reads a lazy table that does not build (an error, or over the 2 s limit) is absent for that call; the build is tried once per call; the core badges and the other extension badges are answered and `badges()` never returns `BuildTooSlow`. A badge that cannot be worked out is absent (5.8), never the reason for blanking the window | 5.8, 9 |

## Contract notes (verification 3; numbering goes on from verification 2)

25. `docs/phase4/api-rules.md` was regenerated at 28b6e50 by `~/Dev/sandbox/lco-p4/p4-rules-fix3/gen_api.py`:
    `view` takes `ext_name` (a signature change), new `editor_ops` and `Ns::group_label`, and the caller rules
    "The 2 s build limit", "Field lists", "Rule editor" and "The editor's chain" are rewritten. It is not settled;
    the lead settles it again.
26. `docs/phase4-spec.md` 6.10 (the sentence "`RuleNode.value-text` is display only, formatted by Rust in the user's
    locale"), `docs/phase4-api-1.2.slint.txt` line 78 and `themes/lco/api.slint` line 604 (`/// DISPLAY ONLY,
    formatted by Rust in the user's locale; ...`): replace "in the user's locale" with "in the app's display locale
    (phase 4: English, `.` as the decimal mark)". 5.2, the number row of the type table: replace "Display uses the
    locale." with "Display uses the app's display locale (phase 4: English, `.` as the decimal mark)." (RU-49)
27. `docs/phase4-spec.md` 5.8: after "A badge whose rule or field is unknown is absent, never a placeholder." add "So
    is an extension badge whose `t_play` or field-table build fails or runs over the 2 s limit, for that window
    (one log line); the window's other badges are still shown." Section 9, the `lco-query` row: after "over it the
    build fails with one log line and the rule shows "too slow" once" add "(a badge window keeps its other badges,
    RU-50)".
28. `docs/phase4-spec.md` 5.3, the `FieldDef` block: replace the comment of `ops` "// default from `ty`, may be
    narrowed" with "// the validator's list, default from `ty`; the editor offers `editor_ops(def)` (6.10, D44)"
    (RU-46).

## Suite results (verification 3)

On 28b6e50 (code; the record commit changes only docs; logs in `~/Dev/sandbox/lco-p4/p4-rules-fix3/`):

| Command | Result |
|---|---|
| `nice -n 15 cargo test --offline -j 3 -p lco-rules -p lco-core -p lco-base` | ok: `lco-base` 36, `lco-core` 115 (its integration files 3 and 5 ignored, as before), `lco-rules` 106 (102 plus `namespace_group_words_are_those_of_6_10`, `declarative_badges_skip_a_build_over_the_limit`, `view_labels_an_extension_field_as_the_picker_does`, `editor_ops_follow_6_10_and_d44`) in 6.5 s; exit 0 (`test.log`) |
| `nice -n 15 cargo clippy --offline -j 3 -p lco-rules -p lco-core --all-targets -- -D warnings` | ok, exit 0 (`clippy.log`) |
| `cargo fmt --check -p lco-rules -p lco-core -p lco-base` | ok |
| `nice -n 15 cargo bench --offline -j 3 -p lco-rules --no-run` | ok, exit 0 (`bench-norun.log`) |
| `tests/lint/api_sigs.sh` on a copy of `api-rules.md` marked settled | `PASS lint_api_sigs_match` |
| `gen_api.py` with `editor_ops` and `group_label` taken out of its block lists | exit 1, names both (`gen-mut.err`) |
| `tests/bench/bench.sh bench_rules_5000` (load 3.47 at the start) | `PASS bench_rules_5000`, all 17 cases ok, exit 0: default_view 3.87, category_has 3.31, uncategorized 1.90, group_by_category 11.36, counts_200 3.91, rule_20_nodes 2.25, facets_8 16.73, sort_5000 4.00, pga_rebuild 3.97 (limit 5), play_one_leaf 3.36, play_four_leaves 2.74, meta_five_leaves 4.29, group_auto_range 11.91, play_field_build 106.72 (limit 250), play_rule_after_bump 9.60, play_rule_after_favourite 8.51, play_build_with_queries_arriving 3.37 (`bench.log`). No bench case runs the code this verification changed (badges, the editor's view) |

## For the final round (verification 3)

Nothing new to ask. The live checks are the ui's when it wires these: the rule editor's operator picker on Name
shows only "contains" and "starts with", on Year no "is one of" (`editor_ops`); an extension field reads
"<extension name>: <label>" in the field picker, the rows and the sentence; the field picker is grouped Game,
Play, Custom, Extension, Lutris.

## Open items (verification 3)

* The ui wires none of this yet: it must call `editor_ops` (not `FieldDef.ops`), pass `ext_name` to `view`, and
  group by `Ns::group_label`. A stored leaf with an operator that `editor_ops` does not offer is shown read-only:
  that is the ui's row (6.10).
* Not verified: a real extension with a `[[badge]]` rule (none ships one), and the badge skip on a real library
  (the user's data was not read); `make check-partial MERGE=rules` not run.
* Still open from earlier rounds: RU-5 (an empty list in `in`, `has_all` or `has_none` is a warning, 6.10 says an
  error) for the lead to confirm; contract note 1 (the registry holds no extension display name, so the caller
  passes `ext_name`).
