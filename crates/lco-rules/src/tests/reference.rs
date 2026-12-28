//! `rules_reference_model` (10.1): the leaf operators of every type, the date table included, evaluated
//! by SQL and by an in-Rust reference evaluator over 300 fixture games; the three-valued results must be
//! equal. The reference reads its own model of the fixture and follows the tables of 5.2, 5.3 and 5.5
//! directly (it shares no code with the compiler but `fold`, the zone periods and the Steam rule of
//! `lco-base`, which are the definitions).

use super::fixture::*;
use crate::compile::RuleState;
use crate::dates::Zone;
use serde_json::{Value, json};
use std::collections::BTreeMap;

const STATUSES: [(&str, bool); 7] = [
    ("not-played", false),
    ("playing", false),
    ("beaten", true),
    ("completed", true),
    ("abandoned", false),
    ("on-hold", false),
    ("plan-to-play", false),
];
const NAMES: [&str; 10] = [
    "Alpha",
    "alpha",
    "ÄLPHA",
    "Café",
    "CAFÉ",
    "Cafe\u{301}",
    "Straße",
    "STRASSE",
    "Doom 2",
    "Beta",
];
const DATES: [&str; 6] = [
    "2026",
    "2026-11",
    "2026-11-21",
    "2025-12-31",
    "1999-02",
    "soon",
];

/// The model of one game: what the reference evaluator reads.
#[derive(Debug, Default, Clone)]
struct M {
    name: String,
    runner: Option<String>,
    platform: Option<String>,
    store: String,
    year: Option<i64>,
    installed_at: Option<i64>,
    stale: bool,
    links: Vec<i64>,
    tags: Vec<i64>,
    status: Option<usize>,
    rating: Option<f64>,
    // t_play as 5.5 defines it
    total: Option<f64>,
    last: Option<i64>,
    sessions: Option<i64>,
    played: Option<bool>,
    note: Option<String>,
    score: Option<f64>,
    length: Option<f64>,
    stars: Option<f64>,
    done: Option<bool>,
    released: Option<String>,
    pick: Option<String>,
    modes: Vec<String>,
}

struct World {
    fx: Fx,
    games: BTreeMap<String, M>,
    tags: Vec<i64>,
    /// (registry id, pga id) of the user categories
    cats: Vec<(i64, i64)>,
}

fn pick<T: Clone>(rng: &mut fastrand::Rng, v: &[T]) -> T {
    v[rng.usize(0..v.len())].clone()
}

fn chance(rng: &mut fastrand::Rng, pct: u8) -> bool {
    rng.u8(0..100) < pct
}

fn build() -> World {
    let mut rng = fastrand::Rng::with_seed(4242);
    let mut fx = Fx::new(&[]);
    for (id, name) in [(1, "favorite"), (2, ".hidden"), (3, "all")] {
        fx.category(id, name);
    }
    let cats: Vec<(i64, i64)> = [(10, "RPG"), (11, "Co-op"), (12, "Action")]
        .iter()
        .map(|(p, n)| (fx.category(*p, n), *p))
        .collect();
    let tags: Vec<i64> = ["Couch", "Online", "Retro", "Short"]
        .iter()
        .map(|t| fx.tag(t))
        .collect();
    let defs: BTreeMap<&str, i64> = [
        ("note", "text"),
        ("score", "number"),
        ("length", "duration"),
        ("stars", "rating"),
        ("done", "bool"),
        ("released", "date"),
        ("pick", "enum"),
        ("modes", "multi_enum"),
    ]
    .iter()
    .map(|(k, t)| (*k, fx.custom_def(k, t, &["a", "b", "c", "x", "y", "z"])))
    .collect();
    let mut games = BTreeMap::new();
    for id in 1..=300i64 {
        let mut m = M::default();
        let base = pick(&mut rng, &NAMES);
        m.name = if chance(&mut rng, 50) {
            base.to_string()
        } else {
            format!("{base} {id}")
        };
        let uninstalled = chance(&mut rng, 5);
        let runner = pick(&mut rng, &["wine", "linux", "steam", "dosbox"]);
        let service = pick(&mut rng, &[None, Some("steam"), Some("gog"), Some("")]);
        let platform = pick(&mut rng, &["Linux", "Windows", ""]);
        let mut g = G::new(id, &m.name, if uninstalled { "" } else { runner });
        if uninstalled {
            g.installed = Some(0);
        }
        g.service = service.map(str::to_string);
        g.platform = Some(platform.to_string());
        g.year = if chance(&mut rng, 70) {
            Some(rng.i64(1980..2027))
        } else {
            None
        };
        g.installed_at = if chance(&mut rng, 70) {
            Some(NOW - rng.i64(0..400) * 86_400 - rng.i64(0..86_400))
        } else {
            None
        };
        g.cats_stale = chance(&mut rng, 5);
        fx.add_game(&g);
        m.runner = (!uninstalled).then(|| runner.to_string());
        m.platform = (!platform.is_empty()).then(|| platform.to_string());
        m.store = match service {
            Some(s) if !s.is_empty() => s.to_string(),
            _ => "lutris".to_string(),
        };
        m.year = g.year;
        m.installed_at = g.installed_at;
        m.stale = g.cats_stale;
        for p in [1, 2, 3, 10, 11, 12] {
            if chance(&mut rng, 25) {
                fx.link(Some(id), Some(p));
                m.links.push(p);
            }
        }
        for t in &tags {
            if chance(&mut rng, 30) {
                fx.tag_game(id, *t);
                m.tags.push(*t);
            }
        }
        if chance(&mut rng, 60) {
            let s = rng.usize(0..STATUSES.len());
            fx.status(id, STATUSES[s].0);
            m.status = Some(s);
        }
        if chance(&mut rng, 50) {
            let r = f64::from(rng.u8(0..=20)) / 2.0;
            fx.rating(id, r);
            m.rating = Some(r);
        }
        // play: none, an external row (lutris, steam, an extension), or console sessions
        let (mut total, mut last, mut source, mut sessions) = (None, None, None, None);
        match rng.u8(0..5) {
            0 => {}
            k @ 1..=3 => {
                let t = pick(&mut rng, &[0i64, 1800, 3600, 9000, 100_000]);
                let l = if chance(&mut rng, 60) {
                    Some(NOW - rng.i64(0..500) * 86_400)
                } else {
                    None
                };
                let s = ["lutris", "steam", "lco.x"][usize::from(k - 1)];
                fx.play_external(id, t, l, s);
                (total, last, source) = (Some(t as f64), l, Some(s));
            }
            _ => {
                let n = rng.i64(1..3);
                let mut sum = 0;
                let mut max_end = 0;
                for j in 0..n {
                    let start = NOW - rng.i64(1..300) * 86_400 + j;
                    let secs = rng.i64(0..5000);
                    fx.session(id, start, secs);
                    sum += secs;
                    max_end = max_end.max(start + secs);
                }
                (total, last, source, sessions) =
                    (Some(sum as f64), Some(max_end), Some("console"), Some(n));
            }
        }
        let masked =
            lco_base::masked_for_steam(m.runner.as_deref().unwrap_or(""), &m.store, source);
        m.sessions = sessions;
        if masked {
            m.played = None;
        } else {
            m.total = total;
            m.last = last;
            m.played = Some(total.is_some_and(|t| t > 0.0) || last.is_some());
        }
        if chance(&mut rng, 60) {
            let v = pick(&mut rng, &NAMES).to_string();
            fx.custom_text(id, defs["note"], &v);
            m.note = Some(v);
        }
        if chance(&mut rng, 60) {
            let v = f64::from(rng.i32(-5..100)) + if chance(&mut rng, 30) { 0.5 } else { 0.0 };
            fx.custom_num(id, defs["score"], v);
            m.score = Some(v);
        }
        if chance(&mut rng, 60) {
            let v = pick(&mut rng, &[0.0, 1800.0, 3600.0, 9000.0]);
            fx.custom_num(id, defs["length"], v);
            m.length = Some(v);
        }
        if chance(&mut rng, 60) {
            let v = f64::from(rng.u8(0..=20)) / 2.0;
            fx.custom_num(id, defs["stars"], v);
            m.stars = Some(v);
        }
        if chance(&mut rng, 60) {
            let v = rng.bool();
            fx.custom_num(id, defs["done"], f64::from(u8::from(v)));
            m.done = Some(v);
        }
        if chance(&mut rng, 70) {
            let v = pick(&mut rng, &DATES).to_string();
            fx.custom_text(id, defs["released"], &v);
            m.released = Some(v);
        }
        if chance(&mut rng, 60) {
            let v = pick(&mut rng, &["a", "b", "c"]).to_string();
            fx.custom_text(id, defs["pick"], &v);
            m.pick = Some(v);
        }
        for v in ["x", "y", "z"] {
            if chance(&mut rng, 35) {
                fx.custom_multi(id, defs["modes"], v);
                m.modes.push(v.to_string());
            }
        }
        games.insert(key(id), m);
    }
    World {
        fx,
        games,
        tags,
        cats,
    }
}

// ---- the reference evaluator (5.2, 5.5): unknown is None, never false ----

fn r_text(x: Option<&str>, op: &str, v: &Value) -> Option<bool> {
    match op {
        "is_null" => return Some(x.is_none()),
        "is_not_null" => return Some(x.is_some()),
        _ => {}
    }
    let x = x?;
    Some(match op {
        "eq" => x == v.as_str()?,
        "ne" => x != v.as_str()?,
        "contains" => lco_base::fold(x).contains(&lco_base::fold(v.as_str()?)),
        "starts_with" => lco_base::fold(x).starts_with(&lco_base::fold(v.as_str()?)),
        "in" => v.as_array()?.iter().any(|e| e.as_str() == Some(x)),
        _ => unreachable!("{op}"),
    })
}

fn r_num(x: Option<f64>, op: &str, v: &Value) -> Option<bool> {
    match op {
        "is_null" => return Some(x.is_none()),
        "is_not_null" => return Some(x.is_some()),
        _ => {}
    }
    let x = x?;
    Some(match op {
        "eq" => x == v.as_f64()?,
        "ne" => x != v.as_f64()?,
        "lt" => x < v.as_f64()?,
        "le" => x <= v.as_f64()?,
        "gt" => x > v.as_f64()?,
        "ge" => x >= v.as_f64()?,
        "between" => x >= v[0].as_f64()? && x <= v[1].as_f64()?,
        "in" => v.as_array()?.iter().any(|e| e.as_f64() == Some(x)),
        _ => unreachable!("{op}"),
    })
}

fn r_bool(x: Option<bool>, op: &str, v: &Value) -> Option<bool> {
    match op {
        "is_null" => Some(x.is_none()),
        "is_not_null" => Some(x.is_some()),
        _ => Some(x? == v.as_bool()?),
    }
}

/// The date table of 5.2 over the stored range `[s, e)`.
fn r_date(se: Option<(i64, i64)>, op: &str, v: &Value, zone: &Zone, now: i64) -> Option<bool> {
    match op {
        "is_null" => return Some(se.is_none()),
        "is_not_null" => return Some(se.is_some()),
        _ => {}
    }
    let (s, e) = se?;
    let p = |x: &Value| zone.period(x.as_str().unwrap()).unwrap();
    let b = |x: &Value| {
        zone.midnight_days_before(now, x["days"].as_i64().unwrap())
            .unwrap()
    };
    Some(match op {
        "eq" => s >= p(v).0 && e <= p(v).1,
        "ne" => !(s >= p(v).0 && e <= p(v).1),
        "lt" => e <= p(v).0,
        "le" => s < p(v).1,
        "gt" => s >= p(v).1,
        "ge" => e > p(v).0,
        "between" => s >= p(&v[0]).0 && e <= p(&v[1]).1,
        "age_gt" => e <= b(v),
        "age_lt" => s >= b(v),
        _ => unreachable!("{op}"),
    })
}

/// A set: `known` None is unknown (stale categories, a custom multi_enum with no value).
fn r_set<T: PartialEq>(
    known: bool,
    members: &[T],
    op: &str,
    v: &Value,
    of: impl Fn(&Value) -> T,
) -> Option<bool> {
    match op {
        "is_null" => return Some(!known),
        "is_not_null" => return Some(known),
        _ => {}
    }
    if !known {
        return None;
    }
    Some(match op {
        "has" => members.contains(&of(v)),
        "has_all" => v.as_array()?.iter().all(|x| members.contains(&of(x))),
        "has_none" => !v.as_array()?.iter().any(|x| members.contains(&of(x))),
        _ => unreachable!("{op}"),
    })
}

fn reference(w: &World, m: &M, field: &str, op: &str, v: &Value) -> Option<bool> {
    let (zone, now) = (&w.fx.zone, w.fx.now);
    let ts = |t: Option<i64>| t.map(|t| (t, t + 1));
    let pga_of = |r: &Value| {
        w.cats
            .iter()
            .find(|(reg, _)| Some(*reg) == r.as_i64())
            .map(|c| c.1)
    };
    match field {
        "core.name" => r_text(Some(&m.name), op, v),
        "custom.note" => r_text(m.note.as_deref(), op, v),
        "core.runner" => r_text(m.runner.as_deref(), op, v),
        "core.platform" => r_text(m.platform.as_deref(), op, v),
        "core.store" => r_text(Some(&m.store), op, v),
        "custom.pick" => r_text(m.pick.as_deref(), op, v),
        "state.status" => r_text(m.status.map(|s| STATUSES[s].0), op, v),
        "core.year" => r_num(m.year.map(|y| y as f64), op, v),
        "custom.score" => r_num(m.score, op, v),
        "play.sessions" => r_num(m.sessions.map(|s| s as f64), op, v),
        "play.total_seconds" => r_num(m.total, op, v),
        "custom.length" => r_num(m.length, op, v),
        "state.rating" => r_num(m.rating, op, v),
        "custom.stars" => r_num(m.stars, op, v),
        "lutris.favourite" => r_bool((!m.stale).then(|| m.links.contains(&1)), op, v),
        "lutris.hidden" => r_bool((!m.stale).then(|| m.links.contains(&2)), op, v),
        "lutris.uncategorized" => r_bool(
            (!m.stale).then(|| m.links.iter().all(|l| *l == 1 || *l == 3)),
            op,
            v,
        ),
        "play.played" => r_bool(m.played, op, v),
        "state.completed" => r_bool(m.status.map(|s| STATUSES[s].1), op, v),
        "custom.done" => r_bool(m.done, op, v),
        "core.installed_at" => r_date(ts(m.installed_at), op, v, zone, now),
        "play.last_played" => r_date(ts(m.last), op, v, zone, now),
        "custom.released" => r_date(
            m.released.as_deref().and_then(|d| zone.period(d)),
            op,
            v,
            zone,
            now,
        ),
        "state.tag" => r_set(true, &m.tags, op, v, |x| x.as_i64().unwrap()),
        "lutris.category" => {
            // the stale gate: unknown while stale, is_null asks exactly that
            match op {
                "is_null" => Some(m.stale),
                "is_not_null" => Some(!m.stale),
                _ if m.stale => None,
                _ => r_set(true, &m.links, op, v, |x| pga_of(x).unwrap()),
            }
        }
        "custom.modes" => r_set(!m.modes.is_empty(), &m.modes, op, v, |x| {
            x.as_str().unwrap().to_string()
        }),
        _ => unreachable!("{field}"),
    }
}

/// The leaves to check: every operator of every type with several values each.
fn leaves(w: &World) -> Vec<(&'static str, &'static str, Value)> {
    let mut out = Vec::new();
    let mut add = |fields: &[&'static str], op: &'static str, vals: Vec<Value>| {
        for f in fields {
            for v in &vals {
                out.push((*f, op, v.clone()));
            }
        }
    };
    let text = ["core.name", "custom.note"];
    add(
        &text,
        "eq",
        vec![
            json!("Alpha"),
            json!("alpha"),
            json!("Cafe\u{301}"),
            json!("zzz"),
        ],
    );
    add(&text, "ne", vec![json!("Alpha"), json!("Café")]);
    // no empty text: since verification 2 it is the error `EmptyText` (6.10), a NULL node tested in
    // `rules_bad_value`
    add(
        &text,
        "contains",
        vec![json!("alp"), json!("CAFÉ"), json!("straße"), json!("2")],
    );
    add(
        &text,
        "starts_with",
        vec![json!("ÄL"), json!("café"), json!("doom")],
    );
    add(
        &text,
        "in",
        vec![json!(["Alpha", "Beta"]), json!(["Straße"])],
    );
    let nums = ["core.year", "custom.score", "play.sessions"];
    for op in ["eq", "ne", "lt", "le", "gt", "ge"] {
        add(
            &nums,
            op,
            vec![json!(1995), json!(50), json!(1), json!(2.5)],
        );
    }
    add(
        &nums,
        "between",
        vec![json!([1990, 1999]), json!([0, 50]), json!([1, 1])],
    );
    add(&nums, "in", vec![json!([1995, 2001, 50, 2])]);
    let durs = ["play.total_seconds", "custom.length"];
    for op in ["eq", "ne", "lt", "le", "gt", "ge"] {
        add(
            &durs,
            op,
            vec![json!(0), json!(1800), json!(3600), json!(9000)],
        );
    }
    add(
        &durs,
        "between",
        vec![json!([0, 3600]), json!([3600, 100_000])],
    );
    add(&durs, "in", vec![json!([1800, 9000])]);
    let ratings = ["state.rating", "custom.stars"];
    for op in ["eq", "ne", "lt", "le", "gt", "ge"] {
        add(
            &ratings,
            op,
            vec![json!(0), json!(5), json!(7.5), json!(10)],
        );
    }
    add(&ratings, "between", vec![json!([2, 8])]);
    add(&ratings, "in", vec![json!([5, 7.5])]);
    let bools = [
        "lutris.favourite",
        "lutris.hidden",
        "lutris.uncategorized",
        "play.played",
        "state.completed",
        "custom.done",
    ];
    add(&bools, "eq", vec![json!(true), json!(false)]);
    let dates = ["core.installed_at", "play.last_played", "custom.released"];
    for op in ["eq", "ne", "lt", "le", "gt", "ge"] {
        add(
            &dates,
            op,
            vec![
                json!("2026"),
                json!("2026-11"),
                json!("2026-11-21"),
                json!("2025-12-31"),
                json!("2026-08"),
            ],
        );
    }
    add(
        &dates,
        "between",
        vec![json!(["2026-01", "2026-11-20"]), json!(["1999", "2026"])],
    );
    for op in ["age_gt", "age_lt"] {
        add(
            &dates,
            op,
            [0, 1, 30, 90, 365]
                .iter()
                .map(|d| json!({ "days": d }))
                .collect(),
        );
    }
    add(&["core.runner"], "eq", vec![json!("wine"), json!("steam")]);
    add(&["core.runner"], "ne", vec![json!("dosbox")]);
    add(&["core.runner"], "in", vec![json!(["wine", "linux"])]);
    add(&["core.store"], "eq", vec![json!("steam"), json!("lutris")]);
    add(&["core.store"], "ne", vec![json!("gog")]);
    add(&["core.platform"], "eq", vec![json!("Linux")]);
    add(&["core.platform"], "ne", vec![json!("Windows")]);
    add(
        &["state.status"],
        "eq",
        vec![json!("playing"), json!("beaten")],
    );
    add(&["state.status"], "ne", vec![json!("playing")]);
    add(
        &["state.status"],
        "in",
        vec![json!(["completed", "on-hold"])],
    );
    add(&["custom.pick"], "eq", vec![json!("a")]);
    add(&["custom.pick"], "ne", vec![json!("b")]);
    add(&["custom.pick"], "in", vec![json!(["b", "c"])]);
    let t = &w.tags;
    add(&["state.tag"], "has", t.iter().map(|x| json!(x)).collect());
    add(
        &["state.tag"],
        "has_all",
        vec![json!([t[0], t[1]]), json!([t[2]])],
    );
    add(
        &["state.tag"],
        "has_none",
        vec![json!([t[0], t[3]]), json!([t[1]])],
    );
    let c: Vec<i64> = w.cats.iter().map(|c| c.0).collect();
    add(
        &["lutris.category"],
        "has",
        c.iter().map(|x| json!(x)).collect(),
    );
    add(&["lutris.category"], "has_all", vec![json!([c[0], c[1]])]);
    add(&["lutris.category"], "has_none", vec![json!([c[0], c[2]])]);
    add(&["custom.modes"], "has", vec![json!("x"), json!("z")]);
    add(&["custom.modes"], "has_all", vec![json!(["x", "y"])]);
    add(
        &["custom.modes"],
        "has_none",
        vec![json!(["y"]), json!(["x", "z"])],
    );
    let all_fields: Vec<&'static str> = text
        .iter()
        .chain(&nums)
        .chain(&durs)
        .chain(&ratings)
        .chain(&bools)
        .chain(&dates)
        .chain(&[
            "core.runner",
            "core.store",
            "core.platform",
            "state.status",
            "custom.pick",
        ])
        .chain(&["state.tag", "lutris.category", "custom.modes"])
        .copied()
        .collect();
    add(&all_fields, "is_null", vec![Value::Null]);
    add(&all_fields, "is_not_null", vec![Value::Null]);
    out
}

#[test]
fn rules_reference_model() {
    let w = build();
    let mut q = w.fx.q();
    let reg = w.fx.registry();
    q.refresh(w.fx.identity_gen).unwrap();
    let mut compared = 0usize;
    let mut answers = [0usize; 3]; // true, false, unknown: each must occur
    let mut ops_seen = std::collections::BTreeSet::new();
    for (field, op, value) in leaves(&w) {
        let rule = one(field, op, value.clone());
        let c = w.fx.compile_on(&q, &reg, &rule);
        assert!(
            c.diags.is_empty() && c.state == RuleState::Ok,
            "{rule}: {:?}",
            c.diags
        );
        q.ensure(c.needs, &reg, w.fx.ext.as_ref()).unwrap();
        let sql = q.tristate(&c).unwrap();
        assert_eq!(sql.len(), 300, "every fixture game is in t_game: {rule}");
        for (k, got) in &sql {
            let want = reference(&w, &w.games[k], field, op, &value);
            assert_eq!(*got, want, "{rule} on {k}: {:?}", w.games[k]);
            answers[match want {
                Some(true) => 0,
                Some(false) => 1,
                None => 2,
            }] += 1;
            compared += 1;
        }
        ops_seen.insert(op);
    }
    assert_eq!(ops_seen.len(), 17, "every operator of 5.2: {ops_seen:?}");
    assert!(
        answers.iter().all(|n| *n > 1000),
        "true, false and unknown all occur: {answers:?}"
    );
    assert!(compared > 100_000, "{compared}");
}
