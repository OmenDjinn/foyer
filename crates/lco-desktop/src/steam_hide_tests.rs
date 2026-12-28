use super::testkit::*;
use super::*;
use serde_json::json;
use std::sync::{Arc, Mutex};

fn skip() -> bool {
    if node_available() {
        return false;
    }
    eprintln!("node is not installed: script run skipped");
    true
}

#[test]
fn scripts_are_valid_javascript() {
    if skip() {
        return;
    }
    for alive in [true, false] {
        assert!(syntax_ok(&hide_script(alive)));
    }
    assert!(syntax_ok(&unhide_script(":1.5")));
    assert!(syntax_ok(&show_script(":1.5")));
}

#[test]
fn script_text_has_the_mode_and_the_known_captions() {
    assert!(hide_script(true).contains("const ALIVE = true;"));
    assert!(hide_script(false).contains("const ALIVE = false;"));
    assert!(hide_script(false).contains("\"Launching...\""));
    assert!(hide_script(true).contains("workspace.windowAdded.connect"));
    assert!(hide_script(true).contains("steamwebhelper"));
    assert!(hide_script(true).contains(&format!("const OWNER = \"{HIDE_BUS_NAME}\";")));
    assert!(hide_script(false).contains("NameHasOwner"));
}

#[test]
#[should_panic(expected = "unsafe service name")]
fn the_report_target_is_checked() {
    unhide_script("x\"); evil(");
}

#[test]
fn alive_mode_hides_every_steam_window_and_no_game_window() {
    if skip() {
        return;
    }
    let wins = json!([
        steam("Steam"),
        steam("Terms of Service"),
        {"resourceClass": "steam_app_730", "caption": "Game", "pid": 7},
        {"resourceClass": "org.kde.dolphin", "caption": "Files"},
        {"resourceClass": "steamwebhelper", "resourceName": "steamwebhelper", "caption": "web"},
    ]);
    let r = run(&hide_script(true), wins, "");
    let hidden: Vec<bool> = r["wins"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| {
            w["minimized"].as_bool().unwrap()
                && w["skipTaskbar"].as_bool().unwrap()
                && w["skipSwitcher"].as_bool().unwrap()
        })
        .collect();
    assert_eq!(hidden, [true, true, false, false, true]);
    assert_eq!(r["active"], -1);
}

#[test]
fn alive_mode_hides_windows_added_later_and_after_a_caption_change() {
    if skip() {
        return;
    }
    let after = "const w = addWindow({resourceClass: 'Steam', caption: 'Terms'}); const g = addWindow({resourceClass: 'steam_app_1'}); w.minimized = false; w.minimizedChanged.emit();";
    let r = run(&hide_script(true), json!([]), after);
    assert_eq!(
        r["wins"][0]["minimized"], true,
        "re-hidden when un-minimised"
    );
    assert_eq!(r["wins"][1]["minimized"], false);
}

const HIDDEN_STEAM: &str = r#"{"resourceClass": "steam", "caption": "Steam", "pid": 100}"#;

fn watched(after: &str) -> serde_json::Value {
    let wins = json!([serde_json::from_str::<serde_json::Value>(HIDDEN_STEAM).unwrap()]);
    run(&hide_script(true), wins, after)
}

#[test]
fn the_watchdog_asks_the_bus_for_the_console_name() {
    if skip() {
        return;
    }
    let r = watched("tick(true);");
    assert_eq!(
        json!(r["dbus"][0].as_array().unwrap()[..5]),
        json!([
            "org.freedesktop.DBus",
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus",
            "NameHasOwner",
            HIDE_BUS_NAME
        ])
    );
    assert_eq!(
        r["wins"][0]["skipTaskbar"], true,
        "owner alive: still hidden"
    );
}

#[test]
fn the_watchdog_lets_go_when_the_name_is_gone_twice() {
    if skip() {
        return;
    }
    // seen once, then one miss, then the name comes back: nothing happens
    let r = watched("tick(true); tick(false); tick(true); tick(false);");
    assert_eq!(
        r["wins"][0]["skipTaskbar"], true,
        "one miss at a time is a blip"
    );
    // two misses in a row after the name was seen: unhidden (stays minimised), and it stays
    // unhidden: handlers are off, so a new Steam window or a minimise is not touched
    let after = "tick(true); tick(false); tick(false); \
        const n = addWindow({resourceClass: 'steam', caption: 'Terms'}); \
        wins[0].minimized = false; wins[0].minimizedChanged.emit(); tick(false); tick(false);";
    let r = watched(after);
    assert_eq!(r["wins"][0]["skipTaskbar"], false);
    assert_eq!(r["wins"][0]["skipSwitcher"], false);
    assert_eq!(
        r["wins"][0]["minimized"], false,
        "not re-hidden after the release"
    );
    assert_eq!(
        r["wins"][1]["minimized"], false,
        "a new window is left alone"
    );
    assert_eq!(r["wins"][1]["skipTaskbar"], false);
    assert!(r["activations"].as_array().unwrap().is_empty());
}

#[test]
fn the_watchdog_touches_only_steam_windows_and_waits_out_the_start() {
    if skip() {
        return;
    }
    // no answer "true" yet: four misses in the grace period change nothing
    let r = watched("tick(false); tick(false); tick(false); tick(false);");
    assert_eq!(r["wins"][0]["skipTaskbar"], true, "within the grace period");
    // the name never showed up: after the grace period two misses release it
    let r = watched("for (let i = 0; i < 6; i++) tick(false);");
    assert_eq!(r["wins"][0]["skipTaskbar"], false);
    // a hidden non-Steam window is not given anything
    let wins = json!([
        serde_json::from_str::<serde_json::Value>(HIDDEN_STEAM).unwrap(),
        {"resourceClass": "org.kde.dolphin", "caption": "Files", "skipTaskbar": true, "skipSwitcher": true},
        {"resourceClass": "steam_app_9", "caption": "G", "skipTaskbar": true}
    ]);
    let r = run(
        &hide_script(false),
        wins,
        "tick(true); tick(false); tick(false);",
    );
    assert_eq!(r["wins"][0]["skipTaskbar"], false);
    assert_eq!(r["wins"][1]["skipTaskbar"], true);
    assert_eq!(r["wins"][2]["skipTaskbar"], true);
}

#[test]
fn the_watchdog_stops_its_timer_and_disconnects() {
    if skip() {
        return;
    }
    let r = watched(
        "tick(true); tick(false); tick(false); const n = dbus.length; tick(false); tick(false); if (dbus.length !== n) throw new Error('polled after release'); if (timers[0].active) throw new Error('timer still active'); if (added.length) throw new Error('windowAdded still connected'); if (!disconnected.length) throw new Error('window handlers kept');",
    );
    assert_eq!(r["wins"][0]["skipTaskbar"], false);
}

#[test]
fn dead_mode_hides_known_captions_and_raises_the_rest() {
    if skip() {
        return;
    }
    let wins = json!([
        steam("Steam"),
        steam("Friends List"),
        steam("Launching..."),
        steam("Steam - Sign in"),
    ]);
    let r = run(&hide_script(false), wins, "");
    for i in 0..3 {
        assert_eq!(r["wins"][i]["minimized"], true, "window {i}");
        assert_eq!(r["wins"][i]["skipTaskbar"], true);
    }
    assert_eq!(r["wins"][3]["minimized"], false);
    assert_eq!(r["wins"][3]["skipTaskbar"], false);
    assert_eq!(r["active"], 3);
}

#[test]
fn dead_mode_knows_its_windows_in_other_languages() {
    let script = hide_script(false);
    assert!(script.is_ascii());
    assert!(KNOWN_CAPTIONS.lines().all(|c| !c.contains(['"', '\\'])));
    if skip() {
        return;
    }
    let wins = json!([
        steam("Freundesliste"),
        steam("Wird gestartet\u{a0}…"),
        steam("Список друзей"),
        steam("スペシャル"),
        steam("Bei Steam anmelden"),
    ]);
    let r = run(&script, wins, "");
    for i in 0..4 {
        assert_eq!(r["wins"][i]["minimized"], true, "window {i}");
    }
    assert_eq!(r["activations"], json!([4]));
}

#[test]
fn dead_mode_waits_for_the_caption_of_a_new_window() {
    if skip() {
        return;
    }
    // a new window has no caption yet: neither hidden nor raised; then it gets one
    let after = "const w = addWindow({resourceClass: 'steam'}); const before = activations.length; w.caption = 'Steam'; w.captionChanged.emit(); const x = addWindow({resourceClass: 'steam'}); x.caption = 'License Agreement'; x.captionChanged.emit(); globalThis.b = before;";
    let r = run(&hide_script(false), json!([]), after);
    assert_eq!(r["wins"][0]["minimized"], true);
    assert_eq!(r["wins"][1]["minimized"], false);
    assert_eq!(r["active"], 1);
    assert_eq!(
        r["activations"],
        json!([1]),
        "only the unknown caption is raised"
    );
}

#[test]
fn dead_mode_does_not_raise_helper_windows_or_over_a_game() {
    if skip() {
        return;
    }
    let toast = json!({"resourceClass": "steam", "caption": "notificationtoasts_1_desktop", "normalWindow": true});
    let popup = json!({"resourceClass": "steam", "caption": "Some Popup", "normalWindow": false});
    let r = run(&hide_script(false), json!([toast, popup]), "");
    assert!(r["activations"].as_array().unwrap().is_empty());
    // a game is in front: a plain unknown caption waits, a license goes through
    let game = json!({"resourceClass": "steam_app_9", "caption": "G", "_active": true});
    let wins = json!([
        game,
        steam("Friends Chat"),
        steam("Steam License Agreement")
    ]);
    let r = run(&hide_script(false), wins, "");
    assert_eq!(r["activations"], json!([2]));
    // raised once, not on every caption change
    let after = "wins[0].captionChanged.emit(); wins[0].captionChanged.emit();";
    let wins = json!([steam("Steam Error")]);
    let r = run(&hide_script(false), wins, after);
    assert_eq!(r["activations"], json!([0]));
}

#[test]
fn the_show_script_skips_helper_windows() {
    if skip() {
        return;
    }
    let wins = json!([
        steam("Steam"),
        steam("notificationtoasts_1_desktop"),
        steam("Terms of Service"),
    ]);
    let r = run(&show_script(":1.5"), wins, "");
    assert_eq!(r["activations"], json!([0, 2]));
}

#[test]
fn the_unhide_script_touches_only_steam_windows() {
    if skip() {
        return;
    }
    let hidden = |c: &str| json!({"resourceClass": c, "minimized": true, "skipTaskbar": true, "skipSwitcher": true});
    let wins = json!([
        hidden("steam"),
        hidden("org.kde.dolphin"),
        hidden("steam_app_9")
    ]);
    let r = run(&unhide_script(":1.5"), wins, "");
    assert_eq!(
        r["wins"][0],
        json!({"minimized": true, "skipTaskbar": false, "skipSwitcher": false})
    );
    assert_eq!(
        r["wins"][1],
        json!({"minimized": true, "skipTaskbar": true, "skipSwitcher": true})
    );
    assert_eq!(
        r["wins"][2],
        json!({"minimized": true, "skipTaskbar": true, "skipSwitcher": true})
    );
    assert_eq!(r["dbus"][0][0], ":1.5");
    assert!(r["activations"].as_array().unwrap().is_empty());
}

#[test]
fn the_show_script_activates_dialogs_last_and_leaves_games_alone() {
    if skip() {
        return;
    }
    let hid = |mut v: serde_json::Value| {
        v["minimized"] = json!(true);
        v["skipTaskbar"] = json!(true);
        v
    };
    let wins = json!([
        hid(steam("Terms of Service")),
        hid(steam("Steam")),
        hid(json!({"resourceClass": "steam_app_5", "caption": "G"})),
    ]);
    let r = run(&show_script(":1.5"), wins, "");
    assert_eq!(
        r["activations"],
        json!([1, 0]),
        "the main window, then the dialog"
    );
    assert_eq!(r["active"], 0);
    assert_eq!(r["wins"][0]["minimized"], false);
    assert_eq!(r["wins"][1]["skipTaskbar"], false);
    assert_eq!(
        r["wins"][2]["minimized"], true,
        "a game window is not touched"
    );
}

#[derive(Default)]
struct Log(Arc<Mutex<Vec<String>>>);
struct Rec {
    log: Arc<Mutex<Vec<String>>>,
    fail_loads: Arc<Mutex<u32>>,
}
impl HideBackend for Rec {
    fn load_hide(&mut self, text: &str) -> Result<(), String> {
        let mut f = self.fail_loads.lock().unwrap();
        if *f > 0 {
            *f -= 1;
            return Err("no kwin".into());
        }
        let mode = if text.contains("ALIVE = true") {
            "alive"
        } else {
            "dead"
        };
        self.log.lock().unwrap().push(format!("load {mode}"));
        Ok(())
    }
    fn unload_hide(&mut self) -> Result<(), String> {
        self.log.lock().unwrap().push("unload".into());
        Ok(())
    }
    fn run_oneshot(&mut self, build: fn(&str) -> String) -> Result<(), String> {
        let t = build(":1.1");
        let what = if t.contains("activeWindow") {
            "show"
        } else {
            "unhide"
        };
        self.log.lock().unwrap().push(what.into());
        Ok(())
    }
}

fn hide() -> (SteamHide, Arc<Mutex<Vec<String>>>, Arc<Mutex<u32>>) {
    let l = Log::default();
    let fails = Arc::new(Mutex::new(0));
    let h = SteamHide::with_backend(Box::new(Rec {
        log: l.0.clone(),
        fail_loads: fails.clone(),
    }));
    (h, l.0, fails)
}

#[test]
fn set_is_idempotent_and_follows_the_plugin() {
    let (mut h, log, _) = hide();
    h.set(false, true);
    assert!(log.lock().unwrap().is_empty(), "nothing to undo");
    h.set(true, true);
    h.set(true, true);
    h.set(true, false);
    h.set(true, false);
    h.set(false, false);
    h.set(false, false);
    assert_eq!(
        *log.lock().unwrap(),
        ["load alive", "load dead", "unload", "unhide"]
    );
    assert!(!h.is_hiding());
}

#[test]
fn a_failed_load_is_retried_later_not_every_call() {
    let (mut h, log, fails) = hide();
    *fails.lock().unwrap() = 1;
    h.set(true, true);
    assert!(!h.is_hiding());
    h.set(true, true);
    assert!(log.lock().unwrap().is_empty(), "within the retry delay");
    h.not_before = Some(Instant::now());
    h.set(true, true);
    assert_eq!(*log.lock().unwrap(), ["load alive"]);
}

#[test]
fn a_failed_unload_is_retried() {
    let (mut h, log, _) = hide();
    h.set(true, true);
    h.backend = Box::new(FailUnload {
        log: log.clone(),
        left: 1,
    });
    h.set(false, true);
    assert!(!h.is_hiding(), "the name is gone, so it is not hiding");
    h.set(false, true);
    h.not_before = Some(Instant::now());
    h.set(false, true);
    assert!(!h.is_hiding());
    assert_eq!(
        *log.lock().unwrap(),
        ["load alive", "unload", "unload", "unhide"]
    );
}

#[test]
fn after_a_failed_unload_the_next_hide_loads_afresh() {
    let (mut h, log, _) = hide();
    h.set(true, true);
    h.backend = Box::new(FailUnload {
        log: log.clone(),
        left: 1,
    });
    h.set(false, true);
    assert!(!h.is_hiding());
    h.not_before = Some(Instant::now());
    h.set(true, true);
    assert!(h.is_hiding());
    assert_eq!(*log.lock().unwrap(), ["load alive", "unload"]);
    assert!(!h.stale);
}

struct FailUnload {
    log: Arc<Mutex<Vec<String>>>,
    left: u32,
}
impl HideBackend for FailUnload {
    fn load_hide(&mut self, _: &str) -> Result<(), String> {
        Ok(())
    }
    fn unload_hide(&mut self) -> Result<(), String> {
        self.log.lock().unwrap().push("unload".into());
        if self.left > 0 {
            self.left -= 1;
            return Err("bus".into());
        }
        Ok(())
    }
    fn run_oneshot(&mut self, _: fn(&str) -> String) -> Result<(), String> {
        self.log.lock().unwrap().push("unhide".into());
        Ok(())
    }
}

#[test]
fn show_steam_unloads_the_hide_and_shows() {
    let (mut h, log, _) = hide();
    h.set(true, true);
    h.show_steam();
    assert!(!h.is_hiding());
    assert_eq!(*log.lock().unwrap(), ["load alive", "unload", "show"]);
    // hiding can start again afterwards
    h.set(true, true);
    assert_eq!(log.lock().unwrap().last().unwrap(), "load alive");
}
