use super::*;

#[test]
fn a_row_set_has_the_tile_and_cover_but_no_made_blur_while_a_full_set_has_one() {
    let mut px = SharedPixelBuffer::<Rgba8Pixel>::new(64, 96);
    px.make_mut_slice().fill(Rgba8Pixel {
        r: 200,
        g: 40,
        b: 40,
        a: 255,
    });
    let cover = Image::from_rgba8(px);
    let b = MediaBuilder {
        cover: Some(cover),
        ..Default::default()
    };
    let row = b.clone().build_row("k");
    assert!(row.has_cover && !row.tile_generated && !row.has_hero_blur);
    let full = b.build("k");
    assert!(
        full.has_hero_blur,
        "a full set still makes the blurred copy"
    );
    assert_eq!(row.cover.size(), full.cover.size());
    assert_eq!(row.tile.size(), full.tile.size());
}

#[test]
fn generated_tile_is_deterministic_and_nonempty() {
    let a = generated_tile_pixels("g1-abc");
    let b = generated_tile_pixels("g1-abc");
    assert_eq!((a.width(), a.height()), (TILE_W, TILE_H));
    assert_eq!(a.as_bytes(), b.as_bytes());
    // keys spread over many variants, and a variant is one shared image
    let variants: std::collections::HashSet<u32> = (0..500)
        .map(|i| variant_of(&format!("g1-{i:016x}")))
        .collect();
    assert!(
        variants.len() > 100,
        "only {} variants for 500 keys",
        variants.len()
    );
    let (x, y) = (generated_tile("same"), generated_tile("same"));
    assert_eq!(x.size(), y.size());
    assert!(!is_empty(&generated_tile("k")));
}

#[test]
fn builder_always_sets_tile_and_honest_flags() {
    let m = MediaBuilder::default().build("k1");
    assert!(!is_empty(&m.tile));
    assert!(!m.has_cover && !m.has_hero && !m.has_logo && !m.has_accent);
    assert_eq!(m.cover_aspect, 0.0);
    // an empty image given counts as not given
    let m = MediaBuilder {
        cover: Some(Image::default()),
        ..Default::default()
    }
    .build("k1");
    assert!(!m.has_cover);
}

#[test]
fn tile_prefers_cover_over_hero_and_reports_aspect() {
    let cover = Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::new(60, 90));
    let hero = Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::new(160, 90));
    let m = MediaBuilder {
        cover: Some(cover),
        hero: Some(hero),
        accent: Some(Color::from_rgb_u8(1, 2, 3)),
        ..Default::default()
    }
    .build("k");
    assert_eq!(m.tile.size().width, 60);
    assert!(m.has_cover && m.has_hero && m.has_accent);
    assert!((m.cover_aspect - 0.6667).abs() < 0.01);
    let m = MediaBuilder {
        hero: Some(Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::new(
            160, 90,
        ))),
        ..Default::default()
    }
    .build("k");
    assert_eq!(m.tile.size().width, 160);
}

fn solid(w: u32, h: u32) -> Image {
    let mut b = SharedPixelBuffer::<Rgba8Pixel>::new(w, h);
    for (i, p) in b.make_mut_slice().iter_mut().enumerate() {
        let v = if (i as u32 % w + i as u32 / w).is_multiple_of(2) {
            255
        } else {
            0
        };
        *p = Rgba8Pixel {
            r: v,
            g: 80,
            b: 200 - v / 2,
            a: 255,
        };
    }
    Image::from_rgba8(b)
}

#[test]
fn a_placeholder_smaller_than_the_minimum_is_not_art() {
    let m = MediaBuilder {
        cover: Some(solid(1, 1)),
        hero: Some(solid(MIN_SIDE - 1, 200)),
        ..Default::default()
    }
    .build("k");
    assert!(!m.has_cover && !m.has_hero && m.tile_generated && !m.has_hero_blur);
    assert!(is_empty(&m.cover) && is_empty(&m.hero));
    let m = MediaBuilder {
        cover: Some(solid(MIN_SIDE, MIN_SIDE)),
        ..Default::default()
    }
    .build("k");
    assert!(m.has_cover && !m.tile_generated);
}

#[test]
fn huge_art_is_scaled_down_keeping_its_aspect() {
    let big = solid(MAX_SIDE * 2, MAX_SIDE);
    let m = MediaBuilder {
        hero: Some(big),
        ..Default::default()
    }
    .build("k");
    let s = m.hero.size();
    assert_eq!((s.width, s.height), (MAX_SIDE, MAX_SIDE / 2));
    // art within the limit is untouched
    let ok = solid(300, 200);
    assert_eq!(downscale(&ok, MAX_SIDE).size(), ok.size());
}

#[test]
fn a_hero_gets_a_small_blurred_copy_and_a_given_one_is_kept() {
    let m = MediaBuilder {
        hero: Some(solid(400, 225)),
        ..Default::default()
    }
    .build("k");
    assert!(m.has_hero_blur);
    let s = m.hero_blur.size();
    assert!(s.width <= BLUR_SIDE && s.height <= BLUR_SIDE && s.width > 0);
    // blurred: neighbouring pixels of a checker pattern are no longer 0/255 apart
    let px = m.hero_blur.to_rgba8().unwrap();
    let p = px.as_slice();
    let mid = (s.height / 2 * s.width + s.width / 2) as usize;
    assert!(
        p[mid].r.abs_diff(p[mid + 1].r) < 100,
        "still sharp: {:?} {:?}",
        p[mid],
        p[mid + 1]
    );
    // no hero, no cover: no blur and the flag says so
    let m = MediaBuilder::default().build("k");
    assert!(!m.has_hero_blur && is_empty(&m.hero_blur));
    // a given blur is kept as given
    let given = solid(20, 12);
    let m = MediaBuilder {
        hero: Some(solid(400, 225)),
        hero_blur: Some(given),
        ..Default::default()
    }
    .build("k");
    assert_eq!(m.hero_blur.size().width, 20);
}

#[test]
fn game_new_has_the_generated_tile_and_apply_media_replaces_it() {
    use crate::mirror::Game;
    let mut g = Game::new("g1-x", "X");
    assert!(!is_empty(&g.tile) && g.tile_generated && !g.has_cover);
    let m = MediaBuilder {
        cover: Some(solid(60, 90)),
        ..Default::default()
    }
    .build("g1-x");
    g.apply_media(&m);
    assert!(g.has_cover && !g.tile_generated);
    assert_eq!(g.tile.size().width, 60);
    assert_eq!(g.cover.size().width, 60);
    // an art-less row keeps a generated tile and says so
    g.apply_media(&MediaBuilder::default().build("g1-x"));
    assert!(g.tile_generated && !g.has_cover && !is_empty(&g.tile));
}
