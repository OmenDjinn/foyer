//! The filter panel's view model (phase 4 spec 6.7, 6.8): what `Library.sorts`, `group-modes`,
//! `facets`, `filters`, the empty state and `Presets` show, filled after the host's own fill of
//! its list. With no engine the host's fill stays.

use crate::engine::{active, engine_ok, playlist_of_view, state};
use crate::host::OrgHost;
use crate::org::{Org, library_family};
use crate::org_rule::{self, Shape, Tri};
use lco_api::mirror::{Choice, Facet, FacetValue, FilterChip, Preset};
use lco_core::sort::SortMode;
use lco_rules::Sort;
use serde_json::Value;

/// Fill what the filter panel, the grouping and the presets show (after the phase 3 fill of
/// `rebuild`; with no engine that fill stays).
pub fn fill(h: &mut dyn OrgHost) {
    // the filter leaves with the Library family (6.5): one toast with Undo
    let place = h.place();
    if place.route != h.org_ref().last_route {
        let was = std::mem::replace(&mut h.org().last_route, place.route.clone());
        if !was.is_empty() && !library_family(&place.route, &place.params) {
            h.left_family();
        }
    }
    let engine = engine_ok(h);
    let fields = h.org_ref().fields.clone();
    let plain = h.plain();
    if engine && let Some(f) = &fields {
        // Sort (6.7): the fields with a known value, the current one checked
        let (org_sort, group) = {
            let o = h.org_ref();
            (o.sort.clone(), o.group.clone())
        };
        let natural = Sort::from_key(SortMode::from_key(&plain.library_sort).key());
        let cur = match &org_sort {
            Some(s) => s.field.clone(),
            None => natural.clone().map(|s| s.field).unwrap_or_default(),
        };
        let sorts: Vec<Choice> = f
            .sort
            .iter()
            .map(|c| Choice {
                checked: c.id == cur,
                detail: c.ns.group_label().into(),
                ..Choice::new(&c.id, &c.label)
            })
            .collect();
        let sort_label = f
            .sort
            .iter()
            .find(|c| c.id == cur)
            .map(|c| c.label.clone())
            .unwrap_or_default();
        let sort_desc = org_sort
            .as_ref()
            .map(|s| s.desc)
            .unwrap_or_else(|| natural.as_ref().map(|s| s.desc).unwrap_or(false) != plain.desc);
        // Group (6.8): None first, then the groupable fields with a value
        let gsel = if group.is_empty() {
            "none".to_string()
        } else {
            group.clone()
        };
        let mut modes = vec![Choice {
            checked: gsel == "none",
            ..Choice::new("none", "None")
        }];
        modes.extend(f.group.iter().map(|c| Choice {
            checked: c.id == gsel,
            detail: if c.ranges {
                "ranges".into()
            } else {
                String::new()
            },
            ..Choice::new(&c.id, &c.label)
        }));
        let l = h.library();
        l.sorts = sorts;
        l.sort = cur;
        l.sort_label = sort_label;
        l.sort_desc = sort_desc;
        l.group_modes = modes;
        l.group_by = group;
    }
    // the facets of the panel (6.7)
    let (chips, facets) = {
        let o = h.org_ref();
        let chips = chips(o);
        let facets = if engine { facets(o, &chips) } else { vec![] };
        (chips, facets)
    };
    let l = h.library();
    if engine {
        l.facets = facets;
    }
    l.filters = chips;
    // grouping headers (6.8): the sections came with the view (`viewwork::GroupReq`)
    // the empty state of a filtered list (6.0 `empty`, 7.1)
    let is_active = active(h);
    let filtered = is_active && !org_rule::is_empty(&h.org_ref().filter);
    let pl = playlist_of_view(h).is_some();
    // D81, 5.5: an empty playlist or filtered list with a play.* leaf says why Steam games
    // are not in it
    let steam_note = h
        .org_ref()
        .list
        .as_ref()
        .and_then(|o| o.steam_note.clone())
        .unwrap_or_default();
    let l = h.library();
    if l.games.is_empty() && filtered {
        l.empty_reason = "filtered-out".into();
        l.empty_action = "library.clear-filters".into();
        l.empty_note = steam_note;
    } else if l.games.is_empty() && pl {
        l.empty_reason = "playlist-empty".into();
        l.empty_action = String::new();
        l.empty_note = steam_note;
    } else {
        l.empty_action = String::new();
        l.empty_note = String::new();
    }
    if pl {
        l.view_kind = "playlist".into();
    }
    // the Presets section (6.7)
    let cur = state(h);
    let (active_id, dirty, items) = {
        let o = h.org_ref();
        let active_id = o.preset.as_ref().map(|(id, _)| *id);
        let dirty = o
            .preset
            .as_ref()
            .is_some_and(|(_, applied)| cur.is_dirty(applied));
        let items: Vec<Preset> = o
            .presets
            .iter()
            .map(|(p, n)| Preset {
                id: p.id.to_string(),
                name: p.name.clone(),
                summary: summary(o, &p.rules),
                count: n.unwrap_or(0) as i32,
                has_count: n.is_some(),
                builtin: false,
                active: Some(p.id) == active_id,
                count_text: lco_core::ui_words::plain_count_or_dash(
                    n.unwrap_or(0) as i64,
                    n.is_some(),
                ),
            })
            .collect();
        (active_id, dirty, items)
    };
    let pr = h.presets_state();
    pr.items = items;
    pr.active_id = active_id.map(|i| i.to_string()).unwrap_or_default();
    pr.dirty = dirty;
    // 1.21: the name of the active preset
    pr.active_name = lco_core::ui_words::active_preset_name(
        &pr.active_id,
        &pr.items
            .iter()
            .map(|p| (p.id.as_str(), p.name.as_str()))
            .collect::<Vec<_>>(),
    );
    // the section that holds the selection (6.8)
    fill_section(h);
}

/// `Library.selected-section` (6.8): the remembered section when it holds the selection, else
/// the first that does; "" when the view is not grouped.
fn fill_section(h: &mut dyn OrgHost) {
    let remembered = h.org_ref().section.clone();
    let l = h.library();
    if l.groups.is_empty() || !l.has_selected {
        l.selected_section = String::new();
        return;
    }
    let k = l.selected.game.key.clone();
    // positions by key: no section's games are read
    let holds = |id: &str| l.groups.iter().any(|s| s.id == id && s.games.has_key(&k));
    let sec = if !remembered.is_empty() && holds(&remembered) {
        remembered
    } else {
        l.groups
            .iter()
            .find(|s| s.games.has_key(&k))
            .map(|s| s.id.clone())
            .unwrap_or_default()
    };
    l.selected_section = sec;
}

/// A field's label and shape, from the field lists.
pub fn field(o: &Org, field: &str) -> (String, Shape) {
    o.fields
        .as_ref()
        .and_then(|f| f.info.get(field))
        .map(|i| (i.label.clone(), i.shape))
        .unwrap_or_else(|| (field.to_string(), Shape::Scalar))
}

/// The words of one value of a field (a tag's or category's name, a status label).
pub fn value_label(o: &Org, field: &str, v: &Value) -> String {
    let n = &o.names;
    match (field, v.as_i64()) {
        ("state.tag", Some(id)) => n.tags.get(&id).cloned(),
        ("lutris.category", Some(id)) => n.categories.get(&id).cloned(),
        ("state.status", _) => v
            .as_str()
            .and_then(|k| n.statuses.get(k).map(|(l, _)| l.clone())),
        _ => None,
    }
    .or_else(|| {
        let info = o.fields.as_ref()?.info.get(field)?;
        let t = org_rule::text_of(v);
        info.options
            .iter()
            .find(|(k, _)| *k == t)
            .map(|(_, l)| l.clone())
    })
    .unwrap_or_else(|| match v {
        Value::Bool(true) => "Yes".into(),
        Value::Bool(false) => "No".into(),
        v => org_rule::text_of(v),
    })
}

/// One end of a range in the words of its field: a day, hours, else the number (as the filter's own rows say it).
pub fn range_end(o: &Org, field: &str, n: f64) -> String {
    use lco_rules::FieldType as T;
    match o
        .fields
        .as_ref()
        .and_then(|f| f.info.get(field))
        .map(|i| i.ty)
    {
        Some(T::Date) => lco_core::ui_words::short_day_text(n.round() as i64),
        Some(T::Duration) => lco_core::ui_words::hours_text(n.round() as i64),
        _ => org_rule::fmt_num(n),
    }
}

/// The words of a rule, a chip for each of its parts.
fn chips_of(o: &Org, rule: &Value) -> Vec<org_rule::Chip> {
    org_rule::chips(
        rule,
        &|f| field(o, f).0,
        &|f, v| value_label(o, f, v),
        &|f, n| range_end(o, f, n),
    )
}

/// `Library.filters` (5.8): the chips of the filter.
pub fn chips(o: &Org) -> Vec<FilterChip> {
    chips_of(o, &o.filter)
        .into_iter()
        .map(|c| FilterChip {
            id: c.id,
            label: c.label,
            removable: true,
            field: c.field,
            negated: c.negated,
        })
        .collect()
}

/// The one-line summary of a stored rule (a preset row, 6.7).
pub fn summary(o: &Org, rules: &str) -> String {
    let r = org_rule::parse(rules);
    let c = chips_of(o, &r);
    if c.is_empty() {
        "All games".into()
    } else {
        c.into_iter()
            .map(|c| c.label)
            .collect::<Vec<_>>()
            .join("; ")
    }
}

/// `Library.facets` (6.7): the engine's facets with the filter's toggles on them.
pub fn facets(o: &Org, chips: &[FilterChip]) -> Vec<Facet> {
    o.facets
        .iter()
        .map(|f| {
            let (label, shape) = field(o, &f.field);
            let sel = org_rule::sel_of(&o.filter, &f.field);
            let ranged = f.kind == lco_rules::FacetKind::Range;
            let values: Vec<FacetValue> = f
                .values
                .iter()
                .map(|v| {
                    let st = if v.unknown {
                        sel.unknown
                    } else {
                        org_rule::value_of(shape, &v.value)
                            .map(|x| sel.state_of(&x))
                            .unwrap_or_default()
                    };
                    FacetValue {
                        value: v.value.clone(),
                        label: if v.unknown {
                            v.label.clone()
                        } else {
                            org_rule::value_of(shape, &v.value)
                                .map(|x| {
                                    let l = value_label(o, &f.field, &x);
                                    if l == v.value { v.label.clone() } else { l }
                                })
                                .unwrap_or_else(|| v.label.clone())
                        },
                        count: v.count as i32,
                        has_count: true,
                        active: st == Tri::Include,
                        state: st.as_str().into(),
                        unknown: v.unknown,
                        ..Default::default()
                    }
                })
                .collect();
            // 1.21: how many values are chosen, worked out here for every theme
            let chosen_count = lco_core::ui_words::facet_chosen_count(
                ranged,
                chips.iter().any(|c| c.field == f.field.as_str()),
                values.iter().map(|v| (v.state.as_str(), v.active)),
            );
            let (min, max, step) = f
                .range
                .map(|r| (r.min, r.max, r.step))
                .unwrap_or((0.0, 0.0, 1.0));
            let (cmin, cmax) = sel.range.unwrap_or((min, max));
            Facet {
                field: f.field.clone(),
                label,
                kind: match f.kind {
                    lco_rules::FacetKind::Range => "range",
                    lco_rules::FacetKind::Flag => "flag",
                    _ => "values",
                }
                .into(),
                values,
                ranged,
                min: min as f32,
                max: max as f32,
                step: step as f32,
                cur_min: cmin as f32,
                cur_max: cmax as f32,
                mode: if matches!(shape, Shape::SetId | Shape::SetText) {
                    if sel.all_mode { "all" } else { "any" }.into()
                } else {
                    String::new()
                },
                group: o
                    .fields
                    .as_ref()
                    .and_then(|x| x.info.get(&f.field))
                    .map(|i| i.group.clone())
                    .unwrap_or_default(),
                searchable: f.more || f.values.len() > 12,
                chosen_count,
                ..Default::default()
            }
        })
        .collect()
}
