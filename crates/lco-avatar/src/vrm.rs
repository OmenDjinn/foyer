//! What a file says about its figure: bones, faces, name and credit. VRM 1.0, VRM 0.x, or plain
//! bone names.
use crate::hold::{Hold, Turn};
use crate::limits;
use crate::model::*;
use crate::read::clean;
use glam::{Quat, Vec2, Vec3};
use gltf::json::Root;
use serde_json::Value;
use std::collections::BTreeMap;

/// What was read. The indices are checked against the file here, so nothing later has to.
#[derive(Default)]
pub struct Said {
    pub human: BTreeMap<String, usize>,
    pub exprs: BTreeMap<String, Expr>,
    pub name: String,
    pub credit: String,
    pub faces_back: bool,
    pub look_at: LookAt,
}

const UNITY: &[(&str, &str)] = &[
    ("Hips", "hips"),
    ("Spine", "spine"),
    ("Chest", "chest"),
    ("UpperChest", "upperChest"),
    ("Neck", "neck"),
    ("Head", "head"),
    ("LeftShoulder", "leftShoulder"),
    ("LeftUpperArm", "leftUpperArm"),
    ("LeftLowerArm", "leftLowerArm"),
    ("LeftHand", "leftHand"),
    ("RightShoulder", "rightShoulder"),
    ("RightUpperArm", "rightUpperArm"),
    ("RightLowerArm", "rightLowerArm"),
    ("RightHand", "rightHand"),
    ("LeftUpperLeg", "leftUpperLeg"),
    ("LeftLowerLeg", "leftLowerLeg"),
    ("LeftFoot", "leftFoot"),
    ("LeftToes", "leftToes"),
    ("RightUpperLeg", "rightUpperLeg"),
    ("RightLowerLeg", "rightLowerLeg"),
    ("RightFoot", "rightFoot"),
    ("RightToes", "rightToes"),
];

/// VRM 0.x's names of faces -> VRM 1.0's
const OLD_FACES: &[(&str, &str)] = &[
    ("joy", "happy"),
    ("angry", "angry"),
    ("sorrow", "sad"),
    ("fun", "relaxed"),
    ("surprised", "surprised"),
    ("blink", "blink"),
    ("blink_l", "blinkLeft"),
    ("blink_r", "blinkRight"),
    ("a", "aa"),
    ("i", "ih"),
    ("u", "ou"),
    ("e", "ee"),
    ("o", "oh"),
    ("lookleft", "lookLeft"),
    ("lookright", "lookRight"),
];

/// Shapes each mesh has (the most any of its parts has). Counted once: a file can bind sixty
/// thousand times to a mesh of a hundred thousand parts.
fn shapes_of(root: &Root) -> Vec<usize> {
    root.meshes
        .iter()
        .map(|m| {
            m.primitives
                .iter()
                .map(|p| p.targets.as_ref().map_or(0, |t| t.len()))
                .max()
                .unwrap_or(0)
        })
        .collect()
}

impl Expr {
    /// the same shape twice is one shape
    fn bind(&mut self, mesh: usize, shape: usize, weight: f32) {
        match self.shapes.iter_mut().find(|s| (s.0, s.1) == (mesh, shape)) {
            Some(s) => s.2 = (s.2 + weight).clamp(-1.0, 1.0),
            None => self.shapes.push((mesh, shape, weight.clamp(-1.0, 1.0))),
        }
    }
    /// the last one wins
    fn place(&mut self, mat: usize, off: Vec2, scale: Vec2) {
        self.uv.retain(|u| u.0 != mat);
        self.uv.push((mat, off, scale));
    }
}

fn index(v: &Value) -> Option<usize> {
    v.as_u64().and_then(|n| usize::try_from(n).ok())
}

fn real(v: &Value, d: f32) -> Option<f32> {
    let x = v.as_f64().map(|x| x as f32).unwrap_or(d);
    x.is_finite().then_some(x)
}

/// name of a bone or a face: short, and only what such names are made of
fn word(s: &str) -> Option<String> {
    let ok = !s.is_empty() && s.len() <= limits::NAME && s.chars().all(|c| !c.is_control());
    ok.then(|| s.to_string())
}

pub fn read(root: &Root) -> Said {
    let mut s = Said::default();
    let ext = root.extensions.as_ref();
    let get = |k: &str| ext.and_then(|e| e.others.get(k));
    if let Some(v) = get("VRMC_vrm") {
        new_vrm(root, v, &mut s);
    } else if let Some(v) = get("VRM") {
        old_vrm(root, v, &mut s);
    } else {
        by_name(root, &mut s);
    }
    if s.credit.is_empty() {
        s.credit = clean(
            root.asset.copyright.as_deref().unwrap_or(""),
            limits::CREDIT,
        );
    }
    s
}

fn bone(root: &Root, s: &mut Said, k: &str, node: Option<usize>) {
    if let (Some(k), Some(n)) = (word(k), node.filter(|n| *n < root.nodes.len()))
        && s.human.len() < limits::JOINTS
    {
        s.human.entry(k).or_insert(n);
    }
}

fn new_vrm(root: &Root, v: &Value, s: &mut Said) {
    let shapes = shapes_of(root);
    for (k, b) in v["humanoid"]["humanBones"]
        .as_object()
        .into_iter()
        .flatten()
    {
        bone(root, s, k, index(&b["node"]));
    }
    for group in ["preset", "custom"] {
        for (k, e) in v["expressions"][group].as_object().into_iter().flatten() {
            let Some(k) = word(k) else { continue };
            if s.exprs.len() >= limits::EXPRESSIONS {
                break;
            }
            let mut x = Expr {
                binary: e["isBinary"].as_bool().unwrap_or(false),
                ..Default::default()
            };
            for b in e["morphTargetBinds"]
                .as_array()
                .into_iter()
                .flatten()
                .take(limits::BINDS)
            {
                let mesh = index(&b["node"])
                    .and_then(|n| root.nodes.get(n))
                    .and_then(|n| n.mesh)
                    .map(|m| m.value());
                let (Some(mesh), Some(i), Some(w)) =
                    (mesh, index(&b["index"]), real(&b["weight"], 1.0))
                else {
                    continue;
                };
                if shapes.get(mesh).is_some_and(|n| i < *n) {
                    x.bind(mesh, i, w);
                }
            }
            for b in e["textureTransformBinds"]
                .as_array()
                .into_iter()
                .flatten()
                .take(limits::BINDS)
            {
                let v2 = |k: &str, d: f32| Some(Vec2::new(real(&b[k][0], d)?, real(&b[k][1], d)?));
                let (Some(m), Some(o), Some(sc)) =
                    (index(&b["material"]), v2("offset", 0.0), v2("scale", 1.0))
                else {
                    continue;
                };
                if m < root.materials.len() {
                    x.place(m, o, sc);
                }
            }
            s.exprs.entry(k).or_insert(x);
        }
    }
    s.look_at = match v["lookAt"]["type"].as_str() {
        Some("bone") => LookAt::Bone,
        Some("expression") => LookAt::Expression,
        _ => LookAt::None,
    };
    let m = &v["meta"];
    s.name = clean(m["name"].as_str().unwrap_or(""), limits::NAME);
    let authors: Vec<&str> = m["authors"]
        .as_array()
        .into_iter()
        .flatten()
        .take(8)
        .filter_map(|a| a.as_str())
        .collect();
    s.credit = credit(
        &s.name,
        &authors.join(", "),
        m["copyrightInformation"].as_str().unwrap_or(""),
    );
}

fn old_vrm(root: &Root, v: &Value, s: &mut Said) {
    s.faces_back = true;
    let shapes = shapes_of(root);
    for b in v["humanoid"]["humanBones"].as_array().into_iter().flatten() {
        if let Some(k) = b["bone"].as_str() {
            bone(root, s, k, index(&b["node"]));
        }
    }
    for g in v["blendShapeMaster"]["blendShapeGroups"]
        .as_array()
        .into_iter()
        .flatten()
    {
        let preset = g["presetName"].as_str().unwrap_or("").to_lowercase();
        let k = match OLD_FACES.iter().find(|(o, _)| *o == preset) {
            Some((_, n)) => n.to_string(),
            None => match g["name"].as_str().and_then(word) {
                Some(n) => n,
                None => continue,
            },
        };
        if s.exprs.len() >= limits::EXPRESSIONS {
            break;
        }
        let mut x = Expr {
            binary: g["isBinary"].as_bool().unwrap_or(false),
            ..Default::default()
        };
        for b in g["binds"]
            .as_array()
            .into_iter()
            .flatten()
            .take(limits::BINDS)
        {
            let (Some(mesh), Some(i), Some(w)) = (
                index(&b["mesh"]),
                index(&b["index"]),
                real(&b["weight"], 100.0),
            ) else {
                continue;
            };
            if shapes.get(mesh).is_some_and(|n| i < *n) {
                x.bind(mesh, i, w / 100.0);
            }
        }
        s.exprs.entry(k).or_insert(x);
    }
    s.look_at = match v["firstPerson"]["lookAtTypeName"].as_str() {
        Some("Bone") => LookAt::Bone,
        Some("BlendShape") => LookAt::Expression,
        _ => LookAt::None,
    };
    let m = &v["meta"];
    s.name = clean(m["title"].as_str().unwrap_or(""), limits::NAME);
    s.credit = credit(&s.name, m["author"].as_str().unwrap_or(""), "");
}

fn by_name(root: &Root, s: &mut Said) {
    for (i, n) in root.nodes.iter().enumerate() {
        let Some(name) = n.name.as_deref() else {
            continue;
        };
        if let Some((_, k)) = UNITY.iter().find(|(u, k)| name == *u || name == *k) {
            s.human.entry(k.to_string()).or_insert(i);
            continue;
        }
        for side in ["left", "right"] {
            for f in ["Thumb", "Index", "Middle", "Ring", "Little"] {
                for p in ["Metacarpal", "Proximal", "Intermediate", "Distal"] {
                    let len = side.len() + f.len() + p.len();
                    let same = name.len() == len
                        && name.is_char_boundary(side.len())
                        && name.is_char_boundary(side.len() + f.len())
                        && name[..side.len()].eq_ignore_ascii_case(side)
                        && name[side.len()..side.len() + f.len()].eq_ignore_ascii_case(f)
                        && name[side.len() + f.len()..].eq_ignore_ascii_case(p);
                    if same {
                        s.human.entry(format!("{side}{f}{p}")).or_insert(i);
                    }
                }
            }
        }
    }
    s.name = clean(
        root.scenes
            .first()
            .and_then(|x| x.name.as_deref())
            .filter(|n| !n.eq_ignore_ascii_case("scene"))
            .unwrap_or(""),
        limits::NAME,
    );
}

fn credit(name: &str, author: &str, rest: &str) -> String {
    let mut c = match (name.is_empty(), author.trim().is_empty()) {
        (true, true) => String::new(),
        (false, true) => name.to_string(),
        (true, false) => format!("by {author}"),
        (false, false) => format!("{name} by {author}"),
    };
    if !rest.trim().is_empty() {
        c = format!("{c} {rest}");
    }
    clean(&c, limits::CREDIT)
}

/// our own files' description of themselves
pub fn sets(root: &Root) -> Option<Sets> {
    let v = root.extensions.as_ref()?.others.get("LCO_avatar")?;
    let mut s = Sets::default();
    for p in v["default"]
        .as_str()
        .unwrap_or("")
        .split(',')
        .take(limits::SETS)
    {
        if let Some(p) = word(p.trim()) {
            s.default.push(p);
        }
    }
    for (k, p) in v["parts"]
        .as_object()
        .into_iter()
        .flatten()
        .take(limits::SETS)
    {
        let Some(k) = word(k) else { continue };
        let words = |what: &str| -> Vec<String> {
            let list = p[what].as_array().into_iter().flatten();
            list.take(limits::SETS)
                .filter_map(|h| h.as_str().and_then(word))
                .collect()
        };
        let not = words("not");
        if !not.is_empty() {
            s.not.insert(k.clone(), not);
        }
        if let Some(h) = hold(&p["hold"]) {
            s.holds.insert(k.clone(), h);
        }
        s.parts.insert(k, words("hides"));
    }
    for (k, c) in v["colors"]
        .as_object()
        .into_iter()
        .flatten()
        .take(limits::SETS)
    {
        if let (Some(k), Some(r), Some(g), Some(b)) = (
            word(k),
            real(&c[0], 0.0),
            real(&c[1], 0.0),
            real(&c[2], 0.0),
        ) {
            s.colors
                .insert(k, [r.clamp(0.0, 1.0), g.clamp(0.0, 1.0), b.clamp(0.0, 1.0)]);
        }
    }
    let metres = |k: &str| {
        v[k].as_f64()
            .map(|x| x as f32)
            .filter(|x| (0.05..=100.0).contains(x))
    };
    s.height = metres("height");
    s.body = metres("body_height");
    for (k, list) in v["springs"]
        .as_object()
        .into_iter()
        .flatten()
        .take(limits::SETS)
    {
        let Some(k) = word(k) else { continue };
        let all = list.as_array().into_iter().flatten();
        let n = all
            .take(limits::SPRINGS)
            .filter_map(index)
            .filter(|n| *n < limits::SPRINGS)
            .collect();
        s.springs.insert(k, n);
    }
    Some(s)
}

/// How a thing in the hand is held: the turns of bones as number, x, y, z, w, and x, y, z, w once
/// more for the raised arm where that is another turn.
fn hold(v: &Value) -> Option<Hold> {
    let share = |v: &Value| {
        let or = [1.0, 1.0, 1.0, 0.0];
        std::array::from_fn(|i| between(&v[i], or[i], 0.0, 1.0))
    };
    let turn = |t: &Value, from: usize| {
        let x = |i: usize| real(&t[from + i], 0.0);
        let q = Quat::from_xyzw(x(0)?, x(1)?, x(2)?, x(3)?);
        let ok = q.is_finite() && q.length_squared() > 0.5;
        ok.then(|| q.normalize())
    };
    let turns = |k: &str| -> Vec<Turn> {
        let list = v[k].as_array().into_iter().flatten();
        list.take(limits::NODES)
            .filter_map(|t| {
                let q = turn(t, 1)?;
                Some((index(&t[0])?, q, turn(t, 5).unwrap_or(q)))
            })
            .collect()
    };
    let clips = v["clips"].as_object().into_iter().flatten();
    Some(Hold {
        bone: index(&v["bone"])?,
        arm: turns("arm"),
        other: turns("other"),
        grip: turns("grip"),
        feet: word(v["feet"].as_str().unwrap_or("")).unwrap_or_default(),
        usual: share(&v["usual"]),
        clips: clips
            .take(limits::SETS)
            .filter_map(|(k, s)| Some((word(k)?, share(s))))
            .collect(),
    })
}

// ---- swinging bones

/// a list of three numbers, all finite
fn vec3(v: &Value, d: Vec3) -> Option<Vec3> {
    if v.is_null() {
        return Some(d);
    }
    let x = |i: usize| real(&v[i], 0.0);
    Some(Vec3::new(x(0)?, x(1)?, x(2)?))
}

/// a number that is finite, and put between two others
fn between(v: &Value, d: f32, lo: f32, hi: f32) -> f32 {
    real(v, d).unwrap_or(d).clamp(lo, hi)
}

fn collider(v: &Value, nodes: usize) -> Option<Collider> {
    let node = index(&v["node"]).filter(|n| *n < nodes)?;
    let (shape, s) = match (v["shape"].get("sphere"), v["shape"].get("capsule")) {
        (Some(s), _) => (Shape::Sphere, s),
        (None, Some(s)) => (Shape::Capsule, s),
        _ => return None,
    };
    let far = Vec3::splat(10.0);
    let offset = vec3(&s["offset"], Vec3::ZERO)?.clamp(-far, far);
    let tail = match shape {
        Shape::Sphere => offset,
        Shape::Capsule => vec3(&s["tail"], Vec3::ZERO)?.clamp(-far, far),
    };
    Some(Collider {
        node,
        shape,
        offset,
        tail,
        radius: between(&s["radius"], 0.0, 0.0, 2.0),
    })
}

/// One chain. A joint that is not a child of the one before it, or that is in `used`, ends it:
/// what is left is used when it has two joints. VRM 1.0 lets a chain skip bones; none of the files
/// that were looked at do, and the step turns each bone to its child.
fn chain(
    s: &Value,
    nodes: &[Node],
    used: &mut std::collections::HashSet<usize>,
    room: usize,
) -> Option<Spring> {
    let mut joints: Vec<SpringJoint> = vec![];
    for j in s["joints"]
        .as_array()?
        .iter()
        .take(limits::SPRING_JOINTS.min(room))
    {
        let Some(node) = index(&j["node"]).filter(|n| *n < nodes.len()) else {
            break;
        };
        let fits = match joints.last() {
            Some(before) => nodes[node].parent == before.node,
            None => true,
        };
        if !fits || used.contains(&node) {
            break;
        }
        let down = Vec3::NEG_Y;
        let dir = vec3(&j["gravityDir"], down).unwrap_or(down);
        used.insert(node);
        joints.push(SpringJoint {
            node,
            radius: between(&j["hitRadius"], 0.0, 0.0, 1.0),
            stiffness: between(&j["stiffness"], 1.0, 0.0, 20.0),
            gravity: between(&j["gravityPower"], 0.0, 0.0, 20.0),
            dir: if dir.length_squared() > 1e-8 {
                dir.normalize()
            } else {
                down
            },
            drag: between(&j["dragForce"], 0.5, 0.0, 1.0),
        });
    }
    if joints.len() < 2 {
        for j in &joints {
            used.remove(&j.node);
        }
        return None;
    }
    Some(Spring {
        name: clean(s["name"].as_str().unwrap_or(""), limits::NAME),
        joints,
        colliders: vec![],
    })
}

/// VRMC_springBone 1.0: chains, shapes and the lists that say which chain keeps out of which shapes.
/// VRM 0.x's `secondaryAnimation` is not read (it hangs whole trees on a bone and makes up a tail
/// for the leaves): such a file's hair stays as its pose has it. A chain's `center` is not used
/// either: our figures turn in place and the chains lag behind that, as they should. Nor is
/// `VRMC_springBone_extended_collider` (a collider that holds the chain inside a shape, or a plane):
/// a file that needs it moves a little differently than in other apps. A bone belongs to one chain:
/// a second one that wants it ends there. Only in our own files may a chain come again with all of
/// its bones the same and other values (the skirt's and the dress's: never worn together, and only
/// what is worn is stepped). Whatever is wrong in the file is left out; nothing in it can make this
/// panic or grow without a bound.
pub fn springs(root: &Root, nodes: &[Node]) -> SpringBones {
    let mut out = SpringBones::default();
    let others = root.extensions.as_ref().map(|e| &e.others);
    let Some(v) = others.and_then(|e| e.get("VRMC_springBone")) else {
        return out;
    };
    let ours = others.is_some_and(|e| e.contains_key("LCO_avatar"));
    // the numbers that the file gives its shapes, and what they are here once the broken ones are gone
    let mut at: Vec<Option<usize>> = vec![];
    for c in v["colliders"]
        .as_array()
        .into_iter()
        .flatten()
        .take(limits::COLLIDERS)
    {
        at.push(collider(c, nodes.len()).map(|c| {
            out.colliders.push(c);
            out.colliders.len() - 1
        }));
    }
    let groups: Vec<Vec<usize>> = v["colliderGroups"]
        .as_array()
        .into_iter()
        .flatten()
        .take(limits::COLLIDER_GROUPS)
        .map(|g| {
            let list = g["colliders"].as_array().into_iter().flatten();
            let list = list.take(limits::GROUP_COLLIDERS);
            list.filter_map(index)
                .filter_map(|c| at.get(c).copied().flatten())
                .collect()
        })
        .collect();
    let (mut used, mut total, mut tests) = (std::collections::HashSet::new(), 0, 0);
    for s in v["springs"]
        .as_array()
        .into_iter()
        .flatten()
        .take(limits::SPRINGS)
    {
        // the very bones of a chain that is there already: see above
        let bones = || s["joints"].as_array().into_iter().flatten();
        let again = ours
            && out.springs.iter().any(|o: &Spring| {
                let there = o.joints.iter().map(|j| Some(j.node));
                !o.joints.is_empty() && bones().map(|j| index(&j["node"])).eq(there)
            });
        let mut alone = std::collections::HashSet::new();
        let used = if again { &mut alone } else { &mut used };
        // a chain that is left out keeps its number, as an empty one: our own files name them by it
        let Some(mut sp) = chain(s, nodes, used, limits::SPRING_TOTAL - total) else {
            out.springs.push(Spring::default());
            continue;
        };
        let wanted = s["colliderGroups"].as_array().into_iter().flatten();
        for g in wanted.take(limits::SPRING_GROUPS).filter_map(index) {
            for &c in groups.get(g).into_iter().flatten() {
                if sp.colliders.len() < limits::SPRING_COLLIDERS && !sp.colliders.contains(&c) {
                    sp.colliders.push(c);
                }
            }
        }
        let cost = (sp.joints.len() - 1) * sp.colliders.len().max(1);
        if tests + cost > limits::SPRING_TESTS {
            for j in &sp.joints {
                used.remove(&j.node);
            }
            out.springs.push(Spring::default());
            continue;
        }
        total += sp.joints.len();
        tests += cost;
        out.springs.push(sp);
    }
    out
}
