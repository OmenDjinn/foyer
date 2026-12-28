use super::*;

/// A screen of 1000 by 500 where a logo may reach down to 300, the usual place starts at x 100 and ends at y 250, and the
/// picture has 1 pixel to a unit. The logo picture of 320 by 220 is a logo of 200 by 100 (the 60-pixel edge goes).
fn frame() -> Frame {
    Frame {
        w: 1000.0,
        h: 500.0,
        room: 300.0,
        left: 100.0,
        low: 250.0,
        unit: 1.0,
        px: 1.0,
    }
}
const IW: i64 = 320;
const IH: i64 = 220;

fn at(x: f64, y: f64, size: f64) -> Place {
    Place {
        pin: 0,
        x,
        y,
        ax: 0.5,
        ay: 0.5,
        size,
    }
}

fn sp(x: f64, y: f64, w: f64, h: f64) -> Spot {
    Spot {
        x,
        y,
        width: w,
        height: h,
        scale: 1.0,
    }
}

#[test]
fn the_usual_place_starts_at_left_and_ends_at_low() {
    let s = spot(Place::USUAL, IW, IH, &frame());
    assert_eq!(s, sp(100.0, 150.0, 200.0, 100.0));
}

#[test]
fn a_place_is_held_by_its_point() {
    let s = spot(at(0.5, 0.5, 1.0), IW, IH, &frame());
    // 0.5 * 1000 - 200 * 0.5; 0.5 * 500 - 100 * 0.5
    assert_eq!((s.x, s.y), (400.0, 200.0));
    let mut p = at(0.5, 0.5, 1.0);
    p.ax = 0.0;
    p.ay = 1.0;
    let s = spot(p, IW, IH, &frame());
    assert_eq!((s.x, s.y), (500.0, 150.0));
}

#[test]
fn a_logo_never_leaves_the_picture() {
    let f = frame();
    assert_eq!(spot(at(0.0, 0.0, 1.0), IW, IH, &f).x, 0.0);
    assert_eq!(spot(at(0.0, 0.0, 1.0), IW, IH, &f).y, 0.0);
    // the right edge: 1000 - 200
    assert_eq!(spot(at(1.0, 0.5, 1.0), IW, IH, &f).x, 800.0);
    // the lowest it may reach is `room`: 300 - 100
    assert_eq!(spot(at(0.5, 1.0, 1.0), IW, IH, &f).y, 200.0);
}

#[test]
fn a_big_size_is_cut_to_what_fits() {
    let f = frame();
    let s = spot(at(0.5, 0.5, 5.0), IW, IH, &f);
    // across it could grow to 0.96 * 1000 / 200 = 4.8, down to 0.96 * 300 / 100 = 2.88
    assert_eq!(s.scale, 0.96 * 300.0 / 100.0);
    assert_eq!(s.width, 200.0 * s.scale);
    assert_eq!(s.height, 100.0 * s.scale);
    assert_eq!(spot(at(0.5, 0.5, 0.5), IW, IH, &f).scale, 0.5);
}

#[test]
fn a_picture_smaller_than_its_edge_is_one_unit() {
    let f = Frame {
        unit: 2.0,
        ..frame()
    };
    let s = spot(Place::USUAL, 100, 120, &f);
    assert_eq!((s.width, s.height), (2.0, 2.0));
    let s = spot(Place::USUAL, 0, 0, &f);
    assert_eq!((s.width, s.height), (2.0, 2.0));
}

#[test]
fn line_x_by_each_threshold() {
    let f = frame();
    // the middle: |(x + 100) / 1000 - 0.5| < 0.02, from x 300 (0.4 is 0.1 away: no) to x 400 (middle)
    assert_eq!(line_x(&sp(400.0, 0.0, 200.0, 100.0), &f), 0.5);
    assert_eq!(line_x(&sp(305.0, 0.0, 200.0, 100.0), &f), 0.0);
    // 0.02 away is not near (strictly less than): centre 520 -> x 420 stays 0.5 by the later tests, so look at x 300
    assert_eq!(line_x(&sp(359.0, 0.0, 200.0, 100.0), &f), 0.0);
    assert_eq!(line_x(&sp(360.0, 0.0, 200.0, 100.0), &f), 0.5);
    // right edge past 0.9 * 1000
    assert_eq!(line_x(&sp(700.0, 0.0, 200.0, 100.0), &f), 0.5);
    assert_eq!(line_x(&sp(701.0, 0.0, 200.0, 100.0), &f), 1.0);
    // the middle wins before the sides
    assert_eq!(line_x(&sp(0.0, 0.0, 1000.0, 100.0), &f), 0.5);
}

#[test]
fn line_y_by_each_threshold() {
    let f = frame();
    // low - 0.06 * 500 = 220: bottom edge past it
    assert_eq!(line_y(&sp(0.0, 121.0, 200.0, 100.0), &f), 1.0);
    assert_eq!(line_y(&sp(0.0, 120.0, 200.0, 100.0), &f), 0.5);
    // top edge above 0.08 * 500 = 40
    assert_eq!(line_y(&sp(0.0, 39.0, 200.0, 100.0), &f), 0.0);
    assert_eq!(line_y(&sp(0.0, 40.0, 200.0, 100.0), &f), 0.5);
}

/// Equal but for the last bits of an f64 sum.
fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-12
}

fn opened() -> Draft {
    Draft::open(false, (0.5, 0.5, 1.0), Place::USUAL)
}

#[test]
fn open_reads_the_places_and_clears_the_mode() {
    let d = Draft::open(true, (0.25, 0.5, 1.5), at(0.125, 0.75, 0.5));
    assert!(d.own && !d.all);
    assert_eq!((d.x, d.y, d.size), (0.25, 0.5, 1.5));
    assert_eq!(
        (d.pin, d.all_x, d.all_y, d.all_ax, d.all_ay, d.all_size),
        (0, 0.125, 0.75, 0.5, 0.5, 0.5)
    );
    assert_eq!((d.held, d.owed), (0, 0));
}

#[test]
fn now_is_the_place_of_all_unless_the_game_has_its_own() {
    let mut d = Draft::open(true, (0.25, 0.5, 1.5), at(0.125, 0.75, 0.5));
    // own, game mode: its own place, held by its middle
    assert_eq!(d.now(), at(0.25, 0.5, 1.5));
    d.all = true;
    assert_eq!(d.now(), at(0.125, 0.75, 0.5));
    d.all = false;
    d.own = false;
    assert_eq!(d.now(), at(0.125, 0.75, 0.5));
}

#[test]
fn line_is_the_corner_while_pinned_else_the_anchor() {
    let mut d = opened();
    assert_eq!(d.line(), (0.0, 1.0));
    d.pin = 0;
    d.all_ax = 0.5;
    d.all_ay = 0.0;
    assert_eq!(d.line(), (0.5, 0.0));
}

#[test]
fn a_shift_in_game_mode_takes_a_place_of_its_own_first() {
    let f = frame();
    let mut d = opened();
    d.shift(10.0, -20.0, IW, IH, &f);
    // the usual place was (100, 150): centre (200, 200) -> moved to (210, 180); as parts of 1000 by 500
    assert!(d.own);
    assert_eq!((d.x, d.y, d.size), (0.21, 0.36, 1.0));
    // the place of all games stays the usual one
    assert_eq!(d.pin, 1);
    assert_eq!((d.all_x, d.all_y, d.all_size), (0.5, 0.5, 1.0));
}

#[test]
fn a_shift_keeps_the_logo_in_the_picture() {
    let f = frame();
    let mut d = opened();
    d.shift(-5000.0, 5000.0, IW, IH, &f);
    // left edge 0 -> centre 100; the lowest: top 200 -> centre 250
    assert_eq!((d.x, d.y), (0.1, 0.5));
}

#[test]
fn a_shift_in_all_mode_lines_up_by_what_the_place_is_near() {
    let f = frame();
    let mut d = opened();
    d.all = true;
    // from the usual place (pin 1) along x only: the other axis keeps its corner (ay 1)
    d.shift(10.0, 0.0, IW, IH, &f);
    // spot (110, 150): x 110 < 360 -> ax 0, all-x = 110 / 1000; pin 1 and dy == 0 -> ay 1, all-y = (150 + 100) / 500
    assert_eq!(d.pin, 0);
    assert_eq!((d.all_ax, d.all_ay), (0.0, 1.0));
    assert_eq!((d.all_x, d.all_y), (0.11, 0.5));
    // the game's own place is not touched
    assert!(!d.own);
    // along y only now: x keeps its anchor (pin 0, dx 0, so it is not recomputed)
    let (ax, x) = (d.all_ax, d.all_x);
    d.shift(0.0, -60.0, IW, IH, &f);
    assert_eq!((d.all_ax, d.all_x), (ax, x));
    // the spot is now at y 90..190: 190 > 220 no; 90 < 40 no -> 0.5
    assert_eq!(d.all_ay, 0.5);
    assert_eq!(d.all_y, (90.0 + 100.0 * 0.5) / 500.0);
}

#[test]
fn a_shift_in_all_mode_with_dy_only_from_the_pin_keeps_ax_zero() {
    let f = frame();
    let mut d = opened();
    d.all = true;
    d.shift(0.0, -10.0, IW, IH, &f);
    // pin 1 and dx == 0: ax 0, x of the left edge; y by line_y: 140 + 100 = 240 > 220 -> 1
    assert_eq!((d.all_ax, d.all_ay), (0.0, 1.0));
    assert_eq!(d.all_x, 0.1);
    assert_eq!(d.all_y, (140.0 + 100.0) / 500.0);
    assert_eq!(d.pin, 0);
}

#[test]
fn grow_rounds_to_a_hundredth_and_clamps() {
    let f = frame();
    let mut d = opened();
    // 0.999 + 0.1 = 1.099 -> 1.1
    d.all = true;
    d.all_size = 0.999;
    assert!(d.grow(0.1, IW, IH, &f));
    assert_eq!(d.all_size, 1.1);
    // the smallest: a first step stores an exact 0.3, then there is nothing left to take
    d.all_size = 0.31;
    assert!(d.grow(-0.1, IW, IH, &f));
    assert_eq!(d.all_size, 0.3);
    assert!(!d.grow(-0.1, IW, IH, &f));
    assert_eq!(d.all_size, 0.3);
    // 2 is the most, but a logo of this picture fits only 2.88 across and down: 2 it is
    d.all_size = 1.95;
    assert!(d.grow(0.1, IW, IH, &f));
    assert_eq!(d.all_size, 2.0);
    assert!(!d.grow(0.1, IW, IH, &f));
}

#[test]
fn grow_in_game_mode_takes_a_place_of_its_own_with_the_new_size() {
    let f = frame();
    let mut d = opened();
    assert!(d.grow(0.1, IW, IH, &f));
    assert!(d.own);
    assert_eq!(d.size, 1.1);
    // taken where the logo was: the usual place, centre (200, 200)
    assert_eq!((d.x, d.y), (0.2, 0.4));
    assert_eq!(d.all_size, 1.0);
}

#[test]
fn grow_is_from_what_is_drawn_not_what_was_asked() {
    // a size asked for that does not fit is drawn smaller: the next step starts from the drawn one
    let f = frame();
    let mut d = opened();
    d.all = true;
    d.pin = 0;
    d.all_size = 2.0;
    let big = Frame { room: 150.0, ..f };
    // 0.96 * 150 / 100 = 1.44 is all that fits
    assert!(d.grow(-0.02, IW, IH, &big));
    assert_eq!(d.all_size, 1.42);
}

#[test]
fn a_press_of_the_pad_moves_two_pixels() {
    let f = frame();
    let mut d = opened();
    d.pad(1, 0, false, IW, IH, &f);
    assert_eq!((d.x, d.y), (0.202, 0.4));
    d.pad(0, -1, false, IW, IH, &f);
    assert_eq!((d.x, d.y), (0.202, 0.396));
    assert_eq!(d.held, 0);
    assert!(!d.gliding());
}

#[test]
fn a_held_pad_speeds_up_to_twelve_and_glides_over_six_frames() {
    let f = frame();
    let mut d = opened();
    d.pad(1, 0, true, IW, IH, &f);
    // repeat 1: (4 + 1 * 4) = 8 px over 6 frames
    assert_eq!((d.held, d.owed, d.owed_x, d.owed_y), (1, 6, 8.0, 0.0));
    // nothing moved yet
    assert!(!d.own);
    assert!(d.gliding());
    for _ in 0..12 {
        d.pad(-1, 1, true, IW, IH, &f);
    }
    assert_eq!(d.held, 12);
    assert_eq!((d.owed_x, d.owed_y), (-52.0, 52.0));
}

#[test]
fn the_glide_sums_to_what_is_owed_in_six_ticks() {
    let f = frame();
    let mut d = opened();
    d.pad(1, 0, true, IW, IH, &f);
    for k in 0..6 {
        assert!(d.gliding(), "tick {k}");
        d.glide(IW, IH, &f);
    }
    assert!(!d.gliding());
    assert_eq!(d.owed_x, 0.0);
    // 8 px in all: centre 200 -> 208
    assert!(near(d.x, 0.208));
    // a glide with nothing owed does nothing
    let before = d;
    d.glide(IW, IH, &f);
    assert_eq!(d, before);
}

#[test]
fn an_owed_rest_is_applied_first_by_the_next_press() {
    let f = frame();
    let mut d = opened();
    d.pad(1, 0, true, IW, IH, &f);
    d.glide(IW, IH, &f);
    d.glide(IW, IH, &f);
    // 8 owed over 6: 2 ticks of 8/6 and 7/5 leave 8 - 8/6 - 6.666../5 ... what is left goes with the next press
    let left = d.owed_x;
    let x0 = d.x;
    d.pad(0, 1, false, IW, IH, &f);
    assert_eq!(d.owed, 0);
    assert!(d.x > x0);
    assert!((d.x - (x0 + left / 1000.0)).abs() < 1e-6);
    assert_eq!(d.held, 0);
}

#[test]
fn the_stick_moves_by_a_curve_of_its_distance() {
    let f = Frame { px: 2.0, ..frame() };
    let mut d = opened();
    // full right: 1 * 1 * 9 * 2 = 18 px
    d.stick(1.0, 0.0, IW, IH, &f);
    assert!((d.x - (200.0 + 18.0) / 1000.0).abs() < 1e-6);
    // half left: -0.5 * 0.5 * 9 * 2 = -4.5 px (the sign stays)
    let x = d.x;
    d.stick(-0.5, 0.0, IW, IH, &f);
    assert!((d.x - (x - 4.5 / 1000.0)).abs() < 1e-6);
}

#[test]
fn reset_forgets_the_own_place_or_the_place_of_all() {
    let mut d = Draft::open(true, (0.25, 0.5, 1.5), at(0.125, 0.75, 0.5));
    d.owed = 3;
    d.reset();
    assert!(!d.own);
    assert_eq!(d.owed, 0);
    // the place of all games is not touched in game mode
    assert_eq!((d.pin, d.all_size), (0, 0.5));
    d.toggle();
    d.reset();
    assert_eq!((d.pin, d.all_size), (1, 1.0));
}

#[test]
fn toggle_swaps_the_mode_and_stops_the_glide() {
    let mut d = opened();
    d.owed = 4;
    d.toggle();
    assert!(d.all);
    assert_eq!(d.owed, 0);
    d.toggle();
    assert!(!d.all);
}

#[test]
fn save_writes_the_own_place_then_the_place_of_all() {
    let mut d = Draft::open(true, (0.25, 0.5, 1.5), at(0.125, 0.75, 0.5));
    let p = d.save_plan();
    assert_eq!(p.own, Some((0.25, 0.5, 1.5)));
    assert_eq!(p.all, at(0.125, 0.75, 0.5));
    d.reset();
    assert_eq!(d.save_plan().own, None);
}

#[test]
fn the_size_shown_is_the_size_drawn() {
    let f = frame();
    let mut d = opened();
    d.all = true;
    d.pin = 0;
    d.all_size = 5.0;
    assert_eq!(d.shown(IW, IH, &f).scale, 0.96 * 300.0 / 100.0);
}

#[test]
fn grow_straight_after_open_at_the_smallest_size_says_not_changed() {
    let f = frame();
    // the host answers the place as an f64 and the theme kept it as one: 0.3 is the 0.3 the clamp gives, so the first
    // press already has nothing to take (no click)
    let mut d = Draft::open(false, (0.5, 0.5, 1.0), at(0.5, 0.5, 0.3));
    d.all = true;
    assert_eq!(d.all_size, 0.3);
    assert!(!d.grow(-0.1, IW, IH, &f));
    assert_eq!(d.all_size, 0.3);
}

#[test]
fn grow_after_a_grow_at_the_smallest_size_says_not_changed() {
    let f = frame();
    let mut d = opened();
    d.all = true;
    d.all_size = 0.3;
    assert!(!d.grow(-0.1, IW, IH, &f));
    assert_eq!(d.all_size, 0.3);
}

#[test]
fn round_and_abs_run_on_an_f32_as_the_interpreter_does() {
    // 0.285 * 100 is 28.499999999999996 in f64, but 28.5 as an f32: up it goes
    assert_eq!(math_round(28.499999999999996), 29.0);
    assert_eq!(math_round(-2.5), -3.0);
    assert_eq!(math_round(0.49), 0.0);
    // 0.52 - 0.5 is 0.020000000000000018 in f64, a little under 0.02 as an f32
    assert!(math_abs(-0.020000000000000018) < 0.02);
    assert_eq!(math_abs(-1.5), 1.5);
}

#[test]
fn grow_on_the_edge_of_a_hundredth_rounds_as_the_theme_did() {
    let f = frame();
    let mut d = opened();
    d.all = true;
    // (0.345 + 0.1) * 100 = 44.49999999999999 in f64: f64 rounding would give 0.44
    d.all_size = 0.345;
    assert!(d.grow(0.1, IW, IH, &f));
    assert_eq!(d.all_size, 0.45);
}

#[test]
fn line_x_near_the_middle_by_an_f32() {
    let f = frame();
    // the middle at 520 of 1000 (0.020000000000000018 away in f64) counts as near, though x 320 is near the left side
    assert_eq!(line_x(&sp(320.0, 0.0, 400.0, 100.0), &f), 0.5);
}

#[test]
fn close_goes_back_to_the_game_with_nothing_held_or_owed() {
    let f = frame();
    let mut d = opened();
    d.toggle();
    d.pad(1, 0, true, IW, IH, &f);
    assert!(d.all && d.gliding());
    let before = (d.x, d.y, d.size, d.all_x, d.all_y, d.all_size);
    d.close();
    assert!(!d.all && !d.gliding());
    assert_eq!((d.held, d.owed), (0, 0));
    // the places stay as they were
    assert_eq!(before, (d.x, d.y, d.size, d.all_x, d.all_y, d.all_size));
}
