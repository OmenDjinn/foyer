//! Hair, skirt and scarf that swing: what the file says of them, what the step does to a pose, and
//! what it costs. The pictures are looked at by hand: `SPRING_DIR=/some/dir cargo test ... film`.
mod common;
use glam::{Mat4, Quat, Vec3};
use lco_avatar::builtin;
use lco_avatar::choices::Look;
use lco_avatar::figure::Dress;
use lco_avatar::host::Play;
use lco_avatar::limits;
use lco_avatar::live::Live;
use lco_avatar::loaded::Loaded;
use lco_avatar::look::{Stage, View};
use lco_avatar::model::*;
use lco_avatar::plan::Layer;
use lco_avatar::pose::{Pose, Rig, skin_cpu};
use lco_avatar::refused::Stop;
use lco_avatar::spring::{self, Springs};
use lco_avatar::{face, soft};
use serde_json::json;

const DT: f64 = 1.0 / 60.0;

fn look(set: &[(&str, &str)]) -> Look {
    let mut l = builtin::rows().usual();
    for (k, v) in set {
        l.0.insert(k.to_string(), v.to_string());
    }
    l
}

fn dress(l: &Loaded, set: &[(&str, &str)]) -> Dress {
    Dress::new(&l.model, Some(&look(set)), builtin::rows())
}

fn turn_of(a: Quat, b: Quat) -> f32 {
    a.angle_between(b).to_degrees()
}

/// the most that any bone in `nodes` is turned away from `rest`
fn off(p: &Pose, rest: &Pose, nodes: &[usize]) -> f32 {
    nodes
        .iter()
        .map(|&n| turn_of(p.r[n], rest.r[n]))
        .fold(0.0, f32::max)
}

fn chain_nodes(m: &Model, ids: &[usize]) -> Vec<usize> {
    let mut v = vec![];
    for &i in ids {
        let s = &m.springs.springs[i];
        v.extend(
            s.joints[..s.joints.len().saturating_sub(1)]
                .iter()
                .map(|j| j.node),
        );
    }
    v
}

fn bits(p: &Pose) -> Vec<u32> {
    p.r.iter()
        .flat_map(|q| q.to_array())
        .map(f32::to_bits)
        .collect()
}

/// where every bone is, with the turn about the up axis that the figure stands in
fn worlds(m: &Model, p: &Pose, turn: f32) -> Vec<Mat4> {
    let mut w = vec![Mat4::IDENTITY; m.nodes.len()];
    let root = Mat4::from_rotation_y(turn.to_radians()) * m.root;
    for &i in &m.order {
        let l = Mat4::from_scale_rotation_translation(p.s[i], p.r[i], p.t[i]);
        w[i] = match m.nodes[i].parent {
            NONE => root * l,
            q => w[q] * l,
        };
    }
    w
}

/// a figure that turns on the spot (back and forth, as a jolt), the chains stepped 1/60 s at a time
fn run(
    m: &Model,
    s: &mut Springs,
    p: &mut Pose,
    rest: &Pose,
    from: f64,
    secs: f64,
    turn: impl Fn(f64) -> f32,
) -> f32 {
    let mut worst = 0.0f32;
    let n = (secs / DT).round() as usize;
    for k in 0..n {
        let t = from + k as f64 * DT;
        p.copy_from(rest);
        s.apply(m, p, turn(t), (usize::MAX, 1.0), t);
        let all: Vec<usize> = (0..m.springs.springs.len()).collect();
        worst = worst.max(off(p, rest, &chain_nodes(m, &all)));
    }
    worst
}

/// Every spring that can swing at the same time, once for each thing that hangs from the hips: the skirt, and each
/// costume with hanging cloth. Only one of them is ever worn (a costume takes the place of the top and the bottom).
fn together(m: &Model) -> Vec<(String, Vec<bool>)> {
    let sets = &m.sets.as_ref().expect("our own file has sets").springs;
    let hips = |k: &str| k.starts_with("bottom:") || k.starts_with("outfit:");
    let mut v: Vec<(String, Vec<bool>)> = vec![];
    for (name, _) in sets.iter().filter(|(k, _)| hips(k)) {
        let mut on = vec![true; m.springs.springs.len()];
        for (_, ids) in sets.iter().filter(|(k, _)| hips(k) && *k != name) {
            ids.iter().for_each(|&i| on[i] = false);
        }
        sets[name].iter().for_each(|&i| on[i] = true);
        if v.iter().all(|(_, x)| *x != on) {
            v.push((name.clone(), on));
        }
    }
    v
}

/// all of them with the short skirt
fn all(m: &Model) -> Vec<bool> {
    let v = together(m).into_iter().find(|(k, _)| k == "bottom:skirt");
    v.expect("a skirt").1
}

fn ids(on: &[bool]) -> Vec<usize> {
    (0..on.len()).filter(|&i| on[i]).collect()
}

#[test]
fn avatar_spring_reads_our_file() {
    let l = common::body("a");
    let m = &l.model;
    // 30 + the striped scarf's end (1) + the cape's three chains + the poncho's front and back + the trench coat's six + the long skirt's four
    // + the six panels of the robe + the dress's and the pirate's coat's own values on six of the skirt's chains
    assert_eq!(m.springs.springs.len(), 58);
    // M1c: 12 + one knee ball for each leg (the skirt's thighs stay out of a hem in a kick and a stumble) = 14. The cape: the back
    // down to the seat (5) and the flat wall behind the figure (1), legs and shoes as bars across (14), elbows (2), the floor (1),
    // the satchel's bars (2) and the skirt's (2). The striped scarf: the front of the thickest tops (4) and the thighs (8). The poncho and the coat: thighs and
    // shins as they were before the skirt's grew (4). The long skirt's own eight: two thighs, two shins, two knees, and the two that
    // keep its hem off the floor. The thighs, knees and shins that the robe's wide cloth hangs on (6). The wider
    // thighs of the dress and the pirate's coat (2)
    assert_eq!(m.springs.colliders.len(), 14 + 27 + 12 + 4 + 8 + 6 + 2);
    // a chain asks each of its shapes in every step, and the renderer takes 32 of them for one
    assert!(m.springs.springs.iter().all(|s| s.colliders.len() <= 32));
    let sets = m.sets.as_ref().expect("our own file has sets");
    assert_eq!(sets.springs["hair:long"], [0, 1, 2, 3, 4]);
    assert_eq!(sets.springs["bottom:skirt"], (20..28).collect::<Vec<_>>());
    assert_eq!(sets.springs["scarf:wrap"], [11, 12]);
    // the new chains come after all the others, so no index of before moves
    assert_eq!(sets.springs["scarf:stripes"], [30]);
    assert_eq!(sets.springs["scarf:cape"], [31, 32, 33]);
    assert_eq!(sets.springs["top:poncho"], [34, 35]);
    assert_eq!(sets.springs["top:trench"], (36..42).collect::<Vec<_>>());
    assert_eq!(sets.springs["bottom:longskirt"], [42, 43, 44, 45]);
    assert_eq!(sets.springs.len(), 18);
    // a cape is 16 sway bones at most (three chains of four bones and a tip)
    let cape: usize = sets.springs["scarf:cape"]
        .iter()
        .map(|&k| m.springs.springs[k].joints.len())
        .sum();
    assert_eq!(cape, 15);
    assert_eq!(sets.springs["outfit:robe"], (46..52).collect::<Vec<_>>());
    // the dress and the pirate's coat hang on the short skirt's bones, without the two of the hips, and have springs of
    // their own there: the skirt is stiff to keep the thighs under a short hem, a long one has to swing
    assert_eq!(sets.springs["outfit:dress"], (52..58).collect::<Vec<_>>());
    assert_eq!(sets.springs["outfit:pirate"], (52..58).collect::<Vec<_>>());
    let bones = |k: usize| m.springs.springs[k].joints.iter().map(|j| j.node);
    for k in 0..6 {
        assert!(bones(20 + k).eq(bones(52 + k)));
        let first = |k: usize| m.springs.springs[k].joints[0].stiffness;
        assert_eq!((first(20 + k), first(52 + k)), (6.0, 3.2));
    }
    for s in &m.springs.springs {
        assert!(s.joints.len() >= 2 && !s.colliders.is_empty(), "{}", s.name);
        for w in s.joints.windows(2) {
            assert_eq!(m.nodes[w[1].node].parent, w[0].node, "{}", s.name);
        }
        for j in &s.joints {
            assert!(j.dir.is_normalized() && j.drag <= 1.0 && j.stiffness <= 20.0);
        }
    }
    // every spring of the map is a spring of the file
    for list in sets.springs.values() {
        assert!(list.iter().all(|&i| i < m.springs.springs.len()));
    }
}

#[test]
fn avatar_spring_moves_only_its_own_item() {
    // the chain of something that is not drawn may hang anywhere (what a hat or a coat covers still
    // counts as worn): so nothing that belongs to another item may be fastened to its bones. Only a costume may share
    // bones, with another costume or with the top or trousers whose place it takes (never both are drawn), and only
    // those that its own springs move: then they are stepped whichever of the two is worn
    let costume = |k: &str| k.starts_with("outfit:");
    let place = |k: &str| {
        ["outfit:", "top:", "bottom:"]
            .iter()
            .any(|r| k.starts_with(r))
    };
    for which in ["a", "b"] {
        let l = common::body(which);
        let m = &l.model;
        let sets = m.sets.as_ref().expect("our own file has sets");
        let mut seen = 0;
        for (item, ids) in &sets.springs {
            let bones = |ids: &[usize]| {
                let mut own = vec![false; m.nodes.len()];
                for j in ids.iter().flat_map(|&i| &m.springs.springs[i].joints) {
                    own[j.node] = true;
                }
                own
            };
            let own = bones(ids);
            for p in &m.parts {
                let of = p.name.split('/').next().unwrap_or("");
                let hangs = |from: &dyn Fn(usize) -> bool| {
                    p.verts.iter().any(|v| {
                        let mut both = v.joint.iter().zip(&v.weight);
                        both.any(|(&j, &w)| w > 0 && from(m.palette[usize::from(j)].0))
                    })
                };
                let on = hangs(&|n| own[n]);
                let shares = (costume(of) || costume(item)) && place(of) && place(item);
                let its = bones(sets.springs.get(of).map_or(&[], |v| v.as_slice()));
                let mine = of == item.as_str() || shares && !hangs(&|n| own[n] && !its[n]);
                assert!(mine || !on, "{which}: {} hangs on {item}'s chain", p.name);
                seen += usize::from(on);
            }
        }
        // each of the ten items has a mesh that swings
        assert!(seen >= sets.springs.len(), "{which}: {seen}");
    }
}

#[test]
fn avatar_spring_a_still_figure_stays_at_its_rest() {
    let l = common::body("a");
    let m = &l.model;
    for (name, on) in together(m) {
        let (rest, mut p) = (Pose::rest(m), Pose::rest(m));
        let mut s = Springs::new(m, &on);
        let nodes = chain_nodes(m, &ids(&on));
        let w = run(m, &mut s, &mut p, &rest, 0.0, 3.0, |_| 0.0);
        println!("still, {name}: most turned away from the file's pose {w:.2} degrees");
        // gravity bends the ends a little (the art asks for it), and nothing more
        assert!(w < 30.0, "{name}: {w}");
        // and it does not drift: the last second is the same as the one before
        let a = p.clone();
        run(m, &mut s, &mut p, &rest, 3.0, 1.0, |_| 0.0);
        let d = off(&a, &p, &nodes);
        assert!(d < 0.05, "{name}: {d}");
    }
}

#[test]
fn avatar_spring_a_jolt_swings_and_settles() {
    let l = common::body("a");
    let m = &l.model;
    let rest = Pose::rest(m);
    // the whole figure, and the cloth of each costume by itself: hair would swing further and hide it
    let sets = &m.sets.as_ref().unwrap().springs;
    let mut cases = together(m);
    for (k, v) in sets.iter().filter(|(k, _)| k.starts_with("outfit:")) {
        let on = (0..m.springs.springs.len()).map(|i| v.contains(&i));
        cases.push((format!("only {k}"), on.collect()));
    }
    for (name, on) in cases {
        let nodes = chain_nodes(m, &ids(&on));
        let mut p = Pose::rest(m);
        let mut s = Springs::new(m, &on);
        let calm = run(m, &mut s, &mut p, &rest, 0.0, 1.5, |_| 0.0);
        // a turn of 70 degrees in a quarter of a second, held
        let jolt = |t: f64| (((t - 1.5) / 0.25).clamp(0.0, 1.0) * 70.0) as f32;
        let hit = run(m, &mut s, &mut p, &rest, 1.5, 1.0, jolt);
        let back = run(m, &mut s, &mut p, &rest, 2.5, 3.0, |_| 70.0);
        let calm2 = {
            let mut q = Pose::rest(m);
            let mut t = Springs::new(m, &on);
            run(m, &mut t, &mut q, &rest, 0.0, 1.5, |_| 70.0);
            off(&p, &q, &nodes)
        };
        println!("{name}: calm {calm:.1} jolt {hit:.1} later {back:.1} settled apart {calm2:.3}");
        assert!(
            hit > calm + 3.0,
            "{name}: a jolt must show: {hit} against {calm}"
        );
        // three seconds after the jolt it hangs where a figure that always stood so hangs
        assert!(calm2 < 0.5, "{name}: {calm2}");
    }
}

#[test]
fn avatar_spring_colliders_keep_joints_out_of_the_head() {
    let l = common::body("a");
    let m = &l.model;
    let rest = Pose::rest(m);
    // the springs of the dress and the pirate's coat turn the short skirt's bones, so they are never worn together: a round of their own
    let own = |i: &usize| m.springs.springs[*i].name.starts_with("swGown");
    let (gowns, others): (Vec<usize>, Vec<usize>) = (0..m.springs.springs.len()).partition(own);
    assert_eq!((gowns.len(), others.len()), (6, 52));
    let (mut least, mut head, mut leg, mut gown) = (f32::MAX, f32::MAX, f32::MAX, f32::MAX);
    let (mut cape, mut cape_at) = (f32::MAX, String::new());
    let mut stripe = f32::MAX;
    let (mut p, mut s) = (Pose::rest(m), Springs::new(m, &all(m)));
    let legs: Vec<usize> = [
        "leftUpperLeg",
        "rightUpperLeg",
        "leftLowerLeg",
        "rightLowerLeg",
    ]
    .iter()
    .map(|n| m.human[*n])
    .collect();
    let (mut checked, mut deep, mut who) = (0, 0, String::new());
    // a hard shake: the hair is thrown into the head over and over
    for (on, k) in [&others, &gowns]
        .into_iter()
        .flat_map(|on| (0..360).map(move |k| (on, k)))
    {
        if k == 0 {
            let run: Vec<bool> = (0..m.springs.springs.len())
                .map(|i| on.contains(&i))
                .collect();
            s = Springs::new(m, &run);
        }
        let t = k as f64 * DT;
        let turn = ((t * 9.0).sin() * 120.0) as f32;
        p.copy_from(&rest);
        s.apply(m, &mut p, turn, (usize::MAX, 1.0), t);
        let w = worlds(m, &p, turn);
        for sp in on.iter().map(|&i| &m.springs.springs[i]) {
            for pair in sp.joints.windows(2) {
                let (j, end) = (&pair[0], w[pair[1].node].w_axis.truncate());
                for &c in &sp.colliders {
                    let c = &m.springs.colliders[c];
                    let wm = w[c.node];
                    let (a, b) = (wm.transform_point3(c.offset), wm.transform_point3(c.tail));
                    let ab = b - a;
                    let t = if ab.length_squared() > 1e-12 {
                        ((end - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let reach = c.radius * wm.x_axis.length() + j.radius;
                    let gap = (end - (a + ab * t)).length() - reach;
                    if sp.name.starts_with("swCape") {
                        if gap < cape {
                            cape = gap;
                            cape_at = m.nodes[c.node].name.clone();
                        }
                    } else if sp.name == "swStripe" {
                        stripe = stripe.min(gap);
                    } else if legs.contains(&c.node) {
                        let l = if std::ptr::eq(on, &gowns) {
                            &mut gown
                        } else {
                            &mut leg
                        };
                        *l = l.min(gap);
                    } else {
                        least = least.min(gap);
                    }
                    if c.node == m.human["head"] {
                        head = head.min(gap);
                    }
                    if gap < -0.001 {
                        deep += 1;
                        if gap == least {
                            who = sp.name.clone();
                        }
                    }
                    checked += 1;
                }
            }
        }
    }
    println!(
        "{checked} joint-shape pairs; the worst is {least:+.5} m ({who}), {deep} deeper than 1 mm; against the head {head:+.5}, a leg {leg:+.5}, a leg under a dress {gown:+.5}"
    );
    println!("the cape's worst is {cape:+.5} m ({cape_at}), the striped scarf's {stripe:+.5} m");
    assert!(checked > 10_000);
    // the head is never gone into; a long skirt on a shaken figure may be held by its length 5 mm
    // into a leg (the same as UniVRM: the length is kept after the push out). The trench coat's chains
    // are 0.10 m long, from the knee to the hem (M2a, third pass), and stay within that: the worst
    // is the skirt's (measured 3.8 mm; the coat's first chains, 0.39 m from the belt, needed 13)
    assert!(head > -0.0015, "{head}");
    assert!(least > -0.006, "{least}");
    // the long scarves are measured apart: their bones are long, and flung round the chest by this shake (1,000 degrees a second,
    // which no clip has) a joint is held by its length in a shape that stands clear of the body: a cape's 5 mm, the striped
    // scarf's 10 mm. What is seen of them in the clips is judged in avatar_sprung.rs
    assert!(cape > -0.010, "{cape} ({cape_at})");
    assert!(stripe > -0.014, "{stripe}");
    // the thigh shapes carry a 55 mm pad (sway.py THIGH_PAD), so that a kicked hem does not show a thigh; the deepest a
    // skirt is held into it by its length is 4.8 mm, so it stays about 50 mm outside the leg itself
    assert!(leg > -0.006, "{leg}");
    // the dress and the pirate's coat have softer springs and a pad of 90 mm (GOWN_PAD): held by their length 20 mm into
    // that they are still 70 mm outside the leg itself. The same bound as the skirt had while its pad was 90 mm too
    assert!(gown > -0.024, "{gown}");
}

#[test]
fn avatar_spring_same_inputs_same_bytes() {
    let l = common::body("a");
    let m = &l.model;
    let rest = Pose::rest(m);
    let go = |extra: usize| {
        let mut p = Pose::rest(m);
        let mut s = Springs::new(m, &all(m));
        // the same times, however many other pictures there were before the figure was looked at
        for k in 0..(240 + extra) {
            let t = k as f64 * DT;
            p.copy_from(&rest);
            s.apply(
                m,
                &mut p,
                ((t * 3.0).sin() * 50.0) as f32,
                (usize::MAX, 1.0),
                t,
            );
        }
        bits(&p)
    };
    assert_eq!(go(0), go(0));
    // two runs of the same length end in the same pose, bit for bit
    assert_ne!(go(0), bits(&rest));
}

#[test]
fn avatar_spring_a_frame_rate_does_not_matter_much() {
    let l = common::body("a");
    let m = &l.model;
    let rest = Pose::rest(m);
    let at = |fps: f64, on: &[bool]| {
        let mut p = Pose::rest(m);
        let mut s = Springs::new(m, on);
        let n = (2.0 * fps) as usize;
        for k in 0..n {
            let t = k as f64 / fps;
            p.copy_from(&rest);
            s.apply(
                m,
                &mut p,
                if t < 1.0 { 0.0 } else { 40.0 },
                (usize::MAX, 1.0),
                t,
            );
        }
        p
    };
    for (name, on) in together(m) {
        let nodes = chain_nodes(m, &ids(&on));
        let d = off(&at(60.0, &on), &at(144.0, &on), &nodes);
        println!("{name}: 60 against 144 pictures a second: {d:.2} degrees apart");
        assert!(d < 5.0, "{name}: {d}");
    }
}

#[test]
fn avatar_spring_parts_not_worn_do_not_run() {
    let l = common::body("a");
    let m = &l.model;
    let sets = m.sets.as_ref().unwrap();
    let on = |set: &[(&str, &str)]| {
        let d = dress(l, set);
        ids(&d.springs)
    };
    // short hair, jeans, no scarf, a tee: nothing swings
    assert_eq!(on(&[("hair", "crop"), ("top", "tee")]), Vec::<usize>::new());
    let worn = on(&[
        ("hair", "long"),
        ("bottom", "skirt"),
        ("scarf", "wrap"),
        ("top", "hoodie"),
    ]);
    let mut want: Vec<usize> = (0..5).chain(11..13).chain(20..30).collect();
    want.sort();
    assert_eq!(worn, want);
    // a costume takes the place of the skirt, also for what swings: the dress turns the joints of the skirt with springs
    // of its own, and the skirt that waits under it stands still
    let dressed = on(&[("hair", "crop"), ("bottom", "skirt"), ("outfit", "dress")]);
    assert_eq!(dressed, sets.springs["outfit:dress"]);
    assert_eq!(
        on(&[("hair", "crop"), ("top", "hoodie"), ("outfit", "ninja")]),
        Vec::<usize>::new()
    );
    // a pose of a figure with nothing to swing is not touched
    let d = dress(l, &[("hair", "crop"), ("top", "tee")]);
    let (rest, mut p) = (Pose::rest(m), Pose::rest(m));
    let mut s = Springs::new(m, &d.springs);
    for k in 0..120 {
        s.apply(m, &mut p, k as f32, (usize::MAX, 1.0), k as f64 * DT);
    }
    assert_eq!(bits(&p), bits(&rest));
    // and with hair that swings, only that hair is touched
    let d = dress(l, &[("hair", "long"), ("top", "tee")]);
    let mut s = Springs::new(m, &d.springs);
    for k in 0..120 {
        p.copy_from(&rest);
        s.apply(m, &mut p, (k % 40) as f32, (usize::MAX, 1.0), k as f64 * DT);
    }
    let moved: Vec<usize> = (0..m.nodes.len())
        .filter(|&i| p.r[i] != rest.r[i])
        .collect();
    let long = chain_nodes(m, &sets.springs["hair:long"]);
    assert!(
        !moved.is_empty() && moved.iter().all(|i| long.contains(i)),
        "{moved:?}"
    );
}

#[test]
fn avatar_spring_a_hat_stills_the_bun_and_the_puffs() {
    let l = common::body("a");
    for (hair, ids) in [("bun", vec![13]), ("puffs", vec![14, 15])] {
        let bare = dress(l, &[("hair", hair), ("hat", "none")]);
        assert!(ids.iter().all(|&i| bare.springs[i]), "{hair} swings bare");
        for hat in ["cap", "beanie"] {
            let d = dress(l, &[("hair", hair), ("hat", hat)]);
            assert!(ids.iter().all(|&i| !d.springs[i]), "{hair} under a {hat}");
        }
    }
    // other hair is not stilled by a hat the art does not squash it for
    let d = dress(l, &[("hair", "long"), ("hat", "cap")]);
    assert!(d.springs[0]);
    // the rule is in one place
    let sets = l.model.sets.as_ref().unwrap();
    let r = spring::runs(&l.model, sets, &["hair:bun".into(), "hat:cap".into()], true);
    assert!(!r[13]);
}

#[test]
fn avatar_spring_what_hangs_free_moves_without_sway() {
    let l = common::body("a");
    let m = &l.model;
    let mut sets = m.sets.clone().expect("sets");
    // the scarf's chains as a cape's
    let scarf = sets.springs["scarf:wrap"].clone();
    sets.springs.insert("scarf:cape".into(), scarf.clone());
    let on = [
        "hair:long".into(),
        "bottom:skirt".into(),
        "scarf:cape".into(),
    ];
    let all = spring::runs(m, &sets, &on, true);
    let few = spring::runs(m, &sets, &on, false);
    let of = |run: &[bool]| (0..run.len()).filter(|&i| run[i]).collect::<Vec<_>>();
    assert_eq!(of(&few), scarf);
    assert!(of(&all).len() > scarf.len() && scarf.iter().all(|&i| all[i]));
    // each thing that hangs free, with its own chains; close cloth has none then
    let sets = m.sets.as_ref().expect("sets");
    for it in ["scarf:cape", "top:poncho", "top:trench", "bottom:longskirt"] {
        let own = sets.springs[it].clone();
        assert!(!own.is_empty());
        assert_eq!(of(&spring::runs(m, sets, &[it.into()], false)), own, "{it}");
    }
    for it in ["bottom:skirt", "outfit:dress", "outfit:pirate"] {
        assert!(!sets.springs[it].is_empty());
        assert_eq!(
            of(&spring::runs(m, sets, &[it.into()], false)),
            [0; 0],
            "{it}"
        );
    }
    // and a figure takes the one or the other
    let d = dress(l, &[("hair", "long"), ("scarf", "wrap")]);
    assert_eq!(d.swings(true), d.springs);
    assert!(d.swings(false).iter().all(|r| !r));
    // a file from outside: all of them, or none
    let plain = Dress::plain(m);
    assert!(plain.swings(true).iter().all(|r| *r) && plain.swings(false).is_empty());
}

#[test]
fn avatar_spring_a_gap_begins_again() {
    let l = common::body("a");
    let m = &l.model;
    let rest = Pose::rest(m);
    let fresh = {
        let mut p = Pose::rest(m);
        let mut s = Springs::new(m, &all(m));
        s.apply(m, &mut p, 0.0, (usize::MAX, 1.0), 10.0);
        bits(&p)
    };
    let mut p = Pose::rest(m);
    let mut s = Springs::new(m, &all(m));
    // shaken hard, then nothing is drawn for two seconds
    let end = {
        let mut t = 0.0;
        for k in 0..90 {
            t = k as f64 * DT;
            p.copy_from(&rest);
            s.apply(
                m,
                &mut p,
                ((t * 9.0).sin() * 100.0) as f32,
                (usize::MAX, 1.0),
                t,
            );
        }
        t
    };
    p.copy_from(&rest);
    s.apply(m, &mut p, 0.0, (usize::MAX, 1.0), end + 2.0);
    assert_eq!(
        bits(&p),
        fresh,
        "it begins from the pose, as a first picture does"
    );
    // a clock that goes back does the same
    let mut q = Pose::rest(m);
    s.apply(m, &mut q, 0.0, (usize::MAX, 1.0), 1.0);
    assert_eq!(bits(&q), fresh);
    // and a time that is not a number does not break it
    let mut q = Pose::rest(m);
    s.apply(m, &mut q, 0.0, (usize::MAX, 1.0), f64::NAN);
    s.apply(m, &mut q, 0.0, (usize::MAX, 1.0), 1.0);
    assert!(q.r.iter().all(|r| r.is_finite()));
}

/// a user's VRM with a chain of springs on its left arm, and a way to say what is wrong with it
fn user(spring: serde_json::Value) -> Model {
    let (mut g, bones) = common::glb::person(1.7, false);
    common::glb::vrm(&mut g, &bones, json!({}));
    let at = |n: &str| bones.iter().find(|b| b.0 == n).unwrap().1;
    let chain = [at("leftUpperArm"), at("leftLowerArm"), at("leftHand")];
    let mut v = spring;
    if v["springs"].is_null() {
        v["springs"] =
            json!([{ "joints": chain.iter().map(|n| json!({ "node": n })).collect::<Vec<_>>() }]);
    }
    g.extension("VRMC_springBone", v);
    common::glb::read(&g.bytes()).expect("a figure")
}

#[test]
fn avatar_spring_a_user_file_without_springs_is_unchanged() {
    let (mut g, bones) = common::glb::person(1.7, false);
    common::glb::vrm(&mut g, &bones, json!({}));
    let m = common::glb::read(&g.bytes()).expect("a figure");
    assert!(m.springs.springs.is_empty() && m.springs.colliders.is_empty());
    let d = Dress::plain(&m);
    assert!(d.springs.is_empty());
    let (rest, mut p) = (Pose::rest(&m), Pose::rest(&m));
    let mut s = Springs::new(&m, &d.springs);
    for k in 0..60 {
        s.apply(&m, &mut p, 30.0, (usize::MAX, 1.0), k as f64 * DT);
    }
    assert_eq!(bits(&p), bits(&rest));
}

#[test]
fn avatar_spring_a_user_file_with_springs_swings_all_of_them() {
    let m = user(json!({}));
    assert_eq!(m.springs.springs.len(), 1);
    assert_eq!(m.springs.springs[0].joints.len(), 3);
    let d = Dress::plain(&m);
    assert_eq!(d.springs, [true]);
    let rest = Pose::rest(&m);
    let mut p = Pose::rest(&m);
    let mut s = Springs::new(&m, &d.springs);
    let w = run(&m, &mut s, &mut p, &rest, 0.0, 2.0, |t| {
        (t * 400.0).sin() as f32 * 60.0
    });
    assert!(w > 0.1 && p.r.iter().all(|r| r.is_finite()), "{w}");
}

#[test]
fn avatar_spring_bad_data_is_left_out() {
    // numbers far out are put back in range, a missing direction is down, a chain that skips a bone ends
    let m = user(json!({ "springs": [{
        "joints": [
            { "node": 0, "stiffness": 1e9, "gravityPower": -5.0, "dragForce": 7.0, "hitRadius": 1e9, "gravityDir": [0, 0, 0] },
            { "node": 1 },
            { "node": 3 },
            { "node": 99999 }
        ],
        "colliderGroups": [0, 7, 99, -1]
    }, { "joints": "no" }, { "joints": [{ "node": 0 }] }, 5, null ],
    "colliders": [
        { "node": 2, "shape": { "sphere": { "offset": [0, 0, 0], "radius": 1e9 } } },
        { "node": 99999, "shape": { "sphere": { "radius": 1 } } },
        { "node": 2, "shape": { "plane": {} } },
        { "node": 2 }
    ],
    "colliderGroups": [{ "colliders": [0, 1, 2, 3, 4, -1] }] }));
    // node 0 is hips (in this file's order), the chain ends where a joint is not a child of the one before
    let sp = &m.springs.springs[0];
    assert!(sp.joints.len() >= 2 && sp.joints.len() <= 3);
    let j = &sp.joints[0];
    assert_eq!(
        (j.stiffness, j.gravity, j.drag, j.radius),
        (20.0, 0.0, 1.0, 1.0)
    );
    assert_eq!(j.dir, Vec3::NEG_Y);
    // the broken chains keep a place, empty; the broken shapes are gone; the good one is clamped
    assert!(
        m.springs
            .springs
            .iter()
            .skip(1)
            .all(|s| s.joints.is_empty())
    );
    assert_eq!(m.springs.colliders.len(), 1);
    assert_eq!(m.springs.colliders[0].radius, 2.0);
    assert_eq!(sp.colliders, [0]);
    // and the step with such a file does not break anything
    let d = Dress::plain(&m);
    let rest = Pose::rest(&m);
    let mut p = Pose::rest(&m);
    let mut s = Springs::new(&m, &d.springs);
    run(&m, &mut s, &mut p, &rest, 0.0, 1.0, |t| t as f32 * 90.0);
    assert!(p.r.iter().all(|r| r.is_finite()));
}

#[test]
fn avatar_spring_a_file_is_held_to_the_limits() {
    let n = limits::SPRINGS + 40;
    let mut list = vec![];
    // many chains on the one bone: only the first can have it; the rest are left out
    for _ in 0..n {
        list.push(json!({ "joints": [{ "node": 0 }, { "node": 1 }] }));
    }
    let m = user(json!({ "springs": list }));
    assert!(m.springs.springs.len() <= limits::SPRINGS);
    assert_eq!(
        m.springs
            .springs
            .iter()
            .filter(|s| !s.joints.is_empty())
            .count(),
        1
    );
}

#[test]
fn avatar_spring_steps_cost_little() {
    let l = common::body("a");
    let m = &l.model;
    let rest = Pose::rest(m);
    let cases = [
        (
            "long hair + skirt + scarf + hoodie strings",
            dress(
                l,
                &[
                    ("hair", "long"),
                    ("bottom", "skirt"),
                    ("scarf", "wrap"),
                    ("top", "hoodie"),
                ],
            )
            .springs,
        ),
        ("every spring that can swing at once", all(m)),
    ];
    for (name, run) in cases {
        let mut s = Springs::new(m, &run);
        let mut p = Pose::rest(m);
        let n = 20_000;
        let c0 = common::cpu();
        for k in 0..n {
            let t = k as f64 * DT;
            p.copy_from(&rest);
            s.apply(
                m,
                &mut p,
                ((t * 3.0).sin() * 40.0) as f32,
                (usize::MAX, 1.0),
                t,
            );
        }
        let us = (common::cpu() - c0) / n as f64 * 1e6;
        println!(
            "{name}: {} springs, {:.1} us per picture (one step each) in {}",
            run.iter().filter(|r| **r).count(),
            us,
            if cfg!(debug_assertions) {
                "debug"
            } else {
                "release"
            }
        );
        assert!(us < 4000.0);
    }
}

fn dir() -> Option<String> {
    std::env::var("SPRING_DIR").ok()
}

/// a strip of a figure with long hair that turns back and forth: the hair lags and swings
#[test]
fn avatar_spring_film() {
    let Some(out) = dir() else { return };
    let l = common::body("a");
    let m = &l.model;
    let d = dress(
        l,
        &[
            ("hair", "long"),
            ("bottom", "skirt"),
            ("scarf", "wrap"),
            ("top", "hoodie"),
            ("hat", "none"),
        ],
    );
    let stop = Stop::new();
    let mips = l.mips(&stop).expect("mips");
    let mut live = Live::new(l, &d);
    let layers: Vec<Layer> = l
        .stand_of(&d)
        .map(|clip| Layer {
            clip,
            at: 0.0,
            weight: 1.0,
        })
        .into_iter()
        .collect();
    let play = |t: f64| Play {
        layers: layers.clone(),
        breath: 0.0,
        look: (0.0, 0.0),
        eyes: (0.0, 0.0),
        blink: 0.0,
        face: &[],
        // stands back to the viewer part of the time: the hair is what is shown
        turn: if t < 0.5 {
            150.0
        } else {
            150.0 - ((t - 0.5) / 0.35).min(1.0) as f32 * 80.0
        },
        own: 1.0,
        floor: 0.0,
        rest: 0.0,
        time: t,
        held: None,
    };
    let stage = Stage::default();
    let (pw, ph) = stage.size(View::Body, 420);
    let mut frames: Vec<Vec<u8>> = vec![];
    // the times (seconds) that go in the strip
    let shown = [0.45, 0.85, 1.0, 1.15, 1.3, 1.6, 2.2, 3.5];
    for k in 0..=(4.0 / DT) as usize {
        let t = k as f64 * DT;
        let p = play(t);
        live.play(l, &d, View::Body, &p);
        if shown.iter().any(|s| (s - t).abs() < DT / 2.0) {
            let shot = live.shot(l, &d, View::Body, &stage, &p, (pw, ph));
            let mut sk = vec![];
            skin_cpu(
                m,
                &live.rig.pal,
                &face::shape(m, &live.face),
                &d.hidden,
                &mut sk,
            );
            let px = soft::draw(
                &soft::Job {
                    m,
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
            frames.push(px);
        }
    }
    assert_eq!(frames.len(), shown.len());
    std::fs::create_dir_all(&out).unwrap();
    let (w, h) = (pw as usize, ph as usize);
    let mut strip = vec![0u8; w * shown.len() * h * 4];
    for (i, f) in frames.iter().enumerate() {
        for y in 0..h {
            let a = (y * w * shown.len() + i * w) * 4;
            strip[a..a + w * 4].copy_from_slice(&f[y * w * 4..(y + 1) * w * 4]);
        }
    }
    image::save_buffer(
        format!("{out}/strip.png"),
        &strip,
        (w * shown.len()) as u32,
        ph,
        image::ExtendedColorType::Rgba8,
    )
    .unwrap();
    let _ = Rig::new(m);
}

/// what the host pays per picture: the whole of `Live::play` (pose, layers, springs, palette) with
/// the chains and without, and the CPU's drawing of one picture to set it against
#[test]
fn avatar_spring_cost_in_a_host_picture() {
    let l = common::body("a");
    let worn = [
        ("hair", "long"),
        ("bottom", "skirt"),
        ("scarf", "wrap"),
        ("top", "hoodie"),
    ];
    let with = dress(l, &worn);
    let mut without = dress(l, &worn);
    without.springs.fill(false);
    let layers: Vec<Layer> = l
        .stand_of(&with)
        .map(|clip| Layer {
            clip,
            at: 0.0,
            weight: 1.0,
        })
        .into_iter()
        .collect();
    let per = |d: &Dress| {
        let mut live = Live::new(l, d);
        let n = 20_000;
        let c0 = common::cpu();
        for k in 0..n {
            let t = k as f64 * DT;
            let p = Play {
                layers: layers.clone(),
                breath: 0.0,
                look: (0.0, 0.0),
                eyes: (0.0, 0.0),
                blink: 0.0,
                face: &[],
                turn: ((t * 3.0).sin() * 40.0) as f32,
                own: 1.0,
                floor: 0.0,
                rest: 0.0,
                time: t,
                held: None,
            };
            live.play(l, d, View::Body, &p);
        }
        (common::cpu() - c0) / n as f64 * 1e6
    };
    let (a, b) = (per(&without), per(&with));
    println!(
        "Live::play: {a:.1} us without springs, {b:.1} us with: {:.1} us more",
        b - a
    );
    assert!(b - a < 200.0);
}
