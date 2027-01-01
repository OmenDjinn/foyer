//! The Python helper of spec 4.4, seen from the console: where it is, how it is run, what it answers.
//!
//! The helper (`helper/lco_lutris_helper.py`, GPL-3.0-only because it imports Lutris) is one process per
//! call: JSON on stdin, **one line `LCO1 <json>` on stdout**, progress lines `LCO1 {"phase":...}` on
//! stderr, exit 0 on a reply, 2 on a refusal (a reply with a `code`), 1 on a crash of the helper (code
//! `internal`). Everything else on stdout or stderr is Lutris noise and goes to the debug log.
//!
//! * **One path.** [`HELPER_REL`] under the data home is the one place the helper is installed;
//!   `scripts/install.sh` asks the binary for it (`lutris-console --helper-path`).
//! * **A test never starts the installed helper** (spec 4.9): [`HelperCmd::installed`] gives a test run
//!   whose environment is not a fixture's a command that starts no process ([`HelperCmd::off`]), so a
//!   `cargo test` never runs the user's helper with the user's HOME.
//! * **Its own cache.** The child gets `XDG_CACHE_HOME=<data home>/lutris-console/helper-cache` (0700,
//!   created here), so importing Lutris never creates `~/.cache/lutris` or appends to the live
//!   `lutris.log`. Nothing else of the session environment changes (some option flags read DISPLAY).
//! * **The 10 s rule ends at `committing`** (D56): the helper is killed when it has not printed
//!   `LCO1 {"phase":"committing"}` within [`KILL_BEFORE_COMMITTING`]; after that line it is never killed,
//!   the console waits up to [`WAIT_AFTER_COMMITTING`] more and then leaves it to finish on its own (a
//!   thread reaps it); the save journal tells the next start what happened.
//! * **The journal reconcile** at start ([`reconcile_journal`]) asks the helper's `journal` call, which
//!   decides each open `begin` and closes it, and returns the `properties_edit` rows the caller writes.
//!
//! The process is started in its own process group, so a kill before `committing` also ends anything
//! the helper started; the kill is sent while the child is not yet reaped, so its pid cannot be reused.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{OsStr, OsString};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::policy::{LiveGuard, WritePolicy};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Value, json};

/// Where the helper is installed, relative to the data home (`$XDG_DATA_HOME`, default
/// `~/.local/share`). The one constant of spec 4.4; `lutris-console --helper-path` prints the full path.
pub const HELPER_REL: &str = "lutris-console/helper/lco_lutris_helper.py";
/// The helper of the part "lutris", in the version in use.
const PART_REL: &str = "lutris-console/components/lutris/current/tree/helper/lco_lutris_helper.py";
/// The console's data folder, relative to the data home (the same rule as the category backups).
pub const CONSOLE_REL: &str = "lutris-console";
/// The helper's own `XDG_CACHE_HOME`, relative to the console's data folder (spec 4.4, 0700).
pub const HELPER_CACHE: &str = "helper-cache";
/// The interpreter when the setting `lutris_python` is not set.
pub const DEFAULT_PYTHON: &str = lco_base::parts::SYSTEM_PYTHON;
/// The prefix of every protocol line.
pub const PREFIX: &str = "LCO1 ";
/// The kill timeout before the helper says `committing` (spec 4.4 step 6, D56).
pub const KILL_BEFORE_COMMITTING: Duration = Duration::from_secs(10);
/// How long the console still waits after `committing`; it never kills the helper then.
pub const WAIT_AFTER_COMMITTING: Duration = Duration::from_secs(30);
/// Test only: a fake helper script, run in place of the installed one (spec 10.1,
/// `ui_properties_helper_hang`). Honoured only under [`WritePolicy::Fixture`]
/// ([`HelperCmd::use_test_helper`]).
pub const ENV_HELPER_CMD: &str = "LCO_HELPER_CMD";
/// Test only, with [`ENV_HELPER_CMD`]: the kill timeout before `committing` in milliseconds (the
/// 10 s rule, shortened).
pub const ENV_HELPER_KILL_MS: &str = "LCO_HELPER_KILL_MS";
/// The reply line is at most this long (a `schema` reply of a big runner is ~100 KB).
const MAX_STDOUT: usize = 8 * 1024 * 1024;
/// The stderr text kept for the debug log.
const MAX_STDERR: usize = 256 * 1024;
/// How long the readers may take to see the end of the pipes after the helper exited (a grandchild that
/// keeps a pipe open must not hang the console).
const DRAIN: Duration = Duration::from_secs(2);
/// The poll step of the wait loop.
const POLL: Duration = Duration::from_millis(15);

// ---------------------------------------------------------------------------------------------------
// Paths

/// The data home: `$XDG_DATA_HOME` when it is absolute, else `$HOME/.local/share` (the XDG rule; the
/// same rule as [`crate::categories::backup_dir`]).
pub fn data_home_with(get: &dyn Fn(&str) -> Option<OsString>) -> PathBuf {
    get("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| get("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("/"))
}

/// [`data_home_with`] on the process environment.
pub fn data_home() -> PathBuf {
    data_home_with(&|k| std::env::var_os(k))
}

/// `<data home>/lutris-console`.
pub fn console_data_dir() -> PathBuf {
    data_home().join(CONSOLE_REL)
}

/// The installed helper: the system package's when this program came with one, else `<data home>/` +
/// [`HELPER_REL`].
pub fn helper_path() -> PathBuf {
    helper_in(&data_home())
}

/// [`helper_path`] for a data home.
/// The one that came with the Lutris in use goes before it (the part "lutris", docs/components.md): the two belong together.
fn helper_in(data_home: &Path) -> PathBuf {
    let part = data_home.join(PART_REL);
    if part.is_file() {
        return part;
    }
    lco_base::installed::share("helper/lco_lutris_helper.py")
        .unwrap_or_else(|| data_home.join(HELPER_REL))
}

/// The folder of the save journal under a data home (`backups/journal`, one `<game_key>.jsonl` each).
pub fn journal_dir_in(data_home: &Path) -> PathBuf {
    data_home.join(CONSOLE_REL).join("backups").join("journal")
}

/// Create `dir` (and missing parents) and make `dir` itself 0700.
fn ensure_private_dir(dir: &Path) -> std::io::Result<()> {
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)?;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
}

// ---------------------------------------------------------------------------------------------------
// Errors

/// A refusal of the helper: a reply with `code` and exit code 2 (spec 4.4 step 9, 6.2).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Refusal {
    /// One of the codes of 6.2 (`changed-outside`, `corrupt-config`, ..., `not-installed`) or one the
    /// helper adds (`import-failed`, `config-dir-appeared`).
    pub code: String,
    /// A plain sentence for the debug log; the UI shows its own line per code.
    #[serde(default)]
    pub error: String,
    /// The option (`section.key`) or request field a `bad-value` or `env-copy-inherited` names.
    #[serde(default)]
    pub key: Option<String>,
    /// What a `bad-value` expected.
    #[serde(default)]
    pub expected: Option<String>,
    /// The backup a late `changed-outside` already made (step 7).
    #[serde(default)]
    pub backup: Option<String>,
}

/// Why a helper call gave no usable reply. [`HelperError::cause`] is the line `--check-helper` prints and
/// the Properties page shows after "Lutris options are not available".
#[derive(Debug, Clone, PartialEq)]
pub enum HelperError {
    /// The helper file is not there.
    Missing(PathBuf),
    /// The interpreter is not there.
    PythonMissing(PathBuf),
    /// The process could not be started for another reason, or its cache folder could not be made.
    Spawn(String),
    /// No reply in time. `committing` false: killed before the write began (nothing changed);
    /// true: the helper is still writing and was left to finish (the journal settles it).
    Timeout {
        /// The helper had printed `committing`.
        committing: bool,
    },
    /// The helper ended without a reply line.
    NoReply {
        /// Its exit code (None: killed by a signal).
        status: Option<i32>,
        /// The end of its stderr.
        stderr_tail: String,
    },
    /// The helper refused (exit 2).
    Refused(Refusal),
    /// The helper crashed (exit 1, code `internal`): a bug, the traceback is in the debug log.
    Internal(String),
    /// A reply that does not follow the protocol or does not have the expected fields.
    BadReply(String),
    /// The write was not started: the [`WritePolicy`] or the live-round guard does not allow it (spec 4.9,
    /// 11). No process ran and nothing changed; the text says why.
    NotWritten(String),
    /// The command starts no process ([`HelperCmd::off`]: a test run outside a fixture, spec 4.9). No
    /// process ran and nothing was created or read; the text says why.
    Off(String),
}

impl HelperError {
    /// The one cause line (spec 4.4, D73): `helper file missing at <path>`, `python <path> not found`,
    /// `import lutris failed: <text>`, `timeout`, or a short text for the other cases.
    pub fn cause(&self) -> String {
        match self {
            HelperError::Missing(p) => format!("helper file missing at {}", p.display()),
            HelperError::PythonMissing(p) => format!("python {} not found", p.display()),
            HelperError::Spawn(e) => format!("the helper could not be started: {e}"),
            HelperError::Timeout { .. } => "timeout".to_string(),
            HelperError::NoReply {
                status,
                stderr_tail,
            } => {
                let code = status.map_or_else(|| "a signal".to_string(), |c| format!("exit {c}"));
                let tail = stderr_tail.lines().last().unwrap_or("").trim();
                if tail.is_empty() {
                    format!("the helper gave no reply ({code})")
                } else {
                    format!("the helper gave no reply ({code}): {tail}")
                }
            }
            HelperError::Refused(r) if r.code == "import-failed" => r.error.clone(),
            HelperError::Refused(r) => format!("{}: {}", r.code, r.error),
            HelperError::Internal(e) => format!("the helper failed: {e}"),
            HelperError::BadReply(e) => format!("bad reply from the helper: {e}"),
            HelperError::NotWritten(e) => format!("not written: {e}"),
            HelperError::Off(e) => format!("the helper is not started: {e}"),
        }
    }

    /// The helper itself did not work, or could not load Lutris: a no to what was asked is none of these.
    pub fn is_fault(&self) -> bool {
        match self {
            HelperError::Missing(_)
            | HelperError::Spawn(_)
            | HelperError::NoReply { .. }
            | HelperError::Internal(_)
            | HelperError::BadReply(_) => true,
            HelperError::Refused(r) => r.code == "import-failed",
            _ => false,
        }
    }

    /// The refusal code, when the helper refused.
    pub fn code(&self) -> Option<&str> {
        match self {
            HelperError::Refused(r) => Some(&r.code),
            _ => None,
        }
    }
}

impl std::fmt::Display for HelperError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.cause())
    }
}

impl std::error::Error for HelperError {}

// ---------------------------------------------------------------------------------------------------
// Typed replies

/// `info` (spec 4.4).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Info {
    /// The helper's own version.
    pub helper_version: String,
    /// `sys.executable` of the helper.
    #[serde(default)]
    pub python: String,
    /// False when `import lutris` failed; Properties is then unavailable.
    pub ok: bool,
    /// `lutris.__version__` (absent when the import failed).
    #[serde(default)]
    pub lutris_version: Option<String>,
    /// The version is in the helper's tested list; false shows the "Not tested" banner.
    #[serde(default)]
    pub tested: bool,
    /// `cache_dir` of the user's `lutris.conf`, when it sets one (shown once).
    #[serde(default)]
    pub cache_dir_custom: Option<String>,
    /// `import lutris failed: <text>` when `ok` is false.
    #[serde(default)]
    pub cause: Option<String>,
}

/// A file and its hash, as the helper read or wrote it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct FileRef {
    /// The yml path.
    pub path: String,
    /// sha256 of the whole file, hex.
    pub sha256: String,
    /// mtime (schema only).
    #[serde(default)]
    pub mtime: Option<f64>,
}

/// Where an inherited value of a mapping comes from.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct InheritedValue {
    /// The value.
    pub value: Value,
    /// `system`, `runner` or `default`.
    pub source: String,
}

/// One choice of an option. Lutris writes a pair, a list or a plain value; the helper makes this of all three
/// (`choices_of` in `helper/lco_helper/lutris_side.py`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Choice {
    /// What the user reads.
    pub label: String,
    /// What the option is set to, of its own type: the helper keeps 2 and "2" apart.
    pub value: Value,
}

/// One option of a `schema` reply (spec 4.4): Lutris's own fields, evaluated by the helper.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct OptionInfo {
    /// The option key.
    pub key: String,
    /// `game`, `runner` or `system`.
    pub section: String,
    /// Lutris's own type name, unchanged (D68); None when Lutris gives none (then it is command-like).
    #[serde(rename = "type", default)]
    pub kind: Option<String>,
    /// Label.
    #[serde(default)]
    pub label: String,
    /// Help text.
    #[serde(default)]
    pub help: String,
    /// Lutris's section heading of the option (`section` in Lutris's option dict).
    #[serde(default)]
    pub group: String,
    /// The default, evaluated.
    #[serde(default)]
    pub default: Value,
    /// The choices, evaluated; None when the option has none.
    #[serde(default)]
    pub choices: Option<Vec<Choice>>,
    /// Lutris's `available` flag.
    #[serde(default)]
    pub available: Value,
    /// Lutris's `visible` flag.
    #[serde(default)]
    pub visible: Value,
    /// Lutris's `condition` flag.
    #[serde(default)]
    pub enabled: Value,
    /// Lutris marks it advanced.
    #[serde(default)]
    pub advanced: bool,
    /// The effective value.
    #[serde(default)]
    pub value: Value,
    /// What the game file holds: None when the key is not in the file (a present `null` is `Some(Null)`).
    #[serde(default, deserialize_with = "present")]
    pub raw: Option<Value>,
    /// `default`, `system`, `runner`, or None (the game file holds it).
    #[serde(default)]
    pub inherited_from: Option<String>,
    /// For a mapping (`system.env`, `runner.overrides`): the merged lower levels, per entry.
    #[serde(default)]
    pub inherited: Option<BTreeMap<String, InheritedValue>>,
    /// Lutris's `conditional_on`.
    #[serde(default)]
    pub conditional_on: Option<Value>,
    /// `range` bounds.
    #[serde(default)]
    pub min: Option<Value>,
    /// `range` bounds.
    #[serde(default)]
    pub max: Option<Value>,
}

fn present<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Value>, D::Error> {
    Value::deserialize(d).map(Some)
}

/// `schema` (spec 4.4).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Schema {
    /// The Lutris game id.
    pub lutris_id: i64,
    /// The game name in pga.db.
    #[serde(default)]
    pub name: Option<String>,
    /// The runner slug.
    pub runner: String,
    /// The config name (looked up in pga.db for this call).
    pub configpath: String,
    /// The game file with its sha256: `apply` and `restore` send it back as `expect`.
    pub file: FileRef,
    /// Every option of the game, runner and system sections.
    pub options: Vec<OptionInfo>,
    /// The helper's version.
    pub helper_version: String,
    /// Lutris's version.
    #[serde(default)]
    pub lutris_version: String,
    /// The Lutris version is a tested one.
    #[serde(default)]
    pub tested: bool,
    /// `global-schema` only: the runner's own file (`runners/<slug>.yml`); `file` is then `system.yml`.
    #[serde(default)]
    pub runner_file: Option<FileRef>,
    /// `global-schema` only: the `system:` section of the runner's own file, which wins over the global
    /// options for every game of that runner.
    #[serde(default)]
    pub runner_system: Option<serde_json::Map<String, Value>>,
}

impl Schema {
    /// The option `section.key`.
    pub fn option(&self, section: &str, key: &str) -> Option<&OptionInfo> {
        self.options
            .iter()
            .find(|o| o.section == section && o.key == key)
    }
}

/// `apply` and `unchanged`/`changed`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ApplyStatus {
    /// Written and verified.
    Changed,
    /// Every asked value was already in the file: no backup, no journal, no write.
    Unchanged,
}

/// The `apply` reply.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ApplyReply {
    /// Changed or unchanged.
    pub status: ApplyStatus,
    /// The backup taken before the write (changed only).
    #[serde(default)]
    pub backup: Option<String>,
    /// The file after the call.
    pub file: FileRef,
    /// The config name.
    #[serde(default)]
    pub configpath: Option<String>,
    /// `{section: {key: [old, new]}}`, masked (D40).
    #[serde(default)]
    pub changes: Option<Value>,
    /// The helper's version.
    #[serde(default)]
    pub helper_version: Option<String>,
    /// Lutris's version.
    #[serde(default)]
    pub lutris_version: Option<String>,
    /// A stale `<yml>.tmp` (older than 10 s) was removed (D56).
    #[serde(default)]
    pub stale_tmp_removed: bool,
}

/// The `global-apply` reply.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct GlobalApplyReply {
    /// Changed or unchanged.
    pub status: ApplyStatus,
    /// `{part: backup file name}` of the files written (`system`, `runner`).
    #[serde(default)]
    pub backups: BTreeMap<String, String>,
    /// `{part: file}` after the call (changed only).
    #[serde(default)]
    pub files: BTreeMap<String, FileRef>,
    /// `{part: {key: [old, new]}}`, masked.
    #[serde(default)]
    pub changes: Option<Value>,
}

/// A `global-apply` request: the global options of `system.yml` and `runners/<runner>.yml`.
#[derive(Debug, Clone)]
pub struct GlobalApplyRequest<'a> {
    /// The Lutris data folder the console resolved.
    pub root: &'a Path,
    /// The runner slug (`wine`).
    pub runner: &'a str,
    /// `{part: sha256}` from the last `global-schema` (`""`: the file did not exist).
    pub expect: BTreeMap<String, String>,
    /// `{part: {key: value or null}}`; part is `system` or `runner`.
    pub changes: BTreeMap<String, BTreeMap<String, Value>>,
}

/// The `restore` reply.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct RestoreReply {
    /// The backup of the file just replaced.
    pub backup: String,
    /// The backup that was put back.
    pub restored: String,
    /// The file after the call.
    pub file: FileRef,
    /// The config name (the destination).
    pub configpath: String,
    /// The top-level differences, masked.
    #[serde(default)]
    pub changes: Option<Value>,
    /// The helper's version.
    #[serde(default)]
    pub helper_version: Option<String>,
    /// Lutris's version.
    #[serde(default)]
    pub lutris_version: Option<String>,
}

/// One backup of `list-backups`, newest first.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct BackupEntry {
    /// The file name.
    pub name: String,
    /// The UTC time in the name, seconds.
    #[serde(default)]
    pub at: Option<i64>,
    /// Size in bytes.
    #[serde(default)]
    pub size: u64,
    /// The config name in the file name.
    pub configpath_in_name: String,
    /// Same install as the game's current config (its timestamp suffix matches).
    pub restorable: bool,
    /// The oldest backup ("Original").
    #[serde(default)]
    pub original: bool,
}

#[derive(Deserialize)]
struct BackupList {
    backups: Vec<BackupEntry>,
}

/// What the journal reconcile decided for one open `begin` (spec 4.4 step 6, D56).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum JournalResult {
    /// The file still has its old content: the save never happened, the line was dropped.
    Dropped,
    /// The file holds the asked values (or the restored backup): row `recovered`.
    Recovered,
    /// Anything else: row `interrupted`, notice "A save of <game> was interrupted. The backup is kept."
    Interrupted,
    /// A helper still holds the game's lock: left alone, looked at again when that game's Properties opens.
    Live,
}

/// One entry of the helper's `journal` reply.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct JournalEntry {
    /// The game key (also the journal file name).
    pub game_key: String,
    /// The `begin` id (the backup name).
    #[serde(default)]
    pub id: Option<String>,
    /// The decision.
    pub result: JournalResult,
    /// The Lutris game id at the time of the save.
    #[serde(default)]
    pub lutris_id: Option<i64>,
    /// The config name at the time of the save.
    #[serde(default)]
    pub configpath: Option<String>,
    /// The backup taken before the write.
    #[serde(default)]
    pub backup: Option<String>,
    /// `apply` or `restore`.
    #[serde(default)]
    pub kind: Option<String>,
    /// The masked changes of the `begin` line.
    #[serde(default)]
    pub changes: Option<Value>,
    /// The file's hash before.
    #[serde(default)]
    pub before_sha256: Option<String>,
    /// The file's hash now (None when it is missing).
    #[serde(default)]
    pub after_sha256: Option<String>,
    /// The helper version that wrote the `begin`.
    #[serde(default)]
    pub helper_version: Option<String>,
    /// The Lutris version at that time.
    #[serde(default)]
    pub lutris_version: Option<String>,
    /// When the save started, seconds.
    #[serde(default)]
    pub at: Option<i64>,
}

#[derive(Deserialize)]
struct JournalReply {
    entries: Vec<JournalEntry>,
}

// ---------------------------------------------------------------------------------------------------
// properties_edit rows (written by the console from a reply, spec 4.4 step 9; table of 0005)

/// `properties_edit.result` (the CHECK list of `docs/state-db/0005_phase4.sql`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum EditResult {
    /// A save that the helper verified.
    Ok,
    /// A refusal.
    Refused,
    /// A `changed-outside` refusal.
    Conflict,
    /// The verify failed and the old file was put back.
    VerifyFailed,
    /// A restore.
    Restored,
    /// The console found its saved values gone (a stale Lutris Configure save).
    Overwritten,
    /// Found by the journal reconcile: the save landed.
    Recovered,
    /// Found by the journal reconcile: neither the old file nor the asked values.
    Interrupted,
}

impl EditResult {
    /// The text stored in `properties_edit.result`.
    pub fn as_str(self) -> &'static str {
        match self {
            EditResult::Ok => "ok",
            EditResult::Refused => "refused",
            EditResult::Conflict => "conflict",
            EditResult::VerifyFailed => "verify-failed",
            EditResult::Restored => "restored",
            EditResult::Overwritten => "overwritten",
            EditResult::Recovered => "recovered",
            EditResult::Interrupted => "interrupted",
        }
    }

    /// Every value, in the order of the CHECK list.
    pub const ALL: [EditResult; 8] = [
        EditResult::Ok,
        EditResult::Refused,
        EditResult::Conflict,
        EditResult::VerifyFailed,
        EditResult::Restored,
        EditResult::Overwritten,
        EditResult::Recovered,
        EditResult::Interrupted,
    ];
}

/// One `properties_edit` row, ready for the state database (the caller inserts it; lco-core does not
/// open state.db).
#[derive(Debug, Clone, PartialEq)]
pub struct EditRow {
    /// `game_key`.
    pub game_key: String,
    /// The Lutris id at the time (for the notice's game name; not a column).
    pub lutris_id: Option<i64>,
    /// `configpath`.
    pub configpath: String,
    /// `at`, seconds.
    pub at: i64,
    /// `helper_version`.
    pub helper_version: String,
    /// `lutris_version`.
    pub lutris_version: String,
    /// `backup_path`: the full path of the backup taken before the write.
    pub backup_path: String,
    /// `changes`: JSON `{"game":{"args":["old","new"]}}`, masked by the helper.
    pub changes: String,
    /// `result`.
    pub result: EditResult,
}

fn backup_path(data_home: &Path, game_key: &str, backup: &str) -> String {
    data_home
        .join(CONSOLE_REL)
        .join("backups/games")
        .join(game_key)
        .join(backup)
        .to_string_lossy()
        .into_owned()
}

fn changes_text(changes: &Option<Value>) -> String {
    changes
        .as_ref()
        .filter(|v| !v.is_null())
        .map_or_else(|| "{}".to_string(), |v| v.to_string())
}

// ---------------------------------------------------------------------------------------------------
// The call

/// What one helper process left behind, before it is read as a reply.
#[derive(Debug, Clone)]
pub struct RawOutput {
    /// Exit code (None: a signal).
    pub status: Option<i32>,
    /// The reply line's JSON, when there was exactly one.
    pub reply: Option<Value>,
    /// The stderr text (capped), for the debug log.
    pub stderr: String,
    /// The helper printed `committing`.
    pub committing: bool,
}

/// How to run the helper. [`HelperCmd::installed`] is the console's; tests build one with their own
/// script, data home and environment.
#[derive(Debug, Clone)]
pub struct HelperCmd {
    /// The interpreter (`/usr/bin/python3`, or the setting `lutris_python`).
    pub python: PathBuf,
    /// The helper script.
    pub script: PathBuf,
    /// It is the installed one: while the console runs, another version of Lutris may bring another helper.
    pub follow: bool,
    /// The data home the helper's cache folder and the backups live under.
    pub data_home: PathBuf,
    /// Variables set for the child on top of the session environment (tests).
    pub env: Vec<(OsString, OsString)>,
    /// Variables removed from the child's environment (tests).
    pub env_remove: Vec<OsString>,
    /// [`KILL_BEFORE_COMMITTING`] (tests shorten it).
    pub kill_after: Duration,
    /// [`WAIT_AFTER_COMMITTING`] (tests shorten it).
    pub wait_after_commit: Duration,
    /// The live-round guard of the yml writes ([`LiveGuard::from_env`] when built; spec 11).
    pub live: LiveGuard,
    /// Set when this command starts no process ([`HelperCmd::off`]): every call fails with
    /// [`HelperError::Off`] before anything is created, read or run. The text says why.
    pub off: Option<String>,
}

enum Event {
    Committing,
    StdoutEnd,
    StderrEnd,
}

#[derive(Default)]
struct Seen {
    committed_at: Option<Instant>,
    out_end: bool,
    err_end: bool,
}

impl Seen {
    fn note(&mut self, ev: Event) {
        match ev {
            Event::Committing => {
                self.committed_at.get_or_insert_with(Instant::now);
            }
            Event::StdoutEnd => self.out_end = true,
            Event::StderrEnd => self.err_end = true,
        }
    }
}

impl HelperCmd {
    /// The installed helper at [`helper_path`], run with `python` (None: [`DEFAULT_PYTHON`]).
    /// `test_mode` is the run's test mode ([`crate::policy::is_test_mode`]); this crate's own unit
    /// tests always count as one, and a caller in another crate adds its own `cfg!(test)` (lco-ui's
    /// `installed_helper`). A test run gets the installed helper only when its environment is a
    /// fixture's ([`crate::policy::fixture_env_with`]); else a command that starts no process
    /// ([`HelperCmd::off`]), so a test never starts the user's installed helper (spec 4.9).
    pub fn installed(python: Option<&Path>, test_mode: bool) -> Self {
        HelperCmd::installed_with(
            python,
            test_mode || cfg!(test),
            &|k| std::env::var_os(k),
            crate::policy::passwd_home().as_deref(),
        )
    }

    /// [`HelperCmd::installed`] with the environment lookup and the passwd home given (tests).
    pub fn installed_with(
        python: Option<&Path>,
        test_mode: bool,
        get: &dyn Fn(&str) -> Option<OsString>,
        passwd_home: Option<&Path>,
    ) -> Self {
        let python = python.map_or_else(|| PathBuf::from(DEFAULT_PYTHON), Path::to_path_buf);
        if test_mode && let Err(why) = crate::policy::fixture_env_with(get, passwd_home) {
            tracing::info!("the installed helper is not started: a test run outside a fixture");
            return HelperCmd::off(python, format!("a test run outside a fixture: {why}"));
        }
        let home = data_home_with(get);
        HelperCmd {
            follow: true,
            ..HelperCmd::new(python, helper_in(&home), home)
        }
    }

    /// A command for `script` with `python`, the cache under `data_home`, the default timeouts.
    pub fn new(python: PathBuf, script: PathBuf, data_home: PathBuf) -> Self {
        HelperCmd {
            python,
            script,
            follow: false,
            data_home,
            env: Vec::new(),
            env_remove: Vec::new(),
            kill_after: KILL_BEFORE_COMMITTING,
            wait_after_commit: WAIT_AFTER_COMMITTING,
            live: LiveGuard::from_env(),
            off: None,
        }
    }

    /// A command that starts no process (spec 4.9): every call fails with [`HelperError::Off`] and
    /// the text `why`, before anything is created, read or run. Its script and data home are empty,
    /// so it names no file of anyone's data home.
    pub fn off(python: PathBuf, why: String) -> Self {
        HelperCmd {
            off: Some(why),
            ..HelperCmd::new(python, PathBuf::new(), PathBuf::new())
        }
    }

    /// Run the fake helper that [`ENV_HELPER_CMD`] names (read through `get`, the environment in the
    /// app) in place of [`HelperCmd::script`], with the kill timeout of [`ENV_HELPER_KILL_MS`] when it
    /// is set. Only under [`WritePolicy::Fixture`]: under any other policy both are ignored and a
    /// warning is logged, so the user's own Lutris data is only ever written by the installed helper.
    /// A command that starts no process ([`HelperCmd::off`]) stays one. True when the fake is used.
    pub fn use_test_helper(
        &mut self,
        policy: &WritePolicy,
        get: &dyn Fn(&str) -> Option<OsString>,
    ) -> bool {
        let Some(fake) = get(ENV_HELPER_CMD).filter(|v| !v.is_empty()) else {
            return false;
        };
        if self.off.is_some() {
            tracing::warn!("{ENV_HELPER_CMD} is ignored: this test run starts no helper");
            return false;
        }
        if !matches!(policy, WritePolicy::Fixture(_)) {
            tracing::warn!(
                "{ENV_HELPER_CMD} is ignored: only a run on a fixture may use another helper"
            );
            return false;
        }
        self.script = PathBuf::from(fake);
        self.follow = false;
        if let Some(ms) = get(ENV_HELPER_KILL_MS).and_then(|v| v.to_str()?.parse::<u64>().ok()) {
            self.kill_after = Duration::from_millis(ms);
        }
        tracing::info!(script = %self.script.display(), "{ENV_HELPER_CMD}: the test helper runs");
        true
    }

    /// The helper's `XDG_CACHE_HOME`.
    pub fn cache_dir(&self) -> PathBuf {
        self.data_home.join(CONSOLE_REL).join(HELPER_CACHE)
    }

    /// The journal folder the helper writes under this data home.
    pub fn journal_dir(&self) -> PathBuf {
        journal_dir_in(&self.data_home)
    }

    /// Run one call and return what the process left: the reply line (if exactly one), the exit code and
    /// stderr. Applies the 10 s rule. Errors only for a command that starts no process
    /// ([`HelperError::Off`], checked first), a missing file, a missing interpreter, a spawn failure,
    /// a timeout, or a protocol break (two reply lines, a line that is not a JSON object).
    pub fn run(&self, request: &Value) -> Result<RawOutput, HelperError> {
        if let Some(why) = &self.off {
            return Err(HelperError::Off(why.clone()));
        }
        let script = match self.follow {
            true => helper_in(&self.data_home),
            false => self.script.clone(),
        };
        if !script.is_file() {
            return Err(HelperError::Missing(script));
        }
        // (our own Lutris brings one along)
        let own = self.follow && self.python == *DEFAULT_PYTHON;
        if !own && self.python.components().count() > 1 && !self.python.exists() {
            return Err(HelperError::PythonMissing(self.python.clone()));
        }
        let cache = self.cache_dir();
        ensure_private_dir(&cache)
            .map_err(|e| HelperError::Spawn(format!("{}: {e}", cache.display())))?;
        // it imports the Lutris beside it, which may run on a Python of its own
        let beside = script.ancestors().nth(2);
        let python = match beside.filter(|_| self.follow && self.python == *DEFAULT_PYTHON) {
            Some(tree) => lco_base::parts::lutris_python_in(tree),
            None => self.python.clone(),
        };
        let mut cmd = Command::new(&python);
        cmd.arg("-I")
            .arg(&script)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0);
        for k in &self.env_remove {
            cmd.env_remove(k);
        }
        for (k, v) in &self.env {
            cmd.env(k, v);
        }
        cmd.env("XDG_CACHE_HOME", &cache);
        let mut child = cmd.spawn().map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                HelperError::PythonMissing(self.python.clone())
            } else {
                HelperError::Spawn(e.to_string())
            }
        })?;
        let pid = child.id();
        let body = serde_json::to_vec(request).map_err(|e| HelperError::Spawn(e.to_string()))?;
        let (tx, rx) = mpsc::channel::<Event>();
        let out_buf = Arc::new(Mutex::new(Vec::<u8>::new()));
        let err_buf = Arc::new(Mutex::new(Vec::<u8>::new()));
        if let Some(mut stdin) = child.stdin.take() {
            // A helper that dies before reading gives EPIPE here; its exit says why.
            std::thread::spawn(move || {
                let _ = stdin.write_all(&body);
            });
        }
        if let Some(mut stdout) = child.stdout.take() {
            let (buf, tx) = (out_buf.clone(), tx.clone());
            std::thread::spawn(move || {
                let mut chunk = [0u8; 16 * 1024];
                loop {
                    match stdout.read(&mut chunk) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => {
                            let mut b = buf.lock().unwrap_or_else(|p| p.into_inner());
                            let room = MAX_STDOUT.saturating_sub(b.len());
                            b.extend_from_slice(&chunk[..n.min(room)]);
                        }
                    }
                }
                let _ = tx.send(Event::StdoutEnd);
            });
        }
        if let Some(stderr) = child.stderr.take() {
            let (buf, tx) = (err_buf.clone(), tx.clone());
            std::thread::spawn(move || {
                let mut reader = BufReader::new(stderr);
                let mut line = Vec::new();
                loop {
                    line.clear();
                    match reader.read_until(b'\n', &mut line) {
                        Ok(0) | Err(_) => break,
                        Ok(_) => {
                            if is_committing(&line) {
                                let _ = tx.send(Event::Committing);
                            }
                            let mut b = buf.lock().unwrap_or_else(|p| p.into_inner());
                            let room = MAX_STDERR.saturating_sub(b.len());
                            b.extend_from_slice(&line[..line.len().min(room)]);
                        }
                    }
                }
                let _ = tx.send(Event::StderrEnd);
            });
        }
        drop(tx);

        let start = Instant::now();
        let mut seen = Seen::default();
        let status: ExitStatus = loop {
            match child.try_wait() {
                Ok(Some(st)) => break st,
                Ok(None) => {}
                Err(e) => return Err(HelperError::Spawn(e.to_string())),
            }
            // Events that already arrived count before the clock is read (a `committing` line that came
            // just before the deadline still ends the kill timeout).
            while let Ok(ev) = rx.try_recv() {
                seen.note(ev);
            }
            let now = Instant::now();
            let deadline = match seen.committed_at {
                None => start + self.kill_after,
                Some(t) => t + self.wait_after_commit,
            };
            if now >= deadline {
                if seen.committed_at.is_none() {
                    // Before `committing` nothing has been written: kill the helper and what it started
                    // (its own process group; the child is not reaped yet, so the id is still its own).
                    let _ = nix::sys::signal::killpg(
                        nix::unistd::Pid::from_raw(pid as i32),
                        nix::sys::signal::Signal::SIGKILL,
                    );
                    let _ = child.kill();
                    let _ = child.wait();
                    tracing::warn!(pid, "lutris helper killed: no answer before committing");
                    return Err(HelperError::Timeout { committing: false });
                }
                // Writing: never killed. A thread reaps it when it ends; the journal settles the result.
                tracing::warn!(
                    pid,
                    "lutris helper still writing after the wait; left to finish"
                );
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
                return Err(HelperError::Timeout { committing: true });
            }
            if let Ok(ev) = rx.recv_timeout((deadline - now).min(POLL)) {
                seen.note(ev);
            }
        };
        let drain_until = Instant::now() + DRAIN;
        while !(seen.out_end && seen.err_end) {
            let now = Instant::now();
            if now >= drain_until {
                break;
            }
            match rx.recv_timeout(drain_until - now) {
                Ok(ev) => seen.note(ev),
                Err(_) => break,
            }
        }
        let stdout = std::mem::take(&mut *out_buf.lock().unwrap_or_else(|p| p.into_inner()));
        let stderr = String::from_utf8_lossy(&err_buf.lock().unwrap_or_else(|p| p.into_inner()))
            .into_owned();
        if !stderr.trim().is_empty() {
            tracing::debug!(target: "lco_core::lutris_helper", "helper stderr:\n{stderr}");
        }
        Ok(RawOutput {
            status: status.code(),
            reply: reply_line(&stdout)?,
            stderr,
            committing: seen.committed_at.is_some(),
        })
    }

    /// Run one call and read the reply by the exit-code rules: exit 0 and a reply without `code` is the
    /// answer; exit 2 and a reply with `code` is [`HelperError::Refused`]; exit 1 and code `internal` is
    /// [`HelperError::Internal`]; anything else is [`HelperError::NoReply`] or [`HelperError::BadReply`].
    pub fn call(&self, request: &Value) -> Result<Value, HelperError> {
        interpret(self.run(request)?)
    }

    fn call_typed<T: DeserializeOwned>(&self, request: Value) -> Result<T, HelperError> {
        let method = request
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or("?")
            .to_string();
        let v = self.call(&request)?;
        serde_json::from_value(v).map_err(|e| HelperError::BadReply(format!("{method}: {e}")))
    }

    /// `info`: the call `--check-helper` and the Properties page make.
    pub fn info(&self) -> Result<Info, HelperError> {
        self.call_typed(json!({"method": "info"}))
    }

    /// `schema` of one game; `root` is the Lutris data folder the console resolved.
    pub fn schema(&self, root: &Path, lutris_id: i64) -> Result<Schema, HelperError> {
        self.call_typed(json!({"method": "schema", "root": root, "lutris_id": lutris_id}))
    }

    /// `apply` (spec 4.4 steps 0 to 8), after `policy` and the live-round guard allow a write of this
    /// game's yml in `req.root` ([`WritePolicy::check_yml_save`]); else [`HelperError::NotWritten`] and no
    /// process is started.
    pub fn apply(
        &self,
        policy: &WritePolicy,
        req: &ApplyRequest,
    ) -> Result<ApplyReply, HelperError> {
        self.may_write(policy, req.root, req.lutris_id)?;
        self.call_typed(json!({
            "method": "apply",
            "root": req.root,
            "lutris_id": req.lutris_id,
            "game_key": req.game_key,
            "expect": {"sha256": req.expect_sha256},
            "changes": req.changes,
            "explicit_env": req.explicit_env,
        }))
    }

    /// The policy and live-round check of [`HelperCmd::apply`] and [`HelperCmd::restore`].
    fn may_write(
        &self,
        policy: &WritePolicy,
        root: &Path,
        lutris_id: i64,
    ) -> Result<(), HelperError> {
        policy
            .check_yml_save(root, lutris_id, &self.live)
            .map_err(|e| match e {
                crate::Error::NotWritten(why) => HelperError::NotWritten(why),
                other => HelperError::NotWritten(other.to_string()),
            })
    }

    /// `restore` of the backup `backup` (a plain file name from [`HelperCmd::list_backups`]), after the
    /// same check as [`HelperCmd::apply`].
    pub fn restore(
        &self,
        policy: &WritePolicy,
        root: &Path,
        lutris_id: i64,
        game_key: &str,
        backup: &str,
        expect_sha256: &str,
    ) -> Result<RestoreReply, HelperError> {
        self.may_write(policy, root, lutris_id)?;
        self.call_typed(json!({
            "method": "restore",
            "root": root,
            "lutris_id": lutris_id,
            "game_key": game_key,
            "backup": backup,
            "expect": {"sha256": expect_sha256},
        }))
    }

    /// `list-backups`, newest first (the last is the Original).
    pub fn list_backups(
        &self,
        root: &Path,
        lutris_id: i64,
        game_key: &str,
    ) -> Result<Vec<BackupEntry>, HelperError> {
        let list: BackupList = self.call_typed(json!({
            "method": "list-backups",
            "root": root,
            "lutris_id": lutris_id,
            "game_key": game_key,
        }))?;
        Ok(list.backups)
    }

    /// `journal`: decide and close every open `begin` (or only those of `game_key`).
    pub fn journal(
        &self,
        root: &Path,
        game_key: Option<&str>,
    ) -> Result<Vec<JournalEntry>, HelperError> {
        let mut req = json!({"method": "journal", "root": root});
        if let Some(k) = game_key {
            req["game_key"] = json!(k);
        }
        let reply: JournalReply = self.call_typed(req)?;
        Ok(reply.entries)
    }

    /// `global-schema`: the global options (`system.yml`) and the runner's own options
    /// (`runners/<runner>.yml`), in the shape of [`HelperCmd::schema`] with `section` `system`/`runner`.
    pub fn global_schema(&self, root: &Path, runner: &str) -> Result<Schema, HelperError> {
        self.call_typed(json!({"method": "global-schema", "root": root, "runner": runner}))
    }

    /// `global-apply`, after `policy` allows a write in `req.root`; never during a live round (any
    /// `LCO_LIVE_GAME_ID`): the global files touch every game.
    pub fn global_apply(
        &self,
        policy: &WritePolicy,
        req: &GlobalApplyRequest,
    ) -> Result<GlobalApplyReply, HelperError> {
        policy.check_db(req.root).map_err(|e| match e {
            crate::Error::NotWritten(why) => HelperError::NotWritten(why),
            other => HelperError::NotWritten(other.to_string()),
        })?;
        if self.live != LiveGuard::Unset {
            return Err(HelperError::NotWritten(
                "a live round: the global options are not written".into(),
            ));
        }
        let reply: GlobalApplyReply = self.call_typed(json!({
            "method": "global-apply",
            "root": req.root,
            "runner": req.runner,
            "expect": req.expect,
            "changes": req.changes,
        }))?;
        Ok(reply)
    }
}

fn is_committing(line: &[u8]) -> bool {
    let Some(rest) = line.strip_prefix(PREFIX.as_bytes()) else {
        return false;
    };
    serde_json::from_slice::<Value>(rest)
        .ok()
        .is_some_and(|v| v.get("phase").and_then(Value::as_str) == Some("committing"))
}

/// The one `LCO1 ` line of stdout as a JSON object; None when there is none.
fn reply_line(stdout: &[u8]) -> Result<Option<Value>, HelperError> {
    let text = String::from_utf8_lossy(stdout);
    let lines: Vec<&str> = text
        .lines()
        .filter_map(|l| l.strip_prefix(PREFIX))
        .collect();
    match lines.as_slice() {
        [] => Ok(None),
        [one] => match serde_json::from_str::<Value>(one) {
            Ok(v) if v.is_object() => Ok(Some(v)),
            Ok(_) => Err(HelperError::BadReply("the reply is not an object".into())),
            Err(e) => Err(HelperError::BadReply(format!("the reply is not JSON: {e}"))),
        },
        more => Err(HelperError::BadReply(format!(
            "{} reply lines, expected one",
            more.len()
        ))),
    }
}

fn interpret(out: RawOutput) -> Result<Value, HelperError> {
    let Some(reply) = out.reply else {
        let tail: String = {
            let lines: Vec<&str> = out.stderr.lines().collect();
            lines[lines.len().saturating_sub(5)..].join("\n")
        };
        return Err(HelperError::NoReply {
            status: out.status,
            stderr_tail: tail,
        });
    };
    let code = reply.get("code").and_then(Value::as_str).map(str::to_owned);
    match (out.status, code.as_deref()) {
        (Some(0), None) => Ok(reply),
        (Some(2), Some(_)) => match serde_json::from_value::<Refusal>(reply) {
            Ok(r) => Err(HelperError::Refused(r)),
            Err(e) => Err(HelperError::BadReply(format!("refusal: {e}"))),
        },
        (Some(1), Some("internal")) => Err(HelperError::Internal(
            reply
                .get("error")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
        )),
        (status, code) => Err(HelperError::BadReply(format!(
            "exit {status:?} with code {code:?}"
        ))),
    }
}

/// An `apply` request (spec 4.4).
#[derive(Debug, Clone)]
pub struct ApplyRequest<'a> {
    /// The Lutris data folder the console resolved.
    pub root: &'a Path,
    /// The Lutris game id.
    pub lutris_id: i64,
    /// The game key (`g1-<16 hex>`).
    pub game_key: &'a str,
    /// The sha256 of the file from this form's last `schema` reply.
    pub expect_sha256: &'a str,
    /// `{section: {key: value or null}}`; null removes the key (reset to inherited).
    pub changes: BTreeMap<String, BTreeMap<String, Value>>,
    /// Env names the user asked to copy (Override, Disable here).
    pub explicit_env: Vec<String>,
}

// ---------------------------------------------------------------------------------------------------
// --check-helper

/// `lutris-console --check-helper` (spec 4.4, D73): `Ok("ok helper <version> lutris <version> python
/// <path>")`, or `Err(cause)` with the cause line (`helper file missing at <path>`, `python <path> not
/// found`, `import lutris failed: <text>`, `timeout`, ...). The same `info` call and spawn code as the
/// Properties page.
pub fn check_helper(cmd: &HelperCmd) -> Result<String, String> {
    match cmd.info() {
        Ok(info) if info.ok => Ok(format!(
            "ok helper {} lutris {} python {}",
            info.helper_version,
            info.lutris_version.as_deref().unwrap_or("?"),
            cmd.python.display()
        )),
        Ok(info) => Err(info
            .cause
            .unwrap_or_else(|| "import lutris failed".to_string())),
        Err(e) => Err(e.cause()),
    }
}

// ---------------------------------------------------------------------------------------------------
// The journal reconcile at start (D56)

/// True when a journal file under `journal_dir` has a `begin` with no `done` of the same id. A cheap
/// check made before the console starts Python at all.
pub fn journal_has_open_begins(journal_dir: &Path) -> bool {
    let Ok(rd) = std::fs::read_dir(journal_dir) else {
        return false;
    };
    rd.flatten().any(|e| {
        let name = e.file_name();
        let Some(stem) = name.to_str().and_then(|n| n.strip_suffix(".jsonl")) else {
            return false;
        };
        if !is_game_key(stem) || !e.file_type().is_ok_and(|t| t.is_file()) {
            return false;
        }
        let Ok(text) = std::fs::read_to_string(e.path()) else {
            return false;
        };
        let mut begins = BTreeSet::new();
        let mut done = BTreeSet::new();
        for line in text.lines() {
            let Ok(v) = serde_json::from_str::<Value>(line) else {
                continue;
            };
            let id = v
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            match v.get("state").and_then(Value::as_str) {
                Some("begin") => {
                    begins.insert(id);
                }
                Some("done") => {
                    done.insert(id);
                }
                _ => {}
            }
        }
        begins.difference(&done).next().is_some()
    })
}

/// `^g1-[0-9a-f]{16}$`.
pub fn is_game_key(s: &str) -> bool {
    s.len() == 19
        && s.starts_with("g1-")
        && s[3..]
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// What the start-up reconcile found.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reconciled {
    /// The `properties_edit` rows to write (`recovered`, `interrupted`), one per closed `begin`.
    pub rows: Vec<EditRow>,
    /// Game keys whose save is still running: look again when that game's Properties opens.
    pub live: Vec<String>,
    /// How many `begin` lines were dropped (the save never happened).
    pub dropped: usize,
}

impl Reconciled {
    /// The rows that need the notice "A save of <game> was interrupted. The backup is kept."
    pub fn interrupted(&self) -> impl Iterator<Item = &EditRow> {
        self.rows
            .iter()
            .filter(|r| r.result == EditResult::Interrupted)
    }
}

/// Turn the helper's journal entries into rows (pure; [`reconcile_journal`] calls it).
pub fn rows_of_entries(entries: Vec<JournalEntry>, data_home: &Path) -> Reconciled {
    let mut out = Reconciled::default();
    for e in entries {
        let result = match e.result {
            JournalResult::Dropped => {
                out.dropped += 1;
                continue;
            }
            JournalResult::Live => {
                if !out.live.contains(&e.game_key) {
                    out.live.push(e.game_key);
                }
                continue;
            }
            JournalResult::Recovered => EditResult::Recovered,
            JournalResult::Interrupted => EditResult::Interrupted,
        };
        let backup = e.backup.as_deref().or(e.id.as_deref()).unwrap_or("");
        out.rows.push(EditRow {
            backup_path: backup_path(data_home, &e.game_key, backup),
            changes: changes_text(&e.changes),
            lutris_id: e.lutris_id,
            configpath: e.configpath.unwrap_or_default(),
            at: e.at.unwrap_or(0),
            helper_version: e.helper_version.unwrap_or_default(),
            lutris_version: e.lutris_version.unwrap_or_default(),
            game_key: e.game_key,
            result,
        });
    }
    out
}

/// The journal reconcile (spec 4.4 step 6, D56): when a journal file has an open `begin`, the helper's
/// `journal` call decides each one and closes it; the caller writes the returned rows into
/// `properties_edit` and shows the notice for each interrupted one. Runs only on a real, accepted
/// library (D70; the caller checks). With no open `begin` no process is started; a command that starts
/// no process ([`HelperCmd::off`]) gives [`HelperError::Off`] and reads no journal.
pub fn reconcile_journal(
    cmd: &HelperCmd,
    root: &Path,
    game_key: Option<&str>,
) -> Result<Reconciled, HelperError> {
    if let Some(why) = &cmd.off {
        return Err(HelperError::Off(why.clone()));
    }
    if !journal_has_open_begins(&cmd.journal_dir()) {
        return Ok(Reconciled::default());
    }
    let entries = cmd.journal(root, game_key)?;
    Ok(rows_of_entries(entries, &cmd.data_home))
}

impl EditRow {
    /// The row of a successful `apply` (result `ok`); None for `unchanged` (nothing was written).
    pub fn from_apply(
        reply: &ApplyReply,
        game_key: &str,
        lutris_id: i64,
        at: i64,
        data_home: &Path,
    ) -> Option<EditRow> {
        if reply.status != ApplyStatus::Changed {
            return None;
        }
        Some(EditRow {
            game_key: game_key.to_string(),
            lutris_id: Some(lutris_id),
            configpath: reply.configpath.clone().unwrap_or_default(),
            at,
            helper_version: reply.helper_version.clone().unwrap_or_default(),
            lutris_version: reply.lutris_version.clone().unwrap_or_default(),
            backup_path: backup_path(data_home, game_key, reply.backup.as_deref().unwrap_or("")),
            changes: changes_text(&reply.changes),
            result: EditResult::Ok,
        })
    }

    /// The row of a `restore` (result `restored`).
    pub fn from_restore(
        reply: &RestoreReply,
        game_key: &str,
        lutris_id: i64,
        at: i64,
        data_home: &Path,
    ) -> EditRow {
        EditRow {
            game_key: game_key.to_string(),
            lutris_id: Some(lutris_id),
            configpath: reply.configpath.clone(),
            at,
            helper_version: reply.helper_version.clone().unwrap_or_default(),
            lutris_version: reply.lutris_version.clone().unwrap_or_default(),
            backup_path: backup_path(data_home, game_key, &reply.backup),
            changes: changes_text(&reply.changes),
            result: EditResult::Restored,
        }
    }
}

/// The interpreter a setting names, or the default.
pub fn python_or_default(setting: Option<&OsStr>) -> PathBuf {
    setting
        .filter(|s| !s.is_empty())
        .map_or_else(|| PathBuf::from(DEFAULT_PYTHON), PathBuf::from)
}

#[cfg(test)]
mod tests;
