//! Nothing is ended here (the rig is a trial): the test says what became of the processes. SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::live::captures::tests::Rig;
use crate::live::start_page::tests::{running, started};

const UUID: &str = "game 1";

fn runs(live: &Live) -> bool {
    live.get("Session", "has-running") == b(true)
}

/// (`Lco.starting`, `Lco.returning`)
fn coming_in(live: &Live) -> (bool, bool) {
    let says = |name: &str| live.get("Lco", name) == b(true);
    (says("starting"), says("returning"))
}

/// Was Lutris asked for the launch that is on its way?
fn is_asked(live: &Live) -> Option<bool> {
    live.launching.borrow().as_ref().map(|l| l.asked)
}

/// The game has the screen, and Home stands behind it.
fn in_the_game() -> Rig {
    let r = started();
    r.live.focus_changed(false);
    r.live.start_page_goes();
    assert!(runs(&r.live));
    r
}

/// The same game once more (the library was read anew meanwhile, and the one of this rig is empty)
fn launches(live: &Rc<Live>) {
    let row = live.made("game", &[("key", s("1"))]);
    live.values.borrow_mut().insert("1".to_owned(), row);
    live.launch("1");
}

fn with_processes(uuid: &str, starts: &[(u32, u64)]) -> RunningGame {
    RunningGame {
        uuid: uuid.to_owned(),
        starts: starts.iter().copied().collect(),
        ..running()
    }
}

/// It used to be there until its last process was gone: Home, the game's window again, a notice about it.
#[test]
fn it_counts_as_ended_from_the_moment_it_is_quit() {
    let r = in_the_game();
    let live = &r.live;
    live.quit_game(UUID);
    assert!(!runs(live));
    assert_eq!(coming_in(live), (true, true));
    // the user goes on at once, and the tracker sees its processes for a while
    live.go("library", "", "");
    live.tracked(vec![running()]);
    assert!(!runs(live));
    assert_eq!(live.keys_there(), ["1"], "nobody touches its files yet");
    live.quit_answer(UUID, &StopOutcome::Stopped);
    assert!(live.keys_there().is_empty());
    live.tracked(vec![]);
    assert!(!live.quit_there());
    assert_eq!(live.top().route, "library", "Home comes in once");
}

#[test]
fn only_the_game_the_question_was_about_is_quit() {
    let r = in_the_game();
    let live = &r.live;
    // it ended by itself while the question was up, and another one runs
    live.quit_game("game 2");
    assert!(runs(live) && !live.quit_there());
    let other = RunningGame {
        uuid: "game 2".into(),
        game_id: None,
        ..running()
    };
    live.tracked(vec![other.clone(), running()]);
    live.quit_game("game 2");
    assert_eq!(*live.running.borrow(), [running()]);
    // without a name it is the newest one
    live.quit_game("");
    assert!(live.running.borrow().is_empty());
    assert_eq!(live.quits.all.borrow().len(), 2);
}

#[test]
fn one_that_does_not_end_is_told_again_and_shown_in_the_end() {
    let r = in_the_game();
    let live = &r.live;
    live.quit_game(UUID);
    live.quit_answer(UUID, &StopOutcome::StillRunning);
    live.quit_answer(UUID, &StopOutcome::Refused(ALREADY_STOPPING.into()));
    assert!(!runs(live) && live.quit_goes_on());
    let long_ago = Instant::now().checked_sub(GIVE_UP);
    live.quits.all.borrow_mut()[0].since = long_ago.unwrap();
    live.quit_answer(UUID, &StopOutcome::StillRunning);
    assert!(runs(live) && !live.quit_there());
    // one that may not be stopped at all is shown at once
    live.quit_game(UUID);
    live.quit_answer(UUID, &StopOutcome::Refused("no".into()));
    assert!(runs(live) && !live.quit_there());
}

#[test]
fn the_same_game_is_started_when_the_one_before_is_gone() {
    let r = in_the_game();
    let live = &r.live;
    live.lutris_at_work("1");
    live.quit_game(UUID);
    launches(live);
    assert_eq!(is_asked(live), Some(false));
    live.tracked(vec![running()]);
    assert_eq!(
        live.top().route,
        "splash",
        "the old one is not taken for it"
    );
    live.quit_answer(UUID, &StopOutcome::Stopped);
    live.tracked(vec![]);
    assert_eq!(is_asked(live), Some(false), "its Lutris is still at work");
    live.lutris_ended("1", Some(0));
    assert_eq!(is_asked(live), Some(true));
    assert!(!live.quit_there());
    // the new one shows up
    live.tracked(vec![with_processes("another run", &[(5, 5)])]);
    assert!(runs(live));
}

#[test]
fn a_lutris_that_does_not_end_is_not_waited_for_for_ever() {
    let r = in_the_game();
    let live = &r.live;
    live.lutris_at_work("1");
    live.quit_game(UUID);
    launches(live);
    live.quit_answer(UUID, &StopOutcome::AlreadyClosed);
    let long_ago = Instant::now().checked_sub(LUTRIS_ENDS);
    live.quits.all.borrow_mut()[0].gone = long_ago;
    live.quit_look();
    assert_eq!(is_asked(live), Some(true));
}

/// A game of Steam has the same name in the tracker's list every time.
#[test]
fn a_new_run_with_its_name_is_told_apart_by_its_processes() {
    let mut q = Quitting {
        game: with_processes("steam:7", &[(10, 100), (11, 101)]),
        since: Instant::now(),
        gone: None,
    };
    let late = with_processes("steam:7", &[(12, 102)]);
    assert!(q.is_it(&late), "a process it still starts");
    q.gone = Some(Instant::now());
    assert!(!q.is_it(&late));
    assert!(q.is_it(&with_processes("steam:7", &[(11, 101)])));
    assert!(!q.is_it(&with_processes("steam:7", &[(11, 999)])));
}
