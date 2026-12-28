> Historical: describes the old Hub host and themes deleted 2026-12-19; copy in ~/Documents/Foyer-shelved-themes-reference

# Phase 6a, part host: record

Branch `phase6a-host`, made from `a4cb2b7` (the phase 6a spec). Spec: `docs/phase6a-spec.md` sections 3.3, 3.4,
3.5, 4, 5 and 8.2. Merge order: handheld, orbit, flow, blades, then this part last.

## What was built

1. **`crates/lco-audio`** (new). One engine thread owns the output; the UI thread sends commands on a channel.
   Music per route with the five-level fallback of 3.5, a file loops, a folder plays shuffled songs and skips the
   last 40 % played, the same source keeps playing on a route change, a new source fades out and in
   (`fade_in_ms`, `fade_out_ms`), pause when the window is not active, stop while a game runs, start again after.
   The output opens with the first sound and closes after 45 s of silence. UI sounds: one slot at most once per
   50 ms, none during a game. Four synth presets (`pop`, `soft`, `tick`, `chime`). Ducking (`duck_to`, 300 ms
   ramp; nothing calls it in 6a). The fake sink logs `ui <slot>` and `music start|pause|resume|stop|change
   <source>` to `LCO_AUDIO_LOG`. The fixture marker forces the fake sink whatever `LCO_AUDIO` says. `probe(path)`
   gives format and length for the checker. rodio `=0.23.0` and cpal `=0.18.2` (`pipewire`) are pinned in the
   workspace.
2. **`crates/lco-desktop/src/screens.rs`**: the screens-off source behind the trait `ScreensOff`: KWin's
   `org_kde_kwin_dpms` over `wayland-client` and `wayland-protocols-plasma` `=0.3.12` (DPMS of the window's
   output), the output gone or replaced by a single-mode 640x480 output, and `ScreenSaver.GetActive` and
   `ActiveChanged` over zbus. The fake reads `LCO_SCREENS_FAKE=<file>` (`on` or `off`). It only reads; it never
   changes an output.
3. **Config and state**: `ui_sounds`, `ui_sound_volume` (85), `music`, `music_volume` (80) and `idle_after_s`
   (60, held to 15..600) in `crates/lco-core/src/config.rs` and the README config block;
   `StateDb::theme_store_all(theme)` in `crates/lco-state/src/store.rs`.
4. **`crates/lco-ui`**, in new files with small hooks: `audio_bridge.rs` (host slots, theme sounds, music per
   route and theme, the gates, the Sound rows of Settings), `idle.rs` (`Motion.idle` and its four causes),
   `theme_store.rs` and `api/store_caps.rs` (ThemeStore per theme: load on activation, 2 s debounce, flush on a
   switch and on exit, 256 keys, 4096 bytes), `hub_sound.rs` (the hub side). Hooks: `hub_input.rs` (react wrapper,
   refresh, tick, schedule, flush, toasts, launch, Settings rows), `main.rs` (window focus and output, pointer
   input), `app.rs` (starts the engine and the screens-off source), `api/fill.rs` (`Motion.idle`,
   `Params.aspect`), `api/host.rs` (the caps, a store snapshot), `e2e.rs` (the script commands below).
5. **`crates/lco-themes`**: `API_MINOR` 3; the checks of 3.4 (`audio-missing`, `audio-format`, `sound-long`,
   `audio-route`, via `lco_audio::probe`); the mock's `Motion.idle` and `Params.aspect` and `lco-theme dev --flag
   idle`; the conformance check `ambient-endless`; `members.rs` (the members-list reader moved here from
   `lco-ui`); `MockRig::open_in` (a theme in another root, for the user-folder test); `_golden-api13` and the 1.2
   members snapshot `themes/_golden-api12/members-1.2.txt`.
6. **API text and docs**: `themes/lco/api.slint` (3.3), `docs/themes/theme.schema.json` (3.4), the guide's
   sound, music and idle rules, `docs/themes/api-reference.md` regenerated, `docs/api.md`, README config block,
   `docs/third-party.md` (batocera's MIT notice). Base calls `Lco.sound("move")` and `("scroll")` on real moves
   (Home row, the grid, the grouped Library rows, the main menu and power panel, the context menu, every form
   page) and stays silent (no `ui_synth`).
7. **Gate**: `make theme-check` loops `check` and `conformance --bundled` over every shipped theme folder (no `_`
   folder, not `lco`), then `screens --require 1.2`; the step `e2e-phase6a` after `e2e-phase4` (runner
   `tests/e2e/phase6a.sh`, the phase 4 runner pointed at `tests/e2e/phase6a/`); five e2e scripts and three test
   themes (`tests/e2e/themes/_sounds`, `_idle`, `_store`); `tests/lint/ids.py` reads section 5 of the 6a spec
   (first table column and the `golden:` tokens; e2e ids there are proved from `e2e-phase6a.log`) and knows the
   prefixes `audio`, `idle`, `look`, and reads `tests/golden/states-look-*.toml` (rows default to the look);
   `tests/golden/states.py` reads the same files; `tests/gate/owners.txt` has a row for every id of section 5
   (merges handheld, orbit, flow, blades, host); `tests/run-id.sh --merge` takes those five merges;
   `run-hidden.sh` sets `LCO_AUDIO=fake` and `LCO_AUDIO_LOG=<png>.d/audio.log` unless given;
   `crates/lco-themes/tests/looks.rs` with the probe contract moved to `crates/lco-themes/tests/contract/mod.rs`
   (shared by `probe.rs` and `looks.rs`); `lint_e2e_no_sleep` also reads `tests/e2e/phase6a/`.

New e2e script commands (`crates/lco-ui/src/e2e.rs`): `wait N COND` (a per-wait limit in seconds),
`file-lines PATH N TEXT` (exactly N lines contain TEXT), `theme apply ID` (the picker's request; the keep
question follows), and `focus on|off` now also tells the hub (idle and the music gate follow).

## Reuse (what was searched, what was taken)

Searched: the shallow clones in `~/Dev/third-party/ref` (list in `repos.txt` there), the cargo registry,
our own prototype `~/Dev/sandbox/lco-lbpn/theme-media/audio-proto`, and `research/refmap/gaps.md`.

| Piece | Taken from | How |
|---|---|---|
| Music logic | batocera-emulationstation `es-core/src/AudioManager.cpp` at `178e71f7` (MIT) | ported into `crates/lco-audio/src/engine.rs` with the notice: source per view (`changePlaylist`), 40 % history (`LAST_PLAYED_SIZE`, `addLastPlayed`, `songWasPlayedRecently`), fades (`playMusic`, `stopMusic`), volume curve (`getMaxMusicVolume`), ducking (`setVideoPlaying`, `update`); also in `docs/third-party.md` |
| Pause when inactive, close after 45 s | Playnite `FullscreenApplication.cs`, `Audio.cs` (MIT) | design only, our own code |
| Sound only on a real move; nearest aspect | ES-DE `Sound.cpp`, `CarouselComponent.h`, `ThemeData.cpp` (MIT) | design only |
| 50 ms throttle per slot | lutris-gamepad-ui `utils/sound.js` (GPL-3.0) | design only |
| Idle timer | ES-DE `Window.cpp` (MIT) | design only |
| ThemeStore per theme | pegasus-frontend `Memory.cpp` (GPL-3.0) | design only; `StateDb::theme_store_get`/`set` and the API host's in-memory store reused |
| Output and decode | rodio 0.23.0 (MIT OR Apache-2.0), cpal 0.18.2 (Apache-2.0) | called |
| DPMS | `wayland-protocols-plasma` 0.3.12 (`org_kde_kwin_dpms`, MIT), `wayland-client` 0.31.15 (MIT) | called |
| Lock screen | zbus (already a dependency) | called |
| The probe contract and params checks | `crates/lco-themes/tests/probe.rs` (phase 4) | moved into `tests/contract/mod.rs` and called by `looks.rs` |

No code from unlicensed projects, no LaunchBox code or assets, no console logo, sound or font. Nothing was downloaded.

## Tests of section 5 (host) and how each failed first

Each was shown to fail once with one hunk of its code broken (the file restored right after; the runs are
`~/Dev/sandbox/lco-phases/p6a-host/mut.py` and `mut_e2e.py`).

| Id | Broken hunk | Result |
|---|---|---|
| `audio_volume_curve` | `lib.rs`: the curve's `/ 40` made `/ 20` | failed ("85 is 0.42") |
| `audio_shuffle_no_repeat` | `engine.rs`: the pick ignores the history | failed |
| `audio_fallback_chain` | `chain.rs`: levels 1 and 2 swapped | failed |
| `audio_same_source_continues` | `engine.rs`: `same` always false | failed |
| `audio_file_loops_folder_advances` | `engine.rs`: a file is not looped | failed |
| `audio_fades_from_manifest` | `engine.rs`: the start fade uses `FADE_IN`, not `fade_in_ms` | failed |
| `audio_ui_throttle` | `engine.rs`: throttle window 0 | failed |
| `audio_gates` | `engine.rs`: UI sounds not refused during a game | failed |
| `audio_lazy_open_and_close` | `engine.rs`: the output never closes | failed |
| `audio_no_device_silent` | `engine.rs`: the device error logged every time | failed |
| `audio_fixture_forces_fake` | `lib.rs`: the marker ignored | failed |
| `audio_formats` | `probe.rs`: ogg-opus accepted | failed |
| `audio_synth_presets` | `synth.rs`: peak 1.0 (above -1 dBFS) | failed |
| `audio_duck_ramp` | `engine.rs`: ramp 600 ms | failed |
| `idle_dpms_mode` | `screens.rs`: Standby and Suspend count as on | failed |
| `idle_output_gone_or_placeholder` | `screens.rs`: the 640x480 placeholder not off | failed |
| `idle_lock_screen` | `screens.rs`: `GetActive` read inverted | failed |
| `ui_motion_idle_rule` | `idle.rs`: a game does not set idle | failed |
| `ui_params_aspect_nearest` | `manifest.rs`: no declared ratio gives 16:9, not the window's | failed |
| `ui_sound_host_slots` | `hub_sound.rs`: favourite plays `accept` | failed |
| `ui_music_follows_route_and_theme` | `hub_sound.rs`: the game state never reaches the engine | failed |
| `ui_theme_store_persists` | `hub_sound.rs`: (a) no load once state.db opens late, (b) a batch made before state.db opens is dropped | failed both ("kept over a restart", "the batch waits for state.db") |
| `ui_sound_settings` | `audio_bridge.rs`: the UI sounds toggle not saved | failed |
| `theme_check_audio` | `audio_check.rs`: `sound-long` only over 30 s | failed |
| `theme_no_look_id_in_rust` | a planted `"orbit"` in `crates/lco-ui/src/idle.rs` | failed |
| `theme_conformance_ambient_stops` | `conformance.rs`: the check off | failed |
| `theme_api13_golden` | `vocab.rs`: `API_MINOR` 2 | failed |
| `theme_mock_idle_flag` | `mock.rs`: the idle flag never set | failed |
| `look_nav_differs` | run on base and the four probes (they draw base's Home) | failed, naming the equal pairs; without the looks and without `LCO_LOOKS_PENDING=1` it fails on the missing folders |
| `look_input_contract` | (a) the scratch install without `base/`, (b) the user copy not used | failed both (`extends-missing`; "not loaded from the user folder") |
| `look_params_pages` | `tests/contract/mod.rs`: the Sort row expects another callback | failed |
| `e2e_sounds_logged` | `themes/base/screens/home.slint`: no `Lco.sound` on a move | failed (no `ui move` lines) |
| `e2e_music_gates` | `hub_sound.rs`: music ignores the window focus | failed (no `music pause`) |
| `e2e_motion_idle` | `idle.rs`: no input timeout | failed ("Motion: idle" never drawn) |
| `e2e_looks_switch_live` | `hub.rs`: a switch request does nothing | failed (no keep question) |
| `e2e_theme_store_restart` | it failed on the real code first: state.db opens after the window's first push, so the store of the starting theme was never read (fixed in `hub_sound.rs`, `ui_theme_store_persists` now covers it); and with the load result emptied | failed both times ("Stored: written" not drawn in run 2) |

Other tests added: `base_sounds_only_on_a_real_move`, `golden_members_1_3_references_everything_added_since_1_2`,
`the_1_2_surface_is_still_in_api_slint`, `each_cause_alone_and_input_clears_only_its_own`,
`the_caps_refuse_the_257th_key_and_a_long_value`, `a_hundred_sets_in_a_second_write_once_and_a_switch_flushes`,
`a_layer_change_wins_over_the_page_change_of_the_same_press`, `the_sound_rows_write_their_config_keys`,
`the_sound_keys_default_and_idle_after_is_held_to_its_range`, `every_key_of_one_theme_and_no_other`,
`the_fake_file_source_follows_its_file`, `data_folder_markers`, `dev_takes_the_idle_flag`, `parse_names`,
`a_wait_takes_its_own_limit_and_file_lines_counts_lines`,
`a_missing_look_fails_unless_pending_and_equal_traces_are_named`, the self-test `ids-reads-phase6a` in
`tests/lint/ids_selftest.sh` (three breaks of `ids.py` each fail it) and a harness check in `tests/golden/states.py`
(a row of `states-look-<id>.toml` is drawn in `<id>`).

## Defaults chosen

The spec's D-1 to D-9 hold as written (text for `docs/phase6a/record.md` below). This part also chose:

- **H-1** The e2e test themes live in `tests/e2e/themes/_sounds`, `_idle`, `_store` (ids `sounds`, `idle`,
  `store`): a `_` folder is not listed in the picker, so the phase 4 picker scripts keep their key counts. The
  scripts select them by folder name.
- **H-2** `e2e_music_gates` and `e2e_motion_idle` drive the window focus with the script's `focus off|on`, which
  calls the same hub function as the window's Focused event. A real second window taking the focus is the live
  test T-33.
- **H-3** ThemeStore keys a theme sets before its saved keys arrive win over the saved ones; batches made before
  state.db opens wait for it and are written then (at exit before it opens they are lost, with a log line).
  (Replaced at the review: the saved keys win and a write that failed is tried again; record, RV-1.)
- **H-4** `look_nav_differs` leaves a look that is not merged out under `LCO_LOOKS_PENDING=1` instead of using its
  probe (the probes draw base's Home, so they equal base). The contract and params tests use the probe.
- **H-6** (review r3) One key press, one host sound: 3.5 only says that `open` or `close` wins over `accept` or
  `back`. The outcome of the press wins over the layer change that came with it: `error`, then `launch` and
  `favourite`, then `toast`, then `open` and `close`, then `accept` and `back` (Play in a context menu plays
  `launch`, not `close`).
- **H-7** (review r1) A route's music source is looked up on disk once and kept for 10 s (a theme switch forgets
  it): songs the user adds play within 10 s, at the next push after that.
  (Replaced at the review: the engine thread looks the files up, the UI thread none; record, RV-3.)
- **H-5** The phase 6a merges have no partial gate (`tests/gate/partial.txt` stays phase 4's); their rows in
  `owners.txt` name the merges handheld, orbit, flow, blades and host, and `tests/run-id.sh --merge <name>` runs
  them. The `e2e-phase6a` line of `tests/gate/step_files.txt` lists no crate (as `e2e-phase4` did before its merge),
  so no phase 4 merge row gains the step; the gate's row has it.

## Deviations from the spec

- The `ThemeStore` doc comment in `themes/lco/api.slint` was rewritten to say what the host now does (saved per
  theme, caps, debounce); the member lines are the exact text of 3.3.
- `[audio] shuffle = false` is read but not honoured: a folder is always shuffled (batocera does the same).
- A music folder is read one level deep; songs in sub-folders are not played.
- The audio log has one more line kind than 8.2 lists: `error no output device: <why>` (once).
- `ambient-endless` compares element positions, sizes and text; an animation that changes only a colour is not
  seen by the two renders (it is still caught when `has_active_animations` stays true).
- The window's output name is known from the first Focused event; until then the screens-off source answers for
  all outputs (off only when every output is off).
- `GroupedRows` in `themes/lco/widgets-organize.slint` gained `callback stepped(string)` so base's grouped Library
  rows play `move` and `scroll` (the grid alone did not cover the grouped layout).
- `e2e_music_gates` checks the order of the events; the fades themselves are proved by `audio_same_source_continues`
  and `audio_fades_from_manifest` on the fake clock (the log has no fade lines).
- `e2e_looks_switch_live` proves "no restart" by one script in one process (a restart would end the script); it
  does not read a PID.
- The e2e scripts' own folders are `target/e2e-phase4/<id>` (the shared `tests/e2e/lib.sh`); the runner's
  output files are in `target/e2e-phase6a/`.

## Not verified, open items

- Nothing was played on a real audio device and no real DPMS or lock event was seen: T-33 and T-34 (already in
  `docs/final-round.md`).
- `look_nav_differs`, `look_input_contract`, `look_params_pages` and the looks' rows of `theme-check` run on the
  real looks only after the four look merges; here they ran on the probes (`LCO_LOOKS_PENDING=1`), and
  `look_nav_differs` compared base alone.
- `make lint` (with `tests/lint/test_ids.py`) needs the look parts' tests and goldens; `make lint-partial` passes.
- After each look merge, `tests/golden/states.py strict --write` must regenerate the strict block (the look rows
  add lines) and the merge re-blesses nothing of base.
- Review r10 (open): no automatic test runs the Wayland side of the screens-off source; only T-34 does.
- Review r6 (open part): base's picker, add-to-category, categories, collections, filter, extensions and theme
  picker lists play no `move`.
- Phase 4's UI part is not merged into this branch: `hub.rs`, `main.rs`, `app.rs`, `e2e.rs`, `api/host.rs` and
  `api/fill.rs` will meet it at the host merge (the hooks are small; see the list in "What was built").

## Review (round 1)

Findings of the review of this part and what was done. Each fix has a test that failed before the fix (the
hunk reverted once, file restored right after); scratch files in `~/Dev/sandbox/lco-phases/p6a-host-fix/`.

| Finding | Level | What was wrong | Fix | Test, and how it failed first |
|---|---|---|---|---|
| p6a-host-r2 | medium | The pad's Guide button (and hold B, and a question the host asks after a worker's result) changed layers outside a theme event, so no `open` or `close` played | `SoundBridge::layers` compares the layer count at every push with the last push and notes `open` or `close` whoever changed the layers; `Hub::panic_back` (hold B) notes its slot with `host_nav` (so a page pop plays `back`) and pushes at once | `ui_sound_host_slots`: Guide twice gives `ui open` then `ui close`, hold B gives `ui close` and `ui back`, a host question gives `ui open`, closing it `ui close`. Without `layers`: failed at "Guide opens the main menu" (and at "a question the host asks" with the hold-B hunk kept); without the `panic_back` hunk: failed at "hold B closes the menu"; with only a refresh there: failed at "hold B leaves the page" |
| p6a-host-r3 | medium | `fold` ranked `open`/`close` above `error`, `launch` and `favourite`: Play from the context menu played `close` | new ranks (H-6) | `ui_sound_host_slots`: `game.play` invoked from the context menu gives `ui launch`; a favourite toggled while the menu closes gives `ui favourite`; `a_layer_change_wins_over_the_page_change_of_the_same_press` has the fold cases. Old ranks: failed with `["ui close"]` |
| p6a-host-r5 | medium | `theme_no_look_id_in_rust` stopped reading a file at its first `#[cfg(test)]` line: most of `main.rs` (from line 25) and `app.rs` (from line 72) were never read | the scan skips only the item a `#[cfg(test)]` gates (to its closing brace or semicolon, strings, chars and comments left out, any indent) and a whole file under `#![cfg(test)]` | self-test cases in `theme_no_look_id_in_rust`: ids after `#[cfg(test)] mod m;`, after a gated fn with braces in strings, chars and comments, inside an `impl` after gated items, and at the end of a file must be found. Old scan: missed `main.rs:2`, `app.rs:10`, `app.rs:14`, `app.rs:18` and read an `#![cfg(test)]` file. The scan of the real tree still finds nothing |
| p6a-host-r1 | low | `MusicChain::resolve` (stats, and a folder listing) ran on the UI thread at every push, so at every key press | `SoundBridge::music_source` keeps each route's source for 10 s (H-7); a theme switch clears it | `a_route_s_music_is_looked_up_on_disk_once_until_it_is_old` (counts disk lookups: 30 pushes give 1; a new song is seen after 10 s; another route and a theme switch look again). Without the cache: failed with 30 lookups |
| p6a-host-r6 | low | Base played `move` and `scroll` only on Home, the grid and the grouped Library rows | `SidePanel` (main menu, power), `FormPage` (Settings, Properties and every form page: `move` for Up and Down, `scroll` for Home and End) and the context menu (`ContextMenu` gained `callback moved(int)`, forwarded from its `ActionList`; `docs/themes/api-reference.md` regenerated) call `Lco.sound` on a real move only | `base_sounds_only_on_a_real_move` now also presses through the main menu, the context menu and Settings, with nothing at an end. Failed first at "main-menu: a step"; with the context menu or the form page hunk alone reverted it failed at "context-menu: a step" and "form step". The search results already played: they use `GameGrid`, which calls `Lco.sound` itself. Still silent in base: the picker, add-to-category, categories, collections, filter, extensions and theme picker lists (open) |
| p6a-host-r7 | low | The record did not say that the suite as written fails | the commands that pass, and the known failures, are under "Suite runs" below | documentation only |
| p6a-host-r8 | low | `ambient-endless` opened routes only | the check also opens every layer but the toast (as the layer drive does), over Home, or the first route that passed when Home failed (so a page's own endless motion is not reported once per layer) | `theme_conformance_ambient_stops`: a scratch theme with an endless Timer in `main-menu` fails as `layer 'main-menu'` only. Before: it passed (no failure) |
| p6a-host-r9 | low | Music held at gain 0 (ducked to 0, or a volume of 0) for 45 s let the output close, and the song never came back | `Engine::apply_gain` loads the song again from where it stood (`reload`) when the gain rises above 0 while it is Playing and out of the output | `a_song_held_silent_past_the_close_delay_comes_back` (`crates/lco-audio/tests/audio.rs`): duck to 0 for 50 s then undo, and volume 0 for 50 s then 0.32; the song plays again, at full gain, from where the output closed. Before: failed ("the output opens again", ops `open, play, close`) |
| p6a-host-r10 | low | The Wayland side of the screens-off source (registry, `wl_output` name and modes, `org_kde_kwin_dpms`) has no automatic test | not fixed (open): it needs a probe binary run under `tests/bench/run-hidden.sh` and a gate step for it; whether the nested `kwin_wayland --virtual` offers `org_kde_kwin_dpms_manager` was not checked. The live test T-34 covers it | none |

Also changed while fixing r2: `Hub::panic_back` (hold B) now pushes the state at once when it changed something;
before, the theme saw the change only at the next push.

Found while running the suite (not a review finding): `real_code_paths_against_stand_in_services`
(`crates/lco-desktop/tests/private_bus.rs`) failed now and then with `Busy` (three times in about fifteen runs, and
once in `make check`). Cause: `RealPower::perform`'s task sent the answer first and cleared its pending flag after,
so the caller's next request could still see the flag. Fix in `crates/lco-desktop/src/power.rs`: the flag is
cleared before the answer is sent. Test: the same test now makes 300 requests back to back with every thread of the
process pinned to one CPU (`PinAll`); with the old order it failed at request 2 or 3 in five runs of five, with the
fix it passes.

### Suite runs (after the fixes)

The suite of spec 8.2 does not pass as written on this branch, for two known reasons:

- `nice -n 15 cargo test -j 3 -p lco-audio -p lco-desktop -p lco-themes` without `LCO_LOOKS_PENDING=1` fails
  `look_input_contract`, `look_nav_differs` and `look_params_pages` (the look folders are not merged yet, by
  design), and cargo stops there.
- With `LCO_LOOKS_PENDING=1` (run with `--no-fail-fast`, 15 min) the one failure is `probe_themes_render`, on the
  12 pending `ui-confirm` golden pairs (`confirm-command` and `confirm-delete-category` on base and the four
  probes, `confirm-over-hostile` on `_test-hostile`, `properties-overwritten-prompt` on base). Those rows of
  `tests/golden/states.toml` already exist at `a4cb2b7`: they wait for phase 4's UI merge, not for this part.
  Only `make check-partial` or `GOLDEN_ALLOW_PENDING=1` skips them. `make check` runs `cargo test` over the
  workspace, so without it the crates after `lco-themes` (`lco-ui`) are not tested at all.

The commands that pass, as run for this round (logs in `~/Dev/sandbox/lco-phases/p6a-host-fix/`):

| Command | Result |
|---|---|
| `LCO_LOOKS_PENDING=1 GOLDEN_ALLOW_PENDING=1 nice -n 15 make JOBS=3 check` | pass (`make-check2.log`) |
| `nice -n 15 make JOBS=3 theme-check` | pass |
| `LCO_LOOKS_PENDING=1 nice -n 15 make JOBS=3 e2e-phase6a` | 5 passed, 0 failed |
| `make lint-partial` | pass (17 scripts, 34 PASS lines) |
| `python3 scripts/check-docs.py` | ok |

## Text for files this part does not own

**`crates/lco-input/src/reader.rs`** (lco-input): `theme_no_look_id_in_rust` allows one line there. Suggested
change, then drop the `ALLOWED` entry in `crates/lco-themes/tests/phase6a.rs`: SDL's Nintendo gamepad type names
all contain "nintendo", so the `switch` test is not needed:

```rust
    } else if t.contains("nintendo")
        || t.contains("joycon")
        || t.contains("gamecube")
    {
```

**`docs/phase6a/record.md`**, under "Defaults chosen" (the spec's list, then this part's):

```
- D-1 Sounds: synthesised presets, on in the four looks, UI volume 85 (gain 0.42), base silent; no download (Q-44).
- D-2 Music: none ships; your own files in user-assets/<theme-id>/music/; on, volume 80; pause when not in front,
  stop during a game, close the output after 45 s of silence (Q-45).
- D-3 Row math in each look, not in themes/lco/nav.slint.
- D-4 Ambient motion is finite in the looks; Motion.idle after 60 s without input, window not in front, a game
  running, or the screen off or locked (Q-46).
- D-5 Navigation choices (Q-18): Silver Blades switches with LB/RB and Left/Right on the tab strip; Flow launches
  on A with no detail page (Details on Down twice); Handheld opens search on Y.
- D-6 Names and fonts: Handheld, Orbit, Flow, Silver Blades; Open Sans, Noto Sans, Open Sans Condensed (Q-47).
- D-7 ThemeStore saved per theme in state.db: 256 keys, 4 KB per value, 2 s debounce (Q-43 answered).
- D-8 Params.aspect is added with Motion.idle (API 1.3) though no look uses it yet.
- D-9 Probes stay as test themes; the looks are new folders.
- H-1 to H-7: see docs/phase6a/host.md, "Defaults chosen".
```

**`docs/final-round.md`**: Q-44 to Q-47 and T-33 to T-35 are already there (spec commit). Review round 1 adds one
question (H-6), a row for the questions table (the merge gives it the next free number):

```
| Q-<next> | 6a | **Which sound wins in one key press?** When one press does several things, one UI sound plays. Now the result wins over the menu closing: Play in a menu plays the launch sound, a favourite the favourite sound, a refused action the error sound; a menu opening or closing wins only over the plain accept and back sounds. OK, or should opening and closing always win? | The result wins (launch, favourite, error, toast over open and close) | Low |
```

**`PLAN.md`**: no text from this part (the merge sets the 6a row's status).
