//! The controller service runs as root, so what it starts may not lie where a program of the user could change it. A version of ours is
//! copied into a folder of root's, and a small file tells systemd to start it in the place of the installed one. The installed one is
//! never touched: without that file it is used again. Where no package of ours is installed, what the service needs of the system (its
//! unit, the rules for the devices, who may ask it for something) comes with the version and lies in `/etc`. The recorder's helper is
//! the other thing that only root can put in its place. The user's password is asked for by the desktop, once for each change, or by
//! `sudo` in a terminal. SPDX-License-Identifier: GPL-3.0-only

use crate::card::Card;
use crate::outside;
use crate::parts::{CONTROLLERS, RECORDER, known};
use crate::store::Dirs;
use lco_base::parts::TREE;
use std::collections::BTreeMap;
use std::io::{IsTerminal, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const PLACE: &str = "usr/local/lib/foyer-parts/controllers";
const UNIT: &str = "inputplumber.service";
const DROP: &str = "zz-foyer-part.conf";
/// Where systemd looks, the first one wins.
const UNITS: [&str; 4] = [
    "etc/systemd/system",
    "run/systemd/system",
    "usr/local/lib/systemd/system",
    "usr/lib/systemd/system",
];
const SCRIPT: &str = include_str!("root.sh");
const HELPER: &str = include_str!("helper.sh");
/// The package that brings what the service needs of the system.
const PACKAGE: &str = "foyer-inputplumber";
/// The first version that brings it itself.
pub const ALONE: &str = "0.85.0-6";
/// The folder of a version with what goes into the system.
const SYSTEM: &str = "system";
/// So long somebody may look for the password.
const PATIENCE: Duration = Duration::from_secs(300);

/// It takes the password, and nobody is there who could be asked.
pub const ASKS: &str = "it needs your password";
/// The service did not answer. The one before runs again.
pub const SILENT: &str = "the controller service did not answer with it";

fn drop_dir(units: &Path) -> PathBuf {
    units.join(format!("{UNIT}.d"))
}

/// The program after an `ExecStart=`, without the signs that may stand before it.
fn program(line: &str) -> Option<&str> {
    let v = line.trim().strip_prefix("ExecStart=")?;
    let p = v.split_whitespace().next().unwrap_or_default();
    Some(p.trim_start_matches(['-', '@', ':', '+', '!']))
}

/// The version of ours that systemd is told to start.
pub fn named(d: &Dirs) -> Option<String> {
    let t = std::fs::read_to_string(drop_dir(&d.system.join(UNITS[0])).join(DROP)).ok()?;
    let p = t.lines().filter_map(program).next_back()?;
    let rest = p
        .strip_prefix('/')?
        .strip_prefix(PLACE)?
        .strip_prefix('/')?;
    Some(rest.split('/').next()?.to_string())
}

/// Its program.
pub fn path(d: &Dirs, v: &str) -> PathBuf {
    d.system.join(PLACE).join(v).join("bin/inputplumber")
}

/// Does systemd start `v` (`None`: the installed one), and is that copy the right one?
pub fn right(d: &Dirs, v: Option<&str>) -> bool {
    let named = named(d);
    let Some(v) = v else { return named.is_none() };
    let sum = Card::of(&d.version(CONTROLLERS, v)).ok();
    let sum = sum.and_then(|(c, _)| Some(c.files.get(known(CONTROLLERS)?.program)?.sha256.clone()));
    named.as_deref() == Some(v) && sum.is_some() && outside::sum(&path(d, v)) == sum
}

/// The version that kept ending, so that systemd took the installed one again.
pub fn gave_up(d: &Dirs) -> Option<String> {
    let t = std::fs::read_to_string(d.system.join(PLACE).join("failed")).ok()?;
    let v = t.trim();
    (!v.is_empty() && named(d).is_none()).then(|| v.to_string())
}

/// What the service starts without ours: that of a package, or one the user set up.
pub fn installed(d: &Dirs) -> Option<PathBuf> {
    let at: Vec<PathBuf> = UNITS.iter().map(|u| d.system.join(u)).collect();
    let unit = at.iter().map(|a| a.join(UNIT)).find(|p| p.is_file())?;
    let mut more = BTreeMap::new();
    for a in at.iter().rev() {
        for e in std::fs::read_dir(drop_dir(a))
            .into_iter()
            .flatten()
            .flatten()
        {
            let name = e.file_name();
            if name != DROP && Path::new(&name).extension().is_some_and(|x| x == "conf") {
                more.insert(name, e.path());
            }
        }
    }
    let mut now = None;
    for f in std::iter::once(unit).chain(more.into_values()) {
        let t = std::fs::read_to_string(f).unwrap_or_default();
        for p in t.lines().filter_map(program) {
            // an empty one takes back what was said before
            now = (!p.is_empty()).then(|| p.trim_start_matches('/').to_string());
        }
    }
    Some(d.system.join(now?))
}

/// Is our package there, which brings what the service needs of the system?
pub fn packaged(system: &Path) -> bool {
    outside::package(system, PACKAGE).is_some()
}

/// What we put into the system for the service, without a package.
pub fn placed(d: &Dirs) -> bool {
    d.system.join(PLACE).join("files").is_file()
}

/// How all of it is taken out when there is no Foyer any more: the script itself, with what it is asked for.
fn by_hand() -> String {
    format!(
        "#!/bin/sh\n# Takes out what Foyer put into the system: sudo sh /usr/local/lib/foyer-parts/remove\n# With the word \"service\" behind it only the controller service\nset -- '' '' '' \"${{1:-all}}\" ''\n{SCRIPT}"
    )
}

/// Let systemd start this version, or the installed one. Everything stays as it was when that does not work.
pub fn switch(d: &Dirs, to: Option<&str>) -> Result<(), String> {
    let (tree, sums) = match to {
        Some(v) => of(&d.version(CONTROLLERS, v), "")?,
        None => Default::default(),
    };
    let ours = if packaged(&d.system) { "" } else { "1" };
    let text = by_hand();
    let args = [to.unwrap_or_default(), &tree, ours, &text];
    as_root(d, SCRIPT, "foyer-controllers", &args, &sums)
}

/// Everything goes that we put into the system: the service and the recorder's helper.
pub fn away(d: &Dirs) -> Result<(), String> {
    match d.system.join("usr/local/lib/foyer-parts").is_dir() {
        true => as_root(d, SCRIPT, "foyer-remove", &["", "", "all", ""], ""),
        false => Ok(()),
    }
}

/// Is a helper of ours there: that of our package, or the one from [`helper`]?
pub fn has_helper(d: &Dirs) -> bool {
    crate::fits::helper(&d.system).is_some()
}

/// The recorder's helper, out of the version in use, with the right to read the picture of a screen.
pub fn helper(d: &Dirs, v: &str) -> Result<(), String> {
    let (tree, sums) = of(&d.version(RECORDER, v), SYSTEM)?;
    if sums.is_empty() {
        return Err("this version does not bring it".into());
    }
    as_root(d, HELPER, "foyer-recorder", &[&tree, &by_hand()], &sums)
}

/// The files of a version, or of one folder in it, and their checksums as its card has them.
fn of(version: &Path, folder: &str) -> Result<(String, String), String> {
    let (card, _) = Card::of(version)?;
    let tree = version.join(TREE);
    let (tree, before) = match folder {
        "" => (tree, String::new()),
        f => (tree.join(f), format!("{f}/")),
    };
    let sums = (card.files.iter())
        .filter_map(|(f, s)| Some(format!("{}  {}\n", s.sha256, f.strip_prefix(&before)?)))
        .collect();
    let tree = tree.to_str().ok_or("a folder with a strange name")?;
    Ok((tree.into(), sums))
}

/// Run one of our scripts as root. Its first argument is the system, or the folder of a test.
fn as_root(d: &Dirs, script: &str, name: &str, args: &[&str], sums: &str) -> Result<(), String> {
    let real = d.system == Path::new("/");
    // SAFETY: a plain system call
    let root = unsafe { libc::geteuid() } == 0;
    let ask = real && !root;
    // in a terminal sudo asks, and it asks once for several commands. (one that misses is found out by starting it)
    let terminal = ask && std::io::stdin().is_terminal() && std::io::stderr().is_terminal();
    let sudo = terminal && d.path.iter().any(|p| p.join("sudo").is_file());
    let mut c = Command::new(match ask {
        true if sudo => "sudo",
        true => "pkexec",
        false => "/usr/bin/sh",
    });
    if ask {
        c.arg("/usr/bin/sh");
    }
    c.args(["-c", script, name])
        .arg(if real { Path::new("") } else { &d.system })
        .args(args)
        .current_dir("/")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let mut child = c.spawn().map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => {
            "pkexec is missing, so nothing can ask for your password".into()
        }
        _ => e.to_string(),
    })?;
    if let Some(mut i) = child.stdin.take() {
        // one that ended already has said why
        let _ = i.write_all(sums.as_bytes());
    }
    let end = Instant::now() + PATIENCE;
    let code = loop {
        match child.try_wait().map_err(|e| e.to_string())? {
            Some(s) => break s.code(),
            None if Instant::now() < end => std::thread::sleep(Duration::from_millis(50)),
            None => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("nobody gave the password".into());
            }
        }
    };
    let mut said = String::new();
    if let Some(e) = child.stderr.take() {
        let _ = e.take(4096).read_to_string(&mut said);
    }
    match code {
        Some(0) => Ok(()),
        // (what sudo had to say stands in the terminal)
        Some(1) if sudo => Err("the password was not given".into()),
        Some(126) if ask => Err("the password was not given".into()),
        Some(127) if ask => Err("your desktop did not ask for the password".into()),
        Some(3) => Err(SILENT.into()),
        c => {
            tracing::warn!("parts: {name}: {c:?}: {said}");
            Err(said.lines().last().unwrap_or("it was not copied").into())
        }
    }
}
