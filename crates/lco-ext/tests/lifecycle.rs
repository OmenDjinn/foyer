//! Process lifecycle with the fake extension: handshake, timeouts, kill, crash isolation,
//! backoff, crash loops, grandchildren, idle stop, consent, API refusal, unknown fields.

mod common;
use common::*;
use lco_ext::CallError;
use lco_ext::host::ExtStatus;
use serde_json::json;
use std::time::{Duration, Instant};

#[test]
fn handshake_capabilities_and_a_call() {
    let e = env();
    fake("t.hand")
        .flags("dump_env")
        .tail("[limits]\nrequest_timeout_s = 5")
        .activate(&e);
    let v = call_meta(&e, "t.hand", "Tetris").unwrap();
    assert_eq!(v["fields"]["x.t.hand.note"]["value"], "Hello, Tetris!");
    let info = e.host.info("t.hand").unwrap();
    assert!(info.running);
    assert!(info.capabilities.contains(&"metadata.get".to_string()));
    assert_eq!(read_data(&e, "t.hand", "initialized.log").trim(), "yes");
    // initialize carried the documented shape
    let init: serde_json::Value =
        serde_json::from_str(&read_data(&e, "t.hand", "init.json")).unwrap();
    // the host speaks protocol 1.3 (protocol.md 13; phase 4 brought 1.1)
    assert_eq!(init["protocol"], "1.3");
    assert_eq!(init["protocol"], lco_ext::PROTOCOL);
    assert_eq!(init["extension"]["id"], "t.hand");
    assert!(
        init["host_methods"]
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m == "host.http")
    );
    assert_eq!(init["locale"], "en");
    assert!(init["secrets_set"].as_array().unwrap().is_empty());
    // environment: LCO_EXT_* present, display and bus variables absent
    let env: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(&read_data(&e, "t.hand", "env.json")).unwrap();
    for k in [
        "LCO_EXT_ID",
        "LCO_EXT_API",
        "LCO_EXT_DIR",
        "LCO_EXT_DATA_DIR",
        "LCO_EXT_CACHE_DIR",
        "LCO_LOCALE",
        "PATH",
        "HOME",
    ] {
        assert!(env.contains_key(k), "missing {k}");
    }
    for k in env.keys() {
        assert!(
            !["DISPLAY", "WAYLAND_DISPLAY", "DBUS_SESSION_BUS_ADDRESS"].contains(&k.as_str())
                && !k.starts_with("SLINT_"),
            "leaked {k}"
        );
    }
    assert_eq!(env["LCO_EXT_API"], "1");
    // a method it did not list is never called
    assert!(matches!(
        e.host
            .call("t.hand", "achievements.get", json!({}), None, None),
        Ok(_) | Err(CallError::NoCapability(_))
    ));
}

#[test]
fn unlisted_capability_is_not_called_and_a_listed_one_that_answers_32601_is_turned_off() {
    let e = env();
    fake("t.caps")
        .env("FAKE_CAPS", "metadata.get,weird.method")
        .activate(&e);
    match e.host.call("t.caps", "library.list", json!({}), None, None) {
        Err(CallError::NoCapability(m)) => assert_eq!(m, "library.list"),
        o => panic!("expected NoCapability, got {o:?}"),
    }
    match e.host.call("t.caps", "weird.method", json!({}), None, None) {
        Err(CallError::Remote { code, .. }) => assert_eq!(code, -32601),
        o => panic!("{o:?}"),
    }
    // now it is off with a warning, and the process is fine
    assert!(matches!(
        e.host.call("t.caps", "weird.method", json!({}), None, None),
        Err(CallError::NoCapability(_))
    ));
    let info = e.host.info("t.caps").unwrap();
    assert!(
        info.warnings.iter().any(|w| w.contains("weird.method")),
        "{:?}",
        info.warnings
    );
    assert!(call_meta(&e, "t.caps", "A").is_ok());
    // the process never saw the unlisted method, and saw the listed odd one exactly once
    let seen = read_data(&e, "t.caps", "methods.log");
    let seen: Vec<&str> = seen.lines().collect();
    assert!(!seen.contains(&"library.list"), "{seen:?}");
    assert_eq!(
        seen.iter().filter(|m| **m == "weird.method").count(),
        1,
        "{seen:?}"
    );
}

#[test]
fn a_hung_call_times_out_with_cancel_the_second_one_kills_and_the_host_lives() {
    let e = env();
    fake("t.hang")
        .tail("[limits]\nrequest_timeout_s = 1")
        .activate(&e);
    let t = Instant::now();
    assert_eq!(call_meta(&e, "t.hang", "__hang__"), Err(CallError::Timeout));
    assert!(t.elapsed() < Duration::from_secs(3));
    // the extension was told to stop (it is hung and will not read it, but it was sent)
    assert!(e.host.is_running("t.hang"), "one timeout does not kill");
    // the next request does not answer either: the process is killed
    let r = call_meta(&e, "t.hang", "__hang__");
    assert!(
        matches!(r, Err(CallError::Crashed(_)) | Err(CallError::Timeout)),
        "{r:?}"
    );
    assert!(wait_until(Duration::from_secs(3), || !e
        .host
        .is_running("t.hang")));
    // the host and other extensions are unaffected; after the backoff it works again
    fake("t.other").activate(&e);
    assert!(call_meta(&e, "t.other", "x").is_ok());
    assert!(
        wait_until(Duration::from_secs(5), || call_meta(&e, "t.hang", "ok")
            .is_ok()),
        "recovers after the backoff"
    );
}

#[test]
fn a_restart_during_the_kill_of_a_failed_process_still_waits_for_the_backoff() {
    // The process ignores SIGTERM, so the kill takes the whole grace (300 ms). In that window the
    // process is already forgotten; a call then must meet the backoff, not start a new process.
    let e = env();
    fake("t.race")
        .flags("ignore_term")
        .tail("[limits]\nrequest_timeout_s = 1")
        .activate(&e);
    assert_eq!(call_meta(&e, "t.race", "__hang__"), Err(CallError::Timeout));
    std::thread::scope(|sc| {
        sc.spawn(|| call_meta(&e, "t.race", "__hang__"));
        assert!(
            wait_until(Duration::from_secs(5), || !e.host.is_running("t.race")),
            "the second hung call never ended the process"
        );
        let r = call_meta(&e, "t.race", "ok");
        assert!(matches!(r, Err(CallError::Backoff { .. })), "{r:?}");
    });
}

#[test]
fn crash_midcall_gives_a_crashed_error_and_a_backoff_then_recovery_resets_the_count() {
    let e = env();
    fake("t.crash").activate(&e);
    match call_meta(&e, "t.crash", "__crash__") {
        Err(CallError::Crashed(_)) => {}
        o => panic!("{o:?}"),
    }
    let (code, msg, data) = CallError::Crashed("x".into()).to_rpc();
    assert_eq!((code, msg.as_str()), (-32603, "extension crashed"));
    assert_eq!(data.unwrap()["reason"], "extension crashed");
    // immediately after: backoff
    assert!(
        wait_until(Duration::from_secs(2), || e
            .host
            .info("t.crash")
            .unwrap()
            .failures
            == 1),
        "{:?}",
        e.host.info("t.crash")
    );
    match call_meta(&e, "t.crash", "A") {
        Err(CallError::Backoff { retry_in }) => assert!(retry_in <= Duration::from_millis(150)),
        o => panic!("{o:?}"),
    }
    assert!(wait_until(Duration::from_secs(3), || call_meta(
        &e, "t.crash", "A"
    )
    .is_ok()));
    // one answer is not enough (a process that answers once and dies is still a crash loop);
    // a process that has answered three requests has recovered, and the count is reset
    assert_eq!(e.host.info("t.crash").unwrap().failures, 1);
    assert!(call_meta(&e, "t.crash", "B").is_ok());
    // three answers AND a process that has been up for the minimum (300 ms in the test policy)
    assert!(
        wait_until(Duration::from_secs(3), || {
            call_meta(&e, "t.crash", "C").is_ok() && e.host.info("t.crash").unwrap().failures == 0
        }),
        "{:?}",
        e.host.info("t.crash")
    );
}

#[test]
fn crash_loop_follows_the_backoff_schedule_and_disables_after_five() {
    let e = env();
    fake("t.loop").flags("crash_after_init").activate(&e);
    let mut attempts = 0;
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        match call_meta(&e, "t.loop", "A") {
            Err(CallError::Backoff { retry_in }) => {
                std::thread::sleep(retry_in + Duration::from_millis(20))
            }
            Err(CallError::NotEnabled(why)) => {
                assert_eq!(why, "crash-loop");
                break;
            }
            Err(CallError::Crashed(_)) | Err(CallError::Start(_)) => attempts += 1,
            o => panic!("{o:?}"),
        }
        assert!(Instant::now() < end, "never disabled");
    }
    assert_eq!(attempts, 5);
    let info = e.host.info("t.loop").unwrap();
    assert_eq!(info.status, ExtStatus::Crashed);
    assert!(!info.enabled);
    assert!(!info.last_error.is_empty());
    // start times in the extension's own log respect 150, 250, 350, 450 ms
    let starts: Vec<f64> = read_data(&e, "t.loop", "starts.log")
        .lines()
        .filter_map(|l| l.trim().parse().ok())
        .collect();
    assert_eq!(starts.len(), 5);
    for (i, want) in [150.0, 250.0, 350.0, 450.0].iter().enumerate() {
        let gap = (starts[i + 1] - starts[i]) * 1000.0;
        assert!(
            gap >= want - 10.0,
            "gap {i} was {gap} ms, wanted at least {want}"
        );
    }
    assert!(
        e.host
            .drain_events()
            .iter()
            .any(|ev| matches!(ev, lco_ext::HostEvent::Disabled { .. }))
    );
    // the user re-enables it in Settings
    e.host.enable("t.loop").unwrap();
    assert!(matches!(
        call_meta(&e, "t.loop", "A"),
        Err(CallError::Crashed(_)) | Err(CallError::Start(_))
    ));
}

#[test]
fn one_answer_before_every_crash_does_not_reset_the_failure_count() {
    let e = env();
    fake("t.once").flags("crash_after_one").activate(&e);
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        match call_meta(&e, "t.once", "A") {
            Err(CallError::Backoff { retry_in }) => {
                std::thread::sleep(retry_in + Duration::from_millis(20))
            }
            Err(CallError::NotEnabled(why)) => {
                assert_eq!(why, "crash-loop");
                break;
            }
            Ok(_) | Err(CallError::Crashed(_)) | Err(CallError::Start(_)) => {
                // let the death be accounted for before the next call
                std::thread::sleep(Duration::from_millis(60));
            }
            o => panic!("{o:?}"),
        }
        assert!(
            Instant::now() < end,
            "a process that answers once and dies is never disabled"
        );
    }
    assert_eq!(e.host.info("t.once").unwrap().status, ExtStatus::Crashed);
}

/// r2b-ext-1-8: a process that answers three requests and then dies on the fourth is not healthy.
/// The count used to clear at the third answer, so it restarted at one failure for ever.
#[test]
fn three_answers_before_every_crash_do_not_reset_the_failure_count() {
    let e = env_with(|c| c.policy.stable_min_up = Duration::from_secs(60));
    fake("t.three").flags("crash_after_three").activate(&e);
    let end = Instant::now() + Duration::from_secs(40);
    loop {
        match call_meta(&e, "t.three", "A") {
            Err(CallError::Backoff { retry_in }) => {
                std::thread::sleep(retry_in + Duration::from_millis(20))
            }
            Err(CallError::NotEnabled(why)) => {
                assert_eq!(why, "crash-loop");
                break;
            }
            Ok(_) | Err(CallError::Crashed(_)) | Err(CallError::Start(_)) => {
                std::thread::sleep(Duration::from_millis(60));
            }
            o => panic!("{o:?}"),
        }
        assert!(
            Instant::now() < end,
            "a process that answers three and dies is never disabled"
        );
    }
    assert_eq!(e.host.info("t.three").unwrap().status, ExtStatus::Crashed);
}

#[test]
fn start_failures_count_too() {
    let e = env();
    fake("t.cos").flags("crash_on_start").activate(&e);
    let mut seen = 0;
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        match call_meta(&e, "t.cos", "A") {
            Err(CallError::Backoff { retry_in }) => {
                std::thread::sleep(retry_in + Duration::from_millis(20))
            }
            Err(CallError::NotEnabled(_)) => break,
            Err(CallError::Start(_)) => seen += 1,
            o => panic!("{o:?}"),
        }
        assert!(Instant::now() < end);
    }
    assert_eq!(seen, 5);
    assert_eq!(e.host.info("t.cos").unwrap().status, ExtStatus::Crashed);
}

#[test]
fn init_timeout_is_a_failure_not_a_hang() {
    let e = env();
    fake("t.hi")
        .flags("hang_init")
        .tail("[limits]\ninit_timeout_s = 1")
        .activate(&e);
    let t = Instant::now();
    assert!(
        matches!(call_meta(&e, "t.hi", "A"), Err(CallError::Start(m)) if m.contains("initialize timed out"))
    );
    assert!(t.elapsed() < Duration::from_secs(4));
    assert!(!e.host.is_running("t.hi"));
}

#[test]
fn grandchildren_die_with_disable_with_crash_and_with_remove() {
    let e = env_with(|c| c.sandbox = false); // the fake reports real pids
    fake("t.gc").activate(&e);
    // a child the extension started is in its process group and dies with the disable
    call_meta(&e, "t.gc", "__grandchild__").unwrap();
    let pid: i32 = read_data(&e, "t.gc", "gc.pid")
        .lines()
        .last()
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    assert!(pid_alive(pid));
    e.host.disable("t.gc").unwrap();
    assert!(
        wait_until(Duration::from_secs(3), || !pid_alive(pid)),
        "grandchild survived disable"
    );
    // crash while a child runs
    e.host.enable("t.gc").unwrap();
    std::fs::remove_file(data_dir(&e, "t.gc").join("gc.pid")).unwrap();
    let r = call_meta(&e, "t.gc", "__grandchild_exit__");
    assert!(matches!(r, Err(CallError::Crashed(_))), "{r:?}");
    let pid: i32 = read_data(&e, "t.gc", "gc.pid")
        .lines()
        .last()
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    assert!(
        wait_until(Duration::from_secs(3), || !pid_alive(pid)),
        "grandchild survived the crash"
    );
    // remove
    assert!(wait_until(Duration::from_secs(5), || call_meta(
        &e,
        "t.gc",
        "__grandchild__"
    )
    .is_ok()));
    let pid: i32 = read_data(&e, "t.gc", "gc.pid")
        .lines()
        .last()
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    e.host.remove("t.gc", true).unwrap();
    assert!(
        wait_until(Duration::from_secs(3), || !pid_alive(pid)),
        "grandchild survived remove"
    );
}

#[test]
fn shutdown_stops_everything_and_clears_the_pid_files() {
    let e = env_with(|c| c.sandbox = false); // the fake reports real pids
    fake("t.s1")
        .flags("grandchild_on_start")
        .env(
            "FAKE_PIDFILE",
            &format!("{}/s1.pid", e.tmp.path().display()),
        )
        .activate(&e);
    call_meta(&e, "t.s1", "A").unwrap();
    let pid_file = e.paths.pid_dir().join("t.s1.pid");
    assert!(pid_file.exists());
    let gc: i32 = std::fs::read_to_string(format!("{}/s1.pid.gc", e.tmp.path().display()))
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    assert!(pid_alive(gc));
    e.host.shutdown();
    assert!(wait_until(Duration::from_secs(3), || !pid_alive(gc)));
    assert!(!pid_file.exists());
}

#[test]
fn idle_extensions_are_stopped_and_start_again() {
    let e = env();
    let f = fake("t.idle2");
    let d = f.write_into(&e.paths.user);
    let m = std::fs::read_to_string(d.join("extension.toml"))
        .unwrap()
        .replace("idle_exit_s = 120", "idle_exit_s = 1");
    std::fs::write(d.join("extension.toml"), m).unwrap();
    e.host.rescan();
    e.host.grant_consent("t.idle2").unwrap();
    e.host.enable("t.idle2").unwrap();
    call_meta(&e, "t.idle2", "A").unwrap();
    assert!(e.host.is_running("t.idle2"));
    assert!(
        wait_until(Duration::from_secs(4), || !e.host.is_running("t.idle2")),
        "not stopped when idle"
    );
    // idle stop is not a failure
    assert_eq!(e.host.info("t.idle2").unwrap().failures, 0);
    call_meta(&e, "t.idle2", "B").unwrap();
    assert_eq!(read_data(&e, "t.idle2", "starts.log").lines().count(), 2);
}

/// r2b-ext-1-6: the consent check made a content hash (every byte of the folder) before each start,
/// also the restart after an idle stop. An unchanged folder is read once; a changed one again.
#[test]
fn an_unchanged_folder_is_not_read_again_at_each_start_and_a_changed_one_is() {
    let e = env();
    let f = fake("t.hashc");
    let d = f.write_into(&e.paths.user);
    let m = std::fs::read_to_string(d.join("extension.toml"))
        .unwrap()
        .replace("idle_exit_s = 120", "idle_exit_s = 1");
    std::fs::write(d.join("extension.toml"), m).unwrap();
    e.host.rescan();
    e.host.grant_consent("t.hashc").unwrap();
    e.host.enable("t.hashc").unwrap();
    call_meta(&e, "t.hashc", "A").unwrap();
    let first = e.host.content_hash_reads();
    assert!(first >= 1, "the first start reads the folder");
    for round in 0..2 {
        assert!(
            wait_until(Duration::from_secs(4), || !e.host.is_running("t.hashc")),
            "not stopped when idle"
        );
        call_meta(&e, "t.hashc", "B").unwrap();
        assert_eq!(
            e.host.content_hash_reads(),
            first,
            "restart {round}: an unchanged folder is not read again"
        );
    }
    // a change of a program file is seen (and the extension is not started: the consent is gone)
    assert!(wait_until(Duration::from_secs(4), || !e
        .host
        .is_running("t.hashc")));
    let mut src = std::fs::read(d.join("main.py")).unwrap();
    src.extend_from_slice(b"\n# changed\n");
    std::fs::write(d.join("main.py"), src).unwrap();
    let r = call_meta(&e, "t.hashc", "C");
    assert!(r.is_err(), "a changed folder needs consent again: {r:?}");
    assert!(
        e.host.content_hash_reads() > first,
        "the changed folder was read again"
    );
}

/// r24-RE-9: `remove` says so when the data it must forget cannot be cleared (the old code would
/// have said "removed"). The failure is injected with a trigger that raises on every delete.
#[test]
fn remove_returns_an_error_when_the_saved_data_cannot_be_cleared() {
    let e = env();
    fake("t.rm").activate(&e);
    {
        let db = rusqlite::Connection::open(e.paths.state_db()).unwrap();
        let tables: Vec<String> = db
            .prepare(
                "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'",
            )
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .flatten()
            .collect();
        assert!(!tables.is_empty());
        for t in tables {
            db.execute_batch(&format!(
                "CREATE TRIGGER no_delete_{t} BEFORE DELETE ON \"{t}\" BEGIN SELECT RAISE(ABORT, 'delete refused'); END;"
            ))
            .unwrap();
        }
    }
    let r = e.host.remove("t.rm", true);
    let err = r.expect_err("the delete failed, so remove must not say it worked");
    assert!(err.contains("could not be cleared"), "{err}");
}

#[test]
fn a_misbehaving_stdout_ends_the_process_and_counts_as_a_failure() {
    let e = env();
    fake("t.big").activate(&e);
    let r = call_meta(&e, "t.big", "__bigline__");
    assert!(
        matches!(r, Err(CallError::Crashed(ref m)) if m.contains("4 MiB")),
        "{r:?}"
    );
    assert!(wait_until(Duration::from_secs(3), || e
        .host
        .info("t.big")
        .unwrap()
        .failures
        == 1));
    let e2 = env();
    fake("t.garb").activate(&e2);
    let r = call_meta(&e2, "t.garb", "__garbage__");
    assert!(
        matches!(r, Err(CallError::Crashed(ref m)) if m.contains("not JSON-RPC")),
        "{r:?}"
    );
}

#[test]
fn consent_is_required_and_asked_again_when_permissions_change() {
    let e = env();
    let f = fake("t.consent").tail("[permissions]\nnetwork = [\"a.example\"]");
    f.install(&e);
    assert_eq!(
        e.host.info("t.consent").unwrap().status,
        ExtStatus::NeedsConsent
    );
    assert!(e.host.enable("t.consent").is_err());
    assert!(matches!(
        call_meta(&e, "t.consent", "A"),
        Err(CallError::NotEnabled(_))
    ));
    let screen = e.host.consent_screen("t.consent").unwrap();
    assert!(screen.lines.iter().any(|l| l.text.contains("a.example")));
    assert_eq!(screen.default_button, "cancel");
    assert!(
        screen
            .honesty
            .contains(if lco_ext::supervisor::sandbox_available() {
                "sandbox"
            } else {
                "normal program"
            })
    );
    e.host.grant_consent("t.consent").unwrap();
    e.host.enable("t.consent").unwrap();
    assert!(call_meta(&e, "t.consent", "A").is_ok());
    // an update that adds a permission withdraws consent and stops the process
    let d = e.paths.user.join("t.consent");
    let m = std::fs::read_to_string(d.join("extension.toml"))
        .unwrap()
        .replace(
            "network = [\"a.example\"]",
            "network = [\"a.example\", \"b.example\"]",
        );
    std::fs::write(d.join("extension.toml"), m).unwrap();
    e.host.rescan();
    assert!(!e.host.is_running("t.consent"));
    assert_eq!(
        e.host.info("t.consent").unwrap().status,
        ExtStatus::NeedsConsent
    );
    assert!(matches!(
        call_meta(&e, "t.consent", "A"),
        Err(CallError::NotEnabled(_))
    ));
    // the same list in another order is the same table
    let m = std::fs::read_to_string(d.join("extension.toml"))
        .unwrap()
        .replace(
            "[\"a.example\", \"b.example\"]",
            "[\"b.example\", \"a.example\"]",
        );
    std::fs::write(d.join("extension.toml"), m).unwrap();
    e.host.rescan();
    e.host.grant_consent("t.consent").unwrap();
    e.host.enable("t.consent").unwrap();
}

#[test]
fn bundled_extensions_with_no_permissions_need_no_consent_but_network_ones_do() {
    let e = env();
    fake("b.quiet").write_into(&e.paths.bundled[0]);
    fake("b.net")
        .tail("[permissions]\nnetwork = [\"x.example\"]")
        .write_into(&e.paths.bundled[0]);
    e.host.rescan();
    assert_eq!(e.host.info("b.quiet").unwrap().origin, "bundled");
    assert!(e.host.enable("b.quiet").is_ok());
    assert!(e.host.enable("b.net").is_err());
    assert!(
        e.host.remove("b.quiet", false).is_err(),
        "shipped extensions cannot be removed"
    );
}

#[test]
fn api_major_and_protocol_major_are_refused_with_a_clear_reason() {
    let e = env();
    fake("t.api2").api("2").install(&e);
    let info = e.host.info("t.api2").unwrap();
    assert_eq!(info.status, ExtStatus::Incompatible);
    assert!(info.incompatible.unwrap().contains("extension API 2"));
    assert!(e.host.enable("t.api2").is_err());
    assert!(
        matches!(call_meta(&e, "t.api2", "A"), Err(CallError::NotEnabled(w)) if w == "incompatible")
    );
    // an extension that answers initialize with another major
    fake("t.proto2").env("FAKE_PROTO", "2.0").activate(&e);
    assert!(
        matches!(call_meta(&e, "t.proto2", "A"), Err(CallError::Start(m)) if m.contains("incompatible"))
    );
    assert!(!e.host.is_running("t.proto2"));
    // a minor it does not know is fine
    fake("t.proto11").env("FAKE_PROTO", "1.7").activate(&e);
    assert!(call_meta(&e, "t.proto11", "A").is_ok());
    // min_host in the future
    fake("t.minhost").top("min_host = \"99.0.0\"").install(&e);
    let info = e.host.info("t.minhost").unwrap();
    assert_eq!(info.status, ExtStatus::Incompatible);
    assert!(info.incompatible.unwrap().contains("99.0.0"));
}

#[test]
fn unknown_fields_and_unknown_notifications_are_tolerated() {
    let e = env();
    let f = fake("t.unk")
        .top("future_key = 1")
        .tail("[future_table]\nx = 1");
    f.activate(&e);
    let info = e.host.info("t.unk").unwrap();
    assert_eq!(info.status, ExtStatus::Ready);
    assert!(
        info.diagnostics
            .iter()
            .any(|d| d.path == "/future_key" && d.severity == lco_ext::Severity::Info)
    );
    assert!(
        call_meta(&e, "t.unk", "A").is_ok(),
        "the fake answers initialize with extra fields"
    );
}

#[test]
fn needs_setup_blocks_calls_until_a_required_value_exists() {
    let e = env();
    fake("t.setup").tail("[[setting]]\nkey = \"api_key\"\ntype = \"secret\"\nlabel = \"API key\"\nrequired = true").activate(&e);
    assert_eq!(
        e.host.info("t.setup").unwrap().status,
        ExtStatus::NeedsSetup
    );
    assert!(
        matches!(call_meta(&e, "t.setup", "A"), Err(CallError::NotEnabled(w)) if w == "needs-setup")
    );
    e.host
        .set_setting("t.setup", "api_key", json!("k-12345678"))
        .unwrap();
    assert_eq!(e.host.info("t.setup").unwrap().status, ExtStatus::Ready);
    assert!(call_meta(&e, "t.setup", "A").is_ok());
}

#[test]
fn processes_are_not_started_for_disabled_extensions_and_launching_does_not_wait_for_them() {
    let e = env();
    fake("t.off").install(&e);
    assert!(matches!(
        call_meta(&e, "t.off", "A"),
        Err(CallError::NotEnabled(_))
    ));
    assert_eq!(read_data(&e, "t.off", "starts.log"), "");
    // the launch gate with every extension off or hung is immediate
    let t = Instant::now();
    assert_eq!(e.host.emit_game_starting(&game("A"), "core.play"), None);
    assert!(t.elapsed() < Duration::from_millis(200));
}

#[test]
fn game_starting_can_cancel_only_with_launch_permission_and_never_waits_long() {
    let e = env();
    fake("t.l1")
        .kinds(&["events"])
        .tail("[permissions]\nlaunch = true\nevents = [\"game.starting\"]")
        .activate(&e);
    fake("t.l2")
        .kinds(&["events"])
        .tail("[permissions]\nevents = [\"game.starting\"]")
        .activate(&e);
    write_data(&e, "t.l1", "mode", "cancel");
    write_data(&e, "t.l2", "mode", "cancel");
    // the two extensions need a first start to have capabilities; emit starts a subscribed one
    // the reason names the extension that vetoed. Only t.l1 holds the launch permission, so it
    // is the only veto that counts, whatever order the answers arrive in (extensions are asked
    // at once; with two real vetoes the first answer would win)
    assert_eq!(
        e.host
            .emit_game_starting(&game("A"), "core.play")
            .as_deref(),
        Some("Fake t.l1: nope")
    );
    // without the launch permission a cancel is ignored
    e.host.disable("t.l1").unwrap();
    assert_eq!(e.host.emit_game_starting(&game("A"), "core.play"), None);
}

#[test]
fn events_notifications_toasts_progress_and_prompts() {
    use lco_ext::host::UiBridge;
    struct Ui;
    impl UiBridge for Ui {
        fn prompt(&self, _: &str, _: &serde_json::Value) -> Option<serde_json::Value> {
            Some(json!({"value": true}))
        }
    }
    let e = env_with(|c| c.ui = Some(std::sync::Arc::new(Ui)));
    fake("t.ev").kinds(&["actions"]).tail("[[action]]\nid = \"progress\"\nlabel = \"P\"\nrpc = true\nlong_running = true\n[[action]]\nid = \"prompt\"\nlabel = \"Q\"\nrpc = true").activate(&e);
    let g = game("A");
    let r = e
        .host
        .invoke_action("t.ev:progress", &g, None, None)
        .unwrap();
    assert_eq!(r["toast"]["text"], "done");
    let evs = e.host.drain_events();
    assert!(
        evs.iter()
            .any(|x| matches!(x, lco_ext::HostEvent::Toast { text, .. } if text == "working")),
        "{evs:?}"
    );
    assert!(
        evs.iter().any(
            |x| matches!(x, lco_ext::HostEvent::Progress { fraction: Some(f), .. } if *f == 0.5)
        )
    );
    assert!(
        evs.iter()
            .any(|x| matches!(x, lco_ext::HostEvent::Progress { done: true, .. }))
    );
    let r = e.host.invoke_action("t.ev:prompt", &g, None, None).unwrap();
    let answer: serde_json::Value =
        serde_json::from_str(r["toast"]["text"].as_str().unwrap()).unwrap();
    assert_eq!(answer, json!({"value": true}), "an answered prompt");
    // without a bridge a prompt fails with UNAVAILABLE (changed on purpose, r24-HX-7)
    let e2 = env();
    fake("t.ev2")
        .kinds(&["actions"])
        .tail("[[action]]\nid = \"prompt\"\nlabel = \"Q\"\nrpc = true")
        .activate(&e2);
    let r = e2
        .host
        .invoke_action("t.ev2:prompt", &g, None, None)
        .unwrap();
    let answer: serde_json::Value =
        serde_json::from_str(r["toast"]["text"].as_str().unwrap()).unwrap();
    assert_eq!(
        answer,
        json!({"error": -32004}),
        "a prompt with no bridge is unavailable, not cancelled"
    );
}

#[test]
fn library_invalidate_is_only_honoured_for_library_sources() {
    let e = env();
    // a metadata extension sends the notification; the host ignores it
    fake("t.nolib").kinds(&["metadata"]).activate(&e);
    e.host.drain_events();
    call_meta(&e, "t.nolib", "__invalidate__").unwrap();
    let evs = e.host.drain_events();
    assert!(
        !evs.iter()
            .any(|x| matches!(x, lco_ext::HostEvent::LibraryInvalidated { .. })),
        "a non-library extension invalidated the library: {evs:?}"
    );
    // control: the same notification from a library source does arrive (so the test can fail)
    fake("t.lib")
        .kinds(&["library"])
        .tail("[library]\nsource_id = \"inv-lib\"\n")
        .activate(&e);
    e.host.drain_events();
    call_meta(&e, "t.lib", "__invalidate__").unwrap();
    let evs = e.host.drain_events();
    assert!(
        evs.iter().any(|x| matches!(x, lco_ext::HostEvent::LibraryInvalidated { ext, reason } if ext == "t.lib" && reason == "from the fake")),
        "{evs:?}"
    );
}

#[test]
fn selecting_another_game_cancels_the_running_request_and_prompts_time_out() {
    use lco_ext::host::UiBridge;
    use std::sync::{Arc, Mutex};
    struct Stuck;
    impl UiBridge for Stuck {
        fn prompt(&self, _: &str, _: &serde_json::Value) -> Option<serde_json::Value> {
            std::thread::sleep(Duration::from_secs(5));
            Some(json!({"value": 1}))
        }
    }
    let e = env_with(|c| c.ui = Some(Arc::new(Stuck)));
    fake("t.sel")
        .kinds(&["metadata", "actions"])
        .tail("[limits]\nrequest_timeout_s = 30\n[[action]]\nid = \"prompt\"\nlabel = \"Q\"\nrpc = true")
        .activate(&e);
    let got: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(vec![]));
    let g1 = got.clone();
    let t = Instant::now();
    e.host.select_game(
        game_key("__cancelme__", "g1-0000000000000c01"),
        true,
        move |m| g1.lock().unwrap().push(format!("first {}", m.fields.len())),
    );
    assert!(
        wait_until(Duration::from_secs(3), || read_data(
            &e,
            "t.sel",
            "calls.log"
        )
        .contains("__cancelme__")),
        "the first request started after the dwell"
    );
    let g2 = got.clone();
    e.host
        .select_game(game_key("Tetris", "g1-0000000000000c02"), true, move |m| {
            g2.lock()
                .unwrap()
                .push(format!("second {}", m.fields.len()))
        });
    assert!(e.host.scheduler().wait_idle(Duration::from_secs(15)));
    assert!(
        t.elapsed() < Duration::from_secs(20),
        "the 30 s request timeout was not waited for"
    );
    let got = got.lock().unwrap().clone();
    assert!(
        !got.iter().any(|g| g.starts_with("first")),
        "the cancelled selection is not delivered: {got:?}"
    );
    assert!(got.iter().any(|g| g.starts_with("second")), "{got:?}");
    assert!(
        wait_until(Duration::from_secs(2), || read_data(
            &e,
            "t.sel",
            "cancel.log"
        )
        .contains("\"id\"")),
        "the extension was sent $/cancel"
    );
    // a prompt nobody answers returns cancelled after the timeout (400 ms here; the bridge
    // sleeps 5 s), and the extension is told so: its toast shows the answer it got
    let t = Instant::now();
    let r = e.host.invoke_action("t.sel:prompt", &game("A"), None, None);
    assert!(t.elapsed() < Duration::from_secs(4), "{:?}", t.elapsed());
    let r = r.expect("the action itself succeeds");
    let text = r["toast"]["text"].as_str().unwrap_or_default();
    let answer: serde_json::Value = serde_json::from_str(text).expect(text);
    assert_eq!(
        answer,
        json!({"cancelled": true}),
        "the extension got: {text}"
    );
}

#[test]
fn a_hung_initialize_cannot_hold_a_game_launch_longer_than_the_budget() {
    let e = env();
    fake("t.hung")
        .flags("hang_init")
        .tail("[permissions]\nevents = [\"game.starting\"]\nlaunch = true\n[limits]\ninit_timeout_s = 30")
        .activate(&e);
    let t = Instant::now();
    assert_eq!(e.host.emit_game_starting(&game("A"), "core.play"), None);
    // starting_budget is 800 ms in the test policy; without the one deadline this waits 30 s
    assert!(t.elapsed() < Duration::from_secs(3), "{:?}", t.elapsed());
}

#[test]
fn fixing_the_program_of_a_crashing_extension_ends_its_backoff() {
    // a developer folder (`$LCO_EXTENSIONS_DIR`): its files are not part of the consent, so the
    // edit is a fix, not a change that asks again (a user folder would ask for consent)
    let ex = tempfile::tempdir().unwrap();
    let extra = ex.path().to_path_buf();
    let e = env_with(|c| {
        c.policy.backoff = [Duration::from_secs(60); 4];
        c.paths.extra = vec![extra.clone()];
    });
    let dir = fake("t.fixme").write_into(&extra);
    e.host.rescan();
    e.host.grant_consent("t.fixme").unwrap();
    e.host.enable("t.fixme").unwrap();
    assert!(matches!(
        call_meta(&e, "t.fixme", "__crash__"),
        Err(CallError::Crashed(_))
    ));
    assert!(wait_until(Duration::from_secs(2), || e
        .host
        .info("t.fixme")
        .unwrap()
        .failures
        == 1));
    assert!(matches!(
        call_meta(&e, "t.fixme", "A"),
        Err(CallError::Backoff { .. })
    ));
    // nothing changed on disk: the rescan keeps the backoff
    e.host.rescan();
    assert!(matches!(
        call_meta(&e, "t.fixme", "A"),
        Err(CallError::Backoff { .. })
    ));
    // a data file that only appeared is no fix: the backoff stays (r24-HL-6)
    std::fs::write(dir.join("notes.txt"), "hello").unwrap();
    e.host.rescan();
    assert!(matches!(
        call_meta(&e, "t.fixme", "A"),
        Err(CallError::Backoff { .. })
    ));
    assert_eq!(e.host.info("t.fixme").unwrap().failures, 1);
    // the developer edits main.py (the manifest stays as it is): a new chance at once
    let main = dir.join("main.py");
    let mut src = std::fs::read_to_string(&main).unwrap();
    src.push_str("\n# fixed\n");
    std::fs::write(&main, src).unwrap();
    e.host.rescan();
    assert!(call_meta(&e, "t.fixme", "A").is_ok());
    assert_eq!(e.host.info("t.fixme").unwrap().failures, 0);
}

#[test]
fn a_change_to_shipped_data_files_is_an_update_but_bytecode_is_not() {
    let e = env();
    let dir = fake("t.sig").install(&e);
    let sig = |d: &std::path::Path| lco_ext::discover::dir_signature(d);
    let base = sig(&dir);
    // runtime byte code does not look like an update
    std::fs::create_dir_all(dir.join("__pycache__")).unwrap();
    std::fs::write(dir.join("__pycache__/main.cpython-313.pyc"), b"x").unwrap();
    std::fs::write(dir.join("mod.pyc"), b"x").unwrap();
    assert_eq!(sig(&dir), base);
    // shipped content does, wherever it sits and whatever it is called
    for (i, rel) in [
        "data/tiers.json",
        "dataset.db",
        ".config.json",
        "logs/seed.txt",
        "sub/cache/x.bin",
    ]
    .iter()
    .enumerate()
    {
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        let before = sig(&dir);
        std::fs::write(&p, format!("v{i}")).unwrap();
        assert_ne!(sig(&dir), before, "{rel} is not noticed");
    }
}

#[test]
fn a_running_extension_is_not_restarted_by_data_files_or_by_a_git_folder() {
    let e = env_with(|c| c.sandbox = false); // an unsandboxed extension can write its own folder
    let dir = fake("t.selfwrite").activate(&e);
    assert!(call_meta(&e, "t.selfwrite", "warm").is_ok());
    // the extension writes a cache file next to its code
    std::fs::write(dir.join("cache.json"), "{}").unwrap();
    e.host.rescan();
    assert!(e.host.is_running("t.selfwrite"), "a new file is no update");
    // a developer's git commands rewrite .git all the time
    std::fs::create_dir_all(dir.join(".git/objects")).unwrap();
    std::fs::write(dir.join(".git/index"), "1").unwrap();
    e.host.rescan();
    std::fs::write(dir.join(".git/index"), "22").unwrap();
    std::fs::write(dir.join(".git/objects/ab"), "x").unwrap();
    e.host.rescan();
    assert!(
        e.host.is_running("t.selfwrite"),
        ".git is not part of the program"
    );
    // the extension rewrites twice and then deletes its own cache file: still no update
    std::fs::write(dir.join("cache.json"), "{\"a\":1}").unwrap();
    e.host.rescan();
    std::fs::write(dir.join("cache.json"), "{\"a\":2,\"b\":3}").unwrap();
    e.host.rescan();
    assert!(
        e.host.is_running("t.selfwrite"),
        "a rewritten data file is no update"
    );
    std::fs::remove_file(dir.join("cache.json")).unwrap();
    e.host.rescan();
    assert!(
        e.host.is_running("t.selfwrite"),
        "a deleted data file is no update"
    );
    // a new source file alone is no update; editing a source file is
    std::fs::write(dir.join("helper.py"), "a").unwrap();
    e.host.rescan();
    assert!(
        e.host.is_running("t.selfwrite"),
        "a new source file alone is not"
    );
    std::fs::write(dir.join("helper.py"), "bb").unwrap();
    e.host.rescan();
    assert!(
        !e.host.is_running("t.selfwrite"),
        "an edited source file is an update"
    );
}

#[test]
fn the_folder_snapshot_keeps_sources_past_the_cap_and_tells_added_from_changed() {
    use lco_ext::discover::{FolderChange, compare_snapshots, dir_snapshot};
    let e = env();
    let dir = fake("t.cap").install(&e);
    // vendored files fill the cap; a source file that sorts after node_modules must still be listed
    let nm = dir.join("node_modules");
    std::fs::create_dir_all(&nm).unwrap();
    for i in 0..20_100 {
        std::fs::write(nm.join(format!("f{i}.js")), "").unwrap();
    }
    std::fs::create_dir_all(dir.join("zz_src")).unwrap();
    std::fs::write(dir.join("zz_src/late.py"), "a").unwrap();
    let before = dir_snapshot(&dir);
    assert!(
        before.contains_key("zz_src/late.py"),
        "source file dropped by the cap"
    );
    assert!(before.keys().any(|k| k.starts_with("node_modules")));
    assert_eq!(
        compare_snapshots(&before, &dir_snapshot(&dir)),
        FolderChange::None
    );
    std::fs::remove_dir_all(dir.join("node_modules")).unwrap();
    let before = dir_snapshot(&dir);
    std::fs::write(dir.join("zz_src/new.py"), "c").unwrap();
    assert_eq!(
        compare_snapshots(&before, &dir_snapshot(&dir)),
        FolderChange::OnlyAdded
    );
    std::fs::write(dir.join("zz_src/late.py"), "bb").unwrap();
    assert_eq!(
        compare_snapshots(&before, &dir_snapshot(&dir)),
        FolderChange::Modified
    );
}

#[test]
fn an_initialize_error_shows_its_message_and_hint_cleaned() {
    let e = env();
    fake("t.initerr").flags("init_error").activate(&e);
    let r = call_meta(&e, "t.initerr", "A");
    let Err(CallError::Start(msg) | CallError::Crashed(msg)) = r else {
        panic!("{r:?}");
    };
    assert!(msg.contains("no api key found"), "{msg}");
    assert!(
        msg.contains("hint: open Settings and enter the key"),
        "{msg}"
    );
    assert!(
        !msg.contains('\u{1b}'),
        "control characters must be dropped: {msg:?}"
    );
}

#[test]
fn replacing_a_compiled_or_extensionless_program_stops_the_running_extension() {
    // P1-UNRESOLVED-ext-run (P2-new-1): only a fixed list of source extensions counted as
    // program, so an update of `bin/fetch` or a `.go` binary left the old process running
    use lco_ext::discover::{dir_snapshot, program_changed};
    use std::os::unix::fs::PermissionsExt;
    let e = env_with(|c| c.sandbox = false);
    let dir = fake("t.bin").activate(&e);
    assert!(call_meta(&e, "t.bin", "warm").is_ok());
    // an executable file with no extension, and a file only the manifest's command names
    std::fs::create_dir_all(dir.join("bin")).unwrap();
    std::fs::write(dir.join("bin/fetch"), "v1").unwrap();
    std::fs::set_permissions(
        dir.join("bin/fetch"),
        std::fs::Permissions::from_mode(0o755),
    )
    .unwrap();
    std::fs::write(dir.join("blob.dat"), "v1").unwrap();
    // seen by the host as new files first (no stop)
    e.host.rescan();
    assert!(e.host.is_running("t.bin"), "new files are no update");
    // the unit: what counts as program given the command
    let before = dir_snapshot(&dir);
    std::fs::write(dir.join("bin/fetch"), "v2!").unwrap();
    assert!(
        program_changed(&before, &dir_snapshot(&dir), &[]),
        "an executable changed"
    );
    let before = dir_snapshot(&dir);
    std::fs::write(dir.join("blob.dat"), "v2!").unwrap();
    assert!(
        !program_changed(&before, &dir_snapshot(&dir), &[]),
        "plain data"
    );
    assert!(
        program_changed(&before, &dir_snapshot(&dir), &["./blob.dat".into()]),
        "the file the command names"
    );
    // the host: replacing the executable while the extension runs stops it
    std::fs::write(dir.join("bin/fetch"), "v3 is longer").unwrap();
    e.host.rescan();
    assert!(
        !e.host.is_running("t.bin"),
        "an updated extensionless program must stop the old process"
    );
}
