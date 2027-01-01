//! A game that is installed in Steam and missing in Lutris goes into its library, the way Lutris itself adds one
//! (`install_from_steam` in `lutris/services/steam.py`): a game file `steam-<appid>-<seconds>.yml` with the
//! appid, and a row of the runner and the service `steam`.

use super::*;
use crate::{Error, Result};
use rusqlite::{OptionalExtension, TransactionBehavior};
use std::collections::BTreeSet;
use std::io::Write;
use std::time::UNIX_EPOCH;

/// The slug Lutris makes of a name (`lutris.util.strings.slugify`): letters without their accents, digits, `_` and
/// single hyphens; "" when nothing is left of it.
fn slugify(name: &str) -> String {
    let plain = icu_normalizer::DecomposingNormalizerBorrowed::new_nfd().normalize(name);
    let kept: String = (plain.chars())
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-') || c.is_ascii_whitespace())
        .collect();
    let mut slug = String::new();
    for c in kept.trim().to_ascii_lowercase().chars() {
        match c {
            '-' | ' ' | '\t' | '\n' | '\r' | '\x0b' | '\x0c' => {
                if !slug.ends_with('-') {
                    slug.push('-');
                }
            }
            c => slug.push(c),
        }
    }
    slug
}

impl Writer {
    /// Add the Steam game `app` to Lutris' library, or put back the row of one Lutris took out, and say its id. The
    /// policy, the backup before the first write and the short transaction are those of the other writes; the game file is
    /// new, and is taken away again when the row cannot be written.
    pub fn add_steam_game(&self, app: u32, name: &str) -> Result<i64> {
        self.policy.check_db(&self.paths.pga_path)?;
        self.first_write_backup()?;
        let now = (self.clock)()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let own = format!("steam-{app}");
        let games = self.paths.settings_dir().join("games");
        // one that was here before has its settings again; the newest of them
        let mut left: Vec<(u64, String)> = (std::fs::read_dir(&games).into_iter().flatten().flatten())
            .filter_map(|e| {
                let name = e.file_name().into_string().ok()?;
                let config = name.strip_suffix(".yml")?;
                let at = config.strip_prefix(own.as_str())?.strip_prefix('-')?;
                Some((at.parse().ok()?, config.to_string()))
            })
            .collect();
        left.sort();
        if let Some((_, config)) = left.pop() {
            return self
                .steam_row(app, name, &own, &config, now as i64)
                .map(|r| r.0);
        }
        // (a folder of Lutris that is not there is not made here)
        let config = (0..100)
            .map(|k| format!("{own}-{}", now + k))
            .find(|c| !games.join(format!("{c}.yml")).exists())
            .unwrap_or_else(|| format!("{own}-{now}"));
        let file = games.join(format!("{config}.yml"));
        let io = |source| Error::Io {
            path: file.clone(),
            source,
        };
        std::fs::File::create_new(&file)
            .and_then(|mut f| {
                f.write_all(format!("game:\n  appid: '{app}'\n").as_bytes())?;
                f.sync_all()
            })
            .map_err(io)?;
        let row = self.steam_row(app, name, &own, &config, now as i64);
        if !matches!(row, Ok((_, true))) {
            let _ = std::fs::remove_file(&file);
        }
        row.map(|r| r.0)
    }

    /// The id of the row, and whether it was written: one that Lutris has as installed already is left as it is.
    fn steam_row(
        &self,
        app: u32,
        name: &str,
        own: &str,
        config: &str,
        now: i64,
    ) -> Result<(i64, bool)> {
        let mut con = self.open_rw()?;
        let w = self.wrap();
        let tx = con
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(&w)?;
        // (a library of an older Lutris has fewer columns)
        let columns: BTreeSet<String> = {
            let mut st = tx
                .prepare("SELECT name FROM pragma_table_info('games')")
                .map_err(&w)?;
            let l = st.query_map([], |r| r.get(0)).map_err(&w)?;
            l.collect::<rusqlite::Result<_>>().map_err(&w)?
        };
        let has = |c: &str| columns.contains(c);
        let known = if has("installer_slug") && has("service_id") {
            tx.query_row(
                "SELECT id, COALESCE(installed, 0) FROM games \
                 WHERE installer_slug = ?1 OR (service = 'steam' AND service_id = ?2) \
                 ORDER BY COALESCE(installed, 0) DESC, id LIMIT 1",
                rusqlite::params![own, app.to_string()],
                |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)? == 1)),
            )
            .optional()
            .map_err(&w)?
        } else {
            None
        };
        let slug = match slugify(name) {
            s if s.is_empty() => own.to_string(),
            s => s,
        };
        let number = app.to_string();
        let all: [(&str, &dyn rusqlite::ToSql); 10] = [
            ("name", &name),
            ("slug", &slug),
            ("installer_slug", &own),
            ("platform", &"Linux"),
            ("service", &"steam"),
            ("service_id", &number),
            ("runner", &"steam"),
            ("installed", &1i64),
            ("installed_at", &now),
            ("configpath", &config),
        ];
        // of a row that is there only what Lutris itself writes anew: its name and its categories are the user's
        let from = if known.is_some() { 6 } else { 0 };
        let set: Vec<_> = all[from..].iter().filter(|c| has(c.0)).collect();
        let values: Vec<&dyn rusqlite::ToSql> = set.iter().map(|c| c.1).collect();
        let id = match known {
            Some((id, true)) => return Ok((id, false)),
            Some((id, false)) => {
                self.policy.check_game(&self.paths.pga_path, id)?;
                let what: Vec<String> = (set.iter().enumerate())
                    .map(|(i, c)| format!("{} = ?{}", c.0, i + 1))
                    .collect();
                let sql = format!("UPDATE games SET {} WHERE id = {id}", what.join(", "));
                tx.execute(&sql, &values[..]).map_err(&w)?;
                id
            }
            None => {
                let names: Vec<&str> = set.iter().map(|c| c.0).collect();
                let marks: Vec<String> = (1..=set.len()).map(|i| format!("?{i}")).collect();
                let sql = format!(
                    "INSERT INTO games ({}) VALUES ({})",
                    names.join(", "),
                    marks.join(", ")
                );
                tx.execute(&sql, &values[..]).map_err(&w)?;
                let id = tx.last_insert_rowid();
                // (a test writes games of its own only; the row goes with the transaction)
                self.policy.check_game(&self.paths.pga_path, id)?;
                id
            }
        };
        tx.commit().map_err(&w)?;
        after_commit(&self.paths.pga_path);
        Ok((id, true))
    }
}

#[cfg(test)]
#[path = "steam_game_tests.rs"]
pub(crate) mod tests;
