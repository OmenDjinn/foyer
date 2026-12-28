use super::*;

fn plain(w: u32, h: u32, r: u8, g: u8, b: u8) -> Pic {
    let mut p = Pic::new(w, h);
    p.make_mut_slice().fill(Rgba8Pixel { r, g, b, a: 255 });
    p
}
fn some(n: usize) -> Vec<Pic> {
    (0..n)
        .map(|i| plain(120, 180, 40 + 20 * i as u8, 90, 200))
        .collect()
}
fn at(p: &Pic, x: u32, y: u32) -> Rgba8Pixel {
    p.as_slice()[(y * p.width() + x) as usize]
}

#[test]
fn a_grid_has_no_holes_and_nothing_lies_over_another() {
    for (cols, rows, n, salt) in [(64, 42, 12, 5), (34, 13, 3, 11), (52, 14, 1, 8)] {
        let mut grid = vec![0; cols * rows];
        for p in pack(cols, rows, n, &mut Dice::new("Story", salt)) {
            assert!(p.game < n);
            for y in p.y..(p.y + p.h).min(rows) {
                for x in p.x..(p.x + p.w).min(cols) {
                    grid[y * cols + x] += 1;
                }
            }
        }
        assert!(grid.iter().all(|g| *g == 1), "{cols}x{rows}");
    }
}

#[test]
fn the_same_game_does_not_hang_beside_itself() {
    let l = pack(52, 14, 12, &mut Dice::new("Local Multiplayer", 8));
    let touch = |a: &Place, b: &Place| {
        a.x <= b.x + b.w && b.x <= a.x + a.w && a.y <= b.y + b.h && b.y <= a.y + a.h
    };
    let same = l
        .iter()
        .enumerate()
        .flat_map(|(i, a)| l[..i].iter().map(move |b| (a, b)))
        .filter(|(a, b)| a.game == b.game && touch(a, b))
        .count();
    assert!(same <= 2, "{same} of {}", l.len());
}

#[test]
fn a_wall_is_the_same_each_time_and_another_for_another_category() {
    let g: Vec<Game> = some(5)
        .into_iter()
        .map(|c| Game {
            cover: Some(c),
            wide: None,
        })
        .collect();
    let one = wall(Wall::Posters, "Story", &g).expect("a wall");
    assert_eq!((one.width(), one.height()), WALL);
    let again = wall(Wall::Posters, "Story", &g).expect("a wall");
    assert!(one.as_bytes() == again.as_bytes());
    let other = wall(Wall::Posters, "Zombies", &g).expect("a wall");
    assert!(one.as_bytes() != other.as_bytes());
}

#[test]
fn every_wall_is_there_for_one_game_and_for_many() {
    for style in ["posters", "gallery", "curved", "pinned"] {
        let style = Wall::of(style).expect("a style");
        for n in [1, 2, WALL_GAMES] {
            let g: Vec<Game> = some(n.min(7))
                .iter()
                .cycle()
                .take(n)
                .map(|c| Game {
                    cover: Some(c.clone()),
                    wide: None,
                })
                .collect();
            let w = wall(style, "x", &g).expect("a wall");
            assert_eq!((w.width(), w.height()), WALL);
            assert!(w.as_slice().iter().all(|p| p.a == 255), "{style:?} {n}");
        }
    }
    assert!(wall(Wall::Gallery, "x", &[]).is_none());
    let bare = Game {
        cover: None,
        wide: Some("/nowhere/there/is/none.jpg".into()),
    };
    assert!(wall(Wall::Gallery, "x", &[bare]).is_none());
    assert_eq!(Wall::of("first"), None);
}

#[test]
fn a_small_banner_is_not_blown_up() {
    let d = std::env::temp_dir().join(format!("lco-nxe-collage-{}", std::process::id()));
    std::fs::create_dir_all(&d).expect("a folder");
    for (w, kept) in [(184, false), (920, true)] {
        let p = d.join(format!("{w}.png"));
        image::RgbImage::new(w, w / 2).save(&p).expect("a picture");
        let g = Game {
            cover: Some(plain(120, 180, 1, 2, 3)),
            wide: Some(p.clone()),
        };
        assert_eq!(both(&g).expect("both").wide.width() == w, kept, "{w}");
        let g = Game {
            cover: None,
            wide: Some(p),
        };
        assert_eq!(both(&g).expect("both").wide.width(), w);
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_large_category_is_not_shown_by_its_first_letters() {
    assert_eq!(pick("x", 3), [0, 1, 2]);
    let l = pick("x", 400);
    assert_eq!(l.len(), WALL_GAMES);
    assert_eq!(l, pick("x", 400));
    assert!(l.iter().any(|i| *i > 200) && l.windows(2).all(|w| w[0] < w[1]));
}

#[test]
fn the_first_game_is_in_the_middle_and_in_front() {
    for n in 1..=DECK_GAMES {
        let mid = (n - 1) / 2;
        let mut l: Vec<_> = (0..n).map(|i| turn_of(i, mid)).collect();
        assert_eq!(l[mid], 0);
        l.sort();
        assert_eq!(l, (0..n).collect::<Vec<_>>());
    }
    let d = deck(Deck::Hand, 1.0, &some(5)).expect("a deck");
    let last = d.cards.last().expect("a card");
    assert_eq!(last.turn, 0.0);
    let c = at(&last.pic, last.pic.width() / 2, last.pic.height() / 2);
    assert_eq!((c.r, c.g, c.b, c.a), (40, 90, 200, 255));
}

#[test]
fn every_deck_is_there_for_any_number_of_games() {
    assert!(deck(Deck::Hand, 1.0, &[]).is_none());
    for (id, most) in [("hand", 7), ("shelf", 8), ("ribbon", 1), ("pocket", 7)] {
        let style = Deck::of(id).expect("a style");
        for n in [1, 2, 3, 4, 6, 7, 20] {
            let covers: Vec<Pic> = some(7).iter().cycle().take(n).cloned().collect();
            let d = deck(style, 2.0, &covers).expect("a deck");
            assert!(!d.cards.is_empty() && d.cards.len() <= most, "{id} {n}");
            assert_eq!(d.lip.is_some(), style == Deck::Pocket);
            for c in &d.cards {
                let (w, h) = (c.pic.width() as f32, c.pic.height() as f32);
                assert!((w - 2.0 * c.w).abs() <= 1.0 && (h - 2.0 * c.h).abs() <= 1.0);
                // weighed by its opacity
                assert!(
                    c.pic
                        .as_slice()
                        .iter()
                        .all(|p| p.r.max(p.g).max(p.b) <= p.a)
                );
                // nothing is drawn up to its edge, or it would be cut off
                if c.w < TILE.0 {
                    assert!(at(&c.pic, 0, c.pic.height() / 2).a <= 2, "{id} {n}");
                    assert!(at(&c.pic, c.pic.width() / 2, 0).a <= 2, "{id} {n}");
                }
            }
        }
    }
    assert_eq!(Deck::of("picture"), None);
}

#[test]
fn a_closed_deck_is_narrower() {
    let d = deck(Deck::Hand, 1.0, &some(7)).expect("a deck");
    assert!(d.cards.iter().all(|c| c.dturn.abs() <= c.turn.abs()));
    for style in [Deck::Shelf, Deck::Pocket] {
        let d = deck(style, 1.0, &some(5)).expect("a deck");
        let wide = |f: f32| {
            let x: Vec<f32> = d
                .cards
                .iter()
                .filter(|c| c.w < TILE.0)
                .map(|c| c.x + c.w / 2.0 + f * c.dx)
                .collect();
            x.iter().copied().fold(0.0, f32::max) - x.iter().copied().fold(999.0, f32::min)
        };
        assert!(wide(1.0) < 0.7 * wide(0.0), "{style:?}");
    }
}

#[test]
fn a_turned_picture_is_read_at_its_corners() {
    let q = [(10.0, 20.0), (60.0, 5.0), (60.0, 120.0), (10.0, 100.0)];
    let r = unproject(q);
    for (p, want) in q
        .iter()
        .zip([(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)])
    {
        let (u, v) = r(p.0, p.1);
        assert!(
            (u - want.0).abs() < 1e-4 && (v - want.1).abs() < 1e-4,
            "{p:?} {u} {v}"
        );
    }
}
