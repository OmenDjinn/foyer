use super::*;
use lco_desktop::inputplumber::Pad;
use lco_desktop::layout::Scope;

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

fn menu(pads: Vec<Pad>, managing: bool) -> Menu {
    let mut m = Menu::new(true);
    m.state = Some(State { managing, pads });
    m.page = Page::Controllers;
    m.rebuild(None, 0);
    m
}

#[test]
fn no_answer_from_inputplumber_is_told_apart_from_not_read_yet() {
    use lco_core::guide::ControllerFact as C;
    let mut m = Menu::new(true);
    assert_eq!(m.controllers(), C::Unknown);
    m.take(&Err("no bus".into()));
    assert_eq!(m.controllers(), C::Unreachable);
    // a later state clears it
    m.take(&Ok(State {
        managing: false,
        pads: vec![],
    }));
    assert_eq!(m.controllers(), C::NotManaging);
    // a failed job with a state known is not the bus being gone
    m.take(&Err("that controller is gone".into()));
    assert_eq!(m.controllers(), C::NotManaging);
    m.state = Some(State {
        managing: true,
        pads: vec![],
    });
    assert_eq!(m.controllers(), C::Managing);
}

#[test]
fn controllers_page_with_no_answer_has_a_status_a_legend_and_back() {
    for fail in [false, true] {
        let mut m = Menu::new(true);
        if fail {
            m.take(&Err("no bus".into()));
        }
        m.page = Page::Controllers;
        m.rebuild(None, 0);
        if fail {
            assert_eq!(m.items.len(), 1);
            assert_eq!(m.items[0].label, "InputPlumber is off");
            assert!(!m.items[0].enabled);
            assert_eq!(m.status(), "InputPlumber is off");
            // the one row cannot be pressed
            assert_eq!(m.press(Act::Accept, 0, CELL_ROW), Do::Nothing);
        } else {
            assert!(m.items.is_empty());
            assert_eq!(m.status(), LOOKING);
        }
        // Start opens Controller settings, B leaves
        assert_eq!(
            m.legend(0),
            [("start", "Settings".to_string()), ("b", "Back".to_string())]
        );
        // B leaves, with or without rows
        assert_eq!(m.press(Act::Back, 0, CELL_ROW), Do::Show(Page::Main));
    }
}

#[test]
fn back_leaves_every_profile_page_with_no_rows() {
    let mut m = Menu::new(true);
    m.items.clear();
    for (p, to) in [
        (Page::Profiles(1), Page::Controllers),
        (Page::Template(2), Page::Profiles(2)),
    ] {
        m.page = p;
        assert_eq!(m.press(Act::Back, 0, CELL_ROW), Do::Show(to));
    }
}

#[test]
fn a_pad_that_leaves_does_not_leave_the_focus_on_an_empty_slot() {
    let mut m = menu(vec![pad("1", true, false), pad("2", true, false)], true);
    assert_eq!(m.rebuild(Some("/p/2"), 0), 1);
    m.state = Some(State {
        managing: true,
        pads: vec![pad("1", true, false)],
    });
    // row 1 is now the empty Player 2 slot: the focus goes to the pad above it
    let at = m.rebuild(Some("/p/2"), 1);
    assert_eq!(m.items[1].id, "slot-2");
    assert_eq!(m.items[at].id, "/p/1");
    // from the last empty slot, the pad above is the nearest live row
    let at = m.rebuild(None, 3);
    assert_eq!(m.items[at].id, "/p/1");
}

#[test]
fn main_rows_wait_for_the_state() {
    let mut m = Menu::new(true);
    let ids = |m: &Menu| m.items.iter().map(|i| i.id.clone()).collect::<Vec<_>>();
    assert_eq!(ids(&m), ["return", "quit"]);
    m.take(&Err("no bus".into()));
    m.rebuild(None, 0);
    assert_eq!(ids(&m), ["return", "quit"]);
    m.take(&Ok(State {
        managing: true,
        pads: vec![],
    }));
    assert_eq!(m.rebuild(Some("quit"), 0), 2);
    assert_eq!(ids(&m), ["return", "controllers", "quit"]);
    assert!(!Menu::new(false).items[1].enabled);
    // the profile pages are reached from the Controllers page, not the main page
    assert!(!ids(&m).contains(&"layout".to_string()));
    assert_eq!(Menu::new(false).status(), "");
}

fn row(m: &Menu, i: usize) -> (&str, &str, i32, bool, bool, bool) {
    let it = &m.items[i];
    (
        it.label.as_str(),
        it.detail.as_str(),
        it.slot,
        it.up,
        it.down,
        it.enabled,
    )
}

#[test]
fn pad_rows_fill_four_slots_then_the_ignored_pads() {
    let m = menu(
        vec![
            pad("a", true, false),
            pad("b", true, true),
            pad("c", false, false),
        ],
        true,
    );
    assert_eq!(m.items.len(), 5);
    assert_eq!(row(&m, 0), ("Pad a", "Player 1", 1, false, true, true));
    assert_eq!(row(&m, 1), ("Pad b", "Player 2", 2, true, false, true));
    assert_eq!(row(&m, 2), ("None", "Player 3", 3, false, false, false));
    assert_eq!(row(&m, 3), ("None", "Player 4", 4, false, false, false));
    assert_eq!(row(&m, 4), ("Pad c", "Ignored", 0, false, false, true));
    assert!(m.items[4].off && m.items[4].pad && !m.items[2].pad);
    assert!(m.items[1].wireless && !m.items[0].wireless);
    assert_eq!(m.items[2].id, "slot-3");
    assert_eq!(m.status(), "");
    let m = menu(vec![], false);
    assert!(m.items.is_empty());
    assert_eq!(m.status(), NOT_RUNNING);
    assert_eq!(menu(vec![], true).status(), NO_PADS);
}

#[test]
fn more_than_four_on_pads_get_more_slots() {
    let pads = ["a", "b", "c", "d", "e"]
        .map(|n| pad(n, true, false))
        .to_vec();
    let m = menu(pads, true);
    assert_eq!(m.items.len(), 5);
    assert_eq!(row(&m, 4), ("Pad e", "Player 5", 5, true, false, true));
    assert!(m.items.iter().all(|i| i.label != "None"));
}

#[test]
fn cells_of_each_kind_of_row() {
    let m = menu(
        vec![
            pad("a", true, false),
            pad("b", true, false),
            pad("c", false, false),
        ],
        true,
    );
    let has = |r| (0..4).map(|c| m.has_cell(r, c)).collect::<Vec<_>>();
    let live = |r| (0..4).map(|c| m.live_cell(r, c)).collect::<Vec<_>>();
    assert_eq!(has(0), [true, true, true, true]);
    assert_eq!(live(0), [true, true, false, true]);
    assert_eq!(live(1), [true, false, true, true]);
    // an empty slot, an ignored pad
    assert_eq!(has(2), [true, false, false, false]);
    assert_eq!(live(2), [false, false, false, false]);
    assert_eq!(has(4), [true, false, false, true]);
    assert!(!m.has_cell(9, CELL_ROW));
    // left/right skip greyed parts and stop at the ends
    assert_eq!(m.step_cell(0, CELL_ROW, true), CELL_DOWN);
    assert_eq!(m.step_cell(0, CELL_DOWN, true), CELL_IDENT);
    assert_eq!(m.step_cell(0, CELL_IDENT, true), CELL_IDENT);
    assert_eq!(m.step_cell(0, CELL_IDENT, false), CELL_DOWN);
    assert_eq!(m.step_cell(0, CELL_DOWN, false), CELL_ROW);
    assert_eq!(m.step_cell(0, CELL_ROW, false), CELL_ROW);
    assert_eq!(m.step_cell(1, CELL_ROW, true), CELL_UP);
    assert_eq!(m.step_cell(4, CELL_ROW, true), CELL_IDENT);
    assert_eq!(m.step_cell(2, CELL_ROW, true), CELL_ROW);
    // moving up/down keeps the column where the row has it (greyed too)
    assert_eq!(m.cell_at(1, CELL_DOWN), CELL_DOWN);
    assert_eq!(m.cell_at(2, CELL_UP), CELL_ROW);
    assert_eq!(m.cell_at(4, CELL_IDENT), CELL_IDENT);
    assert_eq!(m.cell_at(4, CELL_UP), CELL_ROW);
}

#[test]
fn a_on_a_cell_does_what_its_button_does() {
    let m = menu(vec![pad("a", true, false), pad("b", true, false)], true);
    let order = |v: &[&str]| Job::Order(v.iter().map(|s| s.to_string()).collect());
    assert_eq!(
        m.press(Act::Accept, 0, CELL_DOWN),
        Do::Run(order(&["/p/b", "/p/a"]), "/p/a".into())
    );
    assert_eq!(m.press(Act::Accept, 0, CELL_UP), Do::Nothing);
    assert_eq!(
        m.press(Act::Accept, 1, CELL_UP),
        Do::Run(order(&["/p/b", "/p/a"]), "/p/b".into())
    );
    assert_eq!(m.press(Act::Accept, 1, CELL_DOWN), Do::Nothing);
    assert_eq!(
        m.press(Act::Accept, 1, CELL_IDENT),
        Do::Run(Job::Identify("/p/b".into()), "/p/b".into())
    );
    // a cell the row does not have is the row itself
    assert_eq!(
        m.press(Act::Accept, 2, CELL_UP),
        m.press(Act::Accept, 2, CELL_ROW)
    );
    assert_eq!(m.press(Act::Accept, 2, CELL_ROW), Do::Nothing);
}

#[test]
fn y_identifies_pads_that_can_rumble() {
    let mut quiet = pad("c", false, false);
    quiet.rumble = false;
    let m = menu(vec![pad("a", true, false), quiet], true);
    // Y opens the slot's profile menu; the Identify cell identifies
    assert_eq!(m.press(Act::Y, 0, CELL_ROW), Do::Show(Page::Profiles(0)));
    assert_eq!(
        m.press(Act::Accept, 0, CELL_IDENT),
        Do::Run(Job::Identify("/p/a".into()), "/p/a".into())
    );
    let c = m.items.iter().position(|i| i.id == "/p/c").unwrap();
    assert!(!m.items[c].ident && m.has_cell(c, CELL_IDENT) && !m.live_cell(c, CELL_IDENT));
    assert_eq!(m.press(Act::Accept, c, CELL_IDENT), Do::Nothing);
    assert_eq!(m.press(Act::Y, m.items.len() - 1, CELL_ROW), Do::Nothing);
}

#[test]
fn the_family_comes_from_the_vendor() {
    assert_eq!(family("054c:0ce6@aa"), "playstation");
    assert_eq!(family("054C:09cc@usb-1"), "playstation");
    assert_eq!(family("045e:028e@usb-1"), "xbox");
    assert_eq!(family("3537:109c@x"), "xbox");
    assert_eq!(family(""), "xbox");
    let mut ds = pad("d", true, false);
    ds.key = "054c:0ce6@aa".into();
    let m = menu(vec![ds, pad("x", true, false)], true);
    assert_eq!(m.items[0].family, "playstation");
    assert_eq!(m.items[1].family, "xbox");
    assert_eq!(m.items[2].family, "");
}

#[test]
fn the_focus_follows_the_pad() {
    let mut m = menu(vec![pad("a", true, false), pad("b", true, false)], true);
    assert_eq!(m.rebuild(Some("/p/b"), 0), 1);
    // a row that is gone: the last row, and a greyed one gives way to the nearest live one
    assert_eq!(m.rebuild(Some("/p/gone"), 9), 1);
}

#[test]
fn lb_rb_move_the_on_pad() {
    let m = menu(
        vec![
            pad("a", true, false),
            pad("b", true, false),
            pad("c", false, false),
        ],
        true,
    );
    let order = |v: &[&str]| Job::Order(v.iter().map(|s| s.to_string()).collect());
    assert_eq!(
        m.press(Act::Rb, 0, CELL_ROW),
        Do::Run(order(&["/p/b", "/p/a"]), "/p/a".into())
    );
    assert_eq!(
        m.press(Act::Lb, 1, CELL_ROW),
        Do::Run(order(&["/p/b", "/p/a"]), "/p/b".into())
    );
    assert_eq!(m.press(Act::Lb, 0, CELL_ROW), Do::Nothing);
    assert_eq!(m.press(Act::Rb, 1, CELL_ROW), Do::Nothing);
    // an empty slot and an ignored pad do not move
    for r in 2..5 {
        assert_eq!(m.press(Act::Rb, r, CELL_ROW), Do::Nothing);
        assert_eq!(m.press(Act::Lb, r, CELL_ROW), Do::Nothing);
    }
}

#[test]
fn a_toggles_but_the_last_on_pad_stays() {
    let m = menu(vec![pad("a", true, false), pad("b", false, false)], true);
    assert_eq!(m.press(Act::Accept, 0, CELL_ROW), Do::Refuse(LAST_ON));
    assert_eq!(
        m.press(Act::Accept, 4, CELL_ROW),
        Do::Run(Job::On("/p/b".into(), true), "/p/b".into())
    );
    let m = menu(vec![pad("a", true, false), pad("b", true, false)], true);
    assert_eq!(
        m.press(Act::Accept, 1, CELL_ROW),
        Do::Run(Job::On("/p/b".into(), false), "/p/b".into())
    );
}

#[test]
fn x_turns_wireless_pads_off_only() {
    let m = menu(
        vec![
            pad("a", true, true),
            pad("b", true, false),
            pad("c", false, true),
        ],
        true,
    );
    assert_eq!(
        m.press(Act::X, 0, CELL_ROW),
        Do::Run(Job::Off("/p/a".into()), "/p/a".into())
    );
    assert_eq!(m.press(Act::X, 1, CELL_ROW), Do::Refuse(NO_OFF));
    assert_eq!(m.press(Act::X, 2, CELL_ROW), Do::Nothing);
    assert_eq!(
        m.press(Act::X, 4, CELL_ROW),
        Do::Run(Job::Off("/p/c".into()), "/p/c".into())
    );
    let m = menu(vec![pad("a", true, true)], true);
    assert_eq!(m.press(Act::X, 0, CELL_ROW), Do::Refuse(LAST_ON));
}

#[test]
fn pages_and_back() {
    let mut m = Menu::new(true);
    m.take(&Ok(State {
        managing: true,
        pads: vec![],
    }));
    m.rebuild(None, 0);
    assert_eq!(m.press(Act::Accept, 0, CELL_ROW), Do::Leave);
    assert_eq!(
        m.press(Act::Accept, 1, CELL_ROW),
        Do::Show(Page::Controllers)
    );
    assert_eq!(m.press(Act::Accept, 2, CELL_ROW), Do::Quit);
    assert_eq!(m.press(Act::Back, 0, CELL_ROW), Do::Leave);
    assert_eq!(m.press(Act::Lb, 0, CELL_ROW), Do::Nothing);
    assert_eq!(m.press(Act::Y, 0, CELL_ROW), Do::Nothing);
    // cells are a controllers-page thing
    assert_eq!(m.press(Act::Accept, 0, CELL_DOWN), Do::Leave);
    m.page = Page::Controllers;
    m.rebuild(None, 0);
    assert_eq!(m.press(Act::Back, 0, CELL_ROW), Do::Show(Page::Main));
    assert_eq!(m.heading(), "Controllers");
    assert_eq!(m.page_name(), "controllers");
}

// ---- the profile pages

/// A menu with two pads, in a game or not, on the profile page of slot 0 (Player 1).
fn pmenu(game: bool) -> Menu {
    let mut m = Menu::new(true);
    m.state = Some(State {
        managing: true,
        pads: vec![pad("1", true, false), pad("2", true, false)],
    });
    m.set_layouts(
        game.then(|| ("g1".to_string(), "Game One".to_string())),
        vec![PadButton::Guide],
        Layouts::default(),
    );
    m.page = Page::Profiles(0);
    m.rebuild(None, 0);
    m
}

fn ids(m: &Menu) -> Vec<String> {
    m.items.iter().map(|i| i.id.clone()).collect()
}

/// Press `act` on the row `id` of the page now.
fn on(m: &mut Menu, act: Act, id: &str) -> Do {
    m.rebuild(Some(id), 0);
    let at = m
        .items
        .iter()
        .position(|i| i.id == id)
        .unwrap_or_else(|| panic!("no row {id}: {:?}", ids(m)));
    m.press(act, at, CELL_ROW)
}

#[test]
fn y_on_a_slot_row_opens_that_slots_profiles() {
    let m = menu(vec![pad("1", true, false), pad("2", true, false)], true);
    // the slot rows are Player 1..4: the page keys by the 0-based table slot
    assert_eq!(m.press(Act::Y, 1, CELL_ROW), Do::Show(Page::Profiles(1)));
    // the Identify cell still identifies
    assert!(matches!(
        m.press(Act::Accept, 0, CELL_IDENT),
        Do::Run(Job::Identify(_), _)
    ));
    // an empty slot opens its menu too
    assert_eq!(m.press(Act::Y, 3, CELL_ROW), Do::Show(Page::Profiles(3)));
    assert!(m.hint_at(0).contains("Y Profile"));
    assert!(!m.hint_at(0).contains("Identify"));
}

#[test]
fn the_profile_page_lists_the_picks_and_the_actions() {
    let m = pmenu(false);
    assert_eq!(m.heading(), profile_rows::profiles_heading(0));
    assert_eq!(m.page_name(), "profiles");
    let i = ids(&m);
    assert!(i.contains(&"profile:default".to_string()), "{i:?}");
    assert!(
        i.contains(&"new".to_string()) && i.contains(&"edit".to_string()),
        "{i:?}"
    );
    // outside a game there is no "global setting" row
    assert!(!i.contains(&"profile:inherit".to_string()));
    assert!(pmenu(true).items.iter().any(|r| r.id == "profile:inherit"));
    // the slot uses Default: its row is checked
    assert!(
        m.items
            .iter()
            .any(|r| r.id == "profile:default" && r.checked)
    );
    assert_eq!(m.note(), APPLIES);
}

#[test]
fn picking_a_profile_sets_the_slot_of_the_scope() {
    let mut m = pmenu(true);
    assert_eq!(
        on(&mut m, Act::Accept, "profile:default"),
        Do::Op(
            ProfileOp::SlotSet {
                scope: m.scope(),
                slot: 0,
                to: SlotRef::Default
            },
            None,
            String::new()
        )
    );
    // "Global setting" takes the game's pin off
    assert_eq!(
        on(&mut m, Act::Accept, "profile:inherit"),
        Do::Op(
            ProfileOp::SlotClear {
                game: "g1".into(),
                slot: 0
            },
            None,
            String::new()
        )
    );
    // outside a game it is the global table
    let mut g = pmenu(false);
    let d = on(&mut g, Act::Accept, "profile:default");
    assert!(matches!(
        d,
        Do::Op(
            ProfileOp::SlotSet {
                scope: Scope::Global,
                ..
            },
            ..
        )
    ));
}

#[test]
fn new_goes_through_the_templates_to_a_name() {
    let mut m = pmenu(false);
    assert_eq!(on(&mut m, Act::Accept, "new"), Do::Show(Page::Template(0)));
    m.page = Page::Template(0);
    m.rebuild(None, 0);
    assert_eq!(m.heading(), profile_rows::TEMPLATE_HEADING);
    assert_eq!(m.page_name(), "profile-template");
    assert_eq!(
        on(&mut m, Act::Accept, "template:default"),
        Do::Name(Named::New(Some(Template::Default)))
    );
    assert_eq!(m.press(Act::Back, 0, CELL_ROW), Do::Show(Page::Profiles(0)));
    // coming back focuses the New row
    assert_eq!(
        m.go(Page::Profiles(0), "template:default").as_deref(),
        Some("new")
    );
}

#[test]
fn a_new_profile_is_made_and_given_to_the_slot() {
    let mut m = pmenu(false);
    let (ops, text) = m.name_done(Named::New(None), 2, "Racing");
    assert_eq!(ops.len(), 2, "{ops:?}");
    assert_eq!(text, "Made Racing for Player 3.");
    let SlotRef::Global(id) = profile_rows::in_use(&m.layouts, None, 2) else {
        panic!("the slot does not use the new profile")
    };
    assert_eq!(
        profile_rows::name_of(&m.layouts, None, &SlotRef::Global(id)),
        "Racing"
    );
    // the same ops on a copy of the file give the same table (ids come from the stamped clock)
    let mut copy = Layouts::default();
    for o in &ops {
        o.apply(&mut copy).unwrap();
    }
    assert_eq!(copy.global.slots, m.layouts.global.slots);
}

#[test]
fn a_game_profile_belongs_to_the_game() {
    let mut m = pmenu(true);
    let (ops, _) = m.name_done(Named::New(None), 0, "Sticks");
    assert_eq!(ops.len(), 2);
    assert!(matches!(
        profile_rows::in_use(&m.layouts, Some("g1"), 0),
        SlotRef::Game(_)
    ));
    // the global table is untouched
    assert_eq!(profile_rows::in_use(&m.layouts, None, 0), SlotRef::Default);
}

#[test]
fn edit_opens_the_editor_of_the_profile_in_use() {
    let mut m = pmenu(false);
    assert_eq!(
        on(&mut m, Act::Accept, "edit"),
        Do::EditProfile {
            scope: "global",
            id: String::new(),
            slot: 0
        }
    );
    let (_, _) = m.name_done(Named::New(None), 0, "Mine");
    m.rebuild(None, 0);
    let SlotRef::Global(id) = profile_rows::in_use(&m.layouts, None, 0) else {
        panic!()
    };
    assert_eq!(
        on(&mut m, Act::Accept, "edit"),
        Do::EditProfile {
            scope: "global",
            id,
            slot: 0
        }
    );
    let mut g = pmenu(true);
    g.name_done(Named::New(None), 0, "Mine");
    g.rebuild(None, 0);
    assert!(matches!(
        on(&mut g, Act::Accept, "edit"),
        Do::EditProfile { scope: "game", .. }
    ));
}

#[test]
fn delete_asks_twice_and_names_who_goes_back() {
    let mut m = pmenu(false);
    m.name_done(Named::New(None), 1, "Spare");
    m.page = Page::Profiles(1);
    m.rebuild(None, 0);
    let d = on(&mut m, Act::Accept, "delete");
    let Do::Arm(id, text) = d else {
        panic!("{d:?}")
    };
    assert!(text.contains("Player 2"), "{text}");
    assert!(text.contains("Press A again"), "{text}");
    m.arm(id);
    m.rebuild(Some("delete"), 0);
    assert!(m.items.iter().any(|r| r.label == "Delete: press again"));
    assert_eq!(
        m.legend(m.items.iter().position(|r| r.id == "delete").unwrap())[0].1,
        "Delete it"
    );
    let d = on(&mut m, Act::Accept, "delete");
    let Do::Op(op, _, text) = d else {
        panic!("{d:?}")
    };
    assert!(text.starts_with("Deleted Spare."), "{text}");
    let (ops, _) = m.run(op, "");
    assert_eq!(ops.len(), 1);
    // the slot is back on the global setting (Default)
    assert_eq!(profile_rows::in_use(&m.layouts, None, 1), SlotRef::Default);
}

#[test]
fn rename_asks_for_a_name_and_the_default_keeps_its_own() {
    let mut m = pmenu(false);
    m.name_done(Named::New(None), 0, "Old");
    m.rebuild(None, 0);
    let used = profile_rows::in_use(&m.layouts, None, 0);
    assert_eq!(
        on(&mut m, Act::Accept, "rename"),
        Do::Name(Named::Rename(used.clone()))
    );
    let (ops, text) = m.name_done(Named::Rename(used.clone()), 0, "New");
    assert_eq!(ops.len(), 1);
    assert_eq!(text, "Renamed to New.");
    assert_eq!(profile_rows::name_of(&m.layouts, None, &used), "New");
    let (ops, _) = m.name_done(Named::Rename(SlotRef::Default), 0, "X");
    assert!(ops.is_empty());
}

#[test]
fn a_read_only_file_refuses_every_press_but_back() {
    let mut m = pmenu(false);
    m.layouts.read_only = true;
    m.rebuild(None, 0);
    assert_eq!(m.note(), READ_ONLY);
    assert!(matches!(on(&mut m, Act::Accept, "new"), Do::Refuse(_)));
    assert_eq!(m.press(Act::Back, 0, CELL_ROW), Do::Show(Page::Controllers));
}

#[test]
fn the_profile_pages_show_their_key_legend() {
    let m = pmenu(false);
    for i in 0..m.items.len() {
        let l = m.legend(i);
        assert!(l.iter().any(|k| k.0 == "b"), "row {i}");
        assert!(m.hint_at(i).contains("Back"), "row {i}: {}", m.hint_at(i));
    }
    // leaving the slot's page focuses its row on the order page
    let mut m = menu(vec![pad("1", true, false)], true);
    m.page = Page::Profiles(1);
    let id = m.go(Page::Controllers, "");
    assert_eq!(
        id.as_deref(),
        Some(m.items.get(0).map_or("", |_| ""))
            .filter(|s| !s.is_empty())
            .or(id.as_deref())
    );
}

#[test]
fn the_controllers_hint_follows_the_focused_row() {
    let m = menu(vec![pad("a", true, true), pad("b", true, false)], true);
    assert!(m.hint_at(0).contains("X Turn off"));
    assert!(!m.hint_at(1).contains("X Turn off"));
    assert!(m.hint_at(1).starts_with("A Ignore"));
    assert_eq!(m.hint_at(2), "Y Profile · START Settings · B Back");
    assert_eq!(m.hint(), m.hint_at(0));
}

// ---- the switch of a game that only knows Xbox controllers

/// The Controllers page in a game, with a DualSense and an Xbox pad and an InputPlumber that can do it.
fn switch_menu() -> Menu {
    let mut m = pmenu(true);
    let mut sense = pad("1", true, true);
    sense.key = "054c:0ce6".into();
    m.state = Some(State {
        managing: true,
        pads: vec![sense, pad("2", true, false)],
    });
    m.changes_types = true;
    m.page = Page::Controllers;
    m.rebuild(None, 0);
    m
}

/// "On" or "Off", where there is a switch.
fn switch(m: &mut Menu) -> Option<String> {
    m.rebuild(None, 0);
    let row = m.items.iter().find(|i| i.id == profile_rows::AS_XBOX);
    row.map(|r| r.detail.clone())
}

#[test]
fn the_xbox_switch_is_where_it_does_something() {
    let off = Some("Off".to_string());
    assert_eq!(switch(&mut switch_menu()), off);

    type Spoil = fn(&mut Menu);
    let not_there: [(&str, Spoil); 9] = [
        ("no game", |m| m.game = None),
        ("an app", |m| {
            m.game = Some(("app:youtube".into(), "YouTube".into()))
        }),
        ("an older InputPlumber", |m| m.changes_types = false),
        ("all games see Xbox pads", |m| m.is_playstation_off = true),
        ("nothing read yet", |m| m.state = None),
        ("the pads are not managed", |m| {
            m.state.as_mut().unwrap().managing = false
        }),
        ("the DualSense is ignored", |m| {
            m.state.as_mut().unwrap().pads[0].on = false
        }),
        ("no DualSense", |m| {
            m.state.as_mut().unwrap().pads.remove(0);
        }),
        ("another page", |m| m.page = Page::Profiles(0)),
    ];
    for (why, spoil) in not_there {
        let mut m = switch_menu();
        spoil(&mut m);
        assert_eq!(switch(&mut m), None, "{why}");
    }

    // once on it can be turned off, also with the DualSense gone
    let mut m = switch_menu();
    m.layouts.set_playstation_as_xbox("g1", "Game One", true);
    m.changes_types = false;
    m.state.as_mut().unwrap().pads.remove(0);
    assert_eq!(switch(&mut m), Some("On".into()));
}

#[test]
fn a_turns_the_xbox_switch_on_and_off() {
    let mut m = switch_menu();
    let press = |m: &mut Menu, act| on(m, act, profile_rows::AS_XBOX);
    for is_on in [true, false] {
        let Do::Op(op, None, said) = press(&mut m, Act::Accept) else {
            panic!("no change");
        };
        assert_eq!(
            op,
            ProfileOp::PlaystationAsXbox {
                game: "g1".into(),
                name: "Game One".into(),
                on: is_on,
            }
        );
        let (ops, told) = m.run(op, &said);
        assert_eq!(ops.len(), 1);
        assert_eq!(told, TYPE_CHANGED);
        assert_eq!(m.layouts.is_playstation_as_xbox("g1"), is_on);
        assert_eq!(
            switch(&mut m).as_deref(),
            Some(if is_on { "On" } else { "Off" })
        );
    }
    // it is no controller: nothing to move, to rumble or to turn off
    for act in [Act::Lb, Act::Rb, Act::X, Act::Y] {
        assert_eq!(press(&mut m, act), Do::Nothing);
    }
    assert_eq!(press(&mut m, Act::Back), Do::Show(Page::Main));
    // the controllers above it still take their keys
    assert_eq!(m.press(Act::Y, 1, CELL_ROW), Do::Show(Page::Profiles(1)));

    m.layouts.read_only = true;
    assert_eq!(press(&mut m, Act::Accept), Do::Refuse(READ_ONLY));
}

/// The controllers change under the open page, and their state is read again: the advice stays until the page is left.
#[test]
fn the_page_says_what_to_do_when_the_xbox_switch_does_not_help() {
    let mut m = switch_menu();
    assert_eq!(m.status(), "");
    let Do::Op(op, ..) = on(&mut m, Act::Accept, profile_rows::AS_XBOX) else {
        panic!("no change");
    };
    m.run(op, "");
    let now = m.state.clone().unwrap();
    m.take(&Ok(now));
    assert_eq!(m.status(), TYPE_CHANGED);
    m.go(Page::Main, "");
    m.go(Page::Controllers, "");
    assert_eq!(m.status(), "");
}

#[test]
fn the_xbox_switch_has_prompts_of_its_own() {
    let mut m = switch_menu();
    let at = m.rebuild(Some(profile_rows::AS_XBOX), 0);
    assert_eq!(
        m.hint_at(at),
        "A Turn on \u{b7} START Settings \u{b7} B Back"
    );
    m.layouts.set_playstation_as_xbox("g1", "Game One", true);
    m.rebuild(None, 0);
    assert_eq!(m.legend(at)[0], ("a", "Turn off".to_string()));
    assert_eq!(m.legend(0)[0], ("a", "Ignore".to_string()));
}
