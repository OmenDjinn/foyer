//! Ludusavi's list of games that are left out: whose name and whose title stand in it. Ludusavi itself is never started here,
//! what it would answer is given.
use super::*;
use crate::live::captures::tests::{Rig, rig_on};
use crate::live::unlocks::tests::game;

/// A library with games of these names (their slugs: game-1, game-2, ...), and a list with these.
fn rig(names: &[&str], left: &[&str]) -> Rig {
    rig_by("no-such-program", names, left)
}
fn rig_by(program: &str, names: &[&str], left: &[&str]) -> Rig {
    let r = rig_on("_golden-api144");
    let d = |n: &str| r.tmp.path().join(n);
    *r.live.rows.borrow_mut() = (names.iter().zip(1..))
        .map(|(name, id)| Row {
            name: name.to_string(),
            ..game(id, 0, false, false)
        })
        .collect();
    std::fs::create_dir_all(d("ludusavi")).unwrap();
    *r.live.saves.ludu.borrow_mut() = Some(d("ludusavi"));
    let cfg = Cfg {
        program: lco_media::saves::Program {
            path: d(program),
            first: vec![],
        },
        settings: d("saves.toml"),
        data: d("data"),
        roots: r.live.disk_roots(),
        ludu: Some(d("ludusavi")),
    };
    r.live.saves.cfg.set(cfg);
    let left: Vec<String> = left.iter().map(|x| x.to_string()).collect();
    r.live.ludu_change(|c| c.set_ignored_games(&left));
    r
}

impl Rig {
    fn left(&self) -> Vec<String> {
        self.live.ludu().unwrap().ignored_games()
    }
    /// Ludusavi's answer about the first games of the library
    fn answer(&self, titles: &[&str], other: bool) {
        let games: Vec<Game> = (1..=titles.len())
            .map(|k| self.live.saves_game(&k.to_string()).unwrap())
            .collect();
        let titles: Vec<String> = titles.iter().map(|t| t.to_string()).collect();
        self.live.ludu_named(&games, &titles, other);
    }
    fn stored(&self) -> Vec<(String, String)> {
        self.live.saves_settings().titles.into_iter().collect()
    }
    /// The user ticks (or unticks) the row with this title.
    fn tick(&self, title: &str) {
        let c = self.live.ludu().unwrap();
        let (l, _) = self.live.ludu_games(&c);
        let i = l.iter().position(|x| x.0 == title).unwrap();
        self.live.saves_check("saves-ignored", i);
    }
}

#[test]
fn every_game_of_a_name_that_was_left_out_stays_left_out() {
    let r = rig(&["Same", "Same", "Blue"], &["Zebra", "Same", "Blue"]);
    r.answer(&["Same (2001)", "Same (2023)"], false);
    assert_eq!(r.left(), ["Zebra", "Same (2001)", "Same (2023)", "Blue"]);
    let title = |g: &str, t: &str| (g.to_string(), t.to_string());
    assert_eq!(
        r.stored(),
        [
            title("game-1", "Same (2001)"),
            title("game-2", "Same (2023)")
        ]
    );
    // the same answer again changes nothing
    r.answer(&["Same (2001)", "Same (2023)"], false);
    assert_eq!(r.left(), ["Zebra", "Same (2001)", "Same (2023)", "Blue"]);
}

#[test]
fn the_name_stays_for_a_game_ludusavi_does_not_know() {
    let r = rig(&["Same", "Same"], &["Same", "Blue"]);
    r.answer(&["Same (2001)", ""], true);
    assert_eq!(r.left(), ["Same", "Blue", "Same (2001)"]);
    assert_eq!(r.stored().len(), 1);
    // one it does not know at all: nothing is written
    let r = rig(&["Homemade"], &["Homemade"]);
    r.answer(&[""], true);
    assert_eq!(r.left(), ["Homemade"]);
    assert!(r.stored().is_empty());
}

/// "Resident Evil 4" is the game of 2005 for Ludusavi, and the name the library has for the one of 2023.
#[test]
fn the_entry_of_another_game_is_never_touched() {
    let r = rig(&["Evil 4"], &["Evil 4"]);
    r.answer(&["Evil 4 (2023)"], true);
    assert_eq!(r.left(), ["Evil 4", "Evil 4 (2023)"]);
    r.tick("Evil 4 (2023)");
    assert_eq!(r.left(), ["Evil 4"]);
    r.tick("Evil 4 (2023)");
    assert_eq!(r.left(), ["Evil 4", "Evil 4 (2023)"]);
    // its title is known: there is nothing to ask, and no answer takes the other one out
    assert!(r.live.saves.asker.borrow().is_none());
}

#[test]
fn an_answer_that_comes_after_the_untick_adds_nothing() {
    let r = rig(&["Same"], &["Blue"]);
    r.answer(&["Same (2001)"], false);
    assert_eq!(r.left(), ["Blue"]);
    assert_eq!(r.stored().len(), 1);
}

const OWN: &str = "backup:\n  path: /b\n  retention:\n    full: 3\n    differential: 1\ncloud:\n  remote:\n    googleDrive:\n      id: x\n  synchronize: true\n";

impl Rig {
    /// Ludusavi's own settings, and Foyer's.
    fn own(&self, ludusavi: &str, foyer: &str) {
        let d = |n: &str| self.tmp.path().join(n);
        std::fs::write(d("ludusavi/config.yaml"), ludusavi).unwrap();
        std::fs::write(d("saves.toml"), foyer).unwrap();
    }
    /// The rows of the page about where and how many, and their values.
    fn page(&self) -> Vec<(String, String)> {
        self.page_of("saves-backup")
    }
    fn page_of(&self, page: &str) -> Vec<(String, String)> {
        let rows = self.live.saves_page(page).into_iter();
        rows.map(|v| (text(&field(&v, "id")), text(&field(&v, "text"))))
            .collect()
    }
    fn of(&self, id: &str) -> Option<String> {
        self.page().into_iter().find(|r| r.0 == id).map(|r| r.1)
    }
    /// The value of a row of the page "Left out of backups"; "": there is no such row.
    fn out(&self, id: &str) -> String {
        let l = self.page_of("saves-games").into_iter();
        l.filter(|r| r.0 == id).map(|r| r.1).collect()
    }
    /// The checks of a row there: the name of each, whether it is checked, whether it can be changed, and what is said of it.
    fn list(&self, id: &str) -> Vec<(String, bool, bool, String)> {
        let l = self.live.saves_page("saves-games").into_iter();
        let mut l = l.filter(|v| text(&field(v, "id")) == id);
        let Some(Value::Model(m)) = l.next().map(|v| field(&v, "choices")) else {
            return vec![];
        };
        let is = |v: &Value, k: &str| field(v, k) == b(true);
        slint::Model::iter(&m)
            .map(|v| {
                let t = |k: &str| text(&field(&v, k));
                (
                    t("label"),
                    is(&v, "checked"),
                    is(&v, "enabled"),
                    t("detail"),
                )
            })
            .collect()
    }
    /// The names of those that are checked.
    fn checked(&self, id: &str) -> Vec<String> {
        let l = self.list(id).into_iter().filter(|x| x.1);
        l.map(|x| x.0).collect()
    }
    /// A on the one with this name.
    fn check(&self, id: &str, name: &str) {
        let i = self.list(id).iter().position(|x| x.0 == name);
        self.live
            .saves_check(id, i.unwrap_or_else(|| panic!("no {name}")));
    }
    /// The notice that is on the screen, which is taken away; "": none is.
    fn toast(&self) -> String {
        let Value::Model(m) = self.get("Toasts", "items") else {
            return String::new();
        };
        let text = slint::Model::iter(&m).next().and_then(|t| match t {
            Value::Struct(t) => t.get_field("text").cloned(),
            _ => None,
        });
        self.live.put("Toasts", "items", rows(vec![]));
        match text {
            Some(Value::String(t)) => t.to_string(),
            _ => String::new(),
        }
    }
    fn making(&self) -> lco_media::ludusavi::Making {
        self.live.ludu().unwrap().making()
    }
}

/// In Ludusavi's own folder Ludusavi's own settings say how many are kept, in its window and here: the page changes those.
#[test]
fn how_many_are_kept_with_ludusavis_own_is_changed_in_its_settings() {
    let r = rig(&["Same"], &[]);
    r.own(OWN, "on = true\nplace = \"console\"\nfull = 9\n");
    assert_eq!(r.of("saves-full").as_deref(), Some("9"));
    r.live.saves_place(1);
    let set = r.live.saves_settings();
    // its cloud goes with its folder
    assert_eq!((set.place.as_str(), set.full), ("ludusavi", 9));
    assert!(r.live.saves_in_cloud());
    assert_eq!(r.of("saves-full").as_deref(), Some("3"));
    assert_eq!(r.of("saves-small").as_deref(), Some("1"));
    assert_eq!(r.of("saves-level"), None);

    r.live.saves_step("saves-full", 1.0);
    r.live.saves_step("saves-small", -1.0);
    assert_eq!((r.making().full, r.making().small), (4, 0));
    r.live.saves_choose("saves-format", 1);
    assert_eq!(r.of("saves-level").as_deref(), Some("6"));
    r.live.saves_step("saves-level", 1.0);
    r.live.saves_choose("saves-compression", 3);
    let m = r.making();
    assert_eq!((m.zip, m.compression.as_str(), m.level), (true, "zstd", 10));
    r.live.saves_choose("saves-compression", 1);
    assert_eq!(r.making().level, 7);
    assert_eq!(
        r.live.saves_summary("saves-backup"),
        "Where Ludusavi keeps its own, 4 of each game, as zip files"
    );
    // the page of the backups counts with it too
    assert_eq!(r.live.saves_counted().unwrap().full, 4);
    // the rest of its settings is as it was, and Foyer's own numbers are kept for the other places
    assert_eq!(r.live.ludu().unwrap().cloud().remote, "Google Drive");
    let set = r.live.saves_settings();
    assert_eq!((set.full, set.small, set.zip), (9, 0, false));
    r.live.saves_place(0);
    r.live.saves_step("saves-full", 1.0);
    assert_eq!(r.live.saves_settings().full, 10);
    assert_eq!(r.making().full, 4);
}

/// Its window takes up to 255: one press here does not throw most of them away.
#[test]
fn more_backups_than_the_page_offers_are_kept() {
    let r = rig(&["Same"], &[]);
    let many = OWN.replace("full: 3", "full: 120");
    r.own(&many, "place = \"ludusavi\"\n");
    r.live.saves_step("saves-full", 1.0);
    assert_eq!(r.making().full, 120);
    r.live.saves_step("saves-full", -1.0);
    assert_eq!(r.making().full, 119);
}

/// With one, as Ludusavi has it when nobody said it, the next backup would take the only older one away.
#[test]
fn as_many_are_kept_with_ludusavis_own_as_here_when_nobody_said_it_there() {
    let r = rig(&["Same"], &[]);
    let usual = OWN.replace(
        "full: 3\n    differential: 1",
        "full: 1\n    differential: 0",
    );
    r.own(&usual, "place = \"console\"\nfull = 7\n");
    r.live.saves_place(1);
    assert_eq!((r.making().full, r.making().small), (7, 0));
    // one, because the user says so
    r.live.saves_step("saves-full", -6.0);
    r.live.saves_place(1);
    assert_eq!(r.making().full, 1);
}

/// Whether they go to the cloud is as Ludusavi has it, until the user says it here.
#[test]
fn the_cloud_is_as_ludusavi_has_it_or_as_it_was_said_here() {
    let r = rig(&["Same"], &[]);
    let off = OWN.replace("synchronize: true", "synchronize: false");
    // (a file of an older Foyer, which always had that word in it)
    r.own(&off, "place = \"console\"\ncloud = true\n");
    r.live.saves_place(1);
    assert_eq!(r.toast(), "");
    assert!(!r.live.saves_in_cloud());
    let ludusavi = |t: &str| {
        let file = r.tmp.path().join("ludusavi/config.yaml");
        std::fs::write(file, t).unwrap();
    };
    // it is switched on there, and off again
    ludusavi(OWN);
    assert!(r.live.saves_in_cloud());
    ludusavi(&off);
    assert!(!r.live.saves_in_cloud());
    // it is said here: that stays, whatever is said there, and also when the folder is chosen again
    ludusavi(OWN);
    r.live.saves_choose("saves-cloud", 0);
    for i in [1, 0, 1] {
        r.live.saves_place(i);
        assert!(!r.live.saves_in_cloud());
        assert_eq!(r.toast(), "");
    }
    ludusavi(&off);
    r.live.saves_choose("saves-cloud", 1);
    assert!(r.live.saves_in_cloud());
    // whoever comes to that folder is told of it once
    r.live.saves_place(0);
    assert!(!r.live.saves_in_cloud());
    r.live.saves_place(1);
    assert_eq!(r.toast(), "New backups go to Google Drive too.");
}

/// Its window keeps its settings in mind and writes them as a whole.
#[test]
fn nothing_is_changed_in_ludusavis_settings_while_its_window_is_open() {
    let r = rig(&["Same"], &["Same"]);
    let usual = OWN.replace(
        "full: 3\n    differential: 1",
        "full: 1\n    differential: 0",
    );
    r.own(&usual, "place = \"console\"\n");
    let mut c = r.live.ludu().unwrap();
    c.set_ignored_games(&["Same".into()]);
    c.write().unwrap();
    let file = c.file().to_path_buf();
    let had = std::fs::read_to_string(&file).unwrap();
    let window = std::process::Command::new("sleep").arg("60").spawn();
    *r.live.saves.gui.borrow_mut() = Some(window.unwrap());
    let stays = |what: &str| {
        assert_eq!(std::fs::read_to_string(&file).unwrap(), had, "{what}");
        assert!(r.toast().starts_with("Close Ludusavi first"), "{what}");
    };
    r.live.saves_choose("saves-shots", 1);
    stays("a switch");
    r.tick("Same");
    stays("a game");
    r.live.saves_place(1);
    stays("the folder");
    assert_eq!(r.live.saves_settings().place, "console");
    // what is typed is refused where it was typed
    let said = r.live.saves_typed("ludu-path-add", "/games/x").unwrap();
    assert!(said.is_err_and(|e| e.starts_with("Close Ludusavi first")));
    // a title that Ludusavi gives a game meanwhile is asked for again another time
    r.answer(&["Same (2001)"], false);
    assert!(r.stored().is_empty());
    assert_eq!(r.left(), ["Same"]);

    let window = r.live.saves.gui.borrow_mut().take();
    let mut window = window.unwrap();
    window.kill().unwrap();
    window.wait().unwrap();
    *r.live.saves.gui.borrow_mut() = Some(window);
    r.answer(&["Same (2001)"], false);
    assert_eq!(r.left(), ["Same (2001)"]);
    r.live.saves_place(1);
    assert_eq!(
        (r.live.saves_settings().place.as_str(), r.making().full),
        ("ludusavi", 5)
    );
}

/// The same for a window that was opened from the desktop.
#[test]
fn a_window_that_was_not_opened_here_counts_too() {
    let r = rig(&["Same"], &["Same"]);
    let run = r.tmp.path().join("run");
    std::fs::create_dir_all(&run).unwrap();
    *r.live.saves.runtime.borrow_mut() = Some(run.clone());
    let socket = run.join("ludusavi-gui-0a1b.sock");
    let window = std::os::unix::net::UnixListener::bind(&socket).unwrap();
    r.tick("Same");
    assert!(
        r.toast()
            .starts_with("Close Ludusavi first (also in the system tray)")
    );
    assert_eq!(r.left(), ["Same"]);
    // an answer that cannot be written now is asked for again
    r.live.saves.titled.set(true);
    r.answer(&["Same (2001)"], false);
    assert!(r.stored().is_empty() && !r.live.saves.titled.get());
    drop(window);
    // (another test that starts a program at this very moment has a copy of it for an instant)
    let at = std::time::Instant::now();
    while std::os::unix::net::UnixStream::connect(&socket).is_ok() {
        assert!(at.elapsed().as_secs() < 10, "somebody listens there");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    r.tick("Same");
    assert!(r.left().is_empty());
}

/// Settings nobody can read are left as they are, and the page says so.
#[test]
fn settings_of_ludusavi_that_cannot_be_read_are_not_changed() {
    let r = rig(&["Same"], &[]);
    r.own("backup: [", "place = \"ludusavi\"\nfull = 9\n");
    let ids: Vec<String> = r.page().into_iter().map(|x| x.0).collect();
    assert_eq!(ids, ["saves-place"]);
    assert_eq!(
        r.live.saves_summary("saves-backup"),
        "Where Ludusavi keeps its own"
    );
    r.live.saves_step("saves-full", 1.0);
    r.live.saves_flag("saves-zip", true);
    let file = r.tmp.path().join("ludusavi/config.yaml");
    assert_eq!(std::fs::read_to_string(file).unwrap(), "backup: [");
    assert_eq!(r.live.saves_settings().full, 9);
}

/// Two Steam games, one of them there twice, one added to Steam by hand, one from GOG, one on a disc, and a hidden one from Steam.
fn shops(program: &str) -> Rig {
    let r = rig_by(
        program,
        &["Sun", "Moon", "Moon", "Hand", "Disc", "Secret"],
        &[],
    );
    for (row, (runner, service, appid)) in r.live.rows.borrow_mut().iter_mut().zip([
        ("steam", "steam", "10"),
        ("steam", "", "20"),
        ("wine", "gog", "x"),
        ("steam", "", "2147483655"),
        ("wine", "", ""),
        ("steam", "steam", "30"),
    ]) {
        (row.runner, row.service, row.appid) = (runner.into(), service.into(), appid.into());
        row.hidden = row.name == "Secret";
    }
    r.own("backup: {path: /b}\n", "on = true\n");
    r
}
/// Everything that is in the sections about platforms and single games.
fn all_words(r: &Rig) -> String {
    let l = r.live.saves_page("saves-games").into_iter();
    let l = l.take_while(|v| text(&field(v, "id")) != "saves-else");
    let l: Vec<String> = l
        .map(|v| format!("{} {}", text(&field(&v, "text")), text(&field(&v, "help"))))
        .collect();
    l.concat()
        + &["saves-platforms", "saves-anyway", "saves-ignored"]
            .map(|id| format!("{:?}", r.list(id)))
            .concat()
}

/// "Leave out all games from Steam, GOG or whatever else", with exceptions. Any other Ludusavi knows nothing of that: it stands in the
/// console's own settings.
#[test]
fn whole_platforms_are_left_out() {
    let r = shops("ludusavi");
    let own = r.live.ludu().unwrap();
    let own = std::fs::read_to_string(own.file()).unwrap();
    assert_eq!(r.out("saves-platforms"), "None");
    // what the library has comes first, then every other store
    let l = r.list("saves-platforms");
    let names: Vec<&str> = l.iter().map(|x| x.0.as_str()).collect();
    assert_eq!(
        names[..4],
        ["Steam", "GOG", "Added to Steam by hand", "Wine"]
    );
    for n in ["Epic Games", "EA", "Ubisoft", "Battle.net", "itch.io"] {
        assert!(names[4..].contains(&n), "{names:?}");
    }
    assert_eq!(names.len(), 11);
    // (the hidden one is not told of)
    let about: Vec<&str> = l[..4].iter().map(|x| x.3.as_str()).collect();
    assert_eq!(
        about,
        [
            "2 games, not counting those added by hand.",
            "1 game in your library.",
            "1 game. Steam Cloud keeps nothing of these.",
            "1 game that runs with Wine, from no store."
        ]
    );
    assert_eq!(l[4].3, "No game shown in your library is from there.");
    assert!(r.list("saves-anyway").is_empty(), "nothing is left out");

    r.check("saves-platforms", "Steam");
    assert_eq!(r.toast(), "");
    assert_eq!(r.out("saves-platforms"), "Steam");
    assert_eq!(r.live.saves_settings().out, ["steam".to_string()].into());
    assert_eq!(r.live.saves_summary("saves-games"), "Steam games");
    assert_eq!(r.out("saves-anyway"), "None");
    let l = r.list("saves-anyway");
    let names: Vec<&str> = l.iter().map(|x| x.0.as_str()).collect();
    // (the other copy of "Moon" is from GOG: it is backed up, and there is nothing to choose)
    assert_eq!(names, ["Sun"]);
    assert!(all_words(&r).contains("A hidden game is not in this list."));
    assert_eq!(l[0].3, "Steam games are left out.");
    // they stand as left out in the list of single games too, where that cannot be changed
    let l = r.list("saves-ignored");
    let one = |n: &str| l.iter().find(|x| x.0 == n).unwrap();
    let x = one("Sun");
    assert!(x.1 && !x.2, "{x:?}");
    assert_eq!(x.3, "Steam games are left out.");
    assert!(!l.iter().any(|x| x.0 == "Secret"), "{l:?}");
    // (the copy from GOG is backed up)
    assert!(!one("Moon").1 && one("Moon").2);
    r.check("saves-ignored", "Sun");
    assert!(r.toast().contains("Back up all the same"));
    assert!(r.left().is_empty());
    // the others can be left out by themselves
    r.check("saves-ignored", "Disc");
    assert_eq!(r.left(), ["Disc"]);
    r.check("saves-ignored", "Disc");

    // one is backed up all the same, and taken back again
    r.check("saves-anyway", "Sun");
    assert_eq!(r.out("saves-anyway"), "1 game");
    assert_eq!(r.live.saves_settings().but, ["Sun".to_string()].into());
    assert_eq!(r.list("saves-anyway")[0].3, "It is backed up all the same.");
    // (that counts for its platform: what is left to the store's cloud stays there)
    r.own(
        "backup: {path: /b, filter: {cloud: {exclude: true, steam: true}}}\n",
        &std::fs::read_to_string(&r.live.saves_cfg().unwrap().settings).unwrap(),
    );
    let l = r.list("saves-anyway");
    assert_eq!(l[0].3, "It is backed up, unless its store keeps its saves.");
    assert!(all_words(&r).contains("is still left to it."));
    r.own(
        "backup: {path: /b, filter: {cloud: {exclude: true, gog: true}}}\n",
        &std::fs::read_to_string(&r.live.saves_cfg().unwrap().settings).unwrap(),
    );
    assert_eq!(r.list("saves-anyway")[0].3, "It is backed up all the same.");
    assert!(!all_words(&r).contains("is still left to it."));
    r.own(
        "backup: {path: /b}\n",
        &std::fs::read_to_string(&r.live.saves_cfg().unwrap().settings).unwrap(),
    );
    let l = r.list("saves-ignored");
    let sun = l.iter().find(|x| x.0 == "Sun").unwrap();
    assert!(!sun.1 && sun.2, "{sun:?}");
    r.check("saves-anyway", "Sun");
    assert!(r.live.saves_settings().but.is_empty());

    // more of them
    for p in ["Wine", "Added to Steam by hand"] {
        r.check("saves-platforms", p);
    }
    assert_eq!(
        r.out("saves-platforms"),
        "Steam, Added to Steam by hand, Wine"
    );
    assert_eq!(r.live.saves_summary("saves-games"), "all from 3 platforms");
    let names: Vec<String> = r.list("saves-anyway").into_iter().map(|x| x.0).collect();
    assert_eq!(names, ["Disc", "Hand", "Sun"]);
    r.check("saves-platforms", "Steam");
    assert_eq!(
        r.checked("saves-platforms"),
        ["Added to Steam by hand", "Wine"]
    );
    let now = r.live.ludu().unwrap();
    // (the list of single games was written once, and is empty again)
    let now = std::fs::read_to_string(now.file()).unwrap();
    assert!(!now.contains("stores") && !own.contains("stores"));
    assert!(!all_words(&r).contains("Secret"));
}

/// A hidden game is counted, and named nowhere: it may have been left out before it was hidden, or in Ludusavi's own window, by its title.
#[test]
fn a_hidden_game_is_not_in_the_list_of_single_games() {
    let r = shops("ludusavi");
    let names = |r: &Rig| -> Vec<String> {
        let l = r.list("saves-ignored").into_iter();
        l.map(|x| x.0).collect()
    };
    assert_eq!(names(&r), ["Disc", "Hand", "Moon", "Sun"]);
    r.own(
        "backup: {path: /b, ignoredGames: [Secret, Far away, Disc]}\n",
        "on = true\n",
    );
    assert!(all_words(&r).contains("only when you ask. A hidden game is not in this list."));
    assert_eq!(r.out("saves-ignored"), "3 games");
    // until it is known what Ludusavi calls the hidden one, any of the others could be that
    assert_eq!(names(&r), ["Disc", "Hand", "Moon", "Sun"]);
    r.told(&["Sun", "Moon", "Moon", "Hand", "Disc", "Secret (1999)"]);
    assert_eq!(names(&r), ["Disc", "Hand", "Moon", "Sun", "Far away"]);
    r.own(
        "backup: {path: /b, ignoredGames: [secret (1999), Far away, Disc]}\n",
        "on = true\n",
    );
    assert_eq!(names(&r), ["Disc", "Hand", "Moon", "Sun", "Far away"]);
    assert_eq!(r.checked("saves-ignored"), ["Disc", "Far away"]);
    // what is checked is what stands there
    r.check("saves-ignored", "Far away");
    r.check("saves-ignored", "Moon");
    assert_eq!(r.left(), ["secret (1999)", "Disc", "Moon"]);
    // one that is there twice and hidden once is no secret
    for row in r.live.rows.borrow_mut().iter_mut() {
        row.hidden |= row.name == "Moon" && row.runner == "wine";
    }
    assert_eq!(names(&r), ["Disc", "Hand", "Moon", "Sun"]);
    assert!(all_words(&r).contains("only when you ask. A hidden game is not in this list."));
}

/// Our build has a switch for each store in its own window: both show the same.
#[test]
fn with_our_ludusavi_the_stores_stand_in_its_settings() {
    let r = shops("ludusavi-smartsync");
    let there = |r: &Rig| r.live.ludu().unwrap().stores_out();
    let l = |x: &[&str]| x.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    for p in ["Steam", "Epic Games", "Wine"] {
        r.check("saves-platforms", p);
    }
    assert_eq!(there(&r).0, l(&["epic", "steam"]));
    assert_eq!(r.live.saves_settings().out, ["wine".to_string()].into());
    assert_eq!(
        r.checked("saves-platforms"),
        ["Steam", "Wine", "Epic Games"]
    );
    // the exceptions go where their platform stands
    r.check("saves-anyway", "Sun");
    r.check("saves-anyway", "Disc");
    assert_eq!(there(&r).1, l(&["Sun"]));
    assert_eq!(r.live.saves_settings().but, ["Disc".to_string()].into());
    assert_eq!(r.checked("saves-anyway"), ["Disc", "Sun"]);
    // Ludusavi says what it calls that game: the exception goes by that from now on
    r.answer(&["Sun (1999)"], false);
    assert_eq!(there(&r).1, l(&["Sun (1999)"]));
    assert_eq!(r.checked("saves-anyway"), ["Disc", "Sun"]);
    r.check("saves-anyway", "Sun");
    r.check("saves-anyway", "Disc");
    assert!(there(&r).1.is_empty() && r.live.saves_settings().but.is_empty());

    // somebody changed it in its window: a store, a game that is not in the library, and the hidden one
    let mut c = r.live.ludu().unwrap();
    c.set_stores_out(l(&["gog", "steam"]), l(&["Far away", "Secret", "Moon"]));
    c.write().unwrap();
    assert_eq!(r.checked("saves-platforms"), ["Steam", "GOG", "Wine"]);
    // (while it was not said what Ludusavi calls the hidden one, the first of these could be that)
    assert_eq!(r.checked("saves-anyway"), ["Moon"]);
    r.told(&["Sun (1999)", "Moon", "Moon", "", "Disc", "Secret"]);
    assert_eq!(r.checked("saves-anyway"), ["Moon", "Far away"]);
    assert!(!all_words(&r).contains("Secret"));
    r.check("saves-anyway", "Far away");
    assert_eq!(there(&r).1, l(&["Moon", "Secret"]));

    // a game that was left out by itself is not any more when it is to be backed up all the same
    let mut c = r.live.ludu().unwrap();
    c.set_ignored_games(&l(&["Hand", "Disc"]));
    c.write().unwrap();
    r.check("saves-anyway", "Disc");
    assert_eq!(r.left(), ["Hand"]);
    assert_eq!(r.checked("saves-anyway"), ["Disc", "Moon"]);

    // while its window is open nothing is changed there
    let window = std::process::Command::new("sleep").arg("60").spawn();
    *r.live.saves.gui.borrow_mut() = Some(window.unwrap());
    let had = there(&r);
    r.check("saves-platforms", "Steam");
    assert!(r.toast().starts_with("Close Ludusavi first"));
    assert_eq!(there(&r), had);
    // what it has no word for is the console's own
    r.check("saves-platforms", "Wine");
    assert_eq!(r.toast(), "");
    assert!(r.live.saves_settings().out.is_empty());
    let mut window = r.live.saves.gui.borrow_mut().take().unwrap();
    window.kill().unwrap();
    window.wait().unwrap();
}

impl Rig {
    /// What Ludusavi calls all games of the library, one after the other.
    fn told(&self, titles: &[&str]) {
        let l = titles.iter().zip(1..);
        let l = l.map(|(t, k)| (k.to_string(), t.to_string())).collect();
        self.live.saves_said(Said::Names(Ok(l)));
    }
    /// The games whose titles were asked for at once, and how often.
    fn names_asked(&self) -> Vec<usize> {
        let l = self.live.saves.jobs.borrow();
        let l = l.iter().filter_map(|j| match j {
            Job::Names(l) => Some(l.len()),
            _ => None,
        });
        l.collect()
    }
}

/// In Ludusavi's window a game goes by its title there. The library may write that another way, and shows it as the same game.
#[test]
fn what_was_chosen_in_ludusavis_window_is_found_under_its_name_here() {
    let r = shops("ludusavi-smartsync");
    let l = |x: &[&str]| x.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let there = |r: &Rig| {
        let c = r.live.ludu().unwrap();
        (c.stores_out().1, c.ignored_games())
    };
    let mut c = r.live.ludu().unwrap();
    c.set_stores_out(l(&["steam"]), l(&["Sun"]));
    c.write().unwrap();
    // all that stands there is known by its name: nothing is asked
    r.live.saves_ask_names();
    assert!(r.names_asked().is_empty());
    let mut c = r.live.ludu().unwrap();
    c.set_stores_out(l(&["steam"]), l(&["Sun: Reborn", "Hidden: Zero"]));
    c.set_ignored_games(&l(&["Disc (1999)"]));
    c.write().unwrap();
    r.live.saves_ask_names();
    assert_eq!(r.names_asked(), [6]);
    // until the answer is there no game is told of that could be the hidden one
    assert_eq!(r.list("saves-anyway").len(), 1);
    assert!(r.checked("saves-anyway").is_empty());
    r.told(&[
        "Sun: Reborn",
        "Moon",
        "Moon",
        "Hand",
        "Disc (1999)",
        "Hidden: Zero",
    ]);
    assert_eq!(r.checked("saves-anyway"), ["Sun"]);
    assert!(!all_words(&r).contains("Hidden: Zero"));
    let single = |n: &str| {
        let l = r.list("saves-ignored").into_iter();
        l.filter(|x| x.0 == n)
            .map(|x| (x.1, x.2))
            .collect::<Vec<_>>()
    };
    // (once each, and not a second time by the title)
    assert_eq!(single("Disc"), [(true, true)]);
    assert!(single("Disc (1999)").is_empty());
    assert_eq!(single("Sun"), [(false, true)]);
    r.live.saves_ask_names();
    assert_eq!(r.names_asked(), [6], "nothing is left to be asked");
    // and it is changed where it stands
    r.check("saves-anyway", "Sun");
    r.check("saves-ignored", "Disc");
    assert_eq!(there(&r), (l(&["Hidden: Zero"]), l(&[])));
    r.check("saves-anyway", "Sun");
    assert_eq!(there(&r).0, l(&["Hidden: Zero", "Sun: Reborn"]));

    // the page of the backups keeps the titles from one start to the next: they are known at once
    let r = shops("ludusavi-smartsync");
    let kept = "{\"titles\": {\"1\": \"Sun: Reborn\", \"6\": \"Hidden: Zero\", \"5\": \"\"}, \"seen\": {}, \"folder\": \"/f\"}";
    let file = r.tmp.path().join("data/saves-page.json");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, kept).unwrap();
    let mut c = r.live.ludu().unwrap();
    c.set_stores_out(l(&["steam"]), l(&["Sun: Reborn", "Hidden: Zero"]));
    c.write().unwrap();
    assert_eq!(r.checked("saves-anyway"), ["Sun"]);
    r.live.saves_ask_names();
    assert!(r.names_asked().is_empty());
    // an answer to the settings does not write over what that page knows
    r.told(&["Sun: Reborn", "", "", "", "", "Hidden: Zero"]);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), kept);
}

/// "Back up all the same" says what is so: a game that was left out by itself after that is not backed up.
#[test]
fn a_game_that_is_left_out_by_itself_is_not_backed_up_all_the_same() {
    for program in ["ludusavi", "ludusavi-smartsync"] {
        let r = shops(program);
        r.check("saves-platforms", "Steam");
        r.check("saves-anyway", "Sun");
        assert_eq!(r.out("saves-anyway"), "1 game");
        r.check("saves-ignored", "Sun");
        assert_eq!((r.toast().as_str(), r.left()), ("", vec!["Sun".into()]));
        assert_eq!(r.out("saves-anyway"), "None");
        // chosen again it is not left out by itself any more, and the choice stands where it is read
        r.check("saves-anyway", "Sun");
        assert!(r.left().is_empty());
        assert_eq!(r.checked("saves-anyway"), ["Sun"]);
        let (rule, set) = (r.live.saves_rule(), r.live.saves_settings());
        let sun = r.live.saves_game("1").unwrap();
        assert!(!rule.takes("steam", &sun, "Sun", &set), "{program}");
        let there = r.live.ludu().unwrap().stores_out();
        assert_eq!(there.1.is_empty(), program == "ludusavi", "{there:?}");
        r.check("saves-anyway", "Sun");
        assert_eq!(r.out("saves-anyway"), "None");
        assert!(r.live.saves_rule().but.is_empty(), "{program}");
    }
}

/// One game from two stores, one of which is left out: it is backed up whichever copy was played, and nothing says otherwise.
#[test]
fn a_game_from_two_stores_is_left_out_only_with_both() {
    let r = shops("ludusavi");
    let why = |r: &Rig, key: &str| r.live.saves_why_out(key).unwrap_or_default();
    r.check("saves-platforms", "Steam");
    assert_eq!((why(&r, "2"), why(&r, "3")), (String::new(), String::new()));
    assert_eq!(why(&r, "1"), "Steam games are left out");
    // when it is closed the whole library goes along: only Ludusavi can say which of the games are the same one
    r.live.saves_after(&["2".into()]);
    r.live.saves_after(&[]);
    let jobs = r.live.saves.jobs.take();
    let [Job::After(g, l)] = &jobs[..] else {
        panic!("{jobs:?}");
    };
    assert_eq!((g.key.as_str(), l.len()), ("2", 6));
    r.check("saves-platforms", "GOG");
    assert_eq!(why(&r, "2"), "Steam games are left out");
    assert_eq!(why(&r, "3"), "GOG games are left out");
    let l: Vec<String> = r.list("saves-anyway").into_iter().map(|x| x.0).collect();
    assert_eq!(l, ["Moon", "Sun"]);
    // two games that only share their name
    r.check("saves-platforms", "GOG");
    r.told(&["Sun", "Moon (1998)", "Moon (2024)", "", "", ""]);
    assert_eq!(why(&r, "2"), "Steam games are left out");
    assert_eq!(why(&r, "3"), "");
}

/// Whoever looks for a game's backups in its menu is told why there are no new ones.
#[test]
fn the_menu_of_a_game_says_that_it_is_left_out() {
    let r = shops("ludusavi");
    let rows = |r: &Rig, key: &str| -> Vec<String> {
        assert!(r.live.saves_menu(key));
        match r.get("Actions", "menu") {
            Value::Model(m) => slint::Model::iter(&m)
                .map(|v| text(&field(&v, "label")))
                .collect(),
            v => panic!("{v:?}"),
        }
    };
    assert_eq!(rows(&r, "1"), ["Back up now", "Looking for backups..."]);
    r.check("saves-platforms", "Steam");
    r.check("saves-ignored", "Disc");
    assert_eq!(
        rows(&r, "1"),
        [
            "Back up now",
            "Steam games are left out",
            "Looking for backups..."
        ]
    );
    assert_eq!(rows(&r, "5")[1], "This game is left out");
    assert_eq!(rows(&r, "4")[1], "Looking for backups...");
    r.check("saves-anyway", "Sun");
    assert_eq!(rows(&r, "1")[1], "Looking for backups...");
}

/// "Last backup" is one that was made: one that found no saves, or was called off before the first game, is none.
#[test]
fn a_backup_that_found_nothing_is_not_the_last_backup() {
    let r = rig(&["Alpha", "Beta"], &[]);
    r.own("roots: []\n", "on = true\n");
    r.live.rows.borrow_mut()[1].hidden = true;
    let l = &r.live;
    let last = |j: Job, out: Result<&str, &str>| {
        l.saves_said(Said::Done(j, out.map(Into::into).map_err(Into::into)));
        l.saves_page("saves-home");
        let mut told = l.told.take().facts.into_iter();
        told.find(|f| f.0 == "Last backup").expect("it is told").1
    };
    let g = |k: &str| l.saves_game(k).unwrap();
    let nothing = Err("No saves were found.");
    for j in [
        Job::All(vec![]),
        Job::Several(vec![g("1")]),
        Job::BackUp(g("1")),
        Job::After(g("1"), vec![]),
    ] {
        assert!(!last(j, nothing).contains(", A"));
    }
    assert!(last(Job::BackUp(g("1")), Ok("done")).ends_with(", Alpha"));
    // that one stays the last
    assert!(last(Job::All(vec![]), nothing).ends_with(", Alpha"));
    assert!(last(Job::After(g("2"), vec![]), Ok("done")).ends_with(", A hidden game"));
    assert!(last(Job::All(vec![]), Ok("done")).ends_with(", All games"));
}

/// The extension was removed while the console runs: the pages say so, and lead to it.
#[test]
fn without_ludusavi_the_page_leads_to_its_extension() {
    let r = rig(&[], &["Evil 4"]);
    let l = &r.live;
    assert!(l.saves_there());
    l.saves_look_again();
    assert!(!l.saves_there() && l.saves.asker.borrow().is_none());
    assert_eq!(l.get("Saves", "available"), b(false));
    let row = l.saves_none().remove(0);
    assert_eq!(text(&field(&row, "kind")), "button");
    assert!(l.saves_press("saves-none"));
    assert_eq!(l.top().params, "ext:official:ludusavi");
}
