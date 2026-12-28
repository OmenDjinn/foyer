> Historical: describes the old Hub host and themes deleted 2026-12-19; copy in ~/Documents/Foyer-shelved-themes-reference

# Phase 4 row theme-base

Branch `phase4-theme-base` (from af53271). Owner: the theme-base agent. Step 1 of 2 (label
`p4-theme-base-s1`): every screen of spec 7.2 except the confirmation window (the app draws it, D67)
in `base` and in the four probe themes, from the 1.2 API only, with mock data. Step 2 adds the
runner glyph art, `tests/golden/states-base.toml` and the baselines (they need themekit's harness).

## What was built, by spec section

| Spec | Built | Where |
|---|---|---|
| 3.4, r10-WS-8, r12-BT-15 | Lists that scroll and keep the focus in view: `PickerList` and `ActionList` (since round 1), the base tab strip (the active tab reports its place, the row slides to centre it), the new `TabStrip`, and every new list widget | `themes/lco/widgets-lists.slint`, `widgets-organize.slint`, `themes/base/screens/library.slint` |
| 6.0 | `Nav.zone` written for every zone: `shelf` and `top` (home, existing), `top` (the library strip), `grid`, `group-header`, `empty`, `filter-sections`, `filter-oneof`, `filter-values`, `filter-range`, `presets`, `props-rows`, `props-pages`, `manage-list`, `rule-tree`, `picker-multi` (`picker` for a single picker), `osk-keys`, `osk-suggestions`, and on the game page `primary`, `details`, `properties`, `more`; base and the four probes | `themes/base/components/libview.slint` and the screens; `themes/_probe-*/screens/` |
| 6.0 empty zone | A runs `Library.empty-action` (`library.clear-filters` for `filtered-out`), Menu asks for the Undo menu (`Nav.open-layer("context-menu", "")`, Rust opens it only while an undo is pending), Up enters the strip, the empty texts of 6.5 and 6.6 and `Library.empty-note` | `libview.slint`, probe `library.slint`, `hidden.slint` |
| 6.1 | Menu rows labelled "Menu: <label>"; the Undo rows after a divider (`ActionItem.group = "undo"`); the menu opens on row 0; a menu of a 1.2 target (collection, managed row, rule node, pair, preset, undo) runs `Actions.invoke-on(id, menu-target-kind, menu-target-id)`, a game menu `Actions.invoke(id, pinned key)`; hover and click on rows | `widgets-lists.slint` (`ActionList`), `screens/context-menu.slint`, `submenu.slint` |
| 6.2 | Properties: page strip (zone `props-pages`, dirty dot from `Form.page-icons[i] == "dirty"`), `PropsList` with every row kind, `unset` as an em dash and no control position, inherited rows dimmed with their source, `pairs` rows with one focus stop per pair and "Add variable", Y on a pair opens its menu, X resets, Menu saves (a right-click never saves), the Save row from `Form.save-label`, the footer line; a Reset (Lutris page) or Clear (Organize page) control on the focused or hovered row | `widgets-organize.slint` (`PropsList`, `RowControl`), `screens/properties.slint` |
| 6.3, 6.9, 6.10, 6.12, 7.3 | Route `categories` in three modes by `Nav.params`: the Categories page (New category, New smart playlist, Tags, Statuses, Custom fields, then Built-in, Categories, Smart playlists with counts or an em dash), `organizer:<kind>` (`Manage`: New row, rows with detail, count, error, flag control), `rules:<id>` (Name, Sort, Limit, the tree, Save, with the match count and sentence); a new params page starts on its first row; `[screens] params = ["organizer","rules"]` | `widgets-organize.slint` (`CollectionList`, `ManageList`, `RuleList`), `screens/categories.slint` |
| 6.4 | Add to category: counts (`Choice.count`, em dash while `has-count` is false; none on the "new" row), the mixed state, scrolling with 40 rows, toggles by id | `PickerList`, `screens/add-to-category.slint`, `picker.slint` |
| 6.5 | The tab strip: labels "Tab: <name>", pointer, hover; `top` zone keys (Left/Right, LB/RB, LT/RT, Menu for the tab's menu, Down or A back to the games); tiles take hover (`Library.select-key`), a click (A) and a right-click (the menu of that tile); `focus-on-click: false` on key-only scopes (record SP-3/F1) | `components/grid.slint`, `library.slint`, `VGrid` |
| 6.5, 7.5 | Badges: `BadgeSlot` (scope, importance order as sent, `slots` and "+n", `color-token` through `Lco.token-color` over `tone`, an unknown key as a plain pill); on base tiles (2 slots) and the game page (scope page), only with an app that fills the 1.2 badge fields (TB-1); one slot on the focused tile of each probe | `widgets-organize.slint`, `components/parts.slint` (`Card`), `screens/game.slint`, probe `library.slint` |
| 6.5 | Runner mark: `RunnerMark` (the glyph labelled "Runner: <id>" next to the chip, the chip alone without a glyph); the probes draw it on the focused tile from `Lco.icon("runner-" + runner)`; base keeps the chip until step 2 (TB-5) | `widgets-organize.slint`, probe `library.slint` |
| 6.6 | Hidden view: flat, dimmed tiles (the art at 0.45: the probes' `Tile` and, since verification 1, base's `Card`), X sorts, Menu or right-click opens the menu (Unhide first), Y, typing and Select do nothing; empty: "No hidden games. Press B to go back." in zone `empty`. The nav roots `hidden` and `categories` in base and every probe manifest. A click on the bottom bar's "Main menu" group opens the main menu, "Close" closes the layer (base `ContextBar`, each probe's own bar). `ToastPill` draws `action-label` ("Toast: <label>") and a click calls `Toasts.activate(id)`; base and probes | `screens/hidden.slint`, `theme.toml`, `components/parts.slint`, probe `theme.slint`, `toast.slint` |
| 6.7 | Filter layer: `FilterPanes` with Sort, Group, Filter, Presets; LB/RB change the pane (no wrap); values one level down (off, include, exclude), the range stepper, B up then close, Select closes; "Save as playlist"; presets with "Save changes to <name>" while dirty, Rename and Delete controls on the focused or hovered preset, Menu for the Undo menu; chips that a click removes | `widgets-organize.slint`, `screens/filter.slint` |
| 6.8 | Grouped view: `GroupedRows` (headers with counts, collapse on A, LT/RT jump groups, hover and click on tiles, the focused name elided under its tile) in `library` and `collection`, never in `hidden` (D77) | `widgets-organize.slint`, `libview.slint` |
| 6.0 text entry | Suggestions row (zone `osk-suggestions`, Up from the top key row), the hint line, multiline (Return inserts a newline, Menu commits); LB/RB move the cursor; the probes use `TextEntryBox` with `before-cursor` | `widgets-overlay.slint` (`OskGrid`), `screens/osk.slint`, probe `text-entry.slint` |
| 7.3 | `[confirm]` palettes in base and each probe (contrast checked by a test); accessible labels "Tab: ", "Runner: ", "Menu: ", "Row: ", "Toast: " | the manifests |
| 7.3, 7.4 | Four probe themes, `themes/_probe-handheld`, `_probe-orbit`, `_probe-flow`, `_probe-blades`, each extending base with its own file for every request-1 screen (library, hidden, categories, context-menu, add-to-category, picker, properties, filter, text-entry, toast) and its own bottom bar; LB/RB drive `Library.select-tab-id` (Handheld, Flow) or `Nav.go(<root>)` (Orbit, Blades); about 600 lines each, generated from one script to keep them in step (D-TB-9) | `themes/_probe-*` |

`make JOBS=3 theme-check` is green (audit-assets 0 problems, `lco-theme check` ok with one
warning, conformance ok); the four probes pass `lco-theme check` and `lco-theme conformance`.

## Tests

All in `crates/lco-themes/tests/theme_base.rs` (17 tests, each over base and the four probes unless
said). Each was shown to fail on a mutation of the code it covers (30 mutations, all caught; the
list is in the step result).

| Test | Status |
|---|---|
| `theme_base_zone_walk_covers_every_zone` (21 zones per theme) | pass |
| `theme_base_bottom_bar_group_click_opens_and_closes_the_main_menu` | pass |
| `theme_base_toast_draws_its_action_and_a_click_activates_it` | pass |
| `theme_base_hover_selects_a_tile_and_right_click_opens_its_menu` | pass |
| `theme_base_draws_the_labels_tests_read` (Tab, Menu, Row; Runner on the probes) | pass |
| `theme_base_categories_draws_the_organizer_and_the_rule_editor_from_params` | pass |
| `theme_base_lists_keep_the_last_of_40_rows_and_tabs_in_view` (picker, tab strip, menu) | pass |
| `theme_base_pointer_controls_reset_clear_rename_delete` | pass |
| `theme_base_hidden_view_has_no_y_and_menu_unhides` | pass |
| `theme_base_lb_rb_drive_tabs_or_roots_by_look` (probes) | pass |
| `theme_base_uses_id_callbacks_only_when_the_app_has_organizing` (base) | pass |
| `theme_base_empty_zone_a_clears_filters_and_menu_asks_for_undo` | pass |
| `theme_base_text_entry_lb_moves_the_cursor_and_menu_commits` | pass |
| `theme_base_menu_undo_row_is_last_and_a_on_the_first_row_never_undoes` | pass |
| `theme_base_manifests_declare_the_hidden_and_categories_roots_and_params` | pass |
| `theme_base_confirm_palettes_pass_the_contrast_rules` | pass |
| `theme_base_probes_own_every_request_1_screen` | pass |
| `make JOBS=3 theme-check` | pass |
| `cargo test -p lco-themes -j 3` | pass |
| `cargo test -p lco-ui -j 3 --no-fail-fast` (text-floor lints, drawn and geometry tests on base) | pass, 599 |
| `make JOBS=3 golden` (the 56 existing real-app scenarios) | pass, every picture 0 px different |
| `tests/golden/api.sh` (26 gallery scenarios, rendered twice) | pass, 0 px different |
| `probe_themes_render`, `probe_input_contract`, `probe_params_pages`, `lco-theme screens --require 1.2`, goldens | not run: themekit's (no commits yet at af53271) |

## Decisions

| # | Decision | Spec place |
|---|---|---|
| TB-1 | Base calls the 1.2 id callbacks (`Library.select-tab-id`, `select-in`, `Picker.pick-id`, `toggle-id`, `Forms.set-page-id`) and draws the 1.2 badge slots only while `Lco.features` contains `"organizing"`; otherwise the 1.1 index callbacks, which the app answers today (the hub maps the id events but has no handler before M2). It never calls both, so a toggle is never applied twice. The ui row adds `"organizing"` to the feature list in the commit that adds the handlers. The probes always use the ids. | 7.1, D58 |
| TB-2 | The spec names `themes/lco/widgets.slint`; the widgets live in `widgets-*.slint` since the split, so the new ones are in `widgets-organize.slint`, exported from `widgets.slint`. | 7.3 |
| TB-3 | The spec's `probe_*` ids need themekit's mock injection and belong to themekit; this row's tests have their own names (`theme_base_*`) and cover the same behaviour for base and the probes. | 7.3, 10.4 |
| TB-4 | `probe_params_pages` case 2 says "Down three times and Return (the leaf row)", but 6.10 item 1 puts Name, Sort, Limit and the root group above the first leaf, so the leaf is four Downs away; the themes follow 6.10 and the test presses Down four times. | 7.3, 6.10 |
| TB-5 | Runner glyph art and `theme_runner_glyphs_complete` are step 2. `Lco.icon` cannot say that a glyph is missing (the app returns a visible placeholder), so base will not draw `Lco.icon("runner-...")` for every runner; step 2 adds a base-side table of the runners it has art for. Until then base draws the chip (as today) and the probes draw the glyph from `Lco.icon`. | 6.5 |
| TB-6 | A menu of a non-game target is opened with `Nav.open-layer("context-menu", <id>)` (a collection id from the strip or the Categories page, a `ManagedItem.id`, a `RuleNode.id`, a `Pair.id`) and the Undo menu with `""`; Rust decides the kind from the zone and pins the target. | 6.0, 6.1 |
| TB-7 | The dirty dot of a page is `Form.page-icons[i] == "dirty"`; the Save row is drawn from `Form.save-label` when it is not empty and enabled by `can-save`. | 6.2 |
| TB-8 | Menu on a built-in tab (All, Favourites, Recent) and on the New row of a manager calls the Undo menu too; Rust opens it only while an undo is pending (6.0 rule 1 and 3). "Menu on All does nothing" in `probe_input_contract` therefore depends on the mock opening no layer for an empty menu. | 6.0 |
| TB-9 | The four probes are generated from one script (kept with the step's scratch files) and committed as plain files, so the four stay in step; each has its own colours, LB/RB rule, tab style, menu position, badge slot and mark position. | 7.4 |
| TB-10 | The Hidden view's Y and typing are not wired at all (the screen leaves `search` and `typed` unconnected) rather than guarded inside the shared list. | 6.6 |
| TB-11 | Up on the base library strip reaches the search box and Right of it the gear (the existing top bar); `top` covers all three. Escape in `top` returns to the games (as before). | 6.0 |
| TB-12 | `GroupedRows`: Down goes from a header to its games and from the games to the next section's games (its header when collapsed); Up from games to their header; the focused name is drawn elided under the tile instead of the tile's marquee (the long-name conformance check measures the marquee text). | 6.8 |

## Deviations

* The base runner glyph is not drawn yet (TB-5); the chip stays.
* `states-base.toml`, the baselines and the golden states are not written (they need themekit's `run.sh --state`).
* The extensions screen's host-note banner and the Organize fields on Details were not changed in this step (done in verification 1: spec-3, spec-9).

## Reuse

Nothing outside the repo. Inside: the widget library (`Tile`, `RunnerBadge`, `Toggle`, `Focusable`,
`NavMath`, `ContextMenu`, `PickerList`, `TextEntryBox`, `OskGrid`, `HintBar`, `ToastStack`), base's
`GameGrid`, `Card`, `PageFrame` and `FocusGen`, and the scaffold's child-theme root
(`scaffold::theme_slint_over_base`) as the pattern of the probe roots.

## Contract notes (for the lead)

* `crates/lco-themes/src/manifest.rs` `NAV_REACHABLE_ROUTES` and `crates/lco-ui/src/api/nav.rs`
  `REACHABLE_ROUTES` need `"categories"` (spec 6.6 assigns it to ui); until then `lco-theme check`
  warns `nav-root-unreachable` for base and the probes (no `--strict` in `make theme-check`).
* `api.slint`, `PickerList` doc: `Choice.id = "new"` on the add-to-category owner is the row that
  shows no count (6.4 says it is first); a theme convention, no API change.

## For the final round

* The pointer paths on a real mouse in the real session (tile hover, right-click, the bottom-bar
  group, the toast's Undo, the Reset/Clear and Rename/Delete controls): L3.
* The four probe looks are stand-ins; the real looks are phase 6 (L7).

## Open items

* Step 2: runner glyph art and its table, `tests/golden/states-base.toml` (26 states), baselines for
  base and the four probes, `make golden` after the themekit merge.
* The game page writes the zones `primary`, `details`, `properties` and `more` instead of `buttons`;
  the existing goldens did not change, but the hint bar text per zone is the ui row's `ZONE_KEYS`.
* Files outside the row's own list, touched because they had to be: `crates/lco-themes/tests/theme_base.rs`
  (new, the tests), `docs/themes/api-reference.md` (regenerated by `scripts/gen-theme-api-doc.py`
  for the new widgets; `the_api_reference_doc_is_the_one_made_from_api_slint` failed without it).

## Step 2 (label `p4-theme-base-s2`)

Merged `phase4-themekit` (4559c58) for its harness, mock cases and probe tests; step 1's tests were
adapted to the mock's data (8c41a6f).

### What was built

| Spec | Built | Where |
|---|---|---|
| 6.5, 12.1 "Runner glyphs" | Twelve original pictograms named after what they show (window, terminal, cloud, globe, parcel, cartridge, disc, floppy, pointer, joystick, handheld, gamepad), one licence line each in `NOTICE.md`; `RunnerGlyphs.icon-name/glyph/has` maps every runner id Lutris lists (58, `lutris/runners` 0.5.22, plus `web`) and the ids of a copy of the user's `pga.db` and the gate fixture (wine, linux, steam, dosbox, libretro); the glyph is drawn before the chip on the focused or hovered base tile, in `GroupedRows` and on the game page (TB-13) | `themes/base/icons/`, `components/runners.slint`, `parts.slint`, `libview.slint`, `screens/game.slint`, `widgets-organize.slint` (`GroupedRows.runner-glyph`) |
| 10.3 | `tests/golden/states-base.toml`: the 26 base-only states, base's three regions (`main-menu-ways`, `running-dot`, `text-box`), base's re-measured rectangles of themekit's regions and every probe's rectangle (TB-19); `pending = "theme-base"`, `control_pending` and `[probe_tests]` removed from `states.toml`; `strict.txt` block rewritten | `tests/golden/` |
| 10.3 | Baselines of 104 pairs (16 probe-set states x 5 looks + 24 base-only states; the four `ui-confirm` states are not blessed), each looked at before blessing | `tests/golden/states/<theme>/` |
| 4.4, D67 | `themes/_test-hostile`: base with a layer that calls save, delete, dialog and close callbacks every 16 ms, takes the focus, writes `Nav.zone` and draws a fake confirmation dialog whose buttons lie under the app's | `themes/_test-hostile/` |
| 6.6 | Main menu: a row with `ActionItem.hint` draws it as a second line ("Hidden games (0)" greyed, "No games are hidden" under it), base and every probe (they use base's main menu) | `components/parts.slint` (`MenuButton`), `sidepanel.slint` |
| 6.0 rule 5, 6.1 | The centred game menu may use the room above the bar: the mock's nine-row game menu shows its Undo row (base capped it at 30 fonts, the Undo row was cut in half under the scroll) | `screens/context-menu.slint` |
| 6.3 | The Categories page with no category or playlist of the user's ends with "No categories yet. Create one to group your games." (`CollectionList.empty-text`) | `widgets-organize.slint`, `screens/categories.slint` |
| 6.2 | An `info` row is one text over the row's width, wrapped, the row as tall as it needs (the helper's cause was cut at the label column) | `widgets-organize.slint` (`PropsList`) |
| 6.9, 10.3 | `ManageList.selected`: when the app changes `Manage.selected` (an index of `Manage.items`) the organizer's focus moves there; base and the probes bind it (golden `organizer-fields` and `organizer-tags` focus the row the note names) | `widgets-organize.slint`, `screens/categories.slint`, probe `categories.slint` |
| 7.5 | Badges from their data (TB-14) | `components/org.slint`, `parts.slint`, `screens/game.slint` |
| 7.4 | The probes put every screen and layer at the window's top (a `Window` child without `x`/`y` is centred, so they sat half a bar low) | probe `theme.slint` |
| 6.5 | No scroll track on an empty library | `screens/library.slint` |

### Tests

New in `crates/lco-themes/tests/theme_base.rs` (25 tests now), each shown to fail on a mutation of
the code it covers (`theme_runner_glyphs_complete` and the drawing of the glyph 11 mutations; the others 10, all
caught; the scripts are in the step's scratch folder):

| Test | Status |
|---|---|
| `theme_runner_glyphs_complete` (the fixture and pga ids, all 58 Lutris runners and `web` have a glyph that exists in `icons/` and in `NOTICE.md`; an unknown id has none and keeps the chip; base and the probes draw "Runner: <id>") | pass |
| `theme_base_main_menu_greyed_hidden_row_shows_its_hint` | pass |
| `theme_base_long_menu_keeps_its_undo_row_above_the_bar` (Undo drawn above the bar, walking down to it does not scroll) | pass |
| `theme_base_categories_page_without_categories_says_so` | pass |
| `theme_base_props_info_rows_wrap_whole` | pass |
| `theme_base_badges_follow_their_source` | pass |
| `theme_base_probe_layers_start_at_the_top` | pass |
| `theme_base_organizer_follows_the_apps_selected_row` | pass |

The scroll track change is caught by golden `library-empty-filtered` only.

Suite (2026-11-24, at 308e1a7 plus this record):

* `make JOBS=3 theme-check`: ok (audit-assets 0 problems; base 0 errors, 1 warning
  `nav-root-unreachable` for `categories`, step 1's contract note; conformance ok);
  `lco-theme check` of `_test-hostile` and each probe ok.
* `cargo test -p lco-themes -j 3` with `GOLDEN_ALLOW_PENDING=1`: 262 passed, 0 failed
  (`probe_themes_render`, `probe_input_contract`, `probe_params_pages` included; without the
  variable `probe_themes_render` fails on the four `ui-confirm` states only, as 12.1 wants).
* `make JOBS=3 golden` with `GOLDEN_ALLOW_PENDING=1`: no failure. `golden_every_region_has_control`,
  `golden_env_font_change_exits_3`, `golden_twice_in_make`, `golden_hint_region_catches_label_change`
  and eight `golden_negative_control_*` (`library-tabs-many`, `library-focus-wine`,
  `library-focus-chip`, `add-to-category-long`, `badges-tile`, `main-menu-ways-in`,
  `library-running`, `text-entry-long`) PASS, `golden_negative_control_confirm-command` SKIP
  (ui-confirm); the 53 scenarios exact on two renders; 104 state pairs PASS (two renders each);
  13 pairs SKIP, all `pending = "ui-confirm"`.
* `tests/golden/api.sh`: ok, every gallery picture 0 px different.
* `make JOBS=3 golden-real` with `GOLDEN_ALLOW_PENDING=1`: ok (8 scenarios 0 px, the 7 real
  states SKIP pending ui, the harness checks ok).
* `cargo test -p lco-ui -j 3 --no-fail-fast`: 598 passed, 1 failed
  (`no_text_size_in_any_shipped_theme_can_shrink_below_the_floor` on `_test-hostile`'s px sizes);
  fixed in 308e1a7 and that test passes; the whole crate was not run again after the fix.

### Decisions

| # | Decision | Spec place |
|---|---|---|
| TB-13 | A runner id Lutris lists gets its own picture or its family's (disc, cartridge, handheld, floppy, pointer, joystick), else the gamepad, the one fallback; an id Lutris does not list (an extension's runner, a typo) gets no glyph and keeps the text chip, never a blank and never a picture that claims a family (golden `library-focus-chip`, "Mystery Runner"). The table lives in base (`RunnerGlyphs`), since `Lco.icon` cannot say a file is missing. | 6.5, 12.1 |
| TB-14 | Base draws its 1.2 badge slots for badges that carry the 1.2 fields (`Badge.source` not empty) as well as whenever `Lco.features` has "organizing"; a 1.1 app's badges (no source) stay undrawn, as in step 1. Without it no golden state showed base's badges (`lco-theme dev` sends no "organizing"). | 7.5, TB-1 |
| TB-15 | The glyphs are in `icons/` (read through `Lco.icon`, so a child theme or the user's `icons/` replaces one) and named after the shape, not the runner: `scripts/audit-assets.py` refuses file names with "steam" and other marks. | 12.1 |
| TB-16 | The centred menu starts at 18 % of the height, higher when its rows do not fit there, and may use all the room above the bar; the game page's pill menu keeps the 30-font cap. | 6.1 |
| TB-17 | A menu button with `ActionItem.hint` draws label and hint on two lines (the greyed row cannot take the focus, so the hint must be on the row). | 6.6 |
| TB-18 | `Manage.selected` indexes `Manage.items` (the New row is not counted), as themekit's mock and the notes of `organizer-fields` ("the enum row") and `organizer-tags` read it; the list follows a change, not every refresh. | 6.9 |
| TB-19 | A region's rectangle is the bounding box of the pixels a state's control changes, plus a few pixels, read from renders of the state and its control. Base's `tab-strip`, `tab-focus-last`, `runner-glyph`, `runner-chip`, `picker-focus-last` and `badge-strip` are re-measured (the focused tab's ring rises to y 9, the badges start at x 25); `_test-hostile`'s hint bar is base's bar (its only state is pending ui-confirm, so it is not measured). | 10.3 |

### Deviations

* Step 1's deviations "the base runner glyph is not drawn yet" and "`states-base.toml`, the
  baselines and the golden states are not written", and its open item "Step 2", are done above.
* The four `ui-confirm` states (`confirm-delete-category`, `confirm-command`,
  `properties-overwritten-prompt`, `confirm-over-hostile`) have no baseline: the app draws the
  confirmation window, `lco-theme dev` does not.
* The properties pictures show "Save" and "Add variable" twice: themekit's mock sends a `save` and
  an `env-add` button row besides `Forms.save-label` and the pairs row's own "Add variable"; the
  real app sends neither row. Left for themekit (contract note); the properties states need a
  re-bless when the mock changes.
* The probes' Hidden view draws no runner mark (the probes draw it on library tiles only). Done in verification 1 (spec-9).

### Goldens re-blessed outside the states

* 22 scenario goldens (`tests/golden/*.png`): the runner glyph before the chip on the focused tile
  or the game page; every changed area was looked at, nothing else differs.
* `tests/golden/real/`: `game.png` and `library.png` (the glyph), `theme-picker.png` ("warnings (1)"
  on Base: the `categories` nav root the app cannot open yet, step 1's contract note; it goes when
  ui adds the route, and the picture needs a re-bless then).

### Incident (user data)

`lco-theme new test-hostile --extends base`, run once to start `_test-hostile`, wrote the scaffold
into the user's real theme folder (`~/.local/share/lutris-console/themes/test-hostile`: README.md,
theme.slint, theme.toml, screens/). It was copied to the scratch folder and exactly those files and
folders were deleted, and the folder's mtime set back; the user-data listing after that is the same
as at the start. `lco-theme new` writes into the user's theme folder by default: tests and agents
must not run it without a destination in a scratch folder.

### Contract notes (step 2)

* themekit: drop the mock's `save` and `env-add` button rows of the Properties form (the real app
  draws Save from `Forms.save-label` and "Add variable" from the pairs row) and the `"save"` entry
  of `row_ids` in `themekit_p4.rs`; then re-bless the `properties-*` states.
* lead (`themes/lco/api.slint`, `Manage`): above `in property <int> selected: 0;` the doc line
  `/// the selected row, an index of items (a New row is not counted); a theme moves its focus there when the value changes`.
* ui: `categories` in `REACHABLE_ROUTES` (step 1's note) also clears "warnings (1)" in the real
  theme picker; re-bless `tests/golden/real/theme-picker.png` with it.

## Verification 1 (label `p4-theme-base-fix1`)

The 19 confirmed findings of verification 1 (16 defects: spec-4 and defects-7, spec-5 and
defects-4, spec-6 and defects-5 are the same defect seen twice). None is answered as wrong; spec-10
is a spec conflict, sent to the lead below. Each test was shown to fail before the fix (the
failing run kept in the scratch folder `sandbox/lco-p4/p4-theme-base-fix1/before-*.log`) and on
mutants of the fixed code (35 mutants, 33 caught, run with `gen/mutate.py` over `gen/muts1.py` to
`muts3.py` in that folder; the five badge mutants were run again on the refactored `BadgeSlot`;
the two missed ones are listed under the table).

| id | outcome | what changed | test |
|---|---|---|---|
| spec-1 | fixed | `ToastStack.max-w` (0 keeps the 24-font stack): with it the toast grows to its row's width up to `max-w`, so the hide toast says where the game went, whole; the probes pass `max-w: parent.width - 2 fonts` (before: Handheld drew 297.8 px of a 740 px text) | `theme_base_hide_toast_shows_where_the_game_went` |
| spec-2 | fixed | the test 7.3 names: a 1.1 child over base gets base's 1.2 `organizer:tags` and `rules:new` pages with the focus (zones `manage-list`, `rule-tree`; Down and Return edit a row); `_golden-api1` and a 1.2 child that overrides categories without `[screens] params` have `params_pages()` false. The toast and the kept focus of (b) and (c) are the app's (contract note to ui) | `theme_api11_falls_back` |
| spec-3 | fixed | base Extensions draws `Extensions.host-note` as a banner above the list, and "No extensions are installed." only while the host is on (`on` or ''); `recovered` and `off` show the note, not the empty text (7.1) | `theme_base_extensions_host_off_draws_the_note_not_the_empty_text` |
| spec-4, defects-7 | fixed | base's `Card` dims the art of a hidden game to 0.45 (the caption, badges and focus ring stay); the library `Tile` names its art `art` (it already dimmed it) | `theme_base_hidden_games_are_dimmed` |
| spec-5, defects-4 | fixed | `GroupedRows` draws its `Tile` with `show-badges: false` and the look's `BadgeSlot` (`badge-slots`, `badge-round`, on every tile or the focused one, `badges-need-source` as TB-14), stacked and elided at the tile's width (`BadgeSlot.vertical`, `max-w`; the pill is now the inner `BadgePill`); the look's runner mark inset where the look puts it (`mark-at`: under, top-right, bottom-right, bottom-left), capped at the tile's width (`RunnerMark.max-w`, `RunnerBadge.max-w` elides the chip); the slot moves under a top-right mark. Base: 2 slots on every tile, the mark under the tile; the probes: their slot count and mark place from the look | `theme_base_grouped_view_draws_the_looks_badge_slot`, `theme_base_badge_slot_stacks_and_elides_on_a_narrow_tile`, `theme_base_grouped_inset_runner_mark_stays_on_its_tile` |
| spec-6, defects-5 | fixed | `RootKeys` (base `components/rootkeys.slint`): a child theme whose look drives the roots sets `RootKeys.on` in its root's `init`; then LB/RB step `Nav.roots` on Home (the shelf no longer steps 6 tiles), Search and the collection/library view (`libview.slint`); off in base, Handheld and Flow | `theme_base_roots_looks_change_the_root_on_home_collection_and_search` |
| spec-7 | fixed | `PropsList` draws the dirty dot on a dirty pairs row ("Dirty: <id>"); the page tab's dot is labelled "Dirty page: <page>" in base and the probes; the "dirty" entry of `Form.page-icons` is documented in `api.slint` (doc line, acting as lead) and `docs/themes/api-reference.md` regenerated | `theme_base_dirty_pairs_row_and_page_have_their_dot` |
| spec-8 | fixed | the library `Tile` and base's `Card` are `list-item`s labelled "Tile: <game name>" (flat grid, probe grid and grouped view) | `theme_base_tiles_carry_their_game_name` |
| spec-9 | fixed | `FieldList.hide-unknown-group`: base Details passes `organize`, so an unknown Organize field is hidden there (another group's unknown field stays, marked); the probes' Hidden view draws the focused tile's `RunnerMark` | `theme_base_details_hides_unknown_organize_fields`, `theme_base_probe_hidden_view_draws_the_runner_mark` |
| spec-10 | note to the lead | no code change: every manifest keeps `[[nav.roots]]` (6.6), so "declares roots" cannot be the source of `lb_rb_roots`; contract note below | none (spec conflict) |
| defects-1 | fixed | `GroupedRows.want-section` and `want-key`: the tile of the app's selection (`Library.selected-section`, `Library.selected`) takes the focus when it is made or when the selection changes; base's `libview` and the probes bind them (before: A after a return opened the first game) | `theme_base_grouped_focus_returns_to_the_game_the_user_left` |
| defects-2 | fixed | `PropsList`: A is `act()`, Left/Right `lr(d)`: a toggle is set off (Left) or on (Right), a choice of up to 8 entries, a number, a slider and a rating step; Save, pairs, button, link, text, path and disabled rows do nothing | `theme_base_props_left_right_step_only_steppable_rows` |
| defects-3 | fixed | `FilterPanes` draws "Save changes to <name>" from a `for` over every preset (the unrolled lookup read only the first 8) | `theme_base_save_changes_names_the_active_preset_past_the_eighth` |
| defects-6 | fixed | base's layer scrims (add-to-category, picker, dialog, the placeholder layer of `page.slint`) end at `Tk.bar-top`, so a click on the bar's "Close" reaches the bar; `ContextBar` is placed at `Tk.bar-top`; the bar test uses a 1280 x 720 window and screen, so it clicks inside the window | `theme_base_bottom_bar_close_closes_every_layer` |
| defects-8 | fixed | `FilterPanes`: a "Modified" pill while `save-changes` (the filter differs from the applied preset) and each preset row's `summary` under its name | `theme_base_filter_shows_modified_and_preset_summaries` |
| defects-9 | fixed | `BadgeSlot`: a thin progress bar ("Badge progress: <key>") when `progress >= 0`; round mode draws the first letter of the label (a value of up to 2 characters as it is); the text colour is `ink-on(face)`, the style's text or text-on-accent, whichever is further from the face in OKLCH lightness | `theme_base_badge_slot_draws_progress_initials_and_readable_text` |

Mutants not caught: `badge-ink` (the pill's text bound to a fixed colour instead of `ink-on(face)`):
the testing backend cannot read a `Text`'s colour; `ink-on` itself is tested and the text colour
was checked by eye on the golden pictures. `bar-swallow`: a full-width pointer area under the bar
was removed as unneeded (nothing lies under the bar), so there is no code left for it.

### Decisions (verification 1)

| # | Decision | Spec place |
|---|---|---|
| TB-20 | The LB/RB rule of a look reaches base's shared screens (Home, Search, the library view) through a global, `RootKeys.on`, set by the child theme's root; base never sets it. A manifest key would be the lead's (spec-10 note). | 6.0, 7.4 |
| TB-21 | The grouped view's tiles are about six fonts wide: the slot stacks its pills top to bottom and elides a label at the tile's width; the "+n" pill is under the last pill. A look's mark is inset only on the focused tile; under a top-right mark the slot starts below it. | 6.8, 7.4, 7.5 |
| TB-22 | A layer's scrim ends at the top of the bottom bar (`Tk.bar-top`, from `Lco.screen-h`, 1080 when unknown), so the bar's groups take the pointer over every layer. | 6.6 |
| TB-23 | The Extensions empty text means "the host ran and found nothing": only for host `on` or ''. | 7.1 |
| TB-24 | `ToastStack.max-w` defaults to 0, which keeps the old 24-font width for themes that do not set it. | 6.6 |

### Suite (verification 1)

2026-11-24, on the fixed tree (before the commits):

* `make JOBS=3 theme-check`: ok (audit-assets 0 problems; base 0 errors, 1 warning
  `nav-root-unreachable` for `categories`, step 1's contract note; conformance ok).
* `cargo test -p lco-themes -j 3` with `GOLDEN_ALLOW_PENDING=1`: 280 passed, 0 failed (43 in
  `theme_base.rs`; `probe_themes_render`, `probe_input_contract`, `probe_params_pages` included).
  Not run without the variable this round (step 2: then `probe_themes_render` fails on the
  `ui-confirm` states only).
* `make JOBS=3 golden` with `GOLDEN_ALLOW_PENDING=1`: no failure; the harness checks and the eight
  negative controls PASS (`library-focus-wine` and `library-focus-chip` after re-measuring the
  probes' `runner-glyph` and `runner-chip` rectangles, `badge-strip` re-measured for all five),
  `confirm-command`'s control SKIP (ui-confirm); the 53 scenarios exact on two renders; 104 state
  pairs PASS, 12 SKIP, all `pending = "ui-confirm"`.
* `tests/golden/api.sh`: ok, every gallery picture 0 px different.
* `cargo test -p lco-ui -j 3 --no-fail-fast`: 598 passed, 1 failed
  (`the_api_reference_doc_is_the_one_made_from_api_slint`: the widget docs changed after the first
  regeneration); `docs/themes/api-reference.md` regenerated and that test passes; the whole crate
  was not run again (only the doc changed).

Pictures re-blessed after looking at each one (old, new and the changed pixels side by side): 59
state pairs (the grouped library under every library state and layer: no page badge, the look's
slot stacked, the probes' inset mark; base's dimmed hidden art; the probes' Hidden-view mark and
Properties pairs dot; base's filter Modified marker and preset summaries), each with a note in
`tests/golden/UPDATED.txt`, and the scenario golden `tests/golden/hidden.png` (the real app's
Hidden view: the art dimmed). `tests/golden/strict.txt`'s generated block follows the re-measured
rectangles.

### Known limits (verification 1)

* Handheld and Blades inset their mark at the top right of the focused grouped tile, over the
  tile's favourite star (the Favourite badge is in the slot or the "+n"); stand-in looks (L7).
* An inset chip longer than the tile is elided ("Myster..."); the full runner name is on the game
  page and in Details.
* Probe pictures: the page tab's text is now placed by `x` (it was centred), a sub-pixel change of
  the tab labels in `properties-launch`.

### For the final round (verification 1)

* The badge text colour on real token colours (by eye; no test reads a `Text` colour).
* A click on the bottom bar's "Close" over each layer with a real mouse in the real session (L3).

### Contract notes (verification 1)

* lead (spec-10): 6.6 puts `[[nav.roots]]` in every manifest and 6.0 defines `lb_rb_roots` as "the
  loaded theme declares roots"; then base, Handheld and Flow (LB/RB change tabs, 7.4) would show
  "previous / next section". `lb_rb_roots` needs its own source, such as a manifest key
  `[nav] lb_rb = "roots"` (Orbit and Blades), which is also what `RootKeys.on` would read.
* lead (7.3 label list): add "Tile: <game name>" (role list-item) for game tiles.
* themekit: the mock's `form-dirty` case could fill `Form.page-icons` with "dirty" for the System
  page, so a golden shows the tab dot; the library states are all grouped now, a flat variant
  would show base's `Card` badges; `Badges12`'s unknown key could rank about 95 so base's two slots
  show the plain pill of an unknown key.
* ui: fill `Form.page-icons` with "dirty" for a page with dirty rows (the convention is now in
  `api.slint`); the toast and the kept focus of `theme_api11_falls_back` (b) and (c) are the hub's,
  a ui test such as `ui_params_pages_fallback_toast` would cover them; e2e can find tiles by
  "Tile: <name>".
* e2e-gate: the owners row of the verification 1 tests is this row (theme-base); no change asked.

## Verification 2 (label `p4-theme-base-fix2`)

The 6 confirmed findings. None is answered as wrong. For defects-3 the test is fixed and the
behaviour it questions (LB/RB from a page that is no root go to the ends of `Nav.roots`) is kept as
a recorded choice, TB-25, with a note to the lead. Each new test failed on the code before the fix
(the failing runs are `sandbox/lco-p4/p4-theme-base-fix2/before-*.log`), or, for the two test gaps
(defects-1, defects-3), on a mutant of the code it covers. 36 mutants were run on the final tree
with `gen/mutate.py` over `gen/muts.py` in that folder (`mutants-final.log`): 34 caught, 2
equivalent (listed under the table). The mutants that put back the code from before the fix
(`props-before`, `rules-no-follow`, `org-block-off`, `hidden-tile-badges`, `filter-before`,
`editor-sort-base`) fail the final tests too. The probe files were made with the probe generator, whose current copy is
`gen/probes.py` in that folder (TB-9).

| id | outcome | what changed | test |
|---|---|---|---|
| spec-1 | fixed | Each probe's Hidden view sets `tile-badges: false` on its grid and draws the look's `BadgeSlot` on the focused tile (scope tile, the look's slot count and round mode, colours through `Lco.token-color`), where the probe's Library puts it. A page badge such as Installed is no longer drawn on hidden tiles. | `theme_base_hidden_view_draws_the_looks_badge_slot` |
| spec-2 | fixed | Base's game page (the probes use it too) shows the Organize fields the user set, read only, and hides an unknown one. They sit under the chips and the page badges, in two columns of one-line rows (`FieldRow.one-line`, new), with as many whole rows as fit above the bottom bar. With Organize fields, the lower area starts under the buttons on the seam and its spacing is 0.9 u, so three rows fit at 720p. Without them the page is laid out as before. | `theme_base_game_page_shows_the_set_organize_fields` |
| spec-3 | fixed | `PropsList`: a Save row that turns disabled under the focus passes the focus to the last enabled row above it. This happens when `can-save` turns false over the same rows, and when the rows come back after a read-only "Saving..." form. Down and End skip a disabled Save. `RuleList`: it remembers the node whose menu the user opens (Menu or a right-click) and that node's subtree size. When the node count then drops by exactly that size while the focus is on the node's row, the focus goes to its parent group: the last earlier node one level up, searched over the whole tree (`RuleScan`). | `theme_base_focus_leaves_a_save_row_that_turns_disabled`, `theme_base_focus_after_rule_delete_goes_to_the_parent_group` |
| defects-1 | fixed (test) | No code change. A new test has the app move the selection to a game in another group while the grouped Library stays; A must then open that game. The test fails when the `changed wanted` line is removed. | `theme_base_grouped_focus_follows_a_selection_the_app_moves` |
| defects-3 | test fixed; behaviour kept (TB-25), note to the lead | The roots test now asserts the target root. From a root, RB goes to the next root and LB to the previous one, wrapping. From Collection and Search, RB goes to the first root and LB to the last. A reversed step or swapped ends fails it. | `theme_base_roots_looks_change_the_root_on_home_collection_and_search` |
| defects-4 | fixed | `ChoiceIndex` (new widget) finds a choice's index over the whole list. `FilterPanes` uses it for the current sort and grouping, so the Sort and Group panes open on that row, and LB/RB land on it. The rule editor's Sort row in base and the probes shows the sort's label. | `theme_base_sort_and_group_past_the_sixteenth_are_found` |

Equivalent mutants (not caught, and they cannot change the result):

* `rules-parent-incl` (`j <= before` in `RuleScan.parent`): when the count's handler runs, the
  layout still holds the rows from before the change. Row `before` is then the deleted node itself,
  which is deeper than its parent, so the search returns the same parent.
* `rules-note-in-take-focus` (also remember the node in `take-focus`): when the screen takes the
  focus back before the tree changes, it records the same node the menu did. When both changes come
  in one frame, the count's handler runs first. Both orders are in the test.

### Decisions (verification 2)

| # | Decision | Spec place |
|---|---|---|
| TB-25 | LB/RB on a page that is no root (Collection, Search) go to the first root (RB) or the last (LB). The theme cannot tell which root such a page was opened from: `NavRoot.active` is "route equal", and Nav has no history. The hint "previous / next section" therefore names the ends there (note to the lead). | 6.0, 7.4 |
| TB-26 | A disabled Save row takes the focus only when no other row can: not after a save, not with Down, not with End. | 6.0, 6.2 |
| TB-27 | Lookups over a whole list without a loop (Slint has none): one zero-high row per entry, whose width holds the answer. A vertical layout's preferred width is its widest row, so it gives a maximum, and a 1 px high row per match gives a count and each match's rank. Used by `ChoiceIndex`, `RuleScan` and the game page's Organize block. Inside a `changed` handler the layout can still hold the previous model. So `RuleList` reads there only the rows above the deleted node (the same before and after), and it takes the subtree size when the menu opens. | 6.0, 6.7, 6.10 |
| TB-28 | The game page shows the Organize fields as a summary: two columns of one-line rows, whole rows only, under the buttons on the seam. Details lists every field and wraps long text. | 6.2, 7.2 |
| TB-29 | A rule-node delete is recognised by the node count dropping by exactly the subtree of the node whose menu was opened. The ids are tree paths, so the next sibling takes the deleted node's id and the id cannot show the delete. The memory is used once, by the next change of the count. | 6.0, 6.10 |

### Suite (verification 2)

2026-11-24, on the fixed tree (`b47130c` and this record):

* `make JOBS=3 theme-check`: ok (audit-assets 0 problems; base 0 errors and 1 warning,
  `nav-root-unreachable` for `categories`, as before; conformance ok). `lco-theme check` and
  `lco-theme conformance` on the four probes: ok.
* `cargo test -p lco-themes -j 3 --no-fail-fast` with `GOLDEN_ALLOW_PENDING=1`: 286 passed, 0
  failed (49 in `theme_base.rs`). It was not run without the variable; then `probe_themes_render`
  fails on the `ui-confirm` states only, as in step 2.
* `make JOBS=3 golden` with `GOLDEN_ALLOW_PENDING=1`: no failure. The harness self-tests and the
  negative controls pass, except `confirm-command`'s control, which is skipped (ui-confirm). The 53
  scenarios are exact on two renders. 104 state pairs pass and 12 are skipped, all
  `pending = "ui-confirm"`.
* `tests/golden/api.sh`: ok, every gallery picture 0 px different.
* `cargo test -p lco-ui -j 3 --no-fail-fast`: 599 passed, 0 failed, 3 ignored. This includes
  `the_api_reference_doc_is_the_one_made_from_api_slint`; `docs/themes/api-reference.md` was
  regenerated for `ChoiceIndex` and `FieldRow.one-line`.

Pictures re-blessed after looking at each (old, new and the changed pixels side by side):
`hidden-view` of the four probes. Only the pills changed: the page badge Installed is gone from
every tile, and the focused game has no tile badge, so its slot is empty. Each pair has a note in
`tests/golden/UPDATED.txt`. No golden state shows the game page, and the app on this branch sends no
Organize fields, so no scenario golden changed (`make golden`: all exact).

### Known limits (verification 2)

* The game page at 1280 x 720 shows three rows (six fields) under a one-line title, the chips and
  the page badges. Fields after those are not drawn on the game page; Details lists them all. The
  block is read only and takes no focus.
* An Undo that removes a different subtree of the same size as the menu's node, while the focus is
  still on that node's row, is taken as that node's delete, and the focus goes to the node's parent.
* A Properties form whose rows are all disabled keeps the focus on its disabled Save, because no
  other row can take it.
* `lco-theme conformance themes/_test-hostile` times out after 120 s, before this fix and after it.
  The hostile theme calls the app's callbacks on every frame, and `theme-check` does not run it.

### For the final round (verification 2)

* The game page's Organize fields in the real app, once ui fills `Library.selected.fields` with
  `group = "organize"`. The app on this branch sends none. The fields were checked with a mock patch
  that was not committed; the pictures are `sandbox/lco-p4/p4-theme-base-fix2/view/fx/shots/*.png`.
* Delete a rule node from the real menu (Menu and a right-click), and save the real Properties form
  until Save turns disabled, on base and the probes (ui's `ui_focus_after_rule_delete` and
  `ui_focus_save_row_disabled`).

### Contract notes (verification 2)

* lead (defects-3, TB-25): from Collection and Search, LB/RB go to the ends of `Nav.roots`. Either
  6.0 says that a page which is no root steps from the ends, or the app tells the theme which root a
  page belongs to (for example `NavRoot.active` true on the root a page was opened from).
  `RootKeys.index` would then read that.
* lead (docs): two widget additions, `ChoiceIndex` and `FieldRow.one-line`, are documented in
  `docs/themes/api-reference.md` (regenerated). `FieldList` is unchanged.
* ui: the theme remembers a rule node when its menu opens (Menu or a right-click). The app's
  delete must remove the node with its whole subtree in one rewrite of `Rules.nodes`. Then
  `ui_focus_after_rule_delete` sees the focus on the parent group. `ui_focus_save_row_disabled` can
  cover both cases: `can-save` false over the same rows, and a "Saving..." form with disabled rows.
* ui: the game page reads `Library.selected.fields` entries with `group = "organize"` (an unset
  one with state "unknown", which the page hides), as 7.2 names them.

## Verification 3 (label `p4-theme-base-fix3`)

The 5 confirmed findings are fixed. None is answered as wrong. For spec-2 the row took option (a):
the themes follow 6.10 item 6. The conflict with 6.0's table is TB-30, with a note to the lead and
one to themekit. Each new test failed on the code before the fix (`98f6dc3` with the new tests).
The failing runs are `sandbox/lco-p4/p4-theme-base-fix3/before-*.log`. 36 mutants were run with
`gen/mutate.py` over `gen/muts3.py` in that folder (`mutants.log`); 35 were caught. The one not
caught removed `init => { seen-phead = phead }` from the first fix (`e6b271e`), and it showed that
the first value of `phead` can arrive as a change: the golden state `filter-panel-presets-dirty`
opened one row too low there. The second commit takes `seen-phead` again in `open-pane` and drops
the `init`. Its mutant (`phead-open-no-seen`) is caught by case (h) of the defects-1 test, which
sets the page before the theme starts, as `lco-theme dev` does; that case failed on `e6b271e`
(`before2-presets-open-before-start.log`). The probe files were made again with the probe
generator, `gen/probes.py` in that folder (TB-9).

| id | outcome | what changed | test |
|---|---|---|---|
| spec-1 | fixed; note to ui | Base's and the probes' `add-to-category` and `picker` layers open on `Picker.selected` (0 by default) and follow it while the layer is open. `PickerList` clamps it to the list (`cur`). Once ui sets `Picker.selected` to the new row's index, 6.4's "New category..." then OK can reopen the picker with the focus on the new row (contract note). | `theme_base_picker_opens_on_the_row_rust_names` |
| spec-2 | fixed (option a); TB-30, notes to the lead and themekit | `RuleList.page(int)` is a new callback (LB -1, RB +1). On Orbit and Blades, LB/RB in the rule editor call the look's root step (`Look.step-root`). Base's rule editor does the same through `RootKeys.step` when a child theme sets `RootKeys.on`. Base, Handheld and Flow keep the keys inert there. The probes' roots bar on the Library takes a click on each enabled root and calls `Nav.go(route, params)`. The app's guard (6.10 item 6) sees these `Nav.go` calls. | `theme_base_roots_looks_leave_the_rule_editor_by_lb_rb_and_the_top_bar_by_click` |
| spec-3 | fixed | The Filter row's "N selected" counts every value of the facet: a 1 px row per value that is on, inside the facet's row; include, exclude and a 1.1 value (`state` '' and `active`) count. `BadgeSlot` counts every badge in scope and stops drawing at the first badge in scope past the slots (`cut`, read from the rank rows of `rk`). The stacked slot lays its pills out in a vertical layout whose rows are 0 or one pitch high. No fixed length is left in these two (TB-27, TB-33). | `theme_base_long_facets_and_badge_lists_are_counted_whole` |
| spec-4 | fixed | The probes' `Look.step-root` follows TB-25 from a page that is no root: RB goes to the first root and LB to the last. The empty zone of the Orbit and Blades Hidden view maps PageUp and PageDown to it. | `theme_base_probe_empty_hidden_view_lb_rb_go_to_the_ends_of_the_roots` |
| defects-1 | fixed | `FilterPanes` moves its Presets focus with the header rows. When "Save changes to <name>" (row 0) comes or goes, `current` moves by the change, on the Presets pane only and never below 0 (`changed phead`; the count is taken again when the panel opens). An apply keeps the applied preset, and a delete of the active preset lands on the next one. A row that comes in moves nothing, and a save-new keeps "Save current as preset". When row 0 itself leaves, the row now in its place has the focus (6.0, TB-32). | `theme_base_presets_focus_stays_on_its_row_when_the_header_row_changes` |

### Decisions (verification 3)

| # | Decision | Spec place |
|---|---|---|
| TB-30 | On a look whose top level is `Nav.roots` (Orbit, Silver Blades, and a child of base with `RootKeys.on`), LB/RB in the rule editor step the root through `Nav.go`. 6.10 item 6 names this exit and its `probe_input_contract` case. 6.0's `rule-tree` row says "none", and its roots paragraph leaves `rule-tree` out (note to the lead). On base and the looks that drive tabs, the keys stay inert there. A click on a root in a probe's roots bar goes to that root (D43). | 6.0, 6.10, 7.4 |
| TB-31 | A picker layer reads `Picker.selected` when it opens and follows it while it is open. 0 is the default, and the list's own clamp keeps a row past the end on the last row. Rust names the row; the theme never keeps a focus of its own across openings. | 6.4 |
| TB-32 | The Presets pane's focus index counts the header rows and moves with them. When row 0 ("Save changes to <name>") itself leaves, the row now at its place takes the focus (6.0, the next row): after "Save changes" the focus is on "Save current as preset". | 6.0, 6.7 |
| TB-33 | TB-27 by rank: in a layout of 1 px rows per match, a row's y is its rank, so a row whose width depends on its own rank gives a lookup by rank (`BadgeSlot.cut`, the first badge in scope past the slots). | 6.7, 6.11 |

### Suite (verification 3)

2026-11-24, on the fixed tree (`ee051e4`):

* `make JOBS=3 theme-check`: ok (audit-assets 0 problems; base 0 errors and 1 warning,
  `nav-root-unreachable` for `categories`, as before; conformance ok). `lco-theme check` and
  `lco-theme conformance` on the four probes: ok (2 warnings each, `id-mismatch` and
  `nav-root-unreachable`, as before).
* `cargo test -p lco-themes -j 3 --no-fail-fast` with `GOLDEN_ALLOW_PENDING=1`: 291 passed, 0
  failed (54 in `theme_base.rs`). On the first fix (`e6b271e`) the same run failed in
  `probe_themes_render` on `filter-panel-presets-dirty` of base (4.98 % of the pixels: the focus one
  row too low); the second commit fixed the widget, so the baseline stays. It was not run without
  the variable; then `probe_themes_render` fails on the `ui-confirm` states only, as in step 2.
* `make JOBS=3 golden` with `GOLDEN_ALLOW_PENDING=1`: exit 0. The harness self-tests and the
  negative controls pass, except `confirm-command`'s control, which is skipped (ui-confirm). The 53
  scenarios are exact on two renders. 104 state pairs pass and 12 are skipped, all
  `pending = "ui-confirm"`.
* `tests/golden/api.sh`: ok, every gallery picture 0 px different.
* `python3 -I scripts/gen-theme-api-doc.py --check` (what lco-ui's
  `the_api_reference_doc_is_the_one_made_from_api_slint` runs): ok after the regeneration.
  `cargo test -p lco-ui` was not run this round.

No golden picture changed, so none was re-blessed.

### Known limits (verification 3)

* `Look.root-index` and `RootKeys.index` still look at the first eight roots (a function of a
  global cannot hold the layout of TB-27). Base has five roots, the probes take no extension roots,
  and extension roots are phase 10. From a ninth root, LB/RB would go to the ends (TB-25).
* After "New category..." and OK, the picker reopens on row 0 until ui sets `Picker.selected` (no
  test can show the real flow on this branch).
* A Presets header row that leaves and comes back with no key pressed in between brings the focus
  back to that row.

### For the final round (verification 3)

* 6.4 in the real app: "New category...", type a name, OK; the picker reopens with the new category
  checked and focused (once ui sets `Picker.selected`).
* Orbit and Blades with a real pad and mouse (L3, L7): LB in a dirty rule editor opens the guard and
  the root does not change; a click on a root in the Library's top bar.

### Contract notes (verification 3)

* ui (spec-1): when the "New category..." OK reopens `add-to-category`, set `Picker.selected` to the
  new row's index. Other pickers can open on the current value the same way (`rules-sort` on the
  playlist's sort, a one-of `form:` picker on the row's value). The layer follows `Picker.selected`
  while it is open, so a rewrite after `toggle-id` should keep it on the same row, or leave it
  unchanged. `crates/lco-ui/src/api/fill.rs` carries `picker_selected` with its default only.
* lead (spec-2, TB-30): 6.0's `rule-tree` row gives LB/RB "none", and the roots paragraph does not
  list `rule-tree`, while 6.10 item 6 names "LB/RB on Orbit and Silver Blades" as a way out of a
  dirty editor, with a `probe_input_contract` case. The themes follow 6.10. Either 6.0's roots
  paragraph adds `rule-tree` (with `lb_rb_roots` the hint reads "previous / next section" there), or
  6.0 wins, and the themes drop `RuleList.page` and 6.10 item 6 drops LB/RB. The roots bar's click
  needs no new label: the tests find each root by its text.
* themekit (spec-2, spec-4): `probe_input_contract` can now hold the 6.10 item 6 case on Orbit and
  Blades: `rules:<id>` with `Rules.dirty` true, LB logs `Nav.go(<previous root>)`. The mock has no
  guard, so the case checks the call, and ui's `ui_rules_guard_any_exit` checks the guard. 6.0 also
  asks for a Hidden view case: on an empty Hidden view (`MockCase::Empty`), RB logs
  `Nav.go(<first root>)` and LB logs `Nav.go(<last root>)`.
* lead (docs): `RuleList.page` and the new notes of `BadgeSlot` and `FilterPanes` are in
  `docs/themes/api-reference.md`, regenerated by `scripts/gen-theme-api-doc.py`.
