//! The oracle of the guide's three menu lists: the rows of the guide for a set of main rows and power rows, recorded
//! once and kept in `tests/data/guide_menu_oracle.json`. `lco_core::guide_menu` is held to the same file. A theme that says
//! nothing in `[guide]` (Lumen) has exactly these; NXE has them with what it says there. Set `LCO_BLESS_MENU_ORACLE=1` to write
//! the file again (only for a change of the rules on purpose); otherwise the test compares.

use lco_core::guide::{GuideContext, GuideSnapshot};
use lco_overlay::preview::{Preview, PreviewData};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

mod common;
use common::ids;

/// (case name, overlay, main ids, power rows (id, quit))
fn cases() -> Vec<(&'static str, bool, Vec<String>, Vec<(String, bool)>)> {
    let ids = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let pw = |v: &[(&str, bool)]| {
        v.iter()
            .map(|(a, q)| (a.to_string(), *q))
            .collect::<Vec<_>>()
    };
    let power = [
        ("power.sleep", false),
        ("power.restart", false),
        ("power.shutdown", false),
        ("power.quit", true),
    ];
    let full = [
        "nav.home",
        "nav.search",
        "nav.profile",
        "nav.library",
        "nav.figures",
        "nav.themes",
        "nav.power",
        "nav.controller-order",
        "nav.controller-settings",
        "nav.layout",
        "nav.settings",
        "nav.extensions",
    ];
    let thirty: Vec<String> = (0..30)
        .map(|i| {
            if i == 0 {
                "nav.home".to_string()
            } else {
                format!("nav.row{i}")
            }
        })
        .collect();
    let mut late_home: Vec<String> = (0..24).map(|i| format!("nav.row{i}")).collect();
    late_home.push("nav.home".into());
    late_home.push("nav.settings".into());
    let mut over: Vec<String> = (0..21).map(|i| format!("nav.row{i}")).collect();
    over.push("nav.home".into());
    over.push("nav.row21".into());
    over.push("nav.row22".into());
    over.push("nav.settings".into());
    // 23 rows fill the player's tab; Home is the 24th row: it is dropped, Quick launch still comes
    let mut home_dropped: Vec<String> = (0..23).map(|i| format!("nav.row{i}")).collect();
    home_dropped.push("nav.home".into());
    let quit_at = |n: usize| {
        let mut v: Vec<(String, bool)> = (0..10).map(|i| (format!("power.p{i}"), false)).collect();
        v[n].1 = true;
        v
    };
    vec![
        ("empty", false, vec![], vec![]),
        ("empty-overlay", true, vec![], vec![]),
        ("home-only", false, ids(&["nav.home"]), vec![]),
        ("home-only-overlay", true, ids(&["nav.home"]), vec![]),
        ("thirty", false, thirty.clone(), vec![]),
        ("thirty-overlay", true, thirty, vec![]),
        ("full", false, ids(&full), pw(&power)),
        ("full-overlay", true, ids(&full), pw(&power)),
        (
            "controllers",
            false,
            ids(&[
                "nav.home",
                "nav.profile",
                "nav.layout",
                "nav.controller-order",
                "nav.controller-settings",
                "nav.settings",
            ]),
            vec![],
        ),
        (
            "settings-extensions-power",
            false,
            ids(&["nav.home", "nav.settings", "nav.extensions"]),
            pw(&power),
        ),
        (
            "quit-0",
            true,
            ids(&["nav.home", "nav.settings"]),
            quit_at(0),
        ),
        (
            "quit-5",
            true,
            ids(&["nav.home", "nav.settings"]),
            quit_at(5),
        ),
        (
            "quit-7",
            true,
            ids(&["nav.home", "nav.settings"]),
            quit_at(7),
        ),
        (
            "quit-9-not-scanned",
            true,
            ids(&["nav.home", "nav.settings"]),
            quit_at(9),
        ),
        (
            "quit-5-console",
            false,
            ids(&["nav.home", "nav.settings"]),
            quit_at(5),
        ),
        ("home-after-cap", false, late_home, vec![]),
        ("home-at-cap", false, over, vec![]),
        ("home-dropped", false, home_dropped, vec![]),
    ]
}

fn data() -> PreviewData {
    let snap = GuideSnapshot {
        version: lco_core::guide::FORMAT_VERSION,
        profile_name: "Sam".into(),
        user_rows: vec![],
        settings_rows: vec![],
        favourites: vec![],
        recent: vec![],
        running: None,
        context: GuideContext::InGame,
        portrait: None,
        running_thumbnail: None,
        running_wide: None,
        power_rows: None,
        motion: Default::default(),
        page: String::new(),
        share: None,
    };
    PreviewData {
        game: None,
        snapshot: Some(snap),
        pads: 0,
        family: "xbox".into(),
    }
}

/// Every row id of a tab, by walking the cursor down it (it stays on the last one).
fn walk(p: &mut Preview, tab: i32) -> Vec<String> {
    p.open_on(tab, 0);
    p.settle();
    let first = p.cursor().1;
    if first.is_empty() {
        return vec![];
    }
    let mut ids = vec![first];
    for _ in 0..40 {
        p.key("down");
        p.settle();
        let id = p.cursor().1;
        if ids.contains(&id) {
            break;
        }
        ids.push(id);
    }
    ids
}

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn oracle() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/guide_menu_oracle.json")
}

/// The rows of a case, as the console and the overlay give them.
fn give(p: &Preview, overlay: bool, main: &[String], power: &[(String, bool)]) {
    p.set_overlay(overlay);
    let m: Vec<(&str, &str)> = main.iter().map(|i| (i.as_str(), i.as_str())).collect();
    let w: Vec<(&str, &str, bool)> = power
        .iter()
        .map(|(i, q)| (i.as_str(), i.as_str(), *q))
        .collect();
    p.set_main(&m);
    p.set_power(&w);
}

#[test]
fn a_theme_that_says_nothing_has_the_lists_the_oracle_recorded() {
    let style = repo().join("themes/lumen/overlay/overlay.slint");
    let lib = repo().join("themes/lco");
    let p = Preview::with_lib(&style, Some(&lib), 1920, 1080, data()).expect("the guide compiles");
    let mut out = serde_json::Map::new();
    for (name, overlay, main, power) in cases() {
        give(&p, overlay, &main, &power);
        out.insert(
            name.to_string(),
            json!({
                "overlay": overlay,
                "main": main,
                "power": power.iter().map(|(i, q)| json!([i, q])).collect::<Vec<_>>(),
                "player": ids(&p, "player"), "controllers": Vec::<String>::new(), "system": ids(&p, "system"),
            }),
        );
    }
    let now = serde_json::to_string_pretty(&Value::Object(out)).unwrap() + "\n";
    let file = oracle();
    if std::env::var_os("LCO_BLESS_MENU_ORACLE").is_some() || !file.exists() {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, &now).unwrap();
        println!("oracle written: {}", file.display());
    } else {
        let was = std::fs::read_to_string(&file).unwrap();
        assert_eq!(was, now, "the guide's lists differ from the oracle");
    }
}

/// NXE leaves the profile out and has one row "Power", the last one, for what is done to the computer and, at the very end of its
/// menu, for Quit. Its guide goes over every row of the lists it is given, each time they change.
#[test]
fn nxe_has_them_with_what_it_says_and_walks_every_row() {
    let style = repo().join("nxe/nxe/overlay/overlay.slint");
    let mut p = Preview::new(&style, 1920, 1080, data()).expect("the guide compiles");
    p.settle();
    let v: Value = serde_json::from_str(&std::fs::read_to_string(oracle()).unwrap()).unwrap();
    for (name, overlay, main, power) in cases() {
        give(&p, overlay, &main, &power);
        p.settle();
        let was = |tab: &str| -> Vec<String> {
            serde_json::from_value(v[name][tab].clone()).expect("the oracle has the case")
        };
        let mut player = was("player");
        player.retain(|id| id != "nav.profile");
        let (in_power, mut system): (Vec<_>, Vec<_>) = was("system")
            .into_iter()
            .partition(|id| power.iter().any(|(i, _)| i == id));
        if !in_power.is_empty() {
            system.push("power.menu".into());
        }
        // Quit is the last row of that menu, wherever the host has it; over a game it is not there
        let (quit, mut menu): (Vec<_>, Vec<_>) = in_power
            .into_iter()
            .partition(|id| power.iter().any(|(i, quit)| i == id && *quit));
        if !overlay {
            menu.extend(quit);
        }
        for (tab, prop, want) in [(2, "player", player), (3, "system", system)] {
            assert_eq!(ids(&p, prop), want, "{name}: {prop}");
            assert_eq!(walk(&mut p, tab), want, "{name}: the bar in {prop}");
        }
        // and nothing of it is lost: it stands in the menu of that row
        if !menu.is_empty() {
            assert!(p.small_menu("power.menu"));
            assert_eq!(ids(&p, "menu-items"), menu, "{name}: the menu of Power");
            p.small_menu("power.menu");
        }
    }
}
