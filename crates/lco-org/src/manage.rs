//! The tag, status and field managers' calls (`Manage.add`, `Manage.rename`, `Manage.edit`) and the
//! playlist's name rules, behind [`OrgHost`] (E3-5e.4). The Hub keeps its own page code (it also has the
//! row menu, delete, move and options); a host with no row menu (the NXE `Live`) asks for a name instead.

use crate::host::{EntrySpec, OrgHost, OrgUndoSpec, OrgWrote, PickSpec, TAB_NAMES};
use lco_base::CustomKind;
use lco_state::names::{NameError, NameKind, check_name, name_fold, normalize_name};

pub const OWNER_TAG_NEW: &str = "create:tag";
pub const OWNER_STATUS_NEW: &str = "create:status";
pub const OWNER_FIELD_NAME: &str = "create:field-name";
pub const OWNER_FIELD_TYPE: &str = "create:field-type";
pub const OWNER_FIELD_OPTIONS: &str = "field-options";
pub const OWNER_MANAGE_RENAME: &str = "manage-rename:";
/// Options are typed on one line, separated by this (the Hub's entry has one line each).
pub const OPTION_SEP: char = ';';

/// The kinds of a new field's second step: (id, label).
pub const FIELD_KINDS: [(&str, &str); 6] = [
    ("text", "Text"),
    ("number", "Number"),
    ("bool", "Yes or no"),
    ("date", "Date"),
    ("enum", "One of a list"),
    ("multi_enum", "Several of a list"),
];

/// A custom field on its way through the chain: nothing is written until the last step.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldNew {
    pub label: String,
    pub kind: Option<String>,
}

fn kind_of(id: &str) -> Option<CustomKind> {
    Some(match id {
        "text" => CustomKind::Text,
        "number" => CustomKind::Number,
        "bool" => CustomKind::Bool,
        "date" => CustomKind::Date,
        "enum" => CustomKind::Enum,
        "multi_enum" => CustomKind::MultiEnum,
        _ => return None,
    })
}

/// A row id of the page: `tag:<id>`, `status:<id>`, `field:<id>`.
pub fn parse_row(id: &str) -> Option<(&'static str, i64)> {
    let (k, n) = id.split_once(':')?;
    let kind = match k {
        "tag" => "tag",
        "status" => "status",
        "field" => "field",
        _ => return None,
    };
    Some((kind, n.parse().ok()?))
}

/// The label of a row of the page.
pub fn manage_label(h: &mut dyn OrgHost, id: &str) -> Option<String> {
    let (kind, n) = parse_row(id)?;
    let m = &h.org().manage;
    match kind {
        "tag" => m
            .tags
            .iter()
            .find(|(t, _)| t.id == n)
            .map(|(t, _)| t.name.clone()),
        "status" => m
            .statuses
            .iter()
            .find(|(s, _)| s.id == n)
            .map(|(s, _)| s.label.clone()),
        _ => m
            .fields
            .iter()
            .find(|(d, _)| d.id == n)
            .map(|(d, _)| d.label.clone()),
    }
}

/// The kind of the open page (`tags`, `statuses` or `fields` in the route's params), tags if it says
/// nothing else.
fn page_kind(h: &mut dyn OrgHost) -> &'static str {
    match h.place().params.as_str() {
        "statuses" | "status" => "status",
        "fields" | "field" => "field",
        _ => "tag",
    }
}

/// The live check of a name on the organizer pages (D19's five texts, 6.3). `except`: the row renamed.
pub fn manage_name_error(
    h: &mut dyn OrgHost,
    kind: &str,
    raw: &str,
    except: Option<&str>,
) -> Option<String> {
    let nk = match kind {
        "tag" | "tags" => NameKind::Tag,
        "status" | "statuses" => NameKind::Status,
        _ => NameKind::Field,
    };
    let m = &h.org().manage;
    let mut taken: Vec<(String, String)> = Vec::new();
    match nk {
        NameKind::Tag => taken.extend(
            m.tags
                .iter()
                .map(|(t, _)| (format!("tag:{}", t.id), t.name.clone())),
        ),
        NameKind::Status => taken.extend(
            m.statuses
                .iter()
                .map(|(s, _)| (format!("status:{}", s.id), s.label.clone())),
        ),
        _ => taken.extend(
            m.fields
                .iter()
                .map(|(d, _)| (format!("field:{}", d.id), d.label.clone())),
        ),
    }
    let folds: Vec<String> = taken
        .iter()
        .filter(|(id, _)| Some(id.as_str()) != except)
        .map(|(_, n)| name_fold(n))
        .collect();
    match check_name(raw, nk, folds.iter().map(String::as_str), &[]) {
        Ok(_) => None,
        Err(e) => Some(e.text(nk)),
    }
}

/// `Manage.add()`: the name entry of the open page's kind.
pub fn manage_add(h: &mut dyn OrgHost) {
    let (owner, title) = match page_kind(h) {
        "status" => (OWNER_STATUS_NEW, "New status"),
        "field" => (OWNER_FIELD_NAME, "New field"),
        _ => (OWNER_TAG_NEW, "New tag"),
    };
    h.open_entry(EntrySpec {
        owner: owner.into(),
        title: title.into(),
        value: String::new(),
        max_length: lco_state::names::NAME_MAX_CHARS,
    });
}

/// `Manage.rename(id)`: the entry with the row's name.
pub fn manage_rename(h: &mut dyn OrgHost, id: &str) {
    let Some(label) = manage_label(h, id) else {
        h.event(format!("manage rename {id:?}: no such row"));
        return;
    };
    h.open_entry(EntrySpec {
        owner: format!("{OWNER_MANAGE_RENAME}{id}"),
        title: "Rename".into(),
        value: label,
        max_length: lco_state::names::NAME_MAX_CHARS,
    });
}

/// `Manage.edit(id)`: the Hub opens the row's menu; a host with no row menu opens the rename.
pub fn manage_edit(h: &mut dyn OrgHost, id: &str) {
    manage_rename(h, id)
}

/// Is this entry one of the managers' (and the Rules editor's)?
pub fn is_manage_owner(owner: &str) -> bool {
    matches!(
        owner,
        OWNER_TAG_NEW | OWNER_STATUS_NEW | OWNER_FIELD_NAME | OWNER_FIELD_OPTIONS
    ) || owner.starts_with(OWNER_MANAGE_RENAME)
}

/// The live check of an open manager entry; false when the owner is not one of these.
pub fn manage_entry_edited(h: &mut dyn OrgHost) -> bool {
    let (owner, v) = h.entry();
    let err = match owner.as_str() {
        OWNER_TAG_NEW => manage_name_error(h, "tag", &v, None),
        OWNER_STATUS_NEW => manage_name_error(h, "status", &v, None),
        OWNER_FIELD_NAME => manage_name_error(h, "field", &v, None),
        OWNER_FIELD_OPTIONS => lco_state::organize::check_field_options(&options_of(&v))
            .err()
            .map(|e| e.text()),
        o if o.starts_with(OWNER_MANAGE_RENAME) => {
            let id = &o[OWNER_MANAGE_RENAME.len()..];
            let Some((k, _)) = parse_row(id) else {
                return true;
            };
            manage_name_error(h, k, &v, Some(id))
        }
        _ => return false,
    };
    h.entry_error(err.as_deref().unwrap_or(""));
    true
}

fn options_of(v: &str) -> Vec<String> {
    v.split([OPTION_SEP, '\n'])
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect()
}

/// OK on a manager entry: `None` when the owner is not one of these, else whether the entry may close.
pub fn manage_commit(h: &mut dyn OrgHost, owner: &str, value: &str) -> Option<bool> {
    if owner == OWNER_FIELD_OPTIONS {
        let opts = match lco_state::organize::check_field_options(&options_of(value)) {
            Ok(o) => o,
            Err(e) => {
                h.entry_error(&e.text());
                return Some(false);
            }
        };
        if let Some(f) = h.org().field_new.take() {
            field_create(h, f, opts);
        }
        return Some(true);
    }
    let (kind, rename) = if owner == OWNER_TAG_NEW {
        ("tag", None)
    } else if owner == OWNER_STATUS_NEW {
        ("status", None)
    } else if owner == OWNER_FIELD_NAME {
        ("field", None)
    } else if let Some(id) = owner.strip_prefix(OWNER_MANAGE_RENAME) {
        match parse_row(id) {
            Some((k, n)) => (k, Some((id.to_string(), n))),
            None => return Some(true),
        }
    } else {
        return None;
    };
    if let Some(e) = manage_name_error(h, kind, value, rename.as_ref().map(|r| r.0.as_str())) {
        h.entry_error(&e);
        return Some(false);
    }
    let name = normalize_name(value);
    if kind == "field" && rename.is_none() {
        // step 2: the type (nothing is written yet)
        h.org().field_new = Some(FieldNew {
            label: name,
            kind: None,
        });
        h.pick(PickSpec {
            owner: OWNER_FIELD_TYPE.into(),
            title: "Field type".into(),
            choices: FIELD_KINDS
                .iter()
                .map(|(i, l)| (i.to_string(), l.to_string()))
                .collect(),
            current: String::new(),
        });
        return Some(true);
    }
    let Some(db) = h.write_state() else {
        return Some(false);
    };
    match rename {
        Some((_, id)) => {
            let kind_s = match kind {
                "tag" => "tags",
                "status" => "statuses",
                _ => "fields",
            };
            h.write(Box::new(move || {
                let (old, r) =
                    {
                        let db = db.lock().unwrap_or_else(|p| p.into_inner());
                        // the name the Undo brings back is the row's own now, not a cached list's
                        let old =
                            match kind_s {
                                "tags" => db.tags().ok().and_then(|l| {
                                    l.into_iter().find(|t| t.id == id).map(|t| t.name)
                                }),
                                "statuses" => db.statuses().ok().and_then(|l| {
                                    l.into_iter().find(|t| t.id == id).map(|t| t.label)
                                }),
                                _ => db.custom_field_defs().ok().and_then(|l| {
                                    l.into_iter().find(|t| t.id == id).map(|t| t.label)
                                }),
                            }
                            .unwrap_or_default();
                        let r = match kind_s {
                            "tags" => db.rename_tag(id, &name).map(|_| ()),
                            "statuses" => db.rename_status(id, &name),
                            _ => db.rename_custom_field(id, &name),
                        };
                        (old, r)
                    };
                let undo = (r.is_ok() && !old.is_empty()).then(|| {
                    (
                        format!("Rename {old}"),
                        OrgUndoSpec::Renamed {
                            kind: kind_s.into(),
                            id,
                            old,
                        },
                    )
                });
                OrgWrote {
                    result: r.map(|()| format!("Renamed to {name}")),
                    set_preset: None,
                    clear_preset: None,
                    editor: None,
                    undo,
                }
            }));
        }
        None => h.write(Box::new(move || {
            let made = {
                let db = db.lock().unwrap_or_else(|p| p.into_inner());
                if kind == "tag" {
                    db.create_tag(&name, "")
                        .map(|id| (format!("Tag {name} added"), OrgUndoSpec::TagCreate { id }))
                } else {
                    db.create_status(&name).map(|s| {
                        (
                            format!("Status {name} added"),
                            OrgUndoSpec::StatusCreate { id: s.id },
                        )
                    })
                }
            };
            made_wrote(made, &name, kind)
        })),
    }
    Some(true)
}

fn made_wrote(made: lco_state::Result<(String, OrgUndoSpec)>, name: &str, kind: &str) -> OrgWrote {
    match made {
        Ok((text, undo)) => OrgWrote {
            result: Ok(text),
            set_preset: None,
            clear_preset: None,
            editor: None,
            undo: Some((format!("New {kind} {name}"), undo)),
        },
        Err(e) => OrgWrote {
            result: Err(e),
            set_preset: None,
            clear_preset: None,
            editor: None,
            undo: None,
        },
    }
}

/// Step 4: one write.
fn field_create(h: &mut dyn OrgHost, f: FieldNew, options: Vec<String>) {
    let Some(kind) = f.kind.as_deref().and_then(kind_of) else {
        return;
    };
    let Some(db) = h.write_state() else {
        return;
    };
    let label = f.label;
    h.write(Box::new(move || {
        let r = {
            let db = db.lock().unwrap_or_else(|p| p.into_inner());
            db.create_custom_field(&label, kind, &options)
        };
        made_wrote(
            r.map(|d| {
                (
                    format!("Field {label} added"),
                    OrgUndoSpec::FieldCreate { id: d.id },
                )
            }),
            &label,
            "field",
        )
    }));
}

/// A pick of the managers' lists (the new field's type); false when the owner is not one of these.
pub fn manage_picked(h: &mut dyn OrgHost, owner: &str, id: &str) -> bool {
    if owner != OWNER_FIELD_TYPE {
        return false;
    }
    h.close_pick();
    let Some(mut f) = h.org().field_new.take() else {
        return true;
    };
    f.kind = Some(id.to_string());
    if matches!(id, "enum" | "multi_enum") {
        h.org().field_new = Some(f);
        h.open_entry(EntrySpec {
            owner: OWNER_FIELD_OPTIONS.into(),
            title: format!("Options, separated by {OPTION_SEP}"),
            value: String::new(),
            max_length: 400,
        });
        return true;
    }
    field_create(h, f, vec![]);
    true
}

/// The live check of a playlist name (D19; playlists and the tab strip share the names).
pub fn playlist_name_error(h: &mut dyn OrgHost, raw: &str, except: Option<i64>) -> Option<String> {
    let taken: Vec<String> = h
        .org()
        .playlists
        .iter()
        .filter(|(p, _)| Some(p.id) != except)
        .map(|(p, _)| name_fold(&p.name))
        .collect();
    check_name(
        raw,
        NameKind::Playlist,
        taken.iter().map(String::as_str),
        &TAB_NAMES,
    )
    .err()
    .map(|e: NameError| e.text(NameKind::Playlist))
}
