//! The settings page "Lutris" on two libraries and a Steam of the test's own. SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::live::captures::tests::{Rig, rig_with};
use crate::live::org::tests::PGA;
use lco_core::policy::{FixtureRoot, Marker, WritePolicy};
use slint::Model;

fn library(root: &Path, games: &str) -> LutrisPaths {
    std::fs::create_dir_all(root.join("games")).unwrap();
    let paths = LutrisPaths::for_data_dir(root);
    rusqlite::Connection::open(&paths.pga_path)
        .unwrap()
        .execute_batch(&format!("{PGA}{games}"))
        .unwrap();
    paths
}

/// Ours has Alpha, the system's Beta; both have Portal 2 of Steam. Steam has that and Hades.
fn rig() -> Rig {
    const ROW: &str = "INSERT INTO games (id, name, slug, runner, installed, playtime, configpath, service, service_id) VALUES";
    let r = rig_with("_golden-api153", |tmp| {
        let ours = library(
            &tmp.join("ours"),
            &format!(
                "{ROW} (900001, 'Alpha', 'alpha', 'linux', 1, 0, 'alpha-1', NULL, NULL), (900002, 'Portal 2', 'portal-2', 'steam', 1, 0, '', 'steam', '620');"
            ),
        );
        std::fs::write(
            tmp.join("ours/games/alpha-1.yml"),
            "game:\n  exe: /x/alpha\n",
        )
        .unwrap();
        let policy = WritePolicy::Fixture(FixtureRoot {
            root: tmp.canonicalize().unwrap(),
            marker: Marker {
                dir: tmp.into(),
                copy: false,
            },
        });
        (Some(Writer::new(ours, tmp.join("backups"), policy)), None)
    });
    let tmp = r.tmp.path();
    let system = library(
        &tmp.join("system"),
        &format!(
            "{ROW} (900001, 'Beta', 'beta', 'linux', 1, 0, 'beta-1', NULL, NULL), (900002, 'Portal Two', 'portal-2', 'steam', 1, 0, '', 'steam', '620');"
        ),
    );
    std::fs::write(
        tmp.join("system/games/beta-1.yml"),
        "game:\n  exe: /x/beta\n",
    )
    .unwrap();
    std::fs::create_dir_all(tmp.join("system/runners")).unwrap();
    std::fs::write(tmp.join("system/runners/wine.yml"), "wine:\n  version: w\n").unwrap();
    let steam = tmp.join("Steam");
    std::fs::create_dir_all(steam.join("steamapps/common")).unwrap();
    for (app, name) in [(620, "Portal 2"), (1_145_360, "Hades")] {
        install(&steam, app, name);
    }
    *r.live.lutris_page.world.borrow_mut() = Some(World {
        steam: vec![steam],
        kept: tmp.join("kept.json"),
        system: Some(system),
    });
    r.live.read_library();
    r
}

fn install(steam: &Path, app: u32, name: &str) {
    std::fs::write(
        steam.join(format!("steamapps/appmanifest_{app}.acf")),
        format!("\"AppState\"\n{{\n\t\"name\"\t\t\"{name}\"\n\t\"StateFlags\"\t\t\"4\"\n\t\"installdir\"\t\t\"{name}\"\n}}\n"),
    )
    .unwrap();
}

/// What the thread would do and bring; false: no look was due.
fn steam_look(l: &Rc<Live>) -> bool {
    let Some((at, job)) = l.steam_games_due() else {
        return false;
    };
    let r = job(l.writer.as_ref().unwrap());
    l.steam_games_looked(at, r);
    true
}

fn sync_look(l: &Rc<Live>, all: bool) -> bool {
    let Some((at, job)) = l.lutris_sync_due(all) else {
        return false;
    };
    let r = job(l.writer.as_ref().unwrap());
    l.lutris_synced(at, all, r);
    true
}

fn names(l: &Live) -> Vec<String> {
    let mut n: Vec<String> = l.rows.borrow().iter().map(|r| r.name.clone()).collect();
    n.sort();
    n
}

fn page(r: &Rig) -> Vec<Value> {
    r.live.go("settings", PAGE, "");
    match field(&r.get("Forms", "current"), "rows") {
        Value::Model(m) => m.iter().collect(),
        _ => vec![],
    }
}

fn ids(r: &Rig) -> Vec<String> {
    page(r).iter().map(|x| text(&field(x, "id"))).collect()
}

fn facts(r: &Rig) -> Vec<(String, String)> {
    page(r);
    let Value::Model(m) = r.get("Forms", "facts") else {
        return vec![];
    };
    m.iter()
        .map(|f| (text(&field(&f, "label")), text(&field(&f, "value"))))
        .collect()
}

#[test]
fn the_page_has_its_rows_in_the_order_that_was_chosen() {
    let r = rig();
    assert_eq!(ids(&r), [OPTIONS, IMPORT, STEAM, SYNC, WINDOW]);
    // without a second Lutris there is nothing to import from or to sync with
    r.live
        .lutris_page
        .world
        .borrow_mut()
        .as_mut()
        .unwrap()
        .system = None;
    assert_eq!(ids(&r), [OPTIONS, STEAM, WINDOW]);
    let on = |id: &str| {
        let row = page(&r).into_iter().find(|x| text(&field(x, "id")) == id);
        field(&row.unwrap(), "flag") == b(true)
    };
    assert!(on(STEAM), "on by default");
}

#[test]
fn what_is_installed_in_steam_comes_in_unless_it_is_turned_off() {
    let r = rig();
    let l = &r.live;
    assert!(steam_look(l));
    assert_eq!(names(l), ["Alpha", "Hades", "Portal 2"]);
    assert!(!steam_look(l), "nothing has changed since");
    assert_eq!(
        l.lutris_page.news.take(),
        ["1 game from Steam came into your library."]
    );
    assert!(facts(&r).contains(&("Installed in Steam".into(), "2".into())));
    assert!(l.lutris_flag(STEAM, false));
    install(&r.tmp.path().join("Steam"), 400, "Portal");
    assert!(!steam_look(l));
    assert!(!names(l).contains(&"Portal".to_string()));
}

#[test]
fn both_libraries_hold_the_same_games_when_somebody_wants_it() {
    let r = rig();
    let l = &r.live;
    steam_look(l);
    // what is asked first
    let p = {
        let (_, theirs) = l.both_libraries().unwrap();
        let w = l.writer.as_ref().unwrap();
        sync::look(w, &w.beside(theirs)).unwrap()
    };
    assert_eq!(
        question(&p).lines().take(3).collect::<Vec<_>>(),
        [
            "1 game is in both and stays once, all from Steam.",
            "1 game comes to Foyer.",
            "2 games go to the Lutris of your system."
        ]
    );
    l.lutris_sync_look();
    assert_eq!(names(l).len(), 3, "off: nothing happens");
    assert!(l.shared.set_lutris_sync(true));
    while sync_look(l, false) {}
    assert_eq!(names(l), ["Alpha", "Beta", "Hades", "Portal 2"]);
    assert!(facts(&r).contains(&("Also in the system's Lutris".into(), "4".into())));
    assert!(
        l.lutris_page
            .news
            .take()
            .iter()
            .any(|t| t == "1 game came from the Lutris of your system.")
    );

    // turned off, and the page says nothing of it any more
    assert!(l.lutris_flag(SYNC, false) && !l.shared.lutris_sync());
    assert!(!facts(&r).iter().any(|f| f.0.contains("system's")));
}

#[test]
fn many_gone_at_once_are_asked_about() {
    let r = rig();
    let l = &r.live;
    steam_look(l);
    l.shared.set_lutris_sync(true);
    while sync_look(l, false) {}
    let system = r.tmp.path().join("system/pga.db");
    rusqlite::Connection::open(system)
        .unwrap()
        .execute("DELETE FROM games WHERE name != 'Beta'", [])
        .unwrap();
    l.lutris_page.news.take();
    // (the file may have the same date as before: within one tick of the clock)
    l.lutris_page.sync_seen.take();
    sync_look(l, false);
    assert_eq!(names(l).len(), 4, "nothing was changed");
    assert_eq!(
        l.lutris_page.news.take(),
        [
            "3 games are gone in the Lutris of your system. Nothing was changed: see Settings, under Lutris."
        ]
    );
    assert!(ids(&r).contains(&GONE.to_string()));
    sync_look(l, true);
    assert_eq!(names(l), ["Beta"]);
    assert!(!ids(&r).contains(&GONE.to_string()));
}
