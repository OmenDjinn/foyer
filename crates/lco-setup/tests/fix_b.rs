//! Commands, saving, the last page and the window: one test or more for each fault found there.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use lco_setup::demo::{self, Fake};
use lco_setup::facts::Facts;
use lco_setup::model::*;
use lco_setup::shell;
use lco_setup::wizard::{self, Wizard};
use std::ffi::OsString;
use std::sync::Arc;

const APP_LOCK: &str = ".local/share/lutris-console/app.lock";
const CONFIG: &str = ".config/lutris-console/config.toml";
const BROKEN: &str = "[ui]\ntheme = \"nxe\nscale = = 3\n";

struct Walk {
    pc: Arc<Fake>,
    w: Wizard,
}

impl Walk {
    fn new(pc: Fake) -> Walk {
        let pc = Arc::new(pc);
        let w = Wizard::new(pc.clone());
        let mut walk = Walk { pc, w };
        walk.look();
        walk
    }
    fn look(&mut self) -> Vec<Effect> {
        let facts = Facts::gather(self.pc.as_ref());
        self.w.facts(facts)
    }
    fn page(&mut self, id: PageId) -> PageView {
        self.w.act(Action::Go(id));
        self.w.view()
    }
    fn find(&mut self, page: PageId, id: &str) -> Option<RowView> {
        rows(&self.page(page)).into_iter().find(|r| r.id == id)
    }
    fn row(&mut self, page: PageId, id: &str) -> RowView {
        self.find(page, id)
            .unwrap_or_else(|| panic!("no row {id} on {page:?}"))
    }
    /// Presses "Install all missing" on a page: the line typed, and everything the press asked for.
    fn install(&mut self, page: PageId) -> (String, Vec<Effect>) {
        self.page(page);
        let fx = self.w.act(Action::RunAll);
        let line = fx.iter().find_map(|e| match e {
            Effect::Feed(l) => Some(l.clone()),
            _ => None,
        });
        (line.expect("nothing was typed"), fx)
    }
    /// The line ends with `code`, after the terminal printed `said`.
    fn end(&mut self, line: &str, code: i32, said: &str) {
        self.w.ended(code);
        self.w
            .printed(&format!("Checked your PC\n$ {line}\n{said}\n$"));
        self.look();
    }
}

/// A fresh PC with its System updates done: the rows with packages wait for those.
fn ready_for_packages() -> Fake {
    let pc = demo::fresh();
    pc.up_to_date();
    pc
}

fn items(view: &PageView) -> Vec<Item> {
    fn walk(list: &[Item], out: &mut Vec<Item>) {
        for item in list {
            out.push(item.clone());
            if let Item::Fold(f) = item {
                walk(&f.items, out);
            }
        }
    }
    let mut out = Vec::new();
    for b in &view.blocks {
        walk(&b.items, &mut out);
    }
    out
}

fn rows(view: &PageView) -> Vec<RowView> {
    items(view)
        .into_iter()
        .filter_map(|i| match i {
            Item::Row(r) => Some(r),
            _ => None,
        })
        .collect()
}

fn all_text(view: &PageView) -> String {
    format!("{view:?}")
}

fn under(view: &PageView, heading: &str) -> Vec<String> {
    view.blocks
        .iter()
        .filter(|b| b.heading.as_deref() == Some(heading))
        .flat_map(|b| &b.items)
        .filter_map(|i| match i {
            Item::Row(r) => Some(r.id.clone()),
            _ => None,
        })
        .collect()
}

fn toasts(fx: &[Effect]) -> String {
    fx.iter()
        .filter_map(|e| match e {
            Effect::Toast(t) => Some(t.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn env(pairs: &[(&str, &str)]) -> Vec<(OsString, OsString)> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).into(), (*v).into()))
        .collect()
}

fn shell_env(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = shell::environment(&env(pairs))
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
fn every_line_with_sudo_opens_the_terminal() {
    let mut walk = Walk::new(ready_for_packages());
    let (line, fx) = walk.install(PageId::Lutris);
    assert!(line.contains("sudo"), "{line}");
    assert!(fx.contains(&Effect::FocusTerminal), "{fx:?}");
    assert!(walk.w.terminal().ask);
    for line in ["sudo rm x", "paru -S foyer", "cd /x && sudo make"] {
        assert!(shell::uses_sudo(line), "{line}");
    }
    assert!(!shell::uses_sudo("flatpak install flathub pseudo"));
}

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
        "Press Run",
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
        "page 1",
    ),
];

#[test]
fn what_went_wrong_is_said_in_words_and_stays() {
    for (code, said, head, has) in FAILURES {
        let mut walk = Walk::new(ready_for_packages());
        let (line, _) = walk.install(PageId::Lutris);
        walk.end(&line, code, said);
        let t = walk.w.terminal();
        assert_eq!(t.head, head, "{said}");
        assert!(t.text.contains(has), "{}", t.text);
        assert!(!t.text.contains('\n'), "one line: {}", t.text);
        walk.page(PageId::Steam);
        assert_eq!(walk.w.terminal().head, head, "gone on the next page");
        // until the next command, whoever typed it
        walk.w.ended(0);
        assert_ne!(walk.w.terminal().head, head);
    }
}

#[test]
fn only_this_commands_own_lines_are_read() {
    let mut walk = Walk::new(ready_for_packages());
    let (line, _) = walk.install(PageId::Lutris);
    walk.w.ended(1);
    walk.w.printed(&format!(
        "bash: sudo: command not found\n$ {line}\nerror: something else\n$"
    ));
    walk.look();
    assert_eq!(walk.w.terminal().head, "It did not finish (code 1)");
}

#[test]
fn a_settings_file_that_cannot_be_read_is_named_and_left_alone() {
    let pc = demo::done();
    pc.file(CONFIG, BROKEN);
    let mut walk = Walk::new(pc);
    for page in [
        PageId::Overlay,
        PageId::Steam,
        PageId::Recording,
        PageId::Behave,
        PageId::Finish,
    ] {
        let notes = format!("{:?}", walk.page(page).notes);
        assert!(notes.contains("config.toml"), "{page:?}: {notes}");
        // the line the parser itself names
        assert!(notes.contains("Line 3"), "{page:?}: {notes}");
        if page != PageId::Finish {
            assert!(notes.contains("Foyer's own defaults"), "{page:?}: {notes}");
        }
    }
    assert!(
        walk.page(PageId::Extras)
            .notes
            .iter()
            .all(|n| !n.1.contains("config.toml"))
    );
    walk.page(PageId::Behave);
    walk.w.act(Action::Switch("focus".into(), false));
    let fx = walk.w.act(Action::Next);
    assert!(toasts(&fx).contains("config.toml"), "{fx:?}");
    assert_eq!(walk.pc.text(CONFIG).as_deref(), Some(BROKEN));
    walk.page(PageId::Finish);
    let row = walk.row(PageId::Finish, "end.unsaved");
    assert!(row.why.contains("config.toml") && row.why.contains("How Foyer behaves"));
    assert!(!row.why.contains("Foyer is running"), "{}", row.why);
}

#[test]
fn open_foyer_stays_while_a_choice_is_not_saved() {
    let pc = demo::done();
    pc.file(CONFIG, BROKEN);
    let mut walk = Walk::new(pc);
    walk.page(PageId::Behave);
    walk.w.act(Action::Switch("focus".into(), false));
    walk.page(PageId::Finish);
    for _ in 0..2 {
        let fx = walk.w.act(Action::OpenFoyer);
        assert!(
            !fx.iter()
                .any(|e| matches!(e, Effect::Quit | Effect::Start(_))),
            "{fx:?}"
        );
        assert!(toasts(&fx).contains("config.toml"), "{fx:?}");
    }
    // put right: it is saved and Foyer opens
    walk.pc.file(CONFIG, "online_details = true\n");
    let fx = walk.w.act(Action::OpenFoyer);
    assert!(fx.contains(&Effect::Quit), "{fx:?}");
    assert!(walk.pc.text(CONFIG).unwrap().contains("take_focus = false"));
}

#[test]
fn open_foyer_stays_while_foyer_runs_over_a_choice() {
    let pc = demo::done();
    pc.lock(APP_LOCK);
    let mut walk = Walk::new(pc);
    walk.page(PageId::Behave);
    walk.w.act(Action::Switch("focus".into(), false));
    walk.page(PageId::Finish);
    let fx = walk.w.act(Action::OpenFoyer);
    assert!(!fx.contains(&Effect::Quit), "{fx:?}");
    assert!(toasts(&fx).contains("Foyer is running"), "{fx:?}");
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
    assert!(fx.contains(&Effect::FocusTerminal), "{fx:?}");
    assert_eq!(walk.w.terminal().head, "Foyer closed again at once");
}

#[test]
fn how_to_open_setup_again_is_one_line_to_copy() {
    let mut walk = Walk::new(demo::fresh());
    let view = walk.page(PageId::Finish);
    assert!(all_text(&view).contains("--setup"));
    let row = walk.row(PageId::Finish, "end.again");
    let line = "/demo/user/Downloads/Foyer.AppImage --setup";
    assert_eq!(row.command.as_deref(), Some(line));
    let fx = walk.w.act(Action::Copy("end.again".into()));
    assert_eq!(fx, [Effect::Copy(line.into())]);
    let mut walk = Walk::new(demo::done());
    assert!(walk.find(PageId::Finish, "end.again").is_none());
    assert!(all_text(&walk.page(PageId::Finish)).contains("Foyer Setup in the menu"));
}

#[test]
fn a_missing_art_key_needs_nothing_done() {
    let pc = demo::done();
    pc.delete(".local/share/lutris/steamgrid/config.json");
    let mut walk = Walk::new(pc);
    let view = walk.page(PageId::Finish);
    assert!(!under(&view, "Needs you").contains(&"end.key".to_owned()));
    let row = walk.row(PageId::Finish, "end.key");
    assert_eq!(
        row.why,
        "Games without art from Lutris stay plain without a free SteamGridDB key."
    );
    assert_eq!(view.title, "Ready to play");
}

#[test]
fn an_untried_desktop_is_not_called_ready() {
    let mut pc = demo::done();
    pc.env.insert("XDG_CURRENT_DESKTOP".into(), "GNOME".into());
    let mut walk = Walk::new(pc);
    let view = walk.page(PageId::Finish);
    assert_eq!(view.title, "Foyer is set up");
    assert_eq!(
        view.lead,
        "Foyer was only tried on KDE Plasma 6 with Wayland."
    );
    let first = walk.page(PageId::YourPc).lead;
    assert!(!first.contains("is ready"), "{first}");
    assert!(first.contains("KDE Plasma 6"), "{first}");
}

#[test]
fn a_library_without_games_is_said() {
    let pc = demo::done();
    pc.games_in_lutris(0);
    let mut walk = Walk::new(pc);
    let view = walk.page(PageId::Finish);
    assert_eq!(view.title, "Ready, but no games yet");
    let row = walk.row(PageId::Finish, "end.games");
    assert!(row.why.contains("Reload"), "{}", row.why);
    assert_eq!(row.buttons[0].action, Action::Start("lutris.games".into()));
    let fx = walk.w.act(row.buttons[0].action.clone());
    assert_eq!(fx, [Effect::Start(vec!["lutris".into()])]);
    let first = walk.page(PageId::YourPc).lead;
    assert!(!first.contains("is ready"), "{first}");
    assert!(first.contains("no games yet"), "{first}");
}

#[test]
fn coming_back_from_another_window_looks_once() {
    let mut walk = Walk::new(demo::done());
    assert_eq!(walk.w.returned(), []);
    walk.w.act(Action::Start("lutris.games".into()));
    assert_eq!(walk.w.returned(), [Effect::Look]);
    assert_eq!(walk.w.returned(), []);
    walk.w.act(Action::OpenUrl("https://example.org".into()));
    assert_eq!(walk.w.returned(), [Effect::Look]);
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
fn notes_of_an_earlier_version_are_still_read() {
    let pc = demo::half();
    pc.file(
        ".local/share/lutris-console/setup.json",
        "{\"skipped\":[7],\"updated\":true,\"restart_boot\":\"\"}",
    );
    let mut walk = Walk::new(pc);
    assert!(walk.page(PageId::Recording).skipped.is_some());
    // written in the new way, which an earlier version reads as "nothing skipped"
    walk.w.act(Action::Unskip);
    walk.w.act(Action::Skip);
    let text = walk
        .pc
        .text(".local/share/lutris-console/setup.json")
        .unwrap();
    assert!(
        text.contains("\"recording\"") && !text.contains("\"skipped\""),
        "{text}"
    );
}

#[test]
fn skipped_pages_that_became_one_are_not_skipped_any_more() {
    let pc = demo::normal();
    pc.file(
        ".local/share/lutris-console/setup.json",
        "{\"skipped\":[2,4,8,9,10]}",
    );
    let mut walk = Walk::new(pc);
    assert!(walk.page(PageId::Extensions).skipped.is_none());
    assert!(walk.page(PageId::Lutris).skipped.is_some());
}
