//! `lco-steam-env`, the console's launch wrapper for Steam games. SPDX-License-Identifier: GPL-3.0-only
//!
//! The lutris-console Millennium plugin puts it in front of a Steam game's command for one launch
//! (`'<bin>' --appid=N <the game's own launch options> %command%`). It gives the game the variables
//! the console's Launch options set, which are Lutris's own files (every game, the Steam runner, the
//! game: [`crate::lutris_env`]), then becomes the rest of the command, as `env` does: leading
//! `NAME=value` words are set too (they are the game's own Steam launch options, so they win).
//!
//! Why a wrapper and not the variables written into the launch options: the values never pass
//! through a shell, so no value can break the command line; the files are read at launch time, so
//! there is no second copy to keep in step; and it works for every launch, from the console, from
//! Lutris's window and from Steam's own.
//!
//! When Lutris started Steam with one game's variables (Steam was closed when a game was started from
//! Lutris), Steam and every game it starts carry them. Then the game's environment holds
//! `LUTRIS_GAME_UUID`, which a game Steam starts otherwise never has. The wrapper then first removes
//! every name Lutris could have put there ([`FIXED_LEAKS`] and every name Lutris's files set for Steam
//! games), then sets this game's values, so the game gets exactly what its settings say.
//!
//! Nothing here may stop a game: whatever cannot be read is logged and left out, and the command is
//! always started. The log (`launcher.log` in the Steam bridge folder) holds names, never values.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags};

use crate::lutris_env;

/// The file name the plugin looks for in `~/.local/bin`.
pub const BIN_NAME: &str = "lco-steam-env";

/// The variable that shows Lutris started Steam (or anything above the game) with a game's env.
pub const LEAK_MARK: &str = "LUTRIS_GAME_UUID";

/// What Lutris itself (not its files) sets for every launch, and the console's launch mark: removed
/// when [`LEAK_MARK`] shows they came along from the launch that started Steam.
pub const FIXED_LEAKS: &[&str] = &[
    "LUTRIS_GAME_UUID",
    "LUTRIS_RETURN_CODE_FILE",
    crate::launch::LAUNCH_MARK,
    "GAME_NAME",
    "GAME_DIRECTORY",
    "STORE",
    "__GL_SHADER_DISK_CACHE",
    "__GL_SHADER_DISK_CACHE_PATH",
];

/// What Lutris works out from its own options (GPU, PRIME, SDL display, PulseAudio latency) for a
/// launch, and Steam never sets itself: removed as well when [`LEAK_MARK`] shows a leak. Not removed
/// from the environment the console starts Steam with (a session may set them on purpose). The names
/// in [`KEPT`] are never removed, even when a yml file names them.
pub const OPTION_LEAKS: &[&str] = &[
    "SDL_VIDEO_FULLSCREEN_DISPLAY",
    "DRI_PRIME",
    "__NV_PRIME_RENDER_OFFLOAD",
    "__GLX_VENDOR_LIBRARY_NAME",
    "__VK_LAYER_NV_optimus",
    "VK_ICD_FILENAMES",
    "VK_DRIVER_FILES",
    "DXVK_FILTER_DEVICE_UUID",
    "PULSE_LATENCY_MSEC",
];

/// Names a leak clean-up never removes, even when one of Lutris's yml files sets them: `LD_PRELOAD` and
/// `LD_LIBRARY_PATH` (Steam's overlay and runtime use them), `SDL_GAMECONTROLLERCONFIG` (Steam Input
/// sets it), `LC_ALL` and `TERM` (the session's). A game's own levels still win over them, as they
/// are set after the clean-up.
pub const KEPT: &[&str] = &[
    "LD_PRELOAD",
    "LD_LIBRARY_PATH",
    "SDL_GAMECONTROLLERCONFIG",
    "LC_ALL",
    "TERM",
];

/// What a lean start of Steam adds to its environment ([`crate::steam_start::start_clean`]), for the C library's
/// memory manager in each of its processes: two pools for the threads (else one per core or more, each keeping what
/// it once needed), blocks of 256 KB and more on their own, and what is free at the end of a pool handed back from
/// 1 MB on. Measured 2026-12-27: 1.70 -> 1.35 GB idle (`research/steam-ram-options.md`, section 8).
///
/// It is meant for Steam. Whatever Steam starts inherits it, so [`main`] takes exactly this pair off again before a
/// game. A value the session or a game's own settings give stays.
pub const LEAN: (&str, &str) = (
    "GLIBC_TUNABLES",
    "glibc.malloc.arena_max=2:glibc.malloc.mmap_threshold=262144:glibc.malloc.trim_threshold=1048576",
);

/// Whether the environment holds [`LEAN`], name and value.
fn is_lean(current: &[(OsString, OsString)]) -> bool {
    current.iter().any(|(k, v)| k == LEAN.0 && v == LEAN.1)
}

/// Lutris's runner name for Steam games.
const STEAM_RUNNER: &str = "steam";

/// The wrapper's command line, split.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Call {
    /// `--appid=N` (the plugin always gives it), else `AppId=N` of Steam's `reaper` in the command.
    pub appid: Option<u32>,
    /// The leading `NAME=value` words: set after the console's variables, so they win.
    pub assigns: Vec<(OsString, OsString)>,
    /// What runs: the program and its arguments.
    pub command: Vec<OsString>,
}

/// A shell variable name: a letter or `_`, then letters, digits and `_`.
fn is_name(b: &[u8]) -> bool {
    !b.is_empty()
        && (b[0].is_ascii_alphabetic() || b[0] == b'_')
        && b.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'_')
}

/// `NAME=value` as a pair, `None` when `arg` is no assignment (then it is the command).
fn assignment(arg: &OsStr) -> Option<(OsString, OsString)> {
    let b = arg.as_bytes();
    let eq = b.iter().position(|c| *c == b'=')?;
    is_name(&b[..eq]).then(|| {
        (
            OsStr::from_bytes(&b[..eq]).to_os_string(),
            OsStr::from_bytes(&b[eq + 1..]).to_os_string(),
        )
    })
}

/// The appid of Steam's `reaper SteamLaunch AppId=N` in the command.
fn reaper_appid(command: &[OsString]) -> Option<u32> {
    command.windows(2).find_map(|w| {
        (w[0].as_bytes() == b"SteamLaunch")
            .then(|| w[1].to_str()?.strip_prefix("AppId=")?.parse().ok())
            .flatten()
    })
}

/// Splits the wrapper's arguments (without the program name): its own `--appid=N` first, an
/// optional `--`, then `NAME=value` words, then the command.
pub fn parse(args: Vec<OsString>) -> Call {
    let mut it = args.into_iter().peekable();
    let mut call = Call::default();
    while let Some(a) = it.peek() {
        match a.to_str().and_then(|s| s.strip_prefix("--appid=")) {
            Some(n) => {
                call.appid = n.parse().ok();
                it.next();
            }
            None => break,
        }
    }
    if it.peek().is_some_and(|a| a == "--") {
        it.next();
    }
    while let Some(a) = it.peek() {
        match assignment(a) {
            Some(pair) => {
                call.assigns.push(pair);
                it.next();
            }
            None => break,
        }
    }
    call.command = it.collect();
    if call.appid.is_none() {
        call.appid = reaper_appid(&call.command);
    }
    call
}

/// Where Lutris keeps what the wrapper reads.
#[derive(Debug, Clone)]
pub struct LutrisFiles {
    /// The folders the yml files are read from, in lookup order. Lutris reads them all from ONE folder
    /// (`~/.config/lutris` when it exists, else its data folder), so [`LutrisFiles::discover`] gives
    /// exactly that one; tests may give more.
    pub dirs: Vec<PathBuf>,
    /// The games database.
    pub pga: PathBuf,
}

impl LutrisFiles {
    /// The real ones. `LCO_LUTRIS_DATA_DIR` is not honoured: a test run's leftover variable must never
    /// point a real game at fixture files.
    pub fn discover() -> LutrisFiles {
        let paths = crate::paths::LutrisPaths::discover_with(&|k| {
            (k != crate::paths::ENV_DATA_DIR)
                .then(|| std::env::var_os(k))
                .flatten()
        });
        LutrisFiles {
            dirs: vec![paths.settings_dir().to_path_buf()],
            pga: paths.pga_path,
        }
    }

    fn dir_refs(&self) -> Vec<&Path> {
        self.dirs.iter().map(PathBuf::as_path).collect()
    }

    /// The `games/<configpath>.yml` of a game, the first that exists.
    pub fn game_file(&self, configpath: &str) -> Option<PathBuf> {
        self.dirs
            .iter()
            .map(|d| d.join("games").join(format!("{configpath}.yml")))
            .find(|p| p.is_file())
    }
}

/// One Steam game of the Lutris library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SteamRow {
    /// `games.configpath`
    pub configpath: String,
    /// `games.service_id` (the appid for a game of Lutris's Steam service), may be empty.
    pub service_id: String,
}

/// The Steam runner's games of `pga.db`: installed ones first, then the most recently played.
pub fn steam_rows(pga: &Path) -> rusqlite::Result<Vec<SteamRow>> {
    let db = Connection::open_with_flags(
        pga,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    db.busy_timeout(std::time::Duration::from_millis(300))?;
    let mut q = db.prepare(
        "SELECT configpath, COALESCE(service_id, '') FROM games
         WHERE runner = ?1 AND configpath IS NOT NULL AND configpath != ''
         ORDER BY COALESCE(installed, 0) DESC, COALESCE(lastplayed, 0) DESC, id DESC",
    )?;
    let rows = q.query_map([STEAM_RUNNER], |r| {
        Ok(SteamRow {
            configpath: r.get(0)?,
            service_id: r.get(1)?,
        })
    })?;
    rows.collect()
}

/// The Steam games the yml files alone show, when the database cannot be read: every
/// `games/*.yml` that has a `game: appid:`, newest file first (then by name, so a tie is the same
/// every time). `configpath` is the file name without `.yml`; `service_id` is the file's appid. A
/// file in an earlier folder hides one of the same name in a later folder, as in [`LutrisFiles::game_file`].
/// With two files for one appid the one edited last wins; the database's own order (installed, then
/// last played) is not in the files.
pub fn rows_from_files(files: &LutrisFiles) -> Vec<SteamRow> {
    let mut found: Vec<(std::time::SystemTime, SteamRow)> = Vec::new();
    let mut seen = BTreeSet::new();
    for dir in &files.dirs {
        let Ok(list) = std::fs::read_dir(dir.join("games")) else {
            continue;
        };
        for e in list.flatten() {
            let path = e.path();
            let Some(stem) = path
                .file_name()
                .and_then(|n| n.to_str())
                .and_then(|n| n.strip_suffix(".yml"))
                .map(str::to_string)
            else {
                continue;
            };
            if !path.is_file() || !seen.insert(stem.clone()) {
                continue;
            }
            let Some(appid) = lutris_env::game_appid(&path) else {
                continue;
            };
            let when = e
                .metadata()
                .and_then(|m| m.modified())
                .unwrap_or(std::time::UNIX_EPOCH);
            found.push((
                when,
                SteamRow {
                    configpath: stem,
                    service_id: appid,
                },
            ));
        }
    }
    found.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| a.1.configpath.cmp(&b.1.configpath))
    });
    found.into_iter().map(|(_, r)| r).collect()
}

/// The configpath of the library game with this appid: the game file's `game: appid:`, else the
/// row's `service_id`. The first match in `rows` order wins.
pub fn configpath_of(files: &LutrisFiles, rows: &[SteamRow], appid: u32) -> Option<String> {
    let want = appid.to_string();
    rows.iter()
        .find(|r| {
            let from_file = files
                .game_file(&r.configpath)
                .and_then(|p| lutris_env::game_appid(&p));
            match from_file {
                Some(a) => short_appid(&a) == want,
                None => short_appid(&r.service_id) == want,
            }
        })
        .map(|r| r.configpath.clone())
}

/// The appid Steam gives for an id Lutris keeps: a non-Steam shortcut is kept as its 64-bit game id
/// (`appid << 32 | 0x02000000`, what `steam://rungameid/` takes), and Steam launches it as `appid`.
pub fn short_appid(id: &str) -> String {
    let id = id.trim();
    match id.parse::<u64>() {
        Ok(v) if v > u64::from(u32::MAX) && v & 0xffff_ffff == 0x0200_0000 => (v >> 32).to_string(),
        _ => id.to_string(),
    }
}

/// What the wrapper does to the environment it was given.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Plan {
    /// The library game found for the appid (its configpath).
    pub game: Option<String>,
    /// [`LEAK_MARK`] was there: the names in `unset` came along from the launch that started Steam.
    pub leaked: bool,
    /// Steam runs with [`LEAN`]: the game does not get it.
    pub lean: bool,
    /// Removed first.
    pub unset: BTreeSet<String>,
    /// Then set, an empty value included (Lutris passes it on as an empty variable).
    pub set: BTreeMap<String, String>,
    /// What could not be read (the launch goes on without it).
    pub problems: Vec<String>,
}

/// Works out the [`Plan`] for a launch of `appid` (pure over the files).
pub fn plan(files: &LutrisFiles, appid: Option<u32>, leaked: bool) -> Plan {
    let mut p = Plan {
        leaked,
        ..Plan::default()
    };
    let rows = match steam_rows(&files.pga) {
        Ok(r) => r,
        Err(e) => {
            // the game's own file can still be found without the database
            p.problems.push(format!("pga.db: {e}"));
            rows_from_files(files)
        }
    };
    p.game = appid.and_then(|a| configpath_of(files, &rows, a));
    let dirs = files.dir_refs();
    p.set = lutris_env::merged_env(&dirs, STEAM_RUNNER, p.game.as_deref().unwrap_or_default());
    if leaked {
        p.unset.extend(FIXED_LEAKS.iter().map(|s| s.to_string()));
        p.unset.extend(OPTION_LEAKS.iter().map(|s| s.to_string()));
        // every name a Steam game's launch could have carried: the system and Steam runner levels,
        // and each Steam game's own file (which game started Steam is not known); without the
        // database the rows are the yml files that name an appid
        for files_of_level in lutris_env::levels(&dirs, STEAM_RUNNER, "") {
            p.unset
                .extend(lutris_env::first_env(&files_of_level).into_keys());
        }
        let from_files;
        let game_rows = if rows.is_empty() {
            from_files = rows_from_files(files);
            &from_files
        } else {
            &rows
        };
        for r in game_rows {
            if let Some(f) = files.game_file(&r.configpath) {
                p.unset
                    .extend(lutris_env::yaml_env(&f, Some("system")).into_keys());
            }
        }
        // after the loops, so the log's "cleared N names" counts only what is really removed
        p.unset.retain(|k| !KEPT.contains(&k.as_str()));
    }
    p
}

/// The environment the command gets: `current` without `plan.unset` (and without [`LEAN`] when Steam runs
/// lean), with `plan.set`, then with the call's own `NAME=value` words. Order of `current` is kept; new
/// names come after.
pub fn apply(
    current: Vec<(OsString, OsString)>,
    plan: &Plan,
    assigns: &[(OsString, OsString)],
) -> Vec<(OsString, OsString)> {
    let mut out: Vec<(OsString, OsString)> = current
        .into_iter()
        .filter(|(k, _)| !k.to_str().is_some_and(|k| plan.unset.contains(k)))
        .filter(|(k, _)| !(plan.lean && k == LEAN.0))
        .collect();
    let mut put = |k: OsString, v: OsString| match out.iter_mut().find(|(n, _)| *n == k) {
        Some(slot) => slot.1 = v,
        None => out.push((k, v)),
    };
    for (k, v) in &plan.set {
        put(k.into(), v.into());
    }
    for (k, v) in assigns {
        put(k.clone(), v.clone());
    }
    out
}

/// A name for the log: only `A-Z a-z 0-9 _ . : -` stay, every other character (a newline in a yml
/// key, a space) is written as `?`, so one launch is always one line.
fn log_name(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | ':' | '-') {
                c
            } else {
                '?'
            }
        })
        .collect()
}

/// A problem text for the log: kept as it is, but a control character (a newline) becomes `?`.
fn log_text(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_control() { '?' } else { c })
        .collect()
}

/// The log line of one launch: names only, never values.
pub fn log_line(now_s: u64, appid: Option<u32>, plan: &Plan) -> String {
    let appid = appid.map_or("-".to_string(), |a| a.to_string());
    let mut line = format!(
        "{now_s} appid={appid} game={} set={}",
        plan.game.as_deref().map_or("-".to_string(), log_name),
        plan.set
            .keys()
            .map(|k| log_name(k))
            .collect::<Vec<_>>()
            .join(","),
    );
    if plan.leaked {
        line.push_str(&format!(" leaked: cleared {} names", plan.unset.len()));
    }
    if plan.lean {
        line.push_str(" lean: not for the game");
    }
    for p in &plan.problems {
        line.push_str(&format!(" problem: {}", log_text(p)));
    }
    line
}

/// Appends `line` to `<dir>/launcher.log`, keeping the file small (the newer half survives once it
/// passes 64 KiB). Errors are ignored: a log must never stop a game.
fn log_to(dir: &Path, line: &str) {
    use std::io::Write;
    let _ = std::fs::create_dir_all(dir);
    let path = dir.join("launcher.log");
    if let Ok(old) = std::fs::read(&path)
        && old.len() > 64 * 1024
    {
        let tail = &old[old.len() / 2..];
        let start = tail.iter().position(|c| *c == b'\n').map_or(0, |i| i + 1);
        let _ = std::fs::write(&path, &tail[start..]);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        let _ = writeln!(f, "{line}");
    }
}

/// The program: work out the plan, start the command with it. Only returns (exit code) when the
/// command could not be started.
pub fn main() -> i32 {
    let call = parse(std::env::args_os().skip(1).collect());
    if call.command.is_empty() {
        eprintln!("{BIN_NAME}: no command to run");
        return 127;
    }
    let current: Vec<(OsString, OsString)> = std::env::vars_os().collect();
    let leaked = current.iter().any(|(k, _)| k == LEAK_MARK);
    let mut plan = plan(&LutrisFiles::discover(), call.appid, leaked);
    plan.lean = is_lean(&current);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    log_to(
        &crate::steam_bridge::dir(),
        &log_line(now, call.appid, &plan),
    );
    let env = apply(current, &plan, &call.assigns);
    let mut err = std::process::Command::new(&call.command[0])
        .args(&call.command[1..])
        .env_clear()
        .envs(env)
        .exec();
    if !matches!(
        err.kind(),
        std::io::ErrorKind::NotFound | std::io::ErrorKind::PermissionDenied
    ) {
        // the environment itself was refused (a value the system cannot take): the game still
        // starts, with the environment Steam gave
        eprintln!("{BIN_NAME}: {err}; starting without the console's variables");
        log_to(
            &crate::steam_bridge::dir(),
            &format!(
                "{now} appid={:?} exec refused the variables: {err}",
                call.appid
            ),
        );
        let mut again = std::process::Command::new(&call.command[0]);
        again.args(&call.command[1..]);
        if plan.lean {
            again.env_remove(LEAN.0);
        }
        err = again.exec();
    }
    eprintln!(
        "{BIN_NAME}: cannot start {}: {err}",
        call.command[0].to_string_lossy()
    );
    if err.kind() == std::io::ErrorKind::NotFound {
        127
    } else {
        126
    }
}

#[cfg(test)]
#[path = "steam_env_tests.rs"]
mod tests;
