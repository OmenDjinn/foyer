//! The guide in the overlay moves like the console's: the open, a tab turn, a row move and the close play out
//! over several frames, and reduced motion draws them at once. One test function (Slint's platform is one per thread).
//!
//! Frame PNGs go to `$LCO_OVERLAY_MOTION_DIR` when it is set. In a release build the worst frame of each
//! step must stay under 16 ms (a frame callback) at 1080p and 1440p.

use lco_core::guide::{GuideContext, GuideMotion, GuideSnapshot, RunningFacts, SnapGame};
use lco_overlay::preview::{Preview, PreviewData};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

mod common;
use common::rows;

fn data(motion: GuideMotion) -> PreviewData {
    let g: Vec<SnapGame> = (0..8)
        .map(|i| SnapGame {
            id: i.to_string(),
            uuid: format!("uuid-{i}"),
            name: format!("Game {i}"),
            thumbnail: None,
            cover: None,
        })
        .collect();
    let snap = GuideSnapshot {
        version: lco_core::guide::FORMAT_VERSION,
        profile_name: "Sam".into(),
        user_rows: rows(&[("nav.profile", "Profile"), ("nav.home", "Home")]),
        settings_rows: rows(&[("nav.settings", "Settings")]),
        favourites: g[..4].to_vec(),
        recent: g,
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
        motion,
        page: String::new(),
        share: None,
    };
    PreviewData {
        game: Some(("Halo Infinite".into(), true)),
        snapshot: Some(snap),
        pads: 2,
        family: "xbox".into(),
    }
}

/// Play frames at a 16 ms pace until idle; every frame's draw time, and its PNG when `dir` is given.
fn frames(p: &mut Preview, dir: Option<&Path>, tag: &str) -> Vec<Duration> {
    let mut times = Vec::new();
    let start = Instant::now();
    let mut n = 0;
    while start.elapsed() < Duration::from_secs(3) {
        match p.render() {
            Some(d) => {
                times.push(d.time);
                if let Some(dir) = dir {
                    p.save_png(&dir.join(format!("{tag}-{n:02}.png"))).unwrap();
                }
                n += 1;
            }
            None if !p.animating() => break,
            None => {}
        }
        std::thread::sleep(Duration::from_millis(16));
    }
    times
}

fn worst(t: &[Duration]) -> Duration {
    t.iter().max().copied().unwrap_or_default()
}

#[test]
fn the_guide_moves_in_the_overlay() {
    let style = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../nxe/nxe/overlay/overlay.slint");
    let out: Option<PathBuf> = std::env::var_os("LCO_OVERLAY_MOTION_DIR").map(PathBuf::from);
    if let Some(o) = &out {
        std::fs::create_dir_all(o).unwrap();
    }
    let mut p = Preview::new(&style, 1920, 1080, data(GuideMotion::default())).expect("compiles");
    let release = !cfg!(debug_assertions);
    // a debug build draws slowly: fewer frames fit in a move
    let few = if release { 4 } else { 2 };
    for (w, h) in [(1920u32, 1080u32), (2560, 1440)] {
        let tag = format!("{w}x{h}");
        p.resize(w, h);
        let dir = out.as_ref().map(|o| o.join(&tag));
        if let Some(d) = &dir {
            std::fs::create_dir_all(d).unwrap();
        }
        let d = dir.as_deref();

        // the open: several frames, not one
        p.reopen();
        let open = frames(&mut p, d, "open");
        assert!(
            open.len() >= few,
            "{tag}: the open plays ({} frames)",
            open.len()
        );

        p.open_on(2, 0);
        frames(&mut p, None, "x");
        // a tab turn
        p.key("right");
        let turn = frames(&mut p, d, "turn");
        assert!(
            turn.len() >= few,
            "{tag}: a tab turn plays ({} frames)",
            turn.len()
        );
        // a row move
        p.open_on(1, 0);
        frames(&mut p, None, "x");
        p.key("down");
        let row = frames(&mut p, d, "row");
        assert!(
            row.len() >= few.min(3),
            "{tag}: a row move plays ({} frames)",
            row.len()
        );
        // the close keeps drawing while it shrinks
        p.ui_ask_off();
        let close = p.close();
        assert!(
            close.len() >= few,
            "{tag}: the close plays ({} frames)",
            close.len()
        );
        let close: Vec<Duration> = close.iter().map(|d| d.time).collect();

        println!(
            "{tag}: worst frame ms: open {:?} turn {:?} row {:?} close {:?} (frames {} {} {} {})",
            worst(&open),
            worst(&turn),
            worst(&row),
            worst(&close),
            open.len(),
            turn.len(),
            row.len(),
            close.len()
        );
        if release {
            for (n, t) in [
                ("open", &open),
                ("turn", &turn),
                ("row", &row),
                ("close", &close),
            ] {
                assert!(
                    worst(t) < Duration::from_millis(16),
                    "{tag}: {n} worst frame {:?}",
                    worst(t)
                );
            }
        }
    }

    // the backdrop comes the way the console's own guide dims: most of it in the first frame, over the whole
    // window alike, then the rest in steps
    p.resize(1920, 1080);
    p.reopen();
    let mut steps = Vec::new();
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(3) {
        match p.render() {
            Some(_) => {
                let a = p.alpha_at(4, 4);
                for (x, y) in [(1915, 4), (4, 1075), (1915, 1075), (960, 2)] {
                    assert_eq!(p.alpha_at(x, y), a, "the backdrop reaches every edge");
                }
                steps.push(a);
            }
            None if !p.animating() => break,
            None => {}
        }
        std::thread::sleep(Duration::from_millis(16));
    }
    println!("backdrop alpha while opening: {steps:?}");
    assert!(
        (156..=205).contains(&steps[0]),
        "the first frame is about 63 % black, not clear and not full: {steps:?}"
    );
    assert!(
        steps.windows(2).all(|w| w[1] >= w[0]),
        "the backdrop only gets darker: {steps:?}"
    );
    assert_eq!(*steps.last().unwrap(), 224, "as dark as before: {steps:?}");
    // closed half-way through, it clears from where it is: never darker, never a jump back
    p.reopen();
    p.render();
    p.shut();
    let mut half = vec![p.alpha_at(4, 4)];
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(3) {
        match p.render() {
            Some(_) => half.push(p.alpha_at(4, 4)),
            None if !p.animating() => break,
            None => {}
        }
        std::thread::sleep(Duration::from_millis(16));
    }
    assert!(
        half.windows(2).all(|w| w[1] <= w[0]) && half.last() == Some(&0),
        "closed early it only gets lighter: {half:?}"
    );

    // the backdrop clears with the shrink, in steps, and is gone when the close ends (the window hides then): the game
    // behind does not come back in one jump
    p.resize(1920, 1080);
    p.reopen();
    frames(&mut p, None, "x");
    let dark = p.alpha_at(4, 4);
    assert!(dark > 200, "open: the game behind is dimmed (alpha {dark})");
    // a place just over the panel, clear of the words there: a panel that swelled before it shrinks would cover it
    let over = |p: &Preview| p.alpha_at(1050, 298);
    p.shut();
    let mut steps = vec![dark];
    let mut edge = vec![over(&p)];
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(3) {
        match p.render() {
            Some(_) => {
                if let Some(o) = &out {
                    p.save_rgba(&o.join(format!("exit-{:02}.png", steps.len())))
                        .unwrap();
                }
                steps.push(p.alpha_at(4, 4));
                edge.push(over(&p));
            }
            None if !p.animating() => break,
            None => {}
        }
        std::thread::sleep(Duration::from_millis(16));
    }
    let took = start.elapsed();
    println!("backdrop alpha while closing: {steps:?} in {took:?}, over the panel {edge:?}");
    assert!(
        edge.windows(2).all(|w| w[1] <= w[0]),
        "the panel does not swell before it shrinks: {edge:?}"
    );
    assert!(
        steps.windows(2).all(|w| w[1] <= w[0]),
        "the backdrop only gets lighter: {steps:?}"
    );
    assert_eq!(
        *steps.last().unwrap(),
        0,
        "the backdrop is gone at the end: {steps:?}"
    );
    let between = steps.iter().filter(|a| **a > 10 && **a < dark - 10).count();
    assert!(
        between >= few,
        "the backdrop fades in steps, not at once: {steps:?}"
    );

    // reduced motion: a turn is one frame and nothing keeps moving
    p.set_data(data(GuideMotion {
        scale: 1.0,
        reduced: true,
    }));
    p.resize(1920, 1080);
    p.reopen();
    frames(&mut p, None, "x");
    p.open_on(2, 0);
    frames(&mut p, None, "x");
    p.key("right");
    let calm = frames(&mut p, None, "x");
    assert!(
        calm.len() <= 2,
        "reduced motion draws at once ({} frames)",
        calm.len()
    );
    assert!(!p.animating());
    assert_eq!(p.close().len() <= 2, true);
}
