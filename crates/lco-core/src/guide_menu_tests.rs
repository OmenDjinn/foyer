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
            Slot::PowerMenu => POWER_MENU.into(),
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

/// So many hot rows.
fn hot_rows(player: usize, system: usize) -> HotRows {
    HotRows {
        player: vec![hot::GAME_VOLUME; player],
        system: vec![hot::VOLUME; system],
    }
}

fn hot_in(l: &mut Lists, main: &[Fact], player: usize, system: usize) {
    let player = (0..player).map(Slot::HotPlayer).collect();
    let system = (0..system).map(Slot::HotSystem).collect();
    place_hot(l, main, player, system);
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
    hot_in(&mut l, &main, 1, 2);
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
    hot_in(&mut c, &main, 1, 0);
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
    hot_in(&mut same, &main, 0, 0);
    assert_eq!(same, plain);
    // a player's tab without Home takes them last
    let bare: Vec<Fact> = ["nav.profile"].iter().map(|i| f(i, "main")).collect();
    let mut b = sort(&bare, &[], true);
    hot_in(&mut b, &bare, 1, 0);
    assert_eq!(b.player, [Slot::Main(0), Slot::HotPlayer(0)]);
    // never the first row while the tab has another (the guide opens with the bar there): Home first, then the row
    let homely: Vec<Fact> = ["nav.home", "nav.profile"]
        .iter()
        .map(|i| f(i, "main"))
        .collect();
    let mut h = sort(&homely, &[], false);
    hot_in(&mut h, &homely, 1, 0);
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
    hot_in(&mut e, &[], 1, 0);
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
    assert_eq!(menu_id(false, false, ""), "");
    assert_eq!(menu_id(false, true, ""), "share.save");
    assert_eq!(menu_id(false, false, "hot.levels"), "hot.levels");
    assert_eq!(menu_id(false, false, POWER_MENU), "power.menu");
    // a game's menu lies over the guide: its small menu is the one in front
    assert_eq!(menu_id(true, false, ""), "game.more");
    assert_eq!(menu_id(true, true, "hot.levels"), "game.more");
}

fn wishes(text: &str) -> Wishes {
    Wishes::of_theme(&text.parse().unwrap())
}

fn quit<'a>(id: &'a str, group: &'a str) -> Fact<'a> {
    Fact {
        quit: true,
        ..f(id, group)
    }
}

/// The user's word (2026-12-29): the one Power button stands at the bottom of the list, whatever is added one day, and Quit is
/// inside it, at the very end.
#[test]
fn power_is_the_last_row_whatever_else_there_is() {
    let one = wishes("[guide]\npower = \"menu\"");
    // every place there is, some of an extension, some nobody has thought of yet
    let mut main: Vec<Fact> = [
        "nav.settings",
        "nav.extensions",
        "nav.power",
        "nav.home",
        "nav.profile",
        "nav.controllers",
        "nav.layout",
        "ext.some.row",
        "nav.one-day",
        "zz.last",
    ]
    .iter()
    .map(|i| f(i, "main"))
    .collect();
    let mut power = vec![
        f("power.sleep", "power"),
        f("power.restart", "power"),
        f("power.shutdown", "power"),
        f("power.logout", "power"),
        f("power.one-day", "power"),
        quit("power.quit", "main"),
    ];
    for _ in 0..main.len() * power.len() {
        for overlay in [false, true] {
            for system in 0..3 {
                let l = arrange(&main, &power, overlay, &hot_rows(2, system), &one);
                let at = |s: &Slot| *s == Slot::PowerMenu;
                assert_eq!(l.system.iter().position(at), Some(l.system.len() - 1));
                // what it does stands in its menu only, and nowhere twice
                let all = l.player.iter().chain(&l.controllers).chain(&l.system);
                assert_eq!(all.filter(|s| at(s)).count(), 1);
                assert!(!l.system.iter().any(|s| matches!(s, Slot::Power(_))));
            }
        }
        // over a game the console is not quit, so that row is nowhere
        let menu = |overlay| -> Vec<&str> {
            let at = power_menu(&power, overlay);
            at.iter().map(|i| power[*i].id).collect()
        };
        let (here, over) = (menu(false), menu(true));
        assert_eq!(here.last(), Some(&"power.quit"), "{here:?}");
        assert_eq!(here[..4], over, "all the others, in the order of the host");
        assert_eq!(over.len(), 4, "{over:?}");
        assert!(!over.contains(&"power.logout") && !over.contains(&"power.quit"));
        main.rotate_left(1);
        power.rotate_left(1);
    }
    // a computer that allows none of it: the row is there for Quit, and over a game there is none
    let only = [quit("power.quit", "main")];
    let has = |overlay| {
        let l = arrange(&main, &only, overlay, &HotRows::default(), &one);
        l.system.last() == Some(&Slot::PowerMenu)
    };
    assert!(has(false) && !has(true));
}

#[test]
fn a_theme_that_wishes_for_nothing_has_the_lists_as_ever() {
    let main = ["nav.home", "nav.profile", "nav.settings"].map(|i| f(i, "main"));
    let power = [f("power.sleep", "power"), quit("power.quit", "main")];
    let hot = hot_rows(1, 1);
    for overlay in [false, true] {
        let mut want = sort(&main, &power, overlay);
        hot_in(&mut want, &main, 1, 1);
        assert_eq!(
            arrange(&main, &power, overlay, &hot, &Wishes::default()),
            want
        );
    }
    for said in [
        "",
        "[guide]",
        "[guide]\npower = \"rows\"\nleave_out = 3",
        "guide = 1",
    ] {
        assert_eq!(wishes(said), Wishes::default(), "{said}");
    }
}

/// `leave_out` holds for every row of the tabs, whoever makes it, and what is left keeps its place.
#[test]
fn a_row_that_is_left_out_has_no_place() {
    let main = ["nav.home", "nav.profile", "nav.settings"].map(|i| f(i, "main"));
    let power = [
        f("power.sleep", "power"),
        f("power.restart", "power"),
        quit("power.quit", "main"),
    ];
    let hot = HotRows {
        player: vec![hot::GAME_VOLUME, hot::MANGOHUD, hot::PRESENTMON],
        system: vec![hot::LEVELS],
    };
    let of = |said: &str| arrange(&main, &power, false, &hot, &wishes(said));
    let l =
        of("[guide]\nleave_out = [\"quick\", \"hot.mangohud\", \"power.sleep\", \"hot.levels\"]");
    assert_eq!(
        l.player,
        [
            Slot::Main(0),
            Slot::HotPlayer(0),
            Slot::HotPlayer(2),
            Slot::Main(1)
        ]
    );
    assert_eq!(l.system, [Slot::Main(2), Slot::Power(1), Slot::Power(2)]);
    // the row "Power" is there while something stands in its menu
    let menu = "[guide]\npower = \"menu\"\nleave_out = ";
    let has = |out: &str| {
        of(&format!("{menu}{out}"))
            .system
            .contains(&Slot::PowerMenu)
    };
    assert!(has("[\"power.sleep\", \"power.restart\"]"), "Quit is in it");
    assert!(!has("[\"power.sleep\", \"power.restart\", \"power.quit\"]"));
    assert!(!has("[\"power.menu\"]"));
}

/// What the two themes say. NXE's words are the user's (2026-12-29): no Profile, "System settings", one Power button, and the
/// menu on the card of the game.
#[test]
fn what_the_themes_wish_for() {
    let theme = |p: &str| {
        let at = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(p);
        wishes(&std::fs::read_to_string(at.join("theme.toml")).unwrap())
    };
    let nxe = theme("nxe/nxe");
    assert!(nxe.power_menu && nxe.card_menu);
    assert_eq!(nxe.leave_out, ["nav.profile"]);
    assert_eq!(nxe.name("nav.settings").as_deref(), Some("System settings"));
    assert_eq!(nxe.name("nav.home"), None);
    let main = ["nav.home", "nav.profile", "nav.controllers", "nav.settings"].map(|i| f(i, "main"));
    let l = arrange(&main, &[], true, &HotRows::default(), &nxe);
    assert_eq!(l.player, [Slot::Main(0), Slot::Main(2)]);
    assert_eq!(l.system, [Slot::Main(3)]);
    assert_eq!(theme("themes/lumen"), Wishes::default());
    // Iris: one list, so the sliders are rows of it, and Power is its last row
    let iris = theme("themes/iris");
    assert!(iris.power_menu && iris.levels_rows && !iris.card_menu);
    assert_eq!(iris.leave_out, ["nav.profile", "quick"]);
    assert_eq!(
        iris.name("nav.settings").as_deref(),
        Some("System settings")
    );
}

#[test]
fn the_menu_of_the_card_has_the_settings_of_the_game_that_runs() {
    use crate::guide::RunningFacts;
    use crate::hot::{GameSound, Hud, State};
    let runs = |id: &str| {
        let g = RunningFacts {
            uuid: "u".into(),
            id: id.into(),
            name: "Game".into(),
            can_stop: true,
        };
        guide_cards::foot_playing(&g, Some(60))
    };
    let st = State {
        game: GameSound::Level(70),
        mangohud: Hud::Shown(true),
        presentmon: Hud::Shown(false),
        ..State::default()
    };
    let ids = |c: &Card, st: &State| -> Vec<&'static str> {
        card_menu(c, st).iter().map(CardRow::id).collect()
    };
    // the user's word (2026-12-29): only what can be changed in it, no way to its page or its options. The same for a game of
    // the library, an app and a game that is only Steam's
    let sound = ["hot.game-volume", "hot.mangohud", "hot.presentmon"];
    for id in ["7", "app:youtube", "steam-1091500", ""] {
        assert_eq!(ids(&runs(id), &st), sound, "{id}");
    }
    // while it plays nothing yet, its volume is there all the same
    let quiet = State {
        game: GameSound::Silent,
        ..State::default()
    };
    assert_eq!(ids(&runs("7"), &quiet), ["hot.game-volume"]);
    // the game played last does not run: nothing in it can be changed, whatever else is heard
    let last = guide_cards::foot_last("7", "Game", "Played today", 90);
    assert_eq!(ids(&last, &st), ["game.play", "nav.game", "game.menu"]);
    assert_eq!(ids(&Card::default(), &State::default()), [""; 0]);

    // A does something on it only where the theme wants the menu and there is something in it
    let has = "[overlay.pictures]\nfoot = [205, 96]\n[guide]\ncard = \"menu\"";
    let w = wishes(has);
    assert_eq!(w.foot(last.clone(), &st).action, crate::hot::CARD);
    assert_eq!(w.foot(runs("app:youtube"), &State::default()).action, "");
    assert_eq!(w.foot(Card::default(), &st).action, "");
    assert_eq!(Wishes::default().foot(last, &st).action, "");
    // without a size for its picture there is no card, so its rows have to stay in the list
    assert!(!wishes("[guide]\ncard = \"menu\"").card_menu);
}

/// Every row id the guide can have, in either program, has a sign (1.53).
#[test]
fn every_row_of_the_guide_has_a_sign() {
    use crate::guide::{GuideContext, GuideFacts, RunningFacts, guide_rows};
    let mut ids: Vec<String> = [
        "nav.home",
        "nav.library",
        "nav.categories",
        "nav.hidden",
        "nav.search",
        "nav.profile",
        "nav.figures",
        "nav.themes",
        "nav.settings",
        "nav.extensions",
        "nav.power",
        "nav.playing",
        "nav.controller-order",
        "nav.controller-settings",
        "nav.layout",
        "nav.downloads",
        "app.exit",
        "power.sleep",
        "power.restart",
        "power.shutdown",
        "power.logout",
        "power.quit",
        "quick",
        POWER_MENU,
        PLAY,
        GAME_MENU,
        guide_cards::OPEN_GAME,
        crate::hot::VOLUME,
        crate::hot::BRIGHTNESS,
        crate::hot::GAME_VOLUME,
        crate::hot::MANGOHUD,
        crate::hot::PRESENTMON,
        crate::hot::LEVELS,
    ]
    .map(String::from)
    .to_vec();
    // the rows the rules of the guide make over a running game
    let facts = GuideFacts {
        running: Some(RunningFacts {
            uuid: "u".into(),
            id: "1".into(),
            name: "Game".into(),
            can_stop: true,
        }),
        running_count: 1,
        console_reachable: true,
        ..Default::default()
    };
    for ctx in [GuideContext::InGame, GuideContext::ConsoleWithGame] {
        let g = guide_rows(ctx, &facts);
        ids.extend(g.session.iter().map(|r| r.id.clone()));
        ids.extend(g.extra.iter().map(|r| r.id.clone()));
    }
    // and the Share tab's
    let st = crate::share::State {
        game: true,
        recorder: crate::share::Recorder::Off,
        kept_seconds: 300,
        overlay: true,
        fallback_shot: true,
    };
    let m = crate::share::menu(&st);
    ids.extend(m.top.iter().chain(&m.options).map(|r| r.id.clone()));
    let without: Vec<&String> = ids.iter().filter(|id| sign(id).is_empty()).collect();
    assert!(without.is_empty(), "rows without a sign: {without:?}");
    assert_eq!(sign("share.save"), "clip");
    assert_eq!(sign("no.such-row"), "");
    // NXE has a picture for each of these words
    let nxe = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../nxe/nxe/guide/signs.slint"
    );
    let theme = std::fs::read_to_string(nxe).unwrap();
    for id in &ids {
        let word = format!("\"{}\"", sign(id));
        assert!(theme.contains(&word), "NXE draws no {word} (row {id})");
    }
}

/// 1.57: `levels = "rows"` puts the two sliders in the tab; a theme that does not say so keeps the one row.
#[test]
fn levels_as_rows_or_as_one_row() {
    let state = hot::State {
        volume: Some(hot::Level {
            pct: 40,
            muted: false,
        }),
        brightness: Some(80),
        ..hot::State::default()
    };
    let ids = |w: &Wishes, menus| HotRows::of(&state, menus, false, w).system;
    let rows = wishes("[guide]\nlevels = \"rows\"");
    assert_eq!(ids(&rows, true), [hot::VOLUME, hot::BRIGHTNESS]);
    assert_eq!(ids(&rows, false), [hot::VOLUME, hot::BRIGHTNESS]);
    for old in [
        "",
        "[guide]\npower = \"menu\"",
        "[guide]\nlevels = \"menu\"",
    ] {
        assert_eq!(ids(&wishes(old), true), [hot::LEVELS], "{old}");
        assert_eq!(ids(&wishes(old), false), [hot::VOLUME, hot::BRIGHTNESS]);
    }
    // left out by their own ids
    let w = wishes("[guide]\nlevels = \"rows\"\nleave_out = [\"hot.brightness\"]");
    let l = arrange(&[], &[], true, &HotRows::of(&state, true, false, &w), &w);
    assert_eq!(l.system, [Slot::HotSystem(0)]);
}
