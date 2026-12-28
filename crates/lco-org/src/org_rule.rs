//! The Library's filter as one rule, and the rule editor's tree edits (phase 4 spec 5.1, 5.8, 6.7,
//! 6.10). Pure JSON work, no database and no Slint: the hub keeps the rule text, these functions
//! read and rewrite it, and `lco-rules` compiles it.
//!
//! **The filter (5.8).** The active filter is a rule whose root is an `all` group. Each facet of the
//! filter panel owns the children of that root whose leaves all name its field (a leaf, or a group
//! of leaves on the field), as `lco_rules::without_field` reads them; every other child is a "Custom
//! rule" (a preset made in the rule editor, a playlist rule) and is kept as it is. A facet's toggles
//! are written as: the included values (`in` for a text or enum field, `eq` for a flag, `has` or
//! `has_all` for a set field), the Unknown row (`is_null`) and a range (`between`), joined by `any`
//! when there are more than one (within a facet they are OR, 5.7); the excluded values as one
//! `none` group (`has_none` for a set field) and an excluded Unknown row as `is_not_null`.
//!
//! **The editor (6.10).** A node id is `root` or the child indexes from the root joined by `.`, as
//! `lco_rules::view` names its rows.

use serde_json::{Map, Value, json};

/// The empty filter (matches every listed game).
pub const EMPTY: &str = r#"{"v":1,"all":[]}"#;

/// How a facet's values are stored in a rule (from the field's type in the registry).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// A text or enum field: values are strings, included with `in`.
    Scalar,
    /// A flag: `true` or `false`, included with `eq`.
    Bool,
    /// A set of ids (`state.tag`, `lutris.category`): values are numbers.
    SetId,
    /// A set of texts (a custom `multi_enum`): values are strings.
    SetText,
    /// A number, duration, rating or date: a range (`between`) and the Unknown row only.
    Range,
}

impl Shape {
    fn is_set(self) -> bool {
        matches!(self, Shape::SetId | Shape::SetText)
    }
}

/// The three states of a value row and of the Unknown row (6.7: off, include, exclude).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Tri {
    #[default]
    Off,
    Include,
    Exclude,
}

impl Tri {
    /// `FacetValue.state` (7.1).
    pub fn as_str(self) -> &'static str {
        match self {
            Tri::Off => "off",
            Tri::Include => "include",
            Tri::Exclude => "exclude",
        }
    }
}

/// What one facet selects, read back from the rule.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sel {
    pub inc: Vec<Value>,
    pub exc: Vec<Value>,
    pub unknown: Tri,
    pub range: Option<(f64, f64)>,
    /// a set facet's mode: `has_all` instead of any of `has` (`Library.set-facet-mode`)
    pub all_mode: bool,
}

impl Sel {
    /// The state of one value row.
    pub fn state_of(&self, v: &Value) -> Tri {
        if self.inc.iter().any(|x| same(x, v)) {
            Tri::Include
        } else if self.exc.iter().any(|x| same(x, v)) {
            Tri::Exclude
        } else {
            Tri::Off
        }
    }
}

/// Two rule values are the same value (a number stored as 3 or 3.0 is one id).
fn same(a: &Value, b: &Value) -> bool {
    match (a.as_f64(), b.as_f64()) {
        (Some(x), Some(y)) => x == y,
        _ => a == b,
    }
}

/// The JSON value a facet row's text stands for (`FacetValue.value`, 7.1): an id for a set of ids,
/// a bool for a flag, the text otherwise. `None` for a text that is not one (a stale call).
pub fn value_of(shape: Shape, text: &str) -> Option<Value> {
    match shape {
        Shape::SetId => text.parse::<i64>().ok().map(Value::from),
        Shape::Bool => match text {
            "true" | "1" => Some(Value::Bool(true)),
            "false" | "0" => Some(Value::Bool(false)),
            _ => None,
        },
        Shape::Range => None,
        Shape::Scalar | Shape::SetText => (!text.is_empty()).then(|| Value::String(text.into())),
    }
}

/// The text of a rule value, as a facet row names it.
pub fn text_of(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n
            .as_i64()
            .map(|i| i.to_string())
            .unwrap_or_else(|| n.to_string()),
        Value::Bool(b) => b.to_string(),
        other => other.to_string(),
    }
}

/// Parse a stored rule; anything that is not a JSON object is the empty filter.
pub fn parse(rule: &str) -> Value {
    match serde_json::from_str::<Value>(rule) {
        Ok(v @ Value::Object(_)) => v,
        _ => serde_json::from_str(EMPTY).expect("EMPTY is JSON"),
    }
}

/// The text of a rule (compact, keys as written).
pub fn to_text(v: &Value) -> String {
    serde_json::to_string(v).unwrap_or_else(|_| EMPTY.into())
}

/// The children of the root `all` group, or `None` when the root is another group (then the
/// whole rule is one "Custom rule").
fn root_all(v: &Value) -> Option<&Vec<Value>> {
    v.get("all").and_then(Value::as_array)
}

/// The mode and children of a group node.
fn group_of(n: &Value) -> Option<(&'static str, &Vec<Value>)> {
    for m in ["all", "any", "none"] {
        if let Some(c) = n.get(m).and_then(Value::as_array) {
            return Some((m, c));
        }
    }
    None
}

fn leaf_field(n: &Value) -> Option<&str> {
    n.get("field").and_then(Value::as_str)
}

/// Does this child of the root belong to the facet of `field` (a leaf on it, or a group whose
/// children are all leaves on it; `lco_rules::without_field` reads the same)?
pub fn owned_by(n: &Value, field: &str) -> bool {
    if let Some(f) = leaf_field(n) {
        return f == field;
    }
    match group_of(n) {
        Some((_, c)) => !c.is_empty() && c.iter().all(|x| leaf_field(x) == Some(field)),
        None => false,
    }
}

/// The field a child of the root belongs to, when it belongs to one facet.
fn owner_field(n: &Value) -> Option<String> {
    if let Some(f) = leaf_field(n) {
        return Some(f.to_string());
    }
    let (_, c) = group_of(n)?;
    let f = leaf_field(c.first()?)?;
    owned_by(n, f).then(|| f.to_string())
}

fn take_leaf(l: &Value, s: &mut Sel, negated: bool) {
    let op = l.get("op").and_then(Value::as_str).unwrap_or("");
    let val = l.get("value");
    let list = || -> Vec<Value> {
        match val {
            Some(Value::Array(a)) => a.clone(),
            Some(v) => vec![v.clone()],
            None => vec![],
        }
    };
    let dst = |s: &mut Sel, vals: Vec<Value>, exc: bool| {
        let t = if exc { &mut s.exc } else { &mut s.inc };
        for v in vals {
            if !t.iter().any(|x| same(x, &v)) {
                t.push(v);
            }
        }
    };
    match op {
        "in" | "eq" | "has" => dst(s, list(), negated),
        "has_all" => {
            s.all_mode = true;
            dst(s, list(), negated)
        }
        "has_none" => dst(s, list(), !negated),
        "is_null" => s.unknown = if negated { Tri::Exclude } else { Tri::Include },
        "is_not_null" => s.unknown = if negated { Tri::Include } else { Tri::Exclude },
        "between" => {
            let l = list();
            if let (Some(a), Some(b)) = (
                l.first().and_then(Value::as_f64),
                l.get(1).and_then(Value::as_f64),
            ) {
                s.range = Some((a, b));
            }
        }
        _ => {}
    }
}

/// What the facet of `field` selects in `rule`.
pub fn sel_of(rule: &Value, field: &str) -> Sel {
    let mut s = Sel::default();
    let Some(kids) = root_all(rule) else {
        return s;
    };
    for n in kids.iter().filter(|n| owned_by(n, field)) {
        if leaf_field(n).is_some() {
            take_leaf(n, &mut s, false);
        } else if let Some((m, c)) = group_of(n) {
            for l in c {
                take_leaf(l, &mut s, m == "none");
            }
        }
    }
    s
}

fn leaf(field: &str, op: &str, value: Option<Value>) -> Value {
    let mut m = Map::new();
    m.insert("field".into(), field.into());
    m.insert("op".into(), op.into());
    if let Some(v) = value {
        m.insert("value".into(), v);
    }
    Value::Object(m)
}

/// The children that write `s` for the facet of `field` (in this order: includes, excludes,
/// the excluded Unknown row).
pub fn encode(field: &str, shape: Shape, s: &Sel) -> Vec<Value> {
    let mut out = Vec::new();
    let mut parts = Vec::new();
    if !s.inc.is_empty() {
        match shape {
            Shape::Scalar => parts.push(leaf(field, "in", Some(Value::Array(s.inc.clone())))),
            Shape::Bool | Shape::Range => {
                for v in &s.inc {
                    parts.push(leaf(field, "eq", Some(v.clone())));
                }
            }
            Shape::SetId | Shape::SetText if s.all_mode => {
                parts.push(leaf(field, "has_all", Some(Value::Array(s.inc.clone()))))
            }
            Shape::SetId | Shape::SetText => {
                for v in &s.inc {
                    parts.push(leaf(field, "has", Some(v.clone())));
                }
            }
        }
    }
    if s.unknown == Tri::Include {
        parts.push(leaf(field, "is_null", None));
    }
    if let Some((a, b)) = s.range {
        parts.push(leaf(
            field,
            "between",
            Some(json!([
                lco_rules::number_json(a),
                lco_rules::number_json(b)
            ])),
        ));
    }
    match parts.len() {
        0 => {}
        1 => out.push(parts.remove(0)),
        _ => out.push(json!({ "any": parts })),
    }
    if !s.exc.is_empty() {
        if shape.is_set() {
            out.push(leaf(field, "has_none", Some(Value::Array(s.exc.clone()))));
        } else if shape == Shape::Scalar {
            out.push(json!({ "none": [leaf(field, "in", Some(Value::Array(s.exc.clone())))] }));
        } else {
            let ls: Vec<Value> = s
                .exc
                .iter()
                .map(|v| leaf(field, "eq", Some(v.clone())))
                .collect();
            out.push(json!({ "none": ls }));
        }
    }
    if s.unknown == Tri::Exclude {
        out.push(leaf(field, "is_not_null", None));
    }
    out
}

/// `rule` with the facet of `field` written as `s` (its old children replaced, in place of the
/// first of them; the others kept in their order). A root that is not an `all` group becomes the
/// first child of a new `all` root, so the facet can be added to it.
pub fn with_sel(rule: &Value, field: &str, shape: Shape, s: &Sel) -> Value {
    let mut kids: Vec<Value> = match root_all(rule) {
        Some(k) => k.clone(),
        None => vec![strip_v(rule)],
    };
    let at = kids.iter().position(|n| owned_by(n, field));
    kids.retain(|n| !owned_by(n, field));
    let new = encode(field, shape, s);
    let at = at.unwrap_or(kids.len()).min(kids.len());
    for (i, n) in new.into_iter().enumerate() {
        kids.insert(at + i, n);
    }
    let mut root = match rule {
        Value::Object(m) if root_all(rule).is_some() => m.clone(),
        _ => Map::new(),
    };
    root.insert("v".into(), 1.into());
    root.insert("all".into(), Value::Array(kids));
    Value::Object(root)
}

fn strip_v(rule: &Value) -> Value {
    let mut r = rule.clone();
    if let Value::Object(m) = &mut r {
        m.remove("v");
    }
    r
}

/// A facet row was pressed (`Library.cycle-facet`, 6.7): off, include, exclude, off; `two_state`
/// (the 1.1 `toggle-facet`, 7.1) is off, include, off. `value` is `None` for the Unknown row.
pub fn cycle(s: &mut Sel, value: Option<Value>, two_state: bool) {
    match value {
        None => {
            s.unknown = match (s.unknown, two_state) {
                (Tri::Off, _) => Tri::Include,
                (Tri::Include, false) => Tri::Exclude,
                _ => Tri::Off,
            }
        }
        Some(v) => match s.state_of(&v) {
            Tri::Off => s.inc.push(v),
            Tri::Include => {
                s.inc.retain(|x| !same(x, &v));
                if !two_state {
                    s.exc.push(v);
                }
            }
            Tri::Exclude => s.exc.retain(|x| !same(x, &v)),
        },
    }
}

/// Is the filter empty (no child at all)?
pub fn is_empty(rule: &Value) -> bool {
    match root_all(rule) {
        Some(k) => k.is_empty(),
        None => false,
    }
}

/// One chip of `Library.filters` (5.8): a flat rendering of the root's children.
#[derive(Clone, Debug, PartialEq)]
pub struct Chip {
    /// `c<index>`: the child it renders (`Library.remove-filter`)
    pub id: String,
    pub field: String,
    pub label: String,
    pub negated: bool,
}

/// The chips of a filter: one per facet (its includes, ranges and Unknown), one per facet's
/// excludes, and one "Custom rule" per child that belongs to no single field.
pub fn chips(
    rule: &Value,
    field_label: &dyn Fn(&str) -> String,
    value_label: &dyn Fn(&str, &Value) -> String,
    range_end: &dyn Fn(&str, f64) -> String,
) -> Vec<Chip> {
    let Some(kids) = root_all(rule) else {
        return vec![Chip {
            id: "c*".into(),
            field: String::new(),
            label: "Custom rule".into(),
            negated: false,
        }];
    };
    let mut out = Vec::new();
    for (i, n) in kids.iter().enumerate() {
        let id = format!("c{i}");
        let Some(f) = owner_field(n) else {
            out.push(Chip {
                id,
                field: String::new(),
                label: "Custom rule".into(),
                negated: false,
            });
            continue;
        };
        let mut s = Sel::default();
        let negated = match group_of(n) {
            Some((m, c)) => {
                for l in c {
                    take_leaf(l, &mut s, m == "none");
                }
                m == "none"
            }
            None => {
                take_leaf(n, &mut s, false);
                !s.exc.is_empty() || s.unknown == Tri::Exclude
            }
        };
        let mut words: Vec<String> = Vec::new();
        for v in if negated { &s.exc } else { &s.inc } {
            words.push(value_label(&f, v));
        }
        if s.unknown != Tri::Off {
            words.push("Unknown".into());
        }
        if let Some((a, b)) = s.range {
            words.push(format!("{} to {}", range_end(&f, a), range_end(&f, b)));
        }
        let shown = if words.len() > 3 {
            format!("{} and {} more", words[..2].join(", "), words.len() - 2)
        } else {
            words.join(", ")
        };
        out.push(Chip {
            id,
            label: format!(
                "{}: {}{}",
                field_label(&f),
                if negated { "not " } else { "" },
                shown
            ),
            field: f,
            negated,
        });
    }
    out
}

/// A number as the app shows it (English, `.` as the decimal mark).
pub fn fmt_num(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 1e15 {
        format!("{}", n as i64)
    } else {
        format!("{n}")
    }
}

/// `rule` without the child a chip renders (`Library.remove-filter(id)`); `c*` (a rule whose root
/// is not `all`) clears it.
pub fn without_chip(rule: &Value, id: &str) -> Value {
    if id == "c*" {
        return parse(EMPTY);
    }
    let Some(i) = id.strip_prefix('c').and_then(|n| n.parse::<usize>().ok()) else {
        return rule.clone();
    };
    let mut r = rule.clone();
    if let Some(k) = r.get_mut("all").and_then(Value::as_array_mut)
        && i < k.len()
    {
        k.remove(i);
    }
    r
}

/// `rule` without every child of the facet of `field` (`Library.clear-facet`).
pub fn without_facet(rule: &Value, field: &str) -> Value {
    let mut r = rule.clone();
    if let Some(k) = r.get_mut("all").and_then(Value::as_array_mut) {
        k.retain(|n| !owned_by(n, field));
    }
    r
}

/// Both rules as one (a playlist tab's rule and the panel's filter): the playlist's rule is the
/// first child and the filter's children follow it in the root, so a facet's own leaves are still
/// root children (`lco_rules::without_field` takes them off for that facet's counts, 6.7).
pub fn and(a: &str, b: &Value) -> String {
    if is_empty(b) {
        return a.to_string();
    }
    let a = parse(a);
    let mut kids = vec![strip_v(&a)];
    match group_of(b) {
        Some(("all", c)) => kids.extend(c.iter().cloned()),
        _ => kids.push(strip_v(b)),
    }
    to_text(&json!({"v": 1, "all": kids}))
}

// ---------------------------------------------------------------------------------------------
// The rule editor's tree (6.10)
// ---------------------------------------------------------------------------------------------

/// The child indexes of a node id (`root` is `[]`). `None` for an id that is not one.
pub fn path_of(id: &str) -> Option<Vec<usize>> {
    if id == "root" || id.is_empty() {
        return Some(vec![]);
    }
    id.split('.').map(|p| p.parse::<usize>().ok()).collect()
}

/// The id of a path.
pub fn id_of(path: &[usize]) -> String {
    if path.is_empty() {
        "root".into()
    } else {
        path.iter()
            .map(|i| i.to_string())
            .collect::<Vec<_>>()
            .join(".")
    }
}

fn node_mut<'a>(root: &'a mut Value, path: &[usize]) -> Option<&'a mut Value> {
    let mut n = root;
    for &i in path {
        let key = ["all", "any", "none"]
            .into_iter()
            .find(|k| n.get(*k).is_some_and(Value::is_array))?;
        n = n.get_mut(key)?.as_array_mut()?.get_mut(i)?;
    }
    Some(n)
}

/// The node at `id`, if any.
pub fn node<'a>(root: &'a Value, id: &str) -> Option<&'a Value> {
    let mut n = root;
    for i in path_of(id)? {
        let (_, c) = group_of(n)?;
        n = c.get(i)?;
    }
    Some(n)
}

/// Is `id` a group (the root included)?
pub fn is_group(root: &Value, id: &str) -> bool {
    node(root, id).is_some_and(|n| group_of(n).is_some())
}

fn children_mut<'a>(root: &'a mut Value, id: &str) -> Option<&'a mut Vec<Value>> {
    let n = node_mut(root, &path_of(id)?)?;
    let key = ["all", "any", "none"]
        .into_iter()
        .find(|k| n.get(*k).is_some_and(Value::is_array))?;
    n.get_mut(key)?.as_array_mut()
}

/// Add `child` at the end of group `parent` ("" is the root). Returns the new node's id.
pub fn push_child(root: &mut Value, parent: &str, child: Value) -> Option<String> {
    let parent = if parent.is_empty() { "root" } else { parent };
    let mut p = path_of(parent)?;
    let kids = children_mut(root, parent)?;
    kids.push(child);
    p.push(kids.len() - 1);
    Some(id_of(&p))
}

/// Remove node `id` (never the root). Returns its parent's id.
pub fn remove(root: &mut Value, id: &str) -> Option<String> {
    let mut p = path_of(id)?;
    let last = p.pop()?;
    let parent = id_of(&p);
    let kids = children_mut(root, &parent)?;
    (last < kids.len()).then(|| kids.remove(last))?;
    Some(parent)
}

/// Set the mode of group `id` (all, any, none), keeping its children.
pub fn set_mode(root: &mut Value, id: &str, mode: &str) -> bool {
    if !matches!(mode, "all" | "any" | "none") {
        return false;
    }
    let Some(n) = path_of(id).and_then(|p| node_mut(root, &p)) else {
        return false;
    };
    let Some(m) = n.as_object_mut() else {
        return false;
    };
    let Some(old) = ["all", "any", "none"]
        .into_iter()
        .find(|k| m.get(*k).is_some_and(Value::is_array))
    else {
        return false;
    };
    if old == mode {
        return true;
    }
    let kids = m.remove(old).unwrap_or(Value::Array(vec![]));
    m.insert(mode.into(), kids);
    true
}

/// Replace leaf `id` with `new` (the end of the editor's chain).
pub fn set_node(root: &mut Value, id: &str, new: Value) -> bool {
    match path_of(id).and_then(|p| node_mut(root, &p)) {
        Some(n) if !path_of(id).is_some_and(|p| p.is_empty()) => {
            *n = new;
            true
        }
        _ => false,
    }
}

/// The mode after `m` (A on a group row steps all, any, none, all; 6.10 item 2).
pub fn next_mode(m: &str) -> &'static str {
    match m {
        "all" => "any",
        "any" => "none",
        _ => "all",
    }
}

/// A leaf (the editor's chain writes one at its last accept).
pub fn make_leaf(field: &str, op: &str, value: Option<Value>) -> Value {
    leaf(field, op, value)
}

#[cfg(test)]
#[path = "org_rule_tests.rs"]
mod tests;
