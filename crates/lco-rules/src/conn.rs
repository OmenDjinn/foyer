//! The query connection (spec 5.4, 9 `lco-query`): state.db read-only with pga.db attached read-only, the
//! SQL functions and the collation of 5.4, the temp tables, and the run of a compiled rule with the
//! 250 ms budget.
//!
//! **pga facts** (`t_game`, `t_link`, `t_hidden`, `t_fav`, `t_cat_reserved`) are copied once per change
//! of the pga stamp or of the identity epoch, inside one read transaction, with the stamp read before and
//! after (D63): after the copy no query touches a pga.db page. **`t_play`** and **the field tables**
//! (`t_source_prio`, `t_set_field`, `t_field_best`, `t_field_member`) are built lazily, only when a rule
//! that reads them runs, and only when their own key changed (D60, D71, r28-RQ-2). Every build runs in a
//! transaction or savepoint: an error leaves the previous tables in place.

use crate::compile::{Compiled, Needs};
use crate::dates::Zone;
use crate::registry::Registry;
use lco_base::ExtFieldSource;
use rusqlite::functions::{Context, FunctionFlags};
use rusqlite::types::{Value as SqlValue, ValueRef};
use rusqlite::{Connection, OpenFlags, params_from_iter};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// The query budget of 5.4 step 5 (D30). Table builds are outside it.
pub const QUERY_BUDGET: Duration = Duration::from_millis(250);
/// The limit of one build of `t_play` or of the field tables (9, the `lco-query` row, r28-RQ-10); the
/// bench measures a build at about 100 ms at 5000 games (`play_field_build`).
pub const BUILD_LIMIT: Duration = Duration::from_secs(2);
/// Rows kept when a rule has no `limit_n` (5.6), and the most it may keep.
pub const DEFAULT_LIMIT: u32 = 5000;
/// SQLite virtual machine steps between two looks at the clock.
const PROGRESS_OPS: i32 = 100;
/// The same for a table build: fewer looks (a look per 100 steps cost about 5 of the 105 ms of
/// `play_field_build`), still many per millisecond.
const BUILD_PROGRESS_OPS: i32 = 1000;

/// The time source of the query budget (`run(.., clock)`, revision 4, r28-TG-14): a test passes a fake
/// clock that jumps.
pub trait Clock: Send + Sync {
    /// Monotonic time since any fixed origin.
    fn now(&self) -> Duration;
}

/// The real clock.
#[derive(Debug, Clone, Copy)]
pub struct SystemClock {
    origin: Instant,
}

impl SystemClock {
    pub fn new() -> SystemClock {
        SystemClock {
            origin: Instant::now(),
        }
    }
}

impl Default for SystemClock {
    fn default() -> Self {
        Self::new()
    }
}

impl Clock for SystemClock {
    fn now(&self) -> Duration {
        self.origin.elapsed()
    }
}

/// Errors of the query connection.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("sqlite: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("state.db: {0}")]
    State(#[from] lco_state::Error),
    /// A group-by or a facet named a field the registry does not have, or that cannot group.
    #[error("no such field to group by: {0}")]
    UnknownField(String),
    /// A table build failed and was rolled back; the previous tables stay.
    #[error("building {table} failed at `{statement}`: {message}")]
    Build {
        table: &'static str,
        statement: String,
        message: String,
    },
    /// A table build ran over [`BUILD_LIMIT`] and was stopped; the previous tables stay. The caller
    /// answers this request as [`Outcome::TooSlow`]: it keeps the previous result and shows
    /// [`crate::text::TOO_SLOW`].
    #[error("building {table} took over 2 s and was stopped")]
    BuildTooSlow { table: &'static str },
}

pub type Result<T> = std::result::Result<T, Error>;

/// The one list predicate (5.7, D77) over `t_game` as `g`, shared by the list, group-by, facets and
/// counts, so a count and the cards of the same tab agree. Only installed games are listed (R3-1); a
/// stale game (`cats_stale = 1`) is in no list but the Hidden view (D64); with a search active the keys
/// of `temp.search` are one more condition (r28-RQ-5).
pub fn list_predicate(show_hidden: bool, search_active: bool) -> &'static str {
    match (show_hidden, search_active) {
        (false, false) => {
            "g.installed = 1 AND g.cats_stale = 0 AND NOT EXISTS (SELECT 1 FROM t_hidden h WHERE h.game_id = g.id)"
        }
        (true, false) => "g.installed = 1 AND g.cats_stale = 0",
        (false, true) => {
            "g.installed = 1 AND g.cats_stale = 0 AND NOT EXISTS (SELECT 1 FROM t_hidden h WHERE h.game_id = g.id) AND g.game_key IN (SELECT game_key FROM temp.search)"
        }
        (true, true) => {
            "g.installed = 1 AND g.cats_stale = 0 AND g.game_key IN (SELECT game_key FROM temp.search)"
        }
    }
}

/// The Hidden view (5.7, 6.6): the installed hidden games and the installed games whose hidden state is
/// unknown (`hidden = 1 OR hidden IS NULL`, D64). It ignores the Library's filter, preset, search and tab.
pub const HIDDEN_VIEW_PREDICATE: &str = "g.installed = 1 AND (g.cats_stale = 1 OR EXISTS (SELECT 1 FROM t_hidden h WHERE h.game_id = g.id))";

/// The temp tables and the view (5.4). Created once per connection; the builds refill them. Every read of
/// `t_link` starts from the game (`l.game_id = ...`), so it has no index on `cat_id`: that index cost 2 of
/// the 5 ms of the pga copy at 5000 games (`bench_rules_5000`, case `pga_rebuild`).
const TEMP_SCHEMA: &str = "
CREATE TEMP TABLE t_game (id INTEGER PRIMARY KEY, game_key TEXT NOT NULL, name TEXT, sort_name TEXT,
        runner TEXT, platform TEXT, store TEXT, installed INT, year INT, installed_at INT, cats_stale INT);
CREATE UNIQUE INDEX temp.t_game_key ON t_game (game_key);
CREATE TEMP TABLE t_link (game_id INT NOT NULL, cat_id INT NOT NULL, PRIMARY KEY (game_id, cat_id)) WITHOUT ROWID;
CREATE TEMP TABLE t_hidden (game_id INT PRIMARY KEY) WITHOUT ROWID;
CREATE TEMP TABLE t_fav (game_id INT PRIMARY KEY) WITHOUT ROWID;
CREATE TEMP TABLE t_cat_reserved (cat_id INT PRIMARY KEY) WITHOUT ROWID;
CREATE TEMP TABLE visible (game_key TEXT PRIMARY KEY) WITHOUT ROWID;
CREATE TEMP TABLE search (game_key TEXT PRIMARY KEY) WITHOUT ROWID;
CREATE TEMP TABLE t_play (game_key TEXT PRIMARY KEY, total_seconds REAL, last_played INT, sessions INT, played INT) WITHOUT ROWID;
CREATE TEMP TABLE t_source_prio (source TEXT PRIMARY KEY, priority INTEGER NOT NULL) WITHOUT ROWID;
CREATE TEMP TABLE t_set_field (field TEXT PRIMARY KEY) WITHOUT ROWID;
CREATE TEMP TABLE t_field_best (game_key TEXT NOT NULL, field TEXT NOT NULL, v_text TEXT, v_num REAL,
        PRIMARY KEY (game_key, field)) WITHOUT ROWID;
CREATE TEMP TABLE t_field_member (game_key TEXT NOT NULL, field TEXT NOT NULL, value TEXT NOT NULL,
        PRIMARY KEY (game_key, field, value)) WITHOUT ROWID;
CREATE TEMP VIEW v_game AS
SELECT g.game_key, g.id AS lutris_id, g.name, g.sort_name, g.runner, g.platform, g.store,
       g.installed, g.year, g.installed_at, g.cats_stale,
       CASE WHEN g.cats_stale = 1 THEN NULL ELSE g.id IN (SELECT game_id FROM t_fav) END AS favourite,
       CASE WHEN g.cats_stale = 1 THEN NULL ELSE g.id IN (SELECT game_id FROM t_hidden) END AS hidden
FROM t_game g;
";

/// The copy of the pga facts, one statement each (5.4). An uninstalled game (`installed` 0 or NULL,
/// Lutris blanks its runner) stays in `t_game` for its key and links and is never listed; an installed
/// game with an empty runner is skipped, as `Library` does. `year` and `installed_at` are known only as
/// a whole number above 0: Lutris saves `year = ''` for a game with no year (`game.py`), an INTEGER
/// column keeps that text, and text compares above every number in SQLite (review 1 of the build,
/// p4-rv1-code-1; `rules_year_empty_text_is_unknown`).
const PGA_STEPS: [&str; 5] = [
    "DELETE FROM t_game;
     INSERT INTO t_game
     SELECT g.id, i.game_key, g.name, COALESCE(NULLIF(g.sortname,''), g.name), NULLIF(g.runner,''), NULLIF(g.platform,''),
            COALESCE(NULLIF(g.service,''),'lutris'), COALESCE(g.installed,0),
            CASE WHEN typeof(g.year) = 'integer' AND g.year > 0 THEN g.year END,
            CASE WHEN typeof(g.installed_at) = 'integer' AND g.installed_at > 0 THEN g.installed_at END,
            i.cats_stale
     FROM main.game_identity i
     JOIN pga.games g ON i.source = 'lutris' AND i.state = 'active' AND g.id = CAST(i.source_id AS INTEGER)
     WHERE (COALESCE(g.installed,0) = 1 AND COALESCE(g.runner,'') <> '') OR COALESCE(g.installed,0) = 0;",
    // Lutris's games_categories has no key and no NOT NULL: t_link is a de-duplicated set
    "DELETE FROM t_link;
     INSERT OR IGNORE INTO t_link
     SELECT game_id, category_id FROM pga.games_categories WHERE game_id IS NOT NULL AND category_id IS NOT NULL;",
    "DELETE FROM t_hidden;
     INSERT OR IGNORE INTO t_hidden SELECT game_id FROM t_link WHERE cat_id IN (SELECT id FROM pga.categories WHERE name = '.hidden');",
    "DELETE FROM t_fav;
     INSERT OR IGNORE INTO t_fav SELECT game_id FROM t_link WHERE cat_id IN (SELECT id FROM pga.categories WHERE name = 'favorite');",
    "DELETE FROM t_cat_reserved;
     INSERT OR IGNORE INTO t_cat_reserved SELECT id FROM pga.categories WHERE name IN ('favorite','all');",
];

/// `t_play` from h3's `play` view (5.5): a Steam game's total, last-played date and `played` count only
/// from the source `steam` (`lco_masked_for_steam` is `lco_base::masked_for_steam`, D76); no console
/// session is unknown, never 0 (F4); Lutris's 0 with no start is `played = 0`.
const PLAY_STEPS: [&str; 2] = [
    "DELETE FROM t_play;",
    "INSERT INTO t_play (game_key, total_seconds, last_played, sessions, played)
     SELECT t.game_key, t.total_seconds, t.last_played, t.sessions,
            CASE WHEN t.masked THEN NULL
                 WHEN t.total_seconds > 0 OR t.last_played IS NOT NULL THEN 1
                 ELSE 0 END
     FROM (SELECT v.game_key AS game_key,
                  lco_masked_for_steam(v.runner, v.store, p.source) AS masked,
                  CASE WHEN lco_masked_for_steam(v.runner, v.store, p.source) THEN NULL ELSE p.total_seconds END AS total_seconds,
                  CASE WHEN lco_masked_for_steam(v.runner, v.store, p.source) THEN NULL ELSE p.last_played END AS last_played,
                  NULLIF(p.sessions, 0) AS sessions
           FROM t_game v
           LEFT JOIN main.play p ON p.game_key = v.game_key) t;",
];

/// `t_field_best` (5.4): override, then source priority, then the newest `as_of`, then the newest
/// `fetched_at` (as `protocol.md` 11.4), then the source name so a full tie is still one answer
/// (decision RU-8). A scalar text is known only when it has 1 to 200 characters (RU-9); a set field only as
/// a valid JSON array of at most 50 text members of at most 200 characters (r28-RQ-3); a number only
/// when it is a number.
const FIELD_BEST: &str = "DELETE FROM t_field_best;
INSERT INTO t_field_best
SELECT game_key, field, v_text, v_num FROM (
  SELECT f.game_key, f.field,
         CASE WHEN f.v_text IS NULL THEN NULL
              WHEN f.field IN (SELECT field FROM t_set_field) THEN
                   CASE WHEN json_valid(f.v_text) AND json_type(f.v_text) = 'array' AND json_array_length(f.v_text) <= 50
                             AND NOT EXISTS (SELECT 1 FROM json_each(f.v_text) e WHERE e.type <> 'text' OR length(e.value) > 200)
                        THEN f.v_text END
              WHEN length(f.v_text) BETWEEN 1 AND 200 THEN f.v_text END AS v_text,
         CASE WHEN f.v_num IS NOT NULL AND typeof(f.v_num) IN ('integer','real') THEN f.v_num END AS v_num,
         ROW_NUMBER() OVER (PARTITION BY f.game_key, f.field
                            ORDER BY f.override DESC, COALESCE(p.priority, 0) DESC, f.as_of DESC, f.fetched_at DESC, f.source) AS rn
  FROM main.field_value f JOIN t_game g ON g.game_key = f.game_key
       LEFT JOIN t_source_prio p ON p.source = f.source) WHERE rn = 1;";

const FIELD_MEMBER: &str = "DELETE FROM t_field_member;
INSERT OR IGNORE INTO t_field_member
SELECT b.game_key, b.field, j.value
FROM t_field_best b JOIN t_set_field s ON s.field = b.field, json_each(b.v_text) j
WHERE b.v_text IS NOT NULL;";

/// Where a build is; a test hook runs before each step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stage {
    /// Before the n-th copy statement of the pga facts (0 to 4).
    Pga(usize),
    /// Before the n-th statement of `t_play` (0 to 1).
    Play(usize),
    /// Before the n-th step of the field tables (0 to 3).
    Field(usize),
}

/// A test hook: it sees the connection inside the build's transaction (the temp tables as they are).
pub(crate) type Hook = Box<dyn FnMut(Stage, &Connection) -> std::result::Result<(), String> + Send>;

/// What identifies one state of pga.db (5.4, D63): the mtime and size of `pga.db` and `-wal` and
/// `PRAGMA pga.data_version`. The file change counter (header offset 24) is in it through
/// `data_version`: SQLite reads the counter at the start of every read transaction and moves
/// `data_version` when another connection, of any process, committed. The header is never read through
/// a file handle of our own: closing one drops every POSIX lock this process holds on pga.db, the
/// console's own pga writer's included (SQLite "How To Corrupt", 2.2; verification 1, defects-1).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PgaStamp {
    db: Option<(i128, u64)>,
    wal: Option<(i128, u64)>,
    data_version: i64,
}

/// How many times each table was built, and `t_game_gen`: for tests, the benches and the log.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BuildStats {
    pub pga_builds: u64,
    pub play_builds: u64,
    pub field_builds: u64,
    /// Moves only when the sorted `(game_key, runner, store)` of `t_game` changed (r28-RQ-2); brought up to
    /// date when `t_play` or the field tables are checked.
    pub t_game_gen: u64,
}

/// What [`QueryConn::refresh`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refresh {
    /// Nothing changed.
    Fresh,
    /// The pga tables were copied again.
    Rebuilt,
    /// The copy failed and was rolled back; the previous tables stay and [`QueryConn::last_error`] is
    /// set. The next try is on the next stamp change (no retry loop).
    Failed,
}

/// The answer of a list query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The game keys in list order; `more` when the limit cut the list.
    Rows { keys: Vec<String>, more: bool },
    /// The 250 ms budget ran out (5.4 step 5): the caller keeps the previous result and shows
    /// [`crate::text::TOO_SLOW`] on the rule.
    TooSlow,
}

/// Options of a list query, and of the groups, facets and counts of the same view (5.7: one list
/// predicate, so a count and the cards agree).
#[derive(Debug, Clone, Default)]
pub struct ListOpts {
    /// The Library setting "show hidden games".
    pub show_hidden: bool,
    /// `limit_n`; at most [`DEFAULT_LIMIT`].
    pub limit: Option<u32>,
    /// The tab the list is for (a category, Favourites) besides the rule.
    pub scope: Scope,
    /// The order; `None` is the name order (`v.sort_name COLLATE LCO_NAT`, then the key).
    pub sort: Option<crate::sort::SortKey>,
}

/// The tab a list, a group-by or a count is for, besides its rule (5.7). A category tab and its count
/// use the same join of `t_link` and `console_category` (the registry id), so they agree.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Scope {
    /// The whole Library.
    #[default]
    All,
    /// A category tab by its registry id (`console_category.id`).
    Category(i64),
    /// The built-in Favourites tab (the Lutris `favorite` link, `t_fav`).
    Favourites,
}

/// The answer of a query that runs under the 250 ms budget: its value, or "too slow" (5.4 step 5); the
/// caller keeps the previous result and shows [`crate::text::TOO_SLOW`].
#[derive(Debug, Clone, PartialEq)]
pub enum Timed<T> {
    Done(T),
    TooSlow,
}

impl<T> Timed<T> {
    /// The value, `None` when the query was too slow.
    pub fn done(self) -> Option<T> {
        match self {
            Timed::Done(v) => Some(v),
            Timed::TooSlow => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct FieldKey {
    epoch: i64,
    ext_gen: u64,
    t_game_gen: u64,
    set_fields: Vec<String>,
    prio: Vec<(String, i64)>,
}

/// One query connection. It belongs to one thread (`lco-query`); queries and builds never overlap.
pub struct QueryConn {
    pub(crate) conn: Connection,
    zone: Zone,
    pga_path: PathBuf,
    pub(crate) pga_key: Option<(PgaStamp, u64)>,
    pga_failed: Option<(PgaStamp, u64)>,
    last_error: Option<String>,
    t_game_hash: Option<u64>,
    /// The pga tables were copied since `t_game_gen` was last computed.
    t_game_dirty: bool,
    play_key: Option<(i64, u64)>,
    field_key: Option<FieldKey>,
    /// While a search is active (r28-RQ-5): a hash of the set of keys in `temp.search`, part of the cache
    /// key.
    pub(crate) search_hash: Option<u64>,
    stats: BuildStats,
    pub(crate) hook: Option<Hook>,
    /// The time source of [`BUILD_LIMIT`] (a test puts a clock it moves by hand here).
    pub(crate) build_clock: Arc<dyn Clock>,
}

impl QueryConn {
    /// Open state.db read-only, attach pga.db read-only as `pga`, register the functions and the
    /// collation, and create the empty temp tables. Nothing is copied until [`QueryConn::refresh`].
    pub fn open(state_db: &Path, pga_db: &Path, zone: Zone) -> Result<QueryConn> {
        let conn = Connection::open_with_flags(
            state_db,
            OpenFlags::SQLITE_OPEN_READ_ONLY
                | OpenFlags::SQLITE_OPEN_URI
                | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        conn.busy_timeout(Duration::from_millis(5000))?;
        register_functions(&conn, &zone)?;
        // the temp tables live in memory, not in a temp file: the commit of a pga copy is then about 20 us
        // instead of 150 (bench case pga_rebuild); this changes nothing of state.db or pga.db
        conn.pragma_update(None, "temp_store", "MEMORY")?;
        lco_state::db::attach_pga(&conn, pga_db, "pga")?;
        conn.execute_batch(TEMP_SCHEMA)?;
        Ok(QueryConn {
            conn,
            zone,
            pga_path: pga_db.to_path_buf(),
            pga_key: None,
            pga_failed: None,
            last_error: None,
            t_game_hash: None,
            t_game_dirty: false,
            play_key: None,
            field_key: None,
            search_hash: None,
            stats: BuildStats::default(),
            hook: None,
            build_clock: Arc::new(SystemClock::new()),
        })
    }

    /// The zone of `lco_date_start`, `lco_date_end` and the compile context.
    pub fn zone(&self) -> &Zone {
        &self.zone
    }

    /// The connection, for reads that are not rule queries (the ids of [`crate::Ids::load`]).
    pub fn conn(&self) -> &Connection {
        &self.conn
    }

    pub fn stats(&self) -> BuildStats {
        self.stats
    }

    /// The footer line and the failing statement of the last failed pga copy; cleared by a good copy.
    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    /// The state epoch (D71): `PRAGMA data_version` of state.db on this connection.
    pub fn state_epoch(&self) -> Result<i64> {
        Ok(self
            .conn
            .query_row("PRAGMA main.data_version", [], |r| r.get(0))?)
    }

    /// The pga stamp now.
    pub fn pga_stamp(&self) -> Result<PgaStamp> {
        let meta = |p: &Path| -> Option<(i128, u64)> {
            let m = std::fs::metadata(p).ok()?;
            let t = m.modified().ok()?;
            let ns = match t.duration_since(std::time::UNIX_EPOCH) {
                Ok(d) => d.as_nanos() as i128,
                Err(e) => -(e.duration().as_nanos() as i128),
            };
            Some((ns, m.len()))
        };
        let mut wal = self.pga_path.as_os_str().to_owned();
        wal.push("-wal");
        // stat only: no handle on pga.db is opened (and closed) outside SQLite
        let data_version = self
            .conn
            .query_row("PRAGMA pga.data_version", [], |r| r.get(0))?;
        Ok(PgaStamp {
            db: meta(&self.pga_path),
            wal: meta(Path::new(&wal)),
            data_version,
        })
    }

    /// Copy the pga facts again when the pga stamp or the identity epoch (`identity_gen`, the in-process
    /// counter `lco-library` bumps after an identity scan that wrote) changed. The copy is one read
    /// transaction; the stamp is read before and after it, and a change during the copy makes one more
    /// copy (D63).
    pub fn refresh(&mut self, identity_gen: u64) -> Result<Refresh> {
        let mut before = match self.pga_stamp() {
            Ok(s) => s,
            Err(e) => return Ok(self.fail(None, identity_gen, e)),
        };
        if self.pga_key.as_ref() == Some(&(before.clone(), identity_gen)) {
            return Ok(Refresh::Fresh);
        }
        if self.pga_failed.as_ref() == Some(&(before.clone(), identity_gen)) {
            return Ok(Refresh::Failed);
        }
        for again in [false, true] {
            if let Err(e) = self.copy_pga() {
                return Ok(self.fail(Some(before), identity_gen, e));
            }
            let after = match self.pga_stamp() {
                Ok(s) => s,
                Err(e) => return Ok(self.fail(None, identity_gen, e)),
            };
            if after == before || again {
                break;
            }
            before = after;
        }
        self.pga_key = Some((before, identity_gen));
        self.pga_failed = None;
        self.last_error = None;
        Ok(Refresh::Rebuilt)
    }

    fn fail(&mut self, stamp: Option<PgaStamp>, identity_gen: u64, e: Error) -> Refresh {
        tracing::warn!("{}: {e}", crate::text::REFRESH_FAILED);
        self.last_error = Some(format!("{}: {e}", crate::text::REFRESH_FAILED));
        self.pga_failed = stamp.map(|s| (s, identity_gen));
        Refresh::Failed
    }

    fn copy_pga(&mut self) -> Result<()> {
        let Self { conn, hook, .. } = self;
        let tx = conn.unchecked_transaction()?;
        for (i, step) in PGA_STEPS.iter().enumerate() {
            run_hook(hook, Stage::Pga(i), &tx, "the pga tables", step)?;
            tx.execute_batch(step).map_err(|e| Error::Build {
                table: "the pga tables",
                statement: first_line(step),
                message: e.to_string(),
            })?;
        }
        tx.commit()?;
        self.stats.pga_builds += 1;
        self.t_game_dirty = true;
        Ok(())
    }

    /// `t_game_gen` moves only when what `t_play` and `t_field_best` depend on changed (the sorted
    /// `(game_key, runner, store)` of `t_game`, r28-RQ-2). Computed when a lazy table is checked, not in
    /// the pga copy: the hash pass is about 0.7 ms at 5000 games and a copy for a Favourite or a Hide needs
    /// no lazy table at all.
    fn sync_t_game_gen(&mut self) -> Result<()> {
        if !self.t_game_dirty {
            return Ok(());
        }
        let mut h = DefaultHasher::new();
        let mut st = self
            .conn
            .prepare("SELECT game_key, runner, store FROM t_game ORDER BY game_key")?;
        let mut rows = st.query([])?;
        while let Some(r) = rows.next()? {
            r.get::<_, String>(0)?.hash(&mut h);
            r.get::<_, Option<String>>(1)?.hash(&mut h);
            r.get::<_, Option<String>>(2)?.hash(&mut h);
        }
        let hash = h.finish();
        drop(rows);
        drop(st);
        if self.t_game_hash != Some(hash) {
            self.t_game_hash = Some(hash);
            self.stats.t_game_gen += 1;
        }
        self.t_game_dirty = false;
        Ok(())
    }

    fn epoch(&self, name: &str) -> rusqlite::Result<i64> {
        self.conn
            .query_row("SELECT n FROM main.epoch WHERE name = ?1", [name], |r| {
                r.get(0)
            })
    }

    /// Build the lazily built tables a compiled rule needs, when their key changed (5.4, D71): `t_play` on
    /// (play epoch, `t_game_gen`), the field tables on (field epoch, `ext_prio_gen`, `t_game_gen`, the
    /// registry's set fields).
    pub fn ensure(
        &mut self,
        needs: Needs,
        registry: &Registry,
        ext: &dyn ExtFieldSource,
    ) -> Result<()> {
        if needs.play {
            self.ensure_play()?;
        }
        if needs.field {
            self.ensure_field(registry, ext)?;
        }
        Ok(())
    }

    /// What the lazy tables that `needs` names were last built for: `t_play`'s (play epoch, `t_game_gen`)
    /// and a hash of the field tables' key. Read inside each build with its rows, so a result-cache key
    /// that holds them names the table the query read (9; verification 2).
    pub(crate) fn build_keys(&self, needs: Needs) -> (Option<(i64, u64)>, Option<u64>) {
        let play = if needs.play { self.play_key } else { None };
        let field = if needs.field {
            self.field_key.as_ref().map(|k| {
                let mut h = DefaultHasher::new();
                k.hash(&mut h);
                h.finish()
            })
        } else {
            None
        };
        (play, field)
    }

    pub(crate) fn ensure_play(&mut self) -> Result<()> {
        self.sync_t_game_gen()?;
        let gen_ = self.stats.t_game_gen;
        if self.play_key == Some((self.epoch("play")?, gen_)) {
            return Ok(());
        }
        let epoch = self.limited("t_play", Self::build_play)?;
        self.play_key = Some((epoch, gen_));
        self.stats.play_builds += 1;
        Ok(())
    }

    /// Fill `t_play` in one transaction; the play epoch it was built for.
    fn build_play(&mut self) -> Result<i64> {
        let Self { conn, hook, .. } = self;
        let sp = conn.unchecked_transaction()?;
        // read inside the build, so the key and the rows come from one snapshot
        let epoch: i64 = sp.query_row("SELECT n FROM main.epoch WHERE name = 'play'", [], |r| {
            r.get(0)
        })?;
        for (i, step) in PLAY_STEPS.iter().enumerate() {
            run_hook(hook, Stage::Play(i), &sp, "t_play", step)?;
            sp.execute_batch(step).map_err(|e| Error::Build {
                table: "t_play",
                statement: first_line(step),
                message: e.to_string(),
            })?;
        }
        sp.commit()?;
        Ok(epoch)
    }

    fn ensure_field(&mut self, registry: &Registry, ext: &dyn ExtFieldSource) -> Result<()> {
        self.sync_t_game_gen()?;
        let mut prio: Vec<(String, i64)> = ext
            .source_priorities()
            .into_iter()
            .map(|p| (p.source, p.priority))
            .collect();
        prio.sort();
        let want = FieldKey {
            epoch: self.epoch("field")?,
            ext_gen: ext.generation(),
            t_game_gen: self.stats.t_game_gen,
            set_fields: registry
                .member_fields()
                .into_iter()
                .map(str::to_string)
                .collect(),
            prio,
        };
        if self.field_key.as_ref() == Some(&want) {
            return Ok(());
        }
        let key = self.limited("t_field_best", |q| q.build_field(want))?;
        self.field_key = Some(key);
        self.stats.field_builds += 1;
        Ok(())
    }

    /// Fill `t_source_prio`, `t_set_field`, `t_field_best` and `t_field_member` in one transaction; the
    /// key they were built for (`want` with the field epoch read inside the build).
    fn build_field(&mut self, want: FieldKey) -> Result<FieldKey> {
        let Self { conn, hook, .. } = self;
        let sp = conn.unchecked_transaction()?;
        let epoch: i64 =
            sp.query_row("SELECT n FROM main.epoch WHERE name = 'field'", [], |r| {
                r.get(0)
            })?;
        let key = FieldKey { epoch, ..want };
        let build = |e: rusqlite::Error, statement: &str| Error::Build {
            table: "t_field_best",
            statement: first_line(statement),
            message: e.to_string(),
        };
        run_hook(hook, Stage::Field(0), &sp, "t_field_best", "t_source_prio")?;
        // 'lutris' is the baseline source with priority 0; an extension's [metadata] priority wins
        sp.execute_batch(
            "DELETE FROM t_source_prio; INSERT INTO t_source_prio (source, priority) VALUES ('lutris', 0);",
        )
        .map_err(|e| build(e, "DELETE FROM t_source_prio"))?;
        for (source, p) in &key.prio {
            sp.execute(
                "INSERT OR REPLACE INTO t_source_prio (source, priority) VALUES (?1, ?2)",
                rusqlite::params![source, p],
            )
            .map_err(|e| build(e, "INSERT OR REPLACE INTO t_source_prio"))?;
        }
        run_hook(hook, Stage::Field(1), &sp, "t_field_best", "t_set_field")?;
        sp.execute_batch("DELETE FROM t_set_field;")
            .map_err(|e| build(e, "DELETE FROM t_set_field"))?;
        for f in &key.set_fields {
            sp.execute("INSERT OR IGNORE INTO t_set_field (field) VALUES (?1)", [f])
                .map_err(|e| build(e, "INSERT OR IGNORE INTO t_set_field"))?;
        }
        run_hook(hook, Stage::Field(2), &sp, "t_field_best", FIELD_BEST)?;
        sp.execute_batch(FIELD_BEST)
            .map_err(|e| build(e, FIELD_BEST))?;
        run_hook(hook, Stage::Field(3), &sp, "t_field_best", FIELD_MEMBER)?;
        sp.execute_batch(FIELD_MEMBER)
            .map_err(|e| build(e, FIELD_MEMBER))?;
        sp.commit()?;
        Ok(key)
    }

    /// Run a table build under the build limit of 9 (r28-RQ-10): a progress handler on the build clock
    /// stops it once it ran over [`BUILD_LIMIT`]; its transaction rolls back, the previous tables and
    /// their key stay, one line is logged and the answer is [`Error::BuildTooSlow`] (the caller shows
    /// "too slow" for that request; the next request tries the build again). Builds are never under the
    /// 250 ms query budget and never cancelled by a newer request.
    fn limited<T>(
        &mut self,
        table: &'static str,
        build: impl FnOnce(&mut Self) -> Result<T>,
    ) -> Result<T> {
        let over_limit = Arc::new(AtomicBool::new(false));
        {
            let flag = Arc::clone(&over_limit);
            let ck = Arc::clone(&self.build_clock);
            let start = ck.now();
            self.conn.progress_handler(
                BUILD_PROGRESS_OPS,
                Some(move || {
                    let over = ck.now().saturating_sub(start) > BUILD_LIMIT;
                    if over {
                        flag.store(true, Ordering::SeqCst);
                    }
                    over
                }),
            )?;
        }
        let res = build(self);
        self.conn.progress_handler(0, None::<fn() -> bool>)?;
        match res {
            Err(e) if over_limit.load(Ordering::SeqCst) => {
                tracing::warn!("building {table} took over {BUILD_LIMIT:?} and was stopped ({e})");
                Err(Error::BuildTooSlow { table })
            }
            r => r,
        }
    }

    /// The games for which a search is active (r28-RQ-5): the keys the Rust matcher accepted. They join
    /// the list predicate; [`QueryConn::clear_search`] ends it. The set of keys is part of
    /// [`QueryConn::cache_key`], so a new search text never gets the previous search's result.
    pub fn set_search(&mut self, keys: &[String]) -> Result<()> {
        fill_keys(&self.conn, "search", keys)?;
        let mut set: Vec<&String> = keys.iter().collect();
        set.sort();
        set.dedup();
        let mut h = DefaultHasher::new();
        set.hash(&mut h);
        self.search_hash = Some(h.finish());
        Ok(())
    }

    pub fn clear_search(&mut self) -> Result<()> {
        self.conn.execute_batch("DELETE FROM temp.search;")?;
        self.search_hash = None;
        Ok(())
    }

    /// The window of games the badges are asked for (5.8).
    pub fn set_visible(&mut self, keys: &[String]) -> Result<()> {
        fill_keys(&self.conn, "visible", keys)
    }

    /// Run a compiled rule over the Library list (5.4 steps 4 and 5): the list predicate, the scope, the
    /// rule, the sort of `opts` (5.7), `limit_n` or 5000 rows. The caller has called
    /// [`QueryConn::refresh`] and [`QueryConn::ensure`] for this rule (and for the sort field, which
    /// [`QueryConn::prepare`] does). The query is aborted when it runs over [`QUERY_BUDGET`] on `clock`;
    /// the connection stays usable.
    pub fn run(
        &mut self,
        c: &Compiled,
        opts: &ListOpts,
        clock: &Arc<dyn Clock>,
    ) -> Result<Outcome> {
        let mut params = c.params.clone();
        let from = self.view_from(&c.expr, opts, &mut params, "");
        let order = crate::sort::order_by(opts.sort.as_ref(), &mut params);
        self.run_select(&from, &order, params, opts.limit, clock)
    }

    /// The Hidden view (5.7, 6.6): a flat list of the installed hidden games and the stale ones, with no
    /// rule, no scope and no search; only the sort applies. Call [`QueryConn::refresh`] first.
    pub fn run_hidden(&mut self, clock: &Arc<dyn Clock>) -> Result<Outcome> {
        self.hidden_select(None, clock)
    }

    /// [`QueryConn::run_hidden`] in the order of `sort` (X on the Hidden view, 6.6). It builds the lazy
    /// tables the sort reads (`t_play` for Playtime and Last played, the field tables for a metadata
    /// field) when their key changed, as [`QueryConn::prepare`] does for a list. Call
    /// [`QueryConn::refresh`] first.
    pub fn run_hidden_sorted(
        &mut self,
        sort: Option<&crate::sort::SortKey>,
        registry: &Registry,
        ext: &dyn ExtFieldSource,
        clock: &Arc<dyn Clock>,
    ) -> Result<Outcome> {
        if let Some(s) = sort {
            self.ensure(s.needs(), registry, ext)?;
        }
        self.hidden_select(sort, clock)
    }

    fn hidden_select(
        &mut self,
        sort: Option<&crate::sort::SortKey>,
        clock: &Arc<dyn Clock>,
    ) -> Result<Outcome> {
        let mut params = Vec::new();
        let from = format!(
            "FROM t_game g JOIN v_game v ON v.lutris_id = g.id WHERE ({HIDDEN_VIEW_PREDICATE})"
        );
        let order = crate::sort::order_by(sort, &mut params);
        self.run_select(&from, &order, params, None, clock)
    }

    /// `FROM .. WHERE ..` of every query of one view (list, count, groups, facets): `t_game` as `g` with
    /// the list predicate, `v_game` as `v` with the scope and `expr`, and `join` (a member join of a set
    /// field, or nothing). Scope ids are bound to `params`.
    pub(crate) fn view_from(
        &self,
        expr: &str,
        opts: &ListOpts,
        params: &mut Vec<SqlValue>,
        join: &str,
    ) -> String {
        let pred = list_predicate(opts.show_hidden, self.search_hash.is_some());
        let scope = match opts.scope {
            Scope::All => "1".to_string(),
            Scope::Category(id) => {
                params.push(SqlValue::Integer(id));
                format!(
                    "EXISTS (SELECT 1 FROM t_link l JOIN console_category cc ON cc.lutris_id = l.cat_id WHERE l.game_id = g.id AND {} AND cc.id = ?{})",
                    crate::registry::CATEGORY_LIVE,
                    params.len()
                )
            }
            Scope::Favourites => "g.id IN (SELECT game_id FROM t_fav)".to_string(),
        };
        format!(
            "FROM t_game g JOIN v_game v ON v.lutris_id = g.id {join} WHERE ({pred}) AND ({scope}) AND ({expr})"
        )
    }

    fn run_select(
        &mut self,
        from: &str,
        order: &str,
        mut params: Vec<SqlValue>,
        limit: Option<u32>,
        clock: &Arc<dyn Clock>,
    ) -> Result<Outcome> {
        let limit = limit.unwrap_or(DEFAULT_LIMIT).min(DEFAULT_LIMIT);
        params.push(SqlValue::Integer(i64::from(limit) + 1));
        let sql = format!(
            "SELECT v.game_key {from} ORDER BY {order} LIMIT ?{}",
            params.len()
        );
        let res = self.timed(clock, |conn| {
            let mut st = conn.prepare(&sql)?;
            let rows = st.query_map(params_from_iter(params.iter()), |r| r.get::<_, String>(0))?;
            rows.collect::<rusqlite::Result<Vec<String>>>()
        })?;
        Ok(match res {
            Timed::Done(mut keys) => {
                let more = keys.len() > limit as usize;
                keys.truncate(limit as usize);
                Outcome::Rows { keys, more }
            }
            Timed::TooSlow => Outcome::TooSlow,
        })
    }

    /// Run `f` under the query budget of 5.4 step 5: a progress handler aborts it when `clock` passes
    /// [`QUERY_BUDGET`] since the start; the connection stays usable. Table builds are never run here.
    pub(crate) fn timed<T>(
        &mut self,
        clock: &Arc<dyn Clock>,
        f: impl FnOnce(&Connection) -> rusqlite::Result<T>,
    ) -> Result<Timed<T>> {
        let aborted = Arc::new(AtomicBool::new(false));
        {
            let flag = Arc::clone(&aborted);
            let ck = Arc::clone(clock);
            let start = clock.now();
            self.conn.progress_handler(
                PROGRESS_OPS,
                Some(move || {
                    let over = ck.now().saturating_sub(start) > QUERY_BUDGET;
                    if over {
                        flag.store(true, Ordering::SeqCst);
                    }
                    over
                }),
            )?;
        }
        let res = f(&self.conn);
        self.conn.progress_handler(0, None::<fn() -> bool>)?;
        match res {
            Ok(v) => Ok(Timed::Done(v)),
            Err(_) if aborted.load(Ordering::SeqCst) => Ok(Timed::TooSlow),
            Err(e) => Err(e.into()),
        }
    }

    /// N of the hint "N Steam games have no playtime yet and are not counted" (5.5): the Steam games
    /// (service or runner `steam`) of `t_game` whose total is unknown, an uninstalled one included
    /// (`rules_play_steam_uninstalled`; decision RU-10). Builds `t_play` when its key changed.
    pub fn steam_without_playtime(&mut self) -> Result<u64> {
        self.ensure_play()?;
        Ok(self.conn.query_row(
            "SELECT COUNT(*) FROM t_game g JOIN t_play p ON p.game_key = g.game_key WHERE (g.store = 'steam' OR g.runner = 'steam') AND p.total_seconds IS NULL",
            [],
            |r| r.get::<_, i64>(0),
        )? as u64)
    }

    /// The three-valued answer of a rule for every game of `t_game` (no list predicate), by key: the
    /// reference-model tests compare it with the Rust evaluator.
    #[cfg(test)]
    pub(crate) fn tristate(
        &self,
        c: &Compiled,
    ) -> Result<std::collections::BTreeMap<String, Option<bool>>> {
        let sql = format!("SELECT v.game_key, ({}) FROM v_game v", c.expr);
        let mut st = self.conn.prepare(&sql)?;
        let rows = st.query_map(params_from_iter(c.params.iter()), |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, Option<i64>>(1)?))
        })?;
        let mut out = std::collections::BTreeMap::new();
        for r in rows {
            let (k, v) = r?;
            out.insert(k, v.map(|x| x != 0));
        }
        Ok(out)
    }
}

fn run_hook(
    hook: &mut Option<Hook>,
    stage: Stage,
    conn: &Connection,
    table: &'static str,
    statement: &str,
) -> Result<()> {
    if let Some(h) = hook.as_mut() {
        h(stage, conn).map_err(|message| Error::Build {
            table,
            statement: first_line(statement),
            message,
        })?;
    }
    Ok(())
}

fn first_line(sql: &str) -> String {
    sql.trim().lines().next().unwrap_or_default().to_string()
}

fn fill_keys(conn: &Connection, table: &'static str, keys: &[String]) -> Result<()> {
    let (del, ins) = match table {
        "search" => (
            "DELETE FROM temp.search;",
            "INSERT OR IGNORE INTO temp.search (game_key) VALUES (?1)",
        ),
        _ => (
            "DELETE FROM temp.visible;",
            "INSERT OR IGNORE INTO temp.visible (game_key) VALUES (?1)",
        ),
    };
    let tx = conn.unchecked_transaction()?;
    tx.execute_batch(del)?;
    {
        let mut st = tx.prepare(ins)?;
        for k in keys {
            st.execute([k])?;
        }
    }
    tx.commit()?;
    Ok(())
}

fn text_arg(ctx: &Context<'_>, i: usize) -> Option<String> {
    match ctx.get_raw(i) {
        ValueRef::Text(t) => Some(String::from_utf8_lossy(t).into_owned()),
        ValueRef::Integer(n) => Some(n.to_string()),
        ValueRef::Real(r) => Some(r.to_string()),
        ValueRef::Null | ValueRef::Blob(_) => None,
    }
}

/// `fold(text)` (D44), `lco_date_start(text)` and `lco_date_end(text)` (5.2 "Dates"),
/// `lco_masked_for_steam(runner, store, source)` (5.5, D76) and the collation `LCO_NAT` (5.4).
fn register_functions(conn: &Connection, zone: &Zone) -> rusqlite::Result<()> {
    let flags = FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC;
    conn.create_scalar_function("fold", 1, flags, |ctx| {
        Ok(text_arg(ctx, 0).map(|t| lco_base::fold(&t)))
    })?;
    let z = zone.clone();
    conn.create_scalar_function("lco_date_start", 1, flags, move |ctx| {
        Ok(text_arg(ctx, 0).and_then(|t| z.period(&t)).map(|p| p.0))
    })?;
    let z = zone.clone();
    conn.create_scalar_function("lco_date_end", 1, flags, move |ctx| {
        Ok(text_arg(ctx, 0).and_then(|t| z.period(&t)).map(|p| p.1))
    })?;
    conn.create_scalar_function("lco_masked_for_steam", 3, flags, |ctx| {
        let runner = text_arg(ctx, 0).unwrap_or_default();
        let store = text_arg(ctx, 1).unwrap_or_default();
        let source = text_arg(ctx, 2);
        Ok(lco_base::masked_for_steam(
            &runner,
            &store,
            source.as_deref(),
        ))
    })?;
    conn.create_collation("LCO_NAT", lco_base::natural_cmp)?;
    Ok(())
}
