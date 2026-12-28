//! Makes and checks a release of Foyer (docs/updates.md). `scripts/release.sh` calls it; it is not installed.
//! SPDX-License-Identifier: GPL-3.0-only

use lco_update::job::version_of;
use lco_update::place::{PROGRAM, Places};
use lco_update::release::{About, check, pack};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

const USAGE: &str = "usage:
  lco-release pack --tree DIR --out DIR --notes FILE [--url ADDRESS] [--image FILE] [--with FILE|FOLDER]...
      pack a tree that mirrors ~/.local into DIR, with its index; ADDRESS is the folder it will lie in
      (none: beside the index), --image names the AppImage that will lie there too, --with adds a file, or a folder
      with all in it, for whoever opens the package by hand
  lco-release check DIR
      take the release in DIR the way a PC does that updates to it";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match args.as_slice() {
        ["pack", options @ ..] => make(options),
        ["check", dir] => tell(Path::new(dir)),
        _ => Err(USAGE.into()),
    };
    match done {
        Ok(text) => {
            println!("{text}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn make(options: &[&str]) -> Result<String, String> {
    let (mut tree, mut out, mut notes, mut url) = (None, None, None, "");
    let (mut image, mut papers) = (None, vec![]);
    for o in options.chunks(2) {
        match *o {
            ["--tree", v] => tree = Some(PathBuf::from(v)),
            ["--out", v] => out = Some(PathBuf::from(v)),
            ["--notes", v] => notes = Some(v),
            ["--url", v] => url = v,
            ["--image", v] => image = Some(Path::new(v)),
            ["--with", v] => papers.push(PathBuf::from(v)),
            _ => return Err(USAGE.into()),
        }
    }
    let (Some(tree), Some(out), Some(notes)) = (tree, out, notes) else {
        return Err(USAGE.into());
    };
    let notes = std::fs::read_to_string(notes).map_err(|e| format!("{notes}: {e}"))?;
    let version = version_of(&tree.join(PROGRAM), &Places::new(&tree, &tree))?;
    if !version.build.is_empty() {
        return Err(format!("{version} is a test build"));
    }
    let a = About {
        version: &version,
        time: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs()),
        notes: &notes,
        db: lco_state::db::LATEST,
        url,
        image,
        papers: &papers,
    };
    let (package, index) = pack(&tree, &out, &a)?;
    Ok(format!("{}\n{}", package.display(), index.display()))
}

fn tell(dir: &Path) -> Result<String, String> {
    let (index, files) = check(dir)?;
    let mut said = format!("Foyer {}: {files} files\n", index.version);
    for (what, image) in [("the package", false), ("the AppImage", true)] {
        said += &match index.package(image) {
            Some(p) => format!(
                "{what}: {:.1} MB to download, {:.1} MB on the disk\n  {}\n  SHA-256 {}\n",
                p.size as f64 / 1e6,
                p.unpacked as f64 / 1e6,
                p.url,
                p.sha256
            ),
            None => format!("{what}: none\n"),
        };
    }
    Ok(format!("{said}\n{}", index.notes))
}
