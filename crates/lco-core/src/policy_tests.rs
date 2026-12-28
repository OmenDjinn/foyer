use super::*;

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

/// A temporary tree with the `build_fixture.py` layout: `<fx>/.lco-fixture`, `<fx>/data/lutris/pga.db`,
/// and a fake passwd home that is not above it.
struct Tree {
    _t: tempfile::TempDir,
    fx: PathBuf,
    root: PathBuf,
    home: PathBuf,
}

fn tree(marker: Option<&str>) -> Tree {
    let t = tempfile::tempdir().unwrap();
    let base = t.path().canonicalize().unwrap();
    let fx = base.join("fx");
    let root = fx.join("data/lutris");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("pga.db"), b"").unwrap();
    if let Some(m) = marker {
        std::fs::write(fx.join(MARKER), m).unwrap();
    }
    let home = base.join("home/user");
    std::fs::create_dir_all(&home).unwrap();
    Tree {
        _t: t,
        fx,
        root,
        home,
    }
}

const FIXTURE_LINE: &str =
    "made by tests/fixture/build_fixture.py; --force may delete this folder\n";

fn input(test_mode: bool, var: Option<&Path>, home: &Path) -> PolicyInput {
    PolicyInput {
        test_mode,
        data_dir_var: var.map(Path::to_path_buf),
        loaded_real: true,
        sandbox_marker: false,
        passwd_home: Some(home.to_path_buf()),
    }
}

#[test]
fn core_policy_marker_ancestor() {
    // the build_fixture.py layout: the marker two levels above the root
    let t = tree(Some(FIXTURE_LINE));
    let m = find_marker_with(&t.root, Some(&t.home)).expect("marker above the root");
    assert_eq!(m.dir, t.fx);
    assert!(!m.copy);
    assert!(matches!(
        resolve(&input(true, Some(&t.root), &t.home)),
        WritePolicy::Fixture(_)
    ));
    // the marker in the root itself (the L0 safety copy)
    let c = tree(None);
    std::fs::write(c.root.join(MARKER), "mode=copy keep=1\n").unwrap();
    let m = find_marker_with(&c.root, Some(&c.home)).unwrap();
    assert_eq!(m.dir, c.root);
    assert!(m.copy);
    assert!(matches!(
        resolve(&input(true, Some(&c.root), &c.home)),
        WritePolicy::Fixture(_)
    ));
    // no marker
    let n = tree(None);
    assert_eq!(find_marker_with(&n.root, Some(&n.home)), None);
    assert!(resolve(&input(true, Some(&n.root), &n.home)).is_off());
    // a marker in the passwd home, and one above it: never seen
    let h = tree(None);
    let in_home = h.home.join("fx/data/lutris");
    std::fs::create_dir_all(&in_home).unwrap();
    std::fs::write(h.home.join(MARKER), FIXTURE_LINE).unwrap();
    assert_eq!(find_marker_with(&in_home, Some(&h.home)), None);
    let above = h.home.parent().unwrap().join(MARKER);
    std::fs::write(&above, FIXTURE_LINE).unwrap();
    assert_eq!(find_marker_with(&in_home, Some(&h.home)), None);
    assert!(resolve(&input(true, Some(&in_home), &h.home)).is_off());
    // a link named .lco-fixture is not a marker
    let l = tree(None);
    let target = l.fx.join("real-marker");
    std::fs::write(&target, FIXTURE_LINE).unwrap();
    std::os::unix::fs::symlink(&target, l.fx.join(MARKER)).unwrap();
    assert_eq!(find_marker_with(&l.root, Some(&l.home)), None);
}

#[test]
fn core_policy_missing_var_is_off() {
    let t = tree(Some(FIXTURE_LINE));
    // test mode, no variable: Off, never Real
    let p = resolve(&input(true, None, &t.home));
    assert!(p.is_off(), "{p:?}");
    // a variable that names a missing folder: Off
    let p = resolve(&input(true, Some(&t.fx.join("missing")), &t.home));
    assert!(p.is_off(), "{p:?}");
    // an empty variable is no variable (from_env filters it; resolve sees None)
    assert!(
        resolve(&PolicyInput {
            data_dir_var: None,
            ..input(true, None, &t.home)
        })
        .is_off()
    );
    // no passwd home known and no variable: still Off
    assert!(
        resolve(&PolicyInput {
            passwd_home: None,
            ..input(true, None, &t.home)
        })
        .is_off()
    );
}

#[test]
fn core_policy_marker_required() {
    let t = tree(None);
    let p = resolve(&input(true, Some(&t.root), &t.home));
    assert!(p.is_off(), "no marker: {p:?}");
    assert!(p.check_db(&t.root.join("pga.db")).is_err());
    assert!(matches!(
        p.check_game(&t.root.join("pga.db"), 900_001),
        Err(Error::NotWritten(_))
    ));
    std::fs::write(t.fx.join(MARKER), FIXTURE_LINE).unwrap();
    let p = resolve(&input(true, Some(&t.root), &t.home));
    let WritePolicy::Fixture(f) = &p else {
        panic!("marker present: {p:?}")
    };
    assert_eq!(f.root, t.root);
    // writes: fixture games only, and only inside the root
    let pga = t.root.join("pga.db");
    assert!(p.check_game(&pga, 900_001).is_ok());
    assert!(p.check_game(&pga, FIXTURE_ID_MIN).is_ok());
    assert!(p.check_game(&pga, 42).is_err());
    let outside = t.fx.join("other.db");
    std::fs::write(&outside, b"").unwrap();
    assert!(p.check_db(&outside).is_err());
    assert!(p.check_db(&t.fx.join("missing.db")).is_err());
}

#[test]
fn core_policy_real_only_when_loaded() {
    let t = tree(Some(FIXTURE_LINE));
    // (test mode, loaded real, sandbox marker, variable) -> Real?
    let cases = [
        (false, true, false, false, true),
        (false, true, false, true, true), // the variable is ignored outside test mode
        (false, false, false, false, false), // demo fallback
        (false, true, true, false, false), // a sandbox marker never gives Real
        (true, true, false, false, false),
        (true, true, false, true, false), // Fixture, not Real
        (true, false, false, true, false),
    ];
    for (test_mode, loaded_real, sandbox, var, want_real) in cases {
        let p = resolve(&PolicyInput {
            test_mode,
            data_dir_var: var.then(|| t.root.clone()),
            loaded_real,
            sandbox_marker: sandbox,
            passwd_home: Some(t.home.clone()),
        });
        assert_eq!(
            p == WritePolicy::Real,
            want_real,
            "test={test_mode} loaded={loaded_real} sandbox={sandbox} var={var}: {p:?}"
        );
        if !want_real && !test_mode {
            assert!(p.is_off(), "outside test mode not Real is Off: {p:?}");
        }
    }
    assert!(
        WritePolicy::Real
            .check_game(Path::new("/x/pga.db"), 1)
            .is_ok()
    );
}

#[test]
fn core_policy_data_dir_ignored_outside_test_mode() {
    let t = tree(Some(FIXTURE_LINE));
    // the variable points at a marked fixture, but there is no test mode: never Fixture
    let p = resolve(&input(false, Some(&t.root), &t.home));
    assert_eq!(p, WritePolicy::Real);
    let p = resolve(&PolicyInput {
        loaded_real: false,
        ..input(false, Some(&t.root), &t.home)
    });
    assert!(p.is_off(), "{p:?}");
    // the command line: the variable does not redirect a non-test run either
    let p = resolve_cli(false, &t.root, Some(&t.root), Some(&t.home), true);
    assert!(p.is_off(), "{p:?}");
    // the folder (Verification 1, p4-lutris-v1-spec-4): outside test mode the variable is ignored
    // and the root is the default one, the folder Lutris itself uses
    let data_home = t.home.join(".local/share");
    let var = t.root.clone().into_os_string();
    let home = t.home.clone().into_os_string();
    let env = |k: &str| match k {
        "HOME" => Some(home.clone()),
        ENV_DATA_DIR => Some(var.clone()),
        _ => None,
    };
    let p = discover_paths_with(false, &env, Some(&t.home)).unwrap();
    assert_eq!(p.data_dir, data_home.join("lutris"), "the default root");
    assert_eq!(p.pga_path, data_home.join("lutris/pga.db"));
    assert_eq!(
        p,
        LutrisPaths::discover_with(&|k| (k == "HOME").then(|| home.clone()))
    );
    // and so is the backup folder (Verification 2, p4-lutris-v2-spec-1): the console's own, never one
    // inside the Lutris folder, by the policy and by `backup_dir_for` with the variable still set
    use crate::categories::{backup_dir, backup_dir_for_with};
    assert_eq!(WritePolicy::Real.backup_dir(), backup_dir());
    assert_eq!(WritePolicy::Off("x".into()).backup_dir(), backup_dir());
    let bk = backup_dir_for_with(&p, Some(&var), Some(&t.home));
    assert_eq!(bk, backup_dir());
    assert!(!bk.starts_with(&p.data_dir), "{}", bk.display());
    // in test mode the same variable is the root
    let p = discover_paths_with(true, &env, Some(&t.home)).unwrap();
    assert_eq!(p.data_dir, t.root);
    // and a test world keeps its backups beside its fixture database
    let fx = resolve(&input(true, Some(&t.root), &t.home));
    assert_eq!(fx.backup_dir(), t.root.join("backups"));
    assert_eq!(
        backup_dir_for_with(&p, Some(&var), Some(&t.home)),
        t.root.join("backups")
    );
    // in test mode a run never falls back to the default folder: no variable, or no marker, fails
    let none = |k: &str| (k == "HOME").then(|| home.clone());
    let e = discover_paths_with(true, &none, Some(&t.home)).unwrap_err();
    assert!(e.to_string().contains(ENV_DATA_DIR), "{e}");
    let bare = tree(None);
    let bare_var = bare.root.clone().into_os_string();
    let unmarked = |k: &str| match k {
        "HOME" => Some(home.clone()),
        ENV_DATA_DIR => Some(bare_var.clone()),
        _ => None,
    };
    let e = discover_paths_with(true, &unmarked, Some(&bare.home)).unwrap_err();
    assert!(e.to_string().contains(MARKER), "{e}");
    // the cfg(test) half: this crate's own tests resolve like test mode even when they say false
    if std::env::var_os(ENV_DATA_DIR).is_none() {
        assert!(discover_paths(false).is_err());
    }
}

#[test]
fn core_policy_copy_marker_all_ids() {
    let t = tree(Some("mode=copy keep=1\n"));
    let p = resolve(&input(true, Some(&t.root), &t.home));
    let pga = t.root.join("pga.db");
    assert!(p.check_game(&pga, 42).is_ok(), "{p:?}");
    assert!(p.check_game(&pga, 900_001).is_ok());
    // the build_fixture.py marker (no mode=copy) keeps the id rule
    let f = tree(Some(FIXTURE_LINE));
    let p = resolve(&input(true, Some(&f.root), &f.home));
    assert!(p.check_game(&f.root.join("pga.db"), 42).is_err());
    // "mode=copy" must be a word of its own
    let w = tree(Some("mode=copyish\n"));
    let p = resolve(&input(true, Some(&w.root), &w.home));
    assert!(p.check_game(&w.root.join("pga.db"), 42).is_err());
}

#[test]
fn core_policy_fixture_home_allowed() {
    // a fixture HOME with its Lutris folder at <fixture HOME>/.local/share/lutris, the marker at
    // the fixture top: allowed while the passwd home is elsewhere
    let t = tree(Some(FIXTURE_LINE));
    let fx_home = t.fx.join("home");
    let root = fx_home.join(".local/share/lutris");
    std::fs::create_dir_all(&root).unwrap();
    assert!(matches!(
        resolve(&input(true, Some(&root), &t.home)),
        WritePolicy::Fixture(_)
    ));
    // the same root when the passwd home is that fixture HOME: it is the real folder, refused
    let p = resolve(&input(true, Some(&root), &fx_home));
    assert!(p.is_off(), "{p:?}");
    // and anything under the real folder too
    let sub = root.join("games");
    std::fs::create_dir_all(&sub).unwrap();
    assert!(resolve(&input(true, Some(&sub), &fx_home)).is_off());
    // a marker put inside the real folder itself does not make it a fixture
    std::fs::write(root.join(MARKER), "mode=copy\n").unwrap();
    assert!(find_marker_with(&root, Some(&fx_home)).is_some());
    let p = resolve(&input(true, Some(&root), &fx_home));
    assert!(p.is_off(), "{p:?}");
}

#[test]
fn core_policy_testmode_predicate() {
    // the table of 4.9: the environment half is lco_desktop's (one definition), the arguments half ours
    let env = |pairs: &'static [(&'static str, &'static str)]| {
        move |k: &str| {
            pairs
                .iter()
                .find(|(n, _)| *n == k)
                .map(|(_, v)| v.to_string())
        }
    };
    let none: &[(&str, &str)] = &[];
    type Env = &'static [(&'static str, &'static str)];
    let cases: [(Vec<String>, Env, bool); 9] = [
        // the removed flags decide nothing any more: only `--test-mode` and the environment do
        (s(&["--script", "steps.txt"]), none, false),
        (s(&["--fake"]), none, false),
        (s(&["--test-mode"]), none, true),
        (s(&["--windowed", "--test-mode"]), none, true),
        (s(&[]), &[("LCO_TEST_MODE", "1")], true),
        (s(&[]), none, false),
        (s(&["--windowed", "--theme-dev"]), none, false),
        (s(&[]), &[("LCO_TEST_MODE", "0")], false),
        (s(&[]), &[("LGUI_FIXTURE", "/x/fx")], true),
    ];
    for (args, pairs, want) in cases {
        let e = env(pairs);
        let env_test = lco_desktop::fakes_required_with(&e);
        assert_eq!(is_test_mode(&args, env_test), want, "{args:?} {pairs:?}");
    }
}

#[test]
fn core_policy_cli_real_needs_lutris_tables() {
    let t = tree(Some(FIXTURE_LINE));
    // a passwd home whose Lutris folder exists
    let lutris = t.home.join(".local/share/lutris");
    std::fs::create_dir_all(&lutris).unwrap();
    assert_eq!(
        resolve_cli(false, &lutris, None, Some(&t.home), true),
        WritePolicy::Real
    );
    assert!(resolve_cli(false, &lutris, None, Some(&t.home), false).is_off());
    // another folder (a HOME override) is not Real
    assert!(resolve_cli(false, &t.root, None, Some(&t.home), true).is_off());
    // test mode is never Real: Fixture by the marker, or Off
    assert!(matches!(
        resolve_cli(true, &lutris, Some(&t.root), Some(&t.home), true),
        WritePolicy::Fixture(_)
    ));
    assert!(resolve_cli(true, &lutris, None, Some(&t.home), true).is_off());
    assert!(resolve_cli(true, &lutris, Some(&lutris), Some(&t.home), true).is_off());
    // the table check itself
    let pga = lutris.join("pga.db");
    assert!(!pga_has_lutris_tables(&pga), "missing file");
    assert!(!pga.exists(), "the check never creates the file");
    let c = rusqlite::Connection::open(&pga).unwrap();
    c.execute_batch("CREATE TABLE games (id INTEGER PRIMARY KEY);")
        .unwrap();
    assert!(!pga_has_lutris_tables(&pga), "one table");
    c.execute_batch("CREATE TABLE categories (id INTEGER PRIMARY KEY, name TEXT UNIQUE);")
        .unwrap();
    drop(c);
    assert!(pga_has_lutris_tables(&pga));
}

/// Spec 11 L0 (review 1, safety-11e; review 3, safety-9): with `LCO_LIVE_GAME_ID` set the console
/// saves Properties for that game only, and for no game with `none`; unset changes nothing.
#[test]
fn core_policy_live_game_guard() {
    let root = Path::new("/any/lutris");
    let real = WritePolicy::Real;
    // the parse of the variable
    assert_eq!(LiveGuard::parse(None), LiveGuard::Unset);
    assert_eq!(LiveGuard::parse(Some("none")), LiveGuard::NoGame);
    assert_eq!(LiveGuard::parse(Some("7")), LiveGuard::Game(7));
    for bad in ["", "abc", "7x", "+7", "-7", "0", "None", " 7"] {
        assert_eq!(
            LiveGuard::parse(Some(bad)),
            LiveGuard::Invalid(bad.to_string()),
            "{bad:?}"
        );
    }
    // unset: an ordinary run, every game
    for id in [1, 7, 900001] {
        assert!(real.check_yml_save(root, id, &LiveGuard::Unset).is_ok());
    }
    // one game named: that game only
    let seven = LiveGuard::Game(7);
    assert!(real.check_yml_save(root, 7, &seven).is_ok());
    let e = real.check_yml_save(root, 8, &seven).unwrap_err();
    assert!(
        matches!(&e, Error::NotWritten(m) if m.contains("LCO_LIVE_GAME_ID=7") && m.contains("game 8")),
        "{e}"
    );
    // none and a bad value: no game at all, and the reason says so
    for g in [LiveGuard::NoGame, LiveGuard::Invalid("x".into())] {
        for id in [1, 7, 900001] {
            let e = real.check_yml_save(root, id, &g).unwrap_err();
            assert!(
                matches!(&e, Error::NotWritten(m) if m.starts_with("live round: ")),
                "{e}"
            );
        }
    }
    // the guard applies under Fixture too, after the fixture rules
    let t = tree(Some("mode=copy"));
    let fixture = resolve(&input(true, Some(&t.root), &t.home));
    assert!(matches!(fixture, WritePolicy::Fixture(_)));
    assert!(fixture.check_yml_save(&t.root, 7, &seven).is_ok());
    assert!(fixture.check_yml_save(&t.root, 8, &seven).is_err());
    // and never opens a door the policy keeps shut
    let off = WritePolicy::Off("demo".into());
    assert!(off.check_yml_save(root, 7, &seven).is_err());
    assert!(off.check_yml_save(root, 7, &LiveGuard::Unset).is_err());
}

#[test]
fn state_db_arg_only_under_fixture_and_a_marked_folder() {
    let t = tree(Some(FIXTURE_LINE));
    let fixture = resolve(&input(true, Some(&t.root), &t.home));
    let in_fx = t.fx.join("scratch/state.db");
    std::fs::create_dir_all(in_fx.parent().unwrap()).unwrap();
    assert_eq!(
        state_db_arg_allowed(&fixture, &in_fx, Some(&t.home)),
        Ok(in_fx.clone())
    );
    let other = tree(None);
    let outside = other.fx.join("state.db");
    std::fs::create_dir_all(&other.fx).unwrap();
    assert!(state_db_arg_allowed(&fixture, &outside, Some(&t.home)).is_err());
    assert!(state_db_arg_allowed(&WritePolicy::Real, &in_fx, Some(&t.home)).is_err());
    assert!(state_db_arg_allowed(&WritePolicy::Off("x".into()), &in_fx, Some(&t.home)).is_err());
}
