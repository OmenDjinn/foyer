> Historical: describes the old Hub host and themes deleted 2026-12-19; copy in ~/Documents/Foyer-shelved-themes-reference

# Phase 4 e2e row: build record

Branch `phase4-e2e`, worktree `.worktrees/p4-e2e`, cut from `phase4` at 9eb3b4a (the ui integration, merge 9). Row
"e2e" of spec 12.1 (M3). The spec ([../phase4-spec.md](../phase4-spec.md), revision 4) is the source of truth; this
file records what the row built, its tests, decisions and what is left. Plain words; what was not verified is said.

## Step 1 (label p4-e2e-s1, 2026-11-26)

The end-to-end scripts of spec 10.2 for the user's hidden-games report, the context menu, the confirmation window,
categories and Lutris writes on the fixture, Properties and the locked database. One script per id in
`tests/e2e/phase4/<id>.sh`, run by `tests/e2e/phase4.sh` (`make e2e-phase4`), each sourcing the gate's
`tests/e2e/lib.sh`; the last line of each is `PASS <id>`. Every script runs the real app hidden (nested
`kwin_wayland --virtual`, private bus, fixture HOME, through `run_script`, which calls `run-hidden.sh --clean-exit`),
waits on conditions only (`lint_e2e_no_sleep` passes) and was shown to fail against a mutant of the code it covers
(table "Failure proofs" below). No golden picture was touched.

### What was built, by spec section

| Spec | What | Files |
|---|---|---|
| 6.6, 15.1 item A (the user's report of 2026-11-23) | `e2e_hidden_view_unhide`, `e2e_hidden_last_unhide`: hide from the game menu, the toast that says where it went, Main menu > "Hidden games (n)" (count 0, 1, 0; greyed hint at 0), Unhide closes the menu, the empty Hidden view stays with its text, Undo from the empty view's menu, B back to the Library; pga.db `.hidden` rows read back between runs | `tests/e2e/phase4/e2e_hidden_*.sh` |
| 6.6 "Ways in", 10.5 item 2 | `e2e_ways_in_pad` (pad events only), `e2e_ways_in_keyboard` (keyboard keys through the test seam), `e2e_ways_in_pointer` (pointer only: bottom-bar "Main menu", the menu row, a right-click on the hidden tile, "Unhide game", Categories and its built-in "Hidden games" row) | `e2e_ways_in_*.sh` |
| 6.6 "A toast action" | `e2e_toast_undo_click`: a click on the toast's Undo brings the hidden game back; a control run that stops before the click keeps the `.hidden` row | `e2e_toast_undo_click.sh` |
| 6.1, 6.5 "Pointer", D43 | `e2e_pointer_right_click_menu`: the focus on tile 2, a right-click on tile 5 opens the menu of tile 5 and Hide acts on it | `e2e_pointer_right_click_menu.sh` |
| 6.1, 4.4 "Host input sources", D67 | `e2e_context_menu_pad_events` (pad Start as the reader sends it, rows in the 6.1 order, B keeps the focus, Hide acts on that game), `e2e_context_menu_keyboard` (the Menu key, F10 and F10 again in process through `crate::testkit::key`; then F10 on the tab strip, E-15) | `e2e_context_menu_*.sh` |
| 4.4 rules (a) to (c), 10.2 "The shipped value is tested apart", D67 | `e2e_confirm_guard_real` (`guard real`: an A at once does not answer, `wait confirm-armed`, Cancel, then Right, armed, A deletes), `e2e_confirm_real_keyboard` (libei on the nested KWin's EIS keyboard: F10 on a game, Shift+F10 and F10 on the tab strip, a held Return on Delete whose repeats do not answer the open window, Right and a non-repeat Return delete) | `e2e_confirm_*.sh`, `lib/realkbd.sh`, `tests/e2e/focus-client/eiinj.c` (3 commands added, E-10) |
| 4.3, 6.3, 6.4 | `e2e_category_create_add` (New category, the tab at once, the picker adds a game, restart, sqlite readback of pga.db and of the state.db registry row: console origin, pinned, linked), `e2e_category_manage` (rename by X and the entry, Remove from category with its Undo row, delete with Cancel focused, delete with Undo, delete for good; pga.db and its `pga-snap.*` snapshot) | `e2e_category_*.sh` |
| 4.3, 4.5, 12.2 "Lutris prunes empty categories" | `e2e_empty_category_pending` (Lutris's own `remove_category_from_game` empties Bench, Lutris's `remove_unused_categories` prunes it: the pga.db row is gone, the registry row is pending with `lutris_id` NULL and pinned, the tab and its empty text stay), `e2e_lutris_prune_simulation` (the prune runs while the app is open; the reload keeps the tab; adding a game links the registry row to the new pga.db id) | `e2e_empty_category_pending.sh`, `e2e_lutris_prune_simulation.sh`, `lib/lutris_op.py` |
| 4.5, 4.9 | `e2e_no_lutris_config_dir`: a category created, a flag write, a game added, a Properties save through the helper in one run; no Lutris config folder anywhere in the fixture, every file of Lutris's data, cache and HOME byte-identical except pga.db and the game's YAML (and the console's first-write pga.db backup, E-9) | `e2e_no_lutris_config_dir.sh` |
| 6.2, 4.4, r12-HW-11, r10-WS-9 | `e2e_properties_launch_options`: 180 characters typed on the symbols page, LB three times, X; `TextEntry.cursor` 180, 177, 178 as the theme reads it (E-6); an env variable from the System page; Save through the app's window (both rows listed); Play in the same run: the marker's argv ends with `shlex.split` of the value token by token (incl. `-noXvid`) and its env has `LCO_PROP_TEST=hello`; Stop; YAML readback. `e2e_properties_launch_options_control`: the same with Cancel at the window and Discard at the leave guard: no YAML write, no typed token in argv, no variable in env | `e2e_properties_launch_options*.sh`, `lib/props.sh` |
| 6.2, 4.4 step 4 | `e2e_properties_conflict`: the YAML is changed outside while Properties is open; Save is refused with "This game's settings changed in Lutris. Reloaded.", the typed row stays dirty, a second Save writes it and keeps the outside change | `e2e_properties_conflict.sh` |
| 9 "Writes show when they confirm", D71 | `e2e_locked_db_hide` (lockdb.py holds pga.db: Hide shows "Saving..." then "Lutris database is busy, try again"; release; Hide again works; one `.hidden` row), `e2e_locked_db_keys_stay_live` (`--games 40`: Down x5 while the lock is held moves the focus to index 30 before the busy toast) | `e2e_locked_db_*.sh`, `lib/p4.sh` (`p4_lock_on_cue`, E-3) |
| 10.2 "Script commands" | two script commands in `crates/lco-ui/src/e2e.rs` (ui's file, minimal): `kbd KEYS` (E-1) and `expect entry-cursor N TEXT` (E-6) | `crates/lco-ui/src/e2e.rs` |

Shared helpers: `tests/e2e/phase4/lib/p4.sh` (`p4_fx_sql` changes a fixture database before a run, `p4_count`,
`p4_hidden_id`, `p4_install_helper` puts the Properties helper where `scripts/install.sh` does, `p4_lutris` runs
`lib/lutris_op.py` inside `tests/bench/isolate.sh`, `p4_lock_on_cue`), `lib/props.sh`, `lib/realkbd.sh`,
`lib/lutris_op.py` (Lutris's own category code on the fixture, behind the guard of
`tests/integration-core/identity_real_lutris.py`, never `init_lutris`, fails if the fixture's `config/lutris`
appears).

### Test ids and status

All 21 scripts (20 ids and the control `e2e_properties_launch_options_control`, itself a spec id) pass: each alone
during the work, then twice in `make e2e-phase4` and once in `merge-ids` (section "Suite"). Every id is the spec's
exact name (`lint_test_ids` finds each).

| Id | Status | Failure proof (mutant, where the run failed) |
|---|---|---|
| `e2e_hidden_view_unhide` | pass | R1: `wait toast Blue Harbor is back in your library` timed out |
| `e2e_hidden_last_unhide` | pass | R1: `wait toast Delta Quarry is back in your library` timed out |
| `e2e_ways_in_pad` | pass | R2: `expect results 1` (the Hidden view listed All) |
| `e2e_ways_in_keyboard` | pass | R2: `expect results 1` |
| `e2e_ways_in_pointer` | pass | R1: the Unhide click wrote nothing (toast timed out) |
| `e2e_toast_undo_click` | pass | R6: `wait results 8` timed out (Undo did nothing) |
| `e2e_pointer_right_click_menu` | pass | R8: `expect layer menu` after the right-click |
| `e2e_context_menu_pad_events` | pass | R9: the fifth row was not Hide (toast timed out) |
| `e2e_context_menu_keyboard` | pass | R3: F10 on the tab strip opened no menu |
| `e2e_confirm_guard_real` | pass | R5: the immediate A answered (`expect layer hostconfirm`) |
| `e2e_confirm_real_keyboard` | pass | R3: Shift+F10 on the tab strip opened no menu; R4: the held Return's repeat answered the window (`expect layer hostconfirm`) |
| `e2e_category_create_add` | pass | R10: `wait drawn Tab: Co-op Night` timed out |
| `e2e_category_manage` | pass | R11: A with the default focus deleted (`expect logcount 0 collection delete accepted`) |
| `e2e_empty_category_pending` | pass | R12: `wait drawn Tab: Bench` timed out |
| `e2e_lutris_prune_simulation` | pass | R12: `expect drawn Tab: Bench` after the live prune |
| `e2e_no_lutris_config_dir` | pass | R15: `data/lutris/lutris.conf` changed (manifest check) |
| `e2e_properties_launch_options` | pass | R13: `expect entry-cursor 177` (LB did not move the cursor); the marker half by its control |
| `e2e_properties_launch_options_control` | pass | R16: Cancel saved, no leave guard (`expect layer confirm`) |
| `e2e_properties_conflict` | pass | R14: the second Save was refused again (`wait log props saved` timed out) |
| `e2e_locked_db_hide` | pass | R7: `wait toast Saving...` timed out |
| `e2e_locked_db_keys_stay_live` | pass | R7: `wait toast Saving...` timed out |

`e2e_confirm_real_keyboard` is a spike id; `tests/lint/spike.ids` has `e2e_confirm_real_keyboard ok`, so it is
claimed.

### Failure proofs

Each mutant is one edit, built into the e2e binary (`cargo build -j 3 --features e2e`), the listed scripts run, the
edit reverted (`git checkout`), and a clean build at the end. The driver and every run's output are in the scratch
folder `~/Dev/sandbox/lco-p4/p4-e2e-s1/proofs/` (`mutants.py`, `run_mutants.py`, `results.jsonl`,
`<mutant>.<id>.out`). Every run listed failed (exit 1, no `PASS <id>` line).

| Mutant | Edit | Killed |
|---|---|---|
| R1 unhide-noop | `hub.rs` `game.unhide` no longer calls `set_flag` | hidden_view_unhide, hidden_last_unhide, ways_in_pointer |
| R2 hidden-view-lists-all | `hub.rs` `view_games_asc`: the `hidden` route lists the current tab | ways_in_pad, ways_in_keyboard |
| R3 normaliser-no-f10 | `hostkeys.rs` `normalise_menu`: F10 is not a menu key | context_menu_keyboard, confirm_real_keyboard |
| R4 confirm-takes-repeat | `confirm.rs` `confirm_key`: a repeat Return may answer | confirm_real_keyboard |
| R5 confirm-no-open-guard | `confirm.rs` `confirm_key`: no accept-after-open guard | confirm_guard_real |
| R6 toast-activate-noop | `hub_organize.rs`: the toast's action does not run its Undo | toast_undo_click |
| R7 flag-write-on-ui-thread | `hub.rs` `set_flag`: the write runs on the UI thread, the result is posted after | locked_db_hide, locked_db_keys_stay_live |
| R8 theme-no-right-click | base `grid.slint` (a copy through `LCO_BUILTIN_THEMES`): no right-click handler | pointer_right_click_menu |
| R9 menu-hide-after-details | `api/actions.rs`: Hide game ordered after Details | context_menu_pad_events |
| R10 created-category-not-pinned | `lco-state` `create_console_category` inserts `pinned = 0` | category_create_add |
| R11 confirm-focus-on-action | `confirm.rs` `Confirm::open` focuses the action button | category_manage |
| R12 pruned-empty-category-deleted | `lco-state` `reconcile_categories`: a pruned empty row is deleted, not pending | empty_category_pending, lutris_prune_simulation |
| R13 text-cursor-stuck | `api/textentry.rs` `move_cursor` does nothing | properties_launch_options |
| R14 conflict-no-reload | `hub_properties.rs`: no schema reload after `changed-outside` | properties_conflict |
| R15 helper-touches-lutris-conf | `helper/lco_helper/methods.py` appends a newline to `lutris.conf` in `apply` | no_lutris_config_dir |
| R16 cancel-saves-form | `hub_confirm.rs` `FormSave`: Cancel saves too | properties_launch_options_control |

R3 first survived: both keyboard scripts passed with the normaliser's F10 clause removed, because base's grid,
game page and Home handle `Key.F10` themselves (`grid.slint:121`, `game.slint:167`, `home.slint:93`; base's README:
"until the app normalises keyboard"). The scripts then got the tab-strip step (E-15) and R3 was run again: killed at
that step in both (bd99849).

### Decisions

* E-1 `kbd KEYS` (`e2e.rs`, commit 1b8b3a3): `keys` sends R L U D A B as pad events through the router, so a
  keyboard-only script (`e2e_ways_in_keyboard`, the Menu key of `e2e_context_menu_keyboard`) needed a command that sends
  each letter as a keyboard key through `crate::testkit::key` (device keyboard), the path of the winit adapter. Same
  letters as `keys`, 150 ms apart.
* E-2 The shell reads a fixture database only between runs (sqlite while the app writes would race its writer). A
  check in the middle of a flow splits the script into two app runs on the same fixture (`e2e_hidden_view_unhide`:
  hide, check pga.db, then unhide).
* E-3 Something that must start while the app runs (lockdb.py, a Lutris op, an outside YAML edit) waits on a FIFO that
  the app's script writes (`write CUE go`): a blocking read, no polling. `lockdb_start` of lib.sh locks before the
  app starts, and then the app's library load fails under the exclusive lock, so the locked-db scripts use
  `p4_lock_on_cue`, which sets lib.sh's `E2E_LOCK_PID` and `E2E_LOCK_OUT` so `lockdb_wait` and the clean-up work as
  after `lockdb_start` (contract note 1).
* E-4 `wait log applied:` fires only when a reload changes the list of games (`Hub::set_library`); a Lutris prune
  changes no game. `e2e_lutris_prune_simulation` therefore also sets the favourite of 900008 with Lutris's own code in
  the same cue, so the reload is seen; the script then checks the favourite's effect (Favourites lists 2).
  (Verification 1, p4-e2e-v1-defects-6: that was an app defect, not a fact to plan around; 4.5 runs the scan and the
  reconcile on every load. Fixed in `Hub::set_library` (0335aab); the script now runs the prune alone and the
  Favourites check went with the favourite (b4e3684).)
* E-5 In process the seam carries no modifiers: `testkit::key` takes the key text, the device and the repeat flag, and
  `deliver_typed` passes Ctrl and Alt as not held (`crates/lco-ui/src/hostkeys.rs:239`). `HostKey` has `ctrl` and
  `alt` but no `shift` (`hub.rs:465-472`), and the normaliser does not look at Shift (`hostkeys.rs:41-43`). So
  Shift+F10 in `e2e_context_menu_keyboard` is the F10 key text a second time, on another game; the real Shift+F10
  with the modifier held goes through the nested compositor in `e2e_confirm_real_keyboard`. (Corrected in
  verification 1, p4-e2e-v1-spec-8: the first text said `HostKey` has no modifiers.)
* E-6 `expect entry-cursor N TEXT` (`e2e.rs`, 416cc1d): reads `TextEntry.cursor` and `TextEntry.before-cursor` back
  from the attached theme (`ApiHost::get`), i.e. what the theme draws from, not the model.
* E-7 The driver renders three frames (about 250 ms) before a key queued after a route or layer change. In
  `e2e_confirm_guard_real` a key that opened the window would put the next A about 390 ms after the open (measured),
  past the 300 ms guard; so the menu is opened with Start and its Delete row is clicked (`pointer label Menu:
  Delete`), and the A that follows arrives within the guard.
* E-8 Deviation from 10.2: "assert ... that the caret rectangle lies inside the box rectangle in the golden region"
  is not done by `e2e_properties_launch_options`. The caret is an unlabelled `Rectangle` inside `TextEntryBox`
  (`themes/lco/widgets-overlay.slint`, themekit's and the lead's contract file), so no script command can read it.
  It is covered by `golden:text-entry-long` (themekit, the 150-character case with its region) and the unit test
  `the_caret_is_drawn_at_the_cursor_not_at_the_end`; the e2e asserts `TextEntry.cursor` (E-6). Contract note 3.
* E-9 `e2e_no_lutris_config_dir`: the fixture build itself makes `cache/lutris` (Lutris's seed run), so the script
  cannot require it absent; it requires every file there byte-identical instead. The one new file allowed is the
  console's first-write pga.db backup, which a test world keeps beside its fixture database
  (`data/lutris/backups/pga.db.<hash>.<UTC>`, spec 4.5 "backup_dir_for", 4.8 table).
* E-10 `e2e_confirm_real_keyboard` reuses the spike's injector: `tests/e2e/focus-client/eiinj.c` got three commands
  (`f` F10, `F` Shift+F10, `E` Return held 1.5 s) and a `keyboard resumed` line; the script compiles it with `cc`
  into its own output folder (not `build.sh`, which also builds fclient with `cargo -j 4`). `lib/realkbd.sh` runs
  inside the session (checks `HIDDEN_SOCKET == WAYLAND_DISPLAY` and the sandbox bus, as `winit-spike.sh`), waits for
  the keyboard with `read -t` on the injector's output, and relays the app's key requests from a FIFO, checking the
  socket before each key.
* E-11 The held Return: the window opens on the press; the script clears the observer's record once the window is
  open and then waits for a repeat Return, so the repeats are known to reach the open window; after the release the
  window is still open and nothing was deleted. The run uses `guard real`, so the repeats come after the 300 ms
  guard and only rule (a)'s repeat check holds them back (R4).
* E-12 Properties by pad: Menu (`pad start`) is Save on the form; on the System page End goes to the Save row once
  the form is dirty, so Add variable is End then Up; a long Launch page needs End before `wait drawn Save (1
  change)` (the Save row is below the window until then).
* E-13 The Play of 900001 in the Properties scripts uses the Stop step of `tests/e2e/run.sh`; the fixture is built
  with `--sleep 300` so only Stop ends the game (a `.sleep` marker file would trip `lint_e2e_no_sleep` on its name).
* E-14 The outside change of `e2e_properties_conflict` is a hand edit with PyYAML (a new `system.env` key), started on
  a cue after the form has read the file; the helper's sha check (4.4 step 4) refuses the save.
* E-15 F10 on the tab strip: base handles only `Key.Menu` on the strip, so F10 and Shift+F10 there open the All
  tab's menu (its Undo row of the last hide) only through `Hub::host_key`'s normaliser; on the grid base takes F10
  itself, which is why R3 first survived. Both keyboard scripts check the strip (contract note 4).

* E-16 A cue job (`e2e_properties_conflict`, `e2e_lutris_prune_simulation`) waits on its FIFO; when the app run fails
  before it writes the cue, the job would wait for ever. Three such jobs were found after the step's runs (one from a
  failed run during the work, two from the merge-ids run on a binary without the feature, contract note 7) and
  stopped by PID. `p4_bg_add` now registers each job and chains lib.sh's traps, so the job is stopped however the
  script ends; checked by running both scripts against a binary without the feature (they fail at once, nothing is
  left).

### Reuse

The gate's `tests/e2e/lib.sh` (`run_script`, `e2e_sql`, `lockdb_wait`) and `lockdb.py`; the guard of
`tests/integration-core/identity_real_lutris.py` (copied into `lutris_op.py`); Lutris's own
`lutris.database.categories` for the prune and the member changes; the spike's libei injector and `eistart.py`
(`tests/e2e/focus-client`) and `bus-guard.sh`; the Play/Stop step of `tests/e2e/run.sh`; `real_states.py`'s way of
installing the helper. Nothing new from outside the repo.

### Files outside the row's own (`tests/e2e/phase4/*`), each minimal

* `crates/lco-ui/src/e2e.rs` (ui): the `kbd` command (E-1) and `expect entry-cursor` (E-6).
* `tests/e2e/focus-client/eiinj.c` (gate, the spike's injector): three key commands and one log line (E-10).
* `docs/phase4/e2e.md` (this file) and one line in `docs/phase4/record.md`.

### Suite (2026-11-26)

| Run | At | Result |
|---|---|---|
| `make JOBS=3 e2e-phase4` (1) | e8fb5f3 | exit 0: 22 passed (the 21 scripts and the gate's `e2e_lib_fails_on_rc`), 369 s |
| `make JOBS=3 e2e-phase4` (2) | e8fb5f3 | exit 0: 22 passed, 394 s |
| `make JOBS=3 golden` | e8fb5f3 | exit 0 (1997 s); no picture changed |
| `make JOBS=3 golden-real` | e8fb5f3 | exit 0 (241 s) |
| `make JOBS=3 lint` | 7f08cfe | only `lint_test_ids` fails: the 12 step-2 e2e ids have no script yet and 17 `ui_*` ids have no test (not this row's: `ui_badge_unknown_pill`, `ui_empty_states`, `ui_filter_panes_lb_rb`, `ui_focus_after_preset_apply`, `ui_focus_after_preset_delete`, `ui_focus_after_remove_from_category`, `ui_focus_after_rule_delete`, `ui_focus_save_row_disabled`, `ui_grid_a_on_empty_does_nothing`, `ui_group_modes_prefixed`, `ui_model_diff`, `ui_preset_cleared_toast_orbit_lbrb`, `ui_properties_helper_hang`, `ui_row_controls_follow_state`, `ui_row_menu_right_click`, `ui_rules_value_shapes`, `ui_undo_menu_focus_rules`); every other lint passes, `lint_e2e_no_sleep` included |
| `make JOBS=3 check-partial MERGE=e2e` (1) | e8fb5f3 | exit 2. `check` red: `cargo fmt --check` on the `entry-cursor` arm of `e2e.rs` (this row's; fixed in 28ff07c). `merge-ids` red: every e2e id of this step failed at once because `target/debug/lutris-console` had been rebuilt without the e2e feature by an earlier step of merge-ids (contract note 7); `bench_ui_apply_5000/apply_filter_result` p95 66.8 ms over its 60 at load 3.9 (not this row's code; it passed in run 2); `lint_test_ids` and the missing ids as above |
| `make JOBS=3 check-partial MERGE=e2e` (2) | 28ff07c, `LCO_E2E_BIN` = a copy of the e2e build | exit 2. `check` green (998 s), `lint-partial` green, `helper-test` green. `merge-ids` red only for ids that are not this step's: `lint_test_ids` and the 12 step-2 e2e ids and the 17 `ui_*` ids above, and the five ignored ids proved from `core-readback` (`core_cat_create_assign`, `core_cat_delete`, `core_cat_rename`, `core_cat_unassign`, `it_cat_lutris_readback`), whose step is not in the e2e merge's empty partial row (`tests/gate/partial.txt`: the e2e merge runs check-all, not a partial gate; contract note 8). All 21 ids of this step and `e2e_lib_fails_on_rc`: ok |

| `make JOBS=3 e2e-phase4` (3) | the clean-up fix (E-16) | exit 0: 22 passed |

User data and Lutris data: the file lists of the four lutris-console folders of the real home differ between the start
(16:22) and the end (20:31) of the step, and the real `pga.db` kept its size (135168) but its time moved to 19:31:40.
None of it is this step's: the user journal shows the installed console started by plasmashell at 17:03:34 and at
18:54:37 (that run was killed at 19:45:33), and the changes are its own (config.toml, `state.db.daily-20261126`,
`app.lock`, state.db's WAL, the theme cache, `pga.db` while it ran) plus a reinstall of the helper and shipped
themes at 16:29:15 (not by this step: it never ran `install.sh` outside a fake home). Every run of this step used a
fixture HOME through `run-hidden.sh` and `isolate.sh`. `~/.config/lutris` never existed.

### Contract notes (exact text for the owners)

1. gate, `tests/e2e/lib.sh`: add a cue start to lockdb, so `p4_lock_on_cue` can go: in the header after the
   `lockdb_start` paragraph, "`lockdb_start --on-cue FIFO DB...` makes FIFO and starts tests/e2e/lockdb.py only when
   the running app writes a line to it (`write FIFO go`), so the app loads its library before the lock; the script
   then waits for `locked` in $E2E_LOCK_OUT (`wait file-has`)." The body is `p4_lock_on_cue` of
   `tests/e2e/phase4/lib/p4.sh`.
2. lead, spec 10.2 "Script commands that exist": after "`guard real` and `wait confirm-armed`." add "`kbd KEYS` (the
   letters of `keys`, each a keyboard key through `crate::testkit::key`; `keys` sends R L U D A B as pad events) and
   `expect entry-cursor N TEXT` (`TextEntry.cursor` is N and `TextEntry.before-cursor` ends with TEXT, read from the
   theme) (e2e row, docs/phase4/e2e.md E-1, E-6)."
3. lead, spec 10.2 `e2e_properties_launch_options`: replace "assert `TextEntry.cursor` and that the caret rectangle
   lies inside the box rectangle in the golden region" by "assert `TextEntry.cursor` and `TextEntry.before-cursor`
   (`expect entry-cursor`); the caret rectangle inside the box is the region of `golden:text-entry-long`".
4. theme-base, `themes/base` (corrected in verification 1, p4-e2e-v1-spec-8; the first text called the checks dead
   and asked to delete the whole README line): the `Key.F10` checks in `components/grid.slint:121`,
   `screens/game.slint:167` and `screens/home.slint:93` still fire for Ctrl+F10 and Alt+F10. `normalise_menu` makes
   F10 the Menu key only when neither is held and passes the others on as F10 (`crates/lco-ui/src/hostkeys.rs:43`;
   spec 4.4, "left alone"), and these checks then open the menu. They also hid the normaliser from the e2e (R3,
   E-15). Remove them together with a test that Ctrl+F10 and Alt+F10 open no menu on the grid, the game page and
   Home. Keep the Tab half of `themes/base/README.md:49-50` ("Tab (main menu) and F10 (context menu) are handled here
   until the app normalises keyboard aliases itself"): base itself opens the main menu on Tab
   (`screens/library.slint:137`, `components/grid.slint:114`, `screens/game.slint:166`, `screens/home.slint:92`), and
   the app has no Tab normaliser. The line can become "Tab opens the main menu here (spec 1.2 row 1h); the app turns
   F10 into Menu (D67)". Read from the code, not run. The e2e scripts pass either way.
5. gate, `tests/gate/step_files.txt`: the `e2e-phase4` line says "the app's crates join this line when the e2e row's
   scripts do"; they do now. The scripts read `crates/lco-ui/ crates/lco-core/ crates/lco-state/ helper/ themes/base/
   tests/e2e/focus-client/ tests/e2e/run.sh` (and `tests/integration-core/identity_real_lutris.py` through the copy
   of its guard). Whether those join the line (and so e2e-phase4 joins those merges' rows) is the gate's choice.
6. lead, spec 10.2 `e2e_context_menu_keyboard`: after "each opens the menu for that game" add "; F10 also on the tab
   strip, where base handles only `Key.Menu`, so the normaliser is what opens it (docs/phase4/e2e.md E-15)".
7. gate, `tests/run-id.sh` (merge-ids): before the first id whose runner is `tests/e2e/phase4.sh`, run `make build`
   (FEATURES=--features e2e) or pass `LCO_E2E_BIN` to a binary built with the feature: an earlier id's cargo or
   install step leaves `target/debug/lutris-console` without the feature, and then every app script fails in its
   first second ("... says 'lutris-console 0.1.0': the phase 4 scripts need a build with the cargo feature e2e").
8. gate, `tests/gate/partial.txt`: the e2e merge's row is empty, so `make check-partial MERGE=e2e` cannot prove the
   five ignored `core-readback` ids; if the e2e merge is meant to run only check-all, say so where `check-partial`
   lists the merges, or give the row `core-readback core-integration e2e-phase4`.

### For the final round

* L3: the physical keyboard's F10, Shift+F10, Menu key and a held Return at the confirmation window (the e2e covers
  the nested compositor's EIS keyboard only, as 10.2 says).
* The caret inside the text box with a long launch-options line on the real screen (E-8: the e2e reads the cursor,
  the golden reads the rectangle).

### Open items

* O-1 (ui): after B from a category's own view (collection), the focus returns to the Categories page's first row,
  not to the category's row, so `e2e_category_manage` walks down to the row again. 6.0's focus rules may want the row;
  not changed here (ui's code).
* For step 2: `e2e_tabs_no_runner`, `e2e_tabs_lutris_category`, `e2e_runner_icon_on_focus`,
  `e2e_pointer_hover_runner_icon`, `e2e_restart_persists`, `e2e_preset_apply`, `e2e_preset_save`,
  `e2e_playlist_rules_pad`, `e2e_tags_edit`, `e2e_status_editor`, `e2e_group_by_apply`, `e2e_custom_field_filter` and
  the goldens of the row. `lint_test_ids` fails on these 12 until then (and on 17 `ui_*` ids that are not this row's).

## Step 2 (label p4-e2e-s2, 2026-11-26)

The other 12 end-to-end scripts of spec 10.2: the tab strip and the runner glyph, presets and group-by, the smart
playlist built with the pad, tags, statuses, a custom field used in a filter, and edits that survive a restart. Same
rules as step 1: one script per id in `tests/e2e/phase4/<id>.sh`, the real app hidden through `run_script`, waits on
conditions only, a sqlite3 or YAML readback between runs (E-2), each shown to fail against a mutant of the code it
covers. No golden picture was touched. Seven app defects found on the way are open items (O-2 to O-8); the scripts do
not work around them, except where a different but equal path exists (said per script). `e2e_status_editor` fails
until O-7 is fixed.

### What was built, by spec section

| Spec | What | Files |
|---|---|---|
| 6.5, 3.4 r12-HW-4, 1.2 row 1a | `e2e_tabs_no_runner` (`--games 25`: five runners; the strip is exactly All, Favourites, Recent and the three categories, each drawn; no tab drawn for any runner id, name or chip text; Runner is a facet and a group mode) | `e2e_tabs_no_runner.sh` |
| 6.5, 4.5, D17, D80, 1.2 row 1c | `e2e_tabs_lutris_category` (Lutris's "Local Multiplayer" with 12 games has its tab after Bench and "Favorites (category)", lists its members that are not hidden; state.db's registry row is Lutris's, pinned at first sight, linked) | `e2e_tabs_lutris_category.sh` |
| 6.5, 12.1 glyphs, 1.2 row 1b | `e2e_runner_icon_on_focus` (seed 283 adds the wine game 901001 as tile 1; the glyph is drawn on the focused tile only and follows the focus by pad and by keyboard; the game page shows it), `e2e_pointer_hover_runner_icon` (`pointer tile N move`: the hovered tile is selected and draws its glyph, no other; Properties opened next is the hovered game's) | `e2e_runner_icon_on_focus.sh`, `e2e_pointer_hover_runner_icon.sh` |
| 6.7, 6.8, 5.7 | `e2e_group_by_apply` (Select, LB to the Group pane, Runner, A: `expect sections N` with N the distinct runners computed from pga.db; B keeps it; X resets to 0) | `e2e_group_by_apply.sh` |
| 6.7, D13, 6.5 | `e2e_preset_apply` (a preset row written between runs: A applies filter, group and sort, the tab stays All; leaving for Home clears it with the toast "Filter cleared"), `e2e_preset_save` (Runner linux, "Save current as preset", the name typed over "My filter", toast; restart; the preset applied gives the same 7 games; sqlite3 readback of its rule) | `e2e_preset_apply.sh`, `e2e_preset_save.sh` |
| 6.10, 5.8 | `e2e_playlist_rules_pad` (pad events only: New smart playlist, the name on the on-screen keyboard, three rules through the root row's Menu and the field, operator and value pickers: Runner is linux, Year is at least 2020 on the number pad, Favourite is No; `Rules.match-count` 8, 7, 4, 3 and the sentence after each; Save; the playlist lists the 3 games; sqlite3 readback of the three leaves) | `e2e_playlist_rules_pad.sh` |
| 6.9, 4.2, D79 | `e2e_tags_edit` (New tag from a game's Tags..., "CO-OP" on a second game takes the existing "Co-op" (fold rule), restart, X on Manage > Tags renames it, the Tag facet lists the 2 games; sqlite3: one tag, same id, both links) | `e2e_tags_edit.sh` |
| 6.9, 4.2 | `e2e_status_editor` (New status on Manage > Statuses, set through the game menu's Status submenu, restart, the Status facet lists the game; sqlite3 readback of `completion_status` and `game_state`). Fails at `wait layer submenu` until O-7 is fixed | `e2e_status_editor.sh` |
| 6.12, 6.9, 5.3 | `e2e_custom_field_filter` (pad events only: New field, the name on the on-screen keyboard, Number, "Show in filters" from the row menu; 8 and 3 set on two games with the Organize page's stepper, Menu saves; the facet's range From stepped to 5 lists one game; sqlite3 readback of the definition and both values) | `e2e_custom_field_filter.sh` |
| 4.3 to 4.8, 6.2, 6.4, 6.6, 1.2 row 1i | `e2e_restart_persists` (a new category from "Add to category...", a hide, an Arguments edit saved through the helper and the app's window; after a restart the Arguments entry opens prefilled, the Library has 7 games without the hidden one, the category's tab lists its game; pga.db and YAML readback after each run) | `e2e_restart_persists.sh` |
| 10.2 "Script commands" | three script conditions in `crates/lco-ui/src/e2e.rs` (ui's file, minimal): `expect tabs NAMES`, `expect rules-count N`, `expect rules-sentence TEXT` (also as `wait`) (E-17) | `crates/lco-ui/src/e2e.rs` |

### Test ids and status

| Id | Status | Failure proof (mutant, where the run failed) |
|---|---|---|
| `e2e_tabs_no_runner` | pass | S1b: `expect tabs`, `expect drawn Tab: Recent`, `expect nodrawn Tab: Wine`; E1: `expect tabs` |
| `e2e_tabs_lutris_category` | pass | S2: `wait drawn Tab: Local Multiplayer` timed out |
| `e2e_runner_icon_on_focus` | pass | S3a: `expect nodrawn Runner: wine`; S3b: `wait drawn Runner: wine` timed out |
| `e2e_pointer_hover_runner_icon` | pass | S4: `expect selected 901001` after the hover; S3a: `expect nodrawn Runner: linux`; S3b: `wait drawn Runner: wine` |
| `e2e_group_by_apply` | pass | S5: `wait sections 4` timed out |
| `e2e_preset_apply` | pass | S6: `wait results 4` timed out; S7: `wait toast Filter cleared` timed out |
| `e2e_preset_save` | pass | S8: the stored rule is `{"v":1,"all":[]}` |
| `e2e_playlist_rules_pad` | pass | S9: `wait rules-sentence Runner is linux` timed out; E2: `wait rules-count 8`; E3: `wait rules-sentence` |
| `e2e_tags_edit` | pass | S10: "CO-OP" made no match, the picker did not come back (`wait layer picker`); S11: state.db, the tag is not named Couch |
| `e2e_status_editor` | **fails** (O-7) | the real code: `wait layer submenu` timed out; C1 (the one-line O-7 fix alone): passes; S12 (the fix and no status write): the status is not on 900001 |
| `e2e_custom_field_filter` | pass | S13 and S14: `wait drawn Row: custom.qa` timed out (no facet without the flag or without a known value) |
| `e2e_restart_persists` | pass | S15: the hide was not kept (`expect selected 900001` after Left found Blue Harbor); S16: `wait drawn Tab: Night Run` timed out |

`e2e_runner_icon_on_focus` and `e2e_pointer_hover_runner_icon` are spike ids; `tests/lint/spike.ids` has `ok` for
both, so they are claimed. Their replacements (`ui_drawn_runner_icon_on_focus`, `ui_pointer_hover_focus`,
`golden:library-focus-wine`, `golden:real:library-focus-wine`, `ui_context_menu_pointer`, `ui_ways_in_pointer`,
`ui_confirm_rule_d_pad_paths`, `ui_menu_key_normalise`) are claimed in any case by ui and theme-base
(`tests/gate/owners.txt`), not by this row; `lint_test_ids` finds each of them.

### Failure proofs

Same driver as step 1, extended to mutants with several edits (the O-7 fix plus a mutant): scratch folder
`~/Dev/sandbox/lco-p4/p4-e2e-s2/proofs/` (`mutants.py`, `run_mutants.py`, `results.jsonl`, `run.log`,
`run2.log`, `<mutant>.<id>.out`). Each listed run failed (exit 1, no `PASS <id>` line) unless marked; the worktree was
clean before and after, and a clean build followed each round.

| Mutant | Edit | Result |
|---|---|---|
| S1 runner-tab | `hub.rs` `TABS` gets a fourth entry `("wine", "Wine")` first | killed, but only because a seventh tab scrolls Local Multiplayer off the strip; replaced by S1b |
| S1b recent-tab-becomes-runner | `hub.rs` `TABS`: Recent becomes `("wine", "Wine")` | killed: tabs_no_runner (`expect tabs`, drawn Recent, nodrawn Wine) |
| S2 lutris-categories-off-strip | `hub_organize.rs` `tab_defs`: categories of origin lutris are left out | killed: tabs_lutris_category |
| S3 theme-glyph-on-every-tile | base `parts.slint`: the glyph's `root.focused` test removed | **survived** (equivalent: the caption block that holds the glyph is itself shown on the focused tile only, `parts.slint:196`); replaced by S3a and S3b |
| S3a caption-and-glyph-on-every-tile | base `parts.slint`: the caption block and the glyph without `root.focused` | killed: runner_icon_on_focus, pointer_hover_runner_icon |
| S3b no-wine-glyph | base `parts.slint`: no glyph for runner wine | killed: both |
| S4 hover-selects-nothing | base `grid.slint`: `has-hover` does not select | killed: pointer_hover_runner_icon |
| S5 group-by-ignored | `hub_filter.rs` `org_set_group` stores no group | killed: group_by_apply |
| S6 preset-apply-sets-no-filter | `hub_filter.rs` `org_apply_preset` skips `org_set_state` | killed: preset_apply |
| S7 preset-kept-on-leave | `hub_filter.rs` `org_clear_on_leave` returns at once | killed: preset_apply |
| S8 preset-saved-without-rules | `hub_filter.rs` `org_preset_commit` saves `org_rule::EMPTY` | killed: preset_save |
| S9 new-rule-not-added | `hub_rules.rs` `rules_chain_finish` does not push the new leaf | killed: playlist_rules_pad |
| S10 tag-fold-off | `hub_manage.rs` `game_tag_new_commit` compares names exactly | killed: tags_edit |
| S11 tag-rename-not-written | `hub_manage.rs`: Rename of a tag writes nothing | killed: tags_edit |
| C1 O-7 fix (control) | `hub.rs` `invoke`: `"game.status"` opens the submenu (`ActionsOpenSub`) | status_editor **passes** (the script is right; only O-7 blocks it) |
| S12 O-7 fix, status not written | C1 plus `hub_manage.rs` `game_status_set` writes no status | killed: status_editor (sqlite3 readback) |
| S13 field-flag-not-written | `hub_manage.rs`: "Show in filters" writes `false` | killed: custom_field_filter |
| S14 field-value-not-written | `hub_properties.rs`: the Organize save skips custom values | killed: custom_field_filter |
| S15 hide-not-written | `hub.rs` `set_flag`: the worker returns Ok without writing | killed: restart_persists |
| S16 created-category-not-pinned | `lco-state` `create_console_category` inserts `pinned = 0` (step 1's R10) | killed: restart_persists |
| E1 cond-tabs-wrong-join | `e2e.rs` `tabs` joins with " / " | killed: tabs_no_runner (`expect tabs`) |
| E2 cond-rules-count-off-by-one | `e2e.rs` `rules-count` compares with N + 1 | killed: playlist_rules_pad |
| E3 cond-rules-sentence-never | `e2e.rs` `rules-sentence` never holds | killed: playlist_rules_pad |

### Decisions

* E-17 Three script conditions (`e2e.rs`, 4806853), each also a `wait`: `expect tabs NAMES` (the names of
  `Library.tabs` in order joined by " | "; drawn labels cannot show the whole list or its order, the strip scrolls),
  `expect rules-count N` (`Rules.match-count`) and `expect rules-sentence TEXT` (`Rules.sentence` contains TEXT); base
  draws the rule editor's count and sentence with no label a script can read. E1 to E3 show each can fail.
* E-18 Hover tiles: 10.2 says "hover tile 3 ... hover tile 4". In the fixture of `golden:real:library-focus-wine`
  (`--games 1 --seed 283`) the wine game is tile 1, so `e2e_pointer_hover_runner_icon` hovers tiles 1, 2, 8 and 1
  again (wine, linux, steam, wine): the same check, tiles named by this fixture (contract note 10).
* E-19 Chained pickers: the field, operator and value pickers of a rule keep the previous step's row (O-2). Each step
  of `e2e_playlist_rules_pad` starts with Up ten times and then goes Down to its row, which works whether or not O-2
  is fixed. (Verification 1: O-2 is fixed (2d2b398) and the ten Ups are gone; each step goes Down from row 0.)
* E-20 The playlist's rules are Runner, Year and Favourite: a Category or Tag value cannot be reached by a fixed pad
  path (O-5), Year's value is typed on the number pad (2, 0, 2, 0 by Right, Down, Up and A) and Favourite's list is
  fixed (Yes, No). (Verification 1: O-5 is fixed; the three rules stay.)
* E-21 `e2e_custom_field_filter` checks `expect results 1`, not 10.2's `expect library 1`: `library` counts every game
  the app loaded (`lib.games()`), the filter shows in `results`. "Filter >= 5" is the panel's range facet with From
  stepped from 3 to 5; To stays at the largest known value (8), so on the fixture it is the same set as >= 5 (the
  facet has no open end; a rule `>=` is the editor's). Contract note 11.
* E-22 Names are typed with `type` where 10.2 does not ask for pad events (`e2e_tags_edit`, `e2e_status_editor`,
  `e2e_preset_save`) and on the on-screen keyboard with the pad where it does (`e2e_playlist_rules_pad`,
  `e2e_custom_field_filter`: "qa", Down to q, A, Down to a, A).
* E-23 Where a list has no fixed order (O-5) a row is reached by its drawn label: `e2e_status_editor` clicks the
  submenu's "Shelved" row (`pointer label Menu: Shelved`). A pad path there would pass or fail by chance.
  (Verification 1: O-5 is fixed and the submenu is in the order of Manage > Statuses; the click stays, because on the
  parent build a pad path would pass or fail by chance and so could not be shown to fail; the order has its own test,
  `the_status_submenu_and_the_value_pickers_keep_a_fixed_order`.)
* E-24 `e2e_playlist_rules_pad` leaves the editor through the main menu, not B: B from the editor goes to Home (O-6).
  The check that follows (the playlist from the Categories page lists 3 games) is the same either way.
  (Verification 1: O-6 is fixed (0335aab); the script leaves the editor with B and checks the Categories page.)
* E-25 `e2e_status_editor` stays as 10.2 asks (the context menu) and fails today: working around O-7 (the Organize
  page's Status row) would hide a feature that does not work. C1 shows the script passes with a one-line fix and S12
  that its readback then catches a status that is not written. (Verification 1: O-7 is fixed with C1's arm
  (0335aab); the script passes.)
* E-26 `e2e_restart_persists` starts its second run on Home, whose hero is the last played game (Bench Sleeper), and
  reads the Arguments value back through the entry (`expect entry-cursor 15 --persist-check`, what the form loaded
  from the YAML); the Library's selection after a restart depends on what each tab remembers.
* E-27 A preset (`e2e_preset_apply`) is written with sqlite3 between a first run that makes state.db and the run
  that applies it (E-2): the test is about applying; saving is `e2e_preset_save`.

### Reuse

Step 1's helpers (`lib/p4.sh`: `p4_fx_sql`, `p4_count`, `p4_hidden_id`, `p4_install_helper`) and its mutant driver,
extended to several edits; the gate's `tests/e2e/lib.sh`; the fixture of `golden:real:library-focus-wine` (`--games 1
--seed 283`) and `build_fixture.py --games 25` for the runners and the Lutris category. Nothing new from outside the
repo.

### Files outside the row's own (`tests/e2e/phase4/*`), each minimal

* `crates/lco-ui/src/e2e.rs` (ui): the conditions `tabs`, `rules-count` and `rules-sentence` and their doc lines
  (E-17). `cargo fmt --check` passes.
* `docs/phase4/e2e.md` (this section) and one line in `docs/phase4/record.md`.

### Suite (2026-11-26, at 1b2de5f)

| Run | Result |
|---|---|
| `make JOBS=3 e2e-phase4` (1) | exit 2: 33 passed, 1 failed: `e2e_status_editor` at `wait layer submenu` (O-7), 620 s |
| `make JOBS=3 e2e-phase4` (2) | exit 2: the same 33 passed, the same 1 failed, 619 s |
| `make JOBS=3 golden` | exit 0 (1956 s); no picture changed |
| `make JOBS=3 golden-real` | exit 0 (239 s) |
| `make JOBS=3 lint` | only `lint_test_ids` fails: 603 of 620 ids have a test, the 17 without are the `ui_*` ids of step 1's list (not this row's); every other lint passes |
| `make JOBS=3 check-partial MERGE=e2e`, `LCO_E2E_BIN` = a copy of the e2e build (contract note 7) | exit 2 (3520 s). `check` green (931 s), `lint-partial` green, `helper-test` green. `merge-ids` red: 582 ok, 7 failed, 17 matched no test. Failed: `lint_test_ids` (the 17 ui ids), `e2e_status_editor` (O-7) and the five ignored `core-readback` ids of contract note 8. All other 33 e2e ids ok, the 11 passing ids of this step among them |

So `make e2e-phase4` is not green: everything passes twice in a row except `e2e_status_editor`, which waits for the
O-7 fix (C1). `make build` was run again before the copy for `LCO_E2E_BIN`: after `golden` and `lint`,
`target/debug/lutris-console` answered `--version` without `+e2e` (contract note 7 again).

User data and Lutris data: the file lists of the four lutris-console folders of the real home are the same at the
start and the end of the step (`user-data-start.txt`, `user-data-end.txt` in the step's scratch folder); the real
`pga.db` kept its size (135168) and time (1795710700); `~/.config/lutris` never existed. Every app run of this step
used a fixture HOME through `run-hidden.sh`.

### Contract notes (exact text for the owners)

9. lead, spec 10.2 "Script commands that exist": after the text of contract note 2 add "`expect tabs NAMES` (the
   names of `Library.tabs` in order, joined by \" | \"), `expect rules-count N` (`Rules.match-count`) and `expect
   rules-sentence TEXT` (`Rules.sentence` contains TEXT), each also a `wait` (e2e row, docs/phase4/e2e.md E-17)."
10. lead, spec 10.2 `e2e_pointer_hover_runner_icon`: replace "(hover tile 3: `expect drawn \"Runner: wine\"` on that
    tile; hover tile 4: the icon moves)" by "(on the fixture of `golden:real:library-focus-wine` hover the wine tile:
    `expect drawn \"Runner: wine\"` and no other glyph; hover a linux and a steam tile: the glyph moves with the
    hover)".
11. lead, spec 10.2 `e2e_custom_field_filter`: replace "filter `>= 5`, `expect library 1`" by "filter From 5 on the
    field's range facet, `expect results 1`".
12. ui, the open items O-5 and O-7 below (and O-2, O-3, O-6, O-8): each names its file and line; `e2e_status_editor`
    turns green with the O-7 fix (C1 in "Failure proofs"). (Verification 1 fixed O-2, O-3 and O-5 to O-8 on this
    branch, as the findings asked; the ui and theme-base files it changed are listed there.)

### For the final round

* L3: the mouse hover on a real screen (the runner glyph follows the pointer), and the Status submenu by pad once O-7
  is fixed.
* After O-7: run `make e2e-phase4 ARGS=e2e_status_editor`; it passed with the one-line fix (C1). (Done in
  verification 1: O-7 is fixed and the script passes in the suite.)

### Open items (app defects found by this step; not changed here, they are other rows' code)

* O-2 (theme-base, ui; fixed in verification 1, table "Verification 1"): a chained picker (rules-field, rules-op,
  rules-value) opens on the previous step's row. Rust sets `picker_selected = 0` only when the owner changes and the
  value is the same 0 (`crates/lco-ui/src/hub_manage.rs:1354-1358`); base moves the list only on `changed on` and
  `changed sel` (`themes/base/screens/picker.slint:13-14`), and the layer stays open between the steps, so neither
  fires: the operator picker opens on the field's row index (row 3 after Runner). Seen in hidden runs during the work
  (those snapshots were overwritten by later runs).
* O-3 (ui, themekit; fixed in verification 1, table "Verification 1"): after the first tag, status or field is made on
  an empty organizer page, the focus stays on "New ..." (6.12 says the page focuses the new row): `manage_focus_after`
  sets `api.manage.selected = 0` (`crates/lco-ui/src/hub_manage.rs:1029`), the value it already had, and `ManageList`
  reacts only to `changed selected` (`themes/lco/widgets-organize.slint:297`). A then opens the name entry again.
* O-4 (theme-base, minor): after "Save current as preset" or a preset rename the filter panel shows the Filter pane:
  the text-entry layer closes the `filter` layer's `on` and `open-pane` runs with the default
  (`themes/base/screens/filter.slint:14-16`).
* O-5 (ui, rules; fixed in verification 1, table "Verification 1"): the value lists of Category, Tag and Status have no
  fixed order and change while open. The names are `HashMap`s (`crates/lco-rules/src/ids.rs:46-50`, `Names`), iterated
  as they come by the rule editor's value picker (`crates/lco-ui/src/hub_rules.rs:541-555`, `value_choices`) and the
  game menu's Status submenu (`crates/lco-ui/src/hub_manage.rs:1262-1275`, `game_status_rows`), and replaced by a new
  map after every query (`crates/lco-ui/src/hub_filter.rs:522`). Seen: the Category picker [Bench, Favorites] became
  [Favorites, ✓Bench] after A on Bench, so a second A at the same place toggles another category; the Status submenu
  listed Beaten, Playing, Not played, Plan to play, Abandoned, Shelved, On hold, Completed although statuses have a
  `sort` place (`evidence/O-5-status-submenu-order-with-O-7-fix.png`, `evidence/81-valpick.png` to `83-after-a.png` and
  `O-5-category-order.script` in `sandbox/lco-p4/p4-e2e-s2/`).
* O-6 (ui; fixed in verification 1, table "Verification 1"): B from the rule editor or from an organizer page (Tags,
  Statuses, Custom fields) opened on the Categories page goes to Home, not back to the Categories page. They are route
  `categories` with params (D51), and `Nav::go` replaces the top page when the route is the same
  (`crates/lco-ui/src/api/nav.rs:258-263`), so the Categories page is gone from the stack. 6.6 says "B pops to the
  previous route as usual". Seen in hidden runs (`evidence/92-back.png`, `evidence/O-6-tags-back-home.png` in
  `sandbox/lco-p4/p4-e2e-s2/`).
* O-7 (ui; fixed in verification 1, table "Verification 1"): the game menu's Status row opens nothing (A, Right or a
  click). Base's context menu calls `Actions.invoke(id)` for every row (`themes/base/screens/context-menu.slint:33-35`),
  no shipped theme calls `Actions.open-sub`, and `Hub::invoke` has no arm for `game.status`: only `game.status:<key>`
  (`crates/lco-ui/src/hub.rs:4405`); `game.status` reaches the fallback "action game.status has no handler"
  (`hub.rs:4427`). The themekit mock opens it from `Actions.invoke("game.status", ..)` (themekit.md,
  p4-themekit-v2-spec-1), so a theme may rely on that. Fix that passes `e2e_status_editor` (C1, diff in
  `evidence/O-7-fix.diff`): in `Hub::invoke`, before the `game.status:` arm, `"game.status" =>
  self.react(&ApiEvent::ActionsOpenSub { id: id.to_string(), key: gkey }),`.
* O-8 (ui; fixed in verification 1, table "Verification 1"): an operator with no value step (`is unknown`, `is known`)
  ends the rule chain but leaves the operator picker open: `ValueFlow::None => self.rules_chain_finish(None)`
  (`crates/lco-ui/src/hub_rules.rs:606`) never calls `close_org_picker()`, and `rules_chain_finish` closes only the osk
  and text-entry layers. Seen once in an exploration run; no script uses these operators.
* O-1 of step 1 is unchanged.

## Verification 1 (label p4-e2e-fix1, 2026-11-27)

Verification 1 confirmed 12 findings on this row; two pairs are one defect each (spec-1 and defects-1, spec-6 and
defects-11), so there were 10 things to fix. All are fixed; none was answered as wrong. Seven of them are the app
defects that step 2 had listed (O-2, O-3, O-5 to O-8) or planned around (E-4). They are in other rows' files (ui's
crate, base and the four probes), changed here because the findings asked for it, each as small as the defect allows
and each with a unit or theme test that fails with the fix taken out. The scripts that worked around them now take
the plain path, and each changed script fails on the parent build (c2e47ab, the head of step 2). No golden picture was
touched. Commits: 0335aab (ui), 2d2b398 (base, the probes, `api.slint` lines), 9ab38af (Tab), a16fb48 and b4e3684 (the
scripts), and the record commits.

### Table

| Id | Outcome | What changed | Test |
|---|---|---|---|
| p4-e2e-v1-spec-1, p4-e2e-v1-defects-1 (O-7) | fixed, 0335aab | `Hub::invoke` has an arm for the Status row itself, `game.status`, which opens its submenu as `Actions.open-sub` does (`crates/lco-ui/src/hub.rs:4407`; step 2's C1). Base calls `Actions.invoke` for every row it draws, and the themekit mock already opened the submenu that way, so the app and the mock now agree | `the_status_row_opens_its_submenu_when_invoked` (U1); `e2e_status_editor` passes (P1: on the parent build `wait layer submenu` times out); `make e2e-phase4` is green (Suite) |
| p4-e2e-v1-spec-2 | fixed, 9ab38af | `e2e_ways_in_keyboard` opens the main menu with Tab for the Categories way, F1 for the Hidden way (spec 1.2 row 1h: "F1, then Down and Return, then Tab"). The script letter `T` is Tab in `keys` and `kbd` (`crates/lco-ui/src/e2e.rs:178`, and the header) | `e2e_ways_in_keyboard` (P1: the parent build has no `T`, "unknown key character 'T'"; P2: base without `Key.Tab` in `screens/library.slint:137` and `components/grid.slint:114`: `expect layer menu` fails after `kbd T`) |
| p4-e2e-v1-spec-6, p4-e2e-v1-defects-11 | fixed, record commit | `docs/phase4/record.md`, "For the final round", has the block "Added by e2e" with the row's live checks of steps 1 and 2 and of this verification; the re-run of `e2e_status_editor` it asked for is done (Suite) | none (a record) |
| p4-e2e-v1-spec-8 | fixed, record commit | E-5 and contract note 4 corrected in place: the seam sets no modifiers, and `HostKey` has `ctrl` and `alt` but no `shift`; base's `Key.F10` checks still fire for Ctrl+F10 and Alt+F10, which `normalise_menu` passes on as F10 (`crates/lco-ui/src/hostkeys.rs:43`), so removing them needs its own test; the Tab half of base's README line is true and stays | none (text; the facts read at the lines named, not run) |
| p4-e2e-v1-defects-2 (O-5) | fixed, 0335aab | the rule editor's value picker lists tags and categories by name (`lco_base::natural_cmp`, then id: the Categories page's order; E-30) and statuses by their place (`sort`, then key, the order of Manage > Statuses); the game menu's Status submenu uses the same order (`names_in_order` and `statuses_in_order`, `crates/lco-ui/src/hub_rules.rs:37-50`, used by `value_choices` and `game_status_rows`, `hub_manage.rs:1266`). The order no longer depends on the map a query returns | `the_status_submenu_and_the_value_pickers_keep_a_fixed_order` (U2: 8 tags, 8 categories and 10 statuses, one of them moved up twice; checked over two rounds of new maps) |
| p4-e2e-v1-defects-3 (O-6) | fixed, 0335aab | `Nav::go` puts a page of the Categories page (an organizer page or the rule editor: route `categories` with params, D51) on top of it instead of replacing it, so B returns to the Categories page (6.6); one of those pages still replaces another, and the Categories page asked for again from one of them is popped back to (`crates/lco-ui/src/api/nav.rs:261-267`) | `a_page_of_the_categories_page_goes_on_top_of_it` (nav) and `b_from_an_organizer_page_or_the_rule_editor_returns_to_the_categories_page` (hub) (U6, both); `e2e_playlist_rules_pad` leaves the editor with B (P1: on the parent build `expect screen categories` finds Home) |
| p4-e2e-v1-defects-4 (O-2) | fixed, 2d2b398 | base and the four probes start the list on `Picker.selected` when `Picker.owner` changes while the layer is open (`changed owner` in `themes/<theme>/screens/picker.slint`), so each picker of a rule chain opens on the row Rust names (row 0) and not on the row of the step before. Rust already gave each step its own owner and row 0 (`open_org_picker`, `hub_manage.rs:1350`; the owners are pinned by `ui_rules_empty_add_first_rule`). The `Picker.selected` line of `api.slint` says so | `theme_base_a_new_picker_owner_starts_on_the_row_rust_names` (the mock rig on base and the four probes: six fields, Down three times, A picks the fourth; then the operators' owner and list: A picks row 0; T1, and T1 on each probe alone); `e2e_playlist_rules_pad` without the ten Ups of E-19 (P3: themes without the fix, `wait rules-sentence Runner is linux` times out) |
| p4-e2e-v1-defects-5 (O-8) | fixed, 0335aab | `rules_chain_finish` closes the organizer's picker before it closes the on-screen keyboard and the text entry (`crates/lco-ui/src/hub_rules.rs:821`), so an operator without a value step (`is unknown`, `is known`) ends the chain with the picker closed and the rule added | `an_operator_without_a_value_step_ends_the_chain_and_closes_the_picker` (U3: `core.year` with `is_null`, then `is_not_null`) |
| p4-e2e-v1-defects-6 (E-4) | fixed, 0335aab and b4e3684 | `Hub::set_library` runs the identity scan, and with it the category reconcile, also on a load that changes no game (`crates/lco-ui/src/hub.rs:5141-5160`; before, only for a stale reload or flagged ids), so a prune by Lutris while the console runs is reconciled at once (4.5). E-4 is corrected and not kept as an open item, since it is fixed | `a_load_that_changes_no_game_still_reconciles_the_categories` (U7: the empty category Bench pruned from pga.db; a load with the same games makes its registry row pending, `lutris_id` NULL, and keeps the tab); `e2e_lutris_prune_simulation` runs the prune alone (P1: on the parent build `wait log applied:` after the prune times out; step 1's R12 still fails it, at `expect drawn Tab: Bench`) |
| p4-e2e-v1-defects-9 (O-3) | fixed, 0335aab | `manage_add` names the New row (`Manage.selected` = -1) while the new item's name is asked (`crates/lco-ui/src/hub_manage.rs:344`), so the new row's index after the write is always a change and the theme moves its focus there (6.12 step 4), index 0 on an empty page included. `manage_fill`'s clamp keeps -1 (`hub_manage.rs:216`), and a cancelled add leaves the focus on New. The `Manage.selected` line of `api.slint` says -1 is the New row. The finding's other proposal, a focus counter in the API, was not needed for this case (E-28) | `a_new_row_gets_the_focus_even_at_the_index_named_last` (U4: `manage_add` keeps the old index; U5: the clamp turns -1 into the last row), `theme_base_organizer_selected_minus_one_is_the_new_row` (T2: `ManageList` reads -1 as row 0); `e2e_custom_field_filter` without the Down after the add (P1: on the parent build A on the focused row opens the name entry again and `wait layer context-menu` times out) |

### Failure proofs

Each unit or theme mutant takes one fix back out of the fixed code (the parent's lines for that hunk), runs every
new test of its kind, and restores the file from git; each script proof runs the changed script on the parent build
(`LCO_E2E_BIN`, the e2e build of c2e47ab) or on the fixed build with a copy of the themes that has one fix taken out
(`LCO_BUILTIN_THEMES`). Every run listed failed (cargo exit 101, or script exit 1 with no `PASS <id>` line), and in
each unit and theme run the other new tests passed. Drivers and output are in the scratch folder
`~/Dev/sandbox/lco-p4/p4-e2e-fix1/`: `tools/unit_mutants.py`, `tools/theme_mutants.py`,
`tools/e2e_proofs.py`, `unit/*.log`, `unit/unit-mutants.jsonl`, `unit/theme-mutants.jsonl`, `e2e/*.out`,
`e2e/e2e-proofs.jsonl`. The two prune runs (P1 and R12 on the prune script) were run by hand with the same commands
after b4e3684; their output is `e2e/P1-parent-binary.e2e_lutris_prune_simulation.out` and
`e2e/R12-pruned-empty-category-deleted.e2e_lutris_prune_simulation.out`, and a clean build followed.

| Mutant | Edit (the fix taken out) | Killed |
|---|---|---|
| U1 status-row-no-handler | `hub.rs` `invoke`: no `game.status` arm | `the_status_row_opens_its_submenu_when_invoked` |
| U2 names-in-map-order | `hub_rules.rs`: `names_in_order` and `statuses_in_order` keep the map's order | `the_status_submenu_and_the_value_pickers_keep_a_fixed_order` |
| U3 chain-end-keeps-picker | `hub_rules.rs` `rules_chain_finish`: no `close_org_picker()` | `an_operator_without_a_value_step_ends_the_chain_and_closes_the_picker` |
| U4 add-keeps-selected | `hub_manage.rs` `manage_add`: no `selected = -1` | `a_new_row_gets_the_focus_even_at_the_index_named_last` |
| U5 clamp-takes-minus-one | `hub_manage.rs` `manage_fill`: the clamp without `selected >= 0` | `a_new_row_gets_the_focus_even_at_the_index_named_last` |
| U6 categories-child-replaces | `nav.rs` `go`: a page of the Categories page replaces it | `a_page_of_the_categories_page_goes_on_top_of_it`, `b_from_an_organizer_page_or_the_rule_editor_returns_to_the_categories_page` |
| U7 equal-load-no-scan | `hub.rs` `set_library`: the parent's condition (a scan only for a stale reload or flagged ids) | `a_load_that_changes_no_game_still_reconciles_the_categories` |
| T1 picker-keeps-row-on-new-owner | base and the four probes: no `changed owner` | `theme_base_a_new_picker_owner_starts_on_the_row_rust_names` on base; then on each probe alone (four runs): "the operators start on row 0 ...: Picker.pick-id(op.3)" |
| T2 managelist-negative-is-row-0 | `themes/lco/widgets-organize.slint` `ManageList`: `Math.max(root.selected, 0)` | `theme_base_organizer_selected_minus_one_is_the_new_row` ("Manage.edit(f1)") |
| P1 parent-binary | the e2e build of c2e47ab | `e2e_ways_in_keyboard` (`kbd T`: unknown key character), `e2e_custom_field_filter` (`wait layer context-menu`), `e2e_status_editor` (`wait layer submenu`), `e2e_playlist_rules_pad` (`expect screen categories`: route home), `e2e_lutris_prune_simulation` (`wait log applied:` after the prune) |
| P2 theme-no-tab-in-library | a themes copy: base's `library.slint` and `grid.slint` without `Key.Tab` | `e2e_ways_in_keyboard` (`expect layer menu` after `kbd T`) |
| P3 theme-picker-keeps-row | a themes copy: base and the probes without `changed owner` | `e2e_playlist_rules_pad` (`wait rules-sentence Runner is linux`) |
| R12 (step 1's) pruned-empty-category-deleted | `lco-state` `reconcile_categories`: a pruned empty row is deleted, not pending | `e2e_lutris_prune_simulation` of b4e3684 (`expect drawn Tab: Bench` after the prune) |

Each changed script also passed on the fixed build, alone (`e2e/fixed.<id>.out`) and in the suite.

### Decisions

* E-28 O-3 is fixed by naming the New row (-1) while a new item's name is asked, not by a focus counter in the API: a
  theme moves its focus when `Manage.selected` changes, and between the -1 and the new row's index the user types a
  name, so the theme has seen the -1 before the index arrives. The same cause is left on Move up and Move down (O-9),
  where no such step comes between.
* E-29 O-6 is fixed in `Nav::go`, the one place every caller goes through, and only for the route `categories`
  (D51): another route given new params still replaces its page (the game page, for one).
* E-30 O-5's order is the one the finding proposed: tags and categories by name in the natural order
  (`lco_base::natural_cmp`, the body of `LCO_NAT`, the Categories page's order, 6.3), then id; statuses by their
  place, then key (Manage > Statuses lists them by `sort`, and Move up and Move down change it). Manage > Tags itself
  lists by `name_fold` (`crates/lco-state/src/organize.rs:576`), so names with numbers can stand in another order
  there ("Tag 10" before "Tag 9"); not changed here (data's code).
* E-31 `e2e_status_editor` keeps the click on "Shelved" (E-23): with O-5 fixed a pad path would work, but on the parent
  build it would pass or fail by chance, so it could not be shown to fail; U2 tests the order. The submenu is opened
  by pad events, so the O-7 path is the one a pad takes.
* E-32 `e2e_lutris_prune_simulation` runs Lutris's prune alone, the case of 12.2 and of the finding, and does not keep
  the favourite as a second case (the finding allowed either): with the favourite in the same cue the load changes a
  game, and the script would not show that a load without a changed game is reconciled.

### Files outside the row's own (`tests/e2e/phase4/*`)

* ui, `crates/lco-ui/src/hub.rs`: the `game.status` arm (O-7) and `set_library` (E-4); `hub_rules.rs`: the two
  order helpers and `value_choices` (O-5), `rules_chain_finish` (O-8); `hub_manage.rs`: `manage_add`, the clamp of
  `manage_fill` (O-3) and `game_status_rows` (O-5); `api/nav.rs`: `go` and a test (O-6); `hub_tests_org.rs` and
  `hub_tests_m2.rs`: six tests; `e2e.rs`: the letter `T`.
* theme-base, `themes/base/screens/picker.slint` and the same file of `_probe-handheld`, `_probe-orbit`,
  `_probe-flow` and `_probe-blades`: `changed owner` (O-2).
* themes, `crates/lco-themes/tests/theme_base.rs`: two tests on base and the probes (O-2, O-3).
* lead (acting as the lead, as review fixers do): `themes/lco/api.slint`, the doc lines of `Picker.selected` and
  `Manage.selected` (no signature changed), and `docs/themes/api-reference.md` regenerated from it
  (`scripts/gen-theme-api-doc.py`; its `--check`, a step of `make check`, passes). Contract note 13.
* `docs/phase4/e2e.md` (this section and the marked corrections above) and `docs/phase4/record.md` (the block "Added
  by e2e" and one line).

`cargo fmt --check` and clippy pass (in `make check`, Suite). The full `cargo test -p lco-ui` passed (920 passed, 3
ignored; the app tests 9 passed) and the full `cargo test -p lco-themes` passed (the `probe.rs` part alone took 495 s),
both after the fixes and before the record commits.

### For the final round

* L3: the physical keyboard's F10, Shift+F10, Menu key and a held Return at the confirmation window (unchanged from
  step 1).
* The caret inside the text box with a long launch-options line on the real screen (unchanged, E-8).
* L3: a real mouse hover: the runner glyph follows the pointer (unchanged from step 2).
* L3: the game menu's Status row with a real pad: A opens the submenu (O-7 is fixed), its rows are in the order of
  Manage > Statuses (O-5), and a row sets the status.

All four are in record.md's block "Added by e2e".

### Open items

* O-9 (ui, themes; found in verification 1 by reading the code, not run, not fixed): Move up or Move down from an
  organizer row's menu moves the focus with the row only when the new index differs from the last `Manage.selected`
  the app set. `manage_move`'s result names the row (`focus_row`) and `manage_focus_after` sets its new index
  (`crates/lco-ui/src/hub_manage.rs:939` and `:1029`), and `ManageList` moves its focus only on `changed
  selected` (`themes/lco/widgets-organize.slint:297`); the user's Up and Down move the theme's own `current` and do
  not change `Manage.selected`. Example: on Statuses the app last named index 0; the user goes Down to the second
  row and moves it up; its new index is 0 again, nothing changes, and the focus stays on the second place, which now
  holds the other status. A Rename names no row at all (`manage_commit`'s rename branch, `hub_manage.rs:514-545`),
  so if the list is in name order a renamed tag can leave the focus; not checked. Same cause as O-3. Two ways: the
  app sets `Manage.selected` to the row whose menu opens (`manage_edit`, where the theme's focus is), so the moved
  row's index is always a change; or a focus counter in `Manage` (an API change for the lead and every theme).
* O-1 (ui) of step 1 and O-4 (theme-base) of step 2 are unchanged.

### Contract notes (exact text for the owners)

13. lead (done here as the acting lead): `themes/lco/api.slint` now says, for `Picker.selected`, "the row the list
    opens on and follows while open; a new owner while the layer is open (the next picker of a chain) is a new list
    that starts on it too", and for `Manage.selected`, "the selected row, an index of items (a New row is not counted;
    -1 is the New row, named while a new item's name is asked); a theme moves its focus there when the value
    changes". For the spec: in 6.10, after "The field, operator and value pickers are one edit: ... (D58,
    `ui_rules_chain_cancel`)." add "Each picker of the chain is a new `Picker.owner` with `Picker.selected` naming its
    first row; a theme starts the new list on that row, not on the row of the step before (e2e row O-2)."; in 6.12
    step 4, after "the page focuses the new row" add "(while the name is asked `Manage.selected` is -1, the New row,
    so the new row's index is always a change; e2e row O-3)". The API draft `docs/phase4-api-1.2.slint.txt` (revision
    3) is not changed.
14. theme-base: contract note 4 above is corrected (the `Key.F10` checks are live for Ctrl+F10 and Alt+F10; remove
    them only with a test; keep the Tab half of the README line).
15. ui: O-9 above (Move up and Move down, and maybe Rename, leave the focus where the theme had it).

### Suite (2026-11-27)

| Run | At | Result |
|---|---|---|
| `make JOBS=3 e2e-phase4` (1) | dc98b26 | exit 0: 34 passed (the 33 scripts and the gate's `e2e_lib_fails_on_rc`), 0 failed, 549 s; `e2e_status_editor` among them |
| `make JOBS=3 e2e-phase4` (2) | dc98b26 | exit 0: 34 passed, 0 failed, 548 s |
| `make JOBS=3 golden` | dc98b26 | exit 0 (1931 s), 129 PASS lines; no picture changed (`git status` clean after it) |
| `make JOBS=3 golden-real` | dc98b26 | exit 0 (238 s) |
| `make JOBS=3 check-partial MERGE=e2e` (1) | dc98b26 | stopped by me after its `check` step failed: `cargo fmt --check` on one assert of this verification's test `the_status_submenu_and_the_value_pickers_keep_a_fixed_order` (`hub_tests_org.rs:1510`), so clippy and the tests of `check` did not run. Fixed in 6fd11b3 (format only); clippy `-D warnings` (also with `--features e2e`) passed before run 2 |
| `make JOBS=3 check-partial MERGE=e2e` (2), `LCO_E2E_BIN` = a copy of the e2e build made after `make build` (contract note 7) | 6fd11b3 | exit 2 (3363 s). `check` green (915 s; the workspace's `cargo test`: 2220 passed, 0 failed, 21 ignored), `lint-partial` green (75 s, 17 scripts, 34 PASS lines), `helper-test` green (44 s, 65 tests). `merge-ids` red (2329 s): 583 ok, 6 failed, 17 matched no test, 0 not measured. Failed: `lint_test_ids` (620 required ids, 603 have a test; the 17 without are step 1's `ui_*` list, not this row's; no other failure) and the five ignored `core-readback` ids of contract note 8. All 34 e2e ids ok, `e2e_status_editor` included (step 2: 7 failed) |

So `make e2e-phase4` is green twice in a row, and check-partial is red only on ids that are not this row's (contract
notes 7 and 8 still stand). The e2e-phase4 and golden runs were at dc98b26; 6fd11b3 after it changes only the format of
a unit test.

User data and Lutris data: the file lists of the four lutris-console folders of the real home are the same at the
start and the end of this verification (`user-data-start.txt`, `user-data-end.txt` in the scratch folder); the real
`pga.db` kept its size (135168) and time (1795710700); `~/.config/lutris` never existed. Every app run used a fixture
HOME through `run-hidden.sh`; every process this verification started was stopped by its PID or process group, and none
is left.
