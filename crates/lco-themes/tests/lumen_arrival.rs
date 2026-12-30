//! Lumen comes out of the black when the user goes from a running game to it (`Lco.arriving`, theme API 1.51): the row, the
//! picture, then the words; any other page as one. Iris comes as one on every page. Drawn without a window, by a clock that
//! only this test moves.
//! `LCO_ARRIVAL_PNG_DIR` keeps the pictures.

use lco_themes::headless;
use lco_themes::mock::{MockCase, MockRig};
use lco_themes::schema::ApiSchema;
use slint::ComponentHandle;
use slint_interpreter::Value;
use std::path::Path;

/// The light of a picture in the parts of the page, 0 to 255: the line above with the row, the middle, the words at the left.
#[derive(Debug, Clone, Copy)]
struct Light {
    row: f64,
    middle: f64,
    words: f64,
    brightest: u8,
}

fn themes() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes")
}

fn arriving(r: &MockRig, word: &str) {
    r.inst
        .set_global_property("Lco", "arriving", Value::String(word.into()))
        .unwrap();
}

fn look(r: &MockRig, name: &str) -> Light {
    let px = r.inst.window().take_snapshot().unwrap();
    let (w, h) = (px.width() as usize, px.height() as usize);
    if let Ok(d) = std::env::var("LCO_ARRIVAL_PNG_DIR") {
        let f = Path::new(&d).join(format!("{name}.png"));
        image::save_buffer(
            f,
            px.as_bytes(),
            w as u32,
            h as u32,
            image::ColorType::Rgba8,
        )
        .unwrap();
    }
    let part = |x0: f64, x1: f64, y0: f64, y1: f64| {
        let (mut sum, mut n) = (0u64, 0u64);
        for y in (y0 * h as f64) as usize..(y1 * h as f64) as usize {
            for p in
                &px.as_slice()[y * w + (x0 * w as f64) as usize..y * w + (x1 * w as f64) as usize]
            {
                sum += u64::from(p.r) + u64::from(p.g) + u64::from(p.b);
                n += 3;
            }
        }
        sum as f64 / n as f64
    };
    Light {
        row: part(0., 1., 0.02, 0.3),
        middle: part(0.55, 1., 0.35, 0.6),
        words: part(0.04, 0.45, 0.6, 0.98),
        brightest: px
            .as_slice()
            .iter()
            .map(|p| p.r.max(p.g).max(p.b))
            .max()
            .unwrap(),
    }
}

/// The page, dark, then in steps of 10 ms: what was there at the end of each.
fn film(r: &MockRig, name: &str) -> (Light, Vec<Light>) {
    let whole = look(r, &format!("{name}-whole"));
    arriving(r, "dark");
    headless::advance(16);
    let dark = look(r, &format!("{name}-dark"));
    assert_eq!(
        dark.brightest, 0,
        "{name}: the app takes its own black away now"
    );
    arriving(r, "in");
    let first = look(r, &format!("{name}-first"));
    assert_eq!(
        first.brightest, 0,
        "{name}: nothing of the page before the clock runs"
    );
    let steps = (1..=46)
        .map(|k| {
            headless::advance(10);
            look(r, &format!("{name}-{:03}", k * 10))
        })
        .collect::<Vec<_>>();
    arriving(r, "");
    headless::advance(16);
    let after = look(r, &format!("{name}-after"));
    println!("{name}: whole {whole:.1?}");
    for (k, l) in steps.iter().enumerate().filter(|(k, _)| k % 3 == 2) {
        println!("{:4} ms {l:.1?}", 10 * (k + 1));
    }
    let last = steps.last().unwrap();
    for (a, b) in [
        (after.row, whole.row),
        (after.words, whole.words),
        (last.row, after.row),
        (last.middle, after.middle),
        (last.words, after.words),
    ] {
        assert!(
            (a - b).abs() < 1.5,
            "{name}: the end is the page as it stands: {last:?} {after:?} {whole:?}"
        );
    }
    (whole, steps)
}

/// When a part has this much of its light, in ms.
fn at(steps: &[Light], whole: f64, share: f64, of: impl Fn(&Light) -> f64) -> usize {
    10 * (1 + steps
        .iter()
        .position(|l| of(l) >= share * whole)
        .expect("it comes"))
}

#[test]
fn home_comes_in_parts_and_a_page_as_one() {
    headless::init_skia();
    let r = MockRig::open(&themes(), "lumen", MockCase::Normal).unwrap();
    // (a notice lies over everything, the black too)
    r.set("Toasts", "items", ApiSchema::model(vec![]));
    let (whole, s) = film(&r, "home");
    let row = at(&s, whole.row, 0.9, |l| l.row);
    let words = at(&s, whole.words, 0.9, |l| l.words);
    assert!(
        (60..=300).contains(&row),
        "the row is there first: {row} ms"
    );
    assert!(
        (200..=420).contains(&words),
        "and the words last: {words} ms"
    );
    for (a, b) in s.iter().zip(&s[1..]) {
        assert!(
            b.row >= a.row - 0.6 && b.words >= a.words - 0.6,
            "it only gets lighter: {a:?} {b:?}"
        );
    }

    r.page("settings", "", "none", "");
    let (whole, s) = film(&r, "settings");
    let row = at(&s, whole.row, 0.9, |l| l.row);
    let words = at(&s, whole.words, 0.9, |l| l.words);
    assert!(row.abs_diff(words) <= 20, "one piece: {row} and {words} ms");
    assert!((100..=260).contains(&words), "{words} ms");

    back_before_it_came(&r, whole);
}

/// Back in the game before the page came: nothing of the black stays.
fn back_before_it_came(r: &MockRig, whole: Light) {
    arriving(r, "dark");
    headless::advance(16);
    arriving(r, "");
    headless::advance(16);
    assert!((look(r, "back").row - whole.row).abs() < 1.5);
}

#[test]
fn iris_comes_as_one() {
    headless::init_skia();
    let r = MockRig::open(&themes(), "iris", MockCase::Normal).unwrap();
    r.set("Toasts", "items", ApiSchema::model(vec![]));
    // (its opening is over)
    headless::advance(3000);
    for page in ["home", "settings"] {
        r.page(page, "", "none", "");
        headless::advance(600);
        let (whole, s) = film(&r, &format!("iris-{page}"));
        let row = at(&s, whole.row, 0.9, |l| l.row);
        let words = at(&s, whole.words, 0.9, |l| l.words);
        assert!(row.abs_diff(words) <= 20, "one piece: {row} and {words} ms");
        assert!((80..=220).contains(&words), "{page}: {words} ms");
        for (a, b) in s.iter().zip(&s[1..]) {
            assert!(
                b.row >= a.row - 1.5 && b.words >= a.words - 1.5,
                "it only gets lighter: {a:?} {b:?}"
            );
        }
        back_before_it_came(&r, whole);
    }
}
