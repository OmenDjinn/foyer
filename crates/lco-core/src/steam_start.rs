//! Starting Steam clean before the console starts a Steam game. SPDX-License-Identifier: GPL-3.0-only
//!
//! The console starts every game through Lutris, and Lutris starts a Steam game with
//! `steam steam://rungameid/N` and the game's variables. When Steam runs, that only hands the link
//! over. When Steam is closed, that `steam` becomes Steam itself: Steam, its web helper and every game
//! it starts afterwards keep that one game's variables, and Steam sits in that game's scope unit. So
//! when Steam is closed the console starts it itself first, the way a click on its menu entry does,
//! waits for it, and only then calls Lutris.
//!
//! That start can also be a lean one: Steam gets [`crate::steam_env::LEAN`], which the launch wrapper takes off
//! again before a game ([`lean_possible`]).
//!
//! The wait ends at the lutris-console Steam plugin's first heartbeat. Without the plugin it ends soon
//! after Steam's login log says it is signed in ([`crate::steam_login`]), and while Steam waits for
//! the user to sign in it lasts up to [`SIGN_IN_LIMIT`]. A log that says nothing leaves
//! [`READY_LIMIT`].

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::Duration;

use crate::launch::{Scope, clean_env, is_executable, search_path};
use crate::steam_env::{BIN_NAME, FIXED_LEAKS, LEAN};
use crate::steam_login::{LogFiles, LogMark, Login, log_files};
use crate::{Error, Result};

/// How long a launch waits for Steam after the console started it, when Steam's log says nothing.
pub const READY_LIMIT: Duration = Duration::from_secs(60);

/// How long it waits, counted from the start too, while Steam asks the user to sign in.
pub const SIGN_IN_LIMIT: Duration = Duration::from_secs(600);

/// Signed in, with the plugin expected: how much longer its heartbeat is waited for.
pub const PLUGIN_AFTER_SIGN_IN: Duration = Duration::from_secs(10);

/// Signed in, without the plugin: a short settle before the game goes to Lutris.
pub const SETTLE: Duration = Duration::from_secs(1);

/// Steam asks for a sign-in this long before the console says so: its window needs a moment.
pub const SIGN_IN_SHOW_AFTER: Duration = Duration::from_secs(2);

/// The plugin's folder name and its name in Millennium's list (`scripts/install-steam-plugin.sh`).
const PLUGIN: &str = "lutris-console";

/// This file is in the console's state folder while the plugin, though turned on, stayed silent the last time
/// the console started Steam: Millennium itself is gone, or an update of Steam broke it.
const SILENT_MARK: &str = "steam-plugin-silent";

/// Where the plugin looks for the launch wrapper after `~/.local/bin` (`system_bins` in its `main.lua`).
const SYSTEM_BINS: [&str; 2] = ["/usr/local/bin", "/usr/bin"];

/// How often the wait looks.
pub const POLL: Duration = Duration::from_millis(500);

/// After this long without any Steam process the start has failed (the `steam` script lives as long
/// as Steam does, from the first moment).
pub const GONE_AFTER: Duration = Duration::from_secs(10);

/// When the Steam the console started has ended and no Steam runs, the start has failed, and the wait
/// need not last the whole [`GONE_AFTER`]. It still looks for this long first, counted from its own
/// beginning (a start that fails does so at once; this gives the process list a moment to settle).
pub const ENDED_GRACE: Duration = Duration::from_secs(2);

/// The process name of Steam's client, and of `/usr/bin/steam` (a `#!/bin/sh` script, so its name is the
/// script's).
const STEAM_COMM: &str = "steam";

/// The names a script's process has when its first line is `#!/usr/bin/env bash` (or `sh`): the
/// interpreter's, not the script's. Steam's own scripts (`steam`, `steam.sh`, `bin_steam.sh`) are
/// those while Steam starts or updates itself, before its first window.
const SCRIPT_COMMS: [&str; 3] = ["bash", "sh", "dash"];

/// The script names that make an interpreter process a Steam start (the base name of its `argv[1]`).
const STEAM_SCRIPTS: [&str; 3] = ["steam", "steam.sh", "bin_steam.sh"];

/// The pid of the Steam [`start_clean`] started, while it lives (0: none). Every `steam` script execs in
/// place, so this pid is Steam for as long as Steam runs, whatever it is called meanwhile.
static STARTED: AtomicU32 = AtomicU32::new(0);

/// When (unix ms) the Steam in [`STARTED`] was started. Stored before the pid.
static STARTED_AT: AtomicU64 = AtomicU64::new(0);

/// Where Steam's login log ended before the Steam in [`STARTED`] was spawned. Stored before the pid.
static STARTED_LOG: Mutex<Option<LogMark>> = Mutex::new(None);

/// When (unix ms) a wait first saw the Steam in [`STARTED`] signed in (0: not yet).
static SIGNED_IN_AT: AtomicU64 = AtomicU64::new(0);

/// The pid of the latest Steam [`start_clean`] started that has ended (0: none yet). The reaper sets it
/// before it clears [`STARTED`]. `STARTED` being 0 does not say it: it is 0 before any start too.
static ENDED: AtomicU32 = AtomicU32::new(0);

/// A Steam the console started: its process id and when (unix ms, read before the start).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Started {
    /// The process id of the child.
    pub pid: u32,
    /// When it was started (unix ms).
    pub at_ms: u64,
    /// Where Steam's login log ended just before the start.
    pub log: LogMark,
}

/// The Steam [`start_clean`] started, while that child lives (`None`: none, or it has ended).
pub fn starting() -> Option<Started> {
    let pid = STARTED.load(Ordering::Acquire);
    (pid != 0).then(|| Started {
        pid,
        at_ms: STARTED_AT.load(Ordering::Acquire),
        log: STARTED_LOG
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .unwrap_or_default(),
    })
}

/// Whether a launch should wait for the console's own Steam: it is up as a process, its plugin has
/// not answered yet (no heartbeat at or after the start) and the start is young enough for what its
/// login log says: [`SIGN_IN_LIMIT`] while it asks for a sign-in, [`READY_LIMIT`] while the log says
/// nothing or a signed in Steam still owes the `expected` plugin's heartbeat. A signed in Steam
/// without the plugin is ready. The heartbeat also has [`PLUGIN_AFTER_SIGN_IN`] after `signed_in_ms`
/// (when a wait first saw it signed in), as in [`wait_ready`], however late the user signed in.
/// After that it no longer counts, so no later launch waits for ever.
/// A clock that went back (now is before the start) is not trusted either: the start no longer counts.
pub fn still_starting(
    started: Option<Started>,
    heartbeat_ms: Option<u64>,
    login: Login,
    expected: bool,
    signed_in_ms: Option<u64>,
    now_ms: u64,
) -> Option<Started> {
    let s = started?;
    let answered = heartbeat_ms.is_some_and(|at| at >= s.at_ms);
    let limit = match login {
        Login::NeedsSignIn => SIGN_IN_LIMIT,
        Login::SignedIn if !expected => return None,
        Login::Nothing | Login::SignedIn => READY_LIMIT,
    };
    let within = |from: u64, limit: Duration| {
        now_ms
            .checked_sub(from)
            .is_some_and(|age| age < limit.as_millis() as u64)
    };
    let young = within(s.at_ms, limit)
        || (login == Login::SignedIn
            && signed_in_ms.is_some_and(|at| within(at, PLUGIN_AFTER_SIGN_IN)));
    (!answered && young).then_some(s)
}

/// [`still_starting`] for real: the console's own start, the plugin's `state.json` in `bridge_dir`,
/// Steam's login log and Millennium's settings.
pub fn still_starting_real(bridge_dir: &Path) -> Option<Started> {
    let s = starting()?;
    still_starting(
        Some(s),
        crate::steam_bridge::read_state(bridge_dir).map(|s| s.at),
        s.log.read(&own_log_files()),
        plugin_expected(),
        signed_in_at(),
        crate::steam_bridge::now_ms(),
    )
}

fn signed_in_at() -> Option<u64> {
    Some(SIGNED_IN_AT.load(Ordering::Acquire)).filter(|at| *at != 0)
}

/// A wait saw the Steam `pid` signed in: the first time counts. A wait for an earlier start says
/// nothing about a later one.
fn note_signed_in(pid: u32, now_ms: u64) {
    if STARTED.load(Ordering::Acquire) == pid {
        let _ = SIGNED_IN_AT.compare_exchange(0, now_ms, Ordering::AcqRel, Ordering::Acquire);
    }
}

fn own_log_files() -> LogFiles {
    log_files(std::env::var_os("XDG_DATA_HOME"), std::env::var_os("HOME"))
}

/// Whether the plugin is installed and turned on in Millennium, so its heartbeat is to be expected.
/// Anything that cannot be read says no.
pub fn plugin_expected() -> bool {
    plugin_expected_in(
        std::env::var_os("XDG_DATA_HOME"),
        std::env::var_os("XDG_CONFIG_HOME"),
        std::env::var_os("HOME"),
    )
}

/// [`plugin_expected`] from its inputs: the places `scripts/install-steam-plugin.sh` uses.
fn plugin_expected_in(
    xdg_data: Option<OsString>,
    xdg_config: Option<OsString>,
    home: Option<OsString>,
) -> bool {
    let dir = |xdg: Option<OsString>, under: &str| {
        xdg.filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| home.as_ref().map(|h| Path::new(h).join(under)))
    };
    let (Some(data), Some(config)) = (dir(xdg_data, ".local/share"), dir(xdg_config, ".config"))
    else {
        return false;
    };
    let installed = data
        .join("millennium/plugins")
        .join(PLUGIN)
        .join("plugin.json")
        .is_file();
    installed
        && std::fs::read(config.join("millennium/config.json"))
            .ok()
            .and_then(|t| serde_json::from_slice::<serde_json::Value>(&t).ok())
            .is_some_and(|v| {
                v["plugins"]["enabledPlugins"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|n| n == PLUGIN))
            })
}

/// Whether a Steam that starts lean keeps [`LEAN`] to itself: the plugin is on, it answered the last time the
/// console started Steam (kept in `state_dir`, the console's state folder), and the launch wrapper it puts in front
/// of a game takes the setting off. Else every game would get it, so Steam then starts as ever.
pub fn lean_possible(state_dir: Option<&Path>) -> bool {
    lean_possible_in(
        plugin_expected(),
        state_dir,
        std::env::var_os("HOME"),
        &SYSTEM_BINS,
    )
}

/// [`lean_possible`] from its inputs.
fn lean_possible_in(
    plugin_on: bool,
    state_dir: Option<&Path>,
    home: Option<OsString>,
    system: &[impl AsRef<Path>],
) -> bool {
    plugin_on
        && !state_dir.is_some_and(|d| d.join(SILENT_MARK).exists())
        && wrapper_knows_lean(home, system)
}

/// Whether the launch wrapper takes [`LEAN`] off. The plugin uses the first one there is (`wrapper_path` in its
/// `main.lua`): the user's own install, else one of the `system` folders. One older than the setting would leave it
/// on every game; it does not hold the value that a newer one compares with.
fn wrapper_knows_lean(home: Option<OsString>, system: &[impl AsRef<Path>]) -> bool {
    home.map(|h| Path::new(&h).join(".local/bin"))
        .into_iter()
        .chain(system.iter().map(|d| d.as_ref().to_path_buf()))
        .map(|d| d.join(BIN_NAME))
        .find(|p| is_executable(p))
        .and_then(|p| std::fs::read(p).ok())
        .zip(regex::bytes::Regex::new(&regex::escape(LEAN.1)).ok())
        .is_some_and(|(program, value)| value.is_match(&program))
}

/// Keeps in `state_dir` whether the plugin, which was to come, answered this start of Steam.
fn remember_answer(state_dir: &Path, ready: Ready) {
    let mark = state_dir.join(SILENT_MARK);
    let kept = match ready {
        Ready::Plugin => match std::fs::remove_file(&mark) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            r => r,
        },
        Ready::SteamOnly => {
            std::fs::create_dir_all(state_dir).and_then(|()| std::fs::write(&mark, ""))
        }
        Ready::NoSteam => Ok(()),
    };
    if let Err(e) = kept {
        tracing::warn!("steam: {}: {e}", mark.display());
    }
}

/// Whether a Steam client of this user runs or starts: the one [`start_clean`] started, or a process of
/// this user that [`steam_running_in`] counts.
pub fn steam_running() -> bool {
    STARTED.load(Ordering::Acquire) != 0
        || steam_running_in(Path::new("/proc"), nix::unistd::getuid().as_raw())
}

/// [`steam_running`] over any `/proc` (tests): a live (no zombie) process of the real uid `uid` whose
/// `comm` is `steam`, or whose `comm` is an interpreter ([`SCRIPT_COMMS`]) and whose `argv[1]` has the
/// base name `steam`, `steam.sh` or `bin_steam.sh` (Steam's scripts while it starts or updates).
pub fn steam_running_in(proc_dir: &Path, uid: u32) -> bool {
    let Ok(dir) = std::fs::read_dir(proc_dir) else {
        return false;
    };
    dir.flatten().any(|e| {
        let name = e.file_name();
        if !name
            .to_str()
            .is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit()))
        {
            return false;
        }
        let p = e.path();
        let comm = std::fs::read_to_string(p.join("comm")).unwrap_or_default();
        let comm = comm.trim_end_matches('\n');
        if comm != STEAM_COMM && !(SCRIPT_COMMS.contains(&comm) && runs_steam_script(&p)) {
            return false;
        }
        let status = std::fs::read_to_string(p.join("status")).unwrap_or_default();
        let real_uid = status
            .lines()
            .find_map(|l| l.strip_prefix("Uid:"))
            .and_then(|r| r.split_whitespace().next())
            .and_then(|u| u.parse::<u32>().ok());
        let zombie = status
            .lines()
            .find_map(|l| l.strip_prefix("State:"))
            .is_some_and(|s| s.trim_start().starts_with('Z'));
        real_uid == Some(uid) && !zombie
    })
}

/// Whether `argv[1]` in the process folder's `cmdline` (NUL separated) is one of Steam's scripts.
fn runs_steam_script(proc_pid_dir: &Path) -> bool {
    let Ok(raw) = std::fs::read(proc_pid_dir.join("cmdline")) else {
        return false;
    };
    raw.split(|b| *b == 0)
        .nth(1)
        .and_then(|a| std::str::from_utf8(a).ok())
        .and_then(|a| Path::new(a).file_name())
        .and_then(OsStr::to_str)
        .is_some_and(|n| STEAM_SCRIPTS.contains(&n))
}

/// The scope unit Steam gets: `app-lutrisconsole-steam-<RANDOM>.scope` (the
/// `app-<launcher>-<ApplicationID>-<RANDOM>.scope` form, Steam's desktop id being `steam`).
pub fn scope_unit(pid: u32, nanos: u128) -> String {
    format!("app-lutrisconsole-steam-{pid}x{nanos:x}.scope")
}

/// The program and arguments that start `steam` (never with `-silent`: a silent start has left
/// Steam windowless and logged off).
pub fn command_line(scope: &Scope, steam: &Path, unit: &str) -> (PathBuf, Vec<std::ffi::OsString>) {
    match scope {
        Scope::Plain => (steam.to_path_buf(), Vec::new()),
        Scope::SystemdRun(run) => (
            run.clone(),
            vec![
                "--user".into(),
                "--scope".into(),
                "--quiet".into(),
                "--collect".into(),
                format!("--unit={unit}").into(),
                "--description=Steam (started by Foyer)".into(),
                "--".into(),
                steam.as_os_str().to_os_string(),
            ],
        ),
    }
}

/// The environment Steam starts with: the console's, cleaned as for a game launch
/// ([`clean_env`]: no console settings and no launch mark), and without what Lutris puts on a game's
/// launch ([`FIXED_LEAKS`]), in case the console itself was started with them. `lean` adds [`LEAN`],
/// unless the session has a value of its own for it.
pub fn steam_env(
    vars: impl IntoIterator<Item = (OsString, OsString)>,
    lean: bool,
) -> Vec<(OsString, OsString)> {
    let mut env: Vec<_> = clean_env(vars)
        .into_iter()
        .filter(|(k, _)| !k.to_str().is_some_and(|k| FIXED_LEAKS.contains(&k)))
        .collect();
    if lean && !env.iter().any(|(k, _)| k == LEAN.0) {
        env.push((LEAN.0.into(), LEAN.1.into()));
    }
    env
}

/// Starts Steam detached (`setsid`, null stdin/stdout/stderr) with [`steam_env`], in a scope unit of
/// its own when `scope` has a user manager. `lean` (the setting) counts only when [`lean_possible`]
/// (`state_dir`: the console's state folder). Returns the child's pid and start time; a reaper thread
/// waits for it.
pub fn start_clean(scope: &Scope, lean: bool, state_dir: Option<&Path>) -> Result<Started> {
    start_clean_in(
        scope,
        &std::env::var_os("PATH").unwrap_or_default(),
        std::env::vars_os().collect(),
        lean && lean_possible(state_dir),
    )
}

/// [`start_clean`] with the `PATH` to search for `steam` and the environment to clean given (tests).
fn start_clean_in(
    scope: &Scope,
    path: &OsStr,
    vars: Vec<(OsString, OsString)>,
    lean: bool,
) -> Result<Started> {
    use std::os::unix::process::CommandExt;
    let steam = search_path("steam", path)
        .ok_or_else(|| Error::Launch("steam was not found on PATH".into()))?;
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let unit = scope_unit(std::process::id(), nanos);
    let (program, args) = command_line(scope, &steam, &unit);
    let vars_of = vars.clone();
    let mut cmd = Command::new(&program);
    cmd.args(&args)
        .env_clear()
        .envs(steam_env(vars, lean))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // SAFETY: only async-signal-safe setsid(2) runs between fork and exec.
    unsafe {
        cmd.pre_exec(|| {
            nix::unistd::setsid()
                .map(|_| ())
                .map_err(std::io::Error::from)
        });
    }
    let var = |k: &str| vars_of.iter().find(|v| v.0 == k).map(|v| v.1.clone());
    let log = LogMark::take(&log_files(var("XDG_DATA_HOME"), var("HOME")));
    // read before the start: a heartbeat the plugin writes right after must not look older than it
    let at_ms = crate::steam_bridge::now_ms();
    let mut child = cmd
        .spawn()
        .map_err(|e| Error::Launch(format!("cannot start {}: {e}", program.display())))?;
    let pid = child.id();
    tracing::info!(pid, unit, lean, "steam started clean for a Steam game");
    // the time first: whoever sees the pid sees its time
    STARTED_AT.store(at_ms, Ordering::Release);
    SIGNED_IN_AT.store(0, Ordering::Release);
    *STARTED_LOG.lock().unwrap_or_else(|e| e.into_inner()) = Some(log);
    STARTED.store(pid, Ordering::Release);
    let reaper = std::thread::Builder::new()
        .name("lco-steam-reaper".into())
        .spawn(move || {
            let st = child.wait();
            // "ended" is told before the slot is cleared, so a waiter that sees the slot empty can
            // tell an ended child from no child
            ENDED.store(pid, Ordering::Release);
            // a later start may have taken the slot: only this one's pid is cleared
            let _ = STARTED.compare_exchange(pid, 0, Ordering::AcqRel, Ordering::Acquire);
            tracing::info!(?st, pid, "the steam the console started has ended");
        });
    if reaper.is_err() {
        // nothing would ever clear it: the /proc look alone says whether Steam runs
        let _ = STARTED.compare_exchange(pid, 0, Ordering::AcqRel, Ordering::Acquire);
    }
    Ok(Started { pid, at_ms, log })
}

/// How a wait for Steam ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ready {
    /// The plugin wrote a heartbeat after Steam was started: Steam is up and the plugin is loaded.
    Plugin,
    /// No heartbeat (signed in without the plugin, or a limit passed), but Steam runs: the game is
    /// started anyway (nothing can leak any more; this launch may miss the plugin's work).
    SteamOnly,
    /// Steam does not run: Lutris must not be called (it would start Steam with the game's variables).
    NoSteam,
}

/// The limits of one wait, all in [`POLL`]s from its first look.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// the most looks while the log says nothing
    pub ready: u32,
    /// the most looks while Steam asks for a sign-in
    pub sign_in: u32,
    /// how many looks more once it is signed in
    pub signed_in: u32,
    /// how many looks of asking before the console is told
    pub show_after: u32,
    /// from this look on, no Steam process means the start failed
    pub gone: u32,
    /// the same, sooner, when the started child has ended
    pub ended: u32,
}

/// What a wait looks at (closures, for tests).
pub struct Looks<'a> {
    /// the plugin's latest heartbeat (unix ms)
    pub heartbeat_ms: &'a dyn Fn() -> Option<u64>,
    /// whether Steam runs
    pub running: &'a dyn Fn() -> bool,
    /// whether the Steam the console started has ended
    pub ended: &'a dyn Fn() -> bool,
    /// what the login log says since the start
    pub login: &'a dyn Fn() -> Login,
    /// told when Steam asks for a sign-in (`true`), and when that is over (`false`)
    pub signing_in: &'a dyn Fn(bool),
    /// one [`POLL`]
    pub sleep: &'a dyn Fn(),
}

/// Waits for Steam, up to the limit that fits what the log says last. With no Steam process it gives
/// up: from the look [`Limits::ended`] on when the started child has ended (it will not come back),
/// else from the look [`Limits::gone`] on (a child that lives may only be invisible for a moment).
pub fn wait_ready(started_ms: u64, limits: Limits, looks: &Looks) -> Ready {
    let fresh = || (looks.heartbeat_ms)().is_some_and(|at| at >= started_ms);
    let mut login = Login::Nothing;
    let (mut signed_at, mut asked, mut told) = (None, 0, false);
    let mut i = 0;
    let ready = loop {
        if fresh() {
            break Ready::Plugin;
        }
        // a log that is gone for a moment does not take back what it said
        match (looks.login)() {
            Login::Nothing => {}
            l => login = l,
        }
        asked = if login == Login::NeedsSignIn {
            asked + 1
        } else {
            0
        };
        if login != Login::SignedIn {
            signed_at = None;
        }
        let end = match login {
            Login::Nothing => limits.ready,
            Login::NeedsSignIn => limits.sign_in,
            Login::SignedIn => u32::saturating_add(*signed_at.get_or_insert(i), limits.signed_in),
        };
        if i >= end {
            break if (looks.running)() {
                Ready::SteamOnly
            } else {
                Ready::NoSteam
            };
        }
        if !(looks.running)() && (i >= limits.gone || (i >= limits.ended && (looks.ended)())) {
            break Ready::NoSteam;
        }
        let show = asked > limits.show_after;
        if show != told && (show || login != Login::NeedsSignIn) {
            told = show;
            (looks.signing_in)(show);
        }
        (looks.sleep)();
        i += 1;
    };
    if told {
        (looks.signing_in)(false);
    }
    ready
}

/// How many [`POLL`]s fit in `d` (at least one).
fn polls_in(d: Duration) -> u32 {
    (d.as_millis() / POLL.as_millis()).max(1) as u32
}

/// What is left of `limit` at `now_ms` for a Steam started at `started.at_ms`: a wait that begins
/// late (a second Play while the same Steam still starts) ends when the first one would have. A clock
/// that went back gives the whole limit.
fn time_left(started: Started, now_ms: u64, limit: Duration) -> Duration {
    limit.saturating_sub(Duration::from_millis(now_ms.saturating_sub(started.at_ms)))
}

/// [`wait_ready`] for real: the plugin's `state.json` in `bridge_dir`, a heartbeat counts when it is
/// not older than `started.at_ms`, what is left of [`READY_LIMIT`] and [`SIGN_IN_LIMIT`]
/// ([`time_left`]), Steam's login log after `started.log`; the child "has ended" when the reaper saw
/// `started.pid` end. Whether the plugin answered is kept in `state_dir` for the next lean start. Blocks: call it
/// off the UI thread.
pub fn wait_ready_real(
    bridge_dir: &Path,
    state_dir: Option<&Path>,
    started: Started,
    signing_in: &dyn Fn(bool),
) -> Ready {
    let now = crate::steam_bridge::now_ms();
    let files = own_log_files();
    let plugin = plugin_expected();
    let after = if plugin { PLUGIN_AFTER_SIGN_IN } else { SETTLE };
    let ready = wait_ready(
        started.at_ms,
        Limits {
            ready: polls_in(time_left(started, now, READY_LIMIT)),
            sign_in: polls_in(time_left(started, now, SIGN_IN_LIMIT)),
            signed_in: polls_in(after),
            show_after: polls_in(SIGN_IN_SHOW_AFTER),
            gone: polls_in(GONE_AFTER),
            ended: polls_in(ENDED_GRACE),
        },
        &Looks {
            heartbeat_ms: &|| crate::steam_bridge::read_state(bridge_dir).map(|s| s.at),
            running: &steam_running,
            ended: &|| ENDED.load(Ordering::Acquire) == started.pid,
            login: &|| {
                let l = started.log.read(&files);
                if l == Login::SignedIn {
                    note_signed_in(started.pid, crate::steam_bridge::now_ms());
                }
                l
            },
            signing_in,
            sleep: &|| std::thread::sleep(POLL),
        },
    );
    if let Some(dir) = state_dir.filter(|_| plugin) {
        remember_answer(dir, ready);
    }
    ready
}

#[cfg(test)]
#[path = "steam_start_tests.rs"]
mod tests;
