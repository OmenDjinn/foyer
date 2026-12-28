use super::*;

fn os(v: &[&str]) -> Vec<OsString> {
    v.iter().map(OsString::from).collect()
}

fn pair(k: &str, v: &str) -> (OsString, OsString) {
    (k.into(), v.into())
}

static FOLDER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Removes a test's folder when the test ends (also when it fails).
struct Cleanup(PathBuf);

impl Drop for Cleanup {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A folder name of its own for one test: tag, pid and a counter.
fn own_dir(tag: &str) -> PathBuf {
    let n = FOLDER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    std::env::temp_dir().join(format!("lco-steam-env-{tag}-{}-{n}", std::process::id()))
}

/// A Lutris data folder with `pga.db` (rows: configpath, service_id, installed, lastplayed) and files.
/// Keep the second value alive until the end of the test: it removes the folder.
fn lutris(
    tag: &str,
    rows: &[(&str, &str, i64, i64)],
    files: &[(&str, &str)],
) -> (LutrisFiles, Cleanup) {
    let d = own_dir(tag);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("games")).unwrap();
    std::fs::create_dir_all(d.join("runners")).unwrap();
    let db = Connection::open(d.join("pga.db")).unwrap();
    db.execute_batch(
        "CREATE TABLE games (id INTEGER PRIMARY KEY, name TEXT, runner TEXT, configpath TEXT,
         service TEXT, service_id TEXT, installed INTEGER, lastplayed INTEGER);
         INSERT INTO games (runner, configpath) VALUES ('wine', 'tropico-6-1');",
    )
    .unwrap();
    for (cp, sid, inst, last) in rows {
        db.execute(
            "INSERT INTO games (runner, configpath, service_id, installed, lastplayed)
             VALUES ('steam', ?1, ?2, ?3, ?4)",
            rusqlite::params![cp, sid, inst, last],
        )
        .unwrap();
    }
    for (name, text) in files {
        std::fs::write(d.join(name), text).unwrap();
    }
    (
        LutrisFiles {
            dirs: vec![d.clone()],
            pga: d.join("pga.db"),
        },
        Cleanup(d),
    )
}

#[test]
fn the_call_splits_into_appid_assignments_and_command() {
    let c = parse(os(&[
        "--appid=1091500",
        "PROTON_ENABLE_WAYLAND=1",
        "EMPTY=",
        "gamemoderun",
        "/x/steam-launch-wrapper",
        "--",
        "A=not-mine",
    ]));
    assert_eq!(c.appid, Some(1091500));
    assert_eq!(
        c.assigns,
        vec![pair("PROTON_ENABLE_WAYLAND", "1"), pair("EMPTY", "")]
    );
    assert_eq!(
        c.command,
        os(&["gamemoderun", "/x/steam-launch-wrapper", "--", "A=not-mine"])
    );
    // an optional `--` after the wrapper's own words
    let c = parse(os(&["--appid=7", "--", "B=2", "/bin/game"]));
    assert_eq!((c.appid, c.assigns.len()), (Some(7), 1));
    assert_eq!(c.command, os(&["/bin/game"]));
    // a word with `=` that is no variable name starts the command
    let c = parse(os(&["--appid=7", "--opt=1", "x"]));
    assert!(c.assigns.is_empty());
    assert_eq!(c.command, os(&["--opt=1", "x"]));
    let c = parse(os(&["1A=2", "x"]));
    assert_eq!(c.command, os(&["1A=2", "x"]));
}

#[test]
fn without_appid_the_reapers_appid_is_taken() {
    let c = parse(os(&[
        "/s/steam-launch-wrapper",
        "--",
        "/s/reaper",
        "SteamLaunch",
        "AppId=2246340",
        "--",
        "/p/proton",
    ]));
    assert_eq!(c.appid, Some(2246340));
    assert_eq!(parse(os(&["/bin/game"])).appid, None);
    // a broken --appid is no appid: the reaper's is taken
    let c = parse(os(&["--appid=x", "/s/reaper", "SteamLaunch", "AppId=5"]));
    assert_eq!(c.appid, Some(5));
}

#[test]
fn the_game_is_found_by_its_files_appid_then_by_service_id() {
    let (f, _keep) = lutris(
        "find",
        &[
            ("steam-730-old", "730", 0, 900),
            ("steam-730-new", "730", 1, 100),
            ("dragon-ball", "", 1, 50),
            ("mislabelled", "99", 1, 10),
        ],
        &[
            ("games/dragon-ball.yml", "game:\n  appid: '1790600'\n"),
            ("games/mislabelled.yml", "game:\n  appid: '100'\n"),
        ],
    );
    let rows = steam_rows(&f.pga).unwrap();
    // installed first, then the most recently played; the wine game is not a Steam row
    assert_eq!(rows[0].configpath, "steam-730-new");
    assert_eq!(rows.len(), 4);
    assert_eq!(
        configpath_of(&f, &rows, 730).as_deref(),
        Some("steam-730-new")
    );
    assert_eq!(
        configpath_of(&f, &rows, 1790600).as_deref(),
        Some("dragon-ball")
    );
    // the file's appid beats the row's service_id
    assert_eq!(configpath_of(&f, &rows, 99), None);
    assert_eq!(
        configpath_of(&f, &rows, 100).as_deref(),
        Some("mislabelled")
    );
}

#[test]
fn a_shortcut_kept_as_its_64_bit_game_id_is_found_by_its_appid() {
    let (f, _keep) = lutris(
        "shortcut",
        &[
            ("sparking", "13478075053870415872", 1, 1),
            ("other", "", 1, 0),
        ],
        &[(
            "games/other.yml",
            "game:\n  appid: '13478075053870415873'\n",
        )],
    );
    let rows = steam_rows(&f.pga).unwrap();
    assert_eq!(
        configpath_of(&f, &rows, 3_138_108_890).as_deref(),
        Some("sparking")
    );
    // a big id that is no shortcut's game id is only itself
    assert_eq!(configpath_of(&f, &rows, 3_138_108_891), None);
}

#[test]
fn a_launch_gets_global_then_steam_runner_then_game() {
    let (f, _keep) = lutris(
        "plan",
        &[("steam-7-1", "7", 1, 1)],
        &[
            (
                "system.yml",
                "system:\n  env:\n    DXVK_HDR: '1'\n    PROTON_ENABLE_WAYLAND: '1'\n    MANGOHUD: ''\n",
            ),
            (
                "runners/steam.yml",
                "system:\n  env:\n    PROTON_ENABLE_WAYLAND: ''\n    MANGOHUD: '1'\n",
            ),
            (
                "games/steam-7-1.yml",
                "game:\n  appid: '7'\nsystem:\n  env:\n    PRESENTMON_FPS_CAP: '60'\n    MANGOHUD: '0'\n",
            ),
        ],
    );
    let p = plan(&f, Some(7), false);
    assert_eq!(p.game.as_deref(), Some("steam-7-1"));
    assert!(p.unset.is_empty() && p.problems.is_empty());
    assert_eq!(p.set["DXVK_HDR"], "1");
    assert_eq!(p.set["PROTON_ENABLE_WAYLAND"], "");
    assert_eq!(p.set["MANGOHUD"], "0");
    assert_eq!(p.set["PRESENTMON_FPS_CAP"], "60");
    // a Steam app Lutris does not know: the global and Steam runner levels
    let p = plan(&f, Some(8), false);
    assert_eq!(p.game, None);
    assert_eq!(p.set["MANGOHUD"], "1");
    assert!(!p.set.contains_key("PRESENTMON_FPS_CAP"));
}

#[test]
fn an_unreadable_library_still_gives_the_global_levels() {
    let (mut f, _keep) = lutris(
        "nodb",
        &[],
        &[("system.yml", "system:\n  env:\n    A: '1'\n")],
    );
    f.pga = f.dirs[0].join("missing.db");
    let p = plan(&f, Some(7), false);
    assert_eq!(p.set["A"], "1");
    assert_eq!(p.problems.len(), 1, "{:?}", p.problems);
}

#[test]
fn a_leaked_steam_loses_what_lutris_put_there_then_gets_this_games_values() {
    let (f, _keep) = lutris(
        "leak",
        &[("steam-1-1", "1", 1, 2), ("steam-2-1", "2", 1, 1)],
        &[
            ("system.yml", "system:\n  env:\n    G: '1'\n    W: '1'\n"),
            ("runners/steam.yml", "system:\n  env:\n    W: ''\n"),
            (
                "games/steam-1-1.yml",
                "game:\n  appid: '1'\nsystem:\n  env:\n    ONLY_ONE: x\n",
            ),
            (
                "games/steam-2-1.yml",
                "game:\n  appid: '2'\nsystem:\n  env:\n    ONLY_TWO: y\n",
            ),
        ],
    );
    let p = plan(&f, Some(2), true);
    for n in [
        "G",
        "W",
        "ONLY_ONE",
        "ONLY_TWO",
        "LUTRIS_GAME_UUID",
        "STORE",
        "DRI_PRIME",
        "PULSE_LATENCY_MSEC",
    ] {
        assert!(p.unset.contains(n), "{n} is not cleared");
    }
    // Steam's own and the session's are never taken
    for n in [
        "LD_PRELOAD",
        "LD_LIBRARY_PATH",
        "SDL_GAMECONTROLLERCONFIG",
        "LC_ALL",
        "TERM",
        "HOME",
    ] {
        assert!(!p.unset.contains(n), "{n} is cleared");
    }
    // without a leak nothing is
    assert!(plan(&f, Some(2), false).unset.is_empty());
    // Steam was started by game 1: its variables and Lutris's own ride along
    let current = vec![
        pair("HOME", "/home/u"),
        pair("ONLY_ONE", "x"),
        pair("G", "1"),
        pair("W", "1"),
        pair("LUTRIS_GAME_UUID", "u-1"),
        pair("__GL_SHADER_DISK_CACHE_PATH", "/c/lutris/shaders/steam"),
        pair("STEAM_RUNTIME", "1"),
    ];
    let env = apply(current, &p, &[pair("PROTON_LOG", "1")]);
    let get = |k: &str| {
        env.iter()
            .find(|(n, _)| n == k)
            .map(|(_, v)| v.to_str().unwrap().to_string())
    };
    assert_eq!(get("ONLY_ONE"), None);
    assert_eq!(get("LUTRIS_GAME_UUID"), None);
    assert_eq!(get("__GL_SHADER_DISK_CACHE_PATH"), None);
    assert_eq!(get("ONLY_TWO").as_deref(), Some("y"));
    assert_eq!(get("G").as_deref(), Some("1"));
    assert_eq!(get("W").as_deref(), Some(""));
    assert_eq!(get("HOME").as_deref(), Some("/home/u"));
    assert_eq!(get("STEAM_RUNTIME").as_deref(), Some("1"));
    assert_eq!(get("PROTON_LOG").as_deref(), Some("1"));
    // what was there keeps its place
    assert_eq!(env[0].0, "HOME");
}

#[test]
fn the_games_own_launch_options_win_over_the_consoles() {
    let mut set = BTreeMap::new();
    set.insert("MANGOHUD".to_string(), "1".to_string());
    let p = Plan {
        set,
        ..Plan::default()
    };
    let raw = OsString::from(std::ffi::OsStr::from_bytes(b"\xff\xfe"));
    let env = apply(
        vec![(OsString::from("RAW"), raw.clone())],
        &p,
        &[pair("MANGOHUD", "0")],
    );
    assert_eq!(
        env,
        vec![(OsString::from("RAW"), raw), pair("MANGOHUD", "0")]
    );
}

/// Steam runs lean: that is Steam's, not the game's. A value the game's settings or its own launch options give
/// is the game's, even the very same one, and a value of the session's stays too.
#[test]
fn a_lean_steams_setting_never_reaches_the_game() {
    let steam = vec![pair("A", "1"), pair(LEAN.0, LEAN.1), pair("B", "2")];
    let own = vec![pair(LEAN.0, "glibc.malloc.check=3")];
    assert!(is_lean(&steam) && !is_lean(&own) && !is_lean(&[]));
    assert!(!is_lean(&[pair("OTHER", LEAN.1)]));
    let lean = Plan {
        lean: true,
        ..Plan::default()
    };
    assert_eq!(
        apply(steam.clone(), &lean, &[]),
        [pair("A", "1"), pair("B", "2")]
    );
    let typed = [pair(LEAN.0, LEAN.1)];
    let env = apply(steam.clone(), &lean, &typed);
    assert_eq!(env, [pair("A", "1"), pair("B", "2"), typed[0].clone()]);
    let mut set = lean.clone();
    set.set
        .insert(LEAN.0.into(), "glibc.malloc.perturb=1".into());
    let env = apply(steam, &set, &[]);
    assert_eq!(env[2], pair(LEAN.0, "glibc.malloc.perturb=1"));
    assert_eq!(apply(own.clone(), &Plan::default(), &[]), own);
    // the log says it, so a look at it shows whether a game was started without
    assert!(log_line(5, Some(7), &lean).ends_with(" lean: not for the game"));
    assert!(!log_line(5, Some(7), &Plan::default()).contains("lean"));
}

#[test]
fn the_log_holds_names_not_values() {
    let mut p = Plan {
        game: Some("steam-7-1".into()),
        leaked: true,
        ..Plan::default()
    };
    p.set.insert("SECRET_TOKEN".into(), "hunter2".into());
    p.unset.insert("A".into());
    let line = log_line(5, Some(7), &p);
    assert!(
        line.contains("appid=7 game=steam-7-1 set=SECRET_TOKEN"),
        "{line}"
    );
    assert!(line.contains("leaked: cleared 1 names"), "{line}");
    assert!(!line.contains("hunter2"));
    assert!(log_line(5, None, &Plan::default()).contains("appid=- game=- set="));
}

#[test]
fn a_leak_never_takes_the_names_the_session_and_steam_own_even_when_a_file_names_them() {
    const FIVE: [&str; 5] = [
        "LD_PRELOAD",
        "LD_LIBRARY_PATH",
        "SDL_GAMECONTROLLERCONFIG",
        "LC_ALL",
        "TERM",
    ];
    assert_eq!(KEPT, FIVE);
    let (f, _keep) = lutris(
        "kept",
        &[("steam-1-1", "1", 1, 2), ("steam-2-1", "2", 1, 1)],
        &[
            (
                "system.yml",
                "system:\n  env:\n    LD_PRELOAD: sys.so\n    TERM: dumb\n    GONE: '1'\n",
            ),
            (
                "games/steam-1-1.yml",
                "game:\n  appid: '1'\nsystem:\n  env:\n    LD_LIBRARY_PATH: /g\n    SDL_GAMECONTROLLERCONFIG: g\n    LC_ALL: C\n    ONLY_ONE: x\n",
            ),
            (
                "games/steam-2-1.yml",
                "game:\n  appid: '2'\nsystem:\n  env:\n    TERM: game2\n",
            ),
        ],
    );
    let p = plan(&f, Some(2), true);
    for n in FIVE {
        assert!(!p.unset.contains(n), "{n} is cleared");
    }
    assert!(p.unset.contains("GONE") && p.unset.contains("ONLY_ONE"));
    let line = log_line(1, Some(2), &p);
    let counted = p.unset.len();
    assert!(line.contains(&format!("cleared {counted} names")), "{line}");
    let current: Vec<_> = FIVE
        .iter()
        .map(|n| pair(n, &format!("session-{n}")))
        .chain([pair("ONLY_ONE", "1")])
        .collect();
    let env = apply(current, &p, &[]);
    let get = |k: &str| {
        env.iter()
            .find(|(n, _)| n == k)
            .map(|(_, v)| v.to_str().unwrap().to_string())
    };
    // the process's values survive; a level of the current game (system.yml, its file) wins over them
    assert_eq!(get("LD_PRELOAD").as_deref(), Some("sys.so"));
    assert_eq!(
        get("LD_LIBRARY_PATH").as_deref(),
        Some("session-LD_LIBRARY_PATH")
    );
    assert_eq!(
        get("SDL_GAMECONTROLLERCONFIG").as_deref(),
        Some("session-SDL_GAMECONTROLLERCONFIG")
    );
    assert_eq!(get("LC_ALL").as_deref(), Some("session-LC_ALL"));
    assert_eq!(get("TERM").as_deref(), Some("game2"));
    assert_eq!(get("ONLY_ONE"), None, "another game's name is cleared");
}

#[test]
fn without_a_readable_database_the_games_own_file_is_found_by_its_appid() {
    let files = [
        ("system.yml", "system:\n  env:\n    A: '1'\n"),
        (
            "games/steam-7-1.yml",
            "game:\n  appid: '7'\nsystem:\n  env:\n    PRESENTMON_FPS_CAP: '60'\n",
        ),
        (
            "games/steam-8-1.yml",
            "game:\n  appid: '8'\nsystem:\n  env:\n    ONLY_EIGHT: '1'\n",
        ),
        // not a Steam game file: no appid
        (
            "games/wine-game.yml",
            "game:\n  exe: x.exe\nsystem:\n  env:\n    WINE_ONLY: '1'\n",
        ),
    ];
    // a missing database, then a file that is no database
    for (tag, garbage) in [("nodb-yml", false), ("baddb-yml", true)] {
        let (mut f, _keep) = lutris(tag, &[], &files);
        if garbage {
            std::fs::write(&f.pga, "this is not a database, only text. ".repeat(20)).unwrap();
        } else {
            f.pga = f.dirs[0].join("missing.db");
        }
        let p = plan(&f, Some(7), false);
        assert_eq!(p.game.as_deref(), Some("steam-7-1"), "{tag}");
        assert_eq!(p.set["PRESENTMON_FPS_CAP"], "60", "{tag}");
        assert_eq!(p.set["A"], "1");
        assert_eq!(
            p.problems.len(),
            1,
            "the reason stays in the log: {:?}",
            p.problems
        );
        assert!(log_line(1, Some(7), &p).contains(" problem: pga.db: "));
        // a leak: every game file with an appid is cleared, the one without is not
        let p = plan(&f, Some(7), true);
        assert!(p.unset.contains("ONLY_EIGHT") && p.unset.contains("PRESENTMON_FPS_CAP"));
        assert!(!p.unset.contains("WINE_ONLY"));
        // an appid no file has
        assert_eq!(plan(&f, Some(9), false).game, None);
    }
}

#[test]
fn two_game_files_with_one_appid_the_newest_wins() {
    let (mut f, _keep) = lutris(
        "newest",
        &[],
        &[
            (
                "games/steam-7-old.yml",
                "game:\n  appid: '7'\nsystem:\n  env:\n    V: old\n",
            ),
            (
                "games/steam-7-new.yml",
                "game:\n  appid: '7'\nsystem:\n  env:\n    V: new\n",
            ),
        ],
    );
    f.pga = f.dirs[0].join("missing.db");
    let old = f.dirs[0].join("games/steam-7-old.yml");
    let t = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
    std::fs::File::options()
        .write(true)
        .open(&old)
        .unwrap()
        .set_modified(t)
        .unwrap();
    assert_eq!(plan(&f, Some(7), false).set["V"], "new");
    // the name order is only a tie-break
    let rows = rows_from_files(&f);
    assert_eq!(rows[0].configpath, "steam-7-new");
}

#[test]
fn a_name_in_the_log_is_only_plain_characters() {
    let mut p = Plan {
        game: Some("steam 7\n1".into()),
        ..Plan::default()
    };
    p.set.insert("NL\nX".into(), "secret".into());
    p.set.insert("OK_name.1:a-b".into(), "v".into());
    p.problems.push("pga.db: line one\nline two".into());
    let line = log_line(5, Some(7), &p);
    assert!(!line.contains('\n'), "{line:?}");
    assert!(line.contains("game=steam?7?1 "), "{line}");
    assert!(line.contains("NL?X"), "{line}");
    assert!(line.contains("OK_name.1:a-b"), "{line}");
    assert!(line.contains("line one?line two"), "{line}");
    assert!(!line.contains("secret"));
}

#[test]
fn a_log_over_64_kib_is_cut_to_its_newer_half_at_a_line_start_and_stays_appendable() {
    let dir = own_dir("log");
    let _keep = Cleanup(dir.clone());
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("launcher.log");
    let mut big = String::new();
    let mut n = 0;
    while big.len() <= 70 * 1024 {
        big.push_str(&format!("{n:06} appid=7 game=steam-7-1 set=A,B,C\n"));
        n += 1;
    }
    std::fs::write(&path, &big).unwrap();
    log_to(&dir, "the new line");
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.len() < 40 * 1024, "{} bytes", text.len());
    assert!(text.len() > 30 * 1024, "{} bytes", text.len());
    // it starts at a whole old line, the newest old lines are kept, the new line is last
    let first = text.lines().next().unwrap();
    assert!(
        first.len() == 39 && first.ends_with(" appid=7 game=steam-7-1 set=A,B,C"),
        "{first:?}"
    );
    assert!(text.contains(&format!("{:06} appid", n - 1)));
    assert!(!text.contains("000000 appid"));
    assert_eq!(text.lines().last(), Some("the new line"));
    // and it stays appendable
    log_to(&dir, "another");
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.ends_with("the new line\nanother\n"));
    // a small log is never cut, and a missing folder is made
    let fresh = dir.join("sub/deeper");
    log_to(&fresh, "one");
    log_to(&fresh, "two");
    assert_eq!(
        std::fs::read_to_string(fresh.join("launcher.log")).unwrap(),
        "one\ntwo\n"
    );
}
