//! Manual / nested-session tool: `activate kwin|idle|runner|chain PID [ENDED_PID...]`.
//! `idle` is the game-ended mode: activate only if nothing else has the focus (or the active
//! window belongs to one of the ENDED pids).
//! `look PID...` only says whether one of the processes has a window, `shows PID...` how much of the screen they have;
//! both change nothing.
//! Asks the compositor of the CURRENT session to focus the window of process PID (or the window
//! titled "Foyer" for `runner`). Only run it inside a nested KWin
//! (see crates/lco-desktop/tests/nested_activate.sh), never on the real desktop.
use lco_desktop::activate::{
    ActivationStrategy, Activator, Chain, KwinScript, Mode, WINDOW_TITLE, WindowsRunner,
};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let pid: u32 = a.get(2).and_then(|p| p.parse().ok()).unwrap_or(0);
    match a.get(1).map(String::as_str) {
        Some("kwin") => println!("kwin: {:?}", KwinScript::new(pid).try_activate()),
        Some("idle") => {
            let ended: Vec<u32> = a.iter().skip(3).filter_map(|p| p.parse().ok()).collect();
            println!(
                "idle: {:?}",
                KwinScript::new(pid).activate(&Mode::IfIdle(ended))
            );
        }
        Some("runner") => println!(
            "runner: {:?}",
            WindowsRunner::new(WINDOW_TITLE).try_activate()
        ),
        Some("chain") => println!("chain: {:?}", Chain::standard(pid, None).bring_to_front()),
        Some("look") => {
            let pids: Vec<u32> = a.iter().skip(2).filter_map(|p| p.parse().ok()).collect();
            println!("look: {:?}", KwinScript::game_has_window(&pids, None));
        }
        Some("shows") => {
            let pids: Vec<u32> = a.iter().skip(2).filter_map(|p| p.parse().ok()).collect();
            println!("shows: {:?}", KwinScript::game_shows(&pids, None));
        }
        _ => {
            eprintln!("usage: activate kwin|idle|runner|chain|look|shows PID [ENDED_PID...]");
            std::process::exit(2);
        }
    }
}
