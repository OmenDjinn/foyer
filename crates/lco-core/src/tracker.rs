//! Finds running Lutris games by scanning `/proc` for `LUTRIS_GAME_UUID`.
//!
//! Lutris gives every game it launches a random `LUTRIS_GAME_UUID` and every child
//! inherits it. The tracker looks at processes of our own uid whose `comm` or cmdline is
//! `lutris-wrapper`, reads their `environ` (game token, name, directory, launch arguments: the
//! same data every second while a game runs, nothing else is kept) and groups by UUID. Children
//! are found through the ppid map from `/proc/<pid>/stat`; their `environ` is read only to look
//! for the `UMU_ID` marker that tells umu-run (not Steam) games apart. Whether a group was
//! started under Steam is decided by ancestry (Steam's own `comm`); on the way up, the `environ` of
//! each non-Steam ancestor whose `comm` or first command line words name `lutris` is read for the
//! console's launch mark (`LUTRIS_CONSOLE_LAUNCHED`, value `<pid>:<start time>` of the console),
//! because Lutris may run as `python3` (the user's runs as `python3 .../lutris-steamgrid`): the
//! `comm` alone does not decide. Other ancestors (shells, terminals, `systemd --user`) are not
//! read. Only the mark is looked at; nothing else of those environments is kept.
//!
//! Steam games are also found by their `reaper SteamLaunch AppId=<N> -- ...` process (Steam starts
//! one per game, whoever started Steam). A reaper is mapped to the wrapper group whose command is
//! `steam://rungameid/<N>`; one that belongs to no group (Steam was already running, so the
//! wrapper's job ended within seconds) becomes a game of its own (`steam-app-<N>`). The reaper's
//! subtree is the game as far as windows and stopping go; the Steam client, `steamwebhelper` and
//! the `srt-*` helpers are never part of it.
//!
//! Apps ([`crate::apps`]) are found by their browser's main process: `comm` `brave` (or `chrome`,
//! `chromium`) under a parent of another name, whose command line holds `--class=lco-app-<id>` and
//! no `--type=`. The group is that process and its descendants, keyed `app:<id>`, never a library
//! game. Only those mains' command lines are read; a browser of the user's own (no such `--class`)
//! is never part of anything.

use crate::library::Game;
use crate::procinfo::{self, Stat};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Environment variable Lutris sets on every game it starts (random uuid4).
pub const UUID_VAR: &str = "LUTRIS_GAME_UUID";
/// Variable umu (the Proton launcher Lutris uses) sets for every game it runs. umu also sets
/// `SteamAppId`, `SteamGameId` and `STEAM_COMPAT_*` for the game, so those variables say nothing
/// about Steam: a group with `UMU_ID` (or an `umu-run` member) is never a Steam launch.
pub const UMU_ENV_VAR: &str = "UMU_ID";
/// `comm` values of Steam's own processes above a group. The kernel cuts `comm` to 15 characters,
/// so the real `steam-launch-wrapper` shows up as `steam-launch-wr`; a full name is accepted too.
/// A group started below one of these (and not below the console itself) is Steam's.
pub const STEAM_ANCESTOR_COMMS: &[&str] = &["reaper", "steam-launch-wr", "steam"];
/// A Steam group that has shown no reaper for this long is not a launch in progress any more.
pub const STEAM_LAUNCH_STALE: Duration = Duration::from_secs(30 * 60);
/// A Steam group whose appid is unknown (no `steam://` in the command, no reaper) reads as
/// launching for this long (Lutris's own launch grace is 120 s), then as playing.
const STEAM_UNKNOWN_GRACE: Duration = Duration::from_secs(120);
/// A Steam group with no reaper whose game the Steam bridge has shown neither running nor in a game
/// action for this long is idle: the launch ended (cancelled at a prompt, the game quit before the
/// tracker saw its reaper, the console restarted while it played) and the wrapper lives on only
/// because Steam does. Only applies while the plugin beats.
pub const STEAM_BRIDGE_QUIET: Duration = Duration::from_secs(60);
/// The quiet time for a group the bridge has never shown busy: a Steam that is still starting
/// (login, Steam Guard, an update) beats before it shows the launch, so this waits longer.
pub const STEAM_BRIDGE_UNSEEN: Duration = Duration::from_secs(180);
/// After [`Tracker::poke`] the tracker polls at the busy interval for this long.
pub const POKE_BOOST: Duration = Duration::from_secs(25);

/// One running game group.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RunningGame {
    /// `LUTRIS_GAME_UUID`.
    pub uuid: String,
    /// Matched library id (`GAME_NAME` + `GAME_DIRECTORY`), `None` if no library game matches.
    pub game_id: Option<i64>,
    /// `GAME_NAME` from the environment.
    pub name: String,
    /// PID of the `lutris-wrapper` process (the group leader we signal first).
    pub wrapper_pid: u32,
    /// All PIDs of the group, wrapper included.
    pub pids: Vec<u32>,
    /// PID to process start time (clock ticks since boot, `/proc/<pid>/stat` field 22) as
    /// read at discovery. The PID-reuse guard of [`crate::stop`] compares against this.
    pub starts: BTreeMap<u32, u64>,
    /// True for every running game: [`crate::stop`] kills Steam games through their reaper subtree
    /// and the others through their group. Kept as a field for callers that grey Quit out.
    pub can_stop: bool,
    /// Steam's appid of the game (32 bit; a non-Steam shortcut's 64-bit id is shifted down), when
    /// known from the wrapper's `steam://rungameid/<N>` or from the game's reaper.
    pub steam_appid: Option<u32>,
    /// `Some` for Steam games (the group runs Steam, or it is a reaper's game): where it stands.
    pub steam: Option<SteamPhase>,
    /// PIDs whose windows are the game's: the reaper subtree of a Steam game, the group's PIDs
    /// otherwise. Never the Steam client, `steamwebhelper`, the `srt-*` helpers or Lutris itself.
    pub window_pids: Vec<i32>,
}

/// Where a Steam game stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SteamPhase {
    /// No reaper yet: Steam is starting, asking something (terms, shaders) or the game is loading.
    #[default]
    Launching,
    /// The game's reaper is running.
    Playing,
    /// The reaper was seen and is gone (or the launch never produced one for half an hour). Not a
    /// running game: see [`RunningGame::is_running`].
    Idle,
}

impl RunningGame {
    /// False for a Steam game in [`SteamPhase::Idle`] (its wrapper may live on with Steam itself).
    /// The tracker's events carry only running games; [`scan`] shows the idle ones too.
    pub fn is_running(&self) -> bool {
        self.steam != Some(SteamPhase::Idle)
    }

    /// The `<id>` of an app group (uuid `app:<id>`, see [`crate::apps`]); `None` for a game.
    pub fn app_id(&self) -> Option<&str> {
        crate::apps::id_of(&self.uuid)
    }

    /// True for an app group (YouTube and the like), false for a game.
    pub fn is_app(&self) -> bool {
        self.app_id().is_some()
    }

    /// How long it has been running: since the first of its processes began. `None` where that cannot be read.
    pub fn running_for(&self) -> Option<std::time::Duration> {
        self.running_for_in(Path::new("/proc"))
    }

    fn running_for_in(&self, proc_root: &Path) -> Option<std::time::Duration> {
        let first = *self.starts.values().min()?;
        let age = uptime_ticks(proc_root)?.checked_sub(first)?;
        Some(std::time::Duration::from_secs_f64(age as f64 / clk_tck()))
    }
}

/// What the tracker thread sends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrackerEvent {
    /// The set of running groups changed (also sent with an empty vec when the last one ends).
    Running(Vec<RunningGame>),
}

/// Tracker settings.
#[derive(Debug, Clone)]
pub struct TrackerConfig {
    /// Root of the proc filesystem; `/proc`, or a temp dir with a fake tree in tests.
    pub proc_root: PathBuf,
    /// Poll interval while something runs.
    pub busy_interval: Duration,
    /// Poll interval while idle.
    pub idle_interval: Duration,
    /// While nothing runs and nothing changes, the idle interval doubles per scan up to this cap
    /// (3 s, 6 s, 8 s ...), which cuts the idle wakeups. A poke, a library change or a running game
    /// resets it. `Duration::ZERO` = no backoff (tests).
    pub idle_max: Duration,
    /// Folder of the Steam bridge's `state.json` ([`crate::steam_bridge::dir`] in the console). While
    /// the plugin beats, a Steam group it shows no activity for is idle after [`STEAM_BRIDGE_QUIET`]
    /// ([`STEAM_BRIDGE_UNSEEN`] when it never showed it busy).
    /// `None` = no bridge (tests, and the default).
    pub steam_bridge: Option<PathBuf>,
}

impl Default for TrackerConfig {
    fn default() -> Self {
        TrackerConfig {
            proc_root: "/proc".into(),
            busy_interval: Duration::from_secs(1),
            idle_interval: Duration::from_secs(3),
            idle_max: Duration::from_secs(8),
            steam_bridge: None,
        }
    }
}

/// Handle of the tracker thread. Dropping it stops the thread.
#[derive(Debug)]
pub struct Tracker {
    ctl: Sender<Ctl>,
    thread: Option<JoinHandle<()>>,
    scans: Arc<AtomicU64>,
}

#[derive(Debug)]
enum Ctl {
    Games(Vec<Game>),
    Poke,
    Stop,
}

impl Tracker {
    /// Start the thread. It sends [`TrackerEvent::Running`] once at start and then
    /// whenever the set of groups (or their members) changes. It stops by itself when
    /// the receiver is dropped.
    pub fn spawn(cfg: TrackerConfig, games: Vec<Game>, tx: Sender<TrackerEvent>) -> Tracker {
        let (ctl, rx) = mpsc::channel::<Ctl>();
        let scans = Arc::new(AtomicU64::new(0));
        let counter = scans.clone();
        let thread = std::thread::Builder::new()
            .name("lco-tracker".into())
            .spawn(move || run(cfg, games, tx, rx, counter))
            .expect("spawn tracker thread");
        Tracker {
            ctl,
            thread: Some(thread),
            scans,
        }
    }

    /// How many scans have finished (tests wait on it instead of sleeping).
    pub fn scans(&self) -> u64 {
        self.scans.load(Ordering::SeqCst)
    }

    /// Replace the library used to map groups to game ids (call after a reload).
    pub fn set_games(&self, games: Vec<Game>) {
        let _ = self.ctl.send(Ctl::Games(games));
    }

    /// Scan right now and poll at the busy interval for [`POKE_BOOST`]. Call after a
    /// launch so "Launching" turns into "Running" without waiting for the idle interval.
    pub fn poke(&self) {
        let _ = self.ctl.send(Ctl::Poke);
    }

    /// Ask the thread to stop and join it.
    pub fn stop(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        let _ = self.ctl.send(Ctl::Stop);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Drop for Tracker {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// What one scan means for the reported list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// A group seems to have vanished for the first time: say nothing yet.
    Suspect,
    /// The list changed (or a vanished group stayed away on the second scan): report it.
    Send,
    /// Nothing to report.
    Keep,
}

/// The debounce as a pure function. `last` is the list reported before, `suspect` is true when
/// the previous scan already missed a group.
fn debounce(last: Option<&[RunningGame]>, found: &[RunningGame], suspect: bool) -> Step {
    let vanished = last.is_some_and(|l| l.iter().any(|g| !found.iter().any(|f| f.uuid == g.uuid)));
    if vanished && !suspect {
        Step::Suspect
    } else if last != Some(found) {
        Step::Send
    } else {
        Step::Keep
    }
}

fn run(
    cfg: TrackerConfig,
    mut games: Vec<Game>,
    tx: Sender<TrackerEvent>,
    rx: mpsc::Receiver<Ctl>,
    scans: Arc<AtomicU64>,
) {
    let uid = nix::unistd::getuid().as_raw();
    let mut last: Option<Vec<RunningGame>> = None; // what was reported
    let mut boost_until: Option<Instant> = None;
    let mut idle_now = cfg.idle_interval;
    let mut suspect = false;
    let mut seen_reaper: HashSet<String> = HashSet::new();
    let mut steam_busy: HashMap<String, Busy> = HashMap::new();
    loop {
        let mut found = scan(&cfg.proc_root, uid, &games);
        apply_seen(&mut found, &mut seen_reaper);
        let bridge = cfg
            .steam_bridge
            .as_deref()
            .filter(|_| found.iter().any(bridge_decides))
            .and_then(crate::steam_bridge::read_state)
            .filter(|s| crate::steam_bridge::alive(s, crate::steam_bridge::now_ms()));
        apply_bridge(&mut found, &mut steam_busy, bridge.as_ref(), Instant::now());
        for g in found.iter().filter(|g| !g.is_running()) {
            tracing::debug!("steam game {} ({}) is idle", g.name, g.uuid);
        }
        found.retain(RunningGame::is_running);
        // One scan that misses a group (its wrapper was mid-exec, or exited while we read /proc)
        // must not read as "the game ended": report a vanished group only on the second
        // consecutive scan that misses it. `last` keeps the group in the meantime, so the busy
        // interval applies and the confirmation comes quickly.
        match debounce(last.as_deref(), &found, suspect) {
            Step::Suspect => suspect = true,
            Step::Send => {
                suspect = false;
                if tx.send(TrackerEvent::Running(found.clone())).is_err() {
                    return;
                }
                last = Some(found);
            }
            Step::Keep => suspect = false,
        }
        scans.fetch_add(1, Ordering::SeqCst); // after the event: a test that sees the count sees it
        let busy = last.as_ref().is_some_and(|l| !l.is_empty())
            || boost_until.is_some_and(|t| Instant::now() < t);
        let interval = if busy {
            idle_now = cfg.idle_interval;
            cfg.busy_interval
        } else {
            let now = idle_now;
            idle_now = (idle_now * 2).min(cfg.idle_max.max(cfg.idle_interval));
            now
        };
        match rx.recv_timeout(interval) {
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) | Ok(Ctl::Stop) => return,
            Ok(Ctl::Games(g)) => {
                games = g;
                last = None; // re-map ids and send the result
                suspect = false;
                idle_now = cfg.idle_interval;
            }
            Ok(Ctl::Poke) => {
                boost_until = Some(Instant::now() + POKE_BOOST);
                idle_now = cfg.idle_interval;
            }
        }
    }
}

/// The scan cannot know that a reaper has come and gone: `seen` remembers the groups that had one.
/// A Steam group that is `Launching` again after that is `Idle`. Forgets groups that are gone.
fn apply_seen(found: &mut [RunningGame], seen: &mut HashSet<String>) {
    seen.retain(|u| found.iter().any(|g| &g.uuid == u));
    for g in found.iter_mut() {
        match g.steam {
            Some(SteamPhase::Playing) => {
                seen.insert(g.uuid.clone());
            }
            Some(SteamPhase::Launching) if seen.contains(&g.uuid) => {
                g.steam = Some(SteamPhase::Idle);
                g.window_pids.clear();
            }
            _ => {}
        }
    }
}

/// A Steam group the bridge can call idle: one with no reaper (`Launching`, or `Playing` only
/// because its appid is unknown and the launch grace is over).
fn bridge_decides(g: &RunningGame) -> bool {
    match g.steam {
        Some(SteamPhase::Launching) => true,
        Some(SteamPhase::Playing) => g.steam_appid.is_none(),
        _ => false,
    }
}

/// When the bridge (or a reaper) last showed a Steam group busy, and whether it ever did.
#[derive(Debug, Clone, Copy)]
struct Busy {
    last: Instant,
    seen: bool,
}

/// The reaper scan cannot tell a launch in progress from a launch that ended while the wrapper
/// lives on with Steam (a prompt cancelled, a game that quit before a scan saw its reaper, a console
/// restarted while it played). The Steam bridge can: `busy` keeps, per group, when the bridge last
/// showed its game running or in a game action (any game, when the appid is unknown); a group it
/// has shown nothing for during [`STEAM_BRIDGE_QUIET`] ([`STEAM_BRIDGE_UNSEEN`] when it never showed
/// it busy) is [`SteamPhase::Idle`]. A group starts busy when it first shows up, and stays busy
/// while the plugin is not beating (`state` `None`), so a dead bridge never ends a game. Forgets
/// groups that are gone.
fn apply_bridge(
    found: &mut [RunningGame],
    busy: &mut HashMap<String, Busy>,
    state: Option<&crate::steam_bridge::BridgeState>,
    now: Instant,
) {
    busy.retain(|u, _| found.iter().any(|g| &g.uuid == u));
    for g in found.iter_mut() {
        if g.steam.is_none() {
            continue;
        }
        let b = busy.entry(g.uuid.clone()).or_insert(Busy {
            last: now,
            seen: false,
        });
        if !bridge_decides(g) {
            // a reaper is the proof; the quiet time starts when it goes
            *b = Busy {
                last: now,
                seen: true,
            };
            continue;
        }
        let Some(s) = state else {
            b.last = now;
            continue;
        };
        let active = match g.steam_appid {
            Some(a) => s.running.contains(&a) || s.actions.iter().any(|x| x.appid == a),
            None => !s.running.is_empty() || !s.actions.is_empty(),
        };
        let quiet = if b.seen {
            STEAM_BRIDGE_QUIET
        } else {
            STEAM_BRIDGE_UNSEEN
        };
        if active {
            *b = Busy {
                last: now,
                seen: true,
            };
        } else if now.saturating_duration_since(b.last) >= quiet {
            g.steam = Some(SteamPhase::Idle);
            g.window_pids.clear();
        }
    }
}

type Env = BTreeMap<String, String>;

/// Is this process a `lutris-wrapper`? `comm` first (cheap); the interpreter case
/// (`python3 /usr/share/lutris/bin/lutris-wrapper ...`) needs the cmdline.
pub(crate) fn is_wrapper(proc_root: &Path, pid: u32, st: &Stat) -> bool {
    if st.comm.starts_with("lutris-wrapper") {
        return true;
    }
    if !(st.comm.starts_with("python") || st.comm.starts_with("lutris")) {
        return false;
    }
    procinfo::read_cmdline(proc_root, pid)
        .iter()
        .take(3)
        .any(|a| {
            a.rsplit('/')
                .next()
                .is_some_and(|b| b.starts_with("lutris-wrapper"))
        })
}

fn match_game<'a>(games: &'a [Game], name: &str, dir: &str) -> Option<&'a Game> {
    if name.is_empty() {
        return None;
    }
    let same: Vec<&Game> = games.iter().filter(|g| g.name == name).collect();
    if same.len() > 1
        && !dir.is_empty()
        && let Some(g) = same
            .iter()
            .find(|g| !g.directory.is_empty() && g.directory == dir)
    {
        return Some(g);
    }
    // Several games with this name and no directory match: do not guess, so the wrong
    // library entry is never shown as Running.
    if same.len() == 1 {
        same.first().copied()
    } else {
        None
    }
}

/// One synchronous scan of `proc_root` for uid `uid`: find the `lutris-wrapper`
/// processes of that user (by comm, then cmdline), read their `environ` (and the members'
/// for the `UMU_ID` marker), take their descendants through the ppid map, group by
/// `LUTRIS_GAME_UUID`. Groups come back oldest first. Pure over the real or a fake tree.
pub fn scan(proc_root: &Path, uid: u32, games: &[Game]) -> Vec<RunningGame> {
    scan_as(proc_root, uid, games, std::process::id())
}

/// [`scan`] for a console running as process `me` (injectable so tests can give the console a place
/// in a fake process tree). `me` and its ancestors are never taken as evidence of a Steam launch.
pub fn scan_as(proc_root: &Path, uid: u32, games: &[Game], me: u32) -> Vec<RunningGame> {
    scan_with(proc_root, uid, games, me, &crate::steam_names::app_name)
}

/// [`scan_as`] with the way a Steam game that is not in the library is named: `steam_name` gives
/// the name of an appid (Steam's own manifest), or none, and then the name is the neutral
/// [`crate::steam_names::FALLBACK_NAME`], never the appid.
pub fn scan_with(
    proc_root: &Path,
    uid: u32,
    games: &[Game],
    me: u32,
    steam_name: &dyn Fn(u32) -> Option<String>,
) -> Vec<RunningGame> {
    let mut stats: HashMap<u32, Stat> = HashMap::new();
    for pid in procinfo::pids(proc_root) {
        if let Some(st) = procinfo::read_stat(proc_root, pid) {
            stats.insert(pid, st);
        }
    }
    // wrappers of our uid, grouped by uuid
    let mut groups: BTreeMap<String, Vec<(u32, Env)>> = BTreeMap::new();
    // app id -> its oldest browser main process
    let mut app_mains: BTreeMap<String, u32> = BTreeMap::new();
    for (&pid, st) in &stats {
        if pid == me || st.is_dead() || !procinfo::owned_by(proc_root, pid, uid) {
            continue;
        }
        if is_app_main_candidate(&stats, st) {
            if let Some(id) = crate::apps::main_of(&procinfo::read_cmdline(proc_root, pid)) {
                let slot = app_mains.entry(id.to_owned()).or_insert(pid);
                if (st.start, pid) < (stats[slot].start, *slot) {
                    *slot = pid;
                }
            }
            continue;
        }
        if !is_wrapper(proc_root, pid, st) {
            continue;
        }
        let Some(env) = procinfo::read_environ(proc_root, pid) else {
            continue;
        };
        if let Some(u) = env.get(UUID_VAR).filter(|u| !u.is_empty()) {
            groups.entry(u.clone()).or_default().push((pid, env));
        }
    }
    let mut reapers = reapers_by_appid(proc_root, uid, &stats, me);
    if groups.is_empty() && reapers.is_empty() && app_mains.is_empty() {
        return Vec::new();
    }
    let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
    for (&pid, st) in &stats {
        children.entry(st.ppid).or_default().push(pid);
    }
    let excluded = excluded_pids(proc_root, &stats, me);
    drop_excluded(&mut reapers, &excluded);
    let uptime_ticks = uptime_ticks(proc_root);
    // reaper appids claimed by a group (they are not games of their own)
    let mut claimed: HashSet<u32> = HashSet::new();

    let mut out = Vec::new();
    for (uuid, mut wrappers) in groups {
        wrappers.sort_by_key(|(p, _)| (stats[p].start, *p));
        let (wrapper_pid, wenv) = (wrappers[0].0, wrappers[0].1.clone());
        // members: every wrapper of the uuid and all their descendants
        let mut members: Vec<u32> = Vec::new();
        let mut stack: Vec<u32> = wrappers.iter().map(|(p, _)| *p).collect();
        while let Some(p) = stack.pop() {
            if p == me || members.contains(&p) || stats.get(&p).is_none_or(|s| s.is_dead()) {
                continue;
            }
            members.push(p);
            stack.extend(children.get(&p).into_iter().flatten().copied());
        }
        members.sort_unstable();
        let name = wenv
            .get("GAME_NAME")
            .filter(|n| !n.is_empty())
            .cloned()
            .unwrap_or_else(|| stats[&wrapper_pid].comm.clone());
        let dir = wenv.get("GAME_DIRECTORY").map(String::as_str).unwrap_or("");
        let game = match_game(
            games,
            &wenv.get("GAME_NAME").cloned().unwrap_or_default(),
            dir,
        );

        let url_appid = wrappers
            .iter()
            .map(|(p, _)| *p)
            .chain(
                members
                    .iter()
                    .copied()
                    .filter(|p| stats.get(p).is_some_and(|s| carries_launch_url(&s.comm))),
            )
            .find_map(|p| steam_url_appid(&procinfo::read_cmdline(proc_root, p)));
        let steam = game.is_some_and(|g| g.runner == "steam")
            || looks_steam(
                proc_root,
                &wenv,
                &wrappers.iter().map(|(p, _)| *p).collect::<Vec<_>>(),
                &members,
                &stats,
                me,
                url_appid.is_some(),
            );
        let start = stats[&wrapper_pid].start;
        let age_ticks = uptime_ticks.map(|u| u.saturating_sub(start));
        let mut rg = RunningGame {
            uuid,
            game_id: game.map(|g| g.id),
            name,
            wrapper_pid,
            starts: members.iter().map(|p| (*p, stats[p].start)).collect(),
            pids: members,
            can_stop: true,
            steam_appid: None,
            steam: None,
            window_pids: Vec::new(),
        };
        if steam {
            // the appid: the launch URL, else the reaper of this group
            let member_reaper = rg
                .pids
                .iter()
                .find_map(|p| reapers.iter().find(|(_, r)| r.contains(p)).map(|(a, _)| *a));
            rg.steam_appid = url_appid.or(member_reaper);
            let roots = rg.steam_appid.and_then(|a| reapers.get(&a));
            if let Some(a) = rg.steam_appid {
                claimed.insert(a);
            }
            match roots {
                Some(roots) => {
                    let sub = game_subtree(&children, &stats, roots, &excluded);
                    for &p in &sub {
                        if !rg.starts.contains_key(&p) {
                            rg.pids.push(p);
                            rg.starts.insert(p, stats[&p].start);
                        }
                    }
                    rg.pids.sort_unstable();
                    rg.window_pids = sub.iter().map(|p| *p as i32).collect();
                    rg.steam = Some(SteamPhase::Playing);
                }
                None => {
                    let age = age_ticks.map(|t| Duration::from_secs_f64(t as f64 / clk_tck()));
                    rg.steam = Some(match (rg.steam_appid, age) {
                        (Some(_), Some(a)) if a > STEAM_LAUNCH_STALE => SteamPhase::Idle,
                        (None, Some(a)) if a > STEAM_UNKNOWN_GRACE => SteamPhase::Playing,
                        _ => SteamPhase::Launching,
                    });
                }
            }
        } else {
            // a reaper inside a non-Steam group (umu's) is part of that game
            for p in &rg.pids {
                for (a, roots) in &reapers {
                    if roots.contains(p) {
                        claimed.insert(*a);
                    }
                }
            }
            rg.window_pids = rg
                .pids
                .iter()
                .filter(|p| {
                    !excluded.contains(p)
                        && stats.get(p).is_some_and(|s| !steamish(&s.comm))
                        && !procinfo::cmdline_is_lutris(&procinfo::read_cmdline(proc_root, **p))
                })
                .map(|p| *p as i32)
                .collect();
        }
        out.push((start, rg));
    }
    // Steam games with no group: Steam was already running, so the wrapper that asked it had
    // nothing left to do. The reaper is the game.
    for (appid, roots) in &reapers {
        if claimed.contains(appid)
            || roots
                .iter()
                .any(|r| has_umu_ancestor(proc_root, &stats, *r))
        {
            continue;
        }
        let sub = game_subtree(&children, &stats, roots, &excluded);
        let Some(&first) = roots.iter().min_by_key(|r| (stats[r].start, **r)) else {
            continue;
        };
        let lib = games
            .iter()
            .find(|g| g.service == "steam" && g.service_id == appid.to_string());
        out.push((
            stats[&first].start,
            RunningGame {
                uuid: format!("steam-app-{appid}"),
                game_id: lib.map(|g| g.id),
                name: lib
                    .map(|g| g.name.clone())
                    .or_else(|| steam_name(*appid))
                    .unwrap_or_else(|| crate::steam_names::FALLBACK_NAME.to_string()),
                wrapper_pid: first,
                starts: sub.iter().map(|p| (*p, stats[p].start)).collect(),
                pids: sub.clone(),
                can_stop: true,
                steam_appid: Some(*appid),
                steam: Some(SteamPhase::Playing),
                window_pids: sub.iter().map(|p| *p as i32).collect(),
            },
        ));
    }
    // apps: the browser main and everything under it
    for (id, main) in app_mains {
        let mut members: Vec<u32> = Vec::new();
        let mut stack = vec![main];
        while let Some(p) = stack.pop() {
            if p == me || members.contains(&p) || stats.get(&p).is_none_or(|s| s.is_dead()) {
                continue;
            }
            members.push(p);
            stack.extend(children.get(&p).into_iter().flatten().copied());
        }
        members.sort_unstable();
        out.push((
            stats[&main].start,
            RunningGame {
                uuid: crate::apps::key(&id),
                game_id: None,
                name: crate::apps::find(&id)
                    .map(|a| a.label.to_owned())
                    .unwrap_or_else(|| id.clone()),
                wrapper_pid: main,
                starts: members.iter().map(|p| (*p, stats[p].start)).collect(),
                window_pids: members.iter().map(|p| *p as i32).collect(),
                pids: members,
                can_stop: true,
                steam_appid: None,
                steam: None,
            },
        ));
    }
    out.sort_by(|a, b| (a.0, &a.1.uuid).cmp(&(b.0, &b.1.uuid)));
    out.into_iter().map(|(_, g)| g).collect()
}

/// Could `st` be an app's browser main process? Its `comm` is one of
/// [`crate::apps::BROWSER_COMMS`] and its parent's is not (Chromium's zygote, renderers and GPU
/// process carry the browser's `comm` too, under the main), so only mains get their command line read.
fn is_app_main_candidate(stats: &HashMap<u32, Stat>, st: &Stat) -> bool {
    let browser = |c: &str| crate::apps::BROWSER_COMMS.contains(&c);
    browser(&st.comm) && !stats.get(&st.ppid).is_some_and(|p| browser(&p.comm))
}

/// Clock ticks per second (`sysconf(_SC_CLK_TCK)`, 100 on Linux in practice).
fn clk_tck() -> f64 {
    nix::unistd::sysconf(nix::unistd::SysconfVar::CLK_TCK)
        .ok()
        .flatten()
        .filter(|t| *t > 0)
        .unwrap_or(100) as f64
}

/// Ticks since boot from `<proc_root>/uptime`; `None` when it is not there (a fake tree).
fn uptime_ticks(proc_root: &Path) -> Option<u64> {
    let text = std::fs::read_to_string(proc_root.join("uptime")).ok()?;
    let secs: f64 = text.split_whitespace().next()?.parse().ok()?;
    Some((secs * clk_tck()) as u64)
}

/// `comm` of a Steam client process or one of its helpers. Never part of a game's windows or of
/// what a stop kills.
pub(crate) fn steamish(comm: &str) -> bool {
    comm == "steam" || comm.starts_with("steamwebhelper") || comm.starts_with("srt-")
}

/// The console, everything above it and the Lutris GUI (with its ancestors): never signalled and
/// never named as a game's window owner.
fn excluded_pids(proc_root: &Path, stats: &HashMap<u32, Stat>, me: u32) -> HashSet<u32> {
    let mut out = HashSet::new();
    let up = |out: &mut HashSet<u32>, from: u32| {
        let mut cur = Some(from);
        while let Some(p) = cur {
            if p == 0 || !out.insert(p) {
                break;
            }
            cur = stats.get(&p).map(|s| s.ppid);
        }
    };
    up(&mut out, me);
    for (&pid, st) in stats {
        // only the Python / lutris programs are worth a cmdline read
        if (st.comm.starts_with("python") || st.comm.starts_with("lutris"))
            && !st.comm.starts_with("lutris-wrapper")
            && procinfo::cmdline_is_lutris(&procinfo::read_cmdline(proc_root, pid))
        {
            up(&mut out, pid);
        }
    }
    out
}

/// The PIDs [`crate::stop`] never signals: the console (`me`), everything above it, the Lutris GUI
/// and everything above it. Looks at `proc_root` afresh.
pub(crate) fn protected_pids(proc_root: &Path, me: u32) -> HashSet<u32> {
    let mut stats: HashMap<u32, Stat> = HashMap::new();
    for pid in procinfo::pids(proc_root) {
        if let Some(st) = procinfo::read_stat(proc_root, pid) {
            stats.insert(pid, st);
        }
    }
    excluded_pids(proc_root, &stats, me)
}

/// The appid in `reaper SteamLaunch AppId=<N> -- ...`: the process is `reaper` (by `comm` or by
/// `argv[0]`), the arguments before the first `--` hold `SteamLaunch` and the exact token
/// `AppId=<digits>`, and no argument is `Install=1` (a game install, not a run).
fn reaper_appid(comm: &str, args: &[String]) -> Option<u32> {
    let argv0 = args.first().map(|a| a.rsplit('/').next().unwrap_or(a));
    if !(comm.starts_with("reaper") || argv0 == Some("reaper")) {
        return None;
    }
    if !args.iter().any(|a| a == "SteamLaunch") || args.iter().any(|a| a == "Install=1") {
        return None;
    }
    let end = args.iter().position(|a| a == "--").unwrap_or(args.len());
    args[..end]
        .iter()
        .find_map(|a| a.strip_prefix("AppId=")?.parse::<u32>().ok())
}

/// Root reaper PIDs per appid. A reaper under another reaper of the same appid is not a root.
fn reapers_by_appid(
    proc_root: &Path,
    uid: u32,
    stats: &HashMap<u32, Stat>,
    me: u32,
) -> BTreeMap<u32, Vec<u32>> {
    let mut all: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for (&pid, st) in stats {
        if pid == me || st.is_dead() || !procinfo::owned_by(proc_root, pid, uid) {
            continue;
        }
        // cheap test first: the cmdline of everything else is not parsed
        let raw =
            std::fs::read(proc_root.join(pid.to_string()).join("cmdline")).unwrap_or_default();
        if !raw.windows(11).any(|w| w == b"SteamLaunch") {
            continue;
        }
        if let Some(a) = reaper_appid(&st.comm, &procinfo::read_cmdline(proc_root, pid)) {
            all.entry(a).or_default().push(pid);
        }
    }
    for pids in all.values_mut() {
        let set: Vec<u32> = pids.clone();
        pids.retain(|p| {
            let mut cur = stats.get(p).map(|s| s.ppid);
            let mut depth = 0;
            while let Some(q) = cur {
                if q == 0 || depth > 64 {
                    break;
                }
                if set.contains(&q) {
                    return false;
                }
                depth += 1;
                cur = stats.get(&q).map(|s| s.ppid);
            }
            true
        });
        pids.sort_unstable();
    }
    all
}

/// A reaper above the console or above Lutris is Steam running a shortcut that starts Lutris (or the
/// console): not a game, and never to be killed with the Lutris that must survive.
fn drop_excluded(reapers: &mut BTreeMap<u32, Vec<u32>>, excluded: &HashSet<u32>) {
    for roots in reapers.values_mut() {
        roots.retain(|r| !excluded.contains(r));
    }
    reapers.retain(|_, r| !r.is_empty());
}

/// The processes of a Steam game: its root reapers and all their descendants, parents before
/// children (breadth first), without the Steam client and its helpers, the console, Lutris and
/// their ancestors. Dead processes are left out.
fn game_subtree(
    children: &HashMap<u32, Vec<u32>>,
    stats: &HashMap<u32, Stat>,
    roots: &[u32],
    excluded: &HashSet<u32>,
) -> Vec<u32> {
    let mut seen: Vec<u32> = Vec::new();
    let mut queue: std::collections::VecDeque<u32> = roots.iter().copied().collect();
    while let Some(p) = queue.pop_front() {
        if seen.contains(&p) || stats.get(&p).is_none_or(|s| s.is_dead()) {
            continue;
        }
        seen.push(p);
        let mut kids: Vec<u32> = children.get(&p).into_iter().flatten().copied().collect();
        kids.sort_unstable();
        queue.extend(kids);
    }
    seen.retain(|p| !excluded.contains(p) && stats.get(p).is_some_and(|s| !steamish(&s.comm)));
    seen
}

/// The live processes of the Steam game `appid` with their start times, parents before children:
/// the reaper `SteamLaunch AppId=<appid>` subtree of a fresh look at `proc_root`. What
/// [`crate::stop`] signals for a Steam game, and nothing else.
pub(crate) fn steam_game_procs(proc_root: &Path, uid: u32, appid: u32, me: u32) -> Vec<(u32, u64)> {
    let mut stats: HashMap<u32, Stat> = HashMap::new();
    for pid in procinfo::pids(proc_root) {
        if let Some(st) = procinfo::read_stat(proc_root, pid) {
            stats.insert(pid, st);
        }
    }
    let mut reapers = reapers_by_appid(proc_root, uid, &stats, me);
    if reapers.is_empty() {
        return Vec::new();
    }
    let excluded = excluded_pids(proc_root, &stats, me);
    drop_excluded(&mut reapers, &excluded);
    let Some(roots) = reapers.get(&appid) else {
        return Vec::new();
    };
    let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
    for (&pid, st) in &stats {
        children.entry(st.ppid).or_default().push(pid);
    }
    game_subtree(&children, &stats, roots, &excluded)
        .into_iter()
        .filter(|p| procinfo::owned_by(proc_root, *p, uid))
        .map(|p| (p, stats[&p].start))
        .collect()
}

/// Does an ancestor of `pid` run umu (a Proton game that umu starts has its own `reaper`, which is
/// the game's, not a Steam game's)?
fn has_umu_ancestor(proc_root: &Path, stats: &HashMap<u32, Stat>, pid: u32) -> bool {
    let mut cur = stats.get(&pid).map(|s| s.ppid);
    let mut depth = 0;
    while let Some(p) = cur {
        if p <= 1 || depth > 32 {
            return false;
        }
        let Some(st) = stats.get(&p) else {
            return false;
        };
        if st.comm.starts_with("umu")
            || ((st.comm.starts_with("python") || st.comm.starts_with("umu"))
                && procinfo::read_cmdline(proc_root, p)
                    .iter()
                    .take(3)
                    .any(|a| {
                        a.rsplit('/')
                            .next()
                            .is_some_and(|b| b == "umu-run" || b.starts_with("umu-run."))
                    }))
        {
            return true;
        }
        depth += 1;
        cur = Some(st.ppid);
    }
    false
}

/// Processes whose command line is worth reading for the launch URL of the game.
fn carries_launch_url(comm: &str) -> bool {
    matches!(comm, "steam" | "bash" | "sh" | "steam.sh")
}

/// The appid of the `steam://rungameid/<N>` (or `steam://run/<N>`, or `-applaunch <N>`) in a
/// command line. A 64-bit id (a non-Steam shortcut's) is shifted down to the 32-bit id the reaper
/// carries.
fn steam_url_appid(args: &[String]) -> Option<u32> {
    let norm = |n: u64| {
        if n > u32::MAX as u64 {
            Some((n >> 32) as u32)
        } else {
            Some(n as u32)
        }
    };
    for (i, a) in args.iter().enumerate() {
        let digits = |rest: &str| -> Option<u64> {
            let d: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            d.parse().ok()
        };
        if let Some(rest) = a
            .strip_prefix("steam://rungameid/")
            .or_else(|| a.strip_prefix("steam://run/"))
            && let Some(n) = digits(rest)
        {
            return norm(n);
        }
        if a == "-applaunch"
            && let Some(n) = args.get(i + 1).and_then(|n| digits(n))
        {
            return norm(n);
        }
    }
    None
}

/// Is this group a Steam launch (never stoppable by us)?
///
/// Not decided by environment variables: umu sets `SteamAppId` and `STEAM_COMPAT_*` for every
/// Proton game, Steam or not. Instead:
/// * `UMU_ID` in an environment, or an `umu-run` member, means "not Steam" and settles it;
/// * the Steam client binary (`steam`, `ubuntu12_32/steam`) among the members means Steam
///   (Lutris's steam runner starts it under the wrapper);
/// * a Steam process (`reaper`, `steam-launch-wr`, `steam`) ABOVE a wrapper means Steam started the
///   wrapper. The walk goes up from the wrapper's parent, so a `reaper` that umu starts inside the
///   group is not an ancestor, and it stops at the console itself and at everything above it (a
///   console started from Steam must not make every game unstoppable) and at the first `umu*`
///   process or `lutris` that carries [`crate::launch::LAUNCH_MARK`] (the console started it: an
///   old Lutris that an earlier console run left under Steam's reaper is not evidence). A `lutris`
///   without the mark may come from a Steam shortcut (the SteamGrid imports), so the walk goes on.
fn looks_steam(
    proc_root: &Path,
    wrapper_env: &BTreeMap<String, String>,
    wrappers: &[u32],
    members: &[u32],
    stats: &HashMap<u32, Stat>,
    me: u32,
    url_appid: bool,
) -> bool {
    let is_umu_cmd = |pid: u32| {
        procinfo::read_cmdline(proc_root, pid)
            .iter()
            .take(3)
            .any(|a| {
                a.rsplit('/')
                    .next()
                    .is_some_and(|b| b == "umu-run" || b.starts_with("umu-run."))
            })
    };
    if wrapper_env.contains_key(UMU_ENV_VAR) {
        return false;
    }
    let mut steam_member = false;
    for &m in members {
        if is_umu_cmd(m)
            || procinfo::read_environ(proc_root, m).is_some_and(|e| e.contains_key(UMU_ENV_VAR))
        {
            return false;
        }
        if is_steam_client(proc_root, m, stats) {
            steam_member = true;
        }
    }
    if steam_member || url_appid {
        return true;
    }
    // the console and everything above it is not evidence about this group
    let mut mine: Vec<u32> = vec![me];
    let mut cur = stats.get(&me).map(|s| s.ppid);
    while let Some(p) = cur {
        if p == 0 || mine.contains(&p) {
            break;
        }
        mine.push(p);
        cur = stats.get(&p).map(|s| s.ppid);
    }
    for &w in wrappers {
        let mut seen = vec![w];
        let mut cur = stats.get(&w).map(|s| s.ppid);
        while let Some(p) = cur {
            if p == 0 || p == 1 || seen.contains(&p) || mine.contains(&p) {
                break;
            }
            seen.push(p);
            let Some(st) = stats.get(&p) else { break };
            if is_steam_comm(&st.comm) {
                return true;
            }
            // A Lutris process that THIS console started (its environment carries the launch mark
            // of a live console) says nothing about Steam: an old one that an earlier console run
            // left under Steam's reaper is ours to stop. A Lutris without the mark may have been
            // started by a Steam shortcut (the game counts as Steam's: it is tagged `steam`, and
            // Stop kills only the reaper subtree of its appid, or the wrapper group when no appid
            // is known; see `stop::stop_group`), so the walk goes on up to Steam. The mark is read from the environment of every ancestor, never
            // decided by `comm`: the user's Lutris runs as `python3 .../lutris-steamgrid`
            // (r21-TP-1). An `umu*` process is never Steam's own.
            if st.comm.starts_with("umu")
                || (lutris_like(proc_root, p, &st.comm)
                    && has_console_mark(proc_root, p, stats, me))
            {
                break;
            }
            cur = Some(st.ppid);
        }
    }
    false
}

/// Could this ancestor be Lutris? Its `comm` or one of its first four command line words names
/// `lutris` (the user's runs as `python3 .../lutris-steamgrid`, whose comm is `python3`). Only
/// such a process has its environment read for the mark: the shells, terminals and `systemd --user`
/// further up are not read (SIDE-env-reads).
fn lutris_like(proc_root: &Path, pid: u32, comm: &str) -> bool {
    comm.to_ascii_lowercase().contains("lutris")
        || procinfo::read_cmdline(proc_root, pid)
            .iter()
            .take(4)
            .any(|a| a.to_ascii_lowercase().contains("lutris"))
}

/// Does the environment of `pid` carry the launch mark of a live console (r21-TP-5)? The value is
/// `<console pid>:<its start time>` ([`crate::launch::mark_value`]); it counts when that process
/// is alive with that start time and is this console (`me`) or a `lutris-console` process. The
/// mark is inherited by everything Lutris starts, so an old value of a console that is gone, or a
/// bare `1`, proves nothing.
fn has_console_mark(proc_root: &Path, pid: u32, stats: &HashMap<u32, Stat>, me: u32) -> bool {
    let Some(env) = procinfo::read_environ(proc_root, pid) else {
        return false;
    };
    let Some(v) = env.get(crate::launch::LAUNCH_MARK) else {
        return false;
    };
    let Some((cp, cs)) = v
        .split_once(':')
        .and_then(|(a, b)| Some((a.parse::<u32>().ok()?, b.parse::<u64>().ok()?)))
    else {
        return false;
    };
    stats.get(&cp).is_some_and(|c| {
        !c.is_dead() && (cs == 0 || c.start == cs) && (cp == me || c.comm == "lutris-console")
    })
}

/// `comm` of a Steam process. `steam` must match exactly (not `steamwebhelper` etc. children of
/// other things, and not a game that happens to be called steam-something).
fn is_steam_comm(comm: &str) -> bool {
    STEAM_ANCESTOR_COMMS.iter().any(|c| match *c {
        "steam" => comm == "steam",
        c => comm.starts_with(c),
    })
}

/// The Steam client itself: comm `steam`, or a command line whose program is `steam`, `steam.sh`
/// or `.../ubuntu12_32/steam`.
fn is_steam_client(proc_root: &Path, pid: u32, stats: &HashMap<u32, Stat>) -> bool {
    if stats.get(&pid).is_some_and(|s| s.comm == "steam") {
        return true;
    }
    procinfo::read_cmdline(proc_root, pid)
        .iter()
        .take(2)
        .any(|a| {
            let base = a.rsplit('/').next().unwrap_or("");
            base == "steam" || base == "steam.sh"
        })
}

#[cfg(test)]
pub(crate) mod fake {
    //! A fake `/proc` tree for tests.
    use std::collections::BTreeMap;
    use std::path::Path;

    /// Fake pids start high so they never collide with the test process.
    pub const BASE: u32 = 3_000_000;

    #[allow(clippy::too_many_arguments)]
    pub fn add_proc(
        root: &Path,
        pid: u32,
        comm: &str,
        ppid: u32,
        start: u64,
        env: &[(&str, &str)],
        cmdline: &[&str],
        state: &str,
    ) {
        let d = root.join(pid.to_string());
        std::fs::create_dir_all(&d).unwrap();
        let zeros = vec!["0"; 17].join(" ");
        std::fs::write(
            d.join("stat"),
            format!("{pid} ({comm}) {state} {ppid} {zeros} {start} 0 0\n"),
        )
        .unwrap();
        let env: BTreeMap<_, _> = env.iter().copied().collect();
        let mut raw = Vec::new();
        for (k, v) in env {
            raw.extend_from_slice(format!("{k}={v}").as_bytes());
            raw.push(0);
        }
        std::fs::write(d.join("environ"), raw).unwrap();
        let mut c = Vec::new();
        for a in cmdline {
            c.extend_from_slice(a.as_bytes());
            c.push(0);
        }
        std::fs::write(d.join("cmdline"), c).unwrap();
    }

    pub fn root() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }
}

#[cfg(test)]
mod tests;
