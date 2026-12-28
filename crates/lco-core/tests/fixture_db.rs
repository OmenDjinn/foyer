//! Library and media against real Lutris databases built by `tests/fixture`.
//!
//! These tests need fixtures, so they are `#[ignore]`d for a plain `cargo test`.
//! `tests/integration-core/run.sh` builds the fixtures and runs them with
//! `--include-ignored`:
//!   LCO_FIXTURE_SYNTH  synthetic fixture dir (fake games 900001..900008)
//!   LCO_FIXTURE_REAL   copy-real fixture dir (a read-only copy of the real library); only the
//!                      opt-in `run.sh db_real` builds it

use lco_core::library::Library;
use lco_core::media::Media;
use lco_core::paths::LutrisPaths;
use std::path::PathBuf;

fn fixture(var: &str) -> PathBuf {
    PathBuf::from(
        std::env::var(var)
            .unwrap_or_else(|_| panic!("{var} is not set; run tests/integration-core/run.sh")),
    )
}

fn paths_for(dir: &std::path::Path) -> LutrisPaths {
    // same resolution the app uses inside the sandbox: LCO_LUTRIS_DATA_DIR
    let data = dir.join("data/lutris").to_string_lossy().into_owned();
    let home = dir.join("home").to_string_lossy().into_owned();
    let xdg_data = dir.join("data").to_string_lossy().into_owned();
    let xdg_cache = dir.join("cache").to_string_lossy().into_owned();
    LutrisPaths::discover_with(&|k| match k {
        "HOME" => Some(home.clone().into()),
        "XDG_DATA_HOME" => Some(xdg_data.clone().into()),
        "XDG_CACHE_HOME" => Some(xdg_cache.clone().into()),
        "LCO_LUTRIS_DATA_DIR" => Some(data.clone().into()),
        _ => None,
    })
}

#[test]
#[ignore = "needs a fixture; run tests/integration-core/run.sh"]
fn synthetic_fixture_library() {
    let dir = fixture("LCO_FIXTURE_SYNTH");
    let paths = paths_for(&dir);
    assert!(paths.pga_path.is_file(), "{}", paths.pga_path.display());
    let lib = Library::load(&paths).unwrap();
    let ids: Vec<i64> = lib.games().iter().map(|g| g.id).collect();
    assert_eq!(ids, (900001..=900009).collect::<Vec<_>>());
    assert!(lib.by_id(900005).unwrap().hidden, "900005 is in .hidden");
    let names: Vec<&str> = lib
        .visible_by_name()
        .iter()
        .map(|g| g.name.as_str())
        .collect();
    assert_eq!(names.len(), 8);
    assert!(!names.contains(&lib.by_id(900005).unwrap().name.as_str()));
    // 900006 is a real favourite, 900009 the Steam-runner game
    assert!(lib.by_id(900006).unwrap().favorite);
    assert_eq!(lib.games().iter().filter(|g| g.favorite).count(), 1);
    let steam = lib.by_id(900009).unwrap();
    assert_eq!(
        (
            steam.runner.as_str(),
            steam.service.as_str(),
            steam.service_id.as_str()
        ),
        ("steam", "steam", "99999")
    );
    // fixture categories: Bench (900001, 900007), "Favorites" (900002): not Lutris's flag
    assert!(
        lib.by_id(900002)
            .unwrap()
            .categories
            .iter()
            .any(|c| c == "Favorites")
    );
    assert!(
        !lib.by_id(900002).unwrap().favorite,
        "'Favorites' is not the reserved 'favorite'"
    );
    // never played: 900004 and 900008
    assert_eq!(lib.by_id(900004).unwrap().lastplayed, None);
    assert_eq!(lib.by_id(900008).unwrap().lastplayed, None);
    assert!(lib.by_id(900002).unwrap().lastplayed.is_some());
    assert!(
        lib.recently_played(10)
            .iter()
            .all(|g| g.lastplayed.is_some())
    );
    assert!(
        lib.games()
            .iter()
            .all(|g| (g.runner == "linux" || g.id == 900009) && g.installed)
    );
    // generated covers and banners are found for the fake games
    let media = Media::new(paths);
    let covers = lib
        .games()
        .iter()
        .filter(|g| media.cover(g).is_some())
        .count();
    let banners = lib
        .games()
        .iter()
        .filter(|g| media.banner(g).is_some())
        .count();
    println!(
        "synthetic: {} games, {covers} covers, {banners} banners",
        lib.games().len()
    );
    assert_eq!(covers, 9);
}

#[test]
#[ignore = "needs a fixture; run tests/integration-core/run.sh"]
fn copy_real_library_counts() {
    let dir = fixture("LCO_FIXTURE_REAL");
    let paths = paths_for(&dir);
    let t0 = std::time::Instant::now();
    let lib = Library::load(&paths).unwrap();
    let load = t0.elapsed();
    let real: Vec<_> = lib.games().iter().filter(|g| g.id < 900000).collect();
    let fake = lib.games().len() - real.len();
    let media = Media::new(paths.clone());
    let local_covers = real.iter().filter(|g| media.cover(g).is_some()).count();
    let local_banners = real.iter().filter(|g| media.banner(g).is_some()).count();
    let icons = real.iter().filter(|g| media.icon(g).is_some()).count();
    let steam = real.iter().filter(|g| g.service == "steam").count();
    let hidden = real.iter().filter(|g| g.hidden).count();
    let fav = real.iter().filter(|g| g.favorite).count();
    println!(
        "copy-real: {} real games (+{fake} fake), load {load:?}; local covers {local_covers}, banners {local_banners}, icons {icons}; steam-service {steam}; hidden {hidden}, favorite {fav}",
        real.len()
    );
    // the count comes from the copied database itself, not from what the library held when this was
    // written: installing or removing a game must not turn the gate red
    let expected: i64 = rusqlite::Connection::open_with_flags(
        &paths.pga_path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap()
    .query_row(
        "SELECT COUNT(*) FROM games WHERE installed = 1 AND runner IS NOT NULL AND runner != '' AND id < 900000",
        [],
        |r| r.get(0),
    )
    .unwrap();
    assert_eq!(
        real.len() as i64,
        expected,
        "Library::load must return every installed game of the copied database"
    );
    // an empty library would pass the count check above vacuously
    assert!(
        expected > 0,
        "the copied database has no installed games to check"
    );
    // Cover percentages depend on the user's data (new games have no cover yet, the Steam cache
    // can be evicted), so they are information only; the real cache folder is not read here.
    println!(
        "info: {local_covers} of {} games have a local cover ({}%)",
        real.len(),
        local_covers * 100 / real.len().max(1)
    );
}

// ---- categories: our writes read back through Lutris's own Game API, and the other way round

fn lutris_flags(fx: &std::path::Path, args: &[&str]) -> String {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let isolate = root.join("tests/bench/isolate.sh");
    let script = root.join("crates/lco-core/tests/lutris_flags.py");
    let out = std::process::Command::new(isolate)
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("DISPLAY")
        .env_remove("DBUS_SESSION_BUS_ADDRESS")
        .arg(fx)
        .arg("clean")
        .arg("--")
        .args(["/usr/bin/python3", "-I"])
        .arg(script)
        .arg(fx)
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "lutris_flags {args:?}: {}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

fn lutris_state(
    fx: &std::path::Path,
    ids: &[i64],
) -> std::collections::BTreeMap<i64, (bool, bool)> {
    let mut a = vec!["read".to_owned()];
    a.extend(ids.iter().map(|i| i.to_string()));
    let a: Vec<&str> = a.iter().map(String::as_str).collect();
    let text = lutris_flags(fx, &a);
    let json_line = text.lines().rev().find(|l| l.starts_with('{')).unwrap();
    let v: serde_json::Value = serde_json::from_str(json_line).unwrap();
    ids.iter()
        .map(|i| {
            let p = &v[i.to_string()];
            (*i, (p[0].as_bool().unwrap(), p[1].as_bool().unwrap()))
        })
        .collect()
}

#[test]
#[ignore = "needs a writable synthetic fixture; run crates/lco-core/tests/readback.sh"]
fn categories_roundtrip_with_lutris_api() {
    use lco_core::categories::{Flag, read_flags, set_flag};
    let fx = fixture("LCO_FIXTURE_RW");
    let paths = paths_for(&fx);
    let backups = fx.join("home/backups");
    let ids = [900001, 900002, 900003, 900004, 900005];
    let before = lutris_state(&fx, &ids);
    assert_eq!(before[&900005], (false, true), "fixture: 900005 hidden");
    assert!(!before[&900003].0 && !before[&900004].1);
    let count = |paths: &LutrisPaths| {
        rusqlite::Connection::open(&paths.pga_path)
            .unwrap()
            .query_row("SELECT COUNT(*) FROM games_categories", [], |r| {
                r.get::<_, i64>(0)
            })
            .unwrap()
    };
    let rows0 = count(&paths);

    // ours -> Lutris
    set_flag(&paths, 900003, Flag::Favorite, true, Some(&backups)).unwrap();
    set_flag(&paths, 900003, Flag::Favorite, true, Some(&backups)).unwrap(); // idempotent
    set_flag(&paths, 900004, Flag::Hidden, true, Some(&backups)).unwrap();
    set_flag(&paths, 900005, Flag::Hidden, false, Some(&backups)).unwrap();
    assert_eq!(count(&paths), rows0 + 2 - 1, "no duplicate rows");
    let after = lutris_state(&fx, &ids);
    assert_eq!(after[&900003], (true, false));
    assert_eq!(after[&900004], (false, true));
    assert_eq!(after[&900005], (false, false));
    assert_eq!(after[&900002], before[&900002], "others untouched");
    assert!(
        std::fs::read_dir(&backups).unwrap().count() == 1,
        "one backup"
    );

    // Lutris -> ours (and Lutris removing what we wrote)
    lutris_flags(&fx, &["write", "fav-on", "900001"]);
    lutris_flags(&fx, &["write", "hide-off", "900004"]);
    let f = read_flags(&paths).unwrap();
    assert!(f.favorites.contains(&900001) && f.favorites.contains(&900003));
    assert!(!f.hidden.contains(&900004) && !f.hidden.contains(&900005));
    // the Library loader agrees
    let lib = Library::load(&paths).unwrap();
    assert!(lib.by_id(900001).unwrap().favorite && !lib.by_id(900004).unwrap().hidden);

    // after Lutris deleted a link, our write still works and Lutris sees it
    set_flag(&paths, 900004, Flag::Hidden, true, None).unwrap();
    assert_eq!(lutris_state(&fx, &[900004])[&900004], (false, true));
}

// ---- the user's categories (spec 4.3, 10.1): each write of the console gives the rows Lutris's own
// Python API gives for the same change, on the same writable synthetic fixture (900001 and 900007
// are in "Bench", 900002 alone in "Favorites", an ordinary user category). Each step starts from one
// state: Lutris makes the change, the rows are read, the file is put back, the console makes it,
// and the two row sets must be equal. Every test puts the fixture's pga.db back when it ends.

/// Category rows (id, exact name) and link rows (game id, category name, or `#<id>` for a link to a
/// category that does not exist), both sorted.
type CatRows = (Vec<(i64, String)>, Vec<(i64, String)>);

fn cat_rows(paths: &LutrisPaths) -> CatRows {
    let c = rusqlite::Connection::open_with_flags(
        &paths.pga_path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap();
    let cats = c
        .prepare("SELECT id, name FROM categories ORDER BY id")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<rusqlite::Result<Vec<_>>>()
        .unwrap();
    let links = c
        .prepare(
            "SELECT gc.game_id, COALESCE(c.name, '#' || gc.category_id) FROM games_categories gc \
             LEFT JOIN categories c ON c.id = gc.category_id ORDER BY 1, 2",
        )
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<rusqlite::Result<Vec<_>>>()
        .unwrap();
    (cats, links)
}

/// Puts the fixture's pga.db back as it was when the test began.
struct PutBack(std::path::PathBuf, Vec<u8>);

impl Drop for PutBack {
    fn drop(&mut self) {
        std::fs::write(&self.0, &self.1).unwrap();
    }
}

/// The category writer on the fixture, under the policy the app resolves for it (`Fixture`).
fn fixture_writer(fx: &std::path::Path) -> (lco_core::categories::Writer, PutBack) {
    use lco_core::policy::{PolicyInput, WritePolicy, passwd_home, resolve};
    let paths = paths_for(fx);
    let policy = resolve(&PolicyInput {
        test_mode: true,
        data_dir_var: Some(paths.data_dir.clone()),
        loaded_real: false,
        sandbox_marker: false,
        passwd_home: passwd_home(),
    });
    assert!(matches!(policy, WritePolicy::Fixture(_)), "{policy:?}");
    let keep = PutBack(
        paths.pga_path.clone(),
        std::fs::read(&paths.pga_path).unwrap(),
    );
    // its own backup folder: categories_roundtrip_with_lutris_api counts the files in home/backups
    let w = lco_core::categories::Writer::new(paths, fx.join("home/backups-cats"), policy);
    (w, keep)
}

/// One change made by Lutris and by the console from the same state: the rows must be equal.
fn same_as_lutris(
    fx: &std::path::Path,
    w: &lco_core::categories::Writer,
    lutris: &[&str],
    ours: impl FnOnce(&lco_core::categories::Writer),
) -> CatRows {
    let pga = &w.paths.pga_path;
    let start = std::fs::read(pga).unwrap();
    let before = cat_rows(&w.paths);
    lutris_flags(fx, lutris);
    let theirs = cat_rows(&w.paths);
    assert_ne!(theirs, before, "Lutris changed nothing for {lutris:?}");
    std::fs::write(pga, &start).unwrap();
    assert_eq!(cat_rows(&w.paths), before);
    ours(w);
    let mine = cat_rows(&w.paths);
    assert_eq!(mine, theirs, "the console and Lutris differ for {lutris:?}");
    mine
}

/// The names Lutris's own `Game(id).get_categories()` gives.
fn lutris_categories_of(fx: &std::path::Path, id: i64) -> Vec<String> {
    let text = lutris_flags(fx, &["cats", &id.to_string()]);
    let line = text.lines().rev().find(|l| l.starts_with('{')).unwrap();
    let v: serde_json::Value = serde_json::from_str(line).unwrap();
    v[id.to_string()]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_string())
        .collect()
}

fn cat_ref(w: &lco_core::categories::Writer, exact: &str) -> lco_core::categories::CatRef {
    let id = w
        .pga_categories()
        .unwrap()
        .into_iter()
        .find(|(_, n)| n == exact)
        .unwrap_or_else(|| panic!("no category {exact} in the fixture"))
        .0;
    lco_core::categories::CatRef {
        name: lco_core::categories::normalize_name(exact),
        lutris_id: Some(id),
        lutris_name: Some(exact.to_string()),
    }
}

#[test]
#[ignore = "needs a writable synthetic fixture and Lutris; run crates/lco-core/tests/readback.sh"]
fn core_cat_create_assign() {
    use lco_core::categories::{CatRef, CreatePlan, Found, plan_create};
    let fx = fixture("LCO_FIXTURE_RW");
    let (w, _keep) = fixture_writer(&fx);
    // a new category with a game in it: Game(900003).add_category("Puzzle") makes the row and the link
    same_as_lutris(&fx, &w, &["cat", "add", "900003", "Puzzle"], |w| {
        let names: Vec<String> = w
            .pga_categories()
            .unwrap()
            .into_iter()
            .map(|c| c.1)
            .collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let (name, plan) = plan_create("Puzzle", &[], &names).unwrap();
        assert_eq!(plan, CreatePlan::New);
        let a = w.add_game(900_003, &CatRef::new(name)).unwrap();
        assert_eq!(a.found, Found::Created);
    });
    // a game added to a category that exists
    same_as_lutris(&fx, &w, &["cat", "add", "900004", "Bench"], |w| {
        let a = w.add_game(900_004, &CatRef::new("Bench")).unwrap();
        assert_eq!(a.found, Found::Adopted);
    });
    // and Lutris's own Game API reads what the console wrote
    assert!(lutris_categories_of(&fx, 900_003).contains(&"Puzzle".to_string()));
    assert!(lutris_categories_of(&fx, 900_004).contains(&"Bench".to_string()));
}

#[test]
#[ignore = "needs a writable synthetic fixture and Lutris; run crates/lco-core/tests/readback.sh"]
fn core_cat_rename() {
    use lco_core::categories::Renamed;
    let fx = fixture("LCO_FIXTURE_RW");
    let (w, _keep) = fixture_writer(&fx);
    let bench = cat_ref(&w, "Bench");
    let id = bench.lutris_id.unwrap().to_string();
    same_as_lutris(&fx, &w, &["cat", "rename", &id, "Benchmarks"], |w| {
        let r = w.rename(&bench, "Benchmarks").unwrap();
        assert!(matches!(r, Renamed::Done { .. }), "{r:?}");
    });
    // a case-only rename of itself is a plain rename for both
    let now = cat_ref(&w, "Benchmarks");
    same_as_lutris(&fx, &w, &["cat", "rename", &id, "BENCHMARKS"], |w| {
        let r = w.rename(&now, "BENCHMARKS").unwrap();
        assert!(matches!(r, Renamed::Done { .. }), "{r:?}");
    });
    assert!(lutris_categories_of(&fx, 900_001).contains(&"BENCHMARKS".to_string()));
    assert!(lutris_categories_of(&fx, 900_007).contains(&"BENCHMARKS".to_string()));
}

#[test]
#[ignore = "needs a writable synthetic fixture and Lutris; run crates/lco-core/tests/readback.sh"]
fn core_cat_delete() {
    let fx = fixture("LCO_FIXTURE_RW");
    let (w, _keep) = fixture_writer(&fx);
    let games = |w: &lco_core::categories::Writer| -> i64 {
        rusqlite::Connection::open(&w.paths.pga_path)
            .unwrap()
            .query_row("SELECT COUNT(*) FROM games", [], |r| r.get(0))
            .unwrap()
    };
    let n = games(&w);
    let bench = cat_ref(&w, "Bench");
    let id = bench.lutris_id.unwrap().to_string();
    same_as_lutris(&fx, &w, &["cat", "delete", &id], |w| {
        let d = w.delete(&bench).unwrap();
        assert_eq!(d.members, vec![900_001, 900_007]);
        assert!(d.snapshot.is_some_and(|s| s.exists()));
    });
    assert_eq!(games(&w), n, "games untouched");
    assert!(!lutris_categories_of(&fx, 900_001).contains(&"Bench".to_string()));
    assert!(!lutris_categories_of(&fx, 900_007).contains(&"Bench".to_string()));
}

#[test]
#[ignore = "needs a writable synthetic fixture and Lutris; run crates/lco-core/tests/readback.sh"]
fn core_cat_unassign() {
    let fx = fixture("LCO_FIXTURE_RW");
    let (w, _keep) = fixture_writer(&fx);
    // one of two members: the category stays
    let bench = cat_ref(&w, "Bench");
    same_as_lutris(&fx, &w, &["cat", "remove", "900001", "Bench"], |w| {
        let r = w.remove_game(900_001, &bench).unwrap();
        assert!(!r.category_deleted);
    });
    // the last member: the console deletes the emptied category, as Lutris's refresh prunes it
    let fav = cat_ref(&w, "Favorites");
    same_as_lutris(&fx, &w, &["cat", "remove", "900002", "Favorites"], |w| {
        let r = w.remove_game(900_002, &fav).unwrap();
        assert!(r.category_deleted);
    });
    assert!(!lutris_categories_of(&fx, 900_001).contains(&"Bench".to_string()));
    assert!(lutris_categories_of(&fx, 900_007).contains(&"Bench".to_string()));
    assert!(lutris_categories_of(&fx, 900_002).is_empty());
}

// ---- lutris_reads_console_writes.py (spec 10.1): Lutris's own Python reads what the console wrote

/// `crates/lco-core/tests/lutris_reads_console_writes.py <mode> [json]` through the sandbox: (exit ok, stdout).
fn reads_console_writes(fx: &std::path::Path, args: &[&str]) -> (bool, String) {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = std::process::Command::new(root.join("tests/bench/isolate.sh"))
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("DISPLAY")
        .env_remove("DBUS_SESSION_BUS_ADDRESS")
        .arg(fx)
        .arg("clean")
        .arg("--")
        .args(["/usr/bin/python3", "-I"])
        .arg(root.join("crates/lco-core/tests/lutris_reads_console_writes.py"))
        .arg(fx)
        .args(args)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    if !out.status.success() && !text.contains("FAIL lutris_reads_console_writes.py") {
        panic!(
            "lutris_reads_console_writes.py {:?} did not run: {text}{}",
            args.first(),
            String::from_utf8_lossy(&out.stderr)
        );
    }
    (out.status.success(), text)
}

#[test]
#[ignore = "needs a writable synthetic fixture and Lutris; run crates/lco-core/tests/readback.sh"]
fn lutris_reads_console_writes() {
    use lco_core::categories::{CatRef, Flag};
    use std::collections::{BTreeMap, BTreeSet};
    let fx = fixture("LCO_FIXTURE_RW");
    let (w, _keep) = fixture_writer(&fx);
    // Lutris's own view before: the start of the model
    let (_, dump) = reads_console_writes(&fx, &["dump"]);
    let line = dump.lines().rev().find(|l| l.starts_with('{')).unwrap();
    let v: serde_json::Value = serde_json::from_str(line).unwrap();
    let mut model: BTreeMap<i64, BTreeSet<String>> = v["categories"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(id, names)| {
            let names = names.as_array().unwrap().iter();
            (
                id.parse().unwrap(),
                names.map(|n| n.as_str().unwrap().to_string()).collect(),
            )
        })
        .collect();
    assert!(model.len() >= 9, "the synthetic fixture: {model:?}");

    // the console's writes, and the same changes on the model
    w.add_game(900_002, &CatRef::new("Console Made")).unwrap();
    w.add_game(900_003, &CatRef::new("Console Made")).unwrap();
    w.rename(&cat_ref(&w, "Console Made"), "Console Renamed")
        .unwrap();
    w.add_game(900_004, &cat_ref(&w, "Console Renamed"))
        .unwrap();
    w.remove_game(900_002, &cat_ref(&w, "Console Renamed"))
        .unwrap();
    for id in [900_003, 900_004] {
        model.get_mut(&id).unwrap().insert("Console Renamed".into());
    }
    w.add_game(900_005, &CatRef::new("Console Gone")).unwrap();
    w.delete(&cat_ref(&w, "Console Gone")).unwrap();
    let mut flag = |id: i64, f: Flag, on: bool| {
        w.set_flag(id, f, on).unwrap();
        let name = f.category().to_string();
        let set = model.get_mut(&id).unwrap();
        if on {
            set.insert(name)
        } else {
            set.remove(&name)
        };
    };
    flag(900_003, Flag::Hidden, true);
    flag(900_005, Flag::Hidden, false);
    flag(900_004, Flag::Favorite, true);
    flag(900_009, Flag::Favorite, false);

    // what Lutris must see: the model, through its Game API, the window's query and the sidebar
    let with = |name: &str| -> Vec<i64> {
        model
            .iter()
            .filter(|(_, c)| c.contains(name))
            .map(|(id, _)| *id)
            .collect()
    };
    let hidden = with(".hidden");
    let shown =
        |ids: Vec<i64>| -> Vec<i64> { ids.into_iter().filter(|i| !hidden.contains(i)).collect() };
    let all: Vec<i64> = shown(model.keys().copied().collect());
    let sidebar: BTreeSet<&String> = model
        .values()
        .flatten()
        .filter(|n| !(n.starts_with('.') || *n == "all" || *n == "favorite"))
        .collect();
    let expected = serde_json::json!({
        "categories": model.iter().map(|(id, c)| (id.to_string(), c.iter().collect::<Vec<_>>())).collect::<BTreeMap<_, _>>(),
        "hidden": hidden,
        "favorite": with("favorite"),
        "views": {
            "Console Renamed": shown(with("Console Renamed")),
            ".hidden": with(".hidden"),
            "favorite": shown(with("favorite")),
            "all": all,
        },
        "sidebar": sidebar,
        "show_hidden": !hidden.is_empty(),
    });
    assert_eq!(
        expected["views"]["Console Renamed"],
        serde_json::json!([900_004])
    );
    assert!(
        sidebar.iter().any(|n| *n == "Console Renamed")
            && !sidebar.iter().any(|n| *n == "Console Gone")
    );

    // the script can fail: a model that still has game 900002 in the category
    let mut wrong = expected.clone();
    wrong["categories"]["900002"]
        .as_array_mut()
        .unwrap()
        .push("Console Renamed".into());
    let (ok, text) = reads_console_writes(&fx, &["check", &wrong.to_string()]);
    assert!(
        !ok && text.contains("DIFF Game(900002).get_categories()"),
        "{text}"
    );
    let (ok, text) = reads_console_writes(&fx, &["check", &expected.to_string()]);
    assert!(ok, "Lutris does not see what the console wrote:\n{text}");
    assert_eq!(
        text.lines().last(),
        Some("PASS lutris_reads_console_writes.py")
    );
}

// ---- it_cat_lutris_readback (spec 10.1): after each write of the console, Lutris's own Python sees the same

/// The categories of each game as Lutris's own `Game(id).get_categories()` gives them (sorted).
fn lutris_cats_of(
    fx: &std::path::Path,
    ids: &[i64],
) -> std::collections::BTreeMap<i64, Vec<String>> {
    let mut a = vec!["cats".to_owned()];
    a.extend(ids.iter().map(i64::to_string));
    let a: Vec<&str> = a.iter().map(String::as_str).collect();
    let text = lutris_flags(fx, &a);
    let line = text.lines().rev().find(|l| l.starts_with('{')).unwrap();
    let v: serde_json::Value = serde_json::from_str(line).unwrap();
    ids.iter()
        .map(|id| {
            let names = v[id.to_string()].as_array().unwrap().iter();
            (
                *id,
                names.map(|n| n.as_str().unwrap().to_string()).collect(),
            )
        })
        .collect()
}

/// The same read by the console: its link rows and category names.
fn console_cats_of(
    w: &lco_core::categories::Writer,
    ids: &[i64],
) -> std::collections::BTreeMap<i64, Vec<String>> {
    let names: std::collections::BTreeMap<i64, String> =
        w.pga_categories().unwrap().into_iter().collect();
    ids.iter()
        .map(|id| {
            let mut v: Vec<String> = lco_core::categories::game_links(&w.paths, *id)
                .unwrap()
                .iter()
                .map(|c| names[c].clone())
                .collect();
            v.sort();
            (*id, v)
        })
        .collect()
}

#[test]
#[ignore = "needs a writable synthetic fixture and Lutris; run crates/lco-core/tests/readback.sh"]
fn it_cat_lutris_readback() {
    use lco_core::categories::{CatRef, Flag};
    let fx = fixture("LCO_FIXTURE_RW");
    let (w, _keep) = fixture_writer(&fx);
    let ids: Vec<i64> = (900_001..=900_009).collect();
    // after a write: Lutris's Game.get_categories() equals the console's read for every game, and
    // Lutris's remove_unused_categories (its sidebar refresh) finds nothing to clean
    let check = |step: &str| {
        let ours = console_cats_of(&w, &ids);
        assert_eq!(
            lutris_cats_of(&fx, &ids),
            ours,
            "after {step}: Lutris's Game.get_categories() differs from the console's read"
        );
        let before = cat_rows(&w.paths);
        lutris_flags(&fx, &["cat", "prune"]);
        assert_eq!(
            cat_rows(&w.paths),
            before,
            "after {step}: Lutris's remove_unused_categories changed the rows"
        );
    };
    check("the start");
    w.add_game(900_003, &CatRef::new("Readback A")).unwrap();
    check("a new category");
    w.add_game(900_004, &cat_ref(&w, "Readback A")).unwrap();
    check("an add to it");
    w.rename(&cat_ref(&w, "Readback A"), "Readback B").unwrap();
    check("a rename");
    w.add_game(900_005, &CatRef::new("Readback C")).unwrap();
    w.merge(&cat_ref(&w, "Readback C"), &cat_ref(&w, "Readback B"))
        .unwrap();
    check("a merge");
    assert!(lutris_cats_of(&fx, &[900_005])[&900_005].contains(&"Readback B".to_string()));
    w.remove_game(900_003, &cat_ref(&w, "Readback B")).unwrap();
    check("a remove");
    w.set_flag(900_003, Flag::Favorite, true).unwrap();
    check("favourite on");
    w.set_flag(900_003, Flag::Hidden, true).unwrap();
    check("hidden on");
    w.set_flag(900_003, Flag::Favorite, false).unwrap();
    check("favourite off");
    for id in [900_004, 900_005] {
        w.remove_game(id, &cat_ref(&w, "Readback B")).unwrap();
    }
    check("the last member removed");
    assert!(
        !w.pga_categories()
            .unwrap()
            .iter()
            .any(|(_, n)| n == "Readback B"),
        "the emptied category is gone"
    );
    w.add_game(900_006, &CatRef::new("Readback D")).unwrap();
    w.delete(&cat_ref(&w, "Readback D")).unwrap();
    check("a delete");
}
