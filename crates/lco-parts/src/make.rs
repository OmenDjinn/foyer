//! Making a version of a part: the package out of a folder, its entry in the list, and the list. Beside the reader, so that the two
//! are tested together. Used by `scripts/component.sh`. SPDX-License-Identifier: GPL-3.0-only

use crate::list::{Build, FORMAT, List, Needs, Part, Release, Section, System};
use crate::parts::known;
use crate::{card, upstream, vercmp};
use lco_update::index::Package;
use lco_update::sums;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

/// `packaging/components/<id>.json`: what is written by hand about a part.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sheet {
    pub id: String,
    pub name: String,
    pub section: Section,
    pub summary: String,
    pub licence: String,
    pub version: String,
    /// the project it comes from; its version is that of `version`
    pub based_on: String,
    /// where the source code of this version lies
    pub source: String,
    pub notes: String,
    pub needs: Needs,
    /// needs of the system that cannot be read from the programs
    #[serde(default)]
    pub system: System,
}

impl Sheet {
    pub fn read(p: &Path) -> Result<Sheet, String> {
        let t = std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))?;
        serde_json::from_slice(&t).map_err(|e| format!("{}: {e}", p.display()))
    }

    fn part(&self, releases: Vec<Release>) -> Part {
        Part {
            name: self.name.clone(),
            section: self.section,
            summary: self.summary.clone(),
            licence: self.licence.clone(),
            releases,
        }
    }

    fn release(&self, time: u64, marks: BTreeMap<String, String>, builds: Vec<Build>) -> Release {
        Release {
            version: self.version.clone(),
            // ("": it is ours from the ground up)
            based_on: match self.based_on.is_empty() {
                true => String::new(),
                false => format!("{} {}", self.based_on, upstream(&self.version)),
            },
            time,
            notes: self.notes.clone(),
            source: self.source.clone(),
            needs: self.needs.clone(),
            marks,
            blocked: None,
            builds,
        }
    }
}

fn readelf(what: &str, p: &Path) -> String {
    Command::new("readelf")
        .env("LC_ALL", "C")
        .args([what, "-W"])
        .arg(p)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
}

/// What the programs in a folder ask of the system: the glibc, and every library that is not in the folder itself.
pub fn system(tree: &Path) -> System {
    let mut libs = BTreeSet::new();
    let mut own = BTreeSet::new();
    let mut glibc = String::new();
    let mut dirs = vec![tree.to_path_buf()];
    while let Some(d) = dirs.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                dirs.push(p);
                continue;
            }
            own.insert(e.file_name().to_string_lossy().into_owned());
            for l in readelf("-d", &p).lines().filter(|l| l.contains("(NEEDED)")) {
                libs.extend(l.split(['[', ']']).nth(1).map(String::from));
            }
            for v in readelf("-V", &p).split("GLIBC_").skip(1) {
                let v: String = v
                    .chars()
                    .take_while(|c| c.is_ascii_digit() || *c == '.')
                    .collect();
                if vercmp(&v, &glibc) == std::cmp::Ordering::Greater {
                    glibc = v;
                }
            }
        }
    }
    // these come with the glibc, whose version is asked for
    let of_glibc = ["libc.so.6", "libm.so.6", "ld-linux-x86-64.so.2"];
    libs.retain(|l| !own.contains(l) && !of_glibc.contains(&l.as_str()));
    System {
        glibc,
        libs: libs.into_iter().collect(),
        ..System::default()
    }
}

/// Make the packages of `trees` in `out`: the same version, built for systems with other libraries (one with OpenSSL 4, one with 3). A
/// PC takes the first one that fits it. `url`: the folder they will lie in, "" for one beside the list. Gives the part with this one
/// release, for [`add`].
pub fn release(
    s: &Sheet,
    trees: &[PathBuf],
    out: &Path,
    url: &str,
    time: u64,
) -> Result<(Part, Vec<PathBuf>), String> {
    let (mut marks, mut builds, mut made) = (BTreeMap::new(), vec![], vec![]);
    for (i, tree) in trees.iter().enumerate() {
        let (mark, b, at) = build(s, tree, out, url, (i > 0).then_some(i + 1))?;
        marks.insert(mark.0, mark.1);
        builds.push(b);
        made.push(at);
    }
    Ok((s.part(vec![s.release(time, marks, builds)]), made))
}

/// The package of one build. `nth`: 2 and so on for those after the first.
fn build(
    s: &Sheet,
    tree: &Path,
    out: &Path,
    url: &str,
    nth: Option<usize>,
) -> Result<((String, String), Build, PathBuf), String> {
    let k = known(&s.id).ok_or("Foyer does not know this part")?;
    let program = tree.join(k.program);
    if !program.is_file() {
        return Err(format!("{} is missing", program.display()));
    }
    let disk = |e: std::io::Error| e.to_string();
    std::fs::create_dir_all(out).map_err(disk)?;
    let arch = std::env::consts::ARCH;
    let more = |c: &str| nth.map_or(String::new(), |n| format!("{c}{n}"));
    let name = format!("foyer-{}-{}-{arch}{}.zip", s.id, s.version, more("-"));
    let at = out.join(&name);
    let text = card::pack(tree, &at, &s.id, &s.version, &s.needs)?;
    let unpacked = card::Card::parse(&text)?.size();
    let (sha256, size) = sums::of_file(&at, None).map_err(disk)?;
    let mut need = system(tree);
    need.kms = s.system.kms.clone();
    need.libs.extend(s.system.libs.iter().cloned());
    need.programs = s.system.programs.clone();
    let b = Build {
        arch: arch.into(),
        system: need,
        card: sums::of(&text),
        package: Package {
            url: match url {
                "" => name,
                u => format!("{}/{name}", u.trim_end_matches('/')),
            },
            size,
            unpacked,
            sha256,
        },
    };
    let mark = (
        format!("{}{}", k.program, more(" ")),
        sums::of_file(&program, None).map_err(disk)?.0,
    );
    Ok((mark, b, at))
}

/// The entry of a copy that comes with Foyer as a plain file: only its checksum, nothing to fetch. Without a time: the same copy has to
/// make the same file, or `scripts/install.sh` takes the one of the last install for one that somebody has changed.
pub fn shipped(s: &Sheet, program: &Path) -> Result<Part, String> {
    let k = known(&s.id).ok_or("Foyer does not know this part")?;
    let (sum, _) =
        sums::of_file(program, None).map_err(|e| format!("{}: {e}", program.display()))?;
    Ok(s.part(vec![s.release(0, [(k.program.into(), sum)].into(), vec![])]))
}

/// Put a release into a list, whose number goes up. A version that is in it already cannot be changed (`again`: except on a test list).
pub fn add(l: Option<List>, id: &str, p: Part, time: u64, again: bool) -> Result<List, String> {
    let mut l = l.unwrap_or(List {
        format: FORMAT,
        serial: 0,
        time: 0,
        components: BTreeMap::new(),
    });
    let have = l.components.entry(id.into()).or_insert_with(|| Part {
        releases: vec![],
        ..p.clone()
    });
    let mut all = std::mem::take(&mut have.releases);
    for r in &p.releases {
        match all.iter().position(|x| x.version == r.version) {
            Some(i) if again => all[i] = r.clone(),
            Some(_) => return Err(format!("{id} {} is in the list already", r.version)),
            None => all.push(r.clone()),
        }
    }
    *have = Part { releases: all, ..p };
    l.serial += 1;
    l.time = time;
    // what the reader would refuse is not written
    let t = serde_json::to_vec(&l).map_err(|e| e.to_string())?;
    List::parse(&t).map_err(|e| format!("{e:?}"))
}
