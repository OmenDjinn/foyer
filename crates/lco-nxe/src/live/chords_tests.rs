use super::*;

use lco_core::guide_chord as gc;
use lco_core::pad_combo::PadButton;
use std::collections::BTreeSet;

fn set(b: &[PadButton]) -> BTreeSet<PadButton> {
    b.iter().copied().collect()
}

fn table() -> gc::ChordTable {
    gc::default_table()
}

#[test]
fn the_press_machine_stays_quiet_after_a_chord() {
    // the scripted held-set sequence of the overlay: Guide down, RB, 1 s hold, release
    use super::overlay::{Edge, Press};
    let mut d = Driver::default();
    let mut press = Press::default();
    let t = table();
    let mut raised = 0;
    let mut taps = 0;
    let seq = [
        vec![PadButton::Guide],
        vec![PadButton::Guide, PadButton::Rb],
        vec![PadButton::Guide, PadButton::Rb], // the 600 ms hold ran out here
        vec![PadButton::Guide],
        vec![],
    ];
    for (i, h) in seq.iter().enumerate() {
        let held = set(h);
        let all = held.contains(&PadButton::Guide);
        if press.step(all, true) == Edge::Tap {
            taps += 1;
        }
        let plan = d.step(&held, &t, true, false);
        if plan.swallow {
            press.swallow();
        }
        if i == 2 && press.hold() {
            raised += 1;
        }
    }
    assert_eq!((raised, taps), (0, 0));
    // without the chord the same hold does raise the console
    let mut press = Press::default();
    press.step(true, true);
    assert!(press.hold());
}
