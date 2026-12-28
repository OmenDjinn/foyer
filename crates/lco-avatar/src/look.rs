//! Camera, light, floor shadow and materials as numbers: what the card and the CPU path draw with.
//! Nothing here knows either of them.
use crate::face::Face;
use crate::figure::Dress;
use crate::model::*;
use crate::pose::Rig;
use glam::{Mat4, Vec2, Vec3, Vec4};

pub fn dec(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}
pub fn enc(c: f32) -> f32 {
    if c <= 0.0031308 {
        c.max(0.0) * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}
pub fn enc8(c: f32) -> u8 {
    (enc(c.clamp(0.0, 1.0)) * 255.0 + 0.5) as u8
}
/// "#rrggbb" to linear
pub fn hex(s: &str) -> Option<[f32; 3]> {
    let s = s.strip_prefix('#')?;
    if s.len() != 6 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let v = u32::from_str_radix(s, 16).ok()?;
    Some([16, 8, 0].map(|b| dec(((v >> b) & 255) as f32 / 255.0)))
}

/// The outline's colour: the built-in figure in one dark tone while nobody has chosen a figure yet
/// (measured at twelve places of the footage).
pub const OUTLINE: &str = "#061a22";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum View {
    /// the whole figure, 0.44 as wide as tall
    Body,
    /// head and shoulders, square, no floor
    Head,
    /// the whole figure from behind
    Back,
    /// the whole figure in the air: without a shadow on the floor and without a mirror image
    Air,
    /// the same in a square picture, wide enough for arms held out to the sides
    Wide,
}

impl View {
    /// an unknown word is the whole figure
    pub fn parse(s: &str) -> View {
        match s {
            "head" => View::Head,
            "back" => View::Back,
            "air" => View::Air,
            "wide" => View::Wide,
            _ => View::Body,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            View::Body => "body",
            View::Head => "head",
            View::Back => "back",
            View::Air => "air",
            View::Wide => "wide",
        }
    }
}

/// `[avatar]` of a theme's theme.toml: where the figure stands in its picture and what the floor
/// shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stage {
    /// height of the figure (with the usual hair) as a share of the picture's height
    pub fill: f32,
    /// the soles above the picture's lower edge, as a share of its height
    pub feet: f32,
    /// degrees from the picture's top to its bottom
    pub fov: f32,
    /// the camera's height over the floor, as a share of the figure's height
    pub eye: f32,
    /// width of the picture as a share of its height
    pub aspect: f32,
    /// strength of the mirror image at the soles, 0 = none
    pub mirror: f32,
    /// how far up the figure the mirror image reaches, as a share of its height
    pub mirror_length: f32,
    /// darkness of the floor shadow
    pub shadow: f32,
    /// pictures a second: 60 or 30
    pub fps: u32,
}

impl Default for Stage {
    fn default() -> Stage {
        Stage {
            fill: 0.68,
            feet: 0.21,
            fov: 24.0,
            eye: 0.63,
            aspect: 0.44,
            mirror: 0.19,
            mirror_length: 0.15,
            shadow: 0.45,
            fps: 60,
        }
    }
}

impl Stage {
    /// The same with every number inside what can be drawn; what is not a number becomes the
    /// default.
    pub fn sane(self) -> Stage {
        let d = Stage::default();
        let k = |x: f32, d: f32, a: f32, b: f32| if x.is_finite() { x.clamp(a, b) } else { d };
        Stage {
            fill: k(self.fill, d.fill, 0.1, 1.0),
            feet: k(self.feet, d.feet, 0.0, 0.8),
            fov: k(self.fov, d.fov, 5.0, 70.0),
            eye: k(self.eye, d.eye, 0.0, 1.5),
            aspect: k(self.aspect, d.aspect, 0.2, 2.0),
            mirror: k(self.mirror, d.mirror, 0.0, 1.0),
            mirror_length: k(self.mirror_length, d.mirror_length, 0.02, 1.0),
            shadow: k(self.shadow, d.shadow, 0.0, 1.0),
            fps: if self.fps <= 30 { 30 } else { 60 },
        }
    }
    /// the same with only so much of the floor (0 to 1): its shadow and the mirror image in it
    pub fn floor(self, k: f32) -> Stage {
        Stage {
            mirror: self.mirror * k,
            shadow: self.shadow * k,
            ..self
        }
    }
    /// pixels of a picture of this height
    pub fn size(&self, view: View, height: u32) -> (u32, u32) {
        match view {
            View::Head | View::Wide => (height, height),
            _ => (
                ((height as f32 * self.aspect).round() as u32).max(16),
                height,
            ),
        }
    }
}

#[derive(Clone)]
pub struct Light {
    pub key_dir: Vec3,
    pub key: Vec3,
    pub fill_dir: Vec3,
    pub fill: Vec3,
    pub sky: Vec3,
    pub ground: Vec3,
    /// two lights from behind that make the bright edges: a broad one on the right and a narrower,
    /// weaker one on the left
    pub rim: Vec3,
    /// how soft their inner border is (the cosine at which a light has its full strength)
    pub rim_soft: f32,
    pub rim_dir: Vec3,
    pub rim_left: Vec3,
    /// strength of the left one against the right one
    pub rim_back: f32,
    /// strength of the figure's shadow on itself
    pub shadow: f32,
}

impl Default for Light {
    fn default() -> Light {
        Light {
            key_dir: Vec3::new(0.40, 0.55, 0.70).normalize(),
            key: Vec3::new(1.00, 0.96, 0.90) * 0.38,
            fill_dir: Vec3::new(-0.85, 0.10, 0.50).normalize(),
            fill: Vec3::new(0.07, 0.08, 0.10),
            sky: Vec3::new(0.42, 0.44, 0.47) * 0.58,
            ground: Vec3::new(0.21, 0.205, 0.20) * 0.50,
            rim: Vec3::new(1.0, 1.0, 0.98) * 1.15,
            rim_soft: 0.9,
            rim_dir: Vec3::new(0.90, 0.22, -0.20).normalize(),
            rim_left: Vec3::new(-0.82, 0.16, -0.55).normalize(),
            rim_back: 0.55,
            shadow: 0.50,
        }
    }
}

/// How much the figures cost: the host sets it next to the gates (`Bridge::set_effects`). `Full` is
/// what the figures always were; `Light` is for cards that are slow: no sway of hair and cloth, a
/// cheaper shadow, fewer samples at the edges, no mirror image, fewer places that move at once.
/// A still and a live figure of the same level look the same.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Effects {
    #[default]
    Full,
    Light,
}

impl Effects {
    /// "full" or "light" (settings.toml's `avatar-effects`); anything else is `Full`
    pub fn parse(s: &str) -> Effects {
        match s.trim().to_ascii_lowercase().as_str() {
            "light" => Effects::Light,
            _ => Effects::Full,
        }
    }
    pub fn word(self) -> &'static str {
        match self {
            Effects::Full => "full",
            Effects::Light => "light",
        }
    }
    /// what the level means, in numbers
    pub fn fx(self) -> Fx {
        match self {
            Effects::Full => Fx::FULL,
            Effects::Light => Fx::LIGHT,
        }
    }
}

/// The numbers behind an `Effects` level: one table that the card and the CPU path both read, so
/// that what is drawn is the same on both.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Fx {
    /// samples per pixel at the edges (the card's multisampling; the CPU path takes as many): 4, or 1 for none (2 is not
    /// allowed by the portable card features Slint hands over)
    pub msaa: u32,
    /// side of the card's shadow map (the CPU path's is half of the full one)
    pub map: u32,
    /// the shadow is tested 2 * taps + 1 times each way
    pub taps: u32,
    /// does the floor show a mirror image
    pub mirror: bool,
    /// do hair, skirts and scarves swing (what hangs free of the body, a cape say, always does)
    pub sway: bool,
    /// most places that move at once
    pub live: usize,
}

impl Fx {
    pub const FULL: Fx = Fx {
        msaa: 4,
        map: 1024,
        taps: 2,
        mirror: true,
        sway: true,
        live: 12,
    };
    pub const LIGHT: Fx = Fx {
        msaa: 1,
        map: 512,
        taps: 1,
        mirror: false,
        sway: false,
        live: 4,
    };
}

impl Default for Fx {
    fn default() -> Fx {
        Fx::FULL
    }
}

/// Everything one picture needs besides the figure itself.
pub struct Shot {
    pub vp: Mat4,
    pub light_vp: Mat4,
    pub eye: Vec3,
    pub light: Light,
    pub mirror: f32,
    /// metres up the figure
    pub mirror_len: f32,
    pub blobs: [[f32; 4]; 6],
    /// the tight dark ring right round each sole, as pairs like `blobs` (left, right)
    pub cores: [[f32; 4]; 4],
    /// the level of effects it is drawn in
    pub fx: Fx,
    /// everything in this one colour (linear), without light and without a face: the outline
    pub flat: Option<[f32; 3]>,
    /// does the picture end softly at the sides and above: what reaches further than it is cut off
    /// without a line (not the head's, whose shoulders end there)
    pub soft: bool,
}

/// Where the figure stands in the picture. The camera is level; the picture is a window cut out of
/// its view (a shifted lens), so `eye` can be the real horizon of the stage.
pub struct Camera {
    pub vp: Mat4,
    pub eye: Vec3,
}

/// The lens for a figure of height `h` in a picture of `pw` x `ph`.
pub fn camera(s: &Stage, view: View, h: f32, pw: u32, ph: u32) -> Camera {
    let asp = ph as f32 / pw as f32;
    let reach = 1.0 / (s.fov.to_radians() * 0.5).tan();
    // (height of the eye, distance, picture heights per metre at the figure, shift of the lens
    // upwards)
    let (eye, dist, k, oy) = match view {
        View::Head => {
            let (mid, span) = (h * HEAD_VIEW.0, h * HEAD_VIEW.1);
            let k = 1.0 / span;
            let eye = mid + 0.02 * h;
            (
                eye,
                (span * 1.6).max(h * 0.5) * reach * 0.5,
                k,
                2.0 * (0.5 + k * (eye - mid)) - 1.0,
            )
        }
        _ => {
            let k = s.fill / h;
            (
                s.eye * h,
                reach * 0.5 / k,
                k,
                2.0 * (s.feet + k * s.eye * h) - 1.0,
            )
        }
    };
    let (zn, zf) = ((dist - 0.8 * dist.min(h)).max(0.05), dist + 1.2 * h);
    let (sx, sy) = (2.0 * k * dist * asp, 2.0 * k * dist);
    let p = Mat4::from_cols(
        Vec4::new(sx, 0.0, 0.0, 0.0),
        Vec4::new(0.0, sy, 0.0, 0.0),
        Vec4::new(0.0, -oy, zf / (zn - zf), -1.0),
        Vec4::new(0.0, 0.0, zn * zf / (zn - zf), 0.0),
    );
    Camera {
        vp: p * Mat4::from_translation(Vec3::new(0.0, -eye, -dist)),
        eye: Vec3::new(0.0, eye, dist),
    }
}

/// middle and span of the head view, in figure heights
pub const HEAD_VIEW: (f32, f32) = (0.845, 0.40);

fn light_vp(l: &Light, h: f32) -> Mat4 {
    let c = Vec3::new(0.0, h * 0.5, 0.0);
    let r = h * 0.62;
    let (n, f) = (0.1, 4.0 * r);
    let z = l.key_dir;
    let x = Vec3::Y.cross(z).normalize();
    let y = z.cross(x);
    let e = c + z * 2.0 * r;
    let view = Mat4::from_cols(
        Vec4::new(x.x, y.x, z.x, 0.0),
        Vec4::new(x.y, y.y, z.y, 0.0),
        Vec4::new(x.z, y.z, z.z, 0.0),
        Vec4::new(-x.dot(e), -y.dot(e), -z.dot(e), 1.0),
    );
    let ortho = Mat4::from_cols(
        Vec4::new(1.0 / r, 0.0, 0.0, 0.0),
        Vec4::new(0.0, 1.0 / r, 0.0, 0.0),
        Vec4::new(0.0, 0.0, 1.0 / (n - f), 0.0),
        Vec4::new(0.0, 0.0, n / (n - f), 1.0),
    );
    ortho * view
}

/// The floor under the figure: one wide soft disc, the same depth all over its middle, and a small
/// darker spot where each sole touches (it follows the foot and fades when the foot is lifted).
/// Pairs of rows: centre x z, half length, half width; then direction x z, strength, and how far
/// out the middle goes (0: a round hill). The disc's numbers are those of the footage for a figure
/// 597 px tall: half width 153 px, flat for 90, 34 to 37 % darker, a little to the right.
fn blobs(m: &Model, rig: &Rig, h: f32, strength: f32) -> ([[f32; 4]; 6], [[f32; 4]; 4]) {
    let off = [0.0, 0.0, 1.0, 1.0];
    let ahead = [1.0, 0.0, 0.0, 0.0];
    let mut b = [off, ahead, off, ahead, off, ahead];
    let mut k = [off, ahead, off, ahead];
    let s = h / 1.7;
    let (mut soles, mut lifted) = (vec![], 1.0f32);
    for (i, side) in ["left", "right"].iter().enumerate() {
        if let Some(f) = rig.at(m, &format!("{side}Foot")) {
            let t = rig
                .at(m, &format!("{side}Toes"))
                .unwrap_or(f + Vec3::new(0.0, 0.0, 0.1 * s));
            let d = Vec2::new(t.x - f.x, t.z - f.z);
            let d = if d.length() > 1e-4 {
                d.normalize()
            } else {
                Vec2::new(0.0, 1.0)
            };
            let lift = ((t.y.min(f.y) - 0.05 * s) / (0.12 * s)).clamp(0.0, 1.0);
            let c = Vec2::new(f.x, f.z) + d * 0.045 * s;
            b[i * 2] = [c.x, c.y, 0.165 * s * (1.0 + lift), 0.095 * s * (1.0 + lift)];
            b[i * 2 + 1] = [d.x, d.y, 0.20 * strength * (1.0 - 0.9 * lift), 0.0];
            // the contact: a tight ring a little bigger than the sole, dark where the shoe is
            // pressed on the floor, gone when the foot has left it
            k[i * 2] = [c.x, c.y, CONTACT_LEN * s, CONTACT_WIDE * s];
            // by how high the lowest point of the sole is above the floor, not by the foot's lift
            let up = contact_fade(sole_height(f.y, t.y, s));
            k[i * 2 + 1] = [d.x, d.y, CONTACT * strength * up, CONTACT_FLAT];
            soles.push(c);
            lifted = lifted.min(lift);
        }
    }
    let c = rig.at(m, "hips").unwrap_or(Vec3::ZERO);
    let c = Vec2::new(c.x, c.z);
    let (feet, lifted) = match soles.len() {
        0 => (c, 0.0),
        n => (soles.iter().sum::<Vec2>() / n as f32, lifted),
    };
    let mid = (c + feet) * 0.5;
    b[4] = [mid.x + 0.012 * s, mid.y, 0.45 * s, 0.58 * s];
    b[5] = [1.0, 0.0, 0.36 * strength * (1.0 - 0.45 * lifted), 0.50];
    if b.iter().chain(&k).flatten().any(|x| !x.is_finite()) {
        (
            [off, ahead, off, ahead, off, ahead],
            [off, ahead, off, ahead],
        )
    } else {
        (b, k)
    }
}

/// Where the foot bone and the toe bone are with the sole flat on the floor, in figure heights of 1.7 m.
/// These are the numbers of the built-in bodies (both share the foot rig); a user file with another
/// foot rig only moves the point where the contact ring fades, it never draws anything wrong.
const REST_FOOT_Y: f32 = 0.0851;
const REST_TOES_Y: f32 = 0.0277;
/// The contact ring is full up to this height of the sole above the floor and gone from the next one
/// on (metres at 1.7 m), smoothly between.
const CONTACT_FULL: f32 = 0.008;
const CONTACT_GONE: f32 = 0.045;

/// How high the lowest point of a sole is above the floor, from the heights of its foot and toe bones.
pub fn sole_height(foot_y: f32, toes_y: f32, s: f32) -> f32 {
    ((foot_y - REST_FOOT_Y * s).min(toes_y - REST_TOES_Y * s) / s).max(0.0)
}

/// How much of the contact ring is left for a sole this high (1 on the floor, 0 in the air).
pub fn contact_fade(height: f32) -> f32 {
    let t = ((CONTACT_GONE - height) / (CONTACT_GONE - CONTACT_FULL)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The contact ring under a sole: half length and half width in figure heights of 1.7 m, how dark
/// at most (against the 0.20 of the soft spot, the disc being 0.36), and how far out its flat middle
/// goes.
const CONTACT_LEN: f32 = 0.150;
const CONTACT_WIDE: f32 = 0.078;
const CONTACT: f32 = 0.50;
const CONTACT_FLAT: f32 = 0.45;

/// The picture's numbers for a figure that has been posed (`rig` holds its bones). The proof's
/// floor was made for a darkness of 0.45.
pub fn shot(s: &Stage, view: View, m: &Model, rig: &Rig, d: &Dress, w: u32, h: u32) -> Shot {
    shot_in(Fx::FULL, s, view, m, rig, d, w, h)
}

/// The same at a level of effects.
#[allow(clippy::too_many_arguments)]
pub fn shot_in(
    fx: Fx,
    s: &Stage,
    view: View,
    m: &Model,
    rig: &Rig,
    d: &Dress,
    w: u32,
    h: u32,
) -> Shot {
    let c = camera(s, view, m.height, w, h);
    let light = Light::default();
    let floor = !matches!(view, View::Head | View::Air | View::Wide);
    let (blobs, cores) = blobs(m, rig, m.height, if floor { s.shadow / 0.45 } else { 0.0 });
    Shot {
        vp: c.vp,
        light_vp: light_vp(&light, m.height),
        eye: c.eye,
        mirror: if floor && fx.mirror { s.mirror } else { 0.0 },
        mirror_len: m.height * s.mirror_length,
        blobs,
        cores,
        fx,
        light,
        flat: if d.outline { hex(OUTLINE) } else { None },
        soft: view != View::Head,
    }
}

/// Floats of one material's uniform: six vectors of four, then the iris cell (shift x, y, 1 where
/// the picture is kept inside its cell) and the eye's highlight (see the last number in `material`), and
/// five vectors for a pattern (`pattern::Numbers`).
pub const PART_FLOATS: usize = 48;
/// where the numbers of the pattern begin
pub const PATTERN: usize = 28;

/// The catch-light of an iris, in its cell of the face picture: how far to the side of the pupil's
/// middle the highlight lies and at which height (shares of the cell), the radius up to which it is
/// full and the one at which it is gone (texels), and its strength.
pub const CATCH: [f32; 5] = [0.0412, 0.398, 1.7, 3.1, 0.85];
/// Where the middle of the pupil is in a cell (x, a share of the cell; measured from the picture).
pub const PUPIL: f32 = 0.4913;
/// How far from there it is in the two cells of a glance: to the picture's right in the look-left
/// one, to its left in the look-right one (measured from the picture).
pub const GLANCE: [f32; 2] = [0.0954, 0.0782];
/// Texels of one cell of the face picture: what the catch-light's radius is counted in.
pub const CELL: [f32; 2] = [128.0, 64.0];
/// The lid pictures carry a light dot of their own (the highlight the eyes had before the
/// catch-light). What is lighter than a lid's lines is taken out of a lid picture: a texel keeps all
/// of itself up to the first luminance (linear) and nothing from the second on. The lines are below
/// 0.019 everywhere, the dot is above 0.06.
pub const LID_LIGHT: [f32; 2] = [0.025, 0.05];

/// How much of a texel of a lid picture stays: 1 for its lines, 0 for its light dot (`LID_LIGHT`).
pub fn lid_kept(rgb: Vec3) -> f32 {
    let l = rgb.dot(Vec3::new(0.3, 0.59, 0.11));
    let t = ((l - LID_LIGHT[0]) / (LID_LIGHT[1] - LID_LIGHT[0])).clamp(0.0, 1.0);
    1.0 - t * t * (3.0 - 2.0 * t)
}

/// Where the middle of an iris's catch-light is in the cell it shows (x, a share of the cell,
/// always above 0; its height is `CATCH[1]`). The key light comes from the viewer's right, so the
/// highlight lies to the right of the pupil in both eyes: the right eye's picture is the left one's,
/// mirrored (`face::iris_mirrored`), so in its cell that is the other side, and a cell that a negative
/// scale turns round turns it once more. In the cells of a glance the pupil is elsewhere and the
/// highlight goes with it; that such a cell is shown is told by the file's own look-left and
/// look-right (which give the mirrored eye the other one's picture). `cell` is the offset of the cell
/// that the material shows.
pub fn catch_x(m: &Model, i: usize, cell: Vec2, scale: Vec2) -> f32 {
    let mirrored = crate::face::iris_mirrored(&m.mats[i].name);
    let shows = |e: &str| {
        m.exprs.get(e).is_some_and(|e| {
            e.uv.iter()
                .any(|u| u.0 == i && (u.1 - cell).abs().max_element() < 1e-4)
        })
    };
    let pupil = match (shows("lookLeft"), shows("lookRight")) {
        (true, false) if mirrored => -GLANCE[1],
        (true, false) => GLANCE[0],
        (false, true) if mirrored => GLANCE[0],
        (false, true) => -GLANCE[1],
        _ => 0.0,
    };
    let side = if mirrored != (scale.x < 0.0) {
        -1.0
    } else {
        1.0
    };
    PUPIL + pupil + side * CATCH[0]
}

/// The cell of a picture that a material shows, as (low, high) corners, when it keeps to one.
pub fn cell(u: &[f32; PART_FLOATS]) -> Option<([f32; 2], [f32; 2])> {
    (u[26] > 0.5).then(|| {
        let (x, y) = (u[4] - u[24], u[5] - u[25]);
        ([x, y], [x + u[6], y + u[7]])
    })
}

/// How the stuff feels: (gloss, power, rim, sheen) of a kind, changed for the garment it is made into.
/// Puffer = shiny nylon; hoodie, beanie, scarf = soft and fuzzy, no shine, a halo of sheen; jeans =
/// dull; jacket = a little glossy; leather shoes (boots, loafers) = a little shiny.
pub fn fabric(kind: &str, item: &str, v: (f32, f32, f32, f32)) -> (f32, f32, f32, f32) {
    let (g, p, r, s) = v;
    match (kind, item) {
        ("cloth", "puffer") => (0.075, 24.0, r, 0.10),
        ("cloth", "hoodie" | "blockhoodie" | "beanie" | "scarf" | "wrap") => (0.0, p, 0.68, 0.42),
        ("cloth", "jeans") => (0.0, p, 0.50, 0.12),
        ("cloth", "jacket" | "paneljacket") => (0.035, 14.0, r, s),
        ("shoe", "boots" | "loafers") => (0.17, 30.0, r, s),
        _ => (g, p, r, s),
    }
}

/// The garment a material belongs to ("tee"): the first part of the figure that shows it; "" when none does.
pub fn item<'a>(m: &'a Model, hidden: &[bool], mat: usize) -> &'a str {
    m.parts
        .iter()
        .enumerate()
        .find(|(k, p)| p.mat == mat && !hidden.get(*k).copied().unwrap_or(false))
        .and_then(|(_, p)| p.name.split_once(':'))
        .map(|(_, n)| n.split('/').next().unwrap_or(n))
        .unwrap_or("")
}

/// The numbers of one material as the shader wants them.
pub fn material(
    m: &Model,
    i: usize,
    face: &Face,
    d: &Dress,
    flat: Option<[f32; 3]>,
) -> [f32; PART_FLOATS] {
    let mt = &m.mats[i];
    let mut c = mt.color;
    if let Some(n) = d.colors.get(i).copied().flatten() {
        c = Vec4::new(n[0], n[1], n[2], c.w);
    }
    // (the offset of the cell that is shown, before anything moves the picture in it)
    let (cell, scale) = face
        .uv
        .get(&i)
        .copied()
        .unwrap_or((d.uv.get(&i).copied().unwrap_or(mt.uv_off), mt.uv_scale));
    let off = cell + d.shift.get(&i).copied().unwrap_or(Vec2::ZERO);
    // the iris of our own figures moves inside its cell (by shares of the cell, not of the whole
    // picture); what it shows outside is cut off
    let eye = crate::face::iris(&mt.name);
    let go = if eye {
        crate::face::iris_offset(&mt.name, face.gaze, scale)
    } else {
        Vec2::ZERO
    };
    let off = off + go;
    //              gloss  power skin rim   sheen glow
    let (g, p, s, r, sh, em) = match mt.kind.as_str() {
        "skin" => (0.05, 16.0, 1.0, 0.62, 0.08, 0.0),
        "hair" => (0.04, 13.0, 0.0, 0.62, 0.30, 0.0),
        "cloth" => (0.012, 10.0, 0.0, 0.60, 0.22, 0.0),
        "shoe" => (0.10, 26.0, 0.0, 0.55, 0.08, 0.0),
        "face" => (0.0, 8.0, 0.0, 0.0, 0.0, 0.10),
        _ => (0.05, 18.0, 0.0, 0.45, 0.0, 0.0),
    };
    // what the material is made of is told by the first part of the figure that shows it
    let item = item(m, &d.hidden, i);
    let (g, p, r, sh) = fabric(mt.kind.as_str(), item, (g, p, r, sh));
    let (shade, shift) = match mt.toon {
        Some(t) => ([t.shade.x, t.shade.y, t.shade.z, t.toony], t.shift),
        None => ([0.0, 0.0, 0.0, -1.0], 0.0),
    };
    let u = [
        c.x,
        c.y,
        c.z,
        c.w,
        off.x,
        off.y,
        scale.x,
        scale.y,
        mt.tex.is_some() as u8 as f32,
        match mt.alpha {
            // nothing is cut off and nothing is see-through, whatever the picture's alpha says
            Alpha::Opaque => 0.0,
            Alpha::Mask => mt.cutoff,
            Alpha::Blend => -1.0,
        },
        mt.unlit as u8 as f32,
        mt.ao as u8 as f32,
        g,
        p,
        s,
        r,
        shade[0],
        shade[1],
        shade[2],
        shade[3],
        sh,
        shift,
        em,
        0.0,
        // where the cell begins is where the offset was before the iris moved; the share of the
        // cell that is kept
        go.x,
        go.y,
        eye as u8 as f32,
        // on an iris: where in its cell the middle of the catch-light is (above 0); -1 on a lid
        // picture (its own light dot is taken out)
        if flat.is_some() {
            0.0
        } else if eye {
            catch_x(m, i, cell, scale)
        } else if mt.name.starts_with("face.eyeL") {
            -1.0
        } else {
            0.0
        },
    ];
    let mut u: [f32; PART_FLOATS] = std::array::from_fn(|k| u.get(k).copied().unwrap_or(0.0));
    // a pattern on the cloth
    if let Some(p) = d.patterns.get(i)
        && flat.is_none()
    {
        u[PATTERN..].copy_from_slice(p);
    }
    if let Some(f) = flat {
        // one tone: no picture but its holes, no light, no baked shade; the face's layers draw
        // nothing
        u[..3].copy_from_slice(&f);
        u[10] = 1.0;
        u[11] = 1.0;
        u[19] = -1.0;
        u[23] = 1.0;
        if mt.alpha == Alpha::Blend && (mt.kind == "face" || m.sets.is_some()) {
            u[3] = 0.0;
        }
    }
    u
}
