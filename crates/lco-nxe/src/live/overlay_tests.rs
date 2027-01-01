use super::*;
use crate::live::forms::items_of;

#[test]
fn a_tap_is_a_release_before_the_hold_and_a_hold_is_used_once() {
    let mut p = Press::default();
    assert_eq!(p.step(false, true), Edge::None);
    assert_eq!(p.step(true, true), Edge::Down);
    assert!(p.open());
    assert_eq!(p.step(false, true), Edge::Tap);
    assert!(!p.open());
    // held long enough: the hold fires once, the release is no tap
    assert_eq!(p.step(true, true), Edge::Down);
    assert!(p.hold());
    assert!(!p.open());
    assert!(!p.hold());
    assert_eq!(p.step(false, true), Edge::Up);
    // a chord's partner uses the press up: nothing more comes of it
    p.step(true, true);
    p.swallow();
    assert!(!p.open());
    assert_eq!(p.step(false, true), Edge::Up);
    // a press that began while the console was in front or the overlay was open never counts
    assert_eq!(p.step(true, false), Edge::None);
    assert_eq!(p.step(false, true), Edge::None);
    assert!(!p.hold());
}

#[test]
fn the_held_set_has_the_triggers_and_the_buttons() {
    let h = held_set(&[Btn::Guide, Btn::South], true, false);
    assert_eq!(h.into_iter().collect::<Vec<_>>(), {
        let mut v = vec![PadButton::A, PadButton::Guide, PadButton::Lt];
        v.sort();
        v
    });
    assert!(held_set(&[], false, false).is_empty());
    assert!(held_set(&[], false, true).contains(&PadButton::Rt));
}

#[test]
fn the_overlay_is_told_the_games_layout_key() {
    assert_eq!(
        game_key_args(Some("steam:7".into())),
        ["--game-key", "steam:7"]
    );
    assert!(game_key_args(None).is_empty());
}

#[test]
fn the_reader_is_fed_to_the_apply_guard() {
    // buttons_held reports the held set before anything else, also while the console is not in front
    let src = include_str!("overlay.rs");
    let body = &src[src.find("pub(super) fn buttons_held").unwrap()..];
    let feed = body
        .find("layout_apply::set_pad_down")
        .expect("set_pad_down");
    assert!(feed < body.find("let eligible").unwrap());
    assert!(include_str!("controller.rs").contains("layout_apply::set_pad_down(&[])"));
}

#[test]
fn the_buttons_map_one_to_one() {
    use std::collections::BTreeSet;
    let all: BTreeSet<_> = Btn::ALL.iter().map(|b| pad_button(*b)).collect();
    assert_eq!(all.len(), Btn::ALL.len());
    assert!(all.contains(&PadButton::Guide) && all.contains(&PadButton::Back));
}

// ---- the standby lifecycle

fn a(x: &[&str]) -> Vec<String> {
    x.iter().map(|s| s.to_string()).collect()
}

#[test]
fn a_game_starts_one_waiting_overlay_and_no_game_ends_it() {
    let mut l = Life::default();
    let args = a(&["--overlay", "--standby", "--game", "u1"]);
    assert_eq!(l.want(None), Step::Nothing);
    assert_eq!(l.want(Some(&args)), Step::Spawn);
    l.spawned(10, args.clone());
    // asked again: nothing, there is one
    assert_eq!(l.want(Some(&args)), Step::Nothing);
    assert_eq!(l.waiting(), Some(10));
    // the game ended
    assert_eq!(l.want(None), Step::Kill(10));
    assert_eq!(l.waiting(), None);
    // it is not replaced before it is gone
    assert_eq!(l.want(Some(&args)), Step::Nothing);
    assert_eq!(l.gone(10), Gone::Retired);
    assert_eq!(l.want(Some(&args)), Step::Spawn);
}

#[test]
fn a_waiting_overlay_for_another_game_is_replaced_after_it_is_gone() {
    let mut l = Life::default();
    let one = a(&["--overlay", "--standby", "--game", "u1"]);
    let two = a(&["--overlay", "--standby", "--game", "u2"]);
    l.spawned(10, one);
    assert_eq!(l.want(Some(&two)), Step::Kill(10));
    assert_eq!(l.want(Some(&two)), Step::Nothing);
    assert_eq!(l.gone(10), Gone::Retired);
    assert_eq!(l.want(Some(&two)), Step::Spawn);
}

#[test]
fn the_tap_wakes_the_waiting_one_and_its_end_brings_a_new_one() {
    let mut l = Life::default();
    let args = a(&["--overlay", "--standby"]);
    l.spawned(10, args.clone());
    assert_eq!(l.wake(&args), Wake::Signal(10));
    // one overlay at a time: a second tap, and no second waiting one
    assert_eq!(l.wake(&args), Wake::Busy);
    assert_eq!(l.want(Some(&args)), Step::Nothing);
    assert_eq!(l.waiting(), None);
    // the open overlay ends: its code counts, then a new one waits
    assert_eq!(l.gone(10), Gone::Shown);
    assert_eq!(l.want(Some(&args)), Step::Spawn);
}

#[test]
fn the_next_waiting_overlay_does_not_start_in_the_moment_the_game_goes_on() {
    let mut l = Life::default();
    let args = a(&["--overlay", "--standby"]);
    // the first one of a game starts at once
    assert_eq!(l.rest(Instant::now()), None);
    l.spawned(10, args.clone());
    assert_eq!(l.wake(&args), Wake::Signal(10));
    assert_eq!(l.rest(Instant::now()), None);
    let before = Instant::now();
    assert_eq!(l.gone(10), Gone::Shown);
    let rest = l.rest(before).expect("it stays away for a while");
    assert!(rest >= STANDBY_REST);
    assert_eq!(l.rest(Instant::now() + STANDBY_REST), None);
    // pressed in this time: one is started that opens at once
    assert_eq!(l.wake(&args), Wake::Spawn { kill: None });
    l.shown_spawned(11);
    // one that is ended or dies by itself is replaced at once
    let mut l = Life::default();
    l.spawned(20, args.clone());
    assert_eq!(l.want(None), Step::Kill(20));
    assert_eq!(l.gone(20), Gone::Retired);
    assert_eq!(l.rest(Instant::now()), None);
}

#[test]
fn a_tap_without_a_waiting_overlay_starts_one_that_opens_at_once() {
    let mut l = Life::default();
    let args = a(&["--overlay", "--standby"]);
    assert_eq!(l.wake(&args), Wake::Spawn { kill: None });
    l.shown_spawned(7);
    assert_eq!(l.gone(7), Gone::Shown);
    // a waiting one that is out of date is ended, the new one starts at once
    l.spawned(8, a(&["--overlay", "--standby", "--game-key", "old"]));
    assert_eq!(l.wake(&args), Wake::Spawn { kill: Some(8) });
    l.shown_spawned(9);
    // the old one's end is nobody's business now
    assert_eq!(l.gone(8), Gone::Stale);
    assert_eq!(l.gone(9), Gone::Shown);
    // one that is still being ended counts as none
    l.spawned(11, args.clone());
    assert_eq!(l.want(None), Step::Kill(11));
    assert_eq!(l.wake(&args), Wake::Spawn { kill: None });
}

#[test]
fn a_dead_waiting_overlay_falls_back_to_the_slow_start() {
    let mut l = Life::default();
    let args = a(&["--overlay", "--standby"]);
    l.spawned(10, args.clone());
    assert_eq!(l.wake(&args), Wake::Signal(10));
    l.signal_failed();
    l.shown_spawned(12);
    assert_eq!(l.gone(10), Gone::Stale);
    assert_eq!(l.gone(12), Gone::Shown);
}

#[test]
fn a_new_game_gives_the_respawn_budget_back() {
    let mut l = Life::default();
    let args = a(&["--overlay", "--standby"]);
    for pid in 1..=MAX_FAILS as u32 {
        assert_eq!(l.want(Some(&args)), Step::Spawn);
        l.spawned(pid, args.clone());
        assert_eq!(l.gone(pid), Gone::StandbyDied);
    }
    assert_eq!(l.want(Some(&args)), Step::Nothing);
    // the game ends, another starts
    assert_eq!(l.want(None), Step::Nothing);
    assert_eq!(l.want(Some(&args)), Step::Spawn);
}

#[test]
fn a_waiting_overlay_that_keeps_dying_is_not_started_for_ever() {
    let mut l = Life::default();
    let args = a(&["--overlay", "--standby"]);
    for pid in 1..=MAX_FAILS as u32 {
        assert_eq!(l.want(Some(&args)), Step::Spawn);
        l.spawned(pid, args.clone());
        assert_eq!(l.gone(pid), Gone::StandbyDied);
    }
    assert_eq!(l.want(Some(&args)), Step::Nothing);
    // a start that fails counts too
    let mut l = Life::default();
    for _ in 0..MAX_FAILS {
        assert_eq!(l.want(Some(&args)), Step::Spawn);
        l.spawn_failed();
    }
    assert_eq!(l.want(Some(&args)), Step::Nothing);
    // a tap still opens the overlay, and a good wake starts the count again
    assert_eq!(l.wake(&args), Wake::Spawn { kill: None });
}

// ---- what the overlay's end means

fn page(p: &str) -> Option<GuideRequest> {
    Some(GuideRequest::OpenPage { page: p.into() })
}

#[test]
fn code_0_and_unknown_codes_go_back_to_the_game() {
    let back = Outcome {
        raise: false,
        act: None,
    };
    assert_eq!(dispatch(Some(0), None), back);
    // a request left behind does nothing with 0
    assert_eq!(dispatch(Some(0), page("nav.library")), back);
    let quit = || Some(GuideRequest::QuitGame { uuid: "7".into() });
    assert_eq!(dispatch(Some(0), quit()), back);
    // a crash, a signal, a code nobody knows
    assert_eq!(dispatch(None, page("nav.library")), back);
    assert_eq!(dispatch(Some(1), Some(GuideRequest::Home)), back);
    assert_eq!(dispatch(Some(11), quit()), back);
    assert_eq!(dispatch(Some(139), None), back);
}

#[test]
fn code_10_raises_the_console_and_does_the_request() {
    let up = |act| Outcome { raise: true, act };
    assert_eq!(dispatch(Some(10), None), up(None));
    assert_eq!(
        dispatch(Some(10), page("nav.library")),
        up(Some(Do::Page("nav.library".into())))
    );
    assert_eq!(
        dispatch(
            Some(10),
            Some(GuideRequest::OpenGame {
                uuid: "7".into(),
                menu: true
            })
        ),
        up(Some(Do::Game {
            key: "7".into(),
            menu: true
        }))
    );
    assert_eq!(
        dispatch(Some(10), Some(GuideRequest::Home)),
        up(Some(Do::Home))
    );
    assert_eq!(
        dispatch(
            Some(10),
            Some(GuideRequest::OpenFolder {
                path: "/v/Foyer/G".into()
            })
        ),
        up(Some(Do::Folder("/v/Foyer/G".into())))
    );
    // the game goes: the console comes, whatever the overlay ended with
    for code in [10, 12] {
        assert_eq!(
            dispatch(
                Some(code),
                Some(GuideRequest::QuitGame { uuid: "7".into() })
            ),
            up(Some(Do::QuitGame("7".into())))
        );
    }
    // pages that are the overlay's own are not opened by the console, it only comes up
    assert_eq!(dispatch(Some(10), page("nav.controller-order")), up(None));
    // Controller layout is the console's profiles page: passed on as a request
    assert_eq!(
        dispatch(Some(10), page("nav.layout")),
        up(Some(Do::Page("nav.layout".into())))
    );
    // Controller settings is the console's page: the overlay passes it on as a request
    assert_eq!(
        dispatch(Some(10), page("nav.controller-settings")),
        up(Some(Do::Page("nav.controller-settings".into())))
    );
    assert_eq!(dispatch(Some(10), page("nav.resume")), up(None));
    assert_eq!(dispatch(Some(10), page("nope")), up(None));
}

#[test]
fn page_ok_names_the_overlays_own_rows() {
    assert!(!page_ok("nav.controller-order"));
    assert!(page_ok("nav.layout"));
    assert!(!page_ok("nav.resume"));
    assert!(page_ok("nav.controller-settings"));
    assert!(page_ok("nav.library"));
    assert!(!page_ok("game.play"));
}

#[test]
fn code_12_acts_without_raising_the_console() {
    let quiet = |act| Outcome { raise: false, act };
    assert_eq!(
        dispatch(
            Some(12),
            Some(GuideRequest::Power {
                action: guide::PowerAction::Restart
            })
        ),
        quiet(Some(Do::Power(guide::PowerAction::Restart)))
    );
    // nothing to do: back to the game
    assert_eq!(dispatch(Some(12), None), quiet(None));
    assert_eq!(
        dispatch(Some(12), page("nav.library")),
        quiet(Some(Do::Page("nav.library".into())))
    );
}

// ---- the snapshot

fn g(key: &str, fav: bool, hidden: bool, last: Option<i64>) -> GameRef {
    GameRef {
        key: key.into(),
        name: key.into(),
        favourite: fav,
        hidden,
        last,
    }
}

#[test]
fn the_lists_are_the_favourites_and_the_last_played_without_hidden_ones() {
    let l = [
        g("1", true, false, None),
        g("2", false, false, Some(50)),
        g("3", true, true, Some(90)),
        g("4", true, false, Some(70)),
        g("5", false, false, Some(60)),
    ];
    let (fav, recent) = snap_picks(&l);
    assert_eq!(fav, [0, 3]);
    assert_eq!(recent, [3, 4, 1]);
    // the lists are capped
    let many: Vec<GameRef> = (0..100)
        .map(|i| g(&i.to_string(), true, false, Some(i)))
        .collect();
    let (fav, recent) = snap_picks(&many);
    assert_eq!((fav.len(), recent.len()), (SNAP_FAVOURITES, SNAP_RECENT));
    assert_eq!(recent[0], 99);
}

#[test]
fn the_game_that_runs_is_the_first_of_a_theme_of_its_own() {
    let l: Vec<GameRef> = (0..100)
        .map(|i| g(&i.to_string(), false, false, (i > 0).then_some(i)))
        .collect();
    let (_, mut recent) = snap_picks(&l);
    let plain = recent.clone();
    running_first(&mut recent, &l, "of no shelf");
    assert_eq!(recent, plain);
    // never played before
    running_first(&mut recent, &l, "0");
    assert_eq!((recent.len(), &recent[..2]), (SNAP_RECENT, &[0, 99][..]));
    // it stands there once
    running_first(&mut recent, &l, "98");
    assert_eq!(recent[..3], [98, 0, 99]);
    assert_eq!(recent.iter().filter(|i| **i == 98).count(), 1);
}

#[test]
fn a_hidden_game_that_runs_is_not_among_the_recent_ones() {
    let l = [
        g("1", false, false, Some(50)),
        g("2", true, true, Some(90)),
        g("3", false, false, Some(70)),
    ];
    let (fav, mut recent) = snap_picks(&l);
    running_first(&mut recent, &l, "2");
    assert_eq!((fav, recent), (vec![], vec![2, 0]));
}

#[test]
fn the_session_power_and_controller_rows_are_not_in_the_snapshot_rows() {
    let facts = guide::GuideFacts {
        running: Some(guide::RunningFacts {
            uuid: Default::default(),
            id: "7".into(),
            name: "Halo".into(),
            can_stop: true,
        }),
        running_count: 1,
        ..Default::default()
    };
    let (user, settings) = snap_rows(&main_row_specs(&facts));
    let ids: Vec<&str> = user.iter().map(|r| r.id.as_str()).collect();
    // the guide has no Game library, avatars or themes row, and Controllers and Controller layout
    // are the overlay's own
    assert_eq!(ids, ["nav.home", "nav.profile"]);
    assert_eq!(
        settings.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(),
        ["nav.settings"]
    );
}

/// The sounds pass before the overlay is woken, and the pass ends wherever the overlay ends.
#[test]
fn the_overlay_sounds_pass_around_its_life() {
    let src = include_str!("overlay.rs");
    let show = &src[src.find("fn overlay_show").unwrap()..];
    let pass = show.find("Cmd::Overlay(true)").unwrap();
    let open = show.find("self.sound(\"open\")").unwrap();
    let wake = show.find("libc::SIGUSR1").unwrap();
    assert!(pass < open && open < wake);
    let done = &src[src.find("fn overlay_done").unwrap()..];
    assert!(done[..400].contains("Cmd::Overlay(false)"));
    assert!(src.contains("self.audio.send(Cmd::Overlay(false))"));
}

#[test]
fn a_cover_is_made_once_and_again_when_the_source_is_newer() {
    let d = std::env::temp_dir().join(format!("lco-guide-thumb-{}", std::process::id()));
    std::fs::create_dir_all(&d).expect("a folder");
    let src = d.join("c.png");
    image::RgbImage::from_pixel(600, 900, image::Rgb([20, 80, 160]))
        .save(&src)
        .expect("a picture");
    let out = thumb_file(&d, "7");
    assert!(make_thumb(&src, &out));
    let small = image::open(&out).expect("a png");
    assert!(small.width() <= THUMB_W && small.height() <= THUMB_W * 3 / 2);
    assert_eq!(small.width() * 3, small.height() * 2);
    // up to date: nothing is made
    assert!(!make_thumb(&src, &out));
    // a source that is gone or no picture: nothing
    assert!(!make_thumb(&d.join("none.png"), &d.join("x.png")));
    // the key is a file name
    assert_eq!(thumb_file(&d, "../a/b").file_name().unwrap(), "___a_b.png");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_steam_cover_keeps_its_wide_shape_and_is_named_after_the_uuid() {
    let d = std::env::temp_dir().join(format!("lco-guide-wide-{}", std::process::id()));
    std::fs::create_dir_all(&d).expect("a folder");
    let src = d.join("header.png");
    image::RgbImage::from_pixel(460, 215, image::Rgb([20, 80, 160]))
        .save(&src)
        .expect("a picture");
    let out = thumb_file(&d, "steam-app-620");
    assert_eq!(out.file_name().unwrap(), "steam-app-620.png");
    assert!(make_wide_thumb(&src, &out));
    let img = image::open(&out).expect("a png");
    assert_eq!((img.width(), img.height()), (460, 215));
    // the snapshot of a console with that game running names it
    let s = include_str!("overlay.rs");
    assert!(s.contains("steam_only_running()?"));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_sound_socket_is_taken_when_the_old_console_lets_go() {
    use std::time::Duration;
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("sound.sock");
    let (old, old_id) = guide_sound::bind(&p).unwrap();
    let bound = std::sync::Mutex::new(None);
    // live and no wait: nothing is stored
    assert!(sound_bind(&p, &bound, Duration::ZERO, Duration::from_millis(5)).is_none());
    assert!(bound.lock().unwrap().is_none());
    std::thread::scope(|sc| {
        let h = sc.spawn(|| {
            sound_bind(
                &p,
                &bound,
                Duration::from_secs(10),
                Duration::from_millis(20),
            )
        });
        std::thread::sleep(Duration::from_millis(100));
        drop(old);
        assert!(guide_sound::unlink_if_ours(&p, old_id));
        assert!(h.join().unwrap().is_some());
    });
    // the stored id is the new file, and that is the one the exit unlinks
    let id = bound.lock().unwrap().take().unwrap();
    assert_ne!(id, old_id);
    assert_eq!(guide_sound::SockId::of(&p), Some(id));
    assert!(guide_sound::unlink_if_ours(&p, id));
    assert!(!p.exists());
}

#[test]
fn the_console_stops_the_waiting_overlay_at_its_end() {
    // the exit path of the console reaches it (live/layout/worker.rs) and the static follows the child
    assert!(include_str!("layout/worker.rs").contains("super::overlay::stop_standby_at_exit()"));
    assert_eq!(STANDBY_PID.load(Ordering::SeqCst), 0);
    // nothing is sent to pid 0 (that would be the whole process group)
    stop_standby_at_exit();
}

fn running(id: Option<i64>, uuid: &str, wrapper: u32) -> RunningGame {
    RunningGame {
        uuid: uuid.into(),
        game_id: id,
        name: uuid.into(),
        wrapper_pid: wrapper,
        pids: vec![wrapper],
        can_stop: true,
        ..Default::default()
    }
}

#[test]
fn the_game_a_row_names_is_the_one_raised_else_the_newest() {
    let l = [running(Some(7), "a", 1), running(Some(9), "b", 2)];
    let name = |k| pick_running(&l, k).map(|g| g.uuid.clone());
    assert_eq!(
        name(Some("7")).as_deref(),
        Some("a"),
        "the older game, by key"
    );
    assert_eq!(name(Some("9")).as_deref(), Some("b"));
    assert_eq!(
        name(Some("12")).as_deref(),
        Some("b"),
        "unknown key: the newest"
    );
    assert_eq!(name(None).as_deref(), Some("b"));
    assert!(pick_running(&[], Some("7")).is_none());
}

#[test]
fn every_way_back_to_the_game_goes_through_return_to_game_and_home_picks_the_start_channel() {
    let live = include_str!("../live.rs");
    let at = live.find("\"game.play\" =>").unwrap();
    assert!(live[at..at + 400].contains("self.return_to_game(Some(&key))"));
    let at = live.find("\"nav.home\" =>").unwrap();
    let arm = &live[at..at + 800];
    assert!(arm.contains("self.go(\"home\", \"\", \"\")"));
    assert!(arm.contains("\"Channels\", \"start\"") && arm.contains("self.select(start, -1)"));
    assert!(live.contains("Continue::Focus(k) => self.return_to_game(Some(&k))"));
}

#[test]
fn an_edit_profile_request_needs_a_scope_and_a_game_profile_an_id() {
    let req = |game: Option<&str>, scope: &str, id: &str| {
        dispatch(
            Some(10),
            Some(GuideRequest::EditProfile {
                game: game.map(String::from),
                scope: scope.into(),
                id: id.into(),
                slot: 0,
            }),
        )
        .act
    };
    assert_eq!(
        req(None, "global", ""),
        Some(Do::EditProfile {
            game: None,
            scope: "global".into(),
            id: String::new()
        })
    );
    assert!(req(Some("k"), "game", "p1").is_some());
    assert_eq!(req(Some("k"), "game", ""), None);
    assert_eq!(req(None, "game", "p1"), None);
    assert_eq!(req(None, "nope", "x"), None);
}

fn a_game() -> lco_core::tracker::RunningGame {
    lco_core::tracker::RunningGame {
        uuid: "u1".into(),
        game_id: Some(1),
        name: "Alpha".into(),
        wrapper_pid: 1,
        pids: vec![1],
        starts: Default::default(),
        can_stop: true,
        steam_appid: None,
        steam: None,
        window_pids: vec![],
    }
}

fn said(row: &Value, k: &str) -> String {
    text(&field(row, k))
}

fn row_of<'a>(rows: &'a [Value], id: &str) -> &'a Value {
    rows.iter().find(|r| said(r, "id") == id).expect("the row")
}

fn says_overlay(live: &Rc<Live>) -> bool {
    let Value::Model(m) = live.get("Lco", "features") else {
        panic!("no features");
    };
    m.iter().any(|v| text(&v) == "overlay")
}

#[test]
fn with_the_overlay_off_a_tap_goes_to_the_console_and_nothing_opens() {
    let r = crate::live::captures::tests::rig_on("_golden-api134");
    let live = &r.live;
    *live.running.borrow_mut() = vec![a_game()];
    live.focused.set(false);
    let tap = || {
        live.overlay.page.set(lco_core::guide::PAGE_BROWSER);
        live.buttons_held(&[Btn::Guide], false, false);
        live.buttons_held(&[], false, false);
        live.overlay.page.get()
    };
    // on: the tap asks for the guide
    assert_eq!(tap(), "");
    assert_eq!(live.overlay.asked_front.get(), 0);
    assert!(live.standby_wanted().is_some());
    live.in_game_flag(false);
    assert!(!live.shared.overlay_on());
    // off: no overlay is asked for, none waits, and nothing believes one is open
    assert_eq!(tap(), lco_core::guide::PAGE_BROWSER);
    assert_eq!(live.overlay.asked_front.get(), 1);
    live.overlay_open();
    assert_eq!(live.overlay.page.get(), lco_core::guide::PAGE_BROWSER);
    assert!(!live.overlay.child.get());
    assert!(live.standby_wanted().is_none());
    live.in_game_flag(true);
    assert!(live.standby_wanted().is_some());
}

#[test]
fn home_first_turns_the_tap_into_home() {
    let r = crate::live::captures::tests::rig_on("_golden-api134");
    let live = &r.live;
    *live.running.borrow_mut() = vec![a_game()];
    live.focused.set(false);
    let tap = || {
        live.overlay.page.set(lco_core::guide::PAGE_BROWSER);
        live.buttons_held(&[Btn::Guide], false, false);
        live.buttons_held(&[], false, false);
        live.overlay.page.get()
    };
    // the default is what it always was: the tap asks for the guide
    assert!(!live.shared.home_first());
    assert_eq!(live.home_choices().1, 0);
    let page = live.overlay_page();
    assert_eq!(field(row_of(&page, "home-button"), "selected"), n(0.0));
    assert_eq!(tap(), "");
    assert_eq!(live.overlay.asked_front.get(), 0);

    live.home_choose(1);
    assert!(live.shared.home_first());
    assert_eq!(
        said(row_of(&live.overlay_page(), "home-button"), "text"),
        "Home, hold for the menu"
    );
    assert_eq!(tap(), lco_core::guide::PAGE_BROWSER);
    assert_eq!(live.overlay.asked_front.get(), 1);
    // with the overlay off there is nothing to choose
    live.in_game_flag(false);
    assert!(
        !live
            .overlay_page()
            .iter()
            .any(|r| said(r, "id") == "home-button")
    );
    live.in_game_flag(true);
    live.home_choose(0);
    assert!(!live.shared.home_first());
}

#[test]
fn the_waiting_overlay_ends_and_starts_with_the_switch() {
    let mut life = Life::default();
    let args = a(&["--overlay"]);
    assert_eq!(life.want(Some(&args)), Step::Spawn);
    life.spawned(7, args.clone());
    // switched off while the game runs: what standby_wanted says then
    assert_eq!(life.want(None), Step::Kill(7));
    assert_eq!(life.waiting(), None);
}

#[test]
fn the_overlay_row_says_on_off_or_why_not() {
    let r = crate::live::captures::tests::rig_on("_golden-api134");
    let live = &r.live;
    live.put_features();
    let page = live.overlay_page();
    let row = row_of(&page, "in-game-overlay");
    assert_eq!(said(row, "kind"), "toggle");
    assert_eq!(field(row, "flag"), b(true));
    assert!(said(row, "help").contains("radial menus"));
    assert!(says_overlay(live));

    live.in_game_flag(false);
    let page = live.overlay_page();
    assert_eq!(field(row_of(&page, "in-game-overlay"), "flag"), b(false));
    assert_eq!(
        said(row_of(&page, "overlay-button"), "help"),
        "In a game: press or hold it to come back to the console."
    );
    assert!(!says_overlay(live));
    live.in_game_flag(true);
    assert!(says_overlay(live));

    use lco_desktop::layer_shell::{NO_LAYER_SHELL, Shell};
    live.overlay_desktop(Shell::Unknown);
    assert!(live.shared.overlay_on());
    live.overlay_desktop(Shell::No(NO_LAYER_SHELL));
    live.in_game_flag(true);
    let page = live.overlay_page();
    let row = row_of(&page, "in-game-overlay");
    assert_eq!(field(row, "flag"), b(false));
    assert_eq!(
        said(row, "help"),
        format!("{NO_LAYER_SHELL}, so the overlay is off.")
    );
    assert!(!says_overlay(live));
    // the setting is left as it was
    assert!(
        lco_core::config::Config::load_from(&r.tmp.path().join("config.toml"))
            .map_or(true, |c| c.in_game_overlay)
    );
}

/// The settings pages as a theme gets them: every switch is a switch, and none stands over another setting of its part.
#[test]
fn the_switches_stand_under_the_other_settings() {
    let r = crate::live::captures::tests::rig_on("_golden-api134");
    let live = &r.live;
    let page = |id: &str| -> Vec<(String, String)> {
        live.form_set_page_id(id);
        let form = live.get("Forms", "current");
        items_of(&field(&form, "rows"))
            .iter()
            .map(|r| (said(r, "id"), said(r, "kind")))
            .collect()
    };
    live.go("settings", ".", "");
    for (id, switches) in [
        (
            "overlay",
            &["in-game-overlay", "steam-memory", "steam-lean"][..],
        ),
        ("captures", &["share-recording", "share-mic"]),
        ("sound-console", &["sounds"]),
        ("sound-music", &["music"]),
        ("nexus", &["nexus-adult"]),
        ("updates", &["parts-auto"]),
        ("updates-foyer", &["updates-auto"]),
        ("game-page", &["online-info", "xbox-trailers"]),
        ("dashboard", &["welcome"]),
    ] {
        let rows = page(id);
        let end = rows
            .iter()
            .rposition(|r| r.1 != "info")
            .map_or(0, |i| i + 1);
        let last: Vec<&str> = rows[..end]
            .iter()
            .rev()
            .take(switches.len())
            .rev()
            .map(|r| r.0.as_str())
            .collect();
        assert_eq!(last, switches, "{id}: {rows:?}");
        let first = rows.iter().position(|r| r.1 == "toggle").unwrap();
        assert_eq!(end - first, switches.len(), "{id}: {rows:?}");
    }
    // a switch answers through the one way every switch does
    let on = |id: &str| {
        let form = live.get("Forms", "current");
        field(row_of(&items_of(&field(&form, "rows")), id), "flag") == b(true)
    };
    for (at, id) in [
        ("overlay", "in-game-overlay"),
        ("captures", "share-recording"),
        ("captures", "share-mic"),
        ("sound-console", "sounds"),
        ("sound-music", "music"),
        ("nexus", "nexus-adult"),
    ] {
        page(at);
        let was = on(id);
        live.form_set(id, if was { "false" } else { "true" });
        assert_eq!(on(id), !was, "{id}");
        live.form_set(id, if was { "true" } else { "false" });
        assert_eq!(on(id), was, "{id}");
    }
}
