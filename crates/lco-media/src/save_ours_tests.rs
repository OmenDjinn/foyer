//! Our build of Ludusavi goes first, and going over to it loses nothing that was set. Ludusavi itself is a script here.
use super::*;
use crate::facts::disk::Roots;
use std::collections::BTreeSet;
use std::os::unix::fs::PermissionsExt;

/// A new folder for one test.
fn folder(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("lco-ours-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

struct Rig {
    tmp: PathBuf,
    cfg: Cfg,
}

impl Rig {
    /// A home folder with ours, which takes over what the Flatpak has as the real one does.
    fn new(name: &str) -> Rig {
        let tmp = folder(name);
        let home = tmp.join("home");
        let script = "#!/bin/sh\necho \"$*\" >> \"$HOME_/asked\"\nD=$HOME_/.config/ludusavi\nmkdir -p $D\n\
                      B=$HOME_/.var/app/com.github.mtkennerly.ludusavi/config/ludusavi/config.yaml\n\
                      [ -f $D/config.yaml ] || cp $B $D/config.yaml 2>/dev/null || echo 'backup: {path: ~/b}' > $D/config.yaml\n";
        let script = script.replace("$HOME_", &home.display().to_string());
        program(&home.join(".local/bin/ludusavi-smartsync"), &script);
        let cfg = Cfg {
            program: find_program("", &home).expect("ours"),
            settings: tmp.join("saves.toml"),
            data: tmp.join("data"),
            roots: Roots {
                home: home.clone(),
                configs: home.join("games"),
            },
            ludu: Some(home.join(".config/ludusavi")),
        };
        Rig { tmp, cfg }
    }
    fn home(&self) -> &Path {
        &self.cfg.roots.home
    }
    /// The Flatpak is installed, with these settings.
    fn flatpak(&self, settings: &str) {
        let h = self.home();
        std::fs::create_dir_all(h.join(".local/share/flatpak/app").join(FLATPAK)).unwrap();
        program(&h.join("bin/flatpak"), "#!/bin/sh\n");
        write(&flatpak_dir(h).join("config.yaml"), settings);
    }
    fn own(&self, settings: &str) {
        write(&self.home().join(".config/ludusavi/config.yaml"), settings);
    }
    fn go(&self) -> Settings {
        let path = self.home().join("bin");
        go_over(&self.cfg, &path.display().to_string(), None).unwrap();
        Settings::read(&self.cfg.settings)
    }
    fn ludu(&self) -> Ludu {
        Ludu::read(self.cfg.ludu.as_ref().unwrap()).unwrap()
    }
    fn asked(&self) -> usize {
        let t = std::fs::read_to_string(self.home().join("asked"));
        t.map_or(0, |t| t.lines().count())
    }
}

fn write(file: &Path, t: &str) {
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, t).unwrap();
}
fn program(file: &Path, t: &str) {
    write(file, t);
    std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn ours_goes_before_any_other() {
    let tmp = folder("first");
    let home = tmp.join("home");
    let path = format!("{}/a:{0}/b", tmp.display());
    let found = || find_program(&path, &home);
    assert_eq!(found(), None);
    // the Flatpak (the app may be there for all users too: a PC without it cannot be made up here)
    program(&tmp.join("b/flatpak"), "");
    std::fs::create_dir_all(home.join(".local/share/flatpak/app").join(FLATPAK)).unwrap();
    let p = found().unwrap();
    assert!(p.in_flatpak() && !p.is_ours());
    // then the distribution's
    program(&tmp.join("b/ludusavi"), "");
    let p = found().unwrap();
    assert_eq!(p.path, tmp.join("b/ludusavi"));
    assert!(!p.in_flatpak() && !p.is_ours());
    // then ours: in the user's own folder, and before that the one that is on the path
    program(&home.join(".local/bin/ludusavi-smartsync"), "");
    let p = found().unwrap();
    assert!(p.is_ours() && !p.in_flatpak());
    assert_eq!(p.path, home.join(".local/bin/ludusavi-smartsync"));
    program(&tmp.join("a/ludusavi-smartsync"), "");
    assert_eq!(found().unwrap().path, tmp.join("a/ludusavi-smartsync"));
    // a file that is no program is none
    let no = std::fs::Permissions::from_mode(0o644);
    std::fs::set_permissions(tmp.join("a/ludusavi-smartsync"), no).unwrap();
    assert_eq!(
        found().unwrap().path,
        home.join(".local/bin/ludusavi-smartsync")
    );
}

#[test]
fn each_one_has_its_own_folder_of_settings() {
    let tmp = folder("folders");
    let home = tmp.as_path();
    let one = |path: &str, first: &[&str]| Program {
        path: path.into(),
        first: args(first),
    };
    let boxed = one("/usr/bin/flatpak", &["run", FLATPAK]);
    let plain = one("/usr/bin/ludusavi", &[]);
    let ours = one("/usr/bin/ludusavi-smartsync", &[]);
    let of = |p: &Program| find_dir(p, home, None);
    let own = home.join(".config/ludusavi");
    assert_eq!(of(&boxed), flatpak_dir(home));
    assert_eq!((of(&plain), of(&ours)), (own.clone(), own.clone()));
    // the distribution's without settings goes by those of the Flatpak; ours never does, it takes them over
    write(&flatpak_dir(home).join("config.yaml"), "a: b");
    assert_eq!((of(&plain), of(&ours)), (flatpak_dir(home), own.clone()));
    write(&own.join("config.yaml"), "a: b");
    assert_eq!((of(&plain), of(&ours)), (own.clone(), own.clone()));
    // another place for settings
    let x = Some(home.join("x"));
    assert_eq!(find_dir(&ours, home, x), home.join("x/ludusavi"));
    assert_eq!(find_dir(&ours, home, Some("no/whole/path".into())), own);
}

/// A new PC: Ludusavi's window shows the backups, its cloud takes them along, and there is an older save to go back to.
#[test]
fn where_nothing_was_backed_up_they_are_kept_with_ludusavis_own() {
    let r = Rig::new("new");
    let s = r.go();
    assert_eq!((s.on, s.place.as_str(), s.cloud), (false, "ludusavi", None));
    assert_eq!((r.ludu().making().full, r.ludu().making().small), (5, 0));
    assert_eq!(r.ludu().backup_path(), "~/b");
    // once and never again
    assert_eq!(r.asked(), 1);
    std::fs::remove_file(r.home().join(".config/ludusavi/config.yaml")).unwrap();
    assert_eq!(r.go(), s);
    assert_eq!(r.asked(), 1);
}

/// The user had it, but never with the console.
#[test]
fn settings_that_are_there_are_left_as_they_are() {
    let own = "backup:\n  path: ~/mine\n  retention:\n    full: 2\ncloud:\n  synchronize: false\n";
    let r = Rig::new("there");
    r.own(own);
    let s = r.go();
    assert_eq!(
        (s.place.as_str(), s.cloud, s.ours),
        ("ludusavi", None, true)
    );
    let file = r.home().join(".config/ludusavi/config.yaml");
    assert_eq!(std::fs::read_to_string(file).unwrap(), own);
    // it had to be started for nothing
    assert_eq!(r.asked(), 0);
    // with the Flatpak beside it, which the console never asked, the same
    let r = Rig::new("there-too");
    r.own(own);
    r.flatpak("backup: {ignoredGames: [One]}");
    r.go();
    assert!(r.ludu().ignored_games().is_empty());
    let file = r.home().join(".config/ludusavi/config.yaml");
    assert_eq!(std::fs::read_to_string(file).unwrap(), own);
    // but what somebody added there is backed up here too
    let r = Rig::new("there-added");
    r.own(own);
    r.flatpak(
        "backup: {path: ~/other, ignoredGames: [One]}\ncustomGames:\n  - name: Two\n    files: [/two]\nroots:\n  - store: gog\n    path: /gog\n",
    );
    r.go();
    let c = r.ludu();
    assert_eq!((c.customs()[0].name.as_str(), c.roots().len()), ("Two", 1));
    assert!(c.ignored_games().is_empty());
    assert_eq!((c.backup_path(), c.making().full), ("~/mine".into(), 2));
}

/// Somebody made a slip in the console's own settings: they count as none then, and going over to ours must not write that down.
#[test]
fn settings_that_cannot_be_read_are_not_written_over() {
    let slip = "on = true\nplace = \"own\nfolder = \"/mnt/saves\"\n";
    for before in [false, true] {
        let r = Rig::new(&format!("slip-{before}"));
        r.own("backup: {path: ~/mine}\n");
        r.flatpak("customGames:\n  - name: Two\n    files: [/two]\n");
        if before {
            r.go();
        }
        let file = r.home().join(".config/ludusavi/config.yaml");
        let own = std::fs::read_to_string(&file).unwrap();
        write(&r.cfg.settings, slip);
        let path = r.home().join("bin").display().to_string();
        let e = go_over(&r.cfg, &path, None).unwrap_err();
        assert!(e.contains("saves.toml cannot be read"), "{e}");
        assert_eq!(std::fs::read_to_string(&r.cfg.settings).unwrap(), slip);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), own);
        assert_eq!(r.asked(), 0);
        // it is put right: everything goes on from there
        write(&r.cfg.settings, &slip.replace("\"own", "\"own\""));
        let s = r.go();
        assert_eq!(
            (s.on, s.ours, s.place.as_str(), s.folder.as_str()),
            (true, true, "own", "/mnt/saves")
        );
    }
}

/// Settings nobody ever changed are there too when Ludusavi was only looked at once, or when its first start was cut off.
#[test]
fn there_is_an_older_save_to_go_back_to_wherever_the_settings_come_from() {
    let one =
        "backup:\n  path: ~/ludusavi-backup\n  retention:\n    full: 1\n    differential: 0\n";
    for (name, own, boxed) in [
        ("looked-at", Some(one), None),
        ("cut-off", Some("backup:\n  path: ~/x\n"), None),
        ("flatpaks", None, Some(one)),
        ("both", Some(one), Some(one)),
    ] {
        let r = Rig::new(name);
        own.inspect(|t| r.own(t));
        boxed.inspect(|t| r.flatpak(t));
        assert_eq!(r.go().place, "ludusavi", "{name}");
        let m = r.ludu().making();
        assert_eq!((m.full, m.small), (5, 0), "{name}");
    }
    // a number that somebody chose stays, also a small one
    for t in ["{full: 2}", "{full: 1, differential: 3}", "{full: 9}"] {
        let r = Rig::new("chosen");
        r.own(&format!("backup:\n  retention: {t}\n"));
        let before = r.ludu().making();
        r.go();
        assert_eq!(r.ludu().making(), before);
    }
}

#[test]
fn the_backups_and_the_settings_of_before_stay() {
    // from the Flatpak, with backups in the console's own folder
    let r = Rig::new("before");
    r.flatpak("backup:\n  ignoredGames: [One]\n  retention:\n    full: 2\n");
    let before = Settings {
        on: true,
        after: false,
        ..Default::default()
    };
    before.keep(&r.cfg.settings).unwrap();
    let s = r.go();
    assert_eq!(
        s,
        Settings {
            ours: true,
            ..before
        }
    );
    assert_eq!(r.ludu().ignored_games(), ["One"]);
    assert_eq!(r.ludu().making().full, 2);
    // a folder of backups without any settings counts too
    let r = Rig::new("before-too");
    write(&r.tmp.join("data/saves/One/mapping.yaml"), "");
    assert_eq!(r.go().place, "console");
}

/// The Flatpak was asked until now, and beside it the user has a Ludusavi of the desktop with settings of its own.
#[test]
fn what_the_consoles_pages_said_is_added_to_the_users_own_settings() {
    let r = Rig::new("added");
    let home = r.home().display().to_string();
    std::fs::create_dir_all(r.home().join("Steam")).unwrap();
    std::os::unix::fs::symlink(r.home().join("Steam"), r.home().join("steam-link")).unwrap();
    r.own(&format!(
        "roots:\n  - store: steam\n    path: {home}/steam-link\nbackup:\n  ignoredGames: [Two, one]\n  filter:\n    ignoredPaths: [/a]\ncustomGames:\n  - name: Mine\n    files: [/new]\n"
    ));
    r.flatpak(&format!(
        "roots:\n  - store: steam\n    path: ~/Steam\n  - store: lutris\n    path: {home}/lutris\n    database: /pga.db\n\
         redirects:\n  - kind: backup\n    source: /x\n    target: /y\n\
         backup:\n  ignoredGames: [One, Three]\n  filter:\n    ignoredPaths: [/a, /games/left out]\n    ignoredRegistry: [HKCU/A]\n\
         customGames:\n  - name: mine\n    files: [/old]\n  - name: Other\n    files: [/o]\n    registry: [HKCU/O]\n"
    ));
    Settings::default().keep(&r.cfg.settings).unwrap();
    assert_eq!(r.go().place, "console");
    let c = r.ludu();
    assert_eq!(c.ignored_games(), ["Two", "one", "Three"]);
    assert_eq!(c.ignored_paths(), ["/a", "/games/left out"]);
    assert_eq!(c.ignored_registry(), ["HKCU/A"]);
    assert_eq!(c.redirects().len(), 1);
    // Steam's folder is the same one by another name; Lutris's comes whole
    let l: Vec<String> = c.roots().into_iter().map(|r| r.store).collect();
    assert_eq!(l, ["steam", "lutris"]);
    let t = std::fs::read_to_string(c.file()).unwrap();
    assert!(t.contains("/pga.db") && t.contains("HKCU/O"), "{t}");
    let l = c.customs();
    assert_eq!(
        (l[0].files.as_slice(), l[1].name.as_str()),
        (&["/new".into()][..], "Other")
    );
    // and there is a copy of the file as it was
    let copy = c.file().with_file_name(crate::ludusavi::BEFORE);
    assert!(copy.is_file());
    // what the user takes out again stays out
    let mut c = r.ludu();
    c.set_ignored_games(&[]);
    c.write().unwrap();
    r.go();
    assert!(r.ludu().ignored_games().is_empty());
}

/// One of the two sets of settings: its folder, whether there are backups in it, and whether a cloud is set up.
#[derive(Clone, Copy)]
struct One(&'static str, bool, bool);

impl Rig {
    fn said(&self, name: &str, o: One) -> String {
        if o.1 {
            write(&self.home().join(o.0).join("Game/mapping.yaml"), "");
        }
        let cloud = match o.2 {
            true => "cloud:\n  remote:\n    googleDrive:\n      id: x\n",
            false => "",
        };
        format!(
            "theme: {name}\nbackup:\n  path: ~/{}\n  ignoredGames: [{name}]\n  retention:\n    full: {}\n{cloud}customGames:\n  - name: {name}s own\n    files: [/{name}]\n",
            o.0,
            if name == "mine" { 1 } else { 4 }
        )
    }
    /// Both have settings, and the Flatpak was asked until now. Whose go on?
    fn both(&self, mine: One, old: One, set: Option<Settings>) -> (&'static str, Settings) {
        self.own(&self.said("mine", mine));
        self.flatpak(&self.said("old", old));
        if let Some(s) = set {
            s.keep(&self.cfg.settings).unwrap();
        }
        let s = self.go();
        let t = std::fs::read_to_string(self.ludu().file()).unwrap();
        let whose = match t.contains("theme: old") {
            true => "old",
            false => "mine",
        };
        (whose, s)
    }
}

#[test]
fn of_two_sets_of_settings_those_go_on_that_are_lived_with() {
    const USUAL: &str = "ludusavi-backup";
    let place = |p: &str| {
        Some(Settings {
            place: p.into(),
            ..Default::default()
        })
    };
    let whose = |name: &str, mine, old, set| Rig::new(name).both(mine, old, set).0;
    for (name, set) in [("new-to-it", None), ("own-folder", place("console"))] {
        // the other one was set up, and nothing was ever done with these
        let of = |mine, old| whose(name, mine, old, set.clone());
        assert_eq!(of(One(USUAL, false, false), One("x", true, false)), "old");
        assert_eq!(of(One(USUAL, false, false), One(USUAL, false, true)), "old");
        assert_eq!(of(One(USUAL, true, false), One(USUAL, true, true)), "old");
        // these have a cloud, or backups the other one does not know
        assert_eq!(of(One(USUAL, false, true), One("x", true, true)), "mine");
        assert_eq!(of(One("y", true, false), One("x", true, true)), "mine");
        // (they may be on a drive that is not here now)
        assert_eq!(of(One("y", false, false), One("x", true, true)), "mine");
        // the other one has nothing that these do not
        assert_eq!(of(One(USUAL, true, false), One(USUAL, true, false)), "mine");
        assert_eq!(
            of(One(USUAL, false, false), One(USUAL, false, false)),
            "mine"
        );
    }
    // the console kept its backups with the Flatpak's own
    let of = |mine, old| whose("with-its-own", mine, old, place("ludusavi"));
    assert_eq!(of(One(USUAL, false, false), One("x", true, true)), "old");
    assert_eq!(of(One("y", true, false), One("x", true, true)), "old");
    assert_eq!(of(One("y", true, true), One("x", true, true)), "mine");
}

/// Settings that gave way are not gone, and what they had to look at is looked at still.
#[test]
fn what_gave_way_is_put_aside() {
    let r = Rig::new("aside");
    let with = Settings {
        on: true,
        place: "ludusavi".into(),
        cloud: Some(true),
        ..Default::default()
    };
    let (whose, s) = r.both(
        One("y", true, false),
        One("x", true, true),
        Some(with.clone()),
    );
    // the same folder, the same cloud, and as many backups
    assert_eq!(whose, "old");
    let after = Settings {
        ours: true,
        ..with.clone()
    };
    assert_eq!(s, after);
    let c = r.ludu();
    assert_eq!((c.backup_path(), c.making().full), ("~/x".into(), 4));
    assert!(s.sent(&c.cloud()));
    let l: Vec<String> = c.customs().into_iter().map(|g| g.name).collect();
    assert_eq!(l, ["olds own", "mines own"]);
    // no game is left out now that was backed up before
    assert_eq!(c.ignored_games(), ["old"]);
    let aside = std::fs::read_to_string(c.file().with_file_name(ASIDE)).unwrap();
    assert!(aside.contains("theme: mine"));

    // it does not start: they are where they were
    let r = Rig::new("aside-not");
    let ours = r.home().join(".local/bin/ludusavi-smartsync");
    program(&ours, "#!/bin/sh\nexit 127\n");
    r.own(&r.said("mine", One("y", true, false)));
    r.flatpak(&r.said("old", One("x", true, true)));
    with.keep(&r.cfg.settings).unwrap();
    assert!(go_over(&r.cfg, "", None).is_err());
    let t = std::fs::read_to_string(r.ludu().file()).unwrap();
    assert!(t.contains("theme: mine"));
    assert_eq!(Settings::read(&r.cfg.settings), with);
}

/// The user's own have another cloud, and the console's backups were with the Flatpak's.
#[test]
fn backups_go_on_where_they_are_or_to_a_cloud_as_before() {
    let (mine, old) = (One("y", true, true), One("x", true, true));
    let with = |cloud| Settings {
        on: true,
        place: "ludusavi".into(),
        cloud: Some(cloud),
        ..Default::default()
    };
    // they stayed on this PC: the folder goes on, and as many are kept in it
    let r = Rig::new("apart");
    let (whose, s) = r.both(mine, old, Some(with(false)));
    assert_eq!((whose, s.place.as_str()), ("mine", "own"));
    assert_eq!((s.folder.as_str(), s.full, s.cloud), ("~/x", 4, None));
    assert_eq!(r.ludu().making().full, 1);
    // they went to the cloud: that works only where Ludusavi keeps its own
    let r = Rig::new("apart-sent");
    let (whose, s) = r.both(mine, old, Some(with(true)));
    assert_eq!((whose, s.place.as_str()), ("mine", "ludusavi"));
    assert!(s.sent(&r.ludu().cloud()));
    // and no more of them are taken away there
    assert_eq!(r.ludu().making().full, 4);
    // the same folder
    let r = Rig::new("not-apart");
    let (whose, s) = r.both(One("x", true, true), old, Some(with(false)));
    assert_eq!((whose, s.place.as_str()), ("mine", "ludusavi"));
    assert_eq!((s.cloud, r.ludu().making().full), (Some(false), 4));
}

impl Rig {
    /// The files in this folder were last written so many days ago.
    fn days_ago(&self, d: &Path, days: u64) {
        let at = SystemTime::now() - Duration::from_secs(days * 24 * 3600);
        for e in std::fs::read_dir(d).unwrap().flatten() {
            let f = std::fs::File::options().write(true).open(e.path()).unwrap();
            f.set_modified(at).unwrap();
        }
    }
}

/// Without the Flatpak it is the time that says whose settings were in use until now.
#[test]
fn what_a_flatpak_left_behind_long_ago_counts_for_nothing() {
    let (mine, old) = (One("y", true, false), One("x", true, true));
    let with = Settings {
        on: true,
        place: "ludusavi".into(),
        ..Default::default()
    };
    let gone = |name: &str, own: u64, boxed: u64| {
        let r = Rig::new(name);
        r.own(&r.said("mine", mine));
        r.flatpak(&r.said("old", old));
        std::fs::remove_file(r.home().join("bin/flatpak")).unwrap();
        r.days_ago(&r.home().join(".config/ludusavi"), own);
        r.days_ago(&flatpak_dir(r.home()), boxed);
        with.keep(&r.cfg.settings).unwrap();
        assert_eq!(r.go().place, "ludusavi");
        r.ludu()
    };
    // the distribution's was used, and removed before the console started
    let c = gone("left-behind", 1, 200);
    assert_eq!(
        (c.backup_path(), c.ignored_games()),
        ("~/y".into(), vec!["mine".into()])
    );
    // the Flatpak was used, and removed before the console started
    let c = gone("just-gone", 200, 1);
    assert_eq!(c.backup_path(), "~/x");
    // both not long ago
    let c = gone("both-used", 0, 3);
    assert_eq!(c.backup_path(), "~/x");
}

#[test]
fn a_folder_is_the_same_by_another_name() {
    let r = Rig::new("another-name");
    let old = r.said("old", One("x", true, true));
    std::os::unix::fs::symlink(r.home().join("x"), r.home().join("y")).unwrap();
    let with = Settings {
        on: true,
        place: "ludusavi".into(),
        cloud: Some(false),
        ..Default::default()
    };
    r.own(&r.said("mine", One("y", false, true)));
    r.flatpak(&old);
    with.keep(&r.cfg.settings).unwrap();
    let s = r.go();
    assert_eq!((s.place.as_str(), s.folder.as_str()), ("ludusavi", ""));
    assert_eq!(
        (r.ludu().backup_path(), r.ludu().making().full),
        ("~/y".into(), 4)
    );
}

/// The console was closed in the middle of it.
#[test]
fn what_was_cut_off_is_done_the_next_time() {
    let with = Settings {
        on: true,
        place: "ludusavi".into(),
        ..Default::default()
    };
    let cut = |name: &str| {
        let r = Rig::new(name);
        let mine = r.said("mine", One("y", true, false));
        write(&r.home().join(".config/ludusavi").join(ASIDE), &mine);
        with.keep(&r.cfg.settings).unwrap();
        r
    };
    let after = |r: &Rig| {
        assert!(r.go().ours);
        let c = r.ludu();
        let l: Vec<String> = c.customs().into_iter().map(|g| g.name).collect();
        (c.backup_path(), l)
    };
    let both = (
        "~/x".to_string(),
        vec!["olds own".to_string(), "mines own".to_string()],
    );
    // the others were not there yet
    let r = cut("cut-early");
    r.flatpak(&r.said("old", One("x", true, true)));
    assert_eq!(after(&r), both);
    // they were there, and nothing was added yet; the Flatpak and all of it is gone now
    let r = cut("cut-late");
    r.own(&r.said("old", One("x", true, true)));
    assert_eq!(after(&r), both);
    // nothing is left of the Flatpak, and the others were never there
    let r = cut("cut-and-gone");
    assert_eq!(after(&r), ("~/y".into(), vec!["mines own".into()]));
}

/// A window that listened there is closed, and nobody answers any more. (A test that starts a program at this very moment has a copy of
/// it for an instant.)
fn close(window: std::os::unix::net::UnixListener, socket: &Path) {
    drop(window);
    let at = std::time::Instant::now();
    while UnixStream::connect(socket).is_ok() {
        assert!(at.elapsed().as_secs() < 10, "somebody listens there");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// It listens for a second start of itself, wherever it was started.
#[test]
fn a_window_that_is_open_is_noticed() {
    let run = folder("window");
    let one = |path: &str, first: &[&str]| Program {
        path: path.into(),
        first: args(first),
    };
    let ours = one("/usr/bin/ludusavi-smartsync", &[]);
    let boxed = one("/usr/bin/flatpak", &["run", FLATPAK]);
    let open = || (window_open(&ours, &run), window_open(&boxed, &run));
    assert_eq!(open(), (false, false));
    let socket = run.join("ludusavi-gui-0a1b.sock");
    let l = std::os::unix::net::UnixListener::bind(&socket).unwrap();
    assert_eq!(open(), (true, false));
    // it was killed: the file stays, and nobody answers
    close(l, &socket);
    assert!(socket.exists());
    assert_eq!(open(), (false, false));
    let app = run.join("app").join(FLATPAK);
    std::fs::create_dir_all(&app).unwrap();
    let _l = std::os::unix::net::UnixListener::bind(app.join("ludusavi-gui-2c3d.sock")).unwrap();
    assert_eq!(open(), (false, true));
    // the sockets of others are not touched
    let _o = std::os::unix::net::UnixListener::bind(run.join("bus")).unwrap();
    assert_eq!(open(), (false, true));
}

/// The switches of the console's pages are kept like its lists.
#[test]
fn what_was_switched_on_stays_on() {
    let on = "redirects:\n  - {kind: backup, source: /x, target: /y}\nrestore:\n  reverseRedirects: true\nbackup:\n  filter:\n    excludeStoreScreenshots: true\n    cloud:\n      exclude: true\n      steam: true\n";
    let cloud = "cloud: {remote: {googleDrive: {id: x}}}\n";
    let r = Rig::new("switches");
    r.own(cloud);
    r.flatpak(on);
    Settings::default().keep(&r.cfg.settings).unwrap();
    r.go();
    let c = r.ludu();
    assert_eq!(c.cloud_left(), (true, vec!["steam".to_string()]));
    assert!(c.no_screenshots() && c.reverse_redirects() && c.redirects().len() == 1);
    // what these say already goes first
    let r = Rig::new("switches-said");
    r.own(&format!(
        "{cloud}redirects:\n  - {{kind: backup, source: /a, target: /b}}\nbackup: {{filter: {{cloud: {{exclude: true, gog: true}}}}}}\n"
    ));
    r.flatpak(on);
    Settings::default().keep(&r.cfg.settings).unwrap();
    r.go();
    let c = r.ludu();
    assert_eq!(c.cloud_left(), (true, vec!["gog".to_string()]));
    assert!(!c.reverse_redirects() && c.redirects().len() == 2);
}

/// The stores were left out while another Ludusavi was asked, which knows nothing of that. The window of ours has a switch for each.
#[test]
fn the_stores_that_are_left_out_go_over_too() {
    let r = Rig::new("stores");
    r.flatpak("backup: {path: ~/x}\n");
    let l = |x: &[&str]| x.iter().map(|x| x.to_string()).collect();
    let before = Settings {
        on: true,
        out: l(&["steam", "wine"]),
        but: l(&["One"]),
        ..Default::default()
    };
    before.keep(&r.cfg.settings).unwrap();
    let s = r.go();
    assert_eq!((&s.out, &s.but), (&l(&["wine"]), &before.but));
    assert_eq!(
        r.ludu().stores_out(),
        (vec!["steam".into()], vec!["One".into()])
    );
    let rule = r.cfg.rule(&s, Some(&r.ludu()));
    assert_eq!((rule.out, rule.but), (before.out, before.but));
}

/// Our build is taken off and another one is asked, and some day it is there again: what is left out stays left out, and what was changed
/// meanwhile counts.
#[test]
fn the_stores_that_are_left_out_come_along_to_another_ludusavi_and_back() {
    let r = Rig::new("there-and-back");
    r.own("theme: light\nbackup:\n  filter:\n    stores: {exclude: [gog, steam], exceptions: [One]}\n");
    let l = |x: &[&str]| x.iter().map(|x| x.to_string()).collect::<BTreeSet<_>>();
    let mut s = r.go();
    s.out.insert("wine".into());
    s.keep(&r.cfg.settings).unwrap();
    // (while it is there nothing of that is touched)
    go_back(&r.cfg, None).unwrap();
    assert_eq!(r.go(), s);
    let mut other = r.cfg.clone();
    other.program.path = "/usr/bin/ludusavi".into();
    other.ludu = Some(flatpak_dir(r.home()));
    let had = r.cfg.rule(&s, Some(&r.ludu()));
    assert_eq!(had.out, l(&["gog", "steam", "wine"]));
    go_back(&other, None).unwrap();
    let mut s = Settings::read(&r.cfg.settings);
    assert_eq!(other.rule(&s, None), had);
    assert_eq!(r.ludu().stores_out(), (vec![], vec![]));
    let file = std::fs::read_to_string(r.ludu().file()).unwrap();
    assert!(file.contains("theme: light"), "{file}");
    // once is enough, and what the user changes meanwhile stands
    s.out.remove("steam");
    s.keep(&r.cfg.settings).unwrap();
    go_back(&other, None).unwrap();
    assert_eq!(Settings::read(&r.cfg.settings), s);

    // its window is open: it would write its settings without them
    let runtime = r.tmp.join("run");
    std::fs::create_dir_all(&runtime).unwrap();
    let socket = runtime.join("ludusavi-gui-1.sock");
    let window = std::os::unix::net::UnixListener::bind(&socket).unwrap();
    let go = || go_over(&r.cfg, "", Some(&runtime)).unwrap();
    go();
    assert_eq!(Settings::read(&r.cfg.settings), s);
    assert_eq!(r.cfg.rule(&s, Some(&r.ludu())).out, l(&["gog", "wine"]));
    close(window, &socket);
    go();
    let s = Settings::read(&r.cfg.settings);
    assert_eq!(s.out, l(&["wine"]));
    assert_eq!(
        r.ludu().stores_out(),
        (vec!["gog".into()], vec!["One".into()])
    );
    assert_eq!(r.cfg.rule(&s, Some(&r.ludu())).out, l(&["gog", "wine"]));
    // nothing is there to read: it was never asked, or its settings are gone
    let r = Rig::new("nothing-to-take-back");
    let mut other = r.cfg.clone();
    other.program.path = "/usr/bin/ludusavi".into();
    go_back(&other, None).unwrap();
    assert!(!r.cfg.settings.exists());
    let s = Settings {
        ours: true,
        ..Default::default()
    };
    s.keep(&r.cfg.settings).unwrap();
    go_back(&other, Some(r.tmp.join("elsewhere"))).unwrap();
    assert!(!r.tmp.join("elsewhere").exists());
}

#[test]
fn a_program_that_does_not_do_it_is_asked_again_the_next_time() {
    let r = Rig::new("again");
    let ours = r.home().join(".local/bin/ludusavi-smartsync");
    program(&ours, "#!/bin/sh\necho 'no library' >&2\nexit 127\n");
    assert_eq!(go_over(&r.cfg, "", None), Err("no library".into()));
    assert!(!r.cfg.settings.exists());
    // another Ludusavi is none of its business
    let mut cfg = r.cfg.clone();
    cfg.program.path = "/usr/bin/ludusavi".into();
    assert_eq!(go_over(&cfg, "", None), Ok(()));
    assert!(!r.cfg.settings.exists());
}

/// The same with the real program: `env -u XDG_CONFIG_HOME HOME=/tmp/... LCO_OURS=.../ludusavi-smartsync`, and a new folder each time.
#[test]
#[ignore = "needs our Ludusavi, and a home folder of its own"]
fn the_real_program_takes_over_what_the_flatpak_has() {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap());
    let settings = home.join(".config/ludusavi");
    assert!(home.starts_with(std::env::temp_dir()) && !settings.exists());
    let ours = PathBuf::from(std::env::var_os("LCO_OURS").expect("LCO_OURS"));
    assert!(ours.ends_with(OURS));
    let program = Program {
        path: ours,
        first: vec![],
    };
    assert_eq!(find_dir(&program, &home, None), settings);
    let cfg = Cfg {
        program,
        settings: home.join("saves.toml"),
        data: home.join("data"),
        roots: Roots {
            home: home.clone(),
            configs: home.join("games"),
        },
        ludu: Some(settings.clone()),
    };
    let boxed = flatpak_dir(&home);
    let had = "backup:\n  path: ~/kept\n  ignoredGames: [One]\n  retention:\n    full: 2\ncloud:\n  synchronize: false\n";
    write(&boxed.join("config.yaml"), had);
    write(&boxed.join("manifest.yaml"), "{}\n");
    go_over(&cfg, "", None).unwrap();
    let c = Ludu::read(&settings).unwrap();
    assert_eq!(
        (c.ignored_games(), c.making().full),
        (vec!["One".into()], 2)
    );
    assert_eq!(c.backup_path(), "~/kept");
    assert!(settings.join("manifest.yaml").is_file());
    let s = Settings::read(&cfg.settings);
    assert_eq!(
        (s.place.as_str(), s.cloud, s.ours),
        ("ludusavi", None, true)
    );
    // it has settings that are left over from another time, and the console kept its backups with the Flatpak's
    let left = "theme: light\nbackup:\n  path: ~/ludusavi-backup\n  ignoredGames: [Two]\ncustomGames:\n  - name: Mine\n    files: [/mine]\n";
    write(&settings.join("config.yaml"), left);
    std::fs::create_dir_all(home.join("kept/One")).unwrap();
    std::fs::write(home.join("kept/One/mapping.yaml"), "name: One\n").unwrap();
    std::fs::write(&cfg.settings, "on = true\nplace = \"ludusavi\"\n").unwrap();
    go_over(&cfg, "", None).unwrap();
    let c = Ludu::read(&settings).unwrap();
    assert_eq!((c.backup_path(), c.making().full), ("~/kept".into(), 2));
    assert_eq!(
        (c.ignored_games(), c.customs().len()),
        (vec!["One".into()], 1)
    );
    let (said, _, ok) = run(&cfg.program, &args(&["config", "show"]), FIRST).unwrap();
    assert!(
        ok && said.contains("name: Mine") && said.contains("kept"),
        "{said}"
    );
    let aside = std::fs::read_to_string(settings.join(ASIDE)).unwrap();
    assert_eq!(aside, left);
    // a PC that never had one: its own first settings, with more than one backup kept
    for d in [&settings, &boxed, &cfg.settings] {
        std::fs::rename(d, d.with_extension("1")).unwrap();
    }
    go_over(&cfg, "", None).unwrap();
    let c = Ludu::read(&settings).unwrap();
    assert_eq!((c.making().full, c.cloud().synchronize), (5, true));
    assert!(!c.backup_path().is_empty());
    // and it goes on with them
    let (said, _, ok) = run(&cfg.program, &args(&["config", "show"]), FIRST).unwrap();
    assert!(ok && said.contains("full: 5"), "{said}");
}
