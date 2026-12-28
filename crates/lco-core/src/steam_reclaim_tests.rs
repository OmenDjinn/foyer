use super::*;
use std::os::unix::fs::MetadataExt;

/// A fake `/proc` and cgroup tree in a temp dir, owned by the user who runs the tests.
struct Fake {
    proc_root: PathBuf,
    cg: PathBuf,
    uid: u32,
    _tmp: tempfile::TempDir,
}

impl Fake {
    fn new() -> Fake {
        let tmp = tempfile::tempdir().unwrap();
        let proc_root = tmp.path().join("proc");
        let cg = tmp.path().join("cg");
        std::fs::create_dir_all(&proc_root).unwrap();
        std::fs::create_dir_all(&cg).unwrap();
        let uid = std::fs::metadata(tmp.path()).unwrap().uid();
        Fake {
            proc_root,
            cg,
            uid,
            _tmp: tmp,
        }
    }
    fn roots(&self) -> Roots {
        Roots {
            proc_root: self.proc_root.clone(),
            cgroup_root: self.cg.clone(),
        }
    }
    /// A unit under the user's own delegated tree.
    fn ours(&self, unit: &str) -> String {
        format!(
            "/user.slice/user-{u}.slice/user@{u}.service/app.slice/{unit}",
            u = self.uid
        )
    }
    /// A live process: `stat` with the comm, its cgroup, its command line.
    fn proc_(&self, pid: u32, comm: &str, cgroup: &str, args: &[&str]) {
        let d = self.proc_root.join(pid.to_string());
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(
            d.join("stat"),
            format!("{pid} ({comm}) S 1 1 1 0 -1 0 0 0 0 0 0 0 0 0 20 0 1 0 100 0 0"),
        )
        .unwrap();
        std::fs::write(d.join("cgroup"), format!("0::{cgroup}\n")).unwrap();
        let mut raw = Vec::new();
        for a in args {
            raw.extend_from_slice(a.as_bytes());
            raw.push(0);
        }
        std::fs::write(d.join("cmdline"), raw).unwrap();
    }
    /// A cgroup with its members and its anonymous memory; the directory.
    fn cgroup(&self, path: &str, procs: &[u32], anon: u64) -> PathBuf {
        let dir = self.cg.join(path.trim_start_matches('/'));
        std::fs::create_dir_all(&dir).unwrap();
        let list: Vec<String> = procs.iter().map(|p| p.to_string()).collect();
        std::fs::write(dir.join("cgroup.procs"), list.join("\n")).unwrap();
        std::fs::write(dir.join("memory.stat"), format!("anon {anon}\nfile 1000\n")).unwrap();
        std::fs::write(dir.join("memory.swap.current"), "0").unwrap();
        dir
    }
    /// The usual picture: the console (pid 1), the client with a webhelper in its scope, a game under its reaper in
    /// the game's own scope.
    fn usual(&self) -> (String, String) {
        let me = self.ours("app-org.lutrisconsole.Console@1.service");
        let client = self.ours("app-steam-77.scope");
        let game = self.ours("app-steam-app123-200.scope");
        self.cgroup(&me, &[1], 0);
        self.cgroup(&client, &[100, 101], 300 << 20);
        self.cgroup(&game, &[200, 201], 2 << 30);
        self.proc_(1, "lutris-console", &me, &["lutris-console"]);
        self.proc_(
            100,
            "steam",
            &client,
            &["/home/u/.local/share/Steam/steamrt64/steam"],
        );
        self.proc_(101, "steamwebhelper", &client, &["./steamwebhelper"]);
        self.proc_(
            200,
            "reaper",
            &game,
            &["reaper", "SteamLaunch", "AppId=123", "--", "game.exe"],
        );
        self.proc_(201, "game.exe", &game, &["game.exe"]);
        (client, game)
    }
}

const ANY: &[u32] = &[200, 201];

#[test]
fn the_clients_cgroup_is_found_and_the_games_is_left_alone() {
    let f = Fake::new();
    let (client, _) = f.usual();
    let t = find_target(&f.roots(), f.uid, 1, ANY).expect("found");
    assert_eq!(t.path, client);
    assert_eq!(t.unit, "app-steam-77.scope");
    assert_eq!(t.steam_pids, vec![100]);
}

#[test]
fn a_game_process_in_the_clients_cgroup_stops_it() {
    let f = Fake::new();
    let (client, _) = f.usual();
    // Steam started through Lutris: the game's wrapper landed in the same scope
    f.proc_(300, "game2.exe", &client, &["game2.exe"]);
    f.cgroup(&client, &[100, 101, 300], 300 << 20);
    assert_eq!(
        find_target(&f.roots(), f.uid, 1, &[300]),
        Err(Skip::SharedWithGame {
            unit: "app-steam-77.scope".into(),
            pid: 300,
            why: "a process of the game"
        })
    );
}

#[test]
fn a_reaper_in_the_cgroup_stops_it_even_when_nothing_tracks_it() {
    let f = Fake::new();
    let (client, _) = f.usual();
    f.proc_(
        400,
        "reaper",
        &client,
        &["/path/reaper", "SteamLaunch", "AppId=9", "--", "x"],
    );
    f.cgroup(&client, &[100, 101, 400], 300 << 20);
    assert_eq!(
        find_target(&f.roots(), f.uid, 1, &[]),
        Err(Skip::SharedWithGame {
            unit: "app-steam-77.scope".into(),
            pid: 400,
            why: "a Steam game's reaper"
        })
    );
}

#[test]
fn a_game_in_a_cgroup_under_the_clients_stops_it() {
    let f = Fake::new();
    let (client, _) = f.usual();
    let sub = format!("{client}/game");
    f.cgroup(&sub, &[500], 1 << 30);
    f.proc_(500, "game3.exe", &sub, &["game3.exe"]);
    // known to the tracker: by its cgroup path
    assert!(matches!(
        find_target(&f.roots(), f.uid, 1, &[500]),
        Err(Skip::SharedWithGame { pid: 500, .. })
    ));
    // unknown to the tracker, but a reaper under the client: by the members walk
    f.proc_(
        501,
        "reaper",
        &sub,
        &["reaper", "SteamLaunch", "AppId=5", "--", "y"],
    );
    f.cgroup(&sub, &[500, 501], 1 << 30);
    assert!(matches!(
        find_target(&f.roots(), f.uid, 1, &[]),
        Err(Skip::SharedWithGame { pid: 501, .. })
    ));
}

#[test]
fn a_games_own_scope_a_slice_and_another_tree_are_refused() {
    let f = Fake::new();
    f.usual();
    let r = f.roots();
    let game = f.ours("app-steam-app123-200.scope");
    assert_eq!(
        check(&r, f.uid, 1, &[], &game),
        Err(Skip::GameScope("app-steam-app123-200.scope".into()))
    );
    let slice = format!(
        "/user.slice/user-{u}.slice/user@{u}.service/app.slice",
        u = f.uid
    );
    assert_eq!(
        check(&r, f.uid, 1, &[], &slice),
        Err(Skip::NotOurs(slice.clone()))
    );
    let other = "/system.slice/steam.service".to_string();
    assert_eq!(
        check(&r, f.uid, 1, &[], &other),
        Err(Skip::NotOurs(other.clone()))
    );
    let session = format!("/user.slice/user-{u}.slice/session-2.scope", u = f.uid);
    assert_eq!(
        check(&r, f.uid, 1, &[], &session),
        Err(Skip::NotOurs(session.clone()))
    );
    // a client that runs in such a place is found and then refused
    f.proc_(600, "steam", &session, &["steam"]);
    std::fs::remove_dir_all(f.proc_root.join("100")).unwrap();
    assert_eq!(find_target(&r, f.uid, 1, &[]), Err(Skip::NotOurs(session)));
}

#[test]
fn a_unit_steam_was_not_started_in_is_refused() {
    let f = Fake::new();
    f.usual();
    std::fs::remove_dir_all(f.proc_root.join("100")).unwrap();
    let konsole = f.ours("app-org.kde.konsole@abc.service");
    f.cgroup(&konsole, &[800, 801], 2 << 30);
    f.proc_(800, "steam", &konsole, &["steam"]);
    f.proc_(801, "fish", &konsole, &["fish"]);
    assert_eq!(
        find_target(&f.roots(), f.uid, 1, &[]),
        Err(Skip::NotSteamUnit("app-org.kde.konsole@abc.service".into()))
    );
    // the names Steam is started under pass
    for u in [
        "app-steam@abc.service",
        "app-steam-1797896207.scope",
        "app-lutrisconsole-steam-5x77.scope",
        "app-flatpak-com.valvesoftware.Steam-5.scope",
    ] {
        assert_eq!(check(&f.roots(), f.uid, 1, &[], &f.ours(u)), Ok(()), "{u}");
    }
    // a game's scope is one first
    assert!(matches!(
        check(&f.roots(), f.uid, 1, &[], &f.ours("app-steam-app5-6.scope")),
        Err(Skip::GameScope(_))
    ));
}

#[test]
fn a_reaper_deep_under_the_client_is_seen_and_an_unreadable_list_is_no_pass() {
    let f = Fake::new();
    let (client, _) = f.usual();
    let deep = format!("{client}/a/b/c/d/e/f");
    f.cgroup(&deep, &[900], 1 << 20);
    f.proc_(
        900,
        "reaper",
        &deep,
        &["reaper", "SteamLaunch", "AppId=9", "--", "z"],
    );
    assert!(matches!(
        find_target(&f.roots(), f.uid, 1, &[]),
        Err(Skip::SharedWithGame { pid: 900, .. })
    ));
    // a member list that cannot be read: the guard fails closed
    let procs = f.cg.join(deep.trim_start_matches('/')).join("cgroup.procs");
    std::fs::remove_file(&procs).unwrap();
    std::fs::create_dir(&procs).unwrap();
    assert!(matches!(
        find_target(&f.roots(), f.uid, 1, &[]),
        Err(Skip::Unreadable(_))
    ));
    // a sub-cgroup gone meanwhile counts as empty
    std::fs::remove_dir_all(f.cg.join(deep.trim_start_matches('/'))).unwrap();
    assert!(find_target(&f.roots(), f.uid, 1, &[]).is_ok());
}

#[test]
fn a_late_start_skips_the_slots_gone_by() {
    let s = Duration::from_secs;
    assert_eq!(
        caught_up(0, s(31)),
        1,
        "the first pass on time: the second at 5 min"
    );
    assert_eq!(caught_up(1, s(301)), 2);
    assert_eq!(
        caught_up(0, s(2 * 3600)),
        13,
        "turned on 2 h in: one pass now, the next at 2 h 5 min"
    );
    assert_eq!(due(13), s(7500));
    assert_eq!(caught_up(5, s(46 * 60)), 6);
}

#[test]
fn the_consoles_own_cgroup_is_refused() {
    let f = Fake::new();
    let (client, _) = f.usual();
    // the console in the client's scope (Steam started inside the console's unit the plain way)
    f.proc_(1, "lutris-console", &client, &["lutris-console"]);
    assert_eq!(
        find_target(&f.roots(), f.uid, 1, ANY),
        Err(Skip::OwnCgroup("app-steam-77.scope".into()))
    );
    // the console under it
    f.proc_(
        1,
        "lutris-console",
        &format!("{client}/own"),
        &["lutris-console"],
    );
    assert_eq!(
        find_target(&f.roots(), f.uid, 1, ANY),
        Err(Skip::OwnCgroup("app-steam-77.scope".into()))
    );
}

#[test]
fn two_clients_in_two_cgroups_are_ambiguous_and_none_is_no_pass() {
    let f = Fake::new();
    let (client, _) = f.usual();
    let second = f.ours("app-steam-78.scope");
    f.cgroup(&second, &[700], 10 << 20);
    f.proc_(700, "steam", &second, &["steam"]);
    assert_eq!(
        find_target(&f.roots(), f.uid, 1, ANY),
        Err(Skip::Ambiguous(vec![client, second]))
    );
    std::fs::remove_dir_all(f.proc_root.join("100")).unwrap();
    std::fs::remove_dir_all(f.proc_root.join("700")).unwrap();
    assert_eq!(find_target(&f.roots(), f.uid, 1, ANY), Err(Skip::NoSteam));
}

#[test]
fn a_zombie_or_a_game_named_steam_is_no_client() {
    let f = Fake::new();
    let (client, game) = f.usual();
    let d = f.proc_root.join("100");
    std::fs::write(
        d.join("stat"),
        "100 (steam) Z 1 1 1 0 -1 0 0 0 0 0 0 0 0 0 20 0 1 0 100 0 0",
    )
    .unwrap();
    // a process of the game that calls itself steam
    f.proc_(202, "steam", &game, &["steam"]);
    assert_eq!(
        find_target(&f.roots(), f.uid, 1, &[200, 201, 202]),
        Err(Skip::NoSteam)
    );
    let _ = client;
}

#[test]
fn a_pass_writes_in_chunks_and_reads_the_figures() {
    let f = Fake::new();
    let (client, _) = f.usual();
    let dir = f.cg.join(client.trim_start_matches('/'));
    let stop = AtomicBool::new(false);
    let o = pass(&f.roots(), f.uid, 1, ANY, &stop).expect("a pass");
    assert_eq!(o.unit, "app-steam-77.scope");
    assert_eq!(o.anon_before, 300 << 20);
    assert_eq!(o.asked, 300 << 20);
    assert_eq!(o.chunks, 3, "128 + 128 + 44 MB");
    assert_eq!(o.stopped, None);
    assert_eq!(
        std::fs::read_to_string(dir.join("memory.reclaim")).unwrap(),
        format!("{} swappiness=max", 44 << 20)
    );
    assert!(
        o.line()
            .starts_with("app-steam-77.scope: 300 MB -> 300 MB anonymous"),
        "{}",
        o.line()
    );
    // too little to bother
    f.cgroup(&client, &[100, 101], 50 << 20);
    assert_eq!(
        pass(&f.roots(), f.uid, 1, ANY, &stop),
        Err(Skip::TooLittle(50 << 20))
    );
}

#[test]
fn a_pass_told_to_stop_writes_nothing() {
    let f = Fake::new();
    let (client, _) = f.usual();
    let dir = f.cg.join(client.trim_start_matches('/'));
    let stop = AtomicBool::new(true);
    let o = pass(&f.roots(), f.uid, 1, ANY, &stop).expect("a pass");
    assert_eq!((o.chunks, o.asked), (0, 0));
    assert_eq!(o.stopped.as_deref(), Some("the game ended"));
    assert!(!dir.join("memory.reclaim").exists());
}

#[test]
fn the_passes_come_at_30_s_5_min_then_every_10_min() {
    assert_eq!(due(0), Duration::from_secs(30));
    assert_eq!(due(1), Duration::from_secs(300));
    assert_eq!(due(2), Duration::from_secs(900));
    assert_eq!(due(3), Duration::from_secs(1500));
}

#[test]
fn a_reaper_is_known_by_comm_or_argv0_and_the_launch_word() {
    let a = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert!(is_reaper(
        "reaper",
        &a(&["reaper", "SteamLaunch", "AppId=1", "--", "g"])
    ));
    assert!(is_reaper(
        "bash",
        &a(&["/x/reaper", "SteamLaunch", "AppId=1"])
    ));
    assert!(
        is_reaper(
            "reaper",
            &a(&["reaper", "SteamLaunch", "AppId=1", "Install=1"])
        ),
        "an install is one too"
    );
    assert!(!is_reaper("reaper", &a(&["reaper", "something"])));
    assert!(!is_reaper("steam", &a(&["steam", "SteamLaunch"])));
    assert!(under("/a/b/c", "/a/b"));
    assert!(under("/a/b", "/a/b"));
    assert!(!under("/a/bc", "/a/b"));
}

/// On this machine, with `LCO_LIVE_RECLAIM_TEST=1`: where a pass would go. Writes nothing.
#[test]
fn live_the_steam_client_of_this_machine() {
    if std::env::var_os("LCO_LIVE_RECLAIM_TEST").is_none() {
        eprintln!("skipped: set LCO_LIVE_RECLAIM_TEST=1 to look at this machine's Steam");
        return;
    }
    let r = find_target(
        &Roots::default(),
        nix::unistd::getuid().as_raw(),
        std::process::id(),
        &[],
    );
    eprintln!("steam reclaim target on this machine: {r:?}");
    if let Ok(t) = &r {
        let dir = Roots::default()
            .cgroup_root
            .join(t.path.trim_start_matches('/'));
        eprintln!(
            "anon {:?} MB, swap {:?} MB",
            stat_value(&dir, "anon").map(|n| n >> 20),
            swap_current(&dir).map(|n| n >> 20)
        );
    }
}
