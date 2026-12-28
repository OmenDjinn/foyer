use super::*;

#[test]
fn every_case_has_a_name_that_reads_back() {
    for c in MockCase::every().into_iter().chain([
        MockCase::Many(7),
        MockCase::Categories(40),
        MockCase::DevMode(true),
    ]) {
        let name = c.name();
        assert!(!name.is_empty(), "{c:?} has no name");
        assert_eq!(MockCase::parse(&name), Ok(c), "{name}");
    }
    // the old `--mock N` still means N games
    assert_eq!(MockCase::parse("12"), Ok(MockCase::Many(12)));
    assert!(MockCase::parse("tabs41").is_err());
    assert!(MockCase::parse("categories:x").is_err());
    assert!(MockCase::parse("dev-mode:maybe").is_err());
}

#[test]
fn a_script_reads_keys_repeats_text_and_pointer_steps_and_refuses_the_rest() {
    let s = parse_script("RB*3 Down text:ab click:10,20.5 rclick:1,2").unwrap();
    assert_eq!(s.len(), 7);
    assert!(matches!(&s[0], ScriptStep::Key { name, .. } if name == "RB"));
    assert_eq!(s[2], s[0]);
    assert!(matches!(&s[3], ScriptStep::Key { name, .. } if name == "Down"));
    assert_eq!(s[4], ScriptStep::Text("ab".into()));
    assert_eq!(
        s[5],
        ScriptStep::Pointer {
            what: "click".into(),
            x: 10.0,
            y: 20.5
        }
    );
    // the pad names map to the keys the router sends
    let a = parse_script("A").unwrap();
    let r = parse_script("Return").unwrap();
    assert!(
        matches!((&a[0], &r[0]), (ScriptStep::Key { text: x, .. }, ScriptStep::Key { text: y, .. }) if x == y)
    );
    for bad in [
        "Dwn",
        "Down*0",
        "Down*501",
        "click:1",
        "click:-1,2",
        "wiggle:1,2",
        "text:",
    ] {
        assert!(parse_script(bad).is_err(), "{bad} was accepted");
    }
    assert_eq!(parse_script("").unwrap(), vec![]);
}

#[test]
fn flags_are_named_and_an_unknown_one_is_refused() {
    let mut f = MockFlags::default();
    for n in MockFlags::NAMES {
        f.set(n).unwrap();
    }
    // the last name, "toast", takes "no-toast" back
    assert!(f.reduced_motion && f.hint_label && f.undo && !f.no_toast);
    let mut g = MockFlags::default();
    g.set("no-toast").unwrap();
    assert!(g.no_toast && !g.reduced_motion && !g.hint_label && !g.undo);
    assert!(MockFlags::default().set("glitter").is_err());
}
