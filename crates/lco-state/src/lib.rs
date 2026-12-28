//! state.db for lutris-console (docs/phase3-spec.md section 7).
//!
//! * [`category`]: the registry of categories (`console_category`) and its reconcile with pga.db.
//! * [`db`]: open, pragmas, numbered migrations with backups, corrupt-file recovery.
//! * [`applock`]: the app lock; only its holder migrates, recovers or creates state.db (phase 4).
//! * [`names`]: the name fold of tags and statuses, migration 0005's Rust step (phase 4).
//! * [`identity`]: the stable game identity (`g1-...` keys) and the scan that keeps it stable.
//! * [`organize`]: tags, statuses, custom fields and values, presets, smart playlists, badges (phase 4).
//! * [`store`]: kv, a game's status, rating and notes, overrides, sessions, the Lutris playtime baseline.
//! * [`step_back`]: the database after the program went back to an older version of itself.
//! * [`epoch`]: the state, play and field epochs that cached results are keyed on (phase 4).
//! * [`ext`]: extension state, consent, reliable event queue, private kv, library records.
//!
//! Lutris stays the source of truth for games; this crate never writes Lutris data and only
//! ever attaches `pga.db` read-only ([`db::attach_pga`]).

pub mod applock;
pub mod category;
pub mod db;
pub mod epoch;
pub mod ext;
pub mod identity;
pub mod names;
pub mod organize;
pub mod step_back;
pub mod store;

#[cfg(test)]
mod migrate_tests;

pub use category::{
    CategoryAction, ConsoleCategory, PgaCategory, Reconcile, ReconcileInput, reconcile_categories,
};
pub use db::{OpenOutcome, StateDb, now};
pub use epoch::Epochs;

/// Errors of this crate.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("sqlite: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    #[error(
        "the database was written by a newer version (schema {found}, this app knows {known}); it is open read-only"
    )]
    ReadOnly { found: i64, known: i64 },
    /// The file is older than this app (or missing, `found` 0) and this process may not migrate
    /// or create it: only the holder of the app lock does (phase 4 spec 4.6).
    #[error(
        "state.db is at version {found}, this app needs {needs}; it is upgraded when the console starts"
    )]
    NeedsOwner { found: i64, needs: i64 },
    /// A migration failed and was rolled back: the file keeps version `at` (the entries before
    /// `failed` that committed stay) and `backup` is the copy made before the update. The console
    /// runs with state unavailable and tries again at the next start (phase 4 spec 4.8, R1-10).
    #[error(
        "state.db could not be updated: migration {failed} failed ({reason}); the file stays at version {at}{}",
        .backup.as_ref().map(|b| format!(", a copy from before is {}", b.display())).unwrap_or_default()
    )]
    MigrationFailed {
        failed: i64,
        at: i64,
        backup: Option<std::path::PathBuf>,
        reason: String,
    },
    /// A name broke a D19 rule; the text is the line of spec 6.3.
    #[error("{}", .error.text(*.kind))]
    Name {
        kind: names::NameKind,
        error: names::NameError,
    },
    /// The options of an enum or multi_enum field were refused (6.12).
    #[error("{0}")]
    Options(organize::OptionsError),
    #[error("{0}")]
    Invalid(String),
    #[error("limit exceeded: {0}")]
    Limit(String),
}

pub type Result<T> = std::result::Result<T, Error>;
