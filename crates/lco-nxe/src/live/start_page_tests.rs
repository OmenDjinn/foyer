//! A `Live` on a golden theme with games of the test's own. KWin is not asked here (the rig is a trial): the test says what is seen.
use super::*;
use crate::live::captures::tests::{Rig, rig_on};
use crate::live::unlocks::tests::game;

/// With the game 1 in the library, launched, and its processes there
pub(in crate::live) fn started() -> Rig {
    let r = rig_on("_golden-api144");
    let live = &r.live;
    *live.rows.borrow_mut() = vec![game(1, 0, false, false)];
    let row = live.made("game", &[("key", s("1"))]);
    live.values.borrow_mut().insert("1".to_owned(), row);
    live.launch("1");
    live.tracked(vec![running()]);
    r
}

pub(in crate::live) fn running() -> RunningGame {
    RunningGame {
        uuid: "game 1".into(),
        game_id: Some(1),
        wrapper_pid: u32::MAX,
        ..Default::default()
    }
}

impl Live {
    fn token(&self) -> u64 {
        self.launching.borrow().as_ref().unwrap().token
    }

    /// The page as it is some seconds later
    fn aged(&self, seconds: u64) {
        let earlier = Instant::now().checked_sub(Duration::from_secs(seconds));
        let mut launching = self.launching.borrow_mut();
        let l = launching.as_mut().unwrap();
        l.since = earlier.unwrap();
        l.page = Some(StartPage::new(earlier.unwrap()));
    }

    fn is_on_start_page(&self) -> bool {
        self.top().route == "splash"
    }
}

/// It used to go 40 seconds after the press, window or not.
#[test]
fn it_stays_while_the_game_has_no_window() {
    let r = started();
    let live = &r.live;
    assert!(live.is_on_start_page());
    live.aged(100);
    for _ in 0..3 {
        live.start_page_said(live.token(), Seen::Nothing);
        live.start_page_said(live.token(), Seen::Part);
    }
    assert!(live.is_on_start_page());
    assert_eq!(live.get("Session", "has-running"), b(true));
}

#[test]
fn home_comes_once_the_window_is_settled() {
    let r = started();
    let live = &r.live;
    live.start_page_said(live.token(), Seen::Full);
    assert!(live.is_on_start_page());
    // (the first look that saw it was asked for a while ago)
    let earlier = Instant::now().checked_sub(Duration::from_secs(9)).unwrap();
    let mut launching = live.launching.borrow_mut();
    let page = launching.as_mut().unwrap().page.as_mut().unwrap();
    *page = StartPage::new(earlier);
    assert_eq!(page.next(false, earlier), Next::Look);
    page.said(Seen::Full, earlier);
    drop(launching);
    live.start_page_said(live.token(), Seen::Full);
    assert_eq!(live.top().route, "home");
    assert_eq!(live.get("Nav", "previous-route"), s("splash"));
    // the game goes on
    assert_eq!(live.get("Session", "has-running"), b(true));
}

#[test]
fn a_word_about_an_earlier_start_counts_for_nothing() {
    let r = started();
    let live = &r.live;
    live.aged(200);
    live.start_page_said(live.token() + 1, Seen::Full);
    assert!(live.is_on_start_page());
    live.start_page_said(live.token(), Seen::Nothing);
    assert!(!live.is_on_start_page());
}

#[test]
fn b_ends_the_start_but_not_a_game_that_has_the_screen() {
    let r = started();
    let live = &r.live;
    live.start_page_said(live.token(), Seen::Part);
    live.call_off();
    assert!(live.is_called_off("1"));

    let r = started();
    let live = &r.live;
    live.start_page_said(live.token(), Seen::Full);
    live.call_off();
    assert!(!live.is_called_off("1"));
    assert!(!live.is_on_start_page());
    assert_eq!(live.get("Session", "has-running"), b(true));
}

#[test]
fn who_asks_for_the_console_gets_home() {
    let r = started();
    r.live.start_page_goes();
    assert_eq!(r.live.top().route, "home");
    // and only once: what is opened later stays
    r.live.go("settings", "", "");
    r.live.start_page_goes();
    assert_eq!(r.live.top().route, "settings");
}

#[test]
fn a_start_that_is_still_with_steam_keeps_its_page() {
    let r = rig_on("_golden-api144");
    let live = &r.live;
    *live.rows.borrow_mut() = vec![game(1, 0, false, false)];
    let row = live.made("game", &[("key", s("1"))]);
    live.values.borrow_mut().insert("1".to_owned(), row);
    live.launch("1");
    live.start_page_goes();
    assert!(live.is_on_start_page());
}

#[test]
fn what_steam_did_last_is_not_said_of_the_game() {
    let r = rig_on("_golden-api144");
    let live = &r.live;
    *live.rows.borrow_mut() = vec![game(1, 0, false, false)];
    let row = live.made("game", &[("key", s("1"))]);
    live.values.borrow_mut().insert("1".to_owned(), row);
    live.launch("1");
    let page = live.get("Session", "splash");
    let says = with(
        &page,
        &[("message", s("Steam is getting the game ready..."))],
    );
    live.put("Session", "splash", says);
    live.tracked(vec![running()]);
    let page = live.get("Session", "splash");
    assert_eq!(field(&page, "message"), s(""));
    assert_eq!(field(&page, "slow"), b(true));
}
