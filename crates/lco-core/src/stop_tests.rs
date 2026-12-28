use super::*;
use std::collections::BTreeMap;
use std::process::{Child, Command, Stdio};

/// Spawn a real child. `ignore_term` starts it with SIGTERM ignored (the disposition
/// survives the exec).
fn spawn(ignore_term: bool) -> Child {
    let script = if ignore_term {
        "trap '' TERM; exec sleep 60"
    } else {
        "exec sleep 60"
    };
    let c = Command::new("sh")
        .args(["-c", script])
        .stdin(Stdio::null())
        .spawn()
        .unwrap();
    // the trap comes before the exec
    let comm = format!("/proc/{}/comm", c.id());
    until(|| std::fs::read_to_string(&comm).is_ok_and(|c| c == "sleep\n"));
    c
}

fn until(mut is: impl FnMut() -> bool) {
    let end = std::time::Instant::now() + Duration::from_secs(20);
    while !is() {
        assert!(std::time::Instant::now() < end, "waited too long");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn start_of(pid: u32) -> u64 {
    procinfo::read_stat(Path::new("/proc"), pid).unwrap().start
}

fn group(wrapper: &Child, others: &[&Child]) -> RunningGame {
    let mut starts = BTreeMap::new();
    starts.insert(wrapper.id(), start_of(wrapper.id()));
    for c in others {
        starts.insert(c.id(), start_of(c.id()));
    }
    // unique per group: stops of one uuid exclude each other and the tests run in parallel
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    RunningGame {
        uuid: format!("t{}", N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)),
        game_id: None,
        name: "t".into(),
        wrapper_pid: wrapper.id(),
        pids: starts.keys().copied().collect(),
        starts,
        can_stop: true,
        ..Default::default()
    }
}

fn opts(ms: u64) -> StopOptions {
    StopOptions {
        term_timeout: Duration::from_millis(ms),
        ..StopOptions::default()
    }
}

fn reap(c: &mut Child) {
    let _ = c.kill();
    let _ = c.wait();
}

/// A fake proc entry: `stat` with the given comm and parent, start time 100.
fn fake_proc(root: &Path, pid: u32, comm: &str, ppid: u32, cgroup: &str) {
    let d = root.join(pid.to_string());
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(
        d.join("stat"),
        format!("{pid} ({comm}) S {ppid} 1 1 0 -1 0 0 0 0 0 0 0 0 0 20 0 1 0 100 0 0"),
    )
    .unwrap();
    std::fs::write(d.join("cgroup"), format!("0::{cgroup}\n")).unwrap();
}

#[test]
fn a_scope_shared_with_another_games_wrapper_is_not_swept() {
    let tmp = tempfile::tempdir().unwrap();
    let (proc_root, cg) = (tmp.path().join("proc"), tmp.path().join("cg"));
    let unit = "/user.slice/app-lutrisconsole-a.scope";
    let dir = cg.join(unit.trim_start_matches('/'));
    std::fs::create_dir_all(&dir).unwrap();
    fake_proc(&proc_root, 500, "lutris-wrapper", 400, unit);
    fake_proc(&proc_root, 501, "game1.exe", 500, unit);
    let o = StopOptions {
        proc_root: proc_root.clone(),
        cgroup_root: cg,
        ..StopOptions::default()
    };
    let mut g = RunningGame {
        uuid: "scope-test".into(),
        wrapper_pid: 500,
        can_stop: true,
        ..Default::default()
    };
    g.starts.insert(500, 100);
    std::fs::write(dir.join("cgroup.procs"), "500\n501\n").unwrap();
    assert_eq!(scope_members(&g, &o), vec![500, 501], "one game: swept");
    // a second game's wrapper joined the scope: none of it is ours to sweep
    fake_proc(&proc_root, 600, "lutris-wrapper", 400, unit);
    fake_proc(&proc_root, 601, "game2.exe", 600, unit);
    std::fs::write(dir.join("cgroup.procs"), "500\n501\n600\n601\n").unwrap();
    assert!(scope_members(&g, &o).is_empty());
}

#[test]
fn every_member_is_killed_at_once_and_bystanders_are_spared() {
    // no SIGTERM, no grace: even a member that ignores SIGTERM dies by SIGKILL right away
    let mut w = spawn(false);
    let mut stubborn = spawn(true);
    let mut bystander = spawn(false);
    let g = group(&w, &[&stubborn]);
    let t0 = Instant::now();
    let res = std::thread::scope(|s| {
        let r = s.spawn(|| stop_group(&g, &opts(10_000)));
        // reap our own children so exited ones stop being zombies
        let a = s.spawn(|| w.wait());
        let b = s.spawn(|| stubborn.wait());
        let res = r.join().unwrap();
        let sa = a.join().unwrap().unwrap();
        let sb = b.join().unwrap().unwrap();
        use std::os::unix::process::ExitStatusExt;
        assert_eq!(sa.signal(), Some(9), "wrapper got SIGKILL");
        assert_eq!(sb.signal(), Some(9), "stubborn member got SIGKILL");
        res
    });
    assert!(t0.elapsed() < Duration::from_secs(3), "no grace period");
    assert!(res.terminated.is_empty());
    assert_eq!(res.killed.len(), 2);
    assert!(res.group_empty && res.refused.is_none());
    assert_eq!(res.outcome(), StopOutcome::Stopped);
    assert!(
        bystander.try_wait().unwrap().is_none(),
        "bystander untouched"
    );
    reap(&mut bystander);
}

#[test]
fn a_second_stop_while_one_runs_signals_nothing() {
    let mut c = spawn(false);
    let g = group(&c, &[]);
    let busy = InFlight::enter(&g.uuid).expect("free slot");
    let second = stop_group(&g, &opts(50));
    assert_eq!(second.refused.as_deref(), Some(ALREADY_STOPPING));
    assert!(second.terminated.is_empty() && second.killed.is_empty());
    assert!(c.try_wait().unwrap().is_none(), "nothing was signalled");
    drop(busy);
    let res = std::thread::scope(|s| {
        let w = s.spawn(|| c.wait());
        let r = stop_group(&g, &opts(500));
        let _ = w.join();
        r
    });
    assert!(
        res.refused.is_none() && res.group_empty,
        "the slot is free again"
    );
}

#[test]
fn toast_says_stopped_only_when_something_stopped() {
    assert_eq!(StopOutcome::Stopped.toast("Foo"), "Stopped Foo");
    assert_eq!(
        StopOutcome::AlreadyClosed.toast("Foo"),
        "Foo had already closed"
    );
    assert!(
        !StopOutcome::AlreadyClosed
            .toast("Foo")
            .starts_with("Stopped")
    );
    assert!(
        StopOutcome::StillRunning
            .toast("Foo")
            .contains("still running")
    );
    assert!(
        StopOutcome::Refused("steam".into())
            .toast("Foo")
            .ends_with(": steam")
    );
    // the mapping from a real result: nothing signalled and nothing alive = already closed
    let none = StopResult {
        group_empty: true,
        ..Default::default()
    };
    assert_eq!(none.outcome(), StopOutcome::AlreadyClosed);
    let skipped = StopResult {
        group_empty: true,
        skipped: vec![5],
        ..Default::default()
    };
    assert_eq!(skipped.outcome(), StopOutcome::AlreadyClosed);
}

#[test]
fn does_not_wait_when_everything_exits() {
    let mut w = spawn(false);
    let g = group(&w, &[]);
    let t0 = Instant::now();
    let res = std::thread::scope(|s| {
        let r = s.spawn(|| stop_group(&g, &opts(10_000)));
        let _ = s.spawn(|| w.wait());
        r.join().unwrap()
    });
    assert!(t0.elapsed() < Duration::from_secs(3));
    assert!(res.terminated.is_empty() && res.group_empty);
    assert_eq!(res.killed, [g.wrapper_pid]);
}

#[test]
fn reused_pid_is_never_signalled() {
    let mut innocent = spawn(false);
    let mut member = spawn(false);
    let mut g = group(&innocent, &[&member]);
    // pretend the recorded start time of `innocent` belongs to an older process
    *g.starts.get_mut(&innocent.id()).unwrap() += 12345;
    let res = std::thread::scope(|s| {
        let r = s.spawn(|| stop_group(&g, &opts(100)));
        let _ = s.spawn(|| member.wait());
        r.join().unwrap()
    });
    assert!(
        innocent.try_wait().unwrap().is_none(),
        "reused pid survived"
    );
    assert_eq!(res.skipped, [innocent.id()]);
    assert!(!res.terminated.contains(&innocent.id()) && !res.killed.contains(&innocent.id()));
    // the wrapper slot was a reused pid, so only the real member was signalled
    assert_eq!(res.killed, [member.id()]);
    assert!(res.group_empty, "a reused pid is not a member any more");
    reap(&mut innocent);
}

#[test]
fn late_forked_member_is_found_and_killed() {
    // wrapper (comm lutris-wrapper, env UUID) ignores TERM and forks a helper AFTER the
    // snapshot was taken; the rescan must find the helper and the result must not say
    // "group empty" while it lives
    let d = tempfile::tempdir().unwrap();
    let w_exe = d.path().join("lutris-wrapper");
    std::os::unix::fs::symlink("/bin/sh", &w_exe).unwrap();
    let mut w = Command::new(&w_exe)
        .args(["-c", "trap '' TERM; sleep 61 & wait"])
        .env("LUTRIS_GAME_UUID", "late-fork-test-uuid")
        .stdin(Stdio::null())
        .spawn()
        .unwrap();
    let mut helper = 0;
    until(|| {
        let out = Command::new("pgrep")
            .args(["-P", &w.id().to_string()])
            .output()
            .unwrap();
        let first = String::from_utf8_lossy(&out.stdout);
        helper = first.trim().parse().unwrap_or(0);
        helper > 0
    });
    let mut g = group(&w, &[]);
    g.uuid = "late-fork-test-uuid".into();
    assert!(
        !g.starts.contains_key(&helper),
        "helper is not in the snapshot"
    );
    let res = std::thread::scope(|s| {
        let r = s.spawn(|| stop_group(&g, &opts(300)));
        let _ = s.spawn(|| w.wait());
        r.join().unwrap()
    });
    assert!(res.killed.contains(&helper), "late helper killed: {res:?}");
    assert!(res.group_empty);
    std::thread::sleep(Duration::from_millis(100));
    assert!(
        !Path::new(&format!("/proc/{helper}")).exists()
            || procinfo::read_stat(Path::new("/proc"), helper).is_none_or(|s| s.is_dead())
    );
}

#[test]
fn steam_groups_are_refused_and_nothing_is_signalled() {
    let mut c = spawn(false);
    let mut g = group(&c, &[]);
    g.can_stop = false;
    let res = stop_group(&g, &opts(50));
    assert!(res.refused.is_some() && res.terminated.is_empty() && res.killed.is_empty());
    assert!(c.try_wait().unwrap().is_none());
    reap(&mut c);
}

#[test]
fn outcome_summaries() {
    let r = |f: &dyn Fn(&mut StopResult)| {
        let mut x = StopResult::default();
        f(&mut x);
        x.outcome()
    };
    assert_eq!(r(&|x| x.group_empty = true), StopOutcome::AlreadyClosed);
    assert_eq!(
        r(&|x| {
            x.group_empty = true;
            x.skipped = vec![5]
        }),
        StopOutcome::AlreadyClosed
    );
    assert_eq!(
        r(&|x| {
            x.group_empty = true;
            x.terminated = vec![5]
        }),
        StopOutcome::Stopped
    );
    assert_eq!(
        r(&|x| {
            x.terminated = vec![5];
            x.killed = vec![5]
        }),
        StopOutcome::StillRunning
    );
    let refused = r(&|x| x.refused = Some("steam".into()));
    assert_eq!(refused.message(), "Could not stop: steam");
    assert!(!refused.ok() && StopOutcome::Stopped.ok());
}

#[test]
fn spawn_stop_runs_off_thread_and_reports() {
    let mut c = spawn(false);
    let g = group(&c, &[]);
    let me = std::thread::current().id();
    let (tx, rx) = std::sync::mpsc::channel();
    let h = spawn_stop(g, opts(2000), move |o| {
        tx.send((o, std::thread::current().id())).unwrap();
    })
    .unwrap();
    let (o, tid) = rx.recv_timeout(Duration::from_secs(15)).unwrap();
    h.join().unwrap();
    assert_ne!(tid, me);
    assert_eq!(o, StopOutcome::Stopped);
    let _ = c.wait();
    // a Steam group: refused text reaches the callback, nothing is signalled
    let mut c2 = spawn(false);
    let mut g2 = group(&c2, &[]);
    g2.can_stop = false;
    let (tx, rx) = std::sync::mpsc::channel();
    spawn_stop(g2, opts(50), move |o| tx.send(o).unwrap()).unwrap();
    assert!(matches!(
        rx.recv_timeout(Duration::from_secs(5)).unwrap(),
        StopOutcome::Refused(_)
    ));
    assert!(c2.try_wait().unwrap().is_none());
    reap(&mut c2);
}

#[test]
fn never_signals_itself_or_pid_1() {
    let mut starts = BTreeMap::new();
    starts.insert(std::process::id(), start_of(std::process::id()));
    starts.insert(1, 0);
    let g = RunningGame {
        uuid: "t".into(),
        game_id: None,
        name: "t".into(),
        wrapper_pid: std::process::id(),
        pids: starts.keys().copied().collect(),
        starts,
        can_stop: true,
        ..Default::default()
    };
    let res = stop_group(&g, &opts(10));
    assert!(res.terminated.is_empty() && res.killed.is_empty());
    assert!(res.refused.is_some());
}

#[test]
fn already_gone_group_is_empty() {
    let mut c = spawn(false);
    let g = group(&c, &[]);
    reap(&mut c);
    let res = stop_group(&g, &opts(50));
    assert!(res.group_empty && res.terminated.is_empty() && res.skipped.is_empty());
}

#[test]
fn same_process_checks_start_ticks() {
    let mut c = spawn(false);
    let s = start_of(c.id());
    assert!(same_process(Path::new("/proc"), c.id(), s));
    assert!(!same_process(Path::new("/proc"), c.id(), s + 1));
    reap(&mut c);
    assert!(!same_process(Path::new("/proc"), c.id(), s));
}

/// An app group (`app:<id>`) of real children: `main` first.
fn app_group(main: &Child, others: &[&Child]) -> RunningGame {
    let mut g = group(main, others);
    g.uuid = format!("app:test-{}", g.uuid);
    g
}

#[test]
fn an_app_is_asked_to_close_first() {
    let mut main = spawn(false);
    let g = app_group(&main, &[]);
    let t0 = Instant::now();
    let res = std::thread::scope(|s| {
        let r = s.spawn(|| stop_group(&g, &opts(10_000)));
        let a = s.spawn(|| main.wait());
        let res = r.join().unwrap();
        use std::os::unix::process::ExitStatusExt;
        assert_eq!(
            a.join().unwrap().unwrap().signal(),
            Some(15),
            "main got SIGTERM"
        );
        res
    });
    assert!(t0.elapsed() < APP_TERM_GRACE, "no wait once it closed");
    assert_eq!(res.terminated, [g.wrapper_pid]);
    assert!(res.killed.is_empty());
    assert!(res.group_empty);
    assert_eq!(res.outcome(), StopOutcome::Stopped);
}

#[test]
fn an_app_that_does_not_close_is_killed_after_the_grace() {
    let mut main = spawn(true);
    let mut helper = spawn(false);
    let mut bystander = spawn(false);
    let g = app_group(&main, &[&helper]);
    let t0 = Instant::now();
    let res = std::thread::scope(|s| {
        let r = s.spawn(|| stop_group(&g, &opts(10_000)));
        let a = s.spawn(|| main.wait());
        let b = s.spawn(|| helper.wait());
        let res = r.join().unwrap();
        use std::os::unix::process::ExitStatusExt;
        assert_eq!(
            a.join().unwrap().unwrap().signal(),
            Some(9),
            "main ignored TERM"
        );
        assert_eq!(
            b.join().unwrap().unwrap().signal(),
            Some(9),
            "helper killed"
        );
        res
    });
    assert!(t0.elapsed() >= APP_TERM_GRACE);
    assert_eq!(res.terminated, [g.wrapper_pid]);
    assert_eq!(res.killed.len(), 2);
    assert!(res.group_empty);
    assert!(
        bystander.try_wait().unwrap().is_none(),
        "bystander untouched"
    );
    reap(&mut bystander);
}

#[test]
fn an_app_scope_is_read_only_when_named_after_its_main() {
    let tmp = tempfile::tempdir().unwrap();
    let proc_root = tmp.path().join("proc");
    let o = StopOptions {
        proc_root: proc_root.clone(),
        cgroup_root: tmp.path().join("cg"),
        ..StopOptions::default()
    };
    let own = "/user.slice/user-1000.slice/user@1000.service/app.slice/app-org.chromium.Chromium-700.scope";
    fake_proc(&proc_root, 700, "brave", 1, own);
    assert_eq!(
        app_scope_procs(700, &o),
        Some(
            o.cgroup_root
                .join(own.trim_start_matches('/'))
                .join("cgroup.procs")
        )
    );
    // still in the console's unit: never swept
    fake_proc(
        &proc_root,
        701,
        "brave",
        1,
        "/user.slice/user-1000.slice/user@1000.service/app.slice/app-org.lutrisconsole.Console@x.service",
    );
    assert_eq!(app_scope_procs(701, &o), None);
    // another browser's scope
    fake_proc(&proc_root, 702, "brave", 1, own);
    assert_eq!(app_scope_procs(702, &o), None);
}
