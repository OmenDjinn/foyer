use super::*;
use std::io::{BufRead, BufReader, Read};
use std::os::unix::fs::PermissionsExt;
use std::sync::mpsc;
use std::time::Duration;

#[test]
fn a_state_line_is_read_and_clipped() {
    let long = "x".repeat(MAX_TEXT + 50);
    let line = serde_json::json!({
        "ev": "state",
        "active": 7,
        "text": true,
        "tabs": [
            {"id": 7, "title": long, "url": "https://a.test/", "loading": true, "progress": 4.0,
             "back": true, "audible": true, "unknown": 1},
            {"id": 8, "progress": -1}
        ]
    })
    .to_string();
    let Some(Event::State(st)) = parse_event(&line) else {
        panic!("not a state");
    };
    assert!(st.connected && st.text);
    assert_eq!(st.active, 7);
    let t = st.active_tab().unwrap();
    assert_eq!(t.title.chars().count(), MAX_TEXT);
    assert_eq!(t.url, "https://a.test/");
    assert!(t.loading && t.back && t.audible && !t.forward && !t.error);
    assert_eq!(t.progress, 1.0);
    assert_eq!(st.tabs[1].progress, 0.0);
    assert_eq!(st.tabs[1].title, "");
}

#[test]
fn a_state_without_tabs_has_no_active_tab() {
    let Some(Event::State(st)) = parse_event(r#"{"ev":"state"}"#) else {
        panic!();
    };
    assert_eq!(st.active, -1);
    assert!(st.active_tab().is_none());
}

#[test]
fn the_tab_beside_stops_at_the_ends() {
    let tab = |id| Tab {
        id,
        ..Tab::default()
    };
    let mut st = State {
        tabs: vec![tab(4), tab(9), tab(2)],
        active: 9,
        ..State::default()
    };
    assert_eq!(st.tab_beside(-1), Some(4));
    assert_eq!(st.tab_beside(1), Some(2));
    st.active = 4;
    assert_eq!(st.tab_beside(-1), None);
    st.active = 2;
    assert_eq!(st.tab_beside(1), None);
    st.active = 77;
    assert_eq!(st.tab_beside(1), None);
}

#[test]
fn too_many_tabs_are_cut() {
    let tabs: Vec<_> = (0..MAX_TABS + 5)
        .map(|i| serde_json::json!({"id": i}))
        .collect();
    let line = serde_json::json!({"ev":"state","tabs":tabs}).to_string();
    let Some(Event::State(st)) = parse_event(&line) else {
        panic!();
    };
    assert_eq!(st.tabs.len(), MAX_TABS);
}

#[test]
fn hello_replies_and_noise() {
    assert_eq!(
        parse_event(r#"{"ev":"hello","version":"1.0"}"#),
        Some(Event::Hello("1.0".into()))
    );
    assert_eq!(
        parse_event(r#"{"re":3,"ok":false,"err":"no tab"}"#),
        Some(Event::Reply {
            re: 3,
            ok: false,
            err: "no tab".into()
        })
    );
    assert_eq!(parse_event(r#"{"ev":"other"}"#), None);
    assert_eq!(parse_event(r#"{}"#), None);
    assert_eq!(parse_event("[1]"), None);
    assert_eq!(parse_event(r#"{"ev":"state","tabs":"x"}"#), None);
}

#[test]
fn a_clicked_field_comes_with_the_state() {
    let long = "y".repeat(MAX_TEXT + 9);
    let line = serde_json::json!({
        "ev": "state", "active": 1, "text": true, "secret": false, "zoom": 1.25,
        "field": {"secret": false, "multiline": true, "value": long, "caret": 99999}
    })
    .to_string();
    let Some(Event::State(st)) = parse_event(&line) else {
        panic!();
    };
    let f = st.field.unwrap();
    assert!(f.multiline && !f.secret);
    assert_eq!(f.value.chars().count(), MAX_TEXT);
    assert_eq!(f.caret, MAX_TEXT);
    assert_eq!(st.zoom, 1.25);
    // a password field's text is never kept, even when a page script sent one
    let line = r#"{"ev":"state","text":true,"secret":true,
        "field":{"secret":true,"value":"hunter2","caret":3}}"#;
    let Some(Event::State(st)) = parse_event(line) else {
        panic!();
    };
    assert!(st.secret);
    assert_eq!(
        st.field.unwrap(),
        Field {
            secret: true,
            ..Field::default()
        }
    );
    // no focused field: no field and no secret
    let line = r#"{"ev":"state","text":false,"secret":true,"field":{"value":"a"},"zoom":"x"}"#;
    assert_eq!(parse_event(line), None);
    let line = r#"{"ev":"state","text":false,"secret":true,"field":{"value":"a"},"zoom":1e9}"#;
    let Some(Event::State(st)) = parse_event(line) else {
        panic!();
    };
    assert!(!st.secret && st.field.is_none());
    assert_eq!(st.zoom, 10.0);
    // an old helper sends none of it
    let Some(Event::State(st)) = parse_event(r#"{"ev":"state","text":true}"#) else {
        panic!();
    };
    assert!(!st.secret && st.field.is_none());
    assert_eq!(st.zoom, 0.0);
}

#[test]
fn field_and_download_events() {
    assert_eq!(parse_event(r#"{"ev":"field"}"#), Some(Event::Field));
    assert_eq!(
        parse_event(r#"{"ev":"download","state":"done","name":"a.pdf"}"#),
        Some(Event::Download(Download::Done, "a.pdf".into()))
    );
    assert_eq!(
        parse_event(r#"{"ev":"download","state":"started"}"#),
        Some(Event::Download(Download::Started, String::new()))
    );
    assert_eq!(parse_event(r#"{"ev":"download","name":"a"}"#), None);
    assert_eq!(parse_event(r#"{"ev":"download","state":"odd"}"#), None);
}

#[test]
fn an_nxm_link_is_an_event_of_its_own() {
    let l = "nxm://cyberpunk2077/mods/107/files/192275?key=abc&expires=1766000000&user_id=1";
    assert_eq!(
        parse_event(&format!(r#"{{"ev":"nxm","url":"{l}"}}"#)),
        Some(Event::Nxm(l.into()))
    );
    assert_eq!(parse_event(r#"{"ev":"nxm"}"#), None);
    assert_eq!(parse_event(r#"{"ev":"nxm","url":""}"#), None);
    let long = format!("nxm://x/mods/1/files/2?key={}", "k".repeat(5000));
    match parse_event(&format!(r#"{{"ev":"nxm","url":"{long}"}}"#)) {
        Some(Event::Nxm(u)) => assert_eq!(u.chars().count(), MAX_TEXT),
        other => panic!("{other:?}"),
    }
}

#[test]
fn commands_are_written_as_the_helper_reads_them() {
    let j = |c: Cmd| serde_json::to_string(&c).unwrap();
    assert_eq!(j(Cmd::State), r#"{"cmd":"state"}"#);
    assert_eq!(
        j(Cmd::Go {
            url: "https://a.test/".into()
        }),
        r#"{"cmd":"go","url":"https://a.test/"}"#
    );
    assert_eq!(j(Cmd::TabNew { url: None }), r#"{"cmd":"tab_new"}"#);
    assert_eq!(
        j(Cmd::TabSelect { tab: 4 }),
        r#"{"cmd":"tab_select","tab":4}"#
    );
    assert_eq!(
        j(Cmd::TabClose {
            tab: None,
            home: Some("https://h.test/".into())
        }),
        r#"{"cmd":"tab_close","home":"https://h.test/"}"#
    );
    assert_eq!(
        j(Cmd::InsertText { text: "a b".into() }),
        r#"{"cmd":"insert_text","text":"a b"}"#
    );
    assert_eq!(
        j(Cmd::Scroll {
            vx: 0.0,
            vy: -200.0
        }),
        r#"{"cmd":"scroll","vx":0.0,"vy":-200.0}"#
    );
    assert_eq!(j(Cmd::Zoom { step: -1 }), r#"{"cmd":"zoom","step":-1}"#);
    assert_eq!(j(Cmd::Back), r#"{"cmd":"back"}"#);
    assert_eq!(
        j(Cmd::Edit {
            op: Edit::Backspace
        }),
        r#"{"cmd":"edit","op":"backspace"}"#
    );
    assert_eq!(
        j(Cmd::Edit { op: Edit::Enter }),
        r#"{"cmd":"edit","op":"enter"}"#
    );
}

#[test]
fn the_stick_scrolls_slow_near_the_middle_and_in_steps() {
    assert_eq!(scroll_speed(0.0, 0.0), (0.0, 0.0));
    assert_eq!(scroll_speed(1.0, -1.0), (SCROLL_MAX, -SCROLL_MAX));
    assert_eq!(scroll_speed(2.0, f32::NAN), (SCROLL_MAX, 0.0));
    let (_, half) = scroll_speed(0.0, 0.5);
    assert_eq!(half, SCROLL_MAX / 4.0);
    // a held stick that shakes a little gives the same speed
    assert_eq!(scroll_speed(0.0, 0.50), scroll_speed(0.0, 0.52));
    assert!(scroll_speed(0.0, 0.03).1 == 0.0);
    assert!(scroll_speed(0.0, 0.04).1 > 0.0);
}

#[test]
fn the_socket_is_private_and_a_stale_one_is_replaced() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("browser.sock");
    // a socket file nobody listens on (a console that crashed)
    drop(UnixListener::bind(&p).unwrap());
    let (l, id) = bind(&p).unwrap();
    assert_eq!(
        std::fs::metadata(&p).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(SockId::of(&p), Some(id));
    // a second console is turned away while this one listens
    let e = bind(&p).unwrap_err();
    assert_eq!(e.kind(), io::ErrorKind::AddrInUse);
    assert_eq!(SockId::of(&p), Some(id));
    drop(l);
    assert_eq!(std::fs::read_dir(t.path()).unwrap().count(), 1);
}

fn fake_host(p: &Path) -> (UnixStream, BufReader<UnixStream>) {
    let s = UnixStream::connect(p).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let r = BufReader::new(s.try_clone().unwrap());
    (s, r)
}

fn line(r: &mut BufReader<UnixStream>) -> String {
    let mut l = String::new();
    r.read_line(&mut l).unwrap();
    l.trim_end().to_string()
}

fn wait_for(rx: &mpsc::Receiver<(Event, State)>, f: impl Fn(&Event, &State) -> bool) -> State {
    loop {
        let (ev, st) = rx.recv_timeout(Duration::from_secs(5)).expect("no event");
        if f(&ev, &st) {
            return st;
        }
    }
}

#[test]
fn the_link_serves_a_host() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("browser.sock");
    let (tx, rx) = mpsc::channel();
    let tx = Mutex::new(tx);
    let link = Link::start(
        &p,
        Box::new(|_| true),
        Box::new(move |ev, st| {
            let _ = tx.lock().unwrap().send((ev.clone(), st.clone()));
        }),
    )
    .unwrap();
    assert!(!link.send(&Cmd::Back), "no host yet");

    let (mut s, mut r) = fake_host(&p);
    assert_eq!(
        line(&mut r),
        r#"{"cmd":"state"}"#,
        "a fresh state is asked for"
    );
    let st = wait_for(&rx, |ev, _| *ev == Event::Connected);
    assert!(st.connected && st.tabs.is_empty());

    s.write_all(b"{\"ev\":\"state\",\"active\":2,\"tabs\":[{\"id\":2,\"title\":\"A\"}]}\n")
        .unwrap();
    let st = wait_for(&rx, |ev, _| matches!(ev, Event::State(_)));
    assert_eq!(st.active_tab().unwrap().title, "A");
    assert_eq!(link.state(), st);

    assert!(link.send(&Cmd::Go {
        url: "https://b.test/".into()
    }));
    assert_eq!(line(&mut r), r#"{"cmd":"go","url":"https://b.test/"}"#);
    assert!(link.send_with_id(&Cmd::Reload, 9));
    let v: serde_json::Value = serde_json::from_str(&line(&mut r)).unwrap();
    assert_eq!(v, serde_json::json!({"cmd":"reload","id":9}));
    s.write_all(b"{\"re\":9,\"ok\":true}\n").unwrap();
    wait_for(&rx, |ev, _| {
        matches!(
            ev,
            Event::Reply {
                re: 9,
                ok: true,
                ..
            }
        )
    });

    // a newer host replaces the older one
    let (_s2, mut r2) = fake_host(&p);
    assert_eq!(line(&mut r2), r#"{"cmd":"state"}"#);
    wait_for(&rx, |ev, _| *ev == Event::Connected);
    let mut rest = String::new();
    assert_eq!(
        r.read_to_string(&mut rest).unwrap(),
        0,
        "the old host is let go"
    );
    assert!(link.send(&Cmd::Back));
    assert_eq!(line(&mut r2), r#"{"cmd":"back"}"#);

    drop(_s2);
    drop(r2);
    let st = wait_for(&rx, |ev, _| *ev == Event::Gone);
    assert!(!st.connected);
    assert!(!link.send(&Cmd::Back));

    link.close();
    assert!(!p.exists());
}

#[test]
fn a_stranger_is_turned_away() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("browser.sock");
    let (tx, rx) = mpsc::channel::<u32>();
    let tx = Mutex::new(tx);
    let link = Link::start(
        &p,
        Box::new(move |pid| {
            let _ = tx.lock().unwrap().send(pid);
            false
        }),
        Box::new(|_, _| {}),
    )
    .unwrap();
    let (_s, mut r) = fake_host(&p);
    let pid = rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(pid, std::process::id(), "the peer's pid is checked");
    let mut rest = String::new();
    assert_eq!(r.read_to_string(&mut rest).unwrap(), 0);
    assert!(!link.state().connected);
    assert!(!link.send(&Cmd::State));
}

#[test]
fn close_leaves_another_consoles_socket() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("browser.sock");
    let link = Link::start(&p, Box::new(|_| true), Box::new(|_, _| {})).unwrap();
    std::fs::remove_file(&p).unwrap();
    let (_l, _) = bind(&p).unwrap();
    link.close();
    assert!(p.exists());
}

#[test]
fn this_test_is_not_the_browser_app() {
    assert!(!from_browser_app(std::process::id()));
    assert_eq!(
        parent(std::process::id()),
        Some(std::os::unix::process::parent_id())
    );
    assert!(cmdline(std::process::id()).is_some_and(|a| !a.is_empty()));
}
