//! The radial menu's view (`nxe/nxe/screens/radial.slint`) drawn by the software renderer with no Wayland
//! display: 2, 4 and 8 slices, nothing selected and a slice selected, fired, faded in and out. Goldens are
//! FNV hashes of label-free renders (no font in them, so they hold on any machine) and sampled pixels. PNGs go to
//! `$LCO_RADIAL_PNG_DIR` when it is set. One test function: Slint's platform is one per thread.

use lco_overlay::RadialHeadless;

const SIDE: u32 = 400;

fn fnv(px: &[[u8; 4]]) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for p in px {
        for b in p {
            h ^= u64::from(*b);
            h = h.wrapping_mul(0x100000001b3);
        }
    }
    h
}

fn at(px: &[[u8; 4]], x: f32, y: f32) -> [u8; 4] {
    px[(y as usize) * SIDE as usize + x as usize]
}

/// The middle of slice `i` of `n`, on the ring.
fn mid(n: usize, i: usize) -> (f32, f32) {
    let a = (i as f32 * 360.0 / n as f32).to_radians();
    let (c, rm) = (SIDE as f32 / 2.0, SIDE as f32 * 0.345);
    (c + rm * a.sin(), c - rm * a.cos())
}

fn png(dir: &str, name: &str, px: &[[u8; 4]]) {
    let mut img = image::RgbaImage::new(SIDE, SIDE);
    for (i, p) in px.iter().enumerate() {
        // premultiplied to straight, for a viewer
        let a = u32::from(p[3]).max(1);
        let un = |c: u8| (u32::from(c) * 255 / a).min(255) as u8;
        img.put_pixel(
            i as u32 % SIDE,
            i as u32 / SIDE,
            image::Rgba([un(p[0]), un(p[1]), un(p[2]), p[3]]),
        );
    }
    let _ = std::fs::create_dir_all(dir);
    img.save(format!("{dir}/{name}.png")).unwrap();
}

#[test]
fn radial_view_renders() {
    let mut h = RadialHeadless::new(SIDE).expect("view");
    let dir = std::env::var("LCO_RADIAL_PNG_DIR").ok();
    let names = ["Map", "Bag", "Heal", "Run", "Aim", "Use", "Swap", "Talk"];
    let mut hashes = Vec::new();
    for n in [2usize, 4, 8] {
        for sel in [None, Some(3usize.min(n - 1))] {
            let empty: Vec<&str> = vec![""; n];
            h.set(&empty, "", sel, false);
            h.set_appear(1.0);
            let px = h.render();
            hashes.push((n, sel, fnv(&px)));
            if let Some(d) = &dir {
                png(d, &format!("empty-{n}-{sel:?}"), &px);
            }
            // outside the ring: nothing
            assert_eq!(at(&px, 3.0, 3.0)[3], 0, "n={n} corner is clear");
            for i in 0..n {
                let (x, y) = mid(n, i);
                let p = at(&px, x, y);
                if Some(i) == sel {
                    // accent #7ac943, opaque
                    assert!(
                        p[3] >= 250 && p[1] > p[0] && p[1] > p[2] + 40,
                        "n={n} slice {i} is the accent: {p:?}"
                    );
                } else {
                    // base #12161c at 0.78
                    assert!(
                        (190..=205).contains(&p[3]) && p[0] < 30 && p[2] < 40,
                        "n={n} slice {i} is base: {p:?}"
                    );
                }
            }
            // the gap between two slices is open
            let g = {
                let a = (180.0 / n as f32).to_radians();
                let (c, rm) = (SIDE as f32 / 2.0, SIDE as f32 * 0.345);
                at(&px, c + rm * a.sin(), c - rm * a.cos())
            };
            assert!(g[3] < 60, "n={n} gap between slices is open: {g:?}");
            // the centre disc
            let d = at(&px, SIDE as f32 / 2.0 - 40.0, SIDE as f32 / 2.0 + 30.0);
            assert!(d[3] > 120, "n={n} the centre disc is drawn: {d:?}");
        }
    }
    // different menus are different pictures, and the same menu is the same picture
    let all: std::collections::HashSet<u64> = hashes.iter().map(|x| x.2).collect();
    assert_eq!(
        all.len(),
        hashes.len(),
        "every look is its own picture: {hashes:?}"
    );
    h.set(&vec![""; 4], "", None, false);
    let again = fnv(&h.render());
    assert_eq!(
        again,
        hashes.iter().find(|x| x.0 == 4 && x.1.is_none()).unwrap().2
    );
    for (n, sel, hash) in &hashes {
        println!("golden n={n} sel={sel:?} {hash:#018x}");
    }
    const GOLDEN: &[(usize, Option<usize>, u64)] = &[
        (2, None, 0x1649f4463f6382d2),
        (2, Some(1), 0x6ea71682eb32e557),
        (4, None, 0x74502120b121379c),
        (4, Some(3), 0xbd5bef245ef52271),
        (8, None, 0xb4cb78989c3ce851),
        (8, Some(3), 0xef2027f1db123df8),
    ];
    for (n, sel, hash) in GOLDEN {
        let got = hashes.iter().find(|x| x.0 == *n && x.1 == *sel).unwrap().2;
        assert_eq!(got, *hash, "golden n={n} sel={sel:?}");
    }

    // fired: the chosen slice is lighter than the accent
    h.set(&vec![""; 8], "", Some(3), false);
    let calm = h.render();
    h.set(&vec![""; 8], "", Some(3), true);
    let flash = h.render();
    let (x, y) = mid(8, 3);
    assert!(
        at(&flash, x, y)[0] > at(&calm, x, y)[0] + 20,
        "the flash is brighter"
    );

    // fade: appear 0 draws nothing, 0.5 is in between
    h.set(&vec![""; 8], "", Some(3), false);
    h.set_appear(0.0);
    let none = h.render();
    assert!(none.iter().all(|p| p[3] == 0), "appear 0 is invisible");
    h.set_appear(0.5);
    let half = at(&h.render(), x, y)[3];
    assert!((115..=140).contains(&half), "half faded in: {half}");
    h.set_appear(1.0);

    // labels: the text is drawn (ink pixels in the slice), the empty centre says its title
    h.set(&names[..], "Tools", None, false);
    let with = h.render();
    if let Some(d) = &dir {
        png(d, "labels-8-none", &with);
    }
    assert_ne!(
        fnv(&with),
        hashes.iter().find(|x| x.0 == 8 && x.1.is_none()).unwrap().2,
        "labels change the picture"
    );
    let (lx, ly) = mid(8, 0);
    let bright = (0..40)
        .flat_map(|dy| (0..60).map(move |dx| (dx, dy)))
        .filter(|(dx, dy)| {
            let p = at(&with, lx - 30.0 + *dx as f32, ly - 20.0 + *dy as f32);
            p[0] > 150 && p[1] > 150
        })
        .count();
    assert!(
        bright > 15,
        "the label of slice 0 is drawn: {bright} bright pixels"
    );
    h.set(&names[..], "Tools", Some(5), false);
    let sel = h.render();
    if let Some(d) = &dir {
        png(d, "labels-8-sel5", &sel);
    }
}
