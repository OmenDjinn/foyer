# Rust API notes (phase 1 and 2 as built; phase 3 changes at the end)

> Note 2026-12-19: the old Hub host (`hub*.rs`, `ThemeManager`, `lco_themes::host`, `--script`, `--fake`, `--safe-mode`, `--snapshot`, `--theme-dev`, `lco-theme dev` and `conformance`) and the shipped themes (`base`, `flow`, `handheld`, `orbit`, `silver-blades`) were deleted; entries below that name them are history (copy in ~/Documents/Foyer-shelved-themes-reference). `lco_themes::host::ConfirmKind` is now `lco_themes::confirm::ConfirmKind`.

**Where to read.** The signatures below are the public shape of the crates as built at 3e41f80, with
history notes in brackets. They started as the phase 1 and 2 skeleton (bodies were `todo!()`); **nothing in
the crates is `todo!()` any more**, and the notes that say so were corrected. Read these first: "Phase 3
migration notes", "Added in phase 3" and "Phase 3 review round" at the end (the current shape of `lco-ui`,
the theme API and the extension host). The `lco-ui` section and the "skeleton" wording in the phase 2
section are **historical**: the compiled UI they describe (`state.rs`, `ctl.rs`, `ui/tokens.slint`, the
`catch_unwind` in `real_world`) was removed in phase 3. `clean_env` drops only `SLINT_*`, `LCO_*` and
`WINIT_*` (and Steam's ids if the console was started by Steam); your own `SDL_*` variables are passed on to games.

## lco-core

```rust
// paths  (implemented; with LCO_LUTRIS_DATA_DIR and an explicit XDG_DATA_HOME the icon theme stays under XDG_DATA_HOME)
pub const ENV_DATA_DIR: &str = "LCO_LUTRIS_DATA_DIR";
pub struct LutrisPaths { pub data_dir, pub config_dir: Option<PathBuf>, pub cache_dir, pub pga_path, pub icons_dir }
LutrisPaths::discover() -> Self                       // real env; reads lutris.conf [lutris] pga_path / cache_dir
LutrisPaths::discover_with(&dyn Fn(&str)->Option<OsString>) -> Self   // injectable env for tests
LutrisPaths::for_data_dir(dir) -> Self                // self-contained (tests): pga.db, cache/, icons/ under dir
LutrisPaths::{coverart_dir, banners_dir}(&self) -> PathBuf
// never creates a directory; config_dir is Some only if ~/.config/lutris already exists

// library  (implemented; read-only SQLite, busy timeout 500 ms, one retry)
pub struct Game { id: i64, slug, name, runner, platform, service, service_id: String,
                  installed, hidden, favorite: bool, categories: Vec<String>,
                  lastplayed: Option<i64>, playtime_hours: f64,
                  directory: String, service_slug: String }       // Default, Clone, PartialEq  (directory and service_slug ADDED)
Game::fake(id, name) -> Game                          // installed linux game, slug from name
pub struct Library;                                   // Clone, Default
Library::from_games(Vec<Game>) -> Library             // fake data for UI work and tests
Library::load(&LutrisPaths) -> Result<Library>        // read-only SQLite (deviation: returns Library, not Vec<Game>)
Library::reload(&mut self, &LutrisPaths) -> Result<()>   // keeps last good snapshot on error
Library::changed(&self, &LutrisPaths) -> bool         // mtime of pga.db / -wal vs snapshot
Library::{games, visible_by_name, recently_played(limit), by_id}

// media  (implemented, incl. Steam cache fallback via Game::service_slug)
Media::new(LutrisPaths); .cover(&Game) / .banner(&Game) / .icon(&Game) -> Option<PathBuf>; .find(&Game, MediaKind)

// launch  (implemented; Launcher::resolve_with(configured, PATH, home) ADDED for tests)
pub struct Launcher { pub lutris_bin: PathBuf }
Launcher::new(bin); Launcher::resolve(configured: &str) -> Result<Launcher>
Launcher::launch(&self, game_id: i64) -> Result<()>   // detached: setsid, null stdio, cleaned env, spawn only
Launcher::log_hint(cache_dir) -> PathBuf
launch::clean_env(vars) -> Vec<(String,String)>       // drops SLINT_*, LCO_*, WINIT_* (and Steam ids); SDL_* is kept

// tracker  (implemented; Tracker::poke() ADDED: scan now and poll at the busy interval for 25 s, call after launch())
//          consts UUID_VAR, UMU_ENV_VAR, STEAM_ANCESTOR_COMMS, POKE_BOOST
//          (can_stop is true for every game, Steam ones included; Steam games are killed by their reaper subtree)
//          Steam is decided by ancestry (a Steam client in the group, or reaper/steam-launch-wr/steam above the
//          wrapper) and never by SteamAppId-style variables (umu sets those for Proton games); UMU_ID marks non-Steam
pub struct RunningGame { uuid, game_id: Option<i64>, name, wrapper_pid: u32, pids: Vec<u32>,
                         starts: BTreeMap<u32,u64>, can_stop: bool }
pub enum TrackerEvent { Running(Vec<RunningGame>) }
pub struct TrackerConfig { proc_root, busy_interval (1 s), idle_interval (3 s) }
Tracker::spawn(TrackerConfig, Vec<Game>, Sender<TrackerEvent>) -> Tracker; .set_games(Vec<Game>); .stop(self)
tracker::scan(proc_root: &Path, uid: u32, games: &[Game]) -> Vec<RunningGame>   // pure, tested on a fake /proc
tracker::scan_as(proc_root, uid, games, me: u32)   // `me` stops the ancestor walk at the console's own ancestors

// Privacy (r8-CF-6): each scan reads /proc/<pid>/environ of every lutris-wrapper process of our uid (the whole
// environment is read and held in memory for that scan; the console uses LUTRIS_GAME_UUID, GAME_NAME and similar), and of the processes of a game group while it decides
// whether the game is a Steam launch (is there a UMU_ENV_VAR?). Scans run every 1 s (3 s idle). The console stores or sends none of it.

// stop  (implemented)
stop::stop_group(&RunningGame, &StopOptions) -> StopResult    // SIGKILL straight away (Steam game: its reaper subtree only); start-time guard; one stop per group at a time
stop::StopOutcome { Stopped, AlreadyClosed, Refused(..), ... }; .toast(name); ALREADY_STOPPING
stop::same_process(proc_root, pid, start_ticks) -> bool

// config  (implemented)
Config { output, lutris_bin, preset ("dracula"), renderer, glyphs ("auto"), show_hidden (false), library_sort ("name"), take_focus (true), clean_stale_categories (false), lutris_python ("": /usr/bin/python3) }   // strings and bools; empty string = default
Config::default_path(); Config::load() / load_from(&Path) / parse(text, what)   // missing file = default
```

`lco_core::{Error, Result}` are shared error types.

## lco-input

```rust
pub enum Dir { Up, Down, Left, Right }
pub enum GlyphFamily { Xbox, PlayStation, Nintendo }
pub enum PadEvent { NavPress(Dir), NavRelease(Dir), Accept, Back, PageUp, PageDown,
                    Secondary /*X*/, Search /*Y*/, Start, Select, Held { select: bool, start: bool, back: bool }, Guide,
                    PadAdded { name: String, vid: u16, pid: u16, family: GlyphFamily }, PadRemoved }
// Secondary, Search and Start were added in phase 2; Select and Held in the phase 3 review round (see the end)
// `PadEvent::Buttons { down: Vec<Btn>, lt, rt }` (the buttons held over every pad, sent beside the other events) is there for a button combination
// such as the overlay button (`lco-input/src/lib.rs`, made in `reader.rs`); `Btn::ALL` gives the order of `down`.
reader::spawn(Sender<PadEvent>) -> Result<ReaderHandle, ReaderError>      // implemented; hints set in code
reader::spawn_with(ReaderConfig { mapping_file, enumerate_only }, tx)      // implemented
ReaderHandle::stop(self)  // also on Drop; joins the thread (returns within ~100 ms)
reader::{is_filtered(vid,pid), family_for(vid, type_name)}                 // pure; Standard/unknown follow the vendor (Sony -> PS, Nintendo -> Nintendo), else Xbox
reader::{run(source, &mut Translator, &Sender, &AtomicBool), drain(source, &mut Translator), SdlSource}   // SdlSource is the only SDL code
source::{Btn, Ax, RawEvent, PadSource (trait: next_event(timeout) -> Option<RawEvent>), FakePadSource}  // NEW: device seam for tests
translate::Translator::{new, enumerate_only, feed(RawEvent) -> Vec<PadEvent>, pad_count}   // NEW: pure; filtering, dedupe, dpad+stick merge
nav::move_index(index, Dir, cols, len) -> usize
nav::page(index, step, forward, len) -> usize
nav::move_in_shelves(shelf, index, Dir, &[usize]) -> (usize, usize)       // Up/Down: nearest non-empty shelf, index = min(index, len-1)
repeat::Repeater::{new, with_timing, press(dir, Instant), release(dir), poll(Instant) -> Vec<Dir>, next_deadline, clear}   // implemented; MAX_BURST 32
deadzone::StickNav::{new, with_thresholds, update(x, y) -> Vec<PadEvent>, held, reset}   // implemented; ENTER 0.55, LEAVE 0.35, SWITCH_BIAS 1.25
```

Behaviour notes: the same direction held by several sources (D-pad, stick, two pads) gives one
`NavPress` and one `NavRelease` (reference counted). Removing a pad releases what it held, then
sends `PadRemoved`. `Repeater` repeats the most recently pressed direction; `press` is the
caller's own action, the first repeat is due 400 ms later, then every 100 ms.
`reader::spawn*` returns `Err(ReaderError::Init)` if SDL cannot start (never panics).
`PadRemoved` carries no id (as in the task text); extend it if the UI needs to know which pad.
Example (enumeration only, never opens a pad): `cargo run -p lco-input --example enumerate -- 5`.

## lco-ui (binary `lutris-console`) [historical: phase 1 UI; current shape in the phase 3 sections at the end]

**Current flags (3e41f80):** `--windowed`, `--safe-mode` (start on the safe screen, no theme, boot record untouched), `--fake` (demo library, nothing launched, no services, no extension host), `--theme-dev` (only sets `Lco.dev-mode` and `Themes.dev-mode`; live reload is `lco-theme dev`), `--snapshot <scenario> <out.png> [--size WxH]` (goldens), `--script FILE` (the test driver, see `crates/lco-ui/src/e2e.rs`; CPU tests use `cpu mark` and `expect cpu-under` in a script, see `tests/perf/script-measure.sh`, the script that drives `--script`; `tests/perf/measure.sh` has the modes idle and real), `--test-mode`, `--version`, `--help` (or `-h`: the usage on stdout, exit 0; review 1 of the build, p4-rv1-code-8). Any other argument, or a value missing after `--script`, `--size` or `--snapshot`, prints the line and the usage on stderr and exits 2 before the app lock, the config and any window (it used to start the full app). Env: `LCO_COVER_DIR` (demo covers, `<slug>.jpg|png`), `SLINT_BACKEND`, `LCO_LUTRIS_DATA_DIR`, `LCO_TEST_MODE`. The phase 1 test flag and the token-file variable no longer exist (nothing reads them). Phase 1 text follows:

- `main.rs`: backend select (SLINT_BACKEND, config `renderer`, else Skia with femtovg fallback),
  `set_xdg_app_id`, config, tokens, library, Ctl, Router, services; fullscreen on config `output`
  via the unstable winit hook with silent fallback. `real_world()` wraps the lco-core calls in
  `catch_unwind` and falls back to demo data while lco-core still had `todo!()` (core landed in phase 2 and
  the fallback was removed); `start_services()` does the same for Tracker and the pad reader (events reach the UI
  through `router::forward` + `invoke_from_event_loop`, so nothing polls).
- `state.rs`: pure `AppState` + `Key`/`Action`, all navigation through `lco_input::nav`.
- `ctl.rs`: `Ctl::new(&MainWindow, Library, Deps)`; `Deps{cover_of, launch, now, clock, log_hint}`;
  `set_library`, `set_running(Vec<RunningGame>)`, `pad_added(family)`, `pad_removed()`, `tick`.
  Launch flow: Launching toast, Running toast when the tracker shows the game, After 20 s (`LAUNCH_TIMEOUT`) the toast says "<game> is still starting. See <log>" and Play is blocked for that game until it appears or 3 minutes pass; then the console forgets the launch. `game.stopped` is sent for every game the tracker saw end, not only those started from the console; `started_at` is the launch time or the first time the tracker saw it, and `exit` is `stopped` or `unknown`.
- `router.rs`: `Router::new(sink, Hooks)`, `handle(PadEvent)`; own `RepeatState` (400/100 ms) because
  `lco_input::repeat::Repeater` was `todo!()` at that time; it is implemented now and the router in `lco-ui` uses it.
  Deviation: takes a sink closure instead of `&Window` (testable).
- `images.rs`: `Loader::new(threads)`, `request(path, Kind::{Cover,Hero,Poster}, done)`, LRU 200.
- `theme.rs` (gone with the token presets; the themes of `lco-themes` took its place): `apply(&MainWindow, &TokenSet)`, `watch` (2 s poll).
- `ui/tokens.slint`: `Tokens` (38 schema tokens + a few mock-only extras) and `Scale` (u = height/50).
- Tests: `cargo test -p lco-ui` (unit + testing-backend), goldens `make golden` (tests/golden/),
  CPU `tests/perf/measure.sh` (modes idle and real) and `tests/perf/script-measure.sh` (through `--script`).

## Phase 2 additions (written as a skeleton, all bodies are implemented now; see "Phase 2 core implementation notes")

### lco-core
```rust
// search.rs  (implemented)
search::score(query, name) -> Option<u32>        // EXACT 100, PREFIX 80, WORD_PREFIX 60, SUBSTRING 40, FUZZY 20 minus gaps (>= 3 chars)
search::filter(query, &[&Game]) -> Vec<&Game>    // best first, stable
// sort.rs  (implemented)
enum SortMode { Name, LastPlayed, Playtime }     // key()/from_key()/label()/next(), ALL
sort::sort_games(&mut [&Game], SortMode)
// library.rs
Library::visible(show_hidden, SortMode) -> Vec<&Game>            // implemented
Library::recently_played_with(limit, show_hidden) -> Vec<&Game>  // implemented
// categories/  (a folder module; the only Lutris WRITE)
enum Flag { Favorite, Hidden }                   // category() = "favorite" | ".hidden"
categories::set_flag(&LutrisPaths, game_id, Flag, on, backups: Option<&Path>) -> Result<()>
categories::read_flags(&LutrisPaths) -> Result<Flags { favorites, hidden: HashSet<i64> }>
categories::backup_once(pga_path, dir) -> Result<PathBuf>       // per-database names `pga.db.<hash>.<stamp>`; a valid backup under 24 h old is reused; the newest 5 plus one per day for 7 days are kept
categories::backup_dir() -> PathBuf              // ~/.local/share/lutris-console/backups
// config.rs: new fields glyphs ("auto"), show_hidden (false), library_sort ("name"); take_focus (true); clean_stale_categories (false by default; when on: remove the category links of a deleted game when Lutris gives its id to a new one, never more than 3 ids at once)
Config::save_to(&Path) / save()                  // atomic
```

### lco-desktop (new crate; zbus =5.19.0 tokio feature)
```rust
fakes_required() / fakes_required_with(&dyn Fn(&str)->Option<String>) -> bool   // LCO_TEST_MODE=1 or LGUI_FIXTURE set
// activate.rs
trait Activator: Send + Sync { fn bring_to_front(&self) -> ActivationResult }
enum ActivationResult { Requested(Strategy), Debounced, Failed(Vec<String>) }
enum Strategy { KwinScript, WindowsRunner, XdgAttention }
trait ActivationStrategy { fn strategy(&self) -> Strategy; fn try_activate(&self) -> Result<(), String> }
Chain::new(steps) / Chain::standard(pid, last_resort) / .with_debounce(d)          // implemented, 500 ms debounce
// Added after the skeleton: enum Mode { Always, IfIdle(Vec<u32>) }; Activator::bring_to_front_mode(&Mode) (bring_to_front() = Always);
//   ActivationStrategy::activate(&Mode). The focus rule when a game ends is IfIdle(the ended game's pids): activate only if the active
//   window is none, the desktop, a dock, our own window or one of those pids; otherwise set demandsAttention on our window and leave the
//   focus alone. Guide uses Always. (hub_running.rs game_ended; docs/phase2-spec.md section 2.)
kwin_script_source_report(pid, &Mode, service) -> String                           // implemented
KwinScript::{new(pid), cleanup_leak()}  WindowsRunner::new(title)                 // try_activate (done: KwinScript reports back, see the hardening section)
FakeActivator { calls, fail_with, reports }                                        // implemented
// power.rs
enum PowerAction { Sleep, Restart, ShutDown, LogOut }  // ALL, label()
enum Avail { Yes, Challenge, No, Na }                  // parse(&str), usable()
trait PowerBackend: Send + Sync { available(a) -> Result<Avail, PowerError>; perform(a) -> Result<(), PowerError>; is_fake() }
FakePower (logs + records)  UnavailablePower (Na)  RealPower::connect()            // Real: logind + org.kde.Shutdown (done)
select_backend() / select_backend_with(env)                                        // fake in test mode, never connects
```
Threading: every real call is blocking; run on a worker thread and return via `invoke_from_event_loop`.

### Phase 2 core implementation notes (branch phase2-core)

All `todo!()` bodies of the skeleton are filled. Changes and additions to the skeleton API:

```rust
// lco-core
categories::set_flag(..)         // done: BEGIN IMMEDIATE, 5 s busy timeout, id by name, explicit existence check,
                                 // category row never deleted; first write per database per process calls backup_once
categories::is_busy(&Error)      // NEW: true for SQLITE_BUSY/LOCKED (toast "Lutris database is busy")
categories::backup_once          // done with VACUUM INTO on a read-only connection (no rusqlite feature added), UTC stamp name; a plain call reuses a backup
                                 // younger than 24 h, but the first write of a process run (the only caller) reuses one only if
                                 // younger than 1 h (FIRST_WRITE_BACKUP_AGE), 5 kept
Config::save_to                  // done: tmp + fsync + rename + dir fsync, refuses any path containing a `lutris` component
stop::StopOutcome {Stopped, AlreadyClosed, StillRunning, Refused(String)}   // NEW: .message() (toast text), .ok()
StopResult::outcome() -> StopOutcome                                          // NEW
stop::spawn_stop(RunningGame, StopOptions, FnOnce(StopOutcome)+Send) -> io::Result<JoinHandle<()>>   // NEW: stop_group on thread "lco-stop"
TrackerConfig.idle_max: Duration // NEW field (default 8 s): idle interval doubles 3 s -> 6 s -> 8 s while nothing changes;
                                 // reset by poke / set_games / a running game. ZERO = no backoff. Use `..Default::default()`.
// lco-desktop
power::PowerError::Blocked       // NEW variant: an inhibitor blocks the action (toast "An app is blocking {action}")
power::RealPower::with_connections(system, session)   // NEW: explicit connections (tests use a private bus only)
power::connect_attempts() -> usize                    // NEW: how many times RealPower::connect ran (tests assert 0 in test mode)
```

Behaviour notes:
* `KwinScript::try_activate` reports success when KWin accepted and ran the script; it cannot know that a window
  with our pid was found (confirmation is `Focused(true)`). `WindowsRunner` requires an exact caption match.
* Real D-Bus calls use one private tokio runtime with one worker thread (`lco-dbus`), started on the first real call
  (never in test mode), 10 s timeout per call. Call them from a plain worker thread, never the Slint thread.
* `RealPower` Restart/ShutDown use `org.kde.Shutdown` (`logoutAndReboot`, `logoutAndShutdown`; lowerCamelCase names)
  when that service has an owner or is activatable, and fall back to logind `Reboot(true)`/`PowerOff(true)` when it is
  absent or errors (not on `Blocked`). Sleep: logind `Suspend(true)`. Log out: `org.kde.Shutdown.logout`; availability
  `Na` when the service is missing. [the real service was never called or introspected: not verified on the real bus]
* Workspace `Cargo.toml`: added `tokio` (rt, rt-multi-thread, time, net; already in the lock via zbus) for lco-desktop.
* Tests: `crates/lco-desktop/tests/private_bus.rs` (stand-in login1/KDE/KWin services on a private dbus-daemon),
  `crates/lco-desktop/tests/nested_activate.sh` (focus return inside a nested KWin), `crates/lco-core/tests/readback.sh`
  (favourites/hidden written by lco-core read back through Lutris's own Game API and vice versa, fixture only).
  Examples: `lco-core/examples/idle_cost.rs`, `lco-desktop/examples/{activate,power_probe}.rs`.

## Phase 2 integration notes

- `lco_input::PadEvent` gained `Secondary` (X/square), `Search` (Y/triangle) and `Start`; the
  router maps them to F2, F3, F1 (gated like all pad input). `Btn` gained West, North, Start.
- `LCO_NESTED_ACTIVATION=1` (test only): real activation chain even in test mode; honoured only when
  `HIDDEN_SOCKET == WAYLAND_DISPLAY`, `LGUI_FIXTURE` is set, the session bus is not under /run/user and
  /run/dbus/system_bus_socket is absent. Power stays fake.
- e2e script: new `wait file PATH [S]`.

## Phase 3 migration notes (the compiled screens are gone)

- `crates/lco-ui/ui/*` and `build.rs` are removed. The window is `lco_themes::host::Host` (compiled, owns
  monitor choice, the swap scrim, safe mode) and the screens are `themes/base/**` run by the engine.
- `lco-ui` modules: `hub.rs` and its `hub_*.rs` child modules (all state and behaviour, replaces `state.rs` and `ctl.rs`), `app.rs` (builds
  window + `ThemeManager` + `Hub`, shared by the real run, `--script` and `--snapshot`), `identity.rs`
  (stable `g1-<16 hex>` game keys; interim rule until `lco-state` lands), `ui_state.rs` (`ui.toml`: the kept
  theme id, written only after Keep), `api/` (typed mirrors, fillers, nav, text entry, forms, actions).
- Everything a theme calls arrives as an `ApiEvent`; the Hub handles it from a zero timer
  (`Hub::pump`) and pushes the new state (`Hub::refresh`). Late data goes through `Hub::patch_game`
  (per-game generation guard, K6). The test drivers call `Hub::pump_pending()` before they read state.
- `--script`: `keys` gained `C` (Menu key, the context menu), `E` (End) and `H` (Home); `expect screen`
  takes any route id, `expect layer menu|confirm|osk|none|<layer id>`, `expect theme ID`, and `cpu` prints
  the process CPU ticks. Before a key that follows a page or layer change the driver renders one frame
  synchronously, because the theme moves focus in the render pass and a software frame can take a second.
- Router: Start now sends `Menu` (the context menu); Guide stays a hook (main menu, or bring the console forward).
- Settings are a `Form` (pages General and System); choice rows report the id of the chosen entry.
- Layers in `themes/base` are always instantiated and shown with `visible`: destroying the layer that holds the
  keyboard focus makes the window forget the focus the page takes back (found by the hidden e2e).


## Added in phase 3 (see also docs/phase3-spec.md)

    // lco-core
    Config::load_read_only(path) -> Loaded                              // reads only; a run that never saves (--fake, test mode) uses this
    Config::load_or_recover(path) -> Loaded { config, note, save_ok }  // a file that does not parse is moved to config.toml.bad;
                                                                      // an unreadable one is left alone and saving is off
    Config::render_over(existing)                                      // saves keep comments and unknown keys (toml_edit)
    library::Game.configpath                                           // games.configpath, the best stable fingerprint
    library::GameKey { id, slug, service, service_id }; Library::resolve(&GameKey) -> Same | Moved | Reused | Gone | Ambiguous

    // lco-state: StateDb::open(path); identity::scan(db, "lutris", rows, read_ok, now) -> Plan { keys }   // g1-<16 hex> keys
    // lco-themes: ThemeHost, ThemeManager, ThemeRoots, analyze(), schema::ApiSchema; binary `lco-theme`
    // lco-ext: ExtHost::new(HostConfig::new(HostPaths::from_env())); see docs/extensions/reference.md
    // lco-ui: Hub (hub.rs and the hub_*.rs modules), ApiHost and the API mirrors (api/), app::build(), e2e --script driver

`Deps.stop` is `Fn(RunningGame) -> StopOutcome`; `Deps.open_url` opens an extension action's link.
Theme API reference: docs/themes/api-reference.md. Extension API: docs/extensions/protocol.md.

## Phase 3 review round (theme API 1.1, panic chords, extension safety)

Theme API 1.1 (`Lco.api-minor` = 1; every change is an addition, see `themes/lco/api.slint`):
`Field.items` and `Field.raw`; `MediaItem`, `MediaSet.extra`, `GameDetail.shots`; `Facet.ranged/min/max/step/cur-min/cur-max`;
`Library.group-modes/group-by/sort-desc` with `set-group`, `toggle-sort-dir`, `set-range`; `Actions.menu-target-kind/menu-target-id`
and `Actions.invoke-on(action, kind, target)`; `AchievementItem.points/icon-locked/has-icon-locked/group`,
`Achievements.source-list` and `sign-in-source`; `StatRank`, `Stats.ranking/summary`, `SessionRow.tile`; `Lco.preview`; the route
`panel` (an extension page, params `<ext-id>/<panel-id>`, shown by `screens/panel.slint`). What the app fills today: `Field.raw/items`
for extension fields, grouping by runner or store, sort direction, `menu-target-*`, extension actions of the groups `main`, `power`,
`pause` and the game's dynamic `actions.list` entries. No host opens the `pause` layer: over a game the overlay process draws the guide, that of the theme that is shown or else the NXE theme's (`docs/overlay-api.md`). Not filled yet (accepted, inert, listed so a theme may use them): `extra`,
`shots`, ranged facets (`set-range` is logged), `source-list`, `ranking`, `summary`, `SessionRow.tile`, `Lco.preview` (no builder yet).

`Nav.roots` now follows the running theme's `[nav] roots` (routes the app can reach: home, library, hidden, search, settings,
extensions, theme-picker; a root with another route is left out and the checker warns `nav-root-unreachable`); a theme without roots gets Home, Library and Settings. `Nav.roots` has no extension roots yet, and extension root panels are unreachable until phase 4: no screen opens an extension panel yet (the base panel page scrolls with the focused row, caps text at 12 lines, and B leaves it).

lco-input: `PadEvent::Select` (SDL Back, the router sends F4) and `PadEvent::Held { select, start, back }` (raw state of Select,
Start and B). The router feeds `lco_themes::panic` from it: Select+Start held 3 s asks the app for the safe-mode screen, B held 1.5 s
closes the top layer. Ctrl+Alt+Shift+F12 is read from the raw winit events. Both run before any theme sees a key.

lco-ext: the consent value is `v3:<manifest hash>:<content hash>:<b or p>`; the hash covers the permission table, the whole `[run]` table and, for a user-folder extension, the names and every byte of its files (up to 20,000 files and 512 MiB; only `__pycache__` and `.git/index` are skipped), so a changed program name or file asks again; shipped and dev folders are not content-hashed (protocol.md section 9). Every extension of an older consent version asks once more. Extensions run in a bubblewrap sandbox when `bwrap` works and `LCO_EXT_SANDBOX` is not
`off` (protocol.md section 3a). A manifest with no permissions is shown as a Low line "Asks for nothing: it runs in a sandbox with only
its own folders"; when the host does not sandbox (no working `bwrap`, or switched off) it is a Medium line saying it is not sandboxed,
and the consent text says so (`ExtHost::consent_screen` follows the host's own switch). Every permission line is cleaned of control and
bidi characters. Extensions no longer get `XDG_RUNTIME_DIR`. `host.log` lines are cut at 64 KiB and the file rotates at 1 MiB like the
stderr log. `host.exec` accepts only these `env` names: `LANG`, `LANGUAGE`, `LC_*`, `TZ`, `NO_COLOR` and `WINE*` (not `WINELOADER`,
`WINEDLLPATH`, `WINESERVER`, `WINEPATH`); any other name is an error. It caps `timeout_s` at 300. `GameRef.ids` carries
`lutris_id` and the store's id under its usual name (`steam_appid`, `gog_id`, `epic_id`, ...), and `prefix` and `exe` come from the
game's Lutris config when `game_paths` is granted.

lco-themes: asset references are found by a tokenizer (comments and strings skipped, whitespace allowed); PNGs over 8192 px a side
are an error. Without `lco-theme` next to the app only shipped themes load (no in-process compile of third-party code), and the
boot guard is cleared only when the theme answers `lco-focus()`.

## Phase 3 hardening, core area (h3-core)

lco-core: `Library::uninstalled()` returns the `installed = 0` rows (identity scan only; `games()` is unchanged). `GameKey` has
`configpath`, the second witness for manual games: the slug is mutable, so an id match with the same config name but another slug
resolves as `Moved`, not `Reused`. `categories::clear_game_categories` removes the category rows of one Lutris id (used when an
id was reused). Backups of pga.db are per database (`pga.db.<hash of the path>.<stamp>`), a reused backup must be a valid SQLite
file, and the newest 5 plus one per day for 7 days are kept. After `set_flag(on)` the flag is read back and written once more if
Lutris deleted the category in between. `Config::save_to` never overwrites a file that exists but does not parse or is not UTF-8
(a plain file is moved to `config.toml.bad` first; a symlink is left alone and the save is refused). The tracker reads `/proc/<pid>/environ`
of wrappers every scan (game token, name, directory, launch arguments) and of group members for `UMU_ID`; its Steam ancestor walk
stops at the first `umu*` process or at an ancestor that carries the launch mark (`LUTRIS_CONSOLE_LAUNCHED=<pid>:<start time>` of the console, set by `Launcher::launch`; it counts only while that console process is alive with that start time): a Lutris this console started that ended up under Steam's `reaper` is stoppable, a Lutris without a live mark may come from a Steam shortcut and stays Steam's. The mark is looked for in the `environ` of non-Steam ancestors whose `comm` or first command line words name `lutris` (the user's runs as `python3 .../lutris-steamgrid`); shells, terminals and `systemd --user` above it are not read, and `comm` alone never decides. Backups made before the per-database names (`pga.db.<YYYYMMDD-HHMMSS>`) are never reused and are pruned by the same rule, and any older than 30 days is deleted. A dangling `config.toml` link is written through to its target when the target's folder exists, and refused otherwise; the link stays a link.

lco-state: migration 4 (`docs/state-db/0004_hardening.sql`). `play` returns NULL, never 0, when nothing is known; `Play.total_seconds`
is an `Option`. `StateDb::set_lutris_baseline` feeds Lutris's own playtime as `play_external` source `lutris` (a store or extension
number always wins). Identity: the fingerprint is `svc:<service>:<id>` or `slug:<slug>` (no runner: Lutris blanks it on uninstall; old `slug:<slug>:<runner>` values still match and are rewritten); the config name is `detail`, only a
tie-break (a reinstall keeps the key). The scan computes the whole assignment first (shifted ids keep their keys), counts uninstalled
rows as seen, and refuses a library root other than the stored one (`check_signature(db, source, canonical pga.db path, rows)`: a database that has identities but no stored root stores it only when the scanned rows match some of them; a stored root that no longer exists is replaced when the rows match; `adopt_signature` forces one). A key minted for a
reused id has `cats_stale = 1` until the app cleared the old Lutris category rows. This is set only when the row at the id differs from the old game in slug and config name, whatever the runner (a reinstall keeps the slug; one scanned as uninstalled in between counts only when the new slug has nothing in common with the old one: a slug that contains or is contained in the old one, such as doom and doom-eternal, is taken for a reinstall and keeps the favourite, hidden and category links); more than 3 such ids (or over 5 % of the games, with 2 or more) in one scan is another library, not reuse: nothing is deleted and the user gets one toast. The setting `clean_stale_categories` is off by default and turns the clean-up on (new keys are kept, no category row is touched). The set of links to delete is stored at the first attempt, so a link added in Lutris after a failed first attempt but before the retry survives; if the first attempt itself cannot read pga.db, the set is taken at the next attempt and includes links added meanwhile; the app deletes the rows on a worker thread, logs each id and row count, and tries a failed id again on every library load (and before the next favourite or hidden write on that game). While `cats_stale = 1` the game is shown as not favourite and not hidden, so the old game's flags are not inherited. `ext_kv_set` counts bytes, rejects NUL and keys
over 256 bytes, caps 256 keys and runs check and insert in one transaction; `ext_forget` also clears kv, queue and library records;
`housekeeping(now)` (prune events and the rolling backup) runs at start and then daily. `StateDb::daily_backup` writes
`state.db.daily-<YYYYMMDD>` after an integrity check (7 kept); on a corrupt file `open` restores the newest valid backup
(`OpenOutcome::Restored`) before it starts fresh; the app shows a toast for `Restored`, `Recovered` and `ReadOnlyNewer` at start. A restore or fresh file made by an `lco-ext` command is kept in the kv row `last_restore_notice`; the console shows it once at start and removes it (`StateDb::take_restore_notice`).

lco-input: Select and Start are sent on RELEASE of a short tap (under `TAP_MAX`, no Select+Start chord); `Held` reports the Select and Start of ONE pad (the chord needs both on the same pad; Select on one pad and Start on another is not the chord), `back` is the OR over all pads. The right stick (`RightStick`) is made only while the app sets a flag, at most every 16 ms; the last value is sent when the gap has passed and a return to the centre at once. New events: `TriggerLeft` / `TriggerRight` (Home / End), `LeftStickClick` / `RightStickClick` (F7 / F8) and
`RightStick { x, y }` (analog, dead zone applied, rest is exactly 0). The SDL source polls with its own sleeps (4 ms for 10 s after
the last event and while any button, deflected stick or trigger is held, then 50 ms): SDL's own timed wait woke the thread about 950 times a second.

lco-desktop: `KwinScript` serves `org.lutris_console.Activate.Report` for one call and the script reports what it found (none = `Err`,
so the WindowsRunner runs; a gated window = `Ok`; raised = `Ok`; no report in 2 s = `Err`). `RealPower::perform` decides
`PowerError::Blocked` from logind's `Can*` answer before sending anything (real logind says `inhibited` for a block inhibitor of the user's own uid and `yes` for a delay inhibitor; `inhibitor-blocked` is another user's block inhibitor; all are `Avail::Blocked`, so the menu entry stays enabled and pressing it says an app is blocking), refuses a second request
while one waits (`Busy`) and reports a wait that ran out as `NoAnswer` (the request may still run).

## What a theme can do on its own, and what the host asks (hardening pass)

A theme is trusted code: it can press every wired callback, with no user input. The host therefore decides what needs a person:

- **Questions.** `power.sleep`, `power.restart`, `power.shutdown`, `power.logout`, `app.exit`, `game.stop` and every action with `confirm` or `danger` open a `dialog` layer first (`Registered.confirm`). The theme draws the dialog; `Dialog.respond` counts only while that dialog is the top layer, for Yes after the host saw an accept press since it opened (the pad's A through the router, Return, Enter or Space in the window, a mouse press or a first touch; auto-repeat, a release and every other key do not count; one press answers one question), and after the minimum on-screen time (`dialog_min_shown`, 300 ms; zero in scripted runs). Cancel (B, Escape) is never held back: it only closes the question.
- **One question at a time.** A question on screen is never replaced. A new one is refused with a toast ("Answer the question on screen first"). The keep-or-revert theme question reverts when it is left in any way (B, a route change, a layer, the 15 s timeout); a theme that cannot be asked about is reverted at once.
- **Layers.** A theme may open only `main-menu`, `context-menu` and `power`. Nothing opens over a modal layer.
- **Host-drawn questions.** Extension consent and removal, a setting that names a command and an extension action that runs a command are asked in a box the host window draws (`ask_host`); a theme cannot answer them. Not done (phase 5): a notice with the author or signature of an extension on first use.
- **Why a theme's `Dialog.respond(1)` can be ignored (r27-DL-7).** A Yes counts only for the top `dialog` layer, after the host saw an accept press (not auto-repeat) since the dialog opened, and after 300 ms on screen. So a theme that auto-answers a dialog on a timer does nothing. That is by design; the answer comes with the next real press. A Cancel always closes the question.
- **Notes from the hardening records, placed by the docs sync.** `Game.playtime-s` and `last-played-s` are -1 when unknown; the not-installed badge key is `not-installed`; `Nav.roots` has no extension roots yet; hints follow the game state; `Field.raw` is empty for core fields (the tier and controller fields set it). `Nav.go` and `Nav.open-layer` refuse any route or layer outside the phase 4 set with "not available in this version" (routes: home, library, collection, hidden, game, details, search, settings, properties, extensions, theme-picker, splash, panel, categories; layers: main-menu, context-menu, submenu, add-to-category, power, dialog, picker, osk, text-entry, filter; `pause` is phase 11). Panels are not wired to any entry point until phase 10; the base panel page only shows what it is given (route `panel`, params `<extension-id>/<panel-id>`, fills `Panels.page` from the extension's `panels.get`). `TextEntry.before-cursor` (1.1) is the first `cursor` characters of `value` (bullets for a secret); a theme that does not pass it gets a caret at the end. The tab strip is All, Favourites, Recent and then the user's categories (never a tab per runner). The base theme reads colour and card-size tokens from `tk.*` params (`Params.items`, first 32), not from token files. `Lco.revision` goes up whenever something a `pure` callback reads has changed; mix it into the call so the binding runs again. `Lco.min-text()` is the window height divided by 50; the widgets clamp their derived text sizes to it, and the labels on pad glyphs follow the glyph size. Not implemented (phase in brackets): root panel manifest fields and `Panels.activate` (10), `badges.get` and per-game extension pages (8; the declarative badges of an extension manifest are built in phase 4), `MediaItem`, `MediaSet.extra`, `GameDetail.shots`, range facets and metadata invalidate (5), `ConsentSpec` (6; the Dialog fallback is used), achievements and stats fields (12, 10), the browse picker contract (8). For an extension action the host writes the extension name into the dialog title ("<ext>: ...") and a first body line "From <ext>", and prefixes toasts with "<ext>: "; commands always get a host-composed confirmation. Test authors: the script commands are listed in `crates/lco-ui/src/e2e.rs`; `LCO_E2E_PRODUCTION=1` with `--script` keeps child theme validation and the boot guard on.
- **Notes from hardening round 2.** (1) `GameDetail.description` is reserved and always empty: read the field `short_description` in `fields`. (2) `Library.sort-desc` is an `in` property; a theme changes the direction with `toggle-sort-dir`. (3) `Nav.zone` is read by Rust only when it pushes the hints, so set it before the key press that causes the refresh. (4) A `WStyle` a theme builds itself should have a font size of at least `Lco.min-text()`; the widgets clamp their derived sizes to it. (5) The hint glyph value `lb+rb` is new in 1.1: one prompt (shown as `Tab`) for the shoulder pair. The host sends it only to a theme that declares `api` 1.1 or newer; a 1.0 theme gets `lb` and `rb` as two hints with the same label; a theme that draws `h.glyph` itself must split the value at `+`. (6) `Theme.has-params` is always false and `Themes.open-params` does nothing until phase 6. (7) `ThemeListing` (the picker's list) has an extra field `api`, the `api` string of the theme's manifest (empty when the manifest does not load); it is not a theme-facing member. (8) `ThemeStore` is saved per theme id in `state.db` since phase 6a (see below). (9) `Extensions.consent` and `Extensions.respond-consent` are inert: the console asks consent in its own window. (10) `game.stopped` carries `exit` = `stopped` or `unknown` only: Lutris gives no exit code. (11) Steam playtime is `unknown` (-1) for a game whose service or runner is `steam` until phase 5 reads Steam's files. (12) Search keeps no place memory (a new search starts at the top), the About page has a note on the Guide button (if Steam takes the button from the console), and `cfg.preset` follows a palette choice only while the base theme is active (another theme keeps its own palette in its settings file). (13) Notices: one sticky notice slot (the restore notice, a quarantined config) stays until dismissed and other toasts wait behind it; every notice is also listed in About. (14) Extension errors: a host call that is refused because the extension has too many requests in flight (`CallError::Busy`) reaches the extension as `-32004` with the message "the extension is busy with other requests"; a crashed extension is `-32603` with `data.reason = "extension crashed"`. `tests/perf/script-measure.sh` is the script that drives `--script` for CPU numbers, `tests/perf/measure.sh` has the modes idle and real.
- **Extension settings apply at once (r27-NF-12).** The Hub applies each extension setting row when it changes (`hub_ext.rs`); `FormState`'s dirty, Save and Revert serve theme-driven forms only. A secret typed in a row is stored at once and cannot be reverted. Recheck this when Properties becomes a two-phase form (phase 4).
- **Not done (statement per callback).** The list above is the rule; a per-callback table in `api.slint` is not written.

## Phase 4: what the console writes, and the changes of theme API 1.2

- **The three write paths** (spec 4.1, 4.9). (1) Lutris's `pga.db`: the `favorite` and `.hidden` categories and the user's categories, only through `lco_core::categories` (`Writer`), with a dated backup before the first write of a run and a snapshot (`pga-snap.*`) before every destructive change. (2) A game's `games/<configpath>.yml`: only through the Python helper (`lco_core::lutris_helper::HelperCmd::apply` and `restore`), only on Save in Properties or on Restore previous, with a backup of the file first. (3) The console's own `state.db` (`lco_state`). Every path takes its target from one `WritePolicy` (`Real`, `Fixture` under a `.lco-fixture` marker, or `Off`); everything else of Lutris's is read-only, and nothing is ever created under `~/.config/lutris`. Test only: `LCO_HELPER_CMD` names a fake helper script and `LCO_HELPER_KILL_MS` shortens its 10 s kill timeout, both honoured only under `WritePolicy::Fixture` (`HelperCmd::use_test_helper`).
- **Calls whose behaviour changed in 1.2** (spec 7.1; not gated on `Lco.api-minor`, so they hold for a 1.1 theme too). `Library.rename-collection(id)`: in phase 3 it had no handler and did nothing; now it opens the `text-entry` layer ("Rename category") and the name comes from there. `Library.delete-collection(id)`: did nothing in phase 3; now it opens the app's confirmation window and deletes nothing by itself. `Forms.save()`: for a command-like key (a program the app will run) it opens the app's confirmation window and writes nothing until a real accept. `Library.toggle-facet(field, value)`: did nothing in phase 3; now it is the two-state form (off, include) of `Library.cycle-facet`. `Dialog.respond`, `Extensions.respond-consent`, `Extensions.set-enabled` and the extension dialogs behave as hardening left them (they never answer the app's own window).
- **Content that changed.** `Library.tabs` is All, Favourites, Recent and a tab for every category (Lutris's too), never a tab per runner; `Actions.main` gains `nav.hidden` ("Hidden games (n)") and `nav.categories` ("Categories"); `Extensions.host-state` and `Extensions.host-note` say when the extension host is off and why.

## Phase 4: the lutris row (merged at M4; the full signatures are in docs/phase4/api-lutris.md)

- `lco_core::categories`: the category writer of spec 4.3 (`Writer::new(paths, policy.backup_dir(), policy)`, then `add_game`, `remove_game`, `undo_add`, `rename`, `merge`, `delete`, `undo_delete`, `clear_game_categories`, `set_flag`, `snapshot`). Category write results carry `check_failed` (a write committed whose check failed); an `Err` means nothing was written, except for `set_flag` and the id-reuse clear, which are safe to run again.
- `lco_core::categories::restore_plan` and `Writer::restore`: `lutris-console cats restore` (4.8). The identity rows are a plain argument (`IdentityRow`); the plan is read-only, `restore` writes the missing links in one transaction after a snapshot.
- `lco_core::categories::open_read_only_quiet`: opens a SQLite file read-only without making `-wal` or `-shm` files beside it.
- `lco_core::policy`: `WritePolicy` (`Real`, `Fixture`, `Off`, spec 4.9), `discover_paths` (the only resolver of the Lutris folder: `LCO_LUTRIS_DATA_DIR` counts only in test mode) and `LiveGuard` (the live round's `LCO_LIVE_GAME_ID`). `WritePolicy::backup_dir` is the backup folder of a write, chosen by the policy (defined in `categories/backup.rs`).
- `lco_core::lutris_helper`: the one helper path (`HELPER_REL`, `helper_path()`), `HelperCmd` (`installed(python, test_mode)` in the app: a test run outside a fixture gets a command that starts no process, `HelperCmd::off`, whose every call answers `HelperError::Off`, spec 4.9; `info`, `schema`, `apply`, `restore`, `list_backups`, `journal`, each blocking: call it off the UI thread), typed replies and `HelperError`, `check_helper` (the line of `--check-helper`), `reconcile_journal` and `EditRow` (the `properties_edit` rows the console writes).
- `lco_core::yaml_watch`: `SaveWatch`, the overwritten-edit watch of D55 (`remember` after `apply`, `changed` on the 2 s tick, `judge` with a `schema` reply, `check_now` on page open and before a launch, `forget` after `restore`).
- `lco_core::mask`: the D40 secret mask in Rust (the same rule as the helper's `mask.py`).
- `lco_core::lutris_probe`: `LutrisProbe` (is Lutris open, D55), `BusThenProc` (the bus, then `/proc` when the bus cannot be reached), `ProcScan` and `FixedProbe` (tests and the fake world). `lco_desktop::lutris::lutris_on_session_bus` is the bus read (`net.lutris.Lutris` has an owner).

## Phase 4: the data row (merged at M4; the full signatures are in docs/phase4/api-data.md)

- Opening: `lco_state::applock::AppLock::take(data_dir)` (`app.lock`, `Ok(None)` when another console holds it) and `applock::enforce(true)` at the start of the app; only the lock holder migrates, recovers or creates state.db (4.6). `StateDb::open` of a process that does not own the schema, and `open_no_migrate`, give `Error::NeedsOwner { found, needs }` for an older or missing file. A failed migration is `Error::MigrationFailed { failed, at, backup, reason }` (the file stays at `at`; its text names the `.bak-v<n>` copy); the console then runs with state unavailable (4.8). Migration 0005 is the fifth `MIGRATIONS` entry with the post-step `migrate_0005_names`; `LATEST = 5`.
- Notices, each taken once after open: `StateDb::take_name_merge` (twins merged by 0005, `NameMerge`) and `StateDb::take_fold_notice` (the fold re-run of 4.2, `FoldNotice::text()`).
- Names (D19): `lco_state::names::{normalize_name, check_name, NameKind, NameError}` and the `check_*` functions of each store for live text entry; `NameError::text(kind)` is the 6.3 line. The same rules for a category are `lco_core::categories::check_name` (the pga side); the test `name_rules_match_lco_core` keeps the two equal.
- Stores: tags (an Undo keeps the id), statuses, custom fields and their values (options compared by fold, a respelled option rewrites the stored rules), saved filters, smart playlists, badges, and `rule_users` for the delete windows. A status or field Undo returns the id it used (the old one when still free).
- Categories: the `console_category` registry and `reconcile_categories` (4.5). After each load the ui calls `reconcile_console_categories(pga, accepted, mass_reuse, now)` and shows `Reconcile.toast`; `purge_deleted_categories` at the end of each 10 s Undo and at start. The registry half of each 4.3 write (`create_console_category`, `set_category_lutris`, `category_emptied`, `rename_console_category`, `merge_console_category`, `mark_category_deleted`, `undo_category_delete`) runs after the `lco_core::categories` write.
- Epochs and identity: `epochs()` reads the state, play and field epochs in one read; `identity::scan` returns a `Plan` whose `wrote` says when `lco-library` bumps `identity_gen`; `identity::mass_reuse(&plan)` is the content guard of 4.7. `LutrisFacts` and `stale_keys` give unknown, not 0, while a game's id is checked (D64).

## Phase 4: the rules row (merged at M4; the full signatures are in docs/phase4/api-rules.md)

- New crate `lco-rules` (5.1 to 5.8): the field registry (`Registry::build` from `RegistryInputs { custom, ext }`, swapped through `RegistryHandle`), the validator and compiler to fixed SQL with every value bound (`compile` gives `Compiled`; `can_save()` is `Rules.can-save`), and the query connection `QueryConn` (state.db with pga.db attached read-only, the pga temp tables, the lazy `t_play` and field tables under the 2 s `BUILD_LIMIT`, the 250 ms query budget on an injected `Arc<dyn Clock>`).
- One request on the `lco-query` thread: `prepare` (ids, compile, `refresh`, the lazy tables), then `run`, `count`, `groups` or `facets` with the same `ListOpts`; `TooSlow` and `Error::BuildTooSlow` keep the previous result and show "This rule is too slow". After a table build only the newest queued request runs (the bench case `play_build_with_queries_arriving` times that loop). Results are cached by `cache_key` in a `ResultCache` (an LRU of 16; groups add their field with `CacheKey::with_part`).
- One list predicate, `list_predicate(show_hidden, search_active)`, for the Library list, groups, facets and counts; the Hidden view is `run_hidden` or `run_hidden_sorted`; `collection_counts` and `known_counts` count what the lists show.
- The rule editor: `view(rule, &compiled, &reg, &names, steam_n, &ext_name)` gives the rows and the sentence; the operator picker lists `editor_ops(def)`, the field picker groups by `Ns::group_label()`. The errors that block Save are `Reversed`, `AgeRange`, `EmptyText` and `EmptyList`.
- Smart playlists (`smart_playlist`), presets (`FilterState::from_preset`, `to_preset`), sorts (`Sort`, stored as `{"field", "dir"}`), and badges for the visible window (`badges`, `check_badge_rule` at extension load).
- `lco-core`: `sort::sort_games_in(&mut games, mode, reverse)` puts unknown playtime and last played last in both directions (a caller must not reverse a sorted list); `search.rs` is unchanged from phase 2 (`search_matching_unchanged`).

## Phase 4: the ext row (merged at M4; the record is docs/phase4/ext.md)

- Protocol 1.1 on the host (`lco_ext::PROTOCOL = "1.1"`, `PROTOCOL_1_1_MIN_HOST`, set at release): groupable fields, the one-line `list` refusal, declarative badges, one error line per manifest over a cap, `protocol_min`, and the `lco-ext check` warning on a missing or low `min_host`. The 1.1 example is `extensions/examples/hello-rules`.
- `ExtHost` implements `lco_base::ExtFieldSource` (the enabled extensions' fields, the rows of `t_source_prio`, and `generation()`, which moves only when the declarations change, also after `lco-ext enable` or `disable` in another process). `ExtHost::ext_badges()` gives the badges with a rule; the ui turns each `ExtBadge` into the rules' `BadgeSpec` and reads them again when `generation()` moves or `ExtensionsChanged` arrives.
- State: `SharedState = Arc<Mutex<StateDb>>`; `HostConfig.shared_state` hands the app's one connection to the host and `ExtHost::shared_state()` hands it back. `ExtHost::new` migrates only when `schema_owner` and `lco_state::applock::may_own_schema()`; every `lco-ext` command passes `schema_owner = false`.
- `field_value`: `typed::value(field, kind, &value)` is the one "unknown" rule of the Details page and the stored rows; `typed::field_row` gives the stored shape per registry kind. The worker's lookup stores a fresh answer, and a saved one when `field_value` is behind; the UI thread's cache-only lookup stores nothing. Remove deletes the extension's rows (`override = 0`). The Details page ranks as `lco_rules::best_value` does (`MetadataSource::published_priority()`, 0 for a source not in `t_source_prio`).
- Answers and actions: `select_game_ticketed(game, network, done)` and `answer_is_current(&ticket, shown_key)` drop an answer for another game or an older request; `dynamic_actions_cancellable(&game, Some(&cancel))`.
- Questions (8.4, D69): `consent::ExtQuestion::{consent, remove, action, prompt}` build the app's window; extension text goes through `consent::ext_text` (6 lines, 300 characters) and a `confirm` prompt through `consent::prompt_text`; `settings::asks_confirm(ty)` says when a setting change asks first.

## Phase 4: the theme-base row (merged at M4; the record is docs/phase4/theme-base.md)

- `themes/base` draws every screen and layer of spec 7.2 except the app's confirmation window; the four probe themes `themes/_probe-handheld`, `_probe-orbit`, `_probe-flow` and `_probe-blades` extend it with their own file for every request-1 screen (stand-in looks, 7.4); `themes/_test-hostile` is base with a layer that calls callbacks every frame and draws a fake confirmation (for the `confirm-over-hostile` golden state).
- Base uses the 1.2 id callbacks (`Library.select-tab-id`, `select-in`, `Picker.pick-id`, `toggle-id`, `Forms.set-page-id`) and draws its badge slots only while `Lco.features` has `"organizing"` (global `Org.on`, TB-1); otherwise the 1.1 index callbacks. The probes always use the ids.
- Runner glyphs: twelve original pictograms in `themes/base/icons/` (licence lines in `themes/base/NOTICE.md`), mapped from Lutris runner ids by base's `RunnerGlyphs` table (`components/runners.slint`); an id that is not in the table keeps the text chip.
- Manifest key `[nav] lb_rb = "roots"` (schema default `"tabs"`): the look drives `Nav.roots` with LB/RB (6.0 `lb_rb_roots`; Orbit and Silver Blades). A child of base that drives the roots also sets base's global `RootKeys.on` in its root's `init`.
- New widgets and options in `themes/lco` (all optional, old defaults kept): `BadgeSlot` (`vertical`, `max-w`), `RunnerMark.max-w`, `RunnerBadge.max-w`, `ToastStack.max-w`, `FieldList.hide-unknown-group`, `GroupedRows`, `ChoiceIndex`, `FieldRow.one-line`, `RuleList.page`; the generated list is `docs/themes/api-reference.md`.
- Accessible labels tests read (7.3): "Tab: ", "Tile: ", "Runner: ", "Menu: ", "Row: ", "Toast: ".
- `lco-theme check` (and the app's child validator) no longer probes each screen when every error of a theme is in its entry file (M4 theme-base merge; a broken entry of a child of base took about 10 s in a debug build).

## Phase 4: the ui row (merged at M4; the record is docs/phase4/ui.md and docs/phase4/ui-m1.md)

- Core actions (`crates/lco-api/src/actions.rs`): `game.hide` is labelled "Hide game" (group `game`, order 50); `game.unhide` "Unhide game" (icon `eye`) is the first row of a hidden game's menu; `game.favourite` order 20; `game.categories` "Add to category..." (group `game`, order 30) opens the layer `add-to-category`; `game.remove-from-category` "Remove from category" (order 35, icon `folder-minus`) is listed only in a category view (`Library.view-kind = category`) for a Lutris game; `game.tags` "Tags..." (order 40) opens the multi `picker` (owner `game-tags:<key>`); `game.status` "Status" (order 45, `has-submenu`) opens a submenu the app answers (rows `game.status:<status key>`, and `game.status:` Clear); Tags and Status are listed only with the console's data file; `game.properties` order 60, `game.details` 70. `nav.categories` "Categories" (group `main`, order 21); `nav.hidden` "Hidden games (n)" (group `main`, order 22; `enabled = false` with the hint "No games are hidden" at 0). `collection.pin` is "Show on tab strip" in a category tab's menu. Undo rows: id `undo:<token>`, label "Undo: <what>" ("Undo: Hide <name>", "Undo: Unhide <name>"), group `undo`; a toast's `action-label` is "Undo" while its Undo is pending.
- Tabs: `Library.tabs` ids are `all`, `favourites`, `recent` and `cat:<console_category id>` (never the Lutris id); `Collection.kind` is `category` for a category tab; a category whose fold equals a built-in title is titled "<name> (category)".
- Start-up (4.6): the console takes `app.lock` (`lco_state::applock`); a second start prints exactly "Foyer is already running." on stdout and exits 0. `--fake` and the demo fallback open an in-memory state.db and say "Demo data: nothing is saved". `--version` ends in `+e2e` when the cargo feature `e2e` is on. `--snapshot` has the phase 4 scenarios `categories`, `filter`, `add-to-category` and `picker` (each on scratch copies in a temporary folder).
- The app's confirmation window (4.4, D67): `lco_themes::host::ConfirmKind` (`ALL`, `id`, `danger`, `system_raised`, `action_label`, `cancel_label`), `ConfirmView` (with `cancel` and the rows), `ConfirmRect` and `ConfirmPart`; `ThemeHost::show_confirm`, `update_confirm`, `confirm_rect(part)`, `confirm_row_height()`, `confirm_buttons_drawn()`, `confirm_rows_fit()`, `confirm_rows_elided(rows)`, `confirm_rows_width()`. The `Host` callbacks `confirm-pointer(int, int, length, length)` and `confirm-row-clicked(int)` report the compiled window's pointer events. `lco-theme dev` opens the same window for the golden confirm states (`mock::ConfirmQuestion` carries the kind and the rows; M4 ui merge).
- `lco_state` (written by the ui row): `PropertiesEdit`, `StateDb::add_properties_edit`, `mark_properties_edit_overwritten(game_key, edit_ts) -> bool` and `properties_edits(game_key)` (the masked Properties log of 4.4 step 9).
- Threads (9): user writes run on one FIFO writer thread (`Hub::write_job`); Extensions screen jobs that change state run in order on `lco-ext-jobs`; `crates/lco-ui/src/uithread.rs` holds `mark_ui` and `is_ui` until they move to `lco-base`.

## Phase perf: the views part (threads and what runs where; the record is docs/phaseperf/views.md)

- **The UI thread** (the Slint event loop, marked by `uithread::mark_ui`) runs the theme's calls (`Hub::pump`), the workers' answers (`Hub::drain`) and timers (`Hub::tick`, the step meter's zero timer `Hub::view_continue`). It does no file, database or process work, and nothing that grows with the library on a focus move: `Library.select(i)` reads the id the shown model has at `i` (`ApiHost::view_id_at`), the selected game's row is the list's row (`Hub::row_for`, a lookup by id), and no list is built, compared or written. It applies prepared changes: `Hub::apply_view` puts an answer in place (work that grows with the tabs and sections, not with the games), the push compares list versions (`LazyRows::begin`: the same version is skipped, a diff waits for steps, anything else is one reset), and `Hub::view_steps` applies whole splices until the running UI-thread step has worked `STEP_BUDGET` (3 ms, D-6; a step applies at least one), then arms a zero timer for the rest (`arm_step_timer`, armed again when the hub is busy). `Library.selected-index`, `selected-section-index` and `selected-in-section` are pushed in the step that moves the selected game (`ApiHost::sync_selection`: where the shown models hold it). The step meter (`Hub::step_open` and `step_close` around `pump`, `drain`, `view_continue` and `Hub::metered`) counts the steps that did work, their sum and the longest one (`ViewState::steps`, `busy`, `longest`; the bench reads them). A row's value is built only when the theme reads it (`LazyRows::row_data`), with the cover the art store holds at that moment; a read that finds no cover asks for it (`RowSource::take_wanted`, `Hub::want_read_covers` on a zero timer, `arm_want_timer`, armed again when the hub is busy: the wanted list calls its hook only for its first id). A plain or keyed list pushed from the same rows as its last push builds no values (`ApiHost::source_skips`; the tab strip and the collections of 200 categories cost about 1 ms a push before), and the tab list is built once per change of what it is made of (`organize::TabMemo`: each registry row's id, strip flag, name and pga.db name, each pinned playlist's id and name; a category tab carries `TabCat`, the registry id and the pga.db name, not the whole row).
- **`lco-view`** (`crates/lco-ui/src/viewwork.rs`, `viewwork::Worker`, started on first use as `query::Worker` is; a dead one is started again once with a warning, and the shown view stays until its next answer): a `ViewReq` goes in (a generation, the route and tab, sort and direction, the grouping and the collapsed sections, the search text, show-hidden, the engine's list with organizing on, the selection, an `Arc<viewwork::Lib>` snapshot with an index by id, and the lists shown as the diff bases); a `ViewOut` comes back on the hub's queue (`Bg::View`): a `lazy::ViewList` for `Library.games`, each section, Home's recent games, the favourites and the search results (`ids`, `rows` without pictures, `revs`, `pos`, `key_pos`, `version`, `order`, `diff`), the counts (visible games, Hidden games, each tab, each Lutris category), where the selected game is (`sel_index`, `sel_section`), the cover files near the focus with their modification times, and the held art files that changed on disk (a reload). Only the newest queued request runs; an answer to a request older than the last one sent is dropped (`ViewState::dropped`). The list builders (`view_games`, `rows`, `visible`, `search_games`, `hidden_count`, `home_games`) were moved from `Hub::rebuild`; each asserts it is not on the UI thread and counts its calls (`ViewStats`). Art jobs run there too: `ArtReq` (the covers of a focus move, or of rows read without a cover) and a check of the held files on a reload that changed no game (`viewwork::ArtCache`: `Deps::cover_of` and one `stat` per file, once per game until a reload finds its file changed; a file is kept by id with the fingerprint of the game it was found for, so an id that Lutris gave to another game is looked up again). Each `ArtPath` names that fingerprint and the art epoch of its request, and `Hub::art_arrived` drops one found for another game than the one its id holds now, or under an earlier epoch (the demo world before `adopt_real_world`), as `Bg::Image` drops a late picture. `Deps::view_inline` (tests, `--snapshot`) builds the request at once, on a short-lived thread when the caller is the UI thread.
- **The art store** (`crates/lco-ui/src/art.rs`, on the UI thread, no file work): the decoded covers (in the `lazy::RowSource` every list model reads) and heroes, the files they came from, the requests on their way; `ART_BUDGET_BYTES` (96 MiB, width x height x 4 per picture) for everything outside the keep set (the selected game, 12 games before and 36 after the focus in the current list, Home's first 24), oldest first; heroes also at most `HERO_CAP` (6) outside it. The image loader's threads (`images.rs`) decode as before and answer with `Bg::Image`.
- Unchanged: `lco-query` (with organizing on, its ids reach `lco-view` in the next `ViewReq`, D-5), the writer queue (`Hub::write_job`), the `Hub::bg` workers, `lco-ext-jobs` and the extension host's threads.
- New API: `api::lazy` (`Row`, `ViewList`, `Diff`, `Splice`, `MAX_SPLICES` = 64, `LazyRows`, `RowSource`, `GameList`); `LibraryState.games`, `recent`, `favourites`, `SearchState.results` and `Section.games` are `GameList`s (plain rows in the mock and `HubLite`, view lists in the hub; `GameList::len`, `key_at`, `position_of_key` and `has_key` read no row); `ApiHost::set_game_list`, `apply_steps`, `view_pending`, `set_selection_index`, `set_section_selection`, `patch_view_id`, `view_id_at`, `row_source`; `api::host::row_compares` (tests); `Deps::view_inline`, `Deps::meter` and `Deps::step_budget` (`hub::STEP_BUDGET` in the app; `None` applies every splice at once); `Hub::metered` (`e2e` builds: the bench).
- Theme API 1.3: `Library.selected-section-index` and `Library.selected-in-section` (`LibraryState::selected_section_index`, `selected_in_section`; -1 when not grouped or no section holds the selected game), pushed in the same step as `groups` and `selected-section`; `lco_themes::vocab::API_MINOR` is 3.

## Phase perf: the covers part (the image loader; the record is docs/phaseperf/covers.md)

- **The image loader's threads** (`lco-img-0` to `lco-img-2`, from the hub's `images::Loader::new(3)`): their cache of decoded pictures keeps at most `images::LOADER_BUDGET_BYTES` (32 MiB, width x height x 4 per picture), the least recently used dropped first, instead of 200 entries (`CACHE_CAP` is gone); a picture bigger than the whole budget is not kept. The cache only saves a second decode: what is shown is held by the art store.
- **Heap trim** (the private module `images::heap`, D-7): the thread whose job empties the queue asks `TrimPolicy` once. When the resident size (`/proc/self/statm`) grew 16 MiB or more since the last trim, it calls `malloc_trim(0)` (glibc builds only, a no-op elsewhere) and logs `heap trim: rss A MB -> B MB in N ms` at debug level (target `lutris_console::images`). The first drained queue only takes the starting point. It never runs on the UI thread (a debug assertion). `Loader`'s API (`new`, `request`, `pending`, and `cached` in tests) and the 600x900 decode cap are unchanged.

## Phase perf: the gate (a new library snapshot and the identity keys off the UI thread; the record is docs/phaseperf/record.md)

- **`lco-library`** (`crates/lco-ui/src/hub_library.rs`, one short-lived thread per snapshot): `Hub::set_library` and `Hub::set_library_at` hand the new snapshot to it with the shown snapshot, its keys and the keys the session gave out (`keys_used`, now an `Arc`). It makes what grows with the library and was done on the UI thread before (moved from `set_library`, not rewritten): the compare with the shown snapshot, the index by id (`viewwork::Lib::new`), the fingerprints, the interim keys of phase 4 spec 9 and the key map (`LibReady`, back on the hub's queue as `Bg::Library`). `Hub::apply_library` puts it in place in one step when it answers the newest call, no write was confirmed since its load started (`set_library_at`: dropped, and the next tick loads again) and the hub still holds the snapshot and keys it read; when those changed it is made again (`LibPrep::remade`), after two such answers in a row on the spot. A snapshot ends its drain step (`Hub::drain_quiet`): its view, its scan and the engine's answer come in later steps. `Deps::view_inline` (unit tests, `--snapshot`) prepares it at once, on a scoped thread when the caller is the UI thread; the demo fallback's real library (`adopt_real_world`) too, so the demo games are never shown with the real launcher. With no thread for it, it is made at once.
- **The identity scan** (`Hub::request_identity`, a `Hub::bg` worker): the job shares the snapshot (`IdentityJob::lib`, an `Arc<viewwork::Lib>`, instead of two copies of the games) and its worker finds pga.db's canonical path (`pga_root`: `canonicalize` was on the UI thread). After the scan the worker makes the answer's key changes (`plan_keys`, `KeyPlan`: the ids the scan left out keep their keys, the pairs to remap, the ids that are another game, and new copies of the alias and given-out tables, `remap_tables`); `Hub::apply_identity` remaps the hub's own keyed state (`remap_held`) and swaps the two tables in when the hub still holds the ones the plan was made from (`KeyPlan::fits`, counted in `Hub::ident_plans`), else it makes the changes itself as before. `Identity::key_str` reads a key without a copy.
- **`lco-drop`** (`library_prep::drop_later`, one thread started on first use): the replaced snapshot, identity and key tables are freed there; freeing thousands of strings took up to a millisecond on the UI thread.
- Not moved (open items in the record): the tracker's copy of the games in main.rs's reload (`Tracker::set_games(lib.games().to_vec())`) and the stat of pga.db by the 2 s library tick are still on the UI thread.

## Phase perf, after the install (2026-11-28; the record is docs/phaseperf/record.md, "After the install")

- **`Nav.remember` while a page opens.** On a Library-type page (`library`, `collection`, `hidden`) that was just opened by `Nav.go`, `Nav.back` or a menu entry, the hub ignores `Nav.remember(screen, i)` until the page's view is applied (`AfterView::FollowRing` queued): the hub still holds the lists of the page that was left, so `i` names no game of them. When the view is applied, `follow_ring` puts the ring on the remembered game and pushes its index even when it equals the last pushed value (`ApiHost::forget`), so a grid that restored `Nav.recall` meanwhile follows. Otherwise `Nav.remember` reads `i` in the rows the theme's model shows (`ApiHost::view_key_at`, `LazyRows::key_at`), as `Library.select(i)` does. A theme needs no change.
- **A tab switch** (`AfterView::TabSelected`, the review of this section). When the tab's view is applied, the hub selects the D82 place and pushes `Library.selected-index` even when it equals the last pushed value (`ApiHost::forget`, as `follow_ring`): base's `pick-tab` puts its grid on the first card after `select-tab-id`, and with the index pushed last that push was skipped, so the ring stayed on the first card while the hub had another game selected. The grid then reports the place (`Nav.remember`), filed under the new tab. A theme needs no change.
- **Boot guard.** `GOOD_AFTER` (`crates/lco-ui/src/app.rs`) is 30 s, was 120 s; the timer is `app::good_start_timer`. `NO_FRAME_GOOD_TICKS` stays 3, so a renderer that reports no frames is forgiven at 90 s (docs/final-round.md Q-87).
- **Test hook** `LCO_E2E_VIEW_DELAY_MS` (`--script` runs only, 1 to 10000 ms, `app::view_delay`, `Deps::view_delay`): `lco-view` holds every list answer back that long, so a page always opens before its lists (tests/e2e/library.sh, the grouped run). A start with the variable logs `test hook: view answers held back N ms`; a start without `--script` never arms it (tests/e2e/startup.sh, run `hook`).

## Phase 6a: UI sounds, theme music, idle (theme API 1.4)

- **Crate `lco-audio`** (new): `Audio::start(AudioConfig::from_env(data_dir))` starts one engine thread that owns the output; the UI thread sends `Cmd` values (`Theme(Box<ThemeAudio>)` once per theme, `Ui { slot, gain }`, `Route(Option<String>)`, `MusicGain`, `Active`, `Game`, `Duck`, `Quit`; `Music(Option<MusicReq>)` is for tools and tests) and never waits. The engine thread looks for the files of a slot or a route itself and keeps each answer for 5 s; the app's UI thread is marked (`chain::ban_lookups_here`) and fails a debug assertion when it looks for a sound file. The music logic is ported from batocera-emulationstation `AudioManager.cpp` (MIT, notice in `engine.rs` and `docs/third-party.md`). `MusicChain::resolve(route)` and `SoundChain::resolve(slot)` give the source of 3.5 (they read the disk: engine thread only); `probe(path)` gives format and length (wav, ogg Vorbis, flac, mp3; Opus refused) for `lco-theme check`; `synth::render(preset, slot)` makes the four built-in presets; `gain(v) = 10^((v-100)/40)`, 0 silent. The output opens with the first sound and closes after 45 s of silence; a device error is silence and one log line. An output that dies while it is open (PipeWire restarts) reports itself (`backend::Lost`, `Cmd::Lost`); it is closed, the song keeps its place, and it is opened again after 3 s, or after 60 s when it dies again within a minute; once the default device has worked, no other one is taken. Decoders run behind `guard::guarded`: a file whose decoder panics (a cut-off mp3) does not play, and a panic anywhere in the engine is caught (`Engine::turn`) and sound goes on. A looped song is a row of passes decoded on the engine thread and queued a second ahead (`song.rs`). `LCO_AUDIO=fake`, or a data folder under a `.lco-fixture` marker, selects the fake sink, which opens nothing and writes `LCO_AUDIO_LOG` lines `ui <slot>` and `music start|change|pause|resume|stop <source>` (plus `error ...` lines: once when no device can be opened, when the open one was lost, once per song or UI sound that does not play, and when the engine started over after a panic).
- **`lco_desktop::screens`** (new): `start(window_output, on_change) -> Arc<dyn ScreensOff>`; `off()` is true when the DPMS mode of the window's output (KWin `org_kde_kwin_dpms` over `wayland-client`) is not On, that output is gone or replaced by a single-mode 640x480 placeholder, or `org.freedesktop.ScreenSaver.GetActive` is true. `LCO_SCREENS_FAKE=<file>` (holding `on` or `off`) replaces it; in test mode without that variable it is never off. It never runs `kscreen-doctor`.
- **Config** (`lco-core`): `ui_sounds` (true), `ui_sound_volume` (85), `music` (true), `music_volume` (80), `idle_after_s` (60, held to 15..600, no Settings row; `Config::idle_after()`).
- **State** (`lco-state`): `StateDb::theme_store_all(theme)` reads every key of one theme's store; `theme_store_put(theme, rows)` writes a batch, whole or not at all.
- **App** (`lco-ui`): `audio_bridge.rs` (host slots, one per key press, `Lco.sound`, music per route and theme, the Settings > Sound rows), `idle.rs` (`Motion.idle` from its four causes), `theme_store.rs` and `api/store_caps.rs` (the ThemeStore per theme: read when the user picks the theme and written one batch at a time in `bg` closures, 2 s debounce, a failed batch put back, saved keys first, 256 keys of 256 bytes, 4096 bytes per value; each instance reads and writes the store of the theme it belongs to, `ApiHost::theme_shown`), `hub_sound.rs` (the hooks inside the hub). `Params.aspect` is `api::fill::params_aspect(w, h, design.aspects)`. `Lco.features` has `"audio"`.
- **Theme kit** (`lco-themes`): `API_MINOR` 4 (`Motion.idle` and `Params.aspect` are the 1.4 members; 1.3 is phase perf's); `audio_check::audio_diags` (codes `audio-missing`, `audio-format`, `sound-long`, `audio-route`); `analyze::api_gate(theme, app)`; `members::{parse, surface, read_list}` (the member lists of the golden themes, shared with `lco-ui`); the mock sets `Motion.idle` (`--flag idle`, `MockRig::idle`) and `Params.aspect`; `conformance` has the check `ambient-endless` (`Options::ambient`); `ThemeManager::active_chain()`.

## Theme API 1.6: game details, pictures, logo places, decks

- **Crate `lco-media`**: the facts, news, trailers, screenshots, SteamGrid pictures, decks, walls and logo places that NXE had for itself. `lco-nxe` and `lco-ui` both use it and share its caches, so a picture or a logo place chosen in one theme is there in every theme.
- **Globals** (`themes/lco/api.slint`): `Online`, `Artwork`, `LogoPlaces`, `Decks`, `Saves`, and the filled `MediaSet`, `GameDetail` and `Video`. Guide: docs/themes/guide.md, section 3.4. `API_MINOR` was 6 then (1.5 is the number of a branch that is not merged; see "Theme API 1.9" below).
- **App** (`lco-ui`): `hub_media.rs` (the jobs), `hub_art.rs` (the four globals), `hub_details.rs` (Settings, "Game details": online details, trailers, the IGDB keys, and the paste into a text entry).
- **Consent.** `online_details` in `config.toml` is on for somebody new (`Config::first_start` writes it, docs/privacy.md names it) and off for whoever had Foyer before and did not switch it on; every way to switch it on goes through `ConfirmKind::OnlineDetails`, drawn by the app. `ConfirmKind::KeysForget` asks before the keys are removed. The IGDB keys (`igdb.toml`, 0600) and the SteamGrid key never reach a theme.
- **Save backups** (`lco-media/src/saves.rs`, `hub_saves.rs`): Ludusavi's command line, asked on one thread. The console's own build (`ludusavi-smartsync`, the package `foyer-ludusavi`) goes before the distribution's and the Flatpak, and takes over what was set for them once (`lco-media/src/save_ours.rs`). Its cloud is only used for backups in Ludusavi's own folder, and as Ludusavi has it (`cloud.synchronize`) until the user says it here (`cloud` in `saves.toml`). While Ludusavi's window, opened from here, is open, its settings are not changed from here: it writes them as a whole. The page Save backups of Settings (1.9: also in NXE) can change some of Ludusavi's own `config.yaml` (roots, ignored games and paths, screenshots, store clouds, redirects and, with its own folder, how many backups are kept and how: `lco-media/src/ludusavi.rs`); a copy of the file as it was is kept beside it before the first change. Settings: `saves.toml`. Before a restore (`ConfirmKind::SavesRestore`) what is there is copied to `saves-before-restore`; when that copy fails nothing is put back.
- **NXE** reads and writes the same two settings (`crates/lco-nxe/src/live/shared.rs`); values from before are taken over once.

## Phase 6a: the gate (2026-11-28; the record is docs/phase6a/record.md, "The gate")

- **The place on a list page** (`crates/lco-ui/src/hub_nav.rs`). After a theme's `Library.select(i)`, `Library.select-key(key)` or `Library.select-in(section, key)` on a Library-type page (`library`, `collection`, `hidden`), `Hub::remember_selected` files the selected game as that page's place, as `Nav.remember` does: `Nav::remember(screen, Library.selected-index)` and `Nav::remember_key(screen, Library.view-id, key, index)`. So B from a game page comes back on the game also for a theme that never calls `Nav.remember` on a list page (the four console looks; record M6-o1). It does nothing while the page that just opened waits for its view (`Hub::list_page_opening`: the rule `theme_remember` already had), and it reads no list: two map writes. A theme needs no change; `Nav.remember` stays for a theme that wants another place.
- **`TextEntryBox`** (`themes/lco/widgets-overlay.slint`): the caret blinks after the box opens and after each change of its text or cursor, and stops about 10 s later (20 half-periods of 530 ms, 10.6 s) with the caret on, as GTK's `gtk-cursor-blink-timeout` does (design only). Before, it blinked for as long as the box was open: the one endless animation of every shipped theme. With `WStyle.motion` 0 it does not blink, as before.
- **`HintBar`** (the same file): a hint that does not fit whole in the bar's own width is not drawn, nor the ones after it (base's rule, now in the widget library). The new `in property <bool> without-guide` (false) gives the `guide` hint no room, for a theme that draws its own "Main menu" group (phase 4 spec 6.6); the four looks set it and end their bar where that group starts (`width: mm.x - self.x`). Base and the probes are unchanged.
- **`moved` callbacks of the shared lists** (`themes/lco/widgets-*.slint`): `PickerList`, `ManageList`, `CollectionList`, `RuleList`, `FilterPanes` and `FormList` have `moved(int)` and `OskGrid` has `moved(int, int)`, as `ActionList` and `ContextMenu` had: the focused row really changed by a key (not when the list opens, not when the app moves the focus, not for the pointer, not at an end; a form's Left and Right and a keyboard's Left and Right are not moves). Base, Handheld and Silver Blades call `Lco.sound("move")` from them (picker, add-to-category, the Categories page, the tag manager, the rule editor, the filter panel, the on-screen keyboard; Handheld's text entry and Settings); Orbit and Flow keep their own trackers (record M5-o3). A theme that binds none of them works as before. `GroupedRows.stepped(string)` existed; Handheld and Silver Blades use it now (Handheld's section headers were silent, Silver Blades' own tracker played a second sound on RB).
- **`lco-theme conformance`**: the default `--timeout` is 300 s (it was 120): since `ambient-endless` a debug build needs about 120 s for `base`, and a busy machine ran into the limit. A `check` keeps its 20 s.
- **The query budget in tests and snapshots.** `query::Engine::without_budget`: the engine that runs on the calling thread (`Deps::inline_bg`) has no 250 ms budget, so a busy machine no longer empties its panels; the app's engine on the `lco-query` thread keeps it. `tests/perf/script-measure.sh` measures the idle CPU once the theme list has come (`wait 60 themes-listed N`).
- **`VGrid`** (`themes/lco/widgets-lists.slint`): a focus the app sets (`current`: the game it remembers when a page opens, another tab's first game) more than one row away lands at once, as base's `GameGrid` does (`lands`, guide "Long lists"); a key's step and the pointer glide as before. Since the hub files the selected game (first point of this section) a Library came back on its game, and the grid glided there over every row between: Silver Blades' blade switch cost 8.7 ms of CPU per frame instead of 6.3. New `out property <length> strip-y` (where the strip of rows is now; the tests read it). No theme needs a change.
- **The compile budget of the app's own checks.** `lco_themes::APP_COMPILE_BUDGET_MS` (1000 ms; 10000 in a debug build): `ChildValidator.budget_ms` (new field, that value) hands it to `lco-theme check --budget` (a `--budget` in `args` wins), and `app::check_options` gives it to the checks made inside the app. `lco-theme check` keeps 150 ms (1500 in a debug build) for theme authors. Before, the app used the author's budget: a check made while the machine was busy with something else warned `slow-compile` about every shipped theme, and the report, which is kept until the theme changes, left "warnings (1)" on every row of the theme picker.
- **The heap trim test** (`images::tests::heap_trim_hands_free_pages_back`): it sums the resident size of every mapping that holds one of its blocks (`mappings_rss`), not of the one mapping of its first block, so glibc splitting the arena while other test threads run no longer fails it (record M3-o8). The trim code is unchanged.
- **The first-write backup** (`lco_core::categories`, `backup_before_write`): a backup this process made counts as fresh when it is less than the write's window away from the write's clock read, in either direction. Before, a write whose clock read came just before another thread's backup saw that backup as "made after now" and made a second one (`concurrent_first_writes_all_succeed` failed now and then); a clock set back by more than the window still makes a new backup.
- **`scripts/install.sh`** installs every shipped theme under `shipped-themes/`: the theme library `lco` and each folder of `themes/` that has a `theme.toml` and a name that does not start with `_` (the Makefile's `SHIPPED_THEMES`): base and the four console looks. Before, it installed `lco` and base only, so an installed console listed no look. The manifest lists the new files, so `uninstall.sh` removes them, and an install over an older one adds them.

## Phase 6a: the memory of the test program and of a theme switch (2026-11-29; the record is docs/phase6a/record.md, "Memory of the test program")

- **`lco_themes::headless::Shown<T>`**: a component that is shown while the value lives and hidden when it is dropped (`Shown::new` shows it, `Shown::adopt` takes one that is shown already; `Deref` to the component, so a generic function such as `ElementHandle::find_by_...` takes `&*shown`). Slint's `show()` makes the window keep a strong reference to its component until `hide()`, and the component owns the window: shown and only dropped, it is never freed. The validator (`analyze`), the conformance driver, `MockRig.inst` and every rig of the tests (`api::testing::Shown`, `app::TestApp`, `World::show`) hold what they show through it. The app itself shows one window for the life of its process; its theme instances are embedded in that window and never shown, so it does not use `Shown`.
- **`ThemeManager::list_async`**: a newer call or the end of the manager also stops the worker of the older list (`ListWorker`, a flag the worker reads before each theme); before, it went through every theme for rows nobody reads.
- **`lco_themes::heap`**: `trim()` (glibc's `malloc_trim(0)`, a no-op elsewhere; `images::heap::trim` is this function now; since 2026-12-20 a program can replace it with `set_trim(f)`, and lutris-console purges jemalloc's arenas, `crates/lco-ui/src/alloc.rs`) and `trim_after(what)`, which logs the time at debug level (target `lco_themes::heap`). The workers of a switch and of a list call it after they compiled a theme in this process (`loader::compilations()` of their thread; a theme that was refused counts too), before they answer: the compile leaves about 60 MB of free blocks in the arena of its thread, and every switch runs on a new thread. It takes 2 to 4 ms; the UI thread waits for the answer behind the black scrim meanwhile.
- **Tests.** `api::testing::alone(name)` (lco-ui) and `common::alone(name)` (lco-themes) run a test that measures the whole process in a child process of its own. `api::memory_tests` (lco-ui) and `rigs_give_their_memory_back`, `a_worker_gives_the_memory_of_its_compile_back` in `engine3.rs` (lco-themes) build and drop a rig, a validator or a worker six times and compare the memory after cycle 6 with cycle 2; `every_window_of_a_test_is_hidden_again` reads every source file for a window that is shown and not held by `Shown`. The heap trim test (`images::tests::heap_trim_hands_free_pages_back`) runs alone too.

## Theme API 1.7: music, source emblems, DLSS, global launch options

- **`Music`** (`themes/lco/api.slint`): the desktop's music player and the music of the game in front. The console fills it in `hub_music.rs` from `lco-desktop/src/music.rs`; NXE fills it in `lco-nxe/src/live/music.rs`.
- **Forms**: the Properties page `dlss` and the form of the launch options that hold for every game (route `properties` with `host:launch-global`; the console builds it in `hub_launch.rs`). Guide: docs/themes/guide.md, section 3.5.
- **Source emblems** for any runner (`Game.source`, the emblem pictures of `lco-media`).

## Theme API 1.8: channels, profile, the avatar, past creations

- **Globals**: `Channels`, `Profile`, `Avatar` and `Creations`, the structs `ChannelItem`, `Channel` and `AvatarPreset`, and `Figure` in `@lco/figure.slint`. Guide: docs/themes/guide.md, section 3.6.
- **Crate `lco-avatar`**: the avatar's look, its choices, the cast and the bridge to the figure. The console fills the globals in `hub_figures.rs`; NXE in `lco-nxe/src/avatar_host.rs` and `live.rs`.
- **The gate** (`lco-themes/src/gate.rs`) lists `figure.slint` as a 1.8 file of `@lco`.

## Theme API 1.9: what the NXE theme's own copy had, the overlay, per-member gating

`vocab::API_MINOR` is 10 (see "Theme API 1.10" below). 1.5 was the number of the NXE theme's own copy of the library and was never published; what that copy had and the public file lacked is 1.9. The members are listed at the top of `themes/lco/api.slint` and described in docs/themes/guide.md, section 3.7; the reference is docs/themes/api-reference.md (generated).

- **Members**: `DropSlot`, `Tokens`, `Lco.design-height`, `design-width`, `px`, `overlay`, `has`, `asset-source`, `font`, `starting` and `returning`, the times, ready durations and curve names of `Motion`, `Params.color`, `num`, `flag` and `text`, the new `Nav` members (`focus-gen`, `root-index`, `step-root`, `leaving`, `leaving-params`, `page`, `leaving-page`, `open-page`), `Themes.slots` and `open-user-folder`, `Input.down` and `pad-battery`, the new `Channels` members, and the files `motion.slint`, `page.slint`, `shelf.slint`, `style.slint` and `text.slint` of `@lco`. Hosts: the console (`lco-api/src/fill.rs`), NXE (`lco-nxe/src/live.rs`), the overlay (`lco-overlay/src/globals.rs`) and the mock of `lco-theme` (`lco-themes/src/mock/`) all set the minor and the features.
- **Per-member gating** (`lco-themes/src/gate.rs`): the version of a member is the minor of the oldest golden snapshot (`themes/_golden-api*/members-1.N.txt`) that lists it; a theme that declares `api = "1.N"` and uses a newer member gets the warning `api-member-newer`. `LCO_BLESS_GOLDEN=1 cargo test -p lco-ui golden_members` writes a snapshot. There is no 1.5 snapshot.
- **Features**: `Lco.features` and `requires.features` may name `themes`, `extensions`, `forms`, `osk`, `audio`, `overlay`, `music`, `channels`, `avatar`, `saves`, `online` and `artwork`. `overlay` says that the host can run the in-game overlay process; `Lco.overlay` is true only inside it. NXE lists it only while the overlay is on, and the list can change while the app runs.
- **New diagnostics** (all warnings): `api-member-newer`, `overlay-file`, `tip-picture`, `slot-undeclared`, `slot-file`, `token-unknown`, `param-of-undeclared` (`lco-themes/src/diag.rs`). Added in 1.54: `entrance-picture`, an `[[entrance.picture]]` whose file is not in the theme's folder or is no picture. Added after 1.42: `overlay-guide`, a theme with a guide of its own (`guide/guide-view.slint`) that the overlay could not draw, because a file it needs or `[overlay] file` is missing.
- **Manifest**: the tables `[tokens]`, `[[slot]]`, `[motion]` (times, curves, `start_ms`, `toast_ms`, since 1.51 `arrive_ms`), `[entrance]` (since 1.54: what the screen shows while the console starts again with this theme, `lco-desktop/src/entrance.rs`), `[pictures]` (since 1.53, `front` since 1.56: the upright cover of the game in front, `lco-nxe/src/live/front_cover.rs`), `[input]` `repeat_delay_ms` and `repeat_ms`, `[hints]`, `[launch] page`, `[overlay] file`, and `[screens]` `pages` and `after_game`, and `[[tip]] picture`; the schema is `docs/themes/theme.schema.json`.
- **The overlay's GuideView** (API v4): docs/overlay-api.md and "The guide over a running game" in docs/themes/guide.md. The contract is checked by `crates/lco-overlay/tests/guide_contract.rs`.
- **Rules a host and a theme share** (written down, not new): action ids are opaque and `ActionItem.quit` marks the console's own exit; dialog buttons are ordered by the host and the theme reports only the index; `DialogSpec.id` is opaque; the Steam prompts (`steam-eula`, `steam-shaders`), `Session.cancel-launch` and `Session.stop` (a kill); `RunningInfo`, `SplashInfo` and `System` fields are optional for a host. Guide: docs/themes/guide.md, section 3.8.

## Theme API 1.10: NXE's private globals made public

`vocab::API_MINOR` is 17 (1.11 added `Forms.choose-id`/`toggle-id`, 1.12 the `Frames` global, 1.13 the `Modes` global: the graphics modes of a game, 1.14 the globals `PadTest` and `GuidePages`, the structs `FormFact` and `GuideRow`, `Forms.facts-title`/`facts`/`facts-foot`/`cursor-page`/`cursor-row`, `Field.rank` and `FormRow.glyph`; NXE fills `Saves` since 1.14; 1.15 `DialogSpec.subject-kind`; 1.16 is held for the browser API and adds nothing yet; 1.17 the globals `GamePage`, `Scenery`, `WideCovers`, `LogoEditor` and `Blanks`, the struct `WideCover`, `Field.verdict`/`live` and `Params.preview-key`/`preview-id`, and NXE now reads only public globals for them; see docs/themes/guide.md 3.14 to 3.18). 1.10 only adds. Vocabulary: the route `pictures` (vocab ROUTES 22) and the layer `logo` (vocab LAYERS 13, `nav::LAYERS` 12); neither is reachable in the console (not in REACHABLE_ROUTES, REACHABLE_LAYERS or MENUS), so MAX_LAYERS stays 8. Members: the globals `Intro`, `Intros` and `Pads` (the console leaves them at their defaults: `Intros.available` and `Pads.managed` are false and the lists empty), `Decks.find` and `Decks.revision` (the console answers 0 for an id it was never asked, one nothing came of, or one that fell out of the 24 it keeps), `Params.options-of` (and the wrapper `Params.options`) and `Params.preview` (a no-op in the console), `LogoPlaces.set-at` with the anchor fields `pin`, `ax`, `ay` of `LogoPlace`, `DialogSpec.subject-*` and `RunningInfo.tile-generated`. The golden theme is `themes/_golden-api110`; the member list is `themes/_golden-api110/members-1.10.txt`. The theme guide describes the vocabulary in section 3.12 and the members in 3.10 and 3.11.
