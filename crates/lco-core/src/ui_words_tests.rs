use super::*;

#[test]
fn only_the_two_button_stop_and_power_questions_are_compact() {
    assert!(dialog_confirm("stop", 2));
    assert!(dialog_confirm("power", 2));
    assert!(!dialog_confirm("stop", 3));
    assert!(!dialog_confirm("saves", 2));
    assert!(!dialog_confirm("", 2));
}

#[test]
fn b_answers_the_cancel_index_or_a_lone_button() {
    assert_eq!(dialog_cancel(1, 2, "confirm"), Some(1));
    assert_eq!(dialog_cancel(0, 3, "confirm"), Some(0));
    assert_eq!(dialog_cancel(2, 2, "confirm"), None);
    assert_eq!(dialog_cancel(-1, 2, "confirm"), None);
    assert_eq!(dialog_cancel(-1, 1, "info"), Some(0));
    assert_eq!(dialog_cancel(5, 1, "error"), Some(0));
    assert_eq!(dialog_cancel(-1, 1, "progress"), None);
    assert_eq!(dialog_cancel(-1, 0, "info"), None);
    // a cancel index in range wins even for a progress dialog
    assert_eq!(dialog_cancel(0, 1, "progress"), Some(0));
}

#[test]
fn a_toast_says_its_percent_rounded_like_slint() {
    assert_eq!(toast_shown("Copying", -1.0), "Copying");
    assert_eq!(toast_shown("Copying", 0.0), "Copying  0%");
    assert_eq!(toast_shown("Copying", 0.425), "Copying  43%");
    assert_eq!(toast_shown("Copying", 0.994), "Copying  99%");
    assert_eq!(toast_shown("Copying", 1.0), "Copying  100%");
    assert_eq!(toast_shown("", 0.5), "  50%");
}

#[test]
fn the_notice_toast_is_pinned_and_a_press_follows_the_label() {
    assert!(toast_pinned("notice"));
    assert!(!toast_pinned("main"));
    assert!(!toast_pinned("toast:1"));
    assert_eq!(toast_press(""), Press::Dismiss);
    assert_eq!(toast_press("Undo"), Press::Activate);
}

#[test]
fn the_face_letter_follows_the_pad_family() {
    assert_eq!(hint_face("playstation", "a"), "\u{2715}");
    assert_eq!(hint_face("playstation", "b"), "\u{25cb}");
    assert_eq!(hint_face("playstation", "x"), "\u{25a1}");
    assert_eq!(hint_face("playstation", "y"), "\u{25b3}");
    assert_eq!(hint_face("playstation-swapped", "a"), "\u{25cb}");
    assert_eq!(hint_face("playstation-swapped", "b"), "\u{2715}");
    assert_eq!(hint_face("playstation-swapped", "x"), "\u{25b3}");
    assert_eq!(hint_face("playstation-swapped", "y"), "\u{25a1}");
    assert_eq!(hint_face("nintendo", "a"), "B");
    assert_eq!(hint_face("nintendo", "b"), "A");
    assert_eq!(hint_face("nintendo", "x"), "Y");
    assert_eq!(hint_face("nintendo", "y"), "X");
    for f in ["xbox", "universal", ""] {
        assert_eq!(hint_face(f, "a"), "");
    }
    assert_eq!(hint_face("playstation", "lb"), "");
    assert_eq!(hint_face("nintendo", "start"), "");
}

#[test]
fn a_nameless_subject_gets_its_word() {
    assert_eq!(subject_shown("game", "Halo"), "Halo");
    assert_eq!(subject_shown("game", ""), "The game");
    assert_eq!(subject_shown("app", ""), "The app");
    assert_eq!(subject_shown("app", "YouTube"), "YouTube");
}

#[test]
fn a_choice_says_count_detail_or_a_dash() {
    assert_eq!(choice_shown(true, 12, "x", true), "12");
    assert_eq!(choice_shown(true, 0, "", false), "0");
    assert_eq!(choice_shown(false, 0, " ", true), " ");
    assert_eq!(choice_shown(false, 0, "", true), "\u{2014}");
    assert_eq!(choice_shown(false, 0, "", false), "");
}

#[test]
fn a_menu_row_runs_on_the_game_or_on_its_target() {
    let inv = |id: &str, key: &str| MenuCall::Invoke {
        id: id.into(),
        key: key.into(),
    };
    assert_eq!(menu_call("a", "game", "g1", "g2"), inv("a", "g1"));
    assert_eq!(menu_call("a", "game", "", "g2"), inv("a", "g2"));
    assert_eq!(menu_call("a", "none", "g1", "g2"), inv("a", "g2"));
    assert_eq!(menu_call("a", "", "", "g2"), inv("a", "g2"));
    assert_eq!(
        menu_call("a", "collection", "c1", "g2"),
        MenuCall::InvokeOn {
            id: "a".into(),
            kind: "collection".into(),
            target: "c1".into()
        }
    );
}

#[test]
fn the_menu_subtitle_is_only_of_the_game_in_front() {
    assert_eq!(menu_subtitle("game", "g1", "g1", "Sub"), "Sub");
    assert_eq!(menu_subtitle("game", "g1", "g2", "Sub"), "");
    assert_eq!(menu_subtitle("collection", "g1", "g1", "Sub"), "");
}

#[test]
fn counts_say_one_game_and_n_games() {
    assert_eq!(games_count(0), "0 games");
    assert_eq!(games_count(1), "1 game");
    assert_eq!(games_count(2), "2 games");
    assert_eq!(view_count_text("Favourites", 3), "Favourites:  3 games");
    assert_eq!(view_count_text("All games", 1), "All games:  1 game");
    assert_eq!(view_count_text("", 5), "5 games");
}

#[test]
fn the_filter_summary_has_the_bar_and_the_plus() {
    let l = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(filter_summary(&[]), "");
    assert_eq!(filter_summary(&l(&["Wine"])), "   |   Wine");
    assert_eq!(
        filter_summary(&l(&["Wine", "Linux", "Steam"])),
        "   |   Wine +2"
    );
}

#[test]
fn the_empty_library_words_are_the_old_ones() {
    assert_eq!(
        library_empty_text("no-games", ""),
        "Lutris has no games yet."
    );
    assert_eq!(
        library_empty_text("filtered-out", ""),
        "No games match these filters."
    );
    assert_eq!(
        library_empty_text("empty-category", ""),
        "This collection is empty. Choose \"Add to collection\" in the menu of a game."
    );
    assert_eq!(library_empty_text("no-hidden", ""), "No hidden games.");
    assert_eq!(
        library_empty_text("playlist-empty", ""),
        "No games match this playlist."
    );
    assert_eq!(library_empty_text("no-favourites", ""), "Nothing here yet.");
    assert_eq!(
        library_empty_text("", "Try later"),
        "Nothing here yet.\n\nTry later"
    );
    assert_eq!(empty_action_label(""), "");
    assert_eq!(empty_action_label("library.clear-filters"), "Clear filters");
    assert_eq!(empty_action_label("x"), "Continue");
}

#[test]
fn the_search_words_wait_for_a_query() {
    assert_eq!(search_count_text("", 4), "");
    assert_eq!(search_count_text(" ", 4), "", "a space asks for nothing");
    assert_eq!(search_empty_text(" "), search_empty_text(""));
    assert_eq!(search_count_text("a", 1), "1 game");
    assert_eq!(search_count_text("a", 0), "0 games");
    assert_eq!(search_empty_text(""), "Search your games by name.");
    assert_eq!(search_empty_text("zz"), "No games match.");
}

#[test]
fn hours_to_beat_are_whole_hours_and_one_at_the_least() {
    assert_eq!(beat_hours_text(0.0), "");
    assert_eq!(beat_hours_text(0.5), "1 h");
    assert_eq!(beat_hours_text(0.4), "1 h");
    assert_eq!(beat_hours_text(1.0), "1 h");
    assert_eq!(beat_hours_text(14.5), "15 h");
    assert_eq!(beat_hours_text(22.0), "22 h");
    assert_eq!(beat_hours_text(100.4), "100 h");
}

#[test]
fn the_empty_note_follows_the_online_state() {
    assert_eq!(game_empty_note(true, true), "Looking it up\u{2026}");
    assert_eq!(game_empty_note(true, false), "Looking it up\u{2026}");
    assert_eq!(
        game_empty_note(false, true),
        "Nobody has described this game yet."
    );
    assert!(
        game_empty_note(false, false)
            .starts_with("More about this game can come from the internet:")
    );
    assert!(game_empty_note(false, false).ends_with("in Options looks it up."));
    assert!(game_empty_note(false, false).contains("\u{201c}Get details online\u{201d}"));
}

#[test]
fn hours_of_a_row_read_as_the_theme_did() {
    assert_eq!(hours_text(-1), "");
    // under half a minute falls to the hours: a game never run says "0 h"
    assert_eq!(hours_text(0), "0 h");
    assert_eq!(hours_text(29), "0 h");
    assert_eq!(hours_text(30), "1 min");
    assert_eq!(hours_text(719), "12 min");
    assert_eq!(hours_text(3599), "60 min");
    assert_eq!(hours_text(3600), "1 h");
    assert_eq!(hours_text(34_200), "9.5 h");
    assert_eq!(hours_text(34_560), "9.6 h");
    assert_eq!(hours_text(359_999), "100 h");
    assert_eq!(hours_text(360_000), "100 h");
    assert_eq!(hours_text(3_600_000), "1000 h");
}

#[test]
fn the_second_line_keeps_the_runner_when_the_hours_are_known() {
    assert_eq!(game_second_line(7200, "Steam", "Steam, 2 h"), "Steam");
    assert_eq!(game_second_line(-1, "Steam", "Steam, 2 h"), "Steam, 2 h");
    assert_eq!(game_second_line(7200, "", "Not installed"), "Not installed");
    assert_eq!(
        game_second_line(0, "Wine", "Not installed"),
        "Not installed"
    );
}

#[test]
fn the_last_time_has_a_dash_where_nobody_knows() {
    assert_eq!(game_last_text(""), "Last played \u{2014}");
    assert_eq!(game_last_text("Unknown"), "Last played \u{2014}");
    assert_eq!(game_last_text("Played today"), "Played today");
}

#[test]
fn a_collection_counts_its_games_in_words() {
    assert_eq!(collection_count_text(0), "No games yet");
    assert_eq!(collection_count_text(1), "1 game");
    assert_eq!(collection_count_text(2), "2 games");
}

#[test]
fn the_detail_words_read_only_fields_with_a_value() {
    let f = [
        ("short_description", "Story", "value", "A tale"),
        ("disk_size", "Size", "value", "12 GB"),
    ];
    assert_eq!(
        detail_words(&f),
        ("A tale".into(), "Story".into(), "12 GB".into())
    );
    let f = [
        ("short_description", "", "loading", "x"),
        ("disk_size", "Size", "empty", "12 GB"),
    ];
    assert_eq!(detail_words(&f), ("".into(), "About".into(), "".into()));
    assert_eq!(detail_words(&[]), ("".into(), "About".into(), "".into()));
}

#[test]
fn the_sub_lines_keep_three_slots_and_empty_ones_stay_empty() {
    let have = ["genre", "x", "developer"];
    assert_eq!(
        slot_indexes(&["developer", "release_date", "genre"], &have),
        vec![Some(2), None, Some(0)]
    );
}

#[test]
fn the_group_detail_counts_the_chosen_channel() {
    assert_eq!(group_detail_text(None), "");
    assert_eq!(group_detail_text(Some(0)), "0 games");
    assert_eq!(group_detail_text(Some(1)), "1 game");
    assert_eq!(group_detail_text(Some(5)), "5 games");
}

#[test]
fn only_an_empty_hidden_list_is_disabled() {
    assert!(!collection_enabled("hidden", 0));
    assert!(collection_enabled("hidden", 2));
    assert!(collection_enabled("favourites", 0));
}

fn facts(kind: &str) -> RowFacts<'_> {
    RowFacts {
        kind,
        enabled: true,
        ..Default::default()
    }
}

#[test]
fn numbers_read_as_slint_wrote_them() {
    assert_eq!(number_text(1.0), "1");
    assert_eq!(number_text(0.5), "0.5");
    assert_eq!(number_text(-2.25), "-2.25");
    assert_eq!(number_text(0.0), "0");
    assert_eq!(number_text(-0.0), "-0");
    assert_eq!(number_text(0.1), "0.1");
    assert_eq!(number_text(20_000_000.0), "20000000");
}

#[test]
fn a_number_row_shows_two_decimals_and_the_unit_with_no_gap() {
    let mut r = facts("number");
    r.num = 1.5;
    r.unit = "x";
    assert_eq!(row_shown(&r), "1.5x");
    r.num = 3.0;
    r.unit = " ms";
    assert_eq!(row_shown(&r), "3 ms");
    r.num = 0.126;
    r.unit = "";
    assert_eq!(row_shown(&r), "0.13");
    r.num = -4.004;
    assert_eq!(row_shown(&r), "-4");
    r.num = 2.675;
    assert_eq!(row_shown(&r), "2.68");
    // a row with text shows the text, never the number
    r.text = "DP-2";
    assert_eq!(row_shown(&r), "DP-2");
    let mut s = facts("slider");
    s.num = 75.0;
    s.unit = "%";
    assert_eq!(row_shown(&s), "75%");
}

#[test]
fn a_long_path_shows_its_end() {
    let one = "/mnt/games/Library/Blue Harbor/drive_c/Program Files/Blue Harbor/bin/game.exe";
    let end = path_end(one);
    assert_eq!(end, "\u{2026}/Program Files/Blue Harbor/bin/game.exe");
    assert!(end.chars().count() <= PATH_LETTERS);
    // the name of the file is whole, however long it is
    let long = format!("/mnt/games/{}.exe", "a".repeat(60));
    assert_eq!(path_end(&long), format!("\u{2026}/{}.exe", "a".repeat(60)));
    assert_eq!(
        path_end("~/Games/a-folder-with-a-long-name/another-one/run.sh"),
        "\u{2026}/another-one/run.sh"
    );
    // signs a command has, in the names of folders
    assert_eq!(
        path_end("/mnt/games/Installed/Blue Harbor - Complete ~ 100 %/Harbor.exe"),
        "\u{2026}/Blue Harbor - Complete ~ 100 %/Harbor.exe"
    );
    assert_eq!(
        path_end("/mnt/games/Installed/Rock 'n Row = Racing/drive_c/Racing.exe"),
        "\u{2026}/Rock 'n Row = Racing/drive_c/Racing.exe"
    );
    // a short one, a command, an address, plain words: as they are
    for t in [
        "/usr/bin/game",
        "",
        "/usr/bin/env -u LD_PRELOAD /opt/a-very-long-folder/with/a/program",
        "/opt/a-very-long-folder/with/another/one/in/it/wrapper --fullscreen",
        "/opt/a-very-long-folder/with/another/one/in/it/wrapper %command%",
        "/opt/a-very-long-folder/with/another/one/in/it/wrapper ~/Games/run.sh",
        "/opt/a-very-long-folder/with/another/one/in/it/wrapper \"two words\"",
        "/usr/bin/env MANGOHUD=1 DXVK_HUD=fps,frametimes gamemoderun",
        "https://example.com/a/rather/long/address/of/some/page.html",
        "The language a game starts in, which is not said by a path",
    ] {
        assert_eq!(path_end(t), t);
    }
}

#[test]
fn toggles_secrets_choices_and_pairs_say_their_state() {
    let mut r = facts("toggle");
    assert_eq!(row_shown(&r), "Off");
    r.flag = true;
    assert_eq!(row_shown(&r), "On");
    r.unset = true;
    assert_eq!(row_shown(&r), "\u{2014}");
    let mut k = facts("secret");
    assert_eq!(row_shown(&k), "Not set");
    k.secret_set = true;
    assert_eq!(
        row_shown(&k),
        "\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}"
    );
    let mut c = facts("choice");
    c.text = "fallback";
    assert_eq!(row_shown(&c), "fallback");
    c.choice_label = Some("Wayland");
    assert_eq!(row_shown(&c), "Wayland");
    let mut p = facts("pairs");
    assert_eq!(row_shown(&p), "None");
    p.pairs = 3;
    assert_eq!(row_shown(&p), "3");
    let mut t = facts("text");
    t.text = "hello";
    assert_eq!(row_shown(&t), "hello");
    assert_eq!(row_shown(&facts("text")), "");
}

#[test]
fn only_rows_with_something_to_edit_have_a_value() {
    for k in ["section", "button", "link", "info", ""] {
        assert!(!row_has_value(&facts(k)), "{k}");
    }
    for k in ["toggle", "number", "slider", "text", "readonly", "pairs"] {
        assert!(row_has_value(&facts(k)), "{k}");
    }
    let mut c = facts("choice");
    assert!(c.choice_label.is_none() && c.text.is_empty());
    assert!(
        !row_has_value(&c),
        "a choice row with nothing chosen is a menu of actions"
    );
    assert!(!row_can_reset(&c), "and has nothing to reset");
    c.choice_label = Some("Memory");
    assert!(row_has_value(&c), "a chosen choice is a value");
    let mut own = facts("choice");
    own.text = "custom";
    assert!(
        row_has_value(&own),
        "a choice row with a text of its own still shows it"
    );
    // a setting put back to the usual one, and one that inherits, keep their value line and their note
    let mut back = facts("choice");
    back.unset = true;
    assert!(row_has_value(&back) && !row_can_reset(&back));
    let mut inh = facts("choice");
    inh.inherited = true;
    assert!(row_has_value(&inh) && !row_can_reset(&inh));
}

#[test]
fn the_note_names_the_badge_or_where_a_value_comes_from() {
    let mut r = facts("choice");
    assert_eq!(row_note(&r), "");
    r.inherited = true;
    r.inherited_from = "runner";
    assert_eq!(row_note(&r), "From the runner's settings");
    r.inherited_from = "system";
    assert_eq!(row_note(&r), "From the global launch options");
    r.inherited_from = "layout";
    assert_eq!(row_note(&r), "Default");
    r.inherited_from = "";
    assert_eq!(row_note(&r), "Default");
    r.badge = "New";
    assert_eq!(row_note(&r), "New");
    r.inherited = false;
    assert_eq!(row_note(&r), "New");
}

#[test]
fn an_info_row_is_label_text_and_help_and_others_their_help() {
    let mut r = facts("info");
    r.label = "Note";
    r.text = "body";
    r.help = "more";
    assert_eq!(row_side_text(&r), "Note\nbody\n\nmore");
    r.label = "";
    assert_eq!(row_side_text(&r), "body\n\nmore");
    r.label = "Note";
    r.text = "";
    r.help = "";
    assert_eq!(row_side_text(&r), "Note");
    let mut t = facts("toggle");
    t.help = "It helps.";
    t.text = "ignored";
    assert_eq!(row_side_text(&t), "It helps.");
}

#[test]
fn x_resets_an_enabled_own_value_of_an_editable_kind() {
    let chosen = || {
        let mut r = facts("choice");
        r.choice_label = Some("Memory");
        r
    };
    assert!(row_can_reset(&chosen()));
    for (k, want) in [
        ("readonly", false),
        ("pairs", false),
        ("section", false),
        ("button", false),
        ("info", false),
        ("toggle", true),
    ] {
        assert_eq!(row_can_reset(&facts(k)), want, "{k}");
    }
    let mut off = chosen();
    off.enabled = false;
    assert!(!row_can_reset(&off));
    let mut inh = chosen();
    inh.inherited = true;
    assert!(!row_can_reset(&inh));
    let mut un = chosen();
    un.unset = true;
    assert!(!row_can_reset(&un));
}

#[test]
fn a_press_opens_the_rows_list_or_the_apps_picker() {
    assert_eq!(row_opens("pairs", 0, false), "choices");
    assert_eq!(row_opens("pairs", 0, true), "choices");
    assert_eq!(row_opens("choice", 3, false), "choices");
    assert_eq!(row_opens("multichoice", 2, false), "choices");
    assert_eq!(row_opens("choice", 3, true), "picker");
    assert_eq!(row_opens("multichoice", 1, true), "picker");
    assert_eq!(row_opens("choice", 0, false), "");
    assert_eq!(row_opens("toggle", 2, false), "");
    assert_eq!(row_opens("text", 0, true), "");
}

#[test]
fn a_pair_hides_a_secret_and_names_where_an_inherited_one_comes_from() {
    assert_eq!(
        pair_shown(true, "hunter2"),
        "\u{2022}\u{2022}\u{2022}\u{2022}"
    );
    assert_eq!(pair_shown(false, "1"), "1");
    assert_eq!(pair_shown(false, ""), "");
    assert_eq!(pair_note(false, "runner"), "");
    assert_eq!(pair_note(true, "runner"), "From the runner's settings");
    assert_eq!(pair_note(true, "system"), "From the global launch options");
    assert_eq!(pair_note(true, "default"), "default");
    assert_eq!(pair_note(true, ""), "");
}

#[test]
fn the_brief_is_the_first_rows_default_text() {
    assert_eq!(form_brief(None), "");
    assert_eq!(form_brief(Some("Pick a page.")), "Pick a page.");
}

#[test]
fn the_style_says_how_a_form_is_drawn() {
    // old theme.slint layout-form: settings whose first page is controllers-layout, or an id that starts properties:layout:
    assert_eq!(form_style("settings", "controllers-layout"), "layout");
    assert_eq!(form_style("properties:layout:steam:1", ""), "layout");
    assert_eq!(form_style("properties:layout:", "x"), "layout");
    // old settings.slint Screen props: id == properties:global
    assert_eq!(form_style("properties:global", ""), "properties");
    assert_eq!(
        form_style("properties:global", "controllers-layout"),
        "properties"
    );
    // the generic form
    assert_eq!(form_style("settings", "general"), "");
    assert_eq!(form_style("settings", ""), "");
    assert_eq!(form_style("properties:12", ""), "");
    assert_eq!(form_style("ext:x", "controllers-layout"), "");
    assert_eq!(form_style("", ""), "");
}

#[test]
fn a_form_is_nested_when_settings_first_page_icon_is_child() {
    assert!(form_nested("settings", "child"));
    assert!(!form_nested("settings", "group"));
    assert!(!form_nested("settings", ""));
    assert!(!form_nested("properties:global", "child"));
}

#[test]
fn the_counts_leave_out_info_readonly_and_section_and_count_buttons() {
    assert_eq!(form_counts([]), (0, 0));
    assert_eq!(form_counts(["info", "readonly", "section"]), (0, 0));
    assert_eq!(form_counts(["button", "button"]), (2, 2));
    assert_eq!(
        form_counts([
            "section", "toggle", "info", "choice", "button", "readonly", "text"
        ]),
        (4, 1)
    );
}

#[test]
fn shifting_a_page_stops_at_both_ends() {
    assert_eq!(form_shift_page(0, 4, 1), Some(1));
    assert_eq!(form_shift_page(2, 4, 1), Some(3));
    assert_eq!(form_shift_page(3, 4, 1), None);
    assert_eq!(form_shift_page(0, 4, -1), None);
    assert_eq!(form_shift_page(3, 4, -1), Some(2));
    assert_eq!(form_shift_page(0, 1, 1), None);
    assert_eq!(form_shift_page(0, 0, 1), None);
}

#[test]
fn the_text_size_steps_by_a_tenth_and_stops_or_wraps() {
    assert_eq!(step_font_scale(1.0, 1, false), 1.1);
    assert_eq!(step_font_scale(1.0, -1, false), 0.9);
    assert_eq!(step_font_scale(0.8, -1, false), 0.8);
    assert_eq!(step_font_scale(0.8, -1, true), 0.8);
    assert_eq!(step_font_scale(1.6, 1, false), 1.6);
    assert_eq!(step_font_scale(1.6, 1, true), 0.8);
    assert_eq!(step_font_scale(1.5, 1, true), 1.6);
    // a value that sits off the steps lands on one
    assert_eq!(step_font_scale(1.04, 1, false), 1.1);
}

#[test]
fn movement_steps_by_a_quarter_and_stops_or_wraps_to_off() {
    assert_eq!(step_motion_scale(1.0, 1, false), 1.25);
    assert_eq!(step_motion_scale(1.0, -1, false), 0.75);
    assert_eq!(step_motion_scale(0.0, -1, false), 0.0);
    assert_eq!(step_motion_scale(2.0, 1, false), 2.0);
    assert_eq!(step_motion_scale(2.0, 1, true), 0.0);
    assert_eq!(step_motion_scale(1.75, 1, true), 2.0);
}

#[test]
fn the_scale_words_are_percent_or_off() {
    assert_eq!(font_scale_text(1.0), "100 %");
    assert_eq!(font_scale_text(0.8), "80 %");
    assert_eq!(font_scale_text(1.6), "160 %");
    assert_eq!(motion_scale_text(0.0), "Off");
    assert_eq!(motion_scale_text(0.25), "25 %");
    assert_eq!(motion_scale_text(2.0), "200 %");
}

#[test]
fn a_stick_is_as_far_as_its_two_axes_reach() {
    assert_eq!(stick_magnitude(0.0, 0.0), 0.0);
    assert_eq!(stick_magnitude(1.0, 0.0), 1.0);
    assert_eq!(stick_magnitude(0.6, 0.8), (0.6f32 * 0.6 + 0.8 * 0.8).sqrt());
    assert_eq!(
        stick_magnitude(-0.3, 0.4),
        (0.3f32 * 0.3 + 0.4 * 0.4).sqrt()
    );
}

#[test]
fn the_volume_moves_by_five_percent_inside_zero_and_one() {
    assert_eq!(nudged_volume(0.5, 1), 0.55);
    assert_eq!(nudged_volume(0.5, -1), 0.45);
    assert_eq!(nudged_volume(0.98, 1), 1.0);
    assert_eq!(nudged_volume(0.02, -1), 0.0);
    assert_eq!(nudged_volume(1.0, 1), 1.0);
}

// ---- the panels of a channel: the outputs of face.slint, row.slint and home.slint as they were

#[test]
fn a_game_panel_badge_is_playing_now_or_its_runner() {
    assert_eq!(panel_badge(false, true, "Wine"), "");
    assert_eq!(panel_badge(true, true, "Wine"), "Playing now");
    assert_eq!(panel_badge(true, false, "Wine"), "Wine");
    assert_eq!(panel_badge(true, false, ""), "");
}

#[test]
fn the_last_panel_title_reads_play_label_or_nothing_played() {
    assert_eq!(panel_title("last", true, "Doom"), "Play Doom");
    assert_eq!(panel_title("last", false, "Doom"), "Doom");
    assert_eq!(panel_title("last", false, ""), "Nothing played yet");
    assert_eq!(panel_title("game", true, "Doom"), "Doom");
    assert_eq!(panel_title("page", false, ""), "");
}

#[test]
fn a_game_that_was_played_continues() {
    assert_eq!(play_word(false, false), "Play");
    assert_eq!(play_word(false, true), "Continue");
    assert_eq!(play_word(true, true), "Back to the game");
    assert_eq!(play_word(true, false), "Back to the game");
}

#[test]
fn a_category_or_source_says_its_games_or_a_dash() {
    assert_eq!(panel_detail("category", "", true, 1), "1 game");
    assert_eq!(panel_detail("source", "", true, 0), "0 games");
    assert_eq!(panel_detail("category", "", true, 12), "12 games");
    assert_eq!(panel_detail("group", "", false, 0), "\u{2014}");
    assert_eq!(panel_detail("group", "3 sources", true, 3), "3 sources");
    // the other kinds keep their own line
    assert_eq!(panel_detail("last", "Playing now", false, 0), "Playing now");
    assert_eq!(panel_detail("page", "", true, 3), "");
}

#[test]
fn the_face_of_a_panel_follows_the_old_art_and_signed_rules() {
    assert_eq!(panel_face("game", true, true, true, false), "cover");
    // a game with a cover but no game struct draws its art
    assert_eq!(panel_face("game", false, false, true, false), "art");
    assert_eq!(panel_face("game", true, false, false, false), "sign");
    assert_eq!(panel_face("last", true, true, true, false), "art");
    assert_eq!(panel_face("last", true, true, false, false), "sign");
    assert_eq!(panel_face("action", false, false, true, true), "art");
    assert_eq!(panel_face("action", false, false, true, false), "sign");
    assert_eq!(panel_face("category", false, false, true, false), "tile");
    assert_eq!(panel_face("source", false, false, false, false), "sign");
    assert_eq!(panel_face("profile", false, false, false, false), "text");
    assert_eq!(panel_face("tip", false, false, true, false), "text");
}

#[test]
fn a_figure_id_loses_its_prefix() {
    assert_eq!(figure_id("figure:preset:a"), "preset:a");
    assert_eq!(figure_id("figure:past:3"), "past:3");
    assert_eq!(figure_id("game:1"), "");
}

#[test]
fn the_empty_words_cover_loading_and_every_reason() {
    let w = |l, r| channel_empty_words(l, r);
    assert_eq!(
        w(true, "no-games"),
        ("One moment".into(), "This row is being read.".into())
    );
    assert_eq!(w(false, "no-games").0, "No games yet");
    assert_eq!(
        w(false, "no-games").1,
        "Games that you add to Lutris stand here."
    );
    assert_eq!(w(false, "no-favourites").0, "No favourites yet");
    assert_eq!(
        w(false, "no-favourites").1,
        "Press Start on a game and make it a favourite. It stands here from then on."
    );
    assert_eq!(w(false, "no-categories").0, "No collections yet");
    assert_eq!(
        w(false, "no-categories").1,
        "Put your games into collections, and each one gets a panel here."
    );
    assert_eq!(w(false, "nothing-running").0, "Nothing is running");
    assert_eq!(
        w(false, "nothing-running").1,
        "A game that is running stands here, so that you can go back to it."
    );
    assert_eq!(w(false, "").0, "Nothing here yet");
    assert_eq!(w(false, "other").1, "This row is empty for now.");
}

#[test]
fn the_look_tiles_alternate_blue_and_pink() {
    assert_eq!(preset_tone(0), "blue");
    assert_eq!(preset_tone(1), "pink");
    assert_eq!(preset_tone(2), "blue");
    assert_eq!(preset_tone(5), "pink");
}

#[test]
fn the_profile_lines_need_a_known_fact_among_the_first_eight() {
    let f = [
        ("games", "12", "value"),
        ("last-played", "yesterday", "value"),
    ];
    assert_eq!(
        profile_lines(&f),
        ("12 games".into(), "Played yesterday".into())
    );
    let f = [("games", "12", "loading"), ("last-played", "", "value")];
    assert_eq!(profile_lines(&f), (String::new(), String::new()));
    let f = [("games", "3", "unknown"), ("last-played", "today", "value")];
    assert_eq!(profile_lines(&f), (String::new(), "Played today".into()));
    // a ninth fact is never looked at
    let mut many: Vec<(&str, &str, &str)> = (0..8).map(|_| ("x", "1", "value")).collect();
    many.push(("games", "9", "value"));
    assert_eq!(profile_lines(&many).0, "");
}

#[test]
fn the_zoom_chip_says_the_rounded_percent_off_100() {
    // from web-bar.slint: `zoom > 0 && abs(zoom - 1) > 0.004`, text "\{Math.round(zoom * 100)}%"
    assert_eq!(zoom_text(0.0), "");
    assert_eq!(zoom_text(-1.0), "");
    assert_eq!(zoom_text(1.0), "");
    assert_eq!(zoom_text(1.003), "");
    assert_eq!(zoom_text(0.997), "");
    assert_eq!(zoom_text(1.25), "125%");
    assert_eq!(zoom_text(0.5), "50%");
    assert_eq!(zoom_text(1.005), "101%");
    assert_eq!(zoom_text(3.0), "300%");
    assert_eq!(zoom_text(0.25), "25%");
}

#[test]
fn the_sessions_page_words_are_the_old_theme_ones() {
    // presentmon.slint: second: g.live ? tr("Recording") : (g.count == 1 ? "1 session" : g.count + " sessions") + "\u{2009}\u{00b7}\u{2009}" + g.when
    assert_eq!(frame_game_second(true, 4, "Now"), "Recording");
    assert_eq!(
        frame_game_second(false, 1, "Today 21:14"),
        "1 session\u{2009}\u{b7}\u{2009}Today 21:14"
    );
    assert_eq!(
        frame_game_second(false, 12, "3 Dec 21:14"),
        "12 sessions\u{2009}\u{b7}\u{2009}3 Dec 21:14"
    );
    assert_eq!(
        frame_game_second(false, 0, "x"),
        "0 sessions\u{2009}\u{b7}\u{2009}x"
    );
    // second: (s.live ? "Recording" : s.when) + (s.length != "" ? thin dot + s.length : "")
    assert_eq!(frame_session_second(true, "Today 21:14", ""), "Recording");
    assert_eq!(
        frame_session_second(true, "Today 21:14", "0:05"),
        "Recording\u{2009}\u{b7}\u{2009}0:05"
    );
    assert_eq!(
        frame_session_second(false, "Today 21:14", ""),
        "Today 21:14"
    );
    assert_eq!(
        frame_session_second(false, "Today 21:14", "12:04"),
        "Today 21:14\u{2009}\u{b7}\u{2009}12:04"
    );
    // the pill: fps != "" ? fps : en dash
    assert_eq!(frame_fps_text("141"), "141");
    assert_eq!(frame_fps_text(""), "\u{2013}");
    // the header: title + en-space, middle dot, en-space + count + " " + session(s)
    assert_eq!(
        frame_game_header("Halo", 1),
        "Halo\u{2002}\u{b7}\u{2002}1 session"
    );
    assert_eq!(
        frame_game_header("Halo", 3),
        "Halo\u{2002}\u{b7}\u{2002}3 sessions"
    );
    // the empty page: note != "" ? note : the sentence
    assert_eq!(
        frames_empty_text("PresentMon is not installed"),
        "PresentMon is not installed"
    );
    assert_eq!(
        frames_empty_text(""),
        "Turn on PresentMon and \"Record play sessions\" in a game's launch options, then play. The recording shows up here."
    );
}

#[test]
fn the_achievement_words_are_the_old_theme_ones() {
    // achievements.slint: root.now.hidden && !root.now.unlocked ? tr("Hidden") : root.now.name
    assert_eq!(achievement_shown_name(true, false, "Secret"), "Hidden");
    assert_eq!(achievement_shown_name(true, true, "Secret"), "Secret");
    assert_eq!(achievement_shown_name(false, false, "Plain"), "Plain");
    assert_eq!(achievement_shown_description(true, false, "d"), "");
    assert_eq!(achievement_shown_description(true, true, "d"), "d");
    assert_eq!(achievement_shown_description(false, false, "d"), "d");
    // unlocked + " " + tr("of") + " " + total + " " + tr("unlocked")
    assert_eq!(achievements_summary(3, 12), "3 of 12 unlocked");
    assert_eq!(achievements_summary(0, 0), "0 of 0 unlocked");
    assert_eq!(achievements_empty_text(), "No achievements are known.");
}

#[test]
fn the_panel_words_are_the_old_theme_ones() {
    // r.kind == "bar" ? (r.max > 0 ? Math.round(100 * r.num / r.max) + " %" : em dash) : r.text
    assert_eq!(panel_row_shown("bar", "x", 1.0, 3.0), "33 %");
    assert_eq!(panel_row_shown("bar", "x", 2.0, 3.0), "67 %");
    assert_eq!(panel_row_shown("bar", "x", 0.5, 1.0), "50 %");
    assert_eq!(panel_row_shown("bar", "x", 1.5, 1.0), "150 %");
    assert_eq!(panel_row_shown("bar", "x", 1.0, 0.0), "\u{2014}");
    assert_eq!(panel_row_shown("bar", "x", 1.0, -2.0), "\u{2014}");
    assert_eq!(panel_row_shown("kv", "yesterday", 1.0, 3.0), "yesterday");
    // r.enabled && (r.kind == "link" || r.kind == "button")
    assert!(panel_row_pressable("link", true));
    assert!(panel_row_pressable("button", true));
    assert!(!panel_row_pressable("button", false));
    assert!(!panel_row_pressable("text", true));
    // source == "core" ? "" : source
    assert_eq!(panel_byline("core"), "");
    assert_eq!(panel_byline("my-ext"), "my-ext");
}

#[test]
fn the_extension_words_are_the_old_theme_ones() {
    let names = [
        ("needs-consent", "Needs your permission"),
        ("running", "Running"),
        ("idle", "On"),
        ("disabled", "Off"),
        ("crashed", "Stopped after a crash"),
        ("incompatible", "Not compatible"),
        ("error", "Error"),
        ("something-else", "something-else"),
        ("", ""),
    ];
    for (s, want) in names {
        assert_eq!(extension_state_text(s), want);
    }
    assert_eq!(extension_second_line("idle", ""), "On");
    assert_eq!(
        extension_second_line("idle", "needs setup: key"),
        "On, needs setup: key"
    );
    let p = |n: usize| (0..n).map(|i| format!("p{i}")).collect::<Vec<_>>();
    assert_eq!(extension_details("running", "", &[]), "Running");
    assert_eq!(
        extension_details("running", "Does x", &[]),
        "Running\n\nDoes x"
    );
    assert_eq!(
        extension_details("off", "", &p(2)),
        "off\n\nIt may:\np0\np1"
    );
    assert_eq!(
        extension_details("idle", "S", &p(8)),
        "On\n\nS\n\nIt may:\np0\np1\np2\np3\np4\np5"
    );
    let count = |n| extensions_count_text(n);
    assert_eq!(count(0), "None installed");
    assert_eq!(
        (count(1), count(12)),
        ("1 installed".into(), "12 installed".into())
    );
    assert_eq!(extensions_empty_text("note", "off"), "note");
    assert_eq!(
        extensions_empty_text("", "on"),
        "Put an extension in ~/.local/share/lutris-console/extensions and it shows up here."
    );
    assert_eq!(
        extensions_empty_text("", ""),
        "Put an extension in ~/.local/share/lutris-console/extensions and it shows up here."
    );
    assert_eq!(
        extensions_empty_text("", "read-only"),
        "Extensions are switched off."
    );
}

#[test]
fn the_splash_line_is_the_old_theme_one() {
    // message != "" ? message : slow ? tr("Still starting...") : active ? tr("Starting...") : ""
    assert_eq!(
        splash_line("Steam is updating", true, true),
        "Steam is updating"
    );
    assert_eq!(
        splash_line("Steam is updating", false, true),
        "Steam is updating"
    );
    assert_eq!(splash_line("", true, true), "Still starting...");
    assert_eq!(splash_line("", false, true), "Starting...");
    assert_eq!(splash_line("", false, false), "");
}

#[test]
fn the_line_of_the_game_played_last() {
    let line = home_line(false, "Played yesterday", "12 h");
    assert_eq!(line, "Played yesterday, 12 h played");
    assert_eq!(home_line(true, "Played today", "12 h"), "Playing now");
    assert_eq!(home_line(false, "Played today", ""), "Played today");
    assert_eq!(home_line(false, "", "45 min"), "45 min played");
    assert_eq!(home_line(false, "", ""), "");
}

#[test]
fn played_line_counts_the_playtime_text_first() {
    assert_eq!(game_played_line("9.5 h", "9.5 h"), "9.5 h");
    assert_eq!(game_played_line("", "12 min"), "12 min played");
    assert_eq!(game_played_line("", ""), "");
}

#[test]
fn counts_of_managed_items_and_collections() {
    assert_eq!(count_or_dash(5, false), "\u{2014}");
    assert_eq!(count_or_dash(1, true), "1 game");
    assert_eq!(count_or_dash(0, true), "0 games");
    assert_eq!(count_or_dash(12, true), "12 games");
    assert_eq!(collection_kind_text("playlist", true), "Smart playlist");
    assert_eq!(collection_kind_text("category", true), "Built in");
    assert_eq!(collection_kind_text("category", false), "Collection");
    assert_eq!(managed_flag_text("", true), "");
    assert_eq!(managed_flag_text("Hidden", true), "Hidden: On");
    assert_eq!(managed_flag_text("Hidden", false), "Hidden: Off");
}

#[test]
fn percents_and_music_words() {
    assert_eq!(dialog_progress_text(-1.0), "");
    assert_eq!(dialog_progress_text(0.0), "0%");
    assert_eq!(dialog_progress_text(0.425), "43%");
    assert_eq!(dialog_progress_text(1.0), "100%");
    assert_eq!(music_volume_text(0.65), "65 %");
    assert_eq!(music_volume_text(0.0), "0 %");
    assert_eq!(music_empty_text(true), "No playlists.");
    assert!(music_empty_text(false).starts_with("This player does not"));
}

#[test]
fn intro_and_start_lines() {
    let d = "   \u{00b7}   ";
    assert_eq!(intro_line("Halo", "", "", false), "Halo");
    assert_eq!(
        intro_line("Halo", "Ann", "0:12", true),
        format!("Halo{d}by Ann{d}0:12{d}in use")
    );
    assert_eq!(
        intro_line("Halo", "", "0:12", false),
        format!("Halo{d}0:12")
    );
    assert_eq!(start_line("Play", "Hades"), "Play Hades");
    assert_eq!(
        start_second(3600, "1 h", "Played today"),
        "1 h  \u{b7}  Played today"
    );
    assert_eq!(
        start_second(0, "0 h", "Last played \u{2014}"),
        "Last played \u{2014}"
    );
    assert_eq!(start_second(-1, "x", "y"), "y");
}

#[test]
fn a_badge_is_made_for_the_four_facts_a_page_shows_as_badges() {
    // the words of the Cinema layout's `Mark` at commit 6c79438 (before upper case)
    assert_eq!(badge_text("protondb_tier", "ProtonDB", "Gold"), "Gold");
    assert_eq!(badge_text("runner", "Runner", "Wine"), "Wine");
    assert_eq!(
        badge_text("reviews", "Reviews", "Very positive"),
        "Reviews Very positive"
    );
    assert_eq!(
        badge_text("deck", "Steam Deck", "Verified"),
        "Steam Deck Verified"
    );
    assert_eq!(badge_text("players", "Players", "1,200"), "");
    assert_eq!(badge_text("size", "Size", "3 GB"), "");
}

#[test]
fn the_source_line_has_a_comma_only_between_two_words() {
    assert_eq!(source_line("Wine", ""), "Wine");
    assert_eq!(source_line("", "12.4 GB"), "12.4 GB");
    assert_eq!(source_line("Wine", "12.4 GB"), "Wine, 12.4 GB");
    assert_eq!(source_line("", ""), "");
}

#[test]
fn the_game_list_has_one_primary_action_and_it_is_first() {
    // Play (or Back to the game) and Options, the same for an installed, a running and a not installed game
    for n in 1..5 {
        let groups: Vec<&str> = (0..n).map(game_action_group).collect();
        assert_eq!(groups[0], "primary");
        assert_eq!(groups.iter().filter(|g| **g == "primary").count(), 1);
    }
}

#[test]
fn a_greyed_action_is_refused_and_the_others_are_not() {
    let list = [("game.play", false), ("game.menu", true)];
    assert!(invoke_refused(&list, "game.play"));
    assert!(!invoke_refused(&list, "game.menu"));
    assert!(!invoke_refused(&list, "nav.home"));
    assert!(!invoke_refused(&[], "game.play"));
}

// ---- S8b: the filter's counts, the rows of a games list, A on a collection

#[test]
fn chosen_count_counts_include_and_exclude_not_off() {
    // what filter.slint's probe counted: `state` when set, else include when active; not "off"
    let v = [
        ("include", true),
        ("exclude", false),
        ("off", false),
        ("", true),
        ("", false),
    ];
    assert_eq!(facet_chosen_count(false, true, v), 3);
    // a ranged facet has no count, and a facet no chip filters on is not counted
    assert_eq!(facet_chosen_count(true, true, v), 0);
    assert_eq!(facet_chosen_count(false, false, v), 0);
    assert_eq!(facet_chosen_count(false, true, []), 0);
    // facets past the old 64th slot count too
    assert_eq!(facet_chosen_count(false, true, [("include", true)]), 1);
}

#[test]
fn the_active_preset_has_its_name_or_none() {
    let items = [("1", "Co-op"), ("2", "Short")];
    assert_eq!(active_preset_name("", &items), "");
    assert_eq!(active_preset_name("2", &items), "Short");
    // a deleted preset: the id names nothing
    assert_eq!(active_preset_name("9", &items), "");
}

fn row(heading: bool, group: i32, at: i32) -> LibRow {
    LibRow { heading, group, at }
}

#[test]
fn an_ungrouped_list_is_its_games() {
    assert_eq!(
        library_rows(&[], 3),
        vec![row(false, -1, 0), row(false, -1, 1), row(false, -1, 2)]
    );
    assert!(library_rows(&[], 0).is_empty());
    assert_eq!(selected_row(&[], 2, -1, -1), 2);
    assert_eq!(row_pick(Some(row(false, -1, 2))), RowPick::Game(2));
}

#[test]
fn a_grouped_list_has_a_name_row_before_each_group() {
    // a collapsed group (no games) and an empty one keep their name rows
    let lens = [2usize, 0, 1];
    let rows = library_rows(&lens, 3);
    assert_eq!(
        rows,
        vec![
            row(true, 0, -1),
            row(false, 0, 0),
            row(false, 0, 1),
            row(true, 1, -1),
            row(true, 2, -1),
            row(false, 2, 0),
        ]
    );
    // the selection in the first, the middle (second game) and the last group
    assert_eq!(selected_row(&lens, 0, 0, 0), 1);
    assert_eq!(selected_row(&lens, 1, 0, 1), 2);
    assert_eq!(selected_row(&lens, 2, 2, 0), 5);
    // nothing selected in a section: the first row
    assert_eq!(selected_row(&lens, 0, -1, -1), 0);
    assert_eq!(selected_row(&lens, 0, 0, -1), 1);
    // the rows a name row and a game give
    assert_eq!(row_pick(Some(rows[3])), RowPick::Nothing);
    assert_eq!(
        row_pick(Some(rows[5])),
        RowPick::InGroup { group: 2, at: 0 }
    );
    assert_eq!(row_pick(None), RowPick::Nothing);
}

#[test]
fn one_row_is_the_same_row_as_in_the_whole_list() {
    for (lens, games) in [
        (&[2usize, 0, 1][..], 3usize),
        (&[][..], 4),
        (&[][..], 0),
        (&[0, 0][..], 0),
        (&[3][..], 3),
    ] {
        let rows = library_rows(lens, games);
        for i in 0..rows.len() + 2 {
            assert_eq!(
                library_row_at(lens, games, i),
                rows.get(i).copied(),
                "{lens:?} {games} row {i}"
            );
        }
    }
}

#[test]
fn a_on_a_collection_opens_it_but_not_empty_hidden_games() {
    assert_eq!(activate_collection("hidden", 0), Activation::Nothing);
    assert_eq!(activate_collection("hidden", 2), Activation::HiddenPage);
    assert_eq!(activate_collection("favourites", 0), Activation::Open);
    assert_eq!(activate_collection("category", 5), Activation::Open);
}

// ---- API 1.22: each table holds what the old theme expression (copied above it) gave

#[test]
fn rules_words_match_the_old_theme() {
    // !has ? "\u{2014}" : count == 1 ? "1 game" : count + " games"   (header: match-count < 0 ? "\u{2014}" : many(..))
    for (n, s) in [
        (-1, "\u{2014}"),
        (-7, "\u{2014}"),
        (0, "0 games"),
        (1, "1 game"),
        (2, "2 games"),
        (1234, "1234 games"),
    ] {
        assert_eq!(rules_match_text(n), s, "{n}");
    }
    // Rules.name != "" ? Rules.name : "New smart playlist"
    assert_eq!(rules_title_text(""), "New smart playlist");
    assert_eq!(rules_title_text("Co-op"), "Co-op");
    // sort == "" ? "Playlist default" : sorts[Math.max(0, index-of-choice(sorts, sort))].label
    let sorts = [
        ("name", "Name"),
        ("played", "Last played"),
        ("hours", "Playtime"),
    ];
    for (sort, s) in [
        ("", "Playlist default"),
        ("name", "Name"),
        ("hours", "Playtime"),
        ("zzz", "Name"),
    ] {
        assert_eq!(rules_sort_text(sort, &sorts), s, "{sort}");
    }
    assert_eq!(rules_sort_text("name", &[]), "");
    assert_eq!(rules_sort_text("", &[]), "Playlist default");
    // limit == 0 ? "None" : "" + limit
    for (n, s) in [(0, "None"), (1, "1"), (5000, "5000")] {
        assert_eq!(rules_limit_text(n), s);
    }
}

#[test]
fn rule_rows_match_the_old_theme() {
    // r.mode == "any" ? "Any of these" : r.mode == "none" ? "None of these" : "All of these"
    for (m, s) in [
        ("all", "All of these"),
        ("any", "Any of these"),
        ("none", "None of these"),
        ("", "All of these"),
        ("x", "All of these"),
    ] {
        assert_eq!(rule_mode_text(m), s);
    }
    // n.mode == "all" ? "any" : n.mode == "any" ? "none" : "all"
    for (m, s) in [
        ("all", "any"),
        ("any", "none"),
        ("none", "all"),
        ("", "all"),
        ("x", "all"),
    ] {
        assert_eq!(rule_next_mode(m), s);
    }
    // r.kind == "group" ? <mode words> : r.field-label + " " + r.op-label
    assert_eq!(rule_line("group", "any", "Runner", "is"), "Any of these");
    assert_eq!(rule_line("leaf", "any", "Runner", "is"), "Runner is");
    assert_eq!(rule_line("leaf", "all", "", ""), " ");
}

#[test]
fn side_texts_match_the_old_theme() {
    // m.id == "" ? "" : count + (detail != "" ? "\n" + detail : "") + (flag != "" ? "\n" + flag : "") + (summary != "" ? "\n\n" + summary : "")
    assert_eq!(managed_side_text("", "3 games", "d", "f", "s"), "");
    assert_eq!(managed_side_text("a", "3 games", "", "", ""), "3 games");
    assert_eq!(
        managed_side_text("a", "3 games", "Blue", "", ""),
        "3 games\nBlue"
    );
    assert_eq!(
        managed_side_text("a", "\u{2014}", "", "Shown: On", "Sum"),
        "\u{2014}\nShown: On\n\nSum"
    );
    assert_eq!(
        managed_side_text("a", "1 game", "D", "F", "S"),
        "1 game\nD\nF\n\nS"
    );
    // kind-text + "\n" + count-text + (summary != "" ? "\n\n" + summary : "")
    assert_eq!(
        collection_side_text("Built in", "2 games", ""),
        "Built in\n2 games"
    );
    assert_eq!(
        collection_side_text("Smart playlist", "No games yet", "All of: x"),
        "Smart playlist\nNo games yet\n\nAll of: x"
    );
}

#[test]
fn news_words_match_the_old_theme() {
    // GamePage.fresh + " " + "NEW"   (only drawn when fresh > 0)
    assert_eq!(news_fresh_text(0), "");
    assert_eq!(news_fresh_text(-1), "");
    assert_eq!(news_fresh_text(3), "3 NEW");
    // source == "" ? date-text : date-text + "  \u{b7}  " + source
    assert_eq!(news_byline("3 d ago", ""), "3 d ago");
    assert_eq!(
        news_byline("3 d ago", "PC Gamer"),
        "3 d ago  \u{b7}  PC Gamer"
    );
    assert_eq!(news_byline("", "X"), "  \u{b7}  X");
    // hot && !is-new ? date-text + "  \u{b7}  " + "Hot" : date-text
    for (hot, new, s) in [
        (false, false, "1 d"),
        (true, false, "1 d  \u{b7}  Hot"),
        (true, true, "1 d"),
        (false, true, "1 d"),
    ] {
        assert_eq!(news_second("1 d", hot, new), s);
    }
    // hot ? "HOT" : "NEW" (drawn when is-new || hot)
    for (hot, new, s) in [
        (false, false, ""),
        (true, false, "HOT"),
        (true, true, "HOT"),
        (false, true, "NEW"),
    ] {
        assert_eq!(news_flag_text(hot, new), s);
    }
}

#[test]
fn filter_words_match_the_old_theme() {
    assert_eq!(sort_dir_text(true), "Descending");
    assert_eq!(sort_dir_text(false), "Ascending");
    // for c[i] in sorts: if c.id == Library.sort -> found(i)   (the first one)
    assert_eq!(index_of_id(&["name", "played", "played"], "played"), 1);
    assert_eq!(index_of_id(&["name"], "x"), -1);
    assert_eq!(index_of_id(&[], ""), -1);
    // c.id == group-by || (none(group-by) && none(c.id)), none(id) = id == "" || id == "none"
    let modes = ["none", "runner", "genre"];
    for (g, i) in [
        ("none", 0),
        ("", 0),
        ("runner", 1),
        ("genre", 2),
        ("year", -1),
    ] {
        assert_eq!(group_index(&modes, g), i, "{g}");
    }
    assert_eq!(group_index(&["", "runner"], "none"), 0);
    // ranged ? (cur-min > min || cur-max < max ? round(cur-min) + " \u{2013} " + round(cur-max) : "") : chosen-count > 0 ? n + " chosen" : ""
    assert_eq!(facet_chosen_text(true, 0.0, 100.0, 0.0, 100.0, 1.0, 0), "");
    assert_eq!(
        facet_chosen_text(true, 0.0, 100.0, 10.4, 100.0, 1.0, 0),
        "10 \u{2013} 100"
    );
    assert_eq!(
        facet_chosen_text(true, 0.0, 100.0, 0.0, 99.5, 1.0, 9),
        "0 \u{2013} 100"
    );
    assert_eq!(facet_chosen_text(false, 0.0, 0.0, 0.0, 0.0, 1.0, 0), "");
    assert_eq!(
        facet_chosen_text(false, 0.0, 0.0, 0.0, 0.0, 1.0, 2),
        "2 chosen"
    );
    assert_eq!(range_number_text(-0.4), "0");
    assert_eq!(range_number_text(2.5), "3");
    assert_eq!(range_number_text(-2.5), "-3");
    // Math.max(min, Math.min(cur-max, cur-min + step)) ... Math.min(max, Math.max(cur-min, cur-max + step)), step = d * (step > 0 ? step : 1)
    assert_eq!(
        range_ends(0.0, 100.0, 5.0, 20.0, 80.0),
        [15.0, 25.0, 75.0, 85.0]
    );
    assert_eq!(
        range_ends(0.0, 100.0, 0.0, 0.0, 100.0),
        [0.0, 1.0, 99.0, 100.0]
    );
    assert_eq!(range_ends(0.0, 10.0, 5.0, 8.0, 9.0), [3.0, 9.0, 8.0, 10.0]);
    assert_eq!(range_ends(0.0, 10.0, 5.0, 5.0, 5.0), [0.0, 5.0, 5.0, 10.0]);
    // unknown ? "Unknown" : label;   has-count ? count : "\u{2014}"
    assert_eq!(facet_value_label(true, "x"), "Unknown");
    assert_eq!(facet_value_label(false, "Wine"), "Wine");
    assert_eq!(plain_count_or_dash(12, true), "12");
    assert_eq!(plain_count_or_dash(0, true), "0");
    assert_eq!(plain_count_or_dash(12, false), "\u{2014}");
    // "Save the changes to" + " " + active-name
    assert_eq!(presets_overwrite_text("Co-op"), "Save the changes to Co-op");
    assert_eq!(presets_overwrite_text(""), "Save the changes to ");
}

#[test]
fn small_lines_match_the_old_theme() {
    // x.name + (x.version != "" ? "  " + x.version : "")
    assert_eq!(extension_title_text("Ludusavi", ""), "Ludusavi");
    assert_eq!(extension_title_text("Ludusavi", "1.2"), "Ludusavi  1.2");
    // artist + (artist != "" && album != "" ? "   \u{b7}   " : "") + album
    for (a, b, s) in [
        ("", "", ""),
        ("A", "", "A"),
        ("", "B", "B"),
        ("A", "B", "A   \u{b7}   B"),
    ] {
        assert_eq!(music_byline(a, b), s);
    }
    // r.kind == "info" ? r.label : r.label + (r.shown != "" ? ": " + r.shown : "")
    assert_eq!(form_head_text("info", "L", "S"), "L");
    assert_eq!(form_head_text("toggle", "L", "S"), "L: S");
    assert_eq!(form_head_text("toggle", "L", ""), "L");
    // key + "\n" + shown + (!inherited ? "" : "\n" + note)
    assert_eq!(pair_line("K", "V", false, "n"), "K\nV");
    assert_eq!(pair_line("K", "V", true, "n"), "K\nV\nn");
    assert_eq!(pair_line("K", "", true, ""), "K\n\n");
    // facts.length > 0 ? facts[0].label + "  " + facts[0].text : (nothing drawn)
    assert_eq!(profile_fact_line(Some(("Games", "12"))), "Games  12");
    assert_eq!(profile_fact_line(None), "");
    // (file != "" ? file + (line > 0 ? ":" + line : "") + ": " : "") + message
    assert_eq!(diagnostic_line("", 3, "m"), "m");
    assert_eq!(diagnostic_line("a.slint", 0, "m"), "a.slint: m");
    assert_eq!(diagnostic_line("a.slint", 7, "m"), "a.slint:7: m");
    assert_eq!(diagnostic_line("a.slint", -1, "m"), "a.slint: m");
}

#[test]
fn game_and_art_lines_match_the_old_theme() {
    // source + (source != "" ? "\n" : "") + (playtime != "" ? playtime + "\n" : "") + last
    for (a, b, c, s) in [
        ("", "", "Last played \u{2014}", "Last played \u{2014}"),
        ("Wine", "", "Today", "Wine\nToday"),
        ("", "3 h", "Today", "3 h\nToday"),
        ("Wine", "3 h", "Yesterday", "Wine\n3 h\nYesterday"),
        ("Wine", "3 h", "", "Wine\n3 h\n"),
    ] {
        assert_eq!(game_side_lines(a, b, c), s);
    }
    // (by != "" ? "by " + by : "") + (by != "" && dims != "" ? D : "") + dims + (style != "" ? D + style : "") + (current ? D + "in use" : ""), D = "   \u{b7}   "
    let d = "   \u{b7}   ";
    for (by, w, h, style, cur, s) in [
        ("", 0, 0, "", false, String::new()),
        ("Ann", 0, 0, "", false, "by Ann".to_string()),
        ("Ann", 600, 900, "", false, format!("by Ann{d}600 x 900")),
        ("", 600, 900, "", false, "600 x 900".to_string()),
        ("", 600, 0, "", false, String::new()),
        (
            "Ann",
            600,
            900,
            "Dark",
            true,
            format!("by Ann{d}600 x 900{d}Dark{d}in use"),
        ),
        ("", 0, 0, "Dark", false, format!("{d}Dark")),
        ("", 0, 0, "", true, format!("{d}in use")),
    ] {
        assert_eq!(
            art_byline(by, w, h, style, cur),
            s,
            "{by} {w} {style} {cur}"
        );
    }
}

#[test]
fn a_range_of_dates_and_durations_is_said_in_days_and_hours() {
    // a day of this place's clock: the same value goes through the same zone
    let noon = 1_797_615_232_i64;
    let day = short_day_text(noon);
    assert!(day.ends_with("2026") && !day.contains("1797"), "{day}");
    assert_eq!(
        range_end_text(noon as f32, RANGE_STEP_DATE),
        short_day_text(noon as f32 as i64)
    );
    assert_eq!(range_end_text(44_280.0, RANGE_STEP_DURATION), "12.3 h");
    assert_eq!(range_end_text(0.0, RANGE_STEP_DURATION), "0 h");
    // numbers and ratings stay as they are
    assert_eq!(range_end_text(2021.4, 1.0), "2021");
    assert_eq!(range_end_text(7.5, 0.1), "8");
    let t = facet_chosen_text(
        true,
        0.0,
        360_000.0,
        3_600.0,
        44_280.0,
        RANGE_STEP_DURATION,
        0,
    );
    assert_eq!(t, "1 h \u{2013} 12.3 h");
}

#[test]
fn a_running_game_says_how_long_it_runs() {
    for (secs, t) in [
        (-1, ""),
        (59, ""),
        (60, "1 min"),
        (3599, "59 min"),
        (3600, "1 h"),
        (3660, "1 h 1 min"),
        (26 * 3600 + 300, "26 h 5 min"),
    ] {
        assert_eq!(uptime_text(secs), t, "{secs}");
    }
}
