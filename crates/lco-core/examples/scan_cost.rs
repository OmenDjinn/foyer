//! Measures what one tracker scan costs on this machine (read-only, prints counts only).
//! `cargo run --release -p lco-core --example scan_cost [rounds]`
use std::time::Instant;

fn main() {
    let rounds: usize = std::env::args()
        .nth(1)
        .and_then(|a| a.parse().ok())
        .unwrap_or(200);
    let uid = nix::unistd::getuid().as_raw();
    let procs = std::fs::read_dir("/proc")
        .unwrap()
        .filter(|e| {
            e.as_ref().is_ok_and(|e| {
                e.file_name()
                    .to_string_lossy()
                    .chars()
                    .all(|c| c.is_ascii_digit())
            })
        })
        .count();
    let mut times = Vec::with_capacity(rounds);
    let mut groups = 0;
    for _ in 0..rounds {
        let t = Instant::now();
        groups = lco_core::tracker::scan(std::path::Path::new("/proc"), uid, &[]).len();
        times.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    times.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mean = times.iter().sum::<f64>() / times.len() as f64;
    println!(
        "processes {procs}, groups found {groups}, rounds {rounds}: mean {mean:.2} ms, median {:.2} ms, p95 {:.2} ms, max {:.2} ms",
        times[times.len() / 2],
        times[times.len() * 95 / 100],
        times[times.len() - 1]
    );
}
