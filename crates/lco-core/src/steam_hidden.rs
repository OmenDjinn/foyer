// SPDX-License-Identifier: GPL-3.0-only
//! The games the user hides in Steam ("Hide this game" in Steam's own library), hidden here too.
//!
//! Steam keeps a collection `hidden` for each account in
//! `userdata/<account>/config/cloudstorage/cloud-storage-namespace-1.json`: a JSON list of
//! `[key, entry]`, where the entry `user-collections.hidden` carries the collection as a text of its own,
//! `{"added":[appid, ...],"removed":[...]}`. That file is read here and never written; nothing talks to Steam.
//!
//! What Steam hides goes into Lutris' `.hidden` category, which is where the console, the filter and Lutris itself
//! look for it. [`Kept`] remembers what was done, so that
//! * a game is hidden once: one that the user shows again in the console stays shown,
//! * a game that is shown again in Steam comes back here, but only when it was hidden from here,
//! * another account that signs in to Steam changes nothing of what the first one hid.
//!
//! A game that is installed and hidden in Steam can be missing in Lutris altogether: Lutris adds only the games of the
//! list Steam's web address gives it, and a closed test, for one, is not on it. Such a game is added the way
//! Lutris adds the others ([`crate::categories::Writer::add_steam_game`]), and hidden.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::categories::{Flag, Writer};
use crate::steam_names::{libraries, values};

/// What Steam's list has, and whose it is.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SteamList {
    /// the account that is signed in (the folder in `userdata`)
    pub account: u32,
    /// the games it hides
    pub apps: BTreeSet<u32>,
}

/// The first number of a public SteamID64: the rest is the account.
const FIRST_ID: u64 = 76_561_197_960_265_728;
/// Of the collections of an account, the one of the hidden games.
const HIDDEN_KEY: &str = "user-collections.hidden";
/// `StateFlags` of a manifest: the game is wholly there.
const FULLY_INSTALLED: u64 = 4;

/// The account that is signed in to Steam, from `config/loginusers.vdf`: the one Steam names itself, else the one
/// that signed in last.
fn account_of(logins: &str) -> Option<u32> {
    // (whether Steam names it, when it signed in, which it is)
    let mut best: Option<(bool, u64, u32)> = None;
    let mut now: Option<(bool, u64, u32)> = None;
    for line in logins.lines() {
        let word: Vec<&str> = line.split('"').skip(1).step_by(2).collect();
        match word[..] {
            [id] => {
                best = best.max(now.take());
                now = (id.parse::<u64>().ok())
                    .and_then(|v| u32::try_from(v.checked_sub(FIRST_ID)?).ok())
                    .map(|a| (false, 0, a));
            }
            [key, value, ..] => {
                if let Some(n) = now.as_mut() {
                    match key.to_ascii_lowercase().as_str() {
                        "mostrecent" | "autologin" if value == "1" => n.0 = true,
                        "timestamp" => n.1 = value.parse().unwrap_or(0),
                        _ => {}
                    }
                }
            }
            [] => {}
        }
    }
    best.max(now).map(|n| n.2)
}

/// The games of the collection `hidden` in a `cloud-storage-namespace-1.json`. `None`: the file is not what it was,
/// and nothing is to be made of it. An account that never hid a game has no such collection: an empty list.
fn hidden_of(text: &str) -> Option<BTreeSet<u32>> {
    let doc: serde_json::Value = serde_json::from_str(text).ok()?;
    let entry = (doc.as_array()?.iter())
        .filter_map(|e| Some((e.get(0)?.as_str()?, e.get(1)?)))
        .find(|(key, _)| *key == HIDDEN_KEY);
    let Some((_, entry)) = entry else {
        return Some(BTreeSet::new());
    };
    let gone = entry.get("is_deleted").and_then(|v| v.as_bool()) == Some(true);
    let Some(value) = entry.get("value").and_then(|v| v.as_str()) else {
        return gone.then(BTreeSet::new);
    };
    if gone || value.is_empty() {
        return Some(BTreeSet::new());
    }
    let value: serde_json::Value = serde_json::from_str(value).ok()?;
    let apps = |key: &str| -> BTreeSet<u32> {
        (value
            .get(key)
            .and_then(|v| v.as_array())
            .into_iter()
            .flatten())
        .filter_map(|v| u32::try_from(v.as_u64()?).ok())
        .collect()
    };
    Some(&apps("added") - &apps("removed"))
}

/// The files of a Steam folder that say who is signed in and what is hidden.
fn files_in(root: &Path) -> Option<(u32, PathBuf)> {
    let logins = std::fs::read_to_string(root.join("config/loginusers.vdf")).ok()?;
    let account = account_of(&logins)?;
    let file = format!("userdata/{account}/config/cloudstorage/cloud-storage-namespace-1.json");
    Some((account, root.join(file)))
}

/// What the outcome of a look hangs on, for a question that costs next to nothing: whose list it is and when it was written,
/// and when a game was last installed or taken away.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stamp {
    account: u32,
    list: (PathBuf, SystemTime, u64),
    /// the folders that hold the manifests
    apps: Vec<(PathBuf, SystemTime)>,
}

/// The [`Stamp`] as it is now. `None`: there is no list.
pub fn stamp(roots: &[PathBuf]) -> Option<Stamp> {
    let (account, list) = roots.iter().find_map(|r| {
        let (account, file) = files_in(r)?;
        let meta = std::fs::metadata(&file).ok()?;
        Some((account, (file, meta.modified().ok()?, meta.len())))
    })?;
    let mut apps: Vec<_> = (libraries(roots).iter())
        .map(|l| l.join("steamapps"))
        .filter_map(|d| {
            let at = std::fs::metadata(&d).and_then(|m| m.modified()).ok()?;
            Some((d, at))
        })
        .collect();
    apps.sort();
    apps.dedup();
    Some(Stamp {
        account,
        list,
        apps,
    })
}

/// The games the signed-in account hides in Steam. `None`: no Steam, nobody signed in, or a file that cannot be read.
pub fn read(roots: &[PathBuf]) -> Option<SteamList> {
    roots.iter().find_map(|r| {
        let (account, file) = files_in(r)?;
        let apps = hidden_of(&std::fs::read_to_string(file).ok()?)?;
        Some(SteamList { account, apps })
    })
}

/// A game that is installed in Steam.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    /// its number
    pub app: u32,
    /// its name
    pub name: String,
}

/// The parts of Steam that are installed like games: its runtimes, Proton and the shared files of games.
const TOOLS: &[u32] = &[221_410, 228_980, 1_070_560, 1_391_110, 1_628_350, 4_183_110];

/// Those of `apps` that are wholly installed and are games, in the libraries of `roots`.
pub fn installed(roots: &[PathBuf], apps: &BTreeSet<u32>) -> Vec<Installed> {
    let libs = libraries(roots);
    (apps.iter().filter(|a| !TOOLS.contains(a)))
        .filter_map(|&app| {
            libs.iter().find_map(|l| {
                let apps = l.join("steamapps");
                let text =
                    std::fs::read_to_string(apps.join(format!("appmanifest_{app}.acf"))).ok()?;
                let one = |key| values(&text, key).next();
                let state: u64 = one("StateFlags")?.parse().ok()?;
                let name = one("name")?.trim().to_string();
                let dir = apps.join("common").join(one("installdir")?);
                let tool = name.starts_with("Proton ")
                    || name.starts_with("Steam Linux Runtime")
                    || dir.join("toolmanifest.vdf").exists();
                (state & FULLY_INSTALLED != 0 && !name.is_empty() && !tool)
                    .then_some(Installed { app, name })
            })
        })
        .collect()
}

/// What was done so far, kept in a file of the console's own.
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Kept {
    /// For each account the hidden games that a game of the library was hidden for: not a second time.
    done: BTreeMap<u32, BTreeSet<u32>>,
    /// The games that were hidden from here, and the account whose list said so.
    ours: BTreeMap<u32, u32>,
}

impl Kept {
    /// Read the file; none, or one that is not right, is an empty one.
    pub fn load(path: &Path) -> Kept {
        (std::fs::read(path).ok())
            .and_then(|t| serde_json::from_slice(&t).ok())
            .unwrap_or_default()
    }

    /// Write it, whole or not at all.
    pub fn save(&self, path: &Path) -> crate::Result<()> {
        crate::guide::write_json(path, self)
    }

    /// What was not carried out for this game: it stands as in `was` again.
    fn as_before(&mut self, was: &Kept, app: u32) {
        for d in self.done.values_mut() {
            d.remove(&app);
        }
        for (account, _) in was.done.iter().filter(|(_, d)| d.contains(&app)) {
            self.done.entry(*account).or_default().insert(app);
        }
        self.done.retain(|_, d| !d.is_empty());
        match was.ours.get(&app) {
            Some(account) => self.ours.insert(app, *account),
            None => self.ours.remove(&app),
        };
    }

    /// Nothing was hidden from here.
    pub fn is_empty(&self) -> bool {
        *self == Kept::default()
    }
}

/// A game of the library that is Steam's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mine {
    /// `games.id` of Lutris
    pub id: i64,
    /// its number in Steam
    pub app: u32,
    /// it is hidden now
    pub hidden: bool,
}

/// What is to be done to the library.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Plan {
    /// games that Steam hides now
    pub hide: Vec<Mine>,
    /// games that Steam shows again
    pub show: Vec<Mine>,
    /// games Lutris does not know of
    pub add: Vec<Installed>,
}

impl Plan {
    /// There is nothing to do.
    pub fn is_empty(&self) -> bool {
        self.hide.is_empty() && self.show.is_empty() && self.add.is_empty()
    }
}

/// What the list asks for. `games`: the library; `there`: which of the hidden games are installed in Steam.
/// `kept` is what stands after the plan was carried out.
pub fn plan(list: &SteamList, games: &[Mine], there: &[Installed], kept: &mut Kept) -> Plan {
    let mut p = Plan::default();
    let known: BTreeSet<u32> = games.iter().map(|g| g.app).collect();
    // The user showed it here: it is not ours any more. (One that is not installed now is still hidden in Lutris' own list
    // and comes back hidden: it stays ours.)
    let hid: BTreeSet<u32> = games.iter().filter(|g| g.hidden).map(|g| g.app).collect();
    let still = |app: &u32| hid.contains(app) || !known.contains(app);
    kept.ours.retain(|app, _| still(app));
    let done = kept.done.entry(list.account).or_default();
    // one that left the library is looked at anew when it comes back
    done.retain(|app| known.contains(app));
    for app in &known {
        let its = || games.iter().filter(|g| g.app == *app);
        if list.apps.contains(app) {
            if done.insert(*app) && its().any(|g| !g.hidden) {
                p.hide.extend(its().filter(|g| !g.hidden));
                kept.ours.insert(*app, list.account);
            }
        } else {
            done.remove(app);
            if kept.ours.get(app) == Some(&list.account) {
                kept.ours.remove(app);
                p.show.extend(its().filter(|g| g.hidden));
            }
        }
    }
    for i in there.iter().filter(|i| !known.contains(&i.app)) {
        p.add.push(i.clone());
        kept.ours.insert(i.app, list.account);
        kept.done.entry(list.account).or_default().insert(i.app);
    }
    kept.done.retain(|_, d| !d.is_empty());
    p
}

/// The console no longer follows Steam: what was hidden from here is shown again, whoever hid it in Steam. One that is not
/// installed now is shown when it comes back.
pub fn plan_off(games: &[Mine], kept: &mut Kept) -> Plan {
    let show = (games.iter())
        .filter(|g| g.hidden && kept.ours.contains_key(&g.app))
        .copied()
        .collect();
    let known: BTreeSet<u32> = games.iter().map(|g| g.app).collect();
    kept.ours.retain(|app, _| !known.contains(app));
    kept.done.clear();
    Plan {
        show,
        ..Plan::default()
    }
}

/// What was done, and what Steam has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Report {
    /// Steam's list was there
    pub found: bool,
    /// how many games the account hides in Steam
    pub in_steam: usize,
    /// how many of them are installed
    pub installed: usize,
    /// games hidden here by this look (with those that were added)
    pub hid: usize,
    /// games shown again by it
    pub shown: usize,
    /// games Lutris did not know of
    pub added: usize,
}

/// The Steam games of the library that are installed there: the row, Steam's number, and whether Lutris or Foyer put it in from Steam's
/// list (its file of settings is named for that), not the user by hand.
pub(crate) fn of_the_library(w: &Writer) -> crate::Result<Vec<(i64, u32, bool)>> {
    let lib = crate::library::Library::load(&w.paths)?;
    let listed = |id: i64, app: u32| {
        let own = format!("steam-{app}-");
        (lib.games().iter()).any(|g| {
            g.id == id && g.service == "steam" && g.configpath.starts_with(own.as_str())
        })
    };
    Ok((mine(w)?.iter())
        .map(|g| (g.id, g.app, listed(g.id, g.app)))
        .collect())
}

/// Every number that Steam has a manifest of in the libraries of `roots`, whatever it is, and whether all of its folders were there: with
/// a drive that is not, nothing can be said to be gone. `None`: no Steam.
pub(crate) fn manifests(roots: &[PathBuf]) -> Option<(BTreeSet<u32>, bool)> {
    let mut all = BTreeSet::new();
    let (mut any, mut whole) = (false, true);
    for l in libraries(roots) {
        let dir = l.join("steamapps");
        // (of the places Steam may be in, most are not there; a library it names has to be)
        if roots.contains(&l) && !dir.is_dir() {
            continue;
        }
        let Ok(l) = std::fs::read_dir(&dir) else {
            whole = false;
            continue;
        };
        for e in l {
            let Ok(e) = e else {
                whole = false;
                continue;
            };
            let name = e.file_name();
            let number: Option<u32> = (name.to_str())
                .and_then(|n| n.strip_prefix("appmanifest_")?.strip_suffix(".acf"))
                .and_then(|n| n.parse().ok());
            all.extend(number);
        }
        any = true;
    }
    any.then_some((all, whole))
}

impl Report {
    /// The library is not as it was.
    pub fn changed(&self) -> bool {
        self.hid + self.shown + self.added > 0
    }
}

/// The games of the library that are Steam's. `appid` reads the number out of a game file, for a row that has none of
/// its own.
fn mine(w: &Writer) -> crate::Result<Vec<Mine>> {
    let dir = w.paths.settings_dir().join("games");
    let lib = crate::library::Library::load(&w.paths)?;
    let number = |g: &crate::library::Game| -> Option<u32> {
        if g.service == "steam"
            && let Ok(app) = g.service_id.trim().parse()
        {
            return Some(app);
        }
        if g.runner != "steam" || g.configpath.is_empty() {
            return None;
        }
        crate::lutris_env::game_appid(&dir.join(format!("{}.yml", g.configpath)))?
            .parse()
            .ok()
    };
    Ok((lib.games().iter().filter(|g| g.installed))
        .filter_map(|g| {
            Some(Mine {
                id: g.id,
                app: number(g)?,
                hidden: g.hidden,
            })
        })
        .collect())
}

/// Look at Steam's list and make the library follow it (`on`), or give back what was hidden before (not `on`).
/// Blocking: a few files are read and the database may be written; not for the UI thread. What could not be written
/// is tried again by the next look.
pub fn follow(w: &Writer, roots: &[PathBuf], file: &Path, on: bool) -> crate::Result<Report> {
    let was = Kept::load(file);
    let mut kept = was.clone();
    let mut r = Report::default();
    let plan = if on {
        let Some(list) = read(roots) else {
            return Ok(r);
        };
        let there = installed(roots, &list.apps);
        r.found = true;
        r.in_steam = list.apps.len();
        r.installed = there.len();
        plan(&list, &mine(w)?, &there, &mut kept)
    } else if was.is_empty() {
        return Ok(r);
    } else {
        plan_off(&mine(w)?, &mut kept)
    };
    // one write that fails ends the look; what was not done is as it was before, for the next one
    let mut failed = None;
    let mut step = |app: u32, kept: &mut Kept, write: &mut dyn FnMut() -> crate::Result<()>| {
        if failed.is_none() {
            failed = write().err();
        }
        if failed.is_some() {
            kept.as_before(&was, app);
        }
    };
    for g in &plan.hide {
        step(g.app, &mut kept, &mut || {
            w.set_flag(g.id, Flag::Hidden, true)?;
            r.hid += 1;
            Ok(())
        });
    }
    for g in &plan.show {
        step(g.app, &mut kept, &mut || {
            w.set_flag(g.id, Flag::Hidden, false)?;
            r.shown += 1;
            Ok(())
        });
    }
    for i in &plan.add {
        step(i.app, &mut kept, &mut || {
            let id = w.add_steam_game(i.app, &i.name)?;
            r.added += 1;
            w.set_flag(id, Flag::Hidden, true)?;
            r.hid += 1;
            Ok(())
        });
    }
    if kept != was {
        kept.save(file)?;
    }
    failed.map_or(Ok(r), Err)
}

#[cfg(test)]
#[path = "steam_hidden_tests.rs"]
mod tests;
