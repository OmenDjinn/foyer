use super::*;
use lco_core::guide::{GuideContext, SnapRow};

#[test]
fn calm_scale_follows_the_setting() {
    let on = guide::GuideMotion {
        scale: 1.5,
        reduced: false,
    };
    assert_eq!(motion_for(on, false).scale, 1.5);
    // reduced motion, or the escape hatch, means scale 0
    let reduced = guide::GuideMotion {
        scale: 1.5,
        reduced: true,
    };
    assert_eq!(motion_for(reduced, false).scale, 0.0);
    assert!(motion_for(reduced, false).reduced);
    let m = motion_for(on, true);
    assert_eq!(m.scale, 0.0);
    assert!(m.reduced);
}

fn running() -> RunningFacts {
    RunningFacts {
        uuid: Default::default(),
        id: "7".into(),
        name: "Halo".into(),
        can_stop: true,
    }
}

fn snap() -> GuideSnapshot {
    GuideSnapshot {
        version: guide::FORMAT_VERSION,
        profile_name: "Sam".into(),
        user_rows: vec![SnapRow {
            id: "nav.library".into(),
            label: "Game library".into(),
            enabled: true,
            hint: String::new(),
        }],
        settings_rows: vec![SnapRow {
            id: "nav.settings".into(),
            label: "Settings".into(),
            enabled: true,
            hint: String::new(),
        }],
        favourites: vec![],
        recent: vec![],
        running: Some(running()),
        context: GuideContext::InGame,
        portrait: None,
        running_thumbnail: None,
        running_wide: None,
        power_rows: None,
        motion: Default::default(),
        page: String::new(),
        share: None,
    }
}

#[test]
fn rows_without_a_snapshot_still_have_the_games_own() {
    let r = build_rows(Some(&running()), 1, None, Default::default(), false);
    let ids: Vec<_> = r.main.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids, ["nav.resume", "nav.quit-game", "nav.controllers"]);
    assert_eq!(r.power.len(), 2);
}

#[test]
fn rows_of_the_console_follow() {
    let r = build_rows(
        Some(&running()),
        1,
        Some(&snap()),
        Default::default(),
        false,
    );
    let ids: Vec<_> = r.main.iter().map(|r| r.id.as_str()).collect();
    // the console's rows, then the Controllers row last
    assert_eq!(
        ids,
        [
            "nav.resume",
            "nav.quit-game",
            "nav.library",
            "nav.settings",
            "nav.controllers"
        ]
    );
    assert!(r.main.iter().all(|r| r.enabled));
    assert_eq!(r.main[2].icon, "library");
    assert_eq!(r.main[4].icon, "pad");
}

#[test]
fn a_steam_game_has_its_quit_row_on() {
    let r = build_rows(Some(&running()), 1, None, Default::default(), false);
    assert!(r.main[1].enabled);
    assert!(r.main[1].hint.is_empty());
}

#[test]
fn unreachable_inputplumber_greys_the_controllers_row() {
    use lco_core::guide::ControllerFact as C;
    let r = build_rows(Some(&running()), 1, None, C::Unreachable, false);
    let row = r.main.iter().find(|m| m.id == "nav.controllers").unwrap();
    assert!(!row.enabled);
    assert_eq!(row.hint, "IP is off");
    // the old three rows are not offered any more
    for id in [
        "nav.controller-order",
        "nav.controller-settings",
        "nav.layout",
    ] {
        assert!(r.main.iter().all(|m| m.id != id), "{id}");
    }
}

#[test]
fn the_controllers_row_stays_on_when_inputplumber_is_not_managing() {
    use lco_core::guide::ControllerFact as C;
    let row = |c| {
        let r = build_rows(Some(&running()), 1, None, c, false);
        r.main
            .into_iter()
            .find(|m| m.id == "nav.controllers")
            .unwrap()
    };
    let ctl = row(C::NotManaging);
    assert!(ctl.enabled && ctl.hint.is_empty());
    assert!(row(C::Managing).enabled);
    assert!(row(C::Unknown).enabled);
}

#[test]
fn rows_rebuilt_on_a_state_change_keep_their_ids_in_order() {
    use lco_core::guide::ControllerFact as C;
    let mut d = Data::new(
        Some(running()),
        1,
        Some(&snap()),
        &Pictures::default(),
        false,
    );
    let ids = |d: &Data| d.rows.main.iter().map(|r| r.id.clone()).collect::<Vec<_>>();
    let before = ids(&d);
    assert!(d.rows.main.iter().all(|r| r.enabled));
    d.set_controllers(Some(&snap()), C::Unreachable);
    assert_eq!(ids(&d), before);
    let off: Vec<_> = d.rows.main.iter().filter(|r| !r.enabled).collect();
    assert_eq!(off.len(), 1, "the Controllers row");
    d.set_controllers(Some(&snap()), C::Managing);
    assert!(d.rows.main.iter().all(|r| r.enabled));
}

#[test]
fn nav_go_game_with_a_key_is_an_open_game_event() {
    assert_eq!(go_event("game", "7"), Ev::OpenGame("7".into()));
    assert_eq!(go_event("game", ""), Ev::Go("game".into()));
    assert_eq!(go_event("home", "7"), Ev::Go("home".into()));
}

fn scanned(name: &str, game_id: Option<i64>) -> lco_core::tracker::RunningGame {
    lco_core::tracker::RunningGame {
        uuid: "steam-app-620".into(),
        game_id,
        name: name.into(),
        wrapper_pid: 1,
        pids: vec![1],
        starts: Default::default(),
        can_stop: true,
        steam_appid: Some(620),
        steam: None,
        window_pids: vec![],
    }
}

#[test]
fn the_console_names_the_game_the_scan_only_guessed() {
    let sn = snap();
    // a Steam game the scan could only name by a placeholder: the console's name and library id
    let g = scanned("Steam game", None);
    let r = running_facts(Some(&g), None, Some(&sn)).unwrap();
    assert_eq!((r.id.as_str(), r.name.as_str()), ("7", "Halo"));
    // the game this overlay was started for, even with a name of its own
    let g = scanned("Some name", Some(7));
    let r = running_facts(Some(&g), Some("7"), Some(&sn)).unwrap();
    assert_eq!(r.name, "Halo");
    // another game that runs, not the one the console shows: the scan's own
    let g = scanned("Other", Some(9));
    let r = running_facts(Some(&g), Some("9"), Some(&sn)).unwrap();
    assert_eq!((r.id.as_str(), r.name.as_str()), ("9", "Other"));
    // the real overlay: the key is the console's stable id, the scan has a real name and no
    // library id; the uuid both sides read from the game's environment tells it is the same game
    let mut sn2 = snap();
    sn2.running.as_mut().unwrap().uuid = "steam-app-620".into();
    let g = scanned("Half-Life 2", None);
    let r = running_facts(Some(&g), Some("steam:620"), Some(&sn2)).unwrap();
    assert_eq!((r.id.as_str(), r.name.as_str()), ("7", "Halo"));
    // a different uuid is another game, not the console's
    let mut g = scanned("Half-Life 2", None);
    g.uuid = "other".into();
    let r = running_facts(Some(&g), Some("steam:620"), Some(&sn2)).unwrap();
    assert_eq!(r.name, "Half-Life 2");
    // no snapshot: the scan's, placeholder or not (never an appid)
    let g = scanned("Steam game", None);
    let r = running_facts(Some(&g), None, None).unwrap();
    assert_eq!(r.name, "Steam game");
    // no scan: the snapshot's
    assert_eq!(running_facts(None, None, Some(&sn)).unwrap().name, "Halo");
    assert!(running_facts(None, None, None).is_none());
}

#[test]
fn a_steam_game_on_no_shelf_gets_the_console_picture_or_steams_own() {
    let dir = std::env::temp_dir().join(format!("lco-run-steam-art-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let steam = dir.join("Steam");
    let cache = steam.join("appcache/librarycache/620");
    std::fs::create_dir_all(&cache).unwrap();
    let roots = vec![steam];
    let mut r = running();
    r.id = "steam-app-620".into();
    r.uuid = "steam-app-620".into();
    let mut sn = snap();
    sn.running = None;
    assert!(running_art_in(&r, &sn, &roots).is_none());
    // Steam's own cover is the fallback with no snapshot picture
    image::RgbImage::new(46, 21)
        .save(cache.join("header.jpg"))
        .unwrap();
    assert!(running_art_in(&r, &sn, &roots).is_some());
    // the console's picture named by the uuid is used (no Steam folder needed)
    let made = dir.join("steam-app-620.png");
    image::RgbaImage::new(4, 6).save(&made).unwrap();
    sn.running_thumbnail = Some(made);
    assert!(running_art_in(&r, &sn, &[]).is_some());
    // a picture of another game is not this one's
    let other = dir.join("steam-app-7.png");
    image::RgbaImage::new(4, 6).save(&other).unwrap();
    sn.running_thumbnail = Some(other);
    assert!(running_art_in(&r, &sn, &[]).is_none());
    // a game that is not Steam's has no cover to fall back on
    let mut lib = running();
    lib.uuid = "abc".into();
    assert!(running_art_in(&lib, &sn, &roots).is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_picture_comes_as_large_as_the_theme_draws_it() {
    let dir = tempfile::tempdir().unwrap();
    let png = dir.path().join("7.png");
    image::RgbaImage::new(20, 30).save(&png).unwrap();
    let size = |i: Option<Image>| i.map(|i| (i.size().width, i.size().height));
    let mut pics = Pictures::default();
    // a theme that says nothing gets what there is
    assert_eq!(size(pics.load(&png, None, true)), Some((20, 30)));
    // nothing kept: it is made at once
    assert_eq!(size(pics.load(&png, Some((8, 8)), false)), Some((8, 8)));
    // kept: as it is until it was made, for who does not wait for it
    pics.store = Some(Store::new(dir.path().join("made")));
    assert_eq!(size(pics.load(&png, Some((8, 8)), false)), Some((20, 30)));
    assert_eq!(size(pics.load(&png, Some((8, 8)), true)), Some((8, 8)));
    assert_eq!(size(pics.load(&png, Some((8, 8)), false)), Some((8, 8)));
    // the sizes go with the window: 1080 lines are the design here
    let theme = |toml: &str| {
        std::fs::write(dir.path().join("theme.toml"), toml).unwrap();
        let style = dir.path().join("overlay.slint");
        std::fs::write(&style, "").unwrap();
        let lib = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes/lco");
        ThemeCfg::find(&style, Some(&lib)).unwrap()
    };
    let t = theme(
        "api = \"1.49\"\n[overlay]\nfile = \"overlay.slint\"\n[overlay.pictures]\ntile = [64, 64]\n",
    );
    let of = |w, h| Pictures::of(Some(&t), (w, h), None).sizes;
    assert_eq!(of(1920, 1080).tile, Some((64, 64)));
    assert_eq!(of(2560, 1440).tile, Some((85, 85)));
    assert_eq!(of(2560, 1440).card, None);
}

/// 1.52: the small picture is a square one, and the cover stays the upright one for a theme that draws that over a game, too.
#[test]
fn a_game_has_a_small_square_and_its_own_cover() {
    let dir = tempfile::tempdir().unwrap();
    let file = |name: &str, w, h| {
        let p = dir.path().join(name);
        image::RgbaImage::new(w, h).save(&p).unwrap();
        p
    };
    let (small, cover) = (file("7.png", 20, 20), file("7-own.png", 20, 30));
    let of = |cover: Option<&PathBuf>, large: Option<Size>| {
        let g = SnapGame {
            id: "7".into(),
            uuid: "7".into(),
            name: "Seven".into(),
            thumbnail: Some(small.clone()),
            cover: cover.cloned(),
        };
        let pics = Pictures {
            sizes: Sizes {
                tile: Some((10, 10)),
                cover: large,
                ..Sizes::default()
            },
            store: None,
        };
        let l = games_cached(&[g], &pics, &mut Default::default());
        let Value::Struct(v) = game_value(&l[0]) else {
            panic!("no game")
        };
        ["tile", "cover"].map(|k| match v.get_field(k) {
            Some(Value::Image(i)) => (i.size().width, i.size().height),
            _ => panic!("no {k}"),
        })
    };
    // the upright one, as large as the theme draws it, or as it is
    assert_eq!(of(Some(&cover), Some((8, 12))), [(10, 10), (8, 12)]);
    assert_eq!(of(Some(&cover), None), [(10, 10), (20, 30)]);
    // a theme that asked for a square, and one with nothing but the small one
    assert_eq!(of(None, Some((12, 12))), [(10, 10), (12, 12)]);
    assert_eq!(of(None, None), [(10, 10), (10, 10)]);
}

#[test]
fn the_running_picture_is_the_one_in_the_snapshot() {
    let dir = std::env::temp_dir().join(format!("lco-run-art-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let png = dir.join("7.png");
    image::RgbaImage::new(4, 6).save(&png).unwrap();
    let mut sn = snap();
    assert!(running_art(&running(), &sn).is_none());
    sn.running_thumbnail = Some(png);
    assert!(running_art(&running(), &sn).is_some());
    // the game the overlay scanned (uuid, another id) gets it too
    let mut scanned_game = running();
    scanned_game.id = "steam-app-620".into();
    scanned_game.uuid = "steam-app-620".into();
    sn.running.as_mut().unwrap().uuid = "steam-app-620".into();
    assert!(running_art(&scanned_game, &sn).is_some());
    // a picture for another game is not this game's
    let mut other = running();
    other.id = "8".into();
    assert!(running_art(&other, &sn).is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

/// 1.49: an app has its program's icon, which may be a vector picture; its empty corners stay empty.
#[test]
fn an_app_that_runs_has_its_programs_icon() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = running();
    (app.id, app.uuid) = ("app:youtube".into(), "app:youtube".into());
    let mut sn = snap();
    sn.running = Some(app.clone());
    let svg = dir.path().join("youtube.svg");
    std::fs::write(
        &svg,
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="48" height="48"><circle cx="24" cy="24" r="20" fill="#f00"/></svg>"##,
    )
    .unwrap();
    sn.running_thumbnail = Some(svg.clone());
    assert_eq!(running_art(&app, &sn), Some(svg));
    let png = dir.path().join("youtube.png");
    image::RgbaImage::new(96, 96).save(&png).unwrap();
    let sizes = Pictures {
        sizes: lco_core::guide_pictures::Sizes {
            tile: Some((64, 64)),
            ..Default::default()
        },
        store: None,
    };
    let of = |f: &std::path::Path| {
        let sn = GuideSnapshot {
            running_thumbnail: Some(f.to_path_buf()),
            running_wide: None,
            ..sn.clone()
        };
        let tile = Data::new(Some(app.clone()), 0, Some(&sn), &sizes, true).running_tile;
        tile.map(|t| t.size().width)
    };
    // (a game's would be 64 wide by now, and without its empty corners)
    assert_eq!(
        (of(&sn.running_thumbnail.clone().unwrap()), of(&png)),
        (Some(48), Some(96))
    );
    // one that is gone is none
    assert_eq!(of(&dir.path().join("gone.svg")), None);
}

fn fpad(n: &str, key: &str, node: &str) -> lco_desktop::inputplumber::Pad {
    lco_desktop::inputplumber::Pad {
        path: format!("/p/{n}"),
        name: format!("Pad {n}"),
        key: key.into(),
        on: true,
        dev_nodes: vec![node.into()],
        ..Default::default()
    }
}

#[test]
fn the_prompt_family_follows_the_pad_that_was_pressed_last() {
    use lco_desktop::inputplumber::{PadPrefs, Saved};
    use lco_desktop::layout::{Layouts, PadOpts};
    let pads = [
        fpad("1", "045e:028e@a", "/dev/input/event20"),
        fpad("2", "054c:0ce6@b", "/dev/input/event21"),
    ];
    let mut lay = Layouts::default();
    let mut saved = Saved::default();
    // no choices: the pressed pad's own look, the fallback when none matches
    let f = |lay: &Layouts, saved: &Saved, last: Option<&str>| {
        family_for(&pads, lay, saved, last, "xbox")
    };
    assert_eq!(f(&lay, &saved, Some("/dev/input/event21")), "playstation");
    assert_eq!(f(&lay, &saved, Some("/dev/input/event20")), "xbox");
    assert_eq!(f(&lay, &saved, Some("/dev/input/event99")), "xbox");
    assert_eq!(f(&lay, &saved, None), "xbox");
    // the Sony pad swaps its buttons, the Xbox one wants universal glyphs
    lay.global.set_opts(
        "054c:0ce6@b",
        PadOpts {
            nintendo: true,
            deadzone: None,
            ..PadOpts::default()
        },
    );
    saved.pads.insert(
        "045e:028e@a".into(),
        PadPrefs {
            universal_glyphs: true,
            ..Default::default()
        },
    );
    // two pads, two looks: whichever was pressed last
    assert_eq!(
        f(&lay, &saved, Some("/dev/input/event21")),
        "playstation-swapped"
    );
    assert_eq!(f(&lay, &saved, Some("/dev/input/event20")), "universal");
    // nothing pressed yet: the first pad with a choice of its own
    assert_eq!(f(&lay, &saved, None), "universal");
    // an unknown node falls to the same
    assert_eq!(f(&lay, &saved, Some("/dev/input/event99")), "universal");
    // a Nintendo layout on an Xbox pad
    let mut lay2 = Layouts::default();
    lay2.global.set_opts(
        "045e:028e@a",
        PadOpts {
            nintendo: true,
            deadzone: None,
            ..PadOpts::default()
        },
    );
    assert_eq!(f(&lay2, &Saved::default(), None), "nintendo");
    // no pads known (InputPlumber off): the evdev reader's guess
    assert_eq!(
        family_for(&[], &lay, &saved, Some("/dev/input/event21"), "playstation"),
        "playstation"
    );
}

#[test]
fn colours_parse() {
    assert!(color("#9ed224").is_some());
    assert!(color("#9ed22438").is_some());
    assert!(color("9ed224").is_none());
    assert!(color("#9ed2").is_none());
}

/// The web browser's bar is drawn only by a guide written for 1.18 or later: the version comes from the theme's `api`.
#[test]
fn the_theme_names_the_api_it_is_written_for() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("t");
    std::fs::create_dir_all(dir.join("lib/lco")).unwrap();
    std::fs::create_dir_all(dir.join("overlay")).unwrap();
    std::fs::write(dir.join("lib/lco/api.slint"), "").unwrap();
    let style = dir.join("overlay/overlay.slint");
    for (api, at_least) in [
        ("api = \"1.18\"\n", true),
        ("api = \"1.19\"\n", true),
        ("api = \"2.0\"\n", true),
        ("api = \"1.17\"\n", false),
        ("api = \"1.9\"\n", false),
        ("", false),
    ] {
        std::fs::write(dir.join("theme.toml"), api).unwrap();
        let cfg = ThemeCfg::find(&style, None).unwrap();
        assert_eq!(cfg.api_at_least("1.18"), at_least, "{api:?}");
    }
}

/// The library is the one the console names; without that the one beside the theme, wherever the theme lies.
#[test]
fn a_theme_finds_the_library_it_is_written_with() {
    let tmp = tempfile::tempdir().unwrap();
    let d = |p: &str| {
        let d = tmp.path().join(p);
        std::fs::create_dir_all(&d).unwrap();
        d
    };
    let theme = |p: &str| {
        let t = d(p);
        std::fs::write(t.join("theme.toml"), "api = \"1.48\"\n").unwrap();
        d(&format!("{p}/overlay"));
        t.join("overlay/overlay.slint")
    };
    let lib = |p: &str| {
        std::fs::write(d(p).join("api.slint"), "").unwrap();
        d(p).canonicalize().unwrap()
    };
    let (nxe, look) = (theme("nxe/nxe"), theme("themes/look"));
    assert!(ThemeCfg::find(&look, None).is_err(), "no library anywhere");
    let of_nxe = lib("nxe/lib/lco");
    assert_eq!(ThemeCfg::find(&nxe, None).unwrap().lib, of_nxe);
    // a theme of the user has none beside it: the console's word is what counts
    assert_eq!(ThemeCfg::find(&look, Some(&of_nxe)).unwrap().lib, of_nxe);
    let beside = lib("themes/lco");
    assert_eq!(ThemeCfg::find(&look, None).unwrap().lib, beside);
    assert_eq!(ThemeCfg::find(&look, Some(&of_nxe)).unwrap().lib, of_nxe);
    // a word that names nothing is no reason to have no guide
    let gone = tmp.path().join("gone");
    assert_eq!(ThemeCfg::find(&look, Some(&gone)).unwrap().lib, beside);
}
