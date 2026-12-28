//! The filter of a console on a library of the test's own: when the scan runs that keeps the engine's data up to date,
//! and the list in the engine's groups. SPDX-License-Identifier: GPL-3.0-only

use super::tests::PGA;
use super::*;
use crate::live::captures::tests::{Rig, rig_with};
use slint::Model;
use std::sync::mpsc::{Receiver, channel};

struct Lab {
    r: Rig,
    /// what each scan answers, as soon as it has ended
    ends: Receiver<Option<usize>>,
    pga: rusqlite::Connection,
}

/// Three games: Alder is in the collections Couch and Zen, Birch in Couch, Cedar in none.
fn lab() -> Lab {
    let (tx, ends) = channel();
    let tx = Mutex::new(tx);
    let r = rig_with("_golden-api134", |tmp| {
        let root = tmp.join("lutris");
        std::fs::create_dir(&root).unwrap();
        let paths = LutrisPaths::for_data_dir(&root);
        let games = "INSERT INTO games (id, name, slug, runner, installed, playtime) VALUES
            (1, 'Alder', 'alder', 'wine', 1, 2.0), (2, 'Birch', 'birch', 'linux', 1, 0),
            (3, 'Cedar', 'cedar', 'linux', 1, 0);
            INSERT INTO categories VALUES (1, 'favorite'), (2, 'Couch'), (3, 'Zen');
            INSERT INTO games_categories VALUES (1, 2), (1, 3), (2, 2);";
        let pga = rusqlite::Connection::open(&paths.pga_path).unwrap();
        pga.execute_batch(&format!("{PGA}{games}")).unwrap();
        let of = paths.clone();
        let scan = move |state| {
            let r = lco_org::scan::scan_library(&of, false, state);
            tx.lock().unwrap().send(r).unwrap();
            r
        };
        let cmd = lco_core::lutris_helper::HelperCmd::off("python3".into(), "a test".into());
        let setup = crate::LaunchSetup {
            cmd,
            policy: lco_core::policy::WritePolicy::Off("a test".into()),
            root,
            key_of: Box::new(|id| id.to_string()),
            state_db: Some(tmp.join("state.db")),
            identity_scan: Some(Arc::new(scan)),
        };
        let writer = Writer::new(paths, tmp.join("backups"), setup.policy.clone());
        (Some(writer), Some(Arc::new(setup)))
    });
    let pga = rusqlite::Connection::open(r.tmp.path().join("lutris/pga.db")).unwrap();
    Lab { r, ends, pga }
}

impl Lab {
    fn live(&self) -> &Rc<Live> {
        &self.r.live
    }

    /// A scan is under way (none has ended for the console before [`Self::scanned`] says so).
    fn scans(&self) -> bool {
        self.live().org_scan_on.get()
    }

    /// The scan that runs has ended, and the console hears of it.
    fn scanned(&self) {
        assert!(self.scans());
        let end = self.ends.recv_timeout(Duration::from_secs(20)).unwrap();
        self.live().org_scan_done(end);
    }

    /// Lutris changed its library, and the console reads it.
    fn lutris(&self, sql: &str) {
        self.pga.execute_batch(sql).unwrap();
        self.live().read_library();
    }

    /// The engine's answers are taken in until `is` holds.
    fn until(&self, what: &str, is: impl Fn(&Lab) -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        while !is(self) {
            assert!(Instant::now() < end, "{what}: {:?}", self.groups());
            LiveOrg::run(self.live(), |h| {
                lco_org::drain_one(h);
            });
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn names(games: &Value) -> Vec<String> {
        let Value::Model(m) = games else {
            return vec![];
        };
        m.iter().map(|g| text(&field(&g, "name"))).collect()
    }

    /// Each group of the list with its games.
    fn groups(&self) -> Vec<(String, Vec<String>)> {
        let Value::Model(m) = self.r.get("Library", "groups") else {
            return vec![];
        };
        m.iter()
            .map(|g| (text(&field(&g, "title")), Self::names(&field(&g, "games"))))
            .collect()
    }

    fn titles(&self) -> Vec<String> {
        self.groups().into_iter().map(|g| g.0).collect()
    }

    /// The library with its filter open: the scan is through, and the list stands in the user's collections.
    fn by_collection(&self) {
        self.live().go("library", "", "");
        self.live().open_layer("filter", "");
        self.scanned();
        self.live()
            .org_do(|h| assert!(lco_org::set_group(h, "lutris.category")));
        self.until("the collections as groups", |l| l.groups().len() == 3);
    }

    fn at(&self) -> [i64; 4] {
        let p = [
            "selected-index",
            "selected-section-index",
            "selected-in-section",
            "selected-row",
        ];
        p.map(|p| num(&self.r.get("Library", p)) as i64)
    }
}

#[test]
fn a_scan_runs_when_the_engine_is_made_and_after_every_reading_while_it_is_there() {
    let l = lab();
    assert!(!l.scans(), "not at the start");
    l.live().open_layer("filter", "");
    assert!(l.scans());
    l.scanned();
    assert!(!l.scans(), "its answer starts no other");
    l.live().read_library();
    assert!(l.scans());
    // what is read while one runs may be news to it: one more, however often that happens
    l.live().read_library();
    l.live().read_library();
    l.scanned();
    assert!(l.scans());
    l.scanned();
    assert!(!l.scans());
    assert!(l.ends.try_recv().is_err());
}

#[test]
fn without_the_engine_a_scan_runs_only_for_a_change_of_the_collections() {
    let l = lab();
    l.live().read_library();
    l.lutris("UPDATE games SET playtime = 3, lastplayed = 1700000000 WHERE id = 2");
    l.lutris("INSERT INTO games_categories VALUES (2, 1)");
    assert!(!l.scans());
    assert!(l.live().org.borrow().is_none());
    let mut then = |sql: &str| {
        l.lutris(sql);
        l.scanned();
        assert!(!l.scans(), "{sql}");
        assert!(l.live().org.borrow().is_none(), "{sql}");
        let db = lco_state::StateDb::open(&l.r.tmp.path().join("state.db")).unwrap();
        let mut all: Vec<String> = (db.console_categories().unwrap().into_iter())
            .filter(|c| c.attention.is_empty())
            .map(|c| c.name)
            .collect();
        all.sort();
        all
    };
    let new =
        "INSERT INTO categories VALUES (4, 'Attic'); INSERT INTO games_categories VALUES (3, 4)";
    assert_eq!(then(new), ["Attic", "Couch", "Zen"]);
    // one after the other they are all believed
    let gone = |id: i64| {
        format!(
            "DELETE FROM games_categories WHERE category_id = {id}; DELETE FROM categories WHERE id = {id}"
        )
    };
    assert_eq!(then(&gone(2)), ["Attic", "Zen"]);
    assert_eq!(then(&gone(3)), ["Attic"]);
    assert_eq!(then(&gone(4)), Vec::<String>::new());
}

#[test]
fn a_game_in_two_groups_is_one_game_of_the_list_and_a_new_collection_is_a_new_group() {
    let l = lab();
    l.by_collection();
    let groups = |all: &[(&str, &[&str])]| -> Vec<(String, Vec<String>)> {
        let own = |g: &[&str]| g.iter().map(|x| x.to_string()).collect();
        all.iter().map(|(t, g)| (t.to_string(), own(g))).collect()
    };
    let none = l.titles().pop().unwrap();
    assert_eq!(
        l.groups(),
        groups(&[
            ("Couch", &["Alder", "Birch"]),
            ("Zen", &["Alder"]),
            (&none, &["Cedar"]),
        ])
    );
    let games = || Lab::names(&l.r.get("Library", "games"));
    let head = || text(&l.r.get("Library", "view-subtitle"));
    assert_eq!(games(), ["Alder", "Birch", "Cedar"]);
    assert_eq!(head(), "3 games");

    l.lutris("INSERT INTO categories VALUES (4, 'Attic'); INSERT INTO games_categories VALUES (3, 4), (1, 4)");
    l.scanned();
    l.until("the new group", |l| l.titles() == ["Attic", "Couch", "Zen"]);
    assert_eq!(games(), ["Alder", "Cedar", "Birch"]);
    assert_eq!(head(), "3 games");

    // a closed group shows no game, and the list has them all the same
    let Value::Model(m) = l.r.get("Library", "groups") else {
        panic!("no groups");
    };
    let couch = text(&field(&m.row_data(1).unwrap(), "id"));
    l.live().org_do(|h| lco_org::toggle_group(h, &couch));
    let left = groups(&[
        ("Attic", &["Alder", "Cedar"]),
        ("Couch", &[]),
        ("Zen", &["Alder"]),
    ]);
    assert_eq!(l.groups(), left);
    assert_eq!(games(), ["Alder", "Cedar"]);
    assert_eq!(head(), "3 games");
}

#[test]
fn the_cursor_stays_on_the_game_and_in_its_group() {
    let l = lab();
    l.by_collection();
    // Couch, Alder, Birch, Zen, Alder, (none), Cedar
    for (row, at) in [(1, [0, 0, 0, 1]), (4, [0, 1, 0, 4]), (6, [2, 2, 0, 6])] {
        l.live().select_row(row);
        assert_eq!(l.at(), at);
        // the list again, as after the game's page
        l.live().show_view();
        assert_eq!(l.at(), at);
    }
}

/// A game is started from the list as the filter's panel has set it, and called off: the filter left with the page, so the list is back in the
/// console's own order and says so, with the cursor on the game.
#[test]
fn the_list_the_filter_left_behind_is_the_consoles_own_again() {
    let l = lab();
    l.by_collection();
    l.live()
        .org_do(|h| lco_org::set_sort(h, "core.runner"))
        .unwrap();
    let said = |p: &str| text(&l.r.get("Library", p));
    assert_eq!(said("sort"), "core.runner");
    l.live().close_layer();
    l.live().choose("2");
    l.live().go("splash", "", "");
    assert!(
        l.live().org.borrow().is_none(),
        "it leaves with the library"
    );
    l.live().back();
    assert_eq!(l.live().top().route, "library");
    assert_eq!(
        (said("sort"), said("group-by")),
        ("name".into(), "none".into())
    );
    assert_eq!(num(&l.r.get("Library", "sort-index")), 0.0);
    assert!(l.groups().is_empty());
    let games = Lab::names(&l.r.get("Library", "games"));
    assert_eq!(games, ["Alder", "Birch", "Cedar"]);
    assert_eq!((said("view-subtitle"), l.at()[0]), ("3 games".into(), 1));
}
