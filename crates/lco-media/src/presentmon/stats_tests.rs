use super::*;

#[test]
fn summary_of_known_values() {
    let v: Vec<f32> = (1..=100).map(|x| x as f32).collect();
    let s = summarize_frame_times(&v);
    assert_eq!(s.count, 100);
    assert_eq!(s.avg_ms, 50.5);
    assert_eq!((s.min_ms, s.max_ms), (1.0, 100.0));
    assert_eq!(s.p50_ms, 50.0); // nearest rank
    assert_eq!(s.p95_ms, 95.0);
    assert_eq!(s.p99_ms, 99.0);
    assert_eq!(s.low1_fps, 10.0); // slowest 1 frame: 100 ms
    let e = summarize_frame_times(&[]);
    assert_eq!(e.count, 0);
    assert!(e.low1_fps.is_nan());
    // zero, negative and NaN frames are not counted
    let z = summarize_frame_times(&[0.0, -1.0, f32::NAN, 10.0]);
    assert_eq!(z.count, 1);
}

#[test]
fn bins_are_round() {
    assert_eq!(choose_bin_ms(0.0), 1.0);
    assert_eq!(choose_bin_ms(f64::NAN), 1.0);
    assert_eq!(choose_bin_ms(8.0), 0.1);
    assert_eq!(choose_bin_ms(40.0), 0.5);
    assert_eq!(choose_bin_ms(1e9), 100_000_000.0); // decades past 5000
    for r in [0.5, 3.0, 17.0, 250.0, 9999.0] {
        let w = choose_bin_ms(r);
        assert!(r / w <= 80.0 && r / w > 20.0 || w == 0.01, "{r} {w}");
    }
}

#[test]
fn histogram_sums_to_100_and_folds_the_tail() {
    let h = frame_time_histogram(&[1.0, 1.5, 2.5, 50.0, f32::NAN, 0.0], 1.0, 4.0);
    assert_eq!(h.len(), 4);
    assert!((h.iter().sum::<f64>() - 100.0).abs() < 1e-9);
    assert_eq!(h[1], 50.0); // 1.0 and 1.5
    assert_eq!(h[3], 25.0); // 50 ms lands in the last bin
    assert!(frame_time_histogram(&[1.0], 0.0, 4.0).is_empty());
    assert!(frame_time_histogram(&[1.0], 1.0, f64::NAN).is_empty());
}
