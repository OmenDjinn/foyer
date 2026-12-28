//! The port against the desktop app: `testdata/expected.json` holds what the app's own code (a C++
//! harness over its analysis, view-model and Fmt.qml rules) printed for each synthetic capture here.

use std::path::{Path, PathBuf};

use serde_json::Value;

use super::texts::{self, Detail};
use super::*;

pub(crate) fn testdata() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src/presentmon/testdata")
}

fn expected() -> Value {
    serde_json::from_slice(&std::fs::read(testdata().join("expected.json")).unwrap()).unwrap()
}

/// null is NaN; numbers agree to 1e-9 relative.
pub(crate) fn same(want: &Value, got: f64, what: &str) {
    match want {
        Value::Null => assert!(got.is_nan(), "{what}: want NaN, got {got}"),
        v => {
            let w = v.as_f64().unwrap_or_else(|| panic!("{what}: {v}"));
            let tol = 1e-9 * w.abs().max(1e-3);
            assert!((w - got).abs() <= tol, "{what}: want {w}, got {got}");
        }
    }
}

/// f32 values: 1e-6 relative.
fn same32(want: &Value, got: f32, what: &str) {
    match want {
        Value::Null => assert!(got.is_nan(), "{what}: want NaN, got {got}"),
        v => {
            let w = v.as_f64().unwrap();
            assert!(
                (w - f64::from(got)).abs() <= 1e-6 * w.abs().max(1e-3),
                "{what}: want {w}, got {got}"
            );
        }
    }
}

fn files() -> Vec<(String, Value)> {
    let e = expected();
    let mut v: Vec<(String, Value)> = e["files"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    v.sort_by(|a, b| a.0.cmp(&b.0));
    v
}

/// The stored expectations hold either the whole point list (gold) or only {len, first, last}.
fn points_len(v: &Value) -> u64 {
    v.as_array()
        .map_or_else(|| v["len"].as_u64().unwrap(), |a| a.len() as u64)
}

fn check_analysis(name: &str, a: &Analysis, w: &Value) {
    let s = |k: &str| w[k].as_str().unwrap_or("").to_string();
    assert_eq!(a.application, s("application"), "{name} application");
    assert_eq!(a.runtime, s("runtime"), "{name} runtime");
    assert_eq!(a.present_mode, s("present_mode"), "{name} present_mode");
    assert_eq!(a.frame_column, s("frame_column"), "{name} frame_column");
    let warns: Vec<String> = w["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap().to_string())
        .collect();
    assert_eq!(a.warnings, warns, "{name} warnings");
    assert_eq!(
        a.frames as u64,
        w["frames"].as_u64().unwrap(),
        "{name} frames"
    );
    assert_eq!(
        a.has_display,
        w["has_display"].as_bool().unwrap(),
        "{name} has_display"
    );
    let num: [(&str, f64); 18] = [
        ("duration_s", a.duration_s),
        ("avg_fps", a.avg_fps),
        ("avg_ms", a.avg_ms),
        ("min_ms", a.min_ms),
        ("max_ms", a.max_ms),
        ("p50_ms", a.median_ms),
        ("p95_ms", a.p95_ms),
        ("p99_ms", a.p99_ms),
        ("low1_fps", a.low1_fps),
        ("low01_fps", a.low01_fps),
        ("gqi", a.gqi),
        ("vrr_hz", a.vrr_hz),
        ("vrr_swing_hz", a.vrr_swing_hz),
        ("vrr_low_hz", a.vrr_low_hz),
        ("vrr_high_hz", a.vrr_high_hz),
        ("vrr_max_hz", a.vrr_max_hz),
        ("vrr_uneven_pct", a.vrr_uneven_pct),
        ("histogram_bin_ms", a.histogram_bin_ms),
    ];
    for (k, got) in num {
        same(&w[k], got, &format!("{name} {k}"));
    }
    // the desktop app reports a capture without display times as 0 here, where the readout hides it
    if a.has_display {
        same(
            &w["display_fps"],
            a.display_fps,
            &format!("{name} display_fps"),
        );
        same(
            &w["dropped_pct"],
            a.dropped_pct,
            &format!("{name} dropped_pct"),
        );
    } else {
        assert!(
            a.display_fps.is_nan() && a.dropped_pct.is_nan(),
            "{name} display values without display"
        );
    }
    assert_eq!(
        a.vrr_severity as i64,
        w["vrr_severity"].as_i64().unwrap(),
        "{name} severity"
    );
    assert_eq!(a.vrr_state, s("vrr_state"), "{name} vrr_state");
    assert_eq!(a.vrr_verdict, s("vrr_verdict"), "{name} vrr_verdict");
    assert_eq!(a.vrr_cause, s("vrr_cause"), "{name} vrr_cause");
    assert_eq!(a.vrr_detail, s("vrr_detail"), "{name} vrr_detail");
    let hist = w["histogram"].as_array().unwrap();
    assert_eq!(a.histogram.len(), hist.len(), "{name} histogram len");
    for (i, (g, x)) in a.histogram.iter().zip(hist).enumerate() {
        same(x, *g, &format!("{name} histogram[{i}]"));
    }
    assert_eq!(
        a.frame_series.count as u64,
        points_len(&w["frame_points"]),
        "{name} frame points"
    );
    assert_eq!(
        a.display_series.count as u64,
        points_len(&w["display_points"]),
        "{name} display points"
    );
    if a.frame_series.count > 0 {
        let first = if w["frame_points"].is_array() {
            &w["frame_points"][0]
        } else {
            &w["frame_points"]["first"]
        };
        same(
            &first[0],
            a.frame_series.x_first,
            &format!("{name} frame x first"),
        );
        same32(
            &first[1],
            a.frame_series.points[0].1,
            &format!("{name} frame y first"),
        );
    }
}

fn check_texts(name: &str, d: &Detail, t: &Value, dur: f64, a: &Analysis) {
    assert_eq!(d.heading, t["heading"].as_str().unwrap(), "{name} heading");
    let want_sub = t["subtitle"].as_str().unwrap();
    if dur > 1e12 {
        // a duration beyond 30 000 years: the harness's C++ int cast overflowed there ("-30:-8"), QML
        // would print JavaScript's huge doubles; only the part before the duration is comparable
        let cut = |s: &str| s[..s.find(" frames in ").unwrap()].to_string();
        assert_eq!(cut(&d.subtitle), cut(want_sub), "{name} subtitle");
    } else {
        assert_eq!(d.subtitle, want_sub, "{name} subtitle");
    }
    assert_eq!(
        d.warnings.join("\n"),
        t["warnings"].as_str().unwrap(),
        "{name} warnings"
    );
    let tiles = t["tiles"].as_array().unwrap();
    assert_eq!(d.tiles.len(), tiles.len());
    for (g, w) in d.tiles.iter().zip(tiles) {
        let key = |k: &str| w[k].as_str().unwrap().to_string();
        assert_eq!(
            (&g.id, &g.label, &g.value, &g.unit, &g.sub),
            (
                &key("id"),
                &key("label"),
                &key("value"),
                &key("unit"),
                &key("sub")
            ),
            "{name} tile"
        );
    }
    let v = &t["vrr"];
    let g = &d.vrr;
    assert_eq!(g.shown, v["shown"].as_bool().unwrap(), "{name} vrr shown");
    assert_eq!(
        g.headline,
        v["headline"].as_str().unwrap(),
        "{name} headline"
    );
    assert_eq!(g.rate, v["rate"].as_str().unwrap(), "{name} rate");
    assert_eq!(
        !g.unit.is_empty(),
        v["unit_shown"].as_bool().unwrap(),
        "{name} unit shown"
    );
    assert_eq!(
        !g.swing.is_empty(),
        v["swing_shown"].as_bool().unwrap(),
        "{name} swing shown"
    );
    if v["swing_shown"].as_bool().unwrap() {
        assert_eq!(g.swing, v["swing"].as_str().unwrap(), "{name} swing");
    }
    assert_eq!(
        !g.verdict.is_empty(),
        v["verdict_shown"].as_bool().unwrap(),
        "{name} verdict shown"
    );
    if v["verdict_shown"].as_bool().unwrap() {
        assert_eq!(g.verdict, v["verdict"].as_str().unwrap(), "{name} verdict");
    }
    assert_eq!(g.detail, v["detail"].as_str().unwrap(), "{name} vrr detail");
    assert_eq!(g.level as i64, v["level"].as_i64().unwrap(), "{name} level");
    // (without data the scale is not shown, and the harness printed an overflowed int cast of NaN)
    if v["has_data"].as_bool().unwrap() {
        assert_eq!(
            g.scale_low,
            v["scale_low_text"].as_str().unwrap(),
            "{name} scale low"
        );
        assert_eq!(
            g.scale_high,
            v["scale_high_text"].as_str().unwrap(),
            "{name} scale high"
        );
    }
    same32(&v["frac_low"], g.low, &format!("{name} frac low"));
    same32(&v["frac_high"], g.high, &format!("{name} frac high"));
    same32(&v["frac_at"], g.at, &format!("{name} frac at"));
    // the page draws a zoomed distribution (see texts::zoomed_histogram_view); the desktop app's is checked as it was
    let desk = texts::histogram_view(a);
    let bars = t["hist"]["bars"].as_array().unwrap();
    assert_eq!(desk.bars.len(), bars.len(), "{name} bars");
    for (i, (g, w)) in desk.bars.iter().zip(bars).enumerate() {
        same32(w, *g, &format!("{name} bar {i}"));
    }
    let hx = t["hist"]["x"].as_array().unwrap();
    assert_eq!(desk.x.len(), hx.len(), "{name} hist x");
    for (g, w) in desk.x.iter().zip(hx) {
        assert_eq!(g.text, w["text"].as_str().unwrap(), "{name} hist label");
    }
}

fn check_chart(name: &str, d: &Detail, c: &Value, a: &Analysis) {
    let mut series = vec![&a.frame_series];
    if a.has_display {
        series.push(&a.display_series);
    }
    let r = chart::range_of(&series);
    same(&c["visible_x_min"], r.x0, &format!("{name} x0"));
    same(&c["visible_x_max"], r.x1, &format!("{name} x1"));
    same(&c["visible_y_max"], r.top, &format!("{name} top"));
    for (key, got) in [("x_ticks", &r.x_ticks), ("y_ticks", &r.y_ticks)] {
        let want = c[key].as_array().unwrap();
        assert_eq!(got.len(), want.len(), "{name} {key}");
        for (g, w) in got.iter().zip(want) {
            same(w, *g, &format!("{name} {key}"));
        }
    }
    // the page's chart has a tighter top (view_range_of) and always m:ss: its labels are checked against the desktop range's
    let (desk_y, desk_x) = texts::axis_ticks(&r);
    for (key, got) in [("x_labels", &desk_x), ("y_labels", &desk_y)] {
        let want = c[key].as_array().unwrap();
        assert_eq!(got.len(), want.len(), "{name} {key}");
        for (g, w) in got.iter().zip(want) {
            if !(key == "x_labels" && a.duration_s > 1e12) {
                // (beyond 30 000 years the harness's int cast overflowed; see check_texts)
                assert_eq!(g.text, w["text"].as_str().unwrap(), "{name} {key} text");
            }
            same32(&w["at"], g.at, &format!("{name} {key} at"));
        }
    }
    assert_eq!(d.chart.legend.len(), if a.has_display { 2 } else { 1 });
    assert!(
        d.chart.frames.starts_with('M'),
        "{name} path: {:?}",
        &d.chart.frames[..d.chart.frames.len().min(20)]
    );
}

fn csv_name(name: &str) -> PathBuf {
    testdata().join(name)
}

#[test]
fn synthetic_captures_match_the_desktop_app() {
    let mut checked = 0;
    for (name, w) in files() {
        let loaded = analyse(&csv_name(&name));
        if w["analysis"]["loaded"].as_bool() == Some(false) {
            assert_eq!(
                loaded.unwrap_err(),
                w["analysis"]["error"].as_str().unwrap(),
                "{name} error"
            );
            continue;
        }
        let a = loaded.unwrap_or_else(|e| panic!("{name}: {e}"));
        check_analysis(&name, &a, &w["analysis"]);
        let d = texts::detail(&a, &name);
        check_texts(&name, &d, &w["texts"], a.duration_s, &a);
        check_chart(&name, &d, &w["chart"], &a);
        checked += 1;
    }
    assert!(checked >= 35, "only {checked} captures checked");
}

#[test]
fn csv_reading_matches_the_desktop_app() {
    for (name, w) in files() {
        let c = &w["csv"];
        let got = csv::read_capture_csv(&csv_name(&name));
        if c["ok"].as_bool() == Some(false) {
            assert_eq!(
                got.unwrap_err(),
                c["error"].as_str().unwrap(),
                "{name} csv error"
            );
            continue;
        }
        let d = got.unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(d.application, c["application"].as_str().unwrap(), "{name}");
        assert_eq!(d.runtime, c["runtime"].as_str().unwrap(), "{name}");
        assert_eq!(
            d.present_mode,
            c["present_mode"].as_str().unwrap(),
            "{name}"
        );
        assert_eq!(
            d.frame_column,
            c["frame_column"].as_str().unwrap(),
            "{name}"
        );
        assert_eq!(d.time_column, c["time_column"].as_str().unwrap(), "{name}");
        assert_eq!(d.has_display, c["has_display"].as_bool().unwrap(), "{name}");
        assert_eq!(
            d.dropped_frames as u64,
            c["dropped_frames"].as_u64().unwrap(),
            "{name}"
        );
        assert_eq!(
            d.process_count as u64,
            c["process_count"].as_u64().unwrap(),
            "{name}"
        );
        assert_eq!(
            d.swapchain_count as u64,
            c["swapchain_count"].as_u64().unwrap(),
            "{name}"
        );
        let warns: Vec<&str> = c["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_str().unwrap())
            .collect();
        assert_eq!(d.warnings, warns, "{name} warnings");
        let lens = [
            ("frame_ms", d.frame_ms.len()),
            ("display_ms", d.display_ms.len()),
            ("time_sec", d.time_sec.len()),
        ];
        for (k, n) in lens {
            assert_eq!(n as u64, c[k]["len"].as_u64().unwrap(), "{name} {k} len");
        }
        let nulls = |v: &[f32]| v.iter().filter(|x| x.is_nan()).count() as u64;
        assert_eq!(
            nulls(&d.frame_ms),
            c["frame_ms"]["nulls"].as_u64().unwrap(),
            "{name} frame nulls"
        );
        assert_eq!(
            nulls(&d.display_ms),
            c["display_ms"]["nulls"].as_u64().unwrap(),
            "{name} display nulls"
        );
        let sum: f64 = d.time_sec.iter().filter(|x| x.is_finite()).sum();
        same(&c["time_sec"]["sum"], sum, &format!("{name} time sum"));
    }
}

#[test]
fn compare_matches_the_desktop_app() {
    let e = expected();
    let c = &e["compare"];
    let names: Vec<String> = c["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap().to_string())
        .collect();
    let analyses: Vec<Analysis> = names
        .iter()
        .map(|n| analyse(&csv_name(n)).unwrap())
        .collect();
    let list: Vec<(String, &Analysis)> = names.iter().cloned().zip(analyses.iter()).collect();
    let got = texts::compare(&list);
    assert_eq!(got.title, c["title"].as_str().unwrap());
    let heads: Vec<&str> = c["heads"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap())
        .collect();
    assert_eq!(got.heads, heads);
    let rows = c["rows"].as_array().unwrap();
    assert_eq!(got.rows.len(), rows.len());
    for (g, w) in got.rows.iter().zip(rows) {
        let label = w["label"].as_str().unwrap();
        assert_eq!(g.label, label);
        let strs = |k: &str| -> Vec<String> {
            w[k].as_array()
                .unwrap()
                .iter()
                .map(|x| x.as_str().unwrap().to_string())
                .collect()
        };
        assert_eq!(g.values, strs("values"), "{label} values");
        assert_eq!(g.deltas, strs("deltas"), "{label} deltas");
        let better: Vec<i32> = w["better"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_i64().unwrap() as i32)
            .collect();
        assert_eq!(g.better, better, "{label} better");
    }
    assert_eq!(got.paths.len(), names.len());
    for (k, got_ticks, want) in [
        ("x_ticks", &got.x, &c["x_ticks"]),
        ("y_ticks", &got.y, &c["y_ticks"]),
    ] {
        assert_eq!(got_ticks.len(), want.as_array().unwrap().len(), "{k}");
    }
}

#[test]
fn fmt_rules_match_qml() {
    let e = expected();
    for v in e["fmt"]["values"].as_array().unwrap() {
        let n = v["v"].as_f64().unwrap_or(f64::NAN);
        assert_eq!(texts::fps_text(n), v["fps"].as_str().unwrap(), "fps {n}");
        assert_eq!(texts::ms_text(n), v["ms"].as_str().unwrap(), "ms {n}");
        assert_eq!(texts::pct_text(n), v["pct"].as_str().unwrap(), "pct {n}");
        assert_eq!(
            texts::duration_text(n),
            v["dur"].as_str().unwrap(),
            "dur {n}"
        );
    }
    for t in e["fmt"]["ticks"].as_array().unwrap() {
        let (v, step) = (t["v"].as_f64().unwrap(), t["step"].as_f64().unwrap());
        assert_eq!(
            texts::tick_text(v, step),
            t["text"].as_str().unwrap(),
            "tick {v} step {step}"
        );
    }
    for b in e["fmt"]["bytes"].as_array().unwrap() {
        assert_eq!(
            texts::size_text(b["n"].as_u64().unwrap()),
            b["text"].as_str().unwrap(),
            "bytes {}",
            b["n"]
        );
    }
}

#[test]
fn analysis_survives_the_cache() {
    let dir = std::env::temp_dir().join(format!("lco-pm-cache-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let src = csv_name("hitches.csv");
    let a = analyse_cached_in(&dir, &src).unwrap();
    let b = analyse_cached_in(&dir, &src).unwrap();
    // (NaN != NaN, so compare the JSON the cache itself uses)
    let json = |x: &Analysis| serde_json::to_string(x).unwrap();
    assert_eq!(
        json(&a),
        json(&b),
        "second call must come out of the cache unchanged"
    );
    let n = std::fs::read_dir(&dir).unwrap().count();
    assert_eq!(n, 1);
    // a damaged cache file is recomputed
    let f = std::fs::read_dir(&dir)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    std::fs::write(&f, b"{not json").unwrap();
    assert_eq!(json(&analyse_cached_in(&dir, &src).unwrap()), json(&a));
    // NaN (no display times) must survive too
    let nd = analyse_cached_in(&dir, &csv_name("no_display.csv")).unwrap();
    let again = analyse_cached_in(&dir, &csv_name("no_display.csv")).unwrap();
    assert!(nd.display_fps.is_nan() && again.display_fps.is_nan());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn capture_folder_reads_qsettings() {
    let dir = std::env::temp_dir().join(format!("lco-pm-conf-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let conf = dir.join("presentmon-gui.conf");
    std::fs::write(&conf, "[General]\nother=1\ncaptureFolder=/tmp/my caps\n").unwrap();
    assert_eq!(capture_folder_from(&conf), PathBuf::from("/tmp/my caps"));
    std::fs::write(
        &conf,
        "[General]\ncaptureFolder=\"/tmp/quoted\"\n[Other]\ncaptureFolder=/no\n",
    )
    .unwrap();
    assert_eq!(capture_folder_from(&conf), PathBuf::from("/tmp/quoted"));
    std::fs::write(&conf, "[General]\ncaptureFolder=\n").unwrap();
    assert!(capture_folder_from(&conf).ends_with("PresentMon"));
    assert!(capture_folder_from(&dir.join("missing.conf")).ends_with("PresentMon"));
    // the way Qt really writes it: the group is "%General", values carry escapes
    std::fs::write(&conf, "[%General]\ncaptureFolder=/mnt/x/caps\n").unwrap();
    assert_eq!(capture_folder_from(&conf), PathBuf::from("/mnt/x/caps"));
    std::fs::write(&conf, "[%General]\ncaptureFolder=/tmp/caf\\xe9s\n").unwrap();
    assert_eq!(capture_folder_from(&conf), PathBuf::from("/tmp/caf\u{e9}s"));
    std::fs::write(&conf, "[%General]\ncaptureFolder=\"D:\\\\caps\"\n").unwrap();
    assert_eq!(capture_folder_from(&conf), PathBuf::from("D:\\caps"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn layer_manifest_lookup() {
    let dir = std::env::temp_dir().join(format!("lco-pm-layer-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    assert!(!layer_installed_in(&[dir.clone()]));
    std::fs::write(dir.join("VkLayer_presentmon.json"), "{}").unwrap();
    assert!(layer_installed_in(&[
        PathBuf::from("/nonexistent"),
        dir.clone()
    ]));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn bin_lookup_prefers_executables() {
    use std::os::unix::fs::PermissionsExt;
    let root = std::env::temp_dir().join(format!("lco-pm-bin-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (home_bin, a, b) = (root.join("home"), root.join("a"), root.join("b"));
    for d in [&home_bin, &a, &b] {
        std::fs::create_dir_all(d).unwrap();
    }
    let make = |d: &Path, mode: u32| {
        let f = d.join("presentmon");
        std::fs::write(&f, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(mode)).unwrap();
        f
    };
    let path = std::env::join_paths([&a, &b]).unwrap();
    assert_eq!(
        presentmon_bin_in(&home_bin, Some(&path)),
        None,
        "nothing there"
    );
    make(&home_bin, 0o644);
    make(&a, 0o644);
    assert_eq!(
        presentmon_bin_in(&home_bin, Some(&path)),
        None,
        "files without the execute bit are not tools"
    );
    let in_b = make(&b, 0o755);
    assert_eq!(
        presentmon_bin_in(&home_bin, Some(&path)),
        Some(in_b.clone())
    );
    let in_a = make(&a, 0o755);
    assert_eq!(
        presentmon_bin_in(&home_bin, Some(&path)),
        Some(in_a),
        "PATH order"
    );
    let own = make(&home_bin, 0o755);
    assert_eq!(
        presentmon_bin_in(&home_bin, Some(&path)),
        Some(own),
        "the home bin first"
    );
    assert_eq!(presentmon_bin_in(&root.join("none"), None), None);
    let _ = std::fs::remove_dir_all(&root);
}

fn two_process_csv() -> String {
    // pid 100 is the game (3 rows), pid 200 another layered process with more rows (5), other swap chain
    let mut s = String::from(
        "Application,ProcessID,SwapChainAddress,PresentRuntime,PresentMode,MsBetweenPresents,MsBetweenDisplayChange,TimeInSeconds\n",
    );
    for i in 0..3 {
        s += &format!(
            "game.exe,100,0xA,Vulkan,Hardware,16.0,16.0,{}\n",
            i as f64 * 0.016
        );
    }
    for i in 0..5 {
        s += &format!(
            "other.exe,200,0xB,Vulkan,Hardware,8.0,8.0,{}\n",
            i as f64 * 0.008
        );
    }
    s
}

#[test]
fn only_the_games_pids_count() {
    let csv = two_process_csv();
    let all = csv::parse_capture_csv(csv.as_bytes()).unwrap();
    assert_eq!(
        all.application, "other.exe",
        "the busiest chain wins without pids"
    );
    let mine = csv::parse_capture_csv_for(csv.as_bytes(), &[100]).unwrap();
    assert_eq!(mine.application, "game.exe");
    assert_eq!(mine.frame_ms.len(), 3);
    assert_eq!(
        mine.process_count, 1,
        "the other process's rows are not even counted"
    );
    let both = csv::parse_capture_csv_for(csv.as_bytes(), &[100, 200]).unwrap();
    assert_eq!(both.application, "other.exe");
    // pids that are not in the file: the old behaviour, not an error
    let none = csv::parse_capture_csv_for(csv.as_bytes(), &[999]).unwrap();
    assert_eq!(none.application, "other.exe");
    // the cache keeps the two readings apart
    let dir = std::env::temp_dir().join(format!("lco-pm-pidcache-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("c.csv");
    std::fs::write(&f, &csv).unwrap();
    let cache = dir.join("cache");
    let a_all = analyse_cached_in_for(&cache, &f, &[]).unwrap();
    let a_mine = analyse_cached_in_for(&cache, &f, &[100]).unwrap();
    assert_eq!((a_all.frames, a_mine.frames), (5, 3));
    assert_eq!(analyse_cached_in_for(&cache, &f, &[100]).unwrap().frames, 3);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The real desktop-app gold captures: `PRESENTMON_GOLD_DIR` is the app's `third_party/PresentMon/Tests/Gold`.
/// Run with `cargo test -- --ignored`; the checked-in testdata covers the oracle without it.
#[test]
#[ignore = "needs PRESENTMON_GOLD_DIR (the desktop app's Tests/Gold folder)"]
fn gold_captures_load_when_present() {
    let root = PathBuf::from(
        std::env::var("PRESENTMON_GOLD_DIR").expect("set PRESENTMON_GOLD_DIR to the Gold folder"),
    );
    assert!(root.is_dir(), "{} is not a folder", root.display());
    let mut n = 0;
    for entry in std::fs::read_dir(root).unwrap().flatten() {
        let p = entry.path();
        if p.extension().and_then(|e| e.to_str()) != Some("csv") {
            continue;
        }
        let a = analyse(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
        let d = texts::detail(&a, &p.file_name().unwrap().to_string_lossy());
        assert_eq!(d.tiles.len(), 5);
        assert!(a.frames > 0 && a.avg_fps > 0.0, "{}", p.display());
        n += 1;
    }
    assert!(n >= 6, "only {n} gold files");
}

/// The same comparison on the desktop app's own gold captures, against the harness output for them
/// (kept outside the repository: `PRESENTMON_GOLD_JSONL` is that file). Run with `-- --ignored`.
#[test]
#[ignore = "needs PRESENTMON_GOLD_JSONL (the desktop app harness's output for the gold captures)"]
fn gold_captures_match_the_desktop_app() {
    let jsonl = std::env::var("PRESENTMON_GOLD_JSONL")
        .expect("set PRESENTMON_GOLD_JSONL to the harness output");
    let text = std::fs::read_to_string(&jsonl).unwrap_or_else(|e| panic!("{jsonl}: {e}"));
    let mut n = 0;
    for line in text.lines() {
        let w: Value = serde_json::from_str(line).unwrap();
        let (Some(path), Some(an)) = (w["path"].as_str(), w.get("analysis")) else {
            continue;
        };
        assert!(Path::new(path).is_file(), "{path} is not there");
        let name = Path::new(path)
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let a = analyse(Path::new(path)).unwrap_or_else(|e| panic!("{name}: {e}"));
        check_analysis(&name, &a, an);
        let d = texts::detail(&a, &name);
        check_texts(&name, &d, &w["texts"], a.duration_s, &a);
        check_chart(&name, &d, &w["chart"], &a);
        n += 1;
    }
    eprintln!("gold captures compared: {n}");
}
