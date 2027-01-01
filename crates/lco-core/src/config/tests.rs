use super::*;

#[test]
fn the_category_clean_up_is_off_until_the_user_turns_it_on() {
    assert!(!Config::default().clean_stale_categories);
    assert!(!Config::parse("", "t").unwrap().clean_stale_categories);
}

#[test]
fn quarantine_keeps_the_broken_file() {
    let d = std::env::temp_dir().join(format!("lco-quar-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let p = d.join("config.toml");
    std::fs::write(&p, "output = [broken").unwrap();
    assert!(Config::load_from(&p).is_err());
    let q = Config::quarantine(&p).unwrap();
    assert_eq!(q, d.join("config.toml.bad"));
    assert!(!p.exists() && q.exists());
    // a second broken file does not overwrite the first
    std::fs::write(&p, "x = ").unwrap();
    assert_eq!(Config::quarantine(&p).unwrap(), d.join("config.toml.bad.1"));
    assert!(Config::quarantine(&p).is_none());
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn the_sound_keys_default_and_idle_after_is_held_to_its_range() {
    let c = Config::parse("", "t").unwrap();
    assert!(c.ui_sounds && c.music);
    assert_eq!(
        (c.ui_sound_volume, c.music_volume, c.idle_after_s),
        (85, 80, 60)
    );
    assert_eq!(c.idle_after(), std::time::Duration::from_secs(60));
    let c = Config::parse(
        "idle_after_s = 3\nmusic = false\nui_sound_volume = 40\n",
        "t",
    )
    .unwrap();
    assert_eq!(c.idle_after(), std::time::Duration::from_secs(15));
    assert!(!c.music);
    assert_eq!(c.ui_sound_volume, 40);
    let c = Config::parse("idle_after_s = 9000\n", "t").unwrap();
    assert_eq!(c.idle_after(), std::time::Duration::from_secs(600));
}

#[test]
fn steams_memory_is_moved_to_swap_unless_turned_off() {
    assert!(Config::default().steam_reclaim);
    assert!(Config::parse("", "t").unwrap().steam_reclaim);
    assert!(
        !Config::parse("steam_reclaim = false\n", "t")
            .unwrap()
            .steam_reclaim
    );
}

#[test]
fn steam_starts_lean_unless_turned_off() {
    assert!(Config::default().steam_lean);
    assert!(Config::parse("", "t").unwrap().steam_lean);
    assert!(
        !Config::parse("steam_lean = false\n", "t")
            .unwrap()
            .steam_lean
    );
}

#[test]
fn what_steam_hides_is_hidden_unless_turned_off() {
    assert!(Config::default().steam_hidden);
    assert!(Config::parse("", "t").unwrap().steam_hidden);
    assert!(
        !Config::parse("steam_hidden = false\n", "t")
            .unwrap()
            .steam_hidden
    );
}

#[test]
fn a_new_version_is_looked_for_unless_turned_off() {
    let c = Config::parse("", "t").unwrap();
    assert!(c.update_look && c.update_from.is_empty());
    let c = Config::parse("update_look = false\nupdate_from = \"/a\"\n", "t").unwrap();
    assert!(!c.update_look);
    assert_eq!(c.update_from, "/a");
    // the parts: nothing installs itself, and only the project's own list is read, until somebody says otherwise
    assert!(!c.component_auto && !c.component_test_list);
    assert!(c.component_from.is_empty() && c.component_key.is_empty());
    let c = Config::parse("component_auto = true\ncomponent_from = \"/b\"\ncomponent_key = \"k\"\ncomponent_test_list = true\n", "t").unwrap();
    assert!(c.component_auto && c.component_test_list);
    assert_eq!(
        (c.component_from.as_str(), c.component_key.as_str()),
        ("/b", "k")
    );
}

#[test]
fn the_overlay_over_games_is_on_unless_turned_off() {
    assert!(Config::default().in_game_overlay);
    assert!(Config::parse("", "t").unwrap().in_game_overlay);
    assert!(
        !Config::parse("in_game_overlay = false\n", "t")
            .unwrap()
            .in_game_overlay
    );
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("config.toml");
    let mut c = Config::default();
    c.in_game_overlay = false;
    c.save_to(&p).unwrap();
    assert!(!Config::load_from(&p).unwrap().in_game_overlay);
}

#[test]
fn empty_is_default() {
    assert_eq!(Config::parse("", "t").unwrap(), Config::default());
}

#[test]
fn fields_parse() {
    let c = Config::parse("output = \"DP-2\"\nrenderer = \"femtovg\"\n", "t").unwrap();
    assert_eq!(c.output, "DP-2");
    assert_eq!(c.renderer, "femtovg");
    assert_eq!(c.preset, "dracula");
}

#[test]
fn missing_file_is_default() {
    let c = Config::load_from(Path::new("/nonexistent-lco/config.toml")).unwrap();
    assert_eq!(c, Config::default());
}

#[test]
fn save_load_roundtrip_and_no_tmp_left() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("sub/config.toml");
    let c = Config {
        output: "DP-2".into(),
        preset: "classic".into(),
        glyphs: "playstation".into(),
        show_hidden: true,
        library_sort: "playtime".into(),
        take_focus: false,
        ..Config::default()
    };
    c.save_to(&p).unwrap();
    assert_eq!(Config::load_from(&p).unwrap(), c);
    let names: Vec<_> = std::fs::read_dir(p.parent().unwrap())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(names, ["config.toml"]);
    // overwrite
    Config::default().save_to(&p).unwrap();
    assert_eq!(Config::load_from(&p).unwrap(), Config::default());
}

#[test]
fn new_keys_default_and_unknown_keys_tolerated() {
    let c = Config::parse("preset = \"classic\"\nfuture_key = 3\n", "t").unwrap();
    assert_eq!(c.preset, "classic");
    assert_eq!(c.glyphs, "auto");
    assert!(c.take_focus && !c.show_hidden);
    assert_eq!(c.library_sort, "name");
    // the Welcome channel is shown until the user hides it
    assert!(c.welcome);
    // a game is paused while the guide or the console is in front, until the user says otherwise
    assert_eq!(c.game_while_away, "pause");
    let m = Config::parse("game_while_away = \"mute\"\n", "t").unwrap();
    assert_eq!(m.game_while_away, "mute");
}

#[test]
fn a_hidden_welcome_channel_stays_hidden_after_a_save() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("config.toml");
    let c = Config {
        welcome: false,
        ..Config::default()
    };
    c.save_to(&p).unwrap();
    assert!(
        std::fs::read_to_string(&p)
            .unwrap()
            .contains("welcome = false")
    );
    assert!(!Config::load_from(&p).unwrap().welcome);
    assert!(!Config::parse("welcome = false\n", "t").unwrap().welcome);
}

#[test]
fn failed_save_keeps_old_file() {
    // r-TS-10: the failure is injected with a directory where the temp file goes, so it
    // fails the same for root and for the user (a permission trick would not for root)
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("config.toml");
    let before = Config {
        preset: "classic".into(),
        ..Config::default()
    };
    before.save_to(&p).unwrap();
    let bytes = std::fs::read(&p).unwrap();
    std::fs::create_dir(t.path().join("config.toml.tmp")).unwrap();
    let r = Config {
        preset: "dracula".into(),
        show_hidden: true,
        ..Config::default()
    }
    .save_to(&p);
    assert!(r.is_err(), "the save must fail");
    assert_eq!(
        std::fs::read(&p).unwrap(),
        bytes,
        "the old file is untouched"
    );
    assert_eq!(Config::load_from(&p).unwrap(), before);
    let tmp = t.path().join("config.toml.tmp");
    assert!(tmp.is_dir(), "nothing of ours was left in place of it");
    assert_eq!(std::fs::read_dir(&tmp).unwrap().count(), 0);
    let others: Vec<_> = std::fs::read_dir(t.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n != "config.toml" && n != "config.toml.tmp")
        .collect();
    assert!(others.is_empty(), "{others:?}");
}

#[test]
fn a_salvaged_config_is_written_back_and_the_second_load_is_clean() {
    // r22-AW-3 / r22-HC-9: one wrong value; the other settings must survive a restart
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("config.toml");
    std::fs::write(
        &p,
        "# my notes\npreset = \"classic\"\nshow_hidden = \"yes\"\nfuture_key = 3\n",
    )
    .unwrap();
    let l = Config::load_or_recover(&p);
    assert_eq!(l.config.preset, "classic");
    assert!(l.note.as_deref().unwrap().contains("config.toml.bad"));
    let second = Config::load_or_recover(&p);
    assert_eq!(second.config.preset, "classic", "kept on the next start");
    assert_eq!(second.note, None, "and nothing more to say");
    let text = std::fs::read_to_string(&p).unwrap();
    assert!(
        text.contains("# my notes") && text.contains("future_key = 3"),
        "{text}"
    );
    assert!(t.path().join("config.toml.bad").exists());
}

#[test]
fn the_read_only_loader_leaves_a_broken_file_alone() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("config.toml");
    let text = "preset = \"classic\"\nshow_hidden = \"yes\"\n";
    std::fs::write(&p, text).unwrap();
    let l = Config::load_read_only(&p);
    assert_eq!(l.config.preset, "classic");
    assert!(l.note.is_some() && !l.save_ok);
    assert_eq!(std::fs::read_to_string(&p).unwrap(), text);
    let names: Vec<_> = std::fs::read_dir(t.path()).unwrap().collect();
    assert_eq!(names.len(), 1, "no .bad file");
}

#[test]
fn saving_over_a_file_broken_after_start_says_where_it_went() {
    // r21-HB-6 / r21-LW-6
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("config.toml");
    Config::default().save_to(&p).unwrap();
    assert_eq!(Config::default().save_noting(&p).unwrap(), None);
    std::fs::write(&p, "preset = [broken").unwrap();
    let q = Config::default().save_noting(&p).unwrap();
    assert_eq!(q, Some(t.path().join("config.toml.bad")));
    assert_eq!(
        std::fs::read_to_string(q.unwrap()).unwrap(),
        "preset = [broken"
    );
}

#[test]
fn refuses_lutris_directory() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join(".config/lutris/config.toml");
    assert!(Config::default().save_to(&p).is_err());
    assert!(!t.path().join(".config").exists());
}

#[test]
fn broken_file_survives_the_next_save() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("config.toml");
    let text = "# my setup\noutput = \"DP-2\"\nrenderer = 3\n";
    std::fs::write(&p, text).unwrap();
    let l = Config::load_or_recover(&p);
    assert!(l.save_ok && l.note.as_deref().unwrap().contains("config.toml.bad"));
    // one wrong value does not reset the rest (r3-CD-4)
    assert_eq!(l.config.output, "DP-2");
    assert_eq!(l.config.renderer, Config::default().renderer);
    // the first settings change writes a new file; the user's text is still there
    Config {
        show_hidden: true,
        ..l.config
    }
    .save_to(&p)
    .unwrap();
    assert_eq!(
        std::fs::read_to_string(t.path().join("config.toml.bad")).unwrap(),
        text
    );
    assert!(Config::load_from(&p).unwrap().show_hidden);
}

#[test]
fn one_wrong_value_keeps_the_other_settings_and_the_note_says_which_and_why() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("config.toml");
    std::fs::write(
        &p,
        "output = \"DP-2\"\nshow_hidden = \"yes\"\nglyphs = \"xbox\"\n",
    )
    .unwrap();
    let l = Config::load_or_recover(&p);
    assert_eq!(l.config.output, "DP-2");
    assert_eq!(l.config.glyphs, "xbox");
    assert!(!l.config.show_hidden);
    let n = l.note.unwrap();
    assert!(
        n.contains("'show_hidden'") && n.contains("config.toml.bad"),
        "{n}"
    );
    assert!(!n.contains("'output'"), "{n}");
}

#[test]
fn a_demo_run_reads_a_bad_config_without_moving_it() {
    // r30-SP-7: --fake and test runs write nothing of the user's
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("config.toml");
    std::fs::write(&p, "output = \"DP-2\"\nshow_hidden = \"yes\"\n").unwrap();
    let l = Config::load_read_only(&p);
    assert_eq!(l.config.output, "DP-2", "the readable keys are used");
    assert!(!l.save_ok);
    assert!(l.note.unwrap().contains("left as it is"));
    assert!(p.exists(), "the file stays");
    assert!(!t.path().join("config.toml.bad").exists());
    // the normal run moves it aside
    let l = Config::load_or_recover(&p);
    // (the readable keys are written back to a new config.toml at once, r22-AW-3)
    assert!(l.save_ok && t.path().join("config.toml.bad").exists());
    assert_eq!(Config::load_from(&p).unwrap().output, "DP-2");
}

#[test]
fn a_file_that_is_not_toml_says_why_and_resets_everything() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("config.toml");
    std::fs::write(&p, "output = [broken\n").unwrap();
    let l = Config::load_or_recover(&p);
    assert_eq!(l.config, Config::default());
    let n = l.note.unwrap();
    assert!(
        n.contains("every setting is at its default") && n.contains("config.toml.bad"),
        "{n}"
    );
    assert!(n.len() > 80, "the parse reason is missing: {n}");
}

#[test]
fn unreadable_file_is_left_alone_and_saving_is_off() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("config.toml");
    std::fs::write(&p, [0xff, 0xfe, b'=', 0x80]).unwrap(); // not UTF-8: read_to_string fails
    let l = Config::load_or_recover(&p);
    assert!(!l.save_ok && l.note.is_some());
    assert_eq!(std::fs::read(&p).unwrap(), [0xff, 0xfe, b'=', 0x80]);
    assert!(!t.path().join("config.toml.bad").exists());
    // a directory where the file should be: same
    let d = t.path().join("sub/config.toml");
    std::fs::create_dir_all(&d).unwrap();
    assert!(!Config::load_or_recover(&d).save_ok);
    // nothing there: defaults, saving fine, no note
    let n = Config::load_or_recover(&t.path().join("none.toml"));
    assert!(n.save_ok && n.note.is_none());
}

#[test]
fn save_keeps_comments_and_unknown_keys() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("config.toml");
    std::fs::write(
        &p,
        "# my notes\nfuture_key = 3\noutput = \"DP-2\" # the TV\n\n[extra]\nx = 1\n",
    )
    .unwrap();
    let mut c = Config::load_from(&p).unwrap();
    c.preset = "classic".into();
    c.output = "DP-1".into();
    c.save_to(&p).unwrap();
    let out = std::fs::read_to_string(&p).unwrap();
    assert!(out.contains("# my notes"), "{out}");
    assert!(out.contains("future_key = 3"), "{out}");
    assert!(out.contains("[extra]") && out.contains("x = 1"), "{out}");
    assert!(out.contains("output = \"DP-1\" # the TV"), "{out}");
    let back = Config::load_from(&p).unwrap();
    assert_eq!(
        (back.preset.as_str(), back.output.as_str()),
        ("classic", "DP-1")
    );
    // saving the same thing twice changes nothing
    c.save_to(&p).unwrap();
    assert_eq!(std::fs::read_to_string(&p).unwrap(), out);
}

#[test]
fn the_games_of_their_own_are_written_whole_and_leave_when_taken_out() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("config.toml");
    std::fs::write(&p, "# my notes\noutput = \"DP-2\"\n\n[extra]\nx = 1\n").unwrap();
    let mut c = Config::load_from(&p).unwrap();
    assert!(c.game_while_away_for.is_empty());
    c.game_while_away_for
        .insert("Ball Game 2021".into(), "mute".into());
    c.game_while_away_for.insert("Puck".into(), "keep".into());
    c.save_to(&p).unwrap();
    let out = std::fs::read_to_string(&p).unwrap();
    assert!(
        out.contains("# my notes") && out.contains("[extra]"),
        "{out}"
    );
    let back = Config::load_from(&p).unwrap();
    assert_eq!(back.game_while_away_for, c.game_while_away_for);
    assert_eq!(back.output, "DP-2");
    // the same again changes nothing
    c.save_to(&p).unwrap();
    assert_eq!(std::fs::read_to_string(&p).unwrap(), out);
    // one taken out, one changed
    c.game_while_away_for.remove("Puck");
    c.game_while_away_for
        .insert("Ball Game 2021".into(), "keep".into());
    c.save_to(&p).unwrap();
    let back = Config::load_from(&p).unwrap();
    assert_eq!(back.game_while_away_for.len(), 1);
    assert_eq!(back.game_while_away_for["Ball Game 2021"], "keep");
    // none left: the table is gone, the rest stays
    c.game_while_away_for.clear();
    c.save_to(&p).unwrap();
    let out = std::fs::read_to_string(&p).unwrap();
    assert!(!out.contains("game_while_away_for"), "{out}");
    assert!(out.contains("[extra]") && out.contains("x = 1"), "{out}");
    // a file without the key reads as none
    assert!(
        Config::load_from(&p)
            .unwrap()
            .game_while_away_for
            .is_empty()
    );
}

#[test]
fn saving_over_a_file_that_does_not_parse_keeps_the_users_text() {
    // r8-CF-1: a typo saved in an editor while the console runs
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(&path, "# mine\nshow_hidden = \"oops\n").unwrap();
    Config::default().save_to(&path).unwrap();
    let bad = dir.path().join("config.toml.bad");
    assert_eq!(
        std::fs::read_to_string(bad).unwrap(),
        "# mine\nshow_hidden = \"oops\n"
    );
    assert!(
        Config::load_from(&path).is_ok(),
        "a fresh valid file was written"
    );
}

#[test]
fn saving_over_non_utf8_or_unreadable_content_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(&path, [0xff, 0xfe, 0x00, 0x41]).unwrap();
    assert!(Config::default().save_to(&path).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), [0xff, 0xfe, 0x00, 0x41]);
    assert!(!dir.path().join("config.toml.bad").exists());
}

#[test]
fn a_symlink_to_a_broken_file_is_neither_moved_nor_overwritten() {
    // r8-CF-5
    let dir = tempfile::tempdir().unwrap();
    let real = dir.path().join("dotfiles-config.toml");
    std::fs::write(&real, "this = is = broken").unwrap();
    let link = dir.path().join("config.toml");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    assert_eq!(Config::quarantine(&link), None, "the link is never moved");
    assert!(Config::default().save_to(&link).is_err());
    assert!(std::fs::symlink_metadata(&link).unwrap().is_symlink());
    assert_eq!(
        std::fs::read_to_string(&real).unwrap(),
        "this = is = broken"
    );
    let l = Config::load_or_recover(&link);
    assert!(!l.save_ok, "startup turns saving off for this run");
    assert!(std::fs::symlink_metadata(&link).unwrap().is_symlink());
}

#[test]
fn a_dangling_link_is_written_through_and_stays_a_link() {
    // r8-CF-5: the target is missing (a dotfiles link before the file exists)
    let t = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(t.path().join("dotfiles")).unwrap();
    let link = t.path().join("config.toml");
    // a relative link, through a second link
    std::os::unix::fs::symlink("dotfiles/mid.toml", &link).unwrap();
    std::os::unix::fs::symlink("gone.toml", t.path().join("dotfiles/mid.toml")).unwrap();
    let cfg = Config {
        preset: "classic".into(),
        ..Config::default()
    };
    cfg.save_to(&link).unwrap();
    let m = |p: &Path| std::fs::symlink_metadata(p).unwrap().is_symlink();
    assert!(m(&link), "the link is still a link");
    assert!(
        m(&t.path().join("dotfiles/mid.toml")),
        "so is the second one"
    );
    assert!(!m(&t.path().join("dotfiles/gone.toml")));
    assert_eq!(Config::load_from(&link).unwrap().preset, "classic");
}

#[test]
fn a_dangling_link_into_a_missing_folder_refuses_and_stays() {
    let t = tempfile::tempdir().unwrap();
    let link = t.path().join("config.toml");
    std::os::unix::fs::symlink(t.path().join("nodir/config.toml"), &link).unwrap();
    assert!(Config::default().save_to(&link).is_err());
    assert!(std::fs::symlink_metadata(&link).unwrap().is_symlink());
    assert!(!t.path().join("nodir").exists(), "no folder is created");
    // a link loop is refused too
    let a = t.path().join("a");
    let b = t.path().join("b");
    std::os::unix::fs::symlink(&b, &a).unwrap();
    std::os::unix::fs::symlink(&a, &b).unwrap();
    assert!(Config::default().save_to(&a).is_err());
    assert!(std::fs::symlink_metadata(&a).unwrap().is_symlink());
}

#[test]
fn a_symlinked_config_stays_a_symlink() {
    let t = tempfile::tempdir().unwrap();
    let real = t.path().join("dotfiles/config.toml");
    std::fs::create_dir_all(real.parent().unwrap()).unwrap();
    std::fs::write(&real, "preset = \"dracula\"\n").unwrap();
    let link = t.path().join("config.toml");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    Config {
        preset: "classic".into(),
        ..Config::default()
    }
    .save_to(&link)
    .unwrap();
    assert!(
        std::fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert_eq!(Config::load_from(&real).unwrap().preset, "classic");
}

#[test]
fn steam_friends_and_notices_are_on_until_turned_off() {
    let c = Config::parse("", "t").unwrap();
    assert!(c.steam_friends && c.steam_notices && c.steam_notices_off.is_empty());
    let off = "steam_friends = false\nsteam_notices = false\nsteam_notices_off = [\"people\"]\n";
    let c = Config::parse(off, "t").unwrap();
    assert!(!c.steam_friends && !c.steam_notices);
    assert_eq!(c.steam_notices_off, ["people"]);
}

#[test]
fn only_the_first_start_on_a_pc_looks_games_up_online() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("lutris-console/config.toml");
    // Foyer ran here before, without a file: nothing is switched on
    assert!(!Config::first_start(&p, true).unwrap());
    assert!(!p.exists() && !Config::load_from(&p).unwrap().online_details);
    // somebody new
    assert!(Config::first_start(&p, false).unwrap());
    let mut c = Config::load_from(&p).unwrap();
    assert!(c.online_details);
    c.online_details = false;
    assert_eq!(
        c,
        Config::default(),
        "everything else is as it always started"
    );
    // a file that is there is not touched, whoever made it
    std::fs::write(&p, "take_focus = false\n").unwrap();
    assert!(!Config::first_start(&p, false).unwrap());
    assert_eq!(std::fs::read_to_string(&p).unwrap(), "take_focus = false\n");
    let link = d.path().join("link.toml");
    std::os::unix::fs::symlink(d.path().join("gone/config.toml"), &link).unwrap();
    assert!(!Config::first_start(&link, false).unwrap());
}
