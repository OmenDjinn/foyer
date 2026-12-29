//! Pictures of the Share tab and the captures (Theme API 1.34), for work on the theme. Every state is seeded by
//! the preview harness without a player and without a file, drawn over a made-up game, and written as
//! `share-<state>.png`; the test checks that the values reached the globals, not how they are drawn.
//!
//! Run it: `LCO_OVERLAY_PNG_DIR=/some/dir cargo test -p lco-overlay --test share_render`. The theme comes from
//! `nxe/nxe/overlay/overlay.slint`, or `$LCO_OVERLAY_STYLE`; the size is 1920x1080, or `$LCO_OVERLAY_ONLY=WxH`
//! (also checked at 1280x720 and 2560x1440).
//!
//! The states: `share-rows` (the three rows), `share-drop` (the small menu of "Save gameplay"), `share-strip`,
//! `share-strip-second`, `share-strip-end` (seven cards, the bar on the first, second and last), `share-grown` (a
//! clip playing), `share-grown-shot` (a screenshot), `share-menu` (Start over the clip), `share-note` (a clip that
//! could not be played), `share-empty`. To add one: seed it with a `Preview` function and `shoot` it.
//! One test function (Slint's platform is one per thread).

use lco_core::guide::{GuideContext, GuideSnapshot, RunningFacts};
use lco_core::share::{Facts, Recorder, Status};
use lco_overlay::preview::{Preview, PreviewData};
use slint::Model;
use slint_interpreter::Value;
use std::path::{Path, PathBuf};

mod common;
use common::rows;

fn menu_id(p: &Preview) -> String {
    match p.global_value("GuideMenu", "menu-id") {
        Some(Value::String(s)) => s.to_string(),
        v => panic!("menu-id is {v:?}"),
    }
}

fn data() -> PreviewData {
    let snap = GuideSnapshot {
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
        share: Some(Facts {
            recorder: Recorder::Running(Status::default()),
            kept_seconds: 300,
            socket: "/nonexistent/gsr.sock".into(),
            game_name: "Halo Infinite".into(),
            pictures: "/nonexistent/pictures".into(),
            videos: "/nonexistent/videos".into(),
            output: "DP-1".into(),
            program: "/nonexistent/gsr".into(),
        }),
    };
    PreviewData {
        game: Some(("Halo Infinite".into(), true)),
        snapshot: Some(snap),
        pads: 1,
        family: "xbox".into(),
    }
}

fn get(p: &Preview, global: &str, name: &str) -> Value {
    p.global_value(global, name)
        .unwrap_or_else(|| panic!("{global}.{name}"))
}

fn text(p: &Preview, name: &str) -> String {
    match get(p, "Captures", name) {
        Value::String(s) => s.to_string(),
        v => panic!("Captures.{name} is {v:?}"),
    }
}

fn number(p: &Preview, name: &str) -> f64 {
    match get(p, "Captures", name) {
        Value::Number(n) => n,
        v => panic!("Captures.{name} is {v:?}"),
    }
}

fn flag(p: &Preview, global: &str, name: &str) -> bool {
    match get(p, global, name) {
        Value::Bool(b) => b,
        v => panic!("{global}.{name} is {v:?}"),
    }
}

/// The field `field` of every row of a model of structs.
fn column(p: &Preview, global: &str, name: &str, field: &str) -> Vec<Value> {
    match get(p, global, name) {
        Value::Model(m) => m
            .iter()
            .map(|r| match r {
                Value::Struct(s) => s.get_field(field).cloned().expect(field),
                v => panic!("a row of {global}.{name} is {v:?}"),
            })
            .collect(),
        v => panic!("{global}.{name} is {v:?}"),
    }
}

fn words(p: &Preview, global: &str, name: &str, field: &str) -> Vec<String> {
    column(p, global, name, field)
        .into_iter()
        .map(|v| match v {
            Value::String(s) => s.to_string(),
            v => panic!("{field} is {v:?}"),
        })
        .collect()
}

/// The size of the picture in `Captures.preview-image`.
fn frame(p: &Preview) -> (u32, u32) {
    match get(p, "Captures", "preview-image") {
        Value::Image(i) => (i.size().width, i.size().height),
        v => panic!("preview-image is {v:?}"),
    }
}

fn shoot(p: &mut Preview, out: &Path, name: &str) {
    p.settle();
    p.save_png(&out.join(format!("{name}.png"))).unwrap();
}

#[test]
fn the_share_states_reach_the_theme_and_are_drawn() {
    let style = std::env::var_os("LCO_OVERLAY_STYLE")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../nxe/nxe/overlay/overlay.slint")
        });
    let out = PathBuf::from(
        std::env::var_os("LCO_OVERLAY_PNG_DIR")
            .unwrap_or_else(|| std::env::temp_dir().join("lco-overlay-png").into()),
    );
    let (w, h) = std::env::var("LCO_OVERLAY_ONLY")
        .ok()
        .and_then(|o| {
            let (w, h) = o.split_once('x')?;
            Some((w.parse().ok()?, h.parse().ok()?))
        })
        .unwrap_or((1920, 1080));
    let mut p = Preview::new(&style, w, h, data()).expect("the guide compiles");
    // the host's frames are as large as the window needs them; a 21:9 one keeps the width (the made-up one is 420:180)
    let player = lco_core::share_tab::pip_size(h);
    let wide = (player.0, player.0 * 180 / 420);
    // the Share tab is the fourth
    p.open_on(3, 0);

    shoot(&mut p, &out, "share-rows");
    assert_eq!(
        words(&p, "GuideMenu", "share", "id"),
        ["share.shot", "share.save", "nav.captures"]
    );
    assert_eq!(
        column(&p, "GuideMenu", "share", "has-submenu"),
        [false, true, false].map(Value::Bool)
    );
    assert!(!flag(&p, "GuideMenu", "share-open"));
    assert!(words(&p, "GuideMenu", "share-options", "id").is_empty());

    p.share_drop(true);
    shoot(&mut p, &out, "share-drop");
    assert!(flag(&p, "GuideMenu", "share-open"));
    let options = words(&p, "GuideMenu", "share-options", "id");
    assert!(
        options.iter().any(|i| i == "share.save.30")
            && options.iter().any(|i| i == "share.save.900"),
        "{options:?}"
    );
    // 1.39: the same rows as the small menu of "share.save"
    assert_eq!(words(&p, "GuideMenu", "menu-items", "id"), options);
    assert_eq!(menu_id(&p), "share.save");
    p.share_drop(false);
    assert_eq!(menu_id(&p), "");
    assert!(words(&p, "GuideMenu", "menu-items", "id").is_empty());

    for (name, cursor) in [
        ("share-strip", 0),
        ("share-strip-second", 1),
        ("share-strip-end", 6),
    ] {
        p.captures_strip(7, cursor);
        shoot(&mut p, &out, name);
        assert_eq!(number(&p, "count"), 7.0);
        assert_eq!(number(&p, "cursor"), cursor as f64);
    }
    assert_eq!(words(&p, "Captures", "items", "id").len(), 7);
    assert_eq!(
        words(&p, "Captures", "items", "kind")[..3],
        ["clip", "shot", "clip"]
    );
    let shapes: Vec<(u32, u32)> = column(&p, "Captures", "items", "thumb")
        .into_iter()
        .take(3)
        .map(|v| match v {
            Value::Image(i) => (i.size().width, i.size().height),
            v => panic!("thumb is {v:?}"),
        })
        .collect();
    assert_eq!(shapes, [(320, 180), (420, 180), (320, 240)]);

    p.captures_grown(7, 0, "playing", 0.4, "");
    shoot(&mut p, &out, "share-grown");
    assert_eq!(text(&p, "preview-id"), "capture-0");
    assert_eq!(text(&p, "preview-state"), "playing");
    assert_eq!(text(&p, "preview-time-text"), "0:12 / 0:30");
    assert!(flag(&p, "Captures", "preview-has-image"));
    assert_eq!(frame(&p), player);
    assert_eq!(
        words(&p, "Captures", "preview-hints", "glyph"),
        ["a", "dpad-h", "lb+rb", "start", "b"]
    );
    // the cheap path: the time moves on, the strip is not touched
    p.captures_moved(0.5);
    assert_eq!(text(&p, "preview-time-text"), "0:15 / 0:30");
    assert_eq!(frame(&p), player);
    assert_eq!(number(&p, "count"), 7.0);

    p.captures_menu(true);
    shoot(&mut p, &out, "share-menu");
    assert!(flag(&p, "Captures", "menu-open"));
    assert_eq!(text(&p, "menu-title"), "Halo Infinite");
    assert_eq!(words(&p, "Captures", "menu", "id"), ["folder", "delete"]);
    p.captures_menu(false);
    assert!(!flag(&p, "Captures", "menu-open"));

    p.captures_grown(7, 1, "paused", 0.0, "");
    shoot(&mut p, &out, "share-grown-shot");
    assert_eq!(text(&p, "preview-id"), "capture-1");
    assert_eq!(text(&p, "preview-time-text"), "");
    assert_eq!(frame(&p), wide, "a 21:9 picture in the player's box");
    assert_eq!(
        words(&p, "Captures", "preview-hints", "glyph"),
        ["dpad-h", "start", "b"]
    );

    p.captures_grown(7, 2, "failed", 0.0, "This clip could not be played");
    shoot(&mut p, &out, "share-note");
    assert_eq!(text(&p, "preview-note"), "This clip could not be played");
    // no frame: the poster is the card's thumbnail
    assert_eq!(frame(&p), (320, 240));
    assert!(flag(&p, "Captures", "preview-has-image"));

    // 1.46: the clip is trimmed: its first picture, its last one, what to do with the part, and while that is done
    p.captures_grown(7, 0, "paused", 0.4, "");
    for (name, state, from, to, at) in [
        ("share-trim-start", "start", 0.0, 1.0, 0.2),
        ("share-trim-end", "end", 0.2, 1.0, 0.47),
        ("share-trim-save", "save", 0.2, 0.47, 0.26),
        ("share-trim-saving", "saving", 0.2, 0.47, 0.47),
    ] {
        p.captures_trim(state, from, to, at);
        shoot(&mut p, &out, name);
        assert_eq!(text(&p, "trim-state"), state);
        assert_eq!(number(&p, "trim-from"), f64::from(from));
        assert_eq!(number(&p, "trim-to"), f64::from(to));
        assert!(flag(&p, "Captures", "trim-has-strip"));
        assert_eq!(flag(&p, "Captures", "menu-open"), state == "save");
    }
    p.captures_trim("save", 0.2, 0.47, 0.26);
    assert_eq!(
        words(&p, "Captures", "menu", "id"),
        ["trim-new", "trim-replace"]
    );
    assert_eq!(
        words(&p, "Captures", "menu", "hint")[1],
        "The old one goes to the trash."
    );

    p.captures_empty();
    shoot(&mut p, &out, "share-empty");
    assert_eq!(number(&p, "count"), 0.0);
    assert_eq!(
        text(&p, "empty-text"),
        "This game's clips and screenshots show up here."
    );
    assert_eq!(text(&p, "preview-id"), "");
    assert!(!flag(&p, "Captures", "preview-has-image"));

    // what the theme says reaches the host
    let _ = p.take_events();
    assert!(p.theme_says("Captures", "nudge", &[Value::Number(1.0)]));
    assert!(p.theme_says("Captures", "act", &[Value::String("open".into())]));
    assert!(p.theme_says("GuideMenu", "share-drop", &[Value::String("toggle".into())]));
    assert_eq!(
        p.take_events(),
        [
            "CaptureNudge(1)",
            "CaptureAct(\"open\")",
            "ShareDrop(\"toggle\")"
        ]
    );
    // Start reaches the guide, which closes itself until the theme gives the captures a use for it
    p.key("start");
    p.settle();
    assert_eq!(p.take_events(), ["CloseLayer"]);
}
