//! What runs beside the window: reading the list and fetching a version. SPDX-License-Identifier: GPL-3.0-only

use crate::card;
use crate::check::{Word, tried, version_in};
use crate::fits::Facts;
use crate::list::{KEYS, Key, LIST, LIST_MOST, Release, TEST_LIST, Unread};
use crate::outside::by_setup;
use crate::parts::{
    CONTROLLERS, KNOWN, Known, LUTRIS, PICTURES, SCSKILLER, STEAM_ADDON, STEAMINPUT, commands,
    known, with_lutris,
};
use crate::store::{Dirs, Store};
use lco_base::parts::TREE;
use lco_update::fetch::{Net, Source, Trouble};
pub use lco_update::job::Step;
use lco_update::job::{answer, room};
use lco_update::set::Refused;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The newest release of the repo of the parts has the list of all of them.
const HOME: &str = "https://github.com/OmenDjinn/foyer-components/releases/latest/download/";

/// Where the list comes from, and who may have signed it.
#[derive(Debug, Clone)]
pub struct From {
    pub source: Source,
    /// the name of the list
    pub name: &'static str,
    pub keys: Vec<Key>,
}

impl From {
    /// `from`: "" is the project's own, else a folder or an address (`component_from`). `key`: a key that counts too
    /// (`component_key`), for lists somebody makes on this PC. `test`: the list of versions that are still tried out.
    pub fn new(from: &str, key: &str, test: bool) -> Result<From, String> {
        let name = if test { TEST_LIST } else { LIST };
        let at = from.trim();
        let at = match at {
            "" => format!("{HOME}{name}"),
            a if a.contains("://") => format!("{}/{name}", a.trim_end_matches('/')),
            a => a.to_string(),
        };
        let mut keys = KEYS.to_vec();
        if !key.trim().is_empty() {
            keys.push(crate::list::key(key).ok_or("component_key is not a key")?);
        }
        Ok(From {
            source: Source::parse(&at)?,
            name,
            keys,
        })
    }
}

/// Unix seconds.
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Read the list. What was known stays when that fails.
pub fn look(s: &mut Store, net: &Net, from: &From) -> Result<(), Trouble> {
    // this Foyer trusts nobody yet: whatever came could not be used
    if from.keys.is_empty() {
        return Err(Trouble::Nothing);
    }
    let t = net.text(&from.source, from.name, LIST_MOST)?;
    s.take_list(&t, &from.keys, now()).map_err(|e| match e {
        Unread::Newer(n) => Trouble::Newer(n),
        Unread::Broken(e) => Trouble::Broken(e),
        Unread::Unsigned => Trouble::Broken("the list is not signed by the project".into()),
    })
}

/// Take an extension away. What it put elsewhere on this PC goes first, by its own means; when it cannot, everything stays as it is.
/// A copy that Foyer Setup put into the home folder goes too: else that one would be used next.
pub fn remove(s: &mut Store, k: &Known) -> Result<(), String> {
    if k.id == STEAM_ADDON {
        if crate::steam::runs(&s.dirs) {
            return Err("Steam is running. Close it, then try again".into());
        }
        if crate::steam::owes(&s.dirs) {
            return Err("it has not put back the launch options of a game yet. Start Steam once, then try again".into());
        }
    }
    let setup = s.outside(k).filter(|o| by_setup(k, &s.dirs, o));
    let fetched = s.current(k.id).map(|v| {
        let tree = s.dirs.version(k.id, &v).join(TREE);
        tree.join(k.program)
    });
    // one of the user's own is used after it, and needs all of it
    let last = s.outside(k).is_none_or(|_| setup.is_some());
    if let Some(p) = fetched.or(setup.as_ref().map(|o| o.path.clone()))
        && last
    {
        leave(&s.dirs, k, &p)?;
    }
    s.remove(k)?;
    if k.id == STEAM_ADDON {
        if setup.is_some() {
            crate::steam::take_away(&s.dirs)?;
        }
        crate::links::set(k.id, &s.dirs, None);
        return Ok(());
    }
    if let Some(o) = setup {
        std::fs::remove_file(&o.path).map_err(|e| format!("{}: {e}", o.path.display()))?;
        crate::links::set(k.id, &s.dirs, None);
    }
    Ok(())
}

/// A Foyer that brings newer core parts in its file puts them in, without the network. Gives those that are used now.
pub fn bring(s: &mut Store, facts: &Facts, stop: &AtomicBool) -> Vec<&'static str> {
    bring_of(s, facts, stop, |_| true)
}

/// Our Lutris, when there is none here yet: at the start, before anything looks for a library.
pub fn bring_lutris(s: &mut Store, facts: &Facts) -> bool {
    s.current(LUTRIS).is_none()
        && bring_of(s, facts, &AtomicBool::new(false), |k| with_lutris(k.id)).contains(&LUTRIS)
}

fn bring_of(
    s: &mut Store,
    facts: &Facts,
    stop: &AtomicBool,
    of: impl Fn(&Known) -> bool,
) -> Vec<&'static str> {
    let Ok(from) = From::new("", "", false) else {
        return vec![];
    };
    let mut done = vec![];
    for k in KNOWN.iter().filter(|k| of(k)) {
        // two versions of it would write the library at once
        if with_lutris(k.id) && crate::check::lutris_runs() {
            continue;
        }
        let Some(r) = s.brought(k, facts).cloned() else {
            continue;
        };
        match get(s, &Net::default(), &from, k, &r, facts, stop, &mut |_| {}) {
            Ok(()) => {
                tracing::info!("parts: {} {} came with this Foyer", k.id, r.version);
                done.push(k.id);
            }
            Err(Trouble::Stopped) => break,
            Err(e) => tracing::warn!("parts: {} {} of this Foyer: {e:?}", k.id, r.version),
        }
    }
    done
}

/// Foyer is being removed: all of its parts go, with what they put elsewhere on this PC. One that cannot undo its work now stays
/// whole, so that it can be tried again, and is named in the error; the others go. What a package of the system brought stays. What we
/// put into the system goes, which takes the password.
pub fn leave_all(s: &mut Store, out: &mut dyn FnMut(&str)) -> Result<(), String> {
    let (ours, idle): (Vec<&Known>, Vec<&Known>) =
        KNOWN.iter().partition(|k| s.current(k.id).is_some());
    for k in idle {
        // nothing of it is used: only what it may have left behind
        if s.dirs.part(k.id).is_dir() {
            crate::links::set(k.id, &s.dirs, None);
        }
    }
    let mut stay = Vec::new();
    for k in ours {
        let v = s.current(k.id).unwrap_or_default();
        let program = s.dirs.version(k.id, &v).join(TREE).join(k.program);
        let done = match k.id {
            STEAM_ADDON if crate::steam::runs(&s.dirs) => {
                Err("Steam is running. Close it, then try again".into())
            }
            CONTROLLERS if crate::root::packaged(&s.dirs.system) => {
                out(
                    "The controller service stays: it belongs to your system. docs/remove.md says how to take it out.",
                );
                Ok(())
            }
            _ => leave(&s.dirs, k, &program),
        };
        match done {
            Ok(()) => crate::links::set(k.id, &s.dirs, None),
            Err(e) => {
                out(&format!("{}: {e}.", k.name));
                stay.push(k);
            }
        }
    }
    if let Err(e) = crate::root::away(&s.dirs) {
        out(&format!(
            "The controller service and the recorder's helper are still in your system: {e}. This takes them out: sudo sh /usr/local/lib/foyer-parts/remove"
        ));
    }
    let root = s.dirs.root();
    let gone: Vec<PathBuf> = match stay.is_empty() {
        true => vec![root],
        false => (KNOWN.iter())
            .filter(|k| !stay.iter().any(|s| s.id == k.id))
            .map(|k| root.join(k.id))
            .collect(),
    };
    for dir in gone {
        match std::fs::remove_dir_all(&dir) {
            Ok(()) => out(&format!("Removed: {}", dir.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => out(&format!("{}: {e}", dir.display())),
        }
    }
    let names: Vec<&str> = stay.iter().map(|k| k.name).collect();
    match names.is_empty() {
        true => Ok(()),
        false => Err(format!("Still here: {}.", names.join(", "))),
    }
}

/// What a part has to undo itself before it goes.
fn leave(d: &Dirs, k: &Known, program: &Path) -> Result<(), String> {
    let ask = |args: &[&str]| {
        let mut c = Command::new(program);
        c.args(commands(k, program)).args(args);
        answer(&mut c, Duration::from_secs(120))
    };
    match k.id {
        SCSKILLER => {
            // its recorder lies in the folders of games, and in the settings of Vulkan
            ask(&["record", "remove-all"]).map_err(|_| {
                "its recorder could not be taken out of every game. Close your games and SCSKiller, then try again"
            })?;
            // its look after an update of the driver: without the program it does nothing, so that is no reason to stop
            let _ = ask(&["task", "unregister"]);
            Ok(())
        }
        // while its timer is on, it puts the file back into the games
        STEAMINPUT => {
            crate::links::stop_timer(d);
            // asked to take it out of all of no games, 0.1.1 answers with an error
            if ask(&["status"]).is_ok_and(|t| t.contains("not installed in any game")) {
                return Ok(());
            }
            ask(&["remove", "--all"]).map(|_| ()).map_err(|_| {
                "it is still in the folder of a game. Close your games, then try again".into()
            })
        }
        _ => Ok(()),
    }
}

/// Fetch a version, check it, try it beside the one in use, and use it. Until the last step nothing that is in use changes.
pub fn get(
    s: &mut Store,
    net: &Net,
    from: &From,
    k: &Known,
    r: &Release,
    facts: &Facts,
    stop: &AtomicBool,
    tell: &mut dyn FnMut(Step),
) -> Result<(), Trouble> {
    // what it needs of the others comes first
    for (n, need) in crate::store::needed(r, k) {
        let there = s.used(n).is_some_and(|v| crate::vercmp(&v, need).is_ge());
        if let Some(first) = s.offer(n, facts).fits.filter(|_| !there) {
            get(s, net, from, n, &first, facts, stop, tell)?;
        }
    }
    let b = s
        .build(r, k, facts)
        .map_err(|e| Trouble::Unfit(format!("{e:?}")))?;
    // they are tried together: without a Lutris nothing can be said about this version
    if k.id == PICTURES && !known(LUTRIS).is_some_and(|l| s.anywhere_used(l)) {
        return Err(Trouble::Unused("Lutris has to be there first".into()));
    }
    let p = &b.package;
    let disk = |e: String| Trouble::Disk(e);
    let dir = s.dirs.download();
    std::fs::create_dir_all(&dir).map_err(|e| disk(format!("{}: {e}", dir.display())))?;
    let Some(_one) = s
        .fetching(k.id, stop)
        .map_err(|e| disk(format!("{}: {e}", dir.display())))?
    else {
        return Err(Trouble::Stopped);
    };
    let part = dir.join(format!("{}.part", p.sha256));
    let have = std::fs::metadata(&part).map_or(0, |m| m.len());
    let need = p.size.saturating_sub(have) + p.unpacked + (64 << 20);
    if room(&dir).is_some_and(|r| r < need) {
        return Err(Trouble::Room(need));
    }
    // one that came with Foyer needs no network
    let shipped = s.dirs.shipped.as_ref().filter(|d| {
        let name = p.url.rsplit('/').next().unwrap_or_default();
        !name.is_empty() && d.join(name).is_file()
    });
    let at = match shipped {
        Some(d) => Source::Folder(d.clone()),
        None => from.source.clone(),
    };
    net.package(&at, p, &part, stop, &mut |n| tell(Step::Fetching(n)))?;
    tell(Step::Checking);
    let to = s.room_for(k.id, &r.version).map_err(disk)?;
    let done = card::unpack(&part, &to, (k.id, &r.version), Some(&b.card), stop)
        .map_err(|e| match e {
            _ if stop.load(Ordering::Relaxed) => Trouble::Stopped,
            Refused::Disk(e) => Trouble::Disk(e),
            Refused::Package(e) => {
                let _ = std::fs::remove_file(&part);
                Trouble::Broken(e)
            }
        })
        .and_then(|_| {
            let whole = version_in(k, &to, &r.version);
            let done = whole.and_then(|()| tried(k, &to, &s.dirs.path));
            done.map_err(|w| match w {
                Word::Broken(e) => Trouble::Unfit(e),
                Word::Damaged(e) => Trouble::Broken(e),
                w => Trouble::Broken(format!("{w:?}")),
            })
        });
    if let Err(e) = done {
        let _ = Store::leave_room(&to);
        if let Trouble::Unfit(why) = &e {
            // it is a good package, but not for this PC: it is not offered again
            let _ = s.refuse(k, &r.version, why);
            let _ = std::fs::remove_file(&part);
        }
        return Err(e);
    }
    let added = s.add(k, &r.version, &to, facts);
    let added = added.map_err(|e| match k.id {
        CONTROLLERS => Trouble::Unused(e),
        _ => Trouble::Disk(e),
    });
    let _ = Store::leave_room(&to);
    let _ = std::fs::remove_file(&part);
    // what was begun of versions that nobody wants any more
    for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        let old = e.metadata().and_then(|m| m.modified()).ok();
        let old = old.and_then(|t| t.elapsed().ok());
        if e.path().extension().is_some_and(|x| x == "part")
            && old.is_some_and(|t| t.as_secs() > 7 * 86_400)
        {
            let _ = std::fs::remove_file(e.path());
        }
    }
    added
}
