//! Probe of the hot settings of the guide (`lco_desktop::hot`, Theme API 1.35) on the real desktop: prints what
//! the backend reads, and sets one value when asked. Run by hand only: with a value it changes the real volume,
//! the real brightness or the volume of a real program's streams.
//!
//!   cargo run -p lco-desktop --example hot_probe                      read everything
//!   cargo run -p lco-desktop --example hot_probe -- volume 60         the PC's volume (a muted one stays muted)
//!   cargo run -p lco-desktop --example hot_probe -- mute on           or `off`
//!   cargo run -p lco-desktop --example hot_probe -- brightness 80     every screen Plasma can set
//!   cargo run -p lco-desktop --example hot_probe -- game 1234         read the streams of that process and its children
//!   cargo run -p lco-desktop --example hot_probe -- game 1234 60      and set them
//!   cargo run -p lco-desktop --example hot_probe -- mangohud 1234 show     or `hide`: in that process (writes one line into
//!                                                                         the settings file it uses; `presentmon` likewise)
//!   cargo run -p lco-desktop --example hot_probe -- tidy              take that line out once the process has ended
use lco_core::hot::{Change, Overlay};
use lco_desktop::hot;

fn main() {
    let b = hot::select_backend();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let num = |i: usize| args.get(i).and_then(|s| s.parse::<u32>().ok());
    if args.first().is_some_and(|a| a == "tidy") {
        let state = lco_desktop::pad_power::state_dir().expect("a state folder");
        let left = lco_core::mangohud::tidy(std::path::Path::new("/proc"), &state);
        println!("files that keep their line: {left}");
        return;
    }
    let shown = args.get(2).and_then(|a| match a.as_str() {
        "show" => Some(true),
        "hide" => Some(false),
        _ => None,
    });
    let roots: Option<Vec<i32>> = match args.first().map(String::as_str) {
        Some("game" | "mangohud" | "presentmon") => num(1).map(|p| vec![p as i32]),
        _ => None,
    };
    let change = match (args.first().map(String::as_str), num(1), num(2)) {
        (None | Some("read"), _, _) | (Some("game"), Some(_), None) => None,
        (Some("volume"), Some(pct), _) => Some(Change::Volume { pct, wake: false }),
        (Some("mute"), _, _) if args.get(1).is_some_and(|a| a == "on" || a == "off") => {
            Some(Change::Mute(args[1] == "on"))
        }
        (Some("brightness"), Some(pct), _) => Some(Change::Brightness(pct)),
        (Some("game"), Some(_), Some(pct)) => Some(Change::Game(pct)),
        (Some("mangohud"), Some(_), _) => shown.map(|on| Change::Overlay(Overlay::MangoHud, on)),
        (Some("presentmon"), Some(_), _) => {
            shown.map(|on| Change::Overlay(Overlay::PresentMon, on))
        }
        _ => {
            eprintln!(
                "usage: hot_probe [read | volume N | mute on|off | brightness N | game PID [N] | mangohud|presentmon PID [show|hide] | tidy]"
            );
            std::process::exit(2);
        }
    };
    println!("instant (the fake)={}", b.instant());
    println!("before: {:?}", hot::read_roots(&*b, roots.as_deref()));
    if let Some(c) = change {
        let done = hot::apply_roots(&*b, c, roots.as_deref().unwrap_or(&[]));
        println!("{c:?}: {done:?}");
        println!("after:  {:?}", hot::read_roots(&*b, roots.as_deref()));
    }
}
