//! The filter panel's calls (phase 4 spec 6.7, 7.1): filter, sort, group and preset handlers.

use crate::engine::{engine_ok, sort, state};
use crate::host::{EntrySpec, OrgAsk, OrgHost, OrgUndoSpec, OrgWrote, PlainChange};
use crate::org::{
    OWNER_FACET_SEARCH, OWNER_PRESET_NEW, OWNER_PRESET_RENAME, legacy_sort, natural_desc,
};
use crate::org_rule;
use crate::panel::field;
use lco_core::sort::SortMode;
use lco_rules::{FilterState, Sort};
use serde_json::Value;

/// The filter changed: the view, the facets and "Modified" follow at once (filters apply live).
pub fn filter_set(h: &mut dyn OrgHost, filter: Value) {
    if filter == h.org().filter {
        return;
    }
    h.org().filter = filter;
    let t = org_rule::to_text(&h.org().filter);
    h.event(format!("filter {t}"));
    h.rebuild();
}

/// `Library.cycle-facet` and the 1.1 `toggle-facet` (two-state, 7.1).
pub fn cycle_facet(h: &mut dyn OrgHost, fld: &str, value: &str, two_state: bool) {
    let (_, shape) = field(h.org(), fld);
    let v = if value.is_empty() {
        None
    } else {
        match org_rule::value_of(shape, value) {
            Some(v) => Some(v),
            None => {
                h.event(format!("cycle-facet {fld} {value:?}: not a value"));
                return;
            }
        }
    };
    let mut s = org_rule::sel_of(&h.org().filter, fld);
    org_rule::cycle(&mut s, v, two_state);
    let f = org_rule::with_sel(&h.org().filter, fld, shape, &s);
    filter_set(h, f);
}

pub fn set_facet_mode(h: &mut dyn OrgHost, fld: &str, mode: &str) {
    let (_, shape) = field(h.org(), fld);
    let mut s = org_rule::sel_of(&h.org().filter, fld);
    s.all_mode = mode == "all";
    let f = org_rule::with_sel(&h.org().filter, fld, shape, &s);
    filter_set(h, f);
}

pub fn set_range(h: &mut dyn OrgHost, fld: &str, lo: f64, hi: f64) {
    let (_, shape) = field(h.org(), fld);
    let mut s = org_rule::sel_of(&h.org().filter, fld);
    s.range = Some((lo.min(hi), hi.max(lo)));
    let f = org_rule::with_sel(&h.org().filter, fld, shape, &s);
    filter_set(h, f);
}

pub fn clear_facet(h: &mut dyn OrgHost, fld: &str) {
    let f = org_rule::without_facet(&h.org().filter, fld);
    filter_set(h, f);
}

pub fn remove_chip(h: &mut dyn OrgHost, id: &str) {
    let f = org_rule::without_chip(&h.org().filter, id);
    filter_set(h, f);
}

/// `library.clear-filters` (the `empty` zone's A when the filter left nothing): the filter only.
pub fn clear_filters(h: &mut dyn OrgHost) {
    filter_set(h, org_rule::parse(org_rule::EMPTY));
}

/// `Library.search-facet(field)`: a text entry whose text narrows that facet's values.
pub fn search_facet(h: &mut dyn OrgHost, fld: &str) {
    let text = h
        .org()
        .facet_search
        .as_ref()
        .filter(|(f, _)| f == fld)
        .map(|(_, t)| t.clone())
        .unwrap_or_default();
    let (label, _) = field(h.org(), fld);
    h.open_entry(EntrySpec {
        owner: format!("{OWNER_FACET_SEARCH}{fld}"),
        title: format!("Search {label}"),
        value: text,
        max_length: 60,
    });
}

/// The text of a facet search changed (live) or was committed.
pub fn facet_search_text(h: &mut dyn OrgHost, fld: &str, text: &str) {
    h.org().facet_search = if text.trim().is_empty() {
        None
    } else {
        Some((fld.to_string(), text.trim().to_string()))
    };
    h.rebuild();
}

/// `Library.set-sort(id)` (the Sort pane, X): a phase 3 key or a registry field.
pub fn set_sort(h: &mut dyn OrgHost, id: &str) {
    let legacy = match id {
        "name" => Some(SortMode::Name),
        "last_played" | "recent" => Some(SortMode::LastPlayed),
        "playtime" => Some(SortMode::Playtime),
        _ => legacy_sort(id),
    };
    let desc_now = h.library_ref().sort_desc;
    match legacy {
        Some(m) => {
            h.org().sort = None;
            // the direction the user set stays (the panel's row), in the mode's terms
            let natural = Sort::from_key(m.key()).map(|s| s.desc).unwrap_or(false);
            let desc = engine_ok(h) && natural != desc_now;
            h.set_plain(PlainChange::Mode {
                key: m.key().into(),
                desc,
                save: true,
            });
        }
        None if engine_ok(h) => {
            h.org().sort = Some(Sort::new(id, desc_now));
        }
        None => {
            h.event(format!("set-sort {id:?}: no engine"));
            return;
        }
    }
    h.rebuild();
}

/// The direction row of the Sort pane.
pub fn toggle_sort_dir(h: &mut dyn OrgHost) {
    match &mut h.org().sort {
        Some(s) => s.desc = !s.desc,
        None => {
            let d = h.plain().desc;
            h.set_plain(PlainChange::Desc(!d));
        }
    }
    h.rebuild();
}

/// X (5.7): Name, Last played, Playtime, Installed on, keeping the direction; from any other
/// field, Name ascending. With no engine, the phase 3 cycle of three.
pub fn cycle_sort(h: &mut dyn OrgHost) {
    if !engine_ok(h) {
        let p = h.plain();
        h.set_plain(PlainChange::Mode {
            key: SortMode::from_key(&p.library_sort).next().key().into(),
            desc: p.desc,
            save: true,
        });
        h.rebuild();
        return;
    }
    // "keeping the direction" is the user's reversal of a mode's own direction (the phase 3
    // `sort_desc`): Last played and Playtime stay newest and most first unless reversed
    let cur = sort(h);
    let in_cycle = matches!(
        cur.field.as_str(),
        "core.name" | "play.last_played" | "play.total_seconds" | "core.installed_at"
    );
    let reversed = in_cycle && cur.desc != natural_desc(&cur.field);
    let next = cur.next_x();
    match legacy_sort(next.field.as_str()) {
        Some(m) => {
            h.org().sort = None;
            h.set_plain(PlainChange::Mode {
                key: m.key().into(),
                desc: reversed,
                save: true,
            });
        }
        None => {
            let desc = natural_desc(&next.field) != reversed;
            h.org().sort = Some(Sort::new(&next.field, desc));
        }
    }
    h.rebuild();
}

/// `Library.set-group(id)`: a registry field, or "none". With no engine, the phase 3 modes.
pub fn set_group(h: &mut dyn OrgHost, group: &str) -> bool {
    if !engine_ok(h) {
        return false;
    }
    h.set_plain(PlainChange::ClearGroup);
    let o = h.org();
    o.group = if group == "none" {
        String::new()
    } else {
        group.to_string()
    };
    o.section.clear();
    h.rebuild();
    true
}

/// `Library.toggle-group(section)`: A on a header collapses or expands it (6.8), per view.
pub fn toggle_group(h: &mut dyn OrgHost, section: &str) {
    let view = h.library_ref().view_id.clone();
    let set = h.org().collapsed.entry(view).or_default();
    if !set.remove(section) {
        set.insert(section.to_string());
    }
    h.rebuild();
}

// ----- presets (6.7) -----

fn preset_of(h: &mut dyn OrgHost, id: &str) -> Option<lco_state::organize::Preset> {
    let i = id.parse::<i64>().ok()?;
    h.org()
        .presets
        .iter()
        .find(|(p, _)| p.id == i)
        .map(|(p, _)| p.clone())
}

/// `Presets.apply(id)`: filter, group and sort together; the tab stays (D13).
pub fn apply_preset(h: &mut dyn OrgHost, id: &str) {
    let Some(p) = preset_of(h, id) else {
        h.event(format!("apply preset {id:?}: no such preset"));
        return;
    };
    let st = FilterState::from_preset(&p.rules, p.group_by.as_deref(), &p.sort);
    set_state(h, &st);
    h.org().preset = Some((p.id, st));
    h.event(format!("preset applied {}", p.id));
    h.rebuild();
}

/// Put a filter state in place (a preset, an Undo).
pub fn set_state(h: &mut dyn OrgHost, st: &FilterState) {
    {
        let o = h.org();
        o.filter = org_rule::parse(&st.rules);
        o.group = st.group_by.clone().unwrap_or_default();
    }
    h.set_plain(PlainChange::ClearGroup);
    match legacy_sort(st.sort.field.as_str()) {
        Some(m) => {
            h.org().sort = None;
            let natural = Sort::from_key(m.key()).map(|s| s.desc).unwrap_or(false);
            h.set_plain(PlainChange::Mode {
                key: m.key().into(),
                desc: natural != st.sort.desc,
                save: false,
            });
        }
        None => h.org().sort = Some(st.sort.clone()),
    }
}

/// The live check of a preset name (6.3's five texts, D19): the taken names are the other
/// presets', compared by fold (`check_name` takes folds, as lco-state passes them).
pub fn preset_name_error(h: &dyn OrgHost, raw: &str, except: Option<i64>) -> Option<String> {
    let taken: Vec<String> = h
        .org_ref()
        .presets
        .iter()
        .filter(|(p, _)| Some(p.id) != except)
        .map(|(p, _)| lco_state::names::name_fold(&p.name))
        .collect();
    let taken = taken.iter().map(String::as_str);
    lco_state::names::check_name(raw, lco_state::names::NameKind::Preset, taken, &[])
        .err()
        .map(|e| e.text(lco_state::names::NameKind::Preset))
}

/// `Presets.save-new()`: the name entry, "My filter" to start with.
pub fn ask_new_preset(h: &mut dyn OrgHost) {
    h.open_entry(EntrySpec {
        owner: OWNER_PRESET_NEW.into(),
        title: "Preset name".into(),
        value: "My filter".into(),
        max_length: lco_state::names::NAME_MAX_CHARS,
    });
    entry_edited(h);
}

/// `Presets.rename(id)`: the name entry, prefilled.
pub fn ask_rename_preset(h: &mut dyn OrgHost, id: &str) {
    let Some(p) = preset_of(h, id) else {
        return;
    };
    h.open_entry(EntrySpec {
        owner: format!("{OWNER_PRESET_RENAME}{}", p.id),
        title: "Rename preset".into(),
        value: p.name,
        max_length: lco_state::names::NAME_MAX_CHARS,
    });
}

/// The live error of an organizer name entry (presets here; tags, statuses, fields and
/// playlists in their modules).
pub fn entry_edited(h: &mut dyn OrgHost) {
    let (owner, v) = h.entry();
    let err = if owner == OWNER_PRESET_NEW {
        preset_name_error(h, &v, None)
    } else if let Some(id) = owner.strip_prefix(OWNER_PRESET_RENAME) {
        preset_name_error(h, &v, id.parse().ok())
    } else if let Some(f) = owner.strip_prefix(OWNER_FACET_SEARCH) {
        let f = f.to_string();
        facet_search_text(h, &f, &v);
        None
    } else {
        return h.manage_entry_edited();
    };
    h.entry_error(err.as_deref().unwrap_or(""));
}

/// OK on a preset name entry. True when the entry may close.
pub fn preset_commit(h: &mut dyn OrgHost, owner: &str, value: &str) -> bool {
    let except = owner
        .strip_prefix(OWNER_PRESET_RENAME)
        .and_then(|i| i.parse::<i64>().ok());
    if let Some(e) = preset_name_error(h, value, except) {
        h.entry_error(&e);
        return false;
    }
    let Some(db) = h.write_state() else {
        return true;
    };
    let name = lco_state::names::normalize_name(value);
    match except {
        Some(id) => {
            h.write(Box::new(move || {
                let r = {
                    let db = db.lock().unwrap_or_else(|p| p.into_inner());
                    db.rename_preset(id, &name)
                };
                OrgWrote {
                    result: r.map(|()| format!("Preset renamed to {name}")),
                    set_preset: None,
                    clear_preset: None,
                    editor: None,
                    undo: None,
                }
            }));
        }
        None => {
            let st = state(h);
            h.write(Box::new(move || {
                let (rules, group, sort) = st.to_preset();
                let r = {
                    let db = db.lock().unwrap_or_else(|p| p.into_inner());
                    db.save_preset(&name, &rules, group.as_deref(), &sort)
                };
                OrgWrote {
                    set_preset: r.as_ref().ok().map(|id| (*id, st.clone())),
                    result: r.map(|_| format!("Preset {name} saved")),
                    clear_preset: None,
                    editor: None,
                    undo: None,
                }
            }));
        }
    }
    true
}

/// `Presets.overwrite(id)` ("Save changes to <preset>"): one write under the same id and name,
/// the marker clears, a toast with Undo (6.7).
pub fn overwrite_preset(h: &mut dyn OrgHost, id: &str) {
    let Some(p) = preset_of(h, id) else {
        return;
    };
    if h.org().preset.as_ref().map(|(i, _)| *i) != Some(p.id) {
        h.event("overwrite: not the active preset".into());
        return;
    }
    let Some(db) = h.write_state() else {
        return;
    };
    let st = state(h);
    let old = FilterState::from_preset(&p.rules, p.group_by.as_deref(), &p.sort);
    let name = p.name.clone();
    let pid = p.id;
    h.write(Box::new(move || {
        let (rules, group, sort) = st.to_preset();
        let r = {
            let db = db.lock().unwrap_or_else(|p| p.into_inner());
            db.update_preset(pid, &rules, group.as_deref(), &sort)
        };
        OrgWrote {
            set_preset: r.is_ok().then_some((pid, st)),
            result: r.map(|()| format!("Preset {name} saved")),
            clear_preset: None,
            editor: None,
            undo: Some((
                format!("Save {name}"),
                OrgUndoSpec::PresetOverwrite { id: pid, old },
            )),
        }
    }));
}

/// `Presets.delete(id)`: the app's confirmation window first (D34).
pub fn ask_delete_preset(h: &mut dyn OrgHost, id: &str) {
    let Some(p) = preset_of(h, id) else {
        return;
    };
    h.ask(OrgAsk::PresetDelete {
        id: p.id,
        title: format!("Delete preset {}?", p.name),
        body: "The games stay as they are; only the saved filter goes.".into(),
        allow: "Delete".into(),
        name: p.name,
    });
}

/// A confirmed preset delete: the write, then the 10 s Undo; the focus of the Presets section
/// stays at its index (6.0).
pub fn delete_preset(h: &mut dyn OrgHost, id: i64, name: String) {
    let Some(db) = h.write_state() else {
        return;
    };
    h.write(Box::new(move || {
        let r = {
            let db = db.lock().unwrap_or_else(|p| p.into_inner());
            db.delete_preset(id)
        };
        match r {
            Ok(undo) => OrgWrote {
                result: Ok(format!("Preset {name} deleted")),
                set_preset: None,
                clear_preset: Some(id),
                editor: None,
                undo: Some((
                    format!("Delete {name}"),
                    OrgUndoSpec::PresetDelete(Box::new(undo)),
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
}

/// A write job ended (UI thread): the plain data it made goes in, then the host shows it.
pub fn wrote(h: &mut dyn OrgHost, w: OrgWrote) {
    if let Some(p) = w.set_preset {
        h.org().preset = Some(p);
    }
    if let Some(id) = w.clear_preset
        && h.org().preset.as_ref().is_some_and(|(i, _)| *i == id)
    {
        h.org().preset = None;
    }
    if w.result.is_ok()
        && let Some(after) = w.editor
        && let Some(ed) = &mut h.org().rules
    {
        if let Some(s) = after.saved {
            ed.saved = s;
            ed.damaged = false;
        }
        if let Some(id) = after.id
            && ed.id.is_none()
        {
            ed.id = Some(id);
        }
        if let Some((id, name)) = after.name
            && ed.id == Some(id)
        {
            ed.name = name;
        }
    }
    h.written(w.result, w.undo);
}
