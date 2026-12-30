//! Lumen's guide (`themes/lumen/guide`) in the overlay: cards over a bar of controls, a view that is nothing like NXE's.
//! What the host promises a view (Theme API 1.49: the cards, pictures as large as they are drawn, `own-back`, no shade
//! of its own) and what the view owes the host (every row can be reached) is checked here on that view.
//!
//! Slint's platform is one per thread: each test has one `Preview`. `LCO_OVERLAY_PNG_DIR` keeps the pictures.

use lco_core::guide::GuideMotion;
use lco_core::guide_cards::{self, Card, CardRow, SongFact, SongTime};
use lco_core::guide_pictures::{Shape, draw};
use lco_core::hot::{GameSound, Hud, Level, State, Why};
use lco_core::notices::{Book, Told};
use lco_overlay::preview::{OwnPage, Preview, PreviewData};
use slint::Model;
use slint_interpreter::Value;
use std::collections::BTreeSet;
use std::path::Path;

mod common;
use common::{at, card, data, own_back, picture, press, repo, stands};

fn guide(w: u32, h: u32, d: PreviewData) -> Preview {
    common::guide_of("lumen", w, h, d)
}

/// The game that runs (opens into rows), a piece of news (opens into words), a game (does its action).
fn three(art: Option<&Path>, wide: Option<&Path>) -> Vec<Card> {
    let row = |id: &str, label: &str| CardRow {
        id: id.into(),
        label: label.into(),
        icon: String::new(),
    };
    vec![
        Card {
            rows: vec![
                row("nav.resume", "Return to game"),
                row("nav.game", "Game page"),
                row("nav.quit-game", "Quit game"),
            ],
            wide: wide.map(Path::to_path_buf),
            ..card("playing", guide_cards::PLAYING, "Halo Infinite", art)
        },
        Card {
            text: "One line. ".repeat(60),
            ..card("news:1:a", guide_cards::NEWS, "Season 5", art)
        },
        Card {
            action: guide_cards::OPEN_GAME.into(),
            key: "4".into(),
            ..card("game:4", guide_cards::GAME, "Tunic", art)
        },
    ]
}

fn seen(p: &mut Preview, name: &str, dir: &Path) -> image::RgbaImage {
    common::seen(p, &format!("lumen-{name}"), dir)
}

/// Whether two frames show the same (a thin line that ends between two pixels may be drawn on either).
fn alike(a: &image::RgbaImage, b: &image::RgbaImage) -> bool {
    let far =
        |(a, b): &(&image::Rgba<u8>, &image::Rgba<u8>)| (0..4).any(|c| a[c].abs_diff(b[c]) > 40);
    a.dimensions() == b.dimensions() && a.pixels().zip(b.pixels()).filter(far).count() < 50
}

/// The window's software renderer has no filter: a picture is only right when it is as large as it is drawn. So the host makes each
/// one so large (`[overlay.pictures]`), and what stands on the screen is that picture, pixel for pixel, in every size.
#[test]
fn a_picture_stands_as_it_was_made() {
    let tmp = tempfile::tempdir().unwrap();
    let cover = picture(tmp.path(), "cover.png", 620, 930);
    let hero = picture(tmp.path(), "hero.png", 1280, 640);
    let mut p = guide(
        1920,
        1080,
        data("Halo Infinite", Some(&cover), false, GuideMotion::default()),
    );
    for (w, h) in [(1920u32, 1080u32), (2560, 1440), (1280, 800), (1366, 768)] {
        p.resize(w, h);
        p.reopen();
        p.cards(three(Some(&cover), Some(&hero)));
        let u = (w as f32 / 1920.0).min(h as f32 / 1080.0);
        let (ox, oy) = ((w as f32 - 1920.0 * u) / 2.0, (h as f32 - 1080.0 * u) / 2.0);
        let px = |n: f32| (n * u).round() as u32;
        let tall = draw(&cover, Shape::Fill(px(432.0), px(520.0))).unwrap();
        let wide = draw(&hero, Shape::Fill(px(520.0), px(292.0))).unwrap();

        let f = seen(&mut p, &format!("cards-{w}x{h}"), tmp.path());
        // the card in front: 432 x 520, its sign in the left corner, its words over the lower three quarters
        assert!(
            stands(
                &f,
                &tall,
                ox + 84.0 * u,
                oy + 370.0 * u,
                (px(80.0), px(6.0), px(330.0), px(100.0))
            ),
            "the card in front at {w}x{h}"
        );
        // the next one: a window of 360 x 400 in the middle of the same picture
        assert!(
            stands(
                &f,
                &tall,
                ox + (84.0 + 432.0 + 16.0 - 36.0) * u,
                oy + 490.0 * u,
                (px(120.0), px(6.0), px(260.0), px(76.0))
            ),
            "the card beside it at {w}x{h}"
        );
        // opened: the wide picture over its whole width
        press(&mut p, "activate");
        let f = seen(&mut p, &format!("opened-{w}x{h}"), tmp.path());
        assert!(
            stands(
                &f,
                &wide,
                ox + 84.0 * u,
                oy + 168.0 * u,
                (px(20.0), px(16.0), px(480.0), px(120.0))
            ),
            "the wide picture at {w}x{h}"
        );
        press(&mut p, "back");
        // the question: the game's picture, 148 x 148, with all of its upright cover on it (`[covers] shape`)
        p.quit_confirm();
        let f = seen(&mut p, &format!("question-{w}x{h}"), tmp.path());
        let g = p.ask_geometry();
        let small = draw(&cover, Shape::Whole(px(148.0), px(148.0))).unwrap();
        assert!(
            stands(
                &f,
                &small,
                ox + (960.0 - 450.0 + 56.0) * u,
                g.picture_top,
                (px(14.0), px(14.0), px(120.0), px(120.0))
            ),
            "the question's picture at {w}x{h}: {g:?}"
        );
        p.ui_ask_off();
    }
}

/// `[overlay] dim = false`: over the game that runs there is only what the guide draws. The game stays to be seen above the cards, also
/// when one of them is open.
#[test]
fn the_game_stays_to_be_seen() {
    let mut p = guide(
        1920,
        1080,
        data("Halo Infinite", None, false, GuideMotion::default()),
    );
    assert_eq!(
        p.wants(),
        (true, false),
        "cards, and no shade of the host's"
    );
    p.cards(three(None, None));
    p.settle();
    let free = [(1400, 300), (960, 260), (1800, 420)];
    for (x, y) in free {
        assert_eq!(p.alpha_at(x, y), 0, "the game at {x},{y} with the cards");
    }
    assert_eq!(p.alpha_at(960, 1070), 255, "the bar has a ground");
    press(&mut p, "activate");
    assert_eq!(p.alpha_at(300, 300), 255, "the open card");
    for (x, y) in free {
        assert_eq!(p.alpha_at(x, y), 0, "the game at {x},{y} with a card open");
    }
    press(&mut p, "back");
    for (x, y) in free {
        assert_eq!(p.alpha_at(x, y), 0, "the game at {x},{y} again");
    }
}

/// B belongs to the view while something stands open, and to the host (it closes the guide) when nothing does.
#[test]
fn b_goes_back_one_level_before_it_leaves() {
    let mut p = guide(
        1280,
        720,
        data("Halo Infinite", None, true, GuideMotion::default()),
    );
    p.cards(three(None, None));
    p.settle();
    assert_eq!((at(&p).as_str(), own_back(&p)), ("playing", false));
    // a card with rows
    press(&mut p, "activate");
    assert_eq!((at(&p).as_str(), own_back(&p)), ("nav.resume", true));
    press(&mut p, "down back");
    assert_eq!((at(&p).as_str(), own_back(&p)), ("playing", false));
    // a card with words only
    press(&mut p, "right activate");
    assert_eq!((at(&p).as_str(), own_back(&p)), ("news:1:a", true));
    press(&mut p, "down down back");
    assert_eq!((at(&p).as_str(), own_back(&p)), ("news:1:a", false));
    // a card that does something at once: nothing opens
    p.take_events();
    press(&mut p, "right activate");
    assert_eq!(p.take_events(), [r#"OpenGame("4")"#]);
    assert!(!own_back(&p));
    // the bar and a panel over it
    press(&mut p, "down");
    assert!(!own_back(&p));
    p.open_on(1, 0);
    p.settle();
    assert_eq!((at(&p).as_str(), own_back(&p)), ("uuid-1", true));
    press(&mut p, "down back");
    assert!(!own_back(&p), "the bar again");
    // from there up to the cards (`open-on` began at the beginning)
    press(&mut p, "up");
    assert_eq!((at(&p).as_str(), own_back(&p)), ("playing", false));
}

/// Every row the host has can be reached with the pad: on the bar, or in the panel of one of its controls.
#[test]
fn every_row_of_the_host_can_be_reached() {
    let mut p = guide(
        1920,
        1080,
        data("Halo Infinite", None, true, GuideMotion::default()),
    );
    let state = State {
        volume: Some(Level {
            pct: 65,
            muted: false,
        }),
        brightness: Some(80),
        game: GameSound::Level(100),
        mangohud: Hud::Shown(true),
        presentmon: Hud::Shown(false),
    };
    p.levels(state, false);
    p.settle();
    // no cards: the guide begins on the bar, on the game that runs
    assert_eq!(at(&p), "nav.resume");
    let mut got = BTreeSet::new();
    for _ in 0..30 {
        p.key("left");
    }
    let mut last = String::new();
    for _ in 0..30 {
        p.settle();
        let id = at(&p);
        let place = format!("{:?}", p.cursor());
        got.insert(id.clone());
        p.take_events();
        // what opens a panel by itself; "Volume and brightness" is opened by the host
        if id.is_empty() {
            press(&mut p, "activate");
            assert!(own_back(&p), "a panel stands open after {last}");
            // some have rows, the games and the captures stand side by side
            for way in ["down", "right"] {
                for _ in 0..12 {
                    got.insert(at(&p));
                    press(&mut p, way);
                }
            }
            press(&mut p, "back");
        } else if id == "hot.levels" {
            press(&mut p, "activate");
            assert_eq!(p.take_events().len(), 1, "the host is asked for the menu");
            p.levels(state, true);
            p.settle();
            assert!(own_back(&p));
            for _ in 0..4 {
                got.insert(at(&p));
                press(&mut p, "down");
            }
            p.levels(state, false);
            p.settle();
        }
        assert_eq!(
            format!("{:?}", p.cursor()),
            place,
            "back on the control it was opened from"
        );
        last = id;
        p.key("right");
    }
    let want = [
        "nav.home",
        "nav.resume",
        "nav.quit-game",
        "nav.profile",
        "nav.controllers",
        "uuid-1",
        "uuid-4",
        "uuid-5",
        "uuid-2",
        "uuid-3",
        "share.shot",
        "share.save",
        "hot.volume",
        "hot.brightness",
        "hot.game-volume",
        "hot.mangohud",
        "hot.presentmon",
        "nav.settings",
        "power.restart",
        "power.shutdown",
    ];
    let missing: Vec<_> = want.iter().filter(|w| !got.contains(**w)).collect();
    assert!(missing.is_empty(), "not reached: {missing:?} of {got:?}");
}

/// The cards come a moment after the guide opened, and come and go while it is open.
#[test]
fn the_cursor_keeps_its_card() {
    let mut p = guide(
        1280,
        720,
        data("Halo Infinite", None, false, GuideMotion::default()),
    );
    assert_eq!(at(&p), "nav.resume", "no cards: the bar");
    let all = three(None, None);
    p.cards(all.clone());
    p.settle();
    assert_eq!(
        at(&p),
        "playing",
        "the first card, when nobody has pressed a key yet"
    );
    press(&mut p, "right");
    assert_eq!(at(&p), "news:1:a");
    // one comes before it
    let mut more = all.clone();
    more.insert(
        1,
        card("captures", guide_cards::CAPTURES, "Screenshot", None),
    );
    p.cards(more);
    p.settle();
    assert_eq!(at(&p), "news:1:a");
    press(&mut p, "left");
    assert_eq!(at(&p), "captures");
    // it goes: the one that stands there now
    p.cards(all.clone());
    p.settle();
    assert_eq!(at(&p), "news:1:a");
    // an opened card goes: the panel with it
    press(&mut p, "activate");
    assert!(own_back(&p));
    p.cards(vec![all[0].clone(), all[2].clone()]);
    p.settle();
    assert!(!own_back(&p));
    assert_eq!(at(&p), "game:4");
    // none is left: the bar
    p.cards(vec![]);
    p.settle();
    assert_eq!(at(&p), "nav.resume");
    press(&mut p, "up");
    assert_eq!(at(&p), "nav.resume", "nothing is up there");
}

/// A song that another player has loaded: its card opens into a player, and the bar has a control for it as long as it is there. The
/// host does what is pressed, and the guide stays where it is.
#[test]
fn the_song_has_a_card_and_a_control() {
    let mut p = guide(
        1920,
        1080,
        data("Halo Infinite", None, true, GuideMotion::default()),
    );
    let song = |playing: bool| {
        guide_cards::song(SongFact {
            player: "Spotify".into(),
            title: "Low Tide".into(),
            artist: "The Example Band".into(),
            time: SongTime {
                playing,
                at_ms: 40_000,
                length_ms: 100_000,
                ..SongTime::default()
            },
            ..SongFact::default()
        })
        .unwrap()
    };
    let with = |c: Option<Card>| {
        let mut l = three(None, None);
        if let Some(c) = c {
            l.insert(1, c);
        }
        l
    };
    let asked = |p: &mut Preview| -> Vec<String> {
        let mut l = p.take_events();
        l.retain(|e| e.starts_with("Invoke("));
        l
    };
    // the three buttons, from the one in the middle: before, on or off, after; and nothing beside, over or under them
    let walk = |p: &mut Preview| {
        assert!(own_back(p));
        assert_eq!(at(p), "music.toggle");
        for (keys, id) in [
            ("activate", "music.toggle"),
            ("left activate", "music.previous"),
            ("left activate", "music.previous"),
            ("up down activate", "music.previous"),
            ("right right activate", "music.next"),
            ("right activate", "music.next"),
            ("left", "music.toggle"),
        ] {
            asked(p);
            press(p, keys);
            assert_eq!(at(p), id, "after {keys}");
            let want = keys
                .ends_with("activate")
                .then(|| format!("Invoke({id:?})"));
            assert_eq!(asked(p), Vec::from_iter(want), "after {keys}");
        }
    };
    p.cards(with(Some(song(true))));
    p.settle();
    press(&mut p, "right");
    assert_eq!(at(&p), "music");
    press(&mut p, "activate");
    walk(&mut p);
    // the player stopped: the same card, and the cursor stays
    p.cards(with(Some(song(false))));
    p.settle();
    assert_eq!(at(&p), "music.toggle");
    press(&mut p, "back");
    assert_eq!((own_back(&p), at(&p).as_str()), (false, "music"));
    // the control: the guide's own have no id of the host, so each of them is opened
    press(&mut p, "down");
    let control = |p: &mut Preview| -> bool {
        for _ in 0..30 {
            p.key("left");
        }
        for _ in 0..30 {
            p.settle();
            if at(p).is_empty() {
                press(p, "activate");
                if at(p) == "music.toggle" {
                    return true;
                }
                press(p, "back");
            }
            p.key("right");
        }
        false
    };
    assert!(control(&mut p), "the bar has a control for the music");
    walk(&mut p);
    // the player is closed: the panel goes with its control
    p.cards(with(None));
    p.settle();
    assert!(!own_back(&p));
    assert!(!control(&mut p), "no song, no control");
}

/// The next opening begins at the beginning, whatever stood open at the last.
#[test]
fn each_opening_begins_with_the_first_card() {
    let mut p = guide(
        1280,
        720,
        data("Halo Infinite", None, true, GuideMotion::default()),
    );
    p.cards(three(None, None));
    p.settle();
    for keys in [
        "right right",
        "down right right right",
        "activate down",
        "right activate",
    ] {
        press(&mut p, keys);
        p.shut();
        p.settle();
        p.resize(1280, 720);
        p.reopen();
        p.settle();
        assert_eq!(
            (at(&p).as_str(), own_back(&p)),
            ("playing", false),
            "after {keys}"
        );
    }
    // the ways in from outside: the power rows, the Share rows
    p.open_on(4, 0);
    p.settle();
    assert_eq!((at(&p).as_str(), own_back(&p)), ("power.restart", true));
    p.open_on(3, 0);
    p.settle();
    assert_eq!((at(&p).as_str(), own_back(&p)), ("share.shot", true));
}

/// Select (1.49, `key-view`): the panel of Share from wherever the cursor is, and the same press leads back there: also into the card or
/// the panel that stood open.
#[test]
fn select_opens_share_from_anywhere() {
    let mut p = guide(
        1280,
        720,
        data("Halo Infinite", None, true, GuideMotion::default()),
    );
    p.cards(three(None, None));
    p.settle();
    // on a card, on the bar, in an opened card (at its first and at its last row), in the panel of another control
    for (keys, open) in [
        ("", false),
        ("down right right", false),
        ("activate", true),
        ("activate down down", true),
        ("right activate", true),
        ("down right right right activate", true),
        ("down right right right activate down down", true),
    ] {
        p.shut();
        p.settle();
        p.resize(1280, 720);
        p.reopen();
        p.settle();
        press(&mut p, keys);
        let was = at(&p);
        assert_eq!(own_back(&p), open, "after {keys:?}");
        press(&mut p, "view");
        assert_eq!(
            (at(&p).as_str(), own_back(&p)),
            ("share.shot", true),
            "after {keys:?}"
        );
        // B is the same as the second press
        for back in ["view", "back"] {
            press(&mut p, back);
            assert_eq!(
                (at(&p), own_back(&p)),
                (was.clone(), open),
                "back by {back}, after {keys:?}"
            );
            press(&mut p, "view");
            assert_eq!(at(&p), "share.shot", "again, after {keys:?}");
        }
        // LB and RB go on along the bar from Share: nothing leads back then
        press(&mut p, "rb");
        assert!(!own_back(&p), "along the bar, after {keys:?}");
        assert_ne!(at(&p), was, "along the bar, after {keys:?}");
    }
    // the card that stood open is gone when Share closes: the first one has the cursor, and nothing opens by itself
    p.shut();
    p.settle();
    p.resize(1280, 720);
    p.reopen();
    p.settle();
    press(&mut p, "right activate view");
    let mut two = three(None, None);
    two.remove(1);
    p.cards(two);
    p.settle();
    press(&mut p, "view");
    assert!(!own_back(&p));
    p.cards(three(None, None));
    // nothing to share: the press does nothing
    p.shut();
    p.settle();
    p.set_data(data("Halo Infinite", None, false, GuideMotion::default()));
    p.resize(1280, 720);
    p.reopen();
    p.cards(three(None, None));
    p.settle();
    let before = at(&p);
    press(&mut p, "view");
    assert_eq!((at(&p), own_back(&p)), (before, false));
}

/// Share and back: what stood there stands there again: the place in a long text, a list as far as it was scrolled, the panel of the
/// volume, whose rows the host has closed meanwhile.
#[test]
fn what_was_open_is_as_it_was_after_share() {
    let dir = tempfile::tempdir().unwrap();
    // (without motion no light runs round what is in front)
    let still = GuideMotion {
        scale: 1.0,
        reduced: true,
    };
    let mut p = guide(1280, 720, data("Halo Infinite", None, true, still));
    let mut cards = three(None, None);
    cards[1].text = (0..300).map(|i| format!("Line {i}. ")).collect();
    p.cards(cards);
    p.told(notices(12));
    let sound = State {
        volume: Some(Level {
            pct: 40,
            muted: false,
        }),
        brightness: Some(70),
        game: GameSound::NoGame,
        ..State::default()
    };
    p.levels(sound, false);
    let bell = "down right right right right";
    for (name, open, on) in [
        ("text", "right activate", "rb rb"),
        (
            "notices",
            bell,
            "activate down down down down down down up up",
        ),
        (
            "levels",
            &format!("{bell} right right right"),
            "activate down",
        ),
    ] {
        p.shut();
        p.settle();
        p.resize(1280, 720);
        p.levels(sound, false);
        p.told(notices(12));
        p.reopen();
        p.settle();
        press(&mut p, open);
        // the overlay's loop opens and closes the rows of the volume when it is asked to
        let answer = |p: &mut Preview| {
            for e in p.take_events() {
                match e.as_str() {
                    r#"Invoke("hot.levels")"# => p.levels(sound, true),
                    r#"Invoke("share.save")"# => p.share_drop(true),
                    "MenuClose" => {
                        p.levels(sound, false);
                        p.share_drop(false);
                    }
                    _ => {}
                }
            }
            p.settle();
        };
        let first = seen(&mut p, &format!("{name}-first"), dir.path());
        for k in on.split(' ') {
            press(&mut p, k);
            answer(&mut p);
        }
        let was = seen(&mut p, &format!("{name}-was"), dir.path());
        assert!(!alike(&first, &was), "{name}: the keys changed nothing");
        press(&mut p, "view");
        answer(&mut p);
        assert_eq!(at(&p), "share.shot", "{name}");
        press(&mut p, "back");
        answer(&mut p);
        let now = seen(&mut p, &format!("{name}-now"), dir.path());
        assert!(alike(&was, &now), "{name} is not as it was");
        // Select leads back from the lengths of "Save gameplay", too
        for k in ["view", "right", "activate"] {
            press(&mut p, k);
            answer(&mut p);
        }
        assert!(at(&p).starts_with("share.save."), "{name}: {}", at(&p));
        press(&mut p, "view");
        answer(&mut p);
        let now = seen(&mut p, &format!("{name}-lengths"), dir.path());
        assert!(alike(&was, &now), "{name} is not as it was: the lengths");
    }
}

/// The guide was closed while Share stood over a card or a list: the next one begins as ever, and B in it goes one step back.
#[test]
fn a_new_guide_knows_nothing_of_the_share_before() {
    let mut p = guide(
        1280,
        720,
        data("Halo Infinite", None, true, GuideMotion::default()),
    );
    p.cards(three(None, None));
    p.told(notices(3));
    p.settle();
    for over in [
        "right activate",
        "down right right right right activate",
        "down",
    ] {
        press(&mut p, over);
        press(&mut p, "view");
        assert_eq!(at(&p), "share.shot", "{over}");
        p.shut();
        p.settle();
        p.resize(1280, 720);
        p.reopen();
        p.settle();
        assert_eq!((at(&p).as_str(), own_back(&p)), ("playing", false));
        press(&mut p, "right activate");
        assert!(own_back(&p));
        press(&mut p, "back");
        assert_eq!((at(&p).as_str(), own_back(&p)), ("news:1:a", false));
        press(&mut p, "left");
    }
}

/// A opens the panel of the volume, and it is heard once.
#[test]
fn the_volume_comes_with_one_sound() {
    let mut p = guide(
        1280,
        720,
        data("Halo Infinite", None, true, GuideMotion::default()),
    );
    let sound = State {
        volume: Some(Level {
            pct: 40,
            muted: false,
        }),
        brightness: Some(70),
        game: GameSound::NoGame,
        ..State::default()
    };
    p.levels(sound, false);
    p.settle();
    let mut keys = 0;
    while at(&p) != "hot.levels" {
        press(&mut p, "right");
        keys += 1;
        assert!(keys < 20, "no such control");
    }
    p.take_events();
    let heard = p.hear();
    press(&mut p, "activate");
    assert_eq!(p.take_events(), [r#"Invoke("hot.levels")"#]);
    p.levels(sound, true);
    p.settle();
    assert!(own_back(&p));
    assert_eq!(heard.take(), ["page-in"]);
}

/// A click on the control whose panel is open closes that panel: it is heard once, and nothing opens again behind it.
#[test]
fn a_click_on_the_open_control_closes_its_panel() {
    let mut p = guide(
        1920,
        1080,
        data("Halo Infinite", None, true, GuideMotion::default()),
    );
    let sound = State {
        volume: Some(Level {
            pct: 40,
            muted: false,
        }),
        brightness: Some(70),
        game: GameSound::NoGame,
        ..State::default()
    };
    p.levels(sound, false);
    p.settle();
    // the control: where a click opens the panel
    let y = 1011.0;
    let mut there = None;
    for x in (200..1720).step_by(16) {
        p.click(x as f32, y);
        p.settle();
        if p.take_events().contains(&r#"Invoke("hot.levels")"#.into()) {
            there = Some(x as f32);
            break;
        }
    }
    let x = there.expect("no such control in the bar");
    p.levels(sound, true);
    p.settle();
    assert!(own_back(&p), "the panel is open");
    let heard = p.hear();
    p.click(x, y);
    assert_eq!(p.take_events(), ["MenuClose"]);
    p.levels(sound, false);
    p.settle();
    assert_eq!((at(&p), own_back(&p)), ("hot.levels".into(), false));
    assert_eq!(heard.take(), ["back-layer"]);
    // and the next one opens it
    p.click(x, y);
    assert_eq!(p.take_events(), [r#"Invoke("hot.levels")"#]);
    p.levels(sound, true);
    p.settle();
    assert!(own_back(&p));
    assert_eq!(heard.take(), ["page-in"]);
    // the pages of the host are left by B alone: the bar under one says so
    p.levels(sound, false);
    p.page(OwnPage::Controllers);
    p.settle();
    p.take_events();
    heard.take();
    p.click(x, y);
    p.settle();
    assert_eq!(heard.take(), ["bump"]);
    assert!(p.take_events().is_empty());
}

/// `n` notices, the last of them the newest; each opens the page of its own game.
fn notices(n: usize) -> Book {
    let mut book = Book::default();
    for i in 0..n {
        book.tell(Told {
            at: 1_700_000_000 + 60 * i as i64,
            ..Told::of("info", &format!("Notice {i}"), "Words").opens("nav.game", &i.to_string())
        });
    }
    book
}

/// Others may come while the user is there, and while Share is over the list: the cursor stays on its notice.
#[test]
fn the_cursor_stays_on_its_notice() {
    let mut p = guide(
        1280,
        720,
        data("Halo Infinite", None, true, GuideMotion::default()),
    );
    p.cards(three(None, None));
    p.told(notices(12));
    p.settle();
    // it opens on the newest, the eleventh of them
    press(&mut p, "down right right right right activate down down");
    let opens = |p: &mut Preview| {
        p.take_events();
        press(p, "activate");
        p.take_events()
    };
    let nine = [r#"OpenGame("9")"#];
    assert_eq!(opens(&mut p), nine);
    p.told(notices(13));
    p.settle();
    assert_eq!(opens(&mut p), nine, "one more came");
    press(&mut p, "view");
    assert_eq!(at(&p), "share.shot");
    p.told(notices(16));
    p.settle();
    press(&mut p, "view");
    assert_eq!(opens(&mut p), nine, "three more came while Share was open");
    // a step goes on from there
    press(&mut p, "up");
    let ten = [r#"OpenGame("10")"#];
    assert_eq!(opens(&mut p), ten);
    // many of them, too
    p.told(notices(23));
    p.settle();
    assert_eq!(opens(&mut p), ten, "seven more came");
    press(&mut p, "view");
    p.told(notices(30));
    p.settle();
    press(&mut p, "view");
    assert_eq!(opens(&mut p), ten, "seven more came while Share was open");
}

/// A on the card of the captures opens the panel of Share in the guide that is open (the host answers with `open-on`), and B leads back to
/// that card. The same call at an opening is the way in from outside: B then closes to the bar.
#[test]
fn share_from_the_card_of_the_captures_leads_back_to_it() {
    let mut p = guide(
        1280,
        720,
        data("Halo Infinite", None, true, GuideMotion::default()),
    );
    let mut cards = three(None, None);
    cards.insert(
        1,
        Card {
            action: guide_cards::OPEN_SHARE.into(),
            ..card("captures", guide_cards::CAPTURES, "Captures", None)
        },
    );
    p.cards(cards);
    p.settle();
    press(&mut p, "right");
    assert_eq!(at(&p), "captures");
    p.open_on(3, 0);
    p.settle();
    assert_eq!((at(&p).as_str(), own_back(&p)), ("share.shot", true));
    press(&mut p, "back");
    assert_eq!((at(&p).as_str(), own_back(&p)), ("captures", false));
    // from outside: nothing of the last visit is left
    p.shut();
    p.settle();
    p.resize(1280, 720);
    p.reopen();
    p.open_on(3, 0);
    p.settle();
    assert_eq!((at(&p).as_str(), own_back(&p)), ("share.shot", true));
    press(&mut p, "back");
    assert!(!own_back(&p));
    assert_ne!(at(&p), "captures");
}

/// X and Y: no sign names them on the cards, on the bar and in a panel, so they do nothing there and say so. A stray press must not
/// take the player out of the game.
#[test]
fn a_key_no_sign_names_does_nothing() {
    let mut p = guide(
        1280,
        720,
        data("Halo Infinite", None, true, GuideMotion::default()),
    );
    p.cards(three(None, None));
    p.settle();
    for keys in [
        "",
        "right",
        "down",
        "down right right",
        "activate",
        "down right right right activate",
        "view",
    ] {
        p.shut();
        p.settle();
        p.resize(1280, 720);
        p.reopen();
        p.settle();
        press(&mut p, keys);
        let was = (at(&p), own_back(&p));
        p.take_events();
        // (`resize` seeds the globals anew)
        let heard = p.hear();
        for k in ["secondary", "tertiary"] {
            press(&mut p, k);
            assert_eq!((at(&p), own_back(&p)), was, "{k} after {keys:?}");
            assert_eq!(heard.take(), ["bump"], "{k} after {keys:?}");
            assert_eq!(p.take_events(), [""; 0], "{k} after {keys:?}");
        }
    }
}

/// LT and RT (1.49, `key-trigger`): from one end of the cards to the other.
#[test]
fn the_triggers_go_to_the_ends_of_the_cards() {
    let mut p = guide(
        1280,
        720,
        data("Halo Infinite", None, true, GuideMotion::default()),
    );
    p.cards(three(None, None));
    p.settle();
    let first = at(&p);
    press(&mut p, "right right");
    let last = at(&p);
    assert_ne!(first, last);
    let heard = p.hear();
    let mut says = |keys: &str| {
        press(&mut p, keys);
        (at(&p), heard.take().join(" "))
    };
    assert_eq!(says("lt"), (first.clone(), "move".into()));
    assert_eq!(says("lt"), (first, "bump".into()), "it is there already");
    assert_eq!(says("rt"), (last.clone(), "move".into()));
    assert_eq!(says("rt"), (last, "bump".into()));
    let bar = says("down");
    assert_eq!(bar.1, "move");
    assert_eq!(says("lt"), (bar.0, "bump".into()), "nothing in the bar");
}

/// The Share panel comes up before the list of the captures is there: the newest stands large in it from its first frame on, in the
/// picture its card was made with, and the panel stays as wide as it is. A card that is still of the capture before is not taken for it.
#[test]
fn the_newest_capture_is_large_from_the_first_frame_on() {
    let tmp = tempfile::tempdir().unwrap();
    let still = picture(tmp.path(), "still.png", 1280, 720);
    let mut p = guide(
        1920,
        1080,
        data("Halo Infinite", None, true, GuideMotion::default()),
    );
    let of = |capture: &str| {
        let mut l = three(None, None);
        l.insert(
            1,
            Card {
                action: guide_cards::OPEN_SHARE.into(),
                capture: capture.into(),
                ..card(
                    "captures",
                    guide_cards::CAPTURES,
                    "Latest clip",
                    Some(&still),
                )
            },
        );
        l
    };
    let large = draw(&still, Shape::Fill(520, 292)).unwrap();
    let part = (30, 20, 60, 40);
    let place = |f: &image::RgbaImage| {
        (290..320).find_map(|y| (0..1400).find(|x| stands(f, &large, *x as f32, y as f32, part)))
    };
    p.cards(of("capture-0"));
    p.settle();
    press(&mut p, "view");
    p.captures_strip(3, 0);
    let f = seen(&mut p, "share-first", tmp.path());
    let first = place(&f);
    assert!(first.is_some(), "the large picture is there at once");
    // another was made just now, and the card does not know it yet: what stands in for it is not the picture of the old one, and it is
    // as large
    p.cards(of("capture-before"));
    let f = seen(&mut p, "share-other", tmp.path());
    assert_eq!(place(&f), None);
    let (x, black) = (first.unwrap(), image::Rgba([0, 0, 0, 255]));
    assert!(
        (4..516).all(|d| *f.get_pixel(x + d, 440) != black),
        "no frame with black sides"
    );
    p.cards(of("capture-0"));
    let f = seen(&mut p, "share-again", tmp.path());
    assert_eq!(place(&f), first, "nothing has moved");
}

/// What the user has set in the theme counts over a game too (`guide_params`): here the line of keys can be turned off.
#[test]
fn the_settings_of_the_theme_count() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = guide(
        1920,
        1080,
        data("Hades", None, false, GuideMotion::default()),
    );
    // light pixels where the keys stand: under the card in front, and in the foot of the games
    let light = |p: &mut Preview, name: &str, (x, y, w, h): (u32, u32, u32, u32)| {
        let i = seen(p, name, dir.path());
        let part = image::imageops::crop_imm(&i, x, y, w, h).to_image();
        part.pixels().filter(|c| c[3] > 120 && c[0] > 150).count()
    };
    let ink = |p: &mut Preview, name: &str| light(p, name, (90, 905, 440, 50));
    let foot = |p: &mut Preview, name: &str| {
        p.open_on(1, 0);
        p.settle();
        light(p, name, (500, 836, 1160, 48))
    };
    let open = |p: &mut Preview| {
        p.cards(three(None, None));
        p.reopen();
        p.settle();
    };
    open(&mut p);
    assert!(ink(&mut p, "keys") > 100, "the card has no key");
    assert!(foot(&mut p, "foot") > 200, "the games have no keys");
    let set = |k: &str, v: &str| [(k.to_string(), v.to_string())].into();
    p.params(set("prompts", "never"));
    assert_eq!(foot(&mut p, "no-foot"), 0);
    // and it stays so at the next opening
    p.resize(1920, 1080);
    open(&mut p);
    assert_eq!(ink(&mut p, "none"), 0);
    assert_eq!(foot(&mut p, "none-again"), 0);
    p.params(set("prompts", "pages"));
    assert!(foot(&mut p, "back") > 200);
}

/// With the motion off everything is there with the first frame; with it on, a card moves over several frames.
#[test]
fn motion_can_be_off() {
    // (a small picture, and few asked for: a movement lasts as long on a machine that has other work, with fewer frames)
    for (reduced, least, most) in [(true, 1, 4), (false, 3, 60)] {
        let motion = GuideMotion {
            scale: 1.0,
            reduced,
        };
        let d = data("Halo Infinite", None, false, motion);
        let frames = std::thread::spawn(move || {
            let mut p = guide(640, 360, d);
            p.cards(three(None, None));
            p.settle();
            // (the first key ends the guide's own stillness)
            press(&mut p, "right left");
            let tmp = tempfile::tempdir().unwrap();
            let picture = |p: &Preview| {
                let f = tmp.path().join("now.png");
                p.save_rgba(&f).unwrap();
                image::open(&f).unwrap().to_rgba8()
            };
            let mut n = vec![];
            for k in ["right", "activate", "back", "down", "up"] {
                p.key(k);
                assert!(p.render().is_some(), "{k} draws nothing");
                let first = picture(&p);
                n.push((k, 1 + p.play().len()));
                // (what is drawn after the first frame is the same once more)
                assert_eq!(first == picture(&p), reduced, "the first frame of {k}");
            }
            n
        })
        .join()
        .unwrap();
        for (k, n) in frames {
            assert!(
                (least..=most).contains(&n),
                "{k} with {motion:?}: {n} frames"
            );
        }
    }
}

/// 1.53: every row of the guide over a game says what it stands for, and keeps the icon it had.
#[test]
fn every_row_over_a_game_has_a_sign() {
    let mut p = guide(
        1920,
        1080,
        data("Halo Infinite", None, true, GuideMotion::default()),
    );
    let state = State {
        volume: Some(Level {
            pct: 65,
            muted: false,
        }),
        brightness: Some(80),
        game: GameSound::Level(100),
        mangohud: Hud::Shown(true),
        presentmon: Hud::Shown(false),
    };
    p.levels(state, false);
    p.settle();
    let mut signs = std::collections::BTreeMap::new();
    for member in ["player", "controllers", "system", "share"] {
        let Some(Value::Model(m)) = p.global_value("GuideMenu", member) else {
            panic!("no GuideMenu.{member}");
        };
        for v in m.iter() {
            let Value::Struct(row) = v else { continue };
            let (id, sign) = (word(&row, "id"), word(&row, "sign"));
            assert_eq!(sign, lco_core::guide_menu::sign(&id), "{id}");
            assert!(!sign.is_empty(), "{member}: {id} has no sign");
            signs.insert(id, (sign, word(&row, "icon")));
        }
    }
    for (id, want) in [
        ("nav.resume", "play"),
        ("nav.home", "home"),
        ("share.shot", "screenshot"),
        ("hot.levels", "sound"),
        ("power.shutdown", "off"),
    ] {
        assert_eq!(signs.get(id).map(|s| s.0.as_str()), Some(want), "{id}");
    }
    // the icon Lumen reads is not the sign
    assert_eq!(signs["nav.quit-game"].1, "");
}

fn list(p: &Preview, member: &str) -> Vec<slint_interpreter::Struct> {
    let Some(Value::Model(m)) = p.global_value("Toasts", member) else {
        return vec![];
    };
    m.iter()
        .filter_map(|v| match v {
            Value::Struct(s) => Some(s),
            _ => None,
        })
        .collect()
}
fn word(s: &slint_interpreter::Struct, field: &str) -> String {
    match s.get_field(field) {
        Some(Value::String(t)) => t.to_string(),
        _ => String::new(),
    }
}
fn picture_of(s: &slint_interpreter::Struct) -> Option<(u32, u32)> {
    match (s.get_field("has-picture"), s.get_field("picture")) {
        (Some(Value::Bool(true)), Some(Value::Image(i))) => Some((i.size().width, i.size().height)),
        _ => None,
    }
}

/// What came by itself is in the guide over a game, too (`Toasts.history`, 1.49), with its picture as large as the theme draws it;
/// what the guide does with the list comes back to the host.
#[test]
fn the_notices_are_in_the_guide_over_a_game() {
    let dir = tempfile::tempdir().unwrap();
    let shot = picture(dir.path(), "shot.png", 640, 360);
    let mut p = guide(
        1920,
        1080,
        data("Blue Harbor", None, true, Default::default()),
    );
    let mut book = Book::default();
    let done = Told::of("download", "Download complete", "Blue Harbor");
    book.tell(Told {
        at: std::time::UNIX_EPOCH.elapsed().unwrap().as_secs() as i64,
        ..done.opens("nav.downloads", "")
    });
    book.tell(Told::capture("Blue Harbor", "Screenshot saved", &shot));
    p.told(book);
    let l = list(&p, "history");
    let said = |i: usize, k: &str| word(&l[i], k);
    assert_eq!(l.len(), 2);
    assert_eq!(
        [said(0, "head"), said(0, "text"), said(0, "kind")],
        ["Blue Harbor", "Screenshot saved", "capture"]
    );
    assert_eq!(said(0, "when-text"), "Just now");
    assert_eq!(picture_of(&l[0]), Some((64, 64)));
    assert_eq!(
        [said(1, "text"), said(1, "action")],
        ["Blue Harbor", "nav.downloads"]
    );
    assert_eq!(picture_of(&l[1]), None);
    let num = |p: &Preview| p.global_value("Toasts", "unseen");
    assert_eq!(num(&p), Some(Value::Number(2.0)));
    // the user looks at it, wants to be left alone, and empties it
    p.invoke("Toasts", "seen", &[]);
    p.follow_told();
    assert_eq!(num(&p), Some(Value::Number(0.0)));
    assert_eq!(list(&p, "history").len(), 2);
    p.invoke("Toasts", "set-quiet", &[Value::Bool(true)]);
    p.follow_told();
    assert_eq!(p.global_value("Toasts", "quiet"), Some(Value::Bool(true)));
    p.invoke("Toasts", "forget", &[]);
    p.follow_told();
    assert!(list(&p, "history").is_empty());
    // one that pops up has its head and its picture
    let n = Told::capture("Blue Harbor", "Clip saved", &shot).notice(5000);
    p.notice(Some(&n));
    let l = list(&p, "items");
    assert_eq!((l.len(), picture_of(&l[0])), (1, Some((64, 64))));
    assert_eq!(word(&l[0], "head"), "Blue Harbor");
    p.notice(None);
    assert!(list(&p, "items").is_empty());
}

/// 1.52: MangoHud and PresentMon in the game that runs stand in the bar with their word, and A switches them where they are.
#[test]
fn the_overlays_of_the_game_are_switched_in_the_bar() {
    let mut p = guide(
        1920,
        1080,
        data("Halo Infinite", None, true, GuideMotion::default()),
    );
    let with = |mangohud, presentmon| State {
        volume: Some(Level {
            pct: 65,
            muted: false,
        }),
        game: GameSound::Level(100),
        mangohud,
        presentmon,
        ..State::default()
    };
    p.levels(with(Hud::Shown(true), Hud::Fixed(Why::NoFile)), false);
    p.settle();
    for _ in 0..12 {
        if at(&p) == "hot.mangohud" {
            break;
        }
        press(&mut p, "right");
    }
    assert_eq!(at(&p), "hot.mangohud");
    p.take_events();
    press(&mut p, "activate");
    assert_eq!(p.take_events(), [r#"Invoke("hot.mangohud")"#]);
    assert!(!own_back(&p), "no panel opens for it");
    // the host writes the row again: the cursor stays on it
    p.hot_values(with(Hud::Shown(false), Hud::Fixed(Why::NoFile)));
    p.settle();
    assert_eq!(at(&p), "hot.mangohud");
    // one that cannot be switched is there, and A is nothing on it
    press(&mut p, "right");
    assert_eq!(at(&p), "hot.presentmon");
    press(&mut p, "activate");
    assert!(p.take_events().is_empty());
    // the game lost it: the bar closes up and the cursor stays in the bar
    p.hot_values(with(Hud::Shown(false), Hud::Absent));
    p.settle();
    assert_ne!(at(&p), "hot.presentmon");
}

/// `GuideMenu.foot` of `style`'s guide over a game whose console told these pictures.
fn foot_of(style: &str, wide: bool) -> slint_interpreter::Struct {
    let dir = tempfile::tempdir().unwrap();
    let art = picture(dir.path(), "art.png", 600, 600);
    let mut d = data("Halo Infinite", Some(&art), false, GuideMotion::default());
    d.snapshot.as_mut().unwrap().running_wide =
        wide.then(|| picture(dir.path(), "wide.png", 960, 310));
    let lib = repo().join("themes/lco");
    let p = Preview::with_lib(&repo().join(style), Some(&lib), 1920, 1080, d).unwrap();
    match p.global_value("GuideMenu", "foot") {
        Some(Value::Struct(s)) => s,
        v => panic!("no GuideMenu.foot: {v:?}"),
    }
}

fn size(card: &slint_interpreter::Struct, member: &str) -> (u32, u32) {
    match card.get_field(member) {
        Some(Value::Image(i)) => (i.size().width, i.size().height),
        v => panic!("no picture {member}: {v:?}"),
    }
}

const NXE_GUIDE: &str = "nxe/nxe/overlay/overlay.slint";

#[test]
fn a_theme_that_names_no_size_gets_no_card_at_the_foot() {
    let f = foot_of("themes/lumen/overlay/overlay.slint", true);
    assert_eq!(word(&f, "id"), "");
}

#[test]
fn the_card_at_the_foot_names_the_game_with_its_wide_picture() {
    let f = foot_of(NXE_GUIDE, true);
    assert_eq!(
        ["id", "head", "title", "text"].map(|k| word(&f, k)),
        ["playing", "Playing now", "Halo Infinite", ""]
    );
    // [205, 96] of the theme, on a screen of 1080
    let (w, h) = size(&f, "wide");
    assert!(w > h * 2, "{w}x{h}");
    assert_eq!(f.get_field("has-picture"), Some(&Value::Bool(false)));
}

#[test]
fn without_a_wide_picture_the_card_at_the_foot_has_a_square_one() {
    let f = foot_of(NXE_GUIDE, false);
    let (w, h) = size(&f, "picture");
    assert_eq!(w, h);
    assert_eq!(f.get_field("has-wide"), Some(&Value::Bool(false)));
}
