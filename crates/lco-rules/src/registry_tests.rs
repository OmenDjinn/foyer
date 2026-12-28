use super::testing::*;
use super::*;

fn custom(id: i64, key: &str, kind: CustomKind) -> CustomFieldDef {
    CustomFieldDef {
        id,
        key: key.into(),
        label: key.to_uppercase(),
        kind,
        options: vec!["a".into(), "b".into()],
        show_in_filters: true,
        sort: id,
    }
}

#[test]
fn core_fields_have_the_flags_of_the_spec() {
    let ext = FakeExt::default();
    let r = Registry::build(&RegistryInputs {
        custom: &[],
        ext: &ext,
    });
    let known_empty: Vec<&str> = r
        .fields()
        .iter()
        .filter(|f| f.known_empty)
        .map(|f| f.id.as_str())
        .collect();
    assert_eq!(known_empty, ["state.tag", "lutris.category"]);
    let gated: Vec<&str> = r
        .fields()
        .iter()
        .filter(|f| f.stale_gate)
        .map(|f| f.id.as_str())
        .collect();
    assert_eq!(gated, ["lutris.category", "lutris.uncategorized"]);
    assert!(r.get("core.installed").is_none(), "R3-1: no core.installed");
    assert!(
        r.fields().iter().all(|f| f.ns != Ns::Meta),
        "no meta.* in phase 4"
    );
    assert_eq!(r.get("core.installed_at").unwrap().label, "Installed on");
    assert!(r.get("play.last_played").unwrap().is_timestamp());
}

/// The group words of the rule editor's field list (6.10: "Game, Play, Metadata, Custom, Extension,
/// Lutris"; verification 3, p4-rules-v3-spec-4): `state.*` is under Game, and in the registry's order
/// each word is one run, so a list grouped by it never shows a word twice.
#[test]
fn namespace_group_words_are_those_of_6_10() {
    let words: Vec<(Ns, &str)> = [
        Ns::Core,
        Ns::State,
        Ns::Play,
        Ns::Meta,
        Ns::Custom,
        Ns::Ext,
        Ns::Lutris,
    ]
    .into_iter()
    .map(|n| (n, n.group_label()))
    .collect();
    assert_eq!(
        words,
        [
            (Ns::Core, "Game"),
            (Ns::State, "Game"),
            (Ns::Play, "Play"),
            (Ns::Meta, "Metadata"),
            (Ns::Custom, "Custom"),
            (Ns::Ext, "Extension"),
            (Ns::Lutris, "Lutris"),
        ]
    );
    let ext = FakeExt::default();
    ext.fields
        .lock()
        .unwrap()
        .push(decl("lco.fake", "x.lco.fake.score", "number", true));
    let r = Registry::build(&RegistryInputs {
        custom: &[custom(1, "difficulty", CustomKind::Number)],
        ext: &ext,
    });
    let mut runs: Vec<&str> = r.fields().iter().map(|f| f.ns.group_label()).collect();
    runs.dedup();
    assert_eq!(runs, ["Game", "Play", "Custom", "Extension", "Lutris"]);
}

/// Namespace, then label; within Custom the user's order, `custom_field_def.sort` then id (6.12,
/// verification 2: Move up and Move down), whatever order the inputs come in.
#[test]
fn fields_are_ordered_by_namespace_then_label_custom_by_sort() {
    let ext = FakeExt::default();
    let sorted_as = |id: i64, key: &str, sort: i64| CustomFieldDef {
        sort,
        ..custom(id, key, CustomKind::Number)
    };
    let r = Registry::build(&RegistryInputs {
        custom: &[
            sorted_as(1, "alpha", 3),
            sorted_as(2, "zeta", 1),
            sorted_as(3, "mid", 3),
            sorted_as(4, "beta", 2),
        ],
        ext: &ext,
    });
    let pairs: Vec<(Ns, &str)> = r
        .fields()
        .iter()
        .filter(|f| f.ns != Ns::Custom)
        .map(|f| (f.ns, f.label.as_str()))
        .collect();
    let mut sorted = pairs.clone();
    sorted.sort_by(|a, b| a.0.cmp(&b.0).then(lco_base::natural_cmp(a.1, b.1)));
    assert_eq!(pairs, sorted);
    let ns: Vec<Ns> = r.fields().iter().map(|f| f.ns).collect();
    let mut ns_sorted = ns.clone();
    ns_sorted.sort();
    assert_eq!(ns, ns_sorted, "namespaces stay together");
    let customs: Vec<&str> = r
        .fields()
        .iter()
        .filter(|f| f.ns == Ns::Custom)
        .map(|f| f.id.as_str())
        .collect();
    assert_eq!(
        customs,
        ["custom.zeta", "custom.beta", "custom.alpha", "custom.mid"]
    );
}

#[test]
fn custom_kinds_map_to_rule_types() {
    let ext = FakeExt::default();
    let kinds = [
        (CustomKind::Text, FieldType::Text),
        (CustomKind::Number, FieldType::Number),
        (CustomKind::Bool, FieldType::Bool),
        (CustomKind::Date, FieldType::Date),
        (CustomKind::Enum, FieldType::Enum),
        (CustomKind::MultiEnum, FieldType::Set),
        (CustomKind::Rating, FieldType::Rating),
        (CustomKind::Duration, FieldType::Duration),
    ];
    let defs: Vec<CustomFieldDef> = kinds
        .iter()
        .enumerate()
        .map(|(i, (k, _))| custom(i as i64 + 1, &format!("f{i}"), *k))
        .collect();
    let r = Registry::build(&RegistryInputs {
        custom: &defs,
        ext: &ext,
    });
    for (i, (_, ty)) in kinds.iter().enumerate() {
        let f = r.get(&format!("custom.f{i}")).unwrap();
        assert_eq!(f.ty, *ty);
        assert_eq!(f.source, Source::Custom(i as i64 + 1));
        assert!(
            !f.known_empty,
            "a custom set is unknown when it has no value"
        );
    }
    assert_eq!(
        r.get("custom.f4").unwrap().options[1],
        EnumOption {
            key: "b".into(),
            label: "b".into()
        }
    );
}

/// `rules_ext_field_*` (10.1): a fake extension's filterable field is a rule field; tier and chip
/// are enums whose options are the stored values; a field outside the extension's namespace, a list
/// field asked to filter, a duplicate and an unknown kind are skipped with a reason.
#[test]
fn rules_ext_field_rule_field_and_skips() {
    let ext = FakeExt::default();
    *ext.fields.lock().unwrap() = vec![
        decl("lco.fake", "x.lco.fake.tier", "tier", true),
        decl("lco.fake", "x.lco.fake.score", "number", false),
        {
            let mut d = decl("lco.fake", "x.lco.fake.sorted", "number", false);
            d.sortable = true;
            d
        },
        decl("lco.fake", "x.other.stolen", "text", true),
        decl("lco.fake", "core.runner", "text", true),
        decl("lco.fake", "x.lco.fake.genres", "list", true),
        decl("lco.fake", "x.lco.fake.shown", "list", false),
        decl("lco.fake", "x.lco.fake.odd", "hologram", true),
        decl("lco.two", "x.lco.two.a", "bool", true),
        decl("lco.two", "x.lco.two.a", "bool", true),
    ];
    *ext.generation.lock().unwrap() = 7;
    let r = Registry::build(&RegistryInputs {
        custom: &[],
        ext: &ext,
    });
    let tier = r
        .get("x.lco.fake.tier")
        .expect("filterable tier is a rule field");
    assert_eq!(tier.ty, FieldType::Enum);
    assert!(tier.is_rule_field());
    assert_eq!(tier.source, Source::FieldValue("x.lco.fake.tier".into()));
    assert_eq!(tier.facet, FacetKind::Values);
    assert!(r.get("x.lco.fake.score").is_none(), "display-only");
    let sorted = r.get("x.lco.fake.sorted").unwrap();
    assert!(sorted.sortable && !sorted.is_rule_field());
    assert!(r.get("x.lco.fake.shown").is_none());
    assert_eq!(r.get("core.runner").unwrap().ns, Ns::Core, "never shadowed");
    let skipped: Vec<(&str, &str)> = r
        .skipped()
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    assert_eq!(
        skipped,
        [
            ("x.other.stolen", SKIP_NAMESPACE),
            ("core.runner", SKIP_NAMESPACE),
            ("x.lco.fake.genres", SKIP_LIST),
            ("x.lco.fake.odd", SKIP_KIND),
            ("x.lco.two.a", SKIP_DUPLICATE),
        ]
    );
    assert_eq!(r.ext_generation(), 7);
}

#[test]
fn every_build_has_a_new_generation_and_the_handle_keeps_old_snapshots() {
    let ext = FakeExt::default();
    let inputs = RegistryInputs {
        custom: &[],
        ext: &ext,
    };
    let h = RegistryHandle::new(Registry::build(&inputs));
    let old = h.current();
    let defs = [custom(1, "diff", CustomKind::Number)];
    h.publish(Registry::build(&RegistryInputs {
        custom: &defs,
        ext: &ext,
    }));
    let new = h.current();
    assert!(new.generation() > old.generation());
    assert!(
        old.get("custom.diff").is_none(),
        "the old snapshot is unchanged"
    );
    assert!(new.get("custom.diff").is_some());
}
