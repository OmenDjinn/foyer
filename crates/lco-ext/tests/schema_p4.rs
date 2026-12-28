//! Protocol 1.1 keys in extension.schema.json (phase 4 M0). The SCHEMA accepts and bounds them; the host starts to
//! use them in phase 4, M1 (the ext agent's `ext_*` tests). Here: the schema side only.

use lco_ext::manifest::{Severity, check_str};

const HEAD: &str = "id = \"dev.example.thing\"\nname = \"Thing\"\nversion = \"1.0.0\"\napi = \"1\"\nkinds = [\"actions\"]\n";

fn errors(extra: &str) -> Vec<String> {
    check_str(&format!("{HEAD}{extra}"), None)
        .diags
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| d.to_string())
        .collect()
}

#[test]
fn the_1_1_keys_are_accepted() {
    let e = errors(
        "protocol_min = \"1.1\"\nmin_host = \"0.2.0\"\n\
         [[field]]\nid = \"score\"\nlabel = \"Score\"\nkind = \"rating\"\nfilterable = true\nsortable = true\ngroupable = true\n\
         [[badge]]\nkey = \"deck-verified\"\nlabel = \"Deck verified\"\ntone = \"good\"\nimportance = 60\nscope = \"tile\"\ndescription = \"x\"\n\
         rule = '{\"all\":[{\"field\":\"x.dev.example.thing.score\",\"op\":\"gt\",\"value\":3}]}'\n",
    );
    assert!(e.is_empty(), "{e:?}");
}

#[test]
fn a_badge_rule_may_be_an_inline_table() {
    let e = errors("[[badge]]\nkey = \"b\"\nlabel = \"B\"\nrule = { all = [] }\n");
    assert!(e.is_empty(), "{e:?}");
}

#[test]
fn a_list_field_cannot_be_filterable_or_groupable() {
    for k in ["filterable", "groupable"] {
        let e = errors(&format!(
            "[[field]]\nid = \"tags\"\nlabel = \"Tags\"\nkind = \"list\"\n{k} = true\n"
        ));
        assert!(!e.is_empty(), "list + {k} must be refused");
    }
    // a list field that is only shown is fine
    assert!(errors("[[field]]\nid = \"tags\"\nlabel = \"Tags\"\nkind = \"list\"\n").is_empty());
}

#[test]
fn the_caps_refuse_a_manifest() {
    let mut fields = String::new();
    for i in 0..41 {
        fields += &format!("[[field]]\nid = \"f{i}\"\nlabel = \"F\"\nkind = \"text\"\n");
    }
    assert!(!errors(&fields).is_empty(), "41 fields");
    let mut badges = String::new();
    for i in 0..21 {
        badges += &format!("[[badge]]\nkey = \"b{i}\"\nlabel = \"B\"\n");
    }
    assert!(!errors(&badges).is_empty(), "21 badges");
    let long = "x".repeat(300);
    assert!(
        !errors(&format!(
            "[[field]]\nid = \"f\"\nlabel = \"{long}\"\nkind = \"text\"\n"
        ))
        .is_empty()
    );
    assert!(!errors(&format!("[[badge]]\nkey = \"b\"\nlabel = \"{long}\"\n")).is_empty());
    assert!(!errors("[[badge]]\nkey = \"Bad_Key\"\nlabel = \"B\"\n").is_empty());
    assert!(!errors("[[badge]]\nkey = \"b\"\nlabel = \"B\"\ntone = \"purple\"\n").is_empty());
    assert!(!errors("[[badge]]\nkey = \"b\"\nlabel = \"B\"\nimportance = 101\n").is_empty());
    assert!(!errors("[[badge]]\nkey = \"b\"\nlabel = \"B\"\nscope = \"never\"\n").is_empty());
}

#[test]
fn protocol_min_must_be_major_dot_minor() {
    assert!(errors("protocol_min = \"1.1\"\n").is_empty());
    assert!(!errors("protocol_min = \"one\"\n").is_empty());
}
