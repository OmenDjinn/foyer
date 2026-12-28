//! `extension.toml`: parse, validate against the schema and the extra rules of protocol.md
//! section 2, and give every problem a field path and a plain message.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::Path;

pub const SCHEMA: &str = include_str!("../../../docs/extensions/extension.schema.json");
/// Manifests larger than this are refused (a manifest is a few KiB).
pub const MAX_MANIFEST_BYTES: u64 = 256 * 1024;
/// Core field ids (protocol.md section 2). Extensions add `x.<ext-id>.<name>`.
pub const CORE_FIELDS: &[&str] = &[
    "playtime",
    "last_played",
    "disk_size",
    "protondb_tier",
    "hltb_main",
    "hltb_plus",
    "hltb_complete",
    "achievements",
    "controller_support",
    "edition",
    "genre",
    "maturity_rating",
    "developer",
    "publisher",
    "franchise",
    "release_date",
    "short_description",
    "game_modes",
    "features",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Info,
    Warning,
    Error,
}

/// One validation message. `path` is a JSON pointer into the manifest ("/permissions/network/0").
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diag {
    pub severity: Severity,
    pub path: String,
    pub message: String,
}

impl std::fmt::Display for Diag {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self.severity {
            Severity::Info => "info",
            Severity::Warning => "warning",
            Severity::Error => "error",
        };
        // path and message can hold text from the package: print them cleaned
        let message = crate::consent::clean_display(&self.message);
        if self.path.is_empty() {
            write!(f, "{s}: {message}")
        } else {
            write!(
                f,
                "{s}: {}: {message}",
                crate::consent::clean_display(&self.path)
            )
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Run {
    pub command: Vec<String>,
    pub env: BTreeMap<String, String>,
    pub idle_exit_s: Option<u64>,
    pub max_concurrency: Option<usize>,
    pub start: Option<String>,
}

impl Run {
    pub fn idle_exit_s(&self) -> u64 {
        self.idle_exit_s.unwrap_or(120)
    }
    pub fn max_concurrency(&self) -> usize {
        self.max_concurrency.unwrap_or(4).clamp(1, 16)
    }
    pub fn app_start(&self) -> bool {
        self.start.as_deref() == Some("app-start")
    }
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Limits {
    pub init_timeout_s: Option<u64>,
    pub request_timeout_s: Option<u64>,
    pub library_timeout_s: Option<u64>,
    pub event_timeout_s: Option<u64>,
    pub job_timeout_s: Option<u64>,
}

impl Limits {
    pub fn init(&self) -> u64 {
        self.init_timeout_s.unwrap_or(5)
    }
    pub fn request(&self) -> u64 {
        self.request_timeout_s.unwrap_or(10)
    }
    pub fn library(&self) -> u64 {
        self.library_timeout_s.unwrap_or(60)
    }
    pub fn event(&self) -> u64 {
        self.event_timeout_s.unwrap_or(2)
    }
    pub fn job(&self) -> u64 {
        self.job_timeout_s.unwrap_or(3600)
    }
}

/// Games one extension may ask for in `game_files`.
pub const MAX_GAME_FILES: usize = 8;

/// The Steam number of a `game_files` entry (`steam:1091500`); `None` when it is written any other way.
pub fn game_files_appid(entry: &str) -> Option<u32> {
    let n = entry.strip_prefix("steam:")?;
    if n.is_empty() || n.len() > 10 || n.starts_with('0') || !n.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    n.parse().ok()
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Permissions {
    pub network: Vec<String>,
    pub fs_read: Vec<String>,
    pub fs_write: Vec<String>,
    pub spawn: Vec<String>,
    pub launch: bool,
    pub lutris_write: bool,
    pub game_paths: bool,
    pub events: Vec<String>,
    /// 1.2: may put files in the console's download queue and see its own (`host.downloads.*`)
    pub downloads: bool,
    /// 1.2: may ask Nexus Mods through the console's own key (`host.nexus.*`)
    pub nexus: bool,
    /// 1.3: the games whose own folder this extension may change, as `steam:<appid>` (a mod manager)
    pub game_files: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
pub struct Choice {
    pub value: String,
    pub label: String,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Setting {
    pub key: String,
    #[serde(rename = "type")]
    pub ty: String,
    pub label: String,
    pub help: String,
    pub default: Option<serde_json::Value>,
    pub options: Vec<Choice>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub step: Option<f64>,
    pub unit: String,
    pub placeholder: String,
    pub required: bool,
    pub visible_if: Option<String>,
    pub restart: bool,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct FieldDef {
    pub id: String,
    pub label: String,
    pub kind: String,
    pub group: String,
    pub icon: String,
    pub filterable: bool,
    pub sortable: bool,
    /// Protocol 1.1: the field appears in the library's Group menu (protocol.md 2.1).
    pub groupable: bool,
}

/// The rule type of a field kind (protocol.md 2.1, spec 8.1): what a filter, a smart playlist or a
/// badge rule can do with a `filterable` field of that kind. `None` for `list` (shown only in 1.1,
/// D76) and for a kind this host does not know. The registry of `lco-rules` reads the same table.
pub fn rule_type(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "text" | "url" => "text",
        "number" | "progress" => "number",
        "duration" => "duration",
        "date" => "date",
        "rating" => "rating",
        "bool" => "bool",
        "tier" | "chip" => "enum",
        _ => return None,
    })
}

/// Does a `groupable` field of this kind group as automatic ranges rather than one group per
/// value? (`number`, `progress`, `duration`, `rating`: spec 5.7, D54.)
pub fn groups_as_ranges(kind: &str) -> bool {
    matches!(kind, "number" | "progress" | "duration" | "rating")
}

/// The one line a `list` field that is `filterable` or `groupable` gets (spec 8.1, D76).
pub const LIST_NOT_FILTERABLE: &str = "list fields cannot be filtered yet";

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct When {
    pub runner: Vec<String>,
    pub platform: Vec<String>,
    pub store: Vec<String>,
    pub installed: Option<bool>,
    pub running: Option<bool>,
    pub has_field: Option<String>,
    pub has_id: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct ActionDef {
    pub id: String,
    pub label: String,
    pub icon: String,
    pub group: Option<String>,
    pub order: Option<i64>,
    pub confirm: Option<serde_json::Value>,
    pub long_running: bool,
    pub when: When,
    pub open_url: Option<String>,
    pub command: Option<Vec<String>>,
    pub rpc: Option<bool>,
}

impl ActionDef {
    pub fn group(&self) -> &str {
        self.group.as_deref().unwrap_or("game")
    }
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct PanelDef {
    pub id: String,
    pub title: String,
    pub scope: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct BadgeDef {
    pub key: String,
    pub label: String,
    pub icon: String,
    pub kind: String,
    /// Protocol 1.1 (protocol.md 2.2): `neutral good warn bad accent`, default `neutral`.
    pub tone: Option<String>,
    /// 0 to 100, default 50; orders the badges of this extension only.
    pub importance: Option<i64>,
    /// `tile`, `page` or `both` (default).
    pub scope: Option<String>,
    pub description: String,
    /// The declarative rule: a TOML inline table or a JSON string. Without one the badge is a
    /// definition only and is never shown.
    pub rule: Option<serde_json::Value>,
}

impl BadgeDef {
    pub fn tone(&self) -> &str {
        self.tone.as_deref().unwrap_or("neutral")
    }
    pub fn importance(&self) -> i64 {
        self.importance.unwrap_or(50)
    }
    pub fn scope(&self) -> &str {
        self.scope.as_deref().unwrap_or("both")
    }
    /// The rule as a JSON object (a JSON string is parsed). `None` without a rule or when the
    /// text is not a JSON object (the validator already refused such a manifest).
    pub fn rule_json(&self) -> Option<serde_json::Value> {
        match self.rule.as_ref()? {
            serde_json::Value::String(t) => serde_json::from_str::<serde_json::Value>(t)
                .ok()
                .filter(|v| v.is_object()),
            v @ serde_json::Value::Object(_) => Some(v.clone()),
            _ => None,
        }
    }
}

/// The longest badge rule, as JSON text (the rule cap of spec 5.6).
pub const BADGE_RULE_MAX_BYTES: usize = 32 * 1024;

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct LibraryCfg {
    pub source_id: String,
    pub label: String,
    pub icon: String,
    pub id_namespaces: Vec<String>,
    pub watch: Vec<String>,
    pub refresh_s: Option<u64>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct MetadataCfg {
    pub fields: Vec<String>,
    pub media: Vec<String>,
    #[serde(rename = "match")]
    pub match_ids: Vec<String>,
    /// Id names this source publishes (`hltb_id`): the host drops any other id it returns.
    pub ids: Vec<String>,
    pub priority: Option<i64>,
    pub ttl_s: Option<u64>,
    pub negative_ttl_s: Option<u64>,
    pub rate_per_s: Option<f64>,
}

impl MetadataCfg {
    pub fn priority(&self) -> i64 {
        self.priority.unwrap_or(50)
    }
    pub fn ttl_s(&self) -> u64 {
        self.ttl_s.unwrap_or(604_800)
    }
    pub fn negative_ttl_s(&self) -> u64 {
        self.negative_ttl_s.unwrap_or(86_400)
    }
    pub fn rate_per_s(&self) -> f64 {
        self.rate_per_s.unwrap_or(1.0)
    }
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct AchievementsCfg {
    pub source_id: String,
    pub label: String,
    #[serde(rename = "match")]
    pub match_ids: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub api: String,
    pub min_host: Option<String>,
    /// Protocol 1.1: the oldest protocol minor this needs (`"1.1"`). Read by this host; an older
    /// host ignores it, so authors also set `min_host` (protocol.md 2.4).
    pub protocol_min: Option<String>,
    pub summary: String,
    pub description: String,
    pub author: String,
    pub license: String,
    pub homepage: String,
    pub kinds: Vec<String>,
    pub run: Option<Run>,
    pub limits: Limits,
    pub permissions: Permissions,
    #[serde(rename = "setting")]
    pub settings: Vec<Setting>,
    #[serde(rename = "field")]
    pub fields: Vec<FieldDef>,
    #[serde(rename = "action")]
    pub actions: Vec<ActionDef>,
    #[serde(rename = "badge")]
    pub badges: Vec<BadgeDef>,
    #[serde(rename = "panel")]
    pub panels: Vec<PanelDef>,
    pub library: Option<LibraryCfg>,
    pub metadata: Option<MetadataCfg>,
    pub achievements: Option<AchievementsCfg>,
}

impl Manifest {
    pub fn has_kind(&self, k: &str) -> bool {
        self.kinds.iter().any(|x| x == k)
    }
    /// Full id of a field this extension adds: `x.<ext-id>.<name>`.
    pub fn field_id(&self, name: &str) -> String {
        format!("x.{}.{}", self.id, name)
    }
    pub fn api_major(&self) -> Option<u32> {
        self.api.parse().ok()
    }
    pub fn setting(&self, key: &str) -> Option<&Setting> {
        self.settings.iter().find(|s| s.key == key)
    }
    pub fn limits(&self) -> &Limits {
        &self.limits
    }
}

/// The result of checking a folder.
#[derive(Debug, Clone, Default)]
pub struct Report {
    pub manifest: Option<Manifest>,
    pub diags: Vec<Diag>,
    /// The manifest asks for an API major (or `min_host`) this host cannot serve.
    pub incompatible: Option<String>,
}

impl Report {
    pub fn errors(&self) -> impl Iterator<Item = &Diag> {
        self.diags.iter().filter(|d| d.severity == Severity::Error)
    }
    pub fn ok(&self) -> bool {
        self.manifest.is_some() && self.errors().next().is_none() && self.incompatible.is_none()
    }
    fn push(&mut self, sev: Severity, path: impl Into<String>, msg: impl Into<String>) {
        self.diags.push(Diag {
            severity: sev,
            path: path.into(),
            message: msg.into(),
        });
    }
    fn err(&mut self, path: impl Into<String>, msg: impl Into<String>) {
        self.push(Severity::Error, path, msg)
    }
    fn warn(&mut self, path: impl Into<String>, msg: impl Into<String>) {
        self.push(Severity::Warning, path, msg)
    }
    fn info(&mut self, path: impl Into<String>, msg: impl Into<String>) {
        self.push(Severity::Info, path, msg)
    }
}

const KNOWN_TOP: &[&str] = &[
    "id",
    "name",
    "version",
    "api",
    "min_host",
    "protocol_min",
    "summary",
    "description",
    "author",
    "license",
    "homepage",
    "icon",
    "kinds",
    "run",
    "limits",
    "permissions",
    "setting",
    "field",
    "action",
    "badge",
    "panel",
    "library",
    "metadata",
    "achievements",
];
const KNOWN_RUN: &[&str] = &[
    "runtime",
    "command",
    "env",
    "idle_exit_s",
    "max_concurrency",
    "start",
];

/// Parse and validate manifest text. `folder_name` (when known) must equal the id.
pub fn check_str(text: &str, folder: Option<&Path>) -> Report {
    check_str_in(text, folder, false)
}

/// Parse and validate; with `strict_name` the folder name must equal the id.
pub fn check_str_in(text: &str, folder: Option<&Path>, strict_name: bool) -> Report {
    let mut rep = Report::default();
    let value: toml::Value = match toml::from_str(text) {
        Ok(v) => v,
        Err(e) => {
            rep.err(
                "",
                format!("extension.toml is not valid TOML: {}", e.message()),
            );
            return rep;
        }
    };
    let json = match serde_json::to_value(&value) {
        Ok(j) => j,
        Err(e) => {
            rep.err("", format!("extension.toml cannot be read: {e}"));
            return rep;
        }
    };
    // 0. a manifest for a newer app is read first for what decides that: `api` and `min_host`.
    // Its other keys may be new to this app, so schema errors are not held against it.
    let early = early_incompatible(&json);
    // 1. the schema
    let schema: serde_json::Value = serde_json::from_str(SCHEMA).expect("embedded schema is JSON");
    let validator = jsonschema::validator_for(&schema).expect("embedded schema compiles");
    let mut seen = HashSet::new();
    // the caps of protocol.md 2.3: every error over a cap becomes ONE line for the manifest
    let mut caps: Vec<(String, String)> = vec![];
    let list_fields = list_fields_filtered(&json);
    for e in validator.iter_errors(&json) {
        let path = e.instance_path().to_string();
        if let Some(short) = cap_error(&path, e.kind()) {
            caps.push((path, short));
            continue;
        }
        // a filterable or groupable list field: one line of its own below, not the schema's
        if list_fields
            .iter()
            .any(|i| path.starts_with(&format!("/field/{i}/")))
            && matches!(
                e.kind(),
                jsonschema::error::ValidationErrorKind::Constant { .. }
            )
        {
            continue;
        }
        let msg = e.to_string();
        if seen.insert((path.clone(), msg.clone())) {
            if early.is_some() {
                rep.info(
                    path,
                    format!("not checked, the extension needs a newer app: {msg}"),
                );
            } else {
                rep.err(path, msg);
            }
        }
    }
    if let Some((path, first)) = caps.first() {
        let more = match caps.len() {
            1 => String::new(),
            n => format!(" (and {} more over a limit)", n - 1),
        };
        let msg = format!(
            "{first}{more}; a manifest over a limit is refused, never cut (protocol.md 2.3)"
        );
        if early.is_some() {
            rep.info(
                path.clone(),
                format!("not checked, the extension needs a newer app: {msg}"),
            );
        } else {
            rep.err(path.clone(), msg);
        }
    }
    for i in &list_fields {
        if early.is_some() {
            rep.info(format!("/field/{i}"), LIST_NOT_FILTERABLE);
        } else {
            rep.err(format!("/field/{i}"), LIST_NOT_FILTERABLE);
        }
    }
    if let Some(k) = json.get("kinds").and_then(|k| k.as_array())
        && k.iter().any(|x| x.as_str() == Some("panels"))
    {
        rep.info(
            "/kinds",
            "kind \"panels\" is reserved, not checked (declared only, nothing shows it yet)",
        );
    }
    if early.is_some() {
        rep.incompatible = early.clone();
    }
    // 2. unknown keys: info, except unknown permission keys which the schema already rejected
    if let Some(obj) = json.as_object() {
        for k in obj.keys() {
            if !KNOWN_TOP.contains(&k.as_str()) {
                rep.info(format!("/{k}"), "unknown key, ignored");
            }
        }
        if let Some(run) = obj.get("run").and_then(|r| r.as_object()) {
            for k in run.keys() {
                if !KNOWN_RUN.contains(&k.as_str()) {
                    rep.info(format!("/run/{k}"), "unknown key, ignored");
                }
            }
        }
    }
    // 3. typed read (what the schema allows, serde can read; on failure the schema already said why)
    let m: Manifest = match serde_json::from_value(json.clone()) {
        Ok(m) => m,
        Err(e) => {
            if rep.errors().next().is_none() && early.is_none() {
                rep.err("", format!("manifest cannot be read: {e}"));
            }
            return rep;
        }
    };
    extra_rules(&m, &json, folder, strict_name, &mut rep);
    rep.manifest = Some(m);
    rep.diags
        .sort_by(|a, b| b.severity.cmp(&a.severity).then(a.path.cmp(&b.path)));
    rep
}

/// The indexes of the `[[field]]` entries with `kind = "list"` that say `filterable = true` or
/// `groupable = true` (refused in 1.1 with one line each, spec 8.1).
fn list_fields_filtered(json: &serde_json::Value) -> Vec<usize> {
    json.get("field")
        .and_then(|f| f.as_array())
        .map(|fields| {
            fields
                .iter()
                .enumerate()
                .filter(|(_, f)| {
                    f.get("kind").and_then(|k| k.as_str()) == Some("list")
                        && ["filterable", "groupable"]
                            .iter()
                            .any(|k| f.get(*k).and_then(|v| v.as_bool()) == Some(true))
                })
                .map(|(i, _)| i)
                .collect()
        })
        .unwrap_or_default()
}

/// Is this schema error one of the caps of protocol.md 2.3 (spec 8.1, D85)? Then its short text.
fn cap_error(path: &str, kind: &jsonschema::error::ValidationErrorKind) -> Option<String> {
    use jsonschema::error::ValidationErrorKind as K;
    let parts: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    match (parts.as_slice(), kind) {
        (["field"], K::MaxItems { limit }) => Some(format!("more than {limit} [[field]] entries")),
        (["badge"], K::MaxItems { limit }) => Some(format!("more than {limit} [[badge]] entries")),
        (["field", _, "label"], K::MaxLength { limit }) => {
            Some(format!("{path} is longer than {limit} characters"))
        }
        (["badge", _, "label" | "icon" | "kind" | "description"], K::MaxLength { limit }) => {
            Some(format!("{path} is longer than {limit} characters"))
        }
        (["badge", _, "key"], K::Pattern { .. } | K::MaxLength { .. }) => Some(format!(
            "{path} must be lower-case letters, digits and -, starting with a letter, at most 41 characters"
        )),
        _ => None,
    }
}

/// `protocol_min` this host cannot serve: a major it does not speak, or a minor above
/// [`crate::PROTOCOL_MINOR`]. `None` for a value it serves (or one the schema refuses).
fn protocol_min_unserved(pm: &str) -> Option<String> {
    let (major, minor) = pm.split_once('.')?;
    let (major, minor) = (major.parse::<u32>().ok()?, minor.parse::<u32>().ok()?);
    let served = crate::SUPPORTED_MAJORS.contains(&major) && minor <= crate::PROTOCOL_MINOR;
    (!served).then(|| {
        format!(
            "needs a newer app: it needs extension protocol {pm}, this app speaks {}",
            crate::PROTOCOL
        )
    })
}

/// "needs a newer app" from the raw manifest: an API major, `min_host` or `protocol_min` this
/// host cannot serve.
fn early_incompatible(json: &serde_json::Value) -> Option<String> {
    if let Some(api) = json.get("api").and_then(|a| a.as_str())
        && let Some(major) = api.split('.').next().and_then(|m| m.parse::<u32>().ok())
        && !crate::SUPPORTED_MAJORS.contains(&major)
    {
        return Some(format!(
            "needs extension API {major}, this app speaks {}",
            crate::PROTOCOL
        ));
    }
    if let Some(min) = json.get("min_host").and_then(|m| m.as_str())
        && let (Some(need), Some(have)) = (version_tuple(min), version_tuple(crate::HOST_VERSION))
        && need > have
    {
        return Some(format!(
            "needs app version {min} or newer, this is {}",
            crate::HOST_VERSION
        ));
    }
    if let Some(pm) = json.get("protocol_min").and_then(|m| m.as_str())
        && let Some(why) = protocol_min_unserved(pm)
    {
        return Some(why);
    }
    None
}

/// Check a source folder (reads `dir/extension.toml`). The folder name is not held against it
/// (the tools install it under its id); discovery uses [`check_installed`].
pub fn check_dir(dir: &Path) -> Report {
    let mut r = check_dir_inner(dir, false);
    if let (Some(m), Some(name)) = (&r.manifest, dir.file_name().and_then(|n| n.to_str()))
        && name != m.id
        && !name.starts_with('.')
    {
        r.diags.push(Diag {
            severity: Severity::Info,
            path: "/id".into(),
            message: format!("the folder is called \"{name}\"; it is installed as \"{}\" (an installed folder must be named like the id)", m.id),
        });
    }
    r
}

/// Check an installed folder: its name must equal the manifest id.
pub fn check_installed(dir: &Path) -> Report {
    check_dir_inner(dir, true)
}

fn check_dir_inner(dir: &Path, strict_name: bool) -> Report {
    let file = dir.join("extension.toml");
    let mut rep = Report::default();
    match std::fs::metadata(&file) {
        Ok(md) if md.len() > MAX_MANIFEST_BYTES => {
            rep.err(
                "",
                format!("extension.toml is larger than {MAX_MANIFEST_BYTES} bytes"),
            );
            return rep;
        }
        Ok(_) => {}
        Err(e) => {
            rep.err("", format!("cannot read extension.toml: {e}"));
            return rep;
        }
    }
    match std::fs::read_to_string(&file) {
        Ok(t) => check_str_in(&t, Some(dir), strict_name),
        Err(e) => {
            rep.err("", format!("cannot read extension.toml: {e}"));
            rep
        }
    }
}

/// Visible-if syntax: `key`, `!key`, `key == value`, `key != value`.
pub fn parse_visible_if(expr: &str) -> Option<(String, VisibleOp, Option<String>)> {
    let e = expr.trim();
    if let Some((k, v)) = e.split_once("==") {
        return Some((
            k.trim().to_string(),
            VisibleOp::Eq,
            Some(v.trim().trim_matches(['"', '\'']).to_string()),
        ));
    }
    if let Some((k, v)) = e.split_once("!=") {
        return Some((
            k.trim().to_string(),
            VisibleOp::Ne,
            Some(v.trim().trim_matches(['"', '\'']).to_string()),
        ));
    }
    if let Some(k) = e.strip_prefix('!') {
        let k = k.trim();
        return valid_key(k).then(|| (k.to_string(), VisibleOp::Not, None));
    }
    valid_key(e).then(|| (e.to_string(), VisibleOp::Truthy, None))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisibleOp {
    Truthy,
    Not,
    Eq,
    Ne,
}

fn valid_key(k: &str) -> bool {
    !k.is_empty()
        && k.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

fn version_tuple(s: &str) -> Option<(u64, u64, u64)> {
    let mut it = s
        .split(['.', '-', '+'])
        .take(3)
        .map(|p| p.parse::<u64>().ok());
    Some((it.next()??, it.next()??, it.next()??))
}

/// Control characters, line and paragraph separators (U+2028/2029), zero-width and format
/// characters (the Unicode Cf set that can hide or reorder text: soft hyphen, U+180E,
/// U+200B-200F, U+2060-206F, BOM, interlinear marks U+FFF9-FFFB, tag characters U+E0001 and
/// U+E0020-E007F; and the rest of Cf: Arabic and Syriac prefix marks U+0600-0605, U+06DD,
/// U+070F, U+0890-0891, U+08E2, Kaithi and Egyptian format controls, shorthand format
/// controls U+1BCA0-1BCA3, musical format controls U+1D173-1D17A), the combining grapheme joiner U+034F and bidi overrides/isolates: never
/// shown from a manifest. U+200C and U+200D are listed here; `display_char_is_unsafe` lets
/// them pass inside a word (Persian, Kurdish, Indic, emoji).
pub fn is_unsafe_display_char(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{00AD}'
                | '\u{0600}'..='\u{0605}'
                | '\u{034F}'
                | '\u{061C}'
                | '\u{06DD}'
                | '\u{070F}'
                | '\u{0890}'..='\u{0891}'
                | '\u{08E2}'
                | '\u{180E}'
                | '\u{200B}'..='\u{200F}'
                | '\u{2028}'..='\u{202E}'
                | '\u{2060}'..='\u{206F}'
                | '\u{FEFF}'
                | '\u{FFF9}'..='\u{FFFB}'
                | '\u{110BD}'
                | '\u{110CD}'
                | '\u{13430}'..='\u{1343F}'
                | '\u{1BCA0}'..='\u{1BCA3}'
                | '\u{1D173}'..='\u{1D17A}'
                | '\u{E0001}'
                | '\u{E0020}'..='\u{E007F}'
        )
}

fn joiner_neighbour(c: Option<char>) -> bool {
    c.is_some_and(|c| {
        c.is_alphanumeric() || (!c.is_ascii() && !c.is_whitespace() && !is_unsafe_display_char(c))
    })
}

/// Is `c` unsafe to show, given its neighbours? Like `is_unsafe_display_char`, but a zero width
/// (non-)joiner between two letters, digits, marks or symbols is a real part of the spelling
/// (ZWNJ in Persian and Kurdish words, ZWJ in Indic scripts and emoji) and passes. At least
/// one neighbour must be non-ASCII: between two ASCII letters a joiner has no spelling use and
/// would only make "Stea<ZWJ>m" look like "Steam".
pub fn display_char_is_unsafe(prev: Option<char>, c: char, next: Option<char>) -> bool {
    if matches!(c, '\u{200C}' | '\u{200D}') {
        let non_ascii = prev.is_some_and(|c| !c.is_ascii()) || next.is_some_and(|c| !c.is_ascii());
        return !(non_ascii && joiner_neighbour(prev) && joiner_neighbour(next));
    }
    is_unsafe_display_char(c)
}

/// Does `text` hold a character that must not be shown? `multiline` allows newline and tab.
pub fn has_unsafe_display(text: &str, multiline: bool) -> bool {
    let cs: Vec<char> = text.chars().collect();
    (0..cs.len()).any(|i| {
        let prev = i.checked_sub(1).map(|j| cs[j]);
        display_char_is_unsafe(prev, cs[i], cs.get(i + 1).copied())
            && !(multiline && matches!(cs[i], '\n' | '\t'))
    })
}

fn extra_rules(
    m: &Manifest,
    json: &serde_json::Value,
    folder: Option<&Path>,
    strict_name: bool,
    rep: &mut Report,
) {
    // folder name equals id
    if strict_name
        && let Some(name) = folder.and_then(|f| f.file_name()).and_then(|n| n.to_str())
        && name != m.id
        && !name.starts_with('.')
    {
        rep.err(
            "/id",
            format!(
                "the folder is called \"{name}\" but the id is \"{}\"; they must be equal",
                m.id
            ),
        );
    }
    // text that is shown to the user must be plain text
    for (path, text, multiline) in [
        ("/name", &m.name, false),
        ("/author", &m.author, false),
        ("/version", &m.version, false),
        ("/summary", &m.summary, false),
        ("/description", &m.description, true),
    ] {
        if has_unsafe_display(text, multiline) {
            rep.err(
                path,
                "must be plain text: no control characters and no bidi overrides",
            );
        }
    }
    // the labels of settings, fields, actions, panels and badges reach the settings page, the
    // action menus and the consent screen too (r24-BC-12)
    let mut shown: Vec<(String, String, bool)> = vec![];
    for (i, st) in m.settings.iter().enumerate() {
        shown.push((format!("/settings/{i}/label"), st.label.clone(), false));
        shown.push((format!("/settings/{i}/help"), st.help.clone(), true));
        shown.push((format!("/settings/{i}/unit"), st.unit.clone(), false));
        shown.push((
            format!("/settings/{i}/placeholder"),
            st.placeholder.clone(),
            false,
        ));
        // a text default and the stored value of a choice can reach the settings page too
        if let Some(serde_json::Value::String(d)) = &st.default {
            shown.push((format!("/settings/{i}/default"), d.clone(), false));
        }
        for (j, o) in st.options.iter().enumerate() {
            shown.push((
                format!("/settings/{i}/options/{j}/label"),
                o.label.clone(),
                false,
            ));
            shown.push((
                format!("/settings/{i}/options/{j}/value"),
                o.value.clone(),
                false,
            ));
        }
    }
    for (i, f) in m.fields.iter().enumerate() {
        shown.push((format!("/fields/{i}/label"), f.label.clone(), false));
        shown.push((format!("/fields/{i}/group"), f.group.clone(), false));
    }
    for (i, a) in m.actions.iter().enumerate() {
        shown.push((format!("/action/{i}/label"), a.label.clone(), false));
        match &a.confirm {
            Some(serde_json::Value::String(t)) => {
                shown.push((format!("/action/{i}/confirm"), t.clone(), true))
            }
            Some(serde_json::Value::Object(o)) => {
                for (k, v) in o {
                    if let Some(t) = v.as_str() {
                        shown.push((format!("/action/{i}/confirm/{k}"), t.to_string(), true));
                    }
                }
            }
            _ => {}
        }
    }
    for (i, pn) in m.panels.iter().enumerate() {
        shown.push((format!("/panels/{i}/title"), pn.title.clone(), false));
    }
    for (i, b) in m.badges.iter().enumerate() {
        shown.push((format!("/badges/{i}/label"), b.label.clone(), false));
        shown.push((
            format!("/badges/{i}/description"),
            b.description.clone(),
            false,
        ));
    }
    if let Some(l) = &m.library {
        shown.push(("/library/label".into(), l.label.clone(), false));
    }
    for (path, text, multiline) in shown {
        if has_unsafe_display(&text, multiline) {
            rep.err(
                &path,
                "must be plain text: no control characters and no bidi overrides",
            );
        }
    }
    // api major and min_host
    match m.api_major() {
        Some(major) if crate::SUPPORTED_MAJORS.contains(&major) => {}
        Some(major) => {
            rep.incompatible = Some(format!(
                "needs extension API {major}, this app speaks {}",
                crate::PROTOCOL
            ));
        }
        None => {} // the schema already complained
    }
    if let Some(min) = &m.min_host
        && let (Some(need), Some(have)) = (version_tuple(min), version_tuple(crate::HOST_VERSION))
        && need > have
    {
        rep.incompatible = Some(format!(
            "needs app version {min} or newer, this is {}",
            crate::HOST_VERSION
        ));
    }
    // protocol_min (1.1): this host reads it; an older one ignores it and enforces min_host only,
    // so an author who needs 1.1 sets both (protocol.md 2.4)
    if let Some(pm) = &m.protocol_min {
        if let Some(why) = protocol_min_unserved(pm) {
            rep.incompatible = Some(why);
        }
        let needs_minor = pm
            .split_once('.')
            .and_then(|(_, mi)| mi.parse::<u32>().ok())
            .unwrap_or(0);
        let floor = version_tuple(crate::PROTOCOL_1_1_MIN_HOST);
        let low = match m.min_host.as_deref().map(version_tuple) {
            None => true,
            Some(have) => have < floor,
        };
        if needs_minor >= 1 && low {
            rep.warn(
                "/min_host",
                format!(
                    "protocol_min is \"{pm}\" but min_host is {}: also set min_host = \"{}\" or newer (the first app version with protocol 1.1), because an older app ignores protocol_min and would load this extension without its 1.1 keys",
                    m.min_host
                        .as_deref()
                        .map_or("missing".to_string(), |v| format!("\"{v}\"")),
                    crate::PROTOCOL_1_1_MIN_HOST
                ),
            );
        }
    }
    // 1.2 keys (kind mods, downloads, nexus, downloads.done) on a manifest that does not ask for 1.2: an older app would
    // load it and refuse every one of those calls
    let uses_12 = m.has_kind("mods")
        || m.permissions.downloads
        || m.permissions.nexus
        || m.permissions.events.iter().any(|e| e == "downloads.done");
    let asks_12 = m
        .protocol_min
        .as_deref()
        .and_then(|pm| pm.split_once('.'))
        .and_then(|(ma, mi)| Some((ma.parse::<u32>().ok()?, mi.parse::<u32>().ok()?)))
        .is_some_and(|(ma, mi)| ma > 1 || (ma == 1 && mi >= 2));
    if uses_12 && !asks_12 {
        rep.warn(
            "/protocol_min",
            format!(
                "uses protocol 1.2 keys (the kind \"mods\", downloads, nexus or the event downloads.done): set protocol_min = \"1.2\" and min_host = \"{}\" or newer, else an older app loads it and refuses those calls",
                crate::PROTOCOL_1_2_MIN_HOST
            ),
        );
    }
    // 1.3: the games whose folder a mod manager may change
    let asks_13 = m
        .protocol_min
        .as_deref()
        .and_then(|pm| pm.split_once('.'))
        .and_then(|(ma, mi)| Some((ma.parse::<u32>().ok()?, mi.parse::<u32>().ok()?)))
        .is_some_and(|(ma, mi)| ma > 1 || (ma == 1 && mi >= 3));
    if m.permissions.game_files.len() > MAX_GAME_FILES {
        rep.err(
            "/permissions/game_files",
            format!("at most {MAX_GAME_FILES} games"),
        );
    }
    for (i, g) in m.permissions.game_files.iter().enumerate() {
        if game_files_appid(g).is_none() {
            rep.err(
                &format!("/permissions/game_files/{i}"),
                "must be steam:<appid> (digits only), for example \"steam:1091500\"",
            );
        }
    }
    if !m.permissions.game_files.is_empty() {
        if !m.has_kind("mods") {
            rep.err(
                "/permissions/game_files",
                "is for mod managers: add \"mods\" to kinds",
            );
        }
        if !asks_13 {
            rep.warn(
                "/protocol_min",
                format!(
                    "uses the protocol 1.3 permission game_files: set protocol_min = \"1.3\" and min_host = \"{}\" or newer, else an older app loads it without the game's folder",
                    crate::PROTOCOL_1_3_MIN_HOST
                ),
            );
        }
    }
    // badges (1.1): a rule may name only this extension's own filterable fields and the core,
    // play, state and lutris fields (protocol.md 2.2); one line per badge that breaks it. The
    // key is the badge's identity (`<ext-id>/<key>` for themes and the rule engine): no two
    let mut bkeys = BTreeSet::new();
    for (i, b) in m.badges.iter().enumerate() {
        if !bkeys.insert(b.key.as_str()) {
            rep.err(
                format!("/badge/{i}/key"),
                format!("duplicate badge \"{}\"", b.key),
            );
        }
        if let Some(why) = badge_rule_error(m, b) {
            rep.err(format!("/badge/{i}/rule"), why);
        }
    }
    // run
    let rpc_action = m.actions.iter().any(|a| a.rpc == Some(true));
    let needs_run = m.kinds.iter().any(|k| k != "actions") || rpc_action;
    if needs_run && m.run.is_none() {
        let why = if rpc_action && m.kinds.iter().all(|k| k == "actions") {
            "an action with rpc = true needs a [run] program".to_string()
        } else {
            format!("kinds {:?} need a [run] program", m.kinds)
        };
        rep.err("/run", why);
    }
    if let Some(run) = &m.run {
        if let Some(first) = run.command.first() {
            let looks_like_path = first.contains('/');
            if looks_like_path {
                let p = Path::new(first);
                if p.is_absolute() {
                    rep.err("/run/command/0", "must be a file inside the extension folder (./main.py) or a program name on PATH, not an absolute path");
                } else if p
                    .components()
                    .any(|c| matches!(c, std::path::Component::ParentDir))
                {
                    rep.err("/run/command/0", "must not leave the extension folder");
                } else if let Some(dir) = folder
                    && let Err(msg) = crate::supervisor::resolve_program(dir, first)
                {
                    // the same rule the host applies when it starts the program
                    rep.err("/run/command/0", msg);
                }
            } else if which(first).is_none() {
                rep.warn(
                    "/run/command/0",
                    format!("program \"{first}\" was not found on PATH"),
                );
            }
        }
        if run
            .start
            .as_deref()
            .is_some_and(|s| s != "lazy" && s != "app-start")
        {
            rep.err("/run/start", "must be \"lazy\" or \"app-start\"");
        }
    }
    // permissions: no whole-internet entries, no bare home folder or root
    for (i, n) in m.permissions.network.iter().enumerate() {
        if crate::consent::network_entry_wide(n) {
            rep.err(
                format!("/permissions/network/{i}"),
                format!("\"{n}\" is too wide: use a site name with at least two parts (api.example.com or *.example.com); IP addresses, localhost, local names and whole domain endings like *.com are not allowed"),
            );
        }
    }
    for (key, list) in [
        ("fs_read", &m.permissions.fs_read),
        ("fs_write", &m.permissions.fs_write),
    ] {
        for (i, f) in list.iter().enumerate() {
            if let Some(why) = bad_fs_path(f) {
                rep.err(format!("/permissions/{key}/{i}"), why);
            }
        }
    }
    // the whole permission set must fit the consent screen: nothing the user is asked to allow is cut
    if let Some(why) = crate::consent::fit_error(m) {
        rep.err("/permissions", why);
    }
    // settings
    let mut keys = BTreeSet::new();
    for (i, s) in m.settings.iter().enumerate() {
        let p = format!("/setting/{i}");
        if !keys.insert(s.key.clone()) {
            rep.err(
                format!("{p}/key"),
                format!("duplicate setting key \"{}\"", s.key),
            );
        }
        if matches!(s.ty.as_str(), "select" | "multiselect") && s.options.is_empty() {
            rep.err(format!("{p}/options"), "a select needs at least one option");
        }
        if s.ty == "secret" && s.default.is_some() {
            rep.err(
                format!("{p}/default"),
                "a secret has no default; keys are entered by the user",
            );
        }
        if let (Some(lo), Some(hi)) = (s.min, s.max)
            && lo > hi
        {
            rep.err(format!("{p}/min"), "min is larger than max");
        }
    }
    for (i, s) in m.settings.iter().enumerate() {
        if let Some(expr) = &s.visible_if {
            match parse_visible_if(expr) {
                None => rep.err(
                    format!("/setting/{i}/visible_if"),
                    format!(
                        "cannot parse \"{expr}\" (use key, !key, key == value or key != value)"
                    ),
                ),
                Some((k, _, _)) if !keys.contains(&k) => rep.err(
                    format!("/setting/{i}/visible_if"),
                    format!("refers to \"{k}\", which is not a setting of this extension"),
                ),
                _ => {}
            }
        }
    }
    // fields
    let mut fids = BTreeSet::new();
    for (i, f) in m.fields.iter().enumerate() {
        if !fids.insert(f.id.clone()) {
            rep.err(
                format!("/field/{i}/id"),
                format!("duplicate field \"{}\"", f.id),
            );
        }
    }
    if let Some(md) = &m.metadata {
        for (i, f) in md.fields.iter().enumerate() {
            let own = format!("x.{}.", m.id);
            let ok = CORE_FIELDS.contains(&f.as_str())
                || (f.starts_with(&own) && fids.contains(&f[own.len()..]));
            if !ok {
                let hint = if f.starts_with("x.") && !f.starts_with(&own) {
                    format!(
                        "\"{f}\" belongs to another extension; yours are x.{}.<name>",
                        m.id
                    )
                } else if f.starts_with(&own) {
                    format!(
                        "\"{f}\" has no matching [[field]] id = \"{}\"",
                        &f[own.len()..]
                    )
                } else {
                    format!(
                        "\"{f}\" is not a core field id and does not start with x.{}.",
                        m.id
                    )
                };
                rep.err(format!("/metadata/fields/{i}"), hint);
            }
        }
    }
    // actions
    let mut aids = BTreeSet::new();
    for (i, a) in m.actions.iter().enumerate() {
        let p = format!("/action/{i}");
        if !aids.insert(a.id.clone()) {
            rep.err(format!("{p}/id"), format!("duplicate action \"{}\"", a.id));
        }
        if let Some(url) = &a.open_url
            && !url.starts_with("https://")
        {
            rep.err(format!("{p}/open_url"), "must start with https://");
        } else if let Some(url) = &a.open_url {
            // a placeholder in the host position would let game data pick the site
            let authority = url["https://".len()..]
                .split(['/', '?', '#'])
                .next()
                .unwrap_or("");
            if authority.contains(['{', '}', '$', '%']) {
                rep.err(
                    format!("{p}/open_url"),
                    "the host name must be written out: a placeholder is only allowed after the first /",
                );
            }
        }
        if let Some(cmd) = &a.command {
            let prog = cmd
                .first()
                .map(|c| c.rsplit('/').next().unwrap_or(c))
                .unwrap_or("");
            if !m
                .permissions
                .spawn
                .iter()
                .any(|s| s.rsplit('/').next().unwrap_or(s) == prog)
            {
                rep.err(
                    format!("{p}/command"),
                    format!("runs \"{prog}\", which is not listed in permissions.spawn"),
                );
            }
        }
        if a.rpc == Some(false) && a.open_url.is_none() && a.command.is_none() {
            rep.err(p.clone(), "an action needs open_url, command or rpc = true");
        }
    }
    if m.has_kind("actions") && m.actions.is_empty() && !m.has_kind("events") {
        rep.warn("/kinds", "kind \"actions\" is declared but there is no [[action]]; actions.list may still add some at run time");
    }
    // panels
    let mut pids = BTreeSet::new();
    for (i, pnl) in m.panels.iter().enumerate() {
        if !pids.insert(pnl.id.clone()) {
            rep.err(
                format!("/panel/{i}/id"),
                format!("duplicate panel \"{}\"", pnl.id),
            );
        }
    }
    // permissions
    for (i, f) in m
        .permissions
        .fs_read
        .iter()
        .chain(m.permissions.fs_write.iter())
        .enumerate()
    {
        if f.contains("..") {
            rep.err(
                format!("/permissions/fs/{i}"),
                "paths with .. are not allowed",
            );
        }
    }
    for (i, p) in m.permissions.spawn.iter().enumerate() {
        if p.contains(' ') {
            rep.err(
                format!("/permissions/spawn/{i}"),
                "list program names only, no arguments",
            );
        }
    }
    if !m.permissions.events.is_empty() && !m.has_kind("events") && !m.kinds.is_empty() {
        rep.warn(
            "/permissions/events",
            "events are listed but kinds does not contain \"events\"",
        );
    }
    if m.has_kind("events") && m.permissions.events.is_empty() {
        rep.warn(
            "/permissions/events",
            "kind \"events\" is declared but no events are subscribed",
        );
    }
    if m.permissions.launch && m.run.is_none() {
        rep.warn(
            "/permissions/launch",
            "launch permission without a process has no effect",
        );
    }
    let _ = json;
}

/// Every `field` a rule names, at any depth (a leaf is an object with a `field` key; groups hold
/// lists of nodes).
fn rule_fields(v: &serde_json::Value, out: &mut Vec<String>) {
    match v {
        serde_json::Value::Object(o) => {
            if let Some(f) = o.get("field") {
                out.push(f.as_str().map_or_else(|| f.to_string(), str::to_string));
            }
            for (k, x) in o {
                if k != "field" {
                    rule_fields(x, out);
                }
            }
        }
        serde_json::Value::Array(a) => a.iter().for_each(|x| rule_fields(x, out)),
        _ => {}
    }
}

/// Why a badge's rule is refused at load, if it is (spec 8.2): not a JSON object, over the rule
/// cap, or naming a field outside this extension's own filterable fields and the `core.*`,
/// `play.*`, `state.*` and `lutris.*` namespaces. The full rule check (operators, depth, types)
/// is the rule engine's; a rule it cannot use shows no badge.
pub fn badge_rule_error(m: &Manifest, b: &BadgeDef) -> Option<String> {
    let raw = b.rule.as_ref()?;
    let rule = match raw {
        serde_json::Value::String(t) => match serde_json::from_str::<serde_json::Value>(t) {
            Ok(v) => v,
            Err(e) => return Some(format!("the rule is not valid JSON: {e}")),
        },
        v => v.clone(),
    };
    if !rule.is_object() {
        return Some("the rule must be a table (an object such as {\"all\": [...]})".into());
    }
    if rule.to_string().len() > BADGE_RULE_MAX_BYTES {
        return Some(format!(
            "the rule is longer than {BADGE_RULE_MAX_BYTES} bytes"
        ));
    }
    let own = format!("x.{}.", m.id);
    let mut fields = vec![];
    rule_fields(&rule, &mut fields);
    for f in fields {
        if let Some(name) = f.strip_prefix(&own) {
            match m.fields.iter().find(|d| d.id == name) {
                Some(d) if d.filterable => continue,
                Some(_) => {
                    return Some(format!(
                        "the rule names \"{f}\", which is not filterable (set filterable = true on its [[field]])"
                    ));
                }
                None => {
                    return Some(format!(
                        "the rule names \"{f}\", which has no [[field]] id = \"{name}\""
                    ));
                }
            }
        }
        let core = ["core.", "play.", "state.", "lutris."]
            .iter()
            .any(|p| f.starts_with(p) && f.len() > p.len());
        if !core {
            return Some(format!(
                "the rule names \"{f}\"; a badge rule may name only x.{}.* fields of this extension and core.*, play.*, state.* or lutris.* fields",
                m.id
            ));
        }
    }
    None
}

/// Find a program on PATH.
pub fn which(name: &str) -> Option<std::path::PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|d| d.join(name))
        .find(|p| {
            use std::os::unix::fs::PermissionsExt;
            p.is_file()
                && std::fs::metadata(p)
                    .map(|m| m.permissions().mode() & 0o111 != 0)
                    .unwrap_or(false)
        })
}

const FS_VARS: &[&str] = &[
    "HOME",
    "XDG_DATA_HOME",
    "XDG_CACHE_HOME",
    "STEAM_ROOT",
    "LUTRIS_DATA",
];

/// Why a folder in `fs_read` / `fs_write` is refused, if it is: it must be an absolute path or
/// start with a known `$VARIABLE/`, name something below the root, and not use `..`.
pub fn bad_fs_path(f: &str) -> Option<String> {
    let t = f.trim_end_matches('/');
    if t.is_empty() {
        return Some("the whole disk (/) cannot be listed; name a folder".into());
    }
    if f.split('/').any(|c| c == "..") {
        return Some("a path must not contain ..".into());
    }
    if let Some(rest) = f.strip_prefix('$') {
        let (name, tail) = rest.split_once('/').unwrap_or((rest, ""));
        let name = name.trim_matches(['{', '}']);
        if !FS_VARS.contains(&name) {
            return Some(format!(
                "unknown path variable ${name}; known: {}",
                FS_VARS
                    .iter()
                    .map(|v| format!("${v}"))
                    .collect::<Vec<_>>()
                    .join(" ")
            ));
        }
        if name == "HOME" && tail.trim_matches('/').is_empty() {
            return Some(
                "the whole home folder ($HOME) cannot be listed; name a folder below it".into(),
            );
        }
        return None;
    }
    if !f.starts_with('/') {
        return Some("a path must be absolute or start with a variable such as $HOME/...".into());
    }
    None
}
