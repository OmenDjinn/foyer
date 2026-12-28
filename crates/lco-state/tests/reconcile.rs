//! The `console_category` registry and its reconcile with pga.db (spec 4.3, 4.5, D80, 10.1, 10.8).
//! One test per row of the 4.5 tables (`state_console_category_reconcile_*`) and per guard and case.

use lco_state::category::{
    ATTN_DELETED, ATTN_GONE, ATTN_MAYBE_RENAMED, ATTN_TWIN, CategoryCreated, GONE_SECS,
    MASS_VANISH_TOAST, Skip, overlap,
};
use lco_state::identity::{self, SourceRow};
use lco_state::names::{NameError, RuleTarget, name_fold};
use lco_state::{
    CategoryAction, ConsoleCategory, Error, PgaCategory, Reconcile, ReconcileInput, StateDb,
    reconcile_categories,
};

use std::collections::HashSet;

const T0: i64 = 1_790_000_000;
const DAY: i64 = 86_400;

fn pga(id: i64, name: &str, members: &[&str]) -> PgaCategory {
    PgaCategory {
        id,
        name: name.into(),
        members: members.iter().map(|m| m.to_string()).collect(),
    }
}

fn run(db: &StateDb, cats: &[PgaCategory], now: i64) -> Reconcile {
    db.reconcile_console_categories(Some(cats), true, false, now)
        .unwrap()
}

fn rows(db: &StateDb) -> Vec<ConsoleCategory> {
    db.console_categories().unwrap()
}

fn by_lutris(db: &StateDb, lutris_id: i64) -> ConsoleCategory {
    rows(db)
        .into_iter()
        .find(|r| r.lutris_id == Some(lutris_id))
        .unwrap_or_else(|| panic!("no row with lutris id {lutris_id}: {:?}", rows(db)))
}

fn by_id(db: &StateDb, id: i64) -> ConsoleCategory {
    db.console_category(id).unwrap().unwrap()
}

/// A preset whose rule names registry id `id`.
fn rule_on(db: &StateDb, id: i64) {
    let rule = format!(r#"{{"all":[{{"field":"lutris.category","op":"has","value":{id}}}]}}"#);
    db.save_preset(&format!("uses {id}"), &rule, None, "{}")
        .unwrap();
}

/// A rule that names registry id `id` matches through it (not a `missing` node, 5.6).
fn rule_matches(db: &StateDb, id: i64) -> bool {
    db.rule_users(&RuleTarget::Category(id)).unwrap().presets > 0
        && db
            .console_category(id)
            .unwrap()
            .is_some_and(|r| r.rule_target())
}

#[test]
fn state_console_category_reconcile_new_pga_row() {
    let db = StateDb::open_memory().unwrap();
    let rec = run(&db, &[pga(12, "RPG", &["g1-a", "g1-b"])], T0);
    assert!(matches!(
        rec.actions[..],
        [CategoryAction::Create { lutris_id: 12, .. }]
    ));
    let r = by_lutris(&db, 12);
    assert_eq!(
        (
            r.name.as_str(),
            r.lutris_name.as_deref(),
            r.origin.as_str(),
            r.last_count
        ),
        ("RPG", Some("RPG"), "lutris", 2)
    );
    assert_eq!(r.member_keys, ["g1-a", "g1-b"]);
    assert_eq!((r.attention.as_str(), r.created_at), ("", T0));
    // a second load: no second row
    run(&db, &[pga(12, "RPG", &["g1-a", "g1-b"])], T0 + 2);
    assert_eq!(rows(&db).len(), 1);
}

#[test]
fn state_console_category_reconcile_same_name_updates_counts() {
    let db = StateDb::open_memory().unwrap();
    run(&db, &[pga(12, "RPG", &["g1-a"])], T0);
    let id = by_lutris(&db, 12).id;
    let rec = run(&db, &[pga(12, "RPG", &["g1-a", "g1-c", "g1-b"])], T0 + 2);
    assert!(matches!(rec.actions[..], [CategoryAction::Seen { id: x, .. }] if x == id));
    let r = by_id(&db, id);
    assert_eq!(r.last_count, 3);
    assert_eq!(r.member_keys, ["g1-a", "g1-b", "g1-c"]);
}

#[test]
fn state_console_category_reconcile_rename_by_overlap() {
    let db = StateDb::open_memory().unwrap();
    run(
        &db,
        &[pga(5, "Shooters", &["a", "b", "c"]), pga(6, "FPS", &["x"])],
        T0,
    );
    let shooters = by_lutris(&db, 5).id;
    // renamed in Lutris, the members mostly the same: the same row, new name, text and fold
    run(
        &db,
        &[
            pga(5, "Arena", &["a", "b", "c", "d"]),
            pga(6, "FPS", &["x"]),
        ],
        T0 + 2,
    );
    let r = by_id(&db, shooters);
    assert_eq!(
        (r.name.as_str(), r.lutris_name.as_deref()),
        ("Arena", Some("Arena"))
    );
    assert_eq!((r.name_fold.as_str(), r.attention.as_str()), ("arena", ""));
    // renamed onto the fold of another row: both kept, the renamed one marked a twin
    run(
        &db,
        &[pga(5, "fps", &["a", "b", "c", "d"]), pga(6, "FPS", &["x"])],
        T0 + 4,
    );
    let r = by_id(&db, shooters);
    assert_eq!(
        (r.name_fold.as_str(), r.attention.as_str()),
        ("fps#5", ATTN_TWIN)
    );
    assert_eq!(by_lutris(&db, 6).name_fold, "fps");
    assert_eq!(rows(&db).len(), 2);
}

#[test]
fn state_console_category_reconcile_pruned_empty_pending() {
    let db = StateDb::open_memory().unwrap();
    // an empty category that is in pga.db (Lutris has not pruned it yet)
    run(&db, &[pga(7, "Later", &[])], T0);
    let id = by_lutris(&db, 7).id;
    // Lutris prunes it: the row stays, pending, with no id, no mark, pinned
    let rec = run(&db, &[], T0 + 2);
    assert!(matches!(rec.actions[..], [CategoryAction::Pending { id: x }] if x == id));
    let r = by_id(&db, id);
    assert_eq!(
        (r.lutris_id, r.attention.as_str(), r.pinned),
        (None, "", true)
    );
    assert!(r.on_strip());
    // and it stays so
    assert!(run(&db, &[], T0 + 4).actions.is_empty());
}

#[test]
fn state_console_category_reconcile_gone_marked() {
    let db = StateDb::open_memory().unwrap();
    run(
        &db,
        &[pga(7, "Racing", &["a"]), pga(8, "Puzzle", &["b"])],
        T0,
    );
    let id = by_lutris(&db, 7).id;
    let rec = run(&db, &[pga(8, "Puzzle", &["b"])], T0 + 2);
    assert!(matches!(
        rec.actions[..],
        [CategoryAction::Seen { .. }, CategoryAction::Gone { gone_loads: 1, gone_since: since, .. }] if since == T0 + 2
    ));
    let r = by_id(&db, id);
    assert_eq!(
        (r.attention.as_str(), r.gone_loads, r.gone_since),
        (ATTN_GONE, 1, Some(T0 + 2))
    );
    assert_eq!(
        r.lutris_id,
        Some(7),
        "kept, so a load in which it is back finds it"
    );
    // it comes back: the mark is cleared
    run(
        &db,
        &[pga(7, "Racing", &["a"]), pga(8, "Puzzle", &["b"])],
        T0 + 4,
    );
    let r = by_id(&db, id);
    assert_eq!(
        (r.attention.as_str(), r.gone_loads, r.gone_since),
        ("", 0, None)
    );
}

#[test]
fn state_console_category_reconcile_links_same_fold() {
    let db = StateDb::open_memory().unwrap();
    // made in the console, empty (no pga row)
    let id = db
        .create_console_category("Couch co-op", &[], T0)
        .unwrap()
        .id();
    // someone makes the same name in Lutris (another Unicode form and case): linked, no new row
    let nfd = "COUCH CO-OP";
    let rec = run(&db, &[pga(30, nfd, &["a", "b"])], T0 + 2);
    assert!(
        matches!(rec.actions[..], [CategoryAction::Link { id: x, lutris_id: 30, .. }] if x == id)
    );
    let r = by_id(&db, id);
    assert_eq!(
        (r.lutris_id, r.lutris_name.as_deref(), r.last_count),
        (Some(30), Some(nfd), 2)
    );
    assert_eq!(
        (r.name.as_str(), r.origin.as_str()),
        ("Couch co-op", "console")
    );
    assert_eq!(rows(&db).len(), 1);
}

#[test]
fn state_console_category_reconcile_twin_names_suffixed() {
    let db = StateDb::open_memory().unwrap();
    let nfd = "Cafe\u{301}";
    run(
        &db,
        &[
            pga(12, "Café", &["a"]),
            pga(14, nfd, &["b"]),
            pga(3, "cafe", &["c"]),
        ],
        T0,
    );
    let r12 = by_lutris(&db, 12);
    let r14 = by_lutris(&db, 14);
    assert_eq!(
        (r12.name_fold.as_str(), r12.attention.as_str()),
        ("café", "")
    );
    assert_eq!(
        (r14.name_fold.as_str(), r14.attention.as_str()),
        ("café#14", ATTN_TWIN)
    );
    assert_eq!(r14.name, "Café", "shown NFC");
    assert_eq!(r14.lutris_name.as_deref(), Some(nfd), "the exact pga text");
    assert_eq!(
        by_lutris(&db, 3).name_fold,
        "cafe",
        "accents are kept: another name"
    );
    // stable over loads: no new rows, no merge
    run(
        &db,
        &[
            pga(12, "Café", &["a"]),
            pga(14, nfd, &["b"]),
            pga(3, "cafe", &["c"]),
        ],
        T0 + 2,
    );
    assert_eq!(rows(&db).len(), 3);
}

#[test]
fn state_console_category_reconcile_reserved_skipped() {
    let db = StateDb::open_memory().unwrap();
    run(
        &db,
        &[
            pga(1, "favorite", &["a"]),
            pga(2, ".hidden", &["b"]),
            pga(3, "all", &[]),
            pga(4, "RPG", &["a"]),
        ],
        T0,
    );
    let names: Vec<String> = rows(&db).into_iter().map(|r| r.name).collect();
    assert_eq!(names, ["RPG"]);
}

#[test]
fn reconcile_skips_empty_read() {
    let db = StateDb::open_memory().unwrap();
    run(
        &db,
        &[pga(7, "Racing", &["a"]), pga(8, "Puzzle", &["b"])],
        T0,
    );
    let before = rows(&db);
    let rec = db
        .reconcile_console_categories(None, true, false, T0 + 2)
        .unwrap();
    assert_eq!(rec.skipped, Some(Skip::ReadFailed));
    assert!(
        rec.actions.is_empty() && rec.toast.is_none(),
        "nothing done, nothing said"
    );
    assert_eq!(rows(&db), before);
}

#[test]
fn reconcile_skips_signature_change() {
    let dir = tempfile::tempdir().unwrap();
    let db = StateDb::open(&dir.path().join("state.db")).unwrap();
    let (a, b) = (dir.path().join("a-pga.db"), dir.path().join("b-pga.db"));
    std::fs::write(&a, b"").unwrap();
    std::fs::write(&b, b"").unwrap();
    let game = [SourceRow {
        source_id: "1".into(),
        fingerprint: "slug:one".into(),
        slug: "one".into(),
        name: "One".into(),
        detail: "one-1700000001".into(),
        uninstalled: false,
    }];
    // the root of the first load is accepted and stored
    let sig_a = a.to_string_lossy().into_owned();
    assert!(identity::check_signature(&db, "lutris", &sig_a, &game).unwrap());
    identity::scan(&db, "lutris", &game, true, T0).unwrap();
    let ok = identity::check_signature(&db, "lutris", &sig_a, &game).unwrap();
    db.reconcile_console_categories(Some(&[pga(7, "Racing", &["a"])]), ok, false, T0)
        .unwrap();
    let before = rows(&db);
    // another root (both files exist): the signature guard refuses it, and so does the reconcile
    let sig_b = b.to_string_lossy().into_owned();
    let ok = identity::check_signature(&db, "lutris", &sig_b, &game).unwrap();
    assert!(!ok);
    let rec = db
        .reconcile_console_categories(Some(&[pga(9, "Other", &["z"])]), ok, false, T0 + 2)
        .unwrap();
    assert_eq!(rec.skipped, Some(Skip::NotAccepted));
    assert!(rec.toast.is_none());
    assert_eq!(
        rows(&db),
        before,
        "Racing is not marked gone, Other is not made"
    );
}

#[test]
fn reconcile_skips_mass_vanish() {
    let db = StateDb::open_memory().unwrap();
    let all = [
        pga(1, "A", &["a"]),
        pga(2, "B", &["b"]),
        pga(3, "C", &["c"]),
        pga(4, "D", &["d"]),
    ];
    run(&db, &all, T0);
    let before = rows(&db);
    // three of four vanish at once: nothing changes, one toast
    let rec = run(&db, &all[3..], T0 + 2);
    assert_eq!(
        rec.skipped,
        Some(Skip::MassVanish {
            vanished: 3,
            linked: 4
        })
    );
    assert_eq!(rec.toast.as_deref(), Some(MASS_VANISH_TOAST));
    assert_eq!(rows(&db), before);
    // two of four is not a mass vanish (the minimum is 3): they are marked
    let rec = run(&db, &all[2..], T0 + 4);
    assert_eq!(rec.skipped, None);
    assert_eq!(
        rows(&db)
            .iter()
            .filter(|r| r.attention == ATTN_GONE)
            .count(),
        2
    );
}

/// `reconcile_mass_vanish_accepted_when_stable` (4.5; review 1 of the build, p4-rv1-safety-3, the stable-set
/// rule of the data merge): 3 of 5 categories deleted in Lutris while the console was closed. The guard holds
/// the registry while the same set of pga category ids has been seen on fewer than 3 loads in a row or for
/// less than 24 h; then the vanish is accepted: the vanished rows are only marked gone (deleted later on
/// their own clock) and a new Lutris category gets its row. A load with another set starts the count again,
/// and so does a load that is no mass vanish.
#[test]
fn reconcile_mass_vanish_accepted_when_stable() {
    let db = StateDb::open_memory().unwrap();
    let five = [
        pga(1, "A", &["a"]),
        pga(2, "B", &["b"]),
        pga(3, "C", &["c"]),
        pga(4, "D", &["d"]),
        pga(5, "E", &["e"]),
    ];
    run(&db, &five, T0);
    let before = rows(&db);
    // A, B and C deleted in Lutris, and a new category F made there
    let after = [
        pga(4, "D", &["d"]),
        pga(5, "E", &["e"]),
        pga(6, "F", &["f"]),
    ];
    let held = |rec: &Reconcile| {
        rec.skipped
            == Some(Skip::MassVanish {
                vanished: 3,
                linked: 5,
            })
            && rec.toast.as_deref() == Some(MASS_VANISH_TOAST)
    };
    // three loads in a row, but within 24 h: held at each
    for t in [60, 3_600, 20 * 3_600] {
        let rec = run(&db, &after, T0 + t);
        assert!(held(&rec), "+{t}s: {rec:?}");
        assert_eq!(rows(&db), before, "+{t}s: the registry is untouched");
    }
    // the same set 25 h after it was first seen, on the 4th load: accepted
    let rec = run(&db, &after, T0 + 60 + 25 * 3_600);
    assert_eq!(rec.skipped, None, "{rec:?}");
    let gone: Vec<String> = rows(&db)
        .into_iter()
        .filter(|r| r.attention == ATTN_GONE)
        .map(|r| r.name)
        .collect();
    assert_eq!(gone, ["A", "B", "C"], "marked gone, not deleted");
    assert_eq!(by_lutris(&db, 6).name, "F", "the new category has its row");
    assert_eq!(rec.toast, None, "nothing deleted in this load");

    // 24 h but only two loads: still held
    let db = StateDb::open_memory().unwrap();
    run(&db, &five, T0);
    assert!(held(&run(&db, &after, T0 + 60)));
    assert!(held(&run(&db, &after, T0 + 60 + 2 * DAY)));
    // a third load with another set (a broken read differs from load to load): the count starts again
    let other = [pga(4, "D", &["d"]), pga(5, "E", &["e"])];
    assert!(held(&run(&db, &other, T0 + 60 + 2 * DAY + 60)));
    assert!(held(&run(&db, &after, T0 + 60 + 3 * DAY)));
    assert!(held(&run(&db, &after, T0 + 60 + 3 * DAY + 60)));
    assert!(
        held(&run(&db, &after, T0 + 60 + 3 * DAY + 120)),
        "3 loads, 2 min"
    );
    let rec = run(&db, &after, T0 + 60 + 4 * DAY + 60);
    assert_eq!(
        rec.skipped, None,
        "the same set again, 24 h after its first load: {rec:?}"
    );

    // a load that is no mass vanish starts the count again
    let db = StateDb::open_memory().unwrap();
    run(&db, &five, T0);
    assert!(held(&run(&db, &after, T0 + 60)));
    assert!(held(&run(&db, &after, T0 + 120)));
    assert_eq!(run(&db, &five, T0 + 180).skipped, None, "everything back");
    assert!(held(&run(&db, &after, T0 + 2 * DAY)));
    assert!(held(&run(&db, &after, T0 + 2 * DAY + 60)));
    assert!(
        held(&run(&db, &after, T0 + 2 * DAY + 120)),
        "3 loads in a row since the reset, within 24 h"
    );
}

#[test]
fn reconcile_gone_needs_two_loads() {
    let db = StateDb::open_memory().unwrap();
    run(
        &db,
        &[pga(7, "Racing", &["a"]), pga(8, "Puzzle", &["b"])],
        T0,
    );
    let id = by_lutris(&db, 7).id;
    let only_puzzle = [pga(8, "Puzzle", &["b"])];
    // many loads within 7 days: marked, never deleted
    for t in [2, 4, 60, 3 * DAY, 6 * DAY] {
        run(&db, &only_puzzle, T0 + t);
        assert!(
            db.console_category(id).unwrap().is_some(),
            "deleted at +{t}s"
        );
    }
    assert_eq!(by_id(&db, id).gone_since, Some(T0 + 2), "the first load");
    // 7 days after the first load, and more than one load: deleted
    let rec = run(&db, &only_puzzle, T0 + 2 + GONE_SECS);
    assert!(
        rec.actions
            .iter()
            .any(|a| matches!(a, CategoryAction::Delete { id: x, .. } if *x == id))
    );
    assert!(db.console_category(id).unwrap().is_none());
    // the 7 days count from the first load that missed it (the console was closed for 30 days)
    let db = StateDb::open_memory().unwrap();
    run(
        &db,
        &[pga(7, "Racing", &["a"]), pga(8, "Puzzle", &["b"])],
        T0,
    );
    let id = by_lutris(&db, 7).id;
    let late = T0 + 30 * DAY;
    run(&db, &only_puzzle, late);
    assert_eq!(by_id(&db, id).gone_loads, 1);
    run(&db, &only_puzzle, late + 2);
    assert_eq!(
        by_id(&db, id).gone_loads,
        2,
        "two loads, but not 7 days: kept"
    );
    run(&db, &only_puzzle, late + GONE_SECS);
    assert!(
        db.console_category(id).unwrap().is_none(),
        "two loads and 7 days"
    );
}

#[test]
fn reconcile_id_reuse_not_rename() {
    let db = StateDb::open_memory().unwrap();
    run(&db, &[pga(12, "RPG", &["a", "b"])], T0);
    let old = by_lutris(&db, 12).id;
    rule_on(&db, old);
    // Lutris pruned RPG and gave id 12 to a new category with other games
    let rec = run(&db, &[pga(12, "Strategy", &["x", "y"])], T0 + 2);
    assert!(matches!(
        rec.actions[..],
        [CategoryAction::Detach { id: d }, CategoryAction::Create { lutris_id: 12, .. }] if d == old
    ));
    let o = by_id(&db, old);
    assert_eq!(
        (o.name.as_str(), o.lutris_id, o.attention.as_str()),
        ("RPG", None, ATTN_GONE)
    );
    assert_eq!(
        (o.gone_loads, o.gone_since, o.last_count),
        (1, Some(T0 + 2), 2)
    );
    let new = by_lutris(&db, 12);
    assert_ne!(new.id, old);
    assert_eq!(new.name, "Strategy");
    // the saved rule names the old row: a `missing` node, never a match on Strategy
    assert!(!rule_matches(&db, old));
}

#[test]
fn reconcile_reuse_detaches_old_row() {
    let db = StateDb::open_memory().unwrap();
    run(&db, &[pga(12, "RPG", &["a", "b"])], T0);
    let old = by_lutris(&db, 12).id;
    let reused = [pga(12, "Strategy", &["x"])];
    run(&db, &reused, T0 + 2);
    // a second load after the reuse: one new row, the old row still detached and counting, no third
    let rec = run(&db, &reused, T0 + 4);
    assert_eq!(rows(&db).len(), 2, "{:?}", rows(&db));
    assert!(
        !rec.actions
            .iter()
            .any(|a| matches!(a, CategoryAction::Create { .. }))
    );
    let o = by_id(&db, old);
    assert_eq!(
        (o.lutris_id, o.attention.as_str(), o.gone_loads),
        (None, ATTN_GONE, 2)
    );
    assert_eq!(
        rows(&db).iter().filter(|r| r.lutris_id == Some(12)).count(),
        1
    );
}

#[test]
fn reconcile_rename_plus_adds_while_closed() {
    let db = StateDb::open_memory().unwrap();
    run(&db, &[pga(5, "Shooters", &["a", "b", "c"])], T0);
    let id = by_lutris(&db, 5).id;
    rule_on(&db, id);
    // the console was closed: Lutris renamed it and two games were added (3 of 5 shared)
    run(&db, &[pga(5, "FPS", &["a", "b", "c", "d", "e"])], T0 + DAY);
    assert_eq!(rows(&db).len(), 1, "still one row");
    let r = by_id(&db, id);
    assert_eq!(
        (r.name.as_str(), r.attention.as_str(), r.last_count),
        ("FPS", "", 5)
    );
    assert!(
        rule_matches(&db, id),
        "the saved rule still names a live row"
    );
}

#[test]
fn reconcile_maybe_renamed_keeps_rules() {
    let db = StateDb::open_memory().unwrap();
    run(&db, &[pga(5, "Shooters", &["a", "b", "c", "d"])], T0);
    let id = by_lutris(&db, 5).id;
    rule_on(&db, id);
    // one member of seven shared: unsure. The old row keeps its id and takes the new name
    run(&db, &[pga(5, "Arcade", &["a", "x", "y", "z"])], T0 + 2);
    assert!(
        (overlap(
            &["a".into(), "b".into(), "c".into(), "d".into()],
            &["a".into(), "x".into(), "y".into(), "z".into()]
        ) - 1.0 / 7.0)
            .abs()
            < 1e-9
    );
    assert_eq!(rows(&db).len(), 1);
    let r = by_id(&db, id);
    assert_eq!(
        (r.name.as_str(), r.attention.as_str(), r.lutris_id),
        ("Arcade", ATTN_MAYBE_RENAMED, Some(5))
    );
    assert!(rule_matches(&db, id), "never `missing` by a guess");
}

#[test]
fn reconcile_recreate_gone_name_revives() {
    let db = StateDb::open_memory().unwrap();
    run(&db, &[pga(7, "Racing", &["a"])], T0);
    let id = by_lutris(&db, 7).id;
    rule_on(&db, id);
    db.set_category_pinned(id, false).unwrap();
    run(&db, &[], T0 + 2);
    assert_eq!(by_id(&db, id).attention, ATTN_GONE);
    assert!(!rule_matches(&db, id));
    // the user makes "racing" in the console: the same row comes back (same id, rules match again)
    let made = db.create_console_category(" racing ", &[], T0 + 4).unwrap();
    assert_eq!(made, CategoryCreated::Revived(id));
    let r = by_id(&db, id);
    assert_eq!(
        (
            r.name.as_str(),
            r.origin.as_str(),
            r.pinned,
            r.attention.as_str()
        ),
        ("racing", "console", true, "")
    );
    assert_eq!((r.lutris_id, r.gone_loads, r.gone_since), (None, 0, None));
    assert!(rule_matches(&db, id));
    assert_eq!(rows(&db).len(), 1);
    // a live name is refused; a deleted row of the same fold is purged and a new row made
    assert!(matches!(
        db.create_console_category("RACING", &[], T0 + 6),
        Err(Error::Name {
            error: NameError::Duplicate,
            ..
        })
    ));
    let undo = db.mark_category_deleted(id, T0 + 6).unwrap();
    let again = db.create_console_category("Racing", &[], T0 + 7).unwrap();
    assert!(
        matches!(again, CategoryCreated::ReplacedDeleted { purged, id: new } if purged == id && new > id)
    );
    assert!(
        db.undo_category_delete(&undo, None, None).is_err(),
        "its Undo is cancelled"
    );
}

#[test]
fn reconcile_gone_has_no_tab() {
    let db = StateDb::open_memory().unwrap();
    run(
        &db,
        &[pga(7, "Racing", &["a"]), pga(8, "Puzzle", &["b"])],
        T0,
    );
    let id = by_lutris(&db, 7).id;
    assert!(by_id(&db, id).on_strip());
    run(&db, &[pga(8, "Puzzle", &["b"])], T0 + 2);
    let r = by_id(&db, id);
    assert!(r.pinned, "the pin is not changed");
    assert!(!r.on_strip() && r.is_gone() && !r.rule_target());
    // the create check ignores it: the same name made again revives it (4.3)
    assert!(
        matches!(db.create_console_category("Racing", &[], T0 + 3), Ok(CategoryCreated::Revived(x)) if x == id)
    );
}

#[test]
fn reconcile_one_summary_toast() {
    let db = StateDb::open_memory().unwrap();
    let all = [
        pga(1, "Alpha", &["a"]),
        pga(2, "Beta", &["b"]),
        pga(3, "C", &["c"]),
        pga(4, "D", &["d"]),
        pga(5, "E", &["e"]),
    ];
    run(&db, &all, T0);
    let kept = &all[2..];
    run(&db, kept, T0 + 2);
    let rec = run(&db, kept, T0 + 2 + GONE_SECS);
    let deleted = rec
        .actions
        .iter()
        .filter(|a| matches!(a, CategoryAction::Delete { .. }))
        .count();
    assert_eq!(deleted, 2);
    assert_eq!(
        rec.toast.as_deref(),
        Some("2 categories were deleted in Lutris: Alpha, Beta")
    );
    // a load that deletes nothing says nothing
    assert!(run(&db, kept, T0 + 3 + GONE_SECS).toast.is_none());
}

#[test]
fn reconcile_remove_last_member_stays_pending() {
    let db = StateDb::open_memory().unwrap();
    let id = db
        .create_console_category("Local multiplayer", &[], T0)
        .unwrap()
        .id();
    // the first game was added in pga.db (lco_core::categories::Writer::add_game made id 40)
    db.set_category_lutris(id, 40, "Local multiplayer").unwrap();
    run(&db, &[pga(40, "Local multiplayer", &["g1-a"])], T0 + 1);
    assert_eq!(by_id(&db, id).last_count, 1);
    // the last member is removed: the pga row went in the same transaction (4.3, F2)
    db.category_emptied(id).unwrap();
    for t in [2, 4] {
        let rec = run(&db, &[], T0 + t);
        assert!(rec.actions.is_empty(), "{:?}", rec.actions);
    }
    let r = by_id(&db, id);
    assert_eq!(
        (r.lutris_id, r.last_count, r.attention.as_str(), r.pinned),
        (None, 0, "", true)
    );
    assert!(r.member_keys.is_empty() && r.on_strip());
}

#[test]
fn reconcile_skips_deleted_during_undo() {
    let db = StateDb::open_memory().unwrap();
    run(
        &db,
        &[pga(7, "Racing", &["a", "b"]), pga(8, "Puzzle", &["c"])],
        T0,
    );
    let id = by_lutris(&db, 7).id;
    rule_on(&db, id);
    // deleted in the console: pga row 7 is gone (lco-core), the registry row is marked
    let undo = db.mark_category_deleted(id, T0 + 1).unwrap();
    let marked = by_id(&db, id);
    assert_eq!(
        (marked.attention.as_str(), marked.lutris_id),
        (ATTN_DELETED, None)
    );
    // the reload right after, and another one: the row is untouched
    for t in [2, 4] {
        let rec = run(&db, &[pga(8, "Puzzle", &["c"])], T0 + t);
        assert!(rec.actions.iter().all(|a| !matches!(a,
            CategoryAction::Gone { id: x, .. } | CategoryAction::Delete { id: x, .. } | CategoryAction::Pending { id: x } if *x == id)));
        assert_eq!(by_id(&db, id), marked);
    }
    // the Undo re-makes the pga row (id 9) and a reload runs before the registry half: the deleted
    // row is neither linked nor doubled by a new row
    let rec = run(
        &db,
        &[pga(9, "Racing", &["a", "b"]), pga(8, "Puzzle", &["c"])],
        T0 + 5,
    );
    assert!(
        rec.actions
            .iter()
            .all(|a| matches!(a, CategoryAction::Seen { .. })),
        "{:?}",
        rec.actions
    );
    assert_eq!(by_id(&db, id), marked);
    assert_eq!(rows(&db).len(), 2);
    // the Undo gives the same row the new pga id; rules match again
    db.undo_category_delete(&undo, Some(9), Some("Racing"))
        .unwrap();
    let r = by_id(&db, id);
    assert_eq!(
        (r.attention.as_str(), r.lutris_id, r.last_count, r.pinned),
        ("", Some(9), 2, true)
    );
    assert!(rule_matches(&db, id));
    run(
        &db,
        &[pga(9, "Racing", &["a", "b"]), pga(8, "Puzzle", &["c"])],
        T0 + 6,
    );
    assert_eq!(rows(&db).len(), 2);
    // without the Undo, the row is purged when its 10 s end
    db.mark_category_deleted(id, T0 + 10).unwrap();
    assert_eq!(db.purge_deleted_categories(T0 + 9).unwrap(), 0);
    assert_eq!(db.purge_deleted_categories(T0 + 20).unwrap(), 1);
    assert!(db.console_category(id).unwrap().is_none());
    // once purged, a pga row of that name is an ordinary new category again
    let rec = run(
        &db,
        &[pga(9, "Racing", &["a", "b"]), pga(8, "Puzzle", &["c"])],
        T0 + 30,
    );
    assert!(
        rec.actions
            .iter()
            .any(|a| matches!(a, CategoryAction::Create { lutris_id: 9, .. }))
    );
}

#[test]
fn reconcile_lutris_category_pinned_by_default() {
    let db = StateDb::open_memory().unwrap();
    run(&db, &[pga(3, "Local multiplayer", &["a"])], T0);
    let r = by_lutris(&db, 3);
    assert_eq!((r.origin.as_str(), r.pinned), ("lutris", true));
    assert!(r.on_strip());
    // and one made in the console
    let id = db.create_console_category("Mine", &[], T0).unwrap().id();
    let m = by_id(&db, id);
    assert_eq!((m.origin.as_str(), m.pinned), ("console", true));
}

#[test]
fn reconcile_does_not_repin() {
    let db = StateDb::open_memory().unwrap();
    run(
        &db,
        &[pga(3, "Old stuff", &["a", "b"]), pga(4, "Other", &["c"])],
        T0,
    );
    let id = by_lutris(&db, 3).id;
    db.set_category_pinned(id, false).unwrap();
    // reloads: the same name, a rename, a gone load and its return, a twin: the tab stays off
    run(
        &db,
        &[pga(3, "Old stuff", &["a", "b"]), pga(4, "Other", &["c"])],
        T0 + 2,
    );
    run(
        &db,
        &[pga(3, "Old games", &["a", "b"]), pga(4, "Other", &["c"])],
        T0 + 4,
    );
    run(&db, &[pga(4, "Other", &["c"])], T0 + 6);
    run(
        &db,
        &[pga(3, "OTHER", &["a", "b"]), pga(4, "Other", &["c"])],
        T0 + 8,
    );
    let r = by_id(&db, id);
    assert!(!r.pinned && !r.on_strip());
    assert_eq!(r.attention, ATTN_TWIN);
}

#[test]
fn reconcile_skips_unaccepted_root() {
    let db = StateDb::open_memory().unwrap();
    run(&db, &[pga(7, "Racing", &["a"])], T0);
    let before = rows(&db);
    let version = db.data_version().unwrap();
    let changes = db.conn.total_changes();
    // demo data or a root the signature guard did not accept: writers off (D70)
    let rec = db
        .reconcile_console_categories(Some(&[pga(9, "Fake", &["z"])]), false, false, T0 + 2)
        .unwrap();
    assert_eq!(rec.skipped, Some(Skip::NotAccepted));
    assert!(rec.actions.is_empty() && rec.toast.is_none());
    assert_eq!(rows(&db), before);
    assert_eq!(db.conn.total_changes(), changes, "nothing written");
    assert_eq!(db.data_version().unwrap(), version);
    // the pure function says the same for any input
    let reg = rows(&db);
    let input = ReconcileInput {
        pga: Some(&[]),
        registry: &reg,
        accepted: false,
        mass_reuse: false,
        now: T0,
    };
    assert_eq!(
        reconcile_categories(&input).skipped,
        Some(Skip::NotAccepted)
    );
}

#[test]
fn reconcile_skips_a_mass_reuse_load() {
    let db = StateDb::open_memory().unwrap();
    run(&db, &[pga(7, "Racing", &["a"])], T0);
    let before = rows(&db);
    let rec = db
        .reconcile_console_categories(Some(&[pga(7, "Strategy", &["z"])]), true, true, T0 + 2)
        .unwrap();
    assert_eq!(rec.skipped, Some(Skip::MassReuse));
    assert_eq!(rows(&db), before);
}

#[test]
fn registry_rename_merge_and_pin() {
    let db = StateDb::open_memory().unwrap();
    run(&db, &[pga(3, "RPG", &["a"]), pga(4, "JRPG", &["b"])], T0);
    let rpg = by_lutris(&db, 3).id;
    let jrpg = by_lutris(&db, 4).id;
    rule_on(&db, jrpg);
    // rename: the name, its fold and the exact pga text
    db.rename_console_category(rpg, "Role playing", Some("Role playing"), &[])
        .unwrap();
    let r = by_id(&db, rpg);
    assert_eq!(
        (
            r.name.as_str(),
            r.name_fold.as_str(),
            r.lutris_name.as_deref()
        ),
        ("Role playing", "role playing", Some("Role playing"))
    );
    // onto another live row's fold: refused (that is the merge)
    assert!(matches!(
        db.rename_console_category(rpg, "jrpg", Some("jrpg"), &[]),
        Err(Error::Name {
            error: NameError::Duplicate,
            ..
        })
    ));
    // built-in tab names are refused for a category
    assert!(matches!(
        db.rename_console_category(rpg, "Favourites", None, &["Favourites"]),
        Err(Error::Name {
            error: NameError::Builtin,
            ..
        })
    ));
    // merge JRPG into Role playing: the rule is rewritten, the row goes
    assert_eq!(
        db.merge_console_category(jrpg, rpg, Some(3), Some("Role playing"))
            .unwrap(),
        1
    );
    assert!(db.console_category(jrpg).unwrap().is_none());
    assert_eq!(
        db.rule_users(&RuleTarget::Category(rpg)).unwrap().presets,
        1
    );
    assert_eq!(
        db.rule_users(&RuleTarget::Category(jrpg)).unwrap().presets,
        0
    );
    db.set_category_pinned(rpg, false).unwrap();
    assert!(!by_id(&db, rpg).on_strip());
    db.set_category_pinned(rpg, true).unwrap();
    // gone in Lutris, then a game is added to it from the console (the pga row is made again, id
    // 12): the row is linked to it and its gone mark is cleared
    run(&db, &[], T0 + 10);
    assert!(by_id(&db, rpg).is_gone());
    db.set_category_lutris(rpg, 12, "Role playing").unwrap();
    let r = by_id(&db, rpg);
    assert_eq!(
        (
            r.lutris_id,
            r.attention.as_str(),
            r.gone_loads,
            r.gone_since
        ),
        (Some(12), "", 0, None)
    );
    assert!(r.on_strip());
}

// ---- verification 1 (p4-data-fix1): the mass-vanish count, one row per Lutris id, twin folds ----

/// A registry row made by hand, for the pure function (rows two writers could never leave).
fn cat(
    id: i64,
    name: &str,
    lutris_id: Option<i64>,
    attention: &str,
    members: &[&str],
) -> ConsoleCategory {
    let gone = attention == ATTN_GONE;
    ConsoleCategory {
        id,
        name: name.into(),
        lutris_name: lutris_id.map(|_| name.to_owned()),
        name_fold: name_fold(name),
        lutris_id,
        origin: "lutris".into(),
        pinned: true,
        last_count: members.len() as i64,
        member_keys: members.iter().map(|m| m.to_string()).collect(),
        gone_loads: gone as i64,
        gone_since: gone.then_some(T0),
        attention: attention.into(),
        created_at: T0,
    }
}

fn holders(db: &StateDb, lutris_id: i64) -> Vec<i64> {
    rows(db)
        .into_iter()
        .filter(|r| r.lutris_id == Some(lutris_id))
        .map(|r| r.id)
        .collect()
}

#[test]
fn reconcile_mass_vanish_counts_one_load() {
    // spec 4.5 "vanished in one load": rows already marked gone are not counted again. Two
    // categories deleted in Lutris, then one more a day later (3 of 5 over two loads): no skip; a
    // category made in Lutris later gets its row and tab; the gone rows go after two loads and 7 days
    let db = StateDb::open_memory().unwrap();
    let all = [
        pga(1, "A", &["a"]),
        pga(2, "B", &["b"]),
        pga(3, "C", &["c"]),
        pga(4, "D", &["d"]),
        pga(5, "E", &["e"]),
    ];
    run(&db, &all, T0);
    let (a, b, c) = (
        by_lutris(&db, 1).id,
        by_lutris(&db, 2).id,
        by_lutris(&db, 3).id,
    );
    let rec = run(&db, &all[2..], T0 + DAY);
    assert_eq!(rec.skipped, None);
    let rec = run(&db, &all[3..], T0 + 2 * DAY);
    assert_eq!(rec.skipped, None, "only C vanished in this load");
    assert!(rec.toast.is_none());
    assert_eq!(by_id(&db, c).attention, ATTN_GONE);
    let mut later = all[3..].to_vec();
    later.push(pga(9, "New", &["n"]));
    let rec = run(&db, &later, T0 + 30 * DAY);
    assert_eq!(rec.skipped, None);
    assert!(
        by_lutris(&db, 9).on_strip(),
        "a Lutris category made later has a tab"
    );
    for id in [a, b, c] {
        assert!(db.console_category(id).unwrap().is_none(), "{id} deleted");
    }
    assert_eq!(
        rec.toast.as_deref(),
        Some("3 categories were deleted in Lutris: A, B, C")
    );
    // a real mass vanish is still caught, counted against the rows that were there before this
    // load: one of seven gone earlier, then four of the six others at once
    let db = StateDb::open_memory().unwrap();
    let seven: Vec<PgaCategory> = (1..=7)
        .map(|i| pga(i, &format!("K{i}"), &[&format!("k{i}")]))
        .collect();
    run(&db, &seven, T0);
    run(&db, &seven[1..], T0 + 2);
    let before = rows(&db);
    let rec = run(&db, &seven[5..], T0 + 4);
    assert_eq!(
        rec.skipped,
        Some(Skip::MassVanish {
            vanished: 4,
            linked: 6
        })
    );
    assert_eq!(rows(&db), before);
}

#[test]
fn reconcile_gone_row_reused_id_one_row() {
    // a gone row keeps its Lutris id (DA-25). Lutris reuses that id for a category the console
    // made (its first game): the gone row lets go of the id and keeps its clock, the console's row
    // is the only holder, no second row or tab, and the gone row is deleted on time. Both name
    // orders (the old code kept whichever row came last)
    for gone_name in ["Abc", "Zed"] {
        let db = StateDb::open_memory().unwrap();
        run(
            &db,
            &[pga(4, "Racing", &["r"]), pga(5, gone_name, &["p"])],
            T0,
        );
        let gone = by_lutris(&db, 5).id;
        run(&db, &[pga(4, "Racing", &["r"])], T0 + 2);
        assert_eq!(by_id(&db, gone).attention, ATTN_GONE);
        let bar = db.create_console_category("Bar", &[], T0 + 3).unwrap().id();
        db.set_category_lutris(bar, 5, "Bar").unwrap();
        assert_eq!(holders(&db, 5), [bar], "{gone_name}");
        let g = by_id(&db, gone);
        assert_eq!(
            (
                g.lutris_id,
                g.attention.as_str(),
                g.gone_loads,
                g.gone_since
            ),
            (None, ATTN_GONE, 1, Some(T0 + 2)),
            "{gone_name}: lets go of the id, keeps its clock"
        );
        let now = [pga(4, "Racing", &["r"]), pga(5, "Bar", &["g"])];
        let rec = run(&db, &now, T0 + 4);
        assert!(
            rec.actions.iter().all(|a| !matches!(
                a,
                CategoryAction::Create { .. } | CategoryAction::Detach { .. }
            )),
            "{gone_name}: {:?}",
            rec.actions
        );
        assert_eq!(rows(&db).iter().filter(|r| r.name == "Bar").count(), 1);
        assert_eq!(holders(&db, 5), [bar]);
        run(&db, &now, T0 + 2 + GONE_SECS);
        assert!(
            db.console_category(gone).unwrap().is_none(),
            "{gone_name}: deleted 7 days after its first missed load"
        );
    }
}

#[test]
fn reconcile_set_lutris_releases_stale_holder() {
    // Lutris deleted RPG (id 5) and, before the next load, a game added to the console's Bar made
    // Bar's pga row with the freed id 5: RPG lets go of it and is marked gone, its clock starts at
    // the next load; one row per id, RPG deleted after two loads and 7 days
    let db = StateDb::open_memory().unwrap();
    run(&db, &[pga(4, "Racing", &["r"]), pga(5, "RPG", &["p"])], T0);
    let rpg = by_lutris(&db, 5).id;
    let bar = db.create_console_category("Bar", &[], T0 + 1).unwrap().id();
    db.set_category_lutris(bar, 5, "Bar").unwrap();
    assert_eq!(holders(&db, 5), [bar]);
    let r = by_id(&db, rpg);
    assert_eq!(
        (
            r.lutris_id,
            r.attention.as_str(),
            r.gone_loads,
            r.gone_since
        ),
        (None, ATTN_GONE, 0, None)
    );
    assert!(!r.on_strip());
    let now = [pga(4, "Racing", &["r"]), pga(5, "Bar", &["g"])];
    let rec = run(&db, &now, T0 + 2);
    assert!(
        rec.actions.iter().all(|a| !matches!(
            a,
            CategoryAction::Create { .. } | CategoryAction::Detach { .. }
        )),
        "{:?}",
        rec.actions
    );
    let r = by_id(&db, rpg);
    assert_eq!((r.gone_loads, r.gone_since), (1, Some(T0 + 2)));
    run(&db, &now, T0 + 2 + GONE_SECS);
    assert!(db.console_category(rpg).unwrap().is_none());
    assert_eq!(holders(&db, 5), [bar]);
}

#[test]
fn reconcile_reused_id_links_pending_row() {
    // the console made "X" (pending, no pga row). Lutris deleted Old (id 5), then made "X" with a
    // game and gave it the freed id 5: Old is detached and the pending X is linked (4.5 "same fold
    // exists in pga: link it"), not doubled by a twin row
    let db = StateDb::open_memory().unwrap();
    run(&db, &[pga(1, "Alpha", &["a"]), pga(5, "Old", &["o"])], T0);
    let old = by_lutris(&db, 5).id;
    let x = db.create_console_category("X", &[], T0 + 1).unwrap().id();
    let rec = run(&db, &[pga(1, "Alpha", &["a"]), pga(5, "X", &["g"])], T0 + 2);
    assert!(
        matches!(
            rec.actions[..],
            [
                CategoryAction::Seen { .. },
                CategoryAction::Detach { id: d },
                CategoryAction::Link { id: l, lutris_id: 5, .. }
            ] if d == old && l == x
        ),
        "{:?}",
        rec.actions
    );
    assert_eq!(
        rows(&db)
            .iter()
            .filter(|r| r.name_fold.starts_with('x'))
            .count(),
        1
    );
    let r = by_id(&db, x);
    assert_eq!(
        (r.lutris_id, r.attention.as_str(), r.last_count),
        (Some(5), "", 1)
    );
    let o = by_id(&db, old);
    assert_eq!((o.lutris_id, o.attention.as_str()), (None, ATTN_GONE));
}

#[test]
fn reconcile_twin_suffix_never_collides() {
    // a category is really named "x#5"; then Lutris makes "X" and "x" (id 5): the twin's fold
    // "x#5" is taken, so it gets another free one; every load succeeds
    let db = StateDb::open_memory().unwrap();
    run(&db, &[pga(2, "x#5", &["a"])], T0);
    let three = [
        pga(2, "x#5", &["a"]),
        pga(3, "X", &["b"]),
        pga(5, "x", &["c"]),
    ];
    for t in [2, 4] {
        db.reconcile_console_categories(Some(&three), true, false, T0 + t)
            .expect("no UNIQUE failure");
    }
    let folds: HashSet<String> = rows(&db).into_iter().map(|r| r.name_fold).collect();
    assert_eq!(folds.len(), 3, "{folds:?}");
    let t = by_lutris(&db, 5);
    assert_eq!(
        (t.name_fold.as_str(), t.attention.as_str()),
        ("x#5-2", ATTN_TWIN)
    );
    assert_eq!(by_lutris(&db, 2).name_fold, "x#5");
}

#[test]
fn reconcile_links_twin_by_name() {
    // X (id 3) and an empty twin x (id 5, fold x#5). Lutris prunes the empty twin (pending, fold
    // kept), then makes "x" again: the pending twin is linked back by its name, no new row and no
    // UNIQUE failure. A twin with members gone and back under a new id is linked the same way
    let db = StateDb::open_memory().unwrap();
    run(&db, &[pga(3, "X", &["a"]), pga(5, "x", &[])], T0);
    let twin = by_lutris(&db, 5);
    assert_eq!(twin.name_fold, "x#5");
    run(&db, &[pga(3, "X", &["a"])], T0 + 2);
    assert_eq!(by_id(&db, twin.id).lutris_id, None);
    let rec = db
        .reconcile_console_categories(
            Some(&[pga(3, "X", &["a"]), pga(5, "x", &["c"])]),
            true,
            false,
            T0 + 4,
        )
        .expect("no UNIQUE failure");
    assert!(
        rec.actions
            .iter()
            .any(|a| matches!(a, CategoryAction::Link { id, lutris_id: 5, .. } if *id == twin.id)),
        "{:?}",
        rec.actions
    );
    assert_eq!(rows(&db).len(), 2);
    // with members: gone, then back as id 8
    run(&db, &[pga(3, "X", &["a"])], T0 + 6);
    assert_eq!(by_id(&db, twin.id).attention, ATTN_GONE);
    run(&db, &[pga(3, "X", &["a"]), pga(8, "x", &["c"])], T0 + 8);
    let r = by_id(&db, twin.id);
    // back next to X it is a live twin again, so it is marked again (verification 2, DA-42; this
    // read "" before, when the Link cleared the gone mark and left a suffixed row unmarked)
    assert_eq!(
        (r.lutris_id, r.attention.as_str(), r.name_fold.as_str()),
        (Some(8), ATTN_TWIN, "x#5")
    );
    assert_eq!(rows(&db).len(), 2);
}

#[test]
fn reconcile_link_prefers_member_overlap() {
    // two twins (Café 12 with game a, CAFÉ 14 with game b) are deleted in Lutris and made again
    // under ids 20 (b) and 21 (a): each row is linked to the one that has its games
    let db = StateDb::open_memory().unwrap();
    run(&db, &[pga(12, "Café", &["a"]), pga(14, "CAFÉ", &["b"])], T0);
    let (r12, r14) = (by_lutris(&db, 12).id, by_lutris(&db, 14).id);
    run(&db, &[], T0 + 2);
    assert!(by_id(&db, r12).is_gone() && by_id(&db, r14).is_gone());
    run(
        &db,
        &[pga(20, "CAFÉ", &["b"]), pga(21, "Café", &["a"])],
        T0 + 4,
    );
    assert_eq!(holders(&db, 20), [r14]);
    assert_eq!(holders(&db, 21), [r12]);
    assert_eq!(rows(&db).len(), 2);
}

#[test]
fn reconcile_two_holders_keep_one() {
    // two rows holding one Lutris id (left by an older build): the live row with the pga text is
    // kept, the other is detached in the same load, whichever comes first
    let p = [pga(5, "Bar", &["g"])];
    for registry in [
        vec![
            cat(3, "Bar", Some(5), "", &["g"]),
            cat(2, "Zed", Some(5), ATTN_GONE, &["z"]),
        ],
        vec![
            cat(2, "Zed", Some(5), ATTN_GONE, &["z"]),
            cat(3, "Bar", Some(5), "", &["g"]),
        ],
    ] {
        let rec = reconcile_categories(&ReconcileInput {
            pga: Some(&p),
            registry: &registry,
            accepted: true,
            mass_reuse: false,
            now: T0 + 2,
        });
        assert_eq!(
            rec.actions,
            vec![
                CategoryAction::Detach { id: 2 },
                CategoryAction::Seen {
                    id: 3,
                    members: vec!["g".into()],
                    clear_gone: false
                }
            ]
        );
    }
}

#[test]
fn reconcile_detach_keeps_gone_clock() {
    // RPG is gone since T0 + 2 and still holds id 5; three days later Lutris gives id 5 to another
    // category: RPG is detached but keeps its clock, so it is deleted 7 days after its first missed
    // load, not 7 days after the reuse
    let db = StateDb::open_memory().unwrap();
    run(&db, &[pga(4, "Racing", &["r"]), pga(5, "RPG", &["p"])], T0);
    let rpg = by_lutris(&db, 5).id;
    run(&db, &[pga(4, "Racing", &["r"])], T0 + 2);
    let next = [pga(4, "Racing", &["r"]), pga(5, "Strategy", &["s"])];
    let rec = run(&db, &next, T0 + 3 * DAY);
    assert!(rec.actions.contains(&CategoryAction::Detach { id: rpg }));
    let r = by_id(&db, rpg);
    assert_eq!(
        (
            r.lutris_id,
            r.attention.as_str(),
            r.gone_loads,
            r.gone_since
        ),
        (None, ATTN_GONE, 1, Some(T0 + 2))
    );
    run(&db, &next, T0 + 2 + GONE_SECS);
    assert!(db.console_category(rpg).unwrap().is_none());
}

#[test]
fn reconcile_undo_and_merge_release_stale_holder() {
    // Undo: Alpha 6, Racing 7, Sports 8. The console deletes Sports (pga row 8 goes), Lutris
    // deletes Racing, then the Undo makes Sports's pga row again and gets the freed id 7: Racing
    // lets go of it
    let db = StateDb::open_memory().unwrap();
    run(
        &db,
        &[
            pga(6, "Alpha", &["a"]),
            pga(7, "Racing", &["r"]),
            pga(8, "Sports", &["s"]),
        ],
        T0,
    );
    let (racing, sports) = (by_lutris(&db, 7).id, by_lutris(&db, 8).id);
    let undo = db.mark_category_deleted(sports, T0 + 1).unwrap();
    db.undo_category_delete(&undo, Some(7), Some("Sports"))
        .unwrap();
    assert_eq!(holders(&db, 7), [sports]);
    assert_eq!(by_id(&db, racing).attention, ATTN_GONE);
    // merge: Lutris deletes Sports (id 7 now); the console merges Alpha into its own Shooters,
    // which had no pga row: the merge makes it with the freed id 7
    let shooters = db
        .create_console_category("Shooters", &[], T0 + 2)
        .unwrap()
        .id();
    let alpha = by_lutris(&db, 6).id;
    db.merge_console_category(alpha, shooters, Some(7), Some("Shooters"))
        .unwrap();
    assert_eq!(holders(&db, 7), [shooters]);
    assert_eq!(by_id(&db, sports).attention, ATTN_GONE);
    let rec = run(&db, &[pga(7, "Shooters", &["a"])], T0 + 3);
    assert!(
        rec.actions.iter().all(|a| !matches!(
            a,
            CategoryAction::Create { .. } | CategoryAction::Detach { .. }
        )),
        "{:?}",
        rec.actions
    );
    assert_eq!(holders(&db, 7), [shooters]);
}

/// A small xorshift, so the random test is the same on every run.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

#[test]
fn reconcile_random_loads_keep_invariants() {
    // random Lutris and console changes between loads: at most two categories deleted per load
    // (so never a mass vanish), ids reused as Lutris does (the next id is the highest + 1), fold
    // twins, console categories that get their first game before a load. Every load is reconciled
    // and succeeds; after it every pga category has exactly one row, with its exact text, that is not
    // gone; no two rows ever hold one Lutris id; a gone row never holds a live id
    const NAMES: [&str; 9] = [
        "Racing",
        "RACING",
        "Puzzle",
        "x",
        "X",
        "x#5",
        "x#5-2",
        "Café",
        "Cafe\u{301}",
    ];
    const GAMES: [&str; 6] = ["g1", "g2", "g3", "g4", "g5", "g6"];
    let check_one_holder = |db: &StateDb, at: &str| {
        let mut seen = HashSet::new();
        for r in rows(db) {
            if let Some(l) = r.lutris_id {
                assert!(seen.insert(l), "{at}: two rows hold {l}: {:?}", rows(db));
            }
        }
    };
    let mut loads = 0;
    for seed in 1..=40u64 {
        let db = StateDb::open_memory().unwrap();
        let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let mut cats: Vec<PgaCategory> = Vec::new();
        let mut now = T0;
        let mut deletes = 0;
        for step in 0..150 {
            let at = format!("seed {seed} step {step}");
            let next_id = |c: &[PgaCategory]| c.iter().map(|p| p.id).max().unwrap_or(0) + 1;
            let members = |rng: &mut Rng| -> Vec<String> {
                let n = rng.below(3);
                let mut v: Vec<String> = (0..n)
                    .map(|_| GAMES[rng.below(GAMES.len())].to_owned())
                    .collect();
                v.sort();
                v.dedup();
                v
            };
            match rng.below(9) {
                0 | 1 => {
                    let name = NAMES[rng.below(NAMES.len())];
                    if cats.iter().all(|p| p.name != name) {
                        let m = members(&mut rng);
                        cats.push(pga(next_id(&cats), name, &[]));
                        cats.last_mut().unwrap().members = m;
                    }
                }
                2 if deletes < 2 && !cats.is_empty() => {
                    cats.remove(rng.below(cats.len()));
                    deletes += 1;
                }
                3 if !cats.is_empty() => {
                    let name = NAMES[rng.below(NAMES.len())];
                    let i = rng.below(cats.len());
                    if cats.iter().all(|p| p.name != name) {
                        cats[i].name = name.into();
                    }
                }
                4 if !cats.is_empty() => {
                    let i = rng.below(cats.len());
                    cats[i].members = members(&mut rng);
                }
                5 => {
                    let _ = db.create_console_category(NAMES[rng.below(NAMES.len())], &[], now);
                }
                6 => {
                    // a console category without a pga row gets its first game: lco-core finds a
                    // pga row of its fold or makes one with the next id, then the registry half
                    let pending: Vec<ConsoleCategory> = rows(&db)
                        .into_iter()
                        .filter(|r| r.lutris_id.is_none() && !r.is_gone())
                        .collect();
                    if pending.is_empty() {
                        continue;
                    }
                    let r = &pending[rng.below(pending.len())];
                    let game = GAMES[rng.below(GAMES.len())].to_owned();
                    let f = name_fold(&r.name);
                    let (id, text) = match cats.iter_mut().find(|p| name_fold(&p.name) == f) {
                        Some(p) => {
                            if !p.members.contains(&game) {
                                p.members.push(game);
                            }
                            (p.id, p.name.clone())
                        }
                        None => {
                            let id = next_id(&cats);
                            cats.push(pga(id, &r.name, &[&game]));
                            (id, r.name.clone())
                        }
                    };
                    let before = rows(&db);
                    match db.set_category_lutris(r.id, id, &text) {
                        Ok(()) => {}
                        // the pga row of the fold is a live twin's own (DA-44): refused, nothing
                        // written (lco-core's step 2 still adopted it; contract note 13)
                        Err(Error::Invalid(m)) if m.contains("is held by category") => {
                            assert!(
                                before.iter().any(|h| h.id != r.id
                                    && h.lutris_id == Some(id)
                                    && h.lutris_name.as_deref() == Some(text.as_str())
                                    && !h.is_gone()),
                                "{at}: {m}"
                            );
                            assert_eq!(rows(&db), before, "{at}");
                        }
                        Err(e) => panic!("{at}: {e}"),
                    }
                    check_one_holder(&db, &at);
                }
                _ => {
                    now += 1 + rng.below(3 * DAY as usize) as i64;
                    let rec = db
                        .reconcile_console_categories(Some(&cats), true, false, now)
                        .unwrap_or_else(|e| panic!("{at}: {e}"));
                    assert_eq!(rec.skipped, None, "{at}");
                    deletes = 0;
                    loads += 1;
                    check_one_holder(&db, &at);
                    let reg = rows(&db);
                    for p in &cats {
                        let h: Vec<&ConsoleCategory> =
                            reg.iter().filter(|r| r.lutris_id == Some(p.id)).collect();
                        assert_eq!(h.len(), 1, "{at}: pga {} {:?}: {reg:?}", p.id, p.name);
                        assert_eq!(h[0].lutris_name.as_deref(), Some(p.name.as_str()), "{at}");
                        assert!(!h[0].is_gone(), "{at}: {:?}", h[0]);
                    }
                    for r in reg.iter().filter(|r| r.is_gone()) {
                        assert!(
                            r.lutris_id.is_none_or(|l| cats.iter().all(|p| p.id != l)),
                            "{at}: a gone row holds a live id: {r:?}"
                        );
                    }
                }
            }
        }
    }
    assert!(loads > 1000, "{loads} loads");
}

#[test]
fn reconcile_twin_rename_keeps_its_fold() {
    // the twin CAFÉ (id 14, fold café#14) is renamed in Lutris to "café" (the same fold, same
    // games): it keeps its own suffixed fold, it does not take a new one
    let db = StateDb::open_memory().unwrap();
    run(&db, &[pga(12, "Café", &["a"]), pga(14, "CAFÉ", &["b"])], T0);
    let twin = by_lutris(&db, 14);
    assert_eq!(twin.name_fold, "café#14");
    let rec = run(
        &db,
        &[pga(12, "Café", &["a"]), pga(14, "café", &["b"])],
        T0 + 2,
    );
    assert!(
        rec.actions
            .iter()
            .any(|a| matches!(a, CategoryAction::Rename { id, .. } if *id == twin.id)),
        "{:?}",
        rec.actions
    );
    let r = by_id(&db, twin.id);
    assert_eq!(
        (r.name.as_str(), r.name_fold.as_str(), r.attention.as_str()),
        ("café", "café#14", ATTN_TWIN)
    );
}

// ---- verification 2 (p4-data-fix2): create, rename and the twin mark around gone and deleted rows ----

#[test]
fn reconcile_create_revive_purges_deleted_row_of_the_fold() {
    // 4.3 Create: a gone twin `rpg` (fold rpg#7) and `RPG` deleted in the console moments ago (fold
    // rpg, in its Undo window). Creating "RPG" purges the deleted row first (its Undo is cancelled)
    // and revives the gone row in place; no raw UNIQUE error (p4-data-v2-spec-4, defects-6 (b))
    let db = StateDb::open_memory().unwrap();
    run(&db, &[pga(5, "RPG", &["a"]), pga(7, "rpg", &["b"])], T0);
    let (big, twin) = (by_lutris(&db, 5).id, by_lutris(&db, 7).id);
    assert_eq!(by_id(&db, twin).name_fold, "rpg#7");
    run(&db, &[pga(5, "RPG", &["a"])], T0 + 2);
    assert_eq!(by_id(&db, twin).attention, ATTN_GONE);
    let undo = db.mark_category_deleted(big, T0 + 3).unwrap();
    let made = db
        .create_console_category("RPG", &[], T0 + 4)
        .expect("no raw UNIQUE error");
    assert_eq!(
        made,
        CategoryCreated::RevivedAfterPurge {
            purged: big,
            id: twin
        }
    );
    assert!(
        db.console_category(big).unwrap().is_none(),
        "the deleted row is purged"
    );
    let r = by_id(&db, twin);
    assert_eq!(
        (
            r.name.as_str(),
            r.name_fold.as_str(),
            r.attention.as_str(),
            r.origin.as_str()
        ),
        ("RPG", "rpg", "", "console")
    );
    assert!(r.on_strip());
    assert!(
        db.undo_category_delete(&undo, None, None).is_err(),
        "its Undo is cancelled"
    );
}

#[test]
fn reconcile_create_revives_the_gone_row_that_holds_the_fold() {
    // two gone rows of one fold, the twin with the lower registry id (Action was renamed in Lutris to
    // "rpg" next to RPG, then both were deleted in Lutris): creating "RPG" revives the row that holds
    // the plain fold, the other stays gone with its suffix (p4-data-v2-defects-6 (a))
    let db = StateDb::open_memory().unwrap();
    run(&db, &[pga(3, "Action", &["a"]), pga(5, "RPG", &["b"])], T0);
    let (action, rpg) = (by_lutris(&db, 3).id, by_lutris(&db, 5).id);
    assert!(action < rpg);
    run(&db, &[pga(3, "rpg", &["a"]), pga(5, "RPG", &["b"])], T0 + 2);
    assert_eq!(by_id(&db, action).name_fold, "rpg#3");
    run(&db, &[], T0 + 4);
    assert!(by_id(&db, action).is_gone() && by_id(&db, rpg).is_gone());
    let made = db
        .create_console_category("RPG", &[], T0 + 5)
        .expect("no raw UNIQUE error");
    assert_eq!(made, CategoryCreated::Revived(rpg));
    let r = by_id(&db, rpg);
    assert_eq!((r.name_fold.as_str(), r.attention.as_str()), ("rpg", ""));
    let a = by_id(&db, action);
    assert_eq!(
        (a.name_fold.as_str(), a.attention.as_str()),
        ("rpg#3", ATTN_GONE)
    );
    // the other spelling is now a live duplicate
    assert!(matches!(
        db.create_console_category("rpg", &[], T0 + 6),
        Err(Error::Name {
            error: NameError::Duplicate,
            ..
        })
    ));
}

#[test]
fn reconcile_create_name_of_a_twin_suffix() {
    // a category really named `x#5` while the twin X (Lutris id 5) holds the fold `x#5`: the name is
    // free (no category has it), so it is made with its plain fold and the twin moves to the next
    // free suffix, as reconcile does for the same name from Lutris (p4-data-v2-defects-6 (c))
    let db = StateDb::open_memory().unwrap();
    let cats = [pga(4, "x", &["a"]), pga(5, "X", &["b"])];
    run(&db, &cats, T0);
    let twin = by_lutris(&db, 5).id;
    assert_eq!(by_id(&db, twin).name_fold, "x#5");
    let made = db
        .create_console_category("x#5", &[], T0 + 1)
        .expect("a free name is not a duplicate");
    let r = by_id(&db, made.id());
    assert_eq!(
        (r.name.as_str(), r.name_fold.as_str(), r.attention.as_str()),
        ("x#5", "x#5", "")
    );
    let t = by_id(&db, twin);
    assert_eq!(
        (t.name_fold.as_str(), t.attention.as_str()),
        ("x#5-2", ATTN_TWIN)
    );
    let rec = run(&db, &cats, T0 + 2);
    assert!(
        rec.actions
            .iter()
            .all(|a| matches!(a, CategoryAction::Seen { .. })),
        "{:?}",
        rec.actions
    );
    assert_eq!(rows(&db).len(), 3);
}

#[test]
fn reconcile_rename_onto_a_gone_name() {
    // 4.3: gone and deleted rows are ignored by the name check. A rename onto the name of a category
    // deleted in Lutris is allowed: the gone row moves to a suffixed fold and keeps its mark and
    // clock, the renamed row has the plain fold and no twin mark, and when the gone row is deleted
    // nothing is left marked (p4-data-v2-defects-3; DA-41)
    let db = StateDb::open_memory().unwrap();
    run(&db, &[pga(1, "Foo", &["a"]), pga(2, "Bar", &["b"])], T0);
    let (foo, bar) = (by_lutris(&db, 1).id, by_lutris(&db, 2).id);
    run(&db, &[pga(1, "Foo", &["a"])], T0 + 2);
    assert_eq!(by_id(&db, bar).attention, ATTN_GONE);
    // a Lutris category: lco_core renamed pga 1 to "Bar" (Renamed::Done), then the registry half
    db.rename_console_category(foo, "Bar", Some("Bar"), &[])
        .expect("the name of a gone row is free");
    let f = by_id(&db, foo);
    assert_eq!(
        (
            f.name.as_str(),
            f.name_fold.as_str(),
            f.attention.as_str(),
            f.lutris_name.as_deref()
        ),
        ("Bar", "bar", "", Some("Bar"))
    );
    let g = by_id(&db, bar);
    assert_eq!(
        (
            g.name_fold.as_str(),
            g.attention.as_str(),
            g.gone_loads,
            g.gone_since
        ),
        ("bar#2", ATTN_GONE, 1, Some(T0 + 2))
    );
    let now = [pga(1, "Bar", &["a"])];
    let rec = run(&db, &now, T0 + 4);
    assert!(
        rec.actions.iter().all(|a| !matches!(
            a,
            CategoryAction::Rename { .. } | CategoryAction::Create { .. }
        )),
        "{:?}",
        rec.actions
    );
    let rec = run(&db, &now, T0 + 2 + GONE_SECS);
    assert!(
        rec.actions
            .iter()
            .any(|a| matches!(a, CategoryAction::Delete { id, .. } if *id == bar))
    );
    let f = by_id(&db, foo);
    assert_eq!((f.name_fold.as_str(), f.attention.as_str()), ("bar", ""));
    // a pending console category renamed onto a gone name; the gone row then comes back in Lutris
    let db = StateDb::open_memory().unwrap();
    run(&db, &[pga(2, "Bar", &["b"])], T0);
    let bar = by_lutris(&db, 2).id;
    run(&db, &[], T0 + 2);
    let p = db
        .create_console_category("Pending", &[], T0 + 3)
        .unwrap()
        .id();
    db.rename_console_category(p, "Bar", None, &[]).unwrap();
    assert_eq!(by_id(&db, p).name_fold, "bar");
    assert_eq!(by_id(&db, bar).name_fold, "bar#2");
    run(&db, &[pga(2, "Bar", &["b"])], T0 + 5);
    let b = by_id(&db, bar);
    assert_eq!(
        (b.name_fold.as_str(), b.attention.as_str(), b.lutris_id),
        ("bar#2", ATTN_TWIN, Some(2)),
        "back in Lutris: a live twin, marked"
    );
    assert!(b.on_strip());
    let p = by_id(&db, p);
    assert_eq!((p.name_fold.as_str(), p.attention.as_str()), ("bar", ""));
    // while a deleted row (its 10 s Undo) holds the name, a rename onto it is refused
    let q = db.create_console_category("Qux", &[], T0 + 6).unwrap().id();
    db.mark_category_deleted(q, T0 + 6).unwrap();
    assert!(matches!(
        db.rename_console_category(p.id, "QUX", None, &[]),
        Err(Error::Name {
            error: NameError::Duplicate,
            ..
        })
    ));
}

#[test]
fn reconcile_twin_mark_cleared_when_the_other_twin_goes() {
    // a twin keeps its suffix only while another row holds its plain fold: when that row is deleted
    // by reconcile (gone for two loads and 7 days) or purged after a console delete, the twin takes
    // the plain fold back and loses the mark (p4-data-v2-defects-3; DA-42)
    let db = StateDb::open_memory().unwrap();
    run(&db, &[pga(1, "Bar", &["a"]), pga(2, "BAR", &["b"])], T0);
    let twin = by_lutris(&db, 2).id;
    assert_eq!(by_id(&db, twin).name_fold, "bar#2");
    run(&db, &[pga(2, "BAR", &["b"])], T0 + 2);
    let rec = run(&db, &[pga(2, "BAR", &["b"])], T0 + 2 + GONE_SECS);
    assert_eq!(
        rec.toast.as_deref(),
        Some("1 category was deleted in Lutris: Bar")
    );
    let t = by_id(&db, twin);
    assert_eq!((t.name_fold.as_str(), t.attention.as_str()), ("bar", ""));
    // a console delete, purged at the end of its Undo
    let db = StateDb::open_memory().unwrap();
    run(&db, &[pga(1, "Bar", &["a"]), pga(2, "BAR", &["b"])], T0);
    let (bar, twin) = (by_lutris(&db, 1).id, by_lutris(&db, 2).id);
    db.mark_category_deleted(bar, T0 + 1).unwrap();
    assert_eq!(
        by_id(&db, twin).name_fold,
        "bar#2",
        "the deleted row holds its name"
    );
    assert_eq!(db.purge_deleted_categories(T0 + 11).unwrap(), 1);
    let t = by_id(&db, twin);
    assert_eq!((t.name_fold.as_str(), t.attention.as_str()), ("bar", ""));
    // the other twin renamed in the console, or merged into another category
    for merge in [false, true] {
        let db = StateDb::open_memory().unwrap();
        run(
            &db,
            &[
                pga(1, "Bar", &["a"]),
                pga(2, "BAR", &["b"]),
                pga(3, "Baz", &["c"]),
            ],
            T0,
        );
        let (bar, twin, baz) = (
            by_lutris(&db, 1).id,
            by_lutris(&db, 2).id,
            by_lutris(&db, 3).id,
        );
        if merge {
            db.merge_console_category(bar, baz, Some(3), Some("Baz"))
                .unwrap();
        } else {
            db.rename_console_category(bar, "Qux", Some("Qux"), &[])
                .unwrap();
        }
        let t = by_id(&db, twin);
        assert_eq!(
            (t.name_fold.as_str(), t.attention.as_str()),
            ("bar", ""),
            "merge {merge}"
        );
    }
}

#[test]
fn reconcile_set_lutris_refuses_a_live_twin_holder() {
    // Lutris has the twins "X" (the console's row) and "x" (a twin row). X's last game is removed in
    // the console, so X is pending; adding a game to X finds pga "x" by fold. The live twin keeps its
    // id and its tab (twins are never merged, 4.5): the registry write is refused, nothing is marked
    // gone and no "deleted in Lutris" toast follows (p4-data-v2-defects-5; DA-44)
    let db = StateDb::open_memory().unwrap();
    run(&db, &[pga(5, "X", &["a"]), pga(6, "x", &["b"])], T0);
    let (big, twin) = (by_lutris(&db, 5).id, by_lutris(&db, 6).id);
    assert_eq!(by_id(&db, twin).attention, ATTN_TWIN);
    db.category_emptied(big).unwrap();
    run(&db, &[pga(6, "x", &["b"])], T0 + 2);
    assert!(by_id(&db, big).on_strip() && by_id(&db, big).lutris_id.is_none());
    let refused = db.set_category_lutris(big, 6, "x");
    assert!(
        matches!(&refused, Err(Error::Invalid(m)) if m.contains(&format!("held by category {twin}"))),
        "{refused:?}"
    );
    let t = by_id(&db, twin);
    assert_eq!((t.lutris_id, t.attention.as_str()), (Some(6), ATTN_TWIN));
    assert!(t.on_strip());
    assert_eq!(by_id(&db, big).lutris_id, None);
    for now in [T0 + 4, T0 + 4 + GONE_SECS] {
        let rec = run(&db, &[pga(6, "x", &["b", "c"])], now);
        assert!(rec.toast.is_none(), "{:?}", rec.toast);
        assert!(
            rec.actions
                .iter()
                .all(|a| matches!(a, CategoryAction::Seen { .. })),
            "{:?}",
            rec.actions
        );
    }
    // a stale holder (another text at that id) is still released (DA-35)
    assert_eq!(holders(&db, 6), [twin]);
    db.set_category_lutris(big, 6, "X-new").unwrap();
    assert_eq!(holders(&db, 6), [big]);
    assert_eq!(by_id(&db, twin).attention, ATTN_GONE);
}
