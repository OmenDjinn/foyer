//! The `lco-ext` binary: check, run, pack, install, list, enable, disable, remove; and the
//! process-group guarantees when the host itself is killed.

mod common;
use common::*;
use lco_ext::HostPaths;
use lco_ext::host::{ExtHost, HostConfig};
use serde_json::{Value, json};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

/// Like [`bin`], but its scratch folder is this test's own, so a leftover check sees only what
/// this test's runs made.
fn bin_in(tmp: &Path) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_lco-ext"));
    c.env("TMPDIR", tmp);
    c
}

fn example() -> std::path::PathBuf {
    repo_root().join("extensions/examples/hello-metadata")
}

#[test]
fn check_reports_each_problem_with_its_field_and_sets_the_exit_code() {
    let (rc, out, _) = run(bin().args(["check"]).arg(example()));
    assert_eq!(rc, 0, "{out}");
    assert!(out.contains("ok: dev.example.hello-metadata 0.1.0"));
    let d = tempfile::tempdir_in(scratch()).unwrap();
    std::fs::write(
        d.path().join("extension.toml"),
        "id = \"x\"\nname = \"x\"\nversion = \"1\"\napi = \"1\"\nkinds = [\"metadata\"]\n",
    )
    .unwrap();
    let (rc, out, _) = run(bin().args(["check", "--json"]).arg(d.path()));
    assert_eq!(rc, 1);
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["ok"], false);
    assert!(
        v["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .any(|x| x["path"] == "/id")
    );
    assert!(
        v["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .any(|x| x["message"].as_str().unwrap().contains("run"))
    );
}

#[test]
fn run_makes_the_handshake_and_prints_the_result_and_the_log() {
    let tmp = tempfile::tempdir_in(scratch()).unwrap();
    let (rc, out, err) = run(bin_in(tmp.path())
        .args(["run", "--yes"])
        .arg(example())
        .args([
            "--call",
            "metadata.get",
            "--params",
            r#"{"game":{"key":"g1-1","name":"Tetris"}}"#,
        ]));
    assert_eq!(rc, 0, "{err}");
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(
        v["result"]["fields"]["x.dev.example.hello-metadata.note"]["value"],
        "Hello, Tetris!"
    );
    assert!(
        err.contains("capabilities: actions.invoke, event.game.stopped, metadata.get"),
        "{err}"
    );
    // an unknown method is refused before it reaches the extension
    let (rc, out, _) = run(bin_in(tmp.path())
        .args(["run", "--yes"])
        .arg(example())
        .args(["--call", "library.list"]));
    assert_eq!(rc, 1);
    assert!(out.contains("does not implement library.list"), "{out}");
    // a setting is applied before the call
    let (_, out, _) = run(bin_in(tmp.path())
        .args(["run", "--yes"])
        .arg(example())
        .args([
            "--call",
            "metadata.get",
            "--params",
            r#"{"game":{"name":"Z"}}"#,
            "--setting",
            "greeting=Hej",
        ]));
    assert!(out.contains("Hej, Z!"), "{out}");
    // the scratch folder is gone
    let leftover: Vec<_> = std::fs::read_dir(tmp.path())
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("lco-ext-run-"))
        .collect();
    assert!(leftover.is_empty(), "scratch folders left: {leftover:?}");
}

#[test]
fn run_answers_http_from_the_fixture_and_never_uses_the_network() {
    let d = tempfile::tempdir_in(scratch()).unwrap();
    let dir = fake("t.fx")
        .tail("[permissions]\nnetwork = [\"api.example.test\"]")
        .write_into(d.path());
    let fx = d.path().join("fixture.json");
    std::fs::write(
        &fx,
        json!({"https://api.example.test/data": {"status": 200, "body": "from the fixture"}})
            .to_string(),
    )
    .unwrap();
    let call = |url: &str| {
        let params = json!({"game": {"name": "__call__"}, "cmd": {"method": "host.http", "params": {"url": url}}}).to_string();
        let (rc, out, err) = run(bin()
            .args(["run", "--yes"])
            .arg(&dir)
            .args(["--call", "metadata.get", "--params", &params, "--fixture"])
            .arg(&fx));
        (
            rc,
            serde_json::from_str::<Value>(&out).unwrap_or(Value::Null),
            err,
        )
    };
    let (rc, v, _) = call("https://api.example.test/data?cache=bust");
    assert_eq!(rc, 0);
    assert_eq!(v["result"]["raw"]["result"]["body"], "from the fixture");
    let (_, v, _) = call("https://api.example.test/other");
    let msg = v["result"]["raw"]["error"]["message"].as_str().unwrap();
    assert!(msg.contains("no fixture"), "{msg}");
}

#[test]
fn pack_install_list_disable_enable_remove_with_a_private_root() {
    let root = tempfile::tempdir_in(scratch()).unwrap();
    let r = root.path();
    let lcox = r.join("hello.lcox");
    let (rc, out, _) = run(bin().args(["pack"]).arg(example()).arg("-o").arg(&lcox));
    assert_eq!(rc, 0, "{out}");
    assert!(out.contains("2 files"), "{out}");
    // install shows the consent screen and refuses without --yes when not on a terminal
    let (rc, out, err) = run(bin()
        .arg("--root")
        .arg(r)
        .arg("install")
        .arg(&lcox)
        .stdin(Stdio::null()));
    assert_eq!(rc, 1, "{out}{err}");
    assert!(
        out.contains("Opens links in your browser: store.steampowered.com")
            && !out.contains("Can contact")
            && (out.contains("normal program") || out.contains("runs in a sandbox")),
        "{out}"
    );
    assert!(
        !r.join("data/extensions/dev.example.hello-metadata")
            .exists(),
        "nothing installed without consent"
    );
    let (rc, out, _) = run(bin()
        .arg("--root")
        .arg(r)
        .arg("install")
        .arg(&lcox)
        .arg("--yes"));
    assert_eq!(rc, 0, "{out}");
    assert!(
        r.join("data/extensions/dev.example.hello-metadata/main.py")
            .exists()
    );
    let (_, out, _) = run(bin().arg("--root").arg(r).arg("list"));
    assert!(
        out.contains("dev.example.hello-metadata") && out.contains("ready"),
        "{out}"
    );
    let (rc, _, _) = run(bin()
        .arg("--root")
        .arg(r)
        .args(["disable", "dev.example.hello-metadata"]));
    assert_eq!(rc, 0);
    let (_, out, _) = run(bin().arg("--root").arg(r).arg("list"));
    assert!(out.contains("off"), "{out}");
    // consent persists, so enable needs no question
    let (rc, out, _) = run(bin()
        .arg("--root")
        .arg(r)
        .args(["enable", "dev.example.hello-metadata"])
        .stdin(Stdio::null()));
    assert_eq!(rc, 0, "{out}");
    let (_, out, _) = run(bin().arg("--root").arg(r).args(["list", "--json"]));
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v[0]["status"], "ready");
    let (rc, _, _) = run(bin()
        .arg("--root")
        .arg(r)
        .args(["remove", "dev.example.hello-metadata"]));
    assert_eq!(rc, 0);
    assert!(
        !r.join("data/extensions/dev.example.hello-metadata")
            .exists()
    );
    let (_, out, _) = run(bin().arg("--root").arg(r).arg("list"));
    assert!(out.contains("no extensions found"));
}

/// r-final: `lco-ext remove` could not reach a keyring (the default store is unavailable) and said
/// nothing. The example has a secret setting, so the keys it might have in the keyring are named.
#[test]
fn remove_says_that_saved_keys_may_still_be_in_the_keyring_when_it_cannot_reach_it() {
    let root = tempfile::tempdir_in(scratch()).unwrap();
    let r = root.path();
    let lcox = r.join("hello.lcox");
    let (rc, out, _) = run(bin().args(["pack"]).arg(example()).arg("-o").arg(&lcox));
    assert_eq!(rc, 0, "{out}");
    let (rc, out, _) = run(bin()
        .arg("--root")
        .arg(r)
        .arg("install")
        .arg(&lcox)
        .arg("--yes"));
    assert_eq!(rc, 0, "{out}");
    let (rc, out, err) = run(bin()
        .arg("--root")
        .arg(r)
        .args(["remove", "dev.example.hello-metadata"]));
    assert_eq!(rc, 0, "{out}{err}");
    assert!(out.contains("removed dev.example.hello-metadata"), "{out}");
    assert!(
        err.contains(
            "warning: Saved keys of dev.example.hello-metadata may still be in the system keyring"
        ),
        "{err}"
    );
}

fn read_pids(p: &Path) -> Option<(i32, i32, i32)> {
    let t = std::fs::read_to_string(p).ok()?;
    let v: Vec<i32> = t
        .split_whitespace()
        .filter_map(|x| x.parse().ok())
        .collect();
    (v.len() == 3).then(|| (v[0], v[1], v[2]))
}

#[test]
fn killing_the_host_takes_the_extension_with_it_and_the_next_start_sweeps_its_children() {
    let d = tempfile::tempdir_in(scratch()).unwrap();
    let pidfile = d.path().join("ext.pid");
    let dir = fake("t.kh")
        .flags("grandchild_on_start")
        .env("FAKE_PIDFILE", pidfile.to_str().unwrap())
        .tail("[limits]\nrequest_timeout_s = 60")
        .write_into(d.path());
    let params = json!({"game": {"name": "__hang__"}}).to_string();
    // the fake writes its own pid: with the sandbox's pid namespace that is not the real one, so
    // this test (the sweep after a killed host) runs the plain path
    let mut cli = bin()
        .env("LCO_EXT_SANDBOX", "off")
        .args(["run", "--yes"])
        .arg(&dir)
        .args(["--call", "metadata.get", "--params", &params])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let cli_pid = cli.id();
    assert!(
        wait_until(Duration::from_secs(10), || read_pids(&pidfile).is_some()
            && Path::new(&format!("{}.gc", pidfile.display())).exists()),
        "extension did not start"
    );
    let (ext_pid, ppid, pgid) = read_pids(&pidfile).unwrap();
    assert_eq!(ppid as u32, cli_pid, "the extension is the CLI's child");
    assert_eq!(pgid, ext_pid, "own process group");
    let gc: i32 = std::fs::read_to_string(format!("{}.gc", pidfile.display()))
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    assert!(pid_alive(ext_pid) && pid_alive(gc));
    // the host is killed hard: no cleanup code runs
    cli.kill().unwrap();
    let _ = cli.wait();
    assert!(
        wait_until(Duration::from_secs(5), || !pid_alive(ext_pid)),
        "the extension outlived its host (parent-death signal)"
    );
    // a program the extension started is not covered by the parent-death signal...
    assert!(
        pid_alive(gc),
        "(documented) a grandchild survives a killed host until the next start"
    );
    // ...so the next host start sweeps the group recorded in the runtime folder
    let root = scratch().join(format!("lco-ext-run-{cli_pid}"));
    assert!(
        root.join("run/ext-pids/t.kh.pid").exists(),
        "pid file recorded"
    );
    let mut cfg = HostConfig::new(HostPaths::under(&root));
    cfg.scheduler_workers = 1;
    let host = ExtHost::new(cfg).unwrap();
    assert!(
        wait_until(Duration::from_secs(5), || !pid_alive(gc)),
        "the stale group was not swept"
    );
    assert!(!root.join("run/ext-pids/t.kh.pid").exists());
    host.shutdown();
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_pid_file_with_a_reused_number_is_not_a_reason_to_kill_anything() {
    let d = tempfile::tempdir_in(scratch()).unwrap();
    let paths = HostPaths::under(d.path());
    std::fs::create_dir_all(paths.pid_dir()).unwrap();
    // this very process, with a wrong start time
    std::fs::write(
        paths.pid_dir().join("x.pid"),
        format!("{} 1\n", std::process::id()),
    )
    .unwrap();
    std::fs::write(paths.pid_dir().join("junk.pid"), "not numbers").unwrap();
    let killed = lco_ext::supervisor::sweep_stale(&paths.pid_dir());
    assert!(killed.is_empty());
    assert!(
        std::fs::read_dir(paths.pid_dir()).unwrap().next().is_none(),
        "stale files removed"
    );
}

/// r-final: a pid file with group 0 (our own group), 1, a negative number, our own group or start
/// time 0 must signal nothing and be removed. The old sweep sent SIGTERM and SIGKILL to the
/// caller's own group for `0 0`.
#[test]
fn a_pid_file_with_a_group_that_is_not_an_extensions_signals_nothing() {
    let d = tempfile::tempdir_in(scratch()).unwrap();
    let paths = HostPaths::under(d.path());
    std::fs::create_dir_all(paths.pid_dir()).unwrap();
    let own = nix::unistd::getpgrp().as_raw();
    for (name, body) in [
        ("zero.pid", "0 0".to_string()),
        ("one.pid", "1 0".to_string()),
        ("neg.pid", "-5 3".to_string()),
        ("zero-start.pid", format!("{} 0", std::process::id())),
        ("own-group.pid", format!("{own} 12345")),
    ] {
        std::fs::write(paths.pid_dir().join(name), body).unwrap();
    }
    let killed = lco_ext::supervisor::sweep_stale(&paths.pid_dir());
    // still alive to say so: nothing signalled this process's group
    assert!(killed.is_empty(), "{killed:?}");
    assert!(
        std::fs::read_dir(paths.pid_dir()).unwrap().next().is_none(),
        "the files are removed"
    );
}

#[test]
fn environment_filter_unit() {
    let vars = [
        "PATH=/bin",
        "HOME=/h",
        "LANG=en",
        "LC_ALL=C",
        "TZ=UTC",
        "XDG_DATA_HOME=/d",
        "XDG_SESSION_ID=3",
        "XDG_RUNTIME_DIR=/run/user/1000",
        "XDG_VTNR=2",
        "DISPLAY=:0",
        "WAYLAND_DISPLAY=w",
        "DBUS_SESSION_BUS_ADDRESS=x",
        "SLINT_BACKEND=y",
        "LCO_SECRET=z",
        "LD_PRELOAD=/x.so",
        "SSH_AUTH_SOCK=/s",
        "AWS_SECRET_ACCESS_KEY=k",
    ]
    .iter()
    .map(|s| {
        s.split_once('=')
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .unwrap()
    });
    let kept: Vec<String> = lco_ext::supervisor::base_env(vars)
        .into_iter()
        .map(|(k, _)| k)
        .collect();
    assert_eq!(
        kept,
        vec!["PATH", "HOME", "LANG", "LC_ALL", "TZ", "XDG_DATA_HOME"]
    );
}

#[test]
fn run_asks_before_it_starts_anything_and_refuses_without_a_terminal() {
    let tmp = tempfile::tempdir_in(scratch()).unwrap();
    let (rc, out, err) = run(bin_in(tmp.path())
        .args(["run"])
        .arg(example())
        .args(["--call", "metadata.get"])
        .stdin(Stdio::null()));
    assert_eq!(rc, 1, "{out} {err}");
    assert!(err.contains("not a terminal: pass --yes"), "{err}");
    assert!(
        err.contains("not in a sandbox") || err.contains("bubblewrap sandbox"),
        "the notice is printed: {err}"
    );
    assert!(out.is_empty(), "nothing was started: {out}");
}

#[test]
fn the_example_answers_errors_with_the_right_codes() {
    let tmp = tempfile::tempdir_in(scratch()).unwrap();
    let call = |method: &str, params: &str| {
        let (rc, out, err) = run(bin_in(tmp.path())
            .args(["run", "--yes"])
            .arg(example())
            .args(["--call", method, "--params", params]));
        (
            rc,
            serde_json::from_str::<Value>(&out).unwrap_or(Value::Null),
            err,
        )
    };
    let (rc, v, err) = call(
        "actions.invoke",
        r#"{"action_id":"say-hello","game":{"name":"A"}}"#,
    );
    assert_eq!(rc, 0, "{err}");
    assert_eq!(v["result"]["toast"]["kind"], "ok");
    // an unknown action id is bad params, and does not turn the capability off
    let (rc, v, _) = call(
        "actions.invoke",
        r#"{"action_id":"nope","game":{"name":"A"}}"#,
    );
    assert_eq!(rc, 1);
    assert_eq!(v["error"]["rpc"], -32602, "{v}");
    // missing params are bad params (-32602), never "method not found" or an internal error
    let (rc, v, _) = call("metadata.get", "{}");
    assert_eq!(rc, 1);
    assert_eq!(
        v["error"]["rpc"], -32602,
        "missing params are bad params: {v}"
    );
    assert!(
        v["error"]["message"].as_str().unwrap().contains("game"),
        "{v}"
    );
}

#[test]
fn the_protondb_example_runs_against_its_fixture() {
    let dir = repo_root().join("extensions/examples/protondb-tier");
    let tmp = tempfile::tempdir_in(scratch()).unwrap();
    let (rc, out, _) = run(bin_in(tmp.path()).args(["check"]).arg(&dir));
    assert_eq!(rc, 0, "{out}");
    let (rc, out, err) = run(bin_in(tmp.path())
        .args(["run", "--yes"])
        .arg(&dir)
        .args([
            "--call",
            "metadata.get",
            "--params",
            r#"{"game":{"name":"Elden Ring"},"known":{"steam_appid":"1245620"}}"#,
            "--fixture",
        ])
        .arg(dir.join("fixture.json")));
    assert_eq!(rc, 0, "{err}");
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(
        v["result"]["fields"]["protondb_tier"]["value"], "gold",
        "{v}"
    );
    // 429 is rate limited, a server error is unavailable, 404 is not found, a bad id is not asked
    for (appid, want) in [("2", -32003), ("3", -32004)] {
        let (rc, out, _) = run(bin_in(tmp.path())
            .args(["run", "--yes"])
            .arg(&dir)
            .args([
                "--call",
                "metadata.get",
                "--params",
                &format!(r#"{{"game":{{"name":"X"}},"known":{{"steam_appid":"{appid}"}}}}"#),
                "--fixture",
            ])
            .arg(dir.join("fixture.json")));
        assert_eq!(rc, 1, "{out}");
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["error"]["rpc"], want, "appid {appid}: {v}");
    }
    for appid in ["4", "12/../x"] {
        let (rc, out, _) = run(bin_in(tmp.path())
            .args(["run", "--yes"])
            .arg(&dir)
            .args([
                "--call",
                "metadata.get",
                "--params",
                &format!(r#"{{"game":{{"name":"X"}},"known":{{"steam_appid":"{appid}"}}}}"#),
                "--fixture",
            ])
            .arg(dir.join("fixture.json")));
        assert_eq!(rc, 0, "{out}");
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["result"]["not_found"], true, "appid {appid}: {v}");
    }
    // a game without a Steam id is "not found", not an invented tier
    let (_, out, _) = run(bin_in(tmp.path()).args(["run", "--yes"]).arg(&dir).args([
        "--call",
        "metadata.get",
        "--params",
        r#"{"game":{"name":"X"}}"#,
    ]));
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["result"]["not_found"], true, "{v}");
}

#[test]
fn a_pid_file_is_removed_only_by_the_group_it_names() {
    let d = tempfile::tempdir_in(scratch()).unwrap();
    let f = d.path().join("x.pid");
    std::fs::write(&f, "4242 99\n").unwrap();
    lco_ext::supervisor::remove_pid_file_if_mine(&f, 777);
    assert!(f.exists(), "another group's stop deleted the file");
    lco_ext::supervisor::remove_pid_file_if_mine(&f, 4242);
    assert!(!f.exists());
}

// ---- r11-SS-9: a second process never migrates, recovers or writes state.db -----------------

/// Holds the runtime folder's host lock like a running console does.
fn hold_host_lock(root: &Path) -> std::fs::File {
    use std::os::fd::AsRawFd;
    let paths = HostPaths::under(root);
    std::fs::create_dir_all(&paths.runtime_root).unwrap();
    let f = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(paths.runtime_root.join("host.lock"))
        .unwrap();
    assert_eq!(
        unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) },
        0
    );
    f
}

#[test]
fn a_second_host_does_not_recover_a_damaged_state_db_it_may_not_own() {
    let tmp = tempfile::tempdir_in(scratch()).unwrap();
    let paths = HostPaths::under(tmp.path());
    std::fs::create_dir_all(paths.state_db().parent().unwrap()).unwrap();
    let junk = b"this is definitely not a sqlite database, it is long enough to have a header.....";
    std::fs::write(paths.state_db(), junk).unwrap();
    let _lock = hold_host_lock(tmp.path());
    // phase 4 (spec 4.6, R3-3): the host lock no longer decides who owns state.db; a host that is
    // not the schema owner (it does not hold the app lock) never recovers it
    let mut cfg = HostConfig::new(paths.clone());
    cfg.schema_owner = false;
    let r = ExtHost::new(cfg);
    assert!(
        r.is_err(),
        "the second host must not take over a file it cannot read"
    );
    assert_eq!(
        std::fs::read(paths.state_db()).unwrap(),
        junk,
        "file untouched"
    );
    let bad = std::fs::read_dir(paths.state_db().parent().unwrap())
        .unwrap()
        .flatten()
        .any(|e| e.file_name().to_string_lossy().contains(".bad"));
    assert!(!bad, "nothing moved aside");
}

/// r2b-ext-1-5: a host that started while another process held the runtime lock ran nothing and
/// said nothing, for the whole session. It now says it is not the owner and takes the lock when
/// the other process lets go.
#[test]
fn a_host_without_the_runtime_lock_says_so_and_takes_it_when_the_other_process_ends() {
    let tmp = tempfile::tempdir_in(scratch()).unwrap();
    let paths = HostPaths::under(tmp.path());
    let lock = hold_host_lock(tmp.path());
    let host = ExtHost::new(HostConfig::new(paths)).unwrap();
    assert!(!host.is_owner(), "another process holds the lock");
    std::thread::sleep(Duration::from_millis(2500));
    assert!(!host.is_owner(), "still held: still not the owner");
    drop(lock);
    assert!(
        wait_until(Duration::from_secs(8), || host.is_owner()),
        "the lock was not taken after the other process let go"
    );
    host.shutdown();
}

#[test]
fn a_second_host_does_not_migrate_an_old_state_db() {
    let tmp = tempfile::tempdir_in(scratch()).unwrap();
    let paths = HostPaths::under(tmp.path());
    std::fs::create_dir_all(paths.state_db().parent().unwrap()).unwrap();
    {
        let c = rusqlite::Connection::open(paths.state_db()).unwrap();
        c.execute_batch(lco_state::db::MIGRATIONS[0].2).unwrap();
    }
    let before = std::fs::read(paths.state_db()).unwrap();
    let _lock = hold_host_lock(tmp.path());
    // phase 4 (spec 4.6, R3-3): not the schema owner (no app lock) means no migration
    let mut cfg = HostConfig::new(paths.clone());
    cfg.schema_owner = false;
    let err = ExtHost::new(cfg).err().expect("refused");
    assert!(err.contains(lco_ext::host::START_CONSOLE_FIRST), "{err}");
    assert_eq!(std::fs::read(paths.state_db()).unwrap(), before);
}

#[test]
fn the_first_host_upgrades_an_old_state_db_but_a_reading_one_does_not() {
    // r24-RE-1 (changed on purpose): a read-only host never upgrades or recovers the file,
    // even when it is the lock owner; a normal host does
    let tmp = tempfile::tempdir_in(scratch()).unwrap();
    let paths = HostPaths::under(tmp.path());
    std::fs::create_dir_all(paths.state_db().parent().unwrap()).unwrap();
    {
        let c = rusqlite::Connection::open(paths.state_db()).unwrap();
        c.execute_batch(lco_state::db::MIGRATIONS[0].2).unwrap();
    }
    let mut cfg = HostConfig::new(paths.clone());
    cfg.state_read_only = true;
    assert!(
        ExtHost::new(cfg).is_err(),
        "a reading host leaves an old file alone"
    );
    // the failed host above may still be letting go of its runtime lock: wait for a condition
    let mut host = None;
    let mut last = String::new();
    assert!(
        wait_until(Duration::from_secs(5), || {
            match ExtHost::new(HostConfig::new(paths.clone())) {
                Ok(h) => {
                    host = Some(h);
                    true
                }
                Err(e) => {
                    last = e;
                    false
                }
            }
        }),
        "the owner upgrades: {last}"
    );
    let host = host.unwrap();
    assert!(host.with_state(|s| s.version().unwrap()) >= 3);
}

#[test]
fn list_works_on_a_state_db_that_cannot_be_written() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = tempfile::tempdir_in(scratch()).unwrap();
    let root = tmp.path().join("root");
    let (rc, out, err) = run(bin_in(tmp.path())
        .args(["--root"])
        .arg(&root)
        .args(["install", "--yes"])
        .arg(example()));
    assert_eq!(rc, 0, "{out}{err}");
    let db = HostPaths::under(&root).state_db();
    // a file the process may not write: a command that opened it read-write would fail
    std::fs::set_permissions(&db, std::fs::Permissions::from_mode(0o444)).unwrap();
    let (rc, out, err) = run(bin_in(tmp.path())
        .args(["--root"])
        .arg(&root)
        .args(["list", "--json"]));
    assert_eq!(rc, 0, "{out}{err}");
    let v: Value = serde_json::from_str(&out).unwrap();
    assert!(
        v.as_array()
            .unwrap()
            .iter()
            .any(|e| e["id"] == "dev.example.hello-metadata"),
        "{out}"
    );
    // and it did say the truth about the state: the extension is on
    assert!(
        v.as_array()
            .unwrap()
            .iter()
            .any(|e| e["enabled"] == true || e["status"] == "ready" || e["status"] == "Ready"),
        "{out}"
    );
}

#[test]
fn list_creates_no_cache_runtime_folder_or_lock() {
    // r2 final: `list` is documented as read-only; it used to create cache.db and host.lock
    let tmp = tempfile::tempdir_in(scratch()).unwrap();
    let root = tmp.path().join("root");
    let (rc, out, err) = run(bin_in(tmp.path())
        .args(["--root"])
        .arg(&root)
        .args(["install", "--yes"])
        .arg(example()));
    assert_eq!(rc, 0, "{out}{err}");
    let p = HostPaths::under(&root);
    for d in [&p.cache_root, &p.runtime_root] {
        let _ = std::fs::remove_dir_all(d);
    }
    let (rc, out, err) = run(bin_in(tmp.path())
        .args(["--root"])
        .arg(&root)
        .args(["list", "--json"]));
    assert_eq!(rc, 0, "{out}{err}");
    assert!(out.contains("dev.example.hello-metadata"), "{out}");
    assert!(
        !p.cache_root.exists(),
        "no cache folder: {:?}",
        p.cache_root
    );
    assert!(
        !p.runtime_root.exists(),
        "no runtime folder or lock: {:?}",
        p.runtime_root
    );
}

#[test]
fn a_read_only_host_cannot_change_state() {
    let e = env();
    fake("t.ro").activate(&e);
    let mut cfg = HostConfig::new(e.paths.clone());
    cfg.state_read_only = true;
    // the first host (e.host) holds the lock, so this one is a second host
    let ro = ExtHost::new(cfg).unwrap();
    assert!(ro.state_is_read_only());
    assert!(
        ro.enable("t.ro").is_err(),
        "a read-only host cannot turn an extension on"
    );
    assert!(ro.list().iter().any(|i| i.id == "t.ro"));
}

#[test]
fn the_hello_example_survives_a_bad_line_and_ignores_a_secret_marker() {
    // r24-DX-13 / DX-16: a line that is not JSON gets -32700 and the process carries on
    use std::io::{BufRead, BufReader, Write};
    let dir = repo_root().join("extensions/examples/hello-metadata");
    let mut child = std::process::Command::new("python3")
        .arg("main.py")
        .current_dir(&dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let mut ask = |line: &str| -> serde_json::Value {
        writeln!(stdin, "{line}").unwrap();
        stdin.flush().unwrap();
        let mut l = String::new();
        out.read_line(&mut l).unwrap();
        serde_json::from_str(&l).unwrap_or_else(|_| panic!("not JSON: {l:?}"))
    };
    let bad = ask("this is { not json");
    assert_eq!(bad["error"]["code"], -32700, "{bad}");
    let init = ask(
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"settings":{"greeting":"Hi","api_key":{"secret":true}}}}"#,
    );
    assert_eq!(init["result"]["protocol"], "1.0", "{init}");
    let meta = ask(
        r#"{"jsonrpc":"2.0","id":2,"method":"metadata.get","params":{"game":{"name":"Tetris"}}}"#,
    );
    assert_eq!(
        meta["result"]["fields"]["x.dev.example.hello-metadata.note"]["value"], "Hi, Tetris!",
        "{meta}"
    );
    let _ = child.kill();
    let _ = child.wait();
}

#[test]
fn the_hello_example_asks_for_no_network() {
    // r24-DX-16: nothing in it uses the network, so the consent screen has no network line
    let m = lco_ext::manifest::check_dir(&repo_root().join("extensions/examples/hello-metadata"));
    let m = m.manifest.expect("valid");
    assert!(
        m.permissions.network.is_empty(),
        "{:?}",
        m.permissions.network
    );
}
