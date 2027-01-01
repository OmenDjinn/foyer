//! What NXE's guide has over a game since 1.53: the card of the game under the rows, which the bar goes to and which opens the menu
//! of what can be changed in that game, and the row "Power" at the end of the System tab. One test: Slint's platform is one per
//! thread. `LCO_OVERLAY_PNG_DIR=/some/dir` also leaves pictures (`card`, `card-menu`, `power-menu`).
use lco_core::guide::{GuideContext, GuideSnapshot, RunningFacts};
use lco_core::hot::{GameSound, Hud, Level, State};
use lco_overlay::preview::{Preview, PreviewData};
use slint_interpreter::Value;
use std::path::{Path, PathBuf};

mod common;
use common::{ids, rows, word};

const PLAYER: i32 = 2;
const SYSTEM: i32 = 3;

fn data(game: Option<&str>, power: Option<&[(&str, &str)]>) -> PreviewData {
    PreviewData {
        game: game.map(|_| ("Halo Infinite".to_string(), true)),
        snapshot: Some(GuideSnapshot {
            version: lco_core::guide::FORMAT_VERSION,
            profile_name: "Sam".into(),
            user_rows: rows(&[("nav.home", "Home"), ("nav.profile", "Profile")]),
            settings_rows: rows(&[("nav.settings", "Settings")]),
            favourites: vec![],
            recent: vec![],
            running: game.map(|id| RunningFacts {
                uuid: "u-1".into(),
                id: id.into(),
                name: "Halo Infinite".into(),
                can_stop: true,
            }),
            context: GuideContext::InGame,
            portrait: None,
            running_thumbnail: None,
            running_wide: None,
            power_rows: power.map(rows),
            motion: Default::default(),
            page: String::new(),
            share: None,
        }),
        pads: 1,
        family: "xbox".into(),
    }
}

fn state(mangohud: Hud) -> State {
    State {
        volume: Some(Level {
            pct: 80,
            muted: false,
        }),
        brightness: Some(100),
        game: GameSound::Level(70),
        mangohud,
        ..State::default()
    }
}

fn events(p: &mut Preview, key: &str) -> Vec<String> {
    let _ = p.take_events();
    p.key(key);
    p.settle();
    p.take_events()
}

fn at(p: &Preview) -> String {
    p.cursor().1
}

fn hints(p: &Preview) -> Vec<String> {
    p.row_hints().into_iter().map(|(_, l)| l).collect()
}

/// A row of a list of `GuideMenu`.
fn row(p: &Preview, list: &str, id: &str) -> Value {
    use slint::Model;
    let Some(Value::Model(m)) = p.global_value("GuideMenu", list) else {
        panic!("{list} is no list");
    };
    m.iter()
        .find(|r| word(r, "id") == id)
        .unwrap_or_else(|| panic!("no {id} in {list}"))
}

fn has(v: &Value, field: &str) -> bool {
    matches!(v, Value::Struct(s) if s.get_field(field) == Some(&Value::Bool(true)))
}

#[test]
fn the_card_and_the_row_power() {
    let style = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../nxe/nxe/overlay/overlay.slint");
    let out = std::env::var_os("LCO_OVERLAY_PNG_DIR").map(PathBuf::from);
    let mut p = Preview::new(&style, 1920, 1080, data(Some("7"), None)).expect("it compiles");
    let shoot = |p: &mut Preview, name: &str| {
        p.settle();
        if let Some(out) = &out {
            p.save_png(&out.join(format!("{name}.png"))).unwrap();
        }
    };
    let none: Vec<String> = Vec::new();
    let ev = |s: &str| vec![s.to_string()];

    // ---- the rows of the player's tab have nothing of the running game but Return and Quit, and no Profile
    p.levels(state(Hud::Shown(true)), false);
    p.open_on(PLAYER, 0);
    p.settle();
    assert_eq!(
        ids(&p, "player"),
        ["nav.resume", "nav.quit-game", "nav.home", "nav.controllers"]
    );
    // down from the last row is the card, and there it stops
    for want in [
        "nav.quit-game",
        "nav.home",
        "nav.controllers",
        "hot.card",
        "hot.card",
    ] {
        assert_eq!(events(&mut p, "down"), none);
        assert_eq!(at(&p), want);
    }
    // up stops at the first row, as in every list; from the card it leads to the last row
    for _ in 0..5 {
        p.key("up");
    }
    p.settle();
    assert_eq!(at(&p), "nav.resume");
    for _ in 0..4 {
        p.key("down");
    }
    p.settle();
    assert_eq!(at(&p), "hot.card");
    assert_eq!(hints(&p), ["Select", "Tab", "Back"]);
    shoot(&mut p, "card");
    p.key("up");
    p.settle();
    assert_eq!(at(&p), "nav.controllers");
    p.key("down");
    p.settle();

    // ---- A opens the menu of the game: what can be changed in it, and nothing else
    assert_eq!(events(&mut p, "activate"), ev("Invoke(\"hot.card\")"));
    assert!(p.small_menu("hot.card"), "the overlay opens it");
    p.settle();
    assert_eq!(ids(&p, "menu-items"), ["hot.game-volume", "hot.mangohud"]);
    assert_eq!(at(&p), "hot.game-volume");
    shoot(&mut p, "card-menu");
    assert_eq!(events(&mut p, "right"), ev("Nudge(\"hot.game-volume\", 1)"));
    assert_eq!(events(&mut p, "left"), ev("Nudge(\"hot.game-volume\", -1)"));
    // MangoHud is a switch: A switches it and the menu stays, with the bar where it is
    p.key("down");
    p.settle();
    assert_eq!(at(&p), "hot.mangohud");
    assert_eq!(events(&mut p, "activate"), ev("Invoke(\"hot.mangohud\")"));
    let hud = row(&p, "menu-items", "hot.mangohud");
    assert_eq!(word(&hud, "group"), "toggle");
    assert!(has(&hud, "checked"), "it is shown");
    p.hot_values(state(Hud::Shown(false)));
    p.settle();
    assert_eq!(at(&p), "hot.mangohud", "a value keeps the row");
    assert!(!has(&row(&p, "menu-items", "hot.mangohud"), "checked"));
    // no way out of the game from here: it is the last row
    p.key("down");
    p.settle();
    assert_eq!(at(&p), "hot.mangohud");
    // B asks to close it, and the bar is on the card again
    assert_eq!(events(&mut p, "back"), ev("MenuClose"));
    p.levels(state(Hud::Shown(false)), false);
    p.settle();
    assert_eq!(at(&p), "hot.card");
    assert_eq!(events(&mut p, "back"), none, "B is the guide's again");

    // the overlay goes out of the game while it is open, and the game falls silent: its volume stays, dim
    assert!(p.small_menu("hot.card"));
    p.settle();
    p.hot_values(State {
        game: GameSound::Silent,
        ..state(Hud::Absent)
    });
    p.settle();
    assert_eq!(ids(&p, "menu-items"), ["hot.game-volume"]);
    assert!(!has(&row(&p, "menu-items", "hot.game-volume"), "enabled"));
    p.small_menu("hot.card");

    // the mouse: the card, and beside its menu
    p.levels(state(Hud::Shown(true)), false);
    p.open_on(PLAYER, 0);
    p.settle();
    let _ = p.take_events();
    let k = 1.5;
    p.click(660.0 * k, 470.0 * k);
    p.settle();
    assert_eq!(p.take_events(), ev("Invoke(\"hot.card\")"));
    assert_eq!(at(&p), "hot.card");

    // another tab: the menu does not go with it
    assert!(p.small_menu("hot.card"));
    p.settle();
    let _ = p.take_events();
    p.open_on(SYSTEM, 0);
    p.settle();
    assert_eq!(p.take_events(), ev("MenuClose"));
    p.levels(state(Hud::Shown(true)), false);
    p.settle();

    // ---- the System tab: Settings by its own name, Power the last one, and no card
    assert_eq!(
        ids(&p, "system"),
        ["hot.levels", "nav.settings", "power.menu"]
    );
    assert_eq!(
        word(&row(&p, "system", "nav.settings"), "label"),
        "System settings"
    );
    p.key("down");
    p.key("down");
    p.settle();
    assert_eq!(at(&p), "power.menu", "nothing stands under it");
    assert_eq!(hints(&p), ["Select", "Tab", "Back"]);
    assert_eq!(events(&mut p, "activate"), ev("Invoke(\"power.menu\")"));
    assert!(p.small_menu("power.menu"));
    p.settle();
    // no word from the console: the two the overlay can do itself
    assert_eq!(ids(&p, "menu-items"), ["power.restart", "power.shutdown"]);
    p.small_menu("power.menu");

    // what the console says can be done, in its order
    p.reload(data(
        Some("7"),
        Some(&[
            ("power.sleep", "Sleep"),
            ("power.restart", "Restart"),
            ("power.shutdown", "Shut down"),
        ]),
    ));
    p.settle();
    assert!(p.small_menu("power.menu"));
    p.settle();
    assert_eq!(at(&p), "power.sleep");
    shoot(&mut p, "power-menu");
    assert_eq!(events(&mut p, "activate"), ev("Invoke(\"power.sleep\")"));
    assert_eq!(events(&mut p, "up"), none);
    assert_eq!(at(&p), "power.sleep", "it stops at the top");
    p.key("down");
    p.key("down");
    p.key("down");
    p.settle();
    assert_eq!(at(&p), "power.shutdown", "and at the bottom");
    p.small_menu("power.menu");

    // a computer that allows nothing has no such row
    p.reload(data(Some("7"), Some(&[])));
    p.settle();
    assert_eq!(ids(&p, "system"), ["hot.levels", "nav.settings"]);

    // ---- before anything is known of the game that runs there is nothing to change in it: the card is only looked at
    p.reload(data(Some(""), None));
    p.hot_values(State::default());
    p.open_on(PLAYER, 0);
    p.settle();
    for _ in 0..3 {
        p.key("down");
    }
    p.settle();
    assert_eq!(at(&p), "nav.controllers");
    p.key("down");
    p.settle();
    assert_eq!(at(&p), "nav.controllers", "the bar does not go to it");

    // ---- what a theme leaves out or calls by another name is so in the small menus, too
    let three = [
        ("power.sleep", "Sleep"),
        ("power.restart", "Restart"),
        ("power.shutdown", "Shut down"),
    ];
    p.reload(data(Some("7"), Some(&three)));
    p.wishes(
        r#"
        [overlay.pictures]
        foot = [205, 96]
        [guide]
        power = "menu"
        card = "menu"
        leave_out = ["power.sleep", "hot.presentmon"]
        [guide.names]
        "hot.game-volume" = "Loudness"
        "#,
    );
    p.hot_values(State {
        presentmon: Hud::Shown(true),
        ..state(Hud::Shown(true))
    });
    p.open_on(PLAYER, 0);
    p.settle();
    let words = |p: &Preview, k: &str| -> Vec<String> {
        let all = ids(p, "menu-items");
        all.iter()
            .map(|id| word(&row(p, "menu-items", id), k))
            .collect()
    };
    assert!(p.small_menu("power.menu"));
    assert_eq!(words(&p, "id"), ["power.restart", "power.shutdown"]);
    assert!(p.small_menu("hot.card"));
    assert_eq!(words(&p, "id"), ["hot.game-volume", "hot.mangohud"]);
    assert_eq!(words(&p, "label"), ["Loudness", "MangoHud"]);
    assert_eq!(words(&p, "sign"), ["sound", "overlay"]);
}
