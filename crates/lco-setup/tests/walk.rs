//! The wizard walked through on made-up PCs, without a window.
//!
//! SPDX-License-Identifier: GPL-3.0-only

mod common;

use common::{Walk, by_hand, fed, rows};
use lco_setup::demo::{self, Fake};
use lco_setup::facts::{Facts, KEPT};
use lco_setup::model::*;
use lco_setup::wizard::Wizard;
use std::path::{Path, PathBuf};

/// Runs everything that can be run, page after page, until nothing more can.
fn run_everything(walk: &mut Walk) -> Vec<String> {
    let mut ran: Vec<String> = Vec::new();
    loop {
        let before = ran.len();
        for page in PAGES {
            let ids: Vec<String> = rows(&walk.page(page))
                .iter()
                .map(|r| r.id.clone())
                .collect();
            // every extension is wanted here
            if page == PageId::Extensions {
                for s in common::switches(&walk.w.view()) {
                    walk.w.act(Action::Switch(s.id, true));
                }
            }
            let ids = match page {
                PageId::Extensions => rows(&walk.w.view()).iter().map(|r| r.id.clone()).collect(),
                _ => ids,
            };
            for id in ids {
                let fx = walk.w.act(Action::Run(id));
                let Some(line) = fed(&fx) else { continue };
                let new = !ran.contains(&line);
                // a test this made-up PC cannot do is left as failed
                walk.carry_out(&line, 0);
                if new {
                    ran.push(line);
                }
            }
        }
        assert!(ran.len() < 200, "no end to it: {ran:?}");
        if ran.len() == before {
            return ran;
        }
    }
}

#[test]
fn everything_comes_in_order_and_nothing_waits_for_itself() {
    for (name, pc) in [
        ("fresh", demo::fresh()),
        ("half", demo::half()),
        ("gnome", demo::gnome()),
    ] {
        let mut walk = Walk::new(pc);
        run_everything(&mut walk);
        by_hand(&walk.pc);
        walk.look();
        run_everything(&mut walk);
        for (page, id) in [
            (PageId::YourPc, "pc.updates"),
            (PageId::Lutris, "lutris.ours"),
            (PageId::Lutris, "lutris.umu"),
            (PageId::Lutris, "lutris.uses"),
            (PageId::Steam, "steam.steam"),
            (PageId::Lutris, "lutris.system"),
            (PageId::Lutris, "lutris.open"),
            (PageId::Lutris, "lutris.downloads"),
            (PageId::Lutris, "lutris.pictures"),
            (PageId::Lutris, "pads.inputplumber"),
            (PageId::Recording, "record.ours"),
            (PageId::Extensions, "presentmon"),
            (PageId::Extensions, "scskiller"),
            (PageId::Extensions, "ludusavi"),
            (PageId::Extensions, "spotify"),
            (PageId::Extensions, "steam-addon"),
        ] {
            assert_eq!(walk.row(page, id).state, State::Ready, "{name} {id}");
        }
        for page in PAGES {
            for r in rows(&walk.page(page)) {
                if r.state == State::Waiting {
                    println!("{name} still waits: {} [{}]", r.id, r.word);
                }
            }
        }
    }
}

fn check_line(line: &str) {
    for bad in ["-Sy ", "--noconfirm", "curl"] {
        assert!(!line.contains(bad), "{line}");
    }
    assert!(!line.chars().any(char::is_control), "{line:?}");
    let out = std::process::Command::new("bash")
        .args(["-n", "-c", line])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{line}: {:?}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn rules_on_every_page_of_every_pc() {
    let mut empty = demo::fresh();
    empty.strip_image();
    empty.image = None;
    empty.appimage = None;
    let mut all: Vec<Fake> = demo::NAMES
        .into_iter()
        .map(|n| match n {
            "half" => demo::half(),
            "done" => demo::done(),
            "updated" => demo::updated(),
            "normal" => demo::normal(),
            "gnome" => demo::gnome(),
            "ubuntu" => demo::ubuntu(),
            _ => demo::fresh(),
        })
        .collect();
    all.push(empty);
    for pc in all {
        let mut walk = Walk::new(pc);
        for page in PAGES {
            let view = walk.page(page);
            assert!(!view.title.is_empty());
            for row in rows(&view) {
                assert!(!row.name.is_empty() && !row.why.is_empty(), "{}", row.id);
                assert!(!row.word.is_empty(), "{}", row.id);
                assert!(
                    !row.why.contains('!') && !row.name.contains('!'),
                    "{}",
                    row.id
                );
                if let Some(line) = &row.command {
                    check_line(line);
                }
            }
            for line in fed(&walk.w.act(Action::RunAll)).into_iter() {
                check_line(&line);
                walk.carry_out(&line, 1);
            }
        }
    }
}

#[test]
fn a_build_without_packages_says_so() {
    let pc = demo::fresh();
    pc.strip_image();
    let mut walk = Walk::new(pc);
    for (page, id) in [
        (PageId::Lutris, "pads.inputplumber"),
        (PageId::Recording, "record.ours"),
    ] {
        let row = walk.row(page, id);
        assert_eq!(row.state, State::Unavailable, "{id}");
        assert_eq!(row.word, "Not in this version", "{id}");
        assert!(row.command.is_none());
    }
}

#[test]
fn the_updates_go_first_and_a_failure_of_what_is_needed_stops() {
    let mut walk = Walk::new(demo::fresh());
    let line = walk.all(PageId::YourPc).unwrap();
    assert_eq!(line, "sudo pacman -Syu");
    assert!(walk.w.closing().is_some());
    walk.w.asking(true);
    assert_eq!(walk.w.terminal().status, "Waiting for you");
    walk.w.asking(false);
    let next = fed(&walk.carry_out(&line, 0)).expect("goes on with the driver");
    assert!(next.starts_with("sudo pacman -S --needed "), "{next}");
    assert!(fed(&walk.carry_out(&next, 0)).is_none());

    let repo = walk.all(PageId::Lutris).unwrap();
    assert!(
        repo.starts_with("sudo pacman -S --needed lutris umu-launcher "),
        "{repo}"
    );
    // a transaction is never cut off
    assert!(!walk.w.act(Action::Stop).contains(&Effect::Interrupt));
    walk.w.act(Action::Go(PageId::Lutris));
    assert!(fed(&walk.carry_out(&repo, 1)).is_none());
    let row = walk.row(PageId::Lutris, "lutris.umu");
    assert_eq!(row.word, "Did not work");
    assert!(row.command.is_some(), "it can be tried again");
    assert_eq!(
        walk.page(PageId::Lutris).footer.primary.action,
        Action::RunAll
    );
}

#[test]
fn what_runs_well_but_tests_badly_is_not_ready() {
    let pc = demo::half();
    pc.up_to_date();
    let mut walk = Walk::new(pc);
    walk.page(PageId::Lutris);
    let line = fed(&walk.w.act(Action::Run("lutris.umu".into()))).unwrap();
    // exit code 0, and nothing changed
    walk.w.ended(0);
    walk.look();
    assert_eq!(walk.w.terminal().head, "It ran, and the test still fails");
    let row = walk.row(PageId::Lutris, "lutris.umu");
    assert_eq!(row.word, "Not ready");
    assert_eq!(row.command.as_deref(), Some(line.as_str()));
}

#[test]
fn everything_refused_still_reaches_the_end() {
    let mut walk = Walk::new(demo::fresh());
    for page in PAGES {
        walk.w.act(Action::Go(page));
        if walk.w.view().footer.skip {
            walk.w.act(Action::Skip);
            assert!(walk.w.view().skipped.is_some(), "{page:?}");
        }
        if walk.w.view().skipped.is_some() {
            assert!(fed(&walk.w.act(Action::RunAll)).is_none(), "{page:?}");
        }
        walk.w.ended(130);
        walk.look();
    }
    let finish = walk.page(PageId::Finish);
    assert_eq!(finish.title, "Not ready yet");
    assert!(
        rows(&finish)
            .iter()
            .any(|r| r.id == "end.record" && r.word == "Skipped")
    );
    // remembered for the next start
    let mut again = Wizard::new(walk.pc.clone());
    again.facts(Facts::gather(walk.pc.as_ref()));
    again.act(Action::Go(PageId::Recording));
    assert!(again.view().skipped.is_some());
    again.act(Action::Unskip);
    assert!(again.view().skipped.is_none());
}

#[test]
fn a_long_time_user_loses_nothing_by_walking_through() {
    let mut walk = Walk::new(demo::done());
    let files = [
        ".config/lutris-console/config.toml",
        ".local/share/lutris-console/nxe/settings.toml",
        ".config/lutris-console/igdb.toml",
        ".local/share/lutris/steamgrid/config.json",
    ];
    let before: Vec<_> = files.iter().map(|f| walk.pc.text(f)).collect();
    for _ in PAGES {
        let fx = walk.w.act(Action::Next);
        assert!(fed(&fx).is_none());
    }
    assert_eq!(walk.w.view().id, PageId::Finish);
    assert_eq!(walk.w.view().title, "Ready to play");
    let after: Vec<_> = files.iter().map(|f| walk.pc.text(f)).collect();
    assert_eq!(before, after);
    let ok = ["setup.json", "setup-done"];
    for (path, _) in walk.pc.written() {
        assert!(ok.iter().any(|n| path.ends_with(n)), "wrote {path:?}");
    }
    // the copy the menu starts, not the download
    let fx = walk.w.act(Action::OpenFoyer);
    let start = |file: &str| Effect::Start(vec![format!("/demo/user/{file}"), "--foyer".into()]);
    assert_eq!(fx, [start(KEPT), Effect::Quit]);
    let mut walk = Walk::new(demo::done());
    walk.pc.file(KEPT, "an older one that was kept");
    walk.look();
    let fx = walk.w.act(Action::OpenFoyer);
    assert_eq!(fx, [start("Downloads/Foyer.AppImage"), Effect::Quit]);
}

#[test]
fn only_what_was_changed_is_written() {
    let mut walk = Walk::new(demo::done());
    walk.page(PageId::Behave);
    walk.w.act(Action::Switch("online".into(), false));
    walk.w.act(Action::Next);
    let text = walk.pc.text(".config/lutris-console/config.toml").unwrap();
    assert!(
        text.starts_with("# mine\noutput = \"DP-2\"   # the television\n"),
        "{text}"
    );
    assert!(text.contains("online_details = false"), "{text}");
    assert!(!text.contains("take_focus"), "{text}");
}

#[test]
fn someone_new_starts_with_background_recording_off() {
    let config = |walk: &Walk| {
        let text = walk.pc.text(".config/lutris-console/config.toml");
        text.unwrap_or_default()
    };
    let mut walk = Walk::new(demo::fresh());
    walk.page(PageId::Recording);
    walk.w.act(Action::Next);
    assert!(!config(&walk).contains("share_recording"));
    // and on when it is asked for
    walk.page(PageId::Recording);
    walk.w.act(Action::Switch("record".into(), true));
    walk.w.act(Action::Next);
    assert!(config(&walk).contains("share_recording = true"));
}

/// Theme music from the net is searched for by the name of every game: it waits until somebody asks for it.
#[test]
fn someone_new_starts_without_music_from_the_net() {
    let nxe = |walk: &Walk| {
        let text = walk
            .pc
            .text(".local/share/lutris-console/nxe/settings.toml");
        text.unwrap_or_default()
    };
    let mut walk = Walk::new(demo::fresh());
    walk.page(PageId::Behave);
    walk.w.act(Action::Next);
    assert!(!nxe(&walk).contains("game-themes"), "{}", nxe(&walk));
    walk.page(PageId::Behave);
    walk.w.act(Action::Switch("music".into(), true));
    walk.w.act(Action::Next);
    assert!(
        nxe(&walk).contains("game-themes-online = true"),
        "{}",
        nxe(&walk)
    );
}

#[test]
fn nothing_is_written_while_foyer_runs() {
    let pc = demo::done();
    pc.lock(".local/share/lutris-console/app.lock");
    let mut walk = Walk::new(pc);
    walk.page(PageId::Behave);
    walk.w.act(Action::Switch("online".into(), false));
    let before = walk.pc.text(".config/lutris-console/config.toml");
    let fx = walk.w.act(Action::Next);
    assert!(matches!(fx.first(), Some(Effect::Toast(_))), "{fx:?}");
    assert_eq!(walk.w.view().id, PageId::Behave);
    walk.w.act(Action::Next);
    assert_eq!(walk.w.view().id, PageId::Finish);
    assert_eq!(walk.pc.text(".config/lutris-console/config.toml"), before);
}

#[test]
fn keys_go_into_their_files_and_nowhere_else() {
    const KEY: &str = "Zq9mSecretKey1234567";
    let mut walk = Walk::new(demo::fresh());
    walk.page(PageId::Extras);
    let typed = Action::Typed("sgdb".into(), Secret(format!(" {KEY} ")));
    assert!(!format!("{typed:?}").contains(KEY));
    let mut said = format!("{:?}", walk.w.act(typed));
    for id in ["igdb.id", "igdb.secret"] {
        said += &format!(
            "{:?}",
            walk.w.act(Action::Typed(id.into(), Secret(KEY.into())))
        );
    }
    walk.look();
    for page in PAGES {
        said += &format!("{:?}{:?}", walk.page(page), walk.w.terminal());
    }
    said += &format!("{:?}", Facts::gather(walk.pc.as_ref()));
    assert!(!said.contains(KEY), "the key shows somewhere");
    let written = walk.pc.written();
    for file in ["steamgrid/config.json", "lutris-console/igdb.toml"] {
        let (_, mode) = written.iter().find(|(p, _)| p.ends_with(file)).expect(file);
        assert_eq!(*mode, 0o600);
    }
    // a line that is not a key writes nothing
    let n = written.len();
    walk.w
        .act(Action::Typed("sgdb".into(), Secret("rm -rf ~\n; x".into())));
    assert_eq!(walk.pc.written().len(), n);
}

#[test]
fn an_odd_image_path_never_reaches_the_shell_raw() {
    for (folder, fed_at_all) in [
        ("/tmp/it's a $(touch x) `y`", true),
        ("/tmp/two\nlines", false),
    ] {
        let mut pc = demo::fresh();
        pc.image = Some(PathBuf::from(folder));
        // "Keep Foyer" names the file, which may sit in an odd folder too
        pc.appimage = Some(PathBuf::from(format!("{folder}/Foyer.AppImage")));
        let mut walk = Walk::new(pc);
        for (page, id) in [
            (PageId::Lutris, "lutris.downloads"),
            (PageId::Finish, "end.keep"),
        ] {
            walk.page(page);
            let line = fed(&walk.w.act(Action::Run(id.into())));
            assert_eq!(line.is_some(), fed_at_all, "{folder:?} {id}");
            if let Some(line) = line {
                check_line(&line);
                // the shell reads the path back as one word, running nothing inside it
                let out = std::process::Command::new("bash")
                    .args(["-c", &format!("set -- {line}; printf %s \"$1\"")])
                    .current_dir("/")
                    .output()
                    .unwrap();
                assert!(
                    String::from_utf8_lossy(&out.stdout).starts_with(folder),
                    "{line}"
                );
                walk.carry_out(&line, 0);
            }
        }
    }
}

#[test]
fn controller_tests_say_what_was_heard() {
    let mut walk = Walk::new(demo::half());
    walk.page(PageId::Controllers);
    let fx = walk.w.act(Action::PadTest {
        home: false,
        on: true,
    });
    assert_eq!(fx, [Effect::Listen(true)]);
    walk.w.pad("Test Pad", false);
    assert!(format!("{:?}", walk.w.view()).contains("Heard: Test Pad."));
    // leaving the page ends it
    assert!(walk.w.act(Action::Next).contains(&Effect::Listen(false)));
}

/// The copy in ~/Applications updates itself, and then the old download is started again.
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
