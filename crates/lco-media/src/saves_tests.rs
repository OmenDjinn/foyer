use super::*;

/// A stand-in that notes what it was asked and answers as Ludusavi 0.31 does.
fn stand_in(name: &str, script: &str) -> (PathBuf, Asker) {
    let d = std::env::temp_dir().join(format!("lco-saves-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("home")).expect("a folder");
    let p = d.join("ludusavi");
    let t = format!(
        "#!/bin/sh\necho \"$*\" >> {}/asked\n{script}\n",
        d.display()
    );
    std::fs::write(&p, t).expect("a script");
    let cfg = Cfg {
        // (by the shell: a script that was just written may still be open for writing)
        program: Program {
            path: "/bin/sh".into(),
            first: vec![p.into()],
        },
        settings: d.join("saves.toml"),
        data: d.join("data"),
        roots: Roots {
            home: d.join("home"),
            configs: d.join("games"),
        },
        ludu: None,
    };
    let a = Asker {
        cfg,
        names: BTreeMap::new(),
    };
    (d, a)
}
fn game() -> Game {
    Game {
        key: "7".into(),
        slug: "test-a".into(),
        name: "Test A".into(),
        place: Place {
            runner: "wine".into(),
            config: "test-a-1".into(),
            ..Default::default()
        },
    }
}
const GOOD: &str = r#"case "$*" in
*find*lutris-id*) echo '{"errors":{"unknownGames":["x"]},"games":{}}'; exit 1;;
*find*) echo '{"games":{"Test Game A":{"score":1.0}}}';;
*backups*) echo '{"games":{"Test Game A":{"backupPath":"/b","backups":[{"name":".","when":"2026-12-01T22:18:15.5Z","os":"linux","locked":false},{"name":"backup-2","when":"2026-12-02T01:00:00Z","os":"linux","locked":true,"comment":"c"}]}}}';;
*restore*) echo '{"overall":{"processedGames":1,"changedGames":{"new":0,"different":1,"same":0}},"games":{}}';;
*backup*) echo '{"overall":{"processedGames":1,"changedGames":{"new":1,"different":0,"same":0}},"games":{}}';;
esac"#;
fn asked(d: &Path) -> Vec<String> {
    let t = std::fs::read_to_string(d.join("asked")).unwrap_or_default();
    t.lines().map(String::from).collect()
}

#[test]
fn the_settings_come_back_as_they_were_kept() {
    let f = std::env::temp_dir().join(format!("lco-saves-set-{}.toml", std::process::id()));
    let mut s = Settings {
        on: true,
        after: false,
        place: "own".into(),
        folder: "~/Backups".into(),
        full: 3,
        small: 2,
        zip: true,
        compression: "zstd".into(),
        level: 30,
        cloud: true,
        ..Default::default()
    };
    assert_eq!(s.level_now(), Some(22));
    s.titles.insert("a-b".into(), "A & \"B\"".into());
    s.keep(&f).expect("kept");
    assert_eq!(Settings::read(&f), s);
    let _ = std::fs::remove_file(&f);
    assert_eq!(Settings::read(&f), Settings::default());
    assert_eq!(
        s.path(Path::new("/d"), Path::new("/home/me")),
        Some("/home/me/Backups".into())
    );
    s.folder = "/".into();
    assert_eq!(
        s.path(Path::new("/d"), Path::new("/home/me")),
        Some("/d/saves".into())
    );
    s.place = "ludusavi".into();
    assert_eq!(s.path(Path::new("/d"), Path::new("/home/me")), None);
}

#[test]
fn a_game_s_backups_are_found_newest_first() {
    let (d, mut a) = stand_in("look", GOOD);
    let g = game();
    // nothing was ever backed up: only its name is asked for
    assert_eq!(a.found(&g).map(|f| f.backups.len()), Ok(0));
    std::fs::create_dir_all(d.join("data/saves")).expect("a folder");
    let f = a.found(&g).expect("found");
    assert_eq!(f.title, "Test Game A");
    let ids: Vec<_> = f.backups.iter().map(|b| b.id.as_str()).collect();
    assert_eq!(ids, ["backup-2", "."]);
    assert!(f.backups[0].locked && f.backups[0].comment == "c");
    assert_eq!(f.backups[1].at, 1_796_163_495);
    let l = asked(&d);
    assert_eq!(l.len(), 3, "{l:?}");
    assert_eq!(l[0], "--no-manifest-update find --api --lutris-id test-a");
    assert_eq!(
        l[1],
        "--no-manifest-update find --api --normalized -- Test A"
    );
}

#[test]
fn a_backup_is_of_one_game_and_never_goes_to_the_cloud_by_itself() {
    let (d, mut a) = stand_in("one", GOOD);
    let pfx = d.join("pfx/one");
    std::fs::create_dir_all(&pfx).expect("a folder");
    std::fs::create_dir_all(d.join("games")).expect("a folder");
    let t = format!("game:\n  prefix: {}\n", pfx.display());
    std::fs::write(d.join("games/test-a-1.yml"), t).expect("a file");
    let mut g = game();
    g.slug.clear();
    assert_eq!(
        a.back_up(&g).as_deref(),
        Ok("The saves of Test A are backed up.")
    );
    let l = asked(&d);
    let want = format!(
        "--no-manifest-update backup --api --force --full-limit 5 --differential-limit 0 --format simple --no-cloud-sync --path {0}/data/saves --wine-prefix {0}/pfx/one -- Test Game A",
        d.display()
    );
    assert_eq!(l.last(), Some(&want));
    // in Ludusavi's own folder Ludusavi's own rules hold
    let s = Settings {
        place: "ludusavi".into(),
        titles: [("test-a".to_string(), "Another".to_string())].into(),
        ..Default::default()
    };
    s.keep(&a.cfg.settings).expect("kept");
    let mut g = game();
    g.place.runner = "linux".into();
    a.back_up(&g).expect("backed up");
    let l = asked(&d);
    let want = "--no-manifest-update backup --api --force --no-cloud-sync -- Another";
    assert_eq!(l.last().map(String::as_str), Some(want));
}

#[test]
fn what_is_there_is_copied_before_anything_is_restored() {
    let (d, mut a) = stand_in("back", GOOD);
    std::fs::create_dir_all(d.join("data/saves")).expect("a folder");
    assert!(a.restore(&game(), "backup-2").is_ok());
    let l = asked(&d);
    let (safe, back) = (&l[l.len() - 2], &l[l.len() - 1]);
    assert!(
        safe.contains(" backup ") && safe.contains("saves-before-restore"),
        "{safe}"
    );
    assert!(
        back.contains(" restore ") && back.contains("--backup backup-2"),
        "{back}"
    );
    assert!(back.contains("--no-cloud-sync"), "{back}");
    assert!(a.restore(&game(), "gone").is_err());

    // the copy fails: nothing is restored
    let bad = GOOD.replacen("*restore*)", "*saves-before*) echo '{\"errors\":{\"someGamesFailed\":true},\"overall\":{\"processedGames\":1}}'; exit 1;;\n*restore*)", 1);
    let (d, mut a) = stand_in("bad", &bad);
    std::fs::create_dir_all(d.join("data/saves")).expect("a folder");
    assert!(a.restore(&game(), "backup-2").is_err());
    assert!(!asked(&d).iter().any(|l| l.contains(" restore ")));
}

#[test]
fn what_is_no_answer_is_told() {
    let (_, mut a) = stand_in("none", "echo 'no such thing' >&2; exit 2");
    assert_eq!(a.found(&game()), Err("no such thing".into()));
    let (_, mut a) = stand_in(
        "unknown",
        "echo '{\"errors\":{\"unknownGames\":[\"x\"]},\"games\":{}}'; exit 1",
    );
    assert_eq!(a.found(&game()), Ok(Found::default()));
    assert_eq!(
        a.back_up(&game()),
        Err("Ludusavi does not know Test A.".into())
    );
}

/// The words of the real one without a network, in German, and how it ends then
const NO_LIST: &str = "echo 'Fehler: Die Manifest-Datei konnte nicht auf eine Aktualisierung überprüft werden. Besteht eine Internetverbindung?' >&2; exit 1";

#[test]
fn a_ludusavi_that_was_never_opened_gets_its_list_first() {
    let script = format!(
        "D=$(dirname \"$0\")\ncase \"$*\" in *'manifest update'*) echo x > \"$D/own/manifest.yaml\"; exit 0;; esac\n{GOOD}"
    );
    let (d, mut a) = stand_in("fresh", &script);
    std::fs::create_dir_all(d.join("own")).expect("a folder");
    a.cfg.ludu = Some(d.join("own"));
    assert_eq!(a.found(&game()).map(|f| f.title), Ok("Test Game A".into()));
    a.names.clear();
    a.found(&game()).expect("found");
    let l = asked(&d);
    let updates = l.iter().filter(|x| x.contains("manifest update")).count();
    assert_eq!((l[0].as_str(), updates), ("manifest update --force", 1));
    // its title may be known here all the same: it was installed anew
    std::fs::remove_file(d.join("own/manifest.yaml")).expect("the list");
    let s = Settings {
        titles: [("test-a".to_string(), "Test Game A".to_string())].into(),
        ..Settings::default()
    };
    s.keep(&a.cfg.settings).expect("kept");
    a.found(&game()).expect("found");
    assert!(d.join("own/manifest.yaml").exists());

    // it cannot be had: that is said, in whatever language, and not that the game is unknown
    let (d, mut a) = stand_in("offline", NO_LIST);
    std::fs::create_dir_all(d.join("own")).expect("a folder");
    a.cfg.ludu = Some(d.join("own"));
    let e = a.found(&game()).expect_err("no list");
    assert!(e.starts_with("Fehler: "), "{e}");
    assert!(a.update().is_err());
}

#[test]
fn a_game_that_is_left_out_is_not_backed_up_after_it() {
    let (d, mut a) = stand_in("left", GOOD);
    std::fs::create_dir_all(d.join("own")).expect("a folder");
    std::fs::write(d.join("own/manifest.yaml"), "").expect("a file");
    let own = |l: &str| {
        let t = format!("backup:\n  ignoredGames: [{l}]\n");
        std::fs::write(d.join("own/config.yaml"), t).expect("a file");
    };
    a.cfg.ludu = Some(d.join("own"));
    own("Test Game A");
    assert!(a.after(&game()).is_err());
    // the name it has in the library, as an older Foyer wrote it
    own("Test A");
    assert!(a.after(&game()).is_err());
    assert!(!asked(&d).iter().any(|l| l.contains(" backup ")));
    // Ludusavi goes by the letter
    own("test game a");
    assert!(a.after(&game()).is_ok());
    assert!(a.back_up(&game()).is_ok());
    // once its title is known, its name stands for another game
    own("Test A");
    let s = Settings {
        titles: [("test-a".to_string(), "Test Game A".to_string())].into(),
        ..Default::default()
    };
    s.keep(&a.cfg.settings).expect("kept");
    assert!(a.after(&game()).is_ok());
}

/// A game's name in the library may be Ludusavi's title of another one: a remake and the game it is of.
#[test]
fn a_name_may_be_the_title_of_another_game() {
    let script = |own: &str| {
        format!(
            "case \"$*\" in\n*lutris-id*) echo '{{\"games\":{{\"Test A (2023)\":{{\"score\":1.0}}}}}}';;\n*'-- Test A') {own};;\nesac"
        )
    };
    let (_, mut a) = stand_in(
        "other",
        &script("echo '{\"games\":{\"Test A\":{\"score\":1.0}}}'"),
    );
    let t = vec!["Test A (2023)".to_string()];
    assert_eq!(a.titles(&[game()], true), Ok((t.clone(), true)));
    assert_eq!(a.titles(&[game()], false), Ok((t.clone(), false)));
    let (_, mut a) = stand_in(
        "no-other",
        &script("echo '{\"errors\":{\"unknownGames\":[\"Test A\"]},\"games\":{}}'; exit 1"),
    );
    assert_eq!(a.titles(&[game()], true), Ok((t, false)));
}
