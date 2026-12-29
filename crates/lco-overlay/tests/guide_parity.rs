//! The overlay's guide drawn with the same games, tab and size as the console's own guide shots, for
//! comparing the two (`$LCO_PARITY_DIR` gets `ov-<tab>.png` with alpha; without it nothing is written).
//! `$LCO_PARITY_ART` is a folder of cover jpgs named by slug.

use lco_core::guide::{GuideContext, GuideSnapshot, RunningFacts, SnapGame};
use lco_overlay::preview::{Preview, PreviewData};
use std::path::{Path, PathBuf};

mod common;
use common::rows;

#[test]
fn the_guide_in_the_overlay_for_the_parity_shots() {
    let Some(out) = std::env::var_os("LCO_PARITY_DIR").map(PathBuf::from) else {
        return;
    };
    let art = std::env::var_os("LCO_PARITY_ART").map(PathBuf::from);
    let list = [
        ("Cyberpunk 2077", "cyberpunk-2077"),
        ("Bloodborne", "bloodborne"),
        ("Army of Two", "army-of-two"),
        ("Super Smash Bros. Ultimate", "super-smash-bros-ultimate"),
        (
            "eFootball PES 2021 SEASON UPDATE",
            "efootball-pes-2021-season-update",
        ),
        ("DRAGON BALL Sparking ZERO", "dragon-ball-sparking-zero"),
        ("Marvel's Spider-Man 2", "marvels-spider-man-2"),
        ("Anno 1800", "anno-1800"),
        ("Hades", "hades"),
        ("Celeste", "celeste"),
    ];
    let g: Vec<SnapGame> = list
        .iter()
        .enumerate()
        .map(|(i, (n, s))| SnapGame {
            id: i.to_string(),
            uuid: format!("uuid-{i}"),
            name: n.to_string(),
            thumbnail: art.as_ref().map(|d| d.join(format!("{s}.jpg"))),
            cover: None,
        })
        .collect();
    let snap = GuideSnapshot {
        version: lco_core::guide::FORMAT_VERSION,
        profile_name: "Robin Al-Hakimi".into(),
        user_rows: rows(&[("nav.profile", "Profile"), ("nav.home", "Home")]),
        settings_rows: rows(&[("nav.settings", "Settings")]),
        favourites: g[1..2].to_vec(),
        recent: g,
        running: Some(RunningFacts {
            uuid: Default::default(),
            id: "1".into(),
            name: "Halo Infinite".into(),
            can_stop: true,
        }),
        context: GuideContext::InGame,
        portrait: std::env::var_os("LCO_PARITY_PORTRAIT").map(Into::into),
        running_thumbnail: None,
        running_wide: None,
        power_rows: None,
        motion: Default::default(),
        page: String::new(),
        share: None,
    };
    let style = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../nxe/nxe/overlay/overlay.slint");
    let mut p = Preview::new(
        &style,
        1920,
        1080,
        PreviewData {
            game: Some(("Halo Infinite".into(), true)),
            snapshot: Some(snap),
            pads: 0,
            family: "xbox".into(),
        },
    )
    .expect("the theme's guide compiles");
    p.render();
    for (i, n) in ["fav", "games", "player", "system"].iter().enumerate() {
        p.open_on(i as i32, 0);
        p.settle();
        p.save_rgba(&out.join(format!("ov-{n}.png"))).unwrap();
    }
}
