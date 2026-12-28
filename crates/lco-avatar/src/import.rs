//! Reads one GLB or VRM file into plain arrays. No GPU, no clock, no file system: bytes in, a
//! `Model` or a `Refused` out. Every count is checked before something is allocated for it; what a
//! figure does not need (cameras, lights, normal and metal maps) is dropped.
use crate::cover;
use crate::glb;
use crate::limits;
use crate::measure;
use crate::mips;
use crate::model::*;
use crate::read::{Source, clean, data_uri};
use crate::refused::{Refused, Stop};
use crate::vrm;
use glam::{Mat4, Quat, Vec2, Vec3, Vec4};
use gltf::json::Root;
use gltf::json::animation::{Interpolation, Property};
use gltf::json::material::AlphaMode;
use gltf::json::mesh::{Mode as Draw, Semantic};
use gltf::json::validation::Checked;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

/// extensions a file may require; everything else is refused instead of being drawn wrong
const KNOWN: [&str; 4] = [
    "KHR_texture_transform",
    "KHR_materials_unlit",
    "KHR_materials_emissive_strength",
    "KHR_mesh_quantization",
];

/// Reads a file that is already in memory. May panic if the JSON reader does: call it through
/// `worker` (or `catch_unwind`).
pub fn read(data: &[u8], stop: &Stop) -> Result<Model, Refused> {
    read_with(data, stop, Caps::USER)
}

/// Reads the figure that is compiled into the program: it is ours, so it may be larger than a file
/// from outside (`limits::BUILTIN_TRIANGLES`). Every other limit stays.
pub fn read_builtin(data: &[u8], stop: &Stop) -> Result<Model, Refused> {
    let mut m = read_with(data, stop, Caps::BUILTIN)?;
    // (only here: a file from outside may have the names of our clothes, and pieces without number)
    crate::cloth::mark(&mut m, stop)?;
    Ok(m)
}

/// how many triangles and vertices a file may hold: the only limits that differ between a file
/// from outside and the built-in figure
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Caps {
    pub triangles: usize,
    pub vertices: usize,
}

impl Caps {
    pub const USER: Caps = Caps {
        triangles: limits::TRIANGLES,
        vertices: limits::VERTICES,
    };
    pub const BUILTIN: Caps = Caps {
        triangles: limits::BUILTIN_TRIANGLES,
        vertices: limits::BUILTIN_VERTICES,
    };
}

fn read_with(data: &[u8], stop: &Stop, caps: Caps) -> Result<Model, Refused> {
    let g = glb::split(data)?;
    let root = document(g.json)?;
    stop.ok()?;
    let src = Source::new(&root, g.bin, stop)?;
    build(&src, caps)
}

/// the JSON part, checked by the gltf crate's own rules
fn document(json: &[u8]) -> Result<Root, Refused> {
    let mut root: Root = gltf::json::deserialize::from_slice(json).map_err(|_| Refused::Broken)?;
    if root
        .extensions_required
        .iter()
        .any(|e| !KNOWN.contains(&e.as_str()))
    {
        return Err(Refused::Extension);
    }
    // the crate would refuse the ones it was built without
    root.extensions_required.clear();
    if root.nodes.len() > limits::NODES {
        return Err(Refused::Nodes);
    }
    if root.materials.len() > limits::MATERIALS {
        return Err(Refused::Parts);
    }
    if root.animations.len() > limits::CLIPS {
        return Err(Refused::Clips);
    }
    let doc = gltf::Document::from_json(root).map_err(|_| Refused::Broken)?;
    Ok(doc.into_json())
}

fn build(src: &Source, caps: Caps) -> Result<Model, Refused> {
    let root = src.root;
    let (nodes, order) = tree(root)?;
    let said = vrm::read(root);
    let sets = vrm::sets(root);
    let (mats, pictures) = materials(root)?;
    let shown = shown(root, &nodes);
    let mut meshes = Meshes::plan(src, &shown, caps)?;
    let used = used_shapes(&said.exprs);
    let parts = meshes.read(src, &nodes, &shown, &mats, &used)?;
    let images = images(src, &pictures)?;
    let springs = vrm::springs(root, &nodes);
    let mut m = Model {
        nodes,
        order,
        palette: meshes.palette,
        parts,
        mats,
        images,
        clips: vec![],
        human: said.human,
        exprs: said.exprs,
        name: said.name,
        credit: said.credit,
        faces_back: said.faces_back,
        look_at: said.look_at,
        springs,
        sets,
        cuts: vec![],
        root: Mat4::IDENTITY,
        height: 1.7,
        body: 1.7,
    };
    m.clips = clips(src, m.humanoid(), m.human.get("hips").copied())?;
    measure::stand(&mut m)?;
    cover::check(&m, src.stop)?;
    Ok(m)
}

// ---- nodes

fn finite(v: &[f32]) -> bool {
    v.iter().all(|x| x.is_finite() && x.abs() < 1e9)
}

/// All nodes, and their order with parents first. A node with two parents or a loop is refused.
fn tree(root: &Root) -> Result<(Vec<Node>, Vec<usize>), Refused> {
    let n = root.nodes.len();
    let mut nodes = Vec::with_capacity(n);
    for x in &root.nodes {
        let (t, r, s) = match &x.matrix {
            Some(m) => {
                if !finite(m) {
                    return Err(Refused::Numbers);
                }
                let (s, r, t) = Mat4::from_cols_array(m).to_scale_rotation_translation();
                (
                    t,
                    if r.is_finite() && r.length_squared() > 1e-12 {
                        r.normalize()
                    } else {
                        Quat::IDENTITY
                    },
                    if s.is_finite() { s } else { Vec3::ONE },
                )
            }
            None => {
                let t = x.translation.unwrap_or([0.0; 3]);
                let r = x
                    .rotation
                    .as_ref()
                    .map(|r| r.0)
                    .unwrap_or([0.0, 0.0, 0.0, 1.0]);
                let s = x.scale.unwrap_or([1.0; 3]);
                if !finite(&t) || !finite(&r) || !finite(&s) {
                    return Err(Refused::Numbers);
                }
                let q = Quat::from_array(r);
                (
                    t.into(),
                    if q.length_squared() > 1e-12 {
                        q.normalize()
                    } else {
                        Quat::IDENTITY
                    },
                    s.into(),
                )
            }
        };
        nodes.push(Node {
            name: clean(x.name.as_deref().unwrap_or(""), limits::NAME),
            parent: NONE,
            t,
            r,
            s,
        });
    }
    for (i, x) in root.nodes.iter().enumerate() {
        for c in x.children.iter().flatten() {
            let c = nodes.get_mut(c.value()).ok_or(Refused::Numbers)?;
            if c.parent != NONE {
                return Err(Refused::Loop);
            }
            c.parent = i;
        }
    }
    let mut order: Vec<usize> = (0..n).filter(|&i| nodes[i].parent == NONE).collect();
    let mut k = 0;
    while k < order.len() {
        let i = order[k];
        // every node has one parent, so each is pushed at most once
        order.extend(root.nodes[i].children.iter().flatten().map(|c| c.value()));
        k += 1;
    }
    if order.len() != n {
        return Err(Refused::Loop);
    }
    Ok((nodes, order))
}

/// which nodes the file's scene shows; all of them in a file without scenes
fn shown(root: &Root, nodes: &[Node]) -> Vec<bool> {
    let scene = root.scene.map(|s| s.value()).unwrap_or(0);
    let Some(scene) = root.scenes.get(scene) else {
        return vec![true; nodes.len()];
    };
    let mut on = vec![false; nodes.len()];
    let mut stack: Vec<usize> = scene.nodes.iter().map(|n| n.value()).collect();
    while let Some(i) = stack.pop() {
        if i < on.len() && !on[i] {
            on[i] = true;
            stack.extend(root.nodes[i].children.iter().flatten().map(|c| c.value()));
        }
    }
    on
}

/// what our own files say about a thing in their own words; a long text is nothing of ours
fn extras(e: &gltf::json::Extras) -> serde_json::Value {
    e.as_ref()
        .filter(|r| r.get().len() < 4096)
        .and_then(|r| serde_json::from_str(r.get()).ok())
        .unwrap_or_default()
}

// ---- materials

/// Materials, and the images they show in the order of their use. One more material stands at the
/// end, for meshes without one.
fn materials(root: &Root) -> Result<(Vec<Material>, Vec<usize>), Refused> {
    let mut pictures: Vec<usize> = vec![];
    let mut place: HashMap<usize, usize> = HashMap::new();
    let mut mats = Vec::with_capacity(root.materials.len() + 1);
    for m in &root.materials {
        let p = &m.pbr_metallic_roughness;
        let (mut off, mut scale) = (Vec2::ZERO, Vec2::ONE);
        let mut tex = None;
        if let Some(t) = &p.base_color_texture {
            if let Some(x) = t
                .extensions
                .as_ref()
                .and_then(|e| e.texture_transform.as_ref())
            {
                off = x.offset.0.into();
                scale = x.scale.0.into();
            }
            let image = root
                .textures
                .get(t.index.value())
                .ok_or(Refused::Numbers)?
                .source
                .value();
            if image >= root.images.len() {
                return Err(Refused::Numbers);
            }
            tex = Some(*place.entry(image).or_insert_with(|| {
                pictures.push(image);
                pictures.len() - 1
            }));
        }
        let ex = extras(&m.extras);
        let ext = m.extensions.as_ref();
        let toon = ext
            .and_then(|e| e.others.get("VRMC_materials_mtoon"))
            .map(|t| {
                let f = |v: &serde_json::Value, d: f64| {
                    v.as_f64().unwrap_or(d).clamp(-10.0, 10.0) as f32
                };
                let a = |i: usize| f(&t["shadeColorFactor"][i], 1.0);
                Toon {
                    shade: Vec3::new(a(0), a(1), a(2)),
                    shift: f(&t["shadingShiftFactor"], 0.0),
                    toony: f(&t["shadingToonyFactor"], 0.9).clamp(0.0, 1.0),
                }
            });
        let color = p.base_color_factor.0;
        if !finite(&color) || !off.is_finite() || !scale.is_finite() {
            return Err(Refused::Numbers);
        }
        let word = |k: &str| clean(ex[k].as_str().unwrap_or(""), limits::NAME);
        mats.push(Material {
            name: clean(m.name.as_deref().unwrap_or(""), limits::NAME),
            color: Vec4::from_array(color).clamp(Vec4::ZERO, Vec4::ONE),
            tex,
            uv_off: off,
            uv_scale: scale,
            alpha: match m.alpha_mode {
                Checked::Valid(AlphaMode::Mask) => Alpha::Mask,
                Checked::Valid(AlphaMode::Blend) => Alpha::Blend,
                _ => Alpha::Opaque,
            },
            cutoff: m
                .alpha_cutoff
                .map(|c| c.0)
                .filter(|c| c.is_finite())
                .unwrap_or(0.5)
                .clamp(0.0, 1.0),
            double: m.double_sided,
            unlit: ext.is_some_and(|e| e.unlit.is_some()) && toon.is_none(),
            toon,
            slot: word("slot"),
            kind: word("kind"),
            ao: ex["ao"].as_f64().unwrap_or(0.0) > 0.0,
        });
    }
    if pictures.len() > limits::PICTURES {
        return Err(Refused::Pictures);
    }
    mats.push(Material::default());
    Ok((mats, pictures))
}

/// which set of picture places a material reads
fn uv_set(root: &Root, mat: usize) -> u32 {
    let t = root
        .materials
        .get(mat)
        .and_then(|m| m.pbr_metallic_roughness.base_color_texture.as_ref());
    let by = t
        .and_then(|t| t.extensions.as_ref())
        .and_then(|e| e.texture_transform.as_ref())
        .and_then(|x| x.tex_coord);
    by.or(t.map(|t| t.tex_coord)).unwrap_or(0)
}

// ---- meshes

/// mesh -> its shapes that some face uses, each once
fn used_shapes(exprs: &BTreeMap<String, Expr>) -> HashMap<usize, BTreeSet<usize>> {
    let mut used: HashMap<usize, BTreeSet<usize>> = HashMap::new();
    for s in exprs.values().flat_map(|e| &e.shapes) {
        used.entry(s.0).or_default().insert(s.1);
    }
    used
}

struct Skin {
    /// node and inverse bind of every joint the skin names
    joints: Vec<(usize, Mat4)>,
    /// palette entry of each joint, once a vertex has used it
    slot: Vec<Option<u16>>,
}

struct Meshes {
    skins: Vec<Option<Skin>>,
    palette: Vec<(usize, Mat4)>,
    seen: HashMap<(usize, [u32; 16]), u16>,
    caps: Caps,
}

impl Meshes {
    /// Adds up what the file would need, from its own counts, before one vertex is read.
    fn plan(src: &Source, shown: &[bool], caps: Caps) -> Result<Meshes, Refused> {
        let root = src.root;
        let (mut tris, mut verts, mut parts, mut entries) = (0usize, 0usize, 0usize, 0usize);
        let mut skins: Vec<Option<Skin>> = root.skins.iter().map(|_| None).collect();
        for (i, n) in root.nodes.iter().enumerate() {
            let Some(mesh) = n.mesh.filter(|_| shown[i]) else {
                continue;
            };
            let mesh = root.meshes.get(mesh.value()).ok_or(Refused::Numbers)?;
            let mut drawn = 0;
            for p in &mesh.primitives {
                parts += 1;
                if parts > limits::PARTS {
                    return Err(Refused::Parts);
                }
                if !matches!(p.mode, Checked::Valid(Draw::Triangles)) {
                    continue;
                }
                let pos = p
                    .attributes
                    .get(&Checked::Valid(Semantic::Positions))
                    .ok_or(Refused::Broken)?;
                let nv = src.count(pos.value())?;
                let ni = match p.indices {
                    Some(i) => src.count(i.value())?,
                    None => nv,
                };
                drawn += 1;
                verts = verts.saturating_add(nv);
                tris = tris.saturating_add(ni / 3);
                if tris > caps.triangles {
                    return Err(Refused::Triangles);
                }
                if verts > caps.vertices {
                    return Err(Refused::Vertices);
                }
            }
            if let Some(s) = n.skin.filter(|_| drawn > 0) {
                let k = s.value();
                let s = root.skins.get(k).ok_or(Refused::Numbers)?;
                if skins[k].is_none() {
                    entries = entries.saturating_add(s.joints.len());
                    if entries > limits::SKIN_ENTRIES {
                        return Err(Refused::Joints);
                    }
                    skins[k] = Some(Self::skin(src, s)?);
                }
            }
        }
        Ok(Meshes {
            skins,
            palette: vec![],
            seen: HashMap::new(),
            caps,
        })
    }

    fn skin(src: &Source, s: &gltf::json::Skin) -> Result<Skin, Refused> {
        let ibm: Vec<Mat4> = match s.inverse_bind_matrices {
            Some(a) => {
                let v = src.first::<16>(a.value(), s.joints.len())?;
                if !v.iter().all(|m| finite(m)) {
                    return Err(Refused::Numbers);
                }
                v.iter().map(Mat4::from_cols_array).collect()
            }
            None => vec![Mat4::IDENTITY; s.joints.len()],
        };
        let mut joints = Vec::with_capacity(s.joints.len());
        for (j, m) in s.joints.iter().zip(ibm) {
            if j.value() >= src.root.nodes.len() {
                return Err(Refused::Numbers);
            }
            joints.push((j.value(), m));
        }
        Ok(Skin {
            slot: vec![None; joints.len()],
            joints,
        })
    }

    /// the palette entry of a joint; skins that repeat a joint share its entry
    fn entry(&mut self, node: usize, ibm: Mat4) -> Result<u16, Refused> {
        let next = self.palette.len();
        let k = *self
            .seen
            .entry((node, ibm.to_cols_array().map(f32::to_bits)))
            .or_insert(next as u16);
        if k as usize == next {
            if next >= limits::JOINTS {
                return Err(Refused::Joints);
            }
            self.palette.push((node, ibm));
        }
        Ok(k)
    }

    fn joint(&mut self, skin: usize, joint: usize) -> Result<u16, Refused> {
        let s = self
            .skins
            .get(skin)
            .and_then(|s| s.as_ref())
            .ok_or(Refused::Numbers)?;
        let slot = *s.slot.get(joint).ok_or(Refused::Numbers)?;
        if let Some(k) = slot {
            return Ok(k);
        }
        let (node, ibm) = s.joints[joint];
        let k = self.entry(node, ibm)?;
        if let Some(s) = self.skins[skin].as_mut() {
            s.slot[joint] = Some(k);
        }
        Ok(k)
    }

    fn read(
        &mut self,
        src: &Source,
        nodes: &[Node],
        shown: &[bool],
        mats: &[Material],
        used: &HashMap<usize, BTreeSet<usize>>,
    ) -> Result<Vec<Part>, Refused> {
        let root = src.root;
        let mut parts: Vec<Part> = vec![];
        let mut shape_values = 0usize;
        for (i, n) in root.nodes.iter().enumerate() {
            let Some(mi) = n.mesh.filter(|_| shown[i]).map(|m| m.value()) else {
                continue;
            };
            let mesh = root.meshes.get(mi).ok_or(Refused::Numbers)?;
            let name = clean(mesh.name.as_deref().unwrap_or(&nodes[i].name), limits::NAME);
            for p in &mesh.primitives {
                src.stop.ok()?;
                if !matches!(p.mode, Checked::Valid(Draw::Triangles)) {
                    continue;
                }
                let mat = p.material.map(|m| m.value()).unwrap_or(mats.len() - 1);
                if mat >= mats.len() {
                    return Err(Refused::Numbers);
                }
                let mut part = Part {
                    name: name.clone(),
                    verts: vec![],
                    idx: vec![],
                    mat,
                    shapes: vec![],
                    mesh: mi,
                };
                self.geometry(src, p, i, n.skin.map(|s| s.value()), &mut part)?;
                if part.idx.is_empty() {
                    continue;
                }
                let targets = p.targets.as_deref().unwrap_or_default();
                for &k in used.get(&mi).into_iter().flatten() {
                    let Some(a) = targets.get(k).and_then(|t| t.positions) else {
                        continue;
                    };
                    shape_values = shape_values.saturating_add(part.verts.len());
                    if shape_values > limits::SHAPE_VALUES {
                        return Err(Refused::Shapes);
                    }
                    let d = src.floats::<3>(a.value(), part.verts.len(), Refused::Numbers)?;
                    if d.len() != part.verts.len() || !d.iter().all(|v| finite(v)) {
                        return Err(Refused::Numbers);
                    }
                    part.shapes.push((k, d));
                }
                parts.push(part);
            }
        }
        if parts.is_empty() {
            return Err(Refused::NoMesh);
        }
        // blended layers come last and keep the order of the file
        let rank = |p: &Part| match mats[p.mat].alpha {
            Alpha::Opaque => 0,
            Alpha::Mask => 1,
            Alpha::Blend => 2,
        };
        parts.sort_by_key(rank);
        Ok(parts)
    }

    fn geometry(
        &mut self,
        src: &Source,
        p: &gltf::json::mesh::Primitive,
        node: usize,
        skin: Option<usize>,
        part: &mut Part,
    ) -> Result<(), Refused> {
        let at = |s: Semantic| p.attributes.get(&Checked::Valid(s)).map(|a| a.value());
        let pos = src.floats::<3>(
            at(Semantic::Positions).ok_or(Refused::Broken)?,
            self.caps.vertices,
            Refused::Vertices,
        )?;
        let n = pos.len();
        if !pos.iter().all(|v| finite(v)) {
            return Err(Refused::Numbers);
        }
        let mut idx: Vec<u32> = match p.indices {
            Some(i) => src
                .wholes::<1>(i.value(), self.caps.triangles * 3 + 2, Refused::Triangles)?
                .into_iter()
                .map(|i| i[0])
                .collect(),
            None => (0..n as u32).collect(),
        };
        idx.truncate(idx.len() / 3 * 3);
        if idx.iter().any(|&i| i as usize >= n) {
            return Err(Refused::Numbers);
        }
        let mut nrm = match at(Semantic::Normals) {
            Some(a) => src.floats::<3>(a, n, Refused::Numbers)?,
            None => {
                let mut v = vec![Vec3::ZERO; n];
                for t in idx.as_chunks::<3>().0 {
                    let q = |k: usize| Vec3::from_array(pos[t[k] as usize]);
                    let f = (q(1) - q(0)).cross(q(2) - q(0));
                    t.iter().for_each(|&i| v[i as usize] += f);
                }
                v.into_iter()
                    .map(|n| n.normalize_or_zero().to_array())
                    .collect()
            }
        };
        // what is not a place may be wrong without harm: it is put right
        for v in nrm.iter_mut().filter(|v| !finite(&v[..])) {
            *v = [0.0, 0.0, 1.0];
        }
        let set = uv_set(src.root, part.mat);
        let mut uv = match at(Semantic::TexCoords(set)) {
            Some(a) => src.floats::<2>(a, n, Refused::Numbers)?,
            None => vec![[0.0; 2]; n],
        };
        for v in uv.iter_mut().filter(|v| !finite(&v[..])) {
            *v = [0.0; 2];
        }
        let col: Vec<[f32; 4]> = match at(Semantic::Colors(0)) {
            Some(a) => match src.floats::<4>(a, n, Refused::Numbers) {
                Ok(v) => v,
                Err(_) => src
                    .floats::<3>(a, n, Refused::Numbers)?
                    .into_iter()
                    .map(|c| [c[0], c[1], c[2], 1.0])
                    .collect(),
            },
            None => vec![[1.0; 4]; n],
        };
        let table = match (skin, at(Semantic::Joints(0)), at(Semantic::Weights(0))) {
            (Some(s), Some(j), Some(w)) => Some((
                s,
                src.wholes::<4>(j, n, Refused::Numbers)?,
                src.floats::<4>(w, n, Refused::Numbers)?,
            )),
            _ => None,
        };
        let whole = |l: usize| l == n;
        if !whole(nrm.len())
            || !whole(uv.len())
            || !whole(col.len())
            || table
                .as_ref()
                .is_some_and(|(_, j, w)| !whole(j.len()) || !whole(w.len()))
        {
            return Err(Refused::Numbers);
        }
        // only what a triangle uses may need a joint
        let mut on = vec![false; n];
        idx.iter().for_each(|&i| on[i as usize] = true);
        let fixed = match &table {
            None if !idx.is_empty() => self.entry(node, Mat4::IDENTITY)?,
            _ => 0,
        };
        part.verts.reserve(n);
        for i in 0..n {
            let (mut joint, mut weight) = ([fixed; 4], [65535u16, 0, 0, 0]);
            if let Some((s, jj, ww)) = table.as_ref().filter(|_| on[i]) {
                let w = ww[i].map(|x| {
                    if x.is_finite() {
                        x.clamp(0.0, 1e6)
                    } else {
                        0.0
                    }
                });
                let sum: f32 = w.iter().sum();
                if sum <= 1e-6 {
                    joint = [self.joint(*s, jj[i][0] as usize)?; 4];
                } else {
                    let mut left = 65535i32;
                    let mut big = 0;
                    for k in 0..4 {
                        weight[k] = (w[k] / sum * 65535.0).round() as u16;
                        left -= weight[k] as i32;
                        if w[k] > w[big] {
                            big = k;
                        }
                    }
                    weight[big] = (weight[big] as i32 + left).clamp(0, 65535) as u16;
                    for k in 0..4 {
                        if weight[k] > 0 {
                            joint[k] = self.joint(*s, jj[i][k] as usize)?;
                        }
                    }
                }
            }
            part.verts.push(Vert {
                pos: pos[i],
                nrm: nrm[i],
                uv: uv[i],
                col: col[i].map(|x| (x.clamp(0.0, 1.0) * 255.0 + 0.5) as u8),
                joint,
                weight,
            });
        }
        part.idx = idx;
        Ok(())
    }
}

// ---- pictures

fn images(src: &Source, list: &[usize]) -> Result<Vec<Picture>, Refused> {
    let mut left = limits::PICTURE_BYTES;
    // all of them may lie in the same place of the file: what is read again counts again
    let mut read = limits::FILE;
    let mut out = Vec::with_capacity(list.len());
    for &i in list {
        src.stop.ok()?;
        let im = src.root.images.get(i).ok_or(Refused::Numbers)?;
        let owned;
        let bytes: &[u8] = match (&im.buffer_view, &im.uri) {
            (Some(v), _) => src.view(*v)?,
            (None, Some(u)) => {
                owned = data_uri(u)?;
                &owned
            }
            (None, None) => return Err(Refused::Broken),
        };
        read = read.checked_sub(bytes.len()).ok_or(Refused::Pictures)?;
        out.push(picture(bytes, &mut left, src.stop)?);
    }
    Ok(out)
}

/// The pieces of a PNG that make its picture. Whatever else it carries along (colour profiles,
/// texts, the frames of a film) can unpack to any size and shows nothing here: the decoder does not
/// even see it. It also ends when the job is stopped, so that a long decode ends too.
struct PngPieces<'a> {
    rest: &'a [u8],
    /// bytes of `rest` that are handed on before the next piece is looked at
    pass: usize,
    stop: &'a Stop,
}

impl<'a> PngPieces<'a> {
    fn new(file: &'a [u8], stop: &'a Stop) -> PngPieces<'a> {
        PngPieces {
            rest: file,
            // the eight bytes that say it is a PNG
            pass: file.len().min(8),
            stop,
        }
    }
}

impl std::io::BufRead for PngPieces<'_> {
    fn fill_buf(&mut self) -> std::io::Result<&[u8]> {
        if self.stop.stopped() {
            return Err(std::io::ErrorKind::TimedOut.into());
        }
        while self.pass == 0 && !self.rest.is_empty() {
            let Some(head) = self.rest.first_chunk::<8>() else {
                self.pass = self.rest.len();
                break;
            };
            let len = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as usize;
            // with its length, its name and its sum
            let whole = len.saturating_add(12).min(self.rest.len());
            match &head[4..] {
                b"IHDR" | b"PLTE" | b"tRNS" | b"IDAT" | b"IEND" => self.pass = whole,
                _ => self.rest = &self.rest[whole..],
            }
        }
        Ok(&self.rest[..self.pass.min(1 << 16)])
    }
    fn consume(&mut self, n: usize) {
        let n = n.min(self.pass);
        self.rest = &self.rest[n..];
        self.pass -= n;
    }
}
impl std::io::Read for PngPieces<'_> {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        let have = std::io::BufRead::fill_buf(self)?;
        let n = have.len().min(b.len());
        b[..n].copy_from_slice(&have[..n]);
        std::io::BufRead::consume(self, n);
        Ok(n)
    }
}
impl std::io::Seek for PngPieces<'_> {
    /// the decoder asks for it and never uses it
    fn seek(&mut self, _: std::io::SeekFrom) -> std::io::Result<u64> {
        Err(std::io::ErrorKind::Unsupported.into())
    }
}

/// PNG or JPEG, told by the first bytes. Its size is looked at before anything is unpacked.
fn picture(bytes: &[u8], left: &mut usize, stop: &Stop) -> Result<Picture, Refused> {
    use image::ImageDecoder;
    let side = limits::PICTURE_SIDE;
    let mut lim = image::Limits::no_limits();
    lim.max_image_width = Some(side);
    lim.max_image_height = Some(side);
    // sixteen bits a channel, and room for the decoder's rows
    lim.max_alloc = Some(side as u64 * side as u64 * 8 + (16 << 20));
    let bad = |e: image::ImageError| match e {
        image::ImageError::Limits(_) => Refused::PictureSize,
        _ if stop.stopped() => Refused::Stopped,
        _ => Refused::PictureBroken,
    };
    let dec: Box<dyn ImageDecoder + '_> = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        let src = PngPieces::new(bytes, stop);
        Box::new(image::codecs::png::PngDecoder::with_limits(src, lim.clone()).map_err(bad)?)
    } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        // its decoder goes over the whole picture for every layer, and asks nobody on its way; what
        // it takes for a layer or a list of codes begins with these bytes, wherever it looks
        let (mut layers, mut tables) = (0, 0);
        for b in bytes.windows(2) {
            layers += usize::from(b == [0xff, 0xda]);
            tables += usize::from(b == [0xff, 0xc4]);
        }
        if layers > limits::PICTURE_LAYERS || tables > limits::PICTURE_TABLES {
            return Err(Refused::PictureBroken);
        }
        let src = std::io::Cursor::new(bytes);
        Box::new(image::codecs::jpeg::JpegDecoder::new(src).map_err(bad)?)
    } else {
        return Err(Refused::PictureBroken);
    };
    let (w, h) = dec.dimensions();
    if w > side || h > side {
        return Err(Refused::PictureSize);
    }
    if w == 0 || h == 0 {
        return Err(Refused::PictureBroken);
    }
    let need = w as usize * h as usize * 4;
    *left = left.checked_sub(need).ok_or(Refused::Pictures)?;
    if dec.total_bytes() > side as u64 * side as u64 * 16 {
        return Err(Refused::PictureSize);
    }
    let px = image::DynamicImage::from_decoder(dec)
        .map_err(bad)?
        .into_rgba8()
        .into_raw();
    if px.len() != need {
        return Err(Refused::PictureBroken);
    }
    let (mut w, mut h, mut px) = (w, h, px);
    while w > limits::PICTURE_KEPT || h > limits::PICTURE_KEPT {
        stop.ok()?;
        (w, h, px) = mips::half(w, h, &px);
    }
    Ok(Picture { w, h, px })
}

// ---- clips

/// a number of our own words, or nothing
fn number(v: &serde_json::Value, most: f32) -> Option<f32> {
    let x = v.as_f64()? as f32;
    x.is_finite().then(|| x.clamp(-most, most))
}

fn says(e: &serde_json::Value) -> Says {
    let yes = |k: &str| e[k].as_bool() == Some(true);
    let name = |k: &str| e[k].as_str().map(|s| clean(s, limits::NAME));
    let turn = number(&e["turn"], 360.0).unwrap_or(0.0);
    // how far it has gone, or still has to go: pairs of a time and metres to the figure's left
    let way = e["way"].as_array().and_then(|w| {
        let x = |v: Option<&serde_json::Value>| number(&v?[1], 1e3);
        Some(x(w.last())? - x(w.first())?)
    });
    let side = |x: f32| if x > 0.0 { 1 } else { -1 };
    let speed = number(&e["speed"], 1e3);
    let goes = match (way, speed) {
        (Some(w), _) if w != 0.0 => Some(side(w)),
        (_, Some(_)) if turn != 0.0 => Some(side(turn)),
        (_, Some(_)) => Some(0),
        _ => None,
    };
    let link = |k: &str, turn: f32| {
        Some(Link {
            clip: name(k)?,
            at: number(&e["at"], limits::CLIP_SECONDS).unwrap_or(0.0),
            turn,
        })
    };
    Says {
        stand: yes("stand"),
        loops: yes("loop"),
        asked: e["free"].as_bool() == Some(false),
        feet: name("set").unwrap_or_default(),
        goes,
        // a way in or out is gone at a run
        fast: goes.is_some() && (way.is_some() || speed.is_some_and(|s| s > 2.0)),
        hangs: e["floor"].as_bool() == Some(false),
        then: link("then", turn),
        // whoever comes running looks to where he goes
        needs: link("needs", goes.unwrap_or(0) as f32 * 90.0),
    }
}

/// `faces`: from, which, seconds
fn acts(e: &serde_json::Value) -> Vec<Act> {
    let one = |v: &serde_json::Value| {
        let from = number(&v[0], limits::CLIP_SECONDS)?;
        let long = number(&v[2], limits::CLIP_SECONDS)?;
        Some(Act {
            from,
            to: from + long,
            face: clean(v[1].as_str()?, limits::NAME),
        })
    };
    let list = e["faces"].as_array().into_iter().flatten();
    list.filter_map(one).take(limits::ACTS).collect()
}

fn clips(src: &Source, humanoid: bool, hips: Option<usize>) -> Result<Vec<Clip>, Refused> {
    let root = src.root;
    let mut left = limits::KEYS;
    let mut times_of: HashMap<usize, Arc<[f32]>> = HashMap::new();
    let mut out = Vec::with_capacity(root.animations.len());
    for a in &root.animations {
        let words = extras(&a.extras);
        let mut c = Clip {
            name: clean(a.name.as_deref().unwrap_or("clip"), limits::NAME),
            len: 0.0,
            says: says(&words),
            acts: acts(&words),
            channels: vec![],
        };
        for ch in &a.channels {
            src.stop.ok()?;
            let s = a.samplers.get(ch.sampler.value()).ok_or(Refused::Broken)?;
            let node = ch.target.node.value();
            if node >= root.nodes.len() {
                return Err(Refused::ClipKeys);
            }
            let Checked::Valid(path) = ch.target.path.as_ref() else {
                return Err(Refused::ClipKeys);
            };
            let keep = match path {
                Property::Rotation => true,
                // of a person only the hips wander; other moves and sizes would pull a figure apart
                // that has other proportions
                Property::Translation => !humanoid || hips == Some(node),
                Property::Scale => !humanoid,
                _ => false,
            };
            if !keep {
                continue;
            }
            let Checked::Valid(how) = s.interpolation.as_ref() else {
                return Err(Refused::ClipKeys);
            };
            let mode = match how {
                Interpolation::Step => Mode::Step,
                Interpolation::Linear => Mode::Linear,
                Interpolation::CubicSpline => Mode::Cubic,
            };
            let input = s.input.value();
            let n = src.count(input)?;
            if n == 0 {
                continue;
            }
            let per = if mode == Mode::Cubic { 3 } else { 1 };
            let values = n.checked_mul(per).ok_or(Refused::ClipKeys)?;
            left = left.checked_sub(values).ok_or(Refused::ClipKeys)?;
            let times = match times_of.get(&input) {
                Some(t) => t.clone(),
                None => {
                    let t: Vec<f32> = src
                        .floats::<1>(input, limits::KEYS, Refused::ClipKeys)?
                        .into_iter()
                        .map(|t| t[0])
                        .collect();
                    if !finite(&t) || t[0] < 0.0 || t.windows(2).any(|w| w[1] < w[0]) {
                        return Err(Refused::ClipKeys);
                    }
                    let t: Arc<[f32]> = t.into();
                    times_of.insert(input, t.clone());
                    t
                }
            };
            let last = times[times.len() - 1];
            if last > limits::CLIP_SECONDS {
                return Err(Refused::Clips);
            }
            if c.channels.len() >= limits::CHANNELS {
                return Err(Refused::ClipKeys);
            }
            let o = s.output.value();
            if src.count(o)? != values {
                return Err(Refused::ClipKeys);
            }
            let v3 = |v: Vec<[f32; 3]>| -> Result<Vec<Vec3>, Refused> {
                if v.iter().all(|x| finite(x)) {
                    Ok(v.into_iter().map(Vec3::from_array).collect())
                } else {
                    Err(Refused::ClipKeys)
                }
            };
            let track = match path {
                Property::Translation => {
                    Track::T(v3(src.floats::<3>(o, values, Refused::ClipKeys)?)?)
                }
                Property::Scale => Track::S(v3(src.floats::<3>(o, values, Refused::ClipKeys)?)?),
                _ => {
                    let v = src.floats::<4>(o, values, Refused::ClipKeys)?;
                    // a turn of length 0 turns nothing; the speeds of a cubic key may be 0
                    let turns = |i: usize, q: &[f32; 4]| {
                        per == 3 && i % 3 != 1 || q.iter().map(|x| x * x).sum::<f32>() > 1e-6
                    };
                    if !v.iter().enumerate().all(|(i, q)| finite(q) && turns(i, q)) {
                        return Err(Refused::ClipKeys);
                    }
                    Track::R(v.into_iter().map(Quat::from_array).collect())
                }
            };
            c.len = c.len.max(last);
            c.channels.push(Channel {
                node,
                times,
                track,
                mode,
            });
        }
        out.push(c);
    }
    Ok(out)
}
