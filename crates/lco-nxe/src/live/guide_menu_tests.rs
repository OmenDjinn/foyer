use super::*;
use crate::live::own_theme_tests::{Rig, games, rig_with};

/// E3-5f.1: under Live `GuideMenu.tabs` has one sender. A new profile name reaches it through `guide_menu()` (the
/// name is watched, and an equal write is dropped), never through the typed Profile push.
#[test]
fn the_guide_tabs_have_one_sender_under_live() {
    let code = include_str!("guide_menu.rs");
    assert!(
        code.contains("(\"Profile\", \"name\")"),
        "the name is watched"
    );
    assert_eq!(code.matches("\"tabs\"").count(), 1);
    assert!(code.contains("if self.guide_menu.last.borrow().get(prop) == Some(&key)"));
    let services = include_str!("../../../lco-api/src/services.rs");
    let push = &services[services.find("pub fn push_profile(").unwrap()..];
    let push = &push[..push.find("\n}\n").unwrap()];
    assert!(
        !push.contains("GuideMenu"),
        "push_profile leaves the tabs alone"
    );
    let fill = include_str!("../../../lco-api/src/fill.rs");
    assert!(
        fill.contains("h.set(\"GuideMenu\", \"tabs\""),
        "the Hub's own line"
    );
}

/// What NXE says of its guide, in a theme of the test's own.
const NXE: &str = r#"[overlay.pictures]
foot = [205, 96]
[guide]
power = "menu"
card = "menu"
leave_out = ["nav.profile"]
[guide.names]
"nav.settings" = "System settings"
"#;

/// The console with its guide open; the second game of the library runs, or none.
fn guide(more: &str, runs: bool) -> Rig {
    let r = rig_with(true, more);
    let l = &r.live;
    *l.rows.borrow_mut() = games();
    l.remake();
    if runs {
        l.trial_games
            .borrow_mut()
            .push(("2".into(), Instant::now()));
        l.games_changed();
    }
    l.open_layer("main-menu", "");
    l.hot_refresh();
    r
}

fn list(r: &Rig, prop: &str) -> Vec<Value> {
    items(&r.get("GuideMenu", prop))
}
fn ids(r: &Rig, prop: &str) -> Vec<String> {
    let id = |r: &Value| text(&field(r, "id"));
    list(r, prop).iter().map(id).collect()
}
fn open(r: &Rig) -> String {
    text(&r.get("GuideMenu", "menu-id"))
}
fn layers(r: &Rig) -> Vec<(String, String)> {
    r.live.layers.borrow().clone()
}

#[test]
fn power_is_one_row_at_the_very_end_and_opens_its_menu() {
    let r = guide(NXE, false);
    let l = &r.live;
    let system = ids(&r, "system");
    assert_eq!(system, ["hot.levels", "nav.settings", "power.menu"]);
    let rows = list(&r, "system");
    assert_eq!(text(&field(&rows[1], "label")), "System settings");
    let last = &rows[2];
    assert_eq!(text(&field(last, "label")), "Power");
    assert_eq!(text(&field(last, "group")), "menu");
    assert_eq!(field(last, "has-submenu"), b(true));
    assert!(!ids(&r, "player").contains(&"nav.profile".to_string()));

    // it opens, closes again, and opens over the one that is open. Quit is in it, at the very end
    l.invoke("power.menu", "");
    assert_eq!(open(&r), "power.menu");
    let rows = list(&r, "menu-items");
    let of = |k: &str| -> Vec<String> { rows.iter().map(|v| text(&field(v, k))).collect() };
    let quit = [
        "power.sleep",
        "power.restart",
        "power.shutdown",
        "power.quit",
    ];
    assert_eq!(of("id"), quit);
    assert_eq!(of("label"), ["Sleep", "Restart", "Shut down", "Quit"]);
    assert_eq!(of("sign"), ["sleep", "restart", "off", "exit"]);
    l.invoke("power.menu", "");
    assert_eq!(open(&r), "");
    l.invoke("hot.levels", "");
    assert_eq!(open(&r), "hot.levels");
    l.invoke("power.menu", "");
    assert_eq!(open(&r), "power.menu");

    // Restart asks first, and the menu does not stand open behind the question
    l.invoke("power.restart", "");
    assert_eq!(open(&r), "");
    assert_eq!(r.get("Dialog", "open"), b(true));
    assert_eq!(
        text(&field(&r.get("Dialog", "spec"), "title")),
        "Restart the computer?"
    );
}

/// What the computer does not have is no row; Quit is always there, so the row "Power" is, too.
#[test]
fn power_has_what_the_computer_allows() {
    let r = guide(NXE, false);
    let l = &r.live;
    use lco_desktop::power::Avail;
    let allows = |sleep: Avail, rest: Avail| {
        l.power_allows(vec![sleep, rest, rest, rest]);
    };
    allows(Avail::Na, Avail::Yes);
    l.invoke("power.menu", "");
    assert_eq!(
        ids(&r, "menu-items"),
        ["power.restart", "power.shutdown", "power.quit"]
    );
    allows(Avail::Na, Avail::Na);
    assert_eq!(ids(&r, "menu-items"), ["power.quit"]);
    assert_eq!(
        ids(&r, "system"),
        ["hot.levels", "nav.settings", "power.menu"]
    );
    // done from there (a trial only says that it would quit): the menu and the guide are gone
    l.invoke("power.quit", "");
    assert_eq!((open(&r).as_str(), layers(&r)), ("", Vec::new()));
}

#[test]
fn the_card_of_the_game_that_runs_has_a_menu_of_what_belongs_to_it() {
    let r = guide(NXE, true);
    let l = &r.live;
    l.step_overlays();
    let card = r.get("GuideMenu", "foot");
    assert_eq!(text(&field(&card, "action")), "hot.card");
    let rows = ids(&r, "player");
    assert!(
        !rows.iter().any(|id| id.starts_with("hot.")),
        "one place for each: {rows:?}"
    );

    l.invoke("hot.card", "");
    assert_eq!(open(&r), "hot.card");
    assert_eq!(
        ids(&r, "menu-items"),
        ["hot.game-volume", "hot.mangohud", "hot.presentmon"]
    );
    // a value and a switch are changed where they stand
    let row = |id: &str| {
        let all = list(&r, "menu-items");
        all.into_iter()
            .find(|v| text(&field(v, "id")) == id)
            .unwrap()
    };
    let before = text(&field(&row("hot.game-volume"), "hint"));
    l.hot_nudge("hot.game-volume", -1);
    assert_ne!(text(&field(&row("hot.game-volume"), "hint")), before);
    assert_eq!(field(&row("hot.mangohud"), "checked"), b(true));
    l.invoke("hot.mangohud", "");
    assert_eq!(field(&row("hot.mangohud"), "checked"), b(false));
    assert_eq!(text(&field(&row("hot.mangohud"), "group")), "toggle");
    assert_eq!(open(&r), "hot.card", "it stays open");
}

#[test]
fn the_card_of_the_game_played_last_offers_to_play_it() {
    let r = guide(NXE, false);
    let l = &r.live;
    l.invoke("hot.card", "");
    assert_eq!(
        ids(&r, "menu-items"),
        ["game.play", "nav.game", "game.menu"]
    );
    l.selected.replace("2".into());
    l.invoke("nav.game", "");
    assert_eq!(open(&r), "");
    assert_eq!(text(&r.get("Nav", "route")), "game");
    assert_eq!(
        text(&r.get("Nav", "params")),
        "4",
        "Delta, the one of the card"
    );
}

/// The options are those of the game of the card, not of the one that is selected behind the guide.
#[test]
fn the_options_from_the_card_are_those_of_its_game() {
    let r = guide(NXE, false);
    let l = &r.live;
    l.invoke("hot.card", "");
    l.selected.replace("2".into());
    l.invoke("game.menu", "");
    assert_eq!(open(&r), "");
    assert_eq!(
        layers(&r).last(),
        Some(&("context-menu".into(), "4".into()))
    );
}

/// `leave_out` and `[guide.names]` hold in the small menus as they do in the tabs.
#[test]
fn a_row_of_a_small_menu_is_left_out_and_called_as_the_theme_says() {
    let more = NXE
        .replace(
            "[\"nav.profile\"]",
            "[\"power.sleep\", \"hot.presentmon\", \"nav.game\"]",
        )
        .replace(
            "[guide.names]\n",
            "[guide.names]\n\"hot.game-volume\" = \"Loudness\"\n\"game.menu\" = \"The rest\"\n\"power.quit\" = \"Leave\"\n",
        );
    let r = guide(&more, true);
    let l = &r.live;
    l.step_overlays();
    let of = |r: &Rig, k: &str| -> Vec<String> {
        let rows = list(r, "menu-items");
        rows.iter().map(|v| text(&field(v, k))).collect()
    };
    l.invoke("power.menu", "");
    let own = ["power.restart", "power.shutdown", "power.quit"];
    assert_eq!(of(&r, "id"), own);
    assert_eq!(of(&r, "label"), ["Restart", "Shut down", "Leave"]);
    l.invoke("hot.card", "");
    assert_eq!(of(&r, "id"), ["hot.game-volume", "hot.mangohud"]);
    assert_eq!(of(&r, "label"), ["Loudness", "MangoHud"]);
    assert_eq!(of(&r, "sign"), ["sound", "overlay"]);
    // the game played last
    let r = guide(&more, false);
    r.live.invoke("hot.card", "");
    assert_eq!(of(&r, "id"), ["game.play", "game.menu"]);
    assert_eq!(of(&r, "label"), ["Play", "The rest"]);
    assert_eq!(of(&r, "sign"), ["play", "settings"]);
}

/// Another game is on the card now, or none: what was open is not about that one.
#[test]
fn the_menu_of_the_card_closes_when_the_card_is_another_games() {
    let r = guide(NXE, true);
    let l = &r.live;
    l.invoke("hot.card", "");
    assert_eq!(open(&r), "hot.card");
    l.trial_games.borrow_mut().clear();
    // (what the timer of the guide does)
    l.foot_put();
    assert_eq!(
        text(&field(&r.get("GuideMenu", "foot"), "head")),
        "Last played"
    );
    assert_eq!(open(&r), "");
}

/// A theme without the table has the rows as they always were, and its card takes no key.
#[test]
fn a_theme_that_says_nothing_has_every_row() {
    let r = guide("[overlay.pictures]\nfoot = [205, 96]\n", true);
    let l = &r.live;
    assert_eq!(
        ids(&r, "system"),
        [
            "hot.levels",
            "nav.settings",
            "power.sleep",
            "power.restart",
            "power.shutdown",
            "power.quit"
        ]
    );
    let player = ids(&r, "player");
    for id in ["nav.profile", "hot.game-volume"] {
        assert!(player.contains(&id.to_string()), "{id}: {player:?}");
    }
    assert_eq!(text(&field(&r.get("GuideMenu", "foot"), "action")), "");
    l.invoke("hot.card", "");
    assert_eq!(open(&r), "");
}
