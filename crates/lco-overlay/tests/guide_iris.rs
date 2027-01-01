//! The guide of Iris (`themes/iris/guide`) in the overlay: one panel at the right, with one list and pages inside it. What the view owes
//! the host (every row can be reached, B goes back one level, a press is heard once) and what its shape promises (what is needed most
//! stands first, Power stands last, the cursor keeps its row) is checked here on that view; what every guide owes is in `guide_looks.rs`.
//!
//! Slint's platform is one per thread: each test has one `Preview`. `LCO_OVERLAY_PNG_DIR` keeps the pictures, the longest frames are
//! printed (`--nocapture`; read them in a release build).

use lco_core::browser::{bar, link};
use lco_core::guide::{GuideMotion, PowerAction};
use lco_core::guide_cards::{self, Card, CardRow, SongFact, SongTime};
use lco_core::guide_pictures::{Shape, draw};
use lco_core::hot::{GameSound, Hud, Level, State, Why};
use lco_core::notices::{Book, Told};
use lco_overlay::preview::{OwnPage, Preview, PreviewData};
use std::path::Path;
use std::time::{Duration, Instant};

mod common;
use common::{at, card, data, game, ids, own_back, picture, press, stands};

/// Without movement: the ring stands still, and a press is played out in one frame.
const STILL: GuideMotion = GuideMotion {
    scale: 1.0,
    reduced: true,
};

fn guide(w: u32, h: u32, d: PreviewData) -> Preview {
    common::guide_of("iris", w, h, d)
}

fn seen(p: &mut Preview, name: &str, dir: &Path) -> image::RgbaImage {
    common::seen(p, &format!("iris-{name}"), dir)
}

/// All a game can have in the guide.
fn all() -> State {
    State {
        volume: Some(Level {
            pct: 65,
            muted: false,
        }),
        brightness: Some(80),
        game: GameSound::Level(100),
        mangohud: Hud::Shown(true),
        presentmon: Hud::Shown(false),
    }
}

/// The game that runs, a download that opens into rows, a piece of news that opens into words.
fn going_on(art: Option<&Path>) -> Vec<Card> {
    let row = |id: &str, label: &str| CardRow {
        id: id.into(),
        label: label.into(),
        icon: String::new(),
    };
    vec![
        card("playing", guide_cards::PLAYING, "Halo Infinite", art),
        Card {
            rows: vec![
                row("download.pause", "Pause"),
                row("download.cancel", "Cancel"),
            ],
            progress: 0.4,
            ..card("download:7", guide_cards::DOWNLOAD, "Season 5", None)
        },
        Card {
            text: "One line. ".repeat(200),
            ..card("news:1:a", guide_cards::NEWS, "What is new", art)
        },
    ]
}

/// Down the list until the cursor is on `id`.
fn go_to(p: &mut Preview, id: &str) {
    press(p, "lt");
    for _ in 0..40 {
        if at(p) == id {
            return;
        }
        press(p, "down");
    }
    panic!("no row {id}: the cursor is on {:?}", at(p));
}

/// What the overlay's loop does with what the guide asks for: it opens and closes the small menus.
fn answer(p: &mut Preview) -> Vec<String> {
    let asked = p.take_events();
    for e in &asked {
        match e.as_str() {
            r#"Invoke("power.menu")"# => {
                p.small_menu("power.menu");
            }
            r#"Invoke("share.save")"# => p.share_drop(true),
            "MenuClose" => {
                p.levels(all(), false);
                p.share_drop(false);
            }
            _ => {}
        }
    }
    p.settle();
    asked
}

fn open_again(p: &mut Preview, (w, h): (u32, u32)) {
    p.shut();
    p.settle();
    p.resize(w, h);
    p.levels(all(), false);
    p.reopen();
    p.settle();
}

/// Every row the host has stands in the one list, the game first and Power last, and the list stops at both ends.
#[test]
fn the_list_holds_every_row_of_the_host() {
    let mut p = guide(1920, 1080, data("Halo Infinite", None, true, STILL));
    p.levels(all(), false);
    p.cards(going_on(None));
    p.settle();
    let mut got = vec![at(&p)];
    loop {
        press(&mut p, "down");
        if Some(&at(&p)) == got.last() {
            break;
        }
        got.push(at(&p));
        assert!(got.len() < 40, "the list has no end: {got:?}");
    }
    assert_eq!(
        got,
        [
            "nav.resume",
            "hot.volume",
            "hot.game-volume",
            "hot.brightness",
            "nav.captures",
            "games",
            "nav.controllers",
            "notices",
            "hot.mangohud",
            "hot.presentmon",
            "card:download:7",
            "card:news:1:a",
            "nav.home",
            "nav.settings",
            "nav.search",
            "nav.quit-game",
            "power.menu"
        ]
    );
    for id in ids(&p, "player").into_iter().chain(ids(&p, "system")) {
        assert!(got.contains(&id), "{id} of the host is nowhere: {got:?}");
    }
    // each row is met again on the way back, and up from the first one stays there
    for id in got.iter().rev().skip(1).chain([&got[0]]) {
        press(&mut p, "up");
        assert_eq!(at(&p), *id);
    }
}

/// "Power" opens a page of its own inside the panel, with everything the host has in it, and B leads back to the row.
#[test]
fn power_is_a_page_of_its_own() {
    let mut p = guide(1920, 1080, data("Halo Infinite", None, true, STILL));
    p.levels(all(), false);
    p.settle();
    press(&mut p, "rt");
    assert_eq!((at(&p).as_str(), own_back(&p)), ("power.menu", false));
    answer(&mut p);
    press(&mut p, "activate");
    assert_eq!(answer(&mut p), [r#"Invoke("power.menu")"#]);
    assert!(own_back(&p));
    let rows = ids(&p, "menu-items");
    assert!(rows.len() >= 2, "{rows:?}");
    for id in &rows {
        assert_eq!(at(&p), *id);
        press(&mut p, "down");
    }
    assert_eq!(at(&p), *rows.last().unwrap(), "it stops at the last one");
    for _ in &rows {
        press(&mut p, "up");
    }
    assert_eq!(at(&p), rows[0], "and at the first one");
    press(&mut p, "activate");
    assert_eq!(answer(&mut p), [format!("Invoke({:?})", rows[0])]);
    press(&mut p, "back");
    assert_eq!(answer(&mut p), ["MenuClose"]);
    assert_eq!((at(&p).as_str(), own_back(&p)), ("power.menu", false));
}

/// B belongs to the view while a page stands open in it, and to the host (it closes the guide) at the list.
#[test]
fn b_goes_back_one_level_before_it_leaves() {
    let mut p = guide(1280, 720, data("Halo Infinite", None, true, STILL));
    p.levels(all(), false);
    p.cards(going_on(None));
    p.settle();
    assert_eq!((at(&p).as_str(), own_back(&p)), ("nav.resume", false));
    for id in [
        "nav.captures",
        "games",
        "notices",
        "card:download:7",
        "card:news:1:a",
    ] {
        go_to(&mut p, id);
        assert!(!own_back(&p));
        press(&mut p, "activate");
        assert!(own_back(&p), "{id} opens a page");
        assert_ne!(at(&p), id);
        // a step or two in it change nothing about the way back
        press(&mut p, "down down up back");
        assert_eq!(
            (at(&p).as_str(), own_back(&p)),
            (id, false),
            "one B leads back"
        );
        // and the same by a click beside the panel
        press(&mut p, "activate");
        p.take_events();
        p.click(300.0, 300.0);
        p.settle();
        assert_eq!((at(&p).as_str(), own_back(&p)), (id, false), "a click");
        assert!(p.take_events().is_empty(), "the guide stays");
    }
    // at the list a click beside the panel is the way out
    p.click(300.0, 300.0);
    assert_eq!(p.take_events(), ["CloseLayer"]);
}

/// The next opening begins at the beginning, whatever stood open at the last; the hosts can open it on a page or a row.
#[test]
fn each_opening_begins_with_the_first_row() {
    let mut p = guide(1280, 720, data("Halo Infinite", None, true, STILL));
    p.levels(all(), false);
    p.cards(going_on(None));
    p.settle();
    for keys in [
        "down down",
        "rt",
        "view",
        "view down",
        "down down down down down activate",
    ] {
        press(&mut p, keys);
        assert!(
            at(&p) != "nav.resume" || own_back(&p),
            "{keys}: somewhere else"
        );
        open_again(&mut p, (1280, 720));
        assert_eq!(
            (at(&p).as_str(), own_back(&p)),
            ("nav.resume", false),
            "after {keys}"
        );
    }
}

/// Select: the captures from wherever the cursor is, and the same press (or B) leads back there.
#[test]
fn select_opens_the_captures_from_anywhere() {
    let mut p = guide(1280, 720, data("Halo Infinite", None, true, STILL));
    p.cards(going_on(None));
    p.settle();
    let shot = [r#"Invoke("share.shot")"#];
    for keys in ["", "down down down", "rt"] {
        open_again(&mut p, (1280, 720));
        p.cards(going_on(None));
        press(&mut p, keys);
        let was = at(&p);
        for back in ["view", "back"] {
            press(&mut p, "view");
            assert!(own_back(&p), "after {keys:?}");
            // the first row of it is the screenshot
            p.take_events();
            press(&mut p, "activate");
            assert_eq!(p.take_events(), shot, "after {keys:?}");
            press(&mut p, back);
            assert_eq!(
                (at(&p), own_back(&p)),
                (was.clone(), false),
                "back by {back}, after {keys:?}"
            );
        }
    }
    // a page that stands open is there again
    for id in ["games", "notices"] {
        open_again(&mut p, (1280, 720));
        go_to(&mut p, id);
        press(&mut p, "activate");
        let dir = tempfile::tempdir().unwrap();
        let was = seen(&mut p, &format!("{id}-before"), dir.path());
        press(&mut p, "view view");
        assert!(own_back(&p), "{id} stands open again");
        assert!(
            was == seen(&mut p, &format!("{id}-after"), dir.path()),
            "{id} is as it was"
        );
        press(&mut p, "back");
        assert_eq!((at(&p).as_str(), own_back(&p)), (id, false));
    }
}

/// Every press is heard once, and what does nothing says so.
#[test]
fn a_press_is_heard_once() {
    let mut p = guide(1920, 1080, data("Halo Infinite", None, true, STILL));
    p.levels(all(), false);
    p.cards(going_on(None));
    p.settle();
    let heard = p.hear();
    let says = |p: &mut Preview, key: &str, want: &str, asked: &[&str]| {
        p.take_events();
        heard.take();
        press(p, key);
        let place = at(p);
        assert_eq!(heard.take(), [want], "{key}, then on {place:?}");
        assert_eq!(p.take_events(), asked, "{key}, then on {place:?}");
    };
    // the game: A leads back to it, X closes it (the host asks first)
    says(
        &mut p,
        "activate",
        "accept-layer",
        &[r#"Invoke("nav.resume")"#],
    );
    says(
        &mut p,
        "secondary",
        "accept-layer",
        &[r#"Invoke("nav.quit-game")"#],
    );
    says(&mut p, "tertiary", "bump", &[]);
    // the volume: left and right change it where it stands, A mutes
    says(&mut p, "down", "scroll", &[]);
    says(&mut p, "right", "row-step", &[r#"Nudge("hot.volume", 1)"#]);
    says(&mut p, "left", "row-step", &[r#"Nudge("hot.volume", -1)"#]);
    says(
        &mut p,
        "activate",
        "accept-layer",
        &[r#"Invoke("hot.volume")"#],
    );
    says(&mut p, "secondary", "bump", &[]);
    says(&mut p, "down", "scroll", &[]);
    says(
        &mut p,
        "right",
        "row-step",
        &[r#"Nudge("hot.game-volume", 1)"#],
    );
    // the brightness has nothing to mute
    says(&mut p, "down", "scroll", &[]);
    says(
        &mut p,
        "left",
        "row-step",
        &[r#"Nudge("hot.brightness", -1)"#],
    );
    says(&mut p, "activate", "bump", &[]);
    // a page and back
    says(&mut p, "down", "scroll", &[]);
    says(&mut p, "activate", "accept-layer", &[]);
    says(&mut p, "back", "back-layer", &[]);
    says(&mut p, "view", "accept-layer", &[]);
    says(&mut p, "view", "back-layer", &[]);
    // the ends of the list
    says(&mut p, "rt", "tab", &[]);
    says(&mut p, "rt", "bump", &[]);
    says(&mut p, "lt", "tab", &[]);
    says(&mut p, "lt", "bump", &[]);
}

/// Rows come and go while the guide is open: the cursor stays on its row.
#[test]
fn the_cursor_keeps_its_row() {
    let mut p = guide(1280, 720, data("Halo Infinite", None, true, STILL));
    let with = |mangohud, presentmon| State {
        mangohud,
        presentmon,
        ..all()
    };
    p.levels(with(Hud::Shown(true), Hud::Fixed(Why::NoFile)), false);
    p.settle();
    go_to(&mut p, "nav.settings");
    p.cards(going_on(None));
    p.settle();
    assert_eq!(at(&p), "nav.settings", "a download and news came above it");
    go_to(&mut p, "card:news:1:a");
    let mut fewer = going_on(None);
    fewer.remove(1);
    p.cards(fewer);
    p.settle();
    assert_eq!(at(&p), "card:news:1:a", "the download above it ended");
    p.cards(vec![]);
    p.settle();
    assert_eq!(at(&p), "hot.presentmon", "its row is gone: the one above");
    // MangoHud and PresentMon are switched where they stand; one that cannot be switched is there, and A is nothing on it
    p.take_events();
    press(&mut p, "activate");
    assert!(p.take_events().is_empty());
    press(&mut p, "up activate");
    assert_eq!(at(&p), "hot.mangohud");
    assert_eq!(p.take_events(), [r#"Invoke("hot.mangohud")"#]);
    p.hot_values(with(Hud::Shown(false), Hud::Absent));
    p.settle();
    assert_eq!(at(&p), "hot.mangohud", "its value changed");
    p.hot_values(with(Hud::Absent, Hud::Absent));
    p.settle();
    assert_eq!(at(&p), "notices", "the game lost both");
}

/// A song that another player has loaded has a row: A plays or pauses, left and right are the one before and after.
#[test]
fn the_song_is_played_from_its_row() {
    let mut p = guide(1920, 1080, data("Halo Infinite", None, true, STILL));
    let song = guide_cards::song(SongFact {
        player: "Spotify".into(),
        title: "Low Tide".into(),
        artist: "The Example Band".into(),
        time: SongTime {
            playing: true,
            at_ms: 40_000,
            length_ms: 100_000,
            ..SongTime::default()
        },
        ..SongFact::default()
    })
    .unwrap();
    let mut cards = going_on(None);
    cards.insert(1, song);
    p.levels(all(), false);
    p.cards(cards);
    p.settle();
    go_to(&mut p, "song");
    for (key, id) in [
        ("activate", "music.toggle"),
        ("left", "music.previous"),
        ("right", "music.next"),
    ] {
        p.take_events();
        press(&mut p, key);
        assert_eq!(p.take_events(), [format!("Invoke({id:?})")], "{key}");
        assert_eq!(at(&p), "song", "{key}");
    }
    p.cards(going_on(None));
    p.settle();
    assert_eq!(at(&p), "notices", "the player is closed: its row is gone");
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

/// Others may come while the user is at the notices: the cursor stays on its own.
#[test]
fn the_cursor_stays_on_its_notice() {
    let mut p = guide(1280, 720, data("Halo Infinite", None, true, STILL));
    p.told(notices(12));
    p.settle();
    go_to(&mut p, "notices");
    press(&mut p, "activate");
    let opens = |p: &mut Preview| {
        p.take_events();
        press(p, "activate");
        p.take_events()
    };
    // down to the tenth, wherever the list begins
    let ten = [r#"OpenGame("9")"#];
    for _ in 0..8 {
        if opens(&mut p) == ten {
            break;
        }
        press(&mut p, "down");
    }
    assert_eq!(opens(&mut p), ten);
    for n in [13, 16, 23] {
        p.told(notices(n));
        p.settle();
        assert_eq!(opens(&mut p), ten, "with {n} of them");
        press(&mut p, "view view");
        assert_eq!(opens(&mut p), ten, "after the captures, with {n}");
    }
    press(&mut p, "up");
    assert_eq!(
        opens(&mut p),
        [r#"OpenGame("10")"#],
        "a step goes on from there"
    );
}

/// The game stays to be seen beside the panel, and no shade of the host's lies over it.
#[test]
fn the_game_stays_to_be_seen() {
    let mut p = guide(1920, 1080, data("Halo Infinite", None, true, STILL));
    assert_eq!(p.wants(), (true, false));
    p.levels(all(), false);
    p.cards(going_on(None));
    p.settle();
    for keys in [
        "",
        "down down",
        "rt",
        "lt",
        "view",
        "back",
        "down down activate",
    ] {
        press(&mut p, keys);
        for (x, y) in [(40, 40), (600, 540), (1150, 1040), (1180, 300)] {
            assert_eq!(p.alpha_at(x, y), 0, "the game at {x},{y} after {keys:?}");
        }
        for (x, y) in [(1210, 20), (1210, 1060), (1900, 540)] {
            assert!(
                p.alpha_at(x, y) > 215,
                "the panel at {x},{y} after {keys:?}"
            );
        }
    }
}

/// The window's software renderer has no filter: a picture is only right when it is as large as it is drawn. So the host makes each
/// one so large (`[overlay.pictures]`), and what stands on the screen is that picture, pixel for pixel, in every size.
#[test]
fn a_picture_stands_as_it_was_made() {
    let tmp = tempfile::tempdir().unwrap();
    let cover = picture(tmp.path(), "cover.png", 620, 930);
    let mut d = data("Halo Infinite", Some(&cover), true, STILL);
    if let Some(s) = &mut d.snapshot {
        s.recent = (1..5)
            .map(|i| game(&i.to_string(), "A game", Some(&cover)))
            .collect();
    }
    let mut p = guide(1920, 1080, d);
    for (w, h) in [(1920u32, 1080u32), (2560, 1440), (1280, 800), (1366, 768)] {
        p.resize(w, h);
        p.reopen();
        p.cards(going_on(Some(&cover)));
        let u = (w as f32 / 1920.0).min(h as f32 / 1080.0);
        let (ox, oy) = ((w as f32 - 1920.0 * u) / 2.0, (h as f32 - 1080.0 * u) / 2.0);
        let px = |n: f32| (n * u).round() as u32;
        // the game that runs: 88 x 88 in the first row (not its corners, which are round)
        let small = draw(&cover, Shape::Fill(px(88.0), px(88.0))).unwrap();
        let f = seen(&mut p, &format!("list-{w}x{h}"), tmp.path());
        assert!(
            stands(
                &f,
                &small,
                ox + (1236.0 + 26.0) * u,
                oy + (162.0 + 6.0 + 20.0) * u,
                (px(12.0), px(12.0), px(64.0), px(64.0))
            ),
            "the game that runs at {w}x{h}"
        );
        // the question: 148 x 148, with all of the upright cover on it (`[covers] shape`)
        p.quit_confirm();
        let f = seen(&mut p, &format!("question-{w}x{h}"), tmp.path());
        let g = p.ask_geometry();
        let whole = draw(&cover, Shape::Whole(px(148.0), px(148.0))).unwrap();
        let part = (px(30.0), px(14.0), px(88.0), px(120.0));
        let found = (0..w - px(148.0)).any(|x| stands(&f, &whole, x as f32, g.picture_top, part));
        assert!(found, "the question's picture at {w}x{h}: {g:?}");
        p.ui_ask_off();
    }
}

/// At rest nothing is drawn, with the movement on, too: over a game each frame would cost the game some of its time.
#[test]
fn at_rest_nothing_is_drawn() {
    let mut p = guide(
        640,
        360,
        data("Halo Infinite", None, true, GuideMotion::default()),
    );
    p.levels(all(), false);
    p.cards(going_on(None));
    for keys in [
        "",
        "down",
        "view",
        "back",
        "rt",
        "lt down down down down down activate",
    ] {
        press(&mut p, keys);
        // (what has just been pressed may light up for a moment; `play` gives up after five seconds)
        p.play();
        assert!(!p.animating(), "something moves for ever after {keys:?}");
        for _ in 0..20 {
            assert!(p.render().is_none(), "it draws at rest, after {keys:?}");
            std::thread::sleep(Duration::from_millis(16));
        }
    }
}

/// What is chosen is marked in the first frame after a press; without motion there is no other frame.
#[test]
fn a_step_is_there_at_once() {
    for reduced in [true, false] {
        let motion = GuideMotion {
            scale: 1.0,
            reduced,
        };
        let d = data("Halo Infinite", None, true, motion);
        std::thread::spawn(move || {
            let mut p = guide(640, 360, d);
            p.levels(all(), false);
            p.cards(going_on(None));
            press(&mut p, "down up");
            let tmp = tempfile::tempdir().unwrap();
            let picture = |p: &Preview| {
                let f = tmp.path().join("now.png");
                p.save_rgba(&f).unwrap();
                image::open(&f).unwrap().to_rgba8()
            };
            for k in ["down", "down", "up", "rt", "lt"] {
                let was = picture(&p);
                p.key(match k {
                    "rt" => "right-trigger",
                    "lt" => "left-trigger",
                    k => k,
                });
                if k.len() == 2 && k != "up" {
                    p.button(if k == "rt" { 0x139 } else { 0x138 });
                }
                assert!(p.render().is_some(), "{k} draws nothing");
                let first = picture(&p);
                assert!(was != first, "{k}: the first frame shows it");
                let more = p.play().len();
                if reduced {
                    assert!(more <= 3, "{k}: {more} more frames without motion");
                    assert!(first == picture(&p), "{k}: the first frame is the last");
                }
            }
        })
        .join()
        .unwrap();
    }
}

/// The pages of the host (controllers, the order of the players) stand in the panel, too, and B in them is the host's.
#[test]
fn a_page_of_the_host_stands_in_the_panel() {
    let mut p = guide(1920, 1080, data("Halo Infinite", None, true, STILL));
    p.settle();
    let keys = p.pad_keys();
    p.page_of(
        OwnPage::Controllers,
        &[(keys[0], "Pad 1", true), (keys[1], "Pad 2", true)],
    );
    p.settle();
    assert_eq!(p.alpha_at(600, 540), 0, "the game beside it");
    let dir = tempfile::tempdir().unwrap();
    let first = seen(&mut p, "page-first", dir.path());
    p.page_row(1);
    let second = seen(&mut p, "page-second", dir.path());
    assert!(first != second, "the row it is on is marked");
}

/// The time of each frame that is drawn until nothing moves any more.
fn frames(p: &mut Preview) -> Vec<Duration> {
    let (mut times, start) = (Vec::new(), Instant::now());
    while start.elapsed() < Duration::from_secs(3) {
        match p.render() {
            Some(d) => times.push(d.time),
            None if !p.animating() => break,
            None => {}
        }
        std::thread::sleep(Duration::from_millis(16));
    }
    times
}

/// It is there at once (the panel, then the ring), goes in movement, and a step is drawn over a few frames.
#[test]
fn it_comes_and_goes_over_several_frames() {
    let mut p = guide(
        1920,
        1080,
        data("Halo Infinite", None, true, GuideMotion::default()),
    );
    p.levels(all(), false);
    p.cards(going_on(None));
    p.settle();
    p.shut();
    let close = frames(&mut p);
    p.reopen();
    let open = frames(&mut p);
    p.key("down");
    let step = frames(&mut p);
    for (what, t) in [("open", &open), ("close", &close), ("a step", &step)] {
        println!(
            "{what}: {} frames, the longest {:?}",
            t.len(),
            t.iter().max().unwrap()
        );
        // (more than one: a test build may need longer for a frame than the whole movement lasts)
        assert!(t.len() > 1, "{what}: {} frames", t.len());
    }
}

/// The questions of the host are drawn over the panel, and it is as it was when they are answered.
#[test]
fn the_questions_stand_over_the_panel() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = guide(1920, 1080, data("Halo Infinite", None, true, STILL));
    p.levels(all(), false);
    p.settle();
    let asks: [(&str, fn(&mut Preview)); 2] = [
        ("quit", |p| p.quit_confirm()),
        ("shut-down", |p| p.power_confirm(PowerAction::Shutdown)),
    ];
    for (w, h) in [(1920, 1080), (1280, 720), (3840, 2160), (2560, 1080)] {
        p.resize(w, h);
        p.settle();
        let bare = seen(&mut p, &format!("bare-{w}x{h}"), dir.path());
        for (name, ask) in asks {
            ask(&mut p);
            p.settle();
            let asked = seen(&mut p, &format!("{name}-{w}x{h}"), dir.path());
            assert!(bare != asked, "{name} is drawn at {w}x{h}");
            p.ui_ask_off();
            p.settle();
            assert!(
                bare == seen(&mut p, "after", dir.path()),
                "after {name} at {w}x{h}"
            );
        }
    }
}

/// The bar of the browser is drawn by the theme, too, and rests like the panel.
#[test]
fn the_bar_of_the_browser_is_drawn() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("browser.json");
    let tab = link::Tab {
        id: 11,
        title: "A page".into(),
        url: "https://example.com/".into(),
        back: true,
        ..link::Tab::default()
    };
    let state = link::State {
        connected: true,
        tabs: vec![tab],
        active: 11,
        ..link::State::default()
    };
    bar::write_state(&file, &state).unwrap();
    let mut p = guide(1280, 720, data("Halo Infinite", None, true, STILL));
    p.web_bar(&file);
    p.settle();
    let f = seen(&mut p, "browser", dir.path());
    assert!(f.pixels().any(|c| c[3] > 200), "the bar");
    assert!(p.render().is_none(), "it draws at rest");
}
