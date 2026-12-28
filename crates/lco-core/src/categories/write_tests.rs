//! Tests of the category writer (spec 4.3, 4.8, 10.1): each runs on a database the test builds with
//! Lutris's own table layout (`lutris/database/schema.py` of 0.5.22), in a temporary folder that the
//! test's [`WritePolicy::Fixture`] covers. The comparisons with Lutris's own Python API are
//! `core_cat_create_assign`, `core_cat_rename`, `core_cat_delete` and `core_cat_unassign` in
//! `tests/fixture_db.rs` (they need the sandbox; `tests/readback.sh`).

use super::*;
use crate::paths::LutrisPaths;
use crate::policy::{FixtureRoot, Marker, WritePolicy};
use crate::{Error, Result};
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

/// Lutris 0.5.22's tables as `schema.py` makes them (the columns the writer and `cats restore` read;
/// `categories.name` is UNIQUE, `games_categories` has no key and no constraint; `service_id` has no
/// type here, so a test can store an integer in it, as some libraries hold).
const SCHEMA: &str =
    "CREATE TABLE games (id INTEGER PRIMARY KEY, name TEXT, slug TEXT, runner TEXT,
        configpath TEXT, service TEXT, service_id, installed INTEGER);
    CREATE TABLE categories (id INTEGER PRIMARY KEY, name TEXT UNIQUE);
    CREATE TABLE games_categories (game_id INTEGER, category_id INTEGER);";

/// Categories, link rows and the number of games: what a refused write must leave as it was.
type Dump = (Vec<(i64, String)>, Vec<(i64, i64)>, i64);

struct World {
    t: tempfile::TempDir,
    w: Writer,
}

impl World {
    fn pga(&self) -> &Path {
        &self.w.paths.pga_path
    }

    /// A second connection: Lutris (or anyone) writing between the console's reads and writes.
    fn other(&self) -> Connection {
        Connection::open(self.pga()).unwrap()
    }

    fn exec(&self, sql: &str) {
        self.other().execute_batch(sql).unwrap();
    }

    /// Each statement with the one parameter `id` (no SQL text is built with `format!`).
    fn exec_id(&self, sqls: &[&str], id: i64) {
        let c = self.other();
        for sql in sqls {
            c.execute(sql, [id]).unwrap();
        }
    }

    fn cats(&self) -> Vec<(i64, String)> {
        all_categories(&self.other()).unwrap()
    }

    /// Every link row, sorted (duplicates kept).
    fn links(&self) -> Vec<(i64, i64)> {
        let c = self.other();
        let mut st = c
            .prepare(
                "SELECT game_id, category_id FROM games_categories ORDER BY game_id, category_id",
            )
            .unwrap();
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap()
    }

    fn members(&self, cid: i64) -> Vec<i64> {
        self.links()
            .into_iter()
            .filter(|(_, c)| *c == cid)
            .map(|(g, _)| g)
            .collect()
    }

    fn id_of(&self, exact: &str) -> Option<i64> {
        self.cats()
            .into_iter()
            .find(|(_, n)| n == exact)
            .map(|(i, _)| i)
    }

    /// The registry's view of the pga row with this exact name.
    fn cat(&self, exact: &str) -> CatRef {
        CatRef {
            name: normalize_name(exact),
            lutris_id: Some(
                self.id_of(exact)
                    .unwrap_or_else(|| panic!("no category {exact}")),
            ),
            lutris_name: Some(exact.to_string()),
        }
    }

    /// The registry's view of what an add returned.
    fn added(&self, a: &Added) -> CatRef {
        CatRef {
            name: normalize_name(&a.lutris_name),
            lutris_id: Some(a.lutris_id),
            lutris_name: Some(a.lutris_name.clone()),
        }
    }

    fn dump(&self) -> Dump {
        let games: i64 = self
            .other()
            .query_row("SELECT COUNT(*) FROM games", [], |r| r.get(0))
            .unwrap();
        (self.cats(), self.links(), games)
    }

    fn backups(&self) -> PathBuf {
        self.w.backups.clone()
    }

    fn snaps(&self) -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = list_backups(&self.w.backups, &snapshot_prefix(self.pga()))
            .into_iter()
            .map(|(p, _)| p)
            .collect();
        v.sort();
        v
    }
}

/// A fixture world: games 900001..=900025 and 42 (not a fixture id), no category yet.
fn world() -> World {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().canonicalize().unwrap();
    let paths = LutrisPaths::for_data_dir(&root);
    let con = Connection::open(&paths.pga_path).unwrap();
    con.execute_batch(SCHEMA).unwrap();
    for id in (900_001..=900_025).chain([42]) {
        con.execute(
            "INSERT INTO games (id, name, slug) VALUES (?1, ?2, ?2)",
            rusqlite::params![id, format!("game-{id}")],
        )
        .unwrap();
    }
    drop(con);
    let policy = WritePolicy::Fixture(FixtureRoot {
        root: root.clone(),
        marker: Marker {
            dir: root.clone(),
            copy: false,
        },
    });
    let w = Writer::new(paths, root.join("bk"), policy);
    World { t, w }
}

/// `name` made the way Lutris's `Game.add_category` makes it (`INSERT INTO categories(name)` when
/// missing, then a link row for each game, no duplicate check).
fn lutris_add(wd: &World, name: &str, games: &[i64]) -> i64 {
    let c = wd.other();
    let id = match c
        .query_row("SELECT id FROM categories WHERE name = ?1", [name], |r| {
            r.get::<_, i64>(0)
        })
        .optional()
        .unwrap()
    {
        Some(id) => id,
        None => {
            c.execute("INSERT INTO categories (name) VALUES (?1)", [name])
                .unwrap();
            c.last_insert_rowid()
        }
    };
    for g in games {
        c.execute(
            "INSERT INTO games_categories (game_id, category_id) VALUES (?1, ?2)",
            [*g, id],
        )
        .unwrap();
    }
    id
}

fn refused<T: std::fmt::Debug>(r: Result<T>) -> Refusal {
    match r {
        Err(Error::Refused(x)) => x,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn set_hook(f: impl FnMut(&Path) + 'static) {
    AFTER_COMMIT.with(|h| *h.borrow_mut() = Some(Box::new(f)));
}

fn clear_hook() {
    AFTER_COMMIT.with(|h| *h.borrow_mut() = None);
}

fn set_mode(p: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    let mut perm = std::fs::metadata(p).unwrap().permissions();
    perm.set_mode(mode);
    std::fs::set_permissions(p, perm).unwrap();
}

/// The identity rows state.db would hold for every game of the world now (each game at its own id).
fn identities(wd: &World) -> Vec<IdentityRow> {
    let c = wd.other();
    let mut st = c
        .prepare("SELECT id, COALESCE(slug, ''), COALESCE(configpath, '') FROM games")
        .unwrap();
    st.query_map([], |r| {
        let (id, slug, cp): (i64, String, String) = (r.get(0)?, r.get(1)?, r.get(2)?);
        Ok(IdentityRow {
            game_id: id,
            fingerprint: lco_base::ident::lutris_fingerprint(&lco_base::ident::LutrisFingerprint {
                slug: &slug,
                ..Default::default()
            }),
            suffix: lco_base::detail_suffix(&cp).to_string(),
        })
    })
    .unwrap()
    .collect::<rusqlite::Result<Vec<_>>>()
    .unwrap()
}

// ---------------------------------------------------------------------------------------------
// the ids of spec 10.1, 10.8 and 10.9 that live in lco-core's unit tests
// ---------------------------------------------------------------------------------------------

#[test]
fn core_cat_nfd_name() {
    let wd = world();
    // Lutris keeps an NFD name as it is (strip_category_name only trims and collapses spaces)
    let nfd = "Cafe\u{301}";
    let id = lutris_add(&wd, nfd, &[900_001]);
    // the registry knows it by its NFC display name and has not adopted the pga row yet
    let reg = CatRef::new("Café");
    assert_eq!(reg.name, normalize_name(nfd), "NFC display name");
    let a = wd.w.add_game(900_002, &reg).unwrap();
    assert_eq!(a.found, Found::Adopted);
    assert_eq!(
        (a.lutris_id, a.lutris_name.as_str()),
        (id, nfd),
        "exact NFD text kept"
    );
    assert_eq!(wd.cats().len(), 1, "no NFC twin is created");
    assert_eq!(wd.members(id), vec![900_001, 900_002]);
    // the precondition holds the exact bytes: the NFC spelling of the same name does not match
    let wrong = CatRef {
        name: "Café".into(),
        lutris_id: Some(id),
        lutris_name: Some("Café".into()),
    };
    assert_eq!(refused(wd.w.rename(&wrong, "Coffee")), Refusal::Changed);
    // rename with the exact NFD text works
    let r = wd.w.rename(&wd.added(&a), "Café Racer").unwrap();
    assert_eq!(
        r,
        Renamed::Done {
            name: "Café Racer".into(),
            lutris_name: Some("Café Racer".into()),
            check_failed: None,
        }
    );
    assert_eq!(wd.cats(), vec![(id, "Café Racer".to_string())]);
    // an NFD category deletes too
    let id2 = lutris_add(&wd, "Ne\u{301}on", &[900_003]);
    let d = wd.w.delete(&wd.cat("Ne\u{301}on")).unwrap();
    assert_eq!(d.lutris_id, Some(id2));
    assert_eq!(wd.id_of("Ne\u{301}on"), None);
    assert!(wd.members(id2).is_empty());
}

#[test]
fn core_cat_create_after_gone() {
    let reg = [
        RegistryName {
            id: 4,
            name: "RPG",
            attention: "gone-in-lutris",
        },
        RegistryName {
            id: 7,
            name: "Action",
            attention: "",
        },
        RegistryName {
            id: 9,
            name: "Indie",
            attention: "deleted",
        },
    ];
    // a gone-in-lutris row does not count as a duplicate and is revived in place (same id)
    assert_eq!(
        plan_create("RPG", &reg, &["Action"]),
        Ok(("RPG".to_string(), CreatePlan::Revive(4)))
    );
    assert_eq!(
        plan_create("  rpg ", &reg, &["Action"]),
        Ok(("rpg".to_string(), CreatePlan::Revive(4)))
    );
    // a deleted row of the same fold is purged first (its Undo is cancelled)
    assert_eq!(
        plan_create("INDIE", &reg, &[]),
        Ok(("INDIE".to_string(), CreatePlan::ReplaceDeleted(9)))
    );
    // a live registry row, or a pga name, of the same fold is a duplicate
    assert_eq!(plan_create("action", &reg, &[]), Err(NameError::Duplicate));
    assert_eq!(
        plan_create("Rpg", &reg, &["RPG"]),
        Err(NameError::Duplicate)
    );
    assert_eq!(
        plan_create("Strategy", &reg, &["Action"]),
        Ok(("Strategy".to_string(), CreatePlan::New))
    );
    // a create writes nothing in pga.db: the writer has no call for it
}

#[test]
fn core_cat_no_duplicate_link() {
    let wd = world();
    let a = wd.w.add_game(900_001, &CatRef::new("RPG")).unwrap();
    assert!(a.linked && a.found == Found::Created);
    let cat = wd.added(&a);
    let b = wd.w.add_game(900_001, &cat).unwrap();
    assert!(!b.linked, "the second add adds no row");
    assert_eq!(b.found, Found::Kept);
    assert_eq!(wd.links(), vec![(900_001, a.lutris_id)], "one row");
    // a duplicate made by Lutris (it allows them) does not break reads, adds or the removal
    wd.exec_id(
        &[
            "INSERT INTO games_categories VALUES (900002, ?1)",
            "INSERT INTO games_categories VALUES (900002, ?1)",
        ],
        a.lutris_id,
    );
    assert_eq!(game_links(&wd.w.paths, 900_002).unwrap().len(), 2);
    assert!(!wd.w.add_game(900_002, &cat).unwrap().linked);
    assert_eq!(wd.members(a.lutris_id), vec![900_001, 900_002, 900_002]);
    let r = wd.w.remove_game(900_002, &cat).unwrap();
    assert_eq!(r.unlinked, 2, "both identical rows go");
    assert!(!r.category_deleted);
    assert_eq!(wd.members(a.lutris_id), vec![900_001]);
}

#[test]
fn core_cat_add_rechecks_category() {
    // (a) the category row is deleted by a second connection between the dialog and the write: the
    // add makes it again
    let wd = world();
    let id = lutris_add(&wd, "RPG", &[900_001]);
    let cat = wd.cat("RPG");
    wd.exec_id(
        &[
            "DELETE FROM games_categories WHERE category_id = ?1",
            "DELETE FROM categories WHERE id = ?1",
        ],
        id,
    );
    let a = wd.w.add_game(900_002, &cat).unwrap();
    assert_eq!(a.found, Found::Created);
    assert_eq!(a.lutris_name, "RPG");
    assert_eq!(wd.members(a.lutris_id), vec![900_002]);
    // (b) deleted and made again under another spelling: that row is used, with its exact text
    let wd = world();
    lutris_add(&wd, "RPG", &[900_001]);
    let cat = wd.cat("RPG");
    wd.exec("DELETE FROM games_categories; DELETE FROM categories;");
    let other = lutris_add(&wd, "rpg", &[900_003]);
    let a = wd.w.add_game(900_002, &cat).unwrap();
    assert_eq!(
        (a.found, a.lutris_id, a.lutris_name.as_str()),
        (Found::Adopted, other, "rpg")
    );
    assert_eq!(wd.cats().len(), 1);
    // (c) a second connection creates the same name first: the existing row is used
    let wd = world();
    let made = lutris_add(&wd, "Indie", &[]);
    let a = wd.w.add_game(900_001, &CatRef::new("Indie")).unwrap();
    assert_eq!((a.found, a.lutris_id), (Found::Adopted, made));
    assert_eq!(wd.cats(), vec![(made, "Indie".to_string())]);
    // (d) the insert itself: a UNIQUE failure means the row exists, and that row is used
    let c = wd.other();
    assert_eq!(
        insert_or_adopt(&c, "Indie").unwrap(),
        (made, "Indie".to_string(), Found::Adopted)
    );
    let (fresh, _, how) = insert_or_adopt(&c, "Puzzle").unwrap();
    assert_eq!(how, Found::Created);
    assert_ne!(fresh, made);
    // (e) Lutris prunes the category between our commit and the read-back: the add is repeated once
    let wd = world();
    let pga = wd.pga().to_path_buf();
    let calls = std::rc::Rc::new(std::cell::Cell::new(0));
    let c2 = calls.clone();
    set_hook(move |_| {
        c2.set(c2.get() + 1);
        if c2.get() == 1 {
            // Lutris read the category as empty before our commit and deletes it after it
            let c = Connection::open(&pga).unwrap();
            c.execute("DELETE FROM categories WHERE name = 'Retro'", [])
                .unwrap();
        }
    });
    let a = wd.w.add_game(900_001, &CatRef::new("Retro"));
    clear_hook();
    let a = a.unwrap();
    assert_eq!(calls.get(), 2, "written twice");
    assert_eq!(wd.cats(), vec![(a.lutris_id, "Retro".to_string())]);
    assert!(wd.members(a.lutris_id).contains(&900_001));
    // pruned again after the second write: "Lutris removed the category. Try again."
    let wd = world();
    let pga = wd.pga().to_path_buf();
    set_hook(move |_| {
        let c = Connection::open(&pga).unwrap();
        c.execute("DELETE FROM categories WHERE name = 'Retro'", [])
            .unwrap();
    });
    let r = wd.w.add_game(900_001, &CatRef::new("Retro"));
    clear_hook();
    assert_eq!(refused(r), Refusal::Pruned);
    assert_eq!(
        Refusal::Pruned.to_string(),
        "Lutris removed the category. Try again."
    );
    // the game must exist inside the transaction
    let wd = world();
    wd.exec("DELETE FROM games WHERE id = 900001");
    assert_eq!(
        refused(wd.w.add_game(900_001, &CatRef::new("RPG"))),
        Refusal::GameGone
    );
    assert!(wd.cats().is_empty(), "nothing made for a missing game");
}

#[test]
fn core_cat_merge() {
    // renaming onto a case twin: a merge, links without duplicates, one transaction
    let wd = world();
    let big = lutris_add(&wd, "Action", &[900_001, 900_002]);
    let small = lutris_add(&wd, "action", &[900_002, 900_003]);
    let from = wd.cat("action");
    let r = wd.w.rename(&from, "ACTION").unwrap();
    let Renamed::Merge { target } = r else {
        panic!("expected a merge, got {r:?}")
    };
    assert_eq!(target, wd.cat("Action"));
    assert_eq!(
        wd.cats().len(),
        2,
        "the rename itself wrote nothing (the dialog asks first)"
    );
    let m = wd.w.merge(&from, &target).unwrap();
    assert_eq!(m.lutris_id, Some(big));
    assert_eq!(m.lutris_name.as_deref(), Some("Action"));
    assert_eq!(m.moved, 1, "900003 moved; 900002 was in both");
    assert!(m.snapshot.as_ref().is_some_and(|p| p.exists()));
    assert_eq!(wd.cats(), vec![(big, "Action".to_string())]);
    assert_eq!(wd.members(big), vec![900_001, 900_002, 900_003]);
    assert!(wd.members(small).is_empty());
    // an NFC twin of an NFD name merges the same way
    let wd = world();
    let nfd = lutris_add(&wd, "Cafe\u{301}", &[900_001]);
    lutris_add(&wd, "Bistro", &[900_002]);
    let r = wd.w.rename(&wd.cat("Bistro"), "Café").unwrap();
    let Renamed::Merge { target } = r else {
        panic!("expected a merge, got {r:?}")
    };
    assert_eq!(target.lutris_id, Some(nfd));
    wd.w.merge(&wd.cat("Bistro"), &target).unwrap();
    assert_eq!(wd.cats(), vec![(nfd, "Cafe\u{301}".to_string())]);
    assert_eq!(wd.members(nfd), vec![900_001, 900_002]);
    // a case-only rename of the category itself is a plain rename (same id)
    let wd = world();
    let id = lutris_add(&wd, "rpg", &[900_001]);
    let r = wd.w.rename(&wd.cat("rpg"), "RPG").unwrap();
    assert_eq!(
        r,
        Renamed::Done {
            name: "RPG".into(),
            lutris_name: Some("RPG".into()),
            check_failed: None,
        }
    );
    assert_eq!(wd.cats(), vec![(id, "RPG".to_string())]);
    // a target that is only in the registry: the old row takes the target's name
    let wd = world();
    let id = lutris_add(&wd, "Shooters", &[900_004]);
    let m =
        wd.w.merge(&wd.cat("Shooters"), &CatRef::new("Shooter"))
            .unwrap();
    assert_eq!(
        (m.lutris_id, m.lutris_name.as_deref(), m.moved),
        (Some(id), Some("Shooter"), 1)
    );
    assert_eq!(wd.cats(), vec![(id, "Shooter".to_string())]);
    // a merge into itself is refused
    assert!(wd.w.merge(&wd.cat("Shooter"), &wd.cat("Shooter")).is_err());
}

#[test]
fn core_cat_delete_undo() {
    let wd = world();
    let id = lutris_add(&wd, "RPG", &[900_001, 900_002]);
    lutris_add(&wd, "Other", &[900_001]);
    let games_before = wd.dump().2;
    let d = wd.w.delete(&wd.cat("RPG")).unwrap();
    assert_eq!(d.lutris_id, Some(id));
    assert_eq!(d.lutris_name.as_deref(), Some("RPG"));
    assert_eq!(d.members, vec![900_001, 900_002]);
    assert_eq!(wd.id_of("RPG"), None);
    assert!(wd.members(id).is_empty());
    assert_eq!(wd.dump().2, games_before, "games untouched");
    // Undo: the pga category with the exact old text and the saved members
    let u = wd.w.undo_delete(&d).unwrap();
    let new_id = u.lutris_id.expect("re-created");
    assert_eq!(u.relinked, 2);
    assert_eq!(wd.id_of("RPG"), Some(new_id));
    assert_eq!(wd.members(new_id), vec![900_001, 900_002]);
    // refused when the name is taken meanwhile (any spelling of the same fold): nothing written
    let d = wd.w.delete(&wd.cat("RPG")).unwrap();
    lutris_add(&wd, "rpg", &[900_005]);
    let before = wd.dump();
    assert_eq!(refused(wd.w.undo_delete(&d)), Refusal::NameExists);
    assert_eq!(wd.dump(), before);
    // a member deleted from Lutris meanwhile is skipped; with none left no pga row is made
    let wd = world();
    lutris_add(&wd, "Retro", &[900_001, 900_002]);
    let d = wd.w.delete(&wd.cat("Retro")).unwrap();
    wd.exec("DELETE FROM games WHERE id = 900002");
    let u = wd.w.undo_delete(&d).unwrap();
    assert_eq!(u.relinked, 1);
    assert_eq!(wd.members(u.lutris_id.unwrap()), vec![900_001]);
    let d = wd.w.delete(&wd.cat("Retro")).unwrap();
    wd.exec("DELETE FROM games WHERE id = 900001");
    let before = wd.dump();
    assert_eq!(
        wd.w.undo_delete(&d).unwrap(),
        Restored {
            lutris_id: None,
            relinked: 0,
            check_failed: None,
        }
    );
    assert_eq!(
        wd.dump(),
        before,
        "no empty category is left for Lutris to prune"
    );
    // creating the same name inside the 10 s cancels the Undo: the deleted registry row is replaced
    let reg = [RegistryName {
        id: 3,
        name: "Retro",
        attention: "deleted",
    }];
    assert_eq!(
        plan_create("retro", &reg, &[]),
        Ok(("retro".to_string(), CreatePlan::ReplaceDeleted(3)))
    );
}

#[test]
fn core_cat_precondition() {
    let wd = world();
    lutris_add(&wd, "RPG", &[900_001, 900_002]);
    let stale = wd.cat("RPG");
    // Lutris renames it in between
    wd.exec("UPDATE categories SET name = 'Role-playing' WHERE name = 'RPG'");
    let before = wd.dump();
    assert_eq!(refused(wd.w.rename(&stale, "Roleplay")), Refusal::Changed);
    assert_eq!(refused(wd.w.delete(&stale)), Refusal::Changed);
    assert_eq!(refused(wd.w.remove_game(900_001, &stale)), Refusal::Changed);
    assert_eq!(wd.dump(), before, "nothing changed");
    assert_eq!(
        Refusal::Changed.to_string(),
        "changed outside the console, reloaded"
    );
    assert_eq!(
        error_kind(&Error::Refused(Refusal::Changed)),
        WriteErrorKind::Changed
    );
    // with the current text the same calls go through
    assert!(matches!(
        wd.w.rename(&wd.cat("Role-playing"), "Roleplay").unwrap(),
        Renamed::Done { .. }
    ));
}

#[test]
fn core_cat_prune_race() {
    let wd = world();
    let id = lutris_add(&wd, "RPG", &[900_001, 900_002]);
    let cat = wd.cat("RPG");
    let r = wd.w.remove_game(900_001, &cat).unwrap();
    assert_eq!(
        r,
        Removed {
            unlinked: 1,
            category_deleted: false,
            check_failed: None,
        }
    );
    assert_eq!(wd.id_of("RPG"), Some(id), "a member is left: the row stays");
    // the last member: the row goes in the same transaction, and the caller keeps the registry row
    // pending (lutris_id NULL, last_count 0, member_keys '', attention '': 4.3, F2)
    let r = wd.w.remove_game(900_002, &cat).unwrap();
    assert_eq!(
        r,
        Removed {
            unlinked: 1,
            category_deleted: true,
            check_failed: None,
        }
    );
    assert_eq!(wd.id_of("RPG"), None);
    assert!(wd.links().is_empty());
    // the next add to that registry row (its old lutris_id) makes the pga row again
    let a = wd.w.add_game(900_003, &cat).unwrap();
    assert_eq!(a.found, Found::Created);
    // removing from a category with no pga row writes nothing
    let before = wd.dump();
    assert_eq!(
        wd.w.remove_game(900_003, &CatRef::new("Pending")).unwrap(),
        Removed {
            unlinked: 0,
            category_deleted: false,
            check_failed: None,
        }
    );
    assert_eq!(wd.dump(), before);
}

#[test]
fn core_cat_remove_delete_precondition_name() {
    let wd = world();
    // category 12 "RPG" as the console last saw it
    wd.exec(
        "INSERT INTO categories (id, name) VALUES (12, 'RPG'); INSERT INTO games_categories VALUES (900001, 12);",
    );
    lutris_add(&wd, "Action", &[900_002]);
    let stale = wd.cat("RPG");
    // Lutris empties and prunes it, and makes "Strategy", which gets id 12 again
    wd.exec(
        "DELETE FROM games_categories WHERE category_id = 12; DELETE FROM categories WHERE id = 12;
         INSERT INTO categories (id, name) VALUES (12, 'Strategy'); INSERT INTO games_categories VALUES (900003, 12);",
    );
    let before = wd.dump();
    let action = wd.cat("Action");
    assert_eq!(refused(wd.w.remove_game(900_003, &stale)), Refusal::Changed);
    // no Undo closure is made: the delete returns no Deleted
    assert_eq!(refused(wd.w.delete(&stale)), Refusal::Changed);
    // the rename-merge, with the stale category as the old side and as the target
    assert_eq!(refused(wd.w.merge(&stale, &action)), Refusal::Changed);
    assert_eq!(refused(wd.w.merge(&action, &stale)), Refusal::Changed);
    assert_eq!(refused(wd.w.rename(&stale, "Shooter")), Refusal::Changed);
    assert_eq!(wd.dump(), before, "Strategy and its links are unchanged");
    assert_eq!(wd.members(12), vec![900_003]);
}

#[test]
fn core_cat_create_and_assign_undo() {
    let wd = world();
    // New category..., then the focused game in it: one Undo covers both
    let (name, plan) = plan_create("Indie", &[], &[]).unwrap();
    assert_eq!(plan, CreatePlan::New);
    let a = wd.w.add_game(900_001, &CatRef::new(name)).unwrap();
    assert_eq!(a.found, Found::Created);
    let u = wd.w.undo_add(900_001, &a).unwrap();
    assert_eq!(
        u,
        Removed {
            unlinked: 1,
            category_deleted: true,
            check_failed: None,
        }
    );
    assert!(wd.cats().is_empty() && wd.links().is_empty());
    // a second Undo does nothing (and is no error)
    let before = wd.dump();
    assert_eq!(
        wd.w.undo_add(900_001, &a).unwrap(),
        Removed {
            unlinked: 0,
            category_deleted: false,
            check_failed: None,
        }
    );
    assert_eq!(wd.dump(), before);
    // the Undo of an add that found the game already in the category leaves its link alone
    let id = lutris_add(&wd, "RPG", &[900_002]);
    let again = wd.w.add_game(900_002, &wd.cat("RPG")).unwrap();
    assert!(!again.linked);
    wd.w.undo_add(900_002, &again).unwrap();
    assert_eq!(wd.members(id), vec![900_002]);
    // a link still there under a category renamed outside the console is a change, not a no-op
    let b = wd.w.add_game(900_003, &wd.cat("RPG")).unwrap();
    wd.exec("UPDATE categories SET name = 'Role-playing' WHERE name = 'RPG'");
    assert_eq!(refused(wd.w.undo_add(900_003, &b)), Refusal::Changed);
    assert_eq!(wd.members(id), vec![900_002, 900_003]);
}

#[test]
fn core_snapshot_before_destructive() {
    let wd = world();
    lutris_add(&wd, "A", &[900_001]);
    lutris_add(&wd, "B", &[900_002]);
    lutris_add(&wd, "C", &[900_003]);
    lutris_add(&wd, "D", &[900_004]);
    let has = |snap: &Path, name: &str| -> bool {
        Connection::open(snap)
            .unwrap()
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM categories WHERE name = ?1)",
                [name],
                |r| r.get(0),
            )
            .unwrap()
    };
    // delete
    let d = wd.w.delete(&wd.cat("A")).unwrap();
    let s1 = d.snapshot.clone().expect("a snapshot");
    assert_eq!(wd.snaps(), vec![s1.clone()]);
    assert!(has(&s1, "A"), "taken before the delete");
    // two in a row leave two, the second holding the first one's result
    let d2 = wd.w.delete(&wd.cat("B")).unwrap();
    let s2 = d2.snapshot.clone().unwrap();
    assert_eq!(wd.snaps().len(), 2);
    assert!(!has(&s2, "A") && has(&s2, "B"));
    assert!(has(&s1, "A"), "the first is unchanged");
    // merge
    let m = wd.w.merge(&wd.cat("C"), &wd.cat("D")).unwrap();
    let s3 = m.snapshot.unwrap();
    assert!(has(&s3, "C") && !has(&s3, "B"));
    assert_eq!(wd.snaps().len(), 3);
    // the clear of carried-over links (and the automatic id-reuse clear, D74)
    assert_eq!(wd.w.clear_game_categories(900_004, None).unwrap(), 1);
    assert_eq!(wd.snaps().len(), 4);
    // cats restore: two in a row leave two, the second holding the first one's result
    let ids = identities(&wd);
    lutris_add(&wd, "R1", &[900_006]);
    lutris_add(&wd, "R2", &[900_007]);
    let before_cuts = wd.w.snapshot("test").unwrap();
    wd.exec("DELETE FROM games_categories WHERE game_id IN (900006, 900007)");
    wd.exec("DELETE FROM categories WHERE name IN ('R1', 'R2')");
    let only = |n: &str| RestoreOpts {
        category: Some(n.to_string()),
    };
    let r1 = wd.w.restore(&before_cuts, &ids, &only("R1")).unwrap();
    let s5 = r1
        .snapshot
        .clone()
        .expect("a restore that writes takes a snapshot");
    assert!(!has(&s5, "R1"), "taken before the restore");
    let r2 = wd.w.restore(&before_cuts, &ids, &only("R2")).unwrap();
    let s6 = r2.snapshot.clone().unwrap();
    assert!(
        has(&s6, "R1") && !has(&s6, "R2"),
        "the second holds the first's result"
    );
    assert_eq!(
        wd.snaps().len(),
        7,
        "four destructive writes, the test's own, two restores"
    );
    // a failing snapshot aborts the write: the first-write backup stands (reused within the hour),
    // and the folder takes no new file
    lutris_add(&wd, "E", &[900_005]);
    let e = wd.cat("E");
    let before = wd.dump();
    let dir = wd.backups();
    set_mode(&dir, 0o555);
    let r1 = wd.w.delete(&e).map(|_| ());
    let r2 = wd.w.merge(&e, &wd.cat("D")).map(|_| ());
    let r3 = wd.w.clear_game_categories(900_005, None).map(|_| ());
    assert_eq!(wd.dump(), before, "nothing changed");
    // a restore with a link to put back
    wd.exec("DELETE FROM games_categories WHERE game_id = 900006");
    let before = wd.dump();
    let r4 = wd.w.restore(&before_cuts, &ids, &only("R1")).map(|_| ());
    set_mode(&dir, 0o755);
    for r in [r1, r2, r3, r4] {
        let e = r.unwrap_err();
        assert!(matches!(e, Error::Backup(_)), "{e:?}");
        assert_eq!(error_kind(&e), WriteErrorKind::Backup);
    }
    assert_eq!(wd.dump(), before, "nothing changed");
    assert_eq!(wd.snaps().len(), 7);
}

#[test]
fn core_snapshot_contains_latest_links() {
    let mut wd = world();
    let t0 = SystemTime::now();
    let now = Arc::new(Mutex::new(t0));
    let n2 = now.clone();
    wd.w.clock = Arc::new(move || *n2.lock().unwrap());
    lutris_add(&wd, "Old", &[900_001]);
    lutris_add(&wd, "Big", &[]);
    // a delete at t=0 s
    wd.w.delete(&wd.cat("Old")).unwrap();
    // 20 links added at 15 s
    *now.lock().unwrap() = t0 + Duration::from_secs(15);
    let big = CatRef::new("Big");
    for g in 900_001..=900_020 {
        wd.w.add_game(g, &big).unwrap();
    }
    // a second delete at 40 s: its snapshot holds the 20 links (nothing reused the first one)
    *now.lock().unwrap() = t0 + Duration::from_secs(40);
    let d = wd.w.delete(&wd.cat("Big")).unwrap();
    assert_eq!(d.members.len(), 20);
    let s = d.snapshot.unwrap();
    let n: i64 = Connection::open(&s)
        .unwrap()
        .query_row(
            "SELECT COUNT(*) FROM games_categories gc JOIN categories c ON c.id = gc.category_id \
             WHERE c.name = 'Big'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(n, 20);
    assert_eq!(wd.snaps().len(), 2);
    let stamp = utc_stamp(t0 + Duration::from_secs(40));
    assert!(s.to_string_lossy().contains(&format!(".{stamp}.")), "{s:?}");
    // one first-write backup for the whole run
    assert_eq!(
        list_backups(&wd.backups(), &backup_prefix(wd.pga())).len(),
        1
    );
}

#[test]
fn core_persist_reopen() {
    let wd = world();
    let a = wd.w.add_game(900_001, &CatRef::new("RPG")).unwrap();
    wd.w.add_game(900_002, &CatRef::new("RPG")).unwrap();
    wd.w.add_game(900_003, &CatRef::new("Old")).unwrap();
    wd.w.rename(&wd.cat("RPG"), "Role-playing").unwrap();
    wd.w.remove_game(900_002, &wd.cat("Role-playing")).unwrap();
    wd.w.delete(&wd.cat("Old")).unwrap();
    wd.w.set_flag(900_004, Flag::Hidden, true).unwrap();
    let want = format!(
        "{}|Role-playing|900001\n{}|.hidden|900004",
        a.lutris_id,
        wd.id_of(".hidden").unwrap()
    );
    let q = "SELECT c.id || '|' || c.name || '|' || gc.game_id FROM categories c \
             JOIN games_categories gc ON gc.category_id = c.id ORDER BY c.name DESC";
    // a fresh connection
    let c = Connection::open_with_flags(wd.pga(), OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let mut st = c.prepare(q).unwrap();
    let rows: Vec<String> = st
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    assert_eq!(rows.join("\n"), want);
    // and the sqlite3 command line, read-only
    let out = std::process::Command::new("sqlite3")
        .arg("-readonly")
        .arg(wd.pga())
        .arg(q)
        .output()
        .expect("sqlite3");
    assert!(out.status.success(), "{out:?}");
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim_end(), want);
    // no journal left behind: every write committed
    assert!(!wd.t.path().join("pga.db-journal").exists());
}

#[test]
fn core_busy_timeout() {
    let mut wd = world();
    wd.w.busy_timeout = Duration::from_millis(300);
    // the first write of the run makes its backup (reused within the hour)
    let a = wd.w.add_game(900_001, &CatRef::new("RPG")).unwrap();
    let cat = wd.added(&a);
    let before = wd.dump();
    let lock = wd.other();
    lock.execute_batch("BEGIN EXCLUSIVE").unwrap();
    let t = std::time::Instant::now();
    let e = wd.w.add_game(900_002, &cat).unwrap_err();
    let waited = t.elapsed();
    assert!(is_busy(&e), "{e:?}");
    assert_eq!(error_kind(&e), WriteErrorKind::Busy);
    assert!(waited >= Duration::from_millis(250), "{waited:?}");
    assert!(waited < BUSY_TIMEOUT, "the shortened timeout: {waited:?}");
    let e = wd.w.remove_game(900_001, &cat).unwrap_err();
    assert!(is_busy(&e), "{e:?}");
    lock.execute_batch("ROLLBACK").unwrap();
    assert_eq!(wd.dump(), before, "nothing half-written");
    // with the lock gone the same write goes through
    assert!(wd.w.add_game(900_002, &cat).unwrap().linked);
}

// ---------------------------------------------------------------------------------------------
// behaviour of this step that has no spec id of its own
// ---------------------------------------------------------------------------------------------

#[test]
fn another_programs_change_has_its_backup() {
    let wd = world();
    let before = wd.dump();
    wd.w.before_outside_change(900_001).unwrap();
    assert_eq!(
        list_backups(&wd.backups(), &backup_prefix(wd.pga())).len(),
        1
    );
    assert_eq!(wd.dump(), before);
}

#[test]
fn writer_follows_the_policy() {
    let wd = world();
    lutris_add(&wd, "RPG", &[900_001]);
    let rpg = wd.cat("RPG");
    // Off: nothing is written, whatever the call
    let mut off = wd.w.clone();
    off.policy = WritePolicy::Off("demo".into());
    let before = wd.dump();
    let results: Vec<Result<()>> = vec![
        off.add_game(900_002, &rpg).map(|_| ()),
        off.remove_game(900_001, &rpg).map(|_| ()),
        off.undo_add(
            900_001,
            &Added {
                lutris_id: rpg.lutris_id.unwrap(),
                lutris_name: "RPG".into(),
                found: Found::Kept,
                linked: true,
                check_failed: None,
            },
        )
        .map(|_| ()),
        off.rename(&rpg, "Roleplay").map(|_| ()),
        off.merge(&rpg, &CatRef::new("Other")).map(|_| ()),
        off.delete(&rpg).map(|_| ()),
        off.undo_delete(&Deleted {
            snapshot: None,
            lutris_id: Some(1),
            lutris_name: Some("Gone".into()),
            members: vec![900_001],
            check_failed: None,
        })
        .map(|_| ()),
        off.set_flag(900_001, Flag::Hidden, true),
        off.clear_game_categories(900_001, None).map(|_| ()),
        off.snapshot("test").map(|_| ()),
        off.before_outside_change(900_001),
    ];
    for r in results {
        let e = r.unwrap_err();
        assert!(matches!(e, Error::NotWritten(_)), "{e:?}");
        assert_eq!(error_kind(&e), WriteErrorKind::NotWritten);
    }
    assert_eq!(wd.dump(), before);
    assert!(!wd.backups().exists(), "no backup or snapshot either");
    // Fixture: a game below the fixture ids is refused
    let e = wd.w.add_game(42, &rpg).unwrap_err();
    assert!(matches!(e, Error::NotWritten(_)), "{e:?}");
    assert!(matches!(
        wd.w.set_flag(42, Flag::Favorite, true),
        Err(Error::NotWritten(_))
    ));
    assert!(matches!(
        wd.w.before_outside_change(42),
        Err(Error::NotWritten(_))
    ));
    // Fixture: a database outside the fixture root is refused
    let other = world();
    let mut stray = wd.w.clone();
    stray.paths = other.w.paths.clone();
    assert!(matches!(
        stray.add_game(900_001, &CatRef::new("X")),
        Err(Error::NotWritten(_))
    ));
    assert!(other.cats().is_empty());
    assert_eq!(wd.dump(), before);
}

#[test]
fn reserved_lutris_categories_are_not_user_categories() {
    let wd = world();
    set_flag_with(
        &wd.w.paths,
        900_001,
        Flag::Favorite,
        true,
        None,
        BUSY_TIMEOUT,
    )
    .unwrap();
    set_flag_with(&wd.w.paths, 900_002, Flag::Hidden, true, None, BUSY_TIMEOUT).unwrap();
    let before = wd.dump();
    for name in [FAVORITE, HIDDEN] {
        let c = wd.cat(name);
        assert_eq!(refused(wd.w.add_game(900_003, &c)), Refusal::Reserved);
        assert_eq!(refused(wd.w.remove_game(900_001, &c)), Refusal::Reserved);
        assert_eq!(refused(wd.w.rename(&c, "Mine")), Refusal::Reserved);
        assert_eq!(refused(wd.w.delete(&c)), Refusal::Reserved);
    }
    assert_eq!(
        refused(wd.w.add_game(900_003, &CatRef::new("all"))),
        Refusal::Reserved
    );
    assert_eq!(wd.dump(), before);
    // the fold search of an add never adopts a reserved row
    let a = wd.w.add_game(900_003, &CatRef::new("Favorite")).unwrap();
    assert_eq!(a.found, Found::Created);
    assert_eq!(a.lutris_name, "Favorite");
}

#[test]
fn rename_checks_the_name_rules() {
    let wd = world();
    lutris_add(&wd, "RPG", &[900_001]);
    let rpg = wd.cat("RPG");
    let before = wd.dump();
    for (bad, why) in [
        ("   ", NameError::Empty),
        (".x", NameError::LeadingDot),
        ("all", NameError::Builtin),
        ("favorite", NameError::Builtin),
        ("Favourites", NameError::Builtin),
        ("HIDDEN GAMES", NameError::Builtin),
    ] {
        assert_eq!(
            refused(wd.w.rename(&rpg, bad)),
            Refusal::Name(why),
            "{bad:?}"
        );
    }
    let long = "x".repeat(NAME_MAX_CHARS + 1);
    assert_eq!(
        refused(wd.w.rename(&rpg, &long)),
        Refusal::Name(NameError::TooLong)
    );
    assert_eq!(wd.dump(), before);
    // the stored name is the normalised one
    let r = wd.w.rename(&rpg, " Role\tplaying\u{a0} ").unwrap();
    assert_eq!(
        r,
        Renamed::Done {
            name: "Role playing".into(),
            lutris_name: Some("Role playing".into()),
            check_failed: None,
        }
    );
    // a category that is only in the registry: nothing in pga.db changes
    let before = wd.dump();
    assert_eq!(
        wd.w.rename(&CatRef::new("Pending"), "Later").unwrap(),
        Renamed::Done {
            name: "Later".into(),
            lutris_name: None,
            check_failed: None,
        }
    );
    assert_eq!(wd.dump(), before);
}

#[test]
fn core_cat_name_rules() {
    // the five lines of spec 6.3 and the D19 normalisation (the fold cases of core_cat_names run in
    // lco-base with the pinned fold); the id of spec 10.1 since the base merge split core_cat_names
    assert_eq!(NameError::Empty.text("category"), "Type a name");
    assert_eq!(
        NameError::LeadingDot.text("category"),
        "Names cannot start with a dot"
    );
    assert_eq!(
        NameError::Builtin.text("category"),
        "That name belongs to a built-in tab"
    );
    assert_eq!(
        NameError::Duplicate.text("category"),
        "A category with that name exists"
    );
    assert_eq!(
        NameError::Duplicate.text("tag"),
        "A tag with that name exists"
    );
    assert_eq!(NameError::TooLong.text("category"), "60 characters at most");
    assert_eq!(normalize_name("  a \t b\u{a0}\u{a0}c  "), "a b c");
    assert_eq!(normalize_name("Cafe\u{301}"), "Café");
    assert_eq!(check_name("", []), Err(NameError::Empty));
    assert_eq!(check_name(" \t ", []), Err(NameError::Empty));
    assert_eq!(check_name(".hidden", []), Err(NameError::LeadingDot));
    for b in builtin_names() {
        assert_eq!(check_name(b, []), Err(NameError::Builtin), "{b}");
    }
    // the names spec 10.1 lists, written out (the loops above only read the constants back)
    assert_eq!(check_name(".x", []), Err(NameError::LeadingDot));
    for n in ["all", "favorite", "Favourites", "Favorites"] {
        assert_eq!(check_name(n, []), Err(NameError::Builtin), "{n}");
    }
    assert_eq!(
        builtin_names(),
        ["All", "Favourites", "Recent", "Hidden games"],
        "the built-in tab titles"
    );
    for r in RESERVED_FOLDS {
        assert_eq!(check_name(r, []), Err(NameError::Builtin), "{r}");
    }
    assert_eq!(
        check_name(&"é".repeat(60), []),
        Ok("é".repeat(60)),
        "60 characters, not bytes"
    );
    assert_eq!(check_name(&"é".repeat(61), []), Err(NameError::TooLong));
    assert_eq!(
        check_name("CAFÉ", ["Cafe\u{301}"]),
        Err(NameError::Duplicate)
    );
    assert_eq!(
        check_name("cafe", ["Café"]),
        Ok("cafe".into()),
        "accents kept"
    );
}

#[test]
fn write_errors_map_to_the_toast_table() {
    // a read-only database file: "Lutris data is read-only"
    let wd = world();
    lutris_add(&wd, "RPG", &[900_001]);
    wd.w.add_game(900_002, &wd.cat("RPG")).unwrap(); // the first-write backup is made
    set_mode(wd.pga(), 0o444);
    let e = wd.w.add_game(900_003, &wd.cat("RPG")).unwrap_err();
    set_mode(wd.pga(), 0o644);
    assert_eq!(error_kind(&e), WriteErrorKind::ReadOnly, "{e:?}");
    assert_eq!(
        error_kind(&Error::Io {
            path: "/x".into(),
            source: std::io::Error::from_raw_os_error(nix::errno::Errno::EROFS as i32),
        }),
        WriteErrorKind::ReadOnly
    );
    // a UNIQUE failure: "name exists"
    let u = wd
        .other()
        .execute("INSERT INTO categories (name) VALUES ('RPG')", [])
        .unwrap_err();
    let e = Error::Db {
        path: wd.pga().to_path_buf(),
        source: u,
    };
    assert_eq!(error_kind(&e), WriteErrorKind::NameExists);
    assert_eq!(
        error_kind(&Error::Refused(Refusal::NameExists)),
        WriteErrorKind::NameExists
    );
    assert_eq!(
        error_kind(&Error::Refused(Refusal::GameGone)),
        WriteErrorKind::Other
    );
}

/// Spec 4.3 "Verification after each write": a fresh connection reads the rows back, and a change
/// made between the commit and that read makes the Library reload. The write was committed, so the
/// result says so in `check_failed` and keeps what the caller needs (Verification 3); only the
/// id-reuse clear, which keeps nothing, answers with an error.
#[test]
fn every_write_reads_back_in_a_fresh_connection() {
    /// Run these statements with the parameter `id` right after the write's commit.
    fn after(wd: &World, sqls: &'static [&'static str], id: i64) {
        let pga = wd.pga().to_path_buf();
        set_hook(move |_| {
            let c = Connection::open(&pga).unwrap();
            for sql in sqls {
                c.execute(sql, [id]).unwrap();
            }
        });
    }
    /// The check failed after the commit, and says so in words.
    fn failed(why: Option<String>) {
        let why = why.expect("the check after the commit failed");
        assert!(why.contains("changed outside the console"), "{why}");
    }
    // remove: the game is linked again right after the commit
    let wd = world();
    let id = lutris_add(&wd, "RPG", &[900_001, 900_002]);
    after(
        &wd,
        &["INSERT INTO games_categories VALUES (900001, ?1)"],
        id,
    );
    let r = wd.w.remove_game(900_001, &wd.cat("RPG"));
    clear_hook();
    let rm = r.expect("committed");
    assert_eq!((rm.unlinked, rm.category_deleted), (1, false));
    failed(rm.check_failed);
    // remove of the last member: the row is made again under its name and id
    let wd = world();
    let id = lutris_add(&wd, "RPG", &[900_001]);
    after(
        &wd,
        &["INSERT INTO categories (id, name) VALUES (?1, 'RPG')"],
        id,
    );
    let r = wd.w.remove_game(900_001, &wd.cat("RPG"));
    clear_hook();
    let rm = r.expect("committed");
    assert!(rm.category_deleted);
    failed(rm.check_failed);
    // ... but a row made under that id with another name is not ours: the check holds
    let wd = world();
    let id = lutris_add(&wd, "RPG", &[900_001]);
    after(
        &wd,
        &[
            "INSERT INTO categories (id, name) VALUES (?1, 'Strategy')",
            "INSERT INTO games_categories VALUES (900001, ?1)",
        ],
        id,
    );
    let r = wd.w.remove_game(900_001, &wd.cat("RPG"));
    clear_hook();
    let rm = r.unwrap();
    assert!(rm.category_deleted);
    assert_eq!(rm.check_failed, None);
    // rename: renamed back right after the commit
    let wd = world();
    lutris_add(&wd, "RPG", &[900_001]);
    after(
        &wd,
        &["UPDATE categories SET name = 'RPG' WHERE name = 'Roleplay' AND ?1 = ?1"],
        0,
    );
    let r = wd.w.rename(&wd.cat("RPG"), "Roleplay");
    clear_hook();
    match r.expect("committed") {
        Renamed::Done {
            name, check_failed, ..
        } => {
            assert_eq!(name, "Roleplay");
            failed(check_failed);
        }
        other => panic!("{other:?}"),
    }
    // delete: the row is made again under its name and id; the Undo keeps its members
    let wd = world();
    let id = lutris_add(&wd, "RPG", &[900_001]);
    after(
        &wd,
        &["INSERT INTO categories (id, name) VALUES (?1, 'RPG')"],
        id,
    );
    let r = wd.w.delete(&wd.cat("RPG"));
    clear_hook();
    let d = r.expect("committed");
    assert_eq!(d.members, vec![900_001]);
    failed(d.check_failed);
    // merge: the target is gone right after the commit
    let wd = world();
    lutris_add(&wd, "A", &[900_001]);
    lutris_add(&wd, "B", &[900_002]);
    after(
        &wd,
        &["DELETE FROM categories WHERE name = 'B' AND ?1 = ?1"],
        0,
    );
    let r = wd.w.merge(&wd.cat("A"), &wd.cat("B"));
    clear_hook();
    failed(r.expect("committed").check_failed);
    // merge: the old row is made again under its name and id
    let wd = world();
    let a = lutris_add(&wd, "A", &[900_001]);
    lutris_add(&wd, "B", &[900_002]);
    after(
        &wd,
        &["INSERT INTO categories (id, name) VALUES (?1, 'A')"],
        a,
    );
    let r = wd.w.merge(&wd.cat("A"), &wd.cat("B"));
    clear_hook();
    failed(r.expect("committed").check_failed);
    // undo of a delete: the re-made row is gone right after the commit
    let wd = world();
    lutris_add(&wd, "RPG", &[900_001]);
    let d = wd.w.delete(&wd.cat("RPG")).unwrap();
    after(
        &wd,
        &["DELETE FROM categories WHERE name = 'RPG' AND ?1 = ?1"],
        0,
    );
    let r = wd.w.undo_delete(&d);
    clear_hook();
    let u = r.expect("committed");
    assert_eq!(u.relinked, 1);
    failed(u.check_failed);
    // the clear of carried-over links (p4-lutris-v3-spec-2): a cleared link is back right after the
    // commit, for all links of the game and for the links seen when the id was flagged; the caller
    // keeps the id's mark and retries at the next load
    let wd = world();
    let id = lutris_add(&wd, "RPG", &[900_001]);
    lutris_add(&wd, "Other", &[900_001]);
    after(
        &wd,
        &["INSERT INTO games_categories VALUES (900001, ?1)"],
        id,
    );
    let r = wd.w.clear_game_categories(900_001, None);
    clear_hook();
    assert_eq!(refused(r), Refusal::Changed);
    let wd = world();
    let id = lutris_add(&wd, "RPG", &[900_001]);
    let other = lutris_add(&wd, "Other", &[900_001]);
    after(
        &wd,
        &["INSERT INTO games_categories VALUES (900001, ?1)"],
        id,
    );
    let r = clear_game_categories(&wd.w.paths, 900_001, Some(&[other, id]), None);
    clear_hook();
    assert_eq!(refused(r), Refusal::Changed);
    // ... a link of a category not in the flagged set is not the clear's: the check holds
    let wd = world();
    let id = lutris_add(&wd, "RPG", &[900_001]);
    let other = lutris_add(&wd, "Other", &[900_001]);
    after(
        &wd,
        &["INSERT INTO games_categories VALUES (900001, ?1)"],
        other,
    );
    let r = clear_game_categories(&wd.w.paths, 900_001, Some(&[id]), None);
    clear_hook();
    assert_eq!(r.unwrap(), 1);
    // and pga.db that cannot be read after the commit is the clear's error
    let wd = world();
    lutris_add(&wd, "RPG", &[900_001]);
    let done = move_away_after_commit(&wd);
    let r = wd.w.clear_game_categories(900_001, None);
    done();
    assert!(matches!(r, Err(Error::Db { .. })), "{r:?}");
    assert!(wd.links().is_empty(), "the clear itself was committed");
}

// ---------------------------------------------------------------------------------------------
// cats restore (spec 4.8)
// ---------------------------------------------------------------------------------------------

/// Give games Lutris-shaped config names (`<slug>-<suffix>`), so the identity witness has its suffix.
fn with_configs(wd: &World, games: &[(i64, &str, &str)]) {
    let c = wd.other();
    for (id, slug, cp) in games {
        c.execute(
            "UPDATE games SET slug = ?2, configpath = ?3, name = ?2 WHERE id = ?1",
            rusqlite::params![id, slug, cp],
        )
        .unwrap();
    }
}

fn file_state(p: &Path) -> (Vec<u8>, std::time::SystemTime) {
    (
        std::fs::read(p).unwrap(),
        std::fs::metadata(p).unwrap().modified().unwrap(),
    )
}

#[test]
fn core_cats_restore_missing_links_only() {
    let wd = world();
    with_configs(
        &wd,
        &[
            (900_001, "alpha", "alpha-1001"),
            (900_002, "bravo", "bravo-1002"),
            (900_003, "charlie", "charlie-1003"),
            (900_004, "delta", "delta-1004"),
            (900_005, "echo", "echo-1005"),
        ],
    );
    let shooters = lutris_add(&wd, "Shooters", &[900_001, 900_002, 900_003]);
    lutris_add(&wd, "RPG", &[900_004]);
    lutris_add(&wd, "favorite", &[900_001]);
    let snap = wd.w.snapshot("test").unwrap();
    // since the snapshot: one link removed, a category deleted, a new link added, a game renamed by
    // Lutris and its favourite cleared
    wd.exec_id(
        &["DELETE FROM games_categories WHERE game_id = ?1 AND category_id = 1"],
        900_002,
    );
    let rpg = wd.id_of("RPG").unwrap();
    wd.exec_id(
        &[
            "DELETE FROM games_categories WHERE category_id = ?1",
            "DELETE FROM categories WHERE id = ?1",
        ],
        rpg,
    );
    lutris_add(&wd, "Shooters", &[900_005]);
    wd.exec("UPDATE games SET name = 'Alpha Remastered' WHERE id = 900001");
    wd.exec("DELETE FROM games_categories WHERE category_id = (SELECT id FROM categories WHERE name = 'favorite')");
    let ids = identities(&wd);

    let plan = restore_plan(&snap, wd.pga(), &ids, &RestoreOpts::default()).unwrap();
    assert!(plan.skipped.is_empty(), "{:?}", plan.skipped);
    let names: Vec<&str> = plan.categories.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(
        names,
        ["RPG", "Shooters"],
        "user categories only, no favorite"
    );
    let (r, s) = (&plan.categories[0], &plan.categories[1]);
    assert_eq!(r.current, None, "RPG is gone: created by name");
    assert_eq!(
        r.missing,
        [RestoreLink {
            snapshot_game_id: 900_004,
            game_id: 900_004,
            name: "delta".into()
        }]
    );
    assert_eq!(s.current, Some((shooters, "Shooters".to_string())));
    assert_eq!(
        s.missing.iter().map(|l| l.game_id).collect::<Vec<_>>(),
        [900_002]
    );
    assert_eq!(s.present, 2);
    assert_eq!(plan.missing_links(), 2);

    let done = wd.w.restore(&snap, &ids, &RestoreOpts::default()).unwrap();
    assert_eq!(done.linked, 2);
    assert_eq!(
        done.plan, plan,
        "the plan made inside the write is the dry run's"
    );
    let rpg_now = wd.id_of("RPG").expect("RPG created by name");
    assert_eq!(done.created, [(rpg_now, "RPG".to_string())]);
    assert_eq!(wd.members(rpg_now), [900_004]);
    let mut sh = wd.members(shooters);
    sh.sort();
    assert_eq!(
        sh,
        [900_001, 900_002, 900_003, 900_005],
        "the link added since stays"
    );
    assert!(
        wd.members(wd.id_of("favorite").unwrap()).is_empty(),
        "the favourite is not a category restore puts back"
    );
    let name: String = wd
        .other()
        .query_row("SELECT name FROM games WHERE id = 900001", [], |r| r.get(0))
        .unwrap();
    assert_eq!(
        name, "Alpha Remastered",
        "nothing else Lutris did is reverted"
    );
    // a second run: nothing missing, nothing written, no snapshot
    let snaps = wd.snaps().len();
    let before = wd.dump();
    let again = wd.w.restore(&snap, &ids, &RestoreOpts::default()).unwrap();
    assert_eq!((again.linked, again.snapshot.clone()), (0, None));
    assert_eq!(again.plan.missing_links(), 0);
    assert_eq!(wd.dump(), before);
    assert_eq!(wd.snaps().len(), snaps);
    // the flags come back only when named
    let fav = restore_plan(
        &snap,
        wd.pga(),
        &ids,
        &RestoreOpts {
            category: Some("favorite".into()),
        },
    )
    .unwrap();
    assert_eq!(fav.categories.len(), 1);
    assert_eq!(fav.categories[0].missing[0].game_id, 900_001);
    // --category by fold, and one the snapshot does not have
    let one = restore_plan(
        &snap,
        wd.pga(),
        &ids,
        &RestoreOpts {
            category: Some("shooters".into()),
        },
    )
    .unwrap();
    assert_eq!(one.categories.len(), 1);
    assert_eq!(one.categories[0].name, "Shooters");
    let e = restore_plan(
        &snap,
        wd.pga(),
        &ids,
        &RestoreOpts {
            category: Some("Nope".into()),
        },
    )
    .unwrap_err();
    assert!(e.to_string().contains("no category \"Nope\""), "{e}");
}

#[test]
fn core_cats_restore_in_one_transaction() {
    // a game the policy does not allow (42 is not a fixture id) among the links: nothing is written
    let wd = world();
    lutris_add(&wd, "Mixed", &[900_001, 42]);
    let snap = wd.w.snapshot("test").unwrap();
    wd.exec("DELETE FROM games_categories");
    wd.exec("DELETE FROM categories");
    let ids = identities(&wd);
    let before = wd.dump();
    let snaps = wd.snaps().len();
    let e =
        wd.w.restore(&snap, &ids, &RestoreOpts::default())
            .unwrap_err();
    assert!(matches!(e, Error::NotWritten(_)), "{e:?}");
    assert_eq!(wd.dump(), before, "not one of the links went in");
    assert_eq!(wd.snaps().len(), snaps, "and no snapshot was taken for it");
    // a SQLite failure halfway (a trigger refuses the second link): the first one is rolled back
    let mut ok = world();
    lutris_add(&ok, "Two", &[900_001, 900_002]);
    let snap = ok.w.snapshot("test").unwrap();
    ok.exec("DELETE FROM games_categories; DELETE FROM categories;");
    ok.exec(
        "CREATE TRIGGER refuse BEFORE INSERT ON games_categories WHEN NEW.game_id = 900002 \
         BEGIN SELECT RAISE(ABORT, 'refused'); END;",
    );
    let ids = identities(&ok);
    let before = ok.dump();
    ok.w.busy_timeout = Duration::from_millis(200);
    assert!(ok.w.restore(&snap, &ids, &RestoreOpts::default()).is_err());
    assert_eq!(
        ok.dump(),
        before,
        "the category and the first link were rolled back"
    );
}

#[test]
fn core_cats_restore_reports_a_committed_write() {
    // Verification 2 (p4-lutris-v2-defects-3): after the commit, a failed check is not "nothing written":
    // the result holds the links written, the snapshot taken, and why the read-back failed
    let gone = || {
        let wd = world();
        lutris_add(&wd, "Gone", &[900_001, 900_002]);
        let snap = wd.w.snapshot("test").unwrap();
        wd.exec("DELETE FROM games_categories; DELETE FROM categories;");
        (wd, snap)
    };
    // Lutris removes the re-made category right after the commit
    let (wd, snap) = gone();
    let ids = identities(&wd);
    let pga = wd.pga().to_path_buf();
    set_hook(move |_| {
        Connection::open(&pga)
            .unwrap()
            .execute_batch("DELETE FROM games_categories; DELETE FROM categories;")
            .unwrap();
    });
    let r = wd.w.restore(&snap, &ids, &RestoreOpts::default());
    clear_hook();
    let done = r.expect("the links were committed: the result says so, not an error");
    assert_eq!(done.linked, 2);
    assert!(done.snapshot.as_deref().is_some_and(Path::is_file));
    let why = done.check_failed.expect("the failed read-back is reported");
    assert!(why.contains("\"Gone\""), "{why}");
    // pga.db cannot be opened for the read-back (moved away right after the commit)
    let (wd, snap) = gone();
    let ids = identities(&wd);
    let (pga, aside) = (wd.pga().to_path_buf(), wd.t.path().join("aside.db"));
    set_hook(move |_| std::fs::rename(&pga, &aside).unwrap());
    let r = wd.w.restore(&snap, &ids, &RestoreOpts::default());
    clear_hook();
    let done = r.expect("committed before the read-back failed");
    assert_eq!(done.linked, 2);
    assert!(done.snapshot.is_some());
    assert!(done.check_failed.is_some());
    // a read-back that holds reports nothing
    let (wd, snap) = gone();
    let ids = identities(&wd);
    let done = wd.w.restore(&snap, &ids, &RestoreOpts::default()).unwrap();
    assert_eq!((done.linked, done.check_failed), (2, None));
}

#[test]
fn core_cats_restore_keeps_its_source_snapshot() {
    // Verification 1 (p4-lutris-v1-defects-1): the restore's own snapshot rotation never deletes the
    // file it restores from, even when that file is the oldest of the 20 kept, so a second
    // `--category` restore from the same file still works
    let wd = world();
    lutris_add(&wd, "Shooters", &[900_001, 900_002]);
    lutris_add(&wd, "RPG", &[900_003]);
    let ids = identities(&wd);
    let source = wd.w.snapshot("test").unwrap();
    // older than every snapshot below: the first one a rotation removes
    std::fs::File::options()
        .write(true)
        .open(&source)
        .unwrap()
        .set_modified(std::time::SystemTime::now() - Duration::from_secs(3600))
        .unwrap();
    wd.w.delete(&wd.cat("Shooters")).unwrap();
    wd.w.delete(&wd.cat("RPG")).unwrap();
    while wd.snaps().len() < SNAPSHOTS_KEPT {
        wd.w.snapshot("fill").unwrap();
    }
    assert!(source.is_file());
    let only = |n: &str| RestoreOpts {
        category: Some(n.to_string()),
    };
    // by a path that is not the canonical one: the protection compares files, not spellings
    let spelled = wd.backups().join(".").join(source.file_name().unwrap());
    let r1 = wd.w.restore(&spelled, &ids, &only("Shooters")).unwrap();
    assert_eq!(r1.linked, 2);
    assert!(r1.snapshot.is_some());
    assert!(
        source.is_file(),
        "the snapshot the user restored from was deleted by the restore's own snapshot"
    );
    let r2 = wd.w.restore(&source, &ids, &only("RPG")).unwrap();
    assert_eq!(r2.linked, 1, "the second restore from the same file works");
    assert!(source.is_file());
    assert_eq!(
        wd.snaps().len(),
        SNAPSHOTS_KEPT + 1,
        "the newest 20 and the source"
    );
    assert_eq!(wd.members(wd.id_of("RPG").unwrap()), [900_003]);
    // only a restore protects its source: an ordinary snapshot rotates it out as before
    wd.w.snapshot("later").unwrap();
    assert!(!source.exists());
    assert_eq!(wd.snaps().len(), SNAPSHOTS_KEPT);
}

#[test]
fn core_cats_restore_remaps_reused_id() {
    let wd = world();
    with_configs(
        &wd,
        &[
            (900_007, "old-game", "old-game-111"),
            (900_008, "moved", "moved-222"),
            (900_009, "renamed", "renamed-333"),
        ],
    );
    // a store game whose service id is stored as an integer
    wd.exec("UPDATE games SET slug = 'portal', name = 'portal', service = 'steam', service_id = 400 WHERE id = 900010");
    lutris_add(&wd, "Keep", &[900_007, 900_008, 900_009, 900_010]);
    let snap = wd.w.snapshot("test").unwrap();
    // since the snapshot: the category was deleted; "old-game" was deleted in Lutris and a new game took
    // its id; "moved" was removed and added again under a new id (same slug, a new config name);
    // "renamed" got a new slug (rename_config keeps the suffix)
    wd.exec("DELETE FROM games_categories; DELETE FROM categories;");
    wd.exec("DELETE FROM games WHERE id IN (900007, 900008)");
    wd.exec(
        "INSERT INTO games (id, name, slug, configpath) VALUES (900007, 'new-thing', 'new-thing', 'new-thing-444');
         INSERT INTO games (id, name, slug, configpath) VALUES (900030, 'moved', 'moved', 'moved-555');
         UPDATE games SET slug = 'renamed-2', name = 'renamed-2', configpath = 'renamed-2-333' WHERE id = 900009;
         DELETE FROM games WHERE id = 900010;
         INSERT INTO games (id, name, slug, service, service_id) VALUES (900040, 'portal', 'portal-x', 'steam', 400);",
    );
    // state.db after the console saw it: the old game's identity is retired (the caller leaves it out),
    // the moved game's identity was re-bound to its new id, the renamed one kept its key
    let ids = vec![
        IdentityRow {
            game_id: 900_007,
            fingerprint: "slug:new-thing".into(),
            suffix: "444".into(),
        },
        IdentityRow {
            game_id: 900_030,
            fingerprint: "slug:moved".into(),
            suffix: "555".into(),
        },
        IdentityRow {
            game_id: 900_009,
            fingerprint: "slug:renamed-2".into(),
            suffix: "renamed-2-333".into(),
        },
        IdentityRow {
            game_id: 900_040,
            fingerprint: "svc:steam:400".into(),
            suffix: String::new(),
        },
    ];
    let plan = restore_plan(&snap, wd.pga(), &ids, &RestoreOpts::default()).unwrap();
    let keep = &plan.categories[0];
    let mut to: Vec<i64> = keep.missing.iter().map(|l| l.game_id).collect();
    to.sort();
    assert_eq!(
        to,
        [900_009, 900_030, 900_040],
        "the moved, the renamed and the store game, by identity"
    );
    assert_eq!(
        plan.skipped,
        [SkippedGame {
            snapshot_game_id: 900_007,
            name: "old-game".into(),
            why: SkipReason::NoIdentity
        }],
        "the old game's link never lands on the game that took its id"
    );
    // a stale state.db that still binds the old game's identity to 900007: the game there now is
    // another game, so it is skipped too
    let mut stale = ids.clone();
    stale.push(IdentityRow {
        game_id: 900_007,
        fingerprint: "slug:old-game".into(),
        suffix: "111".into(),
    });
    stale.retain(|i| i.fingerprint != "slug:new-thing");
    let p2 = restore_plan(&snap, wd.pga(), &stale, &RestoreOpts::default()).unwrap();
    assert_eq!(
        p2.skipped[0].why,
        SkipReason::OtherGameAtId(900_007),
        "{:?}",
        p2.skipped
    );
    // two identities that both fit and neither is better: not guessed
    let twins = vec![
        IdentityRow {
            game_id: 900_030,
            fingerprint: "slug:moved".into(),
            suffix: "555".into(),
        },
        IdentityRow {
            game_id: 900_031,
            fingerprint: "slug:moved".into(),
            suffix: "666".into(),
        },
    ];
    let p3 = restore_plan(&snap, wd.pga(), &twins, &RestoreOpts::default()).unwrap();
    assert!(
        p3.skipped
            .iter()
            .any(|s| s.snapshot_game_id == 900_008 && s.why == SkipReason::Ambiguous(2))
    );
    // two identities with the snapshot game's fingerprint and neither with its config suffix (a second
    // install of the same slug at another id): the one at the snapshot's own id comes first
    let same_id_first = vec![
        IdentityRow {
            game_id: 900_009,
            fingerprint: "slug:renamed".into(),
            suffix: "777".into(),
        },
        IdentityRow {
            game_id: 900_032,
            fingerprint: "slug:renamed".into(),
            suffix: "888".into(),
        },
    ];
    let p4 = restore_plan(&snap, wd.pga(), &same_id_first, &RestoreOpts::default()).unwrap();
    assert_eq!(
        p4.categories[0]
            .missing
            .iter()
            .map(|l| (l.snapshot_game_id, l.game_id))
            .collect::<Vec<_>>(),
        [(900_009, 900_009)],
        "{:?}",
        p4.skipped
    );
    // the write follows the plan: nothing on 900007
    let done = wd.w.restore(&snap, &ids, &RestoreOpts::default()).unwrap();
    assert_eq!(done.linked, 3);
    let keep_now = wd.id_of("Keep").unwrap();
    let mut m = wd.members(keep_now);
    m.sort();
    assert_eq!(m, [900_009, 900_030, 900_040]);
    // older stored fingerprint forms still match (`slug:<slug>:<runner>`, `cfg:<config name>`)
    assert!(fingerprint_matches_for_test(
        "slug:moved:wine",
        "slug:moved",
        "555"
    ));
    assert!(fingerprint_matches_for_test(
        "cfg:moved-555",
        "slug:other",
        "555"
    ));
    assert!(!fingerprint_matches_for_test(
        "slug:moved-x",
        "slug:moved",
        "555"
    ));
    assert!(!fingerprint_matches_for_test(
        "slug:moved:",
        "slug:moved",
        ""
    ));
}

/// Two Steam games of one import batch: Lutris names configs `<slug>-<timestamp>` and a Steam sync gives
/// every game of the batch the same timestamp, so both have the config suffix `1794927633`.
fn batch_world() -> World {
    let wd = world();
    with_configs(
        &wd,
        &[
            (900_007, "alpha", "alpha-1794927633"),
            (900_008, "beta", "beta-1794927633"),
        ],
    );
    wd.exec(
        "UPDATE games SET service = 'steam', service_id = '111' WHERE id = 900007;
         UPDATE games SET service = 'steam', service_id = '222' WHERE id = 900008;",
    );
    wd
}

fn id_row(game_id: i64, fingerprint: &str, suffix: &str) -> IdentityRow {
    IdentityRow {
        game_id,
        fingerprint: fingerprint.into(),
        suffix: suffix.into(),
    }
}

#[test]
fn core_cats_restore_batch_suffix_is_not_a_match_across_ids() {
    // Verification 2 (p4-lutris-v2-defects-1): the config suffix counts only at the snapshot row's own id
    // (4.7 rule 1); across ids only the fingerprint does (rule 2). A deleted game's link never lands on
    // another game of its import batch.
    let wd = batch_world();
    lutris_add(&wd, "Co-op", &[900_007]);
    let snap = wd.w.snapshot("test").unwrap();
    // since the snapshot: Alpha was deleted in Lutris (its identity retired, so the caller leaves it
    // out) and the category was deleted
    wd.exec(
        "DELETE FROM games_categories; DELETE FROM categories; DELETE FROM games WHERE id = 900007;",
    );
    let ids = vec![id_row(900_008, "svc:steam:222", "1794927633")];
    let plan = restore_plan(&snap, wd.pga(), &ids, &RestoreOpts::default()).unwrap();
    assert_eq!(
        plan.skipped,
        [SkippedGame {
            snapshot_game_id: 900_007,
            name: "alpha".into(),
            why: SkipReason::NoIdentity
        }],
        "{:?}",
        plan.categories
    );
    assert_eq!(plan.missing_links(), 0);
    let before = wd.dump();
    let done = wd.w.restore(&snap, &ids, &RestoreOpts::default()).unwrap();
    assert_eq!((done.linked, done.snapshot), (0, None));
    assert_eq!(wd.dump(), before, "no link on Beta, no category made");
}

#[test]
fn core_cats_restore_reinstalled_batch_game_by_fingerprint() {
    // Verification 2 (p4-lutris-v2-defects-1): a batch game reinstalled at a new id (a new suffix) is found
    // by its fingerprint alone, though another identity still has its old suffix; and a stale identity
    // whose id now holds another game of the batch (another fingerprint, the old suffix) is not linked
    let wd = batch_world();
    lutris_add(&wd, "Co-op", &[900_007]);
    let snap = wd.w.snapshot("test").unwrap();
    wd.exec(
        "DELETE FROM games_categories; DELETE FROM categories; DELETE FROM games WHERE id = 900007;
         INSERT INTO games (id, name, slug, configpath, service, service_id)
             VALUES (900030, 'alpha', 'alpha', 'alpha-1795000000', 'steam', '111');
         INSERT INTO games (id, name, slug, configpath, service, service_id)
             VALUES (900031, 'gamma', 'gamma', 'gamma-1794927633', 'steam', '333');
         INSERT INTO games (id, name, slug, configpath, service, service_id)
             VALUES (900033, 'alpha', 'alpha', 'alpha-1794927633', 'steam', '111');",
    );
    let ids = vec![
        id_row(900_008, "svc:steam:222", "1794927633"),
        id_row(900_030, "svc:steam:111", "1795000000"),
    ];
    let plan = restore_plan(&snap, wd.pga(), &ids, &RestoreOpts::default()).unwrap();
    assert!(plan.skipped.is_empty(), "{:?}", plan.skipped);
    assert_eq!(
        plan.categories[0].missing,
        [RestoreLink {
            snapshot_game_id: 900_007,
            game_id: 900_030,
            name: "alpha".into()
        }]
    );
    let done = wd.w.restore(&snap, &ids, &RestoreOpts::default()).unwrap();
    assert_eq!(done.linked, 1);
    assert_eq!(wd.members(wd.id_of("Co-op").unwrap()), [900_030]);
    // a state.db that is behind: it binds Alpha's identity to 900031, where Gamma sits now with Alpha's
    // old suffix. At another id the game there must have the fingerprint, so Gamma never gets the link
    let stale = vec![id_row(900_031, "svc:steam:111", "1794927633")];
    let p2 = restore_plan(&snap, wd.pga(), &stale, &RestoreOpts::default()).unwrap();
    assert_eq!(
        p2.skipped
            .iter()
            .map(|s| (s.snapshot_game_id, s.why.clone()))
            .collect::<Vec<_>>(),
        [(900_007, SkipReason::OtherGameAtId(900_031))],
        "{:?}",
        p2.categories
    );
    // two identities with Alpha's fingerprint at other ids: the one that also has its config suffix
    // (stored as the whole name, cut again) wins the tie
    let two = vec![
        id_row(900_030, "svc:steam:111", "1795000000"),
        id_row(900_033, "svc:steam:111", "alpha-1794927633"),
    ];
    let p3 = restore_plan(&snap, wd.pga(), &two, &RestoreOpts::default()).unwrap();
    assert!(p3.skipped.is_empty(), "{:?}", p3.skipped);
    assert_eq!(
        p3.categories[0]
            .missing
            .iter()
            .map(|l| l.game_id)
            .collect::<Vec<_>>(),
        [900_033]
    );
}

#[test]
fn core_cats_restore_dry_run_writes_nothing() {
    let wd = world();
    lutris_add(&wd, "Gone", &[900_001, 900_002]);
    let snap = wd.w.snapshot("test").unwrap();
    wd.exec("DELETE FROM games_categories; DELETE FROM categories;");
    let ids = identities(&wd);
    let pga_before = file_state(wd.pga());
    let snap_before = file_state(&snap);
    let backups_before: Vec<_> = std::fs::read_dir(wd.backups())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    let plan = restore_plan(&snap, wd.pga(), &ids, &RestoreOpts::default()).unwrap();
    assert_eq!(plan.missing_links(), 2);
    assert_eq!(file_state(wd.pga()), pga_before, "pga.db unchanged");
    assert_eq!(file_state(&snap), snap_before, "the snapshot unchanged");
    let backups_after: Vec<_> = std::fs::read_dir(wd.backups())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(backups_after, backups_before, "no backup, no snapshot");
    assert!(
        !wd.pga().with_extension("db-journal").exists(),
        "no journal left"
    );
    // bad inputs are errors, never a panic and never a new file
    let missing = wd.t.path().join("no-such-snapshot");
    assert!(restore_plan(&missing, wd.pga(), &ids, &RestoreOpts::default()).is_err());
    assert!(!missing.exists());
    let junk = wd.t.path().join("junk.db");
    std::fs::write(&junk, b"not a database").unwrap();
    assert!(restore_plan(&junk, wd.pga(), &ids, &RestoreOpts::default()).is_err());
    let empty = wd.t.path().join("empty.db");
    Connection::open(&empty)
        .unwrap()
        .execute_batch("CREATE TABLE x (y);")
        .unwrap();
    let e = restore_plan(&empty, wd.pga(), &ids, &RestoreOpts::default()).unwrap_err();
    assert!(e.to_string().contains("not a Lutris database"), "{e}");
}

#[test]
fn quiet_read_only_open_writes_nothing_beside_the_file() {
    // Verification 1 (p4-lutris-v1-spec-5): the state.db `cats restore` reads gets no -wal or -shm
    // beside it when it is closed, under any folder name; when its owner has it open the rows still in
    // the -wal are read too
    assert_eq!(
        immutable_uri_for_test(Path::new("/a b/%?#ü")),
        "file:/a%20b/%25%3F%23%C3%BC?mode=ro&immutable=1"
    );
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().join("a b?c#d%e ü");
    std::fs::create_dir_all(&dir).unwrap();
    let db = dir.join("state.db");
    let names = || {
        let mut v: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        v.sort();
        v
    };
    {
        let c = Connection::open(&db).unwrap();
        let _: String = c
            .query_row("PRAGMA journal_mode = WAL", [], |r| r.get(0))
            .unwrap();
        c.execute_batch("CREATE TABLE t (x INTEGER); INSERT INTO t VALUES (1);")
            .unwrap();
    }
    assert_eq!(names(), ["state.db"], "closed: no sidecar");
    let count = |c: &Connection| -> i64 {
        c.query_row("SELECT COUNT(*) FROM t", [], |r| r.get(0))
            .unwrap()
    };
    let ro = open_read_only_quiet(&db).unwrap();
    assert_eq!(count(&ro), 1);
    assert!(
        ro.execute("INSERT INTO t VALUES (2)", []).is_err(),
        "read-only"
    );
    drop(ro);
    assert_eq!(names(), ["state.db"], "nothing made beside a closed file");
    // the owner has it open, with a row only in the -wal
    let owner = Connection::open(&db).unwrap();
    owner.pragma_update(None, "wal_autocheckpoint", 0).unwrap();
    owner.execute("INSERT INTO t VALUES (2)", []).unwrap();
    assert!(dir.join("state.db-wal").is_file());
    let ro = open_read_only_quiet(&db).unwrap();
    assert_eq!(count(&ro), 2, "the row in the -wal is read");
    drop(ro);
    drop(owner);
    assert_eq!(names(), ["state.db"]);
}

/// state.db as `docs/state-db/0001` to `0005` make it (the files the lco-state runner applies).
const STATE_DB_SQL: [&str; 5] = [
    include_str!("../../../../docs/state-db/0001_init.sql"),
    include_str!("../../../../docs/state-db/0002_organizing.sql"),
    include_str!("../../../../docs/state-db/0003_extensions.sql"),
    include_str!("../../../../docs/state-db/0004_hardening.sql"),
    include_str!("../../../../docs/state-db/0005_phase4.sql"),
];

#[test]
fn core_cat_id_never_reused() {
    // D78 (Verification 1, p4-lutris-v1-spec-3): the registry's `console_category.id` is AUTOINCREMENT, so
    // a rule that names a deleted category never lands on a new one; Lutris's own `categories.id` is not
    let db = Connection::open_in_memory().unwrap();
    db.pragma_update(None, "foreign_keys", "ON").unwrap();
    for sql in STATE_DB_SQL {
        db.execute_batch(sql).unwrap();
    }
    let create = |name: &str| -> i64 {
        db.execute(
            "INSERT INTO console_category (name, name_fold, created_at) VALUES (?1, lower(?1), 1)",
            [name],
        )
        .unwrap();
        db.last_insert_rowid()
    };
    let delete = |id: i64| {
        assert_eq!(
            db.execute("DELETE FROM console_category WHERE id = ?1", [id])
                .unwrap(),
            1
        );
    };
    let a = create("Shooters");
    let b = create("RPG");
    assert!(b > a);
    // create, delete the highest, create: the new id is higher
    delete(b);
    let c = create("Puzzle");
    assert!(c > b, "id {b} was reused: {c}");
    // even with the table emptied
    delete(a);
    delete(c);
    let d = create("Racing");
    assert!(d > c, "id {c} was reused: {d}");
    // the Undo of a delete puts the same id back (D78), and the next create is still higher than all
    db.execute(
        "INSERT INTO console_category (id, name, name_fold, created_at) VALUES (?1, 'RPG', 'rpg', 1)",
        [b],
    )
    .unwrap();
    assert!(create("Sports") > d);
    // Lutris's own table (the world of these tests) does reuse a freed highest id
    let wd = world();
    let x = lutris_add(&wd, "X", &[900_001]);
    let y = lutris_add(&wd, "Y", &[900_002]);
    wd.exec_id(&["DELETE FROM categories WHERE id = ?1"], y);
    assert_eq!(
        lutris_add(&wd, "Z", &[900_003]),
        y,
        "pga.db gives the id {y} again"
    );
    assert!(y > x);
}

// ---------------------------------------------------------------------------------------------
// Verification 3
// ---------------------------------------------------------------------------------------------

/// From the next commit on, hold an exclusive lock on pga.db (a second process, as Lutris would) until
/// the returned closure is called; the closure also takes the hook away.
fn lock_after_commit() -> impl FnOnce() {
    let (release, wait) = std::sync::mpsc::channel::<()>();
    let holder = std::rc::Rc::new(std::cell::RefCell::new(None));
    let h = holder.clone();
    let mut wait = Some(wait);
    set_hook(move |pga| {
        let Some(wait) = wait.take() else {
            return;
        };
        let (locked, is_locked) = std::sync::mpsc::channel();
        let pga = pga.to_path_buf();
        *h.borrow_mut() = Some(std::thread::spawn(move || {
            let c = Connection::open(&pga).unwrap();
            c.execute_batch("BEGIN EXCLUSIVE").unwrap();
            locked.send(()).unwrap();
            wait.recv().unwrap();
            c.execute_batch("COMMIT").unwrap();
        }));
        is_locked.recv().unwrap();
    });
    move || {
        clear_hook();
        release.send(()).unwrap();
        let t: Option<std::thread::JoinHandle<()>> = holder.borrow_mut().take();
        t.expect("the lock was taken after the commit")
            .join()
            .unwrap();
    }
}

/// Move pga.db away right after the next commit (the read-back cannot open it); the returned closure
/// takes the hook away and puts the file back.
fn move_away_after_commit(wd: &World) -> impl FnOnce() {
    let (pga, aside) = (wd.pga().to_path_buf(), wd.t.path().join("aside.db"));
    let (p, a) = (pga.clone(), aside.clone());
    let mut once = true;
    set_hook(move |_| {
        if std::mem::take(&mut once) {
            std::fs::rename(&p, &a).unwrap();
        }
    });
    move || {
        clear_hook();
        std::fs::rename(&aside, &pga).expect("the hook ran after the commit");
    }
}

/// The check after the commit could not read pga.db, and the result says so.
fn unreadable(why: Option<String>) {
    let why = why.expect("the failed check is reported");
    assert!(why.contains("could not read pga.db"), "{why}");
}

#[test]
fn core_cat_write_reports_a_committed_write() {
    // Verification 3 (p4-lutris-v3-defects-1): once a write is committed, a check after it that fails
    // (pga.db locked past the busy timeout, or not there) is not "nothing written": the result comes
    // back with what the caller needs (the Undo's members and snapshot, the registry update) and
    // `check_failed` says why
    let mut wd = world();
    wd.w.busy_timeout = Duration::from_millis(300);
    lutris_add(&wd, "Gone", &[900_001, 900_002]);
    let done = lock_after_commit();
    let r = wd.w.delete(&wd.cat("Gone"));
    done();
    let d = r.expect("the delete was committed: its result, not Busy");
    assert_eq!(d.members, vec![900_001, 900_002]);
    assert!(d.snapshot.as_deref().is_some_and(Path::is_file));
    let why = d
        .check_failed
        .clone()
        .expect("the failed check is reported");
    assert!(why.contains("database is locked"), "{why}");
    assert!(wd.cats().is_empty() && wd.links().is_empty());
    // the same with pga.db moved away right after the commit
    let wd = world();
    lutris_add(&wd, "Gone", &[900_003]);
    let done = move_away_after_commit(&wd);
    let r = wd.w.delete(&wd.cat("Gone"));
    done();
    let d = r.expect("committed");
    assert_eq!(d.members, vec![900_003]);
    assert!(d.snapshot.is_some());
    unreadable(d.check_failed.clone());
    // the Undo of that delete, the same way
    let done = move_away_after_commit(&wd);
    let r = wd.w.undo_delete(&d);
    done();
    let u = r.expect("committed");
    assert_eq!(u.relinked, 1);
    assert_eq!(wd.members(u.lutris_id.unwrap()), vec![900_003]);
    unreadable(u.check_failed);
    // merge: the caller still rewrites the rules to the target (D46)
    let wd = world();
    lutris_add(&wd, "A", &[900_001]);
    let b = lutris_add(&wd, "B", &[900_002]);
    let done = move_away_after_commit(&wd);
    let r = wd.w.merge(&wd.cat("A"), &wd.cat("B"));
    done();
    let m = r.expect("committed");
    assert_eq!((m.lutris_id, m.moved), (Some(b), 1));
    assert!(m.snapshot.is_some());
    assert_eq!(wd.members(b), vec![900_001, 900_002]);
    unreadable(m.check_failed);
    // remove of the last member: the caller still sets lutris_id NULL and last_count 0 (4.3, F2)
    let mut wd = world();
    wd.w.busy_timeout = Duration::from_millis(300);
    lutris_add(&wd, "One", &[900_001]);
    let done = lock_after_commit();
    let r = wd.w.remove_game(900_001, &wd.cat("One"));
    done();
    let rm = r.expect("committed");
    assert!(rm.category_deleted);
    unreadable(rm.check_failed);
    assert!(wd.cats().is_empty());
    // rename: the registry stores the new name
    let wd = world();
    lutris_add(&wd, "RPG", &[900_001]);
    let done = move_away_after_commit(&wd);
    let r = wd.w.rename(&wd.cat("RPG"), "Roleplay");
    done();
    match r.expect("committed") {
        Renamed::Done { check_failed, .. } => unreadable(check_failed),
        other => panic!("{other:?}"),
    }
    assert!(wd.id_of("Roleplay").is_some());
    // add: the registry stores the id and text, and the Undo of the add has its link
    let wd = world();
    let done = move_away_after_commit(&wd);
    let r = wd.w.add_game(900_001, &CatRef::new("Indie"));
    done();
    let a = r.expect("committed");
    assert!(a.linked);
    assert_eq!(wd.members(a.lutris_id), vec![900_001]);
    unreadable(a.check_failed.clone());
    // the Undo of that add, the same way
    let done = move_away_after_commit(&wd);
    let r = wd.w.undo_add(900_001, &a);
    done();
    let rm = r.expect("committed");
    assert!(rm.category_deleted);
    unreadable(rm.check_failed);
    // with the check holding, nothing is reported
    let wd = world();
    lutris_add(&wd, "Fine", &[900_001]);
    let d = wd.w.delete(&wd.cat("Fine")).unwrap();
    assert_eq!(d.check_failed, None);
    assert_eq!(wd.w.undo_delete(&d).unwrap().check_failed, None);
    let a = wd.w.add_game(900_002, &wd.cat("Fine")).unwrap();
    assert_eq!(a.check_failed, None);
    lutris_add(&wd, "Other", &[900_003]);
    let m = wd.w.merge(&wd.cat("Other"), &wd.cat("Fine")).unwrap();
    assert_eq!(m.check_failed, None);
}

#[test]
fn core_cat_fixture_policy_checks_member_games() {
    // Verification 3 (p4-lutris-v3-defects-2): under a Fixture policy without mode=copy, delete, merge
    // and the delete's Undo write the links of every member game, so each member must be a fixture game
    // (spec 4.9), as for add, remove and cats restore; a refused write changes nothing and takes no
    // snapshot
    let wd = world();
    lutris_add(&wd, "Mixed", &[900_001, 42]);
    lutris_add(&wd, "From", &[42]);
    lutris_add(&wd, "Into", &[900_002]);
    let (mixed, from, into) = (wd.cat("Mixed"), wd.cat("From"), wd.cat("Into"));
    let before = wd.dump();
    let gone = Deleted {
        snapshot: None,
        lutris_id: Some(77),
        lutris_name: Some("Gone".into()),
        members: vec![900_003, 42],
        check_failed: None,
    };
    let refusals = [
        ("delete", wd.w.delete(&mixed).map(|_| ())),
        ("merge", wd.w.merge(&from, &into).map(|_| ())),
        (
            "merge into a registry-only target",
            wd.w.merge(&from, &CatRef::new("Only here")).map(|_| ()),
        ),
        ("undo_delete", wd.w.undo_delete(&gone).map(|_| ())),
    ];
    for (what, r) in refusals {
        let e = r.expect_err(what);
        assert!(matches!(e, Error::NotWritten(_)), "{what}: {e:?}");
        assert!(e.to_string().contains("game 42"), "{what}: {e}");
    }
    assert_eq!(wd.dump(), before, "nothing changed");
    assert!(wd.snaps().is_empty(), "and no snapshot was taken");
    // a game below the fixture ids linked between the snapshot and the transaction: refused inside it
    for merge in [false, true] {
        let wd = world();
        let id = lutris_add(&wd, "Late", &[900_001]);
        lutris_add(&wd, "Into", &[900_002]);
        let (late, into) = (wd.cat("Late"), wd.cat("Into"));
        let pga = wd.pga().to_path_buf();
        BEFORE_BEGIN.with(|h| {
            *h.borrow_mut() = Some(Box::new(move |_: &Path| {
                Connection::open(&pga)
                    .unwrap()
                    .execute("INSERT INTO games_categories VALUES (42, ?1)", [id])
                    .unwrap();
            }))
        });
        let r = if merge {
            wd.w.merge(&late, &into).map(|_| ())
        } else {
            wd.w.delete(&late).map(|_| ())
        };
        BEFORE_BEGIN.with(|h| *h.borrow_mut() = None);
        let e = r.unwrap_err();
        assert!(matches!(e, Error::NotWritten(_)), "merge {merge}: {e:?}");
        assert_eq!(wd.members(id), vec![42, 900_001], "nothing written");
        assert_eq!(wd.id_of("Late"), Some(id));
        // the snapshot was taken before the transaction and stays (only the first check comes before it)
        assert_eq!(wd.snaps().len(), 1);
    }
    // with mode=copy every id may be written
    let mut copy = wd.w.clone();
    if let WritePolicy::Fixture(f) = &mut copy.policy {
        f.marker.copy = true;
    }
    assert_eq!(
        copy.delete(&wd.cat("Mixed")).unwrap().members,
        vec![42, 900_001]
    );
    // fixture games only: the same calls go through
    let wd = world();
    lutris_add(&wd, "Fine", &[900_001, 900_002]);
    let d = wd.w.delete(&wd.cat("Fine")).unwrap();
    assert_eq!(wd.w.undo_delete(&d).unwrap().relinked, 2);
}
