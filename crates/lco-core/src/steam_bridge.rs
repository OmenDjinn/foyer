//! The console's side of the Steam bridge: what the Millennium plugin `lutris-console` tells us about
//! Steam's game actions, and how the console answers.
//!
//! The plugin (in `steam-plugin/lutris-console`) runs inside Steam's own JS and watches the launch of a
//! game. It writes `state.json` into [`dir`] (atomically, every 2 s when idle and every 300 ms while an
//! action is active). It lists the active actions, the prompt Steam waits on (the agreement, the
//! Vulkan shader processing) and the appids that run. The console answers by writing `answer.json`
//! ([`answer`]); the plugin does it, deletes the file and puts the answer's nonce in the next state's
//! `ack` ([`acked`]).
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
fn lenient_u64<'de, D: Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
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
fn lenient_u32<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    lenient_u64(d).map(|n| u32::try_from(n).unwrap_or(0))
}

/// A string field that may be null.
fn lenient_string<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(Option::<String>::deserialize(d)?.unwrap_or_default())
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
    std::fs::create_dir_all(dir)?;
    let nonce = nonce();
    let body = serde_json::json!({
        "v": 1,
        "id": action_id,
        "do": a.name(),
        "nonce": nonce,
        // the plugin drops an answer whose clock is more than 15 s off (or that has none)
        "at": now_ms(),
    });
    let tmp = dir.join(format!("{ANSWER_FILE}.tmp{}", std::process::id()));
    std::fs::write(&tmp, body.to_string())?;
    if let Err(e) = std::fs::rename(&tmp, dir.join(ANSWER_FILE)) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(nonce)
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
