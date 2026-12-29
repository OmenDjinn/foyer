use super::*;

/// A `/proc` with these processes: (pid, state, start time)
fn proc(dir: &Path, of: &[(u32, char, u64)]) {
    for (pid, state, start) in of {
        let d = dir.join(pid.to_string());
        std::fs::create_dir_all(&d).unwrap();
        let zeros = "0 ".repeat(17);
        std::fs::write(
            d.join("stat"),
            format!("{pid} (game.exe) {state} 1 {zeros}{start} 0"),
        )
        .unwrap();
    }
}

#[test]
fn a_game_that_stands_still_keeps_what_was_chosen_last() {
    let (run, root) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (dir, p) = (run.path(), root.path());
    proc(p, &[(50, 'T', 900), (60, 'T', 901)]);
    assert_eq!(chosen(dir, p, 7, 50), None);
    for pct in [75, 80, 85, 90, 95, 100] {
        assert!(keep(dir, p, 7, 50, pct));
        assert_eq!(chosen(dir, p, 7, 50), Some(pct));
    }
    assert!(keep(dir, p, 8, 60, 30));
    // another stream, or a stream of that number of another process
    assert_eq!(chosen(dir, p, 9, 50), None);
    assert_eq!(chosen(dir, p, 7, 60), None);
    let of = |stream, pid, start, pct| Chosen {
        stream,
        pid,
        start,
        pct,
    };
    assert_eq!(take(dir, p), [of(7, 50, 900, 100), of(8, 60, 901, 30)]);
    // once
    assert_eq!(take(dir, p), []);
    assert_eq!(chosen(dir, p, 7, 50), None);
    assert_eq!(std::fs::read_dir(dir).unwrap().count(), 0);
}

#[test]
fn one_that_runs_is_told_itself() {
    let (run, root) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (dir, p) = (run.path(), root.path());
    proc(p, &[(50, 'T', 900)]);
    assert!(keep(dir, p, 7, 50, 75));
    // it goes on: the volume that counts is the stream's own again
    proc(p, &[(50, 'S', 900)]);
    assert_eq!(chosen(dir, p, 7, 50), None);
    assert!(!keep(dir, p, 7, 50, 80));
    assert_eq!(take(dir, p), [], "the older choice is not set after it");
    // nobody there
    assert!(!keep(dir, p, 7, 51, 80));
}

#[test]
fn a_later_process_with_its_pid_is_another_one() {
    let (run, root) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (dir, p) = (run.path(), root.path());
    proc(p, &[(50, 'T', 900)]);
    assert!(keep(dir, p, 7, 50, 75));
    proc(p, &[(50, 'T', 1200)]);
    assert_eq!(chosen(dir, p, 7, 50), None);
    assert_eq!(take(dir, p), []);
}

#[test]
fn what_is_no_line_is_left_out() {
    assert_eq!(parse("\n7 50\nx 1 2 3\n7 50 900 101 5\n").len(), 1);
}
