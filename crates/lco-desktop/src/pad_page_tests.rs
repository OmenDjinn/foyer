use super::*;
use crate::inputplumber::Fake;

fn pad(n: &str, on: bool, wireless: bool) -> Pad {
    Pad {
        path: format!("/p/{n}"),
        name: format!("Pad {n}"),
        key: format!("k{n}"),
        on,
        wireless,
        rumble: true,
        ..Pad::default()
    }
}

fn page(pads: Vec<Pad>) -> PadPage {
    let mut p = PadPage::new();
    p.apply(Ok(State {
        managing: true,
        pads,
    }));
    p
}

#[test]
fn rows_fill_four_slots_then_the_ignored_pads() {
    let p = page(vec![
        pad("a", true, false),
        pad("b", true, true),
        pad("c", false, false),
    ]);
    let r = p.rows();
    assert_eq!(r.len(), 5);
    assert_eq!(r[0].detail, "Player 1");
    assert!(!r[0].up && r[0].down);
    assert!(r[1].up && !r[1].down);
    assert_eq!((r[2].id.as_str(), r[2].label.as_str()), ("slot-3", "None"));
    assert!(!r[2].pad && !r[2].enabled);
    assert_eq!(r[4].id, "/p/c");
    assert!(r[4].off && r[4].detail == "Ignored" && r[4].slot == 0);
}

#[test]
fn more_than_four_pads_get_more_slots() {
    let pads = (0..5).map(|i| pad(&i.to_string(), true, false)).collect();
    assert_eq!(page(pads).rows().len(), 5);
}

#[test]
fn names_are_display_names() {
    let mut a = pad("a", true, false);
    a.name = "Sony Interactive Entertainment DualSense Wireless Controller".into();
    let mut b = pad("b", true, false);
    b.custom_name = Some("Couch".into());
    let p = page(vec![a, b]);
    assert_eq!(p.rows()[0].label, "DualSense");
    assert_eq!(p.rows()[1].label, "Couch");
}

#[test]
fn the_light_follows_the_vendor() {
    let mut a = pad("a", true, false);
    a.key = "054c:0ce6@x".into();
    let p = page(vec![a, pad("b", true, false)]);
    assert_eq!(p.rows()[0].family, "playstation");
    assert_eq!(p.rows()[1].family, "xbox");
}

#[test]
fn unreachable_and_status() {
    let mut p = PadPage::new();
    assert_eq!(p.status(), LOOKING);
    assert!(p.rows().is_empty());
    p.apply(Err("no".into()));
    assert!(p.unreachable);
    assert_eq!(p.rows()[0].label, OFF_ROW);
    assert!(!p.rows()[0].enabled);
    assert_eq!(p.status(), OFF_ROW);
    p.apply(Ok(State {
        managing: false,
        pads: vec![pad("a", true, false)],
    }));
    assert_eq!(p.status(), NOT_RUNNING);
    p.apply(Err("later failure".into()));
    assert!(p.state.is_some(), "a failed read keeps the last state");
    assert_eq!(p.status(), NOT_RUNNING, "one failed read changes nothing");
    p.apply(Err("again".into()));
    assert!(
        p.unreachable,
        "two failed reads in a row: it does not answer"
    );
    assert_eq!(p.status(), OFF_ROW);
    assert_eq!(p.rows()[0].label, OFF_ROW);
    assert!(p.state.is_some(), "the old state is still kept");
    p.apply(Ok(State {
        managing: true,
        pads: vec![],
    }));
    assert_eq!(p.status(), NO_PADS);
    assert!(p.rows().is_empty());
}

#[test]
fn a_press_on_the_row_turns_a_pad_on_or_off_but_not_the_last_one() {
    let p = page(vec![
        pad("a", true, false),
        pad("b", true, false),
        pad("c", false, false),
    ]);
    assert_eq!(
        p.press(Act::Accept, 1, CELL_ROW),
        Do::Run(Job::On("/p/b".into(), false), "/p/b".into())
    );
    assert_eq!(
        p.press(Act::Accept, 4, CELL_ROW),
        Do::Run(Job::On("/p/c".into(), true), "/p/c".into())
    );
    assert_eq!(p.press(Act::Accept, 2, CELL_ROW), Do::Nothing);
    let one = page(vec![pad("a", true, false), pad("c", false, false)]);
    assert_eq!(one.press(Act::Accept, 0, CELL_ROW), Do::Refuse(LAST_ON));
}

#[test]
fn lb_rb_move_and_the_cells_do_the_same() {
    let p = page(vec![
        pad("a", true, false),
        pad("b", true, false),
        pad("c", true, false),
    ]);
    let order = |v: &[&str]| Job::Order(v.iter().map(|s| s.to_string()).collect());
    assert_eq!(
        p.press(Act::Rb, 0, CELL_ROW),
        Do::Run(order(&["/p/b", "/p/a", "/p/c"]), "/p/a".into())
    );
    assert_eq!(p.press(Act::Lb, 0, CELL_ROW), Do::Nothing);
    assert_eq!(p.press(Act::Rb, 2, CELL_ROW), Do::Nothing);
    assert_eq!(
        p.press(Act::Accept, 1, CELL_UP),
        Do::Run(order(&["/p/b", "/p/a", "/p/c"]), "/p/b".into())
    );
    assert_eq!(
        p.press(Act::Accept, 1, CELL_DOWN),
        Do::Run(order(&["/p/a", "/p/c", "/p/b"]), "/p/b".into())
    );
    // a greyed cell does nothing
    assert_eq!(p.press(Act::Accept, 0, CELL_UP), Do::Nothing);
}

#[test]
fn the_identify_cell_still_identifies_and_x_turns_bluetooth_pads_off() {
    let mut silent = pad("b", true, false);
    silent.rumble = false;
    let p = page(vec![pad("a", true, true), silent, pad("c", false, true)]);
    assert_eq!(
        p.press(Act::Identify, 0, CELL_ROW),
        Do::Run(Job::Identify("/p/a".into()), "/p/a".into())
    );
    assert_eq!(p.press(Act::Identify, 1, CELL_ROW), Do::Nothing);
    assert_eq!(
        p.press(Act::Accept, 0, CELL_IDENT),
        Do::Run(Job::Identify("/p/a".into()), "/p/a".into())
    );
    assert_eq!(
        p.press(Act::X, 0, CELL_ROW),
        Do::Run(Job::Off("/p/a".into()), "/p/a".into())
    );
    // a USB pad has no off command: it says so; an empty slot does nothing
    assert_eq!(p.press(Act::X, 1, CELL_ROW), Do::Refuse(NO_OFF));
    assert_eq!(p.press(Act::X, 2, CELL_ROW), Do::Nothing);
    assert_eq!(
        p.press(Act::X, 4, CELL_ROW),
        Do::Run(Job::Off("/p/c".into()), "/p/c".into())
    );
    let last = page(vec![pad("a", true, true)]);
    assert_eq!(last.press(Act::X, 0, CELL_ROW), Do::Refuse(LAST_ON));
}

#[test]
fn b_leaves_even_with_no_rows() {
    let p = PadPage::new();
    assert_eq!(p.press(Act::Back, 0, CELL_ROW), Do::Back);
    assert_eq!(p.press(Act::Accept, 0, CELL_ROW), Do::Nothing);
    let q = page(vec![pad("a", true, false)]);
    assert_eq!(q.press(Act::Back, 0, CELL_ROW), Do::Back);
}

#[test]
fn cells_step_over_the_greyed_ones() {
    let p = page(vec![pad("a", true, false), pad("b", true, false)]);
    // row 0: down and identify live, up greyed
    assert_eq!(p.step_cell(0, CELL_ROW, true), CELL_DOWN);
    assert_eq!(p.step_cell(0, CELL_DOWN, true), CELL_IDENT);
    assert_eq!(p.step_cell(0, CELL_IDENT, true), CELL_IDENT);
    assert_eq!(p.step_cell(0, CELL_IDENT, false), CELL_DOWN);
    assert_eq!(p.step_cell(0, CELL_DOWN, false), CELL_ROW);
    // an empty slot has the row only
    assert_eq!(p.cell_at(2, CELL_IDENT), CELL_ROW);
    assert_eq!(p.cell_at(0, CELL_UP), CELL_UP);
}

#[test]
fn the_legend_follows_the_row() {
    let p = page(vec![pad("a", true, true), pad("c", false, false)]);
    let keys = |i| p.legend(i).iter().map(|k| k.0).collect::<Vec<_>>();
    assert_eq!(keys(0), ["a", "pages", "y", "x", "start", "b"]);
    // a pad that is ignored has no player slot, so no profile menu
    assert_eq!(keys(4), ["a", "start", "b"]);
    assert_eq!(
        PadPage::new().legend(0),
        [("start", "Settings".to_string()), ("b", "Back".to_string())]
    );
}

#[test]
fn a_says_ignore_for_a_pad_that_is_used_and_use_for_one_that_is_not() {
    let p = page(vec![pad("a", true, true), pad("c", false, false)]);
    let a = |i| p.legend(i).into_iter().find(|k| k.0 == "a").map(|k| k.1);
    assert_eq!(a(0).as_deref(), Some("Ignore"));
    assert_eq!(a(4).as_deref(), Some("Use"));
    assert_eq!(p.rows()[4].detail, "Ignored");
    // an empty slot: A does nothing, so no entry; Y still opens the slot's profile menu
    assert_eq!(a(2), None);
    assert_eq!(p.press(Act::Accept, 2, CELL_ROW), Do::Nothing);
    let keys: Vec<_> = p.legend(2).iter().map(|k| k.0).collect();
    assert_eq!(keys, ["y", "start", "b"]);
}

#[test]
fn the_hint_follows_the_row() {
    let p = page(vec![pad("a", true, true), pad("b", true, false)]);
    assert_eq!(
        p.hint(0),
        "A Ignore \u{b7} LB/RB Move \u{b7} Y Profile \u{b7} X Turn off \u{b7} START Settings \u{b7} B Back"
    );
    assert!(!p.hint(1).contains("X Turn off"));
    assert!(p.hint(1).starts_with("A Ignore"));
    assert_eq!(p.hint(2), "Y Profile \u{b7} START Settings \u{b7} B Back");
    assert_eq!(PadPage::new().hint(0), "START Settings \u{b7} B Back");
    let off = page(vec![pad("a", true, false), pad("c", false, true)]);
    assert_eq!(
        off.hint(4),
        "A Use \u{b7} X Turn off \u{b7} START Settings \u{b7} B Back"
    );
}

#[test]
fn the_no_off_note_is_one_short_line() {
    assert_eq!(NO_OFF.len(), 37);
    assert!(NO_OFF.len() <= 44);
    // both halves: why, and what to do
    assert!(NO_OFF.contains("No off command") && NO_OFF.contains("Hold its Home button"));
}

#[test]
fn a_job_runs_and_reads_the_state_after() {
    let f = Fake::new(Fake::demo());
    let s = f.state().unwrap();
    let (a, b) = (s.pads[0].path.clone(), s.pads[1].path.clone());
    let after = run(&f, &Job::Order(vec![b.clone(), a.clone()]), &|_| {}).unwrap();
    assert_eq!(after.pads[0].path, b);
    let after = run(&f, &Job::On(a.clone(), false), &|_| {}).unwrap();
    assert!(!after.pads.iter().find(|p| p.path == a).unwrap().on);
    assert!(run(&f, &Job::Off(b), &|_| {}).is_err(), "a wired pad");
    assert!(run(&f, &Job::Identify(a), &|_| {}).is_ok());
    assert_eq!(run(&f, &Job::State, &|_| {}).unwrap().pads.len(), 2);
}

#[test]
fn an_order_waits_only_for_an_inputplumber_that_recreates_the_pads() {
    let a = "/p/a".to_owned();
    let b = "/p/b".to_owned();
    let f = Fake::new(State {
        managing: true,
        pads: vec![pad("a", true, false), pad("b", true, false)],
    });
    let waited = std::cell::Cell::new(Duration::ZERO);
    let settle = |d: Duration| waited.set(waited.get() + d);
    // stock InputPlumber: the virtual pads come back a while after the order write
    run(&f, &Job::Order(vec![b.clone(), a.clone()]), &settle).unwrap();
    assert_eq!(waited.get(), Duration::from_millis(1200));
    // one that swaps slots in place has the order when the write returns
    f.set_orders_in_place(true);
    waited.set(Duration::ZERO);
    let after = run(&f, &Job::Order(vec![a.clone(), b.clone()]), &settle).unwrap();
    assert_eq!(waited.get(), Duration::ZERO);
    assert_eq!(after.pads[0].path, a);
}

#[test]
fn a_switch_on_waits_only_for_an_inputplumber_that_recreates_the_pads() {
    let a = "/p/a".to_owned();
    let f = Fake::new(State {
        managing: true,
        pads: vec![pad("a", false, false), pad("b", true, false)],
    });
    let waited = std::cell::Cell::new(Duration::ZERO);
    let settle = |d: Duration| waited.set(waited.get() + d);
    run(&f, &Job::On(a.clone(), true), &settle).unwrap();
    assert_eq!(waited.get(), Duration::from_millis(1200));
    // one that swaps slots in place: `set_on` has waited for the pad already
    f.set_orders_in_place(true);
    waited.set(Duration::ZERO);
    let after = run(&f, &Job::On(a.clone(), true), &settle).unwrap();
    assert_eq!(waited.get(), Duration::ZERO);
    assert!(after.pads.iter().any(|p| p.path == a && p.on));
    // switching off waits as before
    assert_eq!(settle_for(&f, &Job::On(a.clone(), false)), 1200);
    assert_eq!(settle_for(&f, &Job::Off(a)), 600);
}

#[test]
fn with_order_puts_the_pads_in_the_new_order_and_keeps_the_rest() {
    let s = State {
        managing: true,
        pads: vec![
            pad("a", true, false),
            pad("b", true, false),
            pad("c", false, true),
        ],
    };
    let mut page = PadPage::new();
    page.apply(Ok(s.clone()));
    let order = page.moved("/p/b", false).unwrap();
    let now = with_order(&s, &order);
    let paths: Vec<&str> = now.pads.iter().map(|p| p.path.as_str()).collect();
    assert_eq!(paths, ["/p/b", "/p/a", "/p/c"]);
    assert!(now.managing);
    // what the fake answers to the same order
    let f = Fake::new(s);
    assert_eq!(run(&f, &Job::Order(order), &|_| {}).unwrap(), now);
}

#[test]
fn a_failed_job_still_reads_the_state_and_says_why() {
    let f = Fake::new(State {
        managing: true,
        pads: vec![pad("a", true, false)],
    });
    let n = run_noted(&f, &Job::On("/p/nope".into(), false), &|_| {});
    assert!(n.state.is_ok(), "the state is read anyway");
    assert!(n.failed.is_some(), "a gone pad is the job's error");
    assert_eq!(n.said, None, "only a turn-off has something to say");
    assert!(run(&f, &Job::On("/p/nope".into(), false), &|_| {}).is_err());
    let n = run_noted(&f, &Job::State, &|_| {});
    assert!(n.state.is_ok() && n.failed.is_none() && n.said.is_none());
}

#[test]
fn a_turn_off_carries_its_text_out() {
    // a Switch 1 Joy-Con (R) has an off command, an Xbox pad has none
    let mut joy = pad("a", true, true);
    joy.key = "057e:2007@70:48:f7:00:00:02".into();
    joy.custom_name = Some("Sam's right".into());
    let mut xbox = pad("b", true, true);
    xbox.key = "045e:0b13@aa:bb:cc:dd:ee:ff".into();
    let (a, b) = (joy.path.clone(), xbox.path.clone());
    let f = Fake::new(State {
        managing: true,
        pads: vec![joy, xbox],
    });
    let n = run_noted(&f, &Job::Off(a), &|_| {});
    assert_eq!(n.failed, None);
    assert_eq!(n.said.as_deref(), Some("Sam's right turned off"));
    assert_eq!(n.said_short.as_deref(), Some("Sam's right turned off"));
    assert_eq!(
        n.state.unwrap().pads.len(),
        1,
        "the pad is gone from the state"
    );
    let n = run_noted(&f, &Job::Off(b.clone()), &|_| {});
    let said = n.said.unwrap();
    assert!(
        said.ends_with("disconnected (it has no off command)"),
        "{said}"
    );
    // the pad is gone now: the error is the text, and the job failed
    let n = run_noted(&f, &Job::Off(b.clone()), &|_| {});
    assert_eq!(
        n.said.as_deref(),
        Some("Could not turn it off: that controller is gone")
    );
    assert!(n.failed.is_some());
    let (state, said) = n.into_answer();
    assert!(state.is_err(), "run() keeps answering with the error");
    assert!(said.is_some());
}

#[test]
fn the_short_text_fits_the_overlay_footer() {
    use crate::inputplumber::OffHow;
    // the footer shows about 43 characters at the overlay's size; a name like "Joy-Con (R)" must
    // keep the part that matters (the failure) inside them
    for how in [OffHow::Command, OffHow::LinkOnly, OffHow::CommandFailed] {
        let t = crate::pad_actions::off_short("Joy-Con (R)", how);
        assert!(t.chars().count() <= 43, "{t}");
        assert!(t.starts_with("Joy-Con (R)"));
    }
    assert!(
        crate::pad_actions::off_short("Joy-Con (R)", OffHow::CommandFailed)
            .ends_with("may stay on")
    );
}

#[test]
fn y_opens_the_profiles_of_the_slot() {
    let p = page(vec![pad("a", true, false), pad("b", true, false)]);
    // Player 1 is table slot 0; an empty slot has a menu too
    assert_eq!(p.press(Act::Y, 0, CELL_ROW), Do::Profiles(0));
    assert_eq!(p.press(Act::Y, 1, CELL_ROW), Do::Profiles(1));
    assert_eq!(p.press(Act::Y, 2, CELL_ROW), Do::Profiles(2));
    // the cell the cursor is on does not matter for the key
    assert_eq!(p.press(Act::Y, 0, CELL_IDENT), Do::Profiles(0));
    // a pad that is ignored sits in no slot
    let q = page(vec![pad("a", true, false), pad("c", false, false)]);
    assert_eq!(q.press(Act::Y, 4, CELL_ROW), Do::Nothing);
    // nothing read yet
    assert_eq!(PadPage::new().press(Act::Y, 0, CELL_ROW), Do::Nothing);
}

#[test]
fn the_identify_cell_still_identifies() {
    let p = page(vec![pad("a", true, true)]);
    assert!(p.has_cell(0, CELL_IDENT));
    assert_eq!(
        p.press(Act::Accept, 0, CELL_IDENT),
        Do::Run(Job::Identify("/p/a".into()), "/p/a".into())
    );
    assert_ne!(
        p.press(Act::Y, 0, CELL_IDENT),
        p.press(Act::Accept, 0, CELL_IDENT)
    );
}

#[test]
fn slot_rows_show_their_profile() {
    let mut p = page(vec![pad("a", true, false), pad("c", false, false)]);
    assert!(p.rows().iter().all(|r| r.profile.is_empty()));
    p.set_profiles(vec!["Default".into(), "Racing".into()]);
    let r = p.rows();
    assert_eq!(r[0].profile, "Default");
    assert_eq!(r[1].profile, "Racing", "an empty slot shows one too");
    assert_eq!(r[2].profile, "", "no text given for slot 3");
    assert_eq!(r[4].profile, "", "an ignored pad has no slot");
    assert!(r.iter().all(|r| !r.checked));
    // the profile text survives a state refresh
    p.apply(Ok(State {
        managing: true,
        pads: vec![pad("a", true, false)],
    }));
    assert_eq!(p.rows()[0].profile, "Default");
}

#[test]
fn a_controller_row_says_which_controller_it_is_and_how_it_is_connected() {
    let mut a = pad("a", true, true);
    a.key = "054c:0ce6@x".into();
    let mut b = pad("b", true, false);
    b.key = "054c:09cc@y".into();
    let p = page(vec![a, b, pad("c", false, false)]);
    let got: Vec<(&str, &str)> = p
        .rows()
        .iter()
        .map(|r| (r.model.as_str(), r.link.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            ("dualsense", "Bluetooth"),
            ("ds4", "USB"),
            ("", ""),
            ("", ""),
            ("xbox", "USB"),
        ]
    );
    // the pages of one player's layouts have that player's controller, those of an empty slot none
    let l = crate::layout::Layouts::default();
    let of = |slot| {
        of_player(
            crate::profile_rows::profile_rows(&l, None, slot),
            p.rows(),
            slot,
        )
    };
    assert!(of(1).iter().all(|r| r.model == "ds4" && !r.pad));
    assert!(of(2).iter().all(|r| r.model.is_empty()));
}

#[test]
fn a_controller_row_has_the_battery_of_its_pad() {
    use crate::pad_battery::{Battery, PadSeen};
    let mut p = page(vec![pad("a", true, true), pad("c", false, false)]);
    assert!(p.rows().iter().all(|r| r.battery.is_none()));
    p.set_batteries(&[PadSeen {
        key: "kc".into(),
        node: String::new(),
        name: "C".into(),
        battery: Some(Battery::at(40)),
        model: "xbox".into(),
        last: false,
    }]);
    let r = p.rows();
    assert_eq!(r[0].battery, None, "not known for this one");
    assert_eq!(
        r[4].battery,
        Some(Battery::at(40)),
        "an ignored pad has one"
    );
    assert!(r[1..4].iter().all(|r| r.battery.is_none()));
    // it survives a state refresh
    p.apply(Ok(State {
        managing: true,
        pads: vec![pad("c", true, false)],
    }));
    assert_eq!(p.rows()[0].battery, Some(Battery::at(40)));
}

#[test]
fn a_player_whose_controller_is_gone_can_only_be_moved() {
    use crate::pad_battery::{Battery, PadSeen};
    let gone = Pad {
        rumble: false,
        empty: true,
        ..pad("a", true, false)
    };
    let mut p = page(vec![gone, pad("b", true, true)]);
    // the battery list is from before it left
    p.set_batteries(&[PadSeen {
        key: "ka".into(),
        node: String::new(),
        name: "A".into(),
        battery: Some(Battery::at(40)),
        model: "xbox".into(),
        last: false,
    }]);
    let row = &p.rows()[0];
    assert_eq!((row.label.as_str(), row.slot), ("Pad a", 1));
    assert_eq!(row.link, "Not connected");
    assert!(row.pad && row.off && row.down);
    assert_eq!(row.battery, None);

    for act in [Act::Accept, Act::X, Act::Identify] {
        assert_eq!(p.press(act, 0, CELL_ROW), Do::Nothing, "{act:?}");
    }
    let order = Job::Order(vec!["/p/b".into(), "/p/a".into()]);
    assert_eq!(p.press(Act::Rb, 0, CELL_ROW), Do::Run(order, "/p/a".into()));
    let keys: Vec<&str> = p.legend(0).iter().map(|(k, _)| *k).collect();
    assert_eq!(keys, ["pages", "y", "start", "b"]);

    // the one that is there is the last one
    assert_eq!(p.press(Act::Accept, 1, CELL_ROW), Do::Refuse(LAST_ON));
    assert_eq!(p.press(Act::X, 1, CELL_ROW), Do::Refuse(LAST_ON));
}

#[test]
fn turning_a_pad_off_here_makes_its_going_no_news() {
    let f = Fake::new(State {
        managing: true,
        pads: vec![Pad {
            key: "off-test".into(),
            ..pad("a", true, true)
        }],
    });
    assert!(!crate::pad_battery::was_turned_off("off-test"));
    let n = run_noted(&f, &Job::Off("/p/a".into()), &|_| {});
    assert!(n.failed.is_none());
    assert!(crate::pad_battery::was_turned_off("off-test"));
}
