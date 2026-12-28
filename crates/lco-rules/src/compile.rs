//! Validation and compilation of a rule (spec 5.1, 5.4 pipeline steps 1 to 3, 5.5, 5.6).
//!
//! [`compile`] turns the stored JSON text into one boolean SQL expression over the temp view `v_game`
//! (alias `v`) and its bound parameters. The expression is made only of the fixed templates in this file
//! and in `registry.rs` and of numbered placeholders `?N`: **nothing a user or an extension typed is ever
//! placed in the SQL text** (field ids are looked up in the registry, values are bound).
//!
//! Three-valued logic is kept, never fought (5.5): a leaf on an unknown value is NULL, groups join with
//! SQL's `AND`, `OR` and `NOT`, and the caller keeps only rows where the whole expression is true. No leaf
//! is ever wrapped in `COALESCE`.
//!
//! Bad input never panics and never matches wrongly (5.6): a rule over a cap, too large, not JSON or with
//! a root that is not a group is *Rule damaged* and compiles to the constant `NULL`; a node with a missing
//! field or id, an unknown operator, a wrong value shape, a reversed `between` or bad `age_*` days is
//! `NULL` alone, with a [`NodeDiag`]. No node is ever dropped.

use crate::dates::{AGE_MAX_DAYS, Zone};
use crate::ids::Ids;
use crate::registry::{FieldDef, MEMBER_ID, Registry, Source};
use crate::text;
use crate::types::{FieldType, Op};
use rusqlite::types::Value as SqlValue;
use serde_json::{Map, Value};

/// Group depth (5.6): the root group is depth 1.
pub const MAX_DEPTH: usize = 6;
/// Nodes in one rule, the root group included.
pub const MAX_NODES: usize = 64;
/// Values in one `in`, `has_all` or `has_none` list.
pub const MAX_LIST: usize = 200;
/// Values in all lists of one rule (D30).
pub const MAX_LIST_TOTAL: usize = 400;
/// Characters of one text value.
pub const MAX_TEXT_CHARS: usize = 200;
/// Bytes of the rule JSON.
pub const MAX_JSON_BYTES: usize = 32 * 1024;
/// The rule format version this build writes (`v`).
pub const RULE_VERSION: i64 = 1;

/// What the compiler needs from the time and the database besides the registry.
pub struct CompileCtx<'a> {
    pub zone: &'a Zone,
    /// Unix seconds now: `age_*` bounds count from the local day of this.
    pub now: i64,
    /// The tag ids, category registry ids and status keys that exist (D46).
    pub ids: &'a Ids,
}

/// Why a rule is *Rule damaged* (5.6). Such a rule matches nothing and its stored text is not changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Damage {
    TooLarge,
    NotJson,
    /// `{}`, `[]`, a leaf, a string.
    NotAGroup,
    TooDeep,
    TooManyNodes,
    ListTooLong,
    TooManyValues,
    TextTooLong,
}

/// The state of the whole rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleState {
    Ok,
    /// `v` is not 1: read as far as understood; saving is blocked until the user converts (5.6).
    Newer,
    Damaged(Damage),
}

/// Why one node is NULL.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagKind {
    /// Unknown field, or a tag, status or category id that does not exist.
    Missing,
    /// Unknown operator, or one the type does not allow.
    BadOp,
    /// Value of the wrong shape.
    BadValue,
    /// Neither a group nor a leaf.
    BadNode,
    /// `between [a, b]` with `a` after `b`.
    Reversed,
    /// `age_*` days that are not a whole number from 0 to 36500.
    AgeRange,
    /// An empty text for `contains` or `starts_with` (6.10): it would match every game with a known value.
    EmptyText,
    /// An empty list for `in`, `has_all` or `has_none` (6.10: the picker needs at least one value; the
    /// lead at the rules merge, RU-5 corrected).
    EmptyList,
}

impl DiagKind {
    /// An error blocks Save in the editor (`RuleNode.error`, 6.10): `between` with From after To,
    /// `age_*` days out of range, an empty text for `contains` or `starts_with`, and an empty list for
    /// `in`, `has_all` or `has_none`. The others are
    /// warnings (`RuleNode.warning`) or a missing node (`RuleNode.missing`): the node is NULL and the rule
    /// may be saved.
    pub fn is_error(self) -> bool {
        matches!(
            self,
            DiagKind::Reversed | DiagKind::AgeRange | DiagKind::EmptyText | DiagKind::EmptyList
        )
    }
}

/// A per-node message. `path` is the child indexes from the root (`[]` is the root).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeDiag {
    pub path: Vec<usize>,
    pub kind: DiagKind,
    pub message: &'static str,
}

/// Which lazily built tables the rule reads (5.4, D71).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Needs {
    /// `t_play`
    pub play: bool,
    /// `t_source_prio`, `t_set_field`, `t_field_best`, `t_field_member`
    pub field: bool,
}

/// The compiled rule.
#[derive(Debug, Clone)]
pub struct Compiled {
    /// One boolean expression over `v` (`v_game`); `NULL` for a damaged rule.
    pub expr: String,
    /// The bound values of `?1` to `?n` in `expr`.
    pub params: Vec<SqlValue>,
    pub diags: Vec<NodeDiag>,
    pub needs: Needs,
    /// The local day (`YYYY-MM-DD`) the `age_*` bounds were computed for, when the rule has an `age_*`
    /// leaf: part of the result-cache key (section 9), so such a result changes at local midnight and
    /// not before. `None` for every other rule.
    pub day_key: Option<String>,
    pub state: RuleState,
    /// The rule has a `play.*` leaf (the "N Steam games have no playtime yet" hint, 5.5).
    pub has_play_leaf: bool,
}

impl Compiled {
    /// May the editor save this rule? Hard errors stop a save (5.4 step 1): a damaged or newer rule, a
    /// reversed `between`, bad `age_*` days, an empty `contains` or `starts_with` text and an empty
    /// `in`, `has_all` or `has_none` list ([`DiagKind::is_error`]). A missing node and a wrong operator
    /// or value shape are warnings: the node never matches and the rule can still be saved (6.10 step 5,
    /// decision RU-17).
    pub fn can_save(&self) -> bool {
        self.state == RuleState::Ok && !self.diags.iter().any(|d| d.kind.is_error())
    }

    /// The first diag that blocks a save (its message is the Save row's hint, 6.10).
    pub fn first_error(&self) -> Option<&NodeDiag> {
        self.diags.iter().find(|d| d.kind.is_error())
    }

    /// The message of `Rules.error` for a damaged rule (5.6).
    pub fn error(&self) -> Option<&'static str> {
        match self.state {
            RuleState::Damaged(_) => Some(text::DAMAGED),
            RuleState::Newer => Some(text::NEWER),
            RuleState::Ok => None,
        }
    }
}

/// Validate and compile a stored rule (pipeline 5.4 steps 1 to 3). Never fails and never panics.
pub fn compile(rule: &str, registry: &Registry, ctx: &CompileCtx) -> Compiled {
    let damaged = |d| Compiled {
        expr: "NULL".to_string(),
        params: Vec::new(),
        diags: Vec::new(),
        needs: Needs::default(),
        day_key: None,
        state: RuleState::Damaged(d),
        has_play_leaf: false,
    };
    let root = match check_caps(rule) {
        Ok(v) => v,
        Err(d) => return damaged(d),
    };
    let state = match root.get("v") {
        None => RuleState::Ok,
        Some(v) if v.as_i64() == Some(RULE_VERSION) => RuleState::Ok,
        Some(_) => RuleState::Newer,
    };
    let mut e = Emitter {
        reg: registry,
        ctx,
        params: Vec::new(),
        diags: Vec::new(),
        needs: Needs::default(),
        has_age: false,
        has_play_leaf: false,
    };
    let mut path = Vec::new();
    let expr = e.node(&root, &mut path);
    let day_key = if e.has_age {
        ctx.zone.date_of(ctx.now).map(|d| d.to_string())
    } else {
        None
    };
    Compiled {
        expr,
        params: e.params,
        diags: e.diags,
        needs: e.needs,
        day_key,
        state,
        has_play_leaf: e.has_play_leaf,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum GroupKind {
    All,
    Any,
    None,
}

enum Kind<'v> {
    Group(GroupKind, &'v [Value]),
    Leaf(&'v Map<String, Value>),
    Bad,
}

const GROUP_KEYS: [(&str, GroupKind); 3] = [
    ("all", GroupKind::All),
    ("any", GroupKind::Any),
    ("none", GroupKind::None),
];

/// A group is an object with exactly one of `all`, `any`, `none` holding a list (and no `field` or
/// `op`); a leaf has a string `field` and a string `op` and no group key. Anything else is neither.
/// Unknown keys are kept and ignored (5.1).
fn classify(v: &Value) -> Kind<'_> {
    let Some(o) = v.as_object() else {
        return Kind::Bad;
    };
    let groups: Vec<(&Value, GroupKind)> = GROUP_KEYS
        .iter()
        .filter_map(|(k, g)| o.get(*k).map(|c| (c, *g)))
        .collect();
    let leafish = o.contains_key("field") || o.contains_key("op");
    match (groups.as_slice(), leafish) {
        ([(children, g)], false) => match children.as_array() {
            Some(list) => Kind::Group(*g, list),
            None => Kind::Bad,
        },
        ([], true) => {
            if o.get("field").is_some_and(Value::is_string)
                && o.get("op").is_some_and(Value::is_string)
            {
                Kind::Leaf(o)
            } else {
                Kind::Bad
            }
        }
        _ => Kind::Bad,
    }
}

/// The caps and the root shape (5.6): any of them makes the whole rule damaged.
fn check_caps(rule: &str) -> Result<Value, Damage> {
    if rule.len() > MAX_JSON_BYTES {
        return Err(Damage::TooLarge);
    }
    let root: Value = serde_json::from_str(rule).map_err(|_| Damage::NotJson)?;
    if !matches!(classify(&root), Kind::Group(..)) {
        return Err(Damage::NotAGroup);
    }
    let mut c = Counts::default();
    c.walk(&root, 1)?;
    Ok(root)
}

#[derive(Default)]
struct Counts {
    nodes: usize,
    list_total: usize,
}

impl Counts {
    fn walk(&mut self, v: &Value, depth: usize) -> Result<(), Damage> {
        self.nodes += 1;
        if self.nodes > MAX_NODES {
            return Err(Damage::TooManyNodes);
        }
        match classify(v) {
            Kind::Group(_, children) => {
                if depth > MAX_DEPTH {
                    return Err(Damage::TooDeep);
                }
                for c in children {
                    self.walk(c, depth + 1)?;
                }
            }
            Kind::Leaf(o) => {
                let value = o.get("value");
                let list_op = o
                    .get("op")
                    .and_then(Value::as_str)
                    .and_then(Op::parse)
                    .is_some_and(Op::takes_list);
                if let (true, Some(Value::Array(a))) = (list_op, value) {
                    if a.len() > MAX_LIST {
                        return Err(Damage::ListTooLong);
                    }
                    self.list_total += a.len();
                    if self.list_total > MAX_LIST_TOTAL {
                        return Err(Damage::TooManyValues);
                    }
                }
                if let Some(v) = value {
                    texts_fit(v)?;
                }
            }
            Kind::Bad => {}
        }
        Ok(())
    }
}

/// Every text inside a leaf value is at most [`MAX_TEXT_CHARS`] characters.
fn texts_fit(v: &Value) -> Result<(), Damage> {
    match v {
        Value::String(s) if s.chars().count() > MAX_TEXT_CHARS => Err(Damage::TextTooLong),
        Value::Array(a) => a.iter().try_for_each(texts_fit),
        Value::Object(o) => o.values().try_for_each(texts_fit),
        _ => Ok(()),
    }
}

/// A leaf value in the shape its type and operator need.
enum Val {
    NoValue,
    Text(String),
    Texts(Vec<String>),
    Num(f64),
    Nums(Vec<f64>),
    Range(f64, f64),
    Bool(bool),
    /// `[S, E)` of a date value.
    Period(i64, i64),
    /// `S(a)` and `E(b)` of a date `between`.
    PeriodSpan(i64, i64),
    /// `B` of `age_*`.
    Age(i64),
    /// A member or status id that exists.
    Id(i64),
    Ids(Vec<i64>),
}

/// How a node failed.
struct Fail(DiagKind);

impl Fail {
    fn message(&self) -> &'static str {
        match self.0 {
            DiagKind::Missing => text::MISSING,
            DiagKind::BadOp => text::BAD_OP,
            DiagKind::BadValue => text::BAD_VALUE,
            DiagKind::BadNode => text::BAD_NODE,
            DiagKind::Reversed => text::REVERSED,
            DiagKind::AgeRange => text::AGE_RANGE,
            DiagKind::EmptyText => text::EMPTY_TEXT,
            DiagKind::EmptyList => text::EMPTY_LIST,
        }
    }
}

const BAD: Fail = Fail(DiagKind::BadValue);

struct Emitter<'a> {
    reg: &'a Registry,
    ctx: &'a CompileCtx<'a>,
    params: Vec<SqlValue>,
    diags: Vec<NodeDiag>,
    needs: Needs,
    has_age: bool,
    has_play_leaf: bool,
}

impl Emitter<'_> {
    /// Push a bound value; the text that goes into the SQL is only `?N`.
    fn bind(&mut self, v: SqlValue) -> String {
        self.params.push(v);
        format!("?{}", self.params.len())
    }

    fn node(&mut self, v: &Value, path: &mut Vec<usize>) -> String {
        match classify(v) {
            Kind::Group(kind, children) => {
                let mut parts = Vec::with_capacity(children.len());
                for (i, c) in children.iter().enumerate() {
                    path.push(i);
                    parts.push(self.node(c, path));
                    path.pop();
                }
                match (kind, parts.is_empty()) {
                    // an empty all and an empty none match every game, an empty any none (5.2)
                    (GroupKind::All, true) | (GroupKind::None, true) => "1".to_string(),
                    (GroupKind::Any, true) => "0".to_string(),
                    (GroupKind::All, false) => format!("({})", parts.join(" AND ")),
                    (GroupKind::Any, false) => format!("({})", parts.join(" OR ")),
                    (GroupKind::None, false) => format!("(NOT ({}))", parts.join(" OR ")),
                }
            }
            // a leaf binds its values only after every check passed (`emit`), so a failed node
            // leaves no parameter behind
            Kind::Leaf(o) => match self.leaf(o) {
                Ok(sql) => sql,
                Err(f) => {
                    self.diags.push(NodeDiag {
                        path: path.clone(),
                        kind: f.0,
                        message: f.message(),
                    });
                    "NULL".to_string()
                }
            },
            Kind::Bad => {
                self.diags.push(NodeDiag {
                    path: path.clone(),
                    kind: DiagKind::BadNode,
                    message: text::BAD_NODE,
                });
                "NULL".to_string()
            }
        }
    }

    fn leaf(&mut self, o: &Map<String, Value>) -> Result<String, Fail> {
        let field = o.get("field").and_then(Value::as_str).unwrap_or_default();
        let def = self.reg.get(field).ok_or(Fail(DiagKind::Missing))?;
        let op = o
            .get("op")
            .and_then(Value::as_str)
            .and_then(Op::parse)
            .ok_or(Fail(DiagKind::BadOp))?;
        if !def.ops.contains(&op) {
            return Err(Fail(DiagKind::BadOp));
        }
        let val = self.value(def, op, o.get("value"))?;
        if def.reads_play() {
            self.needs.play = true;
            self.has_play_leaf = true;
        }
        if def.reads_field_best() {
            self.needs.field = true;
        }
        if matches!(op, Op::AgeGt | Op::AgeLt) {
            self.has_age = true;
        }
        let sql = self.emit(def, op, &val);
        Ok(if def.stale_gate {
            // D77: one place for the stale gate; is_null asks exactly "unknown because stale"
            match op {
                Op::IsNull => "(v.cats_stale = 1)".to_string(),
                Op::IsNotNull => "(v.cats_stale = 0)".to_string(),
                _ => format!("(CASE WHEN v.cats_stale = 1 THEN NULL ELSE {sql} END)"),
            }
        } else {
            sql
        })
    }

    /// Step 1 and 2 of 5.4 for one leaf: the value shape, and the ids it names.
    fn value(&self, def: &FieldDef, op: Op, v: Option<&Value>) -> Result<Val, Fail> {
        if op.takes_no_value() {
            return Ok(Val::NoValue);
        }
        let v = v.ok_or(BAD)?;
        match def.ty {
            FieldType::Text => match op {
                Op::In => Ok(Val::Texts(texts(v)?)),
                // 6.10: an empty text is an error; `instr(.., '') > 0` would match every known value
                Op::Contains | Op::StartsWith if v.as_str() == Some("") => {
                    Err(Fail(DiagKind::EmptyText))
                }
                _ => Ok(Val::Text(v.as_str().ok_or(BAD)?.to_string())),
            },
            FieldType::Number | FieldType::Duration | FieldType::Rating => match op {
                Op::In => Ok(Val::Nums(list(v, num)?)),
                Op::Between => {
                    let (a, b) = pair(v, num)?;
                    if a > b {
                        Err(Fail(DiagKind::Reversed))
                    } else {
                        Ok(Val::Range(a, b))
                    }
                }
                _ => Ok(Val::Num(num(v)?)),
            },
            FieldType::Bool => Ok(Val::Bool(v.as_bool().ok_or(BAD)?)),
            FieldType::Date => match op {
                Op::AgeGt | Op::AgeLt => {
                    let days = v
                        .as_object()
                        .filter(|o| o.len() == 1)
                        .and_then(|o| o.get("days"))
                        .ok_or(BAD)?;
                    let n = whole_days(days).ok_or(Fail(DiagKind::AgeRange))?;
                    let b = self
                        .ctx
                        .zone
                        .midnight_days_before(self.ctx.now, n)
                        .ok_or(Fail(DiagKind::AgeRange))?;
                    Ok(Val::Age(b))
                }
                Op::Between => {
                    let (a, b) = pair(v, |x| x.as_str().map(str::to_string).ok_or(BAD))?;
                    let (sa, _) = self.ctx.zone.period(&a).ok_or(BAD)?;
                    let (_, eb) = self.ctx.zone.period(&b).ok_or(BAD)?;
                    // `a` after `b`: no stored period can lie inside [S(a), E(b))
                    if sa >= eb {
                        Err(Fail(DiagKind::Reversed))
                    } else {
                        Ok(Val::PeriodSpan(sa, eb))
                    }
                }
                _ => {
                    let (s, e) = self.ctx.zone.period(v.as_str().ok_or(BAD)?).ok_or(BAD)?;
                    Ok(Val::Period(s, e))
                }
            },
            FieldType::Enum if def.id == "state.status" => {
                // D46: a status is stored by key and compared by its id
                let id_of = |x: &Value| -> Result<i64, Fail> {
                    let key = x.as_str().ok_or(BAD)?;
                    self.ctx
                        .ids
                        .statuses
                        .get(key)
                        .copied()
                        .ok_or(Fail(DiagKind::Missing))
                };
                match op {
                    Op::In => Ok(Val::Ids(list(v, id_of)?)),
                    _ => Ok(Val::Id(id_of(v)?)),
                }
            }
            FieldType::Enum => match op {
                Op::In => Ok(Val::Texts(texts(v)?)),
                _ => Ok(Val::Text(v.as_str().ok_or(BAD)?.to_string())),
            },
            FieldType::Set => match &def.source {
                Source::Func(_) => {
                    let exists = |x: &Value| -> Result<i64, Fail> {
                        let id = x.as_i64().ok_or(BAD)?;
                        let known = match def.id.as_str() {
                            "state.tag" => self.ctx.ids.tags.contains(&id),
                            "lutris.category" => self.ctx.ids.categories.contains(&id),
                            _ => false,
                        };
                        if known {
                            Ok(id)
                        } else {
                            Err(Fail(DiagKind::Missing))
                        }
                    };
                    match op {
                        Op::Has => Ok(Val::Id(exists(v)?)),
                        _ => Ok(Val::Ids(list(v, exists)?)),
                    }
                }
                _ => match op {
                    Op::Has => Ok(Val::Text(v.as_str().ok_or(BAD)?.to_string())),
                    _ => Ok(Val::Texts(texts(v)?)),
                },
            },
        }
    }

    /// The scalar value expression of a field ([`value_sql`]).
    fn scalar(&mut self, def: &FieldDef) -> String {
        value_sql(def, &mut self.params)
    }

    fn text_val(&mut self, s: &str) -> String {
        self.bind(SqlValue::Text(s.to_string()))
    }

    fn num_val(&mut self, n: f64) -> String {
        self.bind(num_param(n))
    }

    fn list_sql(&mut self, vals: Vec<SqlValue>) -> String {
        let ps: Vec<String> = vals.into_iter().map(|v| self.bind(v)).collect();
        ps.join(", ")
    }

    fn emit(&mut self, def: &FieldDef, op: Op, val: &Val) -> String {
        if def.ty == FieldType::Set {
            return self.emit_set(def, op, val);
        }
        if def.ty == FieldType::Date {
            return self.emit_date(def, op, val);
        }
        let x = self.scalar(def);
        match (op, val) {
            (Op::IsNull, _) => format!("({x} IS NULL)"),
            (Op::IsNotNull, _) => format!("({x} IS NOT NULL)"),
            (Op::Eq, Val::Text(s)) => format!("({x} = {})", self.text_val(s)),
            (Op::Ne, Val::Text(s)) => format!("({x} <> {})", self.text_val(s)),
            (Op::Contains, Val::Text(s)) => {
                format!("(instr(fold({x}), fold({})) > 0)", self.text_val(s))
            }
            (Op::StartsWith, Val::Text(s)) => {
                format!("(instr(fold({x}), fold({})) = 1)", self.text_val(s))
            }
            (Op::In, Val::Texts(list)) => {
                let l = self.list_sql(list.iter().map(|s| SqlValue::Text(s.clone())).collect());
                format!("({x} IN ({l}))")
            }
            (Op::Eq, Val::Id(id)) => format!("({x} = {})", self.bind(SqlValue::Integer(*id))),
            (Op::Ne, Val::Id(id)) => format!("({x} <> {})", self.bind(SqlValue::Integer(*id))),
            (Op::In, Val::Ids(ids)) => {
                let l = self.list_sql(ids.iter().map(|i| SqlValue::Integer(*i)).collect());
                format!("({x} IN ({l}))")
            }
            (Op::Eq, Val::Num(n)) => format!("({x} = {})", self.num_val(*n)),
            (Op::Ne, Val::Num(n)) => format!("({x} <> {})", self.num_val(*n)),
            (Op::Lt, Val::Num(n)) => format!("({x} < {})", self.num_val(*n)),
            (Op::Le, Val::Num(n)) => format!("({x} <= {})", self.num_val(*n)),
            (Op::Gt, Val::Num(n)) => format!("({x} > {})", self.num_val(*n)),
            (Op::Ge, Val::Num(n)) => format!("({x} >= {})", self.num_val(*n)),
            (Op::Between, Val::Range(a, b)) => {
                let (a, b) = (self.num_val(*a), self.num_val(*b));
                format!("({x} BETWEEN {a} AND {b})")
            }
            (Op::In, Val::Nums(list)) => {
                let l = self.list_sql(list.iter().map(|n| num_param(*n)).collect());
                format!("({x} IN ({l}))")
            }
            (Op::Eq, Val::Bool(b)) => {
                format!("({x} = {})", self.bind(SqlValue::Integer(i64::from(*b))))
            }
            // value() only returns shapes that match the op; this arm is never taken
            _ => "NULL".to_string(),
        }
    }

    /// The date table of 5.2 over the stored range `[s, e)`.
    fn emit_date(&mut self, def: &FieldDef, op: Op, val: &Val) -> String {
        // a timestamp is [t, t+1): the simplified forms (`t < B`, `t >= B`, ...)
        let ts = def.is_timestamp();
        let x = self.scalar(def);
        let (s, e) = if ts {
            (x.clone(), String::new())
        } else {
            (format!("lco_date_start({x})"), format!("lco_date_end({x})"))
        };
        match (op, val) {
            (Op::IsNull, _) => format!("({s} IS NULL)"),
            (Op::IsNotNull, _) => format!("({s} IS NOT NULL)"),
            (Op::Eq | Op::Ne, Val::Period(ps, pe)) => {
                let (ps, pe) = (self.num_i(*ps), self.num_i(*pe));
                let inside = if ts {
                    format!("{s} >= {ps} AND {s} < {pe}")
                } else {
                    format!("{s} >= {ps} AND {e} <= {pe}")
                };
                if op == Op::Eq {
                    format!("({inside})")
                } else {
                    format!("(CASE WHEN {s} IS NULL THEN NULL ELSE NOT ({inside}) END)")
                }
            }
            (Op::Lt, Val::Period(ps, _)) => {
                let b = self.num_i(*ps);
                if ts {
                    format!("({s} < {b})")
                } else {
                    format!("({e} <= {b})")
                }
            }
            (Op::Le, Val::Period(_, pe)) => format!("({s} < {})", self.num_i(*pe)),
            (Op::Gt, Val::Period(_, pe)) => format!("({s} >= {})", self.num_i(*pe)),
            (Op::Ge, Val::Period(ps, _)) => {
                let b = self.num_i(*ps);
                if ts {
                    format!("({s} >= {b})")
                } else {
                    format!("({e} > {b})")
                }
            }
            (Op::Between, Val::PeriodSpan(sa, eb)) => {
                let (sa, eb) = (self.num_i(*sa), self.num_i(*eb));
                if ts {
                    format!("({s} >= {sa} AND {s} < {eb})")
                } else {
                    format!("({s} >= {sa} AND {e} <= {eb})")
                }
            }
            (Op::AgeGt, Val::Age(b)) => {
                let b = self.num_i(*b);
                if ts {
                    format!("({s} < {b})")
                } else {
                    format!("({e} <= {b})")
                }
            }
            (Op::AgeLt, Val::Age(b)) => format!("({s} >= {})", self.num_i(*b)),
            _ => "NULL".to_string(),
        }
    }

    fn num_i(&mut self, n: i64) -> String {
        self.bind(SqlValue::Integer(n))
    }

    fn emit_set(&mut self, def: &FieldDef, op: Op, val: &Val) -> String {
        match &def.source {
            Source::Func(template) => {
                if def.known_empty {
                    // D77: "no tags" and "no categories" are known states
                    match op {
                        Op::IsNull => return "0".to_string(),
                        Op::IsNotNull => return "1".to_string(),
                        _ => {}
                    }
                }
                let ids: Vec<i64> = match val {
                    Val::Id(i) => vec![*i],
                    Val::Ids(l) => l.clone(),
                    _ => return "NULL".to_string(),
                };
                let tests: Vec<String> = ids
                    .into_iter()
                    .map(|id| self.member_func(template, id))
                    .collect();
                set_test(op, &tests)
            }
            Source::Custom(def_id) => {
                let known = format!(
                    "EXISTS (SELECT 1 FROM custom_field_multi c WHERE c.game_key = v.game_key AND c.field_id = {})",
                    self.bind(SqlValue::Integer(*def_id))
                );
                let members = self.member_values(val, |e, x| {
                    format!(
                        "EXISTS (SELECT 1 FROM custom_field_multi c WHERE c.game_key = v.game_key AND c.field_id = {} AND c.value = {})",
                        e.bind(SqlValue::Integer(*def_id)),
                        e.bind(SqlValue::Text(x.to_string()))
                    )
                });
                known_wrap(op, &known, &members)
            }
            Source::Members(field) => {
                let known = format!(
                    "EXISTS (SELECT 1 FROM t_field_best b WHERE b.game_key = v.game_key AND b.field = {} AND b.v_text IS NOT NULL)",
                    self.bind(SqlValue::Text(field.clone()))
                );
                let members = self.member_values(val, |e, x| {
                    format!(
                        "EXISTS (SELECT 1 FROM t_field_member m WHERE m.game_key = v.game_key AND m.field = {} AND m.value = {})",
                        e.bind(SqlValue::Text(field.clone())),
                        e.bind(SqlValue::Text(x.to_string()))
                    )
                });
                known_wrap(op, &known, &members)
            }
            Source::Column(_) | Source::FieldValue(_) => "NULL".to_string(),
        }
    }

    fn member_values(
        &mut self,
        val: &Val,
        mut test: impl FnMut(&mut Self, &str) -> String,
    ) -> Vec<String> {
        match val {
            Val::Text(s) => vec![test(self, s)],
            Val::Texts(l) => l.iter().map(|s| test(self, s)).collect(),
            _ => Vec::new(),
        }
    }

    fn member_func(&mut self, template: &str, id: i64) -> String {
        let p = self.bind(SqlValue::Integer(id));
        template.replacen(MEMBER_ID, &p, 1)
    }
}

/// The scalar value expression of a field over `v` (`v_game`): a fixed column, or a fixed subquery with
/// the field's id bound (pushed to `params`, so the text holds only `?N`). The same text serves a rule leaf,
/// a sort key, a group value and a facet value (5.7), so they cannot disagree. A set field has no scalar
/// value: `NULL`. The stale gate is not applied here (see [`gated`]).
pub(crate) fn value_sql(def: &FieldDef, params: &mut Vec<SqlValue>) -> String {
    let text_col = matches!(def.ty, FieldType::Text | FieldType::Enum | FieldType::Date);
    let mut bind = |v: SqlValue| {
        params.push(v);
        format!("?{}", params.len())
    };
    match &def.source {
        Source::Column(c) => (*c).to_string(),
        Source::Custom(id) => {
            let p = bind(SqlValue::Integer(*id));
            if text_col {
                format!(
                    "(SELECT c.v_text FROM custom_field_val c WHERE c.game_key = v.game_key AND c.field_id = {p})"
                )
            } else {
                format!(
                    "(SELECT c.v_num FROM custom_field_val c WHERE c.game_key = v.game_key AND c.field_id = {p})"
                )
            }
        }
        Source::FieldValue(f) => {
            let p = bind(SqlValue::Text(f.clone()));
            if text_col {
                format!(
                    "(SELECT b.v_text FROM t_field_best b WHERE b.game_key = v.game_key AND b.field = {p})"
                )
            } else {
                format!(
                    "(SELECT b.v_num FROM t_field_best b WHERE b.game_key = v.game_key AND b.field = {p})"
                )
            }
        }
        // set sources have no scalar value (their rows are members); NULL keeps a wrong call harmless
        Source::Func(_) | Source::Members(_) => "NULL".to_string(),
    }
}

/// A value expression with the stale gate of D77 for a field that has it: unknown while `cats_stale = 1`.
pub(crate) fn gated(def: &FieldDef, sql: String) -> String {
    if def.stale_gate {
        format!("(CASE WHEN v.cats_stale = 1 THEN NULL ELSE {sql} END)")
    } else {
        sql
    }
}

/// `has`, `has_all`, `has_none` over member tests.
fn set_test(op: Op, tests: &[String]) -> String {
    match op {
        Op::Has | Op::HasAll if !tests.is_empty() => format!("({})", tests.join(" AND ")),
        Op::HasNone if !tests.is_empty() => format!("(NOT ({}))", tests.join(" OR ")),
        _ => "NULL".to_string(),
    }
}

/// A set that is unknown without a value row: each set operator is NULL unless the field is known.
fn known_wrap(op: Op, known: &str, members: &[String]) -> String {
    match op {
        Op::IsNull => format!("(NOT {known})"),
        Op::IsNotNull => format!("({known})"),
        _ => format!("(CASE WHEN {known} THEN {} END)", set_test(op, members)),
    }
}

/// A number as SQLite binds it: an integer when it is whole and fits, else a real.
fn num_param(n: f64) -> SqlValue {
    if n.fract() == 0.0 && n.abs() < 9.0e15 {
        SqlValue::Integer(n as i64)
    } else {
        SqlValue::Real(n)
    }
}

fn num(v: &Value) -> Result<f64, Fail> {
    v.as_f64().filter(|n| n.is_finite()).ok_or(BAD)
}

fn texts(v: &Value) -> Result<Vec<String>, Fail> {
    list(v, |x| x.as_str().map(str::to_string).ok_or(BAD))
}

/// A non-empty list. An empty `in`, `has_all` or `has_none` list is the error `EmptyList` (6.10: the
/// picker needs at least one value; the lead at the rules merge corrected RU-5, which made it a warning).
fn list<T>(v: &Value, each: impl Fn(&Value) -> Result<T, Fail>) -> Result<Vec<T>, Fail> {
    let a = v.as_array().ok_or(BAD)?;
    if a.is_empty() {
        return Err(Fail(DiagKind::EmptyList));
    }
    a.iter().map(each).collect()
}

fn pair<T>(v: &Value, each: impl Fn(&Value) -> Result<T, Fail>) -> Result<(T, T), Fail> {
    match v.as_array().map(Vec::as_slice) {
        Some([a, b]) => Ok((each(a)?, each(b)?)),
        _ => Err(BAD),
    }
}

/// `n` of `{"days": n}`: a whole JSON number from 0 to 36500 (5.2). Anything else, a string `"7"`
/// included, is `None`.
fn whole_days(v: &Value) -> Option<i64> {
    let n = v.as_f64()?;
    if n.fract() != 0.0 || !(0.0..=AGE_MAX_DAYS as f64).contains(&n) {
        return None;
    }
    Some(n as i64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::RegistryInputs;
    use crate::registry::testing::FakeExt;

    fn reg() -> Registry {
        Registry::build(&RegistryInputs {
            custom: &[],
            ext: &FakeExt::default(),
        })
    }

    fn ids() -> Ids {
        let mut i = Ids::default();
        i.tags.extend([1, 2, 12]);
        i.categories.extend([7]);
        i.statuses.insert("plan-to-play".into(), 70);
        i
    }

    fn c(rule: &str) -> Compiled {
        let zone = Zone::fixed_hours(3);
        let ids = ids();
        let ctx = CompileCtx {
            zone: &zone,
            now: 1_795_219_200,
            ids: &ids,
        };
        compile(rule, &reg(), &ctx)
    }

    #[test]
    fn the_example_of_5_1_compiles_with_every_value_bound() {
        let r = c(r#"{ "v": 1, "all": [
            { "field": "core.runner", "op": "in", "value": ["wine", "linux"] },
            { "field": "state.tag", "op": "has", "value": 12 },
            { "field": "core.year", "op": "between", "value": [1990, 1999] },
            { "any": [
                { "field": "state.status", "op": "eq", "value": "plan-to-play" },
                { "field": "play.last_played", "op": "age_gt", "value": {"days": 365} } ] },
            { "field": "play.played", "op": "eq", "value": false } ] }"#);
        assert_eq!(r.state, RuleState::Ok);
        assert!(r.diags.is_empty(), "{:?}", r.diags);
        assert!(r.can_save());
        assert_eq!(
            r.needs,
            Needs {
                play: true,
                field: false
            }
        );
        assert!(r.day_key.is_some());
        assert_eq!(r.params.len(), 8);
        assert_eq!(r.params[0], SqlValue::Text("wine".into()));
        assert_eq!(r.params[2], SqlValue::Integer(12));
        assert_eq!(
            r.params[5],
            SqlValue::Integer(70),
            "the status key is bound as its id"
        );
        assert_eq!(r.params[7], SqlValue::Integer(0));
        assert!(!r.expr.contains("wine") && !r.expr.contains("plan-to-play"));
        for i in 1..=8 {
            assert!(r.expr.contains(&format!("?{i}")));
        }
    }

    #[test]
    fn a_rule_without_age_has_no_day_key() {
        assert!(
            c(r#"{"all":[{"field":"play.played","op":"eq","value":true}]}"#)
                .day_key
                .is_none()
        );
    }

    #[test]
    fn diags_carry_the_node_path() {
        let r = c(
            r#"{"all":[{"field":"core.year","op":"eq","value":1},{"any":[{"field":"nope","op":"eq","value":1}]}]}"#,
        );
        assert_eq!(
            r.diags,
            [NodeDiag {
                path: vec![1, 0],
                kind: DiagKind::Missing,
                message: text::MISSING
            }]
        );
        assert!(
            r.can_save(),
            "a missing node is a warning, not an error (6.10 step 5)"
        );
        assert_eq!(
            r.params.len(),
            1,
            "a failed node leaves no parameter behind"
        );
    }
}
