//! Local dates (5.2) and play (5.5, the lazy `t_play` of 5.4).

use super::fixture::*;
use crate::compile::{CompileCtx, compile};
use crate::conn::{Clock, Outcome, QueryConn, SystemClock};
use crate::dates::Zone;
use crate::ids::Ids;
use crate::text;
use serde_json::json;
use std::sync::{Arc, Mutex, mpsc};

fn at(zone: &Zone, day: &str, h: i64, m: i64, s: i64) -> i64 {
    zone.period(day).unwrap().0 + h * 3600 + m * 60 + s
}

/// `rules_dates_local_zone` (5.2): with the zone at UTC+3 and at a daylight-saving zone, `eq 2026-11-21`
/// covers local midnight to local midnight; a game played at 01:00 local counts as today; `eq`, `lt`,
/// `le`, `gt`, `ge`, `between` with `YYYY`, `YYYY-MM`, `YYYY-MM-DD` on a stored partial date follow the
/// table of 5.2.
#[test]
fn rules_dates_local_zone() {
    // the UTC offset of each zone on 2026-11-21 (Berlin is on winter time, UTC+1); the instants are
    // computed here, not by the zone code under test
    for (zone, off) in [
        (Zone::fixed_hours(3), 3),
        (Zone::named("Europe/Berlin").unwrap(), 1),
    ] {
        // local time `h:m:s` on 2026-11-21 plus `day` days; 2026-11-21T00:00Z is 1795219200
        let local = |day: i64, h: i64, m: i64, s: i64| {
            1_795_219_200 + day * 86_400 + h * 3600 + m * 60 + s - off * 3600
        };
        assert_eq!(
            zone.period("2026-11-21"),
            Some((local(0, 0, 0, 0), local(1, 0, 0, 0)))
        );
        let mut fx = Fx::with_zone(&[], zone.clone());
        fx.now = local(0, 12, 0, 0);
        let early = local(0, 1, 0, 0);
        let late_before = local(-1, 23, 59, 59);
        let mut g1 = G::new(1, "Early", "wine").play(1.0, Some(early));
        g1.installed_at = Some(early);
        let mut g2 = G::new(2, "LateBefore", "wine").play(1.0, Some(late_before));
        g2.installed_at = Some(late_before);
        let mut g3 = G::new(3, "Midnight", "wine").play(1.0, Some(local(0, 0, 0, 0)));
        g3.installed_at = Some(local(1, 0, 0, 0) - 1);
        for g in [&g1, &g2, &g3] {
            fx.add_game(g);
            fx.play_external(g.id, 3600, g.lastplayed, "lutris");
        }
        let mut q = fx.q();
        let r = fx.registry();
        for field in ["play.last_played", "core.installed_at"] {
            assert_eq!(
                fx.set(&mut q, &r, &one(field, "eq", json!("2026-11-21"))),
                names(&["Early", "Midnight"]),
                "{field} in {zone:?}"
            );
            assert_eq!(
                fx.set(&mut q, &r, &one(field, "lt", json!("2026-11-21"))),
                names(&["LateBefore"]),
                "{field}"
            );
        }
        assert_eq!(
            fx.set(
                &mut q,
                &r,
                &one("play.last_played", "age_lt", json!({"days": 0}))
            ),
            names(&["Early", "Midnight"]),
            "played at 01:00 local is today"
        );

        // the date table on stored partial dates (a custom date field)
        let d = fx.custom_def("released", "date", &[]);
        let stored = ["2026", "2026-11", "2026-11-21", "2025-12-31", "soon"];
        for (i, s) in stored.iter().enumerate() {
            let id = 10 + i as i64;
            fx.add_game(&G::new(id, s, "wine"));
            fx.custom_text(id, d, s);
        }
        let mut q = fx.q();
        let r = fx.registry();
        // (op, value, the stored values that match)
        let table: &[(&str, serde_json::Value, &[&str])] = &[
            ("eq", json!("2026"), &["2026", "2026-11", "2026-11-21"]),
            ("eq", json!("2026-11"), &["2026-11", "2026-11-21"]),
            ("eq", json!("2026-11-21"), &["2026-11-21"]),
            ("ne", json!("2026-11"), &["2026", "2025-12-31"]),
            ("lt", json!("2026"), &["2025-12-31"]),
            (
                "lt",
                json!("2026-12"),
                &["2026-11", "2026-11-21", "2025-12-31"],
            ),
            ("lt", json!("2026-11-30"), &["2026-11-21", "2025-12-31"]),
            (
                "le",
                json!("2026-11-01"),
                &["2026", "2026-11", "2025-12-31"],
            ),
            ("le", json!("2025"), &["2025-12-31"]),
            ("gt", json!("2026-10"), &["2026-11", "2026-11-21"]),
            ("gt", json!("2026-11-01"), &["2026-11-21"]),
            ("gt", json!("2025-12"), &["2026", "2026-11", "2026-11-21"]),
            ("ge", json!("2026-11-30"), &["2026", "2026-11"]),
            ("ge", json!("2027"), &[]),
            (
                "between",
                json!(["2026-10", "2026"]),
                &["2026-11", "2026-11-21"],
            ),
            (
                "between",
                json!(["2025", "2026-11"]),
                &["2026-11", "2026-11-21", "2025-12-31"],
            ),
            (
                "is_null",
                serde_json::Value::Null,
                &["Early", "LateBefore", "Midnight", "soon"],
            ),
        ];
        for (op, value, want) in table {
            assert_eq!(
                fx.set(&mut q, &r, &one("custom.released", op, value.clone())),
                names(want),
                "{op} {value} in {zone:?}"
            );
        }
    }
}

/// `rules_age_day_bucket` (5.2, 9): an `age_gt` result changes when the local day changes and not
/// before; the cache key carries the local day for such a rule only.
#[test]
fn rules_age_day_bucket() {
    let zone = Zone::fixed_hours(3);
    let played = at(&zone, "2026-11-20", 12, 0, 0);
    let mut fx = Fx::with_zone(
        &[G::new(1, "Yesterday", "wine").play(1.0, Some(played))],
        zone.clone(),
    );
    let mut q = fx.q();
    let r = fx.registry();
    let rule = one("play.last_played", "age_gt", json!({"days": 1}));
    let mut seen = Vec::new();
    let mut cache_keys = Vec::new();
    for now in [
        at(&zone, "2026-11-21", 10, 0, 0),
        at(&zone, "2026-11-21", 23, 59, 59),
        at(&zone, "2026-11-22", 0, 0, 0),
    ] {
        fx.now = now;
        let c = fx.compile_on(&q, &r, &rule);
        let list = fx.list(&mut q, &r, &rule);
        let ck = q
            .cache_key(&c, &crate::conn::ListOpts::default(), 0)
            .unwrap();
        seen.push((c.day_key.clone(), c.params.clone(), list));
        cache_keys.push(ck);
    }
    assert_eq!(cache_keys[0], cache_keys[1], "the same day: one cache key");
    assert_ne!(cache_keys[1], cache_keys[2], "a new local day: a new key");
    assert_eq!(seen[0].0.as_deref(), Some("2026-11-21"));
    assert_eq!(
        seen[0], seen[1],
        "same local day: same key, same bound, same result"
    );
    assert_eq!(seen[2].0.as_deref(), Some("2026-11-22"));
    assert_ne!(seen[1].1, seen[2].1);
    assert!(seen[1].2.is_empty());
    assert_eq!(seen[2].2, ["Yesterday"], "changes at local midnight");
    let plain = fx.compile_on(&q, &r, &one("play.played", "eq", json!(true)));
    assert_eq!(plain.day_key, None);
    let opts = crate::conn::ListOpts::default();
    let k1 = q.cache_key(&plain, &opts, 0).unwrap();
    fx.now += 86_400 * 3;
    let plain = fx.compile_on(&q, &r, &one("play.played", "eq", json!(true)));
    assert_eq!(
        q.cache_key(&plain, &opts, 0).unwrap(),
        k1,
        "a rule without age_* keeps its key over days"
    );
}

/// `rules_age_boundary_dst` (10.8): in a daylight-saving zone, a game played at exactly local midnight
/// 30 calendar days ago and one a second before: one is older and the other newer, none in both or
/// neither.
#[test]
fn rules_age_boundary_dst() {
    let zone = Zone::named("Europe/Berlin").unwrap();
    let now = at(&zone, "2026-11-10", 12, 0, 0); // CET; 30 days before is 2026-10-11, CEST
    let b = zone.period("2026-10-11").unwrap().0;
    assert_ne!(
        b,
        zone.period("2026-11-10").unwrap().0 - 30 * 86_400,
        "the DST change is crossed"
    );
    let mut fx = Fx::with_zone(
        &[
            G::new(1, "AtMidnight", "wine").play(1.0, Some(b)),
            G::new(2, "SecondBefore", "wine").play(1.0, Some(b - 1)),
        ],
        zone,
    );
    fx.now = now;
    let mut q = fx.q();
    let r = fx.registry();
    let older = fx.set(
        &mut q,
        &r,
        &one("play.last_played", "age_gt", json!({"days": 30})),
    );
    let newer = fx.set(
        &mut q,
        &r,
        &one("play.last_played", "age_lt", json!({"days": 30})),
    );
    assert_eq!(older, names(&["SecondBefore"]));
    assert_eq!(newer, names(&["AtMidnight"]));
}

/// The play fixture of 10.1 `rules_play_*`: a wine game with a zero record, a wine game with 2.5 h and a
/// last-played date, a Steam game with a Lutris last-played date, a Steam game with nothing.
fn play_fx() -> Fx {
    Fx::new(&[
        G::new(1, "WineZero", "wine").play(0.0, None),
        G::new(2, "WinePlayed", "wine").play(2.5, Some(NOW - 86_400)),
        G::new(3, "SteamDated", "steam")
            .service("steam")
            .play(12.0, Some(NOW - 10 * 86_400)),
        G::new(4, "SteamNothing", "steam").service("steam"),
    ])
}

fn t_play(q: &QueryConn, k: &str) -> (Option<f64>, Option<i64>, Option<i64>, Option<i64>) {
    q.conn()
        .query_row(
            "SELECT total_seconds, last_played, sessions, played FROM t_play WHERE game_key = ?1",
            [k],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .unwrap()
}

fn built(fx: &Fx) -> QueryConn {
    let mut q = fx.q();
    q.refresh(fx.identity_gen).unwrap();
    q.ensure(
        crate::compile::Needs {
            play: true,
            field: false,
        },
        &fx.registry(),
        fx.ext.as_ref(),
    )
    .unwrap();
    q
}

/// `rules_play_steam_masked` (`rules_play_*`, 5.5): total unknown, 9000, unknown, unknown; played 0, 1,
/// unknown, unknown. Each row agrees with `lco_base::play_total_unknown` and `masked_for_steam` on the
/// same game (the row builder's predicate, D76).
#[test]
fn rules_play_steam_masked() {
    let mut fx = play_fx();
    // more Steam cases: only a console session, a `steam` row, an uninstalled copy with a blank runner
    fx.add_game(&G::new(5, "SteamSession", "steam").service("steam"));
    fx.session(5, NOW - 3600, 1800);
    fx.add_game(&G::new(6, "SteamSourced", "steam").service("steam"));
    fx.play_external(6, 50_000, Some(NOW - 400 * 86_400), "steam");
    let q = built(&fx);
    let want = [
        (1, (None, None, 0)),
        (2, (Some(9000.0), Some(NOW - 86_400), 1)),
        (3, (None, None, -1)),
        (4, (None, None, -1)),
        (5, (None, None, -1)),
        (6, (Some(50_000.0), Some(NOW - 400 * 86_400), 1)),
    ];
    for (id, (total, last, played)) in want {
        let (t, l, _, p) = t_play(&q, &key(id));
        assert_eq!(
            (t, l, p),
            (total, last, if played < 0 { None } else { Some(played) }),
            "game {id}"
        );
    }
    // one predicate: t_play agrees with lco-base on every fixture game
    let mut st = fx
        .lutris
        .prepare("SELECT id, COALESCE(runner,''), COALESCE(NULLIF(service,''),'lutris'), COALESCE(playtime,0), lastplayed FROM games")
        .unwrap();
    let games: Vec<(i64, String, String, f64, Option<i64>)> = st
        .query_map([], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert_eq!(games.len(), 6);
    for (id, runner, store, hours, last) in games {
        let k = key(id);
        let source: Option<String> =
            fx.w.query_row("SELECT source FROM play WHERE game_key = ?1", [&k], |r| {
                r.get(0)
            })
            .unwrap();
        let (t, _, _, p) = t_play(&q, &k);
        assert_eq!(
            t.is_none(),
            lco_base::play_total_unknown(&runner, &store, source.as_deref(), hours, last),
            "{k}"
        );
        assert_eq!(
            p.is_none(),
            lco_base::masked_for_steam(&runner, &store, source.as_deref()),
            "{k}"
        );
    }
}

/// `rules_play_lutris_time_once` (5.5, `core_playtime_unit`'s twin here): the game with 2.5 h has 9000
/// seconds through h3's baseline, not 18000.
#[test]
fn rules_play_lutris_time_once() {
    let fx = play_fx();
    let q = built(&fx);
    assert_eq!(t_play(&q, &key(2)).0, Some(9000.0));
    let total: i64 =
        fx.w.query_row(
            "SELECT total_seconds FROM play WHERE game_key = 'k2'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(total, 9000);
}

/// `rules_play_recipes` (5.5): each of the three recipes returns exactly the stated games. A Steam game
/// with an old Lutris start and no Steam time and a Steam game with only a console session are in none of
/// them; a Steam game with a `steam` row is placed by its Steam numbers.
#[test]
fn rules_play_recipes() {
    let mut fx = Fx::new(&[
        G::new(1, "Never", "linux").play(0.0, None),
        G::new(2, "HalfHour", "wine").play(0.5, Some(NOW - 200 * 86_400)),
        G::new(3, "FiveHours", "wine").play(5.0, Some(NOW - 86_400)),
        G::new(4, "SteamOld", "steam")
            .service("steam")
            .play(40.0, Some(NOW - 900 * 86_400)),
        G::new(5, "SteamSession", "steam").service("steam"),
    ]);
    fx.session(5, NOW - 3600, 600);
    fx.add_game(&G::new(6, "SteamOwn", "steam").service("steam"));
    fx.play_external(6, 1200, Some(NOW - 300 * 86_400), "steam");
    let mut q = fx.q();
    let r = fx.registry();
    let never = one("play.played", "eq", json!(false));
    assert_eq!(fx.set(&mut q, &r, &never), names(&["Never"]));
    let not_in_90 = json!({"v": 1, "any": [
        leaf("play.last_played", "age_gt", json!({"days": 90})),
        leaf("play.played", "eq", json!(false))]})
    .to_string();
    assert_eq!(
        fx.set(&mut q, &r, &not_in_90),
        names(&["HalfHour", "Never", "SteamOwn"])
    );
    let under_hour = json!({"v": 1, "any": [
        leaf("play.total_seconds", "lt", json!(3600)),
        leaf("play.played", "eq", json!(false))]})
    .to_string();
    assert_eq!(
        fx.set(&mut q, &r, &under_hour),
        names(&["HalfHour", "Never", "SteamOwn"])
    );
    // none [last_played age_lt N] alone leaves out the never-played game (its date is unknown)
    let alone =
        json!({"none": [leaf("play.last_played", "age_lt", json!({"days": 90}))]}).to_string();
    assert_eq!(fx.set(&mut q, &r, &alone), names(&["HalfHour", "SteamOwn"]));
}

/// `rules_play_sessions_unknown` (F4): a game with no console session has `t_play.sessions` NULL, so
/// `eq 0` and `lt 1` do not list it and `is_null` does; a game with one session has 1. (Its group-by half
/// is step 2.)
#[test]
fn rules_play_sessions_unknown() {
    let fx = Fx::new(&[
        G::new(1, "NoSession", "wine"),
        G::new(2, "OneSession", "wine"),
    ]);
    fx.session(2, NOW - 7200, 600);
    let mut q = fx.q();
    let r = fx.registry();
    assert_eq!(
        fx.set(&mut q, &r, &one("play.sessions", "eq", json!(0))),
        Vec::<String>::new()
    );
    assert_eq!(
        fx.set(&mut q, &r, &one("play.sessions", "lt", json!(1))),
        Vec::<String>::new()
    );
    assert_eq!(
        fx.set(&mut q, &r, &one("play.sessions", "is_null", json!(null))),
        names(&["NoSession"])
    );
    assert_eq!(
        fx.set(&mut q, &r, &one("play.sessions", "eq", json!(1))),
        names(&["OneSession"])
    );
    assert_eq!(t_play(&q, &key(1)).2, None);
    // group-by: no session is "No value", one session is in bucket 1
    assert_eq!(
        fx.groups(
            &mut q,
            &r,
            r#"{"all":[]}"#,
            "play.sessions",
            &crate::conn::ListOpts::default()
        ),
        gs(&[
            ("1", &["OneSession"]),
            (crate::query::NO_VALUE, &["NoSession"])
        ])
    );
}

/// `rules_play_steam_uninstalled` (r28-RQ-1): a game with `service = 'steam'`, `runner = ''`,
/// `installed = 0` is a Steam game: `t_play.played` is NULL, each recipe is unknown for it, and the hint
/// count N includes it.
#[test]
fn rules_play_steam_uninstalled() {
    let fx = Fx::new(&[
        G::new(1, "GoneSteam", "steam")
            .service("steam")
            .uninstalled()
            .play(30.0, Some(NOW - 5 * 86_400)),
        G::new(2, "Wine", "wine").play(0.0, None),
    ]);
    let mut q = built(&fx);
    assert_eq!(t_play(&q, &key(1)), (None, None, None, None));
    let r = fx.registry();
    for rule in [
        one("play.played", "eq", json!(false)),
        json!({"any": [leaf("play.last_played", "age_gt", json!({"days": 1})), leaf("play.played", "eq", json!(false))]}).to_string(),
        json!({"any": [leaf("play.total_seconds", "lt", json!(3600)), leaf("play.played", "eq", json!(false))]}).to_string(),
    ] {
        let c = fx.compile_on(&q, &r, &rule);
        assert_eq!(q.tristate(&c).unwrap()[&key(1)], None, "{rule}");
        assert_eq!(q.tristate(&c).unwrap()[&key(2)], Some(true), "{rule}");
    }
    assert_eq!(q.steam_without_playtime().unwrap(), 1);
}

/// `rules_play_steam_note_count` (10.8): with three Steam games without Steam time the hint says 3; with
/// none there is no hint.
#[test]
fn rules_play_steam_note_count() {
    let fx = Fx::new(&[
        G::new(1, "S1", "steam")
            .service("steam")
            .play(3.0, Some(NOW)),
        G::new(2, "S2", "steam"),
        G::new(3, "S3", "linux").service("steam"),
        G::new(4, "W", "wine").play(1.0, None),
    ]);
    let mut q = built(&fx);
    let n = q.steam_without_playtime().unwrap();
    assert_eq!(n, 3);
    assert_eq!(
        text::steam_hint(n).as_deref(),
        Some("3 Steam games have no playtime yet and are not counted")
    );
    let fx = Fx::new(&[G::new(1, "W", "wine").play(1.0, None)]);
    let mut q = built(&fx);
    assert_eq!(q.steam_without_playtime().unwrap(), 0);
    assert_eq!(text::steam_hint(0), None);
}

fn play_rule(fx: &Fx, q: &mut QueryConn) -> Vec<String> {
    let r = fx.registry();
    fx.set(q, &r, &one("play.played", "eq", json!(false)))
}

/// `rules_play_after_new_game` (r28-RQ-2): a game installed after `t_play` was built, with no play
/// bump: `play.played eq false` lists it and `play.total_seconds` is unknown, not 0.
#[test]
fn rules_play_after_new_game() {
    let mut fx = Fx::new(&[G::new(1, "Old", "wine").play(1.0, None)]);
    let mut q = fx.q();
    assert_eq!(play_rule(&fx, &mut q), Vec::<String>::new());
    let epoch = fx.epoch("play");
    fx.add_game(&G::new(2, "New", "wine"));
    fx.identity_gen += 1; // the scan wrote an identity
    assert_eq!(play_rule(&fx, &mut q), names(&["New"]));
    assert_eq!(fx.epoch("play"), epoch, "no play bump");
    assert_eq!(t_play(&q, &key(2)).0, None);
    assert_eq!(q.stats().play_builds, 2);
}

/// `rules_play_runner_change_remasks` (r28-RQ-2): a game changes runner to `steam` with no Steam time:
/// its `t_play` row is masked on the next query, with no play bump.
#[test]
fn rules_play_runner_change_remasks() {
    let fx = Fx::new(&[G::new(1, "Switch", "wine").play(2.0, Some(NOW - 86_400))]);
    let mut q = fx.q();
    let r = fx.registry();
    let played = one("play.played", "eq", json!(true));
    assert_eq!(fx.set(&mut q, &r, &played), names(&["Switch"]));
    let epoch = fx.epoch("play");
    fx.lutris
        .execute("UPDATE games SET runner = 'steam' WHERE id = 1", [])
        .unwrap();
    assert_eq!(fx.set(&mut q, &r, &played), Vec::<String>::new());
    assert_eq!(
        fx.set(&mut q, &r, &one("play.played", "is_null", json!(null))),
        names(&["Switch"])
    );
    assert_eq!(fx.epoch("play"), epoch);
    assert_eq!(t_play(&q, &key(1)).3, None);
}

/// `rules_play_gen_stable_on_flag_write` (r28-RQ-2): a Favourite and a Hide rebuild `t_game` but move
/// neither `t_game_gen` nor `t_play` and the field tables. (The 30 ms answer is the bench case
/// `play_rule_after_favourite`, step 2.)
#[test]
fn rules_play_gen_stable_on_flag_write() {
    let fx = Fx::new(&[G::new(1, "A", "wine"), G::new(2, "B", "wine")]);
    fx.category(1, "favorite");
    fx.category(2, ".hidden");
    fx.ext
        .fields
        .lock()
        .unwrap()
        .push(crate::registry::testing::decl(
            "lco.fake",
            "x.lco.fake.score",
            "number",
            true,
        ));
    fx.field_value(
        1,
        "x.lco.fake.score",
        "lco.fake",
        None,
        Some(3.0),
        false,
        None,
        1,
    );
    let mut q = fx.q();
    let r = fx.registry();
    let play_and_field = json!({"any": [leaf("play.played", "eq", json!(false)), leaf("x.lco.fake.score", "eq", json!(3))]})
        .to_string();
    assert_eq!(fx.set(&mut q, &r, &play_and_field), names(&["A", "B"]));
    let s0 = q.stats();
    assert_eq!((s0.play_builds, s0.field_builds), (1, 1));
    fx.link(Some(1), Some(1)); // Favourite
    fx.link(Some(2), Some(2)); // Hide
    let got = fx.set(&mut q, &r, &play_and_field);
    assert_eq!(got, names(&["A"]), "B is hidden now");
    let s1 = q.stats();
    assert_eq!(s1.pga_builds, s0.pga_builds + 1, "t_game was copied again");
    assert_eq!(s1.t_game_gen, s0.t_game_gen);
    assert_eq!(s1.play_builds, s0.play_builds);
    assert_eq!(s1.field_builds, s0.field_builds);
}

/// `rules_play_epoch_not_bumped_by_tag` (10.1): a tag commit moves neither the play nor the field epoch
/// and rebuilds neither table.
#[test]
fn rules_play_epoch_not_bumped_by_tag() {
    let fx = Fx::new(&[G::new(1, "A", "wine")]);
    let mut q = fx.q();
    let r = fx.registry();
    fx.set(&mut q, &r, &one("play.played", "eq", json!(false)));
    let (p, f, s0) = (fx.epoch("play"), fx.epoch("field"), q.stats());
    let t = fx.tag("Co-op");
    fx.tag_game(1, t);
    fx.status(1, "playing");
    fx.w.execute(
        "INSERT INTO filter_preset (name, rules) VALUES ('p', '{\"all\":[]}')",
        [],
    )
    .unwrap();
    assert_eq!((fx.epoch("play"), fx.epoch("field")), (p, f));
    assert_eq!(
        fx.set(&mut q, &r, &one("play.played", "eq", json!(false))),
        names(&["A"])
    );
    assert_eq!(q.stats().play_builds, s0.play_builds);
}

/// `rules_lazy_build_only_when_needed` (5.4, D71): a tag-only rule after a play bump does not rebuild
/// `t_play`; a play rule does, once.
#[test]
fn rules_lazy_build_only_when_needed() {
    let fx = Fx::new(&[G::new(1, "A", "wine"), G::new(2, "B", "wine")]);
    let t = fx.tag("Co-op");
    fx.tag_game(1, t);
    let mut q = fx.q();
    let r = fx.registry();
    let tag_rule = one("state.tag", "has", json!(t));
    assert_eq!(fx.set(&mut q, &r, &tag_rule), names(&["A"]));
    assert_eq!(q.stats().play_builds, 0, "a tag rule never builds t_play");
    let played = one("play.played", "eq", json!(true));
    assert_eq!(fx.set(&mut q, &r, &played), Vec::<String>::new());
    assert_eq!(q.stats().play_builds, 1);
    fx.play_external(2, 600, None, "console"); // play bump
    assert_eq!(fx.set(&mut q, &r, &tag_rule), names(&["A"]));
    assert_eq!(q.stats().play_builds, 1);
    assert_eq!(fx.set(&mut q, &r, &played), names(&["B"]));
    assert_eq!(fx.set(&mut q, &r, &played), names(&["B"]));
    assert_eq!(q.stats().play_builds, 2, "once");
}

/// `rules_build_abort_keeps_old_table` (5.4): a build that fails half way is rolled back: the old
/// `t_play` stays, and the next build after the hook is gone brings the new rows.
#[test]
fn rules_build_abort_keeps_old_table() {
    let fx = Fx::new(&[G::new(1, "A", "wine")]);
    let mut q = fx.q();
    assert_eq!(play_rule(&fx, &mut q), names(&["A"]));
    fx.play_external(1, 900, None, "console");
    q.hook = Some(Box::new(|s, _| match s {
        crate::conn::Stage::Play(1) => Err("disk went away".into()),
        _ => Ok(()),
    }));
    let err = q
        .ensure(
            crate::compile::Needs {
                play: true,
                field: false,
            },
            &fx.registry(),
            fx.ext.as_ref(),
        )
        .unwrap_err();
    assert!(
        err.to_string().contains("t_play") && err.to_string().contains("disk went away"),
        "{err}"
    );
    assert_eq!(
        t_play(&q, &key(1)),
        (None, None, None, Some(0)),
        "the old table"
    );
    q.hook = None;
    assert_eq!(play_rule(&fx, &mut q), Vec::<String>::new());
    assert_eq!(t_play(&q, &key(1)).0, Some(900.0));
}

/// `rules_play_rebuild_waits` (10.1): a test hook holds the rebuild; a query started meanwhile waits and
/// returns after the hook releases, with the new data, never a mix.
///
/// The wait itself is not code of this crate: every `QueryConn` method takes `&mut self`, so on its one
/// connection a query cannot run inside a build, and the queue of requests is the ui's `lco-query` loop
/// (RU-29; the bench case `play_build_with_queries_arriving` models it). The test therefore checks what
/// can fail here (verification 1 dropped a `try_lock` assertion on the test's own mutex, which was true
/// by construction): the held build is inside one transaction with `t_play` half built (empty), so
/// nothing but the old or the new table can be committed; the query that waited reads the new table
/// (both games played) and the build is not run twice.
#[test]
fn rules_play_rebuild_waits() {
    let fx = Fx::new(&[G::new(1, "A", "wine"), G::new(2, "B", "wine")]);
    let mut q = fx.q();
    assert_eq!(play_rule(&fx, &mut q), names(&["A", "B"]));
    fx.play_external(1, 900, None, "console");
    fx.play_external(2, 900, None, "console");
    let reg = Arc::new(fx.registry());
    let ids = Ids::load(q.conn()).unwrap();
    let c = compile(
        &one("play.played", "eq", json!(false)),
        &reg,
        &CompileCtx {
            zone: &fx.zone,
            now: NOW,
            ids: &ids,
        },
    );
    let shared = Arc::new(Mutex::new(q));
    let (to_main, from_build) = mpsc::channel::<(bool, i64)>();
    let (release, wait_release) = mpsc::channel::<()>();
    let wait_release = Mutex::new(wait_release);
    let ext: Arc<dyn lco_base::ExtFieldSource> = fx.ext.clone();
    let builder = {
        let (shared, reg, ext) = (Arc::clone(&shared), Arc::clone(&reg), Arc::clone(&ext));
        std::thread::spawn(move || {
            let mut q = shared.lock().unwrap();
            q.hook = Some(Box::new(move |s, conn| {
                if s == crate::conn::Stage::Play(1) {
                    let rows: i64 = conn
                        .query_row("SELECT COUNT(*) FROM t_play", [], |r| r.get(0))
                        .map_err(|e| e.to_string())?;
                    to_main.send((conn.is_autocommit(), rows)).unwrap();
                    wait_release.lock().unwrap().recv().unwrap();
                }
                Ok(())
            }));
            q.ensure(c_needs(), &reg, ext.as_ref()).unwrap();
            q.hook = None;
        })
    };
    // the build is held half way: inside its transaction, t_play deleted and not yet filled
    assert_eq!(
        from_build.recv().unwrap(),
        (false, 0),
        "(autocommit, t_play rows) inside the held build"
    );
    let (tried_tx, tried_rx) = mpsc::channel::<()>();
    let query = {
        let (shared, reg, ext, c) = (
            Arc::clone(&shared),
            Arc::clone(&reg),
            Arc::clone(&ext),
            c.clone(),
        );
        std::thread::spawn(move || {
            tried_tx.send(()).unwrap();
            let mut q = shared.lock().unwrap();
            q.ensure(c.needs, &reg, ext.as_ref()).unwrap();
            let rows: i64 = q
                .conn()
                .query_row("SELECT COUNT(*) FROM t_play WHERE played = 1", [], |r| {
                    r.get(0)
                })
                .unwrap();
            let clock: Arc<dyn Clock> = Arc::new(SystemClock::new());
            match q.run(&c, &Default::default(), &clock).unwrap() {
                Outcome::Rows { keys, .. } => (keys, rows),
                Outcome::TooSlow => panic!(),
            }
        })
    };
    tried_rx.recv().unwrap();
    release.send(()).unwrap();
    builder.join().unwrap();
    let (keys, played) = query.join().unwrap();
    assert!(
        keys.is_empty(),
        "the new data (both played), never a mix: {keys:?}"
    );
    assert_eq!(played, 2, "the new t_play");
    assert_eq!(shared.lock().unwrap().stats().play_builds, 2);
}

fn c_needs() -> crate::compile::Needs {
    crate::compile::Needs {
        play: true,
        field: false,
    }
}

/// A clock moved by hand (milliseconds), for the build limit.
pub(super) struct HandClock(pub(super) Arc<std::sync::atomic::AtomicU64>);
impl Clock for HandClock {
    fn now(&self) -> std::time::Duration {
        std::time::Duration::from_millis(self.0.load(std::sync::atomic::Ordering::SeqCst))
    }
}

/// The 2 s limit of a table build (9, the `lco-query` row, r28-RQ-10; verification 1). 100 games, so each
/// statement after a jump runs well over the 1000 steps between two looks at the clock. The hand clock
/// jumps 2.1 s in the middle of a `t_play` build (before its INSERT) and then of a field build (before
/// `t_field_best`): each build stops with `BuildTooSlow`, the old table and its key stay, and the
/// connection answers the next request. A jump of 1.9 s stays under the limit and the build ends.
#[test]
fn build_limit_2s_keeps_old_tables() {
    use crate::conn::{Error, Stage};
    use crate::registry::testing::decl;
    use std::sync::atomic::{AtomicU64, Ordering};
    let games: Vec<G> = (1..=100)
        .map(|i| G::new(i, &format!("Game {i}"), "wine").play(1.0, None))
        .collect();
    let fx = Fx::new(&games);
    fx.ext
        .fields
        .lock()
        .unwrap()
        .push(decl("lco.fake", "x.lco.fake.score", "number", true));
    for i in 1..=100 {
        fx.field_value(
            i,
            "x.lco.fake.score",
            "lco.fake",
            None,
            Some(1.0),
            false,
            None,
            1,
        );
    }
    let r = fx.registry();
    let mut q = fx.q();
    let ms = Arc::new(AtomicU64::new(0));
    q.build_clock = Arc::new(HandClock(Arc::clone(&ms)));
    q.refresh(fx.identity_gen).unwrap();
    let needs = |play, field| crate::compile::Needs { play, field };
    q.ensure(needs(true, true), &r, fx.ext.as_ref()).unwrap();
    let best = |q: &QueryConn| -> f64 {
        q.conn()
            .query_row(
                "SELECT v_num FROM t_field_best WHERE game_key = ?1",
                [key(1)],
                |r| r.get(0),
            )
            .unwrap()
    };
    assert_eq!((t_play(&q, &key(1)).0, best(&q)), (Some(3600.0), 1.0));
    let s0 = q.stats();
    // a play bump and a field write, then builds that pass the limit half way
    fx.play_external(1, 7200, None, "lutris");
    fx.field_value(
        1,
        "x.lco.fake.score",
        "lco.fake",
        None,
        Some(9.0),
        false,
        None,
        2,
    );
    let jump_at = |stage: Stage, by: u64| -> crate::conn::Hook {
        let ms = Arc::clone(&ms);
        Box::new(move |s, _| {
            if s == stage {
                ms.fetch_add(by, Ordering::SeqCst);
            }
            Ok(())
        })
    };
    q.hook = Some(jump_at(Stage::Play(1), 2100));
    let err = q
        .ensure(needs(true, false), &r, fx.ext.as_ref())
        .unwrap_err();
    assert!(
        matches!(err, Error::BuildTooSlow { table: "t_play" }),
        "{err}"
    );
    assert_eq!(t_play(&q, &key(1)).0, Some(3600.0), "the old t_play");
    q.hook = Some(jump_at(Stage::Field(2), 2100));
    let err = q
        .ensure(needs(false, true), &r, fx.ext.as_ref())
        .unwrap_err();
    assert!(
        matches!(
            err,
            Error::BuildTooSlow {
                table: "t_field_best"
            }
        ),
        "{err}"
    );
    assert_eq!(best(&q), 1.0, "the old t_field_best");
    assert_eq!(q.stats(), s0, "no build counted");
    // the connection answers the next request: a query that needs no build, and builds under the limit
    q.hook = None;
    assert_eq!(fx.list(&mut q, &r, r#"{"all":[]}"#).len(), 100);
    assert_eq!(q.stats(), s0, "a name list builds nothing");
    q.hook = Some(jump_at(Stage::Play(1), 1900));
    q.ensure(needs(true, false), &r, fx.ext.as_ref()).unwrap();
    assert_eq!(t_play(&q, &key(1)).0, Some(7200.0));
    q.hook = Some(jump_at(Stage::Field(2), 1900));
    q.ensure(needs(false, true), &r, fx.ext.as_ref()).unwrap();
    assert_eq!(best(&q), 9.0);
    assert_eq!(
        (q.stats().play_builds, q.stats().field_builds),
        (s0.play_builds + 1, s0.field_builds + 1)
    );
}
