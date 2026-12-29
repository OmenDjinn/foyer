use super::*;
use rusqlite::params;

/// Schema as Lutris 0.5.22 creates it (columns we do not read are left out).
const SCHEMA: &str = "
    CREATE TABLE games (id INTEGER PRIMARY KEY, name TEXT, slug TEXT, platform TEXT,
        runner TEXT, directory TEXT, lastplayed INTEGER, installed INTEGER,
        playtime REAL, service TEXT, service_id TEXT);
    CREATE TABLE service_games (id INTEGER PRIMARY KEY, service TEXT, appid TEXT,
        name TEXT, slug TEXT);
    CREATE TABLE categories (id INTEGER PRIMARY KEY, name TEXT UNIQUE);
    CREATE TABLE games_categories (game_id INTEGER, category_id INTEGER);";

fn make_db(dir: &Path) -> Connection {
    let con = Connection::open(dir.join("pga.db")).unwrap();
    con.execute_batch(SCHEMA).unwrap();
    con
}

#[allow(clippy::too_many_arguments)]
fn add(
    con: &Connection,
    id: i64,
    name: &str,
    runner: Option<&str>,
    installed: i64,
    last: Option<i64>,
    play: Option<f64>,
    service: &str,
    sid: &str,
) {
    con.execute(
        "INSERT INTO games (id,name,slug,platform,runner,directory,lastplayed,installed,playtime,service,service_id) \
         VALUES (?1,?2,?3,'Linux',?4,'/d',?5,?6,?7,?8,?9)",
        params![id, name, name.to_lowercase().replace(' ', "-"), runner, last, installed, play, service, sid],
    )
    .unwrap();
}

fn category(con: &Connection, cid: i64, name: &str, games: &[i64]) {
    con.execute(
        "INSERT INTO categories (id,name) VALUES (?1,?2)",
        params![cid, name],
    )
    .unwrap();
    for g in games {
        con.execute(
            "INSERT INTO games_categories VALUES (?1,?2)",
            params![g, cid],
        )
        .unwrap();
    }
}

#[test]
fn the_year_of_a_game_is_the_one_lutris_has() {
    let d = tempfile::tempdir().unwrap();
    let con = make_db(d.path());
    for i in 1..=5 {
        add(&con, i, "A game", Some("linux"), 1, None, None, "", "");
    }
    let paths = LutrisPaths::for_data_dir(d.path());
    let one = |id: i64| Library::load(&paths).unwrap().by_id(id).unwrap().year;
    // a database without the column
    assert_eq!(one(1), None);
    con.execute_batch(
        "ALTER TABLE games ADD COLUMN year INTEGER; UPDATE games SET year = 2012 WHERE id = 1;
         UPDATE games SET year = 'soon' WHERE id = 3; UPDATE games SET year = 0 WHERE id = 4;
         UPDATE games SET year = x'32303132' WHERE id = 5;",
    )
    .unwrap();
    assert_eq!(
        [1, 2, 3, 4, 5].map(one),
        [Some(2012), None, None, None, None]
    );
}

#[test]
fn a_game_is_new_for_two_weeks_until_it_is_played() {
    let d = tempfile::tempdir().unwrap();
    let con = make_db(d.path());
    add(&con, 1, "Old file", Some("linux"), 1, None, None, "", "");
    let paths = LutrisPaths::for_data_dir(d.path());
    // a database of a Lutris that does not write the time down
    let one = |id: i64| Library::load(&paths).unwrap().by_id(id).unwrap().clone();
    assert_eq!((one(1).installed_at, one(1).is_new(100)), (None, false));
    con.execute_batch(
        "ALTER TABLE games ADD COLUMN installed_at INTEGER; UPDATE games SET installed_at = 1000;",
    )
    .unwrap();
    let mut g = one(1);
    assert_eq!(g.installed_at, Some(1000));
    let day = 86_400;
    assert!(g.is_new(1000) && g.is_new(1000 + 13 * day) && !g.is_new(1000 + 14 * day));
    g.lastplayed = Some(1500);
    assert!(!g.is_new(2000), "it was played");
    g.lastplayed = None;
    g.playtime_hours = 0.1;
    assert!(!g.is_new(2000), "it has a play time");
}

#[test]
fn keys_survive_id_reuse_and_re_adding() {
    let manual = |id, slug: &str| Game {
        slug: slug.into(),
        ..Game::fake(id, slug)
    };
    let steam = |id, sid: &str, slug: &str| Game {
        service: "steam".into(),
        service_id: sid.into(),
        runner: "steam".into(),
        ..manual(id, slug)
    };
    let before = Library::from_games(vec![manual(10, "doom"), steam(11, "620", "portal-2")]);
    let doom = before.by_id(10).unwrap().key();
    let portal = before.by_id(11).unwrap().key();
    assert_eq!(
        before.resolve(&doom),
        KeyMatch::Same(before.by_id(10).unwrap())
    );
    assert_eq!(portal.stable_id(), "steam:620");
    assert_eq!(doom.stable_id(), "lutris:doom");

    // Portal 2 (the newest row, id 11) is deleted and a different game is added: Lutris gives
    // it id 11. The old key must not attach to the new game.
    let reused = Library::from_games(vec![manual(10, "doom"), manual(11, "quake")]);
    assert_eq!(reused.resolve(&portal), KeyMatch::Reused);
    // ... and by id alone it would have: that is the bug this guards against
    assert_eq!(reused.by_id(portal.id).unwrap().slug, "quake");

    // Portal 2 comes back under another id: found, flagged as moved
    let back = Library::from_games(vec![manual(10, "doom"), steam(14, "620", "portal-2")]);
    assert_eq!(
        back.resolve(&portal),
        KeyMatch::Moved(back.by_id(14).unwrap())
    );
    // a manual game whose slug was fixed by the user: the config name is the second witness
    let mut a = manual(10, "doom");
    a.configpath = "doom-17".into();
    let key = a.key();
    let mut fixed = manual(10, "doom-1993");
    fixed.configpath = "doom-17".into();
    let lib = Library::from_games(vec![fixed]);
    assert_eq!(lib.resolve(&key), KeyMatch::Moved(lib.by_id(10).unwrap()));
    // a different game on the same id has another config name: still Reused
    let mut other = manual(10, "quake");
    other.configpath = "quake-3".into();
    assert_eq!(
        Library::from_games(vec![other]).resolve(&key),
        KeyMatch::Reused
    );
    // renamed slug, same store id: still the same game
    let renamed = Library::from_games(vec![steam(11, "620", "portal-two")]);
    assert_eq!(
        renamed.resolve(&portal),
        KeyMatch::Same(renamed.by_id(11).unwrap())
    );
    // not installed any more and the id is free
    assert_eq!(
        Library::from_games(vec![manual(10, "doom")]).resolve(&portal),
        KeyMatch::Gone
    );
    // two manual games with one slug and neither has the id: no guess; with the id: exact
    let twins = Library::from_games(vec![manual(20, "doom"), manual(21, "doom")]);
    assert_eq!(twins.resolve(&doom), KeyMatch::Ambiguous);
    let k21 = twins.by_id(21).unwrap().key();
    assert_eq!(
        twins.resolve(&k21),
        KeyMatch::Same(twins.by_id(21).unwrap())
    );
    // keys round-trip through JSON (the state database stores them)
    let j = serde_json::to_string(&portal).unwrap();
    assert_eq!(serde_json::from_str::<GameKey>(&j).unwrap(), portal);
}

#[test]
fn load_reads_installed_games_with_flags() {
    let t = tempfile::tempdir().unwrap();
    let con = make_db(t.path());
    add(
        &con,
        1,
        "Alpha",
        Some("linux"),
        1,
        Some(1_700_000_000),
        Some(2.5),
        "",
        "",
    );
    add(&con, 2, "Beta", Some("wine"), 1, None, None, "", "");
    add(&con, 3, "Gamma", Some("wine"), 0, None, None, "", ""); // not installed
    add(&con, 4, "Delta", Some(""), 1, None, None, "", ""); // installed, empty runner
    add(&con, 5, "Epsilon", None, 1, None, None, "", ""); // installed, NULL runner
    add(
        &con,
        6,
        "Zeta",
        Some("linux"),
        1,
        Some(0),
        Some(0.0),
        "",
        "",
    );
    category(&con, 10, ".hidden", &[2]);
    category(&con, 11, "favorite", &[1, 2]);
    category(&con, 12, "Local Multiplayer", &[1]);
    drop(con);
    let lib = Library::load(&LutrisPaths::for_data_dir(t.path())).unwrap();
    let ids: Vec<i64> = lib.games().iter().map(|g| g.id).collect();
    assert_eq!(ids, [1, 2, 6]);
    let a = lib.by_id(1).unwrap();
    assert_eq!((a.lastplayed, a.playtime_hours), (Some(1_700_000_000), 2.5));
    assert!(a.favorite && !a.hidden && a.installed);
    assert_eq!(a.categories, ["Local Multiplayer", "favorite"]);
    let b = lib.by_id(2).unwrap();
    assert!(b.hidden && b.favorite);
    assert_eq!((b.lastplayed, b.playtime_hours), (None, 0.0));
    assert_eq!(
        lib.by_id(6).unwrap().lastplayed,
        None,
        "0 means never played"
    );
    let names: Vec<_> = lib
        .visible_by_name()
        .iter()
        .map(|g| g.name.clone())
        .collect();
    assert_eq!(names, ["Alpha", "Zeta"]);
}

#[test]
fn service_slug_comes_from_service_games() {
    let t = tempfile::tempdir().unwrap();
    let con = make_db(t.path());
    add(
        &con,
        1,
        "Half Life",
        Some("steam"),
        1,
        None,
        None,
        "steam",
        "70",
    );
    con.execute("INSERT INTO service_games (service,appid,name,slug) VALUES ('steam','70','Half-Life','half-life')", []).unwrap();
    con.execute(
        "INSERT INTO service_games (service,appid,name,slug) VALUES ('gog','70','Other','wrong')",
        [],
    )
    .unwrap();
    drop(con);
    let lib = Library::load(&LutrisPaths::for_data_dir(t.path())).unwrap();
    let g = lib.by_id(1).unwrap();
    assert_eq!(
        (
            g.service.as_str(),
            g.service_id.as_str(),
            g.service_slug.as_str()
        ),
        ("steam", "70", "half-life")
    );
}

#[test]
fn missing_optional_tables_are_fine() {
    let t = tempfile::tempdir().unwrap();
    let con = Connection::open(t.path().join("pga.db")).unwrap();
    con.execute_batch("CREATE TABLE games (id INTEGER PRIMARY KEY, name TEXT, slug TEXT, platform TEXT, runner TEXT, directory TEXT, lastplayed INTEGER, installed INTEGER, playtime REAL, service TEXT, service_id TEXT);").unwrap();
    add(&con, 1, "Solo", Some("linux"), 1, None, None, "", "");
    drop(con);
    let lib = Library::load(&LutrisPaths::for_data_dir(t.path())).unwrap();
    assert_eq!(lib.games().len(), 1);
    assert!(lib.games()[0].categories.is_empty());
}

#[test]
fn database_is_opened_read_only_and_never_created() {
    let t = tempfile::tempdir().unwrap();
    let paths = LutrisPaths::for_data_dir(t.path());
    // missing file: error, nothing created
    assert!(matches!(Library::load(&paths), Err(Error::Db { .. })));
    assert!(!paths.pga_path.exists());
    // an existing database is not modified (byte for byte, mtime too)
    let con = make_db(t.path());
    add(&con, 1, "A", Some("linux"), 1, None, None, "", "");
    drop(con);
    let before = std::fs::read(&paths.pga_path).unwrap();
    let m0 = std::fs::metadata(&paths.pga_path)
        .unwrap()
        .modified()
        .unwrap();
    Library::load(&paths).unwrap();
    assert_eq!(std::fs::read(&paths.pga_path).unwrap(), before);
    assert_eq!(
        std::fs::metadata(&paths.pga_path)
            .unwrap()
            .modified()
            .unwrap(),
        m0
    );
    // no journal or wal files were left behind
    let mut names: Vec<_> = std::fs::read_dir(t.path())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    names.sort();
    assert_eq!(names, ["pga.db"]);
}

#[test]
fn a_read_only_connection_cannot_write() {
    // guards the flags: the connection used by read_games must reject writes
    let t = tempfile::tempdir().unwrap();
    drop(make_db(t.path()));
    let con = Connection::open_with_flags(
        t.path().join("pga.db"),
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .unwrap();
    assert!(
        con.execute("INSERT INTO categories (name) VALUES ('x')", [])
            .is_err()
    );
}

#[test]
fn reload_keeps_last_good_snapshot_on_error() {
    let t = tempfile::tempdir().unwrap();
    let paths = LutrisPaths::for_data_dir(t.path());
    let con = make_db(t.path());
    add(&con, 1, "Keep", Some("linux"), 1, None, None, "", "");
    drop(con);
    let mut lib = Library::load(&paths).unwrap();
    // corrupt the database: the reload fails, the snapshot stays
    std::fs::write(
        &paths.pga_path,
        b"this is not a database at all, really not",
    )
    .unwrap();
    assert!(lib.reload(&paths).is_err());
    assert_eq!(lib.games().len(), 1);
    assert_eq!(lib.games()[0].name, "Keep");
    // the file disappears: same
    std::fs::remove_file(&paths.pga_path).unwrap();
    assert!(lib.reload(&paths).is_err());
    assert_eq!(lib.games().len(), 1);
}

#[test]
fn changed_follows_the_database_mtime() {
    let t = tempfile::tempdir().unwrap();
    let paths = LutrisPaths::for_data_dir(t.path());
    let con = make_db(t.path());
    add(&con, 1, "A", Some("linux"), 1, None, None, "", "");
    drop(con);
    let mut lib = Library::load(&paths).unwrap();
    assert!(!lib.changed(&paths));
    let con = Connection::open(&paths.pga_path).unwrap();
    // make sure the mtime really moves on coarse filesystems
    std::thread::sleep(Duration::from_millis(30));
    add(&con, 2, "B", Some("linux"), 1, None, None, "", "");
    drop(con);
    assert!(lib.changed(&paths));
    lib.reload(&paths).unwrap();
    assert_eq!(lib.games().len(), 2);
    assert!(!lib.changed(&paths));
    // no database at all: not "changed"
    assert!(
        !Library::from_games(vec![]).changed(&LutrisPaths::for_data_dir(t.path().join("nope")))
    );
}

#[test]
fn busy_database_is_waited_for() {
    // a writer holding an exclusive lock for ~200 ms: the 500 ms busy timeout covers it
    let t = tempfile::tempdir().unwrap();
    let paths = LutrisPaths::for_data_dir(t.path());
    let con = make_db(t.path());
    add(&con, 1, "A", Some("linux"), 1, None, None, "", "");
    con.execute_batch("BEGIN EXCLUSIVE").unwrap();
    let h = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        con.execute_batch("COMMIT").unwrap();
    });
    let lib = Library::load(&paths).unwrap();
    h.join().unwrap();
    assert_eq!(lib.games().len(), 1);
}

#[test]
fn from_games_sorting() {
    let mut a = Game::fake(1, "Zeta");
    a.lastplayed = Some(10);
    let mut b = Game::fake(2, "alpha");
    b.lastplayed = Some(20);
    let mut h = Game::fake(3, "Hidden");
    h.hidden = true;
    let lib = Library::from_games(vec![a, b, h]);
    let names: Vec<&str> = lib
        .visible_by_name()
        .iter()
        .map(|g| g.name.as_str())
        .collect();
    assert_eq!(names, ["alpha", "Zeta"]);
    assert_eq!(lib.recently_played(5)[0].id, 2);
}
