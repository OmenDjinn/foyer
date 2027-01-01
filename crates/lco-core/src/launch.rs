//! Starting games through Lutris. Every launch goes through the `lutris` command so
//! Lutris's global launch options apply.

use crate::{Error, Result};
use std::ffi::{OsStr, OsString};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Environment variable name prefixes removed from the child environment, so a game
/// never inherits the console's own settings. `SDL_` is deliberately not here: the console
/// sets its SDL hints in code, and a user's own `SDL_VIDEODRIVER`, `SDL_GAMECONTROLLERCONFIG`
/// and the like must reach the game as they do when Lutris is started from the menu.
/// `STEAM_COMPAT_` and the `Steam*` ids appear only when the console itself was started by
/// Steam; they would make Lutris and the tracker treat every game as a Steam game. `NXE_` is the
/// console's own test and debug switches (they reached Steam and the game). `LGUI_*` is NOT here: the
/// test fixture games read it through the launch environment on purpose.
pub const SCRUBBED_PREFIXES: &[&str] = &["SLINT_", "LCO_", "WINIT_", "STEAM_COMPAT_", "NXE_"];

/// Exact variable names removed too.
pub const SCRUBBED_NAMES: &[&str] = &[
    "SteamAppId",
    "SteamGameId",
    "SteamOverlayGameId",
    LAUNCH_MARK,
];

/// Set to `1` in the environment of every Lutris process this console starts. The tracker reads it
/// from a `lutris` process to tell a Lutris that WE started (stoppable, even when it ended up under
/// Steam's `reaper` after an earlier console run) from one that a Steam shortcut started.
pub const LAUNCH_MARK: &str = "LUTRIS_CONSOLE_LAUNCHED";

/// The value of [`LAUNCH_MARK`]: `<this process id>:<its start time in clock ticks>` (0 when it
/// cannot be read). The tracker accepts the mark only when that process is a live console
/// (r21-TP-5), so a mark inherited from a console that is gone proves nothing.
pub fn mark_value() -> String {
    let pid = std::process::id();
    let start = crate::procinfo::read_stat(std::path::Path::new("/proc"), pid)
        .map(|s| s.start)
        .unwrap_or(0);
    format!("{pid}:{start}")
}

/// Set to `0` to start games as plain children of the console, without their own scope.
pub const SCOPE_SWITCH: &str = "LCO_GAME_SCOPE";

/// The desktop id that names a game's scope unit: the scope runs Lutris (and the game under it),
/// so desktops that group processes by unit (Plasma's System Monitor) show it as Lutris.
const SCOPE_APP_ID: &str = "net.lutris.Lutris";

/// Where a launched game runs, as far as systemd is concerned (realrun of 2026-11-26).
///
/// A plain child stays in the console's own unit (`app-org.lutrisconsole.Console@….service` when
/// the desktop started the console). Then systemd and Plasma's System Monitor count the game's
/// CPU, memory and swap as the console's (2 h 40 min of CPU and 5.2 GB on 2026-11-26), and what
/// acts on the console's unit acts on the game too: `systemctl --user stop`, and systemd-oomd,
/// which kills whole units of `app.slice` under memory or swap pressure. With a reachable user
/// manager the game gets a transient scope of its own instead, the way KDE and GNOME start apps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scope {
    /// A plain child of the console.
    Plain,
    /// `systemd-run --user --scope` at this path runs Lutris in a new scope unit.
    SystemdRun(PathBuf),
}

impl Scope {
    /// The scope this process can give its launches: [`scope_for`] on `/proc/self/cgroup`, the
    /// effective uid, `PATH`, `XDG_RUNTIME_DIR` and [`SCOPE_SWITCH`].
    pub fn detect() -> Scope {
        let cgroup = std::fs::read_to_string("/proc/self/cgroup").unwrap_or_default();
        let path = std::env::var_os("PATH").unwrap_or_default();
        let runtime = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from);
        let off = std::env::var_os(SCOPE_SWITCH);
        scope_for(
            &cgroup,
            nix::unistd::geteuid().as_raw(),
            &path,
            runtime.as_deref(),
            off.as_deref(),
            &|p| p.exists(),
        )
    }
}

/// Whether launches can go into their own scope (pure, for tests): only when this process runs
/// under the user's systemd manager (its cgroup is below `user@<uid>.service`), the manager's
/// private socket exists under `runtime_dir`, `systemd-run` is on `path`, and `off` (the value of
/// [`SCOPE_SWITCH`]) is not `0`. A test sandbox has no such socket, so its launches stay plain.
pub fn scope_for(
    cgroup: &str,
    uid: u32,
    path: &OsStr,
    runtime_dir: Option<&Path>,
    off: Option<&OsStr>,
    socket_exists: &dyn Fn(&Path) -> bool,
) -> Scope {
    if off.is_some_and(|v| v == "0") {
        return Scope::Plain;
    }
    let manager = format!("/user@{uid}.service/");
    let managed = cgroup
        .lines()
        .any(|l| l.starts_with("0::") && l.contains(&manager));
    let socket = runtime_dir.is_some_and(|d| socket_exists(&d.join("systemd/private")));
    if !(managed && socket) {
        return Scope::Plain;
    }
    search_path("systemd-run", path).map_or(Scope::Plain, Scope::SystemdRun)
}

/// The scope unit of one launch: `app-lutrisconsole-net.lutris.Lutris-<RANDOM>.scope`, the
/// `app-<launcher>-<ApplicationID>-<RANDOM>.scope` form of systemd's desktop conventions
/// (systemd.io/DESKTOP_ENVIRONMENTS). `RANDOM` is the game id, the console's pid and a clock value,
/// so two launches never share a name.
pub fn scope_unit(game_id: i64, pid: u32, nanos: u128) -> String {
    format!("app-lutrisconsole-{SCOPE_APP_ID}-{game_id}x{pid}x{nanos:x}.scope")
}

/// Launches games by id.
#[derive(Debug, Clone)]
pub struct Launcher {
    /// The lutris executable.
    pub lutris_bin: PathBuf,
    /// Where the launched Lutris runs ([`Scope::Plain`] unless [`Launcher::resolve`] found a user
    /// manager).
    pub scope: Scope,
}

impl Launcher {
    /// Use an explicit executable, started as a plain child.
    pub fn new(lutris_bin: impl Into<PathBuf>) -> Launcher {
        Launcher {
            lutris_bin: lutris_bin.into(),
            scope: Scope::Plain,
        }
    }

    /// Find the executable: `configured` (config key) if non-empty, then the part "lutris" when one of ours is in use
    /// (docs/components.md), then `PATH`, then
    /// `~/.local/bin/lutris`, then `/usr/bin/lutris`. Launches get their own scope when
    /// [`Scope::detect`] finds a user manager.
    pub fn resolve(configured: &str) -> Result<Launcher> {
        let path = std::env::var_os("PATH").unwrap_or_default();
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let part = lco_base::parts::file("lutris", "bin/lutris").filter(|p| is_executable(p));
        let mut l = match part.filter(|_| configured.trim().is_empty()) {
            Some(p) => Launcher::new(p),
            None => Self::resolve_with(configured, &path, home.as_deref())?,
        };
        l.scope = Scope::detect();
        tracing::info!(scope = ?l.scope, "game launches");
        Ok(l)
    }

    /// The program and arguments of the launch of `game_id`; `unit` names the scope unit when
    /// there is one.
    pub fn command_line(&self, game_id: i64, unit: &str) -> (PathBuf, Vec<OsString>) {
        let run = OsString::from(format!("lutris:rungameid/{game_id}"));
        match &self.scope {
            Scope::Plain => (self.lutris_bin.clone(), vec![run]),
            Scope::SystemdRun(systemd_run) => (
                systemd_run.clone(),
                vec![
                    "--user".into(),
                    "--scope".into(),
                    "--quiet".into(),
                    "--collect".into(),
                    format!("--unit={unit}").into(),
                    format!("--description=Lutris game {game_id} (started by Foyer)").into(),
                    "--".into(),
                    self.lutris_bin.clone().into_os_string(),
                    run,
                ],
            ),
        }
    }

    /// [`Launcher::resolve`] with an injectable `PATH` and home directory (tests).
    pub fn resolve_with(configured: &str, path: &OsStr, home: Option<&Path>) -> Result<Launcher> {
        let configured = configured.trim();
        if !configured.is_empty() {
            // a bare name is looked up on PATH, anything with a slash is taken as is
            let found = if configured.contains('/') {
                let p = PathBuf::from(configured);
                is_executable(&p).then_some(p)
            } else {
                search_path(configured, path)
            };
            return found.map(Launcher::new).ok_or_else(|| {
                Error::Launch(format!(
                    "the configured lutris_bin '{configured}' is not an executable file"
                ))
            });
        }
        let candidates = search_path("lutris", path)
            .into_iter()
            .chain(home.map(|h| h.join(".local/bin/lutris")))
            .chain(Some(PathBuf::from("/usr/bin/lutris")));
        for c in candidates {
            if is_executable(&c) {
                return Ok(Launcher::new(c));
            }
        }
        Err(Error::Launch(
            "lutris was not found (PATH, ~/.local/bin/lutris, /usr/bin/lutris); set lutris_bin in config.toml"
                .into(),
        ))
    }

    /// Run `lutris lutris:rungameid/<id>` as a detached child: `setsid` in `pre_exec`,
    /// null stdin/stdout/stderr, environment cleaned by [`clean_env`]. Returns as soon as
    /// the process is spawned; the child is neither waited for nor killed. Success means
    /// "started"; whether the game appears is the tracker's job. With [`Scope::SystemdRun`] the
    /// child is `systemd-run --user --scope … -- lutris …`, which puts itself in a new scope unit
    /// and then becomes Lutris (same pid, same environment), so the tracker and Stop see the same
    /// process tree as before.
    ///
    /// A small thread reaps the child when it exits, so no zombie is left. Its exit status
    /// is only logged: with a Lutris GUI already running the child hands the launch over
    /// and exits at once, without one it lives as long as the game.
    pub fn launch(&self, game_id: i64) -> Result<()> {
        self.launch_notify(game_id, |_| {})
    }

    /// Like [`Launcher::launch`], and `on_exit` runs on the reaper thread when the child ends:
    /// with its exit code, `None` when a signal ended it or it could not be waited for. A launch
    /// that fails at once (a broken Lutris install, or `systemd-run` that could not make the
    /// scope) shows up here, not in the tracker.
    pub fn launch_notify(
        &self,
        game_id: i64,
        on_exit: impl FnOnce(Option<i32>) + Send + 'static,
    ) -> Result<()> {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let unit = scope_unit(game_id, std::process::id(), nanos);
        let (program, args) = self.command_line(game_id, &unit);
        let mut cmd = Command::new(&program);
        cmd.args(&args)
            .env_clear()
            .envs(clean_env(std::env::vars_os()))
            .env(LAUNCH_MARK, mark_value())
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
        let mut child = cmd
            .spawn()
            .map_err(|e| Error::Launch(format!("cannot start {}: {e}", program.display())))?;
        match self.scope {
            Scope::Plain => tracing::info!(pid = child.id(), game_id, "lutris launch spawned"),
            Scope::SystemdRun(_) => {
                tracing::info!(pid = child.id(), game_id, unit, "lutris launch spawned")
            }
        }
        std::thread::Builder::new()
            .name("lco-launch-reaper".into())
            .spawn(move || {
                let st = child.wait();
                tracing::debug!(?st, "lutris launch child ended");
                on_exit(st.ok().and_then(|s| s.code()));
            })
            .ok();
        Ok(())
    }

    /// Open the window of Lutris, in a scope of its own like a game: it stays when the console is closed.
    pub fn open_window(&self, on_exit: impl FnOnce(Option<i32>) + Send + 'static) -> Result<u32> {
        let (program, args) = match &self.scope {
            Scope::Plain => (self.lutris_bin.clone(), vec![]),
            Scope::SystemdRun(run) => {
                let mut l: Vec<OsString> = ["--user", "--scope", "--quiet", "--collect"]
                    .map(OsString::from)
                    .into();
                l.extend(["--".into(), self.lutris_bin.clone().into_os_string()]);
                (run.clone(), l)
            }
        };
        launch_app(&program, &args, on_exit)
    }

    /// Where Lutris logs, for the LaunchFailed message: `~/.cache/lutris/lutris.log`
    /// (or under `cache_dir`).
    pub fn log_hint(cache_dir: &Path) -> PathBuf {
        cache_dir.join("lutris.log")
    }
}

/// Start an app (see [`crate::apps`]): `program args` as a detached child, `setsid` in `pre_exec`,
/// null stdin/stdout/stderr, environment cleaned by [`clean_env`] and without [`LAUNCH_MARK`] (an
/// app is not a Lutris launch). No scope is made: Brave moves itself into a scope of its own
/// (`app-org.chromium.Chromium-<pid>.scope`) as it starts. Returns the child's pid; `on_exit` runs
/// on a reaper thread when the child ends, with its exit code (`None` when a signal ended it).
pub fn launch_app(
    program: &Path,
    args: &[OsString],
    on_exit: impl FnOnce(Option<i32>) + Send + 'static,
) -> Result<u32> {
    let mut cmd = Command::new(program);
    cmd.args(args)
        .env_clear()
        .envs(clean_env(std::env::vars_os()))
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
    let mut child = cmd
        .spawn()
        .map_err(|e| Error::Launch(format!("cannot start {}: {e}", program.display())))?;
    let pid = child.id();
    tracing::info!(pid, program = %program.display(), "app spawned");
    std::thread::Builder::new()
        .name("lco-app-reaper".into())
        .spawn(move || {
            let st = child.wait();
            tracing::debug!(?st, pid, "app child ended");
            on_exit(st.ok().and_then(|s| s.code()));
        })
        .ok();
    Ok(pid)
}

pub(crate) fn is_executable(p: &Path) -> bool {
    std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

pub(crate) fn search_path(name: &str, path: &OsStr) -> Option<PathBuf> {
    std::env::split_paths(path)
        .filter(|d| d.is_absolute())
        .map(|d| d.join(name))
        .find(|p| is_executable(p))
}

/// The child environment: `vars` without any name starting with one of
/// [`SCRUBBED_PREFIXES`]. Pure, so it can be unit tested.
/// Names and values are kept as raw bytes, so non-UTF-8 values survive.
pub fn clean_env(
    vars: impl IntoIterator<Item = (OsString, OsString)>,
) -> Vec<(OsString, OsString)> {
    use std::os::unix::ffi::OsStrExt;
    vars.into_iter()
        .filter(|(k, _)| {
            let b = k.as_bytes();
            !SCRUBBED_PREFIXES
                .iter()
                .any(|p| b.starts_with(p.as_bytes()))
                && !SCRUBBED_NAMES.iter().any(|n| b == n.as_bytes())
        })
        .collect()
}

#[cfg(test)]
#[path = "launch_tests.rs"]
mod tests;
