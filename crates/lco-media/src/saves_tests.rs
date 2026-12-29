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
        at: 1,
        stopped: Default::default(),
    };
    (d, a)
}
fn game() -> Game {
    Game {
        hidden: false,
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
        a.back_up(&g, &|_| ()).as_deref(),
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
    a.back_up(&g, &|_| ()).expect("backed up");
    let l = asked(&d);
    let want = "--no-manifest-update backup --api --force --no-cloud-sync -- Another";
    assert_eq!(l.last().map(String::as_str), Some(want));
}

#[test]
fn what_is_there_is_copied_before_anything_is_restored() {
    let (d, mut a) = stand_in("back", GOOD);
    std::fs::create_dir_all(d.join("data/saves")).expect("a folder");
    assert!(a.restore(&game(), "backup-2", false).is_ok());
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
    assert!(a.restore(&game(), "gone", false).is_err());

    // the copy fails: nothing is restored
    let bad = GOOD.replacen("*restore*)", "*saves-before*) echo '{\"errors\":{\"someGamesFailed\":true},\"overall\":{\"processedGames\":1}}'; exit 1;;\n*restore*)", 1);
    let (d, mut a) = stand_in("bad", &bad);
    std::fs::create_dir_all(d.join("data/saves")).expect("a folder");
    assert!(a.restore(&game(), "backup-2", false).is_err());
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
        a.back_up(&game(), &|_| ()),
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
    assert!(a.after(&game(), &|_| ()).is_err());
    // the name it has in the library, as an older Foyer wrote it
    own("Test A");
    assert!(a.after(&game(), &|_| ()).is_err());
    assert!(!asked(&d).iter().any(|l| l.contains(" backup ")));
    // Ludusavi goes by the letter
    own("test game a");
    assert!(a.after(&game(), &|_| ()).is_ok());
    assert!(a.back_up(&game(), &|_| ()).is_ok());
    // once its title is known, its name stands for another game
    own("Test A");
    let s = Settings {
        titles: [("test-a".to_string(), "Test Game A".to_string())].into(),
        ..Default::default()
    };
    s.keep(&a.cfg.settings).expect("kept");
    assert!(a.after(&game(), &|_| ()).is_ok());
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

/// A home with a Steam that has a library on another drive, and Ludusavi's own settings, which know nothing of either.
fn with_steam(name: &str, roots: &str) -> (PathBuf, Asker) {
    let (d, mut a) = stand_in(name, GOOD);
    let steam = d.join("home/.local/share/Steam");
    let other = d.join("drive/Games");
    for p in [&steam, &other] {
        std::fs::create_dir_all(p.join("steamapps")).expect("a folder");
    }
    std::fs::create_dir_all(d.join("home/.steam")).expect("a folder");
    std::os::unix::fs::symlink(&steam, d.join("home/.steam/steam")).expect("a link");
    let l = format!(
        "\"libraryfolders\"\n{{\n\"0\"\n{{\n\"path\"\t\"{}\"\n}}\n\"1\"\n{{\n\"path\"\t\"{}\"\n}}\n\"2\"\n{{\n\"path\"\t\"/not/there\"\n}}\n}}\n",
        steam.display(),
        other.display()
    );
    std::fs::write(steam.join("steamapps/libraryfolders.vdf"), l).expect("a file");
    std::fs::create_dir_all(d.join("own")).expect("a folder");
    std::fs::write(d.join("own/manifest.yaml"), "x: {}\n").expect("a file");
    std::fs::write(d.join("own/manifest-extra.yaml"), "y: {}\n").expect("a file");
    let t = roots.replace("HOME", &d.join("home").display().to_string());
    std::fs::write(d.join("own/config.yaml"), t).expect("a file");
    a.cfg.ludu = Some(d.join("own"));
    (d, a)
}
fn steam_game() -> Game {
    let mut g = game();
    g.place.runner = "steam".into();
    g.place.service = "steam".into();
    g.place.appid = "77".into();
    g
}

/// Ludusavi's settings may name no Steam folder: the saves that lie there were passed over without a word.
#[test]
fn a_steam_game_is_looked_for_in_steam_s_folders_too() {
    let roots = "language: de\nroots:\n  - store: lutris\n    path: HOME/.local/share/lutris\n    database: ~\n";
    let (d, mut a) = with_steam("steam", roots);
    let own = std::fs::read_to_string(d.join("own/config.yaml")).expect("settings");
    let lent = d.join("data/ludusavi");
    let with = format!("--config {} --no-manifest-update backup ", lent.display());
    a.back_up(&steam_game(), &|_| ()).expect("backed up");
    assert!(asked(&d).last().is_some_and(|l| l.starts_with(&with)));
    // the copy has what they have, and both of Steam's folders, each once
    let c = Ludu::read(&lent).expect("settings");
    let l: Vec<(String, String)> = c.roots().into_iter().map(|r| (r.store, r.path)).collect();
    let at = |p: &str| d.join(p).display().to_string();
    assert_eq!(
        l,
        [
            ("lutris".to_string(), at("home/.local/share/lutris")),
            ("steam".to_string(), at("home/.local/share/Steam")),
            ("steam".to_string(), at("drive/Games")),
        ]
    );
    let t = std::fs::read_to_string(lent.join("config.yaml")).expect("a file");
    assert!(t.contains("language: de"), "{t}");
    // the lists of games are the very ones Ludusavi has, and its own settings are untouched
    for n in ["manifest.yaml", "manifest-extra.yaml"] {
        assert_eq!(
            std::fs::read_link(lent.join(n)).expect("a link"),
            d.join("own").join(n)
        );
    }
    assert_eq!(
        std::fs::read_to_string(d.join("own/config.yaml")).ok(),
        Some(own)
    );
    // a second time over the same folder, for all games, before a backup is restored, and for a look
    a.all().expect("backed up");
    assert!(asked(&d).last().is_some_and(|l| l.starts_with(&with)));
    a.check(&steam_game()).expect("checked");
    assert!(asked(&d).last().is_some_and(|l| l.starts_with(&with)));
    std::fs::create_dir_all(d.join("data/saves")).expect("a folder");
    a.restore(&steam_game(), "backup-2", false)
        .expect("restored");
    let l = asked(&d);
    assert!(l[l.len() - 2].starts_with(&with), "{l:?}");
    // what is restored goes to where it was: no folder is looked in for that
    assert!(l[l.len() - 1].starts_with("--no-manifest-update restore"));
    // no other game has anything there
    a.back_up(&game(), &|_| ()).expect("backed up");
    let l = asked(&d);
    assert!(l[l.len() - 1].starts_with("--no-manifest-update backup"));
}

#[test]
fn settings_that_name_steam_s_folders_are_used_as_they_are() {
    // by the link Steam makes, and with the home folder written short
    let roots = "roots:\n  - store: steam\n    path: ~/.steam/steam\n  - store: steam\n    path: HOME/../drive/Games\n";
    let (d, mut a) = with_steam("knows", roots);
    let t = std::fs::read_to_string(d.join("own/config.yaml")).expect("settings");
    let t = t.replace("home/../", "");
    std::fs::write(d.join("own/config.yaml"), t).expect("a file");
    a.back_up(&steam_game(), &|_| ()).expect("backed up");
    let l = asked(&d);
    assert!(l[l.len() - 1].starts_with("--no-manifest-update backup"));
    assert!(!d.join("data/ludusavi").exists());
    // a program that was given a folder of settings is given the other one in its place, not a second one
    std::fs::write(d.join("own/config.yaml"), "roots: []\n").expect("a file");
    let own = d.join("own").into_os_string();
    a.cfg.program.first.extend(["--config".into(), own]);
    let p = a.looking(Some(&steam_game()));
    let n = p.first.iter().filter(|x| *x == "--config").count();
    assert_eq!(
        (n, p.first.last()),
        (1, Some(&d.join("data/ludusavi").into_os_string()))
    );
}

#[test]
fn many_titles_are_asked_for_at_once() {
    let script = r#"case "$*" in
*' api') cat >> "$(dirname "$0")/said"; echo '{"responses":[{"findTitle":{"titles":["Test Game A"]}},{"findTitle":{"titles":[]}},{"findTitle":{"titles":["One","Two"]}}]}';;
*'-- Test C') echo '{"games":{"One":{"score":0.4},"Two":{"score":0.9}}}';;
*find*) echo '{"errors":{"unknownGames":["x"]},"games":{}}'; exit 1;;
esac"#;
    let (d, mut a) = stand_in("names", script);
    let l: Vec<Game> = [
        ("1", "test-a", "Test A"),
        ("2", "", "Test B"),
        ("3", "", "Test C"),
    ]
    .iter()
    .map(|(k, s, n)| Game {
        hidden: false,
        key: k.to_string(),
        slug: s.to_string(),
        name: n.to_string(),
        place: Place {
            service: "steam".into(),
            appid: if *k == "1" { "77" } else { "" }.into(),
            ..Default::default()
        },
    })
    .collect();
    let t = a.names(&l).expect("titles");
    let t: Vec<(&str, &str)> = t.iter().map(|x| (x.0.as_str(), x.1.as_str())).collect();
    // of several the likelier one, as for a game that is asked about by itself
    assert_eq!(t, [("1", "Test Game A"), ("2", ""), ("3", "Two")]);
    let q: Value = serde_json::from_str(&std::fs::read_to_string(d.join("said")).expect("asked"))
        .expect("json");
    assert_eq!(
        q["requests"][0]["findTitle"],
        json!({"steamId": 77, "lutrisId": "test-a", "names": ["Test A"], "normalized": true})
    );
    assert_eq!(q["requests"][1]["findTitle"]["lutrisId"], Value::Null);
    // what is known is not asked again
    let n = asked(&d).len();
    a.names(&l).expect("titles");
    assert_eq!(asked(&d).len(), n);

    // one that has no such question is asked about each game
    let (d, mut a) = stand_in("names-old", GOOD);
    let t = a.names(&l[..2]).expect("titles");
    assert!(t.values().all(|t| t == "Test Game A"), "{t:?}");
    assert!(asked(&d).iter().any(|l| l.contains("--steam-id 77")));
}

#[test]
fn a_look_says_how_the_saves_stand_and_copies_nothing() {
    let (d, mut a) = stand_in(
        "check",
        r#"D=$(dirname "$0"); echo x > "$D/one.sav"; touch -d @5000 "$D/one.sav"; touch -d @7000 "$D/two.sav"
case "$*" in
*find*) echo '{"games":{"Test Game A":{"score":1.0}}}';;
*preview*) cat "$D/says" | sed "s#DIR#$D#g";;
esac"#,
    );
    let mut say = |t: &str| {
        std::fs::write(d.join("says"), t).expect("a file");
        a.check(&game()).expect("an answer")
    };
    let c = say(
        r#"{"overall":{"processedGames":1},"games":{"Test Game A":{"change":"Different","files":{"DIR/one.sav":{"change":"Same","bytes":10},"DIR/two.sav":{"change":"Different","bytes":5},"DIR/gone.sav":{"change":"Removed","bytes":99}},"registry":{"HKEY/x":{"change":"New"}}}}}"#,
    );
    let want = Check {
        title: "Test Game A".into(),
        change: Change::Other,
        files: 2,
        bytes: 15,
        other: 3,
        saved: 7000,
        folder: d.clone(),
    };
    assert_eq!(c, want);
    let c = say(
        r#"{"overall":{"processedGames":1},"games":{"Test Game A":{"change":"Same","files":{"DIR/one.sav":{"change":"Same","bytes":10}},"registry":{}}}}"#,
    );
    assert_eq!(
        (c.change, c.files, c.other, c.saved),
        (Change::Same, 1, 0, 5000)
    );
    let c = say(r#"{"overall":{"processedGames":0},"games":{}}"#);
    assert_eq!((c.change, c.files, c.saved), (Change::Nothing, 0, 0));
    let l = asked(&d);
    assert!(
        l.iter()
            .filter(|x| x.contains(" backup "))
            .all(|x| x.contains("--preview"))
    );
    // the folder of the backups is not made for a look
    assert!(!d.join("data/saves").exists());
}

#[test]
fn several_games_are_backed_up_one_after_the_other() {
    let script = r#"case "$*" in
*find*) for x; do :; done; printf '{"games":{"%s":{"score":1.0}}}' "$x";;
*'-- B') echo '{"overall":{"processedGames":1,"changedGames":{"new":0,"different":0,"same":1}},"games":{}}';;
*'-- C') echo '{"errors":{"someGamesFailed":true},"overall":{"processedGames":1}}'; exit 1;;
*) echo '{"overall":{"processedGames":1,"changedGames":{"new":1,"different":0,"same":0}},"games":{}}';;
esac"#;
    let (_, mut a) = stand_in("several", script);
    let l = |names: &[&str]| -> Vec<Game> {
        let g = |n: &&str| Game {
            key: n.to_string(),
            name: n.to_string(),
            ..Default::default()
        };
        names.iter().map(g).collect()
    };
    let steps = std::cell::RefCell::new(vec![]);
    let step = |s: Said| match s {
        Said::Step(i, of, n) => steps.borrow_mut().push(format!("{i} of {of} {n}")),
        Said::Checked(k, c) => steps
            .borrow_mut()
            .push(format!("{k} {:?}", c.map(|c| c.change))),
        s => panic!("{s:?}"),
    };
    assert_eq!(
        a.several(&l(&["A", "B", "D"]), &step),
        Ok("2 games backed up.".into())
    );
    // (this stand-in never says which files there are)
    let want = [
        "0 of 3 A",
        "A Ok(Nothing)",
        "1 of 3 B",
        "B Ok(Nothing)",
        "2 of 3 D",
        "D Ok(Nothing)",
    ];
    assert_eq!(*steps.borrow(), want);
    assert_eq!(
        a.several(&l(&["B"]), &|_| ()),
        Ok("Every save is as in its last backup.".into())
    );
    // the one that fails does not keep the others
    let e = a.several(&l(&["C", "A"]), &|_| ());
    assert_eq!(
        e,
        Err("1 game backed up. C was not: Some of the files could not be copied.".into())
    );
    // stopped after the first
    let stopped = a.stopped.clone();
    let t = a.several(&l(&["A", "B", "D"]), &|_| {
        stopped.store(1, Ordering::Relaxed)
    });
    assert_eq!(t, Ok("Stopped. 1 game backed up.".into()));
    // and the next one goes on from the start
    a.at = 2;
    assert!(
        a.several(&l(&["A", "D"]), &|_| ())
            .is_ok_and(|t| t == "2 games backed up.")
    );
}

/// Asked for while something else is done, and called off before its turn comes: nothing of it is begun, and the one after it is.
#[test]
fn several_games_that_wait_their_turn_can_be_called_off() {
    let script = r#"case "$*" in
*find*) for x; do :; done; printf '{"games":{"%s":{"score":1.0}}}' "$x";;
*) sleep 0.4; echo '{"overall":{"processedGames":1,"changedGames":{"new":1,"different":0,"same":0}},"games":{}}';;
esac"#;
    let (d, a) = stand_in("called-off", script);
    let (tx, rx) = channel();
    let s = Saves::new(a.cfg, move |x| {
        if let Said::Done(j, r) = x {
            let _ = tx.send((j.kind(), r));
        }
    });
    let one = |n: &str| Game {
        key: n.into(),
        name: n.into(),
        ..Default::default()
    };
    s.ask(Job::BackUp(one("A"), false));
    s.ask(Job::Several(vec![one("B"), one("C")]));
    s.stop();
    s.ask(Job::Several(vec![one("D")]));
    let next = || rx.recv_timeout(Duration::from_secs(20)).expect("an answer");
    assert_eq!(
        next(),
        ("back-up", Ok("The saves of A are backed up.".into()))
    );
    assert_eq!(
        next(),
        ("several", Ok("Stopped. Nothing was backed up.".into()))
    );
    assert_eq!(next(), ("several", Ok("1 game backed up.".into())));
    let l = asked(&d);
    let of = |n: &str| l.iter().filter(|x| x.ends_with(&format!("-- {n}"))).count();
    assert_eq!((of("B"), of("C")), (0, 0), "{l:?}");
    assert!(of("D") > 0, "{l:?}");
}

/// What is said ends up on the screen: a game the user hid is not named in any of it.
#[test]
fn a_hidden_game_is_not_named_in_what_is_said() {
    let script = r#"case "$*" in
*find*) for x; do :; done; case "$x" in *Unknown*) echo '{"games":{}}';; *) printf '{"games":{"%s":{"score":1.0}}}' "$x";; esac;;
*Broken*) echo '{"errors":{"someGamesFailed":true},"overall":{"processedGames":1}}'; exit 1;;
*backups*) echo '{"games":{"Secret":{"backupPath":"/b","backups":[{"name":"b1","when":"2026-12-01T22:18:15Z","os":"linux","locked":false}]}}}';;
*) echo '{"overall":{"processedGames":1,"changedGames":{"new":0,"different":1,"same":0}},"games":{}}';;
esac"#;
    let (_, mut a) = stand_in("quiet", script);
    let g = |n: &str, hidden: bool| Game {
        key: n.into(),
        name: n.into(),
        hidden,
        ..Default::default()
    };
    let said = std::cell::RefCell::new(vec![]);
    let hear = |s: Said| said.borrow_mut().push(s);
    let mut all = vec![
        a.back_up(&g("Secret", true), &hear),
        a.back_up(&g("Secret Unknown", true), &hear),
        a.restore(&g("Secret", true), "b1", false),
        a.several(&[g("Alpha", false), g("Secret Broken", true)], &hear),
        a.several(&[g("Secret Broken", true), g("Broken", false)], &hear),
    ];
    let want: Vec<Result<String, String>> = vec![
        Ok("The saves of a hidden game are backed up.".into()),
        Err("Ludusavi does not know a hidden game.".into()),
        Ok("The saves of a hidden game are restored.".into()),
        Err(
            "1 game backed up. A hidden game was not: Some of the files could not be copied."
                .into(),
        ),
        Err("No saves were found. 2 games were not, a hidden game among them.".into()),
    ];
    assert_eq!(all, want);
    let steps: Vec<String> = (said.borrow().iter())
        .filter_map(|s| match s {
            Said::Step(_, _, n) => Some(n.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(steps, ["Alpha", "a hidden game", "a hidden game", "Broken"]);
    // one that is not hidden is named
    all = vec![a.back_up(&g("Secret", false), &hear)];
    assert_eq!(all, [Ok("The saves of Secret are backed up.".into())]);
}

/// Ludusavi may restore from another folder than the one it backs up to. The backups that are shown are those of the second:
/// they are looked for there, put back from there and marked there.
#[test]
fn with_ludusavis_own_folder_it_is_the_one_backups_are_made_in() {
    let (d, mut a) = stand_in("own-folder", GOOD);
    let (ludu, there) = (d.join("ludu"), d.join("shelf"));
    for p in [&ludu, &there] {
        std::fs::create_dir_all(p).expect("a folder");
    }
    std::fs::write(ludu.join("manifest.yaml"), "").expect("a list");
    let c = format!(
        "backup:\n  path: {}\nrestore:\n  path: {}\n",
        there.display(),
        d.join("elsewhere").display()
    );
    std::fs::write(ludu.join("config.yaml"), c).expect("settings");
    std::fs::write(&a.cfg.settings, "on = true\nplace = \"ludusavi\"\n").expect("settings");
    a.cfg.ludu = Some(ludu);
    let s = Settings::read(&a.cfg.settings);
    assert_eq!(a.cfg.shelf(&s), Some(there.clone()));
    a.restore(&game(), "backup-2", false).expect("restored");
    a.mark("Test Game A", "backup-2", Some(true), None)
        .expect("marked");
    let l = asked(&d);
    let from = format!("--path {} -- Test Game A", there.display());
    for w in [" backups --api", " restore ", " backups edit "] {
        let x = l
            .iter()
            .find(|x| x.contains(w))
            .unwrap_or_else(|| panic!("no{w}in {l:?}"));
        assert!(x.ends_with(&from), "{x}");
    }
    // where it backs up to it knows by itself, and the cloud goes with that
    let v = a.making(&s);
    assert!(!v.iter().any(|x| x == "--path"), "{v:?}");
}

#[test]
fn a_backup_is_kept_for_good_and_written_on() {
    let script = "case \"$*\" in *nope*) echo 'Invalid backup ID.' >&2; exit 1;; esac";
    let (d, mut a) = stand_in("mark", script);
    assert!(a.mark("Game: A", "b1", Some(true), None).is_ok());
    assert!(
        a.mark("Game: A", "b1", None, Some("-- before the end"))
            .is_ok()
    );
    let at = format!("--path {}/data/saves -- Game: A", d.display());
    let edit = "--no-manifest-update backups edit --backup b1";
    assert_eq!(
        asked(&d),
        [
            format!("{edit} --lock {at}"),
            format!("{edit} --comment=-- before the end {at}")
        ]
    );
    assert_eq!(
        a.mark("Game: A", "nope", Some(false), None),
        Err("Invalid backup ID.".into())
    );
}

/// The copies made before a backup is restored are backups too: going back is one of them restored.
#[test]
fn a_restore_can_be_undone() {
    let (d, mut a) = stand_in("undo", GOOD);
    let safe = safety(&a.cfg.data);
    std::fs::create_dir_all(safe.join("Test Game A")).expect("a folder");
    let list = "name: Test Game A\nbackups:\n  - name: old\n    when: \"2026-12-02T01:00:00Z\"\n    files: {}\n";
    std::fs::write(safe.join("Test Game A/mapping.yaml"), list).expect("a list");
    assert!(a.restore(&game(), "not-there", true).is_err());
    a.restore(&game(), "old", true).expect("restored");
    let l = asked(&d);
    let (first, then) = (&l[l.len() - 2], &l[l.len() - 1]);
    // the saves of now are copied once more, and that copy does not push out the one that is wanted
    assert!(
        first.contains(" backup ") && first.contains("--full-limit 6"),
        "{first}"
    );
    let want = format!("--backup old --path {} -- Test Game A", safe.display());
    assert!(then.contains(" restore ") && then.contains(&want), "{then}");
}

#[test]
fn a_backup_says_how_the_saves_stand_now() {
    let script = r#"case "$*" in
*find*) echo '{"games":{"Test Game A":{"score":1.0}}}';;
*) echo '{"overall":{"processedGames":1,"changedGames":{"new":1,"different":0,"same":0}},"games":{"Test Game A":{"change":"New","files":{"/s/a/1.sav":{"change":"New","bytes":10},"/s/b/2.sav":{"change":"New","bytes":10}}}}}';;
esac"#;
    let (_, mut a) = stand_in("now", script);
    let heard = std::cell::RefCell::new(vec![]);
    a.back_up(&game(), &|s| heard.borrow_mut().push(s))
        .expect("backed up");
    let l = heard.into_inner();
    let [Said::Checked(k, Ok(c))] = l.as_slice() else {
        panic!("{l:?}")
    };
    // as in the backup that was just made
    assert_eq!(
        (k.as_str(), c.change, c.files, c.other),
        ("7", Change::Same, 2, 0)
    );
    assert_eq!(c.title, "Test Game A");
}

#[test]
fn the_folder_of_the_saves_is_the_one_with_most_of_them() {
    let all = [
        "/p/users/me/Saved Games/X/Auto-1/sav.dat",
        "/p/users/me/Saved Games/X/Auto-1/shot.png",
        "/p/users/me/Saved Games/X/Auto-2/sav.dat",
        "/p/users/me/Saved Games/X/Auto-2/shot.png",
        "/p/users/me/AppData/Local/X/settings.json",
    ];
    let mut l = all.to_vec();
    assert_eq!(most_in(l.clone()), Path::new("/p/users/me/Saved Games/X"));
    l.reverse();
    assert_eq!(most_in(l), Path::new("/p/users/me/Saved Games/X"));
    let one = vec![all[0]];
    assert_eq!(most_in(one), Path::new("/p/users/me/Saved Games/X/Auto-1"));
    // half here, half there: what they have in common
    let two = vec![all[0], all[4]];
    assert_eq!(most_in(two), Path::new("/p/users/me"));
    assert_eq!(most_in(vec![]), Path::new(""));
}

/// By hand, on a PC with Ludusavi, Steam and games: `LCO_REAL_SAVES="Some Game|1234;Other|5678"` (its name and Steam's number) and
/// `LCO_REAL_DIR`, a folder of its own with a copy of Ludusavi's settings in `ludu`. What these games keep in Steam's own folders is found,
/// with settings that do not name Steam, and these stay as they are. Nothing is copied.
#[test]
#[ignore = "needs Ludusavi, Steam and the games of a real PC"]
fn saves_in_steams_own_folders_are_really_found() {
    let d = PathBuf::from(std::env::var("LCO_REAL_DIR").expect("a folder"));
    let list = std::env::var("LCO_REAL_SAVES").expect("the games");
    let home = PathBuf::from(std::env::var("HOME").expect("HOME"));
    let ludu = d.join("ludu");
    let before = std::fs::read(ludu.join("config.yaml")).expect("a copy of Ludusavi's settings");
    let mut program =
        find_program(&std::env::var("PATH").unwrap_or_default(), &home).expect("Ludusavi");
    program
        .first
        .extend(["--config".into(), ludu.clone().into()]);
    let cfg = Cfg {
        program,
        settings: d.join("saves.toml"),
        data: d.join("data"),
        roots: Roots {
            configs: home.join(".local/share/lutris/games"),
            home,
        },
        ludu: Some(ludu.clone()),
    };
    let mut a = Asker {
        cfg,
        names: BTreeMap::new(),
        at: 1,
        stopped: Default::default(),
    };
    let mut none = vec![];
    for g in list.split(';') {
        let (name, id) = g.split_once('|').expect("a name and a number");
        let g = Game {
            hidden: false,
            key: id.into(),
            slug: String::new(),
            name: name.into(),
            place: Place {
                runner: "steam".into(),
                appid: id.into(),
                ..Default::default()
            },
        };
        let c = a.check(&g);
        println!("{name}: {c:?}");
        if !c.is_ok_and(|c| c.files > 0) {
            none.push(name);
        }
    }
    assert!(none.is_empty(), "no saves of {none:?}");
    assert_eq!(std::fs::read(ludu.join("config.yaml")).ok(), Some(before));
}
