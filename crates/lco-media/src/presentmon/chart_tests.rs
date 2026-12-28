use super::*;

fn pts(n: usize) -> Vec<(f64, f32)> {
    (0..n)
        .map(|i| (i as f64 * 0.01, 10.0 + (i % 7) as f32))
        .collect()
}

#[test]
fn nice_numbers() {
    assert_eq!(nice_above(0.0), 1.0);
    assert_eq!(nice_above(f64::NAN), 1.0);
    assert_eq!(nice_above(33.0), 50.0);
    // the page's finer steps: 3 and 4 too
    assert_eq!(nice_above_fine(33.0), 40.0);
    assert_eq!(nice_above_fine(41.0), 50.0);
    assert_eq!(nice_above_fine(25.05), 30.0);
    assert_eq!(nice_above_fine(23.4), 25.0);
    assert_eq!(nice_above_fine(0.0), 1.0);
    assert_eq!(nice_above(50.0), 50.0);
    assert_eq!(nice_above(21.0), 25.0);
    assert_eq!(nice_above(100.1), 200.0);
}

#[test]
fn nice_tick_lists() {
    assert_eq!(
        nice_ticks(0.0, 50.0),
        vec![0.0, 10.0, 20.0, 30.0, 40.0, 50.0]
    );
    assert_eq!(
        nice_ticks(0.0, 14.984744),
        vec![0.0, 2.5, 5.0, 7.5, 10.0, 12.5]
    );
    assert!(nice_ticks(1.0, 1.0).is_empty());
    assert!(nice_ticks(0.0, f64::INFINITY).is_empty());
    assert!(nice_ticks(2.0, 1.0).is_empty());
    assert!(nice_ticks(0.0, 1e9).len() <= 7);
}

#[test]
fn decimation_keeps_ends_and_spikes() {
    let mut all = pts(50_000);
    all[25_001].1 = 500.0;
    let s = SeriesData::from_points(&all);
    assert!(s.points.len() <= MAX_POINTS, "{}", s.points.len());
    assert_eq!(s.points[0], all[0]);
    assert_eq!(*s.points.last().unwrap(), *all.last().unwrap());
    assert!(s.points.iter().any(|p| p.1 == 500.0), "spike lost");
    assert_eq!(s.count, 50_000);
    assert!(
        s.y_sample.len() <= 2 * MAX_Y_SAMPLES,
        "integer stride, as in the desktop app"
    );
    assert!(s.points.windows(2).all(|w| w[0].0 <= w[1].0), "time order");
    let small = SeriesData::from_points(&pts(100));
    assert_eq!(small.points.len(), 100);
    assert_eq!(small.y_sample.len(), 100);
}

#[test]
fn empty_series() {
    let s = SeriesData::from_points(&[]);
    assert!(s.x_first.is_nan());
    let r = range_of(&[&s]);
    assert_eq!((r.x0, r.x1, r.top), (0.0, 1.0, 50.0));
    assert_eq!(path_of(&s, &r), "");
}

#[test]
fn range_follows_the_data() {
    let s = SeriesData::from_points(&pts(1000));
    let r = range_of(&[&s]);
    assert_eq!(r.x0, 0.0);
    assert!((r.x1 - 9.99).abs() < 1e-9);
    assert!(r.top >= 16.0 * 1.1 / 1.0 * 0.9);
    assert!(!r.x_ticks.is_empty() && !r.y_ticks.is_empty());
}

#[test]
fn path_is_in_the_box_and_breaks_at_gaps() {
    let mut p = pts(100);
    for q in p.iter_mut().skip(50) {
        q.0 += 5.0; // a 5 s hole
    }
    let s = SeriesData::from_points(&p);
    let r = range_of(&[&s]);
    let path = path_of(&s, &r);
    assert!(path.starts_with('M'));
    assert_eq!(path.matches('M').count(), 2, "{path}");
    for tok in path.split_whitespace() {
        let t = tok.trim_start_matches(['M', 'L']);
        let v: f64 = t.parse().unwrap();
        assert!((0.0..=1000.0).contains(&v), "{tok}");
    }
    // y = 0 at the top: the largest value is the highest line
    let one = SeriesData::from_points(&[(0.0, 0.0), (1.0, 40.0)]);
    let r1 = range_of(&[&one]);
    let pa = path_of(&one, &r1);
    let ys: Vec<f64> = pa
        .split(' ')
        .skip(1)
        .step_by(2)
        .map(|v| v.trim_start_matches(['M', 'L']).parse().unwrap())
        .collect();
    assert_eq!(ys.len(), 2);
    assert!(ys[0] > ys[1], "{pa}");
}

#[test]
fn a_steady_session_fills_the_chart() {
    let steady: Vec<(f64, f32)> = (0..600)
        .map(|i| (i as f64 / 60.0, 16.6 + (i % 3) as f32 * 0.2))
        .collect();
    let s = SeriesData::from_points(&steady);
    let r = view_range_of(&[&s]);
    assert_eq!(r.top, 25.0, "the line is in the upper two thirds");
    assert_eq!(
        range_of(&[&s]).top,
        50.0,
        "the desktop app's chart is the old one"
    );
    // spikes still set the top
    let mut spiky = steady.clone();
    for i in (0..600).step_by(40) {
        spiky[i].1 = 70.0;
    }
    let r = view_range_of(&[&SeriesData::from_points(&spiky)]);
    assert!(r.top >= 70.0, "{}", r.top);
}
