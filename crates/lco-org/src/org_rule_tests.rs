use super::*;

fn rule(s: &str) -> Value {
    serde_json::from_str(s).unwrap()
}

#[test]
fn a_facet_writes_includes_excludes_and_unknown_and_reads_them_back() {
    let r = parse(EMPTY);
    let mut s = sel_of(&r, "core.runner");
    assert_eq!(s, Sel::default());
    cycle(&mut s, value_of(Shape::Scalar, "wine"), false);
    cycle(&mut s, value_of(Shape::Scalar, "linux"), false);
    cycle(&mut s, None, false);
    let r = with_sel(&r, "core.runner", Shape::Scalar, &s);
    assert_eq!(
        r,
        rule(
            r#"{"v":1,"all":[{"any":[{"field":"core.runner","op":"in","value":["wine","linux"]},{"field":"core.runner","op":"is_null"}]}]}"#
        )
    );
    assert_eq!(sel_of(&r, "core.runner"), s);
    // linux to exclude, the Unknown row to exclude
    let mut s = sel_of(&r, "core.runner");
    cycle(&mut s, value_of(Shape::Scalar, "linux"), false);
    cycle(&mut s, None, false);
    let r = with_sel(&r, "core.runner", Shape::Scalar, &s);
    let back = sel_of(&r, "core.runner");
    assert_eq!(back.state_of(&json!("wine")), Tri::Include);
    assert_eq!(back.state_of(&json!("linux")), Tri::Exclude);
    assert_eq!(back.unknown, Tri::Exclude);
    // the third press clears it
    let mut s = back;
    cycle(&mut s, value_of(Shape::Scalar, "linux"), false);
    assert_eq!(s.state_of(&json!("linux")), Tri::Off);
}

#[test]
fn the_two_state_toggle_never_reaches_exclude() {
    let mut s = Sel::default();
    cycle(&mut s, Some(json!("a")), true);
    assert_eq!(s.state_of(&json!("a")), Tri::Include);
    cycle(&mut s, Some(json!("a")), true);
    assert_eq!(s.state_of(&json!("a")), Tri::Off);
    cycle(&mut s, None, true);
    cycle(&mut s, None, true);
    assert_eq!(s.unknown, Tri::Off);
}

#[test]
fn a_set_facet_writes_has_or_has_all_and_has_none_with_ids() {
    let mut s = Sel::default();
    cycle(&mut s, value_of(Shape::SetId, "3"), false);
    cycle(&mut s, value_of(Shape::SetId, "7"), false);
    cycle(&mut s, value_of(Shape::SetId, "9"), false);
    cycle(&mut s, value_of(Shape::SetId, "9"), false);
    let r = with_sel(&parse(EMPTY), "state.tag", Shape::SetId, &s);
    assert_eq!(
        r,
        rule(
            r#"{"v":1,"all":[{"any":[{"field":"state.tag","op":"has","value":3},{"field":"state.tag","op":"has","value":7}]},{"field":"state.tag","op":"has_none","value":[9]}]}"#
        )
    );
    s.all_mode = true;
    let r = with_sel(&r, "state.tag", Shape::SetId, &s);
    assert_eq!(sel_of(&r, "state.tag"), s);
    assert_eq!(
        r["all"][0],
        json!({"field":"state.tag","op":"has_all","value":[3,7]})
    );
}

#[test]
fn other_fields_and_custom_children_are_kept_in_place() {
    let r = rule(
        r#"{"v":1,"all":[{"field":"core.year","op":"gt","value":2000},{"any":[{"field":"a","op":"is_null"},{"field":"b","op":"is_null"}]},{"field":"core.runner","op":"in","value":["wine"]}]}"#,
    );
    let mut s = sel_of(&r, "core.runner");
    cycle(&mut s, Some(json!("wine")), false);
    cycle(&mut s, Some(json!("wine")), false);
    let r2 = with_sel(&r, "core.runner", Shape::Scalar, &s);
    assert_eq!(r2["all"].as_array().unwrap().len(), 2, "{r2}");
    let r3 = without_facet(&r, "core.runner");
    assert_eq!(r3["all"].as_array().unwrap().len(), 2);
    let names = |f: &str| f.to_string();
    let vals = |_: &str, v: &Value| text_of(v);
    let c = chips(&r, &names, &vals, &|_, n| fmt_num(n));
    assert_eq!(c.len(), 3);
    assert_eq!(c[1].label, "Custom rule");
    assert_eq!(c[2].label, "core.runner: wine");
    let r4 = without_chip(&r, "c1");
    assert!(owned_by(&r4["all"][1], "core.runner"));
}

#[test]
fn a_range_and_unknown_combine_as_or_and_read_back() {
    let s = Sel {
        range: Some((5.0, 20.5)),
        unknown: Tri::Include,
        ..Default::default()
    };
    let r = with_sel(&parse(EMPTY), "play.total_seconds", Shape::Range, &s);
    assert_eq!(
        r["all"][0],
        json!({"any":[{"field":"play.total_seconds","op":"is_null"},{"field":"play.total_seconds","op":"between","value":[5,20.5]}]})
    );
    assert_eq!(sel_of(&r, "play.total_seconds"), s);
}

/// A playlist tab with a filter (6.7): the filter's leaves are root children of the one rule,
/// so a facet's own leaves can be taken off for its counts.
#[test]
fn and_puts_the_filter_children_in_the_root() {
    let pl = r#"{"v":1,"any":[{"field":"core.runner","op":"eq","value":"wine"}]}"#;
    let f = rule(r#"{"v":1,"all":[{"field":"core.platform","op":"in","value":["Linux"]}]}"#);
    let r = rule(&and(pl, &f));
    let kids = r["all"].as_array().unwrap();
    assert_eq!(kids.len(), 2);
    assert!(kids[0].get("any").is_some());
    assert_eq!(kids[1]["field"], "core.platform");
    // an empty filter leaves the playlist's rule as it is
    assert_eq!(and(pl, &parse(EMPTY)), pl);
}

#[test]
fn tree_edits_follow_the_node_ids_of_the_view() {
    let mut r = parse(EMPTY);
    let a = push_child(
        &mut r,
        "",
        make_leaf("core.name", "contains", Some(json!("x"))),
    )
    .unwrap();
    assert_eq!(a, "0");
    let g = push_child(&mut r, "root", json!({"any": []})).unwrap();
    assert_eq!(g, "1");
    let b = push_child(&mut r, &g, make_leaf("core.runner", "is_null", None)).unwrap();
    assert_eq!(b, "1.0");
    assert!(is_group(&r, "1") && !is_group(&r, "1.0"));
    assert!(set_mode(&mut r, "1", "none"));
    assert!(r["all"][1].get("none").is_some());
    assert!(set_node(
        &mut r,
        "0",
        make_leaf("core.name", "starts_with", Some(json!("y")))
    ));
    assert_eq!(remove(&mut r, "1.0").as_deref(), Some("1"));
    assert_eq!(remove(&mut r, "1").as_deref(), Some("root"));
    assert!(remove(&mut r, "root").is_none(), "the root stays");
    assert!(
        !set_node(&mut r, "root", json!({})),
        "the root is never a leaf"
    );
    assert_eq!(r["all"].as_array().unwrap().len(), 1);
    assert_eq!(next_mode("all"), "any");
    assert_eq!(next_mode("none"), "all");
}
