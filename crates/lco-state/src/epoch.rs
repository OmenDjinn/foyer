//! Epochs: how a cache knows that state.db changed (spec 4.2 item 7, 9, D71).
//!
//! * The **state epoch** is `PRAGMA data_version` of the reading connection: it changes after every
//!   commit by any other connection (the one writer connection of D71, `lco-ext` commands, another
//!   process), with no hook and no table, so no writer can forget it. A connection does not see its
//!   own commits in it: the query thread reads with its own connection.
//! * The **play** and **field** epochs are rows of the `epoch` table that 0005's triggers bump in the
//!   same transaction as any change of `play_session`, `play_external` (play) or `field_value`
//!   (field), so `t_play` and `t_field_best` are rebuilt only after those change (5.4), never after a
//!   tag, status or preset commit.

use crate::{Result, StateDb};

/// The three epochs a cached result is keyed on (9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Epochs {
    /// `PRAGMA data_version` of this connection.
    pub state: i64,
    /// `epoch.n` of `play`.
    pub play: i64,
    /// `epoch.n` of `field`.
    pub field: i64,
}

impl StateDb {
    /// `PRAGMA data_version` of this connection (the state epoch).
    pub fn data_version(&self) -> Result<i64> {
        Ok(self
            .conn
            .query_row("PRAGMA data_version", [], |r| r.get(0))?)
    }

    /// The state, play and field epochs, read in one read transaction.
    pub fn epochs(&self) -> Result<Epochs> {
        let tx = self.conn.unchecked_transaction()?;
        let state = tx.query_row("PRAGMA data_version", [], |r| r.get(0))?;
        let n = |name: &str| -> Result<i64> {
            Ok(tx.query_row("SELECT n FROM epoch WHERE name=?1", [name], |r| r.get(0))?)
        };
        let e = Epochs {
            state,
            play: n("play")?,
            field: n("field")?,
        };
        tx.finish()?;
        Ok(e)
    }
}
