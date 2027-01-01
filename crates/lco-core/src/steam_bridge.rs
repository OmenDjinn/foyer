//! The console's side of the Steam bridge: what the Millennium plugin `lutris-console` tells us about
//! Steam's game actions, and how the console answers.
//!
//! The plugin (in `steam-plugin/lutris-console`) runs inside Steam's own JS and watches the launch of a
//! game. It writes `state.json` into [`dir`] (atomically, every 2 s when idle and every 300 ms while an
//! action is active). It lists the active actions, the prompt Steam waits on (the agreement, the way
//! to start a game that has more than one, the Vulkan shader processing) and the appids that run. The
//! console answers by writing `answer.json` ([`answer`]); the plugin does it, deletes the file and puts
//! the answer's nonce in the next state's `ack` ([`acked`]).
//!
//! Nothing here accepts an agreement by itself: [`Answer::EulaAccept`] is only ever written after the
//! user pressed Accept, each time. Nothing here talks to Steam or signals a process.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Deserializer, Serialize};

/// The state file's name inside [`dir`].
pub const STATE_FILE: &str = "state.json";
/// The answer file's name inside [`dir`].
pub const ANSWER_FILE: &str = "answer.json";
/// A state older than this many milliseconds is a plugin that is gone (it beats at least every 2 s).
pub const ALIVE_MS: u64 = 6000;
/// The task name Steam reports while it processes Vulkan shaders.
pub const SHADER_TASK: &str = "ProcessingShaderCache";
/// The request name Steam raises for the agreement.
pub const EULA_REQUEST: &str = "ShowEula";
/// The request name Steam raises for a game with more than one launch option.
pub const START_REQUEST: &str = "ShowLaunchOption";

/// The protocol directory: `$XDG_RUNTIME_DIR/lutris-console/steam`, else `/tmp/lutris-console-<uid>/steam`.
pub fn dir() -> PathBuf {
    dir_from(
        std::env::var_os("XDG_RUNTIME_DIR"),
        nix::unistd::getuid().as_raw(),
    )
}

/// [`dir`] from its inputs.
pub fn dir_from(xdg_runtime: Option<std::ffi::OsString>, uid: u32) -> PathBuf {
    match xdg_runtime.filter(|v| !v.is_empty()) {
        Some(rt) => PathBuf::from(rt).join("lutris-console").join("steam"),
        None => PathBuf::from(format!("/tmp/lutris-console-{uid}")).join("steam"),
    }
}

/// A number the plugin may write as a number, a numeric string or null.
pub(crate) fn lenient_u64<'de, D: Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(match v {
        serde_json::Value::Number(n) => n
            .as_u64()
            .or_else(|| n.as_f64().filter(|f| *f >= 0.0).map(|f| f as u64))
            .unwrap_or(0),
        serde_json::Value::String(s) => s.trim().parse().unwrap_or(0),
        _ => 0,
    })
}

/// [`lenient_u64`] for an appid.
pub(crate) fn lenient_u32<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    lenient_u64(d).map(|n| u32::try_from(n).unwrap_or(0))
}

/// A string field that may be null.
pub(crate) fn lenient_string<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(Option::<String>::deserialize(d)?.unwrap_or_default())
}

/// The index of the start Steam remembers; -1 (or anything else that is no index) is none.
pub(crate) fn start_index<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u32>, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(v.as_f64()
        .filter(|f| *f >= 0.0 && f.fract() == 0.0 && *f <= f64::from(u32::MAX))
        .map(|f| f as u32))
}

/// One way to start a game: a launch option of Steam.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StartOption {
    /// Its index in Steam's list (what [`Answer::LaunchOption`] names).
    #[serde(deserialize_with = "lenient_u32")]
    pub index: u32,
    /// Steam's `ELaunchOptionType` (see [`crate::steam_starts`]).
    #[serde(rename = "type", deserialize_with = "lenient_u32")]
    pub kind: u32,
    /// Steam says it is for a VR headset.
    pub vr: bool,
    /// The name of Steam's own words for it (`#Steam_LaunchOption_Game`); empty when the game has its own.
    #[serde(deserialize_with = "lenient_string")]
    pub token: String,
    /// What Steam's own page says: the game's words, or Steam's in Steam's language.
    #[serde(deserialize_with = "lenient_string")]
    pub text: String,
}

/// One agreement Steam asks the user to accept for a game.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Eula {
    /// Steam's id of the agreement (for `MarkEulaAccepted`).
    #[serde(deserialize_with = "lenient_string")]
    pub id: String,
    /// Its version.
    #[serde(deserialize_with = "lenient_u32")]
    pub version: u32,
    /// Where the plugin read it from.
    #[serde(deserialize_with = "lenient_string")]
    pub url: String,
    /// The agreement as plain text (empty when the plugin could not fetch it; capped near 200 KB).
    #[serde(deserialize_with = "lenient_string")]
    pub text: String,
}

/// One game action of Steam (a launch, a verify) as the plugin sees it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SteamAction {
    /// Steam's action id (what answers refer to).
    #[serde(deserialize_with = "lenient_string")]
    pub id: String,
    /// The game's appid (for a non-Steam shortcut the 32-bit id the reaper's command line carries).
    #[serde(deserialize_with = "lenient_u32")]
    pub appid: u32,
    /// `LaunchApp`, `VerifyApp` and so on.
    #[serde(deserialize_with = "lenient_string")]
    pub action: String,
    /// The current task (`ConnectingToSteam`, `ProcessingShaderCache`, ...).
    #[serde(deserialize_with = "lenient_string")]
    pub task: String,
    /// What Steam waits for the user to decide (`ShowEula`, ...), if anything.
    pub request: Option<String>,
    /// Progress of the task: done units.
    #[serde(deserialize_with = "lenient_u64")]
    pub done: u64,
    /// Progress of the task: total units (0 when unknown).
    #[serde(deserialize_with = "lenient_u64")]
    pub total: u64,
    /// The agreements to show while `request` is `ShowEula`.
    pub eulas: Vec<Eula>,
    /// The ways to start the game while `request` is `ShowLaunchOption` (none: the plugin could not read them).
    pub starts: Vec<StartOption>,
    /// The one of them Steam remembers.
    #[serde(deserialize_with = "start_index")]
    pub start: Option<u32>,
    /// Unix milliseconds the plugin first saw the action.
    #[serde(deserialize_with = "lenient_u64")]
    pub since: u64,
}

/// What `state.json` holds. Unknown fields are ignored and missing ones are the default.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BridgeState {
    /// Protocol version (1).
    #[serde(deserialize_with = "lenient_u32")]
    pub v: u32,
    /// The plugin's version.
    #[serde(deserialize_with = "lenient_string")]
    pub plugin: String,
    /// Unix milliseconds of the write (the heartbeat).
    #[serde(deserialize_with = "lenient_u64")]
    pub at: u64,
    /// Nonce of the last answer the plugin handled.
    pub ack: Option<String>,
    /// The active game actions.
    pub actions: Vec<SteamAction>,
    /// Appids of the games Steam says run.
    pub running: Vec<u32>,
    /// The number of the newest [`crate::social::FILE`]; `None`: this plugin has no friends, or they do not work there.
    pub social: Option<u64>,
}

/// Reads and parses `dir/state.json`. `None` when it is missing or not valid JSON.
pub fn read_state(dir: &Path) -> Option<BridgeState> {
    let text = std::fs::read_to_string(dir.join(STATE_FILE)).ok()?;
    serde_json::from_str(&text).ok()
}

/// Unix milliseconds now.
pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// Is the plugin beating? True when `at` is within [`ALIVE_MS`] of `now_ms`.
pub fn alive(s: &BridgeState, now_ms: u64) -> bool {
    s.at != 0 && s.at.abs_diff(now_ms) <= ALIVE_MS
}

/// What Steam waits for, as far as the console shows it itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Prompt {
    /// The agreement of the game: show it, the user accepts or declines.
    Eula {
        /// The action to answer.
        action_id: String,
        /// The game.
        appid: u32,
        /// The agreements to show, in order.
        eulas: Vec<Eula>,
    },
    /// The game can be started in more than one way: the user chooses.
    Start {
        /// The action to answer.
        action_id: String,
        /// The game.
        appid: u32,
        /// The ways, as Steam lists them.
        starts: Vec<StartOption>,
        /// The one Steam remembers.
        start: Option<u32>,
    },
    /// "Processing Vulkan shaders": progress and a Skip.
    Shaders {
        /// The action to answer.
        action_id: String,
        /// The game.
        appid: u32,
        /// Shaders done.
        done: u64,
        /// Shaders in all (0 when unknown).
        total: u64,
    },
    /// Any other request: the console cannot answer it, so it shows Steam.
    Other {
        /// The action involved.
        action_id: String,
        /// The game.
        appid: u32,
        /// Steam's request name.
        request: String,
    },
}

/// The prompt of one action, if it has one.
fn prompt_of(a: &SteamAction) -> Option<Prompt> {
    let request = a
        .request
        .as_deref()
        .map(str::trim)
        .filter(|r| !r.is_empty());
    if request == Some(EULA_REQUEST) {
        return Some(Prompt::Eula {
            action_id: a.id.clone(),
            appid: a.appid,
            eulas: a.eulas.clone(),
        });
    }
    // without the options (the plugin could not read them) it is a request like any other
    if request == Some(START_REQUEST) && !a.starts.is_empty() {
        return Some(Prompt::Start {
            action_id: a.id.clone(),
            appid: a.appid,
            starts: a.starts.clone(),
            start: a.start,
        });
    }
    let shaders =
        a.task == SHADER_TASK || request.is_some_and(|r| r.to_ascii_lowercase().contains("shader"));
    if shaders {
        return Some(Prompt::Shaders {
            action_id: a.id.clone(),
            appid: a.appid,
            done: a.done,
            total: a.total,
        });
    }
    request.map(|r| Prompt::Other {
        action_id: a.id.clone(),
        appid: a.appid,
        request: r.to_string(),
    })
}

/// The first prompt among the actions (those of `appid` only when it is given).
pub fn pending_prompt(s: &BridgeState, appid: Option<u32>) -> Option<Prompt> {
    s.actions
        .iter()
        .filter(|a| appid.is_none_or(|id| a.appid == id))
        .find_map(prompt_of)
}

/// What the console tells the plugin to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// The user accepted the agreement.
    EulaAccept,
    /// The user declined it (the launch is cancelled).
    EulaDecline,
    /// Start the game this way.
    LaunchOption {
        /// [`StartOption::index`].
        index: u32,
        /// Steam remembers it and does not ask again (false: it forgets an older choice).
        remember: bool,
    },
    /// Skip the shader processing.
    SkipShaders,
    /// Cancel the launch.
    Cancel,
    /// Nothing in Steam: the console stops hiding Steam.
    ShowSteam,
}

impl Answer {
    /// The `do` value of `answer.json`.
    pub fn name(self) -> &'static str {
        match self {
            Answer::EulaAccept => "eula-accept",
            Answer::EulaDecline => "eula-decline",
            Answer::LaunchOption { .. } => "launch-option",
            Answer::SkipShaders => "skip-shaders",
            Answer::Cancel => "cancel",
            Answer::ShowSteam => "show-steam",
        }
    }
}

/// A fresh random-looking nonce (time, pid and a counter through sha256).
fn nonce() -> String {
    use sha2::{Digest, Sha256};
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let mut h = Sha256::new();
    h.update(now_ms().to_le_bytes());
    h.update(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.subsec_nanos())
            .to_le_bytes(),
    );
    h.update(std::process::id().to_le_bytes());
    h.update(COUNTER.fetch_add(1, Ordering::Relaxed).to_le_bytes());
    h.finalize()
        .iter()
        .take(8)
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Writes `dir/answer.json` (a temporary file, then a rename) and returns its nonce. The directory is
/// created when missing. A pending answer that the plugin has not taken yet is replaced.
pub fn answer(dir: &Path, action_id: &str, a: Answer) -> std::io::Result<String> {
    let mut body = serde_json::json!({ "id": action_id, "do": a.name() });
    if let Answer::LaunchOption { index, remember } = a {
        body["index"] = index.into();
        body["remember"] = remember.into();
    }
    write_answer(dir, body)
}

/// Asks the plugin to look up which start Steam remembers for a game now (`do: look-start`; it belongs to no
/// action). The plugin keeps what it finds for [`crate::steam_starts::known`]. An answer that is still on its
/// way is never replaced by this.
pub fn look_start(dir: &Path, appid: u32) -> std::io::Result<()> {
    if dir.join(ANSWER_FILE).exists() {
        return Ok(());
    }
    write_answer(
        dir,
        serde_json::json!({ "id": "", "do": "look-start", "appid": appid }),
    )
    .map(drop)
}

/// Writes `body` as `dir/answer.json`, with what every answer has, and returns its nonce.
fn write_answer(dir: &Path, mut body: serde_json::Value) -> std::io::Result<String> {
    std::fs::create_dir_all(dir)?;
    let nonce = nonce();
    body["v"] = 1.into();
    body["nonce"] = nonce.as_str().into();
    // the plugin drops an answer whose clock is more than 15 s off (or that has none)
    body["at"] = now_ms().into();
    replace(&dir.join(ANSWER_FILE), &body.to_string())?;
    Ok(nonce)
}

/// Writes a file in one go: a temporary file beside it, then a rename.
pub(crate) fn replace(file: &Path, text: &str) -> std::io::Result<()> {
    let mut tmp = file.as_os_str().to_owned();
    tmp.push(format!(".tmp{}", std::process::id()));
    let tmp = PathBuf::from(tmp);
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, file).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

/// Removes `dir/answer.json` when the plugin has not taken it: a stale Accept must never be applied
/// later. A missing file is fine.
pub fn clear_answer(dir: &Path) {
    if let Err(e) = std::fs::remove_file(dir.join(ANSWER_FILE))
        && e.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!("steam: answer.json was not removed: {e}");
    }
}

/// Did the plugin handle the answer with this nonce?
pub fn acked(s: &BridgeState, nonce: &str) -> bool {
    s.ack.as_deref() == Some(nonce)
}

#[cfg(test)]
#[path = "steam_bridge_tests.rs"]
mod tests;
