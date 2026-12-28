> Historical: describes the old Hub host and themes deleted 2026-12-19; copy in ~/Documents/Foyer-shelved-themes-reference

# Phase 4 ui spike: the winit path (M1 step 0)

Spec 12.1 "M1 step 0" and 12.5: before M1 builds on them, find out whether the test commands of 10.2 work
in a real run of the app under the winit backend of the nested KWin, and whether the drawn-element tests
of 10.1 work under the testing backend. The answer decides the ten spike ids of `tests/lint/spike.ids`
(M0-17 in [record.md](record.md)).

Branch `phase4-ui` (worktree `.worktrees/p4-ui`), cut from `phase4` at 0ddc8af; the commits are
`p4 ui: spike ...`. Label p4-ui-spike, 2026-11-23. Only hidden runs (nested `kwin_wayland --virtual`
through `tests/bench/run-hidden.sh`); nothing ran on the real desktop.

**Result: all four cases work. All ten spike ids are `ok`; no id is replaced.** Two findings for other
rows (F1 theme-base, F2 themekit) and one driver bug fixed here (F3).

## Research first (what exists, what was reused)

| What | Found | Used |
|---|---|---|
| How Slint 1.19 reads elements | `i-slint-backend-testing` 1.19.0 (`search_api.rs`): `ElementHandle::find_by_accessible_label(&impl ElementRoot, ..)`; `ElementRoot` is implemented for every `ComponentHandle` and starts at the **window's** root component (`WindowInner::from_pub(window).component()`), then walks the item tree, dynamic trees included, so the theme instance inside the host's `ComponentContainer` is reached. It reads the item tree only and does not need the testing backend to be the platform, so it also reads a winit window. It needs element debug info: `slint-interpreter` always compiles with it (`component.rs`: `config.debug_info = true`), `slint_build::compile` does not unless asked (F2). It skips items that are not visible. | yes, as is (`crates/lco-ui/src/drawn.rs`) |
| Pointer input | `slint::Window::dispatch_event(WindowEvent::PointerMoved/PointerPressed/PointerReleased)` is backend independent (`WindowInner::process_mouse_input` in i-slint-core). Two traps read in i-slint-core 1.19: a `Flickable` that can pan holds a press back 100 ms (`FORWARD_DELAY`); a `FocusScope` with `focus-on-click` (the default) that does not have the focus takes a press for itself and eats it (F1). | yes |
| Driving a real app from outside | Slint's own `system-testing` and `mcp` features of the same crate (a test server over TCP, protobuf). They need `prost`, `protox` and more, none in `Cargo.lock`, and a server process. The repo's in-process `--script` driver (`crates/lco-ui/src/e2e.rs`) already runs inside the app's event loop. | no; extended `e2e.rs` instead |
| Keys from the nested compositor | KWin 6.8.2 (strings of `/usr/lib/libkwin.so.6`): no `zwp_virtual_keyboard_v1`, so `wtype` cannot work (and it is not installed); `org_kde_kwin_fake_input` exists but is a restricted interface; `ydotool` and `dotool` are uinput (not allowed). **libei through KWin's own EIS** (`org.kde.KWin.EIS.RemoteDesktop.connectToEIS` on the sandbox's private bus, never the user's) is already in the repo since phase 3: `tests/e2e/focus-client/eiinj.c` and `eistart.py`, used by `tests/e2e/focus.sh` for the Ctrl+Alt+Shift+F12 chord. | yes; `eiinj.c` got three commands (`r` Right, `e` Return, `R` Right held 1.5 s); its old commands are unchanged and `make e2e-focus` still passes |
| `app::build` under the testing backend | Already done by the M0 tests (`app.rs` `build_for_test`), but with `ThemeRoots::from_env()`, which lists the user's own theme and shipped-theme folders under `~/.local/share/lutris-console`. | `BuildOpts.test_dirs` added: tests pass the repo `themes/` only and a temp user-assets folder (`app::repo_roots`); `build_for_test` uses it too, so `cargo test` no longer reads the user's folders there |

## What the spike adds (the base the ui row builds on)

- **Cargo feature `e2e`** in `crates/lco-ui/Cargo.toml`: `i-slint-backend-testing` is a normal optional
  dependency (still a dev-dependency for the unit tests). Off by default; `make build`, `release` and the
  installer's build do not have it. A binary with it prints `lutris-console 0.1.0+e2e` for `--version`
  (`version_line`, test `version_line_says_e2e_only_for_a_testing_build`).
- **`crates/lco-ui/src/drawn.rs`** (tests and `e2e` builds only): `drawn(root, label)` (visible, opacity
  above 0, a size, and at least partly inside the window; a parent's `clip` is not checked), `centre`,
  `pointer_move`, `pointer_press`, `pointer_release`, `click`. Test `drawn_counts_only_what_is_on_the_screen`.
- **`e2e.rs` commands.** With the feature: `expect drawn LABEL`, `expect nodrawn LABEL`, `wait drawn`,
  `wait nodrawn`; `pointer move|press|release|click|rclick X Y`, `pointer label LABEL`; `wait winit-key K
  [repeat]` (K is a `keys` letter), `winit-keys clear`. Without the feature these lines FAIL with "needs a
  build with --features e2e". Always: `expect|wait screen`, `tab`, `device`, `winit-window`, `winit-focus`.
- **`crates/lco-ui/src/hostkeys.rs`**: `key_text`, the winit logical key to the Slint key text (test
  `hostkeys_winit_named_keys_map_to_the_slint_key_text`). **The winit observer in `main.rs` is now the thin
  adapter of 4.4**: every key press, auto-repeat included, goes to `Hub::host_key` as
  `HostKey { key, device: Keyboard, repeat }` (`HostKey` gained `key`; `at` comes with the confirmation
  layer); `e2e` builds also record each keyboard event for `wait winit-key`. The panic chord, `note_key`,
  `note_accept` and the focus flag behave as before (`make e2e-focus` passes).
- **`crates/lco-ui/src/api/drawn_tests.rs`** (the file 10.1 names): `drawn_app()` builds the real app
  and the test `ui_drawn_spike_app_build_reads_labels_and_takes_a_click`. The five `ui_drawn_*` tests go
  here.
- **`tests/e2e/winit-spike.sh`**: the hidden test of cases 1 to 3, with a negative control and the
  plain-build check.

## The four cases

### Case 1: `expect drawn` on a winit window (works)

`tests/e2e/winit-spike.sh` runs `target/debug/lutris-console` built with `cargo build -p lco-ui --features e2e`
through `run-hidden.sh --clean-exit` with `SLINT_BACKEND=winit-skia-software` on the synthetic fixture,
1280 x 720. Lines of `target/e2e-spike/fx/spike-result.txt`:

```text
PASS expect winit-window
PASS wait winit-focus
PASS expect drawn Main menu
PASS expect nodrawn Spike label that no theme draws
PASS wait drawn Spike notice that stays
PASS wait nodrawn Spike notice that stays
```

"Main menu" is the `Text` of base's bottom bar (a `Text` is labelled by its text). The sticky notice is the
theme's toast pill (`screens/toast.slint`), so the 12.5 doubt "ElementHandle reads the toast pill under
the winit backend" is settled for reading; clicking it waits for theme-base's toast action.

### Case 2: one pointer press through `dispatch_event` (works)

Same run: `keys EA` (Library), `keys U` (the top bar takes the key focus, see F1), then:

```text
PASS expect tab all
PASS pointer label FAVOURITES (at 450,31)
PASS wait tab favourites
```

The click (move, press, release at the centre of the `FAVOURITES` label) reached the tab's `TouchArea`,
`Library.select-tab(1)` reached the hub. A right button press was shown only under the testing backend
(case 4: it reaches the `TouchArea`, which does not click on it); under winit it is the same core call
with another button value.

### Case 3: a key from the nested compositor reaches `on_winit_window_event` (works)

Inside the nested session the script starts `eistart.py` (EIS fd from KWin over the sandbox bus, checked
by `bus-guard.sh`; `WAYLAND_DISPLAY` is checked to be the nested socket before each key), then the app.
`keys R` first (pad path), so the last device is the pad; then libei types on KWin's keyboard:

```text
PASS wait device pad
PASS wait winit-key R (saw: "\u{f703}", "\u{f703}" up)
PASS wait device keyboard
PASS wait winit-key A (saw: "\u{f703}", "\u{f703}" up, "\n", "\n" up)
PASS wait screen game
PASS wait winit-key R repeat (saw: ..., "\u{f703}", "\u{f703}" repeat)
```

Right and Return arrived at the observer as press and release (`\u{f703}` is Slint's RightArrow, `\n`
Return), went through the adapter to `Hub::host_key` (the device switched to keyboard), and the theme acted
on Return (the game page opened). A held key comes back with `repeat = true`: on Wayland the client
repeats a held key from the compositor's repeat info, so winit sets the flag exactly as for a physical key.
At the protocol level the app cannot tell these keys from a physical keyboard's (both are `wl_keyboard`
events from KWin, after KWin's keymap). Not sent: F10 and Shift+F10 (the e2e row adds two `eiinj.c`
commands for `e2e_confirm_real_keyboard`); a physical keyboard stays live test L3.

### Case 4: `app::build` under the testing backend, one `ElementHandle` read (works)

`cargo test -p lco-ui -j 3 -- ui_drawn_spike`: the real `Hub` through `app::build` with six fixture games
(runners wine, linux, steam), `Deps::fake()`, the shipped base theme, 1280 x 720:

```text
test api::drawn_tests::ui_drawn_spike_app_build_reads_labels_and_takes_a_click ... ok
```

It reads "Main menu" on Home, the tabs `ALL`, `FAVOURITES`, `RECENT` on the Library (base draws tab names in
capitals) and no `WINE`, `STEAM`, `NATIVE` or `LINUX` label, sends Up through the window, clicks
`FAVOURITES` through `dispatch_event` (the tab changes) and right-clicks `RECENT` (it does not).

## The ten spike ids

| Id | Needs | Verdict | Evidence | Still to build (not the spike) |
|---|---|---|---|---|
| `e2e_pointer_hover_runner_icon` | `expect drawn` and pointer moves under winit | ok | cases 1, 2 | `Runner: <id>` labels (theme-base), hover moves the focus (6.5), `pointer tile N` from tile rectangles (ui); F1 |
| `e2e_runner_icon_on_focus` | `expect drawn` under winit | ok | case 1 | the labels (theme-base) |
| `e2e_pointer_right_click_menu` | a pointer press under winit | ok | case 2 (right button: case 4) | right-click opens the menu (6.1, ui and theme-base); F1 |
| `e2e_ways_in_pointer` | pointer presses and `expect drawn` under winit | ok | cases 1, 2 | the click target on the bottom bar's "Main menu" (theme-base); F1 |
| `e2e_confirm_real_keyboard` | a nested-compositor key at the observer, with repeat | ok | case 3 | the confirmation layer; F10 and Shift+F10 in `eiinj.c` |
| `ui_drawn_tabs` | `app::build` under the testing backend, read by label | ok | case 4 | pinned categories (ui) |
| `ui_drawn_runner_icon_on_focus` | the same | ok | case 4 | the labels (theme-base) |
| `ui_drawn_context_menu_rows` | the same | ok | case 4 | the 6.1 rows |
| `ui_drawn_hidden_view` | the same | ok | case 4 | the Hidden view (6.6) |
| `ui_drawn_main_menu_ways_in` | the same | ok | case 4 | the menu rows "Menu: Hidden games (n)", "Menu: Categories" (theme-base) |

## Findings

- **F1 (theme-base, `themes/base`): the first click on the Library is eaten.** `screens/library.slint`
  ends with `top-scope := FocusScope { ... }`, which covers the whole screen and is on top. While the grid
  has the focus, a press anywhere on the Library goes to `top-scope` (a `FocusScope` with the default
  `focus-on-click` takes the focus on a press and accepts it, i-slint-core `input_items.rs`), so the tab
  is not clicked and the keys now go to the top bar. Measured under the testing backend: the first click on
  `FAVOURITES` left the tab on All, the second selected it; after Up (top bar focused) the first click
  works. Other base screens end with a full-size `fs := FocusScope` too; they only eat a click while their
  scope lacks the focus. Fix for theme-base: `focus-on-click: false` on scopes that are for keys only (or
  size them to their own area). The pointer ids (`e2e_pointer_*`, `e2e_ways_in_pointer`) need it.
- **F2 (themekit, `crates/lco-themes/build.rs`): the compiled host window cannot be read by label.**
  `slint_build::compile("ui/host.slint")` emits no element debug info, so the host's own items (its toast,
  the safe screen, and the app-drawn confirmation window of D67) never match, and each search prints
  "The use of the ElementHandle API requires the presence of debug info..." once per host item (15 lines
  in a spike run). Tried in the spike worktree and reverted: with
  `slint_build::compile_with_config("ui/host.slint", slint_build::CompilerConfiguration::new().with_debug_info(true))`
  the host toast is found (`drawn` 0 before, 1 after) and the message is gone. Whether to compile it
  always or behind a feature that `lco-ui/e2e` turns on is themekit's choice.
- **F3 (fixed here): the script's `dismiss-toast` did not refresh the theme**, so the pill stayed drawn
  while the hub said no toast (`wait nodrawn` timed out). It now refreshes like the theme's own call.
- **Caveats.** Only the `winit-skia-software` renderer ran (all e2e runs use it); the reads and the
  dispatch do not depend on the renderer, not tried on the GPU ones. The nested KWin's own pointer is
  never moved, so no real pointer event raced the dispatched ones; a hover test must still not assume where
  the real pointer is when the window maps. The `drawn` check does not see a parent's `clip`.

## Proof that the tests can fail

Each line: the change made (reverted at once), the run, the result. Logs in
`~/Dev/sandbox/lco-p4/p4-ui-spike/mut/`.

| Change | Run | Result |
|---|---|---|
| the observer does not record keys (`note_seen` dropped) | `tests/e2e/winit-spike.sh` | `FAIL wait winit-key R (timed out) (saw: )`, WINIT SPIKE FAIL |
| the adapter does not call `Hub::host_key` | same | `PASS wait winit-key R`, `FAIL wait device keyboard (timed out)` |
| `click` sends no press | same | `FAIL wait tab favourites (timed out)` |
| the same | `cargo test -- ui_drawn_spike` | FAILED, `left: "all" right: "favourites"` |
| `drawn` returns nothing | same | FAILED at the Main menu count |
| `drawn` without the window bounds | `cargo test -- drawn_counts` | FAILED |
| `key_text` maps Enter to Escape | `cargo test -- hostkeys` | FAILED |
| `version_line` never adds `+e2e` | `cargo test -- version_line` | FAILED |

The negative control inside `winit-spike.sh` must also FAIL each of its five lines (drawn of an absent
label, nodrawn of "Main menu", `pointer label` of an absent label, `expect winit-key D`, a wrong tab) and
the app must exit 1; with `--plain-bin` a build without the feature must say no `+e2e` and FAIL `expect drawn`.

## Runs

| Check | Result |
|---|---|
| `tests/e2e/winit-spike.sh --plain-bin <plain build>` (hidden) | WINIT SPIKE PASS, about 25 s |
| `cargo test -p lco-ui -j 3` | 599 passed, 0 failed, 3 ignored (the ignores were there before) |
| `make JOBS=3 e2e` (hidden, plain build) | E2E PASS, restart run PASS |
| `make JOBS=3 e2e-focus` (hidden; `eiinj.c` and the observer changed) | FOCUS E2E PASS |
| `cargo clippy -p lco-ui --all-targets -- -D warnings`, with and without `--features e2e`; `cargo fmt --check` | clean |

Not run: `make check-all` (the integrator's), the goldens (no theme or snapshot path changed: `snapshot.rs`
passes `test_dirs: None`), any GPU renderer, a real keyboard or mouse.

## Not decided here

The gate has no target for `winit-spike.sh` (the `Makefile` is e2e-gate's); the e2e row's scripts take over
the ten ids. The `FEATURES` variable that builds the gate's binaries with `--features e2e` is e2e-gate's
(10.7). `scripts/install.sh` refusing a `+e2e` binary is the lutris row's.
