use super::*;
use std::io::Write;

const OK: &str = "[2026-01-01 00:00:02] [ WaitingForLibraryReady ] SetLoginState: Success - OK\n";
const ASK: &str = "[2026-01-01 00:00:01] [ None ] SetLoginState: WaitingForCredentials - OK\n";
const OTHER: &str = "[2026-01-01 00:00:01] [ None ] SetLoginState: WaitingForServerResponse - OK\n";

struct Folder(PathBuf);

impl Folder {
    fn new(tag: &str) -> Folder {
        let d = std::env::temp_dir().join(format!("lco-steam-login-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Folder(d)
    }

    fn files(&self) -> LogFiles {
        [Some(self.0.join("log.txt")), None, None]
    }

    fn add(&self, text: &[u8]) {
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.0.join("log.txt"))
            .unwrap()
            .write_all(text)
            .unwrap();
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn only_what_came_after_the_mark_counts_and_the_last_state_wins() {
    let f = Folder::new("after");
    f.add(format!("{ASK}{OK}").as_bytes());
    let mark = LogMark::take(&f.files());
    assert_eq!(mark.read(&f.files()), Login::Nothing);
    f.add(OTHER.as_bytes());
    assert_eq!(mark.read(&f.files()), Login::Nothing);
    f.add(ASK.as_bytes());
    f.add(OTHER.as_bytes());
    assert_eq!(mark.read(&f.files()), Login::NeedsSignIn);
    f.add(OK.as_bytes());
    assert_eq!(mark.read(&f.files()), Login::SignedIn);
    f.add(ASK.as_bytes());
    assert_eq!(mark.read(&f.files()), Login::NeedsSignIn);
}

#[test]
fn a_missing_log_is_looked_for_again_and_read_from_its_beginning() {
    let f = Folder::new("missing");
    let mark = LogMark::take(&f.files());
    assert_eq!(mark, LogMark::default());
    assert_eq!(mark.read(&f.files()), Login::Nothing);
    f.add(OK.as_bytes());
    assert_eq!(mark.read(&f.files()), Login::SignedIn);
}

#[test]
fn a_replaced_or_shorter_log_is_read_from_its_beginning() {
    let f = Folder::new("rotate");
    f.add(OTHER.repeat(20).as_bytes());
    let mark = LogMark::take(&f.files());
    let log = f.0.join("log.txt");
    // replaced: a new file that is longer than the mark, its sign-in near the start
    std::fs::write(f.0.join("new"), format!("{OK}{}", OTHER.repeat(40))).unwrap();
    std::fs::rename(f.0.join("new"), &log).unwrap();
    assert_eq!(mark.read(&f.files()), Login::SignedIn);
    // cut short in place
    let mark = LogMark::take(&f.files());
    std::fs::write(&log, ASK).unwrap();
    assert_eq!(mark.read(&f.files()), Login::NeedsSignIn);
}

#[test]
fn a_half_line_junk_and_a_long_tail() {
    let f = Folder::new("junk");
    f.add(b"\xff\xfe junk \x00\n");
    f.add(OK.trim_end().as_bytes());
    let none = LogMark::default();
    assert_eq!(none.read(&f.files()), Login::Nothing, "no newline yet");
    f.add(b"\r\n");
    assert_eq!(none.read(&f.files()), Login::SignedIn);
    // only the end of a long new part is read
    f.add("x\n".repeat(READ_CAP as usize).as_bytes());
    assert_eq!(none.read(&f.files()), Login::Nothing);
    f.add(ASK.as_bytes());
    assert_eq!(none.read(&f.files()), Login::NeedsSignIn);
}

#[test]
fn the_places_of_the_log() {
    let some = |s: &str| Some(OsString::from(s));
    let [x, a, b] = log_files(some("/d"), some("/h"));
    assert_eq!(x, Some("/d/Steam/logs/steamui_login.txt".into()));
    assert_eq!(
        a,
        Some("/h/.local/share/Steam/logs/steamui_login.txt".into())
    );
    assert_eq!(b, Some("/h/.steam/steam/logs/steamui_login.txt".into()));
    assert_eq!(log_files(some(""), None), [None, None, None]);
}
