//! Freezing or muting the running game while the guide (overlay) or the console is in front of it.
//!
//! Pure parts: [`Mode`], [`Gate`] (when to halt), [`halt_targets`] (which processes), [`anti_cheat`]
//! and [`parse_streams`] (the sound streams of those processes from `pactl -f json`). The
//! [`Halter`] does the work on a thread of its own: SIGSTOP and SIGCONT (each only after the start
//! time of the process was read again), and a soft mute (`softMute`, set with `pw-cli`) of the
//! streams. Never the stream's `mute`: WirePlumber stores that under the application's name and
//! gives it back at every later start, and a game that was quit while muted stayed silent for good.
//! What it froze or muted is
//! written to `frozen` in the runtime directory first, so [`recover`] can undo it after a crash.
//! What records the game ([`Witness`]) is told in between, so that a pause leaves no trace in a clip.
//! A volume that was chosen for the game while it stood still ([`crate::game_volume`]) is set when it goes on.
//! Only the game's own processes are touched: never Steam, the console and what it started
//! (the overlay), Lutris's wrapper, the reaper or the runtime's helpers.
//! SPDX-License-Identifier: GPL-3.0-only

use crate::game_volume::{self, OnTheirWay};
use crate::{limited, procinfo, tracker};
use nix::sys::signal::{Signal, kill};
use nix::unistd::Pid;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Once};
use std::time::{Duration, Instant};

/// What happens to the game while the guide or the console is in front.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    /// The game's processes are stopped (and muted).
    #[default]
    Pause,
    /// Its sound is muted, it keeps running.
    Mute,
    /// Nothing is done.
    Keep,
}

impl Mode {
    /// The name in `config.toml` (`pause`, `mute`, `keep`).
    pub fn name(self) -> &'static str {
        match self {
            Mode::Pause => "pause",
            Mode::Mute => "mute",
            Mode::Keep => "keep",
        }
    }
    /// The mode of a `config.toml` value; anything unknown is the default, Pause.
    pub fn parse(s: &str) -> Mode {
        Mode::named(s).unwrap_or_default()
    }
    /// The mode a word names; `None` when it is none of the three.
    pub fn named(s: &str) -> Option<Mode> {
        match s.trim().to_ascii_lowercase().as_str() {
            "pause" => Some(Mode::Pause),
            "mute" => Some(Mode::Mute),
            "keep" => Some(Mode::Keep),
            _ => None,
        }
    }
}

/// How often new streams of a muted game are looked for.
pub const RECHECK: Duration = Duration::from_secs(2);

// ---- when to halt (pure)

/// How long the game has to hold the front, without a break, before leaving it halts it. A window
/// of a starting game can take the focus and lose it again within a millisecond (Wine's launcher,
/// a splash): that is not the game in front, and halting it then froze it before its window came.
pub const MIN_FRONT: Duration = Duration::from_secs(3);

/// Decides when the game is halted. The game has to have been in front first: one that is still
/// starting (the console focused while the launch is on its way, or a blink of the focus away and
/// back) is never halted. In front means [`MIN_FRONT`] away from the console without a break, or
/// a deliberate leave ([`Gate::front`]: the guide opens, the console is asked for).
#[derive(Debug, Default)]
pub struct Gate {
    game: Option<String>,
    fronted: bool,
    /// since when the game is in front without a break
    since: Option<Instant>,
}

impl Gate {
    /// The state at `now`: `game` is the running game (its uuid), `away` is true while the guide or
    /// the console is in front. Returns true when the game has to be halted.
    pub fn update(&mut self, game: Option<&str>, away: bool, now: Instant) -> bool {
        if self.game.as_deref() != game {
            self.game = game.map(String::from);
            self.fronted = false;
            self.since = None;
        }
        if self.game.is_none() {
            return false;
        }
        if !away {
            self.since.get_or_insert(now);
        } else if let Some(t) = self.since.take()
            && now.saturating_duration_since(t) >= MIN_FRONT
        {
            self.fronted = true;
        }
        away && self.fronted
    }

    /// The game is known to be in front (the user leaves it on purpose: the guide over it, the
    /// console asked for): leaving it halts it at once.
    pub fn front(&mut self, game: Option<&str>, now: Instant) {
        self.update(game, false, now);
        self.fronted = self.game.is_some();
    }
}

// ---- which processes (pure over a proc root)

/// A process of the game: its pid and start time (`/proc/<pid>/stat`, field 22).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Target {
    /// Process id.
    pub pid: u32,
    /// Start time in clock ticks.
    pub start: u64,
}

/// Programs that belong to Steam, Lutris or the runtime around a game: never signalled.
fn helper(comm: &str) -> bool {
    tracker::steamish(comm)
        || comm == "reaper"
        || comm.starts_with("lutris")
        || comm.starts_with("pressure-vessel")
        || comm.starts_with("steam-runtime")
        || comm.starts_with("pv-")
}

/// The game's processes: `roots` (the game's window pids) and everything below them, read from
/// `proc_root` now. Not the console and its subtree (the overlay), not the processes the console
/// must never signal ([`tracker::protected_pids`]), not the helpers of [`helper`] (their children
/// are still the game's), not other users' processes and not zombies.
pub fn halt_targets(proc_root: &Path, roots: &[u32], me: u32) -> Vec<Target> {
    let uid = nix::unistd::getuid().as_raw();
    let mut stats = HashMap::new();
    let mut kids: HashMap<u32, Vec<u32>> = HashMap::new();
    for pid in procinfo::pids(proc_root) {
        if let Some(st) = procinfo::read_stat(proc_root, pid) {
            kids.entry(st.ppid).or_default().push(pid);
            stats.insert(pid, st);
        }
    }
    let protected = tracker::protected_pids(proc_root, me);
    let mut seen: HashSet<u32> = HashSet::new();
    let mut out = Vec::new();
    let mut todo: Vec<u32> = roots.to_vec();
    while let Some(p) = todo.pop() {
        if p <= 1 || p == me || !seen.insert(p) {
            continue;
        }
        let Some(st) = stats.get(&p) else { continue };
        todo.extend(kids.get(&p).into_iter().flatten().copied());
        if st.is_dead()
            || protected.contains(&p)
            || helper(&st.comm)
            || !procinfo::owned_by(proc_root, p, uid)
        {
            continue;
        }
        out.push(Target {
            pid: p,
            start: st.start,
        });
    }
    out.sort_by_key(|t| t.pid);
    out
}

/// Of `roots` (pid, start time as the tracker recorded it) the pids still the same process now:
/// a pid that died and was reused is no root. A root the tracker has no start time for (0) is kept.
pub fn same_roots(proc_root: &Path, roots: &[(u32, u64)]) -> Vec<u32> {
    roots
        .iter()
        .filter(|(p, start)| {
            *start == 0 || procinfo::read_stat(proc_root, *p).is_some_and(|s| s.start == *start)
        })
        .map(|r| r.0)
        .collect()
}

/// Does this command line belong to an anti-cheat? (Stopping such a game can get the account
/// banned, so it is only muted.)
pub fn is_anti_cheat(cmdline: &str) -> bool {
    let l = cmdline.to_ascii_lowercase();
    [
        "easyanticheat",
        "battleye",
        "beservice",
        "start_protected_game",
        "eac_launcher",
        "vgk",
        "mhyprot",
    ]
    .iter()
    .any(|k| l.contains(k))
}

/// True when one of the processes runs an anti-cheat.
pub fn anti_cheat(proc_root: &Path, targets: &[Target]) -> bool {
    targets.iter().any(|t| {
        is_anti_cheat(&procinfo::read_cmdline(proc_root, t.pid).join(" "))
            || procinfo::read_stat(proc_root, t.pid).is_some_and(|s| is_anti_cheat(&s.comm))
    })
}

/// The mode that is used for a game: Pause turns into Mute for an anti-cheat.
pub fn effective(mode: Mode, anti: bool) -> Mode {
    if mode == Mode::Pause && anti {
        Mode::Mute
    } else {
        mode
    }
}

// ---- sound streams (pure)

/// A playing stream of the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stream {
    /// The sink input's index.
    pub index: u32,
    /// Muted already (by the user or by another program): left alone.
    pub muted: bool,
    /// The stream's PipeWire node (`object.id`), which takes the soft mute.
    pub node: Option<u32>,
    /// Its process, when that sets the volume of the stream itself (a native client of PipeWire). `None`: the sound
    /// server does it for it (a client of its Pulse side).
    pub native: Option<u32>,
}

fn num(v: &serde_json::Value) -> Option<u64> {
    v.as_u64().or_else(|| v.as_str()?.trim().parse().ok())
}

/// The sink inputs of the processes `pids`, from the JSON of `pactl -f json list clients` and
/// `... list sink-inputs`: a stream belongs to a client whose `application.process.id` is one of the
/// pids, or has that property itself.
pub fn parse_streams(clients: &str, sink_inputs: &str, pids: &[u32]) -> Vec<Stream> {
    let (Ok(c), Ok(s)) = (
        serde_json::from_str::<serde_json::Value>(clients),
        serde_json::from_str::<serde_json::Value>(sink_inputs),
    ) else {
        return Vec::new();
    };
    let mine = |o: &serde_json::Value| {
        let p = u32::try_from(num(&o["properties"]["application.process.id"])?).ok()?;
        pids.contains(&p).then_some(p)
    };
    let clients: HashMap<u64, u32> = c
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|o| Some((num(&o["index"])?, mine(o)?)))
        .collect();
    s.as_array()
        .into_iter()
        .flatten()
        .filter_map(|o| {
            let of = num(&o["client"]).and_then(|c| clients.get(&c).copied());
            let pid = of.or_else(|| mine(o))?;
            let p = &o["properties"];
            Some(Stream {
                index: u32::try_from(num(&o["index"])?).ok()?,
                muted: o["mute"].as_bool().unwrap_or(false),
                node: num(&p["object.id"]).and_then(|n| u32::try_from(n).ok()),
                native: (p["client.api"] != "pipewire-pulse").then_some(pid),
            })
        })
        .collect()
}

/// `pactl` answers in milliseconds; more than this is no answer.
const PACTL_WAIT: Duration = Duration::from_secs(3);

fn pactl(args: &[&str]) -> Option<String> {
    let mut cmd = std::process::Command::new("pactl");
    let out = limited::output(cmd.args(args), PACTL_WAIT).ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

fn streams_of(pids: &[u32]) -> Option<Vec<Stream>> {
    let c = pactl(&["-f", "json", "list", "clients"])?;
    let s = pactl(&["-f", "json", "list", "sink-inputs"])?;
    Some(parse_streams(&c, &s, pids))
}

/// The stream's `mute`. Only to put back what an older run muted this way, and to re-apply the
/// stream's own value after a soft mute.
fn set_mute(index: u32, on: bool) {
    let _ = pactl(&[
        "set-sink-input-mute",
        &index.to_string(),
        if on { "1" } else { "0" },
    ]);
}

/// How long `pw-cli` may take. It waits for the client that owns the node: a native client that
/// stands still never answers (the change then applies when it goes on).
const PW_CLI_WAIT: Duration = Duration::from_millis(500);

/// The soft mute of a node: silent like a mute, shown nowhere, stored nowhere, gone with the stream.
fn soft_mute(node: u32, on: bool) {
    let props = format!("{{ softMute: {on} }}");
    let Ok(mut child) = std::process::Command::new("pw-cli")
        .args(["set-param", &node.to_string(), "Props", &props])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .inspect_err(|e| {
            static SAID: Once = Once::new();
            SAID.call_once(|| tracing::warn!("game halt: pw-cli: {e}; the sound is not muted"));
        })
    else {
        return;
    };
    let t = Instant::now();
    while matches!(child.try_wait(), Ok(None)) && t.elapsed() < PW_CLI_WAIT {
        std::thread::sleep(Duration::from_millis(2));
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// Take the soft mute off the sink inputs `indices` that are still there. Ending a soft mute leaves
/// the node at full soft volume, whatever the user's volume and mute say, until the stream's own
/// mute or volume is written again: so its own mute value is written back, unchanged.
fn soft_unmute(indices: &[u32]) {
    if indices.is_empty() {
        return;
    }
    let Some(list) = pactl(&["-f", "json", "list", "sink-inputs"]) else {
        return;
    };
    for (index, node, muted) in all_inputs(&list) {
        if indices.contains(&index) {
            soft_mute(node, false);
            set_mute(index, muted);
        }
    }
}

/// Mute again what is soft muted by the record in `dir`: for whoever writes a stream's volume (the
/// guide, which can be another process than the one that halted), as that ends the soft mute.
pub fn keep_muted(dir: &Path) {
    let (_, muted) = read_record(dir);
    if muted.is_empty() {
        return;
    }
    let Some(list) = pactl(&["-f", "json", "list", "sink-inputs"]) else {
        return;
    };
    for (index, node, users) in all_inputs(&list) {
        if muted.contains(&index) && !users {
            soft_mute(node, true);
            // the game was let go meanwhile: the record is cleared before the sound comes back
            if !read_record(dir).1.contains(&index) {
                soft_unmute(&[index]);
            }
        }
    }
}

/// `(index, node, muted)` of every sink input in `pactl -f json list sink-inputs`.
fn all_inputs(sink_inputs: &str) -> Vec<(u32, u32, bool)> {
    let Ok(s) = serde_json::from_str::<serde_json::Value>(sink_inputs) else {
        return Vec::new();
    };
    s.as_array()
        .into_iter()
        .flatten()
        .filter_map(|o| {
            Some((
                u32::try_from(num(&o["index"])?).ok()?,
                u32::try_from(num(&o["properties"]["object.id"])?).ok()?,
                o["mute"].as_bool().unwrap_or(false),
            ))
        })
        .collect()
}

// ---- the record of what was done (for a crash)

/// `frozen` in `dir`: lines `S <pid> <start>` for stopped processes, `Q <index>` for soft muted
/// streams, `U <index>` for those being unmuted: [`keep_muted`] leaves them alone, [`recover`] still
/// unmutes them (`M <index>`: muted with the stream's `mute` by an older run).
fn record_path(dir: &Path) -> PathBuf {
    dir.join("frozen")
}

fn write_record(dir: &Path, frozen: &[Target], muted: &[u32], unmuting: &[u32]) {
    let mut t = String::new();
    for f in frozen {
        t.push_str(&format!("S {} {}\n", f.pid, f.start));
    }
    for m in muted {
        t.push_str(&format!("Q {m}\n"));
    }
    for m in unmuting {
        t.push_str(&format!("U {m}\n"));
    }
    let p = record_path(dir);
    if t.is_empty() {
        let _ = std::fs::remove_file(&p);
    } else if let Err(e) = std::fs::write(&p, t) {
        tracing::warn!("game halt: {}: {e}", p.display());
    }
}

/// The record of what [`Halter`] did: what was stopped and what was muted.
pub fn read_record(dir: &Path) -> (Vec<Target>, Vec<u32>) {
    let text = std::fs::read_to_string(record_path(dir)).unwrap_or_default();
    let (mut frozen, mut muted) = (Vec::new(), Vec::new());
    for l in text.lines() {
        let mut w = l.split_whitespace();
        match (w.next(), w.next(), w.next()) {
            (Some("S"), Some(p), Some(s)) => {
                if let (Ok(pid), Ok(start)) = (p.parse(), s.parse()) {
                    frozen.push(Target { pid, start });
                }
            }
            (Some("Q"), Some(i), None) => muted.extend(i.parse::<u32>().ok()),
            _ => {}
        }
    }
    (frozen, muted)
}

/// The `<tag> <index>` lines of the record that [`read_record`] does not give.
fn read_tagged(dir: &Path, tag: &str) -> Vec<u32> {
    std::fs::read_to_string(record_path(dir))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.strip_prefix(tag)?.trim().parse().ok())
        .collect()
}

/// SIGCONT for every target that is still the same process (start time read again).
fn cont(proc_root: &Path, list: &[Target]) {
    for t in list {
        if procinfo::read_stat(proc_root, t.pid).is_some_and(|s| s.start == t.start && !s.is_dead())
        {
            let _ = kill(Pid::from_raw(t.pid as i32), Signal::SIGCONT);
        }
    }
}

/// Undo what an earlier run left in `dir`: SIGCONT the recorded processes whose start time still
/// matches, unmute the recorded streams, delete the record. For the start of the console, its end
/// and its panic hook.
pub fn recover(dir: &Path, proc_root: &Path, use_pactl: bool) {
    let (frozen, mut muted) = read_record(dir);
    muted.extend(read_tagged(dir, "U "));
    let hard = read_tagged(dir, "M ");
    let chosen = game_volume::take(dir, proc_root);
    if frozen.is_empty() && muted.is_empty() && hard.is_empty() {
        let _ = std::fs::remove_file(record_path(dir));
        return;
    }
    tracing::info!(
        "game halt: undoing {} stopped, {} muted",
        frozen.len(),
        muted.len() + hard.len()
    );
    let mut volumes = OnTheirWay::default();
    if use_pactl {
        volumes.ask(chosen);
        volumes.go_ahead();
    }
    cont(proc_root, &frozen);
    volumes.see_to_it();
    if use_pactl {
        soft_unmute(&muted);
        for m in hard {
            set_mute(m, false);
        }
    }
    let _ = std::fs::remove_file(record_path(dir));
}

/// The console's panic hook undoes the halt first and then runs the hook that was there.
pub fn thaw_on_panic(dir: PathBuf) {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |i| {
        recover(&dir, Path::new("/proc"), true);
        prev(i);
    }));
}

// ---- the worker

/// What records the game (or none). A clip shows nothing of a pause when the recording ends with the last
/// picture the game made and goes on with its very next one, so it is asked at two moments: the game stands
/// still already and the screen still shows it, and the screen shows it again and it still stands still. Both
/// calls wait for the answer (a fraction of a second).
pub trait Witness: Send {
    /// The game was stopped just now: record what it still had on its way, then nothing more. From the return
    /// on the screen can show something else.
    fn settle(&self);
    /// The game is about to go on: from the return on what it shows next is recorded.
    fn join(&self);
}

/// Nothing records the game.
pub fn no_witness() -> Box<dyn Witness> {
    struct Nobody;
    impl Witness for Nobody {
        fn settle(&self) {}
        fn join(&self) {}
    }
    Box::new(Nobody)
}

/// What the worker runs when it is done with something, on its own thread. It is given what was really done:
/// the game stands still, was only muted ([`effective`]), was left alone. The witness knows of a Pause only.
type Done = Box<dyn FnOnce(Mode) + Send>;

enum Msg {
    /// Halt, then run `done`.
    Halt {
        roots: Vec<u32>,
        mode: Mode,
        witness: Box<dyn Witness>,
        done: Done,
    },
    /// Resume, then run `done` with what the game was in: it runs and its sound is back.
    Resume {
        witness: Box<dyn Witness>,
        done: Done,
    },
    /// Resume, then tell the sender (the console is ending).
    Quit(Sender<()>),
}

/// Does the halting on its own thread; the calls return at once. A resume is always safe to send.
pub struct Halter {
    tx: Sender<Msg>,
    /// the console ends ([`Halter::quit`]): no game is stopped any more and no witness asked
    ending: Arc<AtomicBool>,
}

struct Work {
    dir: PathBuf,
    root: PathBuf,
    pactl: bool,
    me: u32,
    frozen: Vec<Target>,
    muted: Vec<u32>,
    mode: Option<Mode>,
    roots: Vec<u32>,
}

impl Work {
    fn halt(&mut self, roots: Vec<u32>, mode: Mode, witness: &dyn Witness, done: Done) {
        let mut targets = halt_targets(&self.root, &roots, self.me);
        let anti = anti_cheat(&self.root, &targets);
        let used = effective(mode, anti);
        if used != mode {
            tracing::info!("game halt: an anti-cheat is there, the game is muted, not stopped");
        }
        if self.mode == Some(Mode::Pause) && used == Mode::Pause {
            // stopped already: it stays so, and only what does not belong to it any more goes on
            let (stay, go): (Vec<Target>, Vec<Target>) =
                self.frozen.iter().partition(|f| targets.contains(f));
            cont(&self.root, &go);
            self.frozen = stay;
        } else {
            self.resume(None);
        }
        self.roots = roots;
        self.mode = Some(used);
        if used == Mode::Pause {
            // a process that forked meanwhile is stopped by the next pass
            for _ in 0..3 {
                let new: Vec<Target> = targets
                    .iter()
                    .filter(|t| !self.frozen.iter().any(|f| f.pid == t.pid))
                    .copied()
                    .collect();
                if new.is_empty() {
                    break;
                }
                self.frozen.extend(&new);
                write_record(&self.dir, &self.frozen, &self.muted, &[]);
                for t in &new {
                    if procinfo::read_stat(&self.root, t.pid)
                        .is_some_and(|s| s.start == t.start && !s.is_dead())
                    {
                        let _ = kill(Pid::from_raw(t.pid as i32), Signal::SIGSTOP);
                    }
                }
                targets = halt_targets(&self.root, &self.roots, self.me);
            }
            witness.settle();
        }
        done(used);
        if used == Mode::Pause {
            // a stopped process is silent once the sound server has played what it still had of it, which belongs to
            // the recording. Muted is only what could not be stopped
            // SIGSTOP takes effect a moment after kill() returns (under a millisecond as a rule):
            // wait for it, or nearly every process still reads as running
            let until = Instant::now() + Duration::from_millis(100);
            loop {
                targets.retain(|t| {
                    procinfo::read_stat(&self.root, t.pid)
                        .is_some_and(|s| s.start == t.start && s.state != 'T' && !s.is_dead())
                });
                if targets.is_empty() || Instant::now() >= until {
                    break;
                }
                std::thread::sleep(Duration::from_millis(1));
            }
        }
        if used != Mode::Keep && self.pactl && !targets.is_empty() {
            self.mute_new(&targets);
        }
    }

    /// Soft mute the streams of `targets`, again at every look: writing a stream's volume or mute, even
    /// the value it has, ends a soft mute, and nothing shows that it did. The user's muted ones are
    /// left alone.
    fn mute_new(&mut self, targets: &[Target]) {
        let pids: Vec<u32> = targets.iter().map(|t| t.pid).collect();
        let Some(list) = streams_of(&pids) else {
            static SAID: Once = Once::new();
            SAID.call_once(|| tracing::warn!("game halt: no answer from pactl, not muted"));
            return;
        };
        for s in list.iter().filter(|s| !s.muted) {
            let Some(node) = s.node else { continue };
            if !self.muted.contains(&s.index) {
                self.muted.push(s.index);
                write_record(&self.dir, &self.frozen, &self.muted, &[]);
            }
            soft_mute(node, true);
        }
    }

    /// The sound first, so that nothing of it is missing once the game goes on, and at the volume that was chosen
    /// meanwhile. Then the witness (none: whatever records is not waited for), and the game last.
    fn resume(&mut self, witness: Option<&dyn Witness>) -> Mode {
        let Some(mode) = self.mode.take() else {
            return Mode::Keep;
        };
        let muted = std::mem::take(&mut self.muted);
        // the record first: see keep_muted
        write_record(&self.dir, &self.frozen, &[], &muted);
        let mut volumes = OnTheirWay::default();
        if self.pactl {
            soft_unmute(&muted);
            volumes.ask(game_volume::take(&self.dir, &self.root));
        }
        if mode == Mode::Pause
            && let Some(w) = witness
        {
            w.join();
        }
        volumes.go_ahead();
        cont(&self.root, &self.frozen);
        if self.pactl {
            // one more, if it was chosen while the game was being let go
            volumes.ask(game_volume::take(&self.dir, &self.root));
        }
        self.frozen.clear();
        write_record(&self.dir, &[], &[], &[]);
        volumes.see_to_it();
        mode
    }

    /// While muted (not stopped): the game may open new streams.
    fn recheck(&mut self) {
        if self.mode == Some(Mode::Mute) && self.pactl {
            let targets = halt_targets(&self.root, &self.roots, self.me);
            self.mute_new(&targets);
        }
    }
}

impl Halter {
    /// Start the worker. `dir` holds the record, `proc_root` is `/proc` (or a fake tree), `me` the
    /// console's pid; `use_pactl` false never touches the sound (tests).
    pub fn start(dir: PathBuf, proc_root: PathBuf, me: u32, use_pactl: bool) -> Option<Halter> {
        let (tx, rx) = mpsc::channel::<Msg>();
        let ending = Arc::new(AtomicBool::new(false));
        let ends = ending.clone();
        let mut w = Work {
            dir,
            root: proc_root,
            pactl: use_pactl,
            me,
            frozen: Vec::new(),
            muted: Vec::new(),
            mode: None,
            roots: Vec::new(),
        };
        std::thread::Builder::new()
            .name("lco-game-halt".into())
            .spawn(move || {
                loop {
                    let wait = if w.mode == Some(Mode::Mute) {
                        RECHECK
                    } else {
                        Duration::from_secs(3600)
                    };
                    let msg = rx.recv_timeout(wait);
                    let ending = ends.load(Ordering::SeqCst);
                    match msg {
                        Ok(Msg::Halt { done, .. }) if ending => done(Mode::Keep),
                        Ok(Msg::Halt {
                            roots,
                            mode,
                            witness,
                            done,
                        }) => w.halt(roots, mode, &*witness, done),
                        Ok(Msg::Resume { witness, done }) => {
                            let was = w.resume((!ending).then_some(&*witness));
                            done(was);
                        }
                        Ok(Msg::Quit(done)) => {
                            w.resume(None);
                            let _ = done.send(());
                            return;
                        }
                        Err(RecvTimeoutError::Timeout) => w.recheck(),
                        Err(RecvTimeoutError::Disconnected) => {
                            w.resume(None);
                            return;
                        }
                    }
                }
            })
            .ok()?;
        Some(Halter { tx, ending })
    }

    /// Halt the game whose window pids are `roots`.
    pub fn halt(&self, roots: Vec<u32>, mode: Mode) {
        self.halt_then(roots, mode, no_witness(), |_| ());
    }

    /// [`Halter::halt`] with something that records the game; `done` runs on the worker's thread once the game
    /// stands still and that was told, with what was really done to the game (it never runs when the worker is
    /// gone).
    pub fn halt_then(
        &self,
        roots: Vec<u32>,
        mode: Mode,
        witness: Box<dyn Witness>,
        done: impl FnOnce(Mode) + Send + 'static,
    ) {
        let _ = self.tx.send(Msg::Halt {
            roots,
            mode,
            witness,
            done: Box::new(done),
        });
    }

    /// Let the game go again: its sound, then the processes.
    pub fn resume(&self) {
        self.resume_then(no_witness(), |_| ());
    }

    /// [`Halter::resume`] with something that records the game, which is waited for before the game goes on;
    /// `done` runs on the worker's thread once it does (at once when nothing was halted), with what the game was
    /// in ([`Mode::Keep`]: nothing was done to it). It never runs when the worker is gone.
    pub fn resume_then(&self, witness: Box<dyn Witness>, done: impl FnOnce(Mode) + Send + 'static) {
        let _ = self.tx.send(Msg::Resume {
            witness,
            done: Box::new(done),
        });
    }

    /// Resume and wait (at most `wait`) for it: the console ends. What was asked for before and is not done yet stops
    /// nothing more and asks no witness, so a recorder that does not answer holds this up once at the most.
    pub fn quit(&self, wait: Duration) {
        self.ending.store(true, Ordering::SeqCst);
        let (d, r) = mpsc::channel();
        if self.tx.send(Msg::Quit(d)).is_ok() {
            let _ = r.recv_timeout(wait);
        }
    }
}

#[cfg(test)]
#[path = "game_halt_tests.rs"]
mod tests;
