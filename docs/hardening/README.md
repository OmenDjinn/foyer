> Historical: describes the old Hub host and themes deleted 2026-12-19; copy in ~/Documents/Foyer-shelved-themes-reference

# Hardening pass 1

The eight area branches (`h3-*`) were merged into `phase3` in this order: core, ext-data, ext-run, engine, api, themes, tests, docs. Each area has a table of its findings and what happened to them. This page gives the counts, what was deferred (with the phase that gets it), what was not done (with the reason) and the problems the verifiers left open. Round 2 starts from the last section.

Outcome words: `fixed` (code and a test), `fixed-doc` (the document now says what the code does), `already-fixed`, `wrong` (the finding was wrong), `deferred` (a later phase owns it), `not-done`. Some tables also use `partial`/`partly`.

## Counts per area

| Area | Table | fixed | fixed-doc | already-fixed | wrong | deferred | not-done |
|---|---|---|---|---|---|---|---|
| core | [core.md](core.md) | 40 | 3 | 1 | 0 | 2 | 1 |
| ext-data | [ext-data.md](ext-data.md) | 35 | 1 | 0 | 0 | 2 | 1 |
| ext-run | [ext-run.md](ext-run.md) | 73 | 12 | 2 | 0 | 2 | 1 |
| engine | [engine.md](engine.md) | 67 | 3 | 6 | 0 | 0 | 21 |
| api | [api.md](api.md) | 73 | 3 | 7 | 0 | 13 | 4 |
| themes | [themes.md](themes.md) | 55 | 6 | 3 | 2 | 4 | 3 |
| tests | [tests.md](tests.md) | 42 | 0 | 0 | 0 | 2 | 1 |
| docs | [docs.md](docs.md) | 0 | 72 | 1 | 0 | 13 | 0 |

Counts are the verifiers' final counts per finding id; the tables list some findings together on one row, and a few rows say `partial` or `partly`.

## Deferred items (the phase that gets them)

- **core**: r6-SE-6 (phase 5), r4-SD-1 (phase 4)
- **ext-data**: r5-EP-16 (phase 5), r5-EP-9 (phase 5)
- **ext-run**: r5-EP-12 (phase 4), r11-EH-7, r11-EP-3, r11-EH-2, r11-EH-4, r11-EP-7, r11-EP-8, r5-EP-8 (phase 15)
- **api**: p3-api-6, p3-api-10 (phase 4), p3-api-8, p3-api-11, p3-api-9 (phase 5), p3-api-16 (phase 6), p3-api-12 (phase 12), p3-api-13 (phase 10), p3-api-14 (phase 8), r10-AD-6 (phase 12), r10-AN-6, r12-HW-11 (phase 4)
- **themes**: r4-TA-12 (phase 11), r4-TA-6 (phase 4), r4-TA-8 (phase 5), p3-api-17 (phase 6)
- **tests**: NEW-lco-ext-lifecycle-flake (phase: see row), r6-ST-16 (phase 6)
- **docs**: r10-AD-4 (phase 5), r3-RF-13 (phase 10), r3-RF-3 (phase 11), r3-RF-4 (phase 13), r3-RF-5 (phase 8), r3-RF-6 (phase 8), r3-RF-7 (phase 7), r3-RF-8 (phase 12), r3-RT-6 (phase 11), r3-RM-10 (phase 5), r3-RM-11 (phase 5), r3-RM-12 (phase 5), r3-RM-8 (phase 4), r3-RM-9 (phase 5), r10-AT-12 (phase 6), r3-RT-12 (phase 6), r6-SE-11 (phase 5), r6-ST-16 (phase 6)

## Not done (with the reason)

The reason of each is in the row of its area table; the short form:

### ext-run
- r5-ES-11: real byte counting is done (r11-EB-2). Not done: hard-link rule, secret in the cache key or URL redaction, `{secret:name}` header option
- r11-ET-5, r11-EP-10, r5-EP-3, r11-SS-9: not done in round 1 for lack of time, **fixed in round 2** (rows in ext-run.md, Notes, round 2); nothing of them is open

### api
- US-5: menu focus follows the index, not the entry: a theme-side problem (the base theme's `SidePanel` keeps `idx`); the host holds no menu focus. 
- r4-TA-2, UC-7 (rest), p3-ui-4 (rest), r5-ES-6 (rest), r3-RT-1: unchanged from round 3

### themes
- r4-TA-3: `in`-only selected-index/zone is a breaking change inside 1.x and needs `report-zone` in the host; documented the rule instead

### docs
- TS-8: Test and perf-script finding (missing e2e steps, measure.sh prints whole ticks); no document makes the claim. The tests area owns it
- UV-3: Colour literals in the classic preset (glow, library fade, scrims) are code in lco-ui and themes/base; the ui area owns it. No document desc
- UV-4: Mid-word break of long card titles is a layout limit in the card component (ui area); no document change
- UV-5: Text sizes under the 1/50 floor are code (ui area); the lint that would catch them is the phase 6 conformance work (see r3-RT-12)
- UV-7: Layout for windows narrower than 16:9 is code (ui area); no document change
- UV-9: The inert Running (Steam) button look is code (ui area); no document change
- UV-10: Hint-bar elision is code (ui area); no document change
- r11-ET-5: fixed in ext-run (round 2, see the table in ext-run.md): tests for spoofed prompts, id shadowing, bombs and a real phase 2 state.db.
- r16-RA-9: `/` starts a search with the query `/`: theme and ui code (Search.begin with an empty query). The README key table keeps `/` because that is
- r3-UG-1: Overlap of the More menu with the game title: `app.slint` is gone, the new layout (`themes/base/screens/context-menu.slint`) was never revie
- r3-UG-2: No caption for search results while the OSK is open: ui code
- r3-RT-4: The reversal of 'Rust owns every focus index' is stated in spec 5.4 (Rust owns the layer stack, `Nav.zone` is read back). The per-layer key-
- r3-RF-10: Wording part is in protocol.md section 9 ('The honest limit'). Per-extension secret storage, binding grants to a manifest hash and a shadowi
- r3-RT-11: Rejecting bundled themes that fall back, and the reject-versus-fall-back wording, need engine and CI changes (themes area)
- r3-RT-13: Worker-thread compile, `watch_paths` and `set_resource_loader` are engine code. The `watch_paths` limit is written in spec 3.9 (r6-ST-17 row
- r6-SE-1: Identity rules for reinstall, `installed=0` rows and configpath are lco-state code and spec 7.2 text; no document change was made. Needs a d
- r6-SF-01: lco-input still lacks the triggers, stick clicks and right stick (Select and `Held` exist). Code work for the input area; the key table in s
- r6-ST-1: Same as r6-SF-01: pad events for triggers, stick clicks and the right stick are not produced by lco-input; hold timers for Select+Start and 
- r6-SE-2: Matching by fingerprint across the whole scan and a Lutris DB signature are lco-state code (state area)
- r6-ST-2: The boot guard still clears 3 s after the first frame; spec 3.8 states the narrow scope. A running=true marker with a heartbeat is engine co
- r6-SE-3: Removing stale category rows on id reuse is code in categories.rs; no document change
- r6-ST-3: Safe mode does not unload the running theme: `enter_safe_mode` only shows the screen. Engine code (the spec should say so once the engine de
- r6-SE-5: `lco-ext` opens state.db itself; the ownership rule is a code decision (ext and state areas). README says to close the console first (r16-RA
- r6-ST-7: Conformance case and host-side guard for default dialog buttons are code and tests, built with the phase 6 conformance function
- r6-ST-8: The per-layer key-routing table is not written; it needs the engine's decisions first (see r3-RT-4)
- r6-SF-12: The gate depends on files outside the repo and runs concurrently; a lock and a vendored focus client are tests-area work
- r6-SF-13: Goldens as a separate phase 2 set, an idle-CPU gate and a K8 unit test are tests-area work; the done criteria stay as written
- r6-SE-15: the extension tests are fixed with r11-ET-5 (ext-run, round 2); the Lutris add_or_update fixtures and the real phase 2 HOME test stay with core.
- r6-SE-16: The closed `kinds` enum is validated before `min_host`; ext area code and schema change
- r6-SE-17: Placeholder set and the `--` rule are documented in `docs/extensions/reference.md` (lines 191-193) but not in protocol.md section 2 and the 
- r6-ST-18: Reserving built-in theme ids is engine code (themes area)
- r6-ST-21: `host.rs present()` already follows the real mechanics (wire inside the factory, focus later); the M0 acceptance check is not written. Engin
- r9-TH-10: Clearing `SLINT_ENABLE_EXPERIMENTAL_FEATURES` in the Compiler and the child is code (themes area)
- r9-TH-11: Either `image-default-formats` or a scan warning for formats other than png, jpg and svg is code (themes area); the spec's list of formats i
- r9-TC-15: 10.3.2 has a hidden e2e and 10.3.3 a Makefile step; a broken sample for each code of the 3.7 table is a test addition (themes and tests area

- engine: The engine table also lists 21 `not-done` findings in its notes section (r3-RT-13, e2e flake, `Forms.set-text`/`Themes.remove`, r12-HW-1 chord e2e, r9-TL-1 string templates, r4-TA-13 and others): read its "Not done" notes.
- ext-run: Left at the end of the last round: r11-EH-4, r11-EP-5, r11-EP-11, hub-UiBridge (r11-ET-5, r11-EP-10, r5-EP-3, r11-SS-9 were fixed in round 2).
- tests: Left: r13-XT-8 (crash, hang and flood extension tests), r12-TM-1, r6-ST-16, r3-UL-1 (phase 7), r12-VG-9, r6-SF-13, p3-ui-12, TS-8.
- themes: Left: r10-AN-4, r4-TA-3, UV-4, r4-TA-17, r18-A1-8, r12-BT-7, r18-EU-6, r10-WS-16, r12-VG-1, r12-BT-15.
- core: Left: r6-SE-15, DK-5, SP-07, r13-XT-10, r4-SD-4.
- api: Left: r4-TA-2, UC-7, p3-ui-4, r5-ES-6, r3-RT-1 (parts), US-5.

## Problems the verifiers left unresolved (for hardening round 2)

- **core / r6-SE-3-race-second-flag** (low): The new guard covers only the library-load worker (cats_busy). Two flag writes on the same stale game can still run their pre-clean workers at the same time. The second worker can delete the category row the first one just wrote.
  Fix hint: In set_flag, refuse (or queue) any flag press on a game that has any flag write in flight while its id is still in cats_stale_ids. Add a test for Favorite then Hidden.
- **ext-data / X-SECRETS-ui-wait-remove** (low): Removing a user or dev extension still deletes its stored secrets over the Secret Service bus on the UI thread. delete() blocks up to PROMPT_TIMEOUT (120 s) per key if the wallet service is slow, mute or shows an unlock prompt. This is the same class of bug the fix closes for saves, and the secret_service.rs module doc says these calls must not be made from the UI thread.
  Fix hint: Run host.remove through self.bg like ExtBg::Setting, then toast and ext_mark_dirty when it finishes. Or defer the secret deletes to a worker inside remove(). Add a slow-keyring test like the save one.
- **ext-run / P2-new-1** (medium): A running extension is no longer restarted when its program file has an extension that is not in the fixed list. Examples are a compiled binary or an extensionless script used as `command[0]` (docs allow "a file in the folder"), and `.php`, `.jar`, `.exe`, `.go`, `.wasm`, `.mts`, `.tsx` or `.jsx` files. Before this fix, replacing such a file stopped the old process. Now the scan only refreshes the snapshot and sets the change to None, so the old code keeps running after an update until idle exit. This is a regression of the update behaviour that protocol.md promises.
  Fix hint: Treat the file that command[0] names (resolved relative to the folder), and any file with an executable bit, as a program file. Alternatively invert the rule to a data-file allowlist (json, log, sqlite, db, txt, cache) or to what the extension itself wrote. Add a test that replaces an extensionless script and a binary-style file while the extension runs, and expect a stop.
- **engine / r13-XW-1-demo-fallback-wiring-untested** (medium): The code fix is right (persist now comes from persist_for with real_world = paths.is_some()), but the only test, persist_follows_the_same_rule_as_the_ext_paths, covers the helper's truth table. The one line in main.rs that matters (passing paths.is_some()) is covered by nothing. This is the same gap the first finding (wiring-untested) was about. run-hidden sets the sandbox marker, so e2e cannot reach the demo fallback as it is.
  Fix hint: Add a test that runs the real wiring. Either pull the `persist` computation from world.paths, test and the marker into a small function that main uses and test it with a demo world, or add an e2e that runs without --fake and without the LGUI_FIXTURE marker in a fixture HOME that has no Lutris data (demo fallback) and asserts that no config/lutris-console/ui.toml or themes folder appears. Prove it 
- **engine / engine-md-stale-rows-left-2** (low): The round 5 r13-XW-1 row in docs/hardening/engine.md still says the wiring in build is covered only by the two helper tests plus sandboxed e2e runs. That is out of date: startup.sh now asserts the themes folder stays absent for --fake, and the two unit tests do not call build at all. The row also still lists test_and_demo_worlds_get_no_theme_settings_folder as covering it, and that test only calls theme_config_dir. The earlier stale items (the 'not removed on exit' line, r16-TG-7 row) are fixed, and the check-all/--check statements are true.
  Fix hint: Change the sentence to say that the build wiring is checked by tests/e2e/startup.sh (--fake leaves no themes folder), and that the main.rs persist wiring for the demo fallback is covered by whatever test the previous problem adds.
- **engine / lco-ext-data-flake** (low): On the first `make check` run, lco-ext tests/data.rs::game_stopped_is_reliable_across_a_crash_and_a_disabled_period failed at line 746, `wait_until(3 s, !is_running("t.rel"))`. It passed alone three times and in a second full `make check`, so it is a timing flake. This is probably not caused by these changes, since the same worktree was building in parallel.
  Fix hint: Raise the wait in data.rs:746 or wait for the stop event instead of a fixed 3 s deadline.
- **api / RV-API-2b** (low): The checker warning for [nav] roots the app cannot reach was not built in round 1. Built in round 2 (code `nav-root-unreachable`, spec 3.7 table; r2-themes.md).
  Fix hint: The integrator or the themes area adds the warning in lco-themes with a test, or the item is deferred explicitly with an owner.
- **themes / flaky-lco-ext** (low): make JOBS=4 check stops at the lco-ext tests, so the lco-ui tests never run through make check on this machine. This is not a themes regression and does not touch the themes area.
  Fix hint: The lco-ext owner should replace the fixed 3 s wait_until timeouts with a condition or a larger bound.
- **docs / P2-regex-gap** (medium): The widened stale rules in scripts/check-docs.py still match a fixed set of wordings, so other phrasings of the same wrong claims pass unnoticed. Both the backdrop-blur negation rule and the 30 s idle rule have this gap.
  Fix hint: Add cannot/can't/absent/unavailable/impossible/not yet/neither to NEG. Match the idle stop as `30\s*(s|sec\w*|-second)\b` or `thirty seconds` within a few words of idle/stop, and add self-tests with these sentences, including failing cases.
- **tests / X-search-toast-back-untracked**: the possible bug (search, then Back with a toast up, cancels the search) is untracked and untested. No ledger entry exists and no e2e fails for it. The two hub tests show the hub keeps the search, and the tests table says the cause is above the hub (theme or key routing). Needs an id, an owner and an e2e.
- **tests / X-search-toast-back-stale-run-sh-comment**: the comment in `tests/e2e/run.sh` near line 126 says the toast-search cancel is "a hub question, see docs/hardening/tests.md". The hub tests show the hub keeps the search; fix the comment.

## Found while merging (integrator)

- The `docs/final-round.md` pointers of fates now point at the area file that really has the row, and `scripts/check-docs.py` reads rows with several ids, `partial`/`partly`, and only phase 3 ledger ids (r3 to r18 and the unnumbered ones). `check-docs` still notes that the records of the areas `performance` and `startup` are not in this branch.
- `tests/perf/measure.sh` is the core's CPU/RSS script (real services); the tests area's script-driven idle and animation check is `tests/perf/script-measure.sh` (`make perf`).
- Doc notes returned by the areas: [doc-notes-p1.md](doc-notes-p1.md).

## Round 2 (h4)

The round 2 records are in [r2-README.md](r2-README.md) (what was merged, per-area counts, items no round finished, merge notes, goldens) and one table per area: [r2-core.md](r2-core.md), [r2-ext-data.md](r2-ext-data.md), [r2-ext-run.md](r2-ext-run.md), [r2-engine.md](r2-engine.md), [r2-api.md](r2-api.md), [r2-themes.md](r2-themes.md), [r2-tests.md](r2-tests.md) and [r2-docs.md](r2-docs.md). The round 1 files above keep their original outcomes; a row that round 2 changed has a note in the round 2 table. Doc notes of round 1 are in [doc-notes-p1.md](doc-notes-p1.md); every doc note that round 2 returned was applied or answered in the docs sync (section "Docs sync after the merge" of r2-docs.md).

What the themes area left: the 1.1 mock lists are not populated (r18-A1-8), and the version list in the first line of `api.slint` is written by hand, not generated (r26-AG-5). The conformance driver has the "long names" check (r10-WS-16, R2T-7). A conformance run is about four times slower than before (four data cases, two sizes, layers over three pages); `make check` runs it on `base` only. The `test-theme` theme check prints no `viewport-*` deprecation warnings any more (the panel and dialog use `content-*` properties).

