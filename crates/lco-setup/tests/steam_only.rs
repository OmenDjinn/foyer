//! The controller fix for Monster Hunter Wilds (steaminput-shim) on the page "Controllers". On made-up PCs.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use lco_setup::demo::{self, Fake};
use lco_setup::facts::Facts;
use lco_setup::model::*;
use lco_setup::wizard::Wizard;
use std::sync::Arc;

const ID: &str = "pads.steam-only";
const PACKAGE: &str = "/var/lib/pacman/local/foyer-steaminput-0.1.0-1";
const TIMER: &str = "systemctl --user is-enabled --quiet steaminput-shim.timer";

struct Walk {
    pc: Arc<Fake>,
    w: Wizard,
}

impl Walk {
    fn new(pc: Fake) -> Walk {
        let pc = Arc::new(pc);
        let w = Wizard::new(pc.clone());
        let mut walk = Walk { pc, w };
        walk.look();
        walk.w.act(Action::Go(PageId::Controllers));
        walk
    }
    fn look(&mut self) {
        let facts = Facts::gather(self.pc.as_ref());
        self.w.facts(facts);
    }
    fn row(&self) -> Option<RowView> {
        let view = self.w.view();
        let mut items = view.blocks.into_iter().flat_map(|b| b.items);
        items.find_map(|i| match i {
            Item::Row(r) if r.id == ID => Some(r),
            _ => None,
        })
    }
    fn run(&mut self, code: i32, then: impl FnOnce(&Fake)) -> String {
        let said = self.w.act(Action::Run(ID.into()));
        let line = said.iter().find_map(|e| match e {
            Effect::Feed(l) => Some(l.clone()),
            _ => None,
        });
        then(&self.pc);
        self.w.ended(code);
        self.look();
        line.expect("nothing was typed")
    }
}

/// A PC where everything but this is there.
fn without() -> Fake {
    let pc = demo::done();
    pc.delete(PACKAGE);
    pc.no_program(&["steaminput-shim"]);
    pc.answer(TIMER, 1, "");
    pc
}

#[test]
fn two_presses_set_it_up() {
    let mut walk = Walk::new(without());
    let row = walk.row().expect("no row");
    assert_eq!(row.state, State::Optional);
    assert!(row.name.contains("Monster Hunter Wilds"), "{}", row.name);
    // what it does to the game is said before it is done
    assert!(row.why.contains("into the game's folder"), "{}", row.why);
    assert!(row.why.contains("anti-cheat"), "{}", row.why);

    let line = walk.run(0, |pc| {
        pc.package(&["foyer-steaminput 0.1.0-1"]);
        pc.program(&["steaminput-shim"]);
    });
    assert!(line.starts_with("sudo pacman -U "), "{line}");
    assert!(line.contains("foyer-steaminput-0.1.0-1"), "{line}");
    let row = walk.row().unwrap();
    assert_eq!((row.state, row.word.as_str()), (State::Optional, "Off"));

    let line = walk.run(0, |pc| pc.answer(TIMER, 0, ""));
    // the user's own service: no password
    assert_eq!(line, "systemctl --user enable --now steaminput-shim.timer");
    let row = walk.row().unwrap();
    assert_eq!(row.state, State::Ready);
    // the part that only the user can do
    assert!(
        row.why.contains("switch Steam Input off for the game"),
        "{}",
        row.why
    );
}

#[test]
fn it_is_never_part_of_a_button_for_more() {
    let walk = Walk::new(without());
    let view = walk.w.view();
    assert_ne!(view.footer.primary.action, Action::RunAll);
    // and the page counts as done without it
    let spine = walk.w.spine();
    let entry = spine.iter().find(|e| e.page == PageId::Controllers);
    assert_eq!(entry.map(|e| e.mark), Some(Mark::Done));
}

#[test]
fn one_that_the_user_installed_from_elsewhere_counts() {
    let pc = without();
    pc.program(&["steaminput-shim"]);
    pc.answer(TIMER, 0, "");
    assert_eq!(Walk::new(pc).row().unwrap().state, State::Ready);
}

#[test]
fn page_one_renews_an_older_one() {
    let pc = demo::done();
    pc.behind("foyer-steaminput", "0.1.0-1", "0.0.9-1");
    let mut walk = Walk::new(pc);
    walk.w.act(Action::Go(PageId::YourPc));
    let view = walk.w.view();
    let mut rows = view.blocks.iter().flat_map(|b| &b.items);
    let found = rows.any(|i| matches!(i, Item::Row(r) if r.id == "pc.parts" && r.name.contains("Monster Hunter Wilds")));
    assert!(found, "no update");
}

#[test]
fn where_our_packages_cannot_be_installed_it_is_not_offered() {
    assert!(Walk::new(demo::ubuntu()).row().is_none());
}
