//! Tests on a fixture that `tests/fixture/build_fixture.py` builds for each test (synthetic mode: the
//! games are written by Lutris 0.5.22's own `games_db.add_game` inside `tests/bench/isolate.sh`), in
//! the cargo target's tmp folder (on disk, not the /tmp RAM disk). Before and after each build the
//! real `~/.config/lutris` (from the passwd home) must not appear.
//!
//! * `fixture_marker_present` (spec 4.9): the policy says `Fixture` for the fixture's `data/lutris`.
//! * `core_playtime_unit` (5.5, 10.1): the hours Lutris wrote become hours times 3600 seconds in `play`,
//!   once.
//! * `lutris_scripts_check_the_fixture_before_importing_lutris` (Verification 1, p4-lutris-v1-defects-8):
//!   `lutris_flags.py` and `lutris_reads_console_writes.py` refuse a HOME or XDG folder outside the
//!   fixture before `lutris` is imported (its logger makes `<cache>/lutris/lutris.log` at import).

use lco_core::library::Library;
use lco_core::paths::{ENV_DATA_DIR, LutrisPaths};
use lco_core::policy::{
    self, MARKER, PolicyInput, WritePolicy, discover_paths_with, passwd_home, resolve, resolve_cli,
};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn real_lutris_config() -> PathBuf {
    passwd_home().expect("a passwd home").join(".config/lutris")
}

/// A fresh synthetic fixture under the target's tmp folder (canonical path).
fn build(name: &str) -> PathBuf {
    let fx = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("fixture-built-{name}"));
    let cfg = real_lutris_config();
    let had_cfg = cfg.exists();
    let out = Command::new("python3")
        .arg("-I")
        .arg(repo().join("tests/fixture/build_fixture.py"))
        .arg(&fx)
        .args(["--mode", "synthetic", "--force"])
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("DISPLAY")
        .env_remove("DBUS_SESSION_BUS_ADDRESS")
        .output()
        .expect("python3");
    assert!(
        out.status.success(),
        "build_fixture.py: {}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(cfg.exists(), had_cfg, "{} appeared", cfg.display());
    fx.canonicalize().unwrap()
}

#[test]
fn fixture_marker_present() {
    let fx = build("marker");
    let root = fx.join("data/lutris");
    let home = passwd_home();
    // the app's table, as the e2e harness runs it: test mode, LCO_LUTRIS_DATA_DIR=$FX/data/lutris
    let input = PolicyInput {
        test_mode: true,
        data_dir_var: Some(root.clone()),
        loaded_real: false,
        sandbox_marker: true,
        passwd_home: home.clone(),
    };
    let WritePolicy::Fixture(f) = resolve(&input) else {
        panic!("not Fixture: {:?}", resolve(&input));
    };
    assert_eq!(
        (f.root.as_path(), f.marker.dir.as_path()),
        (root.as_path(), fx.as_path())
    );
    assert!(
        !f.marker.copy,
        "build_fixture.py's marker is not a copy marker"
    );
    let pga = root.join("pga.db");
    let p = WritePolicy::Fixture(f);
    assert!(p.check_game(&pga, 900_001).is_ok());
    assert!(p.check_game(&pga, 42).is_err(), "only fixture ids");
    // the command line and the one folder resolver agree
    assert!(matches!(
        resolve_cli(true, &root, Some(&root), home.as_deref(), false),
        WritePolicy::Fixture(_)
    ));
    let var: OsString = root.clone().into();
    let fxh: OsString = fx.join("home").into();
    let env = |k: &str| match k {
        ENV_DATA_DIR => Some(var.clone()),
        "HOME" => Some(fxh.clone()),
        _ => None,
    };
    let paths = discover_paths_with(true, &env, home.as_deref()).unwrap();
    assert_eq!(paths.pga_path, pga);
    // the helper's own lookup (helper/lco_helper/places.py) finds the same folder
    let code = "import importlib.util, sys\n\
                spec = importlib.util.spec_from_file_location('places', sys.argv[1])\n\
                m = importlib.util.module_from_spec(spec)\n\
                spec.loader.exec_module(m)\n\
                print(m.find_marker(sys.argv[2]))";
    let out = Command::new("python3")
        .args(["-I", "-c", code])
        .arg(repo().join("helper/lco_helper/places.py"))
        .arg(&root)
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).trim(),
        format!("('{}', False)", fx.display())
    );
    // without the marker every one of them says no
    std::fs::remove_file(fx.join(MARKER)).unwrap();
    assert!(resolve(&input).is_off());
    assert!(resolve_cli(true, &root, Some(&root), home.as_deref(), false).is_off());
    assert!(discover_paths_with(true, &env, home.as_deref()).is_err());
    assert!(policy::find_marker(&root).is_none());
}

#[test]
fn core_playtime_unit() {
    use lco_state::identity::{LUTRIS, LutrisFingerprint, SourceRow, lutris_fingerprint, scan};
    let fx = build("playtime");
    let paths = LutrisPaths::for_data_dir(fx.join("data/lutris"));
    let lib = Library::load(&paths).unwrap();
    // what Lutris wrote: games.playtime is hours (L/game.py:900 adds timer.duration / 3600)
    let con = rusqlite::Connection::open_with_flags(
        &paths.pga_path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap();
    let hours: f64 = con
        .query_row("SELECT playtime FROM games WHERE id = 900002", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(hours, 12.25, "the fixture's Alpha Strike");
    assert_eq!(lib.by_id(900_002).unwrap().playtime_hours, hours);
    // the console's path: the identity scan, then h3's baseline at each library load (twice here)
    let db = lco_state::StateDb::open_memory().unwrap();
    let rows: Vec<SourceRow> = lib
        .games()
        .iter()
        .map(|g| SourceRow {
            source_id: g.id.to_string(),
            fingerprint: lutris_fingerprint(&LutrisFingerprint {
                configpath: &g.configpath,
                service: &g.service,
                service_id: &g.service_id,
                slug: &g.slug,
                runner: &g.runner,
            }),
            slug: g.slug.clone(),
            name: g.name.clone(),
            detail: g.configpath.clone(),
            uninstalled: !g.installed,
        })
        .collect();
    let plan = scan(&db, LUTRIS, &rows, true, 1_795_210_000).unwrap();
    for load in 0..2 {
        for g in lib.games() {
            db.set_lutris_baseline(
                &plan.keys[&g.id.to_string()],
                g.playtime_hours,
                g.lastplayed,
                1_795_210_000 + load,
            )
            .unwrap();
        }
    }
    let key = &plan.keys["900002"];
    let p = db.play_of(key).unwrap().unwrap();
    assert_eq!(
        p.total_seconds,
        Some(44_100),
        "12.25 h is 44100 s, not hours and not twice"
    );
    assert_eq!(p.source.as_deref(), Some("lutris"));
    let n: i64 = db
        .conn
        .query_row(
            "SELECT COUNT(*) FROM play WHERE game_key = ?1",
            [key],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(n, 1, "one play row");
    // every fixture game: hours times 3600, and unknown (never 0) for one Lutris never recorded
    for g in lib.games() {
        let total = db
            .play_of(&plan.keys[&g.id.to_string()])
            .unwrap()
            .unwrap()
            .total_seconds;
        let want = if g.playtime_hours == 0.0 && g.lastplayed.is_none() {
            None
        } else {
            Some((g.playtime_hours * 3600.0).round() as i64)
        };
        assert_eq!(total, want, "game {} ({} h)", g.id, g.playtime_hours);
    }
    assert_eq!(
        db.play_of(&plan.keys["900004"])
            .unwrap()
            .unwrap()
            .total_seconds,
        None,
        "never played: unknown"
    );
}

#[test]
fn lutris_scripts_check_the_fixture_before_importing_lutris() {
    let fx = build("guards");
    let tests = repo().join("crates/lco-core/tests");
    // inside the sandbox (its /tmp is private): a run with one folder outside the fixture must exit 3
    // before Lutris's logger makes <cache>/lutris; a run inside the fixture works
    let run = |script: &str, var: &str, args: &str| -> (String, String) {
        let body = format!(
            "{var} /usr/bin/python3 -I {} {} {args} >/dev/null 2>/tmp/err; echo \"rc=$?\"; \
             if [ -e /tmp/lco-elsewhere-cache/lutris ] || [ -e /tmp/lco-elsewhere/.cache/lutris ]; then echo made; else echo none; fi; \
             cat /tmp/err",
            tests.join(script).display(),
            fx.display()
        );
        let out = Command::new(repo().join("tests/bench/isolate.sh"))
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("DISPLAY")
            .env_remove("DBUS_SESSION_BUS_ADDRESS")
            .arg(&fx)
            .args(["clean", "--", "/bin/sh", "-c", &body])
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "isolate.sh: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        let mut lines = text.lines();
        let head = format!(
            "{} {}",
            lines.next().unwrap_or(""),
            lines.next().unwrap_or("")
        );
        (head, lines.collect::<Vec<_>>().join("\n"))
    };
    for (script, args) in [
        ("lutris_flags.py", "read 900001"),
        ("lutris_reads_console_writes.py", "dump"),
    ] {
        let (head, err) = run(script, "XDG_CACHE_HOME=/tmp/lco-elsewhere-cache", args);
        assert_eq!(head, "rc=3 none", "{script}, XDG_CACHE_HOME outside: {err}");
        assert!(
            err.contains("XDG_CACHE_HOME=/tmp/lco-elsewhere-cache"),
            "{script}: {err}"
        );
        let (head, err) = run(script, "HOME=/tmp/lco-elsewhere", args);
        assert_eq!(head, "rc=3 none", "{script}, HOME outside: {err}");
        let (head, err) = run(script, "XDG_DATA_DIRS=/usr/share", args);
        assert_eq!(head, "rc=3 none", "{script}, XDG_DATA_DIRS: {err}");
        let (head, err) = run(script, "", args);
        assert_eq!(head, "rc=0 none", "{script} inside the fixture: {err}");
    }
}
