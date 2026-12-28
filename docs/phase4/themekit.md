> Historical: describes the old Hub host and themes deleted 2026-12-19; copy in ~/Documents/Foyer-shelved-themes-reference

# Phase 4 row "themekit", step 1 of 2: mock states and the golden harness (M1)

Spec 12.1 (themekit row, "by M1"), 10.3, 10.6, 10.7 (the golden rows of the runner table), M0-4.
Branch `phase4-themekit` (worktree `.worktrees/p4-themekit`), cut from `phase4` at af53271; commits
`p4 themekit: ...`. Label p4-themekit-s1, 2026-11-24. Every render ran hidden (`tests/bench/run-hidden.sh`,
nested `kwin_wayland --virtual`); no window opened on the desktop, no uinput device, no network.

**Result:** the mock has the `MockCase` variants of 10.3 and writes the 30 new properties and 86 struct
members of API 1.2 (the exception lines of `crates/lco-themes/tests/misc.rs` are gone); `lco-theme dev`
draws a golden state (`--mock`, `--route`, `--params`, `--layer`, `--layer-params`, `--focus`, `--script`,
`--flag`, `--snapshot`, `--size`); `tests/golden/states.toml` holds the 18 probe states and the schema;
`run.sh --theme/--state/--self-test` and `real.sh --state/--self-test` exist; `make golden` runs the
self-tests and then `run.sh --twice`. The 18 states wait for theme-base (baselines, probe themes) or for
ui's confirmation layer, so on this branch they print `SKIP ... pending`; the harness itself is proven on
base with scratch baselines.

## What was built, by spec section

| Spec | What | Where |
|---|---|---|
| 10.3 "State injection", 12.1 | `MockCase` gains `Loading`, `ErrorText`, `Busy`, `ReducedMotion`, `DevMode(bool)`, `Badges12`, `Categories(n)`, `Tabs40`, `FormDirty`, `ConfirmOpen`, `RuleMissing`, `StaleGame`, `RunnerUnknown`, `LutrisOpen`; names on the command line (`tabs40`, `categories:500`, `dev-mode:false`, a bare number is `Many(n)`); `MockCase::parse`, `name`, `all` (the 21 cases `check` runs) and `every` (all 25) | `crates/lco-themes/src/mock.rs` |
| 10.3, M0-4 | the 1.2 data: tabs and collections (built-ins, categories, a smart playlist), hidden games 4, 9, 14, badges (12 on one game, an unknown key), presets, Manage rows (tags, statuses, fields), rule nodes (missing, warning, error), the Properties form (5 pages, pairs, a secret, inherited and error rows, "Save (3 changes)", the Lutris-open footer), the text entry per owner, the game menu (Undo row), hints per route, nav roots (`categories`, `hidden` with a count), empty reasons, extension host state, toasts | `mock.rs` (`push_part` pushes a model only when its data changed: `check` with 21 cases stays at about 8 s) |
| 10.3 | per-state setup: `set_page(route, params, layer, layer_params)`, `set_focus` (an index, a game key or `last`; the list is the page's: games, the picker, Manage rows; out of range is an error), `set_flags` (`reduced-motion`, `hint-label`, `undo`, `no-toast`, `toast`), `set_screen(w, h)`, `parse_script` and `inject` (real `KeyPressed`/`KeyReleased` and pointer events, each logged as `key <name>`, `text <t>`, `pointer <what> x,y`), `confirm_question` | `mock.rs` |
| 10.3, 12.1 | `lco-theme dev --focus F --script S` (and `--params`, `--layer-params`, `--flag`, `--snapshot PNG`, `--size WxH`); a snapshot waits for the host's focus, sets the focus, opens the app's confirmation window for `confirm-open`, injects the script one step per 40 ms tick, settles 900 ms, writes the PNG; it runs with reduced motion, without the mock toast, at 1280 x 720, and `Lco.screen-w/h` report the window size | `crates/lco-themes/src/bin/lco-theme.rs` |
| 10.3 | `tests/golden/states.toml`: schema 1, the default regions `hint-bar` (all), `tab-strip` (tabs), `dialog-buttons` (the theme's dialog layer), `confirm-buttons` (the app's confirmation window), each with its control `flags = ["hint-label"]`; the six one-element regions; the 18 probe states with `pending` | `tests/golden/states.toml` |
| 10.3 | the reader and runner: schema check, `golden_every_region_has_control`, the generated `strict.txt` block, one hidden session per batch of renders, compare.py's metric plus each region at tolerance 0, `PASS golden:<state> <theme>`, pending `SKIP`, `--twice`, `--update` with `UPDATED.txt` and `target/golden/update-sheet.png`, the self-tests | `tests/golden/states.py` |
| 10.3 | `run.sh --theme T --state S`, `--self-test <id|all>`, `--allow-pending`, `--theme-bin`; plain `run.sh` runs the scenarios, then every state | `tests/golden/run.sh` |
| 10.3 | `make golden` = `run.sh --self-test all`, then `run.sh --twice $(ARGS)`; `make golden-real` = `real.sh --self-test all`, then `real.sh $(ARGS)` | `Makefile` (the two targets only) |
| 10.3 "Font pin" | `compare.py --env-check`, `--write-env`; a golden folder inside `tests/golden` is checked against `env.txt` before any pixel check, exit 3 "golden environment changed: font"; `--region X0 Y0 X1 Y1 A B` (tolerance 0); `GOLDEN_MAX_PX` for a state's `tol_frac`; `if __name__ == "__main__"` so the harness imports it | `tests/golden/compare.py`, `tests/golden/env.txt` |
| 10.3 | the strict lines of the states (generated from the state file by `states.py strict --write`, checked by `states.py check`); the old `1280x720:*` lines now apply to the `-720p` scenarios only | `tests/golden/strict.txt` |
| 10.3 review rule | `UPDATED.txt` (header; `--update` writes state, theme, changed pixels, region result) | `tests/golden/UPDATED.txt` |
| 10.3 D86 | `real.sh --state <s>` (`PASS golden:real:<s> base`, `SKIP <s> pending`), `--self-test <id|all>`, `--states-file`, `--golden-dir`; the seven rows ship `pending = "ui"` as placeholders | `tests/golden/real.sh`, `real_states.py`, `real-states.toml` |

## Test ids and status

Commands: `cargo test -p lco-themes` (cargo ids) and `tests/golden/run.sh --self-test <id>` /
`tests/golden/real.sh --self-test <id>` (harness ids). Each was shown to fail on a mutant (column 3; the
mutation logs are in `~/Dev/sandbox/lco-p4/p4-themekit-s1/mut/`).

| Id | Status | Shown to fail by |
|---|---|---|
| `theme_mock_touched_nondefault` | ok | mutants of `Library.loading`, `Presets.dirty`, `NavRoot.has-count`, `Extensions.host-note` (step 1 commit) |
| `golden_every_region_has_control` | PASS | the region-without-control check and the default-region control check switched off |
| `golden_env_font_change_exits_3` | PASS | the env comparison off; the env check removed from the compare path; the font hash dropped from the record |
| `golden_twice_in_make` | PASS | `--twice` removed from the golden target; `--self-test all` removed |
| `golden_hint_region_catches_label_change` | PASS (hint-bar 2268 px, tab-strip 4306, dialog-buttons 845, confirm-buttons 1461 px differ with the control) | the hint-bar and tab-strip rectangles moved off their labels; a screen size of 1080 in the mock (the bar falls off the picture) |
| `golden_negative_control_library-tabs-many` | PASS | (the control logic is the same code as below) |
| `golden_negative_control_library-focus-wine` | PASS | `without` changed to a flag that draws nothing |
| `golden_negative_control_library-focus-chip` | PASS | the same |
| `golden_negative_control_add-to-category-long` | pending theme-base (`control_pending`): base does not move the picker focus yet | n/a |
| `golden_negative_control_badges-tile` | pending theme-base (`control_pending`): base draws no badges yet | n/a |
| `golden_negative_control_confirm-command` | pending ui-confirm: the window has no diff rows yet | n/a |
| `golden:<state>` for the 18 states, base and four probes | pending (16 theme-base, 2 ui-confirm): `SKIP` on `make check-partial`, `FAIL` on the full gate | the harness self-test (below) |
| `golden:real:<state>`, `golden_negative_control_real_<state>` (7 each) | pending ui | the real harness self-test (below) |
| harness (not a spec id) `run.sh --self-test harness` | ok: `--update` writes the baseline and `UPDATED.txt`, the same state passes, a changed hint label fails, one pixel one level off in the hint bar fails the region only, a pending state fails unless allowed (or `LCO_GATE_MERGE` is set), a file without `probe_themes` means base only | the per-file default themes dropped; the `LCO_GATE_MERGE` switch dropped |
| harness (not a spec id) `real.sh --self-test harness` | ok: update, PASS, the negative control, pending (and `LCO_GATE_MERGE`) | the size flag changed (picture not 1280 x 720); `without` changed to a no-op; pending always skipped; the `LCO_GATE_MERGE` switch dropped |
| cargo (not spec ids) `dev_reads_a_golden_state_and_a_snapshot_is_still_small_and_calm`, `dev_refuses_a_bad_case_script_flag_or_size_and_a_snapshot_with_a_tour`, `the_mock_reports_the_window_size_and_drops_the_toast_on_request`, `the_confirm_case_asks_its_question_and_the_hint_flag_renames_the_button`, `the_golden_states_name_real_cases_scripts_flags_pages_and_focus`, `every_case_has_a_name_that_reads_back`, `a_script_reads_keys_repeats_text_and_pointer_steps_and_refuses_the_rest`, `flags_are_named_and_an_unknown_one_is_refused` | ok | 18 mutants (no-toast, reduced motion, default size, snapshot-with-tour, case and script validation, `check` taking `--focus`, `set_screen`, the toast flag, the confirm label, a bad focus/case/script/flag/layer/route in the state file) |

Suite run on this branch (2026-11-24): `cargo test -p lco-themes` (18 test binaries, all ok),
`make JOBS=3 theme-check` (ok), every self-test above, `GOLDEN_ALLOW_PENDING=1 make JOBS=3 golden` (exit 0
in 13 min: the self-tests, 53 scenarios twice and exact, 90 state pairs `SKIP` pending),
`GOLDEN_ALLOW_PENDING=1 make golden-real` (exit 0: 8 scenarios, 7 rows `SKIP <s> pending`),
`tests/golden/api.sh` (exit 0); `cargo fmt --check`, `cargo clippy -p lco-themes --all-targets -D warnings`,
`check-docs.py` (also `--strict`), `check-secrets.py`, `test-compare.py`, `gen-theme-api-doc.py --check`.

## Decisions

* **TK-1 `all()` and `every()`.** `lco-theme check` instantiates every case of `MockCase::all()`; with all
  25 cases it took 22 s and the misc test's 20 s budget failed. `all()` keeps the 21 cases whose data
  differ in ways a theme can break on (the 11 old ones, `Loading`, `ErrorText`, `Busy`, `ReducedMotion`,
  `DevMode(false)`, `Badges12`, `Categories(500)`, `Tabs40`, `FormDirty`, `RuleMissing`); `every()` adds
  `ConfirmOpen`, `StaleGame`, `RunnerUnknown`, `LutrisOpen`, which the misc tests walk page by page.
* **TK-2 `theme_mock_touched_nondefault`** has two halves: (a) the r22-CC-8 table, each listed property of
  a case differs from the Normal case; (b) every `in` property new in 1.2 (the diff against
  `themes/_golden-api11/members-1.1.txt`, at least 30) differs from its Slint default on some page of some
  case of `every()`.
* **TK-3 `--focus` applies to the page's list:** the picker on `picker` and `add-to-category`, Manage rows
  on `categories` with `organizer:*` params, otherwise the games of the view. An index past the end, `last`
  on an empty list or an unknown key is an error, never a silent 0.
* **TK-4 script syntax:** `Down`, `Down*39` (1 to 500), `text:abc`, `move|press|release|click|rclick:X,Y`;
  key names are the router's (`A`=Return, `B`=Escape, `X`=F2, `Y`=F3, `LB`/`RB`=PageUp/PageDown,
  `Start`=Menu, `Select`=F4, `LT`/`RT`=Home/End, `Guide`=F1).
* **TK-5 `Tabs40` is 40 tabs in all** (3 built-ins and 37 categories); `library-tabs-many` walks to the
  last one with `RB*39`, because base changes tabs with LB/RB (the spec says 39 `Right`; contract note 3).
  *Superseded in verification 1 (TK-37): RB changes roots on Orbit and Silver Blades; the script is now
  `Up Up Right*39`.*
* **TK-6 hidden games are 4, 9 and 14** (cases `hidden` and `stale-game`); the route `hidden` shows only
  them; `stale-game` marks game 9 "Status unknown".
* **TK-7 the empty case is `filtered-out`**; `no-hidden` on the hidden route with none; `""` while loading.
* **TK-8 `confirm-open`** calls the existing `ThemeHost::confirm(title, body, allow)` until ui's rows and
  `ConfirmKind` exist (contract note 5).
* **TK-9 snapshot defaults:** reduced motion, no mock toast (`--flag toast` keeps it), 1280 x 720, and
  `Lco.screen-w/h` follow the window. Without the last one base's bottom bar (placed by `Lco.screen-h`)
  was drawn below a 720p picture, so no hint region could fail.
* **TK-10 regions by name:** a state names its region; rectangles live under `[regions.<name>]` per theme
  (`rect."*"` for the app's own window); a later file (theme-base's `states-base.toml`) may add or replace a
  theme's rectangle, so theme-base re-measures base without editing themekit's file.
* **TK-11 `confirm-buttons`** is a fourth default region: the confirmation states are host-layer states
  (D67) whose buttons are not where the theme's dialog buttons are; its control is the same `hint-label`
  flag (the confirming button gets " now").
* **TK-12 the negative control's reference** is the stored baseline when there is one, else a first render
  of the state; the control also requires a second render of the state to pass the region (a region that
  always fails would otherwise "pass" its control).
* **TK-13 `control_pending`:** a control waits only when it says so; on this branch three controls run now
  (the elements exist in base today) and three wait (theme-base: picker focus, badges; ui: the diff rows).
* **TK-14 pending switch:** `GOLDEN_ALLOW_PENDING=1`, `--allow-pending`, or `LCO_GATE_MERGE` set (the
  gate's `make check-partial` sets it, the full gate does not), so the gate needs no change to skip.
* **TK-15 default themes per file:** a row without `themes` is drawn in its own file's `probe_themes`; a
  file without that key (`states-base.toml`) means base only, as the gate's `tests/lint/ids.py` reads it.
* **TK-16 batching:** all renders of one run share one nested KWin session (a script runs `lco-theme dev`
  once per state); 28 renders take about 100 s.
* **TK-17 `run.sh --update`** without `--theme`/`--state` stays the scenarios' re-baseline only; states are
  re-baselined by naming them, so a scenario update never writes theme-base's folder by accident.
* **TK-18 font pin:** `env.txt` records `fc-match` for `Open Sans` (the shipped themes' family) and
  `sans-serif` (the fallback that draws what the theme font lacks), with each file's SHA-256, run with an
  empty HOME like the nested session. Scratch folders outside `tests/golden` are not pinned unless
  `GOLDEN_ENV` names a file (so `scripts/test-compare.py` is unchanged).

## Deviations

* `tol_frac` is read as a pixel limit through `GOLDEN_MAX_PX` (compare.py's metric is per picture); none
  is used.
* The real-state rows are placeholders that pass the schema; 10.3 gives them to ui, so their scripts,
  regions and `without` tables are ui's to write.
* The 16 non-confirm probe states are `pending = "theme-base"`: their baselines are theme-base's folder and
  the four probes do not exist; 12.1 names only `ui-confirm` for the probe file, `theme-base` is the same
  mechanism for the same reason.

## Reused

`tests/bench/run-hidden.sh` (nested KWin, marker, clean exit), compare.py's metric and strict format,
`real.sh`'s fixture and script conventions (epoch, env, `--size`), the mock's `set_route`, the host's
`focus_delivered`/`focus_now`/`start_heartbeat`/`confirm`, Python's `tomllib`, `build_fixture.py`. No outside
tool fits a Slint interpreter golden harness with these pins; nothing was downloaded.

## Contract notes

1. **e2e-gate, `tests/gate/step_files.txt`:** add `tests/golden/states.py` to `golden`; add
   `tests/golden/real_states.py` to `golden-real`; add `tests/golden/env.txt` to `golden-api` and
   `golden-real` (compare.py pins every folder inside `tests/golden`).
2. **e2e-gate:** nothing else is needed for the pending rule: the harness skips pending states when
   `LCO_GATE_MERGE` is set (`make check-partial`) or `GOLDEN_ALLOW_PENDING=1`. The `Makefile` hunk is the
   `golden` and `golden-real` targets only.
3. *Withdrawn in verification 1 (p4-themekit-v1-spec-1): the spec's 39 `Right` is right; see the
   verification 1 contract note 3.*
4. **lead, spec 10.3 "Default regions":** replace "`dialog-buttons` for states with a dialog layer, and
   `tab-strip` for the tab states" with "`dialog-buttons` for states with a theme dialog layer,
   `confirm-buttons` for the states that open the app's confirmation window, and `tab-strip` for the tab
   states", and "(a `hint` flag ...)" with "(the mock flag `hint-label` ...)".
5. **ui:** when `ConfirmKind` and the rows exist, change the one `host.confirm(...)` call in `cmd_dev` of
   `crates/lco-themes/src/bin/lco-theme.rs`, measure `confirm-buttons` and `confirm-cursor-row` in
   `states.toml`, and remove `pending`/`control_pending = "ui-confirm"` from `confirm-delete-category` and
   `confirm-command`; write the seven rows of `real-states.toml` and their baselines and remove
   `pending = "ui"`.
6. **theme-base:** `tests/golden/run.sh --update --theme <t>` writes the baselines (look at
   `target/golden/update-sheet.png`); re-measure base rectangles in `states-base.toml`
   (`[regions.<name>] rect.base = [...]` replaces themekit's), add the probes' rectangles, remove
   `pending = "theme-base"` and the two `control_pending = "theme-base"` marks, and regenerate the strict
   block (`tests/golden/states.py strict --write`).

## Final-round items

None new.

## Open items

* Step 2 of this row: `lco-theme screens --require 1.2`, the `Nav.zone` warning, `[screens] params` and
  `[confirm]` reading in `manifest.rs`, `probe_input_contract`, `probe_params_pages`, `analyze.rs`;
  `probe_themes_render` is M2.
* 18 mock states, 3 mock controls and the 7 real rows stay pending until theme-base and ui deliver.
* `make check-partial MERGE=themekit` was not run: the gate is not merged into this branch.

# Phase 4 row "themekit", step 2 of 2: screens --require, [confirm], Nav.zone, probe tests, the golden-api flake (M1)

Spec 12.1 (themekit row), 7.1, 7.3, 10.3, 10.4, D65, D67. Branch `phase4-themekit`, label p4-themekit-s2,
2026-11-24; commits f4a1c12, 1a03708, 7b7d2cf, d8a66fc and this record. Every render and GUI test ran hidden
(`tests/bench/run-hidden.sh` or the testing backend); no window on the desktop, no uinput device, no
network. No branch was merged in this step.

**Result:** `lco-theme screens --require 1.2` exits 1 on a missing screen, on a request-1 screen that a
probe (or a theme that claims it) only inherits, and on a 1.2 theme whose `categories` screen lacks
`[screens] params` (D65); `lco-theme check` warns when no file of the chain writes `Nav.zone` and when a
write names an unknown zone (7.1); the `[confirm]` table is read and checked at theme load (D67) and by
`lco-theme check`; `MockRig` drives a theme with real key and pointer events for the three probe tests,
which wait for theme-base through `[probe_tests] pending`; the golden-api flake is found (animated timers
photographed at a load-dependent phase, with ignore boxes that had drifted) and fixed in the gallery.

## What was built, by spec section (step 2)

| Spec | What | Where |
|---|---|---|
| 7.3, 10.4, D65 | `lco-theme screens --require 1.2 [<dir>...]`: per theme `<id> (api X, chain a > b[, probe])`, per screen of 7.2 "own file", "own (drawn by the entry)", "falls back to <theme>" or "MISSING", the params line on `categories`, `error:` lines, `screens ok for 1.2` or `FAILED (n problems)`, exit 1 on any problem; without dirs it checks base and every `_probe-*` folder of the builtin roots; another `--require` value exits 2 | `crates/lco-themes/src/analyze.rs` (`SCREENS_1_2`, `REQUEST_1_SCREENS`, `screens_check`), `src/bin/lco-theme.rs` (`cmd_screens`, `screens_require`) |
| D65, 7.3 | `[screens] params` in the manifest (`Screens.params`, `PARAMS_PAGES`, `declares_params_pages`: api >= 1.2 and both pages listed); `analyze::params_pages(chain)` (the provider is the first chain theme with `screens/categories.slint`); `ThemeManager::params_pages()` says whether the shown theme draws the pages (for ui's toast rule and `theme_api11_falls_back` (c)) | `manifest.rs`, `analyze.rs`, `manager.rs` |
| 7.1, 10.4 | the `Nav.zone` check: a text scan of every `.slint` file of the chain (comments and strings blanked, `==` comparisons skipped) for writes; warning `nav-zone` "writes no Nav.zone: the hint bar will show generic keys" when no file writes it, and one warning per unknown zone name in the theme's own files (`KNOWN_ZONES`, the zones of 6.0) | `analyze.rs` (`scan_zone_writes`, `nav_zone_diags`), `diag.rs` (code `nav-zone`) |
| D67, 10.4 | `[confirm]` at theme load: `ConfirmStyle`, `confirm_style(table)` (text on background >= 4.5, `danger` != `accent`, accent and danger on background >= 3, else the built-in palette; `font-size` clamped to 21.6..40, `radius` to 0..24), `confirm_note` (one log line); the manager takes the style of the first chain theme with a table, logs once, keeps it (`confirm_style()`, `confirm_note()`) and hands it to `set_confirm_hook`; `lco-theme check` warns `confirm-style` with the same line | `manifest.rs`, `manager.rs`, `diag.rs` |
| 7.3, 10.4 | `MockRig` (open a theme folder on the testing backend at 1280 x 720 with `Lco.features` + `organizing`; `page`, `press` (a golden script: real `KeyPressed`/`KeyReleased` and pointer events through `MockApp::inject`), `pointer`, `set`, `flat`, `zone`, `calls` (the log without the injected steps), `labelled`, `tiles`, `key_at`) | `crates/lco-themes/src/mock.rs` |
| 6.0, 6.1 | the mock as the app for menus: a theme's `Nav.open-layer("context-menu", <target>)` with no rows (a built-in tab, `""` without a pending undo) leaves the layer closed; `""` with an undo is the Undo menu; a category or playlist id gets the collection menu (Rename, Delete, Show on tab strip, Manage categories) | `mock.rs` (`menu_target`, `menu_rows_for`, `target_menu`) |
| 7.3, 10.4 | `probe_params_pages`, `probe_input_contract`, `probe_themes_render` for base and the four probes | `crates/lco-themes/tests/probe.rs` |
| 10.3 fixed list | `states.py required`: the 18 probe states x 5 themes and the 26 base-only states; a listed pair with no state row, no baseline or no render fails; the base-only pairs wait for theme-base while `states-base.toml` is absent; `--themes DIR`; the `[probe_tests]` table (`pending = "<who>"`) | `tests/golden/states.py`, `tests/golden/states.toml` |
| 10.3 "Settling" | the api goldens drawn with reduced motion; the `game-*` ignore boxes moved back onto the skeleton bar; `api.sh` builds with 3 jobs | `crates/lco-ui/examples/api_gallery.rs`, `tests/golden/api/ignore.txt`, `tests/golden/api.sh` |

## The golden-api flake (cause, evidence, fix)

* **Reproduced** under a bounded load: 8 busy loops (`timeout 1500 nice -n 19 bash -c 'while :; do :; done'`,
  started and killed by PID by `~/Dev/sandbox/lco-p4/p4-themekit-s2/flake/load-run.sh`), load
  average 15 to 23, three runs of `tests/golden/api.sh` on 2b050db: run 1 failed osk-1440, osk-symbols-1440
  and osk-secret-1440 against the goldens (64 px each, a dense 24 x 24 cell: the caret off, the golden has it
  on at x 977-978); run 2 failed the twice-render (`--exact`) on osk-1440 and osk-symbols-1440 (the caret on
  in one render, off in the other); run 3 failed the twice-render on game-1440 (3064 px one level off in the
  skeleton bar at 596..724 x 418..441).
* **Cause:** the caret blink (a 530 ms `Timer` in `TextEntryBox`), the spinner, the skeleton shimmer and the
  ring pulse are timers that run while motion is on. `api_gallery` takes each picture on the fourth tick
  of a 350 ms timer after the scene is set, so the picture holds whatever phase the timers reached; idle,
  the phases line up the same way every run, under load the ticks come late and the phase differs. The
  ignore boxes meant to hide these pixels had drifted: osk-1440's box is at x 918..924, the caret at 977;
  game-1440's at 560..670 x 370..400, the bar at 594..724 x 416..441. The goldens themselves caught
  arbitrary phases (the caret off at 1080, on at 1440).
* **Fix (at the cause):** the gallery's hub draws with `Motion.scale` 0 (as 10.3 "Settling" asks of every
  golden) and the sheet's ProgressBar, ProgressRing, Skeleton and RingFrame get `motion: 0`, so no timer
  decides a pixel. The `game-*` boxes now sit on the bar; the stored golden's shimmer phase stays hidden
  (re-blessing `game-1080`/`game-1440` was not this step's to do).
* **Shown green under the same load:** with the fix, 3 runs at load 12 to 15: the twice-render exact in
  all three (osk caret, skeleton and sheet identical); before the boxes moved, game-1080/1440 differed
  from the stored goldens by 2922 px each, every run the same (deterministic); with the boxes moved:
  `tests/golden/api.sh` exit 0 in 3 of 3 runs (load 12 to 21; `flake/after2/`).

## Test ids and status (step 2)

Commands: `cargo test -p lco-themes --test themekit_p4` and `--test probe` (`tests/run-id.sh lco-themes
<id>` runs one by its exact name). Mutation logs: `~/Dev/sandbox/lco-p4/p4-themekit-s2/mut/`.

| Id | Status | Shown to fail by |
|---|---|---|
| `theme_confirm_palette_contrast` | ok | the 4.5 text check, the `danger == accent` check, the 3.0 accent/danger check, the font-size clamp, the radius clamp, the manager taking the chain's table, the manager's hook call, the `lco-theme check` warning (the manifest's `why` emptied) |
| `theme_check_warns_no_zone` | ok | the no-write warning dropped; the check not called from `analyze`; the unknown-name filter |
| `probe_params_pages` | pending theme-base (`[probe_tests]`): `SKIP` with `GOLDEN_ALLOW_PENDING=1` or `LCO_GATE_MERGE`, FAIL without (shown); **ok on theme-base's tree** (`LCO_PROBE_THEMES` = `git archive phase4-theme-base themes`, b12cfca: base and the four probes) | FAILS on this branch's own themes (af53271 base: every organizer and rule-editor case logs nothing; the probes do not exist) |
| `probe_input_contract` | pending theme-base, as above; **ok on theme-base's tree** | FAILS on af53271's base (30 lines: no second tile hover target, Y searches in Hidden, RB `select-tab` not `select-tab-id`, zones `page`/`form`/`buttons` instead of 6.0's); the mock's empty-menu guard removed, the collection menu replaced by the game menu (both on theme-base's tree) |
| `probe_themes_render` | pending theme-base, as above; on theme-base's tree it FAILS as it must today (no baseline for any listed pair) | FAILS on this branch (116 FAIL lines: every pair pending or missing a row) and on theme-base's tree (no baselines); with `GOLDEN_ALLOW_PENDING=1` the 116 pairs print `SKIP`. Not shown: a pass with real baselines (none exist yet) |
| cargo (not spec ids) `the_zone_scan_reads_writes_not_comparisons_comments_or_strings`, `screens_require_lists_own_and_fallback_screens_and_passes_a_complete_theme`, `screens_require_fails_a_missing_screen`, `screens_require_fails_a_probe_or_a_claim_that_only_falls_back_for_a_request_1_screen`, `screens_require_fails_a_1_2_theme_whose_categories_has_no_params_key`, `the_manager_says_whether_the_shown_theme_draws_the_params_pages` | ok | the missing-screen problem, the request-1 problem, the D65 problem and exit 1 each switched off; "falls back to" reworded; `all` of the params pages read as `any`; the manager's `params_pages` always true; the zone scan's `==` skip, its trivia blanking and its compared-operand skip removed |
| `tests/golden/api.sh` (golden-api, M0 flake) | twice-render exact under load (3 of 3 runs, load 12 to 16), full run exit 0 in 3 of 3 runs | 3 of 3 runs under the same load failed before the fix (above) |

Every mutant above was killed (`mut/mut.log`; 24 mutants). **Mutation-runner trap:** restoring a file by
moving its backup back gives it an older mtime than the mutant build, so cargo kept the mutant: the suite
then failed `theme_confirm_palette_contrast` against the last mutant until the files were touched. The
runner now touches each restored file; the first `confirm-check-warning` mutant did not compile and was
replaced by one that does.

Suite run on this branch (2026-11-24, after d8a66fc): `GOLDEN_ALLOW_PENDING=1 cargo test -p lco-themes`
(20 binaries, 225 tests ok; without the variable the same run fails exactly the three probe ids, as
pending requires), `make JOBS=3 theme-check` (ok), `lco-theme screens --require 1.2` (exit 0 on this tree
and on theme-base's), `GOLDEN_ALLOW_PENDING=1 tests/golden/run.sh --self-test all` (exit 0: 7 PASS, 3
controls SKIP pending), `GOLDEN_ALLOW_PENDING=1 make JOBS=3 golden` (exit 0: self-tests, 121 scenario lines
ok rendered twice, 90 state pairs and 3 controls SKIP pending), `tests/golden/api.sh` (exit 0: 26 pictures
exact twice and equal to the goldens), `cargo fmt --check` and `cargo clippy -p lco-themes -p lco-ui
--all-targets -D warnings` (clean).

## Decisions (step 2)

* **TK-19 the probe tests live here and wait.** The gate's `owners.txt` (phase4-gate) puts `probe_*` in
  `lco-themes` under theme-base's merge; this row writes them (12.1 gives themekit the mock injection they
  use) and `[probe_tests] pending = "theme-base"` in `states.toml` makes them print `SKIP <id>: pending
  theme-base` and pass only inside `make check-partial` (`LCO_GATE_MERGE`) or with
  `GOLDEN_ALLOW_PENDING=1`; anywhere else they fail, so the full gate never passes with them pending (12.1
  M1). `LCO_PROBE_THEMES=<themes folder>` runs them on another tree and ignores the mark.
* **TK-20 one `confirm_style`.** The ui branch has the same function in its `host.rs`; this row needs it
  at theme load (D67: the table is read when the theme loads), so the code is in `manifest.rs` (copied
  from ui's, same checks and messages, plus `confirm_note`) and ui re-exports it (contract note 1).
* **TK-21 what counts as a theme's own screen.** A screen file in the theme's own folder; a screen drawn
  inside the entry file counts as own for a theme that claims it, but a probe needs its own file for each
  request-1 screen (7.3: "each with its own screen file"). A probe is a folder named `_probe-*`.
* **TK-22 D65 follows the chain.** The provider of `categories` is the first chain theme with
  `screens/categories.slint`; a 1.2 theme fails when that provider does not list both params pages, so a
  1.2 theme that extends a 1.1 base fails too (base's 1.1 screen cannot draw the pages). af53271's base
  declares api 1.1, so `screens --require 1.2` passes on it today.
* **TK-23 the zone check reads text.** A write anywhere in the chain counts (base's writes serve a theme that
  extends it); comparisons (`Nav.zone == "grid"`), comments and strings are not writes; unknown names are
  reported only for the theme's own files (an inherited file is its owner's).
* **TK-24 the rig does not call `lco-focus()` after a key.** The app calls it whenever the route or the top
  layer changes; the rig does not, so a theme must give the focus back by itself when a layer closes
  (stricter than the app; base and the four probes of theme-base pass).
* **TK-25 "Menu on All does nothing" is the mock's job too.** As in the app, `Nav.open-layer("context-menu",
  <target>)` with no rows leaves the layer closed; the probe test then checks that no layer opened.
* **TK-26 `probe_themes_render` runs the golden harness** (`states.py required`, one hidden nested KWin,
  the metric and regions of 10.3) instead of a second render path in Rust; it fails unless every pair of
  the fixed list passes or waits.
* **TK-27 the flake fix is reduced motion, not retries or bigger boxes:** 10.3 "Settling" already requires
  that no animation decides a golden pixel. The stale `game-*` boxes were moved onto the bar instead of
  re-blessing two goldens (re-blessing is only for the agent whose task says so).
* **TK-28 a compared string is not a zone:** `Nav.zone = root.mode == "rules" ? "rule-tree" : "manage-list"`
  (theme-base's categories screen) writes two zones; a string next to `==` or `!=` inside the value is an
  operand, not a name (found by running `lco-theme check` on theme-base's tree; d8a66fc).

## Deviations (step 2)

* **Escape closes a layer through its own cancel callback:** the spec text says `Escape` "gives
  `Nav.close-layer`"; theme-base's probes call `Picker.cancel()`, `TextEntry.cancel()` and
  `Dialog.respond(0)` (the API's own cancel of each layer). The test accepts
  any of these plus `Nav.close-layer()`, then requires the layer closed, zone `grid` and a working Right.
* **`rules:<id>` takes four Downs, not three:** the editor rows are Name, Sort, Limit, the root row, then the
  first leaf (6.10 item 1), so the leaf is the fifth row; theme-base's TB-4 found the same.
* **`probe_input_contract` covers** Menu, right-click and hover on tiles, Escape in five layers with the
  focus back, the Hidden view (Y nothing, Menu then A unhides), LB/RB per look, a walk through 21 zones of 6.0, Menu on
  All and on a category tab (collection menu rows), A in zone `empty`, the Undo row last and A on the
  first row, LB in the text entry, the bottom bar's "Main menu"/"Close" clicks, the toast action click and
  X in the grid. **Not yet:** the Reset/Clear and preset controls (1014), right-click on Properties and pair
  rows (1013), right-click on rule and organizer rows, LB with a dirty rule editor on Orbit and Blades
  (guard), the `hidden` root only when n > 0, the AP-9 creation rows, the Home shelf case for the roots
  looks, and the zones `tabs`, `buttons`, `picker`, `gear`, `form`, `list` and `page` in the walk: they need
  ui handlers, mock data or labels that the probes define (open item).

## Reused (step 2)

ui's `confirm_style` and `contrast` (phase4-ui `crates/lco-themes/src/host.rs`, copied with its checks and
messages); theme-base's zone walk, tile heuristic and Facet/Choice rows of `tests/theme_base.rs` (b12cfca)
as the model for `MockRig` and `probe_input_contract`; the analyzer's `blank_trivia` for the zone scan; the
golden harness of step 1 (`states.py` render and compare) for `probe_themes_render`; `run-hidden.sh`. No
outside library or tool fits checks this specific to this API; nothing was downloaded.

## Contract notes (step 2)

1. **ui, `crates/lco-themes/src/host.rs`:** replace its `ConfirmStyle`, `CONFIRM_MIN_TEXT_PX`,
   `CONFIRM_MAX_TEXT_PX`, `CONFIRM_MAX_RADIUS_PX`, `contrast`, `confirm_style` and their private helpers
   (`hex_color`, `luminance`) with
   `pub use crate::manifest::{contrast, confirm_style, ConfirmStyle, CONFIRM_MAX_RADIUS_PX, CONFIRM_MAX_TEXT_PX, CONFIRM_MIN_TEXT_PX};`
   (same signatures; `hub_confirm_tests.rs` keeps compiling). Where the app creates its `ThemeManager`
   and `Host`, and in `cmd_dev` of `src/bin/lco-theme.rs`, add
   `mgr.set_confirm_hook(Rc::new({ let host = host.clone(); move |s| host.set_confirm_style(s) }));`
   (the hook runs at once with the current style and again at every theme load). For
   `theme_api11_falls_back` (c), `ThemeManager::params_pages()` is false for a 1.2 theme without the key.
2. **e2e-gate, `Makefile` `theme-check`:** add
   `target/debug/lco-theme screens --require 1.2 --builtin themes --user /nonexistent` (no dirs: base and
   every `_probe-*` folder). **`tests/gate/step_files.txt`:** add `crates/lco-themes/tests/probe.rs` and
   `tests/golden/states.py` to the step that runs the probe ids.
3. **theme-base:** at its merge remove `[probe_tests]` (and its comment line) from
   `tests/golden/states.toml` in the commit that makes the three probe ids pass; it may then drop the
   `theme_base_*` tests that `probe_input_contract` now covers. Its probes and base pass
   `probe_params_pages` and `probe_input_contract` as of b12cfca; `probe_themes_render` needs the baselines
   of the 18 x 5 pairs and `tests/golden/states-base.toml` with the 26 base-only rows.
4. **lead, spec 7.3 (`probe_input_contract` bullet):** replace "`Escape` in each layer (context menu,
   picker, filter, dialog, text-entry) gives `Nav.close-layer`" with "`Escape` in each layer (context menu,
   picker, filter, dialog, text-entry) gives `Nav.close-layer` or that layer's cancel (`Picker.cancel`,
   `TextEntry.cancel`, `Dialog.respond` with the cancel index)"; and in 7.3 (D65 bullet) replace "sends Down
   three times and Return (the leaf row)" with "sends Down four times and Return (the leaf row: Name, Sort,
   Limit and the root row come first, 6.10 item 1)".
5. **lead, zone vocabulary:** `KNOWN_ZONES` in `crates/lco-themes/src/analyze.rs` copies the zone names of
   6.0 (28); the lead owns that list, so a new zone in 6.0 needs one line there.

## Final-round items (step 2)

None new.

## Open items (step 2)

* The three probe ids wait for theme-base (`[probe_tests] pending`); `probe_themes_render` also waits for
  the baselines and `states-base.toml`. On this branch alone they FAIL outside check-partial, by design.
* `probe_input_contract` cases not written yet (listed under Deviations); theme-base or ui adds them with
  the labels and handlers they own.
* `game-1080`/`game-1440` api goldens still hold a shimmer phase behind their boxes: whoever may re-bless
  them can do so with the static frame and drop the two box lines. The osk boxes at 1440 are still off the
  caret (boxes at x 918..948, the carets near x 977..1010); harmless now that the caret no longer blinks
  in the gallery.
* ui must wire the confirm hook (contract note 1); until then the app does not use the style the manager
  reads (the window keeps the built-in palette or whatever ui sets).
* `make check-partial MERGE=themekit` not run (the gate is not merged into this branch).

## Files touched outside this step's list (step 2)

`crates/lco-themes/src/diag.rs` (two codes: `confirm-style`, `nav-zone`), `crates/lco-themes/src/manager.rs`
(the confirm style at theme load, `params_pages()`), `crates/lco-ui/examples/api_gallery.rs` (reduced motion:
the flake's cause lives there), `tests/golden/api/ignore.txt` (the two drifted `game-*` boxes); new test
files `crates/lco-themes/tests/themekit_p4.rs` and `probe.rs`; `tests/golden/states.py` (step 1's harness:
`required`, `--themes`, `[probe_tests]`). No contract file was edited.

# Phase 4 row "themekit", verification 1 fixes (M1)

Label p4-themekit-fix1, 2026-11-24, branch `phase4-themekit`; commits bd99be7, 576f433, 2d8118e, d757714,
974a54d, 5c8090f, 8da3722, 445bb06, 8d92d51, d325d92 (`p4 themekit: fix ...`) and this record. Every render and GUI run was hidden
(`tests/bench/run-hidden.sh`, nested `kwin_wayland --virtual`) or on the testing backend; no window on the
desktop, no uinput device, no network. No branch was merged. Scratch, logs and mutants:
`~/Dev/sandbox/lco-p4/p4-themekit-fix1/` (`mut/` the mutant logs, `ctl/` the control runs, `tb/` theme-base's
b12cfca themes from `git archive`, used as `LCO_PROBE_THEMES` and `--builtin`).

## Verification 1

Every finding was taken as real; none is answered as wrong. "Shown to fail" names the run before the fix (the
parent's code, or a mutant that reverts the hunk).

| Id | Outcome | What changed | Test (shown to fail) |
|---|---|---|---|
| p4-themekit-v1-spec-1 | fixed | `library-tabs-many` walks the strip with the same keys on every look: `script = "Up Up Right*39"` (Up to the group header, Up into the strip, 39 Right; the mock groups the library), control `without = { script = "Up Up" }` (the strip on its first tab); step 1's contract note 3 withdrawn, TK-5 superseded (TK-37) | `the_tab_state_script_reaches_the_last_tab_on_every_look` (probe.rs, waits for theme-base like the probe ids). On theme-base's tree with `RB*39`: FAILED on all five (`_probe-orbit` and `_probe-blades`: `Nav.go(categories, )`, tab 0 active; base, handheld, flow: tab 39 but the focus left in the grid); with the new script: ok on all five. `golden_negative_control_library-tabs-many` renders: PASS on theme-base's base (the strip scrolled to "CATEGORY 37" with the focus ring, the control on "ALL"; `ctl/tabs-many-a-vs-w.png`), FAIL on this branch's base, whose strip does not follow Up and Right yet: the control is now `control_pending = "theme-base"` (step 1 had it running with `RB*39`) |
| p4-themekit-v1-spec-2 | fixed | mock flag `no-glyph`: `Lco.icon("runner-...")` gives no image, the runner and its chip text stay; `library-focus-wine` has `without = { flags = ["no-glyph"] }` and `control_pending = "theme-base"` (no theme ships a runner glyph yet); `library-focus-chip` has `without = { flags = ["no-runner-label"] }` (the chip text alone goes, the focus ring stays) | `the_control_flags_remove_one_element_each`. Renders on scratch variants of this branch's base (`ctl/run.log`): the new wine control FAILS on the plain base (no glyph) and PASSES on a variant that draws `Lco.icon("runner-wine")` next to the chip; the old control (`runner-unknown`) PASSED on the plain base. The new chip control PASSES on base and FAILS on a variant whose chip text is empty; the old control (`focus = 1`) PASSED on that variant |
| p4-themekit-v1-defects-10 | fixed | the same change as spec-2 | the same |
| p4-themekit-v1-spec-3 | fixed | `crates/lco-themes/build.rs` compiles `host.slint` with element debug info, always (record SP-2's exact text); cost: the debug `lco-theme` +18 KB of 678 MB, the generated `host.rs` +12 KB | `the_host_window_is_found_by_its_labels` (hosting.rs: the host's toast, the confirmation window's title, Cancel and Delete, the safe screen, and no "debug info" log line): FAILED before the change (the toast found 0 times), ok after; `cargo test -p lco-ui` 599 passed with it |
| p4-themekit-v1-spec-5 | fixed | `confirm-command` has `confirm = true` and no `dialog`; the strict block regenerated (`confirm-buttons` for the five themes, no `dialog-buttons` line); `states.py check` refuses case `confirm-open` without `confirm = true`, `confirm = true` without that case, and `dialog = true` without `layer = "dialog"` | harness line "the app's confirmation window needs confirm = true ..." FAILED with the rule off (`mut/harness-window-rule-off.log`); `states.py check` on the old row prints two FAIL lines |
| p4-themekit-v1-defects-4 | fixed | the same change as spec-5 | the same |
| p4-themekit-v1-spec-6 | fixed | `lco_themes::conformance::text_floor` (the text floor of `lco-theme conformance`, the same function, without the key checks); `probe_themes_render` runs it on base and the four probes before the harness and fails on any line | `the_text_floor_alone_passes_base_and_fails_a_short_text` (FAILED with the floor set to 0). `probe_themes_render` on theme-base's tree: `text floor []` (base and the four probes pass; the test still fails there on the missing baselines, as before); on a copy whose `_probe-orbit` library has one 4 px text: two `FAIL text floor _probe-orbit` lines (`floor-probes.log`) |
| p4-themekit-v1-spec-7 | fixed (the mock's part) | the main-menu row "Hidden games (0)" is greyed with the hint "No games are hidden"; flag `hide-toast`, and the case `hidden`, show "Mock Game 03 hidden. Find it in Main menu > Hidden games" with `action-label` Undo (so `ToastItem.action-label` left the allow-list of `misc.rs`, M0-4); `Actions.invoke` of `game.hide`, `game.unhide`, `game.play` or `game.stop` closes the menu; on route `hidden` the mock sends `group-by` none and no groups; `Toasts.items` moved to the refresh so a flag set after the wiring shows; `contract_hidden` checks the menu is closed after Unhide and that the Hidden view has no group header | `the_mock_plays_the_hidden_games_flow`, `the_mock_writes_every_struct_member_of_the_contract_in_some_case` (FAILED on `ToastItem.action-label` with the hidden case's toast removed, `mut/action-label-mutant.log`); 9 mutants of the mock changes, all killed (`mut/mock-mutants.log`; `probe_input_contract` on theme-base's tree also kills the open-menu mutant). The app's own behaviour stays ui's (`ui_hide_toast_says_where`, `ui_hide_closes_menu_refocus`, `ui_main_menu_hidden_row`) |
| p4-themekit-v1-defects-1 | fixed | `analyze::entry_files`: the files the compiled entry uses (the entry, the theme's own or inherited and served at the theme's path, then every relative import, followed through other files, with the loader's per-file fallback). `params_pages`: the provider is the theme that serves the `screens/categories.slint` the entry reaches, else the theme whose entry is compiled | `the_params_pages_follow_the_entry_that_draws_categories` (over a base that declares 1.2 params: an inline 1.1 theme like `_golden-api1` gets `params_pages()` false, an inline 1.2 theme without the key exits 1 with D65, a child on base's entry gets true): FAILED on the parent's analyzer (`inline-old` true). On theme-base's tree `_golden-api1` now prints "params pages not declared by golden-api1" |
| p4-themekit-v1-defects-2 | fixed | `lco-theme dev` gives the state a deadline only with `--snapshot` (`DevState.deadline`); a live session, with `--focus` and `--script` too, keeps running and reloads on save | `dev_reads_a_golden_state_and_a_snapshot_is_still_small_and_calm` (the deadline with `--snapshot`, none for three live command lines): FAILED with the deadline always set (`mut/dev-deadline-mutant.log`). Hidden run (`devfx/`): a refused theme without `--snapshot` and `--exit-after-ms 70000` ended rc 0 after 75 s with no "was not drawn" line; the verifier's run of the parent ended rc 1 after 64 s |
| p4-themekit-v1-defects-3 | fixed | `nav_zone_diags` counts a `Nav.zone` write only in the files the entry uses (`entry_files`); the unknown-name warnings still read the theme's own files | `theme_check_warns_no_zone`, extended: next to the repo's real base an inline theme that writes no zone gets the warning, a child on base's files does not: FAILED on the parent (no warning). `_golden-api1`, `_golden-api11` and `_golden-api12` now get the warning (they write no zone) |
| p4-themekit-v1-defects-5 | fixed | `--update` merges into `UPDATED.txt` by (state, theme): a pair re-baselined again replaces its line, the other lines (and the note an author wrote after one) stay, a pair changed back to its signed picture leaves; the picture a pair had before its first change is kept in `target/golden/update-before/` and the line is measured against it; the sheet shows every listed pair; `run.sh --clear-updated` (`states.py clear-updated`) empties the list after the integrator signed it | harness lines "a second --update run keeps the first run's pair and its note, and the sheet shows both", "a pair re-baselined twice keeps one line", "clear-updated empties the list", "a pair is measured against its signed picture ...": the first FAILED with the merge removed (`mut/harness-no-merge.log`) |
| p4-themekit-v1-defects-6 | fixed | an entry that reaches no screen file draws a screen only where a file it uses compares `Nav.route` or `Nav.layer` with the screen's id (comments skipped; the toast: it reads `Toasts.items`), else the screen is MISSING; screens reached through a component file count (the walk) | `screens_require_counts_an_inline_entry_only_for_the_screens_it_draws` (an inline entry with three screens and the toast: the other ten MISSING, exit 1; an inline entry with all 14: exit 0; an entry that imports every screen through `components/pages.slint`: own and fallback files listed, exit 0): FAILED on the parent. `_golden-api1` and `_golden-api12` now fail `screens --require 1.2` (they draw no route or layer); the gate's `screens --require 1.2` runs only base and the probes, which pass on theme-base's tree |
| p4-themekit-v1-defects-7 | fixed | mock flag `no-before-cursor` (`TextEntry.before-cursor` empty, the value and the caret stay), so theme-base can write `text-entry-long`'s control (contract note 2) | `the_control_flags_remove_one_element_each` (the mutant that keeps the text: killed) |

Suite run on this branch (2026-11-24, after the last fix commit): `cargo fmt --check` clean;
`GOLDEN_ALLOW_PENDING=1 cargo test -p lco-themes` 232 tests in 21 binaries ok (without the variable the four
probe.rs ids fail at once, `pending theme-base`, as 12.1 requires); `cargo clippy -p lco-themes --all-targets
-D warnings` clean; `cargo test -p lco-ui` 599 ok (with the debug-info host); `make JOBS=3 theme-check` ok;
`GOLDEN_ALLOW_PENDING=1 make JOBS=3 golden` exit 0 (the self-tests: `golden_every_region_has_control`,
`golden_env_font_change_exits_3`, `golden_twice_in_make`, `golden_hint_region_catches_label_change`, the
harness (11 ok lines) and `golden_negative_control_library-focus-chip` PASS; the controls of
`library-tabs-many`, `library-focus-wine`, `add-to-category-long`, `badges-tile` SKIP pending theme-base and
`confirm-command` pending ui-confirm; the 53 scenarios rendered twice, exact and equal to the goldens; 90 state
pairs SKIP pending); `tests/golden/api.sh` exit 0 (26 pictures exact twice and equal to the goldens);
`check-docs.py` (also `--strict`), `check-secrets.py`, `test-compare.py`, `gen-theme-api-doc.py --check` ok;
`git status` clean after the goldens. Not run: `make golden-real` (`real.sh` and `real_states.py` unchanged),
`make check-partial` (the gate is not merged here), the release build.

## Decisions (verification 1)

* **TK-29 one walk for the three checks.** `analyze::entry_files` reads what the loader would compile: the entry
  (served at the theme's own path, so its imports start at the theme even when the file is an ancestor's), then
  each relative `.slint` import resolved from the file that imports it, with the per-file fallback. `@lco/`
  imports are left out (the library writes no zone and draws no screen). `screens --require`, `params_pages`
  and the `Nav.zone` warning all use it; with no entry anywhere the zone check falls back to the whole chain.
* **TK-30 an inline screen is a comparison.** For an entry that reaches no screen file, a screen counts only
  where a file it uses compares `Nav.route` or `Nav.layer` with the id (`==`, either side; a comment does not
  count); for the toast, a read of `Toasts.items`. A text search: a theme that compares through a property
  (`property route: Nav.route`) is reported MISSING, the safe side. An entry that imports some screen files
  keeps the old rule (a screen is its file or missing).
* **TK-31 only a picture waits.** The 60 s state deadline belongs to `--snapshot`; a live `dev` session never
  quits by itself (it reloads on save), with or without `--focus` and `--script`.
* **TK-32 the host's debug info is always on** (SP-2 allows always or a feature): a feature needs a line in
  lco-ui's `Cargo.toml` (ui's file) and gains 18 KB; the release app carries the element names of the host
  window, nothing else changes at run time.
* **TK-33 `UPDATED.txt` is a list since the last signature**, not the last run: theme-base re-baselines one theme
  per run (step 1 contract note 6). The before pictures live in `target/golden/update-before/` (per worktree;
  the integrator who signs in another worktree regenerates the sheet with the same list there: not built).
* **TK-34 a control removes one element through a flag**, not through another case: `no-glyph` (spec 10.3: a
  chip cannot stand in for a glyph), `no-runner-label`, `no-before-cursor`. The glyph control waits for
  theme-base (`control_pending`), because no theme draws a runner glyph yet: it fails on base today, as it must.
* **TK-35 the probes' text floor is conformance's own** (`conformance::text_floor`, one function shared with
  `lco-theme conformance`), run by `probe_themes_render` in-process before the golden harness.
* **TK-36 the mock closes the menu as the app does** on `game.hide`, `game.unhide`, `game.play`, `game.stop`
  (not on Favourite), sends a flat Hidden view, and shows the hide toast through a flag (the app builds the toast
  text; the mock shows the text the spec gives so themes can draw it).
* **TK-37 the tab state walks the strip** with `Up Up Right*39` on every look: the mock groups the library by
  runner, so the first Up reaches the group header and the second the strip (`contract_zones` checks the same
  path on base and the four probes).
* `self_test_controls` reads the themes from `--themes` (it read `themes/` always), so a control can be run on
  another tree.

## Contract notes (verification 1)

1. **ui:** `crates/lco-ui/src/drawn.rs`, module comment: replace "Only the interpreted theme has element debug
   info (the interpreter always compiles with it); the compiled host's own items are walked but never match."
   with "The interpreted theme and the compiled host both have element debug info (the host since record SP-2),
   so the host's toast, safe screen and confirmation window are found too." The e2e ids that read the host's
   toast, safe screen or confirmation window no longer wait for F2.
2. **theme-base:** (a) `library-focus-wine`'s control waits for a runner glyph: ship the glyph art where
   `Lco.icon` finds it (`themes/base/icons/runner-<id>.svg`) and draw it next to the chip on the focused tile, then
   remove `control_pending = "theme-base"` from the row when `tests/golden/run.sh --self-test
   golden_negative_control_library-focus-wine` passes; (b) `text-entry-long` in `states-base.toml`:
   `without = { flags = ["no-before-cursor"] }`; (c) a state that shows the hide toast takes
   `flags = ["hide-toast"]`; (d) the probes and base of b12cfca pass the text floor of `probe_themes_render`;
   (e) re-baseline per theme as before: the list now keeps every run's pairs until `run.sh --clear-updated`.
3. **lead, spec 10.3 "Focus position":** replace "(the `script` holds 39 `Down` presses, or 39 `Right` for the tab
   strip, recorded in the mock log)" with "(the `script` holds 39 `Down` presses, or for the tab strip Up into the
   strip and 39 `Right`, recorded in the mock log; on Orbit and Silver Blades LB/RB change roots, 6.5)".
4. **lead, spec 10.3 "Review rule for `--update`":** after "it writes `tests/golden/UPDATED.txt` (state, changed
   pixels, region result)" add "(each run adds its pairs to the list, measured against the picture last signed;
   `tests/golden/run.sh --clear-updated` empties it after the integrator signed it)".
5. **lead, spec 10.4:** after "exits 1 on a missing screen" add "(an entry that reaches no screen file draws a
   screen only where it compares `Nav.route` or `Nav.layer` with its id)".

## Final-round items (verification 1)

None new.

## Open items (verification 1)

* `golden_negative_control_library-focus-wine` waits for theme-base's glyph art (`control_pending`); on this
  branch's base it FAILS, as it must.
* The real app's hide toast, the greyed row's hint and the menu closing after Hide or Unhide are ui's
  (`ui_hide_toast_says_where`, `ui_hide_closes_menu_refocus`, `ui_main_menu_hidden_row`); the mock now shows the
  same, so themes can be drawn and checked against it. Not verified here in the real app.
* `make check-partial MERGE=themekit` not run (the gate is not merged into this branch).

## Files touched outside this row's list (verification 1)

`crates/lco-themes/build.rs` (F2: the record gives it to themekit), `crates/lco-themes/src/conformance.rs`
(`text_floor`, the floor moved into a function the driver still calls), new tests in
`crates/lco-themes/tests/hosting.rs` and `conformance.rs`. No contract file was edited.

# Phase 4 row "themekit", verification 2 fixes (M1)

Label p4-themekit-fix2, 2026-11-24, branch `phase4-themekit`; commits 6126e04 and ef83874 (`p4 themekit: fix ...`)
and this record. Every render and GUI run was hidden (`tests/bench/run-hidden.sh`, nested `kwin_wayland --virtual`)
or on the testing backend; no window on the desktop, no uinput device, no network. No branch was merged. Scratch,
logs and mutants: `~/Dev/sandbox/lco-p4/p4-themekit-fix2/` (`mut/` the mutant logs and runners, `vis/` hidden
renders of the new states on theme-base's base, `tb/` theme-base's b12cfca themes from `git archive`).

## Verification 2

Every finding was taken as real; none is answered as wrong. "Shown to fail" names the mutant that reverts the hunk
(the new tests use the new mock calls, so they cannot build on the parent) or a run of the parent's code.

| Id | Outcome | What changed | Test (shown to fail) |
|---|---|---|---|
| p4-themekit-v2-spec-1 | fixed | the mock has the data of the seven base-only states, each reached as the schema comment of `tests/golden/states.toml` says: **submenu-status** (layer `submenu`, layer_params `game.status`: the four statuses of the organizer with the radio mark, `checked`, on the focused game's own, then Clear; `Actions.menu-depth` 2, 1 for the menu itself; `Actions.open-sub("game.status", key)` and `Actions.invoke("game.status", ..)` open it from the menu, B returns to the menu, a status closes both); **context-menu-category-view** (route `collection`, params `cat1`: view kind `category`, so the menu has Remove from category after Add to category; not in a playlist or All); **properties-restore-list** (layer `picker`, layer_params `props-restore`: four backups, newest first, two greyed "From an earlier install", the oldest "Original"; title "Restore previous"); **properties-steam** (route `properties`, params `g1-0000000000000002`: the form follows the route's game, Mock Game 02 runs on Steam: game Arguments, "Steam client arguments", the info row "Steam keeps its own per-game launch options; this app does not read them", the Steam runner page and Advanced rows of Lutris's `steam.py`); **properties-no-helper** (case `no-helper`: Launch info block, the row "Lutris options are not available. Cause: helper file missing at ...", the install path in the footer, the Organize page); **properties-overwritten-prompt** (case `overwritten-prompt`: the app's window asks "Your change was overwritten, saved again?", Save again, a plain row and a secret row "set, enter it again"; `ConfirmQuestion.cancel` is "Not now", which the host cannot draw yet: contract note 1); **playlist-empty** (route `collection`, params `pl2`, a new playlist no game matches, off the tab strip: `playlist-empty`; params `cat3` gives `empty-category`); a collection view lists its own games and its group headers hold only those | `the_mock_has_the_data_of_the_base_only_states` (themekit_p4.rs): 10 mutants, each reverting one hunk, all killed (`mut/mutants.log`: submenu rows, menu-depth, Remove from category, restore picker, form per game, no-helper row, overwritten question, empty reasons, group headers, B on the submenu). Hidden renders on theme-base's b12cfca base show each (`vis/sheet0.png` to `sheet2.png`) |
| p4-themekit-v2-spec-3 | fixed | the state key `page` (the Properties form's page id; `lco-theme dev --page`, route `properties` only; `MockApp::set_form_page`): Rust owns the page (6.2), so a state sets it as data and not with a theme's page keys; `properties-launch` has `page = "system"`: the System page of the form-dirty case holds the dirty pairs row, the inherited rows, a pair with an error and `pairs`, which 6.2 keeps off the Launch page (contract note 2 for 10.3's text); `states.py check` refuses a page off the Properties route | `the_properties_launch_state_shows_a_pairs_row` (reads the row from states.toml): FAILED before `page = "system"` was added, and with the mutants `M13-set-form-page` and `M13b-states-page`; `dev_refuses_...` (lco-theme.rs) with `M16-dev-page-flag`; the harness line "a page needs the Properties route and is passed as --page" with `P5`, `P7` (`mut/page-rule.log`). The hidden render of properties-launch on theme-base's base shows the pairs (`vis/sheet0.png`) |
| p4-themekit-v2-spec-4 | fixed | `real.sh --state <s> --update` (`real_states.py`) writes the pair `real:<s> base` into `tests/golden/UPDATED.txt` with its changed pixels and the region result, measured against the signed picture (kept under `target/golden/update-before/real/`), and the sheet shows it (`states.update_pair`, `write_updated`, one list for the mock and the real states); `--updated F` for a scratch list | real harness lines "--update writes the baseline and lists it in UPDATED.txt" and "a re-baseline lists the pair against its signed picture and makes the sheet": both FAILED with the old copy-only branch (`mut/P3-real-update-copy-only.log`); ok after (`real-harness.log`, 5 ok lines, the real app in nested KWin) |
| p4-themekit-v2-spec-5 | fixed | `Actions.invoke` of `nav.hidden`, `nav.categories`, `nav.library`, `nav.home` and `nav.settings` goes to the page and closes the layers, as the app's `Hub::go`; `nav.power` opens the power menu; `game.properties` opens Properties for the key | `the_mock_plays_the_hidden_games_flow`, extended (the main menu open, A on each: route and layer; the Hidden view is on the stack and lists the three): FAILED with `M10-nav-invoke` |
| p4-themekit-v2-defects-1 | fixed | `update_pair`: a listed pair whose kept before picture is gone is measured against its signed picture from git, the baseline at the newest commit whose UPDATED.txt lists nothing (the last `clear-updated`, or before the first listing), which works in any worktree; with no signed picture anywhere the pair stays listed as `unknown`, never measured against the unsigned baseline; the sheet takes its before pictures from git the same way, so the integrator's sheet has them | harness line "a listed pair whose kept before picture is gone stays listed, measured against its signed picture from git": FAILED with each of the mutants P1 (no git lookup), P2 (no `unknown` line) and P4 (sheet without git) (`mut/py-mutants.log`); the verifier's script on the parent's `states.py` drops the pair, on this one it stays (`mut/defects-1-updated-drop.log`) |
| p4-themekit-v2-defects-4 | fixed | the hide toast and the Undo row of the same hide name the last hidden game of the case (Mock Game 14 of 4, 9, 14); `--flag hide-toast` in a case without hidden games is refused (`MockFlags::fit`, exit 2), and set at run time in such a case shows the case's own toast; without hidden games the `undo` flag's row is "Undo: Preset Wine only saved" (6.7), never a hide of a game still in the Library | `the_mock_plays_the_hidden_games_flow`, extended (the toast's game is in the Hidden view; the Undo row; `fit`): FAILED with `M11-toast-name`, `M12-flag-fit`, `M15-undo-label`; `dev_refuses_...` with `M12b-flag-fit-cli` |

Suite run on this branch (2026-11-24, after the last fix commit): `cargo fmt --check` clean; `cargo clippy -p
lco-themes --all-targets -D warnings` clean; `GOLDEN_ALLOW_PENDING=1 cargo test -p lco-themes` 234 tests in 21
binaries ok (without the variable the four probe.rs ids fail at once, `pending theme-base`, as 12.1 requires);
`probe.rs` with `LCO_PROBE_THEMES` on theme-base's b12cfca tree: `probe_params_pages`, `probe_input_contract` (with the
new Undo label) and the tab-state test ok, `probe_themes_render` fails only on the pending rows and missing baselines,
as before (`text floor []`); `make JOBS=3 theme-check` ok, and `lco-theme check` and `conformance` ok on theme-base's
base and the four probes; `tests/golden/run.sh --self-test` for each `golden_*` id: the four harness ids, the harness
(13 ok lines) and `golden_negative_control_library-focus-chip` PASS, the controls of `library-tabs-many`,
`library-focus-wine`, `add-to-category-long`, `badges-tile` SKIP pending theme-base and `confirm-command` pending
ui-confirm; `GOLDEN_ALLOW_PENDING=1 make JOBS=3 golden`: the self-tests as above, the 53 scenarios rendered twice,
exact and equal to the goldens, 90 state pairs SKIP pending, no error; `tests/golden/real.sh --self-test harness` 5 ok
lines; `tests/golden/api.sh`: see the record line. Not run: `make golden-real` beyond the harness (the seven rows are
pending ui), `make check-partial` (the gate is not merged here), the release build.

## Decisions (verification 2)

* **TK-38 the Properties form follows the route's game** (`Nav.params` is the game key, as the app's
  `game.properties` opens it; no key: the first game) and its runner: Wine and Steam have five pages, a runner without
  options (Linux, an unknown id) no Runner page (6.2: a page with no rows is not shown), the `no-helper` case Launch and
  Organize only. The Steam rows are Lutris's own (`lutris/runners/steam.py`: `args`, `start_in_big_picture`, `appid`,
  `run_without_steam`, `steamless_binary`). The Organize page's status follows the game.
* **TK-39 a collection view lists its own games**: Favourites the favourites, Recent the first ten, a category or a
  playlist as many games as its count, an unknown id All; the group headers hold only the view's games (a group with
  none is left out, 6.8). Its empty reason: `empty-category` or `playlist-empty`, except in the `empty` case, which has
  a filter on (`filtered-out`, with Clear filters); `Library.empty-action` follows the reason.
* **TK-40 one more playlist, unpinned**: `pl2` "Linux co-op" (count 0) is listed on the Categories page and is not a
  tab (D17, D80), so the tab strip and every tab state are unchanged.
* **TK-41 `menu-depth` is 1 for a menu and 2 for its submenu**, as the app's hub sends it and
  `docs/themes/guide.md` says ("Actions.menu then holds the children with menu-depth 2"); the finding's fix text said
  1 for the submenu. The submenu's row ids `status.<id>` and `status.clear` are the mock's own (the app's are ui's; a
  theme only draws the rows and invokes their ids).
* **TK-42 the hide toast's game is a hidden one** (the last of the case); the flag cannot show a toast about a game
  that is still in the Library: `lco-theme dev` refuses it, the mock shows the case's own toast.
* **TK-43 the mock moves like the app on the main menu and the submenu**: `nav.*` go and close the layers,
  `nav.power` opens its menu, B, `Nav.close-layer` and `Actions.close` on the submenu return to the menu (6.1), a
  status closes both. `lco-theme conformance` now expects B on the submenu to leave the menu open
  (`conformance.rs`).
* **TK-44 a state picks the Properties page as data** (`page`, `lco-theme dev --page`): Rust owns the page id (6.2),
  so a golden does not depend on how a look maps its page keys.
* **TK-45 the signed picture is in git**: the baseline at the newest commit whose UPDATED.txt lists nothing. A listed
  pair whose kept picture is gone is measured against it; with none anywhere it stays listed `unknown`. Real-app pairs
  are `real:<state> base` in the same list and sheet (one place to sign), their before pictures under
  `update-before/real/`.

## Contract notes (verification 2)

1. **ui (the confirmation layer, host.rs and host.slint):** give the app's confirmation window a cancel label:
   `ThemeHost::confirm(title, body, allow_label, cancel_label, done)` and in `host.slint` `in property <string>
   confirm-cancel: "Cancel";` passed to `ConfirmScreen` (its Cancel button's text), so the overwritten-change question
   says "Not now" (6.2, kind `overwritten-resave`). Then `lco-theme dev` passes `q.cancel` (one line in
   `crates/lco-themes/src/bin/lco-theme.rs`, at `host.confirm(&q.title, &q.body, &q.allow, ..)`). Until then
   `properties-overwritten-prompt` shows Cancel.
2. **lead, spec 10.3 probe set:** replace "`properties-launch` (dirty row, inherited row, error row, `pairs`)" with
   "`properties-launch` (the System page of the form-dirty case, `page = "system"`: a dirty pairs row, an inherited
   row, a pair with an error, `pairs`; 6.2 keeps env pairs off the Launch page)"; and in "State injection" after
   "`focus` (a key, an index or `last`)," add "`page` (the Properties form's page id, `lco-theme dev --page`),", and
   after "`LutrisOpen` (the process list says Lutris runs)" add ", `NoHelper` (the helper is missing),
   `OverwrittenPrompt` (the app's window asks to save an overwritten change again)".
3. **theme-base:** (a) write the seven rows in `states-base.toml` as the schema comment of `states.toml` gives them
   (`properties-overwritten-prompt` with `confirm = true` and `pending = "ui-confirm"`, like the other app-window
   states); (b) base elides a long info row at the row's width (the no-helper cause and the Steam note are cut,
   `vis/sheet0.png`, `sheet1.png`): wrap info rows or give them the full width.

## Final-round items (verification 2)

None new.

## Open items (verification 2)

* `properties-overwritten-prompt` shows Cancel, not "Not now", until ui's host takes the cancel label (contract
  note 1).
* The mock's Status submenu ids are its own; the app's are ui's (no theme depends on them).

## Files touched outside this row's list (verification 2)

`crates/lco-themes/src/conformance.rs` (B on the submenu returns to its menu, TK-43). No contract file was edited.

# Phase 4 row "themekit", verification 3 fixes (M1)

Label p4-themekit-fix3, 2026-11-24, branch `phase4-themekit`; commits ed3cb6a, 795db9f, 2d71f7c and 01a5de7 (`p4
themekit: fix ...`) and this record. Every render and GUI run was hidden (`tests/bench/run-hidden.sh`, nested `kwin_wayland
--virtual`) or on the testing backend; no window on the desktop, no uinput device, no network. No branch was merged.
Scratch, logs and mutants: `~/Dev/sandbox/lco-p4/p4-themekit-fix3/` (`mut/` the mutant logs, `py/` the
runners of the new harness lines, `tb/` theme-base's b12cfca themes from `git archive`, `ctl/` the picker control on
them).

## Verification 3

Every finding was taken as real; none is answered as wrong. spec-3 is fixed with 40 Down, not the 39 the finding
proposed: the add-to-category picker has "New category..." first, so 40 categories are 41 rows (TK-47). "Shown to
fail" names the mutant that reverts the hunk; every mutant was killed.

| Id | Outcome | What changed | Test (shown to fail) |
|---|---|---|---|
| p4-themekit-v3-spec-2 | fixed | the fixed list of `states.py` requires the pair (`confirm-over-hostile`, `_test-hostile`), not (`confirm-over-hostile`, base): `REQUIRED_BASE_THEME`; a row drawn in base alone now fails "the row draws it in ['base'] only". The schema comment of `tests/golden/states.toml` says how theme-base writes the row (`themes = ["_test-hostile"]`, route library, case `confirm-open`, `confirm = true`, and `[regions.hint-bar] rect._test-hostile` in `states-base.toml`; `confirm-buttons` has `rect."*"`). With theme-base's tree, `probe_themes_render` lists `golden:confirm-over-hostile _test-hostile` pending theme-base | harness line "confirm-over-hostile is required in _test-hostile, as states-base.toml writes it" (`self_test_hostile_pair`: the verifier's row checks clean, gives the hostile pair with every region measured, and the base-only row fails): FAILED with `M2-hostile-base` (the old `(n, "base")`), `mut/harness-lines.log` |
| p4-themekit-v3-spec-3 | fixed | `add-to-category-long` is written as keys: `script = "Down*40"`, no `focus`, `without = { script = "" }` (still `pending` and `control_pending` theme-base). The picker opens on row 0, "New category...", so the 40 categories are rows 1 to 40 and 40 Down reach the last (TK-47) | `the_long_picker_state_walks_to_its_last_row` (themekit_p4.rs, runs on this branch: no `focus`, only Down, one per row after the first of the mock's picker, an empty control): FAILED with the parent's row (`M5-parent-row`: "a fixed focus") and with the finding's `Down*39` (`M4-down39`: 39 against 40). `the_picker_state_script_reaches_the_last_row_on_every_look` (probe.rs, `[probe_tests]` pending theme-base; ok with `LCO_PROBE_THEMES` on theme-base's b12cfca tree: after the script Return gives `Picker.toggle-id(cat39)` on all five looks, after the control `Picker.toggle-id(new)`): FAILED with `M5` (no script) and with `M4` (`toggle-id(cat38)` on every look). On theme-base's tree `golden_negative_control_add-to-category-long` passes with the marks removed (`ctl/control-tb.log`; `ctl/picker-a-vs-w.png`: Category 040 focused at the bottom of the scrolled list against "New category..." on top) |
| p4-themekit-v3-spec-5 | fixed | the mock draws a Steam game as 5.5 (D76, R1-6) says the app does: `playtime-s` -1, "Playtime unknown", the subtitle "Steam" (no playtime part), `last-played-s` -1, "Last started in Lutris: 2 days ago", or "Unknown" for the four Steam games Lutris never started (8, 17, 26, 35); the page of a Steam game has play time and last played unknown (play time's text "Playtime unknown") and the field `last_started_lutris` "Last started in Lutris" (provenance "Lutris, live") when Lutris holds a start. Other games are unchanged. No picture changes: the legacy scenarios and `api.sh` draw lco-ui's own mock, and no mock state has a baseline | `the_mock_shows_steam_time_as_unknown` (themekit_p4.rs): FAILED with `M6-game-row-steam` (the tile), `M7-fields-steam` (the page) and `M7b-no-unknown-start` (no "Unknown" tile) |
| p4-themekit-v3-spec-6 | fixed | `LONG_ARGS` is exactly 150 characters (`-dx12` dropped, `-fps90` now `-fps120`), so `text-entry-long` has its caret at 147 | `the_control_flags_remove_one_element_each`, extended: the value is 150 characters, `TextEntry.cursor` 147, `before-cursor` 147 characters: FAILED with `M8-long-args-155` (155 against 150) |
| p4-themekit-v3-defects-1 | fixed | `update_pair` removes the kept before picture of a pair `UPDATED.txt` does not name before it measures, so an unlisted pair is measured against the baseline it replaces, which is then kept. The same hole with the pair listed (a merge brings another worktree's listing of the pair after a newer signature, while this target still keeps the picture of the earlier one) is closed too: a kept picture is stamped with its signature (`signature_of`: the `signed_rev` commit, "-" outside git; `<keep>.signed`), and `update_pair` and the sheet drop one of another signature, or with no stamp, and use the signed picture from git (TK-49) | harness line "a pair the list does not name is measured against its baseline, not a kept picture of an earlier signed listing" (`self_test_stale_keep`, the verifier's scenario: A signed, `--update` to B listed with A kept, the list reset to its header as a merge leaves it, `--update` back to A): ok gives `g-one base 100 changed: hint-bar` with B kept and the sheet made; FAILED with `M1-stale-keep` and `M1b-no-drop` (the removal reverted: run 2 lists nothing). Harness line "a listed pair whose kept picture is of an earlier signature is measured against the signed picture from git" (`self_test_merged_listing`, a scratch git repository: A signed, B listed, B signed by a merge, another listing of the pair merged, `--update` back to A): ok gives the sheet's before picture B and `g-one base 100 changed: hint-bar`; FAILED with `M9-no-stamp-check` (run 2 lists nothing) and `M9b-sheet-no-stamp` (the sheet shows A) (`mut/harness-lines.log`, `mut/keep-stamp-lines.log`) |
| p4-themekit-v3-defects-2 | fixed | `real_states.py cmd_run` runs `compare.env_check` for `--update` too, as `states.py run_pairs` does | real harness line "--update under a changed font environment exits 3 and writes no baseline" (`env_pin_on_update`: `GOLDEN_ENV` with one font hash changed, a scratch row file, golden folder and list): ok gives rc 3, "golden environment changed: font" first, no baseline, nothing listed; FAILED with `M3-real-env-pin` (the old `if not o.update`: rc 0, the real app rendered hidden and the baseline written and listed, `mut/M3-real-env-pin.log`) |

Suite run on this branch (2026-11-24, after the last fix commit 01a5de7): `cargo fmt --check` clean; `cargo clippy -p
lco-themes --all-targets -D warnings` clean; `GOLDEN_ALLOW_PENDING=1 cargo test -p lco-themes` 237 tests in 21
binaries ok (without the variable the five probe.rs tests fail at once, `pending theme-base`, as 12.1 requires);
`probe.rs` with `LCO_PROBE_THEMES` on theme-base's b12cfca tree: `probe_params_pages`, `probe_input_contract`, the tab
and the new picker test ok, `probe_themes_render` fails only on the pending rows (`text floor []`; the fixed list now
names `golden:confirm-over-hostile _test-hostile`); `make JOBS=3 theme-check` ok, and `lco-theme check` and
`conformance` ok on theme-base's base and the four probes; `tests/golden/run.sh --self-test` for each `golden_*` id:
the four harness ids PASS, the harness 15 ok lines (16 with the signature line, in `make golden`),
`golden_negative_control_library-focus-chip` PASS, the controls of `library-tabs-many`, `library-focus-wine`,
`add-to-category-long`, `badges-tile` SKIP pending theme-base and `confirm-command` pending ui-confirm
(`add-to-category-long`'s control PASSES on theme-base's tree with its marks removed); `GOLDEN_ALLOW_PENDING=1 make
JOBS=3 golden` exit 0: the self-tests as above, the 53 scenarios rendered twice, exact and equal to the goldens, 90
state pairs SKIP pending; `tests/golden/api.sh` exit 0 (26 pictures exact twice and equal to the goldens);
`tests/golden/real.sh --self-test harness` 6 ok lines (the real app in nested KWin). No golden picture changed. Not
run: `make check-partial` (the gate is not merged here), `make golden-real` beyond the harness (the seven rows are
pending ui), the release build.

## Decisions (verification 3)

* **TK-46 the hostile state's pair is the hostile theme's.** 10.3 lists `confirm-over-hostile` under "Base only" but
  defines it as the app's window on top of the hostile theme; a picture over base does not show that state, so the
  fixed list names `_test-hostile` for it (`REQUIRED_BASE_THEME`). A row may also draw it in base; only the hostile
  pair is required. The pair stays pending theme-base until `states-base.toml` exists, like the other base-only
  pairs (theme-base owns `themes/_test-hostile`).
* **TK-47 a long list's script presses one Down per row after the first.** 10.3 "Focus position" says 39 Down for a
  40-row state; the add-to-category picker has "New category..." first (6.x layer `add-to-category`), so the probe
  set's "40 categories, focus on the last row" is 41 rows and needs 40 Down. The probe test checks the row the golden
  draws: after its script, A toggles the last category on every look. `library-tabs-many` keeps `Right*39` (40 tabs).
* **TK-48 the mock's Steam game is unknown, as the app's is to be.** The mock is what themes are previewed and
  checked with, so it follows 5.5: the tile's sentinel and texts, and the page's unknown fields with the separate
  "Last started in Lutris" field. The date text is the mock's own ("2 days ago" on the tile, "12 Mar 2026" on the
  page, as for the other games); four Steam games have no Lutris start, so "Unknown" is drawn too.
* **TK-49 a kept before picture belongs to the current listing only.** A pair the list does not name has nothing to
  review, so its kept picture is stale by definition and is removed before measuring. A pair the list names uses its
  kept picture only when the picture was kept under the current signature (the `signed_rev` commit, stamped in
  `<keep>.signed`; "-" outside git); otherwise the signed picture from git. A kept picture stays the reference
  within one signature because it can be the only record of a signature not yet committed (after `clear-updated`).
  Kept pictures from before this change have no stamp and are replaced from git once.

## Deviations (verification 3)

* `add-to-category-long` holds 40 Down, not the 39 of 10.3 "Focus position" (TK-47; contract note 1).

## Contract notes (verification 3)

1. **lead, spec 10.3 "Focus position":** replace "(the `script` holds 39 `Down` presses, or 39 `Right` for the tab
   strip, recorded in the mock log)" with "(the `script` holds one `Down` per row after the first, or one `Right`
   per tab after the first: 39 `Right` for the 40 tabs of `library-tabs-many`, 40 `Down` for `add-to-category-long`,
   whose picker has "New category..." above its 40 categories; recorded in the mock log)".
2. **lead, spec 10.3 "Base only":** after "`confirm-over-hostile` (the app's confirmation window on top of the hostile
   theme that draws a fake dialog" add "; drawn in `_test-hostile`, not base: its pair in the fixed list is
   (`confirm-over-hostile`, `_test-hostile`)".
3. **theme-base:** (a) write `confirm-over-hostile` in `states-base.toml` with `themes = ["_test-hostile"]`, route
   library, case `confirm-open`, `confirm = true`, `pending = "ui-confirm"` like the other app-window states, and add
   `[regions.hint-bar] rect._test-hostile = [x0, y0, x1, y1]` measured on that theme's picture; (b) the baseline of
   `add-to-category-long` is now drawn after 40 Down from the first row (on b12cfca the list scrolls and Category 040
   is focused at the bottom, `ctl/picker-a-vs-w.png`): measure `picker-focus-last` on it, then remove its `pending`
   and `control_pending`.

## Final-round items (verification 3)

None new.

## Open items (verification 3)

* For ui (5.5, not this row): the app's `game_row` in `crates/lco-ui/src/hub.rs` on this branch still writes a
  Steam game's `last-played-s` from Lutris, "Last played N days ago" and the subtitle "Steam, Playtime unknown";
  5.5 asks for -1, "Last started in Lutris: <date>" and "Steam" (tests `ui_game_row_unknown_playtime`,
  `ui_detail_fields_steam_unknown`). The mock now draws the 5.5 form.

## Files touched outside this row's list (verification 3)

None. `tests/golden/states.py` and `real_states.py` are the harness behind `run.sh` and `real.sh`;
`crates/lco-themes/tests/probe.rs` and `themekit_p4.rs` are this row's tests. No contract file was edited.
