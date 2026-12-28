//! `bench_rules_5000` (phase 4 spec 5.9, 9 "Targets", "Running a bench", 10.6): the rule queries on the fixed
//! fixture, timed with the real `LCO_NAT` collation, `fold` and the date functions of a [`QueryConn`].
//!
//! The fixture (seed 4242): 5000 installed games in a pga.db with the schema Lutris creates, 200 categories, 10 percent
//! hidden, 15 percent favourite, 5000 active identities, about 5000 x 20 `field_value` rows from two
//! extensions, `play_external` filled (the Lutris baseline rows and some Steam rows), sessions, tags,
//! statuses and ratings. It lives in a temp folder under cargo's `CARGO_TARGET_TMPDIR` (on the build disk,
//! never `/tmp`); nothing of the user is read.
//!
//! Every case runs once untimed, then 20 timed runs; the p95 (the 19th of the 20 sorted times) must stay
//! under the limit of section 9. The harness contract of `tests/bench/bench.sh`:
//!
//! * `bench_rules_5000 [FILTER]` runs the cases whose `bench_rules_5000/<case>` name starts with FILTER
//!   (none: all) and exits 2 when none matches; `--bench` (added by `cargo bench`) is ignored.
//! * `--list [FILTER]` prints the matching names (exit 2 when none).
//! * `LCO_BENCH_FAKE=1` prints one case line from the real formatter without timing anything.
//! * A line per case, `ok|FAIL bench_rules_5000/<case> p95=<ms> limit=<ms> profile=release load=<n>`, and
//!   `PASS bench_rules_5000` after the last case when every case of a whole run passed; exit 1 on any FAIL.
//!
//! A build with `debug_assertions` measures nothing (unoptimised SQLite): it says so and exits 1.

use lco_base::{ExtFieldDecl, ExtFieldSource, SourcePriority};
use lco_rules::{
    Clock, ListOpts, Outcome, QueryConn, Registry, RegistryInputs, Sort, SystemClock, Timed, Zone,
};
use rusqlite::{Connection, params};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

const BENCH: &str = "bench_rules_5000";
const RUNS: usize = 20;
const SEED: u64 = 4242;
const GAMES: i64 = 5000;
const CATEGORIES: i64 = 200;
const TAGS: i64 = 30;
const FIELDS: usize = 20;
const EXT: &str = "lco.bench";
const EXT2: &str = "lco.bench2";
/// 2026-11-21 12:00 at UTC+3, the clock of the tests.
const NOW: i64 = 1_795_219_200 + 9 * 3600;
/// The pga ids of Lutris's reserved categories in the fixture.
const PGA_FAVORITE: i64 = 1;
const PGA_HIDDEN: i64 = 2;
/// The first pga id of the 200 categories.
const PGA_FIRST: i64 = 10;

const MIGRATIONS: [&str; 5] = [
    include_str!("../../../docs/state-db/0001_init.sql"),
    include_str!("../../../docs/state-db/0002_organizing.sql"),
    include_str!("../../../docs/state-db/0003_extensions.sql"),
    include_str!("../../../docs/state-db/0004_hardening.sql"),
    include_str!("../../../docs/state-db/0005_phase4.sql"),
];

/// The pga.db schema as Lutris 0.5.x creates it (`lutris/database/schema.py`), the same text as the test
/// fixture of `src/tests/fixture.rs`.
const PGA_SCHEMA: &str = "
CREATE TABLE games (id INTEGER PRIMARY KEY, name TEXT, sortname TEXT, slug TEXT, installer_slug TEXT,
    parent_slug TEXT, platform TEXT, runner TEXT, executable TEXT, directory TEXT, updated DATETIME,
    lastplayed INTEGER, installed INTEGER, installed_at INTEGER, year INTEGER, configpath TEXT,
    has_custom_banner INTEGER, has_custom_icon INTEGER, has_custom_coverart_big INTEGER, playtime REAL,
    service TEXT, service_id TEXT, discord_id TEXT);
CREATE TABLE service_games (id INTEGER PRIMARY KEY, service TEXT, appid TEXT, name TEXT, slug TEXT,
    icon TEXT, logo TEXT, url TEXT, details TEXT, lutris_slug TEXT);
CREATE TABLE sources (id INTEGER PRIMARY KEY, uri TEXT UNIQUE);
CREATE TABLE categories (id INTEGER PRIMARY KEY, name TEXT UNIQUE);
CREATE TABLE games_categories (game_id INTEGER, category_id INTEGER);
CREATE TABLE saved_searches (id INTEGER PRIMARY KEY, name TEXT UNIQUE, search TEXT);";

/// The kinds of the 20 extension fields, in order (`x.lco.bench.f01` is the first).
const KINDS: [&str; FIELDS] = [
    "number", "text", "tier", "rating", "date", "duration", "bool", "progress", "number", "chip",
    "number", "text", "tier", "rating", "date", "duration", "bool", "progress", "number", "chip",
];
const TIERS: [&str; 5] = ["platinum", "gold", "silver", "bronze", "borked"];
const WORDS: [&str; 24] = [
    "Dark", "Iron", "Star", "Lost", "Hollow", "Red", "Silent", "Final", "Ancient", "Neon", "Wild",
    "Frozen", "Kingdom", "Legend", "Quest", "Tales", "Empire", "Shadow", "Dawn", "Rift", "Saga",
    "Forge", "Odyssey", "Voyage",
];

fn field_id(i: usize) -> String {
    format!("x.{EXT}.f{:02}", i + 1)
}

/// The extension host as the registry sees it: two enabled extensions, the second with the higher
/// `[metadata] priority`.
struct BenchExt;

impl ExtFieldSource for BenchExt {
    fn ext_fields(&self) -> Vec<ExtFieldDecl> {
        KINDS
            .iter()
            .enumerate()
            .map(|(i, kind)| ExtFieldDecl {
                ext_id: EXT.into(),
                id: field_id(i),
                label: format!("Field {}", i + 1),
                kind: (*kind).into(),
                group: "Bench".into(),
                filterable: true,
                sortable: true,
                groupable: *kind != "text",
            })
            .collect()
    }
    fn source_priorities(&self) -> Vec<SourcePriority> {
        vec![
            SourcePriority {
                source: EXT.into(),
                priority: 50,
            },
            SourcePriority {
                source: EXT2.into(),
                priority: 60,
            },
        ]
    }
    fn generation(&self) -> u64 {
        1
    }
}

/// The fixed fixture and the writers that make the bumps of the build cases.
struct World {
    _dir: tempfile::TempDir,
    state: PathBuf,
    pga: PathBuf,
    /// state.db as the console's one writer connection.
    w: Connection,
    /// pga.db as Lutris.
    lutris: Connection,
    reg: Registry,
    ext: BenchExt,
    /// The registry id of the biggest category.
    big_cat: i64,
    tags: Vec<i64>,
    identity_gen: u64,
    /// A counter for the writes of the bump steps.
    bumps: i64,
}

fn key(id: i64) -> String {
    format!("k{id}")
}

impl World {
    fn build() -> World {
        let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("temp folder");
        let state = dir.path().join("state.db");
        let pga = dir.path().join("pga.db");
        let mut lutris = Connection::open(&pga).unwrap();
        lutris.execute_batch(PGA_SCHEMA).unwrap();
        let mut w = Connection::open(&state).unwrap();
        let _: String = w
            .query_row("PRAGMA journal_mode = WAL", [], |r| r.get(0))
            .unwrap();
        w.pragma_update(None, "foreign_keys", "ON").unwrap();
        for sql in MIGRATIONS {
            let tx = w.transaction().unwrap();
            tx.execute_batch(sql).unwrap();
            tx.commit().unwrap();
        }
        let mut rng = fastrand::Rng::with_seed(SEED);
        let mut big_cat = 0;
        let mut tags = Vec::new();
        {
            let lt = lutris.transaction().unwrap();
            let st = w.transaction().unwrap();
            lt.execute(
                "INSERT INTO categories (id, name) VALUES (?1, 'favorite'), (?2, '.hidden')",
                params![PGA_FAVORITE, PGA_HIDDEN],
            )
            .unwrap();
            for c in 0..CATEGORIES {
                let name = format!("Category {}", c + 1);
                lt.execute(
                    "INSERT INTO categories (id, name) VALUES (?1, ?2)",
                    params![PGA_FIRST + c, name],
                )
                .unwrap();
                st.execute(
                    "INSERT INTO console_category (name, lutris_name, name_fold, lutris_id, origin, created_at)
                     VALUES (?1, ?1, ?2, ?3, 'lutris', 1)",
                    params![name, lco_base::fold(&name), PGA_FIRST + c],
                )
                .unwrap();
                if c == 0 {
                    big_cat = st.last_insert_rowid();
                }
            }
            for t in 0..TAGS {
                let name = format!("Tag {}", t + 1);
                st.execute(
                    "INSERT INTO tag (name, name_fold) VALUES (?1, ?2)",
                    params![name, lco_base::fold(&name)],
                )
                .unwrap();
                tags.push(st.last_insert_rowid());
            }
            let runners = [
                "wine",
                "wine",
                "linux",
                "steam",
                "dosbox",
                "retroarch",
                "scummvm",
            ];
            let statuses = [
                "not-played",
                "playing",
                "beaten",
                "completed",
                "abandoned",
                "on-hold",
                "plan-to-play",
            ];
            for id in 1..=GAMES {
                let runner = runners[rng.usize(..runners.len())];
                let steam = runner == "steam";
                let name = format!(
                    "{} {} {}",
                    WORDS[rng.usize(..WORDS.len())],
                    WORDS[rng.usize(..WORDS.len())],
                    rng.u32(1..40)
                );
                let played = rng.u8(..100) >= 30;
                let hours = if played { rng.f64() * 300.0 } else { 0.0 };
                let last = played.then(|| NOW - rng.i64(0..2 * 365 * 86_400));
                let year = (rng.u8(..100) >= 10).then(|| rng.i64(1990..2027));
                let installed_at =
                    (rng.u8(..100) >= 10).then(|| NOW - rng.i64(0..3 * 365 * 86_400));
                lt.execute(
                    "INSERT INTO games (id, name, slug, platform, runner, installed, installed_at, year, playtime,
                        lastplayed, service, configpath) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",
                    params![
                        id,
                        name,
                        format!("slug-{id}"),
                        if rng.bool() { "Linux" } else { "Windows" },
                        runner,
                        1,
                        installed_at,
                        year,
                        hours,
                        last,
                        steam.then_some("steam"),
                        format!("game-{id}")
                    ],
                )
                .unwrap();
                st.execute(
                    "INSERT INTO game_identity (game_key, source, source_id, fingerprint, slug, name, first_seen,
                        last_seen, state, cats_stale) VALUES (?1, 'lutris', ?2, ?3, ?4, ?5, 1, 1, 'active', 0)",
                    params![
                        key(id),
                        id.to_string(),
                        lco_base::lutris_fingerprint(&lco_base::LutrisFingerprint {
                            slug: &format!("slug-{id}"),
                            ..Default::default()
                        }),
                        format!("slug-{id}"),
                        name
                    ],
                )
                .unwrap();
                // links: 30 percent in the big category, 0 to 3 others, the reserved ones
                let mut cats = Vec::new();
                if rng.u8(..100) < 30 {
                    cats.push(PGA_FIRST);
                }
                for _ in 0..rng.usize(..4) {
                    cats.push(PGA_FIRST + rng.i64(1..CATEGORIES));
                }
                if rng.u8(..100) < 15 {
                    cats.push(PGA_FAVORITE);
                }
                if rng.u8(..100) < 10 {
                    cats.push(PGA_HIDDEN);
                }
                cats.sort_unstable();
                cats.dedup();
                for c in cats {
                    lt.execute(
                        "INSERT INTO games_categories (game_id, category_id) VALUES (?1, ?2)",
                        params![id, c],
                    )
                    .unwrap();
                }
                // the Lutris baseline (lco-state `set_lutris_baseline`) for the non-Steam games; Steam
                // numbers for half of the Steam games
                if steam {
                    if rng.bool() {
                        st.execute(
                            "INSERT INTO play_external (game_key, total_seconds, last_played, source, fetched_at)
                             VALUES (?1, ?2, ?3, 'steam', 1)",
                            params![key(id), rng.i64(0..1_000_000), last],
                        )
                        .unwrap();
                    }
                } else if played {
                    st.execute(
                        "INSERT INTO play_external (game_key, total_seconds, last_played, source, fetched_at)
                         VALUES (?1, ?2, ?3, 'lutris', 1)",
                        params![key(id), (hours * 3600.0).round() as i64, last],
                    )
                    .unwrap();
                }
                if rng.u8(..100) < 10 {
                    for _ in 0..rng.usize(1..4) {
                        let started = NOW - rng.i64(0..400 * 86_400);
                        let secs = rng.i64(60..20_000);
                        st.execute(
                            "INSERT INTO play_session (game_key, started, ended, seconds_active) VALUES (?1, ?2, ?3, ?4)",
                            params![key(id), started, started + secs, secs],
                        )
                        .unwrap();
                    }
                }
                for _ in 0..rng.usize(..4) {
                    st.execute(
                        "INSERT OR IGNORE INTO game_tag (game_key, tag_id) VALUES (?1, ?2)",
                        params![key(id), tags[rng.usize(..tags.len())]],
                    )
                    .unwrap();
                }
                if rng.bool() {
                    st.execute(
                        "INSERT INTO game_state (game_key, completion_id, user_rating)
                         VALUES (?1, (SELECT id FROM completion_status WHERE key = ?2), ?3)",
                        params![
                            key(id),
                            statuses[rng.usize(..statuses.len())],
                            (rng.u8(..100) < 60).then(|| f64::from(rng.u8(..=20)) / 2.0)
                        ],
                    )
                    .unwrap();
                }
                for (i, kind) in KINDS.iter().enumerate() {
                    for (source, share) in [(EXT, 95u8), (EXT2, if i < 5 { 20 } else { 0 })] {
                        if rng.u8(..100) >= share {
                            continue;
                        }
                        let (text, num): (Option<String>, Option<f64>) = match *kind {
                            "number" => (None, Some((rng.f64() * 1000.0).round() / 10.0)),
                            "progress" => (None, Some(f64::from(rng.u8(..=100)))),
                            "rating" => (None, Some(f64::from(rng.u8(..=10)))),
                            "duration" => (None, Some(rng.i64(0..360_000) as f64)),
                            "bool" => (None, Some(f64::from(u8::from(rng.bool())))),
                            "date" => (
                                Some(format!(
                                    "{}-{:02}-{:02}",
                                    rng.u16(2000..2027),
                                    rng.u8(1..13),
                                    rng.u8(1..29)
                                )),
                                None,
                            ),
                            "tier" | "chip" => {
                                (Some(TIERS[rng.usize(..TIERS.len())].to_string()), None)
                            }
                            _ => (Some(WORDS[rng.usize(..WORDS.len())].to_lowercase()), None),
                        };
                        st.execute(
                            "INSERT INTO field_value (game_key, field, source, v_text, v_num, override, fetched_at, as_of)
                             VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6, ?7)",
                            params![
                                key(id),
                                field_id(i),
                                source,
                                text,
                                num,
                                rng.i64(1..NOW),
                                (rng.bool()).then(|| rng.i64(1..NOW))
                            ],
                        )
                        .unwrap();
                    }
                }
            }
            lt.commit().unwrap();
            st.commit().unwrap();
        }
        let ext = BenchExt;
        let reg = Registry::build(&RegistryInputs {
            custom: &[],
            ext: &ext,
        });
        World {
            _dir: dir,
            state,
            pga,
            w,
            lutris,
            reg,
            ext,
            big_cat,
            tags,
            identity_gen: 1,
            bumps: 0,
        }
    }

    fn q(&self) -> QueryConn {
        QueryConn::open(&self.state, &self.pga, Zone::fixed_hours(3)).expect("query connection")
    }

    /// A play epoch bump as a stopped game makes it (one `play_external` write).
    fn bump_play(&mut self) {
        self.bumps += 1;
        let n = self
            .w
            .execute(
                "UPDATE play_external SET fetched_at = ?1 WHERE rowid = (SELECT MIN(rowid) FROM play_external)",
                [self.bumps],
            )
            .unwrap();
        assert_eq!(n, 1, "the play bump wrote no row");
    }

    /// A field epoch bump (one `field_value` write).
    fn bump_field(&mut self) {
        self.bumps += 1;
        let n = self
            .w
            .execute(
                "UPDATE field_value SET fetched_at = ?1 WHERE rowid = (SELECT MIN(rowid) FROM field_value)",
                [self.bumps],
            )
            .unwrap();
        assert_eq!(n, 1, "the field bump wrote no row");
    }

    /// A Favourite toggle on game 1, as Lutris writes it (pga.db changes, no runner or store changes).
    fn toggle_favourite(&mut self) {
        let n = self
            .lutris
            .execute(
                "DELETE FROM games_categories WHERE game_id = 1 AND category_id = ?1",
                [PGA_FAVORITE],
            )
            .unwrap();
        if n == 0 {
            self.lutris
                .execute(
                    "INSERT INTO games_categories (game_id, category_id) VALUES (1, ?1)",
                    [PGA_FAVORITE],
                )
                .unwrap();
        }
    }
}

fn leaf(field: &str, op: &str, value: Value) -> Value {
    json!({"field": field, "op": op, "value": value})
}

fn all(nodes: Vec<Value>) -> String {
    json!({"v": 1, "all": nodes}).to_string()
}

const EVERYTHING: &str = r#"{"v":1,"all":[]}"#;

/// One case: its name, its p95 limit in ms, and a run that returns the measured time (or an error that
/// makes the case fail).
struct Case {
    name: &'static str,
    limit_ms: f64,
}

const CASES: [Case; 17] = [
    Case {
        name: "default_view",
        limit_ms: 30.0,
    },
    Case {
        name: "category_has",
        limit_ms: 30.0,
    },
    Case {
        name: "uncategorized",
        limit_ms: 30.0,
    },
    Case {
        name: "group_by_category",
        limit_ms: 30.0,
    },
    Case {
        name: "counts_200",
        limit_ms: 30.0,
    },
    Case {
        name: "rule_20_nodes",
        limit_ms: 30.0,
    },
    Case {
        name: "facets_8",
        limit_ms: 60.0,
    },
    Case {
        name: "sort_5000",
        limit_ms: 30.0,
    },
    Case {
        name: "pga_rebuild",
        limit_ms: 5.0,
    },
    Case {
        name: "play_one_leaf",
        limit_ms: 30.0,
    },
    Case {
        name: "play_four_leaves",
        limit_ms: 30.0,
    },
    Case {
        name: "meta_five_leaves",
        limit_ms: 30.0,
    },
    Case {
        name: "group_auto_range",
        limit_ms: 30.0,
    },
    Case {
        name: "play_field_build",
        limit_ms: 250.0,
    },
    Case {
        name: "play_rule_after_bump",
        limit_ms: 280.0,
    },
    Case {
        name: "play_rule_after_favourite",
        limit_ms: 30.0,
    },
    Case {
        name: "play_build_with_queries_arriving",
        limit_ms: 30.0,
    },
];

fn full_name(c: &Case) -> String {
    format!("{BENCH}/{}", c.name)
}

/// The case line of the harness contract.
fn line(ok: bool, name: &str, p95_ms: f64, limit_ms: f64, load: &str) -> String {
    format!(
        "{} {name} p95={p95_ms:.2} limit={limit_ms} profile=release load={load}",
        if ok { "ok" } else { "FAIL" }
    )
}

fn load_now() -> String {
    std::fs::read_to_string("/proc/loadavg")
        .ok()
        .and_then(|s| s.split_whitespace().next().map(str::to_string))
        .unwrap_or_else(|| "0".to_string())
}

/// The p95 of 20 runs: the 19th of the sorted times.
fn p95(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    let i = ((v.len() as f64) * 0.95).ceil() as usize;
    v[i.saturating_sub(1).min(v.len() - 1)]
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn clock() -> Arc<dyn Clock> {
    Arc::new(SystemClock::new())
}

/// Prepare and run a rule list; `Err` when the budget ran out or nothing came back.
fn list(w: &World, q: &mut QueryConn, rule: &str, opts: &ListOpts) -> Result<usize, String> {
    let c = q
        .prepare(rule, &w.reg, &w.ext, w.identity_gen, NOW, opts)
        .map_err(|e| e.to_string())?;
    if !c.can_save() || !c.diags.is_empty() {
        return Err(format!("the rule does not compile cleanly: {:?}", c.diags));
    }
    match q.run(&c, opts, &clock()).map_err(|e| e.to_string())? {
        Outcome::Rows { keys, .. } if !keys.is_empty() => Ok(keys.len()),
        Outcome::Rows { .. } => Err("the list is empty".into()),
        Outcome::TooSlow => Err("too slow".into()),
    }
}

fn timed<T>(f: impl FnOnce() -> Result<T, String>) -> Result<Duration, String> {
    let t = Instant::now();
    f()?;
    Ok(t.elapsed())
}

/// The rules of the cases.
fn rule_20_nodes(w: &World) -> String {
    json!({"v": 1, "all": [
        leaf("core.store", "ne", json!("gog")),
        leaf("core.year", "between", json!([1995, 2026])),
        leaf("core.runner", "in", json!(["wine", "linux", "dosbox", "steam"])),
        leaf("core.platform", "in", json!(["Linux", "Windows"])),
        leaf("lutris.hidden", "eq", json!(false)),
        leaf("state.tag", "has_none", json!([w.tags[0]])),
        leaf("state.rating", "is_not_null", Value::Null),
        leaf("core.name", "contains", json!("a")),
        {"any": [
            leaf("lutris.category", "has", json!(w.big_cat)),
            leaf("state.status", "in", json!(["playing", "beaten", "completed"])),
            leaf("core.installed_at", "age_lt", json!({"days": 900})),
            leaf("lutris.favourite", "eq", json!(true)),
            leaf("core.store", "is_null", Value::Null),
        ]},
        {"none": [
            leaf("core.name", "starts_with", json!("Zz")),
            leaf("core.year", "lt", json!(1991)),
            leaf("lutris.uncategorized", "eq", json!(true)),
            leaf("state.completed", "eq", json!(true)),
        ]},
    ]})
    .to_string()
}

fn play_one(_: &World) -> String {
    all(vec![leaf("play.total_seconds", "gt", json!(3600))])
}

/// "never played" or "not played in 90 days", and two more play leaves.
fn play_four(_: &World) -> String {
    json!({"v": 1, "all": [
        {"any": [
            leaf("play.played", "eq", json!(false)),
            leaf("play.last_played", "age_gt", json!({"days": 90})),
        ]},
        leaf("play.total_seconds", "lt", json!(360_000)),
        leaf("play.last_played", "age_lt", json!({"days": 3650})),
    ]})
    .to_string()
}

fn meta_five(_: &World) -> String {
    all(vec![
        leaf(&field_id(0), "gt", json!(10)),
        leaf(&field_id(2), "in", json!(["platinum", "gold", "silver"])),
        leaf(&field_id(3), "ge", json!(2)),
        leaf(&field_id(5), "lt", json!(300_000)),
        leaf(&field_id(7), "gt", json!(5)),
    ])
}

fn facet_rule(w: &World) -> String {
    all(vec![
        leaf("core.runner", "in", json!(["wine", "linux", "steam"])),
        leaf("core.year", "ge", json!(1995)),
        leaf("core.year", "le", json!(2026)),
        leaf("state.tag", "has_none", json!([w.tags[1]])),
    ])
}

const FACET_FIELDS: [&str; 8] = [
    "core.runner",
    "core.platform",
    "core.year",
    "lutris.category",
    "state.tag",
    "state.status",
    "play.total_seconds",
    "x.lco.bench.f03",
];

/// One timed run of a case; the setup steps that must not count (the bumps) run before the clock starts.
fn run_once(case: &str, w: &mut World, q: &mut QueryConn) -> Result<Duration, String> {
    let default = ListOpts::default();
    match case {
        "default_view" => timed(|| list(w, q, EVERYTHING, &default)),
        "category_has" => {
            let r = all(vec![leaf("lutris.category", "has", json!(w.big_cat))]);
            timed(|| list(w, q, &r, &default))
        }
        "uncategorized" => {
            let r = all(vec![leaf("lutris.uncategorized", "eq", json!(true))]);
            timed(|| list(w, q, &r, &default))
        }
        "group_by_category" => timed(|| {
            let c = q
                .prepare(EVERYTHING, &w.reg, &w.ext, w.identity_gen, NOW, &default)
                .map_err(|e| e.to_string())?;
            match q
                .groups(&c, "lutris.category", &w.reg, &w.ext, &default, &clock())
                .map_err(|e| e.to_string())?
            {
                Timed::Done(g) if g.groups.len() > 100 => Ok(()),
                Timed::Done(g) => Err(format!("{} groups", g.groups.len())),
                Timed::TooSlow => Err("too slow".into()),
            }
        }),
        "counts_200" => timed(|| {
            q.refresh(w.identity_gen).map_err(|e| e.to_string())?;
            let c = q.collection_counts(false).map_err(|e| e.to_string())?;
            if c.categories.len() == CATEGORIES as usize {
                Ok(())
            } else {
                Err(format!("{} category counts", c.categories.len()))
            }
        }),
        "rule_20_nodes" => {
            let r = rule_20_nodes(w);
            timed(|| list(w, q, &r, &default))
        }
        "facets_8" => {
            let r = facet_rule(w);
            timed(|| {
                q.refresh(w.identity_gen).map_err(|e| e.to_string())?;
                match q
                    .facets(
                        &r,
                        &FACET_FIELDS,
                        None,
                        &w.reg,
                        &w.ext,
                        NOW,
                        &default,
                        &clock(),
                    )
                    .map_err(|e| e.to_string())?
                {
                    Timed::Done(f) if f.len() == FACET_FIELDS.len() => Ok(()),
                    Timed::Done(f) => Err(format!("{} facets", f.len())),
                    Timed::TooSlow => Err("too slow".into()),
                }
            })
        }
        "sort_5000" => {
            let opts = ListOpts {
                show_hidden: true,
                sort: Some(Sort::new("core.name", false).resolve(&w.reg)),
                ..ListOpts::default()
            };
            timed(|| match list(w, q, EVERYTHING, &opts)? {
                n if n == GAMES as usize => Ok(()),
                n => Err(format!("{n} rows, not {GAMES}")),
            })
        }
        "pga_rebuild" => {
            // the identity epoch moves (as after a scan that wrote), so the four pga tables are copied
            w.identity_gen += 1;
            let before = q.stats().pga_builds;
            let d = timed(|| q.refresh(w.identity_gen).map_err(|e| e.to_string()))?;
            if q.stats().pga_builds == before + 1 {
                Ok(d)
            } else {
                Err("the pga tables were not copied".into())
            }
        }
        "play_one_leaf" => {
            let r = play_one(w);
            timed(|| list(w, q, &r, &default))
        }
        "play_four_leaves" => {
            let r = play_four(w);
            timed(|| list(w, q, &r, &default))
        }
        "meta_five_leaves" => {
            let r = meta_five(w);
            timed(|| list(w, q, &r, &default))
        }
        "group_auto_range" => timed(|| {
            let c = q
                .prepare(EVERYTHING, &w.reg, &w.ext, w.identity_gen, NOW, &default)
                .map_err(|e| e.to_string())?;
            match q
                .groups(&c, &field_id(0), &w.reg, &w.ext, &default, &clock())
                .map_err(|e| e.to_string())?
            {
                Timed::Done(g) if g.ranges && g.groups.len() > 2 => Ok(()),
                Timed::Done(g) => Err(format!(
                    "ranges {} with {} groups",
                    g.ranges,
                    g.groups.len()
                )),
                Timed::TooSlow => Err("too slow".into()),
            }
        }),
        "play_field_build" => {
            w.bump_play();
            w.bump_field();
            q.refresh(w.identity_gen).map_err(|e| e.to_string())?;
            let before = q.stats();
            let needs = lco_rules::Needs {
                play: true,
                field: true,
            };
            let d = timed(|| q.ensure(needs, &w.reg, &w.ext).map_err(|e| e.to_string()))?;
            let after = q.stats();
            if after.play_builds == before.play_builds + 1
                && after.field_builds == before.field_builds + 1
            {
                Ok(d)
            } else {
                Err("t_play and t_field_best were not both built".into())
            }
        }
        "play_rule_after_bump" => {
            w.bump_play();
            let r = play_one(w);
            let before = q.stats().play_builds;
            let d = timed(|| list(w, q, &r, &default))?;
            if q.stats().play_builds == before + 1 {
                Ok(d)
            } else {
                Err("t_play was not rebuilt after the bump".into())
            }
        }
        "play_rule_after_favourite" => {
            // also the 30 ms half of rules_play_gen_stable_on_flag_write: a flag write copies the pga
            // tables and never rebuilds t_play
            w.toggle_favourite();
            let r = play_one(w);
            let before = q.stats();
            let d = timed(|| list(w, q, &r, &default))?;
            let after = q.stats();
            if after.pga_builds == before.pga_builds + 1 && after.play_builds == before.play_builds
            {
                Ok(d)
            } else {
                Err(format!(
                    "pga copies {} (want 1), t_play builds {} (want 0)",
                    after.pga_builds - before.pga_builds,
                    after.play_builds - before.play_builds
                ))
            }
        }
        _ => Err(format!("no such case {case}")),
    }
}

/// `play_build_with_queries_arriving` (9): a query thread in the shape spec 9 gives `lco-query` (the real
/// one is the ui agent's): a request whose rule needs `t_play` after a play bump starts the build; three
/// more requests arrive while it runs; the build is never cancelled, then only the newest request runs. The
/// value is the time from the end of the build to the newest result (the limit is "build time + 30 ms",
/// so this part must stay under 30 ms); a run in which a request other than the newest ran, or in which
/// the three did not arrive during the build, fails.
fn queries_arriving(w: &mut World, runs: usize) -> Result<Vec<f64>, String> {
    enum Msg {
        Rule(u32, String),
        Stop,
    }
    enum Reply {
        Building,
        Done {
            id: u32,
            ran: u32,
            queued_after_build: u32,
            after_build: Duration,
        },
        Error(String),
    }
    let state = w.state.clone();
    let pga = w.pga.clone();
    let (to_q, from_ui) = mpsc::channel::<Msg>();
    let (to_ui, from_q) = mpsc::channel::<Reply>();
    let worker = std::thread::Builder::new()
        .name("lco-query".into())
        .spawn(move || {
            let ext = BenchExt;
            let reg = Registry::build(&RegistryInputs {
                custom: &[],
                ext: &ext,
            });
            let mut q = QueryConn::open(&state, &pga, Zone::fixed_hours(3)).unwrap();
            let opts = ListOpts::default();
            q.refresh(1).unwrap();
            while let Ok(Msg::Rule(mut id, mut rule)) = from_ui.recv() {
                let c = lco_rules::compile(
                    &rule,
                    &reg,
                    &lco_rules::CompileCtx {
                        zone: q.zone(),
                        now: NOW,
                        ids: &lco_rules::Ids::load(q.conn()).unwrap(),
                    },
                );
                let _ = to_ui.send(Reply::Building);
                // the build runs to its end; requests queue meanwhile
                if let Err(e) = q.ensure(c.needs, &reg, &ext) {
                    let _ = to_ui.send(Reply::Error(e.to_string()));
                    continue;
                }
                let t = Instant::now();
                let mut queued = 0;
                loop {
                    match from_ui.try_recv() {
                        Ok(Msg::Rule(i, r)) => {
                            id = i;
                            rule = r;
                            queued += 1;
                        }
                        Ok(Msg::Stop) => return,
                        Err(_) => break,
                    }
                }
                let reply = match q.prepare(&rule, &reg, &ext, 1, NOW, &opts) {
                    Ok(c) => {
                        match q.run(&c, &opts, &(Arc::new(SystemClock::new()) as Arc<dyn Clock>)) {
                            Ok(Outcome::Rows { .. }) => Reply::Done {
                                id,
                                ran: 1,
                                queued_after_build: queued,
                                after_build: t.elapsed(),
                            },
                            Ok(Outcome::TooSlow) => Reply::Error("too slow".into()),
                            Err(e) => Reply::Error(e.to_string()),
                        }
                    }
                    Err(e) => Reply::Error(e.to_string()),
                };
                let _ = to_ui.send(reply);
            }
        })
        .map_err(|e| e.to_string())?;
    let mut times = Vec::new();
    let mut result = Ok(());
    for run in 0..runs {
        w.bump_play();
        let base = 10 * run as u32;
        to_q.send(Msg::Rule(base, play_one(w))).unwrap();
        match from_q.recv() {
            Ok(Reply::Building) => {}
            _ => {
                result = Err("the query thread did not start the build".to_string());
                break;
            }
        }
        for (i, r) in [play_four(w), meta_five(w), play_one(w)]
            .into_iter()
            .enumerate()
        {
            to_q.send(Msg::Rule(base + 1 + i as u32, r)).unwrap();
        }
        match from_q.recv() {
            Ok(Reply::Done {
                id,
                ran,
                queued_after_build,
                after_build,
            }) => {
                if id != base + 3 || ran != 1 {
                    result = Err(format!("request {id} ran, not the newest ({})", base + 3));
                    break;
                }
                if queued_after_build != 3 {
                    result = Err(format!(
                        "{queued_after_build} of 3 requests had arrived when the build ended"
                    ));
                    break;
                }
                times.push(ms(after_build));
            }
            Ok(Reply::Error(e)) => {
                result = Err(e);
                break;
            }
            _ => {
                result = Err("no reply from the query thread".into());
                break;
            }
        }
    }
    let _ = to_q.send(Msg::Stop);
    drop(to_q);
    let _ = worker.join();
    result.map(|()| times)
}

fn measure(case: &Case, w: &mut World, q: &mut QueryConn) -> Result<f64, String> {
    if case.name == "play_build_with_queries_arriving" {
        let mut v = queries_arriving(w, RUNS + 1)?;
        v.remove(0); // the untimed first run
        return Ok(p95(v));
    }
    run_once(case.name, w, q)?; // untimed: statement cache, pages
    let mut v = Vec::with_capacity(RUNS);
    for _ in 0..RUNS {
        v.push(ms(run_once(case.name, w, q)?));
    }
    Ok(p95(v))
}

fn main() {
    let args: Vec<String> = std::env::args()
        .skip(1)
        .filter(|a| a != "--bench")
        .collect();
    let list_only = args.iter().any(|a| a == "--list");
    let filter = args
        .iter()
        .find(|a| !a.starts_with("--"))
        .cloned()
        .unwrap_or_default();
    let picked: Vec<&Case> = CASES
        .iter()
        .filter(|c| full_name(c).starts_with(&filter))
        .collect();
    if picked.is_empty() {
        println!("no bench matched {filter}");
        std::process::exit(2);
    }
    if list_only {
        for c in &picked {
            println!("{}", full_name(c));
        }
        return;
    }
    if std::env::var("LCO_BENCH_FAKE").as_deref() == Ok("1") {
        let c = picked[0];
        println!(
            "{}",
            line(true, &full_name(c), 0.0, c.limit_ms, &load_now())
        );
        return;
    }
    if cfg!(debug_assertions) {
        println!("{BENCH}: not a release build (debug_assertions are on): nothing measured");
        std::process::exit(1);
    }
    let whole = picked.len() == CASES.len();
    let t = Instant::now();
    let mut w = World::build();
    eprintln!(
        "{BENCH}: fixture built in {:.0} ms ({GAMES} games, {CATEGORIES} categories, {} field_value rows)",
        ms(t.elapsed()),
        w.w.query_row("SELECT COUNT(*) FROM field_value", [], |r| r
            .get::<_, i64>(0))
            .unwrap_or(0)
    );
    let mut q = w.q();
    // the tables every query case reads are built before the cases (their build has its own cases)
    if let Err(e) = q.refresh(w.identity_gen).map(|_| ()).and_then(|()| {
        q.ensure(
            lco_rules::Needs {
                play: true,
                field: true,
            },
            &w.reg,
            &w.ext,
        )
    }) {
        println!("{BENCH}: the fixture tables did not build: {e}");
        std::process::exit(1);
    }
    let mut failed = false;
    for c in picked {
        match measure(c, &mut w, &mut q) {
            Ok(p) => {
                let ok = p < c.limit_ms;
                failed |= !ok;
                println!("{}", line(ok, &full_name(c), p, c.limit_ms, &load_now()));
            }
            Err(e) => {
                failed = true;
                eprintln!("{}: {e}", full_name(c));
                println!(
                    "{}",
                    line(false, &full_name(c), 0.0, c.limit_ms, &load_now())
                );
            }
        }
    }
    if failed {
        std::process::exit(1);
    }
    if whole {
        println!("PASS {BENCH}");
    }
}
