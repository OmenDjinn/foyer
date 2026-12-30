//! Steam's question which way to start a game, on the whole console, and "Start with..." in the game's menu. The folder of the
//! bridge is the test's own ([`Steam`]'s `own`). SPDX-License-Identifier: GPL-3.0-only

use super::*;
use crate::live::own_theme_tests::{Rig, games, rig};
use lco_core::steam_bridge::START_REQUEST;
use serde_json::json;

const KEY: &str = "3";
const APPID: u32 = 1_234_560;

/// The console with a Steam game (`KEY`, "Charlie") among its games.
fn console(theme: bool) -> Rig {
    let r = rig(theme);
    let l = &r.live;
    let mut all = games();
    all[2].runner = "steam".into();
    all[2].service = "steam".into();
    all[2].appid = APPID.to_string();
    *l.rows.borrow_mut() = all;
    l.remake();
    r
}

struct Folder(PathBuf);

impl Folder {
    fn of(l: &Live) -> Folder {
        let d = l.steam.own.clone().expect("a test has a folder of its own");
        assert_ne!(d, bridge::dir());
        assert_eq!(d, l.steam.dir);
        std::fs::create_dir_all(engine::dir(&d)).unwrap();
        Folder(d)
    }
    fn write(&self, name: &str, v: serde_json::Value) {
        std::fs::write(self.0.join(name), v.to_string()).unwrap();
    }
    fn read(&self, name: &str) -> Option<serde_json::Value> {
        let t = std::fs::read(self.0.join(name)).ok()?;
        Some(serde_json::from_slice(&t).unwrap())
    }
    /// What the plugin knows of the game's two starts.
    fn known(&self, start: i64) {
        let file = format!("steam-plugin/{}", engine::KNOWN_FILE);
        let apps = json!({ APPID.to_string(): { "start": start, "options": options() } });
        self.write(&file, json!({ "v": 1, "apps": apps }));
    }
    fn wish(&self) -> Option<serde_json::Value> {
        let file = self.read(&format!("steam-plugin/{}", engine::WISH_FILE))?;
        Some(file["apps"][APPID.to_string()].clone())
    }
    /// Steam works on the launch, and asks which way when `asks`.
    fn state(&self, asks: bool) {
        let mut a =
            json!({ "id": "9", "appid": APPID, "action": "LaunchApp", "task": "CreatingProcess" });
        if asks {
            a["task"] = START_REQUEST.into();
            a["request"] = START_REQUEST.into();
            a["starts"] = options();
            a["start"] = json!(-1);
        }
        let now = bridge::now_ms();
        self.write(
            "state.json",
            json!({ "v": 1, "at": now, "steam": true, "actions": [a] }),
        );
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn options() -> serde_json::Value {
    json!([
        { "index": 0, "type": 1, "token": "#Steam_LaunchOption_Game", "text": "Play Charlie" },
        { "index": 1, "type": 16, "token": "#Steam_LaunchOption_openxr", "text": "Play in VR" },
    ])
}

/// The rows of a list: label, note (or hint), and whether it is checked.
fn listed(v: &Value, note: &str) -> Vec<(String, String, bool)> {
    let row = |r: &Value| {
        let on = field(r, "checked") == b(true);
        (text(&field(r, "label")), text(&field(r, note)), on)
    };
    forms::items_of(v).iter().map(row).collect()
}

fn spec(r: &Rig, member: &str) -> Value {
    field(&r.get("Dialog", "spec"), member)
}

/// Steam asks, and the page is up.
fn asked(theme: bool) -> (Rig, Folder) {
    let r = console(theme);
    let f = Folder::of(&r.live);
    f.state(true);
    r.live.steam_tick();
    assert_eq!(r.get("Nav", "layer"), s("dialog"));
    (r, f)
}

#[test]
fn steams_question_is_a_page_of_the_console() {
    let (r, f) = asked(true);
    assert_eq!(spec(&r, "id"), s("steam-start"));
    assert_eq!(spec(&r, "title"), s("How do you want to start it?"));
    // which game: by the appid Steam gives, for the console started none
    assert_eq!(spec(&r, "subject-name"), s("Charlie"));
    assert_eq!(spec(&r, "subject-kind"), s("game"));
    let choices = spec(&r, "choices");
    assert_eq!(
        listed(&choices, "icon"),
        [
            ("Play".into(), "gamepad".into(), false),
            ("Play in VR".into(), "vr".into(), false)
        ]
    );
    assert_eq!(spec(&r, "choices-short"), b(true));
    assert_eq!(spec(&r, "tick-text"), s("Always use this option"));
    assert_eq!(spec(&r, "ticked"), b(false));
    // a theme that does not know the choices has them as buttons, and one more that calls it off
    let buttons: Vec<String> = forms::items_of(&spec(&r, "buttons"))
        .iter()
        .map(text)
        .collect();
    assert_eq!(buttons, ["Play", "Play in VR", "Cancel launch"]);

    // the box, then the second one
    let l = &r.live;
    l.dialog_ticked(true);
    assert_eq!(spec(&r, "ticked"), b(true));
    assert!(f.read("answer.json").is_none(), "a tick answers nothing");
    f.state(true);
    l.steam_tick();
    assert_eq!(spec(&r, "ticked"), b(true), "the next look leaves it");
    l.answered(1);
    assert_eq!(r.get("Nav", "layer"), s("none"));
    let a = f.read("answer.json").unwrap();
    assert_eq!(
        (&a["do"], &a["id"], &a["index"], &a["remember"]),
        (
            &json!("launch-option"),
            &json!("9"),
            &json!(1),
            &json!(true)
        )
    );
    // Steam goes on
    f.state(false);
    l.steam_tick();
    assert_eq!(r.get("Nav", "layer"), s("none"));
    assert!(f.read("answer.json").is_none());
}

#[test]
fn b_calls_the_launch_off() {
    let (r, f) = asked(false);
    // (B is the last button: `Dialog.cancel()` gives that one)
    assert_eq!(num(&spec(&r, "cancel-index")), 2.0);
    r.live.answered(2);
    let a = f.read("answer.json").unwrap();
    assert_eq!((&a["do"], &a["id"]), (&json!("cancel"), &json!("9")));
    assert_eq!(r.get("Nav", "layer"), s("none"));
}

#[test]
fn the_box_is_only_of_that_question() {
    let (r, f) = asked(true);
    let l = &r.live;
    // Steam goes on by itself (the launch was called off there): the page goes
    f.state(false);
    l.steam_tick();
    assert_eq!(r.get("Nav", "layer"), s("none"));
    l.ask("stop", "Stop?", "", &["Stop", "Cancel"]);
    let before = r.get("Dialog", "spec");
    assert_eq!(field(&before, "tick-text"), s(""));
    assert!(forms::items_of(&field(&before, "choices")).is_empty());
    l.dialog_ticked(true);
    assert_eq!(field(&r.get("Dialog", "spec"), "ticked"), b(false));
}

#[test]
fn the_menu_says_what_the_game_starts_with_and_changes_it() {
    let r = console(true);
    let l = &r.live;
    let f = Folder::of(l);
    let row = |k: &str| {
        let hint = l.starts_hint(k);
        assert!(l.context_menu(k));
        hint
    };
    assert_eq!(row(KEY), None, "the plugin has seen nothing of it yet");
    f.known(-1);
    assert_eq!(row(KEY).as_deref(), Some("Ask every time"));
    assert_eq!(row("1"), None, "no game of Steam's");

    l.open_layer("context-menu", KEY);
    l.invoke("game.start-with", KEY);
    assert_eq!(r.get("Nav", "layer"), s("submenu"));
    assert_eq!(r.get("Actions", "menu-title"), s("Start with"));
    let is = |on: usize| -> Vec<(String, String, bool)> {
        let words = ["Ask every time", "Play", "Play in VR"].iter().enumerate();
        let row = |(i, w): (usize, &&str)| (w.to_string(), String::new(), i == on);
        words.map(row).collect()
    };
    assert_eq!(listed(&r.get("Actions", "menu"), "hint"), is(0));
    // it is put down for the plugin, and shows at once: Steam may be closed
    l.invoke("starts.with:1", KEY);
    assert_eq!(f.wish(), Some(json!(1)));
    assert_eq!(listed(&r.get("Actions", "menu"), "hint"), is(2));
    assert_eq!(l.starts_hint(KEY).as_deref(), Some("Play in VR"));
    l.invoke("starts.ask", KEY);
    assert_eq!(f.wish(), Some(json!(-1)));
    assert_eq!(listed(&r.get("Actions", "menu"), "hint"), is(0));
    // B: the game's menu again, about the same game
    l.close_layer();
    assert_eq!(r.get("Nav", "layer"), s("context-menu"));
    assert_eq!(r.get("Actions", "menu-target-id"), s(KEY));

    // a game that has no such row opens nothing
    l.close_layers();
    l.open_layer("submenu", &format!("{MENU}1"));
    assert_eq!(r.get("Nav", "layer"), s("none"));
}

#[test]
fn steam_is_asked_what_it_remembers_only_while_the_plugin_is_there() {
    let r = console(true);
    let l = &r.live;
    let f = Folder::of(l);
    l.open_layer("context-menu", KEY);
    assert!(f.read("answer.json").is_none(), "no plugin");
    l.close_layers();
    f.state(false);
    l.open_layer("context-menu", "1");
    assert!(f.read("answer.json").is_none(), "no game of Steam's");
    l.close_layers();
    l.open_layer("context-menu", KEY);
    let a = f.read("answer.json").unwrap();
    assert_eq!(
        (&a["do"], &a["appid"], &a["id"]),
        (&json!("look-start"), &json!(APPID), &json!(""))
    );
}
