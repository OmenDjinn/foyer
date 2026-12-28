//! Developer tool: turn a Bluetooth controller off the way the guide does, and see what came of it.
//!
//! `cargo run -p lco-desktop --example pad_off` lists the pads InputPlumber reports (path, name, key,
//! wireless). With one argument (a part of the name or key, or the composite's path) it runs the real
//! `Plumber::power_off` on that pad and prints the outcome (`Command`, `LinkOnly`, `CommandFailed`) or the
//! error. Each attempt also leaves a line in `$XDG_STATE_HOME/lutris-console/pad-power.log`.
//! This really turns the pad off: do not point it at the controller you are holding.
//! SPDX-License-Identifier: GPL-3.0-only
use lco_desktop::inputplumber;
use lco_desktop::pad_actions::off_toast;

fn main() {
    let arg = std::env::args().nth(1);
    let p = inputplumber::select();
    let state = match p.state() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("InputPlumber did not answer: {e}");
            std::process::exit(1);
        }
    };
    let Some(arg) = arg else {
        for pad in &state.pads {
            println!(
                "{}\t{}\t{}\twireless={}",
                pad.path, pad.name, pad.key, pad.wireless
            );
        }
        return;
    };
    let want = arg.to_lowercase();
    let hits: Vec<_> = state
        .pads
        .iter()
        .filter(|pad| {
            pad.path == arg
                || pad.name.to_lowercase().contains(&want)
                || pad.key.to_lowercase().contains(&want)
        })
        .collect();
    let [pad] = hits.as_slice() else {
        eprintln!(
            "{} pads match {arg:?}; give one (run with no argument to list)",
            hits.len()
        );
        std::process::exit(2);
    };
    println!("turning off {} ({})", pad.name, pad.path);
    match p.power_off(&pad.path) {
        Ok(how) => println!("{how:?}: {}", off_toast(&pad.display_name(), how)),
        Err(e) => {
            println!("error: {e}");
            std::process::exit(3);
        }
    }
}
