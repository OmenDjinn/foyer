//! Enumeration only: lists attached pads for a few seconds, never reads buttons or axes,
//! never opens a pad. Usage: `cargo run -p lco-input --example enumerate -- [seconds]`.
use lco_input::reader::{ReaderConfig, spawn_with};
use std::sync::mpsc;
use std::time::{Duration, Instant};

fn main() {
    let secs: u64 = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(5);
    let (tx, rx) = mpsc::channel();
    let cfg = ReaderConfig {
        enumerate_only: true,
        ..ReaderConfig::default()
    };
    let t0 = Instant::now();
    let handle = match spawn_with(cfg, tx) {
        Ok(h) => h,
        Err(e) => {
            eprintln!("reader failed: {e}");
            std::process::exit(1);
        }
    };
    println!("reader started in {} ms", t0.elapsed().as_millis());
    let end = t0 + Duration::from_secs(secs);
    let mut n = 0;
    while let Some(left) = end.checked_duration_since(Instant::now()) {
        if let Ok(ev) = rx.recv_timeout(left) {
            n += 1;
            println!("{:>5} ms  {ev:?}", t0.elapsed().as_millis());
        }
    }
    handle.stop();
    println!(
        "stopped cleanly after {} ms, {n} event(s)",
        t0.elapsed().as_millis()
    );
}
