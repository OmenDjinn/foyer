use super::*;

#[test]
fn targets_ready_needs_every_wanted_type() {
    let raw = |types: &[&str]| RawPad {
        path: "/c0".into(),
        name: String::new(),
        sources: vec![],
        targets: types
            .iter()
            .enumerate()
            .map(|(i, t)| (format!("/t{i}"), (*t).to_owned()))
            .collect(),
        set_up_types: None,
        rumble: false,
        dev_nodes: vec![],
        has_dev_nodes: false,
        sourceless: false,
        controller: None,
    };
    let want: Vec<String> = ["ds5", "mouse", "keyboard"]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    // only the gamepad target exists yet: not ready (the layout would lose its mouse and keyboard entries)
    assert!(!targets_ready(&[raw(&["ds5"])], "/c0", &want));
    assert!(!targets_ready(
        &[raw(&["ds5", "", "keyboard"])],
        "/c0",
        &want
    ));
    assert!(targets_ready(
        &[raw(&["keyboard", "ds5", "mouse"])],
        "/c0",
        &want
    ));
    assert!(targets_ready(&[raw(&[])], "/c0", &[]));
    assert!(!targets_ready(&[raw(&["ds5"])], "/other", &want));
    // the game only knows another type of gamepad
    let xbox = raw(&["mouse", "keyboard", "xb360"]);
    assert!(targets_ready(&[xbox], "/c0", &want));
    assert!(!targets_ready(&[raw(&["mouse", "keyboard"])], "/c0", &want));
}

fn pad(n: u32, on: bool) -> Pad {
    Pad {
        path: format!("/c{n}"),
        name: format!("P{n}"),
        key: format!("k{n}"),
        on,
        wireless: n == 3,
        rumble: true,
        ..Pad::default()
    }
}

fn st(pads: Vec<Pad>) -> State {
    State {
        managing: true,
        pads,
    }
}

/// The paths of the on pads of `s`, in player order.
fn on_paths(s: &State) -> Vec<String> {
    s.pads
        .iter()
        .filter(|p| p.on)
        .map(|p| p.path.clone())
        .collect()
}

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

#[test]
fn merge_known_first_unknown_after() {
    let pads = vec![
        ("/a".into(), "ka".into()),
        ("/b".into(), "kb".into()),
        ("/c".into(), "kc".into()),
    ];
    assert_eq!(
        merge_order(&s(&["kc", "kx", "ka"]), &pads),
        s(&["/c", "/a", "/b"])
    );
    assert_eq!(merge_order(&[], &pads), s(&["/a", "/b", "/c"]));
}

#[test]
fn merge_same_key_twice() {
    let pads = vec![("/a".into(), "k".into()), ("/b".into(), "k".into())];
    assert_eq!(merge_order(&s(&["k"]), &pads), s(&["/a", "/b"]));
}

#[test]
fn mac_shape() {
    assert!(looks_like_mac("AA:bb:00:11:22:33"));
    assert!(!looks_like_mac(""));
    assert!(!looks_like_mac("AA:bb:00:11:22"));
    assert!(!looks_like_mac("AA:bb:00:11:22:3g"));
}

fn src(keys: Vec<u16>, bus: &str, unique: &str) -> RawSource {
    RawSource {
        device: "/dev/input/event0".into(),
        name: " Pad X ".into(),
        vendor: "1209".into(),
        product: "0001".into(),
        bus: bus.into(),
        phys: "phys0".into(),
        unique: unique.into(),
        keys,
    }
}

fn raw(path: &str, sources: Vec<RawSource>, targets: usize) -> RawPad {
    RawPad {
        path: path.into(),
        name: "Generic Gamepad".into(),
        sources,
        targets: (0..targets)
            .map(|i| (format!("/t{i}"), "xb360".into()))
            .collect(),
        set_up_types: None,
        rumble: false,
        dev_nodes: vec![],
        has_dev_nodes: false,
        sourceless: false,
        controller: None,
    }
}

#[test]
fn pad_fields() {
    let r = raw("/c0", vec![src(vec![304], "5", "AA:BB:CC:DD:EE:FF")], 1);
    let p = r.pad().unwrap();
    assert_eq!(p.name, "Pad X");
    assert_eq!(p.key, "1209:0001@AA:BB:CC:DD:EE:FF");
    assert!(p.on && p.wireless);
    let r = raw("/c1", vec![src(vec![304], "3", "")], 0);
    let p = r.pad().unwrap();
    assert_eq!(p.key, "1209:0001@phys0");
    assert!(!p.on && !p.wireless);
    // BT bus without a MAC: not wireless for our purposes.
    assert!(
        !raw("/c2", vec![src(vec![304], "5", "")], 1)
            .pad()
            .unwrap()
            .wireless
    );
}

#[test]
fn keyboard_is_not_a_controller() {
    assert!(
        raw("/c0", vec![src(vec![30, 31], "3", "")], 1)
            .pad()
            .is_none()
    );
}

#[test]
fn assemble_orders_on_pads_then_off() {
    let rs = vec![
        raw("/c0", vec![src(vec![304], "3", "")], 1),
        raw("/c1", vec![src(vec![304], "3", "")], 0),
        raw("/c2", vec![src(vec![304], "3", "")], 1),
        raw("/c3", vec![src(vec![30], "3", "")], 1),
    ];
    let s = assemble(&rs, &s(&["/c2", "/c0"]), true, true);
    let paths: Vec<&str> = s.pads.iter().map(|p| p.path.as_str()).collect();
    assert_eq!(paths, ["/c2", "/c0", "/c1"]);
    assert!(s.managing);
}

/// The player at `path` whose controller `was` there, with its virtual gamepad.
fn dropped_out(path: &str, was: RawSource) -> RawPad {
    RawPad {
        sourceless: true,
        dev_nodes: vec!["/dev/input/event7".into()],
        controller: Some(RawSource {
            device: String::new(),
            ..was
        }),
        ..raw(path, vec![], 1)
    }
}

#[test]
fn a_player_whose_controller_dropped_out_keeps_its_place() {
    let sony = || RawSource {
        vendor: "054c".into(),
        product: "0ce6".into(),
        ..src(vec![304], "0005", "AA:BB:CC:DD:EE:FF")
    };
    let other = raw("/c1", vec![src(vec![304], "3", "")], 1);
    let order = s(&["/c0", "/c1"]);
    let before = [raw("/c0", vec![sony()], 1), other.clone()];
    let before = assemble(&before, &order, true, true);
    let raw = [dropped_out("/c0", sony()), other];
    let after = assemble(&raw, &order, true, true);

    assert_eq!(on_paths(&after), order);
    assert_eq!(after.pads[1], before.pads[1]);
    let pad = Pad {
        empty: true,
        wireless: false,
        dev_nodes: vec!["/dev/input/event7".into()],
        ..before.pads[0].clone()
    };
    assert_eq!(after.pads[0], pad);

    // an InputPlumber that keeps no players: the virtual gamepad is only not cleaned up yet
    let stock = assemble(&raw, &order, true, false);
    assert_eq!(on_paths(&stock), s(&["/c1"]));
}

#[test]
fn only_a_player_with_a_known_controller_and_a_gamepad_waits() {
    let mut nobody = dropped_out("/c0", src(vec![304], "3", ""));
    nobody.controller = None;
    let mut mouse = dropped_out("/c1", src(vec![304], "3", ""));
    mouse.targets = vec![("/t0".into(), "mouse".into())];
    let state = assemble(&[nobody, mouse], &s(&["/c0", "/c1"]), true, true);
    assert_eq!(state.pads, []);
}

/// Two controllers that nothing tells apart: the one that is there has the settings.
#[test]
fn the_twin_that_is_there_has_the_plain_key() {
    let there = raw("/c1", vec![src(vec![304], "3", "")], 1);
    let gone = dropped_out("/c0", src(vec![304], "3", ""));
    let state = assemble(&[gone, there], &s(&["/c0", "/c1"]), true, true);
    let keys: Vec<&str> = state.pads.iter().map(|p| p.key.as_str()).collect();
    assert_eq!(keys, ["1209:0001@phys0#2", "1209:0001@phys0"]);
}

#[test]
fn the_g7_pro_has_one_key_and_one_name_in_and_out_of_its_dock() {
    let key = |product| pad_key("3537", product, "", "usb-1/input0");
    assert_eq!(key("1004"), "3537:100a@usb-1/input0");
    assert_eq!(key("1004"), key("100A"));
    // another vendor's device of that number
    assert_eq!(pad_key("1209", "1004", "", "p"), "1209:1004@p");

    let name = |vendor: &str, product: &str, kernel_name: &str| {
        let mut source = src(vec![304], "3", "");
        source.vendor = vendor.into();
        source.product = product.into();
        source.name = kernel_name.into();
        raw("/c0", vec![source], 1).pad().unwrap().name
    };
    assert_eq!(name("3537", "1004", "GameSir T4 Kaleid"), "GameSir G7 Pro");
    assert_eq!(name("3537", "100a", "Generic X-Box pad"), "GameSir G7 Pro");
    assert_eq!(name("1209", "1004", "Another pad"), "Another pad");
}

#[test]
fn saved_roundtrip() {
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("lutris-console/controllers.json");
    let v = Saved {
        order: s(&["a", "b"]),
        off: vec![("c".into(), s(&["xb360", "ds5"]))],
        managing: Some(false),
        ..Saved::default()
    };
    v.save_to(&f).unwrap();
    assert_eq!(Saved::load_from(&f), v);
    let names: Vec<_> = std::fs::read_dir(f.parent().unwrap())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["controllers.json"], "no temp file left");
    let none = Saved {
        managing: None,
        ..v
    };
    none.save_to(&f).unwrap();
    assert_eq!(Saved::load_from(&f).managing, None);
}

#[test]
fn saved_missing_or_broken_is_empty() {
    let d = tempfile::tempdir().unwrap();
    assert_eq!(
        Saved::load_from(&d.path().join("no.json")),
        Saved::default()
    );
    let f = d.path().join("bad.json");
    std::fs::write(&f, "{nope").unwrap();
    assert_eq!(Saved::load_from(&f), Saved::default());
    // An unlocked read leaves the file where it is.
    assert!(f.exists());
    // The locked update moves it aside (never over an earlier copy), then writes a fresh file.
    Saved::update_at(&f, |s| s.off_on_exit = true).unwrap();
    assert_eq!(
        std::fs::read_to_string(d.path().join("bad.json.broken")).unwrap(),
        "{nope"
    );
    std::fs::write(&f, "{again").unwrap();
    Saved::update_at(&f, |_| {}).unwrap();
    assert_eq!(
        std::fs::read_to_string(d.path().join("bad.json.broken.1")).unwrap(),
        "{again"
    );
    assert_eq!(
        std::fs::read_to_string(d.path().join("bad.json.broken")).unwrap(),
        "{nope"
    );
}

#[test]
fn update_at_never_replaces_a_file_it_could_not_read() {
    let d = tempfile::tempdir().unwrap();
    // not UTF-8: counts as broken, so it is moved aside, never silently lost
    let f = d.path().join("c.json");
    std::fs::write(&f, [0x7b, 0xff, 0xfe]).unwrap();
    assert_eq!(Saved::load_from(&f), Saved::default());
    assert!(f.exists(), "an unlocked read leaves it");
    Saved::update_at(&f, |s| s.off_on_exit = true).unwrap();
    assert_eq!(
        std::fs::read(d.path().join("c.json.broken")).unwrap(),
        [0x7b, 0xff, 0xfe]
    );
    // a folder where the file should be: unreadable, update_at fails and writes nothing
    let g = d.path().join("g.json");
    std::fs::create_dir(&g).unwrap();
    assert!(Saved::try_load_from(&g).is_err());
    assert!(Saved::update_at(&g, |s| s.off_on_exit = true).is_err());
    assert!(g.is_dir());
}

#[test]
fn stale_snapshots_of_two_pads_both_survive() {
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("c.json");
    // another pad's stored entry is not touched by either write
    Saved::update_at(&f, |s| s.remember_off("kz", s_vec(&["mouse"]))).unwrap();
    Saved::update_at(&f, |s| {
        remember_pad_off(s, "ka", false, s_vec(&["xb360", "mouse"]))
    })
    .unwrap();
    Saved::update_at(&f, |s| remember_pad_off(s, "kb", false, vec![])).unwrap();
    let now = Saved::load_from(&f);
    assert_eq!(now.types_of("ka"), Some(&s_vec(&["xb360", "mouse"])));
    assert_eq!(now.types_of("kb"), Some(&default_targets()));
    assert_eq!(now.types_of("kz"), Some(&s_vec(&["mouse"])));
    // turning one on forgets only that pad
    Saved::update_at(&f, |s| remember_pad_off(s, "ka", true, vec![])).unwrap();
    let now = Saved::load_from(&f);
    assert!(now.types_of("ka").is_none() && now.types_of("kb").is_some());
    // an off pad with no targets read keeps what was stored
    Saved::update_at(&f, |s| remember_pad_off(s, "kb", false, vec![])).unwrap();
    assert_eq!(
        Saved::load_from(&f).types_of("kb"),
        Some(&default_targets())
    );
}

fn s_vec(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| (*x).to_owned()).collect()
}

#[test]
fn applying_prefs_does_not_save_the_ps_choice() {
    let f = Fake::new(State {
        managing: true,
        pads: vec![sony_pad(0)],
    });
    f.set_target_types("/s0", &["xb360"]);
    let sv = Saved {
        ps_global: Some("ds5".into()),
        ..Saved::default()
    };
    apply_prefs(&f, &sv).unwrap();
    assert_eq!(f.target_types("/s0").unwrap(), s(&["ds5"]));
    assert_eq!(f.ps_saves(), 0, "a stale snapshot must not be written back");
    f.set_ps_support("ds5-edge").unwrap();
    assert_eq!(f.ps_saves(), 1);
}

#[test]
fn setting_ps_with_inputplumber_down_saves_and_returns_ok() {
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("c.json");
    let f = Fake::new(State {
        managing: true,
        pads: vec![sony_pad(0)],
    });
    f.set_down(true);
    set_ps_at(&f, &file, PS_OFF).unwrap();
    assert_eq!(Saved::load_from(&file).ps_global.as_deref(), Some(PS_OFF));
    set_ps_at(&f, &file, "ds5").unwrap();
    assert_eq!(Saved::load_from(&file).ps_global.as_deref(), Some("ds5"));
    // a mode InputPlumber cannot make is still refused, and not saved
    f.set_down(false);
    f.set_supported_ids(&["xb360"]);
    assert!(set_ps_at(&f, &file, "ds5-edge").is_err());
    assert_eq!(Saved::load_from(&file).ps_global.as_deref(), Some("ds5"));
    // up and supported: saved and applied
    f.set_supported_ids(&["xb360", "ds5"]);
    f.set_target_types("/s0", &["xb360"]);
    set_ps_at(&f, &file, "ds5").unwrap();
    assert_eq!(f.target_types("/s0").unwrap(), s(&["ds5"]));
}

#[test]
fn setting_ps_that_cannot_be_saved_is_an_error_and_not_applied() {
    let d = tempfile::tempdir().unwrap();
    // a folder where the file should be: unreadable, so nothing is saved
    let file = d.path().join("c.json");
    std::fs::create_dir(&file).unwrap();
    let f = Fake::new(State {
        managing: true,
        pads: vec![sony_pad(0)],
    });
    f.set_target_types("/s0", &["xb360"]);
    let e = set_ps_at(&f, &file, "ds5").unwrap_err();
    assert!(e.starts_with("Not saved"), "{e}");
    assert_eq!(f.target_types("/s0").unwrap(), s(&["xb360"]));
}

#[test]
fn save_temp_names_are_unique() {
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("c.json");
    let v = Saved::default();
    // Many saves in a row never collide and never leave temp files.
    for _ in 0..20 {
        v.save_to(&f).unwrap();
    }
    assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 1);
}

#[test]
fn apply_never_turns_the_last_pad_off() {
    let f = Fake::new(st(vec![pad(0, true)]));
    let saved = Saved {
        off: vec![("k0".into(), s(&["xb360"]))],
        ..Saved::default()
    };
    assert!(apply_saved(&f, &saved).unwrap().is_empty());
    assert!(f.state().unwrap().pads[0].on);
    // Two pads, both saved off: the first goes, the last stays.
    let f = Fake::new(st(vec![pad(0, true), pad(1, true)]));
    let saved = Saved {
        off: vec![("k0".into(), vec![]), ("k1".into(), vec![])],
        ..Saved::default()
    };
    assert_eq!(apply_saved(&f, &saved).unwrap(), ["P0 off"]);
    assert_eq!(on_paths(&f.state().unwrap()), s(&["/c1"]));
}

#[test]
fn a_controller_that_is_gone_is_not_the_one_that_stays_on() {
    let gone = Pad {
        empty: true,
        ..pad(0, true)
    };
    let saved = Saved {
        order: s(&["k1", "k0"]),
        off: vec![("k0".into(), vec![]), ("k1".into(), vec![])],
        ..Saved::default()
    };
    let f = Fake::new(st(vec![gone, pad(1, true)]));
    assert_eq!(apply_saved(&f, &saved).unwrap(), ["order"]);
    // the other one is the last that is on
    assert_eq!(on_paths(&f.state().unwrap()), s(&["/c1", "/c0"]));
}

#[test]
fn settle_returns_on_a_still_set() {
    let f = Fake::new(st(vec![pad(0, true), pad(1, false)]));
    let got = settle(&f, Duration::ZERO, Duration::from_secs(1)).unwrap();
    assert_eq!(got, f.state().unwrap());
}

#[test]
fn the_order_keeps_composites_that_are_not_pads() {
    let v = |x: &[&str]| x.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(
        merged_order(&v(&["/c1", "/c0"]), &v(&["/c0", "/c1", "/c2"])),
        v(&["/c1", "/c0", "/c2"])
    );
    assert_eq!(merged_order(&v(&["/c1"]), &v(&[])), v(&["/c1"]));
}

/// An order is saved by the pads of the last look, a pad nobody has seen yet is left out (and then looked for).
#[test]
fn an_order_is_saved_by_the_pads_seen_last() {
    let v = |x: &[&str]| x.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let known = [("/c0", "sense"), ("/c1", "xbox")].map(|(p, k)| (p.to_owned(), k.to_owned()));
    assert_eq!(keys_of(&v(&["/c1", "/c0"]), &known), v(&["xbox", "sense"]));
    assert_eq!(
        keys_of(&v(&["/c2", "/c0", "/c1"]), &known),
        v(&["sense", "xbox"])
    );
    assert_eq!(keys_of(&v(&["/c1"]), &[]), v(&[]));
}

#[test]
fn turning_a_pad_on_without_a_memory_gives_mouse_and_keyboard_too() {
    // Old fallback was ["xb360"] only, which dropped the mouse and keyboard targets that key and
    // mouse layouts need.
    let none = Saved::default();
    assert_eq!(
        types_to_restore(&none, "k0"),
        s(&["xb360", "mouse", "keyboard"])
    );
    // An empty memory counts as none.
    let empty = Saved {
        off: vec![("k0".into(), vec![])],
        ..Saved::default()
    };
    assert_eq!(
        types_to_restore(&empty, "k0"),
        s(&["xb360", "mouse", "keyboard"])
    );
    // A remembered list is given back as it was.
    let mem = Saved {
        off: vec![("k0".into(), s(&["ds5"]))],
        ..Saved::default()
    };
    assert_eq!(types_to_restore(&mem, "k0"), s(&["ds5"]));
    assert_eq!(
        types_to_restore(&mem, "k1"),
        s(&["xb360", "mouse", "keyboard"])
    );
}

#[test]
fn fake_profiles_and_targets() {
    let f = Fake::new(st(vec![pad(0, true), pad(1, false)]));
    assert_eq!(f.profile_name("/c0").unwrap(), "Default");
    f.load_profile("/c0", r#"{"name":"lco-1"}"#).unwrap();
    assert_eq!(f.profile_name("/c0").unwrap(), "lco-1");
    f.clear_profiles();
    assert_eq!(f.profile_name("/c0").unwrap(), "Default");
    f.fail_next_load();
    assert!(f.load_profile("/c0", r#"{"name":"lco-2"}"#).is_err());
    assert_eq!(f.profile_name("/c0").unwrap(), "Default");
    f.load_profile("/c0", r#"{"name":"lco-2"}"#).unwrap();
    assert_eq!(
        f.calls(),
        ["load /c0 lco-1", "load /c0 lco-2", "load /c0 lco-2"]
    );
    assert!(f.load_profile("/zz", "{}").is_err());
    assert_eq!(
        f.target_types("/c0").unwrap(),
        s(&["xb360", "mouse", "keyboard"])
    );
    assert!(f.target_types("/c1").unwrap().is_empty());
}

#[test]
fn keep_pace_honours_max_streak_and_retries() {
    let mut p = Pace::default();
    // a pass that changed something: run again, twice, then drop our own signals
    assert_eq!(
        p.after(true, false),
        Next {
            run_again: true,
            drop_signals: false
        }
    );
    assert_eq!(
        p.after(true, false),
        Next {
            run_again: true,
            drop_signals: false
        }
    );
    assert_eq!(
        p.after(true, false),
        Next {
            run_again: false,
            drop_signals: true
        }
    );
    // a fresh outside signal starts over
    p.fresh();
    assert_eq!(
        p.after(false, false),
        Next {
            run_again: false,
            drop_signals: false
        }
    );
    // retries: up to MAX_RETRIES passes, then wait for a signal
    for _ in 0..MAX_RETRIES {
        assert!(p.after(false, true).run_again);
    }
    assert!(!p.after(false, true).run_again);
    p.fresh();
    assert!(p.after(false, true).run_again);
    // a pass with nothing left to do resets the retries
    assert!(!p.after(false, false).run_again);
    for _ in 0..MAX_RETRIES {
        assert!(p.after(false, true).run_again);
    }
}

#[test]
fn settle_does_not_take_two_empty_reads_early() {
    // a plumber that has no pads for its first reads, then one
    struct Late(std::sync::atomic::AtomicUsize);
    impl Plumber for Late {
        fn state(&self) -> Result<State, String> {
            let n = self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok(if n < 4 {
                st(vec![])
            } else {
                st(vec![pad(0, true)])
            })
        }
        fn set_order(&self, _: &[String]) -> Result<(), String> {
            Ok(())
        }
        fn set_on(&self, _: &str, _: bool) -> Result<(), String> {
            Ok(())
        }
        fn set_managing(&self, _: bool) -> Result<(), String> {
            Ok(())
        }
        fn identify(&self, _: &str) -> Result<(), String> {
            Ok(())
        }
        fn power_off(&self, _: &str) -> Result<OffHow, String> {
            Ok(OffHow::LinkOnly)
        }
        fn load_profile(&self, _: &str, _: &str) -> Result<(), String> {
            Ok(())
        }
        fn profile_name(&self, _: &str) -> Result<String, String> {
            Ok(STOCK_PROFILE.to_owned())
        }
        fn target_types(&self, _: &str) -> Result<Vec<String>, String> {
            Ok(Vec::new())
        }
    }
    let p = Late(0.into());
    let got = settle(&p, Duration::from_millis(5), Duration::from_secs(2)).unwrap();
    assert_eq!(got.pads.len(), 1);
}

#[test]
fn duplicate_keys_are_told_apart_by_device_path() {
    let mk = |path: &str, dev: &str| {
        let mut sc = src(vec![304], "3", "");
        sc.device = dev.into();
        sc.phys = "py-evdev-uinput".into();
        raw(path, vec![sc], 1)
    };
    // event9 < event10 < event30: /c1 is "first".
    let rs = vec![
        mk("/c0", "/dev/input/event10"),
        mk("/c1", "/dev/input/event9"),
        mk("/c2", "/dev/input/event30"),
    ];
    let a = assemble(&rs, &[], true, true);
    let key = |path: &str| a.pads.iter().find(|p| p.path == path).unwrap().key.clone();
    assert_eq!(key("/c1"), "1209:0001@py-evdev-uinput");
    assert_eq!(key("/c0"), "1209:0001@py-evdev-uinput#2");
    assert_eq!(key("/c2"), "1209:0001@py-evdev-uinput#3");
    // Same input, other listing order: same keys.
    let rs2 = vec![rs[2].clone(), rs[0].clone(), rs[1].clone()];
    let b = assemble(&rs2, &[], true, true);
    let mut x: Vec<_> = a
        .pads
        .iter()
        .map(|p| (p.path.clone(), p.key.clone()))
        .collect();
    let mut y: Vec<_> = b
        .pads
        .iter()
        .map(|p| (p.path.clone(), p.key.clone()))
        .collect();
    x.sort();
    y.sort();
    assert_eq!(x, y);
}

#[test]
fn state_from_raw_object_data() {
    use zbus::zvariant::{Array, Value};
    let ov = |v: Value<'_>| OwnedValue::try_from(v).unwrap();
    let strs = |v: &[&str]| {
        ov(Value::Array(Array::from(
            v.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
        )))
    };
    let mut o: Objects = HashMap::new();
    let mut put = |path: &str, iface: &str, k: &str, v: OwnedValue| {
        o.entry(path.to_owned())
            .or_default()
            .entry(iface.to_owned())
            .or_default()
            .insert(k.to_owned(), v);
    };
    let c = format!("{ROOT}/CompositeDevice0");
    let src_path = format!("{SOURCE_PREFIX}event29");
    let tgt = format!("{ROOT}/devices/target/gamepad0");
    put(
        &c,
        COMPOSITE_IFACE,
        "Name",
        ov(Value::from("Generic Gamepad")),
    );
    put(
        &c,
        COMPOSITE_IFACE,
        "SourceDevicePaths",
        strs(&["/dev/input/event29"]),
    );
    put(&c, COMPOSITE_IFACE, "TargetDevices", strs(&[&tgt]));
    put(&tgt, TARGET_IFACE, "DeviceType", ov(Value::from("xb360")));
    for (k, v) in [
        ("Name", " Pad Z "),
        ("DevicePath", "/dev/input/event29"),
        ("IdVendor", "1209"),
        ("IdProduct", "0001"),
        ("IdBustype", "5"),
        ("PhysPath", "ph"),
        ("UniqueId", "AA:BB:CC:DD:EE:FF"),
    ] {
        put(&src_path, EVENT_IFACE, k, ov(Value::from(v)));
    }
    put(
        &src_path,
        EVENT_IFACE,
        "SupportedKeys",
        ov(Value::Array(Array::from(vec![304u16, 305u16]))),
    );
    // A keyboard composite: not a controller.
    let k = format!("{ROOT}/CompositeDevice1");
    let ksrc = format!("{SOURCE_PREFIX}event5");
    put(
        &k,
        COMPOSITE_IFACE,
        "SourceDevicePaths",
        strs(&["/dev/input/event5"]),
    );
    put(&ksrc, EVENT_IFACE, "Name", ov(Value::from("Keyboard")));
    put(
        &ksrc,
        EVENT_IFACE,
        "SupportedKeys",
        ov(Value::Array(Array::from(vec![30u16]))),
    );
    let raw = read_objects(&o);
    assert_eq!(raw.len(), 2);
    let state = assemble(&raw, std::slice::from_ref(&c), true, true);
    assert_eq!(
        state.pads,
        vec![Pad {
            path: c.clone(),
            name: "Pad Z".into(),
            key: "1209:0001@AA:BB:CC:DD:EE:FF".into(),
            on: true,
            wireless: true,
            rumble: false,
            ..Pad::default()
        }]
    );
    assert_eq!(
        raw.iter().find(|r| r.path == c).unwrap().targets[0].1,
        "xb360"
    );
}

#[test]
fn with_order_keeps_off_keys_at_the_tail() {
    let mut v = Saved {
        order: s(&["a", "off", "b"]),
        ..Saved::default()
    };
    v.with_order(s(&["b", "a"]));
    assert_eq!(v.order, s(&["b", "a", "off"]));
}

#[test]
fn composite_paths() {
    assert!(is_composite_path(
        "/org/shadowblip/InputPlumber/CompositeDevice0"
    ));
    assert!(is_composite_path(
        "/org/shadowblip/InputPlumber/CompositeDevice12"
    ));
    assert!(!is_composite_path(
        "/org/shadowblip/InputPlumber/CompositeDevice"
    ));
    assert!(!is_composite_path(
        "/org/shadowblip/InputPlumber/devices/target/gamepad0"
    ));
}

#[test]
fn apply_puts_order_back() {
    let f = Fake::new(st(vec![pad(0, true), pad(1, true), pad(2, true)]));
    let saved = Saved {
        order: s(&["k2", "k0"]),
        ..Saved::default()
    };
    let did = apply_saved(&f, &saved).unwrap();
    assert_eq!(did, ["order"]);
    assert_eq!(on_paths(&f.state().unwrap()), s(&["/c2", "/c0", "/c1"]));
    // Again: nothing to do.
    assert!(apply_saved(&f, &saved).unwrap().is_empty());
    // nobody asked for it just now: no one in a running game gets another virtual pad because of it
    assert_eq!(f.events(), s(&["restore the order"]));
}

/// Another pass would change nothing either, so it does not count as something that was done.
#[test]
fn an_order_that_waits_for_the_end_of_a_game_is_not_done() {
    let f = Fake::new(st(vec![pad(0, true), pad(1, true)]));
    f.set_in_game(true);
    let saved = Saved {
        order: s(&["k1", "k0"]),
        ..Saved::default()
    };
    assert!(apply_saved(&f, &saved).unwrap().is_empty());
    assert_eq!(f.events(), s(&["restore the order"]));
    assert_eq!(on_paths(&f.state().unwrap()), s(&["/c0", "/c1"]));
}

#[test]
fn apply_turns_off_and_restores_managing() {
    let mut state = st(vec![pad(0, true), pad(1, true)]);
    state.managing = false;
    let f = Fake::new(state);
    let saved = Saved {
        off: vec![("k1".into(), s(&["xb360"]))],
        managing: Some(true),
        ..Saved::default()
    };
    let did = apply_saved(&f, &saved).unwrap();
    assert_eq!(did, ["managing true", "P1 off"]);
    let now = f.state().unwrap();
    assert!(now.managing);
    assert_eq!(
        now.pads.iter().map(|p| p.on).collect::<Vec<_>>(),
        [true, false]
    );
}

#[test]
fn apply_leaves_everything_when_never_touched() {
    let mut state = st(vec![pad(0, true)]);
    state.managing = false;
    let f = Fake::new(state);
    assert!(apply_saved(&f, &Saved::default()).unwrap().is_empty());
    assert!(!f.state().unwrap().managing);
}

#[test]
fn fake_moves_a_pad_back_on_at_the_end() {
    let f = Fake::new(st(vec![pad(0, true), pad(1, true), pad(2, true)]));
    f.set_on("/c0", false).unwrap();
    assert_eq!(f.state().unwrap().pads[2].path, "/c0");
    f.set_on("/c0", true).unwrap();
    assert_eq!(on_paths(&f.state().unwrap()), s(&["/c1", "/c2", "/c0"]));
    f.set_order(&s(&["/c0", "/c1", "/c2"])).unwrap();
    assert_eq!(on_paths(&f.state().unwrap()), s(&["/c0", "/c1", "/c2"]));
}

#[test]
fn fake_power_off_only_wireless() {
    let f = Fake::new(st(vec![pad(0, true), pad(3, true)]));
    assert!(f.power_off("/c0").is_err());
    // a generic key: no off command, the link drop only
    assert_eq!(f.power_off("/c3"), Ok(OffHow::LinkOnly));
    // The pad is gone afterwards.
    assert!(f.state().unwrap().pads.iter().all(|p| p.path != "/c3"));
    assert!(f.power_off("/c3").is_err());
    assert!(f.power_off("/zz").is_err());
    // a kind with an off command says so
    let mut joycon = pad(4, true);
    joycon.key = "057e:2007@70:48:f7:00:0e:0d".into();
    joycon.wireless = true;
    let f = Fake::new(st(vec![pad(0, true), joycon]));
    assert_eq!(f.power_off("/c4"), Ok(OffHow::Command));
}

#[test]
fn select_in_test_mode_is_the_fake() {
    assert!(crate::fakes_required_with(&|k| {
        (k == crate::ENV_TEST_MODE).then(|| "1".to_owned())
    }));
    let p = select_with(true);
    assert_eq!(p.state().unwrap(), Fake::demo());
}

// ---- prefs, rumble, names, PlayStation ------------------------------------------------

fn sony_pad(n: u32) -> Pad {
    Pad {
        path: format!("/s{n}"),
        name: "DualSense Wireless Controller".into(),
        key: format!("054c:0ce6@s{n}"),
        on: true,
        rumble: true,
        ..Pad::default()
    }
}

#[test]
fn saved_roundtrip_new_fields_and_unknown_keys() {
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("c/controllers.json");
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::write(&f, r#"{"order":["a"],"future_thing":{"x":1}}"#).unwrap();
    let mut v = Saved::load_from(&f);
    assert_eq!(v.idle_minutes, None);
    assert!(!v.off_on_exit && !v.joycon_combine && v.chords.is_empty());
    v.idle_minutes = Some(15);
    v.off_on_exit = true;
    v.ps_global = Some("ds5".into());
    v.chords_enabled = Some(false);
    v.chords = vec![("lb+a".into(), "screenshot".into())];
    v.joycon_combine = true;
    v.pad_mut("k").rumble_off = true;
    v.pad_mut("k").name = Some("Mine".into());
    v.pad_mut("empty");
    v.tidy();
    assert!(v.pad("empty").is_none());
    v.save_to(&f).unwrap();
    let back = Saved::load_from(&f);
    assert_eq!(back, v);
    let raw: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
    assert_eq!(raw["future_thing"]["x"], 1, "unknown key kept");
}

#[test]
fn update_at_two_threads_lose_nothing() {
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("c/controllers.json");
    let hs: Vec<_> = (0..2)
        .map(|t| {
            let f = f.clone();
            std::thread::spawn(move || {
                for i in 0..20 {
                    Saved::update_at(&f, |s| {
                        s.pad_mut(&format!("t{t}-{i}")).rumble_off = true;
                    })
                    .unwrap();
                }
            })
        })
        .collect();
    for h in hs {
        h.join().unwrap();
    }
    assert_eq!(Saved::load_from(&f).pads.len(), 40);
}

#[test]
fn fake_rumble_identify_rename_ps() {
    let f = Fake::new(State {
        managing: true,
        pads: vec![sony_pad(0)],
    });
    let path = "/s0";
    assert_eq!(f.rumble_enabled(path), Some(true));
    f.set_rumble(path, false).unwrap();
    assert_eq!(f.rumble_enabled(path), Some(false));
    f.identify(path).unwrap();
    assert_eq!(f.rumble_enabled(path), Some(false), "identify leaves it");
    f.rename("054c:0ce6@s0", " Blue ").unwrap();
    assert_eq!(
        f.state().unwrap().pads[0].custom_name.as_deref(),
        Some("Blue")
    );
    assert!(f.rename("nope", "x").is_err());
    f.set_target_types(path, &["xb360", "mouse"]);
    f.set_ps_support("ds5").unwrap();
    assert_eq!(f.target_types(path).unwrap(), s(&["ds5", "mouse"]));
    f.set_supported_ids(&["xb360"]);
    assert!(f.set_ps_support("ds5-edge").is_err());
    assert_eq!(f.ps_mode().as_deref(), Some("ds5"));
    assert_eq!(
        f.events(),
        s(&[
            "rumble /s0 false",
            "identify /s0 false",
            "rename 054c:0ce6@s0 Blue",
            "rename nope x",
            "ps ds5"
        ])
    );
}

#[test]
fn a_stop_of_the_vibration_reaches_every_pad_that_can_rumble() {
    let mut without = pad(1, true);
    without.rumble = false;
    let f = Fake::new(st(vec![pad(0, true), without, pad(2, false)]));
    f.stop_rumble(&|| true).unwrap();
    let paths = f.state().unwrap().pads;
    assert_eq!(
        f.events(),
        vec![
            format!("stop-rumble {}", paths[0].path),
            format!("stop-rumble {}", paths[2].path)
        ]
    );
}

#[test]
fn a_stop_of_the_vibration_that_is_late_is_not_sent() {
    let f = Fake::new(st(vec![pad(0, true)]));
    f.stop_rumble(&|| false).unwrap();
    assert!(f.events().is_empty());
}

#[test]
fn apply_prefs_is_idempotent() {
    let f = Fake::new(State {
        managing: true,
        pads: vec![sony_pad(0)],
    });
    f.set_target_types("/s0", &["xb360"]);
    let mut sv = Saved::default();
    sv.pad_mut("054c:0ce6@s0").rumble_off = true;
    sv.ps_global = Some("ds5".into());
    let first = apply_prefs(&f, &sv).unwrap();
    assert_eq!(first.len(), 2, "{first:?}");
    assert_eq!(f.rumble_enabled("/s0"), Some(false));
    assert_eq!(f.target_types("/s0").unwrap(), s(&["ds5"]));
    assert!(apply_prefs(&f, &sv).unwrap().is_empty());
    let n = f.events().len();
    apply_prefs(&f, &sv).unwrap();
    assert_eq!(f.events().len(), n);
}

#[test]
fn apply_prefs_leaves_stock_ds5_alone_until_chosen() {
    let f = Fake::new(State {
        managing: true,
        pads: vec![sony_pad(0)],
    });
    f.set_target_types("/s0", &["ds5", "mouse", "keyboard"]);
    let mut sv = Saved::default();
    assert!(apply_prefs(&f, &sv).unwrap().is_empty());
    assert_eq!(
        f.target_types("/s0").unwrap(),
        s(&["ds5", "mouse", "keyboard"])
    );
    assert!(f.events().iter().all(|e| !e.starts_with("ps ")));
    // an explicit Off is a choice and keeps the Xbox pad
    sv.ps_global = Some(PS_OFF.into());
    assert_eq!(apply_prefs(&f, &sv).unwrap().len(), 1);
    assert_eq!(f.target_types("/s0").unwrap()[0], "xb360");
}

#[test]
fn devnodes_verdict_needs_a_gamepad_target_to_say_no() {
    let raw = |ty: &str, has: bool| RawPad {
        path: "/c".into(),
        targets: if ty.is_empty() {
            Vec::new()
        } else {
            vec![("/t".into(), ty.into())]
        },
        has_dev_nodes: has,
        ..RawPad::default()
    };
    assert_eq!(devnodes_verdict(&[]), None);
    assert_eq!(devnodes_verdict(&[raw("", false)]), None);
    assert_eq!(devnodes_verdict(&[raw("mouse", false)]), None);
    assert_eq!(devnodes_verdict(&[raw("xb360", false)]), Some(false));
    assert_eq!(devnodes_verdict(&[raw("xb360", true)]), Some(true));
}

#[test]
fn types_to_restore_follows_ps_global() {
    let mut sv = Saved::default();
    assert_eq!(types_to_restore(&sv, "054c:0ce6@x")[0], "xb360");
    sv.ps_global = Some("ds5-edge".into());
    assert_eq!(types_to_restore(&sv, "054c:0ce6@x")[0], "ds5-edge");
    assert_eq!(types_to_restore(&sv, "1209:0001@x")[0], "xb360");
    sv.off.push(("054c:0ce6@x".into(), s(&["ds5", "mouse"])));
    assert_eq!(types_to_restore(&sv, "054c:0ce6@x"), s(&["ds5", "mouse"]));
}

#[test]
fn prompt_family_and_family_pad() {
    let nin = PadOpts {
        nintendo: true,
        deadzone: None,
        ..PadOpts::default()
    };
    let xb = Pad {
        key: "1209:0001@a".into(),
        ..Pad::default()
    };
    let so = sony_pad(0);
    let ns = Pad {
        key: "057e:2009@a".into(),
        ..Pad::default()
    };
    assert_eq!(prompt_family(&xb, None, None), "xbox");
    assert_eq!(prompt_family(&xb, Some(&nin), None), "nintendo");
    assert_eq!(prompt_family(&so, None, None), "playstation");
    assert_eq!(prompt_family(&so, Some(&nin), None), "playstation-swapped");
    assert_eq!(prompt_family(&ns, Some(&nin), None), "xbox");
    let uni = PadPrefs {
        universal_glyphs: true,
        ..PadPrefs::default()
    };
    assert_eq!(prompt_family(&so, Some(&nin), Some(&uni)), "universal");
    let pads = vec![
        xb.clone(),
        Pad {
            path: "/p2".into(),
            ..so.clone()
        },
    ];
    assert_eq!(
        family_pad(&pads, Some("/p2"), |_| false).unwrap().path,
        "/p2"
    );
    assert_eq!(
        family_pad(&pads, Some(&xb.key), |_| false).unwrap().key,
        xb.key
    );
    assert_eq!(
        family_pad(&pads, None, |p| p.is_sony()).unwrap().path,
        "/p2"
    );
    assert!(family_pad(&pads, Some("zzz"), |_| false).is_none());
    // nobody holds one whose controller is gone
    let gone = [Pad {
        empty: true,
        ..pads[1].clone()
    }];
    assert_eq!(family_pad(&gone, Some("/p2"), |_| true), None);
}

#[test]
fn a_pad_is_found_again_after_a_trade() {
    let pad = |path: &str, node: &str| Pad {
        path: path.into(),
        dev_nodes: vec![node.into()],
        ..Pad::default()
    };
    let before = [pad("/sony", "event1"), pad("/xbox", "event2")];
    let now = [pad("/xbox", "event1"), pad("/sony", "event2")];
    assert_eq!(
        moved_node("event1", &before, &now).as_deref(),
        Some("event2")
    );
    assert_eq!(
        moved_node("event2", &before, &now).as_deref(),
        Some("event1")
    );
    // it did not move, nobody had it, it is gone, it has no gamepad at the moment
    assert_eq!(moved_node("event1", &before, &before), None);
    assert_eq!(moved_node("event9", &before, &now), None);
    assert_eq!(moved_node("event1", &before, &now[..1]), None);
    let off = Pad {
        path: "/sony".into(),
        ..Pad::default()
    };
    assert_eq!(moved_node("event1", &before, &[off]), None);
    // its controller dropped out, and another one plays on
    let gone = Pad {
        empty: true,
        ..now[1].clone()
    };
    assert_eq!(moved_node("event1", &before, &[gone]), None);
}

#[test]
fn names() {
    assert_eq!(short_pad_name("DualSense Wireless Controller"), "DualSense");
    assert_eq!(
        short_pad_name(" Wireless Controller"),
        "Wireless Controller"
    );
    assert_eq!(short_pad_name("Pad X"), "Pad X");
    let mut p = sony_pad(0);
    assert_eq!(p.display_name(), "DualSense");
    p.custom_name = Some("  ".into());
    assert_eq!(p.display_name(), "DualSense");
    p.custom_name = Some(" Mine ".into());
    assert_eq!(p.display_name(), "Mine");
}

#[test]
fn pad_model_by_id_then_name() {
    // Sony ids: the same on USB and Bluetooth
    assert_eq!(pad_model("054c:05c4@a", "Wireless Controller"), "ds4");
    assert_eq!(pad_model("054c:09CC@a", "Wireless Controller"), "ds4");
    assert_eq!(pad_model("054c:0ba0@a", "Wireless Controller"), "ds4");
    assert_eq!(
        pad_model("054c:0ce6@a", "DualSense Wireless Controller"),
        "dualsense"
    );
    assert_eq!(
        pad_model("054c:0df2@a", "DualSense Edge Wireless Controller"),
        "dualsense"
    );
    // the id wins over the name
    assert_eq!(pad_model("054c:0ce6@a", "Wireless Controller"), "dualsense");
    // an unknown Sony id: by the name, else the Xbox drawing (DualShock 3, Access)
    assert_eq!(
        pad_model("054c:1234@a", "DualSense Wireless Controller"),
        "dualsense"
    );
    assert_eq!(pad_model("054c:1234@a", "Sony DUALSHOCK 4"), "ds4");
    assert_eq!(
        pad_model("054c:0268@a", "Sony PLAYSTATION(R)3 Controller"),
        "xbox"
    );
    // Xbox, GameSir, Nintendo, unknown, a short or empty key
    assert_eq!(pad_model("045e:0b12@a", "Xbox Wireless Controller"), "xbox");
    assert_eq!(pad_model("3537:1098@a", "Generic X-Box pad"), "xbox");
    assert_eq!(pad_model("057e:2009@a", "Pro Controller"), "xbox");
    assert_eq!(pad_model("", ""), "xbox");
    assert_eq!(pad_model("054c", "Wireless Controller"), "xbox");
    // a clone that names itself after a Sony pad but has another vendor id
    assert_eq!(pad_model("2563:0575@a", "DualShock 4 clone"), "ds4");
    let pad = Pad {
        key: "054c:0ce6@x".into(),
        name: "DualSense Wireless Controller".into(),
        ..Default::default()
    };
    assert_eq!(pad.model(), "dualsense");
}

fn at(start: std::time::Instant, secs: u64) -> std::time::Instant {
    start + Duration::from_secs(secs)
}

#[test]
fn a_pad_without_its_device_is_an_orphan_only_with_a_gamepad_target() {
    let c = |path: &str, sourceless: bool, types: &[&str]| RawPad {
        path: path.into(),
        targets: types
            .iter()
            .enumerate()
            .map(|(i, t)| (format!("/t{i}"), (*t).to_owned()))
            .collect(),
        sourceless,
        ..RawPad::default()
    };
    let raw = [
        // the pad that was switched off: device gone, virtual Xbox pad still there
        c("/c0", true, &["keyboard", "xb360", "mouse"]),
        // a live pad
        c("/c1", false, &["xb360", "mouse", "keyboard"]),
        // off for games already: nothing a game could see
        c("/c2", true, &[]),
        // no gamepad among its targets
        c("/c3", true, &["keyboard", "mouse"]),
        c("/c4", true, &["ds5"]),
    ];
    assert_eq!(orphan_paths(&raw), s(&["/c0", "/c4"]));
}

#[test]
fn read_objects_tells_a_composite_without_sources() {
    use zbus::zvariant::{OwnedValue, Value};
    let val = |v: Vec<String>| OwnedValue::try_from(Value::from(v)).unwrap();
    let comp = |sources: Vec<String>| {
        let mut props = HashMap::new();
        props.insert("SourceDevicePaths".to_owned(), val(sources));
        props.insert("TargetDevices".to_owned(), val(Vec::new()));
        let mut ifaces = HashMap::new();
        ifaces.insert(COMPOSITE_IFACE.to_owned(), props);
        ifaces
    };
    let mut o: Objects = HashMap::new();
    o.insert("/c0".to_owned(), comp(Vec::new()));
    // a source that is not an event device (not in the object list) still counts as a device
    o.insert("/c1".to_owned(), comp(vec!["/dev/hidraw3".to_owned()]));
    let mut raw = read_objects(&o);
    raw.sort_by(|a, b| a.path.cmp(&b.path));
    assert!(raw[0].sourceless);
    assert!(!raw[1].sourceless && raw[1].sources.is_empty());
}

#[test]
fn orphans_wait_for_the_grace_time() {
    let t0 = std::time::Instant::now();
    let grace = Duration::from_secs(4);
    let mut o = Orphans::default();
    // first seen: nothing is due, look again when the grace time is over
    assert_eq!(o.update(&s(&["/c0"]), t0, grace), (vec![], Some(grace)));
    // a second one a second later: the first is due first
    assert_eq!(
        o.update(&s(&["/c0", "/c1"]), at(t0, 1), grace),
        (vec![], Some(Duration::from_secs(3)))
    );
    // the first is due, the second waits one more second
    assert_eq!(
        o.update(&s(&["/c0", "/c1"]), at(t0, 4), grace),
        (s(&["/c0"]), Some(Duration::from_secs(1)))
    );
    assert_eq!(
        o.update(&s(&["/c1"]), at(t0, 5), grace),
        (s(&["/c1"]), None)
    );
    assert_eq!(o.update(&[], at(t0, 6), grace), (vec![], None));
}

#[test]
fn an_orphan_that_got_its_device_back_starts_over() {
    let t0 = std::time::Instant::now();
    let grace = Duration::from_secs(4);
    let mut o = Orphans::default();
    o.update(&s(&["/c0"]), t0, grace);
    // back within the grace time
    assert_eq!(o.update(&[], at(t0, 2), grace), (vec![], None));
    // gone again later: the time counts from then
    assert_eq!(
        o.update(&s(&["/c0"]), at(t0, 5), grace),
        (vec![], Some(grace))
    );
    assert_eq!(
        o.update(&s(&["/c0"]), at(t0, 9), grace),
        (s(&["/c0"]), None)
    );
}

#[test]
fn no_grace_time_removes_at_once() {
    let mut o = Orphans::default();
    let now = std::time::Instant::now();
    assert_eq!(
        o.update(&s(&["/c0", "/c1"]), now, Duration::ZERO),
        (s(&["/c0", "/c1"]), None)
    );
}

#[test]
fn drop_orphans_stops_only_the_due_ones_and_leaves_the_pads() {
    let f = Fake::new(st(vec![pad(1, true), pad(2, true)]));
    f.add_orphan("/c9");
    let t0 = std::time::Instant::now();
    let grace = Duration::from_secs(4);
    let mut seen = Orphans::default();
    let (did, again) = drop_orphans(&f, &mut seen, t0, grace);
    assert!(did.is_empty());
    assert_eq!(again, Some(grace));
    assert!(f.events().is_empty());
    let (did, again) = drop_orphans(&f, &mut seen, at(t0, 4), grace);
    assert_eq!(did.len(), 1, "{did:?}");
    assert!(did[0].starts_with("/c9 "), "{did:?}");
    assert_eq!(again, None);
    assert_eq!(f.events(), s(&["stop /c9"]));
    // the pads somebody holds are untouched
    assert_eq!(on_paths(&f.state().unwrap()).len(), 2);
    // nothing left: a second pass does nothing
    let (did, again) = drop_orphans(&f, &mut seen, at(t0, 8), grace);
    assert!(did.is_empty() && again.is_none());
    assert_eq!(f.events().len(), 1);
}

#[test]
fn drop_orphans_leaves_a_pad_that_came_back() {
    let grace = Duration::from_secs(4);
    let t0 = std::time::Instant::now();
    // back before the grace time is over
    let f = Fake::new(st(vec![pad(1, true)]));
    f.add_orphan("/c9");
    let mut seen = Orphans::default();
    drop_orphans(&f, &mut seen, t0, grace);
    f.orphan_back("/c9");
    let (did, again) = drop_orphans(&f, &mut seen, at(t0, 4), grace);
    assert!(did.is_empty() && again.is_none());
    assert!(f.events().is_empty());
    // back between the read and the call
    let f = Fake::new(st(vec![pad(1, true)]));
    f.add_orphan("/c9");
    f.orphan_back_late("/c9");
    let (did, _) = drop_orphans(&f, &mut Orphans::default(), t0, Duration::ZERO);
    assert!(did.is_empty());
    assert!(f.events().is_empty());
}

#[test]
fn drop_orphans_with_inputplumber_down_does_nothing() {
    let f = Fake::new(st(vec![pad(1, true)]));
    f.add_orphan("/c9");
    f.set_down(true);
    let (did, again) = drop_orphans(
        &f,
        &mut Orphans::default(),
        std::time::Instant::now(),
        Duration::ZERO,
    );
    assert!(did.is_empty() && again.is_none());
}

#[test]
fn source_paths() {
    assert!(is_source_path(
        "/org/shadowblip/InputPlumber/devices/source/event28"
    ));
    assert!(!is_source_path(
        "/org/shadowblip/InputPlumber/devices/source/"
    ));
    assert!(!is_source_path(
        "/org/shadowblip/InputPlumber/devices/target/gamepad0"
    ));
    assert!(!is_source_path(
        "/org/shadowblip/InputPlumber/CompositeDevice0"
    ));
}

#[test]
fn a_tapped_key_goes_down_and_up_on_the_first_pad_that_is_on() {
    let mut st = Fake::demo();
    st.pads[0].on = false;
    let f = Fake::new(st);
    tap_key_with(&f, "KeyEnter", Duration::ZERO).unwrap();
    assert_eq!(
        f.sent(),
        vec![
            format!("{ROOT}/CompositeDevice1 Keyboard:KeyEnter down"),
            format!("{ROOT}/CompositeDevice1 Keyboard:KeyEnter up"),
        ]
    );
    // no pad on, or no sending: Err, and nothing was pressed
    let none = Fake::new(State {
        managing: true,
        pads: vec![],
    });
    assert!(tap_key_with(&none, "KeyEnter", Duration::ZERO).is_err());
    let f = Fake::new(Fake::demo());
    f.set_fail_send(true);
    assert!(tap_key_with(&f, "KeyEnter", Duration::ZERO).is_err());
    assert!(f.sent().is_empty());
}

#[test]
fn a_new_order_and_a_controller_that_is_back_wake_the_watcher() {
    let wake = |interface, changed: &[(&'static str, Vec<&'static str>)], lost: &[&'static str]| {
        let changed = changed.iter().map(|(k, v)| (*k, v.clone().into()));
        wake_of((interface, changed.collect(), lost.to_vec()))
    };
    let order = [("Other", vec![]), ("GamepadOrder", vec!["/c0"])];
    assert_eq!(wake(MANAGER_IFACE, &order, &[]), Some(Wake::Order));
    assert_eq!(
        wake(MANAGER_IFACE, &[], &["GamepadOrder"]),
        Some(Wake::Order)
    );
    assert_eq!(
        wake(MANAGER_IFACE, &[("ManageAllDevices", vec![])], &[]),
        None
    );
    assert_eq!(wake(COMPOSITE_IFACE, &order, &[]), None);

    let back = [("SourceDevicePaths", vec!["/dev/input/event5"])];
    assert_eq!(wake(COMPOSITE_IFACE, &back, &[]), Some(Wake::Back));
    let gone = [("SourceDevicePaths", vec![])];
    assert_eq!(wake(COMPOSITE_IFACE, &gone, &[]), None);
    assert_eq!(wake(MANAGER_IFACE, &back, &[]), None);
}

/// The menu reads everything again only then: that takes long, and the next press would wait for it.
#[test]
fn only_what_is_not_shown_yet_is_news() {
    let say = |path: &str, interface, name, value: &[&'static str]| {
        news().add(path, interface, &HashMap::from([(name, value.into())]));
    };
    let order = |order| say(MANAGER, MANAGER_IFACE, "GamepadOrder", order);
    let plays = |path: &str| say(path, COMPOSITE_IFACE, "TargetDevices", &["/t1"]);
    let mut s = st(vec![pad(1, true), pad(2, true), pad(3, false)]);
    assert!(!is_outdated(Some(&s)) && !is_outdated(None));

    // somebody trades places, and once more
    order(&["/c2", "/c1"]);
    order(&["/c1", "/c2"]);
    assert!(!is_outdated(Some(&s)));
    // what is no pad, and a pad that is off, do not count
    order(&["/c3", "/c1", "/keyboard", "/c2"]);
    assert!(!is_outdated(Some(&s)));
    // the menu asks for an order, shows it at once, and hears of it
    s.pads.swap(0, 1);
    order(&["/c2", "/c1"]);
    plays("/c1");
    plays("/c2");
    assert!(!is_outdated(Some(&s)));
    // somebody else asks for one
    order(&["/c1", "/c2"]);
    say(MANAGER, MANAGER_IFACE, "SupportedTargetDeviceIds", &[]);
    assert!(is_outdated(Some(&s)));
    assert!(!is_outdated(Some(&s)), "it is news only once");

    // a player is gone
    order(&["/c2"]);
    assert!(is_outdated(Some(&s)));
    // one that was off, or is not known yet, plays now
    plays("/c3");
    assert!(is_outdated(Some(&s)));
    plays("/c4");
    assert!(is_outdated(Some(&s)));
    // a controller drops out
    say("/c1", COMPOSITE_IFACE, "SourceDevicePaths", &[]);
    assert!(is_outdated(Some(&s)));
    say("/t1", TARGET_IFACE, "SourceDevicePaths", &[]);
    assert!(!is_outdated(Some(&s)));
    // nothing is shown yet
    order(&["/c2", "/c1"]);
    assert!(is_outdated(None));
}

/// In a game, a DualSense can play on the virtual Xbox pad of somebody else.
#[test]
fn a_pad_keeps_its_types_while_it_plays_on_another_one() {
    use zbus::zvariant::{OwnedValue, Value};
    let mut o: Objects = HashMap::new();
    let mut put = |path: &str, iface: &str, name: &str, v: Value<'_>| {
        let ifaces = o.entry(path.to_owned()).or_default();
        let props = ifaces.entry(iface.to_owned()).or_default();
        props.insert(name.to_owned(), OwnedValue::try_from(v).unwrap());
    };
    put("/t0", TARGET_IFACE, "DeviceType", "xb360".into());
    put("/t1", TARGET_IFACE, "DeviceType", "mouse".into());
    for path in ["/c0", "/c1", "/c2"] {
        let targets = s(if path == "/c2" { &[] } else { &["/t0", "/t1"] });
        put(path, COMPOSITE_IFACE, "TargetDevices", targets.into());
    }
    let types = s(&["ds5", "mouse"]);
    put("/c0", COMPOSITE_IFACE, "TargetDeviceTypes", types.into());
    // it is off for games
    put("/c2", COMPOSITE_IFACE, "TargetDeviceTypes", s(&[]).into());

    let mut raw = read_objects(&o);
    raw.sort_by(|a, b| a.path.cmp(&b.path));
    assert_eq!(raw[0].types(), s(&["ds5", "mouse"]));
    // so the PlayStation setting has nothing to repair
    assert_eq!(ps_retarget(&raw[0].types(), Some(PS_DS5)), None);
    // an InputPlumber that does not tell them: what it plays on
    assert_eq!(raw[1].types(), s(&["xb360", "mouse"]));
    assert!(raw[2].types().is_empty());
}

#[test]
fn a_new_order_and_new_virtual_pads_are_player_changes() {
    assert!(is_player_change(MANAGER_IFACE, &["GamepadOrder"]));
    assert!(is_player_change(
        COMPOSITE_IFACE,
        &["Name", "TargetDevices"]
    ));
    // a controller that drops and returns while its player waits changes nothing else
    assert!(is_player_change(COMPOSITE_IFACE, &["SourceDevicePaths"]));
    assert!(!is_player_change(
        COMPOSITE_IFACE,
        &["GamepadOrder", "ProfileName"]
    ));
    assert!(!is_player_change(TARGET_IFACE, &["TargetDevices"]));
    assert!(!is_player_change(MANAGER_IFACE, &[]));
}
