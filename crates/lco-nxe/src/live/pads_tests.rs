use super::*;
use lco_desktop::inputplumber::Fake;
use lco_desktop::layout::Deadzone;

fn env_of(f: &Fake) -> Env {
    let lay = Layouts::default();
    read(f, Saved::default(), &lay, joycon::State::default())
}

fn demo() -> (Fake, Env) {
    let f = Fake::new(Fake::demo());
    let e = env_of(&f);
    (f, e)
}

fn ids(l: &[Spec]) -> Vec<&str> {
    l.iter().map(|x| x.id.as_str()).collect()
}

#[test]
fn the_seven_pages_are_known_and_nothing_else() {
    assert_eq!(PAGES.len(), 7);
    for p in PAGES {
        assert!(is_page(p));
        assert!(FORMS.iter().any(|f| f.0 == p), "{p} is in FORMS");
    }
    assert!(!is_page("controllers"));
    assert!(!is_page("controllers-layout"));
    assert!(!is_page("profile"));
}

fn calib_env(devnodes: bool) -> (Env, String) {
    let (_, mut e) = demo();
    e.devnodes = devnodes;
    let key = e.pads[0].key.clone();
    (e, key)
}

#[test]
fn the_advanced_settings_page_has_a_slider_per_value_and_a_reset() {
    let (mut e, key) = calib_env(true);
    e.zones.insert(
        key.clone(),
        Deadzone {
            left_inner: 0.15,
            right_outer: 0.8,
            lt_min: 0.1,
            ..Deadzone::default()
        },
    );
    let l = rows("pad-zones", &e, &key);
    assert_eq!(
        ids(&l),
        [
            "zones-left",
            "zone-l-inner",
            "zone-l-outer",
            "zones-right",
            "zone-r-inner",
            "zone-r-outer",
            "zones-triggers",
            "zone-lt",
            "zone-rt",
            "calib-reset",
        ]
    );
    let v = |id: &str| l.iter().find(|x| x.id == id).unwrap();
    assert_eq!(
        (
            v("zone-l-inner").num,
            v("zone-l-inner").min,
            v("zone-l-inner").max
        ),
        (15.0, 0.0, 40.0)
    );
    assert_eq!(v("zone-l-outer").num, 100.0);
    assert_eq!(v("zone-r-outer").num, 80.0);
    assert_eq!(v("zone-lt").num, 10.0);
    assert!(l.iter().all(|x| x.enabled));
    assert_eq!(v("zone-lt").kind, "slider");
    assert_eq!(press("pad-zones", &e, &key, "calib-reset"), Do::ResetZones);
    assert_eq!(press("pad-calib", &e, &key, "calib-reset"), Do::Nothing);
    // the Calibration page in front of it: a thumbstick to recalibrate, the zones, the gyro
    assert_eq!(
        ids(&rows("pad-calib", &e, &key)),
        ["calib-left", "calib-right", "calib-zones", "calib-gyro"]
    );
    assert_eq!(
        press("pad-calib", &e, &key, "calib-left"),
        Do::Calibrate(lco_services::calib::Stick::Left)
    );
    assert_eq!(
        press("pad-calib", &e, &key, "calib-zones"),
        Do::Go("pad-zones")
    );
    assert_eq!(
        press("pad-calib", &e, &key, "calib-gyro"),
        Do::Go("controllers-gyro")
    );
    assert!(FORMS.iter().any(|f| f.0 == "controllers-gyro"));
    assert_eq!(
        FORMS.iter().find(|f| f.0 == "pad-zones").map(|f| f.2),
        Some("pad-calib"),
        "B from Advanced settings goes back to the Calibration page"
    );
}

#[test]
fn the_live_view_says_when_the_pad_has_no_nodes() {
    let (mut e, key) = calib_env(true);
    assert_eq!(rows("pad-test", &e, &key)[0].text, LIVE_NEEDS_IP);
    e.pads[0].dev_nodes = vec!["/dev/input/event99".into()];
    assert_eq!(rows("pad-test", &e, &key)[0].text, "Live view");
}
