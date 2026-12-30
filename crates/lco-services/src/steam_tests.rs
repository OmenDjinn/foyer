use super::*;

use lco_core::steam_bridge::{Eula, StartOption, SteamAction};
use lco_core::tracker::RunningGame;

const T0: u64 = 1_000_000;

fn state(at: u64, a: Vec<SteamAction>) -> BridgeState {
    BridgeState {
        v: 1,
        at,
        actions: a,
        ..Default::default()
    }
}

fn eula_action() -> SteamAction {
    SteamAction {
        id: "7".into(),
        appid: 1091500,
        action: "LaunchApp".into(),
        task: "ShowEula".into(),
        request: Some("ShowEula".into()),
        eulas: vec![Eula {
            id: "e".into(),
            version: 1,
            url: "u".into(),
            text: "You agree.".into(),
        }],
        ..Default::default()
    }
}

fn shader_action(done: u64, total: u64) -> SteamAction {
    SteamAction {
        id: "8".into(),
        appid: 1091500,
        action: "LaunchApp".into(),
        task: bridge::SHADER_TASK.into(),
        done,
        total,
        ..Default::default()
    }
}

fn look(m: &mut Machine, now: u64, active: bool, st: Option<&BridgeState>) -> Vec<Fx> {
    m.tick(&Input {
        now,
        active,
        playing: false,
        name: "Hades",
        state: st,
    })
}

fn shows(fx: &[Fx]) -> Option<&View> {
    fx.iter()
        .find_map(|f| if let Fx::Show(v) = f { Some(v) } else { None })
}

#[test]
fn an_agreement_without_text_has_no_accept() {
    let mut m = Machine::default();
    let mut a = eula_action();
    a.eulas.clear();
    let st = state(T0, vec![a]);
    let fx = look(&mut m, T0, true, Some(&st));
    let v = shows(&fx).expect("the page");
    assert_eq!(v.buttons, ["Decline", "Open in Steam"]);
    // the first button is Decline, never Accept
    let fx = m.pick(0, T0 + 100);
    assert!(fx.contains(&Fx::CancelLaunch));
    assert!(!fx.iter().any(|f| matches!(
        f,
        Fx::Answer {
            answer: Answer::EulaAccept,
            ..
        }
    )));
}

#[test]
fn the_agreement_comes_up_and_accept_is_the_users_press() {
    let mut m = Machine::default();
    let st = state(T0, vec![eula_action()]);
    let fx = look(&mut m, T0, true, Some(&st));
    let v = shows(&fx).expect("the page");
    assert_eq!(v.kind, Kind::Eula);
    assert!(v.body.contains("You agree."));
    assert_eq!(v.buttons, ["Accept", "Decline", "Open in Steam"]);
    assert!(fx.contains(&Fx::Raise));
    assert!(fx.contains(&Fx::Hide {
        on: true,
        alive: true
    }));
    // looking again changes nothing and never answers
    assert!(
        look(
            &mut m,
            T0 + 300,
            true,
            Some(&state(T0 + 300, vec![eula_action()]))
        )
        .is_empty()
    );
    let fx = m.pick(0, T0 + 400);
    assert_eq!(
        fx,
        vec![Fx::Answer {
            action_id: "7".into(),
            answer: Answer::EulaAccept
        }]
    );
    // while the answer is on its way the page is not made again
    assert!(
        look(
            &mut m,
            T0 + 700,
            true,
            Some(&state(T0 + 700, vec![eula_action()]))
        )
        .is_empty()
    );
    // the action goes: a leftover answer is removed, then all is quiet
    let fx = look(&mut m, T0 + 1000, true, Some(&state(T0 + 1000, vec![])));
    assert_eq!(fx, vec![Fx::ClearAnswer]);
}

#[test]
fn decline_cancels_the_launch_and_b_is_decline() {
    let mut m = Machine::default();
    let st = state(T0, vec![eula_action()]);
    let v = shows(&look(&mut m, T0, true, Some(&st))).cloned().unwrap();
    assert_eq!(v.cancel_index, 1);
    let fx = m.pick(v.cancel_index, T0 + 10);
    assert_eq!(
        fx,
        vec![
            Fx::Answer {
                action_id: "7".into(),
                answer: Answer::EulaDecline
            },
            Fx::CancelLaunch
        ]
    );
}

#[test]
fn nothing_accepts_without_a_press() {
    let mut m = Machine::default();
    for k in 0..40 {
        let at = T0 + k * 300;
        let fx = look(&mut m, at, true, Some(&state(at, vec![eula_action()])));
        assert!(!fx.iter().any(|f| matches!(f, Fx::Answer { .. })));
    }
}

#[test]
fn open_in_steam_shows_steam_and_leaves_the_page_down() {
    let mut m = Machine::default();
    let st = state(T0, vec![eula_action()]);
    look(&mut m, T0, true, Some(&st));
    assert_eq!(m.pick(2, T0 + 5), vec![Fx::ShowSteam]);
    let fx = look(
        &mut m,
        T0 + 300,
        true,
        Some(&state(T0 + 300, vec![eula_action()])),
    );
    assert!(fx.is_empty(), "{fx:?}");
    // the agreement is over: hiding resumes
    let fx = look(&mut m, T0 + 600, true, Some(&state(T0 + 600, vec![])));
    assert_eq!(
        fx,
        vec![Fx::Hide {
            on: true,
            alive: true
        }]
    );
}

#[test]
fn shaders_show_progress_and_skip_answers() {
    let mut m = Machine::default();
    let fx = look(
        &mut m,
        T0,
        true,
        Some(&state(T0, vec![shader_action(2, 8)])),
    );
    let v = shows(&fx).cloned().unwrap();
    assert_eq!(v.kind, Kind::Shaders);
    assert!((v.progress - 0.25).abs() < 1e-9);
    assert!(v.body.contains("2 of 8"));
    // progress moves: the same page is updated
    let fx = look(
        &mut m,
        T0 + 300,
        true,
        Some(&state(T0 + 300, vec![shader_action(4, 8)])),
    );
    assert!(matches!(fx.as_slice(), [Fx::Update(v)] if (v.progress - 0.5).abs() < 1e-9));
    assert_eq!(
        m.pick(0, T0 + 400),
        vec![Fx::Answer {
            action_id: "8".into(),
            answer: Answer::SkipShaders
        }]
    );
}

#[test]
fn the_shader_page_has_skip_and_cancel_launch_only() {
    let mut m = Machine::default();
    let fx = look(
        &mut m,
        T0,
        true,
        Some(&state(T0, vec![shader_action(1, 8)])),
    );
    let v = shows(&fx).cloned().unwrap();
    assert_eq!(v.buttons, vec!["Skip", "Cancel launch"]);
    assert_eq!(v.default_index, 0);
    // B is no button: it does nothing
    assert!(v.cancel_index >= v.buttons.len());
    assert_eq!(
        m.pick(1, T0 + 10),
        vec![
            Fx::Answer {
                action_id: "8".into(),
                answer: Answer::Cancel
            },
            Fx::CancelLaunch
        ]
    );
}

#[test]
fn the_page_closes_when_the_action_ends_or_the_game_stops() {
    let mut m = Machine::default();
    look(
        &mut m,
        T0,
        true,
        Some(&state(T0, vec![shader_action(1, 8)])),
    );
    let fx = look(&mut m, T0 + 300, true, Some(&state(T0 + 300, vec![])));
    assert_eq!(fx, vec![Fx::Close]);
    look(
        &mut m,
        T0 + 600,
        true,
        Some(&state(T0 + 600, vec![eula_action()])),
    );
    let fx = look(&mut m, T0 + 900, false, None);
    assert_eq!(
        fx,
        vec![
            Fx::Close,
            Fx::Hide {
                on: false,
                alive: false
            }
        ]
    );
}

/// Steam asks which way to start a game that has a regular and a VR start.
fn start_action(start: Option<u32>) -> SteamAction {
    let way = |index, kind, token: &str| StartOption {
        index,
        kind,
        vr: kind == 16,
        token: format!("#Steam_LaunchOption_{token}"),
        text: "Steam's words".into(),
    };
    SteamAction {
        id: "9".into(),
        appid: 1_234_560,
        action: "LaunchApp".into(),
        task: bridge::START_REQUEST.into(),
        request: Some(bridge::START_REQUEST.into()),
        // (Steam's indexes need not begin at 0)
        starts: vec![way(3, 1, "Game"), way(5, 16, "openxr")],
        start,
        ..Default::default()
    }
}

/// The page is up at `T0`.
fn asked(start: Option<u32>) -> (Machine, View) {
    let mut m = Machine::default();
    let st = state(T0, vec![start_action(start)]);
    let fx = look(&mut m, T0, true, Some(&st));
    assert!(fx.contains(&Fx::Raise));
    let v = shows(&fx).cloned().expect("the page");
    (m, v)
}

fn chosen(index: u32, remember: bool) -> Vec<Fx> {
    vec![Fx::Answer {
        action_id: "9".into(),
        answer: Answer::LaunchOption { index, remember },
    }]
}

#[test]
fn a_game_with_two_starts_asks_how() {
    let (m, v) = asked(None);
    assert_eq!(v.kind, Kind::Start);
    assert_eq!((v.appid, v.tiles, v.always), (1_234_560, true, Some(false)));
    let labels: Vec<&str> = v.starts.iter().map(|w| w.label.as_str()).collect();
    assert_eq!(labels, ["Play", "Play in VR"]);
    // an older theme has the same as buttons, B is the last one
    assert_eq!(v.buttons, ["Play", "Play in VR", "Cancel launch"]);
    assert_eq!((v.default_index, v.cancel_index), (0, 2));
    assert!(v.body.contains("Hades") && v.game == "Hades");
    assert!(m.starts_at(0) && m.starts_at(1) && !m.starts_at(2));
}

#[test]
fn each_way_starts_the_game_with_steams_own_index() {
    for (i, index) in [(0, 3), (1, 5)] {
        let (mut m, _) = asked(None);
        assert_eq!(m.pick(i, T0 + 10), chosen(index, false));
        // on its way: the page is not made again
        let at = T0 + 300;
        let st = state(at, vec![start_action(None)]);
        assert!(look(&mut m, at, true, Some(&st)).is_empty());
    }
}

#[test]
fn b_calls_the_launch_off_and_chooses_nothing() {
    for i in [2, 7] {
        let (mut m, _) = asked(None);
        assert_eq!(
            m.pick(i, T0 + 10),
            [
                Fx::Answer {
                    action_id: "9".into(),
                    answer: Answer::Cancel
                },
                Fx::CancelLaunch
            ]
        );
    }
}

#[test]
fn the_box_is_ticked_and_goes_with_the_choice() {
    let (mut m, _) = asked(None);
    let fx = m.set_always(true);
    assert!(matches!(fx.as_slice(), [Fx::Update(v)] if v.always == Some(true)));
    assert!(m.set_always(true).is_empty(), "it is ticked already");
    // the next looks keep it, also when something took the page down
    let again = |m: &mut Machine, at| look(m, at, true, Some(&state(at, vec![start_action(None)])));
    assert!(again(&mut m, T0 + 300).is_empty());
    m.gone();
    let v = shows(&again(&mut m, T0 + 600)).cloned().unwrap();
    assert_eq!(v.always, Some(true));
    assert_eq!(m.pick(1, T0 + 700), chosen(5, true));

    // off again
    let (mut m, _) = asked(None);
    m.set_always(true);
    m.set_always(false);
    assert_eq!(m.pick(1, T0 + 10), chosen(5, false));

    // the next launch is another question
    let mut next = start_action(None);
    next.id = "10".into();
    m.set_always(true);
    let v = shows(&look(
        &mut m,
        T0 + 900,
        true,
        Some(&state(T0 + 900, vec![next])),
    ))
    .cloned()
    .unwrap();
    assert_eq!(v.always, Some(false));
}

#[test]
fn a_start_steam_remembers_is_ticked_and_in_front() {
    let (mut m, v) = asked(Some(5));
    assert_eq!((v.default_index, v.always), (1, Some(true)));
    assert!(matches!(m.set_always(false).as_slice(), [Fx::Update(_)]));
    assert_eq!(m.pick(0, T0 + 10), chosen(3, false));
    // one that is none of the options is none
    let (_, v) = asked(Some(4));
    assert_eq!((v.default_index, v.always), (0, Some(false)));
}

#[test]
fn only_this_page_has_the_box() {
    let mut m = Machine::default();
    assert!(m.set_always(true).is_empty(), "no page");
    let st = state(T0, vec![shader_action(1, 8)]);
    let v = shows(&look(&mut m, T0, true, Some(&st))).cloned().unwrap();
    assert_eq!((v.always, v.starts.len()), (None, 0));
    assert!(m.set_always(true).is_empty());
    assert!(!m.starts_at(0));
    // B on the shader page is no button: nothing about the page changes
    assert!(m.pick(2, T0 + 5).is_empty());
    let st = state(T0 + 300, vec![shader_action(1, 8)]);
    assert!(look(&mut m, T0 + 300, true, Some(&st)).is_empty());
}

#[test]
fn steam_asks_itself_when_the_page_cannot() {
    // the options could not be read
    let mut m = Machine::default();
    let mut a = start_action(None);
    a.starts.clear();
    let fx = look(&mut m, T0, true, Some(&state(T0, vec![a])));
    assert_eq!(fx, [Fx::ShowSteam]);
    // or the choice had no effect
    let (mut m, _) = asked(None);
    m.pick(0, T0);
    let at = T0 + TAKE_MS;
    let fx = look(&mut m, at, true, Some(&state(at, vec![start_action(None)])));
    assert_eq!(fx, [Fx::ShowSteam]);
    // Steam goes on (its next task is no question): the console hides it again
    let fx = look(
        &mut m,
        at + 300,
        true,
        Some(&state(
            at + 300,
            vec![SteamAction {
                id: "9".into(),
                task: "CreatingProcess".into(),
                ..Default::default()
            }],
        )),
    );
    assert_eq!(
        fx,
        [
            Fx::ClearAnswer,
            Fx::Hide {
                on: true,
                alive: true
            }
        ]
    );
}

#[test]
fn the_dialogs_are_known_by_their_ids() {
    for k in [Kind::Eula, Kind::Shaders, Kind::Start] {
        assert!(Kind::is_dialog(k.dialog_id()));
    }
    assert!(!Kind::is_dialog("stop") && !Kind::is_dialog(""));
}

#[test]
fn a_sent_answer_is_cleared_when_the_action_ends() {
    let mut m = Machine::default();
    look(
        &mut m,
        T0,
        true,
        Some(&state(T0, vec![shader_action(1, 8)])),
    );
    m.pick(0, T0 + 100);
    let fx = look(&mut m, T0 + 400, true, Some(&state(T0 + 400, vec![])));
    assert_eq!(fx, vec![Fx::ClearAnswer]);
    assert!(look(&mut m, T0 + 700, true, Some(&state(T0 + 700, vec![]))).is_empty());
    look(
        &mut m,
        T0 + 1000,
        true,
        Some(&state(T0 + 1000, vec![shader_action(1, 8)])),
    );
    m.pick(0, T0 + 1100);
    let fx = look(&mut m, T0 + 1200, false, None);
    assert!(fx.contains(&Fx::ClearAnswer), "{fx:?}");
}

#[test]
fn an_answer_without_effect_shows_steam_after_ten_seconds() {
    let mut m = Machine::default();
    look(
        &mut m,
        T0,
        true,
        Some(&state(T0, vec![shader_action(1, 8)])),
    );
    m.pick(0, T0 + 100);
    let at = T0 + 100 + TAKE_MS - 1;
    assert!(
        look(
            &mut m,
            at,
            true,
            Some(&state(at, vec![shader_action(1, 8)]))
        )
        .is_empty()
    );
    let at = T0 + 100 + TAKE_MS;
    let fx = look(
        &mut m,
        at,
        true,
        Some(&state(at, vec![shader_action(1, 8)])),
    );
    assert_eq!(fx, vec![Fx::ShowSteam]);
    // only once
    let at = at + 300;
    assert!(
        look(
            &mut m,
            at,
            true,
            Some(&state(at, vec![shader_action(1, 8)]))
        )
        .is_empty()
    );
}

#[test]
fn a_request_the_console_cannot_answer_shows_steam_once() {
    let mut m = Machine::default();
    let a = SteamAction {
        id: "9".into(),
        appid: 1,
        request: Some("ShowEulaUnavailable".into()),
        ..Default::default()
    };
    let fx = look(&mut m, T0, true, Some(&state(T0, vec![a.clone()])));
    assert_eq!(fx, vec![Fx::ShowSteam]);
    assert!(look(&mut m, T0 + 300, true, Some(&state(T0 + 300, vec![a]))).is_empty());
}

#[test]
fn a_dead_plugin_hides_in_the_careful_mode_and_shows_no_page() {
    let mut m = Machine::default();
    let fx = look(&mut m, T0, true, None);
    assert_eq!(
        fx,
        vec![Fx::Hide {
            on: true,
            alive: false
        }]
    );
    // a stale file counts as dead
    let st = state(T0 - 20_000, vec![eula_action()]);
    assert!(look(&mut m, T0 + 300, true, Some(&st)).is_empty());
    // it comes back: the mode changes, the page comes
    let st = state(T0 + 600, vec![eula_action()]);
    let fx = look(&mut m, T0 + 600, true, Some(&st));
    assert!(shows(&fx).is_some());
    assert!(fx.contains(&Fx::Hide {
        on: true,
        alive: true
    }));
}

#[test]
fn the_page_is_made_again_when_something_took_it_down() {
    let mut m = Machine::default();
    let st = state(T0, vec![eula_action()]);
    look(&mut m, T0, true, Some(&st));
    m.gone();
    let fx = look(
        &mut m,
        T0 + 300,
        true,
        Some(&state(T0 + 300, vec![eula_action()])),
    );
    assert!(shows(&fx).is_some());
}

#[test]
fn a_failed_write_shows_steam() {
    let mut m = Machine::default();
    look(&mut m, T0, true, Some(&state(T0, vec![eula_action()])));
    m.pick(0, T0 + 10);
    assert_eq!(m.failed(), vec![Fx::ShowSteam]);
}

/// The answers reach the file the plugin reads, with the name the plugin knows.
#[test]
fn the_answers_are_written_as_the_plugin_reads_them() {
    let d = std::env::temp_dir().join(format!("lco-steam-page-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let mut m = Machine::default();
    let mut got: Vec<(String, String)> = vec![];
    let mut run = |m: &mut Machine, st: BridgeState, press: usize, t: u64| {
        look(m, t, true, Some(&st));
        for f in m.pick(press, t) {
            if let Fx::Answer { action_id, answer } = f {
                bridge::answer(&d, &action_id, answer).unwrap();
                let j: serde_json::Value = serde_json::from_str(
                    &std::fs::read_to_string(d.join(bridge::ANSWER_FILE)).unwrap(),
                )
                .unwrap();
                got.push((
                    j["id"].as_str().unwrap().into(),
                    j["do"].as_str().unwrap().into(),
                ));
            }
        }
    };
    run(&mut m, state(T0, vec![eula_action()]), 0, T0);
    let mut m2 = Machine::default();
    run(&mut m2, state(T0, vec![eula_action()]), 1, T0);
    let mut m3 = Machine::default();
    run(&mut m3, state(T0, vec![shader_action(1, 2)]), 0, T0);
    let mut m4 = Machine::default();
    run(&mut m4, state(T0, vec![start_action(None)]), 1, T0);
    assert_eq!(
        got,
        [
            ("7".to_string(), "eula-accept".to_string()),
            ("7".to_string(), "eula-decline".to_string()),
            ("8".to_string(), "skip-shaders".to_string()),
            ("9".to_string(), "launch-option".to_string()),
        ]
    );
    let _ = std::fs::remove_dir_all(&d);
}

/// While the game plays a dead plugin never gets the mode that raises unknown Steam windows.
#[test]
fn a_dead_plugin_does_not_raise_steam_over_the_playing_game() {
    let mut m = Machine::default();
    let hides = |fx: &[Fx]| -> Vec<(bool, bool)> {
        fx.iter()
            .filter_map(|f| match f {
                Fx::Hide { on, alive } => Some((*on, *alive)),
                _ => None,
            })
            .collect()
    };
    // launching, plugin dead: the mode that raises unknown windows (logins, errors)
    let fx = look(&mut m, T0, true, None);
    assert_eq!(hides(&fx), [(true, false)]);
    // playing: the quiet mode, and it is asked for once
    let play = |m: &mut Machine, now| {
        m.tick(&Input {
            now,
            active: true,
            playing: true,
            name: "Hades",
            state: None,
        })
    };
    assert_eq!(hides(&play(&mut m, T0 + 300)), [(true, true)]);
    assert!(hides(&play(&mut m, T0 + 600)).is_empty());
}

fn group(id: i64, wrapper: u32) -> RunningGame {
    RunningGame {
        game_id: Some(id),
        name: "Cyberpunk 2077".into(),
        wrapper_pid: wrapper,
        steam_appid: Some(1091500),
        steam: Some(lco_core::tracker::SteamPhase::Launching),
        ..Default::default()
    }
}

/// Steam updating the game is not the game: the launch waits, and only the game's own process
/// makes it a running game.
#[test]
fn a_steam_group_without_its_game_keeps_the_launch_waiting() {
    let g = group(49, 10925);
    let alive = |_| true;
    assert_eq!(
        steam_step("49", &[g.clone()], &[], &[], alive),
        SteamStep::Waiting
    );
    assert_eq!(
        steam_step("49", &[g.clone()], &[], &[g.clone()], alive),
        SteamStep::Waiting
    );
    let mut playing = g.clone();
    playing.steam = Some(lco_core::tracker::SteamPhase::Playing);
    assert_eq!(
        steam_step("49", &[], &[playing], &[g.clone()], alive),
        SteamStep::Nothing
    );
    // another game's Steam group is not this launch's
    assert_eq!(
        steam_step("50", &[g.clone()], &[], &[g], alive),
        SteamStep::Nothing
    );
}

/// The group goes: Steam dropped the launch while it still runs, or handed it over / quit.
#[test]
fn a_steam_group_that_goes_gives_up_or_hands_over() {
    let g = group(49, 10925);
    assert_eq!(
        steam_step("49", &[], &[], &[g.clone()], |p| p == 10925),
        SteamStep::GaveUp
    );
    assert_eq!(
        steam_step("49", &[], &[], &[g.clone()], |_| false),
        SteamStep::HandedOver
    );
    // a launch Steam never worked on stays the old way
    assert_eq!(
        steam_step("49", &[], &[], &[], |_| true),
        SteamStep::Nothing
    );
    let mut lutris = g;
    lutris.game_id = None;
    assert_eq!(
        steam_step("49", &[], &[], &[lutris], |_| true),
        SteamStep::Nothing
    );
}

fn task(appid: u32, task: &str, done: u64, total: u64) -> SteamAction {
    SteamAction {
        id: "9".into(),
        appid,
        action: "LaunchApp".into(),
        task: task.into(),
        done,
        total,
        ..Default::default()
    }
}

/// The splash says what Steam does for the game.
#[test]
fn the_splash_says_what_steam_does() {
    let say = |s: Option<BridgeState>, appid| preparing_text(s.as_ref(), appid, T0);
    assert_eq!(say(None, Some(1091500)), "Steam is starting...");
    // a plugin that stopped beating is Steam (re)starting
    let old = state(T0 - 60_000, vec![task(1091500, "DownloadingDepots", 0, 0)]);
    assert_eq!(say(Some(old), Some(1091500)), "Steam is starting...");
    assert_eq!(
        say(Some(state(T0, vec![])), Some(1091500)),
        "Waiting for Steam..."
    );
    assert_eq!(
        say(
            Some(state(T0, vec![task(1091500, "DownloadingDepots", 0, 0)])),
            Some(1091500)
        ),
        "Steam is updating the game..."
    );
    assert_eq!(
        say(
            Some(state(T0, vec![task(1091500, "SynchronizingCloud", 0, 0)])),
            Some(1091500)
        ),
        "Steam is syncing the saves..."
    );
    assert_eq!(
        say(
            Some(state(
                T0,
                vec![task(1091500, "ProcessingShaderCache", 25, 100)]
            )),
            Some(1091500)
        ),
        "Steam is processing shaders... 25%"
    );
    assert_eq!(
        say(
            Some(state(T0, vec![task(1091500, "CreatingProcess", 0, 0)])),
            Some(1091500)
        ),
        "Steam is getting the game ready..."
    );
    // another game's work is not this one's; a launch without an appid takes any
    let other = state(T0, vec![task(570, "DownloadingDepots", 0, 0)]);
    assert_eq!(
        say(Some(other.clone()), Some(1091500)),
        "Waiting for Steam..."
    );
    assert_eq!(say(Some(other), None), "Steam is updating the game...");
    // a broken count is left out
    assert_eq!(
        say(
            Some(state(
                T0,
                vec![task(1091500, "ProcessingShaderCache", 9, 3)]
            )),
            Some(1091500)
        ),
        "Steam is processing shaders..."
    );
}

#[test]
fn appid_from_service_id_or_game_file() {
    assert_eq!(appid_of("1091500", None), Some(1091500));
    assert_eq!(appid_of(" 1091500 ", None), Some(1091500));
    // the game file wins when the two disagree: its appid is the one Lutris starts
    assert_eq!(appid_of("5", Some("730")), Some(730));
    assert_eq!(appid_of("", Some("13478075053870415872")), Some(3138108890));
    assert_eq!(appid_of("abc", Some("730")), Some(730));
    // a game file without a usable appid leaves the service id
    assert_eq!(appid_of("1091500", Some("junk")), Some(1091500));
    assert_eq!(appid_of("", None), None);
    assert_eq!(appid_of("", Some("junk")), None);
}

/// A Lutris game file in a temp folder.
fn game_file(dir: &std::path::Path, name: &str, text: &str) -> std::path::PathBuf {
    let p = dir.join(name);
    std::fs::write(&p, text).unwrap();
    p
}

#[test]
fn a_library_row_and_steam() {
    let tmp = tempfile::tempdir().unwrap();
    let on = |appid: Option<u32>| SteamGame {
        through_steam: true,
        appid,
    };
    let off = |appid: Option<u32>| SteamGame {
        through_steam: false,
        appid,
    };
    // an installed Steam game: its file names the same appid as the row
    let broforce = game_file(tmp.path(), "broforce.yml", "game:\n  appid: '274190'\n");
    assert_eq!(
        steam_game("steam", "steam", "274190", Some(&broforce)),
        on(Some(274190))
    );
    // a non-Steam shortcut: runner steam, no service, no service id; the file holds the 64-bit id
    let shortcut = game_file(
        tmp.path(),
        "shortcut.yml",
        "game:\n  appid: '13478075053870415872'\n",
    );
    assert_eq!(
        steam_game("steam", "", "", Some(&shortcut)),
        on(Some(3138108890))
    );
    // a Steam-runner row without a game file is still started through Steam
    assert_eq!(steam_game("steam", "steam", "730", None), on(Some(730)));
    assert_eq!(steam_game("steam", "", "", None), on(None));
    // a game Lutris starts without Steam (both keys, as Lutris's steam runner asks)
    let drm_free = game_file(
        tmp.path(),
        "drm-free.yml",
        "game:\n  appid: '620'\n  run_without_steam: true\n  steamless_binary: /games/x/x.exe\n",
    );
    assert_eq!(
        steam_game("steam", "steam", "620", Some(&drm_free)),
        off(Some(620))
    );
    // one key alone does not: Lutris still starts it through Steam
    let half = game_file(
        tmp.path(),
        "half.yml",
        "game:\n  appid: '620'\n  run_without_steam: true\n",
    );
    assert_eq!(
        steam_game("steam", "steam", "620", Some(&half)),
        on(Some(620))
    );
    // a row of the Steam service that is not installed (no runner): not started, but it has an appid
    assert_eq!(steam_game("", "steam", "1091500", None), off(Some(1091500)));
    // the service id of another store is no Steam appid
    assert_eq!(steam_game("wine", "gog", "1207658924", None), off(None));
    assert_eq!(steam_game("linux", "", "", None), off(None));
    // another runner never reads a game file, whatever is passed
    assert_eq!(
        steam_game("wine", "gog", "1207658924", Some(&broforce)),
        off(None)
    );
}

#[test]
fn the_tracker_gets_the_appid_of_a_shortcut_from_its_game_file() {
    let tmp = tempfile::tempdir().unwrap();
    game_file(
        tmp.path(),
        "sparking.yml",
        "game:\n  appid: '13478075053870415872'\n",
    );
    game_file(tmp.path(), "other.yml", "game:\n  appid: '7'\n");
    let row = |runner: &str, service: &str, id: &str, config: &str| lco_core::library::Game {
        runner: runner.into(),
        service: service.into(),
        service_id: id.into(),
        configpath: config.into(),
        ..lco_core::library::Game::fake(1, "G")
    };
    let rows = vec![
        row("steam", "", "", "sparking"),
        row("steam", "steam", "620", "other"), // its own appid stays, the file is not read
        row("steam", "", "", "gone"),
        row("wine", "gog", "12", "other"),
    ];
    let got = with_appids(rows, &|c| Some(tmp.path().join(format!("{c}.yml"))));
    let ids: Vec<_> = got
        .iter()
        .map(|g| (g.service.as_str(), g.service_id.as_str()))
        .collect();
    assert_eq!(
        ids,
        [
            ("steam", "3138108890"),
            ("steam", "620"),
            ("", ""),
            ("gog", "12")
        ]
    );
}

#[test]
fn first_step_table() {
    use FirstStep::*;
    // a game started without Steam never waits
    assert_eq!(first_step(false, false, false), CallLutris);
    assert_eq!(first_step(false, true, true), CallLutris);
    // started through Steam (a shortcut too: see `a_library_row_and_steam`) while Steam is closed
    assert_eq!(first_step(true, false, false), StartAndWait);
    assert_eq!(first_step(true, false, true), StartAndWait);
    assert_eq!(first_step(true, true, true), WaitOnly);
    assert_eq!(first_step(true, true, false), CallLutris);
}

#[test]
fn ready_step_table() {
    use ReadyStep::*;
    use lco_core::steam_start::Ready;
    for ready in [Ready::Plugin, Ready::SteamOnly, Ready::NoSteam] {
        for launcher in [true, false] {
            assert_eq!(ready_step(false, ready, launcher), Ignore);
        }
    }
    assert_eq!(ready_step(true, Ready::NoSteam, true), Fail);
    assert_eq!(ready_step(true, Ready::NoSteam, false), Fail);
    assert_eq!(ready_step(true, Ready::SteamOnly, true), CallLutris);
    assert_eq!(ready_step(true, Ready::Plugin, true), CallLutris);
    assert_eq!(ready_step(true, Ready::Plugin, false), NoLauncher);
    assert_eq!(ready_step(true, Ready::SteamOnly, false), NoLauncher);
}

#[test]
fn the_splash_says_that_steam_waits_for_a_sign_in() {
    assert_eq!(sign_in_message(STARTING_STEAM, true), Some(SIGN_IN_TEXT));
    assert_eq!(sign_in_message(SIGN_IN_TEXT, false), Some(STARTING_STEAM));
    assert_eq!(SIGN_IN_TEXT, "Steam is waiting for you to sign in.");
    // any other message stays
    assert_eq!(sign_in_message("", true), None);
    assert_eq!(sign_in_message("Steam did not start.", false), None);
}

#[test]
fn steam_is_shown_once_for_a_sign_in_and_hidden_again_after() {
    let mut m = Machine::default();
    let look = |m: &mut Machine| {
        m.tick(&Input {
            now: 1,
            active: true,
            playing: false,
            name: "Hades",
            state: None,
        })
    };
    assert!(matches!(look(&mut m)[..], [Fx::Hide { on: true, .. }]));
    assert_eq!(m.sign_in(Some(1)), vec![Fx::ShowSteam]);
    assert_eq!(m.sign_in(Some(1)), vec![]);
    // no prompt in the bridge: Steam must not be hidden again meanwhile
    assert_eq!(look(&mut m), vec![]);
    assert_eq!(look(&mut m), vec![]);
    assert_eq!(m.sign_in(None), vec![Fx::Raise]);
    assert_eq!(m.sign_in(None), vec![]);
    assert!(matches!(look(&mut m)[..], [Fx::Hide { on: true, .. }]));
    // another launch's wait shows it again
    assert_eq!(m.sign_in(Some(1)), vec![Fx::ShowSteam]);
    assert_eq!(m.sign_in(Some(2)), vec![Fx::ShowSteam]);
}
