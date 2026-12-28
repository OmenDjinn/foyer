//! The oracle of the guide's three menu lists: what the guide drew for a set of main rows and power rows, recorded
//! once from the theme's own sort and kept in `tests/data/guide_menu_oracle.json`. The pure sort of
//! `lco_core::guide_menu` is held to the same file. Set `LCO_BLESS_MENU_ORACLE=1` to write it again (only for
//! a change of the rules on purpose); otherwise the test compares.

use lco_core::guide::{GuideContext, GuideSnapshot};
use lco_overlay::preview::{Preview, PreviewData};
use serde_json::{Value, json};
use std::path::Path;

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

/// Every row id of a tab, by walking the cursor down it (it wraps at the end).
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

#[test]
fn the_guide_lists_are_what_the_oracle_recorded() {
    let style = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../nxe/nxe/overlay/overlay.slint");
    let mut p = Preview::new(&style, 1920, 1080, data()).expect("the guide compiles");
    p.settle();
    let mut out = serde_json::Map::new();
    for (name, overlay, main, power) in cases() {
        p.set_overlay(overlay);
        let m: Vec<(&str, &str)> = main.iter().map(|i| (i.as_str(), i.as_str())).collect();
        let w: Vec<(&str, &str, bool)> = power
            .iter()
            .map(|(i, q)| (i.as_str(), i.as_str(), *q))
            .collect();
        p.set_main(&m);
        p.set_power(&w);
        p.settle();
        let tabs: Vec<Vec<String>> = (2..4).map(|t| walk(&mut p, t)).collect();
        out.insert(
            name.to_string(),
            json!({
                "overlay": overlay,
                "main": main,
                "power": power.iter().map(|(i, q)| json!([i, q])).collect::<Vec<_>>(),
                "player": tabs[0], "controllers": Vec::<String>::new(), "system": tabs[1],
            }),
        );
    }
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/guide_menu_oracle.json");
    let now = serde_json::to_string_pretty(&Value::Object(out)).unwrap() + "\n";
    if std::env::var_os("LCO_BLESS_MENU_ORACLE").is_some() || !file.exists() {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, &now).unwrap();
        println!("oracle written: {}", file.display());
    } else {
        let was = std::fs::read_to_string(&file).unwrap();
        assert_eq!(was, now, "the guide's lists differ from the oracle");
    }
}

fn ids_of(v: Option<slint_interpreter::Value>) -> Vec<String> {
    use slint::Model;
    let Some(slint_interpreter::Value::Model(m)) = v else {
        panic!("not a list")
    };
    m.iter()
        .map(|r| match r {
            slint_interpreter::Value::Struct(s) => match s.get_field("id") {
                Some(slint_interpreter::Value::String(i)) => i.to_string(),
                _ => String::new(),
            },
            _ => String::new(),
        })
        .collect()
}

/// The host's `GuideMenu` lists are the lists the oracle recorded, for every case and each time the rows change.
#[test]
fn the_hosts_lists_are_what_the_oracle_recorded() {
    let style = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../nxe/nxe/overlay/overlay.slint");
    let mut p = Preview::new(&style, 1920, 1080, data()).expect("the guide compiles");
    p.settle();
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/guide_menu_oracle.json");
    let v: Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    for (name, c) in v.as_object().unwrap() {
        let overlay = c["overlay"].as_bool().unwrap();
        let main: Vec<String> = serde_json::from_value(c["main"].clone()).unwrap();
        let power: Vec<(String, bool)> = c["power"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| (x[0].as_str().unwrap().into(), x[1].as_bool().unwrap()))
            .collect();
        p.set_overlay(overlay);
        let m: Vec<(&str, &str)> = main.iter().map(|i| (i.as_str(), i.as_str())).collect();
        let w: Vec<(&str, &str, bool)> = power
            .iter()
            .map(|(i, q)| (i.as_str(), i.as_str(), *q))
            .collect();
        p.set_main(&m);
        p.set_power(&w);
        for (prop, key) in [("player", "player"), ("system", "system")] {
            let want: Vec<String> = serde_json::from_value(c[key].clone()).unwrap();
            assert_eq!(
                ids_of(p.global_value("GuideMenu", prop)),
                want,
                "{name}: {prop}"
            );
        }
    }
}
