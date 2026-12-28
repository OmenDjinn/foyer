use super::*;
use std::cell::Cell;
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::atomic::Ordering;

/// One tests-wide lock: the tests that touch the process-wide `STARTED`, `STARTED_AT` and `ENDED`
/// must not run at the same time.
static STATE: std::sync::Mutex<()> = std::sync::Mutex::new(());

static FOLDER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// A folder of its own for one test (counter + pid), removed when dropped.
struct Folder(PathBuf);

impl Folder {
    fn new(tag: &str) -> Folder {
        let n = FOLDER.fetch_add(1, Ordering::Relaxed);
        let d =
            std::env::temp_dir().join(format!("lco-steam-start-{tag}-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Folder(d)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A fake `/proc`: (pid, comm, uid, state, cmdline with `\0` between the words).
fn fake_proc(tag: &str, procs: &[(u32, &str, u32, char, &str)]) -> Folder {
    let f = Folder::new(tag);
    std::fs::create_dir_all(f.0.join("self")).unwrap();
    for (pid, comm, uid, state, cmdline) in procs {
        let p = f.0.join(pid.to_string());
        std::fs::create_dir_all(&p).unwrap();
        std::fs::write(p.join("comm"), format!("{comm}\n")).unwrap();
        std::fs::write(p.join("cmdline"), cmdline).unwrap();
        std::fs::write(
            p.join("status"),
            format!("Name:\t{comm}\nState:\t{state} (x)\nUid:\t{uid}\t{uid}\t{uid}\t{uid}\n"),
        )
        .unwrap();
    }
    f
}

#[test]
fn steam_runs_when_a_live_steam_of_this_user_is_there() {
    let none = fake_proc(
        "none",
        &[
            (10, "steamwebhelper", 1000, 'S', "steamwebhelper\0"),
            (11, "bash", 1000, 'S', "bash\0"),
        ],
    );
    assert!(!steam_running_in(&none.0, 1000));
    let other = fake_proc("other", &[(10, "steam", 1001, 'S', "steam\0")]);
    assert!(!steam_running_in(&other.0, 1000));
    let zombie = fake_proc("zombie", &[(10, "steam", 1000, 'Z', "")]);
    assert!(!steam_running_in(&zombie.0, 1000));
    let yes = fake_proc(
        "yes",
        &[
            (10, "bash", 1000, 'S', "bash\0"),
            (12, "steam", 1000, 'S', "/x/steam\0"),
        ],
    );
    assert!(steam_running_in(&yes.0, 1000));
    assert!(!steam_running_in(Path::new("/nonexistent-proc"), 1000));
    // a Steam that updates itself before its first window is only its bootstrap scripts, and their
    // process name is the interpreter's (`#!/usr/bin/env bash`)
    for (i, cmd) in [
        "bash\0/usr/lib/steam/steam\0",
        "bash\0/usr/lib/steam/bin_steam.sh\0",
        "bash\0/home/x/.local/share/Steam/steam.sh\0-foo\0",
        "sh\0steam\0",
    ]
    .iter()
    .enumerate()
    {
        let comm = if i == 3 { "sh" } else { "bash" };
        let boot = fake_proc("boot", &[(13, comm, 1000, 'S', cmd)]);
        assert!(steam_running_in(&boot.0, 1000), "{cmd:?}");
        assert!(!steam_running_in(&boot.0, 1001), "{cmd:?} other user");
    }
    // the old script names as a process name never match: only the interpreter shape does
    let old = fake_proc(
        "old",
        &[
            (13, "steam.sh", 1000, 'S', "steam.sh\0"),
            (14, "bin_steam.sh", 1000, 'S', "bin_steam.sh\0"),
        ],
    );
    assert!(!steam_running_in(&old.0, 1000));
    for (tag, comm, cmd) in [
        ("other-script", "bash", "bash\0other.sh\0"),
        ("bak", "bash", "bash\0/x/steam.sh.bak\0"),
        ("editor", "vim", "vim\0steam.sh\0"),
        ("no-arg", "bash", "bash\0"),
        ("arg0-only", "bash", "steam.sh\0"),
    ] {
        let neg = fake_proc(tag, &[(15, comm, 1000, 'S', cmd)]);
        assert!(!steam_running_in(&neg.0, 1000), "{tag}");
    }
    let near = fake_proc(
        "near",
        &[
            (15, "steam.shx", 1000, 'S', "steam.shx\0"),
            (16, "steamos", 1000, 'S', "steamos\0"),
        ],
    );
    assert!(!steam_running_in(&near.0, 1000));
}

#[test]
fn steam_starts_in_its_own_scope_and_never_silent() {
    let run = Scope::SystemdRun(PathBuf::from("/usr/bin/systemd-run"));
    let (p, a) = command_line(
        &run,
        Path::new("/usr/bin/steam"),
        "app-lutrisconsole-steam-1x2.scope",
    );
    assert_eq!(p, PathBuf::from("/usr/bin/systemd-run"));
    assert!(a.contains(&OsString::from("--scope")));
    assert!(a.contains(&OsString::from("--unit=app-lutrisconsole-steam-1x2.scope")));
    assert_eq!(a.last(), Some(&OsString::from("/usr/bin/steam")));
    let (p, a) = command_line(&Scope::Plain, Path::new("/usr/bin/steam"), "u");
    assert_eq!(p, PathBuf::from("/usr/bin/steam"));
    assert!(a.is_empty());
    assert!(!a.iter().any(|x| x == "-silent"));
    assert_eq!(scope_unit(7, 255), "app-lutrisconsole-steam-7xff.scope");
}

#[test]
fn steam_gets_no_console_settings_no_mark_and_no_lutris_launch_variables() {
    let o = |k: &str, v: &str| (OsString::from(k), OsString::from(v));
    let vars = vec![
        o("HOME", "/home/u"),
        o("LCO_NXE_FILES", "/x"),
        o("SLINT_BACKEND", "winit"),
        o(crate::launch::LAUNCH_MARK, "1:2"),
        o("LUTRIS_GAME_UUID", "u"),
        o("GAME_NAME", "Cyberpunk 2077"),
        o("SDL_GAMECONTROLLERCONFIG", "keep"),
    ];
    let names = |lean| -> Vec<String> {
        steam_env(vars.clone(), lean)
            .into_iter()
            .map(|(k, _)| k.into_string().unwrap())
            .collect()
    };
    assert_eq!(names(false), ["HOME", "SDL_GAMECONTROLLERCONFIG"]);
    // a lean start adds its one variable and nothing else
    assert_eq!(names(true), ["HOME", "SDL_GAMECONTROLLERCONFIG", LEAN.0]);
}

#[test]
fn a_lean_start_never_overrules_the_session() {
    let o = |k: &str, v: &str| (OsString::from(k), OsString::from(v));
    assert_eq!(
        steam_env([o("A", "1")], true),
        [o("A", "1"), o(LEAN.0, LEAN.1)]
    );
    let own = [o(LEAN.0, "glibc.malloc.check=3"), o("A", "1")];
    assert_eq!(steam_env(own.clone(), true), own);
    assert_eq!(steam_env(own.clone(), false), own);
}

/// The C library takes the names and values as they are written (a misspelt one is ignored without a word).
#[test]
fn the_c_library_knows_the_lean_settings() {
    // what was measured (`research/steam-ram-options.md`, section 8): other values need new measurements
    let [arenas, large, trim] = [2, 256 * 1024, 1024 * 1024];
    assert_eq!(
        LEAN.1,
        format!(
            "glibc.malloc.arena_max={arenas}:glibc.malloc.mmap_threshold={large}:glibc.malloc.trim_threshold={trim}"
        )
    );
    let ld = Path::new("/lib64/ld-linux-x86-64.so.2");
    let list = |v: &str| {
        let out = Command::new(ld)
            .arg("--list-tunables")
            .env_clear()
            .env(LEAN.0, v)
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    if !ld.exists() || !list("").contains("glibc.malloc.arena_max:") {
        eprintln!("no glibc that lists its tunables here");
        return;
    }
    let text = list(LEAN.1);
    for setting in LEAN.1.split(':') {
        let (name, value) = setting.split_once('=').unwrap();
        let want = format!("0x{:x}", value.parse::<u64>().unwrap());
        let line = text
            .lines()
            .find(|l| l.starts_with(&format!("{name}: ")))
            .unwrap_or_else(|| panic!("{name} is not known"));
        assert_eq!(line.split_whitespace().nth(1), Some(&*want), "{line}");
    }
}

/// A launch wrapper in `dir`: a file with this mode that holds `text`.
fn put_wrapper(dir: &Path, mode: u32, text: &str) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::create_dir_all(dir).unwrap();
    let p = dir.join(BIN_NAME);
    std::fs::write(&p, text).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(mode)).unwrap();
}

/// Steam starts lean only when something takes that off again before a game: the wrapper the plugin finds first,
/// and only one that knows the setting.
#[test]
fn the_wrapper_is_the_one_the_plugin_takes_and_knows_the_setting() {
    let (old, new) = ("an older one", format!("..{}..", LEAN.1));
    let home = Folder::new("lean-home");
    let (sys1, sys2) = (Folder::new("lean-sys1"), Folder::new("lean-sys2"));
    let bin = home.0.join(".local/bin");
    let system = [&sys1.0, &sys2.0];
    let own = || wrapper_knows_lean(Some(home.0.clone().into_os_string()), &system);
    let installed = || wrapper_knows_lean(None, &system);
    assert!(!own() && !installed());
    // not a program: the plugin would not put it in front of a game either
    put_wrapper(&bin, 0o644, &new);
    assert!(!own());
    put_wrapper(&bin, 0o755, &new);
    assert!(own() && !installed());
    // each of the system folders counts, but an older wrapper that comes first is the one a game gets
    put_wrapper(&sys2.0, 0o755, &new);
    assert!(installed());
    put_wrapper(&sys1.0, 0o755, old);
    assert!(own() && !installed());
    put_wrapper(&bin, 0o755, old);
    put_wrapper(&sys1.0, 0o755, &new);
    assert!(!own() && installed());
    // the same folders as in the plugin
    let lua = include_str!("../../../steam-plugin/lutris-console/backend/main.lua");
    let [first, second] = SYSTEM_BINS;
    assert!(lua.contains(&format!(r#"system_bins = {{ "{first}", "{second}" }}"#)));
    assert!(lua.contains(r#"home .. "/.local/bin""#));
}

#[test]
fn a_plugin_that_stayed_silent_is_remembered_until_it_answers() {
    let (home, state) = (Folder::new("silent-home"), Folder::new("silent-state"));
    put_wrapper(&home.0.join(".local/bin"), 0o755, LEAN.1);
    let dir = state.0.join("not-there-yet");
    let possible = |plugin_on, dir: Option<&Path>| {
        let home = Some(home.0.clone().into_os_string());
        lean_possible_in(plugin_on, dir, home, &SYSTEM_BINS)
    };
    assert!(possible(true, Some(&dir)) && possible(true, None));
    assert!(!possible(false, Some(&dir)));
    for (ready, then) in [
        (Ready::Plugin, true),
        (Ready::SteamOnly, false),
        // a Steam that never came says nothing about the plugin
        (Ready::NoSteam, false),
        (Ready::Plugin, true),
        (Ready::NoSteam, true),
    ] {
        remember_answer(&dir, ready);
        assert_eq!(possible(true, Some(&dir)), then, "{ready:?}");
    }
}

/// [`start_clean`] and [`wait_ready_real`] as the console calls them, in a process of its own (they read `HOME` and
/// `PATH`): Steam starts lean with the setting, the plugin and the wrapper, and not after the plugin stayed silent.
#[test]
fn a_start_is_lean_only_while_something_takes_that_off_again() {
    const HOME_OF_THE_CHILD: &str = "STEAM_START_TEST_HOME";
    if let Some(home) = std::env::var_os(HOME_OF_THE_CHILD) {
        return starts_with_and_without_the_plugin(Path::new(&home));
    }
    let home = Folder::new("lean-starts");
    let (_f, mut path) = stand_in(
        "steam-lean",
        "env > \"$HOME/env.tmp\"; mv \"$HOME/env.tmp\" \"$HOME/env.txt\"; exec sleep 3",
    );
    path.push(":/usr/bin:/bin");
    let name = std::thread::current().name().unwrap().to_string();
    let child = Command::new(std::env::current_exe().unwrap())
        .args([name.as_str(), "--exact", "--nocapture"])
        .env_clear()
        .env("HOME", &home.0)
        .env("PATH", &path)
        .env(HOME_OF_THE_CHILD, &home.0)
        .output()
        .unwrap();
    let said = [child.stdout, child.stderr].concat();
    assert!(child.status.success(), "{}", String::from_utf8_lossy(&said));
}

fn starts_with_and_without_the_plugin(home: &Path) {
    let (state, bridge) = (home.join("state"), home.join("bridge"));
    let start = |setting: bool| -> (Started, bool) {
        let env = home.join("env.txt");
        let _ = std::fs::remove_file(&env);
        let s = start_clean(&Scope::Plain, setting, Some(&state)).unwrap();
        wait_for("the stand-in's env file", || env.is_file());
        let lean = format!("{}={}", LEAN.0, LEAN.1);
        let text = std::fs::read_to_string(&env).unwrap();
        (s, text.lines().any(|l| l == lean))
    };
    let wrapper = |text: &str| put_wrapper(&home.join(".local/bin"), 0o755, text);
    let config = home.join(".config/millennium");
    let folder = home.join(".local/share/millennium/plugins/lutris-console");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("plugin.json"), "{}").unwrap();
    let plugins = |on: &str| {
        let text = format!(r#"{{"plugins":{{"enabledPlugins":[{on}]}}}}"#);
        std::fs::write(config.join("config.json"), text).unwrap();
    };

    plugins(r#""lutris-console""#);
    if !SYSTEM_BINS
        .iter()
        .any(|d| Path::new(d).join(BIN_NAME).exists())
    {
        assert!(!start(true).1, "no wrapper");
    }
    wrapper("an older one");
    assert!(!start(true).1, "an older wrapper");
    wrapper(LEAN.1);
    assert!(start(true).1);
    assert!(!start(false).1, "turned off");
    plugins("");
    assert!(!start(true).1, "the plugin is off");
    plugins(r#""lutris-console""#);

    // the plugin says nothing until the limit is over: that start was lean, the next ones are not
    let (s, lean) = start(true);
    let over = READY_LIMIT.as_millis() as u64;
    let late = Started {
        at_ms: s.at_ms - over,
        ..s
    };
    let wait = |s| wait_ready_real(&bridge, Some(&state), s, &|_| {});
    assert_eq!((lean, wait(late)), (true, Ready::SteamOnly));
    let (s, lean) = start(true);
    assert!(!lean, "the plugin stayed silent");
    // it answers that normal start: the next one is lean again
    std::fs::create_dir_all(&bridge).unwrap();
    let beat = format!(r#"{{"v":1,"at":{}}}"#, s.at_ms);
    std::fs::write(bridge.join(crate::steam_bridge::STATE_FILE), beat).unwrap();
    assert_eq!(wait(s), Ready::Plugin);
    assert!(start(true).1);

    // without the plugin nothing is expected of it, so nothing is remembered
    plugins("");
    let late = Started {
        at_ms: s.at_ms - over,
        ..s
    };
    let _ = std::fs::remove_dir_all(&bridge);
    assert_eq!(wait(late), Ready::SteamOnly);
    plugins(r#""lutris-console""#);
    assert!(start(true).1);
}

/// A wait with a log that says nothing.
#[allow(clippy::too_many_arguments)]
fn plain(
    started_ms: u64,
    polls: u32,
    gone: u32,
    ended_polls: u32,
    heartbeat_ms: &dyn Fn() -> Option<u64>,
    running: &dyn Fn() -> bool,
    ended: &dyn Fn() -> bool,
    sleep: &dyn Fn(),
) -> Ready {
    let limits = Limits {
        ready: polls,
        sign_in: 1000,
        signed_in: 2,
        show_after: 4,
        gone,
        ended: ended_polls,
    };
    wait_ready(
        started_ms,
        limits,
        &Looks {
            heartbeat_ms,
            running,
            ended,
            login: &|| Login::Nothing,
            signing_in: &|_| panic!("nothing asks for a sign-in"),
            sleep,
        },
    )
}

/// A wait driven by the look number: `login` and `heartbeat` say what is there at look `n`, Steam
/// runs before look `gone_at`. Returns the end, the looks slept and what the console was told (with
/// the look).
fn scripted(
    signed_in: u32,
    login: impl Fn(u32) -> Login,
    heartbeat: impl Fn(u32) -> Option<u64>,
    gone_at: u32,
) -> (Ready, u32, Vec<(u32, bool)>) {
    let n = Cell::new(0u32);
    let told = std::cell::RefCell::new(Vec::new());
    let limits = Limits {
        ready: 120,
        sign_in: 1200,
        signed_in,
        show_after: 4,
        gone: 20,
        ended: 4,
    };
    let r = wait_ready(
        0,
        limits,
        &Looks {
            heartbeat_ms: &|| heartbeat(n.get()),
            running: &|| n.get() < gone_at,
            ended: &|| false,
            login: &|| login(n.get()),
            signing_in: &|w| told.borrow_mut().push((n.get(), w)),
            sleep: &|| n.set(n.get() + 1),
        },
    );
    (r, n.get(), told.into_inner())
}

/// Steam asks from look `from`, signed in from look `to`.
fn asks(from: u32, to: u32) -> impl Fn(u32) -> Login {
    move |n| {
        if n >= to {
            Login::SignedIn
        } else if n >= from {
            Login::NeedsSignIn
        } else {
            Login::Nothing
        }
    }
}

#[test]
fn signed_in_ends_the_wait_soon() {
    // without the plugin: the settle
    let (r, n, told) = scripted(2, asks(u32::MAX, 6), |_| None, u32::MAX);
    assert_eq!((r, n, told), (Ready::SteamOnly, 8, vec![]));
    // with it: longer, and its heartbeat ends it at once
    let (r, n, _) = scripted(20, asks(u32::MAX, 6), |_| None, u32::MAX);
    assert_eq!((r, n), (Ready::SteamOnly, 26));
    let (r, n, _) = scripted(20, asks(u32::MAX, 6), |n| (n >= 9).then_some(1), u32::MAX);
    assert_eq!((r, n), (Ready::Plugin, 9));
    // signed in near the ready limit: the plugin still gets its time
    let (r, n, _) = scripted(20, asks(u32::MAX, 118), |_| None, u32::MAX);
    assert_eq!((r, n), (Ready::SteamOnly, 138));
    // a log that says nothing for a look does not take the sign-in back
    let (r, n, _) = scripted(
        2,
        |n| {
            if n == 3 {
                Login::SignedIn
            } else {
                Login::Nothing
            }
        },
        |_| None,
        u32::MAX,
    );
    assert_eq!((r, n), (Ready::SteamOnly, 5));
}

#[test]
fn a_sign_in_is_waited_for_past_the_ready_limit_and_told_once() {
    let (r, n, told) = scripted(2, asks(6, 500), |_| None, u32::MAX);
    assert_eq!((r, n), (Ready::SteamOnly, 502));
    assert_eq!(told, vec![(10, true), (500, false)]);
    // nobody signs in: the longer limit, then the game goes on as at any limit
    let (r, n, told) = scripted(2, asks(6, u32::MAX), |_| None, u32::MAX);
    assert_eq!((r, n), (Ready::SteamOnly, 1200));
    assert_eq!(told, vec![(10, true), (1200, false)]);
    // Steam closed at its sign-in window
    let (r, n, told) = scripted(2, asks(6, u32::MAX), |_| None, 300);
    assert_eq!((r, n), (Ready::NoSteam, 300));
    assert_eq!(told, vec![(10, true), (300, false)]);
    // the plugin answers while Steam still asks
    let (r, _, told) = scripted(20, asks(6, u32::MAX), |n| (n >= 50).then_some(1), u32::MAX);
    assert_eq!(r, Ready::Plugin);
    assert_eq!(told, vec![(10, true), (50, false)]);
    // a sign-in that passes at once is never told
    let (_, _, told) = scripted(2, asks(6, 9), |_| None, u32::MAX);
    assert_eq!(told, vec![]);
}

#[test]
fn a_steam_that_waits_for_a_sign_in_is_still_starting() {
    let s = Started {
        pid: 5,
        at_ms: 1_000,
        log: LogMark::default(),
    };
    let ready = 1_000 + READY_LIMIT.as_millis() as u64;
    let sign_in = 1_000 + SIGN_IN_LIMIT.as_millis() as u64;
    let at = |login, expected, now| still_starting(Some(s), None, login, expected, None, now);
    for expected in [false, true] {
        assert_eq!(at(Login::NeedsSignIn, expected, ready), Some(s));
        assert_eq!(at(Login::NeedsSignIn, expected, sign_in - 1), Some(s));
        assert_eq!(at(Login::NeedsSignIn, expected, sign_in), None);
    }
    assert_eq!(at(Login::SignedIn, false, 2_000), None);
    assert_eq!(at(Login::SignedIn, true, 2_000), Some(s));
    assert_eq!(at(Login::SignedIn, true, ready), None);
    // signed in late: the plugin's heartbeat keeps its time after the sign-in, as the first wait does
    let after = PLUGIN_AFTER_SIGN_IN.as_millis() as u64;
    let late =
        |login, expected, now| still_starting(Some(s), None, login, expected, Some(120_000), now);
    assert_eq!(late(Login::SignedIn, true, 121_000), Some(s));
    assert_eq!(late(Login::SignedIn, true, 120_000 + after - 1), Some(s));
    assert_eq!(late(Login::SignedIn, true, 120_000 + after), None);
    assert_eq!(late(Login::SignedIn, false, 121_000), None);
    assert_eq!(late(Login::Nothing, true, 121_000), None);
    // a second waiter late into a sign-in has no ready time left but the rest of the sign-in time
    assert_eq!(time_left(s, 301_000, READY_LIMIT), Duration::ZERO);
    assert_eq!(
        time_left(s, 301_000, SIGN_IN_LIMIT),
        Duration::from_secs(300)
    );
}

#[test]
fn the_plugin_is_expected_only_when_installed_and_turned_on() {
    let f = Folder::new("plugin");
    let home = Some(f.0.clone().into_os_string());
    let expected = || plugin_expected_in(None, Some(OsString::new()), home.clone());
    assert!(!expected());
    let dir = f.0.join(".local/share/millennium/plugins/lutris-console");
    let cfg = f.0.join(".config/millennium");
    std::fs::create_dir_all(&cfg).unwrap();
    let write = |t: &str| std::fs::write(cfg.join("config.json"), t).unwrap();
    write(r#"{"plugins":{"enabledPlugins":["a","lutris-console"]}}"#);
    assert!(!expected(), "not installed");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("plugin.json"), "{}").unwrap();
    assert!(expected());
    for off in [r#"{"plugins":{"enabledPlugins":["a"]}}"#, "{}", "junk"] {
        write(off);
        assert!(!expected(), "{off}");
    }
    // the XDG folders win over the home ones
    write(r#"{"plugins":{"enabledPlugins":["lutris-console"]}}"#);
    let other = Some(f.0.join("nothing").into_os_string());
    assert!(!plugin_expected_in(other.clone(), None, home.clone()));
    assert!(!plugin_expected_in(None, other, home.clone()));
}

#[test]
fn the_wait_ends_at_the_first_fresh_heartbeat() {
    let n = Cell::new(0u32);
    let hb = || (n.get() >= 3).then_some(2000);
    let r = plain(1000, 120, 20, 4, &hb, &|| true, &|| false, &|| {
        n.set(n.get() + 1)
    });
    assert_eq!(r, Ready::Plugin);
    assert_eq!(n.get(), 3);
}

#[test]
fn an_old_heartbeat_from_before_the_start_does_not_count() {
    let r = plain(5000, 4, 2, 1, &|| Some(4999), &|| true, &|| false, &|| {});
    assert_eq!(r, Ready::SteamOnly);
}

#[test]
fn no_steam_at_all_gives_up_early_and_never_reaches_lutris() {
    let n = Cell::new(0u32);
    let r = plain(0, 120, 20, 4, &|| None, &|| false, &|| false, &|| {
        n.set(n.get() + 1)
    });
    assert_eq!(r, Ready::NoSteam);
    assert_eq!(n.get(), 20, "it looked for {} polls", n.get());
    // before the grace Steam may not be visible yet: no early verdict
    let seen = Cell::new(0u32);
    let r = plain(
        0,
        120,
        20,
        4,
        &|| (seen.get() >= 5).then_some(1),
        &|| seen.get() >= 4,
        &|| false,
        &|| seen.set(seen.get() + 1),
    );
    assert_eq!(r, Ready::Plugin);
}

fn hb_never() -> Option<u64> {
    None
}

#[test]
fn an_ended_child_with_no_steam_gives_up_after_the_short_grace_only() {
    let n = Cell::new(0u32);
    let r = plain(0, 120, 20, 4, &hb_never, &|| false, &|| true, &|| {
        n.set(n.get() + 1)
    });
    assert_eq!(r, Ready::NoSteam);
    assert_eq!(n.get(), 4, "not before ended_polls, not after");
    // a child that lives but cannot be seen yet still takes the whole gone_polls
    let n = Cell::new(0u32);
    let r = plain(0, 120, 20, 4, &hb_never, &|| false, &|| false, &|| {
        n.set(n.get() + 1)
    });
    assert_eq!((r, n.get()), (Ready::NoSteam, 20));
    // a Steam that runs is never given up on because the child ended (it handed over to another one)
    let r = plain(0, 8, 20, 4, &hb_never, &|| true, &|| true, &|| {});
    assert_eq!(r, Ready::SteamOnly);
}

#[test]
fn the_edges_of_the_wait() {
    // a heartbeat at exactly the start counts
    assert_eq!(
        plain(7, 3, 2, 1, &|| Some(7), &|| true, &|| false, &|| {}),
        Ready::Plugin
    );
    // a heartbeat that comes only after the last sleep is seen by the check after the loop
    let n = Cell::new(0u32);
    let r = plain(
        0,
        3,
        20,
        4,
        &|| (n.get() >= 3).then_some(1),
        &|| true,
        &|| false,
        &|| n.set(n.get() + 1),
    );
    assert_eq!(r, Ready::Plugin);
    // Steam vanishing in the middle of the wait (after the grace) is NoSteam, not a launch
    let n = Cell::new(0u32);
    let r = plain(0, 120, 5, 4, &hb_never, &|| n.get() < 7, &|| false, &|| {
        n.set(n.get() + 1)
    });
    assert_eq!((r, n.get()), (Ready::NoSteam, 7));
    // the limit runs out with Steam running and no plugin: the game starts anyway
    let r = plain(0, 6, 20, 4, &hb_never, &|| true, &|| false, &|| {});
    assert_eq!(r, Ready::SteamOnly);
    // the limit shorter than the grace, no Steam at the end: NoSteam from the last look
    let r = plain(0, 3, 20, 4, &hb_never, &|| false, &|| false, &|| {});
    assert_eq!(r, Ready::NoSteam);
}

#[test]
fn the_real_wait_counts_its_polls_from_the_limits() {
    assert_eq!(polls_in(READY_LIMIT), 120);
    assert_eq!(polls_in(GONE_AFTER), 20);
    assert_eq!(polls_in(ENDED_GRACE), 4);
    assert_eq!(polls_in(Duration::from_millis(1)), 1, "at least one look");
}

/// [`still_starting`] with a log that says nothing.
fn at(s: Option<Started>, hb: Option<u64>, now: u64) -> Option<Started> {
    still_starting(s, hb, Login::Nothing, true, None, now)
}

#[test]
fn the_start_is_waited_for_until_the_plugin_answers_or_the_limit_passes() {
    let s = Started {
        pid: 5,
        at_ms: 1_000,
        log: LogMark::default(),
    };
    let limit = READY_LIMIT.as_millis() as u64;
    // no start at all
    assert_eq!(at(None, None, 2_000), None);
    // up as a process, no heartbeat yet
    assert_eq!(at(Some(s), None, 2_000), Some(s));
    // a stale heartbeat from before the start does not count
    assert_eq!(at(Some(s), Some(999), 2_000), Some(s));
    // a fresh heartbeat (also exactly at the start) means the plugin answered
    assert_eq!(at(Some(s), Some(1_000), 2_000), None);
    assert_eq!(at(Some(s), Some(1_500), 2_000), None);
    // past the limit it no longer counts (a Steam without the plugin)
    assert_eq!(at(Some(s), None, 1_000 + limit - 1), Some(s));
    assert_eq!(at(Some(s), None, 1_000 + limit), None);
    // a clock that went back is not trusted: the start no longer counts (no wait for ever)
    assert_eq!(at(Some(s), None, 999), None);
    assert_eq!(at(Some(s), None, 10), None);
    // exactly at the start it counts
    assert_eq!(at(Some(s), None, 1_000), Some(s));
}

#[test]
fn a_wait_that_begins_late_gets_what_is_left_of_the_limit() {
    let s = Started {
        pid: 7,
        at_ms: 100_000,
        log: LogMark::default(),
    };
    let limit = READY_LIMIT.as_millis() as u64;
    assert_eq!(time_left(s, 100_000, READY_LIMIT), READY_LIMIT);
    assert_eq!(time_left(s, 155_000, READY_LIMIT), Duration::from_secs(5));
    assert_eq!(polls_in(time_left(s, 155_000, READY_LIMIT)), 10);
    // at and past the limit nothing is left: the wait still looks once
    assert_eq!(time_left(s, 100_000 + limit, READY_LIMIT), Duration::ZERO);
    assert_eq!(
        time_left(s, 100_000 + limit + 5_000, READY_LIMIT),
        Duration::ZERO
    );
    assert_eq!(polls_in(Duration::ZERO), 1);
    // a clock that went back: the whole limit, never more
    assert_eq!(time_left(s, 50_000, READY_LIMIT), READY_LIMIT);
}

/// A `steam` stand-in in its own folder: `body` is its shell script.
fn stand_in(tag: &str, body: &str) -> (Folder, OsString) {
    use std::os::unix::fs::PermissionsExt;
    let f = Folder::new(tag);
    let bin = f.0.join("steam");
    std::fs::write(&bin, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    let path = f.0.clone().into_os_string();
    (f, path)
}

fn wait_for(what: &str, mut ok: impl FnMut() -> bool) {
    for _ in 0..200 {
        if ok() {
            return;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    panic!("{what} did not happen in 5 s");
}

#[test]
fn a_real_start_gives_steam_a_clean_environment_and_the_reaper_tells_when_it_ends() {
    let _lock = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let out = Folder::new("out");
    let env_file = out.0.join("env.txt");
    let (_f, path) = stand_in(
        "steam-quick",
        &format!("env > '{}.tmp'; mv '{0}.tmp' '{0}'", env_file.display()),
    );
    let vars: Vec<(OsString, OsString)> = vec![
        ("HOME".into(), "/home/u".into()),
        ("PATH".into(), "/usr/bin:/bin".into()),
        ("LUTRIS_GAME_UUID".into(), "u-1".into()),
        ("LCO_NXE_FILES".into(), "/x".into()),
        ("GAME_NAME".into(), "Eight".into()),
    ];
    let before = crate::steam_bridge::now_ms();
    let s = start_clean_in(&Scope::Plain, &path, vars.clone(), true).unwrap();
    assert!(s.at_ms >= before && s.at_ms <= crate::steam_bridge::now_ms());
    wait_for("the stand-in's env file", || env_file.is_file());
    let text = std::fs::read_to_string(&env_file).unwrap();
    assert!(text.lines().any(|l| l == "HOME=/home/u"), "{text}");
    let lean = format!("{}={}", LEAN.0, LEAN.1);
    assert!(text.lines().any(|l| l == lean), "{text}");
    for gone in ["LUTRIS_GAME_UUID=", "LCO_", "GAME_NAME="] {
        assert!(
            !text.lines().any(|l| l.starts_with(gone)),
            "{gone} in {text}"
        );
    }
    // the child ends: the slot is cleared, and the pid is told as ended
    wait_for("the reaper", || starting().is_none());
    assert_eq!(ENDED.load(Ordering::Acquire), s.pid);

    // a stand-in that lives: starting() holds it until it ends
    let env2 = out.0.join("env2.txt");
    let (_g, path2) = stand_in(
        "steam-sleeper",
        &format!("env > '{}'; exec sleep 1.5", env2.display()),
    );
    let s2 = start_clean_in(&Scope::Plain, &path2, vars, false).unwrap();
    assert_ne!(s2.pid, s.pid);
    assert_eq!(starting(), Some(s2));
    assert_ne!(ENDED.load(Ordering::Acquire), s2.pid, "it has not ended");
    // the first sighting of the sign-in counts, and only for the Steam that is up
    note_signed_in(s.pid, 5);
    assert_eq!(signed_in_at(), None);
    note_signed_in(s2.pid, 7);
    note_signed_in(s2.pid, 9);
    assert_eq!(signed_in_at(), Some(7));
    wait_for("the sleeper to end", || starting().is_none());
    assert_eq!(ENDED.load(Ordering::Acquire), s2.pid);
    let text = std::fs::read_to_string(&env2).unwrap();
    assert!(
        text.contains("HOME=/home/u") && !text.contains(LEAN.0),
        "{text}"
    );
    // nothing on PATH: an error, and the slot is untouched
    let err = start_clean_in(
        &Scope::Plain,
        OsStr::new("/nonexistent-dir"),
        Vec::new(),
        false,
    );
    assert!(err.is_err());
    assert_eq!(starting(), None);
}
