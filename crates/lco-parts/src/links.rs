//! What lies outside of the folder of a part and points into it. Only Foyer's own code makes these, never a package.
//! SPDX-License-Identifier: GPL-3.0-only

use crate::outside::{SETUP, places};
use crate::parts::{
    CONTROLLERS, LUDUSAVI, PRESENTMON, RECORDER, SCSKILLER, STEAM_ADDON, STEAMINPUT, known,
};
use crate::store::Dirs;
use lco_base::parts::{CURRENT, TREE};
use serde_json::Value;
use std::path::{Path, PathBuf};

const HELPER: &str = "gsr-kms-server";
const LAYER: &str = "vulkan/implicit_layer.d/VkLayer_presentmon.json";
const LAYER_LIB: &str = "lib/libVkLayer_presentmon.so";
/// The user's own file, while ours takes its place.
const KEPT: &str = "kept-VkLayer_presentmon.json";

/// Make what points to the part `id` right for the version `v`; `None`: none of ours is in use.
pub fn set(id: &str, d: &Dirs, v: Option<&str>) {
    let done = match id {
        RECORDER => helper(d, v),
        PRESENTMON => layer(d, v),
        SCSKILLER => entries(d, v),
        LUDUSAVI => window(d, v),
        STEAMINPUT => timer(d, v),
        // (that it waits for the end of Steam is no fault: its page says so)
        STEAM_ADDON => {
            let done = crate::steam::set(d, v);
            // (one that Foyer Setup put there needs it too)
            starter(d, v.is_some() || crate::steam::place(d).is_dir());
            match done {
                Err(e) if e == crate::steam::RUNS => Ok(()),
                r => r.map_err(std::io::Error::other),
            }
        }
        _ => Ok(()),
    };
    if let Err(e) = done {
        tracing::warn!("parts: {id}: {e}");
    }
}

/// Is what points to it right? In words when it is not.
pub fn check(id: &str, d: &Dirs) -> Result<(), String> {
    match id {
        PRESENTMON if !ours(d) => Err("Vulkan does not know its layer".into()),
        CONTROLLERS if !crate::root::right(d, current(d, id).as_deref()) => {
            Err("the system starts another one".into())
        }
        _ => Ok(()),
    }
}

/// The add-on writes the program `lco-steam-env` into the launch options of Steam. An image of Foyer has no fixed place for it.
fn starter(d: &Dirs, on: bool) {
    use lco_update::start::{add_steam_env, drop_steam_env};
    let bin = std::env::current_exe().ok();
    let bin = bin.as_deref().and_then(Path::parent);
    let places = lco_update::place::Places::from_env();
    if let (true, Some(p), Some(bin)) = (d.system == Path::new("/"), places, bin) {
        match on {
            true => add_steam_env(&p, bin),
            false => drop_steam_env(&p),
        }
    }
}

/// The recorder looks for its helper beside itself, then on `PATH`. Ours has a right that only root can give it, so it lies elsewhere.
fn helper(d: &Dirs, v: Option<&str>) -> std::io::Result<()> {
    let Some(v) = v else { return Ok(()) };
    let link = d.version(RECORDER, v).join(TREE).join("bin").join(HELPER);
    let theirs = crate::fits::helper(&d.system);
    let have = std::fs::read_link(&link).ok();
    if have == theirs {
        return Ok(());
    }
    if have.is_some() {
        std::fs::remove_file(&link)?;
    }
    theirs.map_or(Ok(()), |t| std::os::unix::fs::symlink(t, &link))
}

/// SCSKiller writes itself into the menu, the programs that start with the desktop, and a timer: each with the full path of its
/// file, which changes with every version. They are led to the one in use. One that names nothing any more goes.
fn entries(d: &Dirs, v: Option<&str>) -> std::io::Result<()> {
    const NAME: &str = "com.BlueHeisenberg.SCSKiller.desktop";
    let Some(k) = known(SCSKILLER) else {
        return Ok(());
    };
    let to = match v {
        Some(v) => Some(d.version(SCSKILLER, v).join(TREE).join(k.program)),
        None => places(k, d).into_iter().find(|p| {
            // (the bare program of a package has entries of its own)
            crate::outside::is_program(p) && p.extension().is_some()
        }),
    };
    let (ours, setup) = (d.part(SCSKILLER), d.home.join(SETUP));
    let mine = |p: &str| Path::new(p).starts_with(&ours) || Path::new(p) == setup;
    let unit = d.config.join("systemd/user/scskiller-rewarm.service");
    for (at, begin) in [
        (d.data.join("applications").join(NAME), "TryExec="),
        (d.config.join("autostart").join(NAME), "TryExec="),
        (unit.clone(), "ConditionFileIsExecutable="),
    ] {
        let Ok(t) = std::fs::read_to_string(&at) else {
            continue;
        };
        let named = t.lines().find_map(|l| l.strip_prefix(begin));
        let Some(named) = named.filter(|_| t.contains("X-SCSKiller")) else {
            continue;
        };
        match &to {
            // while ours is used, or when the entry leads into our folder
            Some(to) if v.is_some() || mine(named) => {
                let to = to.to_string_lossy();
                if named == to {
                    continue;
                }
                lco_update::flush::write(&at, t.replace(named, &to).as_bytes())?;
            }
            None if mine(named) => {
                std::fs::remove_file(&at)?;
            }
            _ => continue,
        }
        if at == unit && d.system == Path::new("/") {
            let mut c = std::process::Command::new("systemctl");
            c.args(["--user", "daemon-reload"]);
            let _ = lco_update::job::answer(&mut c, std::time::Duration::from_secs(10));
        }
    }
    Ok(())
}

/// The window of our Ludusavi stands in the menu, as it does with its package. The entry goes through `current`, so an update does not
/// touch it.
fn window(d: &Dirs, v: Option<&str>) -> std::io::Result<()> {
    const NAME: &str = "applications/org.lutrisconsole.Ludusavi.desktop";
    let at = d.data.join(NAME);
    let now = d.part(LUDUSAVI).join(CURRENT).join(TREE);
    let program = now.join("bin/ludusavi-smartsync");
    let have = std::fs::read_to_string(&at).unwrap_or_default();
    let ours = have.contains(&*program.to_string_lossy());
    let Some(v) = v else {
        return match ours {
            true => std::fs::remove_file(&at),
            false => Ok(()),
        };
    };
    if !have.is_empty() && !ours {
        // somebody made one of their own
        return Ok(());
    }
    let share = d.version(LUDUSAVI, v).join(TREE).join("share");
    let Ok(t) = std::fs::read_to_string(share.join(NAME)) else {
        return Ok(());
    };
    let p = program.to_string_lossy();
    let icon = now.join("share/icons/org.lutrisconsole.Ludusavi.svg");
    let t: Vec<String> = (t.lines())
        .map(|l| match l.split_once('=') {
            Some(("Exec", _)) => format!("Exec=\"{p}\" gui\nTryExec={p}"),
            Some(("Icon", _)) => format!("Icon={}", icon.display()),
            _ => l.into(),
        })
        .collect();
    let t = t.join("\n") + "\n";
    if t == have {
        return Ok(());
    }
    if let Some(dir) = at.parent() {
        std::fs::create_dir_all(dir)?;
    }
    lco_update::flush::write(&at, t.as_bytes())
}

fn library(d: &Dirs) -> PathBuf {
    d.part(PRESENTMON).join(CURRENT).join(TREE).join(LAYER_LIB)
}

fn read(p: &Path) -> Option<Value> {
    serde_json::from_slice(&std::fs::read(p).ok()?).ok()
}

/// Does the file Vulkan reads name our library?
fn ours(d: &Dirs) -> bool {
    let named = read(&d.data.join(LAYER));
    named.is_some_and(|v| v["layer"]["library_path"].as_str().map(Path::new) == Some(&library(d)))
}

/// Vulkan finds the layer by a file in the data folder. It names `current`, so an update does not touch it. A file of the user's own
/// is kept aside and comes back when ours is removed.
fn layer(d: &Dirs, v: Option<&str>) -> std::io::Result<()> {
    let at = d.data.join(LAYER);
    let kept = d.part(PRESENTMON).join(KEPT);
    let Some(v) = v else {
        if ours(d) {
            std::fs::remove_file(&at)?;
        }
        if kept.is_file() && !at.exists() {
            // the folder of the part may be removed next
            std::fs::copy(&kept, &at)?;
            std::fs::remove_file(&kept)?;
        }
        return Ok(());
    };
    let theirs = d
        .version(PRESENTMON, v)
        .join(TREE)
        .join("share")
        .join(LAYER);
    let mut json = read(&theirs)
        .ok_or_else(|| std::io::Error::other(format!("{}: not readable", theirs.display())))?;
    json["layer"]["library_path"] = library(d).to_string_lossy().into();
    if read(&at).as_ref() == Some(&json) {
        return Ok(());
    }
    if at.is_file() && !ours(d) && !kept.exists() {
        std::fs::copy(&at, &kept)?;
    }
    if let Some(dir) = at.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let text = serde_json::to_vec_pretty(&json).map_err(std::io::Error::other)?;
    lco_update::flush::write(&at, &text)
}

/// The version of a part that is in use.
fn current(d: &Dirs, id: &str) -> Option<String> {
    let to = std::fs::read_link(d.part(id).join(CURRENT)).ok()?;
    Some(to.file_name()?.to_str()?.to_string())
}

const SHIM: &str = "steaminput-shim";
const OURS: &str = "# Foyer: the Steam Input fix in the version that its Updates installed";

/// The timer of the Steam Input fix. Its files in the home folder go before those of a package, and lead through `current`. Whether it
/// is switched on is not touched here.
fn timer(d: &Dirs, v: Option<&str>) -> std::io::Result<()> {
    let units = d.config.join("systemd/user");
    let program = d
        .part(STEAMINPUT)
        .join(CURRENT)
        .join(TREE)
        .join("bin")
        .join(SHIM);
    let program = program.to_string_lossy().replace('%', "%%");
    let service = format!(
        "{OURS}\n[Unit]\nDescription=Install or remove the Steam Input fix in the games of Steam\n\n[Service]\nType=oneshot\nExecStart=\"{program}\" apply\nNice=10\nIOSchedulingClass=idle\n"
    );
    let timer = format!(
        "{OURS}\n[Unit]\nDescription=Keep the Steam Input fix in the games of Steam\n\n[Timer]\nOnStartupSec=20s\nOnUnitActiveSec=2min\nAccuracySec=15s\n\n[Install]\nWantedBy=timers.target\n"
    );
    let mut other = false;
    for (end, text) in [("service", service), ("timer", timer)] {
        let at = units.join(format!("{SHIM}.{end}"));
        let have = std::fs::read_to_string(&at).unwrap_or_default();
        // one the user made stays
        if !have.is_empty() && !have.starts_with(OURS) || v.is_some() && have == text {
            continue;
        }
        match v {
            Some(_) => {
                std::fs::create_dir_all(&units)?;
                lco_update::flush::write(&at, text.as_bytes())?;
            }
            None if have.is_empty() => continue,
            None => std::fs::remove_file(&at)?,
        }
        other = true;
    }
    if other && d.system == Path::new("/") {
        user_units(&["daemon-reload"]);
    }
    Ok(())
}

fn user_units(args: &[&str]) -> Option<String> {
    let mut c = std::process::Command::new("systemctl");
    c.arg("--user").args(args);
    lco_update::job::answer(&mut c, std::time::Duration::from_secs(10)).ok()
}

/// Foyer goes, and the timer of the fix with it, when it is ours.
pub(crate) fn stop_timer(d: &Dirs) {
    let at = d.config.join(format!("systemd/user/{SHIM}.timer"));
    let ours = std::fs::read_to_string(at).is_ok_and(|t| t.starts_with(OURS));
    if ours && d.system == Path::new("/") {
        user_units(&["disable", "--now", "steaminput-shim.timer"]);
    }
}

/// Is the fix's timer switched on? `None`: it is not on this PC.
pub fn fix_on() -> Option<bool> {
    let t = user_units(&[
        "show",
        "steaminput-shim.timer",
        "-p",
        "LoadState",
        "-p",
        "UnitFileState",
    ])?;
    let has = |l: &str| t.lines().any(|x| x == l);
    has("LoadState=loaded").then(|| has("UnitFileState=enabled"))
}

/// Switches the fix on or off for this user. Off also takes it out of the games it is in.
pub fn switch_fix(on: bool) -> Result<(), String> {
    let end = std::time::Duration::from_secs(60);
    let mut units = std::process::Command::new("systemctl");
    let word = if on { "enable" } else { "disable" };
    units.args(["--user", word, "--now", "steaminput-shim.timer"]);
    lco_update::job::answer(&mut units, end)?;
    if !on {
        let program = lco_base::parts::file(STEAMINPUT, "bin/steaminput-shim");
        let program = program.unwrap_or_else(|| SHIM.into());
        let mut c = std::process::Command::new(program);
        lco_update::job::answer(c.args(["remove", "--all"]), end)?;
    }
    Ok(())
}

/// How the last run of the fix went, which its timer starts and not Foyer. `None`: it has not run.
pub fn timer_says() -> Option<Result<(), String>> {
    let t = user_units(&[
        "show",
        "steaminput-shim.service",
        "-p",
        "Result",
        "-p",
        "ExecMainStartTimestampMonotonic",
    ])?;
    let of = |k: &str| t.lines().find_map(|l| l.strip_prefix(k));
    if of("ExecMainStartTimestampMonotonic=").is_none_or(|n| n == "0") {
        return None;
    }
    Some(match of("Result=")? {
        "success" => Ok(()),
        why => Err(format!("its run ended with {why}")),
    })
}
