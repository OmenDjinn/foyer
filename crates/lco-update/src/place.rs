//! Which files an update may put where. A package mirrors `~/.local`; only the paths `scripts/install.sh` could have
//! written are taken, so no package reaches the user's own files. An AppImage is one file: a version of it is a set with
//! nothing but the program. SPDX-License-Identifier: GPL-3.0-only

use std::io::Read;
use std::path::{Component, Path, PathBuf};

/// The program itself, as a path of a package.
pub const PROGRAM: &str = "bin/lutris-console";

/// The two links `scripts/install.sh` makes under `lib/lutris-console` (to 500 MB that lie elsewhere): never an update's.
const LINKS: [&str; 2] = ["amethyst", "msvc-runtime"];

/// The folders of a home install, or the file of an AppImage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Places {
    /// `~/.local/bin`
    pub bin: PathBuf,
    /// `~/.local/lib/lutris-console`
    pub lib: PathBuf,
    /// `$XDG_DATA_HOME`, else `~/.local/share`
    pub data: PathBuf,
    /// the AppImage this copy runs from; nothing else is replaced then
    pub image: Option<Image>,
}

/// An AppImage, and how it was started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    pub file: PathBuf,
    /// it is not mounted but was unpacked, as on a PC without FUSE: the next one has to be started that way too
    pub unpacked: bool,
}

impl Image {
    /// The one this program runs from.
    pub fn running() -> Option<Image> {
        Some(Image {
            file: lco_base::installed::image()?,
            unpacked: !mounted(Path::new("/proc/self/exe")),
        })
    }

    /// What comes before Foyer's own arguments when the file is started: Foyer, and not the wizard of the first start.
    pub fn arguments(&self) -> impl Iterator<Item = &'static str> {
        self.unpack().into_iter().chain(["--foyer"])
    }

    pub(crate) fn unpack(&self) -> Option<&'static str> {
        self.unpacked.then_some("--appimage-extract-and-run")
    }

    /// May this user put another one in its place? One that an updater keeps is not installed.
    fn changes(&self, p: &Places) -> bool {
        let folder = self.file.parent().unwrap_or(&self.file);
        self.is_one()
            && may(folder, libc::W_OK | libc::X_OK)
            && !self.file.starts_with(p.of_images())
    }

    /// Can it be started? A file from a browser cannot, until somebody says so.
    pub fn starts(&self) -> bool {
        self.is_one() && may(&self.file, libc::X_OK)
    }

    /// Is the file an AppImage, and no link to one?
    fn is_one(&self) -> bool {
        let mut magic = [0; 11];
        std::fs::symlink_metadata(&self.file).is_ok_and(|m| m.is_file())
            && std::fs::File::open(&self.file).is_ok_and(|mut f| f.read_exact(&mut magic).is_ok())
            && magic.starts_with(b"\x7fELF")
            && magic.ends_with(b"AI\x02")
    }
}

/// May this user do that with it?
fn may(path: &Path, what: libc::c_int) -> bool {
    use std::os::unix::ffi::OsStrExt;
    std::ffi::CString::new(path.as_os_str().as_bytes())
        // SAFETY: a path that ends with a zero
        .is_ok_and(|p| unsafe { libc::access(p.as_ptr(), what) } == 0)
}

/// The same file, whatever its path says.
pub fn same_file(a: &Path, b: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    match (std::fs::metadata(a), std::fs::metadata(b)) {
        (Ok(a), Ok(b)) => a.dev() == b.dev() && a.ino() == b.ino(),
        _ => false,
    }
}

/// Does this file lie on a FUSE filesystem, as in a mounted AppImage?
fn mounted(p: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    const FUSE: i64 = 0x6573_5546;
    let Ok(p) = std::ffi::CString::new(p.as_os_str().as_bytes()) else {
        return false;
    };
    // SAFETY: a zeroed struct of numbers that the call fills
    let mut s: libc::statfs = unsafe { std::mem::zeroed() };
    // SAFETY: a path that ends with a zero and a struct we own
    (unsafe { libc::statfs(p.as_ptr(), &mut s) } == 0) && s.f_type == FUSE
}

impl Places {
    pub fn new(home: &Path, data: &Path) -> Places {
        Places {
            bin: home.join(".local/bin"),
            lib: home.join(".local/lib/lutris-console"),
            data: data.to_path_buf(),
            image: None,
        }
    }

    /// From `HOME` and `XDG_DATA_HOME` (when absolute), the rule of `scripts/install.sh`; and the AppImage this program runs
    /// from.
    pub fn from_env() -> Option<Places> {
        let abs = |k: &str| {
            std::env::var_os(k)
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
        };
        let home = abs("HOME")?;
        let data = abs("XDG_DATA_HOME").unwrap_or_else(|| home.join(".local/share"));
        Some(Places {
            image: Image::running(),
            ..Places::new(&home, &data)
        })
    }

    /// The installed program.
    pub fn program(&self) -> PathBuf {
        match &self.image {
            Some(i) => i.file.clone(),
            None => self.bin.join("lutris-console"),
        }
    }

    /// What `scripts/install.sh` installed, with checksums. An AppImage has no such list ([`crate::swap::Manifest`]).
    pub fn manifest(&self) -> PathBuf {
        self.data.join("lutris-console/manifest")
    }

    /// Everything the updater keeps. A home install and the AppImages on the same PC do not get in each other's way: each
    /// AppImage has a folder of its own, named after its path. A download that is started again must not end the trial or the
    /// way back of the copy that was made from it.
    pub fn updates(&self) -> PathBuf {
        use std::os::unix::ffi::OsStrExt;
        match &self.image {
            Some(i) => {
                let name = crate::sums::of(i.file.as_os_str().as_bytes());
                self.of_images().join(&name[..crate::set::ID])
            }
            None => self.data.join("lutris-console/updates"),
        }
    }

    /// Where the folders of the AppImages are.
    fn of_images(&self) -> PathBuf {
        self.data.join("lutris-console/updates-appimage")
    }

    /// The folders of the other AppImages.
    pub(crate) fn others(&self) -> Vec<PathBuf> {
        let here = self.updates();
        let all = std::fs::read_dir(self.of_images()).into_iter().flatten();
        all.flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .filter(|e| e.file_name().to_str().is_some_and(crate::set::is_id))
            .map(|e| e.path())
            .filter(|d| *d != here)
            .collect()
    }

    /// The versions that are kept whole.
    pub fn sets(&self) -> PathBuf {
        self.updates().join("sets")
    }

    /// Where a file of a package goes; `None`: not a path an update may write.
    pub fn target(&self, rel: &str) -> Option<PathBuf> {
        if let Some(i) = &self.image {
            return (rel == PROGRAM).then(|| i.file.clone());
        }
        if !allowed(rel) {
            return None;
        }
        let (top, rest) = rel.split_once('/')?;
        Some(match top {
            "bin" => self.bin.join(rest),
            "lib" => self.lib.join(rest.strip_prefix("lutris-console/")?),
            _ => self.data.join(rest),
        })
    }

    /// The path of a package an installed file has; `None`: not one of an update.
    pub fn rel_of(&self, file: &Path) -> Option<String> {
        if let Some(i) = &self.image {
            return (file == i.file).then(|| PROGRAM.into());
        }
        let under = |base: &Path, top: &str| {
            let rest = file.strip_prefix(base).ok()?.to_str()?;
            Some(format!("{top}/{rest}"))
        };
        under(&self.bin, "bin")
            .or_else(|| under(&self.lib, "lib/lutris-console"))
            .or_else(|| under(&self.data, "share"))
            .filter(|r| allowed(r))
    }

    /// The first of our own folders on the way to `target` that is a link. A shipped folder that is a link leads into
    /// somebody's sources: an update would write there. (That `~/.local/share` or our data folder itself is a link is
    /// fine: they are the same folders on another disk.)
    pub fn link_on_the_way(&self, target: &Path) -> Option<PathBuf> {
        let mut at = [self.lib.clone(), self.data.join("lutris-console")]
            .into_iter()
            .find(|b| target.starts_with(b))?;
        let rest = target.parent()?.strip_prefix(&at).ok()?.to_path_buf();
        for c in rest.components() {
            at.push(c);
            if std::fs::symlink_metadata(&at).is_ok_and(|m| m.is_symlink()) {
                return Some(at);
            }
        }
        None
    }
}

/// Does the file at this path of a package run (`scripts/install.sh` gives it 755, the others 644)?
pub fn runs(rel: &str) -> bool {
    rel.starts_with("bin/") || rel.starts_with("lib/")
}

/// Is this a path of a package an update may write?
pub fn allowed(rel: &str) -> bool {
    if rel.len() > 400
        || rel.contains(['\\', '\0', '\n', '\r'])
        || rel.chars().any(char::is_control)
        || rel
            .split('/')
            .any(|c| c.is_empty() || c == "." || c == "..")
        || !Path::new(rel)
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
    {
        return false;
    }
    let l: Vec<&str> = rel.split('/').collect();
    let ours = |n: &str, end: &str| n.starts_with("org.lutrisconsole.") && n.ends_with(end);
    match l.as_slice() {
        ["bin", n] => {
            *n == "lutris-console"
                || (n.starts_with("lco-")
                    && n.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'))
        }
        ["lib", "lutris-console", dir, _, ..] => !LINKS.contains(dir),
        ["share", "lutris-console", dir, _, ..] => {
            *dir == "helper" || (dir.starts_with("shipped-") && dir.len() > "shipped-".len())
        }
        ["share", "applications", n] => ours(n, ".desktop"),
        ["share", "icons", "hicolor", _, "apps", n] => ours(n, ".svg") || ours(n, ".png"),
        _ => false,
    }
}

/// How this copy of the program came here, and so whether it can update itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// `scripts/install.sh` or an update put it into the user's folders
    Home,
    /// an AppImage in a folder the user may write to
    Image,
    /// a system package
    Package,
    /// a build folder, an AppImage that cannot be replaced, anything else
    Other,
}

impl Kind {
    /// Can this copy update itself?
    pub fn updates(self) -> bool {
        matches!(self, Kind::Home | Kind::Image)
    }

    /// The kind of the program at `exe` (without the kernel's ` (deleted)`).
    pub fn of(exe: &Path, places: Option<&Places>) -> Kind {
        if ["/usr/bin", "/usr/local/bin"]
            .iter()
            .any(|d| exe.parent() == Some(Path::new(d)))
        {
            return Kind::Package;
        }
        let Some(p) = places else { return Kind::Other };
        if let Some(i) = &p.image {
            return if i.changes(p) {
                Kind::Image
            } else {
                Kind::Other
            };
        }
        let program = p.program();
        // `~/.local` may be a link: the kernel tells the path behind it
        let real = |f: &Path| Some((f.parent()?.canonicalize().ok()?, f.file_name()?.to_owned()));
        let there = real(exe).is_some() && real(exe) == real(&program);
        let plain = std::fs::symlink_metadata(&program).is_ok_and(|m| m.is_file());
        let listed = || crate::swap::Manifest::read(p).sum(&program).is_some();
        if there && plain && listed() {
            Kind::Home
        } else {
            Kind::Other
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_the_install_script_writes_is_taken() {
        for ok in [
            "bin/lutris-console",
            "bin/lco-theme",
            "bin/lco-steam-env",
            "lib/lutris-console/gsr/gpu-screen-recorder",
            "lib/lutris-console/aria2c/aria2c",
            "share/lutris-console/shipped-nxe/nxe/theme.toml",
            "share/lutris-console/shipped-themes/lco/api.slint",
            "share/lutris-console/shipped-extensions/dev.x/a b.py",
            "share/lutris-console/helper/lco_helper/__init__.py",
            "share/applications/org.lutrisconsole.Console.desktop",
            "share/icons/hicolor/scalable/apps/org.lutrisconsole.Console.svg",
        ] {
            assert!(allowed(ok), "{ok}");
        }
        for no in [
            "",
            "/bin/lutris-console",
            "bin",
            "bin/",
            "bin/sh",
            "bin/lco-x/y",
            "bin/lco-a b",
            "bin/../bin/lutris-console",
            "bin//lutris-console",
            "./bin/lutris-console",
            "lib/lutris-console/amethyst/x",
            "lib/lutris-console/msvc-runtime/x",
            "lib/lutris-console/file",
            "lib/other/x/y",
            "share/lutris-console/state.db",
            "share/lutris-console/manifest",
            "share/lutris-console/updates/state.json",
            "share/lutris-console/backups/x",
            "share/lutris-console/nxe/settings.toml",
            "share/lutris-console/extensions/x/y",
            "share/lutris-console/shipped-/x",
            "share/lutris-console/shipped-nxe",
            "share/lutris-console/helper/../state.db",
            "share/applications/firefox.desktop",
            "share/applications/org.lutrisconsole.Console.desktop/x",
            "share/icons/hicolor/scalable/apps/other.svg",
            "share/lutris-console/shipped-nxe/a\\b",
            "share/lutris-console/shipped-nxe/a\nb",
            "etc/passwd",
        ] {
            assert!(!allowed(no), "{no:?}");
        }
        assert!(!allowed(&format!(
            "share/lutris-console/helper/{}",
            "x".repeat(400)
        )));
    }

    #[test]
    fn a_path_and_its_place_belong_together() {
        let p = Places::new(Path::new("/home/u"), Path::new("/data/u"));
        for (rel, at) in [
            ("bin/lutris-console", "/home/u/.local/bin/lutris-console"),
            (
                "lib/lutris-console/gsr/gpu-screen-recorder",
                "/home/u/.local/lib/lutris-console/gsr/gpu-screen-recorder",
            ),
            (
                "share/lutris-console/helper/a.py",
                "/data/u/lutris-console/helper/a.py",
            ),
            (
                "share/applications/org.lutrisconsole.Console.desktop",
                "/data/u/applications/org.lutrisconsole.Console.desktop",
            ),
        ] {
            assert_eq!(p.target(rel).as_deref(), Some(Path::new(at)));
            assert_eq!(p.rel_of(Path::new(at)).as_deref(), Some(rel));
        }
        assert_eq!(p.target("share/lutris-console/state.db"), None);
        for other in ["/data/u/lutris-console/state.db", "/usr/bin/x", "/data/u"] {
            assert_eq!(p.rel_of(Path::new(other)), None, "{other}");
        }
    }

    #[test]
    fn a_shipped_folder_that_is_a_link_is_seen() {
        let t = tempfile::tempdir().unwrap();
        let p = Places::new(t.path(), &t.path().join("share"));
        let src = t.path().join("checkout");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::create_dir_all(p.data.join("lutris-console")).unwrap();
        let f = p.target("share/lutris-console/shipped-nxe/nxe/a").unwrap();
        assert_eq!(p.link_on_the_way(&f), None);
        let link = p.data.join("lutris-console/shipped-nxe");
        std::os::unix::fs::symlink(&src, &link).unwrap();
        assert_eq!(p.link_on_the_way(&f), Some(link));
        // the data folder on another disk is no link of that kind
        let q = Places::new(t.path(), &t.path().join("other"));
        std::fs::create_dir_all(&q.data).unwrap();
        std::os::unix::fs::symlink(&src, q.data.join("lutris-console")).unwrap();
        let f = q.target("share/lutris-console/helper/a.py").unwrap();
        assert_eq!(q.link_on_the_way(&f), None);
    }

    #[test]
    fn a_copy_knows_where_it_came_from() {
        let t = tempfile::tempdir().unwrap();
        let p = Places::new(t.path(), &t.path().join("share"));
        let me = p.program();
        assert_eq!(
            Kind::of(Path::new("/usr/bin/lutris-console"), Some(&p)),
            Kind::Package
        );
        assert_eq!(Kind::of(&me, Some(&p)), Kind::Other, "it is not there");
        std::fs::create_dir_all(&p.bin).unwrap();
        std::fs::write(&me, "x").unwrap();
        assert_eq!(Kind::of(&me, Some(&p)), Kind::Other, "nobody listed it");
        std::fs::create_dir_all(p.manifest().parent().unwrap()).unwrap();
        std::fs::write(
            p.manifest(),
            format!("{}  {}\n", "0".repeat(64), me.display()),
        )
        .unwrap();
        assert_eq!(Kind::of(&me, Some(&p)), Kind::Home);
        assert_eq!(Kind::of(&me, None), Kind::Other);
        assert_eq!(
            Kind::of(&t.path().join("target/release/lutris-console"), Some(&p)),
            Kind::Other
        );
        // a link to a build folder is not ours to replace
        std::fs::remove_file(&me).unwrap();
        std::os::unix::fs::symlink("/bin/true", &me).unwrap();
        assert_eq!(Kind::of(&me, Some(&p)), Kind::Other);
    }

    #[test]
    fn an_appimage_is_one_file_and_changes_only_where_that_can_be_replaced() {
        use std::os::unix::fs::PermissionsExt;
        let t = tempfile::tempdir().unwrap();
        let file = t.path().join("apps/F  x.AppImage");
        let p = Places {
            image: Some(Image {
                file: file.clone(),
                unpacked: false,
            }),
            ..Places::new(t.path(), &t.path().join("share"))
        };
        assert_eq!(p.program(), file);
        assert_eq!(p.target(PROGRAM), Some(file.clone()));
        assert_eq!(p.rel_of(&file).as_deref(), Some(PROGRAM));
        assert_eq!(p.target("bin/lco-theme"), None, "it has no other file");
        assert_eq!(p.rel_of(&p.bin.join("lco-theme")), None);
        let home = Places::new(t.path(), &t.path().join("share"));
        assert_ne!(p.updates(), home.updates());

        // the program runs from inside of it
        let kind =
            |p: &Places| Kind::of(Path::new("/tmp/.mount_x/usr/bin/lutris-console"), Some(p));
        assert_eq!(kind(&p), Kind::Other, "it is not there");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, "#!/bin/sh\n# a script").unwrap();
        assert_eq!(kind(&p), Kind::Other, "it is no AppImage");
        std::fs::write(&file, b"\x7fELF\x02\x01\x01\x00AI\x02 and more").unwrap();
        assert_eq!(kind(&p), Kind::Image);
        // the tests may run as root, who can write everywhere
        let folder = |mode| std::fs::Permissions::from_mode(mode);
        std::fs::set_permissions(file.parent().unwrap(), folder(0o555)).unwrap();
        if std::fs::write(file.with_extension("try"), "").is_err() {
            assert_eq!(kind(&p), Kind::Other, "nothing can be put there");
        }
        std::fs::set_permissions(file.parent().unwrap(), folder(0o755)).unwrap();
        // a link: what it leads to is not ours to replace
        let link = t.path().join("link");
        std::os::unix::fs::symlink(&file, &link).unwrap();
        let at = |file: PathBuf| Places {
            image: Some(Image {
                file,
                unpacked: false,
            }),
            ..p.clone()
        };
        assert_eq!(kind(&at(link)), Kind::Other);
        // the version of before, started by hand
        let kept = p.sets().join("x/tree/bin/lutris-console");
        std::fs::create_dir_all(kept.parent().unwrap()).unwrap();
        std::fs::copy(&file, &kept).unwrap();
        assert_eq!(kind(&at(kept)), Kind::Other);
    }

    #[test]
    fn an_appimage_starts_foyer_and_the_way_it_was_started() {
        let args = |unpacked| -> Vec<&str> {
            let file = PathBuf::new();
            Image { file, unpacked }.arguments().collect()
        };
        assert_eq!(args(false), ["--foyer"]);
        assert_eq!(args(true), ["--appimage-extract-and-run", "--foyer"]);
        assert!(!mounted(Path::new("/proc/self/exe")));
    }
}
