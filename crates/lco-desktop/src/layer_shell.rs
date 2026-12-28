//! Can this desktop draw over games? The overlay needs `zwlr_layer_shell_v1` (KWin, wlroots and others
//! have it, GNOME does not). The registry is read once; nothing is bound and nothing is shown.

use std::time::Duration;
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_registry;
use wayland_client::{Connection, Dispatch, QueueHandle};

/// The protocol the overlay draws with.
const LAYER_SHELL: &str = "zwlr_layer_shell_v1";
/// How long the compositor may take to list what it has.
const WAIT: Duration = Duration::from_secs(5);

/// Why a desktop with no layer shell cannot show the overlay.
pub const NO_LAYER_SHELL: &str = "This desktop cannot draw over games (GNOME, for example)";
/// Why an X11 session cannot show it.
pub const NO_WAYLAND: &str = "The overlay needs Wayland, and this is not a Wayland session";

/// Whether the overlay can be shown here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shell {
    /// The desktop has the protocol.
    Yes,
    /// It cannot, with the reason in plain words.
    No(&'static str),
    /// Not known. Counts as able: the overlay is never switched off by mistake.
    Unknown,
}

/// What asking found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    /// There is no Wayland display at all.
    NoDisplay,
    /// The compositor listed its globals: is the protocol one of them.
    Listed(bool),
    /// An error, or no answer in time.
    Failed,
}

/// The answer to give for what was found.
pub fn answer(a: Asked) -> Shell {
    match a {
        Asked::NoDisplay => Shell::No(NO_WAYLAND),
        Asked::Listed(true) => Shell::Yes,
        Asked::Listed(false) => Shell::No(NO_LAYER_SHELL),
        Asked::Failed => Shell::Unknown,
    }
}

/// Asks on a thread of its own and hands the answer to `done` there. A run with faked side effects
/// (hidden test runs) asks nothing: [`Shell::Unknown`], the same on every machine.
pub fn ask(done: impl FnOnce(Shell) + Send + 'static) {
    std::thread::spawn(move || {
        done(if crate::fakes_required() {
            Shell::Unknown
        } else {
            answer(look())
        });
    });
}

fn look() -> Asked {
    let set = |k| std::env::var_os(k).is_some_and(|v| !v.is_empty());
    if !set("WAYLAND_DISPLAY") && !set("WAYLAND_SOCKET") {
        return Asked::NoDisplay;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    // its own thread: a compositor that never answers leaves only this one waiting
    std::thread::spawn(move || {
        let _ = tx.send(listed());
    });
    rx.recv_timeout(WAIT).unwrap_or(Asked::Failed)
}

struct State;

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

fn listed() -> Asked {
    let found = Connection::connect_to_env().ok().and_then(|c| {
        let (globals, _queue) = registry_queue_init::<State>(&c).ok()?;
        Some(
            globals
                .contents()
                .with_list(|l| l.iter().any(|g| g.interface == LAYER_SHELL)),
        )
    });
    found.map_or(Asked::Failed, Asked::Listed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_clear_no_switches_the_overlay_off() {
        assert_eq!(answer(Asked::Listed(true)), Shell::Yes);
        assert_eq!(answer(Asked::Listed(false)), Shell::No(NO_LAYER_SHELL));
        assert_eq!(answer(Asked::NoDisplay), Shell::No(NO_WAYLAND));
        assert_eq!(answer(Asked::Failed), Shell::Unknown);
    }
}
