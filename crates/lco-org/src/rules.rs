//! The Rules editor's calls and "Save as playlist", behind [`OrgHost`] (E3-5e.4). The editor holds one
//! playlist's rule until Save; a leaf is edited by a chain (field, operator, value) that applies nothing
//! until its last step (D58). A host with no multi-value picker (the NXE `Live`) stores one value for
//! the "any of" operators; the Hub keeps its own editor code.

use crate::host::{
    EditorAfter, EntrySpec, OrgAsk, OrgHost, OrgUndoSpec, OrgWrote, PickSpec, TAB_NAMES,
};
use crate::manage::playlist_name_error;
use crate::org_rule::{self, Shape};
use lco_core::ui_words;
use lco_rules::{Op, Sort};
use serde_json::{Value, json};

pub const OWNER_PLAYLIST_NEW: &str = "create:playlist";
pub const OWNER_PLAYLIST_RENAME: &str = "rename:pl:";
pub const OWNER_FIELD: &str = "rules-field";
pub const OWNER_OP: &str = "rules-op";
pub const OWNER_VALUE: &str = "rules-value";
pub const OWNER_VALUE_HI: &str = "rules-value-hi";
pub const OWNER_SORT: &str = "rules-sort";
pub const OWNER_LIMIT: &str = "rules-limit";
pub const LIMIT_ERROR: &str = "Type a number from 0 to 5000";
const TEXT_MAX: usize = 200;

/// What a playlist being made starts from.
#[derive(Clone, Debug, PartialEq)]
pub struct NewPlaylist {
    pub rules: String,
    pub sort: String,
    /// made from the filter panel (the filter stays; the Hub also opens the new tab)
    pub from_filter: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Field,
    Op,
    Value,
    ValueHi,
}

/// One edit of a leaf: nothing is applied until the last accept.
#[derive(Clone, Debug, PartialEq)]
pub struct Chain {
    /// the leaf edited; None: a new leaf under `parent`
    pub node: Option<String>,
    pub parent: String,
    pub field: String,
    pub op: String,
    pub lo: Option<Value>,
    pub step: Step,
}

/// The editor of one playlist.
#[derive(Clone, Debug, PartialEq)]
pub struct Editor {
    /// None: `rules:new` (Save asks the name)
    pub id: Option<i64>,
    pub name: String,
    pub rule: Value,
    /// the stored sort (`{"field":..,"dir":..}`), "" = the playlist default
    pub sort: String,
    pub limit: Option<i64>,
    pub saved: (String, String, Option<i64>),
    pub chain: Option<Chain>,
    /// the stored rule could not be read (5.6): the editor starts from the empty root and Save asks
    /// "Replace the damaged rule?" until a save replaced it
    pub damaged: bool,
}

/// The question of the editor that waits for its answer ([`rules_ask_answered`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RulesAsk {
    /// Save over a stored rule that could not be read
    Replace,
    /// Cancel or leave with changes that are not saved
    Discard,
}

/// Is a stored rule *Rule damaged* (5.6)? The damage depends on the text alone (size, JSON, a root
/// that is a group, the caps), never on which fields exist, so a registry without custom or
/// extension fields answers it; no database is read.
pub fn stored_damaged(text: &str) -> bool {
    static REG: std::sync::LazyLock<lco_rules::Registry> = std::sync::LazyLock::new(|| {
        lco_rules::Registry::build(&lco_rules::RegistryInputs {
            custom: &[],
            ext: &crate::query::NoExt,
        })
    });
    let c = lco_rules::compile(
        text,
        &REG,
        &lco_rules::CompileCtx {
            zone: &lco_rules::Zone::fixed_hours(0),
            now: 0,
            ids: &lco_rules::Ids::default(),
        },
    );
    matches!(c.state, lco_rules::RuleState::Damaged(_))
}

/// Does a half-made thing of the brain wait for the host to keep the [`crate::Org`]: the editor, a
/// playlist or field on its way, a question? A host that drops the Org when no filter counts keeps it
/// while this is true, or the next call finds nothing (OK would write nothing).
pub fn pending(org: &crate::Org) -> bool {
    pending_page(org)
        || org.new_playlist.is_some()
        || org.field_new.is_some()
        || org.rules_ask.is_some()
}

/// The part of [`pending`] a page holds: the open editor. The rest (a name or a field on its way, a
/// question) lives only while its entry, list or dialog is on screen: a host whose entry was closed
/// some other way (the Guide, Home) drops them with the Org instead of keeping the Org for them.
pub fn pending_page(org: &crate::Org) -> bool {
    org.rules.is_some()
}

/// The editor's request for the engine (the view, the count, and so `can_save`), if an editor is open.
pub fn rules_req(org: &crate::Org) -> Option<crate::query::RulesReq> {
    let e = org.rules.as_ref()?;
    Some(crate::query::RulesReq {
        rule: org_rule::to_text(&e.rule),
        sort: e.sort.clone(),
        limit: e.limit,
    })
}

/// The field whose values the open value picker needs from the engine.
pub fn rules_values_field(org: &crate::Org) -> Option<String> {
    let c = org.rules.as_ref()?.chain.as_ref()?;
    let info = org.fields.as_ref()?.info.get(&c.field)?;
    let engine = !matches!(
        c.field.as_str(),
        "state.tag" | "lutris.category" | "state.status"
    ) && info.options.is_empty()
        && matches!(
            info.ty,
            lco_rules::FieldType::Enum | lco_rules::FieldType::Set
        );
    (c.step == Step::Value && engine).then(|| c.field.clone())
}

impl Editor {
    pub fn dirty(&self) -> bool {
        (org_rule::to_text(&self.rule), self.sort.clone(), self.limit) != self.saved
    }
}

/// The editor's sort of a stored one: "" (the playlist default) for a sort with no field.
pub fn sort_of_store(stored: &str) -> String {
    match serde_json::from_str::<Value>(stored) {
        Ok(v) if v.get("field").and_then(Value::as_str).is_some() => stored.to_string(),
        _ => String::new(),
    }
}

/// The stored sort of the editor's: `{}` for the playlist default.
pub fn sort_to_store(sort: &str) -> String {
    if sort.is_empty() {
        "{}".into()
    } else {
        sort.to_string()
    }
}

/// 0 to 5000, digits only.
pub fn limit_of(text: &str) -> Option<i64> {
    let t = text.trim();
    if t.is_empty() || !t.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    t.parse::<i64>().ok().filter(|n| (0..=5000).contains(n))
}

/// The editor of the open route (`rules:new` or `rules:<id>`), loaded on first use. False: none.
fn load(h: &mut dyn OrgHost) -> bool {
    let want = h.place().params.strip_prefix("rules:").map(str::to_string);
    if let Some(e) = &h.org().rules {
        // a route that names another playlist starts another editor; a host with no such route keeps this one
        let same = match want.as_deref() {
            None => true,
            Some("new") => e.id.is_none(),
            Some(id) => id.parse::<i64>().ok() == e.id,
        };
        if same {
            return true;
        }
    }
    let e = match want.as_deref() {
        Some("new") | None => Editor {
            id: None,
            name: String::new(),
            rule: org_rule::parse(org_rule::EMPTY),
            sort: String::new(),
            limit: None,
            saved: (org_rule::EMPTY.into(), String::new(), None),
            chain: None,
            damaged: false,
        },
        Some(id) => {
            let Ok(id) = id.parse::<i64>() else {
                return false;
            };
            let Some((p, _)) = h.org().playlists.iter().find(|(p, _)| p.id == id) else {
                return false;
            };
            // a damaged rule (5.6) is shown as an empty root; opening it changes nothing, so the editor
            // starts clean and Save replaces the stored text (after asking)
            let damaged = stored_damaged(&p.rules);
            let rule: Value = serde_json::from_str(&p.rules)
                .ok()
                .filter(|v: &Value| !damaged && v.is_object())
                .unwrap_or_else(|| org_rule::parse(org_rule::EMPTY));
            Editor {
                id: Some(id),
                name: p.name.clone(),
                saved: (org_rule::to_text(&rule), sort_of_store(&p.sort), p.limit_n),
                rule,
                sort: sort_of_store(&p.sort),
                limit: p.limit_n,
                chain: None,
                damaged,
            }
        }
    };
    h.org().rules = Some(e);
    true
}

fn edit(h: &mut dyn OrgHost, f: impl FnOnce(&mut Editor)) {
    if let Some(e) = &mut h.org().rules {
        f(e);
    }
    h.rebuild();
}

/// `Rules.set-mode(node, mode)`.
pub fn rules_set_mode(h: &mut dyn OrgHost, node: &str, mode: &str) {
    if !load(h) {
        return;
    }
    let (node, mode) = (node.to_string(), mode.to_string());
    edit(h, |e| {
        let _ = org_rule::set_mode(&mut e.rule, &node, &mode);
    });
}

/// `Rules.edit-limit()`: the number entry, 0 to 5000.
pub fn rules_edit_limit(h: &mut dyn OrgHost) {
    if !load(h) {
        return;
    }
    let v = h
        .org()
        .rules
        .as_ref()
        .and_then(|e| e.limit)
        .unwrap_or(0)
        .to_string();
    h.open_entry(EntrySpec {
        owner: OWNER_LIMIT.into(),
        title: "Limit (0 means no limit)".into(),
        value: v,
        max_length: 5,
    });
}

/// `Rules.edit-sort()`: the one-of list over the sort fields.
pub fn rules_edit_sort(h: &mut dyn OrgHost) {
    if !load(h) {
        return;
    }
    let cur = h
        .org()
        .rules
        .as_ref()
        .map(|e| {
            if e.sort.is_empty() {
                "default".to_string()
            } else {
                Sort::parse(&e.sort).field
            }
        })
        .unwrap_or_default();
    let mut choices = vec![("default".to_string(), "Default".to_string())];
    if let Some(f) = &h.org().fields {
        choices.extend(f.sort.iter().map(|c| (c.id.clone(), c.label.clone())));
    }
    h.pick(PickSpec {
        owner: OWNER_SORT.into(),
        title: "Sort".into(),
        choices,
        current: cur,
    });
}

/// `Rules.set-name()`: `rename:pl:<id>` for a saved playlist, `create:playlist` for a new one.
pub fn rules_set_name(h: &mut dyn OrgHost) {
    if !load(h) {
        return;
    }
    let Some(e) = h.org().rules.clone() else {
        return;
    };
    let owner = match e.id {
        Some(id) => format!("{OWNER_PLAYLIST_RENAME}{id}"),
        None => OWNER_PLAYLIST_NEW.to_string(),
    };
    if e.id.is_none() {
        h.org().new_playlist = Some(NewPlaylist {
            rules: org_rule::to_text(&e.rule),
            sort: e.sort.clone(),
            from_filter: false,
        });
    }
    h.open_entry(EntrySpec {
        owner,
        title: "Playlist name".into(),
        value: e.name,
        max_length: lco_state::names::NAME_MAX_CHARS,
    });
}

/// Every way out of a dirty editor asks first (6.10 step 6): true when the question was raised (the
/// host stays where it is until [`rules_ask_answered`] says yes).
pub fn rules_guard(h: &mut dyn OrgHost) -> bool {
    if !h.org().rules.as_ref().is_some_and(Editor::dirty) {
        return false;
    }
    h.org().rules_ask = Some(RulesAsk::Discard);
    let asked = h.ask(OrgAsk::Rules {
        title: ui_words::RULES_LEAVE_TITLE.into(),
        body: ui_words::RULES_LEAVE_BODY.into(),
        allow: ui_words::RULES_LEAVE_ALLOW.into(),
    });
    if !asked {
        h.org().rules_ask = None;
    }
    asked
}

/// The route change that waits for the answer of "Leave without saving?" (E3-5f.1 review): the host asks `may_leave`
/// for every route change, `cancel` on B, and `take` on the answer. A question that is not asked (or a dialog that
/// went away without an answer) must not leave an old change behind, so each of `may_leave` and `cancel` starts
/// by dropping it.
#[derive(Debug)]
pub struct LeaveGate<T> {
    waiting: Option<T>,
}

impl<T> Default for LeaveGate<T> {
    fn default() -> Self {
        LeaveGate { waiting: None }
    }
}

impl<T> LeaveGate<T> {
    /// A route change: forgets any change that waited before, then runs `ask` (true: a question is on screen) and, when
    /// asked, keeps `change` waiting. True: the change may go through now.
    pub fn may_leave(&mut self, ask: impl FnOnce() -> bool, change: impl FnOnce() -> T) -> bool {
        self.waiting = None;
        let asked = ask();
        if asked {
            self.waiting = Some(change());
        }
        !asked
    }

    /// B on the editor, or a change that stays on an editor page: nothing waits any more.
    pub fn clear(&mut self) {
        self.waiting = None;
    }

    /// Is a route change waiting for its answer?
    pub fn is_waiting(&self) -> bool {
        self.waiting.is_some()
    }

    /// The change that waited (the answer came).
    pub fn take(&mut self) -> Option<T> {
        self.waiting.take()
    }

    /// A question of the editor opened (`ask` is what the editor holds now): only a Discard question belongs to a
    /// waiting route change; any other (Replace the damaged rule) means that change is stale.
    pub fn ask_opened(&mut self, ask: Option<RulesAsk>) {
        if ask.is_some_and(|a| a != RulesAsk::Discard) {
            self.waiting = None;
        }
    }

    /// The answer came to the question `ask` (read before the answer ran). The waiting change is spent either way;
    /// it is given back only for a Yes to a Discard question.
    pub fn answered(&mut self, ask: Option<RulesAsk>, yes: bool) -> Option<T> {
        let w = self.waiting.take();
        if yes && ask == Some(RulesAsk::Discard) {
            w
        } else {
            None
        }
    }
}

/// `Rules.cancel()`: the unsaved edit is dropped (after asking, when there is one) and the host leaves the editor.
pub fn rules_cancel(h: &mut dyn OrgHost) {
    if rules_guard(h) {
        return;
    }
    rules_cancel_now(h);
}

fn rules_cancel_now(h: &mut dyn OrgHost) {
    h.org().rules = None;
    h.org().new_playlist = None;
    h.org().field_new = None;
    h.org().rules_ask = None;
    h.close_pick();
    h.rules_left();
    h.rebuild();
}

/// The answer to a question of the editor ([`OrgAsk::Rules`]).
pub fn rules_ask_answered(h: &mut dyn OrgHost, yes: bool) {
    let Some(ask) = h.org().rules_ask.take() else {
        return;
    };
    if !yes {
        return;
    }
    match ask {
        RulesAsk::Discard => rules_cancel_now(h),
        RulesAsk::Replace => rules_save_now(h),
    }
}

/// `Rules.save()`: with errors nothing is written (the toast names the first); a damaged rule asks
/// "Replace the damaged rule?" first (5.6); a saved playlist is written; a new one asks its name first.
pub fn rules_save(h: &mut dyn OrgHost) {
    if !load(h) {
        return;
    }
    let Some(e) = h.org().rules.clone() else {
        return;
    };
    // the engine's verdict on this very rule (`can_save`), never on the one before the last edit: a verdict
    // for another rule is asked for again and Save waits for it
    crate::engine::request(h);
    let now = rules_req(h.org());
    if now.is_none() || h.org().rules_out_for != now {
        h.failed_toast(ui_words::RULES_CHECKING.to_string());
        return;
    }
    let out = h.org().rules_out.clone();
    // a name is also needed for a playlist that has a row
    let ok = out.as_ref().is_some_and(|o| o.can_save) && !(e.id.is_some() && e.name.is_empty());
    if !ok {
        let why = out
            .and_then(|o| o.first_error)
            .unwrap_or_else(|| ui_words::RULES_CANNOT_SAVE.to_string());
        h.failed_toast(why);
        return;
    }
    if e.damaged {
        h.org().rules_ask = Some(RulesAsk::Replace);
        let asked = h.ask(OrgAsk::Rules {
            title: ui_words::RULES_REPLACE_TITLE.into(),
            body: ui_words::RULES_REPLACE_BODY.into(),
            allow: ui_words::RULES_REPLACE_ALLOW.into(),
        });
        if asked {
            return;
        }
        h.org().rules_ask = None;
    }
    rules_save_now(h);
}

/// The write of the editor.
fn rules_save_now(h: &mut dyn OrgHost) {
    let Some(e) = h.org().rules.clone() else {
        return;
    };
    let Some(id) = e.id else {
        rules_set_name(h);
        return;
    };
    let Some(db) = h.write_state() else {
        return;
    };
    let rules = org_rule::to_text(&e.rule);
    let (sort, limit, name) = (e.sort.clone(), e.limit, e.name.clone());
    h.write(Box::new(move || {
        let r = {
            let db = db.lock().unwrap_or_else(|p| p.into_inner());
            db.update_playlist(id, &rules, &sort_to_store(&sort), limit)
        };
        OrgWrote {
            result: r.map(|()| format!("Playlist {name} saved")),
            set_preset: None,
            clear_preset: None,
            // the editor is clean only once the row says so
            editor: Some(EditorAfter {
                saved: Some((rules, sort, limit)),
                name: None,
                id: None,
            }),
            undo: None,
        }
    }));
}

/// "Save as playlist" (Presets.save-as-playlist and the filter pane): the name first.
pub fn playlist_ask_new(h: &mut dyn OrgHost, from_filter: bool) {
    let (rules, sort) = if from_filter {
        (
            org_rule::to_text(&h.org().filter),
            crate::engine::sort(h).to_json(),
        )
    } else {
        (org_rule::EMPTY.to_string(), String::new())
    };
    h.org().new_playlist = Some(NewPlaylist {
        rules,
        sort,
        from_filter,
    });
    h.open_entry(EntrySpec {
        owner: OWNER_PLAYLIST_NEW.into(),
        title: "New smart playlist".into(),
        value: String::new(),
        max_length: lco_state::names::NAME_MAX_CHARS,
    });
}

fn playlist_create_commit(h: &mut dyn OrgHost, value: &str) -> bool {
    if let Some(e) = playlist_name_error(h, value, None) {
        h.entry_error(&e);
        return false;
    }
    if h.org().new_playlist.is_none() {
        return true;
    }
    let Some(db) = h.write_state() else {
        // busy: the entry stays open with its name, the playlist on its way stays too
        return false;
    };
    let Some(np) = h.org().new_playlist.take() else {
        return true;
    };
    let name = lco_state::names::normalize_name(value);
    h.write(Box::new(move || {
        // one write: the row is made pinned (a tab), so nothing can be half made
        let r = {
            let db = db.lock().unwrap_or_else(|p| p.into_inner());
            db.create_smart_playlist(&name, &np.rules, &sort_to_store(&np.sort), None, &TAB_NAMES)
                .and_then(|id| Ok((id, db.playlist_stamp(id)?.and_then(|s| s.1))))
        };
        match r {
            Ok((id, created_at)) => OrgWrote {
                result: Ok(format!("Playlist {name} added")),
                set_preset: None,
                clear_preset: None,
                // an editor that had no row yet is this playlist now, and clean (B then asks nothing,
                // a second Save writes the row, not a second one)
                editor: Some(EditorAfter {
                    saved: Some((np.rules.clone(), np.sort.clone(), None)),
                    name: None,
                    id: Some(id),
                }),
                undo: Some((
                    format!("New playlist {name}"),
                    OrgUndoSpec::PlaylistCreate { id, created_at },
                )),
            },
            Err(e) => OrgWrote {
                result: Err(e),
                set_preset: None,
                clear_preset: None,
                editor: None,
                undo: None,
            },
        }
    }));
    true
}

fn playlist_rename_commit(h: &mut dyn OrgHost, id: i64, value: &str) -> bool {
    if let Some(e) = playlist_name_error(h, value, Some(id)) {
        h.entry_error(&e);
        return false;
    }
    let name = lco_state::names::normalize_name(value);
    let Some(db) = h.write_state() else {
        return false;
    };
    h.write(Box::new(move || {
        let (old, r) = {
            let db = db.lock().unwrap_or_else(|p| p.into_inner());
            // the name the Undo brings back is the one the row has now, not a cached list's
            let old = db
                .playlists()
                .ok()
                .and_then(|l| l.into_iter().find(|p| p.id == id))
                .map(|p| p.name)
                .unwrap_or_default();
            (old, db.rename_playlist(id, &name, &TAB_NAMES))
        };
        let undo = (r.is_ok() && !old.is_empty()).then(|| {
            (
                format!("Rename {old}"),
                OrgUndoSpec::Renamed {
                    kind: "playlists".into(),
                    id,
                    old,
                },
            )
        });
        OrgWrote {
            // an editor not yet saved keeps the new name, once the row has it
            editor: r.is_ok().then(|| EditorAfter {
                saved: None,
                name: Some((id, name.clone())),
                id: None,
            }),
            result: r.map(|()| format!("Renamed to {name}")),
            set_preset: None,
            clear_preset: None,
            undo,
        }
    }));
    true
}

// ----- the chain -----

/// `Rules.pick-field(node)`: "" or "root" a new leaf, a leaf's id changes that leaf.
pub fn rules_pick_field(h: &mut dyn OrgHost, node: &str) {
    if !load(h) {
        return;
    }
    let Some(e) = &mut h.org().rules else {
        return;
    };
    let (node_id, parent) = if node.is_empty() || org_rule::is_group(&e.rule, node) {
        (
            None,
            if node.is_empty() {
                "root".to_string()
            } else {
                node.to_string()
            },
        )
    } else {
        let parent = node
            .rsplit_once('.')
            .map(|(p, _)| p.to_string())
            .unwrap_or_else(|| "root".into());
        (Some(node.to_string()), parent)
    };
    let (field, op) = node_id
        .as_deref()
        .and_then(|n| org_rule::node(&e.rule, n))
        .map(|n| {
            let g = |k: &str| n.get(k).and_then(Value::as_str).unwrap_or("").to_string();
            (g("field"), g("op"))
        })
        .unwrap_or_default();
    e.chain = Some(Chain {
        node: node_id,
        parent,
        field: field.clone(),
        op,
        lo: None,
        step: Step::Field,
    });
    let choices = h
        .org()
        .fields
        .as_ref()
        .map(|f| {
            f.rule
                .iter()
                .map(|c| (c.id.clone(), c.label.clone()))
                .collect()
        })
        .unwrap_or_default();
    h.pick(PickSpec {
        owner: OWNER_FIELD.into(),
        title: "Field".into(),
        choices,
        current: field,
    });
}

fn chain(h: &mut dyn OrgHost) -> Option<Chain> {
    h.org().rules.as_ref()?.chain.clone()
}

fn chain_set(h: &mut dyn OrgHost, f: impl FnOnce(&mut Chain)) {
    if let Some(c) = h.org().rules.as_mut().and_then(|e| e.chain.as_mut()) {
        f(c);
    }
}

enum ValueFlow {
    None,
    One,
    Multi,
    Text,
    Number,
    Date,
    Days,
}

fn value_flow(h: &mut dyn OrgHost, c: &Chain) -> ValueFlow {
    let Some(op) = Op::parse(&c.op) else {
        return ValueFlow::None;
    };
    let info = h.org().fields.as_ref().and_then(|f| f.info.get(&c.field));
    let shape = info.map(|i| i.shape).unwrap_or(Shape::Scalar);
    let ty = info.map(|i| i.ty);
    match op {
        Op::IsNull | Op::IsNotNull => ValueFlow::None,
        Op::In | Op::HasAll | Op::HasNone => ValueFlow::Multi,
        Op::Has => ValueFlow::One,
        Op::Contains | Op::StartsWith => ValueFlow::Text,
        Op::AgeGt | Op::AgeLt => ValueFlow::Days,
        _ => match (shape, ty) {
            (_, Some(lco_rules::FieldType::Date)) => ValueFlow::Date,
            (Shape::Bool | Shape::SetId | Shape::SetText, _) => ValueFlow::One,
            (_, Some(lco_rules::FieldType::Enum)) => ValueFlow::One,
            (_, Some(lco_rules::FieldType::Text)) => ValueFlow::Text,
            _ => ValueFlow::Number,
        },
    }
}

/// The choices of a field's values, in a fixed order; empty when the list needs the engine.
fn value_choices(h: &mut dyn OrgHost, field: &str) -> Vec<(String, String)> {
    let o = h.org();
    let info = o.fields.as_ref().and_then(|f| f.info.get(field));
    match field {
        "state.tag" => ordered(&o.names.tags),
        "lutris.category" => {
            let mut live = o.names.categories.clone();
            live.retain(|id, _| !o.names.categories_gone.contains(id));
            ordered(&live)
        }
        "state.status" => {
            let mut v: Vec<(&str, &str, i64)> = o
                .names
                .statuses
                .iter()
                .map(|(k, (l, p))| (k.as_str(), l.as_str(), *p))
                .collect();
            v.sort_by(|a, b| a.2.cmp(&b.2).then(a.0.cmp(b.0)));
            v.into_iter()
                .map(|(k, l, _)| (k.to_string(), l.to_string()))
                .collect()
        }
        _ if info.is_some_and(|i| i.shape == Shape::Bool) => {
            vec![("true".into(), "Yes".into()), ("false".into(), "No".into())]
        }
        _ if info.is_some_and(|i| !i.options.is_empty()) => info
            .map(|i| {
                i.options
                    .iter()
                    .map(|(k, l)| (k.clone(), l.clone()))
                    .collect()
            })
            .unwrap_or_default(),
        _ => match &o.values {
            Some((f, vals)) if f == field => vals
                .iter()
                .filter(|v| !v.unknown)
                .map(|v| (v.value.clone(), v.label.clone()))
                .collect(),
            _ => vec![],
        },
    }
}

fn ordered(m: &std::collections::HashMap<i64, String>) -> Vec<(String, String)> {
    let mut v: Vec<(i64, &str)> = m.iter().map(|(i, n)| (*i, n.as_str())).collect();
    v.sort_by(|a, b| lco_base::natural_cmp(a.1, b.1).then(a.0.cmp(&b.0)));
    v.into_iter()
        .map(|(i, n)| (i.to_string(), n.to_string()))
        .collect()
}

fn open_op(h: &mut dyn OrgHost) {
    let Some(c) = chain(h) else {
        return;
    };
    let ops = h
        .org()
        .fields
        .as_ref()
        .and_then(|f| f.info.get(&c.field))
        .map(|i| i.ops.clone())
        .unwrap_or_default();
    let choices = ops
        .iter()
        .map(|o| {
            (
                o.as_str().to_string(),
                lco_rules::view::op_label(*o).to_string(),
            )
        })
        .collect();
    h.pick(PickSpec {
        owner: OWNER_OP.into(),
        title: "Operator".into(),
        choices,
        current: c.op,
    });
}

fn open_value(h: &mut dyn OrgHost) {
    let Some(c) = chain(h) else {
        return;
    };
    let flow = value_flow(h, &c);
    match flow {
        ValueFlow::None => finish(h, None),
        ValueFlow::One | ValueFlow::Multi => {
            let choices = value_choices(h, &c.field);
            if choices.is_empty() {
                // a list the engine would fill: the value is typed
                open_value_entry(h, &c, false);
            } else {
                h.pick(PickSpec {
                    owner: OWNER_VALUE.into(),
                    title: "Value".into(),
                    choices,
                    current: String::new(),
                });
            }
        }
        _ => open_value_entry(h, &c, false),
    }
}

fn open_value_entry(h: &mut dyn OrgHost, c: &Chain, hi: bool) {
    let label = h
        .org()
        .fields
        .as_ref()
        .and_then(|f| f.info.get(&c.field))
        .map(|i| i.label.clone())
        .unwrap_or_else(|| c.field.clone());
    let title = if c.op == "between" {
        format!("{label}: {}", if hi { "to" } else { "from" })
    } else {
        label
    };
    h.open_entry(EntrySpec {
        owner: if hi { OWNER_VALUE_HI } else { OWNER_VALUE }.into(),
        title,
        value: String::new(),
        max_length: TEXT_MAX,
    });
}

fn finish(h: &mut dyn OrgHost, value: Option<Value>) {
    let Some(e) = &mut h.org().rules else {
        return;
    };
    let Some(c) = e.chain.take() else {
        return;
    };
    let leaf = org_rule::make_leaf(&c.field, &c.op, value);
    match &c.node {
        Some(id) => {
            org_rule::set_node(&mut e.rule, id, leaf);
        }
        None => {
            let _ = org_rule::push_child(&mut e.rule, &c.parent, leaf);
        }
    }
    let t = org_rule::to_text(&e.rule);
    h.event(format!("rule edit {t}"));
    h.close_pick();
    h.rebuild();
}

fn value_error(h: &mut dyn OrgHost, v: &str) -> Result<Value, String> {
    let Some(c) = chain(h) else {
        return Err(String::new());
    };
    let duration = h
        .org()
        .fields
        .as_ref()
        .and_then(|f| f.info.get(&c.field))
        .is_some_and(|i| i.ty == lco_rules::FieldType::Duration);
    match value_flow(h, &c) {
        ValueFlow::Text | ValueFlow::One | ValueFlow::Multi => {
            if v.trim().is_empty() {
                Err("Type a text".into())
            } else if matches!(c.op.as_str(), "contains" | "starts_with") {
                Ok(Value::String(lco_base::fold(v)))
            } else {
                Ok(Value::String(v.to_string()))
            }
        }
        ValueFlow::Days => match lco_rules::parse_number_text(v) {
            Some(n) if n.fract() == 0.0 && (0.0..=36500.0).contains(&n) => {
                Ok(json!({ "days": n as i64 }))
            }
            _ => Err("Type whole days from 0 to 36500".into()),
        },
        ValueFlow::Date => {
            if lco_state::organize::is_partial_date(v.trim()) {
                Ok(Value::String(v.trim().to_string()))
            } else {
                Err("Type a date like 2024-05-31, 2024-05 or 2024".into())
            }
        }
        _ => match lco_rules::parse_number_text(v) {
            Some(n) => Ok(lco_rules::number_json(if duration {
                n * 3600.0
            } else {
                n
            })),
            None => Err("Type a number".into()),
        },
    }
}

/// A value picked from a list: tag and category ids are numbers, a flag is a boolean; the "any of"
/// operators store the one pick as a list.
fn value_of_pick(h: &mut dyn OrgHost, c: &Chain, id: &str) -> Value {
    let info = h.org().fields.as_ref().and_then(|f| f.info.get(&c.field));
    let shape = info.map(|i| i.shape).unwrap_or(Shape::Scalar);
    let one = match shape {
        Shape::Bool => json!(id == "true"),
        Shape::SetId => id
            .parse::<i64>()
            .map(Value::from)
            .unwrap_or_else(|_| Value::String(id.into())),
        _ => Value::String(id.to_string()),
    };
    if matches!(Op::parse(&c.op), Some(Op::In | Op::HasAll | Op::HasNone)) {
        json!([one])
    } else {
        one
    }
}

/// The owners of this module's entries.
pub fn is_rules_owner(owner: &str) -> bool {
    matches!(
        owner,
        OWNER_LIMIT | OWNER_VALUE | OWNER_VALUE_HI | OWNER_PLAYLIST_NEW
    ) || owner.starts_with(OWNER_PLAYLIST_RENAME)
}

/// The live check of an open entry of the editor; false when the owner is not one of these.
pub fn rules_entry_edited(h: &mut dyn OrgHost) -> bool {
    let (owner, v) = h.entry();
    let err = match owner.as_str() {
        OWNER_LIMIT => limit_of(&v).is_none().then(|| LIMIT_ERROR.to_string()),
        OWNER_PLAYLIST_NEW => playlist_name_error(h, &v, None),
        o if o.starts_with(OWNER_PLAYLIST_RENAME) => {
            let id = o[OWNER_PLAYLIST_RENAME.len()..].parse().ok();
            playlist_name_error(h, &v, id)
        }
        OWNER_VALUE | OWNER_VALUE_HI => value_error(h, &v).err(),
        _ => return false,
    };
    h.entry_error(err.as_deref().unwrap_or(""));
    true
}

/// OK on an editor entry: `None` when the owner is not one of these, else whether it may close.
pub fn rules_commit(h: &mut dyn OrgHost, owner: &str, value: &str) -> Option<bool> {
    match owner {
        OWNER_LIMIT => {
            let Some(n) = limit_of(value) else {
                h.entry_error(LIMIT_ERROR);
                return Some(false);
            };
            if load(h) {
                edit(h, |e| e.limit = (n > 0).then_some(n));
            }
            Some(true)
        }
        OWNER_VALUE | OWNER_VALUE_HI => {
            let v = match value_error(h, value) {
                Ok(v) => v,
                Err(e) => {
                    h.entry_error(&e);
                    return Some(false);
                }
            };
            let between = chain(h).is_some_and(|c| c.op == "between");
            if between && owner == OWNER_VALUE {
                chain_set(h, |c| {
                    c.lo = Some(v);
                    c.step = Step::ValueHi;
                });
                if let Some(c) = chain(h) {
                    open_value_entry(h, &c, true);
                }
                return Some(true);
            }
            let value = if between {
                json!([chain(h).and_then(|c| c.lo).unwrap_or(Value::Null), v])
            } else {
                v
            };
            finish(h, Some(value));
            Some(true)
        }
        OWNER_PLAYLIST_NEW => Some(playlist_create_commit(h, value)),
        o if o.starts_with(OWNER_PLAYLIST_RENAME) => {
            let Ok(id) = o[OWNER_PLAYLIST_RENAME.len()..].parse::<i64>() else {
                return Some(true);
            };
            Some(playlist_rename_commit(h, id, value))
        }
        _ => None,
    }
}

/// An entry of the editor was cancelled.
pub fn rules_entry_cancelled(h: &mut dyn OrgHost, owner: &str) {
    if owner == OWNER_VALUE || owner == OWNER_VALUE_HI {
        if let Some(e) = &mut h.org().rules {
            e.chain = None;
        }
    } else if owner == OWNER_PLAYLIST_NEW {
        h.org().new_playlist = None;
    } else if owner == crate::manage::OWNER_FIELD_OPTIONS
        || owner == crate::manage::OWNER_FIELD_NAME
    {
        // B on a step of a new field: nothing of it is kept
        h.org().field_new = None;
    }
}

/// A pick of one of the editor's lists; false when the owner is not one of these.
pub fn rules_picked(h: &mut dyn OrgHost, owner: &str, id: &str) -> bool {
    match owner {
        OWNER_SORT => {
            h.close_pick();
            let sort = if id == "default" {
                String::new()
            } else {
                let desc = Sort::from_key(id).map(|s| s.desc).unwrap_or(false);
                Sort::new(id, desc).to_json()
            };
            if load(h) {
                edit(h, |e| e.sort = sort);
            }
        }
        OWNER_FIELD => {
            chain_set(h, |c| {
                if c.field != id {
                    c.op.clear();
                }
                c.field = id.to_string();
                c.step = Step::Op;
            });
            open_op(h);
        }
        OWNER_OP => {
            chain_set(h, |c| {
                c.op = id.to_string();
                c.step = Step::Value;
            });
            open_value(h);
        }
        OWNER_VALUE => {
            let Some(c) = chain(h) else {
                return true;
            };
            let v = value_of_pick(h, &c, id);
            finish(h, Some(v));
        }
        _ => return false,
    }
    true
}

/// A rule picker or entry ended without a pick (B).
pub fn rules_pick_cancelled(h: &mut dyn OrgHost, owner: &str) {
    if matches!(owner, OWNER_FIELD | OWNER_OP | OWNER_VALUE) {
        if let Some(e) = &mut h.org().rules {
            e.chain = None;
        }
    }
}

/// The undo of an organize write, run on the writer's connection by the host (each host runs this one
/// body, so Undo does the same everywhere).
pub fn run_undo(db: &lco_state::StateDb, spec: &OrgUndoSpec) -> lco_state::Result<String> {
    match spec {
        OrgUndoSpec::Renamed { kind, id, old } => match kind.as_str() {
            "tags" => db.rename_tag(*id, old).map(|_| ()),
            "statuses" => db.rename_status(*id, old),
            "fields" => db.rename_custom_field(*id, old),
            "preset" => db.rename_preset(*id, old),
            "playlists" => db.rename_playlist(*id, old, &TAB_NAMES),
            _ => Ok(()),
        }
        .map(|()| format!("Name {old} is back")),
        OrgUndoSpec::TagCreate { id } => db.delete_tag(*id).map(|_| "Tag removed".to_string()),
        OrgUndoSpec::StatusCreate { id } => {
            db.delete_status(*id).map(|_| "Status removed".to_string())
        }
        OrgUndoSpec::FieldCreate { id } => db
            .delete_custom_field(*id)
            .map(|_| "Field removed".to_string()),
        OrgUndoSpec::PlaylistCreate { id, created_at } => db
            .delete_playlist_made(*id, *created_at)
            .map(|_| "Playlist removed".to_string()),
        OrgUndoSpec::PresetDelete(p) => db
            .undo_delete_preset(p)
            .map(|_| format!("Preset {} is back", p.preset.name)),
        OrgUndoSpec::PresetOverwrite { id, old } => {
            let (r, g, s) = old.to_preset();
            db.update_preset(*id, &r, g.as_deref(), &s)
                .map(|()| "Preset restored".to_string())
        }
    }
}

/// The owners of the one-of lists this crate opens through [`OrgHost::pick`].
pub fn is_pick_owner(owner: &str) -> bool {
    matches!(
        owner,
        OWNER_SORT | OWNER_FIELD | OWNER_OP | OWNER_VALUE | crate::manage::OWNER_FIELD_TYPE
    )
}

/// A pick of any list of this crate; false when the owner is not one of them.
pub fn picked(h: &mut dyn OrgHost, owner: &str, id: &str) -> bool {
    rules_picked(h, owner, id) || crate::manage::manage_picked(h, owner, id)
}

/// A list of this crate ended without a pick (B).
pub fn pick_cancelled(h: &mut dyn OrgHost, owner: &str) {
    rules_pick_cancelled(h, owner);
    if owner == crate::manage::OWNER_FIELD_TYPE {
        h.org().field_new = None;
    }
}
