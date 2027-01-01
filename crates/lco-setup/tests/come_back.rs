//! A wizard that opened by itself and was closed before the end comes back, on made-up PCs.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use lco_setup::demo::{self, Fake};
use lco_setup::facts::Facts;
use lco_setup::model::*;
use lco_setup::wizard::Wizard;
use std::sync::Arc;

const MARK: &str = ".local/share/lutris-console/setup-open";
const DONE: &str = ".local/share/lutris-console/setup-done";

/// One start of the program, as main.rs does it.
fn start(pc: &Arc<Fake>, by_itself: bool) -> Wizard {
    let mut w = Wizard::new(pc.clone());
    if by_itself {
        w.opened_by_itself();
    }
    w.facts(Facts::gather(pc.as_ref()));
    w
}

fn look(pc: &Arc<Fake>, w: &mut Wizard) {
    w.facts(Facts::gather(pc.as_ref()));
}

/// Started by the AppImage, left on `page`, closed.
fn closed_on(pc: &Arc<Fake>, page: PageId) {
    let mut w = start(pc, true);
    w.act(Action::Go(page));
}

/// How many things the Finish page lists as needed and not there.
fn said(welcome: &Welcome) -> &str {
    welcome.more.as_deref().unwrap_or("")
}

#[test]
fn closed_halfway_it_comes_back_to_the_same_page_with_the_box() {
    let pc = Arc::new(demo::fresh());
    let first = start(&pc, true);
    assert!(
        first.view().welcome.is_none(),
        "nothing to welcome back yet"
    );
    drop(first);
    closed_on(&pc, PageId::Recording);

    let w = start(&pc, true);
    let view = w.view();
    assert_eq!(view.id, PageId::Recording);
    let welcome = view.welcome.expect("the box");
    assert_eq!(welcome.hello, "Welcome back. You stopped here last time.");
    assert!(
        said(&welcome).ends_with(" things Foyer needs are not done yet."),
        "{welcome:?}"
    );
    assert_eq!(welcome.out.label, "Open Foyer anyway");
}

#[test]
fn a_user_from_before_who_only_looks_gets_no_mark() {
    // settings from before there was a wizard, and it is opened from the menu
    let pc = Arc::new(demo::half());
    pc.file(".config/lutris-console/config.toml", "output = \"DP-2\"\n");
    let mut w = start(&pc, false);
    for _ in PAGES {
        w.act(Action::Next);
    }
    w.act(Action::Go(PageId::Steam));
    assert!(pc.text(MARK).is_none());
    assert!(w.view().welcome.is_none());
}

#[test]
fn after_setup_was_done_nothing_is_marked_again() {
    let pc = Arc::new(demo::fresh());
    pc.file(DONE, "");
    // from the menu, and even should the start file have been wrong
    for by_itself in [false, true] {
        let mut w = start(&pc, by_itself);
        w.act(Action::Go(PageId::Lutris));
        assert!(pc.text(MARK).is_none());
        assert!(w.view().welcome.is_none());
    }
}

#[test]
fn the_box_offers_a_way_out_that_holds() {
    let pc = Arc::new(demo::fresh());
    closed_on(&pc, PageId::Lutris);
    let mut w = start(&pc, true);
    let out = w.view().welcome.expect("the box").out;
    let effects = w.act(out.action);
    assert!(effects.contains(&Effect::Quit), "{effects:?}");
    let foyer = effects
        .iter()
        .any(|e| matches!(e, Effect::Start(words) if words.last().is_some_and(|a| a == "--foyer")));
    assert!(foyer, "{effects:?}");
    // much is still missing, and it must not come back all the same
    assert!(pc.text(DONE).is_some());
    assert!(pc.text(MARK).is_none());
}

#[test]
fn closing_again_and_again_changes_nothing_but_the_page() {
    let pc = Arc::new(demo::fresh());
    closed_on(&pc, PageId::Controllers);
    for _ in 0..3 {
        let w = start(&pc, true);
        assert_eq!(w.view().id, PageId::Controllers);
        assert!(w.view().welcome.is_some());
    }
    assert!(pc.text(DONE).is_none());
}

#[test]
fn reaching_the_end_with_all_there_ends_it() {
    let pc = Arc::new(demo::done());
    closed_on(&pc, PageId::Extras);
    let mut w = start(&pc, true);
    w.act(Action::Go(PageId::Finish));
    assert!(pc.text(DONE).is_some());
    assert!(pc.text(MARK).is_none());
}

#[test]
fn reaching_the_end_with_something_missing_does_not() {
    let pc = Arc::new(demo::fresh());
    closed_on(&pc, PageId::Finish);
    assert!(pc.text(DONE).is_none());
    let w = start(&pc, true);
    assert_eq!(w.view().id, PageId::Finish);
    assert!(w.view().welcome.is_some());
}

#[test]
fn the_box_goes_when_the_page_is_left() {
    let pc = Arc::new(demo::fresh());
    closed_on(&pc, PageId::Controllers);
    let mut w = start(&pc, true);
    // neither a new look nor a press on the page that is already shown leaves it
    w.act(Action::Check);
    look(&pc, &mut w);
    w.act(Action::Go(PageId::Controllers));
    assert!(w.view().welcome.is_some());
    w.act(Action::Back);
    assert!(w.view().welcome.is_none());
    w.act(Action::Next);
    assert_eq!(w.view().id, PageId::Controllers);
    assert!(w.view().welcome.is_none(), "once for each start");
}

#[test]
fn the_box_goes_when_something_is_installed() {
    let pc = Arc::new(demo::fresh());
    pc.up_to_date();
    closed_on(&pc, PageId::Lutris);
    let mut w = start(&pc, true);
    assert!(w.view().welcome.is_some());
    let button = w.view().footer.primary;
    assert_eq!(button.label, "Install all missing");
    w.act(button.action);
    assert!(w.view().welcome.is_none());
}

#[test]
fn the_count_is_of_what_is_missing_now() {
    let pc = Arc::new(demo::done());
    pc.delete("/var/lib/pacman/local/foyer-lutris-0.5.23-4");
    pc.delete("/var/lib/pacman/local/foyer-inputplumber-0.85.0-5");
    pc.delete("/usr/lib32/libGLX_nvidia.so.0");
    closed_on(&pc, PageId::Lutris);
    let mut w = start(&pc, true);
    let before = w.view().welcome.expect("the box");
    let before = said(&before).to_owned();
    // installed by hand in a terminal, then "Check again"
    pc.package(&["foyer-lutris 0.5.23-4", "foyer-inputplumber 0.85.0-5"]);
    w.act(Action::Check);
    look(&pc, &mut w);
    let after = w.view().welcome.expect("still the box");
    assert_ne!(said(&after), before, "{before}");
    assert_eq!(said(&after), "One thing Foyer needs is not done yet.");
}

#[test]
fn all_of_it_done_meanwhile_gives_the_box_without_a_count() {
    let pc = Arc::new(demo::done());
    closed_on(&pc, PageId::Lutris);
    let w = start(&pc, true);
    let welcome = w.view().welcome.expect("the box");
    assert_eq!(welcome.more, None, "no list of nothing");
}

#[test]
fn an_odd_mark_starts_on_page_one() {
    for odd in ["", "0", "14", "-4", "somewhere", "{\"page\":3}", "\u{fffd}"] {
        let pc = Arc::new(demo::fresh());
        pc.file(MARK, odd);
        let w = start(&pc, true);
        assert_eq!(w.view().id, PageId::YourPc, "{odd:?}");
        assert!(w.view().welcome.is_some(), "{odd:?}");
    }
}

/// Until 0.2.4 the mark was the number of one of thirteen pages.
#[test]
fn a_mark_of_an_earlier_version_opens_the_page_it_meant() {
    for (then, now) in [
        ("1", PageId::YourPc),
        ("4\n", PageId::Extensions),
        ("5", PageId::Overlay),
        ("7\n", PageId::Recording),
        ("10", PageId::Extensions),
        ("11", PageId::Extras),
        ("13", PageId::Finish),
    ] {
        let pc = Arc::new(demo::fresh());
        pc.file(MARK, then);
        assert_eq!(start(&pc, true).view().id, now, "{then:?}");
    }
}

#[test]
fn a_look_from_the_menu_while_unfinished_keeps_its_page() {
    let pc = Arc::new(demo::fresh());
    closed_on(&pc, PageId::Recording);
    let mut menu = start(&pc, false);
    assert_eq!(menu.view().id, PageId::YourPc);
    assert!(menu.view().welcome.is_none());
    menu.act(Action::Go(PageId::Extras));
    assert_eq!(start(&pc, true).view().id, PageId::Extras);
}
