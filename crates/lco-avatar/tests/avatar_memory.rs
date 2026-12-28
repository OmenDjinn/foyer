//! How much memory a file can make the program use: at each limit, for every bad file, and again
//! and again. One test, because the numbers are those of the whole process.
mod common;
use common::bad::{self, png_of, zeros};
use common::glb::{BOX, F32, Glb, U8, corners};
use common::rss;
use lco_avatar::import;
use lco_avatar::limits::*;
use lco_avatar::refused::{Refused, Stop};
use serde_json::json;
use std::panic::{AssertUnwindSafe, catch_unwind};

const MB: usize = 1 << 20;

/// the most this process has held since `forget`
fn peak() -> usize {
    let s = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let line = s.lines().find(|l| l.starts_with("VmHWM:")).unwrap_or("");
    line.split_whitespace()
        .nth(1)
        .and_then(|x| x.parse::<usize>().ok())
        .unwrap_or(0)
        << 10
}

unsafe extern "C" {
    fn malloc_trim(pad: usize) -> i32;
}

/// gives back what the allocator keeps for later (the app does that too, when `Todo::freed` says
/// so)
fn trim() {
    // SAFETY: glibc's own function; it takes any number and may be called at any time
    unsafe { malloc_trim(0) };
}

fn forget() {
    std::fs::write("/proc/self/clear_refs", "5").expect("the high-water mark can be set back");
}

struct Cost {
    /// above what there was before, the file's own bytes included
    most: usize,
    kept: usize,
    counted: usize,
    what: Result<(), Refused>,
}

fn cost(data: Vec<u8>) -> Cost {
    trim();
    // the file itself is there already
    let before = rss().saturating_sub(data.len());
    forget();
    let got =
        catch_unwind(AssertUnwindSafe(|| import::read(&data, &Stop::new()))).expect("no panic");
    let most = peak().saturating_sub(before);
    let counted = got.as_ref().map_or(0, |m| m.bytes());
    let what = got.map(|_| ());
    drop(data);
    trim();
    Cost {
        most,
        kept: rss().saturating_sub(before),
        counted,
        what,
    }
}

fn png(side: u32, depth: u8) -> Vec<u8> {
    let row = side as usize * 4 * (depth as usize / 8) + 1;
    png_of(&[
        (b"IHDR", bad::ihdr(side, side, depth, 6, false)),
        (b"IDAT", zeros(row * side as usize)),
        (b"IEND", vec![]),
    ])
}

fn pictures(g: &mut Glb, n: usize, p: &[u8], mime: &str) {
    for _ in 0..n {
        g.shown_picture(p, mime);
    }
}

fn vertices(g: &mut Glb) {
    let n = VERTICES - 8;
    let mut add = |shape: &str, kind: u32| {
        g.list("accessors").push(json!({ "componentType": kind, "type": shape, "count": n, "min": [0.0, 0.0, 0.0], "max": [0.0, 0.0, 0.0] }));
        g.list("accessors").len() - 1
    };
    let (pos, nrm, uv, col) = (
        add("VEC3", F32),
        add("VEC3", F32),
        add("VEC2", F32),
        add("VEC4", U8),
    );
    g.j["accessors"][col]["normalized"] = json!(true);
    let idx = g.whole(&[0, 1, 2].repeat(TRIANGLES - 12));
    let m = g.mesh("many", pos, Some(idx), None);
    let a = &mut g.j["meshes"][m]["primitives"][0]["attributes"];
    a["NORMAL"] = json!(nrm);
    a["TEXCOORD_0"] = json!(uv);
    a["COLOR_0"] = json!(col);
    g.node(json!({ "mesh": m }));
}

fn keys(g: &mut Glb) {
    // a hundred clips of one cubic track each: three turns a key
    let per = KEYS / 100 / 3;
    let i = g.floats(
        "SCALAR",
        1,
        &(0..per).map(|k| k as f32 * 1e-3).collect::<Vec<_>>(),
    );
    let o = g.floats("VEC4", 4, &[0.0f32, 0.0, 0.0, 1.0].repeat(per * 3));
    for k in 0..100 {
        let n = g.node(json!({}));
        g.track(&format!("clip {k}"), n, "rotation", i, o);
        g.j["animations"][k]["samplers"][0]["interpolation"] = json!("CUBICSPLINE");
    }
}

fn shapes(g: &mut Glb) {
    let verts = SHAPE_VALUES / 100;
    let mut v = corners([-0.25, 0.0, -0.15], [0.25, 1.7, 0.15]);
    v.resize(verts, [0.0; 3]);
    let pos = g.places(&v);
    let idx = g.whole(&BOX);
    let m = g.mesh("face", pos, Some(idx), None);
    g.j["meshes"][m]["primitives"][0]["targets"] = json!(vec![json!({ "POSITION": pos }); 100]);
    let n = g.node(json!({ "mesh": m }));
    let all: serde_json::Map<String, serde_json::Value> = (0..100)
        .map(|k| {
            (
                format!("e{k}"),
                json!({ "morphTargetBinds": [{ "node": n, "index": k, "weight": 1.0 }] }),
            )
        })
        .collect();
    g.extension("VRMC_vrm", json!({ "expressions": { "custom": all } }));
}

fn one(f: impl Fn(&mut Glb)) -> Vec<u8> {
    let mut g = Glb::one_box();
    f(&mut g);
    g.bytes()
}

fn list(key: &str, of: serde_json::Value, n: usize) -> Vec<u8> {
    one(|g| {
        let l = g.list(key);
        l.extend(vec![of.clone(); n]);
    })
}

#[test]
fn avatar_memory_stays_small() {
    // what the program holds without any figure, and a figure that was read and dropped
    let usual = common::body("a").model.bytes();
    println!(
        "the built-in figure counts {:.1} MB",
        usual as f64 / MB as f64
    );
    let p = |side, depth, n| move || one(|g| pictures(g, n, &png(side, depth), "image/png"));
    type Make = Box<dyn Fn() -> Vec<u8>>;
    let files: Vec<(&str, usize, Make)> = vec![
        (
            "96 MB of nothing",
            200,
            Box::new(|| one(|g| g.bin.resize(FILE - 8000, 0))),
        ),
        (
            "24 MB of JSON, one string",
            200,
            Box::new(|| one(|g| g.j["extras"] = json!("x".repeat(JSON - 8000)))),
        ),
        (
            "24 MB of JSON, 1.5 million numbers",
            350,
            Box::new(|| one(|g| g.j["extras"] = json!(vec![12_345_678; JSON_VALUES - 100]))),
        ),
        (
            "24 MB of JSON, 1.5 million numbers where they are looked at",
            350,
            Box::new(|| {
                one(|g| {
                    g.extension("VRMC_vrm", json!({ "x": vec![1; JSON_VALUES - 200] }));
                })
            }),
        ),
        (
            "125 thousand nodes",
            350,
            Box::new(|| list("nodes", json!({}), 125_000)),
        ),
        (
            "125 thousand accessors",
            350,
            Box::new(|| {
                list(
                    "accessors",
                    json!({ "componentType": F32, "type": "SCALAR", "count": 1 }),
                    125_000,
                )
            }),
        ),
        (
            "30 thousand accessors with patches",
            350,
            Box::new(|| {
                list(
                    "accessors",
                    json!({ "componentType": F32, "type": "SCALAR", "count": 1, "sparse": { "count": 1, "indices": { "bufferView": 0, "componentType": U8 }, "values": { "bufferView": 0 } } }),
                    30_000,
                )
            }),
        ),
        (
            "125 thousand materials",
            350,
            Box::new(|| list("materials", json!({}), 125_000)),
        ),
        (
            "40 thousand materials with a picture each",
            350,
            Box::new(|| {
                list(
                    "materials",
                    json!({ "pbrMetallicRoughness": { "baseColorTexture": { "index": 0 } } }),
                    40_000,
                )
            }),
        ),
        (
            "125 thousand pictures",
            350,
            Box::new(|| {
                list(
                    "images",
                    json!({ "bufferView": 0, "mimeType": "image/png" }),
                    125_000,
                )
            }),
        ),
        (
            "125 thousand skins",
            350,
            Box::new(|| list("skins", json!({ "joints": [0] }), 125_000)),
        ),
        (
            "40 thousand meshes",
            350,
            Box::new(|| {
                list(
                    "meshes",
                    json!({ "primitives": [{ "attributes": { "POSITION": 0 } }] }),
                    40_000,
                )
            }),
        ),
        (
            "a mesh of 60 thousand parts",
            350,
            Box::new(|| {
                one(|g| {
                    g.j["meshes"][0]["primitives"] =
                        json!(vec![json!({ "attributes": { "POSITION": 0 } }); 60_000])
                })
            }),
        ),
        (
            "a mesh of 125 thousand shapes",
            350,
            Box::new(|| {
                one(|g| {
                    g.j["meshes"][0]["primitives"][0]["targets"] =
                        json!(vec![json!({ "POSITION": 0 }); 125_000])
                })
            }),
        ),
        (
            "30 thousand clips",
            350,
            Box::new(|| {
                list(
                    "animations",
                    json!({ "samplers": [{ "input": 0, "output": 0 }], "channels": [{ "sampler": 0, "target": { "node": 0, "path": "weights" } }] }),
                    30_000,
                )
            }),
        ),
        ("four pictures of 4096 x 4096", 220, Box::new(p(4096, 8, 4))),
        (
            "four pictures of 4096 x 4096, sixteen bits",
            330,
            Box::new(p(4096, 16, 4)),
        ),
        (
            "sixty-four pictures of 2048 x 2048 (refused)",
            450,
            Box::new(p(2048, 8, 64)),
        ),
        (
            "400 thousand materials (refused)",
            60,
            Box::new(|| list("materials", json!({}), 400_000)),
        ),
        (
            "sixteen pictures of 2048 x 2048",
            450,
            Box::new(p(2048, 8, 16)),
        ),
        (
            "sixty-four pictures of 1024 x 1024, sixteen bits",
            450,
            Box::new(p(1024, 16, 64)),
        ),
        (
            "four JPEGs of 4096 x 4096 in twenty layers",
            500,
            Box::new(|| one(|g| pictures(g, 4, &bad::progressive(4096, 4096, 20), "image/jpeg"))),
        ),
        (
            "a JPEG of 4096 x 4096 in colour, 32 layers, with 80 MB of notes before it",
            600,
            Box::new(|| {
                let notes = [&[0xff, 0xfe, 0xff, 0xfe][..], &[0; 65_532]].concat();
                let p = bad::refining(4096, 4096, 3, 32, &notes.repeat(80 << 4));
                bad::same_picture(1, &p, "image/jpeg").bytes()
            }),
        ),
        (
            "600 thousand vertices, 200 thousand triangles",
            250,
            Box::new(|| one(vertices)),
        ),
        ("4 million keys", 250, Box::new(|| one(keys))),
        ("4 million places of shapes", 250, Box::new(|| one(shapes))),
        (
            "pictures, vertices, keys and shapes together, sixteen bits",
            900,
            Box::new(|| {
                one(|g| {
                    pictures(g, 15, &png(2048, 16), "image/png");
                    keys(g);
                    shapes(g);
                    let n = SHAPE_VALUES / 100;
                    let pos = g.list("accessors").len();
                    g.list("accessors").push(json!({ "componentType": F32, "type": "VEC3", "count": VERTICES - n - 8, "min": [0.0, 0.0, 0.0], "max": [0.0, 0.0, 0.0] }));
                    let idx = g.whole(&[0, 1, 2].repeat(TRIANGLES - 24));
                    let m = g.mesh("many", pos, Some(idx), None);
                    g.node(json!({ "mesh": m }));
                    let left = FILE - g.bin.len() - 400_000;
                    g.bin.resize(g.bin.len() + left, 0);
                })
            }),
        ),
    ];
    trim();
    let start = rss();
    let mut wrong = vec![];
    let mut check = |name: &str, most: usize, data: Vec<u8>| {
        let size = data.len();
        let c = cost(data);
        let mb = |x: usize| x as f64 / MB as f64;
        println!(
            "{:>7.1} MB at most, {:>5.1} kept, {:>6.1} counted, file {:>6.1}: {name}: {:?}",
            mb(c.most),
            mb(c.kept),
            mb(c.counted),
            mb(size),
            c.what
        );
        if c.most > most * MB {
            wrong.push(format!("{name}: {:.0} MB, and not {most}", mb(c.most)));
        }
        // the allocator holds some of it back, for the next file
        if c.kept > 64 * MB {
            wrong.push(format!("{name}: {:.0} MB kept", mb(c.kept)));
        }
        c.counted
    };
    for (name, most, make) in files {
        let counted = check(name, most, make());
        // nothing that a file can make of itself is larger than what the shelf would count
        assert!(counted < 700 * MB, "{name}");
    }
    for b in bad::list() {
        check(b.name, 250, (b.make)());
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    trim();
    let more = rss().saturating_sub(start);
    println!(
        "after all of them {:.1} MB more than before the first",
        more as f64 / MB as f64
    );
    assert!(more < 64 * MB, "{more}");

    // again and again: nothing is left behind
    let d = one(|g| {
        pictures(g, 1, &png(1024, 8), "image/png");
        keys(g);
    });
    let twice = |n: usize| {
        (0..n).for_each(|_| {
            import::read(&d, &Stop::new()).expect("it can be read");
        });
        trim();
        rss()
    };
    let (a, b) = (twice(4), twice(20));
    println!(
        "after 4 times {:.1} MB, after 24 {:.1} MB",
        a as f64 / MB as f64,
        b as f64 / MB as f64
    );
    assert!(b < a + 16 * MB, "{a} {b}");
}
