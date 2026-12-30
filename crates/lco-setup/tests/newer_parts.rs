//! After an update of Foyer: its packages are still the old ones, and only the wizard can renew them. On made-up PCs.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use lco_setup::demo::{self, Fake};
use lco_setup::facts::Facts;
use lco_setup::model::*;
use lco_setup::wizard::Wizard;
use std::sync::Arc;

const LOCAL: &str = "/var/lib/pacman/local";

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
        walk
    }
    fn look(&mut self) {
        let facts = Facts::gather(self.pc.as_ref());
        self.w.facts(facts);
    }
    fn page(&mut self, id: PageId) -> PageView {
        self.w.act(Action::Go(id));
        self.w.view()
    }
    fn row(&mut self, page: PageId, id: &str) -> Option<RowView> {
        rows(&self.page(page)).into_iter().find(|r| r.id == id)
    }
    fn mark(&self, page: PageId) -> Mark {
        let spine = self.w.spine();
        spine.iter().find(|e| e.page == page).unwrap().mark
    }
}

fn rows(view: &PageView) -> Vec<RowView> {
    let items = view.blocks.iter().flat_map(|b| b.items.iter().cloned());
    items
        .filter_map(|i| match i {
            Item::Row(r) => Some(r),
            _ => None,
        })
        .collect()
}

fn names(view: &PageView) -> Vec<String> {
    let items = view.blocks.iter().flat_map(|b| b.items.iter().cloned());
    items
        .filter_map(|i| match i {
            Item::Names(n) => Some(n),
            _ => None,
        })
        .flatten()
        .collect()
}

/// A PC where everything is set up, with these packages one release behind.
fn behind(of: &[(&str, &str, &str)]) -> Fake {
    let pc = demo::done();
    for (name, now, before) in of {
        pc.behind(name, now, before);
    }
    pc
}

const PRESENTMON: (&str, &str, &str) = ("foyer-presentmon", "0.1.0-2", "0.1.0-1");
const STEAMGRID: (&str, &str, &str) = ("foyer-steamgrid", "0.3.0-4", "0.3.0-3");
const LUTRIS: (&str, &str, &str) = ("foyer-lutris", "0.5.23-3", "0.5.23-2");
const PADS: (&str, &str, &str) = ("foyer-inputplumber", "0.85.0-3", "0.85.0-2");

#[test]
fn one_press_on_page_one_brings_the_newer_parts() {
    let mut walk = Walk::new(behind(&[PRESENTMON, STEAMGRID]));
    let view = walk.page(PageId::YourPc);
    let row = walk.row(PageId::YourPc, "pc.parts").expect("no row");
    assert_eq!(row.name, "PresentMon, Artwork inside Lutris");
    assert_eq!((row.state, row.word.as_str()), (State::Optional, "Update"));
    assert!(view.lead.contains("have an update"), "{}", view.lead);
    assert_eq!(view.footer.primary.label, "Update");
    assert!(view.footer.primary_enabled);
    assert_eq!(walk.mark(PageId::YourPc), Mark::Number);

    let said = walk.w.act(view.footer.primary.action);
    let line = said.iter().find_map(|e| match e {
        Effect::Feed(l) => Some(l.clone()),
        _ => None,
    });
    let line = line.expect("nothing was typed");
    assert!(line.starts_with("sudo pacman -U "), "{line}");
    for part in ["foyer-presentmon-0.1.0-2", "foyer-steamgrid-0.3.0-4"] {
        assert!(line.contains(part), "{line}");
    }
    assert_eq!(line.matches(".pkg.tar").count(), 2, "{line}");

    // pacman did it
    for (name, now, before) in [PRESENTMON, STEAMGRID] {
        walk.pc.behind(name, before, now);
    }
    walk.w.ended(0);
    walk.w.printed(&format!("$ {line}\n$"));
    walk.look();
    assert_eq!(walk.w.terminal().head, "Finished");
    let view = walk.w.view();
    assert!(!rows(&view).iter().any(|r| r.id == "pc.parts"));
    assert_eq!(view.footer.primary.label, "Continue");
    assert_eq!(walk.mark(PageId::YourPc), Mark::Done);
}

#[test]
fn it_waits_for_the_system_updates_and_says_so() {
    let pc = behind(&[PRESENTMON]);
    pc.answer("checkupdates", 0, "mesa 1-1 -> 1-2\nlinux 1-1 -> 1-2\n");
    let mut walk = Walk::new(pc);
    let row = walk.row(PageId::YourPc, "pc.parts").expect("no row");
    assert_eq!(row.state, State::Waiting);
    assert_eq!(row.word, "Waiting for System updates");
    assert_eq!(row.command, None);
    // the updates come first, with the same button as ever
    let view = walk.page(PageId::YourPc);
    assert_eq!(view.footer.primary.label, "Install all missing");
}

#[test]
fn nothing_is_offered_where_nothing_is_older() {
    for pc in [demo::done(), demo::fresh(), demo::half()] {
        assert!(Walk::new(pc).row(PageId::YourPc, "pc.parts").is_none());
    }
}

#[test]
fn lutris_and_inputplumber_have_pages_of_their_own_for_it() {
    let mut walk = Walk::new(behind(&[LUTRIS, PADS]));
    assert!(walk.row(PageId::YourPc, "pc.parts").is_none());
    let row = walk.row(PageId::Lutris, "lutris.ours").unwrap();
    // the older one works, too
    assert_eq!((row.state, row.word.as_str()), (State::Optional, "Update"));
    let row = walk.row(PageId::Controllers, "pads.inputplumber").unwrap();
    assert_eq!((row.state, row.word.as_str()), (State::Optional, "Update"));
}

#[test]
fn the_page_of_the_part_offers_it_too() {
    let mut walk = Walk::new(behind(&[PRESENTMON]));
    let row = walk.row(PageId::PresentMon, "pm.ours").unwrap();
    assert_eq!((row.state, row.word.as_str()), (State::Optional, "Update"));
    let view = walk.page(PageId::PresentMon);
    assert_eq!(view.footer.primary.label, "Update");
    // one that is not there at all is installed, not updated
    walk.pc.delete(&format!("{LOCAL}/foyer-presentmon-0.1.0-1"));
    walk.pc.no_program(&["presentmon"]);
    walk.look();
    let view = walk.page(PageId::PresentMon);
    assert_eq!(view.footer.primary.label, "Install");
    assert!(walk.row(PageId::YourPc, "pc.parts").is_none());
}

/// It is there and works, so the last page must not say that something is lost without it.
#[test]
fn the_last_page_says_update_and_not_that_it_is_missing() {
    let mut walk = Walk::new(behind(&[PRESENTMON]));
    let view = walk.page(PageId::Finish);
    assert_eq!(view.title, "Ready to play");
    assert!(names(&view).iter().any(|n| n == "PresentMon"));
    let list = rows(&view);
    assert!(!list.iter().any(|r| r.id == "end.pm"));
    let row = list.iter().find(|r| r.id == "end.parts").expect("no row");
    assert_eq!(
        (row.name.as_str(), row.word.as_str()),
        ("PresentMon", "Update")
    );
    let there = row.buttons.first().map(|b| b.action.clone());
    assert_eq!(there, Some(Action::Go(PageId::YourPc)));
    // and nothing of it where all of them are new
    let view = Walk::new(demo::done()).page(PageId::Finish);
    assert!(!rows(&view).iter().any(|r| r.id == "end.parts"));
}
