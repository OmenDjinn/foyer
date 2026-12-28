//! Reads one GLB or VRM into plain arrays. No GPU and no clock in here. Limits are checked first; everything that is not needed
//! for a figure (cameras, lights, normal and metal maps) is dropped.
use glam::{Mat4, Quat, Vec2, Vec3, Vec4};
use std::collections::HashMap;

pub const MAX_JOINTS: usize = 340; // 340 * 48 bytes = 16 KiB, the smallest uniform buffer any wgpu device offers
pub const MAX_TRIS: usize = 600_000; // the built-in figure may hold 600,000 now (limits.rs BUILTIN_TRIANGLES); this proof renderer only reads our own files
pub const MAX_BYTES: usize = 96 << 20;

#[repr(C)]
#[derive(Clone, Copy, Default, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vert {
    pub pos: [f32; 3],
    pub nrm: [f32; 3],
    pub uv: [f32; 2],
    pub col: [u8; 4],
    pub joint: [u16; 4],
    pub weight: [u16; 4],
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Alpha {
    Opaque,
    Mask,
    Blend,
}

#[derive(Clone, Debug)]
pub struct Material {
    pub name: String,
    pub color: Vec4, // linear
    pub tex: Option<usize>,
    pub uv_off: Vec2,
    pub uv_scale: Vec2,
    pub alpha: Alpha,
    pub cutoff: f32,
    pub double: bool,
    pub unlit: bool,
    pub shade: Option<(Vec3, f32, f32)>, // MToon: shade colour, shift, toony
    pub emissive: Vec3,
    /// what the colour belongs to ("skin", "hair", "top" ...); our own files set it in the material's extras
    pub slot: String,
    /// "skin" | "hair" | "cloth" | "shoe" | "face" | "" : picks gloss and wrap
    pub kind: String,
    /// COLOR_0.r is baked shade and not a colour
    pub ao: bool,
}

pub struct Prim {
    pub name: String,
    pub verts: Vec<Vert>,
    pub idx: Vec<u32>,
    pub mat: usize,
    pub morphs: Vec<Vec<[f32; 3]>>,
    pub mesh: usize,
    pub order: f32,
}

pub struct Node {
    pub name: String,
    pub parent: usize,
    pub t: Vec3,
    pub r: Quat,
    pub s: Vec3,
}

pub struct Skin {
    pub joints: Vec<usize>,
    pub ibm: Vec<Mat4>,
}

pub enum Track {
    T(Vec<Vec3>),
    R(Vec<Quat>),
    S(Vec<Vec3>),
}
pub struct Channel {
    pub node: usize,
    pub times: Vec<f32>,
    pub track: Track,
    pub mode: u8, // 0 step, 1 linear, 2 cubic
}
pub struct Clip {
    pub name: String,
    pub len: f32,
    pub channels: Vec<Channel>,
    /// what the face does: from when, which expression, for how long
    pub faces: Vec<(f32, String, f32)>,
    /// false: no floor disc while it plays (the figure sits on an edge)
    pub floor: bool,
}

pub struct Expr {
    pub binary: bool,
    pub morphs: Vec<(usize, usize, f32)>, // mesh, target, weight
    pub uv: Vec<(usize, Vec2, Vec2)>,     // material, offset, scale
}

pub struct Model {
    pub bytes: usize,
    pub nodes: Vec<Node>,
    pub order: Vec<usize>,
    /// one entry per palette slot: (node, inverse bind)
    pub palette: Vec<(usize, Mat4)>,
    pub skins: Vec<Skin>,
    pub prims: Vec<Prim>,
    pub mats: Vec<Material>,
    pub images: Vec<(u32, u32, Vec<u8>)>,
    pub clips: Vec<Clip>,
    pub human: HashMap<String, usize>,
    pub exprs: HashMap<String, Expr>,
    pub credit: String,
    pub faces_back: bool,
    pub sets: serde_json::Value,
}
pub const NONE: usize = usize::MAX;

fn b64(s: &str) -> Vec<u8> {
    let mut out = vec![];
    let (mut acc, mut n) = (0u32, 0);
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => continue,
        };
        acc = acc << 6 | v as u32;
        n += 6;
        if n >= 8 {
            n -= 8;
            out.push((acc >> n) as u8);
        }
    }
    out
}

const VRM_FROM_UNITY: &[(&str, &str)] = &[
    ("Hips", "hips"), ("Spine", "spine"), ("Chest", "chest"), ("UpperChest", "upperChest"), ("Neck", "neck"), ("Head", "head"),
    ("LeftShoulder", "leftShoulder"), ("LeftUpperArm", "leftUpperArm"), ("LeftLowerArm", "leftLowerArm"), ("LeftHand", "leftHand"),
    ("RightShoulder", "rightShoulder"), ("RightUpperArm", "rightUpperArm"), ("RightLowerArm", "rightLowerArm"), ("RightHand", "rightHand"),
    ("LeftUpperLeg", "leftUpperLeg"), ("LeftLowerLeg", "leftLowerLeg"), ("LeftFoot", "leftFoot"), ("LeftToes", "leftToes"),
    ("RightUpperLeg", "rightUpperLeg"), ("RightLowerLeg", "rightLowerLeg"), ("RightFoot", "rightFoot"), ("RightToes", "rightToes"),
];

pub fn load(path: &str) -> Result<Model, String> {
    let data = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    if data.len() > MAX_BYTES {
        return Err("file too large".into());
    }
    let g = gltf::Gltf::from_slice(&data).map_err(|e| format!("not a usable glTF file: {e}"))?;
    const KNOWN: [&str; 3] = ["KHR_texture_transform", "KHR_materials_unlit", "KHR_materials_emissive_strength"];
    if let Some(e) = g.document.extensions_required().find(|e| !KNOWN.contains(e)) {
        return Err(format!("needs the extension {e}, which this viewer does not know"));
    }
    let mut bufs: Vec<Vec<u8>> = vec![];
    for b in g.document.buffers() {
        bufs.push(match b.source() {
            gltf::buffer::Source::Bin => g.blob.clone().ok_or("no binary chunk")?,
            gltf::buffer::Source::Uri(u) => match u.strip_prefix("data:").and_then(|r| r.split_once("base64,")) {
                Some((_, d)) => b64(d),
                None => return Err("the file refers to other files; only files in one piece are read".into()),
            },
        });
    }
    let doc = &g.document;

    // ---- nodes, parents first
    let mut nodes: Vec<Node> = doc
        .nodes()
        .map(|n| {
            let (t, r, s) = n.transform().decomposed();
            Node { name: n.name().unwrap_or("").into(), parent: NONE, t: t.into(), r: Quat::from_array(r).normalize(), s: s.into() }
        })
        .collect();
    for n in doc.nodes() {
        for c in n.children() {
            nodes[c.index()].parent = n.index();
        }
    }
    let mut order = vec![];
    let mut done = vec![false; nodes.len()];
    let mut stack: Vec<usize> = (0..nodes.len()).filter(|&i| nodes[i].parent == NONE).collect();
    while let Some(i) = stack.pop() {
        if done[i] {
            return Err("node tree has a loop".into());
        }
        done[i] = true;
        order.push(i);
        stack.extend((0..nodes.len()).filter(|&c| nodes[c].parent == i));
    }

    // ---- skins share one palette
    let mut palette: Vec<(usize, Mat4)> = vec![];
    let mut slots: Vec<Vec<u16>> = vec![]; // joint of a skin -> palette entry; skins that repeat a joint share its entry
    let mut skins = vec![];
    let mut seen: HashMap<(usize, [u32; 16]), usize> = HashMap::new();
    for s in doc.skins() {
        let joints: Vec<usize> = s.joints().map(|j| j.index()).collect();
        let ibm: Vec<Mat4> = match s.reader(|b| bufs.get(b.index()).map(|v| &v[..])).read_inverse_bind_matrices() {
            Some(i) => i.map(|m| Mat4::from_cols_array_2d(&m)).collect(),
            None => vec![Mat4::IDENTITY; joints.len()],
        };
        slots.push(joints.iter().zip(&ibm).map(|(j, m)| {
            *seen.entry((*j, m.to_cols_array().map(f32::to_bits))).or_insert_with(|| {
                palette.push((*j, *m));
                palette.len() - 1
            }) as u16
        }).collect());
        skins.push(Skin { joints, ibm });
    }

    // ---- VRM
    let mut human = HashMap::new();
    let mut exprs: HashMap<String, Expr> = HashMap::new();
    let mut credit = String::new();
    let mut faces_back = false;
    if let Some(v) = doc.extension_value("VRMC_vrm") {
        if let Some(m) = v["humanoid"]["humanBones"].as_object() {
            for (k, b) in m {
                if let Some(n) = b["node"].as_u64() {
                    human.insert(k.clone(), n as usize);
                }
            }
        }
        for group in ["preset", "custom"] {
            let Some(p) = v["expressions"][group].as_object() else { continue };
            for (k, e) in p {
                let mut x = Expr { binary: e["isBinary"].as_bool().unwrap_or(false), morphs: vec![], uv: vec![] };
                for b in e["morphTargetBinds"].as_array().into_iter().flatten() {
                    let node = b["node"].as_u64().unwrap_or(0) as usize;
                    if let Some(m) = doc.nodes().nth(node).and_then(|n| n.mesh()) {
                        x.morphs.push((m.index(), b["index"].as_u64().unwrap_or(0) as usize, b["weight"].as_f64().unwrap_or(1.0) as f32));
                    }
                }
                for b in e["textureTransformBinds"].as_array().into_iter().flatten() {
                    let v2 = |k: &str, d: f64| Vec2::new(b[k][0].as_f64().unwrap_or(d) as f32, b[k][1].as_f64().unwrap_or(d) as f32);
                    x.uv.push((b["material"].as_u64().unwrap_or(0) as usize, v2("offset", 0.0), v2("scale", 1.0)));
                }
                exprs.insert(k.clone(), x);
            }
        }
        let m = &v["meta"];
        let authors: Vec<&str> = m["authors"].as_array().into_iter().flatten().filter_map(|a| a.as_str()).collect();
        credit = format!("{} by {} {}", m["name"].as_str().unwrap_or("?"), authors.join(", "), m["copyrightInformation"].as_str().unwrap_or(""));
    } else if let Some(v) = doc.extension_value("VRM") {
        faces_back = true;
        for b in v["humanoid"]["humanBones"].as_array().into_iter().flatten() {
            if let (Some(k), Some(n)) = (b["bone"].as_str(), b["node"].as_u64()) {
                human.insert(k.to_string(), n as usize);
            }
        }
        credit = format!("{} by {}", v["meta"]["title"].as_str().unwrap_or("?"), v["meta"]["author"].as_str().unwrap_or("?"));
    } else {
        for (i, n) in nodes.iter().enumerate() {
            for (u, k) in VRM_FROM_UNITY {
                if n.name == *u || n.name == *k {
                    human.entry(k.to_string()).or_insert(i);
                }
            }
        }
        for s in ["left", "right"] {
            for f in ["Thumb", "Index", "Middle", "Ring", "Little"] {
                for p in ["Metacarpal", "Proximal", "Intermediate", "Distal"] {
                    let k = format!("{s}{f}{p}");
                    if let Some(i) = nodes.iter().position(|n| n.name.eq_ignore_ascii_case(&k)) {
                        human.insert(k, i);
                    }
                }
            }
        }
    }

    // ---- materials
    let mut mats: Vec<Material> = vec![];
    for m in doc.materials() {
        let p = m.pbr_metallic_roughness();
        let c = p.base_color_factor();
        let (mut off, mut scale) = (Vec2::ZERO, Vec2::ONE);
        let tex = p.base_color_texture().map(|t| {
            if let Some(x) = t.texture_transform() {
                off = x.offset().into();
                scale = x.scale().into();
            }
            t.texture().source().index()
        });
        let ex: serde_json::Value = m.extras().as_ref().and_then(|r| serde_json::from_str(r.get()).ok()).unwrap_or_default();
        let shade = m.extension_value("VRMC_materials_mtoon").map(|t| {
            let a = |i: usize| t["shadeColorFactor"][i].as_f64().unwrap_or(1.0) as f32;
            (Vec3::new(a(0), a(1), a(2)), t["shadingShiftFactor"].as_f64().unwrap_or(0.0) as f32, t["shadingToonyFactor"].as_f64().unwrap_or(0.9) as f32)
        });
        mats.push(Material {
            name: m.name().unwrap_or("").into(),
            color: Vec4::from_array(c),
            tex,
            uv_off: off,
            uv_scale: scale,
            alpha: match m.alpha_mode() {
                gltf::material::AlphaMode::Opaque => Alpha::Opaque,
                gltf::material::AlphaMode::Mask => Alpha::Mask,
                gltf::material::AlphaMode::Blend => Alpha::Blend,
            },
            cutoff: m.alpha_cutoff().unwrap_or(0.5),
            double: m.double_sided(),
            unlit: m.unlit() && shade.is_none(),
            shade,
            emissive: m.emissive_factor().into(),
            slot: ex["slot"].as_str().unwrap_or("").into(),
            kind: ex["kind"].as_str().unwrap_or("").into(),
            ao: ex["ao"].as_f64().unwrap_or(0.0) > 0.0,
        });
    }
    if mats.is_empty() {
        mats.push(Material { name: String::new(), color: Vec4::splat(0.8), tex: None, uv_off: Vec2::ZERO, uv_scale: Vec2::ONE, alpha: Alpha::Opaque, cutoff: 0.5,
            double: false, unlit: false, shade: None, emissive: Vec3::ZERO, slot: String::new(), kind: String::new(), ao: false });
    }

    // ---- meshes
    let mut prims: Vec<Prim> = vec![];
    let mut tris = 0;
    for n in doc.nodes() {
        let Some(mesh) = n.mesh() else { continue };
        let table = match n.skin() {
            Some(s) => slots[s.index()].clone(),
            None => {
                palette.push((n.index(), Mat4::IDENTITY));
                vec![(palette.len() - 1) as u16]
            }
        };
        let base = table[0];
        for p in mesh.primitives() {
            if p.mode() != gltf::mesh::Mode::Triangles {
                continue;
            }
            let r = p.reader(|b| bufs.get(b.index()).map(|v| &v[..]));
            let pos: Vec<[f32; 3]> = r.read_positions().ok_or("a mesh without positions")?.collect();
            let idx: Vec<u32> = match r.read_indices() {
                Some(i) => i.into_u32().collect(),
                None => (0..pos.len() as u32).collect(),
            };
            tris += idx.len() / 3;
            if tris > MAX_TRIS {
                return Err("too many triangles".into());
            }
            if idx.iter().any(|&i| i as usize >= pos.len()) {
                return Err("an index points outside its mesh".into());
            }
            let nrm: Vec<[f32; 3]> = match r.read_normals() {
                Some(n) => n.collect(),
                None => {
                    let mut v = vec![Vec3::ZERO; pos.len()];
                    for t in idx.chunks_exact(3) {
                        let q = |k: usize| Vec3::from_array(pos[t[k] as usize]);
                        let f = (q(1) - q(0)).cross(q(2) - q(0));
                        t.iter().for_each(|&i| v[i as usize] += f);
                    }
                    v.into_iter().map(|n| n.normalize_or_zero().to_array()).collect()
                }
            };
            let uv: Vec<[f32; 2]> = r.read_tex_coords(0).map(|t| t.into_f32().collect()).unwrap_or_default();
            let col: Vec<[f32; 4]> = r.read_colors(0).map(|t| t.into_rgba_f32().collect()).unwrap_or_default();
            let jj: Vec<[u16; 4]> = r.read_joints(0).map(|t| t.into_u16().collect()).unwrap_or_default();
            let ww: Vec<[f32; 4]> = r.read_weights(0).map(|t| t.into_f32().collect()).unwrap_or_default();
            let skinned = n.skin().is_some() && jj.len() == pos.len() && ww.len() == pos.len();
            let mut verts = Vec::with_capacity(pos.len());
            for i in 0..pos.len() {
                let mut joint = [base; 4];
                let mut weight = [65535u16, 0, 0, 0];
                if skinned {
                    let sum: f32 = ww[i].iter().sum::<f32>().max(1e-6);
                    let mut left = 65535i32;
                    let big = (0..4).max_by(|&a, &b| ww[i][a].total_cmp(&ww[i][b])).unwrap();
                    for k in 0..4 {
                        joint[k] = *table.get(jj[i][k] as usize).ok_or("a vertex points at a joint its skin does not have")?;
                        weight[k] = (ww[i][k] / sum * 65535.0).round() as u16;
                        left -= weight[k] as i32;
                    }
                    weight[big] = (weight[big] as i32 + left).clamp(0, 65535) as u16;
                }
                let c = col.get(i).copied().unwrap_or([1.0; 4]);
                verts.push(Vert { pos: pos[i], nrm: nrm.get(i).copied().ok_or("fewer normals than places")?, uv: uv.get(i).copied().unwrap_or_default(), col: c.map(|x| (x * 255.0 + 0.5) as u8), joint, weight });
            }
            let mut morphs = vec![];
            for t in r.read_morph_targets() {
                if let Some(d) = t.0 {
                    morphs.push(d.collect::<Vec<_>>());
                }
            }
            let mat = p.material().index().unwrap_or(0);
            let order = match mats[mat].alpha {
                Alpha::Opaque => 0.0,
                Alpha::Mask => 1.0,
                Alpha::Blend => 2.0,
            };
            prims.push(Prim { name: mesh.name().or(n.name()).unwrap_or("").into(), verts, idx, mat, morphs, mesh: mesh.index(), order });
        }
    }
    if palette.len() > MAX_JOINTS {
        return Err(format!("{} joints, {} are allowed", palette.len(), MAX_JOINTS));
    }
    prims.sort_by(|a, b| a.order.total_cmp(&b.order)); // stable: blended layers keep the order of the file
    if prims.is_empty() {
        return Err("no mesh in the file".into());
    }

    // ---- pictures
    let mut images = vec![];
    let mut used: Vec<bool> = vec![false; doc.images().count()];
    for m in &mats {
        if let Some(t) = m.tex {
            used[t] = true;
        }
    }
    for (i, im) in doc.images().enumerate() {
        if !used[i] {
            images.push((1, 1, vec![255; 4]));
            continue;
        }
        let bytes: Vec<u8> = match im.source() {
            gltf::image::Source::View { view, .. } => {
                let b = &bufs[view.buffer().index()];
                b.get(view.offset()..view.offset() + view.length()).ok_or("a picture outside the file")?.to_vec()
            }
            gltf::image::Source::Uri { uri, .. } => match uri.split_once("base64,") {
                Some((_, d)) => b64(d),
                None => return Err("a picture outside the file".into()),
            },
        };
        let d = image::load_from_memory(&bytes).map_err(|e| format!("picture {i}: {e}"))?;
        if d.width() > 4096 || d.height() > 4096 {
            return Err("a picture is larger than 4096 pixels".into());
        }
        let d = d.to_rgba8();
        images.push((d.width(), d.height(), d.into_raw()));
    }

    // ---- clips
    let mut clips = vec![];
    for a in doc.animations() {
        let ex: serde_json::Value = a.extras().as_ref().and_then(|r| serde_json::from_str(r.get()).ok()).unwrap_or_default();
        let faces = ex["faces"].as_array().into_iter().flatten().filter_map(|f| Some((f[0].as_f64()? as f32, f[1].as_str()?.to_string(), f[2].as_f64()? as f32))).collect();
        let mut c = Clip { name: a.name().unwrap_or("clip").into(), len: 0.0, channels: vec![], faces, floor: ex["floor"].as_bool().unwrap_or(true) };
        for ch in a.channels() {
            let r = ch.reader(|b| bufs.get(b.index()).map(|v| &v[..]));
            let Some(inp) = r.read_inputs() else { continue };
            let times: Vec<f32> = inp.collect();
            if times.is_empty() {
                continue;
            }
            let track = match r.read_outputs() {
                Some(gltf::animation::util::ReadOutputs::Translations(t)) => Track::T(t.map(Vec3::from_array).collect()),
                Some(gltf::animation::util::ReadOutputs::Rotations(t)) => Track::R(t.into_f32().map(Quat::from_array).collect()),
                Some(gltf::animation::util::ReadOutputs::Scales(t)) => Track::S(t.map(Vec3::from_array).collect()),
                _ => continue,
            };
            let mode = match ch.sampler().interpolation() {
                gltf::animation::Interpolation::Step => 0,
                gltf::animation::Interpolation::Linear => 1,
                gltf::animation::Interpolation::CubicSpline => 2,
            };
            // a broken file must not stop the player later: as many values as the keys need, all numbers finite, times that rise
            let n = match &track { Track::T(v) | Track::S(v) => v.len(), Track::R(v) => v.len() };
            let finite = match &track { Track::T(v) | Track::S(v) => v.iter().all(|x| x.is_finite()), Track::R(v) => v.iter().all(|q| q.is_finite() && q.length_squared() > 1e-6 || mode == 2 && q.is_finite()) };
            if n != times.len() * if mode == 2 { 3 } else { 1 } || !finite || !times.iter().all(|t| t.is_finite() && *t >= 0.0) || times.windows(2).any(|w| w[1] < w[0]) {
                return Err(format!("clip {}: its keys do not fit together", c.name));
            }
            c.len = c.len.max(*times.last().unwrap());
            c.channels.push(Channel { node: ch.target().node().index(), times, track, mode });
        }
        clips.push(c);
    }
    if credit.is_empty() {
        credit = doc.as_json().asset.copyright.clone().unwrap_or_default();
    }
    let sets = doc.extension_value("LCO_avatar").cloned().unwrap_or_default();
    Ok(Model { bytes: data.len(), nodes, order, palette, skins, prims, mats, images, clips, human, exprs, credit, faces_back, sets })
}

impl Model {
    pub fn tris(&self) -> usize {
        self.prims.iter().map(|p| p.idx.len() / 3).sum()
    }
    pub fn verts(&self) -> usize {
        self.prims.iter().map(|p| p.verts.len()).sum()
    }
}
