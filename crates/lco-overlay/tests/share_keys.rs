//! The Share tab's theme (1.34) under the pad and the mouse, in every state: the rows, the strip, the grown preview,
//! its menu, the small menu of "Save gameplay" (1.39), and every way another tab can come in front while something of the tab's is open.
//! One test: Slint's platform is one per thread. With `LCO_OVERLAY_PNG_DIR` it also leaves pictures.
use lco_core::guide::{GuideContext, GuideSnapshot, RunningFacts};
use lco_core::share::{Facts, Recorder, Status};
use lco_overlay::preview::{Preview, PreviewData};
use std::path::{Path, PathBuf};

mod common;
use common::rows;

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

fn events(p: &mut Preview, key: &str) -> Vec<String> {
    let _ = p.take_events();
    p.key(key);
    p.settle();
    p.take_events()
}

fn shoot(p: &mut Preview, out: &Option<PathBuf>, name: &str) {
    p.settle();
    if let Some(out) = out {
        p.save_png(&out.join(format!("{name}.png"))).unwrap();
    }
}

#[test]
fn the_share_tab_keys() {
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
    let none: Vec<String> = Vec::new();
    let ev = |s: &str| vec![s.to_string()];
    let at =
        |p: &Preview, id: &str, what: &str| assert_eq!(p.cursor(), (3, id.to_string()), "{what}");

    p.open_on(3, 0);
    p.captures_strip(7, 0);
    p.settle();
    at(&p, "share.shot", "start");
    for key in ["down", "down"] {
        assert_eq!(events(&mut p, key), none);
    }
    at(&p, "nav.captures", "last row");
    // down from the last row lands on the strip; the row's id stays
    assert_eq!(events(&mut p, "down"), none);
    at(&p, "nav.captures", "on the strip");
    shoot(&mut p, &out, "x-strip-lit-first");
    assert_eq!(events(&mut p, "down"), none, "nothing under the strip");
    at(&p, "nav.captures", "down on the strip");
    // LB and RB turn the tabs from the strip as from any row (1.35), and the strip is left
    for (key, other, tab) in [("lb", "rb", 2), ("rb", "lb", 4)] {
        assert_eq!(events(&mut p, key), none, "strip {key}");
        assert_eq!(p.cursor().0, tab, "strip {key}");
        assert_eq!(events(&mut p, other), none);
        at(&p, "nav.captures", "back on the tab");
        let row = events(&mut p, "activate");
        assert!(
            !row.iter().any(|e| e.starts_with("CaptureAct")),
            "the bar is on the row, not on the strip: {row:?}"
        );
        assert_eq!(events(&mut p, "down"), none);
    }
    assert_eq!(events(&mut p, "activate"), ev("CaptureAct(\"open\")"));
    assert_eq!(events(&mut p, "right"), ev("CaptureNudge(1)"));
    at(&p, "nav.captures", "right on the strip keeps the tab");
    assert_eq!(
        events(&mut p, "back"),
        none,
        "B on the strip is as on any row: the host closes"
    );
    // up leaves it: A is the row again
    assert_eq!(events(&mut p, "up"), none);
    at(&p, "nav.captures", "left the strip");
    let row = events(&mut p, "activate");
    assert!(!row.iter().any(|e| e.starts_with("CaptureAct")), "{row:?}");
    p.open_on(3, 2);
    p.settle();
    assert_eq!(events(&mut p, "down"), none);
    p.captures_strip(7, 3);
    shoot(&mut p, &out, "x-strip-lit-middle");
    assert_eq!(events(&mut p, "left"), ev("CaptureNudge(-1)"));
    p.captures_strip(7, 6);
    shoot(&mut p, &out, "x-strip-lit-end");
    assert_eq!(events(&mut p, "right"), none, "right on the last card");
    at(&p, "nav.captures", "still here");
    p.captures_strip(7, 0);
    p.settle();
    assert_eq!(
        events(&mut p, "left"),
        none,
        "left on the first card turns the tab"
    );
    assert_eq!(p.cursor().0, 2);

    // grown: no key reaches the guide or its tabs
    p.open_on(3, 2);
    p.settle();
    assert_eq!(events(&mut p, "down"), none);
    p.captures_grown(7, 0, "playing", 0.4, "");
    p.settle();
    for key in ["up", "down", "secondary", "tertiary"] {
        assert_eq!(events(&mut p, key), none, "grown {key}");
        at(&p, "nav.captures", key);
    }
    for (key, want) in [
        ("activate", "CaptureAct(\"toggle\")"),
        ("back", "CaptureAct(\"close\")"),
        ("start", "CaptureAct(\"menu\")"),
        // left and right skip in the clip, the shoulders go to the capture before and after it (1.45)
        ("left", "CaptureAct(\"rewind\")"),
        ("right", "CaptureAct(\"forward\")"),
        ("lb", "CaptureNudge(-1)"),
        ("rb", "CaptureNudge(1)"),
    ] {
        assert_eq!(events(&mut p, key), ev(want), "grown {key}");
        at(&p, "nav.captures", key);
    }
    p.captures_menu(true);
    p.settle();
    for key in ["left", "right", "lb", "rb", "secondary", "tertiary", "up"] {
        assert_eq!(events(&mut p, key), none, "menu {key}");
        at(&p, "nav.captures", key);
    }
    assert_eq!(
        events(&mut p, "activate"),
        ev("CaptureAct(\"menu:folder\")")
    );
    assert_eq!(events(&mut p, "down"), none);
    assert_eq!(events(&mut p, "down"), none);
    shoot(&mut p, &out, "x-menu-delete");
    assert_eq!(
        events(&mut p, "activate"),
        ev("CaptureAct(\"menu:delete\")")
    );
    assert_eq!(events(&mut p, "back"), ev("CaptureAct(\"menu-close\")"));
    assert_eq!(events(&mut p, "start"), ev("CaptureAct(\"menu-close\")"));
    p.captures_menu(false);
    p.settle();
    p.captures_menu(true);
    p.settle();
    assert_eq!(
        events(&mut p, "activate"),
        ev("CaptureAct(\"menu:folder\")"),
        "a new menu starts at the top"
    );
    p.captures_menu(false);

    // 1.46: while the clip is trimmed X and Y are the host's too; every key says one thing
    p.captures_grown(7, 0, "paused", 0.4, "");
    for state in ["start", "end"] {
        p.captures_trim(state, 0.0, 1.0, 0.4);
        p.settle();
        for (key, want) in [
            ("activate", "CaptureAct(\"toggle\")"),
            ("back", "CaptureAct(\"close\")"),
            ("left", "CaptureAct(\"rewind\")"),
            ("right", "CaptureAct(\"forward\")"),
            ("lb", "CaptureNudge(-1)"),
            ("rb", "CaptureNudge(1)"),
            ("tertiary", "CaptureAct(\"play\")"),
            ("secondary", "CaptureAct(\"edge\")"),
        ] {
            assert_eq!(events(&mut p, key), ev(want), "{state} {key}");
            at(&p, "nav.captures", key);
        }
        for key in ["up", "down"] {
            assert_eq!(events(&mut p, key), none, "{state} {key}");
        }
    }
    p.captures_trim("save", 0.2, 0.6, 0.4);
    p.settle();
    for key in ["left", "right", "lb", "rb", "up"] {
        assert_eq!(events(&mut p, key), none, "save {key}");
    }
    assert_eq!(events(&mut p, "tertiary"), ev("CaptureAct(\"play\")"));
    assert_eq!(
        events(&mut p, "activate"),
        ev("CaptureAct(\"menu:trim-new\")")
    );
    assert_eq!(events(&mut p, "down"), none);
    assert_eq!(
        events(&mut p, "activate"),
        ev("CaptureAct(\"menu:trim-replace\")")
    );
    assert_eq!(events(&mut p, "back"), ev("CaptureAct(\"menu-close\")"));
    p.captures_strip(7, 0);
    p.settle();
    // shrunk again: the strip has the bar as before
    p.captures_strip(7, 0);
    p.settle();
    assert_eq!(events(&mut p, "activate"), ev("CaptureAct(\"open\")"));

    // the small menu of "Save gameplay": the lengths, the bar on the first
    p.open_on(3, 1);
    p.settle();
    assert_eq!(events(&mut p, "activate"), ev("Invoke(\"share.save\")"));
    p.share_drop(true);
    p.settle();
    let lengths = [15, 30, 60, 180, 300, 900].map(|s| format!("share.save.{s}"));
    at(&p, &lengths[0], "the first length");
    assert_eq!(events(&mut p, "up"), none);
    at(&p, &lengths[0], "it stops at the top");
    for id in &lengths[1..] {
        assert_eq!(events(&mut p, "down"), none);
        at(&p, id, "one length down");
    }
    shoot(&mut p, &out, "x-drop-last");
    assert_eq!(events(&mut p, "down"), none);
    at(&p, &lengths[5], "it stops at the bottom, no strip");
    // B asks the host to close it; the tabs, the other rows and the sides do nothing meanwhile
    assert_eq!(events(&mut p, "back"), ev("MenuClose"));
    for key in ["left", "right", "lb", "rb", "x", "y"] {
        assert_eq!(events(&mut p, key), none, "{key} in the menu");
        at(&p, &lengths[5], key);
    }
    // five minutes are kept: the 15 are grey, and A there is nothing
    assert_eq!(events(&mut p, "activate"), none, "a length not kept");
    assert_eq!(events(&mut p, "up"), none);
    assert_eq!(
        events(&mut p, "activate"),
        ev("Invoke(\"share.save.300\")"),
        "A on a length runs it"
    );
    p.share_drop(false);
    p.settle();
    at(&p, "share.save", "closed: on Save gameplay");
    shoot(&mut p, &out, "x-drop-closed");
    assert_eq!(events(&mut p, "back"), none);

    // the menu lies over the strip and takes the mouse there; a click beside it closes it and does nothing else
    p.share_drop(true);
    p.settle();
    at(&p, &lengths[0], "opened again: at the top");
    let _ = p.take_events();
    p.click(600.0 * k, (212.3 + 40.65 * 4.0 + 20.0) * k);
    p.settle();
    let got = p.take_events();
    assert!(
        got.len() == 1 && got[0].starts_with("Invoke(\"share.save."),
        "a click on a low length: {got:?}"
    );
    for (x, y, what) in [
        (460.0, 418.0, "the strip's first card"),
        (460.0, 230.0, "the first row"),
    ] {
        p.click(x * k, y * k);
        p.settle();
        assert_eq!(p.take_events(), ev("MenuClose"), "a click on {what}");
    }
    p.share_drop(false);
    p.settle();

    // no captures and no words: no strip, down stays on the last row
    p.captures_empty();
    p.open_on(3, 2);
    p.settle();
    let last = p.cursor().1;
    assert_ne!(last, "share.shot");
    assert_eq!(events(&mut p, "down"), none);
    at(&p, &last, "nothing to land on");

    // the mouse
    p.open_on(3, 0);
    p.captures_strip(7, 0);
    p.settle();
    let _ = p.take_events();
    p.click(682.0 * k, 418.0 * k);
    p.settle();
    assert_eq!(
        p.take_events(),
        ev("CaptureNudge(1)"),
        "a click on the older card"
    );
    p.click(506.0 * k, 418.0 * k);
    p.settle();
    assert_eq!(
        p.take_events(),
        ev("CaptureAct(\"open\")"),
        "a click on the lit card"
    );
    p.captures_grown(7, 0, "playing", 0.4, "");
    p.settle();
    p.click(640.0 * k, 300.0 * k);
    p.settle();
    assert_eq!(
        p.take_events(),
        ev("CaptureAct(\"toggle\")"),
        "a click on the picture"
    );
    p.click(80.0 * k, 470.0 * k);
    p.settle();
    assert_eq!(
        p.take_events(),
        ev("CaptureAct(\"close\")"),
        "a click beside it"
    );

    // ---- another tab in front while the small menu or the preview is open: the host is told to close them
    let drop_close = ev("MenuClose");
    // (1.46: whatever is open in it, a menu or the trimming)
    let close = ev("CaptureAct(\"away\")");
    let dropped = |p: &mut Preview| {
        p.captures_strip(7, 0);
        p.share_drop(false);
        p.open_on(3, 1);
        p.settle();
        p.share_drop(true);
        p.settle();
        let _ = p.take_events();
    };
    let tab_click = |p: &mut Preview, x: f32| {
        p.click(x * k, 355.0 * k);
        p.settle();
        p.take_events()
    };
    // a click on a tab at each side falls beside the menu: it closes, and the tab stays
    for x in [927.0, 348.7] {
        dropped(&mut p);
        assert_eq!(tab_click(&mut p, x), drop_close, "a click at {x}");
        assert_eq!(p.cursor().0, 3);
        p.share_drop(false);
    }
    // the host puts another tab in front
    dropped(&mut p);
    p.open_on(2, 0);
    p.settle();
    assert_eq!(p.take_events(), drop_close, "a jump of the host's");
    p.share_drop(false);

    // grown: it lies over the panel and its tabs, so a click where a tab was is one on the picture
    for x in [927.0, 348.7] {
        p.captures_strip(7, 0);
        p.open_on(3, 0);
        p.settle();
        p.captures_grown(7, 0, "playing", 0.4, "");
        p.settle();
        let _ = p.take_events();
        assert_eq!(
            tab_click(&mut p, x),
            ev("CaptureAct(\"toggle\")"),
            "a click over the tab at {x}"
        );
        assert_eq!(p.cursor().0, 3);
    }
    p.captures_strip(7, 0);
    p.open_on(3, 0);
    p.settle();
    p.captures_grown(7, 0, "playing", 0.4, "");
    p.settle();
    let _ = p.take_events();
    p.open_on(2, 0);
    p.settle();
    assert_eq!(p.take_events(), close, "a jump of the host's");
    // with the Start menu open too, and while a clip is trimmed
    for tab in [4, 2] {
        p.captures_strip(7, 0);
        p.open_on(3, 0);
        p.settle();
        p.captures_grown(7, 0, "playing", 0.4, "");
        p.captures_menu(true);
        p.settle();
        let _ = p.take_events();
        p.open_on(tab, 0);
        p.settle();
        assert_eq!(p.take_events(), close, "a jump to {tab}, menu open");
        p.captures_menu(false);
        p.captures_strip(7, 0);
        p.open_on(3, 0);
        p.settle();
        p.captures_grown(7, 0, "paused", 0.4, "");
        p.captures_trim("save", 0.2, 0.6, 0.6);
        p.settle();
        let _ = p.take_events();
        p.open_on(tab, 0);
        p.settle();
        assert_eq!(p.take_events(), close, "a jump to {tab}, trimming");
    }
    // a preview that the host grows after the tab was left (its answer came late)
    p.captures_strip(7, 0);
    p.settle();
    p.captures_grown(7, 0, "playing", 0.4, "");
    p.settle();
    assert_eq!(p.take_events(), close, "grown on another tab");
    // the game stops: the Share tab goes away under an open preview
    p.captures_strip(7, 0);
    p.open_on(3, 0);
    p.settle();
    p.captures_grown(7, 0, "playing", 0.4, "");
    p.settle();
    let _ = p.take_events();
    let mut stopped = data();
    stopped.game = None;
    if let Some(s) = stopped.snapshot.as_mut() {
        s.running = None;
        s.share = None;
        s.context = GuideContext::Console;
    }
    // as the overlay does: the rows again, and no Share rows (the preview not yet closed by the host)
    p.reload(stopped);
    p.share_drop(false);
    p.settle();
    assert_eq!(p.take_events(), close, "no Share tab any more");
}
