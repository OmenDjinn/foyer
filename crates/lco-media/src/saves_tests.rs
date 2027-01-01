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
        alike: BTreeSet::new(),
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
        cloud: Some(true),
        ..Default::default()
    };
    assert_eq!(s.level_now(), Some(22));
    s.titles.insert("a-b".into(), "A & \"B\"".into());
    s.keep(&f).expect("kept");
    assert_eq!(Settings::read(&f), s);
    assert!(
        !std::fs::read_to_string(&f)
            .expect("a file")
            .contains("left-out")
    );
    // what is left out as a whole, and what of it is not
    s.out = ["wine".to_string(), "gog".to_string()].into();
    s.but = ["A & \"B\"".to_string()].into();
    s.keep(&f).expect("kept");
    assert_eq!(Settings::read(&f), s);
    // as many as Ludusavi's own settings may say: there they can have come from
    s.full = 200;
    s.keep(&f).expect("kept");
    assert_eq!(Settings::read(&f).full, 200);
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
    // its cloud too, when it is chosen here; and only where there is one: without, Ludusavi would call it a failure
    let s = Settings {
        cloud: Some(true),
        ..s
    };
    s.keep(&a.cfg.settings).expect("kept");
    let own = d.join("own");
    std::fs::create_dir_all(&own).expect("a folder");
    std::fs::write(own.join("manifest.yaml"), "{}").expect("a list");
    a.cfg.ludu = Some(own.clone());
    a.back_up(&g, &|_| ()).expect("backed up");
    assert_eq!(asked(&d).last().map(String::as_str), Some(want));
    let cloud = "cloud:\n  remote:\n    googleDrive:\n      id: x\n";
    std::fs::write(own.join("config.yaml"), cloud).expect("its settings");
    a.back_up(&g, &|_| ()).expect("backed up");
    let l = asked(&d);
    let l = l.last().expect("asked");
    assert!(
        l.contains(" --cloud-sync ") && l.ends_with(" -- Another"),
        "{l}"
    );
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
    assert!(a.after(&game(), &[], &|_| ()).is_err());
    // the name it has in the library, as an older Foyer wrote it
    own("Test A");
    assert!(a.after(&game(), &[], &|_| ()).is_err());
    assert!(!asked(&d).iter().any(|l| l.contains(" backup ")));
    // Ludusavi goes by the letter
    own("test game a");
    assert!(a.after(&game(), &[], &|_| ()).is_ok());
    assert!(a.back_up(&game(), &|_| ()).is_ok());
    // once its title is known, its name stands for another game
    own("Test A");
    let s = Settings {
        titles: [("test-a".to_string(), "Test Game A".to_string())].into(),
        ..Default::default()
    };
    s.keep(&a.cfg.settings).expect("kept");
    assert!(a.after(&game(), &[], &|_| ()).is_ok());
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

/// A game that was added to Steam by hand, as Lutris and Steam keep it: Lutris has only a long number of it, Steam its program,
/// which lies deep in the game's folder; and Ludusavi's list writes its name otherwise and knows the folder by it.
fn by_hand_world(name: &str, script: &str) -> (PathBuf, Asker, Game) {
    let roots = "roots: []\n";
    let (d, mut a) = with_steam(name, roots);
    let p = d.join("ludusavi");
    let t = std::fs::read_to_string(&p).expect("a script");
    let head = t.lines().take(2).collect::<Vec<_>>().join("\n");
    std::fs::write(&p, format!("{head}\n{script}\n")).expect("a script");
    std::fs::write(
        d.join("own/manifest.yaml"),
        "---\nMoon:\n  installDir:\n    Moon: {}\n\"Moon Riders: Zero! Hour\":\n  cloud:\n    steam: true\n  files:\n    <base>/Save:\n      tags:\n        - save\n  installDir:\n    \"MOON RIDERS Zero! Hour\": {}\nMoon Riders:\n  installDir: {}\n",
    )
    .expect("a file");
    std::fs::create_dir_all(d.join("games")).expect("a folder");
    let id = 0x8000_0007_u64;
    std::fs::write(
        d.join("games/moon-1.yml"),
        format!("game:\n  appid: '{}'\n", id << 32 | 0x0200_0000),
    )
    .expect("a file");
    std::fs::create_dir_all(d.join(format!("drive/Games/steamapps/compatdata/{id}/pfx")))
        .expect("a folder");
    let exe = d.join("store/Moon Riders ZERO Hour/Moon/Binaries/Win64/Moon.exe");
    std::fs::create_dir_all(exe.parent().expect("a folder")).expect("a folder");
    let user = d.join("home/.local/share/Steam/userdata/5/config");
    std::fs::create_dir_all(&user).expect("a folder");
    let program = exe.to_string_lossy().into_owned();
    let l = [
        b"\0shortcuts\0\x000\0\x02appid\0".as_slice(),
        &(id as u32).to_le_bytes(),
        b"\x01Exe\0\"",
        program.as_bytes(),
        b"\"\0\x08\x08\x08",
    ];
    std::fs::write(user.join("shortcuts.vdf"), l.concat()).expect("a file");
    a.cfg.settings = d.join("saves.toml");
    let g = Game {
        hidden: false,
        key: "9".into(),
        slug: "moon-riders-zero-hour".into(),
        name: "MOON RIDERS Zero Hour".into(),
        place: Place {
            runner: "steam".into(),
            config: "moon-1".into(),
            ..Default::default()
        },
    };
    (d, a, g)
}
/// Ludusavi knows this game only by its very title.
const MOON: &str = r#"case "$*" in
*"find --api -- Moon Riders: Zero! Hour") echo '{"games":{"Moon Riders: Zero! Hour":{"score":1.0}}}';;
*find*) echo '{"errors":{"unknownGames":["x"]},"games":{}}'; exit 1;;
*" api") cat > /dev/null; echo '{"responses":[{"findTitle":{"titles":[]}},{"findTitle":{"titles":["Test Game A"]}}]}';;
*"-- Moon Riders: Zero! Hour") echo '{"overall":{"processedGames":1,"changedGames":{"new":1,"different":0,"same":0}},"games":{"Moon Riders: Zero! Hour":{"decision":"Processed","change":"New","files":{"/s/1.sav":{"change":"New","bytes":10}}}}}';;
*backup*) echo '{"overall":{"processedGames":3,"changedGames":{"new":0,"different":1,"same":2}},"games":{}}';;
esac"#;

/// "Ludusavi does not know this game" was said of one that is in its list, and nothing of it was found when it was called by its
/// title: neither its Windows folder nor its own folder were told.
#[test]
fn a_game_that_was_added_to_steam_by_hand_is_found() {
    let (d, mut a, g) = by_hand_world("by-hand", MOON);
    assert_eq!(
        a.back_up(&g, &|_| ()).as_deref(),
        Ok("The saves of MOON RIDERS Zero Hour are backed up.")
    );
    let l = asked(&d);
    let lent = d.join("data/ludusavi");
    let last = l.last().expect("asked");
    let want = format!("--config {} --no-manifest-update backup ", lent.display());
    assert!(last.starts_with(&want), "{last}");
    let want = format!(
        "--wine-prefix {} -- Moon Riders: Zero! Hour",
        d.join("home")
            .join("../drive/Games/steamapps/compatdata/2147483655/pfx")
            .canonicalize()
            .expect("a folder")
            .display()
    );
    assert!(last.ends_with(&want), "{last}\n{want}");
    // the folder that holds the game's own is one to look in
    let c = Ludu::read(&lent).expect("settings");
    let l = c.roots().into_iter().filter(|r| r.store == "other");
    let l: Vec<PathBuf> = l.map(|r| r.path.into()).collect();
    assert_eq!(
        l,
        [std::fs::canonicalize(d.join("store")).expect("a folder")]
    );
    // and what the game's own is really called there: Ludusavi takes one that is called nearly so
    let t = std::fs::read_to_string(lent.join("config.yaml")).expect("a file");
    let v = serde_yaml::from_str::<serde_yaml::Value>(&t).expect("settings");
    let own = &v["customGames"][0];
    assert_eq!(own["name"].as_str(), Some("Moon Riders: Zero! Hour"));
    assert_eq!(own["installDir"][0].as_str(), Some("Moon Riders ZERO Hour"));

    // the same when many games are asked about at once
    a.names.clear();
    let two = [g.clone(), game()];
    let t = a.names(&two).expect("titles");
    assert_eq!(t["9"], "Moon Riders: Zero! Hour");
    assert_eq!(t["7"], "Test Game A");
}

/// Ludusavi goes by the names its list has and by the title. A folder that is called like the game in the library is told to it by its
/// very name: else it could take the one of another game beside it, or none.
#[test]
fn the_folder_of_a_game_is_told_by_its_very_name() {
    let (d, a, mut g) = by_hand_world("very-name", MOON);
    let title = "Moon Riders 2";
    let about = Entry {
        folders: vec!["MoonRiders2".into()],
        inside: true,
        clouds: vec![],
    };
    let store = d.join("store").canonicalize().expect("a folder");
    let told = |g: &Game, folder: &str, roots: &str| -> (usize, Vec<String>) {
        std::fs::write(d.join("own/config.yaml"), roots).expect("a file");
        let c = a.own().expect("settings");
        let exe = store.join(folder).join("bin/Moon.exe");
        std::fs::create_dir_all(exe.parent().expect("a folder")).expect("a folder");
        let m = a.above(&c, g, title, &exe, &about);
        assert!(m.roots.iter().all(|r| Path::new(&r.path) == store));
        assert!(m.folders.iter().all(|f| f.0 == title));
        (m.roots.len(), m.folders.into_iter().map(|f| f.1).collect())
    };
    g.name = "Moon Riders 2 Deluxe".into();
    g.slug = "moon-riders-2-deluxe".into();
    let (none, by_name) = ("roots: []\n", |l: &[&str]| -> Vec<String> {
        l.iter().map(|n| n.to_string()).collect()
    });
    let own = format!("roots:\n- store: other\n  path: {}\n", store.display());
    // it has these names itself
    for n in ["Moon Riders 2", "MoonRiders2"] {
        assert_eq!(told(&g, n, none), (1, vec![]), "{n}");
        assert_eq!(told(&g, n, &own), (0, vec![]), "{n}");
    }
    // nearly so: it would find it, where the settings name the place
    assert_eq!(
        told(&g, "MOON Riders-2", none),
        (1, by_name(&["MOON Riders-2"]))
    );
    assert_eq!(told(&g, "MOON Riders-2", &own), (0, vec![]));
    assert_eq!(told(&g, "Moon__Riders - 2", &own), (0, vec![]));
    // with a sign more it would not, and could take that of the first part beside it
    for n in ["Moon.Riders 2", "Moon Riders 2!", "Moon Riders '2"] {
        assert_eq!(told(&g, n, &own), (0, by_name(&[n])), "{n}");
    }
    // only the library calls it so
    let deluxe = by_name(&["Moon Riders 2 Deluxe"]);
    assert_eq!(told(&g, "Moon Riders 2 Deluxe", none), (1, deluxe.clone()));
    assert_eq!(told(&g, "Moon Riders 2 Deluxe", &own), (0, deluxe));
    // the folder of something else
    assert_eq!(told(&g, "Moon Riders", none), (0, vec![]));
}

/// Ludusavi's own search for all games finds nothing of it: it is asked for by its name after that, and counted with the others.
#[test]
fn all_games_are_also_those_ludusavi_does_not_find_by_itself() {
    let (d, mut a, g) = by_hand_world("all", MOON);
    let l = [g, game()];
    let one = |l: &[String]| -> usize {
        let l = l.iter().filter(|x| x.contains(" backup "));
        l.filter(|x| x.contains(" -- ")).count()
    };
    let lent = d.join("data/ludusavi");
    let own = std::fs::read(d.join("own/config.yaml")).expect("settings");
    // where Ludusavi sees a part of its saves, its own search would make a backup of that part each time
    let script = std::fs::read_to_string(d.join("ludusavi")).expect("a script");
    let copy = format!(
        "*' -- '*) ;; *backup*) cp '{0}/config.yaml' '{0}/all.yaml';; esac",
        lent.display()
    );
    let script = script.replacen("case ", &format!("case \"$*\" in {copy}\ncase "), 1);
    std::fs::write(d.join("ludusavi"), script).expect("a script");
    assert_eq!(
        a.all(&l, &|_| ()).as_deref(),
        Ok("The saves of 4 games are backed up, 2 of them new or changed.")
    );
    assert_eq!(one(&asked(&d)), 1);
    let read = |n: &str| std::fs::read_to_string(lent.join(n)).expect("settings");
    let title = "Moon Riders: Zero! Hour";
    let out = serde_yaml::from_str::<serde_yaml::Value>(&read("all.yaml")).expect("settings");
    assert_eq!(out["backup"]["ignoredGames"][0].as_str(), Some(title));
    // asked for by its name it is not left out, and the settings themselves are untouched
    let one_by_one = Ludu::read(&lent).expect("settings").ignored_games();
    assert!(!one_by_one.iter().any(|t| t == title), "{one_by_one:?}");
    assert_eq!(std::fs::read(d.join("own/config.yaml")).ok(), Some(own));
    // called off before the turn of that one comes: it is said that these are not all
    let stopped = a.stopped.clone();
    let stop = |l: &[Game], a: &mut Asker| {
        stopped.store(1, Ordering::Relaxed);
        let t = a.all(l, &|_| ());
        stopped.store(0, Ordering::Relaxed);
        t
    };
    assert_eq!(
        stop(&l, &mut a).as_deref(),
        Ok("Stopped. The saves of 3 games are backed up, one of them new or changed.")
    );
    assert_eq!(one(&asked(&d)), 1);
    // Steam's cloud has nothing of a game that Steam only starts: Ludusavi would leave it to that all the same
    let cloud = "backup:\n  filter:\n    cloud: {exclude: true, steam: true}\n";
    std::fs::write(d.join("own/config.yaml"), cloud).expect("a file");
    assert!(a.all(&l, &|_| ()).is_ok_and(|t| t.contains("4 games")));
    assert_eq!(one(&asked(&d)), 2);
    // nothing is asked for that the user left out, by its name, with its platform or to the cloud of its store
    let named = "backup:\n  ignoredGames: ['Moon Riders: Zero! Hour']\n";
    let mut shop = l.clone();
    shop[0].place.appid = "620".into();
    let by_hand = Settings {
        out: [crate::save_rule::BY_HAND.to_string()].into(),
        ..Default::default()
    };
    let usual = Settings::default();
    for (own, set, l) in [
        (named, &usual, &l),
        ("roots: []\n", &by_hand, &l),
        (cloud, &usual, &shop),
    ] {
        std::fs::write(d.join("own/config.yaml"), own).expect("a file");
        set.keep(&a.cfg.settings).expect("kept");
        assert_eq!(
            a.all(l, &|_| ()).as_deref(),
            Ok("The saves of 3 games are backed up, one of them new or changed.")
        );
        assert_eq!(one(&asked(&d)), 2, "{own}");
    }
}

/// The list Ludusavi gets for its search of all games: what it is to leave out.
fn left_of_all(d: &Path, a: &mut Asker, l: &[Game]) -> Vec<String> {
    a.all(l, &|_| ()).expect("backed up");
    let c = Ludu::read(&d.join("data/ludusavi")).expect("settings");
    let mut l = c.ignored_games();
    l.sort();
    l
}

/// "Leave out all games from Steam": those of the library, and with a Ludusavi that knows nothing of it also those Steam alone has.
#[test]
fn whole_platforms_are_left_out() {
    let script = r#"case "$*" in
*" api") cat > /dev/null; echo '{"responses":[{"findTitle":{"titles":["Sun"]}},{"findTitle":{"titles":["Moon"]}},{"findTitle":{"titles":["Moon"]}},{"findTitle":{"titles":["Star"]}}]}';;
*backup*) echo '{"overall":{"processedGames":1,"changedGames":{"new":1,"different":0,"same":0}},"games":{}}';;
esac"#;
    let (d, mut a) = with_steam("platforms", "roots: []\n");
    std::fs::write(
        d.join("ludusavi"),
        format!(
            "#!/bin/sh\necho \"$*\" >> {}/asked\n{script}\n",
            d.display()
        ),
    )
    .expect("a script");
    let game = |key: &str, name: &str, runner: &str, service: &str, appid: &str| Game {
        key: key.into(),
        slug: name.to_lowercase(),
        name: name.into(),
        place: Place {
            key: key.into(),
            runner: runner.into(),
            service: service.into(),
            appid: appid.into(),
            ..Default::default()
        },
        ..Default::default()
    };
    let l = [
        game("1", "Sun", "steam", "steam", "10"),
        // the same game twice
        game("2", "Moon", "steam", "steam", "20"),
        game("3", "Moon", "wine", "gog", "x"),
        game("4", "Star", "wine", "", ""),
    ];
    // Steam has two that the library does not have, one of them long gone; and one that was added by hand
    let list = "Sun:\n  steam:\n    id: 10\nMoon:\n  steam:\n    id: 20\nComet:\n  steam:\n    id: 30\nGone:\n  steam:\n    id: 40\nNever:\n  steam:\n    id: 50\nOwn:\n  steam:\n    id: 2147483655\n";
    std::fs::write(d.join("own/manifest.yaml"), list).expect("a file");
    let apps = d.join("drive/Games/steamapps");
    std::fs::create_dir_all(apps.join("compatdata/40/pfx")).expect("a folder");
    std::fs::create_dir_all(apps.join("compatdata/2147483655/pfx")).expect("a folder");
    for n in [10, 20, 30] {
        std::fs::write(apps.join(format!("appmanifest_{n}.acf")), "").expect("a file");
    }
    let mut set = Settings::default();
    set.keep(&a.cfg.settings).expect("kept");
    assert_eq!(left_of_all(&d, &mut a, &l), [""; 0]);

    set.out.insert("steam".into());
    set.keep(&a.cfg.settings).expect("kept");
    assert_eq!(left_of_all(&d, &mut a, &l), ["Comet", "Gone", "Sun"]);
    // some of them are backed up all the same
    set.but = ["Sun".to_string(), "Comet".to_string()].into();
    set.keep(&a.cfg.settings).expect("kept");
    assert_eq!(left_of_all(&d, &mut a, &l), ["Gone"]);
    // both copies of the one that is there twice
    set.but.clear();
    set.out.extend(["gog".to_string(), "wine".to_string()]);
    set.keep(&a.cfg.settings).expect("kept");
    let all = ["Comet", "Gone", "Moon", "Star", "Sun"];
    assert_eq!(left_of_all(&d, &mut a, &l), all);
    let backed_up = |a: &mut Asker, g: &Game| a.after(g, &l, &|_| ()).is_ok();
    assert!(!backed_up(&mut a, &l[1]) && !backed_up(&mut a, &l[2]));
    assert!(a.back_up(&l[1], &|_| ()).is_ok(), "asked for by its name");
    // one of the two stays: then it does not matter which of them was played
    set.out.remove("gog");
    set.keep(&a.cfg.settings).expect("kept");
    assert_eq!(
        left_of_all(&d, &mut a, &l),
        ["Comet", "Gone", "Star", "Sun"]
    );
    assert!(backed_up(&mut a, &l[1]) && backed_up(&mut a, &l[2]));
    assert!(!backed_up(&mut a, &l[0]) && !backed_up(&mut a, &l[3]));
    // the other one is not in the library any more
    let e = a.after(&l[1], &l[..2], &|_| ()).expect_err("left out");
    assert_eq!(e, "Moon is left out of the backups with its platform.");

    // ours has the stores in its own settings, and knows by itself what Steam has
    let ours = d.join("ludusavi-smartsync");
    std::fs::copy(d.join("ludusavi"), &ours).expect("a copy");
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&ours, std::fs::Permissions::from_mode(0o755)).expect("a program");
    a.cfg.program = Program {
        path: ours,
        first: vec![],
    };
    Settings::default().keep(&a.cfg.settings).expect("kept");
    let own = "backup:\n  filter:\n    stores: {exclude: [steam], exceptions: [Moon]}\n";
    std::fs::write(d.join("own/config.yaml"), own).expect("a file");
    assert_eq!(left_of_all(&d, &mut a, &l), ["Sun"]);
    // It goes on with its own rule in the settings it is lent. An old copy that Steam left behind is all it may see of a game that runs with
    // Wine now: what the library says of it counts.
    let lent = Ludu::read(&d.join("data/ludusavi")).expect("settings");
    let want = |l: &[&str]| l.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    assert_eq!(
        lent.stores_out(),
        (want(&["steam"]), want(&["Moon", "Star"]))
    );
    let own = std::fs::read_to_string(d.join("own/config.yaml")).expect("a file");
    assert!(!own.contains("Star"), "{own}");
    assert!(!backed_up(&mut a, &l[0]) && backed_up(&mut a, &l[1]));
    // Its window was open when a store should have gone over to them: that stands in the console's settings still, and Ludusavi hears of it
    // all the same, as it finds games that are not in the library.
    let mut set = Settings::default();
    set.out = ["egs".to_string(), "steam".to_string(), "wine".to_string()].into();
    set.keep(&a.cfg.settings).expect("kept");
    assert_eq!(left_of_all(&d, &mut a, &l), ["Star", "Sun"]);
    let lent = Ludu::read(&d.join("data/ludusavi")).expect("settings");
    assert_eq!(
        lent.stores_out(),
        (want(&["epic", "steam"]), want(&["Moon"]))
    );
    std::fs::write(d.join("own/config.yaml"), "roots: []\n").expect("a file");
    a.all(&l, &|_| ()).expect("backed up");
    let lent = Ludu::read(&d.join("data/ludusavi")).expect("settings");
    assert_eq!(lent.stores_out().0, want(&["epic", "steam"]));
    Settings::default().keep(&a.cfg.settings).expect("kept");
    // and it wants no copy where there is nothing to say
    std::fs::remove_dir_all(d.join("data/ludusavi")).expect("removed");
    std::fs::write(
        d.join("own/config.yaml"),
        format!(
            "roots:\n  - {{store: steam, path: {0}/drive/Games}}\n  - {{store: steam, path: {0}/home/.local/share/Steam}}\n",
            d.display()
        ),
    )
    .expect("a file");
    a.all(&l, &|_| ()).expect("backed up");
    assert!(!d.join("data/ludusavi").exists());
}

/// "Leave them to the store" said this of the games after which nobody asked: they were backed up all the same.
#[test]
fn saves_a_store_keeps_are_left_to_it_when_the_user_says_so() {
    let (d, mut a) = with_own(
        "to-the-store",
        GOOD,
        "  filter:\n    cloud: {exclude: true, steam: true}",
    );
    let list = "Test Game A:\n  cloud:\n    steam: true\n";
    std::fs::write(d.join("own/manifest.yaml"), list).expect("a file");
    let from = |runner: &str, appid: &str| {
        let mut g = game();
        g.place.runner = runner.into();
        g.place.appid = appid.into();
        g
    };
    let shop = from("steam", "77");
    let e = a.after(&shop, &[], &|_| ()).expect_err("left to Steam");
    assert_eq!(
        e,
        "Test A is left out of the backups: its store keeps its saves."
    );
    // a copy from elsewhere is not in that cloud, and neither is what Steam only starts
    assert!(a.after(&from("wine", ""), &[], &|_| ()).is_ok());
    assert!(a.after(&from("steam", "2147483655"), &[], &|_| ()).is_ok());
    // one that has a backup already goes on having them, as with Ludusavi itself
    let b = d.join("data/saves/Test Game A");
    std::fs::create_dir_all(&b).expect("a folder");
    std::fs::write(
        b.join("mapping.yaml"),
        "name: Test Game A\ndrives: {}\nbackups:\n  - name: '.'\n    when: 2026-12-01T22:18:15.5Z\n    files: {}\n    registry: {hash: ~}\n    children: []\n",
    )
    .expect("a file");
    assert!(a.after(&shop, &[], &|_| ()).is_ok());
}

/// The settings of Ludusavi know the library of the system's Lutris at most. A game that only Foyer's own one has is found too.
#[test]
fn a_game_of_our_own_library_is_looked_for_there() {
    let roots = "roots:\n  - store: lutris\n    path: HOME/.local/share/lutris\n";
    let (d, mut a) = with_steam("own-lutris", roots);
    let own = d
        .join("home/.local/share")
        .join(lco_base::parts::OWN_LUTRIS);
    std::fs::create_dir_all(own.join("games")).expect("a folder");
    let lutris = |d: &Path| {
        let c = Ludu::read(&d.join("data/ludusavi")).expect("settings");
        let l = c.roots().into_iter().filter(|r| r.store == "lutris");
        l.map(|r| r.path).collect::<Vec<_>>()
    };
    let theirs = d.join("home/.local/share/lutris").display().to_string();
    a.cfg.roots.configs = own.join("games");
    // a library that is not there yet is none
    a.all(&[], &|_| ()).expect("backed up");
    assert_eq!(lutris(&d), [theirs.clone()]);
    std::fs::write(own.join("pga.db"), "").expect("a library");
    let both = [theirs, own.display().to_string()];
    a.all(&[], &|_| ()).expect("backed up");
    assert_eq!(lutris(&d), both);
    std::fs::remove_dir_all(d.join("data/ludusavi")).expect("gone");
    a.back_up(&game(), &|_| ()).expect("backed up");
    assert_eq!(lutris(&d), both);
    // the library that is the system's as well is in those settings, or the user took it out of them
    a.cfg.roots.configs = d.join("home/.local/share/lutris/games");
    a.all(&[], &|_| ()).expect("backed up");
    assert_eq!(lutris(&d).len(), 1);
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
    a.all(&[], &|_| ()).expect("backed up");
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
    let p = a.looking(&steam_game(), "Test Game A");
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
        ..Default::default()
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

/// Ludusavi's own settings in a folder of the stand-in's, with this under `backup:`. DIR stands for that folder's parent.
fn with_own(name: &str, script: &str, backup: &str) -> (PathBuf, Asker) {
    let (d, mut a) = stand_in(name, script);
    std::fs::create_dir_all(d.join("own")).expect("a folder");
    std::fs::write(d.join("own/manifest.yaml"), "").expect("a file");
    let t = backup.replace("DIR", &d.display().to_string());
    std::fs::write(
        d.join("own/config.yaml"),
        format!("roots: []\nbackup:\n{t}\n"),
    )
    .expect("a file");
    a.cfg.ludu = Some(d.join("own"));
    (d, a)
}
/// A game with one save in its Windows folder; Ludusavi finds it only with settings that leave nothing out.
const LEFT: &str = r#"D=$(dirname "$0"); case "$*" in
*find*) echo '{"games":{"Test Game A":{"score":1.0}}}';;
*ludusavi-whole*) echo '{"overall":{"processedGames":1,"changedGames":{"new":1,"different":0,"same":0}},"games":{"Test Game A":{"change":"New","files":{"DIR/pfx/one/drive_c/saves/1.sav":{"change":"New","bytes":10}}}}}' | sed "s#DIR#$D#g";;
*) echo '{"overall":{"processedGames":0},"games":{}}';;
esac"#;

#[test]
fn saves_in_a_folder_that_is_left_out_are_told_from_no_saves() {
    let (d, mut a) = with_own(
        "folder",
        LEFT,
        "  filter:\n    ignoredPaths: [/else/where, DIR/pfx/one]",
    );
    let own = std::fs::read(d.join("own/config.yaml")).expect("settings");
    let c = a.check(&game()).expect("an answer");
    assert_eq!((c.change, c.files, c.unticked), (Change::Nothing, 0, false));
    assert!(c.left_out());
    // the folder is told as the user wrote it
    assert_eq!(c.left, d.join("pfx/one"));
    // the second question copies nothing either, and has settings of its own that leave no folder out
    let l = asked(&d);
    let whole = d.join("data/ludusavi-whole");
    let want = format!(
        "--config {} --no-manifest-update backup --preview --api --no-cloud-sync -- Test Game A",
        whole.display()
    );
    assert_eq!(l.last(), Some(&want));
    assert!(!l[l.len() - 2].contains("--config"), "{l:?}");
    assert!(
        Ludu::read(&whole)
            .expect("settings")
            .ignored_paths()
            .is_empty()
    );
    assert_eq!(std::fs::read(d.join("own/config.yaml")).ok(), Some(own));

    // nothing is backed up, and that is said, asked for or after the game
    let heard = std::cell::RefCell::new(vec![]);
    let say = |s| heard.borrow_mut().push(s);
    let want = Err("The saves of Test A are left out of the backups.".to_string());
    assert_eq!(a.back_up(&game(), &say), want);
    assert_eq!(a.after(&game(), &[], &say), want);
    let l = heard.into_inner();
    assert_eq!(l.len(), 2);
    assert!(
        l.iter()
            .all(|s| matches!(s, Said::Checked(_, Ok(c)) if c.left_out()))
    );
    let nothing = Err("No saves were found.".to_string());
    assert_eq!(a.several(&[game()], &|_| ()), nothing);

    // a pattern is left to Ludusavi: then it is said where the saves are
    let t = format!(
        "backup:\n  filter:\n    ignoredPaths: ['{}/pfx/*']\n",
        d.display()
    );
    std::fs::write(d.join("own/config.yaml"), t).expect("a file");
    let c = a.check(&game()).expect("an answer");
    assert_eq!(c.left, d.join("pfx/one/drive_c/saves"));
}

/// The second question can take a minute: Ludusavi reads every save it finds. Where the whole Windows folder of a game is left
/// out, it is not asked.
#[test]
fn a_game_whose_windows_folder_is_left_out_is_not_looked_for_twice() {
    let (d, mut a) = with_own(
        "folder-all",
        LEFT,
        "  filter:\n    ignoredPaths: [/else/where, '**/x', DIR/pfx]",
    );
    std::fs::create_dir_all(d.join("pfx/one/drive_c")).expect("a folder");
    std::fs::create_dir_all(d.join("games")).expect("a folder");
    let t = format!("game:\n  prefix: {}\n", d.join("pfx/one").display());
    std::fs::write(d.join("games/one.yml"), t).expect("a file");
    a.cfg.roots.configs = d.join("games");
    let mut g = game();
    g.place.runner = "wine".into();
    g.place.config = "one".into();
    let c = a.check(&g).expect("an answer");
    assert_eq!(c.left, d.join("pfx"));
    let l = asked(&d);
    assert_eq!(
        l.iter().filter(|l| l.contains(" backup ")).count(),
        1,
        "{l:?}"
    );
}

#[test]
fn a_game_without_saves_has_none_whatever_is_left_out() {
    let none = LEFT.replace("*ludusavi-whole*", "*never*");
    let (d, mut a) = with_own(
        "folder-none",
        &none,
        "  filter:\n    ignoredPaths: [DIR/pfx/one]",
    );
    let c = a.check(&game()).expect("an answer");
    assert!(c.change == Change::Nothing && !c.left_out(), "{c:?}");
    let want = Err("No saves of Test A were found.".to_string());
    assert_eq!(a.back_up(&game(), &|_| ()), want);
    assert_eq!(a.after(&game(), &[], &|_| ()), want);
    let want = Err("No saves were found.".to_string());
    assert_eq!(a.several(&[game()], &|_| ()), want);
    assert_eq!(a.all(&[], &|_| ()), want);
    // nothing is left out by its place: there is no second question
    let t = "backup:\n  ignoredGames: [Test Game B]\n  filter:\n    ignoredPaths: []\n";
    std::fs::write(d.join("own/config.yaml"), t).expect("a file");
    let before = asked(&d).len();
    a.check(&game()).expect("an answer");
    assert_eq!(asked(&d).len(), before + 1);
}

/// In Ludusavi's own window a file of a game can be unticked: it is named then, and passed over.
#[test]
fn files_that_were_unticked_are_no_saves_to_be_backed_up() {
    let file = |change: &str, off: bool| json!({"change": change, "bytes": 10, "ignored": off});
    let say = |files: Value| {
        let g = json!({"decision": "Processed", "change": "Same", "files": files, "registry": {}});
        let v = json!({"overall": {"processedGames": 1}, "games": {"T": g}});
        checked(&v, "T").expect("an answer")
    };
    let c = say(json!({"/s/a": file("New", true), "/s/b": file("New", true)}));
    assert_eq!((c.change, c.files, c.other), (Change::Nothing, 0, 0));
    assert!(c.unticked && c.left_out());
    // one of them is still taken
    let c = say(json!({"/s/a": file("New", true), "/s/b": file("Same", false)}));
    assert_eq!((c.change, c.files, c.other), (Change::Same, 1, 0));
    assert!(!c.left_out());
    // Of what is in the last backup it says "Removed" when it is gone, and also when it was unticked since: the latter is still there.
    let c = say(json!({"/s/a": file("Removed", true)}));
    assert!(!c.left_out());
    let there = std::env::temp_dir().join(format!("lco-unticked-{}", std::process::id()));
    std::fs::write(&there, "a save").expect("a file");
    let mut l = serde_json::Map::new();
    l.insert("/s/a".into(), file("Removed", true));
    l.insert(there.to_string_lossy().into(), file("Removed", true));
    let c = say(l.into());
    assert_eq!((c.change, c.files, c.other), (Change::Nothing, 0, 0));
    assert!(c.unticked && c.left_out());
    let _ = std::fs::remove_file(&there);
}

/// A restore writes over what is left out of the backups like over everything else: that is copied first, too.
#[test]
fn what_is_left_out_is_copied_before_a_restore_all_the_same() {
    for (i, (out, all)) in [
        ("  filter:\n    ignoredPaths: [DIR/pfx]", true),
        (
            "  toggledPaths:\n    Test Game A:\n      DIR/a.sav: false",
            true,
        ),
        ("  ignoredGames: [Test Game A]", false),
    ]
    .into_iter()
    .enumerate()
    {
        let (d, mut a) = with_own(&format!("before-{i}"), GOOD, out);
        std::fs::create_dir_all(d.join("data/saves")).expect("a folder");
        a.restore(&game(), "backup-2", false).expect("restored");
        let l = asked(&d);
        let (safe, back) = (&l[l.len() - 2], &l[l.len() - 1]);
        assert!(safe.contains("saves-before-restore"), "{safe}");
        assert_eq!(safe.contains("ludusavi-whole"), all, "{safe}");
        assert!(!back.contains("--config"), "{back}");
        if all {
            let c = Ludu::read(&d.join("data/ludusavi-whole")).expect("settings");
            assert_eq!(c.places_out(), "");
        }
    }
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
    s.ask(Job::BackUp(one("A")));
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
        ("several", Err("Stopped. Nothing was backed up.".into()))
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
    let mut l: Vec<(&str, u64)> = all.iter().map(|p| (*p, 9)).collect();
    assert_eq!(most_in(l.clone()), Path::new("/p/users/me/Saved Games/X"));
    // (one large file elsewhere does not change that)
    l[4].1 = 9000;
    l.reverse();
    assert_eq!(most_in(l), Path::new("/p/users/me/Saved Games/X"));
    let one = vec![(all[0], 0)];
    assert_eq!(most_in(one), Path::new("/p/users/me/Saved Games/X/Auto-1"));
    // half here, half there: what they have in common
    let two = vec![(all[0], 1), (all[4], 9)];
    assert_eq!(most_in(two), Path::new("/p/users/me"));
    assert_eq!(most_in(vec![]), Path::new(""));
    // on two drives they have nothing in common: then it is where the most is
    let l = [
        ("/home/me/pfx/X/Config/a.ini", 3),
        ("/home/me/pfx/X/Config/b.ini", 1),
        ("/mnt/games/X/Save/1/main", 140),
        ("/mnt/games/X/Save/1/system", 5),
    ];
    assert_eq!(most_in(l.to_vec()), Path::new("/mnt/games/X/Save/1"));
    let l = l.map(|x| (x.0, 0));
    assert_eq!(most_in(l.to_vec()), Path::new("/"));
}

/// What is in the cloud is only made the same when it was the same before, and only in the folder of the game.
#[test]
fn a_deleted_backup_goes_from_the_cloud_when_nothing_else_is_there() {
    // `$D/cloud` is what the cloud answers, one line for each time it is asked. (Ludusavi tells it where errors are told.)
    let script = r#"D=$(dirname "$0"); case "$*" in
*cloud*) { echo "a word before"; head -n 1 "$D/cloud"; } >&2; sed -i 1d "$D/cloud"; [ -s "$D/cloud" ] || exit 1;;
esac"#;
    let (same, end) = (r#"{"games":{}}"#, "no answer");
    let list = r#"{"games":{},"cloud":{"Game_ A/mapping.yaml":{"change":"Different"}}}"#;
    let elsewhere = r#"{"games":{},"cloud":{"Other/mapping.yaml":{"change":"Removed"}}}"#;
    let at = |t: &str| seconds(t).expect("a time");
    let both = [
        ("backup-1".to_string(), at("2026-12-01T01:00:00Z")),
        ("backup-2".to_string(), at("2026-12-02T01:00:00Z")),
    ];
    let try_in = |name: &str,
                  folder: &str,
                  ids: &[Which],
                  answers: &[&str],
                  cloud: bool,
                  safe: bool| {
        let (d, mut a) = stand_in(name, script);
        let ludu = d.join("ludu");
        let shelf = match safe {
            true => safety(&a.cfg.data),
            false => d.join("shelf"),
        };
        let own = shelf.join(folder);
        for p in [&ludu, &own.join("backup-1"), &own.join("backup-2")] {
            std::fs::create_dir_all(p).expect("a folder");
        }
        let l = "name: 'Game: A'\ndrives: {}\nbackups:\n- name: backup-1\n  when: '2026-12-01T01:00:00Z'\n  files: {}\n- name: backup-2\n  when: '2026-12-02T01:00:00Z'\n  files: {}\n";
        std::fs::write(own.join("mapping.yaml"), l).expect("a list");
        let c = format!(
            "backup:\n  path: {}\ncloud:\n  remote:\n    Custom:\n      id: x\n",
            d.join("shelf").display()
        );
        std::fs::write(ludu.join("config.yaml"), c).expect("settings");
        let s = format!("on = true\nplace = \"ludusavi\"\ncloud = {cloud}\n");
        std::fs::write(&a.cfg.settings, s).expect("settings");
        std::fs::write(d.join("cloud"), answers.join("\n") + "\n").expect("answers");
        a.cfg.ludu = Some(ludu);
        let t = a.delete(&game(), "Game: A", ids, safe).expect("deleted");
        let l = asked(&d).into_iter();
        let l = l.filter(|x| x.contains(" cloud "));
        let how = |x: String| if x.contains("--force") { "up" } else { "look" };
        let l: Vec<&str> = l.map(how).collect();
        for (id, _) in &both {
            let gone = ids.iter().any(|i| i.0 == *id);
            assert_eq!(own.join(id).exists(), !gone, "{name}: {id}");
        }
        assert_eq!(own.exists(), ids.len() < 2, "{name}");
        // it can go only once
        assert!(a.delete(&game(), "Game: A", ids, safe).is_err());
        (t, l.join(" "))
    };
    let try_it = |name: &str, answers: &[&str], cloud: bool, safe: bool| {
        try_in(name, "Game_ A", &both[..1], answers, cloud, safe)
    };
    let done = "The backup of Test A is deleted.";
    let r = try_it("cloud-same", &[same, list, list, end], true, false);
    let all = "look look up";
    assert_eq!(r, (format!("{done} In the cloud too."), all.into()));
    // the last ones: the folder is not here any more then, and goes there too
    let last = "2 backups of Test A are deleted.";
    let r = try_in(
        "cloud-last",
        "Game_ A",
        &both,
        &[same, list, list, end],
        true,
        false,
    );
    assert_eq!(r, (format!("{last} In the cloud too."), all.into()));
    // Ludusavi would look for a folder of the name it gives them itself, and find nothing to delete
    let r = try_in(
        "cloud-named",
        "Mine",
        &both,
        &[same, same, same, end],
        true,
        false,
    );
    assert_eq!(r, (last.to_string() + FAILED, "look".into()));
    // while there is a list in it, it knows it by that
    let mine = list.replace("Game_ A", "Mine");
    let answers = [same, &mine, &mine, end];
    let r = try_in("cloud-list", "Mine", &both[..1], &answers, true, false);
    assert_eq!(r, (format!("{done} In the cloud too."), all.into()));
    // and one with such a name it does not find there at all
    let r = try_in(
        "cloud-pattern",
        "Game [A]",
        &both[..1],
        &[same, same, same, end],
        true,
        false,
    );
    assert_eq!(r, (done.to_string() + FAILED, String::new()));
    // another computer put something there
    let r = try_it("cloud-other", &[list, end], true, false);
    assert_eq!(r, (done.to_string() + OTHER, "look".into()));
    // it does not answer
    let r = try_it("cloud-none", &[end], true, false);
    assert_eq!(r, (done.to_string() + FAILED, "look".into()));
    // its folder there is not the one that was deleted here
    let r = try_it("cloud-elsewhere", &[same, elsewhere, end], true, false);
    assert_eq!(r, (done.to_string() + FAILED, "look look".into()));
    // the cloud is not asked for what it does not have
    for (name, cloud, safe) in [("cloud-off", false, false), ("cloud-safe", true, true)] {
        let r = try_it(name, &[same, list, list, end], cloud, safe);
        assert_eq!(r, (done.into(), String::new()));
    }
}

/// The Ludusavi of this PC with settings of its own, which are still to be written, in a new folder of this name in `LCO_REAL_DIR`.
fn real_in(name: &str) -> (PathBuf, Asker) {
    let d = PathBuf::from(std::env::var("LCO_REAL_DIR").expect("a folder")).join(name);
    let _ = std::fs::remove_dir_all(&d);
    for p in ["ludu", "home"] {
        std::fs::create_dir_all(d.join(p)).expect("a folder");
    }
    let home = PathBuf::from(std::env::var("HOME").expect("HOME"));
    let path = std::env::var("PATH").unwrap_or_default();
    let mut program = find_program(&path, &home).expect("Ludusavi");
    let own = d.join("ludu").into();
    program.first.extend(["--config".into(), own]);
    let a = Asker {
        cfg: Cfg {
            program,
            settings: d.join("saves.toml"),
            data: d.join("data"),
            roots: Roots {
                home: d.join("home"),
                configs: d.join("games"),
            },
            ludu: Some(d.join("ludu")),
        },
        names: BTreeMap::new(),
        alike: BTreeSet::new(),
        at: 1,
        stopped: Default::default(),
    };
    (d, a)
}

/// By hand, on a PC with Ludusavi, Steam and games: `LCO_REAL_DIR` is a folder of its own with a copy of Ludusavi's settings in `ludu`, and
/// `games.tsv`, a game in each line: its name, slug, runner, service, number and the name of Lutris' file of it.
fn real() -> (PathBuf, Asker, Vec<Game>) {
    let d = PathBuf::from(std::env::var("LCO_REAL_DIR").expect("a folder"));
    let list = std::fs::read_to_string(d.join("games.tsv")).expect("the games");
    let home = PathBuf::from(std::env::var("HOME").expect("HOME"));
    let ludu = d.join("ludu");
    let path = std::env::var("PATH").unwrap_or_default();
    let mut program = find_program(&path, &home).expect("Ludusavi");
    let own = ludu.clone().into();
    program.first.extend(["--config".into(), own]);
    let configs = [".config/lutris/games", ".local/share/lutris/games"].map(|d| home.join(d));
    let cfg = Cfg {
        program,
        settings: d.join("saves.toml"),
        data: d.join("data"),
        roots: Roots {
            configs: configs.into_iter().find(|d| d.is_dir()).expect("Lutris"),
            home,
        },
        ludu: Some(ludu),
    };
    let a = Asker {
        cfg,
        names: BTreeMap::new(),
        alike: BTreeSet::new(),
        at: 1,
        stopped: Default::default(),
    };
    let games = list.lines().enumerate().map(|(i, l)| {
        let mut l = l.split('\t').map(String::from);
        let mut next = || l.next().unwrap_or_default();
        Game {
            hidden: false,
            key: i.to_string(),
            name: next(),
            slug: next(),
            place: Place {
                runner: next(),
                service: next(),
                appid: next(),
                config: next(),
                ..Default::default()
            },
        }
    });
    (d, a, games.collect())
}

/// What these games keep in Steam's own folders is found, with settings that do not name Steam, and these stay as they are; of a game whose
/// folder these leave out it is said that it is left out. Nothing is copied.
#[test]
#[ignore = "needs Ludusavi, Steam and the games of a real PC"]
fn saves_in_steams_own_folders_are_really_found() {
    let (d, mut a, games) = real();
    let own = d.join("ludu/config.yaml");
    let before = std::fs::read(&own).expect("a copy of Ludusavi's settings");
    let mut none = vec![];
    for g in &games {
        let at = Instant::now();
        let c = a.check(g);
        println!("{}: {:.1} s, {c:?}", g.name, at.elapsed().as_secs_f32());
        if !c.is_ok_and(|c| c.files > 0 || c.left_out()) {
            none.push(&g.name);
        }
    }
    assert!(none.is_empty(), "no saves of {none:?}");
    assert_eq!(std::fs::read(&own).ok(), Some(before));
}

/// The whole library: the titles are the same asked for at once as one by one, and the backup of all games comes to its end. Ludusavi has
/// to be a program in that folder that makes a `--preview` of every backup: nothing is copied then.
#[test]
#[ignore = "needs Ludusavi, Steam and the games of a real PC"]
fn all_games_are_really_asked_for() {
    let (d, mut a, games) = real();
    assert!(a.cfg.program.path.starts_with(&d), "this would copy saves");
    let at = Instant::now();
    let all = a.names(&games).expect("titles");
    let took = at.elapsed().as_secs_f32();
    let some = all.values().filter(|t| !t.is_empty()).count();
    println!("{} games: {some} titles in {took:.1} s", games.len());
    let s = Settings::default();
    let at = Instant::now();
    for g in &games {
        a.names.clear();
        let one = a.title(g, &s).expect("an answer");
        assert_eq!(all.get(&g.key), Some(&one), "{}", g.key);
    }
    println!("one by one: {:.1} s", at.elapsed().as_secs_f32());
    let at = Instant::now();
    let said = |s| {
        if let Said::Step(i, n, _) = s {
            println!("{} of {n}", i + 1);
        }
    };
    let t = a.all(&games, &said);
    println!("{:.1} s: {t:?}", at.elapsed().as_secs_f32());
    assert!(t.is_ok());
}

/// Backups that are deleted here are gone for Ludusavi too, and in its cloud, which is a plain folder in this folder; what is left can
/// still be restored and added to.
#[test]
#[ignore = "needs Ludusavi with its rclone, and a folder of its own"]
fn backups_are_really_deleted_here_and_in_the_cloud() {
    fn tree(d: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
        let mut l = BTreeMap::new();
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            match e.path() {
                p if p.is_dir() => l.extend(tree(&p)),
                p => drop(l.insert(p.clone(), std::fs::read(p).expect("a file"))),
            }
        }
        l
    }
    let (d, mut a) = real_in("delete");
    let (ludu, shelf, sky) = (d.join("ludu"), d.join("shelf"), d.join("sky"));
    for p in [&shelf, &sky] {
        std::fs::create_dir_all(p).expect("a folder");
    }
    let rclone = std::env::var("LCO_REAL_RCLONE").unwrap_or("/app/bin/rclone".into());
    std::fs::write(
        d.join("rclone.conf"),
        format!("[sky]\ntype = alias\nremote = {}\n", sky.display()),
    )
    .expect("the cloud");
    let names = ["First: One?", "Second", "Third [x]"];
    let custom: String = names
        .iter()
        .map(|n| {
            format!(
                "  - name: \"{n}\"\n    files: [\"{}/{n}\"]\n",
                d.join("now").display().to_string()
            )
            .replace("now/Third [x]", "now/Third [[]x[]]")
        })
        .collect();
    let c = format!(
        "manifest:\n  enable: false\nbackup:\n  path: {0}\n  retention: {{full: 3, differential: 2}}\nrestore:\n  path: {0}\napps:\n  rclone:\n    path: {rclone}\n    arguments: \"--config {1}/rclone.conf\"\ncloud:\n  remote:\n    Custom:\n      id: sky\n  path: all\ncustomGames:\n{custom}",
        shelf.display(),
        d.display(),
    );
    std::fs::write(ludu.join("config.yaml"), c).expect("settings");
    std::fs::write(ludu.join("manifest.yaml"), "{}").expect("a list");
    let set = "on = true\nplace = \"ludusavi\"\ncloud = true\n";
    std::fs::write(&a.cfg.settings, set).expect("settings");
    let games = names.map(|n| Game {
        key: n.into(),
        name: n.into(),
        ..Default::default()
    });
    let save = |n: &str, t: &str| {
        let p = d.join("now").join(n);
        std::fs::create_dir_all(&p).expect("a folder");
        std::fs::write(p.join("a: 1.sav"), t).expect("a save");
    };
    let same = || {
        let of = |r: &Path| -> BTreeMap<PathBuf, Vec<u8>> {
            let l = tree(r).into_iter();
            l.map(|(p, t)| (p.strip_prefix(r).expect("in it").into(), t))
                .collect()
        };
        of(&shelf) == of(&sky.join("all"))
    };
    for i in 0..5 {
        for g in &games[..2] {
            save(&g.name, &format!("{} {i}", g.name));
            let t = a.back_up(g, &|_| ()).expect("backed up");
            assert!(!t.contains("cloud"), "{t}");
        }
        std::thread::sleep(Duration::from_millis(1050));
    }
    assert!(
        same() && !tree(&shelf).is_empty(),
        "the cloud has not all of them"
    );
    let list = |a: &mut Asker, g: &Game| -> Vec<Which> {
        let l = a.found(g).expect("a list").backups;
        l.into_iter().map(|b| (b.id, b.at)).collect()
    };
    // a small one, then a whole one with what is on it
    let l = list(&mut a, &games[0]);
    assert_eq!(l.len(), 5, "{l:?}");
    let second = tree(&shelf.join("Second"));
    let k = save_shelf::shelf(&shelf);
    let k = k.iter().find(|k| k.title == names[0]).expect("the game");
    let small = k
        .copies
        .iter()
        .find(|c| !c.on.is_empty())
        .expect("a small one");
    let whole: Vec<Which> = (k.copies.iter())
        .filter(|c| c.id != small.id && (c.id == small.on || c.on == small.on))
        .map(|c| (c.id.clone(), c.at))
        .collect();
    for ids in [vec![(small.id.clone(), small.at)], whole] {
        let t = a.delete(&games[0], names[0], &ids, false).expect("deleted");
        assert!(t.ends_with("In the cloud too."), "{t}");
        assert!(same(), "{ids:?}");
        assert!(!list(&mut a, &games[0]).iter().any(|i| ids.contains(i)));
    }
    let l = list(&mut a, &games[0]);
    assert!(!l.is_empty() && l.len() < 4, "{l:?}");
    // what is left is put back, and gets a new one on top
    a.restore(&games[0], &l.last().expect("one").0, false)
        .expect("restored");
    save(names[0], "later");
    a.back_up(&games[0], &|_| ()).expect("backed up");
    assert_eq!(list(&mut a, &games[0]).len(), l.len() + 1);
    assert!(same());
    // another computer sent something: that stays
    let extra = sky
        .join("all")
        .join(k.dir.file_name().expect("a name"))
        .join("backup-elsewhere");
    std::fs::write(&extra, "").expect("a file");
    let before = tree(&sky);
    let l = list(&mut a, &games[0]);
    let t = a.delete(&games[0], names[0], &l, false).expect("deleted");
    assert!(t.ends_with(OTHER), "{t}");
    assert!(tree(&sky) == before && !k.dir.exists());
    // all of the other one: its folder goes here and there
    assert_eq!(tree(&shelf.join("Second")), second);
    let l = list(&mut a, &games[1]);
    let t = a.delete(&games[1], names[1], &l, false).expect("deleted");
    assert!(t.ends_with("In the cloud too."), "{t}");
    assert!(!shelf.join("Second").exists() && !sky.join("all/Second").exists());
    assert!(extra.exists() && list(&mut a, &games[1]).is_empty());

    // Ludusavi would look for the cloud copy of these in the wrong place: it stays, and that is said
    for (i, g) in games[1..].iter().enumerate() {
        save(&g.name, "once more");
        a.back_up(g, &|_| ()).expect("backed up");
        let k = save_shelf::shelf(&shelf);
        let k = k.iter().find(|k| k.title == g.name).expect("the game");
        let own = match i {
            // a folder that got another name, here and there
            0 => {
                let to = "Mine";
                std::fs::rename(&k.dir, shelf.join(to)).expect("renamed");
                std::fs::rename(sky.join("all/Second"), sky.join("all").join(to)).expect("renamed");
                to
            }
            _ => "Third [x]",
        };
        let there = sky.join("all").join(own);
        if !there.exists() {
            // (it does not get there by itself, only with all the others)
            std::fs::create_dir_all(&there).expect("a folder");
            std::fs::copy(
                shelf.join(own).join("mapping.yaml"),
                there.join("mapping.yaml"),
            )
            .expect("a list");
        }
        let before = tree(&there);
        let l = list(&mut a, g);
        let t = a.delete(g, &g.name, &l, false).expect("deleted");
        assert!(t.ends_with(FAILED), "{t}");
        assert!(!shelf.join(own).exists() && tree(&there) == before, "{own}");
    }
    let _ = std::fs::remove_dir_all(&d);
}

/// Ludusavi reads a place as a pattern and takes a folder that is called nearly like a game. Here the places have such characters in
/// their names, only the library calls the game's folder so, and beside it is that of another game with nearly the same name:
/// exactly its own saves are found.
#[test]
#[ignore = "needs Ludusavi, and a folder of its own"]
fn a_game_s_own_folder_is_really_the_one_that_is_found() {
    let (d, mut a) = real_in("folder");
    let store = d.join("Games [Repacks] {x}");
    let save = |p: PathBuf| {
        std::fs::create_dir_all(p.parent().expect("a folder")).expect("a folder");
        std::fs::write(p, "a save").expect("a file");
    };
    save(store.join("Moon Riders/Save/other.sav"));
    save(store.join("Moon Riders 2 Deluxe/Save/own.sav"));
    save(store.join("Moon Riders 2 Deluxe/bin/Moon.exe"));
    let pfx = d.join("Prefixes [1] {y}/Moon");
    save(pfx.join("drive_c/users/steamuser/AppData/Local/Moon2/local.sav"));
    let entry = |n: &str, more: &str| {
        format!(
            "{n}:\n  files:\n    <base>/Save:\n      tags: [save]\n{more}  installDir:\n    {n}: {{}}\n"
        )
    };
    let local = "    <winLocalAppData>/Moon2:\n      tags: [save]\n";
    let l = entry("Moon Riders", "") + &entry("Moon Riders 2", local);
    std::fs::write(d.join("ludu/manifest.yaml"), l).expect("a list");
    let c = format!(
        "manifest:\n  enable: true\nroots: []\nbackup:\n  path: {}/shelf\n",
        d.display()
    );
    std::fs::write(d.join("ludu/config.yaml"), &c).expect("settings");
    let set = "on = true\n[titles]\nmoon = \"Moon Riders 2\"\n";
    std::fs::write(&a.cfg.settings, set).expect("settings");
    std::fs::create_dir_all(&a.cfg.roots.configs).expect("a folder");
    let t = format!(
        "game:\n  exe: \"{}/Moon Riders 2 Deluxe/bin/Moon.exe\"\n  prefix: \"{}\"\n",
        store.display(),
        pfx.display()
    );
    std::fs::write(a.cfg.roots.configs.join("moon-1.yml"), t).expect("a file");
    let g = Game {
        key: "1".into(),
        slug: "moon".into(),
        name: "Moon Riders 2 Deluxe".into(),
        place: Place {
            runner: "wine".into(),
            config: "moon-1".into(),
            ..Default::default()
        },
        ..Default::default()
    };
    a.back_up(&g, &|_| ()).expect("backed up");
    let k = save_shelf::shelf(&d.join("data/saves"));
    assert_eq!(k.len(), 1);
    let t = std::fs::read_to_string(k[0].dir.join("mapping.yaml")).expect("a list");
    println!("{t}");
    for (n, there) in [("own.sav", true), ("local.sav", true), ("other.sav", false)] {
        assert_eq!(t.contains(n), there, "{n}");
    }
    // a place that its own settings name, with the folder in it
    let has = c.replace(
        "roots: []",
        &format!(
            "roots: [{{store: other, path: \"{}/Games [[]Repacks[]] {{x}}\"}}]",
            d.display()
        ),
    );
    std::fs::write(d.join("ludu/config.yaml"), has).expect("settings");
    let c = a.check(&g).expect("an answer");
    println!("{c:?}");
    assert_eq!((c.files, c.change), (2, Change::Same));
    // a place that its settings have, and a sign more in the folder's name: it is none of the game's for Ludusavi
    let store = d.join("Plain");
    save(store.join("Moon Riders/Save/other.sav"));
    save(store.join("Moon.Riders 2/Save/own.sav"));
    save(store.join("Moon.Riders 2/bin/Moon.exe"));
    let has = format!("roots: [{{store: other, path: \"{}\"}}]", store.display());
    let c = std::fs::read_to_string(d.join("ludu/config.yaml")).expect("settings");
    let l = c
        .lines()
        .map(|l| if l.starts_with("roots:") { &has } else { l });
    let c = l.collect::<Vec<_>>().join("\n");
    std::fs::write(d.join("ludu/config.yaml"), c).expect("settings");
    let yml = a.cfg.roots.configs.join("moon-1.yml");
    let t = format!(
        "game:\n  exe: \"{}/Moon.Riders 2/bin/Moon.exe\"\n",
        store.display()
    );
    std::fs::write(yml, t).expect("a file");
    std::fs::remove_dir_all(d.join("data/saves")).expect("removed");
    a.back_up(&g, &|_| ()).expect("backed up");
    let l = save_shelf::shelf(&d.join("data/saves"));
    let t = std::fs::read_to_string(l[0].dir.join("mapping.yaml")).expect("a list");
    println!("{t}");
    assert!(t.contains("/Moon.Riders 2/Save/own.sav") && !t.contains("other.sav"));
    let _ = std::fs::remove_dir_all(&d);
}
