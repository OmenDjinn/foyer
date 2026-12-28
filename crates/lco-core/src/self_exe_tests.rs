use super::*;

#[test]
fn a_path_that_still_holds_the_program_is_started_as_it_is() {
    let exe = Path::new("/home/u/.local/bin/lutris-console");
    assert_eq!(pick(exe, true), (exe.to_path_buf(), None));
}

#[test]
fn a_replaced_program_starts_from_the_kept_file_under_its_own_name() {
    let exe = Path::new("/home/u/.local/bin/lutris-console (deleted)");
    let (file, arg0) = pick(exe, false);
    assert_eq!(file, Path::new("/proc/self/exe"));
    assert_eq!(
        arg0.as_deref(),
        Some(OsStr::new("/home/u/.local/bin/lutris-console"))
    );
    // a file that is gone without the kernel's mark keeps its whole path
    let (_, arg0) = pick(Path::new("/opt/lutris-console"), false);
    assert_eq!(arg0.as_deref(), Some(OsStr::new("/opt/lutris-console")));
}

#[test]
fn this_test_program_still_holds_its_own_file() {
    let exe = std::env::current_exe().unwrap();
    assert!(holds_this(&exe));
    assert_eq!(path(), Some(exe.clone()));
    assert_eq!(command().unwrap().get_program(), exe.as_os_str());
}

#[test]
fn only_a_process_named_exe_takes_its_name_back() {
    let arg0 = OsStr::new("/home/u/.local/bin/lutris-console");
    assert_eq!(
        name_to_restore("exe", Some(arg0)),
        Some(OsStr::new("lutris-console"))
    );
    assert_eq!(name_to_restore("lutris-console", Some(arg0)), None);
    assert_eq!(name_to_restore("exe", None), None);
    assert_eq!(
        name_to_restore("exe", Some(OsStr::new("/proc/self/exe"))),
        None
    );
}

/// The whole case, for real: a copy of this test program removes its own file and puts another
/// one in its place (an install), then starts itself with [`command`]. The new process must be
/// this program (it runs this test), carry the old path as `argv[0]` and, after
/// [`restore_name`], the old name.
#[test]
fn a_program_whose_file_was_replaced_still_starts_itself() {
    const STEP: &str = "LCO_SELF_EXE_STEP";
    const NAME: &str = "self_exe::tests::a_program_whose_file_was_replaced_still_starts_itself";
    let comm = || {
        std::fs::read_to_string("/proc/self/comm")
            .unwrap()
            .trim_end()
            .to_string()
    };
    match std::env::var(STEP).as_deref() {
        Ok("started") => {
            let before = comm();
            restore_name();
            let arg0 = std::env::args_os().next().unwrap();
            println!(
                "SEEN before={before} after={} arg0={}",
                comm(),
                arg0.to_string_lossy()
            );
            return;
        }
        Ok("replace") => {
            use std::os::unix::fs::PermissionsExt;
            let own = std::env::current_exe().unwrap();
            std::fs::remove_file(&own).unwrap();
            std::fs::write(&own, "#!/bin/sh\nexit 3\n").unwrap();
            std::fs::set_permissions(&own, std::fs::Permissions::from_mode(0o755)).unwrap();
            let exe = std::env::current_exe().unwrap();
            assert!(exe.to_string_lossy().ends_with(" (deleted)"), "{exe:?}");
            assert!(!holds_this(&own));
            assert_eq!(path(), Some(own));
            let out = command()
                .unwrap()
                .args([NAME, "--exact", "--nocapture", "--test-threads=1"])
                .env(STEP, "started")
                .output()
                .unwrap();
            print!("{}", String::from_utf8_lossy(&out.stdout));
            assert!(
                out.status.success(),
                "{}",
                String::from_utf8_lossy(&out.stderr)
            );
            return;
        }
        _ => {}
    }
    let dir = tempfile::tempdir().unwrap();
    let prog = dir.path().join("lco-prog");
    std::fs::copy(std::env::current_exe().unwrap(), &prog).unwrap();
    let out = Command::new(&prog)
        .args([NAME, "--exact", "--nocapture", "--test-threads=1"])
        .env(STEP, "replace")
        .output()
        .unwrap();
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let want = format!("SEEN before=exe after=lco-prog arg0={}", prog.display());
    assert!(out.status.success() && said.contains(&want), "{said}");
}
