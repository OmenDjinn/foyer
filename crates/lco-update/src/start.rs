//! The step at the start of the program: what waits goes in, a new version that did not start goes out. The one place
//! where installed files change (docs/updates.md). SPDX-License-Identifier: GPL-3.0-only

use crate::job::{probe, version_of};
use crate::place::{Places, same_file};
use crate::set::{Installed, Set, is, keep};
use crate::state::{Next, Say, Store, follow};
use crate::swap::{self, Fault, Found, Manifest};
use semver::Version;
use std::path::{Path, PathBuf};

/// A swap that ends the program is not begun more often than this.
const TRIES: u32 = 3;

/// The program that starts. It holds the app lock, is a copy that can change itself and no test run.
pub struct Me<'a> {
    pub version: &'a Version,
    /// the schema of `state.db` it writes
    pub db: i64,
    /// the file it runs from: `lco_base::installed::running`
    pub file: &'a Path,
    /// it was asked to show the safe screen
    pub safe: bool,
    /// it was started by this step: nothing goes in now
    pub again: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Go {
    /// the start goes on
    On,
    /// the installed program is another one now: start it
    Again,
}

/// The step. Nothing that fails here stops the start.
pub fn start(p: &Places, me: &Me) -> Go {
    follow(p);
    if !p.updates().is_dir() {
        return Go::On;
    }
    let mut s = Store::open(p);
    let before = s.state.clone();
    let finished = match finish(&mut s, false) {
        Ok(f) => f.is_some(),
        Err(_) => return Go::On,
    };
    // whatever was done above or by somebody else since this program was started
    if !same_file(me.file, &p.program()) {
        return if finished && !me.again {
            Go::Again
        } else {
            Go::On
        };
    }
    let id = Manifest::read(p).id();
    if s.state.installed != id {
        if s.state.next.is_some() || s.state.trial.is_some() || s.state.previous.is_some() {
            tracing::info!("updates: another build was installed: what was planned is forgotten");
        }
        s.state.others(id);
    }
    step_back(&mut s, me);
    trial(&mut s, me);
    let mut go = Go::On;
    if s.state.next.as_ref().is_some_and(|n| n.tries >= TRIES) {
        tracing::error!("updates: the last tries to exchange the files ended the program");
        s.state.not_in();
    }
    if let Some(n) = s
        .state
        .next
        .clone()
        .filter(|n| !me.again && (n.back || !me.safe))
    {
        tracing::info!(
            "updates: {} goes in for {}{}",
            n.set.version,
            me.version,
            if n.failed {
                ", which did not start"
            } else {
                ""
            }
        );
        // whatever ends the program in there must not end it at every start
        if let Some(n) = &mut s.state.next {
            n.tries += 1;
        }
        s.save_now();
        match put_in(&mut s, &n, me.version, me.db) {
            Ok(()) => go = Go::Again,
            Err(f) => {
                tracing::error!("updates: {} did not go in: {f:?}", n.set.version);
                if let Fault::Stuck(_) = f {
                    s.state.say = Some(Say::Stuck);
                } else {
                    // a program of the version that did not go in may have stayed, and is listed
                    s.state.installed = Manifest::read(p).id();
                    s.state.not_in();
                }
                // the journal of a swap that was put back
                if s.save_now() && !matches!(f, Fault::Stuck(_)) {
                    swap::forget(p);
                }
            }
        }
    }
    if go == Go::On && s.state != before {
        s.save_now();
    }
    go
}

/// Finish a swap that was stopped and write down what came of it. `None`: there was none, or nothing had been exchanged.
/// `Some(true)`: the older of its two versions is in now. `asked`: somebody wants it.
fn finish(s: &mut Store, asked: bool) -> Result<Option<bool>, String> {
    let p = s.places.clone();
    let older = match swap::recover(&p, asked) {
        None | Some(Found::Nothing) => return Ok(None),
        Some(Found::Done(j, id)) => {
            s.state.swapped(&j, id, &p);
            j.back
        }
        Some(Found::PutBack(j, id)) => {
            s.state.installed = id;
            s.state.not_in();
            !j.back
        }
        Some(Found::Stuck(e)) => {
            tracing::error!("updates: a swap that was stopped cannot be finished: {e}");
            s.state.say = Some(Say::Stuck);
            s.save_now();
            return Err(e);
        }
    };
    if s.save_now() {
        swap::forget(&p);
    }
    Ok(Some(older))
}

/// Count this start of a new version; when the last one did not end well, the version before goes in.
fn trial(s: &mut Store, me: &Me) {
    let Some(t) = &mut s.state.trial else { return };
    let boot = boot_id();
    if t.version != *me.version {
        s.state.trial = None;
    } else if t.starts == 0 {
        // the safe screen shows whether it runs just as little as `--version`
        if !me.safe {
            t.starts = 1;
            t.boot = boot;
        }
    } else if t.starts == 1 && t.boot != boot {
        // the PC went down with it: that may not have been its fault
        t.starts = 2;
        t.boot = boot;
    } else {
        tracing::warn!("updates: {} did not start", t.version);
        s.state.trial = None;
        s.state.next = s.state.previous.clone().map(|set| Next {
            failed: true,
            ..Next::back(set)
        });
    }
}

/// After a way back: a database this version cannot write goes aside, and the copy from before the update is taken.
fn step_back(s: &mut Store, me: &Me) {
    if !s.state.stepped {
        return;
    }
    let f = s.places.data.join("lutris-console/state.db");
    match lco_state::step_back::step_back(&f) {
        Ok(v) => {
            s.state.stepped = false;
            if let Some(v) = v {
                tracing::warn!(
                    "updates: state.db had schema {v}, this version writes {}: the copy from before the update is taken",
                    me.db
                );
            }
        }
        // the next start tries it again: until then this version only reads that database
        Err(e) => tracing::error!("updates: the state.db of before was not taken: {e}"),
    }
}

/// Put a set in. The version that is in now is `version`.
fn put_in(s: &mut Store, n: &Next, version: &Version, db: i64) -> Result<(), Fault> {
    let p = s.places.clone();
    let to = Set::open(&p.sets(), &n.set.id)
        .and_then(|t| t.check().map(|()| t))
        .map_err(Fault::Nothing)?;
    // it ran when it was made ready; the system may have changed since
    probe(&to.program(), &to.list.version, &p).map_err(Fault::Nothing)?;
    let about = s.state.about.clone().filter(|a| a.version == *version);
    let now = Installed {
        version,
        db,
        release: about.as_ref().map(|a| (a.time, a.notes.as_str())),
    };
    let (from, changed) = keep(&p, &p.sets(), &to.list, &now).map_err(Fault::Nothing)?;
    put_aside(&p, &from, &changed);
    let (j, id) = swap::run(&p, &to, &from, n.back, changed.len())?;
    s.state.swapped(&j, id, &p);
    if s.save_now() {
        swap::forget(&p);
    }
    Ok(())
}

/// Files the user had changed stay in `updates/changed`, also when the set they are in is long gone.
fn put_aside(p: &Places, from: &Set, changed: &[String]) {
    let dir = p.updates().join("changed");
    for rel in changed {
        // another one may be there from an earlier update of the same version: that one stays too
        let version = &from.list.version;
        let mut to = dir.join(version.to_string()).join(rel);
        let mut n = 1;
        while to.exists() && !is(&to, &from.list.files[rel]) {
            n += 1;
            to = dir.join(format!("{version}-{n}")).join(rel);
        }
        let done = std::fs::create_dir_all(to.parent().unwrap_or(&to))
            .and_then(|()| crate::set::copy(&from.file(rel), &to, rel));
        match done {
            Ok(()) => tracing::warn!(
                "updates: {rel} was changed by hand, kept as {}",
                to.display()
            ),
            Err(e) => tracing::error!("updates: {}: {e}", to.display()),
        }
    }
}

/// `--undo-update`: put the version of before back without starting the installed one, which may not even get to its step.
/// For the holder of the app lock; the program that runs may be the installed one or the one of the version of before.
pub fn undo(p: &Places) -> Result<Version, String> {
    follow(p);
    let mut s = Store::open(p);
    // the one that was half in is out already: that was it
    if finish(&mut s, true)? == Some(true) {
        return version_of(&p.program(), p);
    }
    s.bind();
    let none = "there is no version before this one";
    let set = s.state.previous.clone().ok_or(none)?;
    let now = s
        .state
        .about
        .clone()
        .ok_or("the installed version did not come with an update")?;
    // after a way back the kept one is the newer one
    if set.version.cmp_precedence(&now.version).is_gt() {
        return Err(none.into());
    }
    let n = Next::back(set);
    s.state.next = Some(n.clone());
    put_in(&mut s, &n, &now.version, now.db).map_err(|f| match f {
        Fault::Nothing(e) | Fault::PutBack(e) | Fault::Stuck(e) => e,
    })?;
    Ok(n.set.version)
}

const STEAM_ENV: &str = "lco-steam-env";

/// It says that the copy of the program below is ours.
fn steam_env_mark(p: &Places) -> PathBuf {
    p.data.join("lutris-console/steam-env-from-appimage")
}

/// The add-on for Steam is used from now on: with an AppImage the program it names gets its copy. One that is there already is of
/// somebody else, or is renewed below.
pub fn add_steam_env(p: &Places, bin: &Path) {
    if p.image.is_none() || !bin.join(STEAM_ENV).is_file() || p.bin.join(STEAM_ENV).exists() {
        return;
    }
    let mark = steam_env_mark(p);
    let done = std::fs::create_dir_all(mark.parent().unwrap_or(&p.data))
        .and_then(|()| std::fs::write(&mark, ""));
    match done {
        Ok(()) => renew_steam_env(p, bin),
        Err(e) => tracing::error!("updates: {}: {e}", mark.display()),
    }
}

/// The add-on is gone: so is the copy, when it was ours.
pub fn drop_steam_env(p: &Places) {
    let mark = steam_env_mark(p);
    if mark.is_file() {
        let _ = std::fs::remove_file(p.bin.join(STEAM_ENV));
        let _ = std::fs::remove_file(mark);
    }
}

/// Steam's launch options name `lco-steam-env` at a fixed place. With an AppImage that is a copy which `AppRun --steam-addon` or
/// [`add_steam_env`] made, and a mark says so. Once another version runs it is renewed from that image, whose programs lie in `bin`.
pub fn renew_steam_env(p: &Places, bin: &Path) {
    let mark = steam_env_mark(p);
    let (new, at) = (bin.join(STEAM_ENV), p.bin.join(STEAM_ENV));
    if p.image.is_none() || !mark.is_file() || !new.is_file() {
        return;
    }
    // one that `scripts/install.sh` put there belongs to that install
    let home = Places {
        image: None,
        ..p.clone()
    };
    let same = || std::fs::read(&new).ok() == std::fs::read(&at).ok();
    if Manifest::read(&home).sum(&at).is_some() || same() {
        return;
    }
    // a game that starts now gets the one or the other, whole
    let waits = p.bin.join(".lco-steam-env.new");
    let done = std::fs::create_dir_all(&p.bin)
        .and_then(|()| crate::set::copy(&new, &waits, "bin/lco-steam-env"))
        .and_then(|()| std::fs::rename(&waits, &at));
    match done {
        Ok(()) => tracing::info!("updates: {} was renewed", at.display()),
        Err(e) => tracing::error!("updates: {}: {e}", at.display()),
    }
}

/// The kernel's id of this start of the PC.
fn boot_id() -> String {
    std::fs::read_to_string("/proc/sys/kernel/random/boot_id")
        .unwrap_or_default()
        .trim()
        .into()
}

#[cfg(test)]
#[path = "start_tests.rs"]
mod tests;
