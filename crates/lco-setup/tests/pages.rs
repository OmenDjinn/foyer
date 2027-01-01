//! The three pages on made-up PCs: what stands on them, and what their button does.
//!
//! SPDX-License-Identifier: GPL-3.0-only

mod common;

use common::*;
use lco_parts::check::Word;
use lco_parts::parts::*;
use lco_setup::demo::{self, Fake};
use lco_setup::facts::KEPT;
use lco_setup::model::*;
use std::path::{Path, PathBuf};

const FIX: &str = "systemctl --user enable --now steaminput-shim.timer";

fn done(walk: &Walk, page: PageId) -> bool {
    let spine = walk.w.spine();
    spine.iter().find(|e| e.page == page).unwrap().done
}

fn headings(view: &PageView) -> Vec<&str> {
    let all = view.blocks.iter();
    all.filter_map(|b| b.heading.as_deref()).collect()
}

/// Every line on every page with every switch on.
fn check_line(line: &str) {
    for bad in ["-Sy ", "rm -rf"] {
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

fn every_pc() -> Vec<(&'static str, Fake)> {
    let mut empty = demo::fresh();
    empty.strip_image();
    empty.image = None;
    empty.appimage = None;
    vec![
        ("fresh", demo::fresh()),
        ("half", demo::half()),
        ("done", demo::done()),
        ("normal", demo::normal()),
        ("gnome", demo::gnome()),
        ("ubuntu", demo::ubuntu()),
        ("from a package", empty),
    ]
}

#[test]
fn rules_on_every_page_of_every_pc() {
    for (name, pc) in every_pc() {
        let mut walk = Walk::open(pc);
        for page in PAGES {
            for s in switches(&walk.page(page)) {
                assert!(!s.name.is_empty() && !s.why.is_empty(), "{name}: {}", s.id);
                walk.w.act(Action::Switch(s.id, true));
            }
            let view = walk.w.view();
            assert!(!view.title.is_empty());
            for row in rows(&view) {
                let id = format!("{name}: {}", row.id);
                assert!(!row.name.is_empty() && !row.why.is_empty(), "{id}");
                assert!(!row.word.is_empty(), "{id}");
                assert!(!row.why.contains('!') && !row.name.contains('!'), "{id}");
                if let Some(line) = &row.command {
                    check_line(line);
                }
            }
            if let Some(line) = fed(&walk.w.act(Action::RunAll)) {
                check_line(&line);
                walk.carry_out(&line, 1);
            }
        }
    }
}

#[test]
fn there_are_three_pages_and_no_word_of_what_left_them() {
    let names: Vec<&str> = PAGES.iter().map(|p| p.name()).collect();
    assert_eq!(names, ["Your PC", "Extras", "Finish"]);
    for (name, pc) in every_pc() {
        let mut walk = Walk::open(pc);
        for page in PAGES {
            let text = format!("{:?}", walk.page(page));
            for gone in ["IGDB", "SteamGridDB", "client_id", "Look up", "test clip"] {
                assert!(!text.contains(gone), "{name}, {page:?}: {gone}");
            }
        }
    }
}

// "Your PC"

#[test]
fn the_first_page_of_somebody_new() {
    let mut walk = Walk::new(demo::fresh());
    let view = walk.page(PageId::YourPc);
    assert_eq!(view.kicker, "Page 1 of 3");
    let (head, names) = card(&view);
    assert_eq!(head, "Already in this file");
    assert_eq!(
        names,
        [
            "Recorder",
            "Downloader",
            "Lutris",
            "Game pictures",
            "Controllers",
            "Steam Input fix",
            "mpv",
            "yt-dlp",
            "Game details",
            "Three themes"
        ]
    );
    assert_eq!(
        headings(&view),
        ["What your system still needs", "Your choice"]
    );
    assert_eq!(
        ids(&view),
        ["pc.updates", "pc.programs", "pc.brave", "pc.steam"]
    );
    // the browser is no question: Foyer's page opens in it
    assert!(switches(&view).iter().all(|s| s.id == "controllers"));
    assert_eq!(view.footer.primary.label, "Get this PC ready");
    assert!(!view.footer.back);
    assert!(view.lead.contains("your password once"), "{}", view.lead);
    // no command on the page until somebody wants to see them
    assert!(rows(&view).iter().all(|r| r.command.is_none()));
    assert!(!walk.w.terminal().shown);
    let show = view.footer.commands.expect("the link");
    assert_eq!(show.label, "Show the commands");
    walk.w.act(show.action);
    let view = walk.w.view();
    assert!(walk.w.terminal().shown);
    assert!(rows(&view).iter().all(|r| r.command.is_some()), "{view:?}");
    assert_eq!(view.footer.commands.unwrap().label, "Hide the commands");
}

#[test]
fn one_press_gets_a_new_pc_ready() {
    let mut walk = Walk::new(demo::fresh());
    let lines = walk.press(PageId::YourPc, "");
    assert_eq!(
        lines,
        [
            "sudo pacman -Syu --noconfirm".to_owned(),
            "sudo pacman -S --needed --noconfirm bubblewrap brave-origin-bin".into(),
            format!(
                "{RUN} recorder downloads lutris pictures steaminput mpv yt-dlp controllers && {FIX}"
            ),
        ]
    );
    let view = walk.w.view();
    assert_eq!(ids(&view), ["pc.steam"], "only the user's own choice");
    assert!(switches(&view).is_empty(), "the service is in");
    assert_eq!(view.footer.primary.label, "Continue");
    assert!(view.footer.primary_enabled && view.footer.other.is_none());
    assert_eq!(view.lead, "Everything Foyer needs is here.");
    assert!(done(&walk, PageId::YourPc));
    walk.w.act(Action::Next);
    walk.w.act(Action::Next);
    assert_eq!(walk.w.view().title, "Ready to play");
}

#[test]
fn a_pc_that_lacks_nothing_says_so() {
    let mut walk = Walk::new(demo::done());
    let view = walk.page(PageId::YourPc);
    assert!(rows(&view).is_empty(), "{view:?}");
    assert_eq!(view.footer.primary.label, "Continue");
    assert!(view.footer.commands.is_none());
    assert!(done(&walk, PageId::YourPc));
}

#[test]
fn without_the_controller_service_nothing_asks_for_it() {
    let mut walk = Walk::new(ready(demo::fresh()));
    walk.page(PageId::YourPc);
    walk.w.act(Action::Switch("controllers".into(), false));
    let lines = walk.press(PageId::YourPc, "");
    assert!(
        !lines.iter().any(|l| l.contains("controllers")),
        "{lines:#?}"
    );
    let view = walk.w.view();
    assert_eq!(view.footer.primary.label, "Continue");
    // it can be had later, and it is no setting of Foyer
    assert!(!switches(&view)[0].on);
    assert!(walk.pc.text(CONFIG).is_none());
}

#[test]
fn another_remapper_or_the_systems_own_service_is_left_alone_unless_asked() {
    let pc = ready(demo::fresh());
    pc.package(&["antimicrox 3.0-1"]);
    let mut walk = Walk::new(pc);
    let s = switches(&walk.page(PageId::YourPc)).remove(0);
    assert!(!s.on && s.why.contains("antimicrox"), "{s:?}");
    let lines = walk.press(PageId::YourPc, "");
    assert!(!lines.iter().any(|l| l.contains("controllers")));

    let mut walk = Walk::new(demo::normal());
    let s = switches(&walk.page(PageId::YourPc)).remove(0);
    assert!(!s.on && s.why.contains("normal InputPlumber"), "{s:?}");
    walk.w.act(Action::Switch("controllers".into(), true));
    let line = walk.all(PageId::YourPc).unwrap();
    assert!(line.contains("controllers"), "{line}");
}

#[test]
fn the_normal_lutris_of_the_system_is_not_ours() {
    let mut walk = Walk::new(demo::normal());
    let line = walk.all(PageId::YourPc).unwrap();
    assert!(line.starts_with(&format!("{RUN} lutris")), "{line}");
}

#[test]
fn a_part_that_is_broken_or_damaged_has_a_row_of_its_own() {
    let pc = demo::done();
    pc.part(DOWNLOADS, "3.1.5-1", Word::Damaged("aria2c is gone".into()));
    let mut walk = Walk::open(pc);
    let row = walk.row(PageId::YourPc, DOWNLOADS);
    assert_eq!((row.state, row.word.as_str()), (State::Missing, "Damaged"));
    assert_eq!(row.command, Some(format!("{RUN} downloads")));
    assert!(walk.find(PageId::YourPc, "pc.parts").is_none());
    assert_eq!(walk.page(PageId::Finish).title, "Not ready yet");
    walk.press(PageId::YourPc, "");
    assert_eq!(walk.page(PageId::Finish).title, "Ready to play");
}

#[test]
fn one_that_cannot_run_here_says_why() {
    let pc = ready(demo::fresh());
    pc.unfit(RECORDER, "glibc 2.43");
    let mut walk = Walk::new(pc);
    let row = walk.row(PageId::YourPc, RECORDER);
    assert_eq!(row.word, "Does not run here");
    assert!(row.why.contains("glibc 2.43"), "{}", row.why);
    assert!(row.command.is_none() && row.buttons.is_empty(), "{row:?}");
}

#[test]
fn a_recorder_that_may_not_read_the_screen_wants_its_right_once() {
    let pc = demo::done();
    pc.delete(demo::HELPERS[0]);
    let mut walk = Walk::open(pc);
    let row = walk.row(PageId::YourPc, RECORDER);
    assert_eq!(row.word, "Needs a right");
    assert_eq!(row.command, Some(format!("{RUN} recorder")));
    // Foyer works without it
    assert_eq!(walk.page(PageId::Finish).title, "Ready to play");
    walk.press(PageId::YourPc, "");
    assert!(walk.find(PageId::YourPc, RECORDER).is_none());
}

/// The Steam Input fix comes switched on for somebody new. Who knows Foyer has chosen.
#[test]
fn the_steam_input_fix_is_switched_on_for_somebody_new_only() {
    let new = |pc: Fake| {
        let lines = Walk::new(ready(pc)).press(PageId::YourPc, "");
        lines.iter().any(|l| l.contains(FIX))
    };
    assert!(new(demo::fresh()));
    let pc = demo::fresh();
    pc.file(".local/share/lutris-console/state.db", "");
    assert!(!new(pc));
    let pc = demo::fresh();
    pc.answer(TIMER, 0, "");
    assert!(!new(pc), "it is on already");
    // here but off, and Foyer never ran: only the switch is left
    let pc = demo::done();
    pc.delete(".local/share/lutris-console");
    pc.file(CONFIG, "online_details = true\n");
    pc.answer(TIMER, 1, "");
    assert_eq!(Walk::new(pc).press(PageId::YourPc, ""), [FIX]);
}

#[test]
fn steam_is_the_users_choice_and_never_part_of_the_button() {
    let mut walk = Walk::open(ready(demo::fresh()));
    let row = walk.row(PageId::YourPc, "pc.steam");
    assert_eq!(row.state, State::Optional);
    let lines = walk.press(PageId::YourPc, "");
    assert!(
        !lines
            .iter()
            .any(|l| l.contains("steam ") || l.ends_with("steam"))
    );
    assert_eq!(walk.page(PageId::Finish).title, "Ready to play");
    let line = walk.run(PageId::YourPc, "pc.steam").unwrap();
    assert_eq!(line, "sudo pacman -S --needed --noconfirm steam");
    walk.carry_out(&line, 0);
    // here, and nobody signed in yet
    let row = walk.row(PageId::YourPc, "pc.steam");
    assert_eq!(row.word, "Not signed in");
    let open = row.buttons[0].action.clone();
    assert_eq!(walk.w.act(open), [Effect::Start(vec!["steam".into()])]);
    assert_eq!(walk.w.returned(), [Effect::Look]);
    by_hand(&walk.pc);
    walk.look();
    assert!(walk.find(PageId::YourPc, "pc.steam").is_none());
}

#[test]
fn a_foyer_from_a_package_asks_its_own_program() {
    let mut pc = ready(demo::half());
    pc.image = None;
    pc.appimage = None;
    let mut walk = Walk::open(pc);
    assert_eq!(card(&walk.page(PageId::YourPc)).0, "Already here");
    let row = walk.row(PageId::YourPc, "pc.parts");
    let line = row.command.unwrap();
    assert!(
        line.starts_with("lutris-console --components install "),
        "{line}"
    );
    assert!(!row.no_copy);
    // out of the image the line is gone with the window: nothing to copy
    let row = Walk::open(ready(demo::half())).row(PageId::YourPc, "pc.parts");
    assert!(row.no_copy && row.why.contains("in this file"), "{row:?}");
}

#[test]
fn what_is_not_in_the_file_is_said_to_be_fetched() {
    let pc = ready(demo::fresh());
    pc.strip_image();
    let row = Walk::new(pc).row(PageId::YourPc, "pc.parts");
    assert!(row.why.starts_with("Foyer fetches them"), "{}", row.why);
}

// "Extras"

fn want(walk: &mut Walk, ids: &[&str]) -> PageView {
    walk.page(PageId::Extras);
    for id in ids {
        walk.w.act(Action::Switch(format!("ext.{id}"), true));
    }
    walk.w.view()
}

#[test]
fn every_extension_is_offered_and_none_is_asked_for() {
    let mut walk = Walk::new(ready(demo::half()));
    let view = walk.page(PageId::Extras);
    assert_eq!(view.kicker, "Page 2 of 3, optional");
    let all = switches(&view);
    let names: Vec<&str> = all.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names.len(), 6, "{names:?}");
    assert_eq!(names[0], "Bring the games of your Lutris");
    assert!(all.iter().all(|s| !s.on), "{all:?}");
    assert!(rows(&view).is_empty());
    assert_eq!(view.footer.primary.label, "Continue");
    walk.w.act(Action::Next);
    assert!(done(&walk, PageId::Extras));
    let end = format!("{:?}", walk.page(PageId::Finish));
    assert!(!end.contains("PresentMon"), "{end}");
}

#[test]
fn the_wanted_ones_come_in_one_go_and_the_page_goes_on_by_itself() {
    let mut walk = Walk::new(ready(demo::half()));
    let view = want(&mut walk, &[PRESENTMON, LUDUSAVI]);
    assert_eq!(view.footer.primary.label, "Add and continue");
    let lines = walk.press(PageId::Extras, "");
    assert_eq!(
        lines,
        [
            "sudo pacman -S --needed --noconfirm rclone".to_string(),
            format!("{RUN} presentmon ludusavi")
        ]
    );
    assert_eq!(walk.w.view().id, PageId::Finish);
    assert!(done(&walk, PageId::Extras));
    let view = walk.page(PageId::Extras);
    assert_eq!(switches(&view).len(), 4);
    let row = walk.row(PageId::Extras, LUDUSAVI);
    assert_eq!(row.state, State::Ready);
    // where it is switched on, which is the next thing to do
    assert!(row.why.contains("Tools, Save backups"), "{}", row.why);
}

#[test]
fn one_that_did_not_come_keeps_the_page_and_can_be_left() {
    let mut walk = Walk::new(ready(demo::half()));
    want(&mut walk, &[SCSKILLER]);
    walk.press(PageId::Extras, "--components");
    let view = walk.w.view();
    assert_eq!(view.id, PageId::Extras);
    // what it said is worth a look
    assert!(walk.w.terminal().shown);
    let row = walk.row(PageId::Extras, SCSKILLER);
    assert_eq!(row.word, "Did not work");
    assert_eq!(row.buttons[0].label, "Try again");
    assert_eq!(walk.w.view().footer.primary.label, "Continue");
    walk.w.act(Action::Next);
    assert_eq!(walk.w.view().id, PageId::Finish);
}

#[test]
fn what_an_extension_needs_of_the_system_comes_before_it() {
    let mut walk = Walk::new(ready(demo::fresh()));
    want(&mut walk, &[SCSKILLER, SPOTIFY]);
    let lines = walk.press(PageId::Extras, "");
    assert_eq!(
        lines,
        [
            "sudo pacman -S --needed --noconfirm fuse3 spotify-launcher".to_string(),
            format!("{RUN} scskiller spotify"),
        ]
    );
    // on a system that is behind, its updates come first here too, and they are named
    let mut walk = Walk::new(demo::fresh());
    let view = want(&mut walk, &[SCSKILLER]);
    assert_eq!(headings(&view), ["Comes first", "Extensions"]);
    assert_eq!(
        walk.all(PageId::Extras).as_deref(),
        Some("sudo pacman -Syu --noconfirm")
    );
    // one that needs nothing of the system does not wait for them
    let mut walk = Walk::new(demo::half());
    let view = want(&mut walk, &[PRESENTMON]);
    assert!(!headings(&view).contains(&"Comes first"), "{view:?}");
    assert_eq!(
        walk.press(PageId::Extras, ""),
        [format!("{RUN} presentmon")]
    );
}

#[test]
fn the_steam_add_on_waits_for_millennium_and_restarts_steam() {
    // no Steam: there is nothing it could be added to
    let view = Walk::new(ready(demo::fresh())).page(PageId::Extras);
    assert!(switches(&view).iter().all(|s| !s.id.contains(STEAM_ADDON)));

    let mut walk = Walk::open(ready(demo::half()));
    let view = want(&mut walk, &[STEAM_ADDON]);
    assert!(
        view.notes[0].1.contains("global_launch_options"),
        "{:?}",
        view.notes
    );
    let lines = walk.press(PageId::Extras, "");
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].ends_with(" millennium"), "{lines:?}");
    // it is not done, so the page stays
    assert_eq!(walk.w.view().id, PageId::Extras);
    // Millennium writes its settings when Steam starts with it
    let row = walk.row(PageId::Extras, "ext.start");
    assert_eq!(row.buttons[0].label, "Open Steam");
    walk.pc.file(".config/millennium/config.json", "{}");
    walk.look();
    let line = walk.all(PageId::Extras).unwrap();
    assert_eq!(line, format!("{RUN} steam-addon --restart-steam"));
    assert!(walk.w.closing().unwrap().contains("half done"));
    walk.carry_out(&line, 0);
    let row = walk.row(PageId::Extras, STEAM_ADDON);
    assert_eq!(row.state, State::Ready);
}

#[test]
fn the_steam_add_on_never_takes_a_game_or_a_download_with_it() {
    let pc = ready(demo::done());
    pc.part(STEAM_ADDON, "0.3.0-1", Word::Later("Steam runs".into()));
    let mut walk = Walk::open(pc);
    // it is here, and Steam has not read it yet
    let row = walk.row(PageId::Extras, STEAM_ADDON);
    assert!(row.command.unwrap().ends_with("--restart-steam"));
    // the game starts after the last look
    let game = "/proc/42/cmdline";
    walk.pc.file(game, "reaper\0SteamLaunch\0AppId=1\0");
    walk.page(PageId::Extras);
    let fx = walk.w.act(Action::Run(STEAM_ADDON.into()));
    assert!(fed(&fx).is_none(), "{fx:?}");
    assert!(toasts(&fx).contains("A game is running"), "{fx:?}");
    walk.look();
    let row = walk.row(PageId::Extras, STEAM_ADDON);
    assert_eq!(row.word, "A game is running");
    walk.pc.delete(game);
    walk.pc.file("/proc/43/cmdline", "/usr/bin/steam\0");
    walk.pc.file(
        ".local/share/Steam/steamapps/appmanifest_1.acf",
        "\"StateFlags\"  \"1048576\"\n",
    );
    walk.look();
    let row = walk.row(PageId::Extras, STEAM_ADDON);
    assert_eq!(row.word, "Steam is downloading");
}

#[test]
fn a_steam_in_another_language_gets_no_add_on() {
    let pc = ready(demo::half());
    pc.file(".steam/registry.vdf", "\"language\"  \"german\"\n");
    let mut walk = Walk::new(pc);
    let row = walk.row(PageId::Extras, STEAM_ADDON);
    assert_eq!(row.word, "English Steam only");
}

#[test]
fn another_program_of_the_same_name_is_told_apart() {
    let pc = ready(demo::half());
    pc.part(PRESENTMON, "2.0", Word::Other);
    pc.part(LUDUSAVI, "0.33.0", Word::Own);
    pc.unfit(SCSKILLER, "fuse 3");
    let mut walk = Walk::new(pc);
    let row = walk.row(PageId::Extras, PRESENTMON);
    assert_eq!(row.word, "A different one is here");
    let row = walk.row(PageId::Extras, LUDUSAVI);
    assert_eq!(row.state, State::Ready);
    let row = walk.row(PageId::Extras, SCSKILLER);
    assert!(row.why.contains("fuse 3"), "{}", row.why);
}

#[test]
fn the_games_of_the_systems_lutris_are_brought_when_asked() {
    // nothing to bring: no question
    let view = Walk::new(demo::fresh()).page(PageId::Extras);
    assert!(switches(&view).iter().all(|s| s.id != "sync"));
    let mut walk = Walk::new(ready(demo::half()));
    let s = switches(&walk.page(PageId::Extras)).remove(0);
    assert!(s.id == "sync" && s.why.starts_with("3 games are"), "{s:?}");
    walk.w.act(Action::Switch("sync".into(), true));
    walk.w.act(Action::Next);
    assert!(walk.config().contains("lutris_sync = true"));
}

// "Finish"

#[test]
fn the_last_page_names_what_is_missing_and_leads_there() {
    let mut walk = Walk::new(demo::fresh());
    let view = walk.page(PageId::Finish);
    assert_eq!(view.title, "Not ready yet");
    let row = walk.row(PageId::Finish, "end.missing");
    for name in ["Foyer's own parts", "Brave Origin"] {
        assert!(row.why.contains(name), "{}", row.why);
    }
    walk.w.act(row.buttons[0].action.clone());
    assert_eq!(walk.w.view().id, PageId::YourPc);
}

#[test]
fn foyer_keeps_its_file_first_and_opens_from_there() {
    let mut walk = Walk::new(demo::fresh());
    walk.page(PageId::Finish);
    let fx = walk.w.act(Action::OpenFoyer);
    let line = fed(&fx).expect("the file is copied first");
    assert_eq!(line, "/demo/user/Downloads/Foyer.AppImage --install");
    assert!(!fx.contains(&Effect::Quit));
    assert!(!walk.w.view().footer.primary_enabled, "one moment");
    let fx = walk.carry_out(&line, 0);
    let start = |file: &str| Effect::Start(vec![format!("/demo/user/{file}"), "--foyer".into()]);
    assert_eq!(fx[fx.len() - 2..], [start(KEPT), Effect::Quit]);

    // it did not work: said, and the next press opens the file where it is
    let mut walk = Walk::new(demo::fresh());
    walk.page(PageId::Finish);
    let line = fed(&walk.w.act(Action::OpenFoyer)).unwrap();
    let fx = walk.carry_out(&line, 1);
    assert!(!fx.contains(&Effect::Quit), "{fx:?}");
    assert!(walk.w.terminal().shown);
    let fx = walk.w.act(Action::OpenFoyer);
    assert_eq!(fx, [start("Downloads/Foyer.AppImage"), Effect::Quit]);

    // not wanted
    let mut walk = Walk::new(demo::fresh());
    walk.page(PageId::Finish);
    walk.w.act(Action::Switch("keep".into(), false));
    let fx = walk.w.act(Action::OpenFoyer);
    assert_eq!(fx, [start("Downloads/Foyer.AppImage"), Effect::Quit]);
}

#[test]
fn the_copy_the_menu_starts_is_opened_unless_this_file_is_another() {
    let start = |file: &str| Effect::Start(vec![format!("/demo/user/{file}"), "--foyer".into()]);
    let mut walk = Walk::new(demo::done());
    let view = walk.page(PageId::Finish);
    assert!(view.footer.note.contains(KEPT), "{}", view.footer.note);
    assert_eq!(walk.w.act(Action::OpenFoyer), [start(KEPT), Effect::Quit]);
    // an older one was kept: this one takes its place, as the switch says
    let mut walk = Walk::new(demo::done());
    walk.pc.file(KEPT, "an older one that was kept");
    walk.look();
    walk.page(PageId::Finish);
    assert!(
        fed(&walk.w.act(Action::OpenFoyer))
            .unwrap()
            .ends_with("--install")
    );
}

#[test]
fn an_untried_desktop_is_not_called_ready() {
    let mut pc = demo::done();
    pc.env.insert("XDG_CURRENT_DESKTOP".into(), "GNOME".into());
    let mut walk = Walk::new(pc);
    let view = walk.page(PageId::Finish);
    assert_eq!(view.title, "Foyer is set up");
    let row = walk.row(PageId::YourPc, "pc.desktop");
    assert_eq!(row.word, "Not tested");
}

#[test]
fn an_odd_path_never_reaches_the_shell_raw() {
    for (folder, fed_at_all) in [
        ("/tmp/it's a $(touch x) `y`", true),
        ("/tmp/two\nlines", false),
    ] {
        let mut pc = ready(demo::fresh());
        pc.image = Some(PathBuf::from(folder));
        pc.appimage = Some(PathBuf::from(format!("{folder}/Foyer.AppImage")));
        let mut walk = Walk::new(pc);
        let parts = walk.run(PageId::YourPc, "pc.parts");
        if let Some(line) = &parts {
            walk.carry_out(line, 0);
        }
        walk.page(PageId::Finish);
        let keep = fed(&walk.w.act(Action::OpenFoyer));
        for line in [parts, keep] {
            assert_eq!(line.is_some(), fed_at_all, "{folder:?}");
            let Some(line) = line else { continue };
            check_line(&line);
            // the shell reads the path back as one word, running nothing inside it
            let words = line.split(" && ").next().unwrap();
            let out = std::process::Command::new("bash")
                .args(["-c", &format!("set -- {words}; printf %s \"$1\"")])
                .current_dir("/")
                .output()
                .unwrap();
            assert!(
                String::from_utf8_lossy(&out.stdout).starts_with(folder),
                "{line}"
            );
        }
    }
}

/// The add-on's three files name one version.
#[test]
fn the_addon_names_one_version_everywhere() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../steam-plugin/lutris-console");
    let read = |f: &str| std::fs::read_to_string(dir.join(f)).unwrap();
    let json: serde_json::Value = serde_json::from_str(&read("plugin.json")).unwrap();
    let version = json["version"].as_str().unwrap();
    for (file, line) in [
        (
            ".millennium/Dist/index.js",
            format!("const LCO_VERSION = {version:?};"),
        ),
        ("backend/main.lua", format!("local VERSION = {version:?}")),
        ("README.md", format!("{{\"plugin\":{version:?},")),
    ] {
        assert!(read(file).contains(&line), "{file} does not say {version}");
    }
}
