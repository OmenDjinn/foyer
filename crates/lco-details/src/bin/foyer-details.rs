//! What Foyer knows of the pages the details of games come from, as a program of its own: the part `details` (docs/components.md).
//! Foyer starts it and talks with it; alone it does nothing. SPDX-License-Identifier: GPL-3.0-only
fn main() {
    match std::env::args().nth(1).as_deref() {
        None => lco_details::serve::run(),
        Some("--version") => println!("foyer-details {}", lco_details::Set::mine().version),
        _ => {
            eprintln!("Foyer starts this program by itself. The only option is --version.");
            std::process::exit(2);
        }
    }
}
