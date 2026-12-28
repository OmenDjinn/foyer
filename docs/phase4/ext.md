> Historical: describes the old Hub host and themes deleted 2026-12-19; copy in ~/Documents/Foyer-shelved-themes-reference

# Phase 4 row "ext": protocol 1.1 on the host (M1)

Spec 12.1 (ext row), 8.1 to 8.4, 3.7, 4.6, 5.3, 5.4, D69, D71, D76. Branch `phase4-ext` (worktree
`.worktrees/p4-ext`), cut from `phase4` at af53271; commits `p4 ext: ...`, and one merge of `phase4-data` (for
`AppLock`, 4.6). Label p4-ext-s1, step 1 of 1, 2026-11-24. The app ran only hidden (`make e2e-ext`, nested
`kwin_wayland --virtual`); nothing ran on the real desktop and no Lutris code ran.

**Result:** the host speaks protocol 1.1. Fields can be groupable, a `list` field that is filterable or groupable is
refused with one line, declarative badges come out of the host, the caps give one error line per manifest,
`protocol_min` is read, `lco-ext check` warns about a missing or low `min_host`, `initialize` sends `1.1`. The host
supplies the field declarations and source priorities (`t_source_prio`) through `lco_base::ExtFieldSource`, checks
every value against its kind before it writes `field_value`, and builds the extension questions with the extension
text rule. `SharedState` is the one state.db connection. `ExtHost::new` takes the schema owner from the app-lock
proof. The example `extensions/examples/hello-rules` is the golden 1.1 extension. All 20 `ext_*` ids of the spec
exist and pass; each new test was shown to fail on a broken build (24 + 2 mutations, all caught).

## Research first (what exists, what was reused)

| What | Found | Used |
|---|---|---|
| Showing extension text | `consent::clean_display` (phase 3: control and bidi characters out, one line) | yes: `ext_text` cleans each line with it before cutting |
| Checking a value's shape | `merge::validate` and `merge::display` (phase 3) | yes: `typed::field_row` keeps them and adds the stored shape per kind |
| Writing `field_value` | `StateDb::put_field`, `delete_source_fields` (phase 3 store) | yes, in one transaction per answer |
| NFC for list members | `icu_normalizer` is already in `Cargo.lock` (rules use it in `lco-base`) | yes, as a dependency of `lco-ext`; no new crate in the lock |
| Telling cap errors apart | `jsonschema` 0.61.2 error kinds (`MaxItems`, `MaxLength`, `Pattern`) and `Constant` for the list rule | yes: one line per manifest built from the kinds, not from message text |
| The app lock | `lco_state::applock` on `phase4-data` (4aff498): `AppLock::take`, `held`, `enforce`, `may_own_schema` | yes: merged `phase4-data` at 67f465d |
| A cancellable host call | `ExtHost::call` already takes a cancel flag (`host.http` uses it) | yes: `dynamic_actions_cancellable` passes the job's flag |

## What was built (by spec section)

| Spec | What | Where |
|---|---|---|
| 8.1 | `groupable` on `[[field]]`, kept in `FieldInfo` and `ExtFieldDecl`; `rule_type(kind)` and `groups_as_ranges(kind)`; a filterable or groupable `list` field gives one error line "list fields cannot be filtered yet" (the schema's own `Constant` errors under it are dropped), and `lco-ext check` prints the same line | `manifest.rs`, `registry.rs`, `decls.rs` |
| 8.2 | Badge keys `tone importance scope description rule`; a badge with a rule becomes an `ExtBadge` (`key = <ext-id>/<key>`, `source = <ext-id>`); a badge without a rule is never listed. A rule is refused at load (one line at `/badge/<i>/rule`) when it is not JSON, not an object, over 32 KiB, names an own field that is not declared or not filterable, or names a field outside `x.<id>.*`, `core.*`, `play.*`, `state.*`, `lutris.*`. The badges reach the app through `ExtHost::ext_badges()` | `manifest.rs` (`badge_rule_error`), `decls.rs`, `host.rs` |
| 2.3 | Caps (40 fields, 20 badges, key pattern, label and description lengths): every cap error of a manifest becomes one line ending "a manifest over a limit is refused, never cut (protocol.md 2.3)", with "(and N more over a limit)" | `manifest.rs` |
| 2.4, 13 | `protocol_min`: a version above 1.1 is "needs a newer app: it needs extension protocol X, this app speaks 1.1" (not run); `lco-ext check` warns at `/min_host` when `protocol_min` needs 1.1 and `min_host` is missing or lower than `PROTOCOL_1_1_MIN_HOST` (now `"0.1.0"`, set by the lead at release); `initialize` sends `protocol = "1.1"` | `manifest.rs`, `lib.rs` |
| 5.4 | Source priorities: `Decls` holds the enabled extensions' fields, `[metadata] priority` and badges; built-in sources add their priority. `ExtHost` implements `lco_base::ExtFieldSource`; `generation()` (`ext_prio_gen`) moves only when the declarations change (enable, disable, remove, manifest edit, priority change), not on every rescan | `decls.rs`, `host.rs` (`rebuild_registries`, `publish_decls`) |
| 5.4 | Write-time kind check: a fresh, usable `metadata.get` answer is stored in `field_value`, replacing that source's rows for the game in one transaction (the user's own rows are never touched). Numbers, durations, progress and ratings go in `v_num`, `bool` as 0 or 1, text kinds in `v_text`, a `list` as a JSON array of distinct NFC strings (at most 50 of at most 200 characters). A value of the wrong shape is not stored and one warning names the extension and the field. The registry kind wins over the kind the extension sent | `typed.rs` (`field_row`), `metadata.rs` (`get_game_with`, the fresh-answer sink), `host.rs` (`store_answer`) |
| r27-DM-2 | Typed values with "unknown": a 0 size or duration, an empty text, edition "standard", a ProtonDB tier or controller support this app does not know are unknown, not shown and not stored. The same function decides the Details page fields and the stored rows | `typed.rs` (`value`, `Typed`), also applied in `metadata::sanitize` |
| 3.7, r27-DM-11 | Answer tickets: `select_game_ticketed` takes a `Ticket` (generation, game key) when the request is issued; `answer_is_current(ticket, shown_key)` is true only for the newest ticket and the key shown now | `answers.rs`, `host.rs` |
| r24-HX-10 | `actions.list` can be cancelled (`dynamic_actions_cancellable`); an extension that answered `initialize` without `actions.list` is not asked again (capabilities remembered per start, cleared on a folder change) | `host.rs` (`caps_seen`, `lacks`) |
| 8.4, D69 | `ExtQuestion` (consent, remove, action, prompt): the app writes the title, the "From <name>" line, the permission lines (never cut) and the buttons (`Allow`, `Run` or `Remove`, and `Cancel`); extension text goes through `ext_text`: cleaned first, then at most 6 lines and 300 characters, the cut marked "..." inside the 300. An action of kind `command` adds the line "It runs a command on this computer." and is shown as dangerous. Settings: `FormRow.asks_confirm` is true for `path` and any type this app does not know, decided by the declared type only. A manifest that does not pass the check gets no consent question | `consent.rs`, `settings.rs`, `host.rs` (`consent_prompt`) |
| D71 | `SharedState = Arc<Mutex<StateDb>>`; `HostConfig.shared_state` hands the app's connection to the host; `ExtHost::shared_state()` hands it back | `host.rs` |
| 4.6, R3-3 | `ExtHost::new` opens state.db as the schema owner only when `HostConfig.schema_owner` is true **and** `lco_state::applock::may_own_schema()` (the lock is held, or the check is still off). The host lock decides only the sweep and who runs extensions. Every `lco-ext` command sets `schema_owner = false`: on an older file it prints "Start Lutris Console once to update its data file" and exits 1, the file untouched | `host.rs` (`open_state`), `bin/lco-ext.rs` |
| 8.3 | `extensions/examples/hello-rules`: `protocol_min = "1.1"`, `min_host = "0.1.0"`, fields `letters` (number, filterable, sortable, groupable), `size_class` (chip, filterable, groupable), `short_name` (bool, filterable), `words` (list, shown only); badges `short-name` (inline-table rule, tile), `long-name` (JSON-string rule, page) and `spare` (no rule, never shown). It answers offline from the game name | `extensions/examples/hello-rules/` |

## Test ids

All in `crates/lco-ext/tests/protocol_1_1.rs` unless named otherwise. Run: `TMPDIR=<scratch>/tmp
LCO_REQUIRE_SANDBOX=1 nice -n 15 cargo test -p lco-ext -j 3`.

| Id | Status | Shown to fail by (mutation) |
|---|---|---|
| `ext_field_filterable` | pass | no field declarations |
| `ext_field_groupable` | pass | no field declarations |
| `ext_field_list_not_filterable` | pass | the list line not emitted |
| `ext_manifest_caps` | pass | one line per cap error |
| `ext_badge_declarative` | pass | badge key without the extension id |
| `ext_badge_no_source_hidden` | pass | a badge without a rule listed |
| `ext_badge_rule_foreign_field_rejected` | pass | `badge_rule_error` returns nothing |
| `ext_protocol_min_refused` | pass | `protocol_min` ignored |
| `ext_min_host_refused_old_host` | pass | `min_host` ignored (both checks) |
| `ext_check_warns_min_host_low` | pass | warning removed |
| `ext_lutris_write_not_callable` | pass | `host.lutris.category.set` answered |
| `ext_answer_wrong_game_dropped` | pass | the gate ignores the key |
| `ext_answer_out_of_order` | pass | the gate ignores the generation |
| `ext_field_typed_constructors` | pass | the typed rule not applied in `sanitize` |
| `ext_actions_cancel_token` | pass | the cancel flag not passed |
| `ext_actions_nocapability_cached` | pass | the capability not remembered |
| `ext_consent_100kb_spawn_refused` | pass | a consent question for an invalid manifest |
| `ext_text_clean_then_cut` | pass | text not cleaned before the cut |
| `ext_settings_command_like_by_kind` | pass | `asks_confirm` decided by a name |
| `ext_cli_never_migrates` | pass | the CLI as schema owner |
| `the_schema_owner_migrates_while_another_process_holds_the_host_lock` (the lco-ext half of `app_migrates_while_host_lock_held`) | pass | owner from the host lock |
| `with_the_check_on_only_the_app_lock_holder_migrates_whoever_has_the_host_lock` (`tests/applock_owner.rs`, one test per binary because `enforce` is process-wide) | pass | the app-lock check removed; owner from the host lock |
| `a_shared_state_passed_in_is_the_hosts_one_connection` | pass | `cfg.shared_state` ignored |
| `source_priorities_follow_enable_disable_and_manifest_changes` | pass | the generation moves on every rebuild |
| `a_fresh_answer_replaces_the_sources_rows_and_keeps_the_users` | pass | answers not stored |
| `a_disable_by_the_host_inside_a_lookup_returns_and_drops_its_declarations`, `field_registry_may_call_back_into_the_host` (verification 2) | pass | the registry lock held across the lookup, or across the closure |
| `a_cached_answer_reaches_field_value_when_it_is_behind`; `every_answer_shown_reaches_the_sink_a_cached_one_only_with_the_network_on` (`tests/metadata.rs`) (verification 2) | pass | cache hits not passed; passed with the network off or for a source that is off; the cache's time or the registry kind not used; always or never written |
| `remove_deletes_the_answers_it_stored_and_keeps_the_users`, `remove_says_so_when_its_answers_cannot_be_cleared` (verification 2) | pass | rows not deleted; the user's or another source's deleted; a failed delete not reported |
| `every_example_passes_lco_ext_check_with_no_warning`, `the_1_1_example_carries_both_keys_runs_and_declares_its_fields_and_badges` | pass | (examples) |

Unit tests in `typed.rs` and `answers.rs` cover the stored shapes, NFC lists and the tickets; the cut of `ext_text` is `ext_text_clean_then_cut`. Mutations were
run in a scratch copy (`~/Dev/sandbox/lco-p4/p4-ext-s1/mut.py`, logs `mut-1.log` to `mut-5.log`): five
batches, 26 mutations, every one caught by the test named above and no other test broke.

Suite at the end (after the `phase4-data` merge): `cargo test -p lco-ext` 392 passed, 0 failed, 1 ignored (the
existing `exec_orphan` helper); `cargo clippy -p lco-ext --all-targets -- -D warnings` clean; `cargo fmt --check`
clean; `lco-ext check` on `hello-metadata`, `protondb-tier`, `hello-rules`: `ok`, no warning (one info line each
about the folder name). `make JOBS=3 e2e-ext`: EXTENSIONS E2E PASS and HOSTILE EXTENSION E2E PASS. `cargo test -p
lco-ui`: 599 passed, 0 failed, 3 ignored.

## Decisions

| # | Decision | Spec place |
|---|---|---|
| X-1 | Extension badges are served in memory (`ExtHost::ext_badges()`), not written as `badge_def` rows: they change with enable and disable, and a stored copy could outlive the extension. The ui glue hands them to the rule engine with the core badges | 8.2 |
| X-2 | `ext_prio_gen` is `ExtFieldSource::generation()`, starting at 1, moving only when the declarations differ from the last published ones | 5.4 |
| X-3 | A disabled or removed source is absent from `source_priorities()`. Its old `field_value` rows stay (the user may enable it again), so `t_field_best` must leave out a source missing from `t_source_prio` (except `user` and `lutris`). (Verification 2: a remove now deletes the removed extension's rows, X-12; a disable still keeps them.) (Verification 3, corrected: the rules row ranks a source missing from `t_source_prio` at 0, `COALESCE(p.priority, 0)` in `t_field_best` and `unwrap_or(0)` in `best_value`; it does not leave it out. The Details page now ranks it at 0 too, X-15.) | 5.4 (rules) |
| X-4 | Only fresh answers are written to `field_value` (not cache hits), replacing the source's rows for the game; a game without an identity row stores nothing (foreign key), logged at debug. (Replaced by X-11 in verification 2.) | 5.4 |
| X-5 | The typed "unknown" rule also runs in `metadata::sanitize`, so a 0 duration is neither shown nor stored, and Details and rules agree | r27-DM-2 |
| X-6 | The "..." of a cut extension text counts inside the 300 characters | 8.4, D69 |
| X-7 | `consent_prompt` returns nothing for a manifest that fails the check (the 100 KB case): there is nothing to consent to | 8.4 |
| X-8 | `PROTOCOL_1_1_MIN_HOST = "0.1.0"` until the release sets it; a test keeps it at or below `HOST_VERSION` | 2.4 |
| X-9 | The owner check uses `may_own_schema()`, not `held()`: while the check is off (the data merge ships it off until the ui's start-up takes the lock, 12.1) the console still migrates; once on, only the holder does. `HostConfig.schema_owner` stays as the commands' "never migrate" switch | 4.6 |
| X-10 | A host started with `shared_state` uses that connection and never opens its own; the app may open state.db first and keep it when the host cannot start | D71, 4.6 |
| X-11 | (Verification 2, replaces X-4.) `field_value` follows what the Details page shows. A fresh answer replaces the source's rows for the game (fetched now). A saved answer that the worker's lookup shows (network on, the source available; state cached or stale) is written, with the cache row's `fetched_at`, when no row of that source for the game is from that answer or a newer one; once in step, later looks write nothing. The UI thread's cache-only lookup (`network = false`) never writes. A game with no identity row stores nothing yet (one debug line; the next worker look catches up); any other failed write is a warning. Reason: spec 8.1 says rules run over the stored metadata.get results, offline; with fresh answers only, a failed write, a first look before the identity scan and every phase 3 cache left rules, facets and badges saying "No data yet" for up to the 7-day ttl while Details showed the value. (Verification 3: "the source available" is replaced by "the source listed in `t_source_prio`", X-16.) | 8.1, 5.4 |
| X-12 | (Verification 2.) Forgetting an extension's data (remove, and an origin change, which forgets the same data) deletes its `field_value` rows (`source` = its id, `override = 0`); the user's own values (`source = user`) stay. It is one statement next to `StateDb::ext_forget_all`, not inside that transaction: `ext_forget_all` is `lco-state`'s (the data row's). A failed delete makes remove return an error, after the other rows are cleared | 5.4; reference.md 5 |
| X-13 | (Verification 2.) The field registry is an `Arc<FieldRegistry>` behind its lock; `game_metadata` and `field_registry` clone the `Arc` and let the lock go before any work. A source call inside a lookup can start the process, and a start can turn the extension off (`host_turns_off`, `record_failure`), which rebuilds the registry under the write lock | protocol.md 12 (crash isolation) |
| X-14 | (Verification 2.) A `confirm` prompt reaches the app with `choices: []` and `default: null`. The consent question's extension text is "by <author>" on its own line, then the summary, cleaned each to one line and cut together (6 lines, 300 characters); the author goes first so that a long summary cannot cut it away. The version is not added (spec 4.4 lists summary and author; the app's consent text shows no version today) | 8.4, 4.4, D69 |
| X-15 | (Verification 3.) The Details page ranks the saved answer of a source that is not in `t_source_prio` (an extension that is off, whose consent was withdrawn or that was removed) at 0, as the rule engine does; it is still shown, marked stale, but a source that is on wins, even one of a lower priority. A listed source ranks by its published priority. New `MetadataSource::published_priority()` (default: listed at `priority()`, the built-in sources, which the host always lists); the process source reads its row from the same `Decls` snapshot that `source_priorities()` hands to the rules, so both sides use one number. Media of a source that is not listed come last for the same reason (no rules counterpart; the Details page should not prefer an off extension's cover). The order in which sources are asked is unchanged (manifest priority) | 5.4 |
| X-16 | (Verification 3, replaces "the source available" in X-11.) A saved answer that the worker's lookup shows is passed to the `field_value` writer for every source that is listed in `t_source_prio`: an extension that is on and allowed, also while it needs setup (a required setting or key missing; a locked or absent keyring counts as missing). That is the test `rebuild_registries` uses to declare the extension's fields and priority, so whatever the rules count is kept in step. An extension that is off passes nothing (its earlier rows stay, ranked 0, X-3, X-15) | 8.1, 5.4 |
| X-17 | (Verification 3, found on the way.) `merge_field` breaks a tie of priority in the rule engine's order: the newest `as_of` (none is oldest), then the newest `fetched_at`, then the source name (lco-rules `best_value`, RU-8). Before, a missing `as_of` counted as 0 and `fetched_at` was not looked at, so two sources of the same priority could show one value on the Details page and use the other in rules | 5.4 |
| X-18 | (Verification 3.) The host follows `enable` and `disable` written to state.db by another process (`lco-ext enable`, `lco-ext disable`, a second console): every 500 ms the reaper reads `PRAGMA data_version` on the host's connection (it moves only for commits of another connection); when it moved, the set of extensions that are on and allowed is compared with the set the declarations were last built from, and on a difference `rebuild_registries` runs (fields, `t_source_prio`, badges, actions; `ext_prio_gen` moves when the declarations differ) and the app gets `ExtensionsChanged`. This covers extensions that are not running too. `rebuild_registries` now runs one at a time (`rebuild_lock`), so a build that read state.db before a change cannot publish after the build that read it after the change. The host's own changes still rebuild where they are made | 5.4, 8.2; r24-RE-8 |

## Deviations from the spec (with reasons)

* The ext row says "merge phase4-data if it has AppLock". It did not when this row started; the owner switch was
  built against 4.6 first (`HostConfig.schema_owner`), then `phase4-data` was merged at 67f465d once `AppLock`
  was there, and the switch now also checks `applock::may_own_schema()`. The merge brings all of data's work up
  to that commit into `phase4-ext` (no conflict).
* Routing the questions into the app's window is ui code (`ask_host` in `hub.rs`, `confirm.rs`): this row gives the
  content (`ExtQuestion`, `ext_text`, `asks_confirm`); the window, the 300 ms guard and the routing are not changed
  here.
* (Verification 2) The finding p4-ext-v2-defects-3 asked for the `field_value` delete "in the same transaction as
  `ext_forget_all`". That function is `lco-state`'s (the data row's) and opens its own transaction, so the delete is
  one statement just before it (X-12). A failure of either still makes remove return an error, and the other one
  still runs. If the data row wants the two in one transaction, `ext_forget_all` can take
  `DELETE FROM field_value WHERE source=?1 AND override=0` and this statement goes.

## Contract notes (exact text for the lead)

1. `docs/extensions/reference.md` section 12: replace the first paragraph and the table with:

   > Facts about the **code after phase 4, M1** (branch `phase4-ext`). The text is [protocol.md](../extensions/protocol.md) sections
   > 2.1 to 2.4, 9.1 and 13.
   >
   > | Part | Host (phase 4, M1) |
   > |---|---|
   > | `groupable` on `[[field]]` | read; the host declares the field through `lco_base::ExtFieldSource` (`ExtFieldDecl.groupable`) and the app lists it in the Group menu |
   > | `filterable` or `groupable` `list` field | refused with one error line "list fields cannot be filtered yet", the same line in `lco-ext check` |
   > | Declarative badge `rule`, `tone`, `importance`, `scope`, `description` | read; a badge with a rule is handed to the app (`ExtHost::ext_badges`), whose rule engine shows it on the games the rule matches; a badge without a rule is never shown; a rule that names a field outside the extension's own filterable fields and `core.*`, `play.*`, `state.*`, `lutris.*` is refused at load |
   > | `protocol_min` | a minor above 1.1 is refused as "needs a newer app"; `lco-ext check` warns when `protocol_min` needs 1.1 and `min_host` is missing or lower than `PROTOCOL_1_1_MIN_HOST` |
   > | `min_host` | enforced: refuses a manifest above the host version (unchanged) |
   > | Caps | one error line per manifest, "(and N more over a limit)" when there are several |
   > | The app's own question window | the host builds each question (`consent::ExtQuestion`): the app's title, "From <name>", the permission lines, and extension text through `consent::ext_text` (cleaned, then at most 6 lines and 300 characters); a setting asks when its declared type is `path` or unknown (`FormRow.asks_confirm`) |
   > | `initialize` sends `protocol` | `1.1` |
   > | Values in `field_value` | checked against the field's registry kind before they are stored (5.4); a wrong shape is not stored |
   > | Example extension for 1.1 | `extensions/examples/hello-rules`, next to the 1.0 examples, with `protocol_min` and `min_host` |

2. `docs/extensions/protocol.md` intro (line 8 to 9): replace "and the host in this repository **implements it in
   phase 4, M1**; until that milestone is merged the host speaks 1.0 and ignores the 1.1 keys." with "and the host
   in this repository implements it (phase 4, M1)."
3. `docs/extensions/protocol.md` section 13, first bullet: replace "(`1.0` until phase 4, M1; then `1.1`)" with
   "(`1.1`; a phase 3 host sent `1.0`)"; second bullet: replace "The host in this repository implements it in phase
   4, M1." with "The host in this repository implements it."
4. `docs/extensions/protocol.md` 2.4, last sentence: replace "The example extension for 1.1 next to the 1.0 one
   carries both keys." with "The example extension for 1.1, `extensions/examples/hello-rules`, carries both keys."
5. `docs/extensions/sdk-guide.md` and `docs/extensions/README.md`, where the examples are listed, add:
   "`extensions/examples/hello-rules`: protocol 1.1 (rule fields, a groupable field, declarative badges,
   `protocol_min` with `min_host`); it answers offline from the game name."
6. (Verification 2) In the table of note 1 (`docs/extensions/reference.md` section 12), replace the row "Values in
   `field_value`" with:

   > | Values in `field_value` | checked against the field's registry kind before they are stored (5.4); a wrong shape is not stored. Every answer the Details page shows is kept there: a fresh one at once, a saved one when the console's background lookup shows it and `field_value` has nothing as new; removing the extension deletes them (the user's own values stay) |

   and replace the row "The app's own question window" with:

   > | The app's own question window | the host builds each question (`consent::ExtQuestion`): the app's title, "From <name>", the permission lines, and extension text through `consent::ext_text` (cleaned, then at most 6 lines and 300 characters); for consent that text is "by <author>" and then the summary; a `host.ui.prompt` of kind `confirm` reaches the window with its title and body cut by the same rule and without the extension's `choices` and `default`; a setting asks when its declared type is `path` or unknown (`FormRow.asks_confirm`) |
7. (Verification 2) `docs/extensions/reference.md` section 5, the paragraph under the file table: replace "the
   settings file, secrets, saved answers, and in one transaction" with "the settings file, secrets, saved answers
   (the cache's and the values stored for rules and badges, `field_value` rows of its id; the user's own values
   stay), and in one transaction".
8. (Verification 2) `docs/extensions/protocol.md` section 6, the `host.ui.prompt` paragraph: replace "title (100
   characters, one line), body (2000), at most 50 choices of 100," with "a `confirm` is a question of the app's own
   window (9.1): its title (one line) and body are cut together to 6 lines and 300 characters, and its `choices`
   and `default` are dropped (the app writes the buttons; Cancel is the default); `choose` and `input` have a
   title of 100 characters on one line, a body of 2000, at most 50 choices of 100,".
9. (Verification 3) Replaces the "Values in `field_value`" row of note 6 (`docs/extensions/reference.md` section 12)
   with:

   > | Values in `field_value` | checked against the field's registry kind before they are stored (5.4); a wrong shape is not stored. Every answer the Details page shows from an extension that is on is kept there, also while it needs setup (a required setting or key missing): a fresh one at once, a saved one when the console's background lookup shows it and `field_value` has nothing as new. An extension that is off stores nothing new; its kept values rank at 0, on the Details page as in rules, so a source that is on wins. Removing the extension deletes them (the user's own values stay) |

10. (Verification 3) `docs/extensions/tutorial.md` section 4: after "`lco-ext list`, `disable <id>`, `enable <id>` and
    `remove <id>` do what they say." add "A console that is running follows `enable` and `disable` within about a
    second, its filters, groups and badges too."

## For the final round

* The value of `PROTOCOL_1_1_MIN_HOST` (now `"0.1.0"`), set at the release that ships protocol 1.1 (already in the
  record's list).
* The questions in the real app window (consent, remove, a `command` action, a prompt, a `path` setting) are not
  seen live: the window and its routing are the ui row's.
* (Verification 1) An extension's `host.ui.prompt` of kind `confirm` with a long title and a 2000-character, 40-line
  body, seen in the app's window: below "From <name>", at most 6 lines and 300 characters with "...", Cancel the
  default. Needs the ui's `UiBridge`; the host side is tested (`ext_text_clean_then_cut`).
* (Verification 2) The same `confirm` prompt sent with `default: true` and two `choices` ("Yes, delete
  everything", "Keep"): the window shows only the app's buttons, Allow and Cancel, Cancel focused.
* (Verification 2) The consent question of an extension in the app's window shows "by <author>" under "From
  <name>" and the permission lines, then the summary; an author with a line separator stays on one line.
* (Verification 2) Rules, facets and badges over an extension's field agree with the Details page after the
  upgrade from phase 3 (the user's cache.db already holds answers): the values come in as the console looks at
  games (selection and background prefetch). Hidden tests cover the host; the live upgrade is the final round's.
* (Verification 3) With the real console open on the library, `lco-ext disable <id>` in a terminal for an extension
  with a badge (`extensions/examples/hello-rules`): within about a second its badges leave the tiles and its
  fields leave the filter and Group menus; `lco-ext enable <id>` brings them back. Hidden tests cover the host
  (`a_disable_or_enable_by_another_process_updates_the_declarations`); the ui's reaction to `ExtensionsChanged`
  and `generation()` is the ui row's.
* (Verification 3) Two extensions that give the same field (for example two ProtonDB sources): turning off the
  one with the higher priority makes the Details page show the other one's value, the same one the filter
  uses; the off one's value stays listed below it.

## Open items (hand-offs)

* **ui:** set `HostConfig.shared_state` from the app's connection in `attach_ext_host_async` and keep it when the
  host is off; take the app lock and `applock::enforce(true)` in `main.rs` (4.6); use `select_game_ticketed` and
  `answer_is_current` for the selection's metadata (`ExtBg::Meta`); pass the job's cancel flag to
  `dynamic_actions_cancellable`; build the Details fields from `typed::value` (`Field::duration`, `size`, `date`,
  `edition`); build the confirmation window from `ExtQuestion` (and `ext_text` for any other extension text); ask
  before a setting change when `FormRow.asks_confirm`. (Verification 1) A `confirm` prompt reaches the `UiBridge`
  already cut by D69 (`sanitize_prompt`); the window is `ExtQuestion::prompt(from, title, body)` of that payload,
  which shows the same words. **Badges (corrected in verification 1, p4-ext-v1-spec-4):** `lco-rules` cannot
  read `lco-ext` (spec 5.3), so the ui converts each `lco_ext::ExtBadge` (key `<ext-id>/<key>`, source, label,
  icon, kind, tone, importance, scope, description, rule) into the rules' own badge input, next to the core
  badges it reads from `badge_def`, and reads `ext_badges()` again whenever `ExtFieldSource::generation()` moves
  (badges are part of the declarations that counter covers, X-1, X-2).
* **rules:** read `ExtFieldSource` (fields, priorities, `generation`); extension badges come from the ui as the
  rules' own badge input (corrected in verification 1: not from `ExtHost::ext_badges()`, which rules cannot
  call); leave out of `t_field_best` any source missing from `t_source_prio` except `user` and `lutris` (X-3);
  the 200-character cut of scalar text is the rules' INSERT, the writer stores the full text. A tier and the core
  `controller_support` chip are stored lower case (the typed key, verification 1), so rules compare them as
  lower-case keys.
* Not verified: the app with the lock check switched on (no ui commit yet), the Group menu and badges on screen,
  live questions in the window.
* (Verification 2) **ui:** when the consent window moves to `ExtQuestion`, the author comes in `ext_text` ("by
  <author>" first): drop the separate "by" line of `hub_ext.rs` `consent_body` then. `field_registry` holds no
  lock while its closure runs, so the closure may call the host. A `confirm` prompt's payload has `choices: []`
  and `default: null`; build its buttons from `ExtQuestion::prompt` only. **rules:** no change: `field_value`
  now also gets the cached answers the worker's lookup shows (X-11), and a removed extension's rows are deleted
  (X-12); a disabled one's rows still stay (X-3).
* (Verification 3) **rules:** the "leave out of `t_field_best`" in the rules bullet above is corrected: rank a
  source missing from `t_source_prio` at 0, as built (X-3). The Details page now does the same (X-15) and breaks
  ties in the same order (X-17), so `game_metadata`'s winner equals `best_value` over the stored rows with
  `source_priorities()`. **ui:** the declarations can now change without an action of the app (another process
  enabled or disabled an extension, X-18): the host pushes `ExtensionsChanged` and `generation()` moves, so read
  `ext_fields`, `source_priorities`, `ext_badges` and the actions again on that event, as for an enable from
  Settings. If the ui takes the Details value from `lco_rules::best_value` instead, both agree as well.
* Files outside this row's folders: `Cargo.lock` (two lines: `lco-ext` now depends on `lco-base` and
  `icu_normalizer`, both already in the lock), `docs/phase4/ext.md` and one line in `docs/phase4/record.md`.

## Verification 1 (label p4-ext-fix1, 2026-11-24)

Ten findings of verification 1 on this row, each confirmed by at least two of three refuters. All are fixed; none
was answered as wrong. Commit b73797a (code and tests). Every new or changed test was shown to fail: run on the
code before the fix where the code was wrong, or with a mutation where only the test was weak (script and logs:
`~/Dev/sandbox/lco-p4/p4-ext-fix1/mut.py`, `mut-1.log`, `mut-2.log`, `before-fix-*.log`,
`old-tests-under-M2-M3.log`).

| id | outcome | what changed | test |
|---|---|---|---|
| p4-ext-v1-spec-1 | fixed | `host::sanitize_prompt` cuts a `confirm` prompt by the extension text rule (D69) through the new `consent::prompt_text`: the title one line, title and body together at most 6 lines and 300 characters, "..." inside the 300. `ExtQuestion::prompt` uses the same function, so the window and the question show the same words. `choose` and `input` are not questions of the app's window and keep protocol.md 6 (title 100 on one line, body 2000) | `ext_text_clean_then_cut`, new case through `sanitize_prompt` (a 2000-character, 40-line body and a 163-character, two-line title): failed before the fix ("2100 characters, 41 lines"); mutation M1 (the old cut) caught |
| p4-ext-v1-defects-9 | fixed (same as spec-1) | the same change in the host filter; routing the prompt into the window stays the ui's (hand-off above), and the live check is in "For the final round" | as spec-1 |
| p4-ext-v1-spec-2 | fixed (test only; the code was right) | `ext_settings_command_like_by_kind` now has the spec's cases: a `path` setting called `description` asks, a `text` called `helper` and a `select` called `editor` do not, and an unknown type (`color`, refused by this app's schema) asks on the form's own path (`settings::form`), with the old rows kept | mutation M2 (exempt `description`, `notes`, `title` by name) and M2b (only `path` asks) caught; the old test passed under M2 |
| p4-ext-v1-spec-4 | fixed (record only, no code effect) | the rules hand-off said to call `ExtHost::ext_badges()`, which `lco-rules` cannot (spec 5.3). Corrected: the ui converts `ExtBadge` into the rules' own badge input next to the core badges and reads it again when `generation()` moves (X-1). No contract change is needed | none (a record line) |
| p4-ext-v1-spec-7 | fixed | the 300 ms sleep is gone. The fake runs `threaded`; the test waits until `methods.log` shows `actions.list` (the request is in flight), cancels, and then waits for `cancel.log` (the `$/cancel` reached the extension). Reused the fake's existing `methods.log` and `cancel.log`, so the fake is unchanged | `ext_actions_cancel_token`: mutation M3 (no `$/cancel` sent) caught; the old test passed under M3 |
| p4-ext-v1-defects-8 | fixed (same as spec-7) | as spec-7 | as spec-7 |
| p4-ext-v1-defects-1 | fixed | new `ExtHost::host_turns_off` (enabled off, `rebuild_registries`, `ExtensionsChanged`) for both disables the host makes while starting a process: the folder no longer matches the consent, and `initialize` answers another protocol major (that path sent no event before) | new `a_disable_by_the_host_at_start_drops_its_priority_and_badges` (both cases: `generation()` moves, the priority, fields and badges are gone, the app gets `ExtensionsChanged`): failed before the fix; mutations M4 and M5 (one per path) caught |
| p4-ext-v1-defects-2 | fixed | `typed::field_row` stores the typed key that `typed::value` gives: a tier and `controller_support` lower case ("Gold" and "gold" are one option), other text trimmed as before; `display` keeps the source's words. Found on the way: the core list `game_modes` (typed `Modes`) was stored with no value at all; it is now a JSON array like any list | new unit test `typed::tests::the_stored_text_is_the_typed_key`: failed before the fix ("Gold" stored); mutations M6 (tier), M6c (controller), M6b (`game_modes`) caught. `rows_follow_the_registry_kind` and `a_fresh_answer_replaces_the_sources_rows_and_keeps_the_users` now expect "gold" |
| p4-ext-v1-defects-3 | fixed | `extra_rules` refuses a second `[[badge]]` with the same key: one line `/badge/<i>/key: duplicate badge "<key>"`, like fields and actions | new `a_duplicate_badge_key_is_refused` (the check line, `ExtStatus::Invalid`, enable refused, no badge served): failed before the fix; mutation M7 caught |
| p4-ext-v1-defects-5 | fixed (test only; the code was right) | `ext_text_clean_then_cut` has three line cuts whose six kept lines fill 298, 299 and 300 characters | mutation M8 (drop `\|\| (cut && chars.len() > room)`) caught: "298 kept: 301 characters" |

Suite after the fixes: `cargo test -p lco-ext -j 3` 395 passed, 0 failed, 1 ignored (the existing `exec_orphan`
helper); `cargo clippy -p lco-ext --all-targets -- -D warnings` clean; `cargo fmt --all --check` clean; `lco-ext
check` on `hello-metadata`, `hello-rules`, `protondb-tier`: `ok`, no warning (the usual info line about the folder
name); `make JOBS=3 e2e-ext` (hidden, nested `kwin_wayland --virtual`): EXTENSIONS E2E PASS and HOSTILE
EXTENSION E2E PASS. `~/.config/lutris` absent and `~/.local/share/lutris/pga.db` unchanged (size and mtime)
before and after; the user's lutris-console folders unchanged.

Not verified: the confirm prompt in the real app window (no `UiBridge` in the app yet; "For the final round"); how
the rules row reads stored tiers (it does not exist yet; the hand-off says they are lower case).

## Verification 2 (label p4-ext-fix2, 2026-11-24)

Eight findings of verification 2 on this row (two pairs are duplicates, so six fixes), each confirmed by at
least two of three refuters. All are fixed; none was answered as wrong. Commits 7115087 to 08a3af5 (code and
tests) and this record. Every new or changed test was shown to fail: run on the code before the fix (logs
`before-fix-*.log`), and by mutation on the final code (`mut.py` with `muts_extra.py`, results `mut-final.log`;
all in `~/Dev/sandbox/lco-p4/p4-ext-fix2/`).

| id | outcome | what changed | test |
|---|---|---|---|
| p4-ext-v2-defects-1 | fixed | The field registry is an `Arc` behind its lock; `game_metadata` and `field_registry` clone the `Arc` and let the lock go (X-13). A source call inside a lookup that starts the process, and a start that turns the extension off (`host_turns_off` for another protocol major or a folder changed after consent, also `record_failure`), rebuilds the registry without meeting a held read lock, so the lookup returns and the UI thread's reads go on | new `a_disable_by_the_host_inside_a_lookup_returns_and_drops_its_declarations` (both disables, each through `game_metadata` and through `select_game`, 20 s limit; then `generation()` moved, the priority, fields and badges gone, a registry read on another thread returns): hung before the fix (`before-fix-defects-1.log`); mutations D1-* (the lock held in `game_metadata`, one per case) caught. New `field_registry_may_call_back_into_the_host` (a disable inside the closure returns): mutation D1-callback (the lock held while the closure runs) caught |
| p4-ext-v2-spec-1 | fixed | `metadata::get_game_with` passes every answer it shows to the sink, with how it came (`Came::Fresh`, or `Came::Cached { fetched_at }` for a cached or stale one, only while the network is on and the source available, with the registry's kinds). `store_answer` writes a cached answer, with the cache's time, when no row of that source for the game is from that answer or newer (X-11, replacing X-4). The UI thread's cache-only look still writes nothing | new `a_cached_answer_reaches_field_value_when_it_is_behind` (first look before the identity row, the identity added, the next worker look is a cache hit and stores the row with the answer's time while Details shows the same value; once in step a later look writes nothing; older rows and a field the answer no longer has are replaced; a phase 3 cache with no rows is stored and the user's row kept): failed before the fix (`before-fix-spec-1.log`: stored `[]`); new `every_answer_shown_reaches_the_sink_a_cached_one_only_with_the_network_on` (`tests/metadata.rs`). Mutations C1 to C10 caught (C7 and C10 only after the test waited for the clock to pass the fetch and added an old row of another field) |
| p4-ext-v2-defects-2 | fixed (same as spec-1) | as spec-1; a write that fails is now a warning (a game with no identity row yet stays a debug line: it is expected, and the next worker look catches up) | as spec-1. The log levels have no test |
| p4-ext-v2-defects-3 | fixed | `forget_host_data` (remove, origin change) deletes `field_value` rows with `source` = the id and `override = 0`; the user's values stay; a failed delete makes remove return an error after the other rows are cleared (X-12, deviation above) | new `remove_deletes_the_answers_it_stored_and_keeps_the_users` (rows gone, the user's and another extension's kept, the same id installed again has no old value): failed before the fix (`before-fix-defects-3.log`); new `remove_says_so_when_its_answers_cannot_be_cleared` (a trigger refuses the delete). Mutations R1 to R4 caught. The origin-change path runs the same function and has no test of its own for these rows |
| p4-ext-v2-spec-3 | fixed | `sanitize_prompt` sends a `confirm` with `choices: []` and `default: null`; `choose` and `input` keep theirs (X-14) | `ext_text_clean_then_cut`, new case (default `true`, a string and a number, two choices): failed before the fix (`before-fix-spec-3-spec-4.log`); mutations P1 to P3 caught. The phase 3 test `a_prompt_cannot_pass_for_a_message_of_the_app` (`tests/hostile.rs`) expected a confirm to keep its cleaned choices, which D69 now forbids: it now expects none for the confirm and checks the cleaning on a `choose` |
| p4-ext-v2-defects-4 | fixed (same as spec-3) | as spec-3 | as spec-3 |
| p4-ext-v2-spec-4 | fixed | `ExtQuestion::consent` puts "by <author>" first in `ext_text`, then the summary, each cleaned to one line and both cut together (X-14) | `ext_text_clean_then_cut`, new cases (an author with U+2028 and a forged "[Low]" line, one with a newline, one with bidi and zero-width characters, a blank author, an empty summary): failed before the fix (`before-fix-spec-4.log`); mutations A1 to A6 caught |
| p4-ext-v2-spec-5 | fixed (record only) | an "Added by ext" block in the build record's "For the final round" list, with this row's live checks (appended, no other line changed) | none (a record block) |

Suite after the fixes: `cargo test -p lco-ext -j 3` (with `LCO_REQUIRE_SANDBOX=1`) 401 passed, 0 failed, 1 ignored
(the existing `exec_orphan` helper); `cargo clippy -p lco-ext --all-targets -- -D warnings` clean; `cargo fmt --all
--check` clean; `lco-ext check` on `hello-metadata`, `hello-rules`, `protondb-tier`: `ok`, exit 0, no warning (the
usual info line about the folder name); `make JOBS=3 e2e-ext` (hidden, nested `kwin_wayland --virtual`): EXTENSIONS
E2E PASS and HOSTILE EXTENSION E2E PASS; `cargo test -p lco-ui -j 3` 599 passed, 0 failed, 3 ignored.
`~/.config/lutris` absent and `~/.local/share/lutris/pga.db` unchanged (size and mtime) before and after; the user's
lutris-console folders unchanged.

Not verified: the questions and the confirm prompt in the real app window (no `UiBridge` and no `ExtQuestion` window
in the app yet; "For the final round"); the log levels of `store_answer`; the upgrade from phase 3 on the user's
real cache (hidden tests only).

## Verification 3 (label p4-ext-fix3, 2026-11-24)

Three findings of verification 3 on this row, each confirmed by three of three refuters. All are fixed; none was
answered as wrong. One more disagreement of the same kind was found on the way and fixed (the tie-break, X-17).
Commit 2805aed (code and tests) and this record. Every new or changed test was shown to fail: the three host tests
on the parent commit 06eb6ee (`before-fix-host-tests.log`: all three fail), and 12 mutations on the final code,
each reverting one hunk, all caught (`mut.py`, `mut-summary.log`, `mut-*.log`; all in
`~/Dev/sandbox/lco-p4/p4-ext-fix3/`).

| id | outcome | what changed | test |
|---|---|---|---|
| p4-ext-v3-spec-1 | fixed | `metadata::get_game_with` passes a saved answer it shows to the `field_value` writer for every source listed in `t_source_prio` (`MetadataSource::published_priority()` is `Some`), not only for one that is available: an extension that is on but needs setup (a required setting missing, a required key missing, a locked keyring) is still declared to the rules, so its shown value is stored too. An extension that is off still passes nothing (X-16, replacing "available" in X-11) | new `a_cached_answer_of_an_extension_that_needs_setup_reaches_field_value` (`tests/protocol_1_1.rs`; two cases, a required text setting removed and a required secret behind a locked key store: first look before the identity row, setup no longer complete, status `NeedsSetup`, the field still declared and the priority listed; the UI thread's look stores nothing, the worker's look stores the row with the answer's time while Details shows the same value, stale; after a disable nothing more is stored): failed on 06eb6ee (stored `[]`). `every_answer_shown_reaches_the_sink_a_cached_one_only_with_the_network_on` (`tests/metadata.rs`) now has a needs-setup step (listed, not available: passed as cached, not asked) before the off step; the fake source got a `listed` flag. Mutations S1 (`src.available()` again) and S2 (an off source passes, the C5 of verification 2) caught by both tests |
| p4-ext-v3-defects-1 | fixed | The Details page ranks a candidate (and media) of a source not in `t_source_prio` at 0 and a listed one by its published priority, read by the process source from the same `Decls` snapshot the rules get (X-15). X-3 and the rules hand-off corrected: "ranked 0", not "left out" | new `details_and_rules_pick_the_same_value_after_a_disable` (two extensions give `protondb_tier`, priorities 80 and 20; the winner of `game_metadata` equals the row the rules pick, written out as `best_value`'s order in `rules_best`, with both on, after disabling the higher one (network on and off; its value still in `others`) and after enabling it again): failed on 06eb6ee (Details `dev.rules.hi` "gold", rules `dev.rules.lo` "borked"). New `a_source_the_rule_engine_does_not_count_ranks_at_zero` (`tests/metadata.rs`: needs setup keeps the priority, off ranks 0 for fields and media, a lone off source still shows its value, on again wins again). Mutations D1 (candidate at `src.priority()`), D2 (media at `src.priority()`) and D3 (the process source always listed) caught |
| p4-ext-v3-defects-2 | fixed | The reaper follows state.db: every 500 ms it reads `PRAGMA data_version`; when another connection committed, it compares the extensions that are on and allowed with the set the declarations were built from and, on a difference, rebuilds the registries and pushes `ExtensionsChanged` (X-18). Running or not does not matter. `rebuild_registries` runs one at a time | new `a_disable_or_enable_by_another_process_updates_the_declarations` (runs the real `lco-ext --root <test folder> disable` and then `enable` while the test's host runs, the extension not running: within 3 s the priority, field and badge go and come back, `generation()` moves both times, the app gets `ExtensionsChanged`): failed on 06eb6ee (still listed after 3 s). New unit test `two_rebuilds_never_run_at_the_same_time`. Mutations R1 (no follow), R2 (follow a disable only), R3 (no event), R4 (the built set not kept) and L1 (no rebuild lock) caught |
| found on the way (X-17) | fixed | `merge_field` breaks a priority tie as `best_value` does: the newest `as_of` with none oldest, then the newest `fetched_at`, then the source name | new unit test `ties_break_as_the_rule_engine_does` (`merge.rs`). Mutations T1 (the old order) and T2 (no `fetched_at`) caught |

Suite after the fixes: `cargo test -p lco-ext -j 3` (with `LCO_REQUIRE_SANDBOX=1`) 407 passed, 0 failed, 1 ignored
(the existing `exec_orphan` helper); `cargo clippy -p lco-ext --all-targets -- -D warnings` clean; `cargo fmt --all
--check` clean; `lco-ext check` on `hello-metadata`, `hello-rules`, `protondb-tier`: `ok`, exit 0, no warning (the
usual info line about the folder name); `make JOBS=3 e2e-ext` (hidden, nested `kwin_wayland --virtual`): EXTENSIONS
E2E PASS and HOSTILE EXTENSION E2E PASS; `cargo test -p lco-ui -j 3` 599 passed, 0 failed, 3 ignored.
`~/.config/lutris` absent and `~/.local/share/lutris/pga.db` unchanged (size and mtime) before and after; the user's
lutris-console folders unchanged.

Not verified: the ui's reaction to `ExtensionsChanged` after a change by another process, and the Details page and
filters of the real app with two sources of one field (both in "For the final round"); the race the rebuild lock
closes is covered by a concurrency test, not by a reproduced stale publish. The Details status of an extension
that needs setup still says "the extension is off; showing the saved value" (wording unchanged).
