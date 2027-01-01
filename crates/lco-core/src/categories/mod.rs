//! Lutris's categories in `pga.db`: the flags `favorite` and `.hidden` (phase 2) and the user's own
//! categories (phase 4, spec 4.3).
//!
//! This is the ONLY place lco-core writes to Lutris data. The rules (verified against Lutris 0.5.22's
//! own `Game` API on a fixture, docs/phase2-spec.md section 6, and spec 4.3):
//! * rollback-journal DB, no PRAGMA changes, never WAL; `busy_timeout` 5 s; one short
//!   `BEGIN IMMEDIATE` transaction per operation; on any error ROLLBACK and return it (never loop forever).
//! * look the flag category id up by NAME every time (Lutris deletes and recreates `.hidden`).
//! * on: insert the category if missing, insert the `games_categories` row only if absent (no unique
//!   constraint exists). off: delete the row, never the category.
//! * exact names `favorite` and `.hidden` (not the user's own "Favorites").
//! * before the first write of a process run: a dated backup to our own dir ([`backup_once`]); before
//!   every destructive write (delete, rename-merge, the id-reuse clear, `cats restore`): a fresh
//!   [`snapshot`], and the write is refused when it fails (D47).
//! * the user's categories ([`Writer`]): every write carries a precondition read inside its own
//!   transaction (the id AND the exact pga name, `lutris_name`), so a change made by Lutris in between
//!   turns into a refusal ([`Refusal::Changed`]), never into a silent overwrite; then a read-back in a
//!   fresh connection.
//! * every write takes the [`crate::policy::WritePolicy`] (spec 4.9).
//! * one write is of a game and not of a category: [`Writer::add_steam_game`], for a game that is hidden in Steam and
//!   that Lutris did not add itself ([`crate::steam_hidden`]).
//!
//! Tests run on fixture DBs only (tests/fixture/build_fixture.py or a database the test builds), never
//! the real one.

use std::time::Duration;

/// Lutris category name for favourites.
pub const FAVORITE: &str = "favorite";
/// Lutris category name for hidden games.
pub const HIDDEN: &str = ".hidden";
/// Write lock wait. Longer than Lutris's own statements ever hold it.
pub const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

mod backup;
mod flags;
mod names;
mod outcome;
mod steam_game;
mod take_out;
mod writer;
pub use backup::*;
pub use flags::*;
pub use names::*;
pub use outcome::*;
pub(crate) use writer::after_commit;
pub use writer::*;

// `cats restore` (spec 4.8): the plan and the write, in their own file.
mod restore;
#[cfg(test)]
use restore::fingerprint_matches_for_test;
#[cfg(test)]
use restore::immutable_uri_for_test;
pub use restore::{
    CatsRestored, IdentityRow, RestoreCategory, RestoreLink, RestoreOpts, RestorePlan, SkipReason,
    SkippedGame, open_read_only_quiet, restore_plan,
};

/// The made-up library that the tests of [`crate::steam_hidden`] use too.
#[cfg(test)]
pub(crate) use steam_game::tests as steam_world;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod write_tests;
