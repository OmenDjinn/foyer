> Historical: describes the old Hub host and themes deleted 2026-12-19; copy in ~/Documents/Foyer-shelved-themes-reference

# Phase 4 ui row, M1 step 1: the confirmation layer

Spec 12.1 M1 (ui), 4.4, 7.1 (D34, D67, D69), 12.6. Branch `phase4-ui` (worktree `.worktrees/p4-ui`), on top
of af53271 (the lead's spike merge). Label p4-ui-m1-s1, 2026-11-24. No merge was needed. Only hidden runs; no
input reached the real session.

Commits, all "p4 ui-m1: ...":

| Commit | What |
|---|---|
| 94bce40 | `ConfirmScreen` in `host.slint` and `ThemeHost` in `host.rs`: rows, two clickable buttons, the style, the toast below the box |
| 8bbd9a6 | the layer itself: `confirm.rs`, `hub_confirm.rs`, `hostkeys.rs`, `Hub::host_key`, rules (a) to (e), 12.6 changes |
| abef69b | the tests of section 10, the panic chord in the adapter, extension actions in the app's window, `extensions.sh` run 0 |
| 5f4162d and the next | this record and the line in [record.md](record.md) |

## What was built, by spec section

**4.4 "What counts as a real confirmation" (D67).** The hub owns the window: `Hub.confirm: Option<Confirm>`
(`crates/lco-ui/src/confirm.rs`), opened by `Hub::ask_confirm(Request, Pending)` (`hub_confirm.rs`). The host only
draws it and reports clicks and the wheel (`ThemeHost::show_confirm`, `update_confirm`, `hide_confirm`,
`cancel_confirm`, `set_confirm_input`; `confirm_open`, `confirm_text`, `confirm_view` for tests and `--script`).
`ConfirmScreen` (`host.slint`) has a full-window scrim, rows (key, old, new, tone) in a clipped area driven by
Rust (`row-top`), a detail line for the focused row (a `Flickable`), Cancel then the action, a hint line, and
`accessible-label: "Confirm button: <label>"` on both buttons. Its `FocusScope` takes every key and answers
nothing. The compiled error toast is now declared before the box, so it draws below it.

**4.4 "Host input sources" (D67).** `crates/lco-ui/src/hostkeys.rs`: the winit observer (`observe_key`, filled
by the closure in `main.rs`), the router sink (`router_event`) and the test seam (`deliver_typed`, installed by
`app::build` through `install_testkit`) all call `Hub::host_key(HostKey { key, device, repeat, at })`. While the
window is open `host_key` returns true and the key (press, repeat, release; IME on winit) is swallowed. Menu,
F10 and Shift+F10 become one `Key.Menu` press (`normalise_menu`); Ctrl+F10 and Alt+F10 pass. The keyboard panic
chord (Ctrl+Alt+Shift+F12) is checked first in `observe_key`, so an open window never swallows it.

**4.4 answer rules.** (a) Cancel is focused first; a focus move needs a fresh press and is ignored in the first
guard after the open. (b) Accept is a non-repeat key at least one guard after the open and after the last
direction input. (c) A click answers when its press began on that button at least 2x guard after the open and
the pointer was seen moving onto it first (`Confirm::pointer`). (d) `AcceptGate`: a theme-called window opens
only after an accept press since the last close (the counter is saved at close; a swallowed key never counts;
the pad's A counts on its press through the router hook; a non-repeat Menu on `props-rows`/`props-pages`
counts); `overwritten-resave` is exempt (`ConfirmKind::system_raised`); the first refused command-like
`Forms.save` after a close shows "Press A on the Save row" once. (e) One window at a time: "Answer the question
on screen first". The guard is `Deps::dialog_min_shown`: `dialog_guard(script)` in `main.rs` gives 300 ms
(`hub::DIALOG_MIN_SHOWN`), zero in `--script` runs. The action stays disabled until the last row was on screen.
Rows are escaped (`\n`, `\t`, `\u{..}`, bidi and zero-width characters) and cut at 300 characters with "...".
The panic chord, safe mode, a theme swap and a reload close the window as Cancel; theme calls that would swap,
reload or restyle the theme are refused while it is open.

**4.4 / 7.1 `ConfirmKind`.** One enum with the 17 kinds of 7.1 (`ConfirmKind::ALL`, `id()`, `danger()`,
`system_raised()`).

**4.4 `[confirm]` style.** `lco_themes::host::confirm_style(Option<&serde_json::Value>)` returns the clamped style
and the reasons (text/background contrast at least 4.5, accent and danger at least 3 against the background,
danger not equal to accent, font size 21.6 to 40, radius 0 to 24); `ThemeHost::set_confirm_style` draws it.
**Not wired at theme load** (the manifest is themekit's): see open items.

**12.6 behaviour changes.** `Library.rename-collection(id)` opens the text entry (owner `rename:<id>`);
`Library.delete-collection(id)` opens the app's window "Delete category <name>?" (accepting logs it and says
"Deleting a category is not available in this version": the writer is M2); `Forms.save()` with a dirty row of
kind `path` or `command` opens "Save these settings?" with the rows and writes nothing until Save. An extension
action that asks is now always asked in the app's window (before: a non-command action used the theme's
`Dialog`), with the extension's words cleaned and cut to 300 characters and 6 lines (`ext_words`).

**7.1 the guard's answers (R1-5).** `dialog_answer` gates index 2 like 1 for the unsaved-changes guard
(`Pending::LeaveDirtyForm`); `ask_leave_guard` / `leave_guard_answer` carry Cancel 0, Save 1, Discard 2. The
triggers (Properties and rule-editor exits) are M2.

**snapshot.rs** sends keys through `testkit::key`.

## Tests (spec ids) and their status

All pass: `cargo test -p lco-ui -j 3` and with `--features e2e`. Each was shown to fail without its code by a
mutation run (scripts and logs in `~/Dev/sandbox/lco-p4/p4-ui-m1-s1/`: `mutate.py`, `mutate2.py`,
`mutations.json`, `mutations2.json`); the mutation that broke each is named.

| Id | Status | Fails when |
|---|---|---|
| `confirm_key_unit_repeat` | pass | a repeat answers |
| `confirm_key_unit_299ms` | pass | no accept guard after the open |
| `confirm_key_unit_300ms` | pass | an accept at exactly 300 ms is ignored |
| `confirm_key_unit_focus` | pass | no focus-move window |
| `confirm_key_unit_device` | pass | a repeat moves the focus |
| `confirm_key_unit_held_direction` | pass | no direction recency |
| `confirm_key_unit_rule_d_counts_presses_only` | pass | the gate always open |
| `confirm_key_unit_action_needs_scroll` | pass | the action always enabled |
| `confirm_key_unit_click_rule_c` | pass | no click minimum; no move needed |
| `confirm_key_unit_guard_values_derive_from_one` | pass | rule (c) at 3x |
| `ui_confirm_guard_default_is_300` | pass | the guard 250 ms; rule (c) at 3x; a script run keeps the guard |
| `ui_confirm_script_mode_zero_guard` | pass | a script run keeps the guard; Forms.save never asks |
| `ui_command_confirm_theme_cannot_skip` | pass (pad and keyboard paths, plus the pointer control) | gate open; accept guard; repeat; no move needed; no focus-move window; Forms.save never asks; rule (e) off; a swallowed key counted after the close; Dialog.respond answers |
| `ui_consent_theme_cannot_skip` | pass (same) | gate open; accept guard; repeat; no move needed; rule (e) off; respond-consent answers; Dialog.respond answers |
| `ui_ext_remove_theme_cannot_skip` | pass (same) | gate open; accept guard; repeat; no move needed; rule (e) off; Dialog.respond answers |
| `ui_confirm_rule_d_pad_paths` | pass (with the Menu cases of (i) and the once-per-close toast of (ii)) | gate open; the toast every time; Menu on a props zone not counted |
| `ui_confirm_pointer_click` | pass | no click minimum; no press needed |
| `ui_confirm_rows_escaped_and_capped` | pass | rows not escaped; rows not cut |
| `ui_confirm_action_needs_scroll` | pass | the action always enabled; the wheel does nothing |
| `ui_dialog_long_diff` | pass | the wheel does nothing |
| `ui_confirm_style_clamped` | pass | font size not clamped |
| `ui_confirm_closed_by_safe_mode` | pass (chord, swap, reload) | safe mode leaves the hub window; a new instance keeps the window |
| `ui_confirm_panic_chord_still_fires` | pass | the chord checked after the window |
| `ui_menu_key_normalise` | pass | F10 is not Menu |
| `ui_ext_action_confirm_text` | pass | the action asked in the theme's Dialog; the words not cut |
| `ui_api11_delete_collection_asks` | pass | delete-collection does nothing |
| `ui_api11_rename_collection_opens_text_entry` | pass | rename-collection does nothing |
| `ui_api11_forms_save_command_asks` | pass | Forms.save never asks |
| `ui_api11_dialog_respond_ignored_for_host_confirm` | pass (pin) | Dialog.respond answers the app window |
| `ui_api11_respond_consent_ignored` | pass (pin) | respond-consent answers |
| `ui_api11_set_enabled_opens_consent` | pass (pin) | set-enabled skips consent |
| `ui_api11_moved_dialogs_not_sent_to_theme` | pass | the action asked in the theme's Dialog |
| `ui_guard_answer_map` | pass | Discard not gated; Forms.save never asks |
| `confirm_rows_escape_and_cut`, `confirm_kinds_are_the_list_of_7_1` (unit, no spec id) | pass | rows not escaped or cut; a kind missing |
| engine3 (themekit's file): `keys_sent_to_the_window_never_answer_it`, `the_buttons_report_pointer_events_to_the_owner`, `a_new_theme_instance_closes_the_window_as_cancel`, `a_theme_that_takes_the_focus_back_gets_no_key` | pass | a new instance keeps the window; the buttons do not say which one moved; the window never takes the focus (the two key tests). A `FocusScope` that rejects keys did not break them: a rejected key goes to the window's parents, never to the theme |

**Not built in this step (deferred, with the reason):**

| Id | Why | Who / when |
|---|---|---|
| `ui_delete_confirm_theme_cannot_skip` | needs category tabs in `Library.tabs`, the tag, status, preset and playlist stores and Properties "Restore previous"; none exist in M1 | ui, M2 |
| `ui_command_confirm_*` (Properties keys), `ui_command_confirm_no_schema_type`, `ui_command_gate_from_schema` | the Properties form and the D68 schema gate | ui, M2 (with the lutris row's schemas) |
| `ui_overwritten_*`, `ui_delete_window_counts_users` | the 4.5 file tick and the category writer | ui, M2 |
| ~~`ui_confirm_hostile_double_click`~~ | built in verification 3 (spec-3, below): the reason given here did not hold, since `host.slint` is this row's file and the window can say where it drew its buttons (`ThemeHost::confirm_rect`) | done |
| `e2e_confirm_real_keyboard`, `e2e_confirm_guard_real` | the script commands `guard real` and `wait confirm-armed` are not built | ui/e2e, M3 |
| golden `confirm-over-hostile` | needs `themes/_test-hostile` | theme-base / e2e |

## Suite (at abef69b, logs in `~/Dev/sandbox/lco-p4/p4-ui-m1-s1/`)

| Command | Result |
|---|---|
| `cargo test -p lco-ui -j 3` | 634 passed, 0 failed, 3 ignored |
| `cargo test -p lco-ui -j 3 --features e2e` | 634 passed, 0 failed, 3 ignored |
| `cargo test -p lco-themes --test engine3` | 32 passed |
| `cargo clippy -p lco-ui --all-targets -- -D warnings` | clean |
| `cargo fmt -p lco-ui -- --check` | clean |
| `make e2e` (hidden) | E2E PASS |
| `make e2e-focus` (hidden) | FOCUS E2E PASS (the keyboard chord through the new adapter) |
| `make e2e-startup` (hidden) | STARTUP E2E PASS |
| `make e2e-ext` (hidden) | EXTENSIONS E2E PASS, HOSTILE EXTENSION E2E PASS |

Not run: `e2e-library`, `e2e-themes`, `golden-real` (not in this step's suite; `golden-real` may need a re-bless
of shots that show the window, which this row may not do).

## Decisions

- The hub owns the window and its rules; the host draws and reports (D67). A close the host makes itself (safe
  mode, a new theme instance) reaches the hub through the done callback with a serial, and `sync_confirm` at each
  `host_key` and `ask_confirm` catches a missed one.
- Rule (d) counter: the router's accept hook runs before its tap, so the pad's A that answers a window is counted
  before the close and the saved counter includes it; the observer and the test seam never count a key the
  window swallowed. Either way the press that closed a window never opens the next one.
- An extension action that asks always uses the app's window (7.1 and D69 list "every extension action that
  asks"); the theme `Dialog` is no longer used for it. `extension_actions_reach_the_menus_...` (hub.rs) was
  updated to read `host_pending` and to give each next window an accept press.
- The refused-save toast is also logged as the event "toast Press A on the Save row", so its once-per-close rule
  is testable.
- `ui_api11_delete_collection_asks` and `..._rename_...` push a category tab into `Library.tabs` by hand, because
  phase 3 lists no category tabs (M2 adds them).
- The ui tests build the whole app (`app::build`) in safe mode, then show the case's theme, so no shipped theme is
  compiled per test; keys go through the router (pad) and `testkit::key` (keyboard); clicks through the window's
  `confirm-pointer` callback.

## Deviations, with the reason

- `themes/_test-hostile` (theme-base's row) is not on this branch: the tests write the hostile theme of 4.4 into a
  temp user theme folder (`HOSTILE` in `hub_confirm_tests.rs`). It does everything 4.4 lists except assigning
  `Dialog.*` and `Nav.layer`: those are `in` properties of the API, which a theme cannot assign. Switch to
  `themes/_test-hostile` when it lands.
- The pointer cases enter at the window's `confirm-pointer` callback (what the compiled `TouchArea`s report), not
  by dispatching pointer events at the button positions; engine3's
  `the_buttons_report_pointer_events_to_the_owner` covers the `TouchArea` to callback part with real dispatched
  events.
- `ui_confirm_rule_d_pad_paths`: the case "X on a command-like row, then Menu" uses a test form with a `path` row
  and `Nav.zone` set to `props-rows`, since the Properties form is M2.
- `tests/e2e/extensions.sh` run 0: Remove (F3) right after the consent answer now gives no window (rule (d): the
  A that answered does not count and F3 is not an accept press). The script now checks that refusal (`expect log
  confirm ext-remove refused: no accept press`), then opens the Extensions screen again (an accept press) before
  Remove. `make e2e-ext` passes with it.

## Reuse

Slint 1.19 `TouchArea.pointer-event` and `clicked`, `Flickable`, `ComponentContainer`; the testing backend's mock
time (`lco_themes::headless::advance`). In the repo: phase 3's `ask_host`/`host_pending`, `host_accepts` and
`note_accept`, the router's `accept` hook, the spike's `testkit` seam and `BuildOpts.test_dirs`,
`lco_ext::consent::clean_display`, `lco_themes::panic::keyboard_combo`. Nothing new from outside.

## Contract notes (exact text for the lead's files)

See the StructuredOutput of label p4-ui-m1-s1; summary: `api.slint` comments of `Library.rename-collection`,
`Library.delete-collection`, `Forms.save` and `Dialog.respond`, the same lines in the change list of `docs/api.md`,
and a spec question on rule (d) for kinds other than Save.

## For the final round

- A physical keyboard and mouse on the app's window (L3): keys reach `host_key` through the winit observer, a
  real click answers after 600 ms with a move first (`e2e_confirm_real_keyboard` covers the nested compositor
  in M3).
- How the window looks over a real theme (style, rows, scroll), until the golden `confirm-over-hostile` exists.
- Ask whether a silent refusal (logged only) is right for Remove and the extension questions right after
  another window closed (see open items).

## Open items

- `[confirm]` is not read at theme load: themekit should call
  `host.set_confirm_style(&lco_themes::host::confirm_style(raw.get("confirm")).0)` and log the reasons.
- Rule (d) refuses every theme-called kind without a word except Save; a user who answers the consent window and
  presses Y (Remove) at once sees nothing happen. The spec gives a toast only for Save; a text for the others is
  the lead's call.
- The category delete and rename writers (lutris row) are wired in M2; until then an accepted delete says it is
  not available, and a committed text entry with owner `rename:<id>` is not handled yet (nothing is renamed).
- `ui_confirm_hostile_double_click` and the other deferred ids above.


# Phase 4 ui row, M1 step 2: e2e commands, identity off the UI thread, start-up, host-state, keyed lists, refocus

Spec 12.1 (ui row), 10.2, 9, 3.7, 4.9, 7.1, 6.0 (D82), 2.x r22-AW-2, r24-HX-5, r21-HB-3, r13-XW-3, r21-HB-2. Branch
`phase4-ui` (worktree `.worktrees/p4-ui`), on top of step 1 (2fc73e3). Label p4-ui-m1-s2, 2026-11-24. No merge was
needed. Only hidden runs (`tests/bench/run-hidden.sh`, nested KWin); no input reached the real session, no uinput
device was made.

Commits, all "p4 ui-m1: ...":

| Commit | What |
|---|---|
| fad1db8 | e2e commands: pad verbs, `guard real`, `wait confirm-armed`, `expect sections`, `pointer tile` |
| bbfc1b9 | the identity scan on a worker (`make_identity` off the UI thread, `uithread::mark_ui`), keys remapped when the state.db keys arrive, Play waits for them |
| 93151ba | the pad reader in every mode with a window; the demo fallback reads the real library again every 2 s |
| 3ca5617 | `Extensions.host-state` and `host-note`; the state.db outcome read on the worker |
| a6f527d | `ApiHost::set_keyed_list`, keyed game lists, one persistent games model per section |
| 1d1188e | `Hub::refocus` (D82) in `hub_organize.rs`; the unsaved-changes guard moved to `hub_properties.rs` |
| this commit | this record and the line in [record.md](record.md) |

## What was built, by spec section

**10.2 e2e commands (`crates/lco-ui/src/e2e.rs`).** `pad start|accept|back|up|down|left|right|pageup|pagedown|search|secondary`
(`pad_verb`): one pad button through the real input router (`crate::pad`), queued like a key with the key gap; a
direction is a press and a release; `start` is a Held press, the Start tap and a Held release (see deviations).
`guard real` sets the shipped guard (`hub::DIALOG_MIN_SHOWN`, 300 ms) for the rest of a `--script` run
(`Hub::set_dialog_guard`). `wait confirm-armed` (also `expect`) holds when the app's window is open and an accept now
answers it (`Confirm::armed`: age past every guard of rules (a) to (c), no direction too recent, the focused button
can answer; `Hub::confirm_armed`). `expect sections N` counts `Library.groups`. `pointer tile N [click|rclick|move]`
clicks the centre of the drawn element labelled `Tile: <name>` of `Library.games[N]`, the n-th one when earlier
games share the name (`tile_target`, `drawn::nth_centre`). `pointer click|rclick|move|press|release X Y`,
`pointer label`, `expect drawn|nodrawn` and `wait drawn` came with the spike and are unchanged. Hidden proof
(scratch `cmds.sh`, synthetic fixture, the repo's example extension staged in the fixture's user folder and never
allowed): `pad start` opens the menu with device pad, `pad back` closes it, `pad right`/`pad left` move and return
the focus, `guard real` then the consent window: an A right after it opened is ignored, `wait confirm-armed`, then
A answers: CMDS PASS. Negative control without `guard real`: the early A answers and the script fails as expected.

**9 `--version` `+e2e`.** `version_line(e2e)` (spike) prints `lutris-console 0.1.0+e2e` for the `e2e` build and
`lutris-console 0.1.0` otherwise; both checked on the built binaries in this step.

**9 / r21-HB-3, r24-HX-5, 3.7: the identity off the UI thread.** `crates/lco-ui/src/uithread.rs`: `mark_ui()` (called
in `main()` before the backend is chosen) and `is_ui()`. `Hub::make_identity(IdentityJob) -> Option<StateScan>`
(`hub_ext.rs`) is an associated function that runs on a worker; a debug build panics when it runs on the marked
thread. `request_identity` (library load, reload, host attach) bumps a sequence and runs the job through `bg`;
`apply_identity(seq, scan, panicked)` drops a stale result, keeps the keys on a failure, and otherwise remaps every
key the hub holds by key (`remap_keys`: launches, slow/steam guards, sessions and their refs, started, stopped,
flag writes in flight, the menu key, the extension caches, the alias table) from the interim fingerprint keys to
the state.db keys; the selection is by id. A reused id whose key changed is another game: its art and selection do
not carry over (`forget_other_games`). Until the first keys arrive a Play waits (event "play waits for the
identity", toast "Starting up... <name> starts in a moment") and starts when they arrive, or after `IDENT_WAIT_MAX`
(10 s) with the keys there are. A flag write that lands after a remap finds its game through `key_alias`.

**4.9 / r22-AW-2: start-up.** `main.rs`: `services_for(fake, has_paths)` gives the pad reader in every mode with a
window (demo fallback, `--fake`, `--script`), the tracker and the reload only with real data, and the real-load
retry only for the fallback (`--fake` stays demo). The fallback's notice is sticky (an About row and the notice
slot) and ends "Trying again every 2 seconds."; `start_real_retry` reads the real library on a worker every 2 s
(`LIBRARY_POLL`), and `adopt_world` hands it to `Hub::adopt_real_world` (Lutris paths and the real deps, the
notice dropped, "real library loaded", toast "Lutris data loaded. Restart the console to use your extensions and
save settings"), then starts the tracker and the reload. A `--script` run keeps its fixture launch guard on the
adopted world. Hidden proof (scratch `retry.sh`): a fixture whose Lutris folder is missing starts on demo games,
the folder is copied in, the next tick loads the 9 fixture games, the toast shows and the log says "pad reader
started": RETRY PASS.

**3.7 / 7.1: `Extensions.host-state` and `host-note`.** `Hub::note_host_state(state, note)` keeps the worst state
(`off` > `read-only` > `recovered` > `on`) and joins each note once; the attach reads the state.db outcomes on the
worker (`state_outcomes`) and each outcome with a notice sets `recovered` or `read-only` with the notice text, which
now names the folder of the file ("<file> in <folder>"); a host that cannot start sets `off` with "Extensions are
off: <error>"; a run with no host (only `--fake`, which `ext_paths_for` gives no host paths) says "Extensions are
off in this run (demo mode)." (`host_absent`). The demo fallback is not such a run: it gets a throw-away host under
the run's scratch folder (`HostPaths::under(scratch)`, or the fixture's folders when sandboxed), so its
`host-state` is that host's own (`on` unless its state.db says otherwise). The restore notice is sticky (until dismissed), and the Extensions screen keeps the line.

**9 / 7.1: keyed list pushes and section models (`crates/lco-ui/src/api/keyed.rs`, `host.rs`).** `patch_keyed`: rows
matched by key; a removal is one `remove`, a new row one `insert`, a changed row one `set_row_data`, one moved row a
`remove` plus an `insert`, a reorder or a list of mostly new rows one `set_vec` (counted in `list_resets()` when the
model had rows and gets rows); a key listed twice falls back to the index patch. `ApiHost::set_keyed_list(global,
prop, rows, key_of)` is the general form (used for `Library.tabs` and `Library.collections`, keyed by id);
`set_games` patches by `Game.key`; `set_sections` matches sections by `Section.id` and keeps one
`Rc<VecModel<Value>>` per section (`SectionModel { header, games, model }`): the games are patched by key inside
it, the outer row is written only when a header field changed, its `games` field is the same `ModelRc` every time,
and `patch_game` patches the section models and never writes the outer list. `ListCounts { writes, inner_writes,
resets }` per list (`list_counts`, `all_list_counts`).

**6.0 / D82: `Hub::refocus` (`crates/lco-ui/src/hub_organize.rs`).** Runs in `rebuild` before anything is pushed, on
the library, collection and hidden routes: the focused game stays when it is still listed; else the game now at
its old index; past the end the last game; an empty view gives `selected-index` 0, nothing selected and
`Nav.zone = "empty"` (written to the instance only, `ApiHost::set_theme_owned`, never replayed), and the zone goes
back to `grid` when games come back while the theme has not written another zone. In a grouped view the rule runs
inside the section, then the next section's first game, then the previous section's last game. The new focus is
also written to the nav memory, so a return lands there. Hide in a game list no longer clears the selection
(`apply_flag`): the refocus picks the neighbour, not the first Home game. `Library.select-in(section, key)` is
handled (`Hub::select_in`: the section is kept in `Library.selected-section`).

**12.1: `hub_organize.rs` and `hub_properties.rs`.** Both are children of `hub` declared with `#[path]`.
`hub_organize.rs` holds the refocus rule; `hub_properties.rs` holds the unsaved-changes guard of 7.1 / D83
(`ask_leave_guard`, `leave_guard_answer`, `do_leave`, moved from `hub_confirm.rs` unchanged). `hub.rs` was not split.

## Tests (spec ids) and their status

All pass: `cargo test -p lco-ui -j 3` and with `--features e2e`. Each was shown to fail by a mutation run (scratch
`~/Dev/sandbox/lco-p4/p4-ui-m1-s2/`: `mutate.py`, `mutate.log`, `mutations.json`); the mutation that
broke each is named.

| Id | Status | Fails when |
|---|---|---|
| `ui_e2e_pad_verbs_map` | pass | `pad start` is a lone Start; `pad up` sends Down |
| `ui_identity_off_ui_thread` | pass | the scan may run on the UI thread (the assert off); the scan runs on the UI thread |
| `ui_never_blocks_on_locked_db` | pass | the scan runs on the UI thread |
| `ui_keys_remapped_at_identity_arrival` | pass | the keys are not remapped at the identity's arrival |
| `app_demo_pad_reader_started` | pass | the pad reader only with real data; the fallback never retries |
| `app_fallback_retries_real_load` | pass | the adopted library is not taken |
| `ui_ext_host_off_banner` | pass | a host that cannot start leaves `host-state` on |
| `ui_state_restore_notice_durable` | pass | the restore notice is not kept on the Extensions screen; the notice is a timed toast |
| `ui_group_model_stability` | pass | every keyed patch replaces the rows; sections get a new games model on every push |
| `ui_models_not_reset_100_presses` | pass | the same two |
| `ui_focus_after_hide_in_all` | pass | no refocus; the next game is the previous one |
| `ui_focus_after_tab_switch_fewer_games` | pass | no refocus |
| `ui_focus_empty_view_has_zone_empty` | pass | no refocus; the empty view leaves the zone |
| `guard_real_restores_the_shipped_guard_and_armed_says_when_a_accept_answers` (no spec id) | pass | `guard real` sets no guard |
| `armed_means_the_next_accept_answers` (no spec id) | pass | armed ignores the direction recency |
| `a_play_that_waits_too_long_launches_with_the_keys_there_are` (no spec id) | pass | Play does not wait for the identity |
| `pointer_tile_names_the_nth_game_and_counts_its_namesakes` (no spec id) | pass | earlier namesakes not counted (mutations2.json) |
| `removal_change_and_one_move_cost_one_two_and_two_writes` (no spec id) | pass | no single move (mutations2.json) |
| `the_grouped_rule_runs_inside_the_section_then_the_next_then_the_previous` (no spec id) | pass | the grouped refocus skips the next section (mutations2.json) |
| `version_line_says_e2e_only_for_a_testing_build` (the spike's, proved again) | pass | `--version` without `+e2e` (mutations2.json) |
| `an_insert_at_the_front_is_one_write_not_a_rewrite_of_every_row`, `a_sort_or_a_view_change_is_one_set_vec`, `a_key_listed_twice_asks_for_the_index_patch`, `random_edits_always_end_with_the_new_rows` (3000 random edits end in the new rows), `a_sort_inside_a_group_is_one_reset_of_that_groups_model_only`, `games_lists_follow_the_key_an_insert_at_the_front_is_one_write`, `the_flat_rule_next_then_previous_then_empty`, `only_the_marked_thread_is_the_ui_thread` (unit, no spec id) | pass | not mutated one by one (their code is the code of the mutations above) |

**Not built in this step:**

| Id | Why | Who / when |
|---|---|---|
| `ui_selection_uses_cached_gate` | `ext_on_select` still asks `host.game_metadata` (with the state db) on the UI thread when metadata sources exist; the cached gate needs the ext row's async answer API | ui with ext, M2 |
| `ui_focus_after_remove_from_category`, `ui_focus_after_preset_apply` | Remove from category and presets are M2; `Hub::refocus` already serves them (one place) | ui, M2 |
| `ui_grid_a_on_empty_does_nothing`, `ui_zone_keys_table`, `ui_empty_zone_clear_filters`, `ui_menu_empty_never_opens`, `hints_follow_zone_write` | the zone table (`ZONE_KEYS`) and the hints rework of 6.0 | ui, M2 |
| `ui_group_set_field_focus` | grouping by any field is the rules row's; `select-in` is handled here | ui with rules, M2 |
| `bench_ui_apply_5000`, `bench_group_push` | bench cases of `bench.rs` run by `ui-bench.sh` (e2e-gate's) | ui, M3 |
| `ui_demo_fallback_writes_nothing` | needs the lutris row's `WritePolicy` | ui with lutris, M2 |
| `e2e_confirm_guard_real`, `e2e_confirm_real_keyboard` | the scripts are the e2e row's (`tests/e2e/phase4/*`); the commands they need exist | e2e, M3 |

## Suite (at 1d1188e, logs in `~/Dev/sandbox/lco-p4/p4-ui-m1-s2/`)

| Command | Result |
|---|---|
| `cargo test -p lco-ui -j 3` | 661 passed, 0 failed, 3 ignored (`full.log`) |
| `cargo test -p lco-ui -j 3 --features e2e` | 661 passed, 0 failed, 3 ignored (`full-e2e.log`) |
| `cargo clippy -p lco-ui --all-targets -- -D warnings` | clean, also with `--features e2e` (`clippy.log`, `clippy-e2e.log`) |
| `cargo fmt -p lco-ui -- --check` | clean |
| `make e2e` (hidden) | E2E PASS |
| `make e2e-focus` (hidden) | FOCUS E2E PASS |
| `make e2e-startup` (hidden) | STARTUP E2E PASS |
| `make nested-activate` (hidden) | all PASS, exit 0 |
| `make input-idle` (hidden) | INPUT IDLE PASS (its `sdl_smoke` build was made first with `-j 3`; the script's own build then had nothing to do) |
| scratch `cmds.sh` (hidden, e2e build) | CMDS PASS; without `guard real`: CMDS FAIL at `wait confirm-armed`, as it must |
| scratch `retry.sh` (hidden, e2e build) | RETRY PASS |
| `lutris-console --version` | `lutris-console 0.1.0+e2e` (e2e build), `lutris-console 0.1.0` (plain build) |

All make targets ran with `JOBS=3`. The real `~/.config/lutris` did not exist before or after; the real `pga.db`
kept its size and mtime (135168, 1795467432); the four lutris-console user folders are unchanged
(`user-data-start.txt`, `user-data-end.txt`).

## Decisions

- The identity scan has a sequence number: a reload during a scan makes the older result stale, so a late scan
  never overwrites newer keys. A failed or panicked scan keeps the interim keys and ends the Play wait.
- Play waits at most 10 s (`IDENT_WAIT_MAX`) for the first state.db keys, then launches with the keys there are
  (the interim key still names the game; only an extension cache is keyed wrong until the remap).
- `mark_ui`/`is_ui` live in `lco-ui` (`uithread.rs`); see contract notes for moving them where `lco-state` can use
  them.
- The demo fallback adopts the real library only (games, Lutris paths, launch, stop, flags); the extension host
  and the settings file stay as they were until a restart, and the toast says so.
- Keyed patching replaces the rows (`set_vec`) when more than half the rows change and more than two do, or when
  the order changed by more than one move: a sort or a tab change rebuilds the views once instead of writing every
  row.
- `Library.tabs` and `Library.collections` use `set_keyed_list`; the other plain lists keep the index patch (no
  change of behaviour for toasts and menus, whose delegates and goldens depend on it).
- `refocus` writes `Nav.zone = "empty"` itself (6.0 rule 3 says "the zone becomes empty"); the theme still owns the
  property: the write is not stored or replayed, and Rust gives the zone back (`grid`) only if the theme left it at
  `empty`.

## Deviations, with the reason

- `pad start` sends Held (start down), Start, Held (start up), not one `PadEvent::Start`: the router taps Menu only
  after it saw the Start press (`seen_press`), so a lone Start does nothing; this is what the reader sends.
  `ui_e2e_pad_verbs_map` checks each verb through a real `Router`.
- `pointer tile N` needs tiles labelled `Tile: <name>`; the base theme does not label them yet (theme-base, 7.3
  convention list). The command fails with a clear message until then; the unit test uses a test sheet.
- Grouped refocus ends at the previous section's last game where 6.0 says "then the strip": Rust cannot move a
  theme's focus to the tab strip; the theme's Up does.
- `ui_never_blocks_on_locked_db` holds `state.db` and `pga.db` with `BEGIN EXCLUSIVE` from a second connection in the
  test (the spec names `tests/e2e/lockdb.py`, e2e-gate's, for the e2e form).

## Reuse

Slint 1.19 `VecModel` (`insert`, `remove`, `set_row_data`, `set_vec`) and `ModelRc` pointer equality; the
interpreter's repeaters for the delegate counts; the testing backend. In the repo: step 1's `Rig` (whole app under
the testing backend), the spike's `drawn` helpers and `--script` runner, phase 3's `bg`/`Bg` worker channel,
`Identity::scan_state`, `lco_state::OpenOutcome`, `Nav.remember`/`remember_key`. Nothing new from outside.

## Contract notes (exact text for the lead's files)

See the StructuredOutput of label p4-ui-m1-s2; in short:

- Spec 9, the thread rule: `lco_core::thread::mark_ui()` becomes `lco_base::thread::mark_ui()` / `is_ui()`
  (`lco-state` depends on `lco-base` only, so `StateDb` cannot reach `lco-core`); "moves it to `lco-library`"
  becomes "moves it to a worker (`Hub::request_identity` runs `Hub::make_identity` through the hub's `bg`)".
  Until `lco-base` has `thread.rs` the ui copy is `crates/lco-ui/src/uithread.rs`.
- Spec 10.2: `pad start` sends `Held { start: true }`, `Start`, `Held { start: false }`.
- Spec 7.1 (the revision 3 theme bullet) and 7.3: base labels game tiles `Tile: <game name>` (read by `pointer tile N`).
- `api.slint` `Nav.zone` comment: Rust writes "empty" when a Library view empties (D82) and "grid" when games
  come back while the zone is still "empty"; it never keeps or replays these writes.

## For the final round

- With the user's real Lutris folder unreadable at start (rename it for a minute), the demo games show, the
  notice says "Trying again every 2 seconds", and putting the folder back loads the real games within 2 s.
- Press Play at once after the console starts: "Starting up..." shows and the game starts a moment later.
- Hide a game in the middle of All with a pad: the focus lands on the next game; hide the last game: the previous.

## Open items

- `ui_selection_uses_cached_gate` (above): the per-selection `game_metadata` call still runs on the UI thread when
  metadata sources exist.
- The adopted fallback world has no `WritePolicy` yet (lutris row); its flag writes use the real writer as before.
- The ids deferred above.

# Phase 4 ui row, M1 verification 1: the fixes (label p4-ui-m1-fix1)

Branch `phase4-ui`, worktree `.worktrees/p4-ui`, 2026-11-24. Each finding of verification 1 on this row is fixed
with a test that was run and seen to fail (on the code before the fix, or with the fix taken out for the run), or is
answered with evidence. Code commits `a4d0bfc` to `d3c0617`, then the record commit; no merge was made. Logs:
`~/Dev/sandbox/lco-p4/p4-ui-m1-fix1/` (the fail logs are named after the finding, `d1-before.log` is
defects-1, `s3-mutation.log` spec-3, and so on).

## Verification 1

| id | outcome | what changed | test |
|---|---|---|---|
| p4-ui-m1-v1-defects-1 | fixed, `a4d0bfc` | While the app's window is open the hub refuses every theme call that edits a form or a text entry (`edits_the_form`: the Forms edit calls and all of TextEntry), logged once per window and name as "theme call refused while the window is open: <name>". The window also keeps what it showed (`FormSnap`: owner, form, dirty rows; `Pending::FormSave(leave, shown)`), and Accept saves only when the form still equals it; otherwise nothing is saved, the event is "form save refused: the form changed under the window" and the toast says "The settings changed while the question was open. Nothing was saved; press Save again". | `ui_command_confirm_theme_cannot_skip` now runs `hostile_value_under_window` for the keyboard and the pad (theme `HOSTILE_EDIT` asks Save, then types `/tmp/evil` under the window: the value written is the one shown), and `a_save_refuses_when_the_form_changed_under_the_window`. Both failed before (`d1-before.log`: `/tmp/evil` was written). |
| p4-ui-m1-v1-defects-2 | fixed, `c3d60e5` | `Confirm::set_rows_fit` resets "the last row was seen" when the real fit first arrives (`fit_known`), and `sync_rows_fit` pushes the fit while it is not known yet, so the 8-row default can no longer enable the action when fewer rows fit. | `the_action_waits_for_the_last_row_in_a_small_window` (6 rows, 5 fit) and a new case in `confirm_key_unit_action_needs_scroll`; failed before (`d2-before.log`: "5 of 6 rows on screen") and with the reset taken out (`d2-mutation.log`). |
| p4-ui-m1-v1-defects-3 | fixed, `d3ae0ee` | The detail line is scrolled by Rust (r28-CA-6): its Flickable in `host.slint` is `interactive: false` with `content-y: -detail-y`; the host reports how far it can scroll and one line of it (`confirm_detail_metrics`); Down scrolls the detail first while more is below, Up scrolls it back first, PageUp and PageDown at the ends of the rows scroll it by 3 steps, and the wheel over it scrolls it (`ConfirmInput::DetailWheel`). A row whose detail is longer than the box must be read to its end before the action is enabled. Only rows that had the focus are counted (a row's detail is only on screen while it has the focus). | `a_long_detail_is_read_to_its_end_by_down_before_the_action` (unit) and `confirm_real_command_after_300_newlines` (the whole app under the testing backend, called from `ui_confirm_rows_escaped_and_capped`): fails with Down not scrolling the detail (`d3-mutation-a.log`) and with the read check taken out (`d3-mutation-b.log`). |
| p4-ui-m1-v1-defects-4 | fixed, `c1856ce` | Each identity job carries a sequence number; `request_identity` stores the newest in `Hub.ident_newest`, and `make_identity` checks it inside the same `with_state` lock that does the housekeeping and the scan, so an older scan that runs last writes nothing (the stale result was already dropped by `apply_identity`). | `an_older_identity_scan_that_runs_last_writes_nothing`; fails with the check taken out (`d4-mutation.log`). |
| p4-ui-m1-v1-defects-5 | fixed, `6e54426` (with spec-2) | See spec-2. | See spec-2. |
| p4-ui-m1-v1-defects-7 | fixed, `d3c0617` (with spec-4) | See spec-4. | See spec-4. |
| p4-ui-m1-v1-defects-8 | fixed, `7e79d7e` | `Hub::refocus` writes `Nav.zone` "empty" once when a view empties (`zone_emptied` holds the view), not on every rebuild, so a zone the theme wrote since stays; "grid" is still written when games come back while the zone is "empty"; a route away from the Library views forgets it. | `the_empty_zone_is_written_once_not_over_the_themes_zone`; failed before (`d8-before.log`: "empty" over the theme's "top"). |
| p4-ui-m1-v1-defects-10 | fixed, `a7a967d` | `Held` (one per adapter) shares the hub's "a window is open" flag (`Rc<Cell<bool>>`, set on open, cleared on answer and on cancel), so when the hub is busy (`try_borrow_mut` fails) a key is still swallowed while the window is open; the busy path normalises Menu and F10 the same way. | `a_key_never_slips_past_the_window_while_the_hub_is_busy`; fails when `confirm_open` answers false while the hub is busy, as the old fallback did (`d10-mutation.log`). |
| p4-ui-m1-v1-defects-11 | fixed, `0e612cc` and `33ea8b6` (with spec-13) | See spec-13. | See spec-13. |
| p4-ui-m1-v1-spec-1 | confirmed, hand-off (not re-blessed: this task may not) | `make golden-real` run hidden on this branch: seven shots 0 px, `ext-consent` FAIL, 214648 px differ (5.8227 %), `make-golden-real.log`. The cause is the D67 redraw of the window (`94bce40`: title colour, border, hint text, buttons). The detail-line change of `d3ae0ee` does not reach this shot: with the old detail block put back for one run, the render was byte for byte the same (`golden-real-olddetail.log`). The hand-off is in record.md, Open items. For whoever re-blesses: in the new render the consent text starts about 140 px under the title, with empty space between (no rows: the layout gives the space above the body extra height); look at that before blessing. | `make golden-real` (the gate step). |
| p4-ui-m1-v1-spec-2 | fixed, `6e54426` | The Menu/F10/Shift+F10 normaliser runs in `Hub::host_key`. `HostKey` has `ctrl` and `alt` (the observer fills them, the seam and the router pass false); `host_key` returns `HostOut::Taken` or `HostOut::Deliver(key)`, and the winit observer, the router sink and `testkit::key` (`deliver_typed`) deliver what it returns: Menu, F10 and Shift+F10 become one `Key.Menu` tap, their repeats nothing, Ctrl+F10 and Alt+F10 pass unchanged. Rule (d)(i) counts an in-process F10 on `props-rows` and `props-pages`. Spec 4.4's "the observer normalises" is now out of date (contract note). | `ui_menu_key_normalise` gains the seam, the router and the Ctrl/Alt cases; `ui_confirm_rule_d_pad_paths` and `rule_d_menu_on_a_props_zone` gain F10. They failed before (`s2-before.log`: the seam delivered raw F10, and F10 on props-rows did not count). |
| p4-ui-m1-v1-spec-3 | fixed, `0262ffc` | `ui_dialog_long_diff` follows 7.1: 30 rows, Down five times before any wheel (focus on row 5, the buttons still on Cancel, no scroll, the detail follows), then Right moves the button focus and not the rows, then the wheel scrolls the rows by 3 and row 5 stays focused. | The test itself; fails when Down does not move the rows (`s3-mutation.log`: "Down five times", 0 against 5). |
| p4-ui-m1-v1-spec-4 | fixed, `d3c0617` | `app_demo_pad_reader_started` and `app_fallback_retries_real_load` are integration tests in `crates/lco-ui/tests/app.rs` that start the built `lutris-console` hidden (`tests/bench/run-hidden.sh`, a fixture under `target/test-tmp` with the `.lco-fixture` marker, `lutris_bin = "/bin/true"`, a hand-made `pga.db`). The first runs the demo fallback, `--fake` and `--script` and reads the new log line "pad reader started"; the second starts with the Lutris folder missing, copies it in, and checks the 2 s retry loads it, the toast, the new log and event "tracker and library reload started", then adds a game to `pga.db` and waits for the reload to list it (new script command `wait library N`). The old helper tests are kept under true names: `every_mode_with_a_window_gets_the_pad_reader`, `adopt_world_replaces_the_demo_games_with_the_real_library`. | The two `app_*` tests: `services.pad && false` fails both; `services.retry_real && false`, and removing the tracker and reload start from the adopt path, fail the retry test (`app-mutation.log`, `app-mutation-retry.log`). |
| p4-ui-m1-v1-spec-7 | fixed, `679cc57` | `ui_guard_answer_map` covers both forms of 7.1 (R1-5): with Save on the buttons are Cancel 0, Save 1, Discard 2; with Save off, Cancel 0 and Discard 1. For each: no accept press, or earlier than 300 ms, does nothing; then each index does what 7.1 says (the guard leaves for Settings, so a carried-out leave shows). | The test; fails when index 1 of the two-button form is not Discard (`s7-mutation.log`). |
| p4-ui-m1-v1-spec-8 | fixed, `1329dd9` | New `the_scrim_keeps_pointer_events_from_the_hostile_theme`: the hostile theme's full-screen TouchArea marks a click and a wheel; a control run with the window closed shows the click reaches it, and with the window open neither a click nor a wheel behind the box does. | The test: removing the scrim fails the wheel case (`s8-mutation3.log`); the click case fails only when the box's FocusScope goes too, because that FocusScope also takes clicks (`s8-mutation.log`, `s8-mutation2.log`). |
| p4-ui-m1-v1-spec-12 | fixed, `d506361` | A tab switch through the strip follows D82: the hub rebuilds the list and moves the focus with `select_index` on the old index (clamped to the shorter list), and the nav memory remembers that index and key, in place of the first game. | `ui_focus_after_tab_switch_fewer_games` now expects index 1 and `favs[1]`, and the nav memory 1; it failed before (`s12-before.log`: index 0). |
| p4-ui-m1-v1-spec-13 | fixed, `0e612cc` and `33ea8b6` | `Identity::scan_state` fills `SourceRow.detail` with `lco_base::detail_suffix(&g.configpath)`; `lco-ui` depends on `lco-base`. Test fixtures whose config names had equal suffixes now use timestamped names (`identity.rs` in `0e612cc`, `eight_games` in `hub.rs` in `33ea8b6`). The `categories::snapshot` half of 12.1 waits for the lutris merge, as the spec says. | `the_scan_stores_the_config_name_suffix_as_the_witness`; failed before (`s13-before.log`: the whole name was stored). |
| p4-ui-m1-v1-spec-15 | fixed in this record | The step 2 text above said the demo fallback shows "Extensions are off in this run (demo mode)"; only `--fake` does. The line now says the fallback gets a throw-away host under the scratch folder and its own `host-state`. No code change: telling the user is not asked by the spec. | The existing `demo_and_test_worlds_never_get_the_real_state_paths` (app.rs) already asserts it: `--fake` gets no host paths, the demo fallback the scratch ones. |

Commits `0e612cc` and `d3ae0ee` do not pass the whole suite on their own: `many_ids_changing_owner_at_once_toast_and_delete_nothing`
failed there because of the `eight_games` fixture; `33ea8b6` fixes it.

## Suite (code at `d3c0617`, logs in `~/Dev/sandbox/lco-p4/p4-ui-m1-fix1/suite/`)

| step | result |
|---|---|
| `cargo test -p lco-ui -j 3` | 669 passed, 0 failed, 3 ignored (unit); `tests/app.rs` 2 passed (21 s, hidden) |
| `cargo test -p lco-ui -j 3 --features e2e` | 669 passed, 0 failed, 3 ignored; `tests/app.rs` 2 passed |
| `cargo clippy -p lco-ui --all-targets -- -D warnings` (and with `--features e2e`) | clean |
| `cargo fmt -p lco-ui -- --check` | clean |
| `cargo test -p lco-themes --test engine3` | 32 passed |
| `make e2e` (hidden) | E2E PASS |
| `make e2e-focus` (hidden) | FOCUS E2E PASS |
| `make e2e-startup` (hidden) | STARTUP E2E PASS |
| `make nested-activate` (hidden) | every line PASS, none FAIL |
| `make input-idle` (hidden) | INPUT IDLE PASS |
| `make golden-real` (hidden) | seven shots 0 px; `ext-consent` FAIL (spec-1, handed off) |
| `scripts/check-docs.py` | ok |

Not run: `e2e-library`, `e2e-themes`, `e2e-ext`, the mock goldens, `make check-all`, any real-session test. Each
fail log was taken on a run of the one test (`cargo test -p lco-ui -- <name>`), with the code put back after it.

## Decisions

- defects-1: both a refusal under the window and a check at Accept. The refusal stops the attack the finding shows;
  the snapshot check also catches a change that reaches the form some other way while the window is open.
- spec-2 and defects-5: the normaliser moved to `Hub::host_key` (the fix the finding offers, and what 10.2 says), not
  a deviation recorded against 10.2.
- defects-3: the detail line is scrolled by Rust and not by Slint's own flicking, so the pad, the keyboard and the
  wheel all reach it and the hub knows what was read.
- spec-4 and defects-7: the `app_*` tests are integration tests that are not `#[ignore]`d. They start the real
  binary in a nested KWin (about 20 s), so `cargo test -p lco-ui` now needs `tests/bench/run-hidden.sh` to work.
- spec-15: the record was corrected; the fallback's host stays on.

## Deviations, with the reason

- defects-3: the read check counts only rows that had the focus (a row's detail is only on screen then); a row the
  user never focused is covered by the existing last-row rule, not by the detail rule. (Wrong, found by verification
  2, defects-3: the last-row rule only puts the cut row on screen, not its whole text. Since `fd4b5ff` every row the
  list does not show in full holds the action, focused or not; see "M1 verification 2".)
- spec-1: not re-blessed; this task may not. Hand-off in record.md.

## Contract notes (exact text for the lead's files)

See the StructuredOutput of label p4-ui-m1-fix1. In short: spec 4.4 "the observer normalises" becomes "`Hub::host_key`
normalises; the winit observer, the router sink and `testkit::key` deliver what it returns" (`HostKey` has `ctrl`
and `alt`); the 4.4 keys table: Down and Up scroll the detail line first while there is more of it; 10.2 gets the
script command `wait library N`; 10.6 and 10.9: the `app_*` tests are integration tests in
`crates/lco-ui/tests/app.rs` run through `run-hidden.sh`; 6.0 D82: a tab switch through the strip follows refocus.

## Open items

- `tests/golden/real/ext-consent.png` must be re-blessed before `make check-partial MERGE=ui` (spec-1; record.md).
- The `categories::snapshot` half of the 12.1 identity commit waits for the lutris merge.
- `identity_with_real_lutris_operations` and the real-session tests were not run.

# Phase 4 ui row, M1 verification 2: the fixes (labels p4-ui-m1-fix2 and the fixer before it)

Branch `phase4-ui`, worktree `.worktrees/p4-ui`, 2026-11-24. An earlier fixer of this round was stopped when the
build was cut off; it had committed `18889db` to `fd4b5ff`. Label p4-ui-m1-fix2 checked each finding against those
commits, ran each test again with its fix taken out (a mutation of the code, put back after the run), ran the suite
and wrote this section. Nothing was left to fix in code: `fd4b5ff` also holds the 4000-character fix (spec-2). No
merge was made. Logs: `~/Dev/sandbox/lco-p4/p4-ui-m1-fix2/` (`fail/` the runs with a fix taken out,
`suite/` the suite).

## Verification 2

| id | outcome | what changed | test |
|---|---|---|---|
| p4-ui-m1-v2-spec-1 | fixed, `18889db` | The tab block of `tests/e2e/library.sh` follows D82 (`d506361`, verification 1 spec-12): after RB to Favourites the focus is echo-valley (index 0 of the one-game list), after RB to Recent and PP back to All it stays on echo-valley (`expect selected 900006`), and the comment says the D82 rule. `d506361` is kept: verification 1 asked for it, and spec 6.0 D82 names a tab switch to a shorter list. | `make e2e-library` (hidden): LIBRARY E2E PASS at `fd4b5ff`. The phase 3 lines on the same build fail at both tab checks (`fail/library-phase3-script-at-head.log`: "FAIL expect selected-index 0 ... selected Some(900006)"), and the new lines fail on a build with the `d506361` hub.rs hunk taken out (`fail/library-new-script-without-d82.log`: "FAIL expect selected 900006 ... selected Some(900001)"). |
| p4-ui-m1-v2-defects-2 | fixed, `18889db` (same as spec-1) | See spec-1. | See spec-1. |
| p4-ui-m1-v2-spec-2 | fixed, `fd4b5ff` | A key or new value longer than the detail line shows (4000 characters once escaped, `DETAIL_MAX_CHARS`) makes the window `too_long`: the action is never enabled, Accept and a click on it are refused with "a value is too long to show", and the hint says "A value is too long to show in full, so this cannot be done here. B to cancel". Cancel still answers. The old value is not checked (it is not what is written, and a long old value must not stop the user replacing it). | `a_value_the_detail_line_cannot_show_in_full_cannot_be_allowed` (unit: the finding's `true` + 5000 spaces + `; /tmp/evil`, the cut detail read to its end, keyboard and pointer) and `confirm_value_past_the_detail_cap` in `ui_confirm_rows_escaped_and_capped` (the whole app, `_golden-api1`, 1280x720: Right then A at 1400 ms saves nothing, B cancels). Both fail with `too_long` forced to false (`fail/s2-mut-no-too-long.log`). |
| p4-ui-m1-v2-spec-5 | fixed, `e9c13fa` | `note_host_state` copies `host-note` into `Extensions.last-error` while `host-state` is not "on" (spec 7.1, r13-XW-3), so a 1.1 theme that draws no banner still says why the list is empty. The state never goes back to "on" in a run, so the line cannot go stale. | `ui_ext_host_off_banner` now checks `last-error` for a host that cannot start, for `--fake` ("demo mode"), for a state.db from a newer console, and that it stays empty while the host runs. Fails with the hunk taken out (`fail/spec5-before.log`: left "", right "Extensions are off: ..."). |
| p4-ui-m1-v2-defects-1 | fixed, `3abaf5b` | Both fixes the finding offers. (1) While the first state.db keys are on their way (`ident_answered < ident_gen`), a game whose key is still an interim one is not asked about (`ext_on_select` returns); `apply_identity` asks when the keys come, and a failed scan asks at once with the keys the session has. (2) A remap that changes the key last asked about forgets it, so the next selection reads the cache under the new key and asks again. | `ext_asks_wait_for_the_first_identity_and_read_the_cache_under_its_key` (a cached field under the state.db key shows for the game selected before the keys came, and nothing is asked under the interim key), `a_failed_first_scan_asks_about_the_selection_with_the_keys_there_are`, `a_remap_of_the_asked_key_asks_again_under_the_new_key`. Each fails with its part taken out (`fail/d1-mut-a-no-wait.log`, `d1-mut-c-failed-scan.log`, `d1-mut-b-remap.log`). `make e2e-ext` (hidden): EXTENSIONS E2E PASS and HOSTILE EXTENSION E2E PASS at `fd4b5ff`; with (1) and (2) taken out it fails as the finding says ("FAIL wait field x.dev.example.hello-metadata.note Howdy, (timed out)", `fail/e2e-ext-without-d1-fix.log`). |
| p4-ui-m1-v2-defects-3 | fixed, `fd4b5ff` | Every row is measured, not only the focused one. A row is "not shown in full" when Rust cut a text at 300 characters (`ConfirmRow::cut_in_list`, known at open) or when its line elides a text in the drawn window. `host.slint` draws each row with one component, `ConfirmRowLine` (its `elided` output compares each Text's preferred width with its width); an invisible probe of the same component, as wide as the rows, is set to each row in turn by `ThemeHost::confirm_rows_elided`, also for rows off screen. The hub measures when the window opens and again when the rows' width changes. Until the drawn window has measured, and until each such row had the focus with its detail line read to its end, the action stays disabled; Down walks into the row and through its detail. The fix1 deviation above is corrected. | `an_unfocused_row_not_shown_in_full_holds_the_action` (unit) and `confirm_unfocused_rows_not_shown_in_full` in `ui_confirm_rows_escaped_and_capped` (the whole app: the finding's two-row cases with newlines and with spaces, Right then A refused, Down reads row 1, then A saves; two short rows enabled at once; a row elided at 640 px and not at 1920 px measured again after the resize). Fail with only the focused row counted (`fail/d3-mut-focused-only.log`), with the elided rows left out (`d3-mut-no-elided.log`), and the unit fails when the action does not wait for the measure (`d3-mut-no-measure-wait.log`). |

## Suite (code at `fd4b5ff`, logs in `~/Dev/sandbox/lco-p4/p4-ui-m1-fix2/suite/`)

| step | result |
|---|---|
| `cargo test -p lco-ui -j 3` | 674 passed, 0 failed, 3 ignored (unit); `tests/app.rs` 2 passed (hidden) |
| `cargo test -p lco-ui -j 3 --features e2e` | 674 passed, 0 failed, 3 ignored; `tests/app.rs` 2 passed |
| `cargo clippy -p lco-ui --all-targets -- -D warnings` (and with `--features e2e`; and `-p lco-themes`) | clean |
| `cargo fmt -p lco-ui -p lco-themes -- --check` | clean |
| `cargo test -p lco-themes --test engine3` | 32 passed |
| `make e2e` (hidden) | E2E PASS |
| `make e2e-focus` (hidden) | FOCUS E2E PASS |
| `make e2e-startup` (hidden) | STARTUP E2E PASS |
| `make e2e-library` (hidden) | LIBRARY E2E PASS |
| `make e2e-ext` (hidden) | EXTENSIONS E2E PASS, HOSTILE EXTENSION E2E PASS |
| `make nested-activate` (hidden) | every line PASS, none FAIL |
| `make input-idle` (hidden) | INPUT IDLE PASS |
| `make golden-real` (hidden) | seven shots 0 px; `ext-consent` FAIL, 214648 px (5.8227 %), the same count as verification 1: the `host.slint` change of `fd4b5ff` does not move a pixel there (the consent window has no rows). Still handed off (record.md). |

Not run: `e2e-themes`, the mock goldens, `make check-all`, `check-partial`, any real-session test. The fail runs used
one test or one script each, with the code put back and rebuilt after it.

## Decisions

- spec-1 and defects-2: the script follows D82; `d506361` is kept. If the lead wants "a new tab starts at its first
  game" for the strip instead, revert `d506361` and `18889db` together and change D82.
- spec-2: the action is refused for a value too long to show, rather than a length limit on `Forms.set-text` and
  `TextEntry` (that limit would be a contract change, and a theme could still build a long value some other way).
  The cost: a command longer than 4000 escaped characters cannot be saved in the console; it can still be edited in
  Lutris.
- defects-3: the measure uses the same Slint component the list draws with, so what counts as "elided" is what the
  renderer lays out, whatever the font; the hub measures again when the width changes.
- defects-1: both halves (hold the asks, forget on remap): the hold stops the interim key from reaching the
  extensions and the cache, the remap rule covers a later re-scan that changes the key of the selected game.

## Deviations, with the reason

None in this round.

## Contract notes (exact text for the lead's files)

- Spec 4.4 (r28-CA-6), after "the full text is reachable by scrolling (Up, Down, wheel) in a detail line": "Every
  row the list does not show in full (a text cut at 300 characters, or elided by its line in the drawn window) holds
  the action until it had the focus and its detail line was read to its end, whether or not it ever had the focus.
  A key or new value longer than 4000 characters once escaped cannot be shown in full: the action is never enabled
  and the hint says 'A value is too long to show in full, so this cannot be done here. B to cancel'."
- Spec 7.1 (r13-XW-3), the sentence on 1.1 themes: "a 1.1 theme that does not draw the banner still shows
  `Extensions.last-error`, which carries `host-note` while `host-state` is not "on"."
- Spec 3.7 (r24-HX-5): "Until the first identity answer, a game whose key is still an interim one is not asked
  about by the extensions (metadata, `game.selected`, `actions.list`); the selection is asked when the keys come, or
  at once with the session's keys when the scan fails."

## For the final round

- With the real renderer (not the testing backend), open a Save question with a long command row second (for
  example a pre-launch script of `true`, many spaces, then a command): Save stays disabled until Down has reached
  the row and read its detail line to the end. The elided measure was only run under the testing backend.

## Open items

- `tests/golden/real/ext-consent.png` still waits for its re-bless (verification 1 spec-1, record.md).
- `e2e-themes`, `check-partial MERGE=ui` and the real-session tests were not run.


# Phase 4 ui row, M1 verification 3: the fixes (label p4-ui-m1-fix3)

Branch `phase4-ui` (worktree `.worktrees/p4-ui`), on top of `25f8738`. No merge was needed. Every GUI run was hidden
(the testing backend, or `tests/bench/run-hidden.sh` in a nested KWin); no input reached the real session, no uinput
device was made. Logs: `~/Dev/sandbox/lco-p4/p4-ui-m1-fix3/` (`suite/`, and `fail/` with the diff of each
fix-removed run next to its log; `mutate.sh` applies one, runs the test and puts the file back).

Commits: `e22ae60` (defects-1), `67b58ef` (the confirmation window: spec-1 to spec-5 and defects-3), and the record
commit (this section, a doc line in `e2e.rs`).

## Verification 3

| id | outcome | what changed | test |
|---|---|---|---|
| p4-ui-m1-v3-spec-1 | fixed, `67b58ef` | Each button of the window is now a `ConfirmButton` (`host.slint`) whose `TouchArea` reports every pointer event with its place in the button (`mouse-x`, `mouse-y`); `ConfirmInput::Pointer` carries `x` and `y`. `Confirm::pointer` keeps where each button last saw the pointer (`last_pos`, any event with a place): a move at that place is ignored ("a move to where the pointer was"). So the move that Slint core sends after every release (`handle_mouse_grab` in i-slint-core 1.19 turns the end of a grab into a move at the release's place; core code, so the winit backend does the same) never counts. Second part: `ThemeHost::show_confirm` sends `WindowEvent::PointerExited` just before the window opens, so a press a theme holds ends there and its release lands on the window (a place, not a move) and never in the theme. Without it, a theme that opens the window on its button's press got the move after that release counted, and a click 700 ms later with the pointer still answered (a case the finding did not list). A real move, even of a few pixels, still counts, and so does a move that is the first thing a button sees after the open (a pointer coming in from outside). | `ui_confirm_hostile_double_click` (spec-3) and new cases in `confirm_key_unit_click_rule_c` (the still press: down, click, up, move at one place; a refused click does not arm the next; a 2 px move then a click answers). With the place check taken out, the three-click case answers with the finding's exact events ("confirm open command", "click too soon", "host confirm yes", "form saved"; `fail/s1-move-always-counts-write.log`); with `PointerExited` taken out, the press case answers at 700 ms (`fail/s1-no-exit-at-open-write.log`). `hostile_pointer` (in the three `*_theme_cannot_skip` tests) now moves to another spot of the button for its control, since its earlier clicks were all at one spot. |
| p4-ui-m1-v3-spec-2 | fixed, `67b58ef` | The `ext-command-setting` window is built from a `ConfirmRow` in `ext_form_changed`: key the setting's label (its key when it has none), old the stored value (`settings_form`, read before the write), new the typed value, tone danger; title "Save this command?", the body is the app's text only ("The extension may run this as a program. Save it only if you typed it yourself."), and `source` is "From <name>" through `Request::with_source` (no longer dead code; the name through `clean_display`, cut to 60, new `ext_line`). So `escape_text`, the 300-character cut, the detail line, the read rules and `too_long` apply like for any row. Which settings count as command-like is unchanged (`is_command_like`); moving that to the declared type (7.1 r28-CA-8, `ext_settings_command_like_by_kind`) is not this finding. | `ext_command_setting_is_a_row_escaped_and_read`: with theme-side events only (open the settings, activate the row, clear, type, commit) and `true` + 300 x U+2028 + U+202E + a command on a `path` setting called `command`: one row (the label, the stored `/usr/bin/old-tool`, the new value escaped and cut), no raw U+2028 or U+202E in the source, body or detail, Right then A refused ("scroll to read all first"), Down reads the row, then Save stores the value as typed. Fails with the old window (`fail/s2-old-window.log`). |
| p4-ui-m1-v3-spec-3 | fixed, `67b58ef` | `ui_confirm_hostile_double_click` is written, with real pointer events (`Window::dispatch_event`). The window says where it drew its parts: `ConfirmScreen` has `cancel-rect`, `action-rect`, `rows-rect`, `detail-rect` (an exported `ConfirmRect` from `absolute-position` and the size of named elements) and `row-height`; `ThemeHost::confirm_rect(ConfirmPart)` and `confirm_row_height()` read them. The test's theme draws its own `TouchArea` exactly on the action button's rectangle (read once from the window over `_golden-api1` at 1280x720, and checked equal in every run) and calls `Forms.save()` on a click, or on the press. Cases, each with the pointer still after the first click: a click 450 ms later, one 700 ms later, and two at 450 and 1100 ms (spec-1): no write, `entered` stays empty; the control, a 6 px move inside the button then a click, writes. The deferral line in step 1's table is corrected. It uses the in-test theme, not `themes/_test-hostile` (theme-base's, not on this branch: the deviation of step 1). | The test; it fails with either part of spec-1 taken out (above). |
| p4-ui-m1-v3-spec-4 | fixed, `67b58ef` | `e2e::pointer_cmd` (the script's `pointer ...` command) calls `Hub::note_accept` just before each press it sends: `press` (left or right), `click`, `rclick`, `label`, `tile` with click or rclick, as the winit observer does for a real press. A move, a release and a command that finds nothing to press count nothing. The script docs say so. | `e2e_pointer_presses_count_as_accept_presses` (`--features e2e`): the count per command, and after a window closed with B a theme `Forms.save()` opens nothing (also after `pointer move`) until a scripted `pointer click`. Fails with the call taken out (`fail/s4-no-note.log`). |
| p4-ui-m1-v3-spec-5 | fixed, `67b58ef` | `ConfirmKind` moved to `lco_themes::host` (id, danger, system-raised, `ALL`, and new `action_label` and `cancel_label`: "Not now" for `overwritten-resave`, "Cancel" for the rest); `crate::confirm` re-exports it, so nothing else changed. `Request.cancel` comes from the kind; `ConfirmView.cancel`; `Host.confirm-cancel` is bound to the window's `cancel-label`, and an empty value draws "Cancel" (a view built with `..Default::default()`, as the host's plain `confirm` and engine3 do). The theme kit's mock can now take the labels and the colour from the kind (hand-off below). | `the_cancel_button_draws_the_kinds_label`: the labels the two buttons draw (`confirm_buttons_drawn`) are ("Not now", "Save again"), ("Cancel", "Save") and ("Cancel", "Delete"); the plain `confirm` draws "Cancel". Fails with the binding taken out (`fail/s5-cancel-not-bound.log`) and without the empty fallback (`fail/s5-no-empty-fallback.log`). |
| p4-ui-m1-v3-defects-1 | fixed, `e22ae60` | `Identity::provisional` takes `used` and never picks a candidate interim key it names. `Hub.keys_used` holds every key the session gave a game: each snapshot's keys (added at every `set_library`) and both sides of every remap. So `canon` cannot send a live game's key to another game's state.db key, and a late worker result for the old game still finds it. | `a_game_added_back_never_gets_a_key_the_session_used` (the finding's probe turned round): the re-added game's key is a new one, `canon` keeps it, Play launches it, a favourite written while its scan waits on the state.db lock leaves `flag_busy` empty and shows in the snapshot, and after the scan the next press is not "busy". Fails with the check taken out (`fail/d1-used-not-checked.log`: the start's interim key again; `fail/d1-used-not-checked-behaviour.log`, the key asserts left out: Play gives no event). `ui_keys_remapped_at_identity_arrival` and `a_remap_of_the_asked_key_asks_again_under_the_new_key` pass both ways, as the finding said. |
| p4-ui-m1-v3-defects-3 | fixed, `67b58ef` | Each drawn row has a `TouchArea`: a click gives that row the focus (`ConfirmInput::RowClick`, `Confirm::row_click`; never an answer, like Down). The wheel over the rows still scrolls them (the row's `TouchArea` has no scroll handler, so the wheel goes on to the rows area), and the wheel over the detail line reads the focused row. The hint is now "Scroll to read all: Down, or click a row and use the wheel. B to cancel". | `a_mouse_alone_can_read_every_row` (unit: two rows that fit and ten with eight on screen, the last one long) and `confirm_mouse_only_reads_every_row` in `ui_confirm_rows_escaped_and_capped` (the whole app, real pointer events and no key: two rows, and twelve rows where the wheel over the rows brings the last on screen; a click on the last row, the wheel over the detail line to its end, a move onto Save and a click: saved). Fail with the row `TouchArea` taken out (`fail/d3-no-row-click.log`) and with the click ignored (`fail/d3-row-click-ignored.log`). |

## Suite (code at `67b58ef`, logs in `~/Dev/sandbox/lco-p4/p4-ui-m1-fix3/suite/`)

| step | result |
|---|---|
| `cargo test -p lco-ui -j 3` | 679 passed, 0 failed, 3 ignored (unit); `tests/app.rs` 2 passed (hidden) |
| `cargo test -p lco-ui -j 3 --features e2e` | 680 passed, 0 failed, 3 ignored; `tests/app.rs` 2 passed |
| `cargo test -p lco-themes -j 3` | every test binary passes (engine3 32 passed) |
| `cargo clippy -p lco-ui --all-targets -- -D warnings` (and with `--features e2e`; and `-p lco-themes --all-targets`) | clean |
| `cargo fmt -p lco-ui -p lco-themes -- --check` | clean |
| `make e2e` (hidden) | E2E PASS |
| `make e2e-focus` (hidden) | FOCUS E2E PASS |
| `make e2e-startup` (hidden) | STARTUP E2E PASS |
| `make e2e-ext` (hidden) | EXTENSIONS E2E PASS, HOSTILE EXTENSION E2E PASS |
| `make golden-real` (hidden) | seven shots 0 px; `ext-consent` FAIL, 214648 px (5.8227 %), the same count as verifications 1 and 2: the buttons drawn by `ConfirmButton` move no pixel there. Nothing was re-blessed. |

Not run: `nested-activate` and `input-idle` (this round changed nothing they run), `e2e-library`, `e2e-themes`, the mock
goldens, `make check-all`, `check-partial`, any real-session test.

## Decisions

- spec-1: the place check (the finding's first way) plus the exit at open, not "clear `entered` on each release" (its
  second way). Clearing would refuse a user who moved onto Save, clicked too soon and clicks again without moving;
  that pointer did move onto the button after the window drew, so rule (c) lets it answer, and the place check does.
- A touchscreen tap can never answer the window (no move comes before a tap); keys and the pad can. Before this fix a
  second tap answered only through the move after the first tap's release.
- spec-5: `ConfirmKind` is moved, not copied (one list, "repeated once, in 7.1"). `host.slint` takes what the kind
  decides (the danger colour, both labels), not the enum itself.
- spec-2: the extension's id is no longer in the window's text; D69 asks for "From <extension name>" above the
  extension's words. The setting's label comes from the manifest and is escaped in the row like any key.
- defects-1: `keys_used` holds every key a snapshot ever had, not only the alias table, so a gone game's state.db key
  that was never remapped is not handed out either. The cost: with no state.db (the interim keys are the keys), a game
  removed and added back in one session keeps a `#2` key until the next start.

## Deviations, with the reason

- `ui_confirm_hostile_double_click` uses a theme written by the test, as the other hostile cases do (step 1):
  `themes/_test-hostile` is not on this branch.
- `crates/lco-themes/tests/engine3.rs` (themekit's file): the confirmation test this row added in `94bce40` now
  matches `ConfirmInput::Pointer` with its new `x`, `y` and checks that a press and its release report the same place.

## Contract notes (exact text for the lead's files)

- Spec 4.4 rule (c), replace "the compiled button reports `pointer-entered` and the host keeps the time" by: "each
  compiled button reports its pointer events with their place in the button; a move at the place where that button
  last saw the pointer is not a move (Slint sends one after every release), and when the window opens the host ends any
  press a theme holds (`PointerExited`), so that press's release lands on the window. A touchscreen tap never answers."
- Spec 4.4 r28-CA-6, after "the full text is reachable by scrolling (Up, Down, wheel) in a detail line": "and a click
  on a row gives it the focus, so the mouse alone can read every row".
- Spec 12.1 M1 (ui): "`ConfirmKind` in `host.slint` and `host.rs`" becomes "`ConfirmKind` in `lco_themes::host`
  (`host.rs`, with `action_label` and `cancel_label`), what it decides (the danger colour, both labels) in
  `host.slint`".
- `docs/api.md` is unchanged (none of this is theme API).

## For the final round

- With a real mouse on the real window (the winit backend): a move onto Save and a click after 600 ms answers; a click
  that opens the window from a theme's button, then clicks with the mouse still, never answer; a theme button that
  opens the window on its press, release, then a still click 700 ms later, does not answer; a click on a row gives it
  the focus. The move after a release is Slint core's code (shared with winit), but `PointerExited` sent into a winit
  window and the row clicks were only run under the testing backend.

## Open items

- Theme kit hand-off (spec 12.1 M1, `MockCase::ConfirmOpen`): after the ui merge, `confirm_question` in themekit's
  `mock.rs` can take `lco_themes::host::ConfirmKind` (`action_label`, `cancel_label`, `danger`) and set
  `ConfirmView.cancel`, and draw the 30 command rows as rows rather than body text.
- 7.1 r28-CA-8 (an extension setting is command-like by its declared type, `ext_settings_command_like_by_kind`) is
  still to do; this round only changed what that window shows.
- `tests/golden/real/ext-consent.png` still waits for its re-bless (unchanged count).
