//! Identities and migrations against Lutris-shaped data read with the app's own `Library`
//! (`lco-core`): an uninstalled game (5.4, 4.7), a reused id while its facts are unknown (D64), and a
//! phase 2 HOME with synthetic older state.db versions (3.4, r6-SE-15).

use lco_core::library::{Game, Library};
use lco_core::paths::LutrisPaths;
use lco_state::db::{self, MIGRATIONS};
use lco_state::identity::{
    self, IdState, LUTRIS, LutrisFacts, LutrisFingerprint, STALE_NOTE, SourceRow,
    lutris_fingerprint,
};
use lco_state::{OpenOutcome, StateDb};
use rusqlite::{Connection, params};
use std::path::{Path, PathBuf};

/// Lutris 0.5.22's tables, the columns the console reads.
const PGA_SCHEMA: &str = "
    CREATE TABLE games (id INTEGER PRIMARY KEY, name TEXT, slug TEXT, installer_slug TEXT,
        parent_slug TEXT, platform TEXT, runner TEXT, executable TEXT, directory TEXT,
        updated DATETIME, lastplayed INTEGER, installed INTEGER, installed_at INTEGER,
        year INTEGER, configpath TEXT, has_custom_banner INTEGER, has_custom_icon INTEGER,
        has_custom_coverart_big INTEGER, playtime REAL, service TEXT, service_id TEXT,
        discord_id TEXT, sortname TEXT);
    CREATE TABLE service_games (id INTEGER PRIMARY KEY, service TEXT, appid TEXT, name TEXT,
        slug TEXT, icon TEXT, logo TEXT, url TEXT, details TEXT, lutris_slug TEXT);
    CREATE TABLE categories (id INTEGER PRIMARY KEY, name TEXT UNIQUE);
    CREATE TABLE games_categories (game_id INTEGER, category_id INTEGER);
    CREATE TABLE saved_searches (id INTEGER PRIMARY KEY, name TEXT UNIQUE, search TEXT);";

struct Pga {
    paths: LutrisPaths,
}

impl Pga {
    fn new(data_dir: &Path) -> Pga {
        std::fs::create_dir_all(data_dir).unwrap();
        let paths = LutrisPaths::for_data_dir(data_dir);
        Connection::open(&paths.pga_path)
            .unwrap()
            .execute_batch(PGA_SCHEMA)
            .unwrap();
        Pga { paths }
    }
    fn con(&self) -> Connection {
        Connection::open(&self.paths.pga_path).unwrap()
    }
    #[allow(clippy::too_many_arguments)]
    fn add(
        &self,
        id: i64,
        name: &str,
        slug: &str,
        runner: &str,
        cfg: &str,
        service: &str,
        service_id: &str,
    ) {
        self.con()
            .execute(
                "INSERT INTO games (id, name, slug, runner, platform, directory, installed, configpath,
                     playtime, lastplayed, service, service_id)
                 VALUES (?1, ?2, ?3, ?4, 'Linux', '/games', 1, ?5, 1.5, 1700000000, ?6, ?7)",
                params![id, name, slug, runner, cfg, service, service_id],
            )
            .unwrap();
    }
    fn link(&self, game: i64, category: &str) {
        let c = self.con();
        c.execute(
            "INSERT OR IGNORE INTO categories (name) VALUES (?1)",
            [category],
        )
        .unwrap();
        c.execute(
            "INSERT INTO games_categories (game_id, category_id) SELECT ?1, id FROM categories WHERE name=?2",
            params![game, category],
        )
        .unwrap();
    }
    fn exec(&self, sql: &str) {
        self.con().execute_batch(sql).unwrap();
    }
    fn load(&self) -> Library {
        Library::load(&self.paths).unwrap()
    }
}

/// The rows of a scan, as the console builds them (`lco-ui` `Identity::scan_state`).
fn source_rows(lib: &Library) -> Vec<SourceRow> {
    let n = lib.games().len();
    lib.games()
        .iter()
        .chain(lib.uninstalled())
        .enumerate()
        .map(|(i, g): (usize, &Game)| SourceRow {
            uninstalled: i >= n,
            source_id: g.id.to_string(),
            fingerprint: lutris_fingerprint(&LutrisFingerprint {
                configpath: &g.configpath,
                service: &g.service,
                service_id: &g.service_id,
                slug: &g.slug,
                runner: &g.runner,
            }),
            slug: g.slug.clone(),
            name: g.name.clone(),
            detail: g.configpath.clone(),
        })
        .collect()
}

fn scan(db: &StateDb, lib: &Library, now: i64) -> identity::Plan {
    let p = identity::scan(db, LUTRIS, &source_rows(lib), true, now).unwrap();
    assert!(!p.skipped);
    p
}

fn is_stale(db: &StateDb, key: &str) -> bool {
    identity::stale_keys(db, LUTRIS).unwrap().contains(key)
}

#[test]
fn identity_uninstalled_keeps_key() {
    let dir = tempfile::tempdir().unwrap();
    let pga = Pga::new(&dir.path().join("lutris"));
    pga.add(1, "Army of Two", "army", "wine", "army-1794921589", "", "");
    pga.add(2, "Halo", "halo", "linux", "halo-1700000000", "", "");
    pga.link(1, "RPG");
    let db = StateDb::open_memory().unwrap();
    let lib = pga.load();
    let k1 = scan(&db, &lib, 10).keys["1"].clone();
    let tag = db.create_tag("Co-op", "").unwrap();
    db.tag_game(&k1, tag).unwrap();
    db.set_status(&k1, Some("playing")).unwrap();
    // Lutris uninstalls it: the row stays with installed = 0 and no runner, the config name kept
    pga.exec("UPDATE games SET installed = 0, runner = '' WHERE id = 1");
    let lib = pga.load();
    assert!(
        lib.games().iter().all(|g| g.id != 1),
        "not in Library::games()"
    );
    assert!(
        lib.uninstalled().iter().any(|g| g.id == 1),
        "read as uninstalled"
    );
    let rpg_link = lco_core::categories::game_links(&pga.paths, 1).unwrap();
    assert_eq!(rpg_link.len(), 1, "its Lutris link is still there");
    // every later load: the same key, active (never `missing`), its tag and status kept
    for t in [20, 30, 40, 50] {
        let p = scan(&db, &lib, t);
        assert_eq!(p.keys["1"], k1);
        assert!(matches!(
            identity::state_of(&db.conn, &k1).unwrap(),
            Some(IdState::Active)
        ));
    }
    assert_eq!(db.game_tags(&k1).unwrap().len(), 1);
    assert_eq!(db.status_of(&k1).unwrap().as_deref(), Some("playing"));
    assert!(!is_stale(&db, &k1));
    // a reinstall under another runner and a new config name: the same key, not flagged
    pga.exec("UPDATE games SET installed = 1, runner = 'linux', configpath = 'army-1800000000' WHERE id = 1");
    let lib = pga.load();
    assert!(lib.games().iter().any(|g| g.id == 1));
    let p = scan(&db, &lib, 60);
    assert_eq!(p.keys["1"], k1);
    assert!(!is_stale(&db, &k1));
    assert_eq!(db.games_with_tag(tag).unwrap(), [k1]);
    assert_eq!(
        lco_core::categories::game_links(&pga.paths, 1).unwrap(),
        rpg_link
    );
}

#[test]
fn identity_stale_is_unknown() {
    let dir = tempfile::tempdir().unwrap();
    let pga = Pga::new(&dir.path().join("lutris"));
    for id in 1..=8 {
        pga.add(
            id,
            &format!("Game {id}"),
            &format!("g{id}"),
            "wine",
            &format!("g{id}-17000000{id}"),
            "",
            "",
        );
    }
    pga.link(7, "favorite");
    pga.link(7, ".hidden");
    pga.link(7, "RPG");
    let db = StateDb::open_memory().unwrap();
    let old = scan(&db, &pga.load(), 10).keys["7"].clone();
    // facts of a game that is not flagged: as pga.db says
    let facts = |lib: &Library, key: &str| {
        let g = lib.games().iter().find(|g| g.id == 7).unwrap();
        let cats = lco_core::categories::game_links(&pga.paths, 7).unwrap();
        LutrisFacts::read(is_stale(&db, key), g.favorite, g.hidden, cats)
    };
    let f = facts(&pga.load(), &old);
    assert_eq!((f.favourite, f.hidden), (Some(true), Some(true)));
    assert!(f.in_hidden_view() && !f.in_default_view() && f.note().is_none());
    // Lutris deletes game 7 and a new game takes the id (slug and config suffix differ): the link
    // rows still say favourite and hidden, but they belong to the old game
    pga.exec("UPDATE games SET name = 'Zelda', slug = 'zelda', configpath = 'zelda-1800000000' WHERE id = 7");
    let lib = pga.load();
    let p = scan(&db, &lib, 20);
    let new = p.keys["7"].clone();
    assert_ne!(new, old);
    assert!(!p.mass_reuse, "one id of eight");
    assert!(is_stale(&db, &new));
    // while the flag is set: favourite, hidden and the links are unknown, not 0 and not the old true
    let f = facts(&lib, &new);
    assert_eq!(
        f,
        LutrisFacts {
            favourite: None,
            hidden: None,
            categories: None
        }
    );
    assert!(!f.in_default_view(), "not in the default view");
    assert!(f.in_hidden_view(), "in the Hidden view");
    assert_eq!(f.note(), Some(STALE_NOTE));
    // the flag stays over later loads (only the clean-up or option B clears it)
    for t in [30, 40] {
        scan(&db, &lib, t);
        assert!(is_stale(&db, &new));
    }
    assert_eq!(
        identity::stale_category_ids(&db).unwrap(),
        [(new.clone(), 7)]
    );
    // cleared: the facts are what pga.db says again
    identity::clear_cats_stale(&db, &new).unwrap();
    let f = facts(&lib, &new);
    assert_eq!((f.favourite, f.hidden), (Some(true), Some(true)));
    assert!(f.note().is_none());
}

/// A phase 2 user's config.toml (the keys of `Config` at bf97005, as `toml::to_string_pretty`
/// wrote them, with the user's own values).
const PHASE2_CONFIG: &str = "output = \"DP-2\"
lutris_bin = \"\"
preset = \"dracula\"
renderer = \"\"
glyphs = \"xbox\"
show_hidden = true
library_sort = \"playtime\"
take_focus = true
";

/// A phase 2 HOME: `~/.config/lutris-console/config.toml`, Lutris's data with games of every kind,
/// and the console's backups folder with a pga.db copy (phase 2 backed up before its flag writes).
/// No state.db: phase 2 had none.
fn phase2_home(home: &Path) -> (PathBuf, Pga, PathBuf) {
    let cfg = home.join(".config/lutris-console/config.toml");
    std::fs::create_dir_all(cfg.parent().unwrap()).unwrap();
    std::fs::write(&cfg, PHASE2_CONFIG).unwrap();
    let pga = Pga::new(&home.join(".local/share/lutris"));
    pga.add(1, "Army of Two", "army", "wine", "army-1794921589", "", "");
    pga.add(2, "Halo", "halo", "linux", "halo-1700000000", "", "");
    pga.add(
        3,
        "Portal 2",
        "portal-2",
        "steam",
        "portal-2-1700000003",
        "steam",
        "620",
    );
    pga.add(
        4,
        "Old game",
        "old-game",
        "wine",
        "old-game-1690000000",
        "",
        "",
    );
    pga.exec("UPDATE games SET installed = 0, runner = '' WHERE id = 4");
    pga.link(1, "favorite");
    pga.link(2, ".hidden");
    pga.link(3, "Co-op");
    let data = home.join(".local/share/lutris-console");
    std::fs::create_dir_all(data.join("backups")).unwrap();
    std::fs::copy(
        &pga.paths.pga_path,
        data.join("backups/pga.db.20261101-120000"),
    )
    .unwrap();
    (cfg, pga, data)
}

/// Every file under `dir` with its bytes.
fn snapshot(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_owned()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                stack.push(p);
            } else {
                out.push((p.clone(), std::fs::read(&p).unwrap()));
            }
        }
    }
    out.sort();
    out
}

/// A state.db at `version`, filled the way that version's console filled it: identities with the
/// fingerprints of the time (`cfg:<config name>` before 0004, `slug:<slug>:<runner>` or
/// `svc:<service>:<id>` with the whole config name as `detail` at 0004), and from version 2 a tag
/// and a status on the first game.
fn older_state_db(path: &Path, version: usize, lib: &Library) {
    let c = Connection::open(path).unwrap();
    c.pragma_update(None, "foreign_keys", "ON").unwrap();
    for m in &MIGRATIONS[..version] {
        let tx = c.unchecked_transaction().unwrap();
        tx.execute_batch(m.2).unwrap();
        tx.commit().unwrap();
    }
    for g in lib.games().iter().chain(lib.uninstalled()) {
        let key = format!("g1-v{version}-{:012}", g.id);
        if version < 4 {
            c.execute(
                "INSERT INTO game_identity (game_key, source, source_id, fingerprint, slug, name, first_seen, last_seen)
                 VALUES (?1, 'lutris', ?2, ?3, ?4, ?5, 1, 1)",
                params![key, g.id.to_string(), format!("cfg:{}", g.configpath), g.slug, g.name],
            )
            .unwrap();
        } else {
            let fp = if g.service.is_empty() {
                format!("slug:{}:{}", g.slug, g.runner)
            } else {
                format!("svc:{}:{}", g.service, g.service_id)
            };
            c.execute(
                "INSERT INTO game_identity (game_key, source, source_id, fingerprint, slug, name, first_seen, last_seen, detail)
                 VALUES (?1, 'lutris', ?2, ?3, ?4, ?5, 1, 1, ?6)",
                params![key, g.id.to_string(), fp, g.slug, g.name, g.configpath],
            )
            .unwrap();
        }
    }
    if version >= 2 {
        let k = format!("g1-v{version}-{:012}", 1);
        c.execute("INSERT INTO tag (name) VALUES ('Co-op')", [])
            .unwrap();
        c.execute(
            "INSERT INTO game_tag (game_key, tag_id) VALUES (?1, last_insert_rowid())",
            [&k],
        )
        .unwrap();
        c.execute(
            "INSERT INTO game_state (game_key, completion_id)
             VALUES (?1, (SELECT id FROM completion_status WHERE key = 'beaten'))",
            [&k],
        )
        .unwrap();
    }
    if version >= 3 {
        c.execute(
            "INSERT INTO ext_kv (ext_id, key, value) VALUES ('lco.x', 'k', 'v')",
            [],
        )
        .unwrap();
    }
    assert_eq!(db::schema_version(&c).unwrap(), version as i64);
}

#[test]
fn migrate_phase2_home() {
    let home = tempfile::tempdir().unwrap();
    let (cfg, pga, data) = phase2_home(home.path());
    let lutris_before = snapshot(&pga.paths.data_dir);
    let backups_before = snapshot(&data.join("backups"));
    // today's config code reads the phase 2 file as it is
    let c = lco_core::config::Config::load_from(&cfg).unwrap();
    assert_eq!(
        (c.output.as_str(), c.glyphs.as_str(), c.show_hidden),
        ("DP-2", "xbox", true)
    );
    assert!(
        !c.clean_stale_categories,
        "a key phase 2 never wrote gets its default"
    );

    // the first phase 4 start: the app lock in the data folder, a new state.db, keys for every game
    let lib = pga.load();
    assert_eq!((lib.games().len(), lib.uninstalled().len()), (3, 1));
    {
        let lock = lco_state::applock::AppLock::take(&data)
            .unwrap()
            .expect("the lock is free");
        let db = StateDb::open(&data.join("state.db")).unwrap();
        assert_eq!(db.outcome, OpenOutcome::Fresh);
        assert_eq!(db.version().unwrap(), db::LATEST);
        let p = scan(&db, &lib, 100);
        assert_eq!(p.keys.len(), 4, "installed and uninstalled games");
        assert!(p.keys.values().all(|k| k.starts_with("g1-")));
        drop(db);
        drop(lock);
    }
    assert_eq!(
        std::fs::read_to_string(&cfg).unwrap(),
        PHASE2_CONFIG,
        "config.toml untouched"
    );
    assert_eq!(
        snapshot(&pga.paths.data_dir),
        lutris_before,
        "Lutris's folder untouched"
    );
    assert_eq!(
        snapshot(&data.join("backups")),
        backups_before,
        "the phase 2 backups untouched"
    );
    let names: Vec<String> = std::fs::read_dir(&data)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.starts_with("state.db.bak"))
        .collect();
    assert!(names.is_empty(), "a new file needs no copy: {names:?}");

    // synthetic older state.db versions in the same HOME: each migrates and keeps every key
    for version in 1..=4usize {
        let state = data.join(format!("v{version}/state.db"));
        std::fs::create_dir_all(state.parent().unwrap()).unwrap();
        older_state_db(&state, version, &lib);
        let db = StateDb::open(&state).unwrap();
        assert_eq!(
            db.outcome,
            OpenOutcome::Migrated {
                from: version as i64,
                to: db::LATEST
            },
            "version {version}"
        );
        assert!(
            state
                .with_file_name(format!("state.db.bak-v{version}"))
                .exists()
        );
        let p = scan(&db, &lib, 200);
        for g in lib.games().iter().chain(lib.uninstalled()) {
            assert_eq!(
                p.keys[&g.id.to_string()],
                format!("g1-v{version}-{:012}", g.id),
                "version {version}, game {}",
                g.name
            );
        }
        let k1 = format!("g1-v{version}-{:012}", 1);
        if version >= 2 {
            assert_eq!(db.game_tags(&k1).unwrap().len(), 1, "version {version}");
            assert_eq!(db.status_of(&k1).unwrap().as_deref(), Some("beaten"));
        }
        if version >= 3 {
            let v: String = db
                .conn
                .query_row("SELECT value FROM ext_kv WHERE ext_id = 'lco.x'", [], |r| {
                    r.get(0)
                })
                .unwrap();
            assert_eq!(v, "v");
        }
        assert!(
            identity::stale_keys(&db, LUTRIS).unwrap().is_empty(),
            "version {version}: nothing flagged"
        );
        assert!(db::foreign_key_problems(&db.conn).unwrap().is_empty());
    }
    assert_eq!(std::fs::read_to_string(&cfg).unwrap(), PHASE2_CONFIG);
    assert_eq!(snapshot(&pga.paths.data_dir), lutris_before);
}
