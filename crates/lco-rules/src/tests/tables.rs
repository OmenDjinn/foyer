//! The pga copy (5.4, D63), `t_field_best` (5.4, D60, D76) and the 250 ms budget (5.4 step 5).

use super::fixture::*;
use crate::conn::{Clock, ListOpts, Outcome, QueryConn, Refresh, Stage, SystemClock};
use crate::registry::testing::decl;
use crate::registry::{FacetKind, FieldDef, Ns, Source};
use crate::text;
use crate::types::FieldType;
use crate::value::{FieldRow, best_value};
use rusqlite::Connection;
use serde_json::json;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

fn t_counts(q: &QueryConn) -> (i64, i64, i64) {
    let n = |sql: &str| -> i64 { q.conn().query_row(sql, [], |r| r.get(0)).unwrap() };
    (
        n("SELECT COUNT(*) FROM t_game"),
        n("SELECT COUNT(*) FROM t_link"),
        n("SELECT COUNT(*) FROM t_hidden"),
    )
}

fn lutris_writes(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "BEGIN IMMEDIATE;
         INSERT INTO games (id, name, runner, installed, platform) VALUES (3, 'New', 'wine', 1, 'Linux');
         INSERT INTO games_categories (game_id, category_id) VALUES (3, 2);
         INSERT INTO games_categories (game_id, category_id) VALUES (1, 2);
         COMMIT;",
    )
}

/// `rules_temp_tables_consistent_under_write` (5.4, D63): a second connection writes pga.db between two
/// copy statements (the hook pauses the copy). The tables are the old state or the new state, never a mix,
/// and the stamp read after the copy makes one more copy. Old state: 2 games, no link; new state: 3
/// games, 2 links, 2 hidden; a mix would be 2 games with the new links.
#[test]
fn rules_temp_tables_consistent_under_write() {
    // WAL: the writer commits during the copy; the copy's read transaction keeps the old snapshot
    let world = || {
        let mut fx = Fx::new(&[G::new(1, "One", "wine"), G::new(2, "Two", "wine")]);
        fx.category(2, ".hidden");
        fx.w.execute(
            "INSERT INTO game_identity (game_key, source, source_id, fingerprint, first_seen, last_seen) VALUES ('k3', 'lutris', '3', 'slug:n', 1, 1)",
            [],
        )
        .unwrap();
        fx.identity_gen += 1;
        fx
    };
    let fx = world();
    let _: String = fx
        .lutris
        .query_row("PRAGMA journal_mode = WAL", [], |r| r.get(0))
        .unwrap();
    let mut q = fx.q();
    let writer = Mutex::new(Some(Connection::open(&fx.pga).unwrap()));
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&seen);
    q.hook = Some(Box::new(move |s, conn| {
        if s == Stage::Pga(0) {
            // what the previous copy left: one whole state
            let n = |sql: &str| -> i64 { conn.query_row(sql, [], |r| r.get(0)).unwrap() };
            log.lock().unwrap().push((
                n("SELECT COUNT(*) FROM t_game"),
                n("SELECT COUNT(*) FROM t_link"),
                n("SELECT COUNT(*) FROM t_hidden"),
            ));
        }
        if s == Stage::Pga(1)
            && let Some(w) = writer.lock().unwrap().take()
        {
            lutris_writes(&w).map_err(|e| e.to_string())?;
        }
        Ok(())
    }));
    assert_eq!(q.refresh(fx.identity_gen).unwrap(), Refresh::Rebuilt);
    let states = seen.lock().unwrap().clone();
    assert_eq!(
        states,
        [(0, 0, 0), (2, 0, 0)],
        "the first copy is the old state, whole"
    );
    assert_eq!(
        t_counts(&q),
        (3, 2, 2),
        "the stamp after the copy made a second copy: the new state"
    );
    assert_eq!(q.stats().pga_builds, 2);

    // rollback journal (Lutris's mode): the writer cannot commit while the copy holds its read lock,
    // so it never lands between two statements; the next refresh copies the new state
    let fx3 = world();
    let mut q3 = fx3.q();
    let writer = Connection::open(&fx3.pga).unwrap();
    writer.busy_timeout(Duration::ZERO).unwrap();
    let (tx, rx) = mpsc::channel::<Connection>();
    let writer = Mutex::new(Some(writer));
    let busy = Arc::new(AtomicU64::new(0));
    let b = Arc::clone(&busy);
    q3.hook = Some(Box::new(move |s, _| {
        if s == Stage::Pga(1)
            && let Some(w) = writer.lock().unwrap().take()
        {
            if lutris_writes(&w).is_err() {
                b.fetch_add(1, Ordering::SeqCst);
            }
            tx.send(w).unwrap();
        }
        Ok(())
    }));
    q3.refresh(fx3.identity_gen).unwrap();
    assert_eq!(
        busy.load(Ordering::SeqCst),
        1,
        "the write could not commit during the copy"
    );
    assert_eq!(t_counts(&q3), (2, 0, 0), "the old state, whole");
    let w = rx.recv().unwrap();
    w.execute_batch("COMMIT").unwrap(); // the writer retries after the copy
    q3.hook = None;
    assert_eq!(q3.refresh(fx3.identity_gen).unwrap(), Refresh::Rebuilt);
    assert_eq!(t_counts(&q3), (3, 2, 2));
}

/// `rules_rebuild_failure_keeps_tables` (10.8, 5.4): a hook fails the third statement: the old tables
/// and the old result stay, the footer line is set with the failing statement, there is no retry until
/// the stamp changes.
#[test]
fn rules_rebuild_failure_keeps_tables() {
    let fx = Fx::new(&[G::new(1, "One", "wine"), G::new(2, "Two", "wine")]);
    fx.category(2, ".hidden");
    let mut q = fx.q();
    let r = fx.registry();
    assert_eq!(fx.list(&mut q, &r, r#"{"all":[]}"#), ["One", "Two"]);
    fx.link(Some(2), Some(2)); // Hide Two
    q.hook = Some(Box::new(|s, _| {
        if s == Stage::Pga(2) {
            Err("disk I/O error".into())
        } else {
            Ok(())
        }
    }));
    assert_eq!(q.refresh(1).unwrap(), Refresh::Failed);
    let err = q.last_error().unwrap().to_string();
    assert!(err.starts_with(text::REFRESH_FAILED), "{err}");
    assert!(
        err.contains("INSERT OR IGNORE INTO t_hidden") || err.contains("DELETE FROM t_hidden"),
        "{err}"
    );
    assert_eq!(
        t_counts(&q),
        (2, 0, 0),
        "the old tables, not half of the new ones"
    );
    let c = fx.compile_on(&q, &r, r#"{"all":[]}"#);
    let clock: Arc<dyn Clock> = Arc::new(SystemClock::new());
    let Outcome::Rows { keys, .. } = q.run(&c, &ListOpts::default(), &clock).unwrap() else {
        panic!()
    };
    assert_eq!(fx.names_of(&keys), ["One", "Two"], "the old result");
    let builds = q.stats().pga_builds;
    assert_eq!(
        q.refresh(1).unwrap(),
        Refresh::Failed,
        "no retry on the same stamp"
    );
    assert_eq!(q.stats().pga_builds, builds);
    q.hook = None;
    assert_eq!(
        q.refresh(1).unwrap(),
        Refresh::Failed,
        "still the same stamp"
    );
    fx.link(Some(1), Some(99)); // Lutris writes again: a new stamp
    assert_eq!(q.refresh(1).unwrap(), Refresh::Rebuilt);
    assert!(q.last_error().is_none());
    assert_eq!(fx.list(&mut q, &r, r#"{"all":[]}"#), ["One"]);
}

fn hltb() -> FieldDef {
    FieldDef {
        id: "meta.hltb_main".into(),
        label: "Main story".into(),
        ns: Ns::Meta,
        ty: FieldType::Duration,
        source: Source::FieldValue("meta.hltb_main".into()),
        ops: FieldType::Duration.default_ops(),
        facet: FacetKind::Range,
        sortable: true,
        groupable: true,
        known_empty: false,
        stale_gate: false,
        buckets: None,
        options: Vec::new(),
        since_api: (1, 2),
    }
}

fn rows_of(fx: &Fx, id: i64, field: &str) -> Vec<FieldRow> {
    let mut st = fx
        .w
        .prepare("SELECT source, v_text, v_num, override, as_of, fetched_at FROM field_value WHERE game_key = ?1 AND field = ?2")
        .unwrap();
    st.query_map(rusqlite::params![key(id), field], |r| {
        Ok(FieldRow {
            source: r.get(0)?,
            v_text: r.get(1)?,
            v_num: r.get(2)?,
            is_override: r.get::<_, i64>(3)? != 0,
            as_of: r.get(4)?,
            fetched_at: r.get(5)?,
        })
    })
    .unwrap()
    .map(Result::unwrap)
    .collect()
}

/// `rules_field_best_priority` (10.8): two sources; the high-priority older one wins in the rule and in
/// `best_value` (the Details page). The facet and group halves are step 2 (5.7).
#[test]
fn rules_field_best_priority() {
    let fx = Fx::new(&[G::new(1, "A", "wine")]);
    fx.ext.set_prio(&[("ext.high", 80), ("ext.low", 20)]);
    fx.field_value(
        1,
        "meta.hltb_main",
        "ext.high",
        None,
        Some(100.0),
        false,
        Some(10),
        10,
    );
    fx.field_value(
        1,
        "meta.hltb_main",
        "ext.low",
        None,
        Some(200.0),
        false,
        Some(99),
        99,
    );
    let mut q = fx.q();
    let r = fx.registry_with(vec![hltb()]);
    assert_eq!(
        fx.list(&mut q, &r, &one("meta.hltb_main", "eq", json!(100))),
        ["A"]
    );
    assert_eq!(
        fx.list(&mut q, &r, &one("meta.hltb_main", "eq", json!(200))),
        Vec::<String>::new()
    );
    let prio = fx.ext.prio.lock().unwrap().clone();
    assert_eq!(
        best_value(&rows_of(&fx, 1, "meta.hltb_main"), &prio)
            .unwrap()
            .v_num,
        Some(100.0)
    );
    // the facet and the group use the same winner
    let o = ListOpts::default();
    let f = fx.facets(&mut q, &r, r#"{"all":[]}"#, &["meta.hltb_main"], &o);
    let span = f[0].range.unwrap();
    assert_eq!((span.min, span.max), (100.0, 100.0));
    assert_eq!(
        fx.groups(&mut q, &r, r#"{"all":[]}"#, "meta.hltb_main", &o),
        gs(&[("0.03 h", &["A"])])
    );
}

/// `rules_field_best_override` (10.8): an override row wins over a higher priority and a newer value.
#[test]
fn rules_field_best_override() {
    let fx = Fx::new(&[G::new(1, "A", "wine")]);
    fx.ext.set_prio(&[("ext.high", 80)]);
    fx.field_value(
        1,
        "meta.hltb_main",
        "ext.high",
        None,
        Some(100.0),
        false,
        Some(50),
        50,
    );
    fx.field_value(
        1,
        "meta.hltb_main",
        "user",
        None,
        Some(300.0),
        true,
        Some(1),
        1,
    );
    let mut q = fx.q();
    let r = fx.registry_with(vec![hltb()]);
    assert_eq!(
        fx.list(&mut q, &r, &one("meta.hltb_main", "eq", json!(300))),
        ["A"]
    );
    let prio = fx.ext.prio.lock().unwrap().clone();
    assert_eq!(
        best_value(&rows_of(&fx, 1, "meta.hltb_main"), &prio)
            .unwrap()
            .source,
        "user"
    );
}

/// `rules_field_best_after_ext_disable` (5.4, TT-8): two extensions give `meta.hltb_main` different
/// values; the higher priority wins. Disable that extension (no `field_value` write): the rule matches the
/// other value at once and `best_value` agrees; enable it again: back. (The facet counts are step 2.)
#[test]
fn rules_field_best_after_ext_disable() {
    let fx = Fx::new(&[G::new(1, "A", "wine")]);
    fx.ext.set_prio(&[("ext.a", 80), ("ext.b", 20)]);
    fx.field_value(
        1,
        "meta.hltb_main",
        "ext.a",
        None,
        Some(100.0),
        false,
        None,
        1,
    );
    fx.field_value(
        1,
        "meta.hltb_main",
        "ext.b",
        None,
        Some(200.0),
        false,
        None,
        1,
    );
    let mut q = fx.q();
    let r = fx.registry_with(vec![hltb()]);
    let is =
        |q: &mut QueryConn, v: i64| fx.list(q, &r, &one("meta.hltb_main", "eq", json!(v))) == ["A"];
    let best = || {
        let prio = fx.ext.prio.lock().unwrap().clone();
        best_value(&rows_of(&fx, 1, "meta.hltb_main"), &prio)
            .unwrap()
            .v_num
    };
    assert!(is(&mut q, 100) && !is(&mut q, 200));
    assert_eq!(best(), Some(100.0));
    let epoch = fx.epoch("field");
    let o = ListOpts::default();
    let span = |q: &mut QueryConn| {
        let f = fx.facets(q, &r, r#"{"all":[]}"#, &["meta.hltb_main"], &o);
        f[0].range.map(|s| (s.min, s.max))
    };
    assert_eq!(span(&mut q), Some((100.0, 100.0)));
    fx.ext.set_prio(&[("ext.b", 20)]); // ext.a disabled: its rows stay, its priority goes
    assert!(is(&mut q, 200) && !is(&mut q, 100));
    assert_eq!(best(), Some(200.0));
    assert_eq!(
        span(&mut q),
        Some((200.0, 200.0)),
        "the facet follows at once"
    );
    fx.ext.set_prio(&[("ext.a", 80), ("ext.b", 20)]);
    assert!(is(&mut q, 100));
    assert_eq!(best(), Some(100.0));
    assert_eq!(span(&mut q), Some((100.0, 100.0)));
    assert_eq!(fx.epoch("field"), epoch, "no field_value write");
}

/// `rules_ext_value_over_200_unknown` (10.8, 5.4): an extension text of 201 characters is unknown for
/// rules (`is_null` lists it, `eq` and `contains` do not); 200 characters are known; an empty text is
/// unknown too (decision RU-9).
#[test]
fn rules_ext_value_over_200_unknown() {
    let fx = Fx::new(&[
        G::new(1, "Long", "wine"),
        G::new(2, "Fits", "wine"),
        G::new(3, "Empty", "wine"),
    ]);
    fx.ext
        .fields
        .lock()
        .unwrap()
        .push(decl("lco.fake", "x.lco.fake.note", "text", true));
    let long = "a".repeat(201);
    let fits = "a".repeat(200);
    fx.field_value(
        1,
        "x.lco.fake.note",
        "lco.fake",
        Some(&long),
        None,
        false,
        None,
        1,
    );
    fx.field_value(
        2,
        "x.lco.fake.note",
        "lco.fake",
        Some(&fits),
        None,
        false,
        None,
        1,
    );
    fx.field_value(
        3,
        "x.lco.fake.note",
        "lco.fake",
        Some(""),
        None,
        false,
        None,
        1,
    );
    let mut q = fx.q();
    let r = fx.registry();
    assert_eq!(
        fx.set(&mut q, &r, &one("x.lco.fake.note", "is_null", json!(null))),
        names(&["Empty", "Long"])
    );
    assert_eq!(
        fx.set(
            &mut q,
            &r,
            &one("x.lco.fake.note", "contains", json!("aaa"))
        ),
        names(&["Fits"])
    );
    assert_eq!(
        fx.set(&mut q, &r, &one("x.lco.fake.note", "eq", json!(fits))),
        names(&["Fits"])
    );
}

/// `rules_ext_field_*` (10.1): a fake extension's filterable `tier` field is an enum rule field over the
/// cached `field_value` rows: it answers with no extension process (offline, cache only); a game with no
/// row is unknown.
#[test]
fn rules_ext_field_cached_values_offline() {
    let fx = Fx::new(&[
        G::new(1, "Gold", "wine"),
        G::new(2, "Bronze", "wine"),
        G::new(3, "NoData", "wine"),
    ]);
    fx.ext
        .fields
        .lock()
        .unwrap()
        .push(decl("lco.fake", "x.lco.fake.tier", "tier", true));
    fx.field_value(
        1,
        "x.lco.fake.tier",
        "lco.fake",
        Some("gold"),
        None,
        false,
        None,
        1,
    );
    fx.field_value(
        2,
        "x.lco.fake.tier",
        "lco.fake",
        Some("bronze"),
        None,
        false,
        None,
        1,
    );
    let mut q = fx.q();
    let r = fx.registry();
    assert_eq!(
        fx.set(
            &mut q,
            &r,
            &one("x.lco.fake.tier", "in", json!(["gold", "platinum"]))
        ),
        names(&["Gold"])
    );
    assert_eq!(
        fx.set(&mut q, &r, &one("x.lco.fake.tier", "ne", json!("gold"))),
        names(&["Bronze"])
    );
    assert_eq!(
        fx.set(&mut q, &r, &one("x.lco.fake.tier", "is_null", json!(null))),
        names(&["NoData"])
    );
}

/// A clock that jumps 251 ms on the first look after the start.
struct JumpClock(AtomicU64);
impl Clock for JumpClock {
    fn now(&self) -> Duration {
        let n = self.0.fetch_add(1, Ordering::SeqCst);
        Duration::from_millis(if n == 0 { 0 } else { 251 })
    }
}

/// `rules_query_abort_250ms` (5.4 step 5, r28-TG-14): with a fake clock that jumps 251 ms on the first
/// progress call the query returns `TooSlow`; the connection is usable for the next query; the warning
/// text is "This rule is too slow"; with the clock under 250 ms the same rule returns its rows. The count,
/// the groups and the facets abort the same way; the cache key and the cached previous result are
/// unchanged; the rule's root row carries the warning (`view::mark_too_slow`).
#[test]
fn rules_query_abort_250ms() {
    let games: Vec<G> = (1..=60)
        .map(|i| G::new(i, &format!("Game {i}"), "wine"))
        .collect();
    let fx = Fx::new(&games);
    let mut q = fx.q();
    let r = fx.registry();
    let rule = one("core.name", "contains", json!("game"));
    let c = fx.compile_on(&q, &r, &rule);
    q.refresh(1).unwrap();
    let jump: Arc<dyn Clock> = Arc::new(JumpClock(AtomicU64::new(0)));
    assert_eq!(
        q.run(&c, &ListOpts::default(), &jump).unwrap(),
        Outcome::TooSlow
    );
    assert_eq!(text::TOO_SLOW, "This rule is too slow");
    let calm: Arc<dyn Clock> = Arc::new(SystemClock::new());
    let Outcome::Rows { keys, more } = q.run(&c, &ListOpts::default(), &calm).unwrap() else {
        panic!("the connection is usable after an abort")
    };
    assert_eq!((keys.len(), more), (60, false));
    let Outcome::Rows { keys, more } = q
        .run(
            &c,
            &ListOpts {
                limit: Some(10),
                ..ListOpts::default()
            },
            &calm,
        )
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(
        (keys.len(), more),
        (10, true),
        "limit_n keeps 10 and says there is more"
    );
    assert_eq!(
        fx.names_of(&keys)[..3],
        ["Game 1", "Game 2", "Game 3"],
        "natural order (LCO_NAT)"
    );
    // the caller's half: the previous result list and its cache key stay; every query of the view
    // answers TooSlow the same way; the rule's root row warns
    let opts = ListOpts::default();
    let mut cache = crate::cache::ResultCache::new();
    let Outcome::Rows { keys: before, .. } = q.run(&c, &opts, &calm).unwrap() else {
        panic!()
    };
    let k1 = q.cache_key(&c, &opts, 0).unwrap();
    cache.put(k1.clone(), before.clone());
    let jump = || -> Arc<dyn Clock> { Arc::new(JumpClock(AtomicU64::new(0))) };
    assert_eq!(q.run(&c, &opts, &jump()).unwrap(), Outcome::TooSlow);
    assert_eq!(
        q.count(&c, &opts, &jump()).unwrap(),
        crate::conn::Timed::TooSlow
    );
    assert_eq!(
        q.groups(&c, "core.runner", &r, fx.ext.as_ref(), &opts, &jump())
            .unwrap(),
        crate::conn::Timed::TooSlow
    );
    assert_eq!(
        q.facets(
            &rule,
            &["core.runner"],
            None,
            &r,
            fx.ext.as_ref(),
            fx.now,
            &opts,
            &jump()
        )
        .unwrap(),
        crate::conn::Timed::TooSlow
    );
    let k2 = q.cache_key(&c, &opts, 0).unwrap();
    assert_eq!(k2, k1, "an abort changes no part of the key");
    assert_eq!(cache.get(&k2), Some(before), "the previous result stays");
    assert_eq!(cache.len(), 1);
    let names = crate::ids::Names::load(q.conn()).unwrap();
    let mut v = crate::view::view(&rule, &c, &r, &names, 0, &|_| None);
    assert_eq!(v.nodes[0].warning, None);
    crate::view::mark_too_slow(&mut v);
    assert_eq!(v.nodes[0].warning, Some(text::TOO_SLOW));
}

/// `rules_identity_epoch_bumps_on_wrote` (5.4, F02), the half in `lco-rules`: the identity epoch alone
/// rebuilds `t_game` and `t_link`. A scan that minted a key (a pga game that had no identity) and retired
/// another writes only state.db, so the pga stamp is the same: with the old `identity_gen` the tables are
/// kept (a state write never invalidates a table), with the bumped one they are copied again and the
/// lists follow. (The bump itself, "after every identity scan that wrote", is `lco-library`'s: the
/// scan's `wrote: bool` is wired in step 2 or by the data row; decision RU-11.)
#[test]
fn rules_identity_epoch_bumps_on_wrote() {
    let mut fresh = G::new(2, "Fresh", "wine");
    fresh.identity = false;
    let mut fx = Fx::new(&[
        G::new(1, "Kept", "wine"),
        G::new(3, "Retired", "wine"),
        fresh,
    ]);
    let r = fx.registry();
    let mut q = fx.q();
    let every = r#"{"all":[]}"#;
    assert_eq!(fx.list(&mut q, &r, every), names(&["Kept", "Retired"]));
    let builds = q.stats().pga_builds;
    // the scan: mint a key for game 2, retire game 3 (state.db only)
    fx.w.execute(
        "INSERT INTO game_identity (game_key, source, source_id, fingerprint, slug, name, first_seen, last_seen,
            state, cats_stale) VALUES (?1, 'lutris', '2', 'slug:slug-2', 'slug-2', 'Fresh', 2, 2, 'active', 0)",
        [key(2)],
    )
    .unwrap();
    fx.w.execute(
        "UPDATE game_identity SET state = 'retired' WHERE game_key = ?1",
        [key(3)],
    )
    .unwrap();
    assert_eq!(q.refresh(fx.identity_gen).unwrap(), Refresh::Fresh);
    assert_eq!(fx.list(&mut q, &r, every), names(&["Kept", "Retired"]));
    assert_eq!(q.stats().pga_builds, builds, "no copy without the bump");
    fx.identity_gen += 1; // the scan returned wrote = true
    assert_eq!(q.refresh(fx.identity_gen).unwrap(), Refresh::Rebuilt);
    assert_eq!(q.stats().pga_builds, builds + 1);
    assert_eq!(fx.list(&mut q, &r, every), names(&["Fresh", "Kept"]));
    assert_eq!(q.refresh(fx.identity_gen).unwrap(), Refresh::Fresh);
}

/// The result cache (9): the key moves with each of its parts (a state.db commit, the extension host's
/// priority generation, the pga stamp) and stays for a repeat; the LRU keeps the newest 16.
#[test]
fn cache_key_moves_with_its_parts() {
    let fx = Fx::new(&[G::new(1, "A", "wine"), G::new(2, "B", "wine")]);
    let mut q = fx.q();
    let r = fx.registry();
    let opts = ListOpts::default();
    let rule = r#"{"all":[]}"#;
    let c = q
        .prepare(rule, &r, fx.ext.as_ref(), 1, fx.now, &opts)
        .unwrap();
    let k = q.cache_key(&c, &opts, 0).unwrap();
    assert_eq!(
        q.cache_key(&c, &opts, 0).unwrap(),
        k,
        "a repeat: the same key"
    );
    assert_ne!(q.cache_key(&c, &opts, 1).unwrap(), k, "ext_prio_gen");
    fx.tag("Co-op"); // a commit on another connection of state.db
    let after_tag = q.cache_key(&c, &opts, 0).unwrap();
    assert_ne!(after_tag, k, "the state epoch (data_version)");
    fx.favourite(1); // a Lutris write
    q.refresh(1).unwrap();
    let plain = q.cache_key(&c, &opts, 0).unwrap();
    assert_ne!(plain, after_tag, "the pga stamp");
    // the search (r28-RQ-5, verification 1): the keys the matcher accepted are part of the key, as a set
    q.set_search(&[key(1)]).unwrap();
    let s1 = q.cache_key(&c, &opts, 0).unwrap();
    q.set_search(&[key(2)]).unwrap();
    let s2 = q.cache_key(&c, &opts, 0).unwrap();
    assert_ne!(s1, s2, "two searches that accept other games");
    assert_ne!(s1, plain, "a search and none");
    q.set_search(&[key(2), key(1), key(1)]).unwrap();
    let s21 = q.cache_key(&c, &opts, 0).unwrap();
    q.set_search(&[key(1), key(2)]).unwrap();
    assert_eq!(
        q.cache_key(&c, &opts, 0).unwrap(),
        s21,
        "the same games in another order"
    );
    q.set_search(&[]).unwrap();
    assert_ne!(
        q.cache_key(&c, &opts, 0).unwrap(),
        plain,
        "a search that accepts nothing lists nothing"
    );
    q.clear_search().unwrap();
    assert_eq!(
        q.cache_key(&c, &opts, 0).unwrap(),
        plain,
        "the search ended"
    );
    // the group-by field (verification 1): one cache of groups for several fields
    let by = |f: &str| q.cache_key(&c, &opts, 0).unwrap().with_part(f);
    assert_ne!(
        by("core.runner"),
        by("core.platform"),
        "two group-by fields"
    );
    assert_ne!(by("core.runner"), plain, "the groups and the list");
    assert_eq!(by("core.runner"), by("core.runner"), "a repeat");
    // the LRU: 17 entries keep the newest 16; a hit makes an entry the newest
    let mut cache = crate::cache::ResultCache::new();
    let keys: Vec<crate::cache::CacheKey> = (0..17u64)
        .map(|g| q.cache_key(&c, &opts, 100 + g).unwrap())
        .collect();
    for (i, key) in keys.iter().take(16).enumerate() {
        cache.put(key.clone(), i);
    }
    assert_eq!(
        cache.get(&keys[0]),
        Some(0),
        "a hit: entry 0 is now the newest"
    );
    cache.put(keys[16].clone(), 16);
    assert_eq!(cache.len(), crate::cache::CACHE_ENTRIES);
    assert_eq!(cache.get(&keys[1]), None, "the least recent went");
    assert_eq!(cache.get(&keys[0]), Some(0));
    assert_eq!(cache.get(&keys[16]), Some(16));

    // the lazy tables (verification 2, p4-rules-v2-defects-2): a state.db commit that lands after `prepare`
    // built `t_play` or the field tables and before `cache_key` must not leave the list of the old table
    // under the key that the next request, which rebuilds the table, computes
    let fx = Fx::new(&[
        G::new(1, "A", "wine").play(1.0, Some(NOW - 100)),
        G::new(2, "B", "wine").play(5.0, Some(NOW - 100)),
    ]);
    fx.ext.set_prio(&[("ext.high", 80)]);
    fx.field_value(
        2,
        "meta.hltb_main",
        "ext.high",
        None,
        Some(50.0),
        false,
        Some(1),
        1,
    );
    let r = fx.registry_with(vec![hltb()]);
    let mut q = fx.q();
    let request = |q: &mut QueryConn, rule: &str, opts: &ListOpts, between: &dyn Fn()| {
        let c = q
            .prepare(rule, &r, fx.ext.as_ref(), fx.identity_gen, fx.now, opts)
            .unwrap();
        between();
        let k = q.cache_key(&c, opts, 0).unwrap();
        let Outcome::Rows { keys, .. } = q.run(&c, opts, &clock()).unwrap() else {
            panic!("too slow")
        };
        (k, fx.names_of(&keys))
    };
    let play_rule = one("play.total_seconds", "ge", json!(3 * 3600));
    let field_rule = one("meta.hltb_main", "ge", json!(10));
    let by_playtime = ListOpts {
        sort: Some(crate::sort::Sort::new("play.total_seconds", true).resolve(&r)),
        ..ListOpts::default()
    };
    let fxr = &fx;
    let a_played = |h: i64| move || fxr.play_external(1, h * 3600, Some(NOW - 10), "lutris");
    let a_fetched = || {
        fx.field_value(
            1,
            "meta.hltb_main",
            "ext.high",
            None,
            Some(20.0),
            false,
            Some(2),
            2,
        )
    };
    let (played_10, played_2) = (a_played(10), a_played(2));
    // A at 10 h after the first case, so the sort case's old order is A, B and the new one B, A
    /// (rule, options, the write between `prepare` and `cache_key`, the list before it, the table)
    type Case<'a> = (&'a str, &'a ListOpts, &'a dyn Fn(), [&'a str; 2], &'a str);
    let cases: [Case; 3] = [
        (&play_rule, &opts, &played_10, ["B", ""], "t_play"),
        (&field_rule, &opts, &a_fetched, ["B", ""], "t_field_best"),
        (
            r#"{"all":[]}"#,
            &by_playtime,
            &played_2,
            ["A", "B"],
            "t_play for the sort",
        ),
    ];
    for (rule, o, write, old, table) in cases {
        let mut cache = crate::cache::ResultCache::new();
        let (k1, first) = request(&mut q, rule, o, write);
        let old: Vec<&str> = old.into_iter().filter(|s| !s.is_empty()).collect();
        assert_eq!(
            first, old,
            "{table}: the run read the table built before the write"
        );
        cache.put(k1.clone(), first.clone());
        let (k2, fresh) = request(&mut q, rule, o, &|| {});
        assert_ne!(fresh, first, "{table}: rebuilt");
        assert_ne!(k2, k1, "{table}: the rebuilt table gives another key");
        assert_eq!(cache.get(&k2), None, "{table}: no stale hit");
        let (k3, _) = request(&mut q, rule, o, &|| {});
        assert_eq!(k3, k2, "{table}: a repeat with no write: the same key");
    }
}

/// The POSIX locks this process holds on `path`, from `/proc/locks` (pid and inode): how many
/// different ones. The kernel gives that file in pieces, so while other processes take and drop
/// locks a read can miss an entry or give one twice. Counted are the different entries of 20 reads:
/// that is what the process holds, because nothing changes its locks on `path` between them.
fn process_locks_on(path: &std::path::Path) -> usize {
    use std::os::unix::fs::MetadataExt;
    let ino = std::fs::metadata(path).unwrap().ino().to_string();
    let pid = std::process::id().to_string();
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..20 {
        for l in std::fs::read_to_string("/proc/locks").unwrap().lines() {
            let f: Vec<&str> = l.split_whitespace().collect();
            // "<n>: [->] POSIX ADVISORY WRITE <pid> <maj>:<min>:<inode> <start> <end>"
            let Some(i) = f.iter().position(|x| x.matches(':').count() == 2) else {
                continue;
            };
            if i > 1 && f[i - 1] == pid && f[i].rsplit(':').next() == Some(ino.as_str()) {
                seen.insert(format!("{} {}", f[i - 2], f[i + 1..].join(" ")));
            }
        }
    }
    seen.len()
}

/// Verification 1 (p4-rules-v1-defects-1): reading the pga stamp never opens and closes a file handle of
/// its own on pga.db. On Linux closing any handle on a file drops every POSIX lock the process holds on
/// it, so the console's own pga writer (Hide, Favourite, categories) would lose its write lock while it
/// thinks it holds it, and Lutris could write at the same time. A write transaction held by another
/// connection of this process keeps its locks across `pga_stamp` and `refresh`.
#[test]
fn pga_stamp_keeps_the_process_locks() {
    let fx = Fx::new(&[G::new(1, "A", "wine")]);
    let mut q = fx.q();
    let writer = Connection::open(&fx.pga).unwrap();
    writer
        .execute_batch("BEGIN IMMEDIATE; INSERT INTO categories (name) VALUES ('x');")
        .unwrap();
    let held = process_locks_on(&fx.pga);
    assert!(held > 0, "the writer holds a lock on pga.db");
    q.pga_stamp().unwrap();
    assert_eq!(process_locks_on(&fx.pga), held, "after pga_stamp");
    q.refresh(fx.identity_gen).unwrap();
    assert_eq!(process_locks_on(&fx.pga), held, "after refresh");
    let before = std::fs::metadata(&fx.pga).unwrap();
    writer.execute_batch("COMMIT").unwrap();
    assert_eq!(process_locks_on(&fx.pga), 0, "the commit released them");
    // the stamp still sees a commit that left the size and the mtime as they were: through
    // PRAGMA pga.data_version, which moves when SQLite finds a new file change counter
    let f = std::fs::File::options().write(true).open(&fx.pga).unwrap();
    f.set_modified(before.modified().unwrap()).unwrap();
    drop(f);
    let after = std::fs::metadata(&fx.pga).unwrap();
    assert_eq!(
        (after.len(), after.modified().unwrap()),
        (before.len(), before.modified().unwrap())
    );
    assert_eq!(q.refresh(fx.identity_gen).unwrap(), Refresh::Rebuilt);
}

/// `field_write_rejects_text_in_number` (10.8, 5.4), the rules half. The refusal at write time is
/// lco-ext's (`typed::field_row` in the host's `store_answer`: a text for a `number` field is not
/// stored). A text that still reaches a number field (a row written before that check, or by another
/// writer: `v_num` holding the text `abc`, or a `v_text` with no `v_num`) is unknown in `t_field_best`:
/// `gt 5` does not list it and `is_null` does. Without the `typeof` check of the build, SQLite would
/// find `'abc' > 5` true (a text sorts after every number).
#[test]
fn field_write_rejects_text_in_number() {
    use rusqlite::types::Value;
    let fx = Fx::new(&[
        G::new(1, "Text In Num", "wine"),
        G::new(2, "Text Only", "wine"),
        G::new(3, "Seven", "wine"),
        G::new(4, "Three", "wine"),
    ]);
    fx.ext
        .fields
        .lock()
        .unwrap()
        .push(decl("lco.fake", "x.lco.fake.score", "number", true));
    let raw = |id: i64, text: Option<&str>, num: Value| {
        fx.w.execute(
            "INSERT INTO field_value (game_key, field, source, v_text, v_num, override, fetched_at, as_of)
             VALUES (?1, 'x.lco.fake.score', 'lco.fake', ?2, ?3, 0, 1, NULL)",
            rusqlite::params![key(id), text, num],
        )
        .unwrap();
    };
    raw(1, None, Value::Text("abc".into()));
    raw(2, Some("abc"), Value::Null);
    raw(3, None, Value::Real(7.0));
    raw(4, None, Value::Real(3.0));
    let stored: String =
        fx.w.query_row(
            "SELECT typeof(v_num) FROM field_value WHERE game_key = ?1",
            [key(1)],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        stored, "text",
        "REAL affinity keeps a text that is no number"
    );
    let mut q = fx.q();
    let r = fx.registry();
    let score = "x.lco.fake.score";
    assert_eq!(
        fx.set(&mut q, &r, &one(score, "gt", json!(5))),
        names(&["Seven"])
    );
    assert_eq!(
        fx.set(&mut q, &r, &one(score, "is_null", json!(null))),
        names(&["Text In Num", "Text Only"])
    );
    assert_eq!(
        fx.set(&mut q, &r, &one(score, "lt", json!(5))),
        names(&["Three"])
    );
    let best: Option<f64> = q
        .conn()
        .query_row(
            "SELECT v_num FROM t_field_best WHERE game_key = ?1 AND field = ?2",
            [key(1), score.to_string()],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(best, None, "unknown in t_field_best");
}
