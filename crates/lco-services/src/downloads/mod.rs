//! The console's download manager (Theme API 1.30): a thread that owns the talk with aria2 (`rpc`), starts the engine
//! when none runs (`engine`) and keeps the console's own records of what it added, in a file between runs. The host
//! sends it [`Cmd`]s and gets a [`Snapshot`] back whenever something changed, on the manager's thread (the host posts
//! it to its own). Downloads another program added to the same aria2 (Varia's) are left alone and never listed.
//! SPDX-License-Identifier: GPL-3.0-only

mod again;
pub mod engine;
mod left;
pub mod rpc;

pub use again::Patience;
use again::Trouble;

use engine::{Key, Probe};
use lco_core::downloads::{self as dl, Record, State};
use rpc::{Rpc, RpcError};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The two settings and the folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub simultaneous: u32,
    pub speed_kbps: u32,
    /// where files go (`~/Downloads/Foyer`)
    pub folder: PathBuf,
}

/// One download to add.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AddRequest {
    pub url: String,
    /// the name shown (the mod's, the file's); "" = the file's name once the engine knows it
    pub name: String,
    /// one line about where it comes from or belongs; may be empty
    pub detail: String,
    /// a folder under the download folder (a game's name); "" = the download folder itself
    pub sub_dir: String,
    /// the file name to save as; "" = what the server or the url says
    pub file_name: String,
    /// extra request headers, "Name: value"
    pub headers: Vec<String>,
    /// the key of a picture for it; "" for none
    pub art: String,
    /// extension protocol 1.2: the extension the file is fetched for (its id); "" for the console's own
    pub owner: String,
    /// a full path to save into instead (a game's Mods folder on the game's own disk); empty = `sub_dir` decides
    pub dir: PathBuf,
    /// a file of Nexus Mods: its address runs out, the host is asked for a new one then (`Record::wants_link`)
    pub nexus: Option<dl::NexusFile>,
}

/// What the host asks of the manager.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cmd {
    Add(AddRequest),
    Pause(String),
    Resume(String),
    /// stop one under way and delete what it got
    Cancel(String),
    /// forget a finished one (the file stays)
    Remove(String),
    /// a failed one again, in its own row and from what is there
    Retry(String),
    /// a new address for a file of Nexus Mods, and the unix time it works until; the download goes on with it
    Link {
        id: String,
        url: String,
        expires: i64,
    },
    /// there is none, and why; `later`: ask again in a while
    NoLink {
        id: String,
        words: String,
        later: bool,
    },
    PauseAll,
    ResumeAll,
    /// forget every finished one
    ClearDone,
    Settings(Settings),
    /// look at the engine now (the page opened)
    Refresh,
    /// another aria2c is used from now on. One that runs goes on until it has nothing to do
    OtherEngine,
    Quit,
}

/// How the engine stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EngineState {
    /// not looked at yet, or stopped on purpose (it starts again with the next download)
    #[default]
    Idle,
    /// no aria2c binary and nothing listening
    NotFound,
    Starting,
    Ok,
    /// it was started and did not answer, or it went away
    Failed,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Engine {
    pub state: EngineState,
    pub version: String,
    /// the console attached to an aria2 that was already there (Varia's, or one left running)
    pub shared: bool,
    /// the console started this one
    pub ours: bool,
    /// the file of the one this run started, or tried to; `None`: it was there already
    pub program: Option<PathBuf>,
    /// why it is not ok, in words; "" when it is
    pub note: String,
}

/// Everything the host shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub engine: Engine,
    pub records: Vec<Record>,
    pub paused_all: bool,
}

/// The handle the host keeps: dropping it ends the thread (it stops an idle engine of its own first).
pub struct Manager {
    tx: Sender<Cmd>,
    join: Option<std::thread::JoinHandle<()>>,
}

impl Manager {
    /// Start the thread. `registry` is the file the console's records are kept in. `on_change` runs on the manager's
    /// thread with every changed snapshot. `goes_on`: what the last run left unfinished goes on (not in a trial run:
    /// these are the user's).
    pub fn start(
        settings: Settings,
        registry: PathBuf,
        goes_on: bool,
        on_change: Box<dyn Fn(Snapshot) + Send>,
    ) -> Manager {
        Manager::start_with(
            settings,
            registry,
            Rpc::new(dl::PORT),
            None,
            goes_on,
            Patience::default(),
            on_change,
        )
    }

    /// The same with another place to look for somebody else's aria2 (`others`), and its own started from `bin` when
    /// given (tests); `None` = the engine the console finds.
    pub fn start_on(
        settings: Settings,
        registry: PathBuf,
        others: Rpc,
        bin: Option<PathBuf>,
        on_change: Box<dyn Fn(Snapshot) + Send>,
    ) -> Manager {
        let patience = Patience::default();
        Manager::start_with(settings, registry, others, bin, true, patience, on_change)
    }

    pub fn start_with(
        settings: Settings,
        registry: PathBuf,
        others: Rpc,
        bin: Option<PathBuf>,
        goes_on: bool,
        patience: Patience,
        on_change: Box<dyn Fn(Snapshot) + Send>,
    ) -> Manager {
        let (tx, rx) = mpsc::channel();
        let join = std::thread::Builder::new()
            .name("lco-downloads".into())
            .spawn(move || {
                let mut w = Worker::new(settings, registry, others, bin, on_change);
                (w.goes_on, w.patience) = (goes_on, patience);
                w.key = key_beside(&w.registry, goes_on);
                w.run(rx)
            })
            .ok();
        Manager { tx, join }
    }

    pub fn send(&self, c: Cmd) {
        let _ = self.tx.send(c);
    }
}

impl Drop for Manager {
    fn drop(&mut self) {
        let _ = self.tx.send(Cmd::Quit);
        if let Some(j) = self.join.take() {
            // the thread stops an idle engine of its own on the way out; a slow call must not hold the console
            let end = Instant::now() + Duration::from_secs(2);
            while !j.is_finished() && Instant::now() < end {
                std::thread::sleep(Duration::from_millis(20));
            }
            if j.is_finished() {
                let _ = j.join();
            }
        }
    }
}

/// aria2's download states.
fn state_of(status: &str, was: State) -> State {
    match status {
        "active" => State::Active,
        "waiting" => State::Waiting,
        "paused" => State::Paused,
        "complete" => State::Done,
        "error" | "removed" => State::Failed,
        _ => was,
    }
}

fn num(v: &Value, key: &str) -> u64 {
    v.get(key)
        .and_then(|x| {
            x.as_str()
                .and_then(|s| s.parse().ok())
                .or_else(|| x.as_u64())
        })
        .unwrap_or(0)
}

fn text(v: &Value, key: &str) -> String {
    v.get(key).and_then(Value::as_str).unwrap_or("").to_string()
}

fn now_s() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// The keys `tellStatus` is asked for.
const KEYS: [&str; 9] = [
    "gid",
    "status",
    "totalLength",
    "completedLength",
    "downloadSpeed",
    "errorCode",
    "errorMessage",
    "files",
    "dir",
];

/// Put what aria2 says into a record. True when something changed.
pub fn apply_status(r: &mut Record, st: &Value) -> bool {
    let before = r.clone();
    let status = text(st, "status");
    let was = r.state;
    r.state = state_of(&status, was);
    r.total = num(st, "totalLength");
    r.done = num(st, "completedLength");
    r.speed = if r.state == State::Active {
        num(st, "downloadSpeed")
    } else {
        0
    };
    if let Some(p) = st
        .get("files")
        .and_then(Value::as_array)
        .and_then(|a| a.first())
        .map(|f| text(f, "path"))
        .filter(|p| !p.is_empty())
    {
        r.path = p;
        if r.name.is_empty()
            && let Some(n) = Path::new(&r.path).file_name()
        {
            r.name = n.to_string_lossy().into_owned();
        }
    }
    if r.state == State::Failed {
        let code = text(st, "errorCode");
        r.error = if status == "removed" {
            "it was removed from the engine".into()
        } else {
            dl::error_words(&code, &text(st, "errorMessage"))
        };
    } else {
        r.error.clear();
    }
    if r.state.finished() && r.finished_at == 0 {
        r.finished_at = now_s();
    }
    if !r.state.finished() {
        r.finished_at = 0;
    }
    *r != before
}

/// The options of an `addUri`. The others hold for whatever engine it goes to, Varia's too: a file that is there is
/// never written into (without `continue`, only its own notes make the engine go on with one), one that is not whole yet
/// says so in its name (`left`), and the engine gives up on a server after five tries. The waiting is the manager's (`again`): left to try for ever, aria2 1.37 asks a server that
/// refuses it without any pause, a whole processor core long.
pub fn add_options(req: &AddRequest, folder: &Path) -> (PathBuf, Value) {
    let dir = if req.dir.is_absolute() {
        req.dir.clone()
    } else if req.sub_dir.is_empty() {
        folder.to_path_buf()
    } else {
        folder.join(dl::safe_name(&req.sub_dir))
    };
    let mut o = json!({
        "dir": dir.to_string_lossy(),
        "continue": "false",
        "allow-overwrite": "false",
        "auto-file-renaming": "true",
        "retry-wait": "3",
        "max-tries": "5",
        "incomplete-suffix": left::PART,
    });
    if !req.file_name.is_empty() {
        o["out"] = json!(dl::safe_name(&req.file_name));
    }
    if !req.headers.is_empty() {
        o["header"] = json!(req.headers);
    }
    (dir, o)
}

/// Where the key of the console's own engine lies: beside the records. A trial run has one of its own, the other is the
/// user's.
pub fn key_beside(registry: &Path, goes_on: bool) -> PathBuf {
    registry.with_file_name(if goes_on {
        "engine.conf"
    } else {
        "engine-trial.conf"
    })
}

struct Worker {
    settings: Settings,
    registry: PathBuf,
    /// the engine in use
    rpc: Rpc,
    /// where another program's engine is looked for
    others: Rpc,
    /// the file with the key of the console's own
    key: PathBuf,
    /// where another program's engine said that it keeps its progress
    their_state: Option<PathBuf>,
    /// the engine binary to start, when not the one the console finds
    bin: Option<PathBuf>,
    on_change: Box<dyn Fn(Snapshot) + Send>,
    engine: Engine,
    child: Option<std::process::Child>,
    records: Vec<Record>,
    /// what each record was asked with (to retry it)
    requests: Vec<(String, AddRequest)>,
    /// when the list was last written down while bytes came
    saved: Instant,
    paused_all: bool,
    last_sent: Option<Snapshot>,
    /// since when nothing of the console's was under way
    idle_since: Option<Instant>,
    goes_on: bool,
    patience: Patience,
    /// the engine was told to pause these and does not say yet that it did
    to_pause: HashSet<String>,
    /// the ones that do not get anywhere, by id (`again`)
    trouble: HashMap<String, Trouble>,
    /// since when one that is under way got nothing
    quiet: HashMap<String, Instant>,
    online: bool,
    /// when the waiting ones were last looked at
    looked: Instant,
    /// the run of the engine the records were last found in: another one knows none of them
    session: String,
}

/// How long an idle engine of the console's own is kept before it is stopped.
const IDLE_STOP: Duration = Duration::from_secs(60);
/// How long a started engine may take to answer.
const START_LIMIT: Duration = Duration::from_secs(8);
/// How long an engine that is there but does not answer is waited for.
const BUSY_LIMIT: Duration = Duration::from_secs(5);
/// How often the list is written down when only bytes came.
const SAVE_EVERY: Duration = Duration::from_secs(10);

/// The version of the engine at `rpc`. A busy one is there and is waited for: without its answer it would be taken for
/// none, and a second one be started beside it.
fn answers(rpc: &Rpc) -> Option<String> {
    let end = Instant::now() + BUSY_LIMIT;
    let mut limit = Duration::from_millis(600);
    loop {
        match engine::probe_for(rpc, limit) {
            Probe::Answered(v) => return Some(v),
            Probe::Busy if Instant::now() < end => limit = Duration::from_millis(1500),
            _ => return None,
        }
    }
}

impl Worker {
    fn new(
        settings: Settings,
        registry: PathBuf,
        others: Rpc,
        bin: Option<PathBuf>,
        on_change: Box<dyn Fn(Snapshot) + Send>,
    ) -> Worker {
        let (records, requests) = load(&registry);
        Worker {
            settings,
            key: key_beside(&registry, true),
            their_state: None,
            registry,
            rpc: others.clone(),
            others,
            bin,
            on_change,
            engine: Engine::default(),
            child: None,
            records,
            requests,
            paused_all: false,
            last_sent: None,
            idle_since: None,
            goes_on: true,
            patience: Patience::default(),
            trouble: HashMap::new(),
            quiet: HashMap::new(),
            online: true,
            looked: Instant::now(),
            session: String::new(),
            saved: Instant::now(),
            to_pause: HashSet::new(),
        }
    }

    fn run(mut self, rx: Receiver<Cmd>) {
        // an engine that already runs (Varia's, or the last run's) is attached to at once: the blade says so, and what the
        // last run left is asked about. What it does not know goes on where it was.
        if self.records.iter().any(|r| !r.state.finished()) {
            // as it was, first: the host sees what changes from here on
            for r in &mut self.records {
                (r.wants_link, r.speed) = (false, 0);
                r.hold.clear();
            }
            self.emit();
            self.attach_only();
            match self.engine.state {
                EngineState::Ok if self.goes_on => self.poll(),
                _ => self.loosen_all(Duration::ZERO, ""),
            }
        } else {
            self.attach_only();
        }
        self.emit();
        loop {
            let wait = self.wait();
            match rx.recv_timeout(wait) {
                Ok(Cmd::Quit) => break,
                Ok(c) => self.handle(c),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            self.poll();
            self.go_on();
            self.idle_check();
            self.emit();
        }
        self.take_back_resting();
        self.stop_if_idle(true);
    }

    /// How long to sleep between polls.
    fn wait(&self) -> Duration {
        let moving = self
            .records
            .iter()
            .any(|r| matches!(r.state, State::Active | State::Waiting));
        match self.engine.state {
            _ if self.waits() => Duration::from_millis(1000),
            EngineState::Ok if moving => Duration::from_millis(1000),
            EngineState::Ok => Duration::from_millis(5000),
            EngineState::Starting => Duration::from_millis(500),
            _ => Duration::from_secs(30),
        }
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            engine: self.engine.clone(),
            records: self.records.clone(),
            paused_all: self.paused_all,
        }
    }

    fn emit(&mut self) {
        let s = self.snapshot();
        if self.last_sent.as_ref() != Some(&s) {
            (self.on_change)(s.clone());
            self.last_sent = Some(s);
        }
    }

    /// A trial run writes nothing down: the list is the user's.
    fn save(&self) {
        if self.goes_on {
            save(&self.registry, &self.records, &self.requests);
        }
    }

    // ---- the engine

    /// Attach to an aria2 that already answers; nothing is started. The console's own comes first: one a run that ended
    /// has left (it is stopped once idle, as any of ours). One on Varia's port is Varia's and keeps its own limits,
    /// unless its folder is the console's: before 0.2.0 the console's own listened there too. One that could not go on with
    /// what is begun is passed by, unless the console has none (`any`).
    fn attach_only(&mut self) {
        self.attach(false);
    }

    fn attach(&mut self, any: bool) {
        let own = Key::read(&self.key).map(|k| (k.rpc(), true));
        for (rpc, own) in own.into_iter().chain([(self.others.clone(), false)]) {
            let Some(version) = answers(&rpc) else {
                continue;
            };
            let mut ours = own;
            if !own {
                let quick = rpc.clone().with_timeout(Duration::from_millis(600));
                let o = quick.call("aria2.getGlobalOption", vec![]);
                let of = |k| {
                    let v = o.as_ref().ok()?.get(k)?.as_str();
                    v.filter(|v| !v.is_empty()).map(PathBuf::from)
                };
                ours = of("dir").as_ref() == Some(&self.settings.folder);
                self.their_state = of("state-dir").or(self.their_state.take());
                if !any && !self.others_go_on(&version) {
                    continue;
                }
            }
            self.rpc = rpc;
            self.engine = Engine {
                state: EngineState::Ok,
                version,
                shared: !ours,
                ours,
                program: None,
                note: String::new(),
            };
            self.apply_settings();
            return;
        }
    }

    /// An engine that answers, started if need be. False: none.
    fn ensure_engine(&mut self) -> bool {
        if self.engine.state == EngineState::Ok {
            // still there? (a busy one is there: aria2 is one thread, and a hash check holds it for a while)
            match engine::probe(&self.rpc) {
                Probe::Answered(_) | Probe::Busy => return true,
                Probe::Closed | Probe::Gone => self.engine_gone(),
            }
        }
        self.attach_only();
        if self.engine.state == EngineState::Ok {
            return true;
        }
        let Some(bin) = self.binary() else {
            self.attach(true);
            if self.engine.state == EngineState::Ok {
                return true;
            }
            self.engine = Engine {
                state: EngineState::NotFound,
                note: engine::NOT_FOUND.into(),
                ..Default::default()
            };
            return false;
        };
        // (without the links on the way: after an update they lead to another file)
        let program = bin.canonicalize().ok();
        self.engine = Engine {
            state: EngineState::Starting,
            program: program.clone(),
            ..Default::default()
        };
        self.emit();
        let start = || {
            let key = Key::fresh()?;
            key.write(&self.key)?;
            let s = &self.settings;
            let child = engine::spawn(&bin, &self.key, &s.folder, s.simultaneous, s.speed_kbps)?;
            Ok((key.rpc(), child))
        };
        let started: std::io::Result<_> = start();
        match started {
            Ok((rpc, child)) => {
                (self.rpc, self.child) = (rpc, Some(child));
                match engine::wait_ready(&self.rpc, START_LIMIT) {
                    Some(v) => {
                        // the one that answers may not be ours: another took the port first and asks for no secret, and
                        // our child ends on its failed bind within a moment; it gets that moment before the engine is
                        // called ours (a shared one is never stopped or re-limited by the console)
                        let grace = Instant::now() + Duration::from_millis(500);
                        while !self.child_ended() && Instant::now() < grace {
                            std::thread::sleep(Duration::from_millis(50));
                        }
                        let ours = !self.child_ended();
                        if !ours {
                            self.child = None;
                        }
                        self.engine = Engine {
                            state: EngineState::Ok,
                            version: v,
                            shared: !ours,
                            ours,
                            program: program.filter(|_| ours),
                            note: String::new(),
                        };
                        // our own engine got the two settings as its flags; a shared one keeps its own
                        true
                    }
                    None => {
                        self.kill_child();
                        self.engine = Engine {
                            state: EngineState::Failed,
                            note: "The download engine was started but did not answer.".into(),
                            program,
                            ..Default::default()
                        };
                        false
                    }
                }
            }
            Err(e) => {
                self.engine = Engine {
                    state: EngineState::Failed,
                    note: format!("The download engine could not be started: {e}."),
                    program,
                    ..Default::default()
                };
                false
            }
        }
    }

    fn binary(&self) -> Option<PathBuf> {
        match &self.bin {
            Some(p) => p.is_file().then(|| p.clone()),
            None => engine::find_binary(),
        }
    }

    fn engine_gone(&mut self) {
        self.kill_child();
        // the next engine is another one: what it does not know was not taken out of it
        self.session.clear();
        self.engine = Engine {
            state: EngineState::Failed,
            note: "The download engine went away.".into(),
            program: self.engine.program.take(),
            ..Default::default()
        };
        self.engine_lost_them();
    }

    fn kill_child(&mut self) {
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }

    /// The child the console started has ended (reaped here).
    fn child_ended(&mut self) -> bool {
        match self.child.as_mut() {
            Some(c) => c.try_wait().ok().flatten().is_some(),
            None => true,
        }
    }

    /// The two settings, to an engine of the console's own. Varia's engine keeps Varia's limits: the user set them
    /// there, and Varia's own thread enforces its count (the two settings meet through its settings file instead).
    fn apply_settings(&mut self) {
        if self.engine.state != EngineState::Ok || self.engine.shared {
            return;
        }
        let opts = json!({
            "max-concurrent-downloads": dl::simultaneous(self.settings.simultaneous).to_string(),
            "max-overall-download-limit": dl::aria2_limit(self.settings.speed_kbps),
        });
        if let Err(e) = self.rpc.call("aria2.changeGlobalOption", vec![opts]) {
            tracing::warn!("downloads: the settings were not applied to the engine: {e}");
        }
    }

    /// Nothing of anyone's is under way in the engine (so a shared or idle one may be stopped).
    fn engine_idle(&self) -> bool {
        let active = self
            .rpc
            .call("aria2.tellActive", vec![json!(["gid"])])
            .ok()
            .and_then(|v| v.as_array().map(Vec::len))
            .unwrap_or(1);
        let waiting = self
            .rpc
            .call(
                "aria2.tellWaiting",
                vec![json!(0), json!(1), json!(["gid"])],
            )
            .ok()
            .and_then(|v| v.as_array().map(Vec::len))
            .unwrap_or(1);
        active == 0 && waiting == 0
    }

    /// By the books the engine has one that neither ended nor rests.
    fn has_one_under_way(&self) -> bool {
        let moves =
            |r: &Record| !r.state.finished() && r.state != State::Paused && r.hold.is_empty();
        (self.records.iter()).any(|r| moves(r) && !self.is_loose(&r.id))
    }

    fn idle_check(&mut self) {
        let needed = |r: &Record| !r.state.finished() && !self.rests(&r.id);
        let moving = self.records.iter().any(needed);
        if moving {
            self.idle_since = None;
            return;
        }
        if self.idle_since.is_none() {
            self.idle_since = Some(Instant::now());
        }
        if self.idle_since.is_some_and(|t| t.elapsed() >= IDLE_STOP) {
            self.stop_if_idle(false);
        }
    }

    /// Stop an engine the console started, when nothing (of anyone's) runs in it. `leaving`: the console closes.
    fn stop_if_idle(&mut self, leaving: bool) {
        if !self.engine.ours || self.engine.state != EngineState::Ok {
            if leaving {
                self.kill_child_if_dead();
            }
            return;
        }
        // One that is under way by the books of an engine with nothing to do ended this very moment. Only the engine knows
        // how: the next run asks it.
        if self.has_one_under_way() || !self.engine_idle() {
            return;
        }
        if self.child.is_some() {
            // Asked to end, aria2 takes three seconds for it, and the console would be gone before it. With nothing in
            // it there is nothing it still had to write down.
            self.kill_child();
        } else if let Err(e) = self.rpc.call("aria2.shutdown", vec![]) {
            // one that an earlier run left: its key is the only way to it
            tracing::warn!("downloads: the idle engine was not stopped: {e}");
            return;
        }
        let _ = std::fs::remove_file(&self.key);
        self.engine = Engine::default();
        self.idle_since = None;
    }

    fn kill_child_if_dead(&mut self) {
        if let Some(c) = self.child.as_mut()
            && c.try_wait().ok().flatten().is_some()
        {
            self.child = None;
        }
    }

    // ---- the records

    fn at(&self, id: &str) -> Option<usize> {
        self.records.iter().position(|r| r.id == id)
    }

    fn handle(&mut self, c: Cmd) {
        match c {
            Cmd::Add(req) => {
                self.add(req);
            }
            Cmd::Pause(id) => self.pause(&id),
            Cmd::Resume(id) => self.resume(&id),
            Cmd::Cancel(id) => self.cancel(&id),
            Cmd::Remove(id) => {
                if let Some(i) = self.at(&id)
                    && self.records[i].state.finished()
                {
                    if self.engine.state == EngineState::Ok {
                        let _ = self.rpc.call("aria2.removeDownloadResult", vec![json!(id)]);
                    }
                    self.forget(i);
                    self.save();
                }
            }
            Cmd::Retry(id) => self.retry(&id),
            Cmd::Link { id, url, expires } => self.link(&id, url, expires),
            Cmd::NoLink { id, words, later } => self.no_link(&id, &words, later),
            Cmd::PauseAll => self.pause_all(),
            Cmd::ResumeAll => self.resume_all(),
            Cmd::ClearDone => {
                let done: Vec<String> = self
                    .records
                    .iter()
                    .filter(|r| r.state.finished())
                    .map(|r| r.id.clone())
                    .collect();
                for id in done {
                    if self.engine.state == EngineState::Ok {
                        let _ = self.rpc.call("aria2.removeDownloadResult", vec![json!(id)]);
                    }
                    if let Some(i) = self.at(&id) {
                        self.forget(i);
                    }
                }
                self.save();
            }
            Cmd::Settings(s) => {
                let changed = s != self.settings;
                self.settings = s;
                if changed {
                    self.apply_settings();
                }
            }
            Cmd::Refresh => {
                // a look at the engine: attach to one that appeared, notice one that went
                if self.engine.state == EngineState::Ok {
                    if matches!(engine::probe(&self.rpc), Probe::Gone | Probe::Closed) {
                        self.engine_gone();
                    }
                } else if self.engine.state != EngineState::Starting {
                    self.attach_only();
                    if self.engine.state != EngineState::Ok && self.binary().is_none() {
                        self.engine.state = EngineState::NotFound;
                        self.engine.note = engine::NOT_FOUND.into();
                    } else if self.engine.state != EngineState::Ok {
                        // found, not running: it starts with the first download
                        self.engine = Engine::default();
                    }
                }
            }
            Cmd::OtherEngine => {
                // what failed for want of one, and nothing else, begins again
                if matches!(
                    self.engine.state,
                    EngineState::NotFound | EngineState::Failed
                ) {
                    self.engine = Engine::default();
                }
                let all = self.records.iter();
                let ids: Vec<String> = all
                    .filter(|r| r.state == State::Failed && r.error == again::NO_ENGINE)
                    .map(|r| r.id.clone())
                    .collect();
                ids.iter().for_each(|id| self.retry(id));
            }
            Cmd::Quit => {}
        }
    }

    fn add(&mut self, mut req: AddRequest) {
        let dir = add_options(&req, &self.settings.folder).0;
        self.records.push(Record {
            id: again::new_id(),
            name: req.name.clone(),
            detail: req.detail.clone(),
            url: req.url.clone(),
            dir: dir.to_string_lossy().into_owned(),
            art: req.art.clone(),
            owner: req.owner.clone(),
            added_at: now_s(),
            nexus: req.nexus.take(),
            ..Default::default()
        });
        let i = self.records.len() - 1;
        self.requests.push((self.records[i].id.clone(), req));
        self.paused_all = false;
        self.idle_since = None;
        // written down before anything can go wrong
        self.save();
        self.give(i);
        self.poll();
    }

    fn cancel(&mut self, id: &str) {
        let Some(i) = self.at(id) else { return };
        if self.records[i].state.finished() {
            return;
        }
        if !self.goes_on && self.rests(id) {
            // a trial run takes the user's off its own list, no more
            return self.forget(i);
        }
        if self.engine.state != EngineState::Ok {
            // one that runs unseen would go on writing it
            self.attach_only();
        }
        if self.engine.state == EngineState::Ok {
            // the engine lets go of the file only once the download has stopped: wait for that (it writes its
            // control file on the way out), and take the path it ended with (a renamed file is not the planned one)
            let _ = self.rpc.call("aria2.forceRemove", vec![json!(id)]);
            let end = Instant::now() + Duration::from_secs(3);
            loop {
                match self.rpc.call(
                    "aria2.tellStatus",
                    vec![
                        json!(id),
                        json!(["status", "completedLength", "totalLength", "files"]),
                    ],
                ) {
                    Ok(st) => {
                        // (one that was just given again may not have counted what it has)
                        let had = (self.records[i].done, self.records[i].total);
                        let r = &mut self.records[i];
                        apply_status(r, &st);
                        (r.done, r.total) = (r.done.max(had.0), r.total.max(had.1));
                        if text(&st, "status") != "active" {
                            break;
                        }
                    }
                    Err(_) => break,
                }
                if Instant::now() >= end {
                    break;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            let _ = self.rpc.call("aria2.removeDownloadResult", vec![json!(id)]);
        }
        self.delete_files(i);
        self.forget(i);
        self.save();
    }

    fn forget(&mut self, i: usize) {
        let id = self.records[i].id.clone();
        self.trouble.remove(&id);
        self.quiet.remove(&id);
        self.to_pause.remove(&id);
        self.records.remove(i);
        self.requests.retain(|(g, _)| *g != id);
    }

    /// Which run of the engine answers.
    fn session_now(&self) -> Option<String> {
        let v = self.rpc.call("aria2.getSessionInfo", vec![]).ok()?;
        Some(text(&v, "sessionId"))
    }

    /// Ask the engine about every record of the console's that it has.
    fn poll(&mut self) {
        if self.engine.state != EngineState::Ok {
            if let Some(c) = self.child.as_mut()
                && c.try_wait().ok().flatten().is_some()
                && self.engine.state == EngineState::Starting
            {
                self.engine_gone();
            }
            return;
        }
        let ids: Vec<String> = self
            .records
            .iter()
            .filter(|r| !r.state.finished() && !self.is_loose(&r.id))
            .map(|r| r.id.clone())
            .collect();
        let mut changed = false;
        let mut gone = false;
        let mut session = None;
        for id in ids {
            match self
                .rpc
                .call("aria2.tellStatus", vec![json!(id), json!(KEYS)])
            {
                Ok(st) => {
                    if let Some(i) = self.at(&id) {
                        changed |= self.told(i, &st);
                    }
                }
                Err(e) if e.is_not_found() => {
                    let now = session.get_or_insert_with(|| self.session_now());
                    if let (Some(i), Some(now)) = (self.at(&id), now) {
                        if *now == self.session {
                            // the same engine had it: somebody took it out
                            self.fail(i, "it was lost by the engine");
                        } else {
                            self.loosen(i, Duration::ZERO, "");
                        }
                        changed = true;
                    }
                }
                Err(RpcError::Connect(_)) => {
                    gone = true;
                    break;
                }
                Err(e) => {
                    tracing::debug!("downloads: {id}: {e}");
                }
            }
        }
        if gone {
            self.engine_gone();
            return;
        }
        let moved = self.records.iter().any(|r| r.speed > 0);
        if changed || moved && self.saved.elapsed() >= SAVE_EVERY {
            self.saved = Instant::now();
            self.save();
        }
        if self.session.is_empty() || session.is_some() {
            self.session = session
                .flatten()
                .or_else(|| self.session_now())
                .unwrap_or_default();
        }
        if self.child.is_some() && self.child_ended() {
            // our child ended: the engine is gone, unless another answers on the port (then it was never ours)
            self.child = None;
            match engine::probe(&self.rpc) {
                Probe::Gone | Probe::Closed => self.engine_gone(),
                _ => {
                    self.engine.ours = false;
                    self.engine.shared = true;
                    self.engine.program = None;
                }
            }
        }
    }
}

// ---- the file between runs

#[derive(serde::Serialize, serde::Deserialize, Default)]
struct Saved {
    records: Vec<Record>,
    #[serde(default)]
    requests: Vec<SavedRequest>,
}

#[derive(serde::Serialize, serde::Deserialize, Default)]
struct SavedRequest {
    id: String,
    url: String,
    name: String,
    detail: String,
    sub_dir: String,
    file_name: String,
    headers: Vec<String>,
    art: String,
    #[serde(default)]
    owner: String,
    #[serde(default)]
    dir: PathBuf,
}

fn load(p: &Path) -> (Vec<Record>, Vec<(String, AddRequest)>) {
    let Ok(text) = std::fs::read(p) else {
        return (vec![], vec![]);
    };
    let saved: Saved = match serde_json::from_slice(&text) {
        Ok(s) => s,
        Err(e) => {
            // kept beside it: the next save would write over what somebody may still want back
            let aside = p.with_extension("json.broken");
            let kept = std::fs::rename(p, &aside).is_ok();
            tracing::warn!(
                "downloads: the list cannot be read (line {}, kept aside: {kept})",
                e.line()
            );
            Saved::default()
        }
    };
    let reqs = saved
        .requests
        .into_iter()
        .map(|s| {
            (
                s.id,
                AddRequest {
                    url: s.url,
                    name: s.name,
                    detail: s.detail,
                    sub_dir: s.sub_dir,
                    file_name: s.file_name,
                    headers: s.headers,
                    art: s.art,
                    owner: s.owner,
                    dir: s.dir,
                    nexus: None,
                },
            )
        })
        .collect();
    (saved.records, reqs)
}

fn save(p: &Path, records: &[Record], requests: &[(String, AddRequest)]) {
    let saved = Saved {
        records: records.to_vec(),
        requests: requests
            .iter()
            .map(|(id, r)| SavedRequest {
                id: id.clone(),
                url: r.url.clone(),
                name: r.name.clone(),
                detail: r.detail.clone(),
                sub_dir: r.sub_dir.clone(),
                file_name: r.file_name.clone(),
                headers: r.headers.clone(),
                art: r.art.clone(),
                owner: r.owner.clone(),
                dir: r.dir.clone(),
            })
            .collect(),
    };
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let tmp = p.with_extension("json.tmp");
    // on the disk before it takes the old one's place: a power cut leaves one of the two, never an empty file
    let write = |text: String| {
        use std::io::Write;
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(text.as_bytes())?;
        f.sync_data()
    };
    if let Ok(text) = serde_json::to_string(&saved)
        && write(text).is_ok()
    {
        let _ = std::fs::rename(&tmp, p);
    }
}

#[cfg(test)]
#[path = "manager_tests.rs"]
mod tests;

#[cfg(test)]
mod again_tests;
