//! SPDX-License-Identifier: GPL-3.0-only
use super::*;

fn want(name: &str, keep: u32) -> Want {
    Want {
        uuid: format!("u-{name}"),
        name: name.into(),
        settings: sh::Settings {
            enabled: true,
            keep_minutes: keep,
            high: true,
            size: sh::Size::P1080,
            sound: sh::Sound::All,
            mic: false,
            disk: false,
            quick_seconds: 30,
        },
        exe: None,
        app: None,
        output: "DP-1".into(),
    }
}

/// The recorders write into one file: what an earlier one said about its monitor is not what this one ended of.
#[test]
fn a_recorder_answers_for_its_own_messages() {
    let p = std::env::temp_dir().join(format!("lco-gsr-log-{}", std::process::id()));
    let old = "display \"DP-2\" not found, expected one of:\n  \"screen\"\n  \"DP-1\"\n";
    std::fs::write(&p, format!("{old}error: no encoder \u{fffd}\n")).expect("written");
    assert!(sh::monitor_missing(&log_tail(&p, 0)));
    assert_eq!(log_tail(&p, old.len() as u64), "error: no encoder \u{fffd}");
    // the file is gone, or another by now
    assert_eq!(log_tail(&p, 9999), "");
    std::fs::remove_file(&p).expect("removed");
    assert_eq!(log_tail(&p, 5), "");
}

#[test]
fn a_start_waits_while_a_restart_is_due() {
    let w = want("A", 5);
    assert_eq!(act_now(None, Some(&w), None, true), Act::Keep);
    assert_eq!(act_now(None, Some(&w), None, false), Act::Start);
    // the wait holds nothing else: a stop, a restart of a running one
    assert_eq!(
        act_now(Some((&w, Duration::ZERO)), None, None, true),
        Act::Stop
    );
    assert_eq!(
        act_now(Some((&w, Duration::ZERO)), Some(&want("A", 15)), None, true),
        Act::Restart
    );
}

#[test]
fn a_found_sound_restarts_a_young_recorder_and_leaves_an_old_one() {
    let mut have = want("A", 5);
    have.settings.sound = sh::Sound::Game;
    let mut found = have.clone();
    found.exe = Some("game.exe".into());
    assert!(sound_found(&have, &found));
    assert!(!sound_found(&have, &have));
    let mut other = found.clone();
    other.settings.keep_minutes = 15;
    assert!(!sound_found(&have, &other), "another setting too");
    let mut lost = found.clone();
    lost.exe = None;
    assert!(
        !sound_found(&found, &lost),
        "a name that goes is not a find"
    );
    let mut app = have.clone();
    app.app = Some("Game".into());
    assert!(sound_found(&have, &app));
    assert!(sound_found(&found, &{
        let mut both = found.clone();
        both.app = Some("Game".into());
        both
    }));
    assert_eq!(
        act_now(
            Some((&have, Duration::from_secs(5))),
            Some(&found),
            None,
            false
        ),
        Act::Restart
    );
    assert_eq!(
        act_now(Some((&have, RESOUND)), Some(&found), None, false),
        Act::Keep
    );
    assert_eq!(
        act_now(Some((&have, RESOUND)), Some(&other), None, false),
        Act::Restart
    );
}

#[test]
fn a_recorder_that_died_is_started_again_three_times_with_growing_waits() {
    let short = Duration::from_secs(40);
    assert_eq!(restart_plan(0, short), Some((1, BACKOFF[0])));
    assert_eq!(restart_plan(1, short), Some((2, BACKOFF[1])));
    assert_eq!(restart_plan(2, short), Some((3, BACKOFF[2])));
    assert_eq!(restart_plan(3, short), None);
    // a run that lasted starts the count over
    assert_eq!(restart_plan(3, STABLE), Some((1, BACKOFF[0])));
    assert!(BACKOFF[0] < BACKOFF[1] && BACKOFF[1] < BACKOFF[2]);
    // the retry with the plain encoder comes first and the give-up has its own words
    let src = include_str!("share.rs");
    let at = src.find("fn share_exited").unwrap();
    let body = &src[at..at + 3600];
    assert!(body.find("retry_plain(").unwrap() < body.find("restart_plan(").unwrap());
    assert!(body.contains("sh::TOAST_DIED"));
    assert!(body.contains("restart_due.set(Some("));
    // the due restart is the game's: another game, or none, drops it
    assert!(body.contains("restart_for.borrow_mut() = Some("));
    assert!(restart_kept(None, Some("a")) && restart_kept(Some("a"), Some("a")));
    assert!(!restart_kept(Some("a"), Some("b")) && !restart_kept(Some("a"), None));
    let at = src.find("fn share_sync(").unwrap();
    assert!(src[at..at + 2200].contains("restart_kept("));
}

#[test]
fn a_monitor_that_is_not_connected_is_swapped_for_the_one_other_or_given_up() {
    let src = include_str!("share.rs");
    let at = src.find("fn share_exited").unwrap();
    let body = &src[at..at + 2000];
    // looked at before the encoder retry: a missing monitor fails the same way with any encoder
    assert!(body.find("sh::monitor_missing(").unwrap() < body.find("retry_plain(").unwrap());
    assert!(body.contains("sh::other_monitor(") && body.contains("sh::TOAST_NO_MONITOR"));
    // nor does another start help when the system's helper is of a version the recorder can't talk to
    assert!(body.find("sh::helper_unknown(").unwrap() < body.find("retry_plain(").unwrap());
    // the dead recorder's .incoming hold is let go before the start that follows takes its own (seen live: the
    // monitor swap's start found ".incoming" held by the recorder that had just died)
    assert!(
        body.find("drop(run.hold.take())").unwrap() < body.find("sh::monitor_missing(").unwrap()
    );
    // the want takes the other monitor for that game, and forgets it with the game
    let at = src.find("fn share_want(").unwrap();
    assert!(src[at..at + 1200].contains("output_for"));
    let at = src.find("fn share_sync(").unwrap();
    assert!(src[at..at + 2600].contains("output_for.borrow_mut() = None"));
}

#[test]
fn a_young_start_is_no_miss_and_a_late_answer_is_about_its_own_recorder() {
    let src = include_str!("share.rs");
    let at = src.find("fn share_status(").unwrap();
    let body = &src[at..at + 2000];
    assert!(body.contains("STARTING_GRACE"));
    assert!(body.contains("map(|r| r.pid) != Some(pid)"));
    assert!(STARTING_GRACE < START_KEEN);
}

#[test]
fn a_sound_look_is_the_games_and_a_stale_answer_leaves_the_next_one_alone() {
    let src = include_str!("share.rs");
    let at = src.find("fn share_app(").unwrap();
    let body = &src[at..at + 1800];
    assert!(body.contains("app_looking.borrow().as_deref() == Some(uuid)"));
    assert!(body.contains("catch_unwind("));
    let at = src.find("fn share_app_found(").unwrap();
    let body = &src[at..at + 400];
    assert!(body.contains("== Some(uuid)") && body.contains("app_looking.borrow_mut() = None"));
}

#[test]
fn the_sweep_runs_only_for_the_holder_of_incoming_and_a_busy_chord_is_answered() {
    let src = include_str!("share.rs");
    let at = src.find("fn share_spawn(").unwrap();
    let body = &src[at..at + 2200];
    assert!(body.find("sh::hold_incoming(").unwrap() < body.find("sh::sweep_incoming(").unwrap());
    assert!(body.contains("std::thread::spawn(move || {\n                let swept"));
    let at = src.find("fn share_stop(").unwrap();
    assert!(src[at..at + 2600].contains("drop(hold);"));
    let at = src.find("fn share_quick(").unwrap();
    assert!(src[at..at + 1600].contains("Still saving the last one."));
}

#[test]
fn a_quick_chord_never_opens_the_guide_and_says_what_it_did_over_the_game() {
    let src = include_str!("share.rs");
    let at = src.find("fn share_quick(").unwrap();
    let body = &src[at..at + 2600];
    assert!(!body.contains("self.guide()") && !body.contains("overlay_open"));
    assert!(body.contains("run_guarded("));
    let at = src.find("fn share_quick_say").unwrap();
    let body = &src[at..at + 600];
    assert!(
        body.contains("self.notice_waiting(")
            && body.contains("self.share_quick_sound(")
            && body.contains("self.toast(")
    );
    // the chord driver hands both actions over
    let chords = include_str!("chords.rs");
    assert!(chords.contains("ChordAction::SaveClip"));
    assert!(chords.contains("share::Quick::Shot"));
}

#[test]
fn a_miss_counts_in_the_console_too() {
    let src = include_str!("share.rs");
    let at = src.find("fn share_status(").unwrap();
    let body = &src[at..at + 2600];
    assert!(body.contains("sh::after_poll("));
    assert!(body.contains("self.share.misses.set(0)"));
}

#[test]
fn a_game_starts_the_recorder_and_its_end_stops_it() {
    let w = want("A", 5);
    assert_eq!(act_for(None, Some(&w), None), Act::Start);
    assert_eq!(act_for(Some(&w), None, None), Act::Stop);
    assert_eq!(act_for(None, None, None), Act::Keep);
    assert_eq!(act_for(Some(&w), Some(&w), None), Act::Keep);
}

#[test]
fn another_game_or_setting_restarts_it() {
    let (a, b) = (want("A", 5), want("B", 5));
    assert_eq!(act_for(Some(&a), Some(&b), None), Act::Restart);
    assert_eq!(act_for(Some(&a), Some(&want("A", 15)), None), Act::Restart);
}

#[test]
fn a_start_that_failed_is_not_tried_again_for_the_same_want() {
    let w = want("A", 5);
    assert_eq!(act_for(None, Some(&w), Some(&w)), Act::Keep);
    assert_eq!(act_for(None, Some(&want("A", 3)), Some(&w)), Act::Start);
}

#[test]
fn the_pause_is_sent_on_a_change_to_a_recorder_that_answers() {
    assert_eq!(pause_to_send(false, true, true), Some(true));
    assert_eq!(pause_to_send(true, false, true), Some(false));
    assert_eq!(pause_to_send(true, true, true), None);
    assert_eq!(pause_to_send(false, false, true), None);
    // a recorder that does not answer yet is not asked
    assert_eq!(pause_to_send(false, true, false), None);
}

#[test]
fn only_an_early_end_with_the_vulkan_encoder_tries_the_plain_one() {
    assert!(retry_plain(true, Duration::from_secs(1)));
    assert!(!retry_plain(true, Duration::from_secs(6)));
    assert!(!retry_plain(false, Duration::from_secs(1)));
}

/// The text of `halt_sync` in halt.rs.
fn halt_sync_text() -> &'static str {
    let src = include_str!("halt.rs");
    let at = src.find("fn halt_sync").unwrap();
    &src[at..at + src[at..].find("fn halt_ask").unwrap()]
}

#[test]
fn whatever_the_game_is_told_the_recorder_hears_that_it_is_away() {
    let body = halt_sync_text();
    // the plain word, not the gate's, and also when the game keeps playing or nothing about it changes: no way out of
    // the sync before it
    assert_eq!(body.matches("self.share_sync(").count(), 4);
    assert_eq!(body.matches("self.share_sync(away)").count(), 4);
    let last = body.rfind("self.share_sync(away)").unwrap();
    for (at, _) in body[..last].match_indices("return ") {
        let line = &body[at..at + body[at..].find('\n').unwrap()];
        let before = body[..at].trim_end();
        assert!(
            line.contains("self.share_sync(away)") || before.ends_with("self.share_sync(away);"),
            "{line}"
        );
    }
    assert!(!body[..last].contains("return;"));
}

#[test]
fn nothing_starts_in_a_hidden_test_run() {
    let src = include_str!("share.rs");
    let at = src.find("fn share_want").unwrap();
    assert!(src[at..at + 200].contains("self.trial"));
}

#[test]
fn a_pause_that_got_no_answer_is_not_counted_and_the_reply_repairs_it() {
    // sent while away, the answer was lost: still "not paused"
    assert!(!after_send(false, true, false));
    assert!(after_send(false, true, true));
    // the next status says "not paused" while the game is away: pause again
    assert_eq!(pause_to_send(false, true, true), Some(true));
    // a lost resume: the recorder still says paused while the game is back in front: resume again
    assert!(after_send(true, false, false));
    assert_eq!(pause_to_send(true, false, true), Some(false));
    // the first reply of a new recorder (not paused) with the game away is reconciled at once
    assert_eq!(pause_to_send(false, true, true), Some(true));
}

#[test]
fn around_a_stop_and_a_go_only_the_worker_tells_the_recorder() {
    let body = halt_sync_text();
    // the step begins before the recorder is brought in step, and that says nothing of a pause then
    let begins = body.find("self.halt_begin()").unwrap();
    let told = body.rfind("self.share_sync(away)").unwrap();
    let stops = body
        .find("h.halt_then(roots, m, self.share_witness(), done)")
        .unwrap();
    // a game that goes on while it is still away (it is closing) is none of the recorder's business
    let goes = body
        .find("(_, Some(_)) if !away => h.resume_then(self.share_witness(), done)")
        .unwrap();
    assert!(body.contains("_ => h.resume_then(game_halt::no_witness(), done)"));
    assert!(begins < told && told < stops && stops < goes);
    let src = include_str!("share.rs");
    let text = |name: &str| {
        let at = src.find(name).unwrap();
        &src[at..at + src[at..].find("\n    }\n").unwrap()]
    };
    let plain = text("fn share_pause_sync(");
    assert!(plain.find("self.halt.seam.busy()").unwrap() < plain.find("sh::call(").unwrap());
    // the end of the step says what is still to be said, and only then something shows over the game
    let halt = include_str!("halt.rs");
    let at = halt.find("fn halt_done(").unwrap();
    let done = &halt[at..at + halt[at..].find("\n    }\n").unwrap()];
    assert!(done.find("seam.end(id)").unwrap() < done.find("share_pause_sync()").unwrap());
    assert!(done.find("share_pause_sync()").unwrap() < done.find("seam.go_on()").unwrap());
    // what a poll said before or during a step is no news of the pause
    let st = text("fn share_status(");
    let guard = st
        .find("!self.halt.seam.busy() && self.halt.seam.count() == seam")
        .unwrap();
    assert!(guard < st.find("sent_pause.set(st.paused)").unwrap());
}

#[test]
fn a_recorder_that_does_not_answer_yet_is_not_told_of_a_stop() {
    let src = include_str!("share.rs");
    let at = src.find("fn share_witness(").unwrap();
    let body = &src[at..at + src[at..].find("\n    }\n").unwrap()];
    assert!(body.contains("Some(Recorder::Running(_))"));
    assert!(body.contains("Some(r) if ready"));
}

#[test]
fn the_exe_is_part_of_the_want_only_for_game_sound() {
    let found = || Some("game.exe".to_string());
    assert_eq!(game_exe(sh::Sound::All, found), None);
    assert_eq!(game_exe(sh::Sound::None, found), None);
    assert_eq!(game_exe(sh::Sound::Game, found), Some("game.exe".into()));
    // so two wants that differ only in a found exe are the same want for the other sounds
    let mut a = want("A", 5);
    let b = want("A", 5);
    a.exe = game_exe(sh::Sound::All, found);
    assert_eq!(act_for(Some(&a), Some(&b), None), Act::Keep);
}

#[test]
fn a_settings_change_that_leaves_the_want_equal_does_not_restart() {
    let a = want("A", 5);
    assert_eq!(act_for(Some(&a), Some(&a.clone()), None), Act::Keep);
    assert_eq!(act_for(Some(&a), Some(&want("A", 15)), None), Act::Restart);
}

#[test]
fn the_ticker_runs_only_when_asked_for() {
    // truth table: stopped unless keen or shown
    assert!(!ticker_wanted(false, false));
    assert!(ticker_wanted(true, false));
    assert!(ticker_wanted(false, true));
    assert!(ticker_wanted(true, true));
    // keen ends with its time
    let now = Instant::now();
    assert!(!keen_active(None, now));
    assert!(keen_active(Some(now + Duration::from_secs(1)), now));
    assert!(!keen_active(Some(now), now));
    assert!(!keen_active(Some(now - Duration::from_secs(1)), now));
    // the tick and the first Running both decide through it, and the first one decides after the pause sync
    let src = include_str!("share.rs");
    let at = src.find("fn share_tick(").unwrap();
    assert!(src[at..at + 500].contains("ticker_wanted("));
    let at = src.find("fn share_status(").unwrap();
    let body = &src[at..at + 3600];
    assert!(body.find("self.share_pause_sync()").unwrap() < body.find("ticker_wanted(").unwrap());
}

#[test]
fn the_plain_encoder_is_forgotten_with_the_game() {
    assert_eq!(plain_for_game(true, "A", Some("A")), (true, "A".into()));
    // another game tries the Vulkan encoder again
    assert_eq!(plain_for_game(true, "A", Some("B")), (false, "B".into()));
    // the game ended: the same game launched again starts fresh
    assert_eq!(plain_for_game(true, "A", None), (false, String::new()));
    let (p, f) = plain_for_game(true, "A", None);
    assert_eq!(plain_for_game(p, &f, Some("A")), (false, "A".into()));
    assert_eq!(plain_for_game(false, "", Some("A")), (false, "A".into()));
}

#[test]
fn a_captures_row_restarts_only_through_the_want_comparison() {
    let src = include_str!("share.rs");
    let at = src.find("fn captures_set(").unwrap();
    let end = src[at..]
        .find(
            "
    }
",
        )
        .unwrap();
    let body = &src[at..at + end];
    assert!(body.contains("self.share_sync(away)"));
    assert!(!body.contains("share_restart") && !body.contains("share_stop"));
    // a key the recorder does not use leaves the want equal; a used one changes it
    let a = want("A", 5);
    let mut same = a.clone();
    same.settings.mic = a.settings.mic;
    assert_eq!(act_for(Some(&a), Some(&same), None), Act::Keep);
    assert_eq!(act_for(Some(&a), Some(&want("A", 1)), None), Act::Restart);
}

#[test]
fn a_panicking_row_still_answers_so_the_row_is_freed() {
    let d = run_guarded(|| panic!("the work broke"));
    assert!(!d.ok);
    assert_eq!(d.toast, TOAST_ACTION_PANIC);
    let d = run_guarded(|| sh::act::Done {
        toast: "Saved.".into(),
        ok: true,
        file: None,
    });
    assert!(d.ok && d.toast == "Saved.");
    // the answer is posted after the guard
    let src = include_str!("share.rs");
    let at = src.find("fn share_invoke").unwrap();
    let body = &src[at..];
    assert!(body.find("run_guarded(").unwrap() < body.find("h.share.busy.set(false)").unwrap());
}

#[test]
fn a_failed_start_is_forgotten_once_nothing_is_wanted() {
    use lco_core::share::Recorder;
    assert_eq!(
        recorder_idle(Some(Recorder::Failed), false, false),
        Some(Recorder::Off)
    );
    // so are a restart that was due and a silence
    assert_eq!(
        recorder_idle(Some(Recorder::Starting), false, false),
        Some(Recorder::Off)
    );
    assert_eq!(
        recorder_idle(Some(Recorder::Silent), false, false),
        Some(Recorder::Off)
    );
    // still wanted, or still running: kept
    assert_eq!(
        recorder_idle(Some(Recorder::Failed), true, false),
        Some(Recorder::Failed)
    );
    assert_eq!(
        recorder_idle(Some(Recorder::Starting), false, true),
        Some(Recorder::Starting)
    );
    assert_eq!(recorder_idle(None, false, false), None);
    let src = include_str!("share.rs");
    let at = src.find("fn share_sync").unwrap();
    assert!(src[at..at + 2800].contains("recorder_idle("));
}

/// Nobody chose a monitor: the one the console is on is recorded, and the recorder's first when that cannot be told
/// (its own word for it is "screen").
#[test]
fn without_a_chosen_monitor_the_consoles_own_is_recorded() {
    assert_eq!(own_or_first(Some("DP-2".into())), "DP-2");
    assert_eq!(own_or_first(Some(String::new())), "screen");
    assert_eq!(own_or_first(None), "screen");
}
