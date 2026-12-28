//! Files that mean harm, each made here and named by what is wrong with it.
use super::glb::{self, BOX, F32, Glb, U8, U16, U32, corners};
use lco_avatar::refused::Refused;
use serde_json::{Value, json};

/// what has to come of a file
#[derive(Clone, Copy, Debug)]
pub enum Want {
    /// one of these
    No(&'static [Refused]),
    /// it is taken: what is wrong with it does no harm
    Yes,
    /// either
    Any,
}
use Refused as R;
use Want::{Any, No, Yes};

pub struct Bad {
    pub name: &'static str,
    pub make: Box<dyn Fn() -> Vec<u8>>,
    pub want: Want,
}

fn bad(name: &'static str, want: Want, make: impl Fn() -> Vec<u8> + 'static) -> Bad {
    Bad {
        name,
        make: Box::new(make),
        want,
    }
}

/// the box, changed
fn bent(f: impl Fn(&mut Glb)) -> Vec<u8> {
    let mut g = Glb::one_box();
    f(&mut g);
    g.bytes()
}

/// the box, with its JSON text changed: for what `Value` cannot say
fn text(f: impl Fn(String) -> String) -> Vec<u8> {
    let g = Glb::one_box();
    let mut j = g.j.clone();
    j["buffers"] = json!([{ "byteLength": g.bin.len() }]);
    j.as_object_mut().expect("an object").remove("materials");
    glb::raw(
        f(serde_json::to_string(&j).expect("json")).as_bytes(),
        Some(&g.bin),
    )
}

/// a box with a skin of `n` joints; all vertices hang on joint `on`
pub fn skinned(n: usize, on: u16) -> Glb {
    let mut g = Glb::new();
    let pos = g.places(&corners([-0.25, 0.0, -0.15], [0.25, 1.7, 0.15]));
    let idx = g.whole(&BOX);
    let m = g.mesh("box", pos, Some(idx), None);
    let j: Vec<u8> = (0..32).flat_map(|_| on.to_le_bytes()).collect();
    let v = g.view(&j);
    let a = g.acc(v, U16, "VEC4", 8);
    let w = g.floats("VEC4", 4, &[0.25; 32]);
    g.j["meshes"][m]["primitives"][0]["attributes"]["JOINTS_0"] = json!(a);
    g.j["meshes"][m]["primitives"][0]["attributes"]["WEIGHTS_0"] = json!(w);
    g.node(json!({ "mesh": m, "skin": 0 }));
    let joints: Vec<usize> = (0..n).map(|_| g.node(json!({}))).collect();
    g.j["skins"] = json!([{ "joints": joints }]);
    g
}

// ---- pictures

pub fn crc(b: &[u8]) -> u32 {
    let mut c = !0u32;
    for x in b {
        c ^= *x as u32;
        for _ in 0..8 {
            c = if c & 1 == 1 {
                c >> 1 ^ 0xEDB8_8320
            } else {
                c >> 1
            };
        }
    }
    !c
}

/// a PNG of these chunks
pub fn png_of(chunks: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    for (k, d) in chunks {
        out.extend((d.len() as u32).to_be_bytes());
        let at = out.len();
        out.extend(*k);
        out.extend(d);
        let c = crc(&out[at..]);
        out.extend(c.to_be_bytes());
    }
    out
}

pub fn ihdr(w: u32, h: u32, depth: u8, color: u8, interlaced: bool) -> Vec<u8> {
    [
        &w.to_be_bytes()[..],
        &h.to_be_bytes()[..],
        &[depth, color, 0, 0, interlaced as u8],
    ]
    .concat()
}

/// A zlib stream of zeros: thirteen bits for every 258 bytes, which is as tight as it gets.
pub fn zeros(bytes: usize) -> Vec<u8> {
    let (mut out, mut acc, mut n) = (vec![0x78, 0x01], 0u64, 0);
    let mut put = |v: u64, bits: u32, out: &mut Vec<u8>| {
        acc |= v << n;
        n += bits;
        while n >= 8 {
            out.push(acc as u8);
            acc >>= 8;
            n -= 8;
        }
    };
    // the last block, with the fixed codes; they come with their highest bit first
    let rev = |v: u64, bits: u32| v.reverse_bits() >> (64 - bits);
    put(1, 1, &mut out);
    put(1, 2, &mut out);
    put(rev(0x30, 8), 8, &mut out);
    for _ in 0..bytes.saturating_sub(1).div_ceil(258) {
        put(rev(0b1100_0101, 8), 8, &mut out);
        put(0, 5, &mut out);
    }
    put(0, 7, &mut out);
    put(0, 7, &mut out);
    out.extend([0; 4]);
    out
}

fn picture(p: Vec<u8>, mime: &str) -> Vec<u8> {
    let mut g = Glb::one_box();
    let m = g.shown_picture(&p, mime);
    g.j["meshes"][0]["primitives"][0]["material"] = json!(m);
    g.bytes()
}

fn png_file(chunks: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
    picture(png_of(chunks), "image/png")
}

/// A grey progressive JPEG with nothing in it: one scan for the first coefficients and `scans` more
/// that say "nothing here".
pub fn progressive(w: u16, h: u16, scans: usize) -> Vec<u8> {
    let seg = |k: u8, d: &[u8]| [&[0xff, k][..], &(d.len() as u16 + 2).to_be_bytes(), d].concat();
    let mut o = vec![0xff, 0xd8];
    o.extend(seg(0xdb, &[&[0u8][..], &[16; 64]].concat()));
    let (hh, ww) = (h.to_be_bytes(), w.to_be_bytes());
    o.extend(seg(0xc2, &[8, hh[0], hh[1], ww[0], ww[1], 1, 1, 0x11, 0]));
    // two codes of one bit each: "0" and nothing else is used
    let table = |class: u8, sym: u8| {
        [
            &[class][..],
            &[1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
            &[sym],
        ]
        .concat()
    };
    o.extend(seg(0xc4, &table(0x00, 0)));
    // "a run of 16384 to 32767 blocks with nothing in them"
    o.extend(seg(0xc4, &table(0x10, 0xe0)));
    let blocks = (w as usize).div_ceil(8) * (h as usize).div_ceil(8);
    o.extend(seg(0xda, &[1, 1, 0x00, 0, 0, 0]));
    o.extend(vec![0u8; blocks.div_ceil(8)]);
    for k in 0..scans {
        let (from, to) = (1 + (k % 63) as u8, 1 + (k % 63) as u8);
        o.extend(seg(0xda, &[1, 1, 0x00, from, to, 0]));
        // one bit of code and fourteen of the length, again and again
        o.extend(vec![0u8; blocks.div_ceil(16384) * 2 + 4]);
    }
    o.extend([0xff, 0xd9]);
    o
}

/// a list of codes that says "a run of 16384 to 32767 blocks with nothing in them"
pub const JPEG_TABLE: [u8; 22] = [
    0xff, 0xc4, 0, 20, 0x10, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xe0,
];

/// A progressive JPEG of `layers` layers that its decoder must go through: every block has one
/// coefficient that is not nothing, and every layer looks at all 63 of them again. Grey (`comps` =
/// 1) or in colour (3). `before` stands in front of it all.
pub fn refining(w: u16, h: u16, comps: u8, layers: usize, before: &[u8]) -> Vec<u8> {
    let seg = |k: u8, d: &[u8]| [&[0xff, k][..], &(d.len() as u16 + 2).to_be_bytes(), d].concat();
    let table = |class: u8, sym: u8| seg(0xc4, &[&[class, 1][..], &[0; 15], &[sym]].concat());
    let (hh, ww) = (h.to_be_bytes(), w.to_be_bytes());
    let mut o = [&[0xff, 0xd8][..], before].concat();
    o.extend(seg(0xdb, &[&[0u8][..], &[16; 64]].concat()));
    let mut head = vec![8, hh[0], hh[1], ww[0], ww[1], comps];
    (1..=comps).for_each(|c| head.extend([c, 0x11, 0]));
    o.extend(seg(0xc2, &head));
    let blocks = (w as usize).div_ceil(8) * (h as usize).div_ceil(8);
    o.extend(table(0x00, 0));
    for c in 1..=comps {
        o.extend(seg(0xda, &[1, c, 0x00, 0, 0, 0]));
        o.extend(vec![0u8; blocks.div_ceil(8)]);
    }
    // "no zeros before it, one bit": the first coefficient of every block
    o.extend(table(0x10, 0x01));
    for c in 1..=comps {
        o.extend(seg(0xda, &[1, c, 0x00, 1, 1, 0x01]));
        o.extend(vec![0u8; blocks.div_ceil(4) + 2]);
    }
    o.extend(JPEG_TABLE);
    for k in 2 * comps as usize..layers {
        let c = 1 + (k % comps as usize) as u8;
        o.extend(seg(0xda, &[1, c, 0x00, 1, 63, 0x10]));
        o.extend(vec![0u8; blocks.div_ceil(8) + blocks / 16384 * 2 + 64]);
    }
    o.extend([0xff, 0xd9]);
    o
}

/// the box, with `n` pictures that are one and the same place of the file
pub fn same_picture(n: usize, p: &[u8], mime: &str) -> Glb {
    let mut g = Glb::one_box();
    let first = g.shown_picture(p, mime);
    g.j["meshes"][0]["primitives"][0]["material"] = json!(first);
    for _ in 1..n {
        let again = g.j["images"][0].clone();
        g.list("images").push(again);
        let k = g.list("images").len() - 1;
        g.list("textures").push(json!({ "source": k }));
        g.material(json!({ "pbrMetallicRoughness": { "baseColorTexture": { "index": k } } }));
    }
    g
}

/// only the head of a JPEG
fn jpeg_head(w: u16, h: u16) -> Vec<u8> {
    let (hh, ww) = (h.to_be_bytes(), w.to_be_bytes());
    let mut o = vec![0xff, 0xd8, 0xff, 0xdb, 0, 67, 0];
    o.extend([1; 64]);
    o.extend([
        0xff, 0xc0, 0, 17, 8, hh[0], hh[1], ww[0], ww[1], 3, 1, 0x22, 0, 2, 0x11, 0, 3, 0x11, 0,
    ]);
    o.extend([0xff, 0xda, 0, 12, 3, 1, 0, 2, 0, 3, 0, 0, 63, 0, 0, 0, 0, 0]);
    o
}

// ---- numbers

fn floats_of(v: &[f32]) -> Vec<u8> {
    glb::bytes_f(v)
}

/// the box with one of its places replaced
fn place(v: [f32; 3]) -> Vec<u8> {
    bent(move |g| {
        let mut c = corners([-0.25, 0.0, -0.15], [0.25, 1.7, 0.15]);
        c[7] = v;
        let b = floats_of(&c.concat());
        g.bin[..b.len()].copy_from_slice(&b);
    })
}

/// the box with one more attribute
fn attribute(name: &'static str, shape: &'static str, kind: u32, data: Vec<u8>) -> Vec<u8> {
    bent(move |g| {
        let v = g.view(&data);
        let a = g.acc(v, kind, shape, 8);
        g.j["meshes"][0]["primitives"][0]["attributes"][name] = json!(a);
    })
}

/// the box, and a clip on its node
fn clip(path: &'static str, times: Vec<f32>, values: Vec<f32>) -> Vec<u8> {
    bent(move |g| {
        g.clip("idle", 0, path, &times, &values);
    })
}

/// an accessor without numbers: as many zeros as it says
fn hollow(g: &mut Glb, kind: u32, shape: &str, count: u64) -> usize {
    g.list("accessors")
        .push(json!({ "componentType": kind, "type": shape, "count": count }));
    g.list("accessors").len() - 1
}

/// a skinned box, one list of its numbers replaced by `count` zeros
fn many(name: &'static str, kind: u32, shape: &'static str, count: u64) -> Vec<u8> {
    let mut g = skinned(2, 0);
    let a = hollow(&mut g, kind, shape, count);
    g.j["meshes"][0]["primitives"][0]["attributes"][name] = json!(a);
    g.bytes()
}

/// a box with a shape that a face uses; its list of places is an accessor of `count` zeros
fn many_in_a_shape(count: u64) -> Vec<u8> {
    let mut g = Glb::one_box();
    let a = hollow(&mut g, F32, "VEC3", count);
    g.j["accessors"][a]["min"] = json!([0.0, 0.0, 0.0]);
    g.j["accessors"][a]["max"] = json!([0.0, 0.0, 0.0]);
    g.j["meshes"][0]["primitives"][0]["targets"] = json!([{ "POSITION": a }]);
    let b = json!([{ "node": 0, "index": 0, "weight": 1.0 }]);
    g.extension(
        "VRMC_vrm",
        json!({ "expressions": { "preset": { "happy": { "morphTargetBinds": b } } } }),
    );
    g.bytes()
}

/// a box and a clip whose times or turns are an accessor of `count` zeros
fn many_in_a_clip(times: bool, count: u64) -> Vec<u8> {
    bent(move |g| {
        let i = g.floats("SCALAR", 1, &[0.0, 1.0]);
        let o = g.floats("VEC4", 4, &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
        let h = hollow(g, F32, if times { "SCALAR" } else { "VEC4" }, count);
        if times {
            g.track("idle", 0, "rotation", h, o);
        } else {
            g.track("idle", 0, "rotation", i, h);
        }
    })
}

fn sparse(count: u64, indices: Vec<u8>, kind: u32, values: Vec<f32>) -> Vec<u8> {
    bent(move |g| {
        let i = g.view(&indices);
        let v = g.view(&floats_of(&values));
        let a = g.j["meshes"][0]["primitives"][0]["attributes"]["POSITION"]
            .as_u64()
            .expect("a number") as usize;
        g.j["accessors"][a]["sparse"] = json!({ "count": count, "indices": { "bufferView": i, "componentType": kind }, "values": { "bufferView": v } });
    })
}

fn accessor(k: &'static str, v: Value) -> Vec<u8> {
    bent(move |g| g.j["accessors"][0][k] = v.clone())
}

fn node(v: Value) -> Vec<u8> {
    bent(move |g| {
        for (k, x) in v.as_object().expect("an object") {
            g.j["nodes"][0][k] = x.clone();
        }
    })
}

fn head(len: u32, body: &[u8]) -> Vec<u8> {
    [
        b"glTF",
        &2u32.to_le_bytes()[..],
        &len.to_le_bytes()[..],
        body,
    ]
    .concat()
}

const NUM: &[R] = &[R::Numbers];
const BROKEN: &[R] = &[R::Broken];
const KEYS: &[R] = &[R::ClipKeys];
const CUT: &[R] = &[R::CutOff];
/// the gltf crate's own check is the one that finds it, or ours behind it
const WRONG: &[R] = &[R::Broken, R::Numbers, R::CutOff];

/// all of them
pub fn list() -> Vec<Bad> {
    let mut v = outside();
    v.extend(json_text());
    v.extend(nodes());
    v.extend(accessors());
    v.extend(numbers());
    v.extend(skins());
    v.extend(pictures());
    v.extend(clips());
    v.extend(extensions());
    v.extend(surfaces());
    v.extend(slow());
    v
}

fn outside() -> Vec<Bad> {
    let json = || Glb::one_box().bytes();
    vec![
        bad("nothing at all", No(&[R::NotGltf]), Vec::new),
        bad("one byte", No(&[R::NotGltf]), || b"g".to_vec()),
        bad("only the word", No(CUT), || b"glTF".to_vec()),
        bad("only the head", No(CUT), || head(12, &[])),
        bad("a text file", No(&[R::NotGltf]), || {
            b"{\"asset\":{\"version\":\"2.0\"}}".to_vec()
        }),
        bad("zeros", No(&[R::NotGltf]), || vec![0; 4096]),
        bad("version 1", No(&[R::NotGltf]), move || {
            let mut d = json();
            d[4] = 1;
            d
        }),
        bad("version 3", No(&[R::NotGltf]), move || {
            let mut d = json();
            d[4] = 3;
            d
        }),
        bad("a length of 4 GB", No(CUT), move || {
            let mut d = json();
            d[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
            d
        }),
        bad("a length of nothing", No(CUT), move || {
            let mut d = json();
            d[8..12].copy_from_slice(&0u32.to_le_bytes());
            d
        }),
        bad("a length one too short", No(CUT), move || {
            let mut d = json();
            let n = d.len() as u32 - 1;
            d[8..12].copy_from_slice(&n.to_le_bytes());
            d
        }),
        bad("a JSON part of 4 GB", No(CUT), move || {
            let mut d = json();
            d[12..16].copy_from_slice(&u32::MAX.to_le_bytes());
            d
        }),
        bad("a JSON part of nothing", No(BROKEN), || {
            head(20, b"\0\0\0\0JSON")
        }),
        bad("numbers before the JSON", No(&[R::NotGltf]), || {
            head(28, b"\x08\0\0\0BIN\0abcdefgh")
        }),
        bad("two JSON parts", Yes, || {
            // the second one is a part nobody knows
            let d = Glb::one_box().bytes();
            let mut o = d.clone();
            o.extend(b"\x04\0\0\0JSON{}  ");
            let n = o.len() as u32;
            o[8..12].copy_from_slice(&n.to_le_bytes());
            o
        }),
        bad("a million empty parts", Yes, || {
            let mut d = Glb::one_box().bytes();
            for _ in 0..1_000_000 {
                d.extend(b"\0\0\0\0NOPE");
            }
            let n = d.len() as u32;
            d[8..12].copy_from_slice(&n.to_le_bytes());
            d
        }),
        bad("rubbish behind the end", Yes, || {
            let mut d = Glb::one_box().bytes();
            d.extend(vec![0xff; 100_000]);
            d
        }),
        bad("no numbers", No(CUT), || {
            let g = Glb::one_box();
            let mut j = g.j.clone();
            j["buffers"] = json!([{ "byteLength": g.bin.len() }]);
            j.as_object_mut().expect("an object").remove("materials");
            glb::raw(&serde_json::to_vec(&j).expect("json"), None)
        }),
        bad("fewer numbers than it says", No(CUT), || {
            bent(|g| g.j["buffers"] = json!([{ "byteLength": g.bin.len() + 100 }]))
        }),
        bad("numbers of 16 EB", No(WRONG), || {
            bent(|g| g.j["buffers"] = json!([{ "byteLength": u64::MAX }]))
        }),
        bad("a second buffer without bytes", No(CUT), || {
            bent(|g| {
                let n = g.bin.len();
                g.j["buffers"] = json!([{ "byteLength": n }, { "byteLength": n }]);
            })
        }),
        bad("numbers in another file", No(&[R::OtherFiles]), || {
            bent(|g| g.j["buffers"] = json!([{ "byteLength": 100, "uri": "../../etc/passwd" }]))
        }),
        bad("numbers behind an address", No(&[R::OtherFiles]), || {
            bent(|g| {
                g.j["buffers"] =
                    json!([{ "byteLength": 100, "uri": "https://example.invalid/x.bin" }])
            })
        }),
        bad("numbers on the disk", No(&[R::OtherFiles]), || {
            bent(|g| g.j["buffers"] = json!([{ "byteLength": 100, "uri": "file:///dev/zero" }]))
        }),
        bad(
            "numbers in a data address without base64",
            No(&[R::OtherFiles]),
            || {
                bent(|g| {
                    g.j["buffers"] = json!([{ "byteLength": 4, "uri": "data:text/plain,abcd" }])
                })
            },
        ),
        bad(
            "numbers in a data address that is too short",
            No(CUT),
            || {
                bent(|g| {
                    g.j["buffers"] = json!([{ "byteLength": 100, "uri": "data:;base64,AAAA" }])
                })
            },
        ),
        bad("numbers in a data address of rubbish", No(CUT), || {
            bent(|g| {
                g.j["buffers"] =
                    json!([{ "byteLength": 100, "uri": "data:;base64,\u{1F600}%%%%====" }])
            })
        }),
    ]
}

fn json_text() -> Vec<Bad> {
    let raw = |s: &'static [u8]| move || glb::raw(s, None);
    vec![
        bad("JSON: not text", No(BROKEN), raw(b"\xff\xfe\xfd{}")),
        bad("JSON: null", No(BROKEN), raw(b"null")),
        bad("JSON: a list", No(BROKEN), raw(b"[]")),
        bad("JSON: an empty object", No(BROKEN), raw(b"{}")),
        bad(
            "JSON: a string that does not end",
            No(BROKEN),
            raw(b"{\"asset\":\""),
        ),
        bad(
            "JSON: a string that ends in a backslash",
            No(BROKEN),
            raw(b"{\"asset\":\"\\"),
        ),
        bad(
            "JSON: more ends than beginnings",
            No(BROKEN),
            raw(b"{}]}]}"),
        ),
        bad(
            "JSON: a hundred thousand brackets",
            No(&[R::TooMuchText]),
            || glb::raw("[".repeat(100_000).as_bytes(), None),
        ),
        bad("JSON: sixty brackets, not closed", No(BROKEN), || {
            glb::raw("[".repeat(60).as_bytes(), None)
        }),
        bad("JSON: a number of a million digits", Any, || {
            text(|t| {
                t.replacen(
                    "\"scene\":0",
                    &format!("\"extras\":{},\"scene\":0", "9".repeat(1_000_000)),
                    1,
                )
            })
        }),
        bad("JSON: 1e999999", Any, || {
            text(|t| t.replacen("\"scene\":0", "\"extras\":1e999999,\"scene\":0", 1))
        }),
        bad("JSON: a name of 20 MB", Yes, || {
            text(|t| t.replacen("\"figure\"", &format!("\"{}\"", "x".repeat(20 << 20)), 1))
        }),
        bad("JSON: the same key twice", Any, || {
            text(|t| t.replacen("\"scene\":0", "\"scene\":0,\"scene\":0", 1))
        }),
        bad("JSON: version 3.0", Any, || {
            bent(|g| g.j["asset"]["version"] = json!("3.0"))
        }),
        bad("JSON: no asset", No(BROKEN), || {
            bent(|g| {
                g.j.as_object_mut().expect("an object").remove("asset");
            })
        }),
        bad("JSON: a scene that is not there", No(WRONG), || {
            bent(|g| g.j["scene"] = json!(7))
        }),
        bad("JSON: scene number -1", No(BROKEN), || {
            bent(|g| g.j["scene"] = json!(-1))
        }),
        bad("JSON: scene number 1.5", No(BROKEN), || {
            bent(|g| g.j["scene"] = json!(1.5))
        }),
        bad("JSON: scene number 18446744073709551615", No(WRONG), || {
            text(|t| t.replacen("\"scene\":0", "\"scene\":18446744073709551615", 1))
        }),
        bad("JSON: no scenes", Yes, || {
            bent(|g| {
                let o = g.j.as_object_mut().expect("an object");
                o.remove("scene");
                o.remove("scenes");
            })
        }),
        bad("JSON: no meshes", No(&[R::NoMesh]), || {
            let mut g = Glb::new();
            g.node(json!({}));
            g.bytes()
        }),
        bad(
            "JSON: nothing in the scene",
            No(&[R::NoMesh, R::Broken]),
            || bent(|g| g.j["scenes"] = json!([{ "nodes": [] }])),
        ),
        bad("JSON: extras of all kinds", Yes, || {
            bent(|g| {
                for x in [
                    json!(1),
                    json!("x"),
                    json!([1, [2]]),
                    json!({ "slot": 5, "kind": ["hair"], "ao": "yes" }),
                    Value::Null,
                ] {
                    g.material(json!({ "extras": x }));
                }
            })
        }),
    ]
}

fn nodes() -> Vec<Bad> {
    vec![
        bad("nodes: its own child", No(&[R::Loop]), || {
            node(json!({ "children": [0] }))
        }),
        bad("nodes: two in a ring", No(&[R::Loop]), || {
            bent(|g| {
                g.node(json!({ "children": [0] }));
                g.j["nodes"][0]["children"] = json!([1]);
            })
        }),
        bad("nodes: eight thousand in a ring", No(&[R::Loop]), || {
            bent(|g| {
                let n = 8000;
                for k in 1..n {
                    g.node(json!({ "children": [(k + 1) % n] }));
                }
                g.j["nodes"][0]["children"] = json!([1]);
            })
        }),
        bad("nodes: a ring beside the figure", No(&[R::Loop]), || {
            bent(|g| {
                g.list("nodes").push(json!({ "children": [2] }));
                g.list("nodes").push(json!({ "children": [1] }));
            })
        }),
        bad("nodes: two parents", No(&[R::Loop]), || {
            bent(|g| {
                g.node(json!({ "children": [2] }));
                g.list("nodes").push(json!({}));
                g.j["nodes"][0]["children"] = json!([2]);
            })
        }),
        bad("nodes: the same child twice", No(&[R::Loop]), || {
            bent(|g| {
                g.list("nodes").push(json!({}));
                g.j["nodes"][0]["children"] = json!([1, 1]);
            })
        }),
        bad("nodes: a child that is not there", No(WRONG), || {
            node(json!({ "children": [5] }))
        }),
        bad("nodes: a mesh that is not there", No(WRONG), || {
            node(json!({ "mesh": 5 }))
        }),
        bad("nodes: a skin that is not there", No(WRONG), || {
            node(json!({ "skin": 5 }))
        }),
        bad("nodes: a camera that is not there", No(WRONG), || {
            node(json!({ "camera": 5 }))
        }),
        bad(
            "nodes: a scene that shows one that is not there",
            No(WRONG),
            || bent(|g| g.j["scenes"][0]["nodes"] = json!([0, 9])),
        ),
        bad("nodes: a scene that shows the same one often", Yes, || {
            bent(|g| g.j["scenes"][0]["nodes"] = json!(vec![0; 10_000]))
        }),
        bad("nodes: names cut in the middle of a letter", Yes, || {
            // as long as "leftThumbProximal", with a letter of two bytes where one of its words
            // ends
            bent(|g| {
                for n in ["lef\u{e9}humbProximal", "leftThum\u{e9}roximal"] {
                    g.node(json!({ "name": n }));
                }
            })
        }),
        bad("nodes: moved to 1e30", No(NUM), || {
            node(json!({ "translation": [1e30, 0.0, 0.0] }))
        }),
        bad("nodes: moved to 1e300", No(WRONG), || {
            node(json!({ "translation": [1e300, 0.0, 0.0] }))
        }),
        bad("nodes: size 1e30", No(NUM), || {
            node(json!({ "scale": [1e30, 1e30, 1e30] }))
        }),
        bad("nodes: size 0", No(NUM), || {
            node(json!({ "scale": [0.0, 0.0, 0.0] }))
        }),
        bad("nodes: size 1e-30", No(NUM), || {
            node(json!({ "scale": [1e-30, 1e-30, 1e-30] }))
        }),
        bad("nodes: as large as it may be, twice", Any, || {
            bent(|g| {
                g.j["nodes"][0]["scale"] = json!([9e8, 9e8, 9e8]);
                g.list("nodes")
                    .push(json!({ "scale": [9e8, 9e8, 9e8], "children": [0] }));
                g.j["scenes"][0]["nodes"] = json!([1]);
            })
        }),
        bad("nodes: turned by nothing", Yes, || {
            node(json!({ "rotation": [0.0, 0.0, 0.0, 0.0] }))
        }),
        bad("nodes: turned by 1e20", No(NUM), || {
            node(json!({ "rotation": [1e20, 0.0, 0.0, 1.0] }))
        }),
        bad("nodes: a matrix of zeros", Any, || {
            node(json!({ "matrix": vec![0.0; 16] }))
        }),
        bad("nodes: a matrix of 1e30", No(NUM), || {
            node(json!({ "matrix": vec![1e30; 16] }))
        }),
        bad("nodes: a matrix that mirrors", Yes, || {
            node(
                json!({ "matrix": [-1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0] }),
            )
        }),
        bad("nodes: a matrix with a projection", Any, || {
            node(
                json!({ "matrix": [1.0, 0.0, 0.0, 5.0, 0.0, 1.0, 0.0, 5.0, 0.0, 0.0, 1.0, 5.0, 0.0, 0.0, 0.0, 0.0] }),
            )
        }),
        bad("nodes: weights of shapes nobody has", Any, || {
            node(json!({ "weights": vec![1.0; 10_000] }))
        }),
    ]
}

fn accessors() -> Vec<Bad> {
    vec![
        bad("accessor: no places", No(WRONG), || {
            bent(|g| g.j["meshes"][0]["primitives"][0]["attributes"] = json!({}))
        }),
        bad("accessor: places that are not there", No(WRONG), || {
            bent(|g| g.j["meshes"][0]["primitives"][0]["attributes"]["POSITION"] = json!(99))
        }),
        bad("accessor: indices that are not there", No(WRONG), || {
            bent(|g| g.j["meshes"][0]["primitives"][0]["indices"] = json!(99))
        }),
        bad("accessor: a view that is not there", No(WRONG), || {
            accessor("bufferView", json!(99))
        }),
        bad("accessor: a buffer that is not there", No(WRONG), || {
            bent(|g| g.j["bufferViews"][0]["buffer"] = json!(99))
        }),
        bad(
            "accessor: without a view, and four thousand million places",
            No(&[R::Vertices]),
            || {
                bent(|g| {
                    g.j["accessors"][0]
                        .as_object_mut()
                        .expect("an object")
                        .remove("bufferView");
                    g.j["accessors"][0]["count"] = json!(u32::MAX);
                })
            },
        ),
        bad(
            "accessor: without a view, and 16 EB of places",
            No(&[R::Vertices, R::Numbers, R::Broken]),
            || {
                bent(|g| {
                    g.j["accessors"][0]
                        .as_object_mut()
                        .expect("an object")
                        .remove("bufferView");
                    g.j["accessors"][0]["count"] = json!(u64::MAX);
                })
            },
        ),
        bad(
            "accessor: without a view, all places the same",
            No(NUM),
            || {
                bent(|g| {
                    g.j["accessors"][0]
                        .as_object_mut()
                        .expect("an object")
                        .remove("bufferView");
                })
            },
        ),
        bad("accessor: indices without a view", No(NUM), || {
            bent(|g| {
                // every triangle is the same point: the figure has no height
                g.j["accessors"][1]
                    .as_object_mut()
                    .expect("an object")
                    .remove("bufferView");
            })
        }),
        bad(
            "accessor: indices without a view, four thousand million",
            No(&[R::Triangles]),
            || {
                bent(|g| {
                    g.j["accessors"][1]
                        .as_object_mut()
                        .expect("an object")
                        .remove("bufferView");
                    g.j["accessors"][1]["count"] = json!(u32::MAX);
                })
            },
        ),
        bad("accessor: four thousand million normals", No(NUM), || {
            many("NORMAL", F32, "VEC3", u32::MAX as u64)
        }),
        bad(
            "accessor: four thousand million places in the picture",
            No(NUM),
            || many("TEXCOORD_0", F32, "VEC2", u32::MAX as u64),
        ),
        bad("accessor: four thousand million colours", No(NUM), || {
            many("COLOR_0", F32, "VEC4", u32::MAX as u64)
        }),
        bad("accessor: four thousand million joints", No(NUM), || {
            many("JOINTS_0", U16, "VEC4", u32::MAX as u64)
        }),
        bad("accessor: four thousand million weights", No(NUM), || {
            many("WEIGHTS_0", F32, "VEC4", u32::MAX as u64)
        }),
        bad(
            "accessor: four thousand million places in a shape",
            No(NUM),
            || many_in_a_shape(u32::MAX as u64),
        ),
        bad("accessor: four thousand million times", No(KEYS), || {
            many_in_a_clip(true, u32::MAX as u64)
        }),
        bad("accessor: four thousand million turns", No(KEYS), || {
            many_in_a_clip(false, u32::MAX as u64)
        }),
        bad("accessor: four thousand million matrices", Yes, || {
            // only the first ones are looked at
            let mut g = skinned(2, 0);
            let a = hollow(&mut g, F32, "MAT4", u32::MAX as u64);
            g.list("accessors")[a]["count"] = json!(u32::MAX);
            let same: Vec<f32> = (0..2)
                .flat_map(|_| {
                    [
                        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0,
                        1.0,
                    ]
                })
                .collect();
            let b = g.floats("MAT4", 16, &same);
            g.j["skins"][0]["inverseBindMatrices"] = json!(b);
            g.list("skins")
                .push(json!({ "joints": [1], "inverseBindMatrices": a }));
            g.bytes()
        }),
        bad("accessor: more places than bytes", No(CUT), || {
            accessor("count", json!(100_000))
        }),
        bad("accessor: one place more than bytes", No(CUT), || {
            accessor("count", json!(9))
        }),
        bad("accessor: no places in it", No(WRONG), || {
            accessor("count", json!(0))
        }),
        bad("accessor: places count -1", No(BROKEN), || {
            accessor("count", json!(-1))
        }),
        bad("accessor: begins behind its view", No(CUT), || {
            accessor("byteOffset", json!(1_000_000))
        }),
        bad("accessor: begins at 16 EB", No(WRONG), || {
            accessor("byteOffset", json!(u64::MAX))
        }),
        bad(
            "accessor: begins in the middle of a number",
            No(WRONG),
            || accessor("byteOffset", json!(1)),
        ),
        bad("accessor: places of two numbers", No(WRONG), || {
            accessor("type", json!("VEC2"))
        }),
        bad("accessor: places that are matrices", No(WRONG), || {
            accessor("type", json!("MAT4"))
        }),
        bad("accessor: a shape nobody knows", No(BROKEN), || {
            accessor("type", json!("VEC9"))
        }),
        bad("accessor: a type nobody knows", No(BROKEN), || {
            accessor("componentType", json!(9999))
        }),
        bad("accessor: places as bytes", Any, || {
            accessor("componentType", json!(U8))
        }),
        bad("accessor: places as bytes between -1 and 1", Any, || {
            bent(|g| {
                g.j["accessors"][0]["componentType"] = json!(5120);
                g.j["accessors"][0]["normalized"] = json!(true);
            })
        }),
        bad("accessor: places as whole numbers", Any, || {
            accessor("componentType", json!(U32))
        }),
        bad("accessor: no bounds", Any, || {
            bent(|g| {
                let a = g.j["accessors"][0].as_object_mut().expect("an object");
                a.remove("min");
                a.remove("max");
            })
        }),
        bad("accessor: bounds that are words", Any, || {
            accessor("min", json!("low"))
        }),
        bad("accessor: bounds that lie", Yes, || {
            bent(|g| {
                g.j["accessors"][0]["min"] = json!([1e30, 1e30, 1e30]);
                g.j["accessors"][0]["max"] = json!([-1e30, -1e30, -1e30]);
            })
        }),
        bad("accessor: indices as floats", No(WRONG), || {
            bent(|g| g.j["accessors"][1]["componentType"] = json!(F32))
        }),
        bad("accessor: indices of three numbers", No(WRONG), || {
            bent(|g| g.j["accessors"][1]["type"] = json!("VEC3"))
        }),
        bad("accessor: indices that point outside", No(NUM), || {
            bent(|g| g.bin[96..100].copy_from_slice(&8u32.to_le_bytes()))
        }),
        bad("accessor: indices that point far outside", No(NUM), || {
            bent(|g| g.bin[96..100].copy_from_slice(&u32::MAX.to_le_bytes()))
        }),
        bad("accessor: 35 indices", Yes, || {
            bent(|g| g.j["accessors"][1]["count"] = json!(35))
        }),
        bad("accessor: two indices", No(&[R::NoMesh]), || {
            bent(|g| g.j["accessors"][1]["count"] = json!(2))
        }),
        bad("accessor: no indices, eight places", Yes, || {
            bent(|g| {
                g.j["meshes"][0]["primitives"][0]
                    .as_object_mut()
                    .expect("an object")
                    .remove("indices");
            })
        }),
        bad("view: longer than its buffer", No(CUT), || {
            bent(|g| g.j["bufferViews"][0]["byteLength"] = json!(1_000_000))
        }),
        bad("view: 16 EB", No(WRONG), || {
            bent(|g| g.j["bufferViews"][0]["byteLength"] = json!(u64::MAX))
        }),
        bad("view: begins behind its buffer", No(CUT), || {
            bent(|g| g.j["bufferViews"][0]["byteOffset"] = json!(1_000_000))
        }),
        bad("view: begins and ends at 16 EB", No(WRONG), || {
            bent(|g| {
                g.j["bufferViews"][0]["byteOffset"] = json!(u64::MAX - 50);
                g.j["bufferViews"][0]["byteLength"] = json!(100);
            })
        }),
        bad("view: steps of nothing", No(WRONG), || {
            bent(|g| g.j["bufferViews"][0]["byteStride"] = json!(0))
        }),
        bad("view: steps shorter than a place", No(WRONG), || {
            bent(|g| g.j["bufferViews"][0]["byteStride"] = json!(4))
        }),
        bad("view: steps of 16 EB", No(WRONG), || {
            bent(|g| g.j["bufferViews"][0]["byteStride"] = json!(u64::MAX))
        }),
        bad("view: steps of 252", No(CUT), || {
            bent(|g| g.j["bufferViews"][0]["byteStride"] = json!(252))
        }),
        bad("sparse: more than there are", No(WRONG), || {
            sparse(9, vec![0; 36], U32, vec![0.0; 27])
        }),
        bad("sparse: 16 EB", No(WRONG), || {
            sparse(u64::MAX, vec![0; 4], U32, vec![0.0; 3])
        }),
        bad("sparse: none", Any, || {
            sparse(0, vec![0; 4], U32, vec![0.0; 3])
        }),
        bad("sparse: a number outside", No(NUM), || {
            sparse(1, 8u32.to_le_bytes().to_vec(), U32, vec![0.0; 3])
        }),
        bad("sparse: numbers in a wrong type", No(WRONG), || {
            sparse(1, vec![0; 4], F32, vec![0.0; 3])
        }),
        bad("sparse: too few numbers", No(CUT), || {
            sparse(8, vec![0; 8], U32, vec![0.0; 24])
        }),
        bad("sparse: too few places", No(CUT), || {
            sparse(8, vec![0; 32], U32, vec![0.0; 12])
        }),
        bad("sparse: not a number", No(NUM), || {
            sparse(1, vec![0; 4], U32, vec![f32::NAN; 3])
        }),
        bad("sparse: as it should be", Yes, || {
            sparse(1, vec![0; 4], U32, vec![-0.3, 0.0, -0.2])
        }),
        bad("sparse: of indices", No(NUM), || {
            bent(|g| {
                let i = g.view(&[0; 4]);
                let v = g.view(&[0; 4]);
                g.j["accessors"][1]["sparse"] = json!({ "count": 1, "indices": { "bufferView": i, "componentType": U32 }, "values": { "bufferView": v } });
            })
        }),
        bad("sparse: views that are not there", No(WRONG), || {
            bent(
                |g| g.j["accessors"][0]["sparse"] = json!({ "count": 1, "indices": { "bufferView": 77, "componentType": U32 }, "values": { "bufferView": 78 } }),
            )
        }),
        bad("mesh: no parts", No(&[R::NoMesh, R::Broken]), || {
            bent(|g| g.j["meshes"][0]["primitives"] = json!([]))
        }),
        bad("mesh: lines", No(&[R::NoMesh]), || {
            bent(|g| g.j["meshes"][0]["primitives"][0]["mode"] = json!(1))
        }),
        bad("mesh: a mode nobody knows", No(BROKEN), || {
            bent(|g| g.j["meshes"][0]["primitives"][0]["mode"] = json!(77))
        }),
        bad("mesh: a material that is not there", No(WRONG), || {
            bent(|g| g.j["meshes"][0]["primitives"][0]["material"] = json!(77))
        }),
        bad("mesh: colours of two numbers", No(WRONG), || {
            attribute("COLOR_0", "VEC2", F32, vec![0; 64])
        }),
        bad("mesh: too few colours", No(WRONG), || {
            attribute("COLOR_0", "VEC4", U8, vec![0; 8])
        }),
        bad("mesh: half of the normals", No(NUM), || {
            many("NORMAL", F32, "VEC3", 4)
        }),
        bad("mesh: half of the places in the picture", No(NUM), || {
            many("TEXCOORD_0", F32, "VEC2", 4)
        }),
        bad("mesh: half of the colours", No(NUM), || {
            many("COLOR_0", F32, "VEC4", 4)
        }),
        bad("mesh: half of the joints", No(NUM), || {
            many("JOINTS_0", U16, "VEC4", 4)
        }),
        bad("mesh: half of the weights", No(NUM), || {
            many("WEIGHTS_0", F32, "VEC4", 4)
        }),
        bad("mesh: half of the places of a shape", No(NUM), || {
            many_in_a_shape(4)
        }),
        bad("mesh: joints of two numbers", No(WRONG), || {
            let mut g = skinned(2, 0);
            let v = g.view(&[0; 32]);
            let a = g.acc(v, U16, "VEC2", 8);
            g.j["meshes"][0]["primitives"][0]["attributes"]["JOINTS_0"] = json!(a);
            g.bytes()
        }),
        bad("mesh: joints that are floats", No(WRONG), || {
            many("JOINTS_0", F32, "VEC4", 8)
        }),
        bad("mesh: joints and no skin", Yes, || {
            attribute("JOINTS_0", "VEC4", U8, vec![200; 32])
        }),
        bad("mesh: joints without weights", Yes, || {
            let mut g = skinned(2, 0);
            g.j["meshes"][0]["primitives"][0]["attributes"]
                .as_object_mut()
                .expect("an object")
                .remove("WEIGHTS_0");
            g.bytes()
        }),
        bad("mesh: an attribute nobody knows", Any, || {
            attribute("_MOOD", "SCALAR", U8, vec![0; 8])
        }),
        bad("mesh: a name that is none", Any, || {
            attribute("TEXCOORD_99999999999999999999", "VEC2", F32, vec![0; 64])
        }),
    ]
}

fn numbers() -> Vec<Bad> {
    let six = |x: f32| move || floats_of(&[x; 24]);
    vec![
        bad("numbers: a place that is not a number", No(NUM), || {
            place([f32::NAN, 0.0, 0.0])
        }),
        bad("numbers: a place without end", No(NUM), || {
            place([0.0, f32::INFINITY, 0.0])
        }),
        bad("numbers: a place at -1e38", No(NUM), || {
            place([-1e38, 0.0, 0.0])
        }),
        bad(
            "numbers: a place at 1e8",
            No(&[R::Cover, R::Numbers]),
            || place([1e8, 0.0, 0.0]),
        ),
        bad("numbers: a place at 1e-44", Yes, || {
            place([1e-44, 1.7, 0.1])
        }),
        bad("numbers: normals that are none", Yes, move || {
            attribute("NORMAL", "VEC3", F32, six(f32::NAN)())
        }),
        bad("numbers: normals without end", Yes, move || {
            attribute("NORMAL", "VEC3", F32, six(f32::INFINITY)())
        }),
        bad("numbers: normals of nothing", Yes, move || {
            attribute("NORMAL", "VEC3", F32, six(0.0)())
        }),
        bad("numbers: normals of 1e8", Yes, move || {
            attribute("NORMAL", "VEC3", F32, six(1e8)())
        }),
        bad("numbers: places in the picture that are none", Yes, || {
            attribute("TEXCOORD_0", "VEC2", F32, floats_of(&[f32::NAN; 16]))
        }),
        bad("numbers: places in the picture far away", Yes, || {
            let mut g = Glb::one_box();
            let m = g.shown_picture(&glb::png(4, 4), "image/png");
            g.j["meshes"][0]["primitives"][0]["material"] = json!(m);
            g.j["materials"][m]["pbrMetallicRoughness"]["baseColorTexture"]["extensions"] = json!({ "KHR_texture_transform": { "offset": [3e38, -3e38], "scale": [3e38, 3e38] } });
            let v = g.view(&floats_of(&[9e8; 16]));
            let a = g.acc(v, F32, "VEC2", 8);
            g.j["meshes"][0]["primitives"][0]["attributes"]["TEXCOORD_0"] = json!(a);
            g.bytes()
        }),
        bad("numbers: colours that are none", Yes, || {
            attribute("COLOR_0", "VEC4", F32, floats_of(&[f32::NAN; 32]))
        }),
        bad("numbers: colours of 1e38", Yes, || {
            attribute("COLOR_0", "VEC4", F32, floats_of(&[1e38; 32]))
        }),
        bad("numbers: a material's colour of 1e38", Any, || {
            bent(|g| {
                g.material(json!({ "pbrMetallicRoughness": { "baseColorFactor": [1e38, 1e38, 1e38, 1e38] }, "alphaMode": "BLEND" }));
                g.j["meshes"][0]["primitives"][0]["material"] = json!(0);
            })
        }),
        bad("numbers: a material's colour of 1e300", Any, || {
            bent(|g| {
                g.material(json!({ "pbrMetallicRoughness": { "baseColorFactor": [1e300, 0.0, 0.0, 1.0] } }));
                g.j["meshes"][0]["primitives"][0]["material"] = json!(0);
            })
        }),
        bad("numbers: a cut-off of -1e38", Any, || {
            bent(|g| {
                g.material(json!({ "alphaMode": "MASK", "alphaCutoff": -1e38 }));
                g.j["meshes"][0]["primitives"][0]["material"] = json!(0);
            })
        }),
        bad("numbers: a material of toons of 1e300", Yes, || {
            bent(|g| {
                let t = json!({ "shadeColorFactor": [1e300, -1e300, "red"], "shadingShiftFactor": -1e300, "shadingToonyFactor": 1e300 });
                g.material(json!({ "extensions": { "VRMC_materials_mtoon": t } }));
                g.j["meshes"][0]["primitives"][0]["material"] = json!(0);
            })
        }),
        bad(
            "numbers: a set of picture places that is not there",
            Yes,
            || {
                let mut g = Glb::one_box();
                let m = g.shown_picture(&glb::png(4, 4), "image/png");
                g.j["materials"][m]["pbrMetallicRoughness"]["baseColorTexture"]["texCoord"] =
                    json!(u32::MAX);
                g.j["meshes"][0]["primitives"][0]["material"] = json!(m);
                g.bytes()
            },
        ),
    ]
}

fn skins() -> Vec<Bad> {
    let weights = |w: [f32; 4]| {
        move || {
            let mut g = skinned(4, 1);
            let a = g.floats("VEC4", 4, &w.repeat(8));
            g.j["meshes"][0]["primitives"][0]["attributes"]["WEIGHTS_0"] = json!(a);
            g.bytes()
        }
    };
    let binds = |v: f32, n: usize| {
        move || {
            let mut g = skinned(4, 1);
            let a = g.floats("MAT4", 16, &vec![v; 16 * n]);
            g.j["skins"][0]["inverseBindMatrices"] = json!(a);
            g.bytes()
        }
    };
    vec![
        bad("skin: as it should be", Yes, || skinned(4, 1).bytes()),
        bad("skin: no joints", No(WRONG), || {
            let mut g = skinned(1, 0);
            g.j["skins"][0]["joints"] = json!([]);
            g.bytes()
        }),
        bad("skin: a joint that is not there", No(WRONG), || {
            let mut g = skinned(1, 0);
            g.j["skins"][0]["joints"] = json!([99]);
            g.bytes()
        }),
        bad(
            "skin: a vertex on a joint that is not there",
            No(NUM),
            || skinned(4, 4).bytes(),
        ),
        bad("skin: a vertex on joint 65535", No(NUM), || {
            skinned(4, 65535).bytes()
        }),
        bad("skin: hangs on the node that it moves", Any, || {
            let mut g = skinned(1, 0);
            g.j["skins"][0]["joints"] = json!([0]);
            g.bytes()
        }),
        bad("skin: the same joint a thousand times", Yes, || {
            let mut g = skinned(1, 0);
            g.j["skins"][0]["joints"] = json!(vec![1; 1000]);
            g.bytes()
        }),
        bad("skin: a skeleton that is not there", No(WRONG), || {
            let mut g = skinned(1, 0);
            g.j["skins"][0]["skeleton"] = json!(99);
            g.bytes()
        }),
        bad("skin: weights that are none", Yes, weights([f32::NAN; 4])),
        bad(
            "skin: weights without end",
            Yes,
            weights([f32::INFINITY, 1.0, 0.0, 0.0]),
        ),
        bad(
            "skin: weights below nothing",
            Yes,
            weights([-1.0, -2.0, -3.0, -4.0]),
        ),
        bad("skin: no weight at all", Yes, weights([0.0; 4])),
        bad("skin: weights of 1e-30", Yes, weights([1e-30; 4])),
        bad("skin: weights of 1e30", Yes, weights([1e30; 4])),
        bad("skin: fewer matrices than joints", No(NUM), binds(1.0, 3)),
        bad("skin: matrices that are none", No(NUM), binds(f32::NAN, 4)),
        bad("skin: matrices of 1e30", No(NUM), binds(1e30, 4)),
        // all of it becomes one line, 300,000 km long, which is made 1.7 m tall again
        bad("skin: matrices of 1e8", Any, binds(1e8, 4)),
        bad("skin: matrices of nothing", No(NUM), binds(0.0, 4)),
        bad("skin: matrices that are not there", No(WRONG), || {
            let mut g = skinned(1, 0);
            g.j["skins"][0]["inverseBindMatrices"] = json!(99);
            g.bytes()
        }),
        bad("skin: matrices that are places", No(WRONG), || {
            let mut g = skinned(1, 0);
            g.j["skins"][0]["inverseBindMatrices"] = json!(0);
            g.bytes()
        }),
    ]
}

fn pictures() -> Vec<Bad> {
    let rows = |w: usize, h: usize| zeros((w * 4 + 1) * h + 1);
    const BROKEN_PICTURE: &[R] = &[R::PictureBroken];
    const LARGE: &[R] = &[R::PictureSize, R::Pictures];
    vec![
        bad("picture: none", No(BROKEN_PICTURE), || {
            picture(vec![0; 4], "image/png")
        }),
        bad("picture: text", No(BROKEN_PICTURE), || {
            picture(
                b"<svg xmlns='http://www.w3.org/2000/svg'/>".to_vec(),
                "image/png",
            )
        }),
        bad("picture: WebP", No(BROKEN_PICTURE), || {
            picture(b"RIFF\x20\0\0\0WEBPVP8 ".to_vec(), "image/png")
        }),
        bad("picture: a kind that is not its own", Yes, || {
            picture(glb::jpeg(8, 8), "image/png")
        }),
        bad(
            "picture: neither bytes nor address",
            No(&[R::Broken]),
            || {
                bent(|g| {
                    g.j["images"] = json!([{ "mimeType": "image/png" }]);
                    g.j["textures"] = json!([{ "source": 0 }]);
                    g.material(
                        json!({ "pbrMetallicRoughness": { "baseColorTexture": { "index": 0 } } }),
                    );
                })
            },
        ),
        bad("picture: in another file", No(&[R::OtherFiles]), || {
            bent(|g| {
                g.j["images"] = json!([{ "uri": "/etc/passwd" }]);
                g.j["textures"] = json!([{ "source": 0 }]);
                g.material(
                    json!({ "pbrMetallicRoughness": { "baseColorTexture": { "index": 0 } } }),
                );
            })
        }),
        bad("picture: in another file that nobody shows", Yes, || {
            bent(|g| g.j["images"] = json!([{ "uri": "https://example.invalid/a.png" }]))
        }),
        bad("picture: a view that is not there", No(WRONG), || {
            bent(|g| {
                g.j["images"] = json!([{ "bufferView": 99, "mimeType": "image/png" }]);
                g.j["textures"] = json!([{ "source": 0 }]);
                g.material(
                    json!({ "pbrMetallicRoughness": { "baseColorTexture": { "index": 0 } } }),
                );
            })
        }),
        bad("picture: a texture that is not there", No(WRONG), || {
            bent(|g| {
                g.material(
                    json!({ "pbrMetallicRoughness": { "baseColorTexture": { "index": 9 } } }),
                );
            })
        }),
        bad(
            "picture: a texture of a picture that is not there",
            No(WRONG),
            || {
                bent(|g| {
                    g.j["textures"] = json!([{ "source": 9 }]);
                    g.material(
                        json!({ "pbrMetallicRoughness": { "baseColorTexture": { "index": 0 } } }),
                    );
                })
            },
        ),
        bad("picture: PNG of 30,000 x 30,000", No(LARGE), || {
            png_file(&[
                (b"IHDR", ihdr(30_000, 30_000, 8, 6, false)),
                (b"IDAT", zeros(100_000)),
                (b"IEND", vec![]),
            ])
        }),
        bad(
            "picture: PNG of 4 GB x 4 GB",
            No(&[R::PictureBroken, R::PictureSize]),
            || {
                png_file(&[
                    (b"IHDR", ihdr(u32::MAX, u32::MAX, 16, 6, false)),
                    (b"IDAT", zeros(1000)),
                    (b"IEND", vec![]),
                ])
            },
        ),
        bad("picture: PNG of 30,000 x 1", No(LARGE), || {
            png_file(&[
                (b"IHDR", ihdr(30_000, 1, 8, 6, false)),
                (b"IDAT", zeros(120_001)),
                (b"IEND", vec![]),
            ])
        }),
        bad("picture: PNG of 0 x 0", No(BROKEN_PICTURE), || {
            png_file(&[
                (b"IHDR", ihdr(0, 0, 8, 6, false)),
                (b"IDAT", zeros(10)),
                (b"IEND", vec![]),
            ])
        }),
        bad("picture: PNG of sixteen bits", Yes, || {
            png_file(&[
                (b"IHDR", ihdr(64, 64, 16, 6, false)),
                (b"IDAT", zeros((64 * 8 + 1) * 64 + 1)),
                (b"IEND", vec![]),
            ])
        }),
        bad("picture: PNG in seven passes", Yes, || {
            png_file(&[
                (b"IHDR", ihdr(64, 64, 8, 6, true)),
                (b"IDAT", zeros(40_000)),
                (b"IEND", vec![]),
            ])
        }),
        bad("picture: PNG of one bit", Yes, || {
            png_file(&[
                (b"IHDR", ihdr(4096, 4096, 1, 0, false)),
                (b"IDAT", zeros((512 + 1) * 4096 + 1)),
                (b"IEND", vec![]),
            ])
        }),
        bad(
            "picture: PNG with colours from a list, without the list",
            No(BROKEN_PICTURE),
            || {
                png_file(&[
                    (b"IHDR", ihdr(8, 8, 8, 3, false)),
                    (b"IDAT", zeros(100)),
                    (b"IEND", vec![]),
                ])
            },
        ),
        bad(
            "picture: PNG with a depth nobody knows",
            No(BROKEN_PICTURE),
            || {
                png_file(&[
                    (b"IHDR", ihdr(8, 8, 7, 6, false)),
                    (b"IDAT", zeros(400)),
                    (b"IEND", vec![]),
                ])
            },
        ),
        bad("picture: PNG without data", No(BROKEN_PICTURE), || {
            png_file(&[(b"IHDR", ihdr(8, 8, 8, 6, false)), (b"IEND", vec![])])
        }),
        bad(
            "picture: PNG with too little data",
            No(BROKEN_PICTURE),
            || {
                png_file(&[
                    (b"IHDR", ihdr(64, 64, 8, 6, false)),
                    (b"IDAT", zeros(300)),
                    (b"IEND", vec![]),
                ])
            },
        ),
        bad("picture: PNG without a head", No(BROKEN_PICTURE), || {
            png_file(&[(b"IDAT", zeros(300)), (b"IEND", vec![])])
        }),
        bad("picture: PNG with two heads", Any, move || {
            png_file(&[
                (b"IHDR", ihdr(8, 8, 8, 6, false)),
                (b"IHDR", ihdr(4000, 4000, 16, 6, false)),
                (b"IDAT", rows(8, 8)),
                (b"IEND", vec![]),
            ])
        }),
        bad(
            "picture: PNG with a part of 4 GB",
            No(BROKEN_PICTURE),
            || {
                let mut p = png_of(&[(b"IHDR", ihdr(8, 8, 8, 6, false)), (b"IDAT", zeros(300))]);
                p[33..37].copy_from_slice(&u32::MAX.to_be_bytes());
                picture(p, "image/png")
            },
        ),
        bad("picture: PNG with wrong sums", Any, || {
            let mut p = glb::png(8, 8);
            for k in 0..p.len() - 8 {
                if &p[k..k + 4] == b"IDAT" {
                    p[k + 6] ^= 1;
                }
            }
            picture(p, "image/png")
        }),
        bad("picture: PNG of 64 x 64 with 400 MB behind it", Any, || {
            png_file(&[
                (b"IHDR", ihdr(64, 64, 8, 6, false)),
                (b"IDAT", zeros(400 << 20)),
                (b"IEND", vec![]),
            ])
        }),
        bad(
            "picture: PNG with a colour profile of 400 MB",
            Any,
            move || {
                let icc = [&b"bomb\0\0"[..], &zeros(400 << 20)].concat();
                png_file(&[
                    (b"IHDR", ihdr(8, 8, 8, 6, false)),
                    (b"iCCP", icc),
                    (b"IDAT", rows(8, 8)),
                    (b"IEND", vec![]),
                ])
            },
        ),
        bad("picture: PNG with ten texts of 400 MB", Any, move || {
            let t = [&b"bomb\0\0"[..], &zeros(400 << 20)].concat();
            let mut c: Vec<(&[u8; 4], Vec<u8>)> = vec![(b"IHDR", ihdr(8, 8, 8, 6, false))];
            c.extend((0..10).map(|_| (b"zTXt", t.clone())));
            c.push((b"IDAT", rows(8, 8)));
            c.push((b"IEND", vec![]));
            png_file(&c)
        }),
        bad("picture: PNG with a million empty parts", Any, move || {
            let mut c: Vec<(&[u8; 4], Vec<u8>)> = vec![(b"IHDR", ihdr(8, 8, 8, 6, false))];
            c.extend((0..1_000_000).map(|_| (b"tIME", vec![])));
            c.push((b"IDAT", rows(8, 8)));
            c.push((b"IEND", vec![]));
            png_file(&c)
        }),
        bad(
            "picture: PNG that moves, four thousand million pictures",
            Any,
            move || {
                let actl = [u32::MAX.to_be_bytes(), 0u32.to_be_bytes()].concat();
                let fctl = [
                    &0u32.to_be_bytes()[..],
                    &8u32.to_be_bytes(),
                    &8u32.to_be_bytes(),
                    &[0; 8],
                    &[0, 1, 0, 1, 0, 0],
                ]
                .concat();
                png_file(&[
                    (b"IHDR", ihdr(8, 8, 8, 6, false)),
                    (b"acTL", actl),
                    (b"fcTL", fctl),
                    (b"IDAT", rows(8, 8)),
                    (b"IEND", vec![]),
                ])
            },
        ),
        bad("picture: JPEG of 65,535 x 65,535", No(LARGE), || {
            picture(jpeg_head(65_535, 65_535), "image/jpeg")
        }),
        bad("picture: JPEG of 4,096 x 4,096 without data", Any, || {
            picture(jpeg_head(4096, 4096), "image/jpeg")
        }),
        bad("picture: JPEG of 0 x 0", No(BROKEN_PICTURE), || {
            picture(jpeg_head(0, 0), "image/jpeg")
        }),
        bad("picture: JPEG cut off", Any, || {
            let j = glb::jpeg(64, 64);
            picture(j[..j.len() / 2].to_vec(), "image/jpeg")
        }),
        bad(
            "picture: JPEG, only its first bytes",
            No(BROKEN_PICTURE),
            || picture(vec![0xff, 0xd8, 0xff], "image/jpeg"),
        ),
        bad("picture: JPEG in many layers", Any, || {
            picture(progressive(512, 512, 20), "image/jpeg")
        }),
        bad(
            "picture: JPEG of 4,096 x 4,096 in ten thousand layers",
            Any,
            || picture(progressive(4096, 4096, 10_000), "image/jpeg"),
        ),
        bad("picture: JPEG of a hundred thousand notes", Any, || {
            let mut j = vec![0xff, 0xd8];
            for _ in 0..100_000 {
                j.extend([0xff, 0xfe, 0, 2]);
            }
            j.extend(&glb::jpeg(8, 8)[2..]);
            picture(j, "image/jpeg")
        }),
        bad(
            "picture: JPEG of 4,096 x 4,096 that is gone over 32 times",
            Yes,
            || picture(refining(4096, 4096, 1, 32, &[]), "image/jpeg"),
        ),
        bad(
            "picture: JPEG of 4,096 x 4,096 that is gone over 99 times",
            No(BROKEN_PICTURE),
            || picture(refining(4096, 4096, 1, 99, &[]), "image/jpeg"),
        ),
        bad(
            "picture: JPEG with four million lists of codes",
            No(BROKEN_PICTURE),
            || {
                let many = JPEG_TABLE.repeat(4_000_000);
                picture(refining(8, 8, 1, 2, &many), "image/jpeg")
            },
        ),
        bad(
            "picture: JPEG with a few lists of codes that are very long",
            Any,
            || {
                let long = [&[0xff, 0xc4, 0xff, 0xf2][..], &JPEG_TABLE[4..].repeat(3640)].concat();
                picture(refining(8, 8, 1, 2, &long.repeat(60)), "image/jpeg")
            },
        ),
        bad(
            "picture: sixty-four times one JPEG with 90 MB of notes",
            No(&[R::Pictures]),
            || {
                let notes = [0xff, 0xfe, 0, 2].repeat(90 << 18);
                same_picture(64, &refining(8, 8, 1, 2, &notes), "image/jpeg").bytes()
            },
        ),
        bad("picture: GIF", No(BROKEN_PICTURE), || {
            picture(b"GIF89a\xff\xff\xff\xff\0\0\0".to_vec(), "image/gif")
        }),
    ]
}

fn clips() -> Vec<Bad> {
    let turn = [0.0f32, 0.0, 0.0, 1.0];
    let two = [turn, turn].concat();
    vec![
        bad("clip: as it should be", Yes, {
            let two = two.clone();
            move || clip("rotation", vec![0.0, 1.0], two.clone())
        }),
        bad("clip: one key", Yes, move || {
            clip("rotation", vec![0.5], turn.to_vec())
        }),
        bad("clip: times that fall", No(KEYS), {
            let two = two.clone();
            move || clip("rotation", vec![1.0, 0.0], two.clone())
        }),
        bad("clip: all keys at one time", Yes, {
            let two = two.clone();
            move || clip("rotation", vec![0.0, 0.0], two.clone())
        }),
        bad("clip: times before the beginning", No(KEYS), {
            let two = two.clone();
            move || clip("rotation", vec![-1.0, 0.0], two.clone())
        }),
        bad("clip: a time that is not a number", No(KEYS), {
            let two = two.clone();
            move || clip("rotation", vec![0.0, f32::NAN], two.clone())
        }),
        bad("clip: a time without end", No(&[R::ClipKeys, R::Clips]), {
            let two = two.clone();
            move || clip("rotation", vec![0.0, f32::INFINITY], two.clone())
        }),
        bad("clip: eleven minutes", No(&[R::Clips]), {
            let two = two.clone();
            move || clip("rotation", vec![0.0, 660.0], two.clone())
        }),
        bad("clip: 1e8 seconds", No(&[R::Clips]), {
            let two = two.clone();
            move || clip("rotation", vec![0.0, 1e8], two.clone())
        }),
        bad("clip: fewer values than times", No(KEYS), move || {
            clip("rotation", vec![0.0, 1.0], turn.to_vec())
        }),
        bad("clip: turns that are no turns", No(KEYS), || {
            clip("rotation", vec![0.0, 1.0], vec![0.0; 8])
        }),
        bad("clip: turns that are not numbers", No(KEYS), || {
            clip("rotation", vec![0.0, 1.0], vec![f32::NAN; 8])
        }),
        bad("clip: turns of 1e30", No(KEYS), || {
            clip("rotation", vec![0.0, 1.0], vec![1e30; 8])
        }),
        bad("clip: two opposite turns", Yes, || {
            clip(
                "rotation",
                vec![0.0, 1.0],
                vec![0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 0.0],
            )
        }),
        bad("clip: the same turn the other way round", Yes, || {
            clip(
                "rotation",
                vec![0.0, 1.0],
                vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, -1.0],
            )
        }),
        bad("clip: wanders 1e8 metres away", Yes, || {
            clip(
                "translation",
                vec![0.0, 1.0],
                vec![0.0, 0.0, 0.0, 1e8, 0.0, 0.0],
            )
        }),
        bad("clip: wanders 1e30 metres away", No(KEYS), || {
            clip(
                "translation",
                vec![0.0, 1.0],
                vec![0.0, 0.0, 0.0, 1e30, 0.0, 0.0],
            )
        }),
        bad("clip: grows to 1e8", No(&[R::Cover]), || {
            clip("scale", vec![0.0, 1.0], vec![1.0, 1.0, 1.0, 1e8, 1e8, 1e8])
        }),
        bad("clip: shrinks to nothing", Yes, || {
            clip("scale", vec![0.0, 1.0], vec![1.0, 1.0, 1.0, 0.0, 0.0, 0.0])
        }),
        bad("clip: is mirrored on its way", Yes, || {
            clip("scale", vec![0.0, 1.0], vec![1.0, 1.0, 1.0, -1.0, 1.0, 1.0])
        }),
        bad(
            "clip: grows to 1e8 for an instant between two looks",
            Any,
            || {
                clip(
                    "scale",
                    vec![0.0, 0.1, 0.1001, 0.1002, 10.0],
                    [[1.0; 3], [1.0; 3], [1e8; 3], [1.0; 3], [1.0; 3]].concat(),
                )
            },
        ),
        bad(
            "clip: a node that is not there",
            No(&[R::ClipKeys, R::Broken]),
            {
                let two = two.clone();
                move || {
                    bent(|g| {
                        g.clip("x", 99, "rotation", &[0.0, 1.0], &two);
                    })
                }
            },
        ),
        bad(
            "clip: a path nobody knows",
            No(&[R::ClipKeys, R::Broken]),
            {
                let two = two.clone();
                move || {
                    bent(|g| {
                        g.clip("x", 0, "colour", &[0.0, 1.0], &two);
                    })
                }
            },
        ),
        bad("clip: moves shapes", Yes, || {
            bent(|g| {
                let i = g.floats("SCALAR", 1, &[0.0, 1.0]);
                g.track("x", 0, "weights", i, i);
            })
        }),
        bad(
            "clip: a list of values that is not there",
            No(WRONG),
            || {
                bent(|g| {
                    let i = g.floats("SCALAR", 1, &[0.0, 1.0]);
                    g.track("x", 0, "rotation", i, 99);
                })
            },
        ),
        bad("clip: times that are not there", No(WRONG), || {
            bent(|g| {
                let o = g.floats("VEC4", 4, &[0.0, 0.0, 0.0, 1.0]);
                g.track("x", 0, "rotation", 99, o);
            })
        }),
        bad("clip: sampler that is not there", No(WRONG), {
            let two = two.clone();
            move || {
                bent(|g| {
                    g.clip("x", 0, "rotation", &[0.0, 1.0], &two);
                    g.j["animations"][0]["channels"][0]["sampler"] = json!(9);
                })
            }
        }),
        bad("clip: no channels", Any, || {
            bent(|g| g.j["animations"] = json!([{ "name": "x", "samplers": [], "channels": [] }]))
        }),
        bad(
            "clip: four thousand million times, without a view",
            No(&[R::ClipKeys, R::Broken]),
            || {
                bent(|g| {
                    for shape in ["SCALAR", "VEC4"] {
                        g.list("accessors").push(
                            json!({ "componentType": F32, "type": shape, "count": u32::MAX }),
                        );
                    }
                    let n = g.list("accessors").len();
                    g.track("x", 0, "rotation", n - 2, n - 1);
                })
            },
        ),
        bad("clip: cubic, with too few values", No(KEYS), {
            let two = two.clone();
            move || {
                bent(|g| {
                    g.clip("x", 0, "rotation", &[0.0, 1.0], &two);
                    g.j["animations"][0]["samplers"][0]["interpolation"] = json!("CUBICSPLINE");
                })
            }
        }),
        bad("clip: cubic, with speeds of 9e8", Any, || {
            bent(|g| {
                let k = [
                    9e8f32, 9e8, 9e8, 9e8, 0.0, 0.0, 0.0, 1.0, 9e8, 9e8, 9e8, 9e8,
                ];
                g.clip("x", 0, "rotation", &[0.0, 600.0], &[k, k].concat());
                g.j["animations"][0]["samplers"][0]["interpolation"] = json!("CUBICSPLINE");
            })
        }),
        bad("clip: an interpolation nobody knows", No(BROKEN), {
            let two = two.clone();
            move || {
                bent(|g| {
                    g.clip("x", 0, "rotation", &[0.0, 1.0], &two);
                    g.j["animations"][0]["samplers"][0]["interpolation"] = json!("WILD");
                })
            }
        }),
        bad(
            "clip: more tracks than a figure has bones",
            No(KEYS),
            || {
                bent(|g| {
                    let i = g.floats("SCALAR", 1, &[0.0, 1.0]);
                    let o = g.floats("VEC4", 4, &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
                    g.track("x", 0, "rotation", i, o);
                    g.j["animations"][0]["channels"] = json!(vec![
                        json!({ "sampler": 0, "target": { "node": 0, "path": "rotation" } });
                        60_000
                    ]);
                })
            },
        ),
    ]
}

fn extensions() -> Vec<Bad> {
    let with = |name: &'static str, v: Value| {
        move || {
            bent(|g| {
                g.extension(name, v.clone());
            })
        }
    };
    let bones = |n: Value| {
        let b: serde_json::Map<String, Value> = glb::PERSON
            .iter()
            .map(|b| (b.0.to_string(), json!({ "node": n })))
            .collect();
        json!({ "specVersion": "1.0", "humanoid": { "humanBones": b } })
    };
    vec![
        bad(
            "extension: one that is required and unknown",
            No(&[R::Extension]),
            || {
                bent(|g| {
                    g.j["extensionsRequired"] = json!(["KHR_draco_mesh_compression"]);
                    g.j["extensionsUsed"] = json!(["KHR_draco_mesh_compression"]);
                })
            },
        ),
        bad(
            "extension: pictures of a kind that is not read",
            No(&[R::Extension]),
            || {
                bent(|g| {
                    g.j["extensionsRequired"] = json!(["KHR_texture_basisu"]);
                    g.j["extensionsUsed"] = json!(["KHR_texture_basisu"]);
                })
            },
        ),
        bad(
            "extension: VRM that is a number",
            Yes,
            with("VRMC_vrm", json!(5)),
        ),
        bad(
            "extension: VRM that is a list",
            Yes,
            with("VRMC_vrm", json!([1, 2, 3])),
        ),
        bad(
            "extension: VRM full of wrong kinds",
            Yes,
            with(
                "VRMC_vrm",
                json!({ "humanoid": { "humanBones": [1, 2] }, "expressions": { "preset": "x", "custom": { "a": 5, "b": { "morphTargetBinds": { "x": 1 }, "textureTransformBinds": [1, "x", null, {}] } } }, "meta": { "name": 5, "authors": "x" } }),
            ),
        ),
        bad(
            "extension: VRM bones that are not there",
            Yes,
            with("VRMC_vrm", bones(json!(99))),
        ),
        bad(
            "extension: VRM bones at -1",
            Yes,
            with("VRMC_vrm", bones(json!(-1))),
        ),
        bad(
            "extension: VRM bones at 18446744073709551615",
            Yes,
            with("VRMC_vrm", bones(json!(u64::MAX))),
        ),
        bad(
            "extension: VRM, all bones the same node",
            Any,
            with("VRMC_vrm", bones(json!(0))),
        ),
        bad(
            "extension: VRM 0 full of wrong kinds",
            Yes,
            with(
                "VRM",
                json!({ "humanoid": { "humanBones": { "a": 1 } }, "blendShapeMaster": { "blendShapeGroups": [1, { "presetName": 5, "name": null, "binds": [1, {}] }] }, "meta": [] }),
            ),
        ),
        bad(
            "extension: VRM 0, all bones the same node",
            Any,
            with(
                "VRM",
                json!({ "humanoid": { "humanBones": glb::PERSON.iter().map(|b| json!({ "bone": b.0, "node": 0 })).collect::<Vec<_>>() } }),
            ),
        ),
        bad(
            "extension: faces that point outside",
            Yes,
            with(
                "VRMC_vrm",
                json!({ "expressions": { "preset": { "blink": { "morphTargetBinds": [{ "node": 99, "index": 0, "weight": 1.0 }, { "node": 0, "index": 99, "weight": 1.0 }, { "node": 0, "index": -1, "weight": 1.0 }], "textureTransformBinds": [{ "material": 99, "offset": [1e300, 0.5], "scale": [0.0, 0.0] }] } } } }),
            ),
        ),
        bad(
            "extension: our own, of wrong kinds",
            Any,
            with(
                "LCO_avatar",
                json!({ "default": 5, "parts": [1], "colors": { "skin": "red", "x": [1e300, 0.0, 0.0] }, "height": "tall", "body_height": [1] }),
            ),
        ),
        bad(
            "extension: our own, 1e300 tall",
            Any,
            with(
                "LCO_avatar",
                json!({ "height": 1e300, "body_height": 1e300 }),
            ),
        ),
        bad(
            "extension: our own, -1 tall",
            Any,
            with("LCO_avatar", json!({ "height": -1.0, "body_height": -1.0 })),
        ),
        bad(
            "extension: our own, a thousandth of a metre tall",
            No(&[R::Cover, R::Numbers]),
            || {
                // what the camera measures by is what the file says, so the surface is measured by
                // it too
                bent(|g| {
                    g.extension("LCO_avatar", json!({ "body_height": 0.0501 }));
                })
            },
        ),
        bad(
            "extension: names that write from right to left",
            Yes,
            with(
                "VRMC_vrm",
                json!({ "meta": { "name": "\u{202e}gnp.evil", "authors": ["\u{2066}\u{0007}\n\r\t"] } }),
            ),
        ),
    ]
}

/// `n` triangles, each of this shape, all over each other
fn heap(n: usize, t: [[f32; 3]; 3]) -> Glb {
    let mut g = Glb::one_box();
    let pos = g.places(&t);
    let idx = g.whole(&[0, 1, 2].repeat(n));
    let m = g.mesh("heap", pos, Some(idx), None);
    g.node(json!({ "mesh": m }));
    g
}

fn surfaces() -> Vec<Bad> {
    let blended = |n: usize, w: f32| {
        move || {
            let mut g = heap(n, [[-w, 0.0, 0.2], [w, 0.0, 0.2], [0.0, 1.7, 0.2]]);
            let m = g.material(json!({ "alphaMode": "BLEND", "pbrMetallicRoughness": { "baseColorFactor": [1.0, 1.0, 1.0, 0.01] }, "doubleSided": true }));
            let k = g.list("meshes").len() - 1;
            g.j["meshes"][k]["primitives"][0]["material"] = json!(m);
            g.bytes()
        }
    };
    vec![
        bad(
            "surface: two hundred thousand triangles as large as the figure",
            No(&[R::Cover]),
            || {
                heap(
                    199_000,
                    [[-1.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.7, 0.0]],
                )
                .bytes()
            },
        ),
        bad(
            "surface: see-through layers up to the limit",
            Yes,
            blended(130, 0.5),
        ),
        bad(
            "surface: two hundred thousand threads from corner to corner",
            Any,
            || {
                heap(
                    199_000,
                    [[-0.85, 0.0, 0.2], [0.85, 1.7, 0.2], [0.85001, 1.7, 0.2]],
                )
                .bytes()
            },
        ),
        bad("surface: two hundred thousand points", Yes, || {
            heap(199_000, [[0.0, 1.0, 0.0]; 3]).bytes()
        }),
        bad(
            "surface: one triangle of a kilometre",
            No(&[R::Cover]),
            || heap(1, [[-500.0, 0.0, 0.0], [500.0, 0.0, 0.0], [0.0, 1.7, 0.0]]).bytes(),
        ),
        bad("surface: behind the camera and before it", Any, || {
            heap(
                40,
                [[-0.2, 1.0, -40.0], [0.2, 1.0, -40.0], [0.0, 1.0, 40.0]],
            )
            .bytes()
        }),
        bad("surface: a figure of no height", No(NUM), || {
            let mut g = Glb::new();
            let m = g.cuboid([-0.5, 0.0, -0.5], [0.5, 0.0, 0.5]);
            g.node(json!({ "mesh": m }));
            g.bytes()
        }),
        bad("surface: a figure of 0.00001 m", Yes, || {
            let mut g = Glb::new();
            let m = g.cuboid([-2e-6, 0.0, -1e-6], [2e-6, 1e-5, 1e-6]);
            g.node(json!({ "mesh": m }));
            g.bytes()
        }),
        bad("surface: a figure of 100,000 km", Yes, || {
            let mut g = Glb::new();
            let m = g.cuboid([-2e7, 0.0, -1e7], [2e7, 1e8, 1e7]);
            g.node(json!({ "mesh": m }));
            g.bytes()
        }),
        bad("surface: a figure far from the middle", Any, || {
            let mut g = Glb::new();
            let m = g.cuboid([9e7, 9e7, 9e7], [9e7 + 64.0, 9e7 + 256.0, 9e7 + 64.0]);
            g.node(json!({ "mesh": m }));
            g.bytes()
        }),
        bad("surface: everything is hair", Yes, || {
            let mut g = Glb::new();
            let m = g.cuboid([-0.25, 0.0, -0.15], [0.25, 1.7, 0.15]);
            g.j["meshes"][m]["name"] = json!("hair");
            g.node(json!({ "mesh": m }));
            g.bytes()
        }),
    ]
}

/// places and indices of a triangle of a centimetre
fn tiny(g: &mut Glb) -> (usize, usize) {
    let pos = g.places(&[[0.0, 0.0, 0.0], [0.01, 0.0, 0.0], [0.0, 0.01, 0.0]]);
    let idx = g.whole(&[0, 1, 2]);
    (pos, idx)
}

/// small files that ask for much work
fn slow() -> Vec<Bad> {
    vec![
        bad(
            "slow: 62 thousand faces' binds to a mesh of 30 thousand parts",
            No(&[R::Parts]),
            || {
                bent(|g| {
                    g.j["meshes"][0]["primitives"] = json!(vec![
                        json!({ "attributes": { "POSITION": 0 }, "mode": 1 });
                        30_000
                    ]);
                    let e = json!({ "morphTargetBinds": vec![json!({ "node": 0, "index": 5, "weight": 1.0 }); 250] });
                    let all: serde_json::Map<String, Value> =
                        (0..250).map(|k| (format!("e{k}"), e.clone())).collect();
                    g.extension("VRMC_vrm", json!({ "expressions": { "custom": all } }));
                })
            },
        ),
        bad(
            "slow: eight thousand nodes show sixty thousand lines",
            No(&[R::Parts]),
            || {
                bent(|g| {
                    g.j["meshes"][0]["primitives"] = json!(vec![
                        json!({ "attributes": { "POSITION": 0 }, "mode": 1 });
                        60_000
                    ]);
                    for _ in 0..8000 {
                        g.node(json!({ "mesh": 0 }));
                    }
                })
            },
        ),
        bad(
            "slow: four thousand skins share 65,536 matrices",
            Any,
            || {
                let mut g = skinned(1, 0);
                g.list("accessors")
                    .push(json!({ "componentType": F32, "type": "MAT4", "count": 65_536 }));
                let a = g.list("accessors").len() - 1;
                g.j["skins"] = json!(vec![
                    json!({ "joints": [1], "inverseBindMatrices": a });
                    2000
                ]);
                for k in 0..2000 {
                    g.node(json!({ "mesh": 0, "skin": k }));
                }
                g.bytes()
            },
        ),
        bad(
            "slow: two thousand parts with ninety shapes each, all used",
            Yes,
            || {
                let mut g = Glb::one_box();
                let (pos, idx) = tiny(&mut g);
                let one = json!({ "attributes": { "POSITION": pos }, "indices": idx, "targets": vec![json!({ "POSITION": pos }); 90] });
                let m = g.mesh("many", pos, Some(idx), None);
                g.j["meshes"][m]["primitives"] = json!(vec![one; 500]);
                let n = g.node(json!({ "mesh": m }));
                let all: serde_json::Map<String, Value> =
                (0..90).map(|k| (format!("e{k}"), json!({ "morphTargetBinds": (0..90).map(|i| json!({ "node": n, "index": i, "weight": 0.1 })).collect::<Vec<_>>() }))).collect();
                g.extension("VRMC_vrm", json!({ "expressions": { "custom": all } }));
                g.bytes()
            },
        ),
        bad("slow: one shape bound 60 thousand times", Any, || {
            let mut g = Glb::one_box();
            g.j["meshes"][0]["primitives"][0]["targets"] = json!([{ "POSITION": 0 }]);
            let e = json!({ "morphTargetBinds": vec![json!({ "node": 0, "index": 0, "weight": 1.0 }); 250] });
            let all: serde_json::Map<String, Value> =
                (0..250).map(|k| (format!("e{k}"), e.clone())).collect();
            g.extension("VRMC_vrm", json!({ "expressions": { "custom": all } }));
            g.bytes()
        }),
        bad(
            "slow: two hundred clips of ten minutes on eight thousand nodes",
            Yes,
            || {
                bent(|g| {
                    for _ in 0..8000 {
                        g.node(json!({}));
                    }
                    let i = g.floats("SCALAR", 1, &[0.0, 600.0]);
                    let o = g.floats("VEC4", 4, &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
                    for k in 0..200 {
                        g.track(&format!("clip {k}"), k, "rotation", i, o);
                    }
                })
            },
        ),
        bad(
            "slow: one clip of ten minutes with four thousand tracks",
            Yes,
            || {
                bent(|g| {
                    let i = g.floats("SCALAR", 1, &[0.0, 600.0]);
                    let o = g.floats("VEC4", 4, &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
                    g.track("idle", 0, "rotation", i, o);
                    g.j["animations"][0]["channels"] = json!(vec![
                        json!({ "sampler": 0, "target": { "node": 0, "path": "rotation" } });
                        4000
                    ]);
                })
            },
        ),
        bad("slow: eighty thousand faces of one name", Any, || {
            bent(|g| {
                let list = vec![json!({ "presetName": "blink", "binds": [] }); 80_000];
                g.extension(
                    "VRM",
                    json!({ "blendShapeMaster": { "blendShapeGroups": list } }),
                );
            })
        }),
        bad("slow: 125 thousand empty objects", Yes, || {
            text(|t| {
                t.replacen(
                    "\"scene\":0",
                    &format!("\"extras\":[{}],\"scene\":0", vec!["{}"; 125_000].join(",")),
                    1,
                )
            })
        }),
        bad("slow: 125 thousand materials", No(&[R::Parts]), || {
            text(|t| {
                t.replacen(
                    "\"scene\":0",
                    &format!(
                        "\"materials\":[{}],\"scene\":0",
                        vec!["{}"; 125_000].join(",")
                    ),
                    1,
                )
            })
        }),
        bad("slow: 125 thousand cameras", No(&[R::Broken]), || {
            text(|t| {
                t.replacen(
                    "\"scene\":0",
                    &format!(
                        "\"cameras\":[{}],\"scene\":0",
                        vec!["{}"; 125_000].join(",")
                    ),
                    1,
                )
            })
        }),
        bad("slow: 125 thousand nodes", No(&[R::Nodes]), || {
            bent(|g| {
                let l = g.list("nodes");
                for _ in 0..125_000 {
                    l.push(json!({}));
                }
            })
        }),
        bad(
            "slow: a scene that says the same thing a million times",
            Yes,
            || {
                bent(|g| {
                    for _ in 0..8000 {
                        g.child(0, json!({}));
                    }
                    g.j["scenes"][0]["nodes"] = json!(vec![0; 1_000_000]);
                })
            },
        ),
        bad(
            "slow: two hundred clips over two hundred thousand triangles",
            Yes,
            || {
                let mut g = heap(
                    199_000,
                    [[0.0, 0.0, 0.0], [0.005, 0.0, 0.0], [0.0, 0.005, 0.0]],
                );
                let i = g.floats("SCALAR", 1, &[0.0, 600.0]);
                let o = g.floats("VEC4", 4, &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
                for k in 0..200 {
                    g.track(&format!("clip {k}"), 1, "rotation", i, o);
                }
                g.bytes()
            },
        ),
        bad(
            "slow: a mesh of 95 thousand shapes on two hundred parts",
            Yes,
            || {
                let mut g = Glb::one_box();
                let (pos, idx) = tiny(&mut g);
                let m = g.mesh("many", pos, Some(idx), None);
                g.j["meshes"][m]["primitives"][0]["targets"] =
                    json!(vec![json!({ "POSITION": pos }); 95_000]);
                let n = g.node(json!({ "mesh": m }));
                for _ in 0..200 {
                    g.node(json!({ "mesh": m }));
                }
                let all: serde_json::Map<String, Value> =
                (0..100).map(|k| (format!("e{k}"), json!({ "morphTargetBinds": (0..60).map(|i| json!({ "node": n, "index": 94_000 + i + k, "weight": 0.1 })).collect::<Vec<_>>() }))).collect();
                g.extension("VRMC_vrm", json!({ "expressions": { "custom": all } }));
                g.bytes()
            },
        ),
    ]
}
