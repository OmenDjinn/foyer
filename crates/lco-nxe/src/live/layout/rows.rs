//! What the controller layout page used to work out from its rows (theme API 1.21): the gear menu of a row, the pad and keyboard picker's
//! kinds of choices, the note of a shared layout, the sign before each page, and the ring of a menu preview. The rules are the ones the
//! theme's `layout.slint` and `target-picker.slint` had (commit 6c794383); the theme now only draws what comes out of here.

use lco_core::ui_words::tr;

/// The places of the pad that the picker offers, in the order of `Choice.slot`.
const PAD_NAMES: [&str; 16] = [
    "a", "b", "x", "y", "lb", "rb", "lt", "rt", "up", "down", "left", "right", "ls", "rs", "back",
    "start",
];

/// `FormRow.gear` and `FormRow.actions`: whether a row has a gear menu, and its entries as (id for `Forms.activate`, label).
/// A set or layer row has New, Rename and Delete; a button row that has "Does nothing" in its list keeps only that (its
/// list has "Default"); any other row has "Reset to default".
pub(in crate::live) fn gear(
    id: &str,
    kind: &str,
    enabled: bool,
    inherited: bool,
    has_none: bool,
) -> Vec<(String, String)> {
    let has = enabled
        && !inherited
        && id != "lay:player"
        && id != "lay:own"
        && !id.starts_with("vm:")
        && id != "lay:g:btn"
        && !id.ends_with(":dead")
        && !id.ends_with(":speed")
        && matches!(kind, "choice" | "slider" | "toggle");
    if !has {
        return Vec::new();
    }
    let entry = |suffix: &str, label: &str| (format!("{id}:{suffix}"), tr(label));
    if id == "lay:set" || id == "lay:layer" {
        vec![
            entry("new", "New..."),
            entry("rename", "Rename..."),
            entry("delete", "Delete..."),
        ]
    } else if id.starts_with("lay:b:") && has_none {
        vec![entry("none", "Does nothing")]
    } else {
        vec![entry("reset", "Reset to default")]
    }
}

/// An id that `gear` made for the entries "Does nothing" and "Reset to default": the row it is for, and which one.
pub(in crate::live) fn gear_split(id: &str) -> Option<(&str, bool)> {
    id.strip_suffix(":none")
        .map(|r| (r, true))
        .or_else(|| id.strip_suffix(":reset").map(|r| (r, false)))
}

/// `FormRow.picker`: a button's row, or a key row of a menu slice, is picked on the pad and keyboard picker.
pub(in crate::live) fn picker(id: &str) -> bool {
    id.starts_with("lay:b:") || (id.starts_with("vm:e:") && id.contains(":k:"))
}

/// `FormRow.together`: a pad button's row can hold a chord.
pub(in crate::live) fn together(id: &str) -> bool {
    id.starts_with("lay:b:")
}

/// `FormRow.own`: the button of a pad button's row, as a choice id.
pub(in crate::live) fn own(id: &str) -> String {
    id.strip_prefix("lay:b:")
        .map_or(String::new(), |b| format!("pad:{b}"))
}

/// What the picker needs of a row's choices.
#[derive(Debug, PartialEq, Eq, Default)]
pub(in crate::live) struct Pick {
    /// `Choice.group` and `Choice.slot` of each choice
    pub kinds: Vec<(&'static str, i32)>,
    pub plain_count: i32,
    pub pad_mask: i32,
    pub plain_at: i32,
}

/// `Choice.group` and `Choice.slot` of every choice, with `FormRow.plain-count`, `pad-mask` and `plain-at`. The choices come in one order:
/// the plain ones first, then "pad:", "mouse:", "key:" and "chord:" ids.
pub(in crate::live) fn pick(own: &str, ids: &[&str], selected: i64) -> Pick {
    let mut p = Pick {
        plain_at: -1,
        ..Pick::default()
    };
    for (k, id) in ids.iter().enumerate() {
        let kind = if !own.is_empty() && *id == own {
            ("plain", p.plain_count)
        } else if id.starts_with("pad:") {
            let at = PAD_NAMES
                .iter()
                .position(|n| id["pad:".len()..] == **n)
                .map_or(-1, |i| i as i32);
            if at >= 0 {
                p.pad_mask |= 1 << at;
            }
            ("pad", at)
        } else if id.starts_with("mouse:") {
            ("mouse", -1)
        } else if id.starts_with("key:") {
            ("key", -1)
        } else if id.starts_with("chord:") {
            ("chord", -1)
        } else {
            ("plain", p.plain_count)
        };
        if kind.0 == "plain" {
            if k as i64 == selected {
                p.plain_at = p.plain_count;
            }
            p.plain_count += 1;
        }
        p.kinds.push(kind);
    }
    p
}

/// `Form.page-glyphs` of a layout form: the sign before each page of the layout.
pub(in crate::live) fn page_glyph(page_id: &str) -> &'static str {
    if page_id.ends_with("layout") {
        "settings"
    } else if page_id.ends_with("gyro") {
        "motion"
    } else {
        "pad"
    }
}

/// `Form.note`: the rows of a layout that is not the person's own all carry one badge; it is said once. `rows` are (kind, inherited, badge).
pub(in crate::live) fn note(form_id: &str, rows: &[(&str, bool, &str)]) -> String {
    let first = usize::from(rows.len() > 1 && rows[0].0 == "section");
    match rows.get(first) {
        Some((_, true, badge)) => {
            let mut n = badge.to_string();
            if form_id.starts_with("properties:") {
                n.push_str(". ");
                n.push_str(&tr("Turn on Own layout to change it."));
            }
            n
        }
        _ => String::new(),
    }
}

/// `Form.ring`: the labels of the menu preview's slices (a ring of 2 to 12: the first 12 of more), else none.
pub(in crate::live) fn ring(labels: &[String]) -> Vec<String> {
    if labels.len() >= 2 {
        labels.iter().take(12).cloned().collect()
    } else {
        Vec::new()
    }
}

/// `FormRow.opens` of a row of the controller layout page: "preview" = A shows the choices of the menu preview as a ring (no host
/// call), "rows" = A leaves a virtual menu, adds one or opens one and another list of rows takes the place (the cursor starts on
/// its first row); "" = the rest (the row's `opens` by kind stays). Old layout.slint `act()`: a button `vm:preview`, and a button
/// `vm:back`, `vm:new` or `vm:open:<n>`.
pub(in crate::live) fn opens(id: &str, kind: &str) -> Option<&'static str> {
    if kind != "button" {
        return None;
    }
    match id {
        "vm:preview" => Some("preview"),
        "vm:back" | "vm:new" => Some("rows"),
        _ if id.starts_with("vm:open:") => Some("rows"),
        _ => None,
    }
}

/// `Form.up`: the row that B activates to go up one level: "vm:back" while a virtual menu is open (its first row is "vm:back"), else "".
/// Old layout.slint `back`: `rows[0].id == "vm:back"`.
pub(in crate::live) fn up(first_row_id: Option<&str>) -> &'static str {
    match first_row_id {
        Some("vm:back") => "vm:back",
        _ => "",
    }
}
