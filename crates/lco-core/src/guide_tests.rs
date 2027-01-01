use super::*;

fn game(can_stop: bool) -> GuideFacts {
    GuideFacts {
        running: Some(RunningFacts {
            uuid: Default::default(),
            id: "7".into(),
            name: "Halo".into(),
            can_stop,
        }),
        running_count: 1,
        console_reachable: true,
        layout_managed: true,
        controllers: ControllerFact::Unknown,
        cards: false,
        friends: None,
    }
}
fn ids(r: &GuideRows) -> Vec<&str> {
    r.session.iter().map(|s| s.id.as_str()).collect()
}

#[test]
fn context_follows_overlay_and_game() {
    assert_eq!(GuideContext::of(false, false), GuideContext::Console);
    assert_eq!(GuideContext::of(true, false), GuideContext::ConsoleWithGame);
    assert_eq!(GuideContext::of(true, true), GuideContext::InGame);
    assert_eq!(GuideContext::of(false, true), GuideContext::InGame);
}

#[test]
fn console_without_a_game_has_no_session_rows() {
    let r = guide_rows(GuideContext::Console, &GuideFacts::default());
    assert!(r.session.is_empty() && r.extra.is_empty() && r.open_on.is_none());
    assert!(r.pages_enabled);
    // even with a stale game in the facts
    assert!(
        guide_rows(GuideContext::Console, &game(true))
            .session
            .is_empty()
    );
}

#[test]
fn console_with_a_game_starts_with_return_then_quit() {
    let r = guide_rows(GuideContext::ConsoleWithGame, &game(true));
    assert_eq!(ids(&r), [RESUME, QUIT_GAME]);
    assert!(r.session.iter().all(|s| s.enabled && s.reason.is_none()));
    assert!(r.extra.is_empty());
    assert_eq!(r.open_on, None);
    assert_eq!(r.session[0].label, "Return to game");
    assert_eq!(r.session[1].label, "Quit game");
    // an app is called one in a guide with cards
    let mut app = game(true);
    app.running.as_mut().unwrap().id = "app:youtube".into();
    let words = |f: &GuideFacts| {
        let r = guide_rows(GuideContext::InGame, f);
        r.session.into_iter().map(|s| s.label).collect::<Vec<_>>()
    };
    assert_eq!(words(&app), ["Return to game", "Quit game"]);
    app.cards = true;
    assert_eq!(words(&app), ["Return to app", "Close app"]);
    let mut own = game(true);
    own.cards = true;
    assert_eq!(words(&own), ["Return to game", "Quit game"]);
    // no game in the facts: no rows
    assert!(
        guide_rows(GuideContext::ConsoleWithGame, &GuideFacts::default())
            .session
            .is_empty()
    );
}

#[test]
fn a_steam_game_can_be_quit_like_any_other() {
    for ctx in [GuideContext::ConsoleWithGame, GuideContext::InGame] {
        let r = guide_rows(ctx, &game(true));
        assert!(r.session[0].enabled);
        assert!(r.session[1].enabled);
        assert!(r.session[1].reason.is_none());
    }
}

#[test]
fn in_game_opens_on_return_and_has_one_controllers_row_on_the_players_tab() {
    let r = guide_rows(GuideContext::InGame, &game(true));
    assert_eq!(ids(&r), [RESUME, QUIT_GAME]);
    assert_eq!(r.open_on.as_deref(), Some(RESUME));
    let e: Vec<_> = r.extra.iter().map(|e| (e.id.as_str(), e.tab)).collect();
    assert_eq!(e, [(CONTROLLERS, GuideTab::User)]);
    assert_eq!(CONTROLLERS, "nav.controllers");
    assert!(r.extra.iter().all(|e| e.enabled));
    // the three rows of the old Controllers tab are no longer offered (their ids still work)
    for old in [CONTROLLER_ORDER, CONTROLLER_SETTINGS, LAYOUT] {
        assert!(r.extra.iter().all(|e| e.id != old), "{old}");
    }
    // the console offers the row through its own table, not here
    assert!(
        guide_rows(GuideContext::Console, &game(true))
            .extra
            .is_empty()
    );
}

#[test]
fn the_controllers_row_follows_inputplumber() {
    let mut f = game(true);
    let rows = |f: &GuideFacts| guide_rows(GuideContext::InGame, f).extra;
    for c in [
        ControllerFact::Unknown,
        ControllerFact::Managing,
        ControllerFact::NotManaging,
    ] {
        f.controllers = c;
        assert!(rows(&f).iter().all(|e| e.enabled && e.reason.is_none()));
    }
    f.controllers = ControllerFact::Unreachable;
    for e in rows(&f) {
        assert!(!e.enabled);
        assert_eq!(e.reason.as_deref(), Some(IP_OFF_HINT));
    }
}

#[test]
fn pages_are_off_when_the_console_is_gone_but_the_controllers_row_stays() {
    let mut f = game(true);
    f.layout_managed = false;
    f.console_reachable = false;
    let r = guide_rows(GuideContext::InGame, &f);
    assert!(r.extra[0].enabled);
    assert!(!r.pages_enabled);
    assert!(r.session.iter().all(|s| s.id != RESUME || s.enabled));
}

#[test]
fn main_rows_stay_within_the_guide_view_cap() {
    // guide-view.slint sorts at most 24 main rows; the console's own rows (Home, Profile,
    // Settings, Extensions, Power ...) come on top of these, so session + extra must leave room.
    const CAP: usize = 24;
    const CONSOLE_OWN: usize = 8;
    for ctx in [
        GuideContext::Console,
        GuideContext::ConsoleWithGame,
        GuideContext::InGame,
    ] {
        for c in [
            ControllerFact::Unknown,
            ControllerFact::Managing,
            ControllerFact::NotManaging,
            ControllerFact::Unreachable,
        ] {
            let mut f = game(true);
            f.controllers = c;
            let r = guide_rows(ctx, &f);
            let n = r.session.len() + r.extra.len();
            assert!(n + CONSOLE_OWN <= CAP, "{ctx:?}: {n} rows");
        }
    }
}

#[test]
fn quit_has_the_stop_sign_and_no_hint_for_a_single_game() {
    let r = guide_rows(GuideContext::ConsoleWithGame, &game(true));
    assert_eq!(r.session[1].icon, "stop");
    assert_eq!(r.session[0].icon, "play-last");
    assert!(r.session.iter().all(|s| s.hint.is_none()));
}

#[test]
fn with_several_games_the_session_rows_name_the_newest() {
    let mut f = game(true);
    f.running_count = 2;
    let r = guide_rows(GuideContext::InGame, &f);
    assert!(r.session.iter().all(|s| s.hint.as_deref() == Some("Halo")));
}

fn v(l: &[&str]) -> Vec<String> {
    l.iter().map(|s| s.to_string()).collect()
}

#[test]
fn the_cursor_stays_on_its_row_when_rows_come_and_go() {
    let old = v(&["home", "library", "search"]);
    let new = v(&["resume", "quit", "home", "library", "search"]);
    assert_eq!(cursor_after(&old, &new, 1), 3); // library
    assert_eq!(cursor_after(&new, &old, 3), 1); // and back
    // the row itself went: the old place, kept in range
    assert_eq!(cursor_after(&new, &old, 0), 0);
    assert_eq!(cursor_after(&new, &old, 4), 2);
    assert_eq!(cursor_after(&old, &[], 1), 0);
    assert_eq!(cursor_after(&[], &old, 5), 2);
}

#[test]
fn the_runtime_paths_are_private_and_follow_xdg() {
    use std::os::unix::fs::PermissionsExt;
    let d = tempfile::tempdir().unwrap();
    let tmp = Path::new("/tmp");
    assert_eq!(
        runtime_dir_in(Some(d.path()), tmp),
        d.path().join("lutris-console/guide")
    );
    // empty or relative XDG_RUNTIME_DIR counts as unset
    for bad in [Path::new(""), Path::new("run/user")] {
        let p = runtime_dir_in(Some(bad), tmp);
        assert!(
            p.to_string_lossy().starts_with("/tmp/lutris-console-") && p.ends_with("guide"),
            "{p:?}"
        );
    }
    assert_eq!(
        runtime_dir_in(None, tmp),
        runtime_dir_in(Some(Path::new("")), tmp)
    );
    // created 0700, also the parent; a wider existing folder is tightened
    let g = d.path().join("lutris-console/guide");
    make_private(&g).unwrap();
    for p in [g.clone(), g.parent().unwrap().to_owned()] {
        assert_eq!(
            std::fs::metadata(&p).unwrap().permissions().mode() & 0o777,
            0o700
        );
    }
    std::fs::set_permissions(&g, std::fs::Permissions::from_mode(0o755)).unwrap();
    make_private(&g).unwrap();
    assert_eq!(
        std::fs::metadata(&g).unwrap().permissions().mode() & 0o777,
        0o700
    );
}

#[test]
fn the_public_helpers_name_the_files_in_one_folder() {
    // no env change (tests run in parallel): only the shape
    let d = runtime_dir();
    assert_eq!(snapshot_path(), d.join("snapshot.json"));
    assert_eq!(request_path(), d.join("request.json"));
    let t = thumbs_dir();
    assert_eq!(t, d.join("thumbs"));
    assert!(t.is_dir());
}

#[test]
fn a_newer_writer_gives_a_version_error_not_a_variant_error() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("r.json");
    std::fs::write(
        &p,
        r#"{"version":2,"seq":1,"request":{"type":"something-new","x":1}}"#,
    )
    .unwrap();
    let e = GuideRequestFile::read(&p).unwrap_err().to_string();
    assert!(e.contains("format version 2"), "{e}");
    std::fs::write(&p, r#"{"seq":1}"#).unwrap();
    assert!(
        GuideRequestFile::read(&p)
            .unwrap_err()
            .to_string()
            .contains("no format version")
    );
    // the same version with an unknown variant is still an error, but a plain one
    std::fs::write(
        &p,
        r#"{"version":1,"seq":1,"request":{"type":"something-new"}}"#,
    )
    .unwrap();
    assert!(GuideRequestFile::read(&p).is_err());
}

#[test]
fn writers_use_their_own_temp_names_and_leave_none_behind() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("snapshot.json");
    let s = snapshot();
    let threads: Vec<_> = (0..8)
        .map(|_| {
            let (p, s) = (p.clone(), s.clone());
            std::thread::spawn(move || {
                for _ in 0..20 {
                    s.write(&p).unwrap();
                }
            })
        })
        .collect();
    for t in threads {
        t.join().unwrap();
    }
    assert_eq!(GuideSnapshot::read(&p).unwrap(), s);
    let left: Vec<_> = std::fs::read_dir(d.path()).unwrap().collect();
    assert_eq!(left.len(), 1, "{left:?}");
}

#[test]
fn quit_confirm_is_one_rule_with_cancel_last() {
    let (t, body, b) = quit_confirm();
    assert_eq!(t, "Stop the game?");
    assert_eq!(body, "What you have not saved in the game is lost.");
    assert_eq!(b, ["Stop", "Cancel"]);
}

#[test]
fn an_app_is_closed_and_a_game_is_stopped() {
    assert_eq!(subject_kind("app:youtube"), SUBJECT_APP);
    // an app the console does not know yet is still an app, not a game
    assert_eq!(subject_kind("app:netflix"), SUBJECT_APP);
    assert_eq!(subject_kind("7"), SUBJECT_GAME);
    assert_eq!(subject_kind("steam-570"), SUBJECT_GAME);
    assert_eq!(subject_kind(""), SUBJECT_GAME);
    let (t, body, b) = stop_confirm(SUBJECT_APP);
    assert_eq!(t, "Close the app?");
    assert_eq!(body, "Anything playing in it stops.");
    assert_eq!(b, ["Close", "Cancel"]);
    assert_eq!(stop_confirm(SUBJECT_GAME), quit_confirm());
    assert_eq!(stop_confirm("someday"), quit_confirm());
    assert_eq!(stop_title(SUBJECT_APP, "YouTube"), "Close YouTube?");
    assert_eq!(stop_title(SUBJECT_GAME, "Halo"), "Stop Halo?");
    assert_eq!(stop_title(SUBJECT_APP, ""), "Close the app?");
    assert_eq!(stop_title(SUBJECT_GAME, ""), "Stop the game?");
    // the running facts of an app carry its key as uuid (and as id, it has no library id)
    let facts = |uuid: &str, id: &str| RunningFacts {
        uuid: uuid.into(),
        id: id.into(),
        name: "YouTube".into(),
        can_stop: true,
    };
    assert_eq!(facts("app:youtube", "app:youtube").kind(), SUBJECT_APP);
    assert_eq!(facts("", "app:youtube").kind(), SUBJECT_APP);
    assert_eq!(facts("app:youtube", "").kind(), SUBJECT_APP);
    assert_eq!(facts("6f1c-uuid", "7").kind(), SUBJECT_GAME);
    assert_eq!(game(true).running.unwrap().kind(), SUBJECT_GAME);
}

#[test]
fn the_initial_of_a_name_is_its_first_letter() {
    assert_eq!(initial("celeste"), "C");
    assert_eq!(initial("  The Witcher"), "T");
    assert_eq!(initial("- 7 Days"), "7");
    assert_eq!(initial("\u{30b2}\u{30fc}\u{30e0}"), "\u{30b2}");
    assert_eq!(initial("..."), ".");
    assert_eq!(initial(""), "?");
}

fn snapshot() -> GuideSnapshot {
    GuideSnapshot {
        version: FORMAT_VERSION,
        profile_name: "Sam".into(),
        user_rows: vec![SnapRow {
            id: "nav.home".into(),
            label: "Home".into(),
            enabled: true,
            hint: String::new(),
        }],
        settings_rows: vec![SnapRow {
            id: "nav.settings".into(),
            label: "Settings".into(),
            enabled: true,
            hint: String::new(),
        }],
        favourites: vec![SnapGame {
            id: "3".into(),
            uuid: "u-3".into(),
            name: "Celeste".into(),
            thumbnail: Some("/tmp/c.png".into()),
            cover: Some("/tmp/c.jpg".into()),
        }],
        recent: vec![SnapGame {
            id: "4".into(),
            uuid: "u-4".into(),
            name: "Hades".into(),
            thumbnail: None,
            cover: None,
        }],
        running: game(false).running,
        context: GuideContext::ConsoleWithGame,
        portrait: None,
        running_thumbnail: None,
        running_wide: None,
        power_rows: None,
        motion: Default::default(),
        page: String::new(),
        share: None,
    }
}

#[test]
fn the_running_thumbnail_round_trips_and_an_old_file_has_none() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("guide.json");
    let mut s = snapshot();
    s.running_thumbnail = Some("/tmp/run.png".into());
    s.write(&p).unwrap();
    assert_eq!(GuideSnapshot::read(&p).unwrap(), s);
    // a file of the same version from before the field: it reads as none
    let mut v: serde_json::Value = serde_json::from_slice(&std::fs::read(&p).unwrap()).unwrap();
    v.as_object_mut().unwrap().remove("running_thumbnail");
    std::fs::write(&p, serde_json::to_vec(&v).unwrap()).unwrap();
    assert_eq!(GuideSnapshot::read(&p).unwrap().running_thumbnail, None);
    // a field this build does not know is skipped, so an older reader keeps working
    v.as_object_mut().unwrap().insert("later".into(), 1.into());
    std::fs::write(&p, serde_json::to_vec(&v).unwrap()).unwrap();
    assert!(GuideSnapshot::read(&p).is_ok());
}

#[test]
fn the_snapshot_round_trips_through_a_file() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("guide.json");
    let s = snapshot();
    s.write(&p).unwrap();
    assert_eq!(GuideSnapshot::read(&p).unwrap(), s);
    assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 1);
}

#[test]
fn every_request_round_trips_and_a_wrong_version_is_refused() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("request.json");
    let all = [
        GuideRequest::OpenPage {
            page: "nav.library".into(),
        },
        GuideRequest::OpenGame {
            uuid: "u-4".into(),
            menu: true,
        },
        GuideRequest::Power {
            action: PowerAction::Shutdown,
        },
        GuideRequest::Home,
        GuideRequest::EditProfile {
            game: Some("steam:1".into()),
            scope: "game".into(),
            id: "p17".into(),
            slot: 1,
        },
        GuideRequest::EditProfile {
            game: None,
            scope: "global".into(),
            id: String::new(),
            slot: 0,
        },
        GuideRequest::OpenFolder {
            path: "/home/u/Videos/Foyer/A Game".into(),
        },
        GuideRequest::QuitGame { uuid: "u-4".into() },
    ];
    for (i, request) in all.into_iter().enumerate() {
        let f = GuideRequestFile {
            version: FORMAT_VERSION,
            seq: i as u64,
            request,
        };
        f.write(&p).unwrap();
        assert_eq!(GuideRequestFile::read(&p).unwrap(), f);
    }
    let text = std::fs::read_to_string(&p).unwrap();
    assert!(text.contains("\"type\":\"quit-game\""), "{text}");
    std::fs::write(&p, text.replace("\"version\":1", "\"version\":2")).unwrap();
    assert!(GuideRequestFile::read(&p).is_err());
    std::fs::write(&p, "{").unwrap();
    assert!(GuideRequestFile::read(&p).is_err());
    // the editor request (the last one written) has its kebab-case name and keeps the format version
    let edit = GuideRequestFile {
        version: FORMAT_VERSION,
        seq: 9,
        request: GuideRequest::EditProfile {
            game: Some("steam:1".into()),
            scope: "game".into(),
            id: "p17".into(),
            slot: 1,
        },
    };
    edit.write(&p).unwrap();
    let t = std::fs::read_to_string(&p).unwrap();
    assert!(
        t.contains("\"type\":\"edit-profile\"") && t.contains("\"version\":1"),
        "{t}"
    );
    assert_eq!(GuideRequestFile::read(&p).unwrap(), edit);
    let folder = GuideRequestFile {
        version: FORMAT_VERSION,
        seq: 10,
        request: GuideRequest::OpenFolder {
            path: "/v/Foyer/G".into(),
        },
    };
    folder.write(&p).unwrap();
    let t = std::fs::read_to_string(&p).unwrap();
    assert!(t.contains("\"type\":\"open-folder\""), "{t}");
    // a request written without the game reads as none
    std::fs::write(
        &p,
        r#"{"version":1,"seq":1,"request":{"type":"edit-profile","scope":"global","id":"","slot":0}}"#,
    )
    .unwrap();
    assert!(matches!(
        GuideRequestFile::read(&p).unwrap().request,
        GuideRequest::EditProfile { game: None, .. }
    ));
}

#[test]
fn a_notice_goes_through_its_file() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("notice.json");
    let n = Notice::new("Downloaded report.pdf", "download", "ok", 3000);
    n.write(&p).unwrap();
    assert_eq!(Notice::read(&p).unwrap(), n);
    std::fs::write(&p, "{").unwrap();
    assert!(Notice::read(&p).is_err());
}

#[test]
fn a_notice_stands_for_its_time_and_an_old_one_always() {
    let mut n = Notice::new("Zoom 110 %", "zoom", "info", 2500);
    assert!(n.at_ms > 0);
    assert!(n.stands(n.at_ms));
    assert!(n.stands(n.at_ms + 2499));
    assert!(!n.stands(n.at_ms + 2500));
    // a file of an older writer has no time: it stands
    n.at_ms = 0;
    assert!(n.stands(u64::MAX));
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("notice.json");
    std::fs::write(
        &p,
        format!(r#"{{"version":{FORMAT_VERSION},"text":"t","icon":"i","kind":"info","ms":5}}"#),
    )
    .unwrap();
    assert_eq!(Notice::read(&p).unwrap().at_ms, 0);
}

#[test]
fn a_strip_goes_through_its_file() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("strip.json");
    for s in [
        Strip::off(),
        Strip::new(true, false),
        Strip::new(true, true),
    ] {
        s.write(&p).unwrap();
        assert_eq!(Strip::read(&p).unwrap(), s);
    }
    std::fs::write(&p, r#"{"version":0,"on":true,"held":false}"#).unwrap();
    assert!(Strip::read(&p).is_err());
}

#[test]
fn the_overlay_reads_what_the_rows_of_the_friends_say() {
    for (online, waiting) in [(None, 0), (Some(4), 0), (Some(13), 3)] {
        let b = FriendsBrief {
            online,
            waiting,
            alone: false,
        };
        let l = b.rows();
        assert_eq!(FriendsBrief::read(&l[0].3, Some(&l[1].3)), b);
    }
    // one row for both: what waits is said first
    for (online, waiting, says) in [(None, 0, ""), (Some(4), 0, "4 online"), (None, 3, "3 new")] {
        let b = FriendsBrief {
            online,
            waiting,
            alone: true,
        };
        let l = b.rows();
        assert_eq!((l.len(), l[0].0, l[0].3.as_str()), (1, FRIENDS, says));
        assert_eq!(FriendsBrief::read(&l[0].3, None), b);
    }
    let both = FriendsBrief {
        online: Some(4),
        waiting: 3,
        alone: true,
    };
    assert_eq!(both.rows()[0].3, "3 new");
}
