use super::*;

fn tmp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("lco-pm-lib-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn local(y: i32, mo: i32, d: i32, h: i32, mi: i32, s: i32) -> i64 {
    local_to_unix([y, mo, d, h, mi, s]).unwrap()
}

#[test]
fn names_are_parsed() {
    assert_eq!(
        parse_pmcap("pmcap-Some-Game.exe-251203-211405.csv"),
        Some(("Some-Game.exe".to_string(), [2025, 12, 3, 21, 14, 5]))
    );
    assert_eq!(parse_pmcap("pmcap-a-000101-000000.csv").unwrap().0, "a");
    assert_eq!(parse_pmcap("pmcap--251203-211405.csv"), None);
    assert_eq!(parse_pmcap("pmcap-x-25120-211405.csv"), None);
    assert_eq!(parse_pmcap("pmcap-x-251203-2114055.csv"), None);
    assert_eq!(parse_pmcap("other.csv"), None);
    // non-ASCII near the tail must not panic (byte offset inside a character)
    assert_eq!(parse_pmcap("pmcap-\u{e9}123456789012.csv"), None);
    assert_eq!(parse_pmcap("pmcap-ab\u{e9}-251203-21140\u{e9}.csv"), None);
    assert_eq!(
        parse_pmcap("pmcap-J\u{e9}u-251203-211405.csv").unwrap().0,
        "J\u{e9}u"
    );
    assert_eq!(parse_pmcap("pmcap-x-251203-211405.txt"), None);
    assert!(local_to_unix([2025, 13, 3, 1, 1, 1]).is_none());
    assert!(local_to_unix([2025, 2, 30, 1, 1, 1]).is_none());
    assert!(local_to_unix([2025, 2, 28, 24, 0, 0]).is_none());
    assert!(local_to_unix([2024, 2, 29, 23, 59, 59]).is_some());
}

#[test]
fn listing_is_newest_first() {
    let d = tmp("list");
    for (n, body) in [
        ("pmcap-game.exe-251203-211405.csv", "a,b\n"),
        ("pmcap-game.exe-251204-080000.csv", "a,b\n1,2\n"),
        ("pmcap-other-251203-211405.csv", "x\n"),
        ("my own capture.csv", "x\n"),
        ("pmcap-bad-251399-000000.csv", "x\n"),
        ("readme.txt", "no"),
        ("UPPER.CSV", "no"),
    ] {
        std::fs::write(d.join(n), body).unwrap();
    }
    std::fs::create_dir(d.join("folder.csv")).unwrap();
    let l = list_sessions(&d);
    let names: Vec<&str> = l.iter().map(|s| s.file_name.as_str()).collect();
    // the two files with the same stamp: later name first; files that do not parse use the mtime (now)
    assert_eq!(l.len(), 5, "{names:?}");
    let pos = |n: &str| names.iter().position(|x| *x == n).unwrap();
    assert!(pos("pmcap-game.exe-251204-080000.csv") < pos("pmcap-game.exe-251203-211405.csv"));
    assert!(pos("pmcap-other-251203-211405.csv") < pos("pmcap-game.exe-251203-211405.csv"));
    let g = &l[pos("pmcap-game.exe-251204-080000.csv")];
    assert_eq!(g.process, "game.exe");
    assert_eq!(g.stamp, local(2025, 12, 4, 8, 0, 0));
    assert_eq!(g.size, 8);
    let own = &l[pos("my own capture.csv")];
    assert_eq!(own.process, "");
    assert!(own.stamp > local(2025, 12, 5, 0, 0, 0));
    // the invalid date falls back to the file time and has no process
    assert_eq!(l[pos("pmcap-bad-251399-000000.csv")].process, "");
    assert!(list_sessions(&d.join("missing")).is_empty());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn file_names_are_made() {
    let t = local(2025, 12, 3, 21, 14, 5);
    assert_eq!(
        session_file_name("Some Game", t),
        "pmcap-Some Game-251203-211405.csv"
    );
    assert_eq!(
        session_file_name("a/b\nc", t),
        "pmcap-a_b_c-251203-211405.csv"
    );
    assert_eq!(
        session_file_name("  padded  ", t),
        "pmcap-padded-251203-211405.csv"
    );
    let long = "x".repeat(200);
    assert_eq!(
        session_file_name(&long, t),
        format!("pmcap-{}-251203-211405.csv", "x".repeat(80))
    );
    assert!(session_file_name("", t).starts_with("pmcap-game-"));
    // what it makes is what list_sessions reads back
    let d = tmp("names");
    let n = session_file_name("Elden Ring", t);
    std::fs::write(d.join(&n), "x").unwrap();
    let l = list_sessions(&d);
    assert_eq!((l[0].process.as_str(), l[0].stamp), ("Elden Ring", t));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn index_round_trips() {
    let d = tmp("index");
    let path = d.join("sub/sessions.json");
    let mut i = Index::load_from(&path);
    assert!(i.get("a.csv").is_none());
    i.put(
        "a.csv",
        IndexEntry {
            key: "lutris:5".into(),
            name: "A Game".into(),
            limit: "60".into(),
            started: 100,
            ended: 200,
            pids: vec![11, 12],
        },
    );
    i.put("b.csv", IndexEntry::default());
    i.save().unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(
        text.contains("\"v\": 1") && text.contains("\"sessions\""),
        "{text}"
    );
    let mut j = Index::load_from(&path);
    assert_eq!(j.get("a.csv").unwrap().name, "A Game");
    assert_eq!(j.get("a.csv").unwrap().ended, 200);
    assert_eq!(j.remove("b.csv"), Some(IndexEntry::default()));
    j.save().unwrap();
    assert!(Index::load_from(&path).get("b.csv").is_none());
    // no temp files left behind, and a damaged file reads as empty
    assert_eq!(
        std::fs::read_dir(path.parent().unwrap()).unwrap().count(),
        1
    );
    std::fs::write(&path, "{broken").unwrap();
    assert!(Index::load_from(&path).get("a.csv").is_none());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn trash_moves_never_deletes() {
    let d = tmp("trash");
    let trash_dir = d.join("Trash");
    let cap = d.join("caps");
    std::fs::create_dir_all(&cap).unwrap();
    let f = cap.join("pmcap-g-251203-211405.csv");
    std::fs::write(&f, "one").unwrap();
    trash_in(&trash_dir, &f).unwrap();
    assert!(!f.exists());
    assert_eq!(
        std::fs::read_to_string(trash_dir.join("files/pmcap-g-251203-211405.csv")).unwrap(),
        "one"
    );
    let info = std::fs::read_to_string(trash_dir.join("info/pmcap-g-251203-211405.csv.trashinfo"))
        .unwrap();
    assert!(info.starts_with("[Trash Info]\nPath="), "{info}");
    assert!(
        info.contains(&format!(
            "Path={}/caps/pmcap-g-251203-211405.csv",
            lco_core::trash::percent_encode_path(&d.to_string_lossy())
        )),
        "{info}"
    );
    assert!(info.contains("DeletionDate="));
    // the same name again gets a new name; nothing is overwritten
    std::fs::write(&f, "two").unwrap();
    trash_in(&trash_dir, &f).unwrap();
    assert_eq!(
        std::fs::read_to_string(trash_dir.join("files/pmcap-g-251203-211405.csv")).unwrap(),
        "one"
    );
    assert_eq!(
        std::fs::read_to_string(trash_dir.join("files/pmcap-g-251203-211405.1.csv")).unwrap(),
        "two"
    );
    assert!(
        trash_dir
            .join("info/pmcap-g-251203-211405.1.csv.trashinfo")
            .is_file()
    );
    // only .csv files, only regular files
    let other = cap.join("notes.txt");
    std::fs::write(&other, "x").unwrap();
    assert!(trash_in(&trash_dir, &other).is_err());
    assert!(other.exists());
    assert!(trash_in(&trash_dir, &cap).is_err());
    assert!(trash_in(&trash_dir, &cap.join("missing.csv")).is_err());
    // a name with spaces and non-ASCII is percent-encoded in the info file
    let odd = cap.join("pmcap-Caf\u{e9} Game-251203-211405.csv");
    std::fs::write(&odd, "x").unwrap();
    trash_in(&trash_dir, &odd).unwrap();
    let info = std::fs::read_to_string(trash_dir.join("info").join(format!(
        "{}.trashinfo",
        odd.file_name().unwrap().to_string_lossy()
    )))
    .unwrap();
    assert!(info.contains("Caf%C3%A9%20Game"), "{info}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn an_entry_without_a_file_is_pruned_unless_it_records() {
    let d = tmp("prune");
    let mut i = Index::load_from(&d.join("sessions.json"));
    for n in ["here.csv", "gone.csv", "recording.csv"] {
        i.put(n, IndexEntry::default());
    }
    std::fs::write(d.join("here.csv"), "a\n1\n").unwrap();
    assert_eq!(i.prune_missing(&d, |n| n == "recording.csv"), 1);
    assert!(i.get("here.csv").is_some() && i.get("recording.csv").is_some());
    assert!(i.get("gone.csv").is_none());
    assert_eq!(
        i.prune_missing(&d, |_| false),
        1,
        "the recorder is over now"
    );
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_capture_has_rows_when_something_follows_the_header() {
    let d = tmp("rows");
    let f = d.join("a.csv");
    assert!(!capture_has_rows(&f), "no file");
    std::fs::write(&f, "Application,ProcessID\n").unwrap();
    assert!(!capture_has_rows(&f), "header only");
    std::fs::write(&f, "Application,ProcessID\n\n  \n").unwrap();
    assert!(!capture_has_rows(&f), "blank lines are no rows");
    std::fs::write(&f, "Application,ProcessID\ng.exe,1").unwrap();
    assert!(capture_has_rows(&f), "a last row without a newline");
    let _ = std::fs::remove_dir_all(d);
}
