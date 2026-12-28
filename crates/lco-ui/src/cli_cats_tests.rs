use super::*;

fn a(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

#[test]
fn the_four_entries_are_recognised() {
    assert_eq!(entry_of(&a(&["cats", "restore", "x"])), Some(Entry::Cats));
    assert_eq!(entry_of(&a(&["cats"])), Some(Entry::Cats));
    assert_eq!(entry_of(&a(&["--check-helper"])), Some(Entry::CheckHelper));
    assert_eq!(
        entry_of(&a(&["--identity-probe", "pga.db", "--state-db", "s.db"])),
        Some(Entry::IdentityProbe)
    );
    assert_eq!(entry_of(&a(&["--helper-path"])), Some(Entry::HelperPath));
    // a flag after another argument still counts, like --version
    assert_eq!(
        entry_of(&a(&["--windowed", "--helper-path"])),
        Some(Entry::HelperPath)
    );
}

#[test]
fn ordinary_starts_are_not_entries() {
    for args in [
        a(&[]),
        a(&["--windowed"]),
        a(&["--test-mode", "--windowed"]),
        // `cats` is a subcommand only in the first place
        a(&["--windowed", "cats"]),
    ] {
        assert_eq!(entry_of(&args), None, "{args:?}");
        assert_eq!(dispatch(&args), None, "{args:?}");
    }
}

#[test]
fn cats_and_the_probe_answer_usage_errors_with_2() {
    let f = Fx::new();
    let env = f.fixture_env();
    for args in [
        a(&[]),
        a(&["frobnicate"]),
        a(&["restore"]),
        a(&["restore", "a", "b"]),
        a(&["restore", "s", "--category"]),
        a(&["restore", "s", "--state-db"]),
        a(&["restore", "s", "--bogus"]),
    ] {
        let (code, _, err) = run_cats(&args, &env);
        assert_eq!(code, 2, "{args:?}: {err}");
    }
    for args in [
        a(&["--identity-probe"]),
        a(&["--identity-probe", "--state-db", "x"]),
        a(&["--identity-probe", "/no/such/pga.db"]),
    ] {
        assert_eq!(run_probe(&args, &env).0, 2, "{args:?}");
    }
    // the probe is for test runs only
    let mut plain = env.clone();
    plain.test_mode = false;
    let pga = f.root.join("pga.db").to_string_lossy().into_owned();
    let (code, _, err) = run_probe(&a(&["--identity-probe", &pga]), &plain);
    assert_eq!(code, 2);
    assert!(err.contains("for test runs only"), "{err}");
}

#[test]
fn helper_path_prints_the_one_path_and_exits_0() {
    // only computes a path: safe on the real environment
    assert_eq!(dispatch(&a(&["--helper-path"])), Some(0));
    assert!(lco_core::lutris_helper::helper_path().ends_with(lco_core::lutris_helper::HELPER_REL));
}

#[test]
fn check_helper_reads_python_and_reports_a_cause_with_exit_1() {
    assert_eq!(python_arg(&a(&["--check-helper"])), Ok(None));
    assert_eq!(
        python_arg(&a(&["--check-helper", "--python", "/opt/py3"])),
        Ok(Some("/opt/py3".into()))
    );
    for bad in [
        a(&["--check-helper", "--python"]),
        a(&["--check-helper", "--python", "--x"]),
    ] {
        assert!(python_arg(&bad).is_err(), "{bad:?}");
    }
    // a bad --python is a usage error (2), before any helper is looked at
    assert_eq!(dispatch(&a(&["--check-helper", "--python"])), Some(2));
    // a data home with no helper: the cause line and 1 (no process, nothing created)
    let dir = tempfile::tempdir().unwrap();
    let cmd = lco_core::lutris_helper::HelperCmd::new(
        "/usr/bin/python3".into(),
        dir.path().join(lco_core::lutris_helper::HELPER_REL),
        dir.path().to_path_buf(),
    );
    let (line, code) = check_helper_line(&cmd);
    assert_eq!(code, 1);
    assert_eq!(
        line,
        format!(
            "helper file missing at {}",
            dir.path()
                .join(lco_core::lutris_helper::HELPER_REL)
                .display()
        )
    );
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}

/// The dispatch sits right after the `--version` early return and before the config load, the
/// backend and the app id (spec 12.1, review 2, code-4): an entry must work with no display and must
/// not read or repair the user's config.
#[test]
fn main_dispatches_before_config_backend_and_app_id() {
    let src = include_str!("main.rs");
    let body = &src[src.find("fn main() -> Result<()> {").expect("fn main")..];
    let at = |needle: &str| {
        body.find(needle)
            .unwrap_or_else(|| panic!("`{needle}` not found in main()"))
    };
    let version = at("version_line()");
    let dispatch = at("cli_cats::dispatch(&args)");
    assert!(version < dispatch, "the dispatch comes after --version");
    // the backend and the app id are chosen in `nxe.rs`, called from main after the config load
    for later in ["Config::load_read_only(", "nxe::show("] {
        assert!(dispatch < at(later), "the dispatch comes before {later}");
    }
    // exactly one dispatch call in main
    assert_eq!(body.matches("cli_cats::dispatch(").count(), 1);
}

// -----------------------------------------------------------------------------------------------
// cats restore and --identity-probe on folders of the test (spec 4.8, 4.9)

const PGA_SCHEMA: &str = "CREATE TABLE games (id INTEGER PRIMARY KEY, name TEXT, slug TEXT, runner TEXT,
        platform TEXT, service TEXT, service_id TEXT, lastplayed INTEGER, playtime REAL, directory TEXT,
        configpath TEXT, installed INTEGER);
    CREATE TABLE categories (id INTEGER PRIMARY KEY, name TEXT UNIQUE);
    CREATE TABLE games_categories (game_id INTEGER, category_id INTEGER);";

/// A folder with the `build_fixture.py` layout: `<fx>/.lco-fixture` (mode=copy), the Lutris data in
/// `<fx>/data/lutris`, and a fake passwd home that is not above it.
struct Fx {
    _t: tempfile::TempDir,
    fx: PathBuf,
    root: PathBuf,
    home: PathBuf,
}

impl Fx {
    fn new() -> Fx {
        let t = tempfile::tempdir().unwrap();
        let base = t.path().canonicalize().unwrap();
        let fx = base.join("fx");
        let root = fx.join("data/lutris");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(fx.join(".lco-fixture"), "cli_cats tests\nmode=copy\n").unwrap();
        let home = base.join("home/user");
        std::fs::create_dir_all(&home).unwrap();
        let c = rusqlite::Connection::open(root.join("pga.db")).unwrap();
        c.execute_batch(PGA_SCHEMA).unwrap();
        Fx {
            _t: t,
            fx,
            root,
            home,
        }
    }

    fn pga(&self) -> PathBuf {
        self.root.join("pga.db")
    }

    fn sql(&self, sql: &str) {
        rusqlite::Connection::open(self.pga())
            .unwrap()
            .execute_batch(sql)
            .unwrap();
    }

    fn links(&self, cat: &str) -> Vec<i64> {
        let c = rusqlite::Connection::open(self.pga()).unwrap();
        let mut st = c
            .prepare(
                "SELECT gc.game_id FROM games_categories gc JOIN categories c ON c.id = gc.category_id \
                 WHERE c.name = ?1 ORDER BY gc.game_id",
            )
            .unwrap();
        st.query_map([cat], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<Vec<i64>>>()
            .unwrap()
    }

    /// A test run on this fixture: test mode, LCO_LUTRIS_DATA_DIR at the Lutris folder.
    fn fixture_env(&self) -> CliEnv {
        CliEnv {
            test_mode: true,
            data_dir_var: Some(self.root.clone()),
            passwd_home: Some(self.home.clone()),
            paths: Some(LutrisPaths::for_data_dir(&self.root)),
            console_dir: self.home.join(".local/share/lutris-console"),
            now: 1_795_210_000,
        }
    }

    /// The identity probe on this fixture's pga.db with the state.db beside it.
    fn probe(&self) -> String {
        let pga = self.pga().to_string_lossy().into_owned();
        let state = self.root.join("state.db").to_string_lossy().into_owned();
        let (code, out, err) = run_probe(
            &a(&["--identity-probe", &pga, "--state-db", &state]),
            &self.fixture_env(),
        );
        assert_eq!(code, 0, "{err}");
        out
    }

    fn snapshot(&self) -> PathBuf {
        lco_core::categories::snapshot(&self.pga(), &self.fx.join("snaps"), "test").unwrap()
    }
}

fn run_cats(args: &[String], env: &CliEnv) -> (i32, String, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = cats(args, env, &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

fn run_probe(args: &[String], env: &CliEnv) -> (i32, String, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = identity_probe(args, env, &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

/// The key the probe printed for a game id.
fn key_of(probe_out: &str, id: i64) -> String {
    let head = format!("game {id} ");
    let line = probe_out
        .lines()
        .find(|l| l.starts_with(&head))
        .unwrap_or_else(|| panic!("no line for game {id} in\n{probe_out}"));
    line.split_whitespace().nth(2).unwrap().to_string()
}

fn file_state(p: &Path) -> (Vec<u8>, std::time::SystemTime) {
    (
        std::fs::read(p).unwrap(),
        std::fs::metadata(p).unwrap().modified().unwrap(),
    )
}

/// 4.9 "Which state.db it reads": Real the real one, read-only and never created; Fixture the copy
/// beside pga.db; `--state-db` only under Fixture and a marked folder; no state.db: exit 1; test mode
/// with no marker: refused.
#[test]
fn ui_cats_restore_state_db_choice() {
    // --- Real: the login home's Lutris folder with the Lutris tables, not test mode
    let t = tempfile::tempdir().unwrap();
    let home = t.path().canonicalize().unwrap().join("home");
    let lutris = home.join(".local/share/lutris");
    std::fs::create_dir_all(&lutris).unwrap();
    rusqlite::Connection::open(lutris.join("pga.db"))
        .unwrap()
        .execute_batch(PGA_SCHEMA)
        .unwrap();
    let snap =
        lco_core::categories::snapshot(&lutris.join("pga.db"), &t.path().join("s"), "t").unwrap();
    let snap_arg = snap.to_string_lossy().into_owned();
    let console = home.join(".local/share/lutris-console");
    let real = CliEnv {
        test_mode: false,
        data_dir_var: None,
        passwd_home: Some(home.clone()),
        paths: Some(LutrisPaths::for_data_dir(&lutris)),
        console_dir: console.clone(),
        now: 1,
    };
    assert_eq!(real.restore_policy(), WritePolicy::Real);
    let (code, out, err) = run_cats(&a(&["restore", &snap_arg]), &real);
    assert_eq!(code, 1, "{out}");
    assert!(
        err.contains("no state.db: links cannot be matched"),
        "{err}"
    );
    assert!(!console.join("state.db").exists(), "never created");
    assert!(!console.exists(), "not even its folder");
    // with the real state.db: read, never written (the bytes and the time stay)
    let state = console.join("state.db");
    drop(lco_state::StateDb::open(&state).unwrap());
    let before = file_state(&state);
    let listing = |d: &Path| {
        let mut v: Vec<String> = std::fs::read_dir(d)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        v.sort();
        v
    };
    let files = listing(&console);
    assert!(
        !files.iter().any(|f| f.starts_with("state.db-")),
        "{files:?}"
    );
    let (code, out, _) = run_cats(&a(&["restore", &snap_arg]), &real);
    assert_eq!(code, 0);
    assert_eq!(
        out.lines().next().unwrap(),
        format!("state.db: {} (0 identities)", state.display())
    );
    assert_eq!(file_state(&state), before);
    // the console is closed: nothing appears beside its state.db, not even a -wal or -shm
    // (Verification 1, p4-lutris-v1-spec-5)
    assert_eq!(
        listing(&console),
        files,
        "sidecars made beside the real state.db"
    );
    // the console is open (a -wal with rows not yet checkpointed): those rows are read too
    let open = lco_state::StateDb::open(&state).unwrap();
    open.conn
        .pragma_update(None, "wal_autocheckpoint", 0)
        .unwrap();
    let row = lco_state::identity::SourceRow {
        source_id: "7".into(),
        fingerprint: "slug:seven:wine".into(),
        slug: "seven".into(),
        name: "Seven".into(),
        detail: "seven-1".into(),
        uninstalled: false,
    };
    lco_state::identity::scan(&open, LUTRIS, &[row], true, 1).unwrap();
    assert!(console.join("state.db-wal").is_file());
    let (code, out, _) = run_cats(&a(&["restore", &snap_arg]), &real);
    assert_eq!(code, 0);
    assert_eq!(
        out.lines().next().unwrap(),
        format!("state.db: {} (1 identities)", state.display()),
        "the identity still in the -wal is read"
    );
    drop(open);
    assert_eq!(
        listing(&console),
        files,
        "the console's own close removes them"
    );
    // --state-db is refused outside test mode, even for a marked folder
    let f = Fx::new();
    let other = f.fx.join("other.db");
    drop(lco_state::StateDb::open(&other).unwrap());
    let (code, _, err) = run_cats(
        &a(&["restore", &snap_arg, "--state-db", &other.to_string_lossy()]),
        &real,
    );
    assert_eq!(code, 2, "{err}");
    // --- Fixture: the state.db beside pga.db, never the console folder's
    let env = f.fixture_env();
    std::fs::create_dir_all(&env.console_dir).unwrap();
    drop(lco_state::StateDb::open(&env.console_dir.join("state.db")).unwrap());
    let fsnap = f.snapshot().to_string_lossy().into_owned();
    let (code, _, err) = run_cats(&a(&["restore", &fsnap]), &env);
    assert_eq!(code, 1);
    assert!(err.contains("no state.db"), "no copy beside pga.db: {err}");
    f.probe();
    let (code, out, _) = run_cats(&a(&["restore", &fsnap]), &env);
    assert_eq!(code, 0);
    assert!(
        out.starts_with(&format!(
            "state.db: {} (",
            f.root.join("state.db").display()
        )),
        "{out}"
    );
    // --state-db under Fixture in a marked folder: used; outside a marker: refused
    let (code, out, _) = run_cats(
        &a(&["restore", &fsnap, "--state-db", &other.to_string_lossy()]),
        &env,
    );
    assert_eq!(code, 0);
    assert!(out.starts_with(&format!("state.db: {} (", other.display())));
    let outside = t.path().join("outside.db");
    drop(lco_state::StateDb::open(&outside).unwrap());
    let (code, _, err) = run_cats(
        &a(&["restore", &fsnap, "--state-db", &outside.to_string_lossy()]),
        &env,
    );
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("marker"), "{err}");
    // --- test mode without a marker: refused before anything is read
    let mut nomark = env.clone();
    std::fs::remove_file(f.fx.join(".lco-fixture")).unwrap();
    nomark.paths = Some(LutrisPaths::for_data_dir(&f.root));
    let (code, out, err) = run_cats(&a(&["restore", &fsnap, "--yes"]), &nomark);
    assert_eq!((code, out.as_str()), (1, ""));
    assert!(err.contains("not written: no .lco-fixture marker"), "{err}");
    // an older state.db is never migrated by the command
    let g = Fx::new();
    let old = g.root.join("state.db");
    {
        let c = rusqlite::Connection::open(&old).unwrap();
        for m in &lco_state::db::MIGRATIONS[..3] {
            c.execute_batch(m.2).unwrap();
        }
    }
    let before = file_state(&old);
    let gsnap = g.snapshot().to_string_lossy().into_owned();
    let (code, _, err) = run_cats(&a(&["restore", &gsnap]), &g.fixture_env());
    assert_eq!(code, 1);
    assert!(err.contains("Start Foyer once"), "{err}");
    assert_eq!(file_state(&old), before, "untouched");
    // LCO_LUTRIS_DATA_DIR is read only in test mode (4.9 F7; Verification 1, p4-lutris-v1-spec-4):
    // exported by mistake, it does not move a plain run's pga.db; in test mode it is the root
    let home_os = home.clone().into_os_string();
    let var_os = g.root.clone().into_os_string();
    let get = |k: &str| match k {
        "HOME" => Some(home_os.clone()),
        lco_core::paths::ENV_DATA_DIR => Some(var_os.clone()),
        _ => None,
    };
    let plain = CliEnv::with(&[], false, &get, Some(home.clone()), 1);
    assert_eq!(plain.data_dir_var, None, "not read outside test mode");
    assert_eq!(
        plain.paths.as_ref().map(|p| p.pga_path.clone()),
        Some(lutris.join("pga.db")),
        "the login home's Lutris folder"
    );
    assert_eq!(plain.console_dir, console);
    let (code, out, _) = run_cats(&a(&["restore", &snap_arg]), &plain);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.lines()
            .any(|l| l == format!("pga.db: {}", lutris.join("pga.db").display())),
        "{out}"
    );
    let test = CliEnv::with(&a(&["--test-mode"]), false, &get, Some(home.clone()), 1);
    assert_eq!(test.data_dir_var.as_deref(), Some(g.root.as_path()));
    assert_eq!(
        test.paths.as_ref().map(|p| p.data_dir.clone()),
        Some(g.root.clone())
    );
    // test mode without the variable: no Lutris folder at all, and the restore is refused
    let bare = |k: &str| (k == "HOME").then(|| home_os.clone());
    let nofolder = CliEnv::with(&a(&["--test-mode"]), false, &bare, Some(home.clone()), 1);
    assert!(nofolder.paths.is_none(), "{:?}", nofolder.paths);
    let (code, out, err) = run_cats(&a(&["restore", &snap_arg]), &nofolder);
    assert_eq!((code, out.as_str()), (1, ""), "{err}");
}

/// 4.8 (r28-LD-7): a link of a game whose identity was retired never lands on the game that took its
/// id. The identities come from the real scan (`--identity-probe`, the console's own scan).
#[test]
fn ui_cats_restore_ignores_retired() {
    let f = Fx::new();
    f.sql(
        "INSERT INTO games (id, name, slug, runner, configpath, installed) VALUES
            (7, 'Old Game', 'old-game', 'linux', 'old-game-1111', 1),
            (8, 'Stays', 'stays', 'linux', 'stays-2222', 1);
         INSERT INTO categories (name) VALUES ('Mine');
         INSERT INTO games_categories VALUES (7, 1), (8, 1);",
    );
    let first = f.probe();
    let old_key = key_of(&first, 7);
    let snap = f.snapshot().to_string_lossy().into_owned();
    // in Lutris: the old game is deleted, a new one takes id 7, the category is deleted
    f.sql(
        "DELETE FROM games WHERE id = 7;
         INSERT INTO games (id, name, slug, runner, configpath, installed)
             VALUES (7, 'New Thing', 'new-thing', 'wine', 'new-thing-3333', 1);
         DELETE FROM games_categories; DELETE FROM categories;",
    );
    let second = f.probe();
    assert!(
        second.contains(&format!("retired {old_key} (was game 7)")),
        "{second}"
    );
    assert_ne!(key_of(&second, 7), old_key);
    let env = f.fixture_env();
    let (code, out, err) = run_cats(&a(&["restore", &snap]), &env);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("retired identities left out: 1"), "{out}");
    assert!(out.contains("+ game 8 \"Stays\""), "{out}");
    assert!(!out.contains("+ game 7"), "{out}");
    assert!(out.contains("skipped games: 1"), "{out}");
    assert!(f.links("Mine").is_empty(), "the dry run wrote nothing");
    let (code, out, err) = run_cats(&a(&["restore", &snap, "--yes"]), &env);
    assert_eq!(code, 0, "{err}");
    assert!(
        out.contains("restored 1 links in 1 categories (1 created)"),
        "{out}"
    );
    assert_eq!(f.links("Mine"), [8], "nothing landed on the new game 7");
    // the old game comes back at id 7 under a new config name: its retired key and its new key both
    // match the snapshot's row; only the active one counts, so the link is restored (with the
    // retired key in the running it would be two candidates at one id, and skipped)
    f.sql(
        "DELETE FROM games WHERE id = 7;
         INSERT INTO games (id, name, slug, runner, configpath, installed)
             VALUES (7, 'Old Game', 'old-game', 'linux', 'old-game-4444', 1);",
    );
    let third = f.probe();
    let back = key_of(&third, 7);
    assert!(third.contains(&format!("game 7 {back} minted")), "{third}");
    assert_ne!(back, old_key);
    let (code, out, err) = run_cats(&a(&["restore", &snap, "--yes"]), &env);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("retired identities left out: 2"), "{out}");
    assert!(out.contains("+ game 7 \"Old Game\""), "{out}");
    assert_eq!(f.links("Mine"), [7, 8]);
}

/// 4.7, 4.8: a runner change in Lutris (same id and slug, a new config suffix) after the snapshot: the
/// identity read through lco-state keeps the game, and the link comes back on it.
#[test]
fn ui_cats_restore_after_runner_change() {
    let f = Fx::new();
    f.sql(
        "INSERT INTO games (id, name, slug, runner, configpath, installed) VALUES
            (900001, 'Army', 'army', 'linux', 'army-1794921589', 1);
         INSERT INTO categories (name) VALUES ('Shooters');
         INSERT INTO games_categories VALUES (900001, 1);",
    );
    let key = key_of(&f.probe(), 900001);
    let snap = f.snapshot().to_string_lossy().into_owned();
    f.sql(
        "UPDATE games SET runner = 'wine', configpath = 'army-1794999999' WHERE id = 900001;
         DELETE FROM games_categories; DELETE FROM categories;",
    );
    let after = f.probe();
    assert_eq!(key_of(&after, 900001), key, "{after}");
    assert!(
        after.contains(&format!("game 900001 {key} kept")),
        "{after}"
    );
    let env = f.fixture_env();
    let (code, out, err) = run_cats(
        &a(&["restore", &snap, "--category", "Shooters", "--yes"]),
        &env,
    );
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("+ game 900001 \"Army\""), "{out}");
    assert!(out.contains("snapshot before the restore: "), "{out}");
    assert_eq!(f.links("Shooters"), [900001]);
    // a second run says 0 missing and writes nothing
    let before = file_state(&f.pga());
    let (code, out, _) = run_cats(&a(&["restore", &snap, "--yes"]), &env);
    assert_eq!(code, 0);
    assert!(out.contains("missing links: 0"), "{out}");
    assert!(out.contains("nothing missing: nothing written"), "{out}");
    assert_eq!(file_state(&f.pga()), before);
}

/// Verification 2 (p4-lutris-v2-defects-3): a restore that was committed is never reported as "nothing
/// written"; a failed check after the commit says what was written, the snapshot, and exits 3.
#[test]
fn ui_cats_restore_reports_a_committed_write() {
    let report = |r: lco_core::Result<CatsRestored>| {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = report_restored(&mut out, &mut err, r);
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    };
    let plan = RestorePlan {
        categories: vec![lco_core::categories::RestoreCategory {
            name: "Gone".into(),
            current: None,
            missing: vec![lco_core::categories::RestoreLink {
                snapshot_game_id: 900_001,
                game_id: 900_001,
                name: "Army".into(),
            }],
            present: 0,
            skipped: 0,
        }],
        skipped: Vec::new(),
    };
    let done = |check_failed: Option<&str>| CatsRestored {
        snapshot: Some(PathBuf::from("/fx/backups/pga-snap.0.20261124-120000.001")),
        plan: plan.clone(),
        linked: 1,
        created: vec![(5, "Gone".into())],
        check_failed: check_failed.map(str::to_string),
    };
    let (code, out, err) = report(Ok(done(Some("game 900001 in category \"Gone\" is gone"))));
    assert_eq!(code, 3, "{out}{err}");
    assert!(
        out.contains("snapshot before the restore: /fx/backups/pga-snap.0.20261124-120000.001"),
        "{out}"
    );
    assert!(
        out.contains("restored 1 links in 1 categories (1 created)"),
        "{out}"
    );
    assert!(
        err.contains("written, but the check after the write failed: game 900001"),
        "{err}"
    );
    assert!(
        !format!("{out}{err}").contains("nothing written"),
        "{out}{err}"
    );
    // the check held: exit 0, nothing on stderr
    let (code, out, err) = report(Ok(done(None)));
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(out.contains("restored 1 links"), "{out}");
    // an error is returned only before anything is written
    let (code, out, err) = report(Err(lco_core::Error::NotWritten("off".into())));
    assert_eq!((code, out.as_str()), (1, ""));
    assert!(err.contains("nothing written: not written: off"), "{err}");
}

/// 4.9: two probe runs on one `--state-db` carry the keys over (a game renamed in Lutris, and a runner
/// change, keep their key); without `--state-db` every row is a mint; a `--state-db` outside a marker
/// folder exits 2; nothing but that file is written.
#[test]
fn ui_identity_probe_keeps_keys_between_runs() {
    let f = Fx::new();
    f.sql(
        "INSERT INTO games (id, name, slug, runner, configpath, installed) VALUES
            (900001, 'Halo', 'halo', 'wine', 'halo-161', 1),
            (900002, 'Army', 'army', 'linux', 'army-1794921589', 1);",
    );
    let pga_before = file_state(&f.pga());
    let first = f.probe();
    assert!(first.starts_with("state.db: "), "{first}");
    assert!(first.contains(" minted "), "{first}");
    let (halo, army) = (key_of(&first, 900001), key_of(&first, 900002));
    assert_eq!(file_state(&f.pga()), pga_before, "pga.db is only read");
    // Lutris renames one game and changes the other one's runner
    f.sql(
        "UPDATE games SET name = 'Halo: Combat Evolved' WHERE id = 900001;
         UPDATE games SET runner = 'wine', configpath = 'army-1794999999' WHERE id = 900002;",
    );
    let second = f.probe();
    assert_eq!(key_of(&second, 900001), halo, "{second}");
    assert_eq!(key_of(&second, 900002), army, "{second}");
    assert!(!second.contains(" minted "), "{second}");
    // without --state-db: an in-memory state, every row is a mint
    let pga = f.pga().to_string_lossy().into_owned();
    let (code, mem, _) = run_probe(&a(&["--identity-probe", &pga]), &f.fixture_env());
    assert_eq!(code, 0);
    assert!(
        mem.starts_with("state.db: :memory: (0 identities before)"),
        "{mem}"
    );
    assert_eq!(mem.matches(" minted ").count(), 2, "{mem}");
    assert_ne!(key_of(&mem, 900001), halo);
    // a --state-db outside a marker folder: exit 2, no file made
    let t = tempfile::tempdir().unwrap();
    let outside = t.path().join("state.db");
    let (code, _, err) = run_probe(
        &a(&[
            "--identity-probe",
            &pga,
            "--state-db",
            &outside.to_string_lossy(),
        ]),
        &f.fixture_env(),
    );
    assert_eq!(code, 2, "{err}");
    assert!(!outside.exists());
    // the files the runs wrote: the scratch state.db (and its sidecars) only
    let mut files: Vec<String> = std::fs::read_dir(&f.root)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| !n.starts_with("state.db"))
        .collect();
    files.sort();
    assert_eq!(files, ["pga.db"]);
}
