use super::*;
use serde_json::json;

fn raw(l: &[(&str, &str)]) -> BTreeMap<String, Json> {
    l.iter().map(|(k, v)| (k.to_string(), json!(v))).collect()
}
fn above(l: &[(&str, &str)]) -> BTreeMap<String, InheritedValue> {
    l.iter()
        .map(|(k, v)| {
            (
                k.to_string(),
                InheritedValue {
                    value: json!(v),
                    source: "global".into(),
                },
            )
        })
        .collect()
}
fn list(own: &[(&str, &str)], up: &[(&str, &str)]) -> (Vec<Var>, BTreeMap<String, Json>) {
    let r = raw(own);
    (vars(&r, &above(up), &BTreeMap::new()), r)
}
fn written(l: &[Var], r: &BTreeMap<String, Json>) -> BTreeMap<String, Json> {
    env_now(l, r).unwrap_or_else(|| r.clone())
}

#[test]
fn the_rows_follow_the_state() {
    let (l, _) = list(&[], &[]);
    assert_eq!(row_ids(false, &l), ["pm-missing"]);
    assert_eq!(row_ids(true, &l), ["pm-on"], "off: one switch");
    let (l, _) = list(&[("PRESENTMON_LAYER", "1")], &[]);
    let ids = row_ids(true, &l);
    assert!(ids.contains(&"pm-cap") && ids.contains(&"pm-record"));
    assert!(
        !ids.contains(&"pm-fps") && !ids.contains(&"pm-sync"),
        "no cap"
    );
    let (l, _) = list(
        &[("PRESENTMON_LAYER", "1"), ("PRESENTMON_FPS_CAP", "60")],
        &[],
    );
    let ids = row_ids(true, &l);
    assert!(ids.contains(&"pm-fps") && ids.contains(&"pm-sync") && ids.contains(&"pm-gap"));
    assert!(ids.contains(&"pm-fg") && ids.contains(&"pm-fg-layer"));
    let (l, _) = list(
        &[("PRESENTMON_LAYER", "1"), ("PRESENTMON_FPS_CAP", "auto")],
        &[],
    );
    let ids = row_ids(true, &l);
    assert!(!ids.contains(&"pm-fps"), "auto has no number");
    assert!(ids.contains(&"pm-sync") && ids.contains(&"pm-reflex"));
    assert_eq!(
        row_ids(false, &l),
        ["pm-missing"],
        "no layer: nothing to set"
    );
}

#[test]
fn every_row_writes_its_variable() {
    let (mut l, r) = list(&[], &[]);
    on_set(&mut l, true);
    assert_eq!(written(&l, &r), raw(&[("PRESENTMON_LAYER", "1")]));
    cap_set(&mut l, 1, 141);
    assert_eq!(fps(&l), Some(141));
    assert_eq!(cap(&l), 1);
    cap_set(&mut l, 2, 141);
    assert_eq!(cap(&l), 2);
    assert_eq!(var_on(&l, CAP), Some("auto"));
    sync_set(&mut l, 2);
    assert_eq!(var_on(&l, PLACE), Some("front"));
    reflex_set(&mut l, false);
    assert_eq!(var_on(&l, REFLEX), Some("0"));
    gap_set(&mut l, Some(500));
    assert_eq!(var_on(&l, GAP), Some("500"));
    fg_set(&mut l, 3);
    assert_eq!(var_on(&l, FG), Some("3"));
    fg_layer_set(&mut l, 1);
    assert_eq!(var_on(&l, FG_LAYER), Some("above"));
    assert!(!overlay(&l), "hidden until it is asked for");
    overlay_set(&mut l, true);
    assert_eq!(var_on(&l, OVERLAY), Some("1"));
    assert!(overlay(&l));
    corner_set(&mut l, 3);
    assert_eq!(var_on(&l, CORNER), Some("bottom-right"));
    scale_set(&mut l, Some(1.5));
    assert_eq!(var_on(&l, SCALE), Some("1.5"));
    record_set(&mut l, false);
    assert_eq!(var_on(&l, RECORD), Some("0"));
    // back to the defaults: nothing is left in the file
    reflex_set(&mut l, true);
    gap_set(&mut l, None);
    fg_set(&mut l, 0);
    fg_layer_set(&mut l, 0);
    overlay_set(&mut l, false);
    corner_set(&mut l, 0);
    scale_set(&mut l, None);
    record_set(&mut l, true);
    sync_set(&mut l, 0);
    cap_set(&mut l, 0, 141);
    assert_eq!(written(&l, &r), raw(&[("PRESENTMON_LAYER", "1")]));
}

#[test]
fn a_default_over_a_level_above_is_written_out() {
    // the global options turn everything on; the game wants the layer off, the overlay off, the cap gone
    let up = [
        ("PRESENTMON_LAYER", "1"),
        ("PRESENTMON_FPS_CAP", "90"),
        ("PRESENTMON_OVERLAY", "0"),
        ("PRESENTMON_CAP_REFLEX", "0"),
        ("PRESENTMON_CAP_COMPOSITOR_GAP_US", "700"),
        ("PRESENTMON_OVERLAY_POSITION", "bottom-left"),
        ("PRESENTMON_OVERLAY_SCALE", "2"),
        ("PRESENTMON_CAP_PLACEMENT", "front"),
        ("PRESENTMON_CAP_FG", "2"),
        ("PRESENTMON_CAP_FG_LAYOUT", "above"),
        ("LCO_PRESENTMON_RECORD", "0"),
    ];
    let (mut l, r) = list(&[], &up);
    assert!(!on(&l) || on(&l), "read without panic");
    on_set(&mut l, false);
    cap_set(&mut l, 0, 141);
    overlay_set(&mut l, true);
    reflex_set(&mut l, true);
    gap_set(&mut l, None);
    corner_set(&mut l, 0);
    scale_set(&mut l, None);
    sync_set(&mut l, 0);
    assert_eq!((fg(&l), fg_layer(&l)), (2, 1), "read from the level above");
    fg_set(&mut l, 0);
    fg_layer_set(&mut l, 0);
    record_set(&mut l, true);
    let w = written(&l, &r);
    assert_eq!(
        w,
        raw(&[
            ("PRESENTMON_LAYER", "0"),
            ("PRESENTMON_FPS_CAP", "off"),
            ("PRESENTMON_OVERLAY", "1"),
            ("PRESENTMON_CAP_REFLEX", "1"),
            ("PRESENTMON_CAP_COMPOSITOR_GAP_US", "0"),
            ("PRESENTMON_OVERLAY_POSITION", "top-left"),
            ("PRESENTMON_OVERLAY_SCALE", "0"),
            ("PRESENTMON_CAP_PLACEMENT", "async"),
            ("PRESENTMON_CAP_FG", "auto"),
            ("PRESENTMON_CAP_FG_LAYOUT", "auto"),
            ("LCO_PRESENTMON_RECORD", "1"),
        ]),
        "each default is written over the level above"
    );
}

#[test]
fn the_frame_rate_steps_through_the_presets() {
    assert_eq!(fps_step(60, 1.0), 72);
    assert_eq!(fps_step(60, -1.0), 50);
    let up = fps_step(141, 1.0);
    assert!(up > 141);
    let down = fps_step(141, -1.0);
    assert!(down < 141);
    assert_eq!(fps_step(1, -1.0), 1, "the low end stays");
    assert_eq!(fps_step(10000, 1.0), 10000, "the high end stays");
    // stepping all the way up and down never leaves the range
    let mut n = 1;
    for _ in 0..100 {
        n = fps_step(n, 1.0);
    }
    let top = n;
    for _ in 0..100 {
        n = fps_step(n, -1.0);
    }
    assert!(top >= 240 && n == PRESETS[0]);
    assert_eq!(default_fps(Some(144.0)), 138);
    assert_eq!(default_fps(Some(60.0)), 59);
    assert_eq!(default_fps(None), 141);
}

#[test]
fn typed_limits_are_checked() {
    assert_eq!(typed_number("pm-fps", " 75 "), Ok(75));
    assert!(typed_number("pm-fps", "0").is_err());
    assert!(typed_number("pm-fps", "10001").is_err());
    assert!(typed_number("pm-fps", "fast").is_err());
    assert_eq!(typed_number("pm-gap", "0"), Ok(0));
    assert_eq!(typed_number("pm-gap", "3000"), Ok(3000));
    assert!(typed_number("pm-gap", "3001").is_err());
    let (mut l, _) = list(&[("PRESENTMON_LAYER", "1")], &[]);
    fps_set(&mut l, 20000);
    assert_eq!(fps(&l), Some(10000), "a limit is held to the range");
}

#[test]
fn the_size_steps_to_automatic() {
    assert_eq!(scale_step(None, 1.0), Some(1.0));
    assert_eq!(scale_step(None, -1.0), None);
    assert_eq!(scale_step(Some(1.0), 1.0), Some(1.25));
    assert_eq!(scale_step(Some(1.0), -1.0), Some(0.75));
    assert_eq!(
        scale_step(Some(0.5), -1.0),
        None,
        "below the least: Automatic"
    );
    assert_eq!(scale_step(Some(SCALE_MAX), 1.0), Some(SCALE_MAX));
    assert_eq!(scale_text(None), "Automatic");
    assert_eq!(scale_text(Some(1.5)), "\u{d7}1.5");
    // and the variable follows: Automatic is the layer's 0, or no variable at all
    let (mut l, r) = list(&[("PRESENTMON_OVERLAY_SCALE", "0.5")], &[]);
    let next = scale_step(scale(&l), -1.0);
    scale_set(&mut l, next);
    assert_eq!(written(&l, &r), BTreeMap::new());
}

#[test]
fn the_gap_steps_and_zero_is_default() {
    assert_eq!(gap_step(None, 1.0), Some(GAP_STEP));
    assert_eq!(gap_step(Some(GAP_STEP), -1.0), None);
    assert_eq!(gap_step(Some(GAP_MAX), 1.0), Some(GAP_MAX));
    let (l, _) = list(&[("PRESENTMON_CAP_COMPOSITOR_GAP_US", "0")], &[]);
    assert_eq!(gap(&l), None, "0 is the default, and reads so");
}

#[test]
fn values_are_read_as_the_layer_reads_them() {
    // only 0 and off switch a toggle off; "false" does not
    let (l, _) = list(
        &[
            ("PRESENTMON_OVERLAY", "false"),
            ("PRESENTMON_CAP_REFLEX", "no"),
        ],
        &[],
    );
    assert!(overlay(&l) && reflex(&l));
    let (l, _) = list(
        &[
            ("PRESENTMON_OVERLAY", "OFF"),
            ("PRESENTMON_CAP_REFLEX", "0"),
        ],
        &[],
    );
    assert!(!overlay(&l) && !reflex(&l));
    let (l, _) = list(&[("PRESENTMON_OVERLAY", "Off")], &[]);
    assert!(overlay(&l), "the layer knows 0, off and OFF only");
    // the recording is off only for "0"
    let (l, _) = list(&[("LCO_PRESENTMON_RECORD", "off")], &[]);
    assert!(record(&l));
    // a fractional limit is a fixed one; 0 is off
    let (l, _) = list(&[("PRESENTMON_FPS_CAP", "141.5")], &[]);
    assert_eq!((cap(&l), fps(&l)), (1, Some(142)));
    let (l, _) = list(&[("PRESENTMON_FPS_CAP", "0")], &[]);
    assert_eq!(cap(&l), 0);
    // a gap of 0 is the default
    let (l, _) = list(&[("PRESENTMON_CAP_COMPOSITOR_GAP_US", "0")], &[]);
    assert_eq!(gap(&l), None);
}

#[test]
fn spellings_the_layer_does_not_know_are_not_shown_as_set() {
    // frame_cap.cpp compares with strcmp: only "auto", "off", "0" exactly; a number is 1 to 10000, nothing after it
    for (t, c, f) in [
        ("Auto", 0, None),
        ("AUTO", 0, None),
        ("auto ", 0, None),
        ("Off", 0, None),
        ("0.5", 0, None),
        ("0.99", 0, None),
        ("1", 1, Some(1)),
        ("10000", 1, Some(10000)),
        ("10001", 0, None),
        ("60 ", 0, None),
        ("auto", 2, None),
    ] {
        let (l, _) = list(&[("PRESENTMON_FPS_CAP", t)], &[]);
        assert_eq!((cap(&l), fps(&l)), (c, f), "{t:?}");
    }
    // initialOverlayControl hides the overlay for "0", "off", "OFF" and for nothing at all; the Reflex switch for "0", "off"
    for (t, shown, reflex_on) in [
        ("", false, true),
        ("0", false, false),
        ("off", false, false),
        ("OFF", false, true),
        ("Off", true, true),
        (" 0", true, true),
    ] {
        let (l, _) = list(
            &[("PRESENTMON_OVERLAY", t), ("PRESENTMON_CAP_REFLEX", t)],
            &[],
        );
        assert_eq!((overlay(&l), reflex(&l)), (shown, reflex_on), "{t:?}");
    }
    // the corner is an exact strcmp; the sync is strcasecmp without trimming
    let (l, _) = list(&[("PRESENTMON_OVERLAY_POSITION", "Top-Right")], &[]);
    assert_eq!(corner(&l), 0);
    let (l, _) = list(&[("PRESENTMON_OVERLAY_POSITION", "top-right")], &[]);
    assert_eq!(corner(&l), 1);
    let (l, _) = list(&[("PRESENTMON_CAP_PLACEMENT", "FRONT")], &[]);
    assert_eq!(sync(&l), 2);
    let (l, _) = list(&[("PRESENTMON_CAP_PLACEMENT", " front")], &[]);
    assert_eq!(sync(&l), 0);
    let (l, _) = list(&[("PRESENTMON_CAP_PLACEMENT", "late")], &[]);
    assert_eq!(sync(&l), 0);
}

#[test]
fn fixed_starts_from_the_last_limit_the_row_had() {
    let (mut l, _) = list(
        &[("PRESENTMON_LAYER", "1"), ("PRESENTMON_FPS_CAP", "75")],
        &[],
    );
    assert_eq!(start_fps(&l), 75);
    fps_set(&mut l, fps_step(75, 1.0));
    cap_set(&mut l, 2, 141);
    assert_eq!(fps(&l), None);
    assert_eq!(start_fps(&l), 90, "Auto remembers the number it came from");
    let start = start_fps(&l);
    cap_set(&mut l, 1, start);
    assert_eq!(fps(&l), Some(90));
}

#[test]
fn frame_generation_is_read_as_the_layer_reads_it() {
    // parseFgMultiplier: "auto" and "off" in any case, one digit 1 to 6 with an x or not, no trimming; else automatic
    for (t, i) in [
        ("auto", 0),
        ("AUTO", 0),
        ("off", 1),
        ("Off", 1),
        ("1", 1),
        ("1x", 1),
        ("2", 2),
        ("2x", 2),
        ("3X", 3),
        ("6", 6),
        ("0", 0),
        ("7", 0),
        ("10", 0),
        ("2.0", 0),
        ("2 ", 0),
        (" 2", 0),
        ("x2", 0),
        ("2xx", 0),
        ("on", 0),
    ] {
        let (l, _) = list(&[("PRESENTMON_CAP_FG", t)], &[]);
        assert_eq!(fg(&l), i, "{t:?}");
    }
    // parseFgLayout: the four names in any case, no trimming; else automatic
    for (t, i) in [
        ("auto", 0),
        ("above", 1),
        ("Above", 1),
        ("below-sync", 2),
        ("BELOW-ASYNC", 3),
        ("below", 0),
        ("above ", 0),
        ("async", 0),
        ("1", 0),
    ] {
        let (l, _) = list(&[("PRESENTMON_CAP_FG_LAYOUT", t)], &[]);
        assert_eq!(fg_layer(&l), i, "{t:?}");
    }
}

#[test]
fn frame_generation_rows_write_what_the_layer_knows() {
    let cap = [("PRESENTMON_LAYER", "1"), ("PRESENTMON_FPS_CAP", "120")];
    let (mut l, r) = list(&cap, &[]);
    // every choice of the two rows reads back as itself
    for i in 0..FGS.len() {
        fg_set(&mut l, i);
        assert_eq!(fg(&l), i, "multiplier {i}");
    }
    for i in 0..FG_LAYERS.len() {
        fg_layer_set(&mut l, i);
        assert_eq!(fg_layer(&l), i, "generator {i}");
    }
    fg_set(&mut l, 2);
    fg_layer_set(&mut l, 3);
    let mut want = raw(&cap);
    want.extend(raw(&[
        ("PRESENTMON_CAP_FG", "2"),
        ("PRESENTMON_CAP_FG_LAYOUT", "below-async"),
    ]));
    assert_eq!(written(&l, &r), want);
    // an index the rows do not have: automatic, as for the sync row
    fg_set(&mut l, 99);
    fg_layer_set(&mut l, 99);
    assert_eq!((fg(&l), fg_layer(&l)), (0, 0));
    assert_eq!(written(&l, &r), raw(&cap), "automatic leaves no variable");
    // Off: the layer does not read where the generator runs, so that row goes; the multiplier row stays
    fg_set(&mut l, 1);
    assert_eq!(var_on(&l, FG), Some("off"));
    let ids = row_ids(true, &l);
    assert!(ids.contains(&"pm-fg") && !ids.contains(&"pm-fg-layer"));
    // no limit: neither row
    let (l, _) = list(
        &[("PRESENTMON_LAYER", "1"), ("PRESENTMON_CAP_FG", "2")],
        &[],
    );
    let ids = row_ids(true, &l);
    assert!(!ids.contains(&"pm-fg") && !ids.contains(&"pm-fg-layer"));
    // "back to what it was" knows the rows' variables, and the page's dirty mark covers them
    assert_eq!(vars_of("pm-fg"), [FG]);
    assert_eq!(vars_of("pm-fg-layer"), [FG_LAYER]);
    assert!(PM_VARS.contains(&FG) && PM_VARS.contains(&FG_LAYER));
}
