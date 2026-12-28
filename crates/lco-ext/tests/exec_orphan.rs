//! A `host.exec` child must not outlive the host (r11-EP-5, r11-EH-16). The test starts a second
//! copy of this test binary as the host, lets it run a long `host.exec` child, kills the host
//! with SIGKILL (no cleanup code runs) and expects the child to be gone. Only the child's own
//! `PR_SET_PDEATHSIG` can do that.
//!
//! Not covered: a grandchild that the exec child started itself (it has its own group and no
//! death signal; the pid-dir sweep for it is a later item).

mod common;
use common::*;
use serde_json::json;
use std::process::Command;
use std::time::Duration;

/// Runs only inside the helper process (`--ignored`, with the env var set); on its own it
/// does nothing.
#[test]
#[ignore]
fn helper_host_that_runs_an_exec_child() {
    let Some(pidfile) = std::env::var_os("LCO_ORPHAN_PIDFILE") else {
        return;
    };
    let e = env();
    fake("t.orph")
        .tail("[permissions]\nspawn = [\"sh\"]")
        .activate(&e);
    let pf = std::path::PathBuf::from(pidfile);
    let _ = e.host.call(
        "t.orph",
        "metadata.get",
        json!({"game": {"key": "g1-0000000000000001", "name": "__call__"}, "cmd": {"method": "host.exec", "params": {"argv": ["sh", "-c", format!("echo $$ > {}; exec sleep 60", pf.display())], "timeout_s": 90}}}),
        Some(Duration::from_secs(90)),
        None,
    );
}

#[test]
fn an_exec_child_dies_with_a_host_that_is_killed() {
    let dir = tempfile::Builder::new()
        .prefix("lco-orphan-")
        .tempdir_in(scratch())
        .unwrap();
    let pidfile = dir.path().join("child.pid");
    let mut host = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "helper_host_that_runs_an_exec_child",
            "--ignored",
            "--nocapture",
        ])
        .env("LCO_ORPHAN_PIDFILE", &pidfile)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let read_pid = || {
        std::fs::read_to_string(&pidfile)
            .ok()
            .and_then(|s| s.trim().parse::<i32>().ok())
    };
    let ok = wait_until(Duration::from_secs(20), || read_pid().is_some());
    let pid = read_pid();
    if !ok {
        let _ = host.kill();
        let _ = host.wait();
        panic!("the helper host did not start its exec child");
    }
    let pid = pid.unwrap();
    assert!(pid_alive(pid));
    host.kill().unwrap(); // SIGKILL: nothing in the host gets to clean up
    let _ = host.wait();
    let gone = wait_until(Duration::from_secs(5), || !pid_alive(pid));
    if !gone {
        unsafe { libc::kill(pid, libc::SIGKILL) }; // do not leave it behind
    }
    assert!(gone, "the exec child {pid} outlived its killed host");
}
