use super::*;
use lco_core::browser::link::Field;

fn tab(id: i64, url: &str) -> Tab {
    Tab {
        id,
        title: format!("Tab {id}"),
        url: url.to_string(),
        back: id == 1,
        ..Tab::default()
    }
}

fn state(n: i64, active: i64) -> State {
    State {
        connected: true,
        tabs: (1..=n)
            .map(|i| tab(i, &format!("https://a{i}.example/")))
            .collect(),
        active,
        ..State::default()
    }
}

#[test]
fn opens_on_the_active_tab() {
    let m = Model::open(Some(state(3, 2)), false);
    assert_eq!(m.url(), "https://a2.example/");
    assert_eq!(m.title(), "Tab 2");
    assert_eq!(m.secure(), "https");
    assert_eq!(m.active_index(), Some(1));
    assert!(m.entry.is_none());
    assert_eq!(m.note(), "");
}

#[test]
fn secure_says_what_the_page_is() {
    let mut st = state(1, 1);
    st.tabs[0].url = "http://plain.example/".into();
    assert_eq!(Model::open(Some(st.clone()), false).secure(), "http");
    st.tabs[0].error = true;
    assert_eq!(Model::open(Some(st.clone()), false).secure(), "error");
    st.tabs[0].error = false;
    st.tabs[0].url = "brave://newtab/".into();
    assert_eq!(Model::open(Some(st), false).secure(), "");
    assert_eq!(Model::open(None, false).secure(), "");
}

#[test]
fn y_over_a_field_opens_the_bar_not_the_keyboard() {
    // the keyboard comes only for a field that was clicked
    let mut st = state(1, 1);
    st.text = true;
    let m = Model::open(Some(st), false);
    assert!(m.entry.is_none());
    assert!(m.field.is_none());
}

fn clicked(value: &str, caret: usize, secret: bool, multiline: bool) -> Model {
    let mut st = state(1, 1);
    st.text = true;
    st.field = Some(Field {
        secret,
        multiline,
        value: value.into(),
        caret,
    });
    Model::open(Some(st), true)
}

fn insert(t: &str) -> Cmd {
    Cmd::InsertText { text: t.into() }
}

#[test]
fn a_clicked_field_opens_the_keyboard_on_its_text() {
    let m = clicked("hello", 2, false, false);
    let e = m.entry.as_ref().unwrap();
    assert_eq!(e.owner, OWNER_PAGE);
    assert_eq!(e.text(), "hello");
    assert_eq!(e.cursor, 2);
    assert_eq!(m.shown(), Some(("hello".into(), "he".into())));
    assert_eq!(m.done_label(), "Enter");
    // a caret past the end stays at it
    assert_eq!(clicked("ab", 9, false, false).entry.unwrap().cursor, 2);
    // nothing answers: no keyboard
    let mut st = state(1, 1);
    st.connected = false;
    assert!(Model::open(Some(st), true).entry.is_none());
}

#[test]
fn each_key_goes_into_the_page_at_once() {
    let mut m = clicked("", 0, false, false);
    assert_eq!(m.key("char:H"), Step::Nothing);
    m.key("char:i");
    m.key("space");
    m.key("backspace");
    m.key("left");
    m.key("right");
    m.key("delete");
    // the keyboard's own keys stay on it
    m.key("shift");
    m.key("symbols");
    m.key("alpha");
    assert_eq!(
        m.out,
        vec![
            insert("H"),
            insert("i"),
            insert(" "),
            Cmd::Edit {
                op: Edit::Backspace
            },
            Cmd::Edit { op: Edit::Left },
            Cmd::Edit { op: Edit::Right },
            Cmd::Edit { op: Edit::Delete },
        ]
    );
    assert_eq!(m.shown().unwrap().0, "Hi");
    m.out.clear();
    m.typed("ok\u{7}!");
    m.move_cursor(-2);
    m.clear();
    assert_eq!(
        m.out,
        vec![
            insert("ok!"),
            Cmd::Edit { op: Edit::Left },
            Cmd::Edit { op: Edit::Left },
            Cmd::Edit { op: Edit::Clear },
        ]
    );
    assert_eq!(m.shown(), Some((String::new(), String::new())));
}

#[test]
fn done_presses_enter_in_a_one_line_field_and_closes() {
    let mut m = clicked("abc", 3, false, false);
    assert_eq!(m.key("done"), Step::Close);
    assert_eq!(m.out, vec![Cmd::Edit { op: Edit::Enter }]);
    assert!(m.entry.is_none() && m.field.is_none());
    // Enter does the same
    let mut m = clicked("", 0, false, false);
    assert_eq!(m.key("enter"), Step::Close);
    assert_eq!(m.out, vec![Cmd::Edit { op: Edit::Enter }]);
    // cancel only closes: what was typed is in the page already
    let mut m = clicked("", 0, false, false);
    m.key("char:a");
    assert_eq!(m.cancel(), Step::Close);
    assert_eq!(m.out, vec![insert("a")]);
}

#[test]
fn a_text_area_takes_new_lines_and_done_only_closes() {
    let mut m = clicked("ab", 1, false, true);
    assert_eq!(m.done_label(), "");
    assert_eq!(m.key("enter"), Step::Nothing);
    assert_eq!(m.out, vec![Cmd::Edit { op: Edit::Enter }]);
    assert_eq!(m.shown(), Some(("a\nb".into(), "a\n".into())));
    m.out.clear();
    assert_eq!(m.commit(), Step::Close);
    assert!(m.out.is_empty());
}

#[test]
fn a_password_shows_dots_and_starts_empty() {
    let mut m = clicked("never sent", 4, true, false);
    assert_eq!(m.shown(), Some((String::new(), String::new())));
    m.key("char:p");
    m.key("char:w");
    assert_eq!(
        m.shown(),
        Some(("\u{2022}\u{2022}".into(), "\u{2022}\u{2022}".into()))
    );
    assert_eq!(m.out, vec![insert("p"), insert("w")]);
    // the page says so even when the click did not
    let mut st = state(1, 1);
    st.secret = true;
    st.field = Some(Field::default());
    let m = Model::open(Some(st), true);
    assert!(m.field.unwrap().secret);
}

#[test]
fn no_browser_says_so_and_refuses() {
    let mut m = Model::open(None, false);
    assert_eq!(m.note(), NOT_ANSWERING);
    for c in [
        Call::Reload,
        Call::Home,
        Call::EditUrl,
        Call::TabNew,
        Call::Go("example.org".into()),
    ] {
        assert_eq!(m.call(c), Step::Refused);
    }
    assert_eq!(m.turn(Act::Rb), Step::Nothing);
    assert!(m.out.is_empty() && m.entry.is_none());
    // close still closes
    assert_eq!(m.call(Call::Close), Step::Close);
}

#[test]
fn the_buttons_send_their_commands() {
    let mut m = Model::open(Some(state(2, 1)), false);
    assert_eq!(m.call(Call::Back), Step::Took);
    // tab 1 cannot go forward
    assert_eq!(m.call(Call::Forward), Step::Refused);
    assert_eq!(m.call(Call::Reload), Step::Took);
    assert_eq!(m.call(Call::Stop), Step::Took);
    assert_eq!(m.call(Call::Home), Step::Took);
    assert_eq!(
        m.out,
        vec![
            Cmd::Back,
            Cmd::Reload,
            Cmd::Stop,
            Cmd::Go {
                url: lco_web::Set::built_in().home().into()
            }
        ]
    );
}

#[test]
fn the_address_is_typed_and_opened() {
    let mut m = Model::open(Some(state(1, 1)), false);
    assert_eq!(m.call(Call::EditUrl), Step::Typing);
    let e = m.entry.as_ref().expect("keyboard");
    assert_eq!(
        (e.owner.as_str(), e.text()),
        (OWNER_ADDRESS, "https://a1.example/".to_string())
    );
    m.clear();
    m.typed("example.org");
    assert_eq!(m.key("done"), Step::Close);
    assert_eq!(
        m.out,
        vec![Cmd::Go {
            url: "https://example.org".into()
        }]
    );
    // words are searched for
    let mut m = Model::open(Some(state(1, 1)), false);
    m.call(Call::EditUrl);
    m.clear();
    m.typed("rust slint");
    m.commit();
    assert!(
        matches!(&m.out[..], [Cmd::Go { url }] if url.starts_with("https://search.brave.com/search?q=rust"))
    );
    // an empty address goes back to the bar, and so does Cancel
    let mut m = Model::open(Some(state(1, 1)), false);
    m.call(Call::EditUrl);
    m.clear();
    assert_eq!(m.commit(), Step::Took);
    assert!(m.out.is_empty() && m.entry.is_none());
    m.call(Call::EditUrl);
    assert_eq!(m.cancel(), Step::Took);
    assert!(m.entry.is_none());
}

#[test]
fn go_from_the_theme_opens_or_searches() {
    let mut m = Model::open(Some(state(1, 1)), false);
    assert_eq!(m.call(Call::Go("example.org".into())), Step::Close);
    assert_eq!(
        m.out,
        vec![Cmd::Go {
            url: "https://example.org".into()
        }]
    );
    m.out.clear();
    assert_eq!(m.call(Call::Go("   ".into())), Step::Refused);
    assert!(m.out.is_empty());
}

#[test]
fn type_in_page_opens_the_page_keyboard() {
    let mut m = Model::open(Some(state(1, 1)), false);
    assert_eq!(m.call(Call::TypeInPage), Step::Typing);
    assert_eq!(m.entry.as_ref().map(|e| e.owner.as_str()), Some(OWNER_PAGE));
}

#[test]
fn tabs_are_selected_closed_and_opened_by_id() {
    let mut m = Model::open(Some(state(3, 1)), false);
    assert_eq!(m.call(Call::TabSelect("2".into())), Step::Close);
    assert_eq!(m.out, vec![Cmd::TabSelect { tab: 2 }]);
    m.out.clear();
    // an id the browser does not have is refused
    assert_eq!(m.call(Call::TabSelect("9".into())), Step::Refused);
    assert_eq!(m.call(Call::TabClose("x".into())), Step::Refused);
    assert!(m.out.is_empty());
    // the tab in front closes: the one after it comes to the front at once
    assert_eq!(m.call(Call::TabClose("1".into())), Step::Took);
    assert_eq!(
        m.out,
        vec![Cmd::TabClose {
            tab: Some(1),
            home: Some(lco_web::Set::built_in().home().into())
        }]
    );
    assert_eq!(m.state.tabs.len(), 2);
    assert_eq!(m.state.active, 2);
    m.out.clear();
    // New tab: its address is typed at once
    assert_eq!(m.call(Call::TabNew), Step::Typing);
    assert_eq!(m.out, vec![Cmd::TabNew { url: None }]);
    assert_eq!(m.entry.as_ref().map(|e| e.text()), Some(String::new()));
}

#[test]
fn the_last_tab_is_not_taken_from_the_line() {
    let mut m = Model::open(Some(state(1, 1)), false);
    assert_eq!(m.call(Call::TabClose("1".into())), Step::Took);
    // the browser sends it home: it stays
    assert_eq!(m.state.tabs.len(), 1);
    assert_eq!(m.out.len(), 1);
}

#[test]
fn shoulders_turn_the_active_tab() {
    let mut m = Model::open(Some(state(3, 2)), false);
    assert_eq!(m.turn(Act::Rb), Step::Took);
    assert_eq!(m.state.active, 3);
    assert_eq!(m.active_index(), Some(2));
    assert_eq!(m.turn(Act::Rb), Step::Refused);
    m.turn(Act::Lb);
    m.turn(Act::Lb);
    assert_eq!(m.turn(Act::Lb), Step::Refused);
    assert_eq!(
        m.out,
        vec![
            Cmd::TabSelect { tab: 3 },
            Cmd::TabSelect { tab: 2 },
            Cmd::TabSelect { tab: 1 }
        ]
    );
    // one tab: nothing to turn to
    let mut m = Model::open(Some(state(1, 1)), false);
    assert_eq!(m.turn(Act::Rb), Step::Nothing);
}

#[test]
fn the_hints_follow_the_zone() {
    let m = Model::open(Some(state(3, 1)), false);
    let keys = |h: Vec<(String, String)>| h.into_iter().map(|(g, _)| g).collect::<Vec<_>>();
    // three tabs: the shoulders turn them (back and forward are the bar's own buttons)
    assert_eq!(
        keys(m.hints(ZONE_TAB)),
        ["a", "b", "x", "lb+rb", "l3", "r3"]
    );
    assert_eq!(
        keys(m.hints("browser-address")),
        ["a", "b", "lb+rb", "l3", "r3"]
    );
    // one tab, which can go back and forward: no shoulders
    let mut st = state(1, 1);
    st.tabs[0].forward = true;
    let mut m = Model::open(Some(st), false);
    assert_eq!(keys(m.hints("browser-buttons")), ["a", "b", "l3", "r3"]);
    // a field of the page has the focus: Start brings the keyboard
    m.state.text = true;
    assert_eq!(
        keys(m.hints("browser-buttons")),
        ["a", "b", "start", "l3", "r3"]
    );
    m.call(Call::EditUrl);
    assert_eq!(keys(m.hints(ZONE_TAB)), ["a", "b", "x", "y"]);
    // into the page: Start presses Enter
    let m = clicked("", 0, false, false);
    assert_eq!(
        m.hints(ZONE_TAB).last().cloned(),
        Some(("start".to_owned(), "Enter".to_owned()))
    );
}

#[test]
fn zoom_goes_to_the_browser() {
    let mut m = Model::open(Some(state(1, 1)), false);
    assert_eq!(m.call(Call::Zoom(1)), Step::Took);
    assert_eq!(m.call(Call::Zoom(-3)), Step::Took);
    assert_eq!(m.call(Call::Zoom(0)), Step::Took);
    assert_eq!(
        m.out.drain(..).collect::<Vec<_>>(),
        vec![
            Cmd::Zoom { step: 1 },
            Cmd::Zoom { step: -1 },
            Cmd::Zoom { step: 0 }
        ]
    );
    // no browser answering: refused
    let mut m = Model::open(None, false);
    assert_eq!(m.call(Call::Zoom(1)), Step::Refused);
    assert!(m.out.is_empty());
}

#[test]
fn the_theme_gets_the_keys_it_moves_with() {
    assert_eq!(theme_key(Act::Up), Some("up"));
    assert_eq!(theme_key(Act::Accept), Some("activate"));
    assert_eq!(theme_key(Act::X), Some("secondary"));
    assert_eq!(theme_key(Act::Back), Some("back"));
    // the host keeps these
    for a in [
        Act::Y,
        Act::Ls,
        Act::Rs,
        Act::Start,
        Act::Select,
        Act::Lb,
        Act::Rb,
        Act::Lt,
        Act::Rt,
        Act::ComboTap,
        Act::ComboHold,
    ] {
        assert_eq!(theme_key(a), None);
    }
}

#[test]
fn a_new_state_is_taken_whole() {
    let mut m = Model::open(Some(state(3, 1)), false);
    m.take(None);
    assert_eq!(m.note(), NOT_ANSWERING);
    assert_eq!(m.active_index(), None);
}

#[test]
fn every_typing_key_of_the_browser_keyboard_is_on() {
    for url in [false, true] {
        for shift in [false, true] {
            let g = super::pad_grid("alpha", shift, url);
            assert_eq!(g.len(), 4, "url {url}");
            assert!(g.iter().all(|r| r.len() == 10), "url {url}");
            assert!(g.iter().flatten().all(|k| k.enabled), "url {url}");
            // the slash of an address stands where a text has the at sign
            assert_eq!(g[3][6].label, if url { "/" } else { "@" });
        }
        let s = super::pad_grid("symbols", false, url);
        assert!(
            !s.is_empty() && s.iter().flatten().all(|k| k.enabled),
            "symbols, url {url}"
        );
    }
}
