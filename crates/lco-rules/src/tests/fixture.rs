//! Test worlds: a state.db made from `docs/state-db/0001` to `0005` with plain rusqlite (spec 12.1: until
//! data's migration runner is merged) and a pga.db with the schema Lutris creates
//! (`lutris/database/schema.py`). Everything lives in a temp folder; nothing of the user is read.

use crate::compile::{CompileCtx, Compiled, compile};
use crate::conn::{Clock, ListOpts, Outcome, QueryConn, SystemClock};
use crate::dates::Zone;
use crate::ids::Ids;
use crate::query::{Facet, Grouped};
use crate::registry::testing::FakeExt;
use crate::registry::{FieldDef, Registry, RegistryInputs};
use crate::sort::Sort;
use lco_base::{CustomFieldDef, CustomKind};
use rusqlite::{Connection, OptionalExtension, params};
use std::path::PathBuf;
use std::sync::Arc;

const MIGRATIONS: [&str; 5] = [
    include_str!("../../../../docs/state-db/0001_init.sql"),
    include_str!("../../../../docs/state-db/0002_organizing.sql"),
    include_str!("../../../../docs/state-db/0003_extensions.sql"),
    include_str!("../../../../docs/state-db/0004_hardening.sql"),
    include_str!("../../../../docs/state-db/0005_phase4.sql"),
];

/// The pga.db schema as Lutris 0.5.x creates it (`lutris/database/schema.py`): `games_categories` has no
/// key, no index and no NOT NULL.
pub const PGA_SCHEMA: &str = "
CREATE TABLE games (id INTEGER PRIMARY KEY, name TEXT, sortname TEXT, slug TEXT, installer_slug TEXT,
    parent_slug TEXT, platform TEXT, runner TEXT, executable TEXT, directory TEXT, updated DATETIME,
    lastplayed INTEGER, installed INTEGER, installed_at INTEGER, year INTEGER, configpath TEXT,
    has_custom_banner INTEGER, has_custom_icon INTEGER, has_custom_coverart_big INTEGER, playtime REAL,
    service TEXT, service_id TEXT, discord_id TEXT);
CREATE TABLE service_games (id INTEGER PRIMARY KEY, service TEXT, appid TEXT, name TEXT, slug TEXT,
    icon TEXT, logo TEXT, url TEXT, details TEXT, lutris_slug TEXT);
CREATE TABLE sources (id INTEGER PRIMARY KEY, uri TEXT UNIQUE);
CREATE TABLE categories (id INTEGER PRIMARY KEY, name TEXT UNIQUE);
CREATE TABLE games_categories (game_id INTEGER, category_id INTEGER);
CREATE TABLE saved_searches (id INTEGER PRIMARY KEY, name TEXT UNIQUE, search TEXT);";

/// One fixture game: a pga `games` row and its active identity.
#[derive(Debug, Clone)]
pub struct G {
    pub id: i64,
    pub name: String,
    pub sortname: Option<String>,
    /// As Lutris stores it (`''` after an uninstall).
    pub runner: Option<String>,
    pub platform: Option<String>,
    pub service: Option<String>,
    pub installed: Option<i64>,
    pub year: Option<i64>,
    pub installed_at: Option<i64>,
    /// `games.playtime`, hours.
    pub playtime: Option<f64>,
    pub lastplayed: Option<i64>,
    pub cats_stale: bool,
    /// Make an active identity (else the game has none and is in no table).
    pub identity: bool,
}

impl G {
    pub fn new(id: i64, name: &str, runner: &str) -> G {
        G {
            id,
            name: name.into(),
            sortname: None,
            runner: Some(runner.into()),
            platform: Some("Linux".into()),
            service: None,
            installed: Some(1),
            year: None,
            installed_at: None,
            playtime: None,
            lastplayed: None,
            cats_stale: false,
            identity: true,
        }
    }

    pub fn key(&self) -> String {
        key(self.id)
    }

    pub fn service(mut self, s: &str) -> G {
        self.service = Some(s.into());
        self
    }

    pub fn play(mut self, hours: f64, last: Option<i64>) -> G {
        self.playtime = Some(hours);
        self.lastplayed = last;
        self
    }

    pub fn uninstalled(mut self) -> G {
        self.installed = Some(0);
        self.runner = Some(String::new());
        self
    }
}

/// The game key of a fixture game.
pub fn key(id: i64) -> String {
    format!("k{id}")
}

/// A test world.
pub struct Fx {
    /// Kept so the folder lives as long as the world.
    pub _dir: tempfile::TempDir,
    pub state: PathBuf,
    pub pga: PathBuf,
    /// A writer of state.db (as the console's one writer connection).
    pub w: Connection,
    /// A writer of pga.db (as Lutris).
    pub lutris: Connection,
    pub ext: Arc<FakeExt>,
    pub zone: Zone,
    pub now: i64,
    pub identity_gen: u64,
    names: std::collections::HashMap<String, String>,
}

/// 2026-11-21 12:00 at UTC+3.
pub const NOW: i64 = 1_795_219_200 + 9 * 3600;

impl Fx {
    pub fn new(games: &[G]) -> Fx {
        Self::with_zone(games, Zone::fixed_hours(3))
    }

    pub fn with_zone(games: &[G], zone: Zone) -> Fx {
        let dir = tempfile::tempdir().unwrap();
        let state = dir.path().join("state.db");
        let pga = dir.path().join("pga.db");
        let lutris = Connection::open(&pga).unwrap();
        lutris.execute_batch(PGA_SCHEMA).unwrap();
        let w = Connection::open(&state).unwrap();
        let _: String = w
            .query_row("PRAGMA journal_mode = WAL", [], |r| r.get(0))
            .unwrap();
        w.pragma_update(None, "foreign_keys", "ON").unwrap();
        for sql in &MIGRATIONS[..4] {
            let tx = w.unchecked_transaction().unwrap();
            tx.execute_batch(sql).unwrap();
            tx.commit().unwrap();
        }
        let mut fx = Fx {
            _dir: dir,
            state,
            pga,
            w,
            lutris,
            ext: Arc::new(FakeExt::default()),
            zone,
            now: NOW,
            identity_gen: 1,
            names: Default::default(),
        };
        for g in games {
            fx.add_game(g);
        }
        // h3's real baseline (lco-state `set_lutris_baseline`) writes the Lutris play numbers while the file
        // is at version 4; after the data merge (LATEST = 5) it runs after 0005 instead
        let baseline = |fx: &Fx| {
            let db = lco_state::StateDb::open_no_migrate(&fx.state, false).unwrap();
            for g in games.iter().filter(|g| g.identity) {
                db.set_lutris_baseline(&g.key(), g.playtime.unwrap_or(0.0), g.lastplayed, 1)
                    .unwrap();
            }
        };
        if lco_state::db::LATEST == 4 {
            baseline(&fx);
            fx.migrate_0005();
        } else {
            fx.migrate_0005();
            baseline(&fx);
        }
        fx
    }

    fn migrate_0005(&self) {
        let tx = self.w.unchecked_transaction().unwrap();
        tx.execute_batch(MIGRATIONS[4]).unwrap();
        tx.commit().unwrap();
    }

    pub fn add_game(&mut self, g: &G) {
        self.lutris
            .execute(
                "INSERT INTO games (id, name, sortname, slug, platform, runner, installed, installed_at, year, playtime,
                    lastplayed, service, configpath) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)",
                params![
                    g.id,
                    g.name,
                    g.sortname,
                    format!("slug-{}", g.id),
                    g.platform,
                    g.runner,
                    g.installed,
                    g.installed_at,
                    g.year,
                    g.playtime,
                    g.lastplayed,
                    g.service,
                    format!("game-{}", g.id)
                ],
            )
            .unwrap();
        if g.identity {
            self.w
                .execute(
                    "INSERT INTO game_identity (game_key, source, source_id, fingerprint, slug, name, first_seen, last_seen,
                        state, cats_stale) VALUES (?1, 'lutris', ?2, ?3, ?4, ?5, 1, 1, 'active', ?6)",
                    params![
                        g.key(),
                        g.id.to_string(),
                        format!("slug:slug-{}", g.id),
                        format!("slug-{}", g.id),
                        g.name,
                        i64::from(g.cats_stale)
                    ],
                )
                .unwrap();
        }
        self.names.insert(g.key(), g.name.clone());
    }

    /// A pga category and its registry row (origin lutris); returns the registry id.
    pub fn category(&self, pga_id: i64, name: &str) -> i64 {
        self.lutris
            .execute(
                "INSERT INTO categories (id, name) VALUES (?1, ?2)",
                params![pga_id, name],
            )
            .unwrap();
        if name.starts_with('.') || name == "favorite" || name == "all" {
            return 0;
        }
        self.w
            .execute(
                "INSERT INTO console_category (name, lutris_name, name_fold, lutris_id, origin, created_at)
                 VALUES (?1, ?1, ?2, ?3, 'lutris', 1)",
                params![name, lco_base::fold(name), pga_id],
            )
            .unwrap();
        self.w.last_insert_rowid()
    }

    /// A raw link row, as Lutris's `add_game_to_category` writes it (no check, NULLs allowed).
    pub fn link(&self, game: Option<i64>, cat: Option<i64>) {
        self.lutris
            .execute(
                "INSERT INTO games_categories (game_id, category_id) VALUES (?1, ?2)",
                params![game, cat],
            )
            .unwrap();
    }

    pub fn tag(&self, name: &str) -> i64 {
        self.w
            .execute(
                "INSERT INTO tag (name, name_fold) VALUES (?1, ?2)",
                params![name, lco_base::fold(name)],
            )
            .unwrap();
        self.w.last_insert_rowid()
    }

    pub fn tag_game(&self, id: i64, tag: i64) {
        self.w
            .execute(
                "INSERT INTO game_tag (game_key, tag_id) VALUES (?1, ?2)",
                params![key(id), tag],
            )
            .unwrap();
    }

    fn state_row(&self, id: i64) {
        self.w
            .execute(
                "INSERT OR IGNORE INTO game_state (game_key) VALUES (?1)",
                [key(id)],
            )
            .unwrap();
    }

    pub fn status(&self, id: i64, status_key: &str) {
        self.state_row(id);
        self.w
            .execute(
                "UPDATE game_state SET completion_id = (SELECT id FROM completion_status WHERE key = ?2) WHERE game_key = ?1",
                params![key(id), status_key],
            )
            .unwrap();
    }

    pub fn rating(&self, id: i64, r: f64) {
        self.state_row(id);
        self.w
            .execute(
                "UPDATE game_state SET user_rating = ?2 WHERE game_key = ?1",
                params![key(id), r],
            )
            .unwrap();
    }

    pub fn custom_def(&self, fkey: &str, kind: &str, options: &[&str]) -> i64 {
        let opts = serde_json::to_string(options).unwrap();
        self.w
            .execute(
                "INSERT INTO custom_field_def (key, label, type, options, show_in_filters, sort) VALUES (?1, ?1, ?2, ?3, 1, 0)",
                params![fkey, kind, opts],
            )
            .unwrap();
        self.w.last_insert_rowid()
    }

    /// Move up and Move down (6.12): the `sort` of a custom field definition.
    pub fn custom_sort(&self, def: i64, sort: i64) {
        self.w
            .execute(
                "UPDATE custom_field_def SET sort = ?2 WHERE id = ?1",
                params![def, sort],
            )
            .unwrap();
    }

    pub fn custom_text(&self, id: i64, def: i64, v: &str) {
        self.w
            .execute(
                "INSERT OR REPLACE INTO custom_field_val (game_key, field_id, v_text) VALUES (?1, ?2, ?3)",
                params![key(id), def, v],
            )
            .unwrap();
    }

    pub fn custom_num(&self, id: i64, def: i64, v: f64) {
        self.w
            .execute(
                "INSERT OR REPLACE INTO custom_field_val (game_key, field_id, v_num) VALUES (?1, ?2, ?3)",
                params![key(id), def, v],
            )
            .unwrap();
    }

    pub fn custom_multi(&self, id: i64, def: i64, v: &str) {
        self.w
            .execute(
                "INSERT INTO custom_field_multi (game_key, field_id, value) VALUES (?1, ?2, ?3)",
                params![key(id), def, v],
            )
            .unwrap();
    }

    /// The custom field definitions as `StateDb::custom_field_defs` (data) returns them: ORDER BY sort, id.
    pub fn custom_defs(&self) -> Vec<CustomFieldDef> {
        let mut st = self
            .w
            .prepare("SELECT id, key, label, type, options, show_in_filters, sort FROM custom_field_def ORDER BY sort, id")
            .unwrap();
        st.query_map([], |r| {
            let kind = match r.get::<_, String>(3)?.as_str() {
                "text" => CustomKind::Text,
                "number" => CustomKind::Number,
                "bool" => CustomKind::Bool,
                "date" => CustomKind::Date,
                "enum" => CustomKind::Enum,
                "multi_enum" => CustomKind::MultiEnum,
                "rating" => CustomKind::Rating,
                _ => CustomKind::Duration,
            };
            Ok(CustomFieldDef {
                id: r.get(0)?,
                key: r.get(1)?,
                label: r.get(2)?,
                kind,
                options: serde_json::from_str(&r.get::<_, String>(4)?).unwrap_or_default(),
                show_in_filters: r.get::<_, i64>(5)? != 0,
                sort: r.get(6)?,
            })
        })
        .unwrap()
        .map(Result::unwrap)
        .collect()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn field_value(
        &self,
        id: i64,
        field: &str,
        source: &str,
        text: Option<&str>,
        num: Option<f64>,
        over: bool,
        as_of: Option<i64>,
        fetched: i64,
    ) {
        self.w
            .execute(
                "INSERT OR REPLACE INTO field_value (game_key, field, source, v_text, v_num, override, fetched_at, as_of)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![key(id), field, source, text, num, i64::from(over), fetched, as_of],
            )
            .unwrap();
    }

    pub fn play_external(&self, id: i64, total: i64, last: Option<i64>, source: &str) {
        self.w
            .execute(
                "INSERT INTO play_external (game_key, total_seconds, last_played, source, fetched_at) VALUES (?1, ?2, ?3, ?4, 1)
                 ON CONFLICT(game_key) DO UPDATE SET total_seconds = ?2, last_played = ?3, source = ?4",
                params![key(id), total, last, source],
            )
            .unwrap();
    }

    pub fn session(&self, id: i64, started: i64, secs: i64) {
        self.w
            .execute(
                "INSERT INTO play_session (game_key, started, ended, seconds_active) VALUES (?1, ?2, ?3, ?4)",
                params![key(id), started, started + secs, secs],
            )
            .unwrap();
    }

    pub fn epoch(&self, name: &str) -> i64 {
        self.w
            .query_row("SELECT n FROM epoch WHERE name = ?1", [name], |r| r.get(0))
            .unwrap()
    }

    pub fn registry(&self) -> Registry {
        Registry::build(&RegistryInputs {
            custom: &self.custom_defs(),
            ext: self.ext.as_ref(),
        })
    }

    pub fn registry_with(&self, extra: Vec<FieldDef>) -> Registry {
        Registry::build_with_extra(
            &RegistryInputs {
                custom: &self.custom_defs(),
                ext: self.ext.as_ref(),
            },
            extra,
        )
    }

    pub fn q(&self) -> QueryConn {
        QueryConn::open(&self.state, &self.pga, self.zone.clone()).unwrap()
    }

    pub fn compile_on(&self, q: &QueryConn, reg: &Registry, rule: &str) -> Compiled {
        let ids = Ids::load(q.conn()).unwrap();
        let ctx = CompileCtx {
            zone: &self.zone,
            now: self.now,
            ids: &ids,
        };
        compile(rule, reg, &ctx)
    }

    /// refresh, ensure, run: the names of the listed games in list order.
    pub fn list_with(
        &self,
        q: &mut QueryConn,
        reg: &Registry,
        rule: &str,
        opts: ListOpts,
    ) -> Vec<String> {
        let c = q
            .prepare(
                rule,
                reg,
                self.ext.as_ref(),
                self.identity_gen,
                self.now,
                &opts,
            )
            .unwrap();
        match q.run(&c, &opts, &clock()).unwrap() {
            Outcome::Rows { keys, .. } => self.names_of(&keys),
            Outcome::TooSlow => panic!("too slow"),
        }
    }

    /// The list in the order of `sort` (a [`Sort`] resolved against `reg`).
    pub fn sorted(
        &self,
        q: &mut QueryConn,
        reg: &Registry,
        rule: &str,
        sort: &Sort,
        show_hidden: bool,
    ) -> Vec<String> {
        let opts = ListOpts {
            show_hidden,
            sort: Some(sort.resolve(reg)),
            ..ListOpts::default()
        };
        self.list_with(q, reg, rule, opts)
    }

    /// The count of a rule with `opts`.
    pub fn count(&self, q: &mut QueryConn, reg: &Registry, rule: &str, opts: &ListOpts) -> u64 {
        let c = q
            .prepare(
                rule,
                reg,
                self.ext.as_ref(),
                self.identity_gen,
                self.now,
                opts,
            )
            .unwrap();
        q.count(&c, opts, &clock())
            .unwrap()
            .done()
            .expect("in time")
    }

    /// The groups of a rule by `field`, as (title, names in list order).
    pub fn groups(
        &self,
        q: &mut QueryConn,
        reg: &Registry,
        rule: &str,
        field: &str,
        opts: &ListOpts,
    ) -> Vec<(String, Vec<String>)> {
        self.grouped(q, reg, rule, field, opts)
            .groups
            .iter()
            .map(|g| (g.title.clone(), self.names_of(&g.keys)))
            .collect()
    }

    pub fn grouped(
        &self,
        q: &mut QueryConn,
        reg: &Registry,
        rule: &str,
        field: &str,
        opts: &ListOpts,
    ) -> Grouped {
        let c = q
            .prepare(
                rule,
                reg,
                self.ext.as_ref(),
                self.identity_gen,
                self.now,
                opts,
            )
            .unwrap();
        q.groups(&c, field, reg, self.ext.as_ref(), opts, &clock())
            .unwrap()
            .done()
            .expect("in time")
    }

    /// The facets of a rule for `fields`.
    pub fn facets(
        &self,
        q: &mut QueryConn,
        reg: &Registry,
        rule: &str,
        fields: &[&str],
        opts: &ListOpts,
    ) -> Vec<Facet> {
        q.refresh(self.identity_gen).unwrap();
        q.facets(
            rule,
            fields,
            None,
            reg,
            self.ext.as_ref(),
            self.now,
            opts,
            &clock(),
        )
        .unwrap()
        .done()
        .expect("in time")
    }

    /// Link a game to the pga category `.hidden` (id 2, made by the first call).
    pub fn hide(&self, id: i64) {
        self.reserved(2, ".hidden");
        self.link(Some(id), Some(2));
    }

    /// Link a game to the pga category `favorite` (id 1, made by the first call).
    pub fn favourite(&self, id: i64) {
        self.reserved(1, "favorite");
        self.link(Some(id), Some(1));
    }

    /// The pga category `all` (id 3), which Lutris's uncategorized query and the reserved names skip.
    pub fn reserved_all(&self) {
        self.reserved(3, "all");
    }

    pub fn reserved(&self, pga_id: i64, name: &str) {
        self.lutris
            .execute(
                "INSERT OR IGNORE INTO categories (id, name) VALUES (?1, ?2)",
                params![pga_id, name],
            )
            .unwrap();
    }

    pub fn list(&self, q: &mut QueryConn, reg: &Registry, rule: &str) -> Vec<String> {
        self.list_with(q, reg, rule, ListOpts::default())
    }

    /// The names of the listed games, sorted (for set comparisons).
    pub fn set(&self, q: &mut QueryConn, reg: &Registry, rule: &str) -> Vec<String> {
        let mut v = self.list(q, reg, rule);
        v.sort();
        v
    }

    pub fn names_of(&self, keys: &[String]) -> Vec<String> {
        keys.iter()
            .map(|k| self.names.get(k).cloned().unwrap_or_else(|| k.clone()))
            .collect()
    }

    /// A stored rule's text, for the byte-identical checks of 5.6.
    pub fn stored(&self, sql: &str, id: i64) -> Option<String> {
        self.w
            .query_row(sql, [id], |r| r.get(0))
            .optional()
            .unwrap()
    }
}

/// The real clock, as the query thread uses it.
pub fn clock() -> Arc<dyn Clock> {
    Arc::new(SystemClock::new())
}

/// (label, count) of every row of a facet, the Unknown row as `("?", n)`.
pub fn facet_rows(f: &Facet) -> Vec<(String, u64)> {
    f.values
        .iter()
        .map(|v| {
            if v.unknown {
                ("?".to_string(), v.count)
            } else {
                (v.label.clone(), v.count)
            }
        })
        .collect()
}

/// `(title, names)` pairs from `&str`s.
pub fn gs(v: &[(&str, &[&str])]) -> Vec<(String, Vec<String>)> {
    v.iter()
        .map(|(t, n)| (t.to_string(), n.iter().map(|s| s.to_string()).collect()))
        .collect()
}

/// A leaf.
pub fn leaf(field: &str, op: &str, value: serde_json::Value) -> serde_json::Value {
    serde_json::json!({"field": field, "op": op, "value": value})
}

/// `{"v":1,"all":[...]}` as text.
pub fn all(nodes: Vec<serde_json::Value>) -> String {
    serde_json::json!({"v": 1, "all": nodes}).to_string()
}

/// One leaf as a whole rule.
pub fn one(field: &str, op: &str, value: serde_json::Value) -> String {
    all(vec![leaf(field, op, value)])
}

/// Sorted owned strings.
pub fn names(v: &[&str]) -> Vec<String> {
    let mut v: Vec<String> = v.iter().map(|s| s.to_string()).collect();
    v.sort();
    v
}
