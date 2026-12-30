use super::*;
use std::os::unix::fs::PermissionsExt;
use std::process::{Command, Stdio};

/// A PC that is nothing but a folder of pretend programs. `pacman` and its kind keep what is installed in the file `have`.
struct Pc(tempfile::TempDir);

const PACMAN: &str = r#"
case "$1" in
  -Si) grep -qx "$2" "$PC/lists" ;;
  -S) for p; do :; done; [ ! -e "$PC/broken" ] || exit 1; echo "$p" >> "$PC/have"; [ "$p" != brave-origin-bin ] || cp "$PC/ok" "$PC/bin/brave-origin" ;;
  -Qq) shift; for p; do
         grep -x "$p" "$PC/have"
         # the package that provides the other name answers for it, too
         [ "$p" != brave-browser ] || grep -x brave-bin "$PC/have"
       done; true ;;
  -R) [ ! -e "$PC/held" ] || exit 1
      for p; do grep -vxe "$p" "$PC/have" > "$PC/n"; mv "$PC/n" "$PC/have"; done; rm -f "$PC/bin/brave" ;;
esac"#;
const HELPER: &str =
    r#"for p; do :; done; echo "$p" >> "$PC/have"; cp "$PC/ok" "$PC/bin/brave-origin""#;
const DPKG_QUERY: &str = r#"grep -qx brave-browser "$PC/have" && echo "installed brave-browser""#;
const APT: &str = r#"
case "$1" in
  install) echo brave-origin >> "$PC/have"; cp "$PC/ok" "$PC/bin/brave-origin" ;;
  remove) grep -vx brave-browser "$PC/have" > "$PC/n"; mv "$PC/n" "$PC/have" ;;
esac"#;

impl Pc {
    fn new(have: &str) -> Pc {
        let pc = Pc(tempfile::tempdir().unwrap());
        std::fs::create_dir(pc.0.path().join("bin")).unwrap();
        pc.program("../ok", "");
        pc.program("sudo", r#"echo "sudo $*" >> "$PC/log"; "$@""#);
        for real in [
            "sh", "cat", "cp", "mv", "rm", "grep", "sed", "sort", "mktemp",
        ] {
            let there = ["/usr/bin", "/bin"].map(|d| Path::new(d).join(real));
            let there = there.iter().find(|p| p.exists()).expect(real);
            std::os::unix::fs::symlink(there, pc.0.path().join("bin").join(real)).unwrap();
        }
        pc.file("have", have);
        pc.file("lists", "");
        pc.file("log", "");
        pc
    }
    fn file(&self, name: &str, text: &str) {
        std::fs::write(self.0.path().join(name), text).unwrap();
    }
    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.0.path().join(name)).unwrap()
    }
    fn program(&self, name: &str, body: &str) {
        let p = self.0.path().join("bin").join(name);
        std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    /// Its exit code and what it said.
    fn run(&self, args: &[&str]) -> (i32, String) {
        let out = Command::new("/bin/sh")
            .arg("-c")
            .arg(SCRIPT)
            .arg("replace-brave.sh")
            .args(args)
            .env_clear()
            .env("PATH", self.0.path().join("bin"))
            .env("PC", self.0.path())
            .stdin(Stdio::null())
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&out.stdout).into_owned()
            + &String::from_utf8_lossy(&out.stderr);
        (out.status.code().unwrap_or(-1), said)
    }
}

/// CachyOS: the regular Brave, and Brave Origin in the system's lists.
fn cachyos() -> Pc {
    let pc = Pc::new("brave-bin\nother\n");
    pc.program("pacman", PACMAN);
    pc.program("brave", "");
    pc.file("lists", "brave-origin-bin\n");
    pc
}

#[test]
fn brave_origin_comes_and_then_the_old_one_goes() {
    let pc = cachyos();
    let (code, said) = pc.run(&[]);
    assert_eq!(code, 0, "{said}");
    assert_eq!(pc.read("have"), "other\nbrave-origin-bin\n");
    assert_eq!(
        pc.read("log"),
        "sudo pacman -S --needed --noconfirm brave-origin-bin\nsudo pacman -R --noconfirm brave-bin\n"
    );
    assert!(
        said.contains("has taken the place of the old Brave"),
        "{said}"
    );
    // once more: nothing left to do, and nothing done
    let (code, said) = pc.run(&[]);
    assert_eq!(code, 0, "{said}");
    assert_eq!(pc.read("log").lines().count(), 2);
}

#[test]
fn the_old_one_stays_when_that_was_asked_for() {
    let pc = cachyos();
    let (code, said) = pc.run(&["--keep"]);
    assert_eq!(code, 0, "{said}");
    assert_eq!(pc.read("have"), "brave-bin\nother\nbrave-origin-bin\n");
}

#[test]
fn nothing_is_removed_when_brave_origin_did_not_come() {
    let pc = cachyos();
    pc.file("broken", "");
    let (code, said) = pc.run(&[]);
    assert_eq!(code, 1, "{said}");
    assert!(said.contains("so nothing was removed"), "{said}");
    assert_eq!(pc.read("have"), "brave-bin\nother\n");
}

#[test]
fn an_old_one_that_cannot_be_removed_is_said() {
    let pc = cachyos();
    pc.file("held", "");
    let (code, said) = pc.run(&[]);
    assert_eq!(code, 1, "{said}");
    assert!(said.contains("could not be removed"), "{said}");
    assert!(pc.read("have").contains("brave-origin-bin"));
}

#[test]
fn where_it_is_not_in_the_lists_the_helper_gets_it() {
    for helper in ["paru", "yay"] {
        let pc = cachyos();
        pc.file("lists", "");
        pc.program(helper, HELPER);
        let (code, said) = pc.run(&[]);
        assert_eq!(code, 0, "{helper}: {said}");
        assert_eq!(pc.read("have"), "other\nbrave-origin-bin\n", "{helper}");
    }
}

#[test]
fn debian_has_other_names() {
    let pc = Pc::new("brave-browser\n");
    pc.program("apt-get", APT);
    pc.program("dpkg-query", DPKG_QUERY);
    let (code, said) = pc.run(&[]);
    assert_eq!(code, 0, "{said}");
    assert_eq!(pc.read("have"), "brave-origin\n");
}

#[test]
fn a_system_nobody_knows_is_left_alone() {
    let (code, said) = Pc::new("").run(&[]);
    assert_eq!(code, 1);
    assert!(said.contains("brave.com/origin/linux"), "{said}");
}

#[test]
fn when_it_is_asked_about() {
    let s = |origin, old, own, used| State {
        origin,
        old,
        own,
        used,
    };
    assert!(s(false, true, false, true).asks());
    assert!(s(false, true, true, true).asks(), "the apps need it");
    assert!(s(true, true, false, true).asks(), "nobody uses it any more");
    assert!(
        !s(true, true, true, true).asks(),
        "it is the user's own, and in nobody's way"
    );
    assert!(
        !s(false, true, false, false).asks(),
        "the apps are not used"
    );
    assert!(!s(true, false, false, true).asks());
    assert!(!s(false, false, false, true).asks());
    // an app that is asked for
    assert!(s(false, true, true, false).blocks());
    assert!(!s(true, true, false, true).blocks());
    assert!(!s(false, false, false, true).blocks());
}

#[test]
fn a_profile_of_the_user_is_told_from_what_foyer_left() {
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().join("BraveSoftware/Brave-Browser");
    std::fs::create_dir_all(dir.join("NativeMessagingHosts")).unwrap();
    std::fs::create_dir_all(dir.join("Crash Reports")).unwrap();
    assert!(!own_profile(t.path()));
    std::fs::write(dir.join("Local State"), "{}").unwrap();
    assert!(own_profile(t.path()));

    let apps = t.path().join("apps");
    assert!(!used(&apps));
    std::fs::create_dir_all(apps.join("youtube/profile")).unwrap();
    assert!(used(&apps));
}

#[test]
fn the_terminal_gets_the_script_as_its_command() {
    let t = tempfile::tempdir().unwrap();
    let path = t.path().as_os_str();
    let script = Path::new("/d/replace-brave.sh");
    assert_eq!(command(path, script, false), None);
    let put = |n: &str| {
        let p = t.path().join(n);
        std::fs::write(&p, "").unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        p
    };
    let args = |v: &[&str]| v.iter().map(OsString::from).collect::<Vec<_>>();
    let konsole = put("konsole");
    assert_eq!(
        command(path, script, true),
        Some((
            konsole,
            args(&["-e", "sh", "/d/replace-brave.sh", "--keep"])
        ))
    );
    // the one the user has chosen goes first
    let chosen = put("xdg-terminal-exec");
    assert_eq!(
        command(path, script, false),
        Some((chosen, args(&["sh", "/d/replace-brave.sh"])))
    );
}
