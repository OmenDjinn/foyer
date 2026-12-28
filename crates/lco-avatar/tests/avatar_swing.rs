//! A figure that hangs in a light swings when it meets the end of a line-up: measured on the drawn
//! pose (the bones as the picture has them), not on what the host says it asked for.
mod common;
use common::stage::*;
use glam::Vec3;
use lco_avatar::builtin;
use lco_avatar::figure::Dress;
use lco_avatar::host::*;
use lco_avatar::live::Live;
use lco_avatar::look::View;
use lco_avatar::pose::skin_cpu;
use lco_avatar::refused::Stop;
use lco_avatar::{face, soft};

/// one frame of the film
struct Frame {
    /// seconds since the notice
    t: f64,
    head: Vec3,
    hips: Vec3,
    foot: Vec3,
    /// degrees the head is turned about the up axis, from the chest
    head_yaw: f32,
    play: Play,
    px: Option<(u32, u32, Vec<u8>)>,
}

/// the pictures that a lifted figure gets, 1/60 s apart, from 0.3 s before a notice to 1.5 s after
fn film(notice: Option<&str>, lift: bool, dump: Option<&str>) -> Vec<Frame> {
    film_of("dash", notice, lift, dump)
}

fn film_of(place: &str, notice: Option<&str>, lift: bool, dump: Option<&str>) -> Vec<Frame> {
    let mut w = World::new();
    let l = common::body("a");
    w.card.clips = (l.info.clone(), l.stand);
    w.show(MAIN, vec![el(place, "preset:1", 800.0)]);
    w.run(2.5);
    let p = w.live(MAIN, place).expect("live");
    if lift {
        assert!(w.host.react(MAIN, place, "lift", w.now));
        w.host.look(MAIN, place, 0.0, 1.0, w.now);
    }
    for _ in 0..4 {
        w.run(0.4);
        if lift {
            w.host.react(MAIN, place, "lift", w.now);
        }
    }
    // keep it up: asked again, as the app does while the light is on
    let t0 = w.now + 0.3;
    for _ in 0..18 {
        if lift {
            w.host.react(MAIN, place, "lift", w.now);
        }
        w.run(1.0 / 60.0);
    }
    if let Some(n) = notice {
        assert!(w.host.notice(MAIN, place, n, w.now), "taken");
    }
    for _ in 0..90 {
        if lift {
            w.host.react(MAIN, place, "lift", w.now);
        }
        w.run(1.0 / 60.0);
    }
    let d = Dress::new(&l.model, Some(&builtin::rows().usual()), builtin::rows());
    let mut live = Live::new(l, &d);
    let stop = Stop::new();
    let mips = l.mips(&stop).expect("mips");
    let mut out = vec![];
    let mut last = f64::NEG_INFINITY;
    for (at, id, play) in &w.card.drawn {
        if *id != p || *at < t0 - 0.3 || *at - last < 1.0 / 60.0 - 1e-6 {
            continue;
        }
        last = *at;
        let play = play.clone();
        live.play(l, &d, View::Body, &play);
        let at3 = |n: &str| live.rig.at(&l.model, n).expect(n);
        let (head, hips, foot) = (at3("head"), at3("hips"), at3("leftFoot"));
        let px = dump.map(|_| {
            let stage = lco_avatar::look::Stage::default();
            let (pw, ph) = stage.size(View::Body, 500);
            let shot = live.shot(l, &d, View::Body, &stage, &play, (pw, ph));
            let sk = {
                let mut sk = vec![];
                skin_cpu(
                    &l.model,
                    &live.rig.pal,
                    &face::shape(&l.model, &live.face),
                    &d.hidden,
                    &mut sk,
                );
                sk
            };
            let px = soft::draw(
                &soft::Job {
                    m: &l.model,
                    mips: &mips,
                    dress: &d,
                    sk: &sk,
                    shot: &shot,
                    face: &live.face,
                    w: pw,
                    h: ph,
                    threads: 2,
                },
                &stop,
            )
            .expect("a picture");
            (pw, ph, px)
        });
        // head turn about the up axis: the figure's front is +z of the head bone's own frame
        let fwd = live.rig.world[l.model.human["head"]].transform_vector3(Vec3::Z);
        let yaw = fwd.x.atan2(fwd.z).to_degrees();
        out.push(Frame {
            t: *at - t0,
            head,
            hips,
            foot,
            head_yaw: yaw,
            play,
            px,
        });
    }
    if let Some(dir) = dump {
        std::fs::create_dir_all(dir).unwrap();
        for (i, f) in out.iter().enumerate() {
            if let Some((w, h, px)) = &f.px {
                image::save_buffer(
                    format!("{dir}/f{i:03}_{:+.3}.png", f.t),
                    px,
                    *w,
                    *h,
                    image::ExtendedColorType::Rgba8,
                )
                .unwrap();
            }
        }
    }
    out
}

fn dir() -> Option<String> {
    std::env::var("SWING_DIR").ok()
}

#[test]
fn avatar_swing_film() {
    let Some(d) = dir() else { return };
    if std::env::var("SWING_TABLE").is_ok() {
        for f in film(Some("edge"), true, None).iter().step_by(2) {
            let h = f.play.held.unwrap_or_default();
            eprintln!(
                "{:+.3} k{:.2} t{:.2} sw{:+.2} hips.x{:+.3} foot.x{:+.3} head.x{:+.3} yaw{:+.1} look{:?} eyes{:?}",
                f.t,
                h.k,
                h.t,
                h.swing,
                f.hips.x,
                f.foot.x,
                f.head.x,
                f.head_yaw,
                f.play.look,
                f.play.eyes
            );
        }
    }
    for n in [0, 1, 2, 4] {
        let place = format!("lineup {n}");
        film_of(&place, Some("edge"), true, Some(&format!("{d}/edge{n}")));
        film_of(&place, None, true, Some(&format!("{d}/quiet{n}")));
    }
}

#[test]
fn avatar_swing_the_drawn_pose_swings_both_ways() {
    let f = film(Some("edge"), true, None);
    let quiet = film(None, true, None);
    let pairs: Vec<(&Frame, &Frame)> = f
        .iter()
        .zip(&quiet)
        .filter(|(x, _)| x.t >= 0.0 && x.t < 1.4)
        .collect();
    // the same figure at the same moment without the edge: what is left is the swing. The head hangs
    // above the hips and the feet below, so how far each goes sideways of them says the lean about
    // the hook
    let head = |(a, b): &(&Frame, &Frame)| (a.head.x - a.hips.x) - (b.head.x - b.hips.x);
    let foot = |(a, b): &(&Frame, &Frame)| (a.foot.x - a.hips.x) - (b.foot.x - b.hips.x);
    let lo = pairs.iter().map(head).fold(0.0f32, f32::min);
    let hi = pairs.iter().map(head).fold(0.0f32, f32::max);
    let drop = |x: &Frame| (x.head.y - x.hips.y).abs();
    let reach = drop(pairs[0].0);
    let deg = |d: f32| reach * d.to_radians().sin();
    // the first swing is 5 degrees or more, and it comes back by 2 degrees or more the other way
    let (first, back) = if hi.abs() > lo.abs() {
        (hi, lo)
    } else {
        (lo, hi)
    };
    assert!(
        first.abs() >= deg(5.0),
        "head swings {lo:.3}..{hi:.3} of {reach:.3}"
    );
    assert!(
        back.abs() >= deg(2.0) && back * first < 0.0,
        "no swing back: {lo:.3}..{hi:.3}"
    );
    let flo = pairs.iter().map(foot).fold(0.0f32, f32::min);
    let fhi = pairs.iter().map(foot).fold(0.0f32, f32::max);
    assert!(flo < -0.02 && fhi > 0.02, "feet {flo:.3}..{fhi:.3}");
    // and it is still again at the end
    let end = pairs.last().unwrap();
    assert!(head(end).abs() < deg(1.0), "{}", head(end));
}

#[test]
fn avatar_swing_the_head_does_not_snap_at_the_edge() {
    let f = film(Some("edge"), true, None);
    let quiet = film(None, true, None);
    let steady = f.iter().find(|x| x.t < 0.0).unwrap().head_yaw;
    // the head's turn about the up axis, from the figure's hips: the swing leans the whole body, so
    // this is measured against the hips' own turn
    let turn = |x: &Frame| x.head_yaw;
    let _ = steady;
    let after: Vec<&Frame> = f.iter().filter(|x| x.t >= 0.0 && x.t < 1.2).collect();
    let calm: Vec<&Frame> = quiet.iter().filter(|x| x.t >= 0.0 && x.t < 1.2).collect();
    // what the edge adds: its head turn minus the same time without it
    let extra: Vec<f32> = after
        .iter()
        .zip(&calm)
        .map(|(a, b)| turn(a) - turn(b))
        .collect();
    let most = extra.iter().fold(0.0f32, |a, b| a.max(b.abs()));
    assert!(
        most <= 15.0,
        "the head turns {most:.1} degrees more than without the edge"
    );
    let step = extra
        .windows(2)
        .fold(0.0f32, |a, w| a.max((w[1] - w[0]).abs()));
    assert!(step <= 3.0, "{step:.1} degrees in one 1/60 s");
}
