//! Sandbox probe: with NO test-mode variables, `select_backend` tries the real backend. Inside
//! tests/bench/isolate.sh there is no system bus, so it must fall back to the unavailable stub and
//! every action must be greyed out. Refuses to run where the system bus socket exists.
//! Never calls `perform`.
use lco_desktop::power::{PowerAction, select_backend_with};

fn main() {
    for p in [
        "/run/dbus/system_bus_socket",
        "/var/run/dbus/system_bus_socket",
    ] {
        if std::path::Path::new(p).exists() {
            eprintln!("refusing: {p} exists (run this inside tests/bench/isolate.sh)");
            std::process::exit(3);
        }
    }
    let b = select_backend_with(&|_| None);
    println!("is_fake={}", b.is_fake());
    for a in PowerAction::ALL {
        println!("{a:?}: {:?}", b.available(a));
    }
    println!(
        "connect_attempts={}",
        lco_desktop::power::connect_attempts()
    );
}
