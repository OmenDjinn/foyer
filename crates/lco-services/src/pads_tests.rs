use super::*;
use lco_desktop::layout::StickCal;

fn env_of(f: &Fake) -> Env {
    let lay = Layouts::default();
    read(f, Saved::default(), &lay, joycon::State::default())
}

fn demo() -> (Fake, Env) {
    let f = Fake::new(Fake::demo());
    let e = env_of(&f);
    (f, e)
}

/// A calibration of zones alone.
fn zoned(zones: Deadzone) -> PadCal {
    PadCal {
        zones,
        ..PadCal::default()
    }
}

fn files(d: &std::path::Path) -> Files {
    Files {
        saved: d.join("controllers.json"),
        layouts: d.join("layouts.json"),
    }
}

fn ids(l: &[Spec]) -> Vec<&str> {
    l.iter().map(|x| x.id.as_str()).collect()
}
/// a row by its name: its place is the order's matter
fn row<'a>(l: &'a [Spec], id: &str) -> &'a Spec {
    l.iter().find(|x| x.id == id).unwrap()
}

#[test]
fn the_list_has_a_row_per_pad_and_the_way_it_is_connected() {
    let (f, mut e) = demo();
    let l = rows("pads", &e, "");
    assert_eq!(
        ids(&l),
        ["pads-heading", "pad-open:0", "pad-open:1", "pads-adv"]
    );
    assert_eq!(l[1].label, "Pad A");
    assert_eq!(l[1].text, "USB");
    f.add_pad(Pad {
        path: "/p/2".into(),
        name: "Pad C".into(),
        key: "1209:0001@c".into(),
        on: true,
        wireless: true,
        ..Pad::default()
    });
    e = env_of(&f);
    let l = rows("pads", &e, "");
    assert_eq!(l[3].label, "Pad C");
    assert_eq!(l[3].text, "Bluetooth");
    // the battery of a pad stands beside the way it is connected, when it is known
    let mut c = Battery::at(40);
    e.batteries.insert("1209:0001@c".into(), c);
    assert_eq!(rows("pads", &e, "")[3].text, "Bluetooth \u{b7} 40 %");
    assert_eq!(rows("pads", &e, "")[1].text, "USB");
    let help = |e: &Env, i: usize| rows("pads", e, "")[i].help.clone();
    assert!(help(&e, 3).starts_with("Connected by Bluetooth. Battery: 40 %. Its name,"));
    assert!(help(&e, 1).starts_with("Connected by USB. Its name,"));
    c.charging = true;
    e.batteries.insert("1209:0001@c".into(), c);
    assert_eq!(
        rows("pads", &e, "")[3].text,
        "Bluetooth \u{b7} Charging, 40 %"
    );
    let d = rows("pad-detail", &e, "1209:0001@c");
    assert_eq!(
        d.last().map(|x| (x.id.as_str(), x.kind, x.text.as_str())),
        Some(("pad-battery", "info", "Charging, 40 %")),
        "the last row: none moves when it comes or goes"
    );
    let a = e.pads[0].key.clone();
    assert!(!ids(&rows("pad-detail", &e, &a)).contains(&"pad-battery"));
    // the order of the list is the order of the players: A opens the pad of that row
    assert_eq!(
        press("pads", &e, "", "pad-open:2"),
        Do::Pad("1209:0001@c".into())
    );
    assert_eq!(press("pads", &e, "", "pad-open:9"), Do::Nothing);
    assert_eq!(press("pads", &e, "", "pads-adv"), Do::Go("pads-adv"));
}

#[test]
fn a_name_shows_instead_of_the_device_name() {
    let (f, e) = demo();
    let key = e.pads[0].key.clone();
    f.rename(&key, "Couch pad").unwrap();
    let e = env_of(&f);
    assert_eq!(rows("pads", &e, "")[1].label, "Couch pad");
    assert_eq!(rows("pad-detail", &e, &key)[0].text, "Couch pad");
}

#[test]
fn without_inputplumber_the_list_says_so() {
    let f = Fake::new(Fake::demo());
    f.set_down(true);
    let e = env_of(&f);
    assert!(!e.ip);
    let l = rows("pads", &e, "");
    assert_eq!(l[0].id, "pads-off");
    assert_eq!(l[0].text, lco_core::guide::IP_OFF_HINT);
    // no "No controllers connected" beside it: the pads may well be plugged in
    assert_eq!(ids(&l)[1..], ["pads-heading", "pads-adv"]);
}

#[test]
fn an_empty_list_that_was_read_says_none() {
    let f = Fake::new(lco_desktop::inputplumber::State {
        managing: true,
        pads: vec![],
    });
    let e = env_of(&f);
    assert!(e.ip);
    assert!(e.pads.is_empty());
    let l = rows("pads", &e, "");
    assert_eq!(ids(&l), ["pads-heading", "pads-none", "pads-adv"]);
}

#[test]
fn a_controller_that_dropped_out_of_a_game_is_not_connected() {
    let (_, mut env) = demo();
    env.pads[0].empty = true;
    let list = rows("pads", &env, "");
    assert_eq!(ids(&list), ["pads-heading", "pad-open:1", "pads-adv"]);
    let second = env.pads[1].key.clone();
    assert_eq!(press("pads", &env, "", "pad-open:1"), Do::Pad(second));
    env.pads[1].empty = true;
    let list = rows("pads", &env, "");
    assert_eq!(ids(&list), ["pads-heading", "pads-none", "pads-adv"]);
}

#[test]
fn the_detail_rows_and_a_pad_that_cannot_rumble() {
    let (f, e) = demo();
    let key = e.pads[0].key.clone();
    let l = rows("pad-detail", &e, &key);
    assert_eq!(
        ids(&l),
        [
            "pad-name",
            "pad-ping",
            "pad-rumble",
            "pad-adv-heading",
            "pad-test",
            "pad-calib",
            "pad-nintendo",
            "pad-glyphs"
        ]
    );
    assert!(l[1].enabled && l[2].enabled && l[2].flag);
    assert_eq!(l[1].text, "Ping");
    f.add_pad(Pad {
        path: "/p/2".into(),
        name: "Quiet".into(),
        key: "1209:0001@q".into(),
        on: true,
        rumble: false,
        ..Pad::default()
    });
    let e = env_of(&f);
    let l = rows("pad-detail", &e, "1209:0001@q");
    assert!(!l[1].enabled && !l[2].enabled);
    assert!(l[1].help.contains("cannot rumble"));
    assert_eq!(
        press("pad-detail", &e, "1209:0001@q", "pad-ping"),
        Do::Nothing
    );
    assert_eq!(
        flag("pad-detail", &e, "1209:0001@q", "pad-rumble", false),
        None
    );
    // the buttons that open the next pages
    assert_eq!(
        press("pad-detail", &e, &key, "pad-test"),
        Do::Go("pad-test")
    );
    assert_eq!(
        press("pad-detail", &e, &key, "pad-calib"),
        Do::Go("pad-calib")
    );
    assert_eq!(
        press("pad-detail", &e, &key, "pad-name"),
        Do::Name(String::new())
    );
    assert_eq!(
        press("pad-detail", &e, &key, "pad-ping"),
        Do::Ping(e.pads[0].path.clone())
    );
}

#[test]
fn a_pad_that_is_gone_says_so_on_every_detail_page() {
    let (_, e) = demo();
    for p in ["pad-detail", "pad-test", "pad-calib", "pad-zones"] {
        let l = rows(p, &e, "no-such-key");
        assert_eq!(ids(&l), ["pad-gone"]);
    }
}

#[test]
fn the_advanced_rows_read_the_saved_choices() {
    let (_, mut e) = demo();
    let l = rows("pads-adv", &e, "");
    assert_eq!(
        ids(&l),
        [
            "pads-idle",
            "pads-ps",
            "pads-chords",
            "pads-joycon",
            "pads-exit",
            "pads-chords-on"
        ]
    );
    // nothing chosen: 15 minutes, PlayStation off, chords on
    assert_eq!(l[0].text, "15 minutes");
    assert_eq!(l[1].text, "Off");
    assert!(row(&l, "pads-chords-on").flag && !row(&l, "pads-exit").flag);
    // the plain InputPlumber and no Joy-Con files: those rows are greyed out and say why
    assert!(!l[0].enabled && l[0].help.contains("updated InputPlumber"));
    let joycon = row(&l, "pads-joycon");
    assert!(!joycon.enabled && joycon.help == "Not installed");
    assert!(l[0].choices.len() == 8 && l[0].choices[0].1 == "Never");
    e.devnodes = true;
    e.joycon.installed = true;
    e.saved.idle_minutes = Some(0);
    e.saved.ps_global = Some("ds5-edge".into());
    e.saved.off_on_exit = true;
    e.saved.chords_enabled = Some(false);
    let l = rows("pads-adv", &e, "");
    assert!(l[0].enabled && row(&l, "pads-joycon").enabled);
    assert_eq!(l[0].text, "Never");
    assert_eq!(l[1].text, "DualSense Edge");
    assert!(row(&l, "pads-exit").flag && !row(&l, "pads-chords-on").flag);
    // chords off: the chord page does not open and its rows are greyed out
    assert!(!row(&l, "pads-chords").enabled);
    assert_eq!(press("pads-adv", &e, "", "pads-chords"), Do::Nothing);
    assert!(rows("pads-chords", &e, "").iter().all(|x| !x.enabled));
}

#[test]
fn only_the_playstation_targets_inputplumber_can_make_are_offered() {
    let (f, e) = demo();
    // the fake can make ds5 and ds5-edge by default
    assert_eq!(ps_choices(&e).len(), 3);
    f.set_supported_ids(&["xb360", "ds5"]);
    let e = env_of(&f);
    let ps = ps_choices(&e);
    assert_eq!(
        ps.iter().map(|c| c.0.as_str()).collect::<Vec<_>>(),
        ["off", "ds5"]
    );
    assert_eq!(
        choose("pads-adv", &e, "pads-ps", 1),
        Some(Change::Ps("ds5".into()))
    );
    assert_eq!(choose("pads-adv", &e, "pads-ps", 2), None);
    // not known: all are offered
    assert_eq!(ps_choices(&Env::default()).len(), 3);
}

#[test]
fn the_chord_rows_show_the_defaults_and_what_was_chosen() {
    let (_, mut e) = demo();
    let l = rows("pads-chords", &e, "");
    assert_eq!(l.len(), 12);
    let get = |l: &[Spec], t: &str| {
        l.iter()
            .find(|x| x.id == format!("chord:{t}"))
            .unwrap()
            .text
            .clone()
    };
    assert_eq!(get(&l, "rb"), "Take screenshot");
    assert_eq!(get(&l, "b"), "Quit game (asks first)");
    assert_eq!(get(&l, "y"), "Turn off this controller (hold)");
    assert_eq!(get(&l, "a"), "Nothing");
    assert_eq!(l[0].label, "Guide + A");
    assert_eq!(
        l[3].label, "Hold Guide + Y",
        "a hold action says so in its row"
    );
    e.saved.chords = vec![("a".into(), "mute".into()), ("rb".into(), "none".into())];
    let l = rows("pads-chords", &e, "");
    assert_eq!(get(&l, "a"), "Mute / unmute");
    assert_eq!(get(&l, "rb"), "Nothing");
    assert_eq!(get(&l, "b"), "Quit game (asks first)");
}

#[test]
fn choices_become_changes() {
    let (_, mut e) = demo();
    // the idle choice needs the updated InputPlumber
    assert_eq!(choose("pads-adv", &e, "pads-idle", 1), None);
    e.devnodes = true;
    assert_eq!(
        choose("pads-adv", &e, "pads-idle", 1),
        Some(Change::Idle(5))
    );
    assert_eq!(
        choose("pads-adv", &e, "pads-idle", 0),
        Some(Change::Idle(0))
    );
    assert_eq!(choose("pads-adv", &e, "pads-idle", 9), None);
    let pos = ChordAction::ALL
        .iter()
        .position(|a| *a == ChordAction::Mute)
        .unwrap();
    assert_eq!(
        choose("pads-chords", &e, "chord:left", pos),
        Some(Change::Chord {
            button: "left".into(),
            action: "mute".into()
        })
    );
    assert_eq!(choose("pads-chords", &e, "chord:nope", pos), None);
    assert_eq!(choose("pads", &e, "pads-idle", 1), None);
}

#[test]
fn switches_become_changes() {
    let (_, mut e) = demo();
    let key = e.pads[1].key.clone();
    let path = e.pads[1].path.clone();
    assert_eq!(
        flag("pad-detail", &e, &key, "pad-rumble", false),
        Some(Change::Rumble {
            key: key.clone(),
            path,
            on: false
        })
    );
    assert_eq!(
        flag("pad-detail", &e, &key, "pad-nintendo", true),
        Some(Change::Nintendo {
            key: key.clone(),
            on: true
        })
    );
    assert_eq!(
        flag("pad-detail", &e, &key, "pad-glyphs", true),
        Some(Change::Glyphs { key, on: true })
    );
    assert_eq!(
        flag("pads-adv", &e, "", "pads-exit", true),
        Some(Change::ExitOff(true))
    );
    assert_eq!(
        flag("pads-adv", &e, "", "pads-chords-on", false),
        Some(Change::ChordsOn(false))
    );
    // Joy-Con needs its files
    assert_eq!(flag("pads-adv", &e, "", "pads-joycon", true), None);
    e.joycon.installed = true;
    assert_eq!(
        flag("pads-adv", &e, "", "pads-joycon", true),
        Some(Change::Joycon(true))
    );
    assert_eq!(flag("pads", &e, "", "pads-exit", true), None);
}

#[test]
fn a_change_is_written_and_read_back() {
    let d = tempfile::tempdir().unwrap();
    let fl = files(d.path());
    let (f, e) = demo();
    let key = e.pads[0].key.clone();
    let path = e.pads[0].path.clone();
    for c in [
        Change::Idle(30),
        Change::ExitOff(true),
        Change::Joycon(true),
        Change::ChordsOn(false),
        Change::Glyphs {
            key: key.clone(),
            on: true,
        },
        Change::Rumble {
            key: key.clone(),
            path: path.clone(),
            on: false,
        },
        Change::Chord {
            button: "a".into(),
            action: "mute".into(),
        },
    ] {
        apply(&f, Some(&fl), &c).unwrap();
    }
    let s = Saved::load_from(&fl.saved);
    assert_eq!(s.idle_minutes, Some(30));
    assert!(s.off_on_exit && s.joycon_combine);
    assert_eq!(s.chords_enabled, Some(false));
    assert_eq!(s.chords, vec![("a".to_owned(), "mute".to_owned())]);
    assert!(s.pad(&key).unwrap().universal_glyphs);
    assert!(s.pad(&key).unwrap().rumble_off);
    assert_eq!(f.rumble_enabled(&path), Some(false));
    // back to the defaults: the file says nothing more about them
    for c in [
        Change::Idle(IDLE_DEFAULT),
        Change::ExitOff(false),
        Change::Joycon(false),
        Change::ChordsOn(true),
        Change::Glyphs {
            key: key.clone(),
            on: false,
        },
        Change::Rumble {
            key: key.clone(),
            path: path.clone(),
            on: true,
        },
        Change::Chord {
            button: "a".into(),
            action: "none".into(),
        },
    ] {
        apply(&f, Some(&fl), &c).unwrap();
    }
    let s = Saved::load_from(&fl.saved);
    assert_eq!(s, Saved::default());
    assert_eq!(f.rumble_enabled(&path), Some(true));
}

#[test]
fn a_chord_is_kept_only_when_it_differs_from_the_default() {
    let mut p = vec![];
    set_chord(&mut p, "rb", "none");
    assert_eq!(p, vec![("rb".to_owned(), "none".to_owned())]);
    set_chord(&mut p, "rb", "mute");
    assert_eq!(p, vec![("rb".to_owned(), "mute".to_owned())]);
    // the default again: gone
    set_chord(&mut p, "rb", "screenshot");
    assert!(p.is_empty());
    // an unknown name is not kept
    set_chord(&mut p, "zz", "mute");
    set_chord(&mut p, "a", "zz");
    assert!(p.is_empty());
}

#[test]
fn the_nintendo_layout_goes_to_the_layouts_file() {
    let d = tempfile::tempdir().unwrap();
    let fl = files(d.path());
    let (f, e) = demo();
    let key = e.pads[0].key.clone();
    apply(
        &f,
        Some(&fl),
        &Change::Nintendo {
            key: key.clone(),
            on: true,
        },
    )
    .unwrap();
    let lay = Layouts::load_from(&fl.layouts);
    assert!(lay.global.opts_for(&key).unwrap().nintendo);
    // and the page reads it from there
    let e = read(&f, Saved::default(), &lay, joycon::State::default());
    assert!(row(&rows("pad-detail", &e, &key), "pad-nintendo").flag);
    // off again: no entry is left
    apply(
        &f,
        Some(&fl),
        &Change::Nintendo {
            key: key.clone(),
            on: false,
        },
    )
    .unwrap();
    assert!(Layouts::load_from(&fl.layouts).global.pad_opts.is_empty());
}

#[test]
fn a_name_goes_to_the_plumber_and_empty_gives_it_back() {
    let (f, e) = demo();
    let key = e.pads[0].key.clone();
    apply(
        &f,
        None,
        &Change::Name {
            key: key.clone(),
            name: "  Couch pad ".into(),
        },
    )
    .unwrap();
    assert_eq!(env_of(&f).pads[0].display_name(), "Couch pad");
    apply(
        &f,
        None,
        &Change::Name {
            key: key.clone(),
            name: String::new(),
        },
    )
    .unwrap();
    assert_eq!(env_of(&f).pads[0].display_name(), "Pad A");
    assert_eq!(
        f.events(),
        vec![format!("rename {key} Couch pad"), format!("rename {key} ")]
    );
    // a pad that is gone is an error the page says
    assert!(
        apply(
            &f,
            None,
            &Change::Name {
                key: "x".into(),
                name: "n".into()
            }
        )
        .is_err()
    );
}

#[test]
fn the_playstation_choice_and_the_ping_reach_the_plumber() {
    let (f, e) = demo();
    apply(&f, None, &Change::Ps("ds5".into())).unwrap();
    assert_eq!(f.ps_mode().as_deref(), Some("ds5"));
    apply(
        &f,
        None,
        &Change::Ping {
            path: e.pads[0].path.clone(),
        },
    )
    .unwrap();
    assert!(f.events().iter().any(|x| x.starts_with("identify ")));
    // a pad that cannot rumble refuses the ping and the rumble switch
    f.add_pad(Pad {
        path: "/p/9".into(),
        name: "Quiet".into(),
        key: "1209:0001@q".into(),
        on: true,
        rumble: false,
        ..Pad::default()
    });
    assert!(
        apply(
            &f,
            None,
            &Change::Ping {
                path: "/p/9".into()
            }
        )
        .is_err()
    );
    assert!(
        apply(
            &f,
            None,
            &Change::Rumble {
                key: "1209:0001@q".into(),
                path: "/p/9".into(),
                on: false
            }
        )
        .is_err()
    );
    // a PlayStation mode InputPlumber cannot make is refused, and nothing is saved by it
    f.set_supported_ids(&["xb360"]);
    assert!(apply(&f, None, &Change::Ps("ds5-edge".into())).is_err());
}

#[test]
fn a_refused_rumble_change_writes_nothing() {
    let d = tempfile::tempdir().unwrap();
    let fl = files(d.path());
    let (f, _) = demo();
    let r = apply(
        &f,
        Some(&fl),
        &Change::Rumble {
            key: "1209:0001@fake0".into(),
            path: "/no/such/pad".into(),
            on: false,
        },
    );
    assert!(r.is_err());
    assert!(!fl.saved.exists());
}

#[test]
fn the_page_shows_a_change_before_it_is_done() {
    let (_, mut e) = demo();
    let key = e.pads[0].key.clone();
    preview(
        &mut e,
        &Change::Name {
            key: key.clone(),
            name: "Mine".into(),
        },
    );
    preview(
        &mut e,
        &Change::Nintendo {
            key: key.clone(),
            on: true,
        },
    );
    preview(
        &mut e,
        &Change::Glyphs {
            key: key.clone(),
            on: true,
        },
    );
    preview(&mut e, &Change::Idle(45));
    preview(&mut e, &Change::Ps("ds5".into()));
    let l = rows("pad-detail", &e, &key);
    assert_eq!(l[0].text, "Mine");
    assert!(row(&l, "pad-nintendo").flag && row(&l, "pad-glyphs").flag);
    assert_eq!(e.saved.idle_minutes, Some(45));
    assert_eq!(e.saved.ps_global.as_deref(), Some("ds5"));
    preview(
        &mut e,
        &Change::Name {
            key: key.clone(),
            name: "  ".into(),
        },
    );
    assert_eq!(rows("pad-detail", &e, &key)[0].text, "Pad A");
}

fn pad(n: u32, key: &str) -> Pad {
    Pad {
        path: format!("/p/{n}"),
        name: format!("Pad {n}"),
        key: key.into(),
        on: true,
        dev_nodes: vec![format!("/dev/input/event{}", 20 + n)],
        ..Pad::default()
    }
}

#[test]
fn two_pads_two_looks_and_the_last_one_that_came_wins() {
    let pads = [pad(1, "045e:028e@a"), pad(2, "054c:0ce6@b")];
    let mut lay = Layouts::default();
    let mut saved = Saved::default();
    let f = |lay: &Layouts, saved: &Saved, last: Option<&str>| {
        family_for(&pads, lay, saved, last, "xbox")
    };
    // no choices: the look of the pad that came last, the fallback when none matches
    assert_eq!(f(&lay, &saved, Some("/p/2")), "playstation");
    assert_eq!(f(&lay, &saved, Some("054c:0ce6@b")), "playstation");
    assert_eq!(f(&lay, &saved, Some("/p/1")), "xbox");
    assert_eq!(f(&lay, &saved, Some("/p/99")), "xbox");
    assert_eq!(f(&lay, &saved, None), "xbox");
    assert_eq!(
        family_for(&pads, &lay, &saved, None, "playstation"),
        "playstation"
    );
    // the Sony pad swaps its buttons, the Xbox one wants the four dots
    lay.global.set_opts(
        "054c:0ce6@b",
        PadOpts {
            nintendo: true,
            deadzone: None,
            ..PadOpts::default()
        },
    );
    saved.pad_mut("045e:028e@a").universal_glyphs = true;
    assert_eq!(f(&lay, &saved, Some("/p/2")), "playstation-swapped");
    assert_eq!(f(&lay, &saved, Some("/p/1")), "universal");
    // nothing pressed yet: the first pad with a choice of its own
    assert_eq!(f(&lay, &saved, None), "universal");
    // an Xbox pad with the Nintendo layout reads "nintendo"
    let mut saved = Saved::default();
    let mut lay = Layouts::default();
    lay.global.set_opts(
        "045e:028e@a",
        PadOpts {
            nintendo: true,
            deadzone: None,
            ..PadOpts::default()
        },
    );
    assert_eq!(f(&lay, &saved, Some("/p/1")), "nintendo");
    assert_eq!(f(&lay, &saved, Some("/p/2")), "playstation");
    saved.pad_mut("054c:0ce6@b").universal_glyphs = true;
    assert_eq!(f(&lay, &saved, Some("/p/2")), "universal");
}

#[test]
fn the_host_family_falls_back_while_nothing_is_known() {
    let h = Host::default();
    assert_eq!(h.family("xbox"), "xbox");
    assert_eq!(h.family("playstation"), "playstation");
    *h.family.borrow_mut() = Family {
        pads: vec![pad(2, "054c:0ce6@b")],
        ..Family::default()
    };
    // a pad with no choice of its own and none pressed: the fallback still decides
    assert_eq!(h.family("xbox"), "xbox");
    h.family.borrow_mut().last = Some("/p/2".into());
    assert_eq!(h.family("xbox"), "playstation");
    // the two-valued glyph set is derived from it
    assert_eq!(
        lco_core::pad_combo::glyph_set_for("playstation-swapped"),
        "xbox"
    );
}

fn calib_env(devnodes: bool) -> (Env, String) {
    let (_, mut e) = demo();
    e.devnodes = devnodes;
    let key = e.pads[0].key.clone();
    (e, key)
}

#[test]
fn without_the_updated_inputplumber_the_sliders_are_off_and_say_why() {
    let (e, key) = calib_env(false);
    let l = rows("pad-zones", &e, &key);
    assert_eq!(l[0].label, CALIB_NEEDS_IP);
    for x in l.iter().filter(|x| x.kind == "slider") {
        assert!(!x.enabled, "{}", x.id);
        assert_eq!(x.help, CALIB_NEEDS_IP);
    }
    assert!(!l.iter().find(|x| x.id == "calib-reset").unwrap().enabled);
    assert_eq!(press("pad-zones", &e, &key, "calib-reset"), Do::Nothing);
    // the Calibration page: its thumbstick rows are off too and say why; Advanced settings and the gyro open still
    let l = rows("pad-calib", &e, &key);
    assert_eq!(l[0].label, CALIB_NEEDS_IP);
    for id in ["calib-left", "calib-right"] {
        let x = l.iter().find(|x| x.id == id).unwrap();
        assert!(!x.enabled, "{id}");
        assert_eq!(x.help, CALIB_NEEDS_IP);
        assert_eq!(press("pad-calib", &e, &key, id), Do::Nothing);
    }
    assert_eq!(
        press("pad-calib", &e, &key, "calib-zones"),
        Do::Go("pad-zones")
    );
    assert_eq!(
        press("pad-calib", &e, &key, "calib-gyro"),
        Do::Go("controllers-gyro")
    );
}

#[test]
fn the_calibration_page_offers_a_thumbstick_the_zones_by_hand_and_the_gyro() {
    let (e, key) = calib_env(true);
    let l = rows("pad-calib", &e, &key);
    assert_eq!(
        ids(&l),
        ["calib-left", "calib-right", "calib-zones", "calib-gyro"]
    );
    assert_eq!(l[0].label, "Left thumbstick");
    assert_eq!(l[0].text, "Recalibrate");
    assert_eq!(l[0].help, CALIB_HELP);
    assert!(l.iter().all(|x| x.enabled));
    assert_eq!(
        press("pad-calib", &e, &key, "calib-left"),
        Do::Calibrate(crate::calib::Stick::Left)
    );
    assert_eq!(
        press("pad-calib", &e, &key, "calib-right"),
        Do::Calibrate(crate::calib::Stick::Right)
    );
    assert_eq!(
        press("pad-calib", &e, &key, "calib-zones"),
        Do::Go("pad-zones")
    );
    // the demo plumber stands for the updated InputPlumber: the rows are on in the trial rig
    let demo_plumber = plumber(true);
    let e2 = read(
        demo_plumber.as_ref(),
        Saved::default(),
        &Layouts::default(),
        joycon::State::default(),
    );
    assert!(e2.devnodes);
    assert!(is_live_page("pad-calib") && is_live_page("pad-zones") && is_live_page("pad-test"));
    assert!(!is_live_page("pad-detail"));
}

/// The warning follows the profile of the pad's slot (its place in the controller order), not the pad's key.
#[test]
fn the_stick_warning_follows_the_profile_of_the_pads_slot() {
    let f = Fake::new(Fake::demo());
    let pads = f.state().unwrap().pads;
    let mut lay = Layouts::default();
    let id = lay
        .profile_new(&lco_desktop::layout::Scope::Global, "Mouse", None)
        .unwrap();
    lay.profile_layout_mut(&lco_desktop::layout::Scope::Global, &id)
        .unwrap()
        .left = StickMode::Mouse { speed_pps: 800 };
    lay.slot_set(
        &lco_desktop::layout::Scope::Global,
        0,
        lco_desktop::layout::SlotRef::Global(id),
    )
    .unwrap();
    let e = read(&f, Saved::default(), &lay, joycon::State::default());
    // the first pad of the order (slot 0) says its left stick is the mouse; the others say nothing
    assert_eq!(e.sticks_away[&pads[0].key], [Some("the mouse"), None]);
    assert_eq!(e.sticks_away.len(), 1);
}

#[test]
fn a_stick_the_usual_layout_makes_the_mouse_or_keys_says_its_sliders_do_not_reach_it() {
    let f = Fake::new(Fake::demo());
    let key = f.state().unwrap().pads[0].key.clone();
    let mut lay = Layouts::default();
    lay.global.pads.insert(
        key.clone(),
        PlayerLayout {
            left: StickMode::Mouse { speed_pps: 800 },
            right: StickMode::Wasd(0.3),
            ..PlayerLayout::default()
        },
    );
    let mut e = read(&f, Saved::default(), &lay, joycon::State::default());
    e.devnodes = true;
    assert_eq!(e.sticks_away[&key], [Some("the mouse"), Some("keys")]);
    // the Calibration page's thumbstick rows say so too
    let c = rows("pad-calib", &e, &key);
    assert!(
        c[0].help.contains("makes this stick the mouse"),
        "{}",
        c[0].help
    );
    assert!(c[1].help.contains("makes this stick keys"), "{}", c[1].help);
    let l = rows("pad-zones", &e, &key);
    let help = |id: &str| l.iter().find(|x| x.id == id).unwrap().help.clone();
    assert!(
        help("zone-l-inner").contains("makes this stick the mouse"),
        "{}",
        help("zone-l-inner")
    );
    assert!(help("zone-l-outer").contains("the mouse"));
    assert!(help("zone-r-inner").contains("makes this stick keys"));
    assert_eq!(help("zone-lt"), "");
    // still on: a game's own layout may keep the stick a stick
    assert!(l.iter().filter(|x| x.kind == "slider").all(|x| x.enabled));
    // a pad whose sticks stay sticks is not listed, and its sliders keep no note
    lay.global.pads.insert(key.clone(), PlayerLayout::default());
    let mut e = read(&f, Saved::default(), &lay, joycon::State::default());
    e.devnodes = true;
    assert!(e.sticks_away.is_empty());
    assert!(
        rows("pad-zones", &e, &key)
            .iter()
            .all(|x| x.help.is_empty() || x.kind != "slider")
    );
    assert_eq!(rows("pad-calib", &e, &key)[0].help, CALIB_HELP);
}

#[test]
fn a_calibration_cut_short_puts_the_zones_back_at_the_next_start() {
    let d = std::env::temp_dir().join(format!("lco-calibrating-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let path = d.join("layouts.json");
    // nothing to do without a file, or without a mark
    assert_eq!(restore_calibrating(&path), Ok(0));
    let before = Deadzone {
        left_inner: 0.12,
        rt_min: 0.2,
        ..Deadzone::default()
    };
    save_cal(&path, "k1", &zoned(before)).unwrap();
    assert_eq!(restore_calibrating(&path), Ok(0));
    // the measuring drops the left stick's zones and marks what they were
    save_calibrating(&path, "k1", Some(zoned(before))).unwrap();
    let mut dropped = before;
    dropped.left_inner = 0.0;
    save_cal(&path, "k1", &zoned(dropped)).unwrap();
    let l = Layouts::load_from(&path);
    assert_eq!(l.global.pad_opts["k1"].deadzone, Some(dropped));
    assert_eq!(l.global.pad_opts["k1"].calibrating, Some(before));
    // the next start puts them back and clears the mark
    assert_eq!(restore_calibrating(&path), Ok(1));
    let l = Layouts::load_from(&path);
    assert_eq!(l.global.pad_opts["k1"].deadzone, Some(before));
    assert_eq!(l.global.pad_opts["k1"].calibrating, None);
    // a pad that had the identity: the mark alone keeps its entry, and the restore removes the entry
    save_cal(&path, "k2", &PadCal::default()).unwrap();
    save_calibrating(&path, "k2", Some(PadCal::default())).unwrap();
    save_cal(&path, "k2", &PadCal::default()).unwrap();
    assert!(Layouts::load_from(&path).global.pad_opts.contains_key("k2"));
    assert_eq!(restore_calibrating(&path), Ok(1));
    assert!(!Layouts::load_from(&path).global.pad_opts.contains_key("k2"));
    // the mark is cleared by hand when the calibration ends properly
    save_calibrating(&path, "k1", Some(PadCal::default())).unwrap();
    save_calibrating(&path, "k1", None).unwrap();
    assert_eq!(restore_calibrating(&path), Ok(0));
    assert_eq!(
        Layouts::load_from(&path).global.pad_opts["k1"].deadzone,
        Some(before)
    );
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_slider_steps_one_percent_inside_its_ends_and_its_gap() {
    let z = Deadzone::default();
    let a = zone_step(z, "zone-l-inner", 1.0).unwrap();
    assert!((a.left_inner - 0.01).abs() < 1e-6);
    assert_eq!(
        zone_step(z, "zone-l-inner", -1.0),
        None,
        "already at the start"
    );
    assert_eq!(
        zone_step(z, "zone-l-outer", 1.0),
        None,
        "already at the end"
    );
    let b = zone_step(z, "zone-l-outer", -1.0).unwrap();
    assert!((b.left_outer - 0.99).abs() < 1e-6);
    // the ends
    let top = Deadzone {
        left_inner: 0.4,
        ..z
    };
    assert_eq!(zone_step(top, "zone-l-inner", 1.0), None);
    let low = Deadzone { lt_min: 0.3, ..z };
    assert_eq!(zone_step(low, "zone-lt", 1.0), None);
    // the outer limit never comes closer than the gap to the inner dead zone
    let near = Deadzone {
        left_inner: 0.4,
        left_outer: 0.6,
        ..z
    };
    assert_eq!(zone_step(near, "zone-l-outer", -1.0), None);
    assert_eq!(zone_step(z, "nonsense", 1.0), None);
    // many steps never leave the ranges
    let mut z = z;
    for _ in 0..80 {
        z = zone_step(z, "zone-r-inner", 1.0).unwrap_or(z);
    }
    assert!((z.right_inner - 0.4).abs() < 1e-6 && z.right_outer >= 0.6);
}

#[test]
fn every_step_is_written_to_the_layouts_file_and_keeps_the_other_options() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("layouts.json");
    Layouts::save_locked_at(&path, |l| {
        l.global.set_opts(
            "k",
            PadOpts {
                nintendo: true,
                deadzone: None,
                ..PadOpts::default()
            },
        );
    })
    .unwrap();
    let mut z = Deadzone::default();
    for _ in 0..3 {
        z = zone_step(z, "zone-l-inner", 1.0).unwrap();
        save_cal(&path, "k", &zoned(z)).unwrap();
        let on_disk = Layouts::load_from(&path);
        let o = on_disk.global.opts_for("k").unwrap();
        assert!(o.nintendo);
        assert_eq!(o.deadzone, Some(z.clamped()));
    }
    // reset: the identity, the Nintendo order stays
    save_cal(&path, "k", &PadCal::default()).unwrap();
    let o = Layouts::load_from(&path)
        .global
        .opts_for("k")
        .cloned()
        .unwrap();
    assert!(o.nintendo && o.deadzone.is_none());
    // nothing left at all: no entry
    save_cal(&path, "k2", &PadCal::default()).unwrap();
    assert!(Layouts::load_from(&path).global.opts_for("k2").is_none());
}

#[test]
fn the_env_reads_the_calibration_of_each_pad() {
    let f = Fake::new(Fake::demo());
    let key = f.state().unwrap().pads[0].key.clone();
    let mut lay = Layouts::default();
    let z = Deadzone {
        rt_min: 0.2,
        ..Deadzone::default()
    };
    lay.global.set_opts(
        &key,
        PadOpts {
            nintendo: false,
            deadzone: Some(z),
            ..PadOpts::default()
        },
    );
    let e = read(&f, Saved::default(), &lay, joycon::State::default());
    assert_eq!(e.zone(&key), z);
    assert_eq!(e.zone("other"), Deadzone::default());
}

#[test]
fn the_cursor_goes_back_to_the_row_that_was_opened() {
    let mut m = RowMemory::default();
    m.left("pads", "pad-open:1");
    m.opened();
    assert_eq!(m.restore(), None);
    m.left("pad-detail", "pad-test");
    m.opened();
    // B from the test page: the detail page stands on the test row
    m.back_to("pad-detail");
    assert_eq!(m.restore(), Some("pad-test"));
    // B again: the list stands on the pad that was opened
    m.back_to("pads");
    assert_eq!(m.restore(), Some("pad-open:1"));
    // opening something new forgets it
    m.opened();
    assert_eq!(m.restore(), None);
    m.left("pads", "pads-adv");
    m.clear();
    m.back_to("pads");
    assert_eq!(m.restore(), None);
}

#[test]
fn a_page_starts_on_the_restored_row_else_the_first_usable_one() {
    let r = |id: &str, kind: &str, on: bool| (id.to_owned(), kind.to_owned(), on);
    let l = vec![
        r("h", "section", true),
        r("a", "info", true),
        r("b", "toggle", false),
        r("c", "button", true),
        r("d", "button", true),
    ];
    assert_eq!(start_row(&l, None), 3);
    assert_eq!(start_row(&l, Some("d")), 4);
    assert_eq!(start_row(&l, Some("gone")), 3);
    // nothing to use: the first that is not a heading
    let off = vec![r("h", "section", true), r("x", "button", false)];
    assert_eq!(start_row(&off, None), 1);
    assert_eq!(start_row(&[], None), 0);
}

#[test]
fn the_page_key_follows_the_page_and_the_pad() {
    assert_eq!(page_key("pads", "k1", false), "pads");
    assert_eq!(page_key("pad-detail", "k1", false), "pad-detail:k1");
    assert_ne!(
        page_key("pad-detail", "k1", false),
        page_key("pad-detail", "k2", false)
    );
    assert_eq!(page_key("pad-test", "k1", false), "pad-test:k1");
    // the first look is awaited: the key changes when it comes
    assert_ne!(page_key("pads", "", true), page_key("pads", "", false));
}

#[test]
fn a_sony_pad_shows_what_it_is_when_nothing_was_saved() {
    let f = Fake::new(Fake::demo());
    // no Sony pad: nothing is selected for it
    assert_eq!(env_of(&f).ps_live, None);
    let mut st = Fake::demo();
    st.pads[0].key = "054c:0ce6@fake0".into();
    let f = Fake::new(st);
    let path = f.state().unwrap().pads[0].path.clone();
    f.set_target_types(&path, &["ds5-edge", "keyboard"]);
    let mut e = env_of(&f);
    assert_eq!(e.ps_live.as_deref(), Some(PS_DS5_EDGE));
    assert_eq!(rows("pads-adv", &e, "")[1].text, "DualSense Edge");
    f.set_target_types(&path, &["xb360"]);
    e = env_of(&f);
    assert_eq!(e.ps_live.as_deref(), Some(PS_OFF));
    // a saved choice wins and the live one is not even read
    let lay = Layouts::default();
    let mut saved = Saved::default();
    saved.ps_global = Some("ds5".into());
    assert_eq!(
        read(&f, saved, &lay, joycon::State::default()).ps_live,
        None
    );
}

#[test]
fn the_playstation_row_needs_inputplumber() {
    let mut e = Env::default();
    e.ip = false;
    let l = rows("pads-adv", &e, "");
    assert!(!l[1].enabled && l[1].help == "Needs InputPlumber running");
    assert_eq!(choose("pads-adv", &e, "pads-ps", 1), None);
    e.ip = true;
    let l = rows("pads-adv", &e, "");
    assert!(l[1].enabled);
    assert_eq!(
        choose("pads-adv", &e, "pads-ps", 1),
        Some(Change::Ps("ds5".into()))
    );
}

#[test]
fn a_game_can_have_xbox_controllers_only_where_that_does_something() {
    let look = |e: Option<&Env>, is_on| {
        let row = as_xbox_row(e, is_on);
        assert!(!row.help.is_empty());
        (row.flag, row.enabled)
    };
    let f = Fake::new(Fake::demo());
    // not known yet
    assert_eq!(look(None, false), (false, true));
    // an InputPlumber that cannot do it: what is on can be turned off
    let old = env_of(&f);
    assert_eq!(look(Some(&old), false), (false, false));
    assert_eq!(look(Some(&old), true), (true, true));
    f.set_changes_types(true);
    let mut e = env_of(&f);
    assert_eq!(look(Some(&e), false), (false, true));
    assert_eq!(look(Some(&e), true), (true, true));
    // they are in every game already, by choice or by InputPlumber itself
    e.saved.ps_global = Some(PS_OFF.into());
    assert_eq!(look(Some(&e), false), (true, false));
    e.saved.ps_global = None;
    e.ps_live = Some(PS_OFF.into());
    assert_eq!(look(Some(&e), false), (true, false));
    e.saved.ps_global = Some(PS_DS5.into());
    assert_eq!(look(Some(&e), false), (false, true));
    e.ip = false;
    assert_eq!(look(Some(&e), false), (false, false));
}

#[test]
fn the_rename_starts_from_what_was_typed_before_not_the_device_name() {
    let (_, mut e) = demo();
    // no custom name: empty, not "Pad A"
    assert_eq!(
        press("pad-detail", &e, &e.pads[0].key.clone(), "pad-name"),
        Do::Name(String::new())
    );
    e.pads[0].custom_name = Some("Couch".into());
    assert_eq!(
        press("pad-detail", &e, &e.pads[0].key.clone(), "pad-name"),
        Do::Name("Couch".into())
    );
    // typing the pad's own short name gives the name back
    let key = e.pads[0].key.clone();
    assert_eq!(named(Some(&e), &key, " Pad A "), "");
    assert_eq!(named(Some(&e), &key, "Other"), "Other");
}

#[test]
fn an_idle_time_that_is_not_a_choice_shows_the_nearest_one() {
    assert_eq!(idle_snap(25), 20);
    assert_eq!(idle_snap(0), 0);
    assert_eq!(idle_snap(15), 15);
    assert_eq!(idle_snap(500), 60);
    // a small value is not turned into Never
    assert_eq!(idle_snap(1), 5);
    assert_eq!(idle_snap(2), 5);
    let (_, mut e) = demo();
    e.saved.idle_minutes = Some(25);
    assert_eq!(rows("pads-adv", &e, "")[0].text, "20 minutes");
}

#[test]
fn the_correction_of_a_stick_is_read_saved_and_put_back_like_the_zones() {
    let d = std::env::temp_dir().join(format!("lco-sticks-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let path = d.join("layouts.json");
    let f = Fake::new(Fake::demo());
    f.set_devnodes(true);
    let e = env_of(&f);
    assert!(!e.corrects, "a stock InputPlumber");
    assert_eq!(calib_help(e.corrects), CALIB_HELP);
    let key = e.pads[0].key.clone();
    assert_eq!(rows("pad-calib", &e, &key)[0].help, CALIB_HELP);
    let before = PadCal {
        zones: Deadzone {
            left_inner: 0.05,
            ..Deadzone::default()
        },
        sticks: StickCals {
            left: Some(StickCal {
                center_x: 0.08,
                right: 0.76,
                ..StickCal::default()
            }),
            right: None,
        },
    };
    save_cal(&path, &key, &before).unwrap();
    f.set_features(lco_desktop::layout_profile::LcoFeatures::ALL);
    let read_now = || {
        read(
            &f,
            Saved::default(),
            &Layouts::load_from(&path),
            joycon::State::default(),
        )
    };
    let mut e = read_now();
    assert!(e.corrects);
    assert_eq!(e.cal(&key), before);
    assert_eq!(e.cal("other"), PadCal::default());
    assert_eq!(rows("pad-calib", &e, &key)[0].help, CALIB_HELP_CORRECTS);
    let reset = |e: &Env| rows("pad-zones", e, &key).pop().unwrap();
    assert_eq!(reset(&e).id, "calib-reset");
    assert!(reset(&e).help.contains("correction"));
    // the measuring drops it, marks what it was, and a start after a crash puts both back
    save_calibrating(&path, &key, Some(before)).unwrap();
    save_cal(&path, &key, &before.dropped(crate::calib::Stick::Left)).unwrap();
    assert_eq!(read_now().cal(&key), PadCal::default());
    assert_eq!(restore_calibrating(&path), Ok(1));
    assert_eq!(read_now().cal(&key), before);
    assert_eq!(restore_calibrating(&path), Ok(0));
    // a reset: nothing is left, on the page or in the file
    save_cal(&path, &key, &PadCal::default()).unwrap();
    assert!(Layouts::load_from(&path).global.pad_opts.is_empty());
    e.set_cal(&key, PadCal::default());
    assert!(e.zones.is_empty() && e.sticks.is_empty());
    assert!(reset(&e).help.is_empty());
    e.set_cal(&key, before);
    assert_eq!(e.cal(&key), before);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_steam_input_fix_has_a_switch_where_it_is_installed() {
    let (_, mut e) = demo();
    let has = |e: &Env| {
        rows("pads-adv", e, "")
            .into_iter()
            .find(|r| r.id == "pads-steam-fix")
    };
    assert!(has(&e).is_none(), "it is not on this PC");
    assert!(flag("pads-adv", &e, "", "pads-steam-fix", true).is_none());
    e.steam_fix = Some(false);
    assert!(!has(&e).unwrap().flag);
    let c = flag("pads-adv", &e, "", "pads-steam-fix", true).unwrap();
    assert_eq!(c, Change::SteamFix(true));
    // the page shows it at once, and nothing of it goes into controllers.json
    let saved = e.saved.clone();
    preview(&mut e, &c);
    assert!(has(&e).unwrap().flag);
    assert_eq!(e.saved, saved);
}
