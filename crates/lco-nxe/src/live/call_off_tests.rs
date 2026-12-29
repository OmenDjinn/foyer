//! B on the page of a launch: a `Live` on a golden theme with games of the test's own. Nothing is started or ended here.
use super::*;
use crate::live::captures::tests::{Rig, rig_on};
use crate::live::unlocks::tests::game;
use bridge::{BridgeState, SteamAction};

/// With the games 1 and 2 in the library
fn rig() -> Rig {
    let r = rig_on("_golden-api144");
    *r.live.rows.borrow_mut() = [1, 2].map(|id| game(id, 0, false, false)).into();
    let mut values = r.live.values.borrow_mut();
    for key in ["1", "2"] {
        values.insert(key.to_owned(), r.live.made("game", &[("key", s(key))]));
    }
    drop(values);
    r
}

fn running(id: i64, steam: Option<SteamPhase>) -> RunningGame {
    RunningGame {
        uuid: format!("game {id}"),
        game_id: Some(id),
        steam,
        wrapper_pid: u32::MAX,
        ..Default::default()
    }
}

fn after(seconds: u64) -> Instant {
    Instant::now() + Duration::from_secs(seconds)
}

fn called_off(appid: Option<u32>, lutris: Asked) -> CalledOff {
    let now = Instant::now();
    CalledOff {
        key: "1".to_owned(),
        appid,
        from: now,
        since: now,
        there: false,
        busy: false,
        cancelled: None,
        ended: vec![],
        lutris,
    }
}

fn steam(actions: &[(&str, u32, &str)]) -> BridgeState {
    let one = |&(id, appid, action): &(&str, u32, &str)| SteamAction {
        id: id.to_owned(),
        appid,
        action: action.to_owned(),
        ..Default::default()
    };
    BridgeState {
        actions: actions.iter().map(one).collect(),
        ..Default::default()
    }
}

#[test]
fn what_comes_of_it_ends_once() {
    let mut c = called_off(None, Asked::AtWork);
    let mut l = vec![running(1, None), running(2, None)];
    let due = c.take(&mut l, Instant::now());
    assert_eq!(due, [running(1, None)]);
    assert_eq!(l, [running(2, None)]);
    // it is ending, and still not shown
    let mut l = vec![running(1, None)];
    assert_eq!(c.take(&mut l, Instant::now()), []);
    assert_eq!(l, []);
    // Steam is at work for it: there is no game yet that could be ended
    let mut c = called_off(Some(7), Asked::AtWork);
    let mut l = vec![running(1, Some(SteamPhase::Launching))];
    assert_eq!(c.take(&mut l, Instant::now()), []);
    assert_eq!(l, []);
    let mut l = vec![running(1, Some(SteamPhase::Playing))];
    assert_eq!(c.take(&mut l, Instant::now()).len(), 1);
}

#[test]
fn steam_is_told_once_for_each_launch() {
    let mut c = called_off(Some(7), Asked::HandedOver);
    let now = Instant::now();
    assert_eq!(c.steam_says(None, now), None);
    let of_others = steam(&[("a", 8, "LaunchApp"), ("b", 7, "VerifyApp")]);
    assert_eq!(c.steam_says(Some(&of_others), now), None);
    assert!(matches!(c.again(), Again::OnItsWay { .. }));
    let own = steam(&[("a", 8, "LaunchApp"), ("c", 7, "LaunchApp")]);
    assert_eq!(c.steam_says(Some(&own), now).as_deref(), Some("c"));
    assert_eq!(c.steam_says(Some(&own), now), None);
    assert_eq!(c.again(), Again::Wait);
    assert!(!c.is_over(after(60)));
    assert_eq!(c.steam_says(Some(&steam(&[])), now), None);
    assert!(!c.is_over(after(1)));
    assert!(c.is_over(after(5)));
}

#[test]
fn it_is_over_when_nothing_can_come() {
    // Lutris could not start it, or its game has ended
    assert!(called_off(None, Asked::Ended).is_over(Instant::now()));
    // Lutris is fetching something
    let c = called_off(None, Asked::AtWork);
    assert!(!c.is_over(after(1000)));
    assert!(c.is_over(after(3600)));
    // somebody else has it
    let c = called_off(None, Asked::HandedOver);
    assert!(!c.is_over(after(100)));
    assert!(c.is_over(after(200)));

    // the game was there, and Lutris notes it
    let mut c = called_off(None, Asked::AtWork);
    c.take(&mut vec![running(1, None)], Instant::now());
    c.lutris = Asked::Ended;
    assert!(!c.is_over(after(100)));
    c.take(&mut vec![], Instant::now());
    assert!(c.is_over(Instant::now()));
    c.lutris = Asked::HandedOver;
    assert!(!c.is_over(after(1)));
    assert!(c.is_over(after(5)));
}

impl Live {
    fn has_running(&self) -> bool {
        self.get("Session", "has-running") == b(true)
    }

    fn launching_key(&self) -> Option<String> {
        self.launching.borrow().as_ref().map(|l| l.key.clone())
    }

    fn is_asked(&self) -> bool {
        self.launching.borrow().as_ref().is_some_and(|l| l.asked)
    }
}

#[test]
fn a_game_that_comes_too_late_is_not_shown() {
    let r = rig();
    let live = &r.live;
    live.launch("1");
    assert_eq!(live.top().route, "splash");
    live.call_off();
    assert_eq!(live.top().route, "home");
    assert!(live.is_called_off("1"));
    // another one is started at once
    live.launch("2");
    assert_eq!(live.launching_key().as_deref(), Some("2"));
    live.tracked(vec![running(1, None)]);
    assert!(!live.has_running());
    assert_eq!(live.top().route, "splash");
    live.tracked(vec![running(1, None), running(2, None)]);
    assert_eq!(live.running_keys(), ["2"]);
    live.tracked(vec![running(2, None)]);
    live.lutris_ended("1", None);
    assert!(!live.is_called_off("1"));
    assert_eq!(live.running_keys(), ["2"]);
}

#[test]
fn a_game_that_is_there_already_goes_too() {
    let r = rig();
    let live = &r.live;
    live.launch("1");
    live.tracked(vec![running(1, None)]);
    assert!(live.has_running());
    live.call_off();
    assert!(!live.has_running());
    // the user is where they were: this is not the way back out of a game
    assert_eq!(live.top().route, "home");
    assert_eq!(live.get("Lco", "returning"), b(false));
    live.tracked(vec![]);
    assert_eq!(live.get("Lco", "returning"), b(false));
}

#[test]
fn a_game_in_front_is_not_called_off() {
    let r = rig();
    let live = &r.live;
    live.launch("1");
    live.tracked(vec![running(1, None)]);
    live.launching.borrow_mut().as_mut().unwrap().away = true;
    live.call_off();
    assert!(live.has_running());
    assert!(!live.is_called_off("1"));
}

#[test]
fn a_launch_lutris_does_not_know_is_just_forgotten() {
    let r = rig();
    let live = &r.live;
    live.launch("1");
    live.launching.borrow_mut().as_mut().unwrap().asked = false;
    live.call_off();
    assert!(!live.is_called_off("1"));
    // nor one that failed
    live.launch("1");
    live.lutris_ended("1", Some(1));
    live.call_off();
    assert!(!live.is_called_off("1"));
}

#[test]
fn wanted_again_while_it_is_on_its_way() {
    let r = rig();
    let live = &r.live;
    live.launch("1");
    live.call_off();
    live.launch("1");
    assert!(live.is_asked());
    assert!(!live.is_called_off("1"));
    live.tracked(vec![running(1, None)]);
    assert_eq!(live.running_keys(), ["1"]);
}

#[test]
fn wanted_again_while_it_ends() {
    let r = rig();
    let live = &r.live;
    live.launch("1");
    live.call_off();
    live.tracked(vec![running(1, None)]);
    live.launch("1");
    assert_eq!(live.launching_key().as_deref(), Some("1"));
    assert!(!live.is_asked());
    // this is the end of the first one, not the second one's
    live.tracked(vec![]);
    live.lutris_ended("1", None);
    assert!(live.is_asked());
    let splash = live.get("Session", "splash");
    assert_eq!(field(&splash, "failed"), b(false));
    live.tracked(vec![running(1, None)]);
    assert_eq!(live.running_keys(), ["1"]);
}
