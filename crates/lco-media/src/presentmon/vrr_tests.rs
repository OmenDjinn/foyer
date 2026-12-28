use super::*;

#[test]
fn labels_and_severity() {
    assert_eq!(stability_label(VrrStability::None), "");
    assert_eq!(stability_label(VrrStability::BelowRange), "below range");
    assert_eq!(stability_label(VrrStability::AtMax), "at max");
    assert_eq!(stability_severity(VrrStability::None), -1);
    assert_eq!(stability_severity(VrrStability::Stable), 0);
    assert_eq!(stability_severity(VrrStability::Jittery), 1);
    assert_eq!(stability_severity(VrrStability::Unstable), 2);
    assert_eq!(state_label(VrrState::NoData), "no data");
}

#[test]
fn no_frames_is_no_data() {
    let r = analyze_vrr(&[], &VrrContext::default(), &VrrOptions::default());
    assert_eq!(r.state, VrrState::NoData);
    assert_eq!(r.stability, VrrStability::None);
}
