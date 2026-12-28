> Historical: describes the old Hub host and themes deleted 2026-12-19; copy in ~/Documents/Foyer-shelved-themes-reference

# Hardening record: area api

Round 1 (fix-api-1). Branch `h3-api`. Outcomes: fixed, fixed-doc, already-fixed, wrong,
deferred (phase N), not-done (reason). Commits are by subject; see `git log h3-api`.

| id | outcome | what changed | test | commit |
|---|---|---|---|---|
| r6-SF-02, r12-HW-4, r16-RA-12 | fixed | `TABS` is All, Favourites, Recent; the Wine/Steam/Native tabs and their filters are gone, the runner stays as the card badge; api.slint comment fixed | `no_library_tab_is_named_after_a_runner`, `the_library_tabs_filter_and_sorting_keeps_the_selection` | h3 api: no runner tabs |
| r4-TA-10, r10-AT-2, r18-A1-6 | fixed | mirror structs build `Default` through a macro with sentinels (progress, danger-index, selected, points, rarity, playtime-s, last-played-s = -1); `AchievementItem` points -1; api.slint says `raw` is empty for core fields | `sentinel_defaults_match_api_slint` (reads the -1 comments of api.slint) | same |
| r10-AD-5, r4-TA-11 | partly (unknown is -1; the number's source is PLAN phase 5 (Steam's local files); net-ok tri-state not done, see notes) | unknown playtime and never-played send -1; a Steam game with 0 h and no last start is unknown; mock has Steam unknown and real-0 games | `unknown_playtime_and_last_played_are_minus_one_not_zero` | same |
| UC-10 | fixed | every image job runs under `catch_unwind`, still sends `None` and decrements `pending` | `a_panicking_decoder_still_reports_none_and_the_worker_lives` | same |
| r10-AD-8 | fixed | `FsAssets` tries every candidate (all dirs, all extensions), logs a file that does not decode, falls through | `a_corrupt_user_file_falls_through_to_the_valid_theme_file` (fails with the old first-hit lookup, checked) | same |
| r10-AT-7 | fixed | `api_gallery` exits 2 unless `LCO_HIDDEN=1` or `WAYLAND_DISPLAY=lco-nested`; `nested-inner.sh` exports `LCO_HIDDEN=1` | run by `make golden` (works hidden); refusal checked by hand | same |
| r10-AT-14 | fixed-doc | hub_lite.rs module doc says it is not the real Hub and the widget tests cover widgets only | none (doc) | same |
| r3-RT-1, r6-ST-7, r4-TA-2 | fixed (code part) | `Dialog.respond` counts only while the dialog is the top layer, after a host-seen key or pointer press since it opened, and after `dialog_min_shown` (300 ms; zero in scripted runs and fakes); a theme cannot open a `dialog` layer; nothing opens over a dialog, osk or text entry (Guide included). Host presses: router sink, window observer for keyboard, mouse and touch, e2e driver | `a_theme_cannot_answer_a_dialog_by_itself`, `a_dialog_answer_before_the_minimum_time_is_ignored`, `a_dialog_answer_while_the_dialog_is_not_the_top_layer_is_ignored` (both fail with the gate off, checked) | h3 api: dialogs answer only after a host-seen key |
| r10-AN-1, r12-HW-6 | fixed | `Nav::close_all_layers` returns the closed ids; the Hub runs `layer_gone` for each (dialog, osk/text-entry, context-menu); a menu replaced by another is cleaned up; leaving the keep-or-revert dialog by any way reverts the theme; Guide cannot bury it | `every_way_out_of_a_layer_resets_its_model` | same |
| r10-AN-8 | fixed | with a context menu open, `invoke` uses the menu's pinned game and refuses a different key | `a_context_menu_action_hits_the_menus_game_not_the_theme_key` | same |
| r18-A1-7 | fixed | `invoke-on` refuses `game.*` ids for non-game kinds (toast) and kind game with an empty target | `invoke_on_refuses_game_actions_for_other_kinds_and_empty_targets` | same |
| r12-II-7, r12-TM-8 | fixed | `save_theme_choice` goes through `Deps::save_theme` (fake and test mode: no-op; real: ui.toml), a failed write toasts | `a_failed_theme_save_toasts_and_test_mode_writes_nothing` | same |
| r12-HW-9 | fixed | `last_device` follows key presses the host sees (`note_key`: pad via router, keyboard via the window observer); pad hot-plug no longer forces `pad` | none automatic (needs a real window, see doc_notes) | same |
| r18-IE-2, r6-ST-8 (hold B twice) | fixed | `Hooks::back_press` stores the nav state at the B press; the 1.5 s hold acts only if the state is unchanged | `holding_b_goes_back_once_not_twice`, `the_back_press_hook_runs_before_the_escape_tap` | h3 api: chords need a press |
| r18-IE-4 | fixed | a chord counts only if its buttons went down while the gate was open | `a_chord_held_while_the_gate_was_closed_does_not_count_until_pressed_again` (fails without `began`, checked) | same |
| r18-IE-7 | fixed | chord tests with a fake clock: either press order, early release, closed then open gate, hook calls | `chords_fire_after_their_hold_in_either_press_order_and_not_on_early_release` | same |
| r10-AT-15 | fixed | one guarded `api::testing::init_platform()` for all lco-ui tests | all tests | same |
| r10-AH-1, r10-AT-10, r10-AH-4 (part) | fixed (AH-4 partly) | list pushes patch only changed rows (`set_row_data`, remove, push); `same_value` compares deep, so structs holding lists compare equal; `ApiHost::list_writes` counts model writes | `an_unchanged_list_push_writes_no_rows_and_a_change_writes_only_that_row` | h3 api: list pushes |
| r12-VG-2, r10-AN-10 (part) | fixed (AN-10 partly); r18-IE-9 not on this branch, see V-API-11 | hints built from `GameFacts` (running, favourite, installed): Unfavourite, Resume, Play disabled when not installed; no Library Filter prompt. The base theme here still hides the Select hint (r18-IE-9 is fixed on h3-themes only) | `labels_follow_the_state_and_dead_keys_have_no_prompt` | h3 api: hints |
| r10-AD-14 | fixed | badge key `not-installed` | `core_badges` tests | h3 api: badge key |
| r12-HW-3 | fixed | `say()` arms the timer | `a_toast_made_outside_the_timer_gets_an_expiry_timer_and_expires` | h3 api: say() |
| r12-HW-2 (part) | fixed (part) | `pump` returns early when no event and no worker result came; selection workers and cover `patch_game` not changed | none for the early return (see notes) | same |
| US-5 | not-done | menu focus follows the index, not the entry: a theme-side problem (the base theme's `SidePanel` keeps `idx`); the host holds no menu focus. A fix needs an `Actions.main-focus` property or theme code | none | round 2 |
| r18-IE-9 | fixed on h3-themes (merged) | the Select hint in the base theme's hint bar comes from h3-themes, not from this area; see V-API-11 for the golden consequence | h3-themes tests | integration |
| UC-8, r8-CF-4 | fixed | stop dialog closes with an info toast when its game ended; a late `do_stop` toasts; a panic reads "Stop failed unexpectedly" | `a_stop_dialog_closes_when_its_game_ends_and_a_late_stop_says_so`, `a_panicking_stop_is_reported_as_unexpected_not_as_not_implemented` | h3 api: stop dialog |
| r18-A1-2 | fixed-doc | comments in hub.rs and api.slint no longer promise extension roots | none | h3 api: Nav.roots |
| p3-api-1, p3-api-2, p3-api-3, p3-api-4, p3-api-7, p3-ui-7 | already-fixed | triage says fixed; code checked at the cited places | existing tests | |
| p3-api-5 | partly built, rest deferred (phase 5) | the `panel` route and `Panels.page` are built (A1-1); root panels in `Nav.roots` and `Panels.activate` are not (see V-API-10; PLAN.md phase 10 is playtime, the old "phase 10" was wrong) | | |
| p3-api-6, p3-api-10 | deferred (phase 4) | badges on the wire, per-game extension pages | | |
| p3-api-8, p3-api-11, p3-api-9 | deferred (phase 5) | media roles, metadata invalidate, range facets | | |
| p3-api-16 | deferred (phase 6) | ConsentSpec stays unfilled | | |
| p3-api-12 | deferred (phase 12) | achievement fields | | |
| p3-api-13 | deferred (phase 10) | stats | | |
| p3-api-14 | deferred (phase 8) | browse picker contract | | |
| r10-AD-6 | deferred (phase 5: Steam achievements from Steam's local files) | Achievements global | | |
| r10-AN-6, r12-HW-11 | deferred (phase 4) | two-phase save, launch options row | | |

Round 2 (fix-api-2). Commits are in `git log h3-api` by subject, `h3 api: ...`.

| id | outcome | what changed | test | commit |
|---|---|---|---|---|
| r10-AD-2 | fixed | `FieldSet::put` ranks by source (`source_priority`: user override, extension, Lutris) and `put_from(f, rank, as_of)` keeps the newer value of the same rank and never lets a stale field replace a fresh one | `a_higher_ranked_source_wins_in_either_order`, `an_older_value_does_not_replace_a_newer_one_of_the_same_rank`, `a_stale_value_does_not_replace_a_fresh_one` (fail with the rank checks off, checked) | h3 api: field put honours source rank |
| r10-AN-2 | fixed | a typed secret stays in the row until `save()`, which hands it over once; a pending secret is dirty; revert goes back to the stored state | ~~`a_typed_secret_waits_for_save_and_revert_goes_back`~~, ~~`reverting_a_first_secret_goes_back_to_not_set`~~ (renamed; now `a_typed_secret_is_handed_over_once_and_never_kept` and `revert_and_reset_clear_row_errors`) | h3 api: secret rows keep the typed value |
| r10-AN-5 | fixed (keyboard cancel not touched) | `errors()` counts visible rows only; revert and reset clear row errors | `a_hidden_row_with_an_error_does_not_count_or_block_saving`, `revert_and_reset_clear_row_errors` (fail on the old code, checked) | same |
| r10-AN-16 | fixed (forms part) | the form test that promised hidden-row error counts is renamed and a real one added; the nav bound test is not touched | see AN-5 | same |
| r10-AN-12 | fixed | text entry moves and backspaces by grapheme cluster (`unicode-segmentation`, already in Cargo.lock); `max_length` counts in `LengthUnit` (chars, graphemes, bytes), default chars | `move_and_backspace_step_by_grapheme_cluster`, `max_length_counts_in_the_owners_unit` | h3 api: text entry steps by grapheme |
| r10-AN-13 | fixed | `FormState::commit_number`; the Hub uses it for number and slider rows (the old path ignored a typed number) | `a_typed_number_is_parsed_clamped_and_snapped` | same |
| r10-AN-11 | fixed | `NavState::new` allows only `REACHABLE_ROUTES` and `REACHABLE_LAYERS` (phase 3); the rest is `Unavailable` | `routes_and_layers_of_later_phases_are_refused_by_default` | h3 api: Nav refuses routes and layers |
| r10-AD-1, r10-AH-3 | fixed | late updates are generation-guarded per (game, `Data::Row` or `Data::Detail`); the first of two parallel fetches is no longer dropped | `a_row_and_a_detail_fetch_in_flight_land_in_either_order` | h3 api: late updates per data kind |
| r10-AH-7 | fixed (loop test not done, see AT-11) | each attach/detach bumps an epoch; handlers drop events of an older epoch; the queue is cleared on both | `events_of_an_old_instance_are_dropped_after_a_swap_or_detach` | h3 api: attach epoch |
| UC-6 | fixed | `save_now` runs `save_config` on a worker (`Bg::Saved`), one write at a time, a later change waits and is written with the latest values; `flush` (quit) still writes at once | `settings_are_written_on_a_worker_one_at_a_time` | h3 api: settings on a worker |
| ST-7 | fixed | `flush` waits up to 10 s (`QUIT_STOP_WAIT`) for stops still running | `quitting_waits_for_a_stop_that_is_still_running` | h3 api: quitting waits for a stop |
| r8-DU-2, r8-DU-3, r8-DU-6, r3-UL-2 | fixed | launch guard per game (`launching` map); after the timeout the toast says "still starting" and Play stays blocked (`slow`) for `LATE_START_GRACE` (3 min), then the entry is dropped; `input_since` is gone, the focus return relies on the activator's idle check | `launch_timeout_says_still_starting_and_blocks_a_second_play`, `a_second_launch_does_not_drop_the_guard_of_the_first`, `a_launch_that_never_appears_is_forgotten_after_the_grace`, `the_focus_return_does_not_depend_on_keys_pressed_in_the_console` | h3 api: per-game launch guard |
| r13-XW-9 | fixed | `game.stopped` goes out for every tracked game that ends; start is the launch time or the first time the tracker saw it; exit is `stopped` after a successful stop from the console, else `unknown`. Persisting sessions stays phase 10 | `game_stopped_goes_out_for_games_we_did_not_start_with_real_times_and_exit` | h3 api: game.stopped for every tracked game |
| r10-AN-7 | fixed (registry part) | `Registered.confirm`, `needs_confirm(id)`; danger implies confirm; core: game.stop, app.exit, power.* | `danger_implies_confirm_and_the_core_confirm_list_is_fixed`, `every_action_that_needs_a_confirmation_opens_a_dialog_with_cancel_as_default` | h3 api: confirm metadata |
| r10-AN-9 | fixed | `Registered.parent`, `set_parent`, `resolve_sub`; `Actions.open-sub` opens a `submenu` layer with the children (`menu-depth` 2) | `a_sub_list_resolves_under_its_parent_and_not_in_the_top_list`, `open_sub_shows_the_children_of_an_action_one_level_deep` | h3 api: Actions.open-sub |
| r12-VG-4 | already-fixed (test added) | the selection and its list index already follow a sort change (`rebuild`); the test was missing. The golden assertion is r18-RG-5 | `cycling_the_sort_reorders_the_list_and_keeps_the_selected_game` | h3 api: test that a sort change keeps the selection |

Not done in round 2 (see the return value for notes): r5-ES-6, r16-TG-1, p3-ui-3, p3-ui-4,
r10-AD-7, r10-AT-5, r10-AT-1, r10-AT-3, r10-AT-4, r10-AT-6, r10-AT-9, r10-AT-11, r10-AH-9,
r10-AD-11, r10-AD-12, r10-AD-13, r10-AD-3, r10-AN-15, US-5, r12-HW-5, r18-A1-1, UC-7,
r6-ST-8 (rest), and the open parts of r4-TA-2 and r3-RT-1.

Round 3 (fix-api-3). Commits are in `git log h3-api` by subject, `h3 api: ...`.

| id | outcome | what changed | test | commit |
|---|---|---|---|---|
| r10-AH-9 | fixed (spec text in doc_notes) | `Kind` holds the element type (`List(&Kind)`) and the struct name (`Struct(&str)`); `mirrors_match_api_slint` compares them | `mirrors_match_api_slint` fails when a struct field `[image]` becomes `[string]` (checked) | h3 api: contract tests read list types... |
| r10-AT-1 | fixed | the element type of every list is compared; `every_scalar_and_list_reads_back...` pushes rows into every list (40+ lists) | same two tests | same |
| r10-AT-3 | fixed | sentinel value per scalar (about 90) and a distinct row count per list, read back with `get_global_property` | `every_scalar_and_list_reads_back_what_its_source_field_held` fails when `Lco.screen-w` is filled from `screen_h` (checked) | same |
| r10-AT-4 | fixed | `events!` also emits `SIGNATURES` (Slint type names); the test parses the callbacks of api.slint and compares arity and types; the callback test sends distinct arguments per position and checks the whole decoded event | `callback_arity_and_types_match_api_slint` (fails on swapped `set-num` arguments, checked), `every_callback_reaches_the_app_as_its_full_event` | same |
| r10-AT-11 | fixed | 100 swaps between `_golden-api1` and `_test-widgets`, the previous instance kept alive and called every time | `a_hundred_swaps_keep_one_live_instance_and_ignore_the_old_one` fails without the epoch check (checked) | same |
| r10-AD-7, r10-AT-5 | fixed | `mock::media_builder`: tall, square and wide covers, a hero-only game, a 1x1 placeholder, logos, icons; `NoArt` strips all of it; `Rtl` sets `lco.rtl`; not-installed, updating and hidden games in `Normal` | `normal_has_real_art_and_no_art_strips_it`, `the_cases_differ_where_the_spec_needs_them_to` (fail with NoArt = Normal, checked) | h3 api: real mock art... |
| r10-AD-11 | fixed | `Game::new` has the generated tile; `Game::apply_media` takes the row's art flags from the media set; `tile-generated` on `Game` and `MediaSet` (api.slint, additive) | `game_new_has_the_generated_tile_and_apply_media_replaces_it` | same |
| r10-AD-12 | fixed (spec text in doc_notes) | `MIN_SIDE` 16 (smaller art is not art), `MAX_SIDE` 2048 (downscale, box filter), `blurred()` makes the hero blur from the hero else the cover (48 px, two box passes), `has-hero-blur` flag (api.slint, additive) | `a_placeholder_smaller_than_the_minimum_is_not_art`, `huge_art_is_scaled_down_keeping_its_aspect`, `a_hero_gets_a_small_blurred_copy_and_a_given_one_is_kept` | same |
| r10-AT-9 | fixed | the 5000-game test counts list rows written (`list_writes`) for 21 key presses and checks the model keeps its 5000 rows; no wall time | `five_thousand_games_are_pushed_once_and_a_key_press_rewrites_no_list_rows` | same |
| UC-7 | fixed (hub part; see notes) | `set_library` does nothing but take the stamp when the games are equal; otherwise it keeps covers, heroes and `requested` of ids whose key did not change; the row diff stays in `ApiHost` (unchanged rows notify nothing) | `a_reload_with_nothing_new_rebuilds_nothing_and_keeps_the_art_requests` (fails with the equality check off, checked) | h3 api: a reload keeps art... |
| r12-HW-5 | fixed | ids whose key changed lose cover, hero, request and selection; `Bg::Image` carries the key and is dropped when the id now belongs to another key | `a_reload_that_reuses_an_id_for_another_game_drops_its_art_selection_and_late_images` (fails without either guard, checked) | same |
| r10-AN-15 | fixed | `NavState::remember_key` / `resolve` keep the game key per (screen, view); `rebuild` resolves it into the index memory (so `Nav.recall` for the theme agrees), clamped to the list | `a_remembered_game_is_found_again_where_it_moved_and_a_missing_one_clamps`, `the_remembered_place_is_a_game_that_follows_a_sort_and_clamps_when_the_list_shrinks` (checked) | h3 api: Nav remembers the game key... |
| p3-ui-4 | fixed (RSS and real GPU not measured) | `set_games` and `set_sections` skip the whole push when the rows equal the last push (mirror structs derive `PartialEq`); `make perf-nav` runs the 60-step script with a budget in work done | `perf_nav_script_of_60_steps_stays_inside_its_budget`: 60 steps on 1500 games took 2.2 s with the skip off and 61 ms with it on (debug build, checked); 360 list pushes skipped | h3 api: unchanged game lists... |
| p3-ui-3 | fixed (golden changes, see goldens_changed) | the Hub hides the compiled host toast when a refused theme is reported through the theme's own toast (`dismiss_host_toast`); the picker's `error (N)` is the error count (`problems` is errors for a refused theme, warnings for one that warns) | `list_reports_status_and_duplicates` (problems equals the errors of the refusal; the toast is shown, then dismissed; the old count fails it, checked) | h3 api: one toast for a refused theme... |
| r18-A1-1 | fixed | route `panel` (params `<ext>/<panel>`): `ext_load_panel` asks `panels.get` for the selected game off the UI thread; `ExtBg::Panel` fills `Panels.page`, drops answers for another panel or after leaving, shows an error as one text row | `the_panel_route_fills_panels_page_from_the_extension_answer` (fails without the route/params guard, checked) | h3 api: the panel route fills... |
| r5-ES-6 | fixed (host part; see notes) | extension dialogs get title `<ext>: ...` and a first body line `From <ext>`; extension toasts are prefixed; `compose_confirm` makes the host-owned question for an action (always for `command`, as a danger) | `extension_dialogs_and_toasts_say_who_is_speaking_and_commands_are_always_asked` (checked both guards) | h3 api: extension dialogs... |
| r6-ST-8 | fixed (key table in doc_notes) | a theme may open only `main-menu`, `context-menu` and `power`; nothing opens over a modal layer (`dialog`, `osk`, `text-entry`, `picker`, `add-to-category`); hold-B already fires only when the tap changed nothing (round 2 test) | `a_theme_opens_only_menus_and_nothing_opens_over_a_modal_layer` (checked) | h3 api: layer policy... |
| r16-TG-1 | fixed (draw e2e is a live check) | `ThemeManager::set_assets_hook` announces the theme id and chain folders before every show, reload and revert; the app builds `assets_for` (user-assets/<id>, chain `assets/`, chain `icons/`, built-in `lco/icons`) and sets it; `lco-theme dev` resolves from the edited folders | `assets_for_a_theme_chain_read_user_art_then_the_theme_then_its_parent` (lco-ui), `the_assets_hook_names_the_chain_on_every_show_and_revert_and_the_mock_reads_it` (lco-themes) | h3 api: Lco.asset and Lco.icon... |
| r10-AD-13 | fixed | `Field::number` takes a kind; `Field.as-of-s` (api.slint, additive, -1 unknown); `stamp_ages` writes "<label>, <age>" into `provenance` on every detail build, from the clock of that push | `a_number_keeps_its_kind_and_unknown_rules`, `ages_are_formatted_at_push_time_from_the_clock_and_as_of` | h3 api: number() takes a kind... |
| r10-AD-3 | fixed | `Field::duration`, `size`, `date` (UTC), `tier`, `controller`, `edition`, `modes` with their unknown rules; the module doc says `text`, `number` and `progress_bar` are primitives | `typed_constructors_never_make_up_a_value` | h3 api: typed field constructors... |

Open after round 3: r4-TA-2 (per-callback statement and the "theme answering immediately" case), r3-RT-1 (the consent text, docs area).

Round 3 notes:

- Notes on the mock: `Normal` now has hidden games (they stay out of `Library.games` and count in `hidden-count`), so `Library.games` has fewer than `n` rows. Widget tests read the row count from the model.
- api.slint got four additive fields: `MediaSet.has-hero-blur`, `MediaSet.tile-generated`, `Game.tile-generated`, `Field.as-of-s`. Mirrors and the contract test follow. The `problems` doc text of `ThemeInfo` changed. API minor not bumped (1.1 is not released); the integrator regenerates `docs/themes/api-reference.md`.
- UC-7: the stamp part is core: `apply_flag` builds `Library::from_games` (no stamp), so the next watcher tick reloads. That reload is now cheap (the games are equal, nothing is rebuilt), but the reload itself still happens. A `Library::with_games` that keeps the stamp (lco-core) would remove it.
- UC-7: the lists are not rebuilt "by id order"; a changed library rebuilds all rows in Rust and the host patches only the rows that differ. Skipping the Rust-side build for unchanged lists needs a per-list revision counter; not done.
- r5-ES-6: `order` cannot put an extension entry before a core one: the Hub appends the extension group after the core list. Secret prompts: the app has no `UiBridge`, so `host.ui.prompt` is cancelled and no prompt reaches a theme today; the ban belongs in lco-ext when the bridge is written. The toast and dialog fields have no separate `source` member; the name is in the text so a theme cannot leave it out.
- r5-ES-6: extension entries in the main, power and pause menus are still appended to the core lists in the extension group; marking them visually is the theme's job.
- p3-ui-4: the RSS growth (225 to 359 MB) was not measured or reduced; it needs a release build in the nested KWin (`tests/perf/measure.sh`). The 60-step script as a hidden-run perf target also stays for the live round.
- r16-TG-1: no built-in icon set exists yet (`themes/lco/icons` is absent), so `Lco.icon` still returns the placeholder for names no theme provides. The dev mock shares one folder list for assets and icons.
- Live checks for docs/final-round.md: (1) put a PNG in `~/.local/share/lutris-console/user-assets/base/bg.png` and call `Lco.asset("bg")` in a theme under `lco-theme dev` and in the app; (2) apply a broken theme from the picker and look at the bottom bar (one toast only); (3) hide a game, return to Library on that screen, check the cursor; (4) an extension panel page via `Nav.go("panel", "<ext>/<panel>")` with a real extension.

## Notes

- Round 2: `NavState::new` now refuses later-phase routes and layers. A test that needs one calls
  `set_available(None)` / `set_available_layers(None)`.
- Round 2: US-5 is a theme-side problem (the base theme's `SidePanel` keeps `idx`); the host holds
  no menu focus. A fix needs either a `Actions.main-focus` property or theme code, so it was left.
- Round 2 live check: Play twice on a slow Proton game (past 20 s) must show "still starting"
  and start one process; quit the console with a stop running.

- Dialog gate: the minimum on-screen time is 300 ms (`hub::DIALOG_MIN_SHOWN`). Scripted runs
  (`--script`) set it to zero but still need a host-seen key. The e2e driver counts as the host.
- A host press is any key (router, window observer) or mouse/touch press. A gamepad press
  reaches the Hub through the router sink, so it counts too.
- Leaving the keep-or-revert dialog by B or by a route change now means revert, not "keep without
  asking" (the old code dropped the question and never reverted).
- `Default` of `Game` has `playtime-s` and `last-played-s` -1. No theme reads them yet.
- r4-TA-11 net-ok tri-state string was not done: `System.net-ok` stays a bool until the
  network probe exists.
- r12-HW-2: the early return is only the first half; selection still starts a dynamic-actions
  worker per move and `refresh` is not coalesced per batch.
- Live checks needed: keyboard Escape and Enter on a real dialog with the mouse and the
  keyboard (the window observer is not exercised hidden except through e2e keys); `last_device`
  switching between pad and keyboard glyphs.
- Known flaky, outside this area: `lco-ext` tests `game_stopped_is_reliable_across_a_crash...`
  and `crash_loop_follows_the_backoff_schedule...` fail under load (3 s waits) when the whole
  workspace runs in parallel; they pass alone.

## Round 4

| id | outcome | what changed | test | commit |
|---|---|---|---|---|
| r10-AT-6 | fixed (ring arc not readable) | `widget_tests.rs` reads the drawn elements with `i_slint_backend_testing::ElementHandle`: visible `Text` labels, type names and sizes. Unknown field = one em dash and no skeleton; loading = label and one skeleton, no dash; a real `0` stays `0`; stale/edited marks; `hide-unknown` removes the row; the game page of the mock draws every field by its state; `CoverArt` without pixels draws a full-size fallback and with pixels a picture; every tile (normal and no-art mock) has a filled cover and any title is a real game name; RTL names are drawn byte for byte and `Lco.rtl` is true only in the RTL case; the secret keyboard box draws bullets only. Tests that promised more than they assert were renamed (`every_widget_compiles_and_instantiates...`, `the_hint_list_has_entries_and_a_menu_layer_shrinks...`, `rtl_long_name_no_art_hidden_and_unknown_cases_take_keys_...`, `a_late_game_update_reaches_the_theme_model_row`) | `field_rows_draw_unknown_as_a_dash_loading_as_a_skeleton_and_value_as_its_text`, `hide_unknown_removes_the_unknown_row_from_what_is_drawn`, `the_game_page_draws_each_field_the_way_its_state_says`, `cover_art_without_pixels_draws_a_full_fallback_and_with_pixels_a_picture`, `every_tile_draws_art_or_a_fallback_and_its_name_never_an_empty_tile`, `right_to_left_names_are_drawn_unchanged_and_the_theme_is_told_rtl`, `the_busy_toast_ring_draws_with_no_percent_text`. Checked by changing the widget: unknown drawn as "0", loading without skeleton, cover fallback hidden, `Lco.rtl` forced false, Marquee text changed: each fails the tests named | h3 api: widget tests assert what is drawn |
| r4-TA-2, UC-7 (rest), p3-ui-4 (rest), r5-ES-6 (rest), r3-RT-1 | not-done (time) | unchanged from round 3 | | |

Round 4 notes:

- The widgets do not mirror for `Lco.rtl`: no widget reads it, mirroring is up to the theme. The RTL test therefore asserts what is true today (names pass through unchanged, the flag reaches the theme), not a mirrored layout.
- A `ProgressRing` of -1 is a `Path` whose commands `ElementHandle` cannot read; only the ring's size and the absence of a percent text are asserted. The arc itself stays with the gallery golden.
- `ElementQuery` can report one element more than once: the helpers key equal boxes as one (`dedup`).
- The mutation helper `mut.sh` now touches the restored file: a restored file kept an old mtime and cargo reused the mutated build.

## Round 5 (refix-api-1): problems found by the verifiers

| id | outcome | what changed | test | commit |
|---|---|---|---|---|
| V-API-1 | fixed | `Hub::ask` refuses a new question while one is on screen (toast "Answer the question on screen first"); a theme that cannot be asked about is reverted at once. `game.play`, `game.stop` and the nav actions close the layers first, so the keep question reverts there, as before | `a_question_on_screen_is_never_replaced_by_another` (invoke of power and exit while the keep question is up: pending, dialog and countdown stay, it reverts on the tick), `a_theme_that_cannot_ask_its_question_is_reverted`; both fail with the guard off (checked) | h3 api: refix |
| V-API-2 | fixed (the real keyboard already dropped the unit on open, so the end-to-end flow worked; the two functions were wrong alone) | `text_target` of a number row gives the bare number; `commit_number` accepts the display text with its unit ("1.5x", "1.5 x") | `a_number_row_takes_back_what_the_keyboard_was_given` (prefill, Done unchanged, unit text, round trip through `TextEntry`), fails with either hunk reverted (checked) | same |
| V-API-3 | fixed | the three missing Hub tests: a Steam game's `GameRef` has `steam_appid`, `steam` and `lutris_id`; extension entries of the groups main, power, pause reach `Actions.*` and `ext_invoke` finds them in their group; a Steam-only (`has_id`) entry shows for the Steam game and not for another; a theme's `[nav] roots` reach `Nav.roots` and an unreachable route is dropped | `game_ref_of_a_steam_game_carries_the_store_id_and_the_lutris_id`, `extension_actions_reach_the_menus_and_a_steam_game_matches_a_steam_id_source`, `a_themes_declared_roots_reach_nav_roots_and_unreachable_ones_are_dropped`; each fails when its code is removed (the ids empty, the group loop cut to `category`, the route filter off: checked) | same |
| V-API-4 | fixed | a Hub test with a real `ThemeManager` and a broken user theme: the Hub's refusal path hides the compiled toast | `a_refused_theme_shows_one_toast_the_hub_hides_the_compiled_one`, fails without `dismiss_host_toast()` (checked) | same |
| V-API-5 | fixed | the test now calls `flush()` with a blocked stop that ends while it waits | `quitting_waits_for_a_running_stop_through_flush`, fails without the wait in `flush` (checked) | same |
| V-API-6 | fixed | the test stops the timer first, so only `say()` can arm it | `a_toast_made_outside_the_timer_gets_an_expiry_timer_and_expires`, fails without `schedule()` in `say()` (checked) | same |
| V-API-7 | fixed | the window observer ignores auto-repeat (`hub::counts_as_host_press`); the unreachable "another layer" assertion text is gone; a new test sets a pending question whose layer is not on top | `a_held_key_repeating_is_not_a_press`, `a_dialog_answer_while_the_dialog_is_not_the_top_layer_is_ignored` (fails with the top-layer check off, checked). The real window observer is not run hidden: live check, hold Enter on a power dialog | same |
| V-API-8 | fixed | a Steam-runner launch keeps a guard for `STEAM_GUARD` (20 s); a second Play is ignored, the guard ends by itself, Escape on the splash drops it | `two_plays_on_a_steam_game_launch_once_until_the_guard_ends`, fails without the guard entry (checked) | same |
| V-API-9 | doc only; the checker warning is open (owner: themes area, lco-themes; nothing there warns about `[nav]` roots the app cannot reach) | phase3-spec.md and api-reference.md no longer promise extension roots (api-reference regenerated) | none (doc) | same |
| V-API-10 | fixed-doc | p3-api-5: the route `panel` and `Panels.page` are built (A1-1). Not built: root panels in `Nav.roots`, `Panels.activate` to `actions.invoke` (`PanelsActivate` is parsed and not handled). Phase 5 builds them, with the first extension that ships a page. PLAN.md phase 10 is playtime and statistics, so the old "phase 10" was wrong | none (doc) | same |
| V-API-11 | r18-IE-9 fixed on branch h3-themes only, not on h3-api: base `parts.slint` here still hides the select hint, so the committed hint-bar goldens show no Select (Details). Needs the integrator: after merging h3-api and h3-themes, regenerate the hint-bar goldens (`make golden golden-real`). r10-AN-5 fixed (a refused entry's error is cleared however the keyboard closes: TextEntry cancel, B, hold-B, route change); r10-AD-5 / r4-TA-11 not done (see below) | `FormState::clear_error`, called on `TextEntryCancel` and in `layer_gone` for an osk / text-entry layer with a `form:` owner | `a_number_row_commits_unedited_and_a_cancelled_entry_clears_its_error` (cancel, `back()` and `panic_back()` cases), fails without the `layer_gone` call (checked) | same |
| V-API-12 | fixed | `flush()` waits (5 s) for a settings write in flight, also when nothing else is pending, then writes a pending change; if the write is still running after the wait it logs and does not start a second one on the same temp file | `quitting_never_writes_settings_while_a_worker_write_is_running` (no overlap, the newest value saved), `quitting_waits_for_a_write_in_flight_even_with_nothing_else_pending`; both fail without the wait (checked); `quitting_does_not_start_a_second_write_when_the_first_outlasts_the_wait` (`Hub.quit_save_wait` shrunk to 100 ms, write blocked past it, no second `save_config` call), fails without the post-wait return (checked) | same |
| V-API-13 | fixed-doc | remaining parts named below | none (doc) | same |
| r8-DU-2 | fixed | `Session.cancel-launch` also clears `slow`, drops the key from `started` and `session_start` (not for a game that already runs) and clears the Steam guard | `cancelling_a_launch_after_the_timeout_lets_play_work_again`, fails without `slow.clear()` (checked) | same |
| NEW-row-blur-cost | fixed | `MediaBuilder::build_row` builds the row's tile and cover without the made blurred copy; `game_row` uses it. `build` is unchanged | `list_rows_make_no_blurred_copy_even_with_covers_for_every_game` (1500 covered games, counts `blurred()` calls with a test counter, no wall time), `a_row_set_has_the_tile_and_cover_but_no_made_blur_while_a_full_set_has_one`; the first fails with `build` back in `game_row` (checked) | same |
| r6-SF-02 | fixed | goldens updated: `library`, `library-favourites`, `library-sort-playtime`, `real/library` (tab bar All, Favourites, Recent) and `game-favourite` (hint bar: Unfavourite). Checked the diff images; `golden-real` now passes through all its cases | `make golden`, `make golden-real` | same |
| r22-CC-5 / r18-A1-4 (part) | fixed | `docs/themes/api-reference.md` regenerated (the title and version-rule text of r18-A1-4 are the themes area's); a test fails when it differs from `api.slint` | `the_api_reference_doc_is_the_one_made_from_api_slint` (fails with the old file, checked) | same |

**Extension settings apply at once (r27-NF-12).** The Hub applies each extension setting row the moment it changes (`hub_ext.rs`); there is no Save or Revert for them. `FormState`'s dirty, Save and Revert machinery serves theme-driven forms only. A typed secret is in the secret store at once and cannot be reverted. Re-check the rows for save failure and leaving a dirty form (r10-AN-6) when Properties becomes a two-phase form (phase 4).

Remaining parts after round 5 (each with a place):

- r4-TA-2: partly. The rule is written in `docs/api.md` ("What a theme can do on its own"); a per-callback table in `api.slint` is not. The theme still draws and answers the question, gated by the host. Host-drawn dialogs: phase 5.
- r3-RT-1: partly. The code gate is in. The consent text, host-drawn permission prompts and an author/signature notice per theme: phase 5 (the first extension prompts for a key). The "theme is trusted code" statement is now in `docs/api.md`.
- UC-7: partly. The stamp part needs `Library::with_games` in lco-core (core area); the per-list revision counter is phase 4 (library core).
- p3-ui-4: partly. RSS growth not measured (needs `tests/perf/measure.sh`, a live round).
- r5-ES-6: partly. `order` cannot place an extension entry before a core one; host-drawn secret prompts come with the `UiBridge` (phase 5).
- r10-AD-5 / r4-TA-11: not done. A source for the playtime number is phase 5 (Steam's local files; phase 10 only changes the rules that use it); the tri-state `System.net-ok` comes with the network probe (phase 4 or later, no phase owns it yet; PLAN.md has none).
- V-API-9 checker warning for roots the app cannot reach: open, owner is the themes area (lco-themes). Not done in this pass (another area); the integrator or the themes area adds it.
