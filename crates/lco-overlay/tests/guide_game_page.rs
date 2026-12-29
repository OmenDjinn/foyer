//! A on a game of the Favourites or Games tab opens that game's page (the request `OpenGame`), it
//! never starts the game; the playing block's game-page button asks for the same page.

use lco_core::guide::{GuideContext, GuideSnapshot, RunningFacts, SnapGame};
use lco_overlay::preview::{Preview, PreviewData};
use std::path::Path;

mod common;
use common::rows;

fn games(keys: &[&str]) -> Vec<SnapGame> {
    keys.iter()
        .map(|k| SnapGame {
            id: k.to_string(),
            uuid: k.to_string(),
            name: format!("Game {k}"),
            thumbnail: None,
            cover: None,
        })
        .collect()
}

fn data() -> PreviewData {
    let snap = GuideSnapshot {
        version: lco_core::guide::FORMAT_VERSION,
        profile_name: "Sam".into(),
        user_rows: rows(&[("nav.profile", "Profile"), ("nav.home", "Home")]),
        settings_rows: rows(&[("nav.settings", "Settings")]),
        favourites: games(&["fav-1", "fav-2"]),
        recent: games(&["rec-1", "rec-2"]),
        running: Some(RunningFacts {
            uuid: Default::default(),
            id: "run-1".into(),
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
        game: Some(("Halo Infinite".to_string(), true)),
        snapshot: Some(snap),
        pads: 0,
        family: "xbox".into(),
    }
}

#[test]
fn a_on_a_game_row_asks_for_its_page() {
    let style = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../nxe/nxe/overlay/overlay.slint");
    let mut p = Preview::new(&style, 1920, 1080, data()).expect("the guide compiles");
    p.settle();
    p.take_events();

    // the second favourite
    p.open_on(0, 1);
    p.settle();
    assert_eq!(p.cursor().0, 0);
    p.key("activate");
    p.settle();
    assert_eq!(p.take_events(), ["CloseLayer", "OpenGame(\"fav-2\")"]);

    // the first of the Games tab
    p.open_on(1, 0);
    p.settle();
    p.key("activate");
    p.settle();
    assert_eq!(p.take_events(), ["CloseLayer", "OpenGame(\"rec-1\")"]);
}
