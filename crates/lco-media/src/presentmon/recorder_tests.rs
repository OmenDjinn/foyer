use super::*;
use std::os::unix::fs::PermissionsExt;
use std::time::Instant;

fn tmp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("lco-pm-rec-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn script(dir: &Path, name: &str, body: &str) -> PathBuf {
    let p = dir.join(name);
    std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    p
}

/// A fake `presentmon`: remembers its arguments, writes the output file, and finishes it on SIGINT.
const GOOD: &str = r#"
out="$3"
for a in "$@"; do echo "$a" >> "$out.args"; done
trap 'echo "closed" >> "$out"; exit 0' INT
echo "header" > "$out"
while true; do sleep 0.05; done
"#;

fn wait_for(p: &Path) {
    let t0 = Instant::now();
    while !p.exists() && t0.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(p.exists(), "{} never appeared", p.display());
}

#[test]
fn stop_lets_the_recorder_close_its_file() {
    let d = tmp("good");
    let bin = script(&d, "presentmon", GOOD);
    let out = d.join("caps/out.csv");
    let mut r = Recorder::start(&bin, &out, Some("game.exe")).unwrap();
    assert_eq!(r.path(), out);
    assert!(r.pid() > 1);
    wait_for(&out);
    assert!(r.running());
    let t0 = Instant::now();
    r.stop();
    assert!(t0.elapsed() < Duration::from_secs(5), "{:?}", t0.elapsed());
    let text = std::fs::read_to_string(&out).unwrap();
    assert!(
        text.contains("closed"),
        "SIGINT handler did not run: {text:?}"
    );
    let args = std::fs::read_to_string(d.join("caps/out.csv.args")).unwrap();
    let got: Vec<&str> = args.lines().collect();
    assert_eq!(&got[..2], ["capture", "--output_file"], "{got:?}");
    assert_eq!(got[2], out.to_str().unwrap());
    assert!(
        got.contains(&"--no_console_stats")
            && got.contains(&"--process_name")
            && got.contains(&"game.exe"),
        "{got:?}"
    );
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn stop_kills_a_recorder_that_ignores_sigint() {
    let d = tmp("stubborn");
    let bin = script(
        &d,
        "presentmon",
        "out=\"$3\"\ntrap '' INT\necho x > \"$out\"\nwhile true; do sleep 0.05; done",
    );
    let out = d.join("out.csv");
    let r = Recorder::start(&bin, &out, None).unwrap();
    let pid = r.pid() as i32;
    wait_for(&out);
    let t0 = Instant::now();
    r.stop();
    let took = t0.elapsed();
    assert!(
        took >= Duration::from_secs(3) && took < Duration::from_millis(5500),
        "{took:?}"
    );
    // the process is gone (reaped, not a zombie we still hold)
    assert!(unsafe { libc::kill(pid, 0) } != 0, "recorder still alive");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_recorder_that_ends_by_itself_is_noticed() {
    let d = tmp("short");
    let bin = script(&d, "presentmon", "echo done > \"$3\"");
    let out = d.join("out.csv");
    let mut r = Recorder::start(&bin, &out, None).unwrap();
    let t0 = Instant::now();
    while r.running() && t0.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(!r.running());
    let t1 = Instant::now();
    r.stop();
    assert!(t1.elapsed() < Duration::from_secs(1));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_missing_binary_is_an_error() {
    let d = tmp("missing");
    assert!(Recorder::start(&d.join("nope"), &d.join("o.csv"), None).is_err());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_child_does_not_share_our_process_group() {
    let d = tmp("group");
    let bin = script(&d, "presentmon", GOOD);
    let out = d.join("out.csv");
    let r = Recorder::start(&bin, &out, None).unwrap();
    wait_for(&out);
    let pgid = unsafe { libc::getpgid(r.pid() as i32) };
    assert_eq!(pgid, r.pid() as i32);
    assert_ne!(pgid, unsafe { libc::getpgid(0) });
    r.stop();
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn stale_recorders_are_asked_to_stop() {
    let d = tmp("stale");
    // a process called "presentmon" running "capture": a copy of sleep under that name
    let bin = d.join("presentmon");
    // `cat capture` blocks opening a fifo that nobody writes to
    std::fs::copy("/bin/cat", &bin).unwrap();
    assert!(
        Command::new("mkfifo")
            .arg(d.join("capture"))
            .status()
            .unwrap()
            .success()
    );
    let mut child = Command::new(&bin)
        .current_dir(&d)
        .arg("capture")
        .spawn()
        .unwrap();
    // wait until exec shows the new command line
    let t0 = Instant::now();
    while t0.elapsed() < Duration::from_secs(3) {
        let c = std::fs::read(format!("/proc/{}/cmdline", child.id())).unwrap_or_default();
        if c.windows(7).any(|w| w == b"capture") {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let file = d.join("recorders.json");
    // an unrelated live process (this test binary) must not be touched, nor a pid with a wrong start time
    let me = std::process::id();
    let json = serde_json::json!({
        child.id().to_string(): start_time(child.id()).unwrap(),
        me.to_string(): start_time(me).unwrap(),
        "999999999": 1,
    });
    std::fs::write(&file, json.to_string()).unwrap();
    assert_eq!(reap_in(&file), 1);
    let t1 = Instant::now();
    let status = loop {
        if let Some(s) = child.try_wait().unwrap() {
            break s;
        }
        assert!(
            t1.elapsed() < Duration::from_secs(3),
            "stale recorder was not signalled"
        );
        std::thread::sleep(Duration::from_millis(10));
    };
    use std::os::unix::process::ExitStatusExt;
    assert_eq!(status.signal(), Some(libc::SIGINT));
    assert!(!file.exists(), "the list is cleared");
    let _ = std::fs::remove_dir_all(&d);
}

/// A running `presentmon capture` look-alike (cat on a fifo) for the owner tests.
fn fake_capture(d: &Path) -> Child {
    let bin = d.join("presentmon");
    std::fs::copy("/bin/cat", &bin).unwrap();
    assert!(
        Command::new("mkfifo")
            .arg(d.join("capture"))
            .status()
            .unwrap()
            .success()
    );
    let child = Command::new(&bin)
        .current_dir(d)
        .arg("capture")
        .spawn()
        .unwrap();
    let t0 = Instant::now();
    while t0.elapsed() < Duration::from_secs(3) {
        let c = std::fs::read(format!("/proc/{}/cmdline", child.id())).unwrap_or_default();
        if c.windows(7).any(|w| w == b"capture") {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    child
}

#[test]
fn a_recorder_of_a_live_console_is_kept() {
    let d = tmp("liveowner");
    let mut child = fake_capture(&d);
    let file = d.join("recorders.json");
    let me = std::process::id();
    let json = serde_json::json!({
        child.id().to_string(): {
            "start": start_time(child.id()).unwrap(),
            "owner": me,
            "owner_start": start_time(me).unwrap(),
        },
    });
    std::fs::write(&file, json.to_string()).unwrap();
    assert_eq!(reap_in(&file), 0);
    std::thread::sleep(Duration::from_millis(150));
    assert!(child.try_wait().unwrap().is_none(), "still running");
    let left = read_pids(&file);
    assert!(left.contains_key(&child.id().to_string()), "entry stays");
    let _ = child.kill();
    let _ = child.wait();
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_recorder_of_a_dead_console_is_reaped_and_a_live_one_stays() {
    let d = tmp("deadowner");
    let mut dead = fake_capture(&d);
    let d2 = tmp("deadowner2");
    let mut live = fake_capture(&d2);
    let file = d.join("recorders.json");
    let me = std::process::id();
    let json = serde_json::json!({
        dead.id().to_string(): {
            "start": start_time(dead.id()).unwrap(),
            "owner": 999999999u32,
            "owner_start": 5,
        },
        live.id().to_string(): {
            "start": start_time(live.id()).unwrap(),
            "owner": me,
            "owner_start": start_time(me).unwrap(),
        },
    });
    std::fs::write(&file, json.to_string()).unwrap();
    assert_eq!(reap_in(&file), 1);
    let t1 = Instant::now();
    let status = loop {
        if let Some(s) = dead.try_wait().unwrap() {
            break s;
        }
        assert!(t1.elapsed() < Duration::from_secs(3), "not signalled");
        std::thread::sleep(Duration::from_millis(10));
    };
    use std::os::unix::process::ExitStatusExt;
    assert_eq!(status.signal(), Some(libc::SIGINT));
    assert!(live.try_wait().unwrap().is_none());
    let left = read_pids(&file);
    assert_eq!(left.len(), 1);
    assert!(left.contains_key(&live.id().to_string()));
    // an owner pid that was reused by another process (start time differs) is dead too
    let json = serde_json::json!({
        live.id().to_string(): {
            "start": start_time(live.id()).unwrap(),
            "owner": me,
            "owner_start": start_time(me).unwrap() + 1,
        },
    });
    std::fs::write(&file, json.to_string()).unwrap();
    assert_eq!(reap_in(&file), 1);
    assert!(!file.exists());
    let _ = live.wait();
    let _ = std::fs::remove_dir_all(&d);
    let _ = std::fs::remove_dir_all(&d2);
}

#[test]
fn remember_writes_the_owner() {
    let d = tmp("remember");
    let me = std::process::id();
    let (_, owner) = entry_parts(&serde_json::json!({"start": 3, "owner": me, "owner_start": 7}));
    assert_eq!(owner, Some((me, 7)));
    let (s, owner) = entry_parts(&serde_json::json!(42));
    assert_eq!((s, owner), (Some(42), None));
    assert!(!owner_alive(None));
    assert!(owner_alive(Some((me, start_time(me).unwrap()))));
    let _ = std::fs::remove_dir_all(&d);
}
