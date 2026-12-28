//! The clips of one figure on another one (the rule of VRM Animation): the turn of every bone is
//! taken out of the source's rest pose and put into the target's. Bones the target does not have
//! are left out; fingers, scales and all moves but the hips' stay at home.
use crate::model::*;
use crate::refused::{Refused, Stop};
use glam::{Mat4, Quat, Vec3};
use std::collections::HashMap;

fn world(m: &Model) -> Vec<Quat> {
    let mut w = vec![Quat::IDENTITY; m.nodes.len()];
    for &i in &m.order {
        w[i] = if m.nodes[i].parent == NONE {
            m.nodes[i].r
        } else {
            w[m.nodes[i].parent] * m.nodes[i].r
        };
    }
    w
}

fn hips_height(m: &Model) -> f32 {
    let mut p = vec![Mat4::IDENTITY; m.nodes.len()];
    for &i in &m.order {
        let l = Mat4::from_scale_rotation_translation(m.nodes[i].s, m.nodes[i].r, m.nodes[i].t);
        p[i] = if m.nodes[i].parent == NONE {
            l
        } else {
            p[m.nodes[i].parent] * l
        };
    }
    let y = m.human.get("hips").map(|&h| p[h].w_axis.y).unwrap_or(1.0);
    if y.is_finite() { y.max(0.05) } else { 1.0 }
}

/// Rewrites the clips of `src` for `dst`. The answer has at most as many keys as the source.
pub fn retarget(
    src: &Model,
    clips: &[Clip],
    dst: &Model,
    stop: &Stop,
) -> Result<Vec<Clip>, Refused> {
    let (ws, wd) = (world(src), world(dst));
    let scale = hips_height(dst) / hips_height(src);
    let back: HashMap<usize, &String> = src.human.iter().map(|(k, v)| (*v, k)).collect();
    let flip = if dst.faces_back != src.faces_back {
        Quat::from_rotation_y(std::f32::consts::PI)
    } else {
        Quat::IDENTITY
    };
    let parent = |m: &Model, i: usize, w: &[Quat]| {
        if m.nodes[i].parent == NONE {
            Quat::IDENTITY
        } else {
            w[m.nodes[i].parent]
        }
    };
    let mut out = vec![];
    for c in clips {
        stop.ok()?;
        let mut k = Clip {
            name: c.name.clone(),
            len: c.len,
            says: c.says.clone(),
            acts: c.acts.clone(),
            channels: vec![],
        };
        for ch in &c.channels {
            let Some(name) = back.get(&ch.node) else {
                continue;
            };
            let Some(&d) = dst.human.get(*name) else {
                continue;
            };
            match &ch.track {
                Track::R(v) => {
                    let (l, w) = (src.nodes[ch.node].r, ws[ch.node]);
                    let (ld, wdd) = (dst.nodes[d].r, wd[d]);
                    let q = v
                        .iter()
                        .map(|a| {
                            ld * wdd.inverse()
                                * (flip * (w * l.inverse() * *a * w.inverse()) * flip.inverse())
                                * wdd
                        })
                        .collect();
                    k.channels.push(Channel {
                        node: d,
                        times: ch.times.clone(),
                        track: Track::R(q),
                        mode: ch.mode,
                    });
                }
                Track::T(v) if name.as_str() == "hips" => {
                    let base = dst.nodes[d].t;
                    let (sp, dp) = (parent(src, ch.node, &ws), parent(dst, d, &wd));
                    let rest = src.nodes[ch.node].t;
                    let cubic = ch.mode == Mode::Cubic;
                    let t = v
                        .iter()
                        .enumerate()
                        .map(|(i, a)| {
                            // of a cubic key only the middle value is a place; the other two are
                            // speeds
                            let tangent = cubic && i % 3 != 1;
                            let from = if tangent { Vec3::ZERO } else { rest };
                            let to = if tangent { Vec3::ZERO } else { base };
                            to + dp.inverse() * (flip * (sp * (*a - from))) * scale
                        })
                        .collect();
                    k.channels.push(Channel {
                        node: d,
                        times: ch.times.clone(),
                        track: Track::T(t),
                        mode: ch.mode,
                    });
                }
                _ => {}
            }
        }
        out.push(k);
    }
    Ok(out)
}
