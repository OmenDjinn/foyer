//! What InputPlumber hears of the games: a `Live` on a golden theme with games of the test's own.
use super::*;
use crate::live::captures::tests::{Rig, rig_on};
use crate::live::unlocks::tests::game;
use lco_core::tracker::SteamPhase;
use lco_desktop::profile_rows::ProfileOp;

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

/// No process has it.
const WRAPPER: u32 = u32::MAX;

fn running(id: i64, steam: Option<SteamPhase>) -> RunningGame {
    RunningGame {
        uuid: format!("game {id}"),
        game_id: Some(id),
        steam,
        wrapper_pid: WRAPPER,
        ..Default::default()
    }
}

fn app() -> RunningGame {
    RunningGame {
        uuid: "app:youtube".to_owned(),
        ..Default::default()
    }
}

impl Live {
    fn is_game_on(&self) -> bool {
        self.playing_now().is_on
    }

    fn has_asked(&self, ago: Duration) {
        for game in self.coming.borrow_mut().iter_mut() {
            game.asked = Instant::now().checked_sub(ago);
        }
    }

    fn launch_is_given_up(&self) {
        *self.launching.borrow_mut() = None;
    }
}

#[test]
fn a_game_counts_from_its_launch_to_its_end() {
    let r = rig();
    let live = &r.live;
    assert_eq!(live.playing_now(), Playing::default());
    live.launch("1");
    let on_its_way = Playing {
        is_on: true,
        ..Playing::default()
    };
    assert_eq!(live.playing_now(), on_its_way);

    // Steam updates it, for as long as it takes.
    live.has_asked(2 * LONGEST_START);
    live.tracked(vec![running(1, Some(SteamPhase::Launching))]);
    assert_eq!(live.playing_now(), on_its_way);
    // Steam goes on with it by itself.
    live.tracked(vec![]);
    assert_eq!(live.playing_now(), on_its_way);

    live.tracked(vec![running(1, None)]);
    let is_seen = Playing {
        processes: vec![WRAPPER],
        ..on_its_way
    };
    assert_eq!(live.playing_now(), is_seen);
    live.tracked(vec![]);
    assert_eq!(live.playing_now(), Playing::default());
}

#[test]
fn a_game_that_was_given_up_may_still_come() {
    let r = rig();
    let live = &r.live;
    live.launch("1");
    live.launch_is_given_up();
    assert!(live.is_game_on());
    live.has_asked(LONGEST_START);
    assert!(!live.is_game_on());

    // Not if Lutris was never asked for it
    live.launch("1");
    live.coming.borrow_mut()[0].asked = None;
    assert!(live.is_game_on());
    live.launch_is_given_up();
    assert!(!live.is_game_on());

    // nor if Lutris or Steam could not start it.
    live.launch("1");
    live.lutris_ended("1", Some(1));
    assert!(!live.is_game_on());
    live.launch_is_given_up();
    live.launch("1");
    live.lutris_ended("1", Some(0));
    assert!(live.is_game_on());
    live.steam_gave_up();
    assert!(!live.is_game_on());
}

#[test]
fn an_app_is_no_game() {
    let r = rig();
    let live = &r.live;
    live.tracked(vec![app()]);
    assert!(!live.is_game_on());
    // Steam goes on after the game.
    live.tracked(vec![app(), running(1, Some(SteamPhase::Idle))]);
    assert!(!live.is_game_on());
    live.tracked(vec![app(), running(1, Some(SteamPhase::Playing))]);
    assert!(live.is_game_on());
}

#[test]
fn one_game_that_only_knows_xbox_controllers_is_enough() {
    let r = rig();
    let live = &r.live;
    live.layout_profile_op(ProfileOp::PlaystationAsXbox {
        game: "lutris:game-2".to_owned(),
        name: String::new(),
        on: true,
    });
    let is_xbox_only = || live.playing_now().is_xbox_only;
    live.launch("1");
    assert!(!is_xbox_only());
    live.tracked(vec![running(1, None)]);
    assert!(!is_xbox_only());
    live.launch_is_given_up();
    live.launch("2");
    assert!(is_xbox_only());
    live.tracked(vec![running(1, None), running(2, None)]);
    assert!(is_xbox_only());
    live.tracked(vec![running(1, None)]);
    assert!(!is_xbox_only());
}

#[test]
fn steam_may_run_longer_than_its_game() {
    let mut game = running(1, None);
    game.window_pids = vec![103, 102, 101];
    game.starts = [(101, 9), (102, 5), (103, 7)].into();
    let processes = |game: &RunningGame| lasting_processes(game).collect::<Vec<_>>();
    assert_eq!(processes(&game), [WRAPPER, 102]);
    game.steam = Some(SteamPhase::Playing);
    assert_eq!(processes(&game), [102]);
}

#[test]
fn the_tick_is_in_place() {
    let watch = include_str!("../live.rs")
        .split("fn watch(")
        .nth(1)
        .unwrap();
    let watch = watch.split("\n    }\n").next().unwrap();
    assert!(watch.contains("self.playing_tick();"));
}
