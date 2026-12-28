//! Extension values by kind (phase 4 spec 8.1, 5.4; ledger r27-DM-2): one place that says what an
//! answer's value means for its field, and what is unknown.
//!
//! * [`value`] turns a value of a field into a [`Typed`] value, or `None` when the value is
//!   unknown: an empty text, a duration or a size of 0, an edition "standard", a tier this app
//!   does not know. The Details page builds its typed fields from it (`Field::duration`, `size`,
//!   `date`, `edition` ... in `lco-ui`), so a source that has no time for a game never shows "0 h".
//! * [`field_row`] is the write-time kind check of `field_value` (spec 5.4): the shape the
//!   registry kind needs (`number`, `duration`, `progress`, `rating`: a finite number in `v_num`;
//!   `text`, `url`, `tier`, `chip`, `date`: `v_text`; `bool`: 0 or 1 in `v_num`; `list`: a JSON
//!   array of distinct NFC strings in `v_text`). A value of the wrong shape is not stored; the
//!   caller logs one line naming the extension and the field. A text value is stored as the
//!   typed key [`value`] gives: a tier and the core `controller_support` chip lower case
//!   ("Gold" and "gold" are one key), other text trimmed.
//!
//! The same rule decides both, so the rules (over `field_value`) and the Details page never
//! disagree about whether a game has a value, or which value it is.

use crate::merge::{self, FieldValue};
use lco_state::store::FieldRow;
use serde_json::Value;

/// Most members of a stored `list` value, and the longest member (spec 8.1).
pub const LIST_MAX_ITEMS: usize = 50;
pub const LIST_ITEM_MAX_CHARS: usize = 200;

/// The ProtonDB tiers this app knows (the `protondb_tier` core field); any other text is unknown.
pub const PROTONDB_TIERS: &[&str] = &["platinum", "gold", "silver", "bronze", "borked"];

/// A field value with its meaning. Each variant maps to one typed constructor of the Details page.
#[derive(Debug, Clone, PartialEq)]
pub enum Typed {
    /// Seconds, above 0 (`Field::duration`).
    Duration {
        secs: i64,
    },
    /// Bytes, above 0 (`Field::size`; the core field `disk_size`).
    Size {
        bytes: u64,
    },
    /// An ISO date as the source wrote it: `YYYY`, `YYYY-MM` or `YYYY-MM-DD` (never moved by a
    /// time zone).
    Date {
        iso: String,
    },
    /// An edition marker that is not the standard edition (`Field::edition`).
    Edition {
        marker: String,
    },
    /// A tier, lower case (`Field::tier`).
    Tier {
        tier: String,
    },
    /// `full`, `partial` or `none` (`Field::controller`; the core field `controller_support`).
    Controller {
        support: String,
    },
    /// Game modes, blank entries dropped (`Field::modes`; the core field `game_modes`).
    Modes {
        items: Vec<String>,
    },
    Number(f64),
    /// 0 to 1.
    Progress(f64),
    /// 0 to 100.
    Rating(f64),
    Bool(bool),
    Text(String),
    Url(String),
    Chip(String),
    List(Vec<String>),
}

fn text_of(v: &Value) -> Option<String> {
    let t = v.as_str()?.trim();
    (!t.is_empty()).then(|| t.to_string())
}

fn finite(v: &Value) -> Option<f64> {
    v.as_f64().filter(|n| n.is_finite())
}

fn items_of(v: &Value) -> Option<Vec<String>> {
    let items: Vec<String> = v
        .as_array()?
        .iter()
        .filter_map(|x| x.as_str())
        .map(str::trim)
        .filter(|x| !x.is_empty())
        .map(String::from)
        .collect();
    (!items.is_empty()).then_some(items)
}

/// The meaning of `v` for the field `field` of kind `kind`, or `None` when the value is unknown
/// (empty, zero where zero means "no data", or not of the kind's shape). `kind` is the
/// registry's kind (the host never takes a kind from the extension for a field it knows).
pub fn value(field: &str, kind: &str, v: &Value) -> Option<Typed> {
    // the core fields that have their own typed constructor
    match field {
        "disk_size" => {
            let n = finite(v)?;
            return (n >= 1.0).then_some(Typed::Size { bytes: n as u64 });
        }
        "edition" => {
            let m = text_of(v)?;
            let standard =
                m.eq_ignore_ascii_case("standard") || m.eq_ignore_ascii_case("standard edition");
            return (!standard).then_some(Typed::Edition { marker: m });
        }
        "controller_support" => {
            let s = text_of(v)?.to_lowercase();
            return matches!(s.as_str(), "full" | "partial" | "none")
                .then_some(Typed::Controller { support: s });
        }
        "protondb_tier" => {
            let t = text_of(v)?.to_lowercase();
            return PROTONDB_TIERS
                .contains(&t.as_str())
                .then_some(Typed::Tier { tier: t });
        }
        "game_modes" => return items_of(v).map(|items| Typed::Modes { items }),
        _ => {}
    }
    match kind {
        "duration" => {
            let s = finite(v)?.round();
            // a source with no time for a game answers 0: that is unknown, not "0 min"
            (s >= 1.0).then_some(Typed::Duration { secs: s as i64 })
        }
        "date" => {
            let t = text_of(v)?;
            merge::validate(
                "date",
                &FieldValue {
                    value: Value::String(t.clone()),
                    ..Default::default()
                },
            )
            .is_ok()
            .then_some(Typed::Date { iso: t })
        }
        "number" => finite(v).map(Typed::Number),
        "progress" => finite(v)
            .filter(|n| (0.0..=1.0).contains(n))
            .map(Typed::Progress),
        "rating" => finite(v)
            .filter(|n| (0.0..=100.0).contains(n))
            .map(Typed::Rating),
        "bool" => v.as_bool().map(Typed::Bool),
        "tier" => text_of(v).map(|t| Typed::Tier {
            tier: t.to_lowercase(),
        }),
        "chip" => text_of(v).map(Typed::Chip),
        "url" => text_of(v).map(Typed::Url),
        "list" => items_of(v).map(Typed::List),
        _ => text_of(v).map(Typed::Text),
    }
}

/// NFC form of a text (spec 8.1: list members are distinct NFC strings).
pub fn nfc(s: &str) -> String {
    icu_normalizer::ComposingNormalizerBorrowed::new_nfc()
        .normalize(s)
        .into_owned()
}

/// Why a value cannot be stored for a field of `kind`: the wrong JSON shape for the kind.
fn shape_error(kind: &str, v: &Value) -> Option<String> {
    let ok = match kind {
        "number" | "duration" | "progress" | "rating" => finite(v).is_some(),
        "text" | "url" | "tier" | "chip" | "date" => v.is_string(),
        "bool" => v.is_boolean(),
        "list" => v.as_array().is_some_and(|a| {
            a.len() <= LIST_MAX_ITEMS
                && a.iter().all(|x| {
                    x.as_str()
                        .is_some_and(|s| s.chars().count() <= LIST_ITEM_MAX_CHARS)
                })
        }),
        _ => false,
    };
    (!ok).then(|| match kind {
        "number" | "duration" | "progress" | "rating" => {
            format!("a {kind} field needs a finite number")
        }
        "bool" => "a bool field needs true or false".into(),
        "list" => format!(
            "a list field needs at most {LIST_MAX_ITEMS} strings of at most {LIST_ITEM_MAX_CHARS} characters"
        ),
        "text" | "url" | "tier" | "chip" | "date" => format!("a {kind} field needs a string"),
        other => format!("the kind \"{other}\" is not one this app stores"),
    })
}

/// The `field_value` row for one value a source gave (the write-time kind check, spec 5.4).
/// `Ok(None)`: the value is unknown (empty, a 0 duration ...) and nothing is stored; `Err`: the
/// value has the wrong shape for `kind` and is not stored (the caller logs the line).
pub fn field_row(
    field: &str,
    kind: &str,
    source: &str,
    fv: &FieldValue,
    fetched_at: i64,
) -> Result<Option<FieldRow>, String> {
    if let Some(e) = shape_error(kind, &fv.value) {
        return Err(e);
    }
    let Some(t) = value(field, kind, &fv.value) else {
        return Ok(None);
    };
    // what is stored is the typed meaning, not the source's spelling: a tier "Gold" and "gold"
    // are one key ("gold"), so the rules (which compare keys exactly, spec 5.2) and the Details
    // page agree; `display` keeps the source's words
    let (v_text, v_num) = match (kind, &t) {
        ("bool", Typed::Bool(b)) => (None, Some(if *b { 1.0 } else { 0.0 })),
        ("number" | "duration" | "progress" | "rating", _) => (None, finite(&fv.value)),
        ("list", Typed::List(items) | Typed::Modes { items }) => {
            let mut seen = std::collections::BTreeSet::new();
            let members: Vec<String> = items
                .iter()
                .map(|s| nfc(s))
                .filter(|s| seen.insert(s.clone()))
                .collect();
            (
                Some(serde_json::to_string(&members).unwrap_or_default()),
                None,
            )
        }
        (_, Typed::Tier { tier: s })
        | (_, Typed::Controller { support: s })
        | (_, Typed::Edition { marker: s })
        | (_, Typed::Date { iso: s })
        | (_, Typed::Text(s) | Typed::Url(s) | Typed::Chip(s)) => (Some(s.clone()), None),
        _ => (fv.value.as_str().map(|s| s.trim().to_string()), None),
    };
    Ok(Some(FieldRow {
        field: field.into(),
        source: source.into(),
        v_text,
        v_num,
        display: Some(merge::display(kind, fv)),
        override_: false,
        fetched_at,
        as_of: fv.as_of,
        confidence: fv.confidence,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fv(v: Value) -> FieldValue {
        FieldValue {
            value: v,
            ..Default::default()
        }
    }

    #[test]
    fn zero_and_empty_are_unknown_for_the_typed_fields() {
        assert_eq!(value("hltb_main", "duration", &json!(0)), None);
        assert_eq!(value("hltb_main", "duration", &json!(0.4)), None);
        assert_eq!(
            value("hltb_main", "duration", &json!(5400)),
            Some(Typed::Duration { secs: 5400 })
        );
        assert_eq!(value("disk_size", "number", &json!(0)), None);
        assert_eq!(
            value("disk_size", "number", &json!(1_073_741_824u64)),
            Some(Typed::Size {
                bytes: 1_073_741_824
            })
        );
        assert_eq!(value("edition", "text", &json!("")), None);
        assert_eq!(value("edition", "text", &json!("Standard Edition")), None);
        assert_eq!(value("release_date", "date", &json!("  ")), None);
        assert_eq!(value("release_date", "date", &json!("2021-13")), None);
        assert_eq!(value("protondb_tier", "text", &json!("pending")), None);
        assert_eq!(value("game_modes", "list", &json!(["", " "])), None);
        // a plain number keeps its 0: only the typed fields read 0 as "no data"
        assert_eq!(
            value("x.a.b", "number", &json!(0)),
            Some(Typed::Number(0.0))
        );
    }

    #[test]
    fn the_stored_text_is_the_typed_key() {
        // spec 5.2 compares enum keys exactly and 8.1 makes a facet's options the distinct
        // stored values: "Gold" from one source and "gold" from another are one tier, stored as
        // the key that value() gives, so a rule `in ["gold"]` and the Details page agree
        for (field, kind, sent, key) in [
            ("x.a.t", "tier", " Gold ", "gold"),
            ("x.a.t", "tier", "gold", "gold"),
            ("x.a.t", "tier", "GOLD", "gold"),
            ("protondb_tier", "tier", "Platinum", "platinum"),
            ("controller_support", "chip", "Full", "full"),
            ("controller_support", "chip", "partial", "partial"),
        ] {
            let typed_key = match value(field, kind, &json!(sent)) {
                Some(Typed::Tier { tier }) => tier,
                Some(Typed::Controller { support }) => support,
                other => panic!("{field} {sent:?}: {other:?}"),
            };
            assert_eq!(typed_key, key);
            let r = field_row(field, kind, "a", &fv(json!(sent)), 9)
                .unwrap()
                .unwrap();
            assert_eq!(r.v_text.as_deref(), Some(key), "{field} {sent:?}");
        }
        // the display is still the source's words, as the Details page shows them
        let r = field_row("x.a.t", "tier", "a", &fv(json!("gold")), 9)
            .unwrap()
            .unwrap();
        assert_eq!(r.display.as_deref(), Some("Gold"));
        // other text keeps its case, trimmed
        let r = field_row("x.a.c", "chip", "a", &fv(json!(" Co-op ")), 9)
            .unwrap()
            .unwrap();
        assert_eq!(r.v_text.as_deref(), Some("Co-op"));
        let r = field_row("edition", "text", "a", &fv(json!(" Deluxe Edition ")), 9)
            .unwrap()
            .unwrap();
        assert_eq!(r.v_text.as_deref(), Some("Deluxe Edition"));
        // the core list `game_modes` (typed as Modes) is stored like any list: blank members
        // dropped, a JSON array
        let r = field_row(
            "game_modes",
            "list",
            "a",
            &fv(json!(["Single-player", " ", "Co-op"])),
            9,
        )
        .unwrap()
        .unwrap();
        assert_eq!(
            (r.v_text.as_deref(), r.v_num),
            (Some("[\"Single-player\",\"Co-op\"]"), None)
        );
    }

    #[test]
    fn rows_follow_the_registry_kind() {
        let r = field_row("x.a.n", "number", "a", &fv(json!(4.5)), 9)
            .unwrap()
            .unwrap();
        assert_eq!((r.v_text, r.v_num), (None, Some(4.5)));
        let r = field_row("x.a.t", "tier", "a", &fv(json!(" Gold ")), 9)
            .unwrap()
            .unwrap();
        assert_eq!((r.v_text.as_deref(), r.v_num), (Some("gold"), None));
        let r = field_row("x.a.b", "bool", "a", &fv(json!(false)), 9)
            .unwrap()
            .unwrap();
        assert_eq!((r.v_text, r.v_num), (None, Some(0.0)));
        // NFD "e\u{301}" and NFC "\u{e9}" are one member
        let r = field_row(
            "x.a.l",
            "list",
            "a",
            &fv(json!(["Cafe\u{301}", "Caf\u{e9}", "RPG"])),
            9,
        )
        .unwrap()
        .unwrap();
        assert_eq!(r.v_text.as_deref(), Some("[\"Caf\u{e9}\",\"RPG\"]"));
        assert!(!r.override_ && r.source == "a" && r.fetched_at == 9);
        // the wrong shape is not stored
        assert!(field_row("x.a.n", "number", "a", &fv(json!("12")), 9).is_err());
        assert!(field_row("x.a.t", "text", "a", &fv(json!(12)), 9).is_err());
        assert!(field_row("x.a.b", "bool", "a", &fv(json!(1)), 9).is_err());
        let many: Vec<String> = (0..51).map(|i| i.to_string()).collect();
        assert!(field_row("x.a.l", "list", "a", &fv(json!(many)), 9).is_err());
        assert!(field_row("x.a.l", "list", "a", &fv(json!(["x".repeat(201)])), 9).is_err());
        // unknown: nothing to store, no error
        assert_eq!(
            field_row("x.a.d", "duration", "a", &fv(json!(0)), 9),
            Ok(None)
        );
        assert_eq!(field_row("x.a.t", "text", "a", &fv(json!("")), 9), Ok(None));
    }
}
