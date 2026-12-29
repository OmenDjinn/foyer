//! The quit confirm of the overlay (the NXE panel: the game's picture and name, the warning, Stop and
//! Cancel) drawn headless at several sizes with names of every sort: PNGs to `$LCO_OVERLAY_PNG_DIR`
//! (and a copy in `$LCO_OVERLAY_PNG_COPY` when that folder's parent exists),
//! and the layout checked by geometry: nothing stands over anything else. One test function (Slint's
//! platform is one per thread).

use lco_core::guide::{GuideContext, GuideSnapshot, PowerAction, RunningFacts, SnapGame};
use lco_overlay::preview::{Preview, PreviewData};
use std::path::{Path, PathBuf};

mod common;
use common::rows;

const LONG: &str = "The Elder Scrolls V: Skyrim Special Edition \u{2013} Anniversary Upgrade Deluxe Collector's Bundle";

fn picture(dir: &Path) -> PathBuf {
    let p = dir.join("cover.png");
    let mut img = image::RgbaImage::new(300, 450);
    for (x, y, px) in img.enumerate_pixels_mut() {
        *px = image::Rgba([(40 + x / 3) as u8, (90 + y / 5) as u8, 160, 255]);
    }
    img.save(&p).unwrap();
    p
}

fn data(name: &str, art: Option<&Path>) -> PreviewData {
    let game = SnapGame {
        id: "1".into(),
        uuid: "uuid-1".into(),
        name: name.into(),
        thumbnail: art.map(|a| a.to_path_buf()),
        cover: None,
    };
    let snap = GuideSnapshot {
        version: lco_core::guide::FORMAT_VERSION,
        profile_name: "Sam".into(),
        user_rows: rows(&[("nav.profile", "Profile"), ("nav.home", "Home")]),
        settings_rows: rows(&[("nav.settings", "Settings")]),
        favourites: vec![game.clone()],
        recent: vec![game],
        running: Some(RunningFacts {
            uuid: Default::default(),
            id: "1".into(),
            name: name.into(),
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
        game: Some((name.into(), true)),
        snapshot: Some(snap),
        pads: 1,
        family: "xbox".into(),
    }
}

/// A game that is on no shelf: the console's snapshot has its picture only as `running_thumbnail`.
fn data_off_shelf(name: &str, art: Option<&Path>) -> PreviewData {
    let mut d = data(name, None);
    let s = d.snapshot.as_mut().unwrap();
    s.favourites.clear();
    s.recent.clear();
    s.running_thumbnail = art.map(|a| a.to_path_buf());
    d
}

#[test]
fn the_quit_confirm_never_overlaps() {
    let style = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../nxe/nxe/overlay/overlay.slint");
    let out = PathBuf::from(
        std::env::var_os("LCO_OVERLAY_PNG_DIR")
            .unwrap_or_else(|| std::env::temp_dir().join("lco-overlay-png").into()),
    );
    let copy = PathBuf::from(std::env::var_os("LCO_OVERLAY_PNG_COPY").unwrap_or_default());
    let tmp = tempfile::tempdir().unwrap();
    let cover = picture(tmp.path());

    let word = "W".repeat(80);
    let cjk = "\u{30b2}\u{30fc}\u{30e0}".repeat(30);
    let emoji = "\u{1f3ae}Game\u{1f525}".repeat(12);
    let hundreds = "Long Name ".repeat(20);
    let cases: Vec<(&str, String, bool)> = vec![
        ("celeste", "Celeste".into(), false),
        ("celeste-art", "Celeste".into(), true),
        ("long", LONG.into(), false),
        ("long-art", LONG.into(), true),
        ("word80", word, false),
        ("cjk", cjk, false),
        ("emoji", emoji, false),
        ("one", "X".into(), false),
        ("two-hundred", hundreds, false),
    ];
    let sizes = [(1920u32, 1080u32), (2560, 1440), (1280, 720), (3840, 2160)];

    let mut p = Preview::new(&style, sizes[0].0, sizes[0].1, data("Celeste", None))
        .expect("the theme compiles");
    let mut checked = 0;
    for (w, h) in sizes {
        // 1080p and 1440p get every picture, the others the plain checks only
        let saves = w == 1920 || w == 2560;
        for (tag, name, art) in &cases {
            p.set_data(data(name, art.then_some(cover.as_path())));
            p.resize(w, h);
            p.reopen();
            p.quit_confirm();
            p.ask_select(1);
            p.settle();
            let g = p.ask_geometry();
            let ctx = format!("{tag} at {w}x{h}: {g:?}");
            assert!(g.name_lines >= 1 && g.name_lines <= 2, "name lines {ctx}");
            assert!(g.name_top >= g.slab_top, "name inside the panel {ctx}");
            assert!(g.name_bottom <= g.warn_top, "name above the warning {ctx}");
            assert!(
                g.warn_bottom <= g.rows_top,
                "warning above the buttons {ctx}"
            );
            assert!(
                g.picture_bottom <= g.warn_top,
                "picture above the warning {ctx}"
            );
            assert!(g.rows_top < g.slab_bottom, "buttons in the panel {ctx}");
            assert!(g.slab_top >= 0.0, "the panel on the screen {ctx}");
            checked += 1;
            if saves {
                let file = format!("{w}x{h}-{tag}.png");
                p.save_png(&out.join(&file)).unwrap();
                if copy.parent().is_some_and(|d| d.exists()) {
                    p.save_png(&copy.join(&file)).unwrap();
                }
            }
        }
        // the selection: Stop with the bar, then Cancel
        p.set_data(data("Celeste", None));
        p.resize(w, h);
        p.reopen();
        p.quit_confirm();
        for sel in 0..2 {
            p.ask_select(sel);
            p.settle();
            if saves {
                let file = format!("{w}x{h}-sel{sel}.png");
                p.save_png(&out.join(&file)).unwrap();
                if copy.parent().is_some_and(|d| d.exists()) {
                    p.save_png(&copy.join(&file)).unwrap();
                }
            }
        }
        // a power confirm: the sign and the text, no picture
        p.power_confirm(PowerAction::Restart);
        p.ask_select(1);
        p.settle();
        let g = p.ask_geometry();
        assert!(g.warn_bottom <= g.rows_top, "power {w}x{h}: {g:?}");
        if saves {
            let file = format!("{w}x{h}-restart.png");
            p.save_png(&out.join(&file)).unwrap();
            if copy.parent().is_some_and(|d| d.exists()) {
                p.save_png(&copy.join(&file)).unwrap();
            }
        }
        p.ui_ask_off();
        p.settle();
    }
    assert_eq!(checked, sizes.len() * cases.len());

    // the pointer, at 1080p: a click on Stop answers 0, on Cancel 1, outside the panel -1; a hover is a pick of its row
    let (w, h) = (1920u32, 1080u32);
    p.set_data(data("Celeste", None));
    p.resize(w, h);
    p.reopen();
    p.quit_confirm();
    p.settle();
    let g = p.ask_geometry();
    let s = h as f32 / 720.0;
    let (cx, row) = (w as f32 / 2.0, 42.0 * s);
    p.take_asks();
    p.hover(cx, g.rows_top + row * 1.5);
    p.settle();
    let hovered = p.take_asks();
    assert!(hovered.iter().any(|a| *a == 101), "hover {hovered:?}");
    p.click(cx, g.rows_top + row * 0.5);
    p.settle();
    assert_eq!(p.take_asks().last(), Some(&0), "click on Stop");
    p.reopen();
    p.quit_confirm();
    p.settle();
    p.click(cx, g.rows_top + row * 1.5);
    p.settle();
    assert_eq!(p.take_asks().last(), Some(&1), "click on Cancel");
    p.reopen();
    p.quit_confirm();
    p.settle();
    p.click(40.0, 40.0);
    p.settle();
    assert_eq!(p.take_asks().last(), Some(&-1), "click outside");

    // a game on no shelf gets its picture from the snapshot's running_thumbnail: the frame differs
    // from the letter tile, and is the frame a shelf game's picture makes
    let mut frames = Vec::new();
    for (tag, d) in [
        ("tile", data_off_shelf("Celeste", None)),
        ("snapshot", data_off_shelf("Celeste", Some(cover.as_path()))),
        ("shelf", data("Celeste", Some(cover.as_path()))),
    ] {
        p.set_data(d);
        p.resize(w, h);
        p.reopen();
        p.quit_confirm();
        p.ask_select(1);
        p.settle();
        let file = tmp.path().join(format!("{tag}.png"));
        p.save_png(&file).unwrap();
        frames.push(std::fs::read(&file).unwrap());
    }
    assert_ne!(
        frames[0], frames[1],
        "the snapshot's picture is drawn, not the letter tile"
    );
    assert_eq!(frames[1], frames[2], "the same picture as a shelf game's");
}
