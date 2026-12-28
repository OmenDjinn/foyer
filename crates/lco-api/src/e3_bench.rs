//! End 3, slice E3-3: what one game coming to the front costs on Live's path (string puts of fresh values) and on the typed
//! layer (`ApiHost`), and what one `Channels.front` costs to dispatch. By hand, release profile:
//! `cargo test --release -p lco-api e3_bench --target-dir target/bench -- --ignored --nocapture --test-threads=1`.
//! SPDX-License-Identifier: GPL-3.0-only
use crate::events::ApiEvent;
use crate::host::{ApiHost, Notifier, RecordingSink};
use crate::mirror::{Field, Game, GameDetail, MediaSet, WideCover};
use crate::mock::{self, Case};
use crate::testing::rig;
use crate::value::ToValue;
use slint::{Model, ModelRc, SharedString, VecModel};
use slint_interpreter::Value;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

// NOTE: a `#[global_allocator]` is per binary, so this counting allocator is in force for EVERY test of the lco-api test
// binary, not only the ignored bench: it adds one relaxed atomic add per allocation and changes no behaviour.
struct Count;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
// SAFETY: forwards to the system allocator; only a counter is added.
unsafe impl GlobalAlloc for Count {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static A: Count = Count;

/// median and p95 in microseconds per call over `runs` samples of `batch` calls, and allocations per call
fn time(name: &str, runs: usize, batch: usize, mut f: impl FnMut(usize)) {
    for i in 0..50 {
        f(i);
    }
    let mut us = Vec::with_capacity(runs);
    let a0 = ALLOCS.load(Relaxed);
    for r in 0..runs {
        let t = Instant::now();
        for b in 0..batch {
            f(r * batch + b);
        }
        us.push(t.elapsed().as_secs_f64() * 1e6 / batch as f64);
    }
    let allocs = (ALLOCS.load(Relaxed) - a0) as f64 / (runs * batch) as f64;
    us.sort_by(|a, b| a.partial_cmp(b).unwrap());
    println!(
        "  {name:<44} median {:>9.3} us  p95 {:>9.3} us  allocs {:>7.1}",
        us[runs / 2],
        us[runs * 95 / 100],
        allocs
    );
}

fn fields(n: usize, tag: &str) -> Vec<Field> {
    (0..n)
        .map(|i| Field {
            key: format!("{tag}{i}"),
            label: format!("Label {i}"),
            kind: "text".into(),
            state: "value".into(),
            text: format!("A fact of {tag} number {i}"),
            group: "details".into(),
            rank: i as i32,
            ..Field::default()
        })
        .collect()
}

struct Page {
    words: Vec<(&'static str, String)>,
    lists: Vec<(&'static str, Vec<Field>)>,
}
fn page(seed: &str) -> Page {
    // every word and every list differs from one game to the next: the cache of the typed layer hits only where a real walk would
    let w = |k: &'static str| (k, format!("words of {k} for {seed}"));
    Page {
        words: [
            "game-key",
            "tier",
            "line",
            "about",
            "beat-words",
            "played-text",
            "beat-main-text",
            "beat-extras-text",
            "beat-all-text",
        ]
        .map(w)
        .to_vec(),
        lists: vec![
            ("tiles", fields(4, &format!("t{seed}-"))),
            ("more", fields(12, &format!("m{seed}-"))),
            ("glance", fields(7, &format!("g{seed}-"))),
            ("strip", fields(4, &format!("s{seed}-"))),
            ("sub-lines", fields(3, &format!("l{seed}-"))),
            ("details", fields(25, &format!("d{seed}-"))),
        ],
    }
}
fn detail(g: &Game) -> GameDetail {
    GameDetail {
        game: g.clone(),
        media: MediaSet {
            tile: g.tile.clone(),
            cover: g.cover.clone(),
            ..MediaSet::default()
        },
        fields: fields(8, &format!("f{}-", g.key)),
        about: "about".into(),
        ..GameDetail::default()
    }
}

fn s(x: &str) -> Value {
    Value::String(SharedString::from(x))
}

fn one_case(name: &str, games: &[Game]) {
    println!("\n{name}: {} games", games.len());
    let r = rig(Case::One, 1);
    let inst = r.inst.clone();
    let wide = |g: &Game, at: i32| WideCover {
        key: g.key.clone(),
        at,
        image: g.cover.clone(),
        has_image: true,
    };

    // (a) Live's way, as `Live::put` does it: the value built fresh (a struct per fact, a new model per list), then one
    // `set_global_property` by name. Live keeps no cache and clones nothing in `put` (live.rs `put`), so neither does this.
    let _ = inst.set_global_property(
        "WideCovers",
        "items",
        Value::Model(ModelRc::new(VecModel::from(
            (0..3)
                .map(|i| wide(&games[0], i).to_value())
                .collect::<Vec<_>>(),
        ))),
    );
    time("(a) Live string puts, one game in front", 1000, 1, |i| {
        let g = &games[i % games.len()];
        let p = page(&g.key);
        let put = |gl: &str, m: &str, v: Value| {
            let _ = inst.set_global_property(gl, m, v);
        };
        put("Library", "selected", detail(g).to_value());
        put("Library", "has-selected", Value::Bool(true));
        for (k, v) in &p.words {
            put("GamePage", k, s(v));
        }
        for (k, l) in &p.lists {
            let rows: Vec<Value> = l.iter().map(ToValue::to_value).collect();
            put(
                "GamePage",
                k,
                Value::Model(ModelRc::new(VecModel::from(rows))),
            );
        }
        put("Scenery", "key", s(&g.key));
        put("Scenery", "has-art", Value::Bool(true));
        put("Scenery", "art-revision", Value::Number(i as f64));
        if let Some(Value::Model(m)) = inst.get_global_property("WideCovers", "items").ok() {
            for k in 0..3 {
                if let Some(v) = m.row_data(k) {
                    black_box(&v);
                    m.set_row_data(k, wide(g, k as i32).to_value());
                }
            }
        }
    });

    // (b) the typed fill of the same, through ApiHost into the same instance
    let mut h = ApiHost::new();
    h.attach(inst.clone());
    time(
        "(b) typed fill (ApiHost set/set_list), same",
        1000,
        1,
        |i| {
            let g = &games[i % games.len()];
            let p = page(&g.key);
            h.set_selected(&detail(g), true);
            for (k, v) in &p.words {
                h.set("GamePage", k, v);
            }
            for (k, l) in &p.lists {
                h.set_list("GamePage", k, l);
            }
            h.set("Scenery", "key", &g.key.clone());
            h.set("Scenery", "has-art", &true);
            h.set("Scenery", "art-revision", &(i as i32));
            h.set_list(
                "WideCovers",
                "items",
                &(0..3).map(|k| wide(g, k)).collect::<Vec<_>>(),
            );
        },
    );

    // (b2) the same when the game did not change (a press that lands where it was): what the cache saves
    let g0 = games[0].clone();
    time("(b2) typed fill, same game again", 1000, 1, |_| {
        let p = page(&g0.key);
        h.set_selected(&detail(&g0), true);
        for (k, v) in &p.words {
            h.set("GamePage", k, v);
        }
        for (k, l) in &p.lists {
            h.set_list("GamePage", k, l);
        }
    });
}

#[test]
#[ignore = "by hand, release profile"]
fn e3_bench() {
    one_case("fixture size", &mock::games(Case::Normal, 31));
    one_case("large library", &mock::games(Case::Many, 5000));

    println!("\n(c) one Channels.front, dispatch only (100 calls per sample)");
    let args = [Value::Number(black_box(3.0))];
    let live: Box<dyn Fn(&[Value]) -> Value> = Box::new(|a| match a.first() {
        Some(Value::Number(n)) => Value::Number(*n as i64 as f64),
        _ => Value::Void,
    });
    time("(c1) Live closure (arg read)", 1000, 100, |_| {
        black_box(live(black_box(&args)));
    });
    time("(c2) ApiEvent::parse + match", 1000, 100, |_| {
        black_box(
            match ApiEvent::parse("Channels", "front", black_box(&args)) {
                Some(ApiEvent::ChannelsFront { at }) => i64::from(at),
                _ => -1,
            },
        );
    });

    println!("\n(d) the queued Hub path: callback, queue, notifier, drain (100 calls per sample)");
    let sink = Rc::new(RecordingSink::default());
    let mut h = ApiHost::new();
    h.attach(sink.clone());
    let n = Rc::new(std::cell::Cell::new(0u32));
    let n2 = n.clone();
    let f: Notifier = Rc::new(move || n2.set(n2.get() + 1));
    h.set_notify(Some(f));
    time("(d) sink.call + notify + drain_events", 1000, 100, |_| {
        sink.call("Channels", "front", &args);
        black_box(h.drain_events());
    });
    assert!(n.get() > 0);
}

/// E3-5b.1: the page family. `Video.frame` (N = 1000 puts) and a 2000-row put of each big list, on Live's way (a value
/// built fresh, `set_global_property` by name) and through `ApiHost` (the typed push of one member), into the same
/// instance. The first row changes with every call, so no put is skipped as unchanged. By hand, release profile:
/// `cargo test --release -p lco-api e3_5b1_bench --target-dir target/bench -- --ignored --nocapture --test-threads=1`.
#[test]
#[ignore = "by hand, release profile"]
fn e3_5b1_bench() {
    use crate::mirror::{ArtItem, Choice, Collection, DeckCard, DeckItem, LibraryRow};
    use slint::Image;
    let r = rig(Case::One, 1);
    let inst = r.inst.clone();
    let mut h = ApiHost::new();
    h.attach(inst.clone());
    let rows_of = |v: Vec<Value>| Value::Model(ModelRc::new(VecModel::from(v)));

    println!("\nVideo.frame, 1000 puts");
    let frames: Vec<Image> = (0..64)
        .map(|k| {
            let mut b = slint::SharedPixelBuffer::<slint::Rgb8Pixel>::new(64, 36);
            b.make_mut_bytes()[0] = k as u8;
            Image::from_rgb8(b)
        })
        .collect();
    time("string: set_global_property", 1000, 1, |i| {
        let _ = inst.set_global_property("Video", "frame", Value::Image(frames[i % 64].clone()));
    });
    time("typed: ApiHost::set", 1000, 1, |i| {
        h.set("Video", "frame", &frames[i % 64].clone());
    });

    const N: usize = 2000;
    println!("\n{N}-row lists");
    macro_rules! list {
        ($name:expr, $g:expr, $m:expr, $mk:expr, $tag:ident) => {{
            let mut v: Vec<_> = (0..N).map($mk).collect();
            time(concat!("string  ", $name), 100, 1, |i| {
                v[0].$tag = format!("t{i}").into();
                let rows: Vec<Value> = v.iter().map(ToValue::to_value).collect();
                let _ = inst.set_global_property($g, $m, rows_of(rows));
            });
            let mut v: Vec<_> = (0..N).map($mk).collect();
            time(concat!("typed   ", $name), 100, 1, |i| {
                v[0].$tag = format!("t{i}").into();
                h.set_list($g, $m, &v);
            });
        }};
    }
    // `LibraryRow` has no text: its `at` changes
    {
        let mut v: Vec<LibraryRow> = (0..N as i32)
            .map(|k| LibraryRow {
                heading: false,
                group: 0,
                at: k,
            })
            .collect();
        time("string  Library.rows", 100, 1, |i| {
            v[0].at = i as i32 + N as i32;
            let rows: Vec<Value> = v.iter().map(ToValue::to_value).collect();
            let _ = inst.set_global_property("Library", "rows", rows_of(rows));
        });
        time("typed   Library.rows", 100, 1, |i| {
            v[0].at = i as i32 + N as i32;
            h.set_list("Library", "rows", &v);
        });
    }
    list!(
        "Library.collections",
        "Library",
        "collections",
        |k| Collection {
            id: format!("c{k}"),
            name: format!("Collection {k}"),
            covers: vec![Image::default(); 4],
            ..Default::default()
        },
        id
    );
    list!(
        "Artwork.items",
        "Artwork",
        "items",
        |k| ArtItem {
            id: format!("a{k}"),
            by: "someone".into(),
            ..Default::default()
        },
        id
    );
    list!(
        "Picker.items",
        "Picker",
        "items",
        |k| Choice {
            id: format!("p{k}"),
            label: format!("Choice {k}"),
            ..Default::default()
        },
        id
    );
    list!(
        "Decks.items",
        "Decks",
        "items",
        |k| DeckItem {
            id: format!("d{k}"),
            cards: vec![DeckCard::default(); 3],
            ..Default::default()
        },
        id
    );
    // Search.results: games
    {
        let mut g = mock::games(Case::Many, N);
        time("string  Search.results", 100, 1, |i| {
            g[0].key = format!("t{i}");
            let rows: Vec<Value> = g.iter().map(ToValue::to_value).collect();
            let _ = inst.set_global_property("Search", "results", rows_of(rows));
        });
        time("typed   Search.results", 100, 1, |i| {
            g[0].key = format!("t{i}");
            h.set_games("Search", "results", &g);
        });
    }
    println!("host errors: {}", h.take_errors().len());
}
