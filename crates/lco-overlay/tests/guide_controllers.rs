//! The guide's controller rows with InputPlumber stopped, not managing, or not read yet: the rows
//! the GuideView got, and PNGs of the Controllers tab and of the Controllers page. One test function
//! (Slint's platform is one per thread). PNGs go to `$LCO_OVERLAY_PNG_DIR`.

use lco_core::guide::{ControllerFact, GuideContext, GuideSnapshot, RunningFacts};
use lco_overlay::preview::{OwnPage, Preview, PreviewData};
use slint_interpreter::Value;
use std::path::{Path, PathBuf};

mod common;
use common::rows;

fn data() -> PreviewData {
    PreviewData {
        game: Some(("Halo Infinite".to_string(), true)),
        snapshot: Some(GuideSnapshot {
            version: lco_core::guide::FORMAT_VERSION,
            profile_name: "Sam".into(),
            user_rows: rows(&[("nav.profile", "Profile")]),
            settings_rows: rows(&[("nav.settings", "Settings")]),
            favourites: vec![],
            recent: vec![],
            running: Some(RunningFacts {
                uuid: Default::default(),
                id: "1".into(),
                name: "Halo Infinite".into(),
                can_stop: true,
            }),
            context: GuideContext::InGame,
            portrait: None,
            running_thumbnail: None,
            running_wide: None,
            power_rows: None,
            motion: Default::default(),
            page: String::new(),
            share: None,
        }),
        pads: 1,
        family: "xbox".into(),
    }
}

/// (id, enabled, hint) of the rows of `Actions.main`.
fn main_rows(p: &Preview) -> Vec<(String, bool, String)> {
    let Some(Value::Model(m)) = p.global_value("Actions", "main") else {
        panic!("no Actions.main");
    };
    use slint::Model;
    (0..m.row_count())
        .map(|i| {
            let Some(Value::Struct(s)) = m.row_data(i) else {
                panic!("row {i}");
            };
            let str_of = |k: &str| match s.get_field(k) {
                Some(Value::String(t)) => t.to_string(),
                _ => String::new(),
            };
            let on = matches!(s.get_field("enabled"), Some(Value::Bool(true)));
            (str_of("id"), on, str_of("hint"))
        })
        .collect()
}

#[test]
fn controller_rows_follow_inputplumber() {
    let style = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../nxe/nxe/overlay/overlay.slint");
    let out = PathBuf::from(
        std::env::var_os("LCO_OVERLAY_PNG_DIR")
            .unwrap_or_else(|| std::env::temp_dir().join("lco-overlay-png").into()),
    );
    let mut p = Preview::new(&style, 1920, 1080, data()).expect("the guide compiles");
    p.render();
    let find = |p: &Preview, id: &str| {
        main_rows(p)
            .into_iter()
            .find(|r| r.0 == id)
            .unwrap_or_else(|| panic!("no row {id}"))
    };
    let order = main_rows(&p)
        .iter()
        .map(|r| r.0.clone())
        .collect::<Vec<_>>();

    // not read yet: enabled
    assert!(find(&p, "nav.controllers").1);

    p.set_controllers(ControllerFact::Unreachable);
    assert_eq!(
        find(&p, "nav.controllers"),
        ("nav.controllers".into(), false, "IP is off".into())
    );
    // the rows keep their order, so the cursor stays on its row
    assert_eq!(
        main_rows(&p)
            .iter()
            .map(|r| r.0.clone())
            .collect::<Vec<_>>(),
        order
    );
    p.open_on(3, 0);
    p.settle();
    p.save_png(&out.join("settings-ip-unreachable.png"))
        .unwrap();

    p.set_controllers(ControllerFact::NotManaging);
    assert!(find(&p, "nav.controllers").1);
    p.settle();
    p.save_png(&out.join("settings-ip-not-managing.png"))
        .unwrap();

    p.set_controllers(ControllerFact::Managing);
    assert!(find(&p, "nav.controllers").1);

    p.controllers_page_without_state(true);
    p.settle();
    p.save_png(&out.join("controllers-page-unreachable.png"))
        .unwrap();
    p.controllers_page_without_state(false);
    p.settle();
    p.save_png(&out.join("controllers-page-reading.png"))
        .unwrap();

    // the longest line the page says, beside its heading (look at the PNG: it must not be cut)
    p.page(OwnPage::Controllers);
    p.say(lco_desktop::pad_page::NO_OFF);
    p.settle();
    p.save_png(&out.join("controllers-page-no-off.png"))
        .unwrap();

    // the switch of a game that only knows Xbox controllers, off and just turned on; and under a full list
    let pads = [
        ("054c:0ce6", "DualSense", true),
        ("3537:100a", "GameSir G7 Pro", true),
    ];
    p.xbox_switch(&pads, false);
    p.settle();
    p.save_png(&out.join("controllers-page-xbox-off.png"))
        .unwrap();
    p.xbox_switch(&pads, true);
    p.settle();
    p.save_png(&out.join("controllers-page-xbox-on.png"))
        .unwrap();
    let mut all = pads.to_vec();
    all.extend([
        ("045e:0b13", "Xbox Wireless", true),
        ("054c:09cc", "DualShock 4", true),
        ("057e:2009", "Switch Pro", false),
    ]);
    p.xbox_switch(&all, true);
    p.settle();
    p.save_png(&out.join("controllers-page-xbox-full.png"))
        .unwrap();
}
