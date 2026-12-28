//! The radial virtual menu overlay: `lutris-console --overlay --radial`. A second, tiny overlay process next to the
//! guide's: its own layer-shell surface (click-through, no keyboard), a socket the console writes line JSON to
//! ([`proto`]), a state machine for the fade and the flash ([`model`]) and the picture ([`view`], the Slint file
//! `nxe/nxe/screens/radial.slint`). SPDX-License-Identifier: GPL-3.0-only

pub mod model;
pub mod proto;
mod server;
mod surface;
pub mod view;

/// Entry of `--overlay --radial`: the exit code.
pub fn main() -> i32 {
    match server::run() {
        Ok(c) => c,
        Err(e) => {
            tracing::error!("radial: {e:#}");
            1
        }
    }
}
