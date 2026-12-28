//! Idle CPU of the tracker thread on the real /proc (read-only): runs a Tracker with the default
//! intervals for N seconds and prints the CPU time its thread used.
//! `cargo run --release -p lco-core --example idle_cost [seconds]`
use lco_core::tracker::{Tracker, TrackerConfig};

fn thread_cpu_ms(name: &str) -> Option<f64> {
    let tick = 1000.0 / 100.0; // CLK_TCK is 100 on Linux
    for e in std::fs::read_dir("/proc/self/task").ok()?.flatten() {
        let comm = std::fs::read_to_string(e.path().join("comm")).ok()?;
        if comm.trim() == name {
            let st = std::fs::read_to_string(e.path().join("stat")).ok()?;
            let rest = &st[st.rfind(')')? + 2..];
            let f: Vec<&str> = rest.split(' ').collect();
            let (u, s): (f64, f64) = (f[11].parse().ok()?, f[12].parse().ok()?);
            return Some((u + s) * tick);
        }
    }
    None
}

fn main() {
    let secs: u64 = std::env::args()
        .nth(1)
        .and_then(|a| a.parse().ok())
        .unwrap_or(30);
    let (tx, rx) = std::sync::mpsc::channel();
    let t = Tracker::spawn(TrackerConfig::default(), Vec::new(), tx);
    std::thread::sleep(std::time::Duration::from_secs(secs));
    let ms = thread_cpu_ms("lco-tracker").unwrap_or(f64::NAN);
    let events = rx.try_iter().count();
    println!(
        "tracker thread: {ms:.0} ms CPU in {secs} s = {:.3} % of one core ({events} events)",
        ms / (secs as f64 * 10.0)
    );
    t.stop();
}
