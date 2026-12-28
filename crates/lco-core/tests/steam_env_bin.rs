//! The `lco-steam-env` binary end to end: a fake home with Lutris files, the wrapper in front of
//! `/usr/bin/env`, and what the "game" got.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

const BIN: &str = env!("CARGO_BIN_EXE_lco-steam-env");

static FOLDER: AtomicU32 = AtomicU32::new(0);

/// A fake home that is removed when the test ends (also when it fails).
struct Home(PathBuf);

impl std::ops::Deref for Home {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A folder of its own for one test: tag, pid and a counter.
fn own_dir(tag: &str) -> PathBuf {
    let n = FOLDER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "lco-steam-env-bin-{tag}-{}-{n}",
        std::process::id()
    ))
}

fn home(tag: &str) -> Home {
    let h = own_dir(tag);
    let _ = std::fs::remove_dir_all(&h);
    let lutris = h.join(".local/share/lutris");
    std::fs::create_dir_all(lutris.join("games")).unwrap();
    std::fs::create_dir_all(lutris.join("runners")).unwrap();
    std::fs::create_dir_all(h.join("run")).unwrap();
    let db = rusqlite::Connection::open(lutris.join("pga.db")).unwrap();
    db.execute_batch(
        "CREATE TABLE games (id INTEGER PRIMARY KEY, runner TEXT, configpath TEXT, service_id TEXT,
         installed INTEGER, lastplayed INTEGER);
         INSERT INTO games (runner, configpath, service_id, installed, lastplayed)
           VALUES ('steam', 'steam-7-1', '7', 1, 1), ('steam', 'steam-8-1', '8', 1, 0);",
    )
    .unwrap();
    std::fs::write(
        lutris.join("system.yml"),
        "system:\n  env:\n    DXVK_HDR: '1'\n    PROTON_ENABLE_WAYLAND: '1'\n    VALUE_WITH_SPACES: a b 'c' \"d\"\n",
    )
    .unwrap();
    std::fs::write(
        lutris.join("runners/steam.yml"),
        "system:\n  env:\n    PROTON_ENABLE_WAYLAND: ''\n",
    )
    .unwrap();
    std::fs::write(
        lutris.join("games/steam-7-1.yml"),
        "game:\n  appid: '7'\nsystem:\n  env:\n    PRESENTMON_FPS_CAP: '60'\n",
    )
    .unwrap();
    std::fs::write(
        lutris.join("games/steam-8-1.yml"),
        "game:\n  appid: '8'\nsystem:\n  env:\n    ONLY_EIGHT: '1'\n",
    )
    .unwrap();
    Home(h)
}

fn run(h: &Path, leak: bool, args: &[&str]) -> std::process::Output {
    let leaked: &[(&str, &str)] = &[
        ("LUTRIS_GAME_UUID", "uuid-of-8"),
        ("ONLY_EIGHT", "1"),
        ("GAME_NAME", "Eight"),
    ];
    run_in(h, if leak { leaked } else { &[] }, args)
}

/// The wrapper with `steam` in the environment Steam gives it.
fn run_in(h: &Path, steam: &[(&str, &str)], args: &[&str]) -> std::process::Output {
    let mut c = Command::new(BIN);
    c.args(args)
        .env_clear()
        .env("HOME", h)
        .env("PATH", "/usr/bin:/bin")
        .env("XDG_RUNTIME_DIR", h.join("run"))
        // a test run's data folder must never be followed by the real wrapper
        .env("LCO_LUTRIS_DATA_DIR", "/nonexistent")
        .envs(steam.iter().copied());
    c.output().unwrap()
}

fn vars(out: &std::process::Output) -> Vec<String> {
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::to_string)
        .collect()
}

#[test]
fn the_game_gets_its_variables_and_its_own_options_win() {
    let h = home("plain");
    let out = run(
        &h,
        false,
        &["--appid=7", "PROTON_ENABLE_WAYLAND=1", "/usr/bin/env"],
    );
    assert!(out.status.success(), "{out:?}");
    let v = vars(&out);
    assert!(v.contains(&"DXVK_HDR=1".to_string()), "{v:?}");
    assert!(v.contains(&"PRESENTMON_FPS_CAP=60".to_string()), "{v:?}");
    assert!(
        v.contains(&"VALUE_WITH_SPACES=a b 'c' \"d\"".to_string()),
        "{v:?}"
    );
    // the game's own Steam launch option beats the Steam runner's empty value
    assert!(v.contains(&"PROTON_ENABLE_WAYLAND=1".to_string()), "{v:?}");
    assert!(!v.iter().any(|l| l.starts_with("ONLY_EIGHT=")), "{v:?}");
    let log = std::fs::read_to_string(h.join("run/lutris-console/steam/launcher.log")).unwrap();
    assert!(log.contains("appid=7 game=steam-7-1"), "{log}");
    assert!(!log.contains("a b 'c'"), "values are never logged: {log}");
}

#[test]
fn a_leaked_steam_is_cleaned_for_the_game() {
    let h = home("leak");
    let out = run(&h, true, &["--appid=7", "/usr/bin/env"]);
    assert!(out.status.success(), "{out:?}");
    let v = vars(&out);
    for gone in ["LUTRIS_GAME_UUID=", "ONLY_EIGHT=", "GAME_NAME="] {
        assert!(!v.iter().any(|l| l.starts_with(gone)), "{gone} {v:?}");
    }
    assert!(v.contains(&"PRESENTMON_FPS_CAP=60".to_string()), "{v:?}");
    assert!(v.contains(&"PROTON_ENABLE_WAYLAND=".to_string()), "{v:?}");
}

#[test]
fn a_game_of_a_lean_steam_starts_without_its_setting() {
    use lco_core::steam_env::LEAN;
    let h = home("lean");
    let of = |out: std::process::Output| -> Vec<String> {
        assert!(out.status.success(), "{out:?}");
        let mut v = vars(&out);
        v.retain(|l| l.starts_with("GLIBC_TUNABLES="));
        v
    };
    assert!(of(run_in(&h, &[LEAN], &["--appid=7", "/usr/bin/env"])).is_empty());
    let log = std::fs::read_to_string(h.join("run/lutris-console/steam/launcher.log")).unwrap();
    assert!(log.trim_end().ends_with("lean: not for the game"), "{log}");
    // what the session or the game's own launch options say stays
    let own = "GLIBC_TUNABLES=glibc.malloc.perturb=1";
    let session = [("GLIBC_TUNABLES", "glibc.malloc.perturb=1")];
    assert_eq!(
        of(run_in(&h, &session, &["--appid=7", "/usr/bin/env"])),
        [own]
    );
    assert_eq!(
        of(run_in(&h, &[LEAN], &["--appid=7", own, "/usr/bin/env"])),
        [own]
    );
}

/// A variable the system refuses (it is too long) makes the wrapper start the game with what Steam gave it: without the
/// lean setting then too, and with a value of the session's own.
#[test]
fn a_second_start_leaves_out_only_the_lean_setting() {
    use lco_core::steam_env::LEAN;
    let h = home("refused");
    let long = "x".repeat(200_000);
    std::fs::write(
        h.join(".local/share/lutris/games/steam-7-1.yml"),
        format!("game:\n  appid: '7'\nsystem:\n  env:\n    LONG: '{long}'\n"),
    )
    .unwrap();
    let of = |steam: &[(&str, &str)]| -> Vec<String> {
        let out = run_in(&h, steam, &["--appid=7", "/usr/bin/env"]);
        assert!(out.status.success(), "{out:?}");
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(said.contains("starting without"), "{said}");
        let mut v = vars(&out);
        v.retain(|l| l.starts_with("GLIBC_TUNABLES="));
        v
    };
    assert!(of(&[LEAN]).is_empty());
    let own = ("GLIBC_TUNABLES", "glibc.malloc.perturb=1");
    assert_eq!(of(&[own]), ["GLIBC_TUNABLES=glibc.malloc.perturb=1"]);
}

/// The console starts Steam lean only with a wrapper that holds the setting's value: this one does, in one piece.
#[test]
fn the_program_holds_the_value_the_console_looks_for() {
    let program = std::fs::read(BIN).unwrap();
    let value = regex::bytes::Regex::new(&regex::escape(lco_core::steam_env::LEAN.1)).unwrap();
    assert!(value.is_match(&program));
}

#[test]
fn the_appid_comes_from_the_reaper_when_not_given() {
    let h = home("reaper");
    // the reaper's words are the command's arguments here; `true` ignores them
    let out = run(&h, false, &["/usr/bin/true", "SteamLaunch", "AppId=8"]);
    assert!(out.status.success(), "{out:?}");
    let log = std::fs::read_to_string(h.join("run/lutris-console/steam/launcher.log")).unwrap();
    assert!(log.contains("appid=8 game=steam-8-1"), "{log}");
}

#[test]
fn a_missing_program_is_exit_127_and_no_command_too() {
    let h = home("missing");
    let out = run(&h, false, &["--appid=7", "/nonexistent/game"]);
    assert_eq!(out.status.code(), Some(127));
    let out = run(&h, false, &["--appid=7"]);
    assert_eq!(out.status.code(), Some(127), "no command at all");
}

#[test]
fn a_command_that_is_not_executable_is_exit_126() {
    use std::os::unix::fs::PermissionsExt;
    let h = home("noexec");
    let file = h.join("not-a-program");
    std::fs::write(&file, "#!/bin/sh\n").unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).unwrap();
    let out = run(&h, false, &["--appid=7", file.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(126), "{out:?}");
}

#[test]
fn without_any_lutris_files_the_game_still_starts() {
    let h = Home(own_dir("empty"));
    std::fs::create_dir_all(h.join("run")).unwrap();
    let out = run(&h, false, &["--appid=7", "/usr/bin/true"]);
    assert!(out.status.success(), "{out:?}");
}
