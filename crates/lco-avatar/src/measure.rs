//! How tall a figure is and where it stands; and, for the tests, what its proportions are.
use crate::cover::{bounds, rest_palette};
use crate::figure::Dress;
use crate::model::*;
use crate::pose::{Pose, Rig, Skinned, sample, skin_cpu};
use crate::refused::Refused;
use glam::{Mat4, Vec3};

/// The usual hair stands this far over the head (share of the body's height; measured on the
/// built-in figure, `hair_share`). A figure is measured without its hair, so that a tall hairdo
/// does not make the rest of it small, and this share is put on top.
pub const HAIR: f32 = 0.024;

/// what is hair: the part or its material says so
pub fn is_hair(m: &Model, p: &Part) -> bool {
    let says = |s: &str| s.to_lowercase().contains("hair");
    says(&p.name) || says(&m.mats[p.mat].name) || m.mats[p.mat].kind == "hair"
}

/// Puts the figure on its feet: fills `root`, `height` and `body`.
pub fn stand(m: &mut Model) -> Result<(), Refused> {
    let pal = rest_palette(m);
    let (lo, hi) = bounds(m, &pal, |_| true).ok_or(Refused::Numbers)?;
    if m.sets.is_some() {
        // our own files stand where they are drawn. `height` in them is that of the tallest hairdo
        // in the file, so it is not used.
        let skin = bounds(m, &pal, |p| p.name.starts_with("skin:")).unwrap_or((lo, hi));
        m.body = m.sets.as_ref().and_then(|s| s.body).unwrap_or(skin.1.y);
        m.height = m.body * (1.0 + HAIR);
        m.root = Mat4::IDENTITY;
        if !(m.body > 0.05 && m.body.is_finite()) {
            return Err(Refused::Numbers);
        }
        return Ok(());
    }
    let bare = bounds(m, &pal, |p| !is_hair(m, p)).unwrap_or((lo, hi));
    let mut tall = bare.1.y - lo.y;
    if tall < (hi.y - lo.y) * 0.5 {
        // "hair" in the name of everything, or a file that is mostly hair
        tall = hi.y - lo.y;
    }
    if !(tall > 1e-6 && tall.is_finite()) {
        return Err(Refused::Numbers);
    }
    // a figure in centimetres, or one of a giant: the light and the floor are made for people
    let unit = if (0.5..=4.0).contains(&tall) {
        1.0
    } else {
        1.7 / tall
    };
    let mid = match m.human.get("hips") {
        Some(&h) => {
            let mut rig = Rig::new(m);
            rig.palette(m, &Pose::rest(m), Mat4::IDENTITY, 1.0);
            rig.world[h].w_axis.truncate()
        }
        None => (lo + hi) * 0.5,
    };
    let turn = if m.faces_back {
        std::f32::consts::PI
    } else {
        0.0
    };
    m.root = Mat4::from_rotation_y(turn)
        * Mat4::from_scale(Vec3::splat(unit))
        * Mat4::from_translation(Vec3::new(-mid.x, -lo.y, -mid.z));
    if !m.root.is_finite() {
        return Err(Refused::Numbers);
    }
    m.body = tall * unit;
    m.height = m.body * (1.0 + HAIR);
    Ok(())
}

/// Shares of the height (with hair) of a dressed, standing figure, measured from the top as a
/// picture of it is.
#[derive(Clone, Copy, Debug)]
pub struct Proportions {
    pub height: f32,
    pub crotch: f32,
    pub fingertips: f32,
    pub head: f32,
    pub head_width: f32,
}

/// Measured on the shape itself: the lowest place between the legs, the lowest place of the hands,
/// chin to crown.
pub fn proportions(m: &Model, d: &Dress, clip: &str) -> Option<Proportions> {
    let mut rig = Rig::new(m);
    let mut p = Pose::rest(m);
    if let Some(c) = m.clip(clip) {
        sample(&m.clips[c], 0.0, &mut p);
    }
    rig.palette(m, &p, m.root, 1.0);
    let mut sk: Skinned = vec![];
    skin_cpu(m, &rig.pal, &[], &d.hidden, &mut sk);
    let (mut lo, mut hi) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
    for v in sk.iter().flatten() {
        lo = lo.min(v.0);
        hi = hi.max(v.0);
    }
    let h = hi.y - lo.y;
    let hips = rig.at(m, "hips")?;
    // between the legs: the lowest place above the knees where a surface crosses the middle plane of
    // the hips (a foot can stand in that plane)
    let knees = ["leftLowerLeg", "rightLowerLeg"]
        .iter()
        .filter_map(|b| rig.at(m, b))
        .fold(f32::NEG_INFINITY, |y, p| y.max(p.y));
    let mut crotch = f32::INFINITY;
    for (part, v) in m.parts.iter().zip(&sk) {
        for t in part.idx.as_chunks::<3>().0.iter().filter(|_| !v.is_empty()) {
            let q = [0, 1, 2].map(|k| v[t[k] as usize].0);
            for (a, b) in [(q[0], q[1]), (q[1], q[2]), (q[2], q[0])] {
                let (x, y) = (a.x - hips.x, b.x - hips.x);
                if x <= 0.0 && y > 0.0 || y <= 0.0 && x > 0.0 {
                    let at = a.y + (b.y - a.y) * (x / (x - y));
                    if at > knees {
                        crotch = crotch.min(at);
                    }
                }
            }
        }
    }
    let of = |name: &str| -> Option<(Vec3, Vec3)> {
        let mut b = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        for (part, v) in m.parts.iter().zip(&sk).filter(|(p, _)| p.name == name) {
            let _ = part;
            for x in v {
                b = (b.0.min(x.0), b.1.max(x.0));
            }
        }
        b.0.is_finite().then_some(b)
    };
    let hands = of("skin:hands")?;
    let head = of("skin:head")?;
    // the chin: the lowest place of the head's front (the neck, which belongs to the same part,
    // stands further back)
    let neck = rig.at(m, "head")?.y;
    let skull = |v: &&(Vec3, Vec3)| v.0.y > neck + 0.02 * h;
    let heads = || {
        m.parts
            .iter()
            .zip(&sk)
            .filter(|(p, _)| p.name == "skin:head")
            .flat_map(|(_, v)| v.iter())
    };
    let (z0, z1) = heads()
        .filter(skull)
        .fold((f32::INFINITY, f32::NEG_INFINITY), |b, v| {
            (b.0.min(v.0.z), b.1.max(v.0.z))
        });
    let chin = heads()
        .filter(|v| v.0.z > z0 + 0.75 * (z1 - z0))
        .map(|v| v.0.y)
        .fold(f32::INFINITY, f32::min);
    let top = |y: f32| (hi.y - y) / h;
    Some(Proportions {
        height: h,
        crotch: top(crotch),
        fingertips: top(hands.0.y),
        head: top(chin),
        head_width: (head.1.x - head.0.x) / h,
    })
}

/// How far the usual hair stands over the head of one of our own figures: what `HAIR` should be.
/// Test and bench support.
pub fn hair_share(m: &Model, d: &Dress) -> f32 {
    let pal = rest_palette(m);
    let worn = |p: &Part| {
        m.parts
            .iter()
            .position(|q| std::ptr::eq(p, q))
            .is_some_and(|k| !d.hidden[k])
    };
    match bounds(m, &pal, worn) {
        Some((_, hi)) => hi.y / m.body - 1.0,
        None => HAIR,
    }
}
