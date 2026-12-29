//! Tests of the Power menu: the rows it offers.
use super::*;
use crate::live::captures::tests::rig_on;

fn ids(l: &Live) -> Vec<String> {
    let Value::Model(m) = l.get("Actions", "power") else {
        return vec![];
    };
    m.iter().map(|r| text(&field(&r, "id"))).collect()
}

#[test]
fn the_menu_does_not_offer_to_log_out() {
    let r = rig_on("_golden-api143");
    let want = [
        "power.sleep",
        "power.restart",
        "power.shutdown",
        "power.quit",
    ];
    // before the computer has answered, and after it allowed everything
    r.live.power_rows();
    assert_eq!(ids(&r.live), want);
    *r.live.power.avail.borrow_mut() = vec![Avail::Yes; PowerAction::ALL.len()];
    r.live.power_rows();
    assert_eq!(ids(&r.live), want);
    // a row the computer does not have goes on its own: the places still match `PowerAction::ALL`
    r.live.power.avail.borrow_mut()[1] = Avail::Na;
    r.live.power_rows();
    assert_eq!(
        ids(&r.live),
        ["power.sleep", "power.shutdown", "power.quit"]
    );
}

/// What every row says: its name, and since 1.54 the sign a theme draws before it.
#[test]
fn every_row_has_its_name_and_its_sign() {
    let r = rig_on("_golden-api143");
    r.live.power_rows();
    let Value::Model(rows) = r.live.get("Actions", "power") else {
        panic!("no rows");
    };
    let of = |k: &str| -> Vec<String> { rows.iter().map(|v| text(&field(&v, k))).collect() };
    assert_eq!(of("label"), ["Sleep", "Restart", "Shut down", "Quit"]);
    assert_eq!(of("sign"), ["sleep", "restart", "off", "exit"]);
}

/// What the guide over a game is told (1.53): the same rows without the one that ends the console.
#[test]
fn the_guide_over_a_game_is_told_what_the_computer_allows() {
    let r = rig_on("_golden-api143");
    let l = &r.live;
    l.power_allows(vec![Avail::Yes, Avail::No, Avail::Yes, Avail::Yes]);
    let told = l.power_told();
    let rows: Vec<(&str, &str, bool)> = told
        .iter()
        .map(|r| (r.id.as_str(), r.label.as_str(), r.enabled))
        .collect();
    assert_eq!(
        rows,
        [
            ("power.sleep", "Sleep", true),
            ("power.restart", "Restart", false),
            ("power.shutdown", "Shut down", true)
        ]
    );
    l.power_allows(vec![Avail::Na; 4]);
    assert!(l.power_told().is_empty());
}

/// Sleep over a game leaves the console behind it as it is: nothing closes there, and only Sleep is done this way.
#[test]
fn sleep_over_a_game_changes_nothing_in_the_console() {
    let r = rig_on("_golden-api143");
    let l = &r.live;
    l.open_layer("main-menu", "");
    let before = l.layers.borrow().clone();
    for id in ["power.sleep", "power.restart", "power.shutdown", "nav.home"] {
        l.power_under_guide(id);
        assert_eq!(*l.layers.borrow(), before, "{id}");
        assert_eq!(l.get("Dialog", "open"), b(false), "{id}");
    }
    // chosen in the console's own guide it closes that one
    assert!(l.power_invoke("power.sleep"));
    assert!(l.layers.borrow().is_empty());
}

#[test]
fn what_goes_wrong_is_said() {
    let e = |e: PowerError| said(PowerAction::Sleep, Err(e));
    assert_eq!(said(PowerAction::Sleep, Ok(())), None);
    assert_eq!(
        e(PowerError::NoAnswer).as_deref(),
        Some("Waiting for permission…")
    );
    assert_eq!(
        e(PowerError::Blocked).as_deref(),
        Some("Sleep: an app is blocking it.")
    );
    let gone = e(PowerError::Unavailable).unwrap();
    assert!(gone.starts_with("Sleep did not work: "), "{gone}");
}
