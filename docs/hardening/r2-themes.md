> Historical: describes the old Hub host and themes deleted 2026-12-19; copy in ~/Documents/Foyer-shelved-themes-reference

# Hardening round 2: themes (fix round 1, branch h4-themes)

Tests are in `crates/lco-ui/src/api/theme_fix_tests.rs` unless named otherwise. The first agent of this
area was stopped and left no record; this table was rebuilt from its commits and re-checked.
"Proved" means the test was run against the old code or a reverted hunk and failed.

| id | outcome | what changed | test | commit |
|---|---|---|---|---|
| r26-WL-1 | already-fixed | FieldRow label column is `max(label-w, font*8)` | the_details_label_column_is_sane_at_720p_1080p_and_4k (passes) | before round 2 |
| r10-AN-3 | duplicate (r26-WL-6) | | | |
| r10-WS-2 | fixed | Skeleton, pulse ring and running dot stop their timers after a few cycles; ProgressBar width follows `st.motion` | the_skeleton_the_pulse_ring_and_the_running_dot_stop_their_timers_after_a_few_cycles, the_progress_bar_glides_with_motion_and_jumps_with_motion_zero | 9fee391 |
| r10-WS-9 | duplicate (r26-WL-3) | | | |
| r12-BT-7 | fixed | Variants row and Y in the theme picker; host handles `Themes.set-variant`; `has-params` false until phase 6 (the F2 params form is phase 6). Round 2c: the api.slint comments for `Theme.has-params` and `Themes.open-params` say "reserved until phase 6" and guide.md says it; Y finds the active variant anywhere in the list (new `NavMath.index-of-choice`, 16 entries, also used by the palette keys); the hub test runs the real handler. The Y prompt is not in the theme-picker hint bar (hints.rs is not a themes file; the key shows in the "Variant: x (Y)" row only). The spec 3.6 line is in doc_notes | y_on_the_theme_page_switches_to_the_next_variant_of_the_active_theme (eight variants, proved with the old chain), hub::tests::themes_set_variant_switches_the_active_themes_variant_and_the_mirror_follows (proved by emptying the handler) | a31eb1c, round 2c |
| r13-XW-4 | fixed | base dialog body scrolls above fixed buttons; consent lists permissions first (hub_ext.rs, ext-run file, minimal) | a_forty_line_body_scrolls_above_the_buttons_and_the_first_lines_stay_visible | 6ebe82e |
| r18-EU-6 | fixed | the panel page scrolls to the focused row. The sentence "panels are unreachable until phase 4" is not in this branch: it belongs in docs/api.md and the extension docs, which are the docs agent's files, so it is handed over in doc_notes and the docs-sync agent applies it | the_panel_page_scrolls_to_keep_the_focused_row_in_view_with_forty_rows | 4dec143 |
| r26-AG-1 | fixed-doc | api.slint tab strip comment: today All, Favourites, Recent; categories in phase 4 | the_description_is_reserved_the_sort_direction_is_read_only_and_the_comments_tell_the_truth | 94d80a6 |
| r26-BS-1 | fixed | Round 2d: the library `Glyph` itself accepts `lb+rb` (two plates, `PgUp/PgDn` keycap on a keyboard), so only a theme that draws `h.glyph` with its own code shows the raw value; guide.md says that is a known break of "additive only". Test a_glyph_given_the_shoulder_pair_draws_both_plates_side_by_side (proved with the old glyphs.slint). Library hints: A and B first, LB and RB one Tab hint, low priority dropped first. Round 2c: the `lb+rb` glyph value is documented in guide.md (new in 1.1; HintBar draws both glyphs, a theme that draws hints itself must split it) and the doc_notes ask for the same line in docs/api.md | at_16_9_the_open_and_back_prompts_survive_the_longest_sort_label_and_both_shoulders_are_drawn | a8f78ee |
| r26-BS-3 | fixed | GameGrid calls Nav.remember from `changed current` | the_ring_returns_to_the_game_or_the_tab_start_the_user_left | 68d2e62 |
| r26-TT-2 | fixed | base GameGrid snaps over more than one row (library widget rows HRow/VGrid already did: "library widget only"). Round 2c: the test now reads the strip's y (new `GameGrid.strip-y`), so it checks the animation, not only the flag | the_base_grid_glides_one_row_and_jumps_more_than_one, the_base_grid_rows_really_glide_one_row_and_really_jump_more_than_one (proved: without the `snapping ? 0ms` rule it fails) | 68d2e62 |
| r26-TT-6 | fixed | fixed dark ink on fixed faces (Glyph, RunnerBadge) | the_face_button_ink_and_the_runner_badge_ink_read_on_their_fixed_faces_in_both_styles | 9fee391 |
| r26-WL-2 | fixed | Space key in the OSK | space_on_a_keyboard_and_a_pad_presses_space | 9fee391 |
| r26-WL-3 | fixed | caret drawn whole inside the clip | the_caret_is_never_clipped_at_the_end_or_in_the_middle_of_long_text | 9fee391 |
| r26-WL-5 | fixed | ContextMenu list height from the panel minus padding and title | a_menu_of_thirty_entries_keeps_its_rows_inside_the_panel_in_pill_and_plain_modes | a8f78ee |
| r18-RG-1 | already-fixed | whole hints only (round 1); the gap rule is r26-RS-6 | | before round 2 |
| r26-AG-6 | partial | audit-assets: every file under assets/ and fonts/ (and any non-source file) must be named in the notice with its relative path; the library themes/lco must hold only .slint; `--assets-only` run over tests/e2e/themes in `make audit-assets`; NOTICE.md lists the files. The deny list stays empty: it needs hashes of real trademarked art, which this repo does not keep (docstring says so). `scripts/audit-deny-hashes.txt` is not created. Round 2c: the audit tests build their folders under `target/test-tmp` with a drop guard (not /tmp, and cleaned also when an assertion fails) | the_licence_audit_fails_on_a_stray_asset_a_non_slint_file_in_the_library_and_a_fixture_asset (proved with the old script) | f311736, round 2c |
| r26-RS-1 | fixed | menu panel sized from its rows (same fix as r26-WL-5) | same as r26-WL-5 | a8f78ee |
| r26-RS-2 | fixed | hints ordered by importance (same fix as r26-BS-1) | same as r26-BS-1 | a8f78ee |
| P1-UNRESOLVED-themes | see rows flaky-lco-ext, RV-API-2b below | | | |
| flaky-lco-ext | wrong (not themes) | the 3 s waits are in lco-ext tests; owner is the ext-run area | | |
| RV-API-2b | fixed | the theme checker warns `nav-root-unreachable` for a `[[nav.roots]]` route the app cannot open; hub.rs uses the same list (`NAV_REACHABLE_ROUTES`). New code is additive; spec 3.7 table row is in doc_notes | a_nav_root_the_app_cannot_reach_is_a_warning (lco-themes/tests/engine2_validate.rs) | 567efad |
| P1M-4 | fixed | FieldRow label lines up with the first line of a wrapped value; value height is measured. Round 2c: tolerance 0.1 of the text height (dropping the label's top offset moves it 0.33) | the_last_line_of_a_wrapped_value_is_inside_the_row_and_the_label_meets_the_first_line | 9fee391 |
| P1M-8 | fixed | Tile badges stack in a column that leaves 2.4 text heights free on the right, a long label elides, only as many as fit the height are drawn; Pill gets an accessible label and `max-w`. Round 2c: a second test with a very long label and four badges on a tile that fits two (proved: `max-w` removed and the `max-badges` height removed each fail it) | two_badges_on_a_tile_are_stacked_and_clear_of_the_star_at_720p_1080p_and_4k (proved with the old Tile) | 1c964a5 |
| r16-TG-8 | fixed-doc | same wording as r26-AG-1 | same | 94d80a6 |
| US-5 | fixed | side panel keeps the focused entry by id | the_menu_highlight_stays_on_library_when_playing_now_goes_away | 6936afa |
| r18-IE-9 | already-fixed | Select hidden on the game page; Extensions has its own hints (r10-AN-10 / r26-BS-5) | the_extensions_page_has_its_own_hints | 6936afa |
| r12-BT-8 | fixed | one-button and progress kinds done in the same commit. Round 2c: api.slint says `-1` means B does nothing; a one-button dialog that is not a progress dialog closes on B in the base theme (a third-party dialog with cancel index -1 can be dismissed); a two-button one without a cancel index does nothing | three_buttons_do_not_overlap_a_progress_dialog_draws_its_bar_and_b_needs_a_cancel_index | 6ebe82e |
| r10-AD-10 | fixed | `GameDetail.description` is documented reserved and always empty (the mock too); base details no longer draws it; the field `short_description` is the one home | the_description_is_reserved_the_sort_direction_is_read_only_and_the_comments_tell_the_truth | 94d80a6 |
| r10-AD-9 | duplicate (r26-TT-6) | | | |
| r10-AN-4 | duplicate (r26-WL-3) | | | |
| r10-WS-12 | fixed-doc | HRow comment: cheap but not free, with the measured numbers | five_thousand_games_push_and_navigate_quickly (existing) | e4631f9 |
| r10-WS-13 | duplicate (r26-TT-2) | | | |
| r10-WS-15 | duplicate (r26-WL-4, r26-TT-6); the old "fixed" row was wrong | | | |
| r10-WS-16 | fixed | inactive Marquee elides inside its box (new `text-w` out property); FieldRow label at three heights is the WL-1 test; the Home title is bounded by max-lines 2 and elide. Round 2c: a base-theme test with `Case::LongNames` (lco-ui, not the lco-themes conformance driver) checks the Home title is at most 34 u wide and two lines tall and that library and search names are never wider than a card. The conformance `LongNames` case still only instantiates: deferred. Thai and other narrow spaceless scripts are not detected by the width rule and have no test | a_long_name_in_a_marquee_is_elided_inside_its_box_until_it_is_active (proved), very_long_game_names_stay_inside_the_home_title_block_and_the_library_cards (proved by removing the Home title's `max-lines`) | e4631f9 |
| r10-WS-3 | duplicate (r26-WL-7) | | | |
| r10-WS-6 | already-fixed | 64 neighbours, tested | the_search_for_the_next_enabled_entry_passes_ten_and_more_disabled_ones | before round 2 |
| r12-BT-9 | fixed | side panel loops to n, scrolls, clips | the_side_panel_steps_over_four_disabled_entries_and_scrolls_to_the_last_one | 6936afa |
| r12-VG-1 | duplicate (r26-WL-5) | | | |
| r18-A1-8 | partial (round 2d: the themes.md row now says `in`) | `Library.sort-desc` is `in`; the 1.0 snapshot tests already existed; the 1.1 mock lists are NOT populated (not done) | the_description_is_reserved_the_sort_direction_is_read_only_and_the_comments_tell_the_truth | 94d80a6 |
| r18-RG-2 | duplicate (r26-BS-1) | | | |
| r26-AG-2 | fixed-doc | api.slint selection/zone paragraph: zone is read when Rust pushes hints; `Library.select` | same as r26-AG-1 | 94d80a6 |
| r26-AG-5 | fixed-doc | `1.1:` tag on min-text and the header version list names min-text, revision and before-cursor. Not generated from the golden partition | same | 94d80a6 |
| r26-BS-4 | fixed | Card: a name of full-width characters (average glyph over 0.85 text heights) is never a "long word" and wraps. Thai (narrow, no spaces) is not detected: untested, no font here | a_spaceless_cjk_name_wraps_over_lines_instead_of_being_forced_to_one_elided_line (proved) | f21e8fc |
| r26-BS-5 | fixed | extensions page scrolls, clamps `cur`, elides summary, own hints | twelve_extensions_scroll_the_cursor_stays_real_after_a_removal_and_states_read_as_words | 6936afa |
| r26-BS-7 | fixed | pages built while a layer is open leave it the keys; search B guarded. Round 2c: the `back` guard on the search grid is defensive: with the init and `changed fg` guards the grid never has the focus under a layer, so no test can reach it. Those two are pinned (the dialog test fails without the init guard; the search test now refocuses under the open keyboard and fails without the `changed fg` guard) | a_page_built_under_an_open_dialog_leaves_the_dialog_its_keys, b_on_the_search_page_with_the_keyboard_open_closes_the_keyboard_not_the_search | 4dec143 |
| r26-WL-10 | fixed | repeat presses stop at the edge. Round 2c: the router sent the pad's auto-repeat as a plain `KeyPressed`, so `repeat` was always false for a pad; it now sends `KeyPressRepeated` (router.rs, one `key_repeat` and a `repeat_tick`; the integrator may meet the h4-api edit of the same timer closure) | a_held_up_stops_at_the_first_row_and_a_fresh_press_leaves | 68d2e62 |
| r26-WL-11 | fixed | test theme grid follows the focus owner | the_test_theme_draws_the_ring_on_the_grid_only_while_the_grid_owns_the_focus | 68d2e62 |
| r26-WL-4 | fixed | Glyph/Keycap get `st`, source lint | every_glyph_and_keycap_instance_gets_the_style | 9fee391 |
| r26-WL-6 | fixed | arrows and forward Delete on a keyboard | on_a_keyboard_the_arrows_move_the_text_cursor_and_delete_goes_forward, left_then_typing_inserts_in_the_middle_and_delete_removes_the_next_character | 9fee391 |
| r26-WL-7 | fixed | the rule is now "a style is built with font >= min-text" (WStyle.font comment); a rendered test covers the base style at five heights and the test theme source. Bare `st.font` is not linted | the_styles_the_base_and_the_test_theme_build_keep_font_at_or_above_the_text_floor (proved with a 0.8 font) | f21e8fc |
| r26-WL-8 | fixed | PanelView `cur`, guarded activation | return_on_a_panel_whose_rows_were_replaced_activates_nothing_stale | 9fee391 |
| r26-WL-9 | fixed | value lines measured from a wrapped invisible Text | the_last_line_of_a_wrapped_value_is_inside_the_row_and_the_label_meets_the_first_line | 9fee391 |
| r27-CD-6 | fixed | Tile ring, bar and dot sized from the text | the_tile_ring_bar_and_dot_are_thin_at_720p_1080p_and_4k_with_the_base_style | 9fee391 |
| r4-TA-3 | duplicate (r26-AG-2, r26-BS-3) | | | |
| r4-TA-5 | fixed-doc | `Collection.kind` comment: "runner" is only for grouping and pickers | same as r26-AG-1 | 94d80a6 |
| r6-ST-22 | duplicate (r26-AG-1) | | | |
| UV-10 | duplicate (r18-RG-1, r26-BS-1) | | | |
| UV-4 | duplicate (r26-RS-4, r26-BS-4) | | | |
| r26-TT-13 | partial | themes.md no longer claims every test was mutated; the r10-AN-4 row names the real unit test (added). The r26-TT-3 row of themes.md was not corrected here (that file is round 1's record and belongs to the docs agent) | before_cursor_is_the_text_up_to_the_cursor_in_characters_and_bullets_for_a_secret (textentry.rs, proved) | f0799e6 |
| r26-RS-4 | fixed-doc (decision) | round 2d: kept on purpose and said so in guide.md ("A long word on a title card"). Breaking the word in the middle was the user-visible complaint of UV-4; showing more of it needs a font below the 1u floor, and the full name is on the Home title, the game page and the caption. Round 2c: with the real font the title "UNCHARTED(tm): Legacy of Thieves Collection" still shows `UNCHARTE...` on the shelf card of the re-baselined home-classic golden. That is the intended rule: a single word wider than the card is not broken in the middle but elided. The earlier "wraps on 5 lines" claim was wrong | the full-width-name wrap test (r26-BS-4) and the long-word test cover the rule | |
| r26-RS-5 | fixed | Select (View) symbol rectangles 0.42 x 0.34 of the size, offset more. Round 2c: the always-true assertion is replaced by a geometry check from new `view-mark-x1/y1/x2/y2` (both rectangles inside the plate, overlapping, spanning 0.6 of the size) | the_select_symbol_is_two_rectangles_that_fill_most_of_the_plate (compile-fails on the old code: no `view-mark-w`) | 8fd728a |
| r26-RS-6 | fixed | at least 24 px (or 1.2 u) between the last hint and the clock | the_hints_keep_a_gap_before_the_clock_even_with_a_wide_clock_text | a8f78ee |
| r26-TT-14 | partial | duplicate of r26-AG-6: the e2e fixtures are now audited (`--assets-only`); the deny list stays empty (a decision, see Notes) | | f311736 |
| r27-RI-10 | duplicate (r26-RS-2) | | | |
| r2a-tst-3 | fixed-doc | the overlap is the focus raise (40 px x k, larger than the 1 u row gap); intended, now said in docs/themes/guide.md section 5 | none (visual) | 5ea7ac3 |
| r2a-tst-5 | fixed | extension states read as words; extensions page has its own hints (page keys only with more than one page) | twelve_extensions_scroll_the_cursor_stays_real_after_a_removal_and_states_read_as_words, the_extensions_page_has_its_own_hints | 6936afa |

## Round 2c (fixes after the verifiers)

| id | outcome | what changed |
|---|---|---|
| R2T-1, r16-TG-8 | fixed | `docs/themes/api-reference.md` regenerated; `gen-theme-api-doc.py --check` is green |
| R2T-2 | fixed | hub test for `Themes.set-variant` (see r12-BT-7) |
| R2T-3 | fixed | see r26-TT-2 |
| R2T-4 | fixed | see P1M-8 |
| R2T-5 | fixed | see P1M-4 |
| R2T-6 | fixed (one guard documented as defensive) | see r26-BS-7. Round 2d: kept, and a comment in search.slint says it is defensive and unreachable (init and `changed fg` guards are pinned) |
| r26-TT-4 | deferred (phase 6) | the rest of the finding (a rendered check of every theme's Text sizes through the interpreter, run by the conformance driver for every shipped and user theme) is built with the phase 6 theme builder, which also checks user themes; the row in r2-api.md says the same, and PLAN.md Done-when 6 lists it | | |
| R2T-7 | see the final row of R2T-7 below (fixed) | first look: see r10-WS-16: Home and long-name test added; the conformance case and Thai (spaceless narrow script) are deferred on purpose, and so is the Y prompt in the theme-picker hint bar (hints.rs is not a themes file) |
| R2T-8 | handed over (still open until docs-sync applies it) | the r18-EU-6 and r12-BT-7 rows are only done when the docs-sync agent has put the sentences into docs/api.md, the extension docs and spec 3.6/3.7 (list in doc_notes, with the `lb+rb` line for docs/api.md); this branch does not touch those files. The two doc sentences are in doc_notes (docs/api.md, extension docs, spec 3.6 and the 3.7 table row); this branch does not touch those files |
| R2T-9 | rows marked partial | r26-AG-6, r26-TT-14, r18-A1-8 (1.1 mock lists not populated), r26-TT-13 |
| R2T-10 | fixed | see r12-BT-7. Round 2d: the limit of 16 is documented in api.slint (`Theme.variants`, `Theme.palettes`), nav.slint and guide.md |
| R2T-11 | fixed-doc | see r26-RS-4: the golden was checked and the row corrected |
| r26-WL-10 | fixed | the pad path, see the row |
| r12-BT-7 (contract docs), r12-BT-8, r26-BS-1 | fixed | comments, guide.md and the regenerated reference |
| NEW-select-test-tautology | fixed | see r26-RS-5 |
| r26-AG-6 (cleanup) | fixed | see the row |
| NEW-goldens-not-rebaselined | fixed | goldens re-baselined, see the list below |
| NEW-e2e-flake | see the e2e note below | |

## Notes

* Decision r2a-tst-3: kept the overlap and documented it, since lifting the focused card over its neighbour is the base look; a theme that wants none sets a row gap of raise plus ring.
* Decision r26-AG-6: the deny list stays empty and says why; every shipped asset is named in NOTICE.md.
* The first agent's uncommitted edits (Pill `max-w`/elide, Tile badge column) were right and are committed as 1c964a5 with the test above; the badges are now stacked, which is a visible change to every golden that shows badges.
* Live checks: Thai or other spaceless narrow-script names on a title card; Home with "UNCHARTED(tm): Legacy of Thieves Collection" at 1440p with the real font; the Select glyph on a real hint bar.

## Goldens changed in round 2c

Pictures (`tests/golden/run.sh --update`, each looked at in the diff): library, game, launching, running,
menu, menu-playing, menu-power, running-steam, search-results, search-empty, game-favourite,
library-favourites, library-sort-playtime, library-sort-last, game-more-pad, settings, settings-classic,
settings-bottom, settings-system, settings-end, details, long-titles-game, library-last-row,
library-classic-pale, library-1610. Real goldens (`tests/golden/real.sh --update`): game, library,
theme-picker, ext-list, ext-consent, ext-details. Causes: the hint bar order (A and B first, one Tab
prompt that is dropped first when the bar is short: on the 2560 library bar it no longer fits before the
clock, which is the intended low-priority drop), the larger Select symbol, stacked badges, the
extensions page (states in words, its own hints, permissions first in the consent text).

## e2e repeat

`make e2e` ran ten times in a row on this branch after the fixes: ten passes. The one earlier failure
("Play again" not reaching running) was not reproduced; the baseline 09fbdb5 was not run, so it may have
been an old race. `make e2e-themes` and `make theme-check` pass.

## Round 2e (second verifiers)

| id | outcome | what changed | test |
|---|---|---|---|
| r26-BS-1 | fixed | The host sends `lb+rb` only to a theme that declares API 1.1 or newer. A 1.0 theme gets `lb` and `rb` as two hints with the same label (`hints::for_api`; the active theme's `api` comes from `ThemeListing.api` into `ThemesState.active_api`; empty or unreadable counts as current). The base theme declared `api = "1.0"` while it already used 1.1 members (`min-text`, `lb+rb`): it now declares 1.1, so its own bar keeps the single Tab prompt. api.slint, guide.md and the reference say it; the "known break" sentence is gone | a_theme_that_declares_api_1_0_never_gets_the_lb_rb_glyph_value (proved: with `for_api` bypassed it fails), hints::a_one_zero_theme_gets_the_shoulder_pair_as_two_hints, hub::themes_set_variant_switches... (asserts `active_api` is read from the listing) |
| R2T-10 | fixed | the base theme page marks the active variant and palette from hidden repeaters, so Y and the palette keys work for any list length; `NavMath.index-of-choice` still looks at 16 entries and says so, the doc of `Themes.variants`/`palettes` says the base page has no limit | y_on_the_theme_page_switches_to_the_next_variant_of_the_active_theme (30 variants from v16, v22, v29 and 25 palettes with both keys; proved with the old picker: Y from v16 gave v1) |
| R2T-7 | fixed (the Y prompt and the conformance check); the layout limit of a box is documented | the Y prompt "Variant" is in the theme-picker hint bar when the theme has more than one variant (`GameFacts.variants`). The conformance driver has a long-names layout check on Home, Library, Search and the game page: every name box at most half the window wide and a third high; the mock `LongNames` case now alternates English and a long spaceless Thai name. A box check cannot see text spilling out of a small box (the testing backend gives no text extent): the rendered base tests cover that | hints::the_theme_page_offers_y_only_when_the_theme_has_variants, the_driver_fails_a_home_page_that_gives_a_long_name_a_huge_box (a fixture child of base; the base itself passes the conformance test) |
| R2T-8 | open, handed over | the sentences are docs/api.md, extension docs and spec rows, which are not themes files; this branch does not touch them. The doc_notes below hold the exact text, including the `lb+rb` line (now: "sent only to themes that declare 1.1") | none |
