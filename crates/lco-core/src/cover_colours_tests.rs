//! The two colours of a cover, on pictures made here.
//! SPDX-License-Identifier: GPL-3.0-only
use super::*;

/// a picture of upright bands: how many tenths of the width, and the colour
fn bands(w: usize, h: usize, l: &[(usize, [u8; 4])]) -> Vec<u8> {
    let mut row = vec![];
    for (tenths, c) in l {
        for _ in 0..w * tenths / 10 {
            row.extend_from_slice(c);
        }
    }
    assert_eq!(row.len(), w * 4);
    row.repeat(h)
}

fn hue(c: Rgb) -> f32 {
    hsv(c.map(|v| f32::from(v) / 255.0)).0
}

fn near(a: f32, b: f32) -> bool {
    let d = (a - b).rem_euclid(360.0);
    d.min(360.0 - d) < 12.0
}

fn light(c: Rgb) -> u32 {
    c.iter().map(|&v| u32::from(v)).sum::<u32>() / 3
}

#[test]
fn the_colour_that_covers_most_and_the_next_one() {
    // night blue, a red coat, grey stone
    let p = bands(
        200,
        300,
        &[
            (5, [30, 50, 160, 255]),
            (2, [190, 30, 30, 255]),
            (3, [120, 120, 120, 255]),
        ],
    );
    let [a, b] = cover_colours(&p, 200, 300).unwrap();
    assert!(near(hue(a), 231.0), "{a:?}");
    assert!(near(hue(b), 0.0), "{b:?}");
}

#[test]
fn a_red_on_both_sides_of_zero_is_one_colour() {
    let p = bands(
        100,
        100,
        &[
            (3, [200, 30, 45, 255]),
            (3, [200, 45, 30, 255]),
            (4, [40, 160, 60, 255]),
        ],
    );
    let [a, b] = cover_colours(&p, 100, 100).unwrap();
    assert!(near(hue(a), 0.0), "{a:?}");
    assert!(near(hue(b), 130.0), "{b:?}");
}

#[test]
fn one_colour_gets_a_light_or_a_dark_beside_it() {
    let one = |c: [u8; 4]| cover_colours(&bands(40, 40, &[(10, c)]), 40, 40).unwrap();
    let [a, b] = one([20, 30, 90, 255]);
    assert!(light(b) > light(a) + 80, "{a:?} {b:?}");
    let [a, b] = one([250, 230, 90, 255]);
    assert!(light(b) + 80 < light(a), "{a:?} {b:?}");
    // black, white and grey: a cloth can be seen, and its second colour on it
    for v in [0, 128, 255] {
        let [a, b] = one([v, v, v, 255]);
        assert!(a.iter().all(|&x| (80..=225).contains(&x)), "{v}: {a:?}");
        assert!(light(a).abs_diff(light(b)) > 60, "{v}: {a:?} {b:?}");
    }
    // the game's own colour, when there is no picture
    let [a, b] = from_one([242, 109, 120]);
    assert!(near(hue(a), 355.0), "{a:?}");
    assert!(light(a).abs_diff(light(b)) > 60, "{a:?} {b:?}");
}

#[test]
fn a_picture_with_nothing_in_it() {
    assert_eq!(cover_colours(&[], 0, 0), None);
    assert_eq!(cover_colours(&[0; 16], 4, 4), None, "too short");
    assert_eq!(cover_colours(&[9; 4], usize::MAX, 4), None);
    let clear = bands(10, 10, &[(10, [200, 0, 0, 0])]);
    assert_eq!(cover_colours(&clear, 10, 10), None, "seen through");
    assert!(cover_colours(&[200, 0, 0, 255], 1, 1).is_some());
}

/// Two dark or two dull colours on opposite sides of the circle look the same on a tee: the emblem would be gone.
#[test]
fn the_second_colour_is_always_seen_on_the_first() {
    let levels = [0u8, 40, 80, 130, 190, 255];
    let all: Vec<[u8; 4]> = (0..216)
        .map(|i| [levels[i / 36], levels[i / 6 % 6], levels[i % 6], 255])
        .collect();
    for &one in &all {
        for &two in &all {
            let p = bands(10, 4, &[(6, one), (4, two)]);
            let [a, b] = cover_colours(&p, 10, 4).unwrap();
            let apart: i32 = (0..3)
                .map(|i| (i32::from(a[i]) - i32::from(b[i])).pow(2))
                .sum();
            assert!(apart >= 85 * 85, "{one:?} and {two:?}: {a:?} on {b:?}");
        }
    }
    // a dark blue cover with a dark green on it: a light star, not a dark one
    let p = bands(10, 4, &[(6, [20, 30, 60, 255]), (4, [24, 60, 30, 255])]);
    let [a, b] = cover_colours(&p, 10, 4).unwrap();
    assert!(light(b) > light(a) + 100, "{a:?} on {b:?}");
}
