//! The rule editor's rows and sentence (spec 6.10, 7.1 `RuleNode`): the stored rule as a flat pre-order
//! list with a depth, the labels of fields, operators and values in words, the per-node error, warning,
//! missing mark and hint, and the one-line sentence of the preview.
//!
//! **Display only (D84).** `value_text` is made here from the stored JSON and is never read back: no
//! function of this crate takes it, and a value changes only through a typed JSON value (6.10, the pickers
//! of the rule editor). Numbers are written with `.` as the decimal mark, as every number the app shows:
//! phase 4 has one display locale, English (`Lco.locale` "en"; decision RU-49 in docs/phase4/rules.md). The
//! ui shows `value_text` as it is and never formats it again.

use crate::compile::{Compiled, DiagKind, RuleState};
use crate::ids::Names;
use crate::registry::{FieldDef, Registry, Source};
use crate::text;
use crate::types::{FieldType, Op};
use serde_json::{Map, Value};

/// The D38 hint of a `none` group of scalar leaves.
pub const NONE_HINT: &str =
    "Games with an unknown value are not included. Add 'is unknown' to include them.";
/// The hint of the empty root (6.10).
pub const EMPTY_HINT: &str = "No rules yet. Press Menu, then Add rule here.";
/// The hint of a leaf on `play.total_seconds` or `play.last_played` (6.10 step 5).
pub const NEVER_PLAYED_HINT: &str =
    "Games never played have no value here. Add 'Played is No' to include them.";

/// One row of the rule editor.
#[derive(Debug, Clone, PartialEq)]
pub struct NodeView {
    /// `root`, or the child indexes from the root joined by `.` (`0`, `1.2`).
    pub id: String,
    /// 0 for the root group.
    pub depth: usize,
    /// `all`, `any` or `none` for a group; `None` for a leaf.
    pub mode: Option<&'static str>,
    pub field: String,
    pub field_label: String,
    pub op: String,
    pub op_label: String,
    /// text, number, date, bool, enum, tag, status, category, range, duration, list, days, none.
    pub value_kind: &'static str,
    /// The value in words ("Wine, Linux and 2 more", "5 to 20 hours", "365 days"). Display only.
    pub value_text: String,
    /// The single number of the value, if it has one.
    pub value_num: Option<f64>,
    /// Blocks Save (`RuleNode.error`).
    pub error: Option<&'static str>,
    /// The node never matches (`RuleNode.warning`); does not block Save.
    pub warning: Option<&'static str>,
    /// The field, tag, status or category no longer exists.
    pub missing: bool,
    pub hint: Option<String>,
}

/// The editor's view of one stored rule.
#[derive(Debug, Clone, PartialEq)]
pub struct RuleView {
    /// Pre-order; `nodes[0]` is the root group (an empty `all` for a damaged rule).
    pub nodes: Vec<NodeView>,
    /// "All of: Runner is one of wine, linux; Tag has Co-op".
    pub sentence: String,
    /// `Rules.error` (a damaged or newer rule, 5.6).
    pub error: Option<&'static str>,
}

/// The view of `rule` with the diags of its compilation `c` (from [`crate::compile()`] with the same
/// registry). `steam_n` is N of the Steam note of a `play.*` leaf (5.5). `ext_name` gives an extension's
/// display name by its id, as for [`crate::rule_fields`], so a row and the sentence label an extension
/// field as the field picker does ("<extension name>: <label>", 5.3 "Labels").
pub fn view(
    rule: &str,
    c: &Compiled,
    reg: &Registry,
    names: &Names,
    steam_n: u64,
    ext_name: &dyn Fn(&str) -> Option<String>,
) -> RuleView {
    let root: Value = match c.state {
        RuleState::Damaged(_) => serde_json::json!({"all": []}),
        _ => serde_json::from_str(rule).unwrap_or_else(|_| serde_json::json!({"all": []})),
    };
    let mut w = Walker {
        reg,
        names,
        c,
        steam_n,
        ext_name,
        nodes: Vec::new(),
    };
    let sentence = w.node(&root, &mut Vec::new());
    RuleView {
        nodes: w.nodes,
        sentence,
        error: c.error(),
    }
}

struct Walker<'a> {
    reg: &'a Registry,
    names: &'a Names,
    c: &'a Compiled,
    steam_n: u64,
    ext_name: &'a dyn Fn(&str) -> Option<String>,
    nodes: Vec<NodeView>,
}

impl Walker<'_> {
    /// Push the rows of `v` and return its part of the sentence.
    fn node(&mut self, v: &Value, path: &mut Vec<usize>) -> String {
        let id = if path.is_empty() {
            "root".to_string()
        } else {
            path.iter()
                .map(usize::to_string)
                .collect::<Vec<_>>()
                .join(".")
        };
        let diag = self.c.diags.iter().find(|d| d.path == *path);
        let (error, warning, missing) = match diag {
            Some(d) if d.kind == DiagKind::Missing => (None, None, true),
            Some(d) if d.kind.is_error() => (Some(d.message), None, false),
            Some(d) => (None, Some(d.message), false),
            None => (None, None, false),
        };
        let o = v.as_object();
        let group = o.and_then(|o| {
            ["all", "any", "none"]
                .into_iter()
                .find_map(|k| o.get(k).and_then(Value::as_array).map(|l| (k, l)))
        });
        let leafish = o.is_some_and(|o| o.contains_key("field") || o.contains_key("op"));
        match (group, leafish) {
            (Some((mode, children)), false) => {
                let at = self.nodes.len();
                self.nodes.push(NodeView {
                    id,
                    depth: path.len(),
                    mode: Some(mode),
                    field: String::new(),
                    field_label: String::new(),
                    op: String::new(),
                    op_label: String::new(),
                    value_kind: "none",
                    value_text: String::new(),
                    value_num: None,
                    error,
                    warning,
                    missing,
                    hint: None,
                });
                let mut parts = Vec::new();
                for (i, child) in children.iter().enumerate() {
                    path.push(i);
                    parts.push(self.node(child, path));
                    path.pop();
                }
                let scalar_leaves = !children.is_empty()
                    && children.iter().all(|ch| {
                        ch.get("field")
                            .and_then(Value::as_str)
                            .and_then(|f| self.reg.get(f))
                            .is_some_and(|d| !d.known_empty)
                    });
                self.nodes[at].hint = if mode == "none" && scalar_leaves {
                    Some(NONE_HINT.to_string())
                } else if path.is_empty() && children.is_empty() {
                    Some(EMPTY_HINT.to_string())
                } else {
                    None
                };
                let title = match mode {
                    "any" => "Any of",
                    "none" => "None of",
                    _ => "All of",
                };
                let inner = if parts.is_empty() {
                    "nothing".to_string()
                } else {
                    parts.join("; ")
                };
                if path.is_empty() {
                    format!("{title}: {inner}")
                } else {
                    format!("({title}: {inner})")
                }
            }
            (None, true) => {
                let o = o.cloned().unwrap_or_default();
                let n = self.leaf(id, path.len(), &o, error, warning, missing);
                let s = if n.missing {
                    format!("{} (not available)", n.field_label)
                } else if n.value_text.is_empty() {
                    format!("{} {}", n.field_label, n.op_label)
                } else {
                    format!("{} {} {}", n.field_label, n.op_label, n.value_text)
                };
                self.nodes.push(n);
                s
            }
            _ => {
                self.nodes.push(NodeView {
                    id,
                    depth: path.len(),
                    mode: None,
                    field: String::new(),
                    field_label: String::new(),
                    op: String::new(),
                    op_label: String::new(),
                    value_kind: "none",
                    value_text: String::new(),
                    value_num: None,
                    error,
                    warning: warning.or(Some(text::BAD_NODE)),
                    missing,
                    hint: None,
                });
                "(not understood)".to_string()
            }
        }
    }

    fn leaf(
        &self,
        id: String,
        depth: usize,
        o: &Map<String, Value>,
        error: Option<&'static str>,
        warning: Option<&'static str>,
        missing: bool,
    ) -> NodeView {
        let field = o.get("field").and_then(Value::as_str).unwrap_or_default();
        let op_text = o.get("op").and_then(Value::as_str).unwrap_or_default();
        let op = Op::parse(op_text);
        let def = self.reg.get(field);
        let field_label = match def {
            Some(_) => self.reg.display_label(field, self.ext_name),
            None => field.to_string(),
        };
        let value = o.get("value").cloned().unwrap_or(Value::Null);
        let (kind, text, num) = match (def, op) {
            (Some(d), Some(op)) => self.value_words(d, op, &value),
            _ => ("none", String::new(), None),
        };
        let mut hint = None;
        if let Some(d) = def.filter(|d| d.reads_play()) {
            if matches!(d.id.as_str(), "play.total_seconds" | "play.last_played") {
                hint = Some(NEVER_PLAYED_HINT.to_string());
            }
            if let Some(note) = text::steam_hint(self.steam_n) {
                hint = Some(match hint {
                    Some(h) => format!("{h} {note}."),
                    None => format!("{note}."),
                });
            }
        }
        NodeView {
            id,
            depth,
            mode: None,
            field: field.to_string(),
            field_label,
            op: op_text.to_string(),
            op_label: match op {
                Some(op) => op_label(op).to_string(),
                None => op_text.to_string(),
            },
            value_kind: kind,
            value_text: text,
            value_num: num,
            error,
            warning,
            missing,
            hint,
        }
    }

    /// (value kind, value in words, single number) of a leaf's value.
    fn value_words(&self, d: &FieldDef, op: Op, v: &Value) -> (&'static str, String, Option<f64>) {
        if op.takes_no_value() {
            return ("none", String::new(), None);
        }
        let dur = d.ty == FieldType::Duration;
        let num = |x: &Value| x.as_f64().map(|n| words_num(n, dur));
        match op {
            Op::AgeGt | Op::AgeLt => {
                let n = v.get("days").and_then(Value::as_f64);
                let t = n.map_or_else(String::new, |n| {
                    if n == 1.0 {
                        "1 day".to_string()
                    } else {
                        format!("{} days", fmt(n))
                    }
                });
                ("days", t, n)
            }
            Op::Between => {
                let (a, b) = match v.as_array().map(Vec::as_slice) {
                    Some([a, b]) => (a, b),
                    _ => return ("range", String::new(), None),
                };
                let t = if d.ty.is_numeric() {
                    match (a.as_f64(), b.as_f64()) {
                        (Some(a), Some(b)) if dur => {
                            format!("{} to {} hours", fmt(a / 3600.0), fmt(b / 3600.0))
                        }
                        (Some(a), Some(b)) => format!("{} to {}", fmt(a), fmt(b)),
                        _ => String::new(),
                    }
                } else {
                    format!(
                        "{} to {}",
                        a.as_str().unwrap_or_default(),
                        b.as_str().unwrap_or_default()
                    )
                };
                ("range", t, None)
            }
            Op::In | Op::HasAll | Op::HasNone => {
                let items: Vec<String> = v
                    .as_array()
                    .map(|l| l.iter().map(|x| self.one_value(d, x)).collect())
                    .unwrap_or_default();
                ("list", list_words(&items), None)
            }
            _ => {
                let kind = match d.ty {
                    FieldType::Text => "text",
                    FieldType::Number | FieldType::Rating => "number",
                    FieldType::Duration => "duration",
                    FieldType::Bool => "bool",
                    FieldType::Date => "date",
                    FieldType::Enum if d.id == "state.status" => "status",
                    FieldType::Enum => "enum",
                    FieldType::Set if d.id == "state.tag" => "tag",
                    FieldType::Set if d.id == "lutris.category" => "category",
                    FieldType::Set => "enum",
                };
                let n = if d.ty.is_numeric() { v.as_f64() } else { None };
                let t = if d.ty.is_numeric() {
                    num(v).unwrap_or_default()
                } else {
                    self.one_value(d, v)
                };
                (kind, t, n)
            }
        }
    }

    /// One value in words: the name of a tag, category or status, an option's label, Yes or No, the text.
    fn one_value(&self, d: &FieldDef, x: &Value) -> String {
        match (&d.source, x) {
            (Source::Func(_), Value::Number(n)) => {
                let id = n.as_i64().unwrap_or_default();
                let map = if d.id == "state.tag" {
                    &self.names.tags
                } else {
                    &self.names.categories
                };
                map.get(&id).cloned().unwrap_or_else(|| id.to_string())
            }
            (_, Value::String(s)) if d.id == "state.status" => self
                .names
                .statuses
                .get(s)
                .map_or_else(|| s.clone(), |(label, _)| label.clone()),
            (_, Value::String(s)) => d
                .options
                .iter()
                .find(|o| &o.key == s)
                .map_or_else(|| s.clone(), |o| o.label.clone()),
            (_, Value::Bool(b)) => if *b { "Yes" } else { "No" }.to_string(),
            (_, Value::Number(n)) => n
                .as_f64()
                .map_or_else(String::new, |n| words_num(n, d.ty == FieldType::Duration)),
            _ => String::new(),
        }
    }
}

/// The operators the rule editor's operator picker offers for a field (6.10, D44), in the order of
/// `def.ops`. `def.ops` is the validator's list and stays so: a stored rule with any of them compiles. The
/// editor offers less: no `in` on a text, number, duration or rating field (a typed list is Later, 6.10),
/// and only `contains` and `starts_with` on `core.name` (D44: `eq`, `ne` and `in` compare the name byte for
/// byte as Lutris stores it). A stored leaf whose operator is not offered here is shown read-only and
/// changes only when the user picks another operator. An `in` on an enum field (the multi-toggle picker)
/// is offered.
pub fn editor_ops(def: &FieldDef) -> Vec<Op> {
    let typed_list = def.ty == FieldType::Text || def.ty.is_numeric();
    def.ops
        .iter()
        .copied()
        .filter(|op| {
            if def.id == "core.name" {
                matches!(op, Op::Contains | Op::StartsWith)
            } else {
                !(typed_list && *op == Op::In)
            }
        })
        .collect()
}

/// The words of an operator.
pub fn op_label(op: Op) -> &'static str {
    match op {
        Op::Eq => "is",
        Op::Ne => "is not",
        Op::Lt => "is under",
        Op::Le => "is at most",
        Op::Gt => "is over",
        Op::Ge => "is at least",
        Op::Between => "is from",
        Op::In => "is one of",
        Op::Contains => "contains",
        Op::StartsWith => "starts with",
        Op::IsNull => "is unknown",
        Op::IsNotNull => "is known",
        Op::Has => "has",
        Op::HasAll => "has all of",
        Op::HasNone => "has none of",
        Op::AgeGt => "is older than",
        Op::AgeLt => "is within the last",
    }
}

/// "A", "A, B", "A, B and 3 more".
fn list_words(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [a] => a.clone(),
        [a, b] => format!("{a}, {b}"),
        [a, b, rest @ ..] => format!("{a}, {b} and {} more", rest.len()),
    }
}

fn words_num(n: f64, dur: bool) -> String {
    if dur {
        let h = n / 3600.0;
        if h == 1.0 {
            "1 hour".to_string()
        } else {
            format!("{} hours", fmt(h))
        }
    } else {
        fmt(n)
    }
}

fn fmt(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 9.0e15 {
        format!("{}", v as i64)
    } else {
        let s = format!("{v:.2}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

/// Mark a view after its query ran out of the 250 ms budget (5.4 step 5): the root row's warning is
/// "This rule is too slow". The caller keeps its previous result and cache key.
pub fn mark_too_slow(v: &mut RuleView) {
    if let Some(root) = v.nodes.first_mut() {
        root.warning = Some(text::TOO_SLOW);
    }
}
