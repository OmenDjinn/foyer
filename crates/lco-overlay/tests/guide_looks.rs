//! What the guide of every look owes the user and the host, checked on Lumen's and on Iris' alike.
//!
//! Slint's platform is one per thread: each check of each look is a test of its own. `LCO_OVERLAY_PNG_DIR` keeps the pictures.

use lco_core::guide::{GuideMotion, PowerAction};
use lco_overlay::preview::{OwnPage, Preview};
use slint::Model;
use slint_interpreter::Value;

mod common;
use common::{data, guide_of, press, seen, word};

macro_rules! of_each_look {
    ($($check:ident)*) => {
        mod lumen {
            $(#[test]
            fn $check() {
                super::$check("lumen");
            })*
        }
        mod iris {
            $(#[test]
            fn $check() {
                super::$check("iris");
            })*
        }
    };
}
of_each_look! {
    a_page_of_the_host_shows_every_key_it_has
    the_keyboard_does_what_its_signs_say
    the_question_never_overlaps
    over_a_large_capture_the_signs_say_what_a_key_does
}

/// The host's own page says what its buttons do (`Input.hints`), X and Y among them: X turns a pad off. Each sign is to be seen under it, in the
/// smallest window and at the largest text, too.
fn a_page_of_the_host_shows_every_key_it_has(look: &str) {
    let dir = tempfile::tempdir().unwrap();
    let still = GuideMotion {
        scale: 1.0,
        reduced: true,
    };
    let mut p = guide_of(look, 1280, 720, data("Halo Infinite", None, true, still));
    for size in [1.0, 1.3] {
        p.text_size(size);
        let keys = p.pad_keys();
        p.page_of(
            OwnPage::Controllers,
            &[(keys[0], "Pad 1", true), (keys[1], "Pad 2", true)],
        );
        // the second pad, the wireless one
        p.page_row(1);
        let Some(Value::Model(m)) = p.global_value("Input", "hints") else {
            panic!("no prompts");
        };
        let all: Vec<Value> = m.iter().collect();
        let label = |v: &Value| match v {
            v => word(v, "label"),
        };
        let words: Vec<String> = all.iter().map(label).collect();
        assert!(words.contains(&"Turn off".to_string()), "{words:?}");
        assert!(words.len() > 5, "{words:?}");
        let put = |p: &Preview, l: Vec<Value>| {
            let l = slint::ModelRc::from(std::rc::Rc::new(slint::VecModel::from(l)));
            let c = p.component();
            c.set_global_property("Input", "hints", Value::Model(l))
                .unwrap();
        };
        let whole = seen(&mut p, &format!("{look}-page-keys-{size}"), dir.path());
        for (i, word) in words.iter().enumerate() {
            let mut less = all.clone();
            less.remove(i);
            put(&p, less);
            let one = seen(&mut p, &format!("{look}-page-keys-less"), dir.path());
            assert!(whole != one, "{word} is not drawn at {size}");
        }
        put(&p, all);
        assert!(whole == seen(&mut p, &format!("{look}-page-keys-again"), dir.path()));
    }
}

/// The keyboard over the web browser: the triggers and the left stick do what their signs on it say (LT shift, L3 symbols, RT Done).
fn the_keyboard_does_what_its_signs_say(look: &str) {
    use lco_core::browser::bar;
    use lco_core::browser::link::{Cmd, Edit, State, Tab};
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("state.json");
    let state = State {
        connected: true,
        tabs: vec![Tab {
            id: 11,
            title: "Search".into(),
            url: "https://example.com/".into(),
            ..Tab::default()
        }],
        active: 11,
        text: true,
        ..State::default()
    };
    bar::write_state(&file, &state).unwrap();
    let mut p = guide_of(
        look,
        1920,
        1080,
        data("Web browser", None, false, GuideMotion::default()),
    );
    p.web_bar(&file);
    // Start brings the keyboard on the field of the page, its bar on a letter
    assert_eq!(p.web_press("start"), None);
    assert_eq!(p.web_typed().as_deref(), Some(""));
    let one = |p: &mut Preview, keys: &str| -> String {
        let had = p.web_typed().unwrap();
        for k in keys.split(' ') {
            assert_eq!(p.web_press(k), None, "{k} keeps the keyboard open");
        }
        let now = p.web_typed().unwrap();
        now.strip_prefix(had.as_str())
            .unwrap_or_else(|| panic!("{had:?} became {now:?}"))
            .to_string()
    };
    let small = one(&mut p, "accept");
    assert_eq!(small, small.to_lowercase(), "a small letter first");
    assert_eq!(
        one(&mut p, "lt accept"),
        small.to_uppercase(),
        "one capital"
    );
    assert_eq!(one(&mut p, "accept"), small, "small again");
    let sign = one(&mut p, "ls accept");
    assert!(
        !sign.is_empty() && !sign.chars().any(char::is_alphabetic),
        "the page of signs: {sign:?}"
    );
    p.web_sent();
    // the right trigger is Done: Enter in the page, and the overlay closes
    assert_eq!(p.web_press("rt"), Some(0));
    assert_eq!(p.web_sent(), vec![Cmd::Edit { op: Edit::Enter }]);
}

/// Nothing of the question stands over anything else of it, however long the game's name is, in every size.
fn the_question_never_overlaps(look: &str) {
    let names = [
        "Celeste".to_string(),
        "X".to_string(),
        "The Elder Scrolls V: Skyrim Special Edition \u{2013} Anniversary Upgrade Deluxe Collector's Bundle".to_string(),
        "W".repeat(80),
        "\u{30b2}\u{30fc}\u{30e0}".repeat(30),
        "Long Name ".repeat(20),
    ];
    let mut p = guide_of(
        look,
        1920,
        1080,
        data("Celeste", None, false, GuideMotion::default()),
    );
    for (w, h) in [
        (1920u32, 1080u32),
        (2560, 1440),
        (1280, 720),
        (1280, 800),
        (3840, 2160),
    ] {
        for name in &names {
            p.set_data(data(name, None, false, GuideMotion::default()));
            p.resize(w, h);
            p.reopen();
            p.quit_confirm();
            p.settle();
            let g = p.ask_geometry();
            let ctx = format!(
                "{} at {w}x{h}: {g:?}",
                name.chars().take(20).collect::<String>()
            );
            assert!((1..=2).contains(&g.name_lines), "{ctx}");
            assert!(
                g.slab_top >= 0.0 && g.slab_bottom <= h as f32,
                "the plate on the screen: {ctx}"
            );
            assert!(
                g.name_top >= g.slab_top && g.name_bottom <= g.warn_top,
                "the name over the words: {ctx}"
            );
            assert!(
                g.warn_bottom <= g.rows_top && g.picture_bottom <= g.rows_top,
                "both over the answers: {ctx}"
            );
            assert!(
                g.picture_top >= g.slab_top && g.rows_top < g.slab_bottom,
                "{ctx}"
            );
        }
        for action in [PowerAction::Restart, PowerAction::Shutdown] {
            p.power_confirm(action);
            p.settle();
            let g = p.ask_geometry();
            assert!(
                g.warn_lines >= 1 && g.warn_bottom <= g.rows_top && g.rows_top < g.slab_bottom,
                "{action:?} at {w}x{h}: {g:?}"
            );
        }
        p.ui_ask_off();
    }
}

/// The signs under a capture that is large say what the keys do, and each press is heard once: a key without a sign has no use there and
/// says so (A on a screenshot), and so does a step past the first or the last capture. While a clip is cut, LB and RB are its single
/// pictures, for the newest clip as for any other.
fn over_a_large_capture_the_signs_say_what_a_key_does(look: &str) {
    let mut p = guide_of(
        look,
        1280,
        720,
        data("Halo Infinite", None, true, GuideMotion::default()),
    );
    press(&mut p, "view");
    p.captures_strip(5, 0);
    p.settle();
    let heard = p.hear();
    // what stands there, then (key, what is heard, what is asked for)
    type Row = (&'static str, &'static str, &'static str);
    let none = "bump";
    let act = |w: &str| format!("CaptureAct({w:?})");
    let mut try_all = |name: &str, set: &dyn Fn(&mut Preview), rows: &[Row]| {
        for (key, sound, does) in rows {
            set(&mut p);
            p.settle();
            p.take_events();
            heard.take();
            press(&mut p, key);
            assert_eq!(heard.take(), [*sound], "{name}: {key}");
            let asked = match *does {
                "" => vec![],
                "-1" | "1" => vec![format!("CaptureNudge({does})")],
                w => vec![act(w)],
            };
            assert_eq!(p.take_events(), asked, "{name}: {key}");
        }
    };
    try_all(
        "the newest clip",
        &|p| p.captures_grown(5, 0, "playing", 0.3, ""),
        &[
            ("activate", "accept-layer", "toggle"),
            ("left", "row-step", "rewind"),
            ("right", "row-step", "forward"),
            ("lb", none, ""),
            ("rb", "move", "1"),
            ("up", none, ""),
            ("down", none, ""),
            ("secondary", none, ""),
            ("tertiary", none, ""),
            ("view", none, ""),
            ("start", "accept-layer", "menu"),
            ("back", "back-layer", "close"),
        ],
    );
    try_all(
        "a screenshot",
        &|p| p.captures_grown(5, 1, "poster", 0.0, ""),
        &[
            ("activate", none, ""),
            ("left", "move", "rewind"),
            ("right", "move", "forward"),
            ("lb", "move", "-1"),
            ("rb", "move", "1"),
            ("start", "accept-layer", "menu"),
        ],
    );
    try_all(
        "a screenshot, the last capture",
        &|p| p.captures_grown(5, 4, "poster", 0.0, ""),
        &[
            ("left", "move", "rewind"),
            ("right", none, ""),
            ("lb", "move", "-1"),
            ("rb", none, ""),
        ],
    );
    try_all(
        "a clip that cannot be played",
        &|p| p.captures_grown(5, 0, "failed", 0.0, "Could not play this clip"),
        &[
            ("activate", none, ""),
            ("left", none, ""),
            ("right", "move", "forward"),
        ],
    );
    try_all(
        "the menu over it",
        &|p| {
            p.captures_grown(5, 0, "paused", 0.3, "");
            p.captures_menu(true);
        },
        &[
            ("activate", "accept-layer", "menu:folder"),
            ("left", none, ""),
            ("lb", none, ""),
            ("rb", none, ""),
            ("down", "scroll", ""),
            ("start", "back-layer", "menu-close"),
            ("back", "back-layer", "menu-close"),
        ],
    );
    // a step that has nowhere to go does not sound like one, and is still asked for
    try_all(
        "a clip at its beginning",
        &|p| p.captures_grown(5, 0, "paused", 0.0, ""),
        &[
            ("left", none, "rewind"),
            ("right", "row-step", "forward"),
            ("rb", "move", "1"),
        ],
    );
    try_all(
        "a clip at its end",
        &|p| p.captures_grown(5, 0, "paused", 1.0, ""),
        &[
            ("left", "row-step", "rewind"),
            ("right", none, "forward"),
            ("rb", "move", "1"),
        ],
    );
    let cut_at = |state: &'static str, at: f32| {
        move |p: &mut Preview| {
            p.captures_grown(5, 0, "paused", 0.3, "");
            p.captures_trim(state, if state == "start" { 0.0 } else { 0.2 }, 1.0, at);
        }
    };
    try_all(
        "looking for the start, at the first picture",
        &cut_at("start", 0.0),
        &[
            ("lb", none, "-1"),
            ("rb", "row-step", "1"),
            ("left", none, "rewind"),
            ("right", "row-step", "forward"),
        ],
    );
    try_all(
        "looking for the end, at the picture it starts with",
        &cut_at("end", 0.2),
        &[
            ("lb", none, "-1"),
            ("left", none, "rewind"),
            ("rb", "row-step", "1"),
        ],
    );
    try_all(
        "looking for the end, at the last picture",
        &cut_at("end", 1.0),
        &[
            ("rb", none, "1"),
            ("right", none, "forward"),
            ("lb", "row-step", "-1"),
        ],
    );
    let cut = |state: &'static str| {
        move |p: &mut Preview| {
            p.captures_grown(5, 0, "paused", 0.3, "");
            p.captures_trim(state, 0.2, 0.9, 0.3);
        }
    };
    try_all(
        "looking for the start",
        &cut("start"),
        &[
            ("lb", "row-step", "-1"),
            ("rb", "row-step", "1"),
            ("left", "row-step", "rewind"),
            ("right", "row-step", "forward"),
            ("activate", "accept-layer", "toggle"),
            ("secondary", none, ""),
            ("tertiary", "accept-layer", "play"),
            ("start", none, ""),
        ],
    );
    try_all(
        "looking for the end",
        &cut("end"),
        &[
            ("lb", "row-step", "-1"),
            ("secondary", "row-step", "edge"),
            ("tertiary", "accept-layer", "play"),
        ],
    );
    try_all(
        "how it is to be saved",
        &cut("save"),
        &[("lb", none, ""), ("secondary", none, "")],
    );
    try_all(
        "while it is saved",
        &cut("saving"),
        &[
            ("activate", none, ""),
            ("lb", none, ""),
            ("left", none, ""),
            ("tertiary", none, ""),
        ],
    );
}
