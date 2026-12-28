use super::*;

fn row(id: &str, cfg: &str, name: &str) -> SourceRow {
    SourceRow {
        source_id: id.into(),
        fingerprint: lutris_fingerprint(&LutrisFingerprint {
            configpath: cfg,
            slug: &name.to_lowercase().replace(' ', "-"),
            runner: "wine",
            ..Default::default()
        }),
        slug: name.to_lowercase(),
        name: name.into(),
        detail: cfg.into(),
        uninstalled: false,
    }
}

fn run(db: &StateDb, rows: &[SourceRow], t: i64) -> Plan {
    scan(db, LUTRIS, rows, true, t).unwrap()
}

#[test]
fn fingerprint_order() {
    let f = |c, s, sid| {
        lutris_fingerprint(&LutrisFingerprint {
            configpath: c,
            service: s,
            service_id: sid,
            slug: "x",
            runner: "wine",
        })
    };
    // the config name is not part of the fingerprint (it changes on reinstall)
    assert_eq!(f("tetris-1700", "steam", "5"), "svc:steam:5");
    assert_eq!(f("tetris-1700", "", ""), "slug:x", "no runner in it");
    assert_eq!(f("", "steam", "5"), "svc:steam:5");
    assert_eq!(f("", "", ""), "slug:x");
}

#[test]
fn keys_have_the_documented_shape_and_differ() {
    let a = mint_key();
    let b = mint_key();
    assert!(a.starts_with("g1-") && a.len() == 19);
    assert!(a[3..].chars().all(|c| c.is_ascii_hexdigit()));
    assert_ne!(a, b);
}

#[test]
fn scan_wrote_only_when_a_row_t_game_reads_changes() {
    // spec 5.4: lco-library bumps the identity epoch after a scan that wrote a row t_game reads
    // (a key minted, retired or re-linked; p4-data-v3-spec-3)
    let only = |p: &Plan, f: fn(&Op) -> bool| p.ops.iter().all(f);
    let db = StateDb::open_memory().unwrap();
    let a = row("1", "a-1700000001", "A");
    let b = row("2", "b-1700000002", "B");
    // keys minted
    let p = run(&db, &[a.clone(), b.clone()], 10);
    assert!(only(&p, |o| matches!(o, Op::Mint { .. })) && p.wrote);
    // the same games again: Touch only
    let p = run(&db, &[a.clone(), b.clone()], 20);
    assert!(only(&p, |o| matches!(o, Op::Touch { .. })), "{:?}", p.ops);
    assert!(!p.wrote);
    // only the uninstalled mark changes (kv, not t_game)
    let mut bu = b.clone();
    bu.uninstalled = true;
    let p = run(&db, &[a.clone(), bu.clone()], 25);
    assert!(p.ops.iter().any(|o| matches!(o, Op::Uninstalled { .. })));
    assert!(only(&p, |o| matches!(
        o,
        Op::Touch { .. } | Op::Uninstalled { .. }
    )));
    assert!(!p.wrote);
    // Lutris gives B another id: Rebind
    let mut b3 = bu.clone();
    b3.source_id = "3".into();
    let p = run(&db, &[a.clone(), b3.clone()], 30);
    assert!(only(&p, |o| matches!(
        o,
        Op::Touch { .. } | Op::Rebind { .. }
    )));
    assert!(p.ops.iter().any(|o| matches!(o, Op::Rebind { .. })) && p.wrote);
    // B is gone from the scan: the first miss only counts, the second makes it missing
    let p = run(&db, std::slice::from_ref(&a), 40);
    assert!(p.ops.iter().any(|o| matches!(
        o,
        Op::Miss {
            now_missing: false,
            ..
        }
    )));
    assert!(only(&p, |o| matches!(
        o,
        Op::Touch { .. }
            | Op::Miss {
                now_missing: false,
                ..
            }
    )));
    assert!(!p.wrote);
    let p = run(&db, std::slice::from_ref(&a), 50);
    assert!(p.ops.iter().any(|o| matches!(
        o,
        Op::Miss {
            now_missing: true,
            ..
        }
    )));
    assert!(only(&p, |o| matches!(o, Op::Touch { .. } | Op::Miss { .. })) && p.wrote);
    // B back at its id: a Touch of a missing identity makes it active again
    let p = run(&db, &[a.clone(), b3.clone()], 60);
    assert!(only(&p, |o| matches!(o, Op::Touch { .. })), "{:?}", p.ops);
    assert!(p.wrote);
    assert_eq!(
        state_of(&db.conn, &p.keys["3"]).unwrap(),
        Some(IdState::Active)
    );
    assert!(!run(&db, &[a.clone(), b3.clone()], 70).wrote);
    // id 1 now holds another game: Retire and Mint
    let p = run(&db, &[row("1", "c-1800000001", "C"), b3.clone()], 80);
    assert!(p.ops.iter().any(|o| matches!(o, Op::Retire { .. })) && p.wrote);
    // a skipped scan writes nothing
    let p = scan(&db, LUTRIS, &[], false, 90).unwrap();
    assert!(p.skipped && !p.wrote);
}

#[test]
fn every_op_kind_says_whether_it_writes_a_t_game_row() {
    // the per-operation half of Plan::wrote; a Retire always comes with a Mint, Rebind or Touch
    // of a missing identity in a real plan, so its arm is checked here alone
    let k = || "g1-0000000000000001".to_string();
    let t = || String::from("x");
    assert!(op_writes(&Op::Retire { key: k() }));
    assert!(op_writes(&Op::Mint {
        key: k(),
        source_id: t(),
        fingerprint: t(),
        name: t(),
        slug: t(),
        detail: t(),
        reused: false,
    }));
    assert!(op_writes(&Op::Rebind {
        key: k(),
        source_id: t(),
        name: t(),
        slug: t(),
        fingerprint: t(),
        detail: t(),
    }));
    assert!(op_writes(&Op::Miss {
        key: k(),
        scans: 2,
        now_missing: true,
    }));
    assert!(!op_writes(&Op::Miss {
        key: k(),
        scans: 1,
        now_missing: false,
    }));
    assert!(!op_writes(&Op::Touch {
        key: k(),
        name: t(),
        slug: t(),
        fingerprint: t(),
        detail: t(),
    }));
    assert!(!op_writes(&Op::Uninstalled { key: k(), on: true }));
}

#[test]
fn same_scan_twice_keeps_keys() {
    let db = StateDb::open_memory().unwrap();
    let rows = [row("1", "a-1", "A"), row("2", "b-1", "B")];
    let p1 = run(&db, &rows, 10);
    let p2 = run(&db, &rows, 20);
    assert_eq!(p1.keys, p2.keys);
}

#[test]
fn id_reuse_gets_new_key_and_does_not_inherit_tags() {
    let db = StateDb::open_memory().unwrap();
    let p1 = run(&db, &[row("7", "old-1", "Old Game")], 10);
    let k_old = p1.keys["7"].clone();
    let tag = db.create_tag("favs", "").unwrap();
    db.tag_game(&k_old, tag).unwrap();
    // delete + re-add: Lutris reuses id 7 for a different game (other configpath)
    let p2 = run(&db, &[row("7", "new-2", "New Game")], 20);
    let k_new = p2.keys["7"].clone();
    assert_ne!(k_old, k_new);
    assert_eq!(state_of(&db.conn, &k_old).unwrap(), Some(IdState::Retired));
    assert!(db.game_tags(&k_new).unwrap().is_empty());
    assert_eq!(
        db.game_tags(&k_old).unwrap().len(),
        1,
        "old data is kept, not deleted"
    );
}

#[test]
fn a_swapped_pair_can_be_written_one_operation_at_a_time_after_parking() {
    // r2a-mrg-1: the two Rebinds of a swap land in different chunks of a big library
    let db = StateDb::open_memory().unwrap();
    let p1 = run(&db, &[row("1", "a-1", "A"), row("2", "b-1", "B")], 10);
    let swapped = [row("1", "b-1", "B"), row("2", "a-1", "A")];
    let plan = scan_plan(&db, LUTRIS, &swapped, true).unwrap();
    assert_eq!(plan.ops.len(), 2, "{:?}", plan.ops);
    // h4 merge: apply_ops itself parks the identity that holds the target id (core, r-P1M-6),
    // so even the first slice alone no longer hits the unique index; park_moving (ext-data)
    // is the belt for plans cut into slices. Both ways must work.
    {
        let db2 = StateDb::open_memory().unwrap();
        let q1 = run(&db2, &[row("1", "a-1", "A"), row("2", "b-1", "B")], 10);
        let plan2 = scan_plan(&db2, LUTRIS, &swapped, true).unwrap();
        for op in &plan2.ops {
            apply_ops(&db2, LUTRIS, std::slice::from_ref(op), 20).unwrap();
        }
        assert_eq!(plan2.keys["1"], q1.keys["2"]);
    }
    park_moving(&db, &plan.ops).unwrap();
    for op in &plan.ops {
        apply_ops(&db, LUTRIS, std::slice::from_ref(op), 20).unwrap();
    }
    assert_eq!(plan.keys["1"], p1.keys["2"]);
    assert_eq!(plan.keys["2"], p1.keys["1"]);
    let again = scan_plan(&db, LUTRIS, &swapped, true).unwrap();
    assert!(
        again.ops.iter().all(|o| matches!(o, Op::Touch { .. })),
        "{:?}",
        again.ops
    );
}

#[test]
fn renumbered_ids_keep_keys() {
    let db = StateDb::open_memory().unwrap();
    let p1 = run(&db, &[row("1", "a-1", "A"), row("2", "b-1", "B")], 10);
    let p2 = run(&db, &[row("11", "a-1", "A"), row("12", "b-1", "B")], 20);
    assert_eq!(p1.keys["1"], p2.keys["11"]);
    assert_eq!(p1.keys["2"], p2.keys["12"]);
}

#[test]
fn rename_keeps_key() {
    let db = StateDb::open_memory().unwrap();
    let p1 = run(&db, &[row("1", "a-1", "A")], 10);
    let mut r = row("1", "a-1", "Renamed");
    r.slug = "renamed".into();
    let p2 = run(&db, &[r], 20);
    assert_eq!(p1.keys["1"], p2.keys["1"]);
    let name: String = db
        .conn
        .query_row(
            "SELECT name FROM game_identity WHERE game_key=?1",
            [&p1.keys["1"]],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(name, "Renamed");
}

#[test]
fn failed_or_empty_read_changes_nothing() {
    let db = StateDb::open_memory().unwrap();
    let p = run(&db, &[row("1", "a-1", "A")], 10);
    let k = p.keys["1"].clone();
    assert!(scan(&db, LUTRIS, &[], false, 20).unwrap().skipped);
    assert!(
        scan(&db, LUTRIS, &[], true, 30).unwrap().skipped,
        "zero rows with active identities"
    );
    let (state, scans): (String, i64) = db
        .conn
        .query_row(
            "SELECT state, missing_scans FROM game_identity WHERE game_key=?1",
            [&k],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!((state.as_str(), scans), ("active", 0));
}

#[test]
fn two_misses_mark_missing_and_return_restores_same_key() {
    let db = StateDb::open_memory().unwrap();
    let a = row("1", "a-1", "A");
    let b = row("2", "b-1", "B");
    let k = run(&db, &[a.clone(), b.clone()], 10).keys["1"].clone();
    run(&db, std::slice::from_ref(&b), 20);
    assert_eq!(
        state_of(&db.conn, &k).unwrap(),
        Some(IdState::Active),
        "one miss is not enough"
    );
    run(&db, std::slice::from_ref(&b), 30);
    assert_eq!(state_of(&db.conn, &k).unwrap(), Some(IdState::Missing));
    // the game comes back under the same id
    let p = run(&db, &[a.clone(), b], 40);
    assert_ne!(p.keys["1"], "");
    // a Missing identity is not "active by id", so it is re-bound by fingerprint: same key
    assert_eq!(p.keys["1"], k);
    assert_eq!(state_of(&db.conn, &k).unwrap(), Some(IdState::Active));
}

#[test]
fn missing_game_returning_under_a_new_id_keeps_its_key() {
    let db = StateDb::open_memory().unwrap();
    let k = run(&db, &[row("1", "a-1", "A"), row("2", "b-1", "B")], 10).keys["1"].clone();
    run(&db, &[row("2", "b-1", "B")], 20);
    run(&db, &[row("2", "b-1", "B")], 30);
    let p = run(&db, &[row("2", "b-1", "B"), row("9", "a-1", "A")], 40);
    assert_eq!(p.keys["9"], k);
}

#[test]
fn two_same_fingerprint_games_are_not_guessed() {
    let db = StateDb::open_memory().unwrap();
    let mut a = row("1", "x", "A");
    let mut b = row("2", "x", "B");
    a.fingerprint = "slug:dup:wine".into();
    b.fingerprint = "slug:dup:wine".into();
    let p1 = run(&db, &[a.clone(), b.clone()], 10);
    // both renumbered: two candidates for each fingerprint, so new keys rather than a guess
    a.source_id = "5".into();
    b.source_id = "6".into();
    let p2 = run(&db, &[a, b], 20);
    assert_ne!(p2.keys["5"], p1.keys["1"]);
    assert_ne!(p2.keys["5"], p1.keys["2"]);
}

#[test]
fn library_source_identities_use_the_record_id() {
    let db = StateDb::open_memory().unwrap();
    let r = SourceRow {
        source_id: "steam:100".into(),
        fingerprint: record_fingerprint("steam:100"),
        slug: "x".into(),
        name: "X".into(),
        detail: String::new(),
        uninstalled: false,
    };
    let p = scan(&db, "steam-local", std::slice::from_ref(&r), true, 10).unwrap();
    let p2 = scan(&db, "steam-local", &[r], true, 20).unwrap();
    assert_eq!(p.keys, p2.keys);
    // the same id string in another source is another identity
    let q = scan(
        &db,
        LUTRIS,
        &[SourceRow {
            source_id: "steam:100".into(),
            fingerprint: "steam:100".into(),
            slug: "".into(),
            name: "".into(),
            detail: String::new(),
            uninstalled: false,
        }],
        true,
        30,
    )
    .unwrap();
    assert_ne!(q.keys["steam:100"], p.keys["steam:100"]);
}

fn game_row(id: &str, slug: &str, cfg: &str) -> SourceRow {
    SourceRow {
        source_id: id.into(),
        fingerprint: format!("slug:{slug}:wine"),
        slug: slug.into(),
        name: slug.into(),
        detail: cfg.into(),
        uninstalled: false,
    }
}

#[test]
fn reinstall_with_a_new_config_name_keeps_the_key() {
    // r6-SE-1: Lutris keeps the id and writes a new config name on reinstall
    let db = StateDb::open_memory().unwrap();
    let k = run(&db, &[game_row("4", "doom", "doom-1700000000")], 10).keys["4"].clone();
    let p = run(&db, &[game_row("4", "doom", "doom-1800000000")], 20);
    assert_eq!(p.keys["4"], k);
    let detail: String = db
        .conn
        .query_row(
            "SELECT detail FROM game_identity WHERE game_key=?1",
            [&k],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        detail, "1800000000",
        "the tie-break follows the game, stored as the suffix (D53)"
    );
}

#[test]
fn renaming_a_game_in_lutris_keeps_the_key_through_its_config_name() {
    let db = StateDb::open_memory().unwrap();
    let k = run(&db, &[game_row("4", "doom", "doom-1")], 10).keys["4"].clone();
    let p = run(&db, &[game_row("4", "doom-eternal", "doom-1")], 20);
    assert_eq!(p.keys["4"], k);
}

#[test]
fn shifted_ids_keep_every_key() {
    // r6-SE-2a: pga.db rebuilt, every id exists but means another game
    let db = StateDb::open_memory().unwrap();
    let p1 = run(
        &db,
        &[
            game_row("1", "a", "a-1"),
            game_row("2", "b", "b-1"),
            game_row("3", "c", "c-1"),
        ],
        10,
    );
    let p2 = run(
        &db,
        &[
            game_row("1", "c", "c-1"),
            game_row("2", "a", "a-1"),
            game_row("3", "b", "b-1"),
        ],
        20,
    );
    assert_eq!(p2.keys["1"], p1.keys["3"]);
    assert_eq!(p2.keys["2"], p1.keys["1"]);
    assert_eq!(p2.keys["3"], p1.keys["2"]);
    assert!(
        !p2.ops
            .iter()
            .any(|o| matches!(o, Op::Retire { .. } | Op::Mint { .. })),
        "nothing retired or minted"
    );
}

#[test]
fn a_swap_split_across_slices_applies() {
    // r-P1M-6: A and B trade ids; the plan is applied in slices of one operation
    let db = StateDb::open_memory().unwrap();
    let p1 = run(
        &db,
        &[game_row("1", "a", "a-1"), game_row("2", "b", "b-1")],
        10,
    );
    let rows = [game_row("1", "b", "b-1"), game_row("2", "a", "a-1")];
    let ids = identities(&db.conn, LUTRIS).unwrap();
    let p2 = plan(&rows, &ids, true, &mut mint_key);
    assert_eq!(p2.keys["1"], p1.keys["2"]);
    assert!(
        p2.ops
            .iter()
            .filter(|o| matches!(o, Op::Rebind { .. }))
            .count()
            == 2
    );
    for op in &p2.ops {
        apply_ops(&db, LUTRIS, std::slice::from_ref(op), 20).unwrap();
    }
    let at = |id: &str| -> String {
        db.conn
            .query_row(
                "SELECT game_key FROM game_identity WHERE source_id=?1 AND state='active'",
                [id],
                |r| r.get(0),
            )
            .unwrap()
    };
    assert_eq!(at("1"), p1.keys["2"]);
    assert_eq!(at("2"), p1.keys["1"]);
}

#[test]
fn an_uninstalled_game_stays_active_while_its_row_is_scanned() {
    // r6-SE-1: installed=0 rows are scanned too, so they never age toward 'missing'
    let db = StateDb::open_memory().unwrap();
    let rows = [game_row("1", "a", "a-1"), game_row("2", "b", "b-1")];
    let k = run(&db, &rows, 10).keys["2"].clone();
    for t in [20, 30, 40] {
        run(&db, &rows, t);
    }
    assert_eq!(state_of(&db.conn, &k).unwrap(), Some(IdState::Active));
}

#[test]
fn pre_0004_cfg_fingerprints_are_upgraded_not_replaced() {
    let db = StateDb::open_memory().unwrap();
    db.conn
        .execute(
            "INSERT INTO game_identity (game_key, source, source_id, fingerprint, first_seen, last_seen)
                 VALUES ('g1-old','lutris','4','cfg:doom-1',1,1)",
            [],
        )
        .unwrap();
    let p = run(&db, &[game_row("4", "doom", "doom-1")], 10);
    assert_eq!(p.keys["4"], "g1-old");
    let fp: String = db
        .conn
        .query_row(
            "SELECT fingerprint FROM game_identity WHERE game_key='g1-old'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(fp, "slug:doom:wine");
}

fn game_row_r(id: &str, slug: &str, runner: &str, cfg: &str) -> SourceRow {
    SourceRow {
        fingerprint: lutris_fingerprint(&LutrisFingerprint {
            slug,
            runner,
            ..Default::default()
        }),
        ..game_row(id, slug, cfg)
    }
}

/// A row as Lutris 0.5.22 leaves it after an uninstall: runner blanked.
fn game_row_u(id: &str, slug: &str, cfg: &str) -> SourceRow {
    SourceRow {
        uninstalled: true,
        fingerprint: lutris_fingerprint(&LutrisFingerprint {
            slug,
            runner: "",
            ..Default::default()
        }),
        ..game_row(id, slug, cfg)
    }
}

#[test]
fn a_reused_id_marks_the_new_identity_for_category_clean_up() {
    // r6-SE-3 / r4-SD-4: the id now belongs to another game; Lutris category rows may be stale
    let db = StateDb::open_memory().unwrap();
    run(&db, &[game_row("7", "old", "old-1")], 10);
    assert!(stale_category_ids(&db).unwrap().is_empty());
    // slug and config name differ, the runner is another one: clearly another game
    let p = run(&db, &[game_row_r("7", "new", "linux", "new-2")], 20);
    let stale = stale_category_ids(&db).unwrap();
    assert_eq!(stale, vec![(p.keys["7"].clone(), 7)]);
    clear_cats_stale(&db, &p.keys["7"]).unwrap();
    assert!(stale_category_ids(&db).unwrap().is_empty());
    // a game that merely moved id is not marked
    let p = run(&db, &[game_row_r("8", "new", "linux", "new-2")], 30);
    assert!(stale_category_ids(&db).unwrap().is_empty(), "{:?}", p.ops);
}

#[test]
fn same_runner_id_reuse_is_detected() {
    // r21-IS-3 / r4-SD-4: the commonest reuse: two wine games, the id changes hands
    let db = StateDb::open_memory().unwrap();
    let k = run(&db, &[game_row("7", "old", "old-1")], 10).keys["7"].clone();
    let p = run(&db, &[game_row("7", "new", "new-2")], 20);
    assert_ne!(p.keys["7"], k);
    assert_eq!(
        stale_category_ids(&db).unwrap(),
        vec![(p.keys["7"].clone(), 7)]
    );
}

#[test]
fn weak_evidence_of_a_reused_id_does_not_mark_anything() {
    let db = StateDb::open_memory().unwrap();
    run(&db, &[game_row("7", "old", "old-1")], 10);
    // the same config name (a rename): not another game
    let p = run(&db, &[game_row_r("7", "other", "linux", "old-1")], 20);
    assert!(stale_category_ids(&db).unwrap().is_empty(), "{:?}", p.ops);
    // no config name on one side: no evidence
    let p = run(&db, &[game_row_r("7", "third", "dosbox", "")], 40);
    assert!(stale_category_ids(&db).unwrap().is_empty(), "{:?}", p.ops);
}

#[test]
fn an_uninstall_scanned_in_between_keeps_the_key_through_the_reinstall() {
    // r21-IS-1 / r21-LW-1 / r6-SE-1: Lutris blanks the runner on uninstall; the reinstall
    // writes a new config name and the runner again
    let db = StateDb::open_memory().unwrap();
    let k = run(&db, &[game_row_r("4", "doom", "wine", "doom-1")], 10).keys["4"].clone();
    let fp = |db: &StateDb| -> String {
        db.conn
            .query_row(
                "SELECT fingerprint FROM game_identity WHERE game_key=?1",
                [&k],
                |r| r.get(0),
            )
            .unwrap()
    };
    let p = run(&db, &[game_row_u("4", "doom", "doom-1")], 20);
    assert_eq!(p.keys["4"], k);
    let p = run(&db, &[game_row_r("4", "doom", "wine", "doom-1700")], 30);
    assert_eq!(p.keys["4"], k, "{:?}", p.ops);
    assert!(
        !p.ops
            .iter()
            .any(|o| matches!(o, Op::Mint { .. } | Op::Retire { .. }))
    );
    assert_eq!(fp(&db), "slug:doom");
    assert!(stale_category_ids(&db).unwrap().is_empty());
}

#[test]
fn a_reinstall_under_another_slug_after_an_uninstall_scan_keeps_the_categories() {
    // r21-LW-1: uninstalled, scanned, reinstalled through an installer that writes foo-gog:
    // slug and config name differ, but the row never left Lutris: no clean-up
    let db = StateDb::open_memory().unwrap();
    run(&db, &[game_row_r("4", "foo", "wine", "foo-1")], 10);
    run(&db, &[game_row_u("4", "foo", "foo-1")], 20);
    let p = run(&db, &[game_row_r("4", "foo-gog", "wine", "foo-gog-2")], 30);
    assert!(stale_category_ids(&db).unwrap().is_empty(), "{:?}", p.ops);
    // without the uninstalled scan in between it is the reuse of an id
    let db = StateDb::open_memory().unwrap();
    run(&db, &[game_row_r("4", "foo", "wine", "foo-1")], 10);
    run(&db, &[game_row_r("4", "foo-gog", "wine", "foo-gog-2")], 30);
    assert_eq!(stale_category_ids(&db).unwrap().len(), 1);
}

#[test]
fn an_uninstalled_then_deleted_game_whose_id_is_reused_by_an_unrelated_game_is_flagged() {
    // r21-IS-3: uninstall scan, delete in Lutris, a new game at the highest id
    let db = StateDb::open_memory().unwrap();
    run(&db, &[game_row_r("4", "foo", "wine", "foo-1")], 10);
    run(&db, &[game_row_u("4", "foo", "foo-1")], 20);
    let p = run(&db, &[game_row_r("4", "bar", "linux", "bar-9")], 30);
    assert_eq!(stale_category_ids(&db).unwrap().len(), 1, "{:?}", p.ops);
    // a plain reinstall of the same name under another config name is not
    let db = StateDb::open_memory().unwrap();
    run(&db, &[game_row_r("4", "foo", "wine", "foo-1")], 10);
    run(&db, &[game_row_u("4", "foo", "foo-1")], 20);
    run(&db, &[game_row_r("4", "foo", "wine", "foo-2")], 30);
    assert!(stale_category_ids(&db).unwrap().is_empty());
    // known trade-off (L1): a new slug that contains the old one is taken for a reinstall
    let db = StateDb::open_memory().unwrap();
    run(&db, &[game_row_r("4", "doom", "wine", "doom-1")], 10);
    run(&db, &[game_row_u("4", "doom", "doom-1")], 20);
    run(
        &db,
        &[game_row_r("4", "doom-eternal", "wine", "doom-eternal-9")],
        30,
    );
    assert!(stale_category_ids(&db).unwrap().is_empty());
}

#[test]
fn old_slug_runner_fingerprints_still_match_and_are_rewritten() {
    let db = StateDb::open_memory().unwrap();
    db.conn
        .execute(
            "INSERT INTO game_identity (game_key, source, source_id, fingerprint, first_seen, last_seen)
                 VALUES ('g1-old','lutris','4','slug:doom:wine',1,1)",
            [],
        )
        .unwrap();
    let row = SourceRow {
        fingerprint: lutris_fingerprint(&LutrisFingerprint {
            slug: "doom",
            runner: "linux",
            ..Default::default()
        }),
        ..game_row("9", "doom", "doom-5")
    };
    let p = run(&db, &[row], 10);
    assert_eq!(p.keys["9"], "g1-old", "moved id, other runner, same slug");
    let fp: String = db
        .conn
        .query_row(
            "SELECT fingerprint FROM game_identity WHERE game_key='g1-old'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(fp, "slug:doom");
}

#[test]
fn a_scan_of_another_library_root_is_refused() {
    // r6-SE-2c
    let db = StateDb::open_memory().unwrap();
    let rows = [game_row("1", "a", "a-1")];
    let real = "/home/u/.local/share/lutris/pga.db";
    assert!(check_signature(&db, LUTRIS, real, &rows).unwrap());
    assert!(check_signature(&db, LUTRIS, real, &rows).unwrap());
    assert!(!check_signature(&db, LUTRIS, "/tmp/mock/pga.db", &rows).unwrap());
    adopt_signature(&db, LUTRIS, "/tmp/mock/pga.db").unwrap();
    assert!(check_signature(&db, LUTRIS, "/tmp/mock/pga.db", &rows).unwrap());
}

#[test]
fn a_database_from_before_the_guard_is_not_claimed_by_a_fixture_run() {
    // NEW-signature-lock: identities exist, no signature stored yet
    let db = StateDb::open_memory().unwrap();
    let real_rows = [game_row("1", "a", "a-1"), game_row("2", "b", "b-1")];
    run(&db, &real_rows, 10);
    let stored = |db: &StateDb| -> Option<String> {
        db.conn
            .query_row(
                "SELECT value FROM kv WHERE key='identity_signature:lutris'",
                [],
                |r| r.get(0),
            )
            .ok()
    };
    assert_eq!(stored(&db), None);
    // a fixture library comes first: refused, nothing stored
    let fixture = [game_row("900001", "mock-game", "mock-1")];
    assert!(!check_signature(&db, LUTRIS, "/mnt/fixture/lutris/pga.db", &fixture).unwrap());
    assert_eq!(stored(&db), None);
    // the real library next: it matches the identities and is stored
    let real = "/home/u/.local/share/lutris/pga.db";
    assert!(check_signature(&db, LUTRIS, real, &real_rows).unwrap());
    assert_eq!(stored(&db).as_deref(), Some(real));
    // and the fixture is still refused
    assert!(!check_signature(&db, LUTRIS, "/mnt/fixture/lutris/pga.db", &fixture).unwrap());
}

#[test]
fn a_moved_library_root_is_adopted_when_the_old_one_is_gone_and_the_games_match() {
    let db = StateDb::open_memory().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let old = dir.path().join("old/pga.db");
    let new = dir.path().join("new/pga.db");
    let rows = [game_row("1", "a", "a-1")];
    run(&db, &rows, 10);
    let (old_s, new_s) = (old.to_str().unwrap(), new.to_str().unwrap());
    assert!(check_signature(&db, LUTRIS, old_s, &rows).unwrap());
    // the old file exists: another root stays refused
    std::fs::create_dir_all(old.parent().unwrap()).unwrap();
    std::fs::write(&old, b"x").unwrap();
    assert!(!check_signature(&db, LUTRIS, new_s, &rows).unwrap());
    // it is gone: the same games under a new path are adopted, other games are not
    std::fs::remove_file(&old).unwrap();
    let other = [game_row("900001", "mock-game", "mock-1")];
    assert!(!check_signature(&db, LUTRIS, new_s, &other).unwrap());
    assert!(check_signature(&db, LUTRIS, new_s, &rows).unwrap());
    assert!(check_signature(&db, LUTRIS, new_s, &other).unwrap());
}

#[test]
fn alias_resolves_old_keys() {
    let db = StateDb::open_memory().unwrap();
    let a = run(&db, &[row("1", "a-1", "A"), row("2", "b-1", "B")], 10);
    db.conn
        .execute(
            "INSERT INTO game_key_alias VALUES (?1, ?2, 'merge', 1)",
            [&a.keys["1"], &a.keys["2"]],
        )
        .unwrap();
    assert_eq!(resolve_key(&db.conn, &a.keys["1"]).unwrap(), a.keys["2"]);
    assert_eq!(resolve_key(&db.conn, "nope").unwrap(), "nope");
}

// ---- phase 4, spec 4.7: the config-name suffix is the rename witness (D53, D75) ----

fn cats_stale_of(db: &StateDb, key: &str) -> i64 {
    db.conn
        .query_row(
            "SELECT cats_stale FROM game_identity WHERE game_key=?1",
            [key],
            |r| r.get(0),
        )
        .unwrap()
}

fn no_mint_or_retire(p: &Plan) -> bool {
    !p.ops
        .iter()
        .any(|o| matches!(o, Op::Mint { .. } | Op::Retire { .. }))
}

#[test]
fn identity_slug_rename_keeps_key() {
    // Lutris's own rename_config (L/config.py:39-46) turns 'army-1794921589' renamed to the slug
    // 'armyx' into 'armyx-1794921589': it keeps the timestamp. The values below are what the real
    // function returns (run on its own source, docs/phase4/data.md). Red at de0bbb8, where the
    // whole config name was compared.
    let db = StateDb::open_memory().unwrap();
    let k = run(
        &db,
        &[game_row_r("7", "army", "linux", "army-1794921589")],
        10,
    )
    .keys["7"]
        .clone();
    let p = run(
        &db,
        &[game_row_r("7", "armyx", "linux", "armyx-1794921589")],
        20,
    );
    assert_eq!(p.keys["7"], k, "same id, new slug, same suffix: same key");
    assert!(no_mint_or_retire(&p), "{:?}", p.ops);
    assert_eq!(cats_stale_of(&db, &k), 0);
    assert!(stale_category_ids(&db).unwrap().is_empty());
    // the ui agent's scan passes the suffix itself: still the same game
    let p = run(&db, &[game_row_r("7", "armyx", "linux", "1794921589")], 30);
    assert_eq!(p.keys["7"], k);
    assert!(no_mint_or_retire(&p), "{:?}", p.ops);
    // a reinstall has a new timestamp and another slug: that is another game
    let p = run(
        &db,
        &[game_row_r("7", "other", "linux", "other-1800000000")],
        40,
    );
    assert_ne!(p.keys["7"], k);
}

#[test]
fn identity_legacy_cfg_fingerprint_by_suffix() {
    // a v3-shaped identity: fingerprint `cfg:<whole config name>`, no detail. The row is passed
    // once as the whole name and once as the suffix; both find the same key in `same_game`
    // (rule 2: another id, another slug) and in `matches_any` (the library root guard).
    let legacy = |db: &StateDb| {
        db.conn
            .execute(
                "INSERT INTO game_identity (game_key, source, source_id, fingerprint, first_seen, last_seen)
                     VALUES ('g1-old','lutris','4','cfg:halo-161',1,1)",
                [],
            )
            .unwrap();
    };
    for detail in ["halo-161", "161"] {
        // same_game: a moved row with a new slug is matched only through the cfg: suffix
        let db = StateDb::open_memory().unwrap();
        legacy(&db);
        let p = run(&db, &[game_row_r("9", "halo-ce", "wine", detail)], 10);
        assert_eq!(p.keys["9"], "g1-old", "same_game with detail {detail}");
        // matches_any: no signature stored yet, identities exist: the root is accepted only
        // when a row matches one of them
        let db = StateDb::open_memory().unwrap();
        legacy(&db);
        let rows = [game_row_r("9", "halo-ce", "wine", detail)];
        assert!(
            check_signature(&db, LUTRIS, "/x/pga.db", &rows).unwrap(),
            "matches_any with detail {detail}"
        );
    }
    // another suffix matches neither
    let db = StateDb::open_memory().unwrap();
    legacy(&db);
    let rows = [game_row_r("9", "halo-ce", "wine", "halo-162")];
    assert!(!check_signature(&db, LUTRIS, "/x/pga.db", &rows).unwrap());
    let p = run(&db, &rows, 10);
    assert_ne!(p.keys["9"], "g1-old");
}

#[test]
fn identity_runner_change_keeps_key() {
    // pin (passes at de0bbb8, dda6266): the Configure dialog's runner change writes a new
    // runner and a new timestamp (game_common.py:320-329, 415-416); the slug stays
    let db = StateDb::open_memory().unwrap();
    let k = run(
        &db,
        &[game_row_r("7", "army", "linux", "army-1794921589")],
        10,
    )
    .keys["7"]
        .clone();
    let p = run(
        &db,
        &[game_row_r("7", "army", "wine", "army-1794999999")],
        20,
    );
    assert_eq!(p.keys["7"], k);
    assert!(no_mint_or_retire(&p), "{:?}", p.ops);
    assert_eq!(cats_stale_of(&db, &k), 0);
}

#[test]
fn identity_reinstall_other_runner_keeps_key() {
    // pin: an uninstall (Lutris 0.5.22 blanks the runner and the config name), then a
    // reinstall with another runner and a new config name, same slug
    let db = StateDb::open_memory().unwrap();
    let k = run(
        &db,
        &[game_row_r("4", "doom", "wine", "doom-1700000000")],
        10,
    )
    .keys["4"]
        .clone();
    let p = run(&db, &[game_row_u("4", "doom", "")], 20);
    assert_eq!(p.keys["4"], k);
    let p = run(
        &db,
        &[game_row_r("4", "doom", "linux", "doom-1800000000")],
        30,
    );
    assert_eq!(p.keys["4"], k);
    assert!(no_mint_or_retire(&p), "{:?}", p.ops);
    assert_eq!(cats_stale_of(&db, &k), 0);
}

#[test]
fn identity_id_reuse_flag() {
    for (old_runner, new_runner) in [("wine", "wine"), ("wine", "linux")] {
        let db = StateDb::open_memory().unwrap();
        let k_old = run(
            &db,
            &[game_row_r("7", "old", old_runner, "old-1700000000")],
            10,
        )
        .keys["7"]
            .clone();
        let tag = db.create_tag("mine", "").unwrap();
        db.tag_game(&k_old, tag).unwrap();
        let count =
            |db: &StateDb, sql: &str| -> i64 { db.conn.query_row(sql, [], |r| r.get(0)).unwrap() };
        let ids_before = count(&db, "SELECT count(*) FROM game_identity");
        // slug and suffix differ, whatever the runner: clearly another game
        let p = run(
            &db,
            &[game_row_r("7", "new", new_runner, "new-1800000000")],
            20,
        );
        let k_new = p.keys["7"].clone();
        assert_ne!(k_new, k_old, "{old_runner} -> {new_runner}");
        assert_eq!(
            cats_stale_of(&db, &k_new),
            1,
            "{old_runner} -> {new_runner}"
        );
        assert_eq!(stale_category_ids(&db).unwrap(), vec![(k_new.clone(), 7)]);
        // the scan deletes nothing: the old identity is retired, its tag stays on it
        assert_eq!(
            count(&db, "SELECT count(*) FROM game_identity"),
            ids_before + 1
        );
        assert_eq!(state_of(&db.conn, &k_old).unwrap(), Some(IdState::Retired));
        assert_eq!(db.games_with_tag(tag).unwrap(), vec![k_old.clone()]);
    }
    // only the runner differs (same slug, same suffix): the same game, not flagged
    let db = StateDb::open_memory().unwrap();
    let k = run(&db, &[game_row_r("7", "old", "wine", "old-1700000000")], 10).keys["7"].clone();
    let p = run(
        &db,
        &[game_row_r("7", "old", "linux", "old-1700000000")],
        20,
    );
    assert_eq!(p.keys["7"], k);
    assert!(stale_category_ids(&db).unwrap().is_empty());
}

#[test]
fn identity_service_rename_keeps_key() {
    // a service game: the svc: fingerprint does not change when Lutris renames it
    let svc = |slug: &str, cfg: &str| SourceRow {
        fingerprint: lutris_fingerprint(&LutrisFingerprint {
            configpath: cfg,
            service: "gog",
            service_id: "1207658924",
            slug,
            runner: "wine",
        }),
        ..game_row("5", slug, cfg)
    };
    let db = StateDb::open_memory().unwrap();
    let k = run(&db, &[svc("halo", "halo-1600000000")], 10).keys["5"].clone();
    let p = run(&db, &[svc("halo-ce", "halo-ce-1600000000")], 20);
    assert_eq!(p.keys["5"], k);
    assert!(no_mint_or_retire(&p), "{:?}", p.ops);
    // a moved id (pga.db rebuilt) with the same service id is the same game too
    let p = run(
        &db,
        &[svc("halo-ce", "halo-ce-1700000000")].map(|mut r| {
            r.source_id = "11".into();
            r
        }),
        30,
    );
    assert_eq!(p.keys["11"], k);
}

#[test]
fn same_second_games_keep_their_keys_when_ids_shift() {
    // Lutris names a config `<slug>-<int(time.time())>` (L/config.py make_game_config_id), so
    // games made in one second share the suffix: in the user's library 24 of 42 games (one
    // Steam sync) share 1794927633 (counted on a scratch copy of pga.db, docs/phase4/data.md).
    // A suffix match at the same id must not hand one game's key to another after a shift.
    let svc = |id: &str, appid: &str| SourceRow {
        fingerprint: lutris_fingerprint(&LutrisFingerprint {
            service: "steam",
            service_id: appid,
            slug: appid,
            ..Default::default()
        }),
        ..game_row(id, appid, &format!("{appid}-1794927633"))
    };
    let db = StateDb::open_memory().unwrap();
    let p1 = run(
        &db,
        &[svc("35", "100"), svc("36", "200"), svc("37", "300")],
        10,
    );
    let p2 = run(
        &db,
        &[svc("35", "300"), svc("36", "100"), svc("37", "200")],
        20,
    );
    assert_eq!(p2.keys["35"], p1.keys["37"]);
    assert_eq!(p2.keys["36"], p1.keys["35"]);
    assert_eq!(p2.keys["37"], p1.keys["36"]);
    assert!(no_mint_or_retire(&p2), "{:?}", p2.ops);
}

#[test]
fn a_rename_next_to_another_game_with_the_old_slug_keeps_both_keys() {
    // two games share the slug `army`; game 7 is renamed: the other one, claimed by its own
    // fingerprint at its own id, is no evidence that game 7 moved
    let db = StateDb::open_memory().unwrap();
    let p1 = run(
        &db,
        &[
            game_row_r("7", "army", "wine", "army-100"),
            game_row_r("9", "army", "wine", "army-200"),
        ],
        10,
    );
    let p2 = run(
        &db,
        &[
            game_row_r("7", "armyx", "wine", "armyx-100"),
            game_row_r("9", "army", "wine", "army-200"),
        ],
        20,
    );
    assert_eq!(p2.keys["7"], p1.keys["7"]);
    assert_eq!(p2.keys["9"], p1.keys["9"]);
    assert!(no_mint_or_retire(&p2), "{:?}", p2.ops);
}

#[test]
fn a_rename_and_a_new_game_with_the_old_slug_keep_their_own_keys() {
    // While the console is closed, game 7 is renamed in Lutris (rename_config keeps the
    // timestamp) and another game is added with the old slug (its own timestamp). The other
    // row carries game 7's old fingerprint but not its suffix, so it is no evidence that game
    // 7 moved: game 7 keeps its key and its tag, the new game gets a new key (verification 2,
    // p4-data-v2-defects-1; DA-39)
    let db = StateDb::open_memory().unwrap();
    let p1 = run(
        &db,
        &[game_row_r("7", "army", "wine", "army-1794921589")],
        10,
    );
    let k = p1.keys["7"].clone();
    let tag = db.create_tag("Co-op", "").unwrap();
    db.tag_game(&k, tag).unwrap();
    let p2 = run(
        &db,
        &[
            game_row_r("7", "armyx", "wine", "armyx-1794921589"),
            game_row_r("9", "army", "wine", "army-1800000000"),
        ],
        20,
    );
    assert_eq!(
        p2.keys["7"], k,
        "the renamed game keeps its key: {:?}",
        p2.ops
    );
    assert_ne!(p2.keys["9"], k, "the new game gets a key of its own");
    assert!(
        !p2.ops
            .iter()
            .any(|o| matches!(o, Op::Rebind { .. } | Op::Retire { .. })),
        "nothing rebound or retired: {:?}",
        p2.ops
    );
    assert!(
        p2.ops
            .iter()
            .any(|o| matches!(o, Op::Mint { source_id, .. } if source_id == "9")),
        "{:?}",
        p2.ops
    );
    assert_eq!(db.games_with_tag(tag).unwrap(), vec![k.clone()]);
    assert!(p2.replaced.is_empty(), "{:?}", p2.replaced);
}

#[test]
fn clearly_another_game_compares_the_config_suffix() {
    let id = |fp: &str, detail: &str| Identity {
        game_key: "g1-x".into(),
        source: LUTRIS.into(),
        source_id: "7".into(),
        fingerprint: fp.into(),
        detail: detail.into(),
        state: IdState::Active,
        missing_scans: 0,
        uninstalled: false,
    };
    // a rename: other slug, the same suffix, stored as the whole name or as the suffix
    let renamed = game_row_r("7", "armyx", "wine", "armyx-1794921589");
    assert!(!clearly_another_game(
        &id("slug:army", "army-1794921589"),
        &renamed
    ));
    assert!(!clearly_another_game(
        &id("slug:army", "1794921589"),
        &renamed
    ));
    let as_suffix = game_row_r("7", "armyx", "wine", "1794921589");
    assert!(!clearly_another_game(
        &id("slug:army", "army-1794921589"),
        &as_suffix
    ));
    // another slug and another suffix: another game, in either form
    let other = game_row_r("7", "doom", "wine", "doom-1800000000");
    assert!(clearly_another_game(
        &id("slug:army", "army-1794921589"),
        &other
    ));
    assert!(clearly_another_game(&id("slug:army", "1794921589"), &other));
    // an empty suffix (a trailing dash) is no evidence
    let dash = game_row_r("7", "doom", "wine", "doom-");
    assert!(!clearly_another_game(
        &id("slug:army", "army-1794921589"),
        &dash
    ));
}

/// Ten games with ids 1 to 10 (slug `g<n>`, config `g<n>-17000000<n>`).
fn ten_games() -> Vec<SourceRow> {
    (1..=10)
        .map(|n| {
            game_row_r(
                &n.to_string(),
                &format!("g{n}"),
                "wine",
                &format!("g{n}-17000000{n:02}"),
            )
        })
        .collect()
}

/// The same ten ids, the first `n` of them now another game (new slug, new suffix).
fn ten_with_replaced(n: usize) -> Vec<SourceRow> {
    let mut rows = ten_games();
    for (i, r) in rows.iter_mut().enumerate().take(n) {
        *r = game_row_r(
            &r.source_id,
            &format!("other{i}"),
            "wine",
            &format!("other{i}-18000000{i:02}"),
        );
    }
    rows
}

#[test]
fn identity_mass_reuse_guard() {
    // spec 4.7 (r28-LD-1): an older pga.db copied over the live one: 4 of 10 ids now hold
    // another game. mass_reuse: nothing flagged, keys minted, the 4 identities missing (not
    // retired), the scan deletes nothing.
    let db = StateDb::open_memory().unwrap();
    let first = run(&db, &ten_games(), 10);
    let old: Vec<String> = (1..=4)
        .map(|n| first.keys[&n.to_string()].clone())
        .collect();
    let p = run(&db, &ten_with_replaced(4), 20);
    assert!(mass_reuse(&p), "4 of 10 replaced is a mass reuse");
    assert_eq!(
        p.replaced,
        vec!["1", "2", "3", "4"],
        "the caller can tell the user"
    );
    assert!(
        !p.ops.iter().any(|o| matches!(o, Op::Retire { .. })),
        "nothing is retired: {:?}",
        p.ops
    );
    assert!(
        stale_category_ids(&db).unwrap().is_empty(),
        "nothing flagged"
    );
    assert!(
        !p.ops
            .iter()
            .any(|o| matches!(o, Op::Mint { reused: true, .. })),
        "{:?}",
        p.ops
    );
    for (i, k) in old.iter().enumerate() {
        assert_eq!(
            state_of(&db.conn, k).unwrap(),
            Some(IdState::Missing),
            "{k}"
        );
        let id = (i + 1).to_string();
        assert_ne!(
            &p.keys[&id], k,
            "the other game at id {id} has a key of its own"
        );
        assert_eq!(cats_stale_of(&db, &p.keys[&id]), 0);
    }
    // the other six keep their keys
    for n in 5..=10 {
        assert_eq!(p.keys[&n.to_string()], first.keys[&n.to_string()]);
    }
    // one of ten replaced is ordinary id reuse: retired and flagged as before
    let db = StateDb::open_memory().unwrap();
    let first = run(&db, &ten_games(), 10);
    let p = run(&db, &ten_with_replaced(1), 20);
    assert!(!mass_reuse(&p));
    assert_eq!(
        state_of(&db.conn, &first.keys["1"]).unwrap(),
        Some(IdState::Retired)
    );
    assert_eq!(
        stale_category_ids(&db).unwrap(),
        vec![(p.keys["1"].clone(), 1)]
    );
    // the thresholds: 3 ids and 25 % of the active identities
    assert!(!is_mass_reuse(2, 4), "two ids are never enough");
    assert!(is_mass_reuse(3, 12), "3 of 12 is 25 %");
    assert!(!is_mass_reuse(3, 13), "3 of 13 is under 25 %");
}

#[test]
fn identity_mass_reuse_roundtrip() {
    // spec 4.7, R1-9: restore an older pga.db, open the console once (a scan), put the newer
    // file back (another scan): every game has its original key again, none is retired, and
    // the tags of the replaced four are still on them.
    let db = StateDb::open_memory().unwrap();
    let first = run(&db, &ten_games(), 10);
    let tag = db.create_tag("mine", "").unwrap();
    for n in 1..=4 {
        db.tag_game(&first.keys[&n.to_string()], tag).unwrap();
    }
    let restored = run(&db, &ten_with_replaced(4), 20);
    assert!(mass_reuse(&restored));
    let back = run(&db, &ten_games(), 30);
    for n in 1..=10 {
        let id = n.to_string();
        assert_eq!(back.keys[&id], first.keys[&id], "id {id} got its key back");
        assert_eq!(
            state_of(&db.conn, &first.keys[&id]).unwrap(),
            Some(IdState::Active)
        );
    }
    let retired: i64 = db
        .conn
        .query_row(
            "SELECT count(*) FROM game_identity WHERE state='retired'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(retired, 0, "no key is retired: {:?}", back.ops);
    let mut tagged = db.games_with_tag(tag).unwrap();
    tagged.sort();
    let mut want: Vec<String> = (1..=4)
        .map(|n| first.keys[&n.to_string()].clone())
        .collect();
    want.sort();
    assert_eq!(tagged, want, "the tags of the four are still on them");
    // the keys minted for the other games were parked as missing, not retired, so a second
    // swap gives them back too
    for n in 1..=4 {
        let k = &restored.keys[&n.to_string()];
        assert_eq!(state_of(&db.conn, k).unwrap(), Some(IdState::Missing));
    }
    assert!(stale_category_ids(&db).unwrap().is_empty());
}

#[test]
fn identity_survives_reopen() {
    // r13-XT-10: keys are read back from the file, not from one open connection. Four games;
    // the file is closed and opened again between scans; one game is deleted, one renamed in
    // Lutris (rename_config keeps the timestamp), then the deleted one comes back.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.db");
    let games = |renamed: bool, with_2: bool| -> Vec<SourceRow> {
        let mut v = vec![
            game_row_r("1", "alpha", "wine", "alpha-1700000001"),
            game_row_r("2", "beta", "wine", "beta-1700000002"),
            if renamed {
                game_row_r("3", "gamma-goty", "wine", "gamma-goty-1700000003")
            } else {
                game_row_r("3", "gamma", "wine", "gamma-1700000003")
            },
            game_row_r("4", "delta", "linux", "delta-1700000004"),
        ];
        if !with_2 {
            v.remove(1);
        }
        v
    };
    let scan_in_file = |rows: &[SourceRow], t: i64| -> Plan {
        let db = StateDb::open(&path).unwrap();
        let p = run(&db, rows, t);
        drop(db);
        p
    };
    let first = scan_in_file(&games(false, true), 10);
    let keys = first.keys.clone();
    assert_eq!(keys.len(), 4);
    // deleted and renamed, each in its own run of the app
    for (t, want_state) in [(20, IdState::Active), (30, IdState::Missing)] {
        let p = scan_in_file(&games(true, false), t);
        for id in ["1", "3", "4"] {
            assert_eq!(p.keys[id], keys[id], "id {id} at t={t}");
        }
        assert!(no_mint_or_retire(&p), "{:?}", p.ops);
        let db = StateDb::open(&path).unwrap();
        assert_eq!(state_of(&db.conn, &keys["2"]).unwrap(), Some(want_state));
        assert_eq!(cats_stale_of(&db, &keys["3"]), 0);
    }
    // the deleted game returns under its id: its old key, active again
    let p = scan_in_file(&games(true, true), 40);
    assert_eq!(p.keys, keys);
    let db = StateDb::open(&path).unwrap();
    assert_eq!(
        state_of(&db.conn, &keys["2"]).unwrap(),
        Some(IdState::Active)
    );
    let stored: String = db
        .conn
        .query_row(
            "SELECT detail FROM game_identity WHERE game_key=?1",
            [&keys["3"]],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(stored, "1700000003", "the suffix is what the file keeps");
}

#[test]
fn identity_reinstall_rebinds_unique() {
    // spec 4.7 "Reinstall" (plan rule 2): the game is removed in Lutris and added again under
    // a new id and a new config name; the one not-retired identity with its fingerprint takes
    // the new row, with its tags; with two candidates nothing is guessed
    let db = StateDb::open_memory().unwrap();
    let k = run(
        &db,
        &[game_row_r("7", "doom", "wine", "doom-1700000000")],
        10,
    )
    .keys["7"]
        .clone();
    let tag = db.create_tag("shooter", "").unwrap();
    db.tag_game(&k, tag).unwrap();
    // removed: two scans without it make it missing
    run(
        &db,
        &[game_row_r("1", "other", "wine", "other-1600000000")],
        20,
    );
    run(
        &db,
        &[game_row_r("1", "other", "wine", "other-1600000000")],
        30,
    );
    assert_eq!(state_of(&db.conn, &k).unwrap(), Some(IdState::Missing));
    let rows = [
        game_row_r("1", "other", "wine", "other-1600000000"),
        game_row_r("12", "doom", "linux", "doom-1800000000"),
    ];
    let p = run(&db, &rows, 40);
    assert_eq!(p.keys["12"], k, "the unique candidate is re-bound");
    assert!(
        p.ops
            .iter()
            .any(|o| matches!(o, Op::Rebind { key, .. } if key == &k))
    );
    assert_eq!(state_of(&db.conn, &k).unwrap(), Some(IdState::Active));
    assert_eq!(db.games_with_tag(tag).unwrap(), vec![k.clone()]);
    assert_eq!(cats_stale_of(&db, &k), 0);
    // removed and added again between two scans (no scan saw it gone): the same
    let p = run(
        &db,
        &[
            rows[0].clone(),
            game_row_r("13", "doom", "wine", "doom-1900000000"),
        ],
        50,
    );
    assert_eq!(p.keys["13"], k);
    // two missing identities with the same slug: a new row is not given either key
    let db = StateDb::open_memory().unwrap();
    let first = run(
        &db,
        &[
            game_row_r("1", "dup", "wine", "dup-1700000001"),
            game_row_r("2", "dup", "wine", "dup-1700000002"),
        ],
        10,
    );
    run(&db, &[game_row_r("3", "x", "wine", "x-1")], 20);
    run(&db, &[game_row_r("3", "x", "wine", "x-1")], 30);
    let p = run(
        &db,
        &[
            game_row_r("3", "x", "wine", "x-1"),
            game_row_r("9", "dup", "wine", "dup-1800000000"),
        ],
        40,
    );
    assert_ne!(p.keys["9"], first.keys["1"]);
    assert_ne!(p.keys["9"], first.keys["2"]);
    assert!(
        p.ops
            .iter()
            .any(|o| matches!(o, Op::Mint { source_id, .. } if source_id == "9"))
    );
}
