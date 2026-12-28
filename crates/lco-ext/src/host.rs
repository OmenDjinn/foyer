//! The extension host: discovery results, consent and enable state, process lifecycle with
//! timeouts, backoff and crash isolation, the services an extension may call, settings,
//! reliable events, and the glue to the registries (protocol.md sections 4, 6, 7, 10, 12).

use crate::answers::{AnswerGate, Ticket};
use crate::broker::{Broker, BrokerTuning, RpcErr, Transport, UreqTransport, err, paths_result};
use crate::cache::{Cache, Lookup, hash};
use crate::codes;
use crate::consent;
use crate::decls::{Decls, ExtBadge};
use crate::discover::{self, Found, Origin};
use crate::manifest::{Diag, Manifest};
use crate::media;
use crate::merge::FieldValue;
use crate::metadata::{self, GameMeta};
use crate::paths::{HostPaths, PathVars};
use crate::registry::{
    ActionCtx, ActionEntry, ActionRegistry, FieldRegistry, GameRef, MetaAnswer, MetaRequest,
    MetadataSource, SourceError, expand_command, expand_url,
};
use crate::rpc::{Incoming, RpcError};
use crate::scheduler::Scheduler;
use crate::secrets::{FileSecrets, Redactor, SecretError, SecretStore, Unavailable};
use crate::settings::{self, FormRow, SettingError};
use crate::supervisor::{self, Process, SpawnSpec, Spawner};
use lco_state::StateDb;
use serde::Serialize;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, RwLock, Weak};
use std::time::{Duration, Instant};

mod actions;
mod calls;
mod discovery;
mod enable;
#[cfg(test)]
mod env_tests;
mod events;
mod ext_settings;
mod game_files;
mod install;
mod lifecycle;
mod limits;
mod media_panels;
mod meta;
mod metadata_source;
mod sandbox;
mod sanitize;
pub use game_files::{MOD_ACTS, ModFile, ModList, ModRow, mods_list_clean};
pub use media_panels::mods_summary_clean;
pub use sanitize::plain_text;
mod services;
mod sources;

use limits::{Activity, ActivityGuard, Bucket, Semaphore};
use metadata_source::ProcessMetadataSource;
pub(crate) use sandbox::without_lutris_data;
pub use sandbox::{
    sandbox_denied_roots, sandbox_masked_folders, sandbox_path_is_denied, sandbox_special_file,
};
use sanitize::cut;
pub use sanitize::{sanitize_action_result, sanitize_prompt};
use services::Services;
pub use services::{TOAST_BURST, TOAST_RATE_PER_S};

/// Timing knobs. The defaults are the protocol's; tests shrink them.
#[derive(Debug, Clone)]
pub struct Policy {
    /// Restart delays after 1, 2, 3, 4+ consecutive failures.
    pub backoff: [Duration; 4],
    /// Failures are counted inside this window.
    pub window: Duration,
    /// This many consecutive failures in the window disable the extension.
    pub max_failures: usize,
    /// How often the background thread looks for idle extensions.
    pub idle_tick: Duration,
    /// SIGTERM, then this long, then SIGKILL.
    pub kill_grace: Duration,
    /// `shutdown` request timeout and the wait for exit.
    pub shutdown_wait: Duration,
    /// Rate-limit wait for brokered HTTP.
    pub rate_wait: Duration,
    /// Selection dwell before asking for the selected game.
    pub dwell: Duration,
    /// Poll the extension folders at this interval (None: only on `rescan`).
    pub watch: Option<Duration>,
    /// `host.ui.prompt` waits this long for the user (120 s), then answers `cancelled`.
    pub prompt_timeout: Duration,
    /// A long-running action that is silent (no progress, no host call) this long is cancelled.
    pub long_idle: Duration,
    /// `game.starting` gate: total time for all extensions together, start included (5 s).
    pub starting_budget: Duration,
    /// A request that timed out or was cancelled keeps its slot until the extension answers
    /// it, but at most this long (5 s).
    pub cancel_grace: Duration,
    /// A process that has run this long has proved itself: its failure count is cleared (30 s).
    pub stable_up: Duration,
    /// A process that answered [`STABLE_ANSWERS`] requests clears the count only when it also ran
    /// this long (10 s): one that dies on its fourth request every time never counts as healthy
    /// (r2b-ext-1-8).
    pub stable_min_up: Duration,
}

impl Default for Policy {
    fn default() -> Self {
        Policy {
            backoff: [
                Duration::from_secs(1),
                Duration::from_secs(5),
                Duration::from_secs(30),
                Duration::from_secs(300),
            ],
            window: Duration::from_secs(600),
            max_failures: 5,
            idle_tick: Duration::from_secs(1),
            kill_grace: Duration::from_secs(1),
            shutdown_wait: Duration::from_secs(2),
            rate_wait: Duration::from_secs(5),
            dwell: Duration::from_millis(600),
            watch: None,
            prompt_timeout: Duration::from_secs(120),
            long_idle: Duration::from_secs(60),
            starting_budget: Duration::from_secs(5),
            cancel_grace: Duration::from_secs(5),
            stable_up: Duration::from_secs(30),
            stable_min_up: Duration::from_secs(10),
        }
    }
}

/// Answers `host.ui.prompt` (the app shows a themed dialog). Without one, prompts are cancelled.
pub trait UiBridge: Send + Sync {
    fn prompt(&self, ext_id: &str, request: &Value) -> Option<Value>;
    /// The extension that asked was stopped (or the user took too long): close its dialog if it
    /// is still open. Called at most once per prompt; the answer of `prompt` is then ignored.
    fn cancel(&self, _ext_id: &str) {}
}

/// Protocol 1.2: what the console does for an extension beyond the host's own services: its download
/// queue (`host.downloads.*`), Nexus Mods through the console's own key (`host.nexus.*`) and the Mods
/// slot of a game's page (`host.mods.update`). Without one every such call fails with `UNAVAILABLE`.
/// A call blocks the extension's RPC thread until the console answers (a few seconds at most), so an
/// implementation answers or says why not; it never waits on the extension.
pub trait WorkBridge: Send + Sync {
    /// `host.downloads.add`: `{url, name?, detail?, sub_dir?, file_name?}`; the file goes into the queue,
    /// owned by `ext_id`. Ok: `{url}` as queued.
    fn downloads_add(&self, ext_id: &str, req: &Value) -> Result<Value, WorkError>;
    /// `host.downloads.list`: `{downloads: [...]}`, this extension's own only.
    fn downloads_list(&self, ext_id: &str) -> Result<Value, WorkError>;
    /// `host.downloads.cancel`: by its address; Ok `{}` also when there was nothing to cancel.
    fn downloads_cancel(&self, ext_id: &str, url: &str) -> Result<Value, WorkError>;
    /// `host.nexus.<what>`: "search" | "mod" | "files" | "link" | "game_of", with the params of protocol.md 6.
    fn nexus(&self, ext_id: &str, what: &str, params: &Value) -> Result<Value, WorkError>;
    /// `host.mods.update`: `{game_key, state, text?, detail?, count?}` for the Mods slot of a game's page.
    fn mods_update(&self, ext_id: &str, params: &Value) -> Result<Value, WorkError>;
    /// 1.3: a `host.progress` of the extension, `fraction` 0..1 when it knows one, `text` plain. Must not block.
    fn progress(&self, _ext_id: &str, _fraction: Option<f64>, _text: &str, _done: bool) {}
}

/// Why a [`WorkBridge`] call failed, as the extension is told.
#[derive(Debug, Clone, PartialEq)]
pub enum WorkError {
    /// a bad parameter (-32602)
    Invalid(String),
    /// the console cannot do it now (-32004): no key, no engine, a timeout
    Unavailable(String),
    /// the extension may not (-32005)
    Denied(String),
    /// too much at once (-32003), with the seconds to wait when known (`data.retry_after_s`)
    RateLimited(Option<u64>, String),
}

/// Slots per process that only `event.*`, `actions.*` and `settings.*` requests use.
const FOREGROUND_SLOTS: usize = 2;
/// Slots for `actions.*` and `settings.*`: the Extensions screen must not wait behind events.
const UI_SLOTS: usize = 2;

/// At most this many extensions wait for the one prompt dialog; more are cancelled at once.
pub const MAX_PROMPTS_WAITING: usize = 8;

/// The one state.db writer connection of the process (phase 4 spec D71, section 9): the extension
/// host's, shared with the app's writer and library threads. A writer takes the mutex for one
/// transaction and never holds it while it waits for anything else; the UI thread never takes it.
/// [`ExtHost::shared_state`] hands it out; [`HostConfig::shared_state`] passes one in.
pub type SharedState = Arc<Mutex<StateDb>>;

pub struct HostConfig {
    pub paths: HostPaths,
    pub host_version: String,
    pub locale: String,
    pub policy: Policy,
    /// Test mode only: map a name to a local plain-HTTP address (the allowlist still sees the name).
    pub net_override: HashMap<String, SocketAddr>,
    /// `steam_root`, `lutris_data`... for `host.paths` and path variables.
    pub known_paths: HashMap<String, Vec<String>>,
    /// The secure store: the app sets a [`crate::secret_service::SecretServiceStore`]; `Unavailable` by default
    /// (tests, hidden runs and the CLI never open the user's keyring).
    pub secrets_primary: Arc<dyn SecretStore>,
    pub transport: Option<Arc<dyn Transport>>,
    pub ui: Option<Arc<dyn UiBridge>>,
    /// Protocol 1.2: the console's download queue, Nexus Mods and the Mods slot for extensions; `None` in
    /// tests, hidden runs and the CLI (the calls answer `UNAVAILABLE`).
    pub work: Option<Arc<dyn WorkBridge>>,
    pub scheduler_workers: usize,
    /// Media caps: per extension and all together (tests set small ones).
    pub media_ext_max_bytes: i64,
    pub media_total_max_bytes: i64,
    /// Run extensions under bubblewrap when it works here (default on; `LCO_EXT_SANDBOX=off`
    /// turns it off at start). Without bubblewrap they run as plain processes.
    pub sandbox: bool,
    /// Open state.db without writing (the `lco-ext list` command). A second host that does not
    /// own the runtime folder never migrates or recovers state.db either way.
    pub state_read_only: bool,
    /// May this process migrate, recover or create state.db? Phase 4 spec 4.6 (R3-3): only the
    /// holder of the app lock (`app.lock` of the data folder, `lco_state::applock`) is the owner
    /// of the schema; the extension host lock no longer decides it, it decides only who sweeps
    /// and starts extensions. The host migrates only when this is `true` **and** the app-lock
    /// proof says so (`lco_state::applock::may_own_schema()`: the lock is held, or the check is
    /// still off before the ui agent's start-up switches it on, spec 12.1). Every `lco-ext`
    /// command sets `false`, so a command never migrates (it says "Start Foyer once to
    /// update its data file" for an older file). Default `true` (the console and the tests).
    pub schema_owner: bool,
    /// The state.db connection to use instead of opening one ([`SharedState`]): the app may open
    /// it first, keep it when the host cannot start, and hand the same one to the host.
    pub shared_state: Option<SharedState>,
}

impl HostConfig {
    pub fn new(paths: HostPaths) -> HostConfig {
        let get = |k: &str| std::env::var(k).ok();
        let net_override = net_override_from(&get);
        let sandbox = sandbox_from(&get);
        HostConfig {
            paths,
            host_version: crate::HOST_VERSION.to_string(),
            locale: "en".into(),
            policy: Policy::default(),
            net_override,
            known_paths: HashMap::new(),
            secrets_primary: Arc::new(Unavailable),
            transport: None,
            ui: None,
            work: None,
            scheduler_workers: 4,
            media_ext_max_bytes: crate::cache::MEDIA_EXT_MAX_BYTES,
            media_total_max_bytes: crate::cache::MEDIA_TOTAL_MAX_BYTES,
            sandbox,
            state_read_only: false,
            schema_owner: true,
            shared_state: None,
        }
    }
}

/// Is this process a test world: `LCO_TEST_MODE` on, or the hidden sandbox's marker set (the rule of
/// `lco_desktop::fakes_required`, copied here because this crate does not depend on lco-desktop)?
fn test_world(get: &dyn Fn(&str) -> Option<String>) -> bool {
    get("LCO_TEST_MODE").is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        || get("LGUI_FIXTURE").is_some_and(|v| !v.is_empty())
}

/// `LCO_EXT_NET_OVERRIDE=name=addr,...` pins names to local plain-HTTP addresses and skips the private-address
/// filter, so it is honoured only when `LCO_EXT_TEST_MODE=1` AND the process is a test world. A stale shell
/// variable in a normal run changes nothing (r2 final).
pub fn net_override_from(get: &dyn Fn(&str) -> Option<String>) -> HashMap<String, SocketAddr> {
    let mut out = HashMap::new();
    if get("LCO_EXT_TEST_MODE").as_deref() != Some("1") {
        return out;
    }
    let Some(v) = get("LCO_EXT_NET_OVERRIDE") else {
        return out;
    };
    if !test_world(get) {
        tracing::warn!("LCO_EXT_NET_OVERRIDE is set outside a test world: ignored");
        return out;
    }
    for part in v.split(',') {
        if let Some((n, a)) = part.split_once('=')
            && let Ok(addr) = a.parse()
        {
            out.insert(n.to_string(), addr);
        }
    }
    out
}

/// `LCO_EXT_SANDBOX=off` turns the extension sandbox off. It takes effect (the consent screen then says
/// "not sandboxed") and is logged as a warning.
pub(crate) fn sandbox_from(get: &dyn Fn(&str) -> Option<String>) -> bool {
    let off = get("LCO_EXT_SANDBOX").as_deref() == Some("off");
    if off {
        tracing::warn!("LCO_EXT_SANDBOX=off: extensions run without the bubblewrap sandbox");
    }
    !off
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum HostEvent {
    Toast {
        ext: String,
        text: String,
        level: String,
    },
    Progress {
        ext: String,
        job: String,
        fraction: Option<f64>,
        text: Option<String>,
        done: bool,
    },
    LibraryInvalidated {
        ext: String,
        reason: String,
    },
    ExtensionsChanged,
    Crashed {
        ext: String,
        reason: String,
    },
    Disabled {
        ext: String,
        reason: String,
    },
    NeedsSetup {
        ext: String,
        hint: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum CallError {
    UnknownExtension,
    /// Not enabled: the reason is `consent`, `user`, `crash-loop`, `incompatible`, `invalid`, `needs-setup`.
    NotEnabled(String),
    Backoff {
        retry_in: Duration,
    },
    NoCapability(String),
    Remote {
        code: i64,
        message: String,
        data: Option<Value>,
    },
    Timeout,
    /// Every slot of its kind was in use for the whole wait: the request never reached the
    /// extension (no failure, no event attempt).
    Busy,
    Cancelled,
    /// The process died; cached values stay on screen.
    Crashed(String),
    Start(String),
}

impl CallError {
    /// The JSON-RPC error a caller further up sees (`-32603` with `data.reason` for a crash).
    pub fn to_rpc(&self) -> (i64, String, Option<Value>) {
        match self {
            CallError::Remote {
                code,
                message,
                data,
            } => (*code, message.clone(), data.clone()),
            CallError::Crashed(r) => (
                codes::INTERNAL,
                "extension crashed".into(),
                Some(json!({"reason": "extension crashed", "detail": r})),
            ),
            CallError::Timeout => (codes::UNAVAILABLE, "timed out".into(), None),
            CallError::Cancelled => (codes::CANCELLED, "cancelled".into(), None),
            e => (codes::UNAVAILABLE, e.to_string(), None),
        }
    }
}

impl std::fmt::Display for CallError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CallError::UnknownExtension => write!(f, "unknown extension"),
            CallError::NotEnabled(r) => write!(f, "extension is not enabled ({r})"),
            CallError::Backoff { retry_in } => write!(
                f,
                "restarting in {} s after a failure",
                retry_in.as_secs().max(1)
            ),
            CallError::NoCapability(m) => write!(f, "the extension does not implement {m}"),
            CallError::Remote { code, message, .. } => write!(f, "error {code}: {message}"),
            CallError::Timeout => write!(f, "the extension did not answer in time"),
            CallError::Busy => write!(f, "the extension is busy with other requests"),
            CallError::Cancelled => write!(f, "cancelled"),
            CallError::Crashed(r) => write!(f, "the extension crashed: {r}"),
            CallError::Start(r) => write!(f, "could not start: {r}"),
        }
    }
}

impl From<CallError> for SourceError {
    fn from(e: CallError) -> SourceError {
        match e {
            CallError::Remote {
                code,
                message,
                data,
            } => SourceError::from_rpc(code, &message, data.as_ref()),
            CallError::Timeout => {
                SourceError::Unavailable("the extension did not answer in time".into())
            }
            CallError::Cancelled => SourceError::Cancelled,
            CallError::Crashed(r) => SourceError::Crashed(r),
            other => SourceError::Unavailable(other.to_string()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ExtStatus {
    Ready,
    NeedsConsent,
    NeedsSetup,
    Disabled,
    Crashed,
    Incompatible,
    Invalid,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExtInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub summary: String,
    pub author: String,
    pub kinds: Vec<String>,
    pub origin: String,
    pub bundled: bool,
    /// The program runs (or would run) in the sandbox. False for an extension with no program.
    pub sandboxed: bool,
    pub dir: PathBuf,
    pub status: ExtStatus,
    pub enabled: bool,
    pub running: bool,
    pub backoff_s: Option<u64>,
    pub failures: i64,
    pub last_error: String,
    pub needs_setup: Vec<String>,
    pub incompatible: Option<String>,
    pub diagnostics: Vec<Diag>,
    pub warnings: Vec<String>,
    pub capabilities: Vec<String>,
    pub log_tail: Vec<String>,
}

/// A process that answered this many requests, or ran this long, is no longer a crash-loop
/// suspect: one answer before every crash must not reset the count.
const STABLE_ANSWERS: usize = 3;

struct Running {
    generation: u64,
    proc: Process,
    caps: HashSet<String>,
    last_used: Mutex<Instant>,
    sem: Semaphore,
    /// Slots kept for what the user is waiting for: `event.*` (the launch gate), `actions.*`
    /// and `settings.*`. Background requests (metadata prefetch) cannot take them.
    sem_fg: Semaphore,
    sem_ui: Semaphore,
    inflight: Mutex<usize>,
    stopping: AtomicBool,
    /// When this process was started, and how many requests it has answered: the failure
    /// count is cleared only for a process that proved itself (`STABLE_ANSWERS`, `Policy::stable_up`, `Policy::stable_min_up`).
    started_at: Instant,
    answers: std::sync::atomic::AtomicUsize,
    /// When the first request of a stall timed out. A request sent after this that also times
    /// out is the second in a row; requests that were in flight together are one stall.
    suspect_at: Mutex<Option<Instant>>,
    /// Timeouts in a row that were excused because the extension was inside a host call. An
    /// extension that is "busy" for ever is not excused for ever (`MAX_BUSY_EXCUSES`).
    busy_strikes: std::sync::atomic::AtomicU32,
    activity: Arc<Activity>,
    broker: Arc<Broker>,
}

#[derive(Default)]
struct Rt {
    running: Option<Arc<Running>>,
    /// A process is being spawned and initialised (no lock is held meanwhile; others wait on
    /// `Ext::start_cv`, info and stop do not wait at all).
    starting: bool,
    /// Bumped by every stop; a start that finds it changed ends its new process.
    stop_epoch: u64,
    /// Process groups that were taken out by a stop and are not dead yet. A new process is
    /// not started until this is 0 (two groups of one extension never run together).
    stopping: u32,
    failures: VecDeque<Instant>,
    next_start_at: Option<Instant>,
    last_error: String,
}

struct Ext {
    id: String,
    found: Mutex<Found>,
    snap: Mutex<discover::Snapshot>,
    rt: Mutex<Rt>,
    start_cv: Condvar,
    disabled_caps: Mutex<HashSet<String>>,
    warnings: Mutex<Vec<String>>,
    /// serialises reliable-event delivery
    deliver: Mutex<()>,
    /// One `metadata.get` of this extension at a time: the "built from a saved web copy" mark
    /// is read from the extension's `host.http` calls during that one call.
    meta_serial: Mutex<()>,
    /// The capabilities of its last start (from `initialize`), kept after the process stops, so a
    /// method it does not implement is not asked again and does not start it (r24-HX-10).
    /// Cleared when its folder changes.
    caps_seen: Mutex<Option<HashSet<String>>>,
}

impl Ext {
    fn manifest(&self) -> Option<Manifest> {
        self.found.lock().unwrap().report.manifest.clone()
    }
}

struct Inner {
    cfg: HostConfig,
    state: SharedState,
    /// What the enabled extensions declare for the rule engine, and `ext_prio_gen`, the counter
    /// that moves whenever it changes (spec 5.4).
    decls: RwLock<(u64, Decls)>,
    /// The extensions the declarations above were last built from (valid, enabled and allowed):
    /// the reaper compares this with state.db after another process wrote to it.
    declared: Mutex<BTreeSet<String>>,
    /// One `rebuild_registries` at a time: a build that read state.db before a change must not
    /// publish after the build that read it after the change.
    rebuild_lock: Mutex<()>,
    #[cfg(test)]
    rebuild_now: std::sync::atomic::AtomicUsize,
    #[cfg(test)]
    rebuild_max: std::sync::atomic::AtomicUsize,
    /// The generation of the selection's metadata requests (spec 3.7, r27-DM-11).
    answers: AnswerGate,
    cache: Arc<Cache>,
    /// Serialises the read-modify-write of the settings files.
    settings_lock: Mutex<()>,
    /// One rescan at a time: two scans that both insert a new extension could orphan its prefetch process (r24-HL-9).
    rescan_lock: Mutex<()>,
    #[cfg(test)]
    rescan_now: std::sync::atomic::AtomicUsize,
    #[cfg(test)]
    rescan_max: std::sync::atomic::AtomicUsize,
    redactor: Arc<Redactor>,
    spawner: Spawner,
    exts: RwLock<BTreeMap<String, Arc<Ext>>>,
    /// The field registry. Readers clone the `Arc` and let the lock go at once: a lookup that
    /// holds the registry across a source call would deadlock against `rebuild_registries`
    /// when that call turns the extension off (and a waiting writer blocks every new reader).
    fields: RwLock<Arc<FieldRegistry>>,
    actions: RwLock<ActionRegistry>,
    events: Mutex<VecDeque<HostEvent>>,
    event_cb: Mutex<Option<EventCallback>>,
    transport: Arc<dyn Transport>,
    sig: Mutex<u64>,
    generation: AtomicU64,
    builtin: RwLock<Vec<Arc<dyn MetadataSource>>>,
    prompt_lock: Mutex<()>,
    /// prompts open or waiting for their turn, over all extensions
    prompts_waiting: AtomicUsize,
    scheduler: Scheduler,
    shutting_down: AtomicBool,
    shadowed: Mutex<Vec<Found>>,
    /// extension id -> consent value of the screen last built by `consent_prompt`
    shown_consent: Mutex<HashMap<String, String>>,
    /// folder -> (fingerprint of its files' names, sizes, times and modes, content hash made then):
    /// the hash is made again only when the fingerprint changed (r2b-ext-1-6)
    content_cache: Mutex<HashMap<PathBuf, (u64, String)>>,
    /// how many times a content hash really read a folder (tests)
    content_reads: AtomicUsize,
    /// held for the life of the host; see `take_host_lock`
    host_lock: Mutex<Option<std::fs::File>>,
    /// this host took the lock (it stays true after `shutdown` gave the lock back). A host that
    /// started without it takes it later, when the other process lets go (the reaper tries).
    owner: AtomicBool,
}

/// The library source id an extension names in its manifest.
fn library_source_of(e: &Ext) -> Option<String> {
    e.manifest()
        .and_then(|m| m.library.as_ref().map(|l| l.source_id.clone()))
}

/// The key namespaces an extension id can have (shipped, user folder, dev folder).
fn all_secret_ns(id: &str) -> Vec<String> {
    vec![id.to_string(), format!("{id}@user"), format!("{id}@dev")]
}

/// Kill the process groups an earlier host left behind (the pid files of `pid_dir`) and log what
/// was killed. Only the owner of the host lock may call it.
fn sweep_stale_logged(paths: &HostPaths) {
    let swept = supervisor::sweep_stale(&paths.pid_dir());
    if !swept.is_empty() {
        tracing::warn!(groups = ?swept, "killed extension process groups left by an earlier run");
    }
}

/// Try to take the exclusive runtime lock. `None`: another host holds it (or the folder cannot
/// be used), so this one must not sweep.
fn take_host_lock(runtime_root: &std::path::Path) -> Option<std::fs::File> {
    use std::os::fd::AsRawFd;
    std::fs::create_dir_all(runtime_root).ok()?;
    let f = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(runtime_root.join("host.lock"))
        .ok()?;
    // SAFETY: plain flock(2) on a file descriptor we own.
    let r = unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    (r == 0).then_some(f)
}

struct Started {
    proc: Process,
    caps: HashSet<String>,
    activity: Arc<Activity>,
    broker: Arc<Broker>,
}

enum StartErr {
    /// counts as a failure (spawn error, init timeout, early exit)
    Failed(String),
    /// the extension speaks another protocol major: turned off, not counted
    Incompatible(String),
}

/// Library scan limits: games per page, games and bytes per source, pages per scan.
pub const LIBRARY_PAGE_RECORDS: usize = 500;
pub const LIBRARY_MAX_RECORDS: usize = 20_000;
pub const LIBRARY_MAX_BYTES: usize = 64 * 1024 * 1024;
pub const LIBRARY_MAX_PAGES: usize = 400;
/// Between two chunks the lock is free for a moment: a std mutex is not fair, and a thread that
/// locks again at once would starve the UI thread that is waiting for its turn.
fn store_pause() {
    std::thread::sleep(Duration::from_millis(1));
}
/// Rows per state-lock hold when a library is written.
const STORE_CHUNK: usize = 500;
/// Library source ids that belong to the app itself.
pub const RESERVED_SOURCES: &[&str] =
    &["user", "lutris", "core", "disk-size", "app", "host", "lco"];

type EventCallback = Box<dyn Fn(&HostEvent) + Send + Sync>;

/// The host. Cheap to clone.
///
/// **Which methods may block** (call them from a worker, never from the UI thread):
/// `call`, `invoke_action`, `dynamic_actions` and `dynamic_actions_checked` (they can start a
/// process and wait for its answer, up to the request timeout), `emit_game_starting` (up to the 5 s
/// gate budget), `deliver_queued`, `start_ext`, `start_app_start_extensions`, `enable`,
/// `disable`, `remove`, `rescan` and `install` (disk, a process stop, state.db), `set_setting`
/// and `settings_form` (settings file and the secret store, which may wait for a keyring),
/// `shutdown` (its own budget), and `ExtHost::new` (state.db and the runtime lock). These do not
/// block on an extension: `info`, `list`, `is_running`, `consent_screen`, `drain_events`,
/// `state_notice`. A library store write is chunked, so a long list does not hold the state lock.
#[derive(Clone)]
pub struct ExtHost {
    inner: Arc<Inner>,
}

fn now() -> i64 {
    lco_state::now()
}

/// The line an `lco-ext` command prints for a state.db older than this app (spec 4.6).
pub const START_CONSOLE_FIRST: &str = "Start Foyer once to update its data file";

/// The schema version of an existing state.db, read without writing (`None`: no file, or it
/// cannot be read as a database).
fn file_schema_version(path: &Path) -> Option<i64> {
    if !path.exists() {
        return None;
    }
    let conn = rusqlite::Connection::open_with_flags(
        path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_URI,
    )
    .ok()?;
    lco_state::db::schema_version(&conn).ok()
}

/// Open state.db for a host. The schema owner (the console, which holds the app lock) opens it
/// with `StateDb::open` (create, migrate, recover); anyone else never migrates or recovers it:
/// an older file is refused with [`START_CONSOLE_FIRST`] and left untouched.
fn open_state(path: &Path, schema_owner: bool, read_only: bool) -> Result<StateDb, String> {
    // the app-lock proof (spec 4.6, R3-3): with the check on, only the lock holder migrates
    let schema_owner = schema_owner && lco_state::applock::may_own_schema();
    if schema_owner && !read_only {
        return StateDb::open(path).map_err(|e| e.to_string());
    }
    if let Some(v) = file_schema_version(path)
        && v < lco_state::db::LATEST
    {
        return Err(format!(
            "{START_CONSOLE_FIRST} (state.db is at version {v}, this app needs {})",
            lco_state::db::LATEST
        ));
    }
    StateDb::open_no_migrate(path, read_only).map_err(|e| {
        if read_only {
            // a reading command never recovers or migrates the file
            format!("the extension data file cannot be read ({e}); start the app once to repair it")
        } else {
            format!(
                "the extension data cannot be used as it is ({e}); {START_CONSOLE_FIRST}, or close the process that has it open"
            )
        }
    })
}

impl ExtHost {
    pub fn new(cfg: HostConfig) -> Result<ExtHost, String> {
        let paths = cfg.paths.clone();
        // A reading host (`lco-ext list`) creates no folder, takes no lock and opens no cache.db on disk:
        // run against the real home while the console is closed, it must leave nothing behind (r2 final).
        if !cfg.state_read_only {
            std::fs::create_dir_all(&paths.data_root).map_err(|e| e.to_string())?;
            std::fs::create_dir_all(&paths.cache_root).map_err(|e| e.to_string())?;
        }
        // One host owns the runtime folder at a time (an exclusive lock held for its life).
        // Only the owner may sweep: a second process (the lco-ext tool, a second app) must not
        // kill the extensions of the first.
        let host_lock = if cfg.state_read_only {
            None
        } else {
            take_host_lock(&paths.runtime_root)
        };
        if host_lock.is_some() {
            sweep_stale_logged(&paths);
        }
        // Who migrates, recovers or creates state.db is the holder of the app lock (spec 4.6,
        // R3-3: `lco_state::applock`, checked in `open_state`, and `cfg.schema_owner` for the
        // commands); the host lock above decides only the sweep and who
        // starts extensions. A console without the host lock (an `lco-ext` command holds it)
        // still migrates and keeps its state.db: its host runs no extension until the lock is
        // free. Every `lco-ext` command passes `schema_owner = false` and never migrates.
        let state: SharedState = match cfg.shared_state.clone() {
            Some(s) => s,
            None => Arc::new(Mutex::new(open_state(
                &paths.state_db(),
                cfg.schema_owner,
                cfg.state_read_only,
            )?)),
        };
        let cache = Arc::new(
            if cfg.state_read_only {
                Cache::open_memory()
            } else {
                Cache::open(&paths.cache_db())
            }
            .map_err(|e| e.to_string())?,
        );
        let transport = cfg
            .transport
            .clone()
            .unwrap_or_else(|| Arc::new(UreqTransport::new(cfg.net_override.clone())));
        let workers = cfg.scheduler_workers;
        let dwell = cfg.policy.dwell;
        let watch = cfg.policy.watch;
        let tick = cfg.policy.idle_tick;
        let inner = Arc::new(Inner {
            cfg,
            state,
            decls: RwLock::new((1, Decls::default())),
            declared: Mutex::new(BTreeSet::new()),
            rebuild_lock: Mutex::new(()),
            #[cfg(test)]
            rebuild_now: Default::default(),
            #[cfg(test)]
            rebuild_max: Default::default(),
            answers: AnswerGate::new(),
            cache,
            settings_lock: Mutex::new(()),
            rescan_lock: Mutex::new(()),
            #[cfg(test)]
            rescan_now: Default::default(),
            #[cfg(test)]
            rescan_max: Default::default(),
            redactor: Arc::new(Redactor::default()),
            spawner: Spawner::new(),
            exts: RwLock::new(BTreeMap::new()),
            fields: RwLock::new(Arc::new(FieldRegistry::new())),
            actions: RwLock::new(ActionRegistry::new()),
            events: Mutex::new(VecDeque::new()),
            event_cb: Mutex::new(None),
            transport,
            sig: Mutex::new(0),
            generation: AtomicU64::new(1),
            builtin: RwLock::new(vec![]),
            prompt_lock: Mutex::new(()),
            prompts_waiting: AtomicUsize::new(0),
            scheduler: Scheduler::new(workers, dwell),
            shutting_down: AtomicBool::new(false),
            shadowed: Mutex::new(vec![]),
            shown_consent: Mutex::new(HashMap::new()),
            content_cache: Mutex::new(HashMap::new()),
            content_reads: AtomicUsize::new(0),
            owner: AtomicBool::new(host_lock.is_some()),
            host_lock: Mutex::new(host_lock),
        });
        // teach the redactor every key we already hold
        let host = ExtHost {
            inner: inner.clone(),
        };
        host.warm_redactor();
        host.rescan();
        // clean the cache now (off the caller's thread) and then once a day from the reaper
        {
            let h = host.clone();
            let _ = std::thread::Builder::new()
                .name("ext-housekeeping".into())
                .spawn(move || h.housekeeping());
        }
        // background: idle stop and folder watch
        let weak = Arc::downgrade(&inner);
        std::thread::Builder::new()
            .name("ext-reaper".into())
            .spawn(move || reaper(weak, tick, watch))
            .map_err(|e| e.to_string())?;
        Ok(host)
    }

    /// Cache housekeeping: expired rows, media over the size caps, files nothing refers to.
    /// Runs at start and about once a day; safe to call at any time.
    pub fn housekeeping(&self) {
        self.inner.cache.prune(now());
        self.inner.cache.prune_media(
            &self.inner.cfg.paths.media_dir(),
            self.inner.cfg.media_total_max_bytes,
        );
    }

    pub fn paths(&self) -> &HostPaths {
        &self.inner.cfg.paths
    }
    pub fn scheduler(&self) -> &Scheduler {
        &self.inner.scheduler
    }
    pub fn cache(&self) -> &Arc<Cache> {
        &self.inner.cache
    }
    pub fn redactor(&self) -> &Arc<Redactor> {
        &self.inner.redactor
    }
    /// Run `f` with the state.db connection (the app's other tables live there too).
    /// What opening state.db did, as a sentence for the user when something is wrong: the file
    /// was unreadable and a fresh one was started, or it is from a newer app and extensions are
    /// read-only (turning one on or off fails with an explanation). `None` when all is well.
    pub fn state_notice(&self) -> Option<String> {
        use lco_state::OpenOutcome;
        match &self.db().outcome {
            OpenOutcome::Recovered { bad } => Some(format!(
                "The extension data file was damaged. A new one was started; the old one is kept as {}",
                bad.display()
            )),
            OpenOutcome::ReadOnlyNewer { .. } => Some(
                "The extension data was written by a newer version of this app, so extension settings cannot be changed here".into(),
            ),
            _ => None,
        }
    }

    pub fn state_is_read_only(&self) -> bool {
        self.db().is_read_only()
    }

    /// The one state.db connection, also when a panic elsewhere (a console worker that held it)
    /// poisoned its mutex: the console's own threads take it the same way, and one panic must not
    /// take the host down at every later read (review 1 of the build, p4-rv1-code-5).
    fn db(&self) -> std::sync::MutexGuard<'_, StateDb> {
        self.inner.state.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn with_state<T>(&self, f: impl FnOnce(&StateDb) -> T) -> T {
        f(&self.db())
    }

    fn warm_redactor(&self) {
        let store = self.secret_store();
        let exts: Vec<String> = {
            let ids: Vec<String> = self.inner.exts.read().unwrap().keys().cloned().collect();
            ids.iter().map(|i| self.secret_ns(i)).collect()
        };
        let dir = self.inner.cfg.paths.config_root.join("secrets");
        let mut ids = exts;
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten() {
                if let Some(n) = e.file_name().to_string_lossy().strip_suffix(".toml") {
                    ids.push(n.to_string());
                }
            }
        }
        for id in ids {
            for k in store.keys(&id).unwrap_or_default() {
                if let Ok(Some(v)) = store.get(&id, &k) {
                    self.inner.redactor.add(&v);
                }
            }
        }
    }

    // ---- events to the app ---------------------------------------------------------------
    pub fn on_event(&self, f: impl Fn(&HostEvent) + Send + Sync + 'static) {
        *self.inner.event_cb.lock().unwrap() = Some(Box::new(f));
    }
    /// Events since the last call (toasts, progress, crashes, library invalidations).
    pub fn drain_events(&self) -> Vec<HostEvent> {
        self.inner.events.lock().unwrap().drain(..).collect()
    }

    // ---- listing ---------------------------------------------------------------------------
    fn ext(&self, id: &str) -> Option<Arc<Ext>> {
        self.inner.exts.read().unwrap().get(id).cloned()
    }

    pub fn list(&self) -> Vec<ExtInfo> {
        let exts: Vec<Arc<Ext>> = self.inner.exts.read().unwrap().values().cloned().collect();
        exts.iter().map(|e| self.info_of(e)).collect()
    }

    pub fn info(&self, id: &str) -> Option<ExtInfo> {
        self.ext(id).map(|e| self.info_of(&e))
    }

    fn secrets_set(&self, id: &str) -> HashSet<String> {
        self.secret_store()
            .keys(&self.secret_ns(id))
            .unwrap_or_default()
            .into_iter()
            .collect()
    }

    /// The name under which an extension's keys are stored. A bundled extension keeps its plain
    /// id; a folder from the user (or a dev folder) gets a suffix, so one that replaces a
    /// bundled extension with the same id cannot read that one's keys.
    pub fn secret_ns(&self, id: &str) -> String {
        match self.ext(id).map(|e| e.found.lock().unwrap().origin) {
            Some(Origin::User) => format!("{id}@user"),
            Some(Origin::Extra) => format!("{id}@dev"),
            _ => id.to_string(),
        }
    }

    fn info_of(&self, e: &Arc<Ext>) -> ExtInfo {
        let found = e.found.lock().unwrap().clone();
        let st = self
            .inner
            .state
            .lock()
            .unwrap()
            .ext_state(&e.id)
            .unwrap_or_default();
        let m = found.report.manifest.clone();
        let (needs_setup, consent_ok) = match &m {
            Some(m) => (
                settings::needs_setup(
                    m,
                    &settings::load(&self.inner.cfg.paths.settings_file(&e.id)),
                    &self.secrets_set(&e.id),
                ),
                self.consent_ok(m, found.origin, &found.dir, false),
            ),
            None => (vec![], false),
        };
        let rt = e.rt.lock().unwrap();
        let running = rt
            .running
            .as_ref()
            .filter(|r| !r.proc.rpc.is_dead())
            .cloned();
        let status = if m.is_none() || found.report.errors().next().is_some() {
            ExtStatus::Invalid
        } else if found.report.incompatible.is_some() {
            ExtStatus::Incompatible
        } else if !st.enabled {
            match st.disabled_reason.as_str() {
                "crash-loop" => ExtStatus::Crashed,
                "user" => ExtStatus::Disabled,
                "consent" => ExtStatus::NeedsConsent,
                _ if !consent_ok => ExtStatus::NeedsConsent,
                _ => ExtStatus::Disabled,
            }
        } else if !needs_setup.is_empty() {
            ExtStatus::NeedsSetup
        } else {
            ExtStatus::Ready
        };
        ExtInfo {
            id: e.id.clone(),
            name: m
                .as_ref()
                .map(|m| m.name.clone())
                .unwrap_or_else(|| e.id.clone()),
            version: m.as_ref().map(|m| m.version.clone()).unwrap_or_default(),
            summary: m.as_ref().map(|m| m.summary.clone()).unwrap_or_default(),
            author: m.as_ref().map(|m| m.author.clone()).unwrap_or_default(),
            kinds: m.as_ref().map(|m| m.kinds.clone()).unwrap_or_default(),
            origin: match found.origin {
                Origin::Bundled => "bundled",
                Origin::User => "user",
                Origin::Extra => "dev",
            }
            .into(),
            bundled: found.origin == Origin::Bundled,
            sandboxed: m.as_ref().is_some_and(|m| m.run.is_some()) && self.sandboxed(),
            dir: found.dir.clone(),
            status,
            enabled: st.enabled,
            running: running.is_some(),
            backoff_s: rt
                .next_start_at
                .and_then(|t| t.checked_duration_since(Instant::now()))
                .map(|d| d.as_secs() + 1),
            failures: st.failures,
            last_error: if rt.last_error.is_empty() {
                st.last_error
            } else {
                rt.last_error.clone()
            },
            needs_setup,
            incompatible: found.report.incompatible.clone(),
            diagnostics: found.report.diags.clone(),
            warnings: e.warnings.lock().unwrap().clone(),
            capabilities: running
                .as_ref()
                .map(|r| {
                    let mut v: Vec<String> = r.caps.iter().cloned().collect();
                    v.sort();
                    v
                })
                .unwrap_or_default(),
            log_tail: running
                .map(|r| r.proc.log_tail().into_iter().rev().take(20).rev().collect())
                .unwrap_or_default(),
        }
    }
}

/// A reliable event that got no answer this many times is skipped.
pub const MAX_EVENT_ATTEMPTS: i64 = 5;

/// This many timeouts in a row that the host's own work would excuse count as one failure.
const MAX_BUSY_EXCUSES: u32 = 3;

const HOST_METHODS: &[&str] = &[
    "host.http",
    "host.exec",
    "host.secret.get",
    "host.cache.get",
    "host.cache.set",
    "host.cache.delete",
    "host.state.get",
    "host.state.set",
    "host.paths",
    "host.ui.prompt",
    "host.toast",
    "host.log",
    "host.progress",
    "host.library.invalidate",
    // 1.2
    "host.downloads.add",
    "host.downloads.list",
    "host.downloads.cancel",
    "host.nexus.search",
    "host.nexus.mod",
    "host.nexus.files",
    "host.nexus.link",
    "host.nexus.game_of",
    "host.mods.update",
];

fn reaper(weak: Weak<Inner>, tick: Duration, watch: Option<Duration>) {
    let mut last_watch = Instant::now();
    let mut last_house = Instant::now();
    let mut last_gate = Instant::now();
    let mut last_lock = Instant::now();
    let mut last_dv: Option<i64> = None;
    loop {
        std::thread::sleep(
            tick.min(Duration::from_millis(250))
                .max(Duration::from_millis(5)),
        );
        let Some(inner) = weak.upgrade() else { return };
        if inner.shutting_down.load(Ordering::SeqCst) {
            return;
        }
        let host = ExtHost { inner };
        if last_house.elapsed() >= Duration::from_secs(24 * 3600) {
            last_house = Instant::now();
            host.housekeeping();
        }
        if let Some(w) = watch
            && last_watch.elapsed() >= w
        {
            last_watch = Instant::now();
            host.poll();
        }
        if !host.is_owner() && last_lock.elapsed() >= Duration::from_secs(2) {
            last_lock = Instant::now();
            host.try_take_lock();
        }
        let exts: Vec<Arc<Ext>> = host.inner.exts.read().unwrap().values().cloned().collect();
        // Another process (`lco-ext disable`, a second console) can switch an extension off or
        // withdraw consent in state.db: a running process that no longer passes the gate is
        // stopped (r24-RE-8). Looked at every 500 ms, not on every tick, and only for the two
        // reasons this is about (see `running_must_stop`).
        let check_gate = last_gate.elapsed() >= Duration::from_millis(500);
        if check_gate {
            last_gate = Instant::now();
            // the declarations (fields, priorities, badges, actions) follow such a change both
            // ways (`lco-ext enable` too), whether or not the extension runs
            host.follow_state_db(&mut last_dv);
        }
        for e in exts {
            if check_gate {
                let up =
                    e.rt.lock()
                        .unwrap()
                        .running
                        .as_ref()
                        .is_some_and(|r| !r.proc.rpc.is_dead());
                if up && host.running_must_stop(&e) {
                    host.stop_ext(&e, true);
                    continue;
                }
            }
            let Some(m) = e.manifest() else { continue };
            let idle = m.run.as_ref().map(|r| r.idle_exit_s()).unwrap_or(0);
            if idle == 0 {
                continue;
            }
            let stop = {
                let rt = e.rt.lock().unwrap();
                rt.running.as_ref().is_some_and(|r| {
                    !r.proc.rpc.is_dead()
                        && *r.inflight.lock().unwrap() == 0
                        && !r.activity.busy()
                        && r.last_used.lock().unwrap().elapsed() >= Duration::from_secs(idle)
                        && r.activity.since_last() >= Duration::from_secs(idle)
                })
            };
            if stop {
                host.stop_ext(&e, true);
            }
        }
    }
}

/// The registry's extension input (spec 5.3): what the enabled extensions declare, read by the
/// rule engine's registry and query threads without touching a process or state.db.
impl lco_base::ExtFieldSource for ExtHost {
    fn ext_fields(&self) -> Vec<lco_base::ExtFieldDecl> {
        self.inner.decls.read().unwrap().1.fields.clone()
    }
    /// The rows of `t_source_prio`: each enabled metadata extension's `[metadata] priority`
    /// (default 50) and each built-in source's priority. A disabled or removed extension is not
    /// listed, so its stored values rank at 0 at once, in rules as on the Details page (spec
    /// 5.4). An `enable` or `disable` written to state.db by another process (`lco-ext disable`)
    /// is followed within about 500 ms.
    fn source_priorities(&self) -> Vec<lco_base::SourcePriority> {
        self.inner.decls.read().unwrap().1.priorities.clone()
    }
    /// `ext_prio_gen`: moves when an extension is enabled, disabled, removed, or its manifest or
    /// priority changes (only when what the two lists above say changes).
    fn generation(&self) -> u64 {
        self.inner.decls.read().unwrap().0
    }
    fn ext_name(&self, id: &str) -> Option<String> {
        self.list().into_iter().find(|i| i.id == id).map(|i| i.name)
    }
    fn badge_decls(&self) -> Vec<lco_base::ExtBadgeDecl> {
        self.ext_badges()
            .into_iter()
            .map(|b| lco_base::ExtBadgeDecl {
                key: b.key,
                source: b.source,
                label: b.label,
                icon: b.icon,
                kind: b.kind,
                tone: b.tone,
                importance: b.importance,
                scope: b.scope,
                description: b.description,
                rule: b.rule.to_string(),
            })
            .collect()
    }
}
