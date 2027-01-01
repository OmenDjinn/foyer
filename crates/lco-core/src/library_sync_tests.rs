use super::*;
use crate::categories::steam_world::{GAMES, library};
use rusqlite::Connection;

struct Two {
    dir: tempfile::TempDir,
    ours: Writer,
    theirs: Writer,
}

impl Two {
    fn new() -> Two {
        let dir = tempfile::tempdir().unwrap();
        let ours = library(&dir.path().join("ours"), GAMES);
        let theirs = library(&dir.path().join("theirs"), GAMES);
        Two { dir, ours, theirs }
    }
    /// A program of its own, and its path.
    fn exe(&self, name: &str) -> String {
        let f = self.dir.path().join(format!("{name}.exe"));
        std::fs::write(&f, name).unwrap();
        f.to_string_lossy().into_owned()
    }
    fn look(&self) -> Plan {
        look(&self.ours, &self.theirs).unwrap()
    }
    fn sync(&self) -> Plan {
        let p = self.look();
        carry_out(&self.ours, &self.theirs, &p, false).unwrap();
        p
    }
}

fn db(w: &Writer) -> Connection {
    Connection::open(&w.paths.pga_path).unwrap()
}

/// A game with its file of settings.
fn put(w: &Writer, id: i64, name: &str, runner: &str, yml: &str) {
    let config = format!("{name}-{id}");
    db(w)
        .execute(
            "INSERT INTO games (id, name, slug, runner, platform, installed, configpath, playtime) \
             VALUES (?1, ?2, ?2, ?3, 'P', 1, ?4, 1.5)",
            rusqlite::params![id, name, runner, config],
        )
        .unwrap();
    let f = w.paths.settings_dir().join(format!("games/{config}.yml"));
    std::fs::write(f, yml).unwrap();
}

fn of_store(w: &Writer, id: i64, name: &str, service: &str, number: &str) {
    put(
        w,
        id,
        name,
        if service == "steam" { "steam" } else { "wine" },
        "game: {}\n",
    );
    db(w)
        .execute(
            "UPDATE games SET service = ?1, service_id = ?2 WHERE id = ?3",
            rusqlite::params![service, number, id],
        )
        .unwrap();
}

/// The installed games but the one every library of these tests has.
fn names(w: &Writer) -> Vec<String> {
    let c = db(w);
    let mut st = c
        .prepare("SELECT name FROM games WHERE installed = 1 AND id != 900100 ORDER BY name")
        .unwrap();
    let l = st.query_map([], |r| r.get(0)).unwrap();
    l.map(Result::unwrap).collect()
}

fn yml(w: &Writer, name: &str) -> String {
    let config: String = db(w)
        .query_row(
            "SELECT configpath FROM games WHERE name = ?1 AND installed = 1",
            [name],
            |r| r.get(0),
        )
        .unwrap();
    std::fs::read_to_string(w.paths.settings_dir().join(format!("games/{config}.yml"))).unwrap()
}

#[test]
fn both_hold_the_same_games_and_the_second_look_finds_nothing_to_do() {
    let t = Two::new();
    let (a, b) = (t.exe("alpha"), t.exe("beta"));
    put(
        &t.ours,
        900201,
        "alpha",
        "wine",
        &format!("game:\n  exe: {a}\nwine:\n  version: w1\n"),
    );
    put(
        &t.theirs,
        900301,
        "beta",
        "linux",
        &format!("game:\n  exe: {b}\n"),
    );
    let c = db(&t.theirs);
    c.execute_batch("INSERT INTO categories VALUES (7, 'favorite'); INSERT INTO games_categories VALUES (900301, 7)")
        .unwrap();
    let covers = t.theirs.paths.data_dir.join("coverart");
    std::fs::create_dir_all(&covers).unwrap();
    std::fs::write(covers.join("beta.jpg"), "picture").unwrap();

    let p = t.sync();
    assert_eq!((p.to_ours, p.to_theirs, p.both, p.held), (1, 1, 0, false));
    assert_eq!(names(&t.ours), ["alpha", "beta"]);
    assert_eq!(names(&t.theirs), ["alpha", "beta"]);
    assert_eq!(yml(&t.ours, "beta"), yml(&t.theirs, "beta"));
    assert!(t.ours.paths.data_dir.join("coverart/beta.jpg").is_file());
    let favorite: i64 = db(&t.ours)
        .query_row(
            "SELECT COUNT(*) FROM games_categories l JOIN categories c ON c.id = l.category_id \
             JOIN games g ON g.id = l.game_id WHERE c.name = 'favorite' AND g.name = 'beta'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(favorite, 1);

    let p = t.look();
    assert!(!p.changes(), "{p:?}");
    assert_eq!(p.both, 2);
}

#[test]
fn no_game_stands_twice() {
    let t = Two::new();
    let (a, b) = (t.exe("alpha"), t.exe("beta"));
    std::os::unix::fs::symlink(&a, t.dir.path().join("link.exe")).unwrap();
    // Steam's number in the row on one side, only in the file of settings on the other
    of_store(&t.ours, 900201, "Portal 2", "steam", "620");
    put(
        &t.theirs,
        900301,
        "My Portal",
        "steam",
        "game:\n  appid: '620'\n",
    );
    // the same number of another store
    of_store(&t.ours, 900202, "Gwent", "gog", "77");
    of_store(&t.theirs, 900302, "GWENT", "gog", "77");
    // the same program by another way, with another name
    put(
        &t.ours,
        900203,
        "alpha",
        "wine",
        &format!("game:\n  exe: {a}\n  prefix: /p\n"),
    );
    let link = t.dir.path().join("link.exe");
    put(
        &t.theirs,
        900303,
        "Alpha One",
        "wine",
        &format!("game:\n  exe: {}\n  prefix: /p/\n", link.display()),
    );
    // the same program once on both sides, only the Wine folder was changed
    put(
        &t.ours,
        900204,
        "beta",
        "wine",
        &format!("game:\n  exe: {b}\n  prefix: /new\n"),
    );
    put(
        &t.theirs,
        900304,
        "beta",
        "wine",
        &format!("game:\n  exe: {b}\n  prefix: /old\n"),
    );
    let p = t.look();
    assert!(!p.changes(), "{p:?}");
    assert_eq!((p.both, p.of_steam), (4, 1));
}

#[test]
fn the_same_name_or_a_program_with_other_arguments_is_another_game() {
    let t = Two::new();
    let (a, b, e) = (t.exe("alpha"), t.exe("beta"), t.exe("emu"));
    put(
        &t.ours,
        900201,
        "Doom",
        "wine",
        &format!("game:\n  exe: {a}\n"),
    );
    put(
        &t.theirs,
        900301,
        "Doom",
        "wine",
        &format!("game:\n  exe: {b}\n"),
    );
    for (w, id, args) in [
        (&t.ours, 900202, "one"),
        (&t.theirs, 900302, "two"),
        (&t.theirs, 900303, "three"),
    ] {
        put(
            w,
            id,
            args,
            "linux",
            &format!("game:\n  exe: {e}\n  args: {args}\n"),
        );
    }
    let p = t.sync();
    assert_eq!((p.to_ours, p.to_theirs), (3, 2));
    assert_eq!(names(&t.ours), ["Doom", "Doom", "one", "three", "two"]);
    assert_eq!(names(&t.theirs), names(&t.ours));
    assert!(!t.look().changes());
    // each side gets one new game of a program the other ones run on as well: they were taken for one another (2027-01-01)
    for (w, id, name) in [(&t.ours, 900411, "four"), (&t.theirs, 900511, "five")] {
        let y = format!("game:\n  exe: {e}\n  args: {name}\n");
        put(w, id, name, "linux", &y);
    }
    // and of a program that no other runs on
    let f = t.exe("launcher");
    for (w, id, name) in [(&t.ours, 900412, "six"), (&t.theirs, 900512, "seven")] {
        let y = format!("game:\n  exe: {f}\n  args: {name}\n");
        put(w, id, name, "linux", &y);
    }
    let p = t.sync();
    assert_eq!((p.to_ours, p.to_theirs), (2, 2));
    assert_eq!(names(&t.ours).len(), 9);
    assert_eq!(names(&t.theirs), names(&t.ours));
    // the arguments were changed in one of the two: that is still the same game
    let g = t.exe("gamma");
    put(
        &t.ours,
        900613,
        "Gamma: Two",
        "wine",
        &format!("game:\n  exe: {g}\n  args: -skip\n"),
    );
    put(
        &t.theirs,
        900713,
        "gamma two",
        "wine",
        &format!("game:\n  exe: {g}\n"),
    );
    assert!(!t.look().changes());
}

#[test]
fn what_is_taken_out_on_one_side_goes_out_on_the_other_and_its_files_stay() {
    let t = Two::new();
    for (i, n) in ["a", "b", "c", "d", "e"].iter().enumerate() {
        let exe = t.exe(n);
        put(
            &t.theirs,
            900301 + i as i64,
            n,
            "linux",
            &format!("game:\n  exe: {exe}\n"),
        );
    }
    t.sync();
    db(&t.theirs)
        .execute("DELETE FROM games WHERE name = 'a'", [])
        .unwrap();
    db(&t.ours)
        .execute(
            "UPDATE games SET installed = 0, configpath = '' WHERE name = 'b'",
            [],
        )
        .unwrap();
    let p = t.sync();
    assert_eq!((p.out_of_ours, p.out_of_theirs, p.held), (1, 1, false));
    assert_eq!(names(&t.ours), ["c", "d", "e"]);
    assert_eq!(names(&t.theirs), ["c", "d", "e"]);
    assert!(t.dir.path().join("a.exe").is_file() && t.dir.path().join("b.exe").is_file());
    assert!(!t.look().changes());
}

#[test]
fn many_gone_at_once_are_held_until_somebody_says_so() {
    let t = Two::new();
    for (i, n) in ["a", "b", "c", "d", "e"].iter().enumerate() {
        let exe = t.exe(n);
        put(
            &t.theirs,
            900301 + i as i64,
            n,
            "linux",
            &format!("game:\n  exe: {exe}\n"),
        );
    }
    t.sync();
    db(&t.theirs)
        .execute("DELETE FROM games WHERE name IN ('a', 'b', 'c')", [])
        .unwrap();
    for _ in 0..2 {
        let p = t.sync();
        assert!(p.held);
        assert_eq!((p.out_of_ours, p.to_theirs), (3, 0));
        assert_eq!(names(&t.ours).len(), 5);
    }
    // put them back
    forget(&t.ours);
    assert_eq!(t.sync().to_theirs, 3);
    assert_eq!(names(&t.theirs).len(), 5);
    // or take them out
    db(&t.theirs)
        .execute("DELETE FROM games WHERE name IN ('a', 'b', 'c')", [])
        .unwrap();
    carry_out(&t.ours, &t.theirs, &t.look(), true).unwrap();
    assert_eq!(names(&t.ours), ["d", "e"]);
    assert!(!t.look().changes());
}

#[test]
fn a_library_that_was_made_anew_is_not_taken_for_the_one_before() {
    let t = Two::new();
    let (a, b) = (t.exe("alpha"), t.exe("beta"));
    put(
        &t.theirs,
        900301,
        "alpha",
        "linux",
        &format!("game:\n  exe: {a}\n"),
    );
    t.sync();
    // the same number, and quite another game
    db(&t.theirs)
        .execute("DELETE FROM games WHERE id = 900301", [])
        .unwrap();
    std::fs::remove_file(t.theirs.paths.settings_dir().join("games/alpha-900301.yml")).unwrap();
    put(
        &t.theirs,
        900301,
        "beta",
        "linux",
        &format!("game:\n  exe: {b}\n"),
    );
    let p = t.look();
    assert_eq!((p.to_ours, p.out_of_ours, p.held), (1, 1, true));
}

#[test]
fn options_that_are_changed_later_stay_on_their_side() {
    let t = Two::new();
    let (a, b) = (t.exe("alpha"), t.exe("beta"));
    put(
        &t.theirs,
        900301,
        "alpha",
        "wine",
        &format!("game:\n  exe: {a}\n"),
    );
    t.sync();
    let config: String = db(&t.ours)
        .query_row(
            "SELECT configpath FROM games WHERE name = 'alpha'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let f = t
        .ours
        .paths
        .settings_dir()
        .join(format!("games/{config}.yml"));
    std::fs::write(f, format!("game:\n  exe: {b}\nwine:\n  fsr: true\n")).unwrap();
    assert!(!t.sync().changes());
    assert_eq!(yml(&t.theirs, "alpha"), format!("game:\n  exe: {a}\n"));
}

#[test]
fn a_game_without_a_wine_version_keeps_the_one_it_ran_with() {
    let t = Two::new();
    let global = t.theirs.paths.settings_dir().join("runners");
    std::fs::create_dir_all(&global).unwrap();
    std::fs::write(global.join("wine.yml"), "wine:\n  version: ge-8\n").unwrap();
    let (a, b, c) = (t.exe("a"), t.exe("b"), t.exe("c"));
    put(
        &t.theirs,
        900301,
        "a",
        "wine",
        &format!("game:\n  exe: {a}\nwine: {{}}\n"),
    );
    put(
        &t.theirs,
        900302,
        "b",
        "wine",
        &format!("game:\n  exe: {b}\nwine:\n  fsr: true\n"),
    );
    put(
        &t.theirs,
        900303,
        "c",
        "wine",
        &format!("game:\n  exe: {c}\nwine:\n  version: own\n"),
    );
    std::fs::create_dir_all(t.theirs.paths.data_dir.join("runners/wine/ge-8/bin")).unwrap();
    std::fs::write(
        t.theirs.paths.data_dir.join("runners/wine/ge-8/bin/wine"),
        "w",
    )
    .unwrap();
    t.sync();
    let wine = t.ours.paths.data_dir.join("runners/wine/ge-8/bin/wine");
    assert!(wine.is_file());
    for (n, version, fsr) in [
        ("a", "ge-8", false),
        ("b", "ge-8", true),
        ("c", "own", false),
    ] {
        let y: Yaml = serde_yaml::from_str(&yml(&t.ours, n)).unwrap();
        assert_eq!(y["wine"]["version"].as_str(), Some(version), "{n}");
        assert_eq!(y["wine"].get("fsr").is_some(), fsr, "{n}");
    }
}

#[test]
fn a_game_of_a_store_that_comes_back_keeps_its_time() {
    let t = Two::new();
    of_store(&t.theirs, 900301, "Gwent", "gog", "77");
    of_store(&t.ours, 900201, "Gwent", "gog", "77");
    db(&t.ours)
        .execute(
            "UPDATE games SET installed = 0, playtime = 40 WHERE id = 900201",
            [],
        )
        .unwrap();
    t.sync();
    let (id, time): (i64, f64) = db(&t.ours)
        .query_row(
            "SELECT id, playtime FROM games WHERE installed = 1 AND service_id = '77'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!((id, time), (900201, 40.0));
}

#[test]
fn a_write_that_fails_leaves_no_file_behind() {
    let t = Two::new();
    let a = t.exe("alpha");
    put(
        &t.theirs,
        900301,
        "alpha",
        "linux",
        &format!("game:\n  exe: {a}\n"),
    );
    let p = t.look();
    db(&t.ours)
        .execute_batch(
            "CREATE TRIGGER no BEFORE INSERT ON games BEGIN SELECT RAISE(ABORT, 'no'); END",
        )
        .unwrap();
    assert!(carry_out(&t.ours, &t.theirs, &p, false).is_err());
    let games = t.ours.paths.settings_dir().join("games");
    assert_eq!(std::fs::read_dir(games).unwrap().count(), 0);
    db(&t.ours).execute_batch("DROP TRIGGER no").unwrap();
    assert_eq!(t.sync().to_ours, 1);
    assert_eq!(names(&t.ours), ["alpha"]);
}

#[test]
fn global_options_come_over_once_and_ours_are_kept() {
    let t = Two::new();
    let (src, dst) = (t.theirs.paths.settings_dir(), t.ours.paths.settings_dir());
    for (d, f, text) in [
        (src, "runners/wine.yml", "wine:\n  version: theirs\n"),
        (src, "system.yml", "system:\n  gamemode: true\n"),
        (dst, "runners/wine.yml", "wine:\n  version: ours\n"),
        (dst, "runners/linux.yml", "linux:\n  args: x\n"),
    ] {
        std::fs::create_dir_all(d.join("runners")).unwrap();
        std::fs::write(d.join(f), text).unwrap();
    }
    assert_eq!(global_options(&t.theirs.paths).len(), 2);
    let keep = import_global(&t.ours, &t.theirs.paths, &t.dir.path().join("bk")).unwrap();
    let read = |p: PathBuf| std::fs::read_to_string(p).unwrap();
    assert_eq!(
        read(dst.join("runners/wine.yml")),
        "wine:\n  version: theirs\n"
    );
    assert_eq!(read(dst.join("system.yml")), "system:\n  gamemode: true\n");
    assert_eq!(read(dst.join("runners/linux.yml")), "linux:\n  args: x\n");
    assert_eq!(
        read(keep.join("runners/wine.yml")),
        "wine:\n  version: ours\n"
    );
    // from here on each has its own
    std::fs::write(src.join("runners/wine.yml"), "wine:\n  version: newer\n").unwrap();
    t.sync();
    assert_eq!(
        read(dst.join("runners/wine.yml")),
        "wine:\n  version: theirs\n"
    );
}
