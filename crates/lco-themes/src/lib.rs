//! lco-themes: the theme engine of Foyer (spec: docs/phase3-spec.md, section 3).
//!
//! Layers, bottom to top:
//! * `diag`, `vocab`, `schema`, `members`: diagnostics, the route/layer vocabulary, the shipped
//!   `api.slint` read as data (so mock data and struct building can never drift from the contract),
//!   and its member list (one line per field, property, callback and function).
//! * `manifest`, `discovery`, `chain`: theme.toml parsing with JSON-Schema validation, theme folders
//!   (built-in, user, extra), and the `extends` chain.
//! * `loader`, `analyze`: the overlay file loader (extends fallback, confinement) and the
//!   validation pipeline (3.7) that produces a `Report` and, when it can, a `ComponentDefinition`.
//! * `gate`, `tomlcheck`, `audio_check`: the API 1.9 checks the pipeline calls: per-member gating
//!   against the declared `api`, what theme.toml and the `.slint` sources say about each other, and the
//!   `[sounds]` and `[audio]` files.
//! * `params`, `mock`: parameter resolution and a mock data driver (no Lutris needed).
//! * `headless`: the headless Slint platform for the validator and the tests.
//! * `confirm`: the plain data of the confirmation windows (`ConfirmKind`, `ConfirmView`).
//! * `heap`: giving freed memory back to the system after a compile.
//! * `boot_guard`, `panic`, `pack`, `scaffold`: the smaller parts of 3.8 to 3.11.
//!
//! The old Hub host (`host`, `manager`, `child`, `watchdog`, `reload`, `conformance`, `items`) was
//! deleted 2026-12-19 with the shelved themes; NXE's own host lives in lco-nxe.

pub mod analyze;
pub mod audio_check;
pub mod boot_guard;
pub mod chain;
pub mod confirm;
pub mod diag;
pub mod discovery;
pub mod gate;
pub mod headless;
pub mod heap;
pub mod loader;
pub mod manifest;
pub mod members;
pub mod mock;
pub mod pack;
pub mod panic;
pub mod params;
pub mod scaffold;
pub mod schema;
pub mod tomlcheck;
pub mod vocab;

pub use analyze::{APP_COMPILE_BUDGET_MS, Analysis, CheckOptions, Report, analyze};
pub use diag::{Diagnostic, Level};
pub use discovery::{Origin, ThemeRoots};
pub use schema::ApiSchema;

/// Version of this app as a theme author sees it (`min_app`).
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
