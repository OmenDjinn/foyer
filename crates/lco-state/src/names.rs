//! Names of tags, statuses and categories: one fold decides when two names are the same name
//! (phase 4 spec 4.2, D19, D44, D78), migration 0005's Rust step [`migrate_0005_names`], and the
//! fold re-run at open when `lco_base::FOLD_VERSION` changes ([`FoldNotice`]).
//!
//! SQLite's `COLLATE NOCASE` folds ASCII only, so before 0005 `Café` and `CAFÉ` (and an NFD
//! `Café`) could be three tags. The fold is `lco_base::fold` of the cleaned name (trimmed, runs of
//! white space made one space): `Café`, `CAFÉ` and the NFD `Café` are one fold, `cafe` is another
//! (the fold keeps accents). Every `name_fold` column is unique through an index.
//!
//! Rules store tag ids and status keys (5.1, D46). When twins are merged, every stored rule
//! (`filter_preset.rules`, `playlist.rules`, `badge_def.rule`) is rewritten from the removed id or
//! key to the kept one in the same transaction ([`rewrite_rule`]), so no rule goes `missing`.

use crate::{Result, StateDb};
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};

/// kv key: the fold version the stored `name_fold` columns were computed with.
pub const FOLD_VERSION_KEY: &str = "fold.version";

/// kv key: what migration 0005's name step merged ([`NameMerge`] as JSON), kept until the
/// console shows it ([`StateDb::take_name_merge`]). Written only when something was merged.
pub const MERGED_KEY: &str = "migrate.0005.merged";

/// The version of the fold behind the stored `name_fold` columns (`lco-base`, changed with the
/// fold body; stored in kv [`FOLD_VERSION_KEY`]).
pub use lco_base::FOLD_VERSION;

/// A name as it is shown and compared: trimmed, every run of white space one space.
pub fn clean_name(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The fold of a name ([`clean_name`], then `lco_base::fold`): the duplicate check of tags,
/// statuses and categories.
pub fn name_fold(s: &str) -> String {
    lco_base::fold(&clean_name(s))
}

/// The most characters a name may have (D19, `TextEntry.max-length`), counted on the name, never on
/// its fold.
pub const NAME_MAX_CHARS: usize = 60;

/// Names a tab (category or smart playlist) may not fold to (D19): Lutris's own `all` and
/// `favorite`, the spellings of the built-in tabs and the Hidden view. The same list as
/// `lco_core::categories::RESERVED_FOLDS` (lco-state cannot depend on lco-core, 12.1).
pub const RESERVED_FOLDS: [&str; 8] = [
    "all",
    "favorite",
    "favourite",
    "favourites",
    "favorites",
    "recent",
    "hidden",
    "hidden games",
];

/// What a name belongs to; the duplicate check is within one kind (6.3), and only the two kinds that
/// become tabs refuse a leading dot and a built-in tab name (D19; DA-15).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameKind {
    Tag,
    Status,
    Field,
    /// An option of an enum or multi_enum custom field (unique within its field).
    FieldOption,
    Preset,
    Playlist,
    Category,
}

impl NameKind {
    /// The word of the duplicate line ("A tag with that name exists").
    pub fn word(self) -> &'static str {
        match self {
            NameKind::Tag => "tag",
            NameKind::Status => "status",
            NameKind::Field => "field",
            NameKind::FieldOption => "option",
            NameKind::Preset => "filter",
            NameKind::Playlist => "playlist",
            NameKind::Category => "category",
        }
    }
    fn is_tab(self) -> bool {
        matches!(self, NameKind::Playlist | NameKind::Category)
    }
}

/// Why a name is refused (D19, 6.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameError {
    Empty,
    LeadingDot,
    Builtin,
    Duplicate,
    TooLong,
}

impl NameError {
    /// The line of spec 6.3 for this kind (the same texts as `lco_core::categories::NameError`).
    pub fn text(self, kind: NameKind) -> String {
        match self {
            NameError::Empty => "Type a name".into(),
            NameError::LeadingDot => "Names cannot start with a dot".into(),
            NameError::Builtin => "That name belongs to a built-in tab".into(),
            NameError::Duplicate => format!("A {} with that name exists", kind.word()),
            NameError::TooLong => format!("{NAME_MAX_CHARS} characters at most"),
        }
    }
}

/// D19's normalisation: [`clean_name`], then NFC.
pub fn normalize_name(raw: &str) -> String {
    icu_normalizer::ComposingNormalizerBorrowed::new_nfc()
        .normalize(&clean_name(raw))
        .into_owned()
}

/// Check `raw` against the D19 rules for `kind` and return it normalised. `taken` are the folds that
/// count as duplicates (the names of the same kind, without the item's own name for a rename).
/// `builtin` are the built-in tab titles in the user's language (tabs only).
pub fn check_name<'a>(
    raw: &str,
    kind: NameKind,
    taken: impl IntoIterator<Item = &'a str>,
    builtin: &[&str],
) -> std::result::Result<String, NameError> {
    let name = normalize_name(raw);
    if name.is_empty() {
        return Err(NameError::Empty);
    }
    if kind.is_tab() && name.starts_with('.') {
        return Err(NameError::LeadingDot);
    }
    if name.chars().count() > NAME_MAX_CHARS {
        return Err(NameError::TooLong);
    }
    let f = name_fold(&name);
    if kind.is_tab()
        && (RESERVED_FOLDS.contains(&f.as_str()) || builtin.iter().any(|b| name_fold(b) == f))
    {
        return Err(NameError::Builtin);
    }
    if taken.into_iter().any(|t| t == f) {
        return Err(NameError::Duplicate);
    }
    Ok(name)
}

/// One thing a stored rule can name (5.1, D46): a tag id, a status key, a `console_category` id or a
/// custom field key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuleTarget {
    Tag(i64),
    Status(String),
    Category(i64),
    CustomField(String),
}

/// Does this stored rule name `target` anywhere (any depth, a single value or a list)? A rule that
/// does not parse names nothing.
pub fn rule_names(json: &str, target: &RuleTarget) -> bool {
    serde_json::from_str::<Value>(json).is_ok_and(|v| node_names(&v, target))
}

fn node_names(v: &Value, target: &RuleTarget) -> bool {
    let Some(obj) = v.as_object() else {
        return false;
    };
    for group in ["all", "any", "none"] {
        if let Some(Value::Array(kids)) = obj.get(group)
            && kids.iter().any(|k| node_names(k, target))
        {
            return true;
        }
    }
    let field = obj.get("field").and_then(Value::as_str).unwrap_or("");
    let value = obj.get("value");
    let has = |want: &Value| match value {
        Some(Value::Array(items)) => items.contains(want),
        Some(one) => one == want,
        None => false,
    };
    match target {
        RuleTarget::Tag(id) => field == "state.tag" && has(&Value::from(*id)),
        RuleTarget::Category(id) => field == "lutris.category" && has(&Value::from(*id)),
        RuleTarget::Status(key) => field == "state.status" && has(&Value::from(key.as_str())),
        RuleTarget::CustomField(key) => field.strip_prefix("custom.") == Some(key.as_str()),
    }
}

/// The saved filters, smart playlists and badge rules whose rule names one item (4.4: "Every delete
/// window names who uses the item").
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct RuleUsers {
    pub presets: usize,
    pub playlists: usize,
    pub badges: usize,
}

impl RuleUsers {
    pub fn total(&self) -> usize {
        self.presets + self.playlists + self.badges
    }
}

impl StateDb {
    /// Count the stored rules that name `target` ([`RuleUsers`]).
    pub fn rule_users(&self, target: &RuleTarget) -> Result<RuleUsers> {
        let count = |sql: &str| -> Result<usize> {
            let mut st = self.conn.prepare(sql)?;
            let rules = st
                .query_map([], |r| r.get::<_, String>(0))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(rules.iter().filter(|r| rule_names(r, target)).count())
        };
        Ok(RuleUsers {
            presets: count("SELECT rules FROM filter_preset")?,
            playlists: count("SELECT rules FROM playlist")?,
            badges: count("SELECT rule FROM badge_def WHERE rule IS NOT NULL")?,
        })
    }
}

/// What a name step merged: twin tags and statuses removed, stored rules rewritten, and rules that
/// did not parse (left byte-identical).
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NameMerge {
    pub tags: usize,
    pub statuses: usize,
    pub rules: usize,
    pub rules_skipped: usize,
}

impl NameMerge {
    /// The text of the one notice of migration 0005's name step (4.2), shown once after the start
    /// that took it (review 1 of the build, p4-rv1-safety-4).
    pub fn text(&self) -> String {
        let n =
            |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
        let mut t = format!(
            "Tags and statuses with the same name written differently (like Café and CAFÉ) were merged: {} and {}",
            n(self.tags, "tag", "tags"),
            n(self.statuses, "status", "statuses")
        );
        if self.rules > 0 {
            t.push_str(&format!(
                ", {} updated",
                n(self.rules, "saved rule", "saved rules")
            ));
        }
        if self.rules_skipped > 0 {
            t.push_str(&format!(
                ", {} could not be read and left as {}",
                n(self.rules_skipped, "saved rule", "saved rules"),
                if self.rules_skipped == 1 {
                    "it was"
                } else {
                    "they were"
                }
            ));
        }
        t.push_str(". A copy was kept (state.db.bak-v4).");
        t
    }
}

/// Removed id or key to kept id or key, per rule field: `state.tag` (tag ids), `state.status`
/// (status keys) and `lutris.category` (`console_category` ids, for a category merge, D41). `options`
/// holds the respelled options of custom fields (DA-43, DA-46): field key to (option fold to new
/// spelling); a value of `custom.<key>` with that fold takes the new spelling.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct RuleIdMap {
    pub tags: HashMap<i64, i64>,
    pub statuses: HashMap<String, String>,
    pub categories: HashMap<i64, i64>,
    pub options: HashMap<String, HashMap<String, String>>,
}

impl RuleIdMap {
    pub fn is_empty(&self) -> bool {
        self.tags.is_empty()
            && self.statuses.is_empty()
            && self.categories.is_empty()
            && self.options.values().all(HashMap::is_empty)
    }
}

/// The result of [`rewrite_rule`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rewrite {
    /// Nothing in the rule names a removed id or key.
    Unchanged,
    /// The rewritten rule text (keys of a rewritten rule come out in sorted order).
    Changed(String),
    /// The text is not JSON: left as it is.
    Unparsable,
}

/// Rewrite the ids and keys of `map` in one stored rule (5.1: a group holds `all`, `any` or `none`
/// lists, a leaf is `{field, op, value}` with a value or a list of values). A list that ends up
/// with the same value twice keeps the first.
pub fn rewrite_rule(json: &str, map: &RuleIdMap) -> Rewrite {
    let Ok(mut v) = serde_json::from_str::<Value>(json) else {
        return Rewrite::Unparsable;
    };
    if rewrite_node(&mut v, map) {
        Rewrite::Changed(v.to_string())
    } else {
        Rewrite::Unchanged
    }
}

fn rewrite_node(v: &mut Value, map: &RuleIdMap) -> bool {
    let Some(obj) = v.as_object_mut() else {
        return false;
    };
    let mut changed = false;
    for group in ["all", "any", "none"] {
        if let Some(Value::Array(kids)) = obj.get_mut(group) {
            for k in kids {
                changed |= rewrite_node(k, map);
            }
        }
    }
    let field = obj.get("field").and_then(Value::as_str).map(str::to_owned);
    let Some(value) = obj.get_mut("value") else {
        return changed;
    };
    let id_map = |m: &HashMap<i64, i64>, x: &Value| {
        x.as_i64().and_then(|n| m.get(&n)).map(|k| Value::from(*k))
    };
    changed |= match field.as_deref() {
        Some("state.tag") => map_values(value, |x| id_map(&map.tags, x)),
        Some("lutris.category") => map_values(value, |x| id_map(&map.categories, x)),
        Some("state.status") => map_values(value, |x| {
            x.as_str()
                .and_then(|s| map.statuses.get(s))
                .map(|k| Value::from(k.as_str()))
        }),
        Some(f) => match f.strip_prefix("custom.").and_then(|k| map.options.get(k)) {
            Some(spelling) => map_values(value, |x| {
                let s = x.as_str()?;
                spelling
                    .get(&name_fold(s))
                    .filter(|o| o.as_str() != s)
                    .map(|o| Value::from(o.as_str()))
            }),
            None => false,
        },
        None => false,
    };
    changed
}

/// Replace a value, or each value of a list, that `f` maps.
fn map_values(value: &mut Value, f: impl Fn(&Value) -> Option<Value>) -> bool {
    match value {
        Value::Array(items) => {
            let mut changed = false;
            for it in items.iter_mut() {
                if let Some(n) = f(it) {
                    *it = n;
                    changed = true;
                }
            }
            if changed {
                let mut seen: Vec<Value> = Vec::with_capacity(items.len());
                items.retain(|x| {
                    let new = !seen.contains(x);
                    if new {
                        seen.push(x.clone());
                    }
                    new
                });
            }
            changed
        }
        one => match f(one) {
            Some(n) => {
                *one = n;
                true
            }
            None => false,
        },
    }
}

/// Rewrite every stored rule (`filter_preset.rules`, `playlist.rules`, `badge_def.rule`) by `map`.
/// Returns (rules rewritten, rules that did not parse and were left byte-identical).
pub fn rewrite_stored_rules(conn: &Connection, map: &RuleIdMap) -> Result<(usize, usize)> {
    if map.is_empty() {
        return Ok((0, 0));
    }
    let (mut done, mut skipped) = (0, 0);
    let mut apply = |rows: Vec<(i64, String)>, update: &str| -> Result<()> {
        for (id, text) in rows {
            match rewrite_rule(&text, map) {
                Rewrite::Unchanged => {}
                Rewrite::Unparsable => skipped += 1,
                Rewrite::Changed(new) => {
                    conn.execute(update, params![id, new])?;
                    done += 1;
                }
            }
        }
        Ok(())
    };
    let read = |sql: &str| -> Result<Vec<(i64, String)>> {
        let mut st = conn.prepare(sql)?;
        Ok(st
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?)
    };
    apply(
        read("SELECT id, rules FROM filter_preset ORDER BY id")?,
        "UPDATE filter_preset SET rules=?2 WHERE id=?1",
    )?;
    apply(
        read("SELECT id, rules FROM playlist ORDER BY id")?,
        "UPDATE playlist SET rules=?2 WHERE id=?1",
    )?;
    apply(
        read("SELECT id, rule FROM badge_def WHERE rule IS NOT NULL ORDER BY id")?,
        "UPDATE badge_def SET rule=?2 WHERE id=?1",
    )?;
    Ok((done, skipped))
}

/// `(id, fold)` per row, the folds grouped: fold to the ids that share it, lowest first.
/// `base` when it is free, else the first free one of `base-2`, `base-3`, ... A twin's suffixed fold
/// (`cafe#12`, `cafe (7)`) can be the fold of a real name (a category named `cafe#12`), and
/// `name_fold` is UNIQUE.
pub(crate) fn free_fold(base: String, taken: impl Fn(&str) -> bool) -> String {
    if !taken(&base) {
        return base;
    }
    (2u64..)
        .map(|n| format!("{base}-{n}"))
        .find(|c| !taken(c))
        .expect("an unused number")
}

/// The suffixed fold a category twin starts from (4.5, DA-6): `<fold>#<lutris id>` for a row linked
/// to Lutris, `<fold> (<registry id>)` for a console-only one; [`free_fold`] then makes it unique.
pub(crate) fn twin_base(fold: &str, lutris_id: Option<i64>, id: i64) -> String {
    match lutris_id {
        Some(lid) => format!("{fold}#{lid}"),
        None => format!("{fold} ({id})"),
    }
}

fn twins(rows: &[(i64, String)]) -> Vec<Vec<i64>> {
    let mut by_fold: BTreeMap<&str, Vec<i64>> = BTreeMap::new();
    for (id, f) in rows {
        by_fold.entry(f.as_str()).or_default().push(*id);
    }
    by_fold
        .into_values()
        .filter(|ids| ids.len() > 1)
        .map(|mut ids| {
            ids.sort_unstable();
            ids
        })
        .collect()
}

/// Fill `tag.name_fold` from `tag.name`; returns `(id, fold)` per tag.
fn fill_tag_folds(conn: &Connection) -> Result<Vec<(i64, String)>> {
    let rows: Vec<(i64, String)> = {
        let mut st = conn.prepare("SELECT id, name FROM tag ORDER BY id")?;
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?
    };
    let mut out = Vec::with_capacity(rows.len());
    for (id, name) in rows {
        let f = name_fold(&name);
        conn.execute("UPDATE tag SET name_fold=?2 WHERE id=?1", params![id, f])?;
        out.push((id, f));
    }
    Ok(out)
}

/// `(id, fold)` per row, and status id to status key.
type StatusFolds = (Vec<(i64, String)>, HashMap<i64, String>);

/// Fill `completion_status.name_fold` from the label; returns `(id, fold)` and id to key.
fn fill_status_folds(conn: &Connection) -> Result<StatusFolds> {
    let rows: Vec<(i64, String, String)> = {
        let mut st = conn.prepare("SELECT id, key, label FROM completion_status ORDER BY id")?;
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?
    };
    let mut out = Vec::with_capacity(rows.len());
    let mut keys = HashMap::new();
    for (id, key, label) in rows {
        let f = name_fold(&label);
        conn.execute(
            "UPDATE completion_status SET name_fold=?2 WHERE id=?1",
            params![id, f],
        )?;
        out.push((id, f));
        keys.insert(id, key);
    }
    Ok((out, keys))
}

/// Merge tag twins into the lowest id: links move (a game linked to both keeps one link), the
/// others go. Returns removed id to kept id.
fn merge_tag_twins(conn: &Connection, rows: &[(i64, String)]) -> Result<HashMap<i64, i64>> {
    let mut map = HashMap::new();
    for ids in twins(rows) {
        let kept = ids[0];
        for &gone in &ids[1..] {
            conn.execute(
                "INSERT OR IGNORE INTO game_tag (game_key, tag_id)
                 SELECT game_key, ?1 FROM game_tag WHERE tag_id=?2",
                params![kept, gone],
            )?;
            conn.execute("DELETE FROM game_tag WHERE tag_id=?1", [gone])?;
            conn.execute("DELETE FROM tag WHERE id=?1", [gone])?;
            map.insert(gone, kept);
        }
    }
    Ok(map)
}

/// Merge status twins into the lowest id (a seeded status is always the lowest): games move to
/// it, the others go. Returns removed key to kept key.
fn merge_status_twins(
    conn: &Connection,
    rows: &[(i64, String)],
    keys: &HashMap<i64, String>,
) -> Result<HashMap<String, String>> {
    let mut map = HashMap::new();
    for ids in twins(rows) {
        let kept = ids[0];
        for &gone in &ids[1..] {
            conn.execute(
                "UPDATE game_state SET completion_id=?1 WHERE completion_id=?2",
                params![kept, gone],
            )?;
            conn.execute("DELETE FROM completion_status WHERE id=?1", [gone])?;
            if let (Some(g), Some(k)) = (keys.get(&gone), keys.get(&kept)) {
                map.insert(g.clone(), k.clone());
            }
        }
    }
    Ok(map)
}

pub(crate) fn kv_put(conn: &Connection, key: &str, value: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO kv (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value=?2",
        params![key, value],
    )?;
    Ok(())
}

/// Migration 0005's Rust step, run by the migration runner inside the migration's transaction
/// right after `docs/state-db/0005_phase4.sql` (the file's closing comment, steps a to d):
///
/// a. fill `tag.name_fold` and `completion_status.name_fold` with [`name_fold`];
/// b. merge twins, lowest id kept (example: tags `Café` id 3, `CAFÉ` id 9 and an NFD `Café` id 12
///    are one fold, so 9 and 12 merge into 3 and their links move; `cafe` folds to another text
///    and stays a tag of its own), and rewrite every stored rule from a removed tag id or status
///    key to the kept one; the counts go to kv [`MERGED_KEY`] when anything was merged;
/// c. create the unique indexes `tag_name_fold` and `completion_status_name_fold`;
/// d. store kv [`FOLD_VERSION_KEY`].
pub fn migrate_0005_names(tx: &Transaction<'_>) -> Result<()> {
    let conn: &Connection = tx;
    let tags = fill_tag_folds(conn)?;
    let (statuses, status_keys) = fill_status_folds(conn)?;
    let map = RuleIdMap {
        tags: merge_tag_twins(conn, &tags)?,
        statuses: merge_status_twins(conn, &statuses, &status_keys)?,
        categories: HashMap::new(),
        options: HashMap::new(),
    };
    let (rules, rules_skipped) = rewrite_stored_rules(conn, &map)?;
    crate::db::fail_point("0005-names")?;
    conn.execute_batch(
        "CREATE UNIQUE INDEX tag_name_fold ON tag (name_fold);
         CREATE UNIQUE INDEX completion_status_name_fold ON completion_status (name_fold);",
    )?;
    kv_put(conn, FOLD_VERSION_KEY, FOLD_VERSION)?;
    let merged = NameMerge {
        tags: map.tags.len(),
        statuses: map.statuses.len(),
        rules,
        rules_skipped,
    };
    if merged != NameMerge::default() {
        kv_put(conn, MERGED_KEY, &serde_json::to_string(&merged)?)?;
    }
    if rules_skipped > 0 {
        tracing::warn!(
            rules_skipped,
            "stored rules that are not JSON were left as they are"
        );
    }
    Ok(())
}

impl StateDb {
    /// What migration 0005's name step merged, once: the kv row is removed (the console shows
    /// one toast). `None` when nothing was merged or it was already taken.
    pub fn take_name_merge(&self) -> Result<Option<NameMerge>> {
        self.writable()?;
        let v: Option<String> = self
            .conn
            .query_row("SELECT value FROM kv WHERE key=?1", [MERGED_KEY], |r| {
                r.get(0)
            })
            .optional()?;
        let Some(v) = v else { return Ok(None) };
        self.conn
            .execute("DELETE FROM kv WHERE key=?1", [MERGED_KEY])?;
        Ok(serde_json::from_str(&v).ok())
    }
}

/// kv key: the notice of the last fold re-run ([`FoldNotice`] as JSON), kept until the console
/// shows it ([`StateDb::take_fold_notice`]).
pub const FOLD_NOTICE_KEY: &str = "fold.rerun.notice";

/// What a fold re-run (spec 4.2) tells the user: one toast or notice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum FoldNotice {
    /// Names were compared with the new fold: tag and status twins merged (rules rewritten),
    /// category twins kept and marked `twin-name`. Written only when something changed.
    Compared {
        from: String,
        to: String,
        tags: usize,
        statuses: usize,
        categories: usize,
        rules: usize,
        rules_skipped: usize,
        /// The copy taken first (`state.db.bak-fold-<old>-<new>`).
        backup: String,
    },
    /// The re-run failed and was rolled back: the old folds and `fold.version` stay, the start
    /// goes on, and the next start tries again.
    Failed {
        from: String,
        to: String,
        error: String,
    },
}

impl FoldNotice {
    /// The text of the toast or notice.
    pub fn text(&self) -> String {
        match self {
            FoldNotice::Compared { tags, statuses, .. } => format!(
                "Names were compared again: {tags} tags and {statuses} statuses merged, a copy was kept."
            ),
            FoldNotice::Failed { .. } => {
                "Names could not be compared again; nothing was changed. It is tried again at the next start."
                    .to_owned()
            }
        }
    }
}

/// `console_category` rows: `(id, fold, lutris_id)`, the fold filled from `name`.
fn fill_category_folds(conn: &Connection) -> Result<Vec<(i64, String, Option<i64>)>> {
    let rows: Vec<(i64, String, Option<i64>)> = {
        let mut st =
            conn.prepare("SELECT id, name, lutris_id FROM console_category ORDER BY id")?;
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?
    };
    let mut out = Vec::with_capacity(rows.len());
    for (id, name, lutris_id) in rows {
        let f = name_fold(&name);
        conn.execute(
            "UPDATE console_category SET name_fold=?2 WHERE id=?1",
            params![id, f],
        )?;
        out.push((id, f, lutris_id));
    }
    Ok(out)
}

/// Category twins are never merged (4.5): every row of a fold group after the lowest id keeps its
/// name, gets a unique fold (a Lutris category: `<fold>#<lutris id>`, as reconcile does; a
/// console-only one: `<fold> (<registry id>)`; `-2`, `-3` added when a real name already folds to
/// that, [`free_fold`]) and, when it has no other mark, `attention = 'twin-name'`. A row gone in
/// Lutris, deleted in its Undo window or maybe renamed keeps its mark (verification 2, DA-40): a gone
/// row gets no tab back and keeps its clock, a deleted one is still purged. Returns how many.
fn mark_category_twins(conn: &Connection, rows: &[(i64, String, Option<i64>)]) -> Result<usize> {
    let folds: Vec<(i64, String)> = rows.iter().map(|(id, f, _)| (*id, f.clone())).collect();
    let by_id: HashMap<i64, (&str, Option<i64>)> = rows
        .iter()
        .map(|(id, f, l)| (*id, (f.as_str(), *l)))
        .collect();
    // every fold in use: the plain ones, then each suffixed one as it is given out
    let mut taken: HashSet<String> = rows.iter().map(|(_, f, _)| f.clone()).collect();
    let mut n = 0;
    for ids in twins(&folds) {
        for &id in &ids[1..] {
            let (f, lutris_id) = by_id[&id];
            let fold = free_fold(twin_base(f, lutris_id, id), |c| taken.contains(c));
            taken.insert(fold.clone());
            conn.execute(
                "UPDATE console_category SET name_fold = ?2,
                     attention = CASE WHEN attention = '' THEN 'twin-name' ELSE attention END
                 WHERE id=?1",
                params![id, fold],
            )?;
            n += 1;
        }
    }
    Ok(n)
}

impl StateDb {
    /// The fold re-run of spec 4.2, at open, by the owner of the schema: when kv
    /// [`FOLD_VERSION_KEY`] is not this build's [`FOLD_VERSION`], every `name_fold` is computed
    /// again. Never stops the open: a failure is rolled back, logged and kept as a
    /// [`FoldNotice::Failed`], and the next open tries again.
    pub(crate) fn rerun_fold_if_needed(&self) {
        if self.is_read_only() {
            return;
        }
        let Some(path) = self.path().map(std::path::Path::to_path_buf) else {
            return;
        };
        let stored = match self.kv_get(FOLD_VERSION_KEY) {
            Ok(v) => v.unwrap_or_default(),
            Err(e) => {
                tracing::warn!("fold.version could not be read: {e}");
                return;
            }
        };
        if stored == FOLD_VERSION {
            return;
        }
        match self.fold_rerun(&path, &stored) {
            Ok(notice) => {
                tracing::info!(from = %stored, to = FOLD_VERSION, ?notice, "names compared with the new fold")
            }
            Err(e) => {
                tracing::warn!(from = %stored, to = FOLD_VERSION, "the fold re-run failed and was rolled back: {e}");
                let notice = FoldNotice::Failed {
                    from: stored,
                    to: FOLD_VERSION.to_owned(),
                    error: e.to_string(),
                };
                let kept = serde_json::to_string(&notice)
                    .map_err(crate::Error::from)
                    .and_then(|j| kv_put(&self.conn, FOLD_NOTICE_KEY, &j));
                if let Err(e) = kept {
                    tracing::warn!("the fold re-run notice could not be kept: {e}");
                }
            }
        }
    }

    /// Steps (1) to (6) of the fold re-run in one transaction, after the copy
    /// `state.db.bak-fold-<old>-<new>` (made outside it, never skipped).
    fn fold_rerun(&self, path: &std::path::Path, old: &str) -> Result<Option<FoldNotice>> {
        let from = if old.is_empty() { "none" } else { old };
        let backup = crate::db::fold_backup_name(path, from, FOLD_VERSION);
        crate::db::copy_database(&self.conn, &backup)?;
        crate::db::prune_backups(path);
        let tx = self.conn.unchecked_transaction()?;
        // (1) the unique indexes go first: recomputing under them could hit a constraint
        tx.execute_batch(
            "DROP INDEX IF EXISTS tag_name_fold;
             DROP INDEX IF EXISTS completion_status_name_fold;
             DROP INDEX IF EXISTS console_category_fold;",
        )?;
        // (2) every name_fold
        let tags = fill_tag_folds(&tx)?;
        let (statuses, status_keys) = fill_status_folds(&tx)?;
        let categories = fill_category_folds(&tx)?;
        // (3) twins: tags and statuses merge (rules rewritten), categories are marked
        let map = RuleIdMap {
            tags: merge_tag_twins(&tx, &tags)?,
            statuses: merge_status_twins(&tx, &statuses, &status_keys)?,
            categories: HashMap::new(),
            options: HashMap::new(),
        };
        let (rules, rules_skipped) = rewrite_stored_rules(&tx, &map)?;
        let renamed = mark_category_twins(&tx, &categories)?;
        crate::db::fail_point("fold-rerun-step4")?;
        // (4) the indexes again
        tx.execute_batch(
            "CREATE UNIQUE INDEX IF NOT EXISTS tag_name_fold ON tag (name_fold);
             CREATE UNIQUE INDEX IF NOT EXISTS completion_status_name_fold ON completion_status (name_fold);
             CREATE UNIQUE INDEX IF NOT EXISTS console_category_fold ON console_category (name_fold);",
        )?;
        // (5) the new version
        kv_put(&tx, FOLD_VERSION_KEY, FOLD_VERSION)?;
        // (6) nothing points nowhere
        let bad = crate::db::foreign_key_problems(&tx)?;
        if !bad.is_empty() {
            return Err(crate::Error::Invalid(format!(
                "foreign_key_check: {}",
                bad.join("; ")
            )));
        }
        let notice = (!map.is_empty() || renamed > 0).then(|| FoldNotice::Compared {
            from: from.to_owned(),
            to: FOLD_VERSION.to_owned(),
            tags: map.tags.len(),
            statuses: map.statuses.len(),
            categories: renamed,
            rules,
            rules_skipped,
            backup: backup.display().to_string(),
        });
        if let Some(n) = &notice {
            kv_put(&tx, FOLD_NOTICE_KEY, &serde_json::to_string(n)?)?;
        }
        tx.commit()?;
        Ok(notice)
    }

    /// The notice of the last fold re-run, once: the kv row is removed. `None` when there is none.
    pub fn take_fold_notice(&self) -> Result<Option<FoldNotice>> {
        self.writable()?;
        let v: Option<String> = self
            .conn
            .query_row(
                "SELECT value FROM kv WHERE key=?1",
                [FOLD_NOTICE_KEY],
                |r| r.get(0),
            )
            .optional()?;
        let Some(v) = v else { return Ok(None) };
        self.conn
            .execute("DELETE FROM kv WHERE key=?1", [FOLD_NOTICE_KEY])?;
        Ok(serde_json::from_str(&v).ok())
    }
}

#[cfg(test)]
mod tests;
