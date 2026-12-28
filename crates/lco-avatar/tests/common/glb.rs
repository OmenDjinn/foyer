//! Builds GLB files piece by piece. Every piece can be bent afterwards: `j` is the JSON as a value,
//! `bin` the numbers.
use lco_avatar::import;
use lco_avatar::model::Model;
use lco_avatar::refused::{Refused, Stop};
use serde_json::{Value, json};

pub const F32: u32 = 5126;
pub const U32: u32 = 5125;
pub const U16: u32 = 5123;
pub const U8: u32 = 5121;

#[derive(Clone)]
pub struct Glb {
    pub j: Value,
    pub bin: Vec<u8>,
}

pub fn bytes_f(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}
pub fn bytes_u(v: &[u32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

pub fn read(data: &[u8]) -> Result<Model, Refused> {
    import::read(data, &Stop::new())
}

/// the error, for a file that has to be refused
pub fn refused(data: &[u8]) -> Refused {
    match read(data) {
        Ok(_) => panic!("the file was taken"),
        Err(e) => e,
    }
}

impl Glb {
    /// an empty file with one scene
    pub fn new() -> Glb {
        Glb {
            j: json!({ "asset": { "version": "2.0" }, "scene": 0, "scenes": [{ "nodes": [] }], "nodes": [], "meshes": [], "accessors": [], "bufferViews": [], "materials": [] }),
            bin: vec![],
        }
    }

    /// a figure of one box, 0.5 m wide and 1.7 m tall, that stands in the origin
    pub fn one_box() -> Glb {
        let mut g = Glb::new();
        let m = g.cuboid([-0.25, 0.0, -0.15], [0.25, 1.7, 0.15]);
        g.node(json!({ "name": "figure", "mesh": m }));
        g
    }

    pub fn list(&mut self, k: &str) -> &mut Vec<Value> {
        if self.j.get(k).is_none() {
            self.j[k] = json!([]);
        }
        self.j[k].as_array_mut().expect("a list")
    }

    fn push(&mut self, k: &str, v: Value) -> usize {
        let l = self.list(k);
        l.push(v);
        l.len() - 1
    }

    /// bytes -> a buffer view
    pub fn view(&mut self, b: &[u8]) -> usize {
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
        let at = self.bin.len();
        self.bin.extend_from_slice(b);
        self.push(
            "bufferViews",
            json!({ "buffer": 0, "byteOffset": at, "byteLength": b.len() }),
        )
    }

    pub fn acc(&mut self, view: usize, kind: u32, shape: &str, count: usize) -> usize {
        self.push(
            "accessors",
            json!({ "bufferView": view, "componentType": kind, "type": shape, "count": count }),
        )
    }

    pub fn floats(&mut self, shape: &str, per: usize, v: &[f32]) -> usize {
        let b = self.view(&bytes_f(v));
        self.acc(b, F32, shape, v.len() / per)
    }

    pub fn whole(&mut self, v: &[u32]) -> usize {
        let b = self.view(&bytes_u(v));
        self.acc(b, U32, "SCALAR", v.len())
    }

    /// places, with the bounds the format asks for
    pub fn places(&mut self, v: &[[f32; 3]]) -> usize {
        let flat: Vec<f32> = v.iter().flatten().copied().collect();
        let a = self.floats("VEC3", 3, &flat);
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for p in v {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        self.j["accessors"][a]["min"] = json!(lo);
        self.j["accessors"][a]["max"] = json!(hi);
        a
    }

    pub fn mesh(
        &mut self,
        name: &str,
        pos: usize,
        idx: Option<usize>,
        material: Option<usize>,
    ) -> usize {
        let mut p = json!({ "attributes": { "POSITION": pos } });
        if let Some(i) = idx {
            p["indices"] = json!(i);
        }
        if let Some(m) = material {
            p["material"] = json!(m);
        }
        self.push("meshes", json!({ "name": name, "primitives": [p] }))
    }

    pub fn cuboid(&mut self, a: [f32; 3], b: [f32; 3]) -> usize {
        let pos = self.places(&corners(a, b));
        let idx = self.whole(&BOX);
        self.mesh("box", pos, Some(idx), None)
    }

    /// a node of the scene
    pub fn node(&mut self, v: Value) -> usize {
        let n = self.push("nodes", v);
        self.j["scenes"][0]["nodes"]
            .as_array_mut()
            .expect("a list")
            .push(json!(n));
        n
    }

    /// a node that hangs on another one
    pub fn child(&mut self, of: usize, v: Value) -> usize {
        let n = self.push("nodes", v);
        if self.j["nodes"][of].get("children").is_none() {
            self.j["nodes"][of]["children"] = json!([]);
        }
        self.j["nodes"][of]["children"]
            .as_array_mut()
            .expect("a list")
            .push(json!(n));
        n
    }

    pub fn material(&mut self, v: Value) -> usize {
        self.push("materials", v)
    }

    /// a picture, a texture and a material that shows it
    pub fn shown_picture(&mut self, file: &[u8], mime: &str) -> usize {
        let v = self.view(file);
        let i = self.push("images", json!({ "bufferView": v, "mimeType": mime }));
        let t = self.push("textures", json!({ "source": i }));
        self.material(json!({ "pbrMetallicRoughness": { "baseColorTexture": { "index": t } } }))
    }

    /// a clip of one track
    pub fn clip(
        &mut self,
        name: &str,
        node: usize,
        path: &str,
        times: &[f32],
        values: &[f32],
    ) -> usize {
        let per = if path == "rotation" { 4 } else { 3 };
        let i = self.floats("SCALAR", 1, times);
        let o = self.floats(if per == 4 { "VEC4" } else { "VEC3" }, per, values);
        self.track(name, node, path, i, o)
    }

    pub fn track(
        &mut self,
        name: &str,
        node: usize,
        path: &str,
        input: usize,
        output: usize,
    ) -> usize {
        self.push("animations", json!({ "name": name, "samplers": [{ "input": input, "output": output }], "channels": [{ "sampler": 0, "target": { "node": node, "path": path } }] }))
    }

    pub fn extension(&mut self, name: &str, v: Value) {
        if self.j.get("extensions").is_none() {
            self.j["extensions"] = json!({});
            self.j["extensionsUsed"] = json!([]);
        }
        self.j["extensions"][name] = v;
        self.j["extensionsUsed"]
            .as_array_mut()
            .expect("a list")
            .push(json!(name));
    }

    /// the file
    pub fn bytes(&self) -> Vec<u8> {
        let mut j = self.j.clone();
        for k in ["nodes", "meshes", "accessors", "bufferViews", "materials"] {
            // the format allows no empty lists
            if j[k].as_array().is_some_and(|l| l.is_empty()) {
                j.as_object_mut().expect("an object").remove(k);
            }
        }
        if !self.bin.is_empty() && j.get("buffers").is_none() {
            j["buffers"] = json!([{ "byteLength": self.bin.len() }]);
        }
        raw(&serde_json::to_vec(&j).expect("json"), Some(&self.bin))
    }
}

/// header, JSON, numbers
pub fn raw(json: &[u8], bin: Option<&[u8]>) -> Vec<u8> {
    let pad = |n: usize| n.div_ceil(4) * 4;
    let mut out = b"glTF".to_vec();
    let total = 12 + 8 + pad(json.len()) + bin.map_or(0, |b| 8 + pad(b.len()));
    out.extend(2u32.to_le_bytes());
    out.extend((total as u32).to_le_bytes());
    out.extend((pad(json.len()) as u32).to_le_bytes());
    out.extend(*b"JSON");
    out.extend_from_slice(json);
    out.resize(12 + 8 + pad(json.len()), b' ');
    if let Some(b) = bin {
        out.extend((pad(b.len()) as u32).to_le_bytes());
        out.extend(*b"BIN\0");
        out.extend_from_slice(b);
        out.resize(total, 0);
    }
    out
}

pub fn corners(a: [f32; 3], b: [f32; 3]) -> Vec<[f32; 3]> {
    (0..8)
        .map(|i| {
            [
                if i & 1 == 0 { a[0] } else { b[0] },
                if i & 2 == 0 { a[1] } else { b[1] },
                if i & 4 == 0 { a[2] } else { b[2] },
            ]
        })
        .collect()
}
/// twelve triangles, counter-clockwise from outside
pub const BOX: [u32; 36] = [
    0, 2, 1, 1, 2, 3, 4, 5, 6, 5, 7, 6, 0, 1, 4, 1, 5, 4, 2, 6, 3, 3, 6, 7, 0, 4, 2, 2, 4, 6, 1, 3,
    5, 3, 7, 5,
];

/// bone, its parent, its place from the parent, half the size of the box around it
pub type Bone = (&'static str, &'static str, [f32; 3], [f32; 3]);
/// a small person in the T-pose: 1.7 m
pub const PERSON: &[Bone] = &[
    ("hips", "", [0.0, 0.9, 0.0], [0.15, 0.10, 0.09]),
    ("spine", "hips", [0.0, 0.15, 0.0], [0.14, 0.10, 0.08]),
    ("chest", "spine", [0.0, 0.18, 0.0], [0.16, 0.12, 0.09]),
    ("neck", "chest", [0.0, 0.17, 0.0], [0.04, 0.05, 0.04]),
    ("head", "neck", [0.0, 0.08, 0.0], [0.09, 0.22, 0.09]),
    (
        "leftUpperArm",
        "chest",
        [0.18, 0.12, 0.0],
        [0.12, 0.04, 0.04],
    ),
    (
        "leftLowerArm",
        "leftUpperArm",
        [0.25, 0.0, 0.0],
        [0.12, 0.03, 0.03],
    ),
    (
        "leftHand",
        "leftLowerArm",
        [0.23, 0.0, 0.0],
        [0.08, 0.02, 0.04],
    ),
    (
        "rightUpperArm",
        "chest",
        [-0.18, 0.12, 0.0],
        [0.12, 0.04, 0.04],
    ),
    (
        "rightLowerArm",
        "rightUpperArm",
        [-0.25, 0.0, 0.0],
        [0.12, 0.03, 0.03],
    ),
    (
        "rightHand",
        "rightLowerArm",
        [-0.23, 0.0, 0.0],
        [0.08, 0.02, 0.04],
    ),
    (
        "leftUpperLeg",
        "hips",
        [0.1, -0.05, 0.0],
        [0.07, 0.20, 0.07],
    ),
    (
        "leftLowerLeg",
        "leftUpperLeg",
        [0.0, -0.42, 0.0],
        [0.05, 0.20, 0.05],
    ),
    (
        "leftFoot",
        "leftLowerLeg",
        [0.0, -0.40, 0.0],
        [0.05, 0.03, 0.10],
    ),
    (
        "rightUpperLeg",
        "hips",
        [-0.1, -0.05, 0.0],
        [0.07, 0.20, 0.07],
    ),
    (
        "rightLowerLeg",
        "rightUpperLeg",
        [0.0, -0.42, 0.0],
        [0.05, 0.20, 0.05],
    ),
    (
        "rightFoot",
        "rightLowerLeg",
        [0.0, -0.40, 0.0],
        [0.05, 0.03, 0.10],
    ),
];

/// The person as a file: every bone is a node with a box on it. `size` scales all of it; `turns`
/// gives every bone a rest turn of its own (the pose stays the same). Returns the file and the node
/// of each bone.
pub fn person(size: f32, turns: bool) -> (Glb, Vec<(&'static str, usize)>) {
    somebody(size, turns, false)
}

/// the same, looking the other way if `back` (as VRM 0.x files do)
pub fn somebody(size: f32, turns: bool, back: bool) -> (Glb, Vec<(&'static str, usize)>) {
    use glam::{Quat, Vec3};
    let side = if back {
        Vec3::new(-1.0, 1.0, -1.0)
    } else {
        Vec3::ONE
    };
    let mut g = Glb::new();
    let mut nodes: Vec<(&'static str, usize, Quat)> = vec![];
    for (k, (name, parent, at, half)) in PERSON.iter().enumerate() {
        let up = nodes.iter().find(|n| n.0 == *parent).copied();
        // the world turn this bone has in the rest pose
        let w = if turns {
            Quat::from_euler(
                glam::EulerRot::XYZ,
                0.4 + k as f32 * 0.37,
                k as f32 * 0.71 - 1.0,
                0.2 * k as f32,
            )
        } else {
            Quat::IDENTITY
        };
        let pw = up.map(|u| u.2).unwrap_or(Quat::IDENTITY);
        let t = pw.inverse() * (Vec3::from(*at) * side * size);
        let r = pw.inverse() * w;
        // the box lies along the bone: for arms beside, for legs below, for the rest above its
        // joint
        let c = Vec3::from(match () {
            _ if name.contains("Arm") || name.contains("Hand") => {
                [at[0].signum() * half[0], 0.0, 0.0]
            }
            _ if name.contains("Leg") => [0.0, -half[1], 0.0],
            _ if name.contains("Foot") => [0.0, 0.0, 0.04],
            _ if *name == "head" => [0.0, half[1], 0.0],
            _ => [0.0, 0.0, 0.0],
        }) * side
            * size;
        let h = Vec3::from(*half) * size;
        let pos: Vec<[f32; 3]> = corners((c - h).to_array(), (c + h).to_array())
            .into_iter()
            .map(|p| (w.inverse() * Vec3::from(p)).to_array())
            .collect();
        let pos = g.places(&pos);
        let idx = g.whole(&BOX);
        let mesh = g.mesh(name, pos, Some(idx), None);
        let v = json!({ "name": name, "mesh": mesh, "translation": t.to_array(), "rotation": r.to_array() });
        let n = match up {
            Some(u) => g.child(u.1, v),
            None => g.node(v),
        };
        nodes.push((name, n, w));
    }
    (g, nodes.into_iter().map(|n| (n.0, n.1)).collect())
}

/// makes it a VRM 1.0 file
pub fn vrm(g: &mut Glb, bones: &[(&'static str, usize)], expressions: Value) {
    let mut h = json!({});
    for (b, n) in bones {
        h[*b] = json!({ "node": n });
    }
    g.extension("VRMC_vrm", json!({ "specVersion": "1.0", "meta": { "name": "Test person", "authors": ["Somebody"], "licenseUrl": "x" }, "humanoid": { "humanBones": h }, "expressions": expressions }));
}

/// makes it a VRM 0.x file (it looks the other way)
pub fn old_vrm(g: &mut Glb, bones: &[(&'static str, usize)]) {
    let list: Vec<Value> = bones
        .iter()
        .map(|(b, n)| json!({ "bone": b, "node": n }))
        .collect();
    g.extension("VRM", json!({ "meta": { "title": "Old person", "author": "Somebody" }, "humanoid": { "humanBones": list } }));
}

/// a small PNG of one colour
pub fn png(w: u32, h: u32) -> Vec<u8> {
    let mut out = std::io::Cursor::new(vec![]);
    image::RgbaImage::from_pixel(w, h, image::Rgba([90, 120, 200, 255]))
        .write_to(&mut out, image::ImageFormat::Png)
        .expect("a PNG");
    out.into_inner()
}

pub fn jpeg(w: u32, h: u32) -> Vec<u8> {
    let mut out = std::io::Cursor::new(vec![]);
    image::RgbImage::from_pixel(w, h, image::Rgb([90, 120, 200]))
        .write_to(&mut out, image::ImageFormat::Jpeg)
        .expect("a JPEG");
    out.into_inner()
}
