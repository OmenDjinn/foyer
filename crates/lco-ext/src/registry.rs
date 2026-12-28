//! Contribution registries and the traits every source implements. The process adapter
//! (extension) and the built-in sources implement the SAME traits; merge, cache and UI never
//! branch on which one they talk to (phase3-spec 6.3).

use crate::manifest::{ActionDef, FieldDef, Manifest, When};
use crate::merge::FieldValue;
use lco_base::percent_encode;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::atomic::AtomicBool;

/// A game as the host describes it to sources (protocol.md 8.1).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GameRef {
    pub key: String,
    pub name: String,
    pub slug: String,
    pub runner: String,
    pub platform: String,
    pub store: String,
    pub installed: bool,
    pub running: bool,
    pub ids: BTreeMap<String, String>,
    pub year: Option<i32>,
    pub dir: Option<String>,
    pub prefix: Option<String>,
    pub exe: Option<String>,
}

impl GameRef {
    /// The JSON an extension sees. `dir`, `prefix` and `exe` only with the `game_paths` permission.
    pub fn wire(&self, game_paths: bool) -> Value {
        let mut v = json!({
            "key": self.key, "name": self.name, "slug": self.slug, "runner": self.runner,
            "platform": self.platform, "store": self.store, "installed": self.installed, "ids": self.ids,
        });
        if let Some(y) = self.year {
            v["year"] = json!(y);
        }
        if game_paths {
            for (k, x) in [
                ("dir", &self.dir),
                ("prefix", &self.prefix),
                ("exe", &self.exe),
            ] {
                if let Some(x) = x {
                    v[k] = json!(x);
                }
            }
        }
        v
    }
}

/// Why a source did not give an answer. The host shows cached values for everything but `NotFound`.
#[derive(Debug, Clone, PartialEq)]
pub enum SourceError {
    NotFound,
    Unauthorized(String),
    RateLimited(Option<u64>),
    Unavailable(String),
    Denied(String),
    Crashed(String),
    Cancelled,
    Other(String),
}

impl SourceError {
    pub fn from_rpc(code: i64, message: &str, data: Option<&Value>) -> SourceError {
        use crate::codes::*;
        match code {
            NOT_FOUND => SourceError::NotFound,
            UNAUTHORIZED => SourceError::Unauthorized(
                data.and_then(|d| d.get("hint"))
                    .and_then(|h| h.as_str())
                    .unwrap_or(message)
                    .to_string(),
            ),
            RATE_LIMITED => SourceError::RateLimited(
                data.and_then(|d| d.get("retry_after_s"))
                    .and_then(|v| v.as_u64()),
            ),
            UNAVAILABLE => SourceError::Unavailable(message.to_string()),
            PERMISSION_DENIED => SourceError::Denied(message.to_string()),
            CANCELLED => SourceError::Cancelled,
            _ => SourceError::Other(format!("{code}: {message}")),
        }
    }
}

impl std::fmt::Display for SourceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SourceError::NotFound => write!(f, "no data for this game"),
            SourceError::Unauthorized(h) => write!(f, "needs setup: {h}"),
            SourceError::RateLimited(_) => write!(f, "rate limited"),
            SourceError::Unavailable(m)
            | SourceError::Other(m)
            | SourceError::Denied(m)
            | SourceError::Crashed(m) => write!(f, "{m}"),
            SourceError::Cancelled => write!(f, "cancelled"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct MetaRequest {
    pub game: GameRef,
    pub want_fields: Vec<String>,
    pub want_media: Vec<String>,
    pub known: BTreeMap<String, String>,
    pub locale: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct MetaAnswer {
    pub fields: BTreeMap<String, FieldValue>,
    /// role to MediaRef objects (validated by the service)
    pub media: BTreeMap<String, Vec<Value>>,
    pub ids: BTreeMap<String, String>,
    pub ttl_s: Option<i64>,
    pub not_found: bool,
    /// The extension built this answer from an old copy of a web page (`host.http` said
    /// `stale: true`): the answer is shown, but asked again soon.
    pub from_stale_http: bool,
}

pub trait MetadataSource: Send + Sync {
    fn id(&self) -> &str;
    fn priority(&self) -> i64;
    fn ttl_s(&self) -> i64 {
        604_800
    }
    fn negative_ttl_s(&self) -> i64 {
        86_400
    }
    /// Field ids this source may return (core ids or `x.<ext>.<name>`).
    fn fields(&self) -> Vec<String>;
    /// Id names this source may publish for a game (`steam_appid`, `hltb_id` ...). Ids it
    /// returns that are not listed are dropped.
    fn provides_ids(&self) -> Vec<String> {
        vec![]
    }
    /// Id names whose values change what this source answers (`match` in the manifest). They
    /// are part of the cache key, so a corrected id asks again.
    fn match_ids(&self) -> Vec<String> {
        vec![]
    }
    /// Media roles this source may return.
    fn media_roles(&self) -> Vec<String> {
        vec![]
    }
    /// Does the game carry the ids this source needs? (`match` in the manifest.)
    fn wants(&self, game: &GameRef, known: &BTreeMap<String, String>) -> bool;
    /// Enabled, consented, set up.
    fn available(&self) -> bool {
        true
    }
    /// The priority this source has in `t_source_prio` (what the rule engine ranks its stored
    /// values by), or `None` when it is not listed there: an extension that is off, whose consent
    /// was withdrawn or that was removed. An extension that is on but needs setup is listed (its
    /// fields are still declared), though not [`MetadataSource::available`]. A lookup ranks a
    /// saved answer of a source that is not listed at 0, as the rule engine does, and keeps only
    /// the answers of listed sources in `field_value` (spec 5.4, 8.1). Default: listed, at
    /// [`MetadataSource::priority`] (the built-in sources).
    fn published_priority(&self) -> Option<i64> {
        Some(self.priority())
    }
    fn fetch(
        &self,
        req: &MetaRequest,
        cancel: Option<&AtomicBool>,
    ) -> Result<MetaAnswer, SourceError>;
}

/// One entry of a menu.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ActionEntry {
    /// `core.play` or `<ext-id>:<action-id>`
    pub id: String,
    pub owner: String,
    pub label: String,
    pub icon: String,
    pub group: String,
    pub order: i64,
    pub confirm: Option<String>,
    pub long_running: bool,
    pub enabled: bool,
    /// What the host does: `core`, `open_url`, `command` or `rpc`.
    pub kind: &'static str,
}

/// What an action's `when` is checked against.
#[derive(Debug, Clone, Default)]
pub struct ActionCtx {
    pub runner: String,
    pub platform: String,
    pub store: String,
    pub installed: bool,
    pub running: bool,
    pub fields: Vec<String>,
    pub ids: Vec<String>,
}

impl ActionCtx {
    pub fn of(g: &GameRef, fields: Vec<String>) -> ActionCtx {
        ActionCtx {
            runner: g.runner.clone(),
            platform: g.platform.clone(),
            store: g.store.clone(),
            installed: g.installed,
            running: g.running,
            fields,
            ids: g.ids.keys().cloned().collect(),
        }
    }
}

fn ci_in(list: &[String], v: &str) -> bool {
    list.is_empty() || list.iter().any(|x| x.eq_ignore_ascii_case(v))
}

pub fn when_matches(w: &When, c: &ActionCtx) -> bool {
    ci_in(&w.runner, &c.runner)
        && ci_in(&w.platform, &c.platform)
        && ci_in(&w.store, &c.store)
        && w.installed.is_none_or(|v| v == c.installed)
        && w.running.is_none_or(|v| v == c.running)
        && w.has_field
            .as_ref()
            .is_none_or(|f| c.fields.iter().any(|x| x == f))
        && w.has_id
            .as_ref()
            .is_none_or(|f| c.ids.iter().any(|x| x == f))
}

// ---- field registry ---------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FieldInfo {
    pub id: String,
    pub label: String,
    pub kind: String,
    pub group: String,
    /// Position inside the group (core fields: the spec table; extension fields: after them).
    pub order: i64,
    pub icon: String,
    pub filterable: bool,
    pub sortable: bool,
    /// Protocol 1.1 (extension fields only here; the rule engine's registry decides the core ones).
    pub groupable: bool,
    /// `core` or the extension id
    pub owner: String,
}

/// The groups drawn on the selected-game view itself; every other group is behind the
/// Details button (docs/phase3-spec.md 5.2, "Core field table").
pub const DIRECT_GROUPS: &[&str] = &["badges", "stats", "achievements"];

impl FieldInfo {
    /// Drawn directly on the selected-game view (else behind Details).
    pub fn direct(&self) -> bool {
        DIRECT_GROUPS.contains(&self.group.as_str())
    }
}

#[allow(clippy::too_many_arguments)]
fn core(
    id: &str,
    label: &str,
    kind: &str,
    group: &str,
    order: i64,
    filterable: bool,
    sortable: bool,
) -> FieldInfo {
    FieldInfo {
        id: id.into(),
        label: label.into(),
        kind: kind.into(),
        group: group.into(),
        order,
        icon: String::new(),
        filterable,
        sortable,
        groupable: false,
        owner: "core".into(),
    }
}

/// The core ids of protocol.md section 2 with their kind, group and order: the one table the
/// host uses, and the table of docs/phase3-spec.md 5.2 (a test compares them). Extensions add
/// `x.<ext>.<name>`.
pub fn core_fields() -> Vec<FieldInfo> {
    vec![
        core("playtime", "Play time", "duration", "stats", 10, true, true),
        core(
            "last_played",
            "Last played",
            "date",
            "stats",
            20,
            true,
            true,
        ),
        core(
            "disk_size",
            "Size on disk",
            "number",
            "stats",
            30,
            true,
            true,
        ),
        core(
            "hltb_main",
            "Main story",
            "duration",
            "stats",
            40,
            true,
            true,
        ),
        core(
            "hltb_plus",
            "Main + extras",
            "duration",
            "stats",
            41,
            true,
            true,
        ),
        core(
            "hltb_complete",
            "Completionist",
            "duration",
            "stats",
            42,
            true,
            true,
        ),
        core(
            "protondb_tier",
            "ProtonDB",
            "tier",
            "badges",
            10,
            true,
            false,
        ),
        core(
            "controller_support",
            "Controller support",
            "chip",
            "badges",
            20,
            true,
            false,
        ),
        core(
            "maturity_rating",
            "Maturity rating",
            "chip",
            "badges",
            30,
            true,
            false,
        ),
        core("edition", "Edition", "text", "badges", 40, false, false),
        core("genre", "Genre", "list", "badges", 50, true, false),
        core(
            "achievements",
            "Achievements",
            "progress",
            "achievements",
            10,
            true,
            true,
        ),
        core("developer", "Developer", "list", "details", 10, true, false),
        core("publisher", "Publisher", "list", "details", 20, true, false),
        core("franchise", "Franchise", "text", "details", 30, true, false),
        core(
            "release_date",
            "Release date",
            "date",
            "details",
            40,
            true,
            true,
        ),
        core(
            "short_description",
            "Description",
            "text",
            "about",
            10,
            false,
            false,
        ),
        core("game_modes", "Game modes", "list", "about", 20, true, false),
        core("features", "Features", "list", "about", 30, true, false),
    ]
}

/// Where an extension's own fields start in the order: after every core field.
pub const EXTENSION_FIELD_ORDER: i64 = 1000;

#[derive(Debug, Default)]
pub struct FieldRegistry {
    fields: BTreeMap<String, FieldInfo>,
}

impl FieldRegistry {
    pub fn new() -> FieldRegistry {
        let mut r = FieldRegistry::default();
        for f in core_fields() {
            r.fields.insert(f.id.clone(), f);
        }
        r
    }
    /// Register the fields an extension declares. Replaces its earlier registration.
    pub fn register_extension(&mut self, m: &Manifest) {
        self.unregister_extension(&m.id);
        for FieldDef {
            id,
            label,
            kind,
            group,
            icon,
            filterable,
            sortable,
            groupable,
        } in &m.fields
        {
            let full = m.field_id(id);
            self.fields.insert(
                full.clone(),
                FieldInfo {
                    id: full,
                    label: label.clone(),
                    kind: kind.clone(),
                    group: if group.is_empty() {
                        "details".into()
                    } else {
                        group.clone()
                    },
                    order: EXTENSION_FIELD_ORDER,
                    icon: icon.clone(),
                    filterable: *filterable,
                    sortable: *sortable,
                    groupable: *groupable,
                    owner: m.id.clone(),
                },
            );
        }
    }
    pub fn unregister_extension(&mut self, ext_id: &str) {
        self.fields.retain(|_, f| f.owner != ext_id);
    }
    pub fn get(&self, id: &str) -> Option<&FieldInfo> {
        self.fields.get(id)
    }
    pub fn list(&self) -> Vec<&FieldInfo> {
        self.fields.values().collect()
    }
}

// ---- action registry --------------------------------------------------------------------

#[derive(Debug, Clone)]
struct RegAction {
    owner: String,
    def: ActionDef,
    kind: &'static str,
}

#[derive(Debug)]
pub struct ActionRegistry {
    actions: Vec<RegAction>,
}

fn core_action(
    id: &str,
    label: &str,
    icon: &str,
    group: &str,
    order: i64,
    when: When,
) -> RegAction {
    RegAction {
        owner: "core".into(),
        kind: "core",
        def: ActionDef {
            id: id.into(),
            label: label.into(),
            icon: icon.into(),
            group: Some(group.into()),
            order: Some(order),
            when,
            ..Default::default()
        },
    }
}

impl ActionRegistry {
    /// With the core actions (Play, Stop, Favourite, Hide, Properties, Add to category), which
    /// are registered the same way extension actions are.
    pub fn new() -> ActionRegistry {
        let w = |installed: Option<bool>, running: Option<bool>| When {
            installed,
            running,
            ..Default::default()
        };
        ActionRegistry {
            actions: vec![
                core_action(
                    "play",
                    "Play",
                    "play",
                    "game",
                    0,
                    w(Some(true), Some(false)),
                ),
                core_action("stop", "Stop", "stop", "game", 1, w(None, Some(true))),
                core_action(
                    "favourite",
                    "Favourite",
                    "star",
                    "game",
                    10,
                    When::default(),
                ),
                core_action("hide", "Hide", "eye-off", "game", 11, When::default()),
                core_action(
                    "category",
                    "Add to category",
                    "folder",
                    "game",
                    12,
                    When::default(),
                ),
                core_action(
                    "properties",
                    "Properties",
                    "info",
                    "game",
                    20,
                    When::default(),
                ),
            ],
        }
    }

    pub fn register_extension(&mut self, m: &Manifest) {
        self.unregister_extension(&m.id);
        for a in &m.actions {
            let kind = if a.open_url.is_some() {
                "open_url"
            } else if a.command.is_some() {
                "command"
            } else {
                "rpc"
            };
            self.actions.push(RegAction {
                owner: m.id.clone(),
                def: a.clone(),
                kind,
            });
        }
    }
    pub fn unregister_extension(&mut self, ext_id: &str) {
        self.actions.retain(|a| a.owner != ext_id);
    }

    /// The entries of a group for one game, in menu order.
    pub fn list(&self, group: &str, ctx: &ActionCtx) -> Vec<ActionEntry> {
        let mut v: Vec<ActionEntry> = self
            .actions
            .iter()
            .filter(|a| a.def.group() == group && when_matches(&a.def.when, ctx))
            .map(|a| ActionEntry {
                id: if a.owner == "core" {
                    format!("core.{}", a.def.id)
                } else {
                    format!("{}:{}", a.owner, a.def.id)
                },
                owner: a.owner.clone(),
                label: a.def.label.clone(),
                icon: a.def.icon.clone(),
                group: a.def.group().to_string(),
                order: a.def.order.unwrap_or(100),
                confirm: match &a.def.confirm {
                    Some(Value::String(s)) => Some(s.clone()),
                    Some(Value::Bool(true)) => Some(format!("{}?", a.def.label)),
                    _ => None,
                },
                long_running: a.def.long_running,
                enabled: true,
                kind: a.kind,
            })
            .collect();
        v.sort_by(|a, b| a.order.cmp(&b.order).then(a.id.cmp(&b.id)));
        v
    }

    pub fn find(&self, full_id: &str) -> Option<(&str, &ActionDef, &'static str)> {
        self.actions.iter().find_map(|a| {
            let id = if a.owner == "core" {
                format!("core.{}", a.def.id)
            } else {
                format!("{}:{}", a.owner, a.def.id)
            };
            (id == full_id).then_some((a.owner.as_str(), &a.def, a.kind))
        })
    }
}

impl Default for ActionRegistry {
    fn default() -> Self {
        Self::new()
    }
}

// ---- templates ---------------------------------------------------------------------------

fn lookup(g: &GameRef, name: &str) -> Option<String> {
    match name {
        "game.name" => Some(g.name.clone()),
        "game.slug" => Some(g.slug.clone()),
        "game.key" => Some(g.key.clone()),
        "game.runner" => Some(g.runner.clone()),
        "game.platform" => Some(g.platform.clone()),
        "game.store" => Some(g.store.clone()),
        _ => name
            .strip_prefix("game.ids.")
            .and_then(|k| g.ids.get(k).cloned()),
    }
}

/// `open_url` template: placeholders are percent-encoded. A placeholder with no value makes the
/// action unavailable (None), never an URL with a hole.
pub fn expand_url(template: &str, g: &GameRef) -> Option<String> {
    expand(template, g, |v| percent_encode(&v))
}

fn expand(template: &str, g: &GameRef, enc: impl Fn(String) -> String) -> Option<String> {
    let mut out = String::new();
    let mut rest = template;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        let j = rest[i..].find('}')? + i;
        let v = lookup(g, &rest[i + 1..j])?;
        if v.is_empty() {
            return None;
        }
        out.push_str(&enc(v));
        rest = &rest[j + 1..];
    }
    out.push_str(rest);
    Some(out)
}

/// `command` template: one argv element per template element, never a shell. A placeholder
/// that expands to something starting with `-` in an element that is only a placeholder (a
/// positional argument) is refused unless it comes after a bare `--`, so a game called
/// `-x` cannot become an option. Returns Err with the reason.
pub fn expand_command(template: &[String], g: &GameRef) -> Result<Vec<String>, String> {
    let mut out = vec![];
    let mut after_dd = false;
    for (i, t) in template.iter().enumerate() {
        if t == "--" {
            after_dd = true;
        }
        let whole_placeholder =
            t.starts_with('{') && t.ends_with('}') && t.matches('{').count() == 1;
        let v = expand(t, g, |v| v)
            .ok_or_else(|| format!("argument {i} needs a value this game does not have"))?;
        if i > 0
            && !after_dd
            && v.starts_with('-')
            && t.contains('{')
            && (whole_placeholder || t.starts_with('{'))
        {
            return Err(format!(
                "argument {i} would start with '-' (\"{v}\") and could be read as an option; put a -- before it"
            ));
        }
        if v.contains('\0') {
            return Err("an argument contains NUL".into());
        }
        out.push(v);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A quick id map for the tests.
    fn ids(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn the_time_to_beat_fields_keep_their_phase_3_ids_and_name_no_site() {
        // r2 final: the ids are part of an additive-only contract; IGDB data is published under them and the
        // source is the value's provenance, so no label may say HowLongToBeat (or any other site)
        let f = core_fields();
        for (id, label) in [
            ("hltb_main", "Main story"),
            ("hltb_plus", "Main + extras"),
            ("hltb_complete", "Completionist"),
        ] {
            let x = f
                .iter()
                .find(|x| x.id == id)
                .unwrap_or_else(|| panic!("{id} is gone"));
            assert_eq!(x.label, label);
            let l = x.label.to_lowercase();
            assert!(
                !l.contains("howlong") && !l.contains("hltb") && !l.contains("igdb"),
                "{}",
                x.label
            );
        }
        assert!(
            !f.iter().any(|x| x.id.starts_with("time_to_beat")),
            "no second set of ids"
        );
    }

    fn game(name: &str) -> GameRef {
        GameRef {
            key: "g1-abc".into(),
            name: name.into(),
            slug: "s".into(),
            ids: ids(&[("steam_appid", "42")]),
            ..Default::default()
        }
    }

    #[test]
    fn url_placeholders_are_percent_encoded() {
        assert_eq!(
            expand_url("https://x.example/?q={game.name}", &game("A&B/C d")).unwrap(),
            "https://x.example/?q=A%26B%2FC%20d"
        );
        assert_eq!(
            expand_url("https://x/{game.ids.steam_appid}", &game("A")).unwrap(),
            "https://x/42"
        );
        assert_eq!(
            expand_url("https://x/{game.ids.gog_id}", &game("A")),
            None,
            "no hole in the URL"
        );
    }

    #[test]
    fn command_option_injection_is_refused() {
        let t: Vec<String> = ["ludusavi", "backup", "{game.name}"]
            .map(String::from)
            .to_vec();
        assert!(expand_command(&t, &game("Tetris")).is_ok());
        let e = expand_command(&t, &game("-x")).unwrap_err();
        assert!(e.contains("option"), "{e}");
        // after a bare -- it is data
        let t2: Vec<String> = ["ludusavi", "backup", "--", "{game.name}"]
            .map(String::from)
            .to_vec();
        assert_eq!(expand_command(&t2, &game("-x")).unwrap()[3], "-x");
        // a fixed flag is fine
        let t3: Vec<String> = ["tool", "--name={game.name}"].map(String::from).to_vec();
        assert_eq!(expand_command(&t3, &game("-x")).unwrap()[1], "--name=-x");
    }

    #[test]
    fn core_actions_use_the_same_registry() {
        let r = ActionRegistry::new();
        let ctx = ActionCtx {
            installed: true,
            running: false,
            ..Default::default()
        };
        let ids: Vec<String> = r.list("game", &ctx).into_iter().map(|a| a.id).collect();
        assert_eq!(ids[0], "core.play");
        assert!(!ids.contains(&"core.stop".to_string()));
        let running = ActionCtx {
            installed: true,
            running: true,
            ..Default::default()
        };
        assert!(r.list("game", &running).iter().any(|a| a.id == "core.stop"));
    }

    #[test]
    fn when_filters() {
        let w = When {
            runner: vec!["wine".into()],
            has_id: Some("steam_appid".into()),
            ..Default::default()
        };
        let mut c = ActionCtx {
            runner: "WINE".into(),
            ids: vec!["steam_appid".into()],
            ..Default::default()
        };
        assert!(when_matches(&w, &c));
        c.runner = "linux".into();
        assert!(!when_matches(&w, &c));
    }

    #[test]
    fn game_paths_are_hidden_without_permission() {
        let mut g = game("A");
        g.dir = Some("/games/a".into());
        assert!(g.wire(false).get("dir").is_none());
        assert_eq!(g.wire(true)["dir"], "/games/a");
    }
}
