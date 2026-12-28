//! Badges (spec 5.8, 6.11, 8.2, D24, D85): which badges a game of the visible window shows.
//!
//! Every badge is a rule or a named source and appears only when that rule or source gives a **known
//! true**; an unknown source shows no badge, never a placeholder. The seven core badges each have one
//! source line in [`CORE_KEYS`] order (the table of 5.8); an extension's declarative badge has a rule
//! (8.2), which may name only the extension's own fields and the `core.*`, `play.*`, `state.*` and
//! `lutris.*` fields. Evaluation is for the visible window only: the query thread fills `temp.visible`
//! once and every badge is a join with it, all in one pass over the same snapshot.

use crate::compile::{CompileCtx, Needs, compile};
use crate::conn::{QueryConn, Result};
use crate::ids::Ids;
use crate::registry::Registry;
use lco_base::ExtFieldSource;
use rusqlite::params_from_iter;
use rusqlite::types::Value as SqlValue;
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};

/// `Badge.source` of every core badge (D85).
pub const CORE_SOURCE: &str = "core";
/// The seven core badges of 0002 (5.8), in the order of the table.
pub const CORE_KEYS: [&str; 7] = [
    "installed",
    "favourite",
    "running",
    "hidden",
    "new",
    "completed",
    "achievements",
];
/// "Recently installed": `installed_at` within this many local calendar days (`age_lt`, 5.2). A constant in
/// code, not a setting.
pub const NEW_DAYS: i64 = 14;
/// Badges of one extension that are evaluated at most (5.8).
pub const MAX_EXT_BADGES: usize = 20;

/// One badge definition: a `badge_def` row (core) or an extension's `[[badge]]` (8.2).
#[derive(Debug, Clone, PartialEq)]
pub struct BadgeSpec {
    pub key: String,
    pub label: String,
    pub icon: String,
    pub kind: String,
    pub tone: String,
    pub importance: i64,
    /// `tile`, `page` or `both`.
    pub scope: String,
    pub enabled: bool,
    pub description: String,
    /// `core`, or the extension id. A `user` badge is Later (1.3) and is never shown.
    pub source: String,
    /// The declarative rule of an extension badge; core badges have none (their source is in code).
    pub rule: Option<String>,
}

/// A badge on one game (`Badge`, 7.1).
#[derive(Debug, Clone, PartialEq)]
pub struct Badge {
    /// The core key, or `<extension id>/<key>`.
    pub key: String,
    pub label: String,
    pub icon: String,
    pub kind: String,
    pub tone: String,
    pub importance: i64,
    pub scope: String,
    /// `core` or the extension id.
    pub source: String,
    pub description: String,
}

/// The SQL of each core badge but `running` (which is the launch tracker's state, not data): true only
/// when its source is known and true; `new` binds its bound as `?1`.
fn core_sql(key: &str) -> Option<&'static str> {
    Some(match key {
        "installed" => "v.installed = 1",
        // NULL while cats_stale = 1 (D64): absent
        "favourite" => "v.favourite = 1",
        "hidden" => "v.hidden = 1",
        // NULL installed_at: absent
        "new" => "v.installed_at >= ?1",
        // no status set: absent
        "completed" => {
            "(SELECT cs.is_completed FROM game_state gs JOIN completion_status cs ON cs.id = gs.completion_id WHERE gs.game_key = v.game_key) = 1"
        }
        // absent until the phase that fills achievement_summary; never "0/0"
        "achievements" => {
            "EXISTS (SELECT 1 FROM achievement_summary a WHERE a.game_key = v.game_key)"
        }
        _ => return None,
    })
}

/// May an extension's badge rule name these fields (8.2)? Only the extension's own `x.<ext-id>.*`
/// fields and `core.*`, `play.*`, `state.*` and `lutris.*`. An extension field id splits at its last dot
/// (a field name has no dot, `docs/extensions/protocol.md`), so for the extension `acme` the field
/// `x.acme.tracker.score` is the extension `acme.tracker`'s and is refused. `Err` names the first field
/// that is not allowed (one error line in the extension list), or says the text is not a rule.
pub fn check_badge_rule(ext_id: &str, rule: &str) -> std::result::Result<(), String> {
    let root: Value =
        serde_json::from_str(rule).map_err(|_| "the badge rule is not JSON".to_string())?;
    let own = format!("x.{ext_id}");
    let mut bad = None;
    walk_fields(&root, &mut |f| {
        let ok = f
            .rsplit_once('.')
            .is_some_and(|(ns, name)| ns == own && !name.is_empty())
            || ["core.", "play.", "state.", "lutris."]
                .iter()
                .any(|p| f.starts_with(p));
        if !ok && bad.is_none() {
            bad = Some(f.to_string());
        }
    });
    match bad {
        Some(f) => Err(format!(
            "the badge rule names the field {f}, which it may not use"
        )),
        None => Ok(()),
    }
}

fn walk_fields(v: &Value, f: &mut impl FnMut(&str)) {
    match v {
        Value::Object(o) => {
            if let Some(Value::String(field)) = o.get("field") {
                f(field);
            }
            for k in ["all", "any", "none"] {
                if let Some(Value::Array(a)) = o.get(k) {
                    for c in a {
                        walk_fields(c, f);
                    }
                }
            }
        }
        Value::Array(a) => a.iter().for_each(|c| walk_fields(c, f)),
        _ => {}
    }
}

impl QueryConn {
    /// The badges of the games of `window` (5.8): the enabled core badges whose source is known and true,
    /// then the enabled extension badges whose rule is a known true, at most [`MAX_EXT_BADGES`] per
    /// extension, a rule that names a field it may not use is never shown. Per game, core badges come first,
    /// then extension badges, each by `importance`, highest first (then the key). `running` holds the keys
    /// the launch tracker of this process reports as launching, running or stopping. The caller has called
    /// [`QueryConn::refresh`]. A game with no badge has no entry. An extension badge whose rule reads a
    /// lazy table that fails to build, or runs over [`crate::conn::BUILD_LIMIT`], is absent for this call
    /// (one log line; the build is tried once per call) and every other badge is answered: the call never
    /// returns [`crate::conn::Error::BuildTooSlow`]; the next call builds again.
    #[allow(clippy::too_many_arguments)]
    pub fn badges(
        &mut self,
        window: &[String],
        defs: &[BadgeSpec],
        running: &HashSet<String>,
        reg: &Registry,
        ext: &dyn ExtFieldSource,
        now: i64,
    ) -> Result<BTreeMap<String, Vec<Badge>>> {
        self.set_visible(window)?;
        let mut out: BTreeMap<String, Vec<(u8, Badge)>> = BTreeMap::new();
        let in_window: HashSet<&String> = window.iter().collect();
        let mut push = |key: &str, group: u8, spec: &BadgeSpec, badge_key: String, source: &str| {
            out.entry(key.to_string()).or_default().push((
                group,
                Badge {
                    key: badge_key,
                    label: spec.label.clone(),
                    icon: spec.icon.clone(),
                    kind: spec.kind.clone(),
                    tone: spec.tone.clone(),
                    importance: spec.importance,
                    scope: spec.scope.clone(),
                    source: source.to_string(),
                    description: spec.description.clone(),
                },
            ));
        };
        // core badges: one pass
        let core: Vec<&BadgeSpec> = defs
            .iter()
            .filter(|d| d.enabled && d.source == CORE_SOURCE && CORE_KEYS.contains(&d.key.as_str()))
            .collect();
        let with_sql: Vec<(&BadgeSpec, &'static str)> = core
            .iter()
            .filter_map(|d| core_sql(&d.key).map(|s| (*d, s)))
            .collect();
        if !with_sql.is_empty() {
            let bound = self
                .zone()
                .midnight_days_before(now, NEW_DAYS)
                .unwrap_or(i64::MAX);
            let cols: Vec<String> = with_sql.iter().map(|(_, s)| format!("({s})")).collect();
            let sql = format!(
                "SELECT v.game_key, {} FROM v_game v JOIN visible w ON w.game_key = v.game_key",
                cols.join(", ")
            );
            // only the `new` line has a bound value
            let params: Vec<SqlValue> = if with_sql.iter().any(|(d, _)| d.key == "new") {
                vec![SqlValue::Integer(bound)]
            } else {
                Vec::new()
            };
            let mut st = self.conn.prepare(&sql)?;
            let mut rows = st.query(params_from_iter(params.iter()))?;
            while let Some(r) = rows.next()? {
                let key: String = r.get(0)?;
                for (i, (spec, _)) in with_sql.iter().enumerate() {
                    // a known true only: NULL (unknown) and 0 show nothing
                    if r.get::<_, Option<i64>>(i + 1)? == Some(1) {
                        push(&key, 0, spec, spec.key.clone(), CORE_SOURCE);
                    }
                }
            }
        }
        if let Some(spec) = core.iter().find(|d| d.key == "running") {
            for key in running.iter().filter(|k| in_window.contains(k)) {
                push(key, 0, spec, spec.key.clone(), CORE_SOURCE);
            }
        }
        // extension badges: each its rule, joined with the window
        let ids = Ids::load(&self.conn)?;
        let zone = self.zone().clone();
        let ctx = CompileCtx {
            zone: &zone,
            now,
            ids: &ids,
        };
        let mut per_ext: BTreeMap<&str, usize> = BTreeMap::new();
        // a lazy table that did not build in this call (an error, or over the 2 s limit): every badge that
        // reads it is absent for this window and the build is not tried again until the next call
        // (verification 3, p4-rules-v3-defects-1; RU-50)
        let (mut play_failed, mut field_failed) = (false, false);
        for spec in defs
            .iter()
            .filter(|d| d.enabled && d.source != CORE_SOURCE && d.source != "user")
        {
            let Some(rule) = spec.rule.as_deref() else {
                continue; // a definition only (8.2): never evaluated, not counted toward the 20 (RU-22)
            };
            let n = per_ext.entry(spec.source.as_str()).or_default();
            if *n >= MAX_EXT_BADGES {
                continue;
            }
            *n += 1;
            if check_badge_rule(&spec.source, rule).is_err() {
                continue;
            }
            // a damaged rule compiles to NULL and matches nothing
            let c = compile(rule, reg, &ctx);
            for (needed, failed, needs) in [
                (
                    c.needs.play,
                    &mut play_failed,
                    Needs {
                        play: true,
                        field: false,
                    },
                ),
                (
                    c.needs.field,
                    &mut field_failed,
                    Needs {
                        play: false,
                        field: true,
                    },
                ),
            ] {
                if needed
                    && !*failed
                    && let Err(e) = self.ensure(needs, reg, ext)
                {
                    tracing::warn!("extension badges that need this table are left out: {e}");
                    *failed = true;
                }
            }
            if (c.needs.play && play_failed) || (c.needs.field && field_failed) {
                continue;
            }
            let sql = format!(
                "SELECT v.game_key FROM v_game v JOIN visible w ON w.game_key = v.game_key WHERE {}",
                c.expr
            );
            let keys = (|| -> rusqlite::Result<Vec<String>> {
                let mut st = self.conn.prepare(&sql)?;
                let rows = st.query_map(params_from_iter(c.params.iter()), |r| r.get(0))?;
                rows.collect()
            })();
            let keys = match keys {
                Ok(k) => k,
                Err(e) => {
                    tracing::warn!("the badge {}/{} is left out: {e}", spec.source, spec.key);
                    continue;
                }
            };
            let badge_key = format!("{}/{}", spec.source, spec.key);
            for k in keys {
                push(&k, 1, spec, badge_key.clone(), &spec.source);
            }
        }
        Ok(out
            .into_iter()
            .map(|(k, mut v)| {
                v.sort_by(|a, b| {
                    a.0.cmp(&b.0)
                        .then(b.1.importance.cmp(&a.1.importance))
                        .then_with(|| a.1.key.cmp(&b.1.key))
                });
                (k, v.into_iter().map(|(_, b)| b).collect())
            })
            .collect())
    }
}
