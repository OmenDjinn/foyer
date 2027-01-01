//! The text of "Copy details", for a bug report: versions and what is wrong. No names, folders of the user, games, keys or
//! accounts. SPDX-License-Identifier: GPL-3.0-only

use crate::check::check;
use crate::fits::Facts;
use crate::outside::Origin;
use crate::parts::KNOWN;
use crate::store::Store;
use crate::words;
use std::path::Path;

/// `kind`: how this Foyer was installed, in words.
pub fn text(s: &Store, f: &Facts, kind: &str) -> String {
    let mut l = vec![format!("Foyer {} ({kind})", f.foyer)];
    for k in &KNOWN {
        let r = check(s, k, f);
        let mut t = format!("{}: ", k.name);
        match &r.version {
            Some(v) => {
                t += &format!(
                    "{v}, {}, {}",
                    words::origin(r.origin),
                    words::state(&r.word)
                )
            }
            None => t += words::state(&r.word),
        }
        let why = words::why(&r.word);
        if !r.usable() && !why.is_empty() {
            t += &format!(". {why}");
        }
        l.push(t);
        for x in &s.remembered(k.id).failed {
            l.push(format!("  {} did not work: {}", x.version, x.why));
        }
    }
    let list = match &s.list {
        Some(x) => format!("List of parts: number {}", x.serial),
        None => "List of parts: not read yet".into(),
    };
    l.push(list);
    l.extend(system(&s.dirs.system));
    let home = s.dirs.home.to_string_lossy().into_owned();
    // a reason can name a file
    l.join("\n").replace(&home, "~") + "\n"
}

fn system(root: &Path) -> Vec<String> {
    let read = |p: &str| std::fs::read_to_string(root.join(p)).unwrap_or_default();
    let release = read("etc/os-release");
    let name = release
        .lines()
        .find_map(|l| l.strip_prefix("PRETTY_NAME="))
        .unwrap_or("unknown")
        .trim_matches('"')
        .to_string();
    let env = |k: &str| std::env::var(k).unwrap_or_default();
    let mut l = vec![
        format!(
            "System: {name}, Linux {}",
            read("proc/sys/kernel/osrelease").trim()
        ),
        format!(
            "Desktop: {} ({})",
            env("XDG_CURRENT_DESKTOP"),
            env("XDG_SESSION_TYPE")
        ),
    ];
    let nvidia = read("sys/module/nvidia/version");
    let mut drivers: Vec<String> = std::fs::read_dir(root.join("sys/class/drm"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            let n = e.file_name();
            let n = n.to_string_lossy();
            n.starts_with("card") && !n.contains('-')
        })
        .filter_map(|e| std::fs::read_link(e.path().join("device/driver")).ok())
        .filter_map(|d| Some(d.file_name()?.to_string_lossy().into_owned()))
        .map(|d| match d.as_str() {
            "nvidia" if !nvidia.is_empty() => format!("nvidia {}", nvidia.trim()),
            _ => d,
        })
        .collect();
    drivers.sort();
    drivers.dedup();
    l.push(format!("Graphics driver: {}", drivers.join(", ")));
    l
}

/// The parts that are not in order, for one line: `(name, word)`.
pub fn wrong(s: &Store, f: &Facts) -> Vec<(&'static str, &'static str)> {
    KNOWN
        .iter()
        .map(|k| (k, check(s, k, f)))
        .filter(|(_, r)| !r.usable() && (r.version.is_some() || r.origin == Some(Origin::Own)))
        .map(|(k, r)| (k.name, words::state(&r.word)))
        .collect()
}
