//! What must hold whatever the PC looks like: the order of things, failures said in words, rights, and Foyer's
//! settings. On made-up PCs.
//!
//! SPDX-License-Identifier: GPL-3.0-only

mod common;

use common::*;
use lco_parts::parts::*;
use lco_setup::demo::{self, Fake};
use lco_setup::facts::{Facts, KEPT};
use lco_setup::host::{Host, Pc};
use lco_setup::model::*;
use lco_setup::shell;
use lco_setup::wizard::{self, Wizard};
use std::ffi::OsString;
use std::path::Path;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

const BROKEN: &str = "[ui]\ntheme = \"nxe\nscale = = 3\n";
const DONE_MARK: &str = ".local/share/lutris-console/setup-done";

// the order of things

#[test]
fn the_updates_go_first_and_a_failure_of_what_is_needed_stops() {
    let mut walk = Walk::new(demo::fresh());
    let line = walk.all(PageId::YourPc).unwrap();
    assert_eq!(line, "sudo pacman -Syu --noconfirm");
    assert!(walk.w.closing().unwrap().contains("half done"));
    assert!(fed(&walk.carry_out(&line, 1)).is_none(), "nothing after it");
    let row = walk.row(PageId::YourPc, "pc.updates");
    assert_eq!(row.word, "Did not work");
    assert_eq!(row.buttons[0].label, "Try again");
    assert!(walk.w.terminal().shown);
    let view = walk.w.view();
    assert_eq!(view.footer.primary.label, "Try again");
    assert_eq!(view.footer.other.unwrap().label, "Continue anyway");
}

#[test]
fn what_foyer_can_do_without_does_not_hold_up_the_rest() {
    let mut walk = Walk::new(ready(demo::fresh()));
    // only the browser and the small programs are in that line
    let lines = walk.press(PageId::YourPc, "sudo pacman -S ");
    assert!(
        lines.last().unwrap().starts_with(RUN),
        "its own parts came all the same: {lines:#?}"
    );
    // it is said at the end, not lost under what went well
    let t = walk.w.terminal();
    assert!(t.head.starts_with("It did not finish"), "{t:?}");
    assert!(t.shown);
    assert_eq!(walk.row(PageId::YourPc, "pc.brave").word, "Did not work");
    let view = walk.w.view();
    assert_eq!(view.footer.primary.label, "Continue");
    assert!(walk.run(PageId::YourPc, "pc.brave").is_some());
}

#[test]
fn ctrl_c_ends_all_of_it() {
    let mut walk = Walk::new(ready(demo::fresh()));
    let line = walk.all(PageId::YourPc).unwrap();
    assert!(fed(&walk.carry_out(&line, 130)).is_none());
    assert_eq!(walk.w.terminal().head, "Stopped");
}

#[test]
fn what_runs_well_but_changes_nothing_is_not_ready() {
    let mut walk = Walk::new(ready(demo::fresh()));
    let line = walk.run(PageId::YourPc, "pc.brave").unwrap();
    walk.end(&line, 0, "");
    assert_eq!(
        walk.w.terminal().head,
        "It ran, but something is still missing"
    );
    assert_eq!(walk.row(PageId::YourPc, "pc.brave").word, "Not ready");
}

/// What the password is typed for stays one thing: the terminal comes for it, and it is kept until the button is done.
#[test]
fn the_password_is_asked_for_once() {
    let mut walk = Walk::new(demo::fresh());
    walk.page(PageId::YourPc);
    assert!(!walk.w.terminal().shown);
    let fx = walk.w.act(Action::RunAll);
    let line = fed(&fx).unwrap();
    assert!(!walk.w.terminal().shown);
    walk.w.asking(true);
    let t = walk.w.terminal();
    assert!(t.shown && t.ask && t.status == "Waiting for you", "{t:?}");
    assert_eq!(walk.w.view().footer.primary.label, "Type your password");
    assert_eq!(walk.w.asking(false), [Effect::Hold(true)]);
    let mut fx = walk.carry_out(&line, 0);
    while let Some(line) = fed(&fx) {
        assert!(walk.w.terminal().shown);
        assert!(!fx.contains(&Effect::Hold(false)));
        fx = walk.carry_out(&line, 0);
    }
    assert!(fx.contains(&Effect::Hold(false)), "{fx:?}");
    assert!(!walk.w.terminal().shown, "nothing to look at any more");
}

/// However the button ends, sudo is not kept awake after it.
#[test]
fn the_password_is_let_go_when_it_fails_too() {
    let typed = |pc: Fake| {
        let mut walk = Walk::new(pc);
        let line = walk.all(PageId::YourPc).unwrap();
        walk.w.asking(true);
        walk.w.asking(false);
        (walk, line)
    };
    for code in [1, 130] {
        let (mut walk, line) = typed(demo::fresh());
        let fx = walk.carry_out(&line, code);
        assert!(fx.contains(&Effect::Hold(false)), "{code}: {fx:?}");
    }
    // a game starts in the middle of it, with the controller service still to come
    let (mut walk, line) = typed(ready(demo::fresh()));
    walk.pc
        .file("/proc/42/cmdline", "reaper\0SteamLaunch\0AppId=1\0");
    let mut fx = walk.carry_out(&line, 0);
    while let Some(line) = fed(&fx) {
        assert!(!line.contains("controllers"), "{line}");
        fx = walk.carry_out(&line, 0);
    }
    assert!(fx.contains(&Effect::Hold(false)), "{fx:?}");
}

#[test]
fn the_controller_service_is_not_installed_under_a_game() {
    let pc = ready(demo::fresh());
    pc.file("/proc/42/cmdline", "reaper\0SteamLaunch\0AppId=1\0");
    let mut walk = Walk::new(pc);
    let lines = walk.press(PageId::YourPc, "");
    assert!(!lines.iter().any(|l| l.contains("controllers")));
    let row = walk.row(PageId::YourPc, "pc.controllers");
    assert_eq!(row.word, "A game is running");
}

#[test]
fn a_left_over_lock_is_a_row_and_a_busy_one_is_not() {
    let locked = || {
        let pc = demo::fresh();
        pc.file("/var/lib/pacman/db.lck", "");
        pc
    };
    let pc = locked();
    pc.file("/proc/1/cmdline", "/sbin/init\0");
    let mut walk = Walk::open(pc);
    let lock = walk.row(PageId::YourPc, "pc.lock");
    assert_eq!(
        lock.command.as_deref(),
        Some("sudo rm /var/lib/pacman/db.lck")
    );
    // nothing is installed over it, the update included
    assert_eq!(walk.all(PageId::YourPc), lock.command);

    // another package program is at work: nothing to clean up, and nothing is started
    let pc = locked();
    pc.file("/proc/1/cmdline", "/sbin/init\0");
    pc.file("/proc/77/cmdline", "pacman\0-Syu\0");
    let mut walk = Walk::new(pc);
    assert!(walk.find(PageId::YourPc, "pc.lock").is_none());
    let fx = walk.w.act(Action::RunAll);
    assert!(fed(&fx).is_none() && toasts(&fx).contains("Another package tool"));

    // a system that hides other users' processes: nobody can say that none runs
    let mut walk = Walk::new(locked());
    assert!(walk.find(PageId::YourPc, "pc.lock").is_none());
}

#[test]
fn nothing_is_installed_on_a_pc_nobody_knows_to_be_up_to_date() {
    let pc = demo::fresh();
    pc.no_answer("checkupdates");
    let mut walk = Walk::new(pc);
    let row = walk.row(PageId::YourPc, "pc.updates");
    assert_eq!(row.word, "Comes first");
    // updated from here: that counts, also where nobody can check
    let line = walk.all(PageId::YourPc).unwrap();
    assert!(line.contains("-Syu"));
    walk.w.ended(0);
    let next = fed(&walk.look()).unwrap();
    assert!(next.starts_with("sudo pacman -S --needed"), "{next}");
    // packages the user holds back are no updates
    let pc = demo::fresh();
    pc.answer("checkupdates", 0, "linux 6.1-1 -> 6.2-1 [ignored]\n");
    assert!(Walk::new(pc).find(PageId::YourPc, "pc.updates").is_none());
}

#[test]
fn waiting_updates_alone_ask_for_nothing() {
    let pc = demo::done();
    pc.answer("checkupdates", 0, "linux 1 -> 2\nmesa 1 -> 2\n");
    let mut walk = Walk::new(pc);
    assert!(rows(&walk.page(PageId::YourPc)).is_empty());
    assert_eq!(walk.page(PageId::Finish).title, "Ready to play");
    assert!(walk.pc.text(DONE_MARK).is_some());
}

/// pacman's way of writing a time.
fn stamp(secs: u64) -> String {
    let z = (secs / 86_400) as i64 + 719_468;
    let of_era = z % 146_097;
    let yoe = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let doy = of_era - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + z / 146_097 * 400 + i64::from(month <= 2);
    let (day, s) = (doy - (153 * mp + 2) / 5 + 1, secs % 86_400);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}+0000",
        s / 3600,
        s / 60 % 60,
        s % 60
    )
}

/// `checkupdates` is not there, and pacman's log is this: must the system be updated first?
fn by_the_log(log: &str) -> bool {
    let pc = demo::fresh();
    pc.no_program(&["checkupdates"]);
    pc.no_answer("checkupdates");
    pc.file("/var/log/pacman.log", log);
    Walk::new(pc).find(PageId::YourPc, "pc.updates").is_some()
}

#[test]
fn a_full_upgrade_in_pacmans_log_counts_for_a_day() {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    for (hours, end, first) in [
        (2, "[ALPM] transaction completed", false),
        (30, "[ALPM] transaction completed", true),
        (2, "[ALPM] error", true),
    ] {
        let at = stamp(now.as_secs() - hours * 3600);
        let log = format!("[{at}] [PACMAN] starting full system upgrade\n[{at}] {end}\n");
        assert_eq!(by_the_log(&log), first, "{hours} {end}");
    }
    // one that was called off does not count for a later install (far ahead: within the last day on any day)
    let at = "[2999-01-01T10:00:00+0000]";
    let up = format!(
        "{at} [PACMAN] Running 'pacman -Syu'\n{at} [PACMAN] starting full system upgrade\n"
    );
    let done = format!("{at} [ALPM] transaction started\n{at} [ALPM] transaction completed\n");
    let other = format!("{at} [PACMAN] Running 'pacman -S mpv'\n{done}");
    assert!(!by_the_log(&format!("{up}{done}{other}")));
    assert!(by_the_log(&format!("{up}{other}")));
}

// failures said in words

const FAILURES: [(i32, &str, &str, &str); 6] = [
    (
        127,
        "bash: sudo: command not found",
        "sudo is not installed",
        "sudo",
    ),
    (
        1,
        "[sudo] password for tester: \ntester is not in the sudoers file.",
        "Your account may not use sudo",
        "visudo",
    ),
    (
        1,
        "Sorry, try again.\nsudo: 3 incorrect password attempts",
        "The password was not accepted",
        "Press Try again",
    ),
    (
        1,
        "error: failed to synchronize all databases (unable to lock database)",
        "Another package tool is in the way",
        "page 1",
    ),
    (
        1,
        "error: yt-dlp: signature from \"A Packager\" is unknown trust\n:: File is corrupted (invalid or corrupted package (PGP signature)).",
        "A package signature was not accepted",
        "archlinux-keyring",
    ),
    (
        1,
        "error: failed retrieving file 'yt-dlp.pkg.tar.zst' from mirror : The requested URL returned error: 404\nwarning: failed to retrieve some files",
        "A file to download is no longer there",
        "Wait a while",
    ),
];

#[test]
fn what_went_wrong_is_said_in_words_and_stays() {
    for (code, said, head, has) in FAILURES {
        let mut walk = Walk::new(demo::fresh());
        let line = walk.all(PageId::YourPc).unwrap();
        walk.end(&line, code, said);
        let t = walk.w.terminal();
        assert!(t.shown);
        assert_eq!(t.head, head, "{said}");
        assert!(t.text.contains(has), "{}", t.text);
        assert!(!t.text.contains('\n'), "one line: {}", t.text);
        walk.page(PageId::Extras);
        assert_eq!(walk.w.terminal().head, head, "gone on the next page");
        // until the next command, whoever typed it
        walk.w.ended(0);
        assert_ne!(walk.w.terminal().head, head);
    }
}

#[test]
fn only_this_commands_own_lines_are_read() {
    let mut walk = Walk::new(demo::fresh());
    let line = walk.all(PageId::YourPc).unwrap();
    walk.w.ended(1);
    walk.w.printed(&format!(
        "bash: sudo: command not found\n$ {line}\nerror: something else\n$"
    ));
    walk.look();
    assert_eq!(walk.w.terminal().head, "It did not finish (code 1)");
}

const CONFLICT: &str =
    "error: failed retrieving file 'x' from mirror : The requested URL returned error: 404
(1/1) checking keys in keyring
(1/1) checking for file conflicts
error: failed to commit transaction (conflicting files)
x: /usr/bin/x exists in filesystem
Errors occurred, no packages were upgraded.";

const GONE: &str =
    "error: failed retrieving file 'x' from mirror : The requested URL returned error: 404
warning: failed to retrieve some files
error: failed to commit transaction (failed to retrieve some files)
Errors occurred, no packages were upgraded.";

const GOT_PAST: &str =
    "error: failed retrieving file 'x' from mirror : The requested URL returned error: 404
(1/1) checking keys
(1/1) checking integrity
(1/1) loading files
(1/1) installing mpv
error: a hook did not run";

#[test]
fn a_404_that_pacman_got_past_is_not_the_reason() {
    for (said, gone) in [(CONFLICT, false), (GONE, true), (GOT_PAST, false)] {
        let mut walk = Walk::new(demo::fresh());
        let line = walk.all(PageId::YourPc).unwrap();
        walk.end(&line, 1, said);
        let foot = format!("{:?}", walk.w.terminal());
        assert_eq!(foot.contains("no longer there"), gone, "{foot}");
    }
}

#[test]
fn a_foyer_that_ends_at_once_is_reported() {
    let mut walk = Walk::new(demo::done());
    walk.page(PageId::Finish);
    let said = "one\ntwo\nthree\nfour\nfive\nsix\n\x1b[31mcannot open the screen\x1b[0m\n";
    let lines = shell::last_lines(said);
    assert_eq!(lines, "three\nfour\nfive\nsix\ncannot open the screen");
    let fx = walk.w.foyer_ended(&lines);
    assert!(fx.contains(&Effect::Say(lines.clone())), "{fx:?}");
    let t = walk.w.terminal();
    assert!(t.shown);
    assert_eq!(t.head, "Foyer closed again at once");
}

#[test]
fn foyer_is_not_opened_over_a_running_command() {
    let mut walk = Walk::new(ready(demo::half()));
    walk.all(PageId::YourPc).unwrap();
    let fx = walk.w.act(Action::OpenFoyer);
    assert!(!fx.contains(&Effect::Quit), "{fx:?}");
    assert!(toasts(&fx).contains("still being installed"));
}

// the terminal

fn shell_env(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    let env: Vec<(OsString, OsString)> = (pairs.iter())
        .map(|(k, v)| ((*k).into(), (*v).into()))
        .collect();
    let mut out: Vec<(String, String)> = shell::environment(&env)
        .into_iter()
        .map(|(k, v)| (k.into_string().unwrap(), v.into_string().unwrap()))
        .collect();
    out.sort();
    out
}

fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter()
        .map(|(k, v)| ((*k).into(), (*v).into()))
        .collect()
}

#[test]
fn the_shell_speaks_english_and_keeps_the_users_letters() {
    assert_eq!(
        shell_env(&[
            ("LANG", "de_DE.UTF-8"),
            ("LANGUAGE", "de"),
            ("LC_TIME", "en_GB.UTF-8"),
        ]),
        pairs(&[
            ("LANG", "de_DE.UTF-8"),
            ("LC_MESSAGES", "C"),
            ("LC_TIME", "en_GB.UTF-8"),
        ])
    );
    // LC_ALL outranks all others, so they go with it
    assert_eq!(
        shell_env(&[
            ("LANG", "C"),
            ("LC_ALL", "fr_FR.UTF-8"),
            ("LC_COLLATE", "C"),
            ("LC_MESSAGES", "fr_FR.UTF-8"),
            ("HOME", "/h"),
        ]),
        pairs(&[
            ("HOME", "/h"),
            ("LANG", "fr_FR.UTF-8"),
            ("LC_CTYPE", "fr_FR.UTF-8"),
            ("LC_MESSAGES", "C"),
        ])
    );
    assert_eq!(shell_env(&[("LC_ALL", "")]), pairs(&[("LC_MESSAGES", "C")]));
}

#[test]
fn a_password_prompt_is_told_from_a_program_that_takes_keys() {
    let sudo = || true;
    let other = || false;
    // sudo and everything else that reads a whole line without showing it
    assert!(shell::asks_password(true, false, true, other));
    // pwfeedback: sudo shows stars itself, one key at a time
    assert!(shell::asks_password(false, false, true, sudo));
    // a pager, or the shell's own line editor
    assert!(!shell::asks_password(false, false, true, other));
    // sudo passing keys on to a running command
    assert!(!shell::asks_password(false, false, false, sudo));
    assert!(!shell::asks_password(true, true, true, sudo));
}

#[test]
fn the_first_look_is_summed_up_once() {
    let pc = Arc::new(demo::fresh());
    let mut w = Wizard::new(pc.clone());
    let said = |fx: Vec<Effect>| {
        fx.into_iter().find_map(|e| match e {
            Effect::Say(t) if t.starts_with("Checked your PC\n\n") => Some(t),
            _ => None,
        })
    };
    let text = said(w.facts(Facts::gather(pc.as_ref()))).expect("summary");
    for word in ["desktop", "KDE", "multilib", "14 waiting"] {
        assert!(text.contains(word), "{word}: {text}");
    }
    assert!(said(w.facts(Facts::gather(pc.as_ref()))).is_none());
}

#[test]
fn coming_back_from_another_window_looks_once() {
    let mut walk = Walk::new(demo::done());
    assert_eq!(walk.w.returned(), []);
    walk.w.act(Action::OpenUrl("https://example.org".into()));
    assert_eq!(walk.w.returned(), [Effect::Look]);
    assert_eq!(walk.w.returned(), []);
    // a link pressed in the terminal opens a page just the same
    walk.w.went_out();
    assert_eq!(walk.w.returned(), [Effect::Look]);
}

#[test]
fn gnomes_large_text_is_asked_for() {
    const ASK: &str = "gsettings get org.gnome.desktop.interface text-scaling-factor";
    let gnome = demo::gnome();
    gnome.program(&["gsettings"]);
    gnome.answer(ASK, 0, "1.25\n");
    assert_eq!(wizard::gnome_text_scale(&gnome), Some(1.25));
    gnome.answer(ASK, 0, "nonsense");
    assert_eq!(wizard::gnome_text_scale(&gnome), None);
    let kde = demo::fresh();
    kde.program(&["gsettings"]);
    kde.answer(ASK, 0, "1.5\n");
    assert_eq!(wizard::gnome_text_scale(&kde), None);
}

#[test]
fn of_a_long_log_the_end_is_read() {
    let file = std::env::temp_dir().join(format!("foyer-setup-test-{}.log", std::process::id()));
    std::fs::write(&file, format!("first\n{}last\n", "x\n".repeat(1 << 20))).unwrap();
    let pc = Pc::new(Vec::new());
    let (start, end) = (pc.read(&file).unwrap(), pc.read_end(&file).unwrap());
    std::fs::write(&file, "short\n").unwrap();
    let short = pc.read_end(&file).unwrap();
    std::fs::remove_file(&file).unwrap();
    assert!(start.starts_with("first\n") && !start.contains("last"));
    assert!(end.ends_with("last\n") && !end.contains("first"));
    assert_eq!(short, "short\n");
}

// administrator rights

/// A PC whose user `kim` is in the groups given.
fn kim(groups: &str) -> Fake {
    let pc = ready(demo::fresh());
    pc.answer("id -un", 0, "kim\n");
    pc.answer("id -nG", 0, groups);
    pc
}

#[test]
fn without_sudo_or_rights_every_step_is_on_a_line_to_copy() {
    let line = |pc: Fake| {
        let row = Walk::new(pc).row(PageId::YourPc, "pc.sudo");
        assert!(row.copy_only, "{row:?}");
        assert!(row.why.contains("sign out"), "{}", row.why);
        row.command.unwrap()
    };
    let without = |pc: Fake| {
        pc.no_program(&["sudo"]);
        pc
    };
    let no_nano = |pc: Fake| {
        pc.delete("/var/lib/pacman/local/nano-8.7-1/desc");
        pc
    };
    for (pc, steps) in [
        (
            without(kim("kim users")),
            "pacman -S --needed sudo && usermod -aG wheel kim && EDITOR=nano visudo",
        ),
        (
            without(kim("kim wheel")),
            "pacman -S --needed sudo && EDITOR=nano visudo",
        ),
        (
            kim("kim users"),
            "usermod -aG wheel kim && EDITOR=nano visudo",
        ),
        (
            no_nano(kim("kim users")),
            "pacman -S --needed nano && usermod -aG wheel kim && EDITOR=nano visudo",
        ),
        (
            no_nano(without(kim("kim users"))),
            "pacman -S --needed sudo nano && usermod -aG wheel kim && EDITOR=nano visudo",
        ),
    ] {
        assert_eq!(line(pc), format!("su - -c \"{steps}\""));
    }
    assert!(
        Walk::new(kim("kim wheel"))
            .find(PageId::YourPc, "pc.sudo")
            .is_none()
    );
    // where nothing is to be installed nobody needs any of it
    let pc = without(demo::done());
    assert!(Walk::new(pc).find(PageId::YourPc, "pc.sudo").is_none());
}

#[test]
fn a_refusal_by_sudo_keeps_the_line_on_page_1_until_it_works() {
    const REFUSED: &str = "kim is not in the sudoers file.";
    let pc = kim("kim wheel");
    pc.answer("checkupdates", 0, "linux 1 -> 2\n");
    let mut walk = Walk::new(pc);
    let line = walk.all(PageId::YourPc).unwrap();
    walk.end(&line, 1, REFUSED);
    let said = walk.w.terminal().text;
    assert!(said.contains("EDITOR=nano visudo"), "{said}");
    let row = walk.row(PageId::YourPc, "pc.sudo");
    assert_eq!(
        row.command.as_deref(),
        Some("su - -c \"EDITOR=nano visudo\"")
    );
    // looked at again: nothing says any more that it would be refused
    walk.w.act(Action::Check);
    walk.look();
    assert!(walk.find(PageId::YourPc, "pc.sudo").is_none());

    let line = walk.all(PageId::YourPc).unwrap();
    walk.end(&line, 1, REFUSED);
    assert!(walk.find(PageId::YourPc, "pc.sudo").is_some());
    // the user let sudo in, and the next command got through
    let line = walk.run(PageId::YourPc, "pc.updates").unwrap();
    walk.end(&line, 0, "");
    assert!(walk.find(PageId::YourPc, "pc.sudo").is_none());
}

/// The graphics drivers are the system's own business: whatever is missing there, nothing says a word about it.
#[test]
fn nobody_is_asked_about_a_graphics_driver() {
    for vendor in ["", "0x10de\n", "0x1002\n", "0x8086\n"] {
        for pc in [demo::done(), demo::fresh(), demo::ubuntu()] {
            pc.file("/sys/class/drm/card1/device/vendor", vendor);
            let mut walk = Walk::new(pc);
            for page in PAGES {
                let text = format!("{:?}", walk.page(page)).to_lowercase();
                for word in ["graphics", "nvidia", "vulkan-", "mesa", "media-driver"] {
                    assert!(!text.contains(word), "{vendor}: {word}: {text}");
                }
            }
            let said = walk.w.terminal().text.to_lowercase();
            assert!(!said.contains("graphics"), "{vendor}: {said}");
        }
    }
}

#[test]
fn a_restart_is_only_asked_for_after_an_update() {
    let restart = |pc: &Fake| Facts::gather(pc).system.restart;
    let pc = demo::fresh();
    assert!(!restart(&pc));
    pc.file("/proc/sys/kernel/osrelease", "6.0.1\n");
    assert!(restart(&pc));
    // a container, or a system that keeps its modules elsewhere
    pc.delete("/usr/lib/modules");
    assert!(!restart(&pc));

    let pc = demo::done();
    assert!(!restart(&pc));
    pc.file(
        "/proc/driver/nvidia/version",
        "NVRM version: NVIDIA UNIX x86_64 Kernel Module  590.10  Mon Jan  5 2026\n",
    );
    assert!(restart(&pc), "an older driver than the installed one runs");
}

#[test]
fn an_old_plasma_is_named() {
    let mut pc = demo::fresh();
    pc.env.insert("KDE_SESSION_VERSION".into(), "5".into());
    let row = Walk::new(pc).row(PageId::YourPc, "pc.desktop");
    assert_eq!(row.name, "KDE Plasma 5");
    assert!(row.why.contains("Plasma 6 or newer"), "{}", row.why);
    for version in ["6", "7"] {
        let mut pc = demo::fresh();
        pc.env.insert("KDE_SESSION_VERSION".into(), version.into());
        assert!(Walk::new(pc).find(PageId::YourPc, "pc.desktop").is_none());
    }
}

#[test]
fn nobody_is_asked_for_the_video_programs_that_come_with_foyer() {
    for pc in [demo::fresh(), demo::ubuntu()] {
        pc.no_program(&["mpv", "ffmpeg", "ffprobe", "yt-dlp", "bwrap"]);
        let line = Walk::open(pc).line(PageId::YourPc, "pc.programs");
        assert!(line.contains("bubblewrap"), "{line}");
        for p in ["mpv", "ffmpeg", "yt-dlp"] {
            assert!(!line.contains(p), "{line}");
        }
    }
}

// Foyer's settings

#[test]
fn a_long_time_user_loses_nothing_by_walking_through() {
    let mut walk = Walk::new(demo::done());
    let files = [
        CONFIG,
        ".local/share/lutris-console/nxe/settings.toml",
        ".config/lutris-console/igdb.toml",
        ".local/share/lutris/steamgrid/config.json",
    ];
    let before: Vec<_> = files.iter().map(|f| walk.pc.text(f)).collect();
    for _ in PAGES {
        let fx = walk.w.act(Action::Next);
        assert!(fed(&fx).is_none());
    }
    assert_eq!(walk.w.view().title, "Ready to play");
    walk.w.act(Action::OpenFoyer);
    let after: Vec<_> = files.iter().map(|f| walk.pc.text(f)).collect();
    assert_eq!(before, after);
    let ok = ["setup.json", "setup-done"];
    for (path, _) in walk.pc.written() {
        assert!(ok.iter().any(|n| path.ends_with(n)), "wrote {path:?}");
    }
}

#[test]
fn only_what_was_changed_is_written() {
    let mut walk = Walk::new(demo::done());
    walk.page(PageId::Finish);
    // pressed and pressed back: no change
    walk.w.act(Action::Switch("login".into(), true));
    walk.w.act(Action::Switch("login".into(), false));
    walk.w.act(Action::Switch("focus".into(), false));
    walk.w.act(Action::Pick("away".into(), 1));
    walk.w.act(Action::OpenFoyer);
    let text = walk.config();
    assert!(
        text.starts_with("# mine\noutput = \"DP-2\"   # the television\n"),
        "{text}"
    );
    assert!(text.contains("take_focus = false"), "{text}");
    assert!(text.contains("game_while_away = \"mute\""), "{text}");
    assert!(!text.contains("lutris_path"), "{text}");
    let wrote = walk.pc.written();
    assert!(
        !wrote.iter().any(|(p, _)| p.ends_with("autostart")),
        "{wrote:?}"
    );
}

/// Somebody new has games looked up online, whether the wizard or Foyer itself writes the first file. Who used Foyer before that
/// was so, and never had a file, is not switched over.
#[test]
fn the_first_file_looks_games_up_online_for_somebody_new() {
    let first = |pc: Fake| {
        let mut walk = Walk::new(pc);
        walk.page(PageId::Finish);
        walk.w.act(Action::Switch("focus".into(), false));
        walk.w.act(Action::Back);
        walk.config()
    };
    let text = first(demo::fresh());
    assert!(text.contains("online_details = true"), "{text}");
    for left in ["app.lock", "state.db"] {
        let pc = demo::fresh();
        pc.file(&format!(".local/share/lutris-console/{left}"), "");
        let text = first(pc);
        assert!(text.contains("take_focus = false"), "{text}");
        assert!(!text.contains("online_details"), "{left}: {text}");
    }
}

#[test]
fn looking_at_a_page_writes_no_setting() {
    let mut walk = Walk::new(demo::fresh());
    for page in PAGES {
        walk.page(page);
    }
    walk.w.act(Action::OpenFoyer);
    assert!(walk.pc.text(CONFIG).is_none());
}

#[test]
fn changes_are_saved_however_the_page_is_left() {
    for leave in [Action::Back, Action::Go(PageId::YourPc), Action::OpenFoyer] {
        let mut walk = Walk::new(demo::done());
        walk.page(PageId::Finish);
        walk.w.act(Action::Switch("focus".into(), false));
        walk.w.act(leave.clone());
        assert!(walk.config().contains("take_focus = false"), "{leave:?}");
    }
}

#[test]
fn nothing_is_written_while_foyer_runs() {
    let mut walk = Walk::new(demo::done());
    walk.page(PageId::Finish);
    walk.w.act(Action::Switch("focus".into(), false));
    let before = walk.pc.text(CONFIG);
    // it was started after the last look
    walk.pc.lock(APP_LOCK);
    let fx = walk.w.act(Action::Back);
    assert!(!toasts(&fx).is_empty(), "{fx:?}");
    assert_eq!(
        walk.w.view().id,
        PageId::Finish,
        "said before the page goes"
    );
    walk.w.act(Action::Back);
    assert_eq!(walk.w.view().id, PageId::Extras);
    assert_eq!(walk.pc.text(CONFIG), before);
    let row = walk.row(PageId::Finish, "end.unsaved");
    assert!(row.why.contains("Waiting: Finish"), "{}", row.why);
    // and Foyer is not opened over it
    let fx = walk.w.act(Action::OpenFoyer);
    assert!(!fx.contains(&Effect::Quit), "{fx:?}");
    assert!(toasts(&fx).contains("Foyer is running"), "{fx:?}");
}

#[test]
fn a_file_keeps_its_mode() {
    let pc = demo::done();
    pc.chmod(CONFIG, 0o600);
    let mut walk = Walk::new(pc);
    walk.page(PageId::Finish);
    walk.w.act(Action::Switch("focus".into(), false));
    walk.w.act(Action::Back);
    let written = walk.pc.written();
    let (_, mode) = (written.iter())
        .find(|(p, _)| p.ends_with("lutris-console/config.toml"))
        .expect("saved");
    assert_eq!(*mode, 0o600);
}

#[test]
fn a_settings_file_that_cannot_be_read_is_named_and_left_alone() {
    const PATH: &str = "~/.config/lutris-console/config.toml";
    let pc = demo::done();
    pc.file(CONFIG, BROKEN);
    let mut walk = Walk::new(pc);
    assert!(walk.page(PageId::YourPc).notes.is_empty());
    for page in [PageId::Extras, PageId::Finish] {
        let notes = format!("{:?}", walk.page(page).notes);
        // the line the parser itself names
        assert!(
            notes.contains(PATH) && notes.contains("Line 3"),
            "{page:?}: {notes}"
        );
        assert!(notes.contains("Foyer's own defaults"), "{page:?}: {notes}");
    }
    walk.w.act(Action::Switch("focus".into(), false));
    let fx = walk.w.act(Action::Back);
    assert!(toasts(&fx).contains(PATH), "{fx:?}");
    assert_eq!(walk.pc.text(CONFIG).as_deref(), Some(BROKEN));
    // Foyer waits for an answer, and the words do not come twice
    walk.page(PageId::Finish);
    for _ in 0..2 {
        let fx = walk.w.act(Action::OpenFoyer);
        assert!(!fx.contains(&Effect::Quit), "{fx:?}");
        assert_eq!(fx.len(), 1, "{fx:?}");
    }
    let row = walk.row(PageId::Finish, "end.unsaved");
    assert!(row.why.contains(PATH), "{}", row.why);
    let leave = row.buttons[0].clone();
    assert_eq!(leave.label, "Leave them out");
    walk.w.act(leave.action);
    let fx = walk.w.act(Action::OpenFoyer);
    assert!(fx.contains(&Effect::Quit), "{fx:?}");
    assert_eq!(walk.pc.text(CONFIG).as_deref(), Some(BROKEN));

    // or it is put right: then it is saved
    let pc = demo::done();
    pc.file(CONFIG, BROKEN);
    let mut walk = Walk::new(pc);
    walk.page(PageId::Finish);
    walk.w.act(Action::Switch("focus".into(), false));
    walk.w.act(Action::OpenFoyer);
    walk.pc.file(CONFIG, "online_details = true\n");
    let fx = walk.w.act(Action::OpenFoyer);
    assert!(fx.contains(&Effect::Quit), "{fx:?}");
    assert!(walk.config().contains("take_focus = false"));
}

#[test]
fn the_done_mark_waits_for_something_to_be_done() {
    let mut walk = Walk::new(demo::fresh());
    walk.page(PageId::Finish);
    assert_eq!(walk.pc.text(DONE_MARK), None);
    walk.w.act(Action::Switch("keep".into(), false));
    walk.w.act(Action::OpenFoyer);
    assert!(walk.pc.text(DONE_MARK).is_some());
}

#[test]
fn a_copy_that_is_newer_than_this_file_is_kept() {
    let copy = Path::new("/demo/user").join(KEPT);
    let size = demo::done().text("Downloads/Foyer.AppImage").unwrap().len();
    let kept_when = |answers: &[(String, i32, &str)]| {
        let pc = demo::done();
        // two versions may be of the same size
        pc.file(KEPT, &"x".repeat(size));
        for (asked, code, out) in answers {
            pc.answer(asked, *code, out);
        }
        Facts::gather(&pc).kept
    };
    let plain = format!("{} --version", copy.display());
    let kept = |says: Option<(i32, &str)>| {
        let says = says.map(|(code, out)| (plain.clone(), code, out));
        kept_when(says.as_slice())
    };
    assert!(Facts::gather(&demo::done()).kept, "this very file");
    assert!(!kept(None), "it does not answer");
    assert!(kept(Some((0, "lutris-console 99.10.1\n"))));
    assert!(!kept(Some((1, "lutris-console 99.10.1\n"))));
    let this = env!("CARGO_PKG_VERSION");
    for old in ["0.1.0", "0.1", this, &format!("{this}-rc.1"), "x"] {
        let says = format!("lutris-console {old}\n");
        assert!(!kept(Some((0, &says))), "{old}");
    }
    assert!(kept(Some((0, "lutris-console 99.0.0-rc.1\n"))));
    // where nothing can be mounted
    let cannot = (plain.clone(), 127, "Cannot mount AppImage\n");
    let unpacks = format!("env APPIMAGE_EXTRACT_AND_RUN=1 {plain}");
    let unpacks = (unpacks, 0, "lutris-console 99.10.1\n");
    assert!(!kept_when(std::slice::from_ref(&cannot)));
    assert!(kept_when(&[cannot, unpacks]));
}

/// The normal Lutris of the system is nobody's to touch: nothing here starts it, updates it or writes to its library.
#[test]
fn the_systems_lutris_is_left_alone() {
    let library = ".local/share/lutris/pga.db";
    let pc = ready(demo::half());
    pc.file(library, "library");
    let mut walk = Walk::open(pc);
    let before = walk.pc.text(library);
    let mut lines = walk.press(PageId::YourPc, "");
    walk.page(PageId::Extras);
    walk.w.act(Action::Switch("sync".into(), true));
    walk.w.act(Action::Next);
    walk.w.act(Action::Switch("keep".into(), false));
    walk.w.act(Action::OpenFoyer);
    lines.retain(|l| l.contains("lutris"));
    assert!(
        lines.iter().all(|l| l.starts_with(RUN)),
        "only as one of Foyer's parts: {lines:?}"
    );
    assert_eq!(walk.pc.text(library), before);
    let wrote = walk.pc.written();
    assert!(
        !wrote
            .iter()
            .any(|(p, _)| p.to_string_lossy().contains("share/lutris/"))
    );
    assert!(walk.pc.text(&format!(".local/share/{LUTRIS}")).is_none());
}
