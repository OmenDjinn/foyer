> Historical: describes the old Hub host and themes deleted 2026-12-19; copy in ~/Documents/Foyer-shelved-themes-reference

# Phase 4 spec: history of the revisions

This file holds the history sections of [phase4-spec.md](phase4-spec.md): section 13 (revisions 1 and 2), section 14 (revision 3, review round 20) and section 15 (revision 4, the re-baseline, and in 15.3 reviews 1, 2 and 3 of the M0 contracts). **It is history and never overrides the spec body.** Test ids, section numbers and branch names in 13 and 14 are those of the revision they describe (branches `h3-core`, `h3-api` and the others were merged into `phase3` before revision 4; the code references there are as of 2026-11-21). Where the body disagrees, the body is right, and section 12.6 of the spec lists what changed against the code at de0bbb8.

---

## 13 Revision 1: what changed and where

_History. Test ids and section references in 13 and 13.2 are those of revisions 1 and 2; where revision 3 renamed, moved or dropped one (for example `ui_confirm_pointer_then_key`, `ui_dialog_axis_v`, `dialog-host-confirm`, `DiffRow`), section 14 says so._

Revision 1 answers the critic's findings (2026-11-21). The first column is the finding in short; the second says where it is handled. A finding that was answered differently from what it proposed is explained in 3.5.

| Finding | Handled in |
|---|---|
| "Hover" means the mouse; right-click | D43, 1.2 (1b, 1e), 6.0, 6.1, 6.5, tests `ui_pointer_hover_focus`, `ui_context_menu_pointer` |
| Runner icon has no asset owner | 12.1 (runner glyphs: original or freely licensed, licence file, fallback chip), 6.5, tests `theme_runner_glyphs_complete`, `ui_runner_glyph_fallback_chip`, golden `library-focus-wine` |
| Default badges have no data source; `update`, `new` undefined | 5.8 (one source line per core badge), D24, 0005 seeds, `badges_source_table` |
| Seeded playlists and old Lutris categories pinned by default | 4.2 (`pinned` default 0; the app sets 1 for what the user makes), D17, seeds dropped (1.3), `ui_tabs_user_category_always_pinned` |
| Destructive callbacks have no host-owned gate (r4-TA-2) | D34, 4.4, 7.1 list, 3.4, tests `ui_delete_confirm_theme_cannot_skip` |
| Pick lists and tab strip do not scroll (r10-WS-8, r12-BT-15) | 3.4, 6.4, 6.5, 7.3, 12.1, goldens `add-to-category-long`, `library-tabs-many` |
| X overloaded in the Hidden view | 6.0, 6.6, D16, test `ui_hidden_x_is_sort` |
| Test names differ between 1.2 and 10 | 10 (naming rule, `lint_test_ids`, 10.6 index), 1.2, new `e2e_context_menu_keyboard` |
| New screens missing from 7.2 and 7.4 | 7.2 (Drawn by column, restore list, confirm dialog, note), 7.4 rows, goldens `properties-restore-list`, `properties-confirm-command` |
| `core.added` is `installed_at` | 5.3 (`core.installed_at`, "Installed on"), badge `new` relabelled "Recently installed" |
| Known limit for non-Lutris games | D28, section 11 (known gaps), 1.3 |
| Over-built | 1.3 (second half of the table), 12.4, 10 (marking, export and re-adoption tests removed), 7.3 (probes replace two test themes), 12.1 (hub split reduced) |
| README says the app only reads Lutris data (r16-RA-10) | 3.4, 4.1, 12.3 |
| Collision with `h3-core` | D45, 4.2, 4.7, 4.8, 5.5, 0005 file, test `state_migration_0005_populated` |
| `v_game` and the counts are over budget | 5.4 (temp tables), 5.7 (one `GROUP BY`), 5.9 (measured with `bench.py`), section 9, `bench_rules_5000` |
| Rules store names, renames break them | D46, 5.1, 5.4 step 2, 4.3 (merge rewrites ids), `rules_survive_tag_rename` |
| Backups only at the first write; unsafe partial restore | D47, 4.3, 4.8, D33, 12.2, 12.3, test `core_snapshot_before_destructive` |
| Reconcile has no guard | 4.5, D48, tests `reconcile_*` |
| Add-to-category does not recheck the category | 4.3 (add game row), test `core_cat_add_rechecks_category` |
| `env` effective versus raw | 4.4 (env paragraph), D20, 6.2, tests `helper_env_*` |
| Rule semantics undefined (dates, zones, `any: []`, `contains`, fold, `lutris.category`, numbers) | 5.2, 5.3, 5.4, D44, D49, tests `rules_dates_local_zone`, `rules_empty_groups`, `rules_numbers_invariant` |
| Identity claims false at 3e41f80 | 4.7 (table), tests `identity_slug_rename_keeps_key`, `identity_uninstalled_stays_listed`, `identity_id_reuse_flag` |
| YAML backups keyed by config name, secrets in the log, stale overwrite | 4.4 steps 6, 7, 9, D40, tests `helper_backup_by_game_key`, `helper_backup_modes`, `helper_race_before_save`, `ui_properties_log_masks_secrets` |
| Name rules for tags, options, statuses | D19, D44, 0005, `state_names_fold` |
| 400-parameter cap and badge `IN` list | 5.8 (`temp.visible`), D30 |
| New routes cannot fall back | D51, 7.3, test `theme_api11_falls_back` |
| The confirmation gate does not stop a hostile theme | D34, 4.4, `themes/_test-hostile`, 10.1 |
| Grouping on set fields versus one flat list | D14, 6.8, 7.1, test `ui_group_set_field_focus` |
| New index-based callbacks | 7.1 (`Pair.id`, no `report-focus`, `Choice.id`) |
| Inert defaults | 7.1 (`has-count`, `''` meanings), draft header |
| Draft merge order (`Pair`) | 7 intro, draft header, test `theme_api_merge_compiles` |
| LB/RB used three ways | 6.0, 6.8, 6.5 |
| Rust-built hints versus the Xbox 360 look | D50, 7.4 (revision 2: default hints, `Hint.action` Later; test `ui_hints_zones`, `probe_input_contract`) |
| Four-looks guardrail cannot fail | 7.3 (probes), 10.3 (stored baselines, 0.5 percent), 10.4 (`screens` exits 1) |
| Rule editor data (`warning`, `hint`, sort, limit, `add-group` mode) | 7.1, 6.10 |
| Marking mode versus Escape | moved to Later with its rules written down (1.3) |
| `menu-target-kind` for row menus | 7.1 (kinds and action ids), `ui_menu_target_pinned` |
| Duplicate mechanisms | D52, 7.1 table |
| Colour tokens | 7.1 (open vocabulary, `tone` versus `color-token`), `ui_token_unknown_falls_back` |
| Row kinds and `DialogSpec.rows` | 7.1 (edit-callback table, `DiffRow`, layout `date`) |
| Picker callbacks | 6.4, 7.1, `ui_picker_multi_cancel_keeps_writes` |
| Extension protocol gaps | section 8 (`protocol_min`, badges without a rule, namespace rule, `groupable` buckets), 1.3 (code badges) |
| Extension fields offline | 5.7, 8.1, `rules_ext_facet_unknown_count` |
| Tests and done criteria that cannot fail | 10.1 to 10.6, 11 (L1), 9 (p95, fixed fixture, fail exit), 10 (virtual joystick, no uinput) |
| Bulk write semantics | 4.3 (revision 2: the bulk path went to Later with "Save as category", 1.3) |


### 13.2 Revision 2: what changed and where

Revision 2 answers the second critic round. The first column is the finding in short; the second says where it is handled. Items answered differently or kept are in 3.6.

| Finding | Handled in |
|---|---|
| Four-looks guardrail not proven for tab strip, runner icon, Categories page, organizer page; "falls back to base" accepted | 1.2 guardrail row, 7.3 (thirteen screens, no fallback for request-1 screens), 10.3 (fixed state and theme pairs), 10.5 item 5, 12.2; `probe_themes_render` fails on a missing pair |
| Grouping not available for every field | D54, 5.7, 5.3, 6.12, 8.1 (validator rejection dropped), 10.1 `rules_group_by_every_field` (every type), `rules_group_auto_ranges` |
| "Lutris is open" notice undefined; overwrite only mentioned | D22, D55, 6.2 (footer line, detection, overwritten-edit prompt), 4.5, 4.6, 4.8, 11 (L4), tests `ui_properties_lutris_open_notice`, `ui_properties_overwritten_prompt`, `helper_overwritten_detected`, goldens `properties-lutris-open`, `properties-overwritten-prompt` |
| "Show hidden games" setting removed without being asked | D16, 1.1, 6.6, 11 (question default: keep), test `ui_hidden_setting_kept` |
| Remaining over-build | 1.3 (quick presets, "Save as category", badge manager and recolour, theme-bound hints, 2560 x 1440), D13, D37, D24, D50, 6.5, 6.7, 6.9, 7.1, 12.4; id-reuse dialog behind a question (D39); kept items explained in 3.6 |
| Rename versus reuse witness is false (`rename_config` changes the config name) | D53, D45, 4.7, 10.1 `identity_slug_rename_keeps_key` (real `rename_config`, fails on h3-core as it is), 12.5 hand-off (1) |
| `play` and metadata leaves over views too slow | D60, 5.4 (`t_play`, `t_field_best`, own epochs), 5.5, 5.9 (re-run measurement, new bench cases and budgets), 9, 10.1 `bench_rules_5000` |
| Verify step fails on `system: {}` and `null: {}` | 4.4 step 8, test `helper_save_junk_steam_yml` |
| Gone registry row blocks creating the same name | 4.3 Create, 4.5, D61, 6.3, tests `reconcile_recreate_gone_name_revives`, `core_cat_create_after_gone` |
| Undo of a category delete makes a new registry id | 4.3 Delete (row marked `deleted`, same row restored), D61, test `rules_survive_category_delete_undo` |
| Rename in Lutris while the console is closed orphans the rules | 4.5 (Jaccard overlap, `maybe-renamed`), D48, tests `reconcile_rename_plus_adds_while_closed`, `reconcile_maybe_renamed_keeps_rules` |
| NFC registry name against NFD pga name | 4.2 (`lutris_name`), 4.3 (add, rename), D61, 0005 SQL, test `core_cat_nfd_name` |
| `cats_stale` reports false instead of unknown | D64, D39, 5.4 `v_game`, 5.3, 5.8, 6.1, 6.6, tests `identity_stale_is_unknown`, `ui_stale_game_rows`, golden `stale-game-hidden-view` |
| Recovery path points at a command nobody built | 4.8 (`lutris-console cats restore`), D62, 1.3, 11, 12.1, tests `core_cats_restore_*` |
| pga copy is not one snapshot | 5.4 (stamp before, one read transaction, stamp after, header counter and `data_version`), D63, test `rules_temp_tables_consistent_under_write` |
| Stale `.tmp` blocks saves; a kill loses the log row | 4.4 steps 2 and 6 (stale rule, journal, `committing`), 4.6, 4.8, D56, tests `helper_stale_tmp_removed`, `helper_journal_recovers` |
| Golden tolerance too loose | D59, 10.3 (existing metric, region checks at tolerance 0, negative controls, focus on the last row), 10.6, tests `golden_negative_control_*` |
| `golden` and `screens --require` unbuilt, mock states unowned | 12.1 (new owner `themekit`, milestones), 10.3 (state injection, real `tests/golden/run.sh` extended), 10.6 |
| `screens --require 1.2` vacuous | D65, 7.3 (`[screens] params`, `probe_params_pages`), 10.4, 7.1 comment in the API draft |
| Theme-owned behaviour never tested on the probes | 7.3 `probe_input_contract`, 10.1, `ui_hints_zones` presses the glyph |
| A mouse user cannot confirm a host-confirm dialog | D57, D34, 4.4, 6.0 (`dialog-host-confirm`), 12.5, test `ui_confirm_pointer_then_key` |
| 1.1 callback table wrong; "same behaviour" untrue | 7.1 (corrected table with a behaviour-change column, deliberate exception to p3 5.7), D52, API draft comments |
| Picker and tab callbacks index-based on lists Rust rewrites | D58, 7.1, 6.4, API draft (`pick-id`, `toggle-id`, `select-tab-id`), test `ui_picker_toggle_id_after_rewrite` |
| Long diff dialog cannot be scrolled; focus rules incomplete | 7.1 Dialog (`axis`, `row-focus`, clamp), 6.0, API draft, tests `ui_dialog_long_diff`, `ui_dialog_axis_v` |
| Rule editor picker chain not atomic | D58, 6.10, 7.1, API draft, test `ui_rules_chain_cancel` |
| Text-entry additions have no zone or keys; `props-pages` has no row | 6.0 (`osk-suggestions`, `props-pages`, multiline, date keys), 7.1, tests `ui_text_entry_suggestion_pad`, `ui_text_entry_multiline_commit`, `ui_text_entry_date_keys` |
| LB/RB belongs to two tab sets; preset filter lifetime | 6.0, 6.5, 7.4 (LB/RB per look), API draft, tests `ui_preset_cleared_on_leave`, `probe_input_contract` |
| `protocol_min` does not cover old hosts | D66, 8 (reworded, `min_host` as well, `lco-ext check` warning), 12.5, tests `ext_min_host_refused_old_host`, `ext_check_warns_min_host_low` |

Files changed in revision 2: this spec, `docs/phase4-api-1.2.slint.txt` (no quick presets, no `Hint.action`, no badges manager, `axis`, `row-focus`, id callbacks, `[screens]` comment) and `docs/state-db/0005_phase4.sql` (`lutris_name`, `member_keys`, the `attention` codes, three more `properties_edit.result` values).

---

## 14 Revision 3: review round 20

Revision 3 (label apply) answers the external reviewer's round 20 (`review/r20-REVIEW.md`, 86 ids on `e7ba77a`: 45 medium and 31 low confirmed or uncertain, 10 refuted by the reviewer's own skeptic). Five plans (confirmation and theme API, writes into Lutris data, rule language and SQL, request coverage and screens, tests and threading) were merged into this file, `docs/phase4-api-1.2.slint.txt` and `docs/state-db/0005_phase4.sql`. The new decisions are **D67 to D88** (section 3); defaults are marked **Default** in section 11. Counts: 77 ids accepted or accepted in a changed form (every plan item applied), 9 refuted with no change (7 of them because the ledger already tracks the defect, 3.4; one is a scheduling opinion, one a design choice). **AP-9 moved from refuted to accepted in revision 3, fix 2** (14.4).

**Code read for the plans:** the `h3-*` branches (read, not edited), Lutris 0.5.22, slint 1.19 and `i-slint-backend-winit` 1.19. The SQL was applied after 0001 to 0004 (from `git show h3-core:docs/state-db/`) with `sqlite3` 3.54.1 on scratch copies, on an empty and a populated database (twin tags with links, a play session): `schema_version` 1 to 5, `PRAGMA foreign_key_check` empty, the tag and link counts equal, AUTOINCREMENT gives a new id after a delete, the nine triggers bump the epochs.

### 14.1 The table

| id | decision | where in the spec | test |
|---|---|---|---|
| r20-AP-1 | accept, D67 | 3 (D34, D57, D67), 3.5, 4.4, 7.1 Dialog, 7.2, 7.3, 10.1, 11 | `ui_command_confirm_theme_cannot_skip`, `ui_delete_confirm_theme_cannot_skip`, `ui_confirm_pointer_click`, `confirm_key_unit_*`, `golden:confirm-over-hostile` |
| r20-AP-2 | accept-changed, D69, D34 | 3 D34, 4.4 (extension text), 7.1 callback table and list, 8.4 | `ui_consent_theme_cannot_skip`, `ui_ext_action_confirm_text`, `ui_ext_remove_theme_cannot_skip` |
| r20-AP-3 | accept-changed, D68, D34 | 3 D34, 4.4 (command-like keys), 7.1 row-kind table | `helper_schema_types_gate`, `ui_command_gate_from_schema`, `ui_command_confirm_no_schema_type` |
| r20-AP-4 | accept, D67 | 4.4 (host input sources, test seam), 10 intro, 10.1 | `confirm_key_unit_*`, `e2e_confirm_real_keyboard`, `ui_command_confirm_theme_cannot_skip` |
| r20-AP-5 | accept (through AP-1), D67 | 4.4 (keys in the confirm layer), 7.1 Dialog | `ui_dialog_long_diff` |
| r20-AP-6 | accept, D71 | 7.1 `Library.groups`, 9 (incremental updates, targets), 5.9 | `ui_group_model_stability`, `bench_group_push` |
| r20-AP-7 | accept-changed, D84, D14 | 3 D14, 6.8, 7.1 `Library.groups`, API draft | `ui_group_set_field_focus` |
| r20-AP-8 | accept-changed, D77 | 5.7 (facets), 6.7, 8.1, 7.1, API draft (`FacetValue.unknown`) | `rules_ext_facet_unknown_count`, `ui_facet_unknown_select`, `rules_facet_unknown_or_range` |
| r20-AP-9 | **accept-changed (revision 3, fix 2; the refutation was wrong: the theme must call something to start the flow)**: `Actions.invoke-on("collection.new", "none", "category" or "playlist")` and `Presets.save-as-playlist()`; Rust opens `text-entry` with owner `create:category` or `create:playlist` | 6.3 (rows New category, New smart playlist, Open), 6.4, 6.7, 6.10, 7.1 (text and action table), API draft | `e2e_category_create_add`, `ui_collection_new_starts_text_entry` (probe themes: each draws the New rows and calls only these members; `Library.create-collection("")` is never called) |
| r20-AP-10 | accept, D83 | 6.2 (page ids), 7.1, API draft (`Form.page-ids`, `Forms.set-page-id`) | `ui_properties_page_stable`, `forms_page_vanishes` |
| r20-AP-11 | accept-changed, D76 (drop `list` as a rule and group kind; 0005 unchanged) | 3 D14, 5.2, 5.3, 8.1, 1.3 | `ext_field_list_not_filterable`, `rules_set_custom_multi`, `rules_set_field_genre` |
| r20-AP-12 | accept-changed, D85 | 8.1 (`groupable` row) | `ext_field_groupable` |
| r20-AP-13 | accept-changed, D76 | 5.4 (`t_source_prio`, `t_field_best`, write-time kind check), 8.1 | `rules_field_best_priority`, `rules_field_best_override`, `field_write_rejects_text_in_number` |
| r20-AP-14 | accept, D85 | 5.8 (badge order), 7.5, 8.1 (schema caps), 8.2, 5.3 (labels) | `ext_manifest_caps`, `ui_badges_core_before_ext`, `badges_source_table`, `ui_group_modes_prefixed`, `rules_ext_value_over_200_unknown` |
| r20-AP-15 | accept-changed, D76 (one predicate, no new field) | 5.5 (One predicate), 7.1 comment-only list | `ui_game_row_unknown_playtime`, `core_play_unknown_predicate` |
| r20-AP-16 | accept-changed, D82 (`Nav.zone` is the one channel, no `report-zone`) | 7.1 (new zones), 6.0, 3.4, API draft | `hints_follow_zone_write`, `theme_check_warns_no_zone`, `probe_input_contract` |
| r20-DW-1 | accept-changed, D75, D74 | 3 D39 and D53, 4.7 (table, witness, last bullet), 12.1, 12.5 (3), 12.2 | `identity_runner_change_keeps_key`, `identity_reinstall_other_runner_keeps_key`, `identity_id_reuse_flag`, `ui_identity_clear_takes_snapshot_first`, `ui_cats_restore_after_runner_change` |
| r20-DW-2 | accept-changed, D68 (the type is `directory`, not `directory_chooser`; Advanced is not gated as a class) | 3 D34, 4.4 | `helper_schema_types_gate`, `ui_command_gate_from_schema` |
| r20-DW-3 | accept, D72, D55 | 3 D55, 4.6, 6.2, 9 (thread table) | `procinfo_lutris_real_cmdline`, `lutris_probe_dbus_name`, `ui_properties_lutris_open_notice` |
| r20-DW-4 | accept-changed, D72, D55, D22 | 3 D22 and D55, 4.5, 4.6, 4.8, 6.2, 11 (L4), 12.2, 12.5 | `core_yaml_watch_tick`, `helper_overwritten_detected`, `ui_properties_overwritten_prompt` |
| r20-DW-5 | accept-changed, D70, D73 | 4.6, 4.4 (apply step 0, journal), 12.2 | `app_second_instance_exits`, `app_lock_released_on_kill`, `helper_two_applies_one_game`, `helper_journal_skips_live_helper` |
| r20-DW-6 | accept, D70 | 4.5 (writers rule), 4.9, 12.2 | `demo_leaves_state_db_untouched`, `fallback_demo_leaves_state_db_untouched`, `reconcile_skips_unaccepted_root` |
| r20-DW-7 | accept, D73 | 4.4 (`restore` steps, methods table), 4.8, 6.2 | `helper_restore_after_rename`, `helper_restore_other_install_refused`, `helper_restore_sha_precondition`, `helper_restore_atomic_replace`, `helper_restore_bad_name`, `helper_restore_corrupt_backup`, `helper_restore_journal` |
| r20-DW-8 | accept-changed, D74, D47 (no debounce instead of a write counter) | 3 D47 and D32, 4.3, 4.8, 12.2 | `core_snapshot_before_destructive`, `core_snapshot_contains_latest_links`, `core_snapshot_rotation_keeps_session_backup` |
| r20-DW-9 | accept-changed, D73 | 4.4 (step 5b, step 6), 4.8, 3 D32 | `helper_backup_prune`, `helper_unchanged_makes_no_backup`, `helper_backup_original_has_comments` |
| r20-DW-10 | accept-changed, D73 | 4.4 (setup rules, protocol framing), 3 D56 | `helper_cache_not_lutris`, `helper_log_noise_tolerated`, `helper_no_lutris_log_write`, `helper_no_config_dir` |
| r20-DW-11 | accept-changed, D79, D40 | 3 D40 and D55, 4.4 (step 6, secrets), 6.2 | `ui_properties_log_masks_secrets`, `helper_overwritten_masked_compare` |
| r20-DW-12 | accept-changed, D73 | 4.4 (step 5), 6.2 (error list) | `helper_apply_bad_value`, `ui_form_sends_typed_values` |
| r20-RL-1 | accept, D77 | 5.7 (facets), 5.9, 6.7 | `rules_facet_counts_own_filter_removed`, `bench_rules_5000` |
| r20-RL-2 | accept-changed, D76 | 5.2 (`set` row), 5.3 (`Members` source), 5.4 (`t_field_member`, `t_set_field`), 5.7, 8.1 | `rules_set_field_genre`, `rules_set_custom_multi` |
| r20-RL-3 | accept-changed, D77, D16 | 5.3 (stale gate, `FieldDef`), 5.4 (`v_game.cats_stale`), 5.7 (Hidden view flat), 6.6 | `rules_stale_cats_unknown`, `ui_hidden_setting_kept` |
| r20-RL-4 | accept, D78 | 4.2 (items 3 and 7), 0005 SQL, 6.9 | `state_tag_id_never_reused`, `state_tag_undo_restores_id`, `migrate_0005_keeps_game_tag`, `core_cat_id_never_reused` |
| r20-RL-5 | accept-changed, D77 | 5.1 (example), 5.5 (three recipes), 5.7, 6.10, 3 D38, 12.3 | `rules_play_recipes`, `ui_rules_play_hint` |
| r20-RL-6 | accept-changed, D79, D44 | 3 D19 and D44, 6.9, 0005 SQL comment | `core_cat_names`, `state_names_fold`, `rules_fold_contains`, `search_matching_unchanged` |
| r20-RL-7 | accept, D77 | 5.6 (table and text) | `rules_overcap_is_damaged`, `ui_rules_damaged_replace` |
| r20-RL-8 | accept, D77 | 5.4 (`t_link` set, rebuild failure) | `rules_temp_tables_dirty_links`, `rules_rebuild_failure_keeps_tables` |
| r20-RL-9 | accept-changed, D84 | 6.10 (value flow table), API draft (`RuleNode`) | `ui_rules_value_shapes`, `rules_value_text_not_parsed` |
| r20-RL-10 | accept, D77 | 5.5, 3 D38, 5.2 | `rules_unknown_bool_custom`, `rules_unknown_set_custom`, `rules_known_empty_tags` |
| r20-RL-11 | accept, D77 | 5.2 (date table), 5.4 (example SQL), 5.6 | `rules_age_boundary_dst`, `rules_age_bounds`, `rules_between_reversed` |
| r20-RL-12 | accept-changed, D71 | 5.4 (lazy build, queries wait), 5.9, 9 | `rules_play_rebuild_waits`, `bench_rules_5000` |
| r20-RL-13 | accept, D77 | 5.7 (counts, `list_predicate`) | `rules_counts_equal_list_len` |
| r20-RS-1 | accept-changed, D67 (the mechanism is "host input sources", named D67 because D66 is `protocol_min`) | 3 D34, D57 and D67, 4.4, 6 common rules, 6.1, 12.1, 12.5 | `ui_menu_key_normalise`, `e2e_confirm_real_keyboard`, `confirm_key_unit_*` |
| r20-RS-2 | accept-changed, D80, D17 | 1.1, 1.3, 3 D17, 4.2, 4.5, 6.3, 6.5, 7.1, 11, 0005 SQL | `reconcile_lutris_category_pinned_by_default`, `reconcile_does_not_repin`, `ui_tabs_lutris_category_has_tab`, `ui_collection_menu_pin_row`, `e2e_tabs_lutris_category` |
| r20-RS-3 | accept-changed, D81 | 5.5, 5.8, 6.5, 6.10, 11 (gap 8), 12.3 | `rules_play_steam_note_count`, `ui_playlist_empty_steam_note`, `ui_rules_field_count`, `rules_play_steam_masked` |
| r20-RS-4 | accept-changed, D75, D88 | 12.1, 12.5 (1) | `identity_slug_rename_keeps_key` |
| r20-RS-5 | accept | 3.4 (r10-WS-9, r10-AN-4), 6.2, 10.2, 10.3 | `e2e_properties_launch_options`, `golden:text-entry-long` |
| r20-RS-6 | accept, D82 | 6.0 (Focus when the focused game leaves the view), 6.1, 6.6 | `ui_focus_after_hide_in_all`, `ui_focus_after_remove_from_category`, `ui_focus_after_preset_apply`, `ui_focus_after_tab_switch_fewer_games`, `ui_focus_empty_view_has_zone_empty`, `ui_grid_a_on_empty_does_nothing` |
| r20-RS-7 | accept, D88 | 12.3 (PLAN row, `final-round.md`, the question table), 11, 10.5 (7) | `lint_docs_phase4` |
| r20-RS-8 | refuted: the glyph with a chip fallback is a reasonable reading of "icon"; the chip contrast is ledger r10-AD-9. A sentence in 6.5 ties the contrast fix to the glyph work | 6.5 | `ui_runner_glyph_fallback_chip` |
| r20-RS-9 | accept-changed, D71 | 9 (incremental updates, targets), 3.4 (r10-AH-1, r4-TA-18) | `ui_models_not_reset_100_presses`, `bench_ui_apply_5000` |
| r20-RS-10 | accept, D88 (rules own `fold.rs`, `search.rs`, `sort.rs`; search keeps its phase 2 matching, RL-6 wins over the proposed `search_fold_matches_rules_contains`) | 12.1 (owner table, M4 order) | `search_matching_unchanged` |
| r20-RS-11 | refuted: a scheduling opinion naming no defect; 12.4 is unchanged except the renamed items | 12.4 | none |
| r20-SK-1 | accept-changed, D82, D35 (the Undo row is last, no new API member) | 3 D35, 6 common rules, 6.1, 7.1, 7.3 | `ui_menu_undo_not_default`, `ui_undo_last_row`, `golden:context-menu-game` |
| r20-SK-2 | accept, D82 | 6.1 (rows and text) | `ui_menu_items_by_state` |
| r20-SK-3 | accept, D82 | 6.1, 6.3, 7.1 comment-only list | `ui_menu_items_by_state` |
| r20-SK-4 | refuted: already tracked as ledger r6-SF-01 (no trigger events from `lco-input`); phase 4 depends on it and the ledger item gets that note (3.4) | 3.4 | none |
| r20-SK-5 | refuted: already tracked as ledger r18-RG-2 (start and select hints hidden by the base hint bar); noted in 3.4 | 3.4 | `ui_hints_zones` |
| r20-SK-6 | accept, D82 | 6.0 (rows `top`, `empty`, `grid` split, two rules, `ZONE_KEYS`), 6.5, 7.1 | `ui_zone_keys_table`, `ui_empty_zone_clear_filters`, `ui_menu_empty_never_opens`, `probe_input_contract` |
| r20-SK-7 | refuted as a new finding: ledger r12-BT-1, r12-BT-2 and r12-BT-3 track the widget half; the Rust half is r20-RS-6 (D82) | 3.4 (r12-BT-1, r12-BT-2), 6.0 | `ui_focus_after_hide_in_all` |
| r20-SK-8 | accept-changed, D83, D68 | 6.0 (`props-rows`), 6.2 (System page), 7.1 (action kinds, row-kind table), 3 D34 | `ui_props_pair_menu_pad`, `ui_props_choice_picker_long`, `ui_props_option_type_rows`, `helper_runner_mapping_raw` |
| r20-SK-9 | accept, D83, D21 | 6.2 (Save, failure and leaving the page), 3 D21 | `ui_form_stays_dirty_on_failure`, `ui_form_partial_save_marks_only_saved_rows`, `ui_properties_guard_any_exit`, `ui_properties_guard_save_disabled_running`, `ui_theme_swap_keeps_form` |
| r20-SK-10 | refuted: ledger r10-AN-3, r10-AN-4 and r10-WS-9 track it; the long-text part is fixed in h3-themes and handled by r20-RS-5 | 3.4, 6.2, 10.2 | `e2e_properties_launch_options` |
| r20-SK-11 | refuted: ledger r12-BT-6 tracks Left on a button row; Properties reuses the same form code | none | none |
| r20-SK-12 | refuted: ledger r18-IE-5 tracks the chord taps; Menu meaning Save only raises the stakes of that item | none | none |
| r20-SK-13 | accept | 6.3 (entry points), 6.4 (New category...) | `ui_picker_new_category_adds_game`, `core_cat_create_and_assign_undo` |
| r20-SK-14 | accept-changed, D79, D19 | 3 D19, 6.3 (name errors), 6.5 (suffix) | `core_cat_names`, `ui_text_entry_max_length_error`, `ui_tabs_builtin_name_suffix` |
| r20-SK-15 | refuted: the menu order is a design choice and both rows exist; the real hazard (Undo first) is r20-SK-1 | 6.1 | `ui_menu_items_by_state` |
| r20-TT-1 | accept-changed, D86 (`unittest`, because pytest is not installed) | 10 intro, 10.1 (helper heading, lints), 10.5, 10.6, 10.7, 12.1 | `lint_ids_ran_fails_on_missing`, `lint_no_ignore_fails_on_ignore`, `run_id_zero_match_fails`, `helper_test_zero_match_fails` |
| r20-TT-2 | accept-changed, D70 | 4.9, 4.3, 4.4, 10 intro | `core_policy_missing_var_is_off`, `core_policy_marker_required`, `core_policy_real_only_when_loaded`, `ui_fake_writes_nothing`, `helper_wrong_root_refused`, `helper_tests_refuse_real_home`, `fixture_marker_present` |
| r20-TT-3 | accept, D71 | 9 (rule, thread table) | `ui_identity_off_ui_thread`, `ui_never_blocks_on_locked_db`, `e2e_locked_db_keys_stay_live` |
| r20-TT-4 | accept-changed, D71 | 9 (one writer connection, caches), 5.4, 4.2 item 7, 4.6, 0005 SQL | `state_two_writers_epoch`, `state_no_busy_between_inproc_writers`, `state_epoch_every_table`, `state_epoch_trigger_cost` |
| r20-TT-5 | accept-changed, D71 ("when the write confirms", no revert path) | 9 (writes show when they confirm, stale loads, helper thread), 6.2 | `ui_flag_busy_keeps_state_and_toasts`, `ui_stale_snapshot_dropped_after_write`, `ui_properties_save_pending_text`, `ui_hide_not_blocked_by_properties_save`, `e2e_locked_db_hide` |
| r20-TT-6 | accept, D71 | 9 (replies carry their owner), 6.2 | `ui_properties_late_schema_other_game`, `ui_properties_apply_reply_after_leave`, `ui_properties_save_uses_current_sha` |
| r20-TT-7 | accept-changed, D86 | 9 (targets table with "Measured by", running a bench) | `bench_open_library`, `bench_ui_5000`, `bench_filter_unmatched_exits_2` |
| r20-TT-8 | accept-changed, D71, D77 | 5.4 (lazy build), 9 (targets), 5.9 | `rules_lazy_build_only_when_needed`, `rules_build_abort_keeps_old_table`, `bench_rules_5000` |
| r20-TT-9 | accept, D86 | 10.1 (Python helper), 10.7, 11 (M1 manual check) | `helper_nochange_roundtrip_identical`, `helper_save_junk_steam_yml`, `helper_fixtures_have_no_real_data` |
| r20-TT-10 | accept-changed, D73 | 4.4 (component, `--check-helper`), 6.2, 10.5 (8) | `install_test_helper_runs`, `core_helper_path_single_source`, `core_check_helper_reports_cause` |
| r20-TT-11 | accept | 4.8 (cats restore), 12.1 (lutris row), 11 (L1) | `it_cats_restore_cli` |
| r20-TT-12 | accept | 10.2 (`e2e_properties_launch_options`) | `e2e_properties_launch_options`, `e2e_properties_launch_options_control` |
| r20-TT-13 | accept-changed, D86 | 10.1 (drawn tests), 10.3 (real-app goldens), 7.3 (`accessible-label`) | `ui_drawn_tabs`, `ui_drawn_runner_icon_on_focus`, `ui_drawn_context_menu_rows`, `ui_drawn_hidden_view`, `golden:real:library-tabs` |
| r20-TT-14 | accept, D86 | 10.2 (script rules), 10.7 | `lint_e2e_no_sleep`, `e2e_lib_fails_on_rc` |
| r20-TT-15 | accept, D73 | 4.4 (apply step 1, lock), 4.6, 6.2 | `helper_symlink_refused`, `helper_readonly_yml`, `helper_readonly_dir`, `helper_lock_released_on_kill`, `ui_properties_helper_hang` |
| r20-TT-16 | accept-changed, D86 | 10.3 (default regions, `--twice`, font pin, update rule) | `golden_hint_region_catches_label_change`, `golden_env_font_change_exits_3`, `golden_twice_in_make` |
| r20-TT-17 | accept-changed, D86 | 10.2 (pointer commands, `expect drawn`), 1.2 | `e2e_pointer_hover_runner_icon`, `e2e_pointer_right_click_menu`, `e2e_status_editor`, `e2e_group_by_apply`, `e2e_custom_field_filter`, `e2e_preset_save` |
| r20-TT-18 | accept, D86 | 10 intro, 10.2, 11 (L3) | `e2e_context_menu_pad_events` |
| r20-TT-19 | accept, D87 | 11 (L0 to L7, undo list), 12.2 | `live_backup_script_roundtrip`, `live_throwaway_script_writes_out` |

### 14.2 How the plans were merged

- **One confirmation mechanism.** The plan of the confirmation group (app-drawn layer, `Hub::host_key`) and the plan of the screens group (a winit observer feeding `Dialog.focus-index`) overlapped. The app-drawn layer wins; "host input sources" is the one name, the observer and the router sink feed `Hub::host_key`, `Dialog.respond` is ignored for these confirmations, and the keyboard normaliser for Menu, F10 and Shift+F10 lives in the same observer. The plans called the mechanism D66, but D66 is the `protocol_min` row, so it is **D67**.
- **One gate rule.** AP-3 and DW-2 gave the same type-based rule; the merged text is in D34 and 4.4: deny by default from the `schema` types plus a key list, never "everything under Advanced"; the `schema` reply carries Lutris's own type for every key.
- **`list` is dropped as a rule and group kind (AP-11), so 0005 keeps no member table for it**; RL-2 then only fixes the stored form (a JSON array text) for the later phase. If the data group adds a member table instead, D76 and 8.1 revert to the finding's first option.
- **Search.** RS-10 proposed that `search.rs` call `fold`; RL-6 keeps search at its phase 2 lowercase matching. RL-6 wins: the rules agent owns `fold.rs`, `search.rs` and `sort.rs`, and the test is `search_matching_unchanged`.
- **State and threads.** Sections 9, 5.4, 4.6 and 4.2 were edited by several groups; they now say one writer connection, `PRAGMA data_version` for the state epoch, an `epoch` table with nine triggers for play and field, lazy builds, queries that wait during a rebuild, the helper on its own thread, replies that carry (owner key, request id), and "when the write confirms" for every write (no revert path).
- **Error codes of the helper** (`busy-other-save`, `other-install`, `corrupt-backup`, `bad-value`, `wrong-root`, `symlinked-config`, `read-only-config`, `config-dir-not-writable`) are kept in 4.4 and in the 6.2 table.
- **The theme-drawn `Dialog`** still serves Stop, Exit, Power and "Keep this theme?" with h3's `dialog_answer` gate; moving them to the app's window would need one more `ConfirmKind` each (a question in section 11, default no).
- **Not changed by any plan, found while merging:** the table in 9 had a row with three cells in a two-column table; it is now a three-column table. The `lutris.uncategorized` sentence in 5.3 said "no `t_link` row except `favorite` and `.hidden`", but Lutris's own query excludes only `all` and `favorite`, so a hidden game counts as categorised (fixed). `set_lutris_baseline` must write only rows whose values changed, or the play epoch would bump after every library read (0005 comment, 4.2).
- **Wording rule kept:** every place that said "optimistic" or "UI updated at once" for a write now says "when the write confirms"; test names with "optimistic" do not exist.


### 14.3 Revision 3, fixes 1 (second pass on round 20)

Commit "Phase 4 spec: revision 3 fixes 1". Twenty problems (the ids of the review plus the first-round items `v1-1` to `v1-5`), each answered in the text and listed here. Checked against the code before editing: `git show h3-core:crates/lco-state/src/db.rs` (`MIGRATIONS`, `LATEST = 4`, `apply_migrations`), `h3-core` `store.rs` (`set_lutris_baseline`), `h3-core` `crates/lco-state/src/identity.rs` and `crates/lco-ui/src/identity.rs`, `h3-api` `hub.rs` (`TABS`, 5,210 lines, `host_input`, `flag_busy`), `h3-tests` `compare.py` (`CH_TOL, MAX_PX = 3, 200`, `--exact`, `--consistent`), `h3-tests` `tests/check-all.sh` (14 steps, flock) and `run.sh --twice`. The 0005 SQL was applied again after 0001 to 0004 with `sqlite3` (version 5, `foreign_key_check` empty, both indexes of `console_category` present).

| id | decision | where | test |
|---|---|---|---|
| TT-2, TT-1, TT-9 (helper test command) | accept-changed: the guard is `helper/tests/_guard.py`, imported by every test module (not `__init__.py`, which `discover -s helper/tests` never imports); methods are `test_<id>`; `run-id.sh` and `ids` map the id to `test_<id> ... ok`; the guard is tested by the real discover command in a shell test | 4.9, 10.6 (helper row), 10.7 (names paragraph), 10.8 | `helper_tests_refuse_real_home`, `lint_helper_guard_import` |
| TT-1 (gate cannot go green) and F03 | accept: id grammar (exact, prefix `_*`, `golden:`), only the test column is read, `[optionB]` conditional ids skipped by default, the PASS line per kind (cargo and unittest `ok`, e2e `PASS <id>`, golden and bench lines), the missing prefixes added to 10.6 | 10 (One naming rule), 3.4 (r4-SD-4), 10.6, 10.7 | `lint_ids_prefix_and_optionb`, `lint_ids_ran_fails_on_missing` |
| RS-10 / TT-1 (merge order vs gate) | accept: gate tooling is the branch `phase4-gate`, merged first; partial gate `make check-partial` for every merge before the last, full `check-all` once after the last merge; the e2e row is split | 10.7, 12.1 (intro, rows, M1, M4) | `check_partial_runs_without_ids` |
| F01 (crate layout) | accept-changed: a new leaf crate `lco-base` (`fold`, `natural_cmp`, `play_total_unknown`) used by `lco-state`, `lco-core` and `lco-rules`, a stub with the final signatures in M0, merged right after the gate; `LCO_NAT` stays one definition (in `lco-base`) | 12.1 (rules row, M0, M4), 5 intro, 5.5 | `core_play_unknown_predicate`, `core_cat_names` (in `lco-base`) |
| F02 (`t_play` rebuild key) | accept: `t_play` and `t_field_best` are keyed on (own epoch, `t_game_gen`); the identity epoch is defined (`identity_gen`) | 5.4 (new paragraph, SQL comments), 9 (thread table) | `rules_play_after_new_game`, `rules_play_runner_change_remasks`, `rules_identity_epoch_bumps_on_wrote` |
| F04 (reconcile, id reuse and pending delete) | accept: the reuse case detaches the old row in the same action; Delete sets `lutris_id` to NULL and reconcile skips `deleted` rows | 4.3 (Delete), 4.5 (table and tests) | `reconcile_reuse_detaches_old_row`, `reconcile_skips_deleted_during_undo` |
| F05 (migration runner) | accept: post-step hook in the same transaction, `foreign_key_check`, `LATEST = 5`; the fold re-run drops the unique indexes, recomputes every `name_fold` (tag, status, `console_category`), merges, recreates with `IF NOT EXISTS`; `console_category.name_fold` is now a unique index, not an inline `UNIQUE`, so it can be dropped | 4.2, 0005 SQL (table and trailer comment) | `migrate_fold_version_bump_populated` |
| F06 (confirmation list not complete) | accept: "Replace the damaged rule" is in `ConfirmKind`; status delete asks for the replacement in a normal picker first, then the two-button window; the unsaved-changes guard is a theme `Dialog` with h3's gate and joins the D67 list (five theme dialogs); `preset.delete` removed | D34, 7.1 (Dialog, list), 6.9, 11 (theme-dialog question), 12.3 | `ui_status_delete_default_no_status`, `ui_properties_guard_any_exit` |
| F07 (untested Lutris version) | accept: an untested version runs with the banner; unavailable only when `import lutris` fails; `info` carries `tested` | 4.4 (`info`, Version check) | `helper_untested_version_banner`, `helper_import_fails_unavailable` |
| F08 (baseline) | accept: `TABS` and the comment are marked "partly done by h3", line numbers replaced by function names, golden metric restated from `h3-tests` (3 per channel, 200 px) with the glyph arithmetic redone (a 12 px dot of about 113 px is caught only by its region check), `check-all` and `--twice` marked as existing and extended, re-baseline step added to M0. **One claim of the review could not be confirmed:** `git grep` finds no Wine, Steam or Native text in `h3-themes:themes/lco/api.slint`, so there is no comment to "re-fix"; the text says so | 1.2 (1a), D59, 6.5 text, 7.1 (comment-only list), 9, 10.3, 10.6, 10.7, 12.1 | existing tests kept |
| F09 (ownership of the first data commit) | accept: data owns `lco-state/src/identity.rs` and exports `detail_suffix`; the ui agent owns `lco-ui/src/identity.rs` (the `detail_suffix` call and the `snapshot` call in `clean_stale_categories`) as its first commit; `identities()` selects `slug` | 12.1 (intro, data, lutris, ui rows), 12.5 (1), D53 | `identity_slug_rename_keeps_key`, `identity_runner_change_keeps_key` |
| F10 (additive vs behaviour) | accept: "additive in shape, three callbacks change behaviour"; the three are in the `docs/api.md` change list with a test each against `_golden-api1` | 1.1 (8), D52, 7 intro, 7.1, API draft header | `ui_api11_rename_collection_opens_text_entry`, `ui_api11_delete_collection_asks`, `ui_api11_forms_save_command_asks` |
| F11 (presets) | accept-changed: `Presets.overwrite` stays and gets its UI path, the row "Save changes to <preset>" (the same fix as v1-4); "Presets > Make smart playlist" and `preset.delete` removed; 7.2 row says `Library.tabs` only | 6.7, 6.10, 1.3, 7.2, D13, API draft | `ui_preset_save_changes_row` |
| F12 (badge manager) | accept: "badges" removed from D51 and from the `Manage.delete` lists | D51, 4.4 | none (text only) |
| v1-1 (Undo by pad) | accept (first option): the `undo` row is in every menu kind that can follow a delete (`collection`, `managed`, the new `preset` kind), and a menu that would be empty holds only Undo while one is pending | D35, 6.0 (table, rule 3), 6.7, 7.1 (action table, `menu-target-kind`) | `ui_undo_pad_delete_category`, `_tag`, `_status`, `_preset`, `_playlist` |
| v1-2 (RT Undo collision) | accept: no "RT Undo" hint in the grid; the hint is allowed only inside the open menu | D35, 6.0 | `ui_zone_keys_table` (new case), `ui_hints_zones` |
| v1-3 (tab vanishes) | accept: the neighbour to the left, or All; focus on the strip; one toast; a dead remembered id falls back to All | 6.0 (new paragraph before 6.1) | `ui_tab_vanishes_selects_neighbour` |
| v1-4 (preset cannot be updated) | accept: the first Presets row "Save changes to <preset>" while "Modified" is on | 6.7 | `ui_preset_save_changes_row` |
| v1-5 (Properties Save scope) | accept: Save writes every dirty row of every page in one `apply`, one window, one state.db write; the row says "Save (N changes)"; the request carries the file's sha from the last `schema`, not a page's | 6.2 | `ui_properties_save_all_pages` |


### 14.4 Revision 3, fixes 2 (third pass on round 20)

Commit "Phase 4 spec: revision 3 fixes 2". Twenty problems, each answered in the text and listed here (AP-9 is also changed in the 14.1 table). Checked before editing: `git show h3-core:` for `crates/lco-core/src/sort.rs` (three `SortMode` values), `crates/lco-core/Cargo.toml` (no `lco-state` dependency), `docs/state-db/0004_hardening.sql:157` (`COALESCE(s.n, 0) AS sessions`) and `crates/lco-core/src/library.rs` (uninstalled rows kept); `h3-api` `themes/lco/api.slint` (`invoke-on(string, string, string)` is `(action, target kind, target id)`, so the new calls take three arguments, not the two the finding wrote). The changed SQL was run with `sqlite3` on a scratch database in the scratchpad folder, with one installed game, one uninstalled game with `runner = ''`, one installed game with a NULL runner, a category whose registry id (7) differs from its pga id (3) and a console-only category with no `lutris_id`: `t_game` keeps the uninstalled game and drops the installed one with no runner, the category rule finds the right game and the count query returns 7 with 1.

| id | decision | where | test |
|---|---|---|---|
| r20-AP-9 | accept-changed: `Actions.invoke-on("collection.new", "none", "category" or "playlist")` and `Presets.save-as-playlist()` start the flows; owners `create:category` and `create:playlist`; listed in 7.1 and the API draft | 6.3, 6.7, 6.10, 7.1, API draft, 14.1 | `ui_collection_new_starts_text_entry`, `e2e_category_create_add` |
| v1-1 / D35 / D82 | accept: in the `empty` zone Menu opens a one-row menu with only "Undo: <what>" while an undo is pending (menu kind `undo`), inert otherwise; rule 3 lists the zone | 6.0 (table row, rule 3), 7.1 (action table), API draft | `ui_undo_pad_after_last_game_hidden` |
| F02 / r20-TT-8 | accept: in-process `ext_prio_gen` bumped by the extension host; `t_source_prio` and `t_field_best` rebuild on (field epoch, `ext_prio_gen`, `t_game_gen`); the result cache key gets it too | 5.4 (new paragraph, SQL comments), 9 (caches) | `rules_field_best_after_ext_disable` |
| r20-RL-4 / D46 | accept: the tag and status merges of `migrate_0005_names` and of the fold re-run rewrite `filter_preset.rules`, `playlist.rules` and `badge_def.rule` in the same transaction (a removed status key too) | 4.2 (item 3, fold re-run step 3, tests), 0005 SQL trailer | `migrate_merge_rewrites_rules` |
| F1 | accept: `t_game` keeps `installed = 0` rows (`WHERE (installed = 1 AND runner <> '') OR installed = 0`), `runner` is `NULLIF(runner, '')`, `core.runner` is unknown for an uninstalled game | 5.3 (two rows), 5.4 (SQL and comment) | `rules_installed_false_lists_uninstalled`, `identity_uninstalled_stays_listed` |
| F2 | accept: removing the last member sets `last_count = 0`, `member_keys = ''` and `attention = ''` in the same state.db update, so reconcile keeps the row pending | 4.3 (Remove game from category) | `reconcile_remove_last_member_stays_pending` |
| F3 | accept: rules keep the registry id; the SQL joins `console_category` on `lutris_id = t_link.cat_id` when the query runs (so an Undo that gives a new pga id cannot orphan a rule); counts and group-by use the same join; a NULL `lutris_id` matches nothing | 5.3 (`lutris.category`, `Func`), 5.4 (compile step 2), 5.7 (counts) | `rules_category_registry_id_differs` |
| F4 | accept: `t_play` is built with `NULLIF(p.sessions, 0)` | 5.5 (SQL, new bullet) | `rules_play_sessions_unknown` |
| F5 | accept: ids need a 10.6 prefix (so `none`, `ne` and `play_total_unknown` are not ids), the whole last cell of a 3.4 row is read, every prefix id has a named member, the guardrail cell is rewritten without backticks, and 10.5 items 3 and 6 are claimed from the `helper-test` and `bench` steps | 10 (id grammar), 10.1 (bullets), 10.5, 10.7, 1.2 (guardrail row) | `lint_ids_prefix_and_optionb`, `lint_ids_ran_fails_on_missing` |
| F6 | accept (first option): `restore_plan` in `lco-core` takes the identity rows as a plain argument; `cli_cats.rs` in `lco-ui` reads `game_identity`; two tests renamed to `ui_identity_clear_takes_snapshot_first` and `ui_cats_restore_after_runner_change` (lco-ui); `identity_*` stay pure `lco-state` tests | 4.8, 10.6 (`core_*` row), 12.1 (lutris row), 3.4, 14.1, 14.3 (renamed there too) | `core_cats_restore_*`, `ui_cats_restore_after_runner_change`, `ui_identity_clear_takes_snapshot_first` |
| F7 | accept: `live-backup.sh` writes `.lco-fixture` with `mode=copy` into the copy only; L1's `--yes` run uses `LCO_TEST_MODE=1 LCO_LUTRIS_DATA_DIR=<copy>`; `LCO_LUTRIS_DATA_DIR` is ignored outside test mode; a `mode=copy` marker allows any game id (the id >= 900000 rule would otherwise make the run write nothing, found while fixing) | 4.9, 11 (L0, L1) | `core_policy_data_dir_ignored_outside_test_mode`, `core_policy_copy_marker_all_ids`, `live_backup_script_roundtrip` |
| F8 | accept (preferred option): the prompt is the app's confirmation window, kind `overwritten-resave`, system-raised and exempt from rule (d); Save again needs a real accept; it is the one window for a command-like key; added to the D34 and 7.1 lists | 4.4 (rule (d)), 6.2, 7.1, 7.2, D34 | `ui_overwritten_prompt_theme_cannot_answer`, `ui_properties_overwritten_prompt`, `core_yaml_watch_tick` |
| F9 | accept (first option): the exception names six calls and four dialog kinds (`Dialog.respond`, `Extensions.respond-consent`, `Extensions.set-enabled`, the moved `ext-consent`, `ext-remove`, extension action confirm and `host.ui.prompt` confirm, besides the three callbacks); the 7.1 table cells that said "no change" are corrected; API draft header and the `docs/api.md` change list follow | 1.1 (8), D52, 7 intro, 7.1, API draft | `ui_api11_dialog_respond_ignored_for_host_confirm`, `ui_api11_respond_consent_ignored`, `ui_api11_set_enabled_opens_consent`, `ui_api11_moved_dialogs_not_sent_to_theme` |
| v2-1 | accept: every Organize row shows an em dash when unset, the first A or step sets, X clears to unknown; Organize always lists every defined field and only Details hides empty ones; 6.12 corrected | 6.2 (table, new bullet), 6.12 | `ui_organize_clear_to_unknown` |
| v2-2 | accept: an uninstalled game (empty `configpath`) gets the extension-game treatment with the text "Not installed. Lutris has no settings file for this game yet."; no helper request, so no new error code | 6.2 | `ui_properties_uninstalled_game` |
| v2-3 | accept: group, facet and sort lists hold only fields with a known value; other fields appear in the rule editor marked "no data yet"; `play.sessions` is in no list until phase 10; `meta.*` does not exist in the registry in phase 4, and 5.3 and known gap 8 now agree | 5.3 (new registry rule), 6.7, 11 (gap 8), API draft | `rules_lists_only_fields_with_values`, `ui_group_modes_only_known_fields` |
| v2-4 | accept: 6.3 gets "New smart playlist" and "Open" rows and a sentence for playlist rename and delete; preset, playlist and custom field names use the D19 rules and the same five texts | 6.3, 6.7, 6.10 | `ui_name_rules_presets_playlists_fields` |
| v2-5 | accept: the claim is corrected (three real `SortMode` values); X is a fixed cycle of four (Name, Last played, Playtime, Installed on); other fields only in the panel; the label is "Installed on" | 5.7, 6.5, 6.7 | `ui_sort_x_cycle_fixed` |
| v2-6 | accept (first option): one toast "Filter cleared" with Undo when a non-empty filter, group or preset is cleared on leaving the library family | 6.5 | `ui_preset_cleared_toast_orbit_lbrb`, `ui_preset_cleared_on_leave` |
| v2-10 | **accept-changed.** Accepted: a used status is deleted in one window with "No status" as the only replacement (the picker is gone); the first three cut-list items of 12.4 are now declarative extension badges, the extension consent window and `cats restore --category`. **Not accepted: dropping the confirmation window for category, tag, preset and playlist deletes.** The reason: the window and the Undo guard different things (the window stops a wrong target or a call from a theme that is not the user's, which r20-AP-1 in this same round made a hard rule; Undo covers regret), a category delete also writes Lutris's own `pga.db`, and a 1.1 theme could otherwise delete with one call as it did in phase 3. The cost for the pad is one press (Cancel is the default, so Right then A, or a click). To keep the schedule safe, the windows for tag, preset and playlist deletes are item 4 of the cut list, with their Undo and the snapshot unchanged | 6.9, D34, 7.1, 12.4 | `ui_status_delete_default_no_status` (renamed), `ui_delete_confirm_theme_cannot_skip` |

**Notes found while fixing.** (1) The first text of 7.1 wrote `Actions.invoke-on("collection.rename", <id>, "")`, but the real signature is `(action, target kind, target id)`; the new calls use it correctly, and the older sentence in D52 showed the short form (revision 4 corrected D52, 7.1 and the API draft: the argument positions differ, so "the behaviour is the same" was wrong, r28-CA-9). (2) The F7 fix needed a second change that the finding did not name: the `Fixture` policy writes only game ids from 900000 up, so a restore on a copy of the real data would have written nothing; the `mode=copy` marker lifts that, and the policy refuses a root that resolves to the real Lutris folder. (3) Revision 3 fix 1 listed the tests `ui_identity_clear_takes_snapshot_first` and `ui_cats_restore_after_runner_change` by their old names in 14.1 and 14.3; they were renamed in place so the whole file uses one name for each.

---

## 15 Revision 4: the re-baseline on de0bbb8 (2026-11-23, label p4-m0-rebase)

Revisions 1 to 3 were written on 2026-11-21 against `phase3` at 3e41f80 and the hardening branches as they were then. Hardening rounds 1 and 2 changed the code a lot before they were merged (`phase3` at de0bbb8: `hub.rs` from 3,188 to 8,835 lines, a 20-step gate, goldens with strict regions, a host-drawn question box, the clean-up of reused ids switched off by default). Revision 4 re-reads the whole spec against that code.

What it did, in short (the table with evidence is section 12.6 of the spec):

* Branch `phase4` and the worktree `.worktrees/p4` were created from de0bbb8; the three spec files came over from branch `phase4-spec` (commit 0a99720); nothing else was taken from that branch.
* Every citation of a file, function, constant, make target, test or script was checked; line numbers were replaced by function names; the `h3-*` branch names were replaced by "hardening, merged".
* Work that hardening already did is marked done with its commit: the three-entry `TABS`, the host-drawn extension questions (`ConfirmScreen`, `ask_host`), the gate on `Dialog.respond(1)`, the runner out of the identity fingerprint, `.lco-fixture`, the daily and migration backups of state.db, the notice slot, the right-stick flag, the 20-step gate, golden strict regions, the isolation guards, the fixes of the ledger rows r6-SF-01, r10-WS-8, r12-BT-10 and r12-BT-15.
* Decisions that changed: D39 (the automatic clear of a reused id is off by default, so the default of the section 11 question changed and one point is open in 12.5); D53 and D75 (the runner-change rule is done, the rename witness is still to do); the count of 1.1 calls that change behaviour (six became three, 7.1); the cut list (the consent window is built).
* Work that moved: the Undo toast and the question-box extension are the ui agent's; the installer roots are the lutris agent's; `strict.txt` lines are themekit's; the glyph licence lines go to `NOTICE.md`.
* The agent split and the milestones were kept.
* Sections 13 and 14 moved here from the spec body (the body cited them only in its header).

### 15.1 Part 1 of revision 4: the user's report, the r28 medium findings, the deferred hardening rows, the Done-when line (2026-11-23, label p4-m0-findings-1)

Decisions: **fixed** = the spec body was changed, **answered differently** = with the reason, **later** = a phase and a reason, **obsolete / done** = the code at de0bbb8 already does it (cited). "Where" is a section of [phase4-spec.md](phase4-spec.md); "test" is an id of its section 10 (10.9 lists the ones added here).

**A. The user's report (2026-11-23: "how do you get games to be unhidden after hiding them? was that an oversight?").**

| id | decision | where | test |
|---|---|---|---|
| user-report 1: a way to the Hidden games from the main menu | fixed: rows `nav.hidden` ("Hidden games (n)", greyed at 0) and `nav.categories` in the core registry; nav roots for themes that declare them; tab-menu row "Manage categories"; Settings row stays | D16, 6.6, 6.3, 12.1 (ui, theme-base) | `ui_main_menu_hidden_row`, `ui_main_menu_categories_row`, `ui_nav_root_hidden_count`, `ui_collection_menu_rows`, `ui_drawn_main_menu_ways_in`, `golden:main-menu-ways-in`, `e2e_ways_in_pad` |
| user-report 2: the toast says where the game went | fixed: "<name> hidden. Find it in Main menu > Hidden games" with Undo (D35), ASCII on purpose, shown on every hide | 6.6 | `ui_hide_toast_says_where` |
| user-report 3: the menu closes after Hide or Unhide, focus moves to a neighbour | fixed: `close_layers` at once, then `Hub::refocus` (D82); game page and the "show hidden" case described | 6.6, 6.1 | `ui_hide_closes_menu_refocus` |
| user-report 4: e2e on the synthetic fixture | fixed: hide, it leaves All, open the view from the main menu, Unhide, back in All, menu closed, count right | 6.6, 10.2, 1.2 row 1h | `e2e_hidden_view_unhide`, `e2e_hidden_last_unhide`, `e2e_ways_in_pad` |
| r28-SK-2 (last hidden game unhidden) | fixed: the page **stays** on `empty` with Undo, no automatic pop; 6.0 rule 3 and 6.6 say the same | 6.6, 6.0 | `ui_hidden_last_unhide_stays_empty`, `e2e_hidden_last_unhide` |

**B. The r28 medium findings (all 23) and the r20 findings that were "partly" open.**

| id | decision | where | test |
|---|---|---|---|
| r28-CA-1 | fixed: command-like by effect (unoffered choice-with-entry values, every string option unless on the reviewed list that starts empty, the DLL selectors and engine on the fixed list); the types-only test is replaced by a table snapshot | 4.4, D34 | `helper_schema_walk_gate`, `ui_command_gate_walk`, `ui_command_gate_effect` |
| r28-CA-3 | fixed, premise corrected: the counter at de0bbb8 counts accept presses only (router hook fires on the press, releases and repeats never count) [verified]; rule (d) says so and keeps the value saved at close | 4.4 rule (d) | `ui_confirm_rule_d_pad_paths`, `confirm_key_unit_rule_d_counts_presses_only` |
| r28-CA-5 | done in hardening, spec aligned: `clean_display`, `MAX_LINE_CHARS` 200, `MAX_LINES` 12 and `fit_error` exist in `lco-ext/src/consent.rs`; the 120/8 of the finding are answered with these; the 300/6 own-words rule now cleans first and counts lines after | 4.4, 8.4, D69 | `ext_text_clean_then_cut`, `ext_consent_100kb_spawn_refused` |
| r28-CA-9 | fixed: `invoke-on(action, target kind, target id)` in D52, 7.1 and the draft; "the behaviour is the same" removed | D52, 7.1, 10.1 lints | `lint_invoke_on_args` |
| r28-CA-10 | fixed: the two callbacks had no handler in phase 3 [verified by grep]; they come alive in 1.2 | 7.1 table | `ui_api11_delete_collection_asks`, `ui_api11_rename_collection_opens_text_entry` |
| r28-SK-1 | fixed: see A | 6.6, 12.1 | `e2e_ways_in_pad` |
| r28-SK-3 | fixed: `picker-multi` Menu = done | 6.0 | `ui_hints_zones`, `ui_rules_value_shapes` |
| r28-SK-4 | fixed: Select and Guide columns, `home` and `game` rows (from the base screens), the two filter levels, the shelf header removed from 6.1 | 6.0, 6.1 | `ui_hints_zones`, `ui_zone_keys_table` |
| r28-SK-6 | fixed: Organize rows are form rows (one write and one Undo at Save); the game page path is write-at-once | 6.2 | `ui_organize_rows_are_form_rows`, `ui_organize_clear_to_unknown` |
| r28-RQ-1 | fixed: "a Steam game" is `store = 'steam'` or `runner = 'steam'`; `play_total_unknown` takes the store | 5.5, 12.1 | `rules_play_steam_uninstalled` |
| r28-RQ-5 | fixed: the Rust matcher fills `temp.search`; list, groups, facets and counts join it | 5.7 | `rules_counts_equal_list_len` (with a search) |
| r28-TG-1 | fixed: the risk ids are in 1.2 (rows 1g, 1i); `ids.py` reads 10.1, 10.2, 10.8 and 10.9; the lint fails on an id defined nowhere; `ids.exempt` | 10.1, 10.7, 10.9, 1.2 | `lint_test_ids_fails_on_undefined`, `lint_ids_reads_section_10` |
| r28-TG-3 | fixed: `helper-test` skips only while the helper file is not in the tree; an id list replaces the count floor | 10.7 | `helper_test_zero_match_fails` |
| r28-TG-5 | fixed: `lint_ui_no_db` scans all of `crates/lco-ui/src/**`; both lints have allow-lists with reasons | 10.1 lints | `lint_ui_no_db`, `lint_write_sites` |
| r28-TG-6 | done in hardening, spec aligned: `run-hidden.sh --clean-exit` exits 6 on a non-zero app status, used by the golden and e2e scripts [verified]; `e2e_lib_fails_on_rc` runs the real one | 10.2 script rules | `e2e_lib_fails_on_rc` |
| r28-TG-7 | fixed: the runner table, one runner per prefix; `golden_negative_control_*` are harness self-tests; helper tests have no docstrings | 10.7, 10.6 | `run_id_zero_match_fails` |
| r28-TG-8 | fixed: `bench` second to last, with a wait for an idle machine before exit 75 | 10.7, 9 | `bench_filter_unmatched_exits_2` |
| r28-TG-11 | fixed: `LCO Round Delete` is made and deleted in the round, nothing of the user's is touched, the restore runs on a second copy after the delete | 11 (L1) | `live_*` (not a gate test) |
| r28-TG-12 | fixed: `ident.rs` in `lco-base`, the `ui-seam` branch, the confirm layer in M1 with `pending` goldens on partial gates, merge order changed | 12.1 | `theme_api_merge_compiles`, `probe_themes_render` |
| r28-TG-14 | fixed: injection points and exact assertions for the verify failure and the three journal cases; a clock parameter and a test for the 250 ms abort | 4.4, 5.4, 10.1 | `helper_verify_failure_restores`, `helper_journal_kill_before_write`, `helper_journal_kill_after_write`, `helper_journal_interrupted`, `rules_query_abort_250ms` |
| r28-LD-4 | fixed: a script drives real Lutris code to make the rows, the Rust scan reads them; the runner change step is in L2 | 11, 12.1 (lutris) | `it_identity_real_lutris` |
| r28-LD-6 | fixed: one predicate, `test_mode(args)`; the real folder from the passwd home | 4.9 | `core_policy_testmode_predicate`, `core_policy_fixture_home_allowed` |
| r28-RQ-8, RQ-9, TG-9, TG-16, TG-17, LD-3, LD-5, LD-7 (low, done because they close a "partly" r20 finding) | fixed: `v.lutris_id` and a valid example; `contains` and `starts_with` value flows; the `ui_drawn_*` spike in M0 with the replacement ids; the guard import position; the argv tail by `shlex`; the uninstalled game gated on `installed = 0` with `not-installed`; the way back from L0; restore ignores retired identities | 5.1, 5.4, 6.10, 10.1, 4.4, 11, 4.8 | `ui_rules_value_shapes`, `helper_not_installed_refused`, `ui_cats_restore_ignores_retired` |
| r20-AP-3 | closed by r28-CA-1 | 4.4 | see CA-1 |
| r20-DW-1 | partly: r28-LD-4 and LD-7 done; **r28-LD-1 (content guard for a replaced pga.db) and the "no Undo for the clear" are left** (the clear is off by default, D39) | 4.7 | `it_identity_real_lutris` |
| r20-DW-5 | left: needs r28-LD-8 (one owner for the state.db migration) | 4.6 | |
| r20-RS-3 | later: Never played for Steam games and genre playlists need phase 5 sources; disclosed in section 11, gap 8, and the rule editor says how many | 5.5, 11 | `rules_play_steam_note_count`, `ui_playlist_empty_steam_note` |
| r20-RS-5 | closed by r28-TG-17 (the argv tail); r28-SK-7 is not in the ledger | 10.2 | `e2e_properties_launch_options` |
| r20-RL-1 | closed by r28-RQ-5 | 5.7 | `rules_facet_counts_own_filter_removed` |
| r20-RL-2 | later: genre and list fields need phase 5; **r28-RQ-3 (the set SQL) is left** | 5.2 | |
| r20-RL-3 | closed by r28-RQ-8 | 5.4 | `rules_stale_cats_unknown` |
| r20-RL-6 | left: needs r28-RQ-6 (one text matching) | D44 | |
| r20-RL-9 | closed by r28-RQ-9 | 6.10 | `ui_rules_value_shapes` |
| r20-SK-6 | closed by r28-SK-4 | 6.0 | `ui_zone_keys_table` |
| r20-TT-1 | closed by r28-TG-1, TG-3, TG-7 | 10.7 | `lint_test_ids_fails_on_undefined` |
| r20-TT-2 | closed by r28-TG-16 | 4.9 | `helper_tests_refuse_real_home` |
| r20-TT-7 | closed by r28-TG-8 | 9, 10.7 | `bench_rules_5000` |
| r20-TT-9 | left: needs r28-TG-10 (the round-trip test and the manual check) | 10.1 | |
| r20-TT-12 | closed by r28-TG-17 | 10.2 | `e2e_properties_launch_options` |
| r20-TT-13 | closed by r28-TG-9 | 10.1 | `ui_drawn_tabs` |
| r20-TT-19 | closed by r28-TG-11 and LD-5 | 11 | |

**C. The hardening rows deferred to phase 4** are in section 3.7 of the spec, one row per id with the decision (built, answered differently, later with a phase, done), the owner and the test: r4-SD-1, r3-RM-8, r4-TA-6, r10-AN-6, r12-HW-11, PLAN line 22, T-3, p3-api-6, p3-api-10, r5-EP-12, r27-DM-4, r27-DM-11, r27-DM-12, r27-DM-2, r22-CC-8, r22-AW-2, r21-HB-3, r24-HX-9, r24-HX-5, r13-XT-10, r6-SE-15, r24-HX-13, r24-HX-8, r24-HX-10, r24-HX-12, r13-XW-3, r21-HB-2, r13-XW-8, r12-TM-11.

**D. PLAN "Done when 4"** is now one exact text in 12.3 (items (a) to (i), each naming an item of 10.5), and 10.5 has a ninth item that makes the two agree; the old "labelled Lutris's" sentence is gone from the text to apply.

**Not reached in part 1 (all of it is done in 15.2):** the r28 medium list is complete. Left open from the low and the r20 follow-ups: r28-LD-1, LD-8, RQ-3, RQ-6, TG-10, and the low ids of `m0-spec-findings.txt` that are not named above (r28-CA-2, 4, 6, 7, 8, 11 to 13; SK-8 to 10; RQ-2, 4, 7, 10, 11; TG-2, 4, 13, 15, 17 (done), 18, 19; LD-1, 2, 5 (done), 8; r20-AP-5, DW-6, RL-12, RL-13, TT-3).

### 15.2 Part 2 of revision 4: the open medium follow-ups, all the low findings, the consistency pass (2026-11-23, label p4-m0-findings-2)

Same words as 15.1: **fixed** = the body was changed, **answered differently** = with the reason, **later** = a phase and a reason, **obsolete / done** = already so (cited). "Where" is a section of [phase4-spec.md](phase4-spec.md); "test" is an id of its section 10 (10.9 lists the ids added here). Statuses are the ones of the ledger as it was closed after round 30. The ids that 15.1 already settles (r28-RQ-8, RQ-9, TG-9, TG-16, TG-17, LD-3, LD-5, LD-7) are not repeated. **Not verified by running:** nothing in this pass was run except `scripts/check-docs.py --strict` and `scripts/check-secrets.py`; every test named is a test to be written, and every code fact is marked with how it was read.

**A. The medium findings that part 1 left "partly".**

| id | decision | where | test |
|---|---|---|---|
| r20-DW-5 | fixed with r28-LD-8: `app.lock` is the one owner of the state.db schema; `StateDb::open` migrates, recovers or creates only while this process holds it (a process-wide flag, switched on by ui's first commit so the partial gates stay green between the data and ui merges); the extension host lock only says who runs extensions; `lco-ext` and `cats restore` never migrate | 4.6, 4.2, 12.1 (data, ui), D70, 12.2 | `state_open_requires_app_lock`, `ext_cli_never_migrates`, `app_migrates_while_host_lock_held`, `lint_state_open_callers` |
| r20-RL-2 | fixed (the SQL half) with r28-RQ-3; genre filtering and grouping itself stays later: phase 5 gives the fields (D76, gap 8) | 5.3, 5.4 | `rules_set_field_genre` |
| r20-RL-6 | closed by r28-RQ-6 | D44 | `rules_name_ops_fold_vs_exact` |
| r20-TT-9 | closed by r28-TG-10 | 10.1, 10.5 item 3, 11 | `helper_lutris_save_roundtrip_expected_diff` |
| r20-DW-1 (remainder) | fixed with r28-LD-1 (the content guard and the two-load rule). **Answered differently for "no Undo for the clear":** the clear is off by default (D39); its snapshot and `cats restore` are the way back, and the guard now stops a restore from being read as mass id reuse | 4.7 | `identity_mass_reuse_guard`, `ui_identity_clear_waits_two_loads` |

**B. The low findings.**

| id | decision | where | test |
|---|---|---|---|
| r20-AP-5 | obsolete (r28 history: D67 removed `DialogSpec.axis` and the diff rows from the draft; the confirmation is the app's) | 7.1 | none |
| r20-DW-6 | closed: 4.9 (part of revision 3) keeps demo, `--script` and test runs off the real files, and LD-8 closes the migration half | 4.9, 4.6 | `demo_leaves_state_db_untouched`, `state_open_requires_app_lock` |
| r20-RL-12 | closed by r28-RQ-10 | 5.4, 9 | `bench_rules_5000` cases `play_build_with_queries_arriving`, `play_field_build` |
| r20-RL-13 | closed by r28-RQ-5 (part 1) and RQ-4 | 5.7 | `rules_counts_equal_list_len` |
| r20-TT-3 | closed by r28-TG-5 (part 1) | 9, 10.1 | `lint_ui_no_db`, `ui_never_blocks_on_locked_db` |
| r28-CA-2 | fixed: a click answers only 600 ms after the window drew, after the pointer moved onto the button, and with a press that began after the draw | 4.4 rule (c), D57 | `ui_confirm_pointer_click`, `ui_confirm_hostile_double_click` |
| r28-CA-4 | fixed: focus moves need a fresh press and are ignored in the first 300 ms; an accept is ignored for 300 ms after any direction input | 4.4 rules (a), (b) | `confirm_key_unit_held_direction` |
| r28-CA-6 | fixed: rows are escaped and cut at 300 characters, the action button waits for the last row to be scrolled into view, font size and radius are clamped, focus contrast is checked (r22-HC-2) | 4.4 | `ui_confirm_rows_escaped_and_capped`, `ui_confirm_action_needs_scroll`, `ui_confirm_style_clamped` |
| r28-CA-7 | fixed: the chord check runs before the confirm check; panic, safe mode, theme swap and reload close the window as Cancel | 4.4 | `ui_confirm_closed_by_safe_mode`, `ui_confirm_panic_chord_still_fires` |
| r28-CA-8 | fixed: an extension's settings form is gated by the declared setting type (`path` and unknown types), never by the name | 4.4, 7.1 | `ext_settings_command_like_by_kind` |
| r28-CA-11 | fixed: every count of changed calls is gone ("the rows marked Yes"); the draft header says the same; `Extensions.respond-consent` is a pin test (it already does nothing at de0bbb8) | 7.1, 12.3, API draft | `ui_api11_*` |
| r28-CA-12 | fixed: every new callback has a line with its meaning and handler; `toggle-facet` is kept for 1.1 themes (two-state, no handler at de0bbb8 [verified by grep]). **Later in this workflow:** the merge of the draft into a copy of the current `api.slint` is the contracts agent's next task, not done here | 7.1, API draft | `ui_api11_toggle_facet_two_state`, `ui_api12_callbacks_have_handlers`, `theme_api_merge_compiles` |
| r28-CA-13 | fixed: the cut-list item is deleted, "never cut: the window for every delete" | 12.4 | `ui_delete_confirm_theme_cannot_skip` |
| r28-SK-8 | fixed, and the user is asked: the text chip stays on the hovered tile, the glyph is an extra next to it, the art is a cut line; the question and its default are in section 11 | 6.5, 11, 12.1, 12.3, 12.4 | `ui_runner_glyph_fallback_chip`, `golden:library-focus-wine`, `golden:library-focus-chip` |
| r28-SK-9 | fixed: pending undos are a list of three, newest first, each with its own 10 s; where a menu holds only Undo rows the newest is focused (Undo restores a state the user had, it needs no confirmation); `undo:<token>` ids | 6.0 rule 5, D35, 7.1 | `ui_undo_two_edits_in_10s`, `ui_undo_menu_focus_rules` |
| r28-SK-10 | fixed: the probe binds Y to nothing in the Hidden zone (Y is search there); the look's own Y for Unhide is not used | D50, 7.4, 7.3 | `probe_input_contract` |
| r28-RQ-2 | fixed: `t_game_gen` moves only when the hash of `(game_key, runner, store)` changes, so Hide and Favourite never rebuild `t_play` | 5.4 | `rules_play_gen_stable_on_flag_write`, `bench_rules_5000` case `play_rule_after_favourite` |
| r28-RQ-3 | fixed: a set field is known only as a valid array of at most 50 text members of at most 200 characters, decided in the INSERT; `known` is `v_text IS NOT NULL` | 5.4, 5.3 | `rules_set_field_genre` (two more games) |
| r28-RQ-4 | fixed: the Tags and Categories facets have no Unknown row | 5.7 | `rules_facet_unknown_or_range` |
| r28-RQ-6 | fixed: the user-visible differences between rule `contains` and search are listed once; `eq` and `in` are byte-exact; the editor offers `contains` and `starts_with` for the name | D44, 12.3 (README) | `rules_name_ops_fold_vs_exact` |
| r28-RQ-7 | fixed: a `bak-fold-` copy first, unparsable rules left alone, console twins get their registry id, one toast, a failure does not stop the start | 4.2, 0005 comment | `migrate_fold_rerun_backup_first`, `migrate_fold_rerun_skips_unparsable_rule`, `migrate_fold_rerun_console_twin_suffix`, `migrate_fold_rerun_failure_starts` |
| r28-RQ-10 | fixed: a table build is not cancelled by newer requests and is outside the 250 ms abort; own limit 2 s [unverified until measured] | 5.4, 9 | `bench_rules_5000` cases `play_build_with_queries_arriving`, `play_field_build` |
| r28-RQ-11 | fixed: every delete window counts the presets, playlists and badge rules that use the item; a playlist with a missing node is marked "Needs attention" | 4.4 | `ui_delete_window_counts_users`, `ui_playlist_missing_marked` |
| r28-TG-2 | fixed: part 1 listed the two `core_policy_*` ids in 10.9; the owner of every such id is the agent of its prefix, named in `tests/gate/owners.txt` | 10.9 | `lint_test_ids_fails_on_undefined` |
| r28-TG-4 | fixed: `tests/gate/partial.txt` adds the existing steps a merge can break; `KEEP_GOING=1` for both gates | 10.7 | `lint_check_partial_steps_by_merge` |
| r28-TG-10 | fixed: the test is a Lutris-save round trip against hand-written expected files; the manual check M1 has a minimum, a name and a place before L2 | 10.1, 10.5 item 3, 11 | `helper_lutris_save_roundtrip_expected_diff` |
| r28-TG-13 | fixed: one owner row per shared file and who rebases on whom; files that had no owner are listed | 12.1 | `lint_test_ids_fails_on_undefined` (owners.txt) |
| r28-TG-15 | fixed: no nested make; `make -n check-partial` and the `ids` step alone on a fake logs folder | 10.8 | `lint_check_partial_runs_without_ids` |
| r28-TG-18 | fixed: a table of the open hardening items phase 4 relies on, each "built", "fix first", "not needed" or "later", and the lead re-reads it at the start of M0. The statuses are from the ledger, not re-read in the code | 12.5, 12.1 (M0) | none (a review table) |
| r28-TG-19 | fixed: the prerequisite (`h3-docs` is merged) and the strings `lint_docs_phase4` checks are named and were found by grep in the tree. **No finding with the id F08 was found** in the ledger or the reports, so the part about "the F08 finding" is not answered | 12.3 | `lint_docs_phase4` |
| r28-LD-1 | fixed, narrower than the finding: `mass_reuse` (3 rows and 25 %) sets no `cats_stale`, skips the reconcile and shows one notice; the automatic clear needs two loads. Keys are still minted (a game needs a key to be shown), the retired keys are not re-bound. `check_signature` is no longer called a restore guard | 4.7, 4.5 | `identity_mass_reuse_guard`, `ui_identity_clear_waits_two_loads` |
| r28-LD-2 | fixed: Remove and Delete check `name = ?lutris_name` inside the transaction | 4.3 | `core_cat_remove_delete_precondition_name` |
| r28-LD-8 | fixed: see r20-DW-5 | 4.6 | `state_open_requires_app_lock`, `ext_cli_never_migrates`, `app_migrates_while_host_lock_held` |

**C. The consistency pass (whole spec and the API draft).** Method: scripts over the spec text (ids against the sections the id check reads, prefixes against the runner table, golden names against the lists of 10.3, zone, route and layer names, callbacks against `themes/lco/api.slint` and the draft, file paths against 12.1 and the tree), and a read of 12.1, 10.6, 10.7 and 12.4.

| id | what was inconsistent | change | where |
|---|---|---|---|
| CONSISTENCY-1 | 12.4 said 26 base-only goldens; 10.3 and 12.1 list 27 (counted) | 26 (recounted in p4-m0-critic-9: `library-tabs` plus 25 more names; 27 was wrong) | 12.4 |
| CONSISTENCY-2 | the ids `check_partial_*` had no runner row, and `run_id_zero_match_fails`, `helper_test_zero_match_fails`, `bench_filter_unmatched_exits_2` carried the prefix of a unittest or bench runner while being gate self-tests | renamed to `lint_check_partial_*`; one runner row for the three self-tests by exact name | 10.7, 10.8 |
| CONSISTENCY-3 | ids named only in sections 4 to 6 (`core_policy_testmode_predicate`, `rules_query_abort_250ms`, `ui_confirm_rule_d_pad_paths`, `theme_confirm_palette_contrast`) were in none of the sections the id check reads; `check_signature` and the live id were not exempt | listed in 10.9 and `ids.exempt` | 10.9 |
| CONSISTENCY-4 | `tests/lutris_flags.py` does not exist; the file is `crates/lco-core/tests/lutris_flags.py` | path fixed | 4.9, 10.1 |
| CONSISTENCY-5 | files with no owner in 12.1 (`tests/e2e/phase4.sh`, `tests/helper-test.sh`, `tests/gate/partial.txt`, `tests/integration-core/*`, `scripts/check-real-ymls.sh`, `docs/rules-examples.md`, `docs/themes/guide.md`, `crates/lco-state/src/applock.rs`) and files with two (`main.rs`, `manifest.rs`, `host.rs`) | the shared-files table | 12.1 |
| CONSISTENCY-6 | D35 and the menu table said the Undo row is never focused, 6.0 rule 3 and the tests say Menu then A in the `empty` zone undoes; "one-row menu" and "the last row" were used with a list of undos | one rule (6.0 rule 5); wording and the draft comments aligned | D35, 6.0, 6.1, 6.6, 6.7, 7.1, draft |
| CONSISTENCY-7 | "confirm layer" and `ConfirmLayer` for what is `ConfirmScreen` | "confirmation window" | 4.4, 6.2 |
| CONSISTENCY-8 | counts of changed 1.1 calls (three, five, six) in 7.1, 12.3 and the draft header | counts removed | 7.1, 12.3, draft |
| CONSISTENCY-9 | the click rule ("after 300 ms") was written in six places | one rule, 4.4 (c); the others point at it | D34, D57, the 3.5 row of D67, 10.1, 12.5 |
| CONSISTENCY-10 | who migrates state.db: "the host lock owner" in four places, "app.lock" in two | `app.lock`, once in 4.6, the others point at it; merge order made safe (the check is off until ui's first commit) | 4.2, 4.6, 12.1, 12.2 |
| CONSISTENCY-11 | the set-field "unknown" rule was in D76, 5.2, 5.3, the SQL and the test, and the SQL did not match | one rule in the INSERT | 5.3, 5.4 |
| CONSISTENCY-12 | runner glyph "not the chip" in 6.5, 12.1, 12.3, the Done-when text, 10.5 and Q-17 | all say "glyph beside the chip" | 6.5, 10.5, 12.1, 12.3 |
| CONSISTENCY-13 | the cut list numbers were quoted as "cut line 5" in 3.5 | renumbered | 3.5, 12.4 |
| CONSISTENCY-14 | milestones: the data merge would have changed `StateDb::open` for callers that merge later (ext, ui); no other step needed a later one (read: gate, base, ui-seam, themekit, lutris, data, rules, ext, theme-base, ui, e2e) | see CONSISTENCY-10 | 12.1 |

Checked and found consistent: zone names (6.0, 7.1, the draft), the 17 probe states and the golden names used in tests, the callback names of the spec against `api.slint` and the draft (a script; same-line declarations read by hand), route and layer names, the prefixes of every id of 1.2, 3.4 and section 10 against 10.6 and 10.7. **Not checked:** the other sections' text against the code (done in 12.6 for de0bbb8), and the merge of the draft into `api.slint` (the contracts agent).

## 15.3 Review 1 of revision 4: the confirmed findings of the M0 contracts (2026-11-23, label p4-m0-fix-1)

Round 1 of the review of the phase 4 spec revision 4 and the M0 contracts. Every finding below survived three refuters. Words as in 15.1: **fixed** = the body was changed (and the code, where the finding was about code). "Test" is an id of section 10 (10.9 lists the new ones) or a unit test named in the row. The body of [phase4-spec.md](phase4-spec.md) is the source of truth; this table never overrides it. Code and API changed by this review: `themes/lco/api.slint` (`Field` loses `editable` and `edit-id`, `Library.edit-field` is gone, `FormRow.unset`, `Rules.edit-sort()` and `Rules.edit-limit()` replace `set-sort` and `set-limit`, the `Dialog.respond` comment), the mirrors and events, `themes/_golden-api12` (regenerated), `docs/themes/api-reference.md`, `crates/lco-base` (play predicate, `CustomKind` and `CustomFieldDef`, the ignored stub test removed), `tests/fixture/build_fixture.py` and `tests/bench/isolate-guard-test.sh` (`keep=1`), `PLAN.md` (phase 5 row and Done-when 5). 42 new callbacks (was 43) and 86 new struct members (was 87).

| id | outcome | what changed | test |
|---|---|---|---|
| p4-m0-rv1-requests-1 | fixed | A click target on the bottom bar's "Main menu" group (theme-base, base and probes) is a way in; toast action noted as not clickable; keyboard and pointer e2e; 10.5 item 2 asks for all three devices (1.2 row 1h, 6.6, 10.5, 12.1) | `e2e_ways_in_keyboard`, `e2e_ways_in_pointer`, `ui_ways_in_pointer`, `probe_input_contract` |
| p4-m0-rv1-requests-2 | fixed | Genre as a rule, group and facet field is owned by phase 5: PLAN phase 5 row and Done-when 5, 1.3, D76, 8.1 and known gap 8 agree; the set path of the compiler is built and tested in phase 4 on a test registry | `rules_set_field_genre` (phase 4); the genre fixture test of Done-when 5 (phase 5) |
| p4-m0-rv1-requests-3 | fixed | `t_play.last_played` and `played` are masked for a Steam game like the total (only source `steam` counts); the Lutris start shows as "Last started in Lutris: <date>" and orders Recent; recipes, gap 8 and Done-when (g) say so (5.5, 5.3, 11, 12.3) | `rules_play_recipes` (Steam game with an old Lutris date, one with only a console session, one with a `steam` row), `masking_covers_the_date_and_played_too` (lco-base) |
| p4-m0-rv1-requests-4 | fixed | `sort_games` and `Library::visible` use the unknown-playtime predicate (unknown last in both directions) until the registry sort replaces them (5.7, 12.1 rules row) | `core_sort_playtime_steam_unknown_last`, `rules_sort_steam_unknown_last` |
| p4-m0-rv1-requests-5 | fixed | `play_total_unknown` takes the `play.source` of the total; for a Steam game only `steam` counts (code in `crates/lco-base/src/play.rs`, 5.5, record M0-8). One refuter said it is latent in phase 4: kept, because it is a contract and costs one function | `another_source_never_stands_in_for_steam`, `only_the_steam_source_makes_a_steam_game_known` (lco-base), `rules_play_recipes` |
| p4-m0-rv1-code-2 | fixed | `lint_no_ignore` works from `tests/lint/ignore.allow` (a line per file: the script that runs it and the gate step); the M0 stub's ignored test is removed; the ids of an ignored test are read from their step's log (10.1 Baselines, 10.7) | `lint_no_ignore`, `lint_no_ignore_fails_on_ignore` |
| p4-m0-rv1-code-3 | fixed | `lco-ui` stays a binary crate: `crate::testkit::key` replaces the crate path, the lco-ui benches are `lutris-console --bench` run by `tests/bench/ui-bench.sh`, the `e2e` cargo feature makes the testing backend a normal dependency (9, 10.6, 10.7) | `bench_open_library`, `bench_ui_5000`, `bench_ui_apply_5000` |
| p4-m0-rv1-code-4 | fixed | `CustomKind` and `CustomFieldDef` moved to `lco-base::fields` (real code); data's `custom_field_defs()` returns them; rules' fixtures apply 0001 to 0005 through plain SQL until the runner merges (5.3, 12.1 M1) | `a_custom_field_def_is_plain_data` (lco-base) |
| p4-m0-rv1-code-6 | fixed | `identities()` selects no `slug`; `IdentityRow` has none either (12.1 data row, 4.8) | none (doc) |
| p4-m0-rv1-code-7 | fixed | `lint_one_witness` is written for the Rust forms (`rsplit('-')`, `rsplitn(2, '-')`, `rsplit_once('-')`, the fingerprint strings) with an allow file; the "private suffix copy" wording is gone (4.7, 10.9, 12.1) | `lint_one_witness` |
| p4-m0-rv1-code-8 | fixed | 12.1 file table: a crate's `Cargo.toml` belongs to its owner (rules and lutris add the one `lco-base` line to `lco-core`), the workspace `Cargo.toml` and `Cargo.lock` to the integrator (regenerated after each merge), the record, the history and the API draft to the lead. One refuter called it a mechanical merge step; the rule costs one table row | none (doc) |
| p4-m0-rv1-code-10 | fixed | `t_game` uses `COALESCE(g.installed,0)` for the filter and the column; the fixture gets a NULL row (5.4) | `rules_installed_false_lists_uninstalled` (superseded by `rules_uninstalled_kept_not_listed`, review 3 and R3-1) |
| p4-m0-rv1-safety-3 | fixed | L1 restore step rewritten: real dry run lists the two links; L0b gets the category back with one link by hand and the restore must bring one link (11) | `live_lutris_sees_changes` (live) |
| p4-m0-rv1-safety-4 | fixed | `scripts/live-restore.sh` (refuses while the console or Lutris runs, moves stale sidecars aside, file by file, checks the hashes); `cats restore` first and the playtime-loss warning; the safety copy's marker carries `keep=1` and `build_fixture.py --force` refuses it (code and `isolate-guard-test.sh` changed) (11 L0, 4.8) | `live_restore_script_roundtrip`, `isolate-guard-test.sh` (`make run-hidden-test`) |
| p4-m0-rv1-safety-5 | fixed | Restore step 5 no longer allows a missing current file; step 4 refuses it with `not-installed` (4.4) | `helper_restore_missing_yml_refused` |
| p4-m0-rv1-safety-6 | fixed | The rename-merge begins with the id-and-name precondition on both categories (4.3) | `core_cat_remove_delete_precondition_name` (extended to the merge) |
| p4-m0-rv1-safety-7 | fixed | Under `mass_reuse` the replaced identities are marked `missing` and not retired, so the original rows re-claim them (4.7). The mechanism is read in `identity.rs` (rule 2 takes a not-retired identity by fingerprint; the unique index is on active rows) but not run; one refuter called it deliberate | `identity_mass_reuse_guard`, `identity_mass_reuse_roundtrip` ([unverified] until it runs) |
| p4-m0-rv1-safety-8 | fixed | 4.8 row "A migration fails" rewritten: no run-on-v4 mode, state unavailable, organizing writers off, the notice, the `.bak-v4` named in the log, retry at the next start; the exact surviving set is pinned by the test | `app_migration_failure_state_off` |
| p4-m0-rv1-safety-9 | fixed | `bak-v` and `bak-fold-` copies use the `VACUUM INTO` helper and a failed copy aborts the migration (4.2). One refuter called it unreachable under `app.lock`; kept, because the copy is the one that protects the `tag` rewrite | `migrate_backup_with_held_reader` |
| p4-m0-rv1-safety-11 | fixed | (a) the helper opens pga.db `mode=ro` and refuses a missing file; (b) the refusals of step 7 run before the backup (new step 5c); (c) `it_identity_real_lutris` runs in `isolate.sh` and checks HOME and `XDG_*` before the first Lutris import; (d) the safety copy's `keep=1` marker; (e) `LCO_LIVE_GAME_ID` guard on the Real policy | `helper_pga_missing_not_created`, `helper_refused_save_makes_no_backup`, `core_policy_live_game_guard`, `it_identity_real_lutris` |
| p4-m0-rv1-ux-1 | fixed | The guard's index map: Cancel 0, Save 1, Discard 2 (two-button form: Discard is 1); index 2 is gated like 1; Save closes the guard before the confirmation window; `api.slint` `Dialog.respond` comment says it (7.1, 6.2) | `ui_guard_answer_map` |
| p4-m0-rv1-ux-2 | fixed | Sort and Limit have pad flows: `Rules.set-sort(string)` and `Rules.set-limit(int)` became `edit-sort()` and `edit-limit()` (API and mirrors changed); A on a group row steps its mode; the Save row; the A column of `rule-tree` (6.10, 6.0, 7.1) | `ui_rules_sort_limit_pad`, `ui_rules_group_row_a_steps_mode` |
| p4-m0-rv1-ux-3 | fixed | A right-click on a form route is never Save: it opens the pair menu on a pair row and does nothing elsewhere; the keyboard ContextMenu, F10 and Shift+F10 stay Menu, so Save on a form (D42), and the hint says so (6, D43, 6.0). One refuter held that F10 as Save is by design: it is kept | `ui_form_right_click_never_saves`, `probe_input_contract` |
| p4-m0-rv1-ux-4 | fixed | `FormRow.unset` added (API, mirror, golden members, mock exception list, guide); rating scale 0 to 10 step 1; A on an unset rating sets 1 (6.2, 7.1) | `ui_organize_clear_to_unknown`, `golden:properties-organize`, `golden_members` tests |
| p4-m0-rv1-ux-5 | fixed | The write-at-once Organize surface on the game page is cut: `Field.editable`, `Field.edit-id` and `Library.edit-field` removed from the API, listed in 1.3; 6.2, 6.12 and 7.2 say Organize is edited in Properties only | `golden_members` tests, `ui_api12_callbacks_have_handlers` |
| p4-m0-rv1-ux-6 | fixed | The library family now includes `search` and `categories` with params `rules:*`; Save as playlist copies the filter and clears nothing (6.5, draft) | `ui_filter_kept_over_search_and_editor`, `ui_preset_cleared_on_leave` |
| p4-m0-rv1-ux-7 | fixed | On a look with `Nav.roots` LB/RB drive the roots in every zone that says previous or next tab or six tiles; `hints_for` gets the `lb_rb_roots` fact and the hint text changes (6.0) | `ui_hints_lb_rb_roots_look`, `probe_input_contract` |
| p4-m0-rv1-ux-8 | fixed | Silver Blades: Menu then A unhides, Y stays search, X stays sort (no X binding for the menu); 7.4 cells and intro agree with D50 | `probe_input_contract` |
| p4-m0-rv1-ux-9 | fixed | One focus rule for every other list (next row, else last, else the zone's first or New row; stable row order across rewrites; a disabled Save row passes the focus up); one refuter said the theme's clamp already does it, and the rule now says so and has tests (6.0) | `ui_focus_after_manage_delete`, `ui_focus_after_rule_delete`, `ui_focus_after_pair_remove`, `ui_focus_after_preset_delete`, `ui_focus_save_row_disabled` |
| p4-m0-rv1-ux-10 | fixed | New zones `filter-oneof` (Sort and Group lists, Left/Right flips direction) and `filter-range` (the stepper); chips are pointer only and X on the facet row is the pad's way; the Save as playlist row is in `filter-sections`; twelve zone names in 7.1, the draft and the guide (6.0, 6.7) | `ui_hints_zones` |
| p4-m0-rv1-ux-11 | fixed | Up from `empty` on the Library enters `top`; the empty-category text points at All and Add to category (6.0, 6.3, 6.5) | `ui_empty_up_enters_top` |
| p4-m0-rv1-ux-12 | fixed | The expiry of a pending undo rebuilds the hints once; no polling timer (7.1) | `ui_hint_undo_expires` |
| p4-m0-rv1-ux-13 | fixed | In a form-owned picker `form:organize:<row>` Menu accepts the set and B discards it; the game menu's pickers keep write-at-once (6.0) | `ui_picker_form_owned_b_discards` |
| p4-m0-rv1-ux-15 | fixed | The Hidden row of the Categories page is always shown (greyed at 0); 6.5 says a gone-in-Lutris row is not a tab or tile but is a row on the Categories page. The first half of the finding read 6.5's tab text as a page text; the wording is clearer now (6.3, 6.5) | none (doc) |
| p4-m0-rv1-ux-16 | fixed | `hidden` removed from the Grouping row of 7.2 (D77) | none (doc) |
| p4-m0-rv1-ux-17 | fixed | Row 1g says which Save it means: in the confirmation window Right or Tab, then a non-repeat Return (4.4 rule a); on the form, Down to the Save row then Return, or the Menu key. One refuter was right that the old line meant the window; the line was ambiguous and is now explicit | `e2e_confirm_real_keyboard` |
| p4-m0-rv1-tests-1 | fixed | Baseline allow files for the four lints that are red on the tree (`ignore`, `sql_format`, `write_sites`, `ui_no_db`): seeded from the tree, a stale line also fails, the ui agent's commits remove theirs (10.1) | `lint_no_ignore`, `lint_no_sql_format`, `lint_write_sites`, `lint_ui_no_db` |
| p4-m0-rv1-tests-2 | fixed | One mechanism: `core_*` run in plain `cargo test` on an in-process database; the ones that need a fixture or Lutris are ignored with an `ignore.allow` line and read from their step's log (10.1, 10.7) | `ids` step, `it_cat_lutris_readback` |
| p4-m0-rv1-tests-3 | fixed | Same decision as code-3 (binary crate, `--bench`, `crate::testkit::key`) | `bench_open_library` |
| p4-m0-rv1-tests-4 | fixed | `it_identity_real_lutris` added to the exception of the cargo row and to the script row of the 10.7 table | `it_identity_real_lutris` |
| p4-m0-rv1-tests-5 | fixed | 10.7 has a table of lint script to ids; `make lint` runs every script and fails on a `lint_*` id with no row | `lint_test_ids` |
| p4-m0-rv1-tests-7 | fixed | Each id that named a test under another name says rename (the two backup tests, `attach_pga_is_read_only` to `state_attach_pga_read_only`) or new pin test (`core_flag_*`, the two runner identity tests); `core_ro_attach` is dropped (10.1) | `core_backup_*`, `state_attach_pga_read_only`, `core_flag_favorite`, `core_flag_hidden`, `identity_runner_change_keeps_key`, `identity_reinstall_other_runner_keeps_key` |
| p4-m0-rv1-tests-8 | fixed | The M0 spike also covers the winit path (one element read by label, one pointer press, one key through the adapter); the `e2e` feature named; 12.5 lists which id replaces which if the spike fails. One refuter said it was already partly handled; the decision point and replacements were missing | `e2e_pointer_hover_runner_icon`, `e2e_pointer_right_click_menu`, `e2e_confirm_real_keyboard` (decided by the spike) |
| p4-m0-rv1-tests-9 | fixed | 10.2 says which keys go through the compositor: only `e2e_confirm_real_keyboard`; `e2e_context_menu_keyboard` sends keys in process, and the normaliser sits in `Hub::host_key`, so it is exercised | `e2e_context_menu_keyboard`, `ui_menu_key_normalise` |
| p4-m0-rv1-tests-10 | fixed | `make golden` and `make golden-real` run `--self-test all` first; `ids.py` expands the negative-control ids from the `without` keys of the state files | `lint_ids_expands_negative_controls`, `golden_every_region_has_control` |
| p4-m0-rv1-tests-11 | fixed | `lockdb.py` prints `locked` and releases on a signal file; each toast is named; the 8 ms and 100 ms checks are benches and the unit tests assert order; goldens end with `wait settle` and run with ReducedMotion (10.2, 10.1, 10.3) | `e2e_locked_db_hide`, `e2e_locked_db_keys_stay_live`, `ui_never_blocks_on_locked_db`, `ui_hide_not_blocked_by_properties_save`, `golden_twice_in_make` |

### 15.3 part 2: review 2 of revision 4, the confirmed findings (2026-11-23, label p4-m0-fix-2)

Round 2 of the review of the phase 4 spec revision 4 and the M0 contracts; every finding below survived three refuters (a finding with two of three is marked in its row). Words as in 15.3 above. The body of [phase4-spec.md](phase4-spec.md) is the source of truth. Code and API changed by this round: comments only in `themes/lco/api.slint` (`Manage.move`, `set-flag`, `edit`, `done`; `Rules.nodes`), the same lines in `docs/phase4-api-1.2.slint.txt`, the regenerated `docs/themes/api-reference.md`, and the doc comment of `lco_base::play::play_total_unknown`. No member was added or removed. Everything else is spec text; the ids of the new tests are in 10.9 ("Added by review 2"). Not verified by running: every new test is named and not yet written.

| id | outcome | what changed | test |
|---|---|---|---|
| p4-m0-rv2-requests-2 | fixed | `detail_of` (the Stats fields of the selected game's page) is named in 5.5 and in the 12.1 ui row as a user of the one predicate; the local `is_steam` of `hub.rs` is deleted (it is also what `game_row` uses today); for a Steam game with no `steam` source the page's `playtime` and `last_played` fields are unknown and the Lutris date appears only in a new field `last_started_lutris`. The refuters were right that the page showed no "Never played" (`Field::date(None)` is unknown); what shows is a Lutris date labelled "Lutris, live" under "Last played". Spec only: `hub.rs` is the ui agent's file | `ui_detail_fields_steam_unknown` |
| p4-m0-rv2-code-1 | fixed | `make bench ARGS=<bench-id>` replaces `make bench -- <id>` everywhere (9, 10.6, 10.7); GNU make reads the id after `--` as a second goal. `tests/bench/bench.sh` (e2e-gate) resolves the id, exits 2 with "no bench matched", and has `--list` | `bench_filter_unmatched_exits_2` |
| p4-m0-rv2-code-2 | fixed | The phase 3 scripts that wait for the toasts "Game hidden" and "Game unhidden" and press the fixed keys `RRRADDA` (`tests/e2e/run.sh`, `library.sh`, `themes.sh`, `startup.sh`, `extensions*.sh`, `focus.sh`, `tests/golden/real.sh`) get an owner row in 12.1: the ui agent changes them in the same commit that changes the text, the menu or the confirmation, so `check-partial MERGE=ui` stays green | the `e2e` step at the ui merge (10.7) |
| p4-m0-rv2-code-3 | fixed | `lint_one_witness` reads production code only (test modules, `tests/` and `*_tests.rs` are skipped), and its allow file is a baseline like the four of 10.1: `lutris_fingerprint` of `lco-state` (removed by data's first commit) and the readers of older stored forms (`norm_fp`, the `strip_prefix("slug:")` calls; permanent, with the reason); the 10.1 baseline text says five lints | `lint_one_witness` |
| p4-m0-rv2-code-4 | fixed | The dispatch is one block right after the `--version` early return of `main()`, before `Config::load_read_only`, `select_backend` and `set_xdg_app_id`, and handles four entries: `cats`, `--check-helper`, `--identity-probe`, `--helper-path` (12.1 lutris row, shared-files table, M1). Two refuters called it a wording slip given "no Slint, no backend"; the placement is now exact | `it_cats_restore_cli` (the binary starts with no backend) |
| p4-m0-rv2-code-5 | fixed | Decided: `set_lutris_baseline` keeps writing the Lutris baseline for every game, Steam included (the start date must be stored); masking is only in `t_play`, `game_row`, `detail_of` and the sort. The "baseline-ignore rule", the "used by `set_lutris_baseline`" claims (5.5, 12.1 rules row, 12.5) and the `lco-base` doc comment are changed; the 12.5 open item is closed | `rules_play_steam_masked`, `ui_detail_fields_steam_unknown` |
| p4-m0-rv2-code-7 | fixed | The M1 sentence now says who needs what: lutris runs its helper tests on the gate's `--yml-shapes`, `helper-test.sh` and `helper_guard.sh` (the gate delivers them in its first commit; lutris starts on its own throwaway ymls), and theme-base's state rows stay `pending = "themekit"` until themekit's `MockCase` variants, `lco-theme dev` flags and harness options are merged | `probe_themes_render` (skips pending states on the partial gate only) |
| p4-m0-rv2-code-8 | fixed | `prune_backups` and `backup_candidates` match only `state.db.bak-v<int>`: the data agent adds the prefix `state.db.bak-fold-` to `prune_backups` (newest three, counted apart) and leaves it out of `backup_candidates` (`recover` never offers it); 4.2 and the 4.8 table say so | `migrate_fold_backup_pruned_to_three` |
| p4-m0-rv2-code-10 | fixed | `extensions/examples/` is in the ext row of 12.1 | none (doc) |
| p4-m0-rv2-safety-1 | fixed | One marker lookup, `find_marker(root)`: the folder or its nearest parent that holds `.lco-fixture`, stopping before the passwd home and `/`; used by the policy, the helper and the helper-test guard (4.9). Verified by reading `build_fixture.py` (marker at the fixture top, data in `data/lutris`) and the `LCO_LUTRIS_DATA_DIR` lines of `run.sh` and `real.sh` | `core_policy_marker_ancestor`, `fixture_marker_present` (built by `build_fixture.py`, asserts `Fixture`) |
| p4-m0-rv2-safety-2 | fixed | 4.9 has a CLI rule: `cats restore` is `Real` when it is not test mode, the root is the passwd-home Lutris folder and `pga.db` opens with the Lutris tables; no loaded library is needed; the D70(b) signature guard does not apply to the command (its safety is the dry run, the snapshot, one transaction, missing links only) | `core_policy_cli_real_needs_lutris_tables`, `ui_cats_restore_state_db_choice` |
| p4-m0-rv2-safety-3 | fixed | Option 1 of the finding: the console keeps the written text only where masking changed nothing, and a flag "had a secret" for the rest; Save again re-sends only real text and lists a secret row as "set, enter it again", never writing `***` (4.5 YAML row, D55, 6.2) | `ui_overwritten_resave_never_writes_mask` |
| p4-m0-rv2-safety-4 | fixed | 4.2 and section 11 say the live round migrates the real `state.db` 4 to 5 and the installed phase 3 console can then only read it; default: the installed console is closed for the round and phase 4 is installed straight after; `live-backup.sh` refuses while the app lock is held; `live-restore.sh` says what it loses; one new question with that default | `live_backup_refuses_while_running`, `live_restore_script_roundtrip` |
| p4-m0-rv2-safety-5 | fixed | `cats restore` reads the real `state.db` read-only under `Real`, and under `Fixture` the `state.db` beside `pga.db` or `--state-db <file>` (only under a marker folder); it never uses an empty one (exit 1) and prints `state.db: <path>` first; the L1 step checks the path is inside L0b (4.9, 4.8, 11) | `ui_cats_restore_state_db_choice` |
| p4-m0-rv2-safety-6 | fixed | `--identity-probe <pga.db> [--state-db <file>]` is test mode only and applies the plan to a scratch state.db carried between steps, writing nothing to the Lutris data; without the option every row is a mint (4.9, 11, 12.1) | `ui_identity_probe_keeps_keys_between_runs`, `it_identity_real_lutris` |
| p4-m0-rv2-ux-1 | fixed | "Menu is Save" is limited to the Properties form (6, D42, 6.0 B bullet); on the rule editor and the organizer pages Menu and a right-click open the row menu and Save is the editor's Save row (6, 6.10) | `ui_row_menu_right_click`, `ui_form_right_click_never_saves`, `probe_input_contract` |
| p4-m0-rv2-ux-3 | fixed | A on a manage row is `Manage.edit`: Rust opens the row menu; X is Rename; the menu has `managed.toggle-flag` (Counts as finished, Show in filters) and `managed.options`; `Manage.set-flag` is the pointer's way to the same write; `Manage.done` is a theme's Done control and does what B does; A on the Categories page is Open (same zone, hint from the route params). API comments changed (`api.slint`, the draft, the generated reference); no member added or removed (6.0, 6.9, 7.1) | `ui_manage_a_opens_row_menu`, `ui_manage_toggle_flag_pad`, `ui_manage_set_flag_pointer`, `probe_params_pages` |
| p4-m0-rv2-ux-4 | fixed | 6.12 has the creation chain (name, type picker, options entry, commit) with owners, live texts and the later edits (rename, flag, options with a confirmation when used, reorder, delete); `Manage.move` serves fields too (`custom_field_def.sort` exists); `organizer-fields` is in the probe set (18 states, 72 renders) and `probe_params_pages` visits the three pages; the removal of a used option is a `ConfirmKind` | `ui_field_create_flow_pad`, `ui_field_options_edit`, `ui_field_move_and_flag`, `e2e_custom_field_filter`, `golden:organizer-fields` |
| p4-m0-rv2-ux-5 | fixed | `Rules.nodes[0]` is always the root group (depth 0, id `root`), so Menu and A work on it and the first rule is added from it; deleting the last rule leaves it; the 6.0 focus rule names it (6.10, 6.0; comment added in `api.slint` and the draft) | `ui_rules_empty_add_first_rule` |
| p4-m0-rv2-ux-6 | fixed | A tag created in the form's picker is pending: held in the form, created with the links in the Save transaction, removed again by the one Undo, never created on Discard (6.2) | `ui_organize_rows_are_form_rows` (new-tag case) |
| p4-m0-rv2-ux-7 | fixed | The Hidden view ignores the filter, preset, search and tab (only sort applies); its length is the n of the menu row; entering it keeps the Library filter alive (5.7, 6.5, 6.6) | `ui_hidden_view_ignores_filter` |
| p4-m0-rv2-ux-9 | fixed | A non-repeat Menu press in `props-rows` or `props-pages` counts toward rule (d) (never as an answer), and a refused `Forms.save` shows one toast "Press A on the Save row" per close (4.4) | `ui_confirm_rule_d_pad_paths` (X then Menu, B then Menu, hostile loop) |
| p4-m0-rv2-ux-11 | fixed | X from a sort outside the four goes to Name ascending; inside the cycle it keeps the panel's direction (5.7). One refuter called it harmless; kept because it is one line and a test case | `ui_sort_x_cycle_fixed` |
| p4-m0-rv2-tests-1 | fixed | Half of the finding was wrong: `main.rs` sets `dialog_min_shown` to zero whenever a script runs, so `wait layer hostconfirm` then `keys RA` works in the existing scripts (read in `main.rs`). The other half was right: no clock command exists and `LCO_E2E_NOW` moves no `Instant`. 10.2 drops the claim; 4.4 says every 300 ms of rules (a) and (b), the new focus-move and held-direction ones included, is `dialog_min_shown`, zero in script mode; the timing is tested with a fake clock | `ui_confirm_script_mode_zero_guard`, `confirm_key_unit_held_direction` |
| p4-m0-rv2-tests-2 | fixed | Same decision as code-1; `bench_filter_unmatched_exits_2` is defined: `bench.sh no_such_case` called directly exits exactly 2 with "no bench matched", `bench.sh --list bench_open_library` exits 0, `make -n bench ARGS=x` shows `bench.sh x` (10.7) | `bench_filter_unmatched_exits_2` |
| p4-m0-rv2-tests-3 | fixed | The self-tests use `lco-base` and a real test that exists at the first merge: exit 0 for it, exactly 2 and "no test matched" for a missing id, 1 and "cargo failed" when cargo itself fails; the helper test requires exit 1 and "no test ran" for an empty folder (10.7) | `run_id_zero_match_fails`, `helper_test_zero_match_fails` |
| p4-m0-rv2-tests-4 | fixed | One proof line: `ok <bench-id>/<case> p95=<ms> limit=<ms> profile=release load=<n>` per case and `PASS <bench-id>` per bench, from both harnesses; `bench_group_push` has the case `group_push`; section 9 prose, 10.6 and the runner table agree with the grammar | `lint_ids_ran_fails_on_missing` (bench ids read `PASS <id>` from bench.log) |
| p4-m0-rv2-tests-5 | fixed | The bench binary is built `--release --features e2e` and refuses debug assertions; the load check is a function called after the build and before each bench and timed group, waits up to 5 minutes, exits 75 only after the wait; every case line prints profile and load (9) | `bench_line_has_profile_and_load` |
| p4-m0-rv2-tests-6 | fixed | `make check-partial MERGE=<name>` with the merge names of 12.1; `partial.txt` is keyed by name; `owners.txt` lists ids per merge, by the agent that writes them (not by crate prefix); `lint_check_partial_steps_by_merge` runs `make -n check-partial MERGE=<each name>` (10.7, 12.1 M4) | `lint_check_partial_steps_by_merge`, `lint_check_partial_runs_without_ids` |
| p4-m0-rv2-tests-7 | fixed | The ui row gets `e2e-ext` and `golden-real`, themekit gets `golden` (mock states, pending skipped); `tests/gate/step_files.txt` maps each step to the paths it reads and the lint checks every merge's row against it (10.7) | `lint_check_partial_steps_by_merge` |
| p4-m0-rv2-tests-8 | fixed | `golden:real:<state>` runs `tests/golden/real.sh --state <state>` and `golden_negative_control_real_<state>` runs `real.sh --self-test <id>`, both proved in `golden-real.log`; `real.sh` gains the two arguments (themekit's row); `make golden-real` starts with `real.sh --self-test all` (10.3, 10.7) | `golden:real:*`, `golden_negative_control_real_*` |
| p4-m0-rv2-tests-9 | fixed | (a) `field_value` and `lutris_name` are in `ids.exempt`; (b) `key_while_locked` has its row and limit in section 9; (c) a seventh real-app state, `golden:real:library-badges` (favourite and uninstalled games, the badge strip region, a control without the favourite); (d) `helper_tests_refuse_real_home` is in the exact-name row and `ids.py --list helper` reads the same sections as `ids` | `golden:real:library-badges`, `golden_negative_control_real_library-badges`, `helper_tests_refuse_real_home`, `bench_ui_5000` |

### 15.3 part 3: review 3 of revision 4, the confirmed findings (2026-11-23, label p4-m0-fix-3)

Round 3 of the review of the phase 4 spec revision 4 and the M0 contracts; every finding below survived refuters (votes in the row when it was two of three). Words as in 15.3 above. The body of [phase4-spec.md](phase4-spec.md) is the source of truth. Code and API changed by this round: the migration file `docs/state-db/0005_phase4.sql` (the seeded badge `installed` gets `scope = 'page'`), comments only in `themes/lco/api.slint` (`ToastItem.action-label`, `Preset.builtin`, `Forms.reset-row`), the same lines in `docs/phase4-api-1.2.slint.txt` (also the picker owner and the name `ConfirmScreen`), the regenerated `docs/themes/api-reference.md`, and two doc comments of `lco-base` (`CustomKind`, `ident.rs`). No member was added or removed. Everything else is spec text; the ids of the new tests are in 10.9 ("Added by review 3"). Not verified by running: every new test is named and not yet written.

| id | outcome | what changed | test |
|---|---|---|---|
| p4-m0-rv3-requests-2 | fixed | Decided: phase 4 lists installed games only. The list predicate adds `g.installed = 1` (5.7, so the Hidden n, tab counts and playlist counts equal the lists); `t_game` keeps `installed = 0` rows only for key and links (5.4); the field `core.installed` is gone, the badge `installed` is a page badge (0005 changed: `scope = 'page'`) and the default tile set is `favourite` and `running` (D24, 5.8, section 11 question); "Not installed" leaves the examples; 1.3 gets a row for cards of uninstalled games; Properties for an uninstalled game is only reached when the game is uninstalled while its page is open (6.2) | `rules_uninstalled_kept_not_listed`, `rules_hidden_uninstalled_count_equals_list`, `identity_uninstalled_keeps_key` |
| p4-m0-rv3-requests-4 | fixed | Section 11 questions carry a key `{q:<key>}`; 12.3 gets rows for the migration question and the runner-mark question; `lint_docs_phase4` fails when a key has no row; the record's index lists all twelve | `lint_docs_phase4` |
| p4-m0-rv3-requests-5 (2 of 3) | fixed | The 6.0 row `grid` on `search, hidden` is split; Y is none in the Hidden view and the hint is dropped (5.7 already says it ignores search); 7.3, 7.4 and the D50 test follow | `ui_hints_zones`, `probe_input_contract` |
| p4-m0-rv3-requests-6 | fixed | The kv key `organize.badge_tile_max` is deleted from 4.2; the theme decides how many badges it draws (6.11) | none (text only) |
| p4-m0-rv3-code-1 | fixed | `ExtHost::new` takes `owner` from the app-lock proof, not the host lock (4.6, 12.1 ext row); the ui agent keeps the shared state when the host is off; the test is described with its assertions and marked [unverified] until it runs | `app_migrates_while_host_lock_held` |
| p4-m0-rv3-code-2 | fixed | `it_identity_real_lutris` has two parts: `basic` (lutris merge) and `rename`, id `it_identity_real_lutris_rename`, claimed by the data merge; `partial.txt` runs `core-integration` as `basic` or `all` by merge (10.7, 11). The runner-change step already passes (the fingerprint has no runner) | `it_identity_real_lutris`, `it_identity_real_lutris_rename` |
| p4-m0-rv3-code-3 (2 of 3) | fixed | A fifth temp table `t_cat_reserved` (ids of `favorite` and `all`) in 5.4; `lutris.uncategorized` is defined with it; `.hidden` stays a link that counts. One refuter said `t_fav` plus a link count could do it without a table; that works for `favorite` but not for `all`, and the table is one line | `rules_uncategorized_reserved_links` |
| p4-m0-rv3-code-4 | fixed | `tests/bench/ui-bench.sh` is in the e2e-gate row; one row of the shared-files table gives it and the four phase 3 bench scripts to e2e-gate and says the lead's M0 edit is in | none (owner text) |
| p4-m0-rv3-code-5 (2 of 3) | fixed | 4.7 and the 12.1 data row name four uses of `detail`: `plan`, `clearly_another_game`, `same_game` and `matches_any`; the legacy `cfg:<name>` test compares suffixes | `identity_legacy_cfg_fingerprint_by_suffix` |
| p4-m0-rv3-code-6 | fixed | 12.1 (themekit row and M1 line) say `--mock <case>` exists and only `--focus` and `--script` are new | none (text only) |
| p4-m0-rv3-code-7 (2 of 3) | fixed | The runner citation is `Game.runner` in `themes/lco/api.slint`; the `CustomKind` doc says `custom_field_def.type`; the `lco-base` docs and 12.1 say `restore_plan` is created by the lutris agent | none (comments) |
| p4-m0-rv3-safety-1 | fixed | L1 gives the order: quit the console and Lutris, take L0b, start them again; the refusal test also checks that the copy is made after the lock is released | `live_backup_refuses_while_running` |
| p4-m0-rv3-safety-2 | fixed | Snapshots are `pga-snap.<hash>.<stamp>.<NNN>`, helper backups `<stamp>-<NNN>__<configpath>.yml` with `O_EXCL`; no path removes a file of the same name; the restore pattern follows (4.4, 4.8, D47) | `core_snapshot_same_second`, `helper_backup_same_second` |
| p4-m0-rv3-safety-3 | fixed | The pre-migration copy and the fold copy are written to a `.tmp` and renamed over any old file, never skipped, outside the migration transaction (4.2) | `migrate_backup_overwrites_stale_copy` |
| p4-m0-rv3-safety-5 | fixed | The undo list gets item (e), a `games_categories` diff by category name; item (c) names exactly `LCO Round`; the L1 heading says one game is hidden and it must not be hidden now | `live_*` (the check script), none hidden beyond `live_backup_script_roundtrip` |
| p4-m0-rv3-safety-6 | fixed | `live-restore.sh` uses the same check as `live-backup.sh` (process scan by exact name, app lock, host lock, Lutris probe) | `live_restore_script_roundtrip` (a process with no app lock) |
| p4-m0-rv3-safety-8 | fixed | `helper_verify_failure_restores` honours `LCO_HELPER_FAIL` when `find_marker(root)` finds a marker, in the harness layout | `helper_verify_failure_restores` |
| p4-m0-rv3-safety-9 | fixed | New `scripts/live-run.sh` (lutris row) starts the phase 4 console with `LCO_LIVE_GAME_ID` (or `none`); L1 to L5 start through it | `live_run_sets_game_id`, `core_policy_live_game_guard` |
| p4-m0-rv3-ux-1 | fixed | Theme-base draws `action-label` and a pointer area on `ToastPill` in base and the probes; the ui handler stays; the menu's Undo row is the pad path (6.6, D35, 12.1) | `ui_toast_activate_undo`, `probe_input_contract`, `e2e_toast_undo_click` |
| p4-m0-rv3-ux-2 | fixed | The rule editor uses the same guard path as Properties for every way out (6.10 item 6, D83) | `ui_rules_guard_any_exit`, `probe_input_contract` |
| p4-m0-rv3-ux-3 (the owner names) | fixed | One owner family, `form:organize:<row>`, in 7.1 and in the API draft | `ui_picker_form_owned_b_discards` |
| p4-m0-rv3-ux-4 | fixed | `probe_params_pages` asserts `Rules.edit-sort` on `rules:new` and `Rules.pick-field` on a one-leaf rule; 6.10 says a leaf's A calls `pick-field` and Rust calls `pick-op` and `edit-value` | `probe_params_pages` |
| p4-m0-rv3-ux-5 (2 of 3) | fixed | A pointer control on the focused or hovered row for Reset and Clear (`Forms.reset-row`) and for preset Rename and Delete (6.0); the refuter who judged it not worth the cost was outvoted, and the controls use callbacks that already exist | `probe_input_contract`, `ui_row_controls_follow_state` |
| p4-m0-rv3-ux-6 | fixed | The filter layer is four panes; LB/RB switch them in `filter-oneof`, `filter-sections` and `presets`; B closes the panel from any pane; the value lists are one level down (6.0 rule 4, 6.7) | `ui_filter_panes_lb_rb` |
| p4-m0-rv3-ux-7 | fixed | The roots paragraph covers the grids of `collection`, `search` and `hidden`; the test names them | `ui_hints_lb_rb_roots_look` |
| p4-m0-rv3-ux-9 (2 of 3) | fixed | X in `props-rows` has one label, "Reset"; `Preset.builtin` is documented as always false in phase 4 (comment only; not removed, a removal would change the 1.2 members) | `ui_hints_zones` |
| p4-m0-rv3-tests-1 | fixed | Same decision as code-2; one refuter noted the runner change already passes, which the text now says | `it_identity_real_lutris_rename` |
| p4-m0-rv3-tests-2 | fixed | `ui_confirm_guard_default_is_300` and `e2e_confirm_guard_real` (new script commands `guard real` and `wait confirm-armed`, ui) | the two ids |
| p4-m0-rv3-tests-3 | fixed | The ui agent owns the seven real-state rows (`tests/golden/real-states.toml`), scripts and baselines in its last commit; `pending = "ui"` rows are skipped in the partial gate before ui and fatal in the full gate (10.3, 12.1) | `golden:real:<state>` |
| p4-m0-rv3-tests-4 | fixed | One `FEATURES` Makefile variable; `ui-bench.sh` builds into `target/bench`; `--version` ends in `+e2e` with the feature and `install.sh` refuses such a binary (9, 12.1) | `install_refuses_e2e_binary` |
| p4-m0-rv3-tests-6 (2 of 3) | fixed | `owners.txt` has a third column with the crate (or `helper`, `script`); the exceptions are rows; the lint lists each cargo row with `-p <crate> -- --list` (10.7) | `lint_check_partial_steps_by_merge` |

### 15.3 part 4: the critic's completeness findings on M0 (2026-11-23, label p4-m0-critic-fix)

The lead checked each finding of the critic of M0 against the tree at 1f5bffe. Words as in 15.3 above. The body of [phase4-spec.md](phase4-spec.md) is the source of truth. Code changed: `crates/lco-ui/src/testkit.rs` (new), `Hub::host_key`, `hub::Device`, `hub::HostKey`, the sink in `main.rs`, typed keys of `e2e.rs`; `PLAN.md` and `docs/final-round.md` (Q-7, Q-17) edited.

| id | outcome | what changed | test |
|---|---|---|---|
| p4-m0-critic-1 | fixed | The lead made the PLAN phase 4 row, the Done-when bullet and Q-7 and Q-17 edits of 12.3 in M0, so `lint_docs_phase4` is green on the M0 head and `lint-partial` keeps it (12.3, 10.7 baselines) | `lint_docs_phase4` |
| p4-m0-critic-2 | fixed, partly | Right that the seam and the spike were open. The seam is done by the lead in M0 (no `ui-seam` branch or merge name; 12.1, 10.7, 4.4). The spike needs a build with the cargo feature `e2e` and a nested run, so it is step 0 of M1; the id set does not wait for it: the ten spike ids are conditional by `tests/lint/spike.ids` and their replacements are normal ids (12.5, 10.6 grammar). **Not run in M0** | `testkit_key_without_app_is_false_and_with_sink_delivers`; the spike result is recorded in `record.md` |
| p4-m0-critic-3 | fixed | M1 exit: `docs/phase4/api-rules.md`, `api-data.md`, `api-lutris.md`, settled by the lead before M2; `lint_api_sigs_match` (12.1) | `lint_api_sigs_match` |
| p4-m0-critic-4 | fixed | Right: `e2e.rs` has `pad hold-select-start|hold-b|release|select` only. 10.2 says so and lists the new verbs (`pad start|accept|back|up|down|left|right|pageup|pagedown|search|secondary`, `pointer move|press`, `expect nodrawn`, `expect sections`); the ui row owns them | `ui_e2e_pad_verbs_map` and every script that uses a verb |
| p4-m0-critic-5 | fixed | Known gaps 10 to 12 (uninstalled games, Organize editing only in Properties, badge limits) in section 11; the record's final-round section points at the 12 gaps; the stale id above is marked | none (text) |
| p4-m0-critic-6 | decided | The shipped default is kept on purpose and the rule exception is named: the links are Lutris's own rows, the alternative hides a new game at the default and needs option B's button. Recorded as M0-15 and in 12.5, 11 ({q:id-reuse}) | `identity_id_reuse_flag`; `it_identity_real_lutris` |
| p4-m0-critic-7 | fixed | Same edits as p4-m0-critic-1 | `lint_docs_phase4` |
| p4-m0-critic-8 | fixed | M3 reads "helper tests on the fixture; the real-session check is L5" in the spec and the record | none (text) |
| p4-m0-critic-9 | fixed | Revision number is 4 in the three places; the clock command is listed as absent in the 10.2 intro; CONSISTENCY-1 says 26 (counted: `library-tabs` and 25 more) | none (text) |
| p4-m0-critic-10 | answered | The ui row is not split (one crate, shared `hub.rs`: two agents would conflict). 12.4 gets cut items 7 to 9 for ui-owned work and the M1 exit lets ui work before the signatures are settled | none (plan) |
| p4-m0-critic-11 | fixed | Exit 75 of `bench` is neither pass nor failure: nothing is claimed from that run, it is recorded, and the whole `make check-all` runs again when the load is under 4 (12.1 M4) | none (text) |

### 15.3 part 5: the spike result, M1 step 0 (2026-11-23, label p4-lead-spike)

The ui agent ran the spike of 12.5 on `phase4-ui` (label p4-ui-spike, [phase4/ui-spike.md](phase4/ui-spike.md)); the lead ran its cases again from the same commits in a separate worktree (hidden, `tests/e2e/winit-spike.sh` and `cargo test -p lco-ui -- ui_drawn_spike`), got the same result and merged it into `phase4`. All four cases work, so `tests/lint/spike.ids` has ten `ok` lines and **no id is replaced: 1.2 is unchanged**. The edits below only turn [unverified] marks into what the spike showed and name the commands that now exist.

| Place | What changed |
|---|---|
| 9 (`lco-ui` stays a binary crate) | `ElementHandle` reads a winit window under the nested KWin: no longer [unverified] |
| 10.2 `e2e_context_menu_keyboard` | the adapter's physical-key path is verified at the protocol level (spike case 3), not [unverified] |
| 10.2 `e2e_confirm_real_keyboard` | libei on KWin's EIS keyboard (`tests/e2e/focus-client/eiinj.c`, sandbox bus) reaches `on_winit_window_event` and the `HostKey` adapter, a held key repeats; a physical keyboard is L3 |
| 10.2 script rules, `expect drawn` | works under winit; what "drawn" means; the compiled host window is read only after the themekit fix of F2 |
| 10.2 pointer tests | the commands `pointer press`, `pointer release` and `pointer label` are named; all but `pointer tile` exist |
| 10.8 drawn elements | `app::build` runs under the testing backend (spike case 4); the five `ui_drawn_*` ids stay |
| 12.1 M1 step 0 | marked done |
| 12.5 keyboard bullet and the review 3 unverified list | decided by the spike; the toast pill is read under winit (`wait drawn`), clicking it waits for theme-base's toast action |

### 15.3 part 6: the gate merge, the gate row's contract notes (2026-11-24, label p4-merge-gate)

The lead's integrator merged `phase4-gate` (head 524ca95) into `phase4`, the first merge of M4 (12.1), and applied the
row's contract notes 1 to 20 ([phase4/gate.md](phase4/gate.md), sections Step 1, Step 2 and Verifications 1 to 3)
to the spec body. Each edit is marked "M4 gate merge, gate.md note <n>" where it was made.

| Note | Place | What changed |
|---|---|---|
| 1 | 10.7, table of the lint scripts | row `api_sigs.sh` `lint_api_sigs_match`; `bench_line_has_profile_and_load` in the `gate_selftest.sh` row |
| 2 | 10.1, identity tests | the `[optionB]` marker after `identity_clear_only_after_dialog` |
| 3 | 10, the id grammar | a prefix id's named member may be in 10.1, 10.2, 10.8 or 10.9 |
| 4 | 10.1 Baselines, 10.9 `lint_one_witness` | `no_discover.allow` named; `sql_format.allow` also lists `crates/lco-ext/tests/lifecycle.rs`; no allow line for `crates/lco-ui/src/snapshot.rs` |
| 5 | 10.7, after the lint table | `run-id.sh <crate\|helper\|script> <id>...` follows the runner table; exit 2 when cargo or the runner ran and nothing matched |
| 6, 13, 17 | 9, the `FEATURES` sentence | the feature is set on `build`, which every step that runs the app builds first; `make check` adds the feature clippy; what "behind the feature" means |
| 7 | 9, "Ids, output and the command" | how `bench.sh` builds and runs the lco-rules bench, the harness arguments and who prints `PASS <bench-id>` |
| 8 | 12.1, the row of the phase 3 scripts | e2e-gate also owns `phase4.sh` and `tests/e2e/phase4/e2e_lib_fails_on_rc.sh` |
| 9 | 10.2, `lockdb.py` | several databases, one release file each, exit 3 on the cap, fixture only |
| 10 | 10.7, after the runner table | the three `it_*` script ids are proved by `run.sh`'s indented `PASS` line. The note says "after the last row ('a step's own script')"; the last row is the gate self-tests, so the sentence is a paragraph after the table |
| 11 | 10.1 Baselines | the `ids` step fails on an allow line that is not `permanent` |
| 12, 14 | 12.1 M1 exit | what `lint_api_sigs_match` compares, and the `// private fields` struct form |
| 15 | 10.3, the controls | a control marked `control_pending` runs from that merge on |
| 16 | 9, the load check; 12.1 M4 | exit 75 only when nothing before failed; merge-ids exits 75 like bench |
| 18 | 10.7, the partial gate | every merge from lutris on runs `core-readback` and `core-integration`. The note names 12.1 M4; the sentence it extends ("every merge after lutris also runs `e2e` and `install-test`") is in 10.7, so the text went there |
| 19 | 10.1 Lints, `lint_no_ignore` | `#[cfg_attr(.., ignore)]` counts |
| 20 | 10.2 Script rules | a failure in a subshell ends the whole script |

### 15.3 part 7: the base merge, the base row's contract notes (2026-11-24, label p4-merge-base)

The lead's integrator merged `phase4-base` (head f84c4ce) into `phase4`, the second merge of M4 (12.1), and applied
the row's contract notes ([phase4/base.md](phase4/base.md), sections "Contract notes" and "Verification 1") to the
spec body. Each edit is marked "M4 base merge, base.md note <n>" where it was made.

| Note | Place | What changed |
|---|---|---|
| 1 | 3, D44 | `fold` is NFKC, full case fold, NFKC; two crates pinned exactly (`icu_normalizer` 2.4.0, `unicase` 2.10.0) instead of one of `caseless` or `icu_casemap`; `lco_base::FOLD_VERSION` is what `kv fold.version` stores. The note's text ended with a `)` that closed nothing; it was dropped |
| 2, 7 | 12.5; 12.1 rules row (three places); 4.2, the fold re-run | "the pinned fold crate" is "the pinned fold crates"; 12.5 names the crates and the whole `FOLD_VERSION` text (note 7 replaces the version text of note 2). 4.2 also names `lco_base::FOLD_VERSION` as the version compared |
| 3 | 10.1 (`lco-core` list), 10.6, 10.7 | `core_cat_names` is split in two ids: `core_cat_names` (the fold, in `lco-base`, base) and the new `core_cat_name_rules` (the D19 rules and the 6.3 texts, in `lco-core`, lutris). The lead chose the split over moving the D19 normaliser into `lco-base` (record, "Merge 2: base"). `tests/gate/owners.txt` gets the row `core_cat_name_rules lutris lco-core` |
| 4 | 10.7, the partial gate | `core_play_unknown_predicate` and `core_cat_names` "are base's" (the owners.txt rows were already there, gate decision G-12) |
| 5, 8 | root `Cargo.toml` (not the spec) | the comment above `icu_normalizer` says what it is now and that a move of it, of `icu_normalizer_data` or of `unicase` changes `FOLD_VERSION` |
| 6 | not applied | `docs/phase4/api-rules.md` is not on `phase4` yet, and `lint_api_sigs_match` checks that file against `lco-rules` and `lco-core` only, so an `lco-base` item in one of its code blocks would fail the lint. `FOLD_VERSION` is in D44 and 12.5 instead |

### 15.3 part 8: the themekit merge, the themekit row's contract notes (2026-11-24, label p4-merge-themekit)

The lead's integrator merged `phase4-themekit` (head d1f1679) into `phase4`, the third merge of M4 (12.1), and applied
the row's contract notes for the lead and for e2e-gate ([phase4/themekit.md](phase4/themekit.md)). The row numbers its
notes per section, so they are named here by section: `s1-<n>` "Contract notes" (step 1), `s2-<n>` "Contract notes
(step 2)", `v1-<n>`, `v2-<n>`, `v3-<n>` the sections "Contract notes (verification 1)" to "(verification 3)". Each spec
edit is marked "M4 themekit merge, themekit.md note <id>" where it was made. The notes for ui and theme-base are code in
their own rows and are carried in the record ("Merge 3: themekit").

| Note | Place | What changed |
|---|---|---|
| s1-4 | 10.3, "Default regions" | four default regions: `dialog-buttons` for a theme dialog layer, the new `confirm-buttons` for the app's confirmation window, `tab-strip`, `hint-bar`; the control is the mock flag `hint-label` |
| s2-4 | 7.3, `probe_input_contract` | Escape in a layer gives `Nav.close-layer` or that layer's own cancel (`Picker.cancel`, `TextEntry.cancel`, `Dialog.respond` with the cancel index) |
| s2-4 | 7.3, D65 bullet | the rule leaf is reached with four Downs (Name, Sort, Limit, the root row come first, 6.10 item 1), not three |
| s2-5 | 12.1, the lead row | `KNOWN_ZONES` in `analyze.rs` copies the 28 zones of 6.0; a new zone needs one line there |
| v1-3, v3-1 | 10.3, "Focus position" | one `Down` per row after the first, or for the tab strip Up into the strip and one `Right` per tab after the first (39 `Right` for 40 tabs, 40 `Down` for the picker whose "New category..." row comes first). The two notes replace the same text; v3-1 is the later wording and v1-3's two points (Up into the strip; LB/RB change roots on Orbit and Silver Blades, 6.5) are kept in it |
| v1-4 | 10.3, "Review rule for `--update`" | `UPDATED.txt` keeps every run's pairs, measured against the picture last signed, until `run.sh --clear-updated` |
| v1-5 | 10.4 | an entry that reaches no screen file draws a screen only where it compares `Nav.route` or `Nav.layer` with its id |
| v2-2 | 10.3, the probe set and "State injection" | `properties-launch` is the System page of the form-dirty case (`page = "system"`); the state key `page`; the cases `NoHelper` and `OverwrittenPrompt` |
| v3-2 | 10.3, "Base only" | `confirm-over-hostile` is drawn in `_test-hostile`; its pair in the fixed list is (`confirm-over-hostile`, `_test-hostile`) |
| s1-1, s2-2 | `tests/gate/step_files.txt`, `Makefile` (not the spec) | `golden` reads `states.py`; `golden-real` reads `real_states.py`, `states.py` (it imports it) and `env.txt`; `golden-api` reads `env.txt`; `theme-check` runs `lco-theme screens --require 1.2` (base and every `_probe-*`). The probe ids run in `check` and `merge-ids`, which every partial gate runs and `step_files.txt` does not list, so they need no line; `probe.rs` is under `crates/lco-themes/`, already in the lines of `golden`, `golden-api` and `theme-check`. `tests/gate/partial.txt`: `owns themekit` gains `states.py` and `real_states.py` |
| s1-2 | none | the gate needs no change for pending states (`LCO_GATE_MERGE` skips them) |

### 15.3 part 9: the lutris merge, the lutris row's contract notes (2026-11-24, label p4-merge-lutris)

The lead's integrator merged `phase4-lutris` (head abd4b7c) into `phase4`, the fourth merge of M4 (12.1), and applied the
row's contract notes for the lead and for e2e-gate ([phase4/lutris.md](phase4/lutris.md)). The row has a "Contract
notes" list per step and per verification; they are named here by section and bullet: `s1-<n>`, `s2-<n>`, `s3-<n>`
(steps 1 to 3), `v1-<n>`, `v2-<n>`, `v3-<n>` (Verification 1 to 3). Three notes are only in the row's result (its
decisions L1-4, L1-9 and L2-1, named by the decision). Each spec edit is marked "M4 lutris merge, lutris.md note <id>".
The notes for ui and data are code in their own rows and are carried in the record ("Merge 4: lutris").

| Note | Place | What changed |
|---|---|---|
| s1-2 (L1-2) | 4.3, Delete | a category with no pga row changes nothing in pga.db and takes no snapshot; the same for a merge whose old side has none |
| s1-2 (L1-3) | 4.3, Delete, Undo | with no saved member left the Undo makes no pga row; the registry row comes back pending with `lutris_id` NULL |
| L1-4 | 6.4 | the Undo of an add removes only a link the add made; a game already in, or a second Undo, does nothing |
| v3-1 | 4.3, "Verification after each write" | a committed write returns its result with `check_failed`; the caller still does the registry side, then the "changed outside" line and a reload; an error means nothing was written, except the id-reuse clear and `set_flag` |
| s2-3 (L2-11, L2-13) | 4.4, Component | the helper runs as `python3 -I <file>`; `--check-helper [--python <path>]`, a bad `--python` exits 2 |
| s2-2 | 4.4, Methods | `info` carries `cause` when `ok` is false; new rows `journal` (the D56 reconcile is this call, L2-1) and `option-table` |
| s2-4 (L2-12) | 4.4, `apply` step 1 and `restore` step 1 | a game missing from pga.db and a missing pga.db are `not-installed`; a bad backup name is `bad-value` with key `backup` |
| s2-1 | 4.4 step 9 and 6.2 "Errors" | the codes `import-failed`, `config-dir-appeared`, `internal`: "Lutris options are not available" and the cause line |
| s3-9 (L3-1, L3-2) | D55 | the `/proc` fallback: the program is `lutris` or `lutris-steamgrid`, or a Python running one of them; `lutris-wrapper`, `lutris-console` and a `lutris` path argument are not; a "no" from the bus is final |
| v1-2 (V1-4) | 6.2, "Overwritten edit" | the watch's rules (`SaveWatch`: 50 saves, merged per game, stat then hash, masked compare with `schema`, a reported key stops being watched, an unknown secret never raises a prompt alone, a gone set secret is a change, a gone file once) and its five calls |
| v2-1 (V2-3, V2-4) | 4.8, backups paragraph | the backup folder is the policy's, `WritePolicy::backup_dir()`; `LCO_LUTRIS_DATA_DIR` never chooses it outside test mode; old-style names pruned only in the console's folder |
| v2-2 (V2-1) | 4.8, `cats restore` | the 4.7 matching in full (fingerprint or suffix at the snapshot's id, the fingerprint elsewhere; one import batch shares a suffix) and the same for the game now at the id |
| s3-9 (L3-4, L3-5, L3-7), v1-3 (V1-1), v2-2 (V2-2) | 4.8, `cats restore` | `favorite` and `.hidden` only with `--category`; nothing missing, nothing written and no snapshot; the source snapshot is never pruned by its own restore; exit codes 0, 1, 2 (also a `--state-db` that is not allowed) and 3 |
| v1-1 | 4.8 (the data root) and 4.9 (`cats restore`, F7) | the folder is resolved by `lco_core::policy::discover_paths(test_mode)` only; `LutrisPaths::discover()` stays where test mode is certain |
| v3-2 (V3-3) | 4.9, the `Fixture` row | delete, merge and the delete's Undo check every member game; one below 900000 refuses the whole write |
| v3-4 | 10.1, "Baselines" | `tests/lint/no_discover.allow` holds only its header since the lutris merge |
| s3-7 | 10.6, the last row | the `live_*` ids run as `tests/live/selftest.sh <id>` |
| s3-6 | 10.9, new bullet | `live_check_undo_list` and `check_real_ymls_shapes` (lutris, script); neither is claimed by the gate (`live_*` exempt by prefix, `check_` no prefix of 10.6) |
| s3-9 (L3-17), v1-3 (V1-8) | 11, L0 | the copy's layout; `live-backup.sh` refuses while a `-journal` file exists; `live-restore.sh` moves the journals aside with the WAL sidecars |
| s3-9 (L3-20) | 11, L0 | `live-run.sh` lets a running Lutris through and refuses another console, the app or host lock and a `+e2e` build |
| s3-9 (L3-19) | 11, new paragraph after the live table | `live-check.sh`, the undo list of D87, with its five checks (b: a real game's row may differ only in `playtime` and `lastplayed`) |
| v1-4 | 11, `it_identity_real_lutris` | the clause on the clean-up switch and option B moves to ui's tests of the switch; the probe script checks only that the scan deletes nothing |
| L1-9 | 12.1, first paragraph and the lutris row | `clean_stale_categories` needs no own `snapshot` call: `clear_game_categories` takes it when given a backup folder |
| s3-11, v1-5, s3-4 | 12.1, the lutris row | the files the row added beyond its list, the files it touched outside it, and the four `ui_*` ids it writes in `cli_cats.rs` |
| v2-2 | 12.3 | the README's `cats restore` lines carry the exit codes of 4.8 |
| s3-3 (s1-1, s2-9, v2-5) | `tests/lint/ignore.allow` (not the spec) | six permanent lines for the readback tests of `fixture_db.rs`, `step=core-readback` |
| s3-1, s3-2, v2-5 (s2-8) | `tests/lint/write_sites.allow`, `tests/lint/ui_no_db.allow` | one permanent line per function of `cli_cats.rs` (the lead's choice over `*`, see the record) |
| s3-4 | `tests/gate/owners.txt` | the four `ui_cats_restore_*` and `ui_identity_probe_*` rows are `lutris lco-ui` |
| v1-5 | `tests/gate/partial.txt` | `owns lutris` gains the new lco-core modules, `cats_op.rs` and `check-real-ymls.sh` |
| v3-3 | `crates/lco-core/src/lib.rs` | the doc of `Error::Refused` names the one write whose refusal follows its commit |
| s2-6, s3-10, v1-6, v2-4, v3-7 | `docs/api.md` | a "Phase 4: the lutris row" section |
| v1-7 | `Cargo.toml` | `regex = "=1.13.2"`, merged with the row; nothing to apply |
| M1 exit | `docs/phase4/api-lutris.md` | "Settled by the lead at e7c8c79" (12.1 M1 exit); `lint_api_sigs_match` checks its 222 items |
| s1-3 | none | the D19 rules stay in `lco_core::categories` (the base merge's choice, base.md note 3: `core_cat_name_rules` in `lco-core`) |
| s2-10, s3-8 | none | G-22 is already in `tests/check-all.sh` and `partial.txt` (`core-integration:basic`) |

### 15.3 part 10: the data merge, the data row's contract notes (2026-11-24, label p4-merge-data)

The lead's integrator merged `phase4-data` (head b791d08) into `phase4`, the fifth merge of M4 (12.1), and applied the
row's contract notes ([phase4/data.md](phase4/data.md)). Step 1's "Contract notes" are bullets, named here `s1-1` to
`s1-3`; the later sections number theirs 1 to 19. Each spec edit is marked "M4 data merge, data.md note <id>". The notes
that need code in another row, and the row's questions, are answered or carried in the record ("Merge 5: data").

| Note | Place | What changed |
|---|---|---|
| s1-1 | 4.2, the end of the fold re-run paragraph | the re-run runs inside the owner's `StateDb::open`; `kv fold.rerun.notice`, `take_fold_notice`, the failure text; a category twin's suffix is on `name_fold` |
| 14 (second half) | 4.2, the re-run's step (3) | a later category twin is marked `twin-name` only when it has no other mark |
| s1-2 | 4.8, "A migration fails" | `Error::MigrationFailed` carries `failed`, `at` and `backup` |
| s1-3, 6 | none | `docs/state-db/*` unchanged |
| 1 | `tests/lint/sql_format.allow`, `tests/lint/one_witness.allow` (not the spec) | a permanent line for `crates/lco-state/tests/epoch.rs` `state_epoch_every_table`; the stale `identity.rs` `lutris_fingerprint` line removed |
| 2 | 6.3, the name errors | the leading dot and the built-in tab names only for categories and smart playlists |
| 3 | 3, D19 | phase 4 has two copies of the name rules (`lco_core::categories`, `lco_state::names`), held equal by the test `name_rules_match_lco_core` (written at this merge); one module `lco_base::names` in phase 5. The note said phase 4 keeps them in `lco-state` only; the lutris merge kept lco-core's copy (base.md note 3), so the text names both |
| 12 | 4.3, Create and Rename | create on both paths (purge a deleted row, revive the gone row with the plain fold, move another holder to its next suffix); a rename ignores gone rows of the new name and is refused by a deleted one; the lead keeps the suffix over merging the gone row |
| 13 | 4.3, Add game to category, step 2 | a fold match that a live twin's registry row holds with the same text is not adopted; `set_category_lutris` refuses such an id. The `lco-core` half is not built (record, open items) |
| 7 | 4.5, guards | the mass-vanish guard counts the rows that were in pga.db at the last load |
| 9 | 4.5, the overlap-0 row, the Link row, the twin row | after a detach the pga row is matched as one no row holds (link by name, most members first, else create); the Link row compares the fold of the name; a twin's suffix gets `-2` when taken |
| 4 | 4.5, the gone row | while a `deleted` row exists, a pga row of its fold that no registry row holds gets no row and no link |
| 5 | 4.5, the gone row | a gone row keeps its `lutris_id`, so its return is an ordinary seen load |
| 8 | 4.5, the end of the gone row | one registry row per Lutris id |
| 14 (first half) | 4.5, the twin row | a twin takes its plain fold back when no row holds it; a suffixed row back from `gone-in-lutris` is `twin-name` again |
| 10 | none | a question (the single-load mass-vanish lock); the lead's answer is in the record |
| 11 | 4.7, rule 1 of `plan` | the config suffix counts at the same id only when no other row of the scan has both the fingerprint and that suffix; the lead keeps this guard |
| 19 | 5.4, the identity epoch | `Plan.wrote` and what sets it |
| (open item of verification 3) | 5.4, the identity epoch | the lead's answer: `lco-library` also bumps `identity_gen` after `clear_cats_stale` |
| 17 | 6.9, status delete; 6.12, field Delete | the Undo uses the old id when it is free, else a new one; the lead keeps this over `AUTOINCREMENT` (no new migration) |
| 15, 18 | 6.12, Later edits, Options | options compared by fold; a respelled option rewrites the stored rules and its Undo maps back; the lead keeps the rewrite over a fold compare in lco-rules |
| 16 | 12.1, the lutris row and the data row | the `rename` op and `part_rename` are the data agent's; the data row's minimal changes outside `crates/lco-state/` |
| M1 exit | `docs/phase4/api-data.md` | "Settled by the lead at 52f045c" (12.1 M1 exit); its sentence on what `lint_api_sigs_match` compares is now the whole-item rule; the lint checks 174 items of it |
| none | `docs/api.md` | a "Phase 4: the data row" section |

### 15.3 part 11: the rules merge, the rules row's contract notes (2026-11-24, label p4-merge-rules)

The lead's integrator merged `phase4-rules` (head 3ac52d7) into `phase4`, the sixth merge of M4 (12.1), and applied the
row's contract notes ([phase4/rules.md](phase4/rules.md), numbered 1 to 28 across its sections). Each spec edit is marked
"M4 rules merge, rules.md note <n>". The notes that need code in another row are carried in the record ("Merge 6: rules").

| Note | Place | What changed |
|---|---|---|
| 1, 15 | none | not applied: `ExtFieldDecl` gets no `ext_name`; the caller passes the extension's name to `display_label`, the field lists and `view` (RU-7, RU-47); the lead's choice is in the record |
| 2 | 5.4 step 5 | the clock is `QueryConn::run(.., clock: &Arc<dyn Clock>)` |
| 3 | 5.2, the `date` row | `ne` added to the operators |
| 4 | 5.3, the `Source` table | `Func(&'static str)` with one `?ID` place |
| 5 | 5.4 `t_field_best` | the source name breaks a full tie; an empty text is unknown; the SQL block follows the code (`BETWEEN 1 AND 200`, `f.source` last in the order) |
| 6 | 5.5, the Steam hint | N counts the Steam games of `t_game`, installed or not (the lead agrees: `rules_play_steam_uninstalled` already says so) |
| 7, 14 | none | `tests/gate/owners.txt` already had every rules id as `rules lco-rules`, the two lco-core ids as `rules lco-core` and `bench_rules_5000` as `rules script` (gate G-12); checked against the 81 ids of rules.md's tables |
| 8 | none | `crates/lco-ui/src/hub.rs` is the ui row's: carried to the ui merge (record, open items) |
| 9, 17, 27 (second half) | 9, the `lco-query` row | `BUILD_LIMIT`, the measured 105 ms, `Error::BuildTooSlow`, a badge window keeps its other badges, the drain loop the bench times |
| 10 | 5.7 Sort | the stored sort JSON and the old keys |
| 11 | 5.9, the bench paragraph | the 17 case names the bench prints |
| 12 | 10.8 `search_matching_unchanged` | "40 names" |
| 13 | 5.8, the `new` badge | on or after the local midnight 14 days before today |
| 16 | 5.4, the copy's stamp | `PRAGMA pga.data_version`, never a file handle of the console's own on pga.db |
| 18 | 10.8 `field_write_rejects_text_in_number` | the rules half and ext's write-time half |
| 19, 24, 25 | `docs/phase4/api-rules.md` | regenerated on the merged tree and settled (12.1 M1 exit) |
| 20 | 5.3, `Registry::fields` | custom fields in `custom_field_def.sort` order, then id |
| 21 | 5.7, group-by | the list's limit cuts the sections (`Grouped.more`); facets are not cut |
| 22 | 5.7 "Cached by key", 9 "Caches" | the play and field epochs are in the key when the rule or the sort reads them |
| 23 | 5.8 | a rule-less badge definition does not count toward the 20 |
| 26 | 5.2 number row, 6.10, `docs/phase4-api-1.2.slint.txt`, `themes/lco/api.slint` | "the app's display locale (phase 4: English, `.` as the decimal mark)"; `docs/themes/api-reference.md` regenerated |
| 27 (first half) | 5.8 | an extension badge whose table build fails or runs over 2 s is absent for that window |
| 28 | 5.3, `FieldDef.ops` | the validator's list; the editor offers `editor_ops(def)` |
| RU-5 (open item) | 6.10, the multi-toggle row | the lead follows 6.10: an empty `in`, `has_all` or `has_none` list is the error `EmptyList` ("Pick at least one value"), which blocks Save, also for a stored rule; code changed at the merge (`p4 integrate rules: ...`) |
| none | `docs/api.md` | a "Phase 4: the rules row" section |

### 15.3 part 12: the ext merge, the ext row's contract notes (2026-11-24, label p4-merge-ext)

The lead's integrator merged `phase4-ext` (head f19c9f3) into `phase4`, the seventh merge of M4 (12.1), and applied the
row's contract notes ([phase4/ext.md](phase4/ext.md) notes 1 to 10, and the verification 1 notes that are only in the
row's result: `v1-a` protocol.md 6, `v1-b` protocol.md 2.2, `v1-c` reference.md 12). The notes edit the extension
documents, not the spec; the spec got two lines of the lead's own, marked "M4 ext merge". The record has the details
("Merge 7: ext").

| Note | Place | What changed |
|---|---|---|
| 1, 6, 9, v1-c | `docs/extensions/reference.md` 12 | the table now states the host after M1. Note 6 replaces two rows of note 1 and note 9 one row of note 6; the lead kept the verification 1 facts those replacements dropped (`consent::prompt_text`, `choose` and `input` keep 100 and 2000, a tier and `controller_support` stored as their lower-case key); v1-c's clause of the badge row ("two badges with one key are refused") as written |
| none (the lead) | `docs/extensions/reference.md` 11 | the three rows that said "schema only" or "phase 4, M1" for the 1.1 keys and caps now say they work (section 12) |
| 2, 3 | `docs/extensions/protocol.md` intro and 13 | the host implements 1.1; `initialize` sends `1.1` |
| 4 | `docs/extensions/protocol.md` 2.4 | the 1.1 example is `extensions/examples/hello-rules` |
| v1-b | `docs/extensions/protocol.md` 2.2 | two `[[badge]]` entries with one key are refused |
| v1-a, 8 | `docs/extensions/protocol.md` 6, `host.ui.prompt` | both replace the same sentence; note 8's text (later, with `choices` and `default` dropped) with v1-a's "the cut marked "..."" |
| 5 | `docs/extensions/README.md`, `sdk-guide.md` 10 | a line on `hello-rules` |
| 7 | `docs/extensions/reference.md` 5 | remove also deletes the extension's `field_value` rows; the user's own values stay |
| 10 | `docs/extensions/tutorial.md` 4 | a running console follows `lco-ext enable` and `disable` within about a second |
| X-9 (the lead) | 4.6, the console row of the table | `ExtHost::new` asks `applock::may_own_schema()` (`held()` once the check is on) |
| X-15, X-17 (the lead) | 5.4, after the `best_value` sentence | the host's `game_metadata` ranks with `merge_field` in the same order; the test `details_ranking_matches_lco_rules_best_value` holds the two equal |
| none | `docs/api.md` | a "Phase 4: the ext row" section |

### 15.3 part 13: the theme-base merge, the theme-base row's contract notes (2026-11-24, label p4-merge-theme-base)

The lead's integrator merged `phase4-theme-base` (head b344de8) into `phase4`, the eighth merge of M4 (12.1), and applied
the row's notes for the lead ([phase4/theme-base.md](phase4/theme-base.md)). The row numbers its notes per section, so
they are named here by section: `s1-<n>` "Contract notes" (step 1), `s2-<n>` "Contract notes (step 2)", `v1-<n>` to
`v3-<n>` the sections "Contract notes (verification 1)" to "(verification 3)", each counted from 1 in the order written.
Each spec edit is marked "M4 theme-base merge" where it was made. The notes for ui, themekit and e2e are code in other
rows and are carried in the record ("Merge 8: theme-base").

| Note | Place | What changed |
|---|---|---|
| v1-1 (spec-10) | 6.0, `lb_rb_roots`; 7.4; 12.1 (the `manifest.rs` row); `docs/themes/theme.schema.json` | the lead's choice: `lb_rb_roots` comes from a manifest key, `[nav] lb_rb = "roots"` (default `"tabs"`), since every manifest declares `[[nav.roots]]` after 6.6. The Orbit and Silver Blades probes carry it; the ui reads it into `NavSpec`; `probe_input_contract` holds each probe to its key |
| v2-1 (TB-25) | 6.0, the roots paragraph | the lead keeps the row's behaviour and writes it down: from a page that is no root (Collection, Search, and Hidden while its root is gone) RB goes to the first root and LB to the last. The other option of the note (the app tells the theme which root a page was opened from) needs an API change and is not taken |
| v3-2 (TB-30) | 6.0, the roots paragraph and the `ui_hints_lb_rb_roots_look` list; 6.10 item 6 | the lead takes option (a): `rule-tree` is one of the zones where LB/RB change the root on a roots look (the guard of 6.10 item 6 asks first while the editor is dirty), so the themes keep `RuleList.page`; 6.10 item 6's mock case checks the `Nav.go` call, and the guard itself is `ui_rules_guard_any_exit`'s |
| v3-3 (to themekit, done by the lead) | 7.3 (no text change), `crates/lco-themes/tests/probe.rs` | `probe_input_contract` gains the roots cases 6.0 and 6.10 item 6 name: Home, the Hidden view with games and empty, and a dirty rule editor (LB) |
| v1-2 | 7.3, the label list | game tiles "Tile: <game name>" (role `list-item`) |
| s2-2 | `themes/lco/api.slint`, `Manage.selected` | the doc line "the selected row, an index of items (a New row is not counted); a theme moves its focus there when the value changes"; `docs/themes/api-reference.md` regenerated |
| none (the row as lead) | `themes/lco/api.slint`, `Form.page-icons` | kept: the row's doc line for the "dirty" entry (verification 1, spec-7) |
| s1-2, v2-2, v3-4 | `docs/themes/api-reference.md` | nothing to apply: the row regenerated it for `ChoiceIndex`, `FieldRow.one-line`, `RuleList.page` and the notes of `BadgeSlot` and `FilterPanes`; `PickerList`'s "new" row is a theme convention with no API change |
| TB-4 | 7.3, D65 bullet | nothing to apply: four Downs to the rule leaf since the themekit merge (part 8, s2-4) |

### 15.3 part 14: the ui merge, the ui row's contract notes (2026-11-26, label p4-merge-ui)

The lead's integrator merged `phase4-ui` (head a887b70) into `phase4`, the ninth merge of M4 (12.1), and applied the
row's notes for the lead ([phase4/ui.md](phase4/ui.md), [phase4/ui-m1.md](phase4/ui-m1.md)). The notes are named by
their section: `m1-s2` (ui-m1 step 2), `m1-v1` to `m1-v3` (ui-m1 verifications 1 to 3), `s1-<n>` to `s4-<n>` (ui.md
steps 1 to 4), `v1-<n>` (verification 1) and `V2-<n>`, `V3-<n>` as the row numbered them. Each spec edit is marked
"M4 ui merge" where it was made. Notes that ask another row for code are carried in the record ("Merge 9: ui").

| Note | Place | What changed |
|---|---|---|
| m1-v3 (rule (c)) | 4.4 answer rules (c) | the compiled buttons report pointer events with their place; a move at the last seen place is not a move; the host ends a theme's held press (`PointerExited`) when the window opens; a touchscreen tap never answers |
| m1-v2, m1-v3 (r28-CA-6) | 4.4 "Rows and style are bounded" | a click on a row gives it the focus; every row not shown in full holds the action until its detail line was read; a value over 4000 characters never enables the action, with its hint. The note's "whether or not it ever had the focus" is written "whether or not it was scrolled into view", which is what the code does (`Confirm::action_enabled`) |
| m1-v2 (r13-XW-3) | 7.1 Extensions | `Extensions.last-error` carries `host-note` while `host-state` is not "on" |
| m1-v2 (r24-HX-5) | 3.7 table, row r24-HX-5 | extensions are not asked about a game with an interim key until the identity answer |
| m1-v3 | 12.1 M1 | `ConfirmKind` lives in `lco_themes::host`; `host.slint` draws what it decides |
| m1-v1 | 4.4 (two places) and 6.1 | `Hub::host_key` normalises Menu, F10 and Shift+F10; the keys of the window: Up and Down scroll the detail line first; 10.2 `wait library N`; 4.6 the `app_*` tests live in `crates/lco-ui/tests/app.rs` |
| m1-v1, s1-7 | 6.0 D82 focus | "Pages": the Hidden view is its own page; a tab switch through the strip follows refocus (`library.sh` expects it) |
| m1-s2 | 9 (thread rule), 10.2 | the identity scan runs on a worker (`Hub::request_identity`); `mark_ui` and `is_ui` live in `crates/lco-ui/src/uithread.rs` until `lco-base` takes them (the `StateDb` assertions come with that move: open item); `pad start` sends `Held` around `Start` |
| m1-s2 (`Nav.zone`), s1-1, s3-1 | `themes/lco/api.slint` | `Nav.zone`: Rust writes "empty" and "grid" itself (D82); `Library.tabs` ids; `TextEntry.layout` `date`; `docs/themes/api-reference.md` regenerated |
| m1-s1 | `themes/lco/api.slint` | the doc lines of `Library.rename-collection`, `Library.delete-collection`, `Forms.save` and `Dialog.respond`, written from the code (the row's exact text was only in its result, which the lead did not have) |
| s1-2, s2-1, s3-2 | `docs/api.md` | a section "Phase 4: the ui row" with the core actions, orders and labels |
| s1-3 | 7.1, Undo rows | the labels "Undo: Hide <name>" and "Undo: Unhide <name>", group `undo`, the toast's `action-label` |
| s1-4 | 4.6 | the second start's exact text on stdout; the host note as the console shows it |
| s1-5 | 4.5 | the demo fallback's notice and the `--fake` toast |
| s1-6 | 6.0, a tab leaves `Library.tabs` | Rust does not write the zone |
| s2-2 | none | superseded: Tags... and Status are in the menu since step 3 |
| s2-3, V3-2, V3-3 | 9, a new paragraph before "Incremental model updates" | one writer queue (`Hub::write_job`), the ordered Extensions screen jobs, a launch answered while quitting is dropped |
| s2-4 | 4.3, a "Purge" paragraph | `before` = the time the writer marked the row deleted |
| s2-5, v1-2 | none | `save_organize` / `organize::apply_edit` in lco-state does not exist; the ui puts the old values back on failure (open item for the data row) |
| s2-6, v1-3, V2-2 | 4.2 item 5 | the `properties_edit` calls the ui row added to lco-state |
| s2-7 | 6.2, `ui_properties_save_all_pages` | the window lists the command-like row, from whichever page |
| s3-3, s3-4, s3-5, s3-6 | 6.10 item 4, 7.1 (`TextEntry.owner`, `Picker.owner`, `Manage`) | `rename:pl:<id>` and `rename:cat:<id>`; the other owners; `ManagedItem.id`; a playlist without a sort stores `{}` |
| s4-1, s4-2, s4-3, s4-4 | 9 targets table, 7.1 `Nav.zone`, 5.8 | the bench cases and limits; the flag writer in test mode; five zone reads after a route change; badges of the first 200 games with the list |
| s4-5, v1-6 | 9 targets table, 10.8 bench list, `crates/lco-ui/src/bench.rs` | the lead's decision: `bench_group_push` under 3 ms (measured about 2.7 ms: one compare of each of 20,000 rows); a per-row revision is a later step |
| v1-1, V2-4 | 6.0, a paragraph before the roots paragraph | the hints that need the focused row (`Forms.focused-row`, `Nav.focus-kind`) are left out or shown for the whole zone until such a member exists (not in API 1.2: open item) |
| v1-4 | none | already in the spec and `theme.schema.json` since the theme-base merge (`[nav] lb_rb`, default "tabs"; the code reads anything but "roots" as tabs) |
| v1-5 | 10.3 "The confirmation states" | `lco-theme dev` draws the whole `ConfirmView`; the baselines were made at this merge (the lead did the theme kit hand-off of ui-m1.md: `mock.rs`, `lco-theme.rs`) |
| v1-7, v1-8, v1-9 | 10.1 `ui_command_gate_effect`, 6.2 System row, 10.1 `ui_properties_helper_hang` | `runner.dxvk_version` always asks; `Pair.id` is `<row id>/<NAME>`; `LCO_HELPER_CMD` is not built (open item for the lutris row) |
| V2-1 | 6.2, the save watch | the stat and hash run on a worker; Play is not held |
| V2-3 | 4.4 restore steps | `restore` with `dry_run: true` for the window's diff (not built: open item for the lutris row) |
| V3-1 | 5.6 | opening a damaged rule changes nothing |
| V3-4 | 6.3 name table | the kind's word; a preset is "A filter with that name exists" |

### 15.3 part 15: the e2e merge, the e2e row's contract notes (2026-11-27, label p4-merge-e2e)

The lead's integrator merged `phase4-e2e` (head 12e92b8) into `phase4`, the tenth and last merge of M4 (12.1), and
applied the row's notes ([phase4/e2e.md](phase4/e2e.md), "Contract notes" of steps 1 and 2 and of verification 1;
the row numbers them 1 to 15 across the three). Each spec edit is marked "M4 e2e merge" where it was made. The notes
for the gate were applied by the integrator in the gate's files, as at the lutris and themekit merges (parts 8 and
9); notes that ask the ui row for code are carried in the record ("Merge 10: e2e").

| Note | Place | What changed |
|---|---|---|
| 2, 9 | 10.2 "Script commands that exist" | `kbd KEYS`, `expect entry-cursor N TEXT`, `expect tabs NAMES`, `expect rules-count N` and `expect rules-sentence TEXT`, with the row's text |
| 3 | 10.2 `e2e_properties_launch_options` | the script asserts `TextEntry.cursor` and `TextEntry.before-cursor`; the caret rectangle inside the box is the region of `golden:text-entry-long` (E-8) |
| 6 | 10.2 `e2e_context_menu_keyboard` | F10 also on the tab strip, where only the normaliser opens the menu (E-15). Added by the lead from E-5: the seam carries no Shift, so in process Shift+F10 is the F10 key again; the real Shift+F10 is `e2e_confirm_real_keyboard`'s |
| 10 | 10.2 `e2e_pointer_hover_runner_icon` | the tiles of the fixture of `golden:real:library-focus-wine` (E-18) |
| 11 | 10.2 `e2e_custom_field_filter` | From 5 on the field's range facet, `expect results 1` (E-21) |
| 13 | 7.1 "Rules editor", 6.12 step 4 | O-2: each picker of a rule chain is a new `Picker.owner` that starts on `Picker.selected`. The note named 6.10; the sentence it follows is in 7.1, so it went there. O-3: `Manage.selected` is -1 while a new item's name is asked. The row had already written both `api.slint` lines and regenerated `docs/themes/api-reference.md`; the API draft is not changed |
| 4, 14 (theme-base) | 6.0 keys; `themes/base/README.md` | the lead keeps base's `Key.F10` checks in the grid, the game page and Home: 6.0 already called a theme that also checks F10 harmless, and removing them changes what Ctrl+F10 and Alt+F10 do with no rule asking for it. 6.0 now says that these two keys, which the observer leaves alone, reach the theme as F10, so base opens its menu on them there. The README line no longer says the app does not normalise F10; its Tab half stays |
| 1 (gate) | `tests/e2e/lib.sh`, the two locked-db scripts, `tests/e2e/phase4/lib/p4.sh` | `lockdb_start --on-cue FIFO DB...` with the note's header text, and `lockdb_held`; `lockdb_wait` waits for a cue job's lock first, so a cue that is never written fails in 30 s instead of hanging; the row's `p4_lock_on_cue` is gone. Test: case g of `e2e_lib_fails_on_rc` |
| 5, 8 (gate) | 10.7; `tests/gate/step_files.txt`, `partial.txt`, `tests/lint/partial_steps.sh` | `e2e-phase4` reads the app's crates (ui, core, state, rules), the helper, base, `tests/e2e/run.sh` and `tests/e2e/focus-client/`, so it joins the rows of lutris, data, rules, theme-base and ui. The e2e row (note 8's second choice) is `e2e e2e-phase4 install-test core-readback core-integration`, and the lint no longer exempts it |
| 7 (gate) | 10.7; `tests/gate/run_id.py`, `tests/lint/tools_selftest.sh` | before each `e2e_*` id merge-ids checks that `target/debug/lutris-console` says `+e2e` and runs `make build` when it does not (unless `LCO_E2E_BIN` is set); test `run-id-e2e-build-self-test` |
| none (the lead, from the row's fixes) | 6.9, 6.10 (the value lists and the `is_null` row), D51 | what verification 1 made true: the Status submenu and the value lists of a category, tag or status field keep one order (O-5); an operator without a value step closes its picker (O-8); B from an organizer page or the rule editor returns to the Categories page (O-6) |
| 12 (ui) | none | done by the row in verification 1 (O-2, O-3, O-5 to O-8) |
| 15 (ui) | none | O-9 (Move up and Move down can leave the focus behind) is an open item for the ui row |
