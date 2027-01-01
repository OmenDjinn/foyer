use super::*;
use image::{Rgb, Rgba, RgbaImage};

fn store() -> (tempfile::TempDir, Store) {
    let d = tempfile::tempdir().unwrap();
    let s = Store::new(d.path().join("made"));
    (d, s)
}
/// Ten bands of 100 lines, one over the other, each with its own grey: 0, 20, 40 ..
fn bands(p: &Path) {
    RgbImage::from_fn(600, 1000, |_, y| Rgb([(y / 100 * 20) as u8; 3]))
        .save(p)
        .unwrap();
}
fn read(p: &Path) -> RgbImage {
    image::open(p).unwrap().into_rgb8()
}
fn near(a: u8, b: u8) -> bool {
    a.abs_diff(b) <= 3
}

#[test]
fn the_sizes_of_a_theme_are_read_and_go_with_the_window() {
    let t = |s: &str| Sizes::of(&s.parse::<toml::Table>().unwrap());
    let s = t(
        "[pictures]\ncard = [432, 520]\nwide = [520, 292]\ntile = [64, 64]\ncover = [232, 232]\nnotice = [48, 48]\n",
    );
    assert_eq!(s.card, Some((432, 520)));
    assert_eq!((s.cover, s.notice), (Some((232, 232)), Some((48, 48))));
    assert_eq!(s.capture, None);
    let at = s.at(1440.0 / 1080.0);
    assert_eq!(at.card, Some((576, 693)));
    assert_eq!(at.wide, Some((693, 389)));
    assert_eq!(at.tile, Some((85, 85)));
    assert_eq!((at.cover, at.notice), (Some((309, 309)), Some((64, 64))));
    // what is no size is not named
    assert_eq!(t("cards = true"), Sizes::default());
    let bad = "[pictures]\ncard = [432]\nwide = [520, 0]\ntile = 64\ncapture = [1.5, 2]\n";
    assert_eq!(t(bad), Sizes::default());
}

#[test]
fn a_cover_over_a_game_is_upright_unless_a_square_is_asked_for() {
    let t = |s: &str| Sizes::of_theme(&s.parse::<toml::Table>().unwrap());
    for upright in [
        "",
        "[overlay.pictures]\ntile = [29, 29]",
        "[overlay.pictures]\ncover = [100, 150]",
    ] {
        assert!(t(upright).upright(), "{upright}");
    }
    for square in [
        "[overlay.pictures]\ncover = [34, 34]",
        "[overlay.pictures]\ncover = [300, 150]",
        "[covers]\nshape = \"square\"",
    ] {
        assert!(!t(square).upright(), "{square}");
        assert!(!t(square).at(1.5).upright(), "{square}");
    }
}

#[test]
fn a_theme_with_square_covers_shows_all_of_an_upright_one() {
    let t = |s: &str| Sizes::of_theme(&s.parse::<toml::Table>().unwrap());
    let s = t("[covers]\nshape = \"square\"\n[overlay.pictures]\ntile = [64, 64]\n");
    assert_eq!((s.squares, s.tile), (true, Some((64, 64))));
    assert_eq!(s.at(2.0).game((9, 9)), Shape::Whole(9, 9));
    for upright in ["", "[covers]\nshape = \"upright\"", "covers = \"square\""] {
        assert_eq!(t(upright).game((9, 9)), Shape::Fill(9, 9), "{upright}");
    }

    let of = |w, h| {
        // white, with a black line at the top and at the foot
        let i = RgbImage::from_fn(w, h, |_, y| {
            Rgb([if y < h / 10 || y >= h - h / 10 {
                0
            } else {
                250
            }; 3])
        });
        cut(i.into(), Shape::Whole(200, 200))
    };
    let i = of(600, 900);
    assert_eq!(i.dimensions(), (200, 200));
    for (x, y, want) in [(100, 5, 0), (100, 195, 0), (100, 100, 250), (40, 100, 250)] {
        assert!(
            near(i.get_pixel(x, y)[0], want),
            "{x} {y}: {:?}",
            i.get_pixel(x, y)
        );
    }
    // 133 of the 200 are the cover: beside it is the same once more, darker
    let beside = i.get_pixel(10, 100)[0];
    assert!((90..=130).contains(&beside), "{beside}");
    // hardly upright, square and wide ones are cut as ever
    for (w, h) in [(570, 600), (300, 300), (460, 215)] {
        let i = of(w, h);
        assert_eq!(i.dimensions(), (200, 200));
        assert!(near(i.get_pixel(3, 100)[0], 250), "{w} x {h}");
    }
}

#[test]
fn a_large_picture_stands_for_the_small_copy_and_is_drawn_from_the_cover() {
    let (d, s) = store();
    let (cover, small) = (d.path().join("cover.png"), d.path().join("small.png"));
    bands(&cover);
    RgbImage::from_pixel(60, 100, Rgb([7; 3]))
        .save(&small)
        .unwrap();
    let shape = Shape::Fill(300, 300);
    let p = s.make_from(&small, &cover, shape).unwrap();
    // whoever knows only the small copy finds it, and it shows the cover's own bands
    assert_eq!(s.there(&small, shape), Some(p.clone()));
    assert_eq!(s.there(&cover, shape), None);
    let i = read(&p);
    assert_eq!(i.dimensions(), (300, 300));
    assert!(near(i.get_pixel(150, 297)[0], 120));
}

#[test]
fn a_picture_is_exactly_as_large_as_it_is_drawn() {
    let (d, s) = store();
    let src = d.path().join("tall.png");
    bands(&src);
    // a square of 600 out of 600 x 1000: a fifth of the 400 lines that do not fit go at the top
    let p = s.make(&src, Shape::Fill(300, 300)).unwrap();
    let i = read(&p);
    assert_eq!(i.dimensions(), (300, 300));
    assert!(near(i.get_pixel(150, 2)[0], 0), "{:?}", i.get_pixel(150, 2));
    assert!(near(i.get_pixel(150, 297)[0], 120));
    // a wide one is cut left and right alike
    let wide = d.path().join("wide.png");
    RgbImage::from_fn(1000, 200, |x, _| Rgb([(x / 100 * 20) as u8; 3]))
        .save(&wide)
        .unwrap();
    let i = read(&s.make(&wide, Shape::Fill(100, 100)).unwrap());
    assert!(near(i.get_pixel(20, 50)[0], 80));
    assert!(near(i.get_pixel(80, 50)[0], 100));
    // and a small one grows
    let i = read(&s.make(&wide, Shape::Fill(900, 1000)).unwrap());
    assert_eq!(i.dimensions(), (900, 1000));
}

#[test]
fn all_of_it_fits_and_it_never_grows() {
    let (d, s) = store();
    let src = d.path().join("tall.png");
    bands(&src);
    let i = read(&s.make(&src, Shape::of(None)).unwrap());
    assert_eq!(i.dimensions(), (307, 512));
    let i = read(&s.make(&src, Shape::Fit(4000, 4000)).unwrap());
    assert_eq!(i.dimensions(), (600, 1000));
}

#[test]
fn it_is_made_once_and_again_when_the_source_changed() {
    let (d, s) = store();
    let src = d.path().join("a.png");
    bands(&src);
    let shape = Shape::Fill(64, 64);
    assert_eq!(s.there(&src, shape), None);
    let p = s.make(&src, shape).unwrap();
    assert_eq!(s.there(&src, shape), Some(p.clone()));
    let when = std::fs::metadata(&p).unwrap().modified().unwrap();
    assert_eq!(s.make(&src, shape), Some(p.clone()));
    assert_eq!(std::fs::metadata(&p).unwrap().modified().unwrap(), when);
    // another size is another file
    assert_ne!(s.make(&src, Shape::Fill(65, 64)), Some(p.clone()));
    RgbImage::new(30, 30).save(&src).unwrap();
    assert_eq!(s.there(&src, shape), None);
    assert_ne!(s.make(&src, shape).unwrap(), p);
    // nothing half made stays, and what is no picture makes none
    std::fs::write(&src, "no picture").unwrap();
    assert_eq!(s.make(&src, shape), None);
    assert_eq!(s.make(&d.path().join("gone.png"), shape), None);
    let left = std::fs::read_dir(d.path().join("made")).unwrap().flatten();
    assert_eq!(
        left.filter(|e| e.path().extension().unwrap() != "jpg")
            .count(),
        0
    );
}

#[test]
fn holes_are_black_and_a_wrong_name_does_not_matter() {
    let (d, s) = store();
    let src = d.path().join("a.jpg");
    let mut i = RgbaImage::from_pixel(40, 40, Rgba([200, 100, 50, 255]));
    for y in 0..40 {
        for x in 0..20 {
            i.put_pixel(x, y, Rgba([255, 255, 255, 0]));
        }
    }
    // a png that calls itself a jpeg
    i.save_with_format(&src, image::ImageFormat::Png).unwrap();
    let i = read(&s.make(&src, Shape::Fill(40, 40)).unwrap());
    assert!(i.get_pixel(5, 20).0.iter().all(|c| *c < 12));
    assert!(near(i.get_pixel(34, 20)[0], 200));
}

#[test]
fn the_oldest_go_when_there_are_too_many() {
    let (d, s) = store();
    let src = d.path().join("a.png");
    bands(&src);
    let l: Vec<PathBuf> = (0..6)
        .map(|n| {
            let p = s.make(&src, Shape::Fill(100 + n, 100)).unwrap();
            let t = std::time::SystemTime::now() - std::time::Duration::from_secs(100 - n as u64);
            std::fs::File::options()
                .write(true)
                .open(&p)
                .unwrap()
                .set_modified(t)
                .unwrap();
            p
        })
        .collect();
    let all: u64 = l.iter().map(|p| p.metadata().unwrap().len()).sum();
    s.tidy_to(all);
    assert!(l.iter().all(|p| p.is_file()), "there is room for them");
    s.tidy_to(all - 1);
    assert!(!l[0].is_file() && !l[1].is_file() && l[5].is_file());
    Store::new(d.path().join("none")).tidy();
}

/// A capture of three wide screens side by side is a source too.
#[test]
fn a_very_wide_source_has_a_picture() {
    let (d, s) = store();
    let src = d.path().join("wide.png");
    RgbImage::new(11520, 40).save(&src).unwrap();
    let i = read(&s.make(&src, Shape::Fill(64, 64)).unwrap());
    assert_eq!(i.dimensions(), (64, 64));
}

/// 1.53: the logo of the first tile. It keeps its holes, is never made larger, and no colour of what is unseen comes in.
#[test]
fn a_small_logo_keeps_its_transparency() {
    let (d, s) = store();
    let src = d.path().join("logo.png");
    std::fs::write(&src, b"a logo").unwrap();
    // left half white and half through, right half not there at all (colours weighed by opacity)
    let weighed = || {
        Ok(RgbaImage::from_fn(400, 100, |x, _| {
            Rgba(if x < 200 {
                [128, 128, 128, 128]
            } else {
                [0; 4]
            })
        }))
    };
    let place = s.logo_place(&src, (200, 106)).unwrap();
    assert_eq!(place.extension().unwrap(), "png");
    assert_eq!(s.make_logo(&src, (200, 106), weighed), Some(place.clone()));
    let i = image::open(&place).unwrap().into_rgba8();
    assert_eq!(i.dimensions(), (200, 50));
    assert_eq!(i.get_pixel(20, 25).0, [255, 255, 255, 128]);
    assert_eq!(i.get_pixel(180, 25).0[3], 0);
    // made: it is not drawn again
    let again = s.make_logo(&src, (200, 106), || Err("twice".into()));
    assert_eq!(again, Some(place));
    let small = small_logo(RgbaImage::new(30, 10), (200, 106));
    assert_eq!(small.dimensions(), (30, 10));
    assert_eq!(s.make_logo(&src, (20, 20), || Err("broken".into())), None);
}

/// 1.60: the pictures of friends, for a theme that draws people as circles.
#[test]
fn a_theme_says_how_the_pictures_of_people_come() {
    let t = |s: &str| Sizes::of_theme(&s.parse::<toml::Table>().unwrap());
    let s = t(
        "[friends]\nround = true\n[overlay.pictures]\nface = [40, 40]\n[overlay]\nround_notice = \"people\"",
    );
    assert_eq!((s.face, s.round_faces), (Some((40, 40)), true));
    let at = s.at(1.5);
    assert_eq!((at.face, at.round_faces), (Some((60, 60)), true));
    assert_eq!(at.round_notices, s.round_notices);
    assert!(!t("[friends]\ncolumns = 1").round_faces);
}

#[test]
fn a_circle_has_no_corners_and_a_smooth_edge() {
    let c = circle(&RgbImage::from_pixel(40, 40, Rgb([10, 200, 30])));
    let a = |x: u32, y: u32| c.get_pixel(x, y).0[3];
    assert_eq!((a(0, 0), a(39, 0), a(0, 39), a(39, 39)), (0, 0, 0, 0));
    assert_eq!((a(20, 20), a(20, 1), a(1, 20)), (255, 255, 255));
    assert_eq!(c.get_pixel(20, 20).0[..3], [10, 200, 30]);
    let half = c.pixels().filter(|p| (1..255).contains(&p.0[3])).count();
    assert!(
        (40..200).contains(&half),
        "{half} pixels of the edge are in between"
    );
    // of a picture that is no square, the middle
    let c = circle(&RgbImage::from_pixel(60, 20, Rgb([1, 2, 3])));
    assert_eq!(
        (c.get_pixel(5, 10).0[3], c.get_pixel(30, 10).0[3]),
        (0, 255)
    );
}
