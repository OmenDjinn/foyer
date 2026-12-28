//! `.lcotheme` packages (spec 3.1): the theme folder zipped with a top-level `theme.toml` (an
//! archive with one top folder is accepted too). Install unpacks into a temp folder next to the
//! target, validates, then renames; no scripts run.

use anyhow::{Context, Result, bail};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub const MAX_PACKAGE_BYTES: u64 = 20 * 1024 * 1024;
/// most entries an archive may have
pub const MAX_ENTRIES: usize = 2000;

fn walk(dir: &Path, base: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    let mut entries: Vec<_> = std::fs::read_dir(dir)?.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        if e.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        let p = e.path();
        if e.file_type()?.is_symlink() {
            eprintln!("skipping symlink {}", p.display());
            continue;
        }
        if p.is_dir() {
            walk(&p, base, out)?;
        } else {
            out.push(p.strip_prefix(base).unwrap().to_path_buf());
        }
    }
    Ok(())
}

/// Zip `dir` into `out` (no dotfiles, no symlinks, no `.lcotheme` files and not the output file
/// itself, 20 MB cap). Skipped symlinks are named on stderr.
pub fn pack(dir: &Path, out: &Path) -> Result<u64> {
    if !dir.join("theme.toml").is_file() {
        bail!("{} has no theme.toml", dir.display());
    }
    let mut files = vec![];
    walk(dir, dir, &mut files)?;
    let out_abs = out.canonicalize().ok().or_else(|| {
        out.parent()
            .and_then(|p| p.canonicalize().ok())
            .map(|p| p.join(out.file_name().unwrap_or_default()))
    });
    files.retain(|f| {
        let p = dir.join(f);
        p.extension().is_none_or(|e| e != "lcotheme")
            && out_abs
                .as_ref()
                .is_none_or(|o| p.canonicalize().ok().as_ref() != Some(o))
    });
    let total: u64 = files
        .iter()
        .map(|f| std::fs::metadata(dir.join(f)).map(|m| m.len()).unwrap_or(0))
        .sum();
    if total > MAX_PACKAGE_BYTES {
        bail!(
            "the theme is {} MB; the limit is {} MB",
            total / 1024 / 1024,
            MAX_PACKAGE_BYTES / 1024 / 1024
        );
    }
    let f = std::fs::File::create(out).with_context(|| format!("creating {}", out.display()))?;
    let mut z = zip::ZipWriter::new(f);
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for rel in &files {
        z.start_file(rel.to_string_lossy().replace('\\', "/"), opts)?;
        z.write_all(&std::fs::read(dir.join(rel))?)?;
    }
    z.finish()?;
    Ok(total)
}

/// Unpack an archive into `dest` (which must not exist). Rejects paths that leave it.
pub fn unpack(archive: &Path, dest: &Path) -> Result<()> {
    let f =
        std::fs::File::open(archive).with_context(|| format!("opening {}", archive.display()))?;
    if f.metadata()?.len() > MAX_PACKAGE_BYTES {
        bail!(
            "the archive is larger than {} MB",
            MAX_PACKAGE_BYTES / 1024 / 1024
        );
    }
    let mut z = zip::ZipArchive::new(f)?;
    if z.len() > MAX_ENTRIES {
        bail!("the archive has more than {MAX_ENTRIES} entries");
    }
    let mut total = 0u64;
    let names: Vec<String> = (0..z.len())
        .filter_map(|i| z.by_index(i).ok().map(|f| f.name().to_string()))
        .collect();
    // one top folder? strip it
    let strip = if names.iter().any(|n| n == "theme.toml") {
        None
    } else {
        let tops: std::collections::BTreeSet<&str> =
            names.iter().filter_map(|n| n.split('/').next()).collect();
        if tops.len() == 1
            && names
                .iter()
                .any(|n| n.ends_with("/theme.toml") && n.matches('/').count() == 1)
        {
            tops.into_iter().next().map(String::from)
        } else {
            bail!("the archive has no top-level theme.toml")
        }
    };
    std::fs::create_dir_all(dest)?;
    for i in 0..z.len() {
        let mut file = z.by_index(i)?;
        let Some(enclosed) = file.enclosed_name() else {
            bail!("unsafe path in archive: {}", file.name())
        };
        let rel = match &strip {
            Some(s) => match enclosed.strip_prefix(s) {
                Ok(r) => r.to_path_buf(),
                Err(_) => continue,
            },
            None => enclosed,
        };
        if rel.as_os_str().is_empty() {
            continue;
        }
        let target = dest.join(&rel);
        if file.is_dir() {
            std::fs::create_dir_all(&target)?;
            continue;
        }
        // the declared size is not trusted: read at most declared+1 bytes and count what came out
        let declared = file.size();
        if total.saturating_add(declared) > MAX_PACKAGE_BYTES {
            bail!(
                "the archive expands beyond {} MB",
                MAX_PACKAGE_BYTES / 1024 / 1024
            );
        }
        if let Some(p) = target.parent() {
            std::fs::create_dir_all(p)?;
        }
        let mut buf = Vec::new();
        (&mut file).take(declared + 1).read_to_end(&mut buf)?;
        if buf.len() as u64 > declared {
            bail!("{} is larger than its header says", file.name());
        }
        total += buf.len() as u64;
        std::fs::write(&target, buf)?;
    }
    Ok(())
}

/// Install `archive` into `user_dir/<id>`: unpack to a temp folder, run `validate` on it, rename.
/// `validate` returns the problems that block the install (empty = fine).
pub fn install(
    archive: &Path,
    user_dir: &Path,
    validate: impl FnOnce(&Path) -> Vec<String>,
) -> Result<String> {
    install_checked(archive, user_dir, |_| false, validate)
}

/// Like [`install`]; `reserved(id)` is true for ids that may not be installed (the built-in
/// themes, `ThemeRoots::is_reserved`).
pub fn install_checked(
    archive: &Path,
    user_dir: &Path,
    reserved: impl Fn(&str) -> bool,
    validate: impl FnOnce(&Path) -> Vec<String>,
) -> Result<String> {
    std::fs::create_dir_all(user_dir)?;
    let tmp = user_dir.join(format!(".install-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let res = (|| -> Result<String> {
        unpack(archive, &tmp)?;
        let p = crate::manifest::load(&tmp, "");
        let Some(m) = p.manifest else {
            bail!(
                "{}",
                p.diags
                    .iter()
                    .map(|d| d.to_string())
                    .collect::<Vec<_>>()
                    .join("; ")
            )
        };
        if reserved(&m.id) {
            bail!(
                "'{}' is the id of a built-in theme and cannot be installed",
                m.id
            );
        }
        let errs = validate(&tmp);
        if !errs.is_empty() {
            bail!("the theme did not validate: {}", errs.join("; "));
        }
        let target = user_dir.join(&m.id);
        if target.exists() {
            bail!(
                "a theme '{}' is already installed in {}",
                m.id,
                user_dir.display()
            );
        }
        std::fs::rename(&tmp, &target)?;
        Ok(m.id)
    })();
    if res.is_err() {
        let _ = std::fs::remove_dir_all(&tmp);
    }
    res
}
