//! Where a game is from, and what of it is left out.
use super::*;
use crate::saves::Program;
use std::path::PathBuf;

fn folder(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("lco-rule-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("games")).unwrap();
    d
}
fn place(runner: &str, service: &str, appid: &str) -> Place {
    Place {
        runner: runner.into(),
        service: service.into(),
        appid: appid.into(),
        ..Default::default()
    }
}
fn game(slug: &str, name: &str) -> Game {
    Game {
        slug: slug.into(),
        name: name.into(),
        ..Default::default()
    }
}
fn cfg(d: &std::path::Path, program: &str) -> Cfg {
    Cfg {
        program: Program {
            path: program.into(),
            first: vec![],
        },
        settings: d.join("saves.toml"),
        data: d.join("data"),
        roots: Roots {
            home: d.join("home"),
            configs: d.join("games"),
        },
        ludu: Some(d.join("ludusavi")),
    }
}
const OURS: &str = "/usr/bin/ludusavi-smartsync";
fn set(l: &[&str]) -> BTreeSet<String> {
    l.iter().map(|x| x.to_string()).collect()
}

#[test]
fn a_game_is_from_its_store_or_else_from_what_it_runs_with() {
    let d = folder("from");
    let r = cfg(&d, OURS).roots;
    for (runner, service, appid, want) in [
        ("wine", "gog", "12", "gog"),
        ("linux", "gog", "12", "gog"),
        ("wine", "egs", "abc", "egs"),
        ("wine", "origin", "x", "ea_app"),
        ("wine", "ea_app", "x", "ea_app"),
        ("wine", "", "", "wine"),
        ("linux", "", "", "linux"),
        ("rpcs3", "", "", "rpcs3"),
        ("steam", "steam", "620", "steam"),
        ("steam", "", "620", "steam"),
        ("steam", "steamfamily", "620", "steam"),
        ("wine", "steamwindows", "620", "steam"),
        // Steam's number is not known: it was not added by hand as far as anybody can tell
        ("steam", "", "", "steam"),
        // the long number Steam gives what was added by hand, whole or its upper half
        ("steam", "", "9223372066875965440", BY_HAND),
        ("steam", "", "2147483655", BY_HAND),
    ] {
        let p = place(runner, service, appid);
        assert_eq!(platform(&p, &r), want, "{runner} {service} {appid}");
    }
    // Lutris has the number only in the file of the game
    std::fs::write(d.join("games/one.yml"), "game:\n  appid: '2147483655'\n").unwrap();
    std::fs::write(d.join("games/two.yml"), "game:\n  appid: '620'\n").unwrap();
    for (config, want) in [("one", BY_HAND), ("two", "steam"), ("none", "steam")] {
        let mut p = place("steam", "", "");
        p.config = config.into();
        assert_eq!(platform(&p, &r), want);
    }
}

#[test]
fn the_words_for_the_stores_fit_together() {
    let here: BTreeSet<&str> = STORES.iter().map(|s| s.0).collect();
    let there: BTreeSet<&str> = STORES.iter().map(|s| s.1).collect();
    assert_eq!((here.len(), there.len()), (9, 9));
    for (id, _) in STORES {
        let p = place("wine", id, "1");
        assert_eq!(platform(&p, &cfg(&folder("words"), OURS).roots), id);
    }
    // every cloud that Ludusavi's settings know belongs to one of them
    let l: Vec<&str> = STORES.iter().filter_map(|s| cloud_of(s.0)).collect();
    assert_eq!(l.len(), CLOUDS.len());
    let names = ["steam", "egs", "itchio", "wine", BY_HAND].map(games_of);
    assert_eq!(
        names,
        [
            "Steam games",
            "Epic games",
            "itch.io games",
            "Wine games",
            "Games added to Steam by hand"
        ]
    );
}

#[test]
fn an_exception_goes_by_the_title_or_the_name_until_that_is_known() {
    let r = Rule {
        out: set(&["steam"]),
        but: set(&["Moon Riders: Zero!", "Blue"]),
    };
    let s = Settings::default();
    let takes = |from: &str, g: &Game, title: &str| r.takes(from, g, title, &s);
    let moon = game("moon", "Moon Riders ZERO");
    assert!(!takes("steam", &moon, "Moon Riders: Zero!"));
    assert!(takes("steam", &moon, "Moon Riders"));
    assert!(!takes("gog", &moon, "Moon Riders"));
    // by its name, while nobody asked for its title; and one Ludusavi does not know
    let blue = game("blue", "Blue");
    assert!(!takes("steam", &blue, ""));
    assert!(!takes("steam", &blue, "Blue (2001)"));
    assert!(takes("steam", &game("red", "Red"), ""));
    let s = Settings {
        titles: [("blue".to_string(), "Blue (2001)".to_string())].into(),
        ..Default::default()
    };
    assert!(r.takes("steam", &blue, "Blue (2001)", &s));
}

/// Its window and the console say the same: what it can leave out by itself is in its settings alone.
#[test]
fn our_ludusavi_has_the_stores_in_its_own_settings() {
    let d = folder("where");
    let (ours, other) = (cfg(&d, OURS), cfg(&d, "/usr/bin/ludusavi"));
    assert!(ours.ruled_there("gog") && !ours.ruled_there("wine") && !ours.ruled_there(BY_HAND));
    assert!(!other.ruled_there("gog"));

    std::fs::create_dir_all(d.join("ludusavi")).unwrap();
    let mut c = Ludu::read(&d.join("ludusavi")).unwrap();
    let mut s = Settings::default();
    leave_out("steam", true, &mut s, Some(&mut c));
    leave_out("battlenet", true, &mut s, Some(&mut c));
    leave_out("wine", true, &mut s, Some(&mut c));
    except(true, "Red", true, &mut s, Some(&mut c));
    except(false, "Green", true, &mut s, Some(&mut c));
    assert_eq!((&s.out, &s.but), (&set(&["wine"]), &set(&["Green"])));
    let l = |x: &[&str]| x.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    assert_eq!(c.stores_out(), (l(&["battleNet", "steam"]), l(&["Red"])));
    c.write().unwrap();
    let t = std::fs::read_to_string(c.file()).unwrap();
    let v: serde_yaml::Value = serde_yaml::from_str(&t).unwrap();
    assert_eq!(
        v["backup"]["filter"]["stores"]["exclude"][1].as_str(),
        Some("steam")
    );
    let r = ours.rule(&s, Some(&c));
    assert_eq!(r.out, set(&["battlenet", "steam", "wine"]));
    assert_eq!(r.but, set(&["Green", "Red"]));
    // another Ludusavi does nothing with them
    let r = other.rule(&s, Some(&c));
    assert_eq!((r.out, r.but), (s.out.clone(), s.but.clone()));

    // and back again, from wherever it stands
    s.out.insert("steam".into());
    s.but.insert("Red".into());
    leave_out("steam", false, &mut s, Some(&mut c));
    except(true, "Red", false, &mut s, Some(&mut c));
    leave_out("wine", false, &mut s, None);
    except(false, "Green", false, &mut s, None);
    assert_eq!((&s.out, &s.but), (&set(&[]), &set(&[])));
    assert_eq!(c.stores_out(), (l(&["battleNet"]), l(&[])));

    // without it all is in the console's
    leave_out("gog", true, &mut s, None);
    except(false, "Blue", true, &mut s, None);
    assert_eq!((&s.out, &s.but), (&set(&["gog"]), &set(&["Blue"])));
    s.keep(&other.settings).unwrap();
    assert_eq!(Settings::read(&other.settings), s);
    assert_eq!(other.rule(&s, None).out, set(&["gog"]));
    // ours takes that over, once
    assert!(hand_over(&mut s, &mut c));
    assert_eq!((&s.out, &s.but), (&set(&[]), &set(&["Blue"])));
    assert_eq!(c.stores_out(), (l(&["battleNet", "gog"]), l(&["Blue"])));
    assert!(!hand_over(&mut s, &mut c));
    // a store that is left out there already: the exceptions go over all the same
    s.out.insert("gog".into());
    s.but.insert("Red".into());
    assert!(hand_over(&mut s, &mut c));
    assert_eq!(
        c.stores_out(),
        (l(&["battleNet", "gog"]), l(&["Blue", "Red"]))
    );
    // another one is asked again: all of it stands here, and nowhere else
    s.out.insert("wine".into());
    assert!(hand_back(&mut s, &mut c));
    assert_eq!(s.out, set(&["battlenet", "gog", "wine"]));
    assert_eq!(
        (&s.but, c.stores_out()),
        (&set(&["Blue", "Red"]), (l(&[]), l(&[])))
    );
    assert!(!hand_back(&mut s, &mut c));
}

/// Its settings are open for another reason (the game was left out by itself, say): an exception does not go where nobody reads it.
#[test]
fn an_exception_stands_where_its_platform_does() {
    let d = folder("except");
    std::fs::create_dir_all(d.join("ludusavi")).unwrap();
    let mut c = Ludu::read(&d.join("ludusavi")).unwrap();
    let mut s = Settings::default();
    // (left over from a time when our build was asked)
    c.set_stores_out(vec![], vec!["Red".into(), "Blue".into()]);
    except(false, "Red", true, &mut s, Some(&mut c));
    assert_eq!(s.but, set(&["Red"]));
    assert_eq!(c.stores_out().1, ["Blue"]);
    except(false, "Red", false, &mut s, Some(&mut c));
    assert!(s.but.is_empty());
    // it should go there, and nobody can write there: here it counts too
    except(true, "Red", true, &mut s, None);
    assert_eq!(s.but, set(&["Red"]));
    except(true, "Red", true, &mut s, Some(&mut c));
    assert!(s.but.is_empty());
    assert_eq!(c.stores_out().1, ["Blue", "Red"]);
}

#[test]
fn a_cloud_counts_only_for_a_game_from_its_own_store() {
    let d = folder("cloud");
    std::fs::create_dir_all(d.join("ludusavi")).unwrap();
    let mut c = Ludu::read(&d.join("ludusavi")).unwrap();
    c.set_cloud_left(true, &["steam".into(), "uplay".into()]);
    let about = |l: &[&str]| Entry {
        clouds: l.iter().map(|x| x.to_string()).collect(),
        ..Default::default()
    };
    assert!(left_to_cloud(&c, "steam", &about(&["epic", "steam"])));
    assert!(left_to_cloud(&c, "ubisoft", &about(&["uplay"])));
    // the store has no cloud for this game; the user does not trust that one; the game is from another store, or from none
    assert!(!left_to_cloud(&c, "steam", &about(&["epic"])));
    assert!(!left_to_cloud(&c, "egs", &about(&["epic"])));
    assert!(!left_to_cloud(&c, "gog", &about(&["steam"])));
    assert!(!left_to_cloud(&c, BY_HAND, &about(&["steam"])));
    c.set_cloud_left(false, &["steam".into()]);
    assert!(!left_to_cloud(&c, "steam", &about(&["steam"])));
}
