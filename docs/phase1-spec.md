# Phase 1 spec: Rust foundation

_From the 2026-11-20 synthesis. The build follows this; deviations are recorded in the commit messages and PLAN.md._

GOAL
A native Rust + Slint app `lutris-console` that opens fullscreen on your chosen monitor in the Dracula look, shows your real Lutris library, navigates with arrow keys or a pad, and launches games through Lutris, with a Running state. It is tested hidden against the fixture, with golden screenshots.

LOCATION AND LAYOUT
~/Dev/foyer/
- Cargo.toml (workspace, resolver 2, edition 2021, Cargo.lock committed)
- crates/lco-core, crates/lco-input, crates/lco-ui
- contracts/ (moved from the-earlier-overlay, symlink left behind)
- assets/fonts/ (the Dracula-look font used in the mock, embedded), assets/glyphs/ (button glyph SVGs, Xbox and PlayStation families)
- tests/ (fixtures, golden/, harness scripts), scripts/ (install.sh, uninstall.sh, run-hidden.sh wrapper), packaging/ (org.lutrisconsole.Console.desktop, icon)
- Build with `nice -n 15 cargo build --release`. Expect about 1 minute clean and 20 seconds incremental.

DEPENDENCIES (pin exact versions in Cargo.toml, commit the lock file)
- slint =1.19.0 and slint-build =1.19.0 with default-features = false and features std, compat-1-2, backend-winit, backend-winit-wayland, renderer-skia and renderer-femtovg. Add renderer-skia-software (needed for take_snapshot golden tests). Add unstable-winit-030 for choosing the monitor. Check the exact feature names against slint-1.19.0/Cargo.toml.
- rusqlite 0.43 (feature bundled, so no dependency on the system libsqlite).
- nix 0.32 (signal, process features). Use plain std::fs for /proc; use procfs 0.18 only if it saves code.
- sdl3 0.22.1 with feature use-pkg-config (lco-input only). At runtime set the hints in code before init, not through env, so games never inherit them: JOYSTICK_HIDAPI=0 and JOYSTICK_ALLOW_BACKGROUND_EVENTS=1. Gamepad subsystem only, no video.
- serde 1, serde_json 1, toml (current), anyhow, thiserror, tracing and tracing-subscriber, image (current 0.25, features jpeg, png, webp only), jsonschema (current) for validating tokens in tests.
- zbus is not needed in phase 1 (first used in phase 4).

MODULES

lco-core
- paths: resolves the Lutris data dir (XDG_DATA_HOME/lutris, default ~/.local/share/lutris), the config dir (uses ~/.config/lutris only if it already exists), and overrides pga_path and cache_dir from lutris.conf. The environment variable LCO_LUTRIS_DATA_DIR overrides it for tests. NEVER creates any Lutris directory.
- library: opens pga.db with SQLITE_OPEN_READ_ONLY and busy_timeout 500 ms. Short transactions. Loads installed games (id, name, slug, runner, platform, service, service_id, lastplayed, playtime as f64 hours, has_custom_* flags) plus category membership ('.hidden' means hidden, 'favorite' means favourite). Exposes `Library::load() -> Vec<Game>` and a `changed_since(mtime)` check. Keeps the last good snapshot if a read fails. Skips rows with installed=1 but an empty runner. Never writes to the DB.
- media: cover = coverart/<slug>.{jpg,png,jpeg,webp}, banner = banners/<slug>.{jpg,png}, icon = XDG_DATA_HOME/icons/hicolor/128x128/apps/lutris_<slug>.png. For Steam-service games fall back to CACHE_DIR/steam/covers, steam/header and steam/banners using service_games.slug. Returns Option<PathBuf> per kind, nothing is decoded here.
- launch: `launch(game_id) -> Result<LaunchHandle>`. Resolves the lutris binary (config key, then PATH, then ~/.local/bin/lutris, then /usr/bin/lutris), runs `lutris lutris:rungameid/<id>` with Command, null stdio and pre_exec setsid, and a cleaned environment (remove SLINT_*, WINIT_*, LCO_*, and Steam's `STEAM_COMPAT_*` and `SteamAppId`-style ids; **as built, `SDL_*` is kept**, so a user's own SDL variables reach the game; the console also sets `LUTRIS_CONSOLE_LAUNCHED=<pid>:<start time>` on the Lutris it starts). The result does not depend on the child: mark Launching, then wait for the tracker to see a UUID group, with a 20 s timeout, then LaunchFailed with a pointer to ~/.cache/lutris/lutris.log.
- tracker: a thread that scans /proc every 1 s (every 3 s idle). Find processes owned by our uid whose comm or cmdline is lutris-wrapper, read their environ (every scan, so every second while a game runs: it is where the game token LUTRIS_GAME_UUID, GAME_NAME and GAME_DIRECTORY live; nothing else is kept or logged) and take those three. The environ of group members is read only for UMU_ID (umu-run games are not Steam games). Group by UUID; add children by the ppid map from /proc/<pid>/stat. Map to a game id with GAME_NAME plus GAME_DIRECTORY against the library, with the UUID as fallback key. Emit RunningChanged(Vec<RunningGame>). Port the Steam exclusion from lco_core/games.py (reaper and steam-launch-wrapper ancestors): such groups are marked can_stop=false. **As built:** the Steam variables alone never decide (umu sets them for every Proton game); a Steam client or `reaper` above the wrapper does, unless the walk meets a `umu*` process or a Lutris that carries a live launch mark of this console (`LUTRIS_CONSOLE_LAUNCHED=<pid>:<start time>`, read from the `environ` of non-Steam ancestors whose comm or first command-line words name `lutris`; the user's own Lutris runs as `python3` so `comm` alone never decides). docs/api.md, section "Phase 3 hardening, core area", has the full rules.
- stop: SIGTERM to the wrapper after re-checking its start time (PID reuse guard), wait 10 s, then SIGKILL the remaining group members, each with the start-time guard. Never signal by name. Not wired to a button in phase 1, but built and tested.
- tokens: serde types for tokens.*.json, validated against tokens.schema.json in tests. `Tokens::load(preset)`.
- config: ~/.config/lutris-console/config.toml (our own directory, not Lutris's): output, lutris_bin, preset, renderer.

lco-input
- reader: one thread, sdl3 gamepad subsystem. Events: GamepadAdded and Removed (name, VID/PID, real type), D-pad, left stick through a radial deadzone (enter 0.55, leave 0.35), South = Accept, East = Back, shoulders = PageUp and PageDown, Guide = a separate event. Treat unknown or Standard type as Xbox glyphs. Filter out the Steam virtual pad (28de:11ff) and dedupe by VID/PID plus path. Allow an SDL mapping file in the config dir.
- Output: a PadEvent enum on a std::sync::mpsc channel. The pure logic (deadzone, hysteresis) is separate from SDL so it can be unit tested.
- Reference sketch to port: scratchpad rust-research/gamepad/sketch (src/main.rs, src/sdl_reader.rs, ui/app.slint). Also gpcl as an idea source for dispatch_event.

lco-ui
- main.rs: `BackendSelector::new().select()` first, then `slint::set_xdg_app_id("org.lutrisconsole.Console")` (it fails if called earlier). Then load the config, the tokens and the library. Start the tracker and the input thread, create the window. If config output is set, apply it with with_winit_window and Fullscreen::Borderless(monitor), and fall back silently to default fullscreen. A `--windowed` flag exists for development.
- router.rs: lives on the UI thread. Receives PadEvents (invoke_from_event_loop), keeps held directions, runs a slint::Timer for repeat (400 ms, then 100 ms), and sends Key press and release into window().dispatch_event. Guide goes to an app callback (placeholder in phase 1).
- nav.rs: pure functions for 2D index movement: `move(index, dir, rows, cols, len, wrap=false)`. Clamp at the edges. Unit tested without UI.
- images.rs: a thread pool decodes covers and heroes with the image crate to at most 600x900, as SharedPixelBuffer, with an LRU cache of about 200 entries (key = path + mtime). Results arrive through upgrade_in_event_loop and update the model row. The hero is pre-blurred by shrinking to about 24 px width and bilinear scaling up (Slint has no image blur). Placeholder art while loading (flat Dracula surface with the game's initial letter).
- ui/ (Slint, compiled by slint-build):
  - tokens.slint: `export global Tokens` with in-out properties for every token in tokens.schema.json (colours, radii, spacing, durations, easing control points, font sizes), same names as tokens.css. Rust fills it at start and again on file change (inotify or a poll of the mtime every 2 s).
  - components: GameCard (cover, rounded clip, gradient focus ring, shadow, raised and scaled when focused with the cubic-bezier from the tokens), Shelf (a horizontal list in a Flickable with enough top and bottom padding so the raised card is never clipped; do not clip the shelf container itself), Hero (blurred background plus title, playtime and last played), ButtonHint bar (glyph plus label, picks the Xbox or PlayStation family), StatusToast (Launching, Running, Failed).
  - screens: Home (hero, shelf Recently played sorted by lastplayed, shelf All games sorted by name) and GamePage (large cover, title, runner and platform, playtime and last played, a Play button, a Back hint).
  - Focus: one FocusScope at the app root handles UpArrow, DownArrow, LeftArrow, RightArrow, Return, Escape, PageUp and PageDown and calls nav-state callbacks. The index and shelf are properties owned by Rust, so the UI stays dumb.
  - Fonts embedded through `import "x.ttf"` and EmbedFiles. Use the Dracula look from the mock (values from tokens.css and renders/).
- State: an AppState struct (Library snapshot, running games, current screen, focus). A running game shows a Running badge on its card and the game page, and Play becomes Resume info text (no Stop in phase 1; show the hint "Stop from the system menu comes in phase 2").
- Reload: re-read the library when pga.db mtime changes or when the window regains focus, so playtime and lastplayed updated by Lutris show up.

SCREENS AND NAVIGATION MODEL
- Home: the focus is a (shelf, index) pair. Left and Right move along a shelf and clamp at the ends. Up and Down change shelf and keep the nearest column. Accept opens the GamePage. Back on Home does nothing in phase 1 (there is no quit key; the console exits through Main menu, Power, Exit console, added in phase 2). PageUp and PageDown jump by 6 cards.
- GamePage: Accept on Play launches, Back returns to Home with the same focus restored.
- Launch flow: Launching toast, then Running when the tracker reports the UUID group, then back to normal when the group is empty. LaunchFailed after 20 s with the log path.
- The console keeps running while a game runs. Hiding or minimising it on launch is phase 2.

TESTS
1. Unit tests (cargo test, no UI): nav.rs movement tables including edge clamping and shelf changes, repeat timing with mocked time, deadzone and hysteresis, path resolution (including that no Lutris dir is ever created), library reading against a fixture DB (tests/fixture generator: synthetic games ids >= 900000, with a hidden and a favourite example), media fallbacks, tokens schema validation, tracker parsing from a fake /proc tree given as a temp dir, and the PID reuse guard in stop.
2. Integration (hidden, via isolate.sh and the nested KWin harness): launch the fixture's Bench Sleeper (id 900001) through the real lutris wrapper with LUTRIS_DATA_DIR pointing at the fixture, check the marker file exists, check the tracker reports Running within 10 s and Idle within 3 s after the game ends, check stop sends SIGTERM and the group empties. Run with a Lutris GUI up and without. Fail if ~/.config/lutris appears.
3. Golden screenshots: run the app in the nested KWin with SLINT_BACKEND=winit-skia-software and a `--snapshot <name>` test flag that drives scripted key sequences and calls Window::take_snapshot() to write PNGs (femtovg cannot snapshot). Compare against tests/golden/*.png with a small per-pixel tolerance. Cover Home (focus at 0 and at 3), GamePage, Launching, Running and an empty library. Keep the Dracula mock renders for human comparison, not as pixel goldens.
4. Controller test with synthetic PadEvents through the Router (the testing backend). A manual real-pad check at the end of the phase: G7 Pro in GIP mode 1004 and HID mode 1022, with you present. Do not read the real pad before then.
5. Live check on DP-2 at the end of phase 1: 240 Hz and VRR frame pacing, HDR on or off, scaling. Compare Skia and femtovg CPU and frame time.
6. The test window follows your rules: before launching any build for testing outside the hidden nested KWin, add the KWin rule for class org.lutrisconsole.Console with `kwin-test-rule add`, check it, and remove it afterwards. Never kill processes by name; close tests by PID.

PACKAGING AND INSTALL
- `scripts/install.sh`: builds release, installs the binary to ~/.local/bin/lutris-console, the desktop file to ~/.local/share/applications/org.lutrisconsole.Console.desktop (Exec=lutris-console, StartupWMClass=org.lutrisconsole.Console, Categories=Game), and the icon to ~/.local/share/icons/hicolor/scalable/apps/. It does not touch Lutris, KWin or any system setting, and it prints what it installed.
- `scripts/uninstall.sh`: removes exactly those files. The config in ~/.config/lutris-console is kept unless `--purge` is given.
- The desktop menu PATH is limited, so the lutris binary is configurable in config.toml and falls back through ~/.local/bin/lutris to /usr/bin/lutris. The default config has output = "" (use the primary monitor). Setting it to DP-2 is a one-line change.
- Verify after install: launch the installed entry hidden, confirm the app id with the Wayland log, and show the screenshots before calling it done.

DONE WHEN
Unit and integration tests are green. The hidden golden run matches. The real library shows 42 games with covers (41 expected to have art). Navigation works from the keyboard and, once checked with you, from the pad. A fixture game launches through Lutris and shows Running, then clears. No ~/.config/lutris was ever created. DP-2 timing is measured and written to notes.
