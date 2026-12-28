//! A pretend PC: a home folder with an installed copy, and releases made for it.

use crate::fetch::Source;
use crate::job::Step;
use crate::place::{Image, PROGRAM, Places};
use crate::release::{About, pack};
use crate::start::{Go, Me, start};
use crate::state::{Named, Next, Store};
use crate::{job, sums};
use semver::Version;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

pub type Files = BTreeMap<String, String>;

pub fn v(t: &str) -> Version {
    Version::parse(t).unwrap()
}

/// A program that answers the way Foyer does.
pub fn program(version: &str) -> String {
    format!(
        "#!/bin/sh\ncase $1 in\n--version) echo lutris-console {version};;\n--helper-path) echo $XDG_DATA_HOME/lutris-console/helper/lco_lutris_helper.py;;\nesac\n"
    )
}

/// The files of a version: the three programs, what is always there, and these.
pub fn files(version: &str, more: &[(&str, &str)]) -> Files {
    let mut f = Files::from([
        ("bin/lutris-console".into(), program(version)),
        ("bin/lco-theme".into(), format!("theme {version}")),
        ("bin/lco-steam-env".into(), "steam".into()),
        (
            "lib/lutris-console/gsr/gpu-screen-recorder".into(),
            "#!/bin/sh\n# recorder\n".into(),
        ),
        (
            "share/lutris-console/helper/lco_lutris_helper.py".into(),
            format!("helper {version}"),
        ),
        (
            "share/lutris-console/shipped-nxe/nxe/theme.toml".into(),
            "the same in all versions".into(),
        ),
    ]);
    f.extend(more.iter().map(|(k, t)| (k.to_string(), t.to_string())));
    f
}

/// The AppImage of a version: a program that answers the way one does. `n`: no two of them have the same size.
pub fn appimage(version: &str, n: usize) -> Files {
    let first = "#!/bin/sh\n[ \"$1\" != --appimage-extract-and-run ] || shift\n";
    let text = program(version).replacen("#!/bin/sh\n", first, 1);
    let text = format!("{text}#{}\n", "#".repeat(n));
    Files::from([(PROGRAM.into(), text)])
}

pub struct Pc {
    pub p: Places,
    pub dir: tempfile::TempDir,
}

impl Pc {
    pub fn new() -> Pc {
        let dir = tempfile::tempdir().unwrap();
        // the data home is not below `~/.local`: nothing may depend on that
        let p = Places::new(&dir.path().join("home"), &dir.path().join("data"));
        Pc { p, dir }
    }

    /// One where Foyer is an AppImage.
    pub fn of_an_image() -> Pc {
        let mut pc = Pc::new();
        pc.p.image = Some(Image {
            file: pc.dir.path().join("apps/Foyer x.AppImage"),
            unpacked: false,
        });
        std::fs::create_dir_all(pc.p.data.join("lutris-console")).unwrap();
        pc
    }

    /// Another AppImage in the same home, with this one's version and start: the download the first one was made from.
    pub fn second(&self, files: &Files) -> Places {
        let file = self.dir.path().join("downloads/Foyer.AppImage");
        put(&file, &files[PROGRAM], PROGRAM);
        let image = Some(Image {
            file,
            unpacked: false,
        });
        Places {
            image,
            ..self.p.clone()
        }
    }

    /// Everything below this folder: the path and the content of each file.
    pub fn all_in(dir: &Path) -> Files {
        let mut out = Files::new();
        let mut dirs = vec![dir.to_path_buf()];
        while let Some(d) = dirs.pop() {
            for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                if e.path().is_dir() {
                    dirs.push(e.path());
                } else {
                    let text = std::fs::read_to_string(e.path()).unwrap();
                    out.insert(e.path().display().to_string(), text);
                }
            }
        }
        out
    }

    /// One with these files installed, as `scripts/install.sh` does it.
    pub fn with(files: &Files) -> Pc {
        Pc::new().having(files)
    }

    pub fn having(self, files: &Files) -> Pc {
        let pc = self;
        pc.install(files);
        // what is the user's
        std::fs::write(pc.p.data.join("lutris-console/state.db"), "").unwrap();
        pc
    }

    pub fn install(&self, files: &Files) {
        if self.p.image.is_some() {
            return put(&self.p.program(), &files[PROGRAM], PROGRAM);
        }
        let mut lines = vec![];
        // what is no longer shipped goes, when it is Foyer's: the manifest lists it, or a set while a swap is stopped
        let of_a_set = |sum: &str| {
            let mut sets = std::fs::read_dir(self.p.sets()).into_iter().flatten();
            crate::swap::waits(&self.p)
                && sets.any(|s| {
                    let list = s.unwrap().path().join(crate::set::LIST);
                    std::fs::read_to_string(list).is_ok_and(|t| t.contains(sum))
                })
        };
        let was = crate::swap::Manifest::read(&self.p);
        for f in was.paths() {
            if self.p.rel_of(f).is_none_or(|r| files.contains_key(&r)) {
                continue;
            }
            let Ok((sum, _)) = sums::of_file(f, None) else {
                continue;
            };
            let listed = was.sum(f).unwrap();
            if listed == sum || of_a_set(&sum) {
                std::fs::remove_file(f).unwrap();
            } else {
                // somebody changed it: it stays, and stays listed
                lines.push(format!("{listed}  {}", f.display()));
            }
        }
        for (rel, text) in files {
            let at = self.p.target(rel).unwrap();
            put(&at, text, rel);
            lines.push(format!("{}  {}", sums::of(text.as_bytes()), at.display()));
        }
        lines.sort_by(|a, b| a[66..].cmp(&b[66..]));
        std::fs::write(self.p.manifest(), lines.join("\n") + "\n").unwrap();
    }

    /// Every installed file, by its path of a package, except the updater's own. A file that is not Foyer's shows by its path.
    pub fn installed(&self) -> Files {
        let mut out = Files::new();
        let mut dirs = vec![self.p.bin.clone(), self.p.lib.clone(), self.p.data.clone()];
        dirs.extend(self.p.image.iter().map(|i| i.file.parent().unwrap().into()));
        while let Some(d) = dirs.pop() {
            for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                let at = e.path();
                let updaters = [
                    self.p.updates(),
                    self.p.data.join("lutris-console/updates-appimage"),
                ];
                if updaters.contains(&at) || at == self.p.manifest() {
                    continue;
                }
                if at.is_dir() {
                    dirs.push(at);
                } else {
                    let name = self
                        .p
                        .rel_of(&at)
                        .unwrap_or_else(|| at.display().to_string());
                    out.insert(name, std::fs::read_to_string(&at).unwrap());
                }
            }
        }
        out.remove(
            &self
                .p
                .data
                .join("lutris-console/state.db")
                .display()
                .to_string(),
        );
        out
    }

    /// Does the install manifest list exactly these files, with their sums? An AppImage has none.
    pub fn manifest_is(&self, files: &Files) -> bool {
        if self.p.image.is_some() {
            return !self.p.manifest().exists();
        }
        let mut want: Vec<String> = files
            .iter()
            .map(|(rel, t)| {
                let at = self.p.target(rel).unwrap();
                format!("{}  {}", sums::of(t.as_bytes()), at.display())
            })
            .collect();
        let text = std::fs::read_to_string(self.p.manifest()).unwrap();
        let mut have: Vec<&str> = text.lines().collect();
        want.sort();
        have.sort();
        want == have
    }

    /// A release with these files, in a folder of its own. For an AppImage they are that one, and lie beside a package.
    pub fn release(&self, version: &str, files: &Files) -> PathBuf {
        let tree = self.dir.path().join(format!("tree-{version}"));
        let out = self.dir.path().join(format!("release-{version}"));
        let image = self.p.image.as_ref().map(|_| {
            let at = out.join(format!("Foyer-{version}-x86_64.AppImage"));
            put(&at, &files[PROGRAM], PROGRAM);
            at
        });
        let other = self::files(version, &[]);
        for (rel, text) in if image.is_some() { &other } else { files } {
            put(&tree.join(rel), text, rel);
        }
        let a = About {
            version: &v(version),
            time: 1_798_985_100,
            notes: &format!("New in {version}"),
            db: 5,
            url: "",
            image: image.as_deref(),
            papers: &[],
        };
        pack(&tree, &out, &a).unwrap();
        out
    }

    /// Fetch a release and plan it, as the page does.
    pub fn ready(&self, version: &str, files: &Files) -> Named {
        let from = Source::Folder(self.release(version, files));
        let net = crate::fetch::Net::quick();
        let index = net.index(&from).unwrap();
        let mut s = Store::open(&self.p);
        s.bind();
        s.state.found = Some(index.clone());
        let stop = AtomicBool::new(false);
        let set = job::get(&net, &from, &index, &self.p, &stop, &mut |_: Step| ()).unwrap();
        s.state.next = Some(Next::update(set.clone()));
        assert!(s.save_now());
        set
    }

    pub fn state(&self) -> crate::state::State {
        Store::open(&self.p).state
    }

    /// The version of the installed program.
    pub fn version(&self) -> String {
        version_at(&self.p)
    }

    /// Start the installed program, with the starts this leads to. Gives their number.
    pub fn starts(&self) -> usize {
        starts(&self.p)
    }
}

/// The version of the program at this place.
fn version_at(p: &Places) -> String {
    let t = std::fs::read_to_string(p.program()).unwrap();
    let at = t.split("lutris-console ").nth(1).unwrap();
    at.split(";;").next().unwrap().into()
}

/// [`Pc::starts`] for the program at this place.
pub fn starts(p: &Places) -> usize {
    use std::os::fd::AsRawFd;
    for n in 1..5 {
        let version = v(&version_at(p));
        // the file it was started from, also once another one lies in its place: like `/proc/self/exe`
        let exe = std::fs::File::open(p.program()).unwrap();
        let file = format!("/proc/self/fd/{}", exe.as_raw_fd());
        let me = Me {
            version: &version,
            db: 5,
            file: Path::new(&file),
            safe: false,
            again: n > 1,
        };
        if start(p, &me) == Go::On {
            return n;
        }
    }
    panic!("it goes round in circles");
}

pub fn put(at: &Path, text: &str, rel: &str) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    // never written in place: a copy may share the file
    let tmp = at.with_extension("put");
    std::fs::write(&tmp, text).unwrap();
    let mode = if crate::place::runs(rel) {
        0o755
    } else {
        0o644
    };
    std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(mode)).unwrap();
    std::fs::rename(tmp, at).unwrap();
}
