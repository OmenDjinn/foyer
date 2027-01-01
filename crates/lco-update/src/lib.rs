//! Foyer updates itself: a small index of the newest release, its package, the swap of the installed files at the start of
//! the program, and the way back. `docs/updates.md` says how it works and why. No window here: `lco-ui` calls [`start`],
//! `lco-nxe` has the page. SPDX-License-Identifier: GPL-3.0-only
//!
//! How it is done was taken from PS5 Upload and Lantern Engine (`research/update-options.md`); no code of theirs is in here.

pub mod fetch;
pub mod flush;
pub mod index;
pub mod job;
pub mod place;
pub mod release;
pub mod set;
pub mod start;
pub mod state;
pub mod sums;
pub mod swap;
#[cfg(test)]
mod testing;

pub use semver::Version;
