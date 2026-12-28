> Historical: describes the old Hub host and themes deleted 2026-12-19; copy in ~/Documents/Foyer-shelved-themes-reference

# Hardening record: engine area

Branch `h3-engine`, from 3e41f80. Round 1. Outcomes: fixed, fixed-doc, already-fixed, wrong,
deferred (phase N), not-done (reason). "partial" rows say what is missing.

| id | outcome | what changed | test | commit |
|---|---|---|---|---|
| r9-TC-3, r9-TL-6 | fixed | `title()` skips empty parts; ids with `--` or a trailing `-` are refused by scaffold and by the manifest check; a failed scaffold removes its folder | hardening.rs `scaffold_titles_do_not_panic_and_bad_ids_leave_nothing`, `the_manifest_id_rules_...` | h3 engine: reserved built-in ids... |
| r9-TC-4, r9-TL-12, r6-ST-18 | fixed | `ThemeRoots::is_reserved`: `base` and every built-in id resolve only from the built-in folders; a user or extra folder with that id is ignored with a warning; `new` and `install` refuse them | hardening.rs `a_built_in_id_cannot_be_created_installed_or_shadowed`; manager.rs `list_reports_status_and_duplicates` updated | same |
| r9-TC-2, r9-TL-3 | fixed | unpack: archive size cap, entry cap 2000, each entry read through `take(declared+1)`, real bytes counted | hardening.rs `unpack_does_not_trust_the_declared_size`, `unpack_caps_bombs_entry_count_and_absolute_paths` | same |
| r9-TC-5 | fixed in round 4 | pack leaves out its own output and `*.lcotheme`, names skipped symlinks, packs with instantiate=true. | hardening.rs `pack_leaves_out_its_own_output_and_lcotheme_files` | same |
| r9-TC-6 | fixed | unknown flags, missing or bad values, surplus positionals exit 2; `check` takes several folders, worst code wins | hardening.rs `the_cli_rejects_bad_arguments_with_exit_2`, `check_takes_several_folders_...` | same |
| r9-TC-1 | fixed | `pack`, `install`, `list` run the analysis on a worker thread with the same timeout as `check`; pack and install instantiate | hardening.rs (CLI), existing child tests. (the hanging-package install test came in round 4) | same |
| r16-TG-2 | fixed | `check` runs `MockCase::all()`; `--mock N` adds a case; `--quick` (used by the app's child) runs the normal case only; default timeout 20 s; guide has a command reference with an exit-code table | hardening.rs `check_takes_several_folders_...` | same |
| r9-TL-5 | fixed | non-finite saved numbers ignored, `total_cmp` | hardening.rs `settings_ignore_non_finite_numbers_and_huge_files` | same |
| r9-TL-13 | partial | `theme.toml` over 256 KB and a settings file over 256 KB are refused. Not done: counts per table and index by key in `resolve` | hardening.rs `a_manifest_with_100k_params_is_refused_by_size` | same |
| r9-TL-2 | fixed | image params: absolute and `..` paths refused in `coerce` (defaults, variants, palettes, user settings); at use the path is canonicalised and must stay inside the theme folder | no direct unit test of `coerce` (private); covered by the path check only | same |
| r12-II-2 | fixed | the source-checkout themes folder is read only by debug builds or with `LCO_USE_SOURCE_THEMES=1` | tests/install-test.sh: installed `lco-theme list` finds base in shipped-themes and never `$ROOT/themes` (needs a release run) | h3 engine: install.sh... |
| r9-TH-9, r9-TL-7 | partial | `folder_hash` and `scan_assets` use `file_type()` (no link following), depth cap 16, 5000 entries. Not done: symlinked `theme.slint` read in the loader | hardening.rs `folder_hash_does_not_follow_links` | h3 engine: no symlink following... |
| r9-TL-1 | partial (round 2: see r2-engine.md) | `scan_assets` scans dot folders and every chain folder (parents under their own id); round 2 added backslash and URL-scheme paths, the `@image_url` and `@ image-url` spellings, templates with strings inside, `export { X as Actions }`, a child file that shadows an inherited asset, SVG `href`, and one pixel budget for the chain. Still not scanned: files the loader serves that are not `.slint` or `.svg`, and `@lco/` is not modelled | hardening.rs `a_screen_in_a_dot_folder_is_scanned_for_asset_escapes`, h4_engine.rs | same |
| r17-TS-4 | partial | image size of PNG, JPEG, WebP by `ImageReader::into_dimensions` (a damaged PNG falls back to its header); over 8192 or 40 Mpx is an error; 120 Mpx total cap. Round 2 did SVG size and image params (see r2-engine.md r17-TS-4). Not done: Lutris cover art and user assets (api area) | hardening.rs `oversized_jpeg_and_webp_are_errors_not_only_png` (fails on the old code: `png_size` returned `None` for a JPEG) | same |
| r18-IE-1 | fixed | the safe screen's pick uses the list stored by `enter_safe_mode` | manager.rs `safe_screen_pick_loads_the_row_that_was_shown_and_saves_the_choice` (fails with the old indexing: loaded `base` instead of `cinema`) | h3 engine: safe-screen pick... |
| r18-IE-3, r17-TS-5, r9-TH-7 | partial | a deliberate pick or Retry on the safe screen resets the boot record and saves the chosen theme (`set_guard`, `set_on_choice`; wired in app.rs). Round 2: `focus_ok` also needs a drawn frame since the instance was built where the backend reports frames (rendering notifier); the watchdog stays on the 1 s loop heartbeat. Not done: a restart test | same test | same |
| r9-TH-2, r6-ST-3 | partial | `enter_safe_mode` drops the live theme (`host.clear()`) so it cannot burn CPU or take keys. Not done: the "theme re-takes focus from a Timer" test | same test asserts `current()` is none | same |
| r12-HW-1 | partial | `--safe-mode` flag (no theme started, boot guard untouched). Round 2: tested by `tests/e2e/themes.sh` run 4 (`--safe-mode`) and the chords against a key-swallowing theme by run 3 and `tests/e2e/focus.sh` (r2-tests.md r12-HW-1) | `tests/e2e/themes.sh` runs 3 and 4 | h3 engine: --safe-mode flag... |
| r13-XT-6, r13-XW-1, r16-RA-4 | fixed (see round 5 for the theme settings folder) | `app::ext_paths_for`: only the real world (not test mode) or a sandbox (`LGUI_FIXTURE`) may use the real state.db; `--script`, `LCO_TEST_MODE` and the demo fallback get a scratch folder; `--fake` no host. Not done: "refuse `--script` without a fixture path" (run-hidden always sets the marker; a bare `--script` now simply uses scratch) | app.rs unit tests `demo_and_test_worlds_never_get_the_real_state_paths`, `the_env_paths_are_not_even_read_for_a_demo_world` | same |
| UC-9 | fixed | `LoadingGuard` clears LOADING on every exit; load errors are logged; the "could not reload" toast is rate-limited to one a minute | main.rs `loading_flag_is_cleared_by_the_guard_even_on_panic`, `reload_toast_is_rate_limited` | same |
| r12-HW-7 | fixed (live check needed; the first-frame flash is untested) | fullscreen on the configured output is requested before `show()`; tests prove only the final output, not that no frame lands on the default monitor | needs a real display: see notes | same |
| r17-TS-6 | fixed | install.sh assigns the lco-theme source after the build and fails when it is missing; install-test builds `-p lco-themes` and checks that it is installed, runs, and that a missing one fails the install | tests/install-test.sh (release run) | h3 engine: install.sh... |
| r12-II-5 | fixed | files of the old manifest that are unchanged and no longer shipped are removed; the manifest is written on every exit (incrementally) | tests/install-test.sh "stale shipped file removed" | same |
| SP-13, r12-II-6 | fixed | uninstall lists each kept folder (config, data, backups, state, cache) and what `--purge` deletes; `--purge` alone deletes nothing, `--purge --yes` does | tests/install-test.sh | same |
| r9-TC-8 | partial (see round 4) | the `LCO_TEST_*` hooks of `lco-theme` and the fake compile time exist in debug builds only. Limits and fixtures: see round 4 | none | h3 engine: no symlink following... |
| r4-TA-13 | partial | an API minor newer than the app is an error "needs an app with theme API X.Y". Not done: Rust never pushing a route outside `screens.implemented`; schema text | validate.rs (updated assertion) | h3 engine: api minor... |
| r9-TH-4 | fixed | `validator-unavailable` is its own code (not cached); built-in themes then validate in-process, user themes stay refused | hardening.rs `an_unstartable_validator_is_its_own_outcome_and_built_in_themes_still_load`; child.rs updated | h3 engine: validator rules... |
| r17-TS-8 | fixed | `VALIDATOR_RULES` is part of the cache hash | hardening.rs `the_cache_key_changes_with_the_validator_rules_version` | same |
| r9-TC-14 | fixed in round 4 | happy-path child test has a 30 s timeout. The old CLI tests were made hermetic in round 4 | child.rs | same |
| r16-TG-9 | fixed-doc | guide marks credits, media slots, sounds/ and preview.png as reserved | doc | h3 engine: install.sh... |
| r16-TG-4 | partial (see round 4) | guide states the override rule. The `dead-override` warning came in round 4 | doc | same |
| r16-TG-10 | partial | guide: ids, limits, versions, command reference, reserved items. Not done: parameters in screens, sizing and text rules, key and focus rules, packaging details | doc | same |
| r16-TG-7, r18-A1-4 | partial | generator reads the version from `api.slint`, shows function signatures only. Not done: the `versions` section generated from the file, wiring `--check` into `make check` (superseded in round 4: api-reference.md is regenerated and `--check` passes; `make check` runs `scripts/test-gen-theme-api-doc.py`, which tests the generator, not `--check`) | `python3 scripts/gen-theme-api-doc.py --check` | same |

## Round 2

| id | outcome | what changed | test | commit |
|---|---|---|---|---|
| r9-TH-1, r6-ST-21 | fixed | `focus_later` tries on the next loop turn, then polls every 5 ms until the instance of the newest `present` exists (generation counter set in the factory) | engine2.rs `a_key_reaches_the_theme_right_after_startup_and_after_a_swap_without_a_layer_change` (fails with a single zero-timer call) | h3 engine: focus retried... |
| r17-TS-5, p3-sec-6 | fixed | `focus_ok` = instance built, focus delivered to it, UI heartbeat ticking; no `lco-focus()` call as proof | engine2.rs `focus_ok_needs_...` | same |
| r6-ST-2, r9-TH-7 | partly fixed | record stays until a clean exit (`ThemeManager::clean_exit`) or 2 min of good run; a start killed earlier is counted. Not a `running=true` file: same attempts record | engine2.rs `a_clean_exit_clears_the_boot_record...` | same |
| p3-sec-3, X-WATCHDOG | partly fixed | `watchdog::Watchdog` thread aborts the app when the UI loop heartbeat (a 1 s timer tick, not a frame) is still for 30 s (real app only). Not done: large-mock layout pass, JPEG/WebP pixel check | watchdog.rs unit test | same |
| r9-TH-6 | fixed | factory failure is reported (zero timer) and the manager goes back to the previous theme, else base, else safe screen | engine2.rs `a_failing_factory_...`, `a_failing_start_...` | same |
| r9-TH-5 | fixed | `previous` keeps the oldest unconfirmed theme | engine2.rs `chained_switches_...` | same |
| r9-TH-2, r6-ST-3 | already partly done (round 1); chord path drops the theme | manager.rs test | |
| r17-TS-2 | fixed | string literals unescaped like Slint (`\u{..}`, `\\`, `\"`), nested block comments | analyze.rs scan_tests | h3 engine: Slint string unescape... |
| r9-TL-4 | fixed | IMPORT_ESCAPE from a screen probe stays an error | engine2_validate.rs | same |
| r9-TL-10 | fixed | api/min_app/requires checked for every theme in the chain, named with the parent | engine2_validate.rs | same |
| r9-TL-11 | fixed | a contract global declared in a theme is an error (callback signatures are not visible in the interpreter API) | engine2_validate.rs | same |
| r9-TL-9 | fixed | nested unknown keys are `unknown-key` info; `--strict` exits 3 on them | engine2_validate.rs (2 tests) | same |
| r9-TC-13, r10-AT-12, r3-RT-4, r3-RT-12, r15-CT-1 | fixed except reachability | `conformance::run`: all cases, B on every route and layer, arrows never move the page behind a layer, text floor (box height, `font-size` is not exposed), Slint log must be empty. `lco-theme conformance [--bundled]`; `make theme-check` runs it. Not done: "every interactive element reachable" | engine2_conformance.rs (7 fail-cases and base) | h3 engine: conformance driver... |
| r9-TC-7, r9-TC-15 | partly | FOCUS_FAILED cannot happen for a public function and a loop in a screen is found by the compiler (SCREEN_FAILED); fixtures assert FUNCTION_MISSING, SCREEN_FAILED, key-swallow, no-focus, small text. INSTANTIATE_FAILED is asserted through the host. One broken theme per spec 3.7 code not done | engine2_conformance.rs | same |
| r9-TC-12 | fixed | `headless::try_init` errors when a platform is already set; `init` panics; the backend log is captured | engine2_conformance.rs | same |
| r3-RT-11 | partly | `--bundled` requires own files for all 32 screens. Not done: base assets through `Lco.asset()` (themes area) | cli test | h3 engine: scaffold over base... |
| r16-TG-3 | fixed | scaffold over base wires FocusGen, Tk font, ContextBar, layers instantiated (filter and pause by `if`); guide has the root | engine2_conformance.rs scaffold test (failed on the old shape) | same |
| r16-TG-6, r16-TG-7, r18-A1-4 | fixed (page must be regenerated) | generator emits header, vocabulary, widgets, one-line bodies stripped; `scripts/test-gen-theme-api-doc.py` in `make check`, `--check` in `check-all` | the script | h3 engine: api reference generator... |
| r12-II-3 | fixed | `app::fatal_screen` when build fails (compiled safe screen with reason and folders); validator build id in the cache key; rules version 3 | hardening.rs `the_cache_key_changes_with_the_validator_build`; fatal screen needs a live check | h3 engine: fatal screen... |
| r13-XW-3 | partly | one toast for state.db recovered / read-only newer / host failed to start. Not done: Extensions page text when the host is off (hub) | app.rs unit test | same |
| r12-HW-10 | partly | no global `set_palette` at start; `adopt_palette_if_unset` carries the old preset to a theme once. Not done: Settings Colours row from the theme's palettes (hub) | engine2.rs | same |
| r3-UL-3 | fixed (live check), see docs/hardening/r2-engine.md | round 1 only named the renderer. About shows the renderer that really runs | main.rs `renderer_retry_tests`; the real GPU failure is a live check | h4 engine |
| r3-UL-4 | fixed | `tzset()` before `localtime_r` | main.rs `the_clock_follows_a_time_zone_change` (fails without it). The 30 s tick is hub | same |
| r9-TC-10 | fixed | `loader::compilations()` counts compiler creations per thread; the no-recompile tests read it | manager.rs | h3 engine: experimental features... |
| r9-TH-10 | fixed | env var emptied at start of the app and `lco-theme`; a ComponentContainer theme fails the same with and without it | engine2_validate.rs | same |
| r9-TH-11 | fixed-doc and warning | WebP/GIF/BMP warn (`image-format`); guide corrected; spec pin: see doc_notes | engine2_validate.rs | same |
| r9-TC-9 | fixed | selection asserted each swap, RSS growth bound 30 MB (measured 0), structurally different second theme | manager.rs | h3 engine: swap_100... |

## Round 3

| id | outcome | what changed | test | commit |
|---|---|---|---|---|
| r9-TH-3 | fixed | `ThemeManager::apply_async`: phase 1 (child validation, second analysis, compile, `into_send`) runs on a worker thread (`prepare`), phase 2 (definition, params, `present`) on the UI thread; `list_async` does the picker's status list the same way; `reload_async` for live reload; scrim fades during a switch; the hub uses all three. `apply`/`apply_dir`/`list` stay blocking for start-up and tests | engine3.rs `a_switch_does_not_block_the_ui_thread_and_fades_the_screen_meanwhile` (fails when phase 1 runs on the UI thread), `a_newer_switch_replaces...`, `an_unknown_theme_is_answered_on_a_later_turn...`, `the_picker_list_is_built_on_a_worker`; e2e-themes waits on the worker (`wait themes`) | 23bbcac |
| r3-RT-13 | partly fixed | compile on a worker with a 30 s limit (`set_switch_timeout`), a late result is dropped, refused as `validator-timeout`. Not done: `watch_paths` and `set_resource_loader` (both need the `internal` feature and `InternalToken` of Slint, no stability guarantee; the loader's asset scan already confines fonts; live reload still watches whole folders) | engine3.rs `a_switch_that_takes_too_long_is_given_up_and_the_theme_stays` | 23bbcac |
| r9-TL-7, r9-TH-9 | fixed | the entry file is read through `read_entry` (symlink_metadata, canonical path inside the chain) and the loader refuses a theme file that is itself a symlink (`import-escape`); round 1 had done the folder walks | engine3.rs `a_symlinked_entry_file_is_refused_not_compiled`, `a_symlinked_screen_is_refused_even_when_the_target_is_inside_the_folder` (both fail on the old code) | 0eda606 |
| r9-TL-8 | fixed (different way than suggested) | a shim `export * from <ancestor>` would make the ancestor import its own screens and lose the child's overrides. Instead the ancestor's text is still compiled at the child's path, its relative `@image-url` literals are rewritten to the ancestor folder (unless the child ships that file), and errors are named after the ancestor | engine3.rs `an_error_in_an_inherited_entry_file_names_the_ancestor_file` (fails on old), analyze.rs `an_inherited_entry_points_its_relative_images_at_the_ancestor` | 0eda606 |
| r9-TC-15 | fixed | `tests/spec37_codes.rs`: one broken theme per code of the spec 3.7 table with level and place; the code list is read from the spec, so a new row fails until a case exists. Exempt with reasons: `instantiate-failed`, `focus-failed`, `validator-timeout` (tested elsewhere or unreachable) | spec37_codes.rs (2 tests) | 89eb049 |
| r4-TA-1 | fixed for what the app acts on | `host.slint` `ConfirmScreen` and `ThemeHost::confirm`: drawn by the compiled host window, Cancel selected first, swallows all keys, re-takes focus every 200 ms. Extension consent, extension removal and saving a command-like extension setting (`is_command_like`) are asked there and answered only by keys the host window receives; `Dialog.respond` from a theme does nothing for them. `Forms.set-text` and `Themes.remove` are not handled by the hub at all (inert); they must use the same gate when they are | engine3.rs `confirm::*` (4), hub.rs `a_theme_cannot_answer_the_question_the_host_asks` (fails on the old code: a theme dialog was opened), `settings_that_name_a_command_are_found`; e2e-ext answers through host keys | 3dd17a2 |
| r9-TH-8 | fixed | `MockApp::touched()` records every (global, property) set; misc.rs `the_mock_sets_every_in_property_of_the_contract_except_a_listed_few` with an allow-list (Params.*, Themes.* palette items, owned by params::apply or the hub). Filled: library loading, subtitle, groups, group modes, facets (ranged too), filters, search query and results, stats, achievements sources, reader page, thumbnails, marks, input, system, text entry, picker, extensions consent, session primary. The hosting test caught two wrong types | misc.rs test, hosting.rs | 3871578, 1426f85 |
| r3-CD-4 | fixed | `Config::salvage`: a wrong value resets only that key; the note names the key and the reason, or the parse error for a file that is not TOML, plus the `.bad` name; the toast is sticky (`notify_sticky`) and the text is a row on Settings > System (About) | config.rs `one_wrong_value_keeps...`, `a_file_that_is_not_toml_says_why...`, hub.rs `a_sticky_notice_stays_until_it_is_dismissed_and_is_on_the_about_page` | efaa02a |
| r18-IE-3 | fixed | round 1 saved the choice and reset the record; round 3 adds the restart test | engine3.rs `a_deliberate_safe_screen_pick_survives_a_restart` (fails without `finish_ok`) | 7faff27 |
| p3-ui-5 | already-fixed (measured) | release compile of base is 61 to 71 ms (budget 150, cache threshold 500): no cache needed; the safe screen lists errors only | tests/install-test.sh asserts the release compile of base is under 500 ms | 5b4c2f8 |
| r13-XT-6 (rest) | fixed-doc | "refuse `--script` without a fixture path": not done on purpose. Without the sandbox marker `--script` gets a scratch folder and never the real state.db, which is the same safety without a new failure mode | app.rs tests from round 1 | |
| p3-sec-2, p3-ui-2 | already-fixed | at 3e41f80 | | |
| every other item of the list | fixed in round 1 or 2 | see the rows above | | |

## Round 3 notes

* Decisions: switch timeout 30 s; the scrim is shown for every switch (120 ms fade); `done` callbacks are never called inside the call that started the switch (the hub holds a borrow); a symlink theme file is an error, not followed; sticky toast for a set-aside settings file.
* `make e2e` was not flaky: it failed every time, also at 3e41f80 (round 4 found the cause, see below). Fixed in round 4.
* (Superseded.) `gen-theme-api-doc.py --check` failed in round 3 only because api-reference.md was not regenerated; it may fail again only when the themes area changes `api.slint`.
* Live checks for docs/final-round.md: the host confirmation box with a real pad (A, Left/Right) and a keyboard; scrim fade while switching on a real display; a theme that takes the focus back while the box is open.
* Files outside the area touched: crates/lco-ui/src/hub.rs and hub_ext.rs (async apply, list, reload, ask_host, sticky toast, About row, `themes_busy`), e2e.rs (`wait themes`, `expect layer hostconfirm`), tests/e2e/themes.sh and extensions.sh, crates/lco-core/src/config.rs (salvage).

## Not done in round 2

r3-CD-4 (config.rs is core), r9-TH-3 and r3-RT-13 (worker-thread validation and compile with timeout), r9-TH-8 (mock coverage), r4-TA-1 (host-drawn confirmation), r9-TL-8, p3-ui-5 (release compile time not measured; debug 459 ms), r9-TH-9/TL-7 symlinked theme.slint, r9-TC-15 per-code fixtures.

## Round 2 notes

* (Superseded: round 4 found the cause and `make e2e` passes.) `make e2e` FAILED in the library hidden/sort part: after `keys P`, `keys XX`, `type alpha` the search field stays empty (screenshot target/e2e/e2e-sort.png), so `expect first 900002` and later results checks fail. `make e2e` passed in other areas' logs (api2-e2e.log), so a change on this branch is the likely cause; not found. `make e2e-themes` passes.
* (Superseded: install-test runs in round 4.) `make install-test` (release build) was not run in round 2.
* Live checks: fatal screen (`LCO_BUILTIN_THEMES` pointing nowhere), renderer text in About, watchdog abort.

## Not done in this round

r12-II-3, r13-XW-3, r16-TG-3, r16-TG-6, r17-TS-2, r9-TC-13, r9-TC-7, r9-TC-9, r9-TH-1, r9-TH-3,
r9-TH-8, r12-HW-10, r3-CD-4, r3-UL-3, r3-UL-4, r9-TC-10, r9-TC-12, r9-TH-5, r9-TH-6, r9-TL-10,
r9-TL-11, r9-TL-4, r9-TL-8, r9-TL-9, r4-TA-1, p3-sec-3, p3-ui-5, r3-RT-4, r10-AT-12, r3-RT-11,
r3-RT-12, r3-RT-13, r6-ST-2, r6-ST-21, r9-TC-15, r9-TH-10, r9-TH-11, r15-CT-1, X-WATCHDOG.
p3-sec-2 and p3-ui-2 were already fixed by the earlier stage (nothing to do); p3-sec-6 is the
same as r17-TS-5.

## Notes

* Defaults chosen: archive entry cap 2000, manifest and settings file cap 256 KB, total image cap
  120 Mpx, `check` timeout 20 s, walk depth 16 and 5000 entries.
* The app's child validator passes `--quick` so it keeps the 5 s limit; the CLI default is every
  mock case (5000 games included), so `lco-theme check` is slower than before.
* Live checks needed (docs/final-round.md): fullscreen on the configured output with no 1280x720
  flash (r12-HW-7); `lutris-console --safe-mode` on the real desktop with a pad.
* Demo and test worlds without the sandbox marker write a scratch state folder under the system
  temp dir (`lco-test-state-<pid>`). (Round 4 removes it on exit; see the round 4 rows.)

## Round 4 (re-fix after independent verification)

| id | outcome | what changed | test | 
|---|---|---|---|
| r12-HW-7 | fixed | Slint creates the winit window when the event loop starts, not at `show()`, so a lookup of the output before or right after `show()` finds nothing (probe: `have []`). `app.rs` asks for plain fullscreen before `show()` (no flash) and `main::fullscreen_on_output` retries every 20 ms until the winit window exists, then moves it to the configured output; the log says `fullscreen on output "X"` or `output "X" not found (have [...])` | `tests/e2e/startup.sh` (`make e2e-startup`, 2 outputs: a named output is used and never reported not found; a wrong name is reported and the app still starts) |
| r16-TG-2 | fixed | `check_options()` split out of `check_one` | lco-theme.rs `check_runs_every_mock_case_by_default_and_only_the_normal_one_when_quick` (default must hold `Many(5000)`; fails with `vec![Normal]`). A fixture that fails only under a large case is not possible: a case fails only through `lco-focus()` errors, and none depends on the data |
| r9-TL-2 | fixed (test) | no code change | hardening.rs `an_image_param_refuses_absolute_dotdot_and_linked_paths_everywhere` (absolute, `..`, `a/../..` in default, variant, palette, user file; a symlink out of the folder is not loaded; control with a real file). Fails with the check disabled (run) |
| r12-II-5 (both rows) | fixed | install.sh keeps a `gone` list (removed or already gone); `write_manifest` skips them | install-test.sh: manifest no longer names the file, also after a second reinstall |
| r9-TC-5 | fixed | | hardening.rs `the_cli_packs_a_good_theme_and_the_package_installs_and_lists_ok` (CLI pack, CLI install into a fresh folder, `list` says ok) |
| r9-TC-1 | fixed (test) | | hardening.rs `pack_install_and_list_give_up_on_a_theme_that_hangs` (debug hook, `--timeout 1`: install and pack exit 1 with "did not finish in 1 s", no package written, no leftover folder). `list` is different from the finding text: it prints the row `TIMEOUT` and exits 0 on purpose; the test asserts that |
| r12-II-3 | fixed | the fatal screen is the SafeScreen with `fatal` set: one Quit row, A or B quit, fullscreen unless `--windowed`, the hint wraps; in test runs it closes by itself after 1.5 s | engine3.rs `the_fatal_screen_has_one_quit_row_and_a_and_b_quit`; startup.sh (`LCO_BUILTIN_THEMES=/nonexistent`: log lines `cannot start`, `fatal screen shown`, exit 1) |
| r6-ST-2, r9-TH-7 | fixed | `signals.rs`: SIGTERM and SIGHUP quit the event loop, so `clean_exit` runs; a second signal or 5 s later the default action is restored, so `kill` still works. The 120 s record rule stays (a crash in the first 2 minutes is still counted) | signals.rs ~~`a_hangup_reaches_the_callback_instead_of_killing_the_process`~~ (gone; now `two_signals_sent_together_are_one_request_a_later_one_kills`); startup.sh (`signal 15: quitting` in the log). The boot record itself is off in test mode, so "kill within 2 min leaves no record" is covered by the two parts, not end to end |
| r6-ST-2 (docs) | fixed-doc | spec 3.8 and the boot_guard.rs header describe the 120 s / clean-exit / signal rule and the watchdog | |
| p3-sec-3 | fixed | heartbeat 1 s (was 100 ms), limit 30 s unchanged; the watchdog is kept in `App` and dropped after the event loop (and no longer checks the counter once stopped) | watchdog.rs `a_dropped_watchdog_never_fires` (fails before the stop check after the sleep) |
| r13-XW-1 | partly fixed in round 4; fixed in round 5 | `Deps::ui_state_dir` (None unless a real run or a sandbox): the theme choice is neither read nor written outside; hub `save_theme_choice` and app.rs use it | existing e2e-themes (sandbox still saves); fake deps have None |
| r13-XT-6 | fixed | `remove_scratch()` deletes `lco-test-state-<pid>` and `lco-demo-covers-<pid>` after the shutdown | main.rs `the_scratch_folders_of_this_process_are_removed` |
| r16-TG-7, r18-A1-4, r16-TG-6 | fixed | api-reference.md regenerated | `gen-theme-api-doc.py --check` passes |
| e2e flake | fixed (cause found) | not flaky. After a key opens a page or layer, the focus call made at the route change ran before the new elements existed, so the next typed letters went to the old handler (`SearchBegin` for every letter instead of `TextEntryType`). The e2e driver now calls `ThemeHost::focus_now()` after its forced render, before the next key | `make e2e` passes (it failed every time before). Real-app note: the same order (focus call before the layer's elements exist) is possible on a slow frame; not seen on a real display, live check in final-round |
| partials | see below | | |
| r9-TH-2 | fixed | `ThemeManager::cancel_async()` (bump generation, stop poll, scrim off) in `enter_safe_mode`; `create_failed`'s safe-screen path goes through it; hub `refresh` clears a stale `busy` flag | engine3.rs `safe_mode_cancels_a_switch_that_is_still_running` (fails without) |
| r9-TH-3 | fixed | `apply_dir` uses `cancel_async()`, which also turns the scrim off | engine3.rs `a_blocking_apply_turns_the_scrim_of_a_running_switch_off` (fails without) |
| r4-TA-1 (queue) | fixed | `ask_host` refuses a second question while a box is open: toast "Answer the open question first", the refused one is answered no (so its state is cleaned up), the open box keeps its question | hub.rs `a_second_host_question_does_not_take_over_the_open_one` (fails without) |
| r4-TA-1 (docs) | fixed-doc | guide: keys go to the box; a theme that steals the focus can only make it harder to answer | |
| r9-TH-3 (hygiene) | fixed | the "Phase 1" doc comment is on `prepare`; `list_async` doc says it falls back to a blocking list | |
| r16-TG-4 | fixed | new warning `dead-override`: a .slint file of the theme with the same path as an ancestor's file that no file of the theme imports (an inherited entry file counts as importing); guide line 13 corrected | hardening.rs `a_child_file_that_nothing_imports_is_a_dead_override` (also fails without the inherited-entry part); spec37_codes.rs case and spec row |
| r9-TC-8 | fixed (limits) / not-done (bomb) | the validator child runs under `RLIMIT_AS` 2 GiB and `RLIMIT_CPU` 30 s (`ChildValidator::memory_limit`, `cpu_limit_s`). Hostile fixtures: binding loop and 3000-level nesting are refused. A repeater bomb (`for i in 1000000000`) passes validation: repeaters are built when the window lays out, which validation never does. Not done: a layout pass in validation (changes the cost of every check; later) | child.rs `the_child_runs_under_a_memory_limit` (default set, tiny limit gives `validator-crashed`), `a_binding_loop_and_deep_nesting_are_refused_not_hung`; child.rs unit `the_limits_are_applied_to_the_child_process` |
| r9-TC-14 | fixed | the old CLI tests in child.rs clear the theme-path and hook variables | child.rs |

Partial rows of round 1, closed:

* r9-TL-13 (per-table counts): not-done (reason: the 256 KB cap bounds the work; a 4181-param manifest checks in about 2 s).
* r9-TL-1 (string templates in asset paths): a template in an `@image-url` is now an error, and a template that holds strings no longer hides later references (round 2, r22-VL-3). Routes still unscanned: non-`.slint`, non-`.svg` files and `@lco/` imports.
* r12-HW-1 (chord e2e): done in round 2 without uinput: the pad chord and `--safe-mode` by `tests/e2e/themes.sh` runs 3 and 4, the keyboard chord by `tests/e2e/focus.sh` as real key events through libei in a nested KWin (r2-tests.md).
* r4-TA-13 (route outside `implemented`, schema text): not-done (reason: hub and api area, not the engine).
* r16-TG-10 (guide: parameters in screens, sizing and text rules, key and focus rules, packaging): not-done (reason: needs the themes area's decisions on sizing and text rules; the conformance floor is in the guide's command reference).
* r17-TS-4, r18-IE-3 (rendered-frame count, restart test): the rendered-frame count is in round 2 (`ThemeHost::frames_since_build`); the restart test is `a_deliberate_safe_screen_pick_survives_a_restart`.

Live checks left (docs/final-round.md): the fatal screen on a real display, fullscreen on DP-2 with a real compositor, SIGTERM during a real logout.


## Round 5 (second independent verification)

| id | outcome | what changed | test |
|---|---|---|---|
| r13-XW-1 | fixed | round 4 gated only `ui.toml`. `app::build` now sets `ThemeRoots::config_dir` through `theme_config_dir(.., persist)`: the env config folder is used only when `Deps::ui_state_dir` is set (a real run or a sandbox), else `None`, so `--fake`, `--script`, `LCO_TEST_MODE` and the demo fallback no longer create `themes/base.toml` through `adopt_palette_if_unset` or a settings change. The round 4 row above was wrong to say fixed. | engine2.rs `without_a_settings_folder_adopting_a_palette_writes_nothing` (control: with a folder the file is written; without, nothing exists); app.rs `test_and_demo_worlds_get_no_theme_settings_folder`. The wiring in `build` itself is covered by these two and by `tests/e2e/startup.sh` (round 5b: a `--fake` run leaves the themes folder absent); no unsandboxed run was made |
| r12-HW-7-test | fixed | the app logs `window is on output "X"` 1.5 s after the fullscreen request, read from winit `current_monitor` (the surface's wl_output as the compositor reports it). startup.sh names the second output `Virtual-1` (the second output; the first is `Virtual-0`) and asserts that line. The sharper test found a real bug: round 4's request ran after the plain fullscreen from before `show()`, and KWin kept the window on `Virtual-0` (screenshot and log agreed). `go_fullscreen` now leaves fullscreen (`set_fullscreen(None)`) before asking for the named output; the window then lands on `Virtual-1` | tests/e2e/startup.sh (`make e2e-startup`) |
| e2e-focus-hidden-in-driver | fixed in the app | `ThemeHost::focus_later` now calls `lco-focus()` a second time `FOCUS_AGAIN_MS` (60 ms) after the first one landed, so a layer whose elements appear after the next render gets the focus without the e2e driver's `focus_now()` (kept as well). Not checked on a real display | engine2.rs `the_host_calls_lco_focus_again_after_a_render_not_only_once` (fails with the second call removed) |
| engine-md-stale-rows | fixed-doc | superseded round 1 to 3 rows and notes now say so | |

## Round 5b (re-fix after verification, refix-engine-3)

| id | result | what | test |
|---|---|---|---|
| r13-XW-1-wiring-untested | fixed | `tests/e2e/startup.sh` asserts a `--fake` run leaves `config/lutris-console/themes` absent. With the `roots.config_dir = theme_config_dir(...)` line in `app::build` deleted, the e2e fails ("a --fake run created ...themes"); with it, it passes | `tests/e2e/startup.sh` |
| r13-XW-1-demo-fallback | fixed | `persist` now comes from `app::persist_for(fake, real_world, test, sandboxed)`, the same rule as `ext_paths_for`: the demo fallback in a normal run no longer writes ui.toml or theme settings. The sandbox marker must be non-empty (as in `ext_paths_for`) | unit test `persist_follows_the_same_rule_as_the_ext_paths` |
| engine-md-stale-rows-left | fixed (doc) | duplicate "not removed on exit" line deleted; the r16-TG-7 row marked superseded by round 4 | none (doc) |

## Gate follow-up: theme page cursor with a late list

| id | state | change | test |
|---|---|---|---|
| r9-TH-3 (follow-up) | fixed | the theme list now comes from a worker, so the page can open on an empty list. `theme-picker.slint` puts the cursor on the active theme when the list arrives (`changed n`), unless the user already moved it (`moved`). A key press (Up, Down, Home, End) or a click counts as a move even when the list is still empty, so a press before the list arrives keeps the cursor on row 0 | theme_fix_tests.rs `a_theme_list_that_arrives_after_the_page_opened_still_starts_on_the_active_theme` (fails without), `..._does_not_move_a_cursor_the_user_moved` |
