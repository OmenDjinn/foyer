//! KWin is not asked here (the rig is a trial): the test says when the game's window is gone.
use super::*;
use crate::live::captures::tests::Rig;
use crate::live::start_page::tests::{running, started};

/// (`Lco.starting`, `Lco.returning`)
fn moment(live: &Live) -> (bool, bool) {
    let says = |name: &str| live.get("Lco", name) == b(true);
    (says("starting"), says("returning"))
}

fn page(live: &Live) -> String {
    live.top().route
}

/// The game has the screen, and Home stands behind it.
fn in_the_game() -> Rig {
    let r = started();
    r.live.focus_changed(false);
    r.live.start_page_goes();
    assert_eq!(
        (page(&r.live), moment(&r.live)),
        ("home".into(), (false, false))
    );
    r
}

/// The console gets the focus, and KWin says that the game has no window any more.
fn closes(live: &Rc<Live>) {
    live.focus_changed(true);
    live.window_is_gone(live.comes_back.turn.get());
}

/// It stood there for more than a second, went away and was built up again.
#[test]
fn home_comes_in_when_the_window_closes_and_only_then() {
    let r = in_the_game();
    let live = &r.live;
    closes(live);
    assert_eq!(moment(live), (true, true));
    assert_eq!(live.get("Session", "has-running"), b(true));
    // the user goes on at once
    live.go("library", "", "");
    live.tracked(vec![]);
    assert_eq!(live.get("Session", "has-running"), b(false));
    assert_eq!(
        (page(live), moment(live)),
        ("library".into(), (false, false))
    );
}

#[test]
fn without_a_word_on_the_window_it_comes_in_at_the_end() {
    let r = in_the_game();
    let live = &r.live;
    live.tracked(vec![]);
    assert_eq!((page(live), moment(live)), ("home".into(), (true, true)));
}

/// The console was asked for, and the game was ended from there: a theme still hears that this was its end.
#[test]
fn home_that_stands_in_front_does_not_come_in() {
    let r = in_the_game();
    let live = &r.live;
    live.focus_changed(true);
    let earlier = Instant::now().checked_sub(STANDS);
    live.comes_back.front.set(earlier);
    live.tracked(vec![]);
    assert_eq!((page(live), moment(live)), ("home".into(), (false, true)));
}

#[test]
fn from_another_page_home_does_come_in() {
    let r = in_the_game();
    let live = &r.live;
    live.focus_changed(true);
    let earlier = Instant::now().checked_sub(STANDS);
    live.comes_back.front.set(earlier);
    live.go("library", "", "");
    live.tracked(vec![]);
    assert_eq!((page(live), moment(live)), ("home".into(), (true, true)));
}

/// A launcher closed, and the game itself came: that one has an end of its own.
#[test]
fn a_window_that_comes_again_begins_anew() {
    let r = in_the_game();
    let live = &r.live;
    let old = live.comes_back.turn.get();
    closes(live);
    live.start_is_over();
    live.focus_changed(false);
    // an answer from before says nothing
    live.window_is_gone(old);
    assert_eq!(moment(live), (false, false));
    live.tracked(vec![running()]);
    live.tracked(vec![]);
    assert_eq!(moment(live), (true, true));
}

/// Only a game that had the screen leaves it: not one whose window nobody saw, and not one beside whose window Home was in sight.
#[test]
fn only_a_game_that_had_the_screen_is_asked_about() {
    for (seen, asked) in [(Seen::Full, true), (Seen::Part, false)] {
        let r = started();
        let live = &r.live;
        let had = || live.launching.borrow().as_ref().unwrap().had_screen();
        assert!(!had());
        let token = live.launching.borrow().as_ref().unwrap().token;
        live.start_page_said(token, seen);
        assert!(!had(), "its start page is still there");
        live.start_page_goes();
        assert_eq!(had(), asked, "{seen:?}");
    }
}
