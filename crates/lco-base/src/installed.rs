//! Where the program's own files are when a system package or an AppImage brought them. A program that runs
//! from `/usr/bin` takes the files of its package (`/usr/share/lutris-console`, `/usr/lib/lutris-console`), one
//! that runs from an AppImage those beside it in the image; any other one takes what `scripts/install.sh` put in
//! the user's folders. So a system package, an AppImage and a user install can all be there, and none reads the
//! others' files, with one exception: an AppImage cannot carry the programs of our other packages (the recorder,
//! aria2), so for [`lib`] alone it takes the system package's file when the image has none.

use std::ffi::OsString;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The prefixes a package installs to.
const PREFIXES: [&str; 2] = ["/usr", "/usr/local"];

/// `/usr` for `/usr/bin/x`; none for a program anywhere else. The path of a program whose file an
/// update replaced ends in ` (deleted)`: its folder still says where it came from.
fn prefix_of(exe: &Path) -> Option<&'static Path> {
    let dir = exe.parent()?;
    PREFIXES
        .into_iter()
        .map(Path::new)
        .find(|p| dir == p.join("bin"))
}

/// `<image>/usr` for `<image>/usr/bin/x`, where `<image>` is a mounted or unpacked AppImage: it has the start
/// file `AppRun` and this program's desktop entry at its top. Told by the files and not by `$APPDIR`, because
/// `AppRun` takes the AppImage's variables away (the games must not get them), and the overlay is a child too.
fn image_prefix_of(exe: &Path) -> Option<PathBuf> {
    let usr = exe.parent()?.parent()?;
    let image = usr.parent()?;
    (exe.parent()? == image.join("usr/bin")
        && image.join("AppRun").is_file()
        && image.join("org.lutrisconsole.Console.desktop").exists())
    .then(|| usr.to_path_buf())
}

/// Where a system package puts its programs; the other packages of ours that an image cannot carry.
const SYSTEM_LIB: &str = "/usr/lib/lutris-console";

/// The prefix of this program, and whether it is one of an AppImage.
fn prefix() -> Option<(&'static Path, bool)> {
    static P: OnceLock<Option<(PathBuf, bool)>> = OnceLock::new();
    P.get_or_init(|| {
        let exe = std::env::current_exe().ok()?;
        prefix_of(&exe)
            .map(|p| (p.to_path_buf(), false))
            .or_else(|| Some((image_prefix_of(&exe)?, true)))
    })
    .as_ref()
    .map(|(p, image)| (p.as_path(), *image))
}

/// The file `rel` in `<prefix>/lib/lutris-console`; from an image without it, the system package's when that is there.
/// Else the image's own path, which does not exist: the callers then look further, as for a package without the file.
fn lib_of(prefix: &Path, image: bool, system: &Path, rel: &str) -> PathBuf {
    let own = prefix.join("lib/lutris-console").join(rel);
    if image && !own.exists() {
        let theirs = system.join(rel);
        if theirs.exists() {
            return theirs;
        }
    }
    own
}

/// The variable in which `AppRun` names the AppImage. Not `APPIMAGE`: the games would get that one. A program that starts
/// this one from inside of the image has to set it too.
pub const IMAGE_ENV: &str = "LCO_APPIMAGE";
/// The AppImage this program runs from, and that file, held open: another one may lie in its place later.
static IMAGE: OnceLock<Option<(PathBuf, File)>> = OnceLock::new();

/// Take the variable that names the AppImage out of the environment, before anything is started that would get it. Called
/// first thing in `main`: no thread exists yet.
pub fn take_image() {
    let said = std::env::var_os(IMAGE_ENV);
    // SAFETY: single-threaded here; nothing else reads the environment meanwhile
    unsafe { std::env::remove_var(IMAGE_ENV) };
    let _ = IMAGE.set(said.and_then(|f| image_of(f, prefix().is_some_and(|(_, image)| image))));
}

/// The AppImage `AppRun` named, for a program that is in one.
fn image_of(said: OsString, in_one: bool) -> Option<(PathBuf, File)> {
    let path = Some(PathBuf::from(said)).filter(|f| in_one && f.is_absolute())?;
    let file = File::open(&path).ok()?;
    Some((path, file))
}

/// The AppImage file this program runs from; `None` for any other copy, and for an AppImage that somebody unpacked.
pub fn image() -> Option<PathBuf> {
    let (said, file) = IMAGE.get()?.as_ref()?;
    Some(place_of(said, file))
}

/// The path the file was started by. When nothing lies there any more: where it is now, if somebody moved or renamed it.
fn place_of(said: &Path, file: &File) -> PathBuf {
    let there = said.exists().then(|| said.to_path_buf());
    there
        .or_else(|| lies_at(&open_path(file)))
        .unwrap_or_else(|| said.to_path_buf())
}

/// Where the file lies that [`running`] leads to: the kernel follows it when somebody moves or renames it. `None`: it was
/// deleted, or moved to another disk, which is a copy.
pub fn lies_at(running: &Path) -> Option<PathBuf> {
    // behind the path of one that is gone the kernel writes " (deleted)"
    std::fs::read_link(running).ok().filter(|p| p.exists())
}

fn open_path(file: &File) -> PathBuf {
    use std::os::fd::AsRawFd;
    format!("/proc/self/fd/{}", file.as_raw_fd()).into()
}

/// The file this copy runs from: the AppImage, else the program. The path leads to that very file, also once another one lies
/// in its place.
pub fn running() -> PathBuf {
    match IMAGE.get() {
        Some(Some((_, file))) => open_path(file),
        _ => "/proc/self/exe".into(),
    }
}

/// `<prefix>/share/lutris-console/<rel>` of the package this program came with.
pub fn share(rel: &str) -> Option<PathBuf> {
    Some(prefix()?.0.join("share/lutris-console").join(rel))
}

/// `<prefix>/lib/lutris-console/<rel>` of the package this program came with, or for an AppImage that lacks it the
/// system package's.
pub fn lib(rel: &str) -> Option<PathBuf> {
    let (prefix, image) = prefix()?;
    Some(lib_of(prefix, image, Path::new(SYSTEM_LIB), rel))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_program_in_a_system_bin_folder_has_a_package() {
        let p = |s: &str| prefix_of(Path::new(s)).map(|p| p.to_str().unwrap());
        assert_eq!(p("/usr/bin/lutris-console"), Some("/usr"));
        assert_eq!(p("/usr/local/bin/lutris-console"), Some("/usr/local"));
        assert_eq!(p("/usr/bin/lutris-console (deleted)"), Some("/usr"));
        assert_eq!(p("/home/u/.local/bin/lutris-console"), None);
        assert_eq!(p("/src/target/release/lutris-console"), None);
        assert_eq!(p("/usr/bin/x/lutris-console"), None);
        // the tests run from the build folder: no package
        assert_eq!(share("nxe"), None);
        assert_eq!(lib("gsr"), None);
    }

    #[test]
    fn a_program_in_an_appimage_has_the_files_of_the_image() {
        let d = tempfile::tempdir().unwrap();
        let bin = d.path().join("usr/bin");
        std::fs::create_dir_all(&bin).unwrap();
        let exe = bin.join("lutris-console");
        // a folder that only looks like one (an unpacked package) is no image
        assert_eq!(image_prefix_of(&exe), None);
        std::fs::write(d.path().join("AppRun"), "").unwrap();
        assert_eq!(image_prefix_of(&exe), None);
        std::fs::write(d.path().join("org.lutrisconsole.Console.desktop"), "").unwrap();
        assert_eq!(image_prefix_of(&exe), Some(d.path().join("usr")));
        // the start file itself, and a program deeper down or elsewhere in it, are not in its bin folder
        assert_eq!(image_prefix_of(&d.path().join("AppRun")), None);
        assert_eq!(image_prefix_of(&bin.join("x/lutris-console")), None);
        assert_eq!(image_prefix_of(&d.path().join("opt/bin/x")), None);
        assert_eq!(image_prefix_of(Path::new("/usr/bin/lutris-console")), None);
    }

    #[test]
    fn only_a_program_in_an_appimage_is_told_which() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("F");
        let is = |said: &Path, in_one| image_of(said.into(), in_one).map(|(p, _)| p);
        assert_eq!(is(&file, true), None, "it is not there");
        std::fs::write(&file, "").unwrap();
        assert_eq!(is(&file, true).as_ref(), Some(&file));
        assert_eq!(is(&file, false), None);
        assert_eq!(is(Path::new("F"), true), None);
        assert_eq!(is(Path::new(""), true), None);
        // the tests run from the build folder, and nobody said anything
        assert_eq!(image(), None);
        assert_eq!(running(), Path::new("/proc/self/exe"));
    }

    #[test]
    fn an_appimage_that_is_moved_while_it_runs_is_found() {
        let d = tempfile::tempdir().unwrap();
        let d = d.path().canonicalize().unwrap();
        let (said, moved) = (d.join("F x"), d.join("G"));
        std::fs::write(&said, "old").unwrap();
        let file = File::open(&said).unwrap();
        assert_eq!(place_of(&said, &file), said);
        std::fs::rename(&said, &moved).unwrap();
        assert_eq!(place_of(&said, &file), moved);
        // another one was put there: that is the one to start next
        std::fs::write(&said, "new").unwrap();
        assert_eq!(place_of(&said, &file), said);
        assert_eq!(std::fs::read_to_string(open_path(&file)).unwrap(), "old");
        std::fs::remove_file(&said).unwrap();
        std::fs::remove_file(&moved).unwrap();
        assert_eq!(place_of(&said, &file), said, "it is nowhere");
    }

    #[test]
    fn an_image_takes_its_own_file_then_the_system_packages() {
        let d = tempfile::tempdir().unwrap();
        let (usr, sys) = (d.path().join("usr"), d.path().join("sys"));
        let own = usr.join("lib/lutris-console/gsr/rec");
        let theirs = sys.join("gsr/rec");
        let lib = |image| lib_of(&usr, image, &sys, "gsr/rec");
        // nowhere: the image's path, which is not there
        assert_eq!(lib(true), own);
        std::fs::create_dir_all(theirs.parent().unwrap()).unwrap();
        std::fs::write(&theirs, "").unwrap();
        assert_eq!(lib(true), theirs);
        // a package or a user install never reads another's file
        assert_eq!(lib(false), own);
        std::fs::create_dir_all(own.parent().unwrap()).unwrap();
        std::fs::write(&own, "").unwrap();
        assert_eq!(lib(true), own);
    }
}
