//! `Library.side`: when it follows the selection, and which picture it gets. The test theme is golden-api139, which has no
//! `Library.side`, so what was given to it is read where it is kept (`side.shown`).

use super::*;
use crate::live::own_theme_tests::{Rig, games, picture, rig_with};

/// A list of four games, open; the theme draws the column.
fn list(more: &str) -> Rig {
    let r = rig_with(true, more);
    let l = &r.live;
    *l.rows.borrow_mut() = games();
    l.remake();
    l.stack.borrow_mut().push(Place {
        route: "collection".into(),
        ..Default::default()
    });
    r
}
const SIDE: &str = "[pictures]\nside = [366, 171]";

fn key(r: &Rig) -> String {
    r.live.side.shown.borrow().key.clone()
}

#[test]
fn it_is_at_once_when_nothing_stood_there_and_else_when_the_selection_rests() {
    let r = list(SIDE);
    let l = &r.live;
    l.choose("1");
    assert_eq!(key(&r), "1");
    l.choose("2");
    assert_eq!(key(&r), "1", "a step is not followed before it rests");
    l.side_rested();
    assert_eq!(key(&r), "2");
    // a held key: the game that is no longer in front goes, its words stay for the theme to fade, and the next one comes
    // only with the rest
    l.choose("3");
    l.side_stale();
    assert_eq!(key(&r), "");
    assert_eq!(l.side.shown.borrow().name, "Bravo");
    l.choose("4");
    assert_eq!(key(&r), "");
    l.side_rested();
    assert_eq!(key(&r), "4");
    assert_eq!(l.side.shown.borrow().name, "Delta");
    // a page that opens does not wait
    l.choose("1");
    l.side_look(true);
    assert_eq!(key(&r), "1");
}

#[test]
fn a_heading_and_a_theme_without_the_column_have_none() {
    let r = list(SIDE);
    let l = &r.live;
    l.choose("1");
    *l.row_lens.borrow_mut() = vec![4];
    l.select_row(0);
    l.side_rested();
    assert_eq!(key(&r), "");

    let r = list("");
    r.live.choose("1");
    assert_eq!(key(&r), "");
}

/// The guide opens a game that is not in the list, and B goes back to it.
#[test]
fn a_list_that_comes_back_has_its_own_game_in_front() {
    let r = list(SIDE);
    let l = &r.live;
    l.rows.borrow_mut()[3].hidden = true;
    l.remake();
    l.choose("2");
    l.go("game", "4", "");
    assert_eq!(*l.selected.borrow(), "4");
    l.back();
    assert_eq!(l.top().route, "collection");
    assert_eq!(*l.selected.borrow(), "2");
    assert_eq!(key(&r), "2");
    // one that is in it is in front then
    l.go("game", "3", "");
    l.back();
    assert_eq!(*l.selected.borrow(), "3");
    assert_eq!(key(&r), "3");
}

#[test]
fn the_facts_are_there_with_it() {
    let r = list(SIDE);
    r.live.choose("1");
    let shown = r.live.side.shown.borrow().clone();
    assert_eq!(shown.name, "Alpha");
    assert_eq!(shown.facts[0].0, "last-played");
    assert_eq!(shown.facts[0].2, "Never");
    r.live
        .side_known("1".into(), Some("A game.".into()), Some("58.3 GB".into()));
    let shown = r.live.side.shown.borrow().clone();
    assert_eq!(shown.about, "A game.");
    assert_eq!(shown.facts.last().map(|f| f.2.as_str()), Some("58.3 GB"));
}

/// What the worker does with one file, done here.
fn cut(r: &Rig, src: &Path, how: How) {
    let store = Store::new(r.live.side.wides.join("side"));
    r.live.side_made(src.into(), how, make(&store, src, how));
}

#[test]
fn a_wide_cover_is_cut_to_the_size_the_theme_draws_it_at() {
    let r = list(SIDE);
    let l = &r.live;
    let (w, h) = l.side_size().unwrap();
    let (slug, mark) = {
        let rows = l.rows.borrow();
        (rows[0].slug.clone(), rows[0].banner.mark.clone())
    };
    // the name the program gives it
    let file = l.side.wides.join(format!("1-{slug}-{mark}.jpg"));
    picture(&file, 920, 430);
    assert_eq!(
        lco_media::heroes::cover_file(&l.side.wides, 1, &slug, &mark).as_ref(),
        Some(&file)
    );
    l.choose("1");
    assert_eq!(l.side.shown.borrow().kind, "", "on the disk, not cut yet");
    cut(&r, &file, How::Cut(w, h));
    let shown = l.side.shown.borrow().clone();
    assert_eq!(shown.kind, "wide");
    let size = shown.picture.unwrap().size();
    assert_eq!((size.width, size.height), (w, h));
    // the page goes: nothing is held
    l.stack.borrow_mut().pop();
    l.side_left();
    assert_eq!(key(&r), "");
    assert!(l.side.cuts.borrow().is_empty());
}

#[test]
fn a_run_waits_longer_than_a_held_key_repeats() {
    let r = list(SIDE);
    let l = &r.live;
    l.choose("1");
    l.choose("2");
    assert_eq!(l.side.rest.interval(), REST, "one step");
    l.choose("3");
    assert_eq!(l.side.rest.interval(), RUN_REST, "the next right after it");
    let nxe = concat!(env!("CARGO_MANIFEST_DIR"), "/../../nxe/nxe/theme.toml");
    let nxe: toml::Table = std::fs::read_to_string(nxe).unwrap().parse().unwrap();
    let repeat = nxe["input"]["repeat_ms"].as_integer().unwrap() as u128;
    assert!(repeat < RUN.as_millis() && repeat < RUN_REST.as_millis());
}
