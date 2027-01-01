use super::*;

fn rec(id: &str, state: State, done: u64, total: u64, speed: u64, added: u64, fin: u64) -> Record {
    Record {
        id: id.into(),
        name: format!("file {id}"),
        state,
        done,
        total,
        speed,
        added_at: added,
        finished_at: fin,
        ..Default::default()
    }
}

#[test]
fn words_of_the_settings() {
    assert_eq!(simultaneous_text(1), "1 at a time");
    assert_eq!(simultaneous_text(3), "3 at once");
    assert_eq!(simultaneous(0), 1);
    assert_eq!(simultaneous(99), 8);
    assert_eq!(speed_text(0), "No limit");
    assert_eq!(speed_text(512), "512 KB/s");
    assert_eq!(speed_text(5120), "5 MB/s");
    assert_eq!(speed_text(1536), "1.5 MB/s");
    assert_eq!(aria2_limit(0), "0");
    assert_eq!(aria2_limit(5120), "5120K");
    assert_eq!(varia_limit(0), "0M");
    assert_eq!(varia_limit(51200), "50M");
    assert_eq!(varia_limit(1536), "1536K");
}

#[test]
fn words_of_sizes_rates_and_time() {
    assert_eq!(size_text(0), "0 B");
    assert_eq!(size_text(900), "900 B");
    assert_eq!(size_text(512 * 1024), "512 KB");
    assert_eq!(size_text(312 * 1024 * 1024), "312 MB");
    assert_eq!(size_text(1_288_490_189), "1.2 GB");
    assert_eq!(size_text(12 * 1024 * 1024 * 1024), "12 GB");
    assert_eq!(size_text(1024 * 1024 * 1024), "1 GB");
    assert_eq!(rate_text(5 << 20), "5 MB/s");
    assert_eq!(size_of_text(0, 0), "");
    assert_eq!(size_of_text(10 * 1024 * 1024, 0), "10 MB");
    assert_eq!(
        size_of_text(312 * 1024 * 1024, 1_288_490_189),
        "312 MB of 1.2 GB"
    );
    assert_eq!(size_of_text(5, 5), "5 B");
    assert_eq!(rate_text(0), "");
    assert_eq!(rate_text(860_160), "840 KB/s");
    assert_eq!(rate_text(3_565_158), "3.4 MB/s");
    assert_eq!(rate_text(12 * 1024 * 1024), "12 MB/s");
    assert_eq!(percent_text(-1.0), "");
    assert_eq!(percent_text(0.419), "41%");
    assert_eq!(percent_text(2.0), "100%");
    assert_eq!(eta(0, 0, 10), None);
    assert_eq!(eta(50, 100, 0), None);
    assert_eq!(eta(50, 100, 7), Some(8));
    assert_eq!(eta(100, 100, 7), None);
    assert_eq!(left_text(30), "under a minute left");
    assert_eq!(left_text(61), "about 2 min left");
    assert_eq!(left_text(3600), "about 1 h left");
    assert_eq!(left_text(4800), "about 1 h 20 min left");
}

#[test]
fn a_records_side_words() {
    let mut r = rec("a", State::Active, 50 << 20, 100 << 20, 5 << 20, 1, 0);
    assert_eq!(side_text(&r), "5 MB/s · under a minute left");
    r.speed = 0;
    assert_eq!(side_text(&r), "50%");
    r.total = 0;
    assert_eq!(side_text(&r), "starting");
    r.state = State::Waiting;
    assert_eq!(side_text(&r), "waiting");
    r.state = State::Paused;
    assert_eq!(side_text(&r), "paused");
    r.state = State::Done;
    assert_eq!(side_text(&r), "done");
    assert_eq!(r.progress(), 1.0);
    r.state = State::Failed;
    assert_eq!(side_text(&r), "failed");
    r.error = "the server could not be reached".into();
    assert_eq!(side_text(&r), "the server could not be reached");
}

#[test]
fn aria2_errors_in_words() {
    assert_eq!(
        error_words("1", "Failed to establish connection, cause: refused"),
        "the server could not be reached"
    );
    assert_eq!(
        error_words("22", "The response status is not successful. status=403"),
        "the server refused the download"
    );
    assert_eq!(error_words("4", ""), "the file was not found on the server");
    // aria2-next's own
    assert_eq!(
        error_words("22", "HTTP 403"),
        "the server refused the download"
    );
    assert_eq!(
        error_words("6", "Failed to connect to 127.0.0.1 port 1"),
        "the server could not be reached"
    );
    assert_eq!(error_words("9", "x"), "not enough room on the disk");
    assert_eq!(error_words("99", " Something odd "), "Something odd");
    assert_eq!(error_words("99", ""), "failed");
    // a signed address never comes out with its key
    assert_eq!(
        error_words(
            "",
            "No URI to use: https://cdn.example/f.zip?key=abc&expires=1"
        ),
        "No URI to use: https://cdn.example/f.zip"
    );
}

/// The messages are aria2 1.37's own, then aria2-next's.
#[test]
fn what_ends_a_download_and_what_only_holds_it_up() {
    let status = |n: u16| format!("The response status is not successful. status={n}");
    for (code, message, is) in [
        (
            "1",
            "Failed to establish connection, cause: Connection refused",
            Ending::Passing,
        ),
        ("2", "Timeout.", Ending::Passing),
        ("6", "Network problem has occurred.", Ending::Passing),
        (
            "19",
            "Failed to resolve the hostname x.y, cause: Temporary failure",
            Ending::Passing,
        ),
        ("22", &status(500), Ending::Passing),
        ("22", &status(429), Ending::Passing),
        ("29", "", Ending::Passing),
        ("22", &status(403), Ending::Refused),
        ("22", &status(410), Ending::Refused),
        ("3", "Resource not found", Ending::Refused),
        ("24", "Authorization failed.", Ending::Refused),
        ("1", "Download aborted.", Ending::Misfit),
        ("8", "Invalid range header.", Ending::Misfit),
        ("22", "HTTP 403", Ending::Refused),
        ("3", "HTTP 404", Ending::Refused),
        ("24", "HTTP 401: authorization failed", Ending::Refused),
        ("29", "HTTP 429", Ending::Passing),
        ("6", "HTTP 500", Ending::Passing),
        ("2", "Connection stalled", Ending::Passing),
        ("8", "The remote file keeps changing (x)", Ending::Misfit),
        ("9", "Not enough disk space available", Ending::Final),
        ("17", "", Ending::Final),
        ("", "", Ending::Final),
    ] {
        assert_eq!(ending(code, message), is, "{code} {message}");
    }
}

#[test]
fn why_it_waits_is_on_the_row() {
    let mut r = rec("a", State::Waiting, 5, 10, 0, 1, 0);
    assert_eq!(side_text(&r), "waiting");
    r.hold = "waiting for the internet".into();
    assert_eq!(side_text(&r), "waiting for the internet");
}

#[test]
fn a_link_works_until_shortly_before_it_expires() {
    let mut f = NexusFile {
        expires: 1000,
        ..Default::default()
    };
    assert!(f.link_works(900));
    assert!(!f.link_works(990));
    f.expires = 0;
    assert!(!f.link_works(1));
}

#[test]
fn sections_in_order() {
    let rs = vec![
        rec("done-old", State::Done, 1, 1, 0, 1, 100),
        rec("wait-2", State::Waiting, 0, 0, 0, 5, 0),
        rec("paused", State::Paused, 1, 2, 0, 2, 0),
        rec("active", State::Active, 1, 2, 1, 3, 0),
        rec("wait-1", State::Waiting, 0, 0, 0, 4, 0),
        rec("failed-new", State::Failed, 0, 0, 0, 1, 200),
    ];
    let s = sections(&rs);
    assert_eq!(s.len(), 3);
    assert_eq!(s[0].head, "Downloading");
    assert_eq!(s[0].rows, vec![3, 2], "active first, then paused");
    assert_eq!(s[1].head, "Waiting");
    assert_eq!(s[1].rows, vec![4, 1], "by the time added");
    assert_eq!(s[2].head, "Done");
    assert_eq!(s[2].rows, vec![5, 0], "newest finished first");
    assert!(sections(&[]).is_empty());
    let only_done = vec![rec("d", State::Done, 1, 1, 0, 1, 1)];
    assert_eq!(sections(&only_done).len(), 1);
}

#[test]
fn the_summary_line() {
    assert_eq!(summary_line(&[]), "");
    let rs = vec![
        rec("a", State::Active, 1, 2, 2 << 20, 1, 0),
        rec("b", State::Active, 1, 2, 1_468_006, 1, 0),
        rec("w", State::Waiting, 0, 0, 0, 1, 0),
        rec("d", State::Done, 1, 1, 0, 1, 1),
    ];
    assert_eq!(summary_line(&rs), "2 downloading · 3.4 MB/s · 1 waiting");
    let rs = vec![
        rec("p", State::Paused, 1, 2, 0, 1, 0),
        rec("d", State::Done, 1, 1, 0, 1, 1),
    ];
    assert_eq!(summary_line(&rs), "1 paused");
    let rs = vec![
        rec("d", State::Done, 1, 1, 0, 1, 1),
        rec("e", State::Done, 1, 1, 0, 1, 1),
        rec("f", State::Failed, 0, 0, 0, 1, 1),
    ];
    assert_eq!(summary_line(&rs), "2 done · 1 failed");
}

#[test]
fn total_progress_counts_only_active_bytes() {
    assert_eq!(total_progress(&[]), -1.0);
    let rs = vec![
        rec("a", State::Active, 25, 100, 1, 1, 0),
        rec("b", State::Active, 75, 100, 1, 1, 0),
        rec("w", State::Waiting, 0, 100, 0, 1, 0),
        rec("u", State::Active, 5, 0, 1, 1, 0),
    ];
    assert_eq!(total_progress(&rs), 0.5);
}

#[test]
fn file_names_and_folders() {
    assert_eq!(
        safe_name("  ../a/b\\c\u{1}.zip. "),
        "_a_b_c_.zip",
        "no path parts, no hidden file"
    );
    assert_eq!(safe_name(""), "download");
    assert_eq!(safe_name("..."), "download");
    let home = Path::new("/home/me");
    assert_eq!(
        folder(home, Some(Path::new("/home/me/Downloads"))),
        PathBuf::from("/home/me/Downloads/Foyer")
    );
    assert_eq!(
        folder(home, None),
        PathBuf::from("/home/me/Downloads/Foyer")
    );
    assert_eq!(
        folder_text(Path::new("/home/me/Downloads/Foyer"), home),
        "~/Downloads/Foyer"
    );
    assert_eq!(folder_text(Path::new("/mnt/x/Foyer"), home), "/mnt/x/Foyer");
    assert_eq!(
        varia_conf_path(home),
        PathBuf::from("/home/me/.var/app/io.github.giantpinkrobots.varia/data/varia.conf")
    );
}

#[test]
fn varias_settings_file_is_patched_and_the_rest_kept() {
    let text = r#"{"download_directory": "/x", "download_simultaneous_amount": "1", "download_speed_limit": "50M", "download_speed_limit_enabled": "1", "remote": "0"}"#;
    let out = varia_conf_patch(text, 3, 0).unwrap().unwrap();
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["download_directory"], "/x");
    assert_eq!(v["remote"], "0");
    assert_eq!(v["download_simultaneous_amount"], "3");
    assert_eq!(v["download_speed_limit"], "0M");
    assert_eq!(v["download_speed_limit_enabled"], "0");
    // already so: nothing to write
    assert_eq!(varia_conf_patch(&out, 3, 0).unwrap(), None);
    let out2 = varia_conf_patch(&out, 5, 10240).unwrap().unwrap();
    let v: serde_json::Value = serde_json::from_str(&out2).unwrap();
    assert_eq!(v["download_speed_limit"], "10M");
    assert_eq!(v["download_speed_limit_enabled"], "1");
    assert!(varia_conf_patch("[1,2]", 1, 0).is_err());
    assert!(varia_conf_patch("not json", 1, 0).is_err());
}

#[test]
fn varia_is_found_by_its_command_line() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    std::fs::create_dir_all(p.join("123")).unwrap();
    std::fs::write(
        p.join("123/cmdline"),
        b"python3\0/x/varia-py.py\0/app/bin/aria2c\0",
    )
    .unwrap();
    std::fs::create_dir_all(p.join("self")).unwrap();
    std::fs::write(p.join("self/cmdline"), b"varia-py.py").unwrap();
    assert!(varia_running_in(p));
    std::fs::write(p.join("123/cmdline"), b"python3\0other.py\0").unwrap();
    assert!(!varia_running_in(p), "self is not a pid folder");
    assert!(!varia_running_in(Path::new("/nonexistent-proc")));
}

#[test]
fn the_file_of_an_address_has_no_query_and_reads_plainly() {
    assert_eq!(
        file_of_url(
            "https://cf-files.nexusmods.com/cdn/3333/107/CET-1.39.2.zip?md5=abc&expires=1&user_id=1"
        ),
        "CET-1.39.2.zip"
    );
    assert_eq!(
        file_of_url("https://x.example/My%20Mod.7z#frag"),
        "My Mod.7z"
    );
    assert_eq!(file_of_url("https://x.example/bad%zz.zip"), "bad%zz.zip");
    assert_eq!(file_of_url("https://x.example/"), "the file");
    assert_eq!(file_of_url("https://x.example"), "the file");
    assert_eq!(file_of_url(""), "the file");
}
