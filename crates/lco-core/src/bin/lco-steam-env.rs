//! `lco-steam-env`: the Steam launch wrapper (see `lco_core::steam_env`). It only returns when the
//! game's command could not be started. SPDX-License-Identifier: GPL-3.0-only

fn main() {
    std::process::exit(lco_core::steam_env::main());
}
