use super::*;
use crate::testing::{Pc, files, v};

fn index(version: &str, time: u64) -> Index {
    let t = format!(
        r#"{{"format":1,"version":"{version}","time":{time},"files":{{"home-x86_64":{{"url":"a.zip","size":1,"unpacked":1,"sha256":"{}"}}}}}}"#,
        "a".repeat(64)
    );
    Index::parse(t.as_bytes()).unwrap()
}

#[test]
fn a_look_is_due_once_a_day_and_sooner_after_one_that_failed() {
    let now = 1_000_000_000;
    let s = |looked, tried| State {
        looked,
        tried,
        ..State::default()
    };
    assert!(s(0, 0).due(now));
    assert!(!s(now - 5, now - 5).due(now));
    assert!(!s(now - DAY + 1, now - DAY + 1).due(now));
    assert!(s(now - DAY, now - DAY).due(now));
    assert!(!s(0, now - AGAIN + 1).due(now), "the last one failed");
    assert!(s(0, now - AGAIN).due(now));
    assert!(s(now + 5, now + 5).due(now), "the clock went back");
}

#[test]
fn a_download_that_is_wanted_goes_on_with_the_index_of_the_hour() {
    let (here, now) = (v("0.1.0"), 1_000_000_000);
    let mut s = State::default();
    assert_eq!(s.work(&here, true, false, now), Some(Work::Look));
    assert_eq!(s.work(&here, false, false, now), None);
    s.seen(Some(index("0.2.0", 5)), &here, now);
    assert_eq!((s.looked, s.tried), (now, now));
    assert_eq!(s.work(&here, true, false, now + 60), None);
    s.wanted = true;
    assert_eq!(s.work(&here, false, false, now + 60), Some(Work::Get));
    assert_eq!(s.work(&here, true, true, now + 60), None, "it rests");
    let later = now + FRESH;
    assert_eq!(s.work(&here, false, false, later), Some(Work::Look));
    // a newer one came out meanwhile: that is the one to have
    s.seen(Some(index("0.3.0", 5)), &here, later);
    assert!(s.wanted);
    assert_eq!(s.work(&here, false, false, later), Some(Work::Get));
    // it was taken back
    s.seen(None, &here, later);
    assert!(!s.wanted && s.found.is_none());
    assert_eq!(s.work(&here, true, false, later + 60), None);
    assert_eq!(s.work(&here, true, false, later + DAY), Some(Work::Look));
}

#[test]
fn a_version_is_asked_about_once_and_only_when_it_makes_sense() {
    let here = v("0.1.0");
    let mut s = State::default();
    assert_eq!(s.ask(&here, None), None, "nothing was seen yet");
    s.found = Some(index("0.2.0", 500));
    assert!(s.ask(&here, None).is_some());
    assert_eq!(s.ask(&v("0.2.0"), None), None);
    assert_eq!(s.ask(&v("0.3.0"), None), None);
    // put in by hand before or after it came out
    assert!(s.ask(&here, Some(499)).is_some());
    assert_eq!(s.ask(&here, Some(501)), None);
    assert!(s.offer(&here).is_some(), "the page offers it all the same");
    // answered
    s.quiet = Some(v("0.2.0"));
    assert_eq!(s.ask(&here, None), None);
    s.quiet = Some(v("0.1.5"));
    assert!(s.ask(&here, None).is_some());
    // on its way, or it did not work here
    s.wanted = true;
    assert_eq!(s.ask(&here, None), None);
    s.wanted = false;
    s.failed = Some(Failed {
        version: v("0.2.0"),
        why: Why::Unfit,
    });
    assert_eq!(s.ask(&here, None), None);
    s.failed = Some(Failed {
        version: v("0.1.9"),
        why: Why::Unfit,
    });
    assert!(s.ask(&here, None).is_some());
    // a release without a package for this kind of copy
    s.found.as_mut().unwrap().files.clear();
    assert_eq!(s.offer(&here), None);
}

#[test]
fn the_state_comes_back_as_it_was_written() {
    let pc = Pc::with(&files("0.1.0", &[]));
    let mut s = Store::open(&pc.p);
    assert_eq!(s.state, State::default());
    s.state = State {
        format: FORMAT,
        installed: "x".into(),
        found: Some(index("0.2.0", 5)),
        quiet: Some(v("0.2.0")),
        looked: 7,
        say: Some(Say::Stuck),
        ..State::default()
    };
    s.save();
    assert_eq!(Store::open(&pc.p).state, s.state);
    s.state.looked = 8;
    assert!(s.save_now());
    assert_eq!(Store::open(&pc.p).state, s.state);
    let mut dry = Store::dry(&pc.p, State::default());
    dry.state.looked = 9;
    dry.save();
    assert!(dry.save_now());
    assert_eq!(
        Store::open(&pc.p).state.looked,
        8,
        "a test run writes nothing"
    );
}

#[test]
fn at_another_address_nothing_is_known_yet() {
    let (here, now) = (v("0.1.0"), 1_000_000_000);
    let mut s = State::default();
    s.seen(Some(index("0.2.0", 5)), &here, now);
    (s.wanted, s.quiet) = (true, Some(v("0.2.0")));
    let was = s.clone();
    assert!(!s.looks_at(""), "the one it was");
    assert_eq!(s, was);
    assert!(s.looks_at("/srv/foyer"));
    assert!(s.found.is_none() && !s.wanted && s.due(now));
    assert_eq!(s.quiet, was.quiet, "it was asked about all the same");
    // it stays that address when somebody installs something by hand
    s.seen(Some(index("0.3.0", 5)), &here, now);
    s.others("another".into());
    assert!(!s.looks_at("/srv/foyer"));
    assert!(s.offer(&here).is_some());
}

#[test]
fn what_nothing_names_goes() {
    let pc = Pc::with(&files("0.1.0", &[]));
    let set = pc.ready("0.2.0", &files("0.2.0", &[]));
    let part = |c: &str| pc.p.updates().join(format!("{}.part", c.repeat(64)));
    std::fs::write(part("a"), "x").unwrap();
    std::fs::write(part("b"), "x").unwrap();
    std::fs::create_dir(pc.p.sets().join(".new")).unwrap();
    std::fs::create_dir(pc.p.sets().join("the user's own")).unwrap();
    let mut s = Store::open(&pc.p);
    s.state.found = Some(index("0.3.0", 5));
    s.state.wanted = true;
    s.prune();
    assert!(part("a").exists() && !part("b").exists());
    assert!(pc.p.sets().join(&set.id).exists());
    assert!(!pc.p.sets().join(".new").exists());
    assert!(pc.p.sets().join("the user's own").exists());
    s.state.wanted = false;
    s.state.next = None;
    // a swap that was stopped may still need its sets
    std::fs::write(pc.p.updates().join("swap.json"), "").unwrap();
    s.prune();
    assert!(part("a").exists() && pc.p.sets().join(&set.id).exists());
    std::fs::remove_file(pc.p.updates().join("swap.json")).unwrap();
    s.prune();
    assert!(!part("a").exists() && !pc.p.sets().join(&set.id).exists());
}

#[test]
fn an_older_version_than_the_one_that_was_asked_about_is_not_asked_about() {
    let here = v("0.1.0");
    let mut s = State {
        found: Some(index("0.2.0", 500)),
        quiet: Some(v("0.3.0")),
        ..State::default()
    };
    // 0.3.0 was taken back
    assert_eq!(s.ask(&here, None), None);
    assert!(s.offer(&here).is_some());
    s.found = Some(index("0.3.1", 500));
    assert!(s.ask(&here, None).is_some());
}

#[test]
fn an_appimage_is_offered_what_there_is_for_one() {
    let (here, now) = (v("0.1.0"), 1_000_000_000);
    let home = index("0.2.0", 5);
    let mut both = home.clone();
    let mut package = home.files[crate::index::HOME].clone();
    package.sha256 = "b".repeat(64);
    both.files.insert(crate::index::IMAGE.into(), package);
    let pc = Pc::of_an_image();
    let mut s = Store::open(&pc.p);
    s.state.seen(Some(home), &here, now);
    assert_eq!(s.state.offer(&here), None, "that release has none");
    s.state.seen(Some(both.clone()), &here, now);
    assert_eq!(s.state.offer(&here), Some(&both));
    let name = |s: &State| s.package(&both).unwrap().sha256[..2].to_string();
    assert_eq!(name(&s.state), "bb");
    // it is not written down, but known at every start, and stays when somebody puts another file there
    s.save();
    let t = std::fs::read_to_string(pc.p.updates().join("state.json")).unwrap();
    assert!(!t.contains("image\""), "{t}");
    s = Store::open(&pc.p);
    s.state.others("another".into());
    assert_eq!(name(&s.state), "bb");
    assert_eq!(name(&State::default()), "aa", "a home copy");
    // the download it waits for is kept, and one for the other kind of copy is not
    s.state.wanted = true;
    for sum in ["a", "b"] {
        std::fs::write(pc.p.updates().join(format!("{}.part", sum.repeat(64))), "x").unwrap();
    }
    s.prune();
    let part = |sum: &str| {
        pc.p.updates()
            .join(format!("{}.part", sum.repeat(64)))
            .exists()
    };
    assert!(part("b") && !part("a"));
}
