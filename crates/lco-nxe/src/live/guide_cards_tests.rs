use super::*;
use crate::live::own_theme_tests::{Rig, games, rig};

fn list(v: &Value) -> Vec<Value> {
    match v {
        Value::Model(m) => slint::Model::iter(m).collect(),
        _ => vec![],
    }
}
fn words(l: &[Value], k: &str) -> Vec<String> {
    l.iter().map(|c| text(&field(c, k))).collect()
}

#[test]
fn a_news_item_becomes_the_words_of_a_card() {
    let i = news::Item {
        key: "g1".into(),
        title: "Patch 1.2".into(),
        text: "Fixes".into(),
        at: sources::now() - 3600,
        source: "Update".into(),
        ..Default::default()
    };
    let f = fact(&i, None);
    assert_eq!((f.flag.as_str(), f.title.as_str()), ("NEW", "Patch 1.2"));
    assert!(f.byline.ends_with("Update"), "{}", f.byline);
    // an old one is only news
    let old = news::Item { at: 100, ..i };
    assert_eq!(fact(&old, None).flag, "");
}

/// The library of the test, and its second game running.
fn playing(theme: bool) -> Rig {
    let r = rig(theme);
    *r.live.rows.borrow_mut() = games();
    r.live.remake();
    let since = Instant::now() - Duration::from_secs(60 * 72);
    r.live.trial_games.borrow_mut().push(("2".into(), since));
    r.live.games_changed();
    r
}
fn cards(r: &Rig) -> Vec<Value> {
    list(&r.get("GuideMenu", "cards"))
}

#[test]
fn only_a_theme_that_asks_gets_cards() {
    let r = playing(false);
    assert!(!r.live.cards_on());
    r.live.open_layer("main-menu", "");
    assert!(cards(&r).is_empty());
}

#[test]
fn the_guide_of_the_console_shows_what_there_is_to_tell() {
    let r = playing(true);
    let l = &r.live;
    // nothing is made while no guide is up
    l.cards_moved();
    assert!(l.cards_on() && cards(&r).is_empty());
    l.open_layer("main-menu", "");
    let c = cards(&r);
    // the game that runs, then the one played last (never the first again)
    assert_eq!(words(&c, "id"), ["playing", "game:4"]);
    assert_eq!(words(&c, "title"), ["Bravo", "Delta"]);
    assert_eq!(text(&field(&c[0], "line")), "Playing for 1 h 12 min");
    assert_eq!(num(&field(&c[0], "progress")), -1.0);
    assert_eq!(
        words(&list(&field(&c[0], "rows")), "id"),
        ["nav.resume", gc::OPEN_GAME, "nav.quit-game"]
    );
    assert_eq!(text(&field(&c[1], "action")), gc::OPEN_GAME);
    // and everybody else who asks how long it runs
    let first = r.get("Session", "primary");
    assert_eq!(text(&field(&first, "uptime-text")), "1 h 12 min");
    // the news of another game stay out, its own come in before the games
    let one = |k: &str| {
        vec![NewsFact {
            key: k.into(),
            title: format!("News {k}"),
            ..Default::default()
        }]
    };
    l.cards_news("4".into(), one("a"));
    assert_eq!(cards(&r).len(), 2);
    l.cards_news("2".into(), one("b"));
    assert_eq!(words(&cards(&r), "title"), ["Bravo", "News b", "Delta"]);
}

#[test]
fn with_two_running_a_guide_of_cards_means_the_newest_everywhere() {
    let r = playing(true);
    let l = &r.live;
    l.trial_games
        .borrow_mut()
        .push(("4".into(), Instant::now()));
    l.games_changed();
    l.open_layer("main-menu", "");
    let c = cards(&r);
    assert_eq!(text(&field(&c[0], "title")), "Delta");
    assert_eq!(text(&field(&r.get("Session", "primary"), "name")), "Delta");
}

#[test]
fn the_guide_that_is_up_follows_what_starts_and_ends() {
    let r = playing(true);
    let l = &r.live;
    let told = |name: &str| {
        assert_eq!(text(&field(&cards(&r)[0], "title")), name);
        assert_eq!(text(&field(&r.get("Session", "primary"), "name")), name);
    };
    l.open_layer("main-menu", "");
    told("Bravo");
    let one = ("4".to_string(), Instant::now());
    l.trial_games.borrow_mut().push(one);
    l.games_changed();
    told("Delta");
    l.trial_games.borrow_mut().pop();
    l.games_changed();
    told("Bravo");
}

#[test]
fn a_card_leads_to_the_page_of_its_game_and_to_the_downloads() {
    let r = playing(true);
    let l = &r.live;
    l.invoke(gc::OPEN_GAME, "");
    assert_eq!(l.top().route, "home", "no game, no page");
    l.invoke(gc::OPEN_GAME, "4");
    assert_eq!((l.top().route, l.top().params), ("game".into(), "4".into()));
    // a notice may be about a game that was removed since: no page of another one comes for it
    l.invoke(gc::OPEN_GAME, "99");
    assert_eq!((l.top().route, l.top().params), ("game".into(), "4".into()));
    let said = list(&r.get("Toasts", "items")).pop().unwrap();
    assert_eq!(text(&field(&said, "text")), "That game was not found.");
    l.invoke(gc::OPEN_DOWNLOADS, "");
    let t = l.top();
    assert_eq!((t.route.as_str(), t.page.as_str()), ("home", "downloads"));
}

#[test]
fn an_opened_card_has_the_wide_picture_of_its_game() {
    let r = rig(true);
    let l = &r.live;
    // in a folder of this test: the default one is the user's
    let made = Store::new(r.path("made"));
    assert!(l.guide_cards.store.set(made.clone()).is_ok());
    // and without the covers of the library this computer has
    l.overlay_library(&[]);
    *l.rows.borrow_mut() = games();
    let (id, slug) = {
        let g = l.rows.borrow();
        let g = g.iter().find(|g| g.key == "2").unwrap();
        (g.id, g.slug.clone())
    };
    let hero = r
        .path("themes/theme/heroes")
        .join(format!("{id}-{slug}.jpg"));
    std::fs::create_dir_all(hero.parent().unwrap()).unwrap();
    image::RgbImage::new(900, 200).save(&hero).unwrap();
    l.remake();
    l.trial_games
        .borrow_mut()
        .push(("2".into(), Instant::now()));
    l.games_changed();
    l.open_layer("main-menu", "");
    assert_eq!(l.game_files("2"), (None, Some(hero.clone())));
    // it is made beside the window, as large as this one draws it (1280 x 720 of 1920 x 1080)
    let shape = Shape::Fill(200, 100);
    let has = |i: usize| field(&cards(&r)[i], "has-wide") == b(true);
    let end = Instant::now() + Duration::from_secs(20);
    while made.there(&hero, shape).is_none() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(5));
    }
    l.cards_put();
    assert!(has(0));
    let Value::Image(i) = field(&cards(&r)[0], "wide") else {
        panic!("no picture")
    };
    assert_eq!((i.size().width, i.size().height), (200, 100));
    // the card of another game does not open, so it has none
    assert_eq!(cards(&r).len(), 2);
    assert!(!has(1));
}

/// Waits for the worker that makes the picture of `src`.
fn wait_for(made: &Store, src: &Path, shape: Shape) -> PathBuf {
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        match made.there(src, shape) {
            Some(p) => return p,
            None => assert!(Instant::now() < end, "it is never made"),
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_picture_is_made_again_when_its_source_changed_and_when_it_was_put_away() {
    let r = rig(true);
    let l = &r.live;
    let made = Store::new(r.path("made"));
    assert!(l.guide_cards.store.set(made.clone()).is_ok());
    let (src, shape) = (r.path("art.png"), Shape::Fill(20, 10));
    let art = |w: u32| image::RgbImage::new(w, 30).save(&src).unwrap();
    art(60);
    assert!(l.made_picture(&src, shape).is_none());
    let first = wait_for(&made, &src, shape);
    // another picture under the same name
    art(900);
    assert!(l.made_picture(&src, shape).is_none());
    let second = wait_for(&made, &src, shape);
    assert_ne!(first, second);
    // the store had no room for it any more
    l.cards_made(std::slice::from_ref(&second));
    assert!(l.made_picture(&src, shape).is_some());
    std::fs::remove_file(&second).unwrap();
    assert!(l.made_picture(&src, shape).is_none());
    assert_eq!(wait_for(&made, &src, shape), second);
    // what is no picture is tried once
    std::fs::write(&src, "no picture").unwrap();
    assert!(l.made_picture(&src, shape).is_none());
    let place = made.place(&src, shape).unwrap();
    assert!(l.guide_cards.asked.borrow().contains(&place));
}

/// A game of Steam that is on no shelf of the console has its card's picture from Steam's own files.
#[test]
fn the_card_of_a_game_that_is_only_steams_has_a_picture() {
    let r = rig(true);
    let l = &r.live;
    let made = Store::new(r.path("made"));
    assert!(l.guide_cards.store.set(made.clone()).is_ok());
    let src = r.path("library_600x900.png");
    image::RgbImage::new(60, 90).save(&src).unwrap();
    let card = Card {
        kind: gc::PLAYING.into(),
        key: "steam-only".into(),
        picture: Some(src.clone()),
        ..Card::default()
    };
    l.card_value(&card);
    wait_for(&made, &src, Shape::of(l.guide_sizes().card));
    assert_eq!(field(&l.card_value(&card), "has-picture"), b(true));
}

/// The `[overlay.pictures]` line of a theme with a card at the guide's foot.
const FOOT: &str = "[overlay.pictures]\nfoot = [205, 96]";

fn foot(r: &Rig, member: &str) -> String {
    text(&field(&r.get("GuideMenu", "foot"), member))
}

#[test]
fn only_a_theme_that_names_the_size_gets_a_foot_card() {
    let r = playing(true);
    r.live.open_layer("main-menu", "");
    assert_eq!(foot(&r, "id"), "");
}

#[test]
fn the_foot_card_names_the_game_that_runs_else_the_one_played_last() {
    let r = crate::live::own_theme_tests::rig_with(true, FOOT);
    let l = &r.live;
    *l.rows.borrow_mut() = games();
    l.remake();
    let _ = l
        .guide_cards
        .store
        .set(Store::new(l.squares_dir.join("made")));
    l.open_layer("main-menu", "");
    assert_eq!(
        ["id", "head", "title"].map(|k| foot(&r, k)),
        ["game", "Last played", "Delta"]
    );
    let since = Instant::now() - Duration::from_secs(60 * 72);
    l.trial_games.borrow_mut().push(("2".into(), since));
    l.foot_put();
    assert_eq!(
        ["id", "head", "title", "line", "text", "action"].map(|k| foot(&r, k)),
        [
            "playing",
            "Playing now",
            "Bravo",
            "Playing for 1 h 12 min",
            "",
            ""
        ]
    );
    assert!(list(&field(&r.get("GuideMenu", "foot"), "rows")).is_empty());

    // no wide picture: a square one as high as the wide one would be, once it is made
    let row = games().remove(1);
    let name = format!("{}-{}.jpg", row.id, row.slug);
    std::fs::create_dir_all(&l.squares_dir).unwrap();
    let file = l.squares_dir.join(name);
    image::RgbImage::new(300, 450).save(&file).unwrap();
    let high = l.guide_sizes().foot.unwrap().1;
    let made = l.card_store().make(&file, Shape::Fill(high, high));
    assert!(made.is_some());
    l.foot_put();
    let card = r.get("GuideMenu", "foot");
    assert_eq!(field(&card, "has-picture"), b(true));
    assert_eq!(field(&card, "has-wide"), b(false));
    let Value::Image(i) = field(&card, "picture") else {
        panic!("no picture");
    };
    assert_eq!((i.size().width, i.size().height), (high, high));
    // an app of the console, or nothing at all: the card goes
    l.trial_games.borrow_mut().clear();
    l.rows.borrow_mut().clear();
    l.foot_put();
    assert_eq!(foot(&r, "id"), "");
}
