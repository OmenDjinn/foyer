//! Touches the real SDL library (enumeration only, no pad is opened or read).
//! Run with `cargo test -p lco-input -- --ignored` (or `make input-idle`).
//!
//! What these tests measure, exactly (r21-CI-5, r8-TF-4):
//! * They look at the READER THREAD only (`enumerate_only`, no pad attached or open): the
//!   timeouts of its stop-flag wait, and the voluntary context switches and CPU ticks of the
//!   thread named `lco-input` over an idle window.
//! * With no pad the loop idles at `POLL_IDLE`, about 20 OS wake-ups a second. While a pad
//!   sends events, or holds a button or a stick, it polls at `POLL_ACTIVE`: about 250 wake-ups
//!   a second (not measured here; no pad is attached in the hidden gate).
//! * The process-level figure ("below 0.2 % CPU idle", SP-07) is NOT measured here. It comes
//!   from `tests/perf/measure.sh real`, a manual run that is not part of `make check-all`
//!   (CPU timing depends too much on the load of the machine for the gate).
use lco_input::reader::{ReaderConfig, spawn_with};
use std::sync::mpsc;
use std::time::{Duration, Instant};

#[test]
#[ignore = "initialises SDL and enumerates real devices"]
fn sdl_reader_starts_and_stops_promptly() {
    let (tx, rx) = mpsc::channel();
    let cfg = ReaderConfig {
        enumerate_only: true,
        ..ReaderConfig::default()
    };
    let h = spawn_with(cfg, tx).expect("SDL init");
    std::thread::sleep(Duration::from_millis(300));
    let t = Instant::now();
    h.stop();
    assert!(
        t.elapsed() < Duration::from_secs(2),
        "stop took {:?}",
        t.elapsed()
    );
    for ev in rx.try_iter() {
        // enumeration only: nothing but hotplug events may ever appear
        assert!(matches!(
            ev,
            lco_input::PadEvent::PadAdded { .. } | lco_input::PadEvent::PadRemoved
        ));
    }
}

#[test]
#[ignore = "initialises SDL and enumerates real devices"]
fn the_stop_flag_wait_times_out_rarely_and_stop_returns_promptly() {
    let (tx, _rx) = mpsc::channel();
    let cfg = ReaderConfig {
        enumerate_only: true,
        ..ReaderConfig::default()
    };
    let h = spawn_with(cfg, tx).expect("SDL init");
    std::thread::sleep(Duration::from_millis(2500));
    // counts the timeouts of the stop-flag wait only (one per IDLE_WAIT); it says nothing about
    // how often the thread sleeps and wakes inside that wait: the next test measures that
    assert!(h.idle_wakeups() <= 1, "{} idle wake-ups", h.idle_wakeups());
    let t = Instant::now();
    h.stop();
    assert!(
        t.elapsed() < Duration::from_millis(500),
        "stop took {:?} (the wake-up event did not arrive)",
        t.elapsed()
    );
}

/// Voluntary context switches and CPU ticks (utime+stime) of the thread named `name`.
fn thread_usage(name: &str) -> (u64, u64) {
    for e in std::fs::read_dir("/proc/self/task").unwrap().flatten() {
        let p = e.path();
        if !std::fs::read_to_string(p.join("comm")).is_ok_and(|c| c.trim() == name) {
            continue;
        }
        let status = std::fs::read_to_string(p.join("status")).unwrap();
        let ctx = status
            .lines()
            .find_map(|l| l.strip_prefix("voluntary_ctxt_switches:"))
            .and_then(|v| v.trim().parse().ok())
            .unwrap();
        let stat = std::fs::read_to_string(p.join("stat")).unwrap();
        // fields after the ")" of comm: state is field 3, utime and stime are 14 and 15
        let rest: Vec<&str> = stat[stat.rfind(')').unwrap() + 2..].split(' ').collect();
        let ticks = rest[11].parse::<u64>().unwrap() + rest[12].parse::<u64>().unwrap();
        return (ctx, ticks);
    }
    panic!("no thread named {name}");
}

#[test]
#[ignore = "initialises SDL and enumerates real devices"]
fn the_reader_thread_makes_few_os_wakeups_and_uses_no_cpu_when_idle() {
    // r8-DU-1, r8-TF-4: SDL's timed wait polls every millisecond (~950 wake-ups a second), so
    // counting its timeouts proved nothing. Measure what the OS sees: context switches and CPU
    // ticks of the "lco-input" thread over an idle window.
    let (tx, _rx) = mpsc::channel();
    let cfg = ReaderConfig {
        enumerate_only: true,
        ..ReaderConfig::default()
    };
    let h = spawn_with(cfg, tx).expect("SDL init");
    // the fast poll step lasts ACTIVE_WINDOW after start; wait it out, then measure 4 s
    std::thread::sleep(lco_input::reader::ACTIVE_WINDOW + Duration::from_secs(1));
    let (c0, t0) = thread_usage("lco-input");
    std::thread::sleep(Duration::from_secs(4));
    let (c1, t1) = thread_usage("lco-input");
    let per_s = (c1 - c0) as f64 / 4.0;
    println!(
        "idle reader thread: {per_s:.1} wake-ups/s, {} cpu ticks in 4 s",
        t1 - t0
    );
    assert!(per_s <= 40.0, "{per_s} wake-ups a second");
    assert!(t1 - t0 <= 2, "{} cpu ticks (1/100 s) in 4 s", t1 - t0);
    h.stop();
}
