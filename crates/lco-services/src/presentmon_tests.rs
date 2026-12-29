use super::*;

fn file(name: &str, process: &str) -> SessionFile {
    SessionFile {
        path: PathBuf::from(format!("/captures/{name}")),
        file_name: name.into(),
        process: process.into(),
        stamp: 0,
        size: 1,
    }
}

fn entry(key: &str, name: &str) -> IndexEntry {
    IndexEntry {
        key: key.into(),
        name: name.into(),
        limit: String::new(),
        started: 1,
        ended: 2,
        pids: vec![],
    }
}

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("lco-pm-test-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn sessions_are_filtered_by_the_game() {
    let dir = scratch("index");
    let mut idx = Index::load_from(&dir.join("sessions.json"));
    idx.put("a.csv", entry("1", "Alpha"));
    idx.put("b.csv", entry("2", "Beta"));
    let all = || {
        vec![
            file("a.csv", "a.exe"),
            file("b.csv", "b.exe"),
            file("c.csv", "c.exe"),
        ]
    };
    let names = |v: Vec<SessionFile>| v.into_iter().map(|f| f.file_name).collect::<Vec<_>>();
    assert_eq!(names(sessions_for(all(), &idx, "1")), ["a.csv"]);
    assert_eq!(names(sessions_for(all(), &idx, "2")), ["b.csv"]);
    assert!(sessions_for(all(), &idx, "3").is_empty());
    assert_eq!(
        names(sessions_for(all(), &idx, "")),
        ["a.csv", "b.csv", "c.csv"],
        "no key: every one, also the ones we did not write down"
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// The list of every game's sessions has the newest first: a hidden game would be the first one named.
#[test]
fn the_sessions_of_a_hidden_game_are_left_out() {
    let dir = scratch("quiet");
    let mut idx = Index::load_from(&dir.join("sessions.json"));
    idx.put("a.csv", entry("1", "Alpha"));
    idx.put("b.csv", entry("2", "Beta"));
    // written down under a number the library no longer has: its name says whose it is
    idx.put("old.csv", entry("99", "Beta"));
    idx.put("twins.csv", entry("98", "Twins"));
    let all = [
        file("a.csv", ""),
        file("b.csv", ""),
        file("old.csv", ""),
        // recorded by PresentMon alone: only the name of the process is known
        file("c.csv", "BETA\u{2122}"),
        file("d.csv", "nobody.exe"),
        file("twins.csv", ""),
        file("two.csv", "Same name"),
    ];
    let games = |hidden: bool| {
        vec![
            (1, "Alpha", false),
            (2, "Beta", hidden),
            // two hidden games of one name: neither key can be told, the name is still theirs alone
            (3, "Twins", hidden),
            (4, "Twins", hidden),
            // one of these two is not hidden
            (5, "Same name", hidden),
            (6, "Same name", false),
        ]
    };
    let left = |hidden: bool| -> Vec<String> {
        let games = games(hidden);
        let names = NameKeys::of(games.iter().map(|g| (g.0, g.1)));
        let l = Quiet::of(games).without(all.to_vec(), &idx, &names);
        l.into_iter().map(|f| f.file_name).collect()
    };
    assert_eq!(left(true), ["a.csv", "d.csv", "two.csv"]);
    assert_eq!(left(false).len(), all.len());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_session_is_named_by_what_we_know() {
    let f = file("x.csv", "game.exe");
    assert_eq!(session_title(Some(&entry("1", "Alpha")), &f), "Alpha");
    assert_eq!(session_title(Some(&entry("1", "")), &f), "game.exe");
    assert_eq!(session_title(None, &f), "game.exe");
    assert_eq!(session_title(None, &file("x.csv", "")), "x.csv");
    assert_eq!(sessions_line(1), "1 session");
    assert_eq!(sessions_line(0), "0 sessions");
    assert_eq!(sessions_line(12), "12 sessions");
}

#[test]
fn a_late_answer_for_a_session_that_is_gone_is_dropped() {
    let a = Path::new("/captures/a.csv");
    let b = Path::new("/captures/b.csv");
    assert!(shown_answer_wanted(3, 3, Some(a), a));
    assert!(
        !shown_answer_wanted(2, 3, Some(a), a),
        "a newer ask was made"
    );
    assert!(
        !shown_answer_wanted(3, 3, None, a),
        "the session was trashed: nothing in front"
    );
    assert!(
        !shown_answer_wanted(3, 3, Some(b), a),
        "another session is in front now"
    );
}

/// the verdict: smooth, some stutter, rough, and nothing for a recording without figures
#[test]
fn the_verdict_follows_the_one_percent_low_and_the_dropped_frames() {
    assert_eq!(verdict(60.0, 57.7, 0.0), ("Smooth", 0));
    assert_eq!(verdict(60.0, 41.0, 0.0), ("Some stutter", 1));
    assert_eq!(verdict(60.0, 29.0, 0.0), ("Some stutter", 1));
    assert_eq!(verdict(60.0, 57.0, 5.0), ("Some stutter", 1));
    assert_eq!(verdict(60.0, 26.0, 0.0), ("Rough", 2));
    assert_eq!(verdict(60.0, 15.0, 0.0), ("Rough", 2));
    assert_eq!(verdict(60.0, 58.0, 12.0), ("Rough", 2));
    // a low but steady frame rate is slow, not uneven
    assert_eq!(verdict(30.0, 30.0, 0.0), ("Smooth", 0));
    assert_eq!(verdict(0.0, 0.0, 0.0), ("", -1));
    assert_eq!(verdict(f64::NAN, 1.0, 0.0), ("", -1));
    assert_eq!(verdict(60.0, f64::NAN, 0.0), ("", -1));
    // an unknown dropped share does not turn a smooth one rough
    assert_eq!(verdict(60.0, 58.0, f64::NAN), ("Smooth", 0));
}

/// the bars of a comparison row are shares of the largest figure
#[test]
fn comparison_bars_are_shares_of_the_largest() {
    assert_eq!(bars_of(&[88.0, 137.0]), vec![88.0 / 137.0, 1.0]);
    assert_eq!(bars_of(&[0.0, f64::NAN, 5.0]), vec![0.0, 0.0, 1.0]);
    assert_eq!(bars_of(&[0.0, 0.0]), vec![0.0, 0.0]);
    assert!(bars_of(&[]).is_empty());
}

/// the System tile is there when PresentMon can record or something is recorded, and its line names the newest session
#[test]
fn the_system_tile_shows_by_its_rule() {
    assert!(!tile_shown(false, 0));
    assert!(tile_shown(true, 0));
    assert!(tile_shown(false, 3));
    assert!(tile_shown(true, 3));
    assert_eq!(tile_text(1, None), "1 session");
    assert_eq!(tile_text(0, None), "0 sessions");
    assert_eq!(
        tile_text(12, Some(("Tropico 6", "60"))),
        "12 sessions \u{b7} Tropico 6, 60 fps"
    );
    assert_eq!(
        tile_text(2, Some(("Tropico 6", "\u{2013}"))),
        "2 sessions \u{b7} Tropico 6"
    );
    assert_eq!(tile_text(2, Some(("", "60"))), "2 sessions");
    let long = tile_text(2, Some(("A very long game name indeed", "")));
    assert!(long.contains('\u{2026}'));
}

/// the area under a line closes down to the bottom, one shape for each unbroken piece
#[test]
fn the_area_closes_each_piece_of_the_line() {
    assert_eq!(
        area_of("M 0 500 L 500 400 L 1000 500"),
        "M0 1000 L0 500 L 500 400 L 1000 500 L1000 1000 Z"
    );
    let two = area_of("M 0 500 L 100 500 M 600 300 L 900 300");
    assert_eq!(two.matches('Z').count(), 2);
    assert_eq!(area_of(""), "");
}

#[test]
fn chart_lines_are_squashed_to_the_plot_shape() {
    assert_eq!(
        squash("M0.0 1000.0 L500.0 500.0", 0.24),
        "M0.0 240.0 L500.0 120.0"
    );
    assert_eq!(squash("", 0.24), "");
}

#[test]
fn mode_chip_drops_the_prefix_and_deltas_are_capped() {
    assert_eq!(mode_chip("Hardware: Independent Flip"), "Independent Flip");
    assert_eq!(mode_chip("Composed"), "Composed");
    assert_eq!(
        mode_chip("Hardware Composed: Independent Flip"),
        "Composed Flip"
    );
    assert_eq!(
        short_sub("low", "0.1% low 57.7 fps, GQI 0.93"),
        "0.1% low 57.7"
    );
    assert_eq!(short_sub("p99", "95th 7.48 ms"), "95th 7.48 ms");
    assert_eq!(
        vrr_facts(
            "5th\u{2013}95th percentile 58\u{2013}62 Hz \u{b7} uneven 0.0 % (0.0 % on screen only) \u{b7} 0 stutters \u{b7} 3599 frames in 60.0 s"
        ),
        "5th\u{2013}95th percentile 58\u{2013}62 Hz\nuneven 0.0 %\n0 stutters"
    );
    assert_eq!(
        vrr_note("(VRR state unknown)", "long"),
        "VRR state unknown, judged as on."
    );
    assert_eq!(vrr_note("", "long"), "long");
    assert_eq!(cap_delta("+56 %"), "+56 %");
    assert_eq!(cap_delta("+2,973 %"), ">+999 %");
    assert_eq!(cap_delta("-1,200 %"), "<-999 %");
}

#[test]
fn the_refresh_card_has_its_own_title_and_a_short_sentence() {
    assert_eq!(vrr_title("Stable", "stable"), "Holds steady");
    assert_eq!(vrr_title("Stutter", "stutter"), "Frames hitch");
    assert_eq!(
        vrr_title("Stable \u{2014} game steady", "stable"),
        "Stable \u{2014} game steady"
    );
    assert_eq!(vrr_title("VRR is off", ""), "VRR is off");
    assert_eq!(
        vrr_short(
            "Single frames stay on screen much longer than the rest (hitches): the refresh rate drops for that frame and jumps back."
        ),
        "Single frames stay on screen much longer than the rest."
    );
    assert_eq!(
        vrr_short(
            "The refresh rate jumps between some frames (5-15 %). The game's own frame times jump."
        ),
        "The refresh rate jumps between some frames."
    );
    assert_eq!(
        vrr_short("The refresh rate holds steady from frame to frame."),
        "The refresh rate holds steady from frame to frame."
    );
}

#[test]
fn the_chart_heading_names_a_frame_above_the_top() {
    assert_eq!(chart_title("ms", ""), "Frame times (ms)");
    assert_eq!(
        chart_title("ms", "55.2 ms"),
        "Frame times (ms), slowest 55.2 ms off the top"
    );
}

#[test]
fn a_session_without_a_key_finds_its_game_by_name() {
    let names = NameKeys::of([
        (1, "Tropico 6"),
        (2, "Hades\u{2122}"),
        (3, "Doom"),
        (4, "DOOM"),
        (5, "Half-Life"),
    ]);
    // exact, and in another case
    assert_eq!(names.key_of("Tropico 6").as_deref(), Some("1"));
    assert_eq!(names.key_of("  tropico 6 ").as_deref(), Some("1"));
    // the signs and the punctuation do not count, on either side
    assert_eq!(names.key_of("Hades").as_deref(), Some("2"));
    assert_eq!(names.key_of("HADES\u{ae}").as_deref(), Some("2"));
    assert_eq!(names.key_of("Half Life").as_deref(), Some("5"));
    assert_eq!(names.key_of("Tropico: 6").as_deref(), Some("1"));
    // two games with that name: none; no game: none; nothing: none
    assert_eq!(names.key_of("Doom"), None);
    assert_eq!(names.key_of("Tropico 5"), None);
    assert_eq!(names.key_of(""), None);
    assert_eq!(names.key_of("\u{2122}"), None);
    // the same game listed twice is still one game
    let twice = NameKeys::of([(7, "Hades"), (7, "Hades")]);
    assert_eq!(twice.key_of("hades").as_deref(), Some("7"));
}

#[test]
fn the_index_key_wins_over_the_name() {
    let names = NameKeys::of([(1, "Tropico 6"), (9, "Other game")]);
    let e = entry("9", "Tropico 6");
    assert_eq!(session_key(Some(&e), "Tropico 6", &names), "9");
    // a key whose game is gone from the library (deleted, or re-added under a new id): the name finds it
    let gone = entry("77", "Tropico 6");
    assert_eq!(session_key(Some(&gone), "Tropico 6", &names), "1");
    assert_eq!(session_key(Some(&gone), "Nothing", &names), "");
    let blank = entry("", "Tropico 6");
    assert_eq!(session_key(Some(&blank), "Tropico 6", &names), "1");
    assert_eq!(session_key(None, "Tropico 6", &names), "1");
    assert_eq!(session_key(None, "Other", &names), "");
}

fn ids(l: &[&str]) -> Vec<String> {
    l.iter().map(|s| s.to_string()).collect()
}

#[test]
fn sessions_are_grouped_by_game_newest_game_first() {
    // newest first: A B A C B A
    let (order, groups) = group_order(&ids(&["a", "b", "a", "c", "b", "a"]));
    assert_eq!(order, [0, 2, 5, 1, 4, 3]);
    assert_eq!(groups, [(0, 3), (3, 2), (5, 1)]);
}

#[test]
fn runs_follow_the_order_as_it_is_and_never_move_anything() {
    assert_eq!(
        group_runs(&ids(&["a", "a", "b", "b", "b", "c"])),
        [(0, 2), (2, 3), (5, 1)]
    );
    // a key that changed after the list was made splits a game, it does not mix indexes
    assert_eq!(group_runs(&ids(&["a", "b", "a"])), [(0, 1), (1, 1), (2, 1)]);
    assert!(group_runs(&[]).is_empty());
}

#[test]
fn one_game_stays_as_it_is() {
    let (order, groups) = group_order(&ids(&["a", "a", "a"]));
    assert_eq!(order, [0, 1, 2]);
    assert_eq!(groups, [(0, 3)]);
}

#[test]
fn no_sessions_no_games() {
    let (order, groups) = group_order(&[]);
    assert!(order.is_empty() && groups.is_empty());
}

#[test]
fn unknown_games_with_one_name_group_and_keys_win() {
    // no key: the name decides ("Tropico 6" and "TROPICO: 6" are one), a key is the game whatever the name
    let g = |key: &str, title: &str| group_id(key, title);
    let list = vec![
        g("", "Tropico 6"),
        g("7", "Other"),
        g("", "TROPICO: 6"),
        g("7", "Renamed"),
        g("", "Other"),
    ];
    assert_eq!(list[0], list[2]);
    assert_eq!(list[1], list[3]);
    assert_ne!(
        list[1], list[4],
        "an unknown game called Other is not game 7"
    );
    let (order, groups) = group_order(&list);
    assert_eq!(order, [0, 2, 1, 3, 4]);
    assert_eq!(groups, [(0, 2), (2, 2), (4, 1)]);
}

#[test]
fn the_page_line_counts_games_and_sessions() {
    assert_eq!(games_line(1, 1), "1 game \u{b7} 1 session");
    assert_eq!(games_line(3, 12), "3 games \u{b7} 12 sessions");
}
