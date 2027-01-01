//! Makes packages and lists of the parts, for `scripts/component.sh` and `scripts/install.sh` (docs/components.md).
//! SPDX-License-Identifier: GPL-3.0-only

use lco_parts::list::{Blocked, List, Part, hex, key, new_key, sign};
use lco_parts::make::{Sheet, add, release, shipped};
use std::path::{Path, PathBuf};

const HELP: &str = "\
foyer-parts key SECRET                              a new key; prints the public half
foyer-parts pack SHEET OUT URL TREE...              a package of each build, and OUT/<id>-<version>.json, the entry (URL: - for none)
foyer-parts shipped LIST SHEET PROGRAM              the entry of a program that comes with Foyer, into a plain list
foyer-parts add LIST ENTRY [--again]                an entry into a plain list
foyer-parts block LIST ID VERSION WHY [FOYER]       call a version back (with this Foyer and later ones)
foyer-parts sign LIST SECRET OUT                    sign a plain list
foyer-parts show SIGNED PUBLIC                      check a signed list and print it
";

fn read(p: &str) -> Result<Vec<u8>, String> {
    std::fs::read(p).map_err(|e| format!("{p}: {e}"))
}

fn write(p: &str, t: &[u8]) -> Result<(), String> {
    std::fs::write(p, t).map_err(|e| format!("{p}: {e}"))
}

fn json(v: &impl serde::Serialize) -> Result<Vec<u8>, String> {
    let mut t = serde_json::to_vec_pretty(v).map_err(|e| e.to_string())?;
    t.push(b'\n');
    Ok(t)
}

fn list(p: &str) -> Result<Option<List>, String> {
    if !Path::new(p).exists() {
        return Ok(None);
    }
    List::parse(&read(p)?)
        .map(Some)
        .map_err(|e| format!("{p}: {e:?}"))
}

fn run(a: &[&str]) -> Result<(), String> {
    let now = lco_parts::job::now();
    match a {
        ["key", secret] => {
            use std::io::Write;
            use std::os::unix::fs::OpenOptionsExt;
            let (s, p) = new_key()?;
            // never over one that is there: it could be the one that all Foyers trust
            std::fs::File::options()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(secret)
                .and_then(|mut f| f.write_all(&s))
                .map_err(|e| format!("{secret}: {e}"))?;
            println!("{}", hex(&p));
            Ok(())
        }
        ["pack", sheet, out, url, trees @ ..] if !trees.is_empty() => {
            let s = Sheet::read(Path::new(sheet))?;
            let trees: Vec<PathBuf> = trees.iter().map(PathBuf::from).collect();
            let (p, zips) = release(&s, &trees, Path::new(out), url.trim_start_matches('-'), now)?;
            let entry = format!("{out}/{}-{}.json", s.id, s.version);
            write(&entry, &json(&(&s.id, &p))?)?;
            zips.iter().for_each(|z| println!("{}", z.display()));
            println!("{entry}");
            Ok(())
        }
        ["shipped", to, sheet, program] => {
            let s = Sheet::read(Path::new(sheet))?;
            let p = shipped(&s, Path::new(program))?;
            write(to, &json(&add(list(to)?, &s.id, p, 0, true)?)?)
        }
        ["add", to, entry, rest @ ..] => {
            let (id, p): (String, Part) =
                serde_json::from_slice(&read(entry)?).map_err(|e| format!("{entry}: {e}"))?;
            write(
                to,
                &json(&add(list(to)?, &id, p, now, *rest == ["--again"])?)?,
            )
        }
        ["block", to, id, version, why, rest @ ..] => {
            let mut l = list(to)?.ok_or("no such list")?;
            let r = l
                .components
                .get_mut(*id)
                .and_then(|p| p.releases.iter_mut().find(|r| r.version == *version))
                .ok_or("the list has no such version")?;
            r.blocked = Some(Blocked {
                from_foyer: rest.first().unwrap_or(&"").to_string(),
                why: why.to_string(),
            });
            l.serial += 1;
            l.time = now;
            write(to, &json(&l)?)
        }
        ["sign", from, secret, out] => {
            let t = read(from)?;
            List::parse(&t).map_err(|e| format!("{from}: {e:?}"))?;
            write(out, &sign(&t, &read(secret)?)?)
        }
        ["show", from, public] => {
            let k = key(public).ok_or("that is no public key")?;
            let l = List::open(&read(from)?, &[k]).map_err(|e| format!("{from}: {e:?}"))?;
            println!("{}", String::from_utf8_lossy(&json(&l)?));
            Ok(())
        }
        _ => Err(HELP.into()),
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let a: Vec<&str> = a.iter().map(String::as_str).collect();
    if let Err(e) = run(&a) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
