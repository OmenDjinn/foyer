//! Finding extensions: the shipped folder, the user's folder and `$LCO_EXTENSIONS_DIR`; and
//! the `.lcox` package (a zip) with its install rules.

use crate::manifest::{self, Report};
use crate::paths::HostPaths;
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Origin {
    /// shipped with the app, read-only ("bundled")
    Bundled,
    /// `~/.local/share/lutris-console/extensions`
    User,
    /// `$LCO_EXTENSIONS_DIR`
    Extra,
}

#[derive(Debug, Clone)]
pub struct Found {
    /// The folder name (the manifest id when valid).
    pub id: String,
    pub dir: PathBuf,
    pub origin: Origin,
    pub report: Report,
}

#[derive(Debug, Default)]
pub struct Discovery {
    /// The winning folder per id.
    pub active: Vec<Found>,
    /// Folders hidden by a higher-priority folder with the same id.
    pub shadowed: Vec<Found>,
}

fn scan_dir(dir: &Path, origin: Origin, out: &mut Vec<Found>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = rd.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue; // hidden: install staging folders and the like
        }
        let p = e.path();
        if !p.is_dir() || !p.join("extension.toml").is_file() {
            continue;
        }
        let mut report = manifest::check_installed(&p);
        // `lco.` ids belong to the extensions shipped with the app, so a user folder cannot
        // pass for one (a dev folder may, to work on a shipped extension)
        if origin == Origin::User
            && let Some(m) = &report.manifest
            && m.id.starts_with("lco.")
        {
            report.diags.push(manifest::Diag {
                severity: manifest::Severity::Error,
                path: "/id".into(),
                message: "ids starting with \"lco.\" are reserved for the extensions that ship with the app".into(),
            });
        }
        out.push(Found {
            id: name,
            dir: p,
            origin,
            report,
        });
    }
}

/// Scan every folder. User beats bundled; `$LCO_EXTENSIONS_DIR` beats both (development);
/// two folders of equal rank with one id: the first wins and the second is flagged.
pub fn discover(paths: &HostPaths) -> Discovery {
    let mut all = vec![];
    for d in &paths.bundled {
        scan_dir(d, Origin::Bundled, &mut all);
    }
    scan_dir(&paths.user, Origin::User, &mut all);
    for d in &paths.extra {
        scan_dir(d, Origin::Extra, &mut all);
    }
    let mut best: BTreeMap<String, Found> = BTreeMap::new();
    let mut shadowed = vec![];
    for f in all {
        match best.get(&f.id) {
            Some(cur) if cur.origin >= f.origin => {
                let mut f = f;
                if cur.origin == f.origin {
                    f.report.diags.push(crate::manifest::Diag {
                        severity: crate::manifest::Severity::Error,
                        path: "/id".into(),
                        message: format!(
                            "another folder with the same id is already loaded: {}",
                            cur.dir.display()
                        ),
                    });
                }
                shadowed.push(f);
            }
            Some(_) => {
                let old = best.insert(f.id.clone(), f).unwrap();
                shadowed.push(old);
            }
            None => {
                best.insert(f.id.clone(), f);
            }
        }
    }
    // a library source_id names one set of game identities: only one extension may own it
    let mut owners: BTreeMap<String, String> = BTreeMap::new();
    for f in best.values_mut() {
        let Some(sid) = f
            .report
            .manifest
            .as_ref()
            .and_then(|m| m.library.as_ref())
            .map(|l| l.source_id.clone())
        else {
            continue;
        };
        if let Some(owner) = owners.get(&sid) {
            f.report.diags.push(crate::manifest::Diag {
                severity: crate::manifest::Severity::Error,
                path: "/library/source_id".into(),
                message: format!(
                    "library source_id \"{sid}\" is already used by the extension {owner}"
                ),
            });
        } else {
            owners.insert(sid, f.id.clone());
        }
    }
    Discovery {
        active: best.into_values().collect(),
        shadowed,
    }
}

/// What the language runtime writes into the folder of a program that is not sandboxed: byte
/// code. Everything else (data files, a bundled database, dotfiles) is shipped content, and a
/// change to it is an update. The sandbox mounts the folder read-only and the host keeps data,
/// cache and logs in their own folders, so nothing else is written here.
fn is_runtime_artifact(name: &str) -> bool {
    name == "__pycache__" || name.ends_with(".pyc")
}

/// Version-control folders: a developer's tool writes there (`git status` rewrites the index),
/// never the extension.
fn is_vcs_dir(name: &str) -> bool {
    matches!(name, ".git" | ".hg" | ".svn" | ".jj")
}

/// At most this many files are listed for one folder. The walk goes level by level and puts
/// `node_modules` last, so when the cap is reached it is vendored files that are dropped, not
/// the extension's own sources.
const MAX_SNAPSHOT_FILES: usize = 20_000;

/// What is in one extension folder: every file's relative path with its size, mtime and whether
/// it is executable (so an update that only changes the program is noticed too, and a compiled
/// program counts as program).
pub type Snapshot = std::collections::BTreeMap<String, (u64, u128, bool)>;

pub fn dir_snapshot(dir: &Path) -> Snapshot {
    use std::collections::VecDeque;
    let mut out = Snapshot::new();
    let mut now: VecDeque<PathBuf> = VecDeque::from([dir.to_path_buf()]);
    let mut late: VecDeque<PathBuf> = VecDeque::new();
    while let Some(d) = now.pop_front().or_else(|| late.pop_front()) {
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        let mut es: Vec<_> = rd.flatten().collect();
        es.sort_by_key(|e| e.file_name());
        for e in es {
            let name = e.file_name();
            let name = name.to_string_lossy();
            if is_runtime_artifact(&name) {
                continue;
            }
            let Ok(md) = e.metadata() else { continue };
            if md.is_dir() {
                if is_vcs_dir(&name) {
                    continue;
                }
                if name == "node_modules" {
                    late.push_back(e.path());
                } else {
                    now.push_back(e.path());
                }
            } else {
                if out.len() >= MAX_SNAPSHOT_FILES {
                    return out;
                }
                let rel = e
                    .path()
                    .strip_prefix(dir)
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let mtime = md
                    .modified()
                    .ok()
                    .and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_nanos())
                    .unwrap_or(0);
                use std::os::unix::fs::PermissionsExt;
                out.insert(rel, (md.len(), mtime, md.permissions().mode() & 0o111 != 0));
            }
        }
    }
    out
}

/// How a folder changed between two snapshots.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum FolderChange {
    None,
    /// Files were added and nothing that was there changed: what an unsandboxed extension does
    /// when it writes a cache file into its own folder.
    OnlyAdded,
    /// A file that was there changed or is gone: an edit or an update.
    Modified,
}

pub fn compare_snapshots(old: &Snapshot, new: &Snapshot) -> FolderChange {
    if old == new {
        return FolderChange::None;
    }
    if old.iter().all(|(k, v)| new.get(k) == Some(v)) {
        FolderChange::OnlyAdded
    } else {
        FolderChange::Modified
    }
}

/// A file that is the extension's program, not its data: the manifest and source files. Only a
/// change to these stops an extension that is running; other files (a cache, a log, a sqlite
/// file) can be written by the extension itself and are read at its next start. This is the
/// name-based part; [`program_changed`] adds what the manifest's `command` names and every
/// executable file.
pub fn is_program_file(rel: &str) -> bool {
    let name = rel.rsplit('/').next().unwrap_or(rel);
    if name == "extension.toml" {
        return true;
    }
    matches!(
        name.rsplit_once('.').map(|(_, e)| e),
        Some(
            "py" | "js"
                | "mjs"
                | "cjs"
                | "ts"
                | "mts"
                | "tsx"
                | "jsx"
                | "lua"
                | "sh"
                | "bash"
                | "rb"
                | "pl"
                | "php"
                | "jar"
                | "wasm"
                | "exe"
        )
    )
}

/// True when a program file that was in `old` changed or is gone. Added files do not count. A
/// program file is one that [`is_program_file`] names, any file with an executable bit (a
/// compiled program, an extensionless script), and any file the manifest's `command` names
/// (`command` is the old manifest's; a changed manifest is a change by itself). So replacing
/// `bin/fetch` or `app.jar` stops the old process, while a cache or sqlite file the extension
/// wrote itself does not.
pub fn program_changed(old: &Snapshot, new: &Snapshot, command: &[String]) -> bool {
    let named: Vec<&str> = command
        .iter()
        .map(|c| c.strip_prefix("./").unwrap_or(c))
        .collect();
    old.iter().any(|(k, v)| {
        (is_program_file(k) || v.2 || named.contains(&k.as_str())) && new.get(k) != Some(v)
    })
}

/// Fingerprint of one extension folder (see [`dir_snapshot`]).
pub fn dir_signature(dir: &Path) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    dir_snapshot(dir).hash(&mut h);
    h.finish()
}

/// A cheap fingerprint of what is on disk (folder names, manifest size and mtime), for the
/// poll that notices adding, updating and removing without a restart. Equal means unchanged.
pub fn signature(paths: &HostPaths) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    let mut dirs: Vec<&PathBuf> = paths.bundled.iter().collect();
    dirs.push(&paths.user);
    dirs.extend(paths.extra.iter());
    for d in dirs {
        let Ok(rd) = std::fs::read_dir(d) else {
            continue;
        };
        let mut names: Vec<_> = rd.flatten().collect();
        names.sort_by_key(|e| e.file_name());
        for e in names {
            let n = e.file_name();
            if n.to_string_lossy().starts_with('.') {
                continue;
            }
            n.hash(&mut h);
            if e.path().is_dir() {
                dir_signature(&e.path()).hash(&mut h);
            }
        }
    }
    h.finish()
}

// ---- packages --------------------------------------------------------------------------

pub const MAX_PACKAGE_FILES: usize = 5000;
pub const MAX_PACKAGE_BYTES: u64 = 256 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum PackError {
    #[error("{0}")]
    Refused(String),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("zip: {0}")]
    Zip(String),
}

/// `lco-ext pack`: zip a folder to `out`. Hidden files, `__pycache__` and links are left out.
pub fn pack(dir: &Path, out: &Path) -> Result<usize, PackError> {
    pack_report(dir, out).map(|(n, _)| n)
}

/// [`pack`] that also says what it left out (paths relative to the folder), so the author is not
/// surprised by a missing hidden file or a link (r24-DX-22).
pub fn pack_report(dir: &Path, out: &Path) -> Result<(usize, Vec<String>), PackError> {
    let mut skipped: Vec<String> = vec![];
    if !dir.join("extension.toml").is_file() {
        return Err(PackError::Refused(
            "the folder has no extension.toml".into(),
        ));
    }
    let file = std::fs::File::create(out)?;
    let mut zw = zip::ZipWriter::new(file);
    let mut n = 0;
    let mut stack = vec![PathBuf::new()];
    while let Some(rel) = stack.pop() {
        let mut entries: Vec<_> = std::fs::read_dir(dir.join(&rel))?.flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            let name = e.file_name().to_string_lossy().into_owned();
            let r = rel.join(&name);
            if name.starts_with('.') || name == "__pycache__" || name.ends_with(".pyc") {
                if name != "__pycache__" && !name.ends_with(".pyc") {
                    skipped.push(format!("{} (hidden)", r.display()));
                }
                continue;
            }
            let ft = e.file_type()?;
            if ft.is_symlink() {
                skipped.push(format!("{} (link)", r.display()));
            } else if ft.is_dir() {
                stack.push(r);
            } else if ft.is_file() {
                use std::os::unix::fs::PermissionsExt;
                let mode = e.metadata()?.permissions().mode();
                let opts = zip::write::SimpleFileOptions::default()
                    .compression_method(zip::CompressionMethod::Deflated)
                    .unix_permissions(if mode & 0o111 != 0 { 0o755 } else { 0o644 });
                zw.start_file(r.to_string_lossy(), opts)
                    .map_err(|e| PackError::Zip(e.to_string()))?;
                zw.write_all(&std::fs::read(e.path())?)?;
                n += 1;
            }
        }
    }
    zw.finish().map_err(|e| PackError::Zip(e.to_string()))?;
    Ok((n, skipped))
}

/// A package unpacked next to its target, validated, waiting for consent. Nothing in it has run.
/// Dropping without [`Staged::commit`] removes the staging folder.
pub struct Staged {
    pub dir: PathBuf,
    pub report: Report,
    target_parent: PathBuf,
    done: bool,
}

impl Staged {
    pub fn id(&self) -> Option<&str> {
        self.report.manifest.as_ref().map(|m| m.id.as_str())
    }

    /// Rename into place as `<target>/<id>`, replacing an older version. Refused when the
    /// manifest has errors.
    pub fn commit(mut self) -> Result<PathBuf, PackError> {
        if !self.report.ok() {
            return Err(PackError::Refused(
                "the manifest has errors; nothing was installed".into(),
            ));
        }
        let id = self.report.manifest.as_ref().unwrap().id.clone();
        let dest = self.target_parent.join(&id);
        let old = self
            .target_parent
            .join(format!(".old-{id}-{}", std::process::id()));
        if dest.exists() {
            std::fs::rename(&dest, &old)?;
        }
        if let Err(e) = std::fs::rename(&self.dir, &dest) {
            if old.exists() {
                let _ = std::fs::rename(&old, &dest);
            }
            return Err(e.into());
        }
        let _ = std::fs::remove_dir_all(&old);
        self.done = true;
        Ok(dest)
    }
}

impl Drop for Staged {
    fn drop(&mut self) {
        if !self.done {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }
}

fn safe_rel(name: &str) -> Result<PathBuf, PackError> {
    let p = Path::new(name);
    if name.is_empty()
        || p.is_absolute()
        || name.contains('\\')
        || name.chars().any(|c| c.is_control())
        || name.split('/').any(|c| c.len() > 255)
    {
        return Err(PackError::Refused(format!(
            "the package contains an unsafe path: {name}"
        )));
    }
    for c in p.components() {
        match c {
            Component::Normal(_) | Component::CurDir => {}
            _ => {
                return Err(PackError::Refused(format!(
                    "the package contains an unsafe path: {name}"
                )));
            }
        }
    }
    Ok(p.to_path_buf())
}

/// Unpack a `.lcox` into a fresh hidden folder inside `target_parent` and validate the manifest.
/// Refused: absolute paths, `..`, links, too many files, too many bytes.
pub fn stage_package(file: &Path, target_parent: &Path) -> Result<Staged, PackError> {
    std::fs::create_dir_all(target_parent)?;
    let f = std::fs::File::open(file)?;
    let mut za = zip::ZipArchive::new(f).map_err(|e| PackError::Zip(e.to_string()))?;
    if za.len() > MAX_PACKAGE_FILES {
        return Err(PackError::Refused(format!(
            "the package has more than {MAX_PACKAGE_FILES} files"
        )));
    }
    // top-level layout: extension.toml at the root, or inside exactly one top folder
    let names: Vec<String> = (0..za.len())
        .filter_map(|i| za.by_index_raw(i).ok().map(|e| e.name().to_string()))
        .collect();
    for n in &names {
        safe_rel(n)?;
    }
    let strip: Option<String> =
        if names.iter().any(|n| n == "extension.toml") {
            None
        } else {
            let tops: std::collections::BTreeSet<&str> =
                names.iter().filter_map(|n| n.split('/').next()).collect();
            match (tops.len(), tops.iter().next()) {
                (1, Some(t)) if names.iter().any(|n| n == &format!("{t}/extension.toml")) => {
                    Some(format!("{t}/"))
                }
                _ => return Err(PackError::Refused(
                    "extension.toml must be at the top of the package (or inside one top folder)"
                        .into(),
                )),
            }
        };
    let stage = target_parent.join(format!(
        ".install-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&stage)?;
    let mut staged = Staged {
        dir: stage.clone(),
        report: Report::default(),
        target_parent: target_parent.to_path_buf(),
        done: false,
    };
    let mut total: u64 = 0;
    for i in 0..za.len() {
        let mut e = za.by_index(i).map_err(|e| PackError::Zip(e.to_string()))?;
        let name = e.name().to_string();
        let rel = match &strip {
            Some(pre) => match name.strip_prefix(pre.as_str()) {
                Some(r) => r.to_string(),
                None => {
                    return Err(PackError::Refused(format!(
                        "{name} is outside the top folder"
                    )));
                }
            },
            None => name.clone(),
        };
        if rel.is_empty() {
            continue;
        }
        let rel = safe_rel(&rel)?;
        if let Some(mode) = e.unix_mode()
            && mode & 0o170000 == 0o120000
        {
            return Err(PackError::Refused(format!(
                "the package contains a link: {name}"
            )));
        }
        let out = stage.join(&rel);
        if e.is_dir() {
            std::fs::create_dir_all(&out)?;
            continue;
        }
        let declared = e.size();
        if total.saturating_add(declared) > MAX_PACKAGE_BYTES {
            return Err(PackError::Refused(
                "the package unpacks to more than 256 MiB".into(),
            ));
        }
        if let Some(d) = out.parent() {
            std::fs::create_dir_all(d)?;
        }
        // count the real bytes: the declared size in the zip header can lie
        let budget = MAX_PACKAGE_BYTES - total;
        let mut file = std::fs::File::create(&out)?;
        let copied = std::io::copy(&mut e.by_ref().take(budget + 1), &mut file)?;
        if copied > budget {
            return Err(PackError::Refused(
                "the package unpacks to more than 256 MiB".into(),
            ));
        }
        if copied != declared {
            return Err(PackError::Refused(format!(
                "{name}: the real size differs from the size the package declares"
            )));
        }
        total += copied;
        use std::os::unix::fs::PermissionsExt;
        let exec = e.unix_mode().is_some_and(|m| m & 0o111 != 0);
        std::fs::set_permissions(
            &out,
            std::fs::Permissions::from_mode(if exec { 0o755 } else { 0o644 }),
        )?;
    }
    // validate with the folder name taken from the manifest id
    let mut report = manifest::check_dir(&stage);
    if let Some(m) = &report.manifest {
        // the stage folder is hidden and named differently; the id check is for the final name
        report
            .diags
            .retain(|d| !(d.path == "/id" && d.message.contains("the folder is called")));
        let _ = m;
    }
    staged.report = report;
    Ok(staged)
}

/// Install from a plain folder: copy into a staging folder (hidden files, `__pycache__` and
/// links are left out), then validate like a package.
pub fn stage_folder(src: &Path, target_parent: &Path) -> Result<Staged, PackError> {
    if !src.join("extension.toml").is_file() {
        return Err(PackError::Refused(
            "the folder has no extension.toml".into(),
        ));
    }
    std::fs::create_dir_all(target_parent)?;
    let stage = target_parent.join(format!(
        ".install-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&stage)?;
    let mut staged = Staged {
        dir: stage.clone(),
        report: Report::default(),
        target_parent: target_parent.to_path_buf(),
        done: false,
    };
    let mut stack = vec![PathBuf::new()];
    let mut files = 0usize;
    while let Some(rel) = stack.pop() {
        for e in std::fs::read_dir(src.join(&rel))?.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || name == "__pycache__" || name.ends_with(".pyc") {
                continue;
            }
            let ft = e.file_type()?;
            let r = rel.join(&name);
            if ft.is_dir() {
                std::fs::create_dir_all(stage.join(&r))?;
                stack.push(r);
            } else if ft.is_file() {
                files += 1;
                if files > MAX_PACKAGE_FILES {
                    return Err(PackError::Refused(format!(
                        "more than {MAX_PACKAGE_FILES} files"
                    )));
                }
                std::fs::copy(e.path(), stage.join(&r))?;
            }
        }
    }
    let mut report = manifest::check_dir(&stage);
    report
        .diags
        .retain(|d| !(d.path == "/id" && d.message.contains("the folder is called")));
    staged.report = report;
    Ok(staged)
}
