//! `api.slint` read as data.
//!
//! The Slint interpreter shows a theme's globals only coarsely (a property of type `[Game]` is just
//! "a model"), so struct layouts cannot be introspected. The single shared `api.slint` is the
//! guarantee (spec 5.7). This module parses that same file, so the Rust side that fills the
//! globals (`Row` builders, the mock driver, the app's `wire()`) can never drift from it: a wrong
//! or missing field name is an error with the struct and field named, instead of the interpreter's
//! silent rejection.

use slint::{Brush, Color, Image, ModelRc, VecModel};
use slint_interpreter::{Struct, Value};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub enum Ty {
    String,
    Int,
    Float,
    Bool,
    Color,
    Image,
    Length,
    Duration,
    Array(Box<Ty>),
    Struct(String),
}

impl Ty {
    fn parse(s: &str) -> Ty {
        let s = s.trim();
        if let Some(inner) = s.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
            return Ty::Array(Box::new(Ty::parse(inner)));
        }
        match s {
            "string" => Ty::String,
            "int" => Ty::Int,
            "float" => Ty::Float,
            "bool" => Ty::Bool,
            "color" | "brush" => Ty::Color,
            "image" => Ty::Image,
            "length" => Ty::Length,
            "duration" => Ty::Duration,
            other => Ty::Struct(other.to_string()),
        }
    }

    pub fn accepts(&self, v: &Value) -> bool {
        matches!(
            (self, v),
            (Ty::String, Value::String(_))
                | (
                    Ty::Int | Ty::Float | Ty::Length | Ty::Duration,
                    Value::Number(_)
                )
                | (Ty::Bool, Value::Bool(_))
                | (Ty::Color, Value::Brush(_))
                | (Ty::Image, Value::Image(_))
                | (Ty::Array(_), Value::Model(_))
                | (Ty::Struct(_), Value::Struct(_))
        )
    }

    pub fn name(&self) -> String {
        match self {
            Ty::String => "string".into(),
            Ty::Int => "int".into(),
            Ty::Float => "float".into(),
            Ty::Bool => "bool".into(),
            Ty::Color => "color".into(),
            Ty::Image => "image".into(),
            Ty::Length => "length".into(),
            Ty::Duration => "duration".into(),
            Ty::Array(t) => format!("[{}]", t.name()),
            Ty::Struct(s) => s.clone(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct StructDef {
    pub name: String,
    pub fields: Vec<(String, Ty)>,
}

#[derive(Debug, Clone)]
pub struct PropDef {
    pub name: String,
    pub ty: Ty,
    /// `in`, `out`, `in-out` or `private`
    pub dir: String,
}

#[derive(Debug, Clone, Default)]
pub struct GlobalDef {
    pub name: String,
    pub props: Vec<PropDef>,
    pub callbacks: Vec<String>,
    pub functions: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct ApiSchema {
    pub structs: BTreeMap<String, StructDef>,
    pub globals: Vec<GlobalDef>,
    pub api_major: u32,
    pub api_minor: u32,
}

fn strip_comments(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let b: Vec<char> = src.chars().collect();
    let (mut i, mut in_str) = (0, false);
    while i < b.len() {
        let c = b[i];
        if in_str {
            out.push(c);
            if c == '\\' && i + 1 < b.len() {
                out.push(b[i + 1]);
                i += 1;
            } else if c == '"' {
                in_str = false;
            }
        } else if c == '"' {
            in_str = true;
            out.push(c);
        } else if c == '/' && b.get(i + 1) == Some(&'/') {
            while i < b.len() && b[i] != '\n' {
                i += 1;
            }
            continue;
        } else if c == '/' && b.get(i + 1) == Some(&'*') {
            i += 2;
            while i + 1 < b.len() && !(b[i] == '*' && b[i + 1] == '/') {
                i += 1;
            }
            i += 2;
            continue;
        } else {
            out.push(c);
        }
        i += 1;
    }
    out
}

/// Split a body into statements: ended by `;` at depth 0, or by the `}` that returns to depth 0.
fn statements(body: &str) -> Vec<String> {
    let mut out = vec![];
    let (mut depth, mut cur, mut in_str) = (0i32, String::new(), false);
    let mut chars = body.chars().peekable();
    while let Some(c) = chars.next() {
        if in_str {
            cur.push(c);
            if c == '\\' {
                if let Some(n) = chars.next() {
                    cur.push(n);
                }
            } else if c == '"' {
                in_str = false;
            }
            continue;
        }
        match c {
            '"' => {
                in_str = true;
                cur.push(c);
            }
            '{' => {
                depth += 1;
                cur.push(c);
            }
            '}' => {
                depth -= 1;
                cur.push(c);
                if depth == 0 {
                    out.push(std::mem::take(&mut cur));
                }
            }
            ';' if depth == 0 => out.push(std::mem::take(&mut cur)),
            _ => cur.push(c),
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur);
    }
    out.into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

/// The text between the `{` at `open` and its matching `}`.
fn block_at(src: &str, open: usize) -> Option<&str> {
    let (mut depth, mut in_str) = (0i32, false);
    let bytes = src.as_bytes();
    let mut i = open;
    while i < bytes.len() {
        let c = bytes[i] as char;
        if in_str {
            if c == '\\' {
                i += 1;
            } else if c == '"' {
                in_str = false;
            }
        } else if c == '"' {
            in_str = true;
        } else if c == '{' {
            depth += 1;
        } else if c == '}' {
            depth -= 1;
            if depth == 0 {
                return Some(&src[open + 1..i]);
            }
        }
        i += 1;
    }
    None
}

impl ApiSchema {
    pub fn load(api_slint: &Path) -> Result<ApiSchema, String> {
        let src = std::fs::read_to_string(api_slint)
            .map_err(|e| format!("{}: {e}", api_slint.display()))?;
        Self::parse(&src)
    }

    pub fn parse(src: &str) -> Result<ApiSchema, String> {
        let src = strip_comments(src);
        let mut schema = ApiSchema::default();
        let mut pos = 0;
        while let Some(rel) = src[pos..].find("export ") {
            let start = pos + rel;
            let rest = &src[start + 7..];
            let (kind, after_kw) = if let Some(r) = rest.strip_prefix("struct ") {
                ("struct", r)
            } else if let Some(r) = rest.strip_prefix("global ") {
                ("global", r)
            } else {
                pos = start + 7;
                continue;
            };
            let Some(brace_rel) = after_kw.find('{') else {
                break;
            };
            let name = after_kw[..brace_rel].trim().to_string();
            let open = src.len() - after_kw.len() + brace_rel;
            let Some(body) = block_at(&src, open) else {
                return Err(format!("unterminated {kind} {name}"));
            };
            pos = open + body.len() + 2;
            if kind == "struct" {
                let mut fields = vec![];
                for f in body.split(',') {
                    let f = f.trim();
                    if f.is_empty() {
                        continue;
                    }
                    let Some((n, t)) = f.split_once(':') else {
                        return Err(format!("struct {name}: bad field `{f}`"));
                    };
                    fields.push((n.trim().to_string(), Ty::parse(t)));
                }
                schema
                    .structs
                    .insert(name.clone(), StructDef { name, fields });
            } else {
                let mut g = GlobalDef {
                    name,
                    ..Default::default()
                };
                for st in statements(body) {
                    let head = st.split(['{', ':', '(']).next().unwrap_or("").to_string();
                    let words: Vec<&str> = head.split_whitespace().collect();
                    if let Some(pi) = words.iter().position(|w| *w == "property") {
                        let dir = words[..pi]
                            .iter()
                            .find(|w| matches!(**w, "in" | "out" | "in-out" | "private"))
                            .copied()
                            .unwrap_or("private");
                        // type between the first `<` after `property` and its matching `>`
                        let after = &st[st.find("property").unwrap() + 8..];
                        let Some(lt) = after.find('<') else { continue };
                        let (mut d, mut end) = (0, None);
                        for (i, c) in after[lt..].char_indices() {
                            match c {
                                '<' => d += 1,
                                '>' => {
                                    d -= 1;
                                    if d == 0 {
                                        end = Some(lt + i);
                                        break;
                                    }
                                }
                                _ => {}
                            }
                        }
                        let Some(end) = end else { continue };
                        let ty = Ty::parse(&after[lt + 1..end]);
                        let pname = after[end + 1..]
                            .trim()
                            .split([':', ' ', ';'])
                            .next()
                            .unwrap_or("")
                            .to_string();
                        g.props.push(PropDef {
                            name: pname,
                            ty,
                            dir: dir.to_string(),
                        });
                    } else if let Some(ci) = words.iter().position(|w| *w == "callback") {
                        if let Some(n) = words.get(ci + 1) {
                            g.callbacks.push(n.to_string());
                        }
                    } else if let Some(fi) = words.iter().position(|w| *w == "function")
                        && let Some(n) = words.get(fi + 1)
                    {
                        g.functions.push(n.to_string());
                    }
                }
                schema.globals.push(g);
            }
        }
        if schema.globals.is_empty() {
            return Err("no globals found in api.slint".into());
        }
        for (key, slot) in [
            ("api-major", &mut schema.api_major),
            ("api-minor", &mut schema.api_minor),
        ] {
            let pat = format!("property <int> {key}:");
            if let Some(p) = src.find(&pat) {
                let t = &src[p + pat.len()..];
                *slot = t
                    .trim_start()
                    .split(';')
                    .next()
                    .unwrap_or("0")
                    .trim()
                    .parse()
                    .unwrap_or(0);
            }
        }
        Ok(schema)
    }

    pub fn global(&self, name: &str) -> Option<&GlobalDef> {
        self.globals.iter().find(|g| g.name == name)
    }

    pub fn global_names(&self) -> Vec<String> {
        self.globals.iter().map(|g| g.name.clone()).collect()
    }

    pub fn prop_type(&self, global: &str, prop: &str) -> Option<&Ty> {
        self.global(global)?
            .props
            .iter()
            .find(|p| p.name == prop)
            .map(|p| &p.ty)
    }

    /// The value a property has before the first wire (zero, empty, transparent).
    pub fn default_value(&self, ty: &Ty) -> Value {
        match ty {
            Ty::String => Value::String(Default::default()),
            Ty::Int | Ty::Float | Ty::Length | Ty::Duration => Value::Number(0.0),
            Ty::Bool => Value::Bool(false),
            Ty::Color => Value::Brush(Brush::SolidColor(Color::from_argb_u8(0, 0, 0, 0))),
            Ty::Image => Value::Image(Image::default()),
            Ty::Array(_) => Value::Model(ModelRc::new(VecModel::<Value>::default())),
            Ty::Struct(n) => self.row(n).build(),
        }
    }

    /// Builder for one struct row; unspecified fields get `default_value`.
    pub fn row(&self, struct_name: &str) -> Row<'_> {
        Row {
            schema: self,
            name: struct_name.to_string(),
            fields: BTreeMap::new(),
            errors: vec![],
        }
    }

    /// A model value from rows.
    pub fn model(rows: Vec<Value>) -> Value {
        Value::Model(ModelRc::new(VecModel::from(rows)))
    }
}

thread_local! {
    static STRUCT_FIELDS_SET: std::cell::RefCell<std::collections::BTreeSet<String>> = const { std::cell::RefCell::new(std::collections::BTreeSet::new()) };
}

/// `Struct.field` names written through [`Row::set`] on this thread so far (the mock coverage
/// test reads it: a struct member the mock never writes reads as its default in every test).
pub fn struct_fields_set() -> std::collections::BTreeSet<String> {
    STRUCT_FIELDS_SET.with(|t| t.borrow().clone())
}

pub struct Row<'a> {
    schema: &'a ApiSchema,
    name: String,
    fields: BTreeMap<String, Value>,
    errors: Vec<String>,
}

/// Anything that can become a struct field value.
pub trait IntoValue {
    fn into_value(self) -> Value;
}
impl IntoValue for Value {
    fn into_value(self) -> Value {
        self
    }
}
impl IntoValue for &str {
    fn into_value(self) -> Value {
        Value::String(self.into())
    }
}
impl IntoValue for String {
    fn into_value(self) -> Value {
        Value::String(self.into())
    }
}
impl IntoValue for bool {
    fn into_value(self) -> Value {
        Value::Bool(self)
    }
}
macro_rules! num_into {
    ($($t:ty),*) => {$(impl IntoValue for $t { fn into_value(self) -> Value { Value::Number(self as f64) } })*};
}
num_into!(i32, i64, u32, u64, usize, f32, f64);
impl IntoValue for Image {
    fn into_value(self) -> Value {
        Value::Image(self)
    }
}
impl IntoValue for Color {
    fn into_value(self) -> Value {
        Value::Brush(Brush::SolidColor(self))
    }
}
impl IntoValue for Vec<Value> {
    fn into_value(self) -> Value {
        ApiSchema::model(self)
    }
}
impl IntoValue for Vec<String> {
    fn into_value(self) -> Value {
        ApiSchema::model(self.into_iter().map(|s| Value::String(s.into())).collect())
    }
}
impl IntoValue for Vec<&str> {
    fn into_value(self) -> Value {
        ApiSchema::model(self.into_iter().map(|s| Value::String(s.into())).collect())
    }
}
impl IntoValue for Vec<Image> {
    fn into_value(self) -> Value {
        ApiSchema::model(self.into_iter().map(Value::Image).collect())
    }
}
impl IntoValue for Vec<f32> {
    fn into_value(self) -> Value {
        ApiSchema::model(self.into_iter().map(|n| Value::Number(n as f64)).collect())
    }
}

impl<'a> Row<'a> {
    pub fn set(mut self, field: &str, v: impl IntoValue) -> Self {
        let v = v.into_value();
        match self.schema.structs.get(&self.name) {
            None => self.errors.push(format!("unknown struct `{}`", self.name)),
            Some(def) => match def.fields.iter().find(|(n, _)| n == field) {
                None => self.errors.push(format!(
                    "{}.{field}: no such field (fields: {})",
                    self.name,
                    def.fields
                        .iter()
                        .map(|(n, _)| n.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                )),
                Some((_, ty)) if !ty.accepts(&v) => self.errors.push(format!(
                    "{}.{field}: expected {}, got {v:?}",
                    self.name,
                    ty.name()
                )),
                Some(_) => {
                    STRUCT_FIELDS_SET.with(|t| {
                        t.borrow_mut().insert(format!("{}.{field}", self.name));
                    });
                    self.fields.insert(field.to_string(), v);
                }
            },
        }
        self
    }

    pub fn try_build(self) -> Result<Value, Vec<String>> {
        let Some(def) = self.schema.structs.get(&self.name) else {
            return Err(vec![format!("unknown struct `{}`", self.name)]);
        };
        if !self.errors.is_empty() {
            return Err(self.errors);
        }
        let mut s = Struct::default();
        let mut fields = self.fields;
        for (n, ty) in &def.fields {
            let v = fields
                .remove(n)
                .unwrap_or_else(|| self.schema.default_value(ty));
            s.set_field(n.clone(), v);
        }
        Ok(Value::Struct(s))
    }

    /// Panics with every problem named: a wrong field is a programming error in the caller.
    pub fn build(self) -> Value {
        match self.try_build() {
            Ok(v) => v,
            Err(e) => panic!("api.slint mismatch: {}", e.join("; ")),
        }
    }
}
