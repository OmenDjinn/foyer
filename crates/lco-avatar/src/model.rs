//! A figure in plain arrays: what the importer makes and everything else reads.
use glam::{Mat4, Quat, Vec2, Vec3, Vec4};
use std::collections::BTreeMap;
use std::sync::Arc;

pub const NONE: usize = usize::MAX;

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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Alpha {
    Opaque,
    Mask,
    Blend,
}

/// shade of an MToon material
#[derive(Clone, Copy, Debug)]
pub struct Toon {
    pub shade: Vec3,
    pub shift: f32,
    pub toony: f32,
}

#[derive(Clone, Debug)]
pub struct Material {
    pub name: String,
    /// linear
    pub color: Vec4,
    /// index into `Model::images`
    pub tex: Option<usize>,
    pub uv_off: Vec2,
    pub uv_scale: Vec2,
    pub alpha: Alpha,
    pub cutoff: f32,
    pub double: bool,
    pub unlit: bool,
    pub toon: Option<Toon>,
    /// what the colour belongs to ("skin", "hair", "top" ...); our own files say it in the
    /// material's extras
    pub slot: String,
    /// "skin" | "hair" | "cloth" | "shoe" | "face" | "": picks gloss and wrap
    pub kind: String,
    /// COLOR_0.r is baked shade and not a colour
    pub ao: bool,
}

impl Default for Material {
    fn default() -> Material {
        Material {
            name: String::new(),
            color: Vec4::new(0.8, 0.8, 0.8, 1.0),
            tex: None,
            uv_off: Vec2::ZERO,
            uv_scale: Vec2::ONE,
            alpha: Alpha::Opaque,
            cutoff: 0.5,
            double: false,
            unlit: false,
            toon: None,
            slot: String::new(),
            kind: String::new(),
            ao: false,
        }
    }
}

/// One draw call.
pub struct Part {
    /// the mesh's name: "kind:item" or "kind:item/piece" in our own files
    pub name: String,
    pub verts: Vec<Vert>,
    pub idx: Vec<u32>,
    pub mat: usize,
    /// shapes a face can take, places only, by their number in the file; only those that some
    /// expression uses
    pub shapes: Vec<(usize, Vec<[f32; 3]>)>,
    pub mesh: usize,
}

pub struct Node {
    pub name: String,
    pub parent: usize,
    pub t: Vec3,
    pub r: Quat,
    pub s: Vec3,
}

pub enum Track {
    T(Vec<Vec3>),
    R(Vec<Quat>),
    S(Vec<Vec3>),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Step,
    Linear,
    Cubic,
}

pub struct Channel {
    pub node: usize,
    pub times: Arc<[f32]>,
    pub track: Track,
    pub mode: Mode,
}

/// What a file says of a clip in words of our own (its extras).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Says {
    /// a figure can stand in it: nobody plays it as a move
    pub stand: bool,
    /// it goes round, for as long as somebody asks for it
    pub loops: bool,
    /// nobody plays it by himself: it answers something
    pub asked: bool,
    /// the feet it begins and ends on; a figure plays the clips of those it stands on
    pub feet: String,
    /// it goes over the ground: to the viewer's right (1), to his left (-1), or to where the figure
    /// looks (0); none: it stays in its place
    pub goes: Option<i8>,
    /// it runs (more than 2 m/s) and does not walk
    pub fast: bool,
    /// no floor is under it
    pub hangs: bool,
    /// the loop that it leads into, and the one that it comes out of
    pub then: Option<Link>,
    pub needs: Option<Link>,
}

/// The loop at one end of a clip: there is no fade between the two.
#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    pub clip: String,
    /// the time in it
    pub at: f32,
    /// degrees the figure is turned by while the loop runs (the clip has that turn in its bones)
    pub turn: f32,
}

/// Something a face does in the course of a clip.
#[derive(Clone, Debug, PartialEq)]
pub struct Act {
    /// seconds: begin and end
    pub from: f32,
    pub to: f32,
    pub face: String,
}

pub struct Clip {
    pub name: String,
    pub len: f32,
    pub says: Says,
    /// at most 64
    pub acts: Vec<Act>,
    pub channels: Vec<Channel>,
}

/// A face: what it changes. Every index in it has been checked against the model.
#[derive(Default, Clone, Debug)]
pub struct Expr {
    pub binary: bool,
    /// mesh, shape, weight
    pub shapes: Vec<(usize, usize, f32)>,
    /// material, offset, scale
    pub uv: Vec<(usize, Vec2, Vec2)>,
}

pub struct Picture {
    pub w: u32,
    pub h: u32,
    pub px: Vec<u8>,
}

/// What our own files say about themselves (extension LCO_avatar).
#[derive(Default, Clone, Debug)]
pub struct Sets {
    /// parts that are on when nothing was chosen
    pub default: Vec<String>,
    /// part -> meshes that it hides
    pub parts: BTreeMap<String, Vec<String>>,
    /// part -> clips that do not go with it
    pub not: BTreeMap<String, Vec<String>>,
    /// slot -> linear colour
    pub colors: BTreeMap<String, [f32; 3]>,
    /// from the soles to the top of the usual hair
    pub height: Option<f32>,
    /// from the soles to the top of the head, without hair
    pub body: Option<f32>,
    /// part -> the chains of swinging bones (their numbers in `Model::springs`) that move only
    /// while it is worn
    pub springs: BTreeMap<String, Vec<usize>>,
    /// part -> how it is held, for a thing in the hand
    pub holds: BTreeMap<String, crate::hold::Hold>,
}

/// One bone of a chain that swings, and how. The settings are those of the piece of chain that
/// hangs from this bone to the next one (the last joint of a chain only says where the chain ends).
#[derive(Clone, Debug, PartialEq)]
pub struct SpringJoint {
    pub node: usize,
    /// metres: how far from the point at the end of the piece things are pushed away
    pub radius: f32,
    /// per second: how hard it is pulled back to where the pose has it
    pub stiffness: f32,
    /// per second: how hard it is pulled to `dir`
    pub gravity: f32,
    /// a unit vector
    pub dir: Vec3,
    /// 0 to 1: how much of its speed it loses in a step
    pub drag: f32,
}

/// A chain of bones that hang from each other, each of them in the one before it. One without
/// joints is a place kept for a chain that the file had and that could not be used.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spring {
    pub name: String,
    pub joints: Vec<SpringJoint>,
    /// numbers in `SpringBones::colliders`
    pub colliders: Vec<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Sphere,
    /// from `offset` to `tail`
    Capsule,
}

/// A ball or a capsule on a bone that the chains do not go into.
#[derive(Clone, Debug, PartialEq)]
pub struct Collider {
    pub node: usize,
    pub shape: Shape,
    pub offset: Vec3,
    pub tail: Vec3,
    pub radius: f32,
}

/// What a file says of its swinging bones (VRMC_springBone 1.0).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpringBones {
    pub springs: Vec<Spring>,
    pub colliders: Vec<Collider>,
}

/// How a file lets the figure's eyes look: by turning bones, or by expressions (look left, right,
/// up, down); our own files move the iris in the face picture, and say nothing of it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LookAt {
    #[default]
    None,
    Bone,
    Expression,
}

pub struct Model {
    pub nodes: Vec<Node>,
    /// parents before children
    pub order: Vec<usize>,
    /// one entry per joint that some vertex uses: node and inverse bind
    pub palette: Vec<(usize, Mat4)>,
    pub parts: Vec<Part>,
    pub mats: Vec<Material>,
    pub images: Vec<Picture>,
    pub clips: Vec<Clip>,
    /// VRM's names of bones -> node
    pub human: BTreeMap<String, usize>,
    pub exprs: BTreeMap<String, Expr>,
    pub name: String,
    pub credit: String,
    pub faces_back: bool,
    /// how the file says its eyes follow a look
    pub look_at: LookAt,
    /// hair, skirts and the like that swing
    pub springs: SpringBones,
    /// only in our own files
    pub sets: Option<Sets>,
    /// one per part, only in the built-in figure: where the pieces of its clothes lie (`cloth::mark`)
    pub cuts: Vec<crate::cloth::Cut>,
    /// puts the figure on its feet in the origin, facing the viewer, about 1.7 m tall
    pub root: Mat4,
    /// what the camera measures by: soles to the top of the usual hair, after `root`
    pub height: f32,
    /// soles to the top of the head without hair, after `root`
    pub body: f32,
}

impl Model {
    pub fn tris(&self) -> usize {
        self.parts.iter().map(|p| p.idx.len() / 3).sum()
    }
    pub fn verts(&self) -> usize {
        self.parts.iter().map(|p| p.verts.len()).sum()
    }
    pub fn clip(&self, name: &str) -> Option<usize> {
        self.clips.iter().position(|c| c.name == name)
    }
    pub fn humanoid(&self) -> bool {
        [
            "hips",
            "spine",
            "head",
            "leftUpperArm",
            "rightUpperArm",
            "leftUpperLeg",
            "rightUpperLeg",
        ]
        .iter()
        .all(|b| self.human.contains_key(*b))
    }
    /// bytes it holds, roughly: what the host's budget counts
    pub fn bytes(&self) -> usize {
        let parts: usize = self
            .parts
            .iter()
            .map(|p| {
                p.verts.len() * size_of::<Vert>()
                    + p.idx.len() * 4
                    + p.shapes.iter().map(|s| 48 + s.1.len() * 12).sum::<usize>()
            })
            .sum();
        // a picture with its smaller copies is a third larger
        let pics: usize = self.images.iter().map(|i| i.px.len() / 3 * 4).sum();
        let keys: usize = self
            .clips
            .iter()
            .flat_map(|c| &c.channels)
            .map(|c| {
                c.times.len() * 4
                    + match &c.track {
                        Track::T(v) | Track::S(v) => v.len() * 12,
                        Track::R(v) => v.len() * 16,
                    }
            })
            .sum();
        parts + pics + keys + self.nodes.len() * 128 + self.palette.len() * 80
    }
}
