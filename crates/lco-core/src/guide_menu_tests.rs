use super::*;
use serde_json::Value;

fn f<'a>(id: &'a str, group: &'a str) -> Fact<'a> {
    Fact {
        id,
        group,
        hint: "",
        quit: false,
    }
}

fn names(l: &[Slot], main: &[String], power: &[(String, bool)]) -> Vec<String> {
    l.iter()
        .map(|s| match s {
            Slot::Main(i) => main[*i].clone(),
            Slot::Power(i) => power[*i].0.clone(),
            Slot::Quick => "quick".into(),
            Slot::HotPlayer(i) => format!("hot-player-{i}"),
            Slot::HotSystem(i) => format!("hot-system-{i}"),
        })
        .collect()
}

/// What the old theme drew for every recorded case (`guide_menu_oracle.json`, made by the lco-overlay test).
#[test]
fn the_sort_gives_what_the_old_theme_drew() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../lco-overlay/tests/data/guide_menu_oracle.json");
    let v: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let cases = v.as_object().unwrap();
    assert!(cases.len() >= 15);
    // 1.27: the theme has no Controllers tab, so the oracle keeps `controllers` empty; the pure sort still
    // fills its list (the host leaves it out), which the caps test below covers.
    for (name, c) in cases {
        let overlay = c["overlay"].as_bool().unwrap();
        let main: Vec<String> = c["main"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_str().unwrap().to_string())
            .collect();
        let power: Vec<(String, bool)> = c["power"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| (x[0].as_str().unwrap().to_string(), x[1].as_bool().unwrap()))
            .collect();
        let mf: Vec<Fact> = main.iter().map(|i| f(i, "main")).collect();
        let pf: Vec<Fact> = power
            .iter()
            .map(|(i, q)| Fact {
                quit: *q,
                ..f(i, "power")
            })
            .collect();
        let got = sort(&mf, &pf, overlay);
        for (tab, list) in [("player", &got.player), ("system", &got.system)] {
            let want: Vec<String> = c[tab]
                .as_array()
                .unwrap()
                .iter()
                .map(|x| x.as_str().unwrap().to_string())
                .collect();
            assert_eq!(names(list, &main, &power), want, "{name}: {tab}");
        }
    }
}

#[test]
fn the_caps_are_24_23_and_8() {
    let ids: Vec<String> = (0..40).map(|i| format!("nav.r{i}")).collect();
    let m: Vec<Fact> = ids.iter().map(|i| f(i, "main")).collect();
    assert_eq!(sort(&m, &[], true).player.len(), 23);
    assert_eq!(sort(&m, &[], true).player[22], Slot::Main(22));
    // 9 settings rows: 8 stand
    let s: Vec<Fact> = (0..9).map(|_| f("nav.settings", "main")).collect();
    assert_eq!(sort(&s, &[], true).system.len(), 8);
    let c: Vec<Fact> = (0..9).map(|_| f("nav.layout", "main")).collect();
    assert_eq!(sort(&c, &[], true).controllers.len(), 8);
    // the power rows are not capped
    let p: Vec<Fact> = (0..12).map(|_| f("power.x", "power")).collect();
    assert_eq!(sort(&s, &p, true).system.len(), 8 + 12);
}

#[test]
fn the_quit_row_goes_only_over_a_game_and_only_when_scanned() {
    let at = |n: usize| -> Vec<Fact<'static>> {
        (0..10)
            .map(|i| Fact {
                quit: i == n,
                ..f("p", "power")
            })
            .collect()
    };
    for (n, gone) in [(0, true), (7, true), (8, false), (9, false)] {
        let over = sort(&[], &at(n), true).system;
        assert_eq!(over.len(), if gone { 9 } else { 10 }, "quit at {n}");
        assert_eq!(over.contains(&Slot::Power(n)), !gone, "quit at {n}");
        assert_eq!(
            sort(&[], &at(n), false).system.len(),
            10,
            "console, quit at {n}"
        );
    }
}

#[test]
fn quick_launch_follows_home_and_counts_in_the_cap() {
    let home = [f("nav.home", "main"), f("nav.profile", "main")];
    assert_eq!(
        sort(&home, &[], false).player,
        [Slot::Main(0), Slot::Quick, Slot::Main(1)]
    );
    assert_eq!(
        sort(&home, &[], true).player,
        [Slot::Main(0), Slot::Main(1)]
    );
    // Home is the 24th row and the tab is full: Home goes, Quick launch comes
    let mut v: Vec<Fact> = (0..23).map(|_| f("nav.x", "main")).collect();
    v.push(f("nav.home", "main"));
    let l = sort(&v, &[], false).player;
    assert_eq!((l.len(), l[23]), (24, Slot::Quick));
    // Home is the 25th row: not looked at
    v.insert(0, f("nav.x", "main"));
    assert!(!sort(&v, &[], false).player.contains(&Slot::Quick));
}

#[test]
fn only_a_place_of_the_app_has_no_icon() {
    assert!(blank_icon("main", "nav.home", ""));
    assert!(!blank_icon("main", "nav.playing", ""));
    assert!(!blank_icon("main", "nav.x", "3"));
    assert!(!blank_icon("power", "power.sleep", ""));
}

#[test]
fn the_words() {
    assert_eq!(tabs("")[2], "Home");
    assert_eq!(
        tabs("Sam"),
        ["Favourites", "Games", "Sam", "Controllers", "System"]
    );
    assert_eq!(empty_texts().len(), 5);
    assert_eq!(empty_texts()[3], "No controller pages");
    assert_eq!(shelves("")[2], ("All".to_string(), "library"));
    assert_eq!(shelves("Racing")[2].0, "Racing");
    assert_eq!(shelves("")[0], ("Games".to_string(), "play-circle"));
    assert_eq!(
        shelf_empty_texts(),
        ["Nothing played yet", "No favourites yet", "No games yet"]
    );
    assert_eq!(quick_label(), "Quick launch");
}

#[test]
fn the_cursor_reference() {
    let ids: Vec<String> = (0..130).map(|i| format!("g{i}")).collect();
    let r: Vec<&str> = ids.iter().map(|s| s.as_str()).collect();
    assert_eq!(find_capped(&r, "g127"), Some(127));
    assert_eq!(find_capped(&r, "g128"), None);
    assert_eq!(keep_one("g3", &r, 9), 3);
    // gone: the old number, in range
    assert_eq!(keep_one("zz", &r[..5], 9), 4);
    assert_eq!(keep_one("g129", &r, 129), 129);
    // an empty tab keeps its row for when the rows come back
    assert_eq!(keep_one("g3", &[], 6), 6);
}

#[test]
fn the_tabs_come_by_kind_with_share_before_system() {
    assert_eq!(
        tab_kinds(false),
        ["favourites", "games", "player", "system"]
    );
    assert_eq!(
        tab_kinds(true),
        ["favourites", "games", "player", "share", "system"]
    );
    assert_eq!(
        tab_list("Sam", true),
        ["Favourites", "Games", "Sam", "Share", "System"]
    );
    assert_eq!(
        tab_list("", false),
        ["Favourites", "Games", "Home", "System"]
    );
    assert_eq!(
        tab_empty(true),
        ["No favourites yet", "Nothing played yet", "", "", ""]
    );
    assert_eq!(tab_empty(false).len(), 4);
    for share in [false, true] {
        assert_eq!(tab_list("x", share).len(), tab_kinds(share).len());
        assert_eq!(tab_empty(share).len(), tab_kinds(share).len());
    }
    assert_eq!(tab_index("system", false), Some(3));
    assert_eq!(tab_index("system", true), Some(4));
    assert_eq!(tab_index("share", false), None);
    assert_eq!(tab_index("share", true), Some(3));
    // the old members keep their meaning
    assert_eq!(tabs("").len(), 5);
    assert_eq!(empty_texts().len(), 5);
}

#[test]
fn the_controllers_row_falls_through_to_the_players_tab() {
    let rows = [
        f("nav.home", "main"),
        f("nav.profile", "main"),
        f("nav.controllers", "main"),
        f("nav.settings", "main"),
    ];
    let l = sort(&rows, &[], true);
    assert_eq!(l.player, [Slot::Main(0), Slot::Main(1), Slot::Main(2)]);
    assert!(l.controllers.is_empty());
    assert_eq!(l.system, [Slot::Main(3)]);
}

/// 1.35: the hot rows stand first on the System tab and, on the player's tab, after the rows of the game that runs.
#[test]
fn the_hot_rows_stand_above_settings_and_before_home() {
    let ids = [
        "game.resume",
        "game.quit",
        "nav.home",
        "nav.profile",
        "nav.settings",
        "nav.power",
    ];
    let main: Vec<Fact> = ids.iter().map(|i| f(i, "main")).collect();
    let power = [f("power.sleep", "power"), f("power.off", "power")];
    let plain = sort(&main, &power, true);
    let mut l = plain.clone();
    place_hot(&mut l, &main, 1, 2);
    assert_eq!(
        l.player,
        [
            Slot::Main(0),
            Slot::Main(1),
            Slot::HotPlayer(0),
            Slot::Main(2),
            Slot::Main(3)
        ]
    );
    assert_eq!(
        l.system,
        [
            Slot::HotSystem(0),
            Slot::HotSystem(1),
            Slot::Main(4),
            Slot::Power(0),
            Slot::Power(1)
        ]
    );
    assert_eq!(l.controllers, plain.controllers);
    // the console's Quick launch row keeps its place after Home
    let mut c = sort(&main, &power, false);
    place_hot(&mut c, &main, 1, 0);
    assert_eq!(
        c.player,
        [
            Slot::Main(0),
            Slot::Main(1),
            Slot::HotPlayer(0),
            Slot::Main(2),
            Slot::Quick,
            Slot::Main(3)
        ]
    );
    // none to place: the lists are the sort's
    let mut same = plain.clone();
    place_hot(&mut same, &main, 0, 0);
    assert_eq!(same, plain);
    // a player's tab without Home takes them last
    let bare: Vec<Fact> = ["nav.profile"].iter().map(|i| f(i, "main")).collect();
    let mut b = sort(&bare, &[], true);
    place_hot(&mut b, &bare, 1, 0);
    assert_eq!(b.player, [Slot::Main(0), Slot::HotPlayer(0)]);
    // never the first row while the tab has another (the guide opens with the bar there): Home first, then the row
    let homely: Vec<Fact> = ["nav.home", "nav.profile"]
        .iter()
        .map(|i| f(i, "main"))
        .collect();
    let mut h = sort(&homely, &[], false);
    place_hot(&mut h, &homely, 1, 0);
    assert_eq!(
        h.player,
        [
            Slot::Main(0),
            Slot::HotPlayer(0),
            Slot::Quick,
            Slot::Main(1)
        ]
    );
    // a tab with no row at all has only the hot one
    let mut e = sort(&[], &[], true);
    place_hot(&mut e, &[], 1, 0);
    assert_eq!(e.player, [Slot::HotPlayer(0)]);
}

#[test]
fn log_out_is_not_in_the_guide() {
    let main = [f("nav.settings", "main")];
    let power = [
        f("power.sleep", "power"),
        f("power.logout", "power"),
        f("power.off", "power"),
        Fact {
            quit: true,
            ..f("power.quit", "main")
        },
    ];
    let system = |overlay| sort(&main, &power, overlay).system;
    assert_eq!(
        system(false),
        [
            Slot::Main(0),
            Slot::Power(0),
            Slot::Power(2),
            Slot::Power(3)
        ]
    );
    // over a game the console's own quit is out as well
    assert_eq!(
        system(true),
        [Slot::Main(0), Slot::Power(0), Slot::Power(2)]
    );
}

#[test]
fn one_menu_is_open_at_a_time() {
    assert_eq!(menu_id(false, false, false), "");
    assert_eq!(menu_id(false, true, false), "share.save");
    assert_eq!(menu_id(false, false, true), "hot.levels");
    // a game's menu lies over the guide: its small menu is the one in front
    assert_eq!(menu_id(true, false, false), "game.more");
    assert_eq!(menu_id(true, true, true), "game.more");
}
