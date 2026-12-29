use super::*;
use std::sync::Arc;

#[test]
fn the_pid_script_lists_every_pid_and_reports() {
    let t = kwin_script_pids_report(&[12, 345], ":1.77");
    assert!(t.contains("const pids = [12,345];"));
    assert!(t.contains("w.normalWindow") && t.contains("\":1.77\""));
}

#[test]
fn the_game_script_never_picks_a_steam_window() {
    use crate::steam_hide::testkit::*;
    use serde_json::json;
    if !node_available() {
        return;
    }
    let s = kwin_script_game_report(&[100, 200], Some(730), ":1.7");
    assert!(syntax_ok(&s));
    // Steam first (pid in the list), then a game window of an unlisted pid with the app class,
    // then a plain window of a listed pid
    let wins = json!([
        {"resourceClass": "steam", "pid": 100, "minimized": true},
        {"resourceClass": "steam_app_730", "pid": 999},
        {"resourceClass": "wine", "pid": 200},
        {"resourceClass": "steamwebhelper", "pid": 100},
    ]);
    let r = run(&s, wins.clone(), "");
    assert_eq!(r["active"], 1, "the class match wins");
    assert_eq!(r["dbus"][0][4], 2);
    // without the app id, the game window of a listed pid is chosen, never Steam
    let s = kwin_script_game_report(&[100, 200], None, ":1.7");
    assert_eq!(run(&s, wins.clone(), "")["active"], 2);
    // only Steam windows: nothing is raised and the report says so
    let only = json!([{"resourceClass": "steam", "pid": 100}]);
    let r = run(&s, only, "");
    assert_eq!(r["active"], -1);
    assert_eq!(r["dbus"][0][4], 0);
    // the newest of equal candidates
    let two = json!([{"resourceClass": "a", "pid": 200}, {"resourceClass": "b", "pid": 200}]);
    assert_eq!(run(&s, two, "")["active"], 1);
}

#[test]
fn the_look_script_only_says_whether_the_game_has_a_window() {
    use crate::steam_hide::testkit::{node_available, run, syntax_ok};
    use serde_json::json;
    if !node_available() {
        eprintln!("node not installed: skipped");
        return;
    }
    let s = kwin_script_look_report(&[100, 200], Some(42), ":1.7");
    assert!(syntax_ok(&s), "{s}");
    assert!(!s.contains("activeWindow"), "it must not touch anything");
    let has = |wins: serde_json::Value| {
        let r = run(&s, wins, "");
        assert_eq!(r["activations"], json!([]));
        assert_eq!(r["dbus"].as_array().unwrap().len(), 1);
        r["dbus"][0][4] == FOUND_RAISED
    };
    assert!(has(
        json!([{"resourceClass": "other", "pid": 7}, {"resourceClass": "game", "pid": 200}])
    ));
    assert!(has(
        json!([{"resourceClass": "steam_app_42", "pid": 7, "minimized": true}])
    ));
    // a window that is not a normal one still is one: the game is not closing
    assert!(has(
        json!([{"resourceClass": "game", "pid": 100, "normalWindow": false}])
    ));
    // the game closed its window: other programs, Steam under one of its pids, a window on its way out
    assert!(!has(json!([])));
    assert!(!has(json!([{"resourceClass": "lutris-console", "pid": 7}])));
    assert!(!has(json!([{"resourceClass": "steam", "pid": 100}])));
    assert!(!has(
        json!([{"resourceClass": "steam_app_42", "pid": 100, "deleted": true}])
    ));
    // without an app id only the pids count
    let s = kwin_script_look_report(&[], None, ":1.7");
    let r = run(&s, json!([{"resourceClass": "", "pid": 7}]), "");
    assert_eq!(r["dbus"][0][4], FOUND_NONE);
}

#[test]
#[should_panic(expected = "unsafe service name")]
fn the_look_scripts_report_target_is_checked_too() {
    kwin_script_look_report(&[1], None, ":1.1\"); evil(\"");
}

#[test]
fn the_shows_script_says_how_much_of_the_screen_a_game_has() {
    use crate::steam_hide::testkit::{node_available, run, syntax_ok};
    use serde_json::{Value, json};
    if !node_available() {
        eprintln!("node not installed: skipped");
        return;
    }
    let s = kwin_script_shows_report(&[100, 200], Some(42), ":1.7");
    assert!(syntax_ok(&s), "{s}");
    assert!(!s.contains("activeWindow"), "it must not touch anything");
    // a window of the game on a screen of 2560x1440, and what is special about it
    let win = |w: u32, h: u32, more: Value| {
        let mut v = json!({"resourceClass": "steam_app_42", "pid": 7, "fullScreen": false,
            "frameGeometry": {"x": 0, "y": 0, "width": w, "height": h},
            "output": {"geometry": {"x": 0, "y": 0, "width": 2560, "height": 1440}}});
        let more = more.as_object().unwrap().clone();
        v.as_object_mut().unwrap().extend(more);
        v
    };
    let shows = |wins: Value| {
        let r = run(&s, wins, "");
        assert_eq!(r["activations"], json!([]));
        assert_eq!(r["dbus"].as_array().unwrap().len(), 1);
        r["dbus"][0][4].as_i64().unwrap()
    };
    let (nothing, part, full) = (0, 1, 2);
    assert_eq!(shows(json!([])), nothing);
    // it fills its screen: as KWin sees it, without borders, or with a panel beside it
    assert_eq!(
        shows(json!([win(1280, 720, json!({"fullScreen": true}))])),
        full
    );
    assert_eq!(shows(json!([win(2560, 1440, json!({}))])), full);
    assert_eq!(shows(json!([win(2560, 1396, json!({}))])), full);
    // a picture while the game loads, a launcher, a wide strip
    assert_eq!(shows(json!([win(800, 450, json!({}))])), part);
    assert_eq!(shows(json!([win(2560, 700, json!({}))])), part);
    // the small ones of Wine's own, and what nobody can see
    assert_eq!(shows(json!([win(1, 1, json!({}))])), nothing);
    assert_eq!(shows(json!([win(300, 40, json!({}))])), nothing);
    for hidden in ["minimized", "hidden", "deleted"] {
        let w = win(2560, 1440, json!({hidden: true, "fullScreen": true}));
        assert_eq!(shows(json!([w])), nothing, "{hidden}");
    }
    // the game behind its launcher counts, in either order
    let (big, small) = (win(2560, 1440, json!({})), win(800, 450, json!({})));
    assert_eq!(shows(json!([big, small])), full);
    assert_eq!(shows(json!([small, big])), full);
    // other programs and Steam, also under one of the game's pids
    let other = json!({"resourceClass": "firefox", "fullScreen": true});
    assert_eq!(shows(json!([win(2560, 1440, other)])), nothing);
    let steam = json!({"resourceClass": "steam", "pid": 100, "fullScreen": true});
    assert_eq!(shows(json!([win(2560, 1440, steam)])), nothing);
    let by_pid = json!({"resourceClass": "game", "pid": 200});
    assert_eq!(shows(json!([win(2560, 1440, by_pid)])), full);
    // a window on no screen yet
    let nowhere = json!({"output": null});
    assert_eq!(shows(json!([win(2560, 1440, nowhere)])), part);
}

#[test]
#[should_panic(expected = "unsafe service name")]
fn the_shows_scripts_report_target_is_checked_too() {
    kwin_script_shows_report(&[1], None, ":1.1\"); evil(\"");
}

#[test]
fn the_game_script_names_the_app_class() {
    let t = kwin_script_game_report(&[1], Some(42), ":1.1");
    assert!(t.contains("const appClass = \"steam_app_42\";"));
    assert!(kwin_script_pids_report(&[1], ":1.1").contains("const appClass = \"\";"));
}

struct Shared(Arc<FakeActivator>);
impl ActivationStrategy for Shared {
    fn strategy(&self) -> Strategy {
        self.0.strategy()
    }
    fn activate(&self, mode: &Mode) -> Result<(), String> {
        self.0.activate(mode)
    }
}

fn fake(fail: bool, s: Strategy) -> Arc<FakeActivator> {
    Arc::new(FakeActivator {
        fail_with: fail.then(|| "boom".to_owned()),
        reports: Some(s),
        ..Default::default()
    })
}
#[test]
fn runner_reply_decodes_with_either_integer_type() {
    // KWin sends i (checked against the real thing); u is accepted as well
    let props = super::Props::new();
    fn reply<B: zbus::export::serde::Serialize + zbus::zvariant::DynamicType>(
        body: &B,
    ) -> zbus::Message {
        zbus::message::Message::method_return(
            &zbus::message::Message::method_call("/a", "B")
                .unwrap()
                .build(&())
                .unwrap()
                .header(),
        )
        .unwrap()
        .build(body)
        .unwrap()
    }
    let i = reply(&(vec![(
        "0_x".to_string(),
        "T".to_string(),
        "".to_string(),
        0i32,
        1.0f64,
        props.clone(),
    )],));
    assert_eq!(
        super::decode_matches(&i).unwrap(),
        [("0_x".into(), "T".into())]
    );
    let u = reply(&(vec![(
        "0_y".to_string(),
        "U".to_string(),
        "".to_string(),
        0u32,
        1.0f64,
        props,
    )],));
    assert_eq!(
        super::decode_matches(&u).unwrap(),
        [("0_y".into(), "U".into())]
    );
}

#[test]
fn falls_through_to_second() {
    let (a, b) = (
        fake(true, Strategy::KwinScript),
        fake(false, Strategy::WindowsRunner),
    );
    let c = Chain::new(vec![
        Box::new(Shared(a.clone())),
        Box::new(Shared(b.clone())),
    ])
    .with_debounce(Duration::ZERO);
    assert_eq!(
        c.bring_to_front(),
        ActivationResult::Requested(Strategy::WindowsRunner)
    );
    assert_eq!((a.count(), b.count()), (1, 1));
}

#[test]
fn all_fail_lists_reasons() {
    let a = fake(true, Strategy::KwinScript);
    let c = Chain::new(vec![Box::new(Shared(a))]).with_debounce(Duration::ZERO);
    match c.bring_to_front() {
        ActivationResult::Failed(r) => assert_eq!(r.len(), 1),
        other => panic!("{other:?}"),
    }
}

#[test]
fn debounce_skips_second_call() {
    let a = fake(false, Strategy::KwinScript);
    let c = Chain::new(vec![Box::new(Shared(a.clone()))]).with_debounce(Duration::from_secs(60));
    assert!(matches!(c.bring_to_front(), ActivationResult::Requested(_)));
    assert_eq!(c.bring_to_front(), ActivationResult::Debounced);
    assert_eq!(a.count(), 1);
}

#[test]
fn idle_script_gates_on_the_active_window() {
    let s = kwin_script_source_mode(4242, &Mode::IfIdle(vec![7, 9]));
    assert!(s.contains("const ended = [7,9];"));
    assert!(s.contains("!a || a.desktopWindow || a.dock"));
    assert!(s.contains("demandsAttention = true"));
    // the unconditional script has no gate
    let always = kwin_script_source(4242);
    assert!(!always.contains("activeWindow;") && always.contains("!(true)"));
}

#[test]
fn runner_refuses_conditional_mode() {
    let r = WindowsRunner::new("x").activate(&Mode::IfIdle(vec![]));
    assert!(r.is_err());
}

#[test]
fn the_reporting_script_tells_the_caller_what_it_found() {
    let s = kwin_script_source_report(4242, &Mode::Always, ":1.77");
    assert!(s.contains("callDBus(\":1.77\", \"/org/lutris_console/Activate\""));
    assert!(s.contains("state = 2;") && s.contains("let state = 0;"));
    let idle = kwin_script_source_report(4242, &Mode::IfIdle(vec![]), ":1.77");
    assert!(
        idle.contains("if (state < 1) state = 1;"),
        "a gated window is reported too"
    );
    // the plain script has no report and no state
    assert!(!kwin_script_source(4242).contains("state"));
}

#[test]
#[should_panic(expected = "unsafe service name")]
fn the_report_target_is_never_interpolated_unchecked() {
    kwin_script_source_report(1, &Mode::Always, "x\"); evil(");
}

#[test]
fn script_matches_pid_only() {
    let s = kwin_script_source(4242);
    assert!(s.contains("w.pid == 4242") && s.contains("activeWindow = w"));
}

#[test]
fn one_script_at_a_time() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("lock");
    let on = |limit| {
        let path = path.clone();
        move || Turn::on(Ok(path), Duration::from_millis(limit))
    };
    let first = on(5000)();
    let (tx, rx) = std::sync::mpsc::channel();
    let next = on(5000);
    let second = std::thread::spawn(move || {
        let _turn = next();
        tx.send(()).unwrap();
    });
    let ms = Duration::from_millis;
    assert!(rx.recv_timeout(ms(100)).is_err(), "it waits for the first");
    drop(first);
    rx.recv_timeout(ms(3000)).expect("its turn");
    second.join().unwrap();
    // one that hangs does not hold the others up for ever
    let _hangs = on(5000)();
    let t = Instant::now();
    let _turn = on(50)();
    assert!(t.elapsed() >= ms(50) && t.elapsed() < ms(3000));
}
