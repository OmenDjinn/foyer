> Historical: describes the old Hub host and themes deleted 2026-12-19; copy in ~/Documents/Foyer-shelved-themes-reference

# Hardening round 2: ext-run (fix round 1)

Outcomes: fixed, fixed-doc, already-fixed, wrong, duplicate (of id), deferred (phase N), not-done (reason). Items of the brief that are not in this table were not started (see Remaining).

| id | outcome | what changed | test | commit |
|---|---|---|---|---|
| r24-BC-2 | fixed | `is_unsafe_display_char` also covers U+2028/2029, zero-width and format characters (U+00AD, U+200B-200F, U+2060-206F, BOM, U+FFF9-FFFB, tag characters, U+180E, U+034F). Fix round 2: U+200C/200D stay legal between two letters, marks or symbols (`display_char_is_unsafe`) | `tests/manifest.rs` `line_separators_and_zero_width_characters_are_not_plain_text` | 8395a68 |
| r24-BC-3 | fixed | `Diag` Display cleans path and message (covers every CLI print) | none of its own beyond the clean_display tests (no install-with-ESC test added) | 8395a68 |
| r24-HL-1 | fixed (part) | only the runtime-lock owner starts extensions (`not-owner`); shutdown gives the lock back. The reaper stop for a failed gate() is not done | `tests/runtime.rs` `a_second_host_does_not_start_extensions` | 8395a68 |
| r2a-xd1-8 | fixed | an unreadable or invalid manifest at start fails that start (`Start`), `enabled` stays | `tests/runtime.rs` `an_unreadable_manifest_does_not_turn_the_extension_off` | 8395a68 |
| r2a-xd1-2 | fixed (part) | `rescan` stops the process when the manifest part of consent changed. A data-file-only change turns `enabled` off (reason consent) at once and the reaper stops the process within about 500 ms (fix round 2: the earlier note 'keeps running by design' was wrong). Broker re-check of consent per call not done, so the process keeps its rights for up to 500 ms | `tests/runtime.rs` `a_data_file_added_next_to_the_program_withdraws_consent_and_the_reaper_stops_it` (fails with the reaper off). The `withdrawn` loop in `rescan` is not provable by a test: `rescan`'s change branch stops a running extension for any manifest change first, so the loop is a second guard | 8395a68 |
| r24-HX-2 | fixed | `FormState::number` and the hub row build never panic on min > max or NaN; min above the default max works | `hub_ext.rs` `a_number_setting_with_only_a_big_min_opens_and_stores_a_clean_value` (fails without the fix) | 5709960 |
| r27-NF-3 | fixed | default step is 0 (no snapping) | same test | 5709960 |
| r27-NF-4 | fixed (part) | an f32 value is stored through its shortest decimal text. Values above 2^24 still need an f64 form row (not done) | same test (partly) | 5709960 |
| r24-BC-8, r24-DX-18, r24-HX-11 | fixed | UI Remove deletes the data folder too and the dialog lists what is deleted; a hand-added folder is kept | `hub_ext.rs` `removing_from_the_screen_deletes_the_data_folder_and_the_dialog_says_so` | 5709960 |
| r13-XT-1 | fixed (part) | dialog text corrected; the extensions.sh asserts are not added | same test | 5709960 |
| r10-AN-1, r27-DL-3 | fixed (part) | `ext_open_settings` and the action confirm use `close_layers()`. Only the settings path has a test | `hub_ext.rs` `an_extension_screen_opened_over_a_dialog_closes_the_dialog_properly` | 5709960 |
| r24-RE-9 | fixed | `remove` returns an error when the fallback deletes also fail | lifecycle.rs remove_returns_an_error_when_the_saved_data_cannot_be_cleared (a trigger makes every delete fail; fails without the check) | final checks |
| r24-HL-4 | fixed | failures are cleared only after 3 answers or 30 s up (`STABLE_ANSWERS`, `STABLE_UP`) | `tests/lifecycle.rs` `one_answer_before_every_crash_does_not_reset_the_failure_count` (fails with STABLE_ANSWERS = 1) | 3ea08eb |
| r24-SB-3 | fixed (part) | bwrap only from /usr/bin/bwrap. command[0] resolution against the box PATH not done | none (a PATH-planted bwrap cannot be tested with the probe cached once; /usr/bin is first on PATH here) | a2e8011 |
| r24-RE-1, r11-SS-9 | fixed | a read-only host never falls back to recover or migrate, even as lock owner | `tests/runtime.rs` `a_reading_host_never_recovers_a_damaged_state_file`; `tests/cli.rs` test renamed (expectation changed on purpose) | a2e8011 |
| r24-HX-1, r27-NF-14 | fixed (part) | settings read-modify-write under one mutex, unique tmp name. Hub rebuild from the arriving answer not done | `tests/runtime.rs` `two_threads_setting_different_keys_lose_nothing` | a2e8011 |
| r2a-mrg-2 | fixed | `consent_screen_for` says Replaces when the id is a shipped one | `tests/install.rs` `the_install_screen_of_a_package_with_a_shipped_id_says_it_replaces_it` | 196a79d |
| r24-BC-4 | fixed (part) | every spawn entry says it runs outside the sandbox with your rights; more programs count as run-any-code. Exec in the box (SB-8) not done | `tests/manifest.rs` (two tests) | 2591c23 |
| r24-HX-4 | fixed | dynamic action label/icon/confirm/id are cleaned and cut | `tests/runtime.rs` `dynamic_actions_from_an_extension_are_cleaned_and_bounded` | 71cd111 |
| r24-HX-3, r24-RE-6 | fixed (part) | veto reason cleaned, one line, cut, prefixed with the extension name (also stated in protocol.md). Remote error text caps for actions not done | `tests/runtime.rs` `a_veto_reason_is_cleaned_cut_and_names_the_extension` | 3ddf392 |
| P1M-3 | fixed (part) | rpc_fuzz broken-pipe flake (the host ends the connection while the test still writes), the restart tests that raced the old host's lock, a wait instead of a one-shot in the cli upgrade test. See notes | see fix round 2 (10 green runs in a row) | 05a195f |
| r24-DX-1 | fixed-doc | protocol.md section 13 says what the code does (closed schema, only api major and min_host tolerated, no golden CI sentence) |  | 05a195f |
| r5-EP-10 | fixed-doc | protocol.md section 13 says what the code does (closed schema, only api major and min_host tolerated, no golden CI sentence) |  | 05a195f |
| r24-DX-3 | fixed-doc | protocol.md section 1 and reference.md section 9: 10 s polling, restart only for manifest or source change |  | 05a195f |
| r24-DX-4 | fixed-doc | game.started and library.changed marked not sent; exit and paused_s documented |  | 05a195f |
| r24-DX-5 | fixed-doc | stopped events carry no dir/prefix/exe (section 7) |  | 05a195f |
| r24-DX-6, r12-II-1 | fixed-doc (part) | not-wired notes for host.ui.prompt, host.paths, $STEAM_ROOT, $LUTRIS_DATA; $GAMEDIR removed from FS_VARS and the docs. Fix round 2: the wiring was done later (r24-SB-5, r21-HB-1) and the notes are gone; protocol.md section 8 and 9 say what is filled (`lutris_data`, `steam_root` only when a `steamapps` folder is found, `game_dirs`; libraries on other drives are not found yet). The prompt note stays true (no prompt dialog) |  | 05a195f |
| r24-DX-10 | fixed-doc | tutorial: at least once while the console runs, 5 tries |  | 05a195f |
| r24-DX-9 | fixed-doc | tutorial line added; fix round 2: it no longer promises a warning. It says the host sends no such event and the page shows nothing (the host warning is not built) |  | 05a195f |
| r24-DX-11 | fixed-doc | 300 s clamp in reference.md and protocol.md section 6 |  | 05a195f |
| r24-DX-12 | fixed-doc | cache is GET only, a Cookie header is dropped (fix round 2: protocol.md and reference.md say dropped, not refused, and 5 s rate wait), 16 in flight, option guard in the host.exec row |  | 05a195f |
| r24-DX-19 | fixed-doc | section 9 table: fs_write high, command text, hash scope |  | 05a195f |
| r24-DX-21 | fixed-doc | fixture mocks host.http only |  | 05a195f |
| r24-DX-7 | fixed-doc | panels.get and achievements.get not shown yet |  | 05a195f |
| r24-DX-8 | fixed-doc | which events reach only a running process; only console launches gated |  | 05a195f |
| r24-DX-23 | fixed-doc (part) | key table with a works-today column in reference.md |  | 05a195f |
| r11-EH-4 | fixed-doc | blocking host methods listed in the ExtHost rustdoc and reference.md section 10 |  | 05a195f |
| r11-ET-7 | fixed-doc (part) | reference.md wording fixed; the missing tests are not written |  | 05a195f |
| r5-ES-6 | fixed-doc (part) | protocol.md says only command actions are always asked and rpc authors must set confirm; the prompt part is HX-7 |  | 05a195f |
| r24-SB-4, r24-BC-5, r24-BC-6 | fixed | no `--share-net`, no resolv.conf/hosts: the box has an empty network namespace, the `network` permission only widens what `host.http` may contact; consent honesty text and protocol.md 3a say so | `tests/sandbox.rs` `the_network_permission_does_not_give_the_extension_sockets`, `a_network_permission_does_not_reach_abstract_sockets_of_the_host` (fail with `--share-net`, checked) | ce422cb |
| r24-SB-1 | fixed | `fs_read`/`fs_write`/game folders never bind sockets, devices, pipes, `/run`, `/dev`, `/proc`, `/sys`, `~/.ssh`, `~/.gnupg`, `~/.config`, `~/.local/bin`, keyrings, `.aws`, `.kube`, `.mozilla`; a folder that holds one (home, `/`) is refused too | `sockets_system_folders_and_key_folders_are_never_bound_in` (fails without the checks, checked). Fix round 2: `/run/media/<user>/<drive>` can be shown (`sandbox_path_is_denied`), the rest of `/run` cannot; protocol.md 3a lists what is never shown; test `a_removable_drive_under_run_media_can_be_shown_but_the_rest_of_run_cannot` (fails with the exception removed) | ce422cb |
| r24-SB-6 | fixed (part) | `--unshare-user --disable-userns --new-session`, size caps on `/tmp` and the home tmpfs. No seccomp, no RLIMIT_NPROC/memory cap or systemd scope | `an_extension_cannot_make_a_user_namespace` (fails without the flag, checked) | ce422cb |
| r24-SB-3 | fixed | a bare program name is looked up only in the box PATH (`/usr/local/bin:/usr/bin:/bin`) for a sandboxed run, and the extension sees that PATH; bwrap only from /usr/bin (earlier) | `a_program_name_is_looked_up_in_the_box_path_not_on_the_users_path` (the PATH value the extension sees); fix round 2: `tests/sandbox_path.rs` plants a python3 first on the host PATH and starts a sandboxed extension: the planted program must not run (control: an unsandboxed run does run it; fails with `spawn` using the host lookup; checked) | ce422cb |
| r24-SB-5, r24-BC-14 | fixed | `discover_known_paths`: `lutris_data` from the hub's Lutris paths (and the CLI), `steam_root` and `game_dirs` (only `steamapps`) by simple discovery; `game_paths` shows `game_dirs` only, not the Steam root | `known_folders_are_found_without_exposing_the_steam_root`, hub test `the_host_gets_the_lutris_folder_the_hub_already_knows` | see git log |
| r21-HB-1 | fixed | `BuildOpts.lutris_paths` is set on the hub in `app::build` before `attach_ext_host_async` (it was set later in main.rs) | `the_host_gets_the_lutris_folder_the_hub_already_knows` (sets the paths first, as build now does; the order inside `app::build` itself has no test) | see git log |
| r2a-mrg-3 | fixed | `host.on_event` is installed before `start_app_start_extensions()` | hub_ext.rs the_event_callback_is_set_before_the_app_start_extensions_start (a recording stand-in; fails with the calls swapped) | final checks |
| r24-HX-7, r5-EP-20, r5-ES-6 | fixed | without a UiBridge `host.ui.prompt` fails with UNAVAILABLE -32004 "the console has no prompt dialog yet" (not `cancelled`); protocol.md says so. A themed prompt dialog is still a later feature | `a_prompt_with_no_dialog_fails_with_unavailable_not_cancelled`; lifecycle test changed on purpose | see git log |
| r24-SB-9 | fixed | only Accept, Accept-Language, User-Agent, Content-Type follow a redirect to another origin | `credentials_are_dropped_when_a_redirect_changes_the_host` (Ocp-Apim-Subscription-Key added) | see git log |
| r24-HL-6 | fixed | a data file that only appeared does not clear a stopped extension's backoff (a new source file still does) | `fixing_the_program_of_a_crashing_extension_ends_its_backoff` (fails without, checked) | see git log |
| r24-RE-5 | fixed | no `game.stopped` row for an extension without consent or that is invalid/incompatible; a user-disabled one keeps its rows (documented behaviour, section 7) | `an_extension_without_consent_gets_no_game_stopped_rows` (fails without, checked) | see git log |
| r24-DX-13, r24-DX-14, r24-DX-15, r24-DX-16 | fixed | hello-metadata checks params (-32602), answers a bad line with -32700, ignores secret markers, no network line; protondb-tier checks the app id, 429 -> -32003, other errors -32004, sends `ctx`, ends on `$/cancel`, summary says the app id goes to protondb.com | `the_hello_example_survives_a_bad_line_and_ignores_a_secret_marker`, `the_hello_example_asks_for_no_network`, `the_example_answers_errors_with_the_right_codes`, `the_protondb_example_runs_against_its_fixture` (429/503/404/bad id) | see git log |
| r5-EP-2, r6-SE-10 | fixed | default `rate_wait` 5 s (below the 10 s request timeout) so -32003 arrives; protocol.md says 5 s | `the_default_policy_is_the_protocols` (asserts below 10 s) | see git log |
| r21-HB-5 | fixed | the category clean-up runs under `catch_unwind` and always sends `Bg::Cats`; failed ids now give a toast (hub.rs, one block) | hub test `a_panicking_category_cleanup_still_frees_the_busy_flag_and_says_so` | see git log |
| r22-HC-6 | fixed | `is_command_like(key, kind, can_run_programs)`: only text/path settings, whole words (`description` is not `script`), and every free text of an extension that may spawn or launch; the box names the extension and the key | `settings_that_name_a_command_are_found` (hub.rs, rewritten) | see git log |
| r24-BC-1, r5-ES-4 | fixed (part) | a link an extension returns opens at once only for a site the consent screen showed; other sites go through a host box (`Pending::ExtOpenUrl`); local/private links are refused; a placeholder in an `open_url` host is a manifest error. The box answer is only as strong as the dialog gate (TA-1, not in this area); schema text "needs no permission" not changed | hub test `a_link_an_extension_returns_is_opened_only_when_declared_and_never_for_this_computer` (fix round 2: backslash, `127.1`, `0x7f.0.0.1`, `localhost.`, `127.0.0.1.`, userinfo), `runtime.rs` `a_link_with_a_backslash_or_userinfo_is_not_passed_on` (fails with the old `url_host`; checked), manifest test `an_open_url_host_cannot_be_a_placeholder`. Fix round 2: `url_host` uses the `url` crate (what a browser reads, trailing dot dropped, a backslash means no host); `sanitize_action_result` refuses a backslash; the confirm box shows the link cleaned and cut to 200 characters | see git log |
| r24-HX-6, r18-EU-3 | fixed | disabling or removing an extension forgets the hub's answers and rebuilds the game page (what an off extension saved shows as stale, by design) | hub test `turning_an_extension_off_refreshes_what_the_selected_game_page_knows` (fails without, checked) | see git log |
| r24-RE-8, r24-HL-1 | fixed | the reaper looks every 500 ms at running extensions and stops one that is turned off in state.db or whose consent no longer fits the manifest (CLI disable, withdrawn consent). Fix round 2: only these two reasons (`running_must_stop`, one state row and the manifest hash, no settings file); an invalid or incompatible report and a cleared required setting do not stop a running process (that only blocks the next start), as r2a-xd1-8 decided | `an_extension_switched_off_in_state_db_by_another_process_is_stopped` (fails without, checked); fix round 2: `a_running_extension_survives_a_cleared_required_setting_but_not_a_switch_in_state_db` (fails with the old full `gate()`; checked) | see git log |
| r24-HL-7, r5-EP-7, r24-RE-7 | fixed | the launch gate asks every extension at once inside the one budget; first cancel wins. Fix round 2: protocol.md said 'one after the other'; now says at once | `a_slow_gate_extension_does_not_hide_a_veto_of_the_next_one` (fails without, checked) | see git log |
| r24-RE-2, r11-EP-11 | fixed (part) | more than 64 MiB waiting for the writer ends the connection (an extension that does not read its stdin). A no-progress timer and a bounded queue for notifications are not done | `an_extension_that_never_reads_its_input_ends_the_connection_not_the_host_memory` | see git log |
| r11-EH-1 | already-fixed | as the triage says; no change this round | existing tests named in the triage |  |
| r11-EH-6 | already-fixed | as the triage says; no change this round | existing tests named in the triage |  |
| r11-EH-7 | already-fixed | as the triage says; no change this round | existing tests named in the triage |  |
| r11-EP-3 | already-fixed | as the triage says; no change this round | existing tests named in the triage |  |
| r11-ET-2 | already-fixed | as the triage says; no change this round | existing tests named in the triage |  |
| r11-ET-3 | already-fixed | as the triage says; no change this round | existing tests named in the triage |  |
| r11-EH-10 | already-fixed | as the triage says; no change this round | existing tests named in the triage |  |
| r11-EH-12 | already-fixed | as the triage says; no change this round | existing tests named in the triage |  |
| r11-EH-14 | already-fixed | as the triage says; no change this round | existing tests named in the triage |  |
| r11-EB-10 | already-fixed | as the triage says; no change this round | existing tests named in the triage |  |
| r11-EB-7 | already-fixed | as the triage says; no change this round | existing tests named in the triage |  |
| r11-SS-11 | already-fixed | as the triage says; no change this round | existing tests named in the triage |  |
| r17-XS-3 | already-fixed | as the triage says; no change this round | existing tests named in the triage |  |
| r21-IS-4 | already-fixed | as the triage says; no change this round | existing tests named in the triage |  |
| r27-DM-3 | already-fixed | as the triage says; no change this round | existing tests named in the triage |  |
| r24-DX-17 | already-fixed | as the triage says; no change this round | existing tests named in the triage |  |
| r24-BC-13 | already-fixed | as the triage says; no change this round | existing tests named in the triage |  |
| r5-EP-22 | already-fixed | as the triage says; no change this round | existing tests named in the triage |  |
| r5-EP-3 | already-fixed | as the triage says; no change this round | existing tests named in the triage |  |
| r11-ET-11 | already-fixed | as the triage says; no change this round | existing tests named in the triage |  |
| r11-EB-3 | duplicate | duplicate of r24-BC-3, r24-BC-2 |  |  |
| r13-XW-2 | duplicate | duplicate of r24-HX-9 |  |  |
| r18-EU-3 | duplicate | duplicate of r24-HX-6 |  |  |
| r24-BC-5 | duplicate | duplicate of r24-SB-1 |  |  |
| r24-BC-6 | duplicate | duplicate of r24-SB-4 |  |  |
| r5-EP-20 | duplicate | duplicate of r24-HX-7 |  |  |
| r5-EP-5 | duplicate | duplicate of r24-HL-4 |  |  |
| r5-EP-7 | duplicate | duplicate of r24-HL-7 |  |  |
| r6-SE-10 | duplicate | duplicate of r5-EP-2 |  |  |
| r11-EH-16 | duplicate | duplicate of r11-EP-5 |  |  |
| r11-EP-11 | duplicate | duplicate of r24-RE-2 |  |  |
| r11-ET-8 | duplicate | duplicate of r24-RE-3 |  |  |
| r24-BC-14 | duplicate | duplicate of r24-SB-5 |  |  |
| r5-ES-5 | duplicate | duplicate of r24-BC-4 |  |  |
| r12-HW-6 | duplicate | duplicate of r10-AN-1 |  |  |
| r24-RE-7 | duplicate | duplicate of r24-HL-7 |  |  |
| r5-EP-6 | deferred (phase 12) | as the triage says |  |  |
| r6-SE-9 | deferred (phase 12) | as the triage says |  |  |
| r11-EP-7 | deferred (phase 5) | as the triage says |  |  |
| r11-EP-8 | deferred (phase 5) | as the triage says |  |  |
| r5-EP-12 | deferred (phase 4) | as the triage says |  |  |
| r5-EP-16 | deferred (phase 5) | as the triage says |  |  |
| r11-EP-5 | fixed | each running exec child has a pid file `<id>.exec.<pgid>` (with start time) in the pid dir, so the startup sweep finds grandchildren of a killed host; exec refuses once the extension is stopping (flag set under the children lock, checked again after spawn) | `broker.rs` `exec_refuses_to_start_a_child_once_the_extension_is_stopping` (fails without the flag); `runtime.rs` `a_running_exec_child_has_a_pid_file_for_the_startup_sweep`. A kill -9 host with a live grandchild is not tested end to end | 1a6124d |
| r11-EH-16 | duplicate | duplicate of r11-EP-5 | | 1a6124d |
| r11-EB-8 | fixed | exec reader threads write into a shared buffer; after the group kill the call waits one more grace and answers with what was read, so a `setsid` daemon holding the pipes cannot hang it | `runtime.rs` `a_daemon_that_left_the_group_and_holds_the_pipe_cannot_hang_exec` (hangs 30 s without the fix) | 1a6124d |
| r24-HL-2 | fixed | `actions.*` and `settings.*` have their own 2 slots; a slot wait that runs out is the new `CallError::Busy` (no failure, no event attempt used) | `runtime.rs` `stuck_actions_lists_do_not_take_the_slots_of_events` (fails with the shared pool). The job token for `dynamic_actions_checked` is not done | fcd943c |
| r25-EK-1 | fixed (test) | test only: the stopping hold is proved on the failure path (protocol error on the reader thread, group ignores SIGTERM, backoff shorter than the kill) | `runtime.rs` `a_failed_extension_that_ignores_sigterm_is_dead_before_its_replacement_starts` (a second copy starts without the hold) | b5e56d4 |
| r24-DX-22 | fixed | `pack_report` returns what was left out; the CLI prints `left out: <path>`; reference.md and protocol.md say so | `install.rs` pack test (hidden file and a link) | a1a1874 |
| r24-BC-12 | fixed | the plain-text check covers setting label/help/unit/placeholder/option labels, field labels, action labels and confirm texts, panel titles, badge labels and the library label (refused as a manifest error) | `manifest.rs` `labels_of_settings_actions_fields_and_options_are_plain_text` (fails without the loop); `hostile.rs` expectation changed on purpose: the setting and action cases are now refused. Fix round 2: a text default, an option value and a field group are checked too (`every_hidden_format_character_and_the_remaining_shown_texts_are_refused`) | da46774 |
| r24-DX-2 | fixed (test) | test only: `match = ["hltb_id"]` is clean, a bad id name is refused | `manifest.rs` `match_ids_may_be_any_id_name_but_not_a_bad_one` | da46774 |
| r5-ES-11 | fixed | log and pid folders are created 0700, log files 0600 (stderr loop and `host.log`); sdk-guide says the extension still holds the plaintext key | `runtime.rs` `the_log_folder_and_files_are_private` (fails without) | 3797d09 |
| r22-HC-2 | fixed | the consent box lists the permission lines first, then the honesty line, then author and summary; each line is cut (name 60, author 60, summary 200, permission lines 160) | `hub_ext.rs` `the_consent_box_lists_the_permissions_before_the_extensions_own_words` (fails with the old order) | 293c52c |
| r21-HB-2 | fixed (part) | the restore notice is a sticky toast and a later toast waits behind it (one slot) until the user dismisses it. Showing it on the Extensions screen is not done (needs a contract line, see XW-3). Touched `hub.rs` (`say`, `toast_next`, dismiss) | `hub.rs` `a_sticky_notice_is_not_overwritten_by_a_later_toast` (fails without). The set_ext_host call itself is not tested with a real Restored outcome | 6f589a4 |
| r24-HL-5 | fixed | three timeouts in a row that the host's own work would excuse count as one failure; an answer resets the count | `runtime.rs` `an_extension_that_is_busy_for_ever_is_not_excused_for_ever` (fails with the cap at 3000). `get_game` overall deadline not done | c42a0bd |
| r13-XT-10 | deferred (phase 4, with r6-SE-15 and the identity worker design) | `with_state` returns the value now; only `scan_state` can return None and there is no seam to force it in a hub test | | |
| r24-HL-3 | fixed (part) | a start that finds itself stopped (epoch mismatch) now counts as a stop in the same lock hold (`stopping += 1`), kills its exec children and then its group, so no second group starts during the kill grace. Stop of a half-started process at once (registering it in Rt) is not done: a disable during a slow initialize still waits for it to finish | `runtime.rs` `a_stop_during_a_slow_start_leaves_no_second_group_next_to_the_first` (new fake flag `slow_init`). Fix round 2: the test now runs unsandboxed with a fake that ignores SIGTERM and the closing of its input (`ignore_term,ignore_eof`) and a 1.2 s kill grace, so the old group lives through the grace; with the `stopping` hold removed it fails ("2 groups were alive at once"; checked) | |

## Notes (continuation run c1)

- Sandbox decision: deny by default. The box has no network at all; `host.http` is the only way out and the `network` permission is its allowlist. Extensions that opened their own sockets (none ship) stop working. Live check: run the real console once with a networked extension (protondb example) and see its tier arrive through `host.http` inside bwrap on the real machine.
- `sandbox_denied_roots` covers `~/.cache`? No: `~/.cache` is left allowed so fs_read of Lutris/Steam caches still works.
- Not done in this run (still open): SB-7/SB-8 (exec in the box), HL-2/3/5/7/8/9/10, HX-5/8/9/10/12/13, RE-2/3/4/8, ES-11, BC-12, BC-11/HC-7, DM-*, xd1-12, EP-11/EH-16 exec pgid sweep, HB-2/3, HC-2, XW-3/8, XT-10, DX-9/20/22.

- The record rows with a commit of `05a195f` hold the docs, the shutdown lock release and the flake fixes of the last commit.
- Decisions: only the host that owns the runtime lock starts extensions (`not-owner`), and `shutdown` gives the lock back so a host restarted in the same process can own it; a read-only host (`lco-ext list`) now fails on an old or damaged state.db instead of upgrading it (tests/cli.rs test changed on purpose); a veto text reads `Name: reason` (two tests changed on purpose); a failure count is cleared only after 3 answered requests or 30 s of uptime; the UI Remove also deletes the data folder.
- r2a-xd1-2: consent withdrawn by a changed manifest stops the process. A data file added next to an unchanged program also withdraws consent (its content hash changes) and the reaper stops a running unsandboxed extension within about 500 ms (test `a_data_file_added_next_to_the_program_withdraws_consent_and_the_reaper_stops_it`). The broker still does not re-check consent per call.
- Flakes found: rpc_fuzz `bad_json_and_non_rpc_lines...` wrote to a connection the host had just closed (broken pipe on the 10th garbage line); fixed by stopping the writes at the first error. `reliable_events_survive_a_host_restart` and the cli upgrade test raced the first host's runtime lock; fixed by releasing the lock at shutdown and waiting on a condition.
- Live checks needed: none of the done items need a real desktop. The hub Remove dialog and the number-row form should be looked at once in the real console (docs/final-round.md).

## Notes (continuation run c2)

- New default: `UI_SLOTS = 2` for `actions.*`/`settings.*`, `MAX_BUSY_EXCUSES = 3`. `CallError::Busy` is new (its RPC form is -32004 "the extension is busy with other requests").
- Tests changed on purpose: `hostile.rs` now lists the setting and action cases among the refused ones; `Broker` has two new fields (`stopping`, `pid_dir`), so the broker test helper sets them.
- The fake extension (`extensions/tests/fake/main.py`) got `list_mode = hang` and runs `actions.list` on a thread in `threaded` mode.
- Still open: SB-7/SB-8 (exec in the box), HL-3, HL-8, HL-9, HL-10, HX-5/8/9/10/12/13, RE-3/4, BC-11/HC-7, DM-2/4/11/12, xd1-12, HB-3, XW-3/8, XT-10, DX-20, kill -9 host + grandchild end to end test.
- Live check for docs/final-round.md: the sticky restore notice (damage state.db in a fixture HOME, start the console hidden, see the notice stay while other toasts wait).

## Notes (continuation run c3)

- Small run: only r24-HL-3 (part) was done. Everything listed under 'Still open' in the c2 notes stays open.


## Fix round 2 (r2c-refix-ext-run-1)

Rows for the 17 problems the verifiers found, then rows for the ids that had no row.

| id | outcome | what changed | test | commit |
|---|---|---|---|---|
| r24-BC-1 (both) | fixed | `consent::url_host` parses with the `url` crate (host as a browser reads it, trailing dot dropped, no host for a link with a backslash); `open_url_is_declared` and `url_is_local` use it, so `127.1`, `0x7f.1`, `localhost.` and `127.0.0.1.` are local; `sanitize_action_result` drops a link with a backslash; the "Open this link?" box shows the link through `clean_display` cut to 200 characters | hub `a_link_an_extension_returns_is_opened_only_when_declared_and_never_for_this_computer` (new cases); `runtime.rs` `a_link_with_a_backslash_or_userinfo_is_not_passed_on` (fails with the old `url_host`, checked) | see git log |
| r24-SB-3 | fixed (test) | test only | `tests/sandbox_path.rs` (fails when `spawn` looks the name up on the host PATH, checked) | see git log |
| r24-HL-3 (medium and low) | fixed (test) | test only, plus the fake flag `ignore_eof` (keep living when the host closes the input): without it the old process died on stdin EOF at once and the overlap window was empty | `runtime.rs` `a_stop_during_a_slow_start_leaves_no_second_group_next_to_the_first` fails with `rt.stopping += 1` and `kill_children()` removed ("2 groups were alive at once"; checked) | see git log |
| r2a-xd1-2 | fixed (test, note) | note corrected: a data-file-only change withdraws consent in `rescan` and the reaper stops the process within about 500 ms. The `withdrawn` loop in `rescan` cannot be proven by a test, because `rescan`'s own change branch already stops a running extension when the manifest changed; it stays as a second guard. Per-call consent in the broker is still not done | `runtime.rs` `a_data_file_added_next_to_the_program_withdraws_consent_and_the_reaper_stops_it` (fails with the reaper off, checked). Known edge: an unsandboxed user-folder extension that writes into its own folder changes the content hash and loses consent; the sandbox (default) makes the folder read-only | see git log |
| docs-stale-paths, r24-DX-6 | fixed-doc | protocol.md sections 8 and 9: `host.paths` answers `steam_root`, `lutris_data`, `game_dirs`; `$STEAM_ROOT` only when `~/.local/share/Steam` or `~/.steam/steam` has a `steamapps` folder, libraries on other drives are not found yet; section 3a says `game_paths` shows the `steamapps` folder only | none (text) | see git log |
| docs-stale-rate-wait, r24-DX-12 | fixed-doc | reference.md says 5 s; protocol.md and reference.md say a `Cookie` header is dropped (broker.rs drops it without an error) | none (text) | see git log |
| r24-BC-2 / r24-BC-12 | fixed | `is_unsafe_display_char` covers U+2060-206F, U+FFF9-FFFB, tag characters U+E0001/E0020-E007F, U+180E, U+034F; the check also covers a text setting default, an option value and a field group | `manifest.rs` `every_hidden_format_character_and_the_remaining_shown_texts_are_refused` | see git log |
| r24-BC-2 (ZWNJ) | fixed | `display_char_is_unsafe(prev, c, next)`: U+200C and U+200D pass between two letters, digits, marks or symbols (Persian, Kurdish, Indic, emoji), at the edge of a word or next to a space they are refused; `clean_display` and the host `cut` use it | `manifest.rs` `a_zero_width_joiner_inside_a_word_is_spelling_not_an_attack` (fails when the joiner is always unsafe, checked) | see git log |
| r24-RE-8 | fixed | `running_must_stop` (reaper): stops only for `enabled = false` in state.db or a consent that no longer fits the manifest; no settings file read, no secret lookup; an invalid or incompatible report and `needs-setup` do not stop a running process. Note: a transient invalid manifest cannot reach the reaper anyway, because `rescan` stops a running extension for any manifest change | `runtime.rs` `a_running_extension_survives_a_cleared_required_setting_but_not_a_switch_in_state_db` (fails with the old `gate()`, checked) | see git log |
| r24-DX-9 | fixed-doc | see the row above | none | see git log |
| r24-HL-7 | fixed (first counted as wrong; see the first row for it) | only `t.l1` holds the `launch` permission in the test, so only its veto counts and the text `Fake t.l1: nope` cannot depend on arrival order. The comment ("first one, in id order") and protocol.md ("one after the other") were wrong about the code (all at once, first cancel to arrive wins) and are corrected | none | see git log |
| r24-SB-1 | fixed | `/run/media/<user>/<drive>` is allowed (`sandbox_path_is_denied`); the rest of `/run` stays denied; protocol.md 3a lists what is never shown | `sandbox.rs` `a_removable_drive_under_run_media_can_be_shown_but_the_rest_of_run_cannot` (fails without the exception, checked) | see git log |
| P1-UNRESOLVED-ext-run (P2-new-1) | fixed | a running extension is stopped when a file changes that is a source file (list widened: php, jar, wasm, exe, mts, tsx, jsx, bash), has an executable bit, or is named in the old manifest's `command`; the snapshot stores the executable bit | `lifecycle.rs` `replacing_a_compiled_or_extensionless_program_stops_the_running_extension` (fails with the old rule, checked) | see git log |
| r5-ES-3 | fixed-doc (part) | state rows, queue, kv, consent, library rows, settings, secrets and cache were done earlier (`ext_forget_all`). The data folder: the console's Remove deletes it (r24-BC-8); `lco-ext remove` keeps it unless `--purge` (that is the "keep my data" choice). reference.md line 122 and the tutorial said a new package "starts from zero" even when the data folder stayed: now they say to use `--purge` when the id will be reused | none (text) | see git log |
| P1M-3 | fixed | see the notes: 10 full `cargo test -p lco-ext` runs in a row, all green | log in the notes | see git log |
| r21-HB-3, r24-HX-9, r24-HX-5, r24-HX-13 | deferred to phase 4 (library core) | UI-thread work in `make_identity`, selection and library change, and the held game keys: needs a worker design for the hub (state.db connection of its own, incremental scan) that touches `hub.rs`/`identity` code of the engine area. Not started in this round | | |
| r13-XW-3, r13-XW-8, r21-HB-2 | deferred to phase 4 (Extensions screen) | needs an Extensions-screen banner (a contract line for the themes) and wiring of host events; the toast part exists (restore notice). The docs already say what is not wired | | |
| r6-SE-15 | deferred to phase 4 (identity) | identity fixtures made by Lutris's own add_or_update and a phase 2 HOME are the core area's | | |
| r22-HC-7 | fixed | the consent box now has the line `Starts this program when it runs: <run.command>`; the hash goes through `Pending::ExtConsent` (r2b-ext-1-2) and an action that runs a command is confirmed in the host's own box (`ask_host`, hub_ext.rs) | `the_consent_screen_names_the_program_the_extension_starts` (manifest.rs) | final checks |
| r24-DX-20 | deferred (phase 15, the docs pass on a machine without bwrap) | needs a run of the tutorial on a machine with and without bwrap to show both sentences; the tutorial text is unchanged | | |
| r24-HL-10 | deferred (phase 15, test hardening) | timing-based tests are kept as they are; this round's new tests wait on conditions. An `Env` drop that kills its groups is not written | | |
| r24-HL-8 | fixed | `group_is_ours`: a kill is sent only while the group leader's start time is still the one recorded at spawn; another start time means the pid number was reused and nothing is signalled | `a_group_whose_leader_has_another_start_time_is_not_ours` (supervisor.rs) | final checks |
| r24-HL-9 | fixed | `rescan` takes a mutex; the test counts how many scans run at once (a 2 ms pause widens the window in test builds) | `two_rescans_never_run_at_the_same_time` (host.rs; 8 with the lock removed, checked) | final checks |
| r24-HX-10 | deferred (phase 4, hub worker design) | cache `NoCapability` as "no dynamic actions" and pass the cancel token; hub and scheduler work | | |
| r24-HX-12 | deferred (phase 4, hub dialogs) | queued dialogs and per-action in-flight tracking: hub design change | | |
| r24-HX-8 | deferred (phase 4, hub worker design) | event ring cap and refresh only when something visible changed: hub work | | |
| r24-RE-3, r11-ET-8 | deferred (phase 15, test hardening) | the mutation fuzz still accepts a closed connection as proof; rewriting it was not started | | |
| r24-RE-4 | deferred (phase 15, test hardening) | the five-attempts test still queues one event | | |
| r24-SB-7 | deferred (phase 15, with the sandbox settings work of r24-SB-8) | more sandbox attempts from inside (parent folder rule, `game_paths`, pid namespace) were not written; this round added the PATH and `/run/media` cases | | |
| r24-SB-8 | deferred (phase 15) | running exec children in the box and inverting the "run any code" rule belong with the sandbox settings work of phase 15 | | |
| r27-DM-11, r27-DM-4, r27-DM-12 | deferred (phase 4) | request tokens for page answers and activating page rows come with the panels and fields work of phase 4 | | |
| r27-DM-2 | deferred (phase 4) | typed field constructors for extension fields: phase 4 fields | | |
| r2a-xd1-12 | fixed | a second keyring `get` for a key that waits on a prompt answers Unavailable at once; the store trait now has `get_unless(.., cancelled)` and `host.secret.get` passes the call's cancel flag, so the first call also ends within 50 ms of a cancel | secret_service.rs tests a_second_get_for_a_key_that_is_waiting_on_a_prompt_raises_no_second_prompt, a_get_that_waits_on_a_prompt_ends_when_the_call_is_cancelled | final checks |

## Notes (fix round 2)

- Stale text fixed: protocol.md (paths, `$STEAM_ROOT`, Cookie, game.starting asked at once, sandbox never-shown list), reference.md (5 s wait, Cookie, data folder on remove), tutorial.md (no event-capability warning, `--purge` and the data folder).
- Tests changed on purpose: `runtime.rs` `files_an_extension_writes_do_not_look_like_an_update` no longer writes a top-level `mod.pyc` (only `__pycache__` is left out of the content hash, so a stray file there withdraws consent, as for any data file); `withdrawing_consent_stops_the_running_process` asserts the stop at once.
- New fake flag `ignore_eof` in `extensions/tests/fake/main.py`.
- P1M-3: 10 full runs of `LCO_REQUIRE_SANDBOX=1 cargo test -p lco-ext` in a row (logs in the scratch folder `r2-r2c1/run1.log` to `run10.log`). Loop output: `run 1 green` to `run 10 green`, no failure, no retry. Run on an otherwise busy machine (4 jobs, nice 15). The flaky tests named in the first notes (rpc_fuzz broken pipe, the restart tests that raced the old host's lock, the cli upgrade test) had their causes fixed in round 1; none of the 10 runs flaked.

## Notes (fix round 2, re-fix 2)

- R3-1: new fake flag `exec_in_init` (asks for a long `host.exec` child while initializing). Test `a_start_stopped_while_starting_ends_the_exec_child_it_began` disables the extension during the start and checks the child is gone. Proved: with `broker.kill_children()` removed from the epoch-mismatch path in `ensure_running` the test fails ("the exec child of a start that was stopped is gone"); restored, it passes.
- R3-2: `is_unsafe_display_char` now covers the rest of Cf: U+0600-0605, U+06DD, U+070F, U+0890-0891, U+08E2, U+110BD, U+110CD, U+13430-1343F, U+1BCA0-1BCA3, U+1D173-1D17A. Cases added to `every_hidden_format_character_and_the_remaining_shown_texts_are_refused`; both new tests fail on the old code.
- R3-3: a ZWNJ/ZWJ passes only when at least one neighbour is non-ASCII. `Stea<ZWJ>m` and `a<ZWNJ>1` are refused (cases in `a_zero_width_joiner_inside_a_word_is_spelling_not_an_attack`; fails on the old code).
- R3-4: the r2a-xd1-2 line in the first notes now says what the code does (consent withdrawn, reaper stops it).
