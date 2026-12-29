//! A game the user hid never shows as one that was played: no list, tile, panel or picture names it, in the console or in the guide
//! over a game. Only while it runs is it there, as what runs. SPDX-License-Identifier: GPL-3.0-only

use super::*;
use crate::live::own_theme_tests::{Rig, games, picture, rig_with};
use lco_core::tracker::RunningGame;

const NAME: &str = "Secret Garden";
const KEY: &str = "9";
/// A theme whose guide has the card of a game at its foot.
const FOOT: &str = "[overlay.pictures]\nfoot = [205, 96]";

/// Every text a value holds.
fn texts(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::String(t) => out.push(t.to_string()),
        Value::Model(m) => m.iter().for_each(|v| texts(&v, out)),
        Value::Struct(x) => x.iter().for_each(|(_, v)| texts(v, out)),
        _ => {}
    }
}

/// The members of the theme API that name the game now, and "the guide's file" when the overlay would be told of it.
fn named(r: &Rig) -> Vec<String> {
    let mut out = vec![];
    for (global, member) in r.members() {
        let mut l = vec![];
        texts(&r.get(&global, &member), &mut l);
        if l.iter().any(|t| t.contains(NAME)) {
            out.push(format!("{global}.{member}"));
        }
    }
    let cards = r.live.cards_told("");
    if cards.iter().any(|c| format!("{c:?}").contains(NAME)) {
        out.push("the guide's cards".into());
    }
    if snapshot(r).to_string().contains(NAME) {
        out.push("the guide's file".into());
    }
    out.sort();
    out
}

/// What the console writes down for the guide over a game.
fn snapshot(r: &Rig) -> serde_json::Value {
    serde_json::to_value(r.live.guide_snapshot()).unwrap()
}

/// Goes through every place that lists games, one after the other, and says where the game was named.
fn everywhere(r: &Rig) -> Vec<String> {
    let l = &r.live;
    let mut out = named(r);
    let mut look = |at: &str| out.extend(named(r).into_iter().map(|m| format!("{at}: {m}")));
    for id in ["all", "recent", "favourites", "cat:Puzzles", "source:linux"] {
        l.open_collection(id);
        look(id);
        l.back();
    }
    for page in ["profile", "collections", "group"] {
        l.go("home", "categories", page);
        look(page);
        l.back();
    }
    l.go("library", "", "");
    look("library");
    l.back();
    l.open_layer("main-menu", "");
    look("guide");
    l.close_layer();
    out
}

/// A guide that is closed keeps what it showed and is filled anew when it opens.
fn guide_anew(l: &Rc<Live>) {
    l.open_layer("main-menu", "");
    l.close_layer();
}

/// `NAME` was played last of all, is a favourite and has the newest capture.
fn rig(hidden: bool) -> Rig {
    let r = rig_with(true, FOOT);
    let l = &r.live;
    let secret = Row {
        name: NAME.into(),
        sort_name: "secret garden".into(),
        last: Some(9_000),
        categories: vec!["Puzzles".into()],
        ..crate::live::unlocks::tests::game(9, 80, true, hidden)
    };
    let mut all = games();
    all[1].categories = vec!["Puzzles".into()];
    all[3].favourite = true;
    all.insert(2, secret);
    *l.rows.borrow_mut() = all;
    let pictures = r.path("Pictures");
    for (i, game) in ["Delta", NAME].into_iter().enumerate() {
        let p = pictures.join(format!("Foyer/{game}/shot.png"));
        picture(&p, 64, 36);
        let f = std::fs::File::options().write(true).open(&p).unwrap();
        f.set_modified(std::time::UNIX_EPOCH + Duration::from_secs(1_000 + i as u64))
            .unwrap();
    }
    let (start, _) = lco_core::share_tab::script::scripted();
    let t = lco_core::share_tab::ShareTab::new(pictures, r.path("Videos"), start)
        .with_dirs(r.path("cache"), r.path("trash"));
    let mut t = l.gallery_wall(t);
    t.peek();
    *l.gallery.tab.borrow_mut() = Some(t);
    l.remake();
    l.channels();
    // the folders are read on a thread
    let end = Instant::now() + Duration::from_secs(20);
    while forms::items_of(&r.get("Gallery", "latest")).is_empty() {
        assert!(Instant::now() < end, "no capture was found");
        std::thread::sleep(Duration::from_millis(5));
        l.gallery_tick();
    }
    r
}

#[test]
fn a_hidden_game_is_never_shown_as_played() {
    let r = rig(true);
    let l = &r.live;
    assert_eq!(everywhere(&r), Vec::<String>::new());
    // what is there: the one before it
    assert_eq!(text(&field(&r.get("Profile", "last"), "name")), "Delta");

    // it is started from Hidden games. (An app runs beside it all the time: nothing is read from the library of this computer.)
    let app = RunningGame {
        uuid: "app:youtube".into(),
        ..Default::default()
    };
    l.trial_games
        .borrow_mut()
        .push((KEY.into(), Instant::now()));
    l.tracked(vec![app.clone()]);
    let now = everywhere(&r);
    assert!(now.contains(&"Session.running".to_string()), "{now:#?}");
    // it is what runs, and in no list of games
    let lists = ["Library.", "Gallery.", "Frames.", "Collections."];
    let leaks: Vec<_> = (now.iter())
        .filter(|m| lists.iter().any(|l| m.contains(l)) || m.contains("the guide's cards"))
        .collect();
    assert!(leaks.is_empty(), "{leaks:#?}");
    // the guide has a card of what runs, and it is on no other
    l.open_layer("main-menu", "");
    let cards = forms::items_of(&r.get("GuideMenu", "cards"));
    let names = |c: &Value| {
        let mut l = vec![];
        texts(c, &mut l);
        l.iter().any(|t| t.contains(NAME))
    };
    let on: Vec<_> = (cards.iter().filter(|c| names(c)))
        .map(|c| text(&field(c, "id")))
        .collect();
    assert_eq!(on, ["playing"]);
    l.close_layer();
    let file = snapshot(&r);
    assert_eq!(file["running"]["name"], NAME);
    for list in ["recent", "favourites"] {
        assert!(!file[list].to_string().contains(NAME), "{list}");
        assert!(!file[list].as_array().unwrap().is_empty(), "{list}");
    }

    // it ends: it was played a moment ago, and nothing says so
    l.trial_games.borrow_mut().clear();
    l.tracked(vec![app]);
    assert!(l.rows.borrow().iter().find(|r| r.key == KEY).unwrap().last > Some(9_000));
    guide_anew(l);
    assert_eq!(everywhere(&r), Vec::<String>::new());
}

/// The same look at a game that is not hidden: were it blind, the test above would say nothing.
#[test]
fn a_game_that_is_not_hidden_is_found_in_all_these_places() {
    let r = rig(false);
    let there = everywhere(&r);
    for place in [
        "Channels.list",
        "Gallery.latest",
        "Library.recent",
        "Profile.last",
        "the guide's cards",
        "the guide's file",
        "recent: Library.games",
        "favourites: Library.games",
        "cat:Puzzles: Library.games",
        "guide: GuideMenu.foot",
    ] {
        assert!(there.iter().any(|m| m == place), "{place} in {there:#?}");
    }
    // it is hidden now: gone from everywhere at once
    let l = &r.live;
    let mut rows = l.rows.borrow_mut();
    rows.iter_mut().find(|r| r.key == KEY).unwrap().hidden = true;
    drop(rows);
    l.remake();
    l.gallery_quiet();
    l.channels();
    guide_anew(l);
    assert_eq!(everywhere(&r), Vec::<String>::new());
}
