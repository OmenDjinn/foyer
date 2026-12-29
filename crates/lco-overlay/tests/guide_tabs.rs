//! What each tab of the guide holds in the overlay: the player's tab (with the game's rows and Controllers), the
//! System tab (Settings, then Power, always the last), and no Game library, avatars, themes or profile row anywhere, even when
//! a snapshot carries them. One test function.

use lco_core::guide::{GuideContext, GuideSnapshot, RunningFacts};
use lco_core::hot::{GameSound, State};
use lco_overlay::preview::{Preview, PreviewData};
use std::path::Path;

mod common;
use common::rows;

fn data(running: bool, pads: usize) -> PreviewData {
    let snap = GuideSnapshot {
        version: lco_core::guide::FORMAT_VERSION,
        profile_name: "Sam".into(),
        user_rows: rows(&[
            ("nav.library", "Game library"),
            ("nav.figures", "Your avatars"),
            ("nav.profile", "Profile"),
            ("nav.home", "Home"),
        ]),
        settings_rows: rows(&[("nav.settings", "Settings"), ("nav.themes", "Themes")]),
        favourites: vec![],
        recent: vec![],
        running: running.then(|| RunningFacts {
            uuid: Default::default(),
            id: "1".into(),
            name: "Halo Infinite".into(),
            can_stop: true,
        }),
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
        game: running.then(|| ("Halo Infinite".to_string(), true)),
        snapshot: Some(snap),
        pads,
        family: "xbox".into(),
    }
}

fn walk(p: &mut Preview, tab: i32) -> Vec<String> {
    p.open_on(tab, 0);
    p.settle();
    let mut ids = vec![p.cursor().1];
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
fn the_tabs_hold_what_they_are_for() {
    let style = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../nxe/nxe/overlay/overlay.slint");
    let mut p = Preview::new(&style, 1920, 1080, data(true, 1)).expect("the guide compiles");
    // the card has a menu when there is something to change in the game: its volume
    let state = State {
        game: GameSound::Level(70),
        ..State::default()
    };
    p.levels(state, false);
    p.settle();

    let player = walk(&mut p, 2);
    assert_eq!(
        player,
        [
            "nav.resume",
            "nav.quit-game",
            "nav.home",
            "nav.controllers",
            // 1.53: under the rows stands the card of the game
            "hot.card"
        ],
        "the player's tab"
    );
    // 1.27: no Controllers tab; the tabs are Favourites, Games, the player's, System
    let system = walk(&mut p, 3);
    assert_eq!(system, ["nav.settings", "power.menu"], "the System tab");
    for t in 0..4 {
        let all = walk(&mut p, t);
        for gone in [
            "nav.library",
            "nav.figures",
            "nav.themes",
            "nav.profile",
            "nav.controller-order",
            "nav.controller-settings",
            "nav.layout",
        ] {
            assert!(!all.contains(&gone.to_string()), "{gone} is in tab {t}");
        }
    }

    // nothing can be changed in the game: the card is a picture, and the bar does not go to it
    p.levels(State::default(), false);
    p.settle();
    let player = walk(&mut p, 2);
    assert_eq!(
        player,
        ["nav.resume", "nav.quit-game", "nav.home", "nav.controllers"],
        "a game with nothing to change"
    );

    // no game: the player's tab has Home and Controllers, and over nothing there is no card
    p.reload(data(false, 0));
    p.settle();
    let player = walk(&mut p, 2);
    assert_eq!(
        player,
        ["nav.home", "nav.controllers"],
        "no game: the player's tab"
    );
}
