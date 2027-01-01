//! Which folders and files an extension's sandbox keeps out of reach.

use super::*;

/// Drop every writable folder that is, holds or lies inside the Lutris data folder (pga.db and the game
/// files). The console backs pga.db up before it writes it; an extension has no such rule, so it only
/// gets read access there (`fs_read`, or the host methods) (r2 final).
pub(crate) fn without_lutris_data(rw: Vec<PathBuf>, lutris: &[PathBuf]) -> Vec<PathBuf> {
    let canon = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    let lutris: Vec<PathBuf> = lutris.iter().map(|p| canon(p)).collect();
    rw.into_iter()
        .filter(|p| {
            let c = canon(p);
            let hit = lutris.iter().any(|l| c.starts_with(l) || l.starts_with(&c));
            if hit {
                tracing::warn!(path = %p.display(), "fs_write on the Lutris data folder is not given to an extension");
            }
            !hit
        })
        .collect()
}

/// Folders and files that no manifest can show to a sandboxed extension: the system's runtime
/// and device folders (session bus, docker and other sockets), and the user's keys, config and
/// programs. A folder that holds one of them (the home folder, `/`) is refused too.
pub fn sandbox_denied_roots(home: Option<&Path>) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = ["/run", "/var/run", "/dev", "/proc", "/sys"]
        .iter()
        .map(PathBuf::from)
        .collect();
    if let Some(h) = home.filter(|h| h.is_absolute()) {
        for d in [
            ".ssh",
            ".gnupg",
            ".config",
            ".local/bin",
            ".local/share/keyrings",
            ".aws",
            ".kube",
            ".password-store",
            ".mozilla",
            // what the user's shell, the session and systemd --user run later, outside the box
            // (r2b-ext-1-3): start-up files, user units, desktop entries and bus services
            ".bashrc",
            ".bash_profile",
            ".bash_login",
            ".bash_logout",
            ".profile",
            ".zshrc",
            ".zshenv",
            ".zprofile",
            ".zlogin",
            ".xprofile",
            ".xinitrc",
            ".xsession",
            ".pam_environment",
            ".local/share/systemd",
            ".local/share/applications",
            ".local/share/dbus-1",
            ".local/share/autostart",
            ".config/autostart",
        ] {
            v.push(h.join(d));
        }
    }
    v.into_iter()
        .map(|p| p.canonicalize().unwrap_or(p))
        .collect()
}

/// Folders inside the Lutris data folder that hold the user's API keys. A manifest may ask for the
/// Lutris data folder (a library source does), so these are hidden inside it with an empty
/// in-memory folder instead of refusing the whole request (r2b-ext-1-4).
pub fn sandbox_masked_folders(lutris_data: &[PathBuf], home: Option<&Path>) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = lutris_data.iter().map(|d| d.join("steamgrid")).collect();
    if let Some(h) = home {
        v.push(h.join(".local/share/lutris/steamgrid"));
        v.push(
            h.join(".local/share")
                .join(lco_base::parts::OWN_LUTRIS)
                .join("steamgrid"),
        );
    }
    if let Some(x) = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from) {
        v.push(x.join("lutris/steamgrid"));
        v.push(x.join(lco_base::parts::OWN_LUTRIS).join("steamgrid"));
    }
    v.retain(|p| p.is_absolute() && p.is_dir());
    v.sort();
    v.dedup();
    v
}

/// Does a denied root rule out `p`? `/run` is denied as a whole (session bus, docker and other
/// sockets), except the mount points of removable drives, `/run/media/<user>/<drive>`: those
/// can be shown (r24-SB-1). A socket in them is still never bound.
pub fn sandbox_path_is_denied(p: &Path, denied: &[PathBuf]) -> bool {
    let removable = p.starts_with("/run/media") && p.components().count() >= 5;
    denied.iter().any(|d| {
        if removable && d == Path::new("/run") {
            return false;
        }
        p.starts_with(d) || d.starts_with(p)
    })
}

/// A socket, device or pipe is never bound into a sandbox, whatever its folder.
pub fn sandbox_special_file(p: &Path) -> bool {
    use std::os::unix::fs::FileTypeExt;
    std::fs::metadata(p)
        .map(|m| {
            let t = m.file_type();
            t.is_socket() || t.is_block_device() || t.is_char_device() || t.is_fifo()
        })
        .unwrap_or(false)
}
