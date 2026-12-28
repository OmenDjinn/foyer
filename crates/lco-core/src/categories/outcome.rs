//! What a category write answers: the refusals, the class of an error for the toast table, and the
//! result of each [`Writer`] operation.

use super::*;
use crate::Error;
use std::path::PathBuf;

/// Why a category write changed nothing (spec 4.3 "Error mapping"; [`Error::Refused`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The precondition did not hold: the row was changed, removed or reused outside the console.
    Changed,
    /// The game is no longer in `games`.
    GameGone,
    /// Lutris removed the category again right after a second write (4.3 "Add", the second miss).
    Pruned,
    /// The name is taken (Undo after the name was used again).
    NameExists,
    /// `favorite`, `.hidden` or another reserved Lutris name: not a user category.
    Reserved,
    /// The new name breaks a D19 rule.
    Name(NameError),
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refusal::Changed => f.write_str("changed outside the console, reloaded"),
            Refusal::GameGone => f.write_str("the game is no longer in Lutris"),
            Refusal::Pruned => f.write_str("Lutris removed the category. Try again."),
            Refusal::NameExists => f.write_str("name exists"),
            Refusal::Reserved => f.write_str("a built-in Lutris category cannot be changed here"),
            Refusal::Name(e) => write!(f, "{e}"),
        }
    }
}

/// The class of a write error, for the one toast table of the UI crate (spec 4.3 "Error mapping").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteErrorKind {
    /// Busy for more than the busy timeout: "Lutris is busy; try again".
    Busy,
    /// A UNIQUE failure or a taken name: "name exists".
    NameExists,
    /// A precondition failed: "changed outside the console, reloaded".
    Changed,
    /// The backup or snapshot failed: "Backup failed, nothing changed".
    Backup,
    /// A read-only file system or database: "Lutris data is read-only".
    ReadOnly,
    /// The policy does not allow the write (test and demo worlds): logged, no toast.
    NotWritten,
    /// Anything else (the refusal's own text, or the error text).
    Other,
}

/// Which line of the error table `e` belongs to.
pub fn error_kind(e: &Error) -> WriteErrorKind {
    use rusqlite::ErrorCode as C;
    match e {
        Error::Backup(_) => WriteErrorKind::Backup,
        Error::NotWritten(_) => WriteErrorKind::NotWritten,
        Error::Refused(Refusal::Changed) => WriteErrorKind::Changed,
        Error::Refused(Refusal::NameExists) => WriteErrorKind::NameExists,
        Error::Refused(_) => WriteErrorKind::Other,
        Error::Db {
            source: rusqlite::Error::SqliteFailure(f, _),
            ..
        } => match f.code {
            C::DatabaseBusy | C::DatabaseLocked => WriteErrorKind::Busy,
            C::ReadOnly => WriteErrorKind::ReadOnly,
            C::ConstraintViolation => WriteErrorKind::NameExists,
            _ => WriteErrorKind::Other,
        },
        Error::Io { source, .. } if source.raw_os_error() == Some(libc_erofs()) => {
            WriteErrorKind::ReadOnly
        }
        _ => WriteErrorKind::Other,
    }
}

/// `EROFS` without a libc dependency in this crate.
fn libc_erofs() -> i32 {
    nix::errno::Errno::EROFS as i32
}

/// How [`Writer::add_game`] found the category in pga.db.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Found {
    /// The registry's id and exact name still matched.
    Kept,
    /// Another row with the same fold was taken over (Lutris pruned and re-made it, or someone else
    /// created it): the registry stores its id and exact text.
    Adopted,
    /// No row existed: the category was inserted with the display name.
    Created,
}

/// The result of [`Writer::add_game`]: the registry stores `lutris_id` and `lutris_name`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Added {
    /// `categories.id` of the category now.
    pub lutris_id: i64,
    /// Its exact `categories.name`.
    pub lutris_name: String,
    /// How it was found.
    pub found: Found,
    /// False when the game was already in the category (no row was added).
    pub linked: bool,
    /// The write was committed, but the check after it failed: why (pga.db could not be read again,
    /// or a row written was changed outside the console). The fields above are what was written: the
    /// caller keeps them, shows "changed outside the console, reloaded" and reloads. `None`: the check
    /// held (Verification 3).
    pub check_failed: Option<String>,
}

/// The result of [`Writer::remove_game`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Removed {
    /// Link rows deleted (duplicates made by Lutris count each).
    pub unlinked: usize,
    /// It was the last member: the pga row was deleted in the same transaction. The registry row stays
    /// with `lutris_id = NULL`, `last_count = 0`, `member_keys = ''` and `attention = ''` (4.3, F2).
    pub category_deleted: bool,
    /// The write was committed, but the check after it failed: why (pga.db could not be read again,
    /// or a row written was changed outside the console). The fields above are what was written: the
    /// caller keeps them, shows "changed outside the console, reloaded" and reloads. `None`: the check
    /// held (Verification 3).
    pub check_failed: Option<String>,
}

/// The result of [`Writer::rename`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Renamed {
    /// Renamed. The registry stores `name` (and `lutris_name` = `name` when the category is in pga.db).
    Done {
        /// The new display name, normalised.
        name: String,
        /// The new exact pga text, or `None` for a category that is only in the registry.
        lutris_name: Option<String>,
        /// The rename was committed, but the check after it failed: why. The registry stores the new
        /// name all the same, and the caller shows "changed outside the console, reloaded" and
        /// reloads. `None`: the check held (Verification 3).
        check_failed: Option<String>,
    },
    /// The new name has the fold of another pga category: nothing was written; the caller asks
    /// "Merge into 'X'?" (D41) and calls [`Writer::merge`] with this target.
    Merge {
        /// The other category as pga.db has it.
        target: CatRef,
    },
}

/// The result of [`Writer::merge`]: the target's registry row stays (its `lutris_id` and
/// `lutris_name` are these), the old row is deleted and every rule naming it is rewritten (D46).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Merged {
    /// The snapshot taken before the merge (`None` when nothing changed in pga.db).
    pub snapshot: Option<PathBuf>,
    /// The target's pga id after the merge, if it has members in pga.db.
    pub lutris_id: Option<i64>,
    /// The target's exact pga text after the merge.
    pub lutris_name: Option<String>,
    /// Links added to the target (a game in both counts once).
    pub moved: usize,
    /// The write was committed, but the check after it failed: why (pga.db could not be read again,
    /// or a row written was changed outside the console). The fields above are what was written: the
    /// caller keeps them, shows "changed outside the console, reloaded" and reloads. `None`: the check
    /// held (Verification 3).
    pub check_failed: Option<String>,
}

/// The result of [`Writer::delete`]: everything [`Writer::undo_delete`] needs (the 10 s Undo, D35).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deleted {
    /// The snapshot taken before the delete (`None` for a category that had no pga row).
    pub snapshot: Option<PathBuf>,
    /// The pga id the category had (gone now).
    pub lutris_id: Option<i64>,
    /// Its exact pga text.
    pub lutris_name: Option<String>,
    /// The member game ids, for the Undo.
    pub members: Vec<i64>,
    /// The write was committed, but the check after it failed: why (pga.db could not be read again,
    /// or a row written was changed outside the console). The fields above are what was written: the
    /// caller keeps them, shows "changed outside the console, reloaded" and reloads. `None`: the check
    /// held (Verification 3).
    pub check_failed: Option<String>,
}

/// The result of [`Writer::undo_delete`]: the registry row gets this `lutris_id` back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Restored {
    /// The id the re-created pga category got (`None` when it had no pga row).
    pub lutris_id: Option<i64>,
    /// Members linked again (a game deleted from Lutris meanwhile is skipped).
    pub relinked: usize,
    /// The write was committed, but the check after it failed: why (pga.db could not be read again,
    /// or a row written was changed outside the console). The fields above are what was written: the
    /// caller keeps them, shows "changed outside the console, reloaded" and reloads. `None`: the check
    /// held (Verification 3).
    pub check_failed: Option<String>,
}
