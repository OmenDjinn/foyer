//! What a picture of the patterns and of the second colours looks like, drawn on the CPU: hems and cuffs are left out, the
//! edges of a stripe are as soft as those of the figure at any size, and a hat shows its second colour. (That the card
//! draws the same is told by `avatar_patterns_match` in tests/avatar_gpu.rs, which needs a card.)
mod common;

use lco_avatar::choices::Look;
use lco_avatar::loaded::Loaded;
use lco_avatar::look::View;
use lco_avatar::refused::Stop;
use lco_avatar::still::{self, Spec, Still, Want};

/// a picture of a look, given as "row:choice row:choice"
fn draw(look: &str, view: View, height: u32) -> Still {
    let b = look.contains("body:b");
    draw_on(common::body(if b { "b" } else { "a" }), look, view, height)
}
fn draw_on(body: &Loaded, look: &str, view: View, height: u32) -> Still {
    let pairs = look.split(' ').filter_map(|p| p.split_once(':'));
    let look = pairs.map(|(k, v)| (k.into(), v.into())).collect();
    let dress = Spec::look(Look(look)).dress(body);
    let want = Want {
        view,
        height,
        threads: 4,
        ..Want::default()
    };
    still::draw(body, &dress, &want, &Stop::new()).unwrap()
}

/// how far two colours of a pixel are apart, 0 to 255
fn apart(a: &Still, b: &Still, i: usize) -> u8 {
    let (a, b) = (&a.px[i * 4..i * 4 + 4], &b.px[i * 4..i * 4 + 4]);
    a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).max().unwrap()
}

/// The pixels at which two pictures differ by a lot, without those at the edge of such a place: there the pixel shows
/// something else as well.
fn inside(a: &Still, b: &Still) -> Vec<bool> {
    let w = a.w as usize;
    let on: Vec<bool> = (0..a.px.len() / 4).map(|i| apart(a, b, i) > 24).collect();
    let all = |i: usize| {
        let near = [0, 1, w - 1, w, w + 1];
        let mut two = near.iter().flat_map(|d| [i.checked_sub(*d), Some(i + d)]);
        two.all(|i| i.and_then(|i| on.get(i)) == Some(&true))
    };
    (0..on.len()).map(all).collect()
}

/// The ribs of a garment are the same with hoops as without, pixel for pixel, and the cloth between them is not. The ribs
/// are found by a figure on which that cloth is black.
#[test]
fn avatar_pattern_drawn_leaves_the_ribs() {
    let worn = [
        ("top", "tee"),
        ("top", "hoodie"),
        ("top", "shirt"),
        ("top", "hood"),
        ("top", "poncho"),
        ("top", "trench"),
        ("bottom", "jeans"),
        ("bottom", "shorts"),
        ("bottom", "skirt"),
    ];
    for which in ["a", "b"] {
        let body = common::body(which);
        let mut inked = Loaded::body(which, &Stop::new()).unwrap();
        for p in &mut inked.model.parts {
            let ribs = p.verts.iter_mut().filter(|v| v.col[1] == 0);
            ribs.for_each(|v| v.col[0] = 0);
        }
        for (row, id) in worn {
            for view in [View::Body, View::Back] {
                let look = format!("body:{which} {row}:{id} {row}-color:white {row}-trim:black");
                let draw =
                    |on: &Loaded, more: &str| draw_on(on, &format!("{look}{more}"), view, 600);
                let plain = draw(body, "");
                let hoops = draw(body, &format!(" {row}-pattern:hoops"));
                let rib = inside(&plain, &draw(&inked, ""));
                // (all of the garment knows its first colour)
                let all = inside(&plain, &draw(body, &format!(" {row}-color:red")));
                let what = format!("{id} on {which}, {view:?}");
                let (mut ribs, mut cloth, mut hooped) = (0, 0, 0);
                for i in (0..rib.len()).filter(|i| all[*i]) {
                    let step = apart(&plain, &hoops, i);
                    if rib[i] {
                        ribs += 1;
                        assert_eq!(step, 0, "{what}: a hoop on a rib");
                    } else {
                        cloth += 1;
                        hooped += (step > 24) as u32;
                    }
                }
                // (a poncho has a rim of other cloth in its second colour, and no ribs)
                let least = if id == "poncho" { 0 } else { 41 };
                assert!(ribs >= least, "{what}: {ribs} pixels of ribs");
                let part = hooped as f32 / cloth as f32;
                assert!((0.4..0.6).contains(&part), "{what}: {part} of the cloth");
            }
        }
    }
}

/// The edge of a hoop takes about one pixel at any size: not none (it would crawl when the figure moves), not many (it
/// would be a blur). Looked at down the middle of the chest, where the hoops lie flat.
#[test]
fn avatar_pattern_drawn_with_edges_of_one_pixel() {
    for height in [300, 1200] {
        let draw = |color: &str, kind: &str| {
            let look = format!(
                "body:a top:longsleeve top-color:{color} top-trim:white top-pattern:{kind}"
            );
            draw(&look, View::Body, height)
        };
        let (dark, light, hoops) = (
            draw("black", "plain"),
            draw("white", "plain"),
            draw("black", "hoops"),
        );
        let (w, h) = (dark.w as usize, dark.h as usize);
        let (mut edges, mut soft) = (0, 0);
        for x in w / 2 - height as usize / 60..w / 2 + height as usize / 60 {
            let mut last = None;
            for y in 0..h {
                let i = y * w + x;
                let g = |s: &Still| s.px[i * 4 + 1] as f32;
                if g(&light) - g(&dark) < 60.0 {
                    last = None;
                    continue;
                }
                // 0: all of it the first colour, 1: the second
                let k = (g(&hoops) - g(&dark)) / (g(&light) - g(&dark));
                if (0.1..0.9).contains(&k) {
                    soft += 1;
                } else {
                    edges += (last == Some(k < 0.5)) as i32;
                    last = Some(k >= 0.5);
                }
            }
        }
        assert!(edges > height as i32 / 5, "{height}: {edges} edges");
        let each = soft as f32 / edges as f32;
        assert!(
            (0.6..1.3).contains(&each),
            "{height}: {each} pixels an edge"
        );
    }
}

/// Every hat shows a second colour that was chosen, and none when it only matches.
#[test]
fn avatar_trim_drawn_on_every_hat() {
    for hat in ["cap", "beanie", "bucket"] {
        for body in ["a", "b"] {
            let draw = |trim: &str| {
                let look = format!("body:{body} hat:{hat} hat-color:navy{trim}");
                draw(&look, View::Head, 200)
            };
            let (none, matching) = (draw(""), draw(" hat-trim:matching"));
            assert_eq!(none, matching, "{hat} on {body}");
            let red = draw(" hat-trim:red");
            let seen = inside(&none, &red).iter().filter(|x| **x).count();
            // (the bobble of the beanie is 467 of them)
            assert!(seen > 400, "{hat} on {body}: {seen} pixels");
        }
    }
}
