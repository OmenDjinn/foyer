//! The web browser's bar in the overlay (Y over the browser): drawn headless with tabs, with the focus on
//! the tabs, with its keyboard up and with no browser answering. PNGs to `$LCO_OVERLAY_PNG_DIR` (default
//! the temp folder's `lco-overlay-png/web-bar`). One test function (Slint's platform is one per thread).

use lco_core::apps::BROWSER_HOME;
use lco_core::browser::bar;
use lco_core::browser::link::{Cmd, Edit, Field, State, Tab};
use lco_core::guide::{GuideContext, GuideSnapshot, RunningFacts};
use lco_overlay::preview::{Preview, PreviewData};
use std::path::{Path, PathBuf};

mod common;
use common::rows;

fn data() -> PreviewData {
    let snap = GuideSnapshot {
        version: lco_core::guide::FORMAT_VERSION,
        profile_name: "Sam".into(),
        user_rows: rows(&[("nav.profile", "Profile"), ("nav.home", "Home")]),
        settings_rows: rows(&[("nav.settings", "Settings")]),
        favourites: vec![],
        recent: vec![],
        running: Some(RunningFacts {
            uuid: Default::default(),
            id: "app:browser".into(),
            name: "Web browser".into(),
            can_stop: true,
        }),
        context: GuideContext::InGame,
        portrait: None,
        running_thumbnail: None,
        running_wide: None,
        power_rows: None,
        motion: Default::default(),
        page: lco_core::guide::PAGE_BROWSER.into(),
        share: None,
    };
    PreviewData {
        game: Some(("Web browser".into(), true)),
        snapshot: Some(snap),
        pads: 1,
        family: "xbox".into(),
    }
}

fn tab(id: i64, title: &str, url: &str) -> Tab {
    Tab {
        id,
        title: title.into(),
        url: url.into(),
        back: true,
        ..Tab::default()
    }
}

fn state() -> State {
    let mut tabs = vec![
        tab(11, "Brave Search", "https://search.brave.com/"),
        tab(
            12,
            "Slint | Declarative GUI for Rust, C++, JavaScript & Python",
            "https://slint.dev/",
        ),
        tab(
            13,
            "The Rust Programming Language - a very long title that does not fit",
            "https://doc.rust-lang.org/book/",
        ),
        tab(14, "", "http://example.com/plain"),
    ];
    tabs[1].loading = true;
    tabs[1].progress = 0.4;
    tabs[2].audible = true;
    State {
        connected: true,
        tabs,
        active: 12,
        text: false,
        ..State::default()
    }
}

#[test]
fn the_web_bar_draws_its_states() {
    let style = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../nxe/nxe/overlay/overlay.slint");
    let out = PathBuf::from(
        std::env::var_os("LCO_OVERLAY_PNG_DIR")
            .unwrap_or_else(|| std::env::temp_dir().join("lco-overlay-png").into()),
    )
    .join("web-bar");
    std::fs::create_dir_all(&out).unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("browser.json");
    bar::write_state(&file, &state()).unwrap();

    let mut p = Preview::new(&style, 1280, 720, data()).expect("the overlay loads");
    p.web_bar(&file);
    p.settle();
    p.save_png(&out.join("1-bar.png")).unwrap();
    assert!(p.transparent() < 0.5, "the bar is drawn over the browser");

    // the tabs: the focus goes down to the nearest tab, X closes it
    assert_eq!(p.web_press("down"), None);
    assert_eq!(p.web_press("left"), None);
    p.settle();
    p.save_png(&out.join("2-tabs.png")).unwrap();

    // the address: its keyboard comes up with the address in it
    assert_eq!(p.web_press("up"), None);
    for _ in 0..5 {
        p.web_press("right");
    }
    assert_eq!(p.web_press("accept"), None);
    assert_eq!(p.web_typed().as_deref(), Some("https://slint.dev/"));
    p.settle();
    p.save_png(&out.join("3-keyboard.png")).unwrap();
    // X is backspace, Y a space
    p.web_press("x");
    p.web_press("y");
    assert_eq!(p.web_typed().as_deref(), Some("https://slint.dev "));
    // LT and L3 change the keys, not the text
    p.web_press("lt");
    p.web_press("ls");
    assert_eq!(p.web_typed().as_deref(), Some("https://slint.dev "));
    // B goes back to the bar, and nothing was sent
    assert_eq!(p.web_press("back"), None);
    assert_eq!(p.web_typed(), None);
    assert_eq!(p.web_sent(), vec![]);
    p.settle();
    p.save_png(&out.join("4-back-to-bar.png")).unwrap();
    // RT clears; Done with nothing typed goes back to the bar
    assert_eq!(p.web_press("accept"), None);
    p.web_press("rt");
    assert_eq!(p.web_typed().as_deref(), Some(""));
    assert_eq!(p.web_press("start"), None);
    assert_eq!(p.web_typed(), None);
    assert_eq!(p.web_sent(), vec![]);
    // Start is Done: the address typed is opened and the overlay closes
    p.web_press("accept");
    p.web_press("x");
    assert_eq!(p.web_press("start"), Some(0));
    assert_eq!(
        p.web_sent(),
        vec![Cmd::Go {
            url: "https://slint.dev".into()
        }]
    );

    // the buttons: Back is the first
    p.web_bar(&file);
    for _ in 0..4 {
        p.web_press("left");
    }
    assert_eq!(p.web_press("accept"), None);
    assert_eq!(p.web_sent(), vec![Cmd::Back]);
    // New tab, after the last tab: a new tab, and its address typed at once
    p.web_press("down");
    for _ in 0..4 {
        p.web_press("right");
    }
    assert_eq!(p.web_press("accept"), None);
    assert_eq!(p.web_sent(), vec![Cmd::TabNew { url: None }]);
    assert_eq!(p.web_typed().as_deref(), Some(""));
    // B leaves it on the new tab page; LB turns to the tab before, RB twice to the ones after (1.20:
    // the shoulders turn the tabs), LT and RT do nothing on the bar; X closes the tab in front
    p.web_press("back");
    assert_eq!(p.web_press("lb"), None);
    assert_eq!(p.web_press("rb"), None);
    assert_eq!(p.web_press("rb"), None);
    assert_eq!(p.web_press("lt"), None);
    assert_eq!(p.web_press("rt"), None);
    assert_eq!(p.web_press("x"), None);
    assert_eq!(
        p.web_sent(),
        vec![
            Cmd::TabSelect { tab: 11 },
            Cmd::TabSelect { tab: 12 },
            Cmd::TabSelect { tab: 13 },
            Cmd::TabClose {
                tab: Some(13),
                home: Some(BROWSER_HOME.into())
            }
        ]
    );
    // B on the bar closes the overlay
    assert_eq!(p.web_press("back"), Some(0));
    assert_eq!(p.web_sent(), vec![]);

    // no browser answering
    p.web_bar(&tmp.path().join("none.json"));
    p.settle();
    p.save_png(&out.join("5-not-answering.png")).unwrap();

    // Y over a field of the page with the focus: the bar, not the keyboard
    let mut st = state();
    st.text = true;
    bar::write_state(&file, &st).unwrap();
    p.web_bar(&file);
    assert_eq!(p.web_typed(), None);
    // Start there brings the keyboard on that field; B closes it with the overlay
    assert_eq!(p.web_press("start"), None);
    assert_eq!(p.web_typed().as_deref(), Some(""));
    assert_eq!(p.web_press("back"), Some(0));

    // a click on a one-line field: its keyboard, on its text; each key goes in at once, and the
    // accepting key is Enter
    st.field = Some(Field {
        value: "rust slint".into(),
        caret: 10,
        ..Field::default()
    });
    bar::write_state(&file, &st).unwrap();
    p.web_page_keys(&file);
    assert_eq!(p.web_typed().as_deref(), Some("rust slint"));
    p.settle();
    p.save_png(&out.join("6-page-field.png")).unwrap();
    p.web_press("y");
    p.web_press("x");
    assert_eq!(
        p.web_sent(),
        vec![
            Cmd::InsertText { text: " ".into() },
            Cmd::Edit {
                op: Edit::Backspace
            }
        ]
    );
    // Start presses Enter in the page, and the overlay closes
    assert_eq!(p.web_press("start"), Some(0));
    assert_eq!(p.web_sent(), vec![Cmd::Edit { op: Edit::Enter }]);

    // a password: it starts empty and shows dots only
    st.field = Some(Field {
        secret: true,
        ..Field::default()
    });
    bar::write_state(&file, &st).unwrap();
    p.web_page_keys(&file);
    assert_eq!(p.web_typed().as_deref(), Some(""));
    p.web_press("y");
    p.web_press("y");
    p.settle();
    p.save_png(&out.join("7-password.png")).unwrap();
    assert_eq!(p.web_press("back"), Some(0));

    // the page drawn at 125 %: the zoom shows in the address; R3 and L3 step it
    let mut st = state();
    st.zoom = 1.25;
    bar::write_state(&file, &st).unwrap();
    p.web_bar(&file);
    p.settle();
    p.save_png(&out.join("8-zoom.png")).unwrap();
    assert_eq!(p.web_press("rs"), None);
    assert_eq!(p.web_press("ls"), None);
    assert_eq!(
        p.web_sent(),
        vec![Cmd::Zoom { step: 1 }, Cmd::Zoom { step: -1 }]
    );
    // Start with no field that has the focus: the bar closes, as Start opened it (1.20), and no
    // keyboard comes up
    assert_eq!(p.web_press("start"), Some(0));
    assert_eq!(p.web_typed(), None);

    // 1.20: the tab strip over the page while the overlay waits (the guide and the bar closed); Y
    // shows it with LB and RB at its ends (the tab before and after), Y held puts Back and Forward
    // by them, Y again hides it
    use lco_core::guide::Strip;
    bar::write_state(&file, &state()).unwrap();
    p.close();
    p.web_strip(&file, Strip::off());
    p.settle();
    assert_eq!(p.transparent(), 1.0, "nothing stands over the page");
    p.web_strip(&file, Strip::new(true, false));
    assert!(p.settle() > 1, "the strip comes in");
    p.save_png(&out.join("9-strip.png")).unwrap();
    assert!(
        p.alpha_at(640, 42) > 200,
        "the plate stands at the top, in the middle"
    );
    assert_eq!(p.alpha_at(160, 42), 0, "as wide as its four tabs");
    assert_eq!(p.alpha_at(640, 360), 0, "the page shows below it");
    assert!(p.transparent() > 0.9, "only the strip is drawn");
    p.web_strip(&file, Strip::new(true, true));
    assert!(p.settle() > 1, "Back and Forward come by LB and RB");
    p.save_png(&out.join("10-strip-held.png")).unwrap();
    // the tab in front changed (RB): the strip reads it at once
    let mut st = state();
    st.active = 13;
    bar::write_state(&file, &st).unwrap();
    p.web_strip(&file, Strip::new(true, false));
    p.settle();
    assert_eq!(
        p.global_value("Browser", "active-index"),
        Some(slint_interpreter::Value::Number(2.0))
    );
    p.web_strip(&file, Strip::off());
    assert!(p.settle() > 1, "the strip fades out");
    assert_eq!(p.transparent(), 1.0, "it is gone");
    eprintln!("pictures in {}", out.display());
}
