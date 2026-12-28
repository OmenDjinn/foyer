//! Lays the curtain over a screen, holds it and lifts it, with the times:
//! `cargo run -p lco-desktop --example curtain -- OUTPUT DOWN_MS HOLD_MS LIFT_MS` (OUTPUT "" = the compositor chooses).
//! It hides that screen for as long: use it on a hidden one.
use lco_desktop::curtain::{Curtain, Told};
use std::time::{Duration, Instant};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let ms = |i: usize, d: u64| {
        let n = a.get(i).and_then(|v| v.parse().ok()).unwrap_or(d);
        Duration::from_millis(n)
    };
    let (tx, rx) = std::sync::mpsc::channel();
    let t = Instant::now();
    let out = a.first().map(String::as_str).unwrap_or("");
    let Some(c) = Curtain::lower(out, ms(1, 150), move |w| {
        let _ = tx.send(w);
    }) else {
        return eprintln!("no thread");
    };
    let mut c = Some(c);
    while let Ok(w) = rx.recv() {
        println!("{:4} ms {w:?}", t.elapsed().as_millis());
        if w == Told::Black {
            std::thread::sleep(ms(2, 300));
            if let Some(c) = c.take() {
                c.lift(ms(3, 220));
            }
        }
    }
}
