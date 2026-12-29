//! The settings page "Hidden games" on a library and a Steam folder of the test's own. SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::live::captures::tests::{Rig, rig_with};
use crate::live::org::tests::PGA;
use lco_core::policy::{FixtureRoot, Marker, WritePolicy};
use slint::Model;

const SECRET: &str = "Secret Game";

/// Alpha is a game of Steam (77), Beta is not; `SECRET` is installed in Steam (88) and Lutris does not know it.
fn rig() -> Rig {
    let r = rig_with("_golden-api153", |tmp| {
        let root = tmp.join("lutris");
        std::fs::create_dir_all(root.join("games")).unwrap();
        let paths = LutrisPaths::for_data_dir(&root);
        let games = "INSERT INTO games (id, name, slug, runner, installed, playtime, service, service_id) VALUES
            (900001, 'Alpha', 'alpha', 'steam', 1, 0, 'steam', '77'),
            (900002, 'Beta', 'beta', 'linux', 1, 0, NULL, NULL);";
        rusqlite::Connection::open(&paths.pga_path)
            .unwrap()
            .execute_batch(&format!("{PGA}{games}"))
            .unwrap();
        let policy = WritePolicy::Fixture(FixtureRoot {
            root: root.canonicalize().unwrap(),
            marker: Marker {
                dir: root,
                copy: false,
            },
        });
        let writer = Writer::new(paths, tmp.join("backups"), policy);
        (Some(writer), None)
    });
    let steam = r.tmp.path().join("Steam");
    std::fs::create_dir_all(steam.join("config")).unwrap();
    std::fs::create_dir_all(steam.join("steamapps/common/secret")).unwrap();
    std::fs::write(
        steam.join("config/loginusers.vdf"),
        // the account 1, in the long form Steam writes there
        format!(
            "\"users\"\n{{\n\t\"{}\"\n\t{{\n\t\t\"MostRecent\"\t\t\"1\"\n\t}}\n}}\n",
            0x0110_0001_0000_0001u64
        ),
    )
    .unwrap();
    std::fs::write(
        steam.join("steamapps/appmanifest_88.acf"),
        format!("\"AppState\"\n{{\n\t\"name\"\t\t\"{SECRET}\"\n\t\"StateFlags\"\t\t\"4\"\n\t\"installdir\"\t\t\"secret\"\n}}\n"),
    )
    .unwrap();
    *r.live.hidden_page.world.borrow_mut() =
        Some((vec![steam], r.tmp.path().join("steam-hidden.json")));
    r
}

fn hide_in_steam(r: &Rig, apps: &str) {
    let d = r.tmp.path().join("Steam/userdata/1/config/cloudstorage");
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(
        d.join("cloud-storage-namespace-1.json"),
        format!(
            "[[\"user-collections.hidden\",{{\"value\":\"{{\\\"added\\\":[{apps}],\\\"removed\\\":[]}}\"}}]]"
        ),
    )
    .unwrap();
}

/// What the thread would do and bring; false: no look was due.
fn look(l: &Rc<Live>) -> bool {
    let Some(x) = l.hidden_due() else {
        return false;
    };
    let r = steam::follow(l.writer.as_ref().unwrap(), &x.roots, &x.file, x.on);
    l.hidden_looked(x.at, r);
    true
}

/// Looks until there is nothing more to see.
fn settle(l: &Rc<Live>) {
    for _ in 0..4 {
        if !look(l) {
            return;
        }
    }
    panic!("it never comes to rest");
}

fn hidden(l: &Live) -> Vec<String> {
    let rows = l.rows.borrow();
    let names = rows.iter().filter(|r| r.hidden).map(|r| r.name.clone());
    names.collect()
}

fn toasts(r: &Rig) -> Vec<String> {
    let Value::Model(m) = r.get("Toasts", "items") else {
        return vec![];
    };
    m.iter().map(|t| text(&field(&t, "text"))).collect()
}

fn page(r: &Rig) -> (Vec<Value>, Vec<(String, String)>) {
    r.live.go("settings", "hidden", "");
    let l = |v: Value| match v {
        Value::Model(m) => m.iter().collect(),
        _ => vec![],
    };
    let rows = l(field(&r.get("Forms", "current"), "rows"));
    let facts = (l(r.get("Forms", "facts")).iter())
        .map(|f| (text(&field(f, "label")), text(&field(f, "value"))))
        .collect();
    (rows, facts)
}

fn games_row(r: &Rig) -> (String, bool) {
    let row = &page(r).0[0];
    (text(&field(row, "text")), field(row, "enabled") == b(true))
}

#[test]
fn what_is_hidden_in_steam_is_hidden_here_and_the_page_says_so() {
    let r = rig();
    let l = &r.live;
    l.read_library();
    assert_eq!(games_row(&r), ("None".into(), false));
    // Steam was never asked: nothing is said about it, and only how a game is hidden stands beside the rows
    assert!(page(&r).1.is_empty());
    assert!(text(&r.get("Forms", "facts-foot")).contains("Hide game"));

    hide_in_steam(&r, "77,88,99");
    settle(l);
    assert_eq!(
        hidden(l),
        ["Alpha", SECRET],
        "the second one is new in Lutris"
    );
    assert_eq!(games_row(&r), ("2 games".into(), true));
    let facts = |a: &str, b: &str| {
        vec![
            ("Hidden there".to_string(), a.to_string()),
            ("Of them on this PC".to_string(), b.to_string()),
        ]
    };
    // (Alpha has no manifest here: Lutris has it, Steam does not)
    assert_eq!(page(&r).1, facts("3 games", "1"));
    assert!(!look(l), "nothing has changed since");

    // shown again in Steam
    hide_in_steam(&r, "88,99,100");
    settle(l);
    assert_eq!(hidden(l), [SECRET]);
    // the one that is on Home again is there without a new start
    assert_eq!(l.rows.borrow().iter().filter(|r| !r.hidden).count(), 2);

    // both are said, without a name, and only once the console has opened
    assert!(toasts(&r).is_empty());
    l.hidden_page.ticks.set(OPENED);
    said(
        &r,
        &[
            "2 games you hid in Steam are hidden here too. Find them in Settings, under Hidden games.",
            "1 game is no longer hidden in Steam, so not here either.",
        ],
    );
}

/// The notices that a tick of an open console gives.
fn said(r: &Rig, want: &[&str]) {
    let p = &r.live.hidden_page;
    let (hid, shown) = p.news.take();
    assert_eq!(news(hid, shown), want);
}

#[test]
fn the_words_go_with_the_number() {
    assert_eq!(
        news(1, 0),
        ["1 game you hid in Steam is hidden here too. Find it in Settings, under Hidden games."]
    );
    assert_eq!(
        news(0, 3),
        ["3 games are no longer hidden in Steam, so not here either."]
    );
    assert!(news(0, 0).is_empty());
}

#[test]
fn a_look_is_due_when_something_changed_and_nobody_plays() {
    let r = rig();
    let l = &r.live;
    l.read_library();
    // no list at all: one look, and then rest
    settle(l);
    assert!(l.hidden_due().is_none());
    hide_in_steam(&r, "77");
    assert!(l.hidden_due().is_some());
    // not while a game runs or starts, and not into another write
    *l.running.borrow_mut() = vec![lco_core::tracker::RunningGame {
        uuid: "u".into(),
        game_id: Some(900_002),
        name: "Beta".into(),
        wrapper_pid: 1,
        pids: vec![],
        starts: Default::default(),
        can_stop: true,
        steam_appid: None,
        steam: None,
        window_pids: vec![],
    }];
    assert!(l.hidden_due().is_none());
    l.running.borrow_mut().clear();
    l.writing.set(true);
    assert!(l.hidden_due().is_none());
    l.writing.set(false);
    settle(l);
    assert_eq!(hidden(l), ["Alpha"]);
    // the user shows it here: it stays, whatever is read anew
    l.writer
        .as_ref()
        .unwrap()
        .set_flag(900_001, Flag::Hidden, false)
        .unwrap();
    l.read_library();
    assert!(l.hidden_due().is_some(), "the library may have a new game");
    settle(l);
    assert!(hidden(l).is_empty());
}

#[test]
fn the_switch_gives_back_what_steam_hid() {
    let r = rig();
    let l = &r.live;
    let own = |id: i64| {
        let w = l.writer.as_ref().unwrap();
        w.set_flag(id, Flag::Hidden, true).unwrap();
    };
    own(900_002);
    hide_in_steam(&r, "77");
    l.read_library();
    settle(l);
    assert_eq!(hidden(l), ["Alpha", "Beta"]);
    let row = |k: usize| page(&r).0[k].clone();
    assert_eq!(text(&field(&row(1), "id")), "steam-hidden");
    assert_eq!(field(&row(1), "flag"), b(true));
    page(&r);
    l.form_set("steam-hidden", "false");
    assert_eq!(field(&row(1), "flag"), b(false));
    assert!(
        page(&r).1.is_empty(),
        "nothing is said of a list nobody follows"
    );
    settle(l);
    assert_eq!(hidden(l), ["Beta"], "what the user hid stays");
    l.form_set("steam-hidden", "true");
    settle(l);
    assert_eq!(hidden(l), ["Alpha", "Beta"]);
}

#[test]
fn the_row_opens_the_wall_and_b_comes_back() {
    let r = rig();
    let l = &r.live;
    let w = l.writer.as_ref().unwrap();
    l.read_library();
    page(&r);
    l.form_activate("hidden-games");
    assert_eq!(l.top().route, "settings", "there is none to show");
    w.set_flag(900_002, Flag::Hidden, true).unwrap();
    l.reread();
    page(&r);
    l.form_activate("hidden-games");
    assert_eq!(
        (l.top().route.as_str(), l.top().params.as_str()),
        ("hidden", "hidden")
    );
    let Value::Model(m) = r.get("Library", "games") else {
        panic!("no games");
    };
    let names: Vec<String> = m.iter().map(|g| text(&field(&g, "name"))).collect();
    assert_eq!(names, ["Beta"]);
    l.back();
    assert_eq!(
        (l.top().route.as_str(), l.top().params.as_str()),
        ("settings", "hidden")
    );
    assert_eq!(l.form_now().0, "hidden");
}
