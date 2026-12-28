> Historical: describes the old Hub host and themes deleted 2026-12-19; copy in ~/Documents/Foyer-shelved-themes-reference

# Hardening round 2: area core, fix round 1

Branch h4-core (from 09fbdb5). Table: id | outcome | what changed | test | commit.
Commits: A = dda6266, B = 119c8ca, C = 3f5f1d6 + the redo commit after it, D = the commit that adds this file.

| id | outcome | what changed | test | commit |
|---|---|---|---|---|
| r21-IS-1 | fixed | slug fingerprint is `slug:<slug>` (no runner); old `slug:x:runner` still matches (`same_fingerprint`) and is rewritten; uninstalled flag kept in kv | an_uninstall_scanned_in_between_keeps_the_key_through_the_reinstall, old_slug_runner_fingerprints_still_match_and_are_rewritten (fail with the runner back in the fingerprint) | A |
| r21-LW-1 | duplicate (r21-IS-1, r21-IS-3) | uninstalled rows give no "another game" evidence | a_reinstall_under_another_slug_after_an_uninstall_scan_keeps_the_categories | A |
| r6-SE-1 | fixed | as IS-1 | as IS-1 | A |
| r21-IS-3 | fixed | clearly_another_game: slug and config name differ, any runner. An identity last scanned as uninstalled counts too when the new slug has nothing in common with the old one (neither contains the other); foo to foo-gog is a reinstall and keeps the links; a row uninstalled now is never evidence | same_runner_id_reuse_is_detected; an_uninstalled_then_deleted_game_whose_id_is_reused_by_an_unrelated_game_is_flagged (fails with the old exemption); hub test a_game_with_the_same_runner_that_took_over_an_id_is_cleaned_too | A, 76d3a91 |
| r6-SE-3 | fixed | as IS-3; first-write backup exists (backup_before_write) | as IS-3 | A |
| r4-SD-4 | duplicate (r21-IS-3) | | | A |
| r25-HN-5 | fixed | code comments, and the docs lines are fixed in this branch: core.md r4-SD-4 and r6-SE-3 rows (slug and config name differ, any runner; flags hidden meanwhile), api.md and phase3-spec.md fingerprint `slug:<slug>`; scripts/check-docs.py fails on the old texts | check-docs stale rules (fail on the text at e668a3d) | A, dc4f81c |
| r21-LW-2 | fixed | more than 3 stale ids, or over 5 % (with 2+), is a different library: marks dropped, nothing deleted, one toast; config switch clean_stale_categories (default on, Settings toggle); after a clean-up that removed links a toast names the game(s) and the link count (fix round 5) | many_ids_changing_owner_at_once_delete_nothing, hub::many_ids_changing_owner_at_once_toast_and_delete_nothing, hub::with_the_clean_up_switched_off_a_reused_id_keeps_its_rows_and_gets_a_new_key, hub::a_clean_up_that_removed_links_says_which_game_and_how_many (each fails with its hunk turned into `if false`) | A, 7f43c21 |
| r21-LW-3 | fixed | link set stored in kv `cats_links:<key>` at first attempt; only those links deleted | a_retry_deletes_only_the_links_seen_when_the_id_was_flagged, clearing_only_the_listed_links_keeps_a_link_added_later | A |
| r21-LW-4 | fixed | BACKED_UP is path -> time; clear-delete window 5 min, set_flag 1 h | a_delete_after_the_window_makes_a_new_backup_and_one_right_after_reuses_it | A |
| r21-LW-5 | fixed | save_config(enabled, why_not): Err when config.toml could not be read | a_run_that_cannot_read_config_toml_says_so_on_every_change | A |
| r21-LW-6, r21-HB-6 | fixed | Config::save_noting returns the .bad path; hub toasts it | saving_over_a_file_broken_after_start_says_where_it_went, a_save_over_a_file_moved_aside_toasts_where_it_went | A |
| r22-AW-3, r22-HC-9 | fixed | salvage written back via render_over(.bad text); load_read_only for runs that do not persist (main.rs) | a_salvaged_config_is_written_back_and_the_second_load_is_clean, the_read_only_loader_leaves_a_broken_file_alone | A |
| TS-10 | fixed | failure injected with a directory at config.toml.tmp; the clean-up retry test injects its failure with a BEFORE DELETE trigger that raises (works as root) and asserts the first run failed | failed_save_keeps_old_file (fails when atomic write is replaced by plain write); a_retry_deletes_only_the_links_seen_when_the_id_was_flagged (fails without the trigger) | A, f0fc196 |
| r21-IS-5 | fixed | daily quick_check at open; failure restores from the newest valid daily copy (.bad kept, notice set); with no valid copy the file is left alone | a_file_that_opens_but_fails_quick_check_is_restored_from_a_daily_copy, a_healthy_file_is_checked_at_most_once_a_day | B |
| r25-EK-2 | fixed-doc | notices are a list (cap 5), prior notices carried over a restore; `remember_outcome` returns the write error. On the restore path (`recover`) a failed notice write is retried once, then kept in a marker file `state.db.notice` that `take_restore_notices` also reads (see E1) | two_restores_before_the_console_runs_keep_both_notices, a_notice_that_cannot_be_written_is_an_error_not_a_log_line (the function only) | B, dc4f81c |
| P1M-6 | fixed | Rebind also parks the identity that holds the target id | a_swap_split_across_slices_applies (fails without the extra park) | B |
| P1-UNRESOLVED-core (r6-SE-3-race-second-flag) | fixed | second flag press on a stale game while one is in flight is refused with a toast | a_second_flag_press_on_a_stale_game_waits_for_the_first | B |
| r21-TP-1, r8-CF-2 | fixed | the launch mark is read from the environ of every ancestor, never by comm | a_lutris_that_runs_as_python3_is_found_by_its_mark_not_its_comm | C |
| r21-TP-5 | fixed | mark = `<pid>:<start>`; accepted only when that process is alive with that start time and is me or a lutris-console | a_mark_of_a_console_that_is_gone_or_a_bare_one_proves_nothing | C |
| r21-TP-4 | fixed | Tracker::scans() counter; thread test with a fake /proc | one_scan_that_misses_a_group_sends_nothing_and_two_send_one_empty_event (fails with the debounce off) | C |
| r21-TP-3, r3-CD-6 | fixed (duplicate for CD-6) | request runs as a task on the D-Bus runtime and holds the pending flag until it ends or the task cap (`TASK_CAP`, 10 min, `with_task_cap` in tests) passes; then the call is dropped, the flag clears, a warning is logged | private_bus: second request Busy after NoAnswer, clears after the stand-in answers; a stand-in that holds 8 s with a 300 ms cap clears the flag (fails with the cap off) | C, afaf344 |
| r21-TP-6 | fixed | daemon in its guard before any fallible call, PDEATHSIG, stand-in matches by title | a_failed_bus_start_leaves_no_daemon_behind (fails without the kill on drop) | C |
| r21-TP-2, r23-GW-1 | fixed | nested_activate.sh checks the KWin report of every step (Ok for the real pid and the minimized window, the Err text for 999999, Requested(KwinScript) and Requested(WindowsRunner) for the chains), the guard uses $HOME, a failed build of the example stops the run, the build uses JOBS (default 4); ran make nested-activate: all PASS | nested_activate.sh itself; proof: changing one wanted report text made the run print FAIL and exit non-zero | 4abb457 |
| r21-LW-3 (scope note) | fixed-doc | the link set is taken at the first clean-up attempt (the worker starts in the same call that sets the mark, so it is the mark time unless pga.db is locked for 500 ms); not taken in the scan because that runs on the UI thread. Limit written in api.md and core.md | | dc4f81c |
| SIDE-env-reads | fixed | an ancestor's environ is read for the mark only when its comm or first four command line words contain `lutris` (the user's python3 .../lutris-steamgrid qualifies); shells, terminals and systemd --user are not read. Header and api.md say so | an_ancestor_that_does_not_look_like_lutris_is_not_read_for_the_mark (fails when every ancestor is read) | 2e1245c |
| DOC-r2-core-stale | fixed | api.md, phase3-spec.md, core.md, doc-notes-p1.md: launch mark `<pid>:<start time>`, fingerprint `slug:<slug>`, clean-up rule, Held per pad, SP-07 wording; check-docs rules fail on `LUTRIS_CONSOLE_LAUNCHED=1`, `slug:<slug>:<runner>` and the old rule text | check-docs.py (the four rules match the text at e668a3d) | dc4f81c |
| r6-SE-6 | deferred (phase 5) | | | |
| r4-SD-1 | deferred (phase 4) | | | |
| r11-SS-8 | already-fixed | | | |
| r6-SE-2 | already-fixed | | | |
| r21-CI-1, r18-IE-8 | fixed | Held reports the Select/Start of one pad; the chord needs both on the same pad; B stays the OR | select_on_one_pad_and_start_on_another_is_not_the_chord (fails with the old OR) | 4f7cfcb |
| r21-CI-3 | fixed | right stick events are made only while a flag the app sets is on (nothing sets it yet), coalesced to 16 ms; the value held back is sent by `Translator::flush` (the reader loop waits one gap while one is pending) once the gap has passed; the centre goes out at once, also when the flag has just gone off; a flag that goes on with the stick held sends its value | a_right_stick_value_inside_the_gap_is_flushed_when_the_gap_has_passed, reader::run_sends_the_last_right_stick_value_after_the_stick_stopped (fails with the flush removed), a_thousand_right_stick_events_in_100_ms_... | 4f7cfcb, 982eb8b |
| r21-CI-6 | fixed | PollGovernor keeps POLL_ACTIVE while a button, stick or trigger is down | a_held_direction_keeps_the_fast_poll_until_it_is_released (fails when `holding` is dropped) | 4f7cfcb |
| r21-CI-7 | fixed | smoke tests renamed to what they check; idle_wakeups doc says it counts the stop-flag wait timeouts only | make input-idle with POLL_IDLE at 1 ms: only the OS wake-up test fails (951 wake-ups/s) | 4f7cfcb |
| r21-CI-5, r8-TF-4 | fixed | sdl_smoke.rs header says: reader thread only, no pad, ~20 wake-ups/s idle, ~250/s while a pad is active; the same wording is in core.md SP-07 and the phase3-spec acceptance line | | 4f7cfcb, dc4f81c |
| r23-GP-6 | fixed | release measured: `make release`, `tests/perf/script-measure.sh --bin target/release/lutris-console` twice: 70 ms of CPU in 60 s = 0.12 % of one core idle (target 0.2 %); recorded in core.md notes, the spec acceptance line and tests.md. The script sets `LCO_USE_SOURCE_THEMES` and `LCO_BUNDLED_EXTENSIONS_DIR` so a release binary finds themes and extensions | script-measure.sh itself (its gate limit is 900 ms) | dc4f81c |
| r21-HB-1, r25-HN-3 | fixed | BuildOpts.lutris_paths: app::build sets lutris_paths and lutris_config_dir on the hub before the host attaches (the host can attach during build); main.rs no longer sets them afterwards | the_hub_has_the_lutris_paths_before_the_extension_host_is_attached (fails without the set) | 7154c95 |
| TA-1 | fixed | dialog_answer: a yes needs an Enter, Space, pad Accept, click or touch START the host saw since the dialog opened (note_accept); `is_pointer_accept` counts a mouse press and `TouchPhase::Started` only (Moved, Ended, Cancelled do not); arrow/D-pad/Tab and the press that opened the dialog do not count; a no needs any press. Consent, remove and command-like settings already use the host-drawn box (ask_host) | a_theme_cannot_answer_a_dialog_by_itself, only_enter_and_space_accept, an_accept_press_from_before_the_dialog_opened_does_not_count, main::only_the_start_of_a_touch_is_an_accept_press (fails when every phase counts) | 8403a6a, 0068e69 |
| r8-CF-6 | fixed | tracker header names what is read from environ and why; Stop uses the group's environ UUID (never comm); api.md says which ancestors are read | | e309154, dc4f81c |
| r2a-tst-10 | fixed | selected-index is clamped into the list at rebuild; the test checks the search route again | indices_stay_in_range_after_random_events_and_library_reloads (fails with the clamp off: step 312, index 5 of 0) | 2eba980 |
| r3-RF-9, r19-FC-3 | already-fixed (code) | daily integrity-checked backups, restore before fresh, once a day from the host housekeeping; exist before phase 4. The fate row in docs.md still says deferred phase 12 (docs area) | lco-state tests/state.rs backups | |
| r19-FC-1, FC-2, FC-4 | see r2-tests.md | fixed there (the fate-pointer check in `scripts/check-docs.py`); the docs area owns the README wording | | |
| README | touched | added the clean_stale_categories line: check-docs fails without it | | 1a5e1e3 |

## Not done, for the next agent
r19-FC-1/2/4 (docs area). Side notes SIDE-1 to SIDE-4 are not core's (docs/engine/tests). Extension sandbox (r24) and r12-II-1 belong to ext-run.

## Notes
- Stash accident: worktrees share one git stash. My uncommitted edits to launch.rs, tracker.rs, bus.rs and power.rs were lost into another worktree's stash; they were restored from the patch the coordinator saved (only my files), and the private_bus.rs power test redone. A stray `":9.9"` edit in activate.rs (a leftover report-break experiment, not mine) was reverted to 09fbdb5. I used git stash twice; never again.
- Defaults: clean_stale_categories = true; cap 3 ids or 5 %; quick_check once a day; notices capped at 5.
- Live checks: Lutris uninstall/reinstall with the real Lutris (python3 comm); the user's Settings toggle.
- Docs to fix by the docs area: core.md r4-SD-4 line and r6-SE-3 text (rule is now slug and config name differ, any runner), api.md fingerprint and launch mark wording.
- Round 2 fix round 1 (continuation): the gate list ran green in this worktree: make JOBS=4 check, readback.sh, integration-core, make input-idle, make nested-activate, make JOBS=4 e2e.
- Right stick: the router ignores RightStick, so the reader does not make them (ReaderConfig.right_stick is None). When a theme reads Input.right-stick, the engine sets the flag.
- Live checks: a real pad held for 12 s (release seen within 4 ms), Enter/Space/click on a theme-drawn dialog on the real desktop.

## Fix round 2 (continuation check)
- Every item in items-core.md has a row above; none is not-done (r23-GP-6 was measured, see its row). Priority items in core files re-checked: the clamps in lco-input use fixed bounds (-1..1), the launch timeout already ends "starting" (hub test launch_timeout_says_still_starting_and_blocks_a_second_play), Stop and the tracker use the environ mark, not comm.
- Gates run at this commit: make JOBS=4 check (the first run failed once and the rerun passed, same lco-ext timing flake the verifiers saw; log in sandbox/lco-h3/r2-core2-check.log), readback.sh, integration-core, make input-idle, make JOBS=4 e2e: green. nested-activate not rerun (lco-desktop unchanged since fix round 1).

## Fix round 3 (continuation check)
- No new code. Every item in items-core.md has a row; none is not-done (r23-GP-6 was measured in a release build, see its row).
- Gates at this commit: make JOBS=4 check, readback.sh, integration-core/run.sh, make input-idle, make JOBS=4 e2e: all exit 0. nested-activate not rerun (lco-desktop unchanged since fix round 1).

## Fix round 4 (continuation check)
- No new code. Every item in items-core.md has a row; none is not-done (r23-GP-6 was measured in a release build, see its row).
- Gates at this commit: make JOBS=4 check, readback.sh, integration-core/run.sh, make input-idle, make JOBS=4 e2e: all exit 0. nested-activate not rerun (lco-desktop unchanged since fix round 1).

## Fix round 5 (refix of verifier findings)
- Code: right stick flush, touch start only, power task cap, uninstalled-then-reused id flagged, tracker reads fewer environs, clean-up toast and hub tests, retry test without chmod. Docs: the lines the verifiers named are fixed here (not left to the docs agent): api.md, phase3-spec.md, core.md, doc-notes-p1.md, tests.md, check-docs rules.
- r21-IS-3 trade-off: an uninstalled-then-deleted id given to a game whose slug contains or is contained in the old one (foo, foo-gog) is still taken for a reinstall.
- Not changed: the hub tests that make pga.db read-only with chmod (stale_hub) still need a non-root user; the retry test no longer does.

## Refix 2

| id | outcome | what changed | test | commit |
|---|---|---|---|---|
| D1 | fixed | core.md names the two tests that exist; phase3-spec.md and themes/api-reference.md say the right stick is not wired yet (always 0); check-docs rule `tests`: every long snake_case name in backticks in core.md, r2-core.md and tests.md must exist in the code (the other hardening records still name missing tests: api.md, docs.md, ext-run.md; their owners fix them, then add them to the rule) | scripts/check-docs.py (fails on the old core.md names) | refix 2 |
| D2 | fixed-doc | api.md: the fast poll also holds while anything is held | check-docs only | refix 2 |
| E1 | fixed | `recover` always passes the notices of the damaged file (empty when none), so a restore never brings back the notice row saved in the copy; empty entries are dropped. A failed notice write on the restore path is retried once, then written to the marker file `state.db.notice`; `take_restore_notices` returns it and removes it, so a later console shows it even when an `lco-ext` command did the restore | a_restore_does_not_bring_back_a_notice_saved_in_the_copy (fails on the old code: 2 notices), a_notice_that_cannot_be_written_during_a_restore_is_kept_in_a_marker_file (real `recover` path; fails without the marker: 0 notices) | refix 3 |
| L1 | fixed-doc | api.md and core.md say related slugs are exempt (doom, doom-eternal); a test pins it | an_uninstalled_then_deleted_game_whose_id_is_reused_by_an_unrelated_game_is_flagged (extended) | refix 2 |
| F1 | fixed | private_bus test waits (up to 10 s, polling `available(LogOut) == Na`) instead of a fixed 200 ms sleep | `real_code_paths_against_stand_in_services` (condition wait; no new test) | refix 3 |
