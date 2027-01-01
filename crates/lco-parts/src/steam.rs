//! The add-on that Foyer puts into Steam. Steam reads it by way of Millennium, from Millennium's own folder, and only when it starts. So
//! there is one copy of it on a PC, a copy of the version that `current` names, and it is exchanged while Steam is closed. Until then
//! the one before goes on. What Foyer Setup put there before is kept aside, for the way back. SPDX-License-Identifier: GPL-3.0-only

use crate::parts::STEAM_ADDON;
use crate::store::Dirs;
use lco_base::parts::TREE;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Its folder at Millennium, and its name in the list of those that are switched on.
const NAME: &str = "lutris-console";
/// An older one that does the same work: two of them would undo each other.
const REPLACED: &str = "global_launch_options";
/// Where it lies in a version.
pub const PLUGIN: &str = "plugin";
/// The one that was there before ours.
const KEPT: &str = "kept";
/// It is to be switched on in Millennium the next time.
const ON: &str = "switch-on";
/// So long Steam may take to close.
const CLOSES: Duration = Duration::from_secs(60);

/// Why nothing was changed yet.
pub const RUNS: &str = "Steam is running";

pub fn place(d: &Dirs) -> PathBuf {
    d.data.join("millennium/plugins").join(NAME)
}

fn config(d: &Dirs) -> PathBuf {
    d.config.join("millennium/config.json")
}

fn kept(d: &Dirs) -> PathBuf {
    d.part(STEAM_ADDON).join(KEPT)
}

/// Is Millennium on this PC? Without it Steam reads no add-on.
pub fn millennium(system: &Path) -> bool {
    let lib = std::fs::read_dir(system.join("usr/lib/millennium"));
    lib.into_iter()
        .flatten()
        .flatten()
        .any(|e| e.file_name().to_string_lossy().starts_with("libmillennium"))
}

/// Does the user's Steam run, or start?
pub fn runs(d: &Dirs) -> bool {
    // SAFETY: a plain system call
    let uid = unsafe { libc::getuid() };
    lco_base::steam::running_in(&d.system.join("proc"), uid)
}

/// The version an add-on says it is.
pub fn version(dir: &Path) -> Option<String> {
    let v: Value = serde_json::from_slice(&std::fs::read(dir.join("plugin.json")).ok()?).ok()?;
    Some(v["version"].as_str()?.to_string())
}

/// Every file below a folder, by its path from there.
fn files(dir: &Path) -> Vec<PathBuf> {
    let (mut out, mut todo) = (vec![], vec![dir.to_path_buf()]);
    while let Some(at) = todo.pop() {
        for e in std::fs::read_dir(at).into_iter().flatten().flatten() {
            match e.path() {
                p if p.is_dir() => todo.push(p),
                p => out.extend(p.strip_prefix(dir).map(Path::to_path_buf)),
            }
        }
    }
    out.sort();
    out
}

fn same(a: &Path, b: &Path) -> bool {
    let l = files(a);
    let is = |f: &PathBuf| matches!((std::fs::read(a.join(f)), std::fs::read(b.join(f))), (Ok(x), Ok(y)) if x == y);
    !l.is_empty() && l == files(b) && l.iter().all(is)
}

fn plugin(d: &Dirs, v: &str) -> PathBuf {
    d.version(STEAM_ADDON, v).join(TREE).join(PLUGIN)
}

/// The version of ours that lies at Millennium.
fn put_there(d: &Dirs) -> Option<String> {
    let at = place(d);
    let all = std::fs::read_dir(d.part(STEAM_ADDON).join("versions")).ok()?;
    all.flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .find(|v| same(&at, &plugin(d, v)))
}

/// The add-on that is no part: Foyer Setup put it there, or the user.
pub fn outside(d: &Dirs) -> Option<PathBuf> {
    let there = |p: PathBuf| p.join("plugin.json").is_file().then_some(p);
    match put_there(d) {
        Some(_) => there(kept(d)),
        None => there(place(d)),
    }
}

fn read(d: &Dirs) -> Option<Value> {
    serde_json::from_slice(&std::fs::read(config(d)).ok()?).ok()
}

/// Is it switched on in Millennium?
pub fn enabled(d: &Dirs) -> bool {
    read(d).is_some_and(|v| {
        let l = v["plugins"]["enabledPlugins"].as_array();
        l.is_some_and(|l| l.iter().any(|n| n == NAME))
    })
}

/// Switch it on or off there. Millennium writes that file while Steam runs, so only when it does not.
fn switch(d: &Dirs, on: bool) -> Result<(), String> {
    let at = config(d);
    let err = |e: String| format!("{}: {e}", at.display());
    let mut v = match read(d) {
        Some(v) => v,
        None if !on => return Ok(()),
        // it is written when Steam starts with Millennium for the first time
        None => return Err("Steam has not run with Millennium yet".into()),
    };
    let old: Vec<Value> = (v["plugins"]["enabledPlugins"].as_array())
        .cloned()
        .unwrap_or_default();
    let mut new = old.clone();
    new.retain(|n| n != NAME && !(on && n == REPLACED));
    if on {
        new.push(NAME.into());
    }
    if new == old {
        return Ok(());
    }
    if !v["plugins"].is_object() {
        v["plugins"] = json!({});
    }
    v["plugins"]["enabledPlugins"] = new.into();
    // one copy of how it was before Foyer ever wrote it
    let was = at.with_file_name("config.json.before-foyer");
    if !was.exists() {
        std::fs::copy(&at, &was).map_err(|e| err(e.to_string()))?;
    }
    let t = serde_json::to_vec_pretty(&v).map_err(|e| err(e.to_string()))?;
    lco_update::flush::write(&at, &t).map_err(|e| err(e.to_string()))
}

/// The user asked for this version: it is switched on with it, also when it was switched off in Millennium.
pub fn wanted_on(d: &Dirs) {
    let at = d.part(STEAM_ADDON).join(ON);
    if let Err(e) = std::fs::write(&at, "") {
        tracing::warn!("parts: {}: {e}", at.display());
    }
}

/// Is everything at Millennium as it should be for the version `v` (`None`: none of ours)?
fn right(d: &Dirs, v: Option<&str>) -> bool {
    let files = match v {
        Some(v) => same(&place(d), &plugin(d, v)),
        None => put_there(d).is_none(),
    };
    files && (enabled(d) || !d.part(STEAM_ADDON).join(ON).exists())
}

fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    for f in files(from) {
        let at = to.join(&f);
        std::fs::create_dir_all(at.parent().unwrap_or(to))?;
        std::fs::copy(from.join(&f), &at)?;
    }
    Ok(())
}

fn clear(p: &Path) -> std::io::Result<()> {
    match std::fs::remove_dir_all(p) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Put the version `v` where Steam reads it. While Steam runs nothing is changed: [`RUNS`].
pub fn set(d: &Dirs, v: Option<&str>) -> Result<(), String> {
    if right(d, v) {
        return Ok(());
    }
    if runs(d) {
        return Err(RUNS.into());
    }
    let (at, kept) = (place(d), kept(d));
    let err = |e: std::io::Error| format!("{}: {e}", at.display());
    let theirs = put_there(d).is_none() && at.join("plugin.json").is_file();
    match v {
        Some(v) => {
            let new = at.with_file_name(format!("{NAME}.new"));
            clear(&new).map_err(err)?;
            std::fs::create_dir_all(&new).map_err(err)?;
            copy(&plugin(d, v), &new).map_err(err)?;
            if theirs {
                clear(&kept).map_err(err)?;
                copy(&at, &kept).map_err(err)?;
            }
            clear(&at).map_err(err)?;
            std::fs::rename(&new, &at).map_err(err)?;
        }
        None if theirs => {}
        None => {
            clear(&at).map_err(err)?;
            match kept.is_dir() {
                true => {
                    copy(&kept, &at).map_err(err)?;
                    clear(&kept).map_err(err)?;
                }
                false => switch(d, false)?,
            }
        }
    }
    let on = d.part(STEAM_ADDON).join(ON);
    if on.exists() && at.is_dir() {
        switch(d, true)?;
        std::fs::remove_file(&on).map_err(err)?;
    }
    Ok(())
}

/// What a new version still waits for. `None`: nothing.
pub fn waits(d: &Dirs, v: Option<&str>) -> Option<String> {
    match right(d, v) {
        true => None,
        false if runs(d) => Some(RUNS.into()),
        // it was tried when Foyer started, and could not be done
        false => Some(match read(d) {
            None => "Steam has not run with Millennium yet".into(),
            Some(_) => "it is put in when Foyer starts the next time".into(),
        }),
    }
}

/// It goes: what lies at Millennium, whoever put it there, and its place in the list.
pub fn take_away(d: &Dirs) -> Result<(), String> {
    if runs(d) {
        return Err(RUNS.into());
    }
    let at = place(d);
    clear(&at).map_err(|e| format!("{}: {e}", at.display()))?;
    switch(d, false)
}

/// The launch options of games that it changed and has not put back yet: a Steam that ended in the middle of a start leaves them, and
/// the add-on puts them back when Steam starts the next time. Without it they would stay.
pub fn owes(d: &Dirs) -> bool {
    let at = d.state.join("lutris-console/steam-plugin/originals.json");
    let v: Option<Value> = std::fs::read(at)
        .ok()
        .and_then(|t| serde_json::from_slice(&t).ok());
    v.is_some_and(|v| v["apps"].as_object().is_some_and(|m| !m.is_empty()))
}

/// Does a game of Steam run? All of them are children of its `reaper`.
fn plays(d: &Dirs) -> bool {
    let all = std::fs::read_dir(d.system.join("proc"));
    all.into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().parse::<u32>().is_ok())
        .filter_map(|e| std::fs::read(e.path().join("cmdline")).ok())
        .any(|c| {
            let mut a = c.split(|b| *b == 0);
            a.next().is_some_and(|p| p.ends_with(b"reaper")) && a.next() == Some(b"SteamLaunch")
        })
}

/// Start it again, as somebody would who clicks on it: started quietly right after its end it stayed without a window and signed off.
pub fn start(d: &Dirs) {
    let program = d.system.join("usr/bin/steam");
    let mut c = Command::new("setsid");
    c.arg("-f").arg(&program);
    if d.system == Path::new("/") {
        // a program of its own, not one of the terminal that asked for it
        let mut own = Command::new("systemd-run");
        own.args(["--user", "--quiet", "--collect"]).arg(&program);
        own.stdin(Stdio::null()).stdout(Stdio::null());
        if own
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
        {
            return;
        }
    }
    c.stdin(Stdio::null()).stdout(Stdio::null());
    if let Err(e) = c.stderr(Stdio::null()).status() {
        tracing::warn!("parts: Steam did not start again: {e}");
    }
}

/// Close Steam, and wait until it is. True: it ran. Never under a game.
pub fn close(d: &Dirs) -> Result<bool, String> {
    if !runs(d) {
        return Ok(false);
    }
    if plays(d) {
        return Err("a game of Steam is running".into());
    }
    let program = d.system.join("usr/bin/steam");
    let mut c = Command::new(program);
    c.arg("-shutdown").stdin(Stdio::null());
    c.stdout(Stdio::null()).stderr(Stdio::null());
    let mut asked = c.spawn().map_err(|e| format!("Steam did not close: {e}"))?;
    let since = Instant::now();
    while since.elapsed() < CLOSES {
        let _ = asked.try_wait();
        if !runs(d) {
            return Ok(true);
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    Err("Steam did not close".into())
}
