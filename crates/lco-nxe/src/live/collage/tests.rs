//! Tests of the collage of covers. SPDX-License-Identifier: GPL-3.0-only
use super::*;

fn part(v: u8) -> Part {
    Part {
        cover: Some(Pic::clone_from_slice(&[v; 4], 1, 1)),
        wide: None,
    }
}
fn key(style: Deck) -> DeckKey {
    DeckKey {
        style,
        k: 2,
        covers: vec![part(1)],
    }
}

#[test]
fn the_same_cover_is_known_and_another_one_is_not() {
    let a = part(1);
    assert!(a == a.clone());
    // as large and of the same colour, but read again
    assert!(a != part(1));
    assert!(
        a != Part {
            cover: None,
            wide: None
        }
    );
}

#[test]
fn a_file_that_was_written_again_is_another_one() {
    let d = std::env::temp_dir().join(format!("lco-nxe-walls-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let p = d.join("a.jpg");
    std::fs::write(&p, b"1").unwrap();
    let a = file(p.clone());
    assert!(a.is_some());
    assert!(a == file(p.clone()));
    std::fs::write(&p, b"22").unwrap();
    assert!(a != file(p.clone()));
    std::fs::remove_dir_all(&d).unwrap();
    assert!(file(p).is_none());
}

#[test]
fn walls_have_numbers_below_zero() {
    let c = Collage::default();
    let a = c.number(Wall::Posters, "RPG");
    let b = c.number(Wall::Pinned, "RPG");
    assert_eq!((a, b), (-1, -2));
    assert_eq!(c.number(Wall::Posters, "RPG"), a);
    assert!(c.wall(b) == Some((Wall::Pinned, "RPG".into())));
    for id in [0, 1, 7, -3] {
        assert!(c.wall(id).is_none(), "{id}");
    }
}

#[test]
fn the_tiles_whose_decks_are_made() {
    assert_eq!(window(0, 0, NEAR), 0..0);
    assert_eq!(window(0, 30, NEAR), 0..11);
    assert_eq!(window(5, 30, NEAR), 3..16);
    assert_eq!(window(29, 30, NEAR), 27..30);
    // the place that is remembered is behind the end of a list that became shorter
    assert_eq!(window(9, 4, NEAR), 4..4);
    for at in 0..30 {
        let (a, b) = (window(at, 30, NEAR), window(at, 30, FAR));
        assert!(a.start >= b.start && a.end <= b.end);
    }
}

#[test]
fn half_pixels() {
    assert_eq!(half(2.0), 4);
    assert_eq!(half(1.5), 3);
    assert_eq!(half(1.3), 3);
    assert_eq!(half(0.6), 2);
    assert_eq!(half(9.0), 8);
}

#[test]
fn what_a_tile_is_told() {
    let c = Collage::default();
    let blank = Value::Void;
    // no decks at all
    assert_eq!(c.find("category:RPG"), 0);
    c.style.set(Some(Deck::Hand));
    assert_eq!(c.find("category:RPG"), -1);
    let i = c.slot("category:RPG", &blank);
    assert_eq!(c.find("category:RPG"), -1);
    c.decks.borrow_mut()[i].done = Some(key(Deck::Hand));
    assert_eq!(c.find("category:RPG"), i as i64 + 1);
    // it is being made anew: the old one stays
    c.decks.borrow_mut()[i].asked = Some(key(Deck::Shelf));
    assert_eq!(c.find("category:RPG"), i as i64 + 1);
    c.bare.borrow_mut().insert("category:Empty".into());
    assert_eq!(c.find("category:Empty"), 0);
}

#[test]
fn places_are_given_back_and_taken_again() {
    let c = Collage::default();
    let blank = Value::Void;
    c.style.set(Some(Deck::Hand));
    let (a, b) = (c.slot("category:A", &blank), c.slot("category:B", &blank));
    assert_ne!(a, b);
    assert_eq!(c.slot("category:A", &blank), a);
    c.decks.borrow_mut()[a].done = Some(key(Deck::Hand));
    assert!(c.free(&|id| id == "category:B", &blank));
    assert_eq!(c.find("category:A"), -1);
    // the free one, and the list grows no further
    assert_eq!(c.slot("category:C", &blank), a);
    assert_eq!(c.list.row_count(), 2);
    assert!(!c.free(&|_| false, &blank));
}

#[test]
fn a_wish_takes_the_place_of_the_one_before() {
    let wall = |id| Job::Wall(id, Wall::Posters, "RPG".into(), vec![]);
    let deck = |id: &str| Job::Deck(id.into(), key(Deck::Hand));
    assert!(wall(-1).same(&wall(-1)));
    assert!(!wall(-1).same(&wall(-2)));
    assert!(deck("a").same(&deck("a")));
    assert!(!deck("a").same(&deck("b")));
    assert!(!deck("a").same(&wall(-1)));
}
