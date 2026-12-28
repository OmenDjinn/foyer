use super::*;

fn opts(args: &[&str]) -> CheckOptions {
    let a = Args::parse(args.iter().map(|s| s.to_string()).collect()).unwrap();
    check_options(&a)
}

#[test]
fn check_runs_every_mock_case_by_default_and_only_the_normal_one_when_quick() {
    // r16-TG-2: a library of 5000 games is among the default cases
    let all = opts(&["check", "x"]).mock_cases;
    assert_eq!(all.len(), MockCase::all().len());
    assert!(all.contains(&MockCase::Many(5000)), "{all:?}");
    assert!(all.contains(&MockCase::Empty) && all.contains(&MockCase::Rtl));
    assert_eq!(
        opts(&["check", "x", "--quick"]).mock_cases,
        vec![MockCase::Normal]
    );
    // --mock N adds a case to whichever set is in use
    let m = opts(&["check", "x", "--mock", "7"]).mock_cases;
    assert_eq!(m.len(), all.len() + 1);
    assert_eq!(m.last(), Some(&MockCase::Many(7)));
    let q = opts(&["check", "x", "--quick", "--mock", "7"]).mock_cases;
    assert_eq!(q, vec![MockCase::Normal, MockCase::Many(7)]);
}

#[test]
fn pack_and_install_check_every_data_case() {
    // r22-CC-6
    let o = super::gate_options();
    assert!(o.instantiate);
    assert_eq!(o.mock_cases, MockCase::all());
}

fn parse(args: &[&str]) -> Result<super::Args, String> {
    super::Args::parse(args.iter().map(|s| s.to_string()).collect())
}

#[test]
fn a_flag_a_command_does_not_read_is_a_usage_error_and_a_huge_timeout_too() {
    // r22-CC-7
    assert!(parse(&["pack", "x", "--json"]).is_err());
    assert!(parse(&["pack", "x", "--strict"]).is_err());
    assert!(parse(&["list", "--quick"]).is_err());
    assert!(parse(&["check", "x", "--json", "--quick"]).is_ok());
    assert!(parse(&["pack", "x", "--timeout", "30"]).is_ok());
    assert!(parse(&["check", "x", "--timeout", "1e300"]).is_err());
    assert!(parse(&["check", "x", "--timeout", "3601"]).is_err());
    assert!(parse(&["check", "x", "--timeout", "3600"]).is_ok());
}
