use super::*;
use lco_desktop::inputplumber::{Fake, Pad, Plumber};
use lco_desktop::pad_page::{CELL_DOWN, CELL_IDENT, CELL_ROW, CELL_UP};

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

fn world() -> Fake {
    Fake::new(State {
        managing: true,
        pads: vec![
            pad("a", true, false),
            pad("b", true, true),
            pad("c", false, false),
        ],
    })
}

fn read(o: &mut Order, f: &Fake) {
    o.apply(pad_page::run(f, &Job::State, &|_| {}));
}

/// Does what the host does with a step: runs the job on the plumber, applies the answer.
fn drive(o: &mut Order, f: &Fake, key: &str) -> Step {
    let step = o.key(key);
    if let Step::Run(job) = &step {
        o.apply(pad_page::run(f, job, &|_| {}));
    }
    step
}

#[test]
fn up_and_down_move_the_cursor_and_stop_at_the_ends() {
    let f = world();
    let mut o = Order::default();
    read(&mut o, &f);
    assert_eq!(o.page.rows().len(), 5);
    assert_eq!(o.key("up"), Step::Nothing);
    assert_eq!(o.key("down"), Step::Moved);
    assert_eq!(o.current, 1);
    for _ in 0..10 {
        o.key("down");
    }
    assert_eq!(o.current, 4);
    assert_eq!(o.key("down"), Step::Nothing);
}

#[test]
fn left_and_right_walk_the_cells_of_a_row() {
    let f = world();
    let mut o = Order::default();
    read(&mut o, &f);
    assert_eq!(o.cell, CELL_ROW);
    // row 0 (player 1): no up, a live down, an identify
    assert_eq!(o.key("right"), Step::Moved);
    assert_eq!(o.cell, CELL_DOWN);
    assert_eq!(o.key("right"), Step::Moved);
    assert_eq!(o.cell, CELL_IDENT);
    assert_eq!(o.key("right"), Step::Nothing);
    assert_eq!(o.key("left"), Step::Moved);
    assert_eq!(o.cell, CELL_DOWN);
    let _ = CELL_UP;
}

#[test]
fn a_on_the_down_cell_moves_the_pad_and_the_cursor_follows_it() {
    let f = world();
    let mut o = Order::default();
    read(&mut o, &f);
    o.key("right");
    let st = drive(&mut o, &f, "activate");
    assert!(matches!(st, Step::Run(Job::Order(_))));
    let order: Vec<_> = f
        .state()
        .unwrap()
        .pads
        .iter()
        .filter(|p| p.on)
        .map(|p| p.path.clone())
        .collect();
    assert_eq!(order, vec!["/p/b".to_string(), "/p/a".to_string()]);
    // the pad that moved is on row 1 now, and the cursor is there
    assert_eq!(o.current, 1);
    assert_eq!(o.page.rows()[1].id, "/p/a");
}

/// Two quick presses move a pad by two places: the second one is worked out from the rows after the first.
#[test]
fn a_move_is_shown_before_the_answer_comes() {
    let f = Fake::new(State {
        managing: true,
        pads: vec![
            pad("a", true, false),
            pad("b", true, false),
            pad("c", true, false),
        ],
    });
    let mut o = Order::default();
    read(&mut o, &f);
    o.key("right");
    let mut asked = vec![];
    for row in 1..=2 {
        let Step::Run(Job::Order(order)) = o.key("activate") else {
            panic!("a press on the down cell");
        };
        o.reorder(&order);
        assert_eq!((o.current, o.page.rows()[row].id.as_str()), (row, "/p/a"));
        // on the last row there is no down cell to stay on
        o.pointed(row, CELL_DOWN);
        asked.push(order.concat());
    }
    assert_eq!(asked, ["/p/b/p/a/p/c", "/p/b/p/c/p/a"]);

    // the answer is the same, or puts the rows back when it did not work
    read(&mut o, &f);
    assert_eq!(o.page.rows()[0].id, "/p/a");
}

#[test]
fn a_on_the_row_turns_a_pad_off_but_never_the_last_one() {
    let f = world();
    let mut o = Order::default();
    read(&mut o, &f);
    let st = drive(&mut o, &f, "activate");
    assert!(matches!(st, Step::Run(Job::On(_, false))));
    assert_eq!(o.page.rows().iter().filter(|r| r.pad && !r.off).count(), 1);
    // the one that is left refuses
    o.current = 0;
    assert_eq!(o.key("activate"), Step::Refuse(pad_page::LAST_ON));
}

#[test]
fn x_turns_a_wireless_pad_off_and_y_cells_identify() {
    let f = world();
    let mut o = Order::default();
    read(&mut o, &f);
    // row 0 is a USB pad: X says it has no off command
    assert_eq!(o.key("secondary"), Step::Refuse(pad_page::NO_OFF));
    // an empty slot: nothing
    o.current = 2;
    assert_eq!(o.key("secondary"), Step::Nothing);
    o.current = 0;
    o.key("down");
    assert!(matches!(
        drive(&mut o, &f, "secondary"),
        Step::Run(Job::Off(_))
    ));
    // identify through the cell
    let mut o = Order::default();
    read(&mut o, &f);
    o.key("right");
    o.key("right");
    assert_eq!(o.cell, CELL_IDENT);
    assert!(matches!(o.key("activate"), Step::Run(Job::Identify(_))));
}

#[test]
fn start_opens_controller_settings_from_any_row() {
    let f = world();
    let mut o = Order::default();
    assert_eq!(
        o.key("start"),
        Step::Settings,
        "also before the first answer"
    );
    read(&mut o, &f);
    assert_eq!(o.key("start"), Step::Settings);
}

#[test]
fn back_closes_and_the_pointer_works_like_the_keys() {
    let f = world();
    let mut o = Order::default();
    assert_eq!(o.key("back"), Step::Close, "also before the first answer");
    read(&mut o, &f);
    assert!(o.pointed(2, CELL_ROW));
    assert!(!o.pointed(2, CELL_ROW));
    assert_eq!(o.current, 2);
    assert_eq!(o.activate(9, 0), Step::Nothing);
    assert!(matches!(o.activate(1, CELL_ROW), Step::Run(Job::On(..))));
    assert_eq!(o.key("nonsense"), Step::Nothing);
}

#[test]
fn a_failed_read_keeps_the_rows_and_the_cursor_stays_in_range() {
    let f = world();
    let mut o = Order::default();
    read(&mut o, &f);
    o.current = 4;
    o.apply(Err("gone".into()));
    assert_eq!(o.page.rows().len(), 5);
    assert_eq!(o.current, 4);
    // fewer rows than the cursor needs: it comes back in range
    o.apply(Ok(State {
        managing: true,
        pads: vec![pad("a", true, false)],
    }));
    assert!(o.current < o.page.rows().len());
}

#[test]
fn the_rows_are_page_rows_with_every_field() {
    let f = world();
    let mut o = Order::default();
    read(&mut o, &f);
    let v = page_row(&o.page.rows()[0]);
    for k in [
        "id",
        "label",
        "detail",
        "enabled",
        "off",
        "pad",
        "wireless",
        "slot",
        "up",
        "down",
        "ident",
        "family",
        "profile",
        "checked",
        "battery",
        "battery-bars",
        "battery-text",
        "charging",
        "model",
        "link",
    ] {
        assert!(!matches!(field(&v, k), Value::Void), "{k}");
    }
}

fn glyphs(o: &Order, row: usize) -> Vec<(String, String)> {
    prompts(&o.page, row)
}

fn pair(g: &str, t: &str) -> (String, String) {
    (g.to_string(), t.to_string())
}

#[test]
fn the_prompts_follow_the_row_under_the_cursor() {
    let f = world();
    let mut o = Order::default();
    read(&mut o, &f);
    // a USB pad: no X, because it has no off command
    assert_eq!(
        glyphs(&o, 0),
        vec![
            pair("a", "Ignore"),
            pair("lb+rb", "Move"),
            pair("y", "Profile"),
            pair("start", "Settings"),
            pair("b", "Back")
        ]
    );
    assert!(glyphs(&o, 0).iter().all(|(g, _)| g != "x"));
    // a Bluetooth pad: X turns it off
    assert_eq!(
        glyphs(&o, 1),
        vec![
            pair("a", "Ignore"),
            pair("lb+rb", "Move"),
            pair("y", "Profile"),
            pair("x", "Turn off"),
            pair("start", "Settings"),
            pair("b", "Back")
        ]
    );
    // an empty slot still has its profile menu
    assert_eq!(
        glyphs(&o, 2),
        vec![
            pair("y", "Profile"),
            pair("start", "Settings"),
            pair("b", "Back")
        ]
    );
    // an ignored pad: A uses it again, it cannot move
    assert_eq!(
        glyphs(&o, 4),
        vec![
            pair("a", "Use"),
            pair("start", "Settings"),
            pair("b", "Back")
        ]
    );
    // before the first answer, and past the last row: B still leaves
    assert_eq!(
        prompts(&PadPage::new(), 0),
        vec![pair("start", "Settings"), pair("b", "Back")]
    );
    // the cursor moving changes the prompts (that is what the cache key of the console watches)
    o.current = 1;
    assert_ne!(glyphs(&o, o.current), glyphs(&o, 0));
}

#[test]
fn y_on_a_slot_opens_its_profiles_and_the_level_has_its_own_keys() {
    let f = world();
    let mut o = Order::default();
    read(&mut o, &f);
    o.current = 2;
    assert_eq!(o.key("tertiary"), Step::Level);
    assert_eq!(o.level, Level::Profiles(2));
    // up and down move in the sub rows, not in the players
    o.sub = profile_rows::profile_rows(&Default::default(), None, 2);
    assert!(o.sub.len() > 1);
    assert_eq!(o.key("down"), Step::Moved);
    assert_eq!(o.sub_cur, 1);
    assert_eq!(o.current, 2);
    // New goes to the template level, B back, B again to the players
    o.sub_cur = o.sub.iter().position(|r| r.id == "new").unwrap();
    assert_eq!(o.key("activate"), Step::Level);
    assert_eq!(o.level, Level::Template(2));
    assert_eq!(o.key("back"), Step::Level);
    assert_eq!(o.level, Level::Profiles(2));
    assert_eq!(o.key("back"), Step::Level);
    assert_eq!(o.level, Level::Order);
}

#[test]
fn an_answer_or_a_refresh_keeps_the_level() {
    let f = world();
    let mut o = Order::default();
    read(&mut o, &f);
    o.slot_profiles(0);
    read(&mut o, &f);
    assert_eq!(o.level, Level::Profiles(0));
}

#[test]
fn a_pick_row_sets_the_slot_and_a_template_row_asks_for_a_name() {
    let mut o = Order::default();
    o.slot_profiles(0);
    o.sub = profile_rows::profile_rows(&Default::default(), None, 0);
    o.sub_cur = o
        .sub
        .iter()
        .position(|r| r.id == "profile:default")
        .unwrap();
    assert!(matches!(
        o.key("activate"),
        Step::Op(ProfileOp::SlotSet { slot: 0, .. })
    ));
    o.level = Level::Template(0);
    o.sub = profile_rows::template_rows(&Default::default());
    o.sub_cur = 0;
    assert!(matches!(o.key("activate"), Step::Name(Named::New(Some(_)))));
}
