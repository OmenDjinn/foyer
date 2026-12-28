//! Stopping a game safely, by SIGKILL. Never by name; every signal is preceded by a re-read of
//! the process start time (`/proc/<pid>/stat`, never `environ`), so a reused PID is never hit.
//! What may be signalled: the members of a game group the tracker found, the stragglers in that
//! game's own scope, and for a Steam game the subtree of its `reaper SteamLaunch AppId=<N>`.

use crate::procinfo;
use crate::tracker::{self, RunningGame};
use nix::sys::signal::{Signal, kill};
use nix::unistd::Pid;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Options for [`stop_group`].
#[derive(Debug, Clone)]
pub struct StopOptions {
    /// Proc root (`/proc`, or a fake tree in tests).
    pub proc_root: PathBuf,
    /// Not used any more (games are killed straight away); it stays so the UI can still size how
    /// long it waits for a stop to report: [`StopOptions::default`] plus [`KILL_GRACE`].
    pub term_timeout: Duration,
    /// Root of the cgroup filesystem (`/sys/fs/cgroup`, or a fake tree in tests): where the
    /// console's game scopes are read for stragglers.
    pub cgroup_root: PathBuf,
}

impl Default for StopOptions {
    fn default() -> Self {
        StopOptions {
            proc_root: "/proc".into(),
            term_timeout: Duration::from_secs(10),
            cgroup_root: "/sys/fs/cgroup".into(),
        }
    }
}

/// What happened.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StopResult {
    /// PIDs that got SIGTERM (only an app's browser main: games are killed, not asked).
    pub terminated: Vec<u32>,
    /// PIDs that got SIGKILL.
    pub killed: Vec<u32>,
    /// PIDs skipped: already gone, or the start time no longer matched (PID reuse).
    pub skipped: Vec<u32>,
    /// True when no member of the group is alive at the end.
    pub group_empty: bool,
    /// Why nothing was done, e.g. the group is not stoppable.
    pub refused: Option<String>,
}

/// What the UI says about a finished stop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StopOutcome {
    /// The group is gone because of our signals.
    Stopped,
    /// There was nothing left to stop (already closed, or the PIDs were reused).
    AlreadyClosed,
    /// Members survived even SIGKILL; the game still shows as running.
    StillRunning,
    /// Not allowed or nothing to do; the text is for the toast.
    Refused(String),
}

impl StopOutcome {
    /// Toast text: "Stopped", "Already closed", "Could not stop (still running)" or "Could not stop: {reason}".
    pub fn message(&self) -> String {
        match self {
            StopOutcome::Stopped => "Stopped".into(),
            StopOutcome::AlreadyClosed => "Already closed".into(),
            StopOutcome::StillRunning => "Could not stop (still running)".into(),
            StopOutcome::Refused(r) => format!("Could not stop: {r}"),
        }
    }
    /// Toast text for the game called `name`: "Stopped Foo", "Foo had already closed",
    /// "Could not stop Foo (still running)" or "Could not stop Foo: {reason}". Only
    /// [`StopOutcome::Stopped`] says "Stopped".
    pub fn toast(&self, name: &str) -> String {
        match self {
            StopOutcome::Stopped => format!("Stopped {name}"),
            StopOutcome::AlreadyClosed => format!("{name} had already closed"),
            StopOutcome::StillRunning => format!("Could not stop {name} (still running)"),
            StopOutcome::Refused(r) => format!("Could not stop {name}: {r}"),
        }
    }
    /// True for [`StopOutcome::Stopped`] and [`StopOutcome::AlreadyClosed`].
    pub fn ok(&self) -> bool {
        matches!(self, StopOutcome::Stopped | StopOutcome::AlreadyClosed)
    }
}

impl StopResult {
    /// Summarise for the UI.
    pub fn outcome(&self) -> StopOutcome {
        if let Some(r) = &self.refused {
            StopOutcome::Refused(r.clone())
        } else if !self.group_empty {
            StopOutcome::StillRunning
        } else if self.terminated.is_empty() && self.killed.is_empty() {
            StopOutcome::AlreadyClosed
        } else {
            StopOutcome::Stopped
        }
    }
}

/// Run [`stop_group`] on its own thread (it waits up to `term_timeout` plus the kill grace, so it must
/// never run on the UI thread) and hand the [`StopOutcome`] to `done` from that thread. The caller
/// forwards it to the UI thread (`invoke_from_event_loop`) and pokes the tracker.
pub fn spawn_stop(
    group: RunningGame,
    opts: StopOptions,
    done: impl FnOnce(StopOutcome) + Send + 'static,
) -> std::io::Result<std::thread::JoinHandle<()>> {
    std::thread::Builder::new()
        .name("lco-stop".into())
        .spawn(move || {
            let r = stop_group(&group, &opts);
            tracing::info!(
                "stop {}: terminated {:?} killed {:?} skipped {:?} empty {}",
                group.name,
                r.terminated,
                r.killed,
                r.skipped,
                r.group_empty
            );
            done(r.outcome());
        })
}

/// `StopResult::refused` text when another stop of the same group is running.
pub const ALREADY_STOPPING: &str = "already being stopped";

fn in_flight() -> &'static std::sync::Mutex<Vec<String>> {
    static SET: std::sync::OnceLock<std::sync::Mutex<Vec<String>>> = std::sync::OnceLock::new();
    SET.get_or_init(Default::default)
}

/// Marks a group uuid as being stopped until dropped.
struct InFlight(String);

impl InFlight {
    fn enter(uuid: &str) -> Option<InFlight> {
        let mut set = in_flight().lock().unwrap_or_else(|e| e.into_inner());
        if set.iter().any(|u| u == uuid) {
            return None;
        }
        set.push(uuid.to_owned());
        Some(InFlight(uuid.to_owned()))
    }
}

impl Drop for InFlight {
    fn drop(&mut self) {
        in_flight()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|u| *u != self.0);
    }
}

/// Poll step while waiting for members to exit.
const POLL: Duration = Duration::from_millis(50);
/// How long to wait for SIGKILLed members to disappear before giving up.
pub const KILL_GRACE: Duration = Duration::from_secs(2);

/// State of one recorded member.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Member {
    /// Same process, still running.
    Alive,
    /// Gone (or a zombie).
    Gone,
    /// The PID now belongs to a different process: never signal.
    Reused,
}

fn member_state(proc_root: &Path, pid: u32, start: u64) -> Member {
    match procinfo::read_stat(proc_root, pid) {
        None => Member::Gone,
        Some(st) if st.start != start => Member::Reused,
        Some(st) if st.is_dead() => Member::Gone,
        Some(_) => Member::Alive,
    }
}

/// Live members of the console's own scope of `group` (`app-lutrisconsole-*.scope`, read from the
/// wrapper's `/proc/<pid>/cgroup` and the scope's `cgroup.procs`): stragglers that left the process
/// tree (double forks, daemons) but stayed in the scope. Empty when the game did not run in such a
/// scope, and empty when anything Steam is in it (its helpers are not ours to kill).
fn scope_members(group: &RunningGame, opts: &StopOptions) -> Vec<u32> {
    let Ok(text) = std::fs::read_to_string(
        opts.proc_root
            .join(group.wrapper_pid.to_string())
            .join("cgroup"),
    ) else {
        return Vec::new();
    };
    let Some(path) = text.lines().find_map(|l| l.strip_prefix("0::")) else {
        return Vec::new();
    };
    let unit = path.rsplit('/').next().unwrap_or("");
    if !(unit.starts_with("app-lutrisconsole-") && unit.ends_with(".scope")) || path.contains("..")
    {
        return Vec::new();
    }
    let procs = opts
        .cgroup_root
        .join(path.trim_start_matches('/'))
        .join("cgroup.procs");
    let pids: Vec<u32> = std::fs::read_to_string(procs)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.trim().parse().ok())
        .collect();
    if pids.iter().any(|p| {
        procinfo::read_stat(&opts.proc_root, *p).is_some_and(|s| tracker::steamish(&s.comm))
    }) {
        return Vec::new();
    }
    // A scope belongs to one launch of Lutris, not to one game: a second game started while that
    // Lutris lives is spawned inside the same scope. With a wrapper of another game in it, the
    // scope says nothing about which member is ours, so the sweep is skipped (the group's own
    // members and a fresh scan by uuid still apply).
    if pids.iter().any(|p| {
        !group.starts.contains_key(p)
            && procinfo::read_stat(&opts.proc_root, *p)
                .is_some_and(|s| tracker::is_wrapper(&opts.proc_root, *p, &s))
    }) {
        return Vec::new();
    }
    pids
}

/// Merge the processes a non-Steam group has now into `targets`: members a fresh scan of
/// `proc_root` finds for its uuid and the scope's stragglers. Each keeps the start time it has now.
/// Never the console and its ancestors, Lutris and its ancestors, or anything of Steam.
fn rescan(group: &RunningGame, opts: &StopOptions, targets: &mut Vec<(u32, u64)>) {
    let me = std::process::id();
    let uid = nix::unistd::getuid().as_raw();
    let protected = tracker::protected_pids(&opts.proc_root, me);
    let mut found: Vec<u32> = Vec::new();
    for g in tracker::scan(&opts.proc_root, uid, &[]) {
        if g.uuid == group.uuid {
            found.extend(g.starts.keys().copied());
        }
    }
    found.extend(scope_members(group, opts));
    for p in found {
        if p <= 1 || protected.contains(&p) || targets.iter().any(|(q, _)| *q == p) {
            continue;
        }
        let Some(st) = procinfo::read_stat(&opts.proc_root, p) else {
            continue;
        };
        if st.is_dead()
            || tracker::steamish(&st.comm)
            || !procinfo::owned_by(&opts.proc_root, p, uid)
        {
            continue;
        }
        targets.push((p, st.start));
    }
}

/// Sort `targets` so that children come before their parents: a parent that dies first would hand
/// its children to a new parent and the next scan would no longer find them under it.
fn leaves_first(proc_root: &Path, targets: &mut [(u32, u64)]) {
    let pids: Vec<u32> = targets.iter().map(|t| t.0).collect();
    let depth = |pid: u32| {
        let mut d = 0;
        let mut cur = procinfo::read_stat(proc_root, pid).map(|s| s.ppid);
        while let Some(p) = cur {
            if p <= 1 || d > 64 {
                break;
            }
            if pids.contains(&p) {
                d += 1;
            }
            cur = procinfo::read_stat(proc_root, p).map(|s| s.ppid);
        }
        d
    };
    let mut keyed: Vec<(usize, (u32, u64))> = targets.iter().map(|t| (depth(t.0), *t)).collect();
    keyed.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.0.cmp(&b.1.0)));
    for (slot, (_, t)) in targets.iter_mut().zip(keyed) {
        *slot = t;
    }
}

/// SIGKILL `targets` (children first), each after re-reading its start time right before the call.
fn kill_all(root: &Path, targets: &mut [(u32, u64)], res: &mut StopResult) {
    leaves_first(root, targets);
    for &(p, s) in targets.iter() {
        if res.killed.contains(&p) {
            continue;
        }
        match member_state(root, p, s) {
            Member::Reused => {
                if !res.skipped.contains(&p) {
                    res.skipped.push(p);
                }
            }
            Member::Gone => {}
            Member::Alive => {
                // a game the console froze acts on no signal but SIGKILL; SIGCONT first leaves it
                // running should the kill fail
                let _ = kill(Pid::from_raw(p as i32), Signal::SIGCONT);
                if kill(Pid::from_raw(p as i32), Signal::SIGKILL).is_ok() {
                    res.killed.push(p);
                }
            }
        }
    }
}

/// Wait up to [`KILL_GRACE`] for every target to be gone.
fn wait_gone(root: &Path, targets: &[(u32, u64)]) {
    let end = Instant::now() + KILL_GRACE;
    while Instant::now() < end
        && targets
            .iter()
            .any(|&(p, s)| member_state(root, p, s) == Member::Alive)
    {
        std::thread::sleep(POLL / 5);
    }
}

/// Stop a game by SIGKILL, straight away (no SIGTERM, no grace: `opts.term_timeout` is not used).
///
/// * A Steam game (`group.steam_appid`): only the subtree of the reaper
///   `reaper SteamLaunch AppId=<appid>`, from a fresh look at `/proc`, children first. Never the
///   Steam client, its helpers, the wrapper that asked Steam, a scope or a cgroup. A second look
///   kills what the first pass missed (a process that forked meanwhile); the result says the group
///   is empty when that subtree is. A game whose reaper does not exist yet is refused
///   (cancel the launch in Steam instead). A Steam group with no appid is stopped like the others.
/// * Any other game: the members recorded in `group` and the stragglers still in the game's own
///   scope, the wrapper included; then the same again for what showed up meanwhile. The console,
///   Lutris and their ancestors survive (Lutris must record the playtime), and so does Steam.
///
/// * An app ([`RunningGame::is_app`]): asked first, see [`stop_app`].
///
/// Every PID is checked against its start time right before the signal. Refuses groups with
/// `can_stop == false` and a Steam game still in its launch phase (no reaper yet).
pub fn stop_group(group: &RunningGame, opts: &StopOptions) -> StopResult {
    let mut res = StopResult::default();
    // One stop per group at a time, whoever calls.
    let Some(_busy) = InFlight::enter(&group.uuid) else {
        res.refused = Some(ALREADY_STOPPING.into());
        return res;
    };
    if !group.can_stop {
        res.refused = Some("this game cannot be stopped from here".into());
        return res;
    }
    let me = std::process::id();
    let root = opts.proc_root.as_path();
    let uid = nix::unistd::getuid().as_raw();

    // A group without an appid (a Lutris game started from a Steam shortcut, its reaper above
    // Lutris) is stopped like any other: the wrapper group, never Lutris or what is above it.
    if let Some(appid) = group.steam_appid {
        let mut targets = tracker::steam_game_procs(root, uid, appid, me);
        if targets.is_empty() && group.steam == Some(tracker::SteamPhase::Launching) {
            // no reaper yet: nothing of the game exists to kill, and it would appear later
            res.refused = Some("Steam is still starting it: cancel the launch instead".into());
            return res;
        }
        // Kill the non-root members first, scanning again until only the root reapers are left:
        // once a root is dead its late forks are reparented to init and no scan finds them.
        let mut seen: Vec<(u32, u64)> = Vec::new();
        for _ in 0..4 {
            let pids: Vec<u32> = targets.iter().map(|t| t.0).collect();
            let mut inner: Vec<(u32, u64)> = targets
                .iter()
                .copied()
                .filter(|&(p, _)| {
                    procinfo::read_stat(root, p).is_some_and(|s| pids.contains(&s.ppid))
                })
                .collect();
            if inner.is_empty() {
                break;
            }
            for t in inner.iter_mut() {
                if let Some(s) = group.starts.get(&t.0) {
                    t.1 = *s;
                }
            }
            kill_all(root, &mut inner, &mut res);
            wait_gone(root, &inner);
            for t in &inner {
                if !seen.iter().any(|(q, _)| *q == t.0) {
                    seen.push(*t);
                }
            }
            targets = tracker::steam_game_procs(root, uid, appid, me);
        }
        // a start time recorded at discovery wins over the one just read: a pid that is another
        // process now is skipped by the guard
        for t in targets.iter_mut() {
            if let Some(s) = group.starts.get(&t.0) {
                t.1 = *s;
            }
        }
        kill_all(root, &mut targets, &mut res);
        wait_gone(root, &targets);
        // what the subtree gained meanwhile, once more
        let mut more = tracker::steam_game_procs(root, uid, appid, me);
        more.retain(|(p, _)| !targets.iter().any(|(q, _)| q == p));
        kill_all(root, &mut more, &mut res);
        wait_gone(root, &more);
        seen.extend(targets.iter().copied());
        seen.extend(more.iter().copied());
        // a process that outlived its reaper (reparented) still counts
        res.group_empty = tracker::steam_game_procs(root, uid, appid, me).is_empty()
            && !seen
                .iter()
                .any(|&(p, s)| member_state(root, p, s) == Member::Alive);
        return res;
    }

    if group.is_app() {
        return stop_app(group, opts, res);
    }

    let protected = tracker::protected_pids(root, me);
    let mut targets: Vec<(u32, u64)> = group
        .starts
        .iter()
        .filter(|(p, _)| **p > 1 && !protected.contains(p))
        .map(|(p, s)| (*p, *s))
        .collect();
    if targets.is_empty() {
        res.refused = Some("the group has no members".into());
        return res;
    }
    rescan(group, opts, &mut targets);
    kill_all(root, &mut targets, &mut res);
    wait_gone(root, &targets);
    // what the group started meanwhile, once more
    rescan(group, opts, &mut targets);
    kill_all(root, &mut targets, &mut res);
    wait_gone(root, &targets);
    res.group_empty = !targets
        .iter()
        .any(|&(p, s)| member_state(root, p, s) == Member::Alive);
    res
}

/// How long an app's browser gets to close after its SIGTERM before what is left is killed.
pub const APP_TERM_GRACE: Duration = Duration::from_secs(3);

/// The `cgroup.procs` file of the scope the browser main `main` moved itself into
/// (`app-org.chromium.Chromium-<main>.scope`: any `app-…-<main>.scope`), read from its
/// `/proc/<main>/cgroup`. `None` when it runs in no such scope (then it is in the console's own unit,
/// which is never swept).
fn app_scope_procs(main: u32, opts: &StopOptions) -> Option<PathBuf> {
    let text =
        std::fs::read_to_string(opts.proc_root.join(main.to_string()).join("cgroup")).ok()?;
    let path = text.lines().find_map(|l| l.strip_prefix("0::"))?;
    let unit = path.rsplit('/').next().unwrap_or("");
    let ours = unit.starts_with("app-") && unit.ends_with(&format!("-{main}.scope"));
    (ours && !path.contains("..")).then(|| {
        opts.cgroup_root
            .join(path.trim_start_matches('/'))
            .join("cgroup.procs")
    })
}

/// Stop an app ([`crate::apps`]): SIGTERM to its browser main process, so the browser closes its
/// profile cleanly and takes its children along; after [`APP_TERM_GRACE`], SIGKILL for whatever of
/// the group (a fresh scan by its key) or of the browser's own scope is still there. The console
/// and its ancestors are never signalled; every pid is checked against its start time first.
fn stop_app(group: &RunningGame, opts: &StopOptions, mut res: StopResult) -> StopResult {
    let root = opts.proc_root.as_path();
    let uid = nix::unistd::getuid().as_raw();
    let protected = tracker::protected_pids(root, std::process::id());
    let mut targets: Vec<(u32, u64)> = group
        .starts
        .iter()
        .filter(|(p, _)| **p > 1 && !protected.contains(p))
        .map(|(p, s)| (*p, *s))
        .collect();
    if targets.is_empty() {
        res.refused = Some("the group has no members".into());
        return res;
    }
    rescan(group, opts, &mut targets);
    let main = group.wrapper_pid;
    // read before the main is gone: its /proc entry names the scope
    let scope = app_scope_procs(main, opts);
    if let Some(&(_, s)) = targets.iter().find(|t| t.0 == main)
        && member_state(root, main, s) == Member::Alive
    {
        let pid = Pid::from_raw(main as i32);
        let _ = kill(pid, Signal::SIGCONT);
        if kill(pid, Signal::SIGTERM).is_ok() {
            res.terminated.push(main);
        }
    }
    let end = Instant::now() + APP_TERM_GRACE;
    while Instant::now() < end
        && targets
            .iter()
            .any(|&(p, s)| member_state(root, p, s) == Member::Alive)
    {
        std::thread::sleep(POLL);
    }
    // what did not close: the group as it is now, and the browser scope's stragglers
    rescan(group, opts, &mut targets);
    let strays: Vec<u32> = scope
        .and_then(|f| std::fs::read_to_string(f).ok())
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.trim().parse().ok())
        .collect();
    for p in strays {
        if p <= 1 || protected.contains(&p) || targets.iter().any(|(q, _)| *q == p) {
            continue;
        }
        if let Some(st) = procinfo::read_stat(root, p)
            && !st.is_dead()
            && procinfo::owned_by(root, p, uid)
        {
            targets.push((p, st.start));
        }
    }
    kill_all(root, &mut targets, &mut res);
    wait_gone(root, &targets);
    res.group_empty = !targets
        .iter()
        .any(|&(p, s)| member_state(root, p, s) == Member::Alive);
    res
}

/// True when `pid` still exists in `proc_root` with exactly `start_ticks` as start time.
/// This is the guard used before each signal. A zombie still counts as existing here
/// (the number is not free yet); [`stop_group`] treats zombies as gone.
pub fn same_process(proc_root: &Path, pid: u32, start_ticks: u64) -> bool {
    procinfo::read_stat(proc_root, pid).is_some_and(|st| st.start == start_ticks)
}

#[cfg(test)]
#[path = "stop_tests.rs"]
mod tests;
