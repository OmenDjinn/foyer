//! SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::categories::steam_world::{GAMES, library};
use crate::steam_names::roots;
use rusqlite::Connection;

const ME: u32 = 1111;
const OTHER: u32 = 2222;

fn set(l: &[u32]) -> BTreeSet<u32> {
    l.iter().copied().collect()
}
fn list(account: u32, apps: &[u32]) -> SteamList {
    SteamList {
        account,
        apps: set(apps),
    }
}
fn mine(l: &[(i64, u32, bool)]) -> Vec<Mine> {
    l.iter()
        .map(|&(id, app, hidden)| Mine { id, app, hidden })
        .collect()
}
fn ids(l: &[Mine]) -> Vec<i64> {
    l.iter().map(|g| g.id).collect()
}

// ---- the files

fn logins(l: &[(u32, &str)]) -> String {
    let mut t = String::from("\"users\"\n{\n");
    for (account, more) in l {
        t.push_str(&format!(
            "\t\"{}\"\n\t{{\n\t\t\"AccountName\"\t\t\"someone\"\n{more}\t}}\n",
            FIRST_ID + u64::from(*account)
        ));
    }
    t + "}\n"
}

#[test]
fn the_account_is_the_one_that_is_signed_in() {
    let at = |t: u64| format!("\t\t\"Timestamp\"\t\t\"{t}\"\n");
    let two = logins(&[(ME, &at(5)), (OTHER, &at(9))]);
    assert_eq!(account_of(&two), Some(OTHER), "the last one that signed in");
    let named = format!("{}\t\t\"MostRecent\"\t\t\"1\"\n", at(5));
    assert_eq!(
        account_of(&logins(&[(ME, &named), (OTHER, &at(9))])),
        Some(ME)
    );
    let auto = format!("\t\t\"AutoLogin\"\t\t\"1\"\n{}", at(5));
    assert_eq!(
        account_of(&logins(&[(OTHER, &at(9)), (ME, &auto)])),
        Some(ME)
    );
    let no = format!("\t\t\"MostRecent\"\t\t\"0\"\n{}", at(5));
    assert_eq!(account_of(&logins(&[(ME, &no)])), Some(ME), "the only one");
    assert_eq!(account_of(&logins(&[])), None);
    assert_eq!(account_of("not a file of Steam\n\"7\"\n{\n"), None);
}

fn cloud(hidden: &str) -> String {
    let value = serde_json::Value::String(hidden.into());
    format!(
        "[[\"user-collections.favorite\",{{\"key\":\"user-collections.favorite\",\"timestamp\":1,\
         \"value\":\"{{\\\"id\\\":\\\"favorite\\\",\\\"added\\\":[4],\\\"removed\\\":[]}}\",\"version\":\"7\"}}],\
         [\"user-collections.hidden\",{{\"key\":\"user-collections.hidden\",\"timestamp\":2,\"value\":{value},\"version\":\"9\"}}]]"
    )
}

#[test]
fn the_list_is_the_collection_named_hidden() {
    let of = |added: &str, removed: &str| {
        hidden_of(&cloud(&format!(
            "{{\"id\":\"hidden\",\"name\":\"Hidden\",\"added\":[{added}],\"removed\":[{removed}]}}"
        )))
    };
    assert_eq!(of("10,20,30", ""), Some(set(&[10, 20, 30])));
    assert_eq!(of("10,20,30", "20"), Some(set(&[10, 30])));
    assert_eq!(of("", ""), Some(set(&[])));
    // a program of the user's own has a number no game has: it is left out
    assert_eq!(of("10,15000000000000000000,\"x\",-3", ""), Some(set(&[10])));
    assert_eq!(hidden_of("[]"), Some(set(&[])), "nothing was ever hidden");
    let gone =
        "[[\"user-collections.hidden\",{\"key\":\"user-collections.hidden\",\"is_deleted\":true}]]";
    assert_eq!(hidden_of(gone), Some(set(&[])));
    // a file that is cut off, or that Steam writes another way one day, says nothing: nothing is shown again for it
    for bad in [
        "",
        "[[\"user-coll",
        "{}",
        "[[\"user-collections.hidden\",{}]]",
    ] {
        assert_eq!(hidden_of(bad), None, "{bad:?}");
    }
    assert_eq!(hidden_of(&cloud("not json")), None);
}

/// A home with a Steam folder: two libraries, one account, its list.
struct Home(tempfile::TempDir);

impl Home {
    fn new() -> Home {
        let h = Home(tempfile::tempdir().unwrap());
        let steam = h.steam();
        std::fs::create_dir_all(steam.join("config")).unwrap();
        std::fs::create_dir_all(steam.join("steamapps/common")).unwrap();
        std::fs::create_dir_all(h.second().join("steamapps/common")).unwrap();
        std::fs::write(steam.join("config/loginusers.vdf"), logins(&[(ME, "")])).unwrap();
        std::fs::write(
            steam.join("steamapps/libraryfolders.vdf"),
            format!(
                "\"libraryfolders\"\n{{\n\t\"1\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n}}\n",
                h.second().display()
            ),
        )
        .unwrap();
        h
    }
    fn steam(&self) -> PathBuf {
        self.0.path().join(".local/share/Steam")
    }
    fn second(&self) -> PathBuf {
        self.0.path().join("games")
    }
    fn roots(&self) -> Vec<PathBuf> {
        roots(self.0.path())
    }
    fn hide(&self, account: u32, apps: &[u32]) {
        let dir = self
            .steam()
            .join(format!("userdata/{account}/config/cloudstorage"));
        std::fs::create_dir_all(&dir).unwrap();
        let added: Vec<String> = apps.iter().map(u32::to_string).collect();
        std::fs::write(
            dir.join("cloud-storage-namespace-1.json"),
            cloud(&format!(
                "{{\"id\":\"hidden\",\"added\":[{}],\"removed\":[]}}",
                added.join(",")
            )),
        )
        .unwrap();
    }
    fn install(&self, lib: &Path, app: u32, name: &str, state: u32) {
        std::fs::write(
            lib.join(format!("steamapps/appmanifest_{app}.acf")),
            format!(
                "\"AppState\"\n{{\n\t\"appid\"\t\t\"{app}\"\n\t\"name\"\t\t\"{name}\"\n\t\"StateFlags\"\t\t\"{state}\"\n\t\
                 \"installdir\"\t\t\"dir{app}\"\n}}\n"
            ),
        )
        .unwrap();
        std::fs::create_dir_all(lib.join(format!("steamapps/common/dir{app}"))).unwrap();
    }
}

#[test]
fn only_games_that_are_wholly_there_count_as_installed() {
    let h = Home::new();
    let (steam, second) = (h.steam(), h.second());
    h.install(&steam, 10, "Ten", 4);
    h.install(&second, 20, "Twenty", 4 | 2);
    h.install(&steam, 30, "On its way", 1026);
    h.install(&steam, 228_980, "Steamworks Common Redistributables", 4);
    h.install(&steam, 40, "Proton 11.0", 4);
    h.install(&steam, 50, "Some tool", 4);
    std::fs::write(steam.join("steamapps/common/dir50/toolmanifest.vdf"), "x").unwrap();
    h.install(&steam, 60, "Not hidden", 4);
    let l = installed(&h.roots(), &set(&[10, 20, 30, 40, 50, 70, 228_980]));
    let l: Vec<_> = l.iter().map(|i| (i.app, i.name.as_str())).collect();
    assert_eq!(l, [(10, "Ten"), (20, "Twenty")]);
}

#[test]
fn the_stamp_moves_with_the_list_and_with_the_account() {
    let h = Home::new();
    assert_eq!(stamp(&h.roots()), None);
    assert_eq!(read(&h.roots()), None);
    h.hide(ME, &[10]);
    h.hide(OTHER, &[20, 30]);
    let first = stamp(&h.roots()).expect("there is a list");
    assert_eq!(read(&h.roots()), Some(list(ME, &[10])));
    assert_eq!(stamp(&h.roots()), Some(first.clone()));
    h.hide(ME, &[10, 11]);
    assert_ne!(stamp(&h.roots()), Some(first.clone()));
    // a game that is installed may be one of them
    let listed = stamp(&h.roots()).expect("there is a list");
    h.install(&h.second(), 10, "Ten", 4);
    assert_ne!(stamp(&h.roots()), Some(listed));
    let l = logins(&[(ME, ""), (OTHER, "\t\t\"MostRecent\"\t\t\"1\"\n")]);
    std::fs::write(h.steam().join("config/loginusers.vdf"), l).unwrap();
    assert_eq!(read(&h.roots()), Some(list(OTHER, &[20, 30])));
    assert_ne!(stamp(&h.roots()), Some(first));
}

// ---- what is to be done

#[test]
fn a_game_hidden_in_steam_is_hidden_here_once() {
    let mut k = Kept::default();
    let p = plan(
        &list(ME, &[10, 77]),
        &mine(&[(1, 10, false), (2, 20, false)]),
        &[],
        &mut k,
    );
    assert_eq!(
        (ids(&p.hide), ids(&p.show), p.add.len()),
        (vec![1], vec![], 0)
    );
    // nothing more to do while nothing changes
    let now = mine(&[(1, 10, true), (2, 20, false)]);
    assert!(plan(&list(ME, &[10, 77]), &now, &[], &mut k).is_empty());
    // the user shows it here: it stays shown, whatever Steam says
    let shown = mine(&[(1, 10, false), (2, 20, false)]);
    assert!(plan(&list(ME, &[10, 77]), &shown, &[], &mut k).is_empty());
    assert!(plan(&list(ME, &[10, 77]), &shown, &[], &mut k).is_empty());
    // and when the user hides it here afterwards it is the user's: Steam does not bring it back
    assert!(plan(&list(ME, &[10, 77]), &now, &[], &mut k).is_empty());
    assert!(plan(&list(ME, &[77]), &now, &[], &mut k).is_empty());
}

#[test]
fn a_game_shown_again_in_steam_comes_back() {
    let mut k = Kept::default();
    let games = mine(&[(1, 10, false), (2, 20, true)]);
    let p = plan(&list(ME, &[10, 20]), &games, &[], &mut k);
    assert_eq!(ids(&p.hide), [1], "the other one was hidden here before");
    let now = mine(&[(1, 10, true), (2, 20, true)]);
    let p = plan(&list(ME, &[]), &now, &[], &mut k);
    assert_eq!(
        ids(&p.show),
        [1],
        "only what was hidden from here comes back"
    );
    assert!(k.is_empty(), "{k:?}");
    // hidden there again: hidden here again
    let p = plan(&list(ME, &[10]), &games, &[], &mut k);
    assert_eq!(ids(&p.hide), [1]);
}

#[test]
fn a_game_that_is_installed_later_is_hidden_then() {
    let mut k = Kept::default();
    assert!(plan(&list(ME, &[10]), &mine(&[(2, 20, false)]), &[], &mut k).is_empty());
    let p = plan(
        &list(ME, &[10]),
        &mine(&[(2, 20, false), (3, 10, false)]),
        &[],
        &mut k,
    );
    assert_eq!(ids(&p.hide), [3]);
    // it was taken away and comes back as another row
    assert!(plan(&list(ME, &[10]), &mine(&[(2, 20, false)]), &[], &mut k).is_empty());
    let p = plan(
        &list(ME, &[10]),
        &mine(&[(2, 20, false), (9, 10, false)]),
        &[],
        &mut k,
    );
    assert_eq!(ids(&p.hide), [9]);
}

/// A game that is uninstalled keeps its row, hidden as it is, and comes back with it.
#[test]
fn a_game_that_was_away_is_still_the_one_that_was_hidden_from_here() {
    let there = mine(&[(1, 10, false), (2, 20, false)]);
    let (hid, away) = (mine(&[(1, 10, true), (2, 20, false)]), &hid_away());
    let start = || {
        let mut k = Kept::default();
        assert_eq!(ids(&plan(&list(ME, &[10]), &there, &[], &mut k).hide), [1]);
        assert!(plan(&list(ME, &[10]), away, &[], &mut k).is_empty());
        k
    };
    // it is back, still hidden in Steam, and then shown there
    let mut k = start();
    assert!(plan(&list(ME, &[10]), &hid, &[], &mut k).is_empty());
    assert_eq!(ids(&plan(&list(ME, &[]), &hid, &[], &mut k).show), [1]);
    assert!(k.is_empty(), "{k:?}");
    // it was shown in Steam while it was away
    let mut k = start();
    assert!(plan(&list(ME, &[]), away, &[], &mut k).is_empty());
    assert_eq!(ids(&plan(&list(ME, &[]), &hid, &[], &mut k).show), [1]);
    // it comes back as a new row, which nobody hid yet
    let mut k = start();
    let new = mine(&[(9, 10, false), (2, 20, false)]);
    assert_eq!(ids(&plan(&list(ME, &[10]), &new, &[], &mut k).hide), [9]);
    // the switch was turned off while it was away: it is shown when it is back, and then all is done
    let mut k = start();
    assert!(plan_off(away, &mut k).is_empty());
    assert!(!k.is_empty());
    assert_eq!(ids(&plan_off(&hid, &mut k).show), [1]);
    assert!(k.is_empty(), "{k:?}");
}
fn hid_away() -> Vec<Mine> {
    mine(&[(2, 20, false)])
}

#[test]
fn another_account_leaves_what_the_first_one_hid() {
    let mut k = Kept::default();
    plan(
        &list(ME, &[10]),
        &mine(&[(1, 10, false), (2, 20, false)]),
        &[],
        &mut k,
    );
    let p = plan(
        &list(OTHER, &[20]),
        &mine(&[(1, 10, true), (2, 20, false)]),
        &[],
        &mut k,
    );
    assert_eq!((ids(&p.hide), ids(&p.show)), (vec![2], vec![]));
    let now = mine(&[(1, 10, true), (2, 20, true)]);
    // the first one is back, and shows its own again
    let p = plan(&list(ME, &[]), &now, &[], &mut k);
    assert_eq!(ids(&p.show), [1]);
    // both hide it, the second one shows it: it was hidden for the first
    let mut k = Kept::default();
    plan(&list(ME, &[10]), &mine(&[(1, 10, false)]), &[], &mut k);
    let hid = mine(&[(1, 10, true)]);
    assert!(plan(&list(OTHER, &[10]), &hid, &[], &mut k).is_empty());
    assert!(plan(&list(OTHER, &[]), &hid, &[], &mut k).is_empty());
}

#[test]
fn two_rows_of_one_game_go_together() {
    let mut k = Kept::default();
    let p = plan(
        &list(ME, &[10]),
        &mine(&[(1, 10, false), (4, 10, false)]),
        &[],
        &mut k,
    );
    assert_eq!(ids(&p.hide), [1, 4]);
    let p = plan(
        &list(ME, &[]),
        &mine(&[(1, 10, true), (4, 10, true)]),
        &[],
        &mut k,
    );
    assert_eq!(ids(&p.show), [1, 4]);
}

#[test]
fn switched_off_it_gives_back_what_it_hid() {
    let mut k = Kept::default();
    plan(
        &list(ME, &[10]),
        &mine(&[(1, 10, false), (2, 20, true)]),
        &[],
        &mut k,
    );
    let now = mine(&[(1, 10, true), (2, 20, true)]);
    let p = plan_off(&now, &mut k);
    assert_eq!((ids(&p.show), k.is_empty()), (vec![1], true));
    assert!(plan_off(&now, &mut k).is_empty());
}

// ---- and done, in a library of its own

struct World {
    h: Home,
    lutris: tempfile::TempDir,
    w: Writer,
}

impl World {
    fn new() -> World {
        let lutris = tempfile::tempdir().unwrap();
        let w = library(lutris.path(), GAMES);
        World {
            h: Home::new(),
            lutris,
            w,
        }
    }
    fn file(&self) -> PathBuf {
        self.lutris.path().join("steam-hidden.json")
    }
    fn row(&self, id: i64, name: &str, runner: &str, service: &str, number: &str, config: &str) {
        Connection::open(&self.w.paths.pga_path)
            .unwrap()
            .execute(
                "INSERT INTO games (id, name, slug, runner, installed, service, service_id, configpath) \
                 VALUES (?1, ?2, ?2, ?3, 1, ?4, ?5, ?6)",
                rusqlite::params![id, name, runner, service, number, config],
            )
            .unwrap();
    }
    fn look(&self, on: bool) -> crate::Result<Report> {
        follow(&self.w, &self.h.roots(), &self.file(), on)
    }
    /// the names of the hidden games and of the others
    fn names(&self) -> (Vec<String>, Vec<String>) {
        let lib = crate::library::Library::load(&self.w.paths).unwrap();
        let of = |hidden: bool| {
            let mut l: Vec<String> = (lib.games().iter())
                .filter(|g| g.hidden == hidden)
                .map(|g| g.name.clone())
                .collect();
            l.sort();
            l
        };
        (of(true), of(false))
    }
}

#[test]
fn the_library_follows_steam_from_end_to_end() {
    let w = World::new();
    w.row(900_001, "Service", "steam", "steam", "10", "steam-10-1");
    w.row(900_002, "Shown", "steam", "steam", "20", "steam-20-1");
    // a game that only says in its file which one it is
    w.row(900_003, "Shortcut", "steam", "", "", "shortcut-1");
    std::fs::write(
        w.lutris.path().join("games/shortcut-1.yml"),
        "game:\n  appid: 30\n",
    )
    .unwrap();
    // one of another store with a number that is hidden in Steam: not that game
    w.row(900_004, "Elsewhere", "wine", "gog", "10", "gog-1");
    // installed in Steam, hidden there, and Lutris never heard of it
    w.h.install(&w.h.second(), 40, "A closed test", 4);
    w.h.install(&w.h.steam(), 10, "Service", 4);
    w.h.hide(ME, &[10, 30, 40, 50, 60]);
    let r = w.look(true).unwrap();
    let want = Report {
        found: true,
        in_steam: 5,
        installed: 2,
        hid: 3,
        shown: 0,
        added: 1,
    };
    assert_eq!(r, want);
    assert_eq!(w.names().0, ["A closed test", "Service", "Shortcut"]);
    // the next look finds nothing to do, and nothing is added twice
    let r = w.look(true).unwrap();
    assert!(!r.changed(), "{r:?}");
    assert_eq!((r.in_steam, r.installed), (5, 2));
    assert_eq!(w.names().0.len() + w.names().1.len(), 6);
    // one is shown again in Steam, one here
    w.w.set_flag(900_003, Flag::Hidden, false).unwrap();
    w.h.hide(ME, &[30, 40, 50, 60]);
    let r = w.look(true).unwrap();
    assert_eq!((r.hid, r.shown, r.added), (0, 1, 0));
    assert_eq!(w.names().0, ["A closed test"]);
    // switched off: what was hidden from here comes back, and only once
    let r = w.look(false).unwrap();
    assert_eq!((r.hid, r.shown), (0, 1));
    assert!(w.names().0.is_empty());
    assert!(!w.look(false).unwrap().changed());
    // and on again it starts anew
    let r = w.look(true).unwrap();
    assert_eq!((r.hid, r.added), (2, 0));
    assert_eq!(w.names().0, ["A closed test", "Shortcut"]);
}

#[test]
fn without_a_list_nothing_changes() {
    let w = World::new();
    w.row(900_001, "Service", "steam", "steam", "10", "steam-10-1");
    w.h.hide(ME, &[10]);
    assert_eq!(w.look(true).unwrap().hid, 1);
    let file = w.h.steam().join(format!(
        "userdata/{ME}/config/cloudstorage/cloud-storage-namespace-1.json"
    ));
    // half a file, and then none (Steam was taken away): the games stay as they are
    std::fs::write(&file, "[[\"user-collections.hid").unwrap();
    assert_eq!(w.look(true).unwrap(), Report::default());
    std::fs::remove_file(&file).unwrap();
    assert!(!w.look(true).unwrap().changed());
    assert_eq!(w.names().0, ["Service"]);
}

#[test]
fn what_could_not_be_written_is_done_by_the_next_look() {
    let mut w = World::new();
    w.row(900_001, "One", "steam", "steam", "10", "steam-10-1");
    // (a number a test may not write)
    w.row(7, "Seven", "steam", "steam", "20", "steam-20-1");
    w.row(900_009, "Nine", "steam", "steam", "30", "steam-30-1");
    w.h.hide(ME, &[10, 20, 30]);
    assert!(w.look(true).is_err());
    assert_eq!(w.names().0, ["One"], "the ones before it are done");
    let kept = Kept::load(&w.file());
    assert_eq!(kept.ours, BTreeMap::from([(10, ME)]));
    if let crate::policy::WritePolicy::Fixture(f) = &mut w.w.policy {
        f.marker.copy = true;
    }
    assert_eq!(w.look(true).unwrap().hid, 2);
    assert_eq!(w.names().0, ["Nine", "One", "Seven"]);
    // and all of it comes back
    w.h.hide(ME, &[]);
    assert_eq!(w.look(true).unwrap().shown, 3);
}
