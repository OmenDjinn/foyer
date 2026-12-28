use super::*;
use serde_json::json;

fn fv(v: Value, as_of: Option<i64>) -> FieldValue {
    FieldValue {
        value: v,
        as_of,
        ..Default::default()
    }
}
fn cand(src: &str, prio: i64, v: Value, as_of: Option<i64>) -> Candidate {
    Candidate {
        source: src.into(),
        priority: prio,
        value: fv(v, as_of),
        kind: "text".into(),
        user: false,
        stale: false,
        fetched_at: None,
    }
}

#[test]
fn highest_priority_wins() {
    let m = merge_field(
        "genre",
        &[
            cand("a", 10, json!("RPG"), None),
            cand("b", 80, json!("Action"), None),
        ],
    )
    .unwrap();
    assert_eq!((m.source.as_str(), m.value), ("b", json!("Action")));
    assert_eq!(m.others, vec![("a".to_string(), "RPG".to_string())]);
}

#[test]
fn tie_goes_to_newest_as_of() {
    let m = merge_field(
        "genre",
        &[
            cand("a", 50, json!("old"), Some(100)),
            cand("b", 50, json!("new"), Some(200)),
        ],
    )
    .unwrap();
    assert_eq!(m.source, "b");
    // no as_of counts as oldest
    let m = merge_field(
        "genre",
        &[
            cand("a", 50, json!("x"), None),
            cand("b", 50, json!("y"), Some(1)),
        ],
    )
    .unwrap();
    assert_eq!(m.source, "b");
}

#[test]
fn ties_break_as_the_rule_engine_does() {
    // after the priority: the newest as_of (none is oldest, even below a negative one),
    // then the newest fetched_at, then the source name (lco-rules `best_value`, RU-8)
    let at = |src: &str, v: &str, as_of: Option<i64>, fetched: Option<i64>| {
        let mut c = cand(src, 50, json!(v), as_of);
        c.fetched_at = fetched;
        c
    };
    let m = merge_field(
        "genre",
        &[
            at("a", "old", None, Some(100)),
            at("b", "new", None, Some(200)),
        ],
    )
    .unwrap();
    assert_eq!(m.source, "b", "the newer fetch wins over the source name");
    let m = merge_field(
        "genre",
        &[
            at("a", "x", None, Some(300)),
            at("b", "y", Some(-5), Some(100)),
        ],
    )
    .unwrap();
    assert_eq!(m.source, "b", "an as_of beats none, whatever its value");
    let m = merge_field(
        "genre",
        &[at("b", "x", None, Some(100)), at("a", "y", None, Some(100))],
    )
    .unwrap();
    assert_eq!(m.source, "a", "a full tie goes by the source name");
}

#[test]
fn user_override_beats_everything() {
    let mut u = cand("user", 0, json!("Mine"), Some(1));
    u.user = true;
    let m = merge_field("genre", &[cand("a", 100, json!("A"), Some(999)), u]).unwrap();
    assert_eq!((m.source.as_str(), m.user_override), ("user", true));
}

#[test]
fn empty_values_never_win_and_nothing_is_invented() {
    let m = merge_field(
        "genre",
        &[
            cand("a", 100, json!(""), None),
            cand("b", 1, json!("Real"), None),
        ],
    )
    .unwrap();
    assert_eq!(m.source, "b");
    assert!(
        merge_field(
            "genre",
            &[
                cand("a", 100, json!(""), None),
                cand("b", 1, json!([]), None)
            ]
        )
        .is_none()
    );
    assert!(merge_field("genre", &[]).is_none());
    // zero is a value, not "unknown"
    assert!(merge_field("x.a.n", &[cand("a", 1, json!(0), None)]).is_some());
}

#[test]
fn extension_fields_have_one_owner() {
    let c = [
        cand("other.ext", 100, json!("intruder"), None),
        cand("dev.example", 1, json!("mine"), None),
    ];
    let m = merge_field("x.dev.example.note", &c).unwrap();
    assert_eq!(m.source, "dev.example");
    assert_eq!(owner_of("x.dev.example.note"), Some("dev.example"));
    assert_eq!(owner_of("genre"), None);
    assert!(
        merge_field(
            "x.dev.example.note",
            &[cand("other.ext", 100, json!("x"), None)]
        )
        .is_none()
    );
}

#[test]
fn kinds_validate() {
    let ok = |k: &str, v: Value| validate(k, &fv(v, None)).is_ok();
    assert!(ok("text", json!("hi")) && !ok("text", json!(3)));
    assert!(ok("number", json!(3.5)) && !ok("number", json!("3")));
    assert!(ok("duration", json!(3600)) && !ok("duration", json!(-1)));
    assert!(
        ok("date", json!("2021-03-12"))
            && ok("date", json!("2021-03"))
            && ok("date", json!("2021"))
    );
    assert!(!ok("date", json!("2021-13-01")) && !ok("date", json!("12/03/2021")));
    assert!(
        ok("list", json!(["a", "b"]))
            && !ok("list", json!([1]))
            && !ok("list", json!(vec!["x"; 51]))
    );
    assert!(ok("rating", json!(88)) && !ok("rating", json!(101)));
    assert!(
        ok("url", json!("https://a.b/c"))
            && !ok("url", json!("http://a.b"))
            && !ok("url", json!("javascript:alert(1)"))
    );
    assert!(ok("progress", json!(0.5)) && !ok("progress", json!(2)));
    assert!(ok("bool", json!(true)) && !ok("bool", json!("true")));
    assert!(
        validate(
            "text",
            &FieldValue {
                value: json!("x"),
                color: Some("red".into()),
                ..Default::default()
            }
        )
        .is_err()
    );
    assert!(
        validate(
            "text",
            &FieldValue {
                value: json!("x"),
                url: Some("http://x".into()),
                ..Default::default()
            }
        )
        .is_err()
    );
    assert!(!ok("text", json!("x".repeat(2001))));
    assert!(validate("nonsense", &fv(json!("x"), None)).is_err());
}

#[test]
fn display_formats() {
    let d = |k: &str, v: Value| display(k, &fv(v, None));
    assert_eq!(d("duration", json!(38.0 * 3600.0)), "38 h");
    assert_eq!(d("duration", json!(45 * 60)), "45 min");
    assert_eq!(d("duration", json!(5400)), "1.5 h");
    assert_eq!(d("number", json!(1234567)), "1,234,567");
    assert_eq!(d("tier", json!("gold")), "Gold");
    assert_eq!(d("list", json!(["A", "B"])), "A, B");
    assert_eq!(d("progress", json!(0.45)), "45%");
    assert_eq!(d("bool", json!(true)), "Yes");
    let t = FieldValue {
        value: json!("platinum"),
        text: Some("Platinum (verified)".into()),
        ..Default::default()
    };
    assert_eq!(display("tier", &t), "Platinum (verified)");
}
