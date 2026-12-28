//! Runtime rules of the host: the failure clock, cancel, long jobs, the idle stop and floods.

mod common;
use common::*;
use lco_ext::{CallError, HostEvent};
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

fn crashed(e: &Env) -> usize {
    e.host
        .drain_events()
        .iter()
        .filter(|x| matches!(x, HostEvent::Crashed { .. }))
        .count()
}

#[test]
fn requests_stalled_together_are_one_failure_and_do_not_kill() {
    let e = env();
    fake("t.stall").run("max_concurrency = 4").activate(&e);
    // warm up so the process exists
    assert!(call_meta(&e, "t.stall", "warm").is_ok());
    let _ = crashed(&e);
    let rs: Vec<_> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..4)
            .map(|_| {
                s.spawn(|| {
                    e.host.call(
                        "t.stall",
                        "metadata.get",
                        json!({"game": game("__hang__").wire(false)}),
                        Some(Duration::from_millis(400)),
                        None,
                    )
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    assert!(
        rs.iter().all(|r| matches!(r, Err(CallError::Timeout))),
        "{rs:?}"
    );
    assert!(e.host.is_running("t.stall"), "one stall must not kill it");
    assert_eq!(crashed(&e), 1, "one failure for the stall");
    // a request sent after the first timeout that also times out is the second in a row (it
    // first waits for the stalled requests' slots: the grace is 600 ms in the test policy)
    let r = e.host.call(
        "t.stall",
        "metadata.get",
        json!({"game": game("__hang__").wire(false)}),
        Some(Duration::from_millis(1000)),
        None,
    );
    assert!(
        matches!(r, Err(CallError::Crashed(_)) | Err(CallError::Timeout)),
        "{r:?}"
    );
    assert!(wait_until(Duration::from_secs(3), || !e
        .host
        .is_running("t.stall")));
}

#[test]
fn an_extension_turned_off_by_a_timeout_does_not_keep_running() {
    let e = env_with(|c| {
        c.policy.max_failures = 1;
        c.sandbox = false; // the test reads the real pid
    });
    let pidfile = e.tmp.path().join("pid");
    fake("t.off")
        .env("FAKE_PIDFILE", pidfile.to_str().unwrap())
        .activate(&e);
    assert!(call_meta(&e, "t.off", "warm").is_ok());
    let pid: i32 = std::fs::read_to_string(&pidfile)
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .parse()
        .unwrap();
    let r = e.host.call(
        "t.off",
        "metadata.get",
        json!({"game": game("__hang__").wire(false)}),
        Some(Duration::from_millis(300)),
        None,
    );
    assert!(matches!(r, Err(CallError::Timeout)), "{r:?}");
    assert!(
        wait_until(Duration::from_secs(3), || !pid_alive(pid)),
        "the disabled extension's process is gone"
    );
    assert!(!e.host.is_running("t.off"));
    // and an event no longer reaches it
    e.host.emit("settings.changed", json!({}));
}

#[test]
fn cancel_while_waiting_for_a_slot_never_reaches_the_extension() {
    let e = env();
    fake("t.slot").run("max_concurrency = 1").activate(&e);
    assert!(call_meta(&e, "t.slot", "warm").is_ok());
    std::thread::scope(|s| {
        s.spawn(|| {
            let _ = e.host.call(
                "t.slot",
                "metadata.get",
                json!({"game": game("__hang__").wire(false)}),
                Some(Duration::from_secs(2)),
                None,
            );
        });
        std::thread::sleep(Duration::from_millis(200));
        let cancel = AtomicBool::new(false);
        let t = Instant::now();
        let r = std::thread::scope(|s2| {
            let h = s2.spawn(|| {
                e.host.call(
                    "t.slot",
                    "metadata.get",
                    json!({"game": game("QUEUED").wire(false)}),
                    Some(Duration::from_secs(10)),
                    Some(&cancel),
                )
            });
            std::thread::sleep(Duration::from_millis(100));
            cancel.store(true, Ordering::SeqCst);
            h.join().unwrap()
        });
        assert!(matches!(r, Err(CallError::Cancelled)), "{r:?}");
        assert!(t.elapsed() < Duration::from_secs(1), "{:?}", t.elapsed());
    });
    assert!(
        !read_data(&e, "t.slot", "calls.log").contains("QUEUED"),
        "the cancelled request was never sent"
    );
}

#[test]
fn a_silent_long_action_times_out_after_the_inactivity_limit() {
    let e = env();
    fake("t.long")
        .kinds(&["actions"])
        .tail("[[action]]\nid = \"silent\"\nlabel = \"S\"\nrpc = true\nlong_running = true\n[[action]]\nid = \"progress\"\nlabel = \"P\"\nrpc = true\nlong_running = true")
        .activate(&e);
    let t = Instant::now();
    // on its own thread with a bound: if the silence rule breaks, the call would run for the whole
    // job timeout (minutes) and the test would look like a stuck CI run
    let (tx, rx) = std::sync::mpsc::channel();
    let h = e.host.clone();
    std::thread::spawn(move || {
        let _ = tx.send(h.invoke_action("t.long:silent", &game("A"), None, None));
    });
    let r = rx
        .recv_timeout(Duration::from_secs(10))
        .expect("the silent action was not ended by the inactivity rule within 10 s");
    assert!(matches!(r, Err(CallError::Timeout)), "{r:?}");
    assert!(
        t.elapsed() < Duration::from_secs(5),
        "ended by the 500 ms silence rule, not the job timeout: {:?}",
        t.elapsed()
    );
}

#[test]
fn the_idle_stop_waits_for_a_host_exec_in_progress() {
    let e = env();
    fake("t.idle")
        .kinds(&["actions"])
        .idle(1)
        .tail("[permissions]\nspawn = [\"sleep\"]\n[[action]]\nid = \"ack-then-exec\"\nlabel = \"E\"\nrpc = true")
        .activate(&e);
    // the extension answers at once and then runs a 3 s exec on its own
    e.host
        .invoke_action(
            "t.idle:ack-then-exec",
            &game("A"),
            Some(json!({"secs": 3})),
            None,
        )
        .unwrap();
    let t = Instant::now();
    std::thread::sleep(Duration::from_millis(2200)); // longer than idle_exit_s = 1
    assert!(
        e.host.is_running("t.idle"),
        "not stopped while its exec runs ({:?})",
        t.elapsed()
    );
    assert!(
        wait_until(Duration::from_secs(5), || read_data(
            &e,
            "t.idle",
            "after.log"
        )
        .contains("done")),
        "the exec finished"
    );
}

#[test]
fn a_toast_flood_is_limited() {
    let e = env();
    fake("t.flood")
        .kinds(&["actions"])
        .tail("[[action]]\nid = \"toasts\"\nlabel = \"T\"\nrpc = true")
        .activate(&e);
    e.host
        .invoke_action("t.flood:toasts", &game("A"), None, None)
        .unwrap();
    std::thread::sleep(Duration::from_millis(200));
    let n = e
        .host
        .drain_events()
        .iter()
        .filter(|x| matches!(x, HostEvent::Toast { .. }))
        .count();
    assert!(
        n <= 6,
        "{n} toasts got through, the limit is 5 then 1 per 2 s"
    );
    assert!(n >= 1);
}

fn exec_json(e: &Env, id: &str, argv: serde_json::Value) -> serde_json::Value {
    host_call(e, id, "host.exec", json!({"argv": argv, "timeout_s": 20}))
}

#[test]
fn a_launcher_that_forks_keeps_its_child_and_a_daemon_holding_the_pipe_cannot_hang_the_call() {
    let e = env();
    fake("t.fork")
        .tail("[permissions]\nspawn = [\"sh\"]")
        .activate(&e);
    // the launcher starts a background program with its pipes closed and exits
    let t = Instant::now();
    let r = exec_json(
        &e,
        "t.fork",
        json!(["sh", "-c", "sleep 30 >/dev/null 2>&1 </dev/null & echo $!"]),
    );
    let pid: i32 = r["result"]["stdout"]
        .as_str()
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    assert!(t.elapsed() < Duration::from_secs(5));
    assert!(pid_alive(pid), "the launcher's child survives the launcher");
    unsafe { libc::kill(pid, libc::SIGKILL) };
    // a background program that keeps our stdout open: the call still returns promptly
    let t = Instant::now();
    let r = exec_json(&e, "t.fork", json!(["sh", "-c", "sleep 30 & echo $!"]));
    assert!(r["result"]["code"] == 0, "{r}");
    assert!(
        t.elapsed() < Duration::from_secs(5),
        "returned in {:?}, not after 30 s",
        t.elapsed()
    );
}

#[test]
fn stopping_an_extension_ends_its_running_exec_child() {
    let e = env();
    let pidfile = e.tmp.path().join("child.pid");
    fake("t.kid")
        .tail("[permissions]\nspawn = [\"sh\"]")
        .activate(&e);
    let host = e.host.clone();
    let pf = pidfile.clone();
    let h = std::thread::spawn(move || {
        host.call(
            "t.kid",
            "metadata.get",
            json!({"game": {"key": "g1-0000000000000001", "name": "__call__"}, "cmd": {"method": "host.exec", "params": {"argv": ["sh", "-c", format!("echo $$ > {}; exec sleep 30", pf.display())], "timeout_s": 60}}}),
            Some(Duration::from_secs(60)),
            None,
        )
    });
    assert!(wait_until(Duration::from_secs(5), || pidfile.exists()
        && !std::fs::read_to_string(&pidfile)
            .unwrap()
            .trim()
            .is_empty()));
    let pid: i32 = std::fs::read_to_string(&pidfile)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    assert!(pid_alive(pid));
    e.host.disable("t.kid").unwrap();
    assert!(
        wait_until(Duration::from_secs(5), || !pid_alive(pid)),
        "the exec child is gone after disable"
    );
    let _ = h.join();
}

#[test]
fn action_results_are_validated_by_the_host() {
    let e = env();
    fake("t.res")
        .kinds(&["actions"])
        .tail("[[action]]\nid = \"echo-result\"\nlabel = \"R\"\nrpc = true")
        .activate(&e);
    let run = |result: serde_json::Value| {
        e.host
            .invoke_action(
                "t.res:echo-result",
                &game("A"),
                Some(json!({"result": result})),
                None,
            )
            .unwrap()
    };
    for bad in [
        "steam://run/1",
        "file:///etc/passwd",
        "lutris:rungame/x",
        "http://x.example/",
        "https://u:p@x.example/",
    ] {
        let r = run(json!({"open_url": bad}));
        assert!(r.get("open_url").is_none(), "{bad} -> {r}");
        assert_eq!(r["toast"]["kind"], "warn", "{bad}");
    }
    let r = run(json!({"open_url": "https://www.protondb.com/app/1"}));
    assert_eq!(r["open_url"], "https://www.protondb.com/app/1");
    let r = run(json!({
        "toast": {"text": "x".repeat(1000), "kind": "weird"},
        "dialog": {"title": "T", "body": "b", "buttons": ["a", "b", "c", "d", 5]},
        "refresh": ["metadata", "bogus"], "other": 1
    }));
    assert_eq!(r["toast"]["text"].as_str().unwrap().len(), 300);
    assert_eq!(r["toast"]["kind"], "info");
    assert_eq!(r["dialog"]["buttons"], json!(["a", "b", "c"]));
    assert_eq!(r["refresh"], json!(["metadata"]));
    assert!(r.get("other").is_none());
    assert_eq!(run(json!("not an object")), json!({}));
}

#[test]
fn a_second_host_does_not_kill_the_first_hosts_extension() {
    let e = env_with(|c| c.sandbox = false); // the test reads the real pid
    let pidfile = e.tmp.path().join("pid");
    fake("t.own")
        .env("FAKE_PIDFILE", pidfile.to_str().unwrap())
        .activate(&e);
    assert!(call_meta(&e, "t.own", "warm").is_ok());
    let pid: i32 = std::fs::read_to_string(&pidfile)
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .parse()
        .unwrap();
    // the lco-ext tool (or a second app) opens a host on the same folders
    let mut cfg = lco_ext::host::HostConfig::new(e.paths.clone());
    cfg.policy = fast_policy();
    let second = lco_ext::host::ExtHost::new(cfg).expect("second host opens");
    std::thread::sleep(Duration::from_millis(300));
    assert!(
        pid_alive(pid),
        "the first host's extension was killed by the second host"
    );
    assert!(e.host.is_running("t.own"));
    drop(second);
    assert!(pid_alive(pid));
}

#[test]
fn shutdown_has_one_budget_and_nothing_starts_after_it() {
    let e = env();
    fake("t.sd1").activate(&e);
    fake("t.sd2").activate(&e);
    assert!(call_meta(&e, "t.sd1", "warm").is_ok());
    assert!(call_meta(&e, "t.sd2", "warm").is_ok());
    // t.sd1 is stuck in a request, so it cannot answer `shutdown`
    let host = e.host.clone();
    let h = std::thread::spawn(move || {
        host.call(
            "t.sd1",
            "metadata.get",
            json!({"game": game("__hang__").wire(false)}),
            Some(Duration::from_secs(10)),
            None,
        )
    });
    std::thread::sleep(Duration::from_millis(200));
    let t = Instant::now();
    e.host.shutdown();
    // shutdown_wait is 600 ms and kill_grace 300 ms in the tests: one budget, not 2 x 600 + 300
    assert!(
        t.elapsed() < Duration::from_millis(1150),
        "{:?}",
        t.elapsed()
    );
    assert!(!e.host.is_running("t.sd1") && !e.host.is_running("t.sd2"));
    let _ = h.join();
    // a job that races the shutdown cannot start a process
    let r = call_meta(&e, "t.sd2", "again");
    assert!(matches!(r, Err(CallError::NotEnabled(_))), "{r:?}");
    assert!(!e.host.is_running("t.sd2"));
}

#[test]
fn a_slow_start_blocks_neither_info_nor_stop_nor_other_callers() {
    let e = env();
    // initialize never answers: the start takes the whole init limit
    fake("t.slow")
        .flags("hang_init")
        .tail("[limits]\ninit_timeout_s = 2")
        .activate(&e);
    let host = e.host.clone();
    let starter = std::thread::spawn(move || host.start_ext("t.slow"));
    std::thread::sleep(Duration::from_millis(300)); // the start is in progress now
    let t = Instant::now();
    let info = e.host.info("t.slow");
    assert!(info.is_some());
    assert!(
        t.elapsed() < Duration::from_millis(200),
        "info waited {:?}",
        t.elapsed()
    );
    let t = Instant::now();
    e.host.disable("t.slow").unwrap();
    assert!(
        t.elapsed() < Duration::from_millis(400),
        "disable waited {:?}",
        t.elapsed()
    );
    let r = starter.join().unwrap();
    assert!(
        r.is_err(),
        "the start that was stopped ends in an error: {r:?}"
    );
    assert!(!e.host.is_running("t.slow"));
}

#[test]
fn a_start_stopped_while_starting_ends_the_exec_child_it_began() {
    // the epoch-mismatch path of `ensure_running` kills the broker's exec children too (the
    // child is in its own group, so killing the extension's group does not reach it)
    let e = env_with(|c| c.sandbox = false);
    fake("t.kidinit")
        .flags("exec_in_init,slow_init")
        .tail("[permissions]\nspawn = [\"sh\"]")
        .activate(&e);
    let pidfile = data_dir(&e, "t.kidinit").join("init-kid.pid");
    let host = e.host.clone();
    let starter = std::thread::spawn(move || host.start_ext("t.kidinit"));
    assert!(
        wait_until(Duration::from_secs(5), || std::fs::read_to_string(&pidfile)
            .map(|s| s.trim().parse::<i32>().is_ok())
            .unwrap_or(false)),
        "the exec child started during init"
    );
    let pid: i32 = std::fs::read_to_string(&pidfile)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    assert!(pid_alive(pid));
    e.host.disable("t.kidinit").unwrap();
    let r = starter.join().unwrap();
    assert!(matches!(r, Err(CallError::NotEnabled(_))), "{r:?}");
    assert!(
        wait_until(Duration::from_secs(5), || !pid_alive(pid)),
        "the exec child of a start that was stopped is gone"
    );
}

#[test]
fn a_stop_during_a_slow_start_leaves_no_second_group_next_to_the_first() {
    // r24-HL-3. Not sandboxed, so the process the host started is the python itself and it
    // really ignores SIGTERM; a long kill grace makes the window in which a second group could
    // start next to the dying first one a second wide (without the `stopping` hold in
    // `ensure_running` two groups are alive for the whole grace)
    let e = env_with(|c| {
        c.sandbox = false;
        c.policy.kill_grace = Duration::from_millis(1200);
    });
    // initialize answers late and the process ignores SIGTERM: ending it takes the kill grace
    let dir = fake("t.half")
        .flags("slow_init,ignore_term,ignore_eof")
        .activate(&e);
    // processes of the extension (the folder is their cwd)
    let live = |dir: &std::path::Path| {
        let mut groups = std::collections::BTreeSet::new();
        for d in std::fs::read_dir("/proc").unwrap().flatten() {
            let in_dir = std::fs::read_link(d.path().join("cwd"))
                .map(|c| c.starts_with(dir))
                .unwrap_or(false);
            let Ok(stat) = std::fs::read_to_string(d.path().join("stat")) else {
                continue;
            };
            // fields after the command: state, ppid, pgrp
            let rest: Vec<&str> = stat
                .rsplit_once(") ")
                .map(|x| x.1)
                .unwrap_or("")
                .split(' ')
                .collect();
            // the group leader the host started is the child of this test process
            if in_dir
                && rest.first() != Some(&"Z")
                && rest.get(1) == Some(&std::process::id().to_string().as_str())
            {
                groups.insert(rest[2].to_string());
            }
        }
        groups.len()
    };
    let host = e.host.clone();
    let first = std::thread::spawn(move || host.start_ext("t.half"));
    std::thread::sleep(Duration::from_millis(300)); // initialize is still sleeping
    e.host.disable("t.half").unwrap();
    e.host.enable("t.half").unwrap();
    let host = e.host.clone();
    let second = std::thread::spawn(move || host.start_ext("t.half"));
    // watch until both starts end: never two groups at once
    let mut most = 0;
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(4) && !(first.is_finished() && second.is_finished()) {
        most = most.max(live(&dir));
        std::thread::sleep(Duration::from_millis(10));
    }
    let r = first.join().unwrap();
    assert!(matches!(r, Err(CallError::NotEnabled(_))), "{r:?}");
    second.join().unwrap().unwrap();
    assert!(most <= 1, "{most} groups were alive at once");
    assert!(e.host.is_running("t.half"));
}

fn stopped_session() -> serde_json::Value {
    json!({"started_at": 1, "ended_at": 2, "active_s": 1, "paused_s": 0, "exit": "closed"})
}

#[test]
fn an_error_answer_to_an_event_is_handled_and_the_event_carries_its_id() {
    let e = env();
    fake("t.err")
        .kinds(&["events"])
        .tail("[permissions]\nevents = [\"game.stopped\"]")
        .activate(&e);
    write_data(&e, "t.err", "event_mode", "error");
    e.host
        .emit_game_stopped(&game_key("A", "g1-0000000000000a01"), stopped_session());
    assert!(wait_until(Duration::from_secs(5), || e
        .host
        .with_state(|s| s.pending_events("t.err", lco_state::now()))
        .unwrap()
        .is_empty()));
    let log = read_data(&e, "t.err", "events.log");
    assert_eq!(
        log.lines().count(),
        1,
        "answered with an error, not retried: {log}"
    );
    assert!(log.contains("id=") && !log.contains("id=None"), "{log}");
}

#[test]
fn an_event_the_extension_never_answers_is_given_up_after_five_attempts() {
    let e = env_with(|c| c.policy.max_failures = 50);
    fake("t.die")
        .kinds(&["events"])
        .tail("[permissions]\nevents = [\"game.stopped\"]")
        .activate(&e);
    write_data(&e, "t.die", "event_mode", "die");
    e.host
        .emit_game_stopped(&game_key("A", "g1-0000000000000a02"), stopped_session());
    // a second event behind it must still get through once the first is given up
    for _ in 0..12 {
        std::thread::sleep(Duration::from_millis(500));
        e.host.deliver_queued("t.die");
    }
    let log = read_data(&e, "t.die", "events.log");
    assert_eq!(
        log.lines().count(),
        5,
        "tried five times, then skipped: {log}"
    );
    let p = e
        .host
        .with_state(|s| s.pending_events("t.die", lco_state::now()))
        .unwrap();
    assert_eq!(p.len(), 1);
    assert_eq!(p[0].attempts, 5);
}

#[test]
fn the_game_starting_gate_has_one_budget_including_a_slow_start() {
    let e = env();
    for id in ["t.gs1", "t.gs2"] {
        fake(id)
            .flags("hang_init")
            .kinds(&["events"])
            .tail("[permissions]\nlaunch = true\nevents = [\"game.starting\"]\n[limits]\ninit_timeout_s = 4")
            .activate(&e);
    }
    let t = Instant::now();
    let r = e.host.emit_game_starting(&game("A"), "core.play");
    assert!(r.is_none(), "a slow extension never blocks the launch");
    assert!(
        t.elapsed() < Duration::from_millis(1300),
        "two hung starts took {:?}, the budget is 800 ms for all",
        t.elapsed()
    );
}

#[test]
fn a_slow_gate_extension_does_not_hide_a_veto_of_the_next_one() {
    // r24-HL-7: asked one after another, `a.slow` used up the budget and `z.limit` was never asked
    let e = env();
    fake("t.a-slow")
        .flags("hang_init")
        .kinds(&["events"])
        .tail("[permissions]\nlaunch = true\nevents = [\"game.starting\"]\n[limits]\ninit_timeout_s = 4")
        .activate(&e);
    fake("t.z-limit")
        .kinds(&["events"])
        .tail(GATE_TAIL)
        .activate(&e);
    assert!(call_meta(&e, "t.z-limit", "warm").is_ok());
    write_data(&e, "t.z-limit", "mode", "cancel");
    let t = Instant::now();
    let r = e.host.emit_game_starting(&game("A"), "core.play");
    assert_eq!(
        r.as_deref(),
        Some("Fake t.z-limit: nope"),
        "{:?}",
        t.elapsed()
    );
    assert!(
        t.elapsed() < Duration::from_millis(1300),
        "{:?}",
        t.elapsed()
    );
}

#[test]
fn files_an_extension_writes_do_not_look_like_an_update() {
    let e = env();
    let dir = fake("t.sig").activate(&e);
    assert!(call_meta(&e, "t.sig", "warm").is_ok());
    // what the language runtime writes (`__pycache__`) is not part of the folder the user agreed
    // to; any other new file is shipped content and withdraws consent (see
    // `a_data_file_added_next_to_the_program_withdraws_consent_and_stops_it_at_once`)
    std::fs::create_dir_all(dir.join("__pycache__")).unwrap();
    std::fs::write(dir.join("__pycache__/m.pyc"), "p").unwrap();
    e.host.rescan();
    assert!(
        e.host.is_running("t.sig"),
        "a rescan after its own writes must not stop it"
    );
    // a real change to the program does
    std::fs::write(dir.join("main.py"), "# changed\n").unwrap();
    e.host.rescan();
    assert!(!e.host.is_running("t.sig"));
}

#[test]
fn a_virtualenv_style_link_is_accepted_and_check_agrees_with_the_host() {
    let e = env();
    let d = e.tmp.path().join("t.venv");
    std::fs::create_dir_all(d.join("venv/bin")).unwrap();
    let py = lco_ext::manifest::which("python3").expect("python3 on PATH");
    std::os::unix::fs::symlink(&py, d.join("venv/bin/python")).unwrap();
    std::fs::copy(fake_main(), d.join("main.py")).unwrap();
    let manifest = |cmd: &str| {
        format!(
            "id = \"t.venv\"\nname = \"V\"\nversion = \"1.0.0\"\napi = \"1\"\nkinds = [\"metadata\"]\n[run]\ncommand = [{cmd}]\n[metadata]\nfields = [\"x.t.venv.note\"]\n[[field]]\nid = \"note\"\nlabel = \"N\"\nkind = \"text\"\n"
        )
    };
    std::fs::write(
        d.join("extension.toml"),
        manifest("\"venv/bin/python\", \"main.py\""),
    )
    .unwrap();
    assert!(
        lco_ext::manifest::check_dir(&d).ok(),
        "{:?}",
        lco_ext::manifest::check_dir(&d).diags
    );
    let user = e.paths.user.join("t.venv");
    std::fs::create_dir_all(&e.paths.user).unwrap();
    std::fs::rename(&d, &user).unwrap();
    e.host.rescan();
    e.host.grant_consent("t.venv").unwrap();
    e.host.enable("t.venv").unwrap();
    assert!(call_meta(&e, "t.venv", "A").is_ok(), "a venv python runs");
    // outside the folder: check and host both say no
    for bad in ["\"/usr/bin/env\", \"python3\"", "\"../x/python\""] {
        std::fs::write(user.join("extension.toml"), manifest(bad)).unwrap();
        let rep = lco_ext::manifest::check_dir(&user);
        assert!(!rep.ok(), "{bad} should not pass check");
    }
    assert!(lco_ext::supervisor::resolve_program(&user, "/usr/bin/env").is_err());
}

#[test]
fn a_damaged_or_newer_state_file_is_reported_and_writes_are_refused() {
    // damaged: moved aside, a fresh one is started, and the host says so
    let tmp = tempfile::tempdir_in(scratch()).unwrap();
    let paths = lco_ext::HostPaths::under(tmp.path());
    std::fs::create_dir_all(paths.state_db().parent().unwrap()).unwrap();
    std::fs::write(
        paths.state_db(),
        b"this is not a database at all, just text",
    )
    .unwrap();
    let host = lco_ext::host::ExtHost::new(lco_ext::host::HostConfig::new(paths.clone())).unwrap();
    let n = host.state_notice().expect("a notice for a damaged file");
    assert!(n.contains("damaged"), "{n}");
    assert!(!host.state_is_read_only());
    drop(host);
    // newer: opened read-only, and turning an extension on fails with the reason
    let tmp = tempfile::tempdir_in(scratch()).unwrap();
    let paths = lco_ext::HostPaths::under(tmp.path());
    std::fs::create_dir_all(paths.state_db().parent().unwrap()).unwrap();
    {
        let db = lco_state::StateDb::open(&paths.state_db()).unwrap();
        db.conn
            .execute(
                "INSERT INTO schema_version (version, name, applied_at) VALUES (9999, 'future', 1)",
                [],
            )
            .unwrap();
    }
    let mut cfg = lco_ext::host::HostConfig::new(paths.clone());
    cfg.policy = fast_policy();
    let host = lco_ext::host::ExtHost::new(cfg).unwrap();
    assert!(host.state_is_read_only());
    assert!(host.state_notice().unwrap().contains("newer"));
    fake("t.ro").write_into(&paths.user);
    host.rescan();
    assert!(
        host.grant_consent("t.ro").is_err(),
        "no writes into a newer file"
    );
}

#[test]
fn time_spent_in_a_host_call_is_not_the_extensions_failure() {
    let e = env();
    fake("t.hostwait")
        .tail("[permissions]\nspawn = [\"sleep\"]")
        .activate(&e);
    let _ = crashed(&e);
    // the extension waits 2 s inside host.exec; its request has 400 ms
    let r = e.host.call(
        "t.hostwait",
        "metadata.get",
        json!({"game": {"key": "g1-0000000000000001", "name": "__call__"}, "cmd": {"method": "host.exec", "params": {"argv": ["sleep", "2"], "timeout_s": 10}}}),
        Some(Duration::from_millis(400)),
        None,
    );
    assert!(matches!(r, Err(CallError::Timeout)), "{r:?}");
    assert_eq!(crashed(&e), 0, "no failure counted for a host-side wait");
    assert_eq!(e.host.info("t.hostwait").unwrap().failures, 0);
    assert!(e.host.is_running("t.hostwait"));
}

#[test]
fn the_default_policy_is_the_protocols() {
    let p = lco_ext::host::Policy::default();
    assert_eq!(
        p.backoff,
        [
            Duration::from_secs(1),
            Duration::from_secs(5),
            Duration::from_secs(30),
            Duration::from_secs(300)
        ]
    );
    assert_eq!(p.window, Duration::from_secs(600));
    assert_eq!(p.max_failures, 5);
    assert_eq!(p.kill_grace, Duration::from_secs(1));
    assert_eq!(p.shutdown_wait, Duration::from_secs(2));
    assert_eq!(p.rate_wait, Duration::from_secs(5));
    // shorter than the default request timeout, or -32003 would never arrive (r5-EP-2)
    assert!(p.rate_wait < Duration::from_secs(10));
    assert_eq!(p.prompt_timeout, Duration::from_secs(120));
    assert_eq!(p.long_idle, Duration::from_secs(60));
    assert_eq!(p.starting_budget, Duration::from_secs(5));
    assert_eq!(p.cancel_grace, Duration::from_secs(5));
}

#[test]
fn max_concurrency_limits_requests_in_flight() {
    let e = env();
    fake("t.conc").run("max_concurrency = 1").activate(&e);
    assert!(call_meta(&e, "t.conc", "warm").is_ok());
    // one request holds the only slot; a second waits and is not sent while it runs
    let t = Instant::now();
    std::thread::scope(|s| {
        s.spawn(|| {
            let _ = e.host.call(
                "t.conc",
                "metadata.get",
                json!({"game": game("__slow__").wire(false)}),
                Some(Duration::from_secs(5)),
                None,
            );
        });
        std::thread::sleep(Duration::from_millis(50));
        let r = call_meta(&e, "t.conc", "second");
        assert!(r.is_ok(), "{r:?}");
    });
    assert!(
        t.elapsed() >= Duration::from_millis(300),
        "the second waited for the first (0.3 s)"
    );
}

#[test]
fn host_log_is_cut_and_rotated() {
    let e = env();
    fake("t.logs")
        .kinds(&["actions"])
        .tail("[[action]]\nid = \"biglogs\"\nlabel = \"L\"\nrpc = true")
        .activate(&e);
    e.host
        .invoke_action("t.logs:biglogs", &game("A"), None, None)
        .unwrap();
    let log = e.paths.log_file("t.logs");
    assert!(
        wait_until(Duration::from_secs(5), || {
            let mut rotated = log.as_os_str().to_owned();
            rotated.push(".1");
            std::path::Path::new(&rotated).exists()
        }),
        "30 lines of 60 KiB pass 1 MiB: the file was rotated"
    );
    let size = std::fs::metadata(&log).map(|m| m.len()).unwrap_or(0);
    assert!(
        size < 1024 * 1024 + 64 * 1024,
        "the live file stays near the limit: {size}"
    );
}

#[test]
fn app_start_extensions_start_on_their_own_threads() {
    let e = env();
    let slow = fake("t.slow-start")
        .flags("hang_init")
        .run("start = \"app-start\"")
        .tail("[limits]\ninit_timeout_s = 30")
        .activate(&e);
    let _ = slow;
    let pidfile = e.tmp.path().join("quick.pid");
    fake("t.quick-start")
        .run("start = \"app-start\"")
        .env("FAKE_PIDFILE", pidfile.to_str().unwrap())
        .activate(&e);
    let t = Instant::now();
    e.host.start_app_start_extensions();
    assert!(
        t.elapsed() < Duration::from_millis(500),
        "the call waited for a start: {:?}",
        t.elapsed()
    );
    // the second extension is not held up behind the hung first one
    assert!(
        wait_until(Duration::from_secs(5), || e
            .host
            .is_running("t.quick-start")),
        "the quick extension did not start while the other hangs in initialize"
    );
}

/// A prompt bridge whose dialog stays open until `release()`; it records what it was asked.
struct HeldUi {
    log: std::sync::Mutex<Vec<String>>,
    open: (std::sync::Mutex<bool>, std::sync::Condvar),
}

impl HeldUi {
    fn new() -> std::sync::Arc<HeldUi> {
        std::sync::Arc::new(HeldUi {
            log: Default::default(),
            open: (std::sync::Mutex::new(true), std::sync::Condvar::new()),
        })
    }
    fn hold(&self) {
        *self.open.0.lock().unwrap() = true;
    }
    fn release(&self) {
        *self.open.0.lock().unwrap() = false;
        self.open.1.notify_all();
    }
    fn log(&self) -> Vec<String> {
        self.log.lock().unwrap().clone()
    }
}

impl lco_ext::host::UiBridge for HeldUi {
    fn prompt(&self, ext: &str, _: &serde_json::Value) -> Option<serde_json::Value> {
        self.log.lock().unwrap().push(format!("prompt {ext}"));
        let mut g = self.open.0.lock().unwrap();
        while *g {
            g = self.open.1.wait(g).unwrap();
        }
        Some(json!({"value": "late"}))
    }
    fn cancel(&self, ext: &str) {
        self.log.lock().unwrap().push(format!("cancel {ext}"));
    }
}

const PROMPT_ACTION: &str = "[[action]]\nid = \"prompt\"\nlabel = \"Q\"\nrpc = true";

fn prompt_text(r: &Result<serde_json::Value, lco_ext::CallError>) -> String {
    r.as_ref()
        .map(|v| v["toast"]["text"].as_str().unwrap_or("").to_string())
        .unwrap_or_else(|e| e.to_string())
}

#[test]
fn an_extension_has_one_open_prompt_and_a_stopped_one_is_taken_back() {
    let ui = HeldUi::new();
    let ui2 = ui.clone();
    let e = env_with(move |c| {
        c.ui = Some(ui2);
        c.policy.prompt_timeout = Duration::from_secs(20);
    });
    fake("t.p1")
        .kinds(&["actions"])
        .tail("[[action]]\nid = \"prompt-twice\"\nlabel = \"Q\"\nrpc = true")
        .activate(&e);
    let host = e.host.clone();
    let first =
        std::thread::spawn(move || host.invoke_action("t.p1:prompt-twice", &game("A"), None, None));
    assert!(wait_until(Duration::from_secs(5), || ui
        .log()
        .contains(&"prompt t.p1".to_string())));
    // the second prompt of the same extension is cancelled at once and never reaches the dialog
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(
        ui.log().iter().filter(|l| *l == "prompt t.p1").count(),
        1,
        "{:?}",
        ui.log()
    );
    ui.release();
    let r = first.join().unwrap();
    let text = prompt_text(&r);
    // which of the two requests got the dialog depends on arrival order; exactly one did
    let answers: Vec<serde_json::Value> = serde_json::from_str(&text).unwrap();
    let cancelled = answers
        .iter()
        .filter(|a| a["cancelled"] == json!(true))
        .count();
    let shown = answers
        .iter()
        .filter(|a| a["value"] == json!("late"))
        .count();
    assert_eq!(
        (cancelled, shown),
        (1, 1),
        "second one cancelled, not shown: {text}"
    );
    assert_eq!(
        ui.log().iter().filter(|l| *l == "prompt t.p1").count(),
        1,
        "{:?}",
        ui.log()
    );
    // stopping the extension closes its open dialog through the bridge
    ui.hold();
    let host = e.host.clone();
    let again =
        std::thread::spawn(move || host.invoke_action("t.p1:prompt-twice", &game("A"), None, None));
    assert!(wait_until(Duration::from_secs(5), || ui
        .log()
        .iter()
        .filter(|l| *l == "prompt t.p1")
        .count()
        == 2));
    e.host.disable("t.p1").unwrap();
    assert!(
        wait_until(Duration::from_secs(5), || ui
            .log()
            .contains(&"cancel t.p1".to_string())),
        "{:?}",
        ui.log()
    );
    ui.release();
    let _ = again.join();
}

#[test]
fn a_prompt_waiting_for_its_turn_is_dropped_when_its_extension_stops() {
    let ui = HeldUi::new();
    let ui2 = ui.clone();
    let e = env_with(move |c| {
        c.ui = Some(ui2);
        c.policy.prompt_timeout = Duration::from_secs(20);
    });
    fake("t.pa")
        .kinds(&["actions"])
        .tail(PROMPT_ACTION)
        .activate(&e);
    fake("t.pb")
        .kinds(&["actions"])
        .tail(PROMPT_ACTION)
        .activate(&e);
    let h1 = e.host.clone();
    let a = std::thread::spawn(move || h1.invoke_action("t.pa:prompt", &game("A"), None, None));
    assert!(wait_until(Duration::from_secs(5), || ui
        .log()
        .contains(&"prompt t.pa".to_string())));
    let h2 = e.host.clone();
    let b = std::thread::spawn(move || h2.invoke_action("t.pb:prompt", &game("A"), None, None));
    std::thread::sleep(Duration::from_millis(300)); // b is queued behind a
    e.host.disable("t.pb").unwrap();
    let r = b.join().unwrap();
    let _ = r;
    ui.release();
    let _ = a.join();
    std::thread::sleep(Duration::from_millis(300));
    assert!(
        !ui.log().contains(&"prompt t.pb".to_string()),
        "a stopped extension's prompt was still shown: {:?}",
        ui.log()
    );
}

#[test]
fn a_new_process_does_not_start_until_the_old_group_is_dead() {
    // the old extension ignores SIGTERM and shutdown, so its stop takes shutdown_wait + kill_grace
    let e = env_with(|c| c.sandbox = false); // real pids
    let pidfile = e.tmp.path().join("pid");
    fake("t.slowstop")
        .idle(1)
        .flags("ignore_term")
        .env("FAKE_PIDFILE", pidfile.to_str().unwrap())
        .activate(&e);
    call_meta(&e, "t.slowstop", "warm").unwrap();
    // the idle stop begins: the process is taken out and is dying
    assert!(
        wait_until(Duration::from_secs(5), || !e.host.is_running("t.slowstop")),
        "the idle stop never came"
    );
    let t = Instant::now();
    let r = call_meta(&e, "t.slowstop", "again");
    assert!(r.is_ok(), "{r:?}");
    assert!(
        t.elapsed() >= Duration::from_millis(100),
        "the call did not wait for the old group ({:?})",
        t.elapsed()
    );
    let seen = read_data(&e, "t.slowstop", "old_alive.log");
    assert_eq!(
        seen.trim(),
        "dead",
        "the new process started while the old one was alive: {seen:?}"
    );
    // and the pid file now names the new group, not nothing
    let pf = e.paths.pid_dir().join("t.slowstop.pid");
    assert!(
        pf.exists(),
        "the late stop of the old process deleted the new one's pid file"
    );
}

#[test]
fn an_extension_that_ignores_sigterm_is_killed_after_the_grace_time() {
    let e = env_with(|c| c.sandbox = false); // the test reads the real pid
    let pidfile = e.tmp.path().join("pid");
    fake("t.stubborn")
        .flags("ignore_term")
        .env("FAKE_PIDFILE", pidfile.to_str().unwrap())
        .activate(&e);
    call_meta(&e, "t.stubborn", "warm").unwrap();
    let pid: i32 = std::fs::read_to_string(&pidfile)
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .parse()
        .unwrap();
    assert!(pid_alive(pid));
    let t = Instant::now();
    e.host.disable("t.stubborn").unwrap();
    assert!(
        !pid_alive(pid),
        "SIGTERM was ignored and SIGKILL did not follow"
    );
    assert!(t.elapsed() < Duration::from_secs(5), "{:?}", t.elapsed());
}

#[test]
fn a_child_in_its_own_session_does_not_outlive_the_sandbox() {
    if !lco_ext::supervisor::sandbox_available() && skip_or_fail("bwrap does not work here") {
        return;
    }
    let e = env();
    let dir = fake("t.sess").flags("setsid_child").activate(&e);
    call_meta(&e, "t.sess", "warm").unwrap();
    assert!(!read_data(&e, "t.sess", "setsid.pid").trim().is_empty());
    let in_dir = |dir: &std::path::Path| {
        std::fs::read_dir("/proc")
            .unwrap()
            .flatten()
            .filter_map(|d| std::fs::read_link(d.path().join("cwd")).ok())
            .any(|cwd| cwd.starts_with(dir))
    };
    assert!(in_dir(&dir), "the extension runs with its folder as cwd");
    e.host.disable("t.sess").unwrap();
    assert!(
        wait_until(Duration::from_secs(3), || !in_dir(&dir)),
        "a setsid child survived the stop (the pid namespace should end it)"
    );
}

#[test]
fn stderr_flood_is_rotated_and_bounded() {
    let e = env();
    fake("t.spam").flags("spam_stderr").activate(&e);
    call_meta(&e, "t.spam", "warm").unwrap();
    let log = e.paths.log_file("t.spam");
    let rotated = std::path::PathBuf::from(format!("{}.1", log.display()));
    assert!(
        wait_until(Duration::from_secs(10), || rotated.exists()),
        "2.4 MB of stderr did not rotate the log"
    );
    let size = |p: &std::path::Path| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
    assert!(size(&log) <= 1024 * 1024 + 4096, "{}", size(&log));
    assert!(size(&rotated) <= 1024 * 1024 + 4096, "{}", size(&rotated));
}

#[test]
fn an_extension_started_by_a_thread_that_exits_keeps_running() {
    // PR_SET_PDEATHSIG fires when the *thread* that forked the child exits; the host forks from
    // its own spawner thread, so a caller thread that ends must not take the extension with it
    let e = env();
    fake("t.thr").activate(&e);
    let host = e.host.clone();
    std::thread::spawn(move || {
        host.call(
            "t.thr",
            "metadata.get",
            json!({"game": {"key": "g1-0000000000000001", "name": "warm"}}),
            None,
            None,
        )
        .unwrap();
    })
    .join()
    .unwrap();
    std::thread::sleep(Duration::from_millis(300));
    assert!(
        e.host.is_running("t.thr"),
        "the extension died with the thread that started it"
    );
    assert!(call_meta(&e, "t.thr", "again").is_ok());
    assert_eq!(
        read_data(&e, "t.thr", "starts.log").lines().count(),
        1,
        "it was started once"
    );
}

#[test]
fn a_flood_of_done_notices_and_of_invalidations_is_limited() {
    let e = env();
    fake("t.flood2")
        .kinds(&["library", "actions"])
        .tail("[library]\nsource_id = \"flood2\"\n[[action]]\nid = \"done-flood\"\nlabel = \"D\"\nrpc = true\n[[action]]\nid = \"invalidate-flood\"\nlabel = \"I\"\nrpc = true")
        .activate(&e);
    e.host.drain_events();
    for a in [
        "t.flood2:done-flood",
        "t.flood2:invalidate-flood",
        // a later request is answered after the notices before it were read (one reader)
        "t.flood2:done-flood",
        "t.flood2:invalidate-flood",
    ] {
        e.host.invoke_action(a, &game("A"), None, None).unwrap();
    }
    let evs = e.host.drain_events();
    let done = evs
        .iter()
        .filter(|x| matches!(x, HostEvent::Progress { done: true, .. }))
        .count();
    let inv = evs
        .iter()
        .filter(|x| matches!(x, HostEvent::LibraryInvalidated { .. }))
        .count();
    assert!(
        (1..=30).contains(&done),
        "{done} done notices got through 200 sent"
    );
    assert!(
        (1..=12).contains(&inv),
        "{inv} invalidations got through 200 sent"
    );
}

#[test]
fn toast_text_loses_control_and_bidi_characters() {
    let e = env();
    fake("t.ctl")
        .kinds(&["actions"])
        .tail("[[action]]\nid = \"toast-ctl\"\nlabel = \"T\"\nrpc = true")
        .activate(&e);
    e.host.drain_events();
    e.host
        .invoke_action("t.ctl:toast-ctl", &game("A"), None, None)
        .unwrap();
    std::thread::sleep(Duration::from_millis(200));
    let texts: Vec<String> = e
        .host
        .drain_events()
        .into_iter()
        .filter_map(|x| match x {
            HostEvent::Toast { text, .. } => Some(text),
            _ => None,
        })
        .collect();
    assert_eq!(texts, vec!["ok[2Jbadend".to_string()]);
}

#[test]
fn shutdown_cancels_a_running_job_and_a_queued_one_never_starts() {
    use lco_ext::scheduler::Priority;
    use std::sync::Arc;
    let e = env_with(|c| c.scheduler_workers = 1);
    let started = Arc::new(AtomicBool::new(false));
    let saw = Arc::new(AtomicBool::new(false));
    let queued_ran = Arc::new(AtomicBool::new(false));
    let (s, w) = (started.clone(), saw.clone());
    e.host.scheduler().submit(Priority::Visible, move |cancel| {
        s.store(true, Ordering::SeqCst);
        // runs until its token is set (bounded, so a missing cancel fails the test below)
        let end = Instant::now() + Duration::from_secs(8);
        while Instant::now() < end {
            if cancel.load(Ordering::SeqCst) {
                w.store(true, Ordering::SeqCst);
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    });
    let q = queued_ran.clone();
    e.host
        .scheduler()
        .submit(Priority::Visible, move |_| q.store(true, Ordering::SeqCst));
    assert!(wait_until(Duration::from_secs(2), || started.load(Ordering::SeqCst)));
    e.host.shutdown();
    assert!(
        wait_until(Duration::from_secs(2), || saw.load(Ordering::SeqCst)),
        "the running job did not see its token after shutdown"
    );
    assert!(e.host.scheduler().wait_idle(Duration::from_secs(2)));
    assert!(
        !queued_ran.load(Ordering::SeqCst),
        "a queued job ran after shutdown"
    );
}

const GATE_TAIL: &str = "[permissions]\nlaunch = true\nevents = [\"game.starting\"]";

fn hang(
    e: &Env,
    id: &str,
    cancel: &AtomicBool,
    timeout: Duration,
) -> Result<serde_json::Value, CallError> {
    e.host.call(
        id,
        "metadata.get",
        json!({"game": game("__hang__").wire(false)}),
        Some(timeout),
        Some(cancel),
    )
}

#[test]
fn the_launch_gate_has_its_own_slot_while_prefetch_holds_every_request_slot() {
    let e = env();
    fake("t.gate")
        .flags("threaded")
        .kinds(&["events"])
        .run("max_concurrency = 4")
        .tail(GATE_TAIL)
        .activate(&e);
    assert!(call_meta(&e, "t.gate", "warm").is_ok());
    write_data(&e, "t.gate", "mode", "cancel");
    let stop = AtomicBool::new(false);
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| hang(&e, "t.gate", &stop, Duration::from_secs(20)));
        }
        // all four request slots are in use (each request has reached the extension)
        assert!(wait_until(Duration::from_secs(5), || {
            read_data(&e, "t.gate", "calls.log")
                .matches("__hang__")
                .count()
                == 4
        }));
        let r = e.host.emit_game_starting(&game("A"), "core.play");
        stop.store(true, Ordering::SeqCst);
        assert_eq!(
            r.as_deref(),
            Some("Fake t.gate: nope"),
            "the gate must reach the extension although the 4 request slots are taken"
        );
    });
}

#[test]
fn a_request_that_gave_up_keeps_its_slot_until_the_extension_answers() {
    let e = env();
    fake("t.park")
        .flags("threaded")
        .run("max_concurrency = 1")
        .activate(&e);
    assert!(call_meta(&e, "t.park", "warm").is_ok());
    let t0 = Instant::now();
    // the extension answers after 0.3 s; the host stops waiting at 0.1 s
    let r = e.host.call(
        "t.park",
        "metadata.get",
        json!({"game": game("__slow__").wire(false)}),
        Some(Duration::from_millis(100)),
        None,
    );
    assert!(matches!(r, Err(CallError::Timeout)), "{r:?}");
    // the next request must not be sent while the first is still being worked on
    let r = call_meta(&e, "t.park", "next");
    assert!(r.is_ok(), "{r:?}");
    assert!(
        t0.elapsed() >= Duration::from_millis(280),
        "sent at {:?}: the abandoned request's slot was given away",
        t0.elapsed()
    );
}

#[test]
fn a_slot_kept_for_a_silent_extension_is_given_back_after_the_grace() {
    let e = env();
    fake("t.silent")
        .flags("threaded")
        .run("max_concurrency = 1")
        .activate(&e);
    assert!(call_meta(&e, "t.silent", "warm").is_ok());
    let none = AtomicBool::new(false);
    let r = hang(&e, "t.silent", &none, Duration::from_millis(200));
    assert!(matches!(r, Err(CallError::Timeout)), "{r:?}");
    // the grace is 600 ms in the test policy: the next request waits for it, then goes
    let t = Instant::now();
    let r = e.host.call(
        "t.silent",
        "metadata.get",
        json!({"game": game("next").wire(false)}),
        Some(Duration::from_secs(3)),
        None,
    );
    assert!(r.is_ok(), "{r:?}");
    assert!(
        t.elapsed() >= Duration::from_millis(300),
        "{:?}",
        t.elapsed()
    );
}

#[test]
fn requests_waiting_when_an_extension_is_stopped_are_failed_at_once() {
    let e = env();
    // a sequential extension: its answer to `shutdown` would queue behind the hung request, so
    // without the early failure the caller waits out the whole shutdown wait (600 ms) and the kill
    fake("t.pend").activate(&e);
    assert!(call_meta(&e, "t.pend", "warm").is_ok());
    let none = AtomicBool::new(false);
    std::thread::scope(|s| {
        let h = s.spawn(|| {
            let r = hang(&e, "t.pend", &none, Duration::from_secs(20));
            (r, Instant::now())
        });
        assert!(wait_until(Duration::from_secs(5), || {
            read_data(&e, "t.pend", "calls.log").contains("__hang__")
        }));
        let t = Instant::now();
        e.host.shutdown();
        let (r, at) = h.join().unwrap();
        assert!(r.is_err(), "{r:?}");
        assert!(
            at.duration_since(t) < Duration::from_millis(250),
            "the waiting request was failed {:?} after the stop began",
            at.duration_since(t)
        );
    });
}

#[test]
fn a_second_host_does_not_start_extensions() {
    let e = env();
    fake("t.nostart").activate(&e);
    let mut cfg = lco_ext::host::HostConfig::new(e.paths.clone());
    cfg.policy = fast_policy();
    cfg.net_override.clear();
    let second = lco_ext::host::ExtHost::new(cfg).expect("second host opens");
    second.rescan();
    let r = second.call(
        "t.nostart",
        "metadata.get",
        json!({"game": game("x").wire(false)}),
        None,
        None,
    );
    assert!(
        matches!(&r, Err(CallError::NotEnabled(why)) if why == "not-owner"),
        "{r:?}"
    );
    assert!(!second.is_running("t.nostart"));
    // the owner still starts it
    assert!(call_meta(&e, "t.nostart", "x").is_ok());
}

#[test]
fn withdrawing_consent_stops_the_running_process() {
    let e = env_with(|c| c.sandbox = false); // the extension's folder is writable
    let dir = fake("t.wd").activate(&e);
    assert!(call_meta(&e, "t.wd", "warm").is_ok());
    // a changed permission table withdraws consent
    let mut toml = std::fs::read_to_string(dir.join("extension.toml")).unwrap();
    toml.push_str("\n[permissions]\nnetwork = [\"example.org\"]\n");
    std::fs::write(dir.join("extension.toml"), toml).unwrap();
    e.host.rescan();
    // stopped by rescan itself, not by the 500 ms reaper some time later
    assert!(
        !e.host.is_running("t.wd"),
        "a process whose consent is withdrawn must not keep running"
    );
}

#[test]
fn a_data_file_added_next_to_the_program_withdraws_consent_and_the_reaper_stops_it() {
    // r2a-xd1-2: what really happens. The content hash changes, `rescan` turns `enabled` off
    // (reason consent) but leaves the process; the reaper stops it within about 500 ms. Until
    // then the process keeps its rights: the broker does not check consent per call
    let e = env_with(|c| c.sandbox = false);
    let dir = fake("t.wdf").activate(&e);
    assert!(call_meta(&e, "t.wdf", "warm").is_ok());
    assert!(e.host.is_running("t.wdf"));
    std::fs::write(dir.join("data.txt"), "new data the user never saw").unwrap();
    e.host.rescan();
    let st = e.host.with_state(|s| s.ext_state("t.wdf")).unwrap();
    assert!(!st.enabled, "consent is withdrawn by the new file");
    assert_eq!(st.disabled_reason, "consent");
    assert!(
        wait_until(Duration::from_secs(5), || !e.host.is_running("t.wdf")),
        "the reaper stops a process whose consent is gone"
    );
}

#[test]
fn a_running_extension_survives_a_cleared_required_setting_but_not_a_switch_in_state_db() {
    // r24-RE-8: the reaper stops a process for `enabled = false` or withdrawn consent only. A
    // required value the user clears while it runs ("needs setup") stops the next start, not
    // the process that is running
    let e = env_with(|c| c.sandbox = false);
    fake("t.reap")
        .tail("[[setting]]\nkey = \"api_key\"\ntype = \"secret\"\nlabel = \"API key\"\nrequired = true")
        .activate(&e);
    e.host
        .set_setting("t.reap", "api_key", json!("k-12345678"))
        .unwrap();
    assert!(call_meta(&e, "t.reap", "warm").is_ok());
    e.host.clear_secret("t.reap", "api_key").unwrap();
    assert_eq!(
        e.host.info("t.reap").unwrap().status,
        lco_ext::host::ExtStatus::NeedsSetup
    );
    // the reaper looks every 500 ms: three looks go by
    std::thread::sleep(Duration::from_millis(1600));
    assert!(
        e.host.is_running("t.reap"),
        "a cleared required setting must not stop the running process"
    );
    // control: the same reaper does stop it for the reason it is there for
    e.host
        .with_state(|s| s.ext_set_enabled("t.reap", false, "cli"))
        .unwrap();
    assert!(
        wait_until(Duration::from_secs(5), || !e.host.is_running("t.reap")),
        "the reaper was alive and looking"
    );
}

#[test]
fn an_unreadable_manifest_does_not_turn_the_extension_off() {
    let e = env();
    let dir = fake("t.half").activate(&e);
    let good = std::fs::read_to_string(dir.join("extension.toml")).unwrap();
    std::fs::write(dir.join("extension.toml"), &good[..good.len() / 2]).unwrap();
    let r = call_meta(&e, "t.half", "x");
    assert!(matches!(r, Err(CallError::Start(_))), "{r:?}");
    std::fs::write(dir.join("extension.toml"), &good).unwrap();
    assert!(
        call_meta(&e, "t.half", "x").is_ok(),
        "enabled was left alone"
    );
}

#[test]
fn a_reading_host_never_recovers_a_damaged_state_file() {
    let e = env();
    let db = e.paths.state_db();
    drop(e.host.clone());
    // a file that is not a database: the owner would move it aside and start a new one
    let junk = b"this is not a sqlite file, it is damaged".repeat(20);
    let tmp = tempfile::tempdir_in(scratch()).unwrap();
    let paths = lco_ext::paths::HostPaths::under(tmp.path());
    std::fs::create_dir_all(db.parent().unwrap()).ok();
    std::fs::create_dir_all(paths.state_db().parent().unwrap()).unwrap();
    std::fs::write(paths.state_db(), &junk).unwrap();
    let mut cfg = lco_ext::host::HostConfig::new(paths.clone());
    cfg.policy = fast_policy();
    cfg.state_read_only = true;
    let r = lco_ext::host::ExtHost::new(cfg);
    assert!(r.is_err(), "a read-only host must not open a damaged file");
    assert_eq!(
        std::fs::read(paths.state_db()).unwrap(),
        junk,
        "the file was left as it was"
    );
    let names: Vec<_> = std::fs::read_dir(paths.state_db().parent().unwrap())
        .unwrap()
        .flatten()
        .map(|x| x.file_name())
        .collect();
    assert_eq!(
        names.len(),
        1,
        "nothing was moved aside or created: {names:?}"
    );
}

#[test]
fn two_threads_setting_different_keys_lose_nothing() {
    let e = env();
    fake("t.set")
        .tail("[[setting]]\nkey = \"a\"\ntype = \"text\"\nlabel = \"A\"\n[[setting]]\nkey = \"b\"\ntype = \"text\"\nlabel = \"B\"")
        .activate(&e);
    let mut hs = vec![];
    for k in ["a", "b"] {
        let host = e.host.clone();
        hs.push(std::thread::spawn(move || {
            for i in 0..60 {
                host.set_setting("t.set", k, json!(format!("{k}{i}")))
                    .unwrap();
            }
        }));
    }
    for h in hs {
        h.join().unwrap();
    }
    let stored = lco_ext::settings::load(&e.paths.settings_file("t.set"));
    assert_eq!(stored.get("a"), Some(&json!("a59")), "{stored:?}");
    assert_eq!(stored.get("b"), Some(&json!("b59")), "{stored:?}");
    let left: Vec<_> = std::fs::read_dir(e.paths.settings_file("t.set").parent().unwrap())
        .unwrap()
        .flatten()
        .map(|x| x.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".tmp"))
        .collect();
    assert!(left.is_empty(), "{left:?}");
}

#[test]
fn dynamic_actions_from_an_extension_are_cleaned_and_bounded() {
    let e = env();
    fake("t.dyn").kinds(&["actions"]).activate(&e);
    std::fs::create_dir_all(data_dir(&e, "t.dyn")).unwrap();
    write_data(&e, "t.dyn", "list_mode", "hostile");
    let list = e.host.dynamic_actions(&game("Tetris"));
    assert_eq!(list.len(), 1, "{list:?}");
    let a = &list[0];
    assert!(a.label.chars().count() <= 60, "{}", a.label);
    assert!(a.label.starts_with("ABC[2J"), "{:?}", a.label);
    assert!(a.icon.chars().count() <= 32);
    let c = a.confirm.as_deref().unwrap();
    assert!(c.chars().count() <= 300 && c.starts_with("cd"), "{c:?}");
    assert!(
        a.id.chars().count() <= "t.dyn:".len() + 64,
        "{}",
        a.id.len()
    );
}

#[test]
fn a_veto_reason_is_cleaned_cut_and_names_the_extension() {
    let e = env();
    fake("t.veto")
        .kinds(&["actions"])
        .tail("[permissions]\nevents = [\"game.starting\"]\nlaunch = true\n")
        .activate(&e);
    write_data(&e, "t.veto", "mode", "cancel_hostile");
    let why = e
        .host
        .emit_game_starting(&game("Tetris"), "core.play")
        .expect("vetoed");
    assert!(
        why.starts_with("Fake t.veto: Lutris Console says enter your password"),
        "{why:?}"
    );
    assert!(
        !why.chars()
            .any(|c| lco_ext::manifest::is_unsafe_display_char(c) || c == '\n'),
        "{why:?}"
    );
    assert!(why.chars().count() <= 260, "{}", why.chars().count());
}

#[test]
fn a_prompt_with_no_dialog_fails_with_unavailable_not_cancelled() {
    // r24-HX-7: `cancelled` means the user said no; no UI bridge is a different answer
    let e = env();
    fake("t.noui")
        .kinds(&["actions"])
        .tail(PROMPT_ACTION)
        .activate(&e);
    let r = e
        .host
        .invoke_action("t.noui:prompt", &game("A"), None, None);
    let text = prompt_text(&r);
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(v, json!({"error": -32004}), "{text}");
}

#[test]
fn an_extension_switched_off_in_state_db_by_another_process_is_stopped() {
    // r24-RE-8: `lco-ext disable` only writes state.db; the running console must notice
    let e = env();
    fake("t.cli").activate(&e);
    assert!(call_meta(&e, "t.cli", "warm").is_ok());
    assert!(e.host.is_running("t.cli"));
    // what another process does: write the row, not through this host
    e.host
        .with_state(|s| s.ext_set_enabled("t.cli", false, "cli"))
        .unwrap();
    assert!(
        wait_until(Duration::from_secs(5), || !e.host.is_running("t.cli")),
        "a process that no longer passes the gate must be stopped"
    );
}

#[test]
fn a_daemon_that_left_the_group_and_holds_the_pipe_cannot_hang_exec() {
    // r11-EB-8: `setsid` puts the daemon outside the group the host kills, so only a deadline
    // on the reader threads can end the call.
    let e = env();
    fake("t.daemon")
        .tail("[permissions]\nspawn = [\"sh\"]")
        .activate(&e);
    let t = Instant::now();
    let r = exec_json(
        &e,
        "t.daemon",
        json!(["sh", "-c", "echo before; setsid sleep 30 & echo $!"]),
    );
    let el = t.elapsed();
    let out = r["result"]["stdout"].as_str().unwrap_or("").to_string();
    if let Some(pid) = out
        .lines()
        .last()
        .and_then(|l| l.trim().parse::<i32>().ok())
    {
        unsafe { libc::kill(pid, libc::SIGKILL) };
    }
    assert!(r["result"]["code"] == 0, "{r}");
    assert!(
        out.starts_with("before\n"),
        "output so far is kept: {out:?}"
    );
    assert!(
        el < Duration::from_secs(5),
        "returned in {el:?}, not after 30 s"
    );
}

#[test]
fn a_running_exec_child_has_a_pid_file_for_the_startup_sweep() {
    // r11-EP-5: a host killed with SIGKILL leaves grandchildren; the sweep needs their group.
    let e = env();
    fake("t.pidf")
        .tail("[permissions]\nspawn = [\"sh\"]")
        .activate(&e);
    let host = e.host.clone();
    let h = std::thread::spawn(move || {
        host.call(
            "t.pidf",
            "metadata.get",
            json!({"game": {"key": "g1-0000000000000001", "name": "__call__"}, "cmd": {"method": "host.exec", "params": {"argv": ["sh", "-c", "sleep 30; true"], "timeout_s": 60}}}),
            Some(Duration::from_secs(60)),
            None,
        )
    });
    let find = || {
        std::fs::read_dir(e.paths.pid_dir())
            .into_iter()
            .flatten()
            .flatten()
            .map(|d| d.path())
            .find(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with("t.pidf.exec."))
            })
    };
    assert!(wait_until(Duration::from_secs(5), || find().is_some()));
    let f = find().unwrap();
    let text = std::fs::read_to_string(&f).unwrap();
    let pgid: i32 = text.split_whitespace().next().unwrap().parse().unwrap();
    assert!(pid_alive(pgid));
    e.host.disable("t.pidf").unwrap();
    assert!(wait_until(Duration::from_secs(5), || !pid_alive(pgid) && !f.exists()));
    let _ = h.join();
}

#[test]
fn stuck_actions_lists_do_not_take_the_slots_of_events() {
    // r24-HL-2: actions.* had the same two slots as event.*; two stuck lists made game.stopped
    // wait for a slot. They have their own slots now, and a slot wait that runs out is `Busy`,
    // not a timeout of the extension.
    let e = env();
    fake("t.slotui")
        .kinds(&["actions", "events"])
        .tail("[permissions]\nevents = [\"game.stopped\"]")
        .flags("threaded")
        .activate(&e);
    write_data(&e, "t.slotui", "list_mode", "hang");
    let list = |timeout_ms: u64| {
        e.host.call(
            "t.slotui",
            "actions.list",
            json!({"scope": "game", "game": game("A").wire(false)}),
            Some(Duration::from_millis(timeout_ms)),
            None,
        )
    };
    std::thread::scope(|s| {
        let a = s.spawn(|| list(2500));
        let b = s.spawn(|| list(2500));
        assert!(wait_until(Duration::from_secs(3), || {
            read_data(&e, "t.slotui", "methods.log")
                .matches("actions.list")
                .count()
                == 2
        }));
        // both ui slots are taken: a third list gets `Busy`
        assert!(matches!(list(300), Err(CallError::Busy)), "third list");
        // and the event still gets its slot and arrives
        let g = game_key("Tetris", "g1-0000000000000b11");
        e.host.emit_game_stopped(
            &g,
            json!({"started_at": 1, "ended_at": 2, "active_s": 1, "paused_s": 0, "exit": "closed"}),
        );
        assert!(
            wait_until(Duration::from_secs(2), || read_data(
                &e,
                "t.slotui",
                "events.log"
            )
            .contains("g1-0000000000000b11")),
            "the event waited behind the stuck lists"
        );
        let _ = (a.join(), b.join());
    });
}

#[test]
fn a_failed_extension_that_ignores_sigterm_is_dead_before_its_replacement_starts() {
    // r25-EK-1: the failure path (a protocol error on the reader thread) kills the group with SIGTERM, then
    // SIGKILL after the grace. The restart backoff (30 ms here) is shorter than that (800 ms
    // grace), so without the stop hold a second copy would start meanwhile.
    let e = env_with(|c| {
        c.sandbox = false; // real pids
        c.policy.backoff = [Duration::from_millis(30); 4];
        c.policy.kill_grace = Duration::from_millis(800);
    });
    let pidfile = e.tmp.path().join("pid");
    fake("t.failkill")
        .flags("ignore_term")
        .env("FAKE_PIDFILE", pidfile.to_str().unwrap())
        .activate(&e);
    call_meta(&e, "t.failkill", "warm").unwrap();
    // a protocol error ends it on the reader thread; the process itself keeps running
    let _ = e.host.call(
        "t.failkill",
        "metadata.get",
        json!({"game": game("__garbage__").wire(false)}),
        Some(Duration::from_secs(3)),
        None,
    );
    assert!(
        wait_until(Duration::from_secs(5), || !e.host.is_running("t.failkill")),
        "the failed extension was not stopped"
    );
    // wait out the backoff and start again
    let mut ok = false;
    for _ in 0..40 {
        if call_meta(&e, "t.failkill", "again").is_ok() {
            ok = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(ok, "never restarted");
    let seen = read_data(&e, "t.failkill", "old_alive.log");
    assert_eq!(
        seen.trim().lines().last(),
        Some("dead"),
        "a second copy started while the old one was still alive: {seen:?}"
    );
}

#[test]
fn the_log_folder_and_files_are_private() {
    // r5-ES-11: what an extension prints may hold things the user did not mean to share
    use std::os::unix::fs::PermissionsExt;
    let e = env();
    fake("t.logmode").flags("spam_stderr").activate(&e);
    call_meta(&e, "t.logmode", "warm").unwrap();
    let log = e.paths.log_file("t.logmode");
    assert!(wait_until(Duration::from_secs(5), || log.exists()));
    let mode = |p: &std::path::Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(log.parent().unwrap()), 0o700, "log folder");
    assert_eq!(mode(&log), 0o600, "log file");
    assert_eq!(mode(&e.paths.pid_dir()), 0o700, "pid folder");
}

#[test]
fn an_extension_that_is_busy_for_ever_is_not_excused_for_ever() {
    // r24-HL-5: a timeout while the extension is inside a host call is the host's time, but only
    // for a few requests in a row
    let e = env();
    fake("t.busy4ever")
        .tail("[permissions]\nspawn = [\"sleep\"]")
        .activate(&e);
    call_meta(&e, "t.busy4ever", "warm").unwrap();
    let _ = crashed(&e);
    let slow = |ms: u64| {
        e.host.call(
            "t.busy4ever",
            "metadata.get",
            json!({"game": {"key": "g1-0000000000000001", "name": "__call__"}, "cmd": {"method": "host.exec", "params": {"argv": ["sleep", "20"], "timeout_s": 25}}}),
            Some(Duration::from_millis(ms)),
            None,
        )
    };
    // the first request is inside host.exec for 20 s: it and the next one only time out
    assert!(matches!(slow(300), Err(CallError::Timeout)));
    assert!(matches!(slow(300), Err(CallError::Timeout)));
    assert_eq!(crashed(&e), 0, "two busy timeouts are excused");
    let r = slow(300);
    assert!(
        matches!(r, Err(CallError::Timeout) | Err(CallError::Crashed(_))),
        "{r:?}"
    );
    // the third counts as a failure (a stall is one failure; the process may be killed after)
    assert!(
        wait_until(Duration::from_secs(3), || {
            let n = crashed(&e);
            n >= 1
        }),
        "a busy extension was excused for ever"
    );
}

#[test]
fn a_link_with_a_backslash_or_userinfo_is_not_passed_on() {
    // r24-BC-1: `https://evil.net\@api.example.com/` is evil.net to the url crate and to a
    // browser, but a text split on `@` read api.example.com
    use lco_ext::host::sanitize_action_result as clean;
    for bad in [
        "https://evil.net\\@api.example.com/x",
        "https://evil.net\\api.example.com/x",
        "https://api.example.com@evil.net/x",
        "http://example.com/",
        "https://",
    ] {
        let out = clean(json!({ "open_url": bad }));
        assert!(out.get("open_url").is_none(), "{bad} was kept: {out}");
    }
    let ok = clean(json!({ "open_url": "https://www.example.com/a?b=c#d" }));
    assert_eq!(ok["open_url"], "https://www.example.com/a?b=c#d");
    // the host the checks compare is the one a browser goes to
    assert_eq!(
        lco_ext::consent::url_host("https://API.Example.COM./x").as_deref(),
        Some("api.example.com")
    );
    assert_eq!(
        lco_ext::consent::url_host("https://evil.net\\@api.example.com/x"),
        None
    );
    for local in [
        "https://127.1/",
        "https://0x7f.1/",
        "https://localhost./",
        "https://127.0.0.1./",
        "https://[::1]/",
        "https://2130706433/",
    ] {
        assert!(
            lco_ext::broker::url_is_local(local),
            "{local} is this computer"
        );
    }
    assert!(!lco_ext::broker::url_is_local("https://www.example.com/"));
}
