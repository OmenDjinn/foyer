//! "Volume and brightness" of the System tab and its small menu (Theme API 1.39) under the pad and the mouse, in the
//! overlay's guide. One test: Slint's platform is one per thread. `LCO_OVERLAY_PNG_DIR=/some/dir` also leaves pictures
//! (`levels-closed`, `levels-volume`, `levels-brightness`, `levels-muted`), `LCO_OVERLAY_ONLY=WxH` sets the size.
use lco_core::guide::{GuideContext, GuideSnapshot, RunningFacts};
use lco_core::hot::{GameSound, Level, State};
use lco_overlay::preview::{Preview, PreviewData};
use std::path::{Path, PathBuf};

mod common;
use common::rows;

const SYSTEM: i32 = 3;

fn data() -> PreviewData {
    PreviewData {
        game: Some(("Halo Infinite".into(), true)),
        snapshot: Some(GuideSnapshot {
            version: lco_core::guide::FORMAT_VERSION,
            profile_name: "Sam".into(),
            user_rows: rows(&[("nav.profile", "Profile"), ("nav.home", "Home")]),
            settings_rows: rows(&[("nav.settings", "Settings")]),
            favourites: vec![],
            recent: vec![],
            running: Some(RunningFacts {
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
        }),
        pads: 1,
        family: "xbox".into(),
    }
}

fn state(pct: u32, muted: bool, brightness: Option<u32>) -> State {
    State {
        volume: Some(Level { pct, muted }),
        brightness,
        game: GameSound::NoGame,
        ..State::default()
    }
}

fn events(p: &mut Preview, key: &str) -> Vec<String> {
    let _ = p.take_events();
    p.key(key);
    p.settle();
    p.take_events()
}

fn click(p: &mut Preview, x: f32, y: f32) -> Vec<String> {
    let _ = p.take_events();
    p.click(x, y);
    p.settle();
    p.take_events()
}

fn hints(p: &Preview) -> Vec<String> {
    p.row_hints().into_iter().map(|(_, l)| l).collect()
}

#[test]
fn the_volume_and_the_brightness_in_one_menu() {
    let style = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../nxe/nxe/overlay/overlay.slint");
    let out = std::env::var_os("LCO_OVERLAY_PNG_DIR").map(PathBuf::from);
    let (w, h): (u32, u32) = std::env::var("LCO_OVERLAY_ONLY")
        .ok()
        .and_then(|o| {
            let (w, h) = o.split_once('x')?;
            Some((w.parse().ok()?, h.parse().ok()?))
        })
        .unwrap_or((1920, 1080));
    let k = w as f32 / 1280.0;
    let mut p = Preview::new(&style, w, h, data()).expect("the guide compiles");
    let shoot = |p: &mut Preview, name: &str| {
        p.settle();
        if let Some(out) = &out {
            p.save_png(&out.join(format!("{name}.png"))).unwrap();
        }
    };
    let none: Vec<String> = Vec::new();
    let ev = |s: &str| vec![s.to_string()];
    let at = |p: &Preview, id: &str, what: &str| {
        assert_eq!(p.cursor(), (SYSTEM, id.to_string()), "{what}")
    };

    p.levels(state(80, false, Some(100)), false);
    p.open_on(SYSTEM, 0);
    p.settle();
    at(&p, "hot.levels", "one row, the first");
    assert_eq!(hints(&p), ["Select", "Tab", "Back"]);
    shoot(&mut p, "levels-closed");
    assert_eq!(events(&mut p, "activate"), ev("Invoke(\"hot.levels\")"));

    // open: the bar on the volume; left and right step it, A mutes it
    p.levels(state(80, false, Some(100)), true);
    p.settle();
    at(&p, "hot.volume", "the volume first");
    assert_eq!(hints(&p), ["Mute", "Adjust", "Back"]);
    shoot(&mut p, "levels-volume");
    assert_eq!(events(&mut p, "right"), ev("Nudge(\"hot.volume\", 1)"));
    assert_eq!(events(&mut p, "left"), ev("Nudge(\"hot.volume\", -1)"));
    assert_eq!(events(&mut p, "activate"), ev("Invoke(\"hot.volume\")"));
    assert_eq!(events(&mut p, "up"), none);
    at(&p, "hot.volume", "it stops at the top");

    // the brightness: stepped, and A is nothing
    assert_eq!(events(&mut p, "down"), none);
    at(&p, "hot.brightness", "down");
    assert_eq!(hints(&p), ["Adjust", "Back"]);
    shoot(&mut p, "levels-brightness");
    assert_eq!(events(&mut p, "left"), ev("Nudge(\"hot.brightness\", -1)"));
    assert_eq!(events(&mut p, "activate"), none, "nothing to switch");
    assert_eq!(events(&mut p, "down"), none);
    at(&p, "hot.brightness", "it stops at the bottom");

    // new values keep the bar where it is; the tabs do not turn; B asks the host to close it
    p.hot_values(state(80, false, Some(95)));
    p.settle();
    at(&p, "hot.brightness", "a step keeps the row");
    for key in ["lb", "rb", "x", "y"] {
        assert_eq!(events(&mut p, key), none, "{key} in the menu");
        at(&p, "hot.brightness", key);
    }
    assert_eq!(events(&mut p, "back"), ev("MenuClose"));

    // muted: A says the other word
    p.levels(state(80, true, Some(100)), false);
    p.settle();
    p.levels(state(80, true, Some(100)), true);
    p.settle();
    at(&p, "hot.volume", "opened again: at the top");
    assert_eq!(hints(&p), ["Unmute", "Adjust", "Back"]);
    shoot(&mut p, "levels-muted");

    // the mouse: a row, and beside the menu
    assert_eq!(
        click(&mut p, 600.0 * k, 280.0 * k),
        ev("Invoke(\"hot.volume\")")
    );
    assert_eq!(click(&mut p, 600.0 * k, 317.0 * k), none);
    at(&p, "hot.brightness", "a click takes the bar there");
    for (x, y, what) in [
        // the box with the meters begins at 460: beside it stand the signs of the rows
        (440.0, 275.0, "the row beside it"),
        (600.0, 480.0, "a row under it"),
        (348.7, 355.0, "another tab"),
    ] {
        assert_eq!(click(&mut p, x * k, y * k), ev("MenuClose"), "{what}");
        assert_eq!(p.cursor().0, SYSTEM, "{what}");
    }

    // closed: the bar is on its row, and B is the guide's again
    p.levels(state(80, false, Some(100)), false);
    p.settle();
    at(&p, "hot.levels", "closed");
    assert_eq!(events(&mut p, "back"), none);

    // the host puts another tab in front: it is told to close the menu
    p.levels(state(80, false, Some(100)), true);
    p.settle();
    let _ = p.take_events();
    p.open_on(2, 0);
    p.settle();
    assert_eq!(p.take_events(), ev("MenuClose"));

    // a screen with no brightness: one row in the menu
    p.levels(state(80, false, None), false);
    p.open_on(SYSTEM, 0);
    p.settle();
    p.levels(state(80, false, None), true);
    p.settle();
    at(&p, "hot.volume", "only the volume");
    assert_eq!(events(&mut p, "down"), none);
    at(&p, "hot.volume", "nothing under it");
}
