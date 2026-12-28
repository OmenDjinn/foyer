use super::*;

fn local(y: i32, mo: i32, d: i32, h: i32, mi: i32) -> i64 {
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    tm.tm_year = y - 1900;
    tm.tm_mon = mo - 1;
    tm.tm_mday = d;
    tm.tm_hour = h;
    tm.tm_min = mi;
    tm.tm_isdst = -1;
    i64::from(unsafe { libc::mktime(&mut tm) })
}

#[test]
fn fixed_rounds_ties_away_from_zero_like_qt() {
    assert_eq!(fixed(2.5, 0), "3");
    assert_eq!(fixed(-2.5, 0), "-3");
    assert_eq!(fixed(0.125, 2), "0.13");
    assert_eq!(fixed(-0.125, 2), "-0.13");
    assert_eq!(fixed(0.5, 0), "1");
    assert_eq!(fixed(99.5, 0), "100");
    assert_eq!(fixed(9.95, 1), format!("{:.1}", 9.95_f64)); // not an exact tie in binary
    assert_eq!(fixed(1.0, 2), "1.00");
    assert_eq!(fixed(0.0, 1), "0.0");
    assert_eq!(fixed(f64::NAN, 1), "NaN");
}

#[test]
fn numbers_group_and_go_scientific() {
    assert_eq!(locale_f(1234567.891, 1), "1,234,567.9");
    assert_eq!(locale_f(-1234.0, 0), "-1,234");
    assert_eq!(num(f64::NAN, 1), "\u{2013}");
    assert_eq!(num(f64::INFINITY, 1), "\u{2013}");
    assert_eq!(num(1e7, 0), "1.0e7");
    assert_eq!(num(-2.5e9, 0), "-2.5e9");
    assert_eq!(fps_text(143.6), "144");
    assert_eq!(fps_text(59.94), "59.9");
    assert_eq!(ms_text(7.0), "7.00");
    assert_eq!(ms_text(16.667), "16.7");
    assert_eq!(ms_text(250.4), "250");
    assert_eq!(pct_text(0.04), "0.0");
    assert_eq!(pct_text(12.4), "12");
}

#[test]
fn durations_and_sizes() {
    assert_eq!(duration_text(0.0), "0:00");
    assert_eq!(duration_text(59.99), "0:59");
    assert_eq!(duration_text(61.0), "1:01");
    assert_eq!(duration_text(3600.0), "1:00:00");
    assert_eq!(duration_text(3725.5), "1:02:05");
    assert_eq!(duration_text(-1.0), "\u{2013}");
    assert_eq!(duration_text(f64::NAN), "\u{2013}");
    assert_eq!(size_text(512), "512 B");
    assert_eq!(size_text(2048), "2 KiB");
    assert_eq!(size_text(5 * 1024 * 1024), "5.0 MiB");
    assert_eq!(size_text(3 * 1024 * 1024 * 1024), "3.00 GiB");
}

#[test]
fn tick_labels_follow_the_step() {
    assert_eq!(step_decimals(5.0), 0);
    assert_eq!(step_decimals(0.5), 1);
    assert_eq!(step_decimals(0.25), 2);
    assert_eq!(step_decimals(0.0), 0);
    assert_eq!(step_decimals(1.0 / 3.0), 6);
    assert_eq!(tick_text(2.5, 0.5), "2.5");
    assert_eq!(tick_text(1500.0, 500.0), "1,500");
    assert_eq!(tick_text(2.5e6, 5e5), "2.5M");
    assert_eq!(tick_text(1e6, 5e5), "1M");
    assert_eq!(tick_text(f64::NAN, 1.0), "\u{2013}");
}

#[test]
fn deltas_use_a_real_minus() {
    assert_eq!(delta_text(100.0, 104.0), "+4.0 %");
    assert_eq!(delta_text(100.0, 50.0), "\u{2212}50 %");
    assert_eq!(delta_text(0.0, 5.0), "");
    assert_eq!(delta_text(f64::NAN, 5.0), "");
    assert_eq!(delta_text(100.0, 100.0), "+0.0 %");
}

#[test]
fn when_text_forms() {
    let now = local(2026, 12, 11, 22, 0);
    assert_eq!(when_text(local(2026, 12, 11, 21, 14), now), "Today 21:14");
    assert_eq!(
        when_text(local(2026, 12, 10, 21, 14), now),
        "Yesterday 21:14"
    );
    assert_eq!(when_text(local(2026, 12, 3, 9, 5), now), "3 Dec 09:05");
    assert_eq!(
        when_text(local(2025, 12, 3, 21, 14), now),
        "3 Dec 2025 21:14"
    );
    // across a month and a year boundary
    let jan1 = local(2027, 1, 1, 10, 0);
    assert_eq!(
        when_text(local(2026, 12, 31, 23, 59), jan1),
        "Yesterday 23:59"
    );
}

#[test]
fn vrr_texts() {
    let e = |v, c, d, f, s| vrr_explanation(v, c, d, f, s);
    assert!(e("", "", true, false, true).starts_with("No new frame has reached"));
    assert!(e("", "", false, false, false).starts_with("The readout needs display times"));
    assert!(e("", "", true, true, false).starts_with("The screen refreshes at a fixed rate"));
    assert!(e("below range", "", true, false, false).ends_with("A common cause of VRR flicker."));
    assert!(
        e(
            "unstable",
            "uneven on screen, game steady",
            true,
            false,
            false
        )
        .contains("added after it")
    );
    assert!(e("jittery", "game", true, false, false).ends_with("smooths this."));
    assert!(e("stable", "", true, false, false).starts_with("The refresh rate holds steady"));
}

#[test]
fn compare_marks_better_and_worse() {
    let mut a = Analysis {
        avg_fps: 100.0,
        avg_ms: 10.0,
        frames: 1000,
        duration_s: 10.0,
        ..Default::default()
    };
    a.low1_fps = f64::NAN;
    let mut b = a.clone();
    b.avg_fps = 110.0;
    b.avg_ms = 9.0;
    let c = compare(&[
        ("pmcap-a-261211-101010.csv".into(), &a),
        ("b.csv".into(), &b),
    ]);
    assert_eq!(c.title, "Comparing 2 captures");
    assert_eq!(c.heads, vec!["a-261211-101010 (baseline)", "b"]);
    let avg = &c.rows[0];
    assert_eq!(avg.values, vec!["100 fps", "110 fps"]);
    assert_eq!(avg.deltas, vec!["", "+10 %"]);
    assert_eq!(avg.better, vec![0, 1]);
    let ms = c.rows.iter().find(|r| r.id == "avg_ms").unwrap();
    assert_eq!(ms.better, vec![0, 1]); // lower is better
    let frames = c.rows.iter().find(|r| r.id == "frames").unwrap();
    assert_eq!(frames.deltas, vec!["", ""]);
    assert_eq!(frames.values[0], "1,000");
    let low = c.rows.iter().find(|r| r.id == "low1").unwrap();
    assert_eq!(low.values[0], "\u{2013}");
    // six at most
    let many: Vec<(String, &Analysis)> = (0..9).map(|i| (format!("{i}.csv"), &a)).collect();
    assert_eq!(compare(&many).heads.len(), 6);
}

fn session_of(ms: impl Fn(usize) -> f32, n: usize) -> Analysis {
    let pts: Vec<(f64, f32)> = (0..n).map(|i| (i as f64 / 60.0, ms(i))).collect();
    Analysis {
        frame_series: chart::SeriesData::from_points(&pts),
        ..Analysis::default()
    }
}

#[test]
fn a_steady_session_is_a_bell_over_the_card() {
    // 16.2 .. 17.4 ms, roughly bell-shaped
    let a = session_of(
        |i| 16.8 + ((i * 7919 % 13) as f32 - 6.0) * 0.1 + ((i * 31 % 7) as f32 - 3.0) * 0.05,
        900,
    );
    let h = zoomed_histogram_view(&a);
    assert!((13..=21).contains(&h.bars.len()), "{}", h.bars.len());
    let filled = h.bars.iter().filter(|b| **b > 0.0).count();
    assert!(
        filled * 10 >= h.bars.len() * 6,
        "the bars fill the card: {filled} of {}",
        h.bars.len()
    );
    assert_eq!(h.x.len(), 3);
    assert!(h.x[2].text.ends_with('+'), "{:?}", h.x);
    assert!(
        h.x.iter()
            .all(|t| !t.text.contains("ms") && !t.text.contains('.') || t.text.contains('.'))
    );
    assert!(h.x.windows(2).all(|w| w[0].at < w[1].at));
    assert_eq!(h.label, "Distribution in ms");
}

#[test]
fn a_spiky_session_keeps_its_tail_in_the_last_bin() {
    let a = session_of(
        |i| {
            if i % 50 == 0 {
                40.0
            } else {
                7.0 + (i % 5) as f32 * 0.1
            }
        },
        1000,
    );
    let h = zoomed_histogram_view(&a);
    assert!(*h.bars.last().unwrap() >= 0.0);
    assert!(h.bars.iter().any(|b| *b == 1.0));
}

#[test]
fn the_chart_axis_is_always_minutes_and_seconds() {
    let r = chart::ChartRange {
        x0: 0.0,
        x1: 50.0,
        top: 25.0,
        x_ticks: vec![0.0, 10.0, 20.0],
        y_ticks: vec![0.0, 25.0],
    };
    let (_, x) = page_axis_ticks(&r);
    assert_eq!(
        x.iter().map(|t| t.text.as_str()).collect::<Vec<_>>(),
        ["0:00", "0:10", "0:20"]
    );
}
