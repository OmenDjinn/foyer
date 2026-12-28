use super::*;
use PadButton as P;

fn remap(from: P, to: Target) -> Remap {
    Remap { from, to }
}

fn sample() -> PlayerLayout {
    PlayerLayout {
        buttons: vec![
            remap(P::A, Target::Pad(P::B)),
            remap(P::Lb, Target::Key("KeyF24".into())),
            remap(P::Rb, Target::Mouse(MouseBtn::Side)),
            remap(P::Y, Target::None),
        ],
        left: StickMode::Wasd(0.25),
        right: StickMode::Mouse { speed_pps: 900 },
        gyro: Some(GyroCfg {
            mode: GyroMode::Mouse,
            enable: Gate::Hold(P::Lt),
            sens_y: Some(0.5),
            ..GyroCfg::default()
        }),
        ..PlayerLayout::default()
    }
}

fn marked(tag: &str) -> PlayerLayout {
    PlayerLayout {
        buttons: vec![remap(P::X, Target::Key(format!("Key{tag}")))],
        ..PlayerLayout::default()
    }
}

#[test]
fn keys_table_has_175_unique_names() {
    let mut v = KEYS.to_vec();
    v.sort_unstable();
    v.dedup();
    assert_eq!(v.len(), 175);
    assert!(is_key("KeyW") && is_key("KeySpace") && is_key("KeyLeftShift") && is_key("KeyUp"));
    assert!(!is_key("KeyWW") && !is_key("w") && !is_key(""));
}

#[test]
fn gyro_defaults() {
    let g = GyroCfg::default();
    assert_eq!(
        (g.mode, g.enable, g.space),
        (GyroMode::Off, Gate::Always, Space::Player)
    );
    assert_eq!(
        (g.sens, g.sens_y, g.smoothing_ms, g.invert_x, g.invert_y),
        (1.0, None, 30, false, false)
    );
    assert_eq!((g.stick_max_dps, g.stick_deadzone), (360.0, 0.05));
}

#[test]
fn roundtrip_and_stable_names() {
    let mut l = Layouts::default();
    l.global.default = Some(sample());
    l.global.pads.insert("054c:0ce6@aa:bb".into(), marked("G"));
    l.set_game_player("steam:1145360", "Hades", "slot1", marked("H"));
    let json = serde_json::to_string_pretty(&l).unwrap();
    assert!(
        json.contains("\"hold\": \"lt\"")
            && json.contains("\"wasd\": 0.25")
            && json.contains("\"side\""),
        "{json}"
    );
    assert!(
        json.contains("\"to\": \"none\"") && json.contains("\"from\": \"lb\""),
        "{json}"
    );
    assert!(!json.contains("read_only") && !json.contains("notes"));
    let back: Layouts = serde_json::from_str(&json).unwrap();
    assert_eq!(back, l);
}

#[test]
fn unknown_fields_are_ignored_and_missing_ones_default() {
    let j = r#"{"version":1,"future":{"x":1},"global":{"default":{"buttons":[{"from":"a","to":{"pad":"b"},"extra":3}],"zzz":1}},"games":{}}"#;
    let l: Layouts = serde_json::from_str(j).unwrap();
    let d = l.global.default.unwrap();
    assert_eq!(d.buttons, vec![remap(P::A, Target::Pad(P::B))]);
    assert_eq!(
        (d.left, d.right, d.gyro),
        (StickMode::Stick, StickMode::Stick, None)
    );
    // aliases are read, names are written
    let r: Remap = serde_json::from_str(r#"{"from":"l1","to":{"pad":"cross"}}"#).unwrap();
    assert_eq!(r, remap(P::Lb, Target::Pad(P::A)));
    assert!(serde_json::from_str::<Remap>(r#"{"from":"nope","to":"none"}"#).is_err());
}

#[test]
fn missing_file_is_empty_and_save_load_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("sub").join("layouts.json");
    assert_eq!(Layouts::load_from(&p), Layouts::default());
    let mut l = Layouts::default();
    l.global.default = Some(sample());
    l.save_to(&p).unwrap();
    assert_eq!(Layouts::load_from(&p), l);
}

#[test]
fn resolve_follows_the_five_steps() {
    let mut l = Layouts::default();
    assert!(l.resolve(Some("steam:1"), "pad", 0).is_none(), "5 none");
    l.global.default = Some(marked("D"));
    assert_eq!(
        l.resolve(Some("steam:1"), "pad", 0),
        Some(&marked("D")),
        "4 global default"
    );
    assert_eq!(l.resolve(None, "pad", 0), Some(&marked("D")));
    l.global.pads.insert("pad".into(), marked("P"));
    assert_eq!(
        l.resolve(Some("steam:1"), "pad", 0),
        Some(&marked("P")),
        "3 global pad"
    );
    assert_eq!(l.resolve(Some("steam:1"), "other", 0), Some(&marked("D")));
    l.set_game_player("steam:1", "One", "slot1", marked("S"));
    assert_eq!(
        l.resolve(Some("steam:1"), "pad", 1),
        Some(&marked("S")),
        "2 slot beats global pad"
    );
    assert_eq!(
        l.resolve(Some("steam:1"), "pad", 0),
        Some(&marked("P")),
        "another slot does not match"
    );
    assert_eq!(
        l.resolve(Some("steam:2"), "pad", 1),
        Some(&marked("P")),
        "another game does not match"
    );
    assert_eq!(
        l.resolve(None, "pad", 1),
        Some(&marked("P")),
        "no game key skips the game tiers"
    );
    l.set_game_player("steam:1", "One", "pad", marked("K"));
    assert_eq!(
        l.resolve(Some("steam:1"), "pad", 1),
        Some(&marked("K")),
        "1 pad key beats slot"
    );
    // whole-entry replacement: the game entry has no gyro, the global one would have had
    l.global.pads.insert("pad".into(), sample());
    assert!(l.resolve(Some("steam:1"), "pad", 0).unwrap().gyro.is_none());
    // a duplicate pad "#2" is its own key
    assert_eq!(l.resolve(Some("steam:1"), "pad#2", 5), Some(&marked("D")));
    l.set_game_player("steam:1", "", "pad#2", marked("T"));
    assert_eq!(l.resolve(Some("steam:1"), "pad#2", 5), Some(&marked("T")));
    assert_eq!(
        l.games["steam:1"].name, "One",
        "an empty name keeps the display name"
    );
}

#[test]
fn an_app_follows_its_shipped_layout_before_the_global_ones() {
    let yt = shipped("app:youtube").expect("YouTube comes with a layout");
    // nothing in it is dropped or repaired
    let mut v = yt.clone();
    assert!(v.validate(&[]).is_empty());
    assert_eq!(&v, yt);
    assert!(KEYS.contains(&YOUTUBE_PLAY_KEY));
    let to = |b: P| {
        yt.buttons
            .iter()
            .find(|r| r.from == b)
            .map(|r| r.to.clone())
    };
    assert_eq!(to(P::A), Some(Target::Key("KeyEnter".into())));
    assert_eq!(to(P::B), Some(Target::Key("KeyEsc".into())));
    assert!(matches!(yt.left, StickMode::Arrows(_)));
    // games and unknown apps have none
    assert!(shipped("steam:1145360").is_none());
    assert!(shipped("app:nope").is_none());
    // order: the app's own entry, then the shipped one, then the global ones
    let mut l = Layouts::default();
    l.global.default = Some(marked("global"));
    l.global.pads.insert("pad".into(), marked("pad"));
    assert_eq!(l.resolve(Some("app:youtube"), "pad", 0), Some(yt));
    assert_eq!(
        l.resolve(Some("lutris:hades"), "pad", 0),
        Some(&marked("pad"))
    );
    l.set_game_player("app:youtube", "YouTube", "slot0", marked("own"));
    assert_eq!(
        l.resolve(Some("app:youtube"), "pad", 0),
        Some(&marked("own"))
    );
    assert_eq!(l.resolve(Some("app:youtube"), "pad", 1), Some(yt));
}

#[test]
fn the_web_browser_follows_a_pointer_layout() {
    let web = shipped("app:browser").expect("the web browser comes with a layout");
    // nothing in it is dropped or repaired
    let mut v = web.clone();
    assert!(v.validate(&[]).is_empty());
    assert_eq!(&v, web);
    let to = |b: P| {
        web.buttons
            .iter()
            .find(|r| r.from == b)
            .map(|r| r.to.clone())
    };
    assert_eq!(to(P::A), Some(Target::Mouse(MouseBtn::Left)));
    assert_eq!(to(P::X), Some(Target::Mouse(MouseBtn::Right)));
    let keys = |t: Option<Target>| match t {
        Some(Target::Chord(m)) => m
            .into_iter()
            .map(|t| match t {
                Target::Key(k) => k,
                other => panic!("not a key: {other:?}"),
            })
            .collect::<Vec<_>>(),
        other => panic!("not a chord: {other:?}"),
    };
    assert_eq!(keys(to(P::B)), ["KeyLeftAlt", "KeyLeft"]);
    // the shoulders stay the pad's (the console turns the tabs, or goes back and forward with Y
    // held), the triggers click: LT right, RT left
    assert_eq!(to(P::Lb), None);
    assert_eq!(to(P::Rb), None);
    assert_eq!(to(P::Lt), Some(Target::Mouse(MouseBtn::Right)));
    assert_eq!(to(P::Rt), Some(Target::Mouse(MouseBtn::Left)));
    for t in web.buttons.iter().map(|r| &r.to) {
        let names: Vec<&str> = match t {
            Target::Key(k) => vec![k.as_str()],
            Target::Chord(m) => m
                .iter()
                .filter_map(|t| match t {
                    Target::Key(k) => Some(k.as_str()),
                    _ => None,
                })
                .collect(),
            _ => vec![],
        };
        for n in names {
            assert!(KEYS.contains(&n), "{n} is not an InputPlumber key");
        }
    }
    assert_eq!(
        web.left,
        StickMode::Mouse {
            speed_pps: BROWSER_POINTER_PPS
        }
    );
    // the right stick is left as it is: the console scrolls the page through the helper
    assert_eq!(web.right, StickMode::Stick);
    assert_ne!(Some(web), shipped("app:youtube"));
}

#[test]
fn stable_id_of_the_library_is_the_game_key() {
    let k = lco_core::library::GameKey {
        id: 7,
        slug: "hades".into(),
        service: "steam".into(),
        service_id: "1145360".into(),
        configpath: String::new(),
    };
    let m = lco_core::library::GameKey {
        id: 8,
        slug: "doom".into(),
        service: String::new(),
        service_id: String::new(),
        configpath: String::new(),
    };
    let mut l = Layouts::default();
    l.set_game_player(&k.stable_id(), "Hades", "slot0", marked("H"));
    l.set_game_player(&m.stable_id(), "Doom", "slot0", marked("M"));
    assert!(l.games.contains_key("steam:1145360") && l.games.contains_key("lutris:doom"));
    assert_eq!(l.resolve(Some(&k.stable_id()), "x", 0), Some(&marked("H")));
}

#[test]
fn copy_use_reset_prune() {
    let mut l = Layouts::default();
    assert!(
        !l.copy_global_to_game("g", "G", "pad", "pad"),
        "no global layout"
    );
    assert!(l.games.is_empty());
    l.global.default = Some(sample());
    assert!(l.copy_global_to_game("g", "G", "pad", "pad"));
    assert_eq!(l.games["g"].players["pad"], sample(), "deep copy");
    l.global.pads.insert("pad".into(), marked("P"));
    assert!(
        l.copy_global_to_game("g", "G", "pad", "slot2"),
        "an own global entry wins over the default"
    );
    assert_eq!(l.games["g"].players["slot2"], marked("P"));
    assert!(l.use_global("g", "pad"));
    assert!(!l.use_global("g", "pad"));
    assert!(l.use_global("g", "slot2"));
    assert!(!l.games.contains_key("g"), "a game with no players goes");
    l.set_game_player("a", "A", "p", marked("1"));
    l.set_game_player("b", "B", "p", marked("2"));
    l.games.insert("empty".into(), GameLayouts::default());
    l.prune_empty();
    assert_eq!(l.games.keys().collect::<Vec<_>>(), ["a", "b"]);
    assert!(l.prune_game("a") && !l.prune_game("a"));
    assert!(l.reset(Some("b"), Some("p")) && l.games.is_empty());
    l.set_game_player("c", "C", "p", marked("3"));
    assert!(l.reset(Some("c"), None));
    assert!(l.reset(None, Some("pad")) && !l.reset(None, Some("pad")));
    assert!(l.reset(None, None) && !l.reset(None, None));
    assert_eq!(l.global, Global::default());
}

#[test]
fn second_corruption_keeps_the_first_backup() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("layouts.json");
    std::fs::write(&p, "{ first").unwrap();
    Layouts::save_locked_at(&p, |_| ()).unwrap();
    std::fs::write(&p, "{ second").unwrap();
    Layouts::save_locked_at(&p, |_| ()).unwrap();
    assert_eq!(
        std::fs::read_to_string(dir.path().join("layouts.json.corrupt")).unwrap(),
        "{ first"
    );
    assert_eq!(
        std::fs::read_to_string(dir.path().join("layouts.json.corrupt.1")).unwrap(),
        "{ second"
    );
}

#[test]
fn unreadable_file_is_never_written_over() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("layouts.json");
    let bytes = b"{\"version\":1,\"x\":\"\xff\"}";
    std::fs::write(&p, bytes).unwrap();
    let r = Layouts::save_locked_at(&p, |l| l.global.default = None);
    assert!(r.is_err());
    assert_eq!(std::fs::read(&p).unwrap(), bytes);
    assert!(!dir.path().join("layouts.json.corrupt").exists());
    // a plain load still reads as empty
    assert_eq!(Layouts::load_from(&p), Layouts::default());
}

#[test]
fn corrupt_file_is_renamed_once_and_starts_empty() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("layouts.json");
    std::fs::write(&p, "{ not json").unwrap();
    // an unlocked load never touches the file
    assert_eq!(Layouts::load_from(&p), Layouts::default());
    assert_eq!(std::fs::read_to_string(&p).unwrap(), "{ not json");
    let c = dir.path().join("layouts.json.corrupt");
    assert!(!c.exists());
    // a locked save moves it aside, once, and writes a fresh file
    Layouts::save_locked_at(&p, |l| l.global.default = None).unwrap();
    assert_eq!(std::fs::read_to_string(&c).unwrap(), "{ not json");
    assert!(Layouts::load_from(&p).notes.is_empty() && p.exists());
    std::fs::remove_file(&p).unwrap();
    // a second load finds nothing and moves nothing
    assert_eq!(Layouts::load_from(&p), Layouts::default());
    assert_eq!(std::fs::read_to_string(&c).unwrap(), "{ not json");
    // valid JSON of the wrong shape is corrupt too
    std::fs::write(
        &p,
        r#"{"version":1,"global":{"default":{"buttons":[{"from":"zz","to":"none"}]}}}"#,
    )
    .unwrap();
    assert_eq!(Layouts::load_from(&p), Layouts::default());
    assert!(p.exists());
    std::fs::write(&p, "[1,2]").unwrap();
    assert_eq!(Layouts::load_from(&p), Layouts::default());
    Layouts::save_locked_at(&p, |_| ()).unwrap();
    assert!(Layouts::load_from(&p).global == Global::default());
}

#[test]
fn newer_version_is_read_only_and_never_written() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("layouts.json");
    let text =
        r#"{"version":5,"global":{"default":{"buttons":[{"from":"a","to":"none"}]}},"shiny":true}"#;
    std::fs::write(&p, text).unwrap();
    let l = Layouts::load_from(&p);
    assert!(l.read_only);
    assert!(l.global.default.is_some(), "still readable");
    assert!(l.save_to(&p).is_err());
    assert!(Layouts::save_locked_at(&p, |l| l.global.default = None).is_err());
    assert_eq!(std::fs::read_to_string(&p).unwrap(), text);
    assert!(!dir.path().join("layouts.json.corrupt").exists());
    // unreadable future shape: empty and still read only
    std::fs::write(&p, r#"{"version":5,"global":42}"#).unwrap();
    let l = Layouts::load_from(&p);
    assert!(l.read_only && l.global == Global::default());
    assert!(p.exists());
}

#[test]
fn load_validates_and_notes_what_it_dropped() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("layouts.json");
    std::fs::write(&p, r#"{"version":1,"global":{"default":{"buttons":[{"from":"guide","to":"none"},{"from":"a","to":{"key":"KeyNope"}},{"from":"b","to":"none"}]}}}"#).unwrap();
    let l = Layouts::load_from(&p);
    assert_eq!(
        l.global.default.unwrap().buttons,
        vec![remap(P::B, Target::None)]
    );
    assert_eq!(l.notes.len(), 2, "{:?}", l.notes);
}

#[test]
fn save_leaves_no_temp_file_and_a_failed_rename_cleans_up() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("layouts.json");
    Layouts::default().save_to(&p).unwrap();
    Layouts::save_locked_at(&p, |l| l.global.default = Some(sample())).unwrap();
    let names: Vec<String> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        names
            .iter()
            .all(|n| n == "layouts.json" || n == "layouts.json.lock"),
        "{names:?}"
    );
    // the target is a directory: the rename fails and the temp file goes
    let bad = dir.path().join("bad.json");
    std::fs::create_dir(&bad).unwrap();
    assert!(Layouts::default().save_to(&bad).is_err());
    let tmps = std::fs::read_dir(dir.path())
        .unwrap()
        .filter(|e| {
            e.as_ref()
                .unwrap()
                .file_name()
                .to_string_lossy()
                .ends_with(".tmp")
        })
        .count();
    assert_eq!(tmps, 0);
    // a folder that cannot be written (not for root)
    use std::os::unix::fs::PermissionsExt;
    let ro = tempfile::tempdir().unwrap();
    std::fs::set_permissions(ro.path(), std::fs::Permissions::from_mode(0o500)).unwrap();
    if std::fs::write(ro.path().join("probe"), "").is_err() {
        assert!(
            Layouts::default()
                .save_to(&ro.path().join("layouts.json"))
                .is_err()
        );
        assert_eq!(std::fs::read_dir(ro.path()).unwrap().count(), 0);
    }
    std::fs::set_permissions(ro.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
}

#[test]
fn eight_threads_under_the_lock_lose_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let p = std::sync::Arc::new(dir.path().join("layouts.json"));
    let hs: Vec<_> = (0..8)
        .map(|t| {
            let p = p.clone();
            std::thread::spawn(move || {
                for i in 0..6 {
                    Layouts::save_locked_at(&p, |l| {
                        l.set_game_player(
                            &format!("steam:{t}"),
                            "n",
                            &format!("slot{i}"),
                            marked("Q"),
                        )
                    })
                    .unwrap();
                }
            })
        })
        .collect();
    for h in hs {
        h.join().unwrap();
    }
    let l = Layouts::load_from(&p);
    assert_eq!(l.games.len(), 8);
    assert!(l.games.values().all(|g| g.players.len() == 6));
}

#[test]
fn save_locked_returns_the_closure_value_and_re_reads() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("layouts.json");
    let mut stale = Layouts::load_from(&p);
    Layouts::save_locked_at(&p, |l| l.global.default = Some(marked("A"))).unwrap();
    stale.global.pads.insert("x".into(), marked("B"));
    let n = Layouts::save_locked_at(&p, |l| {
        l.global.pads.insert("y".into(), marked("C"));
        l.global.pads.len()
    })
    .unwrap();
    assert_eq!(n, 1, "the closure saw what was on disk, not a stale copy");
    let l = Layouts::load_from(&p);
    assert!(
        l.global.default.is_some()
            && l.global.pads.contains_key("y")
            && !l.global.pads.contains_key("x")
    );
}

// ---- validate

#[test]
fn valid_layout_passes_untouched() {
    let mut l = sample();
    let before = l.clone();
    assert!(l.validate(&[P::Guide]).is_empty());
    assert_eq!(l, before);
}

#[test]
fn one_remap_per_source_later_wins() {
    let mut l = PlayerLayout {
        buttons: vec![
            remap(P::A, Target::Pad(P::B)),
            remap(P::X, Target::None),
            remap(P::A, Target::Pad(P::Y)),
        ],
        ..Default::default()
    };
    assert!(l.validate(&[]).is_empty());
    assert_eq!(
        l.buttons,
        vec![remap(P::X, Target::None), remap(P::A, Target::Pad(P::Y))]
    );
}

#[test]
fn guide_is_never_a_source_but_may_be_a_target() {
    let mut l = PlayerLayout {
        buttons: vec![
            remap(P::Guide, Target::Pad(P::A)),
            remap(P::Back, Target::Pad(P::Guide)),
        ],
        ..Default::default()
    };
    let w = l.validate(&[]);
    assert_eq!(w.len(), 1, "{w:?}");
    assert_eq!(l.buttons, vec![remap(P::Back, Target::Pad(P::Guide))]);
}

#[test]
fn combo_buttons_are_neither_source_nor_target_nor_gate() {
    let combo = [P::Back, P::Start];
    let mut l = PlayerLayout {
        buttons: vec![
            remap(P::Back, Target::Pad(P::A)),
            remap(P::A, Target::Pad(P::Start)),
            remap(P::B, Target::Pad(P::X)),
            remap(P::Start, Target::Key("KeyA".into())),
        ],
        gyro: Some(GyroCfg {
            mode: GyroMode::Mouse,
            enable: Gate::Hold(P::Start),
            ..Default::default()
        }),
        ..Default::default()
    };
    let w = l.validate(&combo);
    assert_eq!(w.len(), 4, "{w:?}");
    assert_eq!(l.buttons, vec![remap(P::B, Target::Pad(P::X))]);
    assert_eq!(l.gyro.as_ref().unwrap().mode, GyroMode::Off);
    // the same layout is fine with another combo (revalidated when the combo changes)
    let mut l2 = PlayerLayout {
        buttons: vec![remap(P::Back, Target::Pad(P::A))],
        ..Default::default()
    };
    assert!(l2.validate(&[P::Guide]).is_empty());
    assert_eq!(l2.validate(&[P::Back]).len(), 1);
}

#[test]
fn identity_and_unknown_keys_are_dropped() {
    let mut l = PlayerLayout {
        buttons: vec![
            remap(P::A, Target::Pad(P::A)),
            remap(P::B, Target::Key("KeyBogus".into())),
            remap(P::X, Target::Key("KeyF24".into())),
        ],
        ..Default::default()
    };
    let w = l.validate(&[]);
    assert_eq!(w.len(), 1);
    assert_eq!(l.buttons, vec![remap(P::X, Target::Key("KeyF24".into()))]);
}

#[test]
fn identity_remap_resets_an_earlier_remap_of_the_same_source() {
    let mut l = PlayerLayout {
        buttons: vec![
            remap(P::A, Target::Pad(P::B)),
            remap(P::A, Target::Pad(P::A)),
            remap(P::X, Target::Pad(P::Y)),
        ],
        ..Default::default()
    };
    l.validate(&[]);
    assert_eq!(l.buttons, vec![remap(P::X, Target::Pad(P::Y))]);
}

#[test]
fn stick_dead_zone_never_reaches_zero() {
    let mut l = PlayerLayout {
        left: StickMode::Wasd(0.0),
        right: StickMode::Arrows(-1.0),
        ..Default::default()
    };
    l.validate(&[]);
    assert!(
        matches!(l.left, StickMode::Wasd(d) if d >= 0.05),
        "{:?}",
        l.left
    );
    assert!(
        matches!(l.right, StickMode::Arrows(d) if d >= 0.05),
        "{:?}",
        l.right
    );
}

#[test]
fn stick_rules() {
    let keys = |k: &str| StickMode::Keys {
        up: k.into(),
        down: "KeyS".into(),
        left: "KeyA".into(),
        right: "KeyD".into(),
        deadzone: 7.0,
    };
    let mut l = PlayerLayout {
        left: keys("KeyBad"),
        right: StickMode::Swap,
        ..Default::default()
    };
    assert_eq!(l.validate(&[]).len(), 2);
    assert_eq!((&l.left, &l.right), (&StickMode::Stick, &StickMode::Stick));
    let mut l = PlayerLayout {
        left: keys("KeyW"),
        ..Default::default()
    };
    assert!(l.validate(&[]).is_empty());
    assert!(
        matches!(&l.left, StickMode::Keys { deadzone, .. } if *deadzone == 0.95),
        "{:?}",
        l.left
    );
    // swap needs an unchanged right stick
    let mut l = PlayerLayout {
        left: StickMode::Swap,
        right: StickMode::Wasd(0.3),
        ..Default::default()
    };
    assert_eq!(l.validate(&[]).len(), 1);
    assert_eq!(l.left, StickMode::Stick);
    let mut l = PlayerLayout {
        left: StickMode::Swap,
        ..Default::default()
    };
    assert!(l.validate(&[]).is_empty());
    let mut l = PlayerLayout {
        right: StickMode::Mouse { speed_pps: 0 },
        left: StickMode::Arrows(f32::NAN),
        ..Default::default()
    };
    assert!(l.validate(&[]).is_empty());
    assert_eq!(
        (l.right.clone(), l.left.clone()),
        (StickMode::Mouse { speed_pps: 1 }, StickMode::Arrows(0.3))
    );
}

#[test]
fn gyro_stick_mode_needs_the_plain_right_stick() {
    let g = GyroCfg {
        mode: GyroMode::Stick,
        ..Default::default()
    };
    let mut ok = PlayerLayout {
        gyro: Some(g.clone()),
        left: StickMode::Wasd(0.3),
        ..Default::default()
    };
    assert!(ok.validate(&[]).is_empty());
    for right in [StickMode::Wasd(0.3), StickMode::Mouse { speed_pps: 800 }] {
        let mut l = PlayerLayout {
            gyro: Some(g.clone()),
            right,
            ..Default::default()
        };
        assert_eq!(l.validate(&[]).len(), 1);
        assert_eq!(l.gyro.unwrap().mode, GyroMode::Off);
    }
    // mouse mode does not care
    let mut l = PlayerLayout {
        gyro: Some(GyroCfg {
            mode: GyroMode::Mouse,
            ..Default::default()
        }),
        right: StickMode::Mouse { speed_pps: 800 },
        ..Default::default()
    };
    assert!(l.validate(&[]).is_empty());
}

#[test]
fn gyro_gate_must_be_a_button_a_game_sees() {
    let gyro = |b| {
        Some(GyroCfg {
            mode: GyroMode::Mouse,
            enable: Gate::Hold(b),
            ..Default::default()
        })
    };
    // unmapped button: fine
    let mut l = PlayerLayout {
        gyro: gyro(P::Lb),
        ..Default::default()
    };
    assert!(l.validate(&[]).is_empty());
    // remapped to a key: nothing presses the pad button
    let mut l = PlayerLayout {
        gyro: gyro(P::Lb),
        buttons: vec![remap(P::Lb, Target::Key("KeyF".into()))],
        ..Default::default()
    };
    assert_eq!(l.validate(&[]).len(), 1);
    assert_eq!(l.gyro.unwrap().mode, GyroMode::Off);
    // A -> B: the gate on B works (B is produced), the gate on A does not
    let swap = vec![remap(P::A, Target::Pad(P::B))];
    let mut l = PlayerLayout {
        gyro: gyro(P::B),
        buttons: swap.clone(),
        ..Default::default()
    };
    assert!(l.validate(&[]).is_empty());
    let mut l = PlayerLayout {
        gyro: gyro(P::A),
        buttons: swap,
        ..Default::default()
    };
    assert_eq!(l.validate(&[]).len(), 1);
    // swapped pair: both gates work
    let both = vec![
        remap(P::A, Target::Pad(P::B)),
        remap(P::B, Target::Pad(P::A)),
    ];
    let mut l = PlayerLayout {
        gyro: gyro(P::A),
        buttons: both,
        ..Default::default()
    };
    assert!(l.validate(&[]).is_empty());
    // Toggle is checked like Hold
    let mut l = PlayerLayout {
        gyro: Some(GyroCfg {
            enable: Gate::Toggle(P::Rb),
            ..Default::default()
        }),
        buttons: vec![remap(P::Rb, Target::None)],
        ..Default::default()
    };
    assert_eq!(l.validate(&[]).len(), 1);
}

#[test]
fn gyro_numbers_are_repaired() {
    let mut l = PlayerLayout {
        gyro: Some(GyroCfg {
            sens: f32::NAN,
            sens_y: Some(-3.0),
            smoothing_ms: 99_999,
            stick_max_dps: 1.0,
            stick_deadzone: 9.0,
            ..Default::default()
        }),
        ..Default::default()
    };
    assert!(l.validate(&[]).is_empty());
    let g = l.gyro.unwrap();
    assert_eq!(
        (
            g.sens,
            g.sens_y,
            g.smoothing_ms,
            g.stick_max_dps,
            g.stick_deadzone
        ),
        (1.0, Some(0.01), 500, 30.0, 0.5)
    );
}

#[test]
fn layouts_validate_names_the_place() {
    let mut l = Layouts::default();
    l.global.default = Some(PlayerLayout {
        buttons: vec![remap(P::Guide, Target::None)],
        ..Default::default()
    });
    l.set_game_player(
        "steam:1",
        "Hades",
        "slot0",
        PlayerLayout {
            buttons: vec![remap(P::Back, Target::None)],
            ..Default::default()
        },
    );
    let w = l.validate(&[P::Back]);
    assert_eq!(w.len(), 2, "{w:?}");
    assert!(
        w[0].starts_with("global default:") && w[1].contains("Hades (steam:1) player slot0"),
        "{w:?}"
    );
}

// ---- pad options and the face swap -----------------------------------------------------

fn rm(from: P, to: Target) -> Remap {
    Remap { from, to }
}

#[test]
fn deadzone_clamp() {
    let d = Deadzone {
        left_inner: 0.9,
        left_outer: 0.1,
        right_inner: f32::NAN,
        right_outer: 2.0,
        lt_min: 0.9,
        rt_min: -1.0,
    }
    .clamped();
    assert_eq!(d.left_inner, Deadzone::INNER_MAX);
    assert!(d.left_outer >= d.left_inner + Deadzone::GAP - 1e-6);
    assert_eq!((d.right_inner, d.right_outer), (0.0, 1.0));
    assert_eq!((d.lt_min, d.rt_min), (Deadzone::TRIGGER_MAX, 0.0));
    assert!(Deadzone::default().is_identity() && !d.is_identity());
}

#[test]
fn pad_opts_neutral_entries_vanish() {
    let mut g = Global::default();
    g.set_opts("k", PadOpts::default());
    assert!(g.opts_for("k").is_none() && g.pad_opts.is_empty());
    g.set_opts(
        "k",
        PadOpts {
            nintendo: false,
            deadzone: Some(Deadzone::default()),
            ..PadOpts::default()
        },
    );
    assert!(g.pad_opts.is_empty());
    g.set_opts(
        "k",
        PadOpts {
            nintendo: true,
            deadzone: Some(Deadzone {
                left_inner: 5.0,
                ..Deadzone::default()
            }),
            ..PadOpts::default()
        },
    );
    let o = g.opts_for("k").unwrap();
    assert_eq!(o.deadzone.unwrap().left_inner, Deadzone::INNER_MAX);
}

#[test]
fn face_swap_of_an_empty_layout_is_four_remaps() {
    let l = PlayerLayout::default().with_face_swap();
    assert_eq!(l.buttons.len(), 4);
    for (a, b) in [(P::A, P::B), (P::B, P::A), (P::X, P::Y), (P::Y, P::X)] {
        assert!(l.buttons.contains(&rm(a, Target::Pad(b))), "{a:?}");
    }
}

#[test]
fn face_swap_keeps_own_remaps_and_retargets() {
    let l = PlayerLayout {
        buttons: vec![
            rm(P::A, Target::Key("KeySpace".into())),
            rm(P::Lb, Target::Pad(P::A)),
        ],
        ..PlayerLayout::default()
    }
    .with_face_swap();
    assert!(
        l.buttons
            .contains(&rm(P::A, Target::Key("KeySpace".into())))
    );
    assert!(
        !l.buttons
            .iter()
            .any(|r| r.from == P::A && matches!(r.to, Target::Pad(_)))
    );
    assert!(l.buttons.contains(&rm(P::B, Target::Pad(P::A))));
    assert!(
        l.buttons.contains(&rm(P::Lb, Target::Pad(P::B))),
        "retargeted"
    );
}

// ---- action sets, layers, menus ----

fn layer(id: &str) -> ActionLayer {
    ActionLayer {
        id: id.into(),
        name: id.into(),
        ..ActionLayer::default()
    }
}

fn menu(id: &str, n: usize) -> VirtualMenu {
    VirtualMenu {
        id: id.into(),
        name: id.into(),
        entries: (0..n)
            .map(|i| MenuEntry {
                label: format!("e{i}"),
                chord: vec![Target::Key("KeyE".into())],
            })
            .collect(),
        ..VirtualMenu::default()
    }
}

fn set(id: &str) -> ActionSet {
    ActionSet {
        id: id.into(),
        name: id.into(),
        ..ActionSet::default()
    }
}

fn rich() -> PlayerLayout {
    let mut aim = layer("aim");
    aim.buttons = vec![remap(P::A, Target::Key("KeyF".into()))];
    aim.right = Some(StickMode::Mouse { speed_pps: 900 });
    let mut combat = set("s1");
    combat.buttons = vec![
        remap(P::Y, Target::Set("base".into())),
        remap(P::X, Target::Pad(P::X)),
    ];
    combat.left = Some(StickMode::Arrows(0.3));
    combat.layers = vec![layer("l2")];
    PlayerLayout {
        buttons: vec![
            remap(P::A, Target::Key("KeyE".into())),
            remap(P::X, Target::Key("KeyQ".into())),
            remap(P::Y, Target::Set("s1".into())),
            remap(
                P::Lb,
                Target::Layer {
                    id: "aim".into(),
                    mode: LayerMode::Hold,
                },
            ),
            remap(P::Rb, Target::Menu("m1".into())),
        ],
        layers: vec![aim],
        sets: vec![combat],
        menus: vec![menu("m1", 4)],
        ..PlayerLayout::default()
    }
}

#[test]
fn v1_layouts_stay_byte_equal_and_write_version_1() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("layouts.json");
    let mut l = Layouts::default();
    l.global.default = Some(sample());
    assert_eq!(l.version_needed(), 1);
    l.save_to(&p).unwrap();
    let text = std::fs::read_to_string(&p).unwrap();
    assert!(text.contains("\"version\": 1"), "{text}");
    for k in ["sets", "layers", "menus"] {
        assert!(!text.contains(k), "{k} leaked into a v1 file");
    }
    let back = Layouts::load_from(&p);
    assert_eq!(back.global.default, l.global.default);
    back.save_to(&p).unwrap();
    assert_eq!(std::fs::read_to_string(&p).unwrap(), text);
}

#[test]
fn v2_roundtrip_and_version_needed() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("layouts.json");
    let mut l = Layouts::default();
    l.games
        .entry("steam:1".into())
        .or_default()
        .players
        .insert("slot0".into(), rich());
    assert_eq!(l.version_needed(), 2);
    l.save_to(&p).unwrap();
    assert!(
        std::fs::read_to_string(&p)
            .unwrap()
            .contains("\"version\": 2")
    );
    let back = Layouts::load_from(&p);
    assert!(!back.read_only);
    assert_eq!(back.version, 2);
    assert!(back.notes.is_empty(), "{:?}", back.notes);
    assert_eq!(back.games["steam:1"].players["slot0"], rich());
    // only the menus alone also need 2, and removing everything goes back to 1
    let mut only_menu = Layouts::default();
    only_menu.global.default = Some(PlayerLayout {
        menus: vec![menu("m", 2)],
        ..PlayerLayout::default()
    });
    assert_eq!(only_menu.version_needed(), 2);
    only_menu.global.default = None;
    assert_eq!(only_menu.version_needed(), 1);
}

#[test]
fn version_5_is_read_only_and_version_2_is_read() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("layouts.json");
    std::fs::write(
        &p,
        r#"{"version":5,"global":{"default":{"sets":[{"id":"s1","name":"x"}]}}}"#,
    )
    .unwrap();
    let l = Layouts::load_from(&p);
    assert!(l.read_only && l.save_to(&p).is_err());
    std::fs::write(
        &p,
        r#"{"version":2,"global":{"default":{"sets":[{"id":"s1","name":"x"}]}}}"#,
    )
    .unwrap();
    let l = Layouts::load_from(&p);
    assert!(!l.read_only);
    assert_eq!(l.global.default.unwrap().sets.len(), 1);
}

#[test]
fn new_targets_serialize_by_name() {
    let r = vec![
        remap(P::Y, Target::Set("s1".into())),
        remap(
            P::Lb,
            Target::Layer {
                id: "aim".into(),
                mode: LayerMode::Toggle,
            },
        ),
        remap(P::Rb, Target::Menu("m1".into())),
    ];
    let j = serde_json::to_string(&r).unwrap();
    assert!(j.contains(r#""to":{"set":"s1"}"#), "{j}");
    assert!(
        j.contains(r#""to":{"layer":{"id":"aim","mode":"toggle"}}"#),
        "{j}"
    );
    assert!(j.contains(r#""to":{"menu":"m1"}"#), "{j}");
    assert_eq!(serde_json::from_str::<Vec<Remap>>(&j).unwrap(), r);
}

#[test]
fn layer_target_without_mode_parses_as_hold() {
    let r: Vec<Remap> =
        serde_json::from_str(r#"[{"from":"lb","to":{"layer":{"id":"aim"}}}]"#).unwrap();
    assert_eq!(
        r[0].to,
        Target::Layer {
            id: "aim".into(),
            mode: LayerMode::Hold
        }
    );
}

#[test]
fn chord_duplicates_that_are_not_adjacent_are_removed() {
    let mut l = rich();
    let m = &mut l.menus[0];
    m.entries[0].chord = vec![
        Target::Key("KeyA".into()),
        Target::Key("KeyB".into()),
        Target::Key("KeyA".into()),
    ];
    l.validate(&[]);
    assert_eq!(
        l.menus[0].entries[0].chord,
        vec![Target::Key("KeyA".into()), Target::Key("KeyB".into())]
    );
}

#[test]
fn set_layer_is_judged_against_the_repaired_set_right_stick() {
    let mut l = rich();
    l.sets[0].right = Some(StickMode::Swap); // invalid: repaired to Stick
    l.sets[0].layers[0].left = Some(StickMode::Swap);
    let w = l.validate(&[]);
    assert_eq!(l.sets[0].right, Some(StickMode::Stick), "{w:?}");
    assert_eq!(l.sets[0].layers[0].left, Some(StickMode::Swap), "{w:?}");
}

#[test]
fn rich_layout_validates_clean() {
    let mut l = rich();
    let w = l.validate(&[]);
    assert!(w.is_empty(), "{w:?}");
    assert_eq!(l, rich());
}

#[test]
fn set_view_overlays_buttons_sticks_and_layers() {
    let l = rich();
    assert_eq!(l.set_count(), 2);
    assert_eq!(
        (l.set_id(0), l.set_id(1), l.set_id(9)),
        ("base", "s1", "base")
    );
    assert_eq!(l.set_index("s1"), Some(1));
    assert_eq!(l.set_view(0), l);
    assert_eq!(l.set_view(7), l);
    let v = l.set_view(1);
    // Y replaced, X reset by the identity remap, A and menu kept, the base layer activator (no such layer here) gone
    assert!(v.buttons.contains(&remap(P::Y, Target::Set("base".into()))));
    assert!(!v.buttons.iter().any(|r| r.from == P::X));
    assert!(v.buttons.contains(&remap(P::A, Target::Key("KeyE".into()))));
    assert!(v.buttons.contains(&remap(P::Rb, Target::Menu("m1".into()))));
    assert!(!v.buttons.iter().any(|r| r.from == P::Lb));
    assert_eq!(v.left, StickMode::Arrows(0.3));
    assert_eq!(v.right, StickMode::Stick);
    assert_eq!(
        v.layers.iter().map(|l| l.id.as_str()).collect::<Vec<_>>(),
        ["l2"]
    );
    assert_eq!(v.menus, l.menus);
    assert_eq!(v.sets, l.sets);
}

#[test]
fn caps_ids_and_names() {
    let mut l = PlayerLayout::default();
    l.sets = (0..12).map(|i| set(&format!("s{i}"))).collect();
    l.sets.push(set("base"));
    l.menus = (0..10).map(|i| menu(&format!("m{i}"), 2)).collect();
    l.layers = (0..9).map(|i| layer(&format!("l{i}"))).collect();
    let w = l.validate(&[]);
    assert_eq!(l.sets.len(), MAX_SETS, "{w:?}");
    assert_eq!(l.menus.len(), MAX_MENUS);
    assert_eq!(l.layers.len(), MAX_LAYERS);
    let mut l = PlayerLayout::default();
    l.sets = vec![set("s1"), set("s1"), set("Bad Id"), set("base"), set("")];
    l.layers = vec![layer("a"), layer("a")];
    l.sets[0].layers = vec![layer("a"), layer("b")];
    l.sets[0].name = "n".repeat(40);
    l.validate(&[]);
    assert_eq!(l.sets.len(), 1);
    assert_eq!(l.sets[0].name.len(), 24);
    assert_eq!(l.layers.len(), 1);
    assert_eq!(
        l.sets[0]
            .layers
            .iter()
            .map(|x| x.id.as_str())
            .collect::<Vec<_>>(),
        ["b"]
    );
}

#[test]
fn unknown_targets_become_none() {
    let mut l = rich();
    l.buttons.push(remap(P::B, Target::Set("nope".into())));
    l.buttons.push(remap(
        P::Start,
        Target::Layer {
            id: "l2".into(),
            mode: LayerMode::Hold,
        },
    )); // a layer of another set
    l.buttons.push(remap(P::Back, Target::Menu("zzz".into())));
    let w = l.validate(&[]);
    assert_eq!(w.len(), 3, "{w:?}");
    for b in [P::B, P::Start, P::Back] {
        assert!(l.buttons.contains(&remap(b, Target::None)));
    }
    assert!(l.buttons.contains(&remap(P::Y, Target::Set("s1".into()))));
}

#[test]
fn layers_do_not_nest_and_do_not_remap_their_own_activator() {
    let mut l = rich();
    l.layers[0]
        .buttons
        .push(remap(P::Y, Target::Set("s1".into())));
    l.layers[0]
        .buttons
        .push(remap(P::X, Target::Menu("m1".into())));
    l.layers[0]
        .buttons
        .push(remap(P::Lb, Target::Key("KeyG".into()))); // the activator itself
    let w = l.validate(&[]);
    assert_eq!(w.len(), 3, "{w:?}");
    assert_eq!(
        l.layers[0].buttons,
        vec![remap(P::A, Target::Key("KeyF".into()))]
    );
}

#[test]
fn guide_and_combo_are_never_openers_or_chords() {
    let mut l = rich();
    l.buttons.push(remap(P::Guide, Target::Menu("m1".into())));
    l.buttons.push(remap(
        P::Back,
        Target::Layer {
            id: "aim".into(),
            mode: LayerMode::Hold,
        },
    ));
    l.sets[0]
        .buttons
        .push(remap(P::Guide, Target::Set("base".into())));
    let w = l.validate(&[P::Back]);
    assert_eq!(w.len(), 3, "{w:?}");
    assert!(
        !l.buttons
            .iter()
            .any(|r| r.from == P::Guide || r.from == P::Back)
    );
    assert!(!l.sets[0].buttons.iter().any(|r| r.from == P::Guide));
    // chord: only Key/Mouse, never Pad/None/activators
    let mut l = PlayerLayout::default();
    let mut m = menu("m1", 3);
    m.entries[0].chord = vec![Target::Pad(P::A), Target::Key("KeyA".into())];
    m.entries[1].chord = vec![Target::Pad(P::Guide)];
    m.entries[2].chord = vec![Target::Mouse(MouseBtn::Left), Target::Key("KeyNope".into())];
    l.menus = vec![m];
    l.validate(&[]);
    let e = &l.menus[0].entries;
    assert_eq!(
        e.len(),
        2,
        "the entry with only a pad button presses nothing"
    );
    assert_eq!(e[0].chord, vec![Target::Key("KeyA".into())]);
    assert_eq!(e[1].chord, vec![Target::Mouse(MouseBtn::Left)]);
}

#[test]
fn menu_entry_counts_and_numbers() {
    let mut l = PlayerLayout::default();
    l.menus = vec![menu("one", 1), menu("many", 20), menu("two", 2)];
    l.menus[2].select_deflection = f32::NAN;
    l.menus[2].size = 5.0;
    l.menus[2].opacity = 0.0;
    l.menus[2].name = String::new();
    l.buttons = vec![
        remap(P::Rb, Target::Menu("one".into())),
        remap(P::Lb, Target::Menu("many".into())),
    ];
    let w = l.validate(&[]);
    assert_eq!(
        l.menus.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(),
        ["many", "two"],
        "{w:?}"
    );
    assert_eq!(l.menus[0].entries.len(), MAX_ENTRIES);
    let m = &l.menus[1];
    assert_eq!(
        (m.select_deflection, m.size, m.opacity, m.name.as_str()),
        (0.35, 0.7, 0.3, "two")
    );
    // the opener of the dropped menu now does nothing
    assert!(l.buttons.contains(&remap(P::Rb, Target::None)));
    assert!(
        l.buttons
            .contains(&remap(P::Lb, Target::Menu("many".into())))
    );
}

#[test]
fn set_and_layer_sticks_are_repaired() {
    let mut l = rich();
    l.sets[0].right = Some(StickMode::Swap);
    l.sets[0].left = Some(StickMode::Keys {
        up: "KeyNope".into(),
        down: "KeyS".into(),
        left: "KeyA".into(),
        right: "KeyD".into(),
        deadzone: 0.3,
    });
    l.layers[0].left = Some(StickMode::Swap); // right of this layer is Mouse
    let w = l.validate(&[]);
    assert_eq!(w.len(), 3, "{w:?}");
    assert_eq!(l.sets[0].right, Some(StickMode::Stick));
    assert_eq!(l.sets[0].left, Some(StickMode::Stick));
    assert_eq!(l.layers[0].left, Some(StickMode::Stick));
}

#[test]
fn identity_remaps_survive_in_sets_and_layers_only() {
    let mut l = rich();
    l.layers[0].buttons.push(remap(P::B, Target::Pad(P::B)));
    l.buttons.push(remap(P::B, Target::Pad(P::B)));
    l.validate(&[]);
    assert!(
        l.layers[0]
            .buttons
            .contains(&remap(P::B, Target::Pad(P::B)))
    );
    assert!(!l.buttons.iter().any(|r| r.from == P::B));
    assert!(l.sets[0].buttons.contains(&remap(P::X, Target::Pad(P::X))));
}

#[test]
fn info_lines_name_dead_ends_and_reserved_buttons() {
    let l = rich();
    assert!(l.info().is_empty(), "{:?}", l.info());
    let mut l = rich();
    l.sets[0].buttons.retain(|r| r.from != P::Y);
    l.buttons.push(remap(P::B, Target::Key("KeyB".into())));
    let i = l.info();
    assert_eq!(i.len(), 2, "{i:?}");
    assert!(PlayerLayout::default().info().is_empty());
}

#[test]
fn nothing_new_means_nothing_changes() {
    let mut l = sample();
    let before = l.clone();
    assert!(l.validate(&[]).is_empty());
    assert_eq!(l, before);
    assert!(!l.uses_sets());
    assert_eq!(l.set_view(0), l);
    assert_eq!((l.set_count(), l.set_id(0)), (1, "base"));
}

fn chord(ms: Vec<Target>) -> Target {
    Target::Chord(ms)
}

#[test]
fn chord_serialises_and_reads_back() {
    let t = chord(vec![
        Target::Key("KeyW".into()),
        Target::Mouse(MouseBtn::Left),
    ]);
    let v = serde_json::to_value(&t).unwrap();
    assert_eq!(
        v,
        serde_json::json!({"chord": [{"key": "KeyW"}, {"mouse": "left"}]})
    );
    assert_eq!(serde_json::from_value::<Target>(v).unwrap(), t);
}

#[test]
fn fix_remaps_cleans_chords() {
    let key = |k: &str| Target::Key(k.into());
    let run = |to: Target| {
        let mut w = Vec::new();
        let out = fix_remaps(vec![remap(P::A, to)], &[], "", false, &mut w);
        (out, w)
    };
    let good = chord(vec![key("KeyW"), Target::Mouse(MouseBtn::Left)]);
    let (out, w) = run(good.clone());
    assert_eq!(out, vec![remap(P::A, good)]);
    assert!(w.is_empty());
    // a repeated member is dropped, which leaves one member: that member
    let (out, _) = run(chord(vec![key("KeyW"), key("KeyW")]));
    assert_eq!(out, vec![remap(P::A, key("KeyW"))]);
    let (out, _) = run(chord(vec![key("KeyW")]));
    assert_eq!(out, vec![remap(P::A, key("KeyW"))]);
    // a pad button, a set or an unknown key refuses the whole chord
    for bad in [
        Target::Pad(P::B),
        Target::Set("s1".into()),
        key("KeyNoSuch"),
    ] {
        let (out, w) = run(chord(vec![key("KeyW"), bad]));
        assert!(out.is_empty());
        assert_eq!(w.len(), 1);
    }
    // a chord with nothing in it is refused like a bad key
    let (out, w) = run(chord(vec![]));
    assert!(out.is_empty());
    assert_eq!(w.len(), 1);
    let (out, w) = run(chord(vec![
        key("KeyA"),
        key("KeyB"),
        key("KeyC"),
        key("KeyD"),
        key("KeyE"),
    ]));
    assert_eq!(w.len(), 1);
    match &out[0].to {
        Target::Chord(m) => assert_eq!(m.len(), MAX_CHORD),
        t => panic!("{t:?}"),
    }
}

#[test]
fn a_chord_needs_file_version_3() {
    let with = |l: PlayerLayout| {
        let mut ls = Layouts::default();
        ls.global.default = Some(l);
        ls.version_needed()
    };
    let c = chord(vec![Target::Key("KeyW".into()), Target::Key("KeyA".into())]);
    assert_eq!(with(sample()), 1);
    let mut base = sample();
    base.buttons.push(remap(P::X, c.clone()));
    assert_eq!(with(base), 3);
    let mut in_set = sample();
    in_set.sets.push(ActionSet {
        id: "s1".into(),
        name: "S".into(),
        buttons: vec![remap(P::X, c)],
        left: None,
        right: None,
        layers: vec![],
    });
    assert!(in_set.uses_chords());
    assert_eq!(with(in_set), 3);
    // sets alone stay at 2
    let mut sets_only = sample();
    sets_only.sets.push(ActionSet {
        id: "s2".into(),
        name: "S".into(),
        ..Default::default()
    });
    assert_eq!(with(sets_only), 2);
}

#[test]
fn an_inherited_swap_resets_the_right_stick_of_a_set_or_layer() {
    // set with its own right stick under the base's swap
    let mut s1 = set("s1");
    s1.right = Some(StickMode::Wasd(0.3));
    let mut l = PlayerLayout {
        left: StickMode::Swap,
        sets: vec![s1],
        ..Default::default()
    };
    let w = l.validate(&[]);
    assert_eq!(w.len(), 1, "{w:?}");
    assert_eq!(l.sets[0].right, None);
    assert_eq!(l.left, StickMode::Swap);
    // a base layer
    let mut a = layer("aim");
    a.right = Some(StickMode::Mouse { speed_pps: 900 });
    let mut l = PlayerLayout {
        left: StickMode::Swap,
        layers: vec![a],
        ..Default::default()
    };
    assert_eq!(l.validate(&[]).len(), 1);
    assert_eq!(l.layers[0].right, None);
    // a layer inside a set that swaps on its own
    let mut a = layer("aim");
    a.right = Some(StickMode::Mouse { speed_pps: 900 });
    let mut s1 = set("s1");
    s1.left = Some(StickMode::Swap);
    s1.layers = vec![a];
    let mut l = PlayerLayout {
        sets: vec![s1],
        ..Default::default()
    };
    assert_eq!(l.validate(&[]).len(), 1);
    assert_eq!(l.sets[0].layers[0].right, None);
    // a set that cancels the swap may change the right stick
    let mut s1 = set("s1");
    s1.left = Some(StickMode::Stick);
    s1.right = Some(StickMode::Wasd(0.3));
    let mut l = PlayerLayout {
        left: StickMode::Swap,
        sets: vec![s1],
        ..Default::default()
    };
    assert!(l.validate(&[]).is_empty());
}

#[test]
fn gyro_stick_mode_warns_where_a_set_or_layer_changes_the_right_stick() {
    let g = GyroCfg {
        mode: GyroMode::Stick,
        ..Default::default()
    };
    let mut s1 = set("s1");
    s1.right = Some(StickMode::Mouse { speed_pps: 800 });
    let mut inner = layer("in");
    inner.right = Some(StickMode::Wasd(0.3));
    let mut s2 = set("s2");
    s2.layers = vec![inner];
    let mut l = PlayerLayout {
        gyro: Some(g),
        sets: vec![s1, s2],
        ..Default::default()
    };
    let w = l.validate(&[]);
    assert_eq!(w.len(), 2, "{w:?}");
    assert!(w.iter().all(|m| m.contains("gyro stick mode")));
    // the gyro stays on: it still works in the base
    assert_eq!(l.gyro.unwrap().mode, GyroMode::Stick);
}

#[test]
fn a_repeated_key_in_a_menu_entry_has_its_own_warning() {
    let mut m = menu("m1", 3);
    m.entries[0].chord = vec![Target::Key("KeyE".into()), Target::Key("KeyE".into())];
    let mut l = PlayerLayout {
        menus: vec![m],
        ..Default::default()
    };
    let w = l.validate(&[]);
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(w[0].contains("a key can only appear once"), "{w:?}");
    assert_eq!(l.menus[0].entries[0].chord.len(), 1);
    // a target that is not a key still gets the old text
    let mut m = menu("m1", 3);
    m.entries[0].chord = vec![Target::Key("KeyE".into()), Target::Pad(P::A)];
    let mut l = PlayerLayout {
        menus: vec![m],
        ..Default::default()
    };
    let w = l.validate(&[]);
    assert_eq!(w.len(), 1);
    assert!(w[0].contains("only keys and mouse buttons"), "{w:?}");
}

#[test]
fn calibration_applies_to_plain_and_swapped_sticks_only() {
    assert!(StickMode::Stick.calibration_applies());
    assert!(StickMode::Swap.calibration_applies());
    assert!(!StickMode::Mouse { speed_pps: 800 }.calibration_applies());
    assert!(!StickMode::Wasd(0.3).calibration_applies());
}

// ---- profiles and slot tables (version 4) ----

fn gscope(key: &str) -> Scope {
    Scope::Game {
        key: key.into(),
        name: key.to_uppercase(),
    }
}

/// A file with global profiles `racing` and `story` and a game `steam:1` with its own `own`.
fn with_profiles() -> Layouts {
    let mut l = Layouts::default();
    l.global.default = Some(marked("D"));
    l.global.profiles.insert(
        "racing".into(),
        Profile {
            name: "Racing".into(),
            layout: marked("R"),
        },
    );
    l.global.profiles.insert(
        "story".into(),
        Profile {
            name: "Story".into(),
            layout: marked("S"),
        },
    );
    let g = l.games.entry("steam:1".into()).or_default();
    g.name = "One".into();
    g.profiles.insert(
        "own".into(),
        Profile {
            name: "Mine".into(),
            layout: marked("O"),
        },
    );
    l
}

fn tag(l: Option<&PlayerLayout>) -> Option<String> {
    l.map(|l| match &l.buttons[0].to {
        Target::Key(k) => k.clone(),
        o => panic!("{o:?}"),
    })
}

#[test]
fn slot_ref_round_trips_and_reads_leniently() {
    for (r, text) in [
        (SlotRef::Default, "\"default\""),
        (SlotRef::Global("racing".into()), "\"g:racing\""),
        (SlotRef::Game("p1".into()), "\"p:p1\""),
    ] {
        assert_eq!(serde_json::to_string(&r).unwrap(), text);
        assert_eq!(serde_json::from_str::<SlotRef>(text).unwrap(), r);
        assert_eq!(SlotRef::parse(&r.as_str()), r);
    }
    for odd in [
        "",
        "x:1",
        "g:",
        "p:",
        "g:BAD ID",
        "G:racing",
        "g:12345678901234567",
    ] {
        assert_eq!(SlotRef::parse(odd), SlotRef::Default, "{odd:?}");
        let j = serde_json::to_string(odd).unwrap();
        assert_eq!(
            serde_json::from_str::<SlotRef>(&j).unwrap(),
            SlotRef::Default
        );
    }
    // not even a string
    for odd in ["7", "null", "[1]", "{\"a\":1}"] {
        assert_eq!(
            serde_json::from_str::<SlotRef>(odd).unwrap(),
            SlotRef::Default
        );
    }
}

#[test]
fn slot_tables_use_string_keys_and_survive_bad_ones() {
    let mut g = Global::default();
    g.slots.insert(0, SlotRef::Global("racing".into()));
    g.slots.insert(10, SlotRef::Global("story".into()));
    let text = serde_json::to_string(&g).unwrap();
    assert!(
        text.contains(r#""slots":{"0":"g:racing","10":"g:story"}"#),
        "{text}"
    );
    assert_eq!(serde_json::from_str::<Global>(&text).unwrap(), g);
    // a key that is no number is dropped, an unreadable value is dropped too (inherit, never a Default pin),
    // a non-object table is empty: never an error
    let g: Global = serde_json::from_str(
        r#"{"slots":{"0":"g:racing","x":"g:story","-1":"default","1":"default","2":5}}"#,
    )
    .unwrap();
    assert_eq!(g.slots.len(), 2);
    assert_eq!(g.slots[&0], SlotRef::Global("racing".into()));
    assert_eq!(g.slots[&1], SlotRef::Default, "a readable default stays");
    assert!(!g.slots.contains_key(&2), "the unreadable value is dropped");
    let g: Global = serde_json::from_str(
        r#"{"slots":{"0":7,"1":"zzz","2":"g:","3":"p:BAD ID","4":null,"5":"p:ok"}}"#,
    )
    .unwrap();
    assert_eq!(g.slots.keys().copied().collect::<Vec<_>>(), [5]);
    let g: Global = serde_json::from_str(r#"{"slots":[1,2]}"#).unwrap();
    assert!(g.slots.is_empty());
    let g: GameLayouts = serde_json::from_str(r#"{"slots":null,"profiles":{}}"#).unwrap();
    assert!(g.slots.is_empty() && g.profiles.is_empty());
}

#[test]
fn resolve_slot_chain() {
    let mut l = with_profiles();
    let r = |l: &Layouts, g: Option<&str>, slot| tag(l.resolve_slot(g, slot, "pad"));
    // no tables: the legacy tail, here global.default
    assert_eq!(r(&l, Some("steam:1"), 0), Some("KeyD".into()));
    // no game: never a layout
    assert_eq!(r(&l, None, 0), None);
    // global table
    l.global.slots.insert(0, SlotRef::Global("racing".into()));
    assert_eq!(r(&l, Some("steam:1"), 0), Some("KeyR".into()));
    assert_eq!(r(&l, Some("steam:1"), 1), Some("KeyD".into()));
    assert_eq!(
        r(&l, Some("steam:2"), 0),
        Some("KeyR".into()),
        "a game with no entry inherits"
    );
    assert_eq!(r(&l, None, 0), None);
    // the game pins
    l.games
        .get_mut("steam:1")
        .unwrap()
        .slots
        .insert(0, SlotRef::Game("own".into()));
    assert_eq!(r(&l, Some("steam:1"), 0), Some("KeyO".into()));
    l.games
        .get_mut("steam:1")
        .unwrap()
        .slots
        .insert(0, SlotRef::Global("story".into()));
    assert_eq!(r(&l, Some("steam:1"), 0), Some("KeyS".into()));
    // pinned to Default stops the chain: global.default, not the global table's racing
    l.games
        .get_mut("steam:1")
        .unwrap()
        .slots
        .insert(0, SlotRef::Default);
    assert_eq!(r(&l, Some("steam:1"), 0), Some("KeyD".into()));
    // ... and with no Default profile it is the stock layout, even though global.pads has an entry
    l.global.default = None;
    l.global.pads.insert("pad".into(), marked("P"));
    assert_eq!(r(&l, Some("steam:1"), 0), None);
    // the other game falls to the global table; slot 3 to the legacy tail (global.pads)
    assert_eq!(r(&l, Some("steam:2"), 0), Some("KeyR".into()));
    assert_eq!(r(&l, Some("steam:2"), 3), Some("KeyP".into()));
}

#[test]
fn resolve_slot_dangling_ids_fall_through() {
    let mut l = with_profiles();
    l.global.slots.insert(0, SlotRef::Global("racing".into()));
    let g = l.games.get_mut("steam:1").unwrap();
    g.slots.insert(0, SlotRef::Game("gone".into()));
    // a dangling game pin continues to the global table
    assert_eq!(
        tag(l.resolve_slot(Some("steam:1"), 0, "pad")),
        Some("KeyR".into())
    );
    // a dangling global entry continues to the legacy tail
    l.global.slots.insert(0, SlotRef::Global("gone".into()));
    assert_eq!(
        tag(l.resolve_slot(Some("steam:1"), 0, "pad")),
        Some("KeyD".into())
    );
    // a Game reference in the global table is dangling too
    l.global.slots.insert(0, SlotRef::Game("own".into()));
    assert_eq!(
        tag(l.resolve_slot(Some("steam:2"), 0, "pad")),
        Some("KeyD".into())
    );
    // a Default entry in the global table is the same as none: the legacy per-pad entry still wins
    l.global.slots.insert(0, SlotRef::Default);
    l.global.pads.insert("pad".into(), marked("P"));
    assert_eq!(
        tag(l.resolve_slot(Some("steam:2"), 0, "pad")),
        Some("KeyP".into())
    );
}

#[test]
fn resolve_slot_keeps_the_legacy_order() {
    let mut l = Layouts::default();
    l.global.default = Some(marked("D"));
    l.global.pads.insert("pad".into(), marked("P"));
    l.games
        .entry("steam:1".into())
        .or_default()
        .players
        .insert("slot2".into(), marked("L"));
    l.games
        .get_mut("steam:1")
        .unwrap()
        .players
        .insert("pad".into(), marked("G"));
    for (g, slot, pad) in [
        (Some("steam:1"), 2u32, "pad"),
        (Some("steam:1"), 2, "other"),
        (Some("steam:1"), 0, "pad"),
        (Some("steam:1"), 0, "other"),
        (Some("app:x"), 0, "pad"),
        (Some("steam:9"), 0, "other"),
    ] {
        assert_eq!(
            l.resolve_slot(g, slot, pad),
            l.resolve(g, pad, slot as usize),
            "{g:?} {slot} {pad}"
        );
    }
    // the shipped layout still comes before global.pads
    if let Some(app) = ["app:xbox", "app:steam-deck"]
        .iter()
        .find(|k| shipped(k).is_some())
    {
        assert_eq!(l.resolve_slot(Some(app), 0, "pad"), shipped(app));
    }
}

#[test]
fn slot_label_for_each_source() {
    let mut l = with_profiles();
    let lab = |l: &Layouts, g: Option<&str>, s| {
        let x = l.slot_label(g, s);
        (x.name, x.source)
    };
    let d = ("Default".to_string(), SlotSource::Default);
    assert_eq!(lab(&l, None, 0), d);
    assert_eq!(
        lab(&l, Some("steam:1"), 0),
        ("Default".into(), SlotSource::Inherit)
    );
    l.global.slots.insert(0, SlotRef::Global("racing".into()));
    assert_eq!(lab(&l, None, 0), ("Racing".into(), SlotSource::Global));
    assert_eq!(
        lab(&l, Some("steam:1"), 0),
        ("Racing".into(), SlotSource::Inherit)
    );
    assert_eq!(
        lab(&l, Some("nogame"), 0),
        ("Racing".into(), SlotSource::Inherit)
    );
    let g = l.games.get_mut("steam:1").unwrap();
    g.slots.insert(0, SlotRef::Game("own".into()));
    g.slots.insert(1, SlotRef::Global("story".into()));
    g.slots.insert(2, SlotRef::Default);
    assert_eq!(
        lab(&l, Some("steam:1"), 0),
        ("Mine".into(), SlotSource::Game)
    );
    assert_eq!(
        lab(&l, Some("steam:1"), 1),
        ("Story".into(), SlotSource::Global)
    );
    assert_eq!(lab(&l, Some("steam:1"), 2), d);
    // the global table does not see the game's pins
    assert_eq!(lab(&l, None, 1), d);
    // a dangling pin shows what the slot inherits; a dangling global entry shows Default
    l.games
        .get_mut("steam:1")
        .unwrap()
        .slots
        .insert(0, SlotRef::Game("gone".into()));
    assert_eq!(
        lab(&l, Some("steam:1"), 0),
        ("Racing".into(), SlotSource::Inherit)
    );
    l.global.slots.insert(0, SlotRef::Global("gone".into()));
    assert_eq!(lab(&l, None, 0), d);
}

#[test]
fn profile_new_copies_names_and_ids() {
    let mut l = with_profiles();
    let g = gscope("steam:2");
    // from the Default profile, into a game that has no entry yet
    let id = l
        .profile_new(&g, "  A very long profile name that goes on  ", None)
        .unwrap();
    assert!(valid_id(&id) && id.starts_with('p'), "{id}");
    let p = &l.games["steam:2"].profiles[&id];
    assert_eq!(p.name.chars().count(), 24);
    assert_eq!(tag(Some(&p.layout)), Some("KeyD".into()));
    assert_eq!(l.games["steam:2"].name, "STEAM:2");
    // from a global profile and from a game profile; an empty name becomes "Profile"
    let a = l
        .profile_new(&Scope::Global, " ", Some(Template::Global("racing".into())))
        .unwrap();
    assert_eq!(l.global.profiles[&a].name, "Profile");
    assert_eq!(
        tag(Some(&l.global.profiles[&a].layout)),
        Some("KeyR".into())
    );
    let b = l
        .profile_new(
            &Scope::Global,
            "Copy",
            Some(Template::Game {
                key: "steam:1".into(),
                id: "own".into(),
            }),
        )
        .unwrap();
    assert_eq!(
        tag(Some(&l.global.profiles[&b].layout)),
        Some("KeyO".into())
    );
    // a copy is not a link
    l.profile_layout_mut(&Scope::Global, &b)
        .unwrap()
        .buttons
        .clear();
    assert_eq!(
        tag(Some(&l.games["steam:1"].profiles["own"].layout)),
        Some("KeyO".into())
    );
    // the stock Default gives an empty layout
    l.global.default = None;
    let c = l
        .profile_new(&Scope::Global, "Empty", Some(Template::Default))
        .unwrap();
    assert_eq!(l.global.profiles[&c].layout, PlayerLayout::default());
    // a missing template is an error and creates nothing
    let n = l.global.profiles.len();
    assert!(
        l.profile_new(&Scope::Global, "x", Some(Template::Global("gone".into())))
            .is_err()
    );
    assert!(
        l.profile_new(
            &g,
            "x",
            Some(Template::Game {
                key: "nope".into(),
                id: "p".into()
            })
        )
        .is_err()
    );
    assert_eq!(l.global.profiles.len(), n);
}

#[test]
fn profile_ids_are_bumped_until_free() {
    let mut l = Layouts::default();
    let a = l
        .profile_new_at(&Scope::Global, "a", None, 1_700_000_000_000)
        .unwrap();
    let b = l
        .profile_new_at(&Scope::Global, "b", None, 1_700_000_000_000)
        .unwrap();
    let c = l
        .profile_new_at(&Scope::Global, "c", None, 1_700_000_000_000)
        .unwrap();
    assert_eq!(
        (a.as_str(), b.as_str(), c.as_str()),
        ("p1700000000000", "p1700000000001", "p1700000000002")
    );
    assert!(valid_id(&a));
    // the same millisecond in a game scope is free there
    let d = l
        .profile_new_at(&gscope("g"), "d", None, 1_700_000_000_000)
        .unwrap();
    assert_eq!(d, a);
}

#[test]
fn profile_rename_and_edit_in_place() {
    let mut l = with_profiles();
    l.profile_rename(&Scope::Global, "racing", "  Rally  ")
        .unwrap();
    assert_eq!(l.global.profiles["racing"].name, "Rally");
    l.profile_rename(&gscope("steam:1"), "own", "").unwrap();
    assert_eq!(l.games["steam:1"].profiles["own"].name, "Profile");
    assert!(l.profile_rename(&Scope::Global, "gone", "x").is_err());
    assert!(l.profile_rename(&gscope("steam:9"), "own", "x").is_err());
    l.profile_layout_mut(&Scope::Global, "story").unwrap().left = StickMode::Wasd(0.5);
    assert_eq!(l.global.profiles["story"].layout.left, StickMode::Wasd(0.5));
    assert!(l.profile_layout_mut(&Scope::Global, "gone").is_none());
    l.global.default = None;
    l.default_layout_mut().right = StickMode::Mouse { speed_pps: 5 };
    assert_eq!(
        l.global.default.as_ref().unwrap().right,
        StickMode::Mouse { speed_pps: 5 }
    );
    assert_eq!(l.default_reset(), Ok(true));
    assert!(l.global.default.is_none());
    assert_eq!(l.default_reset(), Ok(false));
}

#[test]
fn slot_set_rules() {
    let mut l = with_profiles();
    let g = gscope("steam:1");
    // global table
    l.slot_set(&Scope::Global, 0, SlotRef::Global("racing".into()))
        .unwrap();
    assert_eq!(l.global.slots[&0], SlotRef::Global("racing".into()));
    assert!(
        l.slot_set(&Scope::Global, 1, SlotRef::Game("own".into()))
            .is_err()
    );
    assert!(
        l.slot_set(&Scope::Global, 1, SlotRef::Global("gone".into()))
            .is_err()
    );
    assert!(!l.global.slots.contains_key(&1));
    l.slot_set(&Scope::Global, 0, SlotRef::Default).unwrap();
    assert!(
        l.global.slots.is_empty(),
        "Default in the global table removes the entry"
    );
    l.slot_set(&Scope::Global, 5, SlotRef::Default).unwrap();
    // game table: every kind, Default is kept
    l.slot_set(&g, 0, SlotRef::Game("own".into())).unwrap();
    l.slot_set(&g, 1, SlotRef::Global("story".into())).unwrap();
    l.slot_set(&g, 2, SlotRef::Default).unwrap();
    assert_eq!(l.games["steam:1"].slots.len(), 3);
    assert!(l.slot_set(&g, 3, SlotRef::Game("gone".into())).is_err());
    assert!(l.slot_set(&g, 3, SlotRef::Global("gone".into())).is_err());
    assert!(
        l.slot_set(&gscope("steam:2"), 0, SlotRef::Game("own".into()))
            .is_err()
    );
    assert!(
        !l.games.contains_key("steam:2"),
        "a refused op creates nothing"
    );
    // a game with no entry gets one
    l.slot_set(&gscope("steam:2"), 0, SlotRef::Global("racing".into()))
        .unwrap();
    assert_eq!(l.games["steam:2"].name, "STEAM:2");
    // clear
    assert_eq!(l.slot_clear("steam:2", 0), Ok(true));
    assert!(
        !l.games.contains_key("steam:2"),
        "an emptied game is dropped"
    );
    assert_eq!(l.slot_clear("steam:2", 0), Ok(false));
    assert_eq!(l.slot_clear("steam:1", 0), Ok(true));
    assert!(
        l.games.contains_key("steam:1"),
        "a game that still has profiles stays"
    );
}

#[test]
fn profile_delete_clears_every_reference() {
    let mut l = with_profiles();
    l.global.slots.insert(0, SlotRef::Global("racing".into()));
    l.global.slots.insert(1, SlotRef::Global("story".into()));
    l.games
        .get_mut("steam:1")
        .unwrap()
        .slots
        .insert(2, SlotRef::Global("racing".into()));
    l.games
        .get_mut("steam:1")
        .unwrap()
        .slots
        .insert(3, SlotRef::Game("own".into()));
    l.games
        .entry("steam:2".into())
        .or_default()
        .slots
        .insert(0, SlotRef::Global("racing".into()));
    let mut gone = l.profile_delete(&Scope::Global, "racing").unwrap();
    gone.sort();
    assert_eq!(
        gone,
        vec![
            (None, 0),
            (Some("steam:1".into()), 2),
            (Some("steam:2".into()), 0)
        ]
    );
    assert!(!l.global.profiles.contains_key("racing"));
    assert_eq!(l.global.slots.len(), 1);
    assert_eq!(l.games["steam:1"].slots.len(), 1);
    assert!(
        !l.games.contains_key("steam:2"),
        "a game left with nothing goes"
    );
    // falling back: slot 0 now inherits nothing, so the Default profile
    assert_eq!(
        tag(l.resolve_slot(Some("steam:1"), 0, "pad")),
        Some("KeyD".into())
    );
    // a game profile
    assert_eq!(
        l.profile_delete(&gscope("steam:1"), "own").unwrap(),
        vec![(Some("steam:1".into()), 3)]
    );
    assert!(
        !l.games.contains_key("steam:1"),
        "nothing left: the game goes"
    );
    assert!(l.profile_delete(&Scope::Global, "racing").is_err());
    assert!(l.profile_delete(&gscope("steam:1"), "own").is_err());
    assert!(l.profile_delete(&gscope("steam:7"), "own").is_err());
}

#[test]
fn version_needed_is_4_only_with_profiles_or_slots() {
    let mut l = Layouts::default();
    assert_eq!(l.version_needed(), 1);
    l.global.default = Some(sample());
    assert_eq!(l.version_needed(), 1);
    l.global.slots.insert(0, SlotRef::Default);
    assert_eq!(l.version_needed(), 4);
    l.global.slots.clear();
    l.games
        .entry("g".into())
        .or_default()
        .slots
        .insert(1, SlotRef::Default);
    assert_eq!(l.version_needed(), 4);
    l.games.clear();
    l.global.profiles.insert("a".into(), Profile::default());
    assert_eq!(l.version_needed(), 4);
    l.global.profiles.clear();
    l.games
        .entry("g".into())
        .or_default()
        .profiles
        .insert("a".into(), Profile::default());
    assert_eq!(l.version_needed(), 4);
    // profile layouts are not scanned (the 4 gate covers them): without profiles the rest decides
    let mut m = Layouts::default();
    m.global.default = Some(rich());
    assert_eq!(m.version_needed(), 2);
    m.global.profiles.insert("a".into(), Profile::default());
    assert_eq!(m.version_needed(), 4);
}

#[test]
fn slot_keys_must_be_canonical_and_dangling_slots_are_tidied() {
    let json = r#"{"version":4,"global":{"profiles":{"a":{"name":"A"}},
        "slots":{"1":"g:a","+2":"g:a","01":"g:a","x":"g:a","3":"g:gone","4":"p:z","5":"default"}}}"#;
    let mut l: Layouts = serde_json::from_str(json).unwrap();
    assert_eq!(
        l.global.slots.keys().copied().collect::<Vec<_>>(),
        [1, 3, 4, 5]
    );
    let notes = l.validate(&[]);
    assert_eq!(l.global.slots.keys().copied().collect::<Vec<_>>(), [1]);
    assert!(
        notes.iter().any(|n| n.contains("global slots")),
        "{notes:?}"
    );
}

#[test]
fn a_v4_file_round_trips_and_a_v1_file_does_not_change() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("layouts.json");
    let mut l = with_profiles();
    l.global.slots.insert(0, SlotRef::Global("racing".into()));
    l.games
        .get_mut("steam:1")
        .unwrap()
        .slots
        .insert(1, SlotRef::Game("own".into()));
    l.save_to(&p).unwrap();
    let text = std::fs::read_to_string(&p).unwrap();
    assert!(text.contains("\"version\": 4"), "{text}");
    let back = Layouts::load_from(&p);
    assert!(!back.read_only && back.notes.is_empty(), "{:?}", back.notes);
    assert_eq!(back.global, l.global);
    assert_eq!(back.games, l.games);
    back.save_to(&p).unwrap();
    assert_eq!(std::fs::read_to_string(&p).unwrap(), text);
    // a version 1 file (a game with players, a pad option) read and saved again is byte-identical
    let mut v1 = Layouts::default();
    v1.global.default = Some(sample());
    v1.global.pads.insert("k".into(), marked("P"));
    v1.games
        .entry("steam:1".into())
        .or_default()
        .players
        .insert("slot0".into(), marked("G"));
    v1.save_to(&p).unwrap();
    let text = std::fs::read_to_string(&p).unwrap();
    assert!(text.contains("\"version\": 1"), "{text}");
    for k in ["profiles", "slots"] {
        assert!(!text.contains(k), "{k} leaked into a v1 file");
    }
    Layouts::load_from(&p).save_to(&p).unwrap();
    assert_eq!(std::fs::read_to_string(&p).unwrap(), text);
    // and ... a file of the old empty shape
    std::fs::write(
        &p,
        r#"{"version":1,"global":{"default":null,"pads":{}},"games":{}}"#,
    )
    .unwrap();
    assert_eq!(Layouts::load_from(&p).version_needed(), 1);
}

#[test]
fn a_garbled_slot_table_never_moves_the_file_aside() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("layouts.json");
    std::fs::write(
        &p,
        r#"{"version":4,"global":{"slots":{"a":"g:x","0":42,"1":"zzz","2":"p:x"},"profiles":{"Bad Id":{"name":"x"},"ok":{"name":"Ok"}}},"games":{"g":{"slots":"nope","profiles":{"p1":{}}}}}"#,
    )
    .unwrap();
    let l = Layouts::save_locked_at(&p, |l| l.clone()).unwrap();
    assert!(!dir.path().join("layouts.json.corrupt").exists());
    // the Default entries and the game reference in the global table are tidied away, the bad id dropped
    assert!(l.global.slots.is_empty(), "{:?}", l.global.slots);
    assert_eq!(l.global.profiles.keys().collect::<Vec<_>>(), ["ok"]);
    assert!(l.games["g"].slots.is_empty());
    assert!(l.games["g"].profiles.contains_key("p1"));
    assert!(
        l.notes.iter().any(|n| n.contains("unusable id")),
        "{:?}",
        l.notes
    );
}

#[test]
fn prune_empty_and_use_global_keep_games_with_profiles_or_slots() {
    let mut l = Layouts::default();
    l.games.entry("a".into()).or_default();
    let b = l.games.entry("b".into()).or_default();
    b.profiles.insert("p".into(), Profile::default());
    let c = l.games.entry("c".into()).or_default();
    c.slots.insert(0, SlotRef::Default);
    let d = l.games.entry("d".into()).or_default();
    d.players.insert("slot0".into(), marked("X"));
    l.prune_empty();
    assert_eq!(l.games.keys().collect::<Vec<_>>(), ["b", "c", "d"]);
    // use_global drops the player entry; the game stays when it has a profile or a slot, goes when not
    assert!(l.use_global("d", "slot0"));
    assert!(!l.games.contains_key("d"));
    l.games
        .get_mut("c")
        .unwrap()
        .players
        .insert("slot0".into(), marked("X"));
    assert!(l.use_global("c", "slot0"));
    assert!(l.games.contains_key("c"));
    // validate walks profiles and keeps clean ones untouched
    let mut v = with_profiles();
    assert!(v.validate(&[]).is_empty());
}

#[test]
fn a_game_with_xbox_controllers_only_is_kept_until_that_is_off() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("layouts.json");
    let mut l = Layouts::default();
    l.set_playstation_as_xbox("a", "", false);
    assert_eq!(l, Layouts::default());

    l.set_playstation_as_xbox("a", "Hades", true);
    l.games
        .get_mut("a")
        .unwrap()
        .players
        .insert("slot0".into(), marked("X"));
    assert!(l.is_playstation_as_xbox("a") && !l.is_playstation_as_xbox("b"));
    // Every other change of the game leaves it alone.
    assert!(l.use_global("a", "slot0"));
    l.slot_clear("a", 0).unwrap();
    l.prune_empty();
    assert_eq!(l.games["a"].name, "Hades");
    // It is nothing that an older version could not read.
    assert_eq!(l.version_needed(), 1);

    l.save_to(&path).unwrap();
    assert_eq!(Layouts::load_from(&path), l);
    l.set_playstation_as_xbox("a", "Hades", false);
    assert!(l.games.is_empty());
}

#[test]
fn the_file_only_says_so_for_games_that_want_it() {
    let mut l = Layouts::default();
    l.set_game_player("a", "Hades", "slot0", marked("X"));
    let is_in_file = |l: &Layouts| {
        serde_json::to_string(l)
            .unwrap()
            .contains("playstation_as_xbox")
    };
    assert!(!is_in_file(&l));
    l.set_playstation_as_xbox("a", "Hades", true);
    assert!(is_in_file(&l));
    // Its layout stays when it is off again.
    l.set_playstation_as_xbox("a", "", false);
    assert!(!is_in_file(&l));
    assert_eq!(l.games["a"].name, "Hades");
    assert_eq!(l.games["a"].players.len(), 1);
}

#[test]
fn stick_corrections_are_kept_clamped_and_dropped_when_they_do_nothing() {
    let off = StickCal {
        center_x: 0.12,
        right: 0.8,
        ..StickCal::default()
    };
    let one = |c: StickCal| PadOpts {
        sticks: Some(StickCals {
            left: Some(c),
            right: Some(StickCal::default()),
        }),
        ..PadOpts::default()
    };
    let mut g = Global::default();
    // a stick that needs nothing is not stored, nor is a pad of such sticks
    g.set_opts("k", one(StickCal::default()));
    assert!(g.pad_opts.is_empty());
    g.set_opts("k", one(off));
    let kept = StickCals {
        left: Some(off),
        right: None,
    };
    assert_eq!(g.opts_for("k").unwrap().sticks, Some(kept));
    // values from a hand-edited file
    let wild = StickCal {
        center_x: 9.0,
        center_y: f32::NAN,
        left: 0.0,
        right: f32::INFINITY,
        up: 9.0,
        down: 0.7,
    };
    assert_eq!(
        wild.clamped(),
        StickCal {
            center_x: StickCal::CENTER_MAX,
            center_y: 0.0,
            left: StickCal::REACH_MIN,
            right: 1.0,
            up: StickCal::REACH_MAX,
            down: 0.7,
        }
    );
    // the corrections from before mean something only while a calibration measures
    let mut o = one(off);
    o.calibrating_sticks = Some(kept);
    g.set_opts("k", o.clone());
    assert_eq!(g.opts_for("k").unwrap().calibrating_sticks, None);
    o.calibrating = Some(Deadzone::default());
    g.set_opts("k", o);
    assert_eq!(g.opts_for("k").unwrap().calibrating_sticks, Some(kept));
}

#[test]
fn a_file_from_before_the_corrections_reads_and_writes_the_same() {
    let old = r#"{"nintendo":true,"deadzone":{"left_inner":0.1,"left_outer":0.9,"right_inner":0.0,"right_outer":1.0,"lt_min":0.0,"rt_min":0.0}}"#;
    let o: PadOpts = serde_json::from_str(old).unwrap();
    assert_eq!((o.sticks, o.calibrating_sticks), (None, None));
    let v: serde_json::Value = serde_json::to_value(&o).unwrap();
    assert_eq!(v.as_object().unwrap().len(), 2, "{v}");
}
