//! What each tab of the guide holds in the overlay: the player's tab (with the game's rows and Controllers), the
//! System tab (Settings, then the power rows), and no Game
//! library, avatars or themes row anywhere, even when a snapshot carries them. One test function.

use lco_core::guide::{GuideContext, GuideSnapshot, RunningFacts};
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
    p.settle();

    let player = walk(&mut p, 2);
    assert_eq!(
        player,
        [
            "nav.resume",
            "nav.quit-game",
            "nav.profile",
            "nav.home",
            "nav.controllers"
        ],
        "the player's tab"
    );
    // 1.27: no Controllers tab; the tabs are Favourites, Games, the player's, System
    let system = walk(&mut p, 3);
    assert_eq!(system[0], "nav.settings", "Settings opens the system tab");
    assert!(system.len() > 1, "the power rows follow: {system:?}");
    for t in 0..4 {
        let all = walk(&mut p, t);
        for gone in [
            "nav.library",
            "nav.figures",
            "nav.themes",
            "nav.controller-order",
            "nav.controller-settings",
            "nav.layout",
        ] {
            assert!(!all.contains(&gone.to_string()), "{gone} is in tab {t}");
        }
    }

    // no game: the player's tab has Profile, Home and Controllers
    p.reload(data(false, 0));
    p.settle();
    let player = walk(&mut p, 2);
    assert_eq!(
        player,
        ["nav.profile", "nav.home", "nav.controllers"],
        "no game: the player's tab"
    );
}
