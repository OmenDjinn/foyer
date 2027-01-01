//! Small readers for `/proc/<pid>/{stat,environ,cmdline}`. Everything takes the proc root
//! as a parameter so tests can use a fake tree in a temp dir.

use std::collections::BTreeMap;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

/// The fields of `/proc/<pid>/stat` we use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Stat {
    pub comm: String,
    pub state: char,
    pub ppid: u32,
    /// Start time in clock ticks since boot (field 22).
    pub start: u64,
}

impl Stat {
    /// Zombie or dead.
    pub fn is_dead(&self) -> bool {
        matches!(self.state, 'Z' | 'X' | 'x')
    }
}

/// Parse the text of a stat file. The comm may contain spaces and parentheses, so split at
/// the first `(` and the last `)`.
pub(crate) fn parse_stat(text: &str) -> Option<Stat> {
    let lp = text.find('(')?;
    let rp = text.rfind(')')?;
    if rp < lp {
        return None;
    }
    let comm = text[lp + 1..rp].to_owned();
    let mut rest = text[rp + 1..].split_whitespace();
    let state = rest.next()?.chars().next()?;
    let ppid: u32 = rest.next()?.parse().ok()?;
    // after state(3), ppid(4): fields 5..=21 are 17 values, then starttime (22)
    let start: u64 = rest.nth(17)?.parse().ok()?;
    Some(Stat {
        comm,
        state,
        ppid,
        start,
    })
}

pub(crate) fn read_stat(proc_root: &Path, pid: u32) -> Option<Stat> {
    let text = std::fs::read(proc_root.join(pid.to_string()).join("stat")).ok()?;
    parse_stat(&String::from_utf8_lossy(&text))
}

/// Numeric entries of the proc root with their directory.
pub(crate) fn pids(proc_root: &Path) -> Vec<u32> {
    let Ok(rd) = std::fs::read_dir(proc_root) else {
        return Vec::new();
    };
    rd.filter_map(|e| e.ok()?.file_name().to_str()?.parse::<u32>().ok())
        .collect()
}

/// True when the process directory is owned by `uid`.
pub(crate) fn owned_by(proc_root: &Path, pid: u32, uid: u32) -> bool {
    std::fs::metadata(proc_root.join(pid.to_string()))
        .map(|m| m.uid() == uid)
        .unwrap_or(false)
}

/// The cmdline as arguments (empty when unreadable or a kernel thread).
pub(crate) fn read_cmdline(proc_root: &Path, pid: u32) -> Vec<String> {
    let Ok(raw) = std::fs::read(proc_root.join(pid.to_string()).join("cmdline")) else {
        return Vec::new();
    };
    raw.split(|b| *b == 0)
        .filter(|s| !s.is_empty())
        .map(|s| String::from_utf8_lossy(s).into_owned())
        .collect()
}

/// Read the whole environment of `pid`. `None` when unreadable. The tracker calls this every scan
/// for each `lutris-wrapper` (the game token `LUTRIS_GAME_UUID`, `GAME_NAME`, `GAME_DIRECTORY`,
/// launch arguments) and for the members of a group that is not yet known to be umu or Steam (the
/// `UMU_ID` marker). Values are only compared and kept for those names; the console never logs or
/// stores a whole environment (it can hold tokens and launch arguments).
pub(crate) fn read_environ(proc_root: &Path, pid: u32) -> Option<BTreeMap<String, String>> {
    let raw = std::fs::read(proc_root.join(pid.to_string()).join("environ")).ok()?;
    Some(
        raw.split(|b| *b == 0)
            .filter_map(|item| {
                let s = String::from_utf8_lossy(item);
                let (k, v) = s.split_once('=')?;
                Some((k.to_owned(), v.to_owned()))
            })
            .collect(),
    )
}

/// The file names of a Lutris GUI's program (D55): Lutris itself and this machine's `lutris-steamgrid`
/// wrapper (`/usr/bin/python3 /opt/lutris-steamgrid/bin/lutris-steamgrid`).
pub(crate) const LUTRIS_NAMES: [&str; 2] = ["lutris", "lutris-steamgrid"];

fn file_name(arg: &str) -> &str {
    arg.rsplit('/').next().unwrap_or(arg)
}

/// Is this command line a Lutris GUI (the `/proc` half of D55)? Its program (`argv[0]`) has the file name
/// `lutris` or `lutris-steamgrid`, or the program is a Python interpreter (`python`, `python3`,
/// `python3.14`) and one of its arguments has that file name (the script it runs: `python3
/// /usr/bin/lutris`). An argument of any other program does not count (an editor with a file called
/// `lutris` open is not Lutris), and neither do `lutris-wrapper` (Lutris's game launcher) or
/// `lutris-console`.
pub(crate) fn cmdline_is_lutris(args: &[String]) -> bool {
    let Some(prog) = args.first() else {
        return false;
    };
    let is_lutris = |a: &String| LUTRIS_NAMES.contains(&file_name(a));
    if is_lutris(prog) {
        return true;
    }
    file_name(prog).starts_with("python") && args[1..].iter().any(is_lutris)
}

/// The first process under `proc_root` that is owned by `uid`, is not `own_pid` and whose command line
/// is Lutris's ([`cmdline_is_lutris`]). `below`: only a program in this folder.
pub(crate) fn lutris_pid(
    proc_root: &Path,
    uid: u32,
    own_pid: u32,
    below: Option<&Path>,
) -> Option<u32> {
    let mut all = pids(proc_root);
    all.sort_unstable();
    all.into_iter().find(|&pid| {
        pid != own_pid
            && owned_by(proc_root, pid, uid)
            && {
                let args = read_cmdline(proc_root, pid);
                cmdline_is_lutris(&args)
                    && below.is_none_or(|b| args.iter().any(|a| Path::new(a).starts_with(b)))
            }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stat_with_awkward_comm() {
        let fields: Vec<String> = std::iter::once("S".to_string())
            .chain(std::iter::once("42".to_string()))
            .chain((0..17).map(|_| "0".to_string()))
            .chain(std::iter::once("777".to_string()))
            .collect();
        let text = format!("9 (a) b (c)) {} 0 0\n", fields.join(" "));
        let s = parse_stat(&text).unwrap();
        assert_eq!(s.comm, "a) b (c)");
        assert_eq!((s.ppid, s.start, s.state), (42, 777, 'S'));
        assert!(parse_stat("garbage").is_none());
    }

    fn proc_with(cmdlines: &[(u32, &[u8])]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (pid, raw) in cmdlines {
            let d = dir.path().join(pid.to_string());
            std::fs::create_dir(&d).unwrap();
            std::fs::write(d.join("cmdline"), raw).unwrap();
        }
        dir
    }

    fn uid() -> u32 {
        nix::unistd::getuid().as_raw()
    }

    /// D55 fallback on the command lines read from this machine (spec 10.8): the scan over a proc tree
    /// that holds exactly one of them.
    #[test]
    fn procinfo_lutris_real_cmdline() {
        let cases: [(&[u8], bool); 8] = [
            // the user's Lutris: the steamgrid wrapper execs python3 with the mod's launcher
            (
                b"/usr/bin/python3\0/opt/lutris-steamgrid/bin/lutris-steamgrid\0",
                true,
            ),
            (b"python3\0/usr/bin/lutris\0", true),
            (b"/usr/bin/lutris\0", true),
            (b"/usr/bin/python3.14\0-X\0dev\0/usr/bin/lutris\0lutris:rungameid/7\0", true),
            (b"/usr/bin/lutris-wrapper\0Some Game\0x\0y\0/usr/bin/wine\0game.exe\0", false),
            (b"/home/u/.local/bin/lutris-console\0--windowed\0", false),
            // an argument of another program called lutris is not Lutris
            (b"/usr/bin/vim\0/home/u/notes/lutris\0", false),
            // Python running another program is not Lutris
            (b"/usr/bin/python3\0/usr/bin/lutris-console-tool\0lutris.yml\0", false),
        ];
        for (raw, want) in cases {
            let proc = proc_with(&[(4242, raw)]);
            assert_eq!(
                lutris_pid(proc.path(), uid(), 1, None).is_some(),
                want,
                "{}",
                String::from_utf8_lossy(raw)
            );
        }
        // this process is never counted, and neither is another user's process
        let proc = proc_with(&[(4242, b"python3\0/usr/bin/lutris\0")]);
        assert_eq!(lutris_pid(proc.path(), uid(), 4242, None), None);
        assert_eq!(lutris_pid(proc.path(), uid() + 1, 1, None), None);
        assert_eq!(lutris_pid(proc.path(), uid(), 1, None), Some(4242));
        // Foyer's own one, and an open window of the system's beside it
        let ours = Path::new("/home/u/.local/share/lutris-console/components/lutris");
        assert_eq!(lutris_pid(proc.path(), uid(), 1, Some(ours)), None);
        let proc = proc_with(&[
            (4242, b"/usr/bin/python3\0/usr/bin/lutris\0"),
            (4343, b"/usr/bin/python3\0/home/u/.local/share/lutris-console/components/lutris/current/tree/bin/lutris\0lutris:rungameid/7\0"),
        ]);
        assert_eq!(
            lutris_pid(proc.path(), uid(), 1, Some(ours)),
            Some(4343)
        );
        // an empty argument list (a kernel thread) is not Lutris
        assert!(!cmdline_is_lutris(&[]));
    }
}
