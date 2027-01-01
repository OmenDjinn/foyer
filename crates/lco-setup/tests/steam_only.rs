//! The controller fix for Monster Hunter Wilds (steaminput-shim) on the page "Controllers". On made-up PCs.
//!
//! SPDX-License-Identifier: GPL-3.0-only

mod common;

use common::{TIMER, Walk};
use lco_parts::parts::STEAMINPUT;
use lco_setup::demo::{self, Fake};
use lco_setup::model::*;

const ID: &str = "pads.steam-only";

/// A PC where everything but this is there.
fn without() -> Fake {
    let pc = demo::done();
    pc.delete("/var/lib/pacman/local/foyer-steaminput-0.1.1-1");
    pc.answer(TIMER, 1, "");
    pc
}

#[test]
fn one_press_sets_it_up() {
    let mut walk = Walk::new(without());
    let row = walk.row(PageId::Controllers, ID);
    assert_eq!(row.state, State::Optional);
    assert!(row.name.contains("Monster Hunter Wilds"), "{}", row.name);
    // what it does to the game is said before it is done
    assert!(row.why.contains("into the game's folder"), "{}", row.why);
    assert!(row.why.contains("anti-cheat"), "{}", row.why);

    let line = walk.run(PageId::Controllers, ID).unwrap();
    // the user's own service: no password
    assert_eq!(
        line,
        "/tmp/.mount_Foyer/AppRun --components install steaminput && systemctl --user enable --now steaminput-shim.timer"
    );
    walk.carry_out(&line, 0);
    let row = walk.row(PageId::Controllers, ID);
    assert_eq!(row.state, State::Ready);
    // the part that only the user can do
    assert!(
        row.why.contains("switch Steam Input off for the game"),
        "{}",
        row.why
    );
}

#[test]
fn one_that_is_here_is_only_switched_on() {
    let pc = without();
    pc.fetched(STEAMINPUT);
    let mut walk = Walk::new(pc);
    assert_eq!(walk.row(PageId::Controllers, ID).word, "Off");
    let line = walk.run(PageId::Controllers, ID).unwrap();
    assert_eq!(line, "systemctl --user enable --now steaminput-shim.timer");
    walk.carry_out(&line, 0);
    assert_eq!(walk.row(PageId::Controllers, ID).state, State::Ready);
}

#[test]
fn it_is_never_part_of_a_button_for_more() {
    let mut walk = Walk::new(without());
    let view = walk.page(PageId::Controllers);
    assert_ne!(view.footer.primary.action, Action::RunAll);
    // and the page counts as done without it
    let spine = walk.w.spine();
    let entry = spine.iter().find(|e| e.page == PageId::Controllers);
    assert_eq!(entry.map(|e| e.mark), Some(Mark::Done));
}

#[test]
fn on_another_system_it_is_offered_too() {
    let row = Walk::new(demo::ubuntu()).row(PageId::Controllers, ID);
    assert_eq!(row.state, State::Optional, "{row:?}");
}
