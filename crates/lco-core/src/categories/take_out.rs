//! A game goes out of Lutris' library the way Lutris takes one out that was uninstalled: its row stays, as one that is not installed,
//! with the time it was played. No file is deleted, not even the one with its settings. SPDX-License-Identifier: GPL-3.0-only

use super::*;
use crate::Result;

impl Writer {
    /// Take these games out, all or none of them. Gives how many were in.
    pub fn take_out(&self, ids: &[i64]) -> Result<usize> {
        if ids.is_empty() {
            return Ok(0);
        }
        self.policy.check_db(&self.paths.pga_path)?;
        for id in ids {
            self.policy.check_game(&self.paths.pga_path, *id)?;
        }
        self.first_write_backup()?;
        let mut con = self.open_rw()?;
        let w = self.wrap();
        let tx = con
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(&w)?;
        let mut n = 0;
        for id in ids {
            n += tx
                .execute(
                    "UPDATE games SET installed = 0, runner = '', platform = '', configpath = '' \
                     WHERE id = ?1 AND installed = 1",
                    [id],
                )
                .map_err(&w)?;
        }
        tx.commit().map_err(&w)?;
        after_commit(&self.paths.pga_path);
        Ok(n)
    }
}
