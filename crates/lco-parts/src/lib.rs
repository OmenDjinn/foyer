//! The parts of Foyer that are updated on their own, each with its own version: programs of others that Foyer brings, add-ons,
//! extensions. `docs/components.md` says how it works and why. No window here. SPDX-License-Identifier: GPL-3.0-only
//!
//! * [`list`]: which versions there are and what they need; signed.
//! * [`card`]: what a package says about itself, packing and unpacking.
//! * [`parts`]: what Foyer knows about each part.
//! * [`fits`]: does a version work with this Foyer and this PC?
//! * [`store`]: the versions on this PC, which one is used, the way back.
//! * [`check`]: is it there, and is it the right one?
//! * [`job`]: fetching one.
//! * [`words`]: what a page, the setup and the command line say about all that.
//! * [`page`]: what the page of a part has on it.
//! * [`details`]: the text for a bug report.
//! * [`cli`]: `lutris-console --components`.

pub mod card;
pub mod check;
pub mod cli;
pub mod details;
pub mod fits;
pub mod job;
mod links;
pub mod list;
pub mod make;
pub mod outside;
pub mod page;
pub mod parts;
pub mod root;
mod settings;
pub mod steam;
pub mod store;
#[cfg(test)]
mod testing;
pub mod theme;
pub mod words;

#[cfg(test)]
mod page_tests;
#[cfg(test)]
mod tests;

pub use lco_base::version::{upstream, vercmp};
pub use links::{fix_on, switch_fix, timer_says};
