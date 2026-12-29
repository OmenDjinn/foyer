//! The guide's cursor stays on its row when the rows change under it (a game starts or stops, a
//! controller comes, the last played change their order). One test function: Slint's platform is
//! one per thread.

use lco_core::guide::{GuideContext, GuideSnapshot, RunningFacts, SnapGame};
use lco_core::hot::{GameSound, State};
use lco_overlay::preview::{Preview, PreviewData};
use std::path::Path;

mod common;
use common::rows;

fn games(keys: &[&str]) -> Vec<SnapGame> {
    keys.iter()
        .map(|k| SnapGame {
            id: k.to_string(),
            uuid: k.to_string(),
            name: format!("Game {k}"),
            thumbnail: None,
            cover: None,
        })
        .collect()
}

/// The data of the overlay: a game running or not, `pads` pads, these favourites and recent games.
fn data(running: bool, pads: usize, favourites: &[&str], recent: &[&str]) -> PreviewData {
    let snap = GuideSnapshot {
        version: lco_core::guide::FORMAT_VERSION,
        profile_name: "Sam".into(),
        user_rows: rows(&[
            ("nav.news", "News"),
            ("nav.search", "Search"),
            ("nav.home", "Home"),
        ]),
        settings_rows: rows(&[("nav.settings", "Settings")]),
        favourites: games(favourites),
        recent: games(recent),
        running: running.then(|| RunningFacts {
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
        game: running.then(|| ("Halo Infinite".to_string(), true)),
        snapshot: Some(snap),
        pads,
        family: "xbox".into(),
    }
}

/// Every check is made, and the ones that failed are told at the end (each is a scenario).
macro_rules! check {
    ($got:expr, $want:expr, $what:expr) => {
        let got = $got;
        let want = $want;
        if got != want {
            FAILED.with(|f| {
                f.borrow_mut()
                    .push(format!("{}: got {got:?}, wanted {want:?}", $what))
            });
        }
    };
}

thread_local! {
    static FAILED: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

const SHELF: [&str; 6] = ["a", "b", "c", "d", "e", "f"];

/// Every row id of a tab, found by walking the cursor down it.
fn walk(p: &mut Preview, tab: i32) -> Vec<String> {
    p.open_on(tab, 0);
    p.settle();
    let mut ids = vec![p.cursor().1];
    for _ in 0..40 {
        p.key("down");
        p.settle();
        let id = p.cursor().1;
        // the bar wraps round at the end
        if ids.contains(&id) {
            break;
        }
        ids.push(id);
    }
    ids
}

/// The cursor on the row `id` of `tab`.
fn goto(p: &mut Preview, tab: i32, id: &str) {
    let all = walk(p, tab);
    let at = all
        .iter()
        .position(|i| i == id)
        .unwrap_or_else(|| panic!("no row {id} in tab {tab}: {all:?}"));
    p.open_on(tab, at as i32);
    p.settle();
    check!(
        p.cursor(),
        (tab, id.to_string()),
        "the cursor starts on {id}"
    );
}

#[test]
fn the_cursor_stays_on_its_row() {
    let style = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../nxe/nxe/overlay/overlay.slint");
    let mut p = Preview::new(&style, 1920, 1080, data(false, 0, &SHELF[..3], &SHELF))
        .expect("the guide compiles");
    let sounds = p.count_sounds();
    p.settle();

    // ---- a game starts: Return to game and Quit game come in at the top of the user tab
    let before = walk(&mut p, 2);
    println!("user tab without a game: {before:?}");
    goto(&mut p, 2, "nav.news");
    p.reload(data(true, 0, &SHELF[..3], &SHELF));
    p.settle();
    let after = walk(&mut p, 2);
    println!("user tab with a game:    {after:?}");
    assert!(after.len() > before.len(), "the game adds rows");
    goto(&mut p, 2, "nav.news");
    p.reload(data(false, 0, &SHELF[..3], &SHELF));
    p.settle();
    // (the cursor was on News with the game; it must be on it without)
    check!(
        p.cursor(),
        (2, "nav.news".to_string()),
        "a game stops: the cursor stays on News"
    );

    p.reload(data(true, 0, &SHELF[..3], &SHELF));
    p.settle();
    goto(&mut p, 2, "nav.news");
    let sounds_at = sounds.get();
    p.reload(data(false, 0, &SHELF[..3], &SHELF));
    p.settle();
    check!(sounds.get(), sounds_at, "a change of rows makes no sound");

    // ---- the game starts with the cursor on News
    p.reload(data(false, 0, &SHELF[..3], &SHELF));
    p.settle();
    goto(&mut p, 2, "nav.news");
    p.reload(data(true, 0, &SHELF[..3], &SHELF));
    p.settle();
    check!(
        p.cursor(),
        (2, "nav.news".to_string()),
        "a game starts: the cursor stays on News"
    );

    // ---- the game stops with the cursor on Quit game: its place is kept, inside the new rows
    p.reload(data(true, 0, &SHELF[..3], &SHELF));
    p.settle();
    let with = walk(&mut p, 2);
    let quit = with
        .iter()
        .position(|i| i == "nav.quit-game")
        .expect("Quit game is a row over a game");
    goto(&mut p, 2, "nav.quit-game");
    p.reload(data(false, 0, &SHELF[..3], &SHELF));
    p.settle();
    let (tab, id) = p.cursor();
    let without = walk(&mut p, 2);
    assert_eq!(tab, 2);
    check!(
        id,
        without[quit.min(without.len() - 1)].clone(),
        "Quit game is gone: the old place, clamped into the rows"
    );

    // ---- the Controllers row comes and goes (1.27: one row on the player's tab, after the others)
    let plain = [
        ("nav.home", "Home"),
        ("nav.news", "News"),
        ("nav.settings", "Settings"),
    ];
    let with_pads = [
        ("nav.home", "Home"),
        ("nav.news", "News"),
        ("nav.controllers", "Controllers"),
        ("nav.settings", "Settings"),
    ];
    p.set_main(&with_pads);
    p.settle();
    println!("player tab: {:?}", walk(&mut p, 2));
    println!("system tab: {:?}", walk(&mut p, 3));
    // the row the cursor stands on goes: the old place, in range
    goto(&mut p, 2, "nav.controllers");
    let at = walk(&mut p, 2)
        .iter()
        .position(|i| i == "nav.controllers")
        .unwrap();
    p.open_on(2, at as i32);
    p.settle();
    p.set_main(&plain);
    p.settle();
    let (tab, id) = p.cursor();
    check!(tab, 2, "Controllers goes: the player's tab stays in front");
    let rest = walk(&mut p, 2);
    p.open_on(2, at as i32);
    p.settle();
    check!(
        p.cursor().1,
        rest[at.min(rest.len() - 1)].clone(),
        "Controllers goes: the old place, in range"
    );
    let _ = id;
    // Settings is the first row of the System tab, whatever comes to the other tabs
    p.set_main(&plain);
    p.settle();
    goto(&mut p, 3, "nav.settings");
    p.set_main(&with_pads);
    p.settle();
    check!(
        p.cursor(),
        (3, "nav.settings".to_string()),
        "pads come: the cursor of System stays on Settings"
    );

    // ---- the places of the tabs that are not in front
    p.reload(data(false, 0, &SHELF[..3], &SHELF));
    p.settle();
    goto(&mut p, 2, "nav.search");
    p.key("right"); // to System
    p.settle();
    assert_eq!(p.cursor().0, 3);
    p.reload(data(true, 0, &SHELF[..3], &SHELF)); // the user tab's rows move down by two
    p.settle();
    p.key("left");
    p.settle();
    check!(
        p.cursor(),
        (2, "nav.search".to_string()),
        "the tab left behind keeps its row"
    );
    // while the tab turns
    p.reload(data(false, 0, &SHELF[..3], &SHELF));
    p.settle();
    p.key("right");
    p.reload(data(true, 0, &SHELF[..3], &SHELF)); // before the first frame of the turn
    p.settle();
    p.key("left");
    p.settle();
    check!(
        p.cursor(),
        (2, "nav.search".to_string()),
        "the row is kept when the rows change in the turn"
    );
    p.key("right");
    p.key("left"); // two keys in a turn
    p.reload(data(false, 0, &SHELF[..3], &SHELF));
    p.settle();
    check!(
        p.cursor(),
        (2, "nav.search".to_string()),
        "the row is kept when the rows change between two keys"
    );

    // ---- the last played change their order (Games tab), and the favourites
    p.reload(data(false, 0, &SHELF[..3], &SHELF));
    p.settle();
    goto(&mut p, 1, "d");
    p.reload(data(false, 0, &SHELF[..3], &["d", "a", "b", "c", "e", "f"]));
    p.settle();
    check!(
        p.cursor(),
        (1, "d".to_string()),
        "the game played last goes first: the cursor goes with it"
    );
    p.reload(data(false, 0, &SHELF[..3], &["e", "d", "a", "b", "c"]));
    p.settle();
    check!(
        p.cursor(),
        (1, "d".to_string()),
        "another game in front: the cursor stays on its game"
    );
    p.reload(data(false, 0, &SHELF[..3], &["e", "a", "b", "c"]));
    p.settle();
    check!(
        p.cursor(),
        (1, "a".to_string()),
        "the game is gone: the old place (1), in range"
    );
    p.reload(data(false, 0, &SHELF[..4], &SHELF));
    p.settle();
    goto(&mut p, 0, "c");
    p.reload(data(false, 0, &["b", "c", "d"], &SHELF));
    p.settle();
    check!(
        p.cursor(),
        (0, "c".to_string()),
        "a favourite is taken away before it"
    );
    p.reload(data(false, 0, &["b", "d"], &SHELF));
    p.settle();
    check!(
        p.cursor(),
        (0, "d".to_string()),
        "the favourite is gone: its place (1), in range"
    );
    p.reload(data(false, 0, &[], &SHELF));
    p.settle();
    p.reload(data(false, 0, &["x", "y", "b"], &SHELF));
    p.settle();
    // the System tab
    goto(&mut p, 3, "power.menu");
    p.reload(data(true, 0, &["x"], &SHELF));
    p.settle();
    check!(
        p.cursor(),
        (3, "power.menu".to_string()),
        "the system tab keeps its row"
    );

    // ---- the card of the game goes with its game while the bar is on it: the bar is back on the row it came from
    let state = State {
        game: GameSound::Level(70), // what its menu has
        ..State::default()
    };
    p.levels(state, false);
    p.open_on(2, 0);
    p.settle();
    let rows = walk(&mut p, 2);
    assert_eq!(rows.last().map(String::as_str), Some("hot.card"));
    p.open_on(2, rows.len() as i32 - 2);
    p.settle();
    p.key("down");
    p.settle();
    check!(p.cursor(), (2, "hot.card".to_string()), "down to the card");
    p.reload(data(false, 0, &["x"], &SHELF));
    p.settle();
    check!(
        p.cursor(),
        (2, rows[rows.len() - 2].clone()),
        "the game stops with the bar on its card"
    );

    let failed = FAILED.with(|f| f.borrow().clone());
    assert!(
        failed.is_empty(),
        "the cursor left its row:\n{}",
        failed.join("\n")
    );
}

/// The console's flavour (Quick launch row), the long lists and the keys in a tab turn: the cursor and the keys on
/// the lists the host sorted (`GuideMenu`, 1.21).
#[test]
fn the_cursor_on_the_hosts_lists() {
    let style = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../nxe/nxe/overlay/overlay.slint");
    let many: Vec<String> = (0..130).map(|i| format!("f{i}")).collect();
    let refs: Vec<&str> = many.iter().map(|s| s.as_str()).collect();
    let mut p = Preview::new(&style, 1920, 1080, data(false, 0, &refs, &SHELF))
        .expect("the guide compiles");
    p.settle();

    // ---- the console's guide: Quick launch follows Home, and the cursor stays on it when a game starts and stops
    p.set_overlay(false);
    p.reload(data(false, 0, &refs, &SHELF));
    p.settle();
    let ids = walk(&mut p, 2);
    check!(
        ids.iter().position(|i| i == "quick"),
        ids.iter().position(|i| i == "nav.home").map(|h| h + 1),
        "Quick launch stands under Home (console)"
    );
    goto(&mut p, 2, "quick");
    p.reload(data(true, 0, &refs, &SHELF));
    p.settle();
    check!(
        p.cursor(),
        (2, "quick".to_string()),
        "a game starts: the cursor stays on Quick launch"
    );
    p.reload(data(false, 0, &refs, &SHELF));
    p.settle();
    check!(
        p.cursor(),
        (2, "quick".to_string()),
        "the game stops: the cursor stays on Quick launch"
    );
    p.set_overlay(true);
    p.reload(data(false, 0, &refs, &SHELF));
    p.settle();
    check!(
        walk(&mut p, 2).iter().any(|i| i == "quick"),
        false,
        "no Quick launch over a game"
    );
    p.set_overlay(false);
    p.reload(data(false, 0, &refs, &SHELF));
    p.settle();

    // ---- 130 favourites: the cursor on row 126 follows its game, past the 128th it keeps its number
    let mut more = vec!["zz"];
    more.extend(refs.iter());
    p.open_on(0, 126);
    p.settle();
    check!(p.cursor(), (0, "f126".to_string()), "row 126 is f126");
    p.reload(data(false, 0, &more, &SHELF));
    p.settle();
    check!(
        p.cursor(),
        (0, "f126".to_string()),
        "a favourite comes first: the cursor goes with f126"
    );
    p.reload(data(false, 0, &refs, &SHELF));
    p.settle();
    p.open_on(0, 129);
    p.settle();
    check!(p.cursor(), (0, "f129".to_string()), "row 129 is f129");
    p.reload(data(false, 0, &more, &SHELF));
    p.settle();
    check!(
        p.cursor(),
        (0, "f128".to_string()),
        "past the 128th the cursor keeps its number"
    );
    p.reload(data(false, 0, &refs, &SHELF));
    p.settle();

    // ---- A in the turn of a tab acts on the tab the keys belong to
    p.open_on(0, 1);
    p.settle();
    p.take_events();
    p.key("right");
    p.key("activate");
    p.settle();
    check!(
        p.take_events(),
        vec!["CloseLayer".to_string(), "OpenGame(\"a\")".to_string()],
        "A in the turn opens the row of the tab turned to"
    );

    // ---- a tab with no rows is filled again
    p.reload(data(false, 0, &refs, &[]));
    p.settle();
    p.open_on(1, 0);
    p.settle();
    p.reload(data(false, 0, &refs, &SHELF));
    p.settle();
    check!(
        p.cursor(),
        (1, "a".to_string()),
        "the empty tab is refilled: the cursor is on its first row"
    );

    let failed = FAILED.with(|f| f.borrow().clone());
    assert!(
        failed.is_empty(),
        "the cursor left its row:\n{}",
        failed.join("\n")
    );
}
