//! Tests of the console side of the helper: fake helper scripts for the protocol and the timeouts, and the
//! real `helper/lco_lutris_helper.py` with a stub `lutris` package for `--check-helper` (no Lutris code
//! runs here; the helper's own tests in `helper/tests` run it on the fixture). Every folder is under the
//! worktree's `target/`, with the `.lco-fixture` marker where the real helper runs.

use super::*;
use std::os::unix::fs::PermissionsExt;

const REAL_HELPER: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../helper/lco_lutris_helper.py"
);
const PY: &str = "/usr/bin/python3";

struct Fx {
    dir: tempfile::TempDir,
}

impl Fx {
    fn new() -> Fx {
        let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/lco-core-helper-tests");
        std::fs::create_dir_all(&base).unwrap();
        let dir = tempfile::Builder::new()
            .prefix("t-")
            .tempdir_in(&base)
            .unwrap();
        std::fs::write(
            dir.path().join(".lco-fixture"),
            "lco-core lutris_helper tests\n",
        )
        .unwrap();
        for d in ["home", "data/lutris", "config", "state"] {
            std::fs::create_dir_all(dir.path().join(d)).unwrap();
        }
        Fx { dir }
    }

    fn p(&self, rel: &str) -> PathBuf {
        self.dir.path().join(rel)
    }

    fn put(&self, rel: &str, text: &str) -> PathBuf {
        let path = self.p(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        path
    }

    /// A command for a fake helper script with `body` (Python); `__T__` in it is this folder.
    fn fake(&self, body: &str) -> HelperCmd {
        let body = body.replace("__T__", &self.dir.path().to_string_lossy());
        let script = self.put(
            "fake.py",
            &format!("import json, os, sys, time, subprocess\n{body}\n"),
        );
        let mut cmd = HelperCmd::new(PY.into(), script, self.p("data"));
        self.isolate(&mut cmd);
        cmd
    }

    /// The real helper with a stub `lutris` package (test hook LCO_HELPER_PYPATH, allowed only in test
    /// mode under a marker) and every XDG folder in this fixture.
    fn real(&self, stub_init: &str, stub_settings: Option<&str>) -> HelperCmd {
        self.put("stub/lutris/__init__.py", stub_init);
        if let Some(s) = stub_settings {
            self.put("stub/lutris/settings.py", s);
        }
        let mut cmd = HelperCmd::new(PY.into(), PathBuf::from(REAL_HELPER), self.p("data"));
        self.isolate(&mut cmd);
        cmd.env.push(("LCO_TEST_MODE".into(), "1".into()));
        cmd.env
            .push(("LCO_HELPER_PYPATH".into(), self.p("stub").into_os_string()));
        cmd
    }

    fn isolate(&self, cmd: &mut HelperCmd) {
        for (k, d) in [
            ("HOME", "home"),
            ("XDG_DATA_HOME", "data"),
            ("XDG_CONFIG_HOME", "config"),
            ("XDG_STATE_HOME", "state"),
        ] {
            cmd.env.push((k.into(), self.p(d).into_os_string()));
        }
        for k in [
            "DISPLAY",
            "WAYLAND_DISPLAY",
            "DBUS_SESSION_BUS_ADDRESS",
            "LGUI_FIXTURE",
            "LCO_TEST_MODE",
            "LCO_HELPER_PYPATH",
            "LCO_HELPER_STOP",
            "LCO_HELPER_FAIL",
        ] {
            cmd.env_remove.push(k.into());
        }
    }
}

fn reply_py(obj: &str, code: i32) -> String {
    format!(
        "sys.stdout.write('LCO1 ' + json.dumps({obj}) + '\\n'); sys.stdout.flush(); sys.exit({code})"
    )
}

/// A process that exists and is not a zombie.
fn alive(pid: i32) -> bool {
    match std::fs::read_to_string(format!("/proc/{pid}/stat")) {
        Ok(stat) => stat
            .rsplit_once(") ")
            .is_some_and(|(_, rest)| !rest.starts_with('Z')),
        Err(_) => false,
    }
}

fn wait_until(what: &str, limit: Duration, mut cond: impl FnMut() -> bool) {
    let end = Instant::now() + limit;
    while !cond() {
        assert!(Instant::now() < end, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn read_pid(path: &Path) -> i32 {
    wait_until("a pid file", Duration::from_secs(10), || {
        std::fs::read_to_string(path).is_ok_and(|s| s.ends_with('\n'))
    });
    std::fs::read_to_string(path)
        .unwrap()
        .trim()
        .parse()
        .unwrap()
}

#[test]
fn core_check_helper_reports_cause() {
    let fx = Fx::new();
    // 1. the helper file is missing
    let missing = HelperCmd::new(
        PY.into(),
        fx.p("data/lutris-console/helper/lco_lutris_helper.py"),
        fx.p("data"),
    );
    assert_eq!(
        check_helper(&missing),
        Err(format!(
            "helper file missing at {}",
            fx.p("data/lutris-console/helper/lco_lutris_helper.py")
                .display()
        ))
    );
    assert!(
        !fx.p("data/lutris-console/helper-cache").exists(),
        "a missing helper creates nothing"
    );
    // 2. the interpreter is missing (an absolute path, and a bare name that is not on PATH)
    let mut no_python = fx.real("__version__ = '0.5.22'\n", None);
    no_python.python = fx.p("no/such/python3");
    assert_eq!(
        check_helper(&no_python),
        Err(format!(
            "python {} not found",
            fx.p("no/such/python3").display()
        ))
    );
    no_python.python = PathBuf::from("lco-no-such-python-3");
    assert_eq!(
        check_helper(&no_python),
        Err("python lco-no-such-python-3 not found".to_string())
    );
    // 3. import lutris fails: the helper still answers info, with ok false and the cause
    let broken = fx.real("raise ImportError('stub: no lutris here')\n", None);
    assert_eq!(
        check_helper(&broken),
        Err("import lutris failed: ImportError: stub: no lutris here".to_string())
    );
    // and the other calls refuse with import-failed, whose cause is the same line
    let err = broken
        .schema(&fx.p("data/lutris"), 900001)
        .expect_err("schema without Lutris");
    assert_eq!(err.code(), Some("import-failed"));
    assert_eq!(
        err.cause(),
        "import lutris failed: ImportError: stub: no lutris here"
    );
    // 4. no answer in time
    let mut slow = fx.fake("sys.stdin.read(); time.sleep(60)");
    slow.kill_after = Duration::from_millis(300);
    assert_eq!(check_helper(&slow), Err("timeout".to_string()));
    // the working case: the ok line, with the interpreter the console used
    let ok = fx.real(
        "__version__ = '0.5.22'\n",
        Some("DATA_DIR = ''\ndef read_setting(name, default=''):\n    return ''\n"),
    );
    assert_eq!(
        check_helper(&ok),
        Ok("ok helper 1.0.0 lutris 0.5.22 python /usr/bin/python3".to_string())
    );
    let info = ok.info().unwrap();
    assert!(info.ok && info.tested, "{info:?}");
    let untested = fx.real(
        "__version__ = '9.9.9'\n",
        Some("DATA_DIR = ''\ndef read_setting(name, default=''):\n    return ''\n"),
    );
    let info = untested.info().unwrap();
    assert!(info.ok && !info.tested, "{info:?}");
    assert_eq!(info.lutris_version.as_deref(), Some("9.9.9"));
}

#[test]
fn noise_around_the_reply_is_ignored() {
    let fx = Fx::new();
    let cmd = fx.fake(&format!(
        "req = json.loads(sys.stdin.read())\nprint('Lutris says hello')\nsys.stderr.write('a warning\\nLCO1 {{\"phase\":\"loading\"}}\\n')\n\
         sys.stdout.write('not LCO1 at the start\\n')\n{}",
        reply_py("{'echo': req, 'cache': os.environ['XDG_CACHE_HOME'], 'keep': os.environ.get('LCO_T_KEEP')}", 0)
    ));
    let mut cmd = cmd;
    cmd.env.push(("LCO_T_KEEP".into(), "kept".into()));
    let out = cmd.run(&json!({"method": "info", "x": [1, 2]})).unwrap();
    assert!(out.stderr.contains("a warning"), "{}", out.stderr);
    assert!(
        !out.committing,
        "a phase other than committing does not count"
    );
    let v = interpret(out).unwrap();
    assert_eq!(v["echo"], json!({"method": "info", "x": [1, 2]}));
    // the helper's own cache, 0700, and the rest of the environment unchanged
    let cache = fx.p("data/lutris-console/helper-cache");
    assert_eq!(v["cache"], json!(cache.to_string_lossy()));
    assert_eq!(
        std::fs::metadata(&cache).unwrap().permissions().mode() & 0o777,
        0o700
    );
    assert_eq!(v["keep"], json!("kept"));
}

#[test]
fn reply_lines_follow_the_protocol() {
    let fx = Fx::new();
    let two = fx.fake(&format!(
        "sys.stdin.read()\nsys.stdout.write('LCO1 {{}}\\n')\n{}",
        reply_py("{}", 0)
    ));
    assert!(
        matches!(two.call(&json!({})), Err(HelperError::BadReply(m)) if m.contains("2 reply lines"))
    );
    let not_json = fx.fake("sys.stdin.read()\nsys.stdout.write('LCO1 {oops\\n')");
    assert!(
        matches!(not_json.call(&json!({})), Err(HelperError::BadReply(m)) if m.contains("not JSON"))
    );
    let list = fx.fake(&format!("sys.stdin.read()\n{}", reply_py("[1]", 0)));
    assert!(
        matches!(list.call(&json!({})), Err(HelperError::BadReply(m)) if m.contains("not an object"))
    );
    let none = fx.fake("sys.stdin.read()\nsys.stderr.write('Traceback: boom\\n')\nsys.exit(3)");
    assert_eq!(
        none.call(&json!({})),
        Err(HelperError::NoReply {
            status: Some(3),
            stderr_tail: "Traceback: boom".into()
        })
    );
    assert_eq!(
        none.call(&json!({})).unwrap_err().cause(),
        "the helper gave no reply (exit 3): Traceback: boom"
    );
}

#[test]
fn exit_codes_must_match_the_reply() {
    let fx = Fx::new();
    let refused = fx.fake(&format!(
        "sys.stdin.read()\n{}",
        reply_py(
            "{'code': 'bad-value', 'error': 'args must be text', 'key': 'game.args', 'expected': 'a string'}",
            2
        )
    ));
    assert_eq!(
        refused.call(&json!({})),
        Err(HelperError::Refused(Refusal {
            code: "bad-value".into(),
            error: "args must be text".into(),
            key: Some("game.args".into()),
            expected: Some("a string".into()),
            backup: None,
        }))
    );
    let internal = fx.fake(&format!(
        "sys.stdin.read()\n{}",
        reply_py("{'code': 'internal', 'error': 'KeyError: x'}", 1)
    ));
    assert_eq!(
        internal.call(&json!({})),
        Err(HelperError::Internal("KeyError: x".into()))
    );
    for (obj, code) in [
        ("{'code': 'changed-outside', 'error': 'e'}", 0),
        ("{'status': 'changed'}", 2),
        ("{'status': 'changed'}", 1),
    ] {
        let cmd = fx.fake(&format!("sys.stdin.read()\n{}", reply_py(obj, code)));
        assert!(
            matches!(cmd.call(&json!({})), Err(HelperError::BadReply(_))),
            "{obj} with exit {code}"
        );
    }
}

#[test]
fn killed_before_committing_with_what_it_started() {
    let fx = Fx::new();
    let mut cmd = fx.fake(
        "sys.stdin.read()\n\
         child = subprocess.Popen([sys.executable, '-c', 'import time; time.sleep(60)'])\n\
         open('__T__/child.pid', 'w').write('%d\\n' % child.pid)\n\
         open('__T__/helper.pid', 'w').write('%d\\n' % os.getpid())\n\
         time.sleep(60)",
    );
    cmd.kill_after = Duration::from_secs(4);
    let t0 = Instant::now();
    let res = cmd.call(&json!({"method": "apply"}));
    let took = t0.elapsed();
    assert_eq!(res, Err(HelperError::Timeout { committing: false }));
    assert_eq!(res.unwrap_err().cause(), "timeout");
    assert!(
        took >= Duration::from_secs(4) && took < Duration::from_secs(20),
        "{took:?}"
    );
    let (helper, child) = (read_pid(&fx.p("helper.pid")), read_pid(&fx.p("child.pid")));
    assert!(!alive(helper), "the helper is gone");
    wait_until("the helper's child to end", Duration::from_secs(5), || {
        !alive(child)
    });
}

#[test]
fn never_killed_after_committing() {
    let fx = Fx::new();
    let mut cmd = fx.fake(&format!(
        "sys.stdin.read()\nsys.stderr.write('LCO1 {{\"phase\":\"committing\"}}\\n'); sys.stderr.flush()\n\
         time.sleep(3)\nopen('__T__/written', 'w').write('yes')\n{}",
        reply_py("{'status': 'changed'}", 0)
    ));
    cmd.kill_after = Duration::from_millis(2500);
    let t0 = Instant::now();
    let out = cmd.run(&json!({"method": "apply"})).unwrap();
    assert!(t0.elapsed() >= Duration::from_secs(3));
    assert!(out.committing);
    assert_eq!(interpret(out).unwrap()["status"], json!("changed"));
    assert!(fx.p("written").exists(), "the write finished");
}

#[test]
fn left_to_finish_after_the_wait() {
    let fx = Fx::new();
    let mut cmd = fx.fake(&format!(
        "sys.stdin.read()\nopen('__T__/helper.pid', 'w').write('%d\\n' % os.getpid())\n\
         sys.stderr.write('LCO1 {{\"phase\":\"committing\"}}\\n'); sys.stderr.flush()\n\
         end = time.monotonic() + 30\n\
         while time.monotonic() < end and not os.path.exists('__T__/go'): time.sleep(0.02)\n\
         open('__T__/written', 'w').write('yes')\n{}",
        reply_py("{'status': 'changed'}", 0)
    ));
    cmd.kill_after = Duration::from_secs(20);
    cmd.wait_after_commit = Duration::from_millis(400);
    let t0 = Instant::now();
    assert_eq!(
        cmd.call(&json!({"method": "apply"})),
        Err(HelperError::Timeout { committing: true })
    );
    // the wait after committing (400 ms) ends the call, not the kill timeout (20 s)
    assert!(t0.elapsed() < Duration::from_secs(15), "{:?}", t0.elapsed());
    let helper = read_pid(&fx.p("helper.pid"));
    assert!(alive(helper), "still writing, not killed");
    fx.put("go", "");
    wait_until(
        "the helper to finish its write",
        Duration::from_secs(10),
        || fx.p("written").exists(),
    );
    wait_until("the helper to be reaped", Duration::from_secs(5), || {
        !alive(helper)
    });
}

#[test]
fn paths_follow_the_data_home() {
    let env = |pairs: &'static [(&'static str, &'static str)]| {
        move |k: &str| {
            pairs
                .iter()
                .find(|(n, _)| *n == k)
                .map(|(_, v)| OsString::from(v))
        }
    };
    assert_eq!(
        data_home_with(&env(&[("XDG_DATA_HOME", "/x/data"), ("HOME", "/h")])),
        PathBuf::from("/x/data")
    );
    // a relative XDG_DATA_HOME is ignored (XDG rule)
    assert_eq!(
        data_home_with(&env(&[("XDG_DATA_HOME", "data"), ("HOME", "/h")])),
        PathBuf::from("/h/.local/share")
    );
    assert_eq!(data_home_with(&env(&[])), PathBuf::from("/"));
    assert_eq!(HELPER_REL, "lutris-console/helper/lco_lutris_helper.py");
    assert!(helper_path().ends_with(HELPER_REL));
    assert_eq!(
        crate::categories::backup_dir(),
        console_data_dir().join("backups"),
        "one data-home rule for the backups and the helper"
    );
    // the console's command outside test mode (only computed here; a test run gets the command of
    // `core_helper_test_run_starts_nothing`)
    let get = env(&[("XDG_DATA_HOME", "/x/data"), ("HOME", "/h")]);
    let cmd = HelperCmd::installed_with(None, false, &get, None);
    assert_eq!(cmd.python, PathBuf::from(DEFAULT_PYTHON));
    assert_eq!(cmd.script, PathBuf::from("/x/data").join(HELPER_REL));
    assert_eq!(cmd.data_home, PathBuf::from("/x/data"));
    assert_eq!(cmd.off, None);
    assert_eq!(cmd.kill_after, Duration::from_secs(10));
    assert_eq!(cmd.wait_after_commit, Duration::from_secs(30));
    assert_eq!(
        python_or_default(Some(OsStr::new("/opt/py/bin/python3"))),
        PathBuf::from("/opt/py/bin/python3")
    );
    assert_eq!(
        python_or_default(Some(OsStr::new(""))),
        PathBuf::from(DEFAULT_PYTHON)
    );
}

const KEY: &str = "g1-00000000000000aa";

#[test]
fn journal_open_begins_cheap_check() {
    let fx = Fx::new();
    let dir = fx.p("data/lutris-console/backups/journal");
    assert!(!journal_has_open_begins(&dir), "no folder");
    std::fs::create_dir_all(&dir).unwrap();
    let closed = format!(
        "{}\n{}\n",
        json!({"state": "begin", "id": "b1"}),
        json!({"state": "done", "id": "b1"})
    );
    fx.put(
        &format!("data/lutris-console/backups/journal/{KEY}.jsonl"),
        &closed,
    );
    assert!(!journal_has_open_begins(&dir));
    // a file that is not a game key's, and a broken line, do not count
    fx.put(
        "data/lutris-console/backups/journal/notes.jsonl",
        &format!("{}\n", json!({"state": "begin", "id": "x"})),
    );
    fx.put(
        "data/lutris-console/backups/journal/g1-00000000000000bb.jsonl",
        "{not json\n",
    );
    assert!(!journal_has_open_begins(&dir));
    fx.put(
        &format!("data/lutris-console/backups/journal/{KEY}.jsonl"),
        &format!("{closed}{}\n", json!({"state": "begin", "id": "b2"})),
    );
    assert!(journal_has_open_begins(&dir));
    assert!(is_game_key(KEY));
    for bad in [
        "g1-00000000000000AA",
        "g1-0000",
        "g2-00000000000000aa",
        "../g1-00000000000000a",
    ] {
        assert!(!is_game_key(bad), "{bad}");
    }
}

#[test]
fn journal_entries_become_rows() {
    let data_home = Path::new("/d");
    let entries: Vec<JournalEntry> = serde_json::from_value(json!([
        {"game_key": KEY, "id": "20261124T000000Z-001__a-1.yml", "result": "recovered", "lutris_id": 900001,
         "configpath": "a-1", "backup": "20261124T000000Z-001__a-1.yml", "kind": "apply",
         "changes": {"game": {"args": ["-a", "-b"]}}, "before_sha256": "11", "after_sha256": "22",
         "helper_version": "1.0.0", "lutris_version": "0.5.22", "at": 1795210000},
        {"game_key": KEY, "id": "20261124T000001Z-001__a-1.yml", "result": "interrupted", "lutris_id": 900001,
         "configpath": "a-1", "backup": "20261124T000001Z-001__a-1.yml", "kind": "apply",
         "changes": null, "helper_version": "1.0.0", "lutris_version": "0.5.22", "at": 1795210001},
        {"game_key": KEY, "id": "x", "result": "dropped"},
        {"game_key": "g1-00000000000000bb", "id": "y", "result": "live"},
        {"game_key": "g1-00000000000000bb", "id": "z", "result": "live"}
    ]))
    .unwrap();
    let r = rows_of_entries(entries, data_home);
    assert_eq!(r.dropped, 1);
    assert_eq!(r.live, vec!["g1-00000000000000bb".to_string()]);
    assert_eq!(r.rows.len(), 2);
    assert_eq!(
        r.rows[0],
        EditRow {
            game_key: KEY.into(),
            lutris_id: Some(900001),
            configpath: "a-1".into(),
            at: 1795210000,
            helper_version: "1.0.0".into(),
            lutris_version: "0.5.22".into(),
            backup_path: format!(
                "/d/lutris-console/backups/games/{KEY}/20261124T000000Z-001__a-1.yml"
            ),
            changes: r#"{"game":{"args":["-a","-b"]}}"#.into(),
            result: EditResult::Recovered,
        }
    );
    assert_eq!(r.rows[1].result, EditResult::Interrupted);
    assert_eq!(r.rows[1].changes, "{}");
    assert_eq!(r.interrupted().count(), 1);
}

#[test]
fn reconcile_starts_python_only_for_an_open_begin() {
    let fx = Fx::new();
    let cmd = fx.fake(&format!(
        "sys.stdin.read()\nopen('__T__/ran', 'a').write('x')\n{}",
        reply_py(
            &format!("{{'entries': [{{'game_key': '{KEY}', 'id': 'b2', 'result': 'interrupted', 'backup': 'b2', 'at': 5}}]}}"),
            0
        )
    ));
    let root = fx.p("data/lutris");
    assert_eq!(
        reconcile_journal(&cmd, &root, None),
        Ok(Reconciled::default())
    );
    assert!(!fx.p("ran").exists(), "no journal: no process");
    fx.put(
        &format!("data/lutris-console/backups/journal/{KEY}.jsonl"),
        &format!("{}\n", json!({"state": "begin", "id": "b2"})),
    );
    let r = reconcile_journal(&cmd, &root, None).unwrap();
    assert!(fx.p("ran").exists());
    assert_eq!(r.rows.len(), 1);
    assert_eq!(r.rows[0].result, EditResult::Interrupted);
    assert_eq!(
        r.rows[0].backup_path,
        fx.p(&format!("data/lutris-console/backups/games/{KEY}/b2"))
            .to_string_lossy()
    );
}

#[test]
fn edit_results_are_the_table_check_list() {
    let sql = include_str!("../../../../docs/state-db/0005_phase4.sql");
    let at = sql.find("CREATE TABLE properties_edit").unwrap();
    let check = &sql[at..];
    let list = &check[check.find("result IN (").unwrap() + "result IN (".len()..];
    let list = &list[..list.find(')').unwrap()];
    let names: Vec<&str> = list
        .split(',')
        .map(|s| s.trim().trim_matches('\''))
        .collect();
    assert_eq!(
        names,
        EditResult::ALL
            .iter()
            .map(|r| r.as_str())
            .collect::<Vec<_>>()
    );
}

#[test]
fn typed_replies_keep_absent_apart_from_null() {
    let schema: Schema = serde_json::from_value(json!({
        "lutris_id": 900001, "name": "A", "runner": "wine", "configpath": "a-1",
        "file": {"path": "/g/a-1.yml", "sha256": "ab", "mtime": 1.5},
        "helper_version": "1.0.0", "lutris_version": "0.5.22", "tested": true,
        "options": [
            {"key": "args", "section": "game", "type": "string", "label": "Arguments", "help": "",
             "default": null, "choices": null, "available": true, "visible": true, "advanced": false,
             "value": "-x", "raw": "-x", "inherited_from": null},
            {"key": "exe", "section": "game", "type": "file", "value": null, "raw": null,
             "inherited_from": null},
            {"key": "prefix_command", "section": "system", "value": "gl", "inherited_from": "runner"},
            {"key": "env", "section": "system", "type": "mapping", "value": {"A": "1"},
             "inherited": {"A": {"value": "1", "source": "system"}}, "inherited_from": "system"}
        ]
    }))
    .unwrap();
    assert_eq!(
        schema.option("game", "args").unwrap().raw,
        Some(json!("-x"))
    );
    assert_eq!(schema.option("game", "exe").unwrap().raw, Some(Value::Null));
    let pc = schema.option("system", "prefix_command").unwrap();
    assert_eq!((pc.raw.as_ref(), pc.kind.as_deref()), (None, None));
    assert_eq!(pc.inherited_from.as_deref(), Some("runner"));
    let env = schema.option("system", "env").unwrap();
    assert_eq!(env.inherited.as_ref().unwrap()["A"].source, "system");
    let apply: ApplyReply = serde_json::from_value(json!({
        "status": "changed", "backup": "20261124T000000Z-001__a-1.yml",
        "file": {"path": "/g/a-1.yml", "sha256": "cd"}, "configpath": "a-1",
        "changes": {"game": {"args": ["-x", "-y"]}}, "helper_version": "1.0.0", "lutris_version": "0.5.22"
    }))
    .unwrap();
    let row = EditRow::from_apply(&apply, KEY, 900001, 7, Path::new("/d")).unwrap();
    assert_eq!(
        (row.result, row.at, row.configpath.as_str()),
        (EditResult::Ok, 7, "a-1")
    );
    assert!(
        row.backup_path
            .ends_with("/games/g1-00000000000000aa/20261124T000000Z-001__a-1.yml")
    );
    let same: ApplyReply = serde_json::from_value(
        json!({"status": "unchanged", "file": {"path": "/g/a-1.yml", "sha256": "cd"}}),
    )
    .unwrap();
    assert_eq!(
        EditRow::from_apply(&same, KEY, 900001, 7, Path::new("/d")),
        None
    );
}

/// The helper's own code writes the choices, [`OptionInfo::choices`] reads them. The reader once took them for pairs, and
/// no test had a list in it: every list of the launch options showed raw JSON, and no choice could be saved.
#[test]
fn choices_are_read_as_the_helper_writes_them() {
    let ask = "import json, sys; sys.path.insert(0, sys.argv[1]); \
               from lco_helper.lutris_side import choices_of; \
               lists = ([('Off', 'off'), ['Two', 2], ('None', None), 'on', ('alone',)], \
                        lambda: [('Called', 'c')], [], None); \
               rows = [{'option': 'k', 'choices': l} for l in lists] + [{'option': 'k'}]; \
               print(json.dumps([{'key': 'k', 'section': 'system', 'choices': choices_of(r, None)} for r in rows]))";
    let out = Command::new(PY)
        .args(["-I", "-B", "-c", ask])
        .arg(Path::new(REAL_HELPER).parent().unwrap())
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{said}");
    let rows: Vec<OptionInfo> = serde_json::from_slice(&out.stdout).unwrap();
    let read: Vec<Option<Vec<(&str, &Value)>>> = rows
        .iter()
        .map(|r| {
            let l = r.choices.as_ref()?.iter();
            Some(l.map(|c| (c.label.as_str(), &c.value)).collect())
        })
        .collect();
    assert_eq!(
        read,
        [
            Some(vec![
                ("Off", &json!("off")),
                ("Two", &json!(2)),
                ("None", &Value::Null),
                ("on", &json!("on")),
                ("alone", &json!("alone")),
            ]),
            Some(vec![("Called", &json!("c"))]),
            Some(vec![]),
            Some(vec![]),
            None,
        ]
    );
}

/// Spec 4.9 and 11 (L0): `apply` and `restore` write a game's yml only when the policy allows that game
/// and the live-round guard names it; otherwise no process is started at all.
#[test]
fn yml_writes_follow_the_policy_and_the_live_guard() {
    let fx = Fx::new();
    let ran = fx.p("ran");
    let body = format!(
        "open({:?}, 'a').write('x')\n{}",
        ran.to_string_lossy(),
        reply_py(
            r#"{"status": "unchanged", "file": {"path": "/g/a-1.yml", "sha256": "cd"}}"#,
            0
        )
    );
    let mut cmd = fx.fake(&body);
    let root = fx.p("data/lutris");
    let req = ApplyRequest {
        root: &root,
        lutris_id: 7,
        game_key: KEY,
        expect_sha256: "ab",
        changes: BTreeMap::new(),
        explicit_env: Vec::new(),
    };
    let real = WritePolicy::Real;
    // the policy says no: no helper process
    let off = WritePolicy::Off("demo world".into());
    assert_eq!(
        cmd.apply(&off, &req).unwrap_err(),
        HelperError::NotWritten("demo world".into())
    );
    assert!(matches!(
        cmd.restore(&off, &root, 7, KEY, "b.yml", "ab"),
        Err(HelperError::NotWritten(_))
    ));
    assert!(!ran.exists(), "a refused write started the helper");
    // the live round names another game, or none
    for guard in [
        LiveGuard::Game(8),
        LiveGuard::NoGame,
        LiveGuard::Invalid("x".into()),
    ] {
        cmd.live = guard;
        let e = cmd.apply(&real, &req).unwrap_err();
        assert!(e.cause().starts_with("not written: live round: "), "{e}");
        assert!(matches!(
            cmd.restore(&real, &root, 7, KEY, "b.yml", "ab"),
            Err(HelperError::NotWritten(_))
        ));
    }
    assert!(
        !ran.exists(),
        "a write the live guard refused started the helper"
    );
    // the named game, and an ordinary run: the call goes through
    for guard in [LiveGuard::Game(7), LiveGuard::Unset] {
        cmd.live = guard;
        assert_eq!(
            cmd.apply(&real, &req).unwrap().status,
            ApplyStatus::Unchanged
        );
    }
    assert_eq!(std::fs::read_to_string(&ran).unwrap(), "xx");
    // the command picks the guard up from the environment it was built in
    assert_eq!(
        HelperCmd::new(PY.into(), fx.p("x.py"), fx.p("data")).live,
        LiveGuard::from_env()
    );
}

/// Spec 10.8: the helper path the binary uses ([`helper_path`], through [`data_home_with`]) is the one
/// `scripts/install.sh --helper-path` prints, for the same environment (XDG_DATA_HOME absolute, relative and
/// unset). `install.sh` also asks the binary itself and refuses to install on a difference.
#[test]
fn core_helper_path_single_source() {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/install.sh");
    let cases: [(&str, Option<&str>); 4] = [
        ("/h/user", Some("/x/data")),
        ("/h/user", Some("relative/data")),
        ("/h/user", Some("")),
        ("/h/user", None),
    ];
    for (home, xdg) in cases {
        let mut cmd = std::process::Command::new("/bin/bash");
        cmd.arg(&script)
            .arg("--helper-path")
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", home);
        if let Some(x) = xdg {
            cmd.env("XDG_DATA_HOME", x);
        }
        let out = cmd.output().expect("bash runs install.sh");
        assert!(
            out.status.success(),
            "{xdg:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let printed = String::from_utf8(out.stdout).unwrap();
        let get = |k: &str| -> Option<OsString> {
            match k {
                "HOME" => Some(home.into()),
                "XDG_DATA_HOME" => xdg.map(OsString::from),
                _ => None,
            }
        };
        let binary = data_home_with(&get).join(HELPER_REL);
        assert_eq!(printed.trim_end(), binary.to_string_lossy(), "{xdg:?}");
        assert!(binary.ends_with("lutris-console/helper/lco_lutris_helper.py"));
    }
}

/// Spec 4.9, "A test run never starts the installed helper" (pa-leak): in a test run whose environment is
/// not a fixture's, the installed helper's command starts no process. A sentinel at the installed path is
/// never run and nothing is made under its data home (no `helper-cache`), every call says why
/// (`HelperError::Off`), `--check-helper` prints it, the journal is not read and `LCO_HELPER_CMD` does not
/// turn it back on. In a fixture's environment the fixture's own installed helper runs; outside test mode
/// the command is the installed helper under the data home. This crate's own tests are always a test run.
#[test]
fn core_helper_test_run_starts_nothing() {
    use crate::policy::{FixtureRoot, WritePolicy, find_marker, fixture_env_with, passwd_home};
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/lco-core-helper-tests");
    std::fs::create_dir_all(&base).unwrap();
    // a folder like the user's home: no marker in it or above it
    let plain = tempfile::Builder::new()
        .prefix("plain-")
        .tempdir_in(&base)
        .unwrap();
    std::fs::create_dir_all(plain.path().join("home")).unwrap();
    let fx = Fx::new();
    // a sentinel at the installed path: it only makes the file `ran` beside itself
    let sentinel = |data: &Path| {
        let p = data.join(HELPER_REL);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(
            &p,
            "import os\nopen(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'ran'), 'w').close()\n",
        )
        .unwrap();
        p.parent().unwrap().join("ran")
    };
    let ran_plain = sentinel(&plain.path().join("data"));
    let ran_fx = sentinel(&fx.p("data"));
    let env_of = |root: PathBuf| {
        move |k: &str| -> Option<OsString> {
            let d = match k {
                "HOME" => "home",
                "XDG_DATA_HOME" => "data",
                "XDG_CONFIG_HOME" => "config",
                "XDG_CACHE_HOME" => "cache",
                "XDG_STATE_HOME" => "state",
                _ => return None,
            };
            Some(root.join(d).into_os_string())
        }
    };
    let plain_env = env_of(plain.path().to_path_buf());
    let fx_env = env_of(fx.dir.path().to_path_buf());
    let passwd = passwd_home();
    let py = Some(Path::new(PY));

    // 1. a test run outside a fixture: no process, nothing made, every call says why
    let cmd = HelperCmd::installed_with(py, true, &plain_env, passwd.as_deref());
    let why = cmd
        .off
        .clone()
        .expect("a test run outside a fixture got a helper");
    assert!(
        why.starts_with("a test run outside a fixture: HOME "),
        "{why}"
    );
    let home_data = data_home_with(&plain_env);
    assert!(
        !cmd.script.starts_with(&home_data) && !cmd.data_home.starts_with(&home_data),
        "{cmd:?}"
    );
    let off = HelperError::Off(why.clone());
    let root = plain.path().join("data/lutris");
    assert_eq!(cmd.info().unwrap_err(), off);
    assert_eq!(
        check_helper(&cmd).unwrap_err(),
        format!("the helper is not started: {why}")
    );
    assert_eq!(cmd.schema(&root, 900_001).unwrap_err(), off);
    assert_eq!(cmd.list_backups(&root, 900_001, KEY).unwrap_err(), off);
    let req = ApplyRequest {
        root: &root,
        lutris_id: 900_001,
        game_key: KEY,
        expect_sha256: "ab",
        changes: BTreeMap::new(),
        explicit_env: Vec::new(),
    };
    // a policy that allows the write still starts nothing
    assert_eq!(cmd.apply(&WritePolicy::Real, &req).unwrap_err(), off);
    // an open save in that home's journal is not read
    let journal = journal_dir_in(&home_data);
    std::fs::create_dir_all(&journal).unwrap();
    std::fs::write(
        journal.join(format!("{KEY}.jsonl")),
        "{\"state\":\"begin\",\"id\":\"a\"}\n",
    )
    .unwrap();
    assert_eq!(reconcile_journal(&cmd, &root, None).unwrap_err(), off);
    // the test-only fake helper does not turn it back on, even on a fixture
    let lutris = fx.p("data/lutris").canonicalize().unwrap();
    let fixture = WritePolicy::Fixture(FixtureRoot {
        marker: find_marker(&lutris).expect("the fixture's marker"),
        root: lutris,
    });
    let fake = fx.p("fake.py");
    let mut with_fake = cmd.clone();
    assert!(!with_fake.use_test_helper(&fixture, &|k| {
        (k == ENV_HELPER_CMD).then(|| fake.clone().into_os_string())
    }));
    assert_eq!(with_fake.off, cmd.off);
    assert_eq!(with_fake.info().unwrap_err(), off);
    assert!(
        !ran_plain.exists(),
        "the installed helper of a plain home ran"
    );
    assert!(
        !home_data.join(CONSOLE_REL).join(HELPER_CACHE).exists(),
        "a cache folder was made in a plain home"
    );

    // 2. a test run in a fixture's environment keeps the fixture's installed helper
    assert!(fixture_env_with(&fx_env, passwd.as_deref()).is_ok());
    let mut cmd = HelperCmd::installed_with(py, true, &fx_env, passwd.as_deref());
    assert_eq!(cmd.off, None);
    assert_eq!(cmd.script, fx.p("data").join(HELPER_REL));
    fx.isolate(&mut cmd);
    assert!(
        matches!(
            cmd.info(),
            Err(HelperError::NoReply {
                status: Some(0),
                ..
            })
        ),
        "the sentinel gives no reply"
    );
    assert!(ran_fx.exists(), "the fixture's helper did not run");

    // 3. outside test mode: the console's command, the installed helper under the data home
    let cmd = HelperCmd::installed_with(py, false, &plain_env, passwd.as_deref());
    assert_eq!(cmd.off, None);
    assert_eq!(cmd.script, home_data.join(HELPER_REL));

    // 4. this crate's own tests are a test run, whatever test mode the caller passes
    let cmd = HelperCmd::installed(None, false);
    match fixture_env_with(&|k| std::env::var_os(k), passwd.as_deref()) {
        Err(_) => {
            assert!(cmd.off.is_some(), "a unit test got the installed helper");
            assert!(!cmd.script.starts_with(data_home()), "{cmd:?}");
        }
        // a test run inside a fixture (tests/bench/isolate.sh) keeps the fixture's helper
        Ok(m) => assert!(cmd.script.starts_with(&m.dir), "{cmd:?}"),
    }

    // 5. what makes an environment a fixture's
    assert_eq!(
        fixture_env_with(&|_| None, passwd.as_deref()).unwrap_err(),
        "HOME is not set"
    );
    let one_outside = |k: &str| match k {
        "XDG_CONFIG_HOME" => Some(plain.path().join("config").into_os_string()),
        _ => fx_env(k),
    };
    let e = fixture_env_with(&one_outside, passwd.as_deref()).unwrap_err();
    assert!(e.starts_with("XDG_CONFIG_HOME="), "{e}");
    let relative = |k: &str| match k {
        "XDG_CACHE_HOME" => Some(OsString::from("cache")),
        _ => fx_env(k),
    };
    assert!(fixture_env_with(&relative, passwd.as_deref()).is_err());
    // a marker in the passwd home is never seen (here the fixture folder plays the passwd home)
    assert!(fixture_env_with(&fx_env, Some(fx.dir.path())).is_err());
    // the default folders under HOME count too: one that is a link out of the fixture refuses
    let home_only = |k: &str| (k == "HOME").then(|| fx.p("home").into_os_string());
    assert!(fixture_env_with(&home_only, passwd.as_deref()).is_ok());
    std::fs::create_dir_all(plain.path().join("cache")).unwrap();
    std::os::unix::fs::symlink(plain.path().join("cache"), fx.p("home/.cache")).unwrap();
    let e = fixture_env_with(&home_only, passwd.as_deref()).unwrap_err();
    assert!(e.starts_with("HOME/.cache is not inside"), "{e}");
}

/// The part "lutris" can be exchanged while the console runs: the next call goes to the helper of the version in use.
#[test]
fn the_helper_of_the_lutris_in_use_is_asked() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("data");
    let put = |p: &Path, name: &str| {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(
            p,
            format!("print('LCO1 {{\"ok\": true, \"who\": \"{name}\"}}')\n"),
        )
        .unwrap();
    };
    let first = tmp.path().join("first.py");
    put(&first, "first");
    let mut cmd = HelperCmd::new("/usr/bin/python3".into(), first, home.clone());
    let who = |c: &HelperCmd| {
        let r = c.run(&json!({"method": "info"})).unwrap();
        r.reply.unwrap()["who"].as_str().unwrap().to_string()
    };
    put(&home.join(PART_REL), "part");
    // one that a test or a developer names stays
    assert_eq!(who(&cmd), "first");
    cmd.follow = true;
    assert_eq!(who(&cmd), "part");
}
