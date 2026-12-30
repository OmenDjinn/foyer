use super::fake::*;
use super::*;
use std::sync::mpsc::channel;

fn uid() -> u32 {
    nix::unistd::getuid().as_raw()
}

fn wrapper(root: &Path, pid: u32, uuid: &str, name: &str, start: u64, extra: &[(&str, &str)]) {
    let mut env = vec![("LUTRIS_GAME_UUID", uuid), ("GAME_NAME", name)];
    env.extend_from_slice(extra);
    add_proc(
        root,
        pid,
        "lutris-wrapper",
        1,
        start,
        &env,
        &["python3", "/usr/share/lutris/bin/lutris-wrapper", name],
        "S",
    );
}

fn child(root: &Path, pid: u32, comm: &str, ppid: u32, start: u64) {
    add_proc(root, pid, comm, ppid, start, &[], &[comm], "S");
}

#[test]
fn groups_by_uuid_and_ignores_others() {
    let t = root();
    let r = t.path();
    wrapper(r, BASE + 100, "a", "Alpha", 500, &[]);
    child(r, BASE + 101, "game", BASE + 100, 600);
    wrapper(r, BASE + 200, "b", "Beta", 900, &[]);
    // an unrelated process with the uuid in its environment is not a wrapper and
    // not a descendant: it is not part of any group
    add_proc(
        r,
        BASE + 300,
        "bash",
        1,
        1,
        &[("HOME", "/x")],
        &["bash"],
        "S",
    );
    add_proc(
        r,
        BASE + 301,
        "stray",
        1,
        700,
        &[("LUTRIS_GAME_UUID", "a")],
        &["stray"],
        "S",
    );
    let g = scan(r, uid(), &[]);
    assert_eq!(g.len(), 2);
    assert_eq!((g[0].name.as_str(), g[1].name.as_str()), ("Alpha", "Beta"));
    assert_eq!(g[0].pids, [BASE + 100, BASE + 101]);
    assert_eq!(g[1].pids, [BASE + 200]);
    assert_eq!(g[0].wrapper_pid, BASE + 100);
    assert_eq!(g[0].starts[&(BASE + 101)], 600);
    assert_eq!(g[0].uuid, "a");
    assert!(g[0].can_stop && g[0].game_id.is_none());
}

#[test]
fn grandchildren_and_orphans_under_the_subreaper_are_found() {
    let t = root();
    let r = t.path();
    wrapper(r, BASE + 10, "a", "Deep", 10, &[]);
    child(r, BASE + 11, "sh", BASE + 10, 11);
    child(r, BASE + 12, "wine", BASE + 11, 12);
    child(r, BASE + 13, "wineserver", BASE + 10, 13); // daemonised, reparented to the wrapper
    let g = scan(r, uid(), &[]);
    assert_eq!(g[0].pids, [BASE + 10, BASE + 11, BASE + 12, BASE + 13]);
}

#[test]
fn wrapper_found_by_interpreter_cmdline() {
    let t = root();
    let r = t.path();
    add_proc(
        r,
        BASE + 5,
        "python3",
        1,
        5,
        &[("LUTRIS_GAME_UUID", "p"), ("GAME_NAME", "Py")],
        &[
            "python3",
            "/usr/share/lutris/bin/lutris-wrapper",
            "Py",
            "0",
            "0",
        ],
        "S",
    );
    // a python process that is not a wrapper is ignored even with the uuid set
    add_proc(
        r,
        BASE + 6,
        "python3",
        1,
        6,
        &[("LUTRIS_GAME_UUID", "q")],
        &["python3", "script.py"],
        "S",
    );
    let g = scan(r, uid(), &[]);
    assert_eq!(g.len(), 1);
    assert_eq!(g[0].uuid, "p");
}

#[test]
fn name_falls_back_to_comm_and_wrapper_needs_a_uuid() {
    let t = root();
    let r = t.path();
    add_proc(
        r,
        BASE + 1,
        "lutris-wrapper",
        1,
        1,
        &[("LUTRIS_GAME_UUID", "a")],
        &["lutris-wrapper"],
        "S",
    );
    add_proc(
        r,
        BASE + 2,
        "lutris-wrapper",
        1,
        2,
        &[],
        &["lutris-wrapper"],
        "S",
    );
    let g = scan(r, uid(), &[]);
    assert_eq!(g.len(), 1);
    assert_eq!(g[0].name, "lutris-wrapper");
}

#[test]
fn other_users_and_zombies_ignored() {
    let t = root();
    let r = t.path();
    add_proc(
        r,
        BASE + 1,
        "lutris-wrapper",
        1,
        1,
        &[("LUTRIS_GAME_UUID", "z"), ("GAME_NAME", "Z")],
        &["lutris-wrapper"],
        "Z",
    );
    wrapper(r, BASE + 2, "b", "Mine", 2, &[]);
    child(r, BASE + 3, "dead", BASE + 2, 3);
    std::fs::write(
        r.join((BASE + 3).to_string()).join("stat"),
        format!(
            "{} (dead) Z {} {} 3 0 0\n",
            BASE + 3,
            BASE + 2,
            vec!["0"; 17].join(" ")
        ),
    )
    .unwrap();
    let g = scan(r, uid(), &[]);
    assert_eq!(g.len(), 1);
    assert_eq!(g[0].pids, [BASE + 2], "zombie member left out");
    assert!(scan(r, uid() + 1, &[]).is_empty(), "other uid sees nothing");
}

#[test]
fn maps_game_id_by_name_and_directory() {
    let t = root();
    let r = t.path();
    wrapper(
        r,
        BASE + 1,
        "a",
        "Twin",
        1,
        &[("GAME_DIRECTORY", "/games/two")],
    );
    let mut g1 = Game::fake(900001, "Twin");
    g1.directory = "/games/one".into();
    let mut g2 = Game::fake(900002, "Twin");
    g2.directory = "/games/two".into();
    let other = Game::fake(900003, "Other");
    let games = [g1.clone(), g2, other];
    assert_eq!(scan(r, uid(), &games)[0].game_id, Some(900002));
    // no directory match among several of the same name: no guess
    let mut again = games.clone();
    again[1].directory = "/elsewhere".into();
    assert_eq!(scan(r, uid(), &again)[0].game_id, None);
    // unknown name: no id, the uuid still identifies the group
    assert_eq!(scan(r, uid(), &[Game::fake(5, "Nope")])[0].game_id, None);
}

fn wrapper_under(root: &Path, pid: u32, ppid: u32, extra: &[(&str, &str)]) {
    let mut env = vec![("LUTRIS_GAME_UUID", "a"), ("GAME_NAME", "G")];
    env.extend_from_slice(extra);
    add_proc(
        root,
        pid,
        "lutris-wrapper",
        ppid,
        3,
        &env,
        &["lutris-wrapper"],
        "S",
    );
}

#[test]
fn steam_launches_are_marked_steam() {
    // a Steam process above the wrapper: reaper, the REAL 15-character cut of
    // steam-launch-wrapper (what /proc/<pid>/comm gives), and the client itself
    for anc in ["reaper", "steam-launch-wr", "steam"] {
        assert!(anc.len() <= 15);
        let t = root();
        let r = t.path();
        child(r, BASE + 50, anc, 1, 1);
        child(r, BASE + 60, "sh", BASE + 50, 2);
        wrapper_under(r, BASE + 100, BASE + 60, &[]);
        assert!(scan(r, uid(), &[])[0].steam.is_some(), "ancestor {anc}");
    }
    // the Steam client binary inside the group (Lutris's steam runner starts it)
    let t = root();
    let r = t.path();
    wrapper_under(r, BASE + 100, 1, &[]);
    add_proc(
        r,
        BASE + 101,
        "steam",
        BASE + 100,
        4,
        &[],
        &[
            "/home/u/.local/share/Steam/ubuntu12_32/steam",
            "-applaunch",
            "5",
        ],
        "S",
    );
    assert!(
        scan(r, uid(), &[])[0].steam.is_some(),
        "steam client member"
    );
}

#[test]
fn umu_proton_games_are_stoppable_whatever_steam_variables_say() {
    // umu sets SteamAppId, SteamGameId and STEAM_COMPAT_* for the game and runs it under its own
    // `reaper`: the old env/ancestor test refused Stop for every such game
    let steamish = [
        ("SteamAppId", "0"),
        ("SteamGameId", "0"),
        ("STEAM_COMPAT_APP_ID", "0"),
        ("STEAM_COMPAT_DATA_PATH", "/pfx"),
    ];
    let t = root();
    let r = t.path();
    let mut env = steamish.to_vec();
    env.push(("UMU_ID", "umu-0"));
    wrapper_under(r, BASE + 100, 1, &env);
    add_proc(
        r,
        BASE + 101,
        "umu-run",
        BASE + 100,
        4,
        &steamish,
        &["python3", "/usr/bin/umu-run", "g.exe"],
        "S",
    );
    add_proc(
        r,
        BASE + 102,
        "reaper",
        BASE + 101,
        5,
        &steamish,
        &["reaper", "SteamLaunch"],
        "S",
    );
    add_proc(
        r,
        BASE + 103,
        "game.exe",
        BASE + 102,
        6,
        &steamish,
        &["game.exe"],
        "S",
    );
    let g = scan(r, uid(), &[]);
    assert!(g[0].can_stop, "umu game with UMU_ID");
    assert_eq!(g[0].pids.len(), 4);

    // UMU_ID only on a member, no variable on the wrapper
    let t = root();
    let r = t.path();
    wrapper_under(r, BASE + 100, 1, &steamish);
    add_proc(
        r,
        BASE + 102,
        "reaper",
        BASE + 100,
        5,
        &steamish,
        &["reaper", "SteamLaunch"],
        "S",
    );
    add_proc(
        r,
        BASE + 103,
        "game.exe",
        BASE + 102,
        6,
        &[("UMU_ID", "x"), ("SteamAppId", "0")],
        &["game.exe"],
        "S",
    );
    assert!(scan(r, uid(), &[])[0].steam.is_none(), "UMU_ID on a member");

    // umu-run in the command line, nothing else
    let t = root();
    let r = t.path();
    wrapper_under(r, BASE + 100, 1, &steamish);
    add_proc(
        r,
        BASE + 101,
        "python3",
        BASE + 100,
        4,
        &steamish,
        &["python3", "/usr/bin/umu-run", "g.exe"],
        "S",
    );
    assert!(scan(r, uid(), &[])[0].steam.is_none(), "umu-run member");

    // Steam variables alone, no umu and no Steam above: not a reason to refuse
    let t = root();
    let r = t.path();
    wrapper_under(r, BASE + 100, 1, &steamish);
    child(r, BASE + 101, "reaper", BASE + 100, 4); // a reaper INSIDE the group is not an ancestor
    assert!(
        scan(r, uid(), &[])[0].steam.is_none(),
        "env alone does not decide"
    );
}

#[test]
fn a_console_started_from_steam_does_not_make_every_game_unstoppable() {
    // reaper (Steam) -> console -> lutris -> wrapper: the walk stops at the console
    let t = root();
    let r = t.path();
    child(r, BASE + 10, "reaper", 1, 1);
    child(r, BASE + 20, "lutris-console", BASE + 10, 2);
    child(r, BASE + 30, "lutris", BASE + 20, 3);
    wrapper_under(r, BASE + 100, BASE + 30, &[]);
    assert!(scan_as(r, uid(), &[], BASE + 20)[0].steam.is_none());
    // seen from somewhere else (the console is not in it) a plain `lutris` under Steam's
    // reaper may be a Steam shortcut's: still Steam's, Stop is refused
    assert!(scan_as(r, uid(), &[], BASE + 999)[0].steam.is_some());
    // Steam between the console and the wrapper (Steam started this game): still Steam's
    let t = root();
    let r = t.path();
    child(r, BASE + 20, "lutris-console", 1, 2);
    child(r, BASE + 25, "steam-launch-wr", BASE + 20, 2);
    wrapper_under(r, BASE + 100, BASE + 25, &[]);
    assert!(scan_as(r, uid(), &[], BASE + 20)[0].steam.is_some());
}

/// A Lutris (any comm) under Steam's reaper, with `mark` in its environment, a wrapper below
/// it, and a live console process BASE+500 (start 7) somewhere else.
fn lutris_under_reaper(r: &Path, comm: &str, cmd: &[&str], mark: Option<&str>) {
    lutris_under_reaper_as(r, comm, cmd, mark, "lutris-console")
}

/// [`lutris_under_reaper`] with the `comm` of the live console chosen (a renamed binary).
fn lutris_under_reaper_as(
    r: &Path,
    comm: &str,
    cmd: &[&str],
    mark: Option<&str>,
    console_comm: &str,
) {
    child(r, BASE + 10, "reaper", 1, 1);
    child(r, BASE + 500, console_comm, 1, 7);
    let env: Vec<(&str, &str)> = mark
        .map(|m| (crate::launch::LAUNCH_MARK, m))
        .into_iter()
        .collect();
    add_proc(r, BASE + 30, comm, BASE + 10, 3, &env, cmd, "S");
    wrapper_under(r, BASE + 100, BASE + 30, &[]);
}

#[test]
fn an_old_lutris_window_under_steams_reaper_does_not_block_stop() {
    // r8-CF-2: reaper (Steam) -> old lutris -> wrapper; the console is elsewhere
    let live = format!("{}:7", BASE + 500);
    let t = root();
    let r = t.path();
    lutris_under_reaper(r, "lutris", &["lutris"], Some(&live));
    assert!(scan_as(r, uid(), &[], BASE + 999)[0].steam.is_none());
    // the same tree with a Lutris that Steam's shortcut started (no mark): Steam's game
    let t = root();
    let r = t.path();
    lutris_under_reaper(r, "lutris", &["lutris"], None);
    assert!(scan_as(r, uid(), &[], BASE + 999)[0].steam.is_some());
    // without the Lutris window in between it is a Steam launch
    let t = root();
    let r = t.path();
    child(r, BASE + 10, "reaper", 1, 1);
    wrapper_under(r, BASE + 100, BASE + 10, &[]);
    assert!(scan_as(r, uid(), &[], BASE + 999)[0].steam.is_some());
}

#[test]
fn a_lutris_that_runs_as_python3_is_found_by_its_mark_not_its_comm() {
    // r21-TP-1: the user's Lutris is `python3 .../lutris-steamgrid/bin/lutris-steamgrid`
    let cmd = [
        "python3",
        "/home/u/.local/share/lutris/lutris-steamgrid/bin/lutris-steamgrid",
    ];
    let live = format!("{}:7", BASE + 500);
    let t = root();
    lutris_under_reaper(t.path(), "python3", &cmd, Some(&live));
    assert!(
        scan_as(t.path(), uid(), &[], BASE + 999)[0].steam.is_none(),
        "marked: stoppable"
    );
    let t = root();
    lutris_under_reaper(t.path(), "python3", &cmd, None);
    assert!(
        scan_as(t.path(), uid(), &[], BASE + 999)[0].steam.is_some(),
        "unmarked: refused"
    );
}

#[test]
fn an_ancestor_that_does_not_look_like_lutris_is_not_read_for_the_mark() {
    // SIDE-env-reads: a live mark on a process that names no lutris is not looked at
    let t = root();
    lutris_under_reaper(
        t.path(),
        "bash",
        &["bash", "-c", "/opt/launcher.sh"],
        Some(&format!("{}:7", BASE + 500)),
    );
    assert!(
        scan_as(t.path(), uid(), &[], BASE + 999)[0].steam.is_some(),
        "the environ of a shell is not read, so its mark proves nothing"
    );
}

#[test]
fn a_mark_of_a_console_that_is_gone_or_a_bare_one_proves_nothing() {
    // r21-TP-5
    for mark in [
        format!("{}:7", BASE + 501), // no such process
        format!("{}:8", BASE + 500), // the pid was reused: another start time
        "1".to_string(),             // the old bare mark
        "garbage".to_string(),
    ] {
        let t = root();
        lutris_under_reaper(t.path(), "lutris", &["lutris"], Some(&mark));
        assert!(
            scan_as(t.path(), uid(), &[], BASE + 999)[0].steam.is_some(),
            "{mark}"
        );
    }
    // the console itself (me) counts even when its comm is not lutris-console (a renamed binary
    // or a wrapper): the `cp == me` rule alone, since the comm is python3 here (r2b-core-1-3)
    let live = format!("{}:7", BASE + 500);
    let t = root();
    lutris_under_reaper_as(t.path(), "lutris", &["lutris"], Some(&live), "python3");
    assert!(scan_as(t.path(), uid(), &[], BASE + 500)[0].steam.is_none());
    // a live process with another comm and the right start time, which is not me, proves nothing
    let t = root();
    lutris_under_reaper_as(t.path(), "lutris", &["lutris"], Some(&live), "python3");
    assert!(
        scan_as(t.path(), uid(), &[], BASE + 999)[0].steam.is_some(),
        "a mark of a process that is neither me nor a lutris-console"
    );
    // and the comm rule alone: the console is not me but is called lutris-console
    let t = root();
    lutris_under_reaper_as(
        t.path(),
        "lutris",
        &["lutris"],
        Some(&live),
        "lutris-console",
    );
    assert!(scan_as(t.path(), uid(), &[], BASE + 999)[0].steam.is_none());
}

/// Wait until `cond` holds (up to 10 s).
fn wait_for(what: &str, mut cond: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(10);
    while !cond() {
        assert!(Instant::now() < end, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn one_scan_that_misses_a_group_sends_nothing_and_two_send_one_empty_event() {
    // r21-TP-4: the debounce in the running thread, with a fake /proc where the wrapper
    // directory is moved away for one scan, then for two. Each poke is one scan.
    let t = root();
    let r = t.path();
    wrapper(r, BASE + 100, "a", "Alpha", 500, &[]);
    let away = t.path().join("away");
    std::fs::create_dir(&away).unwrap();
    let (tx, rx) = mpsc::channel();
    let tr = Tracker::spawn(
        TrackerConfig {
            proc_root: r.to_owned(),
            // a poke boosts to the busy interval: far away, so only pokes make scans
            busy_interval: Duration::from_secs(3600),
            idle_interval: Duration::from_secs(3600),
            idle_max: Duration::ZERO,
            steam_bridge: None,
        },
        vec![],
        tx,
    );
    let TrackerEvent::Running(first) = rx.recv_timeout(Duration::from_secs(10)).unwrap();
    assert_eq!(first.len(), 1);
    let hide = |on: bool| {
        let (from, to) = (r.join((BASE + 100).to_string()), away.join("p"));
        if on {
            std::fs::rename(from, to).unwrap();
        } else {
            std::fs::rename(to, from).unwrap();
        }
    };
    let scan_once = |tr: &Tracker| {
        let n = tr.scans();
        tr.poke();
        wait_for("a scan", || tr.scans() > n);
    };
    wait_for("the first scan", || tr.scans() >= 1);
    // gone for one scan, back for the next: no event at all
    hide(true);
    scan_once(&tr);
    hide(false);
    scan_once(&tr);
    assert!(rx.try_recv().is_err(), "one missed scan is not an end");
    // gone for two scans: exactly one empty event, and no second one after a third scan
    hide(true);
    scan_once(&tr);
    assert!(rx.try_recv().is_err(), "the first missed scan stays quiet");
    scan_once(&tr);
    assert_eq!(rx.try_recv().unwrap(), TrackerEvent::Running(vec![]));
    scan_once(&tr);
    assert!(rx.try_recv().is_err(), "reported once");
}

fn rg(uuid: &str) -> RunningGame {
    RunningGame {
        uuid: uuid.into(),
        ..RunningGame::default()
    }
}

#[test]
fn debounce_one_missed_scan_is_silent_two_report_one_empty_list() {
    // r3-CD-1
    let (a, b) = (vec![rg("a")], vec![rg("a"), rg("b")]);
    // first scan after nothing reported: send
    assert_eq!(debounce(None, &a, false), Step::Send);
    // unchanged: nothing
    assert_eq!(debounce(Some(&a), &a, false), Step::Keep);
    // one miss: suspect, no event; the group is back on the next scan: nothing, suspect cleared
    assert_eq!(debounce(Some(&a), &[], false), Step::Suspect);
    assert_eq!(debounce(Some(&a), &a, true), Step::Keep);
    // a later single miss is again only a suspicion (suspect was cleared, not stuck)
    assert_eq!(debounce(Some(&a), &[], false), Step::Suspect);
    // two misses in a row: report the empty list, exactly once
    assert_eq!(debounce(Some(&a), &[], true), Step::Send);
    assert_eq!(debounce(Some(&[]), &[], false), Step::Keep);
    // a new group is reported at once (no debounce on appearing), and one of two vanishing
    // is debounced like any other
    assert_eq!(debounce(Some(&a), &b, false), Step::Send);
    assert_eq!(debounce(Some(&b), &a, false), Step::Suspect);
    assert_eq!(debounce(Some(&b), &a, true), Step::Send);
}

#[test]
fn steam_ancestor_does_not_flag_plain_groups() {
    let t = root();
    let r = t.path();
    child(r, BASE + 50, "plasmashell", 1, 1);
    wrapper_under(r, BASE + 100, BASE + 50, &[]);
    assert!(scan(r, uid(), &[])[0].steam.is_none());
    // a process that merely starts with "steam" (steamwebhelper) is not the client
    let t = root();
    let r = t.path();
    child(r, BASE + 50, "steamwebhelper", 1, 1);
    wrapper_under(r, BASE + 100, BASE + 50, &[]);
    assert!(scan(r, uid(), &[])[0].steam.is_none());
}

#[test]
fn runner_steam_in_the_library_marks_steam() {
    let t = root();
    let r = t.path();
    wrapper(r, BASE + 100, "a", "S", 1, &[]);
    let mut g = Game::fake(5, "S");
    g.runner = "steam".into();
    let found = scan(r, uid(), &[g]);
    assert!(found[0].steam.is_some());
    assert_eq!(found[0].game_id, Some(5));
}

fn reaper(r: &Path, pid: u32, ppid: u32, start: u64, args: &[&str]) {
    let mut cmd = vec!["reaper", "SteamLaunch"];
    cmd.extend_from_slice(args);
    add_proc(r, pid, "reaper", ppid, start, &[], &cmd, "S");
}

fn steam_wrapper(r: &Path, pid: u32, uuid: &str, name: &str, url: &str) {
    add_proc(
        r,
        pid,
        "lutris-wrapper",
        1,
        100,
        &[("LUTRIS_GAME_UUID", uuid), ("GAME_NAME", name)],
        &["lutris-wrapper", name, "0", "0", "/usr/bin/steam", url],
        "S",
    );
}

#[test]
fn reaper_with_a_wrapper_group_is_that_games_subtree() {
    let t = root();
    let r = t.path();
    steam_wrapper(r, BASE + 10, "u", "Cyber", "steam://rungameid/1091500");
    // Lutris started Steam: the client and its helpers are in the group
    child(r, BASE + 11, "steam", BASE + 10, 110);
    child(r, BASE + 12, "steamwebhelper", BASE + 11, 111);
    child(r, BASE + 13, "srt-logger", BASE + 11, 112);
    reaper(r, BASE + 20, BASE + 11, 200, &["AppId=1091500", "--", "x"]);
    child(r, BASE + 21, "game.exe", BASE + 20, 210);
    child(r, BASE + 22, "wineserver", BASE + 21, 211);
    let g = &scan_as(r, uid(), &[], BASE + 999)[0];
    assert_eq!(g.uuid, "u");
    assert_eq!(g.steam_appid, Some(1091500));
    assert_eq!(g.steam, Some(SteamPhase::Playing));
    assert!(g.can_stop);
    let w: Vec<u32> = g.window_pids.iter().map(|p| *p as u32).collect();
    assert_eq!(w, [BASE + 20, BASE + 21, BASE + 22]);
    for bad in [BASE + 10, BASE + 11, BASE + 12, BASE + 13] {
        assert!(!g.window_pids.contains(&(bad as i32)), "{bad}");
    }
    // the subtree is part of the group's pids so changes in it are noticed
    assert!(g.pids.contains(&(BASE + 22)));
}

#[test]
fn a_group_without_a_reaper_is_launching() {
    let t = root();
    let r = t.path();
    steam_wrapper(r, BASE + 10, "u", "Cyber", "steam://rungameid/1091500");
    child(r, BASE + 11, "steam", BASE + 10, 110);
    reaper(r, BASE + 20, BASE + 11, 200, &["AppId=7", "--"]); // another game's
    let g = &scan_as(r, uid(), &[], BASE + 999)[0];
    assert_eq!(g.steam_appid, Some(1091500));
    assert_eq!(g.steam, Some(SteamPhase::Launching));
    assert!(g.window_pids.is_empty());
}

#[test]
fn a_reaper_without_a_group_is_a_game_of_its_own() {
    let t = root();
    let r = t.path();
    child(r, BASE + 5, "steam", 1, 50);
    reaper(r, BASE + 20, BASE + 5, 200, &["AppId=620", "--", "x"]);
    child(r, BASE + 21, "portal2", BASE + 20, 210);
    let mut lib = Game::fake(9, "Portal 2");
    lib.service = "steam".into();
    lib.service_id = "620".into();
    let found = scan_as(r, uid(), &[lib], BASE + 999);
    assert_eq!(found.len(), 1);
    let g = &found[0];
    assert_eq!(
        (g.uuid.as_str(), g.name.as_str()),
        ("steam-app-620", "Portal 2")
    );
    assert_eq!(g.game_id, Some(9));
    assert_eq!(g.steam, Some(SteamPhase::Playing));
    assert_eq!(g.steam_appid, Some(620));
    assert_eq!(g.pids, [BASE + 20, BASE + 21]);
    assert_eq!(g.window_pids, [(BASE + 20) as i32, (BASE + 21) as i32]);
    assert!(g.starts.contains_key(&(BASE + 21)));
    // not in the library: Steam's own manifest names it, else a neutral name, never the appid
    let found = scan_with(r, uid(), &[], BASE + 999, &|id| {
        (id == 620).then(|| "Portal 2".to_string())
    });
    assert_eq!(found[0].name, "Portal 2");
    assert_eq!(found[0].game_id, None);
    let found = scan_with(r, uid(), &[], BASE + 999, &|_| None);
    assert_eq!(found[0].name, "Steam game");
    assert_eq!(found[0].game_id, None);
}

#[test]
fn a_shortcut_id_of_64_bits_is_shifted_down() {
    let t = root();
    let r = t.path();
    let id64: u64 = (3_000_000_000u64 << 32) | 0x0200_0000;
    steam_wrapper(
        r,
        BASE + 10,
        "u",
        "Shortcut",
        &format!("steam://rungameid/{id64}"),
    );
    reaper(r, BASE + 20, 1, 200, &["AppId=3000000000", "--"]);
    let found = scan_as(r, uid(), &[], BASE + 999);
    assert_eq!(found.len(), 1, "the reaper belongs to the group");
    assert_eq!(found[0].steam_appid, Some(3_000_000_000));
    assert_eq!(found[0].steam, Some(SteamPhase::Playing));
    assert_eq!(found[0].window_pids, [(BASE + 20) as i32]);
    assert_eq!(
        steam_url_appid(&["steam://run/620//-foo/".to_string()]),
        Some(620)
    );
    assert_eq!(
        steam_url_appid(&["steam".into(), "-applaunch".into(), "70".into()]),
        Some(70)
    );
    assert_eq!(steam_url_appid(&["steam://nav/games".to_string()]), None);
}

#[test]
fn installs_and_loose_tokens_are_not_games() {
    let t = root();
    let r = t.path();
    reaper(r, BASE + 20, 1, 200, &["AppId=620", "Install=1", "--"]);
    // the token must be exactly AppId=<digits>, before the first --
    reaper(r, BASE + 21, 1, 201, &["--", "AppId=621"]);
    reaper(r, BASE + 22, 1, 202, &["AppId=62x", "--"]);
    add_proc(
        r,
        BASE + 23,
        "bash",
        1,
        203,
        &[],
        &["bash", "SteamLaunch", "AppId=624"],
        "S",
    );
    // argv[0] decides when comm is something else
    add_proc(
        r,
        BASE + 24,
        "sleep",
        1,
        204,
        &[],
        &["/x/reaper", "SteamLaunch", "AppId=625", "--"],
        "S",
    );
    let found = scan_as(r, uid(), &[], BASE + 999);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].steam_appid, Some(625));
}

#[test]
fn a_reaper_inside_a_umu_group_or_above_lutris_is_not_a_steam_game() {
    let t = root();
    let r = t.path();
    // umu's own reaper inside a console-launched Proton game
    wrapper(
        r,
        BASE + 10,
        "g",
        "Proton Game",
        100,
        &[("UMU_ID", "umu-1")],
    );
    reaper(r, BASE + 11, BASE + 10, 110, &["AppId=77", "--"]);
    // Steam running a shortcut that starts Lutris: the reaper is Lutris's ancestor
    reaper(r, BASE + 30, 1, 300, &["AppId=3000000001", "--"]);
    add_proc(
        r,
        BASE + 31,
        "python3",
        BASE + 30,
        301,
        &[],
        &["python3", "/usr/bin/lutris", "lutris:rungameid/30"],
        "S",
    );
    let found = scan_as(r, uid(), &[], BASE + 999);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].uuid, "g");
    assert!(found[0].steam.is_none());
    assert!(found[0].window_pids.contains(&((BASE + 11) as i32)));
    // a reaper under an umu-run is the game's too
    add_proc(
        r,
        BASE + 40,
        "python3",
        1,
        400,
        &[],
        &["python3", "/usr/bin/umu-run", "x.exe"],
        "S",
    );
    reaper(r, BASE + 41, BASE + 40, 410, &["AppId=88", "--"]);
    assert_eq!(scan_as(r, uid(), &[], BASE + 999).len(), 1);
}

#[test]
fn non_steam_window_pids_leave_out_lutris_and_steam_helpers() {
    let t = root();
    let r = t.path();
    // Lutris is the wrapper's parent; its ancestors are protected too
    child(r, BASE + 1, "systemd", 1, 5);
    add_proc(
        r,
        BASE + 2,
        "python3",
        BASE + 1,
        6,
        &[],
        &["python3", "/usr/bin/lutris"],
        "S",
    );
    add_proc(
        r,
        BASE + 10,
        "lutris-wrapper",
        BASE + 2,
        100,
        &[("LUTRIS_GAME_UUID", "g"), ("GAME_NAME", "Native")],
        &["lutris-wrapper", "Native"],
        "S",
    );
    child(r, BASE + 11, "game", BASE + 10, 110);
    child(r, BASE + 12, "steamwebhelper", BASE + 11, 111);
    let g = &scan_as(r, uid(), &[], BASE + 999)[0];
    assert!(g.steam.is_none());
    assert!(g.window_pids.contains(&((BASE + 11) as i32)));
    assert!(!g.window_pids.contains(&((BASE + 12) as i32)));
    for p in [BASE + 1, BASE + 2] {
        assert!(!g.window_pids.contains(&(p as i32)));
    }
    let prot = protected_pids(r, BASE + 999);
    assert!(prot.contains(&(BASE + 1)) && prot.contains(&(BASE + 2)));
    assert!(!prot.contains(&(BASE + 10)) && !prot.contains(&(BASE + 11)));
}

#[test]
fn a_group_is_idle_once_its_reaper_was_seen_and_is_gone() {
    let t = root();
    let r = t.path();
    steam_wrapper(r, BASE + 10, "u", "Cyber", "steam://rungameid/5");
    reaper(r, BASE + 20, 1, 200, &["AppId=5", "--"]);
    let mut seen = HashSet::new();
    let mut found = scan_as(r, uid(), &[], BASE + 999);
    apply_seen(&mut found, &mut seen);
    assert_eq!(found[0].steam, Some(SteamPhase::Playing));
    assert!(found[0].is_running());
    std::fs::remove_dir_all(r.join((BASE + 20).to_string())).unwrap();
    let mut found = scan_as(r, uid(), &[], BASE + 999);
    assert_eq!(
        found[0].steam,
        Some(SteamPhase::Launching),
        "the scan alone cannot know"
    );
    apply_seen(&mut found, &mut seen);
    assert_eq!(found[0].steam, Some(SteamPhase::Idle));
    assert!(!found[0].is_running() && found[0].window_pids.is_empty());
    // it plays again when a reaper comes back
    reaper(r, BASE + 21, 1, 300, &["AppId=5", "--"]);
    let mut found = scan_as(r, uid(), &[], BASE + 999);
    apply_seen(&mut found, &mut seen);
    assert_eq!(found[0].steam, Some(SteamPhase::Playing));
    // a group that is gone is forgotten
    apply_seen(&mut [], &mut seen);
    assert!(seen.is_empty());
}

fn steam_group(uuid: &str, appid: Option<u32>, phase: SteamPhase) -> RunningGame {
    RunningGame {
        uuid: uuid.into(),
        steam_appid: appid,
        steam: Some(phase),
        window_pids: vec![1],
        ..Default::default()
    }
}

fn bridge(running: &[u32], actions: &[u32]) -> crate::steam_bridge::BridgeState {
    crate::steam_bridge::BridgeState {
        running: running.to_vec(),
        actions: actions
            .iter()
            .map(|a| crate::steam_bridge::SteamAction {
                appid: *a,
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    }
}

#[test]
fn a_launch_the_bridge_shows_nothing_for_is_idle_after_the_quiet_time() {
    let t0 = Instant::now();
    let mut busy = HashMap::new();
    let quiet = bridge(&[], &[]);
    let run = |busy: &mut HashMap<String, Busy>,
               g: RunningGame,
               s: Option<&crate::steam_bridge::BridgeState>,
               at: Duration| {
        let mut f = vec![g];
        apply_bridge(&mut f, busy, s, t0 + at);
        f.remove(0)
    };
    let launching = || steam_group("u", Some(5), SteamPhase::Launching);
    // a new group starts busy: a bridge with nothing on it does not end it at once
    let g = run(&mut busy, launching(), Some(&quiet), Duration::ZERO);
    assert_eq!(g.steam, Some(SteamPhase::Launching));
    // an action of its game (a prompt, the shaders) keeps it launching
    let g = run(
        &mut busy,
        launching(),
        Some(&bridge(&[], &[5])),
        Duration::from_secs(50),
    );
    assert_eq!(g.steam, Some(SteamPhase::Launching));
    let g = run(
        &mut busy,
        launching(),
        Some(&quiet),
        Duration::from_secs(100),
    );
    assert_eq!(g.steam, Some(SteamPhase::Launching), "50 s of quiet");
    // the action ended and nothing runs: idle once the quiet time is over
    let g = run(
        &mut busy,
        launching(),
        Some(&quiet),
        Duration::from_secs(111),
    );
    assert_eq!(g.steam, Some(SteamPhase::Idle));
    assert!(!g.is_running() && g.window_pids.is_empty());
    // another game's activity does not keep it
    let g = run(
        &mut busy,
        launching(),
        Some(&bridge(&[7], &[8])),
        Duration::from_secs(120),
    );
    assert_eq!(g.steam, Some(SteamPhase::Idle));
    // its game running again: launching again
    let g = run(
        &mut busy,
        launching(),
        Some(&bridge(&[5], &[])),
        Duration::from_secs(130),
    );
    assert_eq!(g.steam, Some(SteamPhase::Launching));
    // a group that is gone is forgotten
    apply_bridge(&mut [], &mut busy, None, t0);
    assert!(busy.is_empty());
}

#[test]
fn a_launch_steam_never_showed_waits_the_longer_quiet_time() {
    // Steam still starting (login, Steam Guard, an update) beats before it shows the launch
    let t0 = Instant::now();
    let mut busy = HashMap::new();
    let quiet = bridge(&[], &[]);
    let mut f = vec![steam_group("u", Some(5), SteamPhase::Launching)];
    apply_bridge(&mut f, &mut busy, Some(&quiet), t0);
    apply_bridge(
        &mut f,
        &mut busy,
        Some(&quiet),
        t0 + Duration::from_secs(179),
    );
    assert_eq!(f[0].steam, Some(SteamPhase::Launching), "never seen: 180 s");
    apply_bridge(
        &mut f,
        &mut busy,
        Some(&quiet),
        t0 + Duration::from_secs(181),
    );
    assert_eq!(f[0].steam, Some(SteamPhase::Idle));
    // a group that had its reaper ends 60 s after it went
    let mut busy = HashMap::new();
    let mut f = vec![steam_group("p", Some(5), SteamPhase::Playing)];
    apply_bridge(&mut f, &mut busy, Some(&quiet), t0);
    let mut f = vec![steam_group("p", Some(5), SteamPhase::Launching)];
    apply_bridge(
        &mut f,
        &mut busy,
        Some(&quiet),
        t0 + Duration::from_secs(59),
    );
    assert_eq!(f[0].steam, Some(SteamPhase::Launching));
    apply_bridge(
        &mut f,
        &mut busy,
        Some(&quiet),
        t0 + Duration::from_secs(61),
    );
    assert_eq!(f[0].steam, Some(SteamPhase::Idle));
}

#[test]
fn a_dead_bridge_or_a_reaper_never_ends_a_steam_game() {
    let t0 = Instant::now();
    let mut busy = HashMap::new();
    let quiet = bridge(&[], &[]);
    let hour = Duration::from_secs(3600);
    // the plugin is not beating: no word on it, it keeps launching
    let mut f = vec![steam_group("u", Some(5), SteamPhase::Launching)];
    apply_bridge(&mut f, &mut busy, None, t0);
    apply_bridge(&mut f, &mut busy, None, t0 + hour);
    assert_eq!(f[0].steam, Some(SteamPhase::Launching));
    // and the quiet time starts when it beats again
    apply_bridge(
        &mut f,
        &mut busy,
        Some(&quiet),
        t0 + hour + Duration::from_secs(30),
    );
    assert_eq!(f[0].steam, Some(SteamPhase::Launching));
    // a group with its reaper plays, whatever the bridge says
    let mut f = vec![steam_group("p", Some(5), SteamPhase::Playing)];
    apply_bridge(&mut f, &mut busy, Some(&quiet), t0);
    apply_bridge(&mut f, &mut busy, Some(&quiet), t0 + hour);
    assert_eq!(f[0].steam, Some(SteamPhase::Playing));
    // a game that is not Steam's is never looked at
    let mut f = vec![RunningGame {
        uuid: "n".into(),
        ..Default::default()
    }];
    apply_bridge(&mut f, &mut busy, Some(&quiet), t0);
    apply_bridge(&mut f, &mut busy, Some(&quiet), t0 + hour);
    assert_eq!(f[0].steam, None);
}

#[test]
fn an_unknown_appid_is_idle_once_steam_runs_and_does_nothing() {
    let t0 = Instant::now();
    let mut busy = HashMap::new();
    let mut f = vec![steam_group("u", None, SteamPhase::Playing)];
    apply_bridge(&mut f, &mut busy, Some(&bridge(&[9], &[])), t0);
    apply_bridge(
        &mut f,
        &mut busy,
        Some(&bridge(&[9], &[])),
        t0 + Duration::from_secs(600),
    );
    assert_eq!(f[0].steam, Some(SteamPhase::Playing), "some game runs");
    apply_bridge(
        &mut f,
        &mut busy,
        Some(&bridge(&[], &[])),
        t0 + Duration::from_secs(659),
    );
    assert_eq!(f[0].steam, Some(SteamPhase::Playing));
    apply_bridge(
        &mut f,
        &mut busy,
        Some(&bridge(&[], &[])),
        t0 + Duration::from_secs(661),
    );
    assert_eq!(f[0].steam, Some(SteamPhase::Idle));
}

#[test]
fn the_tracker_ends_a_launch_the_bridge_says_is_over() {
    // the thread reads the bridge: a Steam wrapper with no reaper and a beating plugin with
    // nothing to say. The quiet time is a real minute, so this only shows that a new launch
    // is reported while it lasts; the rule itself is the tests above.
    let t = root();
    let r = t.path();
    steam_wrapper(r, BASE + 10, "u", "Cyber", "steam://rungameid/5");
    let dir = tempfile::tempdir().unwrap();
    let state = serde_json::json!({
        "v": 1, "plugin": "t", "at": crate::steam_bridge::now_ms(), "actions": [], "running": []
    });
    std::fs::write(dir.path().join("state.json"), state.to_string()).unwrap();
    let (tx, rx) = channel();
    let tr = Tracker::spawn(
        TrackerConfig {
            proc_root: r.to_path_buf(),
            busy_interval: Duration::from_millis(20),
            idle_interval: Duration::from_millis(20),
            idle_max: Duration::ZERO,
            steam_bridge: Some(dir.path().to_path_buf()),
        },
        vec![],
        tx,
    );
    let TrackerEvent::Running(l) = rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(
        l.len(),
        1,
        "a new launch is a running game while the quiet time lasts"
    );
    drop(tr);
}

#[test]
fn an_old_launch_without_a_reaper_is_idle_and_an_unknown_appid_plays_on() {
    let t = root();
    let r = t.path();
    // 100 ticks per second; the wrapper started at tick 100
    std::fs::write(r.join("uptime"), "4000.00 1.0\n").unwrap();
    steam_wrapper(r, BASE + 10, "u", "Old", "steam://rungameid/5");
    add_proc(
        r,
        BASE + 12,
        "lutris-wrapper",
        1,
        100,
        &[("LUTRIS_GAME_UUID", "v"), ("GAME_NAME", "Flat")],
        &["lutris-wrapper", "Flat"],
        "S",
    );
    let mut lib = Game::fake(1, "Flat");
    lib.runner = "steam".into();
    let found = scan_as(r, uid(), &[lib], BASE + 999);
    let by = |u: &str| found.iter().find(|g| g.uuid == u).unwrap().steam;
    assert_eq!(by("u"), Some(SteamPhase::Idle));
    assert_eq!(by("v"), Some(SteamPhase::Playing));
    // a young one is still launching
    std::fs::write(r.join("uptime"), "3.00 1.0\n").unwrap();
    let found = scan_as(r, uid(), &[], BASE + 999);
    assert_eq!(
        found.iter().find(|g| g.uuid == "u").unwrap().steam,
        Some(SteamPhase::Launching)
    );
}

#[test]
fn two_reapers_of_one_appid_count_once_and_only_the_outer_is_a_root() {
    let t = root();
    let r = t.path();
    reaper(r, BASE + 20, 1, 200, &["AppId=9", "--"]);
    reaper(r, BASE + 21, BASE + 20, 210, &["AppId=9", "--"]);
    child(r, BASE + 22, "g", BASE + 21, 220);
    let found = scan_as(r, uid(), &[], BASE + 999);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].wrapper_pid, BASE + 20);
    assert_eq!(found[0].pids, [BASE + 20, BASE + 21, BASE + 22]);
    let procs = steam_game_procs(r, uid(), 9, BASE + 999);
    assert_eq!(
        procs.iter().map(|p| p.0).collect::<Vec<_>>(),
        [BASE + 20, BASE + 21, BASE + 22]
    );
    assert!(steam_game_procs(r, uid(), 10, BASE + 999).is_empty());
}

#[test]
fn oldest_first() {
    let t = root();
    let r = t.path();
    wrapper(r, BASE + 1, "late", "Late", 900, &[]);
    wrapper(r, BASE + 2, "early", "Early", 100, &[]);
    let names: Vec<_> = scan(r, uid(), &[]).into_iter().map(|g| g.name).collect();
    assert_eq!(names, ["Early", "Late"]);
}

#[test]
fn thread_emits_changes_only() {
    let t = root();
    let r = t.path().to_owned();
    let (tx, rx) = channel();
    let cfg = TrackerConfig {
        proc_root: r.clone(),
        busy_interval: Duration::from_millis(30),
        idle_interval: Duration::from_millis(30),
        idle_max: Duration::ZERO,
        steam_bridge: None,
    };
    let tr = Tracker::spawn(cfg, vec![], tx);
    let first = rx.recv_timeout(Duration::from_secs(2)).unwrap();
    assert_eq!(first, TrackerEvent::Running(vec![]));
    // nothing changes: no event
    assert!(rx.recv_timeout(Duration::from_millis(200)).is_err());
    wrapper(&r, BASE + 7, "u", "Seven", 7, &[]);
    let TrackerEvent::Running(v) = rx.recv_timeout(Duration::from_secs(2)).unwrap();
    assert_eq!(v.len(), 1);
    assert!(rx.recv_timeout(Duration::from_millis(200)).is_err());
    // a new member is a change too (stop needs the current pids)
    child(&r, BASE + 8, "game", BASE + 7, 8);
    let TrackerEvent::Running(v) = rx.recv_timeout(Duration::from_secs(2)).unwrap();
    assert_eq!(v[0].pids, [BASE + 7, BASE + 8]);
    std::fs::remove_dir_all(r.join((BASE + 7).to_string())).unwrap();
    std::fs::remove_dir_all(r.join((BASE + 8).to_string())).unwrap();
    let TrackerEvent::Running(v) = rx.recv_timeout(Duration::from_secs(2)).unwrap();
    assert!(v.is_empty());
    // new games map the id on the next scan
    wrapper(&r, BASE + 9, "u2", "Nine", 9, &[]);
    let _ = rx.recv_timeout(Duration::from_secs(2)).unwrap();
    tr.set_games(vec![Game::fake(9, "Nine")]);
    let TrackerEvent::Running(v) = rx.recv_timeout(Duration::from_secs(2)).unwrap();
    assert_eq!(v[0].game_id, Some(9));
    tr.stop();
    assert!(rx.recv_timeout(Duration::from_millis(200)).is_err());
}

#[test]
fn drop_stops_the_thread_and_poke_is_harmless() {
    let t = root();
    let (tx, rx) = channel();
    let cfg = TrackerConfig {
        proc_root: t.path().to_owned(),
        busy_interval: Duration::from_millis(20),
        idle_interval: Duration::from_secs(60),
        idle_max: Duration::ZERO,
        steam_bridge: None,
    };
    let tr = Tracker::spawn(cfg, vec![], tx);
    let _ = rx.recv_timeout(Duration::from_secs(2)).unwrap();
    tr.poke();
    let t0 = Instant::now();
    drop(tr); // must not wait for the 60 s idle interval
    assert!(t0.elapsed() < Duration::from_secs(2));
}

#[test]
fn an_app_is_its_browser_main_and_what_runs_under_it() {
    let t = root();
    let r = t.path();
    let console = BASE + 10;
    child(r, console, "lutris-console", 1, 10);
    add_proc(
        r,
        BASE + 20,
        "brave",
        console,
        50,
        &[],
        &[
            "/opt/brave-origin-bin/brave",
            "--kiosk",
            "--class=lco-app-youtube",
            "https://www.youtube.com/tv",
        ],
        "S",
    );
    for (pid, kind) in [(BASE + 21, "zygote"), (BASE + 23, "gpu-process")] {
        let ty = format!("--type={kind}");
        add_proc(
            r,
            pid,
            "brave",
            BASE + 20,
            51,
            &[],
            &[
                "/opt/brave-origin-bin/brave",
                &ty,
                "--class=lco-app-youtube",
            ],
            "S",
        );
    }
    add_proc(
        r,
        BASE + 22,
        "brave",
        BASE + 21,
        52,
        &[],
        &["/opt/brave-origin-bin/brave", "--type=renderer"],
        "S",
    );
    child(r, BASE + 24, "chrome_crashpad", BASE + 20, 53);
    // the user's own browser: never an app
    add_proc(
        r,
        BASE + 30,
        "brave",
        1,
        5,
        &[],
        &["/opt/brave-bin/brave"],
        "S",
    );
    child(r, BASE + 31, "brave", BASE + 30, 6);
    let g = scan_as(r, uid(), &[], console);
    assert_eq!(g.len(), 1, "{g:?}");
    let a = &g[0];
    assert_eq!(a.uuid, "app:youtube");
    assert!(a.is_app() && a.app_id() == Some("youtube") && a.is_running());
    assert_eq!(a.name, "YouTube");
    assert_eq!((a.game_id, a.steam_appid, a.steam), (None, None, None));
    assert_eq!(a.wrapper_pid, BASE + 20);
    assert_eq!(
        a.pids,
        [BASE + 20, BASE + 21, BASE + 22, BASE + 23, BASE + 24]
    );
    assert_eq!(a.window_pids.len(), 5);
    assert!(a.can_stop);
}

/// What a live Brave 159 looks like (2026-12-15): the main moved itself under systemd's scope and
/// rewrote its title, so each /proc/<pid>/cmdline is one space-joined string.
#[test]
fn an_app_with_a_rewritten_title_under_systemd_is_found() {
    let t = root();
    let r = t.path();
    let main = "/opt/brave-origin-bin/brave --kiosk --no-first-run --class=lco-app-youtube --user-agent=Mozilla/5.0 (PS4; Leanback Shell) https://www.youtube.com/tv";
    add_proc(r, BASE + 20, "brave", 1, 50, &[], &[main], "S");
    let zygote = "/opt/brave-origin-bin/brave --type=zygote --class=lco-app-youtube";
    add_proc(r, BASE + 21, "brave", BASE + 20, 51, &[], &[zygote], "S");
    let renderer = "/opt/brave-origin-bin/brave --type=renderer --lang=en-US";
    add_proc(r, BASE + 22, "brave", BASE + 21, 52, &[], &[renderer], "S");
    let g = scan(r, uid(), &[]);
    assert_eq!(g.len(), 1, "{g:?}");
    assert_eq!(g[0].uuid, "app:youtube");
    assert_eq!(g[0].name, "YouTube");
    assert_eq!(g[0].pids, [BASE + 20, BASE + 21, BASE + 22]);
}

#[test]
fn apps_and_games_sort_by_start_and_unknown_apps_keep_their_id() {
    let t = root();
    let r = t.path();
    wrapper(r, BASE + 100, "a", "Alpha", 500, &[]);
    add_proc(
        r,
        BASE + 200,
        "brave",
        1,
        400,
        &[],
        &["brave", "--class=lco-app-later"],
        "S",
    );
    // a dead main is no app
    add_proc(
        r,
        BASE + 300,
        "brave",
        1,
        300,
        &[],
        &["brave", "--class=lco-app-youtube"],
        "Z",
    );
    let g = scan(r, uid(), &[]);
    assert_eq!(
        g.iter().map(|g| g.uuid.as_str()).collect::<Vec<_>>(),
        ["app:later", "a"]
    );
    assert_eq!(g[0].name, "later");
    assert!(!g[1].is_app());
}

#[test]
fn two_mains_of_one_app_keep_the_oldest() {
    let t = root();
    let r = t.path();
    add_proc(
        r,
        BASE + 1,
        "brave",
        1,
        90,
        &[],
        &["brave", "--class=lco-app-youtube"],
        "S",
    );
    add_proc(
        r,
        BASE + 2,
        "brave",
        1,
        80,
        &[],
        &["brave", "--class=lco-app-youtube"],
        "S",
    );
    let g = scan(r, uid(), &[]);
    assert_eq!(g.len(), 1);
    assert_eq!(g[0].wrapper_pid, BASE + 2);
}

#[test]
fn a_game_runs_since_the_first_of_its_processes() {
    let root = tempfile::tempdir().unwrap();
    let hz = clk_tck() as u64;
    let mut g = RunningGame {
        uuid: "u".into(),
        game_id: None,
        name: "G".into(),
        wrapper_pid: 5,
        pids: vec![5, 6],
        starts: [(5, 100 * hz), (6, 160 * hz)].into(),
        can_stop: true,
        steam_appid: None,
        steam: None,
        window_pids: Vec::new(),
    };
    // nothing to read it from
    assert_eq!(g.running_for_in(root.path()), None);
    std::fs::write(root.path().join("uptime"), "1000.00 4000.00\n").unwrap();
    assert_eq!(
        g.running_for_in(root.path()).map(|d| d.as_secs()),
        Some(900)
    );
    // a start after now (a wrong clock) says nothing
    g.starts = [(5, 2000 * hz)].into();
    assert_eq!(g.running_for_in(root.path()), None);
    g.starts.clear();
    assert_eq!(g.running_for_in(root.path()), None);
}
