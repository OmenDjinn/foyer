//! The upright cover follows the game in front. SPDX-License-Identifier: GPL-3.0-only
use super::super::own_theme_tests::{Rig, games, rig, rig_with};
use super::*;

const FRONT: &str = "[pictures]\nfront = [242, 363]\n";

/// A console with four games, the row of those played last in front (Delta, 4, then Bravo, 2, and one more). `front`: the theme has a place for the cover.
fn home(front: bool) -> Rig {
    let r = if front {
        rig_with(true, FRONT)
    } else {
        rig(true)
    };
    let l = &r.live;
    *l.rows.borrow_mut() = games();
    l.remake();
    l.channels();
    let Value::Model(all) = r.get("Channels", "list") else {
        panic!("no channels")
    };
    let at = all.iter().position(|c| text(&field(&c, "id")) == "recent");
    l.select(at.expect("the row of games") as i64, 0);
    l.hero_look();
    r
}
fn cover(w: u32) -> Said {
    Said::Picture(slint::SharedPixelBuffer::new(w, 30))
}
/// whose it is, whether there is one, and how wide
fn shown(r: &Rig) -> (String, bool, u32) {
    let wide = match r.get("Scenery", "cover") {
        Value::Image(i) => i.size().width,
        _ => 0,
    };
    let there = r.get("Scenery", "has-cover") == b(true);
    (text(&r.get("Scenery", "cover-key")), there, wide)
}

#[test]
fn it_is_of_the_game_in_front() {
    let r = home(true);
    let l = &r.live;
    let ids: Vec<i64> = {
        let (_, it, _) = l.front_row().unwrap();
        (0..it.row_count())
            .filter_map(|i| Live::hero_of(&it, i))
            .collect()
    };
    assert_eq!(ids[..2], [4, 2]);
    // nothing is said before it is known
    assert_eq!((l.front_cover.id.get(), shown(&r).0), (4, String::new()));
    l.front_said(4, cover(20));
    assert_eq!(shown(&r), ("game:4".into(), true, 20));
    // that of a neighbour waits for its turn, and is there at once then
    l.front_said(2, cover(21));
    assert_eq!(shown(&r).0, "game:4");
    l.front(1);
    assert_eq!(shown(&r), ("game:2".into(), true, 21));
    l.front(0);
    assert_eq!(shown(&r), ("game:4".into(), true, 20));
    // a better one of the same game
    l.front_said(4, cover(24));
    assert_eq!(shown(&r), ("game:4".into(), true, 24));
    // the user chose another one: the one before stays until it is there
    l.front_forget(4);
    assert_eq!(shown(&r), ("game:4".into(), true, 24));
    l.front(1);
    l.front(0);
    assert_eq!(shown(&r).0, "game:2", "the old one is not shown again");
    l.front_said(4, cover(25));
    assert_eq!(shown(&r), ("game:4".into(), true, 25));
}

#[test]
fn a_game_without_one_says_so() {
    let r = home(true);
    let l = &r.live;
    l.front_said(4, cover(20));
    l.front_said(2, Said::Nothing);
    l.front(1);
    let (key, there, _) = shown(&r);
    assert_eq!((key.as_str(), there), ("game:2", false));
    // it has one now
    l.front_said(2, cover(22));
    assert_eq!(shown(&r), ("game:2".into(), true, 22));
}

/// The page of a game has the cover of that game; any other page leaves the last one as it is, and so does what is no game.
#[test]
fn the_page_of_a_game_has_it_too() {
    let r = home(true);
    let l = &r.live;
    l.front_said(4, cover(20));
    l.go("game", "2", "");
    assert_eq!(l.front_cover.id.get(), 2);
    l.front_said(2, cover(21));
    assert_eq!(shown(&r).0, "game:2");
    l.go("library", "", "");
    assert_eq!((l.front_cover.id.get(), shown(&r).0), (2, "game:2".into()));
    l.back();
    l.back();
    assert_eq!((l.front_cover.id.get(), shown(&r).0), (4, "game:4".into()));
    // the channel of the tiles
    let Value::Model(all) = r.get("Channels", "list") else {
        panic!("no channels")
    };
    let tiles = all.iter().position(|c| text(&field(&c, "id")) == "board");
    l.select(tiles.unwrap() as i64, 1);
    l.hero_look();
    assert_eq!((l.front_cover.id.get(), shown(&r).0), (0, "game:4".into()));
}

/// It is as high as the theme draws it in this window, and is made anew for another one.
#[test]
fn it_is_made_for_the_window() {
    let r = home(true);
    let l = &r.live;
    assert_eq!(l.front_cover.high.get(), 242);
    l.front_said(4, cover(20));
    l.size(1280.0, 720.0);
    assert_eq!(l.front_cover.kept.borrow().len(), 1);
    l.size(3840.0, 2160.0);
    assert_eq!(l.front_cover.high.get(), 726);
    assert!(l.front_cover.kept.borrow().is_empty());
    assert_eq!(shown(&r).0, "game:4");
    // not all that have been in front are kept; the one that is stays
    l.front_said(4, cover(20));
    for id in 10..30 {
        l.front_said(id, cover(1));
    }
    let kept: Vec<i64> = l.front_cover.kept.borrow().iter().map(|k| k.0).collect();
    assert_eq!(kept, [4, 26, 27, 28, 29]);
    l.front_prune();
    assert_eq!(l.front_cover.kept.borrow().len(), 1);
}

/// A theme that has no place for it is not told of it, and nothing is fetched for it.
#[test]
fn a_theme_without_a_place_for_it_has_none() {
    let r = home(false);
    let l = &r.live;
    assert!(l.front_cover.from.get().is_none());
    l.front(1);
    l.go("game", "2", "");
    assert_eq!((l.front_cover.id.get(), shown(&r).0), (0, String::new()));
    use crate::choose::Covers;
    let shows = |own: bool, more: &str| rig_with(own, more).live.shows_covers();
    let square = "[covers]\nshape = \"square\"\n";
    assert_eq!(shows(true, ""), Covers::Lutris);
    assert_eq!(shows(true, square), Covers::Square);
    assert_eq!(
        shows(true, &format!("{square}{FRONT}")),
        Covers::SquareAndUpright
    );
}
