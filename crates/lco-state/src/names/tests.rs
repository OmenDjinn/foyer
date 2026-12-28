use super::*;

#[test]
fn names_are_cleaned_and_folded() {
    assert_eq!(
        clean_name("  Local \t  Multiplayer \n"),
        "Local Multiplayer"
    );
    // the fold example of migrate_0005_names
    let nfd = "Cafe\u{301}";
    assert_eq!(name_fold("Café"), name_fold("CAFÉ"));
    assert_eq!(name_fold("Café"), name_fold(nfd));
    assert_eq!(name_fold(" café "), name_fold("Café"));
    assert_ne!(name_fold("cafe"), name_fold("Café"));
}

fn map() -> RuleIdMap {
    RuleIdMap {
        tags: HashMap::from([(9, 3), (12, 3)]),
        statuses: HashMap::from([("wish2".to_owned(), "wishlist".to_owned())]),
        categories: HashMap::from([(40, 4)]),
        options: HashMap::new(),
    }
}

fn parsed(r: Rewrite) -> Value {
    match r {
        Rewrite::Changed(s) => serde_json::from_str(&s).unwrap(),
        other => panic!("expected a change, got {other:?}"),
    }
}

#[test]
fn rule_ids_and_keys_are_rewritten_at_every_depth() {
    let rule = r#"{"v":1,"all":[
            {"field":"state.tag","op":"has","value":9},
            {"any":[{"field":"state.status","op":"eq","value":"wish2"},
                    {"none":[{"field":"lutris.category","op":"has","value":40}]}]},
            {"field":"state.tag","op":"has_all","value":[3,12,9,5]},
            {"field":"state.status","op":"in","value":["playing","wish2"]},
            {"field":"core.year","op":"eq","value":9},
            {"field":"state.tag","op":"is_null"}],
            "extra":{"kept":true}}"#;
    let v = parsed(rewrite_rule(rule, &map()));
    assert_eq!(v["all"][0]["value"], 3);
    assert_eq!(v["all"][1]["any"][0]["value"], "wishlist");
    assert_eq!(v["all"][1]["any"][1]["none"][0]["value"], 4);
    // a list keeps one of each, in order
    assert_eq!(v["all"][2]["value"], serde_json::json!([3, 5]));
    assert_eq!(
        v["all"][3]["value"],
        serde_json::json!(["playing", "wishlist"])
    );
    // another field with the same number is not a tag
    assert_eq!(v["all"][4]["value"], 9);
    assert_eq!(v["all"][5].get("value"), None);
    // unknown keys stay
    assert_eq!(v["extra"]["kept"], true);
    assert_eq!(v["v"], 1);
}

#[test]
fn a_rule_without_a_removed_id_is_unchanged_and_junk_is_unparsable() {
    let rule = r#"{"all":[{"field":"state.tag","op":"has","value":3}]}"#;
    assert_eq!(rewrite_rule(rule, &map()), Rewrite::Unchanged);
    assert_eq!(rewrite_rule("{not json", &map()), Rewrite::Unparsable);
    assert_eq!(rewrite_rule("[1,2]", &map()), Rewrite::Unchanged);
    // a status key that is a number, a tag id that is text: left alone
    let odd = r#"{"all":[{"field":"state.tag","op":"has","value":"9"},
                             {"field":"state.status","op":"eq","value":9}]}"#;
    assert_eq!(rewrite_rule(odd, &map()), Rewrite::Unchanged);
}

#[test]
fn respelled_options_are_rewritten_in_their_field_only() {
    // DA-46: a value of `custom.<key>` whose fold is a respelled option of that field takes the new
    // spelling, in a single value or a list, at any depth; another field, a status with the same
    // text, a number and an option that was not respelled are left (p4-data-v3-spec-2)
    let map = RuleIdMap {
        options: HashMap::from([(
            "mood".to_owned(),
            HashMap::from([(name_fold("Calm"), "CALM".to_owned())]),
        )]),
        ..Default::default()
    };
    assert!(!map.is_empty());
    let rule = r#"{"all":[
            {"field":"custom.mood","op":"eq","value":"Calm"},
            {"any":[{"none":[{"field":"custom.mood","op":"in","value":["calm","Tense","CALM"]}]}]},
            {"field":"custom.other","op":"eq","value":"Calm"},
            {"field":"state.status","op":"eq","value":"Calm"},
            {"field":"custom.mood","op":"eq","value":7},
            {"field":"custom.mood","op":"is_null"}]}"#;
    let v = parsed(rewrite_rule(rule, &map));
    assert_eq!(v["all"][0]["value"], "CALM");
    assert_eq!(
        v["all"][1]["any"][0]["none"][0]["value"],
        serde_json::json!(["CALM", "Tense"])
    );
    assert_eq!(v["all"][2]["value"], "Calm");
    assert_eq!(v["all"][3]["value"], "Calm");
    assert_eq!(v["all"][4]["value"], 7);
    assert_eq!(v["all"][5].get("value"), None);
    // already in the new spelling: unchanged
    let done = r#"{"all":[{"field":"custom.mood","op":"eq","value":"CALM"}]}"#;
    assert_eq!(rewrite_rule(done, &map), Rewrite::Unchanged);
    let empty = RuleIdMap {
        options: HashMap::from([("mood".to_owned(), HashMap::new())]),
        ..Default::default()
    };
    assert!(empty.is_empty());
}

#[test]
fn twins_group_by_fold_lowest_first() {
    let rows = vec![
        (9, "café".to_owned()),
        (3, "café".to_owned()),
        (5, "cafe".to_owned()),
        (12, "café".to_owned()),
    ];
    assert_eq!(twins(&rows), vec![vec![3, 9, 12]]);
}
