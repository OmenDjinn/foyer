//! The versions on this PC: which one is used, which one was used before, and the way back. Each version lies alone in its
//! folder and is never changed; the link `current` names the one in use. No link: the copy that came with Foyer, or one of the
//! user's own, is used. SPDX-License-Identifier: GPL-3.0-only

use crate::card::{self, Card};
use crate::fits::{self, Facts, Unfit};
use crate::list::{Build, Key, LIST_MOST, List, Release, SHIPPED, Section, Unread, plain};
use crate::outside::{Origin, Outside};
use crate::parts::{
    CONTROLLERS, KNOWN, Known, LUTRIS, PICTURES, SPOTIFY, STEAM_ADDON, beside, known,
};
use crate::{links, outside, root, settings, steam, vercmp};
use lco_base::parts::CURRENT;
use lco_update::flush;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fs::File;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

const FORMAT: u32 = 1;
const STATE: &str = "state.json";
/// The last signed list, for a PC without a network.
const LAST: &str = "components.list";
const VERSIONS: &str = "versions";
/// So many uses may fail before the version before comes back.
const TRIES: u32 = 2;

/// Where things are.
#[derive(Debug, Clone)]
pub struct Dirs {
    /// `$XDG_DATA_HOME`
    pub data: PathBuf,
    /// `$XDG_CONFIG_HOME`
    pub config: PathBuf,
    /// `$XDG_STATE_HOME`
    pub state: PathBuf,
    pub home: PathBuf,
    /// `/`
    pub system: PathBuf,
    /// what came with Foyer: a list and, where they are needed, packages
    pub shipped: Option<PathBuf>,
    /// the folders of `PATH`
    pub path: Vec<PathBuf>,
    /// where the programs that came with Foyer, or with its packages, lie
    pub libs: Vec<PathBuf>,
    /// where the folders of the themes lie that came with Foyer
    pub themes: Vec<PathBuf>,
}

impl Dirs {
    pub fn from_env() -> Option<Dirs> {
        Dirs::from(|k| std::env::var_os(k))
    }

    /// With another environment than that of this program.
    pub fn from(var: impl Fn(&str) -> Option<std::ffi::OsString>) -> Option<Dirs> {
        let abs = |k: &str| var(k).map(PathBuf::from).filter(|p| p.is_absolute());
        let home = abs("HOME")?;
        let data = abs("XDG_DATA_HOME").unwrap_or_else(|| home.join(".local/share"));
        let beside = lco_base::installed::lib("");
        // an AppImage may have it from a package of ours
        let package = beside.as_ref().map(|_| "/usr/lib/lutris-console".into());
        let own = home.join(".local/lib/lutris-console");
        Some(Dirs {
            shipped: lco_base::installed::share("components")
                .or_else(|| Some(data.join("lutris-console/shipped-components"))),
            themes: ["themes", "nxe"]
                .into_iter()
                .filter_map(lco_base::installed::share)
                .chain(
                    ["shipped-themes", "shipped-nxe"].map(|d| data.join("lutris-console").join(d)),
                )
                .collect(),
            libs: beside.into_iter().chain(package).chain([own]).collect(),
            config: abs("XDG_CONFIG_HOME").unwrap_or_else(|| home.join(".config")),
            state: abs("XDG_STATE_HOME").unwrap_or_else(|| home.join(".local/state")),
            home,
            system: "/".into(),
            path: var("PATH")
                .map(|p| std::env::split_paths(&p).collect())
                .unwrap_or_default(),
            data,
        })
    }

    pub fn root(&self) -> PathBuf {
        self.data.join("lutris-console/components")
    }

    pub fn part(&self, id: &str) -> PathBuf {
        self.root().join(id)
    }

    pub fn version(&self, id: &str, v: &str) -> PathBuf {
        self.part(id).join(VERSIONS).join(v)
    }

    pub fn download(&self) -> PathBuf {
        self.root().join("download")
    }
}

/// What is remembered of a part.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Held {
    /// the version that was used before this one
    pub before: Option<String>,
    /// the user, or a fault, went back: until something newer than `from` comes, `to` is used
    pub back: Option<Back>,
    /// the version in use is new here
    pub trial: Option<Trial>,
    /// the last version that did its work on this PC
    pub worked: Option<String>,
    /// not used and not offered again
    pub failed: Vec<Failed>,
    /// use ours although there is one of the user's own
    pub ours: bool,
    /// the newest version somebody was told of
    pub told: Option<String>,
    /// an extension that comes along with Foyer: whether the user has it. `None`: that was never settled
    pub on: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Back {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trial {
    pub version: String,
    /// uses that failed
    pub bad: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Failed {
    pub version: String,
    pub why: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub format: u32,
    /// the highest `serial` of a list that was taken
    pub serial: u64,
    /// when the list was looked at last, unix seconds
    pub looked: u64,
    pub parts: BTreeMap<String, Held>,
}

/// Something changed by itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub id: String,
    pub from: Option<String>,
    pub to: Option<String>,
    /// why the one before could not stay
    pub why: Option<String>,
}

/// The newest version there is for a part here.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Offer {
    /// it can be installed now
    pub fits: Option<Release>,
    /// there is an even newer one, and why it is not for this PC
    pub not: Option<(Release, Unfit)>,
    /// the newest one the user went back from. It is no news and installs itself never, but there is a way to it
    pub left: Option<Release>,
}

pub struct Store {
    pub dirs: Dirs,
    pub state: State,
    /// the last signed list
    pub list: Option<List>,
    /// what came with Foyer
    pub shipped: Option<List>,
    /// somebody asked for the change, and can give the password that the controller service needs
    pub ask: bool,
    /// why the controller service stayed as it was at the last change
    pub refused: Option<String>,
    /// while this one changes something
    lock: Option<Lock>,
}

/// Held while files are changed: only one program does that at a time.
pub struct Lock(#[allow(dead_code)] File);

/// `wait`: until the other one is done; else `WouldBlock`.
fn lock(root: &Path, name: &str, wait: bool) -> std::io::Result<Lock> {
    std::fs::create_dir_all(root)?;
    let f = File::create(root.join(name))?;
    let how = libc::LOCK_EX | if wait { 0 } else { libc::LOCK_NB };
    // SAFETY: a plain system call on a file that stays open as long as the lock is needed
    match unsafe { libc::flock(f.as_raw_fd(), how) } {
        0 => Ok(Lock(f)),
        _ => Err(std::io::Error::last_os_error()),
    }
}

fn read_state(root: &Path) -> State {
    let s: Option<State> = std::fs::read(root.join(STATE))
        .ok()
        .and_then(|t| serde_json::from_slice(&t).ok());
    // one of a later Foyer: what it means is not known, and nothing is lost by starting anew
    s.filter(|s| s.format == FORMAT).unwrap_or(State {
        format: FORMAT,
        ..State::default()
    })
}

/// Did Foyer itself ever run with this data folder? Every start of it makes the lock file; its setup makes none. The library of an
/// early Foyer counts too.
pub fn had_foyer(data: &Path) -> bool {
    ["app.lock", "state.db"]
        .iter()
        .any(|f| data.join(f).exists())
}

impl Store {
    /// `keys`: those that count for the list that was read last.
    pub fn open(dirs: Dirs, keys: &[Key]) -> Store {
        let root = dirs.root();
        let list = std::fs::read(root.join(LAST))
            .ok()
            .and_then(|t| List::open(&t, keys).ok());
        let shipped = dirs.shipped.as_ref().and_then(|d| {
            let t = std::fs::read(d.join(SHIPPED)).ok()?;
            List::parse(&t)
                .inspect_err(|e| tracing::warn!("parts: {}: {e:?}", d.display()))
                .ok()
        });
        Store {
            state: read_state(&root),
            dirs,
            list,
            shipped,
            ask: false,
            refused: None,
            lock: None,
        }
    }

    /// Do something that no other program may do at the same time, starting from what is on the disk now. Only for moments: a
    /// download is not in it.
    fn alone<T>(&mut self, f: impl FnOnce(&mut Store) -> Result<T, String>) -> Result<T, String> {
        if self.lock.is_some() {
            return f(self);
        }
        let root = self.dirs.root();
        let l = lock(&root, "lock", true).map_err(|e| format!("{}: {e}", root.display()))?;
        self.lock = Some(l);
        self.state = read_state(&root);
        let done = f(self);
        self.lock = None;
        done
    }

    /// Change what is remembered.
    fn change<T>(&mut self, f: impl FnOnce(&mut Store) -> Result<T, String>) -> Result<T, String> {
        self.alone(|s| {
            let done = f(s)?;
            s.save()?;
            Ok(done)
        })
    }

    /// Only one program fetches a part at a time. `None`: `stop` was set while another one did.
    pub fn fetching(&self, id: &str, stop: &AtomicBool) -> std::io::Result<Option<Lock>> {
        loop {
            match lock(&self.dirs.download(), &format!("{id}.lock"), false) {
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                l => return l.map(Some),
            }
            if stop.load(std::sync::atomic::Ordering::Relaxed) {
                return Ok(None);
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    fn save(&self) -> Result<(), String> {
        let f = self.dirs.root().join(STATE);
        let t = serde_json::to_vec_pretty(&self.state).map_err(|e| e.to_string())?;
        flush::write(&f, &t).map_err(|e| format!("{}: {e}", f.display()))
    }

    fn held(&mut self, id: &str) -> &mut Held {
        self.state.parts.entry(id.into()).or_default()
    }

    pub fn remembered(&self, id: &str) -> Held {
        self.state.parts.get(id).cloned().unwrap_or_default()
    }

    /// Take a list that came from the web or a folder. An older one than the last is refused.
    pub fn take_list(&mut self, bytes: &[u8], keys: &[Key], now: u64) -> Result<(), Unread> {
        debug_assert!(bytes.len() as u64 <= LIST_MOST + 1);
        let l = List::open(bytes, keys)?;
        let last = self
            .state
            .serial
            .max(self.list.as_ref().map_or(0, |l| l.serial));
        if l.serial < last {
            return Err(Unread::Broken(format!(
                "the list is older ({}) than the last one ({last})",
                l.serial
            )));
        }
        let f = self.dirs.root().join(LAST);
        self.change(|s| {
            flush::write(&f, bytes).map_err(|e| format!("{}: {e}", f.display()))?;
            s.state.serial = s.state.serial.max(l.serial);
            s.state.looked = now;
            Ok(())
        })
        .map_err(Unread::Broken)?;
        self.list = Some(l);
        Ok(())
    }

    /// All versions of a part that a list has, the newest first. One in both lists counts once; the signed list wins, because it
    /// may have called the version back.
    pub fn releases(&self, id: &str) -> Vec<&Release> {
        let mut v: Vec<&Release> = vec![];
        for l in [&self.list, &self.shipped].into_iter().flatten() {
            for r in l.components.get(id).map_or(&[][..], |p| &p.releases) {
                if !v.iter().any(|h| h.version == r.version) {
                    v.push(r);
                }
            }
        }
        v.sort_by(|a, b| vercmp(&b.version, &a.version));
        v
    }

    pub fn release(&self, id: &str, version: &str) -> Option<&Release> {
        self.releases(id).into_iter().find(|r| r.version == version)
    }

    /// The versions that lie here, the newest first.
    pub fn installed(&self, id: &str) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(self.dirs.part(id).join(VERSIONS))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|n| plain(n) && self.dirs.version(id, n).join(card::CARD).is_file())
            .collect();
        v.sort_by(|a, b| vercmp(b, a));
        v
    }

    /// The version of ours that is in use. `None`: the copy beside Foyer or one of the user's own, or none at all.
    pub fn current(&self, id: &str) -> Option<String> {
        let to = std::fs::read_link(self.dirs.part(id).join(CURRENT)).ok()?;
        let v = to.file_name()?.to_str()?.to_string();
        self.dirs
            .version(id, &v)
            .join(card::CARD)
            .is_file()
            .then_some(v)
    }

    /// Does the user have it? Only an extension that comes along with Foyer can lie there and be off. Before there were extensions it
    /// was a piece of Foyer, so whoever had Foyer then has it.
    pub fn on(&self, k: &Known) -> bool {
        let before = || had_foyer(&self.dirs.data.join("lutris-console"));
        k.id != SPOTIFY || self.remembered(k.id).on.unwrap_or_else(before)
    }

    /// At the start of Foyer: from now on it is known who has the extension. `had`: what `had_foyer` said before this start made files.
    pub fn settle_on(&mut self, had: bool) {
        for k in KNOWN.iter().filter(|k| k.id == SPOTIFY) {
            if self.remembered(k.id).on.is_none() {
                let done = self.change(|s| {
                    s.held(k.id).on = Some(had);
                    Ok(())
                });
                if let Err(e) = done {
                    tracing::warn!("parts: {}: {e}", k.id);
                }
            }
        }
    }

    /// The copy that came with Foyer of an extension the user does not have.
    pub fn aside(&self, k: &Known) -> Option<Outside> {
        let there = || self.anywhere(k);
        (!self.on(k)).then(there).flatten()
    }

    /// Use that copy: nothing has to be fetched.
    pub fn take_aside(&mut self, k: &Known, facts: &Facts) -> Result<(), String> {
        self.change(|s| {
            s.held(k.id).on = Some(true);
            Ok(())
        })?;
        self.settle(facts);
        Ok(())
    }

    /// The copy that is not one of our folders: what came with Foyer, a system package, or the user's own.
    pub fn outside(&self, k: &Known) -> Option<Outside> {
        self.on(k).then(|| self.anywhere(k)).flatten()
    }

    fn anywhere(&self, k: &Known) -> Option<Outside> {
        // of both lists, what came with Foyer first: a copy that was made elsewhere has the version of the public one, and another
        // checksum
        let all: Vec<&Release> = [&self.shipped, &self.list]
            .into_iter()
            .flatten()
            .filter_map(|l| l.components.get(k.id))
            .flat_map(|p| &p.releases)
            .collect();
        outside::find(k, &self.dirs, &all)
    }

    /// The version that another one is held against: the one in use, but never that of the system when ours stands beside it.
    fn mine(&self, k: &Known) -> Option<String> {
        match beside(k) {
            true => self.current(k.id),
            false => self.used(k),
        }
    }

    /// The version in use, wherever it lies.
    pub fn used(&self, k: &Known) -> Option<String> {
        self.current(k.id)
            .or_else(|| self.outside(k).and_then(|o| o.version))
    }

    /// Is there one at all, ours or another?
    pub fn anywhere_used(&self, k: &Known) -> bool {
        self.current(k.id).is_some() || self.outside(k).is_some()
    }

    fn fits(&self, k: &Known, v: &str, f: &Facts) -> Result<(), Unfit> {
        let (c, sum) = Card::of(&self.dirs.version(k.id, v)).map_err(Unfit::System)?;
        fits::needs(&c.needs, k, f)?;
        match self.release(k.id, v) {
            Some(r) => fits::installed(r, &sum, f),
            None => Ok(()),
        }
    }

    /// Which copy should be used: the newest one that fits. `None`: the one outside, or none.
    fn choose(&self, k: &Known, f: &Facts) -> Option<String> {
        let h = self.remembered(k.id);
        let out = self.outside(k);
        if out.as_ref().is_some_and(|o| o.origin == Origin::Own) && !h.ours && !beside(k) {
            return None;
        }
        let may = |v: &str| {
            !h.failed.iter().any(|x| x.version == v)
                && h.back.as_ref().is_none_or(|b| {
                    vercmp(v, &b.from) == Ordering::Greater
                        || (!b.to.is_empty() && vercmp(v, &b.to) != Ordering::Greater)
                })
        };
        let best = self
            .installed(k.id)
            .into_iter()
            .find(|v| may(v) && self.fits(k, v, f).is_ok())?;
        // the copy outside is as good when it is not older: a later Foyer brought it
        let base = out
            .filter(|o| o.origin != Origin::Own && !beside(k))
            .and_then(|o| o.version)
            .filter(|v| may(v));
        match base {
            Some(b) if vercmp(&b, &best) != Ordering::Less => None,
            _ => Some(best),
        }
    }

    /// Work out which copy of every part is used, and make it so: at every start, and after every change. A part whose version fits
    /// no more (another Foyer, a system without its library) goes back to one that does; one that fits again comes back.
    pub fn settle(&mut self, facts: &Facts) -> Vec<Change> {
        // nothing was ever fetched: nothing is written either
        if !KNOWN.iter().any(|k| self.dirs.part(k.id).is_dir()) {
            return vec![];
        }
        self.alone(|s| Ok(s.settle_alone(facts)))
            .unwrap_or_else(|e| {
                tracing::error!("parts: {e}");
                vec![]
            })
    }

    /// The version that is to be used now. The controller service changes only when somebody can give the password; else what is
    /// remembered follows what systemd starts.
    fn wanted(&self, k: &Known, f: &Facts) -> Option<String> {
        match k.id == CONTROLLERS && !self.ask {
            true => root::named(&self.dirs).filter(|v| self.installed(k.id).contains(v)),
            false => self.choose(k, f),
        }
    }

    fn settle_alone(&mut self, facts: &Facts) -> Vec<Change> {
        self.refused = None;
        if let Some(v) = root::gave_up(&self.dirs)
            && self.current(CONTROLLERS).as_ref() == Some(&v)
            && let Some(k) = known(CONTROLLERS)
        {
            let _ = self.refuse(k, &v, "it ended again and again");
        }
        // parts that need others: begin with the newest of each, and take back until nothing changes
        let mut f = facts.clone();
        let versions = |s: &Store, f: &Facts| -> BTreeMap<String, String> {
            KNOWN
                .iter()
                .filter_map(|k| {
                    let v = s.wanted(k, f).or_else(|| s.outside(k)?.version)?;
                    Some((k.id.to_string(), v))
                })
                .collect()
        };
        f.parts = KNOWN
            .iter()
            .filter_map(|k| {
                let v = self.installed(k.id).into_iter().next();
                Some((k.id.to_string(), v.or_else(|| self.outside(k)?.version)?))
            })
            .collect();
        for _ in 0..KNOWN.len() + 1 {
            let now = versions(self, &f);
            if now == f.parts {
                break;
            }
            f.parts = now;
        }
        let mut out = vec![];
        for k in &KNOWN {
            if !self.dirs.part(k.id).is_dir() {
                continue;
            }
            let (have, want) = (self.current(k.id), self.wanted(k, &f));
            let again =
                k.id == CONTROLLERS && self.ask && !root::right(&self.dirs, want.as_deref());
            if have != want || again {
                let why = have
                    .as_ref()
                    .and_then(|v| self.fits(k, v, &f).err())
                    .map(|e| format!("{e:?}"));
                match self.switch(k, want.as_deref()) {
                    Ok(()) => out.push(Change {
                        id: k.id.into(),
                        from: have,
                        to: want,
                        why,
                    }),
                    Err(e) => {
                        tracing::error!("parts: {}: {e}", k.id);
                        if k.id == CONTROLLERS {
                            self.refused = Some(e);
                        }
                    }
                }
            } else {
                links::set(k.id, &self.dirs, have.as_deref());
            }
        }
        out
    }

    /// Use this version (`None`: the copy outside). The link is exchanged in one step.
    fn switch(&mut self, k: &Known, to: Option<&str>) -> Result<(), String> {
        if k.id == CONTROLLERS && !root::right(&self.dirs, to) {
            if !self.ask {
                return Err(root::ASKS.into());
            }
            root::switch(&self.dirs, to)?;
        }
        let have = self.mine(k);
        let outside = || self.outside(k).filter(|_| !beside(k))?.version;
        let new = to.map(String::from).or_else(outside);
        self.change(|s| {
            let h = s.held(k.id);
            if have != new {
                // the version before stays what it is when the same one comes again
                h.before = have.clone().or(h.before.take());
                h.trial = new
                    .clone()
                    .filter(|v| h.worked.as_ref() != Some(v))
                    .map(|version| Trial { version, bad: 0 });
            }
            if have != new {
                settings::keep(k, &s.dirs, have.as_deref());
            }
            if have != new && k.id == LUTRIS {
                // what did not work with the other Lutris may work with this one
                s.held(PICTURES).failed.clear();
            }
            // what is remembered comes first: a crash between the two leaves the old link, and the next start sets it
            s.save()?;
            let dir = s.dirs.part(k.id);
            let link = dir.join(CURRENT);
            let at = |e: std::io::Error| format!("{}: {e}", link.display());
            match to {
                Some(v) => {
                    let tmp = dir.join("current.new");
                    let _ = std::fs::remove_file(&tmp);
                    std::os::unix::fs::symlink(Path::new(VERSIONS).join(v), &tmp).map_err(at)?;
                    std::fs::rename(&tmp, &link).map_err(at)?;
                }
                None => match std::fs::remove_file(&link) {
                    Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(at(e)),
                    _ => {}
                },
            }
            // (one that was never fetched has no folder)
            if dir.is_dir() {
                flush::folder(&dir).map_err(at)?;
            }
            links::set(k.id, &s.dirs, to);
            if have != new {
                settings::fit(k, &s.dirs, to);
            }
            Ok(())
        })
    }

    /// An empty folder to unpack a version into.
    pub fn room_for(&self, id: &str, v: &str) -> Result<PathBuf, String> {
        let new = format!("new-{v}-{}", std::process::id());
        // as deep as `versions/V`: it is tried here, and our Lutris finds its base by the way from its own folder
        let dir = self.dirs.part(id).join(new).join(v);
        let at = |e: std::io::Error| format!("{}: {e}", dir.display());
        Self::leave_room(&dir).map_err(at)?;
        std::fs::create_dir_all(&dir).map_err(at)?;
        Ok(dir)
    }

    /// The folder of [`Store::room_for`] goes again.
    pub fn leave_room(dir: &Path) -> std::io::Result<()> {
        match std::fs::remove_dir_all(dir.parent().unwrap_or(dir)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }

    /// A version that was unpacked and tried goes to its place, and is used if it is the best one. One that is there already is
    /// replaced: that is how a damaged one is repaired.
    pub fn add(&mut self, k: &Known, v: &str, from: &Path, facts: &Facts) -> Result<(), String> {
        let was = self.remembered(k.id);
        self.alone(|s| {
            // one that the user switched off in Millennium stays so when a newer version comes by itself
            let off = k.id == STEAM_ADDON
                && s.used(k).is_some_and(|u| u != v)
                && !steam::enabled(&s.dirs);
            s.put(k, v, from)?;
            if k.id == STEAM_ADDON && !off {
                steam::wanted_on(&s.dirs);
            }
            s.settle(facts);
            if let Err(why) = s.undone(k, was) {
                // it is right, but is not used: it goes again, so that it is offered again
                if s.current(k.id).as_deref() != Some(v) {
                    let _ = std::fs::remove_dir_all(s.dirs.version(k.id, v));
                }
                if why == root::SILENT {
                    s.refuse(k, v, &why)?;
                }
                return Err(why);
            }
            s.prune(k.id, Some(v));
            Ok(())
        })?;
        // the service answered: that is all the work there is to see
        if k.id == CONTROLLERS && self.current(k.id).as_deref() == Some(v) {
            self.worked(k);
        }
        Ok(())
    }

    fn put(&mut self, k: &Known, v: &str, from: &Path) -> Result<(), String> {
        self.change(|s| {
            let to = s.dirs.version(k.id, v);
            let at = |e: std::io::Error| format!("{}: {e}", to.display());
            std::fs::create_dir_all(to.parent().unwrap_or(&to)).map_err(at)?;
            let old = s.dirs.part(k.id).join(format!("old-{v}"));
            let _ = std::fs::remove_dir_all(&old);
            if to.exists() {
                std::fs::rename(&to, &old).map_err(at)?;
            }
            if let Err(e) = std::fs::rename(from, &to) {
                let _ = std::fs::rename(&old, &to);
                return Err(at(e));
            }
            flush::folder(to.parent().unwrap_or(&to)).map_err(at)?;
            let _ = std::fs::remove_dir_all(&old);
            let h = s.held(k.id);
            h.failed.retain(|x| x.version != v);
            if k.id == SPOTIFY {
                h.on = Some(true);
            }
            // the user wants this one now
            h.back = h.back.take().filter(|b| b.from != v);
            Ok(())
        })
    }

    /// What waited for the end of Steam is done now, when it does not run.
    pub fn catch_up(&self) {
        if self.dirs.part(STEAM_ADDON).is_dir() {
            links::set(
                STEAM_ADDON,
                &self.dirs,
                self.current(STEAM_ADDON).as_deref(),
            );
        }
    }

    /// The part did its work: the version in use is good.
    pub fn worked(&mut self, k: &Known) {
        let v = self.used(k);
        let h = self.remembered(k.id);
        if v.is_none() || (h.worked == v && h.trial.is_none()) {
            return;
        }
        let done = self.change(|s| {
            let h = s.held(k.id);
            h.worked = v;
            h.trial = None;
            Ok(())
        });
        if let Err(e) = done {
            tracing::warn!("parts: {}: {e}", k.id);
        }
    }

    /// The part did not do its work. `broken`: it does not even start. A new version goes back to the one before when that one
    /// worked here: at once if it is broken, else after two failures in a row, because a part can fail for other reasons.
    pub fn failed(&mut self, k: &Known, why: &str, broken: bool, facts: &Facts) -> Option<Change> {
        let v = self.current(k.id)?;
        let h = self.remembered(k.id);
        let bad = h.trial.as_ref().map_or(0, |t| t.bad) + 1;
        let new_here = h.trial.is_some() && h.worked.is_some();
        if !broken && !(new_here && bad >= TRIES) {
            if h.trial.is_some() {
                let _ = self.change(|s| {
                    if let Some(t) = &mut s.held(k.id).trial {
                        t.bad = bad;
                    }
                    Ok(())
                });
            }
            return None;
        }
        self.refuse(k, &v, why).ok()?;
        self.settle(facts);
        Some(Change {
            id: k.id.into(),
            from: Some(v),
            to: self.used(k),
            why: Some(why.into()),
        })
    }

    /// Somebody is told once that this version is there. True: nobody was yet.
    pub fn tell(&mut self, id: &str, v: &str) -> bool {
        if self.remembered(id).told.as_deref() == Some(v) {
            return false;
        }
        let done = self.change(|s| {
            s.held(id).told = Some(v.into());
            Ok(())
        });
        done.is_ok()
    }

    /// Do not use this version again.
    pub fn refuse(&mut self, k: &Known, v: &str, why: &str) -> Result<(), String> {
        self.change(|s| {
            let h = s.held(k.id);
            h.failed.retain(|x| x.version != v);
            h.failed.push(Failed {
                version: v.into(),
                why: why.into(),
            });
            Ok(())
        })
    }

    /// The version the user can go back to. `None`: there is none.
    pub fn before(&self, k: &Known, facts: &Facts) -> Option<String> {
        let now = self.current(k.id)?;
        let h = self.remembered(k.id);
        let older = |v: &String| vercmp(v, &now) == Ordering::Less;
        // what it needs of the other parts has to be there now
        let mut facts = facts.clone();
        facts.parts.extend(
            KNOWN
                .iter()
                .filter_map(|k| Some((k.id.to_string(), self.used(k)?))),
        );
        let mut all: Vec<String> = self
            .installed(k.id)
            .into_iter()
            .filter(|v| self.fits(k, v, &facts).is_ok())
            .collect();
        all.extend(
            self.outside(k)
                .filter(|o| o.origin != Origin::Own && !beside(k))
                .and_then(|o| o.version),
        );
        let last = h.before.filter(|b| all.contains(b)).filter(older);
        last.or_else(|| {
            all.into_iter()
                .filter(older)
                .filter(|v| !h.failed.iter().any(|x| x.version == *v))
                .max_by(|a, b| vercmp(a, b))
        })
    }

    /// Go back to the version before. Gives it.
    pub fn back(&mut self, k: &Known, facts: &Facts) -> Result<String, String> {
        let from = self
            .current(k.id)
            .ok_or("there is nothing to go back from")?;
        let to = self.before(k, facts).ok_or("there is no version before")?;
        let was = self.remembered(k.id);
        self.change(|s| {
            let h = s.held(k.id);
            h.failed.retain(|x| x.version != to);
            h.back = Some(Back {
                from,
                to: to.clone(),
            });
            Ok(())
        })?;
        self.settle(facts);
        self.undone(k, was)?;
        Ok(to)
    }

    /// Use ours although there is one of the user's own, or the user's own again.
    pub fn prefer(&mut self, k: &Known, ours: bool, facts: &Facts) -> Result<(), String> {
        let was = self.remembered(k.id);
        self.change(|s| {
            s.held(k.id).ours = ours;
            Ok(())
        })?;
        self.settle(facts);
        self.undone(k, was)
    }

    /// Was the last change refused by the one who has to allow it? Then nothing is remembered of it.
    fn undone(&mut self, k: &Known, was: Held) -> Result<(), String> {
        let Some(why) = self.refused.take().filter(|_| k.id == CONTROLLERS) else {
            return Ok(());
        };
        self.change(|s| {
            *s.held(k.id) = was;
            Ok(())
        })?;
        Err(why)
    }

    /// Take an extension away. What it keeps of the user's (settings, recordings) lies elsewhere and stays.
    pub fn remove(&mut self, k: &Known) -> Result<(), String> {
        match k.id {
            // without it Foyer runs as well, and it is a service of the system
            CONTROLLERS if root::placed(&self.dirs) => root::switch(&self.dirs, None)?,
            _ if k.section == Section::Core => {
                return Err(format!("{} belongs to Foyer and cannot be removed", k.name));
            }
            _ => {}
        }
        self.change(|s| {
            s.switch(k, None)?;
            s.state.parts.remove(k.id);
            if k.id == SPOTIFY {
                s.held(k.id).on = Some(false);
            }
            let dir = s.dirs.part(k.id);
            match std::fs::remove_dir_all(&dir) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                    Err(format!("{}: {e}", dir.display()))
                }
                _ => Ok(()),
            }
        })
    }

    /// Use the copies that came with Foyer, for when an update did harm. Nothing is deleted: a newer version than the ones there are
    /// now is taken again. An extension has no such copy and stays.
    pub fn reset(&mut self, facts: &Facts) -> Vec<Change> {
        // (without the password the controller service stays, and then nothing else is remembered of it either)
        // (without ours there would be another library, and that helps nobody)
        // (without our package there is no other controller service to go back to)
        let service = self.ask && root::packaged(&self.dirs.system);
        let may = |k: &&Known| (service || k.id != CONTROLLERS) && !beside(k);
        let core = KNOWN.iter().filter(|k| k.section != Section::Extension);
        for k in core.filter(may).collect::<Vec<_>>() {
            let Some(from) = self.installed(k.id).into_iter().next() else {
                continue;
            };
            let to = self.outside(k).and_then(|o| o.version).unwrap_or_default();
            let _ = self.change(|s| {
                s.held(k.id).back = Some(Back { from, to });
                Ok(())
            });
        }
        self.settle(facts)
    }

    /// What there is for a part, held against what is in use.
    pub fn offer(&self, k: &Known, facts: &Facts) -> Offer {
        let mut o = Offer::default();
        let h = self.remembered(k.id);
        let used = self.mine(k);
        let serves = self.anywhere_used(k);
        for r in self.releases(k.id) {
            let newer = used
                .as_ref()
                .is_none_or(|u| vercmp(&r.version, u) == Ordering::Greater);
            // (with none here at all it can be tried again: what it missed on this PC may have come)
            let bad = serves && h.failed.iter().any(|x| x.version == r.version);
            if !newer || bad {
                continue;
            }
            // one the user left is no news any more
            if (h.back.as_ref()).is_some_and(|b| vercmp(&r.version, &b.from) != Ordering::Greater) {
                if o.left.is_none() && self.build(r, k, facts).is_ok() {
                    o.left = Some(r.clone());
                }
                continue;
            }
            match self.build(r, k, facts) {
                Ok(_) => {
                    o.fits = Some(r.clone());
                    break;
                }
                Err(why) => {
                    if o.not.is_none() && !matches!(why, Unfit::Blocked(_)) {
                        o.not = Some((r.clone(), why));
                    }
                }
            }
        }
        o
    }

    /// The version of a core part that lies packed beside this Foyer, as in its AppImage, when it is newer than ours that is in use,
    /// or when there is none here at all. What somebody chose stays: a build of their own, the normal program of the system, and the
    /// version they went back to. Our Lutris stands beside the system's, so it is used whatever the system has. The controller service takes
    /// the password, so it waits for somebody who asks.
    pub fn brought(&self, k: &Known, facts: &Facts) -> Option<&Release> {
        let out = self.outside(k);
        if k.section != Section::Core
            || k.id == CONTROLLERS
            || (self.current(k.id).is_none()
                && !beside(k)
                && out.is_some_and(|o| matches!(o.origin, Origin::Own | Origin::Spare)))
        {
            return None;
        }
        let (h, used) = (self.remembered(k.id), self.mine(k));
        let after = |r: &Release, v: &str| vercmp(&r.version, v) == Ordering::Greater;
        let all = self.shipped.as_ref()?.components.get(k.id)?;
        let mut may: Vec<&Release> = (all.releases.iter())
            .filter(|r| used.as_ref().is_none_or(|u| after(r, u)))
            .filter(|r| h.back.as_ref().is_none_or(|b| after(r, &b.from)))
            .filter(|r| !h.failed.iter().any(|x| x.version == r.version))
            // (called back in the list that was read last)
            .filter(|r| (self.release(k.id, &r.version)).is_some_and(|r| r.blocked.is_none()))
            .filter(|r| self.build(r, k, facts).is_ok_and(|b| self.lies_here(b)))
            .collect();
        may.sort_by(|a, b| vercmp(&b.version, &a.version));
        may.first().copied()
    }

    fn lies_here(&self, b: &Build) -> bool {
        let name = b.package.url.rsplit('/').next().unwrap_or_default();
        let dir = self.dirs.shipped.as_ref();
        !name.is_empty() && dir.is_some_and(|d| d.join(name).is_file())
    }

    /// Some version of it lies packed beside this Foyer.
    pub fn packed(&self, k: &Known) -> bool {
        let all = self.shipped.as_ref().and_then(|l| l.components.get(k.id));
        let mut builds = all.iter().flat_map(|c| &c.releases).flat_map(|r| &r.builds);
        builds.any(|b| self.lies_here(b))
    }

    /// The build of a version for this PC. What it needs of the other parts counts as it is now, or as their own update leaves it:
    /// [`crate::job::get`] brings that along.
    pub fn build<'a>(&self, r: &'a Release, k: &Known, facts: &Facts) -> Result<&'a Build, Unfit> {
        if r.needs.parts.is_empty() {
            return fits::build(r, k, facts);
        }
        let mut f = facts.clone();
        for (n, need) in needed(r, k) {
            let now = self.used(n);
            let v = match &now {
                Some(v) if vercmp(v, need) != Ordering::Less => now,
                _ => self.offer(n, facts).fits.map(|r| r.version).or(now),
            };
            f.parts.extend(v.map(|v| (n.id.to_string(), v)));
        }
        fits::build(r, k, &f)
    }

    /// Remove the versions nothing goes back to, and what a stopped update left. A program that still runs from one goes on: its
    /// file is only gone from the folder. `new`: one that was just fetched, and is not in use when there is one of the user's own.
    fn prune(&self, id: &str, new: Option<&str>) {
        let h = self.remembered(id);
        let new = new.map(String::from);
        let keep: Vec<String> = [
            self.current(id),
            h.before,
            h.worked,
            h.back.map(|b| b.to),
            new,
        ]
        .into_iter()
        .flatten()
        .collect();
        for v in self.installed(id) {
            if !keep.contains(&v) {
                let _ = std::fs::remove_dir_all(self.dirs.version(id, &v));
            }
        }
        for e in std::fs::read_dir(self.dirs.part(id))
            .into_iter()
            .flatten()
            .flatten()
        {
            let n = e.file_name();
            let n = n.to_string_lossy();
            if n.starts_with("old-") || n.starts_with("new-") {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
    }
}

/// The other parts a version needs, each with the first version that will do. They stand before it in the table, so this has an end.
pub fn needed<'a>(r: &'a Release, k: &Known) -> Vec<(&'static Known, &'a str)> {
    let first = KNOWN.iter().take_while(|n| n.id != k.id);
    first
        .filter_map(|n| Some((n, r.needs.parts.get(n.id)?.as_str())))
        .collect()
}

/// The program of a part that is used now, wherever it lies.
pub fn program(dirs: &Dirs, k: &Known) -> Option<PathBuf> {
    let ours = dirs.part(k.id).join(CURRENT).join(lco_base::parts::TREE);
    let ours = Some(ours.join(k.program)).filter(|p| outside::is_program(p));
    ours.or_else(|| Some(Store::open(dirs.clone(), &[]).outside(k)?.path))
}

/// The part of this name, in words for the command line when there is none.
pub fn named(id: &str) -> Result<&'static Known, String> {
    known(id).ok_or_else(|| {
        let all: Vec<&str> = KNOWN.iter().map(|k| k.id).collect();
        format!(
            "There is no part called {id:?}. There are: {}.",
            all.join(", ")
        )
    })
}
