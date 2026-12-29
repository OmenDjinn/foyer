//! The Lutris game library, read-only from `pga.db`.

use crate::paths::LutrisPaths;
use crate::{Error, Result};
use rusqlite::{Connection, OpenFlags};
use std::collections::HashMap;
use std::path::Path;
use std::time::{Duration, SystemTime};

/// One installed Lutris game.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Game {
    /// `games.id` in pga.db. Fixture games are >= 900000.
    pub id: i64,
    /// Lutris slug, used for cover art file names.
    pub slug: String,
    /// Display name.
    pub name: String,
    /// Runner id (`wine`, `linux`, `steam`, ...). Never empty for a loaded game.
    pub runner: String,
    /// Platform string (`Windows`, `Linux`, ...), may be empty.
    pub platform: String,
    /// Service id (`steam`, `gog`, ...), empty for manually added games.
    pub service: String,
    /// Id of the game in that service.
    pub service_id: String,
    /// `installed = 1`.
    pub installed: bool,
    /// In the `.hidden` category.
    pub hidden: bool,
    /// In the `favorite` category.
    pub favorite: bool,
    /// All category names, including `.hidden` and `favorite` if present.
    pub categories: Vec<String>,
    /// Unix seconds of the last play, `None` if never played.
    pub lastplayed: Option<i64>,
    /// Playtime in hours.
    pub playtime_hours: f64,
    /// `games.directory`, used to tell games with the same name apart.
    pub directory: String,
    /// `games.configpath`: the game's Lutris config id, the best stable fingerprint (spec 7.2).
    pub configpath: String,
    /// `service_games.slug` of the matching service row (empty when none). Steam media
    /// are cached under this name, not under the game's own slug.
    pub service_slug: String,
    /// `games.installed_at`: when Lutris put it in (Unix seconds).
    pub installed_at: Option<i64>,
    /// `games.year`: when it came out, `None` when Lutris does not know.
    pub year: Option<i32>,
}

/// So long after it was installed a game that was never played is new.
const NEW_FOR: i64 = 14 * 86_400;

impl Game {
    /// `Game.is-new` of the Theme API: installed in the last two weeks and never played.
    pub fn is_new(&self, now: i64) -> bool {
        self.lastplayed.is_none()
            && self.playtime_hours <= 0.0
            && self.installed_at.is_some_and(|t| now - t < NEW_FOR)
    }

    /// A fake installed game for tests and UI previews: runner `linux`, nothing else set.
    pub fn fake(id: i64, name: &str) -> Game {
        Game {
            id,
            slug: name
                .to_lowercase()
                .split_whitespace()
                .collect::<Vec<_>>()
                .join("-"),
            name: name.to_owned(),
            runner: "linux".into(),
            platform: "Linux".into(),
            installed: true,
            ..Game::default()
        }
    }
}

/// Stable identity of a game for console-side data (play history, notes, achievements cache, extension
/// data). `games.id` is NOT stable: Lutris declares it `INTEGER PRIMARY KEY` without `AUTOINCREMENT`,
/// so deleting the newest game and adding another gives the new one the same id. Console data therefore
/// stores the whole key and finds its game again with [`Library::resolve`], never by id alone.
/// The id is only a hint that makes the common case exact.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct GameKey {
    /// `games.id` when the key was made (a hint).
    pub id: i64,
    /// Lutris slug.
    pub slug: String,
    /// Service (`steam`, `gog`, ...), empty for manual games.
    pub service: String,
    /// Id of the game in that service, empty for manual games.
    pub service_id: String,
    /// `games.configpath` when the key was made: the second witness for manual games, whose slug
    /// is NOT stable (Lutris rebuilds it from the name, and users fix it to get a cover). Empty
    /// in keys stored before this field existed.
    #[serde(default)]
    pub configpath: String,
}

impl GameKey {
    /// A short string that names the game across runs and across extensions: `steam:620` for a service
    /// game, `lutris:half-life-2` for a manual one. Two manual games with one slug share it, which is
    /// why [`Library::resolve`] reports them as ambiguous instead of guessing.
    pub fn stable_id(&self) -> String {
        if self.service_id.is_empty() {
            format!("lutris:{}", self.slug)
        } else {
            format!("{}:{}", self.service, self.service_id)
        }
    }

    /// Is `g` the same game as this key, ignoring the numeric id? The slug of a manual game is
    /// mutable, so this is only the first test; [`Library::resolve`] also uses the config name.
    fn same_identity(&self, g: &Game) -> bool {
        if !self.service_id.is_empty() || !g.service_id.is_empty() {
            self.service_id == g.service_id && self.service == g.service
        } else {
            self.slug == g.slug
        }
    }
}

/// What [`Library::resolve`] found for a [`GameKey`].
#[derive(Debug, Clone, PartialEq)]
pub enum KeyMatch<'a> {
    /// The game with the key's id, and it is the same game.
    Same(&'a Game),
    /// The same game under a different id (deleted and added again, or the database was rebuilt):
    /// the caller should update the stored id.
    Moved(&'a Game),
    /// The key's id now belongs to a different game (Lutris reused it) and the key's game is not
    /// in the library: the stored data belongs to nobody. Keep it for when the game comes back.
    Reused,
    /// Neither the id nor the identity is in the library (not installed, or deleted).
    Gone,
    /// Several games share the identity and none has the key's id: do not guess.
    Ambiguous,
}

impl Game {
    /// The stable identity of this game.
    pub fn key(&self) -> GameKey {
        GameKey {
            id: self.id,
            slug: self.slug.clone(),
            service: self.service.clone(),
            service_id: self.service_id.clone(),
            configpath: self.configpath.clone(),
        }
    }
}

/// A snapshot of the library plus what is needed to notice changes.
#[derive(Debug, Clone, Default)]
pub struct Library {
    games: Vec<Game>,
    /// Rows with `installed = 0` (uninstalled but still in Lutris's library). They are not shown;
    /// the identity scan needs them so an uninstalled game is not counted as gone.
    uninstalled: Vec<Game>,
    /// mtime of pga.db (and its -wal file) when this snapshot was read.
    stamp: Option<SystemTime>,
}

impl Library {
    /// A library from fake data (no database). `stamp` is `None`.
    pub fn from_games(games: Vec<Game>) -> Library {
        Library {
            games,
            uninstalled: Vec::new(),
            stamp: None,
        }
    }

    /// Read the library from `paths.pga_path`, read-only, busy timeout 500 ms.
    /// Rows with `installed = 0` go to [`Library::uninstalled`]; installed rows with an empty runner are skipped. Never writes.
    pub fn load(paths: &LutrisPaths) -> Result<Library> {
        // the stamp is taken before reading: a write during the read makes changed() true
        let stamp = stamp_of(paths);
        let (games, uninstalled) = match read_games(&paths.pga_path) {
            Ok(g) => g,
            // one retry for a database that stayed busy longer than the timeout
            Err(Error::Db { source, .. }) if is_busy(&source) => {
                std::thread::sleep(Duration::from_millis(100));
                read_games(&paths.pga_path)?
            }
            Err(e) => return Err(e),
        };
        Ok(Library {
            games,
            uninstalled,
            stamp,
        })
    }

    /// Re-read in place. On failure the previous snapshot is kept and the error returned.
    pub fn reload(&mut self, paths: &LutrisPaths) -> Result<()> {
        let fresh = Library::load(paths)?;
        *self = fresh;
        Ok(())
    }

    /// True when pga.db (or its WAL) is newer than this snapshot. Cheap: stat only.
    pub fn changed(&self, paths: &LutrisPaths) -> bool {
        match (stamp_of(paths), self.stamp) {
            (Some(now), Some(then)) => now > then,
            // no stamp yet (fake data or first load) but a database exists: treat as changed
            (Some(_), None) => true,
            _ => false,
        }
    }

    /// The same library with these uninstalled rows (a rebuild from the shown games must not
    /// lose them: the identity scan counts them as present).
    pub fn with_uninstalled(mut self, uninstalled: Vec<Game>) -> Library {
        self.uninstalled = uninstalled;
        self
    }

    /// Rows of uninstalled games (`installed = 0`), for the identity scan only.
    pub fn uninstalled(&self) -> &[Game] {
        &self.uninstalled
    }

    /// Show these games as not favourite and not hidden (the snapshot only; nothing is written).
    /// For ids whose Lutris category rows belong to a deleted game.
    pub fn clear_flags_of(&mut self, ids: &std::collections::HashSet<i64>) {
        for g in self.games.iter_mut().filter(|g| ids.contains(&g.id)) {
            g.favorite = false;
            g.hidden = false;
        }
    }

    /// All games in load order (not hidden-filtered).
    pub fn games(&self) -> &[Game] {
        &self.games
    }

    /// Games that are installed and not hidden, sorted by name (case-insensitive).
    pub fn visible_by_name(&self) -> Vec<&Game> {
        let mut v: Vec<&Game> = self
            .games
            .iter()
            .filter(|g| g.installed && !g.hidden)
            .collect();
        v.sort_by_key(|g| g.name.to_lowercase());
        v
    }

    /// Installed games in `mode` order; hidden ones only when `show_hidden`. (Phase 2: Library and search
    /// use this; Home uses [`Library::recently_played_with`].)
    pub fn visible(&self, show_hidden: bool, mode: crate::sort::SortMode) -> Vec<&Game> {
        let mut v: Vec<&Game> = self
            .games
            .iter()
            .filter(|g| g.installed && (show_hidden || !g.hidden))
            .collect();
        crate::sort::sort_games(&mut v, mode);
        v
    }

    /// Like [`Library::recently_played`] with the hidden filter switchable.
    pub fn recently_played_with(&self, limit: usize, show_hidden: bool) -> Vec<&Game> {
        let mut v: Vec<&Game> = self
            .games
            .iter()
            .filter(|g| g.installed && (show_hidden || !g.hidden) && g.lastplayed.is_some())
            .collect();
        v.sort_by_key(|g| std::cmp::Reverse(g.lastplayed));
        v.truncate(limit);
        v
    }

    /// Visible games that were played, most recent first, at most `limit`.
    pub fn recently_played(&self, limit: usize) -> Vec<&Game> {
        let mut v: Vec<&Game> = self
            .games
            .iter()
            .filter(|g| g.installed && !g.hidden && g.lastplayed.is_some())
            .collect();
        v.sort_by_key(|g| std::cmp::Reverse(g.lastplayed));
        v.truncate(limit);
        v
    }

    /// Find a game by id.
    pub fn by_id(&self, id: i64) -> Option<&Game> {
        self.games.iter().find(|g| g.id == id)
    }

    /// Find the game a stored [`GameKey`] belongs to. The id counts only when the slug and store
    /// ids agree; otherwise the identity decides.
    pub fn resolve(&self, key: &GameKey) -> KeyMatch<'_> {
        let same: Vec<&Game> = self.games.iter().filter(|g| key.same_identity(g)).collect();
        if let Some(g) = same.iter().find(|g| g.id == key.id) {
            return KeyMatch::Same(g);
        }
        match same.as_slice() {
            [g] => KeyMatch::Moved(g),
            // same id and same config name, only the slug changed: the same game, renamed
            [] if self
                .by_id(key.id)
                .is_some_and(|g| !key.configpath.is_empty() && g.configpath == key.configpath) =>
            {
                KeyMatch::Moved(self.by_id(key.id).unwrap())
            }
            [] if self.by_id(key.id).is_some() => KeyMatch::Reused,
            [] => KeyMatch::Gone,
            _ => KeyMatch::Ambiguous,
        }
    }
}

fn is_busy(e: &rusqlite::Error) -> bool {
    matches!(
        e,
        rusqlite::Error::SqliteFailure(f, _)
            if matches!(f.code, rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked)
    )
}

fn has_table(con: &Connection, name: &str) -> rusqlite::Result<bool> {
    match con.query_row(
        "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1",
        [name],
        |_| Ok(()),
    ) {
        Ok(()) => Ok(true),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(false),
        Err(e) => Err(e),
    }
}

/// One read-only pass over pga.db inside a single deferred transaction.
fn read_games(db: &Path) -> Result<(Vec<Game>, Vec<Game>)> {
    let wrap = |source| Error::Db {
        path: db.to_owned(),
        source,
    };
    // read-only and no create flag: a missing file is an error, never a new database
    let mut con = Connection::open_with_flags(
        db,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(wrap)?;
    con.busy_timeout(Duration::from_millis(500)).map_err(wrap)?;
    let tx = con.transaction().map_err(wrap)?;

    let mut cats: HashMap<i64, Vec<String>> = HashMap::new();
    if has_table(&tx, "categories").map_err(wrap)?
        && has_table(&tx, "games_categories").map_err(wrap)?
    {
        let mut st = tx
            .prepare(
                "SELECT gc.game_id, c.name FROM games_categories gc \
                 JOIN categories c ON c.id = gc.category_id ORDER BY c.name",
            )
            .map_err(wrap)?;
        let rows = st
            .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))
            .map_err(wrap)?;
        for row in rows {
            let (id, name) = row.map_err(wrap)?;
            cats.entry(id).or_default().push(name);
        }
    }

    // service_games.slug of the row that belongs to each game (service + appid)
    let has_cfg = tx.prepare("SELECT configpath FROM games LIMIT 0").is_ok();
    let cfg_col = if has_cfg { "g.configpath" } else { "NULL" };
    let has_at = tx.prepare("SELECT installed_at FROM games LIMIT 0").is_ok();
    let at_col = if has_at { "g.installed_at" } else { "NULL" };
    let has_year = tx.prepare("SELECT year FROM games LIMIT 0").is_ok();
    let year_col = if has_year { "g.year" } else { "NULL" };
    let slug_col = if has_table(&tx, "service_games").map_err(wrap)? {
        "(SELECT sg.slug FROM service_games sg \
            WHERE sg.service = g.service AND sg.appid = g.service_id LIMIT 1)"
    } else {
        "NULL"
    };
    let sql = &format!(
        "SELECT g.id, g.name, g.slug, g.runner, g.platform, g.service, g.service_id, \
                g.lastplayed, g.playtime, g.directory, {slug_col}, {cfg_col}, COALESCE(g.installed, 0), {at_col}, \
                {year_col} \
         FROM games g ORDER BY g.id"
    );
    let mut st = tx.prepare(sql).map_err(wrap)?;
    let text = |r: &rusqlite::Row, i: usize| -> rusqlite::Result<String> {
        Ok(r.get::<_, Option<String>>(i)?.unwrap_or_default())
    };
    let rows = st
        .query_map([], |r| {
            // service_id may be stored as text or as an integer
            let service_id = match r.get_ref(6)? {
                rusqlite::types::ValueRef::Integer(i) => i.to_string(),
                rusqlite::types::ValueRef::Text(t) => String::from_utf8_lossy(t).into_owned(),
                _ => String::new(),
            };
            Ok(Game {
                id: r.get(0)?,
                name: text(r, 1)?,
                slug: text(r, 2)?,
                runner: text(r, 3)?,
                platform: text(r, 4)?,
                service: text(r, 5)?,
                service_id,
                lastplayed: r.get::<_, Option<i64>>(7)?.filter(|t| *t > 0),
                playtime_hours: r.get::<_, Option<f64>>(8)?.unwrap_or(0.0),
                directory: text(r, 9)?,
                service_slug: text(r, 10)?,
                configpath: text(r, 11)?,
                installed: r.get::<_, i64>(12)? == 1,
                installed_at: r.get::<_, Option<i64>>(13)?.filter(|t| *t > 0),
                year: year(r.get_ref(14)?),
                ..Game::default()
            })
        })
        .map_err(wrap)?;
    let mut games = Vec::new();
    let mut uninstalled = Vec::new();
    for row in rows {
        let mut g = row.map_err(wrap)?;
        if !g.installed {
            uninstalled.push(g);
            continue;
        }
        // installed with no runner is not launchable in Lutris (check_data needs both)
        if g.runner.is_empty() {
            continue;
        }
        let c = cats.remove(&g.id).unwrap_or_default();
        g.hidden = c.iter().any(|n| n == ".hidden");
        g.favorite = c.iter().any(|n| n == "favorite");
        g.categories = c;
        games.push(g);
    }
    drop(st);
    tx.finish().map_err(wrap)?;
    Ok((games, uninstalled))
}

/// A year that can be one, as a number or as text.
fn year(v: rusqlite::types::ValueRef) -> Option<i32> {
    let y = match v {
        rusqlite::types::ValueRef::Integer(i) => i32::try_from(i).ok(),
        rusqlite::types::ValueRef::Text(t) => std::str::from_utf8(t).ok()?.trim().parse().ok(),
        _ => None,
    };
    y.filter(|y| (1950..2100).contains(y))
}

/// Newest mtime of pga.db and `pga.db-wal`.
pub(crate) fn stamp_of(paths: &LutrisPaths) -> Option<SystemTime> {
    let m = |p: &std::path::Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    let wal = {
        let mut s = paths.pga_path.clone().into_os_string();
        s.push("-wal");
        std::path::PathBuf::from(s)
    };
    m(&paths.pga_path).into_iter().chain(m(&wal)).max()
}

#[cfg(test)]
#[path = "library_tests.rs"]
mod tests;
