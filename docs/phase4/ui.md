> Historical: describes the old Hub host and themes deleted 2026-12-19; copy in ~/Documents/Foyer-shelved-themes-reference

# Phase 4 ui row, M2

Spec 12.1 M2 (ui), branch `phase4-ui` (worktree `.worktrees/p4-ui`). Each step of the row adds a section. Only
hidden runs (`tests/bench/run-hidden.sh`, nested `kwin_wayland --virtual`); no input reached the real session.

## Step 1 of 4 (label p4-ui-s1, 2026-11-25)

This step was built by two agents: the first was stopped at about 03:40 so the build could be restarted with
install steps (not a defect); the second (this record) read its commits, its scratch notes and its uncommitted
work, kept what matched the spec, fixed what did not and finished the rest.

**Merge.** `phase4` merged first (4095944, `phase4` at 82344e6): every M1 row and the settled
`docs/phase4/api-*.md` files. Two conflicts, both resolved by keeping both sides: `docs/phase4/record.md` (rows
of other agents) and one key pattern in `hub_tests_p4.rs` (`ui_models_not_reset_100_presses`: after the merge Up
from the first grouped row reaches the header, so the 100 presses use a key cycle that stays in the rows). Code
was written only against the settled signatures of the api files.

Commits, all "p4 ui: ...":

| Commit | What |
|---|---|
| 4095944 | merge `phase4` |
| 796e829 | `game_row` and `detail_of` read play time through `lco-base` (5.5) |
| e9b1720 | ways in to Hidden games and Categories, Hide and Unhide, toasts with Undo, a tab per category, the identity job's reconcile; phase 3 scripts follow |
| 863b27f | app lock at start, one shared state.db, in-memory state for demo data, the vanished tab |
| 7d9a6eb | the scripts the new tabs and menu rows broke (`library.sh`, the `--snapshot` scenarios), the pointer unit test out from behind the `e2e` feature, `ui_undo_last_row`, `ui_menu_empty_never_opens` (e9b1720 alone fails `e2e-library`, `lint-partial` and the `--snapshot` key paths; see Deviations) |
| 22f02c8 | `Library.empty-reason`, a failed registry read keeps the tabs, `ui_menu_undo_not_default`, `ui_undo_pad_after_last_game_hidden` |
| 3b87121 | `ui_drawn_tabs`, `ui_drawn_hidden_view`, `ui_drawn_context_menu_rows` |
| 262f210 | `Actions.menu-state` |
| 9ce20bb | themekit's host-window test (`crates/lco-themes/tests/hosting.rs`, merged in 4095944) reads the confirmation window's labels |
| c02dcc8 | opening the Hidden view and Back keep each page's own place (`opening_the_hidden_view_keeps_the_library_place`) |
| 41785a8 | the `--snapshot` keys after `#` are pad keys again (the golden `game-more-pad` had lost its pad glyphs since M1) |
| 52290ec | every page but the Hidden view counts as the Library's side for `refocus` (golden `hidden` back to 0 px) |
| (this) | this record |

### What was built, by spec section

**5.5, R1-6, R2-1 (play time).** `PlayFacts::of(&Game)` in `hub.rs` asks `lco_base::play` once per game
(`play_total_unknown`, `masked_for_steam`, `is_steam`); the local `is_steam` is deleted. `game_row`: an unknown
total is `playtime-s = -1` with "Playtime unknown" (Steam) or "No playtime recorded", never 0, and it is left out
of the subtitle; `last-played-s = -1` when masked or absent; "Never played" only when Lutris has a record that
says so. `detail_of`: the same, plus its own field `last_started_lutris` ("Last started in Lutris", group stats,
source `lutris`, text "Last started in Lutris: <when>") for a masked Steam game with a start (R2-1: the Lutris
date only in its own field).

**4.7 identity (`identity.rs`, 12.1 "its first commit").** `scan_state` fills `SourceRow.detail` with
`lco_base::detail_suffix` (done in M1, kept). `clean_stale_categories` passes the backup folder to
`lco_core::categories::clear_game_categories`, which since the lutris merge takes the id-reuse snapshot
(`pga-snap.*`) before the delete and refuses the clear when the snapshot fails (the mark stays, the next load
retries; L1-9), so no own `categories::snapshot` call is needed. The identity job (`Hub::make_identity`, on a
worker) also reads pga.db's categories (`read_pga_categories`, a `Writer` under `WritePolicy::Off`, read only),
runs `reconcile_console_categories` (only with a library root, so a scan that `check_signature` refused never gets
there) and hands back `console_categories()`; `apply_identity` keeps them as `Hub.cat_rows` and shows the
reconcile's one summary toast. A registry that cannot be read is `None` and the tabs of the last load stay (an
empty list would take every category tab away and say the selected one was deleted).

**4.6 one console per data folder.** `main.rs` takes `AppLock::take(app::app_lock_dir(..))` right after the lutris
row's dispatch block, before the config, the backend, the library and any write; `--fake` and `--snapshot` take
none. The folder is the one `ext_paths_for` gives a run on Lutris data: a normal start the user's own (also when
it then falls back to demo data), a sandbox the fixture's, any other test run its scratch folder. A held lock
prints "Lutris Console is already running." and exits 0. Then `applock::enforce(true)`: only the holder migrates,
recovers or creates state.db.

**4.6, D71 one state.db connection; `attach_ext_host_async` keeps it.** The attach opens state.db first on its
worker (`app::open_state`, `StateDb::open`, so the app lock holder migrates), hands it to the host
(`HostConfig.shared_state`) and keeps it as `Hub.state` when `ExtHost::new` fails (host-state `off`, the keys still
come from state.db, organizing writes work). A host that starts without the host lock still shares the state.

**4.5, 4.9 demo data.** `BuildOpts.memory_state` (set when the world has no Lutris paths: `--fake` and the
fallback to demo games): `Hub::use_memory_state(app::memory_state())` before the host, so the hub and the host
share an in-memory state.db and the data folder's state.db, its backups and the Lutris folder are not written.
The toast "Demo data: nothing is saved"; the fallback's sticky notice ends with the same words. A `--script` run
on another root than the one state.db knows: `check_signature` refuses the scan, so no identity row, no reconcile
and no registry write.

**6.5 library tabs.** `Hub::tab_defs()` is the run-time list: All, Favourites, Recent (`TABS`), then every
registry row `on_strip()` (pinned, not `gone-in-lutris`, not `deleted`), in `natural_cmp` order of the name, id
`cat:<registry id>`, kind `category`; a category whose fold is a built-in title (`RESERVED_FOLDS`) shows as
"<name> (category)". No cap: 12 Lutris categories, 40 of the user's and a new one are all tabs (the base strip
scrolls; its golden `library-tabs-many` is theme-base's). A category tab lists the games whose Lutris categories
hold its exact `lutris_name`. `Library.select-tab-id` selects by id. No runner tab.

**6.0 (v1-3) the vanished tab.** When the selected tab leaves the list (switched off, deleted, gone in Lutris,
merged away) the rebuild selects its left neighbour in the old list (All when it has none) and one toast says
why: "<name> is no longer on the tab strip", "<name> was deleted", "<name> is gone in Lutris". An id that was
never on the strip this run falls back to All silently.

**6.6 ways in.** Core actions `nav.categories` ("Categories", order 21) and `nav.hidden` ("Hidden games (n)",
order 22, greyed at 0 with the hint "No games are hidden", rebuilt when n changes) with their handlers in
`Hub::invoke` (`go`, which closes the layers); `categories` in `REACHABLE_ROUTES` and `NAV_REACHABLE_ROUTES` (one
line in `crates/lco-themes/src/manifest.rs`), `filter` in `REACHABLE_LAYERS`; `build_nav_roots` gives a theme's
`hidden` root only while n > 0, with `NavRoot.count = n`, and its `categories` root always. A category tab's menu
(`menu-target-kind = collection`) has "Show on tab strip" (`collection.pin`, checked while pinned, written at once
on a worker, no confirmation, no Undo) and "Manage categories" (`nav.categories`); All, Favourites and Recent have
only the Undo rows, so their Menu is inert when none is pending.

**6.6, 6.1 Hide and Unhide.** `game.hide` ("Hide game") and `game.unhide` ("Unhide game", the first row of a
hidden game's menu in every view) close every layer at once (`close_layers`) and the write runs on the worker; the
game page stays (phase 3 left it) and its row flips; in a list `Hub::refocus` moves the focus when the write lands
(the next game, else the last, else zone `empty`). Toasts: "<name> hidden. Find it in Main menu > Hidden games"
on every hide and "<name> is back in your library", each with Undo for 10 s (`UNDO_FOR`); a write an Undo started
says the new state and offers no Undo. The undo list keeps three, newest first, each with its own clock (6.0
rule 5). `Toasts.activate(id)` runs the toast's Undo through the same writer (D35). The Undo rows are the last
rows of a context menu (`undo:<token>`, "Undo: Hide <name>", group `undo`), and a menu with no rows never opens
(6.0 rule 1); in zone `empty` Menu opens the Undo menu (kind `undo`) while one is pending.
`Actions.menu-state` says whether the menu's game is `normal`, `running` or `hidden` (7.1).

**6.6 (r28-SK-2) the last hidden game, and R2-8.** Unhiding the last game of the Hidden view leaves the page on
zone `empty` with `Library.empty-reason = "no-hidden"` and the Undo; there is no automatic pop. The Hidden view
lists `installed && hidden` games whatever the tab, the search text or the setting (the filter and the preset do
not exist in the hub yet). X there is the sort. `Library.empty-reason` is also `empty-category` on an empty
category tab and `no-games` when no game is visible.

**12.1 shared files.** The phase 3 scripts follow the new main menu (two rows after Library: Categories and
"Hidden games (1)", the synthetic fixture hides 900005), the menu order (Unhide first: `RRRAA`) and the toast
texts: `tests/e2e/run.sh`, `themes.sh`, `extensions.sh`, `extensions-hostile.sh`, `focus.sh`, `library.sh` (the
fixture's Lutris categories "Bench" and "Favorites" are tabs now, and the tab walk waits for `applied:`), and
`tests/golden/real.sh`; the `--snapshot` scenario scripts in `snapshot.rs` press one more Down (the snapshot world
hides no game, so the greyed Hidden row is skipped).

### Tests (spec ids) and their status

All in `cargo test -p lco-ui` (gate step `check`, the workspace `cargo test`, and `merge-ids`); the `app_*`,
`demo_*`, `fallback_*` and `script_*` ids are integration tests in `crates/lco-ui/tests/app.rs` that start the
real app hidden. Each was shown to fail under a change of the code it covers (mutations, each applied, run and
put back by `~/Dev/sandbox/lco-p4/p4-ui-s1/mutate.py`; 60 of them, all failed as they must (two,
`w16` and `l2`, passed on a first run with a weaker mutation or test and failed after the fix); log
`~/Dev/sandbox/lco-p4/p4-ui-s1/mutate.log`, the runs in `fail/`).

| Id | Status | Notes |
|---|---|---|
| `ui_game_row_unknown_playtime` | pass, partly | the group "No value" half of 5.5 waits for the group modes |
| `ui_detail_fields_steam_unknown` | pass | |
| `ui_main_menu_hidden_row` | pass | |
| `ui_main_menu_categories_row` | pass | |
| `ui_nav_root_hidden_count` | pass | |
| `ui_collection_menu_rows` | pass | |
| `ui_collection_menu_pin_row` | pass | |
| `ui_hide_toast_says_where` | pass | |
| `ui_toast_activate_undo` | pass | |
| `ui_hide_closes_menu_refocus` | pass | |
| `ui_hidden_last_unhide_stays_empty` | pass | pad events, base theme |
| `ui_hidden_view_ignores_filter` | pass, partly | tab and search; the filter and preset half joins the filter panel (6.7) |
| `ui_hidden_x_is_sort` | pass | |
| `ui_hidden_setting_kept` | pass | |
| `ui_undo_last_row` | pass | |
| `ui_menu_empty_never_opens` | pass | |
| `ui_menu_undo_not_default` | pass | pad, and End through `testkit::key` |
| `ui_undo_pad_after_last_game_hidden` | pass, partly | cases 1, 2 and 4; case 3 (Remove from category) joins that row |
| `ui_drawn_main_menu_ways_in` | pass | |
| `ui_drawn_tabs` | pass | |
| `ui_drawn_hidden_view` | pass | |
| `ui_drawn_context_menu_rows` | pass | |
| `ui_tabs_no_runner` | pass | |
| `ui_tabs_lutris_category_has_tab` | pass | the real reconcile from a hand-made pga.db in the identity job |
| `ui_tabs_builtin_name_suffix` | pass | |
| `ui_tabs_user_category_always_pinned` | pass, partly | categories only: playlists are not tabs yet |
| `ui_tab_vanishes_selects_neighbour` | pass | four cases (decision U1-9 on the zone) |
| `ui_identity_clear_takes_snapshot_first` | pass | in `identity.rs` |
| `app_migrates_while_host_lock_held` | pass | in process (decision U1-4) |
| `app_second_instance_exits` | pass | hidden, real app (decision U1-3) |
| `app_lock_released_on_kill` | pass | hidden, real app, SIGKILL by PID |
| `demo_leaves_state_db_untouched` | pass | hidden, `--fake --script` |
| `fallback_demo_leaves_state_db_untouched` | pass | hidden, `LCO_LUTRIS_DATA_DIR` at a missing folder |
| `script_other_root_writers_off` | pass | hidden |

Tests under plain names (not spec ids): `the_state_db_is_kept_when_the_host_cannot_start`,
`demo_data_uses_an_in_memory_state_db`, `the_tabs_stay_when_the_registry_cannot_be_read`,
`the_menu_state_follows_the_target_game`, `opening_the_hidden_view_keeps_the_library_place`. Phase 3 tests that changed with 6.6:
`hiding_the_game_you_stand_on_keeps_its_page` and
`hiding_a_game_from_its_pages_menu_closes_the_menu_and_keeps_the_page` (renamed; the hardening row r26-BS-8
cites the old name, which the test's comment keeps, so no hardening record is edited).

### Suite (code at 52290ec, logs in `~/Dev/sandbox/lco-p4/p4-ui-s1/suite/`)

Two runs of `make JOBS=3 check-partial MERGE=ui` (the first, `check-partial.log`, from 262f210 while the last
commits went in; the second, `rerun-gate.log` and `rerun-lint.log`, the steps the late commits touch, at 52290ec
through `LCO_GATE_STEPS` with `KEEP_GOING=1 LCO_GATE_MERGE=ui`):

| Step | Result |
|---|---|
| check | green at 52290ec (837 s): fmt, clippy both ways, check-docs, the workspace `cargo test` (2020 passed in 74 binaries). The first run was red in themekit's `hosting.rs` only, fixed in 9ce20bb |
| lint-partial, helper-test, theme-check | green at 52290ec |
| e2e, e2e-startup, e2e-library, e2e-themes, e2e-ext, e2e-focus | green at 52290ec |
| install-test, core-readback, core-integration | green (first run) |
| golden, golden-api, golden-real | red: the pictures below change on purpose and are not re-blessed; the rest are `ok`, the ui-confirm and later states `SKIP pending` |
| merge-ids | red (first run): 416 ok, 15 failed, 141 matched no test. The 15: the `bench_*` ids (`lutris-console --bench`, R1-7, a later ui step), `golden:real:*` states and their negative controls of later steps (`SKIP pending`, no PASS line), `golden:confirm-delete-category` and `golden_negative_control_confirm-command` (pending ui-confirm). The 141 are ids of later ui steps and rows (`ui_hints_zones`, `ui_properties_*`, `ui_undo_two_edits_in_10s`, `ui_fake_writes_nothing`, ...) |

`cargo test -p lco-ui --features e2e -j 3` at 52290ec: 725 passed, 3 ignored; the e2e integration tests 7 passed.

A hidden run of the real app (`~/Dev/sandbox/lco-p4/p4-ui-s1/realcheck/run.sh`, synthetic fixture, base
theme, `--features e2e`): Menu on a game > Hide game closes the menu, the toast says "Alpha Strike hidden. Find it
in Main menu > Hidden games" with Undo, the Library shows 7; Main menu shows "Categories" and "Hidden games (2)";
the Hidden view lists 2; Unhide twice (each closes the menu, "... is back in your library") leaves "No hidden
games. Press B to go back."; Menu there opens "Undo: Unhide Delta Quarry", A hides it again; B goes back. All
33 lines PASS, no process left.

### Decisions

* U1-1. The app lock folder is decided before the library is read, by the rule of the extension paths with "a run
  on Lutris data" assumed: a normal start that then falls back to demo data still holds the user's lock.
* U1-2. `AppLock::take` failing with an I/O error does not stop the start: logged, no lock, the owner check stays
  on (state.db then opens only when it needs no migration).
* U1-3. `app_second_instance_exits` holds `app.lock` from the test process (`lco_state::AppLock`, the same flock
  the console takes) instead of a second hidden console: two hidden runs on one fixture fail run-hidden's
  leftover check (each sees the other's process). `app_lock_released_on_kill` does run a real first console; it
  finds its PID by the process name `lutris-console` and the fixture's `LGUI_FIXTURE` and kills only that PID.
* U1-4. `app_migrates_while_host_lock_held` is in process (`hub_tests_m2.rs`): the host lock lives in the
  sandbox's private runtime folder, which no other process can reach in a hidden run. The test takes the real
  app lock and switches the check on; a guard switches it off before the lock drops.
* U1-5. The in-memory state.db also serves the demo fallback's extension host; after the fallback adopts the real
  library the state stays in memory until the next start (the toast already says to restart).
* U1-6. The pin write and the registry read after it run on a worker (`toggle_pin`): the UI thread never takes the
  state.db mutex (spec 9).
* U1-7. `read_pga_categories` uses a `Writer` under `WritePolicy::Off("a read")` with no backup folder: it only
  reads, and keeps `lint_write_sites` and `lint_ui_no_db` clean.
* U1-8. The vanished tab's left neighbour is taken from the list as it was before the change.
* U1-9. The vanished tab does not write `Nav.zone`: "keeps focus on the strip" (6.0) is read as "does not move
  it". After "Show on tab strip" off the theme's focus is still on the strip; when a reload takes the tab away
  while the user is in the grid, the grid of the new tab keeps the focus and `refocus` places it.
* U1-10. A failed read of the category registry keeps the tabs of the last load (`StateScan.categories` is an
  `Option`), so no "was deleted" toast is made up.
* U1-11. `Library.empty-reason` is filled for the views this step builds (`no-hidden`, `empty-category`,
  `no-games`); `filtered-out` and `playlist-empty` come with the filter panel and the playlists.
* U1-12. `Actions.menu-state`: `running` wins over `hidden` (a hidden game can run); empty for a menu that is not
  about a game.
* U1-13. `refocus` (D82) treats the Hidden view as one page family and every other page as the Library's: moving
  between the two families is a page change, so the page's own memory (`Nav::recall`, clamped by `go`) places
  the focus and the leave rule neither carries the Library's index into the Hidden view nor writes the Hidden
  view's index into the Library's memory. Library and collection tabs stay one family (the tab-switch rule).
* U1-14. The `--snapshot` scripts send the keys after `#` as pad keys (`Device::Pad` through `testkit::key`), so
  the pad goldens show pad glyphs again.

### Deviations, with the reason

* The host note when another process holds the host lock stays phase 3's text ("Another process runs the
  extensions: close it (a second console or `lco-ext run`). Extensions start here when it ends."), not 4.6's
  quote "Another process is running the extension host": the e2e scripts and the hardening tests read the old
  text, and the meaning is the same.
* The tab menu has no Rename, Delete and Edit rules rows yet (6.0 row `top`): their handlers `collection.rename`
  and `collection.delete` exist; the rows come with the Categories page step.
* The scripts e9b1720 broke were fixed one commit later (7d9a6eb), not in the same commit: e9b1720 alone is red in
  `e2e-library` and `lint-partial`.
* The game menu keeps the phase 3 order of its other rows (Play, Details, Favourite, Hide game, Add to category,
  Properties; Details is left out on the game page), with Unhide first and the Undo rows last. The 6.1 order
  (Favourite, Add to category, Remove from category, Tags, Status, Hide game, Properties, Details) is set by the
  step that adds the missing rows, so the scripts' key paths and the menu goldens change once.

### Reuse

`lco_base::play`, `fold`, `natural_cmp`, `detail_suffix`; `lco_state` (`AppLock`, `applock::enforce`,
`StateDb::open_memory`, `reconcile_console_categories`, `console_categories`, `set_category_pinned`,
`create_console_category`, `category::ATTN_*`); `lco_core::categories` (`Writer::pga_categories`,
`clear_game_categories` with its snapshot, `RESERVED_FOLDS`, `builtin_names`); `lco_ext::HostConfig.shared_state`,
`ExtHost::shared_state`; the hidden harness of `tests/app.rs`, the rig of `hub_confirm_tests.rs` and the drawn
helpers of `drawn.rs`. Nothing new from outside the workspace.

### Files outside the ui row

* `crates/lco-themes/src/manifest.rs`: `categories` in `NAV_REACHABLE_ROUTES` (the one line 12.1 gives ui).
* `crates/lco-themes/tests/hosting.rs` (themekit's test): the title and the buttons of the confirmation window are
  found by the labels the ui row's `ConfirmScreen` gives them ("Confirm title: ...", "Confirm button: ..."); the
  test failed in `check` after the merge. Note for themekit: please keep the labelled names.
* `tests/lint/ui_no_db.allow` (e2e-gate's file): two permanent lines (`app.rs` `open_state`, `memory_state`), and
  the lines for `set_ext_host` and `make_identity` removed (both run on workers now); without it `lint_ui_no_db`
  fails. Note for e2e-gate: please keep these lines.
* The phase 3 scripts of the 12.1 shared-files table (the lines this step broke).

### Contract notes (exact text for the lead's files)

1. `themes/lco/api.slint`, the comment of `Library.tabs`: "ids are `all`, `favourites`, `recent` and
   `cat:<console_category id>` (never the Lutris id); `Collection.kind` is `category` for a category tab; a
   category whose fold equals a built-in title is titled \"<name> (category)\"."
2. `docs/api.md`, core actions: "`game.hide` is labelled \"Hide game\"; `game.unhide` \"Unhide game\" (icon
   `eye`) is the first row of a hidden game's menu; `nav.categories` \"Categories\" (group `main`, order 21);
   `nav.hidden` \"Hidden games (n)\" (group `main`, order 22; `enabled = false` with the hint \"No games are
   hidden\" at 0)."
3. Spec 6.1 or 7.1, the Undo rows: "id `undo:<token>`, label \"Undo: <what>\" (\"Hide <name>\", \"Unhide
   <name>\"), group `undo`; the toast item's `action-label` is \"Undo\" while its Undo is pending."
4. Spec 4.6: "A second start prints exactly \"Lutris Console is already running.\" on stdout and exits 0." And
   the host note of 4.6: replace "Another process is running the extension host" with the text the console
   shows: "Another process runs the extensions: close it (a second console or `lco-ext run`). Extensions start
   here when it ends."
5. Spec 4.5: "The demo fallback's notice ends \"... Trying again every 2 seconds. Demo data: nothing is saved\";
   `--fake` shows the toast \"Demo data: nothing is saved\"."
6. Spec 6.0, after "keeps focus on the strip (zone `top`)": "(Rust does not write the zone: the strip keeps the
   focus it had; a tab taken away by a reload while the user is in the grid leaves the focus in the new tab's
   grid, placed by `Hub::refocus`)".

### Goldens that change (not re-blessed: this task does not say so)

At 52290ec (`~/Dev/sandbox/lco-p4/p4-ui-s1/suite/gate-run2/`, crops in
`~/Dev/sandbox/lco-p4/p4-ui-s1/goldens/`); every difference was looked at:

* `tests/golden/run.sh` (`--snapshot`): `game`, `launching`, `running`, `running-steam`, `game-favourite`,
  `game-4k`, `game-classic` (the Steam game's chip "Last played 2 days ago" is now "Last started in Lutris: 2 days
  ago", R2-1); `menu`, `menu-playing`, `menu-classic` (the main menu's new rows Categories and the greyed "Hidden
  games (0)"); `game-more`, `game-more-pad` (975 px: "Hide" is "Hide game"); `details` (the field "Last started in
  Lutris"); `collection` (6981 px: the title is the collection's own, FAVOURITES; the old picture said ALL, the
  Library's tab). `hidden` is 0 px.
* `tests/golden/api.sh`: `game-1080`, `game-1440`, `context-menu-1080`, `context-menu-1440` (593 px, "Hide game");
  `main-menu-1080`, `main-menu-1440` (the two new rows).
* `tests/golden/real.sh`: `library` (the fixture's categories Bench and "Favorites (category)" are tabs);
  `theme-picker` (1840 px: the base theme's "warnings (1)" is gone, it was `nav-root-unreachable` for its
  `categories` root); `ext-consent` (214648 px, the same at the merge base: not this step's).

To re-bless (an agent whose task says so): `tests/golden/run.sh --update`, `tests/golden/api.sh --update` and
`tests/golden/real.sh --update`, then look at every UPDATED picture: only these names may change.

### For the final round

* Start the installed console twice on the desktop: the second says "Lutris Console is already running." and the
  first keeps running (hidden tests only so far).
* With a pad: hide a game from its page, the toast says where it went; Main menu > Hidden games (1) > the game >
  Unhide game; Undo from the toast with a mouse click and from the menu's last row.
* The user's own Lutris categories appear as tabs (a "Favorites" one as "Favorites (category)"), "Local
  Multiplayer" among them, and "Show on tab strip" off from a tab's menu.

### Open items

* `ui_identity_clear_waits_two_loads`: the automatic clear still runs on the first load that flags a game.
* Smart playlists are not tabs yet (needs the rules lists); `ui_tabs_user_category_always_pinned` covers
  categories.
* `ui_hidden_view_ignores_filter`: the filter and preset half; `ui_undo_pad_after_last_game_hidden`: the Remove
  from category case.
* `ui_undo_two_edits_in_10s` and `ui_undo_menu_focus_rules` need the category delete and the other menu kinds;
  the undo list they test (three, newest first, own clocks) is built.
* `ui_fake_writes_nothing` and `ui_demo_fallback_writes_nothing` (the in-process versions of 4.9) wait for the
  category, tag, preset and Properties writes.
* The game menu order of 6.1 (deviation above).
* The id-reuse clean-up still calls the free `clear_game_categories`, not `Writer::clear_game_categories` under
  the run's `WritePolicy` (4.9).
* `main.rs` reads the real library through `LutrisPaths::discover`, not `policy::discover_paths(test)` (lutris
  hand-off v1-1).
* Not done from the rules hand-off: the descending sort through `sort_games_in`.

## Step 2 of 4 (label p4-ui-s2, 2026-11-25)

The context menu of 6.1, Add to category (6.4), the Categories page wired to the category writer (6.3, 4.3),
Properties (6.2) with the unsaved-changes guard, and the threads of 9. `phase4` had no commit after step 1's
merge (82344e6 is in the branch), so there was nothing to merge.

Commits, all "p4 ui: ...":

| Commit | What |
|---|---|
| d606912 | the 6.1 game menu, Add to category and the category writes |
| 4bcde08 | Properties pages by id, Save through the helper then state.db, guard on every exit |
| af8e348, 7829066 | Organize saves while the game runs (D42); menu keys, pointer and pinned-target tests (clippy fix) |
| dc1b996 | the menu keys test on the base theme; the pointer cases taken out (see Open items) |
| c8c49f5 | `ui_properties_save_uses_current_sha`, `ui_command_confirm_no_schema_type` |
| (this) | this record |

### What was built, by spec section

**6.1 context menu.** The game menu in the 6.1 order: Unhide (hidden games), Play/Stop, Favourite, Add to
category..., Remove from category, Hide game, Properties, Details, then the Undo rows
(`crates/lco-ui/src/api/actions.rs`: `CORE_IDS` gains `game.remove-from-category`; `Ctx` gains `lutris`, `stale`,
`category_view`). Remove from category shows only where `Library.view-kind` is `category` (a category tab or a
category's collection page) and for a Lutris game; it removes at once through the writer, with Undo, and an
emptied category stays as a pending registry row (4.3 F2). Favourite, Add to category and Hide are greyed with
"This game is not in Lutris" (not in Lutris) or "Checking this game's old entries" (`cats_stale`, D39/D64);
Properties still opens while the game runs. The target is pinned when the menu opens (already so in `invoke`;
tested now). Menu, F10 and Shift+F10 reach the theme as one `Key.Menu` (the normaliser of step M1); Start on the
pad goes through the router; Menu on the Properties form is Save (the base theme) and counts as an accept press
(rule (d), already in `host_key`).

**6.4 Add to category.** `game.categories` opens the `add-to-category` layer (no submenu any more): "New
category..." first, then every live category in natural order with its count and a check on the game's own
ones. A toggles at once (one write per press, the list follows the registry as the writer read it back), the
batch of one opening has one Undo ("N category changes of <game>"), B and Done only close. "New category..."
opens the text entry over the picker with the live D19 checks and adds the game to the new category.
`Picker.toggle-id` / `pick-id` work by id, so a list rebuilt between push and press toggles the right row.

**6.3 Categories page.** `Library.collections` lists All, Favourites, Recent and "Hidden games" (greyed at 0),
then every category with its count, gone rows marked ("gone in Lutris", "Renamed or replaced in Lutris", "Not on
the tab strip"). New (`collection.new`, target `category`) starts the text entry at once; Rename writes pga.db
with the precondition and keeps the registry id; a name that folds like another category asks "Merge X into Y?"
in the app's window (`CollectionRenameMerge`) and Merge moves the games; Delete asks in the app's window
(`CollectionDelete`, with the member count), takes the writer's snapshot, deletes, and has an Undo that restores
the pga rows and the registry row; deleted registry rows are purged when their Undo expires. Demo data refuses
every pga.db write with "Demo data: nothing is saved".

**4.3, 4.9 writes.** Every category write goes through `lco_core::categories::Writer` under the run's
`WritePolicy` (`main.rs` `category_writer`: `PolicyInput::from_env`, `resolve`, backups where the policy says);
refusals map to one toast each (`cat_error_text`, the table of 4.3).

**6.2 Properties** (`crates/lco-ui/src/hub_properties.rs`; `Form` helpers in `api/forms.rs`):

* Pages by id: `launch`, `runner`, `system`, `advanced`, `organize` (`Form.page-ids`, `Forms.set-page-id`); a
  page with no rows is not shown; Rust keeps the current page by id when pages appear (the Lutris pages arrive
  when `schema` answers) or vanish (the next page, and a toast naming it); dirty rows are carried through every
  rebuild (`FormState::carry_from`).
* The Launch info block (Name, Runner, Platform, Install folder, Prefix, Lutris config file; an unknown value is
  left out), then the launch options; Runner and System (options Lutris does not mark advanced), Advanced (every
  other option), the option-type table of 7.1 (bool toggle, range slider, choice kinds a choice row, string and
  command_line text, file and directory path, multiple_file one path per line, mapping read only). Each Lutris
  row shows where an inherited value comes from (`inherited`, `inherited-from`, `default-text`); X (`Forms.reset-row`)
  resets it to inherited and Save sends null (D20).
* Organize (state.db): Status, Rating (0 to 10, step 1), Tags, Notes, read on a worker; an unknown value is
  `unset` (R1-3); X clears to unknown in the form; the first step of an unset rating sets 1 (Right) or 0 (Left).
* Save (`Form::changes`, `Form::mark_saved`; `Form::save` stays for Settings): every dirty row of every page; the
  D68 gate in Rust from the `schema` types (`prop_command_like`, `HARMLESS_STRING_KEYS` empty) lists every
  command-like row of every page in the app's window, old and new masked; one `apply` with the sha of the last
  `schema` reply, on a worker; then one state.db write of the Organize rows on the writer thread (D21); rows turn
  clean only for what was written; "Saving..." and after 3 s "Taking longer than usual"; success "Saved to
  Lutris" (or "Saved" for Organize alone) with the backup name and the one-time note in the footer, and one Undo
  "Properties of <game>" for the Organize values. A reply for another game or an older request is dropped; a
  save that ends after the user left says "Saved <game>".
* Every failure keeps the rows dirty and puts one line first in the footer (the error list of 6.2, every code
  kept, `props_error_line`), until the next edit or save; a partial save says "Saved to Lutris; the Organize
  changes were not saved: ...".
* While the game is launching or running the Lutris pages say "Close the game to change its settings" and Save is
  off for them; the Organize page still saves (D42).
* Lutris open (D55): `deps.lutris_probe` (the app builds `BusThenProc::new(lco_desktop::lutris::lutris_on_session_bus)`)
  is asked on a worker when the page opens and every 5 s while it is shown; the four Lutris pages show the line,
  Organize does not.
* A game with `installed = 0` or an empty runner: Launch (info only, "Not installed. Lutris has no settings file
  for this game yet.") and Organize, no `schema` call; a game uninstalled while its page is open loses its Lutris
  pages at the next library load.
* The guard (D83): Back (only when no layer is over the page), `Nav.go` from any layer, hold-B; the Exit window
  adds "Unsaved changes in Properties will be lost". Save, Discard, Cancel (Cancel default); when Save cannot run
  (the game runs and a Lutris row is dirty, or a save is running) only Discard and Cancel, and the body says why
  ("Close the game to save"). The guard's Save leaves only after a successful save.
* The helper: trait `PropsHelper` (tests answer in the process), `RealHelper` = `HelperCmd::installed(None)`
  under the run's `WritePolicy` (`main.rs` `props_helper`), `Deps.helper`; the demo fallback adopts it with
  the real world (`adopt_real_world` now also takes `cats`, `helper` and `lutris_probe`).

**9 threads.** No database or file I/O on the UI thread: category writes and Organize writes run on one FIFO
writer thread (`Hub::write_job`, thread `lco-writer`, one queue, a panic in a job is reported and the queue goes
on); `schema`, `apply`, the Organize read and the Lutris probe run on workers (`bg`). `lint_ui_no_db` treats a
closure passed to `write_job` like one passed to `bg` (`tests/lint/lib/rustlints.py`, with a self-test sample)
and is green; `lint_write_sites` green.

### Tests (spec ids) and their status

All in `cargo test -p lco-ui`. Each was shown to fail under a change of the code it covers: 32 mutations, each
applied, run and put back (`git checkout` of the file) by `~/Dev/sandbox/lco-p4/p4-ui-s2/mutate.py`
(M1 to M30, log `mutate.log`) and `mutate2.py` (log `mutate2.log`: M31 and M32 for the two tests of c8c49f5, and
the second form of five whose first form did not build, matched twice or was not caught by the test it was meant
for: M3, M9, M10, M13, M23); all 32 killed. The lint rule for
`write_job` was shown red by removing it from the regex (`lint_ui_no_db` then fails on `hub_categories.rs`).

| Id | Status | Notes |
|---|---|---|
| `ui_menu_items_by_state` | pass | order, Unhide first, Remove from category only in category views |
| `ui_stale_game_rows` | pass | |
| `ui_menu_target_pinned` | pass, partly | the game and collection kinds; section, managed, rule-node and pair come with their screens |
| `ui_context_menu_keys` | pass, partly | Library, Home, game page (Menu and F10), pad Start; collection and Hidden view: open item |
| `ui_picker_multi_cancel_keeps_writes` | pass | |
| `ui_picker_toggle_id_after_rewrite` | pass | |
| `ui_picker_new_category_adds_game` | pass | |
| `ui_text_entry_validation` | pass | the category entry's live checks |
| `ui_collection_new_starts_text_entry` | pass | |
| `forms_page_vanishes` | pass | in `api/forms.rs` |
| `ui_properties_page_stable` | pass | |
| `ui_properties_uninstalled_game` | pass | also the uninstall while the page is open |
| `ui_properties_save_all_pages` | pass | one apply, the window lists the command-like row of the other page, the next save sends the new sha |
| `ui_form_stays_dirty_on_failure` | pass | also the guard's failed Save stays, and `bad-value` names the label |
| `ui_form_partial_save_marks_only_saved_rows` | pass | |
| `ui_properties_guard_any_exit` | pass | Back, Nav.go from the main menu, hold-B, the Exit window's line, Discard, Save |
| `ui_properties_guard_save_disabled_running` | pass | |
| `ui_properties_disabled_while_running` | pass | and the Organize page still saves |
| `ui_properties_lutris_open_notice` | pass | the fake detector, the 5 s probe |
| `ui_properties_late_schema_other_game` | pass | |
| `ui_properties_apply_reply_after_leave` | pass | workers on threads |
| `ui_command_gate_from_schema` | pass | |
| `ui_secret_env_masked` | pass | read-only env rows |
| `ui_form_sends_typed_values` | pass | bool, the choice's value, null for X |
| `ui_organize_clear_to_unknown` | pass, partly | rating, status, notes (tags clear in the form too); date, custom kinds wait for 6.12 |
| `ui_theme_swap_keeps_form` | pass | |
| `ui_properties_save_uses_current_sha` | pass | a reload between edit and Save: the new sha is sent |
| `ui_command_confirm_no_schema_type` | pass | a key with no type opens the app's window |

Tests under plain names: `the_category_rename_and_merge_write_both_halves`,
`the_category_delete_asks_snapshots_and_undoes`,
`remove_from_category_writes_at_once_and_keeps_an_emptied_category`,
`a_category_write_in_demo_data_says_nothing_is_saved`, `forms_clear_row_unset_and_inherited`. Changed for 6.1:
`play_first_then_the_rest_in_order` (actions.rs), the context-menu row of `widget_tests.rs`, `category_tab` of
`hub_confirm_tests.rs` (a registry row behind the tab), `tests/e2e/run.sh` (one more Down to Hide: `RRRADDDA`).

Not delivered this step (ids of the step's sections): `ui_pointer_hover_focus`, `ui_context_menu_pointer`
(written, then taken out: see Open items), `ui_runner_icon_focus_only` and `ui_runner_glyph_fallback_chip` (theme
side), `ui_undo_pad_delete_category`, `ui_delete_confirm_theme_cannot_skip` (category delete case),
`ui_delete_window_counts_users`, `ui_overwritten_resave_never_writes_mask`, `ui_properties_overwritten_prompt`,
`ui_overwritten_prompt_theme_cannot_answer`, `ui_organize_rows_are_form_rows`, the other `ui_command_confirm_*`
cases (`args`, `prefix_command`, `env.*`, the named runner keys) and `ui_command_confirm_theme_cannot_skip`, the
Remove from category case of `ui_undo_pad_after_last_game_hidden`.

### Suite (code at c8c49f5 unless said; logs in `~/Dev/sandbox/lco-p4/p4-ui-s2/suite/`)

`make JOBS=3 check-partial MERGE=ui` ran at dc1b996 (`check-partial.log`, the gate's step logs in
`gate-logs/`); c8c49f5 only adds two tests and makes two fields visible to them, and was checked with the
commands after the table.

| Step | Result |
|---|---|
| check | green (925 s): fmt, clippy both ways, check-docs, the workspace `cargo test` |
| lint-partial, helper-test, theme-check, install-test, core-readback, core-integration | green |
| e2e, e2e-startup, e2e-library, e2e-themes, e2e-ext, e2e-focus | green |
| golden, golden-api, golden-real | red: the same picture names as step 1 and no other (below); the rest `ok`, the ui-confirm and later states `SKIP pending` |
| merge-ids | red: 442 ok, 15 failed, 115 matched no test (step 1: 416, 15, 141). The 15 are step 1's 15: the `bench_*` ids (R1-7, a later ui step), `golden:real:*` states and their negative controls of later steps (`SKIP pending`), `golden:confirm-delete-category` and `golden_negative_control_confirm-command` (pending ui-confirm) |

At c8c49f5: `cargo test -p lco-ui -j 3` 758 passed, 3 ignored (the hidden app tests 7 passed);
`cargo test -p lco-ui --features e2e -j 3` the same; clippy `-D warnings` with and without `e2e`, `cargo fmt
--check`, `lint_ui_no_db`, `lint_write_sites`, `lint_no_ignore`, `lint_e2e_no_sleep` green.

User data: the snapshots `user-data-start.txt` (06:06) and `user-data-end.txt` have the same paths and sizes;
only the mtimes under `~/.local/share/lutris-console/helper`, `shipped-themes` and `manifest` moved, at 06:16:52,
the time of `~/.local/bin/lutris-console` itself: the install of step 1's build, not this task (no install ran
here). `~/.config/lutris` does not exist; `~/.local/share/lutris/pga.db` is unchanged (135168 bytes, mtime
1795467432, before and after).

### Decisions

* U2-1. Remove from category is a category-view row only on the routes `library` and `collection` with
  `view-kind = category`; a playlist (rules) never shows it.
* U2-2. Tags... and Status rows (6.9) are not in the menu yet: they come with the organizer step (their pickers
  and managers); the 6.1 order is otherwise complete.
* U2-3. `game.categories` opens the `add-to-category` layer instead of a submenu; the picker's rows are ids
  (`cat:<id>`, `new`).
* U2-4. One category write at a time from the UI (`cat_busy`); a press while one is on its way is ignored, as
  `flag_busy` does for the flags.
* U2-5. Demo data (no writer) refuses every pga.db write with "Demo data: nothing is saved"; a registry-only
  create is allowed only from the Categories page.
* U2-6. Deleted registry rows are purged with `before` = the writer's mark time of the expired Undo (the hub's
  clock and the writer's unix time differ in tests).
* U2-7. The picker's Undo is one per opening of the picker (its batch); a later batch has its own.
* U2-8. Properties keeps its state in `Hub::props` and builds the `Form` from it; every rebuild carries the
  dirty rows (`carry_from`), so a late `schema` reply, a reload or an uninstall never drops an edit of a page
  that stays.
* U2-9. The Properties window of D68 lists the command-like rows of every page (6.2 Save rule: "one
  confirmation window that lists all command-like rows of all pages"), not every dirty row.
* U2-10. While the game runs, Save on the Organize page writes only the Organize rows; the guard offers Save
  only when no Lutris row is dirty (else its Save would silently drop the Lutris edits).
* U2-11. After a successful save the form keeps the new sha (for the next Save) and the backup name; the rows
  keep what the user typed (no re-read: `schema` is asked again only on open and after `changed-outside`).
* U2-12. Mapping options (system `env`, runner `overrides`) are read-only rows this step: the game's own
  variables first, then inherited ones "(from <source>)", secret-looking values masked (D40).
* U2-13. The helper's `Timeout { committing: false }` is "Lutris options did not answer, nothing was changed";
  every other non-refusal is "Lutris options are not available. Cause: <cause line>".
* U2-14. Back raises the guard only when no layer is open over the page (B on a layer closes the layer).

### Deviations, with the reason

* The Organize half of a Save is several writes under the one state lock (`set_status`, `set_rating`,
  `set_notes`, `tag_game`/`untag_game`), not one transaction: lco-state has no single organize write and the
  data row owns it (contract note 5).
* No `properties_edit` row is written (lco-state has no function for it; contract note 6).
* Tags on the Organize page are a multichoice row of the form, not the shared tag picker with owner
  `form:organize:tags` and "New tag..." (6.9 builds that picker).
* choice options cycle with Left/Right only; the `props-choice` picker for more than 8 choices and "Other..." for
  `choice_with_entry` are not built.

### Reuse

`lco_core::categories::Writer` (add, remove, rename, merge, delete, undo, snapshot), `check_name`,
`builtin_names`, `plan_create`; `lco_core::policy` (`PolicyInput`, `resolve`, `WritePolicy`);
`lco_core::lutris_helper` (`HelperCmd`, `Schema`, `ApplyReply`, `HelperError::cause`/`code`);
`lco_core::lutris_probe` (`LutrisProbe`, `BusThenProc`, `FixedProbe`) with
`lco_desktop::lutris::lutris_on_session_bus`; `lco_core::mask` (`mask_text`, `mask_value`); `lco_state`
registry and organize functions; the confirmation window of 4.4 (`ConfirmKind`, `ask_confirm`) and the guard
of step 1 (`ask_leave_guard`, `Leave`). Nothing new from outside the workspace.

### Files outside the ui row

* `tests/lint/lib/rustlints.py` (e2e-gate): `write_job(` counts as a worker closure like `bg(`, with a self-test
  sample line. Note for e2e-gate: please keep it.
* `tests/lint/ui_no_db.allow`: two permanent lines for `hub_categories.rs` (`cat_error_text`, `category_name`,
  both pure); `tests/lint/write_sites.allow`: one permanent line for `hub_categories.rs` (the category writes,
  all on the writer thread).
* `tests/e2e/run.sh`: the key path to Hide (`RRRADDA` to `RRRADDDA`, the 6.1 order).

### Contract notes (exact text for the lead's files)

1. `docs/api.md`, core actions: "`game.categories` \"Add to category...\" (group `game`, order 30) opens the
   layer `add-to-category`; `game.remove-from-category` \"Remove from category\" (group `game`, order 35, icon
   `folder-minus`) is listed only in a category view (`Library.view-kind = category`) for a Lutris game.
   Favourite (order 20), Hide (50), Properties (60), Details (70)."
2. Spec 6.1, after the table: "The Tags... and Status rows join the menu with the organizer (6.9); until then the
   menu is the table without them."
3. Spec 9 (and 10.7 `lint_ui_no_db`): "Writes run on one FIFO writer thread (`Hub::write_job`); a closure passed
   to `write_job` is off the UI thread like one passed to `bg`."
4. Spec 4.3, the purge: "deleted rows are purged with `before` = the time the writer marked the row deleted, when
   its Undo expires."
5. For the data row (lco-state): "`StateDb::save_organize(game_key, edit)` writes status, rating, notes and the
   tag set of one Properties Save in one transaction (6.2), returning the old values for the Undo."
6. For the data row (lco-state): "`StateDb::add_properties_edit(row: &EditRow)` and `mark_edit_overwritten(id)`
   (6.2: a save writes its `properties_edit` row, also after the user left the page)."
7. Spec 6.2, the test text of `ui_properties_save_all_pages`: replace "the window lists both when one is
   command-like" with "the window lists the command-like row, from whichever page".

### Goldens that change (not re-blessed: this task does not say so)

At dc1b996 (`suite/gate-logs/golden*.log`): the same names as step 1, compared line by line with step 1's
`gate-run2`; only these counts moved, all from the 6.1 menu order (Favourite and Add to category before Hide
game; the scenario's key path now lands on another row, crop of `context-menu-1080` in
`~/Dev/sandbox/lco-p4/p4-ui-s2/goldens/`):

* `tests/golden/run.sh`: `game-more` 975 to 9047 px, `game-more-pad` 975 to 5445 px. The others of step 1's
  list are unchanged in count.
* `tests/golden/api.sh`: `context-menu-1080`, `context-menu-1440` 593 to 10189 px; `game-1080`, `game-1440` 593 to
  7237 px.
* `tests/golden/real.sh`: unchanged from step 1.

To re-bless (an agent whose task says so): the commands of step 1; only step 1's names may change.

### For the final round

* Real Lutris open while Properties is open: the footer line on the four Lutris pages, not on Organize.
* Edit a launch option and a runner toggle of a real game on a copy, Save, check the yml and the backup; leave a
  dirty form with B, the main menu and hold-B: the guard each time.
* Add to category from a game's menu on a pad: New category..., a second category, B; the toast's Undo.

### Open items

* Overwritten edit (SaveWatch, the `overwritten-resave` prompt, Save again with masked text never written back):
  not built; its ids are listed above. No masked text can reach the file today (there is no Save again).
* Restore previous (the backup picker, the window, `restore`), the env pair rows (Y row menu, Add variable,
  `pair.*`), the Steam `args` row and info row, custom fields on Organize (6.12), the tag picker with pending
  "New tag...", the symbols page for launch text rows.
* The 10 s kill and "committing" of the helper are `HelperCmd`'s own; a timeout after `committing` shows the
  generic unavailable line.
* `ui_pointer_hover_focus` and `ui_context_menu_pointer`: written against the base theme in the rig of
  `hub_confirm_tests.rs` (pointer moved onto `Tile: Game 3` found by `drawn::centre`); they pass alone and fail
  when another rig ran earlier in the same process or under load (the tiles get no pointer events; a fresh
  thread and a child process did not fix it; root cause not found), so they were taken out. The theme side
  exists (theme-base's `grid.slint` hover and right-click); the spike ids `e2e_pointer_*` cover the real path.
* Base theme (theme-base): after a route change made from Rust to `collection` or `hidden` (as `Nav.go` from
  the main menu does), the key focus stays in the screen before, so Menu opened the menu for that screen's
  game in the rig. Not fixed here (theme file).
* The baseline (non-permanent) lines of `ui_no_db.allow` and `write_sites.allow` from before this step
  (`desktop.rs`/`hub.rs` `set_flag`, `hub_ext.rs`, `identity.rs`) are still there.
* From step 1, still open: `ui_undo_two_edits_in_10s`, `ui_undo_menu_focus_rules`, `ui_fake_writes_nothing`,
  `ui_demo_fallback_writes_nothing`, the Remove from category case of `ui_undo_pad_after_last_game_hidden`.
* Install: ready for the install step; not installed here (this task may not touch `~/.local/bin/lutris-console`).

## Step 3 of 4 (label p4-ui-s3, 2026-11-25)

Organizing (6.7 to 6.12): the filter panel with Sort, Group, Filter and Presets, grouping headers, the tag,
status and custom-field managers, the game's Tags... and Status, smart playlists with the rule editor, the
engine's badges, the 1.2 text entry, the `organizing` feature and a handler for every 1.2 callback. `phase4`
had no commit after the last merge (it is an ancestor of `phase4-ui`), so nothing was merged.

Commits, all "p4 ui: ...":

| Commit | What |
|---|---|
| c67addb | text entry: multiline, hint, suggestions, `date` layout |
| 340b413 | `org_rule.rs` (the filter's rule and the editor's tree, pure) and `query.rs` (the `lco-query` engine and thread) |
| f9a3ed5 | the hub glue: `hub_filter.rs`, `hub_manage.rs`, `hub_rules.rs`; menus, guard, actions, playlists on the tab strip and the Categories page |
| b120e9e | `hub_tests_org.rs` (a world with a state.db file and a full pga.db); Forms pair calls; fixes the tests found |
| b9a4ed3, ba0de79 | hints of the new zones, unit tests, rustfmt and a clippy fix |
| 7262988 | the second batch of organizing tests |
| d300da1 | X keeps the user's direction through the cycle; the e2e key path to Hide counts Tags... and Status |
| (this) | this record |

### What was built, by spec section

**The engine (5.4, 5.7, D71, spec 9).** `crates/lco-ui/src/query.rs`: `Engine` holds one `lco_rules::QueryConn`
(state.db read-only with pga.db attached) and answers a `Req` with what the screen needs: the list (with groups),
the field lists (group, sort, facet, rule; cached per data generation and pga build), the facets of the open
panel, the badges of the visible window, preset and playlist counts, the manager rows, the rule editor's view
and count, and the values of one field. `Worker` runs it on the thread `lco-query`, keeps only the newest
request, catches a panic, and posts the answer to the hub's queue. Tests run it inline (`Deps::inline_bg`).
The registry is rebuilt from `custom_field_defs` when the hub's data generation or the extensions' generation
moves (5.3). TooSlow and BuildTooSlow keep the previous list and say "Too slow" once (5.4 step 5).

**Two paths for one list.** With nothing organizing the view (no filter, no group-by, a sort of the phase 3
cycle, not a playlist tab) the Library is the phase 3 list as before, so every earlier test and golden keeps its
input. As soon as one is set, the list is the engine's keys in its order (`Hub::org_view_games`). Demo data and
`--fake` have no state.db file, so no engine: the panel offers no facets and Group/Sort keep the phase 3 modes.

**6.7 filter panel.** `Library.cycle-facet` (off, include, exclude, off; `""` is the Unknown row),
`toggle-facet` (1.1: two-state), `set-facet-mode` (`has` / `has_all` of a set facet), `set-range`,
`clear-facet`, `remove-filter` (a chip), `clear-filters` and the `empty` zone's `library.clear-filters`,
`search-facet` (text entry `facet-search:<field>`, live). The filter is a rule whose root is `all`; each facet's
selection is written into one child and read back from it (`org_rule::sel_of` / `with_sel`), so other fields'
leaves and a preset's own custom children stay. `Library.facets` (with `state`, `unknown`, counts, range
bounds, mode, group), `Library.filters` (chips, "X and N more", "Custom rule"), `empty-reason
"filtered-out"` and `empty-action`. Sort: every sortable field with a value; the phase 3 keys map to their
fields (5.7) and X steps Name, Last played, Playtime, Installed on (`Sort::next_x`, the direction kept).
**Presets:** apply (filter, group and sort together; the tab stays), save-new ("My filter", D19 live checks),
rename, overwrite ("Save changes to <preset>" while `Presets.dirty`, one write, Undo), delete (the app's window,
then Undo), the active id and the "Modified" mark (`FilterState::is_dirty`). Save as playlist makes a pinned
smart playlist from the filter and opens its tab. Leaving the Library family (library, collection, hidden,
search, game, details, properties, the rule editor) clears filter, group and preset with one toast "Filter
cleared" and its Undo (6.5).

**6.8 grouping.** `Library.set-group` with a registry field (the list `group_modes`: None first, then the
groupable fields with a value, `detail = "ranges"` for ranges); sections from the engine (`Section.games`
authoritative, a collapsed section keeps its count and has no games, per view), `toggle-group`,
`selected-section` (the section of the last `select-in` when it holds the selection, else the first).

**6.9 managers.** Route `categories`, params `organizer:tags|statuses|fields` (`Manage`): rows with counts, New,
Rename (X, `manage-rename:<row id>`), the row menu on A (`Manage.edit`, kind `managed`: Rename, the flag,
Options, Move up/down, Delete, then Undo rows), `Manage.set-flag` (pointer) and `managed.toggle-flag` (Counts as
finished, Show in filters; Undo), Move (focus follows), Delete with one window (a used status: "N games will
have no status"; no picker), Undo with the same id (D78), `Manage.done` = B, the focus kept at its index after a
delete. **The game's Tags...** (`game.tags`, order 40): a multi picker, each A written at once, one Undo for
the batch when it closes; "New tag..." with live suggestions of existing tags (`TextEntry.suggestions`,
`pick-suggestion`), an existing tag by fold is set instead of a twin (D79). **Status** (`game.status`, order 45,
`has-submenu`): the submenu lists the statuses with the current one checked and Clear; a pick writes at once
with Undo. Both rows show only when the console's data file is open (`Ctx.organizing`).

**6.10 smart playlists and the rule editor.** Route `categories`, params `rules:<id|new>` (`Rules`):
`nodes[0]` is the root (`root`), the hints of the engine's view (EMPTY, NONE, never played, Steam note), the
count and the sentence, `fields` with counts, `sorts` ("Default" first), `limit`, `dirty`, `can-save`, `error`.
`add-rule` and A on a leaf run the chain field, operator, value (owners `rules-field`, `rules-op`,
`rules-value`, `rules-value-hi` for "To"), nothing applied until the last accept; B anywhere ends the chain
with the node as before (D58). Value steps by operator and type: one-of picker (enum, tag, status, category,
bool, `has`), multi picker accepted by Done (`in`, `has_all`, `has_none`; at least one), text (`contains`,
`starts_with`, 200 characters), number (durations typed in hours), date (layout `date`), days for `age_*`,
none for `is_null`. `add-group` (with no mode: the picker All/Any/None, owner `rules-group-mode`), `remove`
(never the root), `set-mode`, the `rule-node` menu (Add rule here, Add group here, Change group mode, Delete),
`edit-sort` (`rules-sort`), `edit-limit` (`rules-limit`, 0 to 5000, "0 means no limit", live error), `set-name`
(`rename:pl:<id>` or `create:playlist`), `save` (errors block; a damaged rule asks "Replace the damaged rule?"),
`cancel` = B. The unsaved-changes guard of Properties serves the editor on Back and `Nav.go` (D83).
Playlists: `collection.new` with `playlist`, pinned playlists as tabs (`pl:<id>`, kind `playlist`), all of them
on the Categories page (kind `playlist`, `smart`), the tile menu Rename, Delete (window, Undo), Edit rules,
Show on tab strip. A playlist tab with a filter combines both in one rule whose root holds the filter's
children, so facet counts still drop a facet's own leaves (`org_rule::and`).

**6.11 badges.** With the engine every game row's badges are the engine's for the visible window (the badge
definitions, favourite and running by default, extension badges after core), with the 1.2 fields (`source`,
`scope`, `importance`, `description`); without it the phase 3 set. New badges are patched into the pushed rows.

**6.12 custom fields.** The four-step chain: `create:field-name` (D19, "A field with that name exists"),
`create:field-type` (B goes back to step 1 with the name kept), `field-options` (multiline: Return is a newline,
Done commits; "Add at least one option", "Two options are the same", "50 options at most", live), then one
write with Undo and the focus on the new row. Options of an existing field: the same entry prefilled; a removed
option that games use asks "N games use <option>. Remove it and clear their value?"; one write, one Undo.

**Text entry (7.1 1.2).** `OpenSpec` gains `multiline` and `hint`; `TextEntry` gains suggestions, `set_value`
and the `date` layout (digits and `-`, the digit page); `TextEntry.suggestions`, `multiline` and `hint` are
pushed.

**M0-2, 7.1.** `Lco.features` gains `organizing`. Every one of the 41 non-pure 1.2 callbacks has an arm in
`Hub::react` (the 42nd, `Lco.token-color`, is pure and answered by the wiring). The five Forms pair calls are
checked against the row's kind and refused with a log line: no form row is of kind `pairs` yet (Open items).
Hints: the zones `filter-oneof`, `filter-sections`, `presets` (A, LB/RB Pane, B Close), `filter-values`,
`filter-range` (B Back), `manage-list` (A, B, X Rename, Menu) and `rule-tree` (A Edit, B, Menu).

### Tests (spec ids) and their status

All in `crates/lco-ui/src/hub_tests_org.rs` unless said; each was shown to fail by one mutation of the code it
guards (table `mutations-1.txt` and `mutations-2.txt` in the scratch folder; the script `mutate.py` reverts one
hunk, runs the test, restores the file with `git checkout --`).

| Id | Status |
|---|---|
| `ui_api12_callbacks_have_handlers` | pass; reads the 1.2 draft (42 callbacks), `events.rs` and `Hub::react` |
| `ui_api11_toggle_facet_two_state`, `ui_facet_unknown_select`, `ui_empty_zone_clear_filters` | pass |
| `ui_preset_save_changes_row`, `ui_undo_pad_delete_preset`, `ui_preset_cleared_on_leave` | pass |
| `ui_filter_kept_over_search_and_editor`, `ui_hidden_view_ignores_filter` | pass |
| `ui_group_set_field_focus`, `ui_group_modes_only_known_fields`, `ui_sort_x_cycle_fixed` | pass |
| `ui_manage_a_opens_row_menu`, `ui_manage_toggle_flag_pad`, `ui_manage_set_flag_pointer` | pass |
| `ui_status_delete_default_no_status`, `ui_status_default_none`, `ui_undo_pad_delete_tag`, `ui_undo_pad_delete_status`, `ui_focus_after_manage_delete` | pass |
| `ui_field_create_flow_pad`, `ui_field_options_edit`, `ui_field_move_and_flag` | pass |
| `ui_rules_empty_add_first_rule`, `ui_rules_chain_cancel`, `ui_rules_sort_limit_pad`, `ui_rules_group_row_a_steps_mode`, `ui_rules_guard_any_exit` | pass (guard: Back and `Nav.go`; hold-B and Exit not covered) |
| `ui_rules_none_hint`, `ui_rules_play_hint`, `ui_rules_field_count`, `ui_undo_pad_delete_playlist` | pass |
| `ui_picker_multi_cancel_keeps_writes`, `ui_text_entry_suggestion_pad` | pass |
| `ui_badges_core_before_ext`, `ui_badges_importance_order` | pass (core only: no extension badge in the world) |
| `ui_text_entry_multiline_commit` (`api/textentry.rs`) | pass |
| no spec id: `ui_features_organizing`, `hints_of_the_organizing_zones`, `date_layout_takes_digits_and_dashes`, `set_value_replaces_the_text`, `and_puts_the_filter_children_in_the_root`, the six `org_rule` tests | pass |
| `ui_menu_items_by_state` (step 2) | changed: Tags... and Status join the 6.1 order (spec 7.1 `game` row) |

Not written (Open items): `ui_filter_panes_lb_rb`, `ui_focus_after_preset_apply`, `ui_focus_after_preset_delete`,
`ui_focus_after_rule_delete`, `ui_group_model_stability`, `ui_group_modes_prefixed`,
`ui_name_rules_presets_playlists_fields`, `ui_playlist_missing_marked`, `ui_playlist_empty_steam_note`,
`ui_rules_value_shapes`, `ui_rules_damaged_replace`, `ui_rules_node_warning`, `ui_badges_scope_disabled`,
`ui_badge_unknown_pill`, `ui_token_unknown_falls_back`, `ui_row_menu_right_click`, `ui_preset_cleared_toast_orbit_lbrb`,
`ui_hints_zones`, `ui_zone_keys_table`, `ui_hints_lb_rb_roots_look`, `ui_undo_menu_focus_rules`.

Mutation proofs: 43 mutations, 43 killed (28 in batch 1, 14 in batch 2; each listed test failed with its hunk
reverted and passed again after the restore; the 43rd by hand at d300da1: `ui_sort_x_cycle_fixed` fails with the
old X formula, `Sort::next_x` alone).

### Suite

`make JOBS=3 check-partial MERGE=ui` ran at 7262988 (`check-partial.log`, the gate's step logs in `gate-logs/`,
both in `~/Dev/sandbox/lco-p4/p4-ui-s3/suite/`); d300da1 fixes the one red e2e step it found and was
checked with the commands after the table.

| Step | Result |
|---|---|
| check | green (873 s): fmt, clippy both ways, check-docs, the workspace `cargo test` |
| lint-partial, helper-test, theme-check, install-test, core-readback, core-integration | green |
| e2e-startup, e2e-library, e2e-themes, e2e-ext, e2e-focus | green |
| e2e | red at 7262988, two causes, both fixed in d300da1: two X presses from Name gave Playtime least played first, so `wait first 900006` timed out (the new X cycle kept the absolute direction; it now keeps the user's reverse flag, U3-12), and the key path to Hide game moved by two rows (Tags... and Status come before it, 6.1) |
| golden, golden-api, golden-real | red: step 2's names and the new ones below (the `organizing` flag); the rest `ok`, the ui-confirm and later states `SKIP pending` |
| merge-ids | red: 480 ok, 15 failed, 77 matched no test (step 2: 442, 15, 115). The 15 are step 2's 15: the `bench_*` ids (R1-7, a later ui step), `golden:real:*` states and their negative controls (`SKIP pending`), `golden:confirm-delete-category` and `golden_negative_control_confirm-command` (pending ui-confirm) |

At d300da1: `tests/e2e/run.sh` alone `E2E PASS` (`e2e-rerun.log`); `cargo test -p lco-ui --features e2e -j 3`
806 passed, 3 ignored, and the hidden app tests 7 passed (`e2e-feature.log`); clippy `-D warnings` with and
without `e2e`, `cargo fmt --check`, `make lint-partial` (17 scripts, 33 PASS lines, `lint-partial-head.log`)
green. `ui_sort_x_cycle_fixed` checks the direction too and fails with the old formula (shown by hand).

User data: the snapshots `user-data-start.txt` (08:48) and `user-data-end.txt` (scratch folder) have the same
124 paths and sizes; only the mtimes under `~/.local/share/lutris-console/helper`, `shipped-themes` and
`manifest` moved, to 09:02:41, the mtime of `~/.local/bin/lutris-console` itself: an install outside this task
(no install ran here; `install-test` installed into its fixture home). `~/.config/lutris` does not exist;
`~/.local/share/lutris/pga.db` is unchanged (135168 bytes, mtime 1795467432, before and after).

### Decisions

* U3-1. The list stays the phase 3 one until something organizes the view; then it is the engine's. This keeps
  demo data, `--fake` and every earlier test on one path and makes the engine's list the only source of an
  organized view (no mix of the two).
* U3-2. One `Req` per screen state, with a signature: a request equal to the last one is not sent. `lco-query`
  keeps only the newest request; an answer whose number is not the newest is dropped (logged). The hub asks at
  the start and the end of each rebuild (the second covers the badge window of the rows just made).
* U3-3. Manager rows have ids `tag:<id>`, `status:<id>`, `field:<id>`, so `menu_target` tells them from game
  keys and tab ids; rule nodes keep the view's ids (`root`, `0`, `1.2`) and are targets only on the editor's route.
* U3-4. The filter is cleared on the way out of the Library family (6.5) when the route changes in a rebuild;
  a filter that is empty, with no group and no preset, says nothing.
* U3-5. Writes of the organizer go one at a time from the UI (`Org.busy`, a second press while one runs is
  logged and dropped) through the step 2 FIFO writer; reads for a picker (tags of a game, its status) go through
  the same writer so the UI thread never holds the state mutex.
* U3-6. The playlist default sort is stored as `{}` (state.db wants JSON; `Sort::parse` gives the default for an
  object with no field) and shown as "Default" (`Rules.sort = ""`).
* U3-7. Save as playlist pins the new playlist and opens its tab with the filter cleared (its rule is the
  filter now); New smart playlist on the Categories page opens the editor on the new playlist.
* U3-8. The Status row of a game is a submenu answered by the hub (`Actions.open-sub("game.status")`), rows
  `game.status:<key>` and `game.status:` (Clear), not registry children: the statuses are data.
* U3-9. Tags... and Status are core actions (orders 40 and 45) shown only with the console's data file
  (`Ctx.organizing`); demo data and `--fake` keep the step 2 menu.
* U3-10. The Undo of a game's tag batch puts each tag back as it was before its toggle, newest first.
* U3-11. A second app window right after one closed needs a new press of the user's (rule (d), 4.4): tests
  that delete twice call `note_accept` between, as a real A would.
* U3-12. X steps the field (Name, Last played, Playtime, Installed on) and keeps the user's reverse flag, not the
  absolute direction: each field has a natural direction (A to Z, newest first, most played first, newest
  first), and a list the user reversed stays reversed on the next field. `Sort::next_x` keeps the absolute
  direction, so two presses from Name A to Z gave Playtime least played first; the phase 3 X and the e2e (`keys XX`,
  `wait first 900006`) expect most played first. The phase 3 keys (`library_sort`, `sort_desc`) are written for the four legacy modes.

### Deviations, with the reason

* The spec names `hub_organize.rs` for Presets, Manage and Rules. They are three sibling modules
  (`hub_filter.rs`, `hub_manage.rs`, `hub_rules.rs`, declared with `#[path]` like the others) because
  `hub_organize.rs` already holds the undo list and the menus and the three together are about 4000 lines.
* Owners the spec does not name: `manage-rename:<row id>`, `game-tags:<key>` (picker), `game-tag-new:<key>`,
  `create:tag`, `create:status`, `rules-value-hi`, `rules-group-mode`, `create:preset`, `rename:preset:<id>`.
  The playlist rename is `rename:pl:<id>`, not `rename:<id>`, because the category rename owns `rename:<tab id>`
  (`rename:cat:<id>`); both are `rename:` plus the collection id.
* `ui_api12_callbacks_have_handlers` counts 42 in the draft and 41 `ApiEvent`s: `Lco.token-color` is pure.
* The Forms pair calls have handlers that refuse (no `pairs` row exists); the pair rows are a Properties item.

### Reuse

`lco_rules` for every query, view, field list, sort, preset state, number parsing and the hint texts;
`lco_state::organize` for every write and its Undo record, `check_field_options`, `removed_options`,
`names::check_name`; step 2's `write_job`, `push_undo`, the app's window (`ask_confirm`) and the guard
(`ask_leave_guard_why`, `leave_guard_answer`).

### Files outside the ui row

* `tests/e2e/run.sh`: the key path to Hide game at both places (900002 and Blue Harbor) from `RRRADDDA` to
  `RRRADDDDDA` (Tags... and Status come before Hide game, 6.1), and its comment.

Read only: `docs/phase4-api-1.2.slint.txt` (by `ui_api12_callbacks_have_handlers`, `include_str!`).

### Contract notes (exact text for the lead's files)

1. `themes/lco/api.slint`, `TextEntry.layout` doc: add "`date` (digits and `-`: YYYY-MM-DD, YYYY-MM or YYYY;
   the digit page)" to the list of layouts.
2. `docs/api.md`, core actions: "`game.tags` \"Tags...\" (group `game`, order 40) opens the multi `picker`
   (owner `game-tags:<key>`); `game.status` \"Status\" (order 45, `has-submenu`) opens a submenu answered by the
   app (rows `game.status:<status key>`, and `game.status:` Clear). Both only with the console's data file."
3. Spec 6.10 step 4: "owner `rename:<id>` for a saved playlist" becomes "owner `rename:pl:<id>` (the collection
   id of the playlist; a category's is `rename:cat:<id>`)".
4. Spec 7.1, `TextEntry.owner` values: add `create:tag`, `create:status`, `create:preset`, `rename:preset:<id>`,
   `manage-rename:<row id>`, `game-tag-new:<key>`, `rules-value-hi` (the "To" step of `between`); `Picker.owner`:
   add `game-tags:<key>`, `rules-group-mode`.
5. Spec 7.1, `Manage.items`: "`ManagedItem.id` is `tag:<id>`, `status:<id>` or `field:<id>`".
6. Spec 6.10: "A playlist with no sort of its own stores `{}`; the editor shows it as Default (`Rules.sort = \"\"`)."

### Goldens that change (not re-blessed: this task does not say so)

At 7262988 (`suite/gate-logs/golden*.log`), compared line by line with step 2's logs. One cause for all the
new names and grown counts: the app now sends the feature `organizing`, so the base theme's `Org.on` is true
(TB-1, TB-14). Then base draws its badge slots on every library tile (`badge-every-tile`; a tile of a favourite
game shows the "Favourite" pill) and, on the game page, the page badge row under the chips, which takes its
height even when empty and moves the title and the chip row up (crop `game-cmp.png`: about 14 px at the crop's
scale; only the title and chip bands differ). Crops in `~/Dev/sandbox/lco-p4/p4-ui-s3/suite/`.

* `tests/golden/run.sh`, new names: `confirm-long-body`, `confirm-power`, `hidden`, `home-0`, `home-1610`, `home-3`,
  `home-43`, `home-720p`, `home-classic`, `home-gear`, `library`, `library-1610`, `library-43`, `library-4k`,
  `library-720p`, `library-classic-pale`, `library-favourites`, `library-last-row`, `library-sort-last`,
  `library-sort-playtime`, `long-titles`, `long-titles-art`, `long-titles-game`, `search-osk`, `search-results`,
  `toast` (the tiles' badges, or tiles behind a window or the OSK). Counts that grew: `collection` 6981 to 35155,
  `game` and `launching` 34944 to 153491, `game-4k` 75255 to 336541, `game-classic` 34837 to 153443,
  `game-favourite` 42083 to 179050, `menu-classic` 52693 to 59657, `running` 44980 to 180500, `running-steam`
  47205 to 191714 (the page badge row). Unchanged: `details`, `game-more`, `game-more-pad`, `menu`, `menu-playing`.
* `tests/golden/api.sh`: unchanged from step 2 (same six names and counts).
* `tests/golden/real.sh`: new `game` 128113 px, `home-0` and `home-3` 6941 px; `library` 62704 to 69646 px;
  `theme-picker` and `ext-consent` unchanged.

To re-bless (an agent whose task says so): the commands of step 1; only the names above may change.

### For the final round

* The filter panel on the base theme with a pad: the four panes, LB/RB between them, B from a value list back
  to its facet, Select closing from any level (`ui_filter_panes_lb_rb` is not written).
* The engine on the user's real library (a copy of pga.db and state.db in a sandbox): facet counts, a group by
  runner, a smart playlist of 2 rules; time to first answer (the 250 ms budget of D30) on the threaded path
  (tests use the inline engine only).
* Tags... and Status from a game's menu on a pad; New tag... with the OSK and a suggestion; the Undo row.
* The rule editor on Orbit and Silver Blades: LB/RB with a dirty editor (the guard), hold-B and Exit with a
  dirty editor (only Back and `Nav.go` are tested).
* A right-click on a tag row and on a rule row opens the row menu (`ui_row_menu_right_click`).

### Open items

* Not built: the `ZONE_KEYS` table and its generated doc table (`ui_zone_keys_table`, `ui_hints_zones` with
  every glyph pressed); `Section.games` focus rules of D82 inside sections (`ui_group_model_stability`);
  Range facets beyond `set-range` (the panel draws the bounds; no `step` snapping); the extension-name prefix
  of group modes (`ui_group_modes_prefixed`); missing-field marking and the Steam note on an empty playlist
  page (`ui_playlist_missing_marked`, `ui_playlist_empty_steam_note`); `RuleNode.warning` tests, the damaged
  rule test (the code asks the window; no test), `ui_rules_value_shapes` (the shapes exist; no test of all of
  them); badge scope and the unknown-token pill (`ui_badges_scope_disabled`, `ui_badge_unknown_pill`,
  `ui_token_unknown_falls_back`); the env pair rows of Properties (pair calls are refused).
* The tests do not cover the threaded `lco-query` path (`Worker`): it is the same `Engine::answer` behind a
  channel; a stale answer is dropped by its number. Not verified in the app.
* "Too slow" (TooSlow) keeps the old list and toasts once; not tested here (needs the 250 ms clock hook).
* Install: ready for the install step; not installed here (this task may not touch `~/.local/bin/lutris-console`).

## Step 4 of 4 (label p4-ui-s4, 2026-11-25)

The seven `golden:real` states, `lutris-console --bench` (R1-7), more section 10 ids, and the final check.
`phase4` had no commit after the last merge (it is an ancestor of `phase4-ui`), so nothing was merged. Five
real bugs were found on the way (by the real states, the bench and the gate run) and fixed with a test each.

Commits, all "p4 ui: ...":

| Commit | What |
|---|---|
| 6107029 | ask the engine again after a flag, category or library change (a tile kept its Favourite pill) |
| a3789c0 | the seven `golden:real` states, their scripts, controls and baselines |
| b071e9a | "Saving..." for a slow flag write, the 60-character error of a name entry, a Hide never waits for a Properties save |
| 8c0a563 | the filter panel asks for its facets when it opens (it opened empty in the app) |
| 18ee5ef | every tab and category counted in one pass (a rebuild sorted the library once per tab) |
| 1676825 | faster grouped pushes, a filter answer brings its badges, a hidden game leaves a grouped view at once |
| b8563b8 | `lutris-console --bench` (`crates/lco-ui/src/bench.rs`) |
| 03242f2 | tests `ui_undo_two_edits_in_10s`, `ui_badges_scope_disabled` |
| 05ea024 | the hint bar follows the zone the theme writes (D82) |
| 5b5f63c | the bench writes flags through the app's own writer |
| (this) | this record |

### What was built, by spec section

**10.3, D86: the real states.** `tests/golden/real-states.toml` has the seven rows with scripts that start
from Home (the key letters of `--script`), a region, `tolerance = 0`, a `without` control and a note:
`library-tabs` (the strip with a Lutris category and a built-in name clash), `library-focus-wine` (the runner
chip on the focused tile), `context-menu-game` (Hide a game, then the menu shows "Undo: Hide Alpha Strike"),
`hidden-view` (Main menu > Hidden games; control: Unhide from the menu empties it), `categories-page`
(control: 25 more games), `properties-launch` (the Launch page with "Wait for pre-launch script completion"
on; control: not pressed), `library-badges` (the Favourite pill; control: Unfavourite takes it away). The
baselines `tests/golden/real/<state>.png` were each looked at before blessing; `tests/golden/UPDATED.txt`
lists the seven pairs for the integrator. `tests/golden/real/ignore.txt` leaves out the "Lutris config file"
row of `properties-launch` (the fixture's absolute path, different in every checkout).

**Spec 9: `lutris-console --bench`.** `bench.rs` is a child module of `hub.rs`, built only with the `e2e`
feature; `main.rs` sends `--bench` to it (a build without the feature says so and exits 2). It builds the real
app (`app::build`, the base theme, a headless window) with its worker threads, the writer queue and the
`lco-query` thread on the 5000-game fixture of `ui-bench.sh`, and refuses a pga.db or data folder that is not
under a `.lco-fixture` marker. It works on copies of the fixture's pga.db and state.db in
`<fixture>/bench-run` (removed at exit), so the fixture stays as built and every run starts from the same
data. Flags are written by the app's own writer (`desktop::set_flag` in test mode) on the copy. Each case runs
2 untimed and 20 timed runs and prints `ok|FAIL <bench-id>/<case> p95=<ms> limit=<ms> profile=release
load=<n>`, then `PASS <bench-id>` when every case of the bench passed; `--list`, `LCO_BENCH_FAKE=1` (one fake
line), exit 2 for no match or a debug build ("not a release build"). Cases: `bench_open_library/open_library`
(150 ms); `bench_ui_5000/` `apply_filter` and `filter_after_play_bump` (60), `open_filter_panel` (100),
`hide_confirm` (100), `editor_count` (150), `key_while_locked` (8, `lockdb.py` holding both databases);
`bench_ui_apply_5000/` `apply_filter_result`, `toggle_group`, `selection_change` (60) and `hide_one_game`
(100), all grouped by runner, with the spec's write counts (a one-game change at most 4 rows and no reset,
a selection change none); `bench_group_push/group_push` (2 ms, 5000 games in 20 groups, 4 groups each).

**What the bench and the real states found, fixed:**
* The filter panel opened with no facets in the app: the panel's request was sent only on the next rebuild
  (`open_layer` rebuilds when the filter layer opens; test `ui_filter_open_asks_for_facets`).
* A rebuild took about 600 ms at 5000 games: each tab and each Categories row sorted the library again
  (`tab_counts` and `visible_cat_counts` count in one pass; test `tab_counts_match_games_of_tab`).
* A grouped push compared and copied every row twice (now one compare per row and only changed rows
  copied: 22 ms to 2.7 ms; test `a_renamed_game_in_a_push_is_one_row_of_its_group`).
* A filter made two engine requests (the list, then the badges of the games it lists). `Req.badges_head` asks
  the engine for the badges of the first 200 games of the list it answers (test
  `a_filter_answer_brings_its_badges`).
* A game hidden in a grouped view was first patched as hidden and removed only when the engine answered
  again (5 model writes). The organized view now leaves out a game hidden since the answer, and a group's
  count is the rows it lists (test `grouped_view_drops_a_hidden_game_at_once`).
* After Unfavourite the tile kept its Favourite pill: the engine was not asked again after a flag, category or
  library change (test `ui_badges_follow_flag_write`).
* The hint bar kept the keys of the old zone after a page opened (gate run, `golden:real:categories-page`:
  Select and Back only). D82 says Rust reads `Nav.zone` after every key it sees; that read was missing.
  The hub now reads the zone after each host key and five times 100 ms apart after a route change (the
  theme writes the new page's zone when its focus lands, after the push), and pushes the hint bar again when
  the zone changed. Nothing runs when there is no input and no theme instance (tests
  `hints_follow_zone_write`, `hints_follow_zone_after_route_change`).

**Spec 9 and 6.3 writes.** A flag write that has not answered after 300 ms says "Saving..." once (on
`Deps::instant`); a second press on the same game and flag while one is in flight is ignored (one write),
nothing changes on screen until the write confirms, and a locked database changes nothing and says "Lutris
database is busy, try again" (`ui_flag_busy_keeps_state_and_toasts`). A Hide does not wait for a Properties save
in progress (`ui_hide_not_blocked_by_properties_save`, with a fake helper that blocks until the test
releases it: an order, not a time). A name entry cut at its limit says "60 characters at most" and the live
name check does not wipe that error (`ui_text_entry_max_length_error`).

### Tests (spec ids) and their status

| Id | Status |
|---|---|
| `golden:real:library-tabs`, `library-focus-wine`, `context-menu-game`, `hidden-view`, `categories-page`, `properties-launch`, `library-badges` | ok (`make golden-real` at 05ea024; `categories-page` twice more with `--twice`) |
| `golden_negative_control_real_*` (the seven) | ok |
| `bench_open_library`, `bench_ui_5000`, `bench_ui_apply_5000` | ok, `PASS` lines (numbers under Suite) |
| `bench_group_push` | **FAIL**: p95 2.67 to 2.76 ms, limit 2 ms (open items) |
| `bench_line_has_profile_and_load` | ok (`tests/lint/gate_selftest.sh`; `bench_filter_unmatched_exits_2`, the gate's, ok too) |
| `ui_flag_busy_keeps_state_and_toasts`, `ui_hide_not_blocked_by_properties_save`, `ui_text_entry_max_length_error` | ok |
| `ui_undo_two_edits_in_10s`, `ui_badges_scope_disabled`, `hints_follow_zone_write` | ok (also through `tests/run-id.sh --id`) |
| `ui_badges_*` | ok (`ui_badges_importance_order`, `ui_badges_core_before_ext`, `ui_badges_scope_disabled`, `ui_badges_follow_flag_write`) |

Tests with names of their own (not spec ids): `ui_badges_follow_flag_write`, `ui_filter_open_asks_for_facets`,
`tab_counts_match_games_of_tab`, `a_renamed_game_in_a_push_is_one_row_of_its_group`,
`a_filter_answer_brings_its_badges`, `grouped_view_drops_a_hidden_game_at_once`,
`hints_follow_zone_after_route_change`.

Mutations, all caught (list in `~/Dev/sandbox/lco-p4/p4-ui-s4/mutations.txt`, 24 lines): for example the
`org_changed` after a flag write dropped, the "Saving..." toast dropped, the 300 ms busy check off, `cut` not
set, the filter layer not rebuilt, a doubled category counted twice, the host copy of a group not updated, the
hidden filter of an organized view dropped, `badges_head` 0 on either side, `UNDO_FOR` 12 s, `UNDO_MAX` 4,
Undos appended oldest first, a badge's scope dropped, `enabled` ignored in lco-rules (reverted), no zone read
after a key or after a route change, one read instead of five.

Not written (68 ui ids): `app_migration_failure_state_off`, `ui_badge_unknown_pill`, `ui_command_gate_effect`,
`ui_command_gate_walk`, `ui_context_menu_pointer`, `ui_delete_window_counts_users`,
`ui_demo_fallback_writes_nothing`, `ui_empty_states`, `ui_empty_up_enters_top`, `ui_ext_action_inflight_guard`,
`ui_ext_event_log_capped`, `ui_ext_event_no_refresh_when_invisible`, `ui_fake_writes_nothing`,
`ui_filter_panes_lb_rb`, `ui_focus_after_pair_remove`, `ui_focus_after_preset_apply`,
`ui_focus_after_preset_delete`, `ui_focus_after_remove_from_category`, `ui_focus_after_rule_delete`,
`ui_focus_save_row_disabled`, `ui_form_right_click_never_saves`, `ui_forms_properties_*`,
`ui_grid_a_on_empty_does_nothing`, `ui_group_modes_prefixed`, `ui_hint_undo_expires`,
`ui_hints_lb_rb_roots_look`, `ui_hints_zones`, `ui_identity_clear_waits_two_loads`, `ui_model_diff`,
`ui_name_rules_presets_playlists_fields`, `ui_organize_rows_are_form_rows`,
`ui_overwritten_prompt_theme_cannot_answer`, `ui_overwritten_resave_never_writes_mask`, `ui_pairs_late_update`,
`ui_picker_form_owned_b_discards`, `ui_playlist_empty_steam_note`, `ui_playlist_missing_marked`,
`ui_pointer_hover_focus`, `ui_preset_cleared_toast_orbit_lbrb`, `ui_properties_helper_hang`,
`ui_properties_log_masks_secrets`, `ui_properties_overwritten_prompt`, `ui_properties_save_pending_text`,
`ui_props_choice_picker_long`, `ui_props_option_type_rows`, `ui_props_pair_menu_pad`,
`ui_row_controls_follow_state`, `ui_row_menu_right_click`, `ui_rules_damaged_replace`, `ui_rules_node_warning`,
`ui_rules_value_shapes`, `ui_runner_icon_focus_only`, `ui_scan_state_none_user_told`,
`ui_selection_uses_cached_gate`, `ui_snapshot_scenarios_phase4`, `ui_stale_snapshot_dropped_after_write`,
`ui_text_entry_date_keys`, `ui_token_unknown_falls_back`, `ui_undo_menu_focus_rules`,
`ui_undo_pad_delete_category`, `ui_ways_in_pointer`, `ui_worker_double_play_during_gate`,
`ui_worker_enable_then_disable`, `ui_worker_late_result_after_route_change`, `ui_worker_quit_during_gate`,
`ui_worker_remove_during_enable`, `ui_worker_veto_hostile_text`, `ui_zone_keys_table`. Some need code that
does not exist yet (`ui_text_entry_date_keys`: a Today key and live date checks; `ui_stale_snapshot_dropped_after_write`:
a write generation on snapshots; `ui_zone_keys_table`: the `ZONE_KEYS` table); most need only the test.

### Suite

`make JOBS=3 check-partial MERGE=ui` ran at 03242f2 (`check-partial.log` in
`~/Dev/sandbox/lco-p4/p4-ui-s4/`; the gate's step logs in `target/gate/`).

| Step | Result |
|---|---|
| check (821 s), helper-test, e2e, e2e-startup, e2e-library, e2e-themes, e2e-ext, e2e-focus, theme-check, install-test, core-readback, core-integration | green |
| lint-partial | red at 03242f2: `lint_write_sites` (the bench's own flag write call site); fixed in 5b5f63c, `make lint-partial` then green (17 scripts, 34 PASS lines) |
| golden, golden-api | red with exactly step 3's names and pixel counts (compared line by line with step 3's logs): nothing new |
| golden-real | red with step 3's names (`game`, `home-0`, `home-3`, `library`, `theme-picker`, `ext-consent`) and `golden:real:categories-page` (the hint bar, fixed in 05ea024); the other six real states and all seven controls PASS |
| merge-ids | red: 495 ok, 5 failed, 72 matched no test. The 5: `lint_write_sites` and `golden:real:categories-page` (both fixed since, re-run ok), `bench_group_push` (FAIL, open), `golden:confirm-delete-category` and `golden_negative_control_*` (pending ui-confirm) |

After the fixes: `cargo test -p lco-ui --features e2e -j 3` 819 passed, 3 ignored, the hidden app tests 7
passed; clippy `-D warnings` with and without `e2e`; `cargo fmt`; `make golden-real` (the seven states and
controls PASS, the six step 3 names as before); `tests/run-id.sh --id hints_follow_zone_write
ui_undo_two_edits_in_10s ui_badges_scope_disabled 'ui_badges_*' lint_write_sites lint_ui_no_db`: 6 ok.
Note: merge-ids compiled `lco-ui` after the zone change had been written to `hub.rs` (not yet committed), so
its lco-ui ids ran on 03242f2 plus that change.

Benches (`tests/bench/bench.sh <id>`, load 2.2 to 2.7, the machine was not idle): `open_library` 55.4;
`apply_filter` 40.1, `filter_after_play_bump` 44.5, `open_filter_panel` 46.3, `hide_confirm` 35.1 (33.1 with
the app's writer), `editor_count` 27.5, `key_while_locked` 0.075; `apply_filter_result` 53.3 to 57.9,
`hide_one_game` 66.0 to 66.5, `toggle_group` 19.2, `selection_change` 6.3; `group_push` 2.67 (FAIL). The
gate's merge-ids runs at load 0.6 to 1.1 gave the same (group_push 2.70).

The user's hidden-games flow, in a hidden run at 5b5f63c (`realcheck/run.sh`, shots in
`~/Dev/sandbox/lco-p4/p4-ui-s4/realcheck/fx/shots/`, each looked at): Hide from the game menu closes
the menu and says "Alpha Strike hidden. Find it in Main menu > Hidden games" with Undo; Main menu shows
"Hidden games (2)"; the Hidden games page lists the two; Unhide says "Delta Quarry is back in your library";
the empty page says "No hidden games. Press B to go back."; the `empty` zone's menu offers "Undo: Unhide Delta
Quarry"; B goes back to the Library.

User data: `user-data-start.txt` (11:20) and `user-data-end.txt` (14:45) differ, not by this task: the
installed `~/.local/bin/lutris-console` has mtime 11:36:52 (an install outside this task; none ran here), and
from 12:02:59 that app ran on the real data (`app.lock`, `config.toml` 141 to 172 bytes, `state.db.bak-v4`,
`state.db.daily-20261125`, `helper-cache/`, the helper's `__pycache__`, two theme-cache files).
`~/.local/share/lutris/pga.db` keeps its size (135168) but its mtime moved from 2026-11-23 23:57:12 to
2026-11-25 12:18:33, during that app's run; no command of this task opened it (every app run here was hidden
on a fixture, and the bench refuses a pga.db without a `.lco-fixture` marker). `~/.config/lutris` does not
exist.

### Decisions

* U4-1. The real states draw every label in one fixture folder (`target/golden-real-states/fx`), so a path a
  page shows is the same in a row, its second render and its controls; the Properties helper is copied into
  that fixture (`real_states.py`).
* U4-2. The bench works on copies of pga.db and state.db and writes flags with `desktop::set_flag` (test mode)
  on the copy: the engine must see a hide in a grouped view, and the bench must not add a Lutris write call
  site. The writer's dated backup goes to the fixture's `data/lutris/backups` (one per bench process).
* U4-3. `bench_ui_apply_5000` runs grouped by `core.runner`: the 5000-game fixture has no tags, and a runner
  group holds each game once, so a one-game change is the 4 writes the spec counts. Its time limits are 60 ms
  (the "60 ms rows" of section 9) and 100 ms for `hide_one_game` (the Toggle hide row); the spec gives write
  counts for this bench, not times.
* U4-4. A hide case settles between runs (the engine's answer to the last run is not timed into the next) and
  counts the writes of the change and of the answer that follows it.
* U4-5. `Req.badges_head`: the engine adds the first 200 keys of the list it answers to the badge window;
  `org_window` names the list's games only when the view is not the engine's list (the phase 3 list, the
  Recently played tab). This replaces the second request of U3-2.
* U4-6. A game hidden in an organized view leaves the list at once (the engine lists hidden games only when
  they are shown), and a group's count is the number of rows it lists; the engine's count follows on its next
  answer.
* U4-7. `set_sections` with the same sections and headers patches each section in one pass (one compare per
  row, only changed rows copied and written); anything else takes the keyed path as before.
* U4-8. D82's read of `Nav.zone`: after each host key (next loop turn) and five times, 100 ms apart, after a
  route or top-layer change; only with a theme instance attached; the hint bar is pushed again only when the
  zone is not the one it was built for. A bounded read per input, not a polling timer.

### Deviations, with the reason

* `hide_confirm` writes through the app's flag writer on a copy of the fixture, not "a fake pga writer": with
  a fake writer the engine never sees the hide (U4-2).
* `bench_ui_apply_5000` groups by runner, not by tag (U4-3).
* The zone is also read after a route change, not only after a key (U4-8): the key that opens a page is read
  before the page's focus lands.

### Reuse

`tests/bench/ui-bench.sh`, `bench.sh`, `run-hidden.sh`, `tests/e2e/lockdb.py` (e2e-gate's);
`tests/golden/real_states.py` and `compare.py` (themekit's); `desktop::set_flag`, `app::build`,
`app::open_state`, the step 2 writer queue (`write_job`) for the bench's play sessions.

### Files outside the ui row

* `tests/golden/real_states.py` (themekit's): the helper is copied into the fixture, and one fixture folder
  for every label (a3789c0).
* `tests/golden/real-states.toml`: the seven rows and a new header comment (a3789c0); `tests/golden/real/`
  (baselines, `ignore.txt`), `tests/golden/UPDATED.txt`.
* `tests/lint/ui_no_db.allow`: a line added in b8563b8 and removed in 5b5f63c (no change in the end).

### Contract notes (exact text for the lead's files)

1. Spec 9, targets table, row "UI apply through `host.rs`": add "The cases run grouped by `core.runner` (the
   5,000-game fixture has no tags); their limits are 60 ms (apply a filter result, toggle a group, a selection
   change) and 100 ms (hide one game)."
2. Spec 9, row "Toggle hide or a category": "(a fake pga writer on the fixture)" becomes "(the app's flag
   writer in test mode on the bench's copy of the fixture pga.db)".
3. Spec 7.1, `Nav.zone` (D82): after "Rust reads it (no callback) after every key or pointer press it sees"
   add "and, after a route or layer change, up to five times 100 ms apart until the new page's zone lands".
4. Spec 5.8: "the badges of the first 200 games of an organized list come with the list's answer (one
   request per change)".
5. Spec 9, `bench_group_push`: the target is 2 ms; measured 2.7 ms with one compare per row (20,000 rows).
   Either the lead raises it to 3 ms or a later step changes how rows are compared (open items).

### For the final round

* `make bench` on an idle machine (load under 1), and on the user's monitor session: `group_push`,
  `apply_filter_result` (57.9 ms at load 2.3, near its 60) and `hide_one_game`.
* The hint bar on the base theme with a pad: open Categories, a manager, the filter panel and the rule editor
  from the main menu and check that Rename and Menu show at once (U4-8).
* Hide a game in a grouped and in a filtered view: the tile goes at once and the group's count follows.

### Open items

* `bench_group_push` fails: 2.67 to 2.76 ms against 2 ms. The time is one full compare of 20,000 `Game`
  rows (about 135 ns each). Ways down: a row generation per game set by the hub (compare numbers, not rows),
  or a hash kept with each row. Not done here.
* 68 ui ids have no test (listed above).
* The engine's threaded path is now measured by the bench, but no unit test runs `Worker`.
* Install: ready for the install step; not installed here (this task may not touch `~/.local/bin/lutris-console`).

## Verification 1 (label p4-ui-fix1, 2026-11-25 and 2026-11-26)

Every finding of the first verification of the ui row (spec review `spec-*`, defects review `defects-*`), fixed
on `phase4-ui` from 4ab67bc on; `phase4` (82344e6) had not moved, so it was not merged again. Each fix has a test
that was shown to fail before the fix: a mutant that puts the old behaviour back, run with
`cargo test --features e2e --bin lutris-console -- <tests>` (logs in `sandbox/lco-p4/p4-ui-fix1/mut/` and
`mutations-batch1.txt` to `mutations-batch11.txt`). Mutants missed at first were equivalent (replaced by
stronger ones) or showed a weak test that was then fixed; each is noted in its log. One mutant stays missed as
equivalent: the masking of a secret env value in `FormState::pending` (batch 10), because every reader of those
texts (`props_command_rows`) masks them again with `mask_text`.

| id | outcome | what changed | test |
|---|---|---|---|
| spec-1, defects-2 | fixed (14420d4) | The Organize page lists every custom field: text, date (the date keyboard), number, bool, enum and multi_enum rows edit and write through `set_custom`; rating and duration show as info rows; an unset value is `unset` (the em dash) and a row clears back to unknown. | `ui_organize_custom_rows_edit`, `ui_organize_custom_rows_clear_to_unknown` |
| spec-2, defects-3 | fixed (bb1a52b), one part open | `SaveWatch` (lco-core) remembers each saved yml; the tick, opening Properties and Play check it; a changed file opens the app's window (OverwrittenResave) with the rows Lutris changed, secrets as "set, enter it again"; Save again writes the user's values, never the mask. Open: the `properties_edit` row is not marked `overwritten`, lco-state has no call for it (contract note 3). | `ui_properties_overwritten_prompt`, `ui_overwritten_resave_never_writes_mask`, `ui_overwritten_prompt_theme_cannot_answer` |
| spec-3, defects-11 | partly fixed | Tests added for 32 ids that had none (listed below the table). 39 ui ids still have no test (listed below); the threaded query `Worker` still has no unit test. | the ids themselves |
| spec-4, defects-16 | fixed (4ffa154), one part open | One `ZONE_KEYS` table (6.0) drives the hint bar: a key shows only when its cell is live, in the order A, B, Menu, X, Y, Select, LB/RB, Guide; Menu reads "Unhide" in Hidden; Select only on library and collection; the LB/RB strip only on library; a theme's `nav.lb_rb = "roots"` reads "Section". Open: X Reset and Y Actions on Properties rows, because no API tells Rust which row has focus (contract note 1). Seen in the hidden run below. | `ui_hints_zones`, `ui_zone_keys_table`, `ui_hints_lb_rb_roots_look`, `zone_keys::the_spec_table_is_zone_keys`, `zone_keys::a_hint_only_for_a_live_key` |
| spec-5, defects-7 | fixed (07c8293) | Flag writes take the run's `WritePolicy` (`Writer::set_flag`); the paths come from `policy::discover_paths`; the id-reuse clean-up uses `Writer::clear_game_categories`. Test mode without a fixture resolves no Lutris folder and writes nothing; a fake or demo run writes nothing (outside test mode `discover_paths` ignores `LCO_LUTRIS_DATA_DIR`, lco-core's rule and test). | `the_flag_write_follows_the_write_policy`, `ui_fake_writes_nothing`, `ui_demo_fallback_writes_nothing`, `a_test_run_without_a_fixture_resolves_no_lutris_folder` |
| spec-6, defects-8 | fixed (07c8293) | `tests/lint/ui_no_db.allow` and `write_sites.allow` list only the call sites that are left; the ten `ui (M2 ...)` lines are gone. | `lint-partial` (`lint_ui_no_db`, `lint_write_sites`) |
| spec-7, defects-10 | fixed (14420d4, 9806fc9, ee05869, 2a893f5) | Organize: form-owned pickers for Status, Tags, enum and multi_enum (A picks or toggles, Menu hands the set to the form, B discards; New tag is pending until Save). Lutris rows by the 7.1 table: label = info, string and command_line = text, bool = toggle, range = slider, choice = choice (a picker `props-choice:<row>` above 8 entries), choice_with_entry and choice_with_search = choice with an "Other..." row (and an "Other..." entry in the long picker), file and directory = path, multiple_file = longtext, mapping = pairs, any other type = readonly (never edited or cleared). The 1.2 kinds of the Organize rows: status, rating, tags, longtext. `pairs`: the game's own variables editable (A edits the value; a secret's value never leaves the form), the inherited ones read-only with their source; Y opens the pair's menu (`menu-target-kind = pair`: Override here, Disable here for an inherited one, Change name, Remove for an own one); Add variable is a name then a value; Save sends the whole own mapping with the copied names in `explicit_env`; a reload keeps the user's edits and the file's new entries. The Steam rows (Steam client arguments, "Steam keeps its own per-game launch options; this app does not read them"). The Launch text rows open the keyboard on the symbols page. Restore previous (the backups picker, newest first, "Original", an earlier install greyed and refused; the app's window; `restore`; the options read again). | `ui_organize_rows_are_form_rows`, `ui_picker_form_owned_b_discards`, `ui_command_gate_effect`, `ui_props_option_type_rows`, `ui_props_choice_picker_long`, `ui_secret_env_masked`, `ui_props_pair_menu_pad`, `ui_forms_properties_inherited_env_override_disable`, `ui_pairs_late_update`, `ui_focus_after_pair_remove`, `ui_props_steam_rows`, `ui_forms_properties_symbols_page`, `ui_forms_properties_restore_list` |
| spec-8, defects-5 | fixed (fb292b2) | A game whose Lutris id may be reused reads its facts through `LutrisFacts` (D64): no badge, "Status unknown", left out of the default views and Recent; `hide_stale_flags` no longer writes 0. | `a_stale_game_is_unknown_not_zero` |
| spec-9 | fixed (14420d4, 67d8ac9) | The game page and Details show the Organize values and the set custom fields read-only (read on a worker, cached by data generation, refreshed after a Save or an Undo); an unknown one is left out. The read writes no game row (a first version did, and `bench_ui_apply_5000` caught it). | `ui_organize_values_on_game_page`, `the_organize_read_of_a_selection_writes_no_game_row` |
| spec-10, defects-13 | not fixed | `bench_group_push` stays at about 2.7 ms against 2 ms. Slint compares `Image` by pointer, so the cost is the 13 string compares of each of 20,000 rows; under 2 ms needs a per-row revision in the row model, a contract change (contract note 6). | none (decision for the lead) |
| spec-11 | answered with evidence | The golden pending marks stay: the confirm states need the dev tool (`lco-theme`, themekit) to pass the whole `ConfirmView` (rows and cancel label), and baselines blessed by an agent whose task says so; this task may bless only the real-state baselines (contract note 5). | none |
| spec-12 | fixed (4ab67bc) | Favourite and Unfavourite have the toast's Undo. | `favourite_toast_has_undo` |
| spec-13 | fixed (4ab67bc) | A category or playlist tab's menu has "Manage categories" (6.0 row `top`, 6.6). | `ui_collection_menu_rows` |
| spec-14 | fixed (4ab67bc) | The Exit window says "Unsaved changes in the playlist will be lost" while the rule editor has unsaved changes (6.10 item 6). | `ui_rules_guard_any_exit` |
| spec-15 | fixed (4ab67bc) | The date keyboard has the Today key and checks the date live. | `ui_text_entry_date_keys` |
| defects-1 | fixed (4ab67bc) | The form is read-only while its Save runs; an edit made after the Save started stays dirty when the write lands. | `props_edit_during_save_is_refused`, `mark_written_keeps_a_later_edit_dirty` |
| defects-4 | fixed (07c8293) | After the fallback adopts the real data, nothing is organized into the memory store. | `ui_demo_fallback_writes_nothing` |
| defects-6 | fixed (07c8293) | The id-reuse clean-up waits for two loads that agree. | `ui_identity_clear_waits_two_loads` |
| defects-9 | fixed with a compensating write (14420d4) | One Save writes the Organize rows in order and, when one fails, puts the old values back and deletes the tags it created. lco-state has no one-transaction call for this; contract note 2 asks for one. | `ui_organize_failed_save_puts_back` |
| defects-14 | fixed (4ab67bc) | A failed Undo write leaves no busy mark. | `a_failed_undo_write_leaves_no_mark` |
| defects-15 | fixed (4ab67bc) | A writer that fails to start or panics clears the organizer's and the Properties form's busy marks. | `a_writer_spawn_failure_clears_the_organizer_mark`, `a_panicking_write_clears_the_organizer_mark`, `props_save_spawn_failure_and_panic_end_the_save` |

Spec ids that got their test here (spec-3, 32): `ui_organize_rows_are_form_rows`, `ui_picker_form_owned_b_discards`,
`ui_properties_overwritten_prompt`, `ui_overwritten_resave_never_writes_mask`, `ui_overwritten_prompt_theme_cannot_answer`,
`ui_hints_zones`, `ui_zone_keys_table`, `ui_hints_lb_rb_roots_look`, `ui_identity_clear_waits_two_loads`,
`ui_text_entry_date_keys`, `ui_command_gate_effect`, `ui_command_gate_walk`, `ui_pointer_hover_focus`,
`ui_context_menu_pointer`, `ui_drawn_runner_icon_on_focus`, `ui_runner_icon_focus_only`, `ui_runner_glyph_fallback_chip`,
`ui_undo_pad_delete_category`, `ui_fake_writes_nothing`, `ui_demo_fallback_writes_nothing`, `ui_props_pair_menu_pad`,
`ui_pairs_late_update`, `ui_focus_after_pair_remove`, `ui_props_choice_picker_long`, `ui_props_option_type_rows`,
`ui_forms_properties_*` (`_inherited_env_override_disable`, `_symbols_page`, `_restore_list`),
`ui_properties_save_pending_text`, `ui_properties_log_masks_secrets`, `ui_form_right_click_never_saves`, and after
the suite run `ui_hint_undo_expires`, `ui_token_unknown_falls_back`, `ui_empty_up_enters_top` (batch 11).

Ids that still have no test (39): `app_migration_failure_state_off`, `ui_badge_unknown_pill`,
`ui_delete_confirm_theme_cannot_skip`, `ui_delete_window_counts_users`, `ui_empty_states`,
`ui_ext_action_inflight_guard`, `ui_ext_event_log_capped`, `ui_ext_event_no_refresh_when_invisible`,
`ui_filter_panes_lb_rb`, `ui_focus_after_preset_apply`, `ui_focus_after_preset_delete`,
`ui_focus_after_remove_from_category`, `ui_focus_after_rule_delete`, `ui_focus_save_row_disabled`,
`ui_grid_a_on_empty_does_nothing`, `ui_group_modes_prefixed`, `ui_model_diff`,
`ui_name_rules_presets_playlists_fields`, `ui_playlist_empty_steam_note`, `ui_playlist_missing_marked`,
`ui_preset_cleared_toast_orbit_lbrb`, `ui_properties_helper_hang` (needs the test-only `LCO_HELPER_CMD`, which does
not exist), `ui_row_controls_follow_state`, `ui_row_menu_right_click`, `ui_rules_damaged_replace`,
`ui_rules_node_warning`, `ui_rules_value_shapes`, `ui_scan_state_none_user_told`, `ui_selection_uses_cached_gate`,
`ui_snapshot_scenarios_phase4`, `ui_stale_snapshot_dropped_after_write`,
`ui_undo_menu_focus_rules`, `ui_ways_in_pointer`, and the six `ui_worker_*` ids (`double_play_during_gate`,
`enable_then_disable`, `late_result_after_route_change`, `quit_during_gate`, `remove_during_enable`,
`veto_hostile_text`). The record of step 4 said 68 and the review counted 71 to 75; the count above is
`owners.txt` rows owned by ui in lco-ui (217) with no `fn <id>` under `crates/` (a prefix id counts when one test
starts with it), at 2a893f5 plus the tests of a1c1c46, less the three of batch 11. The gate's
`merge-ids` at 4a9ba18 printed the 42 "no test matched" lines; the three of batch 11 were added after it.

### Decisions

* V1-1. `runner.dxvk_version` is on rule 4's fixed list (4.4, D34), so even an offered version opens the app's
  window; the spec's sentence "an offered version string does not open it" (10.1, `ui_command_gate_effect`) holds
  for a choice with entry that is not on that list. The test checks both (contract note 7).
* V1-2. A typed value of a choice with entry is listed as a choice of its own and picked, so the form's value is
  still a choice index; the app's window shows the values, not the indexes.
* V1-3. The Organize write is several lco-state calls; a failure puts the old values back and deletes the tags
  the Save created (defects-9). One transaction needs an lco-state call (contract note 2).
* V1-4. `NavSpec.lb_rb` (lco-themes manifest, default empty) says what LB/RB do in a theme: `roots` reads
  "Section". It is the one change outside the ui row.
* V1-5. `Pair.id` is `<row id>/<NAME>` (`system.env/DXVK_HUD`, `runner.overrides/<NAME>`): unique across the
  form and stable over a reload. The spec's first example says `env/<NAME>` (contract note 8).
* V1-6. A on an inherited variable does nothing (6.2: inherited rows are read-only); its menu (Y) has Override
  here and Disable here. Every name of the game's own env that the file does not hold yet goes into
  `explicit_env` (Add variable, Override, Disable), so the helper's `env-copy-inherited` check still refuses any
  other copy.
* V1-7. A dirty `pairs` row carried over a reload (`FormState::carry_from`) applies the user's edits to what the
  file holds now, so an entry Lutris added meanwhile is kept by the whole-mapping Save instead of dropped.
* V1-8. "Other..." of a choice with entry is a form row of its own (kind `button`, id `<row>#other`) right after
  the choice: on a short list A steps the choice (base theme), so the keyboard needs its own row; the long
  picker also ends with "Other...".
* V1-9. The 1.2 kinds of the Organize rows (status, rating, tags, longtext) and of `multiple_file` (longtext)
  are what the theme sees; the form edits them like the kind they replace (`forms::base_kind`), so every edit
  rule stays one rule.
* V1-10. Restore previous labels a backup by the UTC date and time in its name (the same rule as the date
  fields, which never use the local zone); a name without a time is shown as it is.
* V1-11. On Properties a menu asked for anything but a pair opens nothing (Menu is Save there, R2-9): a
  right-click on a row used to open the selected game's menu.

### Files outside the ui row

* `crates/lco-themes/src/manifest.rs` (`NavSpec.lb_rb`, serde default) and `crates/lco-themes/src/manager.rs`
  (`lb_rb_roots()`), 4ffa154.
* `crates/lco-core/src/yaml_watch.rs` users only (no change to lco-core).
* `tests/lint/ui_no_db.allow`, `tests/lint/write_sites.allow` (07c8293).
* `docs/themes/api-reference.md`, regenerated with `scripts/gen-theme-api-doc.py`.
* `tests/golden/real-states.toml`, `tests/golden/real/*.png`, `tests/golden/real/ignore.txt` and
  `tests/golden/UPDATED.txt` (the ui row's real states, ee51ae2).

### Goldens

* Re-blessed (the ui row's own real states, each picture looked at; listed with a note in `UPDATED.txt` for
  the integrator to sign): `golden:real:library-tabs`, `library-focus-wine` and `library-badges` (the hint bar
  adds Filter on Select), `hidden-view` (Unhide on Menu, no Search or Tab), `categories-page` (the hint bar in
  `ZONE_KEYS` order), `properties-launch` (Steam client arguments, the Steam info row and Restore previous; the
  script steps one more row; the ignore box of the config path moved with the page). `context-menu-game`
  unchanged. All seven PASS and their seven controls PASS.
* Not re-blessed (this task does not say so): the phase 3 scenario, api and real goldens that the hint bar and
  the favourite toast's Undo change; the names are in "Goldens that change" below.

### The user's hidden-games flow (hidden run)

`sandbox/lco-p4/p4-ui-fix1/realcheck/run.sh` on the synthetic fixture (nested KWin, `--clean-exit`, rc 0): Menu
on a game, Hide game; the toast "Alpha Strike hidden. Find it in Main menu > Hidden games" with Undo and the menu
closed; Main menu with "Categories" and "Hidden games (2)"; the Hidden games page (hint bar: Open, Back, Unhide,
Sort); Unhide from the menu twice ("... is back in your library", the menu closed each time), the page stays on
"No hidden games. Press B to go back." with "Undo" on Menu; Undo hides the game again; B goes back. Every step
passed and the screenshots (`realcheck/fx/shots/`) were looked at.

### Suite

`make JOBS=3 check-partial MERGE=ui` ran at 4a9ba18 (`sandbox/lco-p4/p4-ui-fix1/gate/check-partial-v1b.log`, the
step logs in `target/gate/`; a first run at d0a9e94 is `check-partial-v1.log`). `phase4` was still 82344e6, the
merge base, so nothing was merged.

| Step | Result |
|---|---|
| check (831 s), lint-partial (17 scripts), helper-test, e2e, e2e-startup, e2e-library, e2e-themes, e2e-ext, e2e-focus, theme-check, install-test, core-readback, core-integration | green |
| golden | red: 41 names (step 4: 40), below |
| golden-api | red: 14 names (step 4: 6), below |
| golden-real | red: step 4's six phase 3 names; the seven `golden:real:*` states of the ui row and their seven controls PASS |
| merge-ids | red: 527 ok, 3 failed, 42 matched no test (step 4: 495, 5, 72; the first run of this label: 511, 10, 51). The 3: `bench_group_push` (spec-10, open), `golden:confirm-delete-category` and `golden_negative_control_*` (`pending ui-confirm`). The 42 are the list above before batch 11. |

After the run (batch 11 and one test fix, below): `cargo test -p lco-ui --features e2e -j 3 -- --test-threads=3`
871 passed, 3 ignored, and the hidden app tests 7 passed (`gate/e2e-cargo-v1c.log`); `tests/run-id.sh --id` for
the three new ids: 3 ok; `lint_docs_phase4` PASS; clippy `-D warnings` with and without `e2e`; `cargo fmt`.

A flaky test, fixed: the first e2e run after the gate failed once in
`the_state_db_is_kept_when_the_host_cannot_start` ("state.db kept without a host"; it passed five times alone).
Cause: `app_migrates_while_host_lock_held` (step 1) dropped the app lock before its guard switched the owner
check off, so for a moment the check was on with no owner and a state.db opened by any other test of the binary
was refused. The guard now goes first; an assertion at the end of that test failed before the change ("the check
is on with no owner") and passes after it.

### Goldens that change (not re-blessed: this task does not say so)

Compared name by name with step 4's logs (`sandbox/lco-p4/p4-ui-s4/check-partial.log`); the first run of this
label had the same names and counts. Crops in `sandbox/lco-p4/p4-ui-fix1/goldens/` (`*-cmp.png`, top the
baseline, below the new picture), each looked at. Two causes: the hint bar follows `ZONE_KEYS` (4ffa154,
05ea024: the order A, B, Menu, X, Y, Select, LB/RB, Guide; Menu only while it does something, so it is gone in
`empty` with nothing pending; "Filter" on Select in the library; "6 tiles" on LB/RB at Home; "Unhide" on Menu and
no Search on the Hidden page; "Main menu" at the api sizes; the multi picker reads "Close" on B and Menu), and
the favourite toast has its Undo (4ab67bc, `game-favourite`). The Favourite and Hidden badges on tiles and the
"Last started in Lutris" chip were already in step 3 and step 4.

* `tests/golden/run.sh`: new `empty` 7210 px. Grown: `collection` 35155 to 38756, `game` and `launching` 153491 to
  164964, `game-4k` 336541 to 361505, `game-classic` 153443 to 164925, `game-favourite` 179050 to 222809, `hidden`
  25377 to 36375, `home-0` 21049 to 37989, `home-1610` 8641 to 29739, `home-3` and `toast` 7952 to 24892,
  `home-43` 4884 to 10589, `home-720p` 2014 to 6438, `home-classic` 22278 to 39233, `home-gear` 20883 to 29344,
  `library` 21190 to 24791, `library-4k` 47042 to 55086, `library-720p` 5386 to 6337, `library-classic-pale`
  27853 to 31455, `library-favourites` 28150 to 31751, `library-last-row` 13934 to 17535, `library-sort-playtime`
  21191 to 24792, `long-titles` 20883 to 37823, `long-titles-art` and `long-titles-game` 208006 to 219479,
  `running` 180500 to 191973, `running-steam` 191714 to 203187. Unchanged from step 4: `confirm-long-body`,
  `confirm-power`, `details`, `game-more`, `game-more-pad`, `library-1610`, `library-43`, `library-sort-last`,
  `menu`, `menu-classic`, `menu-playing`, `search-osk`, `search-results`.
* `tests/golden/api.sh`: new `home-1080` and `home-1440` (about 12520 px), `library-1080`, `library-1440`,
  `no-art-1080`, `no-art-1440` (about 11847 px), `picker-1080`, `picker-1440` (about 2960 px); grown `game-1080`
  and `game-1440` 7237 to 16356. Unchanged: `context-menu-*`, `main-menu-*`.
* `tests/golden/real.sh`: grown `home-0` and `home-3` 6941 to 23881, `game` 128113 to 139586, `library` 69646 to
  73247; `theme-picker` and `ext-consent` unchanged.

To re-bless (an agent whose task says so): `tests/golden/run.sh --update`, `tests/golden/api.sh --update` and
`tests/golden/real.sh --update`, then look at every UPDATED picture: only these names may change.

### Contract notes (exact text for the lead's files)

1. Spec 6.0 (hint bar): "X Reset and Y Actions on Properties rows need the theme to report the focused row
   (`Forms.focused-row`, in-out, 1.2); until it exists the hint bar leaves them out."
2. Spec 4.2 (lco-state): "`organize::apply_edit(key, OrgEdit)` writes status, tags (creating pending tags by
   fold), custom values and tag deletes in one transaction." Until then the ui puts the old values back on
   failure.
3. Spec 4.5 (overwritten): "lco-state `properties_edit_mark(key, row, state)` sets a row's state to
   `overwritten`; the ui calls it when the tick finds a changed file."
4. Spec 7.1 manifest table: "`nav.lb_rb` (string, default empty): `roots` when LB/RB move between the theme's
   top sections; the hint reads Section."
5. Spec 10.4 goldens: "the confirm states are rendered by `lco-theme` with the whole `ConfirmView` (rows,
   cancel label); their baselines are blessed by the themekit step that adds it."
6. Spec 9, `bench_group_push`: "target 3 ms (one compare per row of 20,000)", or a per-row revision in the row
   model (a later step).
7. Spec 10.1, `ui_command_gate_effect`: "an offered version string does not open it" becomes "an offered value
   of a choice with entry that rule 4 does not list does not open it; `runner.dxvk_version` (rule 4) always
   asks".
8. Spec 6.2, System row: "(`env/<NAME>`, `runner.overrides/<NAME>`)" becomes "(`<row id>/<NAME>`:
   `system.env/<NAME>`, `runner.overrides/<NAME>`)".
9. Spec 10.1, `ui_properties_helper_hang`: the test-only `LCO_HELPER_CMD` (a fake helper command honoured only
   under `WritePolicy::Fixture`) does not exist in lco-core; the lutris row adds it, then the ui test can run.

### For the final round

* The hidden-games flow on the user's monitor with a pad: main menu, Hidden games (n), Unhide from the menu,
  the toast, the menu closed; the hint bar reads Unhide on that page.
* The Organize page with a custom field of each kind, on the base theme.
* A Properties save, then a Lutris change to the same yml, then Play: the window asks to save again.
* The System page of a real game with env variables: Y on an inherited one, Override here, edit, Save; then Lutris
  shows the variable in the game's Configure window.
* Restore previous on a real game with a few saves: the list, "Original", the window, the file back.

### Open items

* spec-2: `properties_edit` is not marked `overwritten` (contract note 3).
* spec-4: X Reset and Y Actions on Properties rows (contract note 1).
* spec-10: `bench_group_push` (decision for the lead).
* 39 ids without a test (above); no unit test runs the threaded `Worker`.
* Install: not installed here (this task may not touch `~/.local/bin/lutris-console`). The user asked that the
  console be updated every time a step is done; the integrator or the install step should do that.

## Verification 2 (label p4-ui-fix2, 2026-11-26)

Every finding of the second verification of the ui row, fixed on `phase4-ui` from 1bb5b13 on; `phase4` (82344e6)
had not moved (`git merge-base --is-ancestor phase4 HEAD`), so it was not merged again. Each fix has a test that
was shown to fail before the fix: a mutant that puts the old behaviour back, run with
`sandbox/lco-p4/p4-ui-fix2/mut.py` (`cargo test --bin lutris-console -- <tests>`; logs and the mutant texts in
`sandbox/lco-p4/p4-ui-fix2/mut/`). 56 mutants, all killed; two survived at first (`s2c`, `s2h`) and showed weak
tests, which were made stronger and then killed them (`s2c` also found the duplicate Categories page row below).

| id | outcome | what changed | test |
|---|---|---|---|
| spec-1, defects-5 | fixed (fec97f7) | The Properties log (4.4 step 9, D55): a save, Save again and a restore each add a masked `properties_edit` row; the save's newest `ok` row becomes `overwritten` when the watch finds Lutris's rewrite. The journal reconcile (step 6, D56) runs once, after the first scan accepted a real library (D70): an interrupted save gets the notice "A save of <game> was interrupted. The backup is kept.", each decided save its row, and a save still running keeps that game's form read-only until the page opens again and the journal has decided it. A helper that timed out after `committing` says the save is still finishing and keeps the form read-only. The installed helper's journal starts no process under a policy that writes nothing. lco-state got the calls (outside the row, below). | `ui_properties_journal_reconcile`, `ui_properties_timeout_after_committing`, `ui_properties_edit_rows_overwritten_and_restored`, `ui_properties_log_masks_secrets` (rewritten), `real_helper_journal_follows_the_write_policy`, `state_properties_edit_log` (lco-state) |
| spec-2 | fixed (eeacf23) | A tag, status, field or category delete window counts (on a worker) the saved filters, playlists and badges whose rule names the item: "1 saved filter and 2 playlists use it. They will match nothing." (nothing when none). A playlist whose rule has a `missing` node is "Needs attention" on its Categories page row and its tab. An empty playlist or filtered list with a `play.*` leaf has the Steam note in `Library.empty-note` ("1 Steam game has no playtime yet and is not counted"). Found on the way: a pinned playlist was listed twice on the Categories page (once among the built-ins); now once. | `ui_delete_window_counts_users`, `ui_delete_window_counts_category_users`, `ui_delete_users_line`, `ui_playlist_missing_marked`, `ui_playlist_empty_steam_note` |
| spec-3, defects-6 | partly fixed | Six of the 39 ids got their test here: `app_migration_failure_state_off`, `ui_delete_window_counts_users`, `ui_delete_confirm_theme_cannot_skip` (tag, status, preset, playlist and category against a hostile theme, pad, keyboard and pointer; not "Restore previous", which needs the Properties helper rig), `ui_playlist_empty_steam_note`, `ui_playlist_missing_marked`, `ui_stale_snapshot_dropped_after_write`. 33 still have none (listed below). The golden pending marks and `bench_group_push` are answered with evidence below. | the ids themselves |
| spec-4, defects-8 | fixed (8474988), with a deviation | The save watch's stat and hash run on a worker, started by the 2 s library timer of `main.rs` (not on the UI thread, not in `Hub::tick`); a result older than a later save or restore is dropped (`watch_gen`). The launch is not held: the overwritten prompt waits while the game launches or runs, and Save again and Restore previous refuse while it runs (D42), so Lutris's own rewrite at launch is what the prompt shows after the game ends (deviation V2-1). | `ui_watch_reads_files_off_the_ui_thread`, `ui_overwritten_and_restore_wait_for_the_game` |
| spec-5 | fixed (59ed035) | A failed migration (4.8): the host stays off with the 3.7 line, the query engine leaves the old file, the Categories and Organize pages show the line "Your data file could not be updated; it was not changed", and every organizing write is refused with it. | `app_migration_failure_state_off` |
| spec-6 | fixed (f6b5107) | An overwrite that touched only secrets opens the app's window with the title "Your change was overwritten" and no Save again button (a window that only tells: no action, A or B closes); `host.slint` hides the action button when its label is empty. | `ui_overwritten_resave_never_writes_mask` (updated) |
| spec-7 | fixed (c577f00) | The setting `lutris_python` (4.4, config.toml, default empty: the system Python) names the interpreter of the Properties helper. | `the_lutris_python_setting_reaches_the_helper` |
| spec-8 | fixed (c577f00) | The mass-reuse notice is the 4.7 (d) text: "Lutris data changed a lot (N games). Nothing was deleted. If you restored a backup, tags and notes of the games that changed come back when the original data returns; \"lutris-console cats restore\" puts categories back." | `mass_reuse_shows_the_4_7_d_notice` |
| spec-9, defects-10 | fixed (9a75f8b) | `ui_fake_writes_nothing` builds the world through main's own `start_world` (the `--fake` choice, now a function) with a marked fixture the resolver would find, and opens state.db the way `app::build` does (`memory_state: paths.is_none()`): a `--fake` that read the fixture changes its pga.db and state.db and fails the byte check (mutant `s9a`). `ui_hints_zones_every_route` presses every drawn glyph on the base look in nine more zones (library `grid` and `top`, Home `shelf`, the game page, a playlist's `grid`, `filter-sections`, `filter-oneof`, `presets`, `manage-list`) and fails on a drawn hint whose key changes nothing (mutant `s9b`: a Y hint in the Filter pane). | `ui_fake_writes_nothing`, `ui_hints_zones_every_route` |
| spec-10 | recorded | The edit of `themes/lco/widgets-organize.slint` in 14420d4 (verification 1) is now listed under "Files outside the ui row" below. | none |
| defects-1 | fixed (f6b5107) | An overwritten prompt found while another window is open waits (one per game, merged) and opens when that window closes, instead of being lost. | `overwritten_prompt_waits_for_another_window` |
| defects-2 | fixed (ab049fb) | OK with an empty value on a set secret variable is refused with "Type the new value. To delete the variable, use Remove in its menu (Y)"; the window text of env pairs lists them as `NAME=value ; ...` with "(not set)" for a removed one. | `ui_secret_pair_empty_ok_keeps_the_secret` |
| defects-3 | fixed (5eedeca) | A rebuilt form (Undo, a reload) carries a dirty choice or tag row by choice id, not by index. | `undo_while_tags_dirty_keeps_the_picked_tag`, `carry_from_maps_choices_by_id` |
| defects-4 | fixed (cc1c561) | A library snapshot or a category registry read that started before a confirmed write is dropped and read again (`write_gen`). | `ui_stale_snapshot_dropped_after_write` |
| defects-7 | fixed (d882559, 9f49ec3) | A game with unknown Lutris facts (D64) counts in "Hidden games (n)" and the Settings link like the Hidden view does; its menu and toggles read the facts (Hide and Unhide greyed while unknown). | `a_stale_game_counts_and_menus_like_the_hidden_view`, `ui_stale_game_rows` (updated) |
| defects-9 | not fixed (deviation V2-2) | The Restore previous window does not show the top-level key diff (4.4, D34). The helper computes that diff only after a restore (`RestoreReply.changes`); the ui may not read and parse the two yml files itself (no YAML parser in the workspace, and the diff rule belongs to the helper). Contract note V2-3 asks the lutris row for a dry run. | none |

Ids that still have no test (33): `ui_badge_unknown_pill`, `ui_empty_states`, `ui_ext_action_inflight_guard`,
`ui_ext_event_log_capped`, `ui_ext_event_no_refresh_when_invisible`, `ui_filter_panes_lb_rb`,
`ui_focus_after_preset_apply`, `ui_focus_after_preset_delete`, `ui_focus_after_remove_from_category`,
`ui_focus_after_rule_delete`, `ui_focus_save_row_disabled`, `ui_grid_a_on_empty_does_nothing`,
`ui_group_modes_prefixed`, `ui_model_diff`, `ui_name_rules_presets_playlists_fields`,
`ui_preset_cleared_toast_orbit_lbrb`, `ui_properties_helper_hang` (needs the test-only `LCO_HELPER_CMD`, contract
note 9 of verification 1), `ui_row_controls_follow_state`, `ui_row_menu_right_click`, `ui_rules_damaged_replace`,
`ui_rules_node_warning`, `ui_rules_value_shapes`, `ui_scan_state_none_user_told`, `ui_selection_uses_cached_gate`,
`ui_snapshot_scenarios_phase4`, `ui_undo_menu_focus_rules`, `ui_ways_in_pointer`, and the six `ui_worker_*` ids
(`double_play_during_gate`, `enable_then_disable`, `late_result_after_route_change`, `quit_during_gate`,
`remove_during_enable`, `veto_hostile_text`). Counted as in verification 1: the 39 of that list with no
`fn <id>` under `crates/` at 8fc2496.

The golden pending marks (spec-3): unchanged from verification 1, spec-11 and contract note 5. The confirm states
(`golden:confirm-delete-category` and the `golden_negative_control_*` names, `pending ui-confirm`) need the dev
tool `lco-theme` to render the whole `ConfirmView` (rows and the cancel label), which is the themekit row's file,
and baselines blessed by an agent whose task says so; this task says neither. `bench_group_push` (spec-3): still
about 2.7 ms against 2 ms; the cost is the 13 string compares of each of 20,000 rows (Slint compares `Image` by
pointer), so under 2 ms needs a per-row revision in the row model, a contract change; the lead's decision
(verification 1, contract note 6).

### Decisions

* V2-1. The launch is not held while the watch checks the yml (spec-4, defects-8): the check is a worker job
  and Play does not wait for it. Instead the overwritten prompt waits while the game launches or runs, and Save
  again and Restore previous refuse while it runs (D42), so the prompt never races Lutris's own write at launch.
* V2-2. Restore previous keeps its window without the key diff (defects-9); see contract note V2-3.
* V2-3. A window that only tells (the secrets-only overwrite) has an empty action label; `host.slint` hides the
  action button then, and A or B closes the window as Cancel.
* V2-4. `properties_edit` rows hold the masked changes again (`mask_changes`), so a row never holds a secret even
  if a helper reply did.
* V2-5. The delete windows count the rules that name the item on a worker and open when the count is back; when
  the count fails or the worker cannot start, the window opens without the sentence.
* V2-6. The hint test presses the keys where they apply (a facet with a value, a preset row, a tag row). Three
  rows draw a hint whose key does nothing on their first row: X Clear on a facet with nothing set, X Rename and
  Y Delete on "Save as new preset", X Rename on "New tag". The table draws these hints for the whole zone, and
  Rust does not know which row has focus (the same gap as verification 1, contract note 1); open item.

### Files outside the ui row

* `crates/lco-state/src/store.rs` (`PropertiesEdit`, `add_properties_edit`, `mark_properties_edit_overwritten`,
  `properties_edits`) and its test `state_properties_edit_log` in `crates/lco-state/tests/stores.rs` (fec97f7):
  the data row should take them over (they answer verification 1's contract note 3).
* `crates/lco-themes/ui/host.slint`: the action button of the app's window is hidden when its label is empty
  (f6b5107).
* `crates/lco-core/src/config.rs`: `lutris_python` (c577f00); `README.md` (the config line, and "Every key
  except `lutris_bin`, `lutris_python` and `library_sort`") and `docs/api.md` (the Config line), edited as the
  lead (a review fixer acts as the lead for contract files).
* `tests/lint/write_sites.allow`: the `journal` call of `hub_properties.rs` (fec97f7; the e2e-gate row's file).
* `themes/lco/widgets-organize.slint` (14420d4, verification 1, spec-10 here): `PropsList.act()` opens the form's
  picker for a choice row on the Organize page (`root.organize`), and its doc comment says so; with it
  `docs/themes/api-reference.md` was regenerated. The theme-base row should take it over.

### Contract notes (exact text for the lead's files)

V2-1. Spec 4.4 (Properties, the watch): "The save watch's stat and hash run on a worker started by the 2 s library
timer; a result older than a later save is dropped. Play is not held: the overwritten prompt waits while the game
launches or runs, and Save again and Restore previous are refused while it runs (D42)."

V2-2. Spec 4.2 (lco-state, the log): "`add_properties_edit(PropertiesEdit)`, `mark_properties_edit_overwritten(
game_key, edit_ts) -> bool` (the newest `ok` row of that save) and `properties_edits(game_key)`; the rows hold
masked changes only."

V2-3. Spec 4.4 `restore` steps (lutris row): "`restore` takes `dry_run: true`: it checks the backup as in steps 0
to 2, writes nothing and answers `{changes}` (the top-level key diff, masked), which the app's window of Restore
previous shows." Until then the window has no diff.

V2-4. Spec 6.0 rule 2 (hints): "X on `filter-sections` reads Clear only while the focused facet has a value; X and
Y on `presets` only on a preset row; X on `manage-list` only on an item row. Rust learns the focused row from the
theme (`Nav.focus-kind`, in-out, 1.2: `facet-set`, `facet`, `preset`, `add`, `item`)." Until then these hints
show on every row of their zone.

### For the final round

* The 2 s timer wiring of the watch in `main.rs` (`c.watch_tick()` with `try_borrow_mut`) is not unit-tested;
  check on a real game: save in Properties, let Lutris rewrite the yml (Configure, OK), wait 2 s, the window asks.
* The journal notice after a real interrupted save (kill the helper during a save, start again).
* A delete window on real data with a tag that a playlist and a saved filter use; then the playlist row reads
  "Needs attention".
* Restore previous on a real game: the window has no diff yet (V2-3).

### The user's hidden-games flow (hidden run)

`sandbox/lco-p4/p4-ui-fix2/realcheck/run.sh` (the script of verification 1) on the synthetic fixture at 8fc2496
(nested KWin, `--clean-exit`, rc 0, every step PASS): Menu on a game, Hide game; the toast "Alpha Strike hidden.
Find it in Main menu > Hidden games" with Undo and the menu closed; Main menu with "Categories" and "Hidden games
(2)"; the Hidden games page (hint bar: Open, Back, Unhide, Sort: Name, Main menu); Unhide from the menu twice
("Alpha Strike is back in your library", then "Delta Quarry ..."; the menu closed each time); the page stays on
"No hidden games. Press B to go back." with Undo on Menu; Undo hides the game again; B goes back. The six
screenshots in `realcheck/fx/shots/` were looked at.

### Suite

`make JOBS=3 check-partial MERGE=ui` at d72e59b (`sandbox/lco-p4/p4-ui-fix2/gate/check-partial-v2.log`, the step
logs in `target/gate/`); `phase4` was still 82344e6, so nothing was merged.

| Step | Result |
|---|---|
| check (849 s), lint-partial (17 scripts), helper-test, e2e, e2e-startup, e2e-library, e2e-themes, e2e-ext, e2e-focus, theme-check, install-test, core-readback, core-integration | green |
| golden, golden-api, golden-real | red: the same 41, 14 and 6 names with the same pixel counts as verification 1 (its "Goldens that change"; the `FAIL` lines of the two runs are identical); the seven `golden:real:*` states of the ui row and their controls PASS |
| merge-ids | red: 536 ok, 3 failed, 33 matched no test (verification 1: 527, 3, 42). The 3: `bench_group_push`, `golden:confirm-delete-category` and `golden_negative_control_*` (`pending ui-confirm`), as before. The 33 are the list above. |

After the gate: `cargo test -p lco-ui --features e2e -j 3 -- --test-threads=3` 893 passed, 3 ignored, and the
hidden app tests 7 passed (`gate/e2e-cargo-v2.log`); clippy `--all-targets --features e2e` clean; `cargo fmt`;
`lint_docs_phase4` PASS.

### Open items

* defects-9: the Restore previous window has no key diff (contract note V2-3).
* spec-3: 33 ids without a test (above); the golden pending marks and `bench_group_push` (lead).
* V2-6: hints drawn on a row where their key does nothing (contract note V2-4).
* Still from verification 1: X Reset and Y Actions on Properties rows (its contract note 1).
* Install: not installed here (this task may not touch `~/.local/bin/lutris-console`).

## Verification 3 (label p4-ui-fix3, 2026-11-26)

Every finding of the third verification of the ui row, fixed on `phase4-ui` from 63405d9 on; `phase4` had not
moved (`git merge-base --is-ancestor phase4 HEAD`), so it was not merged again. Each fix has a test that was
shown to fail before the fix: a mutant that puts the old behaviour back, run with
`sandbox/lco-p4/p4-ui-fix3/mut.py` or by hand (logs and the mutant texts in `sandbox/lco-p4/p4-ui-fix3/mut/`).
38 mutants, all killed; one (`v2`) survived at first and showed a weak test, which was made stronger and then
killed it. The first gate run (below) found two faults of this round (e2e-ext, `lint_state_open_callers`), fixed in
e3139b8.

| id | outcome | what changed | test |
|---|---|---|---|
| spec-1 | fixed (6b45a3f) | A selection step no longer takes the state.db mutex on the UI thread (spec 9, r24-HX-9): the extension gate checks run inside the dwell job on a worker, and the metadata the step shows comes from the host's cache only (`ExtBg::MetaCached`, kept only when nothing newer is there). | `ui_selection_uses_cached_gate` (mutants `s1a`, `s1b`, `s1c`) |
| spec-2 (r24-HX-8) | fixed (34783e9, e3139b8) | The hub's event log is a ring (`EventLog`: at 500 lines the oldest go, 400 stay). A host event that changes nothing on screen (the progress of a job, a library invalidation) drives no refresh and reads nothing (`ext_host_event` answers whether the page must refresh; `apply_bg` honours it). A changed, crashed or unconfigured extension still refreshes on any page and the list is read again off the UI thread: which extensions run decides menus, fields and panels everywhere. (34783e9 refreshed those only on the Extensions screen; e2e-ext caught it: an extension installed while the app runs was not listed. e3139b8 puts it back and the test now checks both halves.) | `ui_ext_event_log_capped` (`s2a`), `ui_ext_event_no_refresh_when_invisible` (`s2c`, `v1`, `v2`, `v3`) |
| spec-2 (r24-HX-12) | fixed (34783e9) | A second press of an extension action that is still running does nothing (the event `ext action <id> still running`); the running set is cleared by the result and by a worker that could not start. | `ui_ext_action_inflight_guard` (`s2b`) |
| spec-2 (r12-TM-11) | fixed (34783e9) | `--snapshot` has the phase 4 scenarios `categories`, `filter`, `add-to-category` and `picker`. Each builds a scratch pga.db and state.db of its own in a temporary folder (with its own app lock; never the user's data), seeds two categories and two tags, drives the keys and fails when the page lacks their rows. | `ui_snapshot_scenarios_phase4` (unit: `s2sa`; the app test runs the four hidden `--snapshot` runs: `s2sb`, `s2sc`); the scratch state.db is opened through `app::open_state`, the start-up path (e3139b8, `lint_state_open_callers`) |
| spec-3, defects-1 | partly fixed | 16 of the 33 ids now have their test (the rows above and below, `ui_ways_in_pointer`, the six `ui_worker_*`, `ui_scan_state_none_user_told`, `ui_rules_damaged_replace`, `ui_rules_node_warning`, `ui_name_rules_presets_playlists_fields`). Five of them found real faults, fixed here: an enable and a disable pressed together could end in the wrong state (the Extensions screen's jobs now run in order on one queue, `lco-ext-jobs`); a launch answered while the console quits started the game (now dropped); a failed identity scan said nothing (now the toast "Your saved data could not be matched to these games. Tags, notes and changes made now may not be kept", once per run); a damaged stored rule opened with no error, could not be saved or was overwritten without the window (now 5.6: empty root, `Rules.error`, `can-save`, "Replace the damaged rule?"); the live name checks of presets, playlists, tags, statuses and fields never caught a duplicate written with a capital letter (`check_name` compares folds, the hub passed the names as written; now folds, 4f095cc). 17 ids still have none (listed below). `bench_group_push` and the `ui-confirm` golden marks are the lead's (unchanged, verification 2). | `ui_ways_in_pointer` (`wa`, `wb`), `ui_worker_quit_during_gate` (`wk1`), `ui_worker_enable_then_disable` (`wk2`), `ui_worker_double_play_during_gate` (`wk3`), `ui_worker_veto_hostile_text` (`wk4`), `ui_worker_late_result_after_route_change` (`wk5`), `ui_worker_remove_during_enable` (`wk6`), `ui_scan_state_none_user_told` (`sn`), `ui_rules_damaged_replace` (`damaged-nask`, `damaged-nscan`, `damaged-nclear`), `ui_rules_node_warning` (`warning-nwarn`, `warning-nerr`, `warning-block`), `ui_name_rules_presets_playlists_fields` (`n1`, `n2`, `n3`: the names as written again, one check each) |
| spec-4 | fixed (a15b993), one row not reached | `ui_hints_zones` itself now runs the Hidden page and every route and presses every drawn glyph of 20 of the 21 rows of the zone table on base: added `top` on Home, the empty search page, a group header, a facet's stepper and values, Properties rows and its page strip, the Tags picker and the rule tree. `osk-suggestions` is not reached: base draws no suggestion row in a hidden run with the synthetic fixture. Y Search on a facet that cannot be searched is the known V2-6. | `ui_hints_zones` (`s4a`: a header's A that does nothing) |
| defects-2 | fixed (ffdc3dc) | A save that timed out after `committing` in a run where the journal may not be asked (`props_log_allowed` false) no longer stays read-only for good: the next page open unlocks the form with the "still finishing" notice. | `ui_properties_finishing_unlocks_without_journal` (`d2a`) |
| defects-3 | fixed (ffdc3dc) | An idle tick of the save watch (no saved keys to check) drives no refresh (`bg_quiet`). | `ui_watch_idle_tick_no_refresh` (`d3a`, `d3b`) |
| defects-4 | fixed (ffdc3dc) | "Show on tab strip" (`toggle_pin`) bumps `write_gen` (an older scan cannot put the old pin back), is refused after the demo store adopted the real library like every other write, and says the STATE_OFF line when state.db is off. | `ui_pin_toggle_not_reverted_by_an_older_scan` (`d4a`), `ui_pin_toggle_refused_like_other_writes` (`d4b`, `d4c`) |
| defects-5 | fixed (8cc6436) | `app_migration_failure_state_off` (tests/app.rs) starts the real app (hidden, nested KWin) on a version 4 state.db that fails to migrate: the library shows, the log has `state off:`, the toast is the 3.7 line "Your data file could not be updated; it was not changed", the file stays byte-identical at version 4, and a second start with the cause removed migrates it to 5; the in-process test that keeps the page checks is renamed `migration_failure_state_off_in_process`. | `app_migration_failure_state_off` (`d5a`) |

Ids that still have no test (17): `ui_badge_unknown_pill`, `ui_empty_states`, `ui_filter_panes_lb_rb`,
`ui_focus_after_preset_apply`, `ui_focus_after_preset_delete`, `ui_focus_after_remove_from_category`,
`ui_focus_after_rule_delete`, `ui_focus_save_row_disabled`, `ui_grid_a_on_empty_does_nothing`,
`ui_group_modes_prefixed`, `ui_model_diff`, `ui_preset_cleared_toast_orbit_lbrb`, `ui_properties_helper_hang` (needs the test-only `LCO_HELPER_CMD`, contract
note 9 of verification 1), `ui_row_controls_follow_state`, `ui_row_menu_right_click`, `ui_rules_value_shapes`,
`ui_undo_menu_focus_rules`. Found while looking at them: base's `Grid` (themes/base/components/grid.slint) calls
`activated(cur)` on Return also when the list is empty, so `ui_grid_a_on_empty_does_nothing` would fail on base
today unless the hub drops `Nav.go("game", "")`; not checked here.

### Decisions

* V3-1. The selection step reads extension metadata from the host's cache only; a fresh read happens on the
  dwell worker and patches the page when it is still the selected game (spec-1).
* V3-2. Jobs of the Extensions screen that change state (enable, disable, remove, consent) run in the order the
  user asked them, on one queue thread; reads (lists, pages) stay on the worker pool. When the queue thread cannot
  start, the job runs on the pool as before.
* V3-3. After `flush` (the console quits) a launch is dropped with the event `launch dropped: quitting <key>`.
* V3-4. The phase 4 `--snapshot` scenarios work on scratch copies in a temporary folder with their own app lock;
  the scratch state.db is opened by the start-up path's `app::open_state` (spec 4.6); `tests/lint/ui_no_db.allow`
  lists the function that writes the scratch pga.db (`snapshot.rs`, `phase4_world`), and rusqlite moved from the ui
  crate's dev-dependencies to its dependencies for it.
* V3-5. A damaged stored rule is recognised on the UI thread by `lco_rules::compile` with a registry without custom
  or extension fields (the damage depends on the text alone; no database is read). The editor opens clean (not
  dirty), so leaving it without a change asks nothing; `RulesOut.damaged` (the engine's flag for the editor's
  rule, which could never be set) is gone.
* V3-6. The failed-scan toast is said once per run and only while no scan was ever accepted.
* V3-7. A changed, crashed or unconfigured extension refreshes on any page (the list read stays a worker job);
  only events that change nothing on screen (progress, a library invalidation) skip the refresh. This narrows
  what 34783e9 did, after e2e-ext showed the list is needed off the Extensions screen.
* V3-8. A duplicate preset name says lco-state's text for the kind, "A filter with that name exists" (a preset is
  a saved filter to the user; `NameKind::Preset`); the test asserts that text. Contract note V3-4.

### Files outside the ui row

* `tests/lint/ui_no_db.allow`: the `phase4_world` line of `snapshot.rs` (34783e9; the lint row's file).
* `crates/lco-ui/Cargo.toml`: rusqlite is a normal dependency (34783e9).

### Contract notes (exact text for the lead's files)

V3-1. Spec 5.6 (Rule damaged), after "Save asks the app's confirmation": "Opening a damaged rule changes nothing:
the editor is not dirty until an edit, and only an accepted window replaces the stored text."

V3-2. Spec 7 (Extensions screen): "Enable, disable, remove and consent run in the order pressed, on one worker
queue; a later press waits for the earlier one."

V3-3. Spec 9 (threads): "A launch whose question is answered after the console began to quit is dropped."

V3-4. Spec 6.3, the name table (the row "duplicate by fold"): "A category with that name exists (the kind's word:
tag, status, field, option, playlist; a preset is a saved filter: \"A filter with that name exists\")."

### For the final round

* Enable and disable an extension quickly on the real Extensions screen: the last press wins.
* A real state.db whose games cannot be matched (a pga.db from another machine): the failed-scan toast shows once.
* A playlist whose stored rule was edited by hand into something that is not a group: the editor shows the
  damaged line and Save asks "Replace the damaged rule?".
* `lutris-console --snapshot categories` (and `filter`, `add-to-category`, `picker`) on the real machine: the
  pictures have the seeded rows; they have no golden baselines yet.
* Type the name of an existing tag, preset or playlist with other capitals ("CO-OP"): the entry says it exists
  before OK.
* Install an extension into the folder while the console shows the library: it is listed within the folder
  watch's 10 s without opening the Extensions screen.

### The user's hidden-games flow (hidden run)

`sandbox/lco-p4/p4-ui-fix3/realcheck/run.sh` (the script of verification 1) on the synthetic fixture at 4f095cc
(nested KWin, `--clean-exit`, rc 0, every step PASS): Menu on a game (Play, Add to favourites, Add to category...,
Tags..., Status, Hide game, Properties, Details), Hide game; the toast "Alpha Strike hidden. Find it in Main menu >
Hidden games" with Undo and the menu closed; Main menu with "Categories" and "Hidden games (2)"; the Hidden games
page (hint bar: Open, Back, Unhide, Sort: Name, Main menu); Unhide from the menu twice ("Alpha Strike is back in
your library", then "Delta Quarry ..."; the menu closed each time); the page stays on "No hidden games. Press B to
go back." with Undo on Menu; Undo hides the game again; B goes back. The six screenshots in `realcheck/fx/shots/`
were looked at.

### Suite

Run 1: `make JOBS=3 check-partial MERGE=ui` at 8660800 (`sandbox/lco-p4/p4-ui-fix3/gate/check-partial-v3.log`, the
step logs in `target/gate/`); `phase4` was in HEAD, so nothing was merged.

| Step | Result |
|---|---|
| check (864 s), helper-test, e2e, e2e-startup, e2e-library, e2e-themes, e2e-focus, theme-check, install-test, core-readback, core-integration | green |
| lint-partial | red: `lint_state_open_callers`, the scratch state.db of the snapshot scenarios opened in `snapshot.rs` (this round's fault; fixed in e3139b8) |
| e2e-ext | red: an extension installed while the app runs was not listed (this round's fault, 34783e9; fixed in e3139b8); the second run's "Howdy," failed only because the first run stopped before the greeting was typed |
| golden, golden-api, golden-real | red: the same 41, 14 and 6 `FAIL` lines with the same pixel counts as verification 2 (the phase 3 hint bar and the other "Goldens that change" of verification 1; not re-blessed, this task does not say so) |
| merge-ids | red: 550 ok, 4 failed, 18 matched no test. The 4: `lint_state_open_callers` (above) and the known `bench_group_push`, `golden:confirm-delete-category`, `golden_negative_control_*` (`pending ui-confirm`) |

Run 2, after e3139b8 and 4f095cc: `KEEP_GOING=1 LCO_GATE_MERGE=ui LCO_GATE_STEPS='check lint-partial helper-test e2e
e2e-startup e2e-library e2e-themes e2e-ext e2e-focus golden-real merge-ids' tests/check-all.sh 3` at 4f095cc
(`gate/check-partial-v3b.log`): lint-partial, helper-test and the seven e2e steps green (e2e-ext: "EXTENSIONS E2E
PASS", "HOSTILE EXTENSION E2E PASS"); golden-real the same 6 lines; merge-ids 547 ok, 8 failed, 17 matched no test
(the 17 of the list above): the 3 known, and 5 `core_cat_*`/`it_cat_lutris_readback` ids whose step
(core-readback) this partial run left out (green in run 1). check red once:
`ext_asks_wait_for_the_first_identity_and_read_the_cache_under_its_key` read the selection's cached field right
after the scan applied, and the field now lands from a worker (spec-1); the test waits for it (c7a8b70; it fails
when the field never shows, mutant `mf`, and passed 30 runs in a row).

Run 3: the check step alone at c7a8b70 (`gate/check-v3c.log`): green (855 s). Then `cargo test -p lco-ui --features
e2e -j 3 -- --test-threads=3`: 912 passed, 3 ignored, and the hidden app tests 9 passed (`gate/e2e-cargo-v3.log`);
clippy `--all-targets --features e2e` clean; `cargo fmt`.

### Open items

* spec-3: 17 ids without a test (above); the golden pending marks and `bench_group_push` (lead).
* spec-4: the `osk-suggestions` row of the zone table is not reached by `ui_hints_zones`.
* Still on the UI thread, found while fixing spec-1 and not changed here: `game_ref` reads the game's Lutris yml
  (`game_config_paths`), and Play asks `has_launch_gate`, which checks each `game.starting` extension's gate.
* `--snapshot` phase 4 scenarios: no golden baselines yet (the golden harness does not run them).
* base's `Grid` calls `activated` on an empty list (above); not checked against the hub.
* From verification 2: defects-9 (no key diff in Restore previous, contract note V2-3) and V2-6 (hints on rows
  where their key does nothing, contract note V2-4); from verification 1: X Reset and Y Actions on Properties rows.
* Install: not installed here (this task may not touch `~/.local/bin/lutris-console`).
