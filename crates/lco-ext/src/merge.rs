//! Field values: validation against their kind, display formatting, and the merge rule
//! (protocol.md sections 8.2 and 11.4). Pure functions, so every rule has a unit test.
//!
//! Merge: per field take the non-empty value of the source with the highest `priority`; ties go
//! to the newest `as_of`; a user override beats everything; every merged value keeps its source.
//! `x.*` fields have one owner and are not merged. Nothing is ever filled in: a field with no
//! value from any source is absent from the result ("unknown").

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// What a source returns for one field (`FieldValue`, protocol.md 8.2).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FieldValue {
    pub value: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secondary: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub as_of: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence: Option<f64>,
}

pub const KINDS: &[&str] = &[
    "text", "number", "duration", "date", "tier", "list", "rating", "url", "progress", "chip",
    "bool",
];

/// Is the value "nothing"? Empty means unknown, never zero-as-unknown for numbers.
pub fn is_empty(v: &Value) -> bool {
    match v {
        Value::Null => true,
        Value::String(s) => s.trim().is_empty(),
        // a list of blank strings is nothing, not a value that outranks a real one
        Value::Array(a) => a
            .iter()
            .all(|x| x.as_str().is_some_and(|s| s.trim().is_empty())),
        Value::Object(o) => o.is_empty(),
        _ => false,
    }
}

/// The longest `text` or `secondary` a source may give (the display text of a value).
pub const TEXT_MAX: usize = 200;
const URL_MAX: usize = 2000;
const ICON_MAX: usize = 40;

/// A list value without its blank strings.
pub fn drop_blank_items(v: &mut Value) {
    if let Value::Array(a) = v {
        a.retain(|x| x.as_str().is_none_or(|s| !s.trim().is_empty()));
    }
}

fn valid_date(s: &str) -> bool {
    let p: Vec<&str> = s.split('-').collect();
    let num = |x: &str, len: usize| x.len() == len && x.chars().all(|c| c.is_ascii_digit());
    match p.as_slice() {
        [y] => num(y, 4),
        [y, m] => num(y, 4) && num(m, 2) && (1..=12).contains(&m.parse::<u32>().unwrap_or(0)),
        [y, m, d] => {
            num(y, 4)
                && num(m, 2)
                && num(d, 2)
                && (1..=12).contains(&m.parse::<u32>().unwrap_or(0))
                && (1..=31).contains(&d.parse::<u32>().unwrap_or(0))
        }
        _ => false,
    }
}

/// Does `value` fit `kind`? A value that does not match drops the field.
pub fn validate(kind: &str, v: &FieldValue) -> Result<(), String> {
    let val = &v.value;
    let bad = |m: &str| Err(format!("{m} (kind {kind})"));
    match kind {
        "text" => match val.as_str() {
            Some(s) if s.chars().count() <= 2000 => {}
            Some(_) => return bad("text is longer than 2000 characters"),
            None => return bad("value is not a string"),
        },
        "number" => {
            if !val.as_f64().is_some_and(f64::is_finite) {
                return bad("value is not a number");
            }
        }
        "duration" => match val.as_f64() {
            Some(n) if n >= 0.0 && n.is_finite() => {}
            _ => return bad("value must be seconds (a number, 0 or more)"),
        },
        "date" => match val.as_str() {
            Some(s) if valid_date(s) => {}
            _ => return bad("value must be an ISO date like 2021-03-12, 2021-03 or 2021"),
        },
        "tier" | "chip" => match val.as_str() {
            Some(s) if !s.is_empty() && s.chars().count() <= 60 => {}
            _ => return bad("value must be a short string"),
        },
        "list" => match val.as_array() {
            Some(a)
                if a.len() <= 50
                    && a.iter()
                        .all(|x| x.as_str().is_some_and(|s| s.chars().count() <= 200)) => {}
            _ => return bad("value must be a list of up to 50 strings"),
        },
        "rating" => match val.as_f64() {
            Some(n) if (0.0..=100.0).contains(&n) => {}
            _ => return bad("value must be a number from 0 to 100"),
        },
        "url" => match val.as_str() {
            Some(s) if s.starts_with("https://") && s.len() <= 2000 => {}
            _ => return bad("value must be an https URL"),
        },
        "progress" => match val.as_f64() {
            Some(n) if (0.0..=1.0).contains(&n) => {}
            _ => return bad("value must be a number from 0 to 1"),
        },
        "bool" => {
            if !val.is_boolean() {
                return bad("value must be true or false");
            }
        }
        _ => return Err(format!("unknown kind {kind}")),
    }
    if let Some(c) = &v.color
        && !(c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|x| x.is_ascii_hexdigit()))
    {
        return Err("color must look like #rrggbb".into());
    }
    if let Some(u) = &v.url
        && (!u.starts_with("https://") || u.len() > URL_MAX)
    {
        return Err(format!(
            "url must be https and at most {URL_MAX} characters"
        ));
    }
    for (name, t) in [("text", &v.text), ("secondary", &v.secondary)] {
        if let Some(t) = t
            && (t.chars().count() > TEXT_MAX
                || t.chars().any(crate::manifest::is_unsafe_display_char))
        {
            return Err(format!(
                "{name} must be at most {TEXT_MAX} characters, with no control characters"
            ));
        }
    }
    if let Some(i) = &v.icon
        && (i.len() > ICON_MAX
            || !i
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')))
    {
        return Err(format!(
            "icon must be a short name of letters, digits, - _ . (at most {ICON_MAX})"
        ));
    }
    Ok(())
}

/// Guess a kind from the JSON type when neither the value nor the registry names one.
pub fn infer_kind(v: &Value) -> &'static str {
    match v {
        Value::Bool(_) => "bool",
        Value::Number(_) => "number",
        Value::Array(_) => "list",
        _ => "text",
    }
}

fn group(n: i64) -> String {
    let s = n.abs().to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}

/// Default display text of a value (English; `text` from the source overrides it).
pub fn display(kind: &str, v: &FieldValue) -> String {
    if let Some(t) = &v.text
        && !t.is_empty()
    {
        return t.clone();
    }
    let val = &v.value;
    match kind {
        "duration" => {
            let s = val.as_f64().unwrap_or(0.0);
            if s >= 3600.0 {
                let h = s / 3600.0;
                if (h - h.round()).abs() < 0.05 || h >= 100.0 {
                    format!("{} h", h.round() as i64)
                } else {
                    format!("{h:.1} h")
                }
            } else if s >= 60.0 {
                format!("{} min", (s / 60.0).round() as i64)
            } else {
                format!("{} s", s.round() as i64)
            }
        }
        "number" => {
            let n = val.as_f64().unwrap_or(0.0);
            if n.fract() == 0.0 {
                group(n as i64)
            } else {
                format!("{n:.2}")
            }
        }
        "date" => val.as_str().unwrap_or("").to_string(),
        "tier" => {
            let s = val.as_str().unwrap_or("");
            let mut c = s.chars();
            c.next()
                .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                .unwrap_or_default()
        }
        "list" => val
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default(),
        "rating" => format!("{}", val.as_f64().unwrap_or(0.0).round() as i64),
        "progress" => format!("{}%", (val.as_f64().unwrap_or(0.0) * 100.0).round() as i64),
        "bool" => {
            if val.as_bool().unwrap_or(false) {
                "Yes".into()
            } else {
                "No".into()
            }
        }
        _ => val.as_str().unwrap_or("").to_string(),
    }
}

/// One source's value for a field.
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub source: String,
    pub priority: i64,
    pub value: FieldValue,
    pub kind: String,
    /// The user's own value (beats everything).
    pub user: bool,
    /// Came from the cache after the source failed or its ttl passed.
    pub stale: bool,
    /// When the host got this value from the source (the cache row's `fetched_at`). Not the
    /// same as `value.as_of`, which is the date the source says the value is from.
    pub fetched_at: Option<i64>,
}

/// The result for one field.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Merged {
    pub field: String,
    pub kind: String,
    pub value: Value,
    pub display: String,
    pub secondary: Option<String>,
    pub url: Option<String>,
    pub color: Option<String>,
    pub icon: Option<String>,
    pub source: String,
    pub as_of: Option<i64>,
    /// When the host fetched it (see [`Candidate::fetched_at`]); `None` for the user's own value.
    pub fetched_at: Option<i64>,
    pub stale: bool,
    pub user_override: bool,
    /// Provenance of the values that lost: `(source, display)`.
    pub others: Vec<(String, String)>,
}

/// The user's own value (text or number, as `field_value` stores it) turned into a value of the
/// field's kind: a list is split at commas and line breaks, a number is parsed, a yes/no is
/// read. `None` when it does not fit the kind (the override is then ignored, not shown wrong).
pub fn coerce_override(kind: &str, text: Option<&str>, num: Option<f64>) -> Option<FieldValue> {
    let value = match kind {
        "number" | "duration" | "rating" | "progress" => {
            let n = num.or_else(|| text.and_then(|t| t.trim().parse::<f64>().ok()))?;
            serde_json::Number::from_f64(n).map(Value::Number)?
        }
        "bool" => match (text.map(|t| t.trim().to_ascii_lowercase()), num) {
            (Some(t), _) if matches!(t.as_str(), "true" | "yes" | "1") => Value::Bool(true),
            (Some(t), _) if matches!(t.as_str(), "false" | "no" | "0") => Value::Bool(false),
            (None, Some(n)) => Value::Bool(n != 0.0),
            _ => return None,
        },
        "list" => {
            let items: Vec<Value> = text?
                .split([',', '\n'])
                .map(str::trim)
                .filter(|x| !x.is_empty())
                .map(|x| Value::String(x.to_string()))
                .collect();
            Value::Array(items)
        }
        _ => match (text, num) {
            (Some(t), _) => Value::String(t.trim().to_string()),
            (None, Some(n)) => Value::String(n.to_string()),
            _ => return None,
        },
    };
    let fv = FieldValue {
        value,
        kind: Some(kind.to_string()),
        ..Default::default()
    };
    if is_empty(&fv.value) || validate(kind, &fv).is_err() {
        return None;
    }
    Some(fv)
}

/// "just now", "5 min ago", "3 days ago": how old a saved value is.
pub fn age_text(now: i64, fetched_at: i64) -> String {
    let d = (now - fetched_at).max(0);
    let (n, unit) = match d {
        0..=59 => return "just now".into(),
        60..=3599 => (d / 60, "min"),
        3600..=86_399 => (d / 3600, "h"),
        86_400..=5_183_999 => (d / 86_400, "day"),
        _ => (d / 2_592_000, "month"),
    };
    let plural = if unit == "day" || unit == "month" {
        if n == 1 { "" } else { "s" }
    } else {
        ""
    };
    format!("{n} {unit}{plural} ago")
}

/// Owner of an `x.<ext-id>.<name>` field: everything between `x.` and the last dot.
pub fn owner_of(field: &str) -> Option<&str> {
    let rest = field.strip_prefix("x.")?;
    rest.rsplit_once('.').map(|(o, _)| o)
}

/// The value shown for one field: the user's own value first, then the candidate's priority
/// (the caller gives a source the rule engine does not count 0), then the newest `as_of` (none
/// is oldest), then the newest `fetched_at`, then the source name. That is the order of the
/// rule engine's `t_field_best` and `best_value` (spec 5.4), so the Details page shows the value
/// that rules, facets, groups and badges use.
pub fn merge_field(field: &str, cands: &[Candidate]) -> Option<Merged> {
    let owner = owner_of(field);
    let mut live: Vec<&Candidate> = cands
        .iter()
        .filter(|c| !is_empty(&c.value.value))
        .filter(|c| c.user || owner.is_none_or(|o| c.source == o))
        .collect();
    if live.is_empty() {
        return None;
    }
    live.sort_by(|a, b| {
        b.user
            .cmp(&a.user)
            .then(b.priority.cmp(&a.priority))
            .then(b.value.as_of.cmp(&a.value.as_of))
            .then(b.fetched_at.cmp(&a.fetched_at))
            .then(a.source.cmp(&b.source))
    });
    let win = live[0];
    let others = live[1..]
        .iter()
        .map(|c| (c.source.clone(), display(&c.kind, &c.value)))
        .collect();
    Some(Merged {
        field: field.to_string(),
        kind: win.kind.clone(),
        value: win.value.value.clone(),
        display: display(&win.kind, &win.value),
        secondary: win.value.secondary.clone(),
        url: win.value.url.clone(),
        color: win.value.color.clone(),
        icon: win.value.icon.clone(),
        source: win.source.clone(),
        as_of: win.value.as_of,
        fetched_at: win.fetched_at,
        stale: win.stale,
        user_override: win.user,
        others,
    })
}

#[cfg(test)]
#[path = "merge_tests.rs"]
mod tests;
