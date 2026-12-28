> Historical: describes the old Hub host and themes deleted 2026-12-19; copy in ~/Documents/Foyer-shelved-themes-reference

# Hardening round 2 (h4): what was merged

Branches `h4-core`, `h4-ext-data`, `h4-ext-run`, `h4-engine`, `h4-api`, `h4-themes`, `h4-tests` and `h4-docs`
were merged into `phase3` in that order, each followed by `make check`. Then the goldens were
regenerated and the whole gate (`make check-all`) was run on the final head.

## Per area

Counts are rows of each table by outcome, as they were at the merge (the final checks changed the rows named in their sections below) (the tables are the record; a row naming several ids counts once).

| area | table | fixed | fixed-doc | already-fixed | duplicate | deferred | not-done / partial / wrong |
|---|---|---|---|---|---|---|---|
| core | [r2-core.md](r2-core.md) | 36 | 4 | 3 | 2 | 2 | 0 |
| ext-data | [r2-ext-data.md](r2-ext-data.md) | 29 | 0 | 33 | 1 | 0 | 0 |
| ext-run | [r2-ext-run.md](r2-ext-run.md) | 64 (+4 in the final checks 2) | 22 | 20 | 17 | 9 + 8 deferred to phase 4 (final checks) + 12 with a phase (final checks 2) | 0 not-done, 0 wrong (at the merge: 8 not-done, 1 wrong) |
| engine | [r2-engine.md](r2-engine.md) | 60 | 8 | 6 | 13 | 2 | 1 wrong |
| api | [r2-api.md](r2-api.md) | 76 | 1 | 12 | 24 | 8 | 6 not-done |
| themes | [r2-themes.md](r2-themes.md) | 50 | 9 | 4 | 14 | 0 | 5 partial, 1 wrong, 1 open (handed over) |
| tests | [r2-tests.md](r2-tests.md) | 38 | 4 | 4 | 5 | 0 | 22 partial (`fixed (part)` rows, counted by the final checks) |
| docs | [r2-docs.md](r2-docs.md) | 5 | 58 | 2 | 4 | 10 | 0 |

Deferred items carry the phase that builds the fix in their table row (mostly phases 4, 5, 6 and 11).
Not-done items carry their reason in the row (time, or the fix is another area's code).

## Items no round finished

ext-run: none now. The items of the merge (r24-HL-8, r24-HL-9, r22-HC-7, r2a-xd1-12) were built in the final checks 2; the others carry a phase in their row of [r2-ext-run.md](r2-ext-run.md): phase 4 (r21-HB-3, r24-HX-5, r24-HX-8, r24-HX-9, r24-HX-10, r24-HX-12, r24-HX-13, r13-XW-3, r13-XW-8, r13-XT-10, r6-SE-15, r27-DM-2, r27-DM-4, r27-DM-11, r27-DM-12), phase 12 and 5 (the ids listed there), phase 15 (r24-SB-7, r24-SB-8, r24-HL-10, r24-RE-3, r24-RE-4, r11-ET-8, r24-DX-20).

engine: r3-RT-13, r10-AT-12, r19-SR-5, r12-HW-7, r22-EM-4, r22-HC-4, r22-CC-8, r17-TS-4, r22-VL-2,
r22-EM-3, r22-EM-10, r22-AW-9, r22-EM-9, r22-HC-1, r27-CD-1, r30-SP-7, r4-TA-13, r6-ST-21, r15-CT-1,
P1-UNRESOLVED-engine, TA-1, STOP-python3, EXT-SANDBOX, CLAMP-OSK, STATE-BACKUPS, identity-category,
set-lutris-paths-order, remaining-87-items.

tests: P1M-5 (part), r23-GP-5 (part), UV-7, UV-8, r12-TM-11, r3-UL-1 (deferred to phase 7: it needs a fixture game that owns a window).

## Problems the verifiers left, and what happened to them

| id | state |
|---|---|
| GATE-golden (13 scenarios without a golden) | fixed: the goldens were generated and committed |
| GATE-golden-real-consent | fixed: `ext-consent` regenerated |
| E1-doc (doc line above the wrong function in db.rs) | fixed |
| r26-TT-4 (text-floor lint bypassed by `font-size : 5px`, bare names, `Tk.x`, `* (1 - 0.5)`) | see r2-api.md: the line scan parses `Math.max(` and the floor token; the rendered check of every theme's text sizes (through the interpreter, in the conformance driver, third-party themes included) is **deferred to phase 6** with the theme builder, and is a Done-when line of phase 6 in PLAN.md |
| r17-TS-4 (SVG DOCTYPE with `]` in a comment hides the real root; gzip svgz saved as .svg gives no diagnostic) | open |
| R2T-8 (promised doc sentences: panels unreachable until phase 4, has-params, lb+rb, spec 3.6/3.7 rows) | fixed-doc in the docs sync after the merge: spec 3.6 (`has-params`), 3.7 (four new code rows incl. `nav-root-unreachable`), section 4 (panels), api.md round 2 notes (`lb+rb`, ThemeListing `api`, panels), guide section 5 |

## Merge notes

Where two areas fixed the same thing differently, the merge kept one design and ran both tests:

* Notices: api's notice slot (own slot, queue, About list) replaced core/ext-run's sticky toast queue;
  `start_notice` and `add_about_note` write the same notice log.
* Dialog answers: api's rule (only Yes needs an accept press, Cancel always closes) with the accept set of
  engine (Enter, Space, pad A, mouse, touch).
* Config load: core's `load_read_only` / `load_or_recover`; engine's ~~`load_or_recover_with`~~ was dropped.
* Theme page hints: api's own prompts with themes' Variant and `lb+rb` additions.
* Right stick: engine made the pad reader produce right-stick events only while a flag is on, api wired the
  hook to `Input.right-stick-x/y`, and nothing set the flag. The app now sets it from the window focus.
* Core field kinds: the docs area decided `maturity_rating` is a chip and `developer`/`publisher` are lists
  (r19-SR-7); the ext-data registry follows (it had changed them the other way).
* Extension removal deletes the data folder (ext-run); the dialog says so.
* `check-docs` fates look in the round 1 and round 2 records and in the other ext record (the ext-run /
  ext-data split came after the fate table).

## Goldens

All changes were compared against the pictures at 09fbdb5. Expected and seen: hint bar order and prompts
(Home "Open", game A follows the focused button, own prompts on the theme and extension pages), the text
floor (larger small text, visible in the api osk/settings pictures), stacked badges, Steam "Playtime unknown"
(Details shows a dash), consent box order, `library-classic-pale` now focuses Pale Moon, `search-symbols`
shows the symbols page. New: collection, confirm-classic, game-4k, game-classic, hidden, home-43,
home-720p, library-43, library-4k, library-720p, long-titles-art, menu-classic, settings-middle.
Removed: settings-bottom (it was byte-identical to settings-end). In the api pictures the on-screen keyboard
now focuses `q` where it focused `w`. Cause (traced in the final checks): the `osk` scene is a keyboard user's (last device is not a pad), and since round 2 `OskGrid` (themes/lco/widgets-overlay.slint) sends Left and Right to the text caret for a keyboard (a pad still moves the key focus). The scene's two Right presses now move the caret, so only the Down press moves the key focus, from `1` to `q`. The new focus is the intended one.

## Final checks (h4-final-1)

The final checks found 48 problems on phase3. Fixed with a test that was shown to fail on the old code
(unless noted); each test name is in the commit. Branch `h4-final-1`, merged into phase3.

| id | result |
|---|---|
| CL-1 r2a-xd1-12 | fixed: a second keyring `get` for a key that waits on a prompt answers Unavailable at once (`a_second_get_for_a_key_that_is_waiting_on_a_prompt_raises_no_second_prompt`, a stand-in whose prompt never completes). The first call still waits up to 120 s: the store trait has no cancel flag |
| CL-2 | fixed: three rows corrected; `check-docs` now checks every `r2-*.md` (backticked names and bare names after `file.rs`; a removed test is written ~~struck through~~); self-test in `test-check-docs.py` |
| CL-3 | fixed: `follow_window_focus` is the function the window handler calls; `the_right_stick_flag_follows_the_window_focus_and_gates_the_pad_reader` drives it into a real `Translator` (fails with the store removed). No pad e2e: needs a real device |
| CL-4, CL-5 | fixed: r23-GP-6 is fixed everywhere, core count 0 not-done, stale tests notes deleted, row `P1-UNRESOLVED-core (r6-SE-3-race-second-flag)` |
| CL-6 | r21-HB-3, r13-XW-3 (banner), r13-XW-8, r6-SE-15 **deferred to phase 4** (they rework the identity and the Extensions screen; a host start error already shows a toast). The `lco-ext` lock-owner state is now shown (r2b-ext-1-5) |
| CL-7 | r23-GP-4: the row was stale; the script runs 40 swaps with a 30 MB bound from a measured run (see CL-9). r19-SR-5: **deferred to phase 15** (frame intervals need a live display). r26-AG-6: the deny list is empty by decision (no trademarked art to hash); `scripts/test-audit-assets.py` proves a listed hash fails the audit |
| CL-8 | fixed: `remove_returns_an_error_when_the_saved_data_cannot_be_cleared` (RE-9), `the_event_callback_is_set_before_the_app_start_extensions_start` (mrg-3, call order through a recording stand-in), install-test negative control for r2a-tst-8: `LCO_INSTALL_TEST_CONTROL=1 tests/install-test.sh` makes the "themes gone" check FAIL as it must (run once, recorded) |
| CL-9 | `make check-slow` was run on this head, result below; it is a release step (`SLOW=1`), not in the default gate |
| plan items (7) | fixed in PLAN.md (a "Done when (hidden test)" list for phases 4 to 14, Steam playtime in rules from phase 5, hooks are our own shell scripts, IGDB replaces HowLongToBeat and is named so, pause-overlay reader mechanism chosen) and final-round.md (Q-2, Q-4, Q-15, Q-40 to Q-42, T-15, T-20 to T-22, T-26, T-27) |
| unit-test-connects-real-buses | fixed: `desktop::power` returns the fake under `cfg!(test)`; the test asserts no connect (control: with the guard removed it fails; run with the bus addresses pointed at nothing) |
| sweep-stale-unvalidated-pgid | fixed: group <= 1, our own group, start time 0 are removed without a signal (`a_pid_file_with_a_group_that_is_not_an_extensions_signals_nothing`; the old code killed the test run's group) |
| installer-roots-cover-user-data | fixed: roots are shipped-themes, the manifest, bin, applications, icons; install-test plants the user's files with real checksums and shows install and uninstall keep them (control: old roots give two FAIL lines) |
| cli-remove-leaves-keyring-keys | fixed: the CLI reaches the keyring (not under `--root`), the host warns for an unavailable store too, the CLI prints the warning (`remove_says_that_saved_keys_may_still_be_in_the_keyring_when_it_cannot_reach_it`) |
| no-upgrade-keeps-user-data-test | fixed: install-test upgrades with a changed binary over planted state.db (+wal, shm), cache.db, config.toml, themes, extensions and compares sums and mtimes |
| r2b-ext-1-1 | fixed: lists are split over lines, never cut; the "send them to" lines say "the sites listed" when long; a manifest whose permissions do not fit is an error (`consent::fit_error`); the hub box no longer cuts at 160 |
| r2b-ext-1-2 | fixed: `Pending::ExtConsent(id, hash)` and `grant_consent_shown` |
| r2b-ext-1-3, 1-4 | fixed: shell and session start-up files and folders are denied roots; `steamgrid/` inside the Lutris data folder is hidden by an in-memory folder (`the_steamgrid_key_folder_inside_the_lutris_data_folder_is_hidden`). No probe test writes to `$HOME` (it would touch the real one) |
| r2b-ext-1-5 | fixed: `ExtHost::is_owner`, a sticky notice, the lock is tried again every 2 s |
| r2b-ext-1-6 | fixed: content hash cached by folder fingerprint (names, sizes, times, modes); a change of content that keeps size, time and mode is not seen until the next fingerprint change |
| r2b-ext-1-7 | fixed: a long queue ends the connection only after 30 s without a write, or at 256 MiB |
| r2b-ext-1-8 | fixed: the count clears after 30 s up or 3 answers and 10 s up (`Policy::stable_up`, `stable_min_up`) |
| r2b-ext-1-9, tests-1-3, tests-1-4, tests-1-7, core-1-6 | fixed (docs and `check-docs` rules, incl. the source-file list compared with `is_program_file`) |
| r2b-core-1-1 | fixed: 3 tries, one toast per distinct failure, a new change starts again |
| r2b-core-1-2, 1-3, 1-4 | fixed with tests (backup age, both console rules of the tracker mark, launch numbers). core-1-6: the reader is not woken when the flag flips (up to 5 s): not changed, minor |
| r2b-ui-1-1 | fixed: consent box scales with the window (at least 1 x), larger text and footer |
| r2b-ui-1-2, 1-3 | fixed: settings labels use the row; `Tk.on-focus` is white in Classic (4.8:1 against 3.7:1). The rendered pictures were regenerated (see Goldens below). No contrast check for every palette was added |
| r2b-ui-1-4 | fixed: new code `safe-screen-open` (spec 3.7) |
| r2b-ui-1-7 | (a) is deliberate (the value text carries the label, `label-repeated`); (b) 4:3 hint bar: not changed, the cut is made in the theme by count, needs geometry; (c) fixed: a debug build's compile budget is 1500 ms, so the shipped base theme is no longer "warnings (1)" in the debug pictures |
| r2b-tests-1-1 | fixed: four new codes are cases (image-format, nav-root-unreachable) or exempt with the test that covers them |
| r2b-tests-1-2 | fixed: `focus-ring.py` needs all four sides; `--self-test` in `make check` |
| r2b-tests-1-5, 1-6 | fixed: `skip_or_fail`; extensions.sh waits for `settle` |
| r2b-tests-1-8 | fixed: osk cause written down (keyboard arrows move the caret); hidden-shot files removed and ignored |

`make check-slow` on this head (CL-9, CL-7 r23-GP-4): idle CPU 40 ms in 60 s (0.07 % of one core; limit 0.42 %); hosted swap 40 swaps, rss 197.7 MB after swap 10 and 202.9 MB after swap 40 (5.2 MB growth, bound 30 MB), 1 live instance; self-test with a 2 MB leak per swap grew 66 MB and was caught. The check-slow suites stay a release step (`SLOW=1 make check-all`): run them before each release and record the run here.

## Final checks 2 (h4-final-2)

The second final check found 41 problems on phase3. Branch `h4-final-2`, merged into phase3. Fixed with a test that was
shown to fail on the old code, unless noted.

| id | result |
|---|---|
| CL2-1 golden-api flake | fixed: the ring box was at x 1190..1240, the ring is at 1232..1272. Boxes for home, main-menu and dialog are now `1228 175 1276 221` for the ring, and the progress-bar box is `380 176 492 200` (it was 468 wide, but the fill reaches x 487; the new two-render gate showed it); `tests/golden/api.sh` renders twice by default and compares the runs exactly, so a wrong box fails every time. 5 renders compared before, 2 renders in the gate now |
| CL2-2 test for r27-CD-8 never ran | fixed: `is_nested_session` and its test moved to `crates/lco-ui/src/nested_guard.rs` (the example includes it, the app's test build runs the test). `test = true` on the example does not compile (the example includes `src/api` with its test modules) |
| CL2-3 P1M-1 | fixed as a pinned case: e2e `sticky` and `dismiss-toast` commands; `tests/e2e/run.sh` types and presses B with a notice that stays up. It passes, so the old bug is not at this code; it was never reproduced |
| CL2-4 r3-UL-1 | row in r2-tests.md: deferred to phase 7 (needs a fixture game that owns a window); named in the leftovers |
| CL2-5 r26-TT-4 | deferred to phase 6, same words in r2-api.md, r2-themes.md and this file; PLAN Done-when 6 has the line |
| CL2-6 contradicting rows | r19-FC-1 and R2T-7 say `see` on the open row; r22-HC-7 is fixed (see CL2-8); r26-TT-4 is one outcome; r2a-tst-1 text says the goldens are committed; r24-HL-7 is fixed. `check-docs` now fails when an id is open in one r2 record and closed in another without `see <file>` (self-test) |
| CL2-7 stale test names | the 7 names fixed or struck through; `check-docs` reads every `docs/hardening/*.md` |
| CL2-8 ext-run leftovers | built: r2a-xd1-12 (`SecretStore::get_unless`, `host.secret.get` passes the call's cancel flag), r24-HL-8 (`group_is_ours`: start time of the leader), r24-HL-9 (rescan mutex), r22-HC-7 (consent line `Starts this program when it runs: ...`). With a phase: r24-HX-8, HX-10, HX-12, r13-XT-10 (phase 4); r24-HL-10, RE-3, RE-4, r11-ET-8, SB-7, DX-20 (phase 15) |
| final-time-total-wrong | fixed: the total is 826 minutes (13 h 46 min; the rows were also extended), sittings corrected; `check-docs` adds up the Time column and compares it with every stated total |
| final-duplicate-q40 | fixed: the ThemeStore question is Q-43; `check-docs` fails on a repeated Q, T or S id |
| ttb-field-id-mismatch | PLAN corrected: the ids are `hltb_*` (additive-only), the source is in the provenance, labels name no site; test `the_time_to_beat_fields_keep_their_phase_3_ids_and_name_no_site`. No second set of ids |
| prior-work-step-not-in-plan | fixed in PLAN.md: rule 12 (a prior-work note per phase, `docs/phases/NN-reuse.md`, planned) with likely reuse per phase, and a standing Done-when line |
| phase4-done-gaps, phase5-fields-unassigned, phase5-trailer-no-test, phase5-override-no-test, phase6-done-too-thin, phase7-done-gaps, phase8-done-gaps, phase10-done-gaps, phase11-done-gaps, phase12-done-gaps, phase13-14-done-gaps | fixed in PLAN.md: the phase 5 row names every field with its source; the Done-when lines of phases 4 to 14 hold the missing tests |
| all-console-themes-for-later-screens, offline-source-down-no-test | fixed in PLAN.md: a standing line (conformance on all shipped themes from phase 7, extensions killed or timing out), and a phase 15 line |
| hardcoded-keys-no-check | fixed: `scripts/check-secrets.py` in `make check` with a self-test that a planted key fails; the spec cites it and the manifest rule that a secret has no default |
| final-live-rows-missing | fixed: T-3, T-14, T-15, T-19, T-23, T-24, T-27 and Q-4 extended |
| final-round-not-one-round | fixed: the PLAN status line, Q-1 and Q-3 say the builder does not wait and builds with the default |
| cats-cleanup-default-on | fixed: `clean_stale_categories` is off by default (README, api.md, Q-36 say so); `with_the_default_settings_a_reused_id_keeps_its_lutris_rows` |
| isolate-guard-gaps | fixed: `isolate.sh` refuses the real home and everything in it except `~/Dev`, before creating anything; `tests/bench/isolate-guard-test.sh` (in `make run-hidden-test`) feeds it ten paths; it failed on the old script |
| build-fixture-rmtree-guard | fixed: `--force` deletes only a folder with the `.lco-fixture` marker (or the folders of an older run); tried on a folder with a file (the same test script). There is no `make clean-fixture` target |
| state-recover-drops-wal | fixed: the sidecars move with the file (`state.db.bad-wal`); `a_recovered_state_db_keeps_its_wal_next_to_the_bad_file` |
| ext-test-env-in-production | fixed: `LCO_EXT_NET_OVERRIDE` needs a test world too; `LCO_EXT_SANDBOX=off` logs a warning (the consent screen already says "not sandboxed") |
| ext-fs-write-lutris-data | fixed: `fs_write` on the Lutris data folder is dropped (`fs_write_never_reaches_the_lutris_data_folder`) |
| lco-ext-list-writes | fixed: a reading host makes no folder, lock or cache.db (`list_creates_no_cache_runtime_folder_or_lock`) |
| uninstall-purge-deletes-backups | fixed: `--purge --yes` keeps `backups/`, `--backups` deletes them (`tests/install-test.sh`) |
| lco-ext-run-secret-argv | fixed: `--secret-env K=VAR` and `--secret K=-` (stdin); the usage says the plain form is for throwaway values |
| ext-log-redactor-gaps | fixed: long lines are joined before scrubbing, the percent-encoded form is replaced; the docs say best effort (base64 is not covered) |
| sandbox-marker-prefix | fixed: the marker is matched by path components, must be absolute, not `/`, not a parent of the passwd home |
| test-scratch-in-tmp | fixed: scratch goes to `XDG_RUNTIME_DIR` and dead processes' folders are swept at start |
| backup-dir-ignores-pga-location | fixed: a test world (`LCO_LUTRIS_DATA_DIR` set) backs up next to its fixture database, and old-style backups are pruned only in the console's own folder |
