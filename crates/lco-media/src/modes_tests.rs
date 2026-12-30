use super::*;
use crate::facts::disk::Place;

const BOOK: &str = "
Game A:
  steam:
    id: 100
  installDir:
    Game A: {}
  id:
    lutris: game-a
  files:
    <base>/config.ini:
      tags: [config]
    <winDocuments>/my games/GameA/Settings.ini:
      tags: [config]
    <root>/userdata/<storeUserId>/100/local/cfg/video.txt:
      tags: [config]
  registry:
    HKEY_CURRENT_USER/Software/Maker/Game A:
      tags: [config]
    HKEY_LOCAL_MACHINE/Software/Maker/Game A: {}
Own Game:
  id:
    lutris: own-game
  files:
    <base>/settings.cfg: {}
    <winAppData>/Own/video.ini: {}
    <xdgConfig>/own/prefs: {}
    <base>/../up.cfg: {}
    <what>/x.cfg: {}
Nothing:
  id:
    lutris: nothing
";

const REG: &str = "WINE REGISTRY Version 2\n;; All keys relative to REGISTRY\\\\User\\\\S-1-5-21-0-0-0-1000\n\n#arch=win64\n\n[Software\\\\Maker\\\\Game A] 1700000000\n#time=1da1747c66d0000\n\"Quality\"=dword:00000003\n\"Width\"=dword:00000f00\n\n[Software\\\\Maker\\\\Game A\\\\Video] 1700000000\n#time=1da1747c66d0000\n\"VSync\"=\"1\"\n\n[Software\\\\Wine\\\\Other] 1700000001\n#time=1da1747c66d0001\n\"Keep\"=\"me\"\n";

struct World {
    d: PathBuf,
    r: Roots,
    /// the Steam game's folder, its user's folder in the prefix, its registry
    base: PathBuf,
    user: PathBuf,
    reg: PathBuf,
}

fn put_file(p: &Path, t: &str) {
    std::fs::create_dir_all(p.parent().expect("a folder above")).expect("folders");
    std::fs::write(p, t).expect("a file");
}

fn world(name: &str) -> World {
    let d = std::env::temp_dir().join(format!("lco-modes-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let home = d.join("home");
    let steam = home.join(".local/share/Steam");
    let lib = d.join("lib");
    let vdf = format!(
        "\"libraryfolders\"\n{{\n\t\"0\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n}}\n",
        lib.display()
    );
    put_file(&steam.join("steamapps/libraryfolders.vdf"), &vdf);
    let base = lib.join("steamapps/common/Game A");
    let pfx = lib.join("steamapps/compatdata/100/pfx");
    let user = pfx.join("drive_c/users/steamuser");
    put_file(&base.join("config.ini"), "quality=high\n");
    put_file(
        &user.join("Documents/My Games/GameA/Settings.ini"),
        "shadows=4\n",
    );
    put_file(
        &steam.join("userdata/9/100/local/cfg/video.txt"),
        "res 3840\n",
    );
    std::fs::create_dir_all(steam.join("userdata/123")).unwrap();
    std::fs::create_dir_all(steam.join("userdata/anonymous")).unwrap();
    std::fs::create_dir_all(pfx.join("drive_c/users/Public")).unwrap();
    put_file(&pfx.join("user.reg"), REG);
    std::fs::create_dir_all(d.join("games")).unwrap();
    World {
        r: Roots {
            home,
            configs: d.join("games"),
        },
        base,
        user,
        reg: pfx.join("user.reg"),
        d,
    }
}

fn game_a() -> Game {
    Game {
        hidden: false,
        key: "7".into(),
        slug: "game-a".into(),
        name: "Game A".into(),
        place: Place {
            runner: "steam".into(),
            service: "steam".into(),
            appid: "100".into(),
            ..Default::default()
        },
    }
}

fn spot_a(w: &World) -> Spot {
    let all = entries_of(BOOK);
    spot(
        entry(&all, &game_a(), &w.r).expect("known"),
        &game_a(),
        &w.r,
    )
}

#[test]
fn the_shipped_book_names_every_game_once() {
    let all = book(None);
    assert_eq!(all.len(), 40);
    let mut names: Vec<&str> = all.iter().map(|e| e.name.as_str()).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), 40);
    let mut slugs: Vec<&str> = all
        .iter()
        .map(|e| e.slug.as_str())
        .filter(|s| !s.is_empty())
        .collect();
    let with = slugs.len();
    slugs.sort_unstable();
    slugs.dedup();
    assert_eq!(slugs.len(), with, "a slug twice");
    for e in &all {
        assert!(!e.files.is_empty() || !e.keys.is_empty(), "{}", e.name);
        for f in &e.files {
            assert!(
                f.starts_with('<') && !f.contains("..") && !f.contains('\\'),
                "{f}"
            );
        }
        for k in &e.keys {
            assert!(
                !k.contains('/') && !k.to_uppercase().starts_with("HKEY"),
                "{k}"
            );
        }
    }
    let hl = all
        .iter()
        .find(|e| e.name == "Half-Life")
        .expect("Half-Life");
    assert_eq!(hl.steam, Some(70));
    assert_eq!(hl.keys, ["Software\\Valve\\Half-Life\\Settings"]);
    let only_keys = all.iter().filter(|e| e.files.is_empty()).count();
    assert_eq!(only_keys, 2);
}

#[test]
fn a_book_is_read_and_the_users_own_wins_by_the_name() {
    let all = entries_of(BOOK);
    assert_eq!(all.len(), 2, "an entry of nothing is none");
    let a = &all[0];
    assert_eq!(
        (a.name.as_str(), a.slug.as_str(), a.steam),
        ("Game A", "game-a", Some(100))
    );
    assert_eq!(a.dirs, ["Game A"]);
    assert_eq!(a.files.len(), 3);
    assert_eq!(a.keys, ["Software\\Maker\\Game A"], "only the user's part");
    assert!(entries_of("- no\n- book").is_empty());
    assert!(entries_of("{{{").is_empty());

    let w = world("book");
    let own = w.d.join("modes.yaml");
    put_file(
        &own,
        "Half-Life:\n  files:\n    <base>/mine.cfg: {}\nNew One:\n  registry:\n    HKCU\\Software\\New: {}\n",
    );
    let all = book(Some(&own));
    assert_eq!(all.len(), 41);
    let hl = all.iter().find(|e| e.name == "Half-Life").unwrap();
    assert_eq!(
        (hl.files.as_slice(), hl.keys.len()),
        (["<base>/mine.cfg".to_string()].as_slice(), 0)
    );
    assert_eq!(all.last().unwrap().keys, ["Software\\New"]);
    assert_eq!(book(Some(&w.d.join("none.yaml"))).len(), 40);
    let _ = std::fs::remove_dir_all(&w.d);
}

#[test]
fn a_game_is_found_by_slug_then_number_then_name() {
    let w = world("entry");
    let all = entries_of(BOOK);
    let mut g = game_a();
    assert_eq!(entry(&all, &g, &w.r).unwrap().name, "Game A");
    g.slug = "other".into();
    g.name = "Else".into();
    assert_eq!(
        entry(&all, &g, &w.r).unwrap().name,
        "Game A",
        "by Steam's number"
    );
    g.place.appid = "'100'".into();
    assert!(entry(&all, &g, &w.r).is_some());
    g.place.appid = "101".into();
    assert!(entry(&all, &g, &w.r).is_none());
    g.name = " own game ".into();
    assert_eq!(entry(&all, &g, &w.r).unwrap().name, "Own Game");
    // a number is Steam's only for a game of Steam
    g = game_a();
    g.slug.clear();
    g.name.clear();
    g.place.runner = "wine".into();
    g.place.service = "gog".into();
    assert!(entry(&all, &g, &w.r).is_none());
    // the number of Lutris' own file
    g.place = Place {
        runner: "steam".into(),
        config: "a-1".into(),
        ..Default::default()
    };
    put_file(&w.r.configs.join("a-1.yml"), "game:\n  appid: '100'\n");
    assert_eq!(entry(&all, &g, &w.r).unwrap().name, "Game A");
    let _ = std::fs::remove_dir_all(&w.d);
}

#[test]
fn a_steam_games_settings_are_found() {
    let w = world("steam");
    let s = spot_a(&w);
    assert_eq!(s.id, "game-a");
    assert_eq!(s.prefix.as_deref(), Some(w.reg.parent().unwrap()));
    assert_eq!(s.keys, ["Software\\Maker\\Game A"]);
    let at: Vec<PathBuf> = s
        .files
        .iter()
        .map(|f| f.1.clone().expect("found"))
        .collect();
    assert_eq!(at[0], w.base.join("config.ini"));
    assert_eq!(
        at[1],
        w.user.join("Documents/My Games/GameA/Settings.ini"),
        "whatever the case"
    );
    assert_eq!(
        at[2],
        w.r.home
            .join(".local/share/Steam/userdata/9/100/local/cfg/video.txt"),
        "the user that has it"
    );
    assert!(s.written() && !s.busy());
    // not there yet: where it would be
    std::fs::remove_file(&at[2]).unwrap();
    std::fs::remove_file(&at[0]).unwrap();
    let s = spot_a(&w);
    assert_eq!(s.files[0].1, Some(w.base.join("config.ini")));
    assert_eq!(
        s.files[2].1,
        Some(
            w.r.home
                .join(".local/share/Steam/userdata/123/100/local/cfg/video.txt")
        )
    );
    let _ = std::fs::remove_dir_all(&w.d);
}

#[test]
fn a_game_steam_only_starts_has_its_prefix_under_the_upper_half() {
    let w = world("shortcut");
    let pfx = w.d.join("lib/steamapps/compatdata/3138108890/pfx");
    std::fs::create_dir_all(pfx.join("drive_c/users/steamuser")).unwrap();
    put_file(
        &w.r.configs.join("sz-1.yml"),
        "game:\n  appid: '13478075053870415872'\n",
    );
    let p = Place {
        runner: "steam".into(),
        config: "sz-1".into(),
        ..Default::default()
    };
    assert_eq!(prefix(&p, &w.r), Some(pfx));
    let none = Place {
        runner: "steam".into(),
        ..Default::default()
    };
    assert_eq!(prefix(&none, &w.r), None);
    let _ = std::fs::remove_dir_all(&w.d);
}

#[test]
fn a_game_of_lutris_has_its_programs_folder_as_base() {
    let w = world("lutris");
    let pfx = w.d.join("prefixes/Own");
    let exe = w.d.join("store/Own Game/bin/own.exe");
    put_file(&exe, "");
    put_file(&exe.with_file_name("settings.cfg"), "a=1\n");
    put_file(
        &pfx.join("drive_c/users/someone/AppData/Roaming/own/Video.ini"),
        "b=2\n",
    );
    put_file(&w.r.home.join(".config/own/prefs"), "c=3\n");
    let yml = format!(
        "game:\n  exe: {}\n  prefix: {}\n",
        exe.display(),
        pfx.display()
    );
    put_file(&w.r.configs.join("own-1.yml"), &yml);
    let g = Game {
        hidden: false,
        key: "9".into(),
        slug: "own-game".into(),
        name: "Own Game".into(),
        place: Place {
            runner: "wine".into(),
            config: "own-1".into(),
            ..Default::default()
        },
    };
    let all = entries_of(BOOK);
    let s = spot(entry(&all, &g, &w.r).unwrap(), &g, &w.r);
    assert_eq!(s.id, "own-game");
    assert_eq!(s.prefix, Some(pfx.clone()));
    assert_eq!(s.files[0].1, Some(exe.with_file_name("settings.cfg")));
    assert_eq!(
        s.files[1].1,
        Some(pfx.join("drive_c/users/someone/AppData/Roaming/own/Video.ini"))
    );
    assert_eq!(s.files[2].1, Some(w.r.home.join(".config/own/prefs")));
    assert_eq!(s.files[3].1, None, "nothing above the folder");
    assert_eq!(s.files[4].1, None, "a place that is not known");

    // no prefix: a Windows place is nowhere, and no key is written
    let mut native = g.clone();
    native.place.runner = "linux".into();
    native.slug.clear();
    let s = spot(entry(&all, &native, &w.r).unwrap(), &native, &w.r);
    assert_eq!(s.id, "9", "by the key when Lutris has no name for it");
    assert_eq!(s.prefix, None);
    assert_eq!(s.files[0].1, Some(exe.with_file_name("settings.cfg")));
    assert_eq!(s.files[1].1, None);
    let _ = std::fs::remove_dir_all(&w.d);
}

#[test]
fn a_name_is_tidied_and_makes_the_folders_name() {
    assert_eq!(name_ok("  My   best  ").as_deref(), Ok("My best"));
    assert!(name_ok("   ").is_err());
    assert!(name_ok(&"x".repeat(NAME_MOST)).is_ok());
    assert!(name_ok(&"x".repeat(NAME_MOST + 1)).is_err());
    assert_eq!(id_of("Performance"), "performance");
    assert_eq!(id_of(" 4K / 60 fps! "), "4k-60-fps");
    assert_eq!(id_of("../.."), "mode");
    assert_eq!(
        id_of(".undo"),
        "undo",
        "never the folder of what stood before"
    );
}

#[test]
fn a_mode_is_kept_used_and_what_stood_before_put_back() {
    let w = world("modes");
    let s = spot_a(&w);
    let dir = dir_of(&w.d.join("data"), &s);
    assert_eq!(dir, w.d.join("data/modes/game-a"));
    assert!(list(&dir).is_empty());

    let p = save(&s, &dir, " Performance ", 100).expect("kept");
    assert_eq!(
        (p.id.as_str(), p.name.as_str(), p.made),
        ("performance", "Performance", 100)
    );
    assert_eq!(p.files.len(), 3);
    assert!(p.registry);
    assert_eq!(read(&dir, "performance"), Some(p.clone()));
    assert_eq!(on(&s, &dir, &list(&dir)), ["performance"]);
    assert_eq!(last(&dir), None);
    let kept = std::fs::read_to_string(dir.join("performance/registry.reg")).unwrap();
    assert!(
        kept.contains("\"Quality\"=dword:00000003")
            && kept.contains("\\\\Video]")
            && !kept.contains("Keep")
    );

    // the player changes the settings in the game
    let config = w.base.join("config.ini");
    std::fs::write(&config, "quality=ultra\n").unwrap();
    let changed = REG
        .replace("dword:00000003", "dword:00000009")
        .replace("\"VSync\"=\"1\"", "\"VSync\"=\"0\"\n\"New\"=\"x\"");
    std::fs::write(&w.reg, &changed).unwrap();
    assert!(on(&s, &dir, &list(&dir)).is_empty());
    assert!(!undo_there(&s, &dir));
    let f = save(&s, &dir, "Fidelity", 200).expect("kept");
    let both = list(&dir);
    assert_eq!(
        both.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(),
        ["performance", "fidelity"]
    );
    assert_eq!(on(&s, &dir, &both), ["fidelity"]);

    apply(&s, &dir, "performance", 1_800_000_000).expect("used");
    assert_eq!(std::fs::read_to_string(&config).unwrap(), "quality=high\n");
    let now = std::fs::read_to_string(&w.reg).unwrap();
    assert!(now.contains("[Software\\\\Maker\\\\Game A] 1800000000\n#time=1dda4c66b338000\n\"Quality\"=dword:00000003\n"));
    assert!(
        now.contains("\"VSync\"=\"1\"\n\"New\"=\"x\"\n"),
        "what the mode does not name stays"
    );
    assert!(now.contains(
        "[Software\\\\Wine\\\\Other] 1700000001\n#time=1da1747c66d0001\n\"Keep\"=\"me\"\n"
    ));
    assert_eq!(
        std::fs::read_to_string(w.reg.with_file_name("user.reg.lco-bak")).unwrap(),
        changed
    );
    assert_eq!(on(&s, &dir, &both), ["performance"]);
    assert_eq!(last(&dir).as_deref(), Some("performance"));
    assert!(undo_there(&s, &dir));
    assert_eq!(list(&dir).len(), 2, "what stood before is no mode");

    // once more: nothing to do, and what stood before stays what it was
    let before = std::fs::metadata(&w.reg).unwrap().modified().unwrap();
    apply(&s, &dir, "performance", 1_800_000_009).expect("used");
    assert_eq!(
        std::fs::metadata(&w.reg).unwrap().modified().unwrap(),
        before
    );

    undo(&s, &dir, 1_800_000_001).expect("put back");
    assert_eq!(std::fs::read_to_string(&config).unwrap(), "quality=ultra\n");
    assert_eq!(on(&s, &dir, &both), [f.id.clone()]);
    assert!(!dir.join(UNDO).exists() && last(&dir).is_none());
    assert!(undo(&s, &dir, 1).is_err());

    // the same name replaces
    std::fs::write(&config, "quality=low\n").unwrap();
    save(&s, &dir, "performance", 300).expect("kept");
    let all = list(&dir);
    assert_eq!(
        all.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(),
        ["fidelity", "performance"]
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("performance/0")).unwrap(),
        "quality=low\n"
    );
    assert!(!dir.join(".new-performance").exists());

    apply(&s, &dir, "fidelity", 1_800_000_002).expect("used");
    remove(&dir, "fidelity").expect("removed");
    assert!(last(&dir).is_none());
    assert!(remove(&dir, "fidelity").is_err());
    assert!(apply(&s, &dir, "fidelity", 1).is_err());
    assert!(read(&dir, "../game-a/performance").is_none());
    assert_eq!(list(&dir).len(), 1);
    let _ = std::fs::remove_dir_all(&w.d);
}

#[test]
fn a_file_that_was_not_there_is_made_and_one_that_is_gone_is_left() {
    let w = world("made");
    let s = spot_a(&w);
    let dir = dir_of(&w.d.join("data"), &s);
    save(&s, &dir, "Performance", 100).expect("kept");
    // the game's folder of settings is cleared, as a new install has it
    let docs = w.user.join("Documents/My Games");
    std::fs::remove_dir_all(&docs).unwrap();
    std::fs::remove_file(w.base.join("config.ini")).unwrap();
    let s = spot_a(&w);
    assert!(on(&s, &dir, &list(&dir)).is_empty());
    apply(&s, &dir, "performance", 1_800_000_000).expect("used");
    assert_eq!(
        std::fs::read_to_string(w.base.join("config.ini")).unwrap(),
        "quality=high\n"
    );
    assert_eq!(
        std::fs::read_to_string(w.user.join("Documents/my games/GameA/Settings.ini")).unwrap(),
        "shadows=4\n"
    );
    assert_eq!(on(&spot_a(&w), &dir, &list(&dir)), ["performance"]);
    let _ = std::fs::remove_dir_all(&w.d);
}

#[test]
fn nothing_written_yet_is_nothing_to_keep() {
    let w = world("empty");
    let s = spot_a(&w);
    for f in s.files.iter().filter_map(|f| f.1.as_ref()) {
        std::fs::remove_file(f).unwrap();
    }
    std::fs::write(&w.reg, REG.replace("Maker", "Other")).unwrap();
    let s = spot_a(&w);
    assert!(!s.written());
    let dir = dir_of(&w.d.join("data"), &s);
    assert_eq!(save(&s, &dir, "Performance", 1), Err(UNWRITTEN.to_string()));
    assert!(list(&dir).is_empty());
    assert!(!dir.join(".new-performance").exists());
    // the keys alone are something
    std::fs::write(&w.reg, REG).unwrap();
    assert!(s.written());
    let p = save(&s, &dir, "Performance", 1).expect("kept");
    assert!(p.files.is_empty() && p.registry);
    assert_eq!(on(&s, &dir, &[p]), ["performance"]);
    let _ = std::fs::remove_dir_all(&w.d);
}

/// Where the shipped book's settings are for the games of this computer. Asked by hand, reads only:
/// `LCO_REAL_GAMES=/a/games.tsv cargo test -p lco-media real_library -- --ignored --nocapture`
/// (a line a game: key, slug, name, runner, service, appid, directory, configpath; tabs between)
#[test]
#[ignore]
fn real_library_settings_are_found() {
    let list = std::fs::read_to_string(std::env::var("LCO_REAL_GAMES").expect("LCO_REAL_GAMES"))
        .expect("the list");
    let home = PathBuf::from(std::env::var("HOME").expect("HOME"));
    let r = Roots {
        configs: home.join(".local/share/lutris/games"),
        home,
    };
    let all = book(None);
    let (mut games, mut files, mut keys) = (0, 0, 0);
    for l in list.lines().filter(|l| !l.trim().is_empty()) {
        let c: Vec<&str> = l.split('\t').collect();
        let of = |i: usize| c.get(i).copied().unwrap_or_default().to_string();
        let g = Game {
            hidden: false,
            key: of(0),
            slug: of(1),
            name: of(2),
            place: Place {
                key: of(0),
                runner: of(3),
                service: of(4),
                appid: of(5),
                dir: of(6),
                config: of(7),
            },
        };
        let Some(e) = entry(&all, &g, &r) else {
            println!("?? {} ({}): not in the book", g.name, g.slug);
            continue;
        };
        let s = spot(e, &g, &r);
        games += usize::from(s.written());
        println!(
            "{} [{}] prefix: {}",
            g.name,
            s.id,
            s.prefix
                .as_ref()
                .map_or("-".into(), |p| p.display().to_string())
        );
        for (path, at) in &s.files {
            let there = at.as_ref().is_some_and(|p| p.is_file());
            files += usize::from(there);
            let at = at
                .as_ref()
                .map_or("(nowhere)".into(), |p| p.display().to_string());
            println!("   {} {path}\n      {at}", if there { "ok" } else { "--" });
        }
        let text = s.registry_text().unwrap_or_default();
        for k in &e.keys {
            let n: usize = reg::get(&text, k, true).iter().map(|x| x.1.len()).sum();
            keys += usize::from(n > 0);
            println!("   {} {k}: {n} values", if n > 0 { "ok" } else { "--" });
        }
    }
    println!("{games} games with settings, {files} files, {keys} keys");
}
