//! The organizing stores of phase 4 (spec 4.1, 5.8, 6.7 to 6.12): tags, completion statuses, custom
//! fields and their values, filter presets, smart playlists and badges.
//!
//! Every name goes through D19 ([`crate::names::check_name`]): trimmed, one space between words, NFC,
//! 1 to 60 characters, and unique by fold within its kind (`Café`, `CAFÉ` and an NFD `Café` are one
//! name, `cafe` is another). A refusal is [`Error::Name`], whose text is the line of spec 6.3.
//!
//! Every write is one `BEGIN IMMEDIATE` transaction on the caller's connection (the one writer
//! connection of D71). A delete returns an Undo value that puts back the item and the rows that went
//! with it (D35, D78): a tag always under its id (`AUTOINCREMENT`), a status, field, preset or playlist
//! under its id when that is still free, else under a new one that the Undo returns (DA-19, DA-45). The
//! Undo is refused when its name (or a status or field key) was taken meanwhile.

use crate::names::{NameError, NameKind, check_name, clean_name, name_fold};
use crate::{Error, Result, StateDb};
use lco_base::{CustomFieldDef, CustomKind};
use rusqlite::{OptionalExtension, Transaction, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// The most bytes a stored rule may have (5.6: "Rule JSON size 32 KiB, at load and at save").
pub const RULE_MAX_BYTES: usize = 32 * 1024;
/// The largest `limit_n` of a smart playlist (5.6, 6.10).
pub const PLAYLIST_LIMIT_MAX: i64 = 5000;
/// The most options an enum or multi_enum field may have (6.12).
pub const FIELD_OPTIONS_MAX: usize = 50;
/// The most characters of a custom text value.
pub const CUSTOM_TEXT_MAX_CHARS: usize = 1000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tag {
    pub id: i64,
    pub name: String,
    pub color_token: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Status {
    pub id: i64,
    /// Stable; rules store it (D46). Never changes after creation.
    pub key: String,
    pub label: String,
    pub color_token: String,
    pub sort: i64,
    pub is_completed: bool,
    /// One of the seven of 0002: it can be renamed, not deleted (6.9).
    pub builtin: bool,
}

/// A custom field value. `Text` serves `text`, `date` (`YYYY`, `YYYY-MM` or `YYYY-MM-DD`) and `enum`
/// (one option); `Num` serves `number`, `rating` (0 to 10) and `duration` (seconds, 0 or more).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum CustomValue {
    Text(String),
    Num(f64),
    Bool(bool),
    Multi(Vec<String>),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Preset {
    pub id: i64,
    pub name: String,
    pub rules: String,
    pub group_by: Option<String>,
    pub sort: String,
    /// Unused in phase 4 (D13, 1.3).
    pub quick: bool,
    pub position: i64,
    pub created_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Playlist {
    pub id: i64,
    pub name: String,
    /// `smart` (the app makes only these, D37) or `manual` (listed read-only).
    pub kind: String,
    pub rules: String,
    pub sort: String,
    /// `None`: no limit (the 5000 rows of 5.6 still apply).
    pub limit_n: Option<i64>,
    pub hide_from_main: bool,
    /// On the tab strip (`collection.pin`, D80).
    pub pinned: bool,
    pub builtin: bool,
    pub position: i64,
    pub created_at: Option<i64>,
}

/// One `badge_def` row (0002 and 0005, 5.8).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BadgeDef {
    pub id: i64,
    pub key: String,
    pub label: String,
    pub icon: String,
    /// The JSON rule; `None` for a badge a named source sets (the seven core badges).
    pub rule: Option<String>,
    /// `core`, `user` or an extension id.
    pub source: String,
    pub builtin: bool,
    pub kind: String,
    pub tone: String,
    pub importance: i64,
    /// `tile`, `page` or `both`.
    pub scope: String,
    pub enabled: bool,
    pub description: String,
}

/// What [`StateDb::delete_tag`] removed; [`StateDb::undo_delete_tag`] puts it back.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TagUndo {
    pub tag: Tag,
    /// The games that had the tag.
    pub games: Vec<String>,
}

/// What [`StateDb::delete_status`] removed; [`StateDb::undo_delete_status`] puts it back.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StatusUndo {
    pub status: Status,
    /// The games that had the status (they have no status after the delete, 6.9).
    pub games: Vec<String>,
}

/// What [`StateDb::delete_custom_field`] removed; [`StateDb::undo_delete_custom_field`] puts it back.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldUndo {
    pub def: CustomFieldDef,
    /// `(game_key, v_text, v_num)` of `custom_field_val`.
    pub values: Vec<(String, Option<String>, Option<f64>)>,
    /// `(game_key, value)` of `custom_field_multi`.
    pub multi: Vec<(String, String)>,
}

/// What [`StateDb::set_custom_field_options`] changed; [`StateDb::undo_custom_field_options`] restores
/// the old options and the values the removal cleared (one Undo for both, 6.12).
#[derive(Debug, Clone, PartialEq)]
pub struct OptionsUndo {
    pub field_id: i64,
    pub old_options: Vec<String>,
    /// `(game_key, v_text)` of an enum field whose value was a removed option.
    pub values: Vec<(String, String)>,
    /// `(game_key, value)` of a multi_enum field.
    pub multi: Vec<(String, String)>,
    /// How many stored rules (saved filters, smart playlists, badge rules) took the new spelling of a
    /// respelled option (DA-46).
    pub rules: usize,
}

/// A deleted preset, for the Undo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PresetUndo {
    pub preset: Preset,
}

/// A deleted playlist (and its `playlist_item` rows, manual playlists only), for the Undo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlaylistUndo {
    pub playlist: Playlist,
    pub items: Vec<(String, i64)>,
}

/// Why a list of enum options is refused (6.12, live in `TextEntry.error`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OptionsError {
    /// No option left after trimming.
    None,
    /// Two options fold equal; the second one as typed.
    Twins(String),
    /// More than [`FIELD_OPTIONS_MAX`].
    TooMany,
    /// One option breaks D19 (empty lines are skipped, so this is a too long line).
    Name(NameError),
}

impl OptionsError {
    pub fn text(&self) -> String {
        match self {
            OptionsError::None => "Add at least one option".into(),
            OptionsError::Twins(o) => format!("Two options are the same: {o}"),
            OptionsError::TooMany => format!("{FIELD_OPTIONS_MAX} options at most"),
            OptionsError::Name(e) => e.text(NameKind::FieldOption),
        }
    }
}

impl std::fmt::Display for OptionsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text())
    }
}

/// Check the options of an enum or multi_enum field (6.12 step 3): each line normalised by D19, empty
/// lines skipped, at least one, at most [`FIELD_OPTIONS_MAX`], none two that fold equal; the order
/// typed is kept.
pub fn check_field_options(lines: &[String]) -> std::result::Result<Vec<String>, OptionsError> {
    let mut out: Vec<String> = Vec::new();
    let mut folds: Vec<String> = Vec::new();
    for raw in lines {
        if clean_name(raw).is_empty() {
            continue;
        }
        let o = check_name(raw, NameKind::FieldOption, std::iter::empty(), &[])
            .map_err(OptionsError::Name)?;
        let f = name_fold(&o);
        if folds.contains(&f) {
            return Err(OptionsError::Twins(o));
        }
        folds.push(f);
        out.push(o);
    }
    if out.is_empty() {
        return Err(OptionsError::None);
    }
    if out.len() > FIELD_OPTIONS_MAX {
        return Err(OptionsError::TooMany);
    }
    Ok(out)
}

/// The options of `old` that `new` removes (6.12): compared by fold (D19), so a respelling (`rpg` to
/// `RPG`) is no removal. In the order of `old`. The window "<option> is used" of 6.12 asks for these
/// only ([`StateDb::custom_option_users`]); [`StateDb::set_custom_field_options`] clears their values
/// and rewrites the values of a respelled option to its new spelling (DA-43).
pub fn removed_options(old: &[String], new: &[String]) -> Vec<String> {
    let kept: Vec<String> = new.iter().map(|o| name_fold(o)).collect();
    old.iter()
        .filter(|o| !kept.contains(&name_fold(o)))
        .cloned()
        .collect()
}

/// Rewrite the stored rules (saved filters, smart playlists, badge rules) that name a respelled option
/// of the field `key`: an option of `to` whose fold is in `from` with another spelling. A value of
/// `custom.<key>` with that fold takes the spelling of `to`, as the values do (lco-rules compares enum
/// values exactly; DA-46). Options only in one list are left alone. Returns the rules rewritten.
fn respell_rules(tx: &Transaction<'_>, key: &str, from: &[String], to: &[String]) -> Result<usize> {
    let before: HashMap<String, &String> = from.iter().map(|o| (name_fold(o), o)).collect();
    let spelling: HashMap<String, String> = to
        .iter()
        .filter_map(|o| {
            let f = name_fold(o);
            before
                .get(&f)
                .filter(|b| b.as_str() != o.as_str())
                .map(|_| (f, o.clone()))
        })
        .collect();
    let map = crate::names::RuleIdMap {
        options: HashMap::from([(key.to_owned(), spelling)]),
        ..Default::default()
    };
    Ok(crate::names::rewrite_stored_rules(tx, &map)?.0)
}

/// Every value of an enum or multi_enum field whose option is among `options` by fold but spelled
/// another way is rewritten to the option's spelling (`set_custom` stores the option's spelling).
fn respell_values(tx: &Transaction<'_>, field_id: i64, options: &[String]) -> Result<()> {
    let spelling: HashMap<String, &String> = options.iter().map(|o| (name_fold(o), o)).collect();
    let to_new = |v: &str| -> Option<&String> {
        spelling
            .get(&name_fold(v))
            .copied()
            .filter(|o| o.as_str() != v)
    };
    let vals: Vec<(String, String)> = {
        let mut st = tx.prepare(
            "SELECT game_key, v_text FROM custom_field_val WHERE field_id=?1 AND v_text IS NOT NULL",
        )?;
        st.query_map([field_id], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?
    };
    for (g, v) in vals {
        if let Some(o) = to_new(&v) {
            tx.execute(
                "UPDATE custom_field_val SET v_text=?3 WHERE game_key=?1 AND field_id=?2",
                params![g, field_id, o],
            )?;
        }
    }
    let multi: Vec<(String, String)> = {
        let mut st =
            tx.prepare("SELECT game_key, value FROM custom_field_multi WHERE field_id=?1")?;
        st.query_map([field_id], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?
    };
    for (g, v) in multi {
        if let Some(o) = to_new(&v) {
            // one row per option and game: a row already in the new spelling wins
            tx.execute(
                "UPDATE OR REPLACE custom_field_multi SET value=?4
                 WHERE game_key=?1 AND field_id=?2 AND value=?3",
                params![g, field_id, v, o],
            )?;
        }
    }
    Ok(())
}

/// The slug of a label (a custom field key, a new status key): the fold, letters and digits kept, every
/// other run made one `-`. `fallback` when nothing is left.
pub fn slug(label: &str, fallback: &str) -> String {
    let mut out = String::new();
    for c in name_fold(label).chars() {
        if c.is_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let s = out.trim_matches('-');
    if s.is_empty() {
        fallback.to_owned()
    } else {
        s.to_owned()
    }
}

/// Is `s` a date a custom `date` field may hold (`YYYY`, `YYYY-MM` or `YYYY-MM-DD`, a real day)?
pub fn is_partial_date(s: &str) -> bool {
    let parts: Vec<&str> = s.split('-').collect();
    let num = |p: &str, len: usize| {
        (p.len() == len && p.bytes().all(|b| b.is_ascii_digit())).then(|| p.parse::<u32>().ok())?
    };
    let Some(y) = parts.first().and_then(|p| num(p, 4)) else {
        return false;
    };
    match parts.len() {
        1 => true,
        2 => num(parts[1], 2).is_some_and(|m| (1..=12).contains(&m)),
        3 => {
            let (Some(m), Some(d)) = (num(parts[1], 2), num(parts[2], 2)) else {
                return false;
            };
            let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
            let days = match m {
                1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
                4 | 6 | 9 | 11 => 30,
                2 if leap => 29,
                2 => 28,
                _ => return false,
            };
            (1..=days).contains(&d)
        }
        _ => false,
    }
}

fn kind_of(ty: &str) -> Option<CustomKind> {
    Some(match ty {
        "text" => CustomKind::Text,
        "number" => CustomKind::Number,
        "bool" => CustomKind::Bool,
        "date" => CustomKind::Date,
        "enum" => CustomKind::Enum,
        "multi_enum" => CustomKind::MultiEnum,
        "rating" => CustomKind::Rating,
        "duration" => CustomKind::Duration,
        _ => return None,
    })
}

/// The `custom_field_def.type` text of a kind (the CHECK list of 0002).
pub fn kind_text(k: CustomKind) -> &'static str {
    match k {
        CustomKind::Text => "text",
        CustomKind::Number => "number",
        CustomKind::Bool => "bool",
        CustomKind::Date => "date",
        CustomKind::Enum => "enum",
        CustomKind::MultiEnum => "multi_enum",
        CustomKind::Rating => "rating",
        CustomKind::Duration => "duration",
    }
}

fn has_options(k: CustomKind) -> bool {
    matches!(k, CustomKind::Enum | CustomKind::MultiEnum)
}

/// A stored rule: JSON, at most [`RULE_MAX_BYTES`]. Its shape and caps are the validator's (lco-rules).
fn check_rule(s: &str, what: &str) -> Result<()> {
    if s.len() > RULE_MAX_BYTES {
        return Err(Error::Limit(format!(
            "{what} is larger than {RULE_MAX_BYTES} bytes"
        )));
    }
    serde_json::from_str::<serde_json::Value>(s)
        .map_err(|e| Error::Invalid(format!("{what} is not JSON: {e}")))?;
    Ok(())
}

fn name_err(kind: NameKind) -> impl Fn(NameError) -> Error {
    move |error| Error::Name { kind, error }
}

fn find_tag(conn: &rusqlite::Connection, id: i64) -> Result<Tag> {
    conn.query_row(
        "SELECT id, name, color_token FROM tag WHERE id=?1",
        [id],
        |r| {
            Ok(Tag {
                id: r.get(0)?,
                name: r.get(1)?,
                color_token: r.get(2)?,
            })
        },
    )
    .optional()?
    .ok_or_else(|| Error::Invalid(format!("no tag {id}")))
}

macro_rules! status_cols {
    () => {
        "id, key, label, color_token, sort, is_completed, builtin"
    };
}

fn status_row(r: &rusqlite::Row) -> rusqlite::Result<Status> {
    Ok(Status {
        id: r.get(0)?,
        key: r.get(1)?,
        label: r.get(2)?,
        color_token: r.get(3)?,
        sort: r.get(4)?,
        is_completed: r.get::<_, i64>(5)? != 0,
        builtin: r.get::<_, i64>(6)? != 0,
    })
}

macro_rules! preset_cols {
    () => {
        "id, name, rules, group_by, sort, quick, position, created_at"
    };
}

fn preset_row(r: &rusqlite::Row) -> rusqlite::Result<Preset> {
    Ok(Preset {
        id: r.get(0)?,
        name: r.get(1)?,
        rules: r.get(2)?,
        group_by: r.get(3)?,
        sort: r.get(4)?,
        quick: r.get::<_, i64>(5)? != 0,
        position: r.get(6)?,
        created_at: r.get(7)?,
    })
}

macro_rules! playlist_cols {
    () => {
        "id, name, kind, rules, sort, limit_n, hide_from_main, pinned, builtin, position, created_at"
    };
}

fn playlist_row(r: &rusqlite::Row) -> rusqlite::Result<Playlist> {
    Ok(Playlist {
        id: r.get(0)?,
        name: r.get(1)?,
        kind: r.get(2)?,
        rules: r.get(3)?,
        sort: r.get(4)?,
        limit_n: r.get(5)?,
        hide_from_main: r.get::<_, i64>(6)? != 0,
        pinned: r.get::<_, i64>(7)? != 0,
        builtin: r.get::<_, i64>(8)? != 0,
        position: r.get(9)?,
        created_at: r.get(10)?,
    })
}

fn def_row(
    r: &rusqlite::Row,
) -> rusqlite::Result<(i64, String, String, String, String, bool, i64)> {
    Ok((
        r.get(0)?,
        r.get(1)?,
        r.get(2)?,
        r.get(3)?,
        r.get(4)?,
        r.get::<_, i64>(5)? != 0,
        r.get(6)?,
    ))
}

fn to_def(
    (id, key, label, ty, options, show, sort): (i64, String, String, String, String, bool, i64),
) -> Result<CustomFieldDef> {
    let kind = kind_of(&ty).ok_or_else(|| Error::Invalid(format!("custom field type {ty}")))?;
    Ok(CustomFieldDef {
        id,
        key,
        label,
        kind,
        options: serde_json::from_str(&options).unwrap_or_default(),
        show_in_filters: show,
        sort,
    })
}

macro_rules! def_cols {
    () => {
        "id, key, label, type, options, show_in_filters, sort"
    };
}

/// The limit of a playlist as stored: 0 and `None` are no limit.
fn check_limit(limit_n: Option<i64>) -> Result<Option<i64>> {
    match limit_n {
        None | Some(0) => Ok(None),
        Some(n) if (1..=PLAYLIST_LIMIT_MAX).contains(&n) => Ok(Some(n)),
        Some(_) => Err(Error::Limit(format!(
            "a playlist limit is 0 to {PLAYLIST_LIMIT_MAX}"
        ))),
    }
}

impl StateDb {
    /// One write transaction (`BEGIN IMMEDIATE`), after the read-only check.
    pub(crate) fn write_tx(&self) -> Result<Transaction<'_>> {
        self.writable()?;
        Ok(Transaction::new_unchecked(
            &self.conn,
            TransactionBehavior::Immediate,
        )?)
    }

    fn folds(&self, sql: &str, except: Option<i64>) -> Result<Vec<String>> {
        let mut st = self.conn.prepare(sql)?;
        let rows = st
            .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows
            .into_iter()
            .filter(|(id, _)| Some(*id) != except)
            .map(|(_, n)| name_fold(&n))
            .collect())
    }

    // ---- tags -----------------------------------------------------------------------------
    /// The D19 check of a tag name (live text of the entry); `except` is the tag being renamed.
    pub fn check_tag_name(&self, raw: &str, except: Option<i64>) -> Result<String> {
        let taken = self.folds("SELECT id, name FROM tag", except)?;
        check_name(raw, NameKind::Tag, taken.iter().map(String::as_str), &[])
            .map_err(name_err(NameKind::Tag))
    }

    /// Create a tag; returns the existing id when a tag with the same fold exists (`Café`, `CAFÉ` and an
    /// NFD `Café` are one name, `cafe` another: [`crate::names::name_fold`], D78), so a twin is never
    /// made (6.9 offers the existing tag). The name is stored normalised (D19). Ids are never reused
    /// (`AUTOINCREMENT`, 0005).
    pub fn create_tag(&self, name: &str, color_token: &str) -> Result<i64> {
        let name = check_name(name, NameKind::Tag, std::iter::empty(), &[])
            .map_err(name_err(NameKind::Tag))?;
        let fold = name_fold(&name);
        let tx = self.write_tx()?;
        tx.execute(
            "INSERT INTO tag (name, color_token, name_fold) VALUES (?1, ?2, ?3)
             ON CONFLICT(name_fold) DO NOTHING",
            [name.as_str(), color_token, fold.as_str()],
        )?;
        let id = tx.query_row("SELECT id FROM tag WHERE name_fold=?1", [fold], |r| {
            r.get(0)
        })?;
        tx.commit()?;
        Ok(id)
    }

    /// Every tag, in name order.
    pub fn tags(&self) -> Result<Vec<Tag>> {
        let mut st = self
            .conn
            .prepare("SELECT id, name, color_token FROM tag ORDER BY name_fold, id")?;
        Ok(st
            .query_map([], |r| {
                Ok(Tag {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    color_token: r.get(2)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?)
    }

    /// Games per tag id (a tag no game has is absent).
    pub fn tag_counts(&self) -> Result<HashMap<i64, i64>> {
        let mut st = self
            .conn
            .prepare("SELECT tag_id, COUNT(*) FROM game_tag GROUP BY tag_id")?;
        Ok(st
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?)
    }

    /// Rename a tag (rules hold its id, so nothing else changes, D46). A name of another tag's fold is
    /// refused ([`NameError::Duplicate`]); a new spelling of its own name is a plain rename. Returns the
    /// stored name.
    pub fn rename_tag(&self, id: i64, name: &str) -> Result<String> {
        let name = self.check_tag_name(name, Some(id))?;
        let tx = self.write_tx()?;
        let n = tx.execute(
            "UPDATE tag SET name=?2, name_fold=?3 WHERE id=?1",
            params![id, name, name_fold(&name)],
        )?;
        if n == 0 {
            return Err(Error::Invalid(format!("no tag {id}")));
        }
        tx.commit()?;
        Ok(name)
    }

    /// Delete a tag from every game (`ON DELETE CASCADE`); the returned value restores the same id and
    /// its `game_tag` rows ([`StateDb::undo_delete_tag`], D78).
    pub fn delete_tag(&self, id: i64) -> Result<TagUndo> {
        let tx = self.write_tx()?;
        let tag = find_tag(&tx, id)?;
        let games = {
            let mut st =
                tx.prepare("SELECT game_key FROM game_tag WHERE tag_id=?1 ORDER BY game_key")?;
            st.query_map([id], |r| r.get(0))?
                .collect::<rusqlite::Result<Vec<String>>>()?
        };
        tx.execute("DELETE FROM tag WHERE id=?1", [id])?;
        tx.commit()?;
        Ok(TagUndo { tag, games })
    }

    /// Put a deleted tag back with its id and links (a game whose identity is gone is skipped).
    /// Refused when a tag of the same fold exists now.
    pub fn undo_delete_tag(&self, undo: &TagUndo) -> Result<()> {
        let tx = self.write_tx()?;
        let fold = name_fold(&undo.tag.name);
        let taken: Option<i64> = tx
            .query_row(
                "SELECT id FROM tag WHERE id=?1 OR name_fold=?2",
                params![undo.tag.id, fold],
                |r| r.get(0),
            )
            .optional()?;
        if taken.is_some() {
            return Err(Error::Name {
                kind: NameKind::Tag,
                error: NameError::Duplicate,
            });
        }
        tx.execute(
            "INSERT INTO tag (id, name, color_token, name_fold) VALUES (?1, ?2, ?3, ?4)",
            params![undo.tag.id, undo.tag.name, undo.tag.color_token, fold],
        )?;
        for g in &undo.games {
            tx.execute(
                "INSERT OR IGNORE INTO game_tag (game_key, tag_id)
                 SELECT ?1, ?2 WHERE EXISTS (SELECT 1 FROM game_identity WHERE game_key=?1)",
                params![g, undo.tag.id],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn tag_game(&self, key: &str, tag_id: i64) -> Result<()> {
        self.writable()?;
        self.conn.execute(
            "INSERT OR IGNORE INTO game_tag (game_key, tag_id) VALUES (?1,?2)",
            params![key, tag_id],
        )?;
        Ok(())
    }
    pub fn untag_game(&self, key: &str, tag_id: i64) -> Result<()> {
        self.writable()?;
        self.conn.execute(
            "DELETE FROM game_tag WHERE game_key=?1 AND tag_id=?2",
            params![key, tag_id],
        )?;
        Ok(())
    }
    pub fn game_tags(&self, key: &str) -> Result<Vec<Tag>> {
        let mut st = self.conn.prepare(
            "SELECT t.id, t.name, t.color_token FROM tag t JOIN game_tag g ON g.tag_id=t.id
             WHERE g.game_key=?1 ORDER BY t.name_fold, t.id",
        )?;
        Ok(st
            .query_map([key], |r| {
                Ok(Tag {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    color_token: r.get(2)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?)
    }
    /// Test and bench support.
    pub fn games_with_tag(&self, tag_id: i64) -> Result<Vec<String>> {
        let mut st = self
            .conn
            .prepare("SELECT game_key FROM game_tag WHERE tag_id=?1 ORDER BY game_key")?;
        Ok(st
            .query_map([tag_id], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?)
    }

    // ---- statuses -------------------------------------------------------------------------
    /// The status list in the user's order (`sort`, then id). No game has a status until the user
    /// sets one (D23).
    pub fn statuses(&self) -> Result<Vec<Status>> {
        let mut st = self.conn.prepare(concat!(
            "SELECT ",
            status_cols!(),
            " FROM completion_status ORDER BY sort, id"
        ))?;
        Ok(st
            .query_map([], status_row)?
            .collect::<rusqlite::Result<_>>()?)
    }

    /// Games per status id.
    pub fn status_counts(&self) -> Result<HashMap<i64, i64>> {
        let mut st = self.conn.prepare(
            "SELECT completion_id, COUNT(*) FROM game_state
             WHERE completion_id IS NOT NULL GROUP BY completion_id",
        )?;
        Ok(st
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?)
    }

    /// The D19 check of a status label; `except` is the status being renamed.
    pub fn check_status_label(&self, raw: &str, except: Option<i64>) -> Result<String> {
        let taken = self.folds("SELECT id, label FROM completion_status", except)?;
        check_name(raw, NameKind::Status, taken.iter().map(String::as_str), &[])
            .map_err(name_err(NameKind::Status))
    }

    /// A new status at the end of the list: the key is the slug of the label (made unique), not
    /// completed. A twin label is refused.
    pub fn create_status(&self, label: &str) -> Result<Status> {
        let label = self.check_status_label(label, None)?;
        let tx = self.write_tx()?;
        let base = slug(&label, "status");
        let mut key = base.clone();
        let mut n = 2;
        while tx
            .query_row(
                "SELECT 1 FROM completion_status WHERE key=?1",
                [&key],
                |_| Ok(()),
            )
            .optional()?
            .is_some()
        {
            key = format!("{base}-{n}");
            n += 1;
        }
        tx.execute(
            "INSERT INTO completion_status (key, label, sort, name_fold)
             VALUES (?1, ?2, (SELECT COALESCE(MAX(sort), 0) + 10 FROM completion_status), ?3)",
            params![key, label, name_fold(&label)],
        )?;
        let id = tx.last_insert_rowid();
        let s = tx.query_row(
            concat!(
                "SELECT ",
                status_cols!(),
                " FROM completion_status WHERE id=?1"
            ),
            [id],
            status_row,
        )?;
        tx.commit()?;
        Ok(s)
    }

    /// Rename a status (the label only; the key rules hold never changes, D23, D46).
    pub fn rename_status(&self, id: i64, label: &str) -> Result<()> {
        let label = self.check_status_label(label, Some(id))?;
        let tx = self.write_tx()?;
        if tx.execute(
            "UPDATE completion_status SET label=?2, name_fold=?3 WHERE id=?1",
            params![id, label, name_fold(&label)],
        )? == 0
        {
            return Err(Error::Invalid(format!("no status {id}")));
        }
        tx.commit()?;
        Ok(())
    }

    /// "Counts as finished" (`is_completed`, 6.9).
    pub fn set_status_completed(&self, id: i64, on: bool) -> Result<()> {
        let tx = self.write_tx()?;
        if tx.execute(
            "UPDATE completion_status SET is_completed=?2 WHERE id=?1",
            params![id, on as i64],
        )? == 0
        {
            return Err(Error::Invalid(format!("no status {id}")));
        }
        tx.commit()?;
        Ok(())
    }

    /// Move a status `step` places (-1 up, 1 down); false when it is already at that end. The whole
    /// list is renumbered 10, 20, ... in its new order.
    pub fn move_status(&self, id: i64, step: i64) -> Result<bool> {
        self.move_row(
            "SELECT id FROM completion_status ORDER BY sort, id",
            "UPDATE completion_status SET sort=?2 WHERE id=?1",
            id,
            step,
        )
    }

    /// `list` reads the ids in order; `set_sort` (`?1` id, `?2` sort) writes one.
    fn move_row(&self, list: &str, set_sort: &str, id: i64, step: i64) -> Result<bool> {
        let tx = self.write_tx()?;
        let mut ids: Vec<i64> = {
            let mut st = tx.prepare(list)?;
            st.query_map([], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?
        };
        let Some(at) = ids.iter().position(|x| *x == id) else {
            return Err(Error::Invalid(format!("no row {id}")));
        };
        let to = at as i64 + step;
        if step == 0 || to < 0 || to >= ids.len() as i64 {
            return Ok(false);
        }
        let moved = ids.remove(at);
        ids.insert(to as usize, moved);
        for (i, x) in ids.iter().enumerate() {
            tx.execute(set_sort, params![x, (i as i64 + 1) * 10])?;
        }
        tx.commit()?;
        Ok(true)
    }

    /// Delete a status that is not built in: the games that had it get no status (6.9, one window, no
    /// picker). The returned value restores the status, its id and the games' links.
    pub fn delete_status(&self, id: i64) -> Result<StatusUndo> {
        let tx = self.write_tx()?;
        let status = tx
            .query_row(
                concat!(
                    "SELECT ",
                    status_cols!(),
                    " FROM completion_status WHERE id=?1"
                ),
                [id],
                status_row,
            )
            .optional()?
            .ok_or_else(|| Error::Invalid(format!("no status {id}")))?;
        if status.builtin {
            return Err(Error::Invalid(format!(
                "{} is built in; it can be renamed, not deleted",
                status.label
            )));
        }
        let games = {
            let mut st = tx.prepare(
                "SELECT game_key FROM game_state WHERE completion_id=?1 ORDER BY game_key",
            )?;
            st.query_map([id], |r| r.get(0))?
                .collect::<rusqlite::Result<Vec<String>>>()?
        };
        tx.execute(
            "UPDATE game_state SET completion_id=NULL WHERE completion_id=?1",
            [id],
        )?;
        tx.execute("DELETE FROM completion_status WHERE id=?1", [id])?;
        tx.commit()?;
        Ok(StatusUndo { status, games })
    }

    /// Put a deleted status back (key, label, order and flag) and give its games the status again,
    /// unless the user set another status for a game meanwhile. The status gets its old id when that
    /// is still free; `completion_status.id` has no `AUTOINCREMENT`, so a status made after the delete
    /// may hold it, and then the status comes back under a new id (rules hold the key, D46; DA-45).
    /// Returns the id. Refused when a status with the same key or fold exists now.
    pub fn undo_delete_status(&self, undo: &StatusUndo) -> Result<i64> {
        let s = &undo.status;
        let tx = self.write_tx()?;
        let fold = name_fold(&s.label);
        let taken: Option<i64> = tx
            .query_row(
                "SELECT id FROM completion_status WHERE key=?1 OR name_fold=?2",
                params![s.key, fold],
                |r| r.get(0),
            )
            .optional()?;
        if taken.is_some() {
            return Err(Error::Name {
                kind: NameKind::Status,
                error: NameError::Duplicate,
            });
        }
        let free = tx
            .query_row(
                "SELECT 1 FROM completion_status WHERE id=?1",
                [s.id],
                |_| Ok(()),
            )
            .optional()?
            .is_none();
        tx.execute(
            "INSERT INTO completion_status (id, key, label, color_token, sort, is_completed, builtin, name_fold)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![free.then_some(s.id), s.key, s.label, s.color_token, s.sort, s.is_completed as i64, s.builtin as i64, fold],
        )?;
        let id = tx.last_insert_rowid();
        for g in &undo.games {
            tx.execute(
                "UPDATE game_state SET completion_id=?2 WHERE game_key=?1 AND completion_id IS NULL",
                params![g, id],
            )?;
        }
        tx.commit()?;
        Ok(id)
    }

    // ---- custom fields --------------------------------------------------------------------
    /// The custom field definitions for the field registry (5.3, M0-9), in the user's order.
    pub fn custom_field_defs(&self) -> Result<Vec<CustomFieldDef>> {
        let mut st = self.conn.prepare(concat!(
            "SELECT ",
            def_cols!(),
            " FROM custom_field_def ORDER BY sort, id"
        ))?;
        let rows = st
            .query_map([], def_row)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows.into_iter().map(to_def).collect()
    }

    fn custom_field_def(&self, id: i64) -> Result<CustomFieldDef> {
        let row = self
            .conn
            .query_row(
                concat!("SELECT ", def_cols!(), " FROM custom_field_def WHERE id=?1"),
                [id],
                def_row,
            )
            .optional()?
            .ok_or_else(|| Error::Invalid(format!("no custom field {id}")))?;
        to_def(row)
    }

    /// Games with a value, per field id (a field no game has a value for is absent).
    pub fn custom_value_counts(&self) -> Result<HashMap<i64, i64>> {
        let mut st = self.conn.prepare(
            "SELECT field_id, COUNT(DISTINCT game_key) FROM (
                 SELECT field_id, game_key FROM custom_field_val
                 UNION ALL SELECT field_id, game_key FROM custom_field_multi)
             GROUP BY field_id",
        )?;
        Ok(st
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?)
    }

    /// The D19 check of a field label: no fold twin among the labels, and no other field whose key is
    /// the label's slug ("A field with that name exists", 6.12).
    pub fn check_field_label(&self, raw: &str, except: Option<i64>) -> Result<String> {
        let taken = self.folds("SELECT id, label FROM custom_field_def", except)?;
        let label = check_name(raw, NameKind::Field, taken.iter().map(String::as_str), &[])
            .map_err(name_err(NameKind::Field))?;
        if except.is_none() {
            let key = slug(&label, "field");
            let used: Option<i64> = self
                .conn
                .query_row(
                    "SELECT id FROM custom_field_def WHERE key=?1",
                    [&key],
                    |r| r.get(0),
                )
                .optional()?;
            if used.is_some() {
                return Err(Error::Name {
                    kind: NameKind::Field,
                    error: NameError::Duplicate,
                });
            }
        }
        Ok(label)
    }

    /// Define a custom field (6.12 step 4): the key is the slug of the label and never changes; the
    /// options (enum and multi_enum only, [`check_field_options`]) keep the order typed; the field goes
    /// last. Rebuild the registry afterwards (5.3).
    pub fn create_custom_field(
        &self,
        label: &str,
        kind: CustomKind,
        options: &[String],
    ) -> Result<CustomFieldDef> {
        let label = self.check_field_label(label, None)?;
        let options = if has_options(kind) {
            check_field_options(options).map_err(Error::Options)?
        } else if options.iter().any(|o| !clean_name(o).is_empty()) {
            return Err(Error::Invalid(format!(
                "a {} field has no options",
                kind_text(kind)
            )));
        } else {
            Vec::new()
        };
        let key = slug(&label, "field");
        let tx = self.write_tx()?;
        tx.execute(
            "INSERT INTO custom_field_def (key, label, type, options, sort)
             VALUES (?1, ?2, ?3, ?4, (SELECT COALESCE(MAX(sort), 0) + 10 FROM custom_field_def))",
            params![
                key,
                label,
                kind_text(kind),
                serde_json::to_string(&options)?
            ],
        )?;
        let id = tx.last_insert_rowid();
        tx.commit()?;
        self.custom_field_def(id)
    }

    /// Rename a field: the label only, the key never changes (rules keep working, 6.12).
    pub fn rename_custom_field(&self, id: i64, label: &str) -> Result<()> {
        let label = self.check_field_label(label, Some(id))?;
        let tx = self.write_tx()?;
        if tx.execute(
            "UPDATE custom_field_def SET label=?2 WHERE id=?1",
            params![id, label],
        )? == 0
        {
            return Err(Error::Invalid(format!("no custom field {id}")));
        }
        tx.commit()?;
        Ok(())
    }

    /// "Show in filters" (`show_in_filters`, 6.9).
    pub fn set_custom_field_in_filters(&self, id: i64, on: bool) -> Result<()> {
        let tx = self.write_tx()?;
        if tx.execute(
            "UPDATE custom_field_def SET show_in_filters=?2 WHERE id=?1",
            params![id, on as i64],
        )? == 0
        {
            return Err(Error::Invalid(format!("no custom field {id}")));
        }
        tx.commit()?;
        Ok(())
    }

    /// Move a field `step` places in the list (6.12); false at the end.
    pub fn move_custom_field(&self, id: i64, step: i64) -> Result<bool> {
        self.move_row(
            "SELECT id FROM custom_field_def ORDER BY sort, id",
            "UPDATE custom_field_def SET sort=?2 WHERE id=?1",
            id,
            step,
        )
    }

    /// How many games hold `option` in this enum or multi_enum field, compared by fold (D19, DA-43;
    /// the window of 6.12 asks before an option in use is removed, [`removed_options`]).
    pub fn custom_option_users(&self, id: i64, option: &str) -> Result<i64> {
        let f = name_fold(option);
        let mut st = self.conn.prepare(
            "SELECT v_text FROM custom_field_val WHERE field_id=?1 AND v_text IS NOT NULL
             UNION ALL SELECT value FROM custom_field_multi WHERE field_id=?1",
        )?;
        let mut n = 0;
        for v in st.query_map([id], |r| r.get::<_, String>(0))? {
            if name_fold(&v?) == f {
                n += 1;
            }
        }
        Ok(n)
    }

    /// Replace the options of an enum or multi_enum field ([`check_field_options`]). Options are
    /// compared by fold ([`removed_options`]): values that hold a removed option are cleared and the
    /// values of a respelled option take its new spelling, in the same transaction, and so do the stored
    /// rules that name it (DA-46); the returned value restores the old options, their spelling and the
    /// cleared values with one Undo (6.12, DA-43).
    pub fn set_custom_field_options(&self, id: i64, options: &[String]) -> Result<OptionsUndo> {
        let def = self.custom_field_def(id)?;
        if !has_options(def.kind) {
            return Err(Error::Invalid(format!(
                "a {} field has no options",
                kind_text(def.kind)
            )));
        }
        let new = check_field_options(options).map_err(Error::Options)?;
        let removed = removed_options(&def.options, &new);
        let tx = self.write_tx()?;
        let mut undo = OptionsUndo {
            field_id: id,
            old_options: def.options.clone(),
            values: Vec::new(),
            multi: Vec::new(),
            rules: 0,
        };
        // the values of a removed option, found by fold like the options themselves
        let gone: Vec<String> = removed.iter().map(|o| name_fold(o)).collect();
        if !gone.is_empty() {
            let vals: Vec<(String, String)> = {
                let mut st = tx.prepare(
                    "SELECT game_key, v_text FROM custom_field_val
                     WHERE field_id=?1 AND v_text IS NOT NULL ORDER BY game_key",
                )?;
                st.query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?
                    .collect::<rusqlite::Result<_>>()?
            };
            for (g, v) in vals
                .into_iter()
                .filter(|(_, v)| gone.contains(&name_fold(v)))
            {
                tx.execute(
                    "DELETE FROM custom_field_val WHERE game_key=?1 AND field_id=?2",
                    params![g, id],
                )?;
                undo.values.push((g, v));
            }
            let multi: Vec<(String, String)> = {
                let mut st = tx.prepare(
                    "SELECT game_key, value FROM custom_field_multi WHERE field_id=?1
                     ORDER BY game_key, value",
                )?;
                st.query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?
                    .collect::<rusqlite::Result<_>>()?
            };
            for (g, v) in multi
                .into_iter()
                .filter(|(_, v)| gone.contains(&name_fold(v)))
            {
                tx.execute(
                    "DELETE FROM custom_field_multi WHERE game_key=?1 AND field_id=?2 AND value=?3",
                    params![g, id, v],
                )?;
                undo.multi.push((g, v));
            }
        }
        respell_values(&tx, id, &new)?;
        undo.rules = respell_rules(&tx, &def.key, &def.options, &new)?;
        tx.execute(
            "UPDATE custom_field_def SET options=?2 WHERE id=?1",
            params![id, serde_json::to_string(&new)?],
        )?;
        tx.commit()?;
        Ok(undo)
    }

    /// Undo [`StateDb::set_custom_field_options`]: the old options, the old spelling of the values and
    /// stored rules of a respelled option, and the cleared values for games that have no value for the
    /// field now.
    pub fn undo_custom_field_options(&self, undo: &OptionsUndo) -> Result<()> {
        let tx = self.write_tx()?;
        let (key, now): (String, String) = tx
            .query_row(
                "SELECT key, options FROM custom_field_def WHERE id=?1",
                [undo.field_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .ok_or_else(|| Error::Invalid(format!("no custom field {}", undo.field_id)))?;
        let now: Vec<String> = serde_json::from_str(&now).unwrap_or_default();
        tx.execute(
            "UPDATE custom_field_def SET options=?2 WHERE id=?1",
            params![undo.field_id, serde_json::to_string(&undo.old_options)?],
        )?;
        for (g, v) in &undo.values {
            tx.execute(
                "INSERT OR IGNORE INTO custom_field_val (game_key, field_id, v_text)
                 SELECT ?1, ?2, ?3 WHERE EXISTS (SELECT 1 FROM game_identity WHERE game_key=?1)",
                params![g, undo.field_id, v],
            )?;
        }
        for (g, v) in &undo.multi {
            tx.execute(
                "INSERT OR IGNORE INTO custom_field_multi (game_key, field_id, value)
                 SELECT ?1, ?2, ?3 WHERE EXISTS (SELECT 1 FROM game_identity WHERE game_key=?1)",
                params![g, undo.field_id, v],
            )?;
        }
        respell_values(&tx, undo.field_id, &undo.old_options)?;
        respell_rules(&tx, &key, &now, &undo.old_options)?;
        tx.commit()?;
        Ok(())
    }

    /// Delete a field and its values (`ON DELETE CASCADE`); the returned value restores both (D78).
    pub fn delete_custom_field(&self, id: i64) -> Result<FieldUndo> {
        let def = self.custom_field_def(id)?;
        let tx = self.write_tx()?;
        let values = {
            let mut st = tx.prepare(
                "SELECT game_key, v_text, v_num FROM custom_field_val WHERE field_id=?1 ORDER BY game_key",
            )?;
            st.query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                .collect::<rusqlite::Result<Vec<_>>>()?
        };
        let multi = {
            let mut st = tx.prepare(
                "SELECT game_key, value FROM custom_field_multi WHERE field_id=?1 ORDER BY game_key, value",
            )?;
            st.query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<rusqlite::Result<Vec<_>>>()?
        };
        tx.execute("DELETE FROM custom_field_def WHERE id=?1", [id])?;
        tx.commit()?;
        Ok(FieldUndo { def, values, multi })
    }

    /// Put a deleted field back with its key, place and values. The field gets its old id when that is
    /// still free; `custom_field_def.id` has no `AUTOINCREMENT`, so a field made after the delete may
    /// hold it, and then the field comes back under a new id (rules hold the key, D46; DA-45). Returns
    /// the id; rebuild the registry afterwards (5.3). Refused when its key or a label of the same fold
    /// is taken now.
    pub fn undo_delete_custom_field(&self, undo: &FieldUndo) -> Result<i64> {
        let d = &undo.def;
        let taken = self.folds("SELECT id, label FROM custom_field_def", None)?;
        let tx = self.write_tx()?;
        let key_used: Option<i64> = tx
            .query_row(
                "SELECT id FROM custom_field_def WHERE key=?1",
                [&d.key],
                |r| r.get(0),
            )
            .optional()?;
        if key_used.is_some() || taken.contains(&name_fold(&d.label)) {
            return Err(Error::Name {
                kind: NameKind::Field,
                error: NameError::Duplicate,
            });
        }
        let free = tx
            .query_row("SELECT 1 FROM custom_field_def WHERE id=?1", [d.id], |_| {
                Ok(())
            })
            .optional()?
            .is_none();
        tx.execute(
            "INSERT INTO custom_field_def (id, key, label, type, options, show_in_filters, sort)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                free.then_some(d.id),
                d.key,
                d.label,
                kind_text(d.kind),
                serde_json::to_string(&d.options)?,
                d.show_in_filters as i64,
                d.sort
            ],
        )?;
        let id = tx.last_insert_rowid();
        for (g, t, n) in &undo.values {
            tx.execute(
                "INSERT OR IGNORE INTO custom_field_val (game_key, field_id, v_text, v_num)
                 SELECT ?1, ?2, ?3, ?4 WHERE EXISTS (SELECT 1 FROM game_identity WHERE game_key=?1)",
                params![g, id, t, n],
            )?;
        }
        for (g, v) in &undo.multi {
            tx.execute(
                "INSERT OR IGNORE INTO custom_field_multi (game_key, field_id, value)
                 SELECT ?1, ?2, ?3 WHERE EXISTS (SELECT 1 FROM game_identity WHERE game_key=?1)",
                params![g, id, v],
            )?;
        }
        tx.commit()?;
        Ok(id)
    }

    /// Set (or with `None` clear) a game's value of a custom field. **The write-time kind check**: the
    /// value must fit the field's kind before anything is touched ([`CustomValue`]; a text is
    /// normalised and at most [`CUSTOM_TEXT_MAX_CHARS`]; a date is `YYYY`, `YYYY-MM` or `YYYY-MM-DD`; an
    /// enum value is one of the options, a multi_enum value a list of them; numbers are finite, a
    /// rating 0 to 10, a duration 0 or more). An empty multi_enum list clears the field (unknown, 6.12).
    /// The delete and the insert are one transaction, so a refused call never erases a stored value.
    pub fn set_custom(
        &self,
        game: &str,
        field_key: &str,
        value: Option<CustomValue>,
    ) -> Result<()> {
        self.writable()?;
        let row = self
            .conn
            .query_row(
                concat!(
                    "SELECT ",
                    def_cols!(),
                    " FROM custom_field_def WHERE key=?1"
                ),
                [field_key],
                def_row,
            )
            .optional()?
            .ok_or_else(|| Error::Invalid(format!("unknown custom field {field_key}")))?;
        let def = to_def(row)?;
        let bad = |v: &CustomValue| {
            Error::Invalid(format!("a {} field cannot hold {v:?}", kind_text(def.kind)))
        };
        let option = |s: &str| -> Option<String> {
            let f = name_fold(s);
            def.options.iter().find(|o| name_fold(o) == f).cloned()
        };
        // (v_text, v_num) for custom_field_val, or the members for custom_field_multi
        let mut one: Option<(Option<String>, Option<f64>)> = None;
        let mut members: Vec<String> = Vec::new();
        match (def.kind, &value) {
            (_, None) => {}
            (CustomKind::Text, Some(CustomValue::Text(t))) => {
                let t = icu_normalizer::ComposingNormalizerBorrowed::new_nfc()
                    .normalize(t.trim())
                    .into_owned();
                if t.is_empty() || t.chars().count() > CUSTOM_TEXT_MAX_CHARS {
                    return Err(Error::Invalid(format!(
                        "a text value is 1 to {CUSTOM_TEXT_MAX_CHARS} characters"
                    )));
                }
                one = Some((Some(t), None));
            }
            (CustomKind::Date, Some(v @ CustomValue::Text(t))) => {
                if !is_partial_date(t) {
                    return Err(bad(v));
                }
                one = Some((Some(t.clone()), None));
            }
            (CustomKind::Enum, Some(v @ CustomValue::Text(t))) => {
                one = Some((Some(option(t).ok_or_else(|| bad(v))?), None));
            }
            (CustomKind::MultiEnum, Some(v @ CustomValue::Multi(list))) => {
                for x in list {
                    let o = option(x).ok_or_else(|| bad(v))?;
                    if !members.contains(&o) {
                        members.push(o);
                    }
                }
            }
            (CustomKind::Number, Some(v @ CustomValue::Num(n))) => {
                if !n.is_finite() {
                    return Err(bad(v));
                }
                one = Some((None, Some(*n)));
            }
            (CustomKind::Rating, Some(v @ CustomValue::Num(n))) => {
                if !(0.0..=10.0).contains(n) {
                    return Err(bad(v));
                }
                one = Some((None, Some(*n)));
            }
            (CustomKind::Duration, Some(v @ CustomValue::Num(n))) => {
                if !n.is_finite() || *n < 0.0 {
                    return Err(bad(v));
                }
                one = Some((None, Some(*n)));
            }
            (CustomKind::Bool, Some(CustomValue::Bool(b))) => {
                one = Some((None, Some(*b as i64 as f64)));
            }
            (_, Some(v)) => return Err(bad(v)),
        }
        let tx = self.write_tx()?;
        tx.execute(
            "DELETE FROM custom_field_val WHERE game_key=?1 AND field_id=?2",
            params![game, def.id],
        )?;
        tx.execute(
            "DELETE FROM custom_field_multi WHERE game_key=?1 AND field_id=?2",
            params![game, def.id],
        )?;
        if let Some((t, n)) = one {
            tx.execute(
                "INSERT INTO custom_field_val (game_key, field_id, v_text, v_num) VALUES (?1,?2,?3,?4)",
                params![game, def.id, t, n],
            )?;
        }
        for m in members {
            tx.execute(
                "INSERT INTO custom_field_multi (game_key, field_id, value) VALUES (?1,?2,?3)",
                params![game, def.id, m],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// A game's value of a custom field; `None` when unknown (no value row, or no such field).
    pub fn custom_of(&self, game: &str, field_key: &str) -> Result<Option<CustomValue>> {
        let Some((id, ty)): Option<(i64, String)> = self
            .conn
            .query_row(
                "SELECT id, type FROM custom_field_def WHERE key=?1",
                [field_key],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
        else {
            return Ok(None);
        };
        if ty == "multi_enum" {
            let mut st = self
                .conn
                .prepare("SELECT value FROM custom_field_multi WHERE game_key=?1 AND field_id=?2 ORDER BY value")?;
            let v: Vec<String> = st
                .query_map(params![game, id], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            return Ok(if v.is_empty() {
                None
            } else {
                Some(CustomValue::Multi(v))
            });
        }
        let row: Option<(Option<String>, Option<f64>)> = self
            .conn
            .query_row(
                "SELECT v_text, v_num FROM custom_field_val WHERE game_key=?1 AND field_id=?2",
                params![game, id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        Ok(row.and_then(|(t, n)| match ty.as_str() {
            "bool" => n.map(|n| CustomValue::Bool(n != 0.0)),
            "number" | "rating" | "duration" => n.map(CustomValue::Num),
            _ => t.map(CustomValue::Text),
        }))
    }

    // ---- filter presets (D13) -------------------------------------------------------------
    pub fn check_preset_name(&self, raw: &str, except: Option<i64>) -> Result<String> {
        let taken = self.folds("SELECT id, name FROM filter_preset", except)?;
        check_name(raw, NameKind::Preset, taken.iter().map(String::as_str), &[])
            .map_err(name_err(NameKind::Preset))
    }

    /// Save the current filter as a preset: rules, group-by and sort (search text is not stored, 5.8).
    pub fn save_preset(
        &self,
        name: &str,
        rules: &str,
        group_by: Option<&str>,
        sort: &str,
    ) -> Result<i64> {
        let name = self.check_preset_name(name, None)?;
        check_rule(rules, "rules")?;
        check_rule(sort, "sort")?;
        let tx = self.write_tx()?;
        tx.execute(
            "INSERT INTO filter_preset (name, rules, group_by, sort, quick, position, created_at)
             VALUES (?1,?2,?3,?4,0,(SELECT COALESCE(MAX(position),0)+1 FROM filter_preset),?5)",
            params![name, rules, group_by, sort, crate::now()],
        )?;
        let id = tx.last_insert_rowid();
        tx.commit()?;
        Ok(id)
    }

    /// "Save changes": the preset's rules, group-by and sort become the current ones.
    pub fn update_preset(
        &self,
        id: i64,
        rules: &str,
        group_by: Option<&str>,
        sort: &str,
    ) -> Result<()> {
        check_rule(rules, "rules")?;
        check_rule(sort, "sort")?;
        let tx = self.write_tx()?;
        if tx.execute(
            "UPDATE filter_preset SET rules=?2, group_by=?3, sort=?4 WHERE id=?1",
            params![id, rules, group_by, sort],
        )? == 0
        {
            return Err(Error::Invalid(format!("no preset {id}")));
        }
        tx.commit()?;
        Ok(())
    }

    pub fn rename_preset(&self, id: i64, name: &str) -> Result<()> {
        let name = self.check_preset_name(name, Some(id))?;
        let tx = self.write_tx()?;
        if tx.execute(
            "UPDATE filter_preset SET name=?2 WHERE id=?1",
            params![id, name],
        )? == 0
        {
            return Err(Error::Invalid(format!("no preset {id}")));
        }
        tx.commit()?;
        Ok(())
    }

    pub fn presets(&self) -> Result<Vec<Preset>> {
        let mut st = self.conn.prepare(concat!(
            "SELECT ",
            preset_cols!(),
            " FROM filter_preset ORDER BY position, id"
        ))?;
        Ok(st
            .query_map([], preset_row)?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub fn delete_preset(&self, id: i64) -> Result<PresetUndo> {
        let tx = self.write_tx()?;
        let preset = tx
            .query_row(
                concat!("SELECT ", preset_cols!(), " FROM filter_preset WHERE id=?1"),
                [id],
                preset_row,
            )
            .optional()?
            .ok_or_else(|| Error::Invalid(format!("no preset {id}")))?;
        tx.execute("DELETE FROM filter_preset WHERE id=?1", [id])?;
        tx.commit()?;
        Ok(PresetUndo { preset })
    }

    /// Put a deleted preset back, with its id when that is still free (a new preset may have taken
    /// it: `filter_preset.id` has no `AUTOINCREMENT`); returns the id. Refused when the name is taken.
    pub fn undo_delete_preset(&self, undo: &PresetUndo) -> Result<i64> {
        let p = &undo.preset;
        self.check_preset_name(&p.name, None)?;
        let tx = self.write_tx()?;
        let free = tx
            .query_row(
                "SELECT 1 FROM filter_preset WHERE id=?1",
                [p.id],
                |_| Ok(()),
            )
            .optional()?
            .is_none();
        tx.execute(
            "INSERT INTO filter_preset (id, name, rules, group_by, sort, quick, position, created_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
            params![
                free.then_some(p.id),
                p.name,
                p.rules,
                p.group_by,
                p.sort,
                p.quick as i64,
                p.position,
                p.created_at
            ],
        )?;
        let id = tx.last_insert_rowid();
        tx.commit()?;
        Ok(id)
    }

    // ---- smart playlists (D37) ------------------------------------------------------------
    /// The D19 check of a playlist name (a tab: no leading dot, no built-in tab name; `builtin` are the
    /// built-in tab titles in the user's language).
    pub fn check_playlist_name(
        &self,
        raw: &str,
        except: Option<i64>,
        builtin: &[&str],
    ) -> Result<String> {
        let taken = self.folds("SELECT id, name FROM playlist", except)?;
        check_name(
            raw,
            NameKind::Playlist,
            taken.iter().map(String::as_str),
            builtin,
        )
        .map_err(name_err(NameKind::Playlist))
    }

    /// A smart playlist, pinned to the tab strip (D17: the code that creates a playlist in the app
    /// sets 1; the column default is 0). `limit_n` 0 or `None` is no limit, else 1 to 5000.
    pub fn create_smart_playlist(
        &self,
        name: &str,
        rules: &str,
        sort: &str,
        limit_n: Option<i64>,
        builtin: &[&str],
    ) -> Result<i64> {
        let name = self.check_playlist_name(name, None, builtin)?;
        check_rule(rules, "rules")?;
        check_rule(sort, "sort")?;
        let limit = check_limit(limit_n)?;
        let tx = self.write_tx()?;
        tx.execute(
            "INSERT INTO playlist (name, kind, rules, sort, limit_n, pinned, created_at, position)
             VALUES (?1,'smart',?2,?3,?4,1,?5,(SELECT COALESCE(MAX(position),0)+1 FROM playlist))",
            params![name, rules, sort, limit, crate::now()],
        )?;
        let id = tx.last_insert_rowid();
        tx.commit()?;
        Ok(id)
    }

    /// Save the rule editor: rules, sort and limit of a smart playlist.
    pub fn update_playlist(
        &self,
        id: i64,
        rules: &str,
        sort: &str,
        limit_n: Option<i64>,
    ) -> Result<()> {
        check_rule(rules, "rules")?;
        check_rule(sort, "sort")?;
        let limit = check_limit(limit_n)?;
        let tx = self.write_tx()?;
        if tx.execute(
            "UPDATE playlist SET rules=?2, sort=?3, limit_n=?4 WHERE id=?1 AND kind='smart'",
            params![id, rules, sort, limit],
        )? == 0
        {
            return Err(Error::Invalid(format!("no smart playlist {id}")));
        }
        tx.commit()?;
        Ok(())
    }

    pub fn rename_playlist(&self, id: i64, name: &str, builtin: &[&str]) -> Result<()> {
        let name = self.check_playlist_name(name, Some(id), builtin)?;
        let tx = self.write_tx()?;
        if tx.execute("UPDATE playlist SET name=?2 WHERE id=?1", params![id, name])? == 0 {
            return Err(Error::Invalid(format!("no playlist {id}")));
        }
        tx.commit()?;
        Ok(())
    }

    /// "Show on tab strip" of a playlist (`collection.pin`).
    pub fn set_playlist_pinned(&self, id: i64, on: bool) -> Result<()> {
        let tx = self.write_tx()?;
        if tx.execute(
            "UPDATE playlist SET pinned=?2 WHERE id=?1",
            params![id, on as i64],
        )? == 0
        {
            return Err(Error::Invalid(format!("no playlist {id}")));
        }
        tx.commit()?;
        Ok(())
    }

    pub fn playlists(&self) -> Result<Vec<Playlist>> {
        let mut st = self.conn.prepare(concat!(
            "SELECT ",
            playlist_cols!(),
            " FROM playlist ORDER BY position, id"
        ))?;
        Ok(st
            .query_map([], playlist_row)?
            .collect::<rusqlite::Result<_>>()?)
    }

    /// What identifies a playlist row beyond its id (row ids are reused after a delete): its name and the second it was
    /// made. `None` when there is no such row.
    pub fn playlist_stamp(&self, id: i64) -> Result<Option<(String, Option<i64>)>> {
        Ok(self
            .conn
            .query_row(
                "SELECT name, created_at FROM playlist WHERE id=?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?)
    }

    /// The Undo of a create: deletes the row only when it still is the one that was made (the same stamp: the second
    /// it was made, `crate::now()` is Unix seconds). The name is not compared, so a renamed new playlist still
    /// undoes. A row id can be handed out again after a delete, so an id alone may point at a newer playlist.
    pub fn delete_playlist_made(&self, id: i64, created_at: Option<i64>) -> Result<PlaylistUndo> {
        match self.playlist_stamp(id)? {
            // no recorded stamp (a failed read): never match a reused row that has none either
            Some((_, c)) if created_at.is_some() && c == created_at => self.delete_playlist(id),
            _ => Err(Error::Invalid(
                "That playlist is not the one that was added any more, so it was left alone".into(),
            )),
        }
    }

    pub fn delete_playlist(&self, id: i64) -> Result<PlaylistUndo> {
        let tx = self.write_tx()?;
        let playlist = tx
            .query_row(
                concat!("SELECT ", playlist_cols!(), " FROM playlist WHERE id=?1"),
                [id],
                playlist_row,
            )
            .optional()?
            .ok_or_else(|| Error::Invalid(format!("no playlist {id}")))?;
        let items = {
            let mut st = tx.prepare(
                "SELECT game_key, pos FROM playlist_item WHERE playlist_id=?1 ORDER BY pos",
            )?;
            st.query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<rusqlite::Result<Vec<_>>>()?
        };
        tx.execute("DELETE FROM playlist WHERE id=?1", [id])?;
        tx.commit()?;
        Ok(PlaylistUndo { playlist, items })
    }

    /// Put a deleted playlist back (its id when still free, its pin, its items); returns the id.
    pub fn undo_delete_playlist(&self, undo: &PlaylistUndo) -> Result<i64> {
        let p = &undo.playlist;
        let taken = self.folds("SELECT id, name FROM playlist", None)?;
        if taken.contains(&name_fold(&p.name)) {
            return Err(Error::Name {
                kind: NameKind::Playlist,
                error: NameError::Duplicate,
            });
        }
        let tx = self.write_tx()?;
        let free = tx
            .query_row("SELECT 1 FROM playlist WHERE id=?1", [p.id], |_| Ok(()))
            .optional()?
            .is_none();
        tx.execute(
            "INSERT INTO playlist (id, name, kind, rules, sort, limit_n, hide_from_main, builtin,
                                   position, pinned, created_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
            params![
                free.then_some(p.id),
                p.name,
                p.kind,
                p.rules,
                p.sort,
                p.limit_n,
                p.hide_from_main as i64,
                p.builtin as i64,
                p.position,
                p.pinned as i64,
                p.created_at
            ],
        )?;
        let id = tx.last_insert_rowid();
        for (g, pos) in &undo.items {
            tx.execute(
                "INSERT OR IGNORE INTO playlist_item (playlist_id, game_key, pos)
                 SELECT ?1, ?2, ?3 WHERE EXISTS (SELECT 1 FROM game_identity WHERE game_key=?2)",
                params![id, g, pos],
            )?;
        }
        tx.commit()?;
        Ok(id)
    }

    // ---- badges (5.8) ---------------------------------------------------------------------
    /// Every badge definition, highest `importance` first (the order a theme with few slots reads,
    /// D85). The seven core badges are the 0002 rows with 0005's values; no screen sets `enabled`.
    pub fn badge_defs(&self) -> Result<Vec<BadgeDef>> {
        let mut st = self.conn.prepare(
            "SELECT id, key, label, icon, rule, source, builtin, kind, tone, importance, scope,
                    enabled, description
             FROM badge_def ORDER BY importance DESC, id",
        )?;
        Ok(st
            .query_map([], |r| {
                Ok(BadgeDef {
                    id: r.get(0)?,
                    key: r.get(1)?,
                    label: r.get(2)?,
                    icon: r.get(3)?,
                    rule: r.get(4)?,
                    source: r.get(5)?,
                    builtin: r.get::<_, i64>(6)? != 0,
                    kind: r.get(7)?,
                    tone: r.get(8)?,
                    importance: r.get(9)?,
                    scope: r.get(10)?,
                    enabled: r.get::<_, i64>(11)? != 0,
                    description: r.get(12)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?)
    }
}
