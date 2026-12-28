//! The metadata service and the cache, without processes: a scripted source behind the same
//! trait, an in-memory cache, and a fixed clock.
#![allow(clippy::cloned_ref_to_slice_refs)]

mod common;
use common::age_file;
use lco_ext::cache::{self, Cache, HttpEntry, Lookup};
use lco_ext::merge::FieldValue;
use lco_ext::metadata::{self, Options, get_game};
use lco_ext::registry::{
    FieldRegistry, GameRef, MetaAnswer, MetaRequest, MetadataSource, SourceError,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

type Script = dyn Fn(&MetaRequest) -> Result<MetaAnswer, SourceError> + Send + Sync;

struct Scripted {
    id: &'static str,
    prio: i64,
    fields: Vec<&'static str>,
    wants_id: Option<&'static str>,
    provides: Vec<&'static str>,
    roles: Vec<&'static str>,
    available: AtomicBool,
    /// Listed in `t_source_prio` (an extension that is on). An extension that is on but needs
    /// setup is listed and not available; one that is off is neither.
    listed: AtomicBool,
    calls: AtomicUsize,
    neg: i64,
    script: Mutex<Box<Script>>,
}

impl Scripted {
    fn new(id: &'static str, prio: i64, fields: &[&'static str]) -> Arc<Scripted> {
        Arc::new(Scripted {
            id,
            prio,
            fields: fields.to_vec(),
            wants_id: None,
            provides: vec![],
            roles: vec![],
            available: AtomicBool::new(true),
            listed: AtomicBool::new(true),
            calls: AtomicUsize::new(0),
            neg: 86_400,
            script: Mutex::new(Box::new(|_| Err(SourceError::NotFound))),
        })
    }
    fn set(
        &self,
        f: impl Fn(&MetaRequest) -> Result<MetaAnswer, SourceError> + Send + Sync + 'static,
    ) {
        *self.script.lock().unwrap() = Box::new(f);
    }
    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl MetadataSource for Scripted {
    fn id(&self) -> &str {
        self.id
    }
    fn priority(&self) -> i64 {
        self.prio
    }
    fn ttl_s(&self) -> i64 {
        100
    }
    fn negative_ttl_s(&self) -> i64 {
        self.neg
    }
    fn fields(&self) -> Vec<String> {
        self.fields.iter().map(|s| s.to_string()).collect()
    }
    fn provides_ids(&self) -> Vec<String> {
        self.provides.iter().map(|s| s.to_string()).collect()
    }
    fn media_roles(&self) -> Vec<String> {
        self.roles.iter().map(|s| s.to_string()).collect()
    }
    fn match_ids(&self) -> Vec<String> {
        self.wants_id.iter().map(|s| s.to_string()).collect()
    }
    fn wants(&self, _: &GameRef, known: &BTreeMap<String, String>) -> bool {
        self.wants_id.is_none_or(|k| known.contains_key(k))
    }
    fn available(&self) -> bool {
        self.available.load(Ordering::SeqCst)
    }
    fn published_priority(&self) -> Option<i64> {
        self.listed.load(Ordering::SeqCst).then_some(self.prio)
    }
    fn fetch(&self, r: &MetaRequest, _: Option<&AtomicBool>) -> Result<MetaAnswer, SourceError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        (self.script.lock().unwrap())(r)
    }
}

fn answer(fields: &[(&str, Value)]) -> MetaAnswer {
    let mut a = MetaAnswer::default();
    for (k, v) in fields {
        a.fields.insert(
            k.to_string(),
            FieldValue {
                value: v.clone(),
                ..Default::default()
            },
        );
    }
    a
}

fn game() -> GameRef {
    GameRef {
        key: "g1-00000000000000a1".into(),
        name: "Tetris".into(),
        slug: "tetris".into(),
        ..Default::default()
    }
}

fn run(
    srcs: &[Arc<Scripted>],
    cache: &Cache,
    g: &GameRef,
    now: i64,
    network: bool,
) -> metadata::GameMeta {
    let v: Vec<Arc<dyn MetadataSource>> = srcs
        .iter()
        .map(|s| s.clone() as Arc<dyn MetadataSource>)
        .collect();
    get_game(
        &v,
        cache,
        &FieldRegistry::new(),
        g,
        &[],
        Options { network, now },
        None,
    )
}

fn state(m: &metadata::GameMeta, src: &str) -> &'static str {
    m.status.iter().find(|s| s.source == src).unwrap().state
}

#[test]
fn a_local_source_that_had_nothing_is_asked_again_soon() {
    // the built-in Lutris source: nothing known yet, then the game is played
    use lco_ext::metadata::{LutrisFacts, LutrisSource};
    let facts = Arc::new(Mutex::new(None::<LutrisFacts>));
    let f2 = facts.clone();
    let src: Arc<dyn MetadataSource> = Arc::new(LutrisSource {
        lookup: Arc::new(move |_| f2.lock().unwrap().clone()),
    });
    let cache = Cache::open_memory().unwrap();
    let mut g = game();
    g.ids.insert("lutris_id".into(), "7".into());
    let go = |now| {
        get_game(
            &[src.clone()],
            &cache,
            &FieldRegistry::new(),
            &g,
            &[],
            Options { network: true, now },
            None,
        )
    };
    let m = go(1000);
    assert!(m.fields.is_empty());
    *facts.lock().unwrap() = Some(LutrisFacts {
        playtime_hours: 2.0,
        lastplayed: Some(1_700_000_000),
    });
    // inside the 30 s the "nothing" is still remembered
    assert!(go(1010).fields.is_empty());
    // after it, the playtime shows (before: a whole day of "no playtime")
    let m = go(1040);
    assert_eq!(m.fields["playtime"].display, "2 h");
}

#[test]
fn an_empty_or_all_invalid_answer_never_replaces_a_good_one() {
    let cache = Cache::open_memory().unwrap();
    let s = Scripted::new("src", 50, &["genre", "developer"]);
    s.set(|_| Ok(answer(&[("genre", json!(["RPG"]))])));
    let g = game();
    let m = run(&[s.clone()], &cache, &g, 1000, true);
    assert_eq!(m.fields["genre"].display, "RPG");
    assert_eq!(state(&m, "src"), "fresh");
    // after the ttl: an empty answer
    s.set(|_| Ok(MetaAnswer::default()));
    let m = run(&[s.clone()], &cache, &g, 1200, true);
    assert_eq!(m.fields["genre"].display, "RPG", "the saved value stays");
    assert_eq!(state(&m, "src"), "stale");
    assert!(m.fields["genre"].stale);
    // an answer whose only field is invalid for its kind (a string where a list is needed)
    s.set(|_| Ok(answer(&[("genre", json!(12))])));
    let m = run(&[s.clone()], &cache, &g, 1600, true); // past the retry delay of the empty try
    assert_eq!(m.fields["genre"].display, "RPG");
    assert_eq!(state(&m, "src"), "stale");
    // and a source that never had a value and gives nothing usable is "not found", not "fresh"
    let other = Scripted::new("o", 40, &["genre"]);
    other.set(|_| Ok(answer(&[("genre", json!(12))])));
    let m = run(&[other.clone()], &cache, &game_b(), 1000, true);
    assert_eq!(state(&m, "o"), "not_found");
}

#[test]
fn a_stale_value_is_not_asked_for_again_right_after_a_failed_or_empty_try() {
    let cache = Cache::open_memory().unwrap();
    let s = Scripted::new("src", 50, &["genre"]);
    s.set(|_| Ok(answer(&[("genre", json!(["RPG"]))])));
    let g = game();
    run(&[s.clone()], &cache, &g, 1000, true);
    assert_eq!(s.calls(), 1);
    // past the ttl the source answers nothing: one call, then the saved value is shown
    // without calling again for a while
    s.set(|_| Ok(MetaAnswer::default()));
    run(&[s.clone()], &cache, &g, 1200, true);
    assert_eq!(s.calls(), 2);
    for t in [1201, 1210, 1400] {
        let m = run(&[s.clone()], &cache, &g, t, true);
        assert_eq!(m.fields["genre"].display, "RPG");
        assert_eq!(state(&m, "src"), "stale");
        assert!(m.fields["genre"].stale);
    }
    assert_eq!(s.calls(), 2, "quick lookups do not call the source");
    // after the retry delay it is asked again, and a source that is down is held off the same way
    s.set(|_| Err(SourceError::Unavailable("down".into())));
    run(&[s.clone()], &cache, &g, 1600, true);
    assert_eq!(s.calls(), 3);
    run(&[s.clone()], &cache, &g, 1610, true);
    assert_eq!(s.calls(), 3);
    // a good answer ends the hold
    s.set(|_| Ok(answer(&[("genre", json!(["Action"]))])));
    let m = run(&[s.clone()], &cache, &g, 1950, true);
    assert_eq!(m.fields["genre"].display, "Action");
    assert_eq!(s.calls(), 4);
    // a changed setting expires the answers and clears the hold at once
    s.set(|_| Ok(MetaAnswer::default()));
    run(&[s.clone()], &cache, &g, 2100, true);
    assert_eq!(s.calls(), 5);
    cache.expire_answers("src", 2101);
    run(&[s.clone()], &cache, &g, 2102, true);
    assert_eq!(s.calls(), 6, "a setting change retries without waiting");
}

fn game_b() -> GameRef {
    GameRef {
        key: "g1-00000000000000b2".into(),
        name: "Other".into(),
        ..Default::default()
    }
}

#[test]
fn a_source_that_is_off_still_shows_what_it_saved() {
    let cache = Cache::open_memory().unwrap();
    let s = Scripted::new("src", 50, &["genre"]);
    s.set(|_| Ok(answer(&[("genre", json!(["RPG"]))])));
    let g = game();
    run(&[s.clone()], &cache, &g, 1000, true);
    // the extension crash-loops and is turned off
    s.available.store(false, Ordering::SeqCst);
    let calls = s.calls();
    let m = run(&[s.clone()], &cache, &g, 5000, true);
    assert_eq!(m.fields["genre"].display, "RPG");
    assert!(m.fields["genre"].stale);
    assert_eq!(state(&m, "src"), "stale");
    assert!(m.status[0].message.contains("off"), "{:?}", m.status);
    assert_eq!(s.calls(), calls, "an extension that is off is not asked");
    // a game it never saved: skipped
    let m = run(&[s.clone()], &cache, &game_b(), 5000, true);
    assert_eq!(state(&m, "src"), "skipped");
}

#[test]
fn values_know_when_they_were_fetched() {
    let cache = Cache::open_memory().unwrap();
    let s = Scripted::new("src", 50, &["genre"]);
    s.set(|_| {
        let mut a = answer(&[("genre", json!(["RPG"]))]);
        a.fields.get_mut("genre").unwrap().as_of = Some(42);
        Ok(a)
    });
    let g = game();
    let m = run(&[s.clone()], &cache, &g, 1000, true);
    assert_eq!(m.fields["genre"].fetched_at, Some(1000));
    // later, from the cache: still the time it was fetched, as_of is the source's own claim
    let m = run(&[s.clone()], &cache, &g, 1050, false);
    assert_eq!(m.fields["genre"].fetched_at, Some(1000));
    assert_eq!(m.fields["genre"].as_of, Some(42));
    assert_eq!(
        lco_ext::merge::age_text(1050 + 3 * 86_400, 1000),
        "3 days ago"
    );
    assert_eq!(lco_ext::merge::age_text(1030, 1000), "just now");
}

#[test]
fn every_answer_shown_reaches_the_sink_a_cached_one_only_with_the_network_on() {
    // The host keeps `field_value` in step with what the Details page shows (spec 8.1, 5.4):
    // a fresh answer, and a saved one the worker's lookup shows (cached or stale), with the
    // registry's kinds and the time the source gave it, for every source the rule engine counts
    // (listed in `t_source_prio`), also one that needs setup. The UI thread's cache-only lookup
    // and a source that is off pass nothing.
    use lco_ext::metadata::{Came, get_game_with};
    let tier = "x.dev.example.thing.tier";
    let m = lco_ext::manifest::check_str(
        "id = \"dev.example.thing\"\nname = \"Thing\"\nversion = \"1.0.0\"\napi = \"1\"\n\
         kinds = [\"metadata\"]\n[run]\ncommand = [\"python3\", \"main.py\"]\n\
         [metadata]\nfields = [\"x.dev.example.thing.tier\"]\n\
         [[field]]\nid = \"tier\"\nlabel = \"Tier\"\nkind = \"tier\"\nfilterable = true\n",
        None,
    )
    .manifest
    .unwrap();
    let mut with_tier = FieldRegistry::new();
    with_tier.register_extension(&m);
    assert_eq!(with_tier.get(tier).unwrap().kind, "tier");
    let cache = Cache::open_memory().unwrap();
    let s = Scripted::new("src", 50, &["genre", tier]);
    s.set(move |_| Ok(answer(&[("genre", json!(["RPG"])), (tier, json!("Gold"))])));
    let v: Vec<Arc<dyn MetadataSource>> = vec![s.clone()];
    let g = game();
    /// (source, how it came, kind of `genre`, kind of the tier field)
    type Heard = (String, Came, Option<String>, Option<String>);
    let heard: Mutex<Vec<Heard>> = Mutex::new(vec![]);
    let go = |reg: &FieldRegistry, now: i64, network: bool| {
        let sink = |src: &str, a: &MetaAnswer, came: Came| {
            let kind = |f: &str| a.fields.get(f).and_then(|v| v.kind.clone());
            heard
                .lock()
                .unwrap()
                .push((src.to_string(), came, kind("genre"), kind(tier)));
        };
        let meta = get_game_with(
            &v,
            &cache,
            reg,
            &g,
            &[],
            Options { network, now },
            None,
            Some(&sink),
        );
        (std::mem::take(&mut *heard.lock().unwrap()), meta)
    };
    let genre_kind = FieldRegistry::new().get("genre").map(|f| f.kind.clone());
    assert!(genre_kind.is_some());
    // fetched (the tier field is not registered yet: the source's shape decides its kind)
    let (first, _) = go(&FieldRegistry::new(), 1000, true);
    assert_eq!(
        first,
        vec![(
            "src".to_string(),
            Came::Fresh,
            genre_kind.clone(),
            Some("text".into())
        )]
    );
    // the UI thread's look, from the cache only: nothing
    assert_eq!(go(&with_tier, 1050, false).0, vec![]);
    // the worker's look inside the ttl: the saved answer, with the kinds of the registry of now
    // and the time it was fetched; the source is not asked again
    let (cached, meta) = go(&with_tier, 1050, true);
    assert_eq!(
        cached,
        vec![(
            "src".to_string(),
            Came::Cached { fetched_at: 1000 },
            genre_kind.clone(),
            Some("tier".into())
        )]
    );
    assert_eq!(state(&meta, "src"), "cached");
    assert_eq!(s.calls(), 1);
    // past the ttl the source is down: the saved value is shown stale, and passed as cached
    s.set(|_| Err(SourceError::Unavailable("down".into())));
    let (stale, meta) = go(&with_tier, 1200, true);
    assert_eq!(s.calls(), 2);
    assert_eq!(stale.len(), 1, "{stale:?}");
    assert_eq!(stale[0].1, Came::Cached { fetched_at: 1000 });
    assert_eq!(state(&meta, "src"), "stale");
    // past the retry delay it answers again: only the fresh answer is passed
    s.set(move |_| Ok(answer(&[("genre", json!(["Action"]))])));
    let (again, _) = go(&with_tier, 1600, true);
    assert_eq!(s.calls(), 3);
    assert_eq!(
        again,
        vec![("src".to_string(), Came::Fresh, genre_kind.clone(), None)]
    );
    // a source that is on but needs setup (a required setting or key is missing): not asked,
    // its saved value shown stale and passed, since its fields still count in rules
    s.available.store(false, Ordering::SeqCst);
    let (setup, meta) = go(&with_tier, 1650, true);
    assert_eq!(
        setup,
        vec![(
            "src".to_string(),
            Came::Cached { fetched_at: 1600 },
            genre_kind.clone(),
            None
        )]
    );
    assert_eq!(s.calls(), 3, "not asked");
    assert_eq!(meta.fields["genre"].display, "Action");
    assert!(meta.fields["genre"].stale);
    assert_eq!(
        go(&with_tier, 1650, false).0,
        vec![],
        "the UI thread's look"
    );
    // a source that is off: what it saved still shows, but is not passed
    s.listed.store(false, Ordering::SeqCst);
    assert_eq!(go(&with_tier, 1650, true).0, vec![]);
    let m = run(&[s.clone()], &cache, &g, 1650, true);
    assert_eq!(m.fields["genre"].display, "Action");
}

#[test]
fn a_source_the_rule_engine_does_not_count_ranks_at_zero() {
    // Spec 5.4: after a disable, rules, facets and badges agree with the Details page. The rule
    // engine ranks the stored values of a source that is not in `t_source_prio` at 0 (lco-rules
    // `t_field_best` and `best_value`), so the Details page does too: the saved value of an
    // extension that is off still shows, marked stale, but loses to a source that is on, even one
    // of a lower priority; its media come last. While it is on but needs setup it keeps its
    // priority, as in `t_source_prio`.
    let cache = Cache::open_memory().unwrap();
    let mut hi = Scripted::new("hi", 80, &["genre"]);
    let mut lo = Scripted::new("lo", 20, &["genre"]);
    Arc::get_mut(&mut hi).unwrap().roles = vec!["cover"];
    Arc::get_mut(&mut lo).unwrap().roles = vec!["cover"];
    let with_cover = |v: &'static str, url: &'static str| {
        move |_: &MetaRequest| {
            let mut a = answer(&[("genre", json!([v]))]);
            a.media.insert("cover".into(), vec![json!({ "url": url })]);
            Ok(a)
        }
    };
    hi.set(with_cover("RPG", "https://hi.example/c.png"));
    lo.set(with_cover("Action", "https://lo.example/c.png"));
    let g = game();
    let both = [hi.clone(), lo.clone()];
    let winner = |m: &metadata::GameMeta| {
        let f = &m.fields["genre"];
        let covers: Vec<String> = m.media["cover"].iter().map(|i| i.source.clone()).collect();
        (f.source.clone(), f.display.clone(), f.stale, covers)
    };
    let on = (
        "hi".to_string(),
        "RPG".to_string(),
        false,
        vec!["hi".to_string(), "lo".to_string()],
    );
    assert_eq!(winner(&run(&both, &cache, &g, 1000, true)), on);
    // needs setup: not asked, shown stale, still ranked by its priority
    hi.available.store(false, Ordering::SeqCst);
    let m = run(&both, &cache, &g, 1010, true);
    assert_eq!(
        winner(&m),
        (on.0.clone(), on.1.clone(), true, on.3.clone()),
        "{:?}",
        m.status
    );
    // off: its saved value is still there (stale), but the source that is on wins
    hi.listed.store(false, Ordering::SeqCst);
    for network in [true, false] {
        let m = run(&both, &cache, &g, 1020, network);
        assert_eq!(
            winner(&m),
            (
                "lo".to_string(),
                "Action".to_string(),
                false,
                vec!["lo".to_string(), "hi".to_string()]
            ),
            "network {network}"
        );
        assert_eq!(
            m.fields["genre"].others,
            vec![("hi".to_string(), "RPG".to_string())]
        );
    }
    // a source that is off and alone still shows what it saved
    let m = run(&[hi.clone()], &cache, &g, 1030, true);
    assert_eq!(
        (m.fields["genre"].display.as_str(), m.fields["genre"].stale),
        ("RPG", true)
    );
    // on again: it wins again
    hi.available.store(true, Ordering::SeqCst);
    hi.listed.store(true, Ordering::SeqCst);
    assert_eq!(winner(&run(&both, &cache, &g, 1040, true)), on);
}

#[test]
fn a_source_cannot_relabel_a_core_field() {
    let cache = Cache::open_memory().unwrap();
    let s = Scripted::new("src", 50, &["playtime"]);
    s.set(|_| {
        let mut a = answer(&[("playtime", json!("a lot"))]);
        a.fields.get_mut("playtime").unwrap().kind = Some("text".into());
        Ok(a)
    });
    let m = run(&[s.clone()], &cache, &game(), 1000, true);
    assert!(
        !m.fields.contains_key("playtime"),
        "{:?}",
        m.fields.get("playtime")
    );
    // a right value is shown as the registry's kind even when the source says another
    s.set(|_| {
        let mut a = answer(&[("playtime", json!(3600))]);
        a.fields.get_mut("playtime").unwrap().kind = Some("text".into());
        Ok(a)
    });
    let m = run(&[s.clone()], &cache, &game_b(), 1000, true);
    assert_eq!(m.fields["playtime"].kind, "duration");
    assert_eq!(m.fields["playtime"].display, "1 h");
}

#[test]
fn an_id_producer_runs_before_a_consumer_that_ranks_above_it() {
    let cache = Cache::open_memory().unwrap();
    let mut protondb = Scripted::new("protondb", 50, &["protondb_tier"]);
    Arc::get_mut(&mut protondb).unwrap().wants_id = Some("steam_appid");
    protondb.set(|r| {
        assert_eq!(r.known["steam_appid"], "1003590");
        Ok(answer(&[("protondb_tier", json!("gold"))]))
    });
    let mut matcher = Scripted::new("matcher", 20, &["genre"]);
    Arc::get_mut(&mut matcher).unwrap().provides = vec!["steam_appid"];
    matcher.set(|_| {
        let mut a = answer(&[("genre", json!(["Puzzle"]))]);
        a.ids.insert("steam_appid".into(), "1003590".into());
        Ok(a)
    });
    let m = run(
        &[protondb.clone(), matcher.clone()],
        &cache,
        &game(),
        1000,
        true,
    );
    assert_eq!(m.fields["protondb_tier"].display, "Gold");
    assert_eq!(m.ids["steam_appid"], "1003590");
    assert_eq!(state(&m, "protondb"), "fresh");
    // a consumer that never gets its id is skipped once, not looped
    let m = run(&[protondb.clone()], &cache, &game_b(), 1000, true);
    assert_eq!(state(&m, "protondb"), "skipped");
}

#[test]
fn only_declared_well_formed_ids_are_taken_and_a_changed_id_asks_again() {
    let cache = Cache::open_memory().unwrap();
    let mut s = Scripted::new("src", 50, &["genre"]);
    Arc::get_mut(&mut s).unwrap().provides = vec!["hltb_id"];
    Arc::get_mut(&mut s).unwrap().wants_id = Some("steam_appid");
    s.set(|_| {
        let mut a = answer(&[("genre", json!(["RPG"]))]);
        a.ids.insert("hltb_id".into(), "4711".into());
        a.ids.insert("steam_appid".into(), "666".into()); // not listed in `ids`
        a.ids.insert("igdb_id".into(), "55".into()); // well formed, new to the game, not listed
        a.ids.insert("lutris_id".into(), "1".into()); // never from a source
        a.ids.insert("Bad Name!".into(), "x".into());
        a.ids.insert("hltb_id2".into(), "y".repeat(500));
        Ok(a)
    });
    let mut g = game();
    g.ids.insert("steam_appid".into(), "100".into());
    // a source further down that matches on the id the first one may not publish
    let mut c = Scripted::new("consumer", 10, &["developer"]);
    Arc::get_mut(&mut c).unwrap().wants_id = Some("igdb_id");
    c.set(|_| Ok(answer(&[("developer", json!("Somebody"))])));
    let m = run(&[s.clone(), c.clone()], &cache, &g, 1000, true);
    assert!(
        !m.ids.contains_key("igdb_id"),
        "an id the source did not declare is not taken: {:?}",
        m.ids
    );
    assert_eq!(c.calls(), 0, "the next source never sees an undeclared id");
    assert_eq!(m.ids["hltb_id"], "4711");
    assert_eq!(
        m.ids["steam_appid"], "100",
        "the game's own id is not replaced"
    );
    assert!(!m.ids.contains_key("lutris_id") && !m.ids.contains_key("Bad Name!"));
    assert!(!m.ids.contains_key("hltb_id2"));
    // same ids, still fresh: one call; a corrected steam_appid is a new question
    run(&[s.clone()], &cache, &g, 1010, true);
    assert_eq!(s.calls(), 1);
    g.ids.insert("steam_appid".into(), "200".into());
    run(&[s.clone()], &cache, &g, 1020, true);
    assert_eq!(s.calls(), 2, "the key covers the ids the source matches on");
}

#[test]
fn an_answer_built_from_an_old_web_copy_is_shown_but_asked_again() {
    let cache = Cache::open_memory().unwrap();
    let s = Scripted::new("src", 50, &["genre"]);
    s.set(|_| {
        let mut a = answer(&[("genre", json!(["RPG"]))]);
        a.from_stale_http = true;
        Ok(a)
    });
    let g = game();
    let m = run(&[s.clone()], &cache, &g, 1000, true);
    assert_eq!(m.fields["genre"].display, "RPG");
    assert!(m.fields["genre"].stale);
    assert_eq!(state(&m, "src"), "stale");
    // not fresh for 100 s: the next look asks again
    s.set(|_| Ok(answer(&[("genre", json!(["Action"]))])));
    let m = run(&[s.clone()], &cache, &g, 1001, true);
    assert_eq!(m.fields["genre"].display, "Action");
    assert!(!m.fields["genre"].stale);
}

// ---- cache --------------------------------------------------------------------------------

#[test]
fn ttls_are_clamped_and_cannot_overflow() {
    let c = Cache::open_memory().unwrap();
    for (ttl, expect_fresh_at_1) in [(i64::MAX, true), (-5, false), (0, false)] {
        c.put_ok("e", 1, "m", "g", "r", &json!(1), ttl, 100);
        let (l, _) = c.get_aged("e", 1, "m", "g", "r", 101);
        assert_eq!(
            matches!(l, Lookup::Fresh(_)),
            expect_fresh_at_1,
            "ttl {ttl}"
        );
        assert!(matches!(l, Lookup::Fresh(_) | Lookup::Stale(_)));
    }
    c.put_ok("e", 1, "m", "g", "r", &json!(1), i64::MAX, 100);
    // clamped to a year: not fresh for ever, and gone once it is a year old
    let year = cache::TTL_MAX_S;
    assert!(matches!(
        c.get("e", 1, "m", "g", "r", 100 + year - 1),
        Lookup::Fresh(_)
    ));
    assert!(matches!(
        c.get("e", 1, "m", "g", "r", 100 + year + 1),
        Lookup::Miss
    ));
    assert_eq!(cache::clamp_ttl(i64::MIN), 1);
    // at the end of time nothing panics
    c.put_ok("e", 1, "m", "g2", "r", &json!(1), i64::MAX, i64::MAX - 10);
    c.put_absent("e", 1, "m", "g3", "r", i64::MAX, i64::MAX - 10);
    c.private_set("e", "k", "v", Some(i64::MAX), i64::MAX - 5)
        .unwrap();
}

#[test]
fn saved_answers_outlive_the_old_window_while_the_source_is_down() {
    let c = Cache::open_memory().unwrap();
    c.put_ok("e", 1, "m", "g", "r", &json!({"a": 1}), 60, 1000);
    let day = 86_400;
    // 60 days later (the old 30-day window is long over): still shown, as stale
    assert!(matches!(
        c.get("e", 1, "m", "g", "r", 1000 + 60 * day),
        Lookup::Stale(_)
    ));
    c.note_error("e", 1, "m", "g", "r", "unreachable", 1000 + 60 * day);
    let (err, at) = c.last_error("e", 1, "m", "g", "r").unwrap();
    assert_eq!(
        (err.as_deref(), at),
        (Some("unreachable"), Some(1000 + 60 * day))
    );
    c.prune(1000 + 60 * day);
    assert!(
        matches!(
            c.get("e", 1, "m", "g", "r", 1000 + 60 * day),
            Lookup::Stale(_)
        ),
        "prune keeps it"
    );
    // after a year it is gone
    c.prune(1000 + 400 * day);
    assert!(matches!(
        c.get("e", 1, "m", "g", "r", 1000 + 400 * day),
        Lookup::Miss
    ));
    // "not found" rows go after their ttl
    c.put_absent("e", 1, "m", "g", "n", 60, 1000);
    c.prune(2000);
    assert!(matches!(c.get("e", 1, "m", "g", "n", 1010), Lookup::Miss));
}

#[test]
fn settings_expire_answers_but_keep_them_for_display() {
    let c = Cache::open_memory().unwrap();
    c.put_ok("e", 1, "m", "g", "r", &json!("old"), 1000, 100);
    c.put_absent("e", 1, "m", "g2", "r", 1000, 100);
    c.expire_answers("e", 200);
    match c.get("e", 1, "m", "g", "r", 201) {
        Lookup::Stale(v) => assert_eq!(v, json!("old")),
        o => panic!("{o:?}"),
    }
    assert!(matches!(c.get("e", 1, "m", "g2", "r", 201), Lookup::Miss));
}

fn http_entry(n: usize, at: i64) -> HttpEntry {
    HttpEntry {
        status: 200,
        headers: "{}".into(),
        body: vec![b'x'; n],
        fetched_at: at,
        expires_at: at + 100,
    }
}

#[test]
fn brokered_http_is_capped_in_rows_and_bytes_oldest_first() {
    let c = Cache::open_memory().unwrap();
    for i in 0..(cache::HTTP_CACHE_MAX_ROWS + 40) {
        c.http_put("e", &format!("u{i}"), &http_entry(10, i));
    }
    assert_eq!(c.http_rows("e"), cache::HTTP_CACHE_MAX_ROWS);
    assert!(c.http_get("e", "u0").is_none(), "the oldest went");
    assert!(
        c.http_get("e", &format!("u{}", cache::HTTP_CACHE_MAX_ROWS + 39))
            .is_some()
    );
    // bytes: 5 MiB answers, budget 32 MiB
    let c = Cache::open_memory().unwrap();
    for i in 0..10 {
        assert!(c.http_put("e", &format!("b{i}"), &http_entry(5 << 20, i)));
    }
    assert!(c.http_rows("e") <= 6, "{}", c.http_rows("e"));
    assert!(c.http_get("e", "b0").is_none() && c.http_get("e", "b9").is_some());
    // one huge answer is not stored at all
    assert!(!c.http_put("e", "huge", &http_entry(20 << 20, 99)));
    // another extension is not affected
    assert_eq!(c.http_rows("other"), 0);
}

#[test]
fn an_old_cache_file_is_migrated_not_dropped() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("cache.db");
    {
        let c = rusqlite::Connection::open(&p).unwrap();
        c.execute_batch(
            "CREATE TABLE cache_meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             INSERT INTO cache_meta VALUES ('schema','0');
             CREATE TABLE ext_cache (ext_id TEXT NOT NULL, ext_major INTEGER NOT NULL, method TEXT NOT NULL,
               game_key TEXT NOT NULL DEFAULT '', request_hash TEXT NOT NULL, status TEXT NOT NULL,
               payload TEXT, fetched_at INTEGER NOT NULL, expires_at INTEGER NOT NULL, stale_until INTEGER NOT NULL,
               PRIMARY KEY (ext_id, ext_major, method, game_key, request_hash));
             INSERT INTO ext_cache VALUES ('e',1,'m','g','r','ok','{\"a\":1}',100,200,300);",
        )
        .unwrap();
    }
    let c = Cache::open(&p).unwrap();
    match c.get("e", 1, "m", "g", "r", 150) {
        Lookup::Fresh(v) => assert_eq!(v, json!({"a": 1})),
        o => panic!("{o:?}"),
    }
    c.put_ok("e", 1, "m", "g2", "r", &json!(2), 10, 100);
    drop(c);
    // and a second open is plain
    assert!(matches!(
        Cache::open(&p).unwrap().get("e", 1, "m", "g2", "r", 101),
        Lookup::Fresh(_)
    ));
}

fn png_bytes(w: u32) -> Vec<u8> {
    let img = image::RgbaImage::from_pixel(w, 8, image::Rgba([w as u8, 30, 30, 255]));
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

#[test]
fn media_is_evicted_by_last_use_and_orphans_are_deleted() {
    let d = tempfile::tempdir().unwrap();
    let c = Cache::open_memory().unwrap();
    let mut files = vec![];
    for (i, w) in [10u32, 20, 30, 40].iter().enumerate() {
        let f =
            lco_ext::media::store(d.path(), &c, "cover", &png_bytes(*w), 100 + i as i64).unwrap();
        c.media_ref_put(
            "g",
            "cover",
            i as i64,
            "ext1",
            "u",
            Some(&f.sha256),
            "ok",
            100,
        );
        files.push(f);
    }
    // an orphan file and a leftover temp file
    std::fs::write(d.path().join("deadbeef.png"), b"x").unwrap();
    std::fs::write(d.path().join(".tmpfile.tmp"), b"x").unwrap();
    // a young file nothing refers to may be a download being stored: it stays
    std::fs::write(d.path().join("cafe0001.png"), b"x").unwrap();
    assert_eq!(
        c.prune_media(d.path(), i64::MAX),
        0,
        "nothing is old enough"
    );
    assert!(d.path().join("deadbeef.png").exists() && d.path().join(".tmpfile.tmp").exists());
    std::fs::remove_file(d.path().join("cafe0001.png")).unwrap();
    age_file(&d.path().join("deadbeef.png"), 3600);
    age_file(&d.path().join(".tmpfile.tmp"), 3600);
    // the first file is used again: it is now the newest
    c.media_touch(&files[0].sha256, 500);
    let sizes: Vec<i64> = files.iter().map(|f| f.bytes as i64).collect();
    // per extension: keep room for two files (the ones used last)
    let cap = sizes[0] + sizes[3];
    let removed = c.evict_media_of("ext1", d.path(), cap, None);
    assert!(removed >= 2, "{removed}");
    assert!(
        files[0].path.exists() && files[3].path.exists(),
        "the newest are kept"
    );
    assert!(!files[1].path.exists() && !files[2].path.exists());
    // global: prune orphans, and a total cap evicts the least recently used first
    let removed = c.prune_media(d.path(), i64::MAX);
    assert_eq!(removed, 2, "the orphan and the temp file");
    assert!(!d.path().join("deadbeef.png").exists());
    let removed = c.prune_media(d.path(), sizes[0]);
    assert_eq!(removed, 1);
    assert!(files[0].path.exists() && !files[3].path.exists());
    // a row whose file vanished is dropped
    std::fs::remove_file(&files[0].path).unwrap();
    c.prune_media(d.path(), i64::MAX);
    assert_eq!(c.media_bytes_of("ext1"), 0);
}

#[test]
fn pruning_thousands_of_media_files_never_makes_a_cache_read_wait() {
    // r2a-xd1-7, r2a-xd2-1: prune_media held the cache lock for rows x files of folder reads
    let d = tempfile::tempdir().unwrap();
    let c = Cache::open_memory().unwrap();
    for i in 0..6000 {
        let sha = format!("{i:064x}");
        std::fs::write(d.path().join(format!("{sha}.png")), b"x").unwrap();
        c.media_put(&sha, "image/png", 1, None, None, 100 + i);
    }
    // rows whose file is gone, and old files with no row
    for i in 6000..6500 {
        c.media_put(&format!("{i:064x}"), "image/png", 1, None, None, 100);
    }
    for i in 0..300 {
        let p = d.path().join(format!("orphan{i}.png"));
        std::fs::write(&p, b"x").unwrap();
        age_file(&p, 7200);
    }
    let done = std::sync::atomic::AtomicBool::new(false);
    let mut worst = std::time::Duration::ZERO;
    let mut reads = 0;
    std::thread::scope(|s| {
        s.spawn(|| {
            // a cap below the total: the oldest 1000 rows go too
            c.prune_media(d.path(), 5000);
            done.store(true, std::sync::atomic::Ordering::SeqCst);
        });
        while !done.load(std::sync::atomic::Ordering::SeqCst) {
            let t = std::time::Instant::now();
            let _ = c.get("e", 1, "metadata.get", "g", "r", 1000);
            worst = worst.max(t.elapsed());
            reads += 1;
        }
    });
    assert!(reads > 0);
    assert!(
        worst < std::time::Duration::from_millis(300),
        "a cache read waited {worst:?} during the prune"
    );
    // and it still did its job
    assert!(!d.path().join("orphan0.png").exists(), "old orphans go");
    let left = std::fs::read_dir(d.path()).unwrap().count();
    assert_eq!(left, 5000, "kept the newest 5000 by last use");
}

#[test]
fn a_failure_with_no_saved_value_is_not_asked_again_on_every_look() {
    // r2a-xd2-3: note_error only updated an existing row
    let cache = Cache::open_memory().unwrap();
    let s = Scripted::new("src", 50, &["genre"]);
    s.set(|_| Err(SourceError::Unavailable("down".into())));
    let g = game();
    for t in [1000, 1001, 1010, 1020] {
        let m = run(&[s.clone()], &cache, &g, t, true);
        assert_eq!(state(&m, "src"), "error");
    }
    assert_eq!(s.calls(), 1, "four looks, one call");
    // after the hold (30 s at least) it is asked again, and a good answer shows
    s.set(|_| Ok(answer(&[("genre", json!(["RPG"]))])));
    let m = run(&[s.clone()], &cache, &g, 1400, true);
    assert_eq!(s.calls(), 2);
    assert_eq!(m.fields["genre"].display, "RPG");
    // the failure row is never shown as a value and a later good answer replaces it
    let m = run(&[s.clone()], &cache, &g, 1401, true);
    assert_eq!(m.fields["genre"].display, "RPG");
}

#[test]
fn a_stale_value_whose_source_now_says_not_found_is_not_asked_on_every_look() {
    let cache = Cache::open_memory().unwrap();
    let s = Scripted::new("src", 50, &["genre"]);
    s.set(|_| Ok(answer(&[("genre", json!(["RPG"]))])));
    let g = game();
    run(&[s.clone()], &cache, &g, 1000, true);
    s.set(|_| Err(SourceError::NotFound));
    for t in [1200, 1201, 1210, 1220] {
        let m = run(&[s.clone()], &cache, &g, t, true);
        assert_eq!(m.fields["genre"].display, "RPG", "the saved value stays");
    }
    assert_eq!(s.calls(), 2, "the first call, then one try for four looks");
}

#[test]
fn a_cancelled_lookup_is_not_a_failure_and_stops_asking_other_sources() {
    // r2a-xd2-2
    let cache = Cache::open_memory().unwrap();
    let s = Scripted::new("a", 50, &["genre"]);
    s.set(|_| Ok(answer(&[("genre", json!(["RPG"]))])));
    let g = game();
    run(&[s.clone()], &cache, &g, 1000, true);
    let flag = Arc::new(AtomicBool::new(false));
    let f2 = flag.clone();
    s.set(move |_| {
        f2.store(true, Ordering::SeqCst);
        Err(SourceError::Cancelled)
    });
    let other = Scripted::new("b", 10, &["developer"]);
    other.set(|_| Ok(answer(&[("developer", json!("X"))])));
    let both: Vec<Arc<dyn MetadataSource>> = vec![s.clone(), other.clone()];
    let m = get_game(
        &both,
        &cache,
        &FieldRegistry::new(),
        &g,
        &[],
        Options {
            network: true,
            now: 1200,
        },
        Some(&flag),
    );
    assert_eq!(m.fields["genre"].display, "RPG", "the saved value shows");
    assert_eq!(other.calls(), 0, "no call after the cancel");
    // the next look (not cancelled) asks again at once: no hold was recorded
    s.set(|_| Ok(answer(&[("genre", json!(["Action"]))])));
    let m = run(&[s.clone()], &cache, &g, 1210, true);
    assert_eq!(s.calls(), 3);
    assert_eq!(m.fields["genre"].display, "Action");
}

#[test]
fn the_cancel_flag_is_checked_between_sources() {
    // r2a-xd2-2-test: the flag turns up while the first source works and that source answers
    // normally; the second source must not be called
    let cache = Cache::open_memory().unwrap();
    let flag = Arc::new(AtomicBool::new(false));
    let first = Scripted::new("a", 50, &["genre"]);
    let f2 = flag.clone();
    first.set(move |_| {
        f2.store(true, Ordering::SeqCst);
        Ok(answer(&[("genre", json!(["RPG"]))]))
    });
    let second = Scripted::new("b", 10, &["developer"]);
    second.set(|_| Ok(answer(&[("developer", json!("X"))])));
    let both: Vec<Arc<dyn MetadataSource>> = vec![first.clone(), second.clone()];
    let m = get_game(
        &both,
        &cache,
        &FieldRegistry::new(),
        &game(),
        &[],
        Options {
            network: true,
            now: 1000,
        },
        Some(&flag),
    );
    assert_eq!(first.calls(), 1);
    assert_eq!(second.calls(), 0, "asked after the cancel");
    assert_eq!(m.fields["genre"].display, "RPG", "what came in is kept");
    assert!(!m.fields.contains_key("developer"));
}

#[test]
fn media_entries_keep_only_the_keys_of_the_protocol() {
    // r2a-xd2-6-media-keys
    let cache = Cache::open_memory().unwrap();
    let mut s = Scripted::new("art", 50, &[]);
    Arc::get_mut(&mut s).unwrap().roles = vec!["cover"];
    s.set(|_| {
        let mut a = MetaAnswer::default();
        a.media.insert(
            "cover".into(),
            vec![json!({"url": "https://x.example/y.png", "width": 10, "evil": "..", "onload": {"a": 1}})],
        );
        Ok(a)
    });
    let m = run(&[s.clone()], &cache, &game(), 1000, true);
    let item = &m.media["cover"][0].media;
    assert_eq!(item["url"], "https://x.example/y.png");
    assert_eq!(item["width"], 10);
    assert!(item.get("evil").is_none(), "{item}");
    assert!(item.get("onload").is_none(), "{item}");
}

struct CappedDisk(AtomicUsize);

impl MetadataSource for CappedDisk {
    fn id(&self) -> &str {
        "disk-size"
    }
    fn priority(&self) -> i64 {
        90
    }
    fn ttl_s(&self) -> i64 {
        3600
    }
    fn fields(&self) -> Vec<String> {
        vec!["disk_size".into()]
    }
    fn wants(&self, g: &GameRef, _: &BTreeMap<String, String>) -> bool {
        g.installed && g.dir.is_some()
    }
    fn fetch(&self, r: &MetaRequest, _: Option<&AtomicBool>) -> Result<MetaAnswer, SourceError> {
        self.0.fetch_add(1, Ordering::SeqCst);
        lco_ext::metadata::DiskSizeSource.fetch_limited(r, 3)
    }
}

#[test]
fn a_stopped_disk_scan_is_kept_for_six_hours() {
    // r2a-xd2-4-ttl: a scan that ends early would end the same way again, so it is not
    // repeated on every view
    let d = tempfile::tempdir().unwrap();
    for i in 0..20 {
        std::fs::write(d.path().join(format!("f{i}")), vec![0u8; 100]).unwrap();
    }
    let mut g = game();
    g.dir = Some(d.path().to_string_lossy().into_owned());
    g.installed = true;
    let src = Arc::new(CappedDisk(AtomicUsize::new(0)));
    let cache = Cache::open_memory().unwrap();
    let list: Vec<Arc<dyn MetadataSource>> = vec![src.clone()];
    let look = |now: i64| {
        get_game(
            &list,
            &cache,
            &FieldRegistry::new(),
            &g,
            &[],
            Options { network: true, now },
            None,
        )
    };
    let m = look(1000);
    assert!(m.fields["disk_size"].display.starts_with("at least "));
    assert_eq!(src.0.load(Ordering::SeqCst), 1);
    // past the source's own hour, inside six hours: still not asked again
    look(1000 + 2 * 3600);
    assert_eq!(src.0.load(Ordering::SeqCst), 1, "scanned again within 6 h");
    look(1000 + 6 * 3600 + 10);
    assert_eq!(
        src.0.load(Ordering::SeqCst),
        2,
        "after 6 h it is asked again"
    );
}

#[test]
fn an_unauthorized_answer_keeps_the_saved_value_and_asks_for_setup() {
    // r2a-xd2-5
    let cache = Cache::open_memory().unwrap();
    let s = Scripted::new("src", 50, &["genre"]);
    s.set(|_| Ok(answer(&[("genre", json!(["RPG"]))])));
    let g = game();
    run(&[s.clone()], &cache, &g, 1000, true);
    s.set(|_| Err(SourceError::Unauthorized("enter your key".into())));
    let m = run(&[s.clone()], &cache, &g, 1200, true);
    assert_eq!(m.fields["genre"].display, "RPG");
    assert!(m.fields["genre"].stale);
    assert_eq!(state(&m, "src"), "needs_setup");
    assert!(m.status[0].message.contains("key"));
}

fn disk_fetch(dir: &std::path::Path) -> Result<MetaAnswer, SourceError> {
    use lco_ext::metadata::DiskSizeSource;
    let mut g = game();
    g.dir = Some(dir.to_string_lossy().into_owned());
    g.installed = true;
    DiskSizeSource.fetch(
        &MetaRequest {
            game: g,
            want_fields: vec![],
            want_media: vec![],
            known: BTreeMap::new(),
            locale: "en".into(),
        },
        None,
    )
}

#[test]
fn disk_size_skips_what_it_cannot_read_counts_links_once_and_says_when_it_is_a_lower_bound() {
    use std::os::unix::fs::PermissionsExt;
    // r2a-xd2-4
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir(d.path().join("ok")).unwrap();
    std::fs::write(d.path().join("ok/a.bin"), vec![0u8; 1000]).unwrap();
    std::fs::create_dir(d.path().join("locked")).unwrap();
    std::fs::write(d.path().join("locked/b.bin"), vec![0u8; 500]).unwrap();
    std::fs::set_permissions(
        d.path().join("locked"),
        std::fs::Permissions::from_mode(0o000),
    )
    .unwrap();
    let a = disk_fetch(d.path()).expect("an unreadable subfolder does not lose the value");
    std::fs::set_permissions(
        d.path().join("locked"),
        std::fs::Permissions::from_mode(0o755),
    )
    .unwrap();
    let f = &a.fields["disk_size"];
    assert_eq!(f.value, json!(1000));
    let text = f.text.clone().unwrap();
    assert!(
        text.starts_with("at least ") && text.contains("could not be read"),
        "{text}"
    );
    // a hard link is counted once
    let h = tempfile::tempdir().unwrap();
    std::fs::write(h.path().join("one"), vec![0u8; 2000]).unwrap();
    std::fs::hard_link(h.path().join("one"), h.path().join("two")).unwrap();
    assert_eq!(
        disk_fetch(h.path()).unwrap().fields["disk_size"].value,
        json!(2000)
    );
    // links are not followed, like `du`: a folder with a link and a file is the file's size
    let l = tempfile::tempdir().unwrap();
    std::os::unix::fs::symlink("/etc/hostname", l.path().join("lnk")).unwrap();
    std::fs::write(l.path().join("f"), vec![0u8; 100]).unwrap();
    assert_eq!(
        disk_fetch(l.path()).unwrap().fields["disk_size"].value,
        json!(100)
    );
    // an exact figure stays plain
    let x = tempfile::tempdir().unwrap();
    std::fs::write(x.path().join("f"), vec![0u8; 4000]).unwrap();
    assert_eq!(
        disk_fetch(x.path()).unwrap().fields["disk_size"]
            .text
            .as_deref(),
        Some("3.9 KB")
    );
    // a scan that is stopped is a lower bound that is kept for hours, not asked on every view
    let r = metadata::dir_size(
        x.path(),
        0,
        std::time::Instant::now() + std::time::Duration::from_secs(5),
    )
    .unwrap();
    assert!(r.stopped && r.partial.is_some());
}

#[test]
fn field_text_icon_and_blank_list_items_are_bounded() {
    // r2a-xd2-6
    let cache = Cache::open_memory().unwrap();
    let s = Scripted::new("hi", 80, &["genre", "developer", "x.hi.note"]);
    let low = Scripted::new("lo", 10, &["genre"]);
    low.set(|_| Ok(answer(&[("genre", json!(["RPG"]))])));
    s.set(|_| {
        let mut a = answer(&[("genre", json!(["", "  "])), ("developer", json!("Acme"))]);
        // a huge display text and an icon with path characters: the field is dropped
        a.fields.get_mut("developer").unwrap().text = Some("x".repeat(3_000_000));
        let mut b = answer(&[("x.hi.note", json!("n"))]);
        b.fields.get_mut("x.hi.note").unwrap().icon = Some("../../etc/passwd".into());
        a.fields.extend(b.fields);
        Ok(a)
    });
    let g = game();
    let m = run(&[s.clone(), low.clone()], &cache, &g, 1000, true);
    // a list of blank strings is nothing: the real value of the lower source shows
    assert_eq!(m.fields["genre"].display, "RPG");
    assert_eq!(m.fields["genre"].source, "lo");
    assert!(!m.fields.contains_key("developer"), "3 MB of text");
    assert!(
        !m.fields.contains_key("x.hi.note"),
        "icon with path characters"
    );
    // within the limits it is fine, and blank items inside a list are dropped
    s.set(|_| {
        let mut a = answer(&[("genre", json!(["Action", " ", ""]))]);
        a.fields.get_mut("genre").unwrap().text = Some("Action!".into());
        Ok(a)
    });
    let m = run(&[s.clone(), low.clone()], &cache, &game_b(), 1000, true);
    assert_eq!(m.fields["genre"].display, "Action!");
    assert_eq!(m.fields["genre"].value, json!(["Action"]));
}
