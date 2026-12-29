/// the page keeps the parts the texts need: the one-line sub text of the figures, whole labels, the fallback letter from the host
#[test]
fn the_sessions_page_keeps_room_for_its_texts() {
    let src = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../nxe/nxe/pages/presentmon.slint"),
    )
    .unwrap();
    let at = src.find("text: root.t.sub").unwrap();
    assert!(
        src[at - 200..at].contains("overflow: elide")
            && !src[at - 200..at].contains("wrap: word-wrap"),
        "the sub text of a figure is one line (the host keeps it short)"
    );
    assert!(
        src.contains("text: s.initial"),
        "the fallback picture shows the letter the host gives"
    );
    assert!(
        !src.contains(".substring"),
        "Slint has no substring: the host gives the letter"
    );
}

/// 1.52: a recorded session shows the small square picture its game has everywhere else, and beside it the cover for a larger place.
#[test]
fn a_recorded_game_has_the_small_picture_of_the_library() {
    use crate::live::own_theme_tests::{games, rig};
    use slint_interpreter::{Image, Rgba8Pixel, SharedPixelBuffer, Value};
    let of = |w, h| Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::new(w, h));
    let r = rig(false);
    let l = &r.live;
    *l.rows.borrow_mut() = games();
    {
        let mut art = l.art.borrow_mut();
        art.insert(1, (Some(of(2, 3)), of(4, 4), false));
        art.insert(2, (None, of(4, 4), false));
        art.insert(3, (None, of(4, 4), true));
    }
    l.remake();
    let size = |v: &Value| match v {
        Value::Image(i) => (i.size().width, i.size().height),
        _ => panic!("no picture"),
    };
    let said = |key: &str| {
        let (cover, tile, any) = l.frames_art(key);
        (size(&cover), size(&tile), any)
    };
    assert_eq!(said("1"), ((2, 3), (4, 4), true));
    // a game without a cover, one with nothing but a made-up picture, and one the library does not have
    assert_eq!(said("2"), ((4, 4), (4, 4), true));
    assert!(!said("3").2 && !said("").2);
}
