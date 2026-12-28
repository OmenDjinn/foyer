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
