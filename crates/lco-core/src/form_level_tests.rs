use super::*;

fn row<'a>(id: &'a str, kind: &'a str) -> Row<'a> {
    Row {
        id,
        kind,
        enabled: true,
        selected: -1,
        ..Row::default()
    }
}

/// Settings' top list: three pages, the second holds others, the third opens the launch options.
fn top<'a>() -> Shape<'a> {
    Shape {
        rows: vec![row("a", "toggle")],
        pages: 3,
        page: 1,
        page_ids: vec!["p0", "p1", "p2"],
        page_icons: vec!["", "group", "open"],
        can_save: true,
        ..Shape::default()
    }
}

/// A page of a group: nested, with five rows.
fn nested<'a>() -> Shape<'a> {
    Shape {
        pages: 3,
        page: 0,
        page_ids: vec!["x", "y", "z"],
        page_icons: vec!["child", "child", "child"],
        nested: true,
        rows: vec![
            row("t", "toggle"),
            Row {
                opens: "choices",
                choices: 4,
                selected: 2,
                ..row("c", "choice")
            },
            Row {
                kind: "pairs",
                pairs: vec!["k1", "k2"],
                ..row("env", "pairs")
            },
            Row {
                opens: "choices",
                choices: 3,
                ..row("m", "multichoice")
            },
            row("n", "number"),
        ],
        ..Shape::default()
    }
}

fn at(in_page: bool, sub: i32) -> State {
    State { in_page, sub }
}

#[test]
fn the_levels_follow_the_state() {
    let s = nested();
    assert_eq!(level(&s, &at(false, -1)), Level::Pages);
    assert_eq!(level(&s, &at(true, -1)), Level::Rows);
    assert_eq!(level(&s, &at(true, 1)), Level::Choices);
    assert_eq!(level(&s, &at(true, 2)), Level::Pairs);
    // the rows shrank under a sub: back to the rows
    assert_eq!(level(&s, &at(true, 9)), Level::Rows);
    // the pages level hides a sub
    assert_eq!(level(&s, &at(false, 1)), Level::Pages);
    assert_eq!(sub_row(&s, &at(false, 1)), -1);
    assert_eq!(sub_row(&s, &at(true, 1)), 1);
    assert_eq!(sub_row(&s, &at(true, 2)), 2);
    assert_eq!(sub_row(&s, &at(true, -1)), -1);
    assert_eq!(Level::Pairs.word(), "pairs");
    assert_eq!(Level::Pages.word(), "pages");
    // one page is never a list of pages
    let one = Shape {
        pages: 1,
        ..nested()
    };
    assert_eq!(level(&one, &at(false, -1)), Level::Rows);
}

#[test]
fn a_direct_form_has_no_pages_level_unless_it_is_drawn_as_props() {
    let direct = Shape {
        direct: true,
        ..nested()
    };
    assert_eq!(level(&direct, &at(false, -1)), Level::Rows);
    // "properties:<key>": the place has params (direct) but the screen is `props`
    let props = Shape {
        direct: true,
        props: true,
        ..nested()
    };
    assert_eq!(level(&props, &at(false, -1)), Level::Pages);
}

#[test]
fn the_own_back_cases() {
    // choices and pairs: always
    assert!(own_back(&nested(), &at(true, 1)));
    assert!(own_back(&nested(), &at(true, 2)));
    // pages of a group: yes; the top list of Settings: no (B leaves)
    assert!(own_back(&nested(), &at(false, -1)));
    assert!(!own_back(&top(), &at(false, -1)));
    // rows of a page of a form with pages: yes
    assert!(own_back(&top(), &at(true, -1)));
    // rows of a direct form: B leaves
    let direct = Shape {
        direct: true,
        ..nested()
    };
    assert!(!own_back(&direct, &at(true, -1)));
    // a direct form with a row open still goes up one level
    assert!(own_back(&direct, &at(true, 1)));
    // props: never grouped, so the pages level lets B leave, the rows level goes up
    let props = Shape {
        props: true,
        direct: true,
        ..nested()
    };
    assert!(!own_back(&props, &at(false, -1)));
    assert!(own_back(&props, &at(true, -1)));
    // a form of one page: B leaves
    let one = Shape {
        pages: 1,
        ..nested()
    };
    assert!(!own_back(&one, &at(true, -1)));
}

#[test]
fn the_props_rule_reads_the_route_and_the_style() {
    assert!(is_props("properties", ""));
    assert!(is_props("properties", "properties"));
    assert!(is_props("settings", "properties"));
    assert!(!is_props("settings", ""));
    assert!(!is_props("settings", "list"));
}

#[test]
fn a_on_the_pages_goes_into_a_group_opens_a_page_or_saves() {
    let s = top();
    let mut st = State::default();
    // the open page holds others: its own list, the cursor to the top
    let o = press(&s, &mut st, 1);
    assert_eq!(o.act, Some(Act::SetPageId("p1/".into())));
    assert_eq!(o.jump, Jump::To(0));
    assert_eq!(st, State::default());
    // a page that is not the open one: into its rows
    let o = press(&s, &mut st, 0);
    assert_eq!((o.act, o.jump), (None, Jump::To(0)));
    assert!(st.in_page);
    // the page that opens the launch options
    let mut st = State::default();
    let s2 = Shape { page: 2, ..top() };
    let o = press(&s2, &mut st, 2);
    assert_eq!(o.act, Some(Act::Activate("p2".into())));
    assert_eq!(o.jump, Jump::None);
    assert!(!st.in_page);
    // the save row, with and without can-save
    assert_eq!(press(&s, &mut st, 3).act, Some(Act::Save));
    let no = Shape {
        can_save: false,
        ..top()
    };
    assert_eq!(press(&no, &mut st, 3), Outcome::none());
    // past the save row: nothing
    assert_eq!(press(&s, &mut st, 4), Outcome::none());
}

#[test]
fn a_on_a_row_does_what_its_kind_means() {
    let mut s = nested();
    s.rows.push(row("s", "slider"));
    s.rows.push(Row {
        placeholder: "type",
        ..row("q", "number")
    });
    s.rows.push(row("i", "info"));
    s.rows.push(row("b", "button"));
    s.rows.push(Row {
        enabled: false,
        ..row("d", "toggle")
    });
    let mut st = at(true, -1);
    // toggle: unset or off turns it on; on turns it off
    assert_eq!(
        press(&s, &mut st, 0).act,
        Some(Act::SetFlag {
            id: "t".into(),
            on: true
        })
    );
    s.rows[0].flag = true;
    assert_eq!(
        press(&s, &mut st, 0).act,
        Some(Act::SetFlag {
            id: "t".into(),
            on: false
        })
    );
    s.rows[0].unset = true;
    assert_eq!(
        press(&s, &mut st, 0).act,
        Some(Act::SetFlag {
            id: "t".into(),
            on: true
        })
    );
    // number: a step, or a typed value
    assert_eq!(
        press(&s, &mut st, 4).act,
        Some(Act::Step {
            id: "n".into(),
            d: 1
        })
    );
    assert_eq!(
        press(&s, &mut st, 5).act,
        Some(Act::Step {
            id: "s".into(),
            d: 1
        })
    );
    assert_eq!(press(&s, &mut st, 6).act, Some(Act::Activate("q".into())));
    // info does nothing, a button activates, a disabled row does nothing, past the rows nothing
    assert_eq!(press(&s, &mut st, 7), Outcome::none());
    assert_eq!(press(&s, &mut st, 8).act, Some(Act::Activate("b".into())));
    assert_eq!(press(&s, &mut st, 9), Outcome::none());
    assert_eq!(press(&s, &mut st, 40), Outcome::none());
    assert_eq!(st, at(true, -1));
    // readonly and section rows do nothing
    s.rows.push(row("r", "readonly"));
    s.rows.push(row("h", "section"));
    assert_eq!(press(&s, &mut st, 10), Outcome::none());
    assert_eq!(press(&s, &mut st, 11), Outcome::none());
}

#[test]
fn a_on_a_row_that_opens_choices_goes_into_them() {
    let s = nested();
    let mut st = at(true, -1);
    // a choice: the cursor goes to the selected one
    let o = press(&s, &mut st, 1);
    assert_eq!((o.act, o.jump), (None, Jump::To(2)));
    assert_eq!(st.sub, 1);
    // a multichoice: the first
    let mut st = at(true, -1);
    let o = press(&s, &mut st, 3);
    assert_eq!(o.jump, Jump::To(0));
    assert_eq!(st.sub, 3);
    // a choice with nothing selected: the first
    let mut s2 = nested();
    s2.rows[1].selected = -1;
    let mut st = at(true, -1);
    assert_eq!(press(&s2, &mut st, 1).jump, Jump::To(0));
    // a choice row without `opens` is activated, not opened (the "organize" page's row opens, another page's does not)
    let mut s3 = nested();
    s3.rows[1].opens = "";
    let mut st = at(true, -1);
    let o = press(&s3, &mut st, 1);
    assert_eq!(o.act, Some(Act::Activate("c".into())));
    assert_eq!(st.sub, -1);
    // a disabled row does not open
    let mut s4 = nested();
    s4.rows[1].enabled = false;
    let mut st = at(true, -1);
    assert_eq!(press(&s4, &mut st, 1), Outcome::none());
    assert_eq!(st.sub, -1);
}

#[test]
fn a_in_the_choices_chooses_and_goes_back_or_toggles_and_stays() {
    let s = nested();
    let mut st = at(true, 1);
    let o = press(&s, &mut st, 3);
    assert_eq!(
        o.act,
        Some(Act::Choose {
            owner: "c".into(),
            choice: 3
        })
    );
    assert_eq!(o.jump, Jump::To(1));
    assert_eq!(st.sub, -1);
    // multichoice: toggled, the choices stay
    let mut st = at(true, 3);
    let o = press(&s, &mut st, 2);
    assert_eq!(
        o.act,
        Some(Act::ToggleChoice {
            owner: "m".into(),
            choice: 2
        })
    );
    assert_eq!(o.jump, Jump::None);
    assert_eq!(st.sub, 3);
    // past the choices: nothing
    let mut st = at(true, 1);
    assert_eq!(press(&s, &mut st, 4), Outcome::none());
    assert_eq!(st.sub, 1);
}

#[test]
fn a_in_the_pairs_edits_one_or_adds() {
    let s = nested();
    let mut st = at(true, 2);
    assert_eq!(
        press(&s, &mut st, 1).act,
        Some(Act::EditPair {
            owner: "env".into(),
            pair: "k2".into()
        })
    );
    assert_eq!(press(&s, &mut st, 2).act, Some(Act::AddPair("env".into())));
    assert_eq!(press(&s, &mut st, 3), Outcome::none());
    assert_eq!(st.sub, 2);
}

#[test]
fn b_goes_up_one_level() {
    let s = nested();
    // choices and pairs: the row they came from
    let mut st = at(true, 1);
    let o = back(&s, &mut st);
    assert_eq!((o.act, o.jump), (None, Jump::To(1)));
    assert_eq!(st, at(true, -1));
    let mut st = at(true, 2);
    assert_eq!(back(&s, &mut st).jump, Jump::To(2));
    assert_eq!(st.sub, -1);
    // rows: the pages, the cursor on the open page
    let mut st = at(true, -1);
    let o = back(&s, &mut st);
    assert_eq!((o.act, o.jump), (None, Jump::OpenPage));
    assert_eq!(st, at(false, -1));
    // pages of a group: the list that holds them
    let mut st = at(false, -1);
    let o = back(&s, &mut st);
    assert_eq!(o.act, Some(Act::SetPageId("..".into())));
    assert_eq!(o.jump, Jump::OpenPage);
}

#[test]
fn left_and_right_turn_a_row_on_the_rows_level_only() {
    let mut s = nested();
    s.rows.push(row("s", "slider"));
    s.rows.push(row("r", "rating"));
    s.rows.push(Row {
        enabled: false,
        ..row("d", "choice")
    });
    let rows = at(true, -1);
    // a toggle: set to the side, only when it would change
    assert_eq!(
        nudge(&s, &rows, 0, 1),
        Some(Act::SetFlag {
            id: "t".into(),
            on: true
        })
    );
    // off already: Left changes nothing
    assert_eq!(nudge(&s, &rows, 0, -1), None);
    s.rows[0].flag = true;
    assert_eq!(nudge(&s, &rows, 0, 1), None);
    assert_eq!(
        nudge(&s, &rows, 0, -1),
        Some(Act::SetFlag {
            id: "t".into(),
            on: false
        })
    );
    s.rows[0].unset = true;
    assert_eq!(
        nudge(&s, &rows, 0, 1),
        Some(Act::SetFlag {
            id: "t".into(),
            on: true
        })
    );
    // choice, number, slider and rating: a step
    for (i, id) in [(1, "c"), (4, "n"), (5, "s"), (6, "r")] {
        assert_eq!(
            nudge(&s, &rows, i, -1),
            Some(Act::Step {
                id: id.into(),
                d: -1
            })
        );
    }
    // a multichoice, a disabled row, past the rows: nothing
    assert_eq!(nudge(&s, &rows, 3, 1), None);
    assert_eq!(nudge(&s, &rows, 7, 1), None);
    assert_eq!(nudge(&s, &rows, 99, 1), None);
    // the other levels: nothing
    assert_eq!(nudge(&s, &at(false, -1), 1, 1), None);
    assert_eq!(nudge(&s, &at(true, 1), 1, 1), None);
    assert_eq!(nudge(&s, &at(true, 2), 1, 1), None);
}

#[test]
fn the_cursor_on_the_pages_shows_the_page_under_it() {
    let s = top();
    let st = State::default();
    assert_eq!(look(&s, &st, 0), Some(Act::SetPageId("p0".into())));
    // the open one, the save row and past it: nothing
    assert_eq!(look(&s, &st, 1), None);
    assert_eq!(look(&s, &st, 3), None);
    // a form without page ids goes by the index
    let ids = Shape {
        page_ids: vec![],
        ..top()
    };
    assert_eq!(look(&ids, &st, 2), Some(Act::SetPage(2)));
    // not on the pages level
    assert_eq!(look(&s, &at(true, -1), 0), None);
    let direct = Shape {
        direct: true,
        ..top()
    };
    assert_eq!(look(&direct, &st, 0), None);
}

#[test]
fn a_new_screen_or_form_stands_on_its_list_and_a_new_page_closes_the_choices() {
    let deep = at(true, 2);
    assert_eq!(deep.after(Change::default()), deep);
    let anew = Change {
        anew: true,
        ..Change::default()
    };
    assert_eq!(deep.after(anew), State::default());
    let form = Change {
        form: true,
        ..Change::default()
    };
    assert_eq!(deep.after(form), State::default());
    let page = Change {
        page: true,
        ..Change::default()
    };
    assert_eq!(deep.after(page), at(true, -1));
    // on the list of pages a new page under the cursor keeps the list
    assert_eq!(at(false, -1).after(page), at(false, -1));
}

#[test]
fn a_row_that_stands_for_a_page_opens_it_and_one_that_only_tells_does_not() {
    let page = Row {
        opens: "page",
        ..row("sound-music", "info")
    };
    let s = Shape {
        rows: vec![row("says", "info"), page],
        pages: 3,
        page: 1,
        page_ids: vec!["p0", "sound", "p2"],
        page_icons: vec!["", "group", ""],
        direct: true,
        ..Shape::default()
    };
    let mut st = State::default();
    assert_eq!(press(&s, &mut st, 0), Outcome::none());
    assert_eq!(
        press(&s, &mut st, 1),
        Outcome::act(Act::Activate("sound-music".into()))
    );
    // in the list of pages A goes into the page that holds it, wherever its rows lead
    let listed = Shape { direct: false, ..s };
    assert_eq!(
        press(&listed, &mut st, 1).act,
        Some(Act::SetPageId("sound/".into()))
    );
}
