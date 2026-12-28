use super::*;

#[test]
fn scrubs_console_vars() {
    use std::os::unix::ffi::OsStringExt;
    let o = |s: &str| OsString::from(s);
    let v = vec![
        (o("PATH"), o("/usr/bin")),
        (o("SLINT_BACKEND"), o("winit-skia")),
        (o("SDL_VIDEODRIVER"), o("x11")), // the user's own: kept
        (o("SDL_GAMECONTROLLERCONFIG"), o("abc")),
        (o("LCO_LUTRIS_DATA_DIR"), o("/x")),
        (o("WINIT_UNIX_BACKEND"), o("wayland")),
        (o("STEAM_COMPAT_DATA_PATH"), o("/x")),
        (o("NXE_STEPS"), o("a,b")), // the console's own test switch
        (o("SteamAppId"), o("1")),
        (o("HOME"), o("/h")),
        (o("ODD"), OsString::from_vec(vec![0xff, 0xfe])), // not UTF-8: kept
    ];
    let keys: Vec<String> = clean_env(v)
        .into_iter()
        .map(|(k, _)| k.into_string().unwrap())
        .collect();
    assert_eq!(
        keys,
        [
            "PATH",
            "SDL_VIDEODRIVER",
            "SDL_GAMECONTROLLERCONFIG",
            "HOME",
            "ODD"
        ]
    );
}

fn exe(path: &Path) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, "#!/bin/sh\n").unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn resolve_order() {
    let t = tempfile::tempdir().unwrap();
    let (a, b, home) = (
        t.path().join("a"),
        t.path().join("b"),
        t.path().join("home"),
    );
    let path = std::env::join_paths([&a, &b]).unwrap();
    // nothing anywhere but possibly /usr/bin/lutris: only check ordering below
    exe(&home.join(".local/bin/lutris"));
    assert_eq!(
        Launcher::resolve_with("", &path, Some(&home))
            .unwrap()
            .lutris_bin,
        home.join(".local/bin/lutris"),
        "~/.local/bin beats /usr/bin when PATH has nothing"
    );
    exe(&b.join("lutris"));
    assert_eq!(
        Launcher::resolve_with("", &path, Some(&home))
            .unwrap()
            .lutris_bin,
        b.join("lutris")
    );
    exe(&a.join("lutris"));
    assert_eq!(
        Launcher::resolve_with("", &path, Some(&home))
            .unwrap()
            .lutris_bin,
        a.join("lutris")
    );
    // the config key beats everything, as a path or as a bare name
    let custom = t.path().join("custom/my-lutris");
    exe(&custom);
    assert_eq!(
        Launcher::resolve_with(custom.to_str().unwrap(), &path, Some(&home))
            .unwrap()
            .lutris_bin,
        custom
    );
    exe(&b.join("other-name"));
    assert_eq!(
        Launcher::resolve_with("other-name", &path, Some(&home))
            .unwrap()
            .lutris_bin,
        b.join("other-name")
    );
}

#[test]
fn bad_config_value_is_an_error_not_a_silent_fallback() {
    let t = tempfile::tempdir().unwrap();
    let home = t.path().join("home");
    exe(&home.join(".local/bin/lutris"));
    let err = Launcher::resolve_with("/does/not/exist", OsStr::new(""), Some(&home)).unwrap_err();
    assert!(err.to_string().contains("lutris_bin"), "{err}");
    // a file without the exec bit does not count
    let plain = t.path().join("plain");
    std::fs::write(&plain, "x").unwrap();
    assert!(Launcher::resolve_with(plain.to_str().unwrap(), OsStr::new(""), None).is_err());
}

#[test]
fn relative_path_entries_are_ignored() {
    let t = tempfile::tempdir().unwrap();
    let path = OsStr::new("relative/bin:");
    assert!(
        Launcher::resolve_with("", path, Some(&t.path().join("none"))).is_ok()
            == Path::new("/usr/bin/lutris").exists()
    );
}

#[test]
fn launch_runs_detached_with_clean_env_and_the_right_argument() {
    let t = tempfile::tempdir().unwrap();
    let out = t.path().join("out.txt");
    let script = t.path().join("fake-lutris");
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\n{{ echo \"arg=$1\"; echo \"sid=$(ps -o sid= -p $$ | tr -d ' ') pid=$$\"; env | sort; }} > {}.tmp; mv {}.tmp {}\n",
            out.display(), out.display(), out.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    // SAFETY: no other test in this crate reads these variables
    unsafe {
        std::env::set_var("SLINT_BACKEND", "x");
        std::env::set_var("SDL_LCO_TEST_KEEP", "1");
        std::env::set_var("LCO_LUTRIS_DATA_DIR", "/x");
        std::env::set_var("LCO_TEST_KEEP_ME", "yes"); // scrubbed too (LCO_ prefix)
        std::env::set_var("LGUI_TEST_KEEP_ME", "yes");
    }
    Launcher::new(&script).launch(900001).unwrap();
    for _ in 0..100 {
        if out.exists() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let text = std::fs::read_to_string(&out).expect("fake lutris ran");
    assert!(text.starts_with("arg=lutris:rungameid/900001\n"), "{text}");
    let line2 = text.lines().nth(1).unwrap();
    // new session: sid == pid
    let sid = line2
        .split("sid=")
        .nth(1)
        .unwrap()
        .split(' ')
        .next()
        .unwrap();
    let pid = line2.split("pid=").nth(1).unwrap();
    assert_eq!(sid, pid, "child is a session leader: {line2}");
    for bad in ["SLINT_", "LCO_"] {
        assert!(
            !text.lines().any(|l| l.starts_with(bad)),
            "{bad} leaked:\n{text}"
        );
    }
    assert!(
        text.lines()
            .any(|l| l == format!("{LAUNCH_MARK}={}", mark_value()).as_str()),
        "the launch mark is set to this console's pid and start time"
    );
    assert!(text.lines().any(|l| l.starts_with("LGUI_TEST_KEEP_ME=yes")));
    assert!(text.lines().any(|l| l.starts_with("SDL_LCO_TEST_KEEP=1")));
    assert!(text.lines().any(|l| l.starts_with("PATH=")));
}

#[test]
fn launch_error_for_a_missing_binary() {
    let e = Launcher::new("/does/not/exist/lutris")
        .launch(1)
        .unwrap_err();
    assert!(matches!(e, Error::Launch(_)));
}

// ---- the game's own scope (realrun of 2026-11-26) ----

const UNDER_KDE: &str = "0::/user.slice/user-1000.slice/user@1000.service/app.slice/app-org.lutrisconsole.Console@1a4a.service\n";

/// A `PATH` with an executable `systemd-run` in it, and that file.
fn path_with_systemd_run(t: &Path) -> (OsString, PathBuf) {
    let bin = t.join("bin");
    exe(&bin.join("systemd-run"));
    (
        std::env::join_paths([&bin]).unwrap(),
        bin.join("systemd-run"),
    )
}

#[test]
fn a_scope_needs_the_user_manager_its_socket_and_systemd_run() {
    let t = tempfile::tempdir().unwrap();
    let (path, sr) = path_with_systemd_run(t.path());
    let rt = Path::new("/run/user/1000");
    let socket = |p: &Path| p == Path::new("/run/user/1000/systemd/private");
    let decide = |cg: &str, uid: u32, path: &OsStr, rt: Option<&Path>, off: Option<&str>| {
        scope_for(cg, uid, path, rt, off.map(OsStr::new), &socket)
    };
    // the user's session: the console in KDE's app unit, the private socket, systemd-run
    assert_eq!(
        decide(UNDER_KDE, 1000, &path, Some(rt), None),
        Scope::SystemdRun(sr.clone())
    );
    // a terminal's scope is below the same manager
    let konsole =
        "0::/user.slice/user-1000.slice/user@1000.service/app.slice/app-org.kde.konsole-1.scope\n";
    assert_eq!(
        decide(konsole, 1000, &path, Some(rt), Some("1")),
        Scope::SystemdRun(sr.clone())
    );
    // switched off
    assert_eq!(
        decide(UNDER_KDE, 1000, &path, Some(rt), Some("0")),
        Scope::Plain
    );
    // another user's manager, a system service, no cgroup v2 line
    assert_eq!(decide(UNDER_KDE, 1001, &path, Some(rt), None), Scope::Plain);
    let system = "0::/system.slice/foo.service\n";
    assert_eq!(decide(system, 1000, &path, Some(rt), None), Scope::Plain);
    let v1 = "1:name=systemd:/user.slice/user-1000.slice/user@1000.service/app.slice/x.scope\n";
    assert_eq!(decide(v1, 1000, &path, Some(rt), None), Scope::Plain);
    // the test sandbox: a private runtime folder without the manager's socket
    assert_eq!(
        decide(
            UNDER_KDE,
            1000,
            &path,
            Some(Path::new("/run/lgui/rt")),
            None
        ),
        Scope::Plain
    );
    assert_eq!(decide(UNDER_KDE, 1000, &path, None, None), Scope::Plain);
    // no systemd-run on PATH
    assert_eq!(
        decide(UNDER_KDE, 1000, OsStr::new("/nonexistent"), Some(rt), None),
        Scope::Plain
    );
}

#[test]
fn scope_units_follow_the_desktop_naming_and_never_repeat() {
    let a = scope_unit(900001, 798650, 0x1234);
    assert_eq!(
        a,
        "app-lutrisconsole-net.lutris.Lutris-900001x798650x1234.scope"
    );
    assert_ne!(a, scope_unit(900001, 798650, 0x1235));
    // systemd's unit name rules: at most 255 characters of [A-Za-z0-9:_.\-]
    let long = scope_unit(i64::MAX, u32::MAX, u128::MAX);
    assert!(long.len() <= 255, "{long}");
    assert!(
        long.chars()
            .all(|c| c.is_ascii_alphanumeric() || ":_.-".contains(c)),
        "{long}"
    );
}

#[test]
fn the_command_line_wraps_lutris_in_systemd_run_only_with_a_scope() {
    let plain = Launcher::new("/usr/bin/lutris");
    let (p, a) = plain.command_line(42, "u.scope");
    assert_eq!(p, PathBuf::from("/usr/bin/lutris"));
    assert_eq!(a, vec![OsString::from("lutris:rungameid/42")]);
    let scoped = Launcher {
        lutris_bin: "/home/u/.local/bin/lutris".into(),
        scope: Scope::SystemdRun("/usr/bin/systemd-run".into()),
    };
    let (p, a) = scoped.command_line(42, "app-x-1.scope");
    assert_eq!(p, PathBuf::from("/usr/bin/systemd-run"));
    let a: Vec<&str> = a.iter().map(|s| s.to_str().unwrap()).collect();
    assert_eq!(
        a,
        [
            "--user",
            "--scope",
            "--quiet",
            "--collect",
            "--unit=app-x-1.scope",
            "--description=Lutris game 42 (started by Foyer)",
            "--",
            "/home/u/.local/bin/lutris",
            "lutris:rungameid/42",
        ]
    );
}

/// Polls for `file` (5 s), then reads it.
fn read_when_there(file: &Path) -> String {
    for _ in 0..100 {
        if file.exists() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    std::fs::read_to_string(file).unwrap_or_else(|e| panic!("{}: {e}", file.display()))
}

#[test]
fn a_scoped_launch_runs_lutris_through_systemd_run() {
    let t = tempfile::tempdir().unwrap();
    let args_out = t.path().join("systemd-run.args");
    let lutris_out = t.path().join("lutris.out");
    // a stand-in for systemd-run: records its arguments, then runs what follows `--` in its
    // place (the real one makes the scope first)
    let sr = t.path().join("systemd-run");
    std::fs::write(
        &sr,
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" > {a}.tmp; mv {a}.tmp {a}\nwhile [ \"$1\" != -- ]; do shift; done; shift\nexec \"$@\"\n",
            a = args_out.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&sr, std::fs::Permissions::from_mode(0o755)).unwrap();
    let lutris = t.path().join("fake-lutris");
    std::fs::write(
        &lutris,
        format!(
            "#!/bin/sh\n{{ echo \"arg=$1\"; env | grep '^{LAUNCH_MARK}='; }} > {o}.tmp; mv {o}.tmp {o}\n",
            o = lutris_out.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&lutris, std::fs::Permissions::from_mode(0o755)).unwrap();
    let l = Launcher {
        lutris_bin: lutris.clone(),
        scope: Scope::SystemdRun(sr),
    };
    let (tx, rx) = std::sync::mpsc::channel();
    l.launch_notify(900001, move |code| {
        let _ = tx.send(code);
    })
    .unwrap();
    let args = read_when_there(&args_out);
    let lines: Vec<&str> = args.lines().collect();
    assert_eq!(&lines[..4], ["--user", "--scope", "--quiet", "--collect"]);
    assert!(
        lines[4].starts_with("--unit=app-lutrisconsole-net.lutris.Lutris-900001x"),
        "{args}"
    );
    assert_eq!(
        &lines[6..],
        ["--", lutris.to_str().unwrap(), "lutris:rungameid/900001"]
    );
    let ran = read_when_there(&lutris_out);
    assert!(ran.starts_with("arg=lutris:rungameid/900001\n"), "{ran}");
    assert!(
        ran.contains(&format!("{LAUNCH_MARK}={}", mark_value())),
        "the launch mark reaches Lutris through systemd-run: {ran}"
    );
    assert_eq!(
        rx.recv_timeout(std::time::Duration::from_secs(10)),
        Ok(Some(0)),
        "the reaper reports the exit code of Lutris"
    );
}

/// Live, opt-in (`LCO_LIVE_SCOPE_TEST=1`, outside any test sandbox): the real systemd-run puts a
/// launched "game" in a scope of its own, not in this process's cgroup. It makes one transient
/// scope in the user's manager that ends with the fake game (a few milliseconds).
#[test]
fn live_a_launched_game_leaves_the_console_cgroup() {
    if std::env::var_os("LCO_LIVE_SCOPE_TEST").is_none() {
        eprintln!("skipped: set LCO_LIVE_SCOPE_TEST=1 to run the live scope check");
        return;
    }
    let scope = Scope::detect();
    assert!(
        matches!(scope, Scope::SystemdRun(_)),
        "no user manager reachable here: {scope:?}"
    );
    let t = tempfile::tempdir().unwrap();
    let out = t.path().join("cgroup.txt");
    let lutris = t.path().join("fake-lutris");
    std::fs::write(
        &lutris,
        format!(
            "#!/bin/sh\ncat /proc/self/cgroup > {o}.tmp; mv {o}.tmp {o}\n",
            o = out.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&lutris, std::fs::Permissions::from_mode(0o755)).unwrap();
    Launcher {
        lutris_bin: lutris,
        scope,
    }
    .launch(900001)
    .unwrap();
    let game = read_when_there(&out);
    let mine = std::fs::read_to_string("/proc/self/cgroup").unwrap();
    assert_ne!(
        game.trim(),
        mine.trim(),
        "the game stayed in the console's cgroup"
    );
    assert!(
        game.contains("/app-lutrisconsole-net.lutris.Lutris-900001x"),
        "{game}"
    );
}
