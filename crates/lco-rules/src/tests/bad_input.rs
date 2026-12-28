//! Caps and bad input (5.6), injection (5.3, 5.4), the date and number shape rules (5.2).

use super::fixture::*;
use crate::compile::{CompileCtx, Damage, DiagKind, RuleState, compile};
use crate::dates::Zone;
use crate::ids::Ids;
use crate::registry::Registry;
use crate::text;
use crate::types::FieldType;
use serde_json::{Value, json};

fn fx3() -> Fx {
    let mut a = G::new(1, "Alpha", "wine");
    a.year = Some(1995);
    let mut b = G::new(2, "Beta", "linux");
    b.year = Some(2005);
    Fx::new(&[a, b, G::new(3, "Gamma", "wine")])
}

fn nested(depth: usize) -> Value {
    // depth groups: the root is depth 1
    let mut v = leaf("core.year", "gt", json!(1900));
    for _ in 0..depth {
        v = json!({ "all": [v] });
    }
    v
}

fn with_nodes(n: usize) -> Value {
    // the root plus n - 1 leaves
    let leaves: Vec<Value> = (1..n)
        .map(|_| leaf("core.year", "gt", json!(1900)))
        .collect();
    json!({ "all": leaves })
}

fn list_leaf(n: usize) -> Value {
    leaf(
        "core.name",
        "in",
        json!((0..n).map(|i| format!("n{i}")).collect::<Vec<_>>()),
    )
}

/// A rule padded with an unknown key (kept and ignored, 5.1) to exactly `bytes` bytes.
fn padded(bytes: usize) -> String {
    let base = json!({"all": [leaf("core.year", "gt", json!(1900))], "pad": ""}).to_string();
    let pad = "p".repeat(bytes - base.len());
    let s = json!({"all": [leaf("core.year", "gt", json!(1900))], "pad": pad}).to_string();
    assert_eq!(s.len(), bytes);
    s
}

fn ctx_compile(rule: &str, reg: &Registry) -> crate::compile::Compiled {
    let zone = Zone::fixed_hours(3);
    let ids = Ids::default();
    compile(
        rule,
        reg,
        &CompileCtx {
            zone: &zone,
            now: NOW,
            ids: &ids,
        },
    )
}

/// The over-cap rules of 5.6 and `rules_validate_caps`.
fn over_caps() -> Vec<(&'static str, String, Damage)> {
    let s = |v: Value| v.to_string();
    vec![
        ("depth 7", s(nested(7)), Damage::TooDeep),
        ("65 nodes", s(with_nodes(65)), Damage::TooManyNodes),
        (
            "one list of 201",
            s(json!({"all": [list_leaf(201)]})),
            Damage::ListTooLong,
        ),
        (
            "three lists of 150",
            s(json!({"all": [list_leaf(150), list_leaf(150), list_leaf(150)]})),
            Damage::TooManyValues,
        ),
        (
            "all lists 401",
            s(json!({"all": [list_leaf(200), list_leaf(200), list_leaf(1)]})),
            Damage::TooManyValues,
        ),
        (
            "a 201-character value",
            s(json!({"all": [leaf("core.name", "eq", json!("x".repeat(201)))]})),
            Damage::TextTooLong,
        ),
        (
            "a 201-character list member",
            s(json!({"all": [leaf("core.name", "in", json!(["ok", "é".repeat(201)]))]})),
            Damage::TextTooLong,
        ),
        (
            "32 KiB and one byte",
            padded(32 * 1024 + 1),
            Damage::TooLarge,
        ),
        ("a 40 KiB file", padded(40 * 1024), Damage::TooLarge),
        ("root {}", "{}".into(), Damage::NotAGroup),
        ("root []", "[]".into(), Damage::NotAGroup),
        (
            "root a leaf",
            s(leaf("core.year", "gt", json!(1))),
            Damage::NotAGroup,
        ),
        ("root a string", "\"all\"".into(), Damage::NotAGroup),
        (
            "root two groups",
            r#"{"all":[],"any":[]}"#.into(),
            Damage::NotAGroup,
        ),
        ("not JSON", "{\"all\": [".into(), Damage::NotJson),
    ]
}

/// `rules_validate_caps` (5.6): depth 7, node 65, list 201, all lists 401, text 201, 32 KiB JSON are
/// refused at save; at the cap they are accepted.
#[test]
fn rules_validate_caps() {
    let fx = fx3();
    let reg = fx.registry();
    for (what, rule, damage) in over_caps() {
        let c = ctx_compile(&rule, &reg);
        assert_eq!(c.state, RuleState::Damaged(damage), "{what}");
        assert!(!c.can_save(), "{what}");
        assert_eq!(c.error(), Some(text::DAMAGED), "{what}");
        assert_eq!(c.expr, "NULL", "{what}");
    }
    let at_cap = [
        ("depth 6", nested(6).to_string()),
        ("64 nodes", with_nodes(64).to_string()),
        (
            "one list of 200",
            json!({"all": [list_leaf(200)]}).to_string(),
        ),
        (
            "all lists 400",
            json!({"all": [list_leaf(200), list_leaf(200)]}).to_string(),
        ),
        (
            "a 200-character value",
            json!({"all": [leaf("core.name", "eq", json!("é".repeat(200)))]}).to_string(),
        ),
        ("exactly 32 KiB", padded(32 * 1024)),
    ];
    for (what, rule) in at_cap {
        let c = ctx_compile(&rule, &reg);
        assert_eq!(c.state, RuleState::Ok, "{what}");
        assert!(c.can_save(), "{what}: {:?}", c.diags);
    }
}

/// `rules_overcap_is_damaged` (5.6): each over-cap rule is Rule damaged and matches nothing, the `all`
/// and `none` variants give the same empty result, and the stored JSON is byte-identical afterwards.
#[test]
fn rules_overcap_is_damaged() {
    let fx = fx3();
    let reg = fx.registry();
    let mut q = fx.q();
    for (what, rule, _) in over_caps() {
        fx.w.execute(
            "INSERT INTO playlist (name, kind, rules) VALUES (?1, 'smart', ?2)",
            [what, &rule],
        )
        .unwrap();
        let id = fx.w.last_insert_rowid();
        let stored = fx
            .stored("SELECT rules FROM playlist WHERE id = ?1", id)
            .unwrap();
        assert_eq!(
            fx.list(&mut q, &reg, &stored),
            Vec::<String>::new(),
            "{what}"
        );
        let none_variant = stored.replacen("\"all\"", "\"none\"", 1);
        if none_variant != stored {
            assert_eq!(
                fx.list(&mut q, &reg, &none_variant),
                Vec::<String>::new(),
                "{what} (none)"
            );
        }
        assert_eq!(
            fx.stored("SELECT rules FROM playlist WHERE id = ?1", id)
                .as_deref(),
            Some(rule.as_str()),
            "{what}: the stored text is unchanged"
        );
    }
}

/// `rules_missing_field` (5.6): an unknown field id is a `missing` node: NULL, greyed, never a match.
#[test]
fn rules_missing_field() {
    let fx = fx3();
    let reg = fx.registry();
    let mut q = fx.q();
    for field in [
        "x.gone.ext.field",
        "custom.deleted",
        "core.nope",
        "",
        "CORE.YEAR",
    ] {
        let rule = one(field, "eq", json!(1));
        let c = fx.compile_on(&q, &reg, &rule);
        assert_eq!(c.diags.len(), 1, "{field}");
        assert_eq!(c.diags[0].kind, DiagKind::Missing);
        assert_eq!(c.diags[0].message, text::MISSING);
        assert_eq!(fx.list(&mut q, &reg, &rule), Vec::<String>::new());
        let none = json!({"none": [leaf(field, "eq", json!(1))]}).to_string();
        assert_eq!(
            fx.list(&mut q, &reg, &none),
            Vec::<String>::new(),
            "none of a missing node"
        );
    }
    // a deleted tag, status or category is missing the same way (D46)
    let gone_tag = fx.tag("Gone");
    fx.tag_game(1, gone_tag);
    fx.w.execute("DELETE FROM tag WHERE id = ?1", [gone_tag])
        .unwrap();
    // a category gone from Lutris, and one in its 10 s Undo window (decision RU-6)
    let gone_cat = fx.category(20, "Gone");
    let undo_cat = fx.category(21, "Undo");
    for (id, mark) in [(gone_cat, "gone-in-lutris"), (undo_cat, "deleted")] {
        fx.w.execute(
            "UPDATE console_category SET attention = ?2 WHERE id = ?1",
            rusqlite::params![id, mark],
        )
        .unwrap();
    }
    for rule in [
        one("state.tag", "has", json!(gone_tag)),
        one("state.tag", "has_none", json!([gone_tag])),
        one("state.status", "eq", json!("no-such-status")),
        one("state.status", "in", json!(["playing", "no-such-status"])),
        one("lutris.category", "has", json!(4242)),
        one("lutris.category", "has", json!(gone_cat)),
        one("lutris.category", "has_none", json!([undo_cat])),
    ] {
        let c = fx.compile_on(&q, &reg, &rule);
        assert_eq!(c.diags.len(), 1, "{rule}");
        assert_eq!(c.diags[0].kind, DiagKind::Missing, "{rule}");
        assert_eq!(fx.list(&mut q, &reg, &rule), Vec::<String>::new(), "{rule}");
    }
}

/// `rules_bad_op` (5.6): an unknown operator, or one the type does not allow, is NULL with a warning.
#[test]
fn rules_bad_op() {
    let fx = fx3();
    let reg = fx.registry();
    let mut q = fx.q();
    for (field, op) in [
        ("core.year", "like"),
        ("core.year", "contains"),
        ("core.name", "lt"),
        ("lutris.favourite", "ne"),
        ("state.tag", "eq"),
        ("core.runner", "has"),
        ("core.year", "EQ"),
        ("core.installed_at", "in"),
    ] {
        let rule = one(field, op, json!(1));
        let c = fx.compile_on(&q, &reg, &rule);
        assert_eq!(c.diags.len(), 1, "{field} {op}");
        assert_eq!(c.diags[0].kind, DiagKind::BadOp, "{field} {op}");
        assert!(c.can_save(), "a warning does not block Save (6.10 step 5)");
        assert_eq!(c.expr, "(NULL)");
        assert!(c.params.is_empty());
        assert_eq!(fx.list(&mut q, &reg, &rule), Vec::<String>::new());
    }
}

/// `rules_bad_value` (5.6, 6.10): a value of the wrong shape is NULL with a warning; an empty text or list is
/// NULL with an error that blocks Save; nothing panics.
#[test]
fn rules_bad_value() {
    let fx = fx3();
    let reg = fx.registry();
    let mut q = fx.q();
    let cases = [
        ("core.year", "eq", json!("1995")),
        ("core.year", "eq", Value::Null),
        ("core.year", "between", json!([1990])),
        ("core.year", "between", json!([1990, "1999"])),
        ("core.year", "in", json!(1995)),
        ("core.name", "eq", json!(5)),
        ("core.name", "in", json!(["a", 1])),
        ("lutris.favourite", "eq", json!(1)),
        ("state.tag", "has", json!("12")),
        ("state.tag", "has", json!(1.5)),
        ("core.installed_at", "eq", json!("2026-13")),
        ("core.installed_at", "eq", json!("yesterday")),
        ("core.installed_at", "age_gt", json!(30)),
        (
            "core.installed_at",
            "age_gt",
            json!({"days": 3, "hours": 1}),
        ),
        ("core.runner", "eq", json!(["wine"])),
    ];
    for (field, op, value) in cases {
        let rule = one(field, op, value.clone());
        let c = fx.compile_on(&q, &reg, &rule);
        assert_eq!(c.diags.len(), 1, "{field} {op} {value}");
        assert_eq!(c.diags[0].kind, DiagKind::BadValue, "{field} {op} {value}");
        assert_eq!(
            fx.list(&mut q, &reg, &rule),
            Vec::<String>::new(),
            "{field} {op} {value}"
        );
    }
    // a missing `value` where one is needed
    let c = fx.compile_on(&q, &reg, r#"{"all":[{"field":"core.year","op":"eq"}]}"#);
    assert_eq!(c.diags[0].kind, DiagKind::BadValue);
    // neither a group nor a leaf: NULL alone, the rest still counts
    let rule = json!({"all": [leaf("core.year", "gt", json!(1900)), {"field": "core.year"}, 5, {"all": 3}]})
        .to_string();
    let c = fx.compile_on(&q, &reg, &rule);
    let kinds: Vec<(Vec<usize>, DiagKind)> =
        c.diags.iter().map(|d| (d.path.clone(), d.kind)).collect();
    assert_eq!(
        kinds,
        [
            (vec![1], DiagKind::BadNode),
            (vec![2], DiagKind::BadNode),
            (vec![3], DiagKind::BadNode)
        ]
    );
    assert_eq!(
        fx.list(&mut q, &reg, &rule),
        Vec::<String>::new(),
        "a NULL child of all"
    );
    let any = rule.replacen("\"all\"", "\"any\"", 1);
    assert_eq!(
        fx.set(&mut q, &reg, &any),
        names(&["Alpha", "Beta"]),
        "the good child of any still counts"
    );
    // 6.10 (verification 2, p4-rules-v2-spec-4 and defects-3): an empty text for `contains` or
    // `starts_with` is `RuleNode.error` and blocks Save; the node is NULL, so it never matches every game
    let names_now = crate::ids::Names::load(q.conn()).unwrap();
    for op in ["contains", "starts_with"] {
        let rule = one("core.name", op, json!(""));
        let c = fx.compile_on(&q, &reg, &rule);
        let kinds: Vec<DiagKind> = c.diags.iter().map(|d| d.kind).collect();
        assert_eq!(kinds, [DiagKind::EmptyText], "{op}");
        assert_eq!(c.diags[0].message, "Type the text to look for", "{op}");
        assert!(!c.can_save(), "{op}: an empty text blocks Save");
        assert_eq!(fx.list(&mut q, &reg, &rule), Vec::<String>::new(), "{op}");
        let v = crate::view::view(&rule, &c, &reg, &names_now, 0, &|_| None);
        assert_eq!(v.nodes[1].error, Some("Type the text to look for"), "{op}");
        assert_eq!(v.nodes[1].warning, None, "{op}");
        // a text that is not empty is fine
        let c = fx.compile_on(&q, &reg, &one("core.name", op, json!("a")));
        assert!(c.diags.is_empty() && c.can_save(), "{op}");
    }
    // 6.10 (the lead at the rules merge, RU-5 corrected): an empty list for `in`, `has_all` or `has_none`
    // is `RuleNode.error` and blocks Save; the node is NULL, so it matches no game
    for (field, op) in [
        ("core.year", "in"),
        ("core.runner", "in"),
        ("state.status", "in"),
        ("state.tag", "has_all"),
        ("state.tag", "has_none"),
        ("lutris.category", "has_all"),
    ] {
        let rule = one(field, op, json!([]));
        let c = fx.compile_on(&q, &reg, &rule);
        let kinds: Vec<DiagKind> = c.diags.iter().map(|d| d.kind).collect();
        assert_eq!(kinds, [DiagKind::EmptyList], "{field} {op}");
        assert_eq!(
            c.diags[0].message, "Pick at least one value",
            "{field} {op}"
        );
        assert!(!c.can_save(), "{field} {op}: an empty list blocks Save");
        assert_eq!(
            fx.list(&mut q, &reg, &rule),
            Vec::<String>::new(),
            "{field} {op}"
        );
        let v = crate::view::view(&rule, &c, &reg, &names_now, 0, &|_| None);
        assert_eq!(
            v.nodes[1].error,
            Some("Pick at least one value"),
            "{field} {op}"
        );
        assert_eq!(v.nodes[1].warning, None, "{field} {op}");
    }
    // a list that is not a list is still the wrong shape (a warning)
    let c = fx.compile_on(&q, &reg, &one("state.tag", "has_all", json!(3)));
    assert_eq!(c.diags[0].kind, DiagKind::BadValue);
    assert!(c.can_save());
}

/// `rules_between_reversed` (10.8, 5.2, 6.10): `between [a, b]` with `a` after `b` is NULL with the error
/// "From is after To", which blocks Save, for numbers and for dates.
#[test]
fn rules_between_reversed() {
    let fx = fx3();
    let reg = fx.registry();
    let mut q = fx.q();
    for (field, value) in [
        ("core.year", json!([1999, 1990])),
        ("core.installed_at", json!(["2026", "2025"])),
        ("core.installed_at", json!(["2026-11-21", "2026-11-20"])),
        ("core.installed_at", json!(["2027", "2026-12-31"])),
    ] {
        let rule = one(field, "between", value.clone());
        let c = fx.compile_on(&q, &reg, &rule);
        assert_eq!(c.diags.len(), 1, "{field} {value}");
        assert_eq!(c.diags[0].kind, DiagKind::Reversed);
        assert_eq!(c.diags[0].message, text::REVERSED);
        // 6.10's text (verification 2, p4-rules-v2-spec-4), on the editor's row
        assert_eq!(text::REVERSED, "From is after To");
        let v = crate::view::view(
            &rule,
            &c,
            &reg,
            &crate::ids::Names::load(q.conn()).unwrap(),
            0,
            &|_| None,
        );
        assert_eq!(
            v.nodes[1].error,
            Some("From is after To"),
            "{field} {value}"
        );
        assert!(!c.can_save(), "From after To blocks Save (RuleNode.error)");
        assert_eq!(fx.list(&mut q, &reg, &rule), Vec::<String>::new());
    }
    for (field, value) in [
        ("core.year", json!([1995, 1995])),
        ("core.installed_at", json!(["2026-05", "2026"])),
        ("core.installed_at", json!(["2026-11-21", "2026-11-21"])),
    ] {
        let c = fx.compile_on(&q, &reg, &one(field, "between", value.clone()));
        assert!(c.diags.is_empty(), "{field} {value}: {:?}", c.diags);
    }
    assert_eq!(
        fx.list(
            &mut q,
            &reg,
            &one("core.year", "between", json!([1995, 1995]))
        ),
        ["Alpha"]
    );
}

/// `rules_age_bounds` (10.8, 5.2): `days` -1, 1.5, 1e12 and "7" make the node NULL with a warning, and
/// nothing panics (this runs in a debug build).
#[test]
fn rules_age_bounds() {
    let fx = fx3();
    let reg = fx.registry();
    let mut q = fx.q();
    for days in [
        json!(-1),
        json!(1.5),
        json!(1e12),
        json!(36501),
        json!(f64::MAX),
    ] {
        let rule = one("play.last_played", "age_gt", json!({ "days": days }));
        let c = fx.compile_on(&q, &reg, &rule);
        assert_eq!(c.diags.len(), 1, "{days}");
        assert_eq!(c.diags[0].kind, DiagKind::AgeRange, "{days}");
        assert_eq!(c.diags[0].message, text::AGE_RANGE);
        assert_eq!(fx.list(&mut q, &reg, &rule), Vec::<String>::new());
    }
    let c = fx.compile_on(
        &q,
        &reg,
        &one("play.last_played", "age_lt", json!({"days": "7"})),
    );
    assert_eq!(c.diags[0].kind, DiagKind::AgeRange);
    for days in [json!(0), json!(7), json!(7.0), json!(36500)] {
        let c = fx.compile_on(
            &q,
            &reg,
            &one("play.last_played", "age_gt", json!({ "days": days })),
        );
        assert!(c.diags.is_empty(), "{days}");
    }
}

/// `rules_damaged_json` (5.6): JSON that does not parse, or whose root is not a group, is Rule damaged:
/// it matches nothing, nothing is deleted and the stored text stays byte-identical.
#[test]
fn rules_damaged_json() {
    let fx = fx3();
    let reg = fx.registry();
    let mut q = fx.q();
    for raw in [
        "",
        "{",
        "null",
        "42",
        "\"text\"",
        "{\"all\": {}}",
        "[{\"all\":[]}]",
        "{\"v\":1}",
        "\u{0}",
    ] {
        fx.w.execute(
            "INSERT INTO filter_preset (name, rules) VALUES ('d', ?1)",
            [raw],
        )
        .unwrap();
        let id = fx.w.last_insert_rowid();
        let c = fx.compile_on(&q, &reg, raw);
        assert!(matches!(c.state, RuleState::Damaged(_)), "{raw:?}");
        assert_eq!(c.error(), Some(text::DAMAGED));
        assert_eq!(fx.list(&mut q, &reg, raw), Vec::<String>::new(), "{raw:?}");
        assert_eq!(
            fx.stored("SELECT rules FROM filter_preset WHERE id = ?1", id)
                .as_deref(),
            Some(raw)
        );
    }
}

/// `rules_newer_version` (5.6): `v` greater than 1 is read as far as understood, saving is blocked and
/// the banner text is set; unknown keys in nodes are kept and ignored.
#[test]
fn rules_newer_version() {
    let fx = fx3();
    let reg = fx.registry();
    let mut q = fx.q();
    let rule = json!({"v": 2, "all": [
        {"field": "core.year", "op": "gt", "value": 2000, "unit": "years", "x-new": {"a": 1}},
        {"field": "core.name", "op": "fuzzy", "value": "alp"}
    ], "sort": {"by": "core.year"}})
    .to_string();
    let c = fx.compile_on(&q, &reg, &rule);
    assert_eq!(c.state, RuleState::Newer);
    assert!(!c.can_save());
    assert_eq!(c.error(), Some(text::NEWER));
    assert_eq!(c.diags.len(), 1, "the unknown operator alone is NULL");
    let any = rule.replacen("\"all\"", "\"any\"", 1);
    assert_eq!(
        fx.list(&mut q, &reg, &any),
        ["Beta"],
        "the understood part matches"
    );
    for v in [json!(1), Value::Null] {
        let mut o = json!({"all": [leaf("core.year", "gt", json!(2000))]});
        if !v.is_null() {
            o["v"] = v;
        }
        assert_eq!(fx.compile_on(&q, &reg, &o.to_string()).state, RuleState::Ok);
    }
}

/// The values of `rules_injection` (10.1).
fn hostile() -> Vec<String> {
    vec![
        "'; DROP TABLE game_tag;--".into(),
        "\"); DELETE FROM tag; --".into(),
        "%".into(),
        "_".into(),
        "a\u{0}b".into(),
        "\u{202e}gnp.exe\u{202c}".into(),
        "Cafe\u{301}".into(),
        "?1".into(),
        "x".repeat(10 * 1024),
    ]
}

/// `rules_injection` (10.1): hostile values, a 10 KB text, RTL marks and NFD text: the tables are intact
/// and the results are as specified (a `%` or `_` is a plain character, never a pattern; a 10 KB value is
/// over the text cap, so that rule is damaged and matches nothing).
#[test]
fn rules_injection() {
    let mut fx = fx3();
    for (i, n) in [
        "100% Orange",
        "under_score",
        "Cafe\u{301} Noir",
        "\u{202e}gnp.exe\u{202c}",
    ]
    .iter()
    .enumerate()
    {
        fx.add_game(&G::new(10 + i as i64, n, "wine"));
    }
    let t = fx.tag("Keep");
    fx.tag_game(1, t);
    let reg = fx.registry();
    let mut q = fx.q();
    let count = |fx: &Fx, table: &str| -> i64 {
        fx.w.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
            .unwrap()
    };
    for v in hostile() {
        for op in ["eq", "ne", "contains", "starts_with"] {
            let rule = one("core.name", op, json!(v));
            let c = fx.compile_on(&q, &reg, &rule);
            if v.chars().count() > 200 {
                assert_eq!(c.state, RuleState::Damaged(Damage::TextTooLong));
            }
            check_sql_is_template_only(&c.expr);
            let _ = fx.list(&mut q, &reg, &rule);
        }
        let _ = fx.list(
            &mut q,
            &reg,
            &one("core.name", "in", json!([v.clone(), "Alpha"])),
        );
        let _ = fx.list(&mut q, &reg, &one(&v, "eq", json!(v)));
    }
    assert_eq!(count(&fx, "game_tag"), 1);
    assert_eq!(count(&fx, "tag"), 1);
    assert_eq!(
        fx.list(&mut q, &reg, &one("core.name", "contains", json!("%"))),
        ["100% Orange"]
    );
    assert_eq!(
        fx.list(&mut q, &reg, &one("core.name", "contains", json!("_"))),
        ["under_score"]
    );
    assert_eq!(
        fx.list(&mut q, &reg, &one("core.name", "starts_with", json!("%"))),
        Vec::<String>::new()
    );
    assert_eq!(
        fx.list(&mut q, &reg, &one("core.name", "contains", json!("café"))),
        ["Cafe\u{301} Noir"]
    );
    assert_eq!(
        fx.list(
            &mut q,
            &reg,
            &one("core.name", "eq", json!("\u{202e}gnp.exe\u{202c}"))
        ),
        ["\u{202e}gnp.exe\u{202c}"]
    );
    assert_eq!(
        fx.list(
            &mut q,
            &reg,
            &one("core.name", "contains", json!("a\u{0}b"))
        ),
        Vec::<String>::new()
    );
}

/// Every word the compiler and the registry templates may put in SQL. A user value that reached the SQL
/// text would add a word or a character that is not here.
const SQL_WORDS: &[&str] = &[
    "SELECT",
    "FROM",
    "WHERE",
    "AND",
    "OR",
    "NOT",
    "IN",
    "IS",
    "NULL",
    "EXISTS",
    "CASE",
    "WHEN",
    "THEN",
    "ELSE",
    "END",
    "BETWEEN",
    "JOIN",
    "ON",
    "instr",
    "fold",
    "lco_date_start",
    "lco_date_end",
    "v",
    "game_key",
    "name",
    "sort_name",
    "runner",
    "platform",
    "store",
    "year",
    "installed_at",
    "favourite",
    "hidden",
    "lutris_id",
    "cats_stale",
    "t_link",
    "l",
    "game_id",
    "cat_id",
    "t_cat_reserved",
    "console_category",
    "cc",
    "id",
    "game_tag",
    "gt",
    "tag_id",
    "t_play",
    "p",
    "total_seconds",
    "last_played",
    "sessions",
    "played",
    "game_state",
    "gs",
    "completion_id",
    "completion_status",
    "cs",
    "is_completed",
    "user_rating",
    "custom_field_val",
    "c",
    "field_id",
    "v_text",
    "v_num",
    "custom_field_multi",
    "value",
    "t_field_best",
    "b",
    "field",
    "t_field_member",
    "m",
];

/// `rules_compile_params_only` (10.1): 1,000 random rule trees (fixed seed) with random field ids,
/// operators and hostile values never put a user string into the SQL text: what is left after removing
/// the `?N` placeholders is only the words of the fixed templates, numbers of the templates and
/// punctuation.
#[test]
fn rules_compile_params_only() {
    let fx = fx3();
    let defs = [
        fx.custom_def("note", "text", &[]),
        fx.custom_def("score", "number", &[]),
        fx.custom_def("seen", "date", &[]),
        fx.custom_def("modes", "multi_enum", &["a", "b"]),
        fx.custom_def("pick", "enum", &["a", "b"]),
    ];
    assert_eq!(defs.len(), 5);
    let reg = fx.registry();
    let q = fx.q();
    let mut ids = Ids::load(q.conn()).unwrap();
    ids.tags.extend([1, 2]);
    ids.categories.extend([1]);
    let zone = Zone::fixed_hours(3);
    let ctx = CompileCtx {
        zone: &zone,
        now: NOW,
        ids: &ids,
    };
    let mut rng = fastrand::Rng::with_seed(4242);
    let mut fields: Vec<String> = reg.fields().iter().map(|f| f.id.clone()).collect();
    fields.extend([
        "x.evil.'; DROP TABLE tag;--".to_string(),
        "core.year OR 1=1".into(),
    ]);
    let ops = [
        "eq",
        "ne",
        "lt",
        "le",
        "gt",
        "ge",
        "between",
        "in",
        "contains",
        "starts_with",
        "is_null",
        "is_not_null",
        "has",
        "has_all",
        "has_none",
        "age_gt",
        "age_lt",
        "drop",
    ];
    let mut leaves = 0;
    let mut good = 0;
    for _ in 0..1000 {
        let trees: Vec<Value> = (0..3)
            .map(|_| gen_node(&mut rng, &reg, &fields, &ops, 0))
            .collect();
        let rule = json!({"v": 1, "all": trees}).to_string();
        let c = compile(&rule, &reg, &ctx);
        leaves += c.params.len();
        good += usize::from(c.diags.is_empty() && c.state == RuleState::Ok);
        check_sql_is_template_only(&c.expr);
        // every placeholder is numbered and bound
        let max = placeholders(&c.expr).into_iter().max().unwrap_or(0);
        assert!(max <= c.params.len(), "{}", c.expr);
        // and the statement prepares
        q.conn()
            .prepare(&format!("SELECT v.game_key FROM v_game v WHERE {}", c.expr))
            .unwrap_or_else(|e| panic!("{e}: {}", c.expr));
    }
    assert!(
        leaves > 2000,
        "the generator made real leaves ({leaves} bound values)"
    );
    assert!(good > 200, "many trees compile without a warning ({good})");
}

/// A value of the right shape for the type and operator, with hostile text where text goes.
fn typed_value(rng: &mut fastrand::Rng, ty: FieldType, op: &str, id: &str) -> Value {
    let hostile = hostile();
    let text = |rng: &mut fastrand::Rng| json!(hostile[rng.usize(0..hostile.len() - 1)].clone());
    let texts = |rng: &mut fastrand::Rng| {
        let n = rng.usize(1..4);
        json!(
            (0..n)
                .map(|_| hostile[rng.usize(0..hostile.len() - 1)].clone())
                .collect::<Vec<_>>()
        )
    };
    match (ty, op) {
        (_, "is_null" | "is_not_null") => Value::Null,
        (FieldType::Text | FieldType::Enum, "in") if id != "state.status" => texts(rng),
        (FieldType::Enum, "in") => json!(["playing", "beaten"]),
        (FieldType::Enum, _) if id == "state.status" => json!("playing"),
        (FieldType::Text | FieldType::Enum, _) => text(rng),
        (FieldType::Number | FieldType::Duration | FieldType::Rating, "between") => {
            json!([rng.i64(0..10), rng.i64(10..5000)])
        }
        (FieldType::Number | FieldType::Duration | FieldType::Rating, "in") => {
            json!([1, 2.5, 3600])
        }
        (FieldType::Number | FieldType::Duration | FieldType::Rating, _) => {
            json!(rng.f64() * 1000.0)
        }
        (FieldType::Bool, _) => json!(rng.bool()),
        (FieldType::Date, "age_gt" | "age_lt") => json!({"days": rng.i64(0..400)}),
        (FieldType::Date, "between") => json!(["2020", "2026-11-21"]),
        (FieldType::Date, _) => json!(["2026", "2026-11", "2026-11-21"][rng.usize(0..3)]),
        (FieldType::Set, "has") if id == "state.tag" || id == "lutris.category" => json!(1),
        (FieldType::Set, _) if id == "state.tag" || id == "lutris.category" => json!([1]),
        (FieldType::Set, "has") => text(rng),
        (FieldType::Set, _) => texts(rng),
    }
}

fn gen_value(rng: &mut fastrand::Rng) -> Value {
    let hostile = hostile();
    match rng.u8(0..10) {
        0 => json!(rng.i64(-5..3000)),
        1 => json!(rng.f64() * 100.0),
        2 => json!(rng.bool()),
        3 => json!(["2026", "2026-11", "2026-11-21", "1999-02-28"][rng.usize(0..4)]),
        4 => json!({"days": rng.i64(-2..400)}),
        5 => json!([rng.i64(0..3), rng.i64(0..3000)]),
        6 => json!([hostile[rng.usize(0..hostile.len() - 1)].clone(), "a", "b"]),
        7 => json!(["wine", "linux", "a", "b"][rng.usize(0..4)]),
        8 => json!([1, 2]),
        _ => json!(hostile[rng.usize(0..hostile.len() - 1)].clone()),
    }
}

fn gen_node(
    rng: &mut fastrand::Rng,
    reg: &Registry,
    fields: &[String],
    ops: &[&str],
    depth: usize,
) -> Value {
    if depth < 3 && rng.u8(0..4) == 0 {
        let n = rng.usize(0..4);
        let kids: Vec<Value> = (0..n)
            .map(|_| gen_node(rng, reg, fields, ops, depth + 1))
            .collect();
        let k = ["all", "any", "none"][rng.usize(0..3)];
        return json!({ k: kids });
    }
    if rng.u8(0..5) > 0 {
        // a well-formed leaf on a registry field
        let f = &reg.fields()[rng.usize(0..reg.fields().len())];
        let op = f.ops[rng.usize(0..f.ops.len())].as_str();
        return json!({"field": f.id, "op": op, "value": typed_value(rng, f.ty, op, &f.id)});
    }
    json!({
        "field": fields[rng.usize(0..fields.len())].clone(),
        "op": ops[rng.usize(0..ops.len())],
        "value": gen_value(rng),
    })
}

fn placeholders(sql: &str) -> Vec<usize> {
    let b = sql.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'?' {
            let start = i + 1;
            let mut j = start;
            while j < b.len() && b[j].is_ascii_digit() {
                j += 1;
            }
            assert!(j > start, "an unnumbered placeholder in {sql}");
            out.push(sql[start..j].parse().unwrap());
            i = j;
        } else {
            i += 1;
        }
    }
    out
}

fn check_sql_is_template_only(sql: &str) {
    for bad in ['\'', '"', ';', '%', '\u{0}', '\\'] {
        assert!(!sql.contains(bad), "{bad:?} in {sql}");
    }
    assert!(!sql.contains("--") && !sql.contains("/*"), "{sql}");
    let mut word = String::new();
    let flush = |w: &mut String| {
        if !w.is_empty() {
            let ok = SQL_WORDS.contains(&w.as_str()) || w.bytes().all(|c| c.is_ascii_digit());
            assert!(ok, "unexpected word {w:?} in {sql}");
            w.clear();
        }
    };
    let mut after_q = false;
    for ch in sql.chars() {
        if ch == '?' {
            flush(&mut word);
            after_q = true;
            continue;
        }
        if after_q && ch.is_ascii_digit() {
            continue;
        }
        after_q = false;
        if ch.is_ascii_alphanumeric() || ch == '_' {
            word.push(ch);
        } else {
            flush(&mut word);
            assert!(
                " (),.=<>+-*01".contains(ch),
                "unexpected character {ch:?} in {sql}"
            );
        }
    }
    flush(&mut word);
}
