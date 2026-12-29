//! foyer-setup, the setup wizard of Foyer: what a PC needs for Foyer, what of it is there, the command that puts the
//! rest there, and why. This library knows no window: `ui` (feature `gui`) draws what [`wizard::Wizard`] says.
//! SPDX-License-Identifier: GPL-3.0-only

#[doc(hidden)]
pub mod demo;
pub mod facts;
pub mod host;
pub mod model;
pub mod pads;
mod pages;
mod settings;
pub mod shell;
pub mod wizard;
