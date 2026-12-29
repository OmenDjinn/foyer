use super::*;
use crate::live::own_theme_tests::{picture, rig, rig_with};
use crate::live::unlocks::tests::game;

const SIZES: &str = "[pictures]\nlast = [420, 320]";

fn has(f: &[(&str, Value)], k: &str) -> Option<Value> {
    f.iter().find(|p| p.0 == k).map(|p| p.1.clone())
}
fn wide_of(f: &[(&str, Value)], k: &str) -> Option<(u32, u32)> {
    let Some(Value::Image(i)) = has(f, k) else {
        return None;
    };
    Some((i.size().width, i.size().height))
}

#[test]
fn the_three_games_played_last() {
    let l = [
        (false, Some(1)),
        (false, None),
        (true, Some(9)),
        (false, Some(3)),
        (false, Some(2)),
    ];
    assert_eq!(last_three(&l), Some([3, 4, 0]));
    assert_eq!(last_three(&l[..4]), None);
}

#[test]
fn the_panel_of_the_library_has_the_covers_of_three_games() {
    let r = rig(true);
    let l = &r.live;
    let cover = |w| Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::new(w, 9));
    let rows: Vec<Row> = (1..=3)
        .map(|id| {
            let mut g = game(id, 0, false, false);
            g.last = Some(id);
            l.art
                .borrow_mut()
                .insert(id, (Some(cover(id as u32)), cover(1), false));
            g
        })
        .collect();
    let widths = || match l.library_covers(&rows) {
        Value::Model(m) => m
            .iter()
            .map(|v| match v {
                Value::Image(i) => i.size().width,
                _ => 0,
            })
            .collect::<Vec<_>>(),
        _ => vec![],
    };
    assert_eq!(widths(), [3, 2, 1]);
    // one of them has none that is real: no covers at all
    l.art.borrow_mut().insert(2, (None, cover(1), true));
    assert_eq!(widths(), Vec::<u32>::new());
}

#[test]
fn the_first_tile_gets_the_picture_the_logo_and_the_line() {
    let r = rig_with(true, SIZES);
    let l = &r.live;
    *l.rows.borrow_mut() = vec![game(7, 0, false, false)];
    let g = l.made(
        "game",
        &[
            ("key", s("7")),
            ("name", s("Blue")),
            ("playtime-text", s("12 h")),
            ("last-played-text", s("Played yesterday")),
        ],
    );
    // while it runs the line says so
    let up = l.made("game", &[("key", s("7")), ("running", b(true))]);
    assert_eq!(
        text(&has(&l.home_fields(&up), "line").unwrap()),
        "Playing now"
    );
    // nothing on the disk: the line alone
    let f = l.home_fields(&g);
    assert_eq!(
        text(&has(&f, "line").unwrap()),
        "Played yesterday, 12 h played"
    );
    assert!(has(&f, "art").is_none() && has(&f, "has-art").is_none());

    // the files come: a worker makes the small copies, and then they are there
    picture(&r.path("themes/theme/heroes/7-game-7.jpg"), 960, 310);
    std::fs::create_dir_all(r.path("themes/theme/logos")).unwrap();
    image::RgbaImage::from_pixel(600, 200, image::Rgba([255, 255, 255, 255]))
        .save(r.path("themes/theme/logos/7-game-7.png"))
        .unwrap();
    assert!(has(&l.home_fields(&g), "art").is_none());
    let both = || {
        std::fs::read_dir(r.path("themes/theme/home-tile")).is_ok_and(|d| {
            let n = d.flatten().map(|e| e.path());
            n.filter(|p| p.extension().is_some_and(|e| e != "part"))
                .count()
                == 2
        })
    };
    for _ in 0..500 {
        if both() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    // cut to the tile in pixels of the window, which is 1280 x 720 of a design of 1920 x 1080
    let f = l.home_fields(&g);
    assert_eq!(wide_of(&f, "art"), Some((280, 213)));
    assert_eq!(has(&f, "has-art"), Some(b(true)));
    assert_eq!(has(&f, "art-full"), Some(b(true)));
    let logo = wide_of(&f, "logo").unwrap();
    assert!(logo.0 <= 175 && logo.1 <= 71, "{logo:?}");
    assert_eq!(has(&f, "has-logo"), Some(b(true)));
}

#[test]
fn a_theme_without_the_table_gets_nothing_on_its_tile() {
    let r = rig(true);
    let g = r.live.made("game", &[("key", s("7"))]);
    assert!(r.live.home_fields(&g).is_empty());
}
