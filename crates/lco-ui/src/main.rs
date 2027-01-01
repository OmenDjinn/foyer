//! lutris-console: the app.
//!
//! Start-up order: the command-line entries of `cli_cats`, the argument check, the app lock, the updater's step
//! (`update.rs`: the installed program may be another one after it), the config, then the NXE host (`nxe.rs`, which picks
//! the backend, opens the window and shows NXE or the saved theme of the Theme API).
//!
//! Flags: `--windowed`, `--size WxH`, `--test-mode`, `--overlay`, `--undo-update`, `--version`, `--help`; and the command-line
//! entries of `cli_cats` (`cats`, `--check-helper`, `--identity-probe`, `--helper-path`), which run before the
//! config and the backend. `--fake`, `--safe-mode`, `--theme-dev`, `--snapshot`, `--script` and `--bench` are gone
//! (see [`removed_flag`]).

mod alloc;
mod cli_cats;
mod identity;
mod nxe;
mod parts;
mod paths;
mod signals;
mod ui_state;
mod uithread;
mod update;

use anyhow::Result;
use lco_core::config::Config;
use lco_core::paths::LutrisPaths;
use std::io::IsTerminal;

/// `LCO_TEST_MODE=1` and `--test-mode` runs: every desktop side effect
/// (power, window activation, Stop, writes to Lutris) is a fake or a fixture-only action.
fn test_mode(args: &[String]) -> bool {
    lco_desktop::fakes_required() || args.iter().any(|a| a == "--test-mode")
}

/// Lutris's folders for this run (4.9): only through the one resolver, so `LCO_LUTRIS_DATA_DIR`
/// is ignored outside test mode, and a test run without the variable and its marker never
/// resolves the user's real folder (it falls back to demo data).
fn lutris_paths(test: bool) -> anyhow::Result<LutrisPaths> {
    lco_core::policy::discover_paths(test).map_err(anyhow::Error::from)
}

/// The category writer of a run on Lutris data (spec 4.3, 4.9): the policy is resolved once, from
/// the arguments and the environment (`Real` for a normal start, `Fixture` for a test run under a
/// `.lco-fixture` marker, `Off` otherwise); backups and snapshots go where the policy says.
fn category_writer(paths: &LutrisPaths, test: bool) -> lco_core::categories::Writer {
    let args: Vec<String> = std::env::args().collect();
    let input = lco_core::policy::PolicyInput::from_env(&args, test, true);
    let policy = lco_core::policy::resolve(&input);
    tracing::info!("category writes: {policy:?}");
    lco_core::categories::Writer::new(paths.clone(), policy.backup_dir(), policy)
}

/// The helper's command and what it may write in this run.
fn props_cmd(
    test: bool,
    cfg: &Config,
) -> (
    lco_core::lutris_helper::HelperCmd,
    lco_core::policy::WritePolicy,
) {
    let args: Vec<String> = std::env::args().collect();
    let input = lco_core::policy::PolicyInput::from_env(&args, test, true);
    let policy = lco_core::policy::resolve(&input);
    tracing::info!("lutris option writes: {policy:?}");
    let mut cmd = helper_cmd(cfg, test);
    // a test's fake helper (`LCO_HELPER_CMD`), only on a fixture (spec 10.1)
    cmd.use_test_helper(&policy, &|k| std::env::var_os(k));
    (cmd, policy)
}

/// Lutris' options for the NXE host: the same helper, the same rules. A game the console has not scanned yet goes by a name
/// made of its Lutris id.
fn nxe_launch(paths: &LutrisPaths, test: bool, cfg: &Config) -> lco_nxe::LaunchSetup {
    let (cmd, policy) = props_cmd(test, cfg);
    let state = paths::app_lock_dir(
        test,
        lco_desktop::sandboxed(),
        &scratch_dir(),
        lco_ext::HostPaths::from_env,
    )
    .join("state.db");
    let state_db = Some(state.clone());
    let (scan_paths, clean_stale) = (paths.clone(), cfg.clean_stale_categories);
    lco_nxe::LaunchSetup {
        identity_scan: Some(std::sync::Arc::new(move |state| {
            lco_org::scan::scan_library(&scan_paths, clean_stale, state)
        })),
        cmd,
        policy,
        root: paths.data_dir.clone(),
        state_db,
        key_of: Box::new(move |id| {
            let known = lco_state::StateDb::open_no_migrate(&state, true)
                .and_then(|db| lco_state::identity::identities(&db.conn, "lutris"))
                .ok()
                .and_then(|l| {
                    l.into_iter()
                        .find(|i| {
                            i.source_id == id.to_string()
                                && i.state == lco_state::identity::IdState::Active
                        })
                        .map(|i| i.game_key)
                });
            known
                .filter(|k| lco_core::lutris_helper::is_game_key(k))
                .unwrap_or_else(|| format!("g1-{:016x}", fnv(id)))
        }),
    }
}
/// FNV-1a of a Lutris id: the same in every run.
fn fnv(id: i64) -> u64 {
    format!("lutris:{id}")
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        })
}

/// The helper command of Properties: the setting `lutris_python` (4.4) names the interpreter, the
/// system Python when it is empty.
fn helper_cmd(cfg: &Config, test: bool) -> lco_core::lutris_helper::HelperCmd {
    let python = Some(cfg.lutris_python.trim())
        .filter(|p| !p.is_empty())
        .map(std::path::PathBuf::from);
    installed_helper(python.as_deref(), test)
}

/// The one place the app builds the installed helper's command (spec 4.4, 4.9): Properties
/// ([`helper_cmd`]) and `--check-helper` (`cli_cats`) both come here. `test` is the run's test
/// mode, and a test build always counts as one: a test run outside a fixture gets a command that
/// starts no process, so no unit test starts the user's installed helper, whatever it passes
/// (`ui_test_run_helper_never_installed`).
pub(crate) fn installed_helper(
    python: Option<&std::path::Path>,
    test: bool,
) -> lco_core::lutris_helper::HelperCmd {
    lco_core::lutris_helper::HelperCmd::installed(python, test || cfg!(test))
}

/// Where the throw-away folders of demo and test worlds go: the session's runtime folder (`XDG_RUNTIME_DIR`,
/// private to the user and not the 16 GB /tmp RAM disk), else the system temp folder. Never the user's
/// cache or data folders.
fn scratch_base() -> std::path::PathBuf {
    scratch_base_from(std::env::var_os("XDG_RUNTIME_DIR"))
}

fn scratch_base_from(runtime: Option<std::ffi::OsString>) -> std::path::PathBuf {
    runtime
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_absolute() && p.is_dir())
        .unwrap_or_else(std::env::temp_dir)
}

/// Throw-away state of a test run (its app lock). Removed at exit by [`remove_scratch`] (r13-XT-6), and by
/// [`sweep_scratch`] at the next start after a crash or SIGKILL.
fn scratch_dir() -> std::path::PathBuf {
    scratch_base().join(format!("lco-test-state-{}", std::process::id()))
}

/// Remove this process's scratch folder.
fn remove_scratch() {
    let _ = std::fs::remove_dir_all(scratch_dir());
}

/// Delete `lco-test-state-<pid>` and `lco-demo-covers-<pid>` folders in `base` whose process is gone
/// (a run that was killed). A folder of a live process, or any other name, stays.
fn sweep_scratch_in(base: &std::path::Path, alive: &dyn Fn(i32) -> bool) {
    for e in std::fs::read_dir(base).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let pid = ["lco-test-state-", "lco-demo-covers-"]
            .iter()
            .find_map(|p| name.strip_prefix(p))
            .and_then(|n| n.parse::<i32>().ok());
        if let Some(pid) = pid
            && !alive(pid)
            && e.file_type().is_ok_and(|t| t.is_dir())
        {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

fn sweep_scratch() {
    sweep_scratch_in(&scratch_base(), &|pid| {
        // SAFETY: signal 0 only checks that the process exists
        unsafe { libc::kill(pid, 0) == 0 || *libc::__errno_location() != libc::ESRCH }
    });
}

/// What a second start says before it exits 0 (spec 4.6).
const ALREADY_RUNNING: &str = "Foyer is already running.";

/// What `--help` prints, and what follows the line of an argument the app does not know (review 1
/// of the build, p4-rv1-code-8).
const USAGE: &str = "\
usage: lutris-console [--windowed] [--size <W>x<H>] [--test-mode]
       lutris-console --version | --help | --undo-update
       lutris-console --helper-path | --check-helper [--python <python>]
       lutris-console --components [list | look | check | install NAME | update [NAME] | back NAME | remove NAME | reset | details]
       lutris-console cats restore <snapshot> [--category NAME] [--yes] [--state-db FILE]

  --windowed    a window instead of full screen
  --size        the window size with --windowed
  --test-mode   every desktop side effect is a fake (test runs)
  --undo-update put the version of before the last update back
  --components  the parts of Foyer that are updated on their own (docs/components.md)";

/// The flags that were taken out with the Hub (9c): each one ends the start with its own line and exit 2, so a
/// script that still passes one fails loudly instead of starting something else.
const REMOVED_FLAGS: [&str; 6] = [
    "--fake",
    "--safe-mode",
    "--theme-dev",
    "--snapshot",
    "--script",
    "--bench",
];

/// The first removed flag among the arguments, if any.
///
/// The `FLAG=value` form counts too (`--fake=1`), so the old flag cannot slip past by its spelling.
fn removed_flag(args: &[String]) -> Option<&'static str> {
    REMOVED_FLAGS.into_iter().find(|f| {
        args.iter()
            .any(|a| a == f || a.strip_prefix(f).is_some_and(|r| r.starts_with('=')))
    })
}

/// What the line for a removed flag says (stderr, exit 2).
fn removed_flag_line(flag: &str) -> String {
    format!("lutris-console: {flag} is no longer supported")
}

/// What the arguments of an app start ask for, once the entries that end at once (`--version`,
/// `cats`, `--check-helper`, `--identity-probe`, `--helper-path`) are handled.
#[derive(Debug, PartialEq)]
enum ArgCheck {
    /// start the app
    Run,
    /// `--help` or `-h`: print [`USAGE`], exit 0
    Help,
    /// `--undo-update`, alone: put the version of before back, no window
    Undo,
    /// an argument the app does not know, or a value missing: the line, [`USAGE`], exit 2
    Bad(String),
}

/// Check every argument before the app lock, the config and any window: a typo used to start the
/// full app on whatever session it found (p4-rv1-code-8).
fn check_args(args: &[String]) -> ArgCheck {
    let value = |i: usize| {
        args.get(i)
            .filter(|v| !v.is_empty() && !v.starts_with("--"))
    };
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        match a {
            "--help" | "-h" => return ArgCheck::Help,
            "--windowed" | "--test-mode" => i += 1,
            "--undo-update" if args.len() == 1 => return ArgCheck::Undo,
            "--undo-update" => return ArgCheck::Bad("--undo-update stands alone".into()),
            "--size" => {
                if value(i + 1).and_then(|v| parse_size(v)).is_none() {
                    return ArgCheck::Bad("--size needs <W>x<H>".into());
                }
                i += 2;
            }
            _ => return ArgCheck::Bad(format!("unknown argument: {a}")),
        }
    }
    ArgCheck::Run
}

pub(crate) fn parse_size(s: &str) -> Option<(u32, u32)> {
    let (w, h) = s.split_once('x')?;
    Some((w.parse().ok()?, h.parse().ok()?))
}

/// What `--version` prints.
fn version_line() -> String {
    format!("lutris-console {}", env!("CARGO_PKG_VERSION"))
}

/// The log filter when `RUST_LOG` is not set: warnings from everything, and the console's own
/// milestones at info (game launches and their scope, the output the window went to, pads, the
/// boot guard). The old default was ERROR only: the journal of the user's 51-minute run on
/// 2026-11-26 held two lines and none of the facts. Theme lines (`lco::theme`) and extension
/// lines (`lco_ext`) stay at warn, so a chatty theme or extension cannot flood the journal.
const DEFAULT_LOG: &str = "warn,lutris_console=info,lco_core=info,lco_services=info,lco_input=info,lco_themes=info,lco_desktop=info,lco_state=info,lco_rules=info,lco_nxe=info,lco_media=info,lco_avatar=info,lco_update=info,lco::theme=warn";

/// `RUST_LOG` when it is set and not empty, else [`DEFAULT_LOG`].
fn log_filter(rust_log: Option<&str>) -> tracing_subscriber::EnvFilter {
    let directives = rust_log
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .unwrap_or(DEFAULT_LOG);
    tracing_subscriber::EnvFilter::new(directives)
}

fn main() -> Result<()> {
    // a copy started from the kept program file after an install is named `exe`: before any thread
    lco_core::self_exe::restore_name();
    // before anything is started that would get the variable
    lco_base::installed::take_image();
    lco_desktop::entrance::take();
    // Brave starts this program as the browser helper's native host, with the extension's origin as
    // the only argument (a host manifest cannot add any): stdout is then the message pipe, so this
    // comes before the log, which writes there
    {
        let args: Vec<String> = std::env::args().skip(1).collect();
        if let Some(origin) = lco_core::browser::host_origin(&args) {
            std::process::exit(lco_core::browser::host_main(origin));
        }
    }
    // `--fpv <clip> --size WxH --fd N [--mute] [--loop]`: the clip player of the Share tab's picture in picture,
    // started by lco_core::preview (crates/lco-fpv; libmpv is opened there, nowhere else). Before the log: stdout is
    // the event pipe to the host, and the log writes there
    if std::env::args().nth(1).is_some_and(|a| a == "--fpv") {
        let args: Vec<String> = std::env::args().skip(2).collect();
        std::process::exit(lco_fpv::main(&args));
    }
    // `--entrance`: covers the screen while the console starts again with another look, started by lco_desktop::entrance. Its
    // word goes to stdout, so the log goes to stderr
    if std::env::args_os()
        .nth(1)
        .is_some_and(|a| a == lco_desktop::entrance::ARG)
    {
        tracing_subscriber::fmt()
            .with_env_filter(log_filter(std::env::var("RUST_LOG").ok().as_deref()))
            .with_writer(std::io::stderr)
            .with_ansi(std::io::stderr().is_terminal())
            .init();
        std::process::exit(lco_desktop::entrance::main());
    }
    // `--trim-clip ...`: saves a part of a clip in a process of its own, started by lco_core::trim. Its answer goes to
    // stdout, so the log goes to stderr
    if std::env::args_os()
        .nth(1)
        .is_some_and(|a| a == lco_core::trim::ARG)
    {
        tracing_subscriber::fmt()
            .with_env_filter(log_filter(std::env::var("RUST_LOG").ok().as_deref()))
            .with_writer(std::io::stderr)
            .with_ansi(std::io::stderr().is_terminal())
            .init();
        let args: Vec<_> = std::env::args_os().skip(2).collect();
        std::process::exit(lco_core::trim::main(&args, |text| {
            if let Err(e) = lco_desktop::notify::say(&lco_core::ui_words::tr("Captures"), text) {
                tracing::warn!("nobody was told \"{text}\": {e}");
            }
        }));
    }
    // theme compiles must not depend on how the app was started (cargo sets this variable)
    lco_themes::loader::pin_experimental_features();
    tracing_subscriber::fmt()
        .with_env_filter(log_filter(std::env::var("RUST_LOG").ok().as_deref()))
        // colours only for somebody who looks: in the system's log they are clutter
        .with_ansi(std::io::stdout().is_terminal())
        .init();
    // the trims purge jemalloc's arenas (before any thread trims)
    alloc::install();

    let args: Vec<String> = std::env::args().skip(1).collect();
    // a flag that was taken out ends the start here, before anything else is read (also before `--version`, `--help` and
    // `--overlay`, so a script that still passes one fails whatever else it says)
    if let Some(flag) = removed_flag(&args) {
        eprintln!("{}", removed_flag_line(flag));
        std::process::exit(2);
    }
    if args.iter().any(|a| a == "--version") {
        println!("{}", version_line());
        return Ok(());
    }
    // `--overlay [--output NAME] [--game UUID] [--style PATH] [--lib PATH]`: the in-game menu, its own process
    // started by the console on the overlay button (crates/lco-overlay, docs/overlay-api.md)
    if args.first().is_some_and(|a| a == "--overlay") {
        std::process::exit(lco_overlay::main(&args[1..]));
    }
    // The lutris row's command-line entries (`cats`, `--check-helper`, `--identity-probe`,
    // `--helper-path`): before the config, the backend and the app id, no Slint (spec 12.1).
    if let Some(code) = cli_cats::dispatch(&args) {
        std::process::exit(code);
    }
    // an argument the app does not know ends the start here, before the scratch sweep, the app
    // lock, the config and any window (review 1 of the build, p4-rv1-code-8)
    let undo = match check_args(&args) {
        ArgCheck::Run => false,
        ArgCheck::Undo => true,
        ArgCheck::Help => {
            println!("{USAGE}");
            return Ok(());
        }
        ArgCheck::Bad(why) => {
            eprintln!("lutris-console: {why}\n{USAGE}");
            std::process::exit(2);
        }
    };
    // the process before this one asked for the safe screen (NXE could not start, or the safe-mode chord was held), and
    // possibly a theme for this one start only (`LCO_THEME`): both are taken out of the environment here
    let safe_note = nxe::take_safe_note();
    let theme_override = nxe::take_theme_override();
    // the updater's step of the process before this one started it: nothing more is exchanged now
    let updated = update::take_mark();
    // here and not at `alloc::install`: the log goes to stdout, which `--version` and the command-line entries use
    tracing::info!("allocator: {}", alloc::describe());
    sweep_scratch();
    let windowed = args.iter().any(|a| a == "--windowed");
    let test = test_mode(&args);
    // 4.6: one console per data folder. The lock is taken before the library, the identity scan and any write, and kept
    // for the life of the process (the kernel drops it on a crash). A test run takes it in its own data folder (the
    // sandbox's, or a scratch folder).
    let lock_dir = paths::app_lock_dir(
        test,
        lco_desktop::sandboxed(),
        &scratch_dir(),
        lco_ext::HostPaths::from_env,
    );
    // (the lock file says it from now on)
    let had_foyer = lco_parts::store::had_foyer(&lock_dir);
    let app_lock = {
        let dir = lock_dir;
        match lco_state::applock::AppLock::take(&dir) {
            Ok(Some(lock)) => {
                tracing::info!("app lock taken: {}", lock.path().display());
                Some(lock)
            }
            Ok(None) => {
                println!("{ALREADY_RUNNING}");
                tracing::info!("{ALREADY_RUNNING} ({})", dir.display());
                if undo {
                    std::process::exit(1);
                }
                return Ok(());
            }
            Err(e) => {
                // no lock, no owner: state.db is used only if it needs no migration (4.6)
                tracing::warn!("cannot take the app lock in {}: {e}", dir.display());
                None
            }
        }
    };
    // only the lock holder migrates, recovers or creates state.db (4.6, spec 12.1)
    lco_state::applock::enforce(true);
    if undo {
        std::process::exit(update::undo(app_lock.is_some() && !test));
    }
    // the one place where installed files change: before anything of them or of the user's is read
    if app_lock.is_some() && !test {
        update::step(updated, safe_note.is_some(), theme_override.as_deref());
        update::renew_steam_env();
        parts::settle(had_foyer);
        parts::lutris(had_foyer);
        match Config::first_start(&Config::default_path(), had_foyer) {
            Ok(false) => {}
            Ok(true) => tracing::info!("the first start: games are looked up online"),
            Err(e) => tracing::warn!("the first settings file is not written: {e}"),
        }
        nxe::first_look(had_foyer);
    }
    // read only: nothing here rewrites a broken config.toml
    let cfg = Config::load_read_only(&Config::default_path()).config;

    // the window lives on this thread: blocking work asserts it is not here (spec 9)
    uithread::mark_ui();
    let config_path = Config::default_path();
    let Some(dir) = config_path.parent() else {
        anyhow::bail!(
            "there is no folder for the config: {}",
            config_path.display()
        );
    };
    // a test run (`--test-mode`, or the fakes `LCO_TEST_MODE` asks for) is a trial: NXE writes nothing of the user's and
    // launches nothing real
    let trial = test;
    let paths = lutris_paths(trial)
        .inspect_err(|e| tracing::warn!("nothing of Lutris' can be changed: {e}"))
        .ok();
    let writer = paths.as_ref().map(|p| category_writer(p, trial));
    let launch = paths
        .as_ref()
        .map(|p| std::sync::Arc::new(nxe_launch(p, trial, &cfg)));
    if let Some(note) = safe_note.as_ref() {
        nxe::safe_screen(note, windowed, &cfg.output, dir);
        return Ok(());
    }
    let start = nxe::Start {
        config_dir: dir,
        output: &cfg.output,
        windowed,
        trial,
        writer,
        launch,
        theme_override: theme_override.as_deref(),
    };
    let attempted = nxe::attempted(&start);
    match nxe::show(&start) {
        nxe::Shown::Closed => {
            remove_scratch();
            Ok(())
        }
        // no other theme takes over. The safe screen opens in a fresh process (the backend and the app id can be chosen
        // once in a process); when that cannot start, it opens here
        nxe::Shown::Failed(why) | nxe::Shown::Safe(why) => {
            tracing::error!(
                "cannot start again: {}",
                nxe::safe_restart(&why, attempted.as_deref())
            );
            let note = nxe::SafeNote { why, attempted };
            nxe::safe_screen(&note, windowed, &cfg.output, dir);
            Ok(())
        }
    }
}

/// A signal has told the program to end: it does not start again then, whatever was chosen.
pub(crate) fn told_to_quit() -> bool {
    TOLD_TO_QUIT.load(std::sync::atomic::Ordering::Relaxed)
}
static TOLD_TO_QUIT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// SIGTERM and SIGHUP (logout, shutdown, `kill`) quit like the Exit entry, so the clean-exit
/// path runs and the boot record is not left counted (r6-ST-2). Installed once; the fatal screen
/// installs it too, so a `kill` ends it as well (r22-AW-8).
pub(crate) fn install_quit_signals() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        if let Err(e) = signals::install(signals::GRACE, |sig| {
            tracing::info!("signal {sig}: quitting");
            TOLD_TO_QUIT.store(true, std::sync::atomic::Ordering::Relaxed);
            let _ = slint::invoke_from_event_loop(|| {
                let _ = slint::quit_event_loop();
            });
        }) {
            tracing::warn!("no signal handling: {e}");
        }
    });
}

#[cfg(test)]
#[path = "main_tests.rs"]
mod tests;
