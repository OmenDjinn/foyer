//! Shows the controllers that are really there, their batteries, and the notices the console would give.
//! Reads only. `cargo run -p lco-desktop --example pad_battery -- [seconds]` (default: one look).
//! SPDX-License-Identifier: GPL-3.0-only
use lco_desktop::inputplumber::Saved;
use lco_desktop::pad_battery::{Scanner, Tracker, say, use_given_names};
use std::time::{Duration, Instant};

fn main() {
    let secs: u64 = std::env::args()
        .nth(1)
        .and_then(|a| a.parse().ok())
        .unwrap_or(0);
    let start = Instant::now();
    let mut scanner = Scanner::default();
    let mut tracker = Tracker::default();
    let mut seen = Vec::new();
    loop {
        let now = start.elapsed();
        if let Some(mut l) = scanner.look(now) {
            use_given_names(&mut l, &Saved::load());
            if l != seen || now.as_secs() == 0 {
                println!(
                    "{:5.1} s, look took {:?}",
                    now.as_secs_f32(),
                    start.elapsed() - now
                );
                for p in &l {
                    let b = p.battery.map_or("not known".into(), |b| b.text());
                    println!("        {} [{}] {}: {b}", p.name, p.key, p.node);
                }
            }
            seen = l;
        }
        for s in say(&tracker.observe(&seen, now, &|_| false)) {
            println!(
                "{:5.1} s  NOTICE{} {}",
                now.as_secs_f32(),
                if s.warn { " (warning)" } else { "" },
                s.text
            );
        }
        if start.elapsed().as_secs() >= secs {
            return;
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}
