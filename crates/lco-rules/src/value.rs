//! Stored forms of values (spec 5.2) and the Rust twin of `t_field_best` (5.4).

use lco_base::SourcePriority;
use std::cmp::Ordering;

/// Parse a number the user typed (5.2): optional `-`, digits, optional `.` and digits. A `,` typed as
/// the decimal mark on a locale layout is taken as `.`, so `1,5` is 1.5 and the stored JSON never
/// carries a locale format. Anything else (a thousands mark, a space, an exponent, `+`, `.5`, `1.`)
/// is `None`, and the editor refuses it.
pub fn parse_number_text(typed: &str) -> Option<f64> {
    let (neg, rest) = match typed.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, typed),
    };
    let (int, frac) = match rest.find([',', '.']) {
        Some(i) => (&rest[..i], Some(&rest[i + 1..])),
        None => (rest, None),
    };
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !digits(int) || frac.is_some_and(|f| !digits(f)) {
        return None;
    }
    let mut canonical = String::with_capacity(typed.len());
    if neg {
        canonical.push('-');
    }
    canonical.push_str(int);
    if let Some(f) = frac {
        canonical.push('.');
        canonical.push_str(f);
    }
    canonical.parse::<f64>().ok().filter(|n| n.is_finite())
}

/// The JSON value a number is stored as in a rule: an integer when it is whole, else a float. JSON
/// numbers have no locale.
pub fn number_json(n: f64) -> serde_json::Value {
    if n.fract() == 0.0 && n.abs() < 9.0e15 {
        serde_json::Value::from(n as i64)
    } else {
        serde_json::Number::from_f64(n)
            .map(serde_json::Value::Number)
            .unwrap_or(serde_json::Value::Null)
    }
}

/// One `field_value` row of a game and field, as the Details page reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldRow {
    pub source: String,
    pub v_text: Option<String>,
    pub v_num: Option<f64>,
    pub is_override: bool,
    pub as_of: Option<i64>,
    pub fetched_at: i64,
}

/// The row that `t_field_best` picks for a game and field (5.4): override first, then the source's
/// `[metadata]` priority (0 when it has none), then the newest `as_of` (none is oldest), then the
/// newest `fetched_at`, then the source name (decision RU-8). The Details page calls this, so it shows
/// the same value that rules, facets and groups use.
pub fn best_value<'a>(rows: &'a [FieldRow], prio: &[SourcePriority]) -> Option<&'a FieldRow> {
    let p = |s: &str| {
        prio.iter()
            .find(|x| x.source == s)
            .map(|x| x.priority)
            .unwrap_or(0)
    };
    rows.iter().min_by(|a, b| {
        b.is_override
            .cmp(&a.is_override)
            .then_with(|| p(&b.source).cmp(&p(&a.source)))
            .then_with(|| b.as_of.cmp(&a.as_of))
            .then_with(|| b.fetched_at.cmp(&a.fetched_at))
            .then_with(|| a.source.cmp(&b.source))
            .then(Ordering::Equal)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `rules_numbers_invariant` (10.1): `1,5` typed on a comma-locale layout becomes 1.5; the stored
    /// JSON never has a comma.
    #[test]
    fn rules_numbers_invariant() {
        assert_eq!(parse_number_text("1,5"), Some(1.5));
        assert_eq!(parse_number_text("1.5"), Some(1.5));
        assert_eq!(parse_number_text("-20,25"), Some(-20.25));
        assert_eq!(parse_number_text("3600"), Some(3600.0));
        for bad in [
            "", "-", "1,234.5", "1.234,5", "1e5", "+1", " 1", "1 ", ".5", "1.", "1,", "abc",
            "1_000", "١٢", "NaN", "inf",
        ] {
            assert_eq!(parse_number_text(bad), None, "{bad:?}");
        }
        let n = parse_number_text("1,5").unwrap();
        let rule = serde_json::json!({"v": 1, "all": [
            {"field": "core.year", "op": "gt", "value": number_json(n)},
            {"field": "core.year", "op": "lt", "value": number_json(parse_number_text("2000").unwrap())}
        ]});
        let stored = serde_json::to_string(&rule).unwrap();
        // commas only separate JSON members: none sits between two digits
        let b = stored.as_bytes();
        for (i, c) in b.iter().enumerate() {
            if *c == b',' && i > 0 && i + 1 < b.len() {
                assert!(
                    !(b[i - 1].is_ascii_digit() && b[i + 1].is_ascii_digit()),
                    "{stored}"
                );
            }
        }
        assert!(stored.contains("\"value\":1.5"), "{stored}");
        assert!(stored.contains("\"value\":2000"), "{stored}");
        assert!(!stored.contains("1,5"));
    }

    fn row(source: &str, num: f64, ov: bool, as_of: Option<i64>, fetched: i64) -> FieldRow {
        FieldRow {
            source: source.into(),
            v_text: None,
            v_num: Some(num),
            is_override: ov,
            as_of,
            fetched_at: fetched,
        }
    }

    #[test]
    fn best_value_order() {
        let prio = [
            SourcePriority {
                source: "a".into(),
                priority: 80,
            },
            SourcePriority {
                source: "b".into(),
                priority: 20,
            },
        ];
        let rows = [
            row("b", 1.0, false, Some(100), 100),
            row("a", 2.0, false, Some(1), 1),
        ];
        assert_eq!(
            best_value(&rows, &prio).unwrap().source,
            "a",
            "priority before age"
        );
        let rows = [
            row("b", 1.0, true, None, 1),
            row("a", 2.0, false, Some(1), 1),
        ];
        assert_eq!(
            best_value(&rows, &prio).unwrap().source,
            "b",
            "override first"
        );
        let rows = [
            row("x", 1.0, false, None, 50),
            row("y", 2.0, false, Some(1), 1),
        ];
        assert_eq!(
            best_value(&rows, &[]).unwrap().source,
            "y",
            "no as_of is oldest"
        );
        let rows = [row("y", 1.0, false, None, 5), row("x", 2.0, false, None, 5)];
        assert_eq!(
            best_value(&rows, &[]).unwrap().source,
            "x",
            "full tie: source name"
        );
        assert!(best_value(&[], &prio).is_none());
    }
}
