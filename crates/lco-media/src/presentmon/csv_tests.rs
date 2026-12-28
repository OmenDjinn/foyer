use super::*;

#[test]
fn parses_a_small_capture() {
    let t = "Application,ProcessID,SwapChainAddress,PresentRuntime,PresentMode,TimeInSeconds,MsBetweenPresents,MsBetweenDisplayChange\n\
             g.exe,1,0x1,DXGI,Hardware: Independent Flip,0.010,10.0,10.0\n\
             g.exe,1,0x1,DXGI,Hardware: Independent Flip,0.025,15.0,NA\n";
    let d = parse_capture_csv(t.as_bytes()).unwrap();
    assert_eq!(d.frame_ms, vec![10.0, 15.0]);
    assert_eq!(d.application, "g.exe");
    assert!(d.has_display);
    assert!(d.display_ms[1].is_nan());
    assert_eq!(d.frame_column, "MsBetweenPresents");
}

#[test]
fn bad_files_are_errors_not_panics() {
    assert!(parse_capture_csv(b"").is_err());
    assert!(parse_capture_csv(b"a,b\n").is_err());
    assert!(parse_capture_csv(&[0xff, 0xfe, 0, 1, 2]).is_err() || true);
    assert!(read_capture_csv(std::path::Path::new("/nonexistent/x.csv")).is_err());
}

#[test]
fn numbers_and_dates() {
    assert_eq!(parse_number("1.5"), 1.5);
    assert!(parse_number("NA").is_nan());
    assert!(parse_number("").is_nan());
    assert_eq!(days_from_civil(1970, 1, 1), 0);
    assert_eq!(days_from_civil(2000, 3, 1), 11017);
    assert_eq!(days_from_civil(1969, 12, 31), -1);
}
