//! Steam's memory while a game runs (option A of `research/steam-ram-options.md`, chosen 2026-12-22).
//!
//! The Steam client (the `steam` binary and its `steamwebhelper` processes) keeps about 1.8 GB resident while it
//! only waits for the game to end. Once a game has run for a while, the console asks the kernel to reclaim the
//! anonymous pages of the client's cgroup (`memory.reclaim` with `swappiness=max`): they go to zram, compressed
//! about three to one, and come back a page at a time when Steam touches them. Measured 2026-12-21 with a game
//! running: 1.8 GB -> 0.7 GB of PSS, about 760 MB of real memory. The write costs about 2.7 s of one core per
//! 800 MB, so a pass writes in chunks on a worker thread, never on the UI thread, and checks its guard between two.
//!
//! What it never does: write to a cgroup outside the user's own delegated tree (`user@<uid>.service`), to a slice,
//! to the console's own cgroup or one above it, to a cgroup that holds a process of the running game or any
//! `reaper SteamLaunch` (a Steam game, tracked or not), or to a Steam game's own scope
//! (`app-steam-app<appid>-<pid>.scope`, the client of Dec 2026). Steam started through Lutris inside a game's
//! scope is left alone for the same reason. Only a unit whose name says Steam was started in it is written to
//! (`app-steam…`, `app-lutrisconsole-steam-…`, Flatpak's `…com.valvesoftware.Steam…`): the reclaim takes the whole
//! unit, and Steam started from a terminal shares its unit with the shell and whatever else runs there. Nothing is
//! signalled and nothing is killed (the rule of this crate).
//! SPDX-License-Identifier: GPL-3.0-only

use crate::procinfo;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Where `/proc` and the cgroup file system are (fake trees in tests).
#[derive(Debug, Clone)]
pub struct Roots {
    /// `/proc`
    pub proc_root: PathBuf,
    /// `/sys/fs/cgroup`
    pub cgroup_root: PathBuf,
}

impl Default for Roots {
    fn default() -> Self {
        Roots {
            proc_root: "/proc".into(),
            cgroup_root: "/sys/fs/cgroup".into(),
        }
    }
}

/// The first pass comes this long after a game is first seen running: the client's own work at a launch (shader
/// processing, the overlay) is done by then.
pub const FIRST_AFTER: Duration = Duration::from_secs(30);
/// The second pass, for what the client touched again meanwhile.
pub const AGAIN_AFTER: Duration = Duration::from_secs(5 * 60);
/// Every later pass.
pub const EVERY: Duration = Duration::from_secs(10 * 60);
/// One write asks for this much (about 0.4 s of one core); the guard is checked again between two.
pub const CHUNK: u64 = 128 << 20;
/// Less anonymous memory than this is not worth a pass.
pub const MIN_ANON: u64 = 96 << 20;

/// When pass number `n` (from 0) is due, counted from the moment the game was first seen running.
pub fn due(n: u32) -> Duration {
    match n {
        0 => FIRST_AFTER,
        1 => AGAIN_AFTER,
        n => AGAIN_AFTER + EVERY * (n - 1),
    }
}

/// How many passes count as done once one starts with `started` before it: the slots already gone by are skipped,
/// so the next pass waits for a slot still ahead. A late start (the setting turned on an hour into a game) gives
/// one pass now, not one per missed slot.
pub fn caught_up(started: u32, elapsed: Duration) -> u32 {
    let mut n = started + 1;
    while elapsed >= due(n) {
        n += 1;
    }
    n
}

/// The unit's name says Steam was started in it: KDE's `app-steam-<time>.scope` or `app-steam@<hash>.service`,
/// the console's own `app-lutrisconsole-steam-<pid>x<ns>.scope`, Flatpak's `app-flatpak-com.valvesoftware.Steam-…`.
fn steam_unit(unit: &str) -> bool {
    unit.starts_with("app-steam")
        || unit.starts_with("app-lutrisconsole-steam")
        || unit.contains("com.valvesoftware.Steam")
}

/// The Steam client's cgroup, found and checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    /// The cgroup path as `/proc/<pid>/cgroup` gives it (`/user.slice/.../app-steam-123.scope`).
    pub path: String,
    /// Its last segment, the unit.
    pub unit: String,
    /// The `steam` processes in it.
    pub steam_pids: Vec<u32>,
}

/// Why a pass wrote nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Skip {
    /// No `steam` process of the user outside the game.
    NoSteam,
    /// Steam clients in more than one cgroup.
    Ambiguous(Vec<String>),
    /// The client's cgroup is not a leaf unit of the user's own delegated tree.
    NotOurs(String),
    /// The console itself lives in it or under it.
    OwnCgroup(String),
    /// A process of the game, or a Steam game's reaper, lives in it or under it.
    SharedWithGame {
        /// the unit
        unit: String,
        /// the process
        pid: u32,
        /// what it is
        why: &'static str,
    },
    /// A Steam game's own scope.
    GameScope(String),
    /// A unit whose name does not say Steam was started in it (a terminal's, for one).
    NotSteamUnit(String),
    /// A file could not be read or written.
    Unreadable(String),
    /// Not enough anonymous memory to be worth it (bytes).
    TooLittle(u64),
}

impl std::fmt::Display for Skip {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Skip::NoSteam => write!(f, "no Steam client runs"),
            Skip::Ambiguous(l) => write!(f, "Steam clients in several cgroups: {}", l.join(", ")),
            Skip::NotOurs(p) => write!(f, "{p} is not a unit of the user's own tree"),
            Skip::OwnCgroup(u) => write!(f, "{u} holds the console itself"),
            Skip::SharedWithGame { unit, pid, why } => {
                write!(f, "{unit} holds {why} (pid {pid})")
            }
            Skip::GameScope(u) => write!(f, "{u} is a Steam game's own scope"),
            Skip::NotSteamUnit(u) => write!(f, "{u} is not a unit Steam was started in"),
            Skip::Unreadable(e) => write!(f, "{e}"),
            Skip::TooLittle(n) => write!(f, "only {} MB of anonymous memory", n >> 20),
        }
    }
}

/// What a pass did.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Outcome {
    /// The unit written to.
    pub unit: String,
    /// Anonymous memory of the cgroup before and after (bytes).
    pub anon_before: u64,
    /// See `anon_before`.
    pub anon_after: u64,
    /// Its swap before and after (bytes).
    pub swap_before: u64,
    /// See `swap_before`.
    pub swap_after: u64,
    /// How much was asked for in all (bytes).
    pub asked: u64,
    /// How many writes.
    pub chunks: u32,
    /// How long the writes took together.
    pub took: Duration,
    /// Why the pass stopped before it had asked for everything, if it did.
    pub stopped: Option<String>,
}

impl Outcome {
    /// Anonymous memory gone from RAM (bytes).
    pub fn moved(&self) -> u64 {
        self.anon_before.saturating_sub(self.anon_after)
    }

    /// Plain words for the settings page: how much left RAM.
    pub fn plain(&self) -> String {
        match self.moved() >> 20 {
            0 => "nothing was left to move".to_string(),
            mb => format!("{mb} MB of Steam's memory moved out"),
        }
    }

    /// One line for the log: what moved, in how long.
    pub fn line(&self) -> String {
        let mut s = format!(
            "{}: {} MB -> {} MB anonymous ({} MB to swap) in {:.1} s, {} write{}",
            self.unit,
            self.anon_before >> 20,
            self.anon_after >> 20,
            self.swap_after.saturating_sub(self.swap_before) >> 20,
            self.took.as_secs_f64(),
            self.chunks,
            if self.chunks == 1 { "" } else { "s" }
        );
        if let Some(why) = &self.stopped {
            s.push_str(&format!(", stopped early: {why}"));
        }
        s
    }
}

/// The unified-hierarchy cgroup path of `pid` (the `0::` line), without a `..`.
fn cgroup_of(proc_root: &Path, pid: u32) -> Option<String> {
    let text = std::fs::read_to_string(proc_root.join(pid.to_string()).join("cgroup")).ok()?;
    let path = text.lines().find_map(|l| l.strip_prefix("0::"))?.trim();
    (path.starts_with('/') && !path.contains("..")).then(|| path.to_string())
}

/// `path` is `root` or lies under it.
fn under(path: &str, root: &str) -> bool {
    path == root
        || path
            .strip_prefix(root)
            .is_some_and(|rest| rest.starts_with('/'))
}

/// A Steam game's `reaper SteamLaunch ...` process (by `comm` or `argv[0]`), a game install included:
/// nothing of it is ever reclaimed.
fn is_reaper(comm: &str, args: &[String]) -> bool {
    let argv0 = args.first().map(|a| a.rsplit('/').next().unwrap_or(a));
    (comm.starts_with("reaper") || argv0 == Some("reaper"))
        && args.iter().any(|a| a == "SteamLaunch")
}

/// The deepest a cgroup tree is walked; one deeper than this is no cgroup tree of Steam's.
const DEPTH: u32 = 64;

/// The pids of the cgroup at `dir` and of every cgroup under it. A cgroup gone meanwhile counts as empty; a list
/// that cannot be read, or a tree deeper than [`DEPTH`], is an error (the guard then fails closed).
fn members(dir: &Path, depth: u32, out: &mut Vec<u32>) -> Result<(), String> {
    let gone = |e: &std::io::Error| e.kind() == std::io::ErrorKind::NotFound;
    match std::fs::read_to_string(dir.join("cgroup.procs")) {
        Ok(text) => out.extend(text.lines().filter_map(|l| l.trim().parse::<u32>().ok())),
        Err(e) if gone(&e) => {}
        Err(e) => return Err(format!("{}: {e}", dir.join("cgroup.procs").display())),
    }
    let rd = match std::fs::read_dir(dir) {
        Ok(rd) => rd,
        Err(e) if gone(&e) => return Ok(()),
        Err(e) => return Err(format!("{}: {e}", dir.display())),
    };
    for e in rd {
        let e = match e {
            Ok(e) => e,
            Err(e) if gone(&e) => continue,
            Err(e) => return Err(format!("{}: {e}", dir.display())),
        };
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            if depth == 0 {
                return Err(format!(
                    "{}: deeper than {DEPTH} levels",
                    e.path().display()
                ));
            }
            members(&e.path(), depth - 1, out)?;
        }
    }
    Ok(())
}

/// A value of `memory.stat` (`anon 12345`).
fn stat_value(dir: &Path, key: &str) -> Option<u64> {
    let text = std::fs::read_to_string(dir.join("memory.stat")).ok()?;
    text.lines()
        .find_map(|l| l.strip_prefix(key)?.trim().parse::<u64>().ok())
}

fn swap_current(dir: &Path) -> Option<u64> {
    std::fs::read_to_string(dir.join("memory.swap.current"))
        .ok()?
        .trim()
        .parse()
        .ok()
}

/// The checks a cgroup must pass before and between the writes: a leaf unit of the user's own delegated tree,
/// named for Steam, not a Steam game's scope, not the console's own cgroup or one above it, and without a process
/// of the game (`game_pids`, the tracker's) or any Steam game's reaper in it or under it.
pub fn check(
    roots: &Roots,
    uid: u32,
    own_pid: u32,
    game_pids: &[u32],
    path: &str,
) -> Result<(), Skip> {
    let unit = path.rsplit('/').next().unwrap_or("").to_string();
    let delegated = format!("/user@{uid}.service/");
    if !path.contains(&delegated) || !(unit.ends_with(".scope") || unit.ends_with(".service")) {
        return Err(Skip::NotOurs(path.to_string()));
    }
    if unit.starts_with("app-steam-app") {
        return Err(Skip::GameScope(unit));
    }
    if !steam_unit(&unit) {
        return Err(Skip::NotSteamUnit(unit));
    }
    if let Some(me) = cgroup_of(&roots.proc_root, own_pid)
        && under(&me, path)
    {
        return Err(Skip::OwnCgroup(unit));
    }
    for &pid in game_pids {
        if let Some(c) = cgroup_of(&roots.proc_root, pid)
            && under(&c, path)
        {
            return Err(Skip::SharedWithGame {
                unit,
                pid,
                why: "a process of the game",
            });
        }
    }
    let dir = roots.cgroup_root.join(path.trim_start_matches('/'));
    let mut pids = Vec::new();
    members(&dir, DEPTH, &mut pids).map_err(Skip::Unreadable)?;
    for pid in pids {
        if pid == own_pid {
            return Err(Skip::OwnCgroup(unit));
        }
        if game_pids.contains(&pid) {
            return Err(Skip::SharedWithGame {
                unit,
                pid,
                why: "a process of the game",
            });
        }
        let comm = procinfo::read_stat(&roots.proc_root, pid).map(|s| s.comm);
        let args = procinfo::read_cmdline(&roots.proc_root, pid);
        if is_reaper(comm.as_deref().unwrap_or(""), &args) {
            return Err(Skip::SharedWithGame {
                unit,
                pid,
                why: "a Steam game's reaper",
            });
        }
    }
    Ok(())
}

/// The Steam client's cgroup: that of the user's live `steam` processes outside the game, when they all share one,
/// and it passes [`check`].
pub fn find_target(
    roots: &Roots,
    uid: u32,
    own_pid: u32,
    game_pids: &[u32],
) -> Result<Target, Skip> {
    let mut by_path: BTreeMap<String, Vec<u32>> = BTreeMap::new();
    let mut pids = procinfo::pids(&roots.proc_root);
    pids.sort_unstable();
    for pid in pids {
        if pid == own_pid
            || game_pids.contains(&pid)
            || !procinfo::owned_by(&roots.proc_root, pid, uid)
        {
            continue;
        }
        let Some(st) = procinfo::read_stat(&roots.proc_root, pid) else {
            continue;
        };
        if st.comm != "steam" || st.is_dead() {
            continue;
        }
        if let Some(cg) = cgroup_of(&roots.proc_root, pid) {
            by_path.entry(cg).or_default().push(pid);
        }
    }
    if by_path.is_empty() {
        return Err(Skip::NoSteam);
    }
    if by_path.len() > 1 {
        return Err(Skip::Ambiguous(by_path.into_keys().collect()));
    }
    let (path, steam_pids) = by_path.into_iter().next().expect("one");
    check(roots, uid, own_pid, game_pids, &path)?;
    let unit = path.rsplit('/').next().unwrap_or("").to_string();
    Ok(Target {
        path,
        unit,
        steam_pids,
    })
}

/// One pass: find the client's cgroup, check it, and ask the kernel for its anonymous memory in chunks of
/// [`CHUNK`], checking again before each. Stops when `stop` is set (the game ended), when the guard fails, or
/// when the kernel could reclaim no more. Blocks for seconds: a worker thread's job.
pub fn pass(
    roots: &Roots,
    uid: u32,
    own_pid: u32,
    game_pids: &[u32],
    stop: &AtomicBool,
) -> Result<Outcome, Skip> {
    let t = find_target(roots, uid, own_pid, game_pids)?;
    let dir = roots.cgroup_root.join(t.path.trim_start_matches('/'));
    let anon = stat_value(&dir, "anon")
        .ok_or_else(|| Skip::Unreadable(format!("{}: no memory.stat", dir.display())))?;
    if anon < MIN_ANON {
        return Err(Skip::TooLittle(anon));
    }
    let mut o = Outcome {
        unit: t.unit.clone(),
        anon_before: anon,
        swap_before: swap_current(&dir).unwrap_or(0),
        ..Outcome::default()
    };
    let file = dir.join("memory.reclaim");
    let started = Instant::now();
    let mut written = 0u64;
    // the kernel before 6.8 knows no swappiness= key: it answers EINVAL, and the plain form is used from then on
    let mut plain = false;
    while written < anon {
        if stop.load(Ordering::Relaxed) {
            o.stopped = Some("the game ended".into());
            break;
        }
        if o.chunks > 0
            && let Err(s) = check(roots, uid, own_pid, game_pids, &t.path)
        {
            o.stopped = Some(s.to_string());
            break;
        }
        let n = CHUNK.min(anon - written);
        let text = if plain {
            n.to_string()
        } else {
            format!("{n} swappiness=max")
        };
        match std::fs::write(&file, text) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::InvalidInput && !plain => {
                plain = true;
                continue;
            }
            // EAGAIN: it reclaimed what it could of this chunk, less than asked
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                o.chunks += 1;
                o.stopped = Some("the kernel could reclaim no more".into());
                break;
            }
            Err(e) => return Err(Skip::Unreadable(format!("{}: {e}", file.display()))),
        }
        written += n;
        o.chunks += 1;
    }
    o.asked = written;
    o.took = started.elapsed();
    o.anon_after = stat_value(&dir, "anon").unwrap_or(0);
    o.swap_after = swap_current(&dir).unwrap_or(0);
    Ok(o)
}

/// [`pass`] on this machine: the real roots, this user and this process.
pub fn pass_here(game_pids: &[u32], stop: &AtomicBool) -> Result<Outcome, Skip> {
    pass(
        &Roots::default(),
        nix::unistd::getuid().as_raw(),
        std::process::id(),
        game_pids,
        stop,
    )
}

#[cfg(test)]
#[path = "steam_reclaim_tests.rs"]
mod tests;
