//! Declarative settings: manifest `[[setting]]` to a form model, stored values, validation,
//! `visible_if` and "needs setup". The host draws the form with the active theme's Form
//! components (owner `ext:<id>`); extensions have no UI code.

use crate::manifest::{Choice, Manifest, Setting, VisibleOp, parse_visible_if};
use serde::Serialize;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashSet};
use std::path::Path;

/// A row for the theme's form (the Rust side of `FormRow`). `secret_set` only says whether a
/// key exists; the value is never part of the model.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct FormRow {
    pub key: String,
    pub kind: String,
    pub label: String,
    pub help: String,
    pub value: Value,
    pub secret_set: bool,
    pub options: Vec<Choice>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub step: Option<f64>,
    pub unit: String,
    pub placeholder: String,
    pub required: bool,
    pub visible: bool,
    /// A required setting without a value.
    pub missing: bool,
    /// A change goes through the app's confirmation window first ([`asks_confirm`]).
    pub asks_confirm: bool,
}

/// The setting types whose change needs no question (protocol.md 9.1).
pub const PLAIN_SETTING_TYPES: &[&str] = &[
    "toggle",
    "text",
    "number",
    "select",
    "multiselect",
    "secret",
    "button",
    "section",
    "info",
];

/// Does a change of a setting of declared type `ty` go through the app's confirmation window
/// (spec 4.4, 8.4; protocol.md 9.1)? Yes for `path` and for any type this app does not know (a
/// newer manifest's type is gated until the list is updated); no for the plain types. Decided by
/// the declared type only, never by the setting's key or label.
pub fn asks_confirm(ty: &str) -> bool {
    !PLAIN_SETTING_TYPES.contains(&ty)
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum SettingError {
    #[error("unknown setting \"{0}\"")]
    Unknown(String),
    #[error("{0}")]
    Invalid(String),
}

const VALUE_TYPES: &[&str] = &["toggle", "text", "number", "select", "multiselect", "path"];

fn is_value_type(t: &str) -> bool {
    VALUE_TYPES.contains(&t)
}

/// Stored values (non-secret) as a map.
pub fn load(path: &Path) -> Map<String, Value> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|t| toml::from_str::<toml::Value>(&t).ok())
        .and_then(|v| serde_json::to_value(v).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default()
}

pub fn save(path: &Path, m: &Map<String, Value>) -> std::io::Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let t = toml::to_string(&Value::Object(m.clone())).map_err(std::io::Error::other)?;
    // a name of its own per write: two writers never share one temporary file
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let tmp = path.with_extension(format!(
        "toml.{}.{}.tmp",
        std::process::id(),
        N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    std::fs::write(&tmp, t)?;
    std::fs::rename(tmp, path)
}

/// Every non-secret value setting with the manifest default applied where nothing is stored.
/// This is the `settings` object of `initialize`.
pub fn effective(m: &Manifest, stored: &Map<String, Value>) -> Map<String, Value> {
    let mut out = Map::new();
    for s in m.settings.iter().filter(|s| is_value_type(&s.ty)) {
        let v = stored
            .get(&s.key)
            .cloned()
            .or_else(|| s.default.clone())
            .or_else(|| match s.ty.as_str() {
                "toggle" => Some(Value::Bool(false)),
                "multiselect" => Some(Value::Array(vec![])),
                _ => None,
            });
        if let Some(v) = v {
            out.insert(s.key.clone(), v);
        }
    }
    out
}

fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Number(n)) => n.as_f64().map(|f| f != 0.0).unwrap_or(false),
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::Object(o)) => !o.is_empty(),
    }
}

fn as_text(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Bool(b)) => b.to_string(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

/// Evaluate a `visible_if` expression over the effective values (and the set of secrets that have a value).
pub fn visible(expr: &str, values: &Map<String, Value>, secrets_set: &HashSet<String>) -> bool {
    let Some((key, op, rhs)) = parse_visible_if(expr) else {
        return true;
    };
    let has_secret = secrets_set.contains(&key);
    let v = values.get(&key);
    match op {
        VisibleOp::Truthy => truthy(v) || has_secret,
        VisibleOp::Not => !(truthy(v) || has_secret),
        VisibleOp::Eq => as_text(v) == rhs.unwrap_or_default(),
        VisibleOp::Ne => as_text(v) != rhs.unwrap_or_default(),
    }
}

/// Labels of required settings that have no value yet.
pub fn needs_setup(
    m: &Manifest,
    stored: &Map<String, Value>,
    secrets_set: &HashSet<String>,
) -> Vec<String> {
    let eff = effective(m, stored);
    m.settings
        .iter()
        .filter(|s| s.required && is_missing(s, &eff, secrets_set))
        .map(|s| s.label.clone())
        .collect()
}

fn is_missing(s: &Setting, eff: &Map<String, Value>, secrets_set: &HashSet<String>) -> bool {
    match s.ty.as_str() {
        "secret" => !secrets_set.contains(&s.key),
        "toggle" | "button" | "section" | "info" => false,
        _ => !truthy(eff.get(&s.key)) && !matches!(eff.get(&s.key), Some(Value::Number(_))),
    }
}

pub fn form(
    m: &Manifest,
    stored: &Map<String, Value>,
    secrets_set: &HashSet<String>,
) -> Vec<FormRow> {
    let eff = effective(m, stored);
    m.settings
        .iter()
        .map(|s| FormRow {
            key: s.key.clone(),
            kind: s.ty.clone(),
            label: s.label.clone(),
            help: s.help.clone(),
            value: if s.ty == "secret" {
                Value::Null
            } else {
                eff.get(&s.key).cloned().unwrap_or(Value::Null)
            },
            secret_set: s.ty == "secret" && secrets_set.contains(&s.key),
            options: s.options.clone(),
            min: s.min,
            max: s.max,
            step: s.step,
            unit: s.unit.clone(),
            placeholder: s.placeholder.clone(),
            required: s.required,
            visible: s
                .visible_if
                .as_deref()
                .map(|e| visible(e, &eff, secrets_set))
                .unwrap_or(true),
            missing: s.required && is_missing(s, &eff, secrets_set),
            asks_confirm: asks_confirm(&s.ty),
        })
        .collect()
}

/// Check a new value against the setting's type and limits; returns the value to store.
pub fn validate(m: &Manifest, key: &str, value: &Value) -> Result<Value, SettingError> {
    let s = m
        .setting(key)
        .ok_or_else(|| SettingError::Unknown(key.into()))?;
    let bad = |t: &str| SettingError::Invalid(format!("\"{}\" needs {t}", s.label));
    match s.ty.as_str() {
        "toggle" => value
            .as_bool()
            .map(Value::Bool)
            .ok_or_else(|| bad("on or off")),
        "text" | "path" => {
            let t = value.as_str().ok_or_else(|| bad("text"))?;
            if t.len() > 2000 || t.contains('\n') && s.ty == "path" {
                return Err(bad("shorter single-line text"));
            }
            Ok(value.clone())
        }
        "number" => {
            let n = value.as_f64().ok_or_else(|| bad("a number"))?;
            if let Some(lo) = s.min
                && n < lo
            {
                return Err(SettingError::Invalid(format!(
                    "\"{}\" must be at least {lo}",
                    s.label
                )));
            }
            if let Some(hi) = s.max
                && n > hi
            {
                return Err(SettingError::Invalid(format!(
                    "\"{}\" must be at most {hi}",
                    s.label
                )));
            }
            Ok(value.clone())
        }
        "select" => {
            let t = value.as_str().ok_or_else(|| bad("one of the options"))?;
            if s.options.iter().any(|o| o.value == t) {
                Ok(value.clone())
            } else {
                Err(bad("one of the options"))
            }
        }
        "multiselect" => {
            let a = value.as_array().ok_or_else(|| bad("a list of options"))?;
            for x in a {
                let t = x.as_str().ok_or_else(|| bad("a list of options"))?;
                if !s.options.iter().any(|o| o.value == t) {
                    return Err(bad("only listed options"));
                }
            }
            Ok(value.clone())
        }
        "secret" => {
            let t = value.as_str().ok_or_else(|| bad("text"))?;
            if t.is_empty() || t.len() > 4096 {
                return Err(bad("a value of 1 to 4096 characters"));
            }
            Ok(value.clone())
        }
        _ => Err(SettingError::Invalid(format!(
            "\"{}\" cannot be set",
            s.label
        ))),
    }
}

/// Which stored keys to keep when the manifest changes (drop settings that no longer exist).
pub fn prune(m: &Manifest, stored: &mut Map<String, Value>) {
    let keys: BTreeMap<&str, ()> = m.settings.iter().map(|s| (s.key.as_str(), ())).collect();
    stored.retain(|k, _| keys.contains_key(k.as_str()));
}
