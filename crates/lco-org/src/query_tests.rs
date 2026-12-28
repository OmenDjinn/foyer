//! The engine on a temporary state.db and a small pga.db (`Engine::without_budget`, on the
//! calling thread, as the hosts' tests run it).

use super::*;

const PGA: &str = "CREATE TABLE games (id INTEGER PRIMARY KEY, name TEXT, sortname TEXT, slug TEXT,
    installer_slug TEXT, parent_slug TEXT, platform TEXT, runner TEXT, executable TEXT,
    directory TEXT, updated DATETIME, lastplayed INTEGER, installed INTEGER, installed_at INTEGER,
    year INTEGER, configpath TEXT, has_custom_banner INTEGER, has_custom_icon INTEGER,
    has_custom_coverart_big INTEGER, playtime REAL, service TEXT, service_id TEXT, discord_id TEXT);
CREATE TABLE service_games (id INTEGER PRIMARY KEY, service TEXT, appid TEXT, name TEXT, slug TEXT,
    icon TEXT, logo TEXT, url TEXT, details TEXT, lutris_slug TEXT);
CREATE TABLE sources (id INTEGER PRIMARY KEY, uri TEXT UNIQUE);
CREATE TABLE categories (id INTEGER PRIMARY KEY, name TEXT UNIQUE);
CREATE TABLE games_categories (game_id INTEGER, category_id INTEGER);
CREATE TABLE saved_searches (id INTEGER PRIMARY KEY, name TEXT UNIQUE, search TEXT);";

/// (id, name, runner): three Wine, two Linux, one more Linux.
const GAMES: [(i64, &str, Option<&str>); 6] = [
    (900_001, "Alpha", Some("wine")),
    (900_002, "Bravo", Some("wine")),
    (900_003, "Charlie", Some("linux")),
    (900_004, "Delta", Some("linux")),
    (900_005, "Echo", Some("linux")),
    (900_006, "Foxtrot", Some("wine")),
];

struct World {
    _dir: tempfile::TempDir,
    state_db: PathBuf,
    pga: PathBuf,
    state: SharedState,
}

fn world() -> World {
    let dir = tempfile::tempdir().unwrap();
    let pga = dir.path().join("pga.db");
    let con = rusqlite::Connection::open(&pga).unwrap();
    con.execute_batch(PGA).unwrap();
    for (id, name, runner) in GAMES {
        con.execute(
            "INSERT INTO games (id, name, slug, runner, installed, playtime, installed_at) \
             VALUES (?1, ?2, ?3, ?4, 1, 0, ?5)",
            rusqlite::params![id, name, name.to_lowercase(), runner, 1_690_000_000 + id],
        )
        .unwrap();
    }
    drop(con);
    let state_db = dir.path().join("state.db");
    let db = lco_state::StateDb::open(&state_db).unwrap();
    // the identity scan the hosts run on load: it gives each game its key
    let rows: Vec<lco_state::identity::SourceRow> = GAMES
        .iter()
        .map(|(id, name, runner)| {
            let slug = name.to_lowercase();
            lco_state::identity::SourceRow {
                source_id: id.to_string(),
                fingerprint: format!("slug:{slug}:{}", runner.unwrap_or("")),
                slug,
                name: name.to_string(),
                detail: String::new(),
                uninstalled: false,
            }
        })
        .collect();
    lco_state::identity::scan(&db, lco_state::identity::LUTRIS, &rows, true, 1).unwrap();
    let state = Arc::new(Mutex::new(db));
    World {
        _dir: dir,
        state_db,
        pga,
        state,
    }
}

fn engine(w: &World) -> Engine {
    Engine::open(&w.state_db, &w.pga, w.state.clone())
        .unwrap()
        .without_budget()
}

fn list_req(rule: &str) -> Req {
    Req {
        seq: 1,
        now: 1_700_000_000,
        list: Some(ListReq {
            rule: rule.into(),
            scope: ScopeReq::All,
            sort: Sort::default(),
            group: None,
            limit: None,
        }),
        ..Default::default()
    }
}

/// The keys of the answered list, as the engine returns them (one per game).
fn keys(o: &Out) -> Vec<String> {
    o.list.as_ref().unwrap().as_ref().unwrap().keys.clone()
}

#[test]
fn it_opens_and_answers_a_plain_list_of_every_game() {
    let w = world();
    let mut e = engine(&w);
    let o = e.answer(&list_req(crate::org_rule::EMPTY));
    assert!(o.errors.is_empty(), "{:?}", o.errors);
    assert_eq!(o.seq, 1);
    assert_eq!(keys(&o).len(), 6);
    assert_eq!(e.budget_clock(), std::time::Duration::ZERO, "no budget");
}

#[test]
fn a_filter_rule_narrows_the_list() {
    let w = world();
    let mut e = engine(&w);
    let rule = r#"{"v":1,"all":[{"field":"core.runner","op":"in","value":["linux"]}]}"#;
    let o = e.answer(&list_req(rule));
    assert!(o.errors.is_empty(), "{:?}", o.errors);
    assert_eq!(keys(&o).len(), 3, "Charlie, Delta, Echo");
}

#[test]
fn a_facet_counts_each_value_and_the_unknown_row() {
    let w = world();
    let mut e = engine(&w);
    let o = e.answer(&Req {
        seq: 2,
        now: 1_700_000_000,
        facets: Some((crate::org_rule::EMPTY.into(), ScopeReq::All)),
        ..Default::default()
    });
    assert!(o.errors.is_empty(), "{:?}", o.errors);
    let facets = o.facets.expect("the facets");
    let runner = facets
        .iter()
        .find(|f| f.field == "core.runner")
        .expect("the runner facet");
    let count = |v: &str| runner.values.iter().find(|x| x.value == v).map(|x| x.count);
    assert_eq!(count("wine"), Some(3));
    assert_eq!(count("linux"), Some(3));
}

#[test]
fn the_counts_are_split_off_a_list_and_answer_on_their_own() {
    let w = world();
    let mut e = engine(&w);
    let mut r = list_req(crate::org_rule::EMPTY);
    r.playlists = true;
    let (now, counts) = r.split_counts();
    assert!(
        now.list.is_some() && !now.playlists,
        "list first, no counts"
    );
    let counts = counts.expect("the counts follow");
    assert!(counts.list.is_none() && counts.playlists);
    // no stored playlist rule here: every kind of answer is empty and nothing is counted
    let o = e
        .answer_counts(&counts, false, &mut || false)
        .expect("counts");
    assert!(o.playlists.is_some());
    assert_eq!(o.playlists.unwrap().len(), 0);
    assert_eq!(e.counted, 0);
    // a stop that says yes ends the run before any count
    assert!(e.answer_counts(&counts, false, &mut || true).is_some());
}

/// A source that is not the extension host: the engine takes any `ExtFieldSource` (no lco-ext).
struct Fake;

impl ExtFieldSource for Fake {
    fn ext_fields(&self) -> Vec<lco_base::ExtFieldDecl> {
        vec![]
    }
    fn source_priorities(&self) -> Vec<lco_base::SourcePriority> {
        vec![]
    }
    fn generation(&self) -> u64 {
        7
    }
    fn ext_name(&self, id: &str) -> Option<String> {
        (id == "fake").then(|| "Fake".to_string())
    }
}

#[test]
fn any_ext_field_source_serves_the_request() {
    let w = world();
    let mut e = engine(&w);
    let mut r = list_req(crate::org_rule::EMPTY);
    r.ext = Some(Arc::new(Fake));
    r.fields = true;
    let o = e.answer(&r);
    assert!(o.errors.is_empty(), "{:?}", o.errors);
    assert_eq!(keys(&o).len(), 6);
    assert!(o.fields.is_some());
}
