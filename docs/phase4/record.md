> Historical: describes the old Hub host and themes deleted 2026-12-19; copy in ~/Documents/Foyer-shelved-themes-reference

# Phase 4 build record

The record of how phase 4 is built: what each milestone delivered, the decisions made while building (with the
place in the spec), what is open, and what the final round (spec section 11) must ask or run because of this phase.
The spec is [../phase4-spec.md](../phase4-spec.md) (revision 4, the source of truth); this file records the build.
**Later agents append to it** (a row in the milestone table, lines under the three lists), and never rewrite a line
another agent wrote. Plain words, short; what was not verified is said.

## Milestones

| M | What | Status | Head (branch `phase4`) |
|---|---|---|---|
| M0 | The contracts (lead): theme API 1.2 in `api.slint`, `theme_api_merge_compiles`, `lco-base`, `0005_phase4.sql` checked, `theme.schema.json`, extension docs and schema (protocol 1.1), the field registry contract, this record | done 2026-11-23 by the lead; gate results below | the commit that adds this file; the contract commits before it are `p4 lead: ...` (`git log phase4 --grep "p4 lead"`) |
| M0 (test seam) | `lco_ui::testkit::key` and `Hub::host_key` as thin forwarders (12.1) | done 2026-11-23 by the lead on `phase4` (no `ui-seam` branch); the winit spike is step 0 of M1, not run | the `p4 lead: M0 completeness` commit |
| M1 | Step 0: the winit spike (12.1, 12.5). Parallel builds: ui confirmation layer first, rules (`phase4-base` first), data, lutris, e2e-gate, themekit, theme-base, ext | step 0 done 2026-11-23: checked by the lead and merged (section Spike: all ten spike ids `ok`, none replaced); the parallel builds not started | the merge commit `p4 lead: merge phase4-ui, the winit spike (M1 step 0)` and the commit `p4 lead: spike result ...` after it |
| M1 step 0 (ui spike) | The winit spike (12.1, 12.5), [ui-spike.md](ui-spike.md): the four cases work, the ten spike ids are `ok`, none replaced | done 2026-11-23 by the ui agent (label p4-ui-spike) on branch `phase4-ui`, not merged; the lead writes `tests/lint/spike.ids` | `phase4-ui`, commits `p4 ui: spike ...` |
| M2 | ui wires stores and rules into globals, context menu, pointer, threads; **the handlers of the 42 new callbacks** | not started | |
| M3 | e2e, goldens, benchmark, helper tests on the fixture (the real-session check is L5 in the final round) | not started | |
| M4 | Integration in the order of 12.1, `make check-all` once after the last merge, docs commit of 12.3 | not started | |
| M4 merge 1: gate | `phase4-gate` (head 524ca95) merged into `phase4` with `--no-ff`; the row's contract notes 1 to 20 applied to the spec | done 2026-11-24 by the integrator (label p4-merge-gate): `make check-partial MERGE=gate` green; `make check-all` red only on `lint`, `bench` and `ids`, for ids of rows not merged yet (section "M4 merges") | the merge commit `p4 lead: merge phase4-gate, the gate tooling (M4, merge 1 of 10)` and the `p4 integrate gate: ...` commits after it |
| M4 merge 2: base | `phase4-base` (head f84c4ce) merged into `phase4` with `--no-ff`; the row's contract notes 1 to 8 applied (6 not applied, with the reason) | done 2026-11-24 by the integrator (label p4-merge-base): `make check-partial MERGE=base` green, `core_cat_names` and `core_play_unknown_predicate` ok (section "M4 merges") | the merge commit `p4 lead: merge phase4-base, the real fold, natural_cmp and FOLD_VERSION (M4, merge 2 of 10)` and the `p4 integrate base: ...` commits after it |
| M4 merge 3: themekit | `phase4-themekit` (head d1f1679) merged into `phase4` with `--no-ff`; the row's notes for the lead and for e2e-gate applied (spec, `tests/gate/step_files.txt`, `partial.txt`, `Makefile`), its notes for ui and theme-base carried | done 2026-11-24 by the integrator (label p4-merge-themekit): `make check-partial MERGE=themekit` green on run 2; run 1 was red on the `private_bus` flake and on `lint_write_sites`, which the merge broke and 1f41524 fixes (section "M4 merges") | the merge commit `p4 lead: merge phase4-themekit, the mock states, golden harness and screens check (M4, merge 3 of 10)` and the `p4 integrate themekit: ...` commits after it |
| M1 (done) | The parallel row builds (12.1): gate, base, themekit, lutris, data, rules, ext, theme-base, each on its own branch | done by 2026-11-25 by the row agents; each row merged in M4 (merges 1 to 8, section "M4 merges") | row heads 524ca95 (gate), f84c4ce (base), d1f1679 (themekit), abd4b7c (lutris), b791d08 (data), 3ac52d7 (rules), f19c9f3 (ext), b344de8 (theme-base); merge commits d37b0ee, 9d254cd, b31fd47, e7c8c79, 52f045c, 0b9e19a, 6aabbb3, d2c65b6 |
| M2 (done) | ui: the stores and rules wired into the globals, context menu, pointer, threads, the handlers of the new callbacks | done 2026-11-26: the ui row (head a887b70), merge 9; 17 of its ids had no test, written by the final integration (below) | merge commit 0c5ec16, integration commits up to 9eb3b4a; the tests in 3537872 |
| M3 (done) | e2e, goldens, benchmark, helper tests on the fixture | done 2026-11-27: the e2e row (head 12e92b8), merge 10; goldens by themekit and theme-base, the benchmarks by rules and ui, the helper tests by lutris. The real-session check of the helper is L5 (final-round T-37) | merge commit 90f618b, integration commits up to 851d60f |
| M4 (done) | Integration in the order of 12.1, `make check-all` once after the last merge, the docs commit of 12.3 | done 2026-11-27 by the integrator as the lead (label p4-integrate-final): merges 1 to 10, then the 17 missing ui tests, the docs commit, this record; the gate results are in "M4 final integration" below | 3537872 (code and tests), 991ea8a (docs, the gated head), then the commit that adds this row (the record only) |

### M0 gate (the lead, worktree `.worktrees/p4`)

| Check | Result |
|---|---|
| `make JOBS=6 check-all` | CHECK-ALL PASS, all 20 steps green (check 216 s, golden 331 s, golden-api 129 s, golden-real 33 s, theme-check 23 s, release 148 s); no golden picture changed (`git status` clean after the run) |
| `python3 scripts/gen-theme-api-doc.py --check` | ok (exit 0) |
| `python3 scripts/check-docs.py --strict` | ok |
| `0005_phase4.sql` on a database built by the real runner (0001 to 0004), scratch `~/Dev/sandbox/lco-p4/p4-m0-contracts/migcheck` | applies in one transaction with foreign keys on; `PRAGMA foreign_key_check` empty; `integrity_check` ok; every old row kept in the 25 tables; tag and category ids not reused; nine epoch triggers bump; empty v4 database also takes it |

### Gate after review 1 (the lead, same worktree)

| Check | Result |
|---|---|
| `make JOBS=6 check-all` | CHECK-ALL PASS, all 20 steps green (check 178 s, golden 330 s, golden-api 129 s, golden-real 33 s, theme-check 23 s, release 42 s); no golden picture changed (`git status` clean apart from `cargo fmt` of `play.rs`, committed) |
| `python3 scripts/gen-theme-api-doc.py --check`, `python3 scripts/check-docs.py --strict` | ok |
| `bash tests/bench/isolate-guard-test.sh` (the `keep=1` case) | ok |

### Gate after review 2 (the lead, same worktree)

| Check | Result |
|---|---|
| `make JOBS=6 check-all` | CHECK-ALL PASS, all 20 steps green (check 174 s, golden 330 s, golden-api 129 s, golden-real 33 s, theme-check 24 s, release 0 s); run on the commit that held the API comments and the spec body; two spec lines were edited after it started (4.9 `Real` row cross-reference, the history and this record) |
| `python3 scripts/gen-theme-api-doc.py --check`, `python3 scripts/check-docs.py --strict` | ok, run again after the last edit |

### Gate after the completeness commit (the lead, same worktree)

| Check | Result |
|---|---|
| `make JOBS=6 check-all` | Run in two parts because `golden-api` failed once under heavy machine load (the user was working; load 6 to 13): `game-1440`, then `osk-*-1440` differed between the two renders of the twice-render check, a different picture each run, and the example `api_gallery` does not use the changed code. First part: `check`, `run-hidden-test`, `e2e`, `e2e-startup`, `e2e-library`, `e2e-themes`, `e2e-ext`, `e2e-focus`, `nested-activate`, `input-idle`, `golden` green. Second part (`LCO_GATE_STEPS` with `golden-api`, `golden-real`, `theme-check`, `release`, `install-test`, `core-readback`, `core-integration`, `api-doc`, `check-docs-strict`): all green, `golden-api` included on the rerun. Not one run of the full list in a row. No golden picture changed |
| `python3 scripts/gen-theme-api-doc.py --check`, `python3 scripts/check-docs.py --strict` | ok |

## Decisions made in M0

Each is a default the lead chose where the spec was unclear or left a choice to M0. The place in the spec is where the
text now says it.

| # | Decision | Spec place |
|---|---|---|
| M0-1 | `golden_members`: a new generated `themes/_golden-api12` reads every member added after 1.1; `_golden-api1` and `_golden-api11` stay byte for byte unchanged (the generator imports only the 1.1 structs and globals for them, from `themes/_golden-api11/members-1.1.txt`, the 1.1 snapshot written from the phase 3 `api.slint`). Not the over-built test theme of 3.5 | 7.1, 3.5 row |
| M0-2 | `Lco.api-minor` reports 2 from M0 (`vocab::API_MINOR`, `api.slint`, the generated reference). `Lco.features` does **not** gain `"organizing"` until the ui agent fills the 1.2 members (M2), so a theme cannot require a feature that does not work yet | 7 intro |
| M0-3 | The 42 new callbacks (43 before review 1: `Library.edit-field` was cut, `set-sort` and `set-limit` became `edit-sort` and `edit-limit`) are decoded into `ApiEvent` variants in M0 (a 1.2 theme's call reaches the queue); `Hub::react` ignores them (`_` arm) until the M2 handlers exist. `ui_api12_callbacks_have_handlers` is what makes M2 finish them | 7.1 "Rust side, state after M0" |
| M0-4 | The mirrors, fillers and mock tests carry the minimum: inert defaults and empty fillers; the two mock tests in `crates/lco-themes/tests/misc.rs` list 30 properties and 86 struct members as exceptions owned by themekit (`mock.rs`, M1), to be removed line by line | 7.1 |
| M0-5 | `Lco.token-color` is answered with one neutral grey for every token (`api/host.rs`); the ui agent may map the tokens Rust uses | 7.1 |
| M0-6 | `lco-base` also has `fields.rs` (`ExtFieldDecl`, `SourcePriority`, trait `ExtFieldSource`): the registry's extension input, so `lco-rules` needs no dependency on `lco-ext`. Real code, not a stub | 5.3, 12.1 |
| M0-7 | The stub `fold` is `icu_normalizer` NFC plus lowercase (the crate is already in the lock file through `url`; the workspace table declares it with `default-features = false`, `compiled_data`). The rules agent may replace it (D44). `natural_cmp` is `str::cmp`; the ignored test `digit_runs_compare_as_numbers` was removed in review 1 (code-2): the rules agent writes it with the real body, not ignored | 12.1 |
| M0-8 | `play_total_unknown(runner, store, source, playtime_hours, last_played)` (review 1, requests-5: it was `steam_reported: bool`, true for any source other than Lutris): `source` is the `play.source` of the total; a Steam game (`store` or `runner` is `steam`) is unknown unless `source` is `steam`, so a console or extension row never stands in for Steam; `masked_for_steam` is the same rule for the last-played date and `played` (requests-3); any other game is unknown when hours are not above zero (NaN and negative count as zero) and there is no last-played date | 5.5 (D76) |
| M0-9 | The registry contract (5.3): `CustomFieldDef` and `CustomKind` are in `lco-base::fields` (review 1, code-4: they were to be data's in `lco-state`, so rules could not compile against the M0 head); `StateDb::custom_field_defs()` is data's and returns them; `Registry::build(&RegistryInputs)`, `RegistryHandle::current/publish` are rules's. The app glue rebuilds the registry when it writes a custom field definition or `ExtFieldSource::generation()` changes; no new epoch table | 5.3 |
| M0-10 | `0005_phase4.sql` needs no change (verified, see the gate table); only a header comment was added | 4.2 |
| M0-11 | `theme.schema.json`: `[screens] params` (enum `organizer`, `rules`) and `[confirm]` (hex colours, `radius`, `font-size` as plain numbers: the app clamps and falls back, so a value outside the clamp is not a schema error). No other `theme.toml` key is added by revision 4 | 7.3, 4.4 |
| M0-12 | `extension.schema.json`: `protocol_min`, `[[field]] groupable`, the badge keys `tone importance scope description rule`, `maxItems` 40 fields and 20 badges, the badge key pattern and length caps, and a `list` field cannot be `filterable` or `groupable` (the schema's `if`/`then`). The host reads none of them before M1; `docs/extensions/reference.md` section 12 says so row by row | 8, 8.1 to 8.3 |
| M0-13 | Not done in M0, left to the owners named: the golden example extension for protocol 1.1 and `PROTOCOL_1_1_MIN_HOST` (ext agent and the release), the `ui-seam` branch (ui agent), the `Lco.features` entry (ui agent) | 8.3, 12.1 |
| M0-14 | `docs/themes/guide.md` got section 3.1 (API 1.2) because `check-docs.py` compares its version with `api.slint`; the rest of the docs commit of 12.3 is still to do | 12.3 |

## Decisions made in the M0 completeness commit (the lead, label p4-m0-critic-fix)

Spec 15.3 part 4 (the history file) has the table of every finding.

| # | Decision | Spec place |
|---|---|---|
| M0-15 | Id reuse with the clean-up switch off keeps the shipped default: the new game shows the old game's favourite, hidden and category links. **This knowingly shows a value the user did not set for that game** (against "never show made-up values"). Reason: the links are real rows of Lutris's own database and Lutris shows the same; the honest alternative (keep `cats_stale` set) would hide a new game from All at the default and list it as "Status unknown" with no way out before option B exists. The user decides in `{q:id-reuse}` (and Q-36); the exception is in known gap 7 | 12.5, 11, D39 |
| M0-16 | The test seam is done in M0 by the lead (no `ui-seam` branch): `testkit::key`, `Hub::host_key` (notes the device, returns false until the confirmation layer), `Device`, `HostKey`. Typed keys of `e2e.rs` use it, so `last_device` now follows `keyboard` for them | 12.1, 4.4 |
| M0-17 | Ten spike ids (five `e2e_*` winit tests and five `ui_drawn_*`) are conditional by `tests/lint/spike.ids`; the gate's id set is built without them and every replacement id is claimed in any case | 12.5, 10.6 |
| M0-18 | The PLAN phase 4 row, its Done-when bullet and `docs/final-round.md` Q-7 and Q-17 are edited in M0; the rest of the docs commit stays in M4 | 12.3 |
| M0-19 | M1 exit: rules, data and lutris commit `docs/phase4/api-<name>.md`, the lead settles them, ui starts M2 only on settled signatures | 12.1 |

## Decisions made in review 1 (the lead, label p4-m0-fix-1)

Spec 15.3 (the history file) has the table of every finding, with outcome, change and test; these are the choices that need a line here.

| # | Decision | Spec place |
|---|---|---|
| R1-1 | The Organize write-at-once surface on the game page is cut (`Field.editable`, `Field.edit-id`, `Library.edit-field` removed from `api.slint`); Organize is edited only in Properties | 6.2, 1.3, 7.2 |
| R1-2 | `Rules.set-sort(string)` and `Rules.set-limit(int)` became `edit-sort()` and `edit-limit()`: Rust opens the picker (owner `rules-sort`) and the number entry (owner `rules-limit`, 0 to 5000), so a pad needs no key it lacks | 6.10, 7.1 |
| R1-3 | `FormRow.unset` (default false) marks an unknown Organize or Lutris row: an em dash and no control position | 6.2, 7.1 |
| R1-4 | Two new filter zones, `filter-oneof` and `filter-range` (twelve zone names); chips are pointer only | 6.0, 6.7 |
| R1-5 | The guard dialog's answers: Cancel 0, Save 1, Discard 2 (two-button form: Discard 1); index 2 is gated like 1 | 7.1 |
| R1-6 | For a Steam game only the source `steam` makes the total, the last-played date and `played` known; the Lutris start shows as "Last started in Lutris: <date>" and still orders Recent | 5.5, M0-8 |
| R1-7 | `lco-ui` stays a binary crate; its benches run as `lutris-console --bench`; the cargo feature `e2e` makes the testing backend a normal dependency | 9, 10.7 |
| R1-8 | Four baseline allow files (`ignore`, `sql_format`, `write_sites`, `ui_no_db`), seeded from the tree by the gate branch; a stale line fails too | 10.1 |
| R1-9 | Under `mass_reuse` the replaced identities become `missing`, not retired; not run, so [unverified] until `identity_mass_reuse_roundtrip` | 4.7 |
| R1-10 | A failed migration leaves the console with state unavailable; no "run on v4" mode | 4.8 |
| R1-11 | `scripts/live-restore.sh` is the way back of the live round; the safety copy's marker has `keep=1` and `build_fixture.py --force` refuses it (code done and tested) | 11 L0 |
| R1-12 | Genre as a rule, group and facet field is owned by phase 5 (PLAN phase 5 row and Done-when 5 changed) | 1.3, D76, 8.1, 11 |

### Gate after review 3 (the lead, same worktree)

| Check | Result |
|---|---|
| `make JOBS=6 check-all` | CHECK-ALL PASS, all 20 steps green (check 176 s, golden 351 s, golden-api 133 s, golden-real 36 s, core-integration 96 s, theme-check 25 s); no golden picture changed (`git status` clean after the run) |
| `python3 scripts/gen-theme-api-doc.py --check`, `python3 scripts/check-docs.py --strict` | ok |
| What the run covers | `0005_phase4.sql` with `scope = 'page'` for the badge `installed` (the state tests apply it); the comment edits of `api.slint` and `lco-base`. Not run: the new tests of 10.9 "Added by review 3" (they are named and not written) |

## Decisions made in review 2 (the lead, label p4-m0-fix-2)

Spec 15.3 part 2 (the history file) has the table of every finding; these are the choices that need a line here.

| # | Decision | Spec place |
|---|---|---|
| R2-1 | `set_lutris_baseline` has no Steam rule: it writes the Lutris baseline for every game, and only `t_play`, `game_row`, `detail_of` and the sort mask a Steam total. `detail_of` is the fourth user of `play_total_unknown`; the page shows the Lutris date only in its own field `last_started_lutris` | 5.5, 12.1 ui row |
| R2-2 | One marker lookup, `find_marker(root)`: the root or its nearest parent below the passwd home that holds `.lco-fixture` | 4.9 |
| R2-3 | `cats restore` and `--identity-probe` have their own policy rules: `Real` needs only the passwd-home folder with the Lutris tables, no signature guard; `--state-db <file>` only under a marker folder; the probe is test mode only | 4.9, 4.8, 11 |
| R2-4 | Save again re-sends only text that masking left unchanged; a row that held a secret is "set, enter it again" and is never written | 4.5, 6.2, D55 |
| R2-5 | The live round migrates the user's real `state.db` 4 to 5 and the installed phase 3 console can then only read it: default is "installed console closed, install phase 4 right after"; one new question in section 11 | 4.2, 11 |
| R2-6 | A on a manage row opens its row menu (`Manage.edit`); X renames; new menu actions `managed.toggle-flag` and `managed.options`; `Manage.move` serves fields; `Manage.done` is a theme's Done control. API comments only | 6.0, 6.9, 6.12, 7.1 |
| R2-7 | Custom field creation is a four-step chain (name, type picker, options entry, commit); removing a used option asks in the confirmation window; `organizer-fields` joins the probe set (18 states, 72 renders, base-only 26) | 6.12, 10.3 |
| R2-8 | `Rules.nodes[0]` is always the root group; the Hidden view ignores filter, preset, search and tab; a tag created in the form's picker is pending until Save; X outside the four-step cycle goes to Name | 6.10, 6.6, 6.2, 5.7 |
| R2-9 | A Menu press in `props-rows` and `props-pages` counts toward rule (d); a refused `Forms.save` shows one toast per close | 4.4 |
| R2-10 | Gate: `make bench ARGS=<id>` through `tests/bench/bench.sh`, one proof line `PASS <bench-id>`, release build, load check after the build; `make check-partial MERGE=<name>`; golden real states run through `real.sh --state` and `--self-test`; the ui row of the partial list gets `e2e-ext` and `golden-real`, themekit `golden`; self-tests use `lco-base` | 9, 10.3, 10.7, 12.1 |
| R2-11 | A seventh real-app golden, `golden:real:library-badges` | 10.3, 1.2 row 3 |

## Decisions made in review 3 (the lead, label p4-m0-fix-3)

Spec 15.3 part 3 (the history file) has the table of every finding; these are the choices that need a line here.

| # | Decision | Spec place |
|---|---|---|
| R3-1 | Phase 4 lists installed games only: the list predicate adds `installed = 1`, `t_game` keeps `installed = 0` rows for key and links, there is no `core.installed` field, the badge `installed` is a page badge (`0005` changed) and the default tile set is favourite and running. Cards for uninstalled games are Later (1.3) | 5.4, 5.7, 5.8, D24, 1.3 |
| R3-2 | `it_identity_real_lutris` is two parts: `basic` at the lutris merge and `rename` (id `it_identity_real_lutris_rename`) from the data merge; `partial.txt` passes the argument | 11, 10.7 |
| R3-3 | `ExtHost::new` takes `owner` from the app-lock proof, so a console without the host lock still migrates and organizes | 4.6, 12.1 ext |
| R3-4 | Snapshots and helper backups get a three-digit sequence and are never replaced; the pre-migration copy is tmp plus rename over, never skipped | 4.8, 4.4, 4.2 |
| R3-5 | The live round starts the console with `scripts/live-run.sh` (sets `LCO_LIVE_GAME_ID`, or `none`); L1 quits the console and Lutris before L0b; the undo list gets a `games_categories` diff; restore uses the backup script's process check | 11 |
| R3-6 | The toast action is drawn and clicked by theme-base; the rule editor shares the Properties guard; the filter panel is four panes with LB/RB between them; Y is none in the Hidden view; Reset, Clear and preset Rename and Delete have pointer controls | 6.0, 6.6, 6.7, 6.10 |
| R3-7 | Gate: `owners.txt` has a crate column; real-app goldens are owned by ui (`real-states.toml`, `pending = "ui"`); one `FEATURES` variable, `ui-bench.sh` builds into `target/bench`, `--version` ends in `+e2e` and `install.sh` refuses it; `ui_confirm_guard_default_is_300` and `e2e_confirm_guard_real` | 9, 10.2, 10.3, 10.7, 12.1 |
| R3-8 | Section 11 questions carry keys `{q:<key>}` and 12.3 has a row for each (migration and runner mark added); `lint_docs_phase4` checks it | 11, 12.3 |

## Decisions made in the ui spike (the ui agent, label p4-ui-spike)

[ui-spike.md](ui-spike.md) has the evidence for each.

| # | Decision | Spec place |
|---|---|---|
| S-1 | All ten spike ids work (`expect drawn` and `pointer` under winit, a nested-compositor key at the observer with repeat, `app::build` under the testing backend): every line of `tests/lint/spike.ids` is `ok`, no 1.2 or 10.2 id is replaced | 12.5, 10.2, M0-17 |
| S-2 | Keys from the nested compositor come from libei through KWin's EIS D-Bus call on the sandbox bus (`tests/e2e/focus-client/eiinj.c`, reused from phase 3, three commands added); KWin 6.8.2 has no virtual-keyboard protocol for `wtype`, uinput is not allowed | 10.2 `e2e_confirm_real_keyboard` |
| S-3 | "Drawn" (`crate::drawn::drawn`) is: found by `accessible-label` (a `Text` is labelled by its text), visible, opacity above 0, a size, at least partly inside the window; a parent's `clip` is not checked | 10.1, 10.2 |
| S-4 | `HostKey` carries `key` (the Slint key text, `hostkeys::key_text`); the winit observer sends every press, repeats included, to `Hub::host_key` | 4.4 host input sources |
| S-5 | `app::BuildOpts.test_dirs`: unit tests build the app on the repo `themes/` and a temp user-assets folder, never on the user's own folders | 10.1 |

## Spike (M1 step 0; the lead, label p4-lead-spike)

The ui agent's spike ([ui-spike.md](ui-spike.md), decisions S-1 to S-5 above), checked by the lead and merged into
`phase4` on 2026-11-23. Scratch and logs: `~/Dev/sandbox/lco-p4/p4-lead-spike/`.

| Step | Result |
|---|---|
| Cases 1 to 3 again, from 41ae717 in a detached worktree (`.worktrees/p4-lead-spike`, removed afterwards): `tests/e2e/winit-spike.sh --bin <e2e build> --plain-bin <plain build>`, hidden | WINIT SPIKE PASS (50 s): every PASS line of ui-spike.md; the held Right came back twice with `repeat`; the negative control FAILed its five lines and the app exited 1; the plain build says `lutris-console 0.1.0` and FAILs `expect drawn` with "needs a build with --features e2e" |
| Case 4 and the spike's unit tests: `cargo test -p lco-ui -- drawn hostkeys version_line` | 16 passed, 0 failed: `ui_drawn_spike_app_build_reads_labels_and_takes_a_click`, `drawn_counts_only_what_is_on_the_screen`, `drawn_button_words`, the two `hostkeys_*`, `version_line_says_e2e_only_for_a_testing_build`, and ten older tests whose names contain "drawn" |
| Two mutations of the lead's own (reverted at once; logs in `mut/`) | `drawn` without the opacity check: `drawn_counts_only_what_is_on_the_screen` FAILED, and `ui_drawn_spike_...` FAILED with 2 "Main menu" labels (base has a transparent second one, so the check matters on the shipped theme). The test without its Up key: FAILED, the tab stays `all` (finding F1 is real) |
| F2 | the case 1 run log has 25 lines "The use of the ElementHandle API requires the presence of debug info..." (host items); `crates/lco-themes/build.rs` still calls `slint_build::compile` |
| Merge | `git merge --no-ff 41ae717` (= `phase4-ui`, the five spike commits only); the merged tree equals 41ae717 |
| `tests/lint/spike.ids` | written: ten lines `<id> ok` |
| Spec | 1.2 unchanged (no id replaced). Sections 9, 10.2 (four places), 10.8, 12.1 and 12.5 lose their [unverified] marks or say done; history 15.3 part 5 |
| `make JOBS=6 check` on the `phase4` head | pass (4 min 45 s, machine load 20 to 57 from other agents): the doc and safety scripts ok, `cargo fmt --check` and clippy `-D warnings` clean, `cargo test` 1443 passed, 0 failed, 15 ignored (the ignores were there before) |
| `make JOBS=6 e2e` on the `phase4` head | E2E PASS, the restart run PASS (90 PASS lines, no FAIL), hidden; no `~/.config/lutris`, the real `pga.db` unchanged (size and mtime) |

Not run again on the `phase4` head: `winit-spike.sh` (the merged tree equals the commit it passed on), `make check-all`, the goldens (no theme or snapshot path changed), any GPU renderer, a real keyboard or mouse.

| # | Decision | Spec place |
|---|---|---|
| SP-1 | All ten spike ids are `ok` (S-1 checked by the lead); none is replaced, so 1.2 and the replacement lists of 12.5 stay as written | 12.5, 1.2 |
| SP-2 | F2 is themekit's: compile `host.slint` with debug info, always or behind a feature that lco-ui's `e2e` turns on. Until then `expect drawn` reads theme elements only; an e2e id that reads the host's toast, safe screen or confirmation window waits for it | 10.2, 12.1 |
| SP-3 | F1 is theme-base's: `focus-on-click: false` on the key-only FocusScopes (the Library's `top-scope`, the full-size `fs` of other screens). `e2e_pointer_*` and `e2e_ways_in_pointer` need it to pass with one click | 6.5, 12.1 |
| SP-4 | `tests/e2e/winit-spike.sh` stays as the spike's proof and has no `Makefile` target until e2e-gate adds one; the e2e row's scripts take over the ten ids | 10.7 |

Hand-offs (exact text for the owners):

* e2e-gate, `Makefile` (suggested target; add `e2e-spike` to `.PHONY`):

  ```make
  # the winit spike (spec 12.5): drawn, pointer and nested-keyboard commands under winit, hidden
  e2e-spike:
  	$(CARGO) build -j $(JOBS) -p lco-ui --features e2e
  	tests/e2e/winit-spike.sh
  ```

* themekit, `crates/lco-themes/build.rs` (F2): replace `slint_build::compile("ui/host.slint").unwrap();` with
  `slint_build::compile_with_config("ui/host.slint", slint_build::CompilerConfiguration::new().with_debug_info(true)).unwrap();`,
  or put it behind a feature that lco-ui's `e2e` turns on.
* theme-base (F1): `focus-on-click: false` on key-only FocusScopes that cover clickable areas, so one click reaches
  the TouchArea under them.
* lutris: `lutris-console --version` of a `--features e2e` build prints `lutris-console 0.1.0+e2e` (`version_line`
  in `crates/lco-ui/src/main.rs`), so `scripts/install.sh` can refuse it (`install_refuses_e2e_binary`).
* e2e row: F10 and Shift+F10 as `eiinj.c` commands for `e2e_confirm_real_keyboard`; a hover test must not assume
  where the nested KWin's own pointer is when the window maps.
* ui: `pointer tile N` (needs tile labels or ids from theme-base); the five `ui_drawn_*` tests and the five
  `e2e_*` spike tests are not written, only the mechanism is proven; unit tests build the app with
  `test_dirs: Some((app::repo_roots(), tmp.join("user-assets")))` so they never read the user's folders.

## Open items

* ~~The winit spike (12.1 M1 step 0, 12.5) is not run.~~ Done and merged 2026-11-23 (section Spike): all ten spike ids exist. The seam itself is done (M0-16).
* The 42 handlers of the new callbacks (M2, ui). Until then a 1.2 theme's calls do nothing.
* Review 1 left to the owners (spec 15.3): the click target on the bottom bar's "Main menu" group (theme-base); `play_total_unknown` callers pass the new `source` argument (data, rules); the four baseline allow files and `tests/lint/ids_selftest.sh` (e2e-gate); the `e2e` cargo feature, `--bench` and the M0 spike on the winit path (ui); `scripts/live-restore.sh` (lutris); the real behaviour of a failed migration (`app_migration_failure_state_off`) and of `mass_reuse` with a `missing` mark (`identity_mass_reuse_roundtrip`) are [unverified] until those tests run.
* The mock does not write the 30 new properties and 86 new struct members yet (themekit, M1): the exceptions in `crates/lco-themes/tests/misc.rs` are the list.
* `lco-state` still has its own `LutrisFingerprint` and `lutris_fingerprint` (it has no private suffix helper, review 1, code-7); the data agent deletes them in its first commit and re-exports `lco-base`'s (12.1).
* The real `fold` and `natural_cmp` (rules, branch `phase4-base`); `core_cat_names` is not claimed before it.
* `0005` is verified without the Rust name step (`migrate_0005_names`) and without the runner change (post-step hook, `LATEST = 5`); both are the data agent's.
* A golden example extension for protocol 1.1 and the check `lco-ext check` warning on a missing `min_host` (ext).
* `docs/api.md`, README and `docs/rules-examples.md` text for phase 4, and the new questions of `docs/final-round.md`, are the docs commit of 12.3 (M4). The `PLAN.md` phase 4 row and Done-when bullet and Q-7 and Q-17 were edited in M0 (M0-18).
* Review 2 left to the owners (spec 15.3 part 2): `detail_of` and `game_row` call `lco-base` and the local `is_steam` goes (ui); the existing phase 3 e2e scripts and `real.sh` expectations change in the ui commits that break them (ui); `tests/bench/bench.sh`, `step_files.txt`, `owners.txt` per merge, `make check-partial MERGE=` (e2e-gate); `real.sh --state` and `--self-test` (themekit); `find_marker`, the CLI policy rules, `--state-db` and the four-entry dispatch (lutris); the fold-copy prune (data); `extensions/examples/` (ext); the new ids of 10.9 "Added by review 2" are named and not written.
* Review 3 left to the owners (spec 15.3 part 3): `ExtHost::new` owner change and `attach_ext_host_async` (ext, ui); `t_cat_reserved` and the `installed = 1` list predicate (rules); the `+e2e` version suffix, `real-states.toml` rows, toast and rule-editor handlers (ui); the toast action, pane switching and row controls in base and the probes (theme-base); `live-run.sh`, the sequence suffix of snapshots and backups, `install.sh` refusing `+e2e` (lutris); `FEATURES`, `ui-bench.sh`, the crate column of `owners.txt` (e2e-gate); the four `detail` uses of `lco-state` (data); the new ids of 10.9 "Added by review 3" are named and not written.
* Not verified in M0 or reviews 2 and 3: nothing was run on a real desktop; every check is hidden or headless; the new tests do not exist yet.
* Ui spike F1 (theme-base): in base the Library's full-screen `top-scope` FocusScope takes the first press while the grid has the focus (default `focus-on-click`), so the first click on a tab is eaten; the pointer ids need `focus-on-click: false` on key-only scopes ([ui-spike.md](ui-spike.md)).
* Ui spike F2 (themekit): `crates/lco-themes/build.rs` compiles `host.slint` without element debug info, so `expect drawn` cannot read the host's own toast, safe screen or confirmation window, and each search logs a debug-info message per host item; `compile_with_config(.., CompilerConfiguration::new().with_debug_info(true))` fixes both (tried, reverted).
* Ui spike F2: done by themekit in verification 1 (label p4-themekit-fix1, commit 974a54d): `build.rs` compiles `host.slint` with debug info, test `the_host_window_is_found_by_its_labels`; the e2e ids that read the host's toast, safe screen or confirmation window no longer wait for it.
* Ui spike: `tests/e2e/winit-spike.sh` has no `Makefile` target (e2e-gate's file); F10 and Shift+F10 are not yet `eiinj.c` commands (the e2e row adds them for `e2e_confirm_real_keyboard`); only the `winit-skia-software` renderer was run.
* Golden hand-off (ui verification 1, spec-1; label p4-ui-m1-fix1, 2026-11-24): `tests/golden/real/ext-consent.png` must be re-blessed before `make check-partial MERGE=ui`. `make golden-real` on `phase4-ui` (hidden): seven shots 0 px, `ext-consent` FAIL, 214648 px differ (5.8227 %). Reason: the D67 redraw of the app's confirmation window (`94bce40`: title colour, border, hint text, buttons). Who: the ui agent in its last commit (spec 10.3, D86: ui owns the real-app baselines), or the agent the lead names; it looks at the picture first (the consent text now starts about 140 px under the title). Not re-blessed by fix1, whose task does not allow it.
* Theme kit hand-off (ui verification 3, spec-5; label p4-ui-m1-fix3, 2026-11-24): `ConfirmKind` now lives in `lco_themes::host` with `action_label` and `cancel_label` ("Not now" for `overwritten-resave`), and `ConfirmView` has `cancel`. After the ui merge, themekit's `confirm_question` (`mock.rs`) can build the real view from a kind instead of copying the labels, and draw the command rows as rows. Details in [ui-m1.md](ui-m1.md), "M1 verification 3".
* Gate merge (label p4-merge-gate): `make e2e-spike` now runs `tests/e2e/winit-spike.sh` (gate row, step 2), so the first half of the line above is done.
* Gate merge, carried from [gate.md](gate.md): the full gate's `lint` (`lint_test_ids`, 574 of 603 ids have no test yet), `bench` (no harness before the rules and ui merges) and `ids` (577 ids without a proof line, and 14 allow lines that are not `permanent`) stay red until the last merge. `helper_tests_refuse_real_home` prints PASS from the lutris merge on (it needs the helper and `_guard.py`) and `bench_line_has_profile_and_load` from the ui merge on (it needs the lco-rules bench and `lutris-console --bench`); until then the owning merge's merge-ids fails.
* Gate merge: allow lines the integrator removes at the merge that removes their hit: `one_witness.allow` `lutris_fingerprint` (data's first commit), `no_discover.allow` `hidden_launch.rs` `world` (lutris), the ui lines of `ui_no_db.allow` and `write_sites.allow` (ui M2). A line whose hit is gone fails its lint, so the merge's lint-partial shows each one.
* Gate merge, for the lutris merge: on `phase4-lutris` (abd4b7c, as the gate row read it) `core_cat_create_assign`, `core_cat_rename`, `core_cat_delete` and `core_cat_unassign` are `#[ignore]` in `crates/lco-core/tests/fixture_db.rs` (spec 10.1 runs `core_*` in plain `cargo test`), and `ignore.allow` has no line for them, for `it_cat_lutris_readback` or for `lutris_reads_console_writes`, so `lint_no_ignore` fails at that merge; `it_cat_lutris_readback` needs a line with `step=core-readback` or `step=core-integration`.
* Gate merge, flaky steps outside the gate's files: `golden-api` (the on-screen keyboard caret of `osk-*-1440` blinks between the two renders; fixed on `phase4-themekit` by 7b7d2cf, reduced motion in the gallery, which comes in at merge 3); `check` (`lco-desktop` `private_bus::real_code_paths_against_stand_in_services`, a race in `RealPower::perform` of `crates/lco-desktop/src/power.rs`, in the tree since h4; the lutris row owns the folder); `e2e-themes` t1 under load (the 5 s `lco-theme` validator limit) and `e2e-library` (`row3.png` taken without `wait settle`), both ui's scripts.
* Gate merge, not verified until later merges: `bench.sh` with a real harness and `ui-bench.sh --build`, `--run` and `--list` (rules and ui); the `core-integration:basic` path (lutris's `run.sh` must read `LCO_IT_PART`); the golden and e2e runners of `run-id.sh` (their scripts and state files arrive with themekit, theme-base, ui and e2e). When the e2e row's scripts arrive, the `e2e-phase4` line of `tests/gate/step_files.txt` needs the app's crates. The phase 3 scripts other rows own still take their folder without `pwd -P` and probably fail when run from `~/Dev` (ui, themekit, lutris; the gate runs from `~`).
* Gate merge: the three api files say `lint_api_sigs_match` "checks every non-comment line"; since spec 12.1 M1 exit (gate note 12) it compares whole items. Their owners change that sentence before the lead settles them.
* Base merge (label p4-merge-base): the line "The real `fold` and `natural_cmp` (rules, branch `phase4-base`); `core_cat_names` is not claimed before it" is done: both are in `phase4`, and `core_cat_names` and `core_play_unknown_predicate` pass in merge-ids.
* Base merge, for the lutris merge: `core_cat_names` is split (base.md note 3, "Merge 2: base" below); the new id `core_cat_name_rules` has the row `core_cat_name_rules lutris lco-core` in `tests/gate/owners.txt`. On `phase4-lutris` (abd4b7c) that test is `name_rules_texts` in `crates/lco-core/src/categories_tests.rs`, so merge-ids of `make check-partial MERGE=lutris` reports `core_cat_name_rules` as matching no test until the test is renamed. Its body already covers the 10.1 bullet (the 6.3 texts, `.hidden`, `builtin_names()`, `RESERVED_FOLDS`, 60 and 61 characters, empty, tab and NBSP); its comment that the fold cases "of core_cat_names run in lco-base" stays true.
* Base merge, for the data merge: D19 says one normalisation for category, tag and status names and enum options, and there are two copies: `lco_core::categories::{normalize_name, check_name}` (lutris, L1-8 in lutris.md) and `lco_state::names::{normalize_name, check_name}` (data, on `phase4-data` b791d08). The data integrator checks that they give the same answers, or moves them to one place (the lutris row's proposal is a `names` module in `lco-base`; that changes `lco-base`'s API and was not done here).
* Base merge, for the rules merge: base.md note 6 (list `FOLD_VERSION` in `docs/phase4/api-rules.md`) was not applied. `lint_api_sigs_match` checks the Rust blocks of api-rules.md against `lco-rules` and `lco-core` only, so an `lco-base` item there fails the lint; a mention in prose is fine. `FOLD_VERSION` is in D44 and 12.5.
* Base merge: `fold_is_closed_over_case_and_form` (lco-base) compares the fold with Rust's own case tables (Unicode 17.0 in rustc 1.99.1). A toolchain with a newer Unicode can fail it with no code change; that is a real fold gap, fixed by a newer `unicase` and a new `FOLD_VERSION`, not by changing the test.
* Base merge: the comment of step d in `docs/state-db/0005_phase4.sql` still says "the version of the pinned fold crate". Not changed: `lco-state` embeds the file as the migration (`include_str!` on `phase4-data`), so a comment edit changes the migration text; the spec (4.2, D44) says what is stored.
* Base merge: the `private_bus` race of `lco-desktop` (under "Gate merge, flaky steps" above) did not show in this merge's `check` step; nothing changed there.
* Themekit merge (label p4-merge-themekit): the line "The mock does not write the 30 new properties and 86 new struct members yet" is done (the exception lines of `misc.rs` are gone; `theme_mock_touched_nondefault` ok in merge-ids). The `golden-api` flake of the gate-merge line is fixed in `phase4` now (7b7d2cf): `golden-api` was green in both runs of this merge (load 2 to 3; not re-run under heavy load here). The golden runner of `run-id.sh` works: merge-ids ran the four `golden_*` script ids through `run.sh --self-test`.
* Themekit merge: from this merge on, `cargo test -p lco-themes` (and `cargo test --workspace`) **fails outside `make check-partial`** on the five `probe.rs` tests (`probe_*`, the tab and picker script tests: "pending theme-base") until theme-base removes `[probe_tests]` from `tests/golden/states.toml`; a row that runs it by hand sets `GOLDEN_ALLOW_PENDING=1`. The full gate's `check` step fails the same way until then (by design, 12.1 M1); inside check-partial they print SKIP and pass.
* Themekit merge, pending: the 18 probe states (90 pairs: 16 states `pending = "theme-base"`, `confirm-delete-category` and `confirm-command` `pending = "ui-confirm"`), five negative controls (`library-tabs-many`, `library-focus-wine`, `add-to-category-long`, `badges-tile` on theme-base, `confirm-command` on ui-confirm), the 26 base-only states (no `states-base.toml` yet), and the seven `real-states.toml` rows (placeholders that pass the schema only, `pending = "ui"`). The full gate fails on each until its owner removes the mark.
* Themekit merge, for the theme-base merge (themekit.md notes s1-6, s2-3, v1-2, v2-3, v3-3): write the baselines with `tests/golden/run.sh --update --theme <t>` and look at `target/golden/update-sheet.png`; `tests/golden/states-base.toml` with the 26 base-only rows (the seven of the schema comment of `states.toml`, `properties-overwritten-prompt` with `confirm = true` and `pending = "ui-confirm"`; `confirm-over-hostile` with `themes = ["_test-hostile"]`, case `confirm-open`, `confirm = true`, `pending = "ui-confirm"` and `[regions.hint-bar] rect._test-hostile`; `text-entry-long` with `without = { flags = ["no-before-cursor"] }`; a hide-toast state with `flags = ["hide-toast"]`); re-measure the base rectangles there and add the probes'; remove `[probe_tests]` in the commit that makes the probe ids pass, the `pending = "theme-base"` and the two `control_pending = "theme-base"` marks (and those of `library-focus-wine` once the runner glyph art `themes/base/icons/runner-<id>.svg` is drawn, and `library-tabs-many`); measure `picker-focus-last` on the `add-to-category-long` picture after 40 Down; wrap long info rows (the no-helper cause, the Steam note); then `tests/golden/states.py strict --write`. `UPDATED.txt` keeps every run's pairs until `run.sh --clear-updated`; the theme-base integrator signs the list and empties it.
* Themekit merge, for the ui merge (themekit.md notes s1-5, s2-1, v1-1, v2-1, v3 open item): `crates/lco-themes/src/host.rs` re-exports `confirm_style` and its constants from `manifest.rs` and drops its own copy; the app and `cmd_dev` of `lco-theme.rs` call `mgr.set_confirm_hook(..)` (until then the app does not use the `[confirm]` style the manager reads); `ThemeHost::confirm` takes a cancel label (`confirm-cancel` in `host.slint`, "Not now" for the overwritten-resave question) and `cmd_dev` passes `q.cancel`; the one `host.confirm(..)` call in `cmd_dev` moves to `ConfirmKind` and rows, `confirm-buttons` and `confirm-cursor-row` are measured and the `ui-confirm` marks removed; `theme_api11_falls_back` (c) uses `ThemeManager::params_pages()`; the `drawn.rs` module comment says the host has debug info (F2 is done); the seven `real-states.toml` rows, their scripts, regions, `without` tables and baselines; `game_row` in `hub.rs` gives a Steam game -1, "Last started in Lutris: <date>" and the subtitle "Steam" (5.5; the mock already does).
* Themekit merge, the user's report of 2026-11-23 (6.6, 15.1 item A): the mock draws the "Hidden games (n)" row (greyed with "No games are hidden" at 0), the hide toast that says where the game went, and closes the menu after Hide or Unhide; the real app's version is ui's (`ui_hide_toast_says_where`, `ui_hide_closes_menu_refocus`, `ui_main_menu_hidden_row`) and is not in `phase4` yet. Nothing in the real app was checked at this merge.
* Themekit merge: `probe_input_contract` does not yet cover the Reset/Clear and preset controls, right-click on Properties, pair, rule and organizer rows, LB with a dirty rule editor on Orbit and Blades, the `hidden` root only when n > 0, the AP-9 creation rows, the Home shelf case of the roots looks, and the zones `tabs`, `buttons`, `picker`, `gear`, `form`, `list` and `page` in the walk (themekit.md, step 2 deviations); theme-base or ui adds them with the labels and handlers they own.
* Themekit merge: the api goldens `game-1080` and `game-1440` still hold an old skeleton-shimmer phase behind their moved ignore boxes (TK-27); the integrator of a later merge that re-blesses may re-bless them with the static frame and drop the two box lines of `tests/golden/api/ignore.txt` (not done here). The `osk-*-1440` boxes are off the caret, harmless since the gallery draws with reduced motion.
* Themekit merge: `_golden-api1` and `_golden-api12` fail `lco-theme screens --require 1.2` and get the `nav-zone` warning (they draw no route or layer and write no zone); `make theme-check` runs `screens --require 1.2` on base and the `_probe-*` folders only, so the gate is not affected.
* Themekit merge: the `golden` step now takes 752 to 777 s (336 s at the gate merge): every scenario is rendered twice and the self-tests run first (10.3). `tests/golden/run.sh`, `real.sh` and `api.sh` still take their folder with plain `pwd`, not `pwd -P` (the gate-merge line about `~/Dev`); not run from `~/Dev` here.
* Themekit merge: the `private_bus` race of `lco-desktop` (gate-merge line) showed in run 1 of this merge (`Err(Busy)` from `p.perform(PowerAction::Restart)`, `crates/lco-desktop/tests/private_bus.rs:535`) and passed in run 2; the merge changed nothing there (lutris owns the folder). When it fails, cargo stops at `lco-desktop`, so the crates after it are not tested in that run.
* Themekit merge: `tests/lint/write_sites.allow` has a new `permanent` line for `crates/lco-themes/src/mock.rs` `properties_form` (the mock's no-helper row names `lco_lutris_helper.py` as text; commit 1f41524).
* Themekit merge: the mock's Status submenu ids (`status.<id>`, `status.clear`) are its own; the app's are ui's. `UPDATED.txt`'s kept before pictures live per worktree (`target/golden/update-before/`); an integrator signing in another worktree gets them from git (TK-45, TK-49).
* Lutris merge (label p4-merge-lutris): the line "Gate merge, for the lutris merge" is done: `tests/lint/ignore.allow` has `step=core-readback` lines for the six readback tests of `fixture_db.rs` (`it_cat_lutris_readback` and `lutris_reads_console_writes` among them), and `lint_no_ignore` passes. The line "Base merge, for the lutris merge" is done: the test is renamed `core_cat_name_rules` (216d5f7) and passes in merge-ids. The `no_discover.allow` line of "Gate merge: allow lines the integrator removes" is gone (the row removed it, 2a55365; the file holds its header). `core_yaml_watch_tick` and `core_cat_id_never_reused` exist and pass in merge-ids (the row's Verification 1), so the row's older open items about them are closed.
* Lutris merge, for the ui merge (lutris.md, notes for ui): (1) every `Ok` of a `Writer` category write may carry `check_failed`; on `Some`, do the state.db side as for `None` (`Deleted` kept for the 10 s Undo, the D46 rules rewrite after `merge`, the F2 row update after a `remove_game` with `category_deleted`, the new name after `Renamed::Done`, the Undo's `lutris_id`), then the toast "changed outside the console, reloaded" and `Library::reload`; a pattern on `Renamed::Done { name, lutris_name }` needs `..`; `Removed` is no longer `Copy`. (2) `clean_stale_categories` needs no own `snapshot` call (L1-9; spec 12.1 says so now). (3) Wire one `yaml_watch::SaveWatch` into Properties and the 2 s tick (`remember` after `apply`, `changed` then `judge` on the worker, `check_now` on page open and before a launch, `forget` after `restore`); until then the D55 prompt is not in the app. (4) The Lutris-open line: `BusThenProc::new(lco_desktop::lutris::lutris_on_session_bus)` as a `Box<dyn LutrisProbe>` (`FixedProbe` in the fake world), polled every 5 s on a worker while a Lutris page is open. (5) `real_world` in `crates/lco-ui/src/main.rs` still calls `LutrisPaths::discover()`; it should call `lco_core::policy::discover_paths(test)` (an `Err` in test mode is the demo fallback, policy `Off`). (6) `desktop.rs`, `hub.rs` and `hub_ext.rs` may keep `backup_dir_for(&paths)`; where the `WritePolicy` is at hand, `policy.backup_dir()`. (7) The Properties page calls the helper off the UI thread ("Saving...", then "Taking longer than usual" after 3 s); `Timeout { committing: false }` is "Lutris options did not answer, nothing was changed", `Timeout { committing: true }` says the save is still finishing; the `properties_edit` rows come from `EditRow::from_apply` and `from_restore`; `reconcile_journal` runs at start only on a real, accepted library (D70), and again for one game when its Properties opens and its key was `live`.
* Lutris merge, the setting `lutris_python` (4.4) is not in `Config` yet and 12.1 names no owner. The lead's choice: the ui row adds it with the Properties page (one `Config` field in `lco-core`, like `clean_stale_categories`) and passes it to `HelperCmd::installed(Some(path))`; `--check-helper` takes `--python <path>` instead, because it runs before the config is loaded (L2-13).
* Lutris merge, for the data merge: `tests/integration-core/identity-real-lutris.sh rename` is a stub that prints `FAIL it_identity_real_lutris_rename` and exits 2 until data writes `part_rename`, so the data merge's `core-integration` (whole script, `LCO_IT_PART=all`) fails until then. `lco-state` still has its own `lutris_fingerprint`, and `--identity-probe` and the identity scan use it, not `lco_base::ident` (D53; the open item above). The registry (state.db) half of 4.3 has no test yet: the same registry row after the delete's Undo and "after 10 s the row is gone" (`core_cat_delete_undo` tests only pga.db), the pending row of `core_cat_prune_race` and `reconcile_remove_last_member_stays_pending`, and the registry row of `core_cat_create_and_assign_undo` (data or ui).
* Lutris merge, for the e2e-gate (the e2e merge): no gate step runs `tests/live/selftest.sh`: the `live_*` ids are exempt by prefix and `check_real_ymls_shapes` has no prefix of 10.6, so the hidden tests of the live scripts run only by hand. This merge ran them once (all seven PASS, below). A gate step or a `make` target for them is the gate owner's call.
* Lutris merge, left by the row and not re-checked here: the policy mutant m8 of step 1 survived and its text was lost (lutris.md step 1); the known window L2-2 (the helper closes a journal `begin` before the console writes its `properties_edit` row, so a crash between the two loses that one row; the backup and the journal line stay); the immutable state.db read of `cats restore` can race with a console that starts during the read (V1-2, accepted); the cost of the watch on the app's tick is not measured; exit 3 of `cats restore` is tested on the CLI report only, not end to end; a real Lutris holding pga.db past the 5 s busy timeout right after a commit is simulated with a second connection only; the live scripts have never run on real data.
* Lutris merge: `docs/phase4/api-lutris.md` is settled at e7c8c79 (12.1 M1 exit), so `lint_api_sigs_match` now checks its 222 items; a change to a listed signature needs a note to the lead and the ui agent and a new "Settled" line. `docs/phase4/lutris.md` step 1 still names the test `name_rules_texts` (renamed at this merge; the row's file, left as it is).
* Data merge (label p4-merge-data): done and closed by this merge: the line "`lco-state` still has its own `LutrisFingerprint` and `lutris_fingerprint`" (re-exported from `lco-base` since the row's a8baebb; the `one_witness.allow` line is removed, `lint_one_witness` passes); "`0005` is verified without the Rust name step ... and without the runner change" (`migrate_0005_names`, the post-step hook and `LATEST = 5` are in, the `state_migration_*` and `migrate_*` ids pass in merge-ids); the review-1 item "`mass_reuse` with a `missing` mark ... [unverified]" (`identity_mass_reuse_roundtrip` passes) and the review-1 "real behaviour of a failed migration" for the data half (`state_migration_failure_rolls_back`; `app_migration_failure_state_off` is ui's); review 2's fold-copy prune and review 3's four `detail` uses; "Base merge, for the data merge" (the two copies of the D19 rules give the same answers: `name_rules_match_lco_core`, below); "Lutris merge, for the data merge" (`part_rename` is written and `it_identity_real_lutris_rename` passes in core-integration and merge-ids; the registry half of 4.3 is tested by `reconcile_skips_deleted_during_undo`, which keeps the same row through the delete's Undo and purges it after the 10 s, and `reconcile_remove_last_member_stays_pending`; the registry row of `core_cat_create_and_assign_undo` is the ui's, below). No caller of `play_total_unknown` exists in `lco-state`, so review 1's "callers pass the new `source` argument" has no data part.
* Data merge, the lead's answer to data.md note 10 (the single-load mass-vanish lock): when 3 or more of 5 categories are really deleted in Lutris while the console is closed, the 4.5 guard fires at every later load, the toast repeats and new Lutris categories get no row and no tab, for good. The spec's text asks for this and the code follows it at this merge. **The way out the lead chooses** is the stable-set rule: `reconcile_console_categories` accepts the vanish once the same set of pga category ids (reserved names left out) has been seen on 3 loads in a row over at least 24 h (one `kv` row: a hash of the sorted ids, the count and the first time; reset by any load that is not a mass vanish), then reconciles as usual, so the vanished rows are only marked `gone-in-lutris` and deleted on their own clock. It needs no schema, ui or theme change and a broken read does not stay the same for a day; an "Accept" action on the toast was the other proposal and needs ui and theme work. Not built here: it is data's code (`crates/lco-state/src/category.rs`) with a new 4.5 test id, `reconcile_mass_vanish_accepted_when_stable` (with its `owners.txt` row and the 4.5 text in the same commit, else merge-ids fails on an id with no test). Owner: a data fix round before the ui merge, else the ui merge's integrator.
* Data merge, data.md note 13 (the lutris row's code): step 2 of "Add game to category" (spec 4.3, now with the note's text) must not adopt a fold match that a live twin's registry row holds with the same exact text. `lco_core::categories::find_category` still adopts it. The lead's choice for the fix: a `CatRef` field with the `(lutris_id, lutris_name)` pairs that other live registry rows hold (the ui fills it from `console_categories()`), empty by default so today's callers keep their behaviour; it changes the settled `api-lutris.md` (`CatRef` is listed whole), so it needs a new "Settled" line. Test: a core test with twins `Café` (id 12, live registry row A) and `CAFÉ` (id 13 pruned, row B): adding a game to B makes a new `CAFÉ` row and leaves 12 alone. Owner: a lutris fix round, else the ui merge's integrator. Until then the game lands in A's pga category and `StateDb::set_category_lutris` refuses to store id 12 on B (`Error::Invalid`), so the registry stays right and only the Lutris link is wrong; it needs two Lutris categories that differ only by case or Unicode form, one of them pruned.
* Data merge, for the ui merge (data.md hand-offs): `AppLock::take` and `applock::enforce(true)` in `main.rs` ("Lutris Console is already running." on `Ok(None)`); show `take_name_merge`, `take_fold_notice` (`FoldNotice::text()`) and an open that returns `Error::MigrationFailed` (4.8, state unavailable); under `identity::mass_reuse(&plan)` replace the h3 toast that `crates/lco-ui/src/identity.rs` feeds through `stale_blocked` from `Plan.replaced` (DA-14) with the notice of 4.7 (d), and skip that load's reconcile; call `reconcile_console_categories(pga, accepted, mass_reuse, now)` after every load and show `Reconcile.toast`; `purge_deleted_categories` at the end of each 10 s Undo and at start; the `check_*` functions for live text entry; `LutrisFacts` for the default and Hidden views and the "Status unknown" note; bump `identity_gen` when `Plan.wrote` is true, after the whole plan is applied (the lco-ext host scan, `scan_plan` then `apply_ops` in slices, gets it from `scan_plan`), and after `clear_cats_stale` (spec 5.4, the lead's answer at this merge), and write the ui half of `rules_identity_epoch_bumps_on_wrote` (RU-11 on `phase4-rules`); callers of `undo_delete_status` and `undo_delete_custom_field` use the id they return, and the field registry is rebuilt after a field Undo; the registry row of the create-and-assign Undo (`core_cat_create_and_assign_undo` tests only pga.db).
* Data merge, for the ext merge: `ExtHost::new` takes `owner` from `lco_state::applock::held()` (R3-3); `StateDb::open_no_migrate` returns `Error::NeedsOwner` (same text as before) for an older file.
* Data merge, kept from the row: the runner fails a migration on any `PRAGMA foreign_key_check` row in the whole file (DA-1), so a real file with an old orphan row would fail 0005 at every start and leave state unavailable (final-round item below); option B of D39 (the id-reuse dialog) is not built; the step-d comment of `docs/state-db/0005_phase4.sql` still says "the pinned fold crate" (base-merge line; the file is the migration's text). Two equivalent changes the row did not count as proof (x19, which the unique index on `name_fold` refuses; the two-loads half of the delete rule, which the 7 days from the first missed load imply), and one at this merge: `name_rules_match_lco_core` cannot see lco-core's `builtin_names()` dropped from its check, because every built-in title folds to a `RESERVED_FOLDS` entry.
* Data merge: `docs/phase4/api-data.md` is settled at 52f045c (12.1 M1 exit); `lint_api_sigs_match` checks its 174 items (396 with api-lutris.md) and failed when one was changed (`LOCK_FILE` as `"app.lck"`: "not in the source of lco-state byte for byte"; put back). `docs/phase4/api-data.md` and `data.md` name the row's generator in its scratch (`p4-data-fix3/gen_api.py`); a change to a listed signature needs a new "Settled" line.
* Rules merge (label p4-merge-rules): closed by this merge: the row's open items "`tests/lint/one_witness.sh` and `no_sql_format.sh` fail" (settled at the data merge; both PASS in this merge's lint-partial), "`make check-partial MERGE=rules` was not run" (run here, green), RU-5 (the lead follows 6.10: an empty `in`, `has_all` or `has_none` list is the error `EmptyList`, code changed at 6f07ab2), contract note 1 and 15 (`ExtFieldDecl.ext_name`: not added, the caller passes the extension's name; record "Merge 6: rules") and the settling of `api-rules.md` (12.1 M1 exit, dd50f19).
* Rules merge, for the ui merge (rules.md note 8; ui's file): `crates/lco-ui/src/hub.rs` `view_games` still reverses the list of `view_games_asc()` when `sort_desc`; with the merged `lco-core` sort (unknown last) a descending Playtime or Last played sort now shows the games whose time is unknown (Steam games) **first**, against D15 and `core_sort_playtime_steam_unknown_last`. No gate step sees it (e2e-library passed). The ui sorts with `lco_core::sort::sort_games_in(&mut v, self.sort_mode(), self.sort_desc)` in the Library and the Hidden view, and a search sorts its input that way before `search::filter`; `phase4-ui` (abe11f3) still has the `reverse()`. The ui merge needs a test that a descending Playtime sort keeps a Steam game last.
* Rules merge, for the ui merge (rules.md hand-offs): the `lco-query` thread (`prepare`, then `run`/`count`/`groups`/`facets`; after a table build only the newest queued request runs, the loop `play_build_with_queries_arriving` times; `TooSlow` and `Error::BuildTooSlow` keep the previous result and show "This rule is too slow"); groups use `CacheKey::with_part` and read `Grouped.more`; the field lists are not sorted again; the operator picker lists `editor_ops(def)`, never `FieldDef.ops`, and a stored leaf whose operator it does not offer is read-only (6.10); `view` gets the same `ext_name` closure as `rule_fields` (the registry holds no extension name); the field picker groups by `Ns::group_label()`; the Hidden view sorts with `run_hidden_sorted` after `refresh`; `rules_identity_epoch_bumps_on_wrote` stays partial until `lco-library` bumps `identity_gen` after a scan whose `Plan.wrote` is true and after `clear_cats_stale` (5.4).
* Rules merge, kept from the row: `pga_rebuild` has about 1 ms of headroom (3.92 ms against 5 in this merge's merge-ids, load 2.8); not measured: the pga copy and the `t_play` plus field build on the user's real library (user data is not read), a build that really runs over 2 s (only a hand clock), and how long the copy's read lock makes a Lutris write wait under Lutris's rollback journal (RU-14). Two equivalent mutants are recorded in rules.md (the stale gate on the category group value, the day part of the cache key).
* Rules merge: `docs/phase4/api-rules.md` is settled at 1fb53ba (12.1 M1 exit), regenerated on the merged tree by `~/Dev/sandbox/lco-p4/p4-merge-rules/gen_api.py` (the row's generator pointed at `.worktrees/p4`; its completeness check exits 1 on a public item of `lco-rules` that is not in the file); `api-data.md` and `api-lutris.md` carry the same settled line. `lint_api_sigs_match` checks 630 items of the three; a change to a listed signature needs a note to the lead and the ui agent, a new run of the generator and a new "Settled" line.
* Ext merge (label p4-merge-ext): done and closed by this merge: the line "A golden example extension for protocol 1.1 and the check `lco-ext check` warning on a missing `min_host` (ext)" (`extensions/examples/hello-rules`, `ext_check_warns_min_host_low` passes in merge-ids); the ext halves of review 2 (`extensions/examples/`) and review 3 (`ExtHost::new` takes the schema owner from the app lock); "Data merge, for the ext merge" (`ExtHost::new` asks `applock::may_own_schema()`, which is `held()` once the check is on, X-9; spec 4.6 says so). The ui halves stay below.
* Ext merge, for the ui merge (ext.md "Open items (hand-offs)", all verifications): set `HostConfig.shared_state` from the app's connection in `attach_ext_host_async` and keep it when the host is off; `select_game_ticketed` and `answer_is_current` for the selection's metadata (`ExtBg::Meta`); pass the job's cancel flag to `dynamic_actions_cancellable`; build the Details fields from `typed::value`; build the confirmation window from `ExtQuestion` (consent, remove, action, prompt; a `confirm` prompt's payload has `choices: []` and `default: null`, its buttons come from `ExtQuestion::prompt` only) and drop the separate "by" line of `hub_ext.rs` `consent_body` then; ask before a setting change when `FormRow.asks_confirm`; turn each `ExtBadge` into the rules' `BadgeSpec` (`enabled = true`, `rule = Some(rule.to_string())`) next to the core badges; read `ext_fields`, `source_priorities`, `ext_badges` and the actions again on `ExtensionsChanged` and whenever `generation()` moves (another process's `lco-ext enable` or `disable` now moves it, X-18). The rules merge's `ext_name` closure is built from the same manifests. None of this is in the app yet, so the Group menu, extension badges, the questions in the window and the reaction to another process are not seen in the real app.
* Ext merge, kept from the row: the error path of the plain-text check in `manifest.rs` `extra_rules` says `/badges/<i>/label` and `/panels/<i>/title` while the TOML tables are `[[badge]]` and `[[panel]]` (a diagnostic path only, from phase 3, da46774); no test covers the log levels of `store_answer`; the origin-change path of `forget_host_data` deletes the same `field_value` rows as remove but has no test of its own; that delete is one statement next to `StateDb::ext_forget_all`, not in its transaction (if the data owner wants one transaction, `ext_forget_all` can take `DELETE FROM field_value WHERE source=?1 AND override=0`); the Details status of an extension that needs setup still says "the extension is off; showing the saved value"; the race `rebuild_lock` closes is covered by a concurrency test, not a reproduced stale publish; `PROTOCOL_1_1_MIN_HOST` is "0.1.0" until the release (the M0 final-round line).
* Ext merge: a tier and the core `controller_support` chip are stored as their lower-case key ("gold"), and `lco-rules` compares the stored text exactly; the words a facet, a group header or the rule editor shows for such a value were not checked at this merge (the ui and rules rows' labels).
* Ext merge: `lco-rules` is now a dev-dependency of `lco-ext` (tests only, for `details_ranking_matches_lco_rules_best_value` and `rules_best`); the library still does not depend on it (5.3). A later change of either order fails that test, so change both or neither.
* Theme-base merge (label p4-merge-theme-base): closed by this merge: the themekit merge's line "for the theme-base merge" (`states-base.toml` with its 26 rows, the baselines of base and the four probes, `[probe_tests]` and the `theme-base` pending marks removed, `picker-focus-last` measured, `strict.txt`; the integrator signed `UPDATED.txt` and emptied it: 104 pairs, `text-entry-long` signed again after its re-bless); in the themekit line on `probe_input_contract`, "LB with a dirty rule editor on Orbit and Blades" and "the Home shelf case of the roots looks" (the new `contract_roots`); the row's own open items that later steps did (runner glyphs and `theme_runner_glyphs_complete`, `themes/_test-hostile`, the extensions host-note banner, the Organize fields on Details, the probes' Hidden-view runner mark) and its note to themekit on the mock's Save and "Add variable" rows (done here, 1dbf6ed).
* Theme-base merge, for the ui merge (theme-base.md notes s1-1, s2-3, v1-4, v2-3, v2-4, v3-1, TB-1; ui's files): (a) `"categories"` in `REACHABLE_ROUTES` (`crates/lco-ui/src/api/nav.rs`) and `NAV_REACHABLE_ROUTES` (`crates/lco-themes/src/manifest.rs`), and the field `lb_rb` of `NavSpec` read by `hints_for` (6.0, the key the lead chose at this merge); until then `lco-theme check` warns `nav-root-unreachable` for base and the probes, the real app logs "the theme's nav root for route 'categories' is not shown", and `tests/golden/real/theme-picker.png` shows "warnings (1)" on Base (re-bless it then); (b) `"organizing"` in `Lco.features` in the same commit as the handlers of `LibrarySelectTabId`, `LibrarySelectIn`, `PickerPickId`, `PickerToggleId`, `FormsSetPageId`, `ToastsActivate` and `FormsResetRow` and the 1.2 badge fields (scope, importance); base calls the 1.1 index callbacks until then (TB-1); (c) `Form.page-icons` "dirty" on a page with dirty rows; (d) a delete of a rule node removes the node with its whole subtree in one rewrite of `Rules.nodes` (`ui_focus_after_rule_delete`; `ui_focus_save_row_disabled` for both cases of TB-26); (e) `Library.selected.fields` entries with `group = "organize"`, an unset one with state "unknown"; (f) `Picker.selected` set to the new row's index when "New category..." and OK reopen add-to-category (the themes follow it, TB-31; `crates/lco-ui/src/api/fill.rs` sends the default only); (g) the toast and kept focus of `theme_api11_falls_back` (b) and (c) (suggested id `ui_params_pages_fallback_toast`); (h) bless the four `ui-confirm` states and measure `rect._test-hostile` of `hint-bar` (base's bar is used, `[0, 655, 1280, 720]`); (i) the user's report: the main menu's "Hidden games (n)" row (`nav.hidden`), the hide toast that says where the game went (the themes draw `ToastStack.max-w` wide) and the menu closing after Hide/Unhide are the app's side and are checked at the ui merge.
* Theme-base merge, for the e2e merge: tests can find a game tile by its label "Tile: <game name>" (7.3).
* Theme-base merge, suggestions to themekit's harness that no row took (theme-base.md v1-3): the `form-dirty` mock could fill `Form.page-icons` "dirty"; a flat variant of the library states would show base's `Card` badges (all library states are grouped); the `Badges12` unknown key could rank about 95 so base's two slots show its plain pill. The themekit line on `probe_input_contract` stays open for the rest (Reset/Clear and preset controls, right-click on Properties, pair, rule and organizer rows, the `hidden` root only when n > 0, the AP-9 rows, the zones `tabs`, `buttons`, `picker`, `gear`, `form`, `list`, `page` in the walk); theme-base's own tests (`theme_base_pointer_controls_reset_clear_rename_delete`, `theme_base_hover_selects_a_tile_and_right_click_opens_its_menu`, `theme_base_zone_walk_covers_every_zone`) cover part of it under other names.
* Theme-base merge, kept from the row (known limits): `Look.root-index` and `RootKeys.index` look at the first eight roots only; on Handheld and Blades the mark inset at the top right of the focused grouped tile covers the tile's favourite star (stand-in looks, L7); a runner chip longer than a grouped tile is elided; on the probe pages and in the base Properties list the last row is clipped by the scroll viewport; the scroll track of an empty library is covered only by the golden `library-empty-filtered`; `lco-theme conformance` on `themes/_test-hostile` times out after 120 s (it calls callbacks every frame; `theme-check` does not run it); the game page shows at most three rows (six Organize fields) at 720p; a rule-node Undo that removes another subtree of the same size while the focus stays on the menu's node is taken as that node's delete; a Presets header row that leaves and comes back with no key between brings the focus back to it; after "New category..." and OK the picker reopens on row 0 until ui sets `Picker.selected`.
* Theme-base merge, the analyzer (a400fb7): a theme whose errors are all in its entry file is no longer probed screen by screen, so its report lists only the entry's errors (a broken screen next to a broken entry shows after the entry is fixed). A broken screen of a child of base is still probed: about 10 s in a debug build (1.6 s in release), over the child validator's 5 s, so such a theme is refused for a timeout in debug runs only.
* Theme-base merge, the gate's length: with the 104 state pairs rendered twice, `golden` took 1788 s and `merge-ids` 1188 s in run 1 (the whole partial gate about 64 min).
* Ui merge (label p4-merge-ui): closed by this merge. From the themekit merge's line "for the ui merge": `host.rs`
  re-exports the one `[confirm]` reading of `manifest.rs` and its copy is gone. The manager now hands the style to its
  host at every show, reload and revert, in place of a `set_confirm_hook` call in the app and in `cmd_dev`, so no
  caller can forget it (7aa49b6; the hook stays for observers). Also from that line: the cancel label and
  `ConfirmKind` with rows in `cmd_dev`, `confirm-buttons` and `confirm-cursor-row` measured and the `ui-confirm`
  marks removed (e421769), and the `drawn.rs` comment (9ef4c9a). The row had already done the rest of that line:
  `theme_api11_falls_back` (c), the seven real states, and `game_row` for a Steam game. From the theme-base merge's
  line: (a), with `tests/golden/real/theme-picker.png` re-blessed without "warnings (1)" (1d2beee); (h), made in
  e421769 and redrawn in each look's colours in 7aa49b6; (i), checked in a hidden run ("Merge 9: ui"). From the rules
  merge's note 8: the descending sort keeps unknown times last (e226df6, test `ui_sort_desc_keeps_unknown_last`).
* Ui merge, not built, assigned to "the ui merge's integrator" if no fix round came first. Data merge, data.md note
  10: the stable-set rule for the mass-vanish lock, with its new id `reconcile_mass_vanish_accepted_when_stable`.
  Data merge, data.md note 13: the `CatRef` field for a fold twin's held id, in `lco-core` `find_category`. Both are
  code in other rows' crates, with a new spec id or a change to the settled `api-lutris.md`. This merge's step was
  the merge and its gate, so they go to the next fix round of the data and lutris rows. Until then, the two
  limitations described in those lines still hold: after a mass vanish of 3 or more of 5 linked categories, the
  guard fires at every load; and in the twin case, adding a game links it to the wrong Lutris category.
* Ui merge, hand-offs of earlier merges that the ui row did not build (no code found for them on the merged tree;
  the ui row's next round). From the data merge: show `take_name_merge` and `take_fold_notice` (`FoldNotice::text()`).
  From the rules merge: groups through `CacheKey::with_part` and `Grouped.more`, and the Hidden view sorted with
  `run_hidden_sorted` (until then, the console's own play data reaches that sort only after a refresh). From the
  ext merge: `select_game_ticketed` and `answer_is_current` for the selection's metadata, the job's cancel flag
  through `dynamic_actions_cancellable`, the Details fields from `typed::value`, the confirmation window built from
  `ExtQuestion` (without the separate "by" line of `consent_body`), the question before a setting change when
  `FormRow.asks_confirm`, and a re-read of the extension fields, badges and actions when `generation()` moves.
  From the theme-base merge, (g): the toast and the kept focus of `theme_api11_falls_back` (b) and (c) (suggested
  id `ui_params_pages_fallback_toast`). Not checked one by one at this merge: (b) to (f) of the theme-base line
  and the lutris line's items (1), (3), (4) and (7); there is code for each (`check_failed`, `SaveWatch`,
  `BusThenProc`, "Taking longer than usual", `Picker.selected`, `ToastsActivate`, `FormsResetRow`), and the row's
  ui.md describes them as built.
* Ui merge, from the ui row (open items of [ui.md](ui.md), verification 3, and of earlier steps where still open):
  - 17 ids have no test, so merge-ids reports them as "matched no test": `ui_badge_unknown_pill`, `ui_empty_states`,
    `ui_filter_panes_lb_rb`, `ui_focus_after_preset_apply`, `ui_focus_after_preset_delete`,
    `ui_focus_after_remove_from_category`, `ui_focus_after_rule_delete`, `ui_focus_save_row_disabled`,
    `ui_grid_a_on_empty_does_nothing`, `ui_group_modes_prefixed`, `ui_model_diff`,
    `ui_preset_cleared_toast_orbit_lbrb`, `ui_properties_helper_hang` (needs `LCO_HELPER_CMD`, below),
    `ui_row_controls_follow_state`, `ui_row_menu_right_click`, `ui_rules_value_shapes`, `ui_undo_menu_focus_rules`.
  - Base's `Grid` calls `activated` on an empty list, so `ui_grid_a_on_empty_does_nothing` may fail on base unless
    the hub drops `Nav.go("game", "")`.
  - `osk-suggestions` is the one row of the zone table that `ui_hints_zones` does not reach.
  - Still on the UI thread: `game_ref` reads the game's yml, and Play's `has_launch_gate`.
  - The phase 4 `--snapshot` scenarios have no golden baselines.
  - defects-9: Restore previous has no key diff (`restore` with `dry_run`, contract note V2-3; the lutris row).
  - V2-6: hints drawn on rows where their key does nothing, because `Forms.focused-row` and `Nav.focus-kind` are not
    in API 1.2 (contract notes v1-1, V2-4; the lead, for a later API).
  - X Reset and Y Actions on Properties rows.
  - `LCO_HELPER_CMD` is not built (contract note v1-9; the lutris row).
  - `save_organize` / `organize::apply_edit` does not exist in lco-state; the ui puts the old values back on a
    failure (contract notes s2-5, v1-2; the data row).
  - `mark_ui` and `is_ui` move to `lco-base` with the `StateDb` assertions (m1-s2).
  - No unit test runs the threaded `Worker`.
  - `bench_group_push` needs a per-row revision to get under 2 ms (the limit is 3 ms, 6a7997a).
* Ui merge, found here: a confirmation window with no rows (delete a category) draws its body line in the middle of
  the empty row area, with a large gap above and below (`confirm-delete-category`, every look). It is readable and
  left as the app draws it; host.slint could put the body under the title when there are no rows.
* Ui merge: on Handheld, the confirmation window's `font-size = 24` wraps the hint "... B to cancel" onto a second
  line above the buttons, which still fits (`confirm-command`, `_probe-handheld`). A longer hint in another language
  could reach the buttons. Not tested.
* Ui merge: not installed. This task may not touch `~/.local/bin/lutris-console`; the user wants the console updated
  after every step, so the install step should do it.
* E2e merge (label p4-merge-e2e): closed by this merge: the theme-base merge's line "for the e2e merge" (the
  scripts find tiles by "Tile: <game name>", for example `e2e_locked_db_hide`); the e2e row's contract notes 1 to 14,
  applied or answered ([../phase4-spec-history.md](../phase4-spec-history.md) 15.3 part 15); the merge-ids defect
  that the row worked around with `LCO_E2E_BIN` (note 7, 3e507c6) and the e2e row's empty partial row (note 8,
  046d5b0). The one `make check-all` of 12.1 has not run yet.
* E2e merge, from the e2e row ([e2e.md](e2e.md)), still open:
  - O-1 (ui): after B from a category's own view the focus is on the Categories page's first row, not on the
    category's row (`e2e_category_manage` walks down to it again).
  - O-4 (theme-base, minor): after "Save current as preset" or a preset rename the filter panel shows the Filter
    pane, because closing the text entry runs `open-pane` with its default (`themes/base/screens/filter.slint:14-16`).
  - O-9 (ui, contract note 15; found by reading the code, not run): Move up and Move down move the focus with the row
    only when its new index differs from the last `Manage.selected` the app set (`manage_move` and
    `manage_focus_after`, `crates/lco-ui/src/hub_manage.rs:938` and `:1028`; `ManageList` follows only `changed
    selected`, `themes/lco/widgets-organize.slint:297`); a Rename names no row (`hub_manage.rs:514-545`), so a renamed
    tag may leave the focus behind. The two ways out are in e2e.md, verification 1, "Open items".
  - (data, minor) Manage > Tags lists tags by `name_fold` (`crates/lco-state/src/organize.rs:576`), the rule
    editor's tag value list by `lco_base::natural_cmp` (O-5's fix), so names with numbers can stand in another order
    in the two lists.
  - The 17 ui ids with no test (the ui merge's line above) are the only red of this merge's gate: merge-ids reports
    them as "matched no test", and `lint_test_ids` fails on them (620 required ids, 603 with a test).
  - `bench_ui_apply_5000/apply_filter_result` is close to its limit: 66.8 ms over its 60 at load 3.9 once in the
    row's step 1 (it passed in the next run), 56.1 ms at load 3.3 in this merge's gate.
* E2e merge, for the lead (from the row, not looked into here): the user's installed console, started by
  plasmashell on 2026-11-26 at 18:54:37, ran 51 minutes with 2 h 40 min of CPU and a 5.2 GB peak until a SIGKILL at
  19:45:33, and its journal repeats "boot guard kept: the theme has focus but the renderer has reported no frame
  yet".

## For the final round (questions and live tests this phase adds)

Spec section 11 is the list; this is the index, with the ids the final round uses.

Known gaps: spec section 11 "Known gaps the user receives at the end" (12 items; items 10 to 12 are uninstalled games not shown, Organize edited only in Properties, and the badge limits). The end-of-phase report must list all 12.

Live tests: `L0` safety copy (`scripts/live-backup.sh`), `L1` categories and Lutris, `L2` Properties on the throwaway game, `L3` pad and mouse flows, `L4` Lutris Configure open while editing, `L5` helper in the real session, `L7` the four looks (phase 6). `L6` is gone (id reuse, uninstall, rename and runner change are hidden tests against real Lutris code, `it_identity_real_lutris`). `live_lutris_sees_changes` is L1.

Questions with defaults (spec section 11, in this order, twelve; each has a key `{q:<key>}` that spec 12.3 maps to a final-round id): the old "show hidden games" setting (keep); a game with no status (none, ever); the app-drawn confirmation window (yes); the theme-drawn dialogs stay (yes); a tab for every category (yes); tile badges (favourite, running; the others on the game page); the runner mark on a hovered tile (chip plus a picture); games with an unknown value in "none of" rules (left out, with a hint); Properties while Lutris is open (warn, allow); the live round migrates the real `state.db` 4 to 5 (installed console closed, phase 4 installed straight after a passing round); helper backups kept (first for ever plus newest 10, 20 snapshots); id reuse (keep what is shipped).

Added by M0 for the final round:

* Real keyboard events through the nested compositor reaching the winit observer exactly as a physical key (`e2e_confirm_real_keyboard`, M3; spec 12.5). The spike showed the protocol path (section Spike); a physical keyboard and mouse stay L3.
* The real cost of the Rust `LCO_NAT` collation and `fold` inside 5000-row queries (`bench_rules_5000`, spec 5.9, 12.5).
* The value of `PROTOCOL_1_1_MIN_HOST`, set at the release that ships protocol 1.1 (spec 8, 12.5).

Added by the ui spike:

* The nested-compositor keys of the spike are ordinary `wl_keyboard` events from KWin (libei in, KWin's keymap), and a held key repeats with `repeat = true`; what is left for the final round is a physical keyboard and mouse on the real desktop (L3), not the protocol path.

Added by the base merge (for the end report, nothing to run live): the fold is the same in every language, so in Turkish `İzmir` and `izmir` are two names while `IZMIR` and `izmir` are one; NFKC makes `Halo²` and `Halo2` one name, and a name with a no-break space the same as one with a space. The cost of `LCO_NAT` and `fold` in a 5000-row query is still `bench_rules_5000` (listed above).

Added by lutris (Verification 3; the details are in [lutris.md](lutris.md), "For the final round" of each step):

* M1: `scripts/check-real-ymls.sh` once on a copy of the user's game files, before L2 (it copies the real `games/*.yml` read-only into `~/Dev/sandbox/lco-check-ymls`); its count and list go into the live-round record (the manual half of 10.5 item 3).
* The first `lutris-console --check-helper` after `install.sh` on the real data home, with the real `lutris.conf`; only `helper-cache/` may appear under `~/.local/share/lutris-console`.
* L4 needs ui's 2 s tick wired to `lco_core::yaml_watch` (`SaveWatch`): a real Lutris Configure window open before a console save and saved after it raises the overwrite prompt within two ticks; `core_yaml_watch_tick` shows it only on a scripted save.

Added by data (the details are in [data.md](data.md), "For the final round" of each step):

* Before L0 migrates the user's real `state.db` from 4 to 5: `PRAGMA foreign_key_check` on the safety copy with `sqlite3`; any row makes 0005 fail at every start and the console runs with state unavailable (DA-1). Then open the copy once with the phase 4 build under the fixture rules of 4.9 and check `schema_version` 5, `state.db.bak-v4` beside it and `kv migrate.0005.merged` for twins merged.
* After the first start on the real data (on the safety copy): the registry has one row per pga category, reserved names are skipped, twins have `#<id>` folds, no toast says a category was deleted, `SELECT lutris_id, count(*) FROM console_category WHERE lutris_id IS NOT NULL GROUP BY lutris_id HAVING count(*) > 1` returns nothing, and no `name_fold` ends in `-2` unless a real category name explains it.
* `it_identity_real_lutris_rename` runs Lutris's own `rename_config` and `Game.save` the way the Configure window's `on_save` does, not the GTK window: in the live round change the identifier of the throwaway game in Lutris's Configure window, start the console, and check that the game kept its key, tags and status.
* For the end report, nothing to run: the fold re-run on real data happens only when `FOLD_VERSION` changes in a later release (phase 4 runs it on test files only); `state_epoch_trigger_cost` was 74 and 77 ms in a debug build on this machine, the spec's 108 ms for 100,000 rows is a release-build number and was not measured.

Added by rules (the details are in [rules.md](rules.md), "For the final round" of each step and verification):

* For the end report, nothing to run: a rule never treats an unknown value as zero or "no"; Steam games without Steam's own playtime are in none of the play lists and the hint gives their count (installed or not); dates and "N days ago" follow the local calendar, a daylight-saving day included; group headers and filter counts count exactly the games the list shows; badges appear only when known true; Library search finds the same games as before. `bench_rules_5000` measured on the synthetic 5000-game fixture (release, load 2.8, merge-ids of the rules merge): the pga copy 3.9 ms (limit 5), the `t_play` plus field build 106 ms (limit 250); not measured on the real library.
* Once the ui wires it (live in the round, the ui merge first): sorting by Playtime or Last played puts games whose time is unknown (Steam games until phase 5) at the end in both directions, in the Library, the Hidden view and search (needs the `hub.rs` change of "Rules merge, for the ui merge"); the Hidden view sorted by Playtime or Last played uses the console's own play data on the first try (`run_hidden_sorted`); Move up and Move down on a custom field change the filter panel and the rule editor's field list (`ui_field_move_and_flag`); a grouped smart playlist with a limit shows as many games as its tab count; the operator picker on Name shows only "contains" and "starts with" and Year has no "is one of" (`editor_ops`); an extension field reads "<extension name>: <label>" in the field picker, the rows and the sentence; the field picker is grouped Game, Play, Custom, Extension, Lutris.
* Added by the rules merge (the lead's answer to RU-5): in the rule editor, Done on a multi-toggle value picker with nothing toggled shows "Pick at least one value" on the row and Save stays blocked; a stored rule with such a list shows the same error.

Added by ext (label p4-ext-fix2, from [ext.md](ext.md) "For the final round"; the window and its routing are the ui row's):

* The extension questions in the real app window: consent ("From <name>", the permission lines, then "by <author>" and the summary), remove, a `command` action, a `host.ui.prompt` of kind `confirm`, and a `path` setting; Cancel is the default in each.
* A `confirm` prompt with a long title and a 2000-character, 40-line body: below "From <name>", at most 6 lines and 300 characters with "..."; sent with `default: true` and two `choices`, the window shows only the app's Allow and Cancel, Cancel focused.
* The Group menu with an extension's groupable field and the extension badges on screen (`extensions/examples/hello-rules`).
* After the upgrade from phase 3 (the user's cache.db already holds answers), rules, facets and badges over an extension's field agree with the Details page once the console has looked at the games (selection and background prefetch).
* `PROTOCOL_1_1_MIN_HOST` (now `"0.1.0"`) is the M0 line above.
* (ext verification 3, label p4-ext-fix3) With the console open, `lco-ext disable <id>` and then `enable <id>` in a terminal for `extensions/examples/hello-rules`: within about a second its badges and its fields in the filter and Group menus go and come back.
* (ext verification 3) Two extensions that give one field: after turning off the one with the higher priority, the Details page shows the other one's value, the one the filter uses.

Added by theme-base (verification 3, label p4-theme-base-fix3):

* 6.4 in the real app: "New category...", type a name, OK; the picker reopens with the new category checked and focused (the themes read `Picker.selected`; ui sets it).
* Orbit and Blades with a real pad and mouse (L3, L7): LB in a dirty rule editor opens the guard and the root does not change; a click on a root in the Library's top bar goes to it.

Added by the theme-base merge (label p4-merge-theme-base; the row's items of [theme-base.md](theme-base.md) "For the final round", step 1 to verification 2, which the row's record line did not carry):

* L3, the pointer paths with a real mouse in the real session: tile hover and right-click, the bottom bar's "Main menu" group, a click on the bar's "Close" over each layer, the toast's Undo, the Reset/Clear and Rename/Delete controls.
* L7: the four probe looks are stand-ins; the real looks come in phase 6.
* Installed app (the user's report of 2026-11-23): the main menu shows "Hidden games (0)" greyed with "No games are hidden" under it, and "Hidden games (n)" once a game is hidden; Hide shows a toast that says where the game went and closes the menu (needs ui's `nav.hidden` and handlers).
* Installed app: the runner glyph next to the chip on the focused tile and on the game page for the user's real runners (wine, linux, steam).
* The badge text colour on real token colours, by eye (no test reads a `Text` colour).
* The game page's Organize fields in the real app once ui fills `Library.selected.fields` with `group = "organize"` (seen so far only with a mock patch: `sandbox/lco-p4/p4-theme-base-fix2/view/fx/shots/`).
* Delete a rule node from the real menu (Menu and a right-click): the focus lands on the parent group; save the real Properties form until Save turns disabled; on base and the four probes.
* On Orbit and Silver Blades the hint bar reads "previous / next section" for LB/RB (the `[nav] lb_rb = "roots"` key the lead chose at this merge), also in the rule editor; on base, Handheld and Flow it does not.

Added by ui verification 3 (label p4-ui-m1-fix3):

* A real mouse on the app's confirmation window (winit backend, part of L3): a move onto Save then a click after 600 ms answers; clicks with the mouse still after a theme's button opened the window (on its click or on its press) never answer; a click on a row gives it the focus. Only the testing backend ran these (`ui_confirm_hostile_double_click`, `confirm_mouse_only_reads_every_row`).

Added by ui verification 2 of phase 4 (label p4-ui-fix2, 2026-11-26; details in [ui.md](ui.md), "Verification 2"):

* On a real game: save in Properties, let Lutris rewrite the yml (Configure, OK), wait 2 s: the app's window asks to save again (the 2 s timer wiring in `main.rs` is not unit-tested).
* Kill the helper during a Properties save, start the console again: the notice "A save of <game> was interrupted. The backup is kept." and the form editable again.
* Delete a tag that a playlist and a saved filter use: the window names both; then the playlist's row and tab read "Needs attention".
* Restore previous on a real game: its window has no key diff yet (contract note V2-3 of ui.md).

Added by the ui merge (label p4-merge-ui). This block has the row's items from [ui.md](ui.md) "For the final round", steps 1 to 4, verification 1 and verification 3, which the row's record lines did not carry (verification 2's are above), plus this merge's own:

* The app's confirmation window on the real desktop with each look: base, then Handheld, Orbit, Flow and Silver Blades. Delete a category and save a launch command. The window should use the look's `[confirm]` colours, radius and text size (light on Blades, cyan on Handheld), and Cancel should be focused. Only the hidden goldens show this so far (7aa49b6).
* Start the installed console twice: the second start says "Lutris Console is already running." and the first keeps running.
* With a pad: hide a game from its page, and check that the toast says where it went; Main menu > Hidden games (1) > the game > Unhide game; then Undo, once from the toast with a mouse click and once from the menu's last row. On the user's monitor, the hidden-games page's hint bar reads Unhide, and the menu is closed after Unhide.
* The user's own Lutris categories appear as tabs ("Favorites" as "Favorites (category)", "Local Multiplayer" among them), and "Show on tab strip" can be turned off from a tab's menu.
* With Lutris open while Properties is open: the footer line is on the four Lutris pages, not on Organize.
* On a copy of a real game: edit a launch option and a runner toggle, Save, and check the yml and the backup. Then leave a dirty form with B, with the main menu and with hold-B: each one asks the guard question.
* Add to category from a game's menu on a pad: New category..., then a second category, then B; the toast's Undo.
* The filter panel on base with a pad: the four panes, LB/RB between them, B from a value list back to its facet, and Select closing it from any level. `ui_filter_panes_lb_rb` is not written.
* The engine on a sandbox copy of the user's pga.db and state.db: facet counts, a group by runner, a smart playlist of 2 rules, and the time to the first answer on the threaded path (D30 budget: 250 ms).
* Tags... and Status from a game's menu on a pad; New tag... with the OSK and a suggestion; the Undo row.
* The rule editor on Orbit and Silver Blades: LB/RB with a dirty editor (the guard should ask), and hold-B and Exit with a dirty editor.
* A right-click on a tag row and on a rule row opens the row menu (`ui_row_menu_right_click` is not written).
* `make bench` on an idle machine and on the user's monitor session: `group_push`, `apply_filter_result` and `hide_one_game`.
* The hint bar on base with a pad: open Categories, a manager, the filter panel and the rule editor from the main menu; Rename and Menu show at once.
* Hide a game in a grouped view and in a filtered view: the tile goes at once and the group's count follows.
* The Organize page with a custom field of each kind, on base.
* The System page of a real game with env variables: Y on an inherited one, Override here, edit, Save; then Lutris shows the variable in the game's Configure window.
* Restore previous on a real game with a few saves: the list, "Original", the window, and the file back.
* Enable and disable an extension quickly on the real Extensions screen: the last press wins.
* A real state.db whose games cannot be matched (a pga.db from another machine): the failed-scan toast shows once.
* A playlist whose stored rule was edited by hand into something that is not a group: the editor shows the damaged line, and Save asks "Replace the damaged rule?".
* `lutris-console --snapshot categories` (and `filter`, `add-to-category`, `picker`) on the real machine: the pictures have the seeded rows.
* Type the name of an existing tag, preset or playlist with different capitals ("CO-OP"): the entry says it exists before OK.
* Install an extension into the folder while the console shows the library: it is listed within 10 s.
* Sort the user's library by Playtime, then reverse the direction: Steam games (time unknown) stay at the end both ways, in the Library and in the Hidden view (e226df6).

Added by e2e (labels p4-e2e-s1, p4-e2e-s2 and p4-e2e-fix1; details in [e2e.md](e2e.md), "For the final round" of each step and of verification 1):

* L3, the physical keyboard on the real desktop: F10 and Shift+F10 on a game tile and on the tab strip open the menu (the All tab's on the strip), and so does the Menu key; a held Return on Delete does not answer the app's confirmation window, and Right then a fresh Return does. The e2e sends keys through the nested KWin's EIS keyboard and the in-process seam only (spec 10.2).
* Properties > Launch with a launch-options line longer than the box (about 180 characters) on the real screen: the caret stays inside the box and moves left with LB. The e2e reads `TextEntry.cursor`; the caret rectangle is only in `golden:text-entry-long` (e2e.md E-8).
* L3, a real mouse: hovering a tile selects it and the runner glyph moves to it (wine, linux and steam tiles); Properties opened next is the hovered game's. `e2e_pointer_hover_runner_icon` uses the testing backend's pointer events.
* L3, a real pad: the game menu's Status row opens its submenu (fixed in verification 1, O-7), the rows are in the order of Manage > Statuses (O-5), and a row sets the status with the toast "Status of <game> changed". `e2e_status_editor` opens the submenu by pad events and clicks the row.

Added by the final integration (label p4-integrate-final, 2026-11-27). The one list is `docs/final-round.md` (991ea8a); its phase 4 rows, with the defaults that hold if you do not answer:

| Spec 11 | Final-round id | Default |
|---|---|---|
| {q:migration} (asked first: the only one with a daily-use cost) | Q-44 | Run the round with the installed console closed, install phase 4 straight after a passing round; the L0 copy is the way back and loses what you organize after it |
| {q:show-hidden} | Q-45 | Keep the "show hidden games" setting, unchanged |
| {q:no-status} | Q-46 | No status, ever, unless you set one |
| {q:confirm-window} | Q-47 | Yes, the app draws and answers the confirmation window |
| {q:theme-dialogs} | Q-48 | The theme-drawn Stop, Exit, Power, "Keep this theme?" and unsaved-changes dialogs stay |
| {q:tab-per-category} | Q-17 (Q-7 now asks only where categories live) | Every category has a tab, pinned; "Show on tab strip" in its menu turns one off |
| {q:runner-mark} | Q-17 | The chip plus a small picture next to it |
| {q:tile-badges} | Q-49 | Favourite and running on tiles; the rest on the game page |
| {q:none-of} | Q-50 | Games with an unknown value are left out of "none of", with the hint |
| {q:lutris-open} | Q-8 | Warn but allow; the overwrite prompt |
| {q:helper-backups} | Q-51 | The first helper backup of a game kept for ever, plus the newest 10; 20 `pga.db` snapshots |
| {q:id-reuse} | Q-52 and Q-36 | Keep what is shipped: the clean-up switch off, nothing deleted, the new game shows the old links |

Live tests: L0 is T-33 (the safety copy, first), L1 T-34, L2 T-35 (with B-6, the manual check M1, just before it), L3 T-36, L4 the Configure-window step of T-13, L5 T-37, the undo list T-39 (last); T-38 is the way back from Hide (the user's report of 2026-11-23, 12.3); S-21 is the id-reuse test, now on the throwaway game; T-14 gained "reach it through Main menu > Hidden games". They make up sitting 1b, "The phase 4 round". T-13 and S-21 now use the throwaway game, not W or a real game (D87; `live-run.sh --game-id` refuses a Properties save for any other game).

What this integration's tests could not check hidden (for the final round and the user's checklist):
* A on an empty tab or an empty list opens nothing (the guard in `Hub::go`, `ui_grid_a_on_empty_does_nothing`): tried on base and the probes with the testing backend only.
* A rule "Name contains" typed in capitals (for example `HALF`) is stored and shown folded (`half`) and still finds "Half-Life" (the fold keeps accents: `É` folds to `é`, not `e`); a "Playtime is from 2 to 5 hours" rule shows 5 in its To step, not 18000. Pad flows only in the testing backend (`ui_rules_value_shapes`).
* A real helper that hangs before `committing` in the user's session: `ui_properties_helper_hang` uses a fake helper (`LCO_HELPER_CMD`, a Python stand-in) and a 400 ms kill timeout, not Lutris's own import and not the 10 s timeout.

## M1/M2/M3 rows

* gate (M1, label p4-gate-s1, step 1 of 2, branch `phase4-gate`, 2026-11-24): `build_fixture.py --games N` and `--yml-shapes`, `tests/helper-test.sh` and `make helper-test`, `tests/lint/helper_guard.sh`, `tests/lint/ids.py`, `tests/run-id.sh` with the runner table, `tests/gate/owners.txt`, `partial.txt` and `step_files.txt`, `make check-partial`, `lint` and `lint-partial`, the lints of 10.7 with their baselines, the gate self-tests, `tests/bench/bench.sh` and `ui-bench.sh`, and the check-all step list; test ids, decisions G-1 to G-26, contract notes and open items in [gate.md](gate.md).
* gate (M1, label p4-gate-s2, step 2 of 2, branch `phase4-gate`, 2026-11-24): the `FEATURES` variable and `make e2e-spike`, `tests/e2e/lib.sh`, `lockdb.py` and the `phase4.sh` runner with `e2e_lib_fails_on_rc`, `bench.sh` checking each harness run, `e2e-phase4` in the gate's partial row, and the tools self-tests; decisions G-27 to G-35, contract notes 6 to 9 and open items in [gate.md](gate.md).
* gate, verification 1 (label p4-gate-fix1, branch `phase4-gate`, 2026-11-24): nine findings fixed (spec-1 to spec-4, defects-1 to defects-4, defects-6; two pairs were one defect each). `lint_api_sigs_match` compares whole items in the crate each api file is about (the three api files of the rows pass it, marked settled in a scratch copy); the ids step accepts run.sh's indented PASS lines for the three `it_*` script ids and fails on a baseline allow line left at the full gate; `run-id.sh` reports a broken helper run as a failure and applies the 10.6 pass rule to script ids; `lib.sh` works from `~/Dev`; `lint_ui_no_db` exempts only a closure body passed to `bg`; `make check` adds clippy `-D warnings` of lco-ui with `--features e2e` and no unit test may sit behind the feature. Each test was shown red first. Decisions G-36 to G-43 and contract notes 10 to 13 in [gate.md](gate.md), section "Verification 1".
* gate, verification 2 (label p4-gate-fix2, branch `phase4-gate`, 2026-11-24): nine findings fixed (spec-1 to spec-4, defects-1 to defects-5; spec-3 and defects-2 share one cause). A negative control runs from the merge its state's `control_pending` names, so the theme-base partial gate no longer waits for ui's confirm-command control; `lint_api_sigs_match` checks a struct shown as `// private fields` by its header (no `pub` field in the source), so api-rules.md passes once settled; exit 75 never hides a red step (`check-all.sh`, `bench.sh`, `run-id.sh`) and merge-ids 75 is "not measured"; `make check-partial` exits 2 on an empty step list; the feature check sees `all(test, feature = "e2e")` and `required-features`; `lint_e2e_no_sleep` sees a sleep after `$#`; every script the gate owns uses `pwd -P`, so the gate's lints and run-hidden.sh work from `~/Dev`. Each test was shown red first. Decisions G-44 to G-49 and contract notes 14 to 17 in [gate.md](gate.md), section "Verification 2".
* gate, verification 3 (label p4-gate-fix3, branch `phase4-gate`, 2026-11-24): four findings fixed (spec-1, spec-2, defects-1, defects-2). The ext, theme-base and ui partial gates now run `core-readback` and `core-integration`, whose logs prove the ignored lutris id `it_cat_lutris_readback`, and `lint_check_partial_steps_by_merge` checks that every merge from an ignored id's owner on runs its step; `lint_no_ignore` and the feature test check read `#[cfg_attr(.., ignore)]`; a failing `rows=$(e2e_sql ..)` ends the whole e2e script; a stopped gate also stops the e2e script that `timeout` runs (it held the gate lock). Decisions G-50 to G-53, contract notes 18 to 20, and a note for the lutris row (spec 10.1 runs `core_cat_*` in plain `cargo test`) in [gate.md](gate.md).
* base (M1, label p4-base-s1, branch `phase4-base`, 2026-11-23): the real `fold` (NFKC, `unicase` full case fold, NFKC) and `natural_cmp`, new `lco_base::FOLD_VERSION`, tests `core_cat_names` (fold half), `core_play_unknown_predicate` and `digit_runs_compare_as_numbers`; decisions B-1 to B-8, two D44 deviations and six contract notes in [base.md](base.md). `check-partial MERGE=base` not run (the gate is not merged yet).
* base, verification 1 (label p4-base-fix1, branch `phase4-base`, 2026-11-24): findings p4-base-v1-spec-3 and p4-base-v1-defects-1 fixed. `FOLD_VERSION` is now `f1-icu_normalizer-2.4.0-icu_normalizer_data-2.4.0-unicase-2.10.0-8686587545c9a0d4`: it names the NFKC data crate and ends with a digest of what `fold` gives. The new tests `fold_version_names_the_fold_digest` and `each_fold_crate_moves_the_version` were shown red. The fold's answers did not change. Decisions B-9 to B-12 and contract notes 7 and 8 are in [base.md](base.md), section "Verification 1". Data needs no code change (it uses the constant). `check-partial MERGE=base` not run (the gate is still not in `phase4`).

* themekit (M1, label p4-themekit-s1, step 1 of 2, branch `phase4-themekit`, 2026-11-24): the `MockCase` variants and per-state setup of 10.3 and the API 1.2 mock data (M0-4: the exception lines of `misc.rs` removed, `theme_mock_touched_nondefault`), `lco-theme dev --focus/--script/--snapshot`, `tests/golden/states.toml` (18 probe states, schema, pending marks) with `states.py`, `run.sh --theme/--state/--self-test`, `real.sh --state/--self-test` with `real-states.toml` (seven rows `pending = "ui"`), `make golden` with `--twice`, the font pin `env.txt`, the states' `strict.txt` block and `UPDATED.txt`; the self-tests `golden_every_region_has_control`, `golden_env_font_change_exits_3`, `golden_twice_in_make`, `golden_hint_region_catches_label_change` and three `golden_negative_control_*` pass, three controls and the 18 states are pending (theme-base, ui-confirm); decisions TK-1 to TK-18 and six contract notes in [themekit.md](themekit.md). `check-partial MERGE=themekit` not run (the gate is not merged yet).
* themekit (M1, label p4-themekit-s2, step 2 of 2, branch `phase4-themekit`, 2026-11-24): `lco-theme screens --require 1.2` (exit 1 on a missing screen, on a request-1 screen a probe or claiming theme only inherits, and on a 1.2 theme without `[screens] params`, D65), the `Nav.zone` warning (`theme_check_warns_no_zone` ok), `[confirm]` read at theme load with its checks, clamps and built-in fallback (D67, `theme_confirm_palette_contrast` ok), `MockRig` (real key and pointer events, mock log) with `probe_params_pages`, `probe_input_contract` and `probe_themes_render` (`states.py required`, the fixed list of 10.3), all three pending theme-base through `[probe_tests]` in `states.toml` (the first two pass on theme-base's b12cfca tree); the golden-api flake root-caused (animation timers photographed at a load-dependent phase, ignore boxes drifted off them) and fixed with reduced motion in `api_gallery` (twice-render exact in 3 of 3 runs under 8 nice-19 busy loops, failing in 3 of 3 before); decisions TK-19 to TK-28 and five contract notes in [themekit.md](themekit.md). No merge; `check-partial MERGE=themekit` not run.
* themekit (M1, label p4-themekit-fix1, verification 1 fixes, branch `phase4-themekit`, 2026-11-24): the 14 confirmed findings are fixed, none answered as wrong (table "Verification 1" in [themekit.md](themekit.md), each with a test shown to fail first): `library-tabs-many` walks the strip with `Up Up Right*39` on every look (`RB*39` changed roots on Orbit and Blades; its control now waits for theme-base's strip); the glyph and chip controls drop one element through the mock flags `no-glyph` and `no-runner-label` (the glyph control waits for theme-base's glyph art), and `no-before-cursor` gives `text-entry-long` its control; `host.slint` is compiled with element debug info (SP-2, F2 done); `confirm-command` checks `confirm-buttons`; `probe_themes_render` holds base and the probes to the text floor (theme-base's b12cfca passes it); the mock plays the hidden-games flow of 6.6 (the row's hint at 0, the hide toast with Undo, the menu closed after Hide or Unhide, a flat Hidden view); `screens --require 1.2`, the params provider (D65) and the `Nav.zone` warning follow the files the compiled entry uses; a live `lco-theme dev` has no deadline; `--update` adds to `UPDATED.txt` until `run.sh --clear-updated`. Decisions TK-29 to TK-37 and five contract notes in [themekit.md](themekit.md). No merge; `check-partial MERGE=themekit` not run.
* themekit (M1, label p4-themekit-fix2, verification 2 fixes, branch `phase4-themekit`, 2026-11-24): the 6 confirmed findings are fixed, none answered as wrong (table "Verification 2" in [themekit.md](themekit.md), each with a test shown to fail through mutants of the hunk, all killed): the mock carries the seven base-only states theme-base waited for (Status submenu with `menu-depth` 2, Remove from category in a category view, the Restore previous backups with "Original" and greyed earlier-install rows, a form per game with a Steam game's client arguments and note, the `no-helper` and `overwritten-prompt` cases, `playlist-empty` and `empty-category` of a collection view that lists its own games; how to reach each is in the schema comment of `tests/golden/states.toml`); `properties-launch` shows the System page through the new state key `page` (`lco-theme dev --page`), so it holds `pairs`; `real.sh --state --update` lists the pair in `UPDATED.txt` and the sheet; a listed pair whose kept picture is gone is measured against its signed picture from git (else stays listed `unknown`); `nav.*` invokes go to their page and close the menu; the hide toast and its Undo row name a hidden game (`--flag hide-toast` without one is refused). Contract notes: ui (a cancel label on the host's confirmation window: "Not now"), lead (10.3's text for `properties-launch`, `page`, the two cases), theme-base (the seven rows; base elides long info rows). Outside the row's files: `conformance.rs` (B on the submenu returns to its menu). Suite: `cargo test -p lco-themes` 234 ok with pending allowed, `theme-check` ok, every `golden_*` self-test PASS or SKIP pending, `make golden` ok (53 scenarios exact twice, 90 state pairs SKIP pending), `tests/golden/api.sh` ok (26 pictures exact twice and equal), the real harness 5 ok. Not run: `make check-partial`, `make golden-real` beyond the harness, the release build.
* themekit (M1, label p4-themekit-fix3, verification 3 fixes, branch `phase4-themekit`, 2026-11-24): the 6 confirmed findings are fixed, none answered as wrong (table "Verification 3" in [themekit.md](themekit.md), each with a test shown to fail through mutants of the hunk, all killed): the fixed list requires `confirm-over-hostile` in `_test-hostile`, the state 10.3 defines (the schema comment of `states.toml` says how theme-base writes the row); `add-to-category-long` walks the picker with `Down*40` (the picker has "New category..." above its 40 categories, so 41 rows; TK-47) instead of a fixed focus, checked on the mock's rows and, with theme-base's b12cfca themes, on all five looks; the mock draws a Steam game's time as unknown, as 5.5 says the app does (-1, "Playtime unknown", the subtitle "Steam", "Last started in Lutris: <date>" or "Unknown", the page's unknown fields and `last_started_lutris`); `LONG_ARGS` is 150 characters, caret at 147; `--update` drops a kept before picture of an unlisted pair or of an earlier signature (stamped beside it) and uses the signed picture from git, in `update_pair` and the sheet; `real.sh --state --update` checks the font pin. Contract notes: lead (10.3 "Focus position": one Down per row after the first; "Base only": `confirm-over-hostile` drawn in `_test-hostile`), theme-base (the hostile row and its hint-bar rectangle; the picker baseline after 40 Down). Suite: `cargo test -p lco-themes` 237 ok with pending allowed, `theme-check` ok, every `golden_*` self-test PASS or SKIP pending, `make golden` exit 0 (53 scenarios exact twice, 90 state pairs SKIP pending), `tests/golden/api.sh` ok, the real harness 6 ok. No golden picture changed. Not run: `make check-partial`, `make golden-real` beyond the harness, the release build.

* lutris (label p4-lutris-s1, step 1 of 3, branch `phase4-lutris`): the four-entry dispatch in `main.rs`, `WritePolicy` (4.9), snapshots (4.8, D47, D74) and the category writer (4.3) with their `core_*` tests; record, decisions L1-1 to L1-12 and open items in [lutris.md](lutris.md).
* lutris (label p4-lutris-s2, step 2 of 3, branch `phase4-lutris`, 2026-11-24): the Python helper of 4.4 (`helper/`, LCO1 framing, own cache, root and marker checks, locks, strict reads and type checks, backups, journal, restore) with its 65 `helper_*` tests, `lco_core::lutris_helper` (one helper path, spawn, the 10 s rule that ends at `committing`, typed replies, the journal reconcile), the `--check-helper` and `--helper-path` bodies and `helper/README`; record, decisions L2-1 to L2-18 and open items in [lutris.md](lutris.md).
* lutris (label p4-lutris-s3, step 3 of 3, branch `phase4-lutris`, 2026-11-24): `LutrisProbe` (D55: the bus read in `lco-desktop`, `procinfo`), the live-round guard (`LiveGuard`), `cats restore` (4.8: `restore_plan`, `Writer::restore`, `cli_cats.rs`) and `--identity-probe`, `install.sh` with the helper and `install-test.sh`, the live-round scripts with `tests/live/`, `cats-restore.sh`, `identity-real-lutris.sh basic`, `lutris_reads_console_writes.py`, `it_cat_lutris_readback`, `check-real-ymls.sh`, and the M1 exit [api-lutris.md](api-lutris.md); record, decisions L3-1 to L3-23, contract notes and open items in [lutris.md](lutris.md).
* lutris (label p4-lutris-fix1, Verification 1, branch `phase4-lutris`, 2026-11-24): the twelve confirmed findings fixed, each with a test shown to fail first: `cats restore` keeps its source snapshot, reads state.db without leaving `-wal`/`-shm`, and `LCO_LUTRIS_DATA_DIR` counts only in test mode (`policy::discover_paths`); the D55 saved-file watch (`lco_core::yaml_watch`, `lco_core::mask`) with `core_yaml_watch_tick`; `fixture_marker_present`, `core_playtime_unit`, `core_cat_id_never_reused`; the live scripts and the two Lutris scripts' guards; the table, decisions V1-1 to V1-9 and contract notes in [lutris.md](lutris.md).
* lutris (label p4-lutris-fix2, Verification 2, branch `phase4-lutris`, 2026-11-24): the four confirmed findings fixed, each with a test shown to fail first: `cats restore` matches a game at another id by fingerprint only (the config suffix counts at the same id, 4.7), reports a write that committed before its check failed (`CatsRestored::check_failed`, exit 3), and the pga.db backup folder comes from the policy (`WritePolicy::backup_dir`), never from `LCO_LUTRIS_DATA_DIR` outside test mode; the table, decisions V2-1 to V2-4, runs and contract notes in [lutris.md](lutris.md).
* lutris (label p4-lutris-fix3, Verification 3, branch `phase4-lutris`, 2026-11-24): the five confirmed findings fixed, each with a test shown to fail first: a category write whose check after the commit fails returns its result with `check_failed` (the Undo's members and snapshot, the merge's target, the remove's last-member flag are kept; an `Err` means nothing was written), `clear_game_categories` reads back in a fresh connection, `delete`, `merge` and `undo_delete` hold every member game to the `Fixture` id rule, `hidden_launch.rs` passes explicit paths (G-7's baseline line removed); the lutris live checks are in "For the final round" above; the table, decisions V3-1 to V3-6, runs and contract notes in [lutris.md](lutris.md).
* data step 1 (M1, label p4-data-s1, branch `phase4-data`, 2026-11-23 to 2026-11-24; `phase4-base` merged in, 90fd64c): identity compares the config-name suffix (D53) and has the mass-reuse guard (R1-9, `identity_mass_reuse_roundtrip` runs green); the migration runner with post-step, `foreign_key_check` and `LATEST = 5`, migration 0005 and `migrate_0005_names`, the copy before a migration by tmp plus rename (R3-4), `Error::MigrationFailed` (R1-10), `AppLock` with the check off (4.6), the fold re-run at open (4.2); 26 spec ids of `identity_*`, `state_*` and `migrate_*` pass (one renamed, the others written and shown red); decisions DA-1 to DA-14, two contract notes, final-round items and the list left for step 2 in [data.md](data.md). Touched outside `lco-state`, minimally: `crates/lco-ui/src/identity.rs` and a test helper in `crates/lco-ui/src/hub.rs` (ui's files; the reasons are in data.md). `it_identity_real_lutris_rename` not claimed (lutris's script does not exist yet). `check-partial MERGE=data` not run (the gate is not merged here).
* data step 2 (M1, label p4-data-s2, branch `phase4-data`, 2026-11-24): the stores (tags with Undo that keeps the id, statuses, custom fields with the write-time kind check, presets, smart playlists, badges, `rule_users`), the `console_category` registry and `reconcile_categories` with its guards (unaccepted root, failed read, mass reuse, mass vanish; deleted rows held during the Undo), epochs, D64 `LutrisFacts`; every data-owned test id but `it_identity_real_lutris_rename` exists and was shown red by a change (88 changes, logs in the scratch `mut/`); `docs/phase4/api-data.md` for the lead to settle; decisions DA-15 to DA-33 and six contract notes in [data.md](data.md). Suite green (workspace 1534 passed); `check-partial MERGE=data` not run (the gate is not merged here).
* data fix 1 (verification 1, label p4-data-fix1, branch `phase4-data`, 2026-11-24, afa2169): six findings on the category registry, all fixed: the mass-vanish guard counts only rows that were live at the last load (no lock after deletes spread over loads), one registry row per Lutris id (the writers that store an id release it from another row; reconcile keeps one holder and detaches the others; a detach keeps a gone row's clock), a reused id links a pending row of its name before making one, twin folds stay unique (`-2`, also in the fold re-run). 13 tests, shown red on 647fb23 and by 14 per-hunk reverts; workspace 1547 passed. Decisions DA-34 to DA-38, contract notes 7 to 10 (10 asks the lead about the single-load mass-vanish lock) in [data.md](data.md); `api-data.md` regenerated (doc comments only).
* data fix 2 (verification 2, label p4-data-fix2, branch `phase4-data`, 2026-11-24): thirteen findings, all fixed.
  `phase4-lutris` merged (231945b) and `it_identity_real_lutris_rename` written (`part_rename` with Lutris's own
  Configure save; PASS, shown red with the whole-name compare and with the old guard); identity rule 1's suffix
  pass is blocked only by a same-second game (DA-39); the fold re-run keeps gone, deleted and maybe-renamed marks
  (DA-40); category create and rename handle gone, deleted and twin rows with no raw UNIQUE error (DA-41) and twin
  marks follow a delete, purge, rename or merge (DA-42); custom field options are compared by fold (DA-43);
  `set_category_lutris` never takes a live twin's id (DA-44); `cats restore` matches `Error::NeedsOwner` after the
  merge (2a11150); the `set_lutris_baseline` reading of 12.5 is recorded; contract notes 11 to 16 in
  [data.md](data.md).
* data fix 3 (verification 3, label p4-data-fix3, branch `phase4-data`, 2026-11-24): three findings, all fixed.
  A status or custom field Undo comes back under a new id when a newer row took its id, with its games, values
  and members, and returns the id (DA-45); stored rules follow a respelled custom option and its Undo (DA-46);
  `identity::Plan.wrote` tells `lco-library` when to bump the identity epoch (DA-47). 23 mutants red; contract
  notes 17 to 19 and the hand-offs to ui in [data.md](data.md).

* rules, step 1 (M1, label p4-rules-s1, branch `phase4-rules` cut from `phase4-base`, 2026-11-24): new crate `lco-rules` with the rule language core of 5.1 to 5.6 (JSON form, types and operators, field registry and `RegistryHandle`, validator and caps, compiler to fixed SQL with every value bound, query connection with the pga temp tables, lazy `t_play` and field tables, `list_predicate` with `installed = 1`, Hidden view, 250 ms budget on an injected clock); 59 spec test ids (10 of them partial, the rest is step 2) and 14 unit tests pass, each spec id shown red by a code change (83 changes, script and results in the scratch); decisions RU-1 to RU-16, 7 contract notes and the open items in [rules.md](rules.md). Step 2 (5.7, 5.8, `bench_rules_5000`, `search.rs`, `sort.rs`, `api-rules.md`) not started. `check-partial MERGE=rules` not run (the gate is not merged).
* rules, step 2 (M1 exit, label p4-rules-s2, branch `phase4-rules`, 2026-11-24): 5.7 sort, scope, counts, group-by and facets on the one list predicate, the field lists, 5.8 smart playlists, presets and badges, the rule editor rows, the result cache, `bench_rules_5000` (17 cases, `PASS bench_rules_5000` through `tests/bench/bench.sh`; the pga copy made faster, 7 to 4 ms) and `lco-core` `sort.rs` (unknown last both ways) with `search.rs` pinned; every `rules_*`/`badges_*` id now exists (78 in `lco-rules`, all pass, each shown red; `rules_identity_epoch_bumps_on_wrote` still partial: the bump is `lco-library`'s), plus `core_sort_playtime_steam_unknown_last` and `search_matching_unchanged`; `phase4-gate` and `phase4-data` merged into the branch (to run the bench harness and the writer tests); [api-rules.md](api-rules.md) written from the code; decisions RU-17 to RU-31, contract notes 8 to 15 (8: `hub.rs` must stop reversing the sorted list) in [rules.md](rules.md). `check-partial MERGE=rules` not run.
* rules, verification 1 (label p4-rules-fix1, branch `phase4-rules`, 2026-11-24, 4bdf2f2 to 086cd9b): eleven findings, all real, all fixed: the pga stamp no longer opens and closes its own handle on pga.db (that dropped the process's locks on it, the console's pga writer's included); the cache key holds the set of search keys, and `CacheKey::with_part` the group-by field; the sorted Hidden view builds `t_play` and the field tables its sort reads (`run_hidden_sorted` takes the registry and the extension source); a 2 s limit on the lazy table builds (`BUILD_LIMIT`, `Error::BuildTooSlow`, old tables kept); automatic group ranges without overflow or NaN; `count` cut at a playlist's `limit_n`; `field_write_rejects_text_in_number` written for the rules half; `rules_play_rebuild_waits` without its always-true assertion; two decision ids in comments. Three new tests and five extended ones, each shown red; suite and `PASS bench_rules_5000` on 086cd9b. Table, decisions RU-32 to RU-38 and contract notes 16 to 19 in [rules.md](rules.md), section "Verification 1"; `api-rules.md` regenerated (not settled).
* rules, verification 2 (label p4-rules-fix2, branch `phase4-rules`, 2026-11-24, 2f651aa to edee47b): eight findings, all real, all fixed: custom fields follow `custom_field_def.sort` in every field list (6.12); `groups` is cut at the list's limit with `Grouped.more`; the cache key holds the build keys of `t_play` and the field tables; `check_badge_rule` splits an extension field at its last dot (nested extension ids); "From is after To" and a new error `EmptyText` for an empty `contains` or `starts_with` text (6.10); RU-22 corrected (a rule-less badge definition does not count toward the 20); `api-rules.md` lists every public item (values, operators, `best_value`, `Zone::period`, the caps) with new caller rules, and its generator refuses a missing item. Two new tests and six extended ones, each shown red; suite and `PASS bench_rules_5000` on edee47b. Table, decisions RU-39 to RU-45 and contract notes 20 to 24 in [rules.md](rules.md), section "Verification 2"; `api-rules.md` regenerated (not settled).
* rules, verification 3 (label p4-rules-fix3, branch `phase4-rules`, 2026-11-24, 90e41af and 28b6e50): four findings, all real, all fixed: `badges()` keeps the core and other badges when an extension badge's `t_play` or field-table build fails or runs over the 2 s limit (that badge is absent, one try per call, no `BuildTooSlow`); new `editor_ops` for the rule editor's operator picker (no text or number `in`, only contains and starts_with on `core.name`, 6.10 and D44; `FieldDef.ops` stays the validator's list); `view()` takes `ext_name`, so rows and the sentence name an extension field as the picker does; new `Ns::group_label` with the six group words of 6.10; `value_text` keeps `.` as the decimal mark (one display locale in phase 4). Two new tests and two extended ones, each shown red; suite and `PASS bench_rules_5000` on 28b6e50. Table, decisions RU-46 to RU-50 and contract notes 25 to 28 in [rules.md](rules.md), section "Verification 3"; `api-rules.md` regenerated (a signature change; not settled).
* ext (M1, label p4-ext-s1, step 1 of 1, branch `phase4-ext`, 2026-11-24): protocol 1.1 on the host (groupable fields, the one-line `list` refusal, declarative badges through `ExtHost::ext_badges`, one-line caps, `protocol_min`, the `min_host` check warning, `initialize` sends 1.1), `ExtFieldSource` with `t_source_prio` and `ext_prio_gen`, the write-time kind check of `field_value`, typed values with "unknown", answer tickets, cancellable `actions.list`, `ExtQuestion` and `ext_text` (D69), `SharedState`, `ExtHost::new` owner from the app-lock proof (merged `phase4-data` at 67f465d for `AppLock`), example `extensions/examples/hello-rules`; all 20 `ext_*` ids pass, each shown to fail by a mutation; `make e2e-ext` green; decisions X-1 to X-10, five contract notes and the ui and rules hand-offs in [ext.md](ext.md). The question window itself and the Group menu are not seen live.
* ext verification 1 (label p4-ext-fix1, branch `phase4-ext`, 2026-11-24): the ten confirmed findings fixed in b73797a: a `confirm` prompt is cut by D69 in the host's prompt filter (`consent::prompt_text`), a disable made by the host at start drops the extension's fields, priority and badges and moves `ext_prio_gen`, tier and `controller_support` values are stored as their lower-case typed key (and `game_modes` as a list, found on the way), a duplicate `[[badge]]` key is refused, the settings test has the spec's cases, the `ext_text` test cuts near 300 characters, and `ext_actions_cancel_token` waits for `actions.list` and `$/cancel` instead of sleeping; the rules hand-off for badges corrected (the ui converts `ExtBadge`). Every test shown to fail (before the fix or by mutation, 11 caught). `cargo test -p lco-ext` 395 passed, clippy clean, `make e2e-ext` green. Table "Verification 1" in [ext.md](ext.md). For the final round: an extension's `confirm` prompt seen in the app's window, cut to 6 lines and 300 characters (needs the ui's `UiBridge`).
* ext verification 2 (label p4-ext-fix2, branch `phase4-ext`, 2026-11-24): the eight confirmed findings fixed in 7115087 to 08a3af5: a metadata lookup no longer hangs (and freezes every registry reader) when the host turns an extension off while starting it (the field registry is an `Arc`, readers let the lock go); an answer the Details page shows from the cache reaches `field_value` when it is behind (a first look before the identity row, a failed write, a phase 3 cache), written by the worker's lookup with the answer's time, never by the UI thread's; remove deletes the extension's `field_value` rows (the user's stay); a `confirm` prompt reaches the app without the extension's `choices` and `default`; the consent question carries "by <author>" as extension text; this row's live checks are in "For the final round" (Added by ext). Every test shown to fail (before the fix, and 30 mutations on the final code). `cargo test -p lco-ext` 401 passed, clippy clean, `make e2e-ext` green, `cargo test -p lco-ui` 599 passed. Decisions X-11 to X-14, contract notes 6 to 8 and table "Verification 2" in [ext.md](ext.md).
* ext verification 3 (label p4-ext-fix3, branch `phase4-ext`, 2026-11-24): the three confirmed findings fixed in 2805aed: the Details page ranks the saved value of an extension that is off at 0, as the rules do, so after a disable both show the same value when two sources give one field (`MetadataSource::published_priority`, read from the snapshot `source_priorities()` hands out; ties broken in the rules' order too, found on the way); a saved answer of an extension that is on but needs setup (a missing setting or key, a locked keyring) now reaches `field_value`, since its fields stay declared; an `enable` or `disable` written to state.db by another process (`lco-ext disable`) updates the declarations, badges, priorities and `ext_prio_gen` within about a second (the reaper watches `PRAGMA data_version`), whether or not the extension runs, and rebuilds run one at a time. Every test shown to fail (the three host tests on the parent commit, and 12 mutations on the final code). `cargo test -p lco-ext` 407 passed, clippy clean, `make e2e-ext` green, `cargo test -p lco-ui` 599 passed. Decisions X-15 to X-18, contract notes 9 and 10, X-3 and the rules hand-off corrected ("ranked 0"), table "Verification 3" in [ext.md](ext.md).
* theme-base (label p4-theme-base-s1, branch phase4-theme-base): step 1 of 2, every 7.2 screen in base and the four probes, zones, pointer, labels, confirm palettes; see [theme-base.md](theme-base.md).
* theme-base (M1, label p4-theme-base-s2, step 2 of 2, branch `phase4-theme-base`, 2026-11-24): merged `phase4-themekit`; twelve original runner pictograms in `themes/base/icons/` with one licence line each in `NOTICE.md` and base's `RunnerGlyphs` table (every runner Lutris lists, the ids of a copy of the user's `pga.db` and the fixture; an unknown id keeps the chip; `theme_runner_glyphs_complete`); `tests/golden/states-base.toml` (26 base-only states, base's three regions, the probes' and base's measured rectangles), the theme-base pending marks and `[probe_tests]` removed, 104 baselines for base and the four probes looked at one by one (the four `ui-confirm` states have none), `themes/_test-hostile`; fixes the pictures showed (main-menu row hints, the game menu's Undo row, badges from their data TB-14, the empty Categories line, whole info rows, `ManageList.selected`, probe layers at the top, no scroll track on an empty library), each with a test shown to fail; 22 scenario and 3 real goldens re-blessed (the glyph; "warnings (1)" in the real theme picker until ui adds the `categories` route). `theme-check` ok, `cargo test -p lco-themes` 262 ok and `make golden` ok with only `ui-confirm` pending, `api.sh` ok, `golden-real` ok, `lco-ui` 599 ok after one fix. Decisions TB-13 to TB-19, three contract notes and a user-data incident (a scaffold written into the user's theme folder by `lco-theme new` and removed, listing unchanged) in [theme-base.md](theme-base.md).
* theme-base (M1, label p4-theme-base-fix1, verification 1 fixes, branch `phase4-theme-base`, 2026-11-24): the 19 confirmed findings (16 defects) are fixed, none answered as wrong; spec-10 (the `lb_rb_roots` source) is a spec conflict sent to the lead (table "Verification 1" in [theme-base.md](theme-base.md), each with a test shown to fail first and 35 mutants, 33 caught; the badge text colour is checked by eye): the hide toast whole (`ToastStack.max-w`); `theme_api11_falls_back`; Extensions' host note and its empty text only for a running host; hidden art dimmed in base's `Card`; the grouped view draws the look's badge slot (stacked, elided at the tile's width) and the look's inset runner mark; LB/RB change the root on Home, Search and Collection on Orbit and Blades (`RootKeys`); dirty dots on a pairs row and on a page tab, the `page-icons` "dirty" convention documented in `api.slint`; tiles labelled "Tile: <name>"; Details hides unknown Organize fields; the probes' Hidden view draws the mark; the grouped focus returns to the game the user left; Left/Right step only steppable Properties rows; "Save changes to" finds a preset past the eighth; layer scrims leave the bottom bar's Close clickable; the filter's Modified marker and preset summaries; `BadgeSlot` progress, initials and readable text. 59 state baselines and `tests/golden/hidden.png` re-blessed after looking at each, the probes' `runner-glyph`, `runner-chip` and every `badge-strip` rectangle re-measured. Decisions TB-20 to TB-24, contract notes to the lead (spec-10, "Tile: " in 7.3), themekit and ui. No merge.
* theme-base (M1, label p4-theme-base-fix2, verification 2 fixes, branch `phase4-theme-base`, 2026-11-24): the 6 confirmed findings are fixed, none answered as wrong; for defects-3 the test is fixed and the jump to the ends of `Nav.roots` from Collection and Search is kept as TB-25 with a note to the lead (table "Verification 2" in [theme-base.md](theme-base.md); each new test failed before the fix or on a mutant; 36 mutants, 34 caught, 2 equivalent). The probes' Hidden view draws the look's badge slot, not the tiles' badge stack. Base's game page shows the set Organize fields read only, in two columns of one-line rows under the buttons (`FieldRow.one-line`). `PropsList` passes the focus off a Save row that turns disabled, and Down and End skip it. `RuleList` focuses the parent group after a node delete (the node is remembered when its menu opens). `ChoiceIndex` finds the current sort and grouping past the 16th entry, in the filter panes and the rule editor. New tests cover an app-moved grouped selection and the root each LB/RB goes to. `hidden-view` of the four probes re-blessed after looking at each. Suite: `theme-check` ok; `cargo test -p lco-themes` 286 ok with pending allowed; `make golden` ok with only `ui-confirm` pending; `api.sh` ok; `lco-ui` 599 ok. Decisions TB-25 to TB-29; contract notes to the lead (TB-25, the two widget additions) and ui (rule delete, Save focus, Organize fields). No merge.
* theme-base (M1, label p4-theme-base-fix3, verification 3 fixes, branch `phase4-theme-base`, 2026-11-24): the 5 confirmed findings are fixed, none answered as wrong; for spec-2 the themes follow 6.10 item 6 (option a), and the conflict with 6.0's `rule-tree` row is TB-30 with notes to the lead and themekit (table "Verification 3" in [theme-base.md](theme-base.md); each new test failed before the fix; 36 mutants, 35 caught, and the one missed showed a real defect, fixed in the second commit). The picker layers open on `Picker.selected` and follow it (note to ui: set it after "New category..." OK). On Orbit and Blades, LB/RB in the rule editor step the root (`RuleList.page`, new) and a click on a root in the Library's top bar goes to it; base's rule editor does the same under a child with `RootKeys.on`. The Filter row's "N selected" and `BadgeSlot` count over the whole list (TB-33). The probes' empty Hidden view steps the root from the ends (`Look.step-root` follows TB-25). The Presets focus moves with the "Save changes to" row. Suite: `theme-check` ok; `cargo test -p lco-themes` 291 ok with pending allowed; `make golden` ok with only `ui-confirm` pending; `api.sh` ok; no golden changed. Decisions TB-30 to TB-33. No merge.

- ui M1 step 1 (label p4-ui-m1-s1, 2026-11-24): the confirmation layer (4.4, 7.1, 12.6) and its tests; what was built, test ids, decisions, deviations, open and final-round items in [ui-m1.md](ui-m1.md).
- ui M1 step 2 (label p4-ui-m1-s2, 2026-11-24): the e2e commands of 10.2, the identity scan off the UI thread with the key remap, the pad reader and the 2 s real-load retry, `Extensions.host-state`/`host-note`, keyed lists and section models, `Hub::refocus`, `hub_organize.rs` and `hub_properties.rs`; details in [ui-m1.md](ui-m1.md) (section "M1 step 2").
- ui M1 verification 1 (label p4-ui-m1-fix1, 2026-11-24): the 18 findings fixed or answered on `phase4-ui` (`a4d0bfc` to `d3c0617` and the record commit), each code fix with a test seen to fail first; the table, suite, decisions and contract notes are in [ui-m1.md](ui-m1.md) (section "M1 verification 1"). The golden `ext-consent` is handed off (Open items).
- ui M1 verification 2 (labels p4-ui-m1-fix2 and the stopped fixer before it, 2026-11-24): the six findings fixed on `phase4-ui` (`18889db` to `fd4b5ff`): `tests/e2e/library.sh` follows D82, `Extensions.last-error` carries the host note while the host is off, no extension ask under an interim key at start-up, and no Save for a value the window cannot show in full (a row cut or elided, focused or not; a value past 4000 escaped characters is refused). Each test was seen to fail with its fix taken out; the table, suite, decisions and contract notes are in [ui-m1.md](ui-m1.md) (section "M1 verification 2"). `ext-consent` is still handed off.
- ui M1 verification 3 (label p4-ui-m1-fix3, 2026-11-24): the seven findings fixed on `phase4-ui` (`e22ae60`, `67b58ef` and the record commit): a still pointer never answers the window (a move at the place a button last saw the pointer is not a move, and a theme's held press ends when the window opens), `ui_confirm_hostile_double_click` with real pointer events, the extension command-setting window is an escaped row with the old value and a "From" line, script pointer presses count as accept presses, `ConfirmKind` and the Cancel label in `lco_themes::host`, a row click for the mouse, and no interim key the session used is minted again. Each test was seen to fail with its fix taken out; table, suite, decisions and contract notes in [ui-m1.md](ui-m1.md) (section "M1 verification 3"). `ext-consent` is still handed off.
- ui M2 step 1 (label p4-ui-s1, 2026-11-25; the first agent of this label was stopped for the install restart, the second finished it): `phase4` merged (4095944); play time through `lco-base` (5.5, R1-6, R2-1); the app lock at start, one shared state.db kept when the host is off, an in-memory state.db for `--fake` and the demo fallback (4.5, 4.6, 4.9); a library tab for every category on the strip, by id, no cap (6.5, D80); the ways in of 6.6 (main menu rows Categories and Hidden games (n), the roots, Manage categories); Hide and Unhide close the menu at once, the toasts say where the game went, with Undo (toast and last menu row, `Toasts.activate`); the last unhidden game leaves the page on empty with its Undo; the phase 3 scripts follow. Details, test ids, decisions, deviations and contract notes in [ui.md](ui.md) (section "Step 1 of 4").
- ui M2 step 2 (label p4-ui-s2, 2026-11-25): the 6.1 game menu (order, Remove from category in category views, D28/D39 greying, pinned target, Menu/F10/pad Start), Add to category (6.4: picker by id, one Undo per batch, New category...), the Categories page on the category writer under the run's `WritePolicy` (6.3, 4.3: New, Rename and the merge window, Delete with snapshot, Undo and purge, demo data refuses), Properties (6.2: pages by id, `Form::changes`/`mark_saved`, Save through the helper then state.db with the D68 gate, footer lines and error codes, Lutris-open notice, running and uninstalled games, the guard on every exit), one FIFO writer thread (9, `lint_ui_no_db` green); 28 spec ids pass (three partly), 32 mutations all killed; `check-partial MERGE=ui` red only in the goldens step 1 listed and in merge-ids' 15 ids of later steps (442 ok); the overwritten prompt, Restore previous, env pair rows and the pointer unit tests are open. Details, decisions U2-1 to U2-14 and seven contract notes in [ui.md](ui.md), section "Step 2 of 4". Ready for the install step (not installed here).
- ui M2 step 3 (label p4-ui-s3, 2026-11-25): Organizing, 6.7 to 6.12 on the `lco-query` thread (the phase 3 list until a filter, group-by, custom sort or playlist tab organizes the view): the filter panel (facets, ranges, chips, Unknown, `empty` zone Clear filters, X sort cycle keeping the user's direction), presets (apply, save, rename, Save changes, delete with Undo, cleared on leaving the Library family with one toast and Undo), group-by sections, the tag, status and custom-field managers (row menu, flags, moves, Delete with one window and Undo, the four-step field chain with multiline options), the game's Tags... (multi picker, suggestions) and Status (submenu), smart playlists with the rule editor (chains, groups, sort, limit, damaged-rule window, the unsaved guard) on the tab strip and the Categories page, engine badges, the 1.2 text entry, `Lco.features` gains `organizing`, every 1.2 callback has a handler; `phase4` not merged (already an ancestor); 37 spec ids pass (two partly), 21 not written, 43 mutations all killed; `check-partial MERGE=ui` red only in the goldens (step 2's names plus the ones the `organizing` flag changes in base, TB-14) and in merge-ids' 15 ids of later steps (480 ok), its one red e2e fixed and re-run green; `tests/e2e/run.sh` key path to Hide updated. Details, decisions U3-1 to U3-12 and six contract notes in [ui.md](ui.md), section "Step 3 of 4". Ready for the install step (not installed here).
- ui M2 step 4 (label p4-ui-s4, 2026-11-25): the seven `golden:real` states with scripts, `without` controls and baselines (each looked at; `real_states.py` installs the helper and uses one fixture folder); `lutris-console --bench` (`bench.rs`, R1-7: `bench_open_library`, `bench_ui_5000`, `bench_ui_apply_5000` PASS, `bench_group_push` FAIL at 2.7 ms against 2 ms); fixes found by them and by the gate run, each with a test: the engine asked again after flag, category and library changes (Favourite pill), the filter panel's facets on open, one-pass tab and category counts (a rebuild was about 600 ms at 5000 games), one-pass grouped pushes, a filter answer that brings its badges (`Req.badges_head`), a hidden game leaving a grouped view at once, the D82 read of `Nav.zone` after keys and route changes (hint bar); "Saving..." after 300 ms, Hide not blocked by a Properties save, the name-length error; `phase4` not merged (already an ancestor); `check-partial MERGE=ui` at 03242f2: red in lint-partial (`lint_write_sites`, fixed in 5b5f63c, re-run green), golden and golden-api (exactly step 3's names), golden-real (step 3's names plus `categories-page`, fixed in 05ea024 and re-run green twice) and merge-ids (495 ok, 5 failed: the two fixed, `bench_group_push`, two pending ui-confirm); 68 ui ids still have no test; the user's hidden-games flow shown in a hidden run with screenshots. Details, decisions U4-1 to U4-8 and five contract notes in [ui.md](ui.md), section "Step 4 of 4". Ready for the install step (not installed here).
- ui M2 verification 1 (label p4-ui-fix1, 2026-11-25 and 2026-11-26): the confirmed findings fixed or answered on `phase4-ui` (4ab67bc to the record commit), each code fix with a test seen to fail first (mutants, logs in `sandbox/lco-p4/p4-ui-fix1/`): custom field rows on Organize and their values on the game page; the overwritten-edit window (SaveWatch, Save again never writes the mask); one `ZONE_KEYS` hint table (Unhide in Hidden); flag writes, the path lookup and the id-reuse clean-up under the run's WritePolicy, the clean-up after two loads; stale games unknown, not 0; the 1.2 Properties rows (editable env `pairs` with the pair menu, the long choice picker and "Other...", Steam rows, the symbols page, readonly and longtext kinds, Restore previous); favourite Undo, edits during a save refused, the date keys, two menu and Exit rows; `bench_group_push` not fixed (decision for the lead), the ui-confirm golden marks answered (not this task's to bless); 29 more spec ids have tests, 42 ui ids still have none; the six changed real-state goldens re-blessed after looking (UPDATED.txt); the user's hidden-games flow shown in a hidden run with screenshots. Table "Verification 1", decisions V1-1 to V1-11 and nine contract notes in [ui.md](ui.md).
- ui M2 verification 1, suite (label p4-ui-fix1, 2026-11-26): `make JOBS=3 check-partial MERGE=ui` at 4a9ba18 (phase4 had not moved): every step green but golden, golden-api, golden-real (the hint bar and the favourite toast's Undo change phase 3 pictures, not re-blessed, names in ui.md "Goldens that change"; the seven ui real states and their controls PASS) and merge-ids (527 ok, 3 failed: `bench_group_push` and the two `pending ui-confirm` marks; 42 ids with no test). After it three more ids got tests (`ui_hint_undo_expires`, `ui_token_unknown_falls_back`, `ui_empty_up_enters_top`; 39 left) and a flaky step 1 test was fixed (`app_migrates_while_host_lock_held` dropped the app lock before switching the owner check off).
- e2e M3 step 1 (label p4-e2e-s1, branch `phase4-e2e`, 2026-11-26): the 21 scripts of 10.2 for the hidden-games report, the ways in, the context menu, the confirmation window (incl. `e2e_confirm_real_keyboard` through the nested KWin's EIS keyboard), categories and Lutris prunes on the fixture, Properties (launch options with Play, its control, the conflict), no Lutris config folder and the locked database; each passes and was killed by a mutant of the code it covers (16 mutants); two script commands in ui's `e2e.rs` (`kbd`, `expect entry-cursor`) and three key commands in `eiinj.c`; decisions E-1 to E-16, one deviation (E-8, the caret rectangle), eight contract notes, the suite and open items in [e2e.md](e2e.md); `make e2e-phase4` green twice, `golden` and `golden-real` green, `check-partial MERGE=e2e` red only on ids that are not this step's.
- e2e M3 step 2 (label p4-e2e-s2, branch `phase4-e2e`, 2026-11-26): the other 12 scripts of 10.2 (tab strip without runners and with a Lutris category, the runner glyph by focus and by hover, group-by, preset apply and save, the smart playlist built with the pad, tags, statuses, a custom number field in a filter, edits that survive a restart); 11 pass, `e2e_status_editor` fails because the game menu's Status row opens nothing (O-7; it passes with a one-line hub fix, C1); 22 mutants and that control, every mutant killed but one equivalent theme mutant (replaced by two that are killed); three script conditions in ui's `e2e.rs` (`tabs`, `rules-count`, `rules-sentence`); decisions E-17 to E-27, seven open app defects O-2 to O-8 with file and line (O-5: Category, Tag and Status lists in no fixed order; O-6: B from the rule editor and the organizer pages goes Home; O-7), contract notes 9 to 12 and the suite in [e2e.md](e2e.md); `make e2e-phase4` 33 of 34 twice, `golden` and `golden-real` green, `check-partial MERGE=e2e` red only on `e2e_status_editor` and ids that are not this row's.
- e2e M3 verification 1 (label p4-e2e-fix1, branch `phase4-e2e`, 2026-11-27): the 12 confirmed findings (10 defects) fixed, none answered as wrong. App defects of other rows' code, fixed because the findings asked: the game menu's Status row opens its submenu (O-7, so `e2e_status_editor` passes), the Status submenu and the rule editor's tag, category and status value pickers keep a fixed order (O-5), B from an organizer page or the rule editor returns to the Categories page (O-6), each picker of a rule chain opens on the row Rust names in base and the four probes (O-2), an operator without a value step closes its picker (O-8), "New ..." focuses the new row also on an empty page (O-3), and a load that changes no game still runs the identity scan and the category reconcile (E-4, `Hub::set_library`). `e2e_ways_in_keyboard` presses Tab; the scripts that worked around these defects take the plain path; E-5 and contract note 4 corrected; the block "Added by e2e" in "For the final round". Each fix has a test that fails with the fix taken out (7 unit and 2 theme mutants, 7 script runs on the parent build or a themes copy, and step 1's R12 again). New open item O-9 (Move up and Move down can leave the focus behind). Table "Verification 1", decisions E-28 to E-32, contract notes 13 to 15 and the suite in [e2e.md](e2e.md).

## M4 merges

### Merge 1: gate (the integrator as the lead, label p4-merge-gate, 2026-11-24)

**Merge.** `git merge --no-ff phase4-gate` (head 524ca95) into `phase4` at af53271: merge commit d37b0ee. `phase4`
had not moved since the gate branch was cut (af53271 is the merge base), so there were no conflicts and no two
designs to choose between. `cargo check` left `Cargo.lock` unchanged (the row adds no crate and no dependency).

**Contract notes applied** (the row's notes 1 to 20 in [gate.md](gate.md); commit
`p4 integrate gate: the gate row's contract notes 1 to 20 in the spec, history 15.3 part 6`). Each edit in
[../phase4-spec.md](../phase4-spec.md) is marked "M4 gate merge, gate.md note <n>"; the list of places is in
[../phase4-spec-history.md](../phase4-spec-history.md) 15.3 part 6. Two notes went to a nearby place: note 10's
"after the runner table's last row ('a step's own script')" is a paragraph after the table (its last row is the
gate self-tests), and note 18 names 12.1 M4 but extends a sentence that is in 10.7, so the text went there.
`themes/lco/api.slint` is unchanged, so `docs/themes/api-reference.md` needs no new run. Checked after the edits:
`ids.py --list` and `--defined` give the same lists on the spec before and after (the `[optionB]` marker of
note 2 changes nothing, the id was already conditional by the grammar sentence, G-2), `ids.py --undefined` and
`test_ids.py --structure` pass, `gen-theme-api-doc.py --check`, `check-docs.py --strict` and `lint_docs_phase4`
pass.

**Gate results** (JOBS=6, at 21b1db9, the contract-notes commit; the record commit after it changes only this file; logs in `~/Dev/sandbox/lco-p4/p4-merge-gate/`):

| Command | Result |
|---|---|
| `make JOBS=6 check-partial MERGE=gate` | exit 0, CHECK-ALL PASS, all 21 steps green in 23 min (load 1 to 3). Seconds: check 195, lint-partial 35, helper-test 0 ("no helper yet"), run-hidden-test 16, e2e 85, e2e-startup 42, e2e-library 19, e2e-themes 88, e2e-ext 97, e2e-focus 34, e2e-phase4 11, nested-activate 17, input-idle 47, golden 336, golden-api 130, golden-real 34, theme-check 24, install-test 54, core-readback 1, core-integration 85, merge-ids 26 (26 ok, 0 failed, 0 matched no test, 0 not measured) |
| `make JOBS=6 check-all`, run 1 | CHECK-ALL FAIL, 21 min. Red: `lint`, `bench`, `ids` (expected, below) and `golden-api`: `osk-symbols-1440`, 64 px between the two renders, a 2 x 32 px bar at 1010,930 that is the text caret, pink in the first render and in the golden, background in the second. This is the flake gate.md verification 1 recorded; the merge changes no theme, example, golden or golden script, and `phase4-themekit` 7b7d2cf fixes it (the gallery draws with reduced motion). Every other step green |
| `make JOBS=6 check-all`, run 2 | CHECK-ALL FAIL, 21 min (load 2 to 3), red only where expected. Every de0bbb8 step green, seconds: check 178, run-hidden-test 17, e2e 82, e2e-startup 41, e2e-library 20, e2e-themes 88, e2e-ext 97, e2e-focus 34, nested-activate 17, input-idle 46, golden 336, golden-api 130, golden-real 33, theme-check 24, release 0, install-test 11, core-readback 1, core-integration 85, api-doc 0, check-docs-strict 0. New steps: helper-test 0 and e2e-phase4 11 green; lint 24 red, bench 1 red, ids 0 red |

The red new steps of the full gate, both runs the same: `lint` fails only `lint_test_ids` (603 required ids, 29
have a test, 574 do not, 0 other failures; every other `lint_*` id and gate self-test prints PASS, and
`bench_line_has_profile_and_load` and `helper_tests_refuse_real_home` say "not run" until the ui and lutris
merges). `bench` exits 1 at once ("crates/lco-rules is not in the tree yet", "lutris-console has no --bench yet").
`ids`: 577 of 603 ids have no proof line, the 574 untested ones plus `lint_test_ids` (e2e merge),
`helper_tests_refuse_real_home` (lutris) and `bench_line_has_profile_and_load` (ui); by owner, base 2, themekit 7,
lutris 120, data 60, rules 84, ext 20, theme-base 5, ui 226, e2e 34 and the golden states, none of the gate; and
14 allow lines whose `removed by` is not `permanent` (G-37: one in `one_witness.allow`, one in `no_discover.allow`,
8 in `ui_no_db.allow`, 4 in `write_sites.allow`). No golden picture was re-blessed or changed (`git status` clean
after each run).

**The four fixes of the row's last round that no verifier rechecked**, rechecked here: p4-gate-v3-spec-1, the
ext, theme-base and ui rows of `tests/gate/partial.txt` have `core-readback` and `core-integration`, and
`lint_check_partial_steps_by_merge` passed in lint-partial; p4-gate-v3-spec-2, a scratch crate with two
`assert!(false)` tests under `#[cfg_attr(not(feature = "e2e"), ignore ..)]` fails `rustlints.py no_ignore` (2
failures) and `feature_tests.py` (2 hits); p4-gate-v3-defects-1, a scratch script with `rows=$(e2e_sql
/etc/hostname ..)` ends with exit 143 and its FAIL line, never reaching the next line or `PASS`; and case (f) of
`e2e_lib_fails_on_rc` passed in e2e-phase4; p4-gate-v3-defects-2, `phase4.sh` in its own session with a waiting
stand-in script: a TERM to the runner's group ends the runner with 143 and the stand-in is gone.

**Open items carried** are under "Open items" above (lines that start with "Gate merge"). For the final round:
nothing; every check of this merge is hidden and automatic.

Nothing under the four lutris-console user folders changed (the listings at the start and at the end are equal),
`~/.local/share/lutris/pga.db` kept its size and mtime (135168, 1795467432), and `~/.config/lutris` does not exist.
The row's worktree `.worktrees/p4-gate` and its target folder (51 GB) were removed after the merge passed; the branch
`phase4-gate` is kept.

### Merge 2: base (the integrator as the lead, label p4-merge-base, 2026-11-24)

**Merge.** `git merge --no-ff phase4-base` (head f84c4ce) into `phase4` at 3e5c1f6: merge commit 9d254cd. The row
changed only `crates/lco-base`, its lock line, [base.md](base.md) and two rows of this file. One conflict, in this
file: both sides added rows under "M1/M2/M3 rows" (the gate's five, the base's two); kept all seven, gate first, then
"M4 merges". No code conflict and no two designs in code. `cargo check --workspace` left `Cargo.lock` as git merged
it (`lco-base`'s dependency list gains `fnv`, a dev-dependency, and `unicase`; both were already in the lock).
`phase4-data` merged an earlier head of this branch at 81df723 with the old `FOLD_VERSION` text; data uses the
constant (its test value is its own `OLD_FOLD`), so the data merge needs no change for it.

**Contract notes applied** (base.md notes 1 to 8; commit `p4 integrate base: the base row's contract notes in the
spec, owners.txt and Cargo.toml, history 15.3 part 7`). Each spec edit is marked "M4 base merge, base.md note <n>";
the list is in [../phase4-spec-history.md](../phase4-spec-history.md) 15.3 part 7.

* Note 1 (D44): applied. The note's replacement ended with a `)` that closed nothing; it was dropped.
* Notes 2 and 7 (12.5, 12.1 rules row, 4.2): applied; 12.5 has the whole `FOLD_VERSION` text of note 7. In 4.2 the
  fold re-run compares `kv fold.version` with `lco_base::FOLD_VERSION` (named there too).
* Note 3, the lead's choice: **split** `core_cat_names`. `core_cat_names` is the fold half (in `lco-base`, base);
  the new id `core_cat_name_rules` is the D19 rules and the 6.3 texts (in `lco-core`, lutris), with the row
  `core_cat_name_rules lutris lco-core` in `tests/gate/owners.txt`; 10.6 and 10.7 say the same. Why not move the D19
  normaliser into `lco-base` (the other way, also the lutris row's proposal in lutris.md): 12.1 keeps `lco-base` a
  leaf crate of fold, natural order, play and identity; the D19 code is in two rows not merged yet (lutris and data),
  so moving it is their code change, not this merge's; and one id can only live in one crate
  (`partial_steps.sh`). The split follows 10.6, which already said only "the fold tests of `core_cat_names`" run in
  `lco-base`. `ids.py --list` and `--defined` differ from before the edits by exactly `core_cat_name_rules`;
  `test_ids.py --structure` passes, and fails when the new owners row is taken out (shown, then put back).
* Note 4 (10.7): "are base's". The owners.txt rows were already there (gate decision G-12).
* Notes 5 and 8: the root `Cargo.toml` comment above `icu_normalizer`, with note 8's ending.
* Note 6: not applied (open items: `lint_api_sigs_match` reads api-rules.md against `lco-rules` and `lco-core` only,
  and the file is not on `phase4` yet).
* `themes/lco/api.slint` is unchanged, so `docs/themes/api-reference.md` needs no new run. After the edits:
  `ids.py --undefined`, `gen-theme-api-doc.py --check`, `check-docs.py --strict` and `lint_docs_phase4` pass.

**A lead decision the row left open:** the Greek title-case split base.md "Verification 1" found (`ῇ` U+1FC7 and its
title-case `ῌ͂`, the same for alpha and omega with perispomeni and iota subscript, fold to two names) is **kept**.
Python's NFKC, casefold, NFKC (the D79 reference) gives the same split; changing it means a new fold body, a new
`FOLD_VERSION` and a re-fold of every stored name for a case only these three capital Greek letters can reach.

**Gate results** (JOBS=6, at 84e0c75, the contract-notes commit; the record commit after it changes only this file;
logs in `~/Dev/sandbox/lco-p4/p4-merge-base/`):

| Command | Result |
|---|---|
| `make JOBS=6 check-partial MERGE=base` | exit 0, CHECK-ALL PASS, all 4 steps green in 237 s (load 1 at the start, 4 at the end). Seconds: check 181 (cargo test of the workspace: 1454 passed, 0 failed, 15 ignored; `private_bus` passed), lint-partial 23 (32 PASS lines, every script exit 0), helper-test 0 ("no helper yet, skipped"), merge-ids 26 (28 ok, 0 failed, 0 matched no test, 0 not measured; `core_cat_names` and `core_play_unknown_predicate` ok) |

The full gate (`make check-all`) was not run at this merge; 12.1 runs it once after the last merge. No golden
picture was re-blessed or changed (the merge touches no theme, golden or golden script; `git status` clean after
the run).

**Open items carried** are under "Open items" above (lines that start with "Base merge"). For the final round:
nothing to run live; two facts for the end report are under "For the final round" ("Added by the base merge").

Nothing under the four lutris-console user folders changed (the listings at the start and at the end are equal),
`~/.local/share/lutris/pga.db` kept its size and mtime (135168, 1795467432), and `~/.config/lutris` does not exist.
No Lutris code ran and no window was opened. The row's worktree `.worktrees/p4-base` and its target folder (26 GB)
were removed after the merge passed; the branch `phase4-base` is kept.

### Merge 3: themekit (the integrator as the lead, label p4-merge-themekit, 2026-11-24)

**Merge.** `git merge --no-ff phase4-themekit` (head d1f1679, cut at af53271) into `phase4` at d3ddbf6: merge commit
b31fd47. One conflict, in this file: both sides added rows under "M1/M2/M3 rows" (the gate's and the base's on
`phase4`, themekit's five on the row); kept all, the themekit rows after the base rows, then "M4 merges". The
`Makefile` merged by itself: the row changed only the `golden` and `golden-real` targets (the self-tests first,
`--twice` on `golden`), which the gate had left alone. No code conflict and no two designs in code: the gate's tooling
and the row's harness meet only in those targets and in `tests/gate/step_files.txt`. `cargo check --workspace` left
`Cargo.lock` unchanged (the row adds no crate and no dependency). The row edited no contract file (`api.slint` is
unchanged, so `docs/themes/api-reference.md` needs no new run); outside its list it changed `crates/lco-themes/build.rs`
(F2), `conformance.rs`, `diag.rs`, `manager.rs`, `crates/lco-ui/examples/api_gallery.rs` and
`tests/golden/api/ignore.txt` (its "Files touched outside" sections), none of them another merged row's file.

**Contract notes applied** (commit f7a8465, `p4 integrate themekit: the themekit row's contract notes in the spec, the
gate files and the Makefile, history 15.3 part 8`). [themekit.md](themekit.md) numbers its notes per section; here
and in [../phase4-spec-history.md](../phase4-spec-history.md) 15.3 part 8 (the list of places) they are `s1-<n>`,
`s2-<n>`, `v1-<n>`, `v2-<n>`, `v3-<n>`. Each spec edit is marked "M4 themekit merge, themekit.md note <id>".

* The lead's notes, in the spec: s1-4 (10.3 default regions: `confirm-buttons`, the `hint-label` flag), s2-4 (7.3:
  Escape gives `Nav.close-layer` or the layer's own cancel; four Downs to the rule leaf), s2-5 (12.1 lead row:
  `KNOWN_ZONES`), v1-4 (10.3 review rule), v1-5 (10.4), v2-2 (10.3: `properties-launch` on the System page, the key
  `page`, the cases `NoHelper` and `OverwrittenPrompt`), v3-2 (10.3: `confirm-over-hostile` is drawn in
  `_test-hostile`).
* **v1-3 and v3-1 replace the same "Focus position" text; the lead's choice:** v3-1's wording (one key per row or tab
  after the first: 39 `Right` for 40 tabs, 40 `Down` for the picker whose "New category..." row comes first), with
  v1-3's two points kept in it (Up into the strip first; the strip walked with `Right` on every look because LB/RB
  change roots on Orbit and Silver Blades, 6.5). s1-3 was withdrawn by the row.
* The e2e-gate notes (the gate is merged, so the integrator applies them): `tests/gate/step_files.txt`: `golden` reads
  `states.py`; `golden-real` reads `real_states.py`, `env.txt` and also `states.py` (`real_states.py` imports it, so
  this goes one file past the note); `golden-api` reads `env.txt`. s2-2's "the step that runs the probe ids": they run
  in `check` and `merge-ids`, which every partial gate runs and the file does not list, and `probe.rs` is under
  `crates/lco-themes/`, already in the `golden`, `golden-api` and `theme-check` lines, so no line was added for it.
  `tests/gate/partial.txt`: `owns themekit` gains `tests/golden/states.py` and `real_states.py` (the harness behind
  `run.sh` and `real.sh`); `lint_check_partial_steps_by_merge` passes, and fails when `golden-real` is taken out of the
  themekit row ("the step golden-real reads tests/golden/states.py, a path of themekit"; shown, then put back).
  `Makefile` `theme-check` runs `target/debug/lco-theme screens --require 1.2 --builtin themes --lib themes/lco --user
  /nonexistent`: the note has two wordings (`--lib themes/lco` and `--user /nonexistent`); both are kept, so a theme id
  that is not built in is never looked up in the user's theme folder. It prints `base: screens ok for 1.2` on this tree
  (no `_probe-*` folder yet) and exits 1 on a scratch copy of `themes/` without `base/screens/filter.slint`
  ("filter MISSING").
* s1-2: nothing to apply; the gate skips pending states through `LCO_GATE_MERGE` (90 pairs `SKIP ... pending` in the run).
* The notes for ui and theme-base are code in their rows: carried under "Open items" (lines "Themekit merge, for the ...").
* After the edits: `ids.py --list` and `--defined` give the same lists on the spec before and after (612 ids);
  `ids.py --undefined`, `test_ids.py --structure`, `gen-theme-api-doc.py --check`, `check-docs.py --strict` and
  `lint_docs_phase4` pass.

**What the merge broke** (fixed in 1f41524, `p4 integrate themekit: write_sites allow line for the mock's helper path
text`): `lint_write_sites` failed in lint-partial and merge-ids. The mock's no-helper row (state
`properties-no-helper`) names `lco_lutris_helper.py` as display text, and the lint counts that file name as a helper
spawn; the row had no gate to see it. A `permanent` line in `tests/lint/write_sites.allow` (`crates/lco-themes/src/mock.rs
| properties_form`): the mock runs nothing. Red in run 1, PASS in run 2.

**Gate results** (JOBS=6; logs in `~/Dev/sandbox/lco-p4/p4-merge-themekit/`, `run1-logs/` and `run2-logs/`):

| Command | Result |
|---|---|
| `make JOBS=6 check-partial MERGE=themekit`, run 1, at f7a8465 | CHECK-ALL FAIL in 20 min. Red: `check` 22 s (`private_bus::real_code_paths_against_stand_in_services`, `Err(Busy)` from `p.perform(PowerAction::Restart)` at `crates/lco-desktop/tests/private_bus.rs:535`, the `lco-desktop` race of the gate-merge open item; the merge touches nothing in `lco-desktop`; cargo stopped there, so the crates after it were not tested in this run), `lint-partial` 34 and `merge-ids` 69 (both `lint_write_sites`, above). Green: helper-test 0, e2e-themes 91, golden 777, golden-api 130, golden-real 65, theme-check 33 |
| `make JOBS=6 check-partial MERGE=themekit`, run 2, at 1f41524 | exit 0, CHECK-ALL PASS, all 9 steps green in 1358 s (23 min; load 1.7 to 3.4). Seconds: check 199 (cargo test of the workspace: 1486 passed, 0 failed, 15 ignored; `private_bus` passed; the five `probe.rs` tests skip, pending theme-base, as `LCO_GATE_MERGE` allows), lint-partial 23 (32 PASS lines, every script exit 0), helper-test 0, e2e-themes 88, golden 752 (`golden_every_region_has_control`, `golden_env_font_change_exits_3`, `golden_twice_in_make`, `golden_hint_region_catches_label_change` and `golden_negative_control_library-focus-chip` PASS, the harness 16 ok lines, five controls SKIP pending; 53 scenarios rendered twice, exact and equal to the goldens; 90 state pairs SKIP pending), golden-api 131 (26 pictures exact twice and equal to the goldens), golden-real 63 (the real harness 6 ok lines, 8 scenarios equal, the 7 rows and their controls SKIP pending ui), theme-check 33, merge-ids 69 (35 ok, 0 failed, 0 matched no test, 0 not measured; the seven themekit ids of `owners.txt` ok) |

The full gate (`make check-all`) was not run at this merge (12.1 runs it once after the last merge); from this merge
until the theme-base merge its `check` step would fail on the pending `probe.rs` tests, by design.

**The fixes of the row's last round that no verifier rechecked**, rechecked on the merged tree (mutant logs in
`mut/`, each mutant reverted and the test green again after it): p4-themekit-v3-spec-2, the harness line
"confirm-over-hostile is required in _test-hostile, as states-base.toml writes it" is ok in both runs (a row drawn in
base only fails "the row draws it in ['base'] only"); v3-spec-3, the row holds `script = "Down*40"` and no `focus`,
and `the_long_picker_state_walks_to_its_last_row` is ok and fails with the row changed to `Down*39`; v3-spec-5,
`the_mock_shows_steam_time_as_unknown` is ok and fails with the Steam check of the mock's `game_row` switched off;
v3-spec-6, `LONG_ARGS` counted here is 150 characters, and `the_control_flags_remove_one_element_each` fails with
`-dx12` put back (155, "right: 150"); v3-defects-1, the harness lines "a pair the list does not name is measured
against its baseline ..." and "a listed pair whose kept picture is of an earlier signature ..." are ok in both runs;
v3-defects-2, the real harness line "--update under a changed font environment exits 3 and writes no baseline" is ok
in both runs (rc 3, no baseline, nothing listed). Not repeated: the row's mutants of the two harness fixes.

**Golden pictures:** none re-blessed and none changed (`git status` clean after each run; `UPDATED.txt` lists no
pair, so there was nothing to sign).

**Open items carried** are under "Open items" above (lines that start with "Themekit merge"). For the final round:
nothing new from this merge; the hidden-games way in of the user's report is ui's and is checked at the ui merge.

Nothing under the four lutris-console user folders changed (the listings at the start and at the end are equal),
`~/.local/share/lutris/pga.db` kept its size and mtime (135168, 1795467432), and `~/.config/lutris` does not exist.
No window was opened on the desktop (every render ran in the nested KWin of `run-hidden.sh`). The row's worktree
`.worktrees/p4-themekit` and its target folder (47 GB) were removed after the merge passed; the branch
`phase4-themekit` is kept.

### Merge 4: lutris (the integrator as the lead, label p4-merge-lutris, 2026-11-24)

**Merge.** `git merge --no-ff phase4-lutris` (head abd4b7c) into `phase4` at db81a1b: merge commit e7c8c79. The row had
merged an earlier head of `phase4-gate` (its a6dc798, for the helper tests), so the merge base is 61f5e11. Files changed
on both sides: `Cargo.toml`, `Cargo.lock` and this file. One conflict, in this file: both sides added lines under "For
the final round" (the base merge's line; the row's "Added by lutris" block) and rows under "M1/M2/M3 rows" (the gate's,
base's and themekit's on `phase4`; the row's six); kept all, the lutris rows after the themekit rows, then "M4 merges".
`tests/lint/no_discover.allow` merged by itself to its header (the row removed the gate's `hidden_launch.rs` line,
2a55365), as the row's note v3-4 asks. No code conflict and no two designs in code: the gate, base and themekit rows
did not touch the row's files. `Cargo.toml` gains `regex = "=1.13.2"` (note v1-7); `cargo check --workspace` left
`Cargo.lock` as git merged it (`lco-core` gains `icu_normalizer`, `lco-base`, `regex` and `sha2`, and as
dev-dependencies `lco-desktop`, `lco-state` and `libc`; all were already in the lock).

**Contract notes applied** (commit 06db43b, `p4 integrate lutris: the lutris row's contract notes in the spec, the gate
files, docs/api.md and lib.rs, history 15.3 part 9`). [lutris.md](lutris.md) has a "Contract notes" list per step and per
verification; here and in [../phase4-spec-history.md](../phase4-spec-history.md) 15.3 part 9 (the list of places) they
are `s1-<n>` to `s3-<n>` and `v1-<n>` to `v3-<n>` by bullet. Each spec edit is marked "M4 lutris merge, lutris.md note
<id>".

* The spec (the lead's notes): 4.3 Delete and its Undo (s1-2: L1-2, L1-3), the check after the commit (v3-1); 4.4 the
  component (`python3 -I`, `--check-helper [--python <path>]`, s2-3), `info`'s `cause` and the rows `journal` (with
  L2-1: the reconcile is that call) and `option-table` (s2-2), `not-installed` and the bad backup name (s2-4), the
  three codes `import-failed`, `config-dir-appeared`, `internal` in step 9 and the 6.2 list (s2-1); D55's `/proc` rule
  (s3-9, L3-1, L3-2); 6.2 the watch's rules and calls (v1-2); 6.4 the Undo of an add (L1-4, from the row's result);
  4.8 the backup folder of the policy (v2-1), the `cats restore` matching (v2-2), `favorite` and `.hidden`, nothing
  missing, the source snapshot kept and the exit codes 0 to 3 (s3-9, v1-3, v2-2; "2" also covers a `--state-db` that is
  not allowed, as `cli_cats.rs` does); 4.8 and 4.9 the one folder resolver `discover_paths` (v1-1); 4.9 the `Fixture`
  member check (v3-2); 10.1 "Baselines" (v3-4); 10.6 the `live_*` command (s3-7); 10.9 the two script ids (s3-6); 11
  L0 (s3-9: the copy's layout, `live-run.sh`; v1-3: the journal files), a paragraph on `live-check.sh` after the live
  table (s3-9, L3-19) and the probe's clause on the clean-up switch (v1-4); 12.1 the snapshot inside
  `clear_game_categories` (L1-9) and the row's extra files and ids (s3-11, v1-5, s3-4); 12.3 the README exit codes
  (v2-2). The README lines themselves are the M4 docs commit (12.3); README has no `cats restore` line yet.
* `ids.py --list` gives the same 612 ids before and after; `--defined` gains only `live_check_undo_list` (exempt by
  the `live_` prefix); `check_real_ymls_shapes` has no prefix of 10.6, so `ids.py` does not read it as an id (10.9 says
  so). `ids.py --undefined`, `test_ids.py --structure`, `gen-theme-api-doc.py --check`, `check-docs.py --strict` and
  `lint_docs_phase4` pass. `themes/lco/api.slint` is unchanged, so `docs/themes/api-reference.md` needs no new run.
* **The lead's choice for `write_sites.allow` and `ui_no_db.allow`:** the row proposed `*` lines for `cli_cats.rs`
  (step 3) and later one line per function with `removed by` = `never` (Verification 2). Applied: one line per
  function (`(top level)`, `run`, `check_helper_line`, `with`, `read_state_identities` in `write_sites.allow`;
  `(top level)`, `read_state_identities`, `identity_probe` in `ui_no_db.allow`), each `permanent`. Why: a `*` line would
  let any new call in that file pass unseen, while per function a new call site in a new function fails the lint;
  and `never` is no value the gate knows (the full gate's `ids` step lists every line that is not `permanent`, G-37,
  and the command-line entries are permanent). No line for `crates/lco-core/examples/cats_op.rs` (s3-1): it has no hit
  (`{CatRef, Writer}` are types; the lint counts lower-case items), so the line would be stale and fail.
* `tests/lint/ignore.allow`: the six `step=core-readback` lines of s3-3 (they replace s1-1 and s2-9). `tests/gate/owners.txt`:
  the four `cli_cats.rs` ids moved to the lutris section as `lutris lco-ui` (s3-4). `tests/gate/partial.txt` `owns lutris`:
  the new `lco-core` modules of v1-5, plus `crates/lco-core/examples/cats_op.rs` and `scripts/check-real-ymls.sh` (the
  row's files, 12.1 now lists them; no gate step reads either outside the lutris row's steps).
* `crates/lco-core/src/lib.rs`: the doc of `Error::Refused` (v3-3). `docs/api.md`: a section "Phase 4: the lutris row"
  with the lines of s2-6, s3-10, v1-6, v2-4 and v3-7.
* **`docs/phase4/api-lutris.md` settled** ("Settled by the lead at e7c8c79", 12.1 M1 exit): read, and
  `lint_api_sigs_match` passes on its 222 items and fails when one is changed (`FIXTURE_ID_MIN` set to 900_001 in the
  file: "not in the source of lco-core, lco-desktop byte for byte"; put back). The gate-merge line about "checks every
  non-comment line" does not apply to it (the sentence is not in the file).
* Not applied, by choice: s1-3 (move the D19 rules to `lco-base`; the base merge kept them in `lco_core::categories`,
  base.md note 3, and `core_cat_name_rules` is lco-core's); the extra tests that are not spec ids (v1-9, v2-6, v3-8, and
  step 3's): the row says they are not spec ids, and naming `core_*` or `ui_*` tokens in 10.9 would make them required
  ids; they run in `check` (cargo test) with every other test. s2-10 and s3-8 (G-22) were already in `check-all.sh` and
  `partial.txt`. The notes for ui and data are carried under "Open items" (lines "Lutris merge").

**What the merge broke** (fixed in two commits):

* 542c578, `p4 integrate lutris: the partial_steps self-test asks for the ignored-id rule and step, not one id`: with the
  readback tests in `ignore.allow`, the checker's core-readback message names `core_cat_create_assign` first, and the
  self-test case "ext without core-readback" still looked for `it_cat_lutris_readback` (red in `partial_steps.sh` before
  the run). It now asks for the rule's message and the step; the case "ui without core-integration" still names
  `it_cat_lutris_readback` (its only ignored id there). With the checker changed to skip core-readback the self-test
  fails ("the checker passed a broken partial.txt (ext without core-readback)"); put back, it passes.
* 216d5f7, `p4 integrate lutris: name_rules_texts is the spec id core_cat_name_rules, with the names of 10.1 written
  out`: merge-ids of run 1 found no test for `core_cat_name_rules` (the base merge split the id; the row's test was
  `name_rules_texts`). Renamed, and the names 10.1 lists (`.x`, `all`, `favorite`, `Favourites`, `Favorites`) and the
  built-in titles are now asserted as literals (the old loops only read the constants back). With `"favorites"` taken
  out of `RESERVED_FOLDS` the test fails; put back, it passes.

**Gate results** (JOBS=6; logs in `~/Dev/sandbox/lco-p4/p4-merge-lutris/`, `run1-logs/` and `run2-logs/`; the
record commit after 216d5f7 changes only this file):

| Command | Result |
|---|---|
| `make JOBS=6 check-partial MERGE=lutris`, run 1, at 542c578 | CHECK-ALL FAIL in 1063 s. Red only `merge-ids` 175 s (159 ok, 0 failed, `NO MATCH core_cat_name_rules`, exit 2). Green, seconds: check 203, lint-partial 67, helper-test 43, e2e 86, e2e-startup 41, e2e-library 20, e2e-themes 119, e2e-focus 35, nested-activate 17, golden-real 63, install-test 91, core-readback 8, core-integration:basic 95 |
| `make JOBS=6 check-partial MERGE=lutris`, run 2, at 216d5f7 | exit 0, CHECK-ALL PASS, all 14 steps green in 997 s (17 min; load 2.3 at the start, about 3 during). Seconds: check 206 (cargo test of the workspace: 1576 passed, 0 failed, 21 ignored; `private_bus` passed; the five `probe.rs` tests skip, pending theme-base, as `LCO_GATE_MERGE` allows), lint-partial 69 (33 PASS lines, every script exit 0; `lint_api_sigs_match` checks api-lutris.md), helper-test 43 (65 tests), e2e 83, e2e-startup 41, e2e-library 20, e2e-themes 88, e2e-focus 34, nested-activate 17, golden-real 64 (16 PASS lines, 14 pending states skipped), install-test 59 (54 ok, `PASS install_refuses_e2e_binary`, `PASS install_test_helper_runs`), core-readback 8 (`core_cat_create_assign`, `core_cat_rename`, `core_cat_delete`, `core_cat_unassign`, `lutris_reads_console_writes`, `it_cat_lutris_readback` and `categories_roundtrip_with_lutris_api` ok), core-integration:basic 91 (ALL GREEN, 117 PASS lines, `PASS it_cats_restore_cli`, `PASS it_identity_real_lutris`), merge-ids 174 (160 ok, 0 failed, 0 matched no test, 0 not measured) |

Before the contract notes (at e7c8c79) `make lint-partial` failed exactly the three lints the row named (`lint_no_ignore`:
the six readback tests; `lint_ui_no_db`: four hits in `cli_cats.rs`; `lint_write_sites`: five hits in `cli_cats.rs`), and
`make check` without `LCO_GATE_MERGE` failed only the five pending `probe.rs` tests (the themekit-merge line).

**Not in the gate, run once here:** `tests/live/selftest.sh` (all seven ids, no step of the gate runs it): `PASS` for
`live_backup_script_roundtrip`, `live_restore_script_roundtrip`, `live_backup_refuses_while_running`,
`live_run_sets_game_id`, `live_throwaway_script_writes_out`, `live_check_undo_list` and `check_real_ymls_shapes`, 69 ok
lines, exit 0 (`live-selftest.log`).

The full gate (`make check-all`) was not run at this merge (12.1 runs it once after the last merge). **Golden pictures:**
none re-blessed and none changed (`git status` clean after each run). The row's last round had nothing left
unverified ("Not re-verified after the last fix: none"), so no fix was rechecked by hand beyond the gate.

**Open items carried** are under "Open items" above (lines that start with "Lutris merge"). For the final round: nothing
new from this merge; the row's live items are under "Added by lutris" there, and L1 to L5 of spec 11 use the scripts this
merge brought in.

Nothing under the four lutris-console user folders changed (the listings at the start and at the end are equal, 94
entries), `~/.local/share/lutris/pga.db` kept its size and mtime (135168, 1795467432), and `~/.config/lutris` does not
exist. Every Lutris run (helper-test, core-readback, core-integration, the live selftests) used a fixture inside
`isolate.sh`; no window was opened on the desktop. The row's worktree `.worktrees/p4-lutris` and its target folder
(44 GB) were removed after the merge passed; the branch `phase4-lutris` is kept.

### Merge 5: data (the integrator as the lead, label p4-merge-data, 2026-11-24)

**Merge.** `git merge --no-ff phase4-data` (head b791d08) into `phase4` at 754b8b9: merge commit 52f045c. The row had
merged an earlier head of `phase4-base` (90fd64c) and of `phase4-lutris` (231945b, which brought `phase4-gate` too), so
git found two merge bases (06d12a6 and 81df723). Files changed on both sides: `Cargo.lock`,
`crates/lco-ui/src/cli_cats.rs`, `tests/integration-core/identity-real-lutris.sh` and this file. One conflict, in this
file: the row's rows under "M1/M2/M3 rows" (its copy of the base step 1 row, its own five rows); kept the five data rows
after the lutris rows and dropped the row's copy of the base row (the same line is already there). `cli_cats.rs` (one
`Error::NeedsOwner` arm) and `identity-real-lutris.sh` (`part_rename`, `rename_steps`) merged by themselves; the row's
lutris parent (06d12a6) is an ancestor of the lutris head merged at merge 4, so nothing of the lutris row went back. No
code conflict and no two designs in code. `cargo check --workspace` left `Cargo.lock` as git merged it (`lco-state` gains
`icu_normalizer`, `lco-base` and, as a dev-dependency, `lco-core`; all were already in the lock).

**What the merge needed** (two commits):

* 2397c57, `p4 integrate data: one test holds the D19 name rules of lco-core and lco-state to the same answers`: the base
  merge left the two copies of the D19 rules to this merge ("Base merge, for the data merge"). They agree:
  `crates/lco-state/tests/name_rules.rs` `name_rules_match_lco_core` checks `normalize_name` on 38 names (white space,
  NFD, case, NFKC, the reserved and built-in names, 60 and 61 characters before and after NFC, a leading dot) and
  `check_name` for a category against six lists of names, the five refusals (each reached), their 6.3 texts and the two
  constants. Shown red by five of six changes (logs in `~/Dev/sandbox/lco-p4/p4-merge-data/mut/`): lco-state's
  `normalize_name` without NFC, its limit counted in bytes, its leading dot not refused, lco-core's duplicate compared
  without normalising, lco-core's limit at 60; lco-core with its `builtin_names()` check dropped stays green (an
  equivalent change: every built-in title folds to a `RESERVED_FOLDS` entry). The copies were not merged into one: the
  base merge kept lco-core's (`core_cat_name_rules`), lco-state cannot depend on lco-core (12.1), and a `lco_base::names`
  module changes two settled APIs; D19 now says they move there in phase 5 (note 3).
* `tests/lint/sql_format.allow` and `one_witness.allow` (note 1, in the contract-notes commit): before them
  `no_sql_format.sh` failed on `crates/lco-state/tests/epoch.rs` `state_epoch_every_table` (6 hits) and `one_witness.sh`
  on the stale `identity.rs` `lutris_fingerprint` line; with them both pass.

**Contract notes applied** (commit 82e3d83, `p4 integrate data: the data row's contract notes in the spec, the gate files,
docs/api.md and api-data.md, history 15.3 part 10`, and bbd94ca for the 5.4 answer below). [data.md](data.md) numbers
its notes 1 to 19 after step 1, whose three bullets are `s1-1` to `s1-3` here. Each spec edit is marked "M4 data merge,
data.md note <id>"; the list of places is in [../phase4-spec-history.md](../phase4-spec-history.md) 15.3 part 10.

* Applied as written: s1-1 and 14 (4.2), s1-2 (4.8), 2 (6.3), 4, 5, 7, 8, 9 and 14 (4.5), 12 (4.3 Create and
  Rename), 13 (4.3 Add, step 2), 11 (4.7 rule 1), 19 (5.4), 17 (6.9, 6.12), 15 and 18 (6.12), 16 (12.1, the lutris row;
  the data row also lists its minimal changes outside `crates/lco-state/`, as the lutris merge did for its row). Note 8
  ("after the paragraph of the gone row") went to the end of the gone row's cell of the 4.5 table, and note 14's 4.5
  half to the end of the twin row's cell; both rows are table cells. Note 3 was changed: the note says phase 4 keeps the
  rules in `lco-state` only, but `lco_core::categories` has its own copy since the lutris merge, so D19 names both copies
  and the test that holds them equal.
* **The lead's answers to the row's questions:** note 11, keep the same-second guard of rule 1 (the spec now says it;
  without it two games made in one second whose ids shift trade keys). Note 12, a rename onto a gone row's name moves the
  gone row to a suffix and does not merge it (nothing the user did names it). Note 17, a status or field Undo uses a new
  id when its old one is taken; no `AUTOINCREMENT` rebuild in phase 4 (rules hold keys, D46). Note 18, a respelled option
  is rewritten in the stored rules; lco-rules keeps comparing enum values exactly. Note 10, "Open items" ("Data merge,
  the lead's answer to data.md note 10"): the stable-set rule, not built here. Verification 3's open item on
  `clear_cats_stale`: yes, `lco-library` bumps `identity_gen` after it too (5.4, bbd94ca).
* Not built: note 13's `lco-core` half (`find_category`, the lutris row's code; the spec has the note's text with a mark
  that it is open; "Open items").
* `docs/phase4/api-data.md` **settled** ("Settled by the lead at 52f045c", 12.1 M1 exit); its sentence on what
  `lint_api_sigs_match` compares is now the whole-item rule (the gate-merge line about "checks every non-comment line"
  is closed for this file). The lint passes on 396 items (api-data 174, api-lutris 222) and failed when one data item was
  changed (`LOCK_FILE` as `"app.lck"`; put back). `docs/api.md` has a section "Phase 4: the data row".
* `ids.py --list` and `--defined` give the same 612 and 638 lines before and after the spec edits (`name_rules_match_lco_core`
  has no prefix of 10.6, so it is no id); `ids.py --undefined`, `test_ids.py --structure`, `gen-theme-api-doc.py
  --check`, `check-docs.py --strict` and `lint_docs_phase4` pass. `themes/lco/api.slint` is unchanged, so
  `docs/themes/api-reference.md` needs no new run.

**Gate results** (JOBS=6, at 82e3d83, the contract-notes commit; bbd94ca changes only spec and history text, and the
record commit after it only this file; logs in `~/Dev/sandbox/lco-p4/p4-merge-data/gate-run1.log` and
`target/gate/` of the worktree):

| Command | Result |
|---|---|
| `make JOBS=6 check-partial MERGE=data` | exit 0, CHECK-ALL PASS, all 8 steps green in 783 s (13 min; load 1.3 before the run and 1.4 after it). Seconds: check 219 (cargo test of the workspace: 1687 passed, 0 failed, 21 ignored; `private_bus` passed), lint-partial 72 (17 scripts, 33 PASS lines; `lint_api_sigs_match` checks api-data.md and api-lutris.md, `lint_no_sql_format` and `lint_one_witness` pass with note 1), helper-test 44 (65 tests), e2e 90, install-test 72 (54 ok, `PASS install_refuses_e2e_binary`, `PASS install_test_helper_runs`), core-readback 9 (the seven readback tests ok), core-integration 94 (whole script, `LCO_IT_PART=all`: ALL GREEN, 118 PASS lines, `PASS it_cats_restore_cli`, `PASS it_identity_real_lutris`, `PASS it_identity_real_lutris_rename`; the ignored lco-ui test `identity_with_real_lutris_operations`, whose assertion the row changed to `to: LATEST`, ok), merge-ids 178 (220 ok, 0 failed, 0 matched no test, 0 not measured; `it_identity_real_lutris_rename`, `migrate_phase2_home` and `state_open_requires_app_lock` among them) |

Nothing the merge broke showed in the gate: before it, the two allow lines of note 1 were the only failures
(`lint-partial` passed once they were in, at 52f045c plus the two files, 98 s). The full gate (`make check-all`) was
not run at this merge (12.1 runs it once after the last merge). **Golden pictures:** none re-blessed and none changed
(`git status` clean after the run). The row's last round had nothing left unverified ("Not re-verified after the last
fix: none"); its fixes are in the merged code and ran in `check` and merge-ids.

**Open items carried** are under "Open items" above (lines that start with "Data merge"). For the final round: the
row's items are under "Added by data" there.

Nothing under the four lutris-console user folders changed (the listings at the start and at the end are equal, 94
entries), `~/.local/share/lutris/pga.db` kept its size and mtime (135168, 1795467432), and `~/.config/lutris` does not
exist. Every Lutris run (helper-test, core-readback, core-integration) used a fixture inside `isolate.sh`; no window was
opened on the desktop. The row's worktree `.worktrees/p4-data` and its target folder (67 GB) were removed after the merge
passed; the branch `phase4-data` is kept.

### Merge 6: rules (the integrator as the lead, label p4-merge-rules, 2026-11-24)

**Merge.** `git merge --no-ff phase4-rules` (head 3ac52d7) into `phase4` at b7ca4b5: merge commit 0b9e19a. The row had
merged `phase4-gate` (3b35667) and an earlier head of `phase4-data` (480d089) and was cut from `phase4-base` (f84c4ce), so
git found three merge bases. Files changed on both sides: `Cargo.toml`, `Cargo.lock`, `crates/lco-core/Cargo.toml` and
this file. Three conflicts:

* this file: the row's side held its own copies of the base and data rows (from its merges) and its five rows under
  "M1/M2/M3 rows"; kept every line of `phase4` and added the five rules rows after the data rows (the copies were
  already there word for word, checked line by line before dropping them).
* `crates/lco-core/Cargo.toml`: both sides added the `lco-base` dependency (the row as `{ workspace = true }`, the lutris
  merge as `.workspace = true` with `icu_normalizer` after it); kept `phase4`'s lines, which hold both.
* `Cargo.lock`: taken from `phase4` and regenerated with `cargo check --workspace --all-targets`; the result is
  `phase4`'s lock plus the row's 40 lines (`jiff` 0.2.18, `jiff-static`, the `lco-rules` package) and equals the row's
  lock plus the lutris merge's `lco-core` dependencies. No crate was downloaded (all in the local cache).

`Cargo.toml` (the `lco-rules` member and workspace dependency) and the row's `lco-core` files `sort.rs` and `search.rs`
merged by themselves. No code conflict and no two designs in code: no merged row touched `crates/lco-rules` or the two
`lco-core` files.

**What the merge needed** (6f07ab2, `p4 integrate rules: an empty in, has_all or has_none list is the 6.10 error that
blocks Save (the lead's answer to RU-5)`): the row left RU-5 for the lead (an empty list was a "wrong value" warning, so
Save was allowed, while 6.10 says the multi-toggle picker "needs at least one value, else `RuleNode.error`"). The lead
follows 6.10, as the row did for an empty text (RU-43): new `DiagKind::EmptyList` (an error, `is_error`) with the text
`EMPTY_LIST` "Pick at least one value"; `list()` in `compile.rs` gives it for an empty array (a value that is not an
array stays `BadValue`). The node is still NULL, so the list of games is unchanged; only Save and the row's
error/warning change. `rules_bad_value` now checks six fields and operators (`core.year in`, `core.runner in`,
`state.status in`, `state.tag has_all` and `has_none`, `lutris.category has_all`): the kind, the text, `can_save()`
false, no game, and `view()`'s `error` set and `warning` empty; and a non-array value stays a warning. Shown red by the
old `list()` (`left: [BadValue] right: [EmptyList]`) and by `EmptyList` left out of `is_error` (`can_save()` true); logs
in `~/Dev/sandbox/lco-p4/p4-merge-rules/mut/`. 6.10 says so ("the lead at the M4 rules merge, against
rules.md RU-5"). `cargo fmt --check` and clippy `-D warnings` of `lco-rules` ok.

**Contract notes applied** (commit 1fb53ba, `p4 integrate rules: the rules row's contract notes in the spec, the API
draft, api.slint, docs/api.md, history 15.3 part 11`). [rules.md](rules.md) numbers its notes 1 to 28 across step 1,
step 2 and the three verifications. Each spec edit is marked "M4 rules merge, rules.md note <n>"; the list of places is
in [../phase4-spec-history.md](../phase4-spec-history.md) 15.3 part 11.

* Applied as written: 2 (5.4 step 5), 3 (5.2), 4 (5.3), 10 (5.7 Sort), 11 (5.9), 12 and 18 (10.8), 13 (5.8 `new`), 16
  (5.4 stamp), 20 and 28 (5.3), 21 and 22 (5.7, 9), 23 and 27 (5.8, 9), 26 (5.2, 6.10, `docs/phase4-api-1.2.slint.txt`
  line 78, `themes/lco/api.slint` line 604; `docs/themes/api-reference.md` regenerated, one line).
* Note 5 went one step past its text: besides the two sentences, the SQL block of 5.4 now matches the code
  (`length(f.v_text) BETWEEN 1 AND 200`, `f.source` last in the window's order), so the spec's reference SQL and
  `conn.rs` agree.
* Notes 9, 17 and 27 (second half) edit the same sentence of section 9's `lco-query` row: 17 replaces the bracket, 27's
  clause is added inside the new parenthesis ("a badge window keeps its other badges, RU-50"), 9's after "only the
  newest runs afterwards".
* Note 6, the lead agrees: N of the Steam hint counts the Steam games of `t_game`, installed or not. 5.5's own test
  `rules_play_steam_uninstalled` already says "the hint count N includes it", so the sentence only states it where the
  hint is defined.
* Notes 7 and 14: nothing to write. `tests/gate/owners.txt` already has every id of rules.md's tables (81 ids, checked
  one by one) as `rules lco-rules` (directly or by the `rules_ext_field_*` row), the two `lco-core` ids as
  `rules lco-core`, and `bench_rules_5000` as `rules script` (gate G-12); merge-ids ran them all.
* **Notes 1 and 15, the lead's choice: not applied.** `ExtFieldDecl` gets no `ext_name`. The row built the "<extension
  name>: " prefix of 5.3 "Labels" on a caller-supplied `ext_name: &dyn Fn(&str) -> Option<String>` (`display_label`,
  `rule_fields`, `view`; RU-7, RU-47), which the settled `api-rules.md` now fixes; the prefix is made in Rust either
  way, as 5.3 asks. A field in `lco-base` would give a second source for the same name, would be read by no code, and
  would break `phase4-ext`'s `ExtFieldDecl` literal in `decls.rs` at the ext merge. The ui builds the closure from the
  extension host's manifests and passes the same one to every call ("Open items").
* Note 8 (`hub.rs`, ui's file): carried to the ui merge ("Open items", "Rules merge, for the ui merge"). Not fixed here:
  the change spans `tab_games`, `hidden_games` and `search_games` of a file the ui row is still changing.
* Notes 19, 24, 25: `api-rules.md` regenerated and settled (below).
* `docs/api.md`: a section "Phase 4: the rules row". After the edits: `ids.py --list` (612) and `--defined` (638) give
  the same lines before and after (the bench case names have no prefix of 10.6), `ids.py --undefined`, `test_ids.py
  --structure`, `gen-theme-api-doc.py --check`, `check-docs.py --strict` and `lint_docs_phase4` pass.

**M1 exit: the signatures settled** (dd50f19, `p4 lead: settle the M1 signatures`). `api-rules.md` was made again on
the merged tree by the row's generator (copy `~/Dev/sandbox/lco-p4/p4-merge-rules/gen_api.py`, pointed at
`.worktrees/p4`): against the row's file the only changes are the header and the `EmptyList` items of 6f07ab2 (the
generator's completeness check first refused the new `EMPTY_LIST`, which was then added to its list), so the row's file
had not drifted from the code. `api-data.md` made again by data's generator on the merged tree is the same as the
settled file from "Rules for the caller" on. All three files now say "Settled by the lead at 1fb53ba" (api-data and
api-lutris also name their first settling, 52f045c and e7c8c79). `lint_api_sigs_match`: PASS, 630 items (api-data 174,
api-lutris 222, api-rules 234); with `EMPTY_LIST` changed in `api-rules.md` it fails ("api-rules.md:1509: not in the
source of lco-rules, lco-core byte for byte"; put back).

**Gate results** (JOBS=6, at dd50f19; the record commit after it changes only this file; logs in
`~/Dev/sandbox/lco-p4/p4-merge-rules/gate-run1.log` and `run1-logs/`):

| Command | Result |
|---|---|
| `make JOBS=6 lint-partial` before the gate, at dd50f19 | exit 0 in 73 s, every script PASS |
| `make JOBS=6 check-partial MERGE=rules` | exit 0, CHECK-ALL PASS, all 10 steps green in 958 s (16 min; load 2.7 at the start, 3.2 at the end). Seconds: check 233 (cargo test of the workspace: 1796 passed, 0 failed, 21 ignored; `private_bus` passed), lint-partial 68 (17 scripts, 33 PASS lines; `lint_api_sigs_match` checks the three settled files), helper-test 43, e2e 86, e2e-library 20, golden-real 63 (the real harness ok, 8 scenarios 0 px off their goldens, 14 pending rows and controls skipped), install-test 118 (54 ok, `PASS install_refuses_e2e_binary`, `PASS install_test_helper_runs`), core-readback 9 (the readback tests ok), core-integration 91 (118 PASS lines, `PASS it_cats_restore_cli`, `PASS it_identity_real_lutris`, `PASS it_identity_real_lutris_rename`), merge-ids 227 (304 ok, 0 failed, 0 matched no test, 0 not measured; `PASS bench_rules_5000` with all 17 cases under their limits, release, load 2.8: default_view 3.64, category_has 2.16, uncategorized 1.72, group_by_category 11.08, counts_200 3.92, rule_20_nodes 2.19, facets_8 16.75, sort_5000 3.97, pga_rebuild 3.92 (limit 5), play_one_leaf 3.25, play_four_leaves 2.69, meta_five_leaves 4.25, group_auto_range 11.39, play_field_build 106.46 (limit 250), play_rule_after_bump 9.50 (limit 280), play_rule_after_favourite 8.90, play_build_with_queries_arriving 3.36) |

Nothing the merge broke showed in the gate (one run, green). The full gate (`make check-all`) was not run at this merge
(12.1 runs it once after the last merge). **Golden pictures:** none re-blessed and none changed (`git status` clean
after the run; the merge touches no golden or theme picture, and the `api.slint` edit is a doc comment). The row's last
round had nothing left unverified ("Not re-verified after the last fix: none"); its fixes are in the merged code and ran
in `check` and merge-ids.

**Open items carried** are under "Open items" above (lines that start with "Rules merge"). For the final round: the
row's items and the RU-5 answer are under "Added by rules" there.

Nothing under the four lutris-console user folders changed (the listings at the start and at the end are equal, 94
entries), `~/.local/share/lutris/pga.db` kept its size and mtime (135168, 1795467432), and `~/.config/lutris` does not
exist. Every Lutris run (helper-test, core-readback, core-integration) used a fixture inside `isolate.sh`; no window was
opened on the desktop (every GUI step ran in the nested KWin of `run-hidden.sh`). The row's worktree `.worktrees/p4-rules`
and its target folder (34 GB) were removed after the merge passed; the branch `phase4-rules` is kept.

### Merge 7: ext (the integrator as the lead, label p4-merge-ext, 2026-11-24)

**Merge.** `git merge --no-ff phase4-ext` (head f19c9f3) into `phase4` at ad8b1f7: merge commit 6aabbb3. The row had
merged `phase4-data` at 67f465d, which is the one merge base and has been in `phase4` since merge 5, so nothing of the
data row came back. Files changed on both sides: `Cargo.lock` and this file. One conflict, in this file, two hunks:
"For the final round" (the row's "Added by ext" block; put after the rules block, every line of both kept) and "M1/M2/M3
rows" (the row's four ext rows; on `phase4` the hunk held the rest of the rows and the M4 merge records; kept them all
and put the ext rows after the rules rows). `git diff` of the result against each parent shows added lines only.
`Cargo.lock`: taken from `phase4` and regenerated with `cargo check --workspace --all-targets --offline`; the result is
the same as git's own merge of it (`lco-ext` gains `icu_normalizer` and `lco-base`, both already locked). No code
conflict: no merged row touched `crates/lco-ext`, `extensions/` or `docs/extensions`.

**Two designs held against the spec** (no code conflict):

* Who may migrate state.db: spec 4.6 says `ExtHost::new` takes the owner from `applock::held()`; the row asks
  `applock::may_own_schema()` (ext.md X-9), the test `StateDb::open` itself makes: `held()` once `enforce(true)` is on,
  true while the check is off as the data merge ships it. Kept the row's code; 4.6 now says so (one parenthesis, "M4
  ext merge, ext.md X-9").
* The Details value and the rules' value: spec 5.4 says the Details page ranks through `lco_rules::best_value`; `lco-ext`
  must not depend on `lco-rules` (5.3), so the row ranks in `merge::merge_field` in the same order (X-15, X-17), and its
  test wrote `best_value`'s order out by hand (`rules_best`: "phase4-rules is not merged into this branch"). With both
  in `phase4`, commit 77a0fd9 (`p4 integrate ext: the Details ranking is held to lco-rules' best_value (lco-rules as a
  test-only dependency of lco-ext)`): `lco-rules` is a dev-dependency of `lco-ext` (no cycle; like `lco-state`'s
  dev-dependency on `lco-core` at merge 5); `rules_best` in `tests/protocol_1_1.rs` calls the real `best_value`; the new
  test `details_ranking_matches_lco_rules_best_value` (`crates/lco-ext/tests/rank_matches_rules.rs`) compares the two on
  all 41,472 cases of three sources (override or not; priority 0, 20, 50 or not listed; `as_of` none or one of two;
  two `fetched_at`) and checks that each of the five keys decides some case. Shown red by five mutations, each in one
  committed file and put back with `git checkout` (script and logs `~/Dev/sandbox/lco-p4/p4-merge-ext/mut/`):
  `best_value` without `fetched_at`, an unlisted source ranked below 0, `merge_field` without `fetched_at` and with the
  source names reversed (all four caught by the new test), and `best_value` without the priority (caught by
  `details_and_rules_pick_the_same_value_after_a_disable` through the new `rules_best`; the hand-written copy did not
  see `best_value` at all). 5.4 now says so (one parenthesis, "M4 ext merge").

**What else the merge needed:** `check-docs.py --strict` failed on a link in `docs/phase4/ext.md`: the quoted text of
contract note 1 links `protocol.md` as `reference.md` will; from `docs/phase4/` it is `../extensions/protocol.md`. Fixed
in 70d4f36. Nothing else: the gate was green on its first run.

**Contract notes applied** (commit 70d4f36, `p4 integrate ext: the ext row's contract notes in docs/extensions, two
spec lines, docs/api.md, history 15.3 part 12, a link in ext.md`). [ext.md](ext.md) numbers its notes 1 to 10; the three
notes of its verification 1 are only in the row's result and are called v1-a (protocol.md 6), v1-b (protocol.md 2.2)
and v1-c (reference.md 12) here and in [../phase4-spec-history.md](../phase4-spec-history.md) 15.3 part 12.

* Applied as written: 2 and 3 (protocol.md intro and 13), 4 (2.4), v1-b (2.2), 5 (`docs/extensions/README.md` under
  "The pieces", and `sdk-guide.md` section 10, the one place it names the example), 7 (reference.md 5), 10 (tutorial.md 4).
* v1-a and 8 replace the same sentence of protocol.md 6 (`host.ui.prompt`): note 8's text (the later one; it adds that a
  `confirm` loses the extension's `choices` and `default`) with v1-a's "the cut marked "..."".
* reference.md 12: note 1's table with note 6's two rows and note 9's row. Notes 6 and 9 replace whole rows and were
  written from ext.md, which does not hold v1-c, so they dropped v1-c's facts; the lead put them back in those rows
  (`consent::prompt_text`; `choose` and `input` keep title 100 and body 2000; a tier and `controller_support` stored as
  their lower-case key). v1-c's badge clause ("two badges with one key are refused") as written.
* The lead's own, so the page does not contradict itself: reference.md 11 said the 1.1 keys and the caps were "schema
  only" or came "in phase 4, M1"; those three rows now say they work and point to section 12.
* `docs/api.md`: a section "Phase 4: the ext row". `themes/lco/api.slint` is unchanged, so
  `docs/themes/api-reference.md` needs no new run. No api file to settle: 12.1 gives the ext row none.
* After the edits: `ids.py --list` (612) and `--defined` (638) give the same lines as on the spec before them
  (`details_ranking_matches_lco_rules_best_value` has no prefix of 10.6, so it is no id); `ids.py --undefined`,
  `test_ids.py --structure`, `gen-theme-api-doc.py --check` and `check-docs.py --strict` pass, and `lint_docs_phase4`
  in the gate's lint-partial.

**Gate results** (JOBS=6, at 70d4f36; the record commit after it changes only this file; logs in
`~/Dev/sandbox/lco-p4/p4-merge-ext/gate-run1.log` and `target/gate/` of the worktree):

| Command | Result |
|---|---|
| `make JOBS=6 check-partial MERGE=ext` | exit 0, CHECK-ALL PASS, all 9 steps green in 989 s (16.5 min; load 2.0 before the run, 2.8 after it). Seconds: check 241 (cargo test of the workspace: 1842 passed, 0 failed, 21 ignored; `private_bus` passed; `details_ranking_matches_lco_rules_best_value` ok), lint-partial 89 (17 scripts, 33 PASS lines), helper-test 45 (65 tests), e2e 87, e2e-ext 96 (EXTENSIONS E2E PASS, HOSTILE EXTENSION E2E PASS), install-test 120 (54 ok, `PASS install_refuses_e2e_binary`, `PASS install_test_helper_runs`), core-readback 9 (the seven readback tests ok), core-integration 96 (ALL GREEN, 118 PASS lines, `PASS it_cats_restore_cli`, `PASS it_identity_real_lutris`, `PASS it_identity_real_lutris_rename`), merge-ids 201 (324 ok, 0 failed, 0 matched no test, 0 not measured; the 20 `ext_*` ids among them) |

Nothing the merge broke showed in the gate (one run, green). The full gate (`make check-all`) was not run at this merge
(12.1 runs it once after the last merge). **Golden pictures:** none re-blessed and none changed (`git status` clean
after the run; the merge touches no golden, theme or `api.slint` file).

**The row's three findings "not re-verified after the last fix"** (p4-ext-v3-spec-1, p4-ext-v3-defects-1,
p4-ext-v3-defects-2): on the merged tree their tests pass in `check`, and the row's twelve mutations of verification 3
(its `mut.py`, copied to `~/Dev/sandbox/lco-p4/p4-merge-ext/reverify/` and pointed at `.worktrees/p4`) are
all caught by the tests named for them (`reverify/run.log`). Their ui side is not built, so not seen in the app.

**Open items carried** are under "Open items" above (lines that start with "Ext merge"). For the final round: the row's
items are under "Added by ext" there, as the row wrote them.

Nothing under the four lutris-console user folders changed (the listings at the start and at the end are equal, 94
entries), `~/.local/share/lutris/pga.db` kept its size and mtime (135168, 1795467432), and `~/.config/lutris` does not
exist. Every Lutris run (helper-test, core-readback, core-integration) used a fixture inside `isolate.sh`; no window was
opened on the desktop (every GUI step ran in the nested KWin of `run-hidden.sh`). The row's worktree `.worktrees/p4-ext`
and its target folder (25 GB) were removed after the merge passed; the branch `phase4-ext` is kept.

### Merge 8: theme-base (the integrator as the lead, label p4-merge-theme-base, 2026-11-24 to 2026-11-25)

**Merge.** `git merge --no-ff phase4-theme-base` (head b344de8) into `phase4` at 421bac7: merge commit d2c65b6. The
row had merged `phase4-themekit` at 4559c58; the merge base is themekit's head d1f1679, in `phase4` since merge 3, so
nothing of themekit came back. One conflict, in this file, two hunks: "For the final round" (the row's "Added by
theme-base (verification 3)" block; put after the ext block) and "M1/M2/M3 rows" (the row's five rows; on `phase4` the
hunk held the lutris, data, rules and ext rows and the M4 merge records; the theme-base rows went after the ext rows).
`git diff` of the result against each parent shows added lines only. `themes/lco/api.slint` and
`docs/themes/api-reference.md` merged by themselves (the row's doc line on `Form.page-icons`; the rules merge's 1.2
edits on `phase4`); `gen-theme-api-doc.py --check` and `check-docs.py --strict` pass on the merge commit. `Cargo.lock`:
`cargo check --workspace --all-targets --offline` left it unchanged (the row adds no crate and no dependency). No code
conflict and no two designs in code: outside `themes/` and `tests/golden/` the row changed only
`crates/lco-themes/tests/theme_base.rs` (new) and docs.

**What the merge broke or showed, and the fixes** (each a `p4 integrate theme-base: ...` commit):

* b5c206f: `cargo fmt --check` failed in `check` on `theme_base.rs` (140 hunks; the row never ran it). rustfmt.
* 48e5ee0: `cargo clippy --all-targets -D warnings` then failed on `theme_base.rs:3646` (`comparison_to_empty`). The
  first try of run 2 was stopped by its process group after `check` went red, so as not to spend an hour on a run
  that could not pass.
* a400fb7: `e2e-themes` failed (run 1: "FAIL wait layer confirm (timed out)" after the bad theme). Cause: with the
  merged base, `lco-theme check` of the test theme `bad` (a child of base whose entry does not parse) took 9.9 s in a
  debug build (4.5 s with the base of 421bac7; release 1.6 s): after a failed compile the analyzer compiles every
  screen of every chain member on its own. That is over the child validator's 5 s, so `bad` was refused for
  `validator-timeout` (never cached), and the A on base that followed did nothing for 10 s (screenshots of a debug
  run in `~/Dev/foyer/target/e2e-themes/fx/shots/dbg-*.png`, kept until the
  next e2e-themes run): most likely the hub ignored it while the theme list was busy (`hub.rs`, "theme request
  ignored: busy", a debug line the run does not log; not proved). A screen cannot fix an error in the entry file, so
  `analyze.rs` (themekit's file) now skips the probe when every error of the first compile is in the entry file
  (`Compiled.errors_in_entry_only`); `bad` now checks in 1 ms of compile. Test
  `a_broken_entry_is_refused_without_probing_the_screens` (`crates/lco-themes/tests/validate.rs`): a child with a
  broken entry and a broken home screen gets the entry's error and no `screen-failed` line; red with the condition
  taken out (`mut/analyze-skip.log`). `make e2e-themes` passes after it. A broken entry's report no longer lists
  broken screens next to it (open items).
* a7a0a37: `golden` failed on the scenarios `library-sort-playtime` (49 %) and `library-sort-last` (45 %). Not this
  merge: since the rules merge's `sort.rs` (5.7, unknown last) the demo's Steam game "DRAGON BALL Sparking ZERO" has
  no Lutris playtime or last played and ranks after the others, and every tile after it moved up one place; no
  partial gate from lutris to ext runs `golden`. Re-blessed both after looking at old, new and the changed pixels;
  the focused card is the same game (`library-sort-last`: Army of Two, 5/16 to 4/16).
* 7c397ec: `probe_themes_render` failed on `text-entry-long` (base, 183 px) after 1dbf6ed below: the state is drawn
  over the Properties page, whose dimmed duplicate Save row went away. Re-blessed after looking (regions same).

**Contract notes applied** (commit a03cc5f; the list of places is
[../phase4-spec-history.md](../phase4-spec-history.md) 15.3 part 13, which names the notes by section: `s1-<n>`,
`s2-<n>`, `v1-<n>` to `v3-<n>`):

* The lead's three choices. **spec-10** (v1-1): `lb_rb_roots` comes from a manifest key, `[nav] lb_rb = "roots"`
  (schema default `"tabs"`), because every manifest declares `[[nav.roots]]` since 6.6; the Orbit and Silver Blades
  probes carry it (made with the row's probe generator, edited and kept in
  `~/Dev/sandbox/lco-p4/p4-merge-theme-base/gen/probes.py`; it reproduced the committed probes byte for byte
  before the edit); the ui reads it into `NavSpec` (12.1, the `manifest.rs` row). **TB-25** (v2-1): from a page that
  is no root, RB goes to the first root and LB to the last, now written in 6.0; the other option (the app tells the
  theme which root a page came from) needs an API change and was not taken. **TB-30** (v3-2): option (a), `rule-tree`
  is one of the zones where LB/RB change the root on a roots look (the guard asks first while the editor is dirty);
  6.10 item 6's mock case checks the `Nav.go` call and leaves the guard to `ui_rules_guard_any_exit`.
* v3-3 (to themekit, done here as the lead): `probe_input_contract` reads each probe's `[nav] lb_rb` (and checks it
  against 7.4: roots on Orbit and Blades only) and gains `contract_roots`: Home (RB is the next root and the shelf
  does not step), the Hidden view with games (LB, RB), the empty Hidden view (RB the first root, LB the last) and a
  dirty rule editor (LB the previous root); on base, Handheld and Flow none of these changes the root. Each mutant
  was caught (`mut/roots_muts.out`, `roots_muts2.out`): the Orbit key removed, the Blades rule editor's `page`
  emptied, base's Home roots line off, the Orbit empty Hidden view's RB and its games view's `page` emptied.
* v1-2: 7.3's label list gains "Tile: <game name>". s2-2: the doc line of `Manage.selected` in `api.slint`;
  `docs/themes/api-reference.md` regenerated. Kept: the row's own doc line on `Form.page-icons`. Nothing to apply for
  s1-2, v2-2, v3-4 (the row regenerated the reference) and TB-4 (done at the themekit merge).
* s2-1 (to themekit, done here): the mock's Properties form sends no `save` button row and no `env-add` row (the real
  app sends neither; a theme draws Save from `Form.save-label` and the add line from the pairs row), so the goldens
  no longer show Save and "Add variable" twice (1dbf6ed). `the_mock_has_the_data_of_the_base_only_states` checks that
  no page sends them and reads `can-save` and `save-label` (red on the old mock, `mut/mock-old.log`).
* `docs/api.md`: a section "Phase 4: the theme-base row".
* After the edits: `ids.py --list` (615) and `--defined` (638) give the same lines as on the spec before them;
  `ids.py --undefined`, `test_ids.py --structure`, `gen-theme-api-doc.py --check`, `check-docs.py --strict` and
  `lint_docs_phase4` pass; `lco-theme check` of Orbit and Blades is ok with the key and fails with
  `lb_rb = "rows"` (`manifest-invalid`).
* The notes for ui, e2e and the harness suggestions are code in other rows: "Open items" (lines that start with
  "Theme-base merge").

**Golden pictures re-blessed at this merge** (each looked at, old and new side by side, and the changed pixels):
`tests/golden/library-sort-playtime.png` and `library-sort-last.png` (the rules merge's sort, above); the states
`properties-launch` of base and the four probes, and of base `properties-restore-list`, `properties-environment`,
`properties-organize`, `properties-steam`, `properties-no-helper`, `properties-lutris-open` and `text-entry-long`
(the mock's two rows gone; base's `properties-launch` also shows the dirty dot of the Environment variables pairs row,
drawn since the row's verification 1 but under the metric until now). **UPDATED.txt signed and emptied:** the 104
pairs the row listed (all new states, no before picture) looked at on review sheets of the current baselines
(`sign/sheet0.png` to `sheet2.png`), plus the 11 properties pairs old and new, signed and cleared in 53f76b5 (the
list is in the commit message); `text-entry-long` was listed again by its re-bless and signed in 4efd3c7.

**The row's five findings "not re-verified after the last fix"** (p4-theme-base-v3-spec-1 to spec-4,
v3-defects-1): on the merged tree the row's 35 mutants of verification 3 (its `mutate.py` and `muts3.py`, copied to
`~/Dev/sandbox/lco-p4/p4-merge-theme-base/reverify/`) are all caught by the tests named for them (`run.log`:
35 CAUGHT, 0 MISSED), and the files came back clean. The spec-2 behaviour is also in `probe_input_contract` now.
Their ui side (`Picker.selected`, the guard) is not built, so not seen in the app.

**Gate results** (JOBS=6; logs `~/Dev/sandbox/lco-p4/p4-merge-theme-base/gate-run1.log`, `gate-run2.log`
and `target/gate/` of the worktree):

| Command | Result |
|---|---|
| `make JOBS=6 check-partial MERGE=theme-base`, run 1, at d2c65b6 | CHECK-ALL FAIL in about 64 min. Red: `check` 4 s (`cargo fmt --check`; clippy and the tests did not run), `e2e-themes` 198 (the bad theme, above), `golden` 1788 (the two sort scenarios; the 104 state pairs passed). Green: lint-partial 75, helper-test 43, e2e 84, e2e-library 20, golden-api 130, golden-real 65, theme-check 41, install-test 119, core-readback 8, core-integration 91, merge-ids 1188 (341 ok, 0 failed) |
| run 2, first try, at 53f76b5 | stopped after `check` failed on clippy (48e5ee0) |
| `cargo test --workspace --no-fail-fast` by hand (GOLDEN_ALLOW_PENDING=1), at 48e5ee0 | 1896 passed, 1 failed (`probe_themes_render` on `text-entry-long`, fixed in 7c397ec), 21 ignored |
| `make JOBS=6 check-partial MERGE=theme-base`, run 2, at 4efd3c7 | exit 0, **CHECK-ALL PASS**, all 14 steps green in 4487 s (75 min; load 0.5 to 1.9). Seconds: check 741 (fmt, both clippy runs, cargo test of the workspace: 1897 passed, 0 failed, 21 ignored; the probe ids skip only the 12 `ui-confirm` pairs, as `LCO_GATE_MERGE` allows), lint-partial 77 (33 PASS lines), helper-test 43 (65 tests), e2e 85, e2e-library 20, e2e-themes 72 (THEMES E2E PASS), golden 1788 (the harness self-tests and negative controls PASS but `confirm-command`'s, skipped for ui-confirm; 53 scenarios exact on two renders; 104 state pairs PASS, 12 SKIP `pending = "ui-confirm"`), golden-api 131, golden-real 65 (the real states SKIP pending ui), theme-check 41 (audit-assets, `lco-theme check` with the `nav-root-unreachable` warning, conformance ok, `screens ok for 1.2` for base and the four probes), install-test 132 (54 ok), core-readback 8, core-integration 93 (ALL GREEN), merge-ids 1191 (341 ok, 0 failed, 0 matched no test, 0 not measured; the theme-base ids `probe_input_contract`, `probe_params_pages`, `probe_themes_render`, `theme_api11_falls_back`, `theme_runner_glyphs_complete` and the eleven `golden:` states among them) |

The full gate (`make check-all`) was not run at this merge (12.1 runs it once after the last merge). Not run: a
release build of the app by hand (install-test builds and installs one into its fixture), the app on the real desktop.

**Open items carried** are under "Open items" above (lines that start with "Theme-base merge"). For the final round:
the row's verification 3 items are in that section as the row wrote them, and the items of its earlier sections are
in the block "Added by the theme-base merge". The user's report (the "Hidden games (n)" way in, the toast that says
where a hidden game went, the menu closing after Hide/Unhide): the themes draw all three (`theme_base_main_menu_greyed_hidden_row_shows_its_hint`,
`theme_base_hide_toast_shows_where_the_game_went`, golden `main-menu-ways-in`); the app's side is ui's and is
checked at the ui merge.

Nothing under the four lutris-console user folders changed (the listings at the start and at the end are equal, 94
entries), `~/.local/share/lutris/pga.db` kept its size and mtime (135168, 1795467432), and `~/.config/lutris` does not
exist. Every Lutris run (helper-test, core-readback, core-integration) used a fixture inside `isolate.sh`; no window
was opened on the desktop (every GUI step and every golden render ran in the nested KWin of `run-hidden.sh`), and no
`lco-theme new` was run. The row's worktree `.worktrees/p4-theme-base` and its target folder (25 GB) were removed after
the merge passed; the branch `phase4-theme-base` is kept.

### Merge 9: ui (the integrator as the lead, label p4-merge-ui, 2026-11-26)

**Merge.** `git merge --no-ff phase4-ui` (head a887b70) was merged into `phase4` at 82344e6, giving merge commit 0c5ec16. The row had already merged `phase4` at 82344e6, so the merge base is the head of `phase4`: there were no conflicts, and the merge brought 90 files (+42641, -1169). `themes/lco/api.slint` and `docs/themes/api-reference.md` came over unchanged from the row. `Cargo.lock` is unchanged by `cargo check --workspace --all-targets --offline` (the row adds `rusqlite` as a normal dependency of `lco-ui`, already in the lock).

**What the merge broke or showed, and the fixes** (each a `p4 integrate ui: ...` commit):

* e421769: the 12 confirm states (`ui-confirm` pending since the themekit merge). `lco-theme dev` now opens the `ConfirmView` the app builds: `ConfirmKind` labels and the danger colour, the command diff as 30 rows with a masked secret, and "Not now" on the overwritten prompt. Its Up and Down move the row cursor like the app's layer (`mock.rs` `ConfirmQuestion::view` and `step`, `lco-theme.rs` `cmd_dev`; themekit's files, done as the lead). `confirm-buttons` was measured on the real window as `[700, 606, 1168, 674]`, and the marks were removed. Tests: `the_confirm_case_asks_its_question_and_the_hint_flag_renames_the_button` (misc.rs) and the themekit_p4 cases.
* 1d2beee: the phase 3 goldens the row changes, re-blessed (list below).
* 6a7997a: `bench_group_push` under 3 ms, the lead's decision on note s4-5. The row measured about 2.7 ms; under 2 ms needs a per-row revision.
* 6bd1597: the contract notes (below).
* 3a6d7cc and b3caecb: `tests/golden/UPDATED.txt` signed and cleared (19 pairs, then 12). The commit messages list them.
* 7aa49b6: the app's confirmation window took no theme's `[confirm]` style. The manager read the table at theme load, but neither the app nor `lco-theme dev` called `set_confirm_hook`, so every look drew the built-in palette, and the 12 baselines of e421769 showed that palette. Found in the first second of gate run 1, which was stopped (its process group, about 30 s in).
  - The fix: the manager hands the style to its host (`ThemeHost::set_confirm_style`) at every show, reload and revert, and `host.rs` re-exports the one reading of `manifest.rs` instead of its own copy (the themekit hand-off).
  - Tests: `ui_confirm_style_clamped` now loads `_probe-handheld` through the app (the window takes its cyan accent, radius 18 and text 24), then a copy whose table fails (the built-in colours, the sizes clamped, one log line). `theme_confirm_palette_contrast` checks the host's style. Both fail with the new line commented out (left: the built-in palette).
  - The 12 confirm baselines were drawn again and looked at in each look's colours.
* e226df6: rules merge note 8. A descending Playtime or Last played sort put the games with an unknown time (Steam games) first, because `view_games` reversed the ascending list (D15, 5.7). It now sorts again with `sort_games_in(.., true)`; the Recent tab keeps its own order, reversed. Test `ui_sort_desc_keeps_unknown_last` covers the Library and the Hidden view, both modes and both directions. With the old `reverse()` put back, it fails ("library playtime desc=true: the unknown time is last").
* 9ef4c9a: `check` failed in gate run 2 on `the_description_is_reserved_the_sort_direction_is_read_only_and_the_comments_tell_the_truth`. That phase 3 test pinned the old `Library.tabs` comment ("the user's categories are added in phase 4"), which this merge's contract note replaced with what is on the strip now. The test now pins the new text and checks that no later phase is promised; it fails on the api.slint of 0c5ec16. Also in this commit, the `drawn.rs` comment now says the compiled host has debug info (themekit hand-off).
* bca3d69: `golden-real` failed in run 2 on `ext-consent` (37.7 %). The consent question is the app's window, so since 7aa49b6 it uses base's `[confirm]` background #282a36 instead of the built-in #1b1d28. Old and new were looked at; nothing else moved. Re-blessed.

**Contract notes applied** (6bd1597). The list of places, note by note, is [../phase4-spec-history.md](../phase4-spec-history.md) 15.3 part 14.
* docs/phase4-spec.md got 41 edits, each marked "M4 ui merge": the 4.4 answer rules and row bounds (m1-v2, m1-v3), 4.2, 4.3, 4.5, 4.6, 5.6, 5.8, 6.0, 6.2, 6.3, 6.10, 7.1, 9, 10.1, 10.2, 10.3 and 12.1.
* `themes/lco/api.slint` got 7 doc edits: `Nav.zone`, `Library.tabs`, `rename-collection`, `delete-collection`, `TextEntry.owner`, the `date` layout, `Dialog.respond` and `Forms.save`. `docs/themes/api-reference.md` was regenerated.
* `docs/api.md` has a section "Phase 4: the ui row".
* One phrase of r28-CA-6 was written as "whether or not it was scrolled into view": the row's "whether or not it ever had the focus" would contradict the rule's first half.
* Not applied, each with its reason in part 14: s2-2 (superseded) and v1-4 (already in since theme-base). Carried to other rows as open items: s2-5 and v1-2 (data), V2-3 and v1-9 (lutris), and v1-1 and V2-4 (API 1.2 has no such member).
* After the edits, these pass: `ids.py --undefined`, `test_ids.py --structure`, `gen-theme-api-doc.py --check`, `check-docs.py --strict` and `lint_docs_phase4`. Notes for other rows are under "Open items" (lines that start with "Ui merge").

**Golden pictures re-blessed at this merge.** Each was looked at, old and new side by side with the changed box. The sheets are in `~/Dev/sandbox/lco-p4/p4-merge-ui/goldens/`.
* In 1d2beee, the pictures the ui row named in ui.md "Goldens that change":
  - The 41 `run.sh` scenarios: home-0, home-3, library, game, launching, running, empty, home-classic, menu, menu-playing, confirm-power, running-steam, search-osk, search-results, game-more, game-favourite, library-favourites, library-sort-playtime, library-sort-last, game-more-pad, home-gear, details, toast, long-titles, long-titles-game, library-last-row, confirm-long-body, library-classic-pale, home-1610, library-1610, home-720p, library-720p, game-4k, library-4k, home-43, library-43, game-classic, menu-classic, long-titles-art, hidden, collection.
  - The 14 `api.sh` pictures: home, library, game, context-menu, main-menu, picker and no-art, each at 1080 and 1440.
  - The 6 `real.sh` pictures: home-0, home-3, game, library, theme-picker, ext-consent.
  - The causes: the hint bar follows `ZONE_KEYS` (order, Menu only while live, Filter on Select, Unhide in Hidden, Close in the multi picker); base's badge pills with `Org.on`; the "Last started in Lutris" chip; the favourite toast's Undo; the 6.1 menu rows; Categories and Hidden games (n) in the main menu; Details' Last played and Last started rows; the user's categories as tabs; the app's own consent window; and base without its `nav-root-unreachable` warning (theme-picker).
* The 12 confirm states (`confirm-delete-category` and `confirm-command` on base and the four probes, `properties-overwritten-prompt` on base, `confirm-over-hostile` on `_test-hostile`) were made in e421769 and drawn again in 7aa49b6 in each look's colours:
  - Handheld: cyan accent, radius 18, text 24, seven rows on screen, a two-line hint.
  - Blades: the light palette with a green accent.
  - Orbit and Flow: their blue accents.
  - Base and the hostile theme: base's background.
* `tests/golden/real/ext-consent.png` again in bca3d69 (base's `[confirm]` background).

**The user's hidden-games flow, on the merged `phase4`.** `~/Dev/sandbox/lco-p4/p4-merge-ui/realcheck/run.sh keys` and `run.sh pad` ran at bca3d69 (and before at 3a6d7cc) on the synthetic fixture, in the nested KWin with `--clean-exit`; both rc 0, every line PASS. The pad run used `guide`, `pad start`, `pad down`, `pad accept` and `pad back`. The screenshots in `realcheck/fx-keys/shots/` and `fx-pad/shots/` were looked at:
* the game menu, with Hide game;
* the toast "Alpha Strike hidden. Find it in Main menu > Hidden games" with Undo, and the menu closed;
* the main menu with Categories and "Hidden games (2)";
* the Hidden games page, whose hint bar has Unhide on Menu;
* Unhide from the menu twice ("... is back in your library", the menu closed each time);
* "No hidden games. Press B to go back.";
* the Undo menu;
* B back to the library.

**Gate results.** JOBS=6. The logs are `~/Dev/sandbox/lco-p4/p4-merge-ui/gate-run1.log`, `gate-run2.log` and `gate-run3.log`, and the worktree's `target/gate/`.

| Command | Result |
|---|---|
| `make JOBS=6 check-partial MERGE=ui`, run 1, at 3a6d7cc | stopped about 30 s in (by its process group) after the confirm palette defect was found (7aa49b6) |
| run 2, at b3caecb | CHECK-ALL FAIL in about 94 min (5629 s of steps). Red steps: `check` 827 (one test, 9ef4c9a; 2200 passed before the run stopped at that binary), `golden-real` 235 (ext-consent, bca3d69), `merge-ids` 1624 (555 ok, 0 failed, the 17 ids above matched no test). Green steps: lint-partial 219, helper-test 43, e2e 102, e2e-startup 41, e2e-library 22, e2e-themes 73, e2e-ext 101 (EXTENSIONS and HOSTILE EXTENSION E2E PASS), e2e-focus 32, golden 1931 (every scenario exact, every state pair PASS with no SKIP, the 12 confirm pairs included), golden-api 130, theme-check 41, install-test 109, core-readback 8, core-integration 91 |
| run 3, at bca3d69 | in 92 min (5536 s of steps), red only in `merge-ids` for the 17 ids with no test. Every other step is green. Seconds: check 896 (fmt, both clippy runs, the workspace's tests: 2211 passed, 0 failed, 21 ignored), lint-partial 73 (20 PASS lint lines), helper-test 43, e2e 101, e2e-startup 41, e2e-library 21, e2e-themes 73, e2e-ext 102 (EXTENSIONS and HOSTILE EXTENSION E2E PASS), e2e-focus 32, golden 1927 (the harness self-tests, every scenario exact, every state pair PASS, no SKIP), golden-api 130, golden-real 235 (ext-consent exact, the 7 real states PASS), theme-check 40 (`screens ok for 1.2` on base and the four probes), install-test 62 (54 ok), core-readback 9, core-integration 89 (ALL GREEN), merge-ids 1662 (555 ok, 0 failed, 0 not measured, 17 matched no test: the ids under "Open items") |

The full gate (`make check-all`) was not run (12.1 runs it once, after the last merge). Also not run: the app on the real desktop, and a release build by hand (install-test builds one into its fixture).

**Earlier merges' hand-offs "for the ui merge".** Done, built or carried as listed under "Open items" (the line "Ui merge (label p4-merge-ui): closed by this merge" and the ones after it).

**Open items carried** are under "Open items" above (lines that start with "Ui merge"). For the final round: the block "Added by the ui merge".

**User data.** The listings of the four lutris-console user folders at the start (12:36) and at the end of this merge (`~/Dev/sandbox/lco-p4/p4-merge-ui/user-data-start.txt`, `user-data-end.txt`, 150 entries each) differ, but not through this merge. The helper, the shipped themes and `manifest` were rewritten at 12:43:21 by the workflow's install agent (`p4-install-6`: it checked out a887b70 in the installed build at 12:37:40 and installed it; its transcript ends at 12:44:58). The helper's `__pycache__` was rewritten at 13:23:20 by a run of the installed helper. Every app run of this merge went through `run-hidden.sh` and `isolate.sh` with a fixture data home, and no test runs the installed helper (`HelperCmd::installed` is called only by the app's `main.rs` and `cats`), so that run was most likely the user's console; this is not proven. `~/.local/share/lutris/pga.db` kept its size and mtime (135168, 1795598313, older than this merge), and `~/.config/lutris` does not exist. Every Lutris run (helper-test, core-readback, core-integration, the hidden runs) used a fixture inside `isolate.sh`. No window was opened on the desktop, no input was sent to the real session, and the app was not installed. The row's worktree `.worktrees/p4-ui` (clean at a887b70) and its target folder (97 GB) were removed after run 3; the branch `phase4-ui` is kept. The only red in run 3 is the 17 ids with no test, which the row already had and which are carried as open items.

### Merge 10: e2e (the integrator as the lead, label p4-merge-e2e, 2026-11-27)

**Merge.** `git merge --no-ff phase4-e2e` (head 12e92b8) was merged into `phase4` at 9eb3b4a, giving merge commit 90f618b. The row was cut from 9eb3b4a and `phase4` had not moved, so the merge base is the head of `phase4`: there were no conflicts, and the merge brought 55 files (+4245, -41): the 33 scripts and four helpers in `tests/e2e/phase4/`, the row's record [e2e.md](e2e.md) and its lines in this record, and the fixes of its verification 1 in other rows' files (ui's crate, `picker.slint` of base and the four probes, two theme tests, `e2e.rs`, `eiinj.c`, and the `api.slint` doc lines of `Picker.selected` and `Manage.selected` with `docs/themes/api-reference.md` regenerated). `Cargo.lock` is unchanged by `cargo check --workspace --all-targets --offline` (no `Cargo.toml` changed). The merged tree is the row's tree at 12e92b8, so the row's last suite holds for it (`make e2e-phase4` twice, `golden` and `golden-real` green with no picture changed, at dc98b26; 6fd11b3 after it only formats one unit test).

**Contract notes applied** (note by note in [../phase4-spec-history.md](../phase4-spec-history.md) 15.3 part 15; each a `p4 integrate e2e: ...` commit):
* e005e0c, note 1 (gate): `lockdb_start --on-cue FIFO DB...` in `tests/e2e/lib.sh`, with the note's header text, and `lockdb_held`. `lockdb_wait` first waits for the lock of a job started on a cue, so a cue that is never written fails within 30 s instead of waiting on the FIFO for ever. The two locked-db scripts use it, and the row's `p4_lock_on_cue` is gone.
  - Test: case g of the gate's `e2e_lib_fails_on_rc`: a plain start is locked when it returns; with a cue, nothing has started or locked before the cue, the database is held after it and released by its file; a cue never written fails, and its job is stopped.
  - Four mutants each fail it: the cue ignored, lockdb never started, `lockdb_wait` without the guard (the case hung until its `timeout`), and a plain start that returns before the lock (`~/Dev/sandbox/lco-p4/p4-merge-e2e/proofs/lib-mutants.jsonl`). Both locked-db scripts pass on it, alone and in the gate.
* 3e507c6, note 7 (gate): before every `e2e_*` id, merge-ids (`tests/gate/run_id.py`) checks that `target/debug/lutris-console --version` says `+e2e` (with no display in its environment) and runs `make build` when it does not; `LCO_E2E_BIN` still wins.
  - Test: `run-id-e2e-build-self-test` in `tests/lint/tools_selftest.sh`, with stand-ins for the app, the build and `phase4.sh`: two ids that each need a build, an app that is ready, `LCO_E2E_BIN`, and a failed build. Without the check it fails (`proofs/N7-no-build-check.out`).
  - In the gate below, with no `LCO_E2E_BIN`, merge-ids found the binary without the feature twice (before the gate merge's `e2e_lib_fails_on_rc` and before the e2e merge's scripts) and built it; all 34 e2e ids passed.
* 046d5b0, notes 5 and 8 (gate):
  - The `e2e-phase4` line of `tests/gate/step_files.txt` now names what the scripts run and read: the ui, core, state and rules crates, `helper/`, `themes/base/`, `tests/e2e/run.sh` and `tests/e2e/focus-client/`. So `e2e-phase4` joins the rows of lutris, data, rules, theme-base and ui.
  - The e2e row is `e2e e2e-phase4 install-test core-readback core-integration`. This is note 8's second choice: with it, `check-partial MERGE=e2e` can prove the five ignored `core-readback` ids.
  - `tests/lint/partial_steps.sh` no longer exempts the e2e row, and has three new broken copies for it. Five mutants each fail the lint: each of the three exemptions put back, `e2e-phase4` left out of the ui row, and the e2e row emptied (`proofs/lint-mutants.jsonl`).
* 56e25f1, notes 2, 3, 6, 9, 10, 11 and 13 (lead):
  - Spec 10.2: the script commands, `e2e_properties_launch_options`, `e2e_context_menu_keyboard` (plus E-5: the seam has no Shift), `e2e_pointer_hover_runner_icon` and `e2e_custom_field_filter`.
  - Spec 7.1 "Rules editor" (O-2: the note named 6.10, but the sentence it follows is in 7.1) and 6.12 step 4 (O-3). The row had already written the `api.slint` lines of note 13.
* 56e25f1, notes 4 and 14 (theme-base), answered by the lead and not applied as code. Base's `Key.F10` checks stay, since 6.0 already called them harmless. 6.0 now says that Ctrl+F10 and Alt+F10, which the observer leaves alone, reach the theme as F10, so base opens its menu on them on the grid, the game page and Home. `themes/base/README.md` no longer says the app does not normalise F10; its Tab half stays.
* 56e25f1, from the row's fixes, by the lead: 6.9 and 6.10 (the Status submenu and the value lists keep one order, O-5; an operator without a value step closes its picker, O-8) and D51 (B from an organizer page or the rule editor returns to the Categories page, O-6).
* Note 12 was done by the row. Note 15 (O-9) is an open item.
* After the edits these pass: `check-docs.py --strict`, `gen-theme-api-doc.py --check`, `ids.py --undefined` (the required id list is the same 615 lines before and after), `test_ids.py --structure` and `lint_docs_phase4`.

**Golden pictures.** None re-blessed, and none changed. `golden` is not a step of the e2e row; merge-ids rendered the 25 golden ids of the earlier merges again, and all passed.

**Gate results.** JOBS=6, no `LCO_E2E_BIN`. The log is `~/Dev/sandbox/lco-p4/p4-merge-e2e/gate-run1.log`, and the step logs are in the worktree's `target/gate/`.

| Command | Result |
|---|---|
| `make JOBS=6 check-partial MERGE=e2e`, run 1, at 56e25f1 (06:00 to 07:10) | CHECK-ALL FAIL in 70 min (4210 s of steps), red only in `merge-ids`, on the 17 ui ids with no test. Green steps (seconds): check 915 (fmt, both clippy runs, the workspace's tests: 2220 passed, 0 failed, 21 ignored), lint-partial 80 (35 PASS lines, `run-id-e2e-build-self-test` among them), helper-test 47 (65 tests), e2e 103 (E2E PASS), e2e-phase4 595 (34 passed: the row's 33 scripts and `e2e_lib_fails_on_rc`), install-test 65, core-readback 9, core-integration 94 (ALL GREEN). merge-ids 2302: 588 ok, 1 failed (`lint_test_ids`: 620 required ids, 603 with a test), 17 matched no test (the ui ids under "Open items"), 0 not measured. Among the ok: the 34 e2e ids, the five ignored ids proved from `core-readback` (`core_cat_create_assign`, `core_cat_delete`, `core_cat_rename`, `core_cat_unassign`, `it_cat_lutris_readback`; red at the row's own partial gates), 7 bench ids (`bench_ui_apply_5000/apply_filter_result` p95 56.1 ms of 60 at load 3.3, `bench_group_push` 2.77 ms of 3) and 25 golden ids |

The full gate (`make check-all`) was not run: 12.1 runs it once, after the last merge, which is this one. Also not run: the app on the real desktop, the live checks of the row (the block "Added by e2e" under "For the final round"), and a release build by hand (install-test builds one into its fixture).

**Open items carried** are under "Open items" above (lines that start with "E2e merge"). For the final round: the block "Added by e2e"; this merge adds none.

**User data.** The listings of the four lutris-console user folders at the start (05:30) and at the end (07:11) of this merge are the same (`~/Dev/sandbox/lco-p4/p4-merge-e2e/user-data-start.txt`, `user-data-end.txt`, 151 entries each). `~/.local/share/lutris/pga.db` kept its size and mtime (135168, 1795710700), and `~/.config/lutris` does not exist. Every app run went through `run-hidden.sh` with a fixture, every Lutris run through `isolate.sh` with a fixture, and the app was run outside the harness only with `--version` and no display. No window was opened on the desktop, no input was sent to the real session, and the app was not installed. The row's worktree `.worktrees/p4-e2e` (clean at 12e92b8) and its target folder (64 GB) were removed after the gate; the branch `phase4-e2e` is kept.

## M4 final integration (the integrator as the lead, label p4-integrate-final, 2026-11-27)

**Commits on `phase4`** (no merge: every row was already merged; nothing from another branch came in):
* 3537872 `p4 integrate: tests for the 17 ui ids that had none, two rule editor fixes, the empty-grid guard, LCO_HELPER_CMD`.
* 991ea8a `p4 integrate: the docs commit of 12.3`. This is the head the final gate ran on.
* the commit that adds this section: `docs/phase4/record.md` only.

**The 17 ui ids that had no test** (the ui merge's open item). 14 are in the new `crates/lco-ui/src/hub_tests_final.rs` (a child module of `hub`, like the other hub test files): `ui_focus_after_remove_from_category`, `ui_focus_after_preset_apply`, `ui_grid_a_on_empty_does_nothing`, `ui_filter_panes_lb_rb`, `ui_focus_after_preset_delete`, `ui_preset_cleared_toast_orbit_lbrb`, `ui_empty_states`, `ui_badge_unknown_pill`, `ui_undo_menu_focus_rules`, `ui_row_menu_right_click`, `ui_model_diff`, `ui_rules_value_shapes`, `ui_focus_after_rule_delete`, `ui_group_modes_prefixed`. 3 are in `hub_tests_props.rs`: `ui_row_controls_follow_state`, `ui_focus_save_row_disabled`, `ui_properties_helper_hang`. Each runs the real hub (most through the Rig: the whole app under the Slint testing backend, base and the probe looks where the id names them) and uses pad, key or pointer events, not hub calls, where the id is about input. `lint_test_ids` now finds 620 of 620.
* **Each was shown to fail** (the evidence, mutant by mutant, is `~/Dev/sandbox/lco-p4/p4-integrate-final/mutants.txt`). Two failed on the parent code without any mutant: `ui_rules_value_shapes` (both bugs below) and `ui_grid_a_on_empty_does_nothing` (no guard). The others each failed on a mutant of the code they test, for example the sequence check of `Hub::org_answered` removed (`ui_model_diff`), the kit's `leave-disabled-save` emptied (`ui_focus_save_row_disabled`), the 60-character cut of `Registry::display_label` removed (`ui_group_modes_prefixed`), the kill after `committing` (`ui_properties_helper_hang`). One mutant was equivalent: the level check in the kit's `FilterPanes.switch` alone (the key handler already ignores LB and RB below the list level); with the range level's no-op branch removed too, `ui_filter_panes_lb_rb` fails.
* **Two bugs of the rule editor, found by `ui_rules_value_shapes`** (`crates/lco-ui/src/hub_rules.rs`): (1) a `contains` or `starts_with` text was stored as typed; 6.10 and D44 say it is stored and shown folded, so it is now `lco_base::fold(text)`. (2) The To step of a `between` on a duration was prefilled with the stored seconds and then read as hours: a chain that accepted every step turned 72000 s (20 h) into 259200000 s. The prefill is now in hours, as the From step.
* **The empty-grid guard** (`Hub::go`, the ui merge's open item "Base's `Grid` calls `activated` on an empty list"): `Nav.go("game" | "details" | "properties", <no such game>)` opens nothing and logs `nav.go <route>: no such game`; `ext:` params pass as before.
* **`LCO_HELPER_CMD`** (the ui row's contract note v1-9, open for the lutris row): `HelperCmd::use_test_helper` in `crates/lco-core/src/lutris_helper.rs` runs the script that `LCO_HELPER_CMD` names, with the kill timeout of `LCO_HELPER_KILL_MS`, **only under the `Fixture` policy**; under `Real` or `Off` it logs a warning and runs the installed helper. `props_helper` in `main.rs` calls it. `ui_properties_helper_hang` checks the policy gate under Real and Off, a hang before `committing` (killed after the timeout, the footer "Lutris options did not answer, nothing was changed", the form still editable with the edit kept, the lock free, the process gone) and a slow helper after `committing` (not killed during three timeouts, the page read-only until it answers, then saved). `lint_write_sites` passes: the spawn stays in `lutris_helper.rs`.
* **A flaky test fixed** (`ui_properties_log_masks_secrets`, failed once in a full run of `cargo test`, passed alone): it checks that no text holds the secret `abc`, and the events name the game key, 16 random hex digits, which hold "abc" in about 1 run in 300. The test now replaces the key before the check. The cause is inferred from the code and that rate; the failing run's key was not seen.
* `crates/lco-ui/src/api/nav.rs`: the comment of `REACHABLE_ROUTES` says phase 4.

**The docs commit (12.3), item by item.** README and `docs/api.md` name the three write paths (pga.db through `lco_core::categories` with a backup and snapshots; a game's YAML through the helper only, on Save in Properties; the console's own `state.db`), and `docs/api.md` names the test-only `LCO_HELPER_CMD` and `LCO_HELPER_KILL_MS`. README has "Backups and recovery" (`--check-helper [--python PATH]`, exits 0, 1, 2; `--helper-path`; `cats restore SNAPSHOT [--category NAME] [--yes]`, exits 0, 1, 2, 3 of 4.8) and "Search and rules". README's inert list (phase 8, 5, 10, 10), `docs/api.md`'s not-implemented list, its 1.2 change list (rename-collection, delete-collection, `Forms.save`, toggle-facet; `nav.hidden`, `nav.categories`, `host-state`, `host-note`) and its Nav sentence; `docs/themes/guide.md` and `docs/phase3-spec.md` 5.4 (the refusal sentence; `panel` moved to phase 10); PLAN row 1b and the phase 10 row (the request-token rule, r27-DM-4). `docs/final-round.md`: Q-7, Q-8, Q-17 and Q-36 changed, Q-44 to Q-52 added with their `{q:<key>}` (the table in "For the final round" above), T-13 and T-14 changed, T-33 to T-39 and B-6 added, S-21 changed, the totals (951 minutes: 725 for the T rows, 226 for the S rows, added up by a script from the Time columns) and sitting 1b. `docs/rules-examples.md` (new): the four example playlists of the first draft ("Not installed" is gone), the three "never played" recipes of 5.5, the three hints (D38 and the two `play.*` ones), the facet bench line of 5.9 with "these numbers are synthetic". Already done before this commit: "Wine, Steam, Native" in the docs and in the `api.slint` comments (hardening; the remaining mentions say the tabs were removed), the PLAN phase 4 row and Done-when bullet (M0), and the docs list of 10.5 item 7, which names 4.9 and 10.7 in the spec. `docs/themes/api-reference.md` was regenerated and did not change (`api.slint` did not change). `check-docs.py --strict`, `gen-theme-api-doc.py --check` and `lint_docs_phase4` pass.

**Decisions (as the lead).**
* T-13 and S-21 use the throwaway game, never W or a real game: D87 says no live row deletes a real game, and `live-run.sh` refuses a Properties save for any game but the one it names. S-21's "a reused id does not inherit" was the phase 1 expectation; at the shipped default (D39) the new game shows the old links, so the row says that and tests the switch both ways.
* The phase 4 rows are one sitting (1b) that starts with the safety copy and ends with the undo list, so every row that writes the user's Lutris data is inside it. T-14's five categories are made and deleted in the row, and T-36 adds its link to the round's category, so `live-check.sh` stays at exit 0.
* The user dropped feature 43 (Steam's own playtime) on 2026-11-26 (`lutris-console-support/feature-list.md`). The PLAN Done-when text keeps "until phase 5" (it is checked word for word by `lint_docs_phase4`, and the spec says so); README and `docs/rules-examples.md` say "the console does not read Steam's own playtime yet (phase 5 in the plan)" and promise no date. Whoever re-plans phase 5 rewrites D81's "phase 5" and the PLAN line.

**Gate results.** JOBS=6 on the integration worktree `.worktrees/p4`; logs in `~/Dev/sandbox/lco-p4/p4-integrate-final/`, step logs in the worktree's `target/gate/`.

| Run | Result |
|---|---|
| Run 1, `make JOBS=6 check-all` at 851d60f (07:15 to 08:38) | CHECK-ALL FAIL. Red: lint (only `lint_test_ids`: the 17 ids), bench (`bench_ui_apply_5000/apply_filter_result` p95 62.261 ms over its 60 at load 3.20, while my own `make lint` of the scratch tree ran beside it: my mistake, not a code change), ids (19 missing: the 17 ids, `lint_test_ids`, `bench_ui_apply_5000`). Every other step green. Seconds: check 930, lint 81, helper-test 47, run-hidden-test 16, e2e 102, e2e-startup 42, e2e-library 22, e2e-themes 75, e2e-ext 103, e2e-focus 31, e2e-phase4 595, nested-activate 18, input-idle 46, golden 1965, golden-api 132, golden-real 251, theme-check 42, release 0, install-test 15, core-readback 10, core-integration 95, api-doc 0, check-docs-strict 1, bench 33, ids 0 |
| `make bench ARGS=bench_ui_apply_5000`, twice at 08:39, nothing of mine running, load 2.3 | PASS both: `apply_filter_result` p95 57.318 and 56.673 ms (limit 60), `hide_one_game` 79.4 and 78.6 (100), `toggle_group` 20.0 and 19.9, `selection_change` 6.5 and 6.6 |
| Run 2, `make JOBS=6 check-all` at 991ea8a (08:41 to 10:01; no build or test of mine ran beside it) | **CHECK-ALL PASS**, all 25 steps green in 4808 s of steps (80 min). check 951 (fmt, both clippy runs, the workspace's tests: 2237 passed, 0 failed, 21 ignored), lint 88 (LINT PASS, 18 scripts, 36 PASS lines; `lint_test_ids` 620 of 620), helper-test 46 (65 tests, OK), run-hidden-test 16, e2e 103, e2e-startup 43, e2e-library 22, e2e-themes 75, e2e-ext 103, e2e-focus 33, e2e-phase4 602 (34 passed, 0 failed), nested-activate 18, input-idle 46, golden 1963, golden-api 132, golden-real 251, theme-check 43, release 53, install-test 15, core-readback 9, core-integration 95 (ALL GREEN), api-doc 0, check-docs-strict 0, bench 101 (all four harnesses PASS at load 1.7 to 3.9; it waited once for load 4.53 to drop; `apply_filter_result` p95 57.103 ms of 60 at load 3.92, `facets_8` 16.50 of 60, `bench_group_push` 2.769 of 3), ids 0 ("all 620 required ids ran; no baseline allow line is left") |
| After the record commit (docs/phase4/record.md only, on top of 991ea8a) | `check-docs.py`, `check-docs.py --strict`, `check-secrets.py`, `gen-theme-api-doc.py --check` and `lint_docs_phase4` pass on the final head; no other step of the gate reads this file, so the full gate was not run again |

**Not done or not verified.** The app was not run on the real desktop and nothing was installed (`~/.local/bin/lutris-console` may not be touched by this task; the user wants the console installed after every step, so the install step should do it). No golden picture was re-blessed or changed. The live checks above are for the final round. `apply_filter_result` keeps about 5 percent headroom on a quiet machine: a busy one can push it over (open item below).

**What was reused** (research before building; each row's record has the full table: [base.md](base.md), [rules.md](rules.md), [data.md](data.md), [lutris.md](lutris.md), [ext.md](ext.md), [gate.md](gate.md), [themekit.md](themekit.md), [theme-base.md](theme-base.md), [ui-m1.md](ui-m1.md), [ui.md](ui.md), [e2e.md](e2e.md)). Phase 4 added two crates to `Cargo.lock`, `jiff` 0.2.18 and its `jiff-static` (rules: local time zones, taken from the local cargo cache), besides its own `lco-base` and `lco-rules`; nothing was downloaded; everything else is a crate already in the lock or code of the repo:
* Text: `icu_normalizer` 2.4.0 (NFKC, NFC) and `unicase` 2.10.0 (full case folding), both already in the lock, for `lco_base::fold` (D44); Lutris's own `get_natural_sort_key` as the rule of `natural_cmp`; `natord` and `icu_collator` were looked at and not used.
* SQL: `rusqlite` 0.43 (functions, collation, progress handler) and SQLite's JSON and window functions; h3's `play` view and `set_lutris_baseline`; `db::attach_pga`; h3's `VACUUM INTO` copy for every database copy.
* Locks and files: `std::fs::File::try_lock` for the app lock (no `fs2` or `fd-lock`); phase 3's extension host lock.
* Lutris itself, as the reference and in tests: `Game.add_category`, `remove_category`, `redefine_category`, `remove_unused_categories`, `is_reserved_category`, `rename_config`, `LutrisConfig` load and save, the `sql` module and the schema (0.5.22, read in `/usr/lib/python3.14/site-packages/lutris`); the helper imports Lutris's own code for every YAML write.
* Extensions: phase 3's `consent::clean_display`, `merge::validate`, `StateDb::put_field`, `jsonschema` 0.61.2 error kinds, `ExtHost::call`'s cancel flag.
* Tests and tools: the repo's `run-hidden.sh`, `isolate.sh`, `build_fixture.py`, the golden harness and `compare.py`, the spike's libei injector, `fastrand` (already in the lock) for random rule trees; `criterion` and `divan` are not in the lock, so the benches are a small `main` with `std::time::Instant`.
* UI: Slint 1.19's `TouchArea.pointer-event`, `Flickable` and `ComponentContainer`; the widget library of phase 3 and base's grid, card and page frame.

**Which features are extensions** (spec 8, protocol 1.1, additive). Built for extensions in phase 4: extension fields `x.<ext id>.<field>` from a manifest's `[[field]]`, usable as rule fields (`filterable`), sort fields (`sortable`) and group fields (`groupable`, new), with "No data yet" counts; declarative badges (`[[badge]]` with a `rule`, `tone`, `importance`, `scope`), evaluated by the host; `protocol_min = "1.1"`; extension questions and text in the app-drawn confirmation window (8.4); `Extensions.host-state` and `host-note`; the example extension `hello-rules`. Not in phase 4 (1.3): extension Properties pages, code badges (`badges.get`), `host.lutris.*` calls, the `read_organizing` permission and the field keys `facet`, `options`, `unit` and `set`. Everything else of phase 4 is core, not an extension: categories, hide and favourite, Properties and the helper, tags, statuses, custom fields, presets, smart playlists, the rule language and the core badges.

**Known gaps** (spec 11, all 12; the end report lists them): (1) games that are not in Lutris cannot be put in a category, hidden or favourited yet ("This game is not in Lutris"; today every game is a Lutris game); (2) no bulk selection; (3) no colour, icon, order or pin for categories, no tag merge, no quick-preset tabs, no "Save as category", no badge manager or tag recolour, no seeded playlists, no automatic status, no badge rules of your own, declarative extension badges only; (4) no export, import or restore screen (a snapshot before every destructive change and `cats restore` instead); (5) Lutris shows console changes only after it refreshes or restarts, and a Configure window can overwrite a Properties edit (the footer line and the overwrite prompt); (6) Steam-runner games keep their launch options in Steam, which the console does not read; (7) a new game that reuses a deleted game's Lutris id shows the old game's favourite, hidden and category links while the clean-up switch is off (the default); (8) "Never played" and "Not played in N days" skip Steam games until Steam's own playtime is read (the tile says "Last started in Lutris: <date>"), and genre, developer and other metadata fields do not exist yet, so "a smart playlist from genre" and "group by genre" wait for phase 5; (9) no manual playlists; (10) uninstalled games are not shown and not counted (their tags, statuses and links are kept); (11) the Organize fields are edited only in Properties; (12) tiles show only the favourite and running badges, and the has-achievements badge waits for the phase that fills `achievement_summary`.

**Defaults chosen.** The twelve questions of spec 11, as in the table under "For the final round" above (each holds until the user answers). Defaults the build set on its own: `clean_stale_categories` off (D39); a new category and a new playlist are pinned to the tab strip when made (D17); the "show hidden games" setting kept as it was (D16); the helper is killed 10 s after it starts if it has not reached `committing`, and is never killed after it (up to 30 s more wait, D56); one `pga.db` backup before the first write of a run, a snapshot before every destructive write, 20 snapshots and the first helper backup of a game plus its newest 10 kept (D32); "Recently installed" (the `new` badge) means the last 14 days, a constant; the 5000-game bench limits of 9 and `bench_group_push` at 3 ms (6a7997a); `LCO_HELPER_CMD` only under the Fixture policy (this integration).

**Where each new field's data comes from** (spec 5.3, 5.5, 5.8; nothing is guessed, and an unknown value is hidden or marked):

| Field | Source | Unknown when |
|---|---|---|
| `core.name`, `core.sort_name`, `core.runner`, `core.platform`, `core.store`, `core.year`, `core.installed_at` | Lutris's `pga.db` `games` row (read through the query connection's temp tables; `store` is `games.service` or `lutris`) | runner: an uninstalled game; platform: empty; year: 0 or empty; installed on: no date |
| `lutris.favourite`, `lutris.hidden`, `lutris.category`, `lutris.uncategorized` | Lutris's `games_categories` links (`favorite`, `.hidden`, the categories) | while the game's id may be reused (`cats_stale`, D64) |
| `play.total_seconds`, `play.last_played`, `play.played`, `play.sessions` | `state.db` `play`: Lutris's own playtime and last start (the `lutris` baseline, hours times 3600), console sessions; for a Steam game only a `steam` source counts, and phase 4 has none | no source reported; every Steam game; sessions: no console session |
| `state.status`, `state.completed`, `state.rating`, `state.tag` | `state.db` (`game_state`, `completion_status`, `game_tag`), set only by the user | no status or rating set (no tags is a known state) |
| `custom.<key>` | `state.db` `custom_field_val` and `custom_field_multi`, set by the user in Properties > Organize | no value row |
| `x.<ext id>.<field>` | `state.db` `field_value`, written from the extension's answers with its source, date and confidence | the extension was not asked about the game yet ("No data yet") |
| Game page "Last started in Lutris" (`last_started_lutris`) | `pga.db` `games.lastplayed` ("Lutris, live") | no start recorded; shown only for Steam games |
| Properties, the four Lutris pages | the game's YAML in Lutris's `games/` folder, read and written by the helper with Lutris's own `LutrisConfig`, and Lutris's option table | the helper does not work: the Launch page says "Lutris options are not available. Cause: ..." and no Lutris option can be edited; Organize still works |
| "Hidden games (n)" and the Hidden view | the `.hidden` links of installed games | a game with an unknown hidden state is listed with "Status unknown" |
| Badges | favourite: the `favorite` link; running: the console's launch tracker; installed: `games.installed`; hidden: the `.hidden` link; new: `games.installed_at`; completed: `state.completed`; achievements: `achievement_summary` (empty in phase 4); an extension badge: its rule over the fields above | the badge is absent |

**Open items carried** (the earlier lines under "Open items" stay as they are; this integration closes some of them):
* Closed here: the 17 ui ids with no test; "Base's `Grid` calls `activated` on an empty list" (the guard); "`LCO_HELPER_CMD` is not built" (contract note v1-9).
* Still open, not code of this task: data.md note 10 (`reconcile_mass_vanish_accepted_when_stable`, not built: after a mass vanish of 3 or more of 5 linked categories the guard fires at every load) and note 13 (`CatRef` in `find_category`, not built: in the fold-twin case adding a game links it to the wrong Lutris category); O-1, O-4 and O-9 of the e2e row; Manage > Tags sorted by `name_fold` while the rule editor's tag list uses `natural_cmp`; the ui row's hand-offs listed under the ui merge; the installed console's 2 h 40 min of CPU in 51 minutes on 2026-11-26 (not looked into).
* New: `bench_ui_apply_5000/apply_filter_result` keeps about 5 percent headroom (57.3 and 56.7 ms of 60 at load 2.3, 57.1 at load 3.9 in run 2, 62.3 at load 3.2 in run 1); the gate's own load check stops at 4, so a busy machine below 4 can still fail it. A per-row revision of the grouped push (as for `bench_group_push`) is the likely fix; not looked into.
* New: T-13 and S-21 changed their game (above): the user should know before sitting 1b.
* Seen by the user (`lutris-console-support/user-tests.md`, "Known small issues"), not in this record before: the Filter pane is empty on the user's library, where Lutris stored the year as empty text for 20 of 42 games. The likely cause, checked with `sqlite3` on a scratch table and not in the app: the pga copy writes `NULLIF(g.year,0)` into `t_game.year` (`crates/lco-rules/src/conn.rs`, `PGA_STEPS`), which lets `''` through as text (an `INT` column keeps text that is not a number), while numeric text such as `'1998'` becomes an integer. `CASE WHEN typeof(g.year) = 'integer' THEN NULLIF(g.year, 0) END` makes `''` unknown, as spec 5.3 wants for a missing year. Not changed here (not part of this task); the rules row's next fix round, with a fixture game whose year is `''`.

**User data.** The listings of the four lutris-console user folders at the start (before 07:15) and at the end (10:05) of this task differ in 113 of 151 lines, all under `~/.local/share/lutris-console/` (`helper/`, `manifest`, `shipped-themes/`): that is the install of 851d60f by another session at 07:16 to 07:26 (its backup and `ROLLBACK.md` are in `~/Dev/sandbox/lco-install-backup/2026-11-27-0716-before-851d60f/`), plus the helper's `__pycache__` written at 07:29:37, when something ran the newly installed helper for the first time (most likely that install's own check; this task never ran the installed helper: its tests run the helper from the repo or from a fixture copy, which I checked by reading the tests, not by tracing). `state.db`, `cache.db`, `config.toml` and the state folder did not change. `~/.local/share/lutris/pga.db` kept its size and mtime (135168, 1795710700), and `~/.config/lutris` does not exist. Every app run went through `run-hidden.sh` with a fixture, the app was run outside the harness only by the gate's own scripts, no window was opened on the desktop and no input was sent to it. The listings are `user-data-start.txt` and `user-data-end.txt` in `~/Dev/sandbox/lco-p4/p4-integrate-final/`.

## Review 1 of the build (the lead, label p4-fix1, 2026-11-27)

The confirmed findings of review 1 on the built phase 4 (`phase4`, worktree `.worktrees/p4`, commits 0ba12ba to 9b32884 on top of 52a14cd), in LEAN mode (the user's choice of 2026-11-26): every high and medium finding is fixed with a test shown to fail first; a low one is fixed when it took minutes, else it is open here and in plain words under "Known small issues" of the phase 4 section of the user's checklist (`lutris-console-support/user-tests.md`). No finding was answered as wrong. Each test was shown to fail by taking its fix out (the hunk reverted, or a mutant of the parent's behaviour, run by a script that always puts the file back); the logs are in `~/Dev/sandbox/lco-p4/p4-fix1/proofs/` (42 runs of a test with its fix taken out, every one failed; the bench runs of code-2 are there too). As the lead this task acted for every owner of 12.1, the contract files included; the spec changes are named in each row, and the new test ids are in 10.9 ("Added by review 1 of the build") and in `tests/gate/owners.txt`.

| id | outcome | what changed | test |
|---|---|---|---|
| p4-rv1-code-1 (high) | fixed, 0ba12ba | The pga copy keeps `year` and `installed_at` only when they are whole numbers above 0: Lutris's empty text (`year = ''`, 20 of the user's 42 games) is unknown, not a text that SQLite ranks above every number. A range facet counts text as unknown, and a facet whose query fails is left out with a log line instead of emptying the whole panel. Spec 5.3 (the two rows), 5.4 (the copy). | `rules_year_empty_text_is_unknown`, `rules_facet_error_drops_only_that_facet` (failed on the parent: `code-1-*.log`, one per hunk) |
| p4-rv1-safety-1 (medium) | fixed, 9924fe0 | A read-only state.db (a newer console's file) refuses every category write before Lutris is touched: the attach marks the run (`Hub::state_read_only`, read on the worker, host on or off), Delete, Rename and New open nothing, the picker adds nothing, and the writer thread checks the connection again before the pga write. When the registry half fails after the pga write, Delete, Rename and a delete's Undo are put back in Lutris and the toast says nothing changed; a Merge cannot be put back, so a notice names the snapshot with the old state; New makes its registry row first and says when that fails (it was silent). No Undo is pushed for a write the console could not record. Spec 4.3 "The registry half". | `ui_cat_write_refused_while_state_read_only`, `ui_cat_registry_failure_after_pga_write` (9 mutants: `safety-1-m*.log`) |
| p4-rv1-code-7 (low) | fixed with safety-1, 9924fe0 | The five registry updates after a link write (Add, Remove, New with a game, Remove from category, the Undo of links) are no longer dropped: logged, a notice "The console could not save its category list (...); it is checked again now", and the identity scan with its reconcile runs at once. Spec 4.3 (c). | `ui_cat_registry_update_error_told` (one mutant per call site: `code-7-m*.log`) |
| p4-rv1-safety-3 (medium) | fixed, 6792129 | The stable-set rule: a mass vanish whose set of vanished categories stays the same over 3 loads and 24 hours is accepted (the rows are updated as for a single vanish), so the guard no longer fires at every load for good; any other load resets the count (`kv category.mass_vanish`). Spec 4.5. Closes data.md note 10 (the line under "Open items carried" of the final integration). | `reconcile_mass_vanish_accepted_when_stable` (`safety-3-*.log`) |
| p4-rv1-safety-4 (medium) | fixed, c831288 | The notices of migration 0005's name merge (`NameMerge::text`, new) and of a fold re-run are taken on the worker that opens state.db at start (taking removes the kv row, so each shows once) and shown in the notice slot, kept for About, with the host on or off; a read-only file keeps both rows. Spec 4.2 item 3. | `ui_name_merge_notice_shown_once` (4 mutants: `safety-4-m*.log`) |
| p4-rv1-code-8 (medium) | fixed, c579cad | Every argument of an app start is checked after the entries that end at once and before the scratch sweep, the app lock, the config and any window: an unknown argument or a missing value prints the line and the usage on stderr and exits 2; `--help` or `-h` prints the usage and exits 0. Spec 4.6, `docs/api.md` (flags), README (Run). | `app_args_checked`, `app_unknown_arg_exits_2` (hidden; on the parent the typo started the full app and took the lock: `code-8-m*.log`) |
| p4-rv1-code-2 (medium) | fixed, bdb8d93 | The engine keeps each preset and playlist count by its rules `CacheKey` (two playlists with one rule share a count); a request that needs counts besides a list gets them in its one answer when all are cached, else its list first and the counts in a second answer of the same seq, stopped before the next count when a newer request waits; the hub keeps counts that no screen shows without a rebuild (the playlist counts are on the Categories page only). The bench world has 30 smart playlists (6 of each of 5 rule shapes). Spec 9 ("The counts of presets and playlists"). | `ui_playlist_counts_cached` (6 mutants: `code-2-c*.log`); bench with the 30 playlists, `code-2-bench-parent.log`: the parent FAILS `apply_filter` 68.4, `filter_after_play_bump` 75.9, `apply_filter_result` 74.7, `hide_one_game` 101.1 ms (load 5.3 to 6.0); this build passes with 44.5, 45.6, 56.5 and 80.4 ms (load 4.7 to 5.2) |
| p4-rv1-code-3 (low) | open | `apply_filter_result` measured 56.5 to 57.1 ms of its 60 here; it has no counts in its answer, so code-2 does not help it. The likely fix is the per-row revision of the grouped push (as for `bench_group_push`); not minutes. | |
| p4-rv1-safety-6 (low) | fixed, 9b32884 | A first-write or daily backup is put in place with `hard_link` under the first free name of its second (`<stamp>`, then `<stamp>.1` and on), as snapshots are: one made in the same second as another no longer deletes it. Spec 4.3. | `core_backup_same_second_keeps_both` (`safety-6-m1-remove-and-rename.log`) |
| p4-rv1-code-5 (low) | fixed, 9b32884 | The 12 `state.lock().unwrap()` of `lco-ext/src/host.rs` go through `ExtHost::db()`, which takes a poisoned mutex as the console's threads do. | `ext_state_lock_poison_survived` (`code-5-m1-unwrap.log`) |
| p4-rv1-code-10 (low) | fixed, 9b32884 | The game's "New tag..." suggests and finds an existing tag by D44's fold (`name_fold`), as state.db's duplicate check does: "STRASSE" and a full-width "ｓｔｒａｓｓｅ" are the tag "Straße" (it was refused as a duplicate and nothing was set). | `ui_tag_new_existing_by_fold` (`code-10-m*.log`) |
| p4-rv1-code-12 (low) | partly fixed, 9b32884 | The two stale allowances of `hub.rs` are gone (the build reports nothing). The module-wide one of `api/mod.rs` stays: without it the build reports about 70 unused items (the mirror's constants, mock helpers), not minutes. | `cargo clippy -- -D warnings` of `make check` now covers `Pending` and `Leave` |
| p4-rv1-code-13 (low) | (d) fixed, 9b32884; (a), (b), (c) open | (d) A secret `--NAME value` whose value starts with one dash is masked; the next `--option` and a lone `-` are no value; the same pattern in `mask.py` and `lco_core::mask`. (a) `list_backups` on a file that vanished, (b) the `tmp_rule` race with a Lutris save, (c) `O_EXCL\|O_NOFOLLOW` on the helper's temp files: open, a test of (a) needs a race the subprocess tests cannot make in minutes. | `helper_mask_spaced_dash_value`, and `mask_texts_of_d40` and `mask_matches_the_helper` of `lco-core` (`code-13d-m*.log`) |
| p4-rv1-safety-2 (low) | open | A game whose Identifier and runner change in one Lutris save gets a new key (its tags, status, notes and console play stay on the retired key). | |
| p4-rv1-safety-5 (low) | open | Restore previous confirms without the list of keys that change (deviation V2-2; needs a helper `restore` with `dry_run`). | |
| p4-rv1-safety-7 (low) | open | An app lock that cannot be taken (an error, not "held") still starts a writing console. | |
| p4-rv1-code-4 (low) | open | The UI thread reads a game's yml on a selection move while extensions are attached (`game_ref`), and canonicalizes the pga path in `request_identity`; `lint_ui_no_db` does not see file I/O. | |
| p4-rv1-code-6 (low) | open | An Organize save is a chain of autocommits put back by hand on an error; a kill leaves half a save (`StateDb::atomic` with savepoints is the fix). | |
| p4-rv1-code-9 (low) | open | The helper's `journal` closes entries before the console logged them; a crash in between loses the "save was interrupted" notice and its log row (the backup stays). | |
| gate run 1: `lint_ui_no_db` (not a finding) | fixed, 01c9245 | The function that took the name notices for safety-4 had a `StateDb` parameter outside a closure passed to `bg`; its body is now in the worker closure that opens state.db, under the same lock as the read-only mark. | `lint_ui_no_db` (red in gate run 1 at 266b520: `gate1-lint_ui_no_db-266b520.log`); `ui_name_merge_notice_shown_once` failed again on two mutants of the new code (`safety-4-g1-m*.log`) |
| gate run 1: the `private_bus` race (not a finding) | fixed, 08efdb1 | The open item of the gate merge (`docs/phase4/gate.md` "Open items", and "Gate merge, flaky steps" above): the task of `RealPower::perform` in `lco-desktop` cleared its pending flag after it sent the answer, so a request made right after an answer could be refused as Busy. It clears the flag first now. The race made gate run 1's `check` red, and cargo stops there, so the crates after `lco-desktop` were not tested in that run. | `real_code_paths_against_stand_in_services`, now with 200 requests back to back that each must run and leave the flag clear: without the fix 30 of 30 runs pinned to one CPU failed and 2 of 10 unpinned; with it 0 of 60 pinned and 0 of 10 unpinned (`gate1-private_bus-*.log`) |

**Decisions (the lead).** R1-1: a registry write that fails after a committed pga write is undone in Lutris where an undo exists (Delete by its own Undo path, Rename by renaming back to the exact old text, an Undo of a delete by deleting again) and said in the toast; a Merge is not undone (its links moved), and a notice that stays until read names the snapshot. R1-2: a read-only state.db refuses category writes up front, on the UI thread from a mark set at attach, and again on the writer thread. R1-3: the stable set is 3 loads and 24 hours (`MASS_VANISH_STABLE_LOADS`, `MASS_VANISH_STABLE_SECS`). R1-4: the counts are split from the list, not the list from the facets or badges (they are what the screen waits for). R1-5: the name-merge notice uses the start-up notice queue (7 s, kept for About), not a sticky line. R1-6: an argument check exits 2 and never guesses a flag; `-h` is the only short one. R1-7: in masking, a value that starts with one dash is a value; masking a short option after a secret name only hides its text in the log.

**Contract notes.** `query::Engine::answer_counts`, `Req::split_counts` and the `counted` counter are the ui row's; `lco_state::names::NameMerge::text` is new (data); `ExtHost::db` is private (ext); `lco_core::mask` and `helper/lco_helper/mask.py` keep one pattern (`mask_matches_the_helper` runs both).

**For the final round (added by review 1 of the build).**
* The first start of this build on the user's own state.db may show once "Tags and statuses with the same name written differently ... were merged" (or the fold re-run notice): the row has waited in `kv` since migration 0005 ran on the user's file, because no build showed it. Check that it shows once and not at the next start.
* The Filter panel on the user's real library: the facets load, and Year lists the known years with the games whose year Lutris left empty counted as unknown.
* `lutris-console --windowd` (a typo) prints the usage and exits 2 without opening a window on the real desktop; `lutris-console --help` prints the usage.
* If 3 or more categories were deleted in Lutris while the console was closed: the warning shows at the next starts, and after 3 starts over 24 hours it stops and new Lutris categories get their tabs.

**Gate (review 1 of the build).**

| run | result |
|---|---|
| Run 1, `make JOBS=6 check-all` at 266b520 (11:52 to 13:00) | CHECK-ALL FAIL. Red: check 25 (`private_bus::real_code_paths_against_stand_in_services`, `Err(Busy)` at `crates/lco-desktop/tests/private_bus.rs:412`, the race that 08efdb1 fixes; cargo stopped there, so the crates after `lco-desktop` were not tested), lint 99 (`lint_ui_no_db`: the name-notice function of `hub_ext.rs`, fixed by 01c9245), ids 1 (404 of 634 ids without a proof line: the tests that check did not reach). Every other step green, seconds: helper-test 46, run-hidden-test 16, e2e 108, e2e-startup 42, e2e-library 25, e2e-themes 78, e2e-ext 118, e2e-focus 32, e2e-phase4 601, nested-activate 18, input-idle 46, golden 2034, golden-api 148, golden-real 250, theme-check 42, release 67, install-test 14, core-readback 10, core-integration 94, api-doc 0, check-docs-strict 1, bench 130 |
| Run 2, `make JOBS=6 check-all` at faa194a (13:10 to 14:30; no build or test of mine ran beside it) | **CHECK-ALL PASS**, all 25 steps green in 4828 s of steps (80 min). Seconds: check 952 (fmt, both clippy runs, the workspace's tests: 2250 passed, 0 failed, 21 ignored; `private_bus` passed), lint 87 (LINT PASS, 18 scripts, 36 PASS lines), helper-test 46 (66 tests, OK), run-hidden-test 16, e2e 104, e2e-startup 42, e2e-library 22, e2e-themes 75, e2e-ext 104, e2e-focus 33, e2e-phase4 599 (34 passed, 0 failed), nested-activate 17, input-idle 46, golden 1963, golden-api 133, golden-real 252, theme-check 42, release 53, install-test 15, core-readback 9, core-integration 85 (ALL GREEN), api-doc 0, check-docs-strict 1, bench 131 (every harness PASS; it waited 45 s for the load to fall below 4; `apply_filter_result` p95 56.980 ms of 60 at load 3.35, `apply_filter` 43.722, `filter_after_play_bump` 45.761, `hide_one_game` 81.084 of 100, `bench_group_push` 2.721 of 3), ids 1 ("all 634 required ids ran; no baseline allow line is left") |

**User data and Lutris data.** `~/.config/lutris` does not exist and `~/.local/share/lutris/pga.db` kept its size and mtime (135168, 1795710700) at the start, between the runs and at the end. Of the 151 entries under the four lutris-console folders, the only change is `~/.local/share/lutris-console/helper/lco_helper/__pycache__` and its 9 files, rewritten with the same sizes at 11:08:43 during this task's `cargo test -p lco-ui --bin lutris-console`: the helper's `.py` files there were newer (10:24, before this task) than their cache (07:29), so Python compiled them again when a test ran that helper (next item).

**Open item found by review 1 of the build: a unit test runs the installed helper.** `hub::org_tests::ui_demo_fallback_writes_nothing` (`crates/lco-ui/src/hub_tests_org.rs`) calls `adopt_world`, whose `real_world_from` gives the hub `props_helper(test, cfg)`, that is `HelperCmd::installed`: the helper under the real `$HOME/.local/share/lutris-console/helper`. The test then makes the hub ask it for a `schema`, so every `cargo test` of `lco-ui` (the gate's `check` too) starts the user's installed helper with the real `HOME`. The helper refuses the request (`wrong-root`: the fixture is not Lutris's own data folder), but before that Python writes `__pycache__` next to the installed helper when its cache is stale, and the import of Lutris uses `helper-cache/` of the real console folder as its cache and reads Lutris's own settings. Shown with a scratch `HOME` holding a copy of the helper (the test alone wrote 9 `.pyc` files and `helper-cache/lutris/lutris.log` there; its request was `{"method":"schema","lutris_id":900002,"root":".../target/test-tmp/lco-confirm-*/lutris"}`). Not fixed here (not a finding of review 1; it needs the 4.9 decision of what a test run without a fixture gives Properties, for example a helper command that starts no process, with a test that the command of a test run is never under `lco_core::lutris_helper::data_home()`). **Fixed on 2026-11-27 (label pa-leak): see the next section.**

## The installed-helper test leak (label pa-leak, 2026-11-27)

The open item above, fixed on `phase4` (worktree `.worktrees/p4`, on top of 8442917) in the commit `p4 fix: test runs never start the installed helper`. LEAN mode: no separate review; the self-check is below.

**What changed.**
* `lco_core::policy::fixture_env_with` (new): the rule of `helper/tests/_guard.py` in Rust. The process's environment is a fixture's when `HOME` lies under a folder that `find_marker_with` finds (never the passwd home or a folder above it) and the data, config, cache and state folders (`XDG_DATA_HOME`, `XDG_CONFIG_HOME`, `XDG_CACHE_HOME`, `XDG_STATE_HOME`, or their default under `HOME`) resolve inside that folder, links followed. A folder that does not exist yet counts by its nearest existing parent; a `..` after that parent is refused.
* `lco_core::lutris_helper`: `HelperCmd::installed(python, test_mode)` (it had no `test_mode`). In a test run (the run's test mode, or a test build of `lco-core`) whose environment is not a fixture's, it gives `HelperCmd::off`: a command with the python path, an empty script and data home, and the reason. `run` answers `HelperError::Off` (new) before anything else, so `info`, `schema`, `apply`, `restore`, `list-backups` and `journal` do too; `reconcile_journal` answers it without reading the journal; `use_test_helper` leaves the command off (`LCO_HELPER_CMD` is ignored, with a warning). The cause line is "the helper is not started: a test run outside a fixture: <why>". `installed_with` takes the environment and the passwd home (tests). Outside test mode the command is the same as before.
* `lco-ui`: `installed_helper(python, test)` in `main.rs` is the one place the app builds the installed helper's command, with `test || cfg!(test)`. Properties (`helper_cmd`, called by `props_helper`) and `--check-helper` (`cli_cats`, which now passes the run's test mode) call it. `ui_test_run_helper_never_installed` fails when a second `HelperCmd::installed` call appears anywhere under `crates/`.
* Docs: spec 4.9 (the rule) and 10.9 (two ids), `tests/gate/owners.txt`, `docs/phase4/api-lutris.md` (the changed and new items, so `lint_api_sigs_match` passes) and `docs/api.md`.

**Decision PA-1 (pa-leak).** A test run never starts the installed helper. It gets the installed helper's command only when its own environment is a fixture's; otherwise it gets a command that starts no process, and Properties behaves as when the helper is unavailable ("Lutris options are not available. Cause: the helper is not started: a test run outside a fixture: ..."). A test with a fixture keeps its fixture's helper: the e2e scripts and `install-test` run inside `isolate.sh`, whose `HOME` and XDG folders are the fixture's.

**Defaults chosen** (no question for the user: the change only affects test runs).
* A fixture is judged by the environment, not by the `WritePolicy`. `install-test` runs `--check-helper` inside `isolate.sh` on a built fixture where the policy is `Off` (no Lutris folder is given), and it must still start the fixture's helper; a `Fixture` policy (a fixture's Lutris folder) with the real `HOME` must not start the user's helper.
* A test run is the test-mode predicate or a test build (`cfg!(test)` of `lco-core` and of `lco-ui`), so a unit test that passes `test = false` still gets no installed helper.
* `--check-helper` in a test run outside a fixture prints the cause and exits 1, as for a missing helper.
* The off command keeps the python path (the debug log and the cause show it) and has an empty script and data home, so it names no file under anyone's data home.

**The search** (every crate's unit and integration tests, and the scripts the gate runs). Every use of the data home, the helper path, `HOME`, the XDG variables, the passwd home, the real Lutris folder and the console folders in tests and in the code they reach was read, then the tests were run against a watched scratch home:
* The helper was the only test path that started anything or wrote under the user's folders. Two more tests built the installed helper's command from the real `HOME` without running it: `adopt_world_replaces_the_demo_games_with_the_real_library` (it now gets the off command) and `paths_follow_the_data_home` (it now passes its own environment to `installed_with`).
* Left as they are, because they only compute a path or check that one exists, and never open, write or run anything there: `helper_path_prints_the_one_path_and_exits_0` (prints the path), the `backup_dir` comparisons and `legacy_prune_allowed` (canonicalize), `real_lutris_config()` in `crates/lco-ui/tests/app.rs` and the gate scripts' `~/.config/lutris` checks (they make sure that folder is not created), and `Launcher::resolve`, which only the ignored `hidden_launch` tests run, inside run-hidden. The `lco-ext` CLI tests run `lco-ext run` with the real `HOME`: `discover_known_paths` checks whether `~/.local/share/Steam` or `~/.steam/steam` has a `steamapps` folder (no example asks for `game_paths`, so nothing is bound or read), and the sandbox hides the real home's private folders. A scratch `HOME` for those runs would also move that hiding off the real home, so they are left as they are (open below).
* The gate's scripts: the app and the helper run inside `isolate.sh` or `run-hidden.sh`; the cargo tests of `core-integration` use fixtures; the `lco-rules` bench reads no `HOME`; the Python checks read the repository.
* The run: the gate's `cargo test` (every crate, `LCO_REQUIRE_SANDBOX=1`) with `HOME` in a scratch folder that holds the four console folders, a Lutris folder and the sentinel helper (below), with an inotify watcher on that tree: 2252 passed, 0 failed, 21 ignored, and no event (open, read, write, create, delete or attribute change) in the tree while it ran (15:27 to 15:43; a probe file after the run showed the watcher worked). A check that a path exists does not show in inotify; those are the ones listed above.

**Proof (sentinel).** A scratch `HOME` under `~/Dev/sandbox/lco-phases/pa-leak/` (the real `CARGO_HOME` and `RUSTUP_HOME`, so nothing was downloaded) with a sentinel at `.local/share/lutris-console/helper/lco_lutris_helper.py` that only writes `MARKER-<pid>.json` (its request and environment) next to itself:
* At 8442917, `cargo test -p lco-ui` (954 passed, 3 ignored): one marker, with the request `{"lutris_id":900002,"method":"schema","root":".../target/test-tmp/lco-confirm-*/lutris"}` and `HOME` the scratch folder, and `helper-cache/` made in the scratch console folder: the leak.
* With the fix, `cargo test -p lco-ui` (955 passed, 3 ignored): no marker, no `helper-cache/`, and the scratch home's listing with mtimes is unchanged. The same for `cargo test -p lco-core` (194 passed, 14 ignored).
* "All test targets" is the binary's unit tests and `tests/app.rs`, what plain `cargo test` and the gate run: `cargo test -p lco-ui --all-targets` does not build, here or at 8442917 (open below).
* The fixture path still starts the fixture's helper. `--check-helper` of the current build inside `isolate.sh`, on a fixture made by `build_fixture.py` with the sentinel as the fixture's installed helper, started it (an `info` request; `HOME` and `XDG_DATA_HOME` the fixture's) and printed "the helper gave no reply (exit 0)". With `LCO_TEST_MODE=1` and a plain scratch `HOME` it printed "the helper is not started: a test run outside a fixture: HOME ... is not inside a .lco-fixture folder", exited 1 and made nothing; without test mode it ran that home's sentinel, as before. The six e2e scripts that use the helper passed, hidden: `e2e_properties_launch_options`, `e2e_properties_launch_options_control`, `e2e_properties_conflict`, `e2e_no_lutris_config_dir`, `e2e_restart_persists`, `e2e_custom_field_filter`.

**Tests and mutants.** New: `core_helper_test_run_starts_nothing` (`lco-core`) and `ui_test_run_helper_never_installed` (`lco-ui`), with their ids in spec 10.9 and `tests/gate/owners.txt`. `ui_demo_fallback_writes_nothing` also checks the Launch page's "not started" line. Each mutant ran under its own scratch `HOME` with the sentinel:

| mutant | failing tests |
|---|---|
| m1: `installed_helper` without `\|\| cfg!(test)` | `ui_test_run_helper_never_installed` |
| m2: `installed_with` ignores test mode | `core_helper_test_run_starts_nothing`, `ui_test_run_helper_never_installed`, `ui_demo_fallback_writes_nothing` (and the sentinel wrote its marker) |
| m3: `run` does not check `off` | `core_helper_test_run_starts_nothing`, `ui_test_run_helper_never_installed`, `ui_demo_fallback_writes_nothing` |
| m4: `reconcile_journal` reads the journal for an off command | `core_helper_test_run_starts_nothing` |
| m5: `LCO_HELPER_CMD` turns an off command on | `core_helper_test_run_starts_nothing` |
| m6: `fixture_env_with` does not check the XDG folders | `core_helper_test_run_starts_nothing` |
| m7: `cli_cats` builds `HelperCmd::installed` itself | `ui_test_run_helper_never_installed` |

**Checks.** `cargo fmt --check`; `cargo clippy -j 6 --all-targets -- -D warnings` and `cargo clippy -j 6 -p lco-ui --features e2e --all-targets -- -D warnings` (no warning); `cargo test -p lco-core` and `cargo test -p lco-ui` (above); `make lint` (LINT PASS); `python3 scripts/check-docs.py --strict` (ok). The rest of `make check-all` was not run.

**User data.** The four lutris-console folders (data, config, state, cache), listed with mtimes before the work (15:03) and after it: the same 151 entries, nothing changed (no install ran in between). `~/.config/lutris` does not exist; `~/.local/share/lutris/pga.db` kept its size and mtime (135168, 1795710700).

**Self-check (LEAN).**
* The part in full: the 4.9 rule in the spec and here; the guard where the command is built (`HelperCmd::installed` in `lco-core`, and in the app `installed_helper`, which Properties and `--check-helper` both use); the search, with one more test fixed; the two tests with ids; the proof before and after.
* No write to real Lutris or console data: the change writes nothing; it stops a test from starting the user's helper. The user-data check is above.
* No I/O on the UI thread: outside test mode nothing new runs. In a test run the fixture check (stat and canonicalize of `HOME`'s parents and of up to four folders) runs where the command is built: at start, and on the UI thread when the demo fallback adopts the real library (`adopt_real`), beside the `WritePolicy` resolution that already does the same marker lookup there.
* No panic on bad input: an unset, empty or relative `HOME` or XDG variable, a folder that does not exist and a link out of the fixture each give `Err` with the reason (`core_helper_test_run_starts_nothing` covers them); nothing unwraps the environment.
* No made-up value: the cause line names the reason; the off command's script and data home are empty, not guessed.
* Keys: none involved.
* Themes: no screen or theme changed (the Launch page shows its existing "not available" line); `lco-theme check` and `conformance` of the base theme pass.
* Focus and B: no UI flow changed.
* The tests fail when the code is broken: the seven mutants above.

**Open (pa-leak).**
* `cargo test -p lco-ui --all-targets` does not build: the example `api_gallery` includes `src/api/mod.rs`, and built as a test that brings in `src/api/drawn_tests.rs`, which uses `crate::app`, `crate::drawn`, `crate::hub` and `crate::router`, which the example does not have. Those sources are the same at 8442917. Plain `cargo test` and the gate build the example only as a program. A `test = false` for the example (or a `cfg` on that module) would fix it; not done here.
* The `lco-ext` CLI tests run `lco-ext run` with the real `HOME` (the Steam folder check, existence only, and the sandbox's hiding of the real home's folders); see the search above.

**Open item found by review 1 of the build: a unit test runs the installed helper.** `hub::org_tests::ui_demo_fallback_writes_nothing` (`crates/lco-ui/src/hub_tests_org.rs`) calls `adopt_world`, whose `real_world_from` gives the hub `props_helper(test, cfg)`, that is `HelperCmd::installed`: the helper under the real `$HOME/.local/share/lutris-console/helper`. The test then makes the hub ask it for a `schema`, so every `cargo test` of `lco-ui` (the gate's `check` too) starts the user's installed helper with the real `HOME`. The helper refuses the request (`wrong-root`: the fixture is not Lutris's own data folder), but before that Python writes `__pycache__` next to the installed helper when its cache is stale, and the import of Lutris uses `helper-cache/` of the real console folder as its cache and reads Lutris's own settings. Shown with a scratch `HOME` holding a copy of the helper (the test alone wrote 9 `.pyc` files and `helper-cache/lutris/lutris.log` there; its request was `{"method":"schema","lutris_id":900002,"root":".../target/test-tmp/lco-confirm-*/lutris"}`). Not fixed here (not a finding of review 1; it needs the 4.9 decision of what a test run without a fixture gives Properties, for example a helper command that starts no process, with a test that the command of a test run is never under `lco_core::lutris_helper::data_home()`).

## The real session of 2026-11-26 (label pa-realrun, branch `phase4-realrun`, 2026-11-27)

Why the installed console (9eb3b4a) looked bad in your session of 2026-11-26, and the fix: [realrun.md](realrun.md).
In short: systemd's 2 h 40 min of CPU and 5.2 GB were eFootball PES 2021, which the console had started and which ran
inside the console's systemd unit; the kill was your Alt+F4 (kill -9); the two "boot guard kept" ERRORs were a real
but harmless console bug (Skia's wgpu surface never called the rendering notifier without Slint's
`unstable-wgpu-30`); and the ERROR-only default log hid everything else. The branch starts each game in its own
systemd scope, counts frames on the wgpu surface, makes the boot guard say what it sees and stop after a good start,
logs warnings and the console's own info lines by default, and adds a self-watch of the console's own CPU and memory.
`tests/e2e/startup.sh` check 6 now runs the production start on the default renderer (it fails without the fix).

**Self-check (lean mode).** In [realrun.md](realrun.md), section "Self-check".

**Defaults chosen.** D-RR-1 to D-RR-5 in [realrun.md](realrun.md); questions Q-53 to Q-55 and the live row S-25 in
[../final-round.md](../final-round.md).

**Checks (pa-realrun).**

Crate tests of lco-core, lco-themes and lco-ui (1457 passed, 0 failed), both clippy runs, `cargo fmt --check`, `make lint`, `make e2e-startup` (with the new check 6), `e2e-themes`, `e2e-focus`, `e2e`, `e2e-library`, `install-test` and `check-docs.py --strict`: all green on `phase4-realrun` (after the merge of `phase4` with pa-leak's fix). Not run: the goldens, `e2e-ext`, `e2e-phase4`, the full gate. Each new test failed once with its change reverted; the list is in [realrun.md](realrun.md), section "Checks".

**User data and Lutris data (pa-realrun).** Nothing written. `~/.config/lutris` does not exist; `~/.local/share/lutris/pga.db` is 135168 bytes with mtime 2026-11-26 19:31:40 (Lutris's own write when PES 2021 stopped) at the start and the end. Under the four lutris-console folders nothing changed after this task began (15:21 on 2026-11-27): the newest entries are review 1's helper cache at 11:08:43 and the install of 8442917 at 14:50:44. The user's data was read only through a byte copy in a marker fixture in the scratch folder.

## After phase 4 (2026-11-27)

Two fixes came after the phase 4 build. The merge task (label pa-merge) brought them together on `phase4`, so phase perf starts from both.

* **The installed-helper test leak** (label pa-leak): 97ceb50 `p4 fix: test runs never start the installed helper`, on `phase4` on top of 8442917. A test run gets the installed helper's command only when its own environment is a fixture's. See the section "The installed-helper test leak" above.
* **The real session of 2026-11-26** (label pa-realrun, branch `phase4-realrun`): 2c51bcf (each game in its own systemd scope), bd15fa3 (frames counted on the wgpu surface, the boot guard's report, the self-watch, the warn-level default log), f0c77dd (check 6 of the startup e2e), ff871ab, da21ad6, 24be1bf (the merge of 97ceb50 into the branch), 538080c (`GuardLog`), and 828bd9c and 35aa6fb (docs only). See [realrun.md](realrun.md) and the section above.

**The merge.** cce377d `Merge phase4-realrun (...) into phase4`, made with `git merge --no-ff phase4-realrun` in `.worktrees/p4`. There was no conflict: `phase4-realrun` already held 97ceb50 (through 24be1bf), so the merged tree is the tree of 35aa6fb. Both intents hold: pa-leak's guard and its tests (`core_helper_test_run_starts_nothing`; `ui_test_run_helper_never_installed`, which still finds one `HelperCmd::installed` call site under `crates/`) and pa-realrun's scope, frame, boot guard, log and self-watch tests all pass in `make check` below.

**Checks on cce377d** (nice 10, `JOBS=6`, `WAYLAND_DISPLAY` and `DISPLAY` unset, the gate's lock held so no other gate's nested session ran beside them):

| Check | Result |
|---|---|
| `make check` (check-docs and the script self-tests, `cargo fmt --check`, both clippy runs with `-D warnings`, `cargo test` with `LCO_REQUIRE_SANDBOX=1`) | green in 16 min 29 s; `cargo test`: 2266 passed, 0 failed, 21 ignored |
| `make lint` | LINT PASS (18 scripts, 36 PASS lines) in 2 min |
| `make e2e-phase4` | 34 passed, 0 failed, in 10 min (the e2e build included) |
| `make golden` | green in 32 min 43 s: the self-tests and negative controls pass; with `--twice`, the 53 scenarios agree with their goldens (106 renders, 0 px differ), and the states file checks out (44 states, 13 regions) and its 116 state and theme pairs pass. No picture changed; nothing was re-blessed |
| `python3 scripts/check-docs.py --strict` | ok, on the commit that adds this section |
| Not run: `make bench` | No benched path changed. The bench builds the app with `boot_guard: false`, so no self-watch thread runs, and it renders nothing (Slint's testing backend), so the rendering notifier is never called. Its timed cases run hub and model code that the merge did not change: in `hub.rs` only the activation result and the theme's log line gained a log call |
| Not run: the rest of `make check-all` | pa-realrun ran `e2e-startup` (with the new check 6), `e2e-themes`, `e2e-focus`, `e2e`, `e2e-library` and `install-test` on 538080c, whose code is the code of this head (the later commits change only docs). Not run on this code by anyone: `helper-test`, `run-hidden-test`, `e2e-ext`, `nested-activate`, `input-idle`, `golden-api`, `golden-real`, `theme-check`, `core-readback`, `core-integration` and `ids` |

**Branches and worktrees.**
* `.worktrees/p4-realrun` (clean, merged) was removed with its target folder (63 GB) by `git worktree remove`. The branch `phase4-realrun` stays at 35aa6fb.
* `phaseperf` (`.worktrees/pperf`: clean, at 8442917 with no commits of its own, an ancestor of `phase4`) is fast-forwarded with `git merge --ff-only phase4` to the commit that adds this section.
* `target/gate` in `.worktrees/p4` keeps the last full gate's logs. `make lint` rewrote `lint-run.out`, `helper-run.log` and `run-id/`; they were put back from a copy. This task's logs are in `~/Dev/sandbox/lco-phases/pa-merge/`.

**User data.** The four lutris-console folders, `~/.local/bin/lutris-console` and `~/.local/bin/lco-theme`, listed with sizes and mtimes at 17:28 (before the merge) and at 18:32 (after the checks): the same 153 entries, nothing changed. The newest is the install of 8442917 at 14:50:44. `~/.config/lutris` does not exist; `~/.local/share/lutris/pga.db` kept its size and mtime (135168, 1795710700). No install ran: the installed console is still 8442917, without either fix (both change non-test code), until the next install task.

**Self-check (lean mode).** No code was written: the merge took both branches whole, without a conflict, and its tree is the one pa-realrun checked. Both fixes' tests ran in `cargo test` above. Nothing was written to the user's console data or to Lutris's data (above). No screen or theme changed: the goldens are green and nothing was re-blessed. No new open item; the open items of pa-leak and pa-realrun stay as their sections say.
