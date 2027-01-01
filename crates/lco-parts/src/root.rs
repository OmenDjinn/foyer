//! The controller service runs as root, so what it starts may not lie where a program of the user could change it. A version of ours is
//! copied into a folder of root's, and a small file tells systemd to start it in the place of the installed one. The installed one is
//! never touched: without that file it is used again. The user's password is asked for by the desktop, once for each change.
//! SPDX-License-Identifier: GPL-3.0-only

use crate::card::Card;
use crate::outside;
use crate::parts::{CONTROLLERS, known};
use crate::store::Dirs;
use lco_base::parts::TREE;
use std::collections::BTreeMap;
use std::io::{Read, Write};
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

/// Let systemd start this version, or the installed one. Everything stays as it was when that does not work.
pub fn switch(d: &Dirs, to: Option<&str>) -> Result<(), String> {
    let (tree, sums) = match to {
        Some(v) => {
            let dir = d.version(CONTROLLERS, v);
            let (card, _) = Card::of(&dir)?;
            let l = card.files.iter();
            let l: String = l.map(|(f, s)| format!("{}  {f}\n", s.sha256)).collect();
            (dir.join(TREE), l)
        }
        None => Default::default(),
    };
    let real = d.system == Path::new("/");
    // SAFETY: a plain system call
    let root = unsafe { libc::geteuid() } == 0;
    let ask = real && !root;
    let mut c = match ask {
        true => {
            let mut c = Command::new("pkexec");
            c.arg("/usr/bin/sh");
            c
        }
        false => Command::new("/usr/bin/sh"),
    };
    c.args(["-c", SCRIPT, "foyer-controllers"])
        .arg(if real { Path::new("") } else { &d.system })
        .arg(to.unwrap_or_default())
        .arg(&tree)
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
        Some(126) if ask => Err("the password was not given".into()),
        Some(127) if ask => Err("your desktop did not ask for the password".into()),
        Some(3) => Err(SILENT.into()),
        c => {
            tracing::warn!("parts: the controller service: {c:?}: {said}");
            Err(said.lines().last().unwrap_or("it was not copied").into())
        }
    }
}
