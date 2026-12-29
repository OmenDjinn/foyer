//! The theme's GuideView drawn by the overlay's own window, renderer and damage handling, without
//! Wayland: PNGs of the states the overlay has, and the timings of opening and turning a tab.
//! Slint's platform is one per thread, so everything is one test function.
//!
//! The PNGs go to `$LCO_OVERLAY_PNG_DIR` (default: the system temp dir). The art comes from
//! `$LCO_OVERLAY_ART_DIR` (a folder of jpgs); without it the tiles are the generated ones. `$LCO_OVERLAY_STYLE` names
//! another style file than the theme's own (for timing a copy of the theme with a layer left out).
//!
//! Knobs for finding what a turn costs (they change what is measured, never what is checked):
//! `$LCO_OVERLAY_ONLY=WxH` (for instance `1920x1080`, any size) runs that size only, which also gives clean PNGs of
//! it (a size that follows another one starts from a new blank buffer, and the renderer, which repaints only what
//! changed, leaves parts of it as they were); `$LCO_OVERLAY_TURNS=n` makes n tab turns instead of 24;
//! `$LCO_OVERLAY_RECTS=1` prints the rectangles the first two turns drew.

use lco_core::guide::{GuideContext, GuideSnapshot, RunningFacts, SnapGame};
use lco_overlay::preview::{OwnPage, Preview, PreviewData};
use std::path::{Path, PathBuf};
use std::time::Duration;

mod common;
use common::rows;

fn games(names: &[&str], art: &[PathBuf]) -> Vec<SnapGame> {
    names
        .iter()
        .enumerate()
        .map(|(i, n)| SnapGame {
            id: i.to_string(),
            uuid: format!("uuid-{i}"),
            name: n.to_string(),
            thumbnail: art.get(i % art.len().max(1)).cloned(),
            cover: None,
        })
        .collect()
}

fn art() -> Vec<PathBuf> {
    let Some(d) = std::env::var_os("LCO_OVERLAY_ART_DIR") else {
        return vec![];
    };
    let mut v: Vec<PathBuf> = std::fs::read_dir(d)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "jpg" || e == "png"))
        .collect();
    v.sort();
    v
}

fn data(names: &[&str], art: &[PathBuf]) -> PreviewData {
    let g = games(names, art);
    let snap = GuideSnapshot {
        version: lco_core::guide::FORMAT_VERSION,
        profile_name: "Sam".into(),
        user_rows: rows(&[
            ("nav.profile", "Profile"),
            ("nav.search", "Search"),
            ("nav.home", "Home"),
        ]),
        settings_rows: rows(&[("nav.settings", "Settings")]),
        favourites: g[..g.len().min(4)].to_vec(),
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
        motion: Default::default(),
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

fn median(mut v: Vec<Duration>) -> Duration {
    v.sort();
    v[v.len() / 2]
}

#[test]
fn the_guide_renders_in_the_overlay() {
    // `$LCO_OVERLAY_STYLE`: another style file (a copy of the theme with a layer switched off, to time the layer)
    let style = std::env::var_os("LCO_OVERLAY_STYLE")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../nxe/nxe/overlay/overlay.slint")
        });
    let out = PathBuf::from(
        std::env::var_os("LCO_OVERLAY_PNG_DIR")
            .unwrap_or_else(|| std::env::temp_dir().join("lco-overlay-png").into()),
    );
    let art = art();
    let names = [
        "Halo Infinite",
        "Anno 1800",
        "Batman Arkham Knight",
        "Black Mesa",
        "Hades II",
        "Resident Evil Requiem",
        "Rabbit Burn",
        "Celeste",
    ];
    let mut p =
        Preview::new(&style, 1920, 1080, data(&names, &art)).expect("the theme's guide compiles");
    // `$LCO_OVERLAY_ONLY=WxH`: one size only, any size (for a profiler that samples a longer run, or to look at a size the test does not have)
    let only = std::env::var("LCO_OVERLAY_ONLY").ok().and_then(|o| {
        let (w, h) = o.split_once('x')?;
        Some((w.parse::<u32>().ok()?, h.parse::<u32>().ok()?))
    });
    for (w, h) in only.map_or(vec![(1920u32, 1080u32), (2560, 1440)], |s| vec![s]) {
        let tag = format!("{w}x{h}");
        p.resize(w, h);
        // open: seeded, entered, first full frame
        let t = std::time::Instant::now();
        let first = p.render().expect("a first frame");
        let open = t.elapsed();
        assert!(first.pixels > 0);
        // the open plays out (it grows), then nothing changes: no frame
        p.settle();
        assert!(p.render().is_none(), "idle draws nothing");
        // the whole surface carries the dim (as in the console), so nothing stays fully clear
        let transparent = p.transparent();
        assert!(
            transparent < 0.05,
            "the dim covers the surface ({transparent})"
        );
        let rss = std::fs::read_to_string("/proc/self/status")
            .ok()
            .and_then(|t| {
                t.lines()
                    .find(|l| l.starts_with("VmRSS"))
                    .map(str::to_string)
            })
            .unwrap_or_default();
        println!("{tag}: {rss}");
        println!(
            "{tag}: open {open:?} (render {:?}, {} px of {}), transparent {:.0}%",
            first.time,
            first.pixels,
            w * h,
            transparent * 100.0
        );

        p.open_on(2, 0);
        p.settle();
        p.save_png(&out.join(format!("{tag}-user-return.png")))
            .unwrap();
        p.open_on(2, 1);
        p.settle();
        p.save_png(&out.join(format!("{tag}-user-quit.png")))
            .unwrap();
        p.quit_confirm();
        p.settle();
        p.save_png(&out.join(format!("{tag}-quit-confirm.png")))
            .unwrap();
        p.ui_ask_off();
        p.open_on(3, 0);
        p.settle();
        p.save_png(&out.join(format!("{tag}-tab3.png"))).unwrap();
        p.open_on(1, 0);
        p.settle();
        p.save_png(&out.join(format!("{tag}-games.png"))).unwrap();

        // a tab turn: a shoulder key, then the frame
        let mut times = Vec::new();
        let mut px = Vec::new();
        let mut first = Vec::new();
        p.open_on(2, 0);
        p.settle();
        // `$LCO_OVERLAY_TURNS`: more turns than the 24 (for a profiler that samples a longer run)
        let turns: usize = std::env::var("LCO_OVERLAY_TURNS")
            .ok()
            .and_then(|n| n.parse().ok())
            .unwrap_or(24);
        for i in 0..turns {
            p.key(if i % 2 == 0 { "right" } else { "left" });
            let t = std::time::Instant::now();
            if let Some(d) = p.render() {
                times.push(t.elapsed());
                px.push(d.pixels);
                if i < 2 {
                    first.push(d.rects);
                }
            }
            let frames = p.settle();
            if i < 2 {
                first.push(vec![(frames as i32, 0, 0, 0)]);
            }
        }
        if std::env::var_os("LCO_OVERLAY_RECTS").is_some() {
            // (x, y, w, h) of what the first two turns drew, and (frames, 0, 0, 0) for the frames after each
            println!("{tag}: first turns {first:?}");
        }
        assert!(!times.is_empty(), "a tab turn draws");
        println!(
            "{tag}: tab turn median {:?} max {:?} ({} turns, {} px damaged on average)",
            median(times.clone()),
            times.iter().max().unwrap(),
            times.len(),
            px.iter().sum::<u64>() / px.len() as u64
        );
        let mut moves = Vec::new();
        p.open_on(1, 0);
        p.settle();
        for _ in 0..24 {
            p.key("down");
            let t = std::time::Instant::now();
            if p.render().is_some() {
                moves.push(t.elapsed());
            }
            p.settle();
        }
        if !moves.is_empty() {
            println!("{tag}: row move median {:?}", median(moves));
        }

        p.open_on(2, 0);
        p.settle();
        p.page(OwnPage::Controllers);
        p.settle();
        p.save_png(&out.join(format!("{tag}-controllers.png")))
            .unwrap();
        p.page(OwnPage::Profiles);
        p.settle();
        p.save_png(&out.join(format!("{tag}-profiles.png")))
            .unwrap();

        // the batteries: beside the pad's sign, and in the rows
        use lco_desktop::pad_battery::{Battery, PadSeen};
        let seen = |key: &str, battery: Battery| PadSeen {
            key: key.into(),
            node: String::new(),
            name: String::new(),
            battery: Some(battery),
            model: lco_desktop::inputplumber::pad_model(key, "").to_owned(),
            last: false,
        };
        let charging = Battery {
            charging: true,
            ..Battery::at(40)
        };
        let keys = p.pad_keys();
        for (name, b) in [("battery", Battery::at(95)), ("charging", charging)] {
            let mut l: Vec<PadSeen> = keys.iter().map(|k| seen(k, charging)).collect();
            l[0].battery = Some(b);
            p.batteries(&l);
            p.open_on(2, 0);
            p.page(OwnPage::Controllers);
            p.settle();
            p.save_png(&out.join(format!("{tag}-{name}.png"))).unwrap();
        }
        // a full house: every picture there is, names too long for the row, no charge known; then more controllers
        // than have room on two lines each
        let house = [
            ("054c:0ce6@1", "DualSense", true),
            ("045e:0b12@2", "Microsoft Xbox Series S|X Controller", true),
            ("054c:09cc@3", "Wireless Controller", true),
            ("3537:1053@4", "GameSir-Cyclone 2 Wireless Controller", true),
            ("045e:028e@5", "Xbox 360", false),
            ("045e:028e@6", "Xbox 360", false),
            ("045e:028e@7", "Xbox 360", false),
        ];
        let l: Vec<PadSeen> = vec![
            seen(house[0].0, Battery::at(9)),
            seen(house[1].0, Battery::at(100)),
            seen(house[3].0, charging),
        ];
        p.batteries(&l);
        for n in [4, 6, 7] {
            p.open_on(2, 0);
            p.page_of(OwnPage::Controllers, &house[..n]);
            p.settle();
            p.save_png(&out.join(format!("{tag}-pads-{n}.png")))
                .unwrap();
        }
        // most of them ignored: the slots nobody has make room for the two lines
        for (name, on) in [
            ("ignored-3", [true, false, false, false, false]),
            ("ignored-2", [true, true, true, false, false]),
        ] {
            let mut some = house;
            for (pad, on) in some.iter_mut().zip(on) {
                pad.2 = on;
            }
            let n = if name == "ignored-3" { 4 } else { 5 };
            p.open_on(2, 0);
            p.page_of(OwnPage::Controllers, &some[..n]);
            p.settle();
            p.save_png(&out.join(format!("{tag}-pads-{name}.png")))
                .unwrap();
        }
        p.batteries(&[]);
    }

    // Arabic and CJK titles
    let odd = [
        "لعبة المغامرة",
        "ゲーム日本語タイトル",
        "한국어 게임 제목",
        "中文游戏名称",
        "Mixed العربية and English",
        "Ünïcödé Ça",
        "Halo Infinite",
        "Celeste",
    ];
    let mut q = data(&odd, &art);
    q.pads = 1;
    p.set_data(q);
    p.resize(1920, 1080);
    p.open_on(1, 0);
    p.settle();
    p.save_png(&out.join("1920x1080-fonts-games.png")).unwrap();
}
