use super::*;
use lco_core::guide::RunningFacts;
use lco_core::guide_pictures::Sizes;

/// The overlay's data for a running game with these two files of the console's.
fn data(dir: &std::path::Path, id: &str, wide: bool) -> Data {
    let file = |name: &str| {
        let p = dir.join(name);
        image::RgbImage::new(600, 400).save(&p).unwrap();
        p
    };
    let game = RunningFacts {
        uuid: "u".into(),
        id: id.into(),
        name: "Blue Harbor".into(),
        can_stop: true,
    };
    let mut d = Data::new(Some(game), 1, None, &Pictures::default(), false);
    d.running_file = Some(file("small.png"));
    d.running_wide = wide.then(|| file("wide.png"));
    d
}

#[test]
fn the_wide_picture_wins_else_a_square_as_high() {
    let dir = tempfile::tempdir().unwrap();
    let shapes = |d: &Data| {
        let (square, wide) = sources(d, (205, 96));
        (square.map(|s| s.1), wide.map(|s| s.1))
    };
    let d = data(dir.path(), "12", true);
    assert_eq!(shapes(&d), (None, Some(Shape::Fill(205, 96))));
    let d = data(dir.path(), "12", false);
    assert_eq!(shapes(&d), (Some(Shape::Fill(96, 96)), None));
    // the icon of an app is no picture for it
    let d = data(dir.path(), "app:youtube", true);
    assert_eq!(shapes(&d), (None, None));
}

#[test]
fn a_theme_that_names_no_size_has_no_foot_card() {
    let dir = tempfile::tempdir().unwrap();
    let d = data(dir.path(), "12", true);
    let pics = Pictures {
        sizes: Sizes::default(),
        store: None,
    };
    assert!(Foot::new(&d, pics, Instant::now()).is_none());
}

#[test]
fn the_line_of_the_foot_card_follows_the_clock() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = data(dir.path(), "12", false);
    d.running_for = Some(Duration::from_secs(59 * 60));
    let pics = Pictures {
        sizes: Sizes {
            foot: Some((205, 96)),
            ..Sizes::default()
        },
        store: None,
    };
    let opened = Instant::now();
    let foot = Foot::new(&d, pics, opened).unwrap();
    assert_eq!(foot.card(opened).line, "Playing for 59 min");
    let later = opened + Duration::from_secs(13 * 60);
    assert_eq!(foot.card(later).line, "Playing for 1 h 12 min");
    assert_eq!(foot.wake(opened), opened + EVERY);
}
