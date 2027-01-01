//! The pages that install Foyer's own parts: "Lutris", with one button for all of it, and "Extensions". On made-up PCs.
//!
//! SPDX-License-Identifier: GPL-3.0-only

mod common;

use common::{Walk, fed, rows, switches};
use lco_parts::check::Word;
use lco_parts::parts::*;
use lco_setup::demo::{self, Fake};
use lco_setup::model::*;
use std::path::Path;

const RUN: &str = "/tmp/.mount_Foyer/AppRun --components install";
const IP: &str = "pads.inputplumber";

/// Its System updates are done.
fn ready(pc: Fake) -> Fake {
    pc.up_to_date();
    pc
}

fn mark(walk: &Walk, page: PageId) -> Mark {
    let spine = walk.w.spine();
    spine.iter().find(|e| e.page == page).unwrap().mark
}

/// One press on the green button, and everything it leads to. `fails`: a line with this in it ends with an error.
fn all(walk: &mut Walk, page: PageId, fails: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut next = walk.all(page);
    while let Some(line) = next {
        let code = i32::from(!fails.is_empty() && line.contains(fails));
        next = fed(&walk.carry_out(&line, code));
        lines.push(line);
        assert!(lines.len() < 20, "{lines:?}");
    }
    lines
}

#[test]
fn one_press_brings_lutris_the_parts_and_the_controllers() {
    let mut walk = Walk::new(ready(demo::fresh()));
    let lines = all(&mut walk, PageId::Lutris, "");
    assert_eq!(lines.len(), 5, "{lines:#?}");
    assert!(
        lines[0].starts_with("sudo pacman -S --needed lutris umu-launcher "),
        "{}",
        lines[0]
    );
    assert_eq!(
        lines[1],
        "sudo pacman -U ~/.cache/foyer-setup/foyer-inputplumber-0.85.0-5-x86_64.pkg.tar.zst"
    );
    // copied out of the image before the line was typed
    let copy = ".cache/foyer-setup/foyer-inputplumber-0.85.0-5-x86_64.pkg.tar.zst";
    assert!(walk.pc.text(copy).is_some());
    // no password for these
    assert_eq!(lines[2], format!("{RUN} lutris downloads pictures"));
    // the copy that Foyer uses, wherever it lies
    assert!(
        lines[3].ends_with("/components/lutris/current/tree/bin/lutris --list-games"),
        "{}",
        lines[3]
    );
    assert_eq!(lines[4], "sudo systemctl enable --now inputplumber");
    let view = walk.page(PageId::Lutris);
    assert_eq!(view.footer.primary.label, "Continue");
    assert!(view.footer.primary_enabled && !view.footer.skip);
    assert_eq!(mark(&walk, PageId::Lutris), Mark::Done);
}

#[test]
fn what_foyer_can_do_without_does_not_hold_up_the_rest() {
    let mut walk = Walk::new(ready(demo::fresh()));
    let lines = all(&mut walk, PageId::Lutris, "pacman -U");
    assert!(
        lines.last().unwrap().ends_with(" --list-games"),
        "{lines:#?}"
    );
    // it is said at the end, not lost under the ones that went well
    let t = walk.w.terminal();
    assert!(t.head.starts_with("It did not finish"), "{t:?}");
    assert_eq!(walk.row(PageId::Lutris, IP).word, "Did not work");
    // and the way on is open; the row can be tried again
    let view = walk.page(PageId::Lutris);
    assert_eq!(view.footer.primary.label, "Continue");
    assert!(view.footer.primary_enabled);
    assert!(walk.run(PageId::Lutris, IP).is_some());
}

#[test]
fn ctrl_c_ends_all_of_it() {
    let mut walk = Walk::new(ready(demo::fresh()));
    let line = walk.all(PageId::Lutris).unwrap();
    assert!(fed(&walk.carry_out(&line, 130)).is_none());
}

#[test]
fn without_controller_support_no_service_is_touched() {
    let mut walk = Walk::new(ready(demo::fresh()));
    walk.page(PageId::Lutris);
    walk.w.act(Action::Switch("ip".into(), false));
    let lines = all(&mut walk, PageId::Lutris, "");
    assert!(
        !lines.iter().any(|l| l.contains("inputplumber")),
        "{lines:#?}"
    );
    assert_eq!(walk.page(PageId::Lutris).footer.primary.label, "Continue");
    // nothing of it is a setting of Foyer
    assert!(walk.pc.text(".config/lutris-console/config.toml").is_none());
}

#[test]
fn a_game_or_another_remapper_leaves_the_service_out_and_says_why() {
    let pc = ready(demo::fresh());
    pc.package(&["antimicrox 3.0-1"]);
    let mut walk = Walk::new(pc);
    let row = walk.row(PageId::Lutris, IP);
    assert_eq!(row.word, "Waiting for the other remapper");
    assert!(row.why.contains("antimicrox"), "{}", row.why);
    let lines = all(&mut walk, PageId::Lutris, "");
    assert!(!lines.iter().any(|l| l.contains("inputplumber")));

    let pc = ready(demo::half());
    pc.file("/proc/42/cmdline", "reaper\0SteamLaunch\0AppId=1\0");
    let row = Walk::new(pc).row(PageId::Lutris, IP);
    assert_eq!(row.word, "A game is running");
}

#[test]
fn where_only_what_is_recommended_is_left_it_can_be_skipped() {
    let mut walk = Walk::new(demo::normal());
    let view = walk.page(PageId::Lutris);
    assert_eq!(view.footer.primary.label, "Install all missing");
    assert!(view.footer.skip);
    walk.w.act(Action::Skip);
    assert_eq!(walk.w.view().footer.primary.label, "Continue");
    assert_eq!(walk.page(PageId::Finish).title, "Ready to play");
}

#[test]
fn the_library_is_copied_before_our_lutris_writes_to_it() {
    let copy = ".local/share/lutris-console/backups/pga.db.before-setup";
    let mut walk = Walk::new(ready(demo::half()));
    assert_eq!(walk.row(PageId::Lutris, "lutris.copy").word, "Saved first");
    let line = walk.run(PageId::Lutris, "lutris.ours").unwrap();
    assert_eq!(line, format!("{RUN} lutris"));
    assert_eq!(walk.pc.text(copy).as_deref(), Some("library"));
}

#[test]
fn a_foyer_from_a_package_asks_its_own_program() {
    let mut pc = ready(demo::half());
    pc.image = None;
    pc.appimage = None;
    let row = Walk::new(pc).row(PageId::Lutris, "lutris.pictures");
    assert_eq!(
        row.command.as_deref(),
        Some("lutris-console --components install pictures")
    );
    assert!(!row.no_copy);
}

// the extensions

/// Switches these on, by id.
fn want(walk: &mut Walk, ids: &[&str]) -> PageView {
    walk.page(PageId::Extensions);
    for id in ids {
        walk.w.act(Action::Switch(format!("ext.{id}"), true));
    }
    walk.w.view()
}

#[test]
fn every_extension_is_offered_and_none_is_asked_for() {
    let mut walk = Walk::new(ready(demo::half()));
    let view = walk.page(PageId::Extensions);
    let all = switches(&view);
    let names: Vec<&str> = all.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names.len(), 5, "{names:?}");
    assert!(all.iter().all(|s| !s.on && s.enabled && !s.why.is_empty()));
    assert!(rows(&view).is_empty());
    assert_eq!(view.footer.primary.label, "Continue");
    assert!(!view.footer.skip, "there is nothing to skip");
    walk.w.act(Action::Next);
    assert_eq!(mark(&walk, PageId::Extensions), Mark::Done);
    // the end names them, and does not call the setup unfinished
    let end = walk.row(PageId::Finish, "end.extensions");
    assert_eq!((end.state, end.word.as_str()), (State::Skipped, "Optional"));
    assert!(end.why.contains("PresentMon"), "{}", end.why);
}

#[test]
fn the_ones_that_are_wanted_come_in_one_go() {
    let mut walk = Walk::new(ready(demo::half()));
    let view = want(&mut walk, &[PRESENTMON, LUDUSAVI]);
    assert_eq!(view.footer.primary.label, "Install all missing");
    let lines = all(&mut walk, PageId::Extensions, "");
    assert_eq!(
        lines,
        [
            "sudo pacman -S --needed rclone".to_string(),
            format!("{RUN} presentmon ludusavi")
        ]
    );
    let view = walk.page(PageId::Extensions);
    assert_eq!(switches(&view).len(), 3);
    let row = walk.row(PageId::Extensions, LUDUSAVI);
    assert_eq!(row.state, State::Ready);
    // where it is switched on, which is the next thing to do
    assert!(row.why.contains("Settings, Save backups"), "{}", row.why);
    let end = walk.page(PageId::Finish);
    assert!(format!("{end:?}").contains("PresentMon"));
    let end = walk.row(PageId::Finish, "end.extensions");
    assert!(!end.why.contains("PresentMon"), "{}", end.why);
}

#[test]
fn one_that_was_wanted_and_did_not_come_is_not_called_optional() {
    let mut walk = Walk::new(ready(demo::half()));
    want(&mut walk, &[SCSKILLER]);
    all(&mut walk, PageId::Extensions, "--components");
    assert_eq!(walk.row(PageId::Extensions, SCSKILLER).word, "Did not work");
    let end = walk.row(PageId::Finish, "end.extensions");
    assert_eq!(end.word, "Not installed");
}

#[test]
fn what_an_extension_needs_of_the_system_comes_before_it() {
    let mut walk = Walk::new(ready(demo::fresh()));
    want(&mut walk, &[SCSKILLER, SPOTIFY]);
    let lines = all(&mut walk, PageId::Extensions, "");
    assert_eq!(
        lines,
        [
            "sudo pacman -S --needed fuse3 spotify-launcher".to_string(),
            format!("{RUN} scskiller spotify"),
        ]
    );
    // Spotify's came along with Foyer, and that is said
    let mut walk = Walk::new(ready(demo::half()));
    want(&mut walk, &[SPOTIFY]);
    let row = walk.row(PageId::Extensions, SPOTIFY);
    assert!(row.why.contains("nothing is downloaded"), "{}", row.why);
}

#[test]
fn the_steam_add_on_waits_for_millennium_and_restarts_steam() {
    // no Steam: there is nothing it could be added to
    let view = Walk::new(ready(demo::fresh())).page(PageId::Extensions);
    assert!(switches(&view).iter().all(|s| !s.id.contains(STEAM_ADDON)));

    let mut walk = Walk::new(ready(demo::half()));
    want(&mut walk, &[STEAM_ADDON]);
    let row = walk.row(PageId::Extensions, STEAM_ADDON);
    assert_eq!(row.word, "Waiting for Millennium");
    let lines = all(&mut walk, PageId::Extensions, "");
    assert_eq!(lines, ["paru -S --needed --sudoloop millennium"]);
    // Millennium writes its settings when Steam starts with it
    let row = walk.row(PageId::Extensions, "ext.start");
    assert!(row.buttons.iter().any(|b| b.label == "Open Steam"));
    assert_eq!(
        walk.row(PageId::Extensions, STEAM_ADDON).word,
        "Waiting for Steam"
    );
    walk.pc.file(".config/millennium/config.json", "{}");
    walk.look();
    let line = walk.all(PageId::Extensions).unwrap();
    assert_eq!(line, format!("{RUN} steam-addon --restart-steam"));
    // Steam is closed at that moment
    assert!(!walk.w.act(Action::Stop).contains(&Effect::Interrupt));
    assert!(walk.w.closing().unwrap().contains("half done"));
    walk.carry_out(&line, 0);
    let row = walk.row(PageId::Extensions, STEAM_ADDON);
    assert_eq!(row.state, State::Ready);
}

#[test]
fn the_steam_add_on_never_takes_a_game_or_a_download_with_it() {
    let pc = ready(demo::done());
    pc.part(STEAM_ADDON, "0.3.0-1", Word::Later("Steam runs".into()));
    let mut walk = Walk::new(pc);
    // it is here, and Steam has not read it yet
    let row = walk.row(PageId::Extensions, STEAM_ADDON);
    assert_eq!(row.word, "Waits for Steam");
    assert!(row.command.unwrap().ends_with("--restart-steam"));
    // the game starts after the last look
    let game = "/proc/42/cmdline";
    walk.pc.file(game, "reaper\0SteamLaunch\0AppId=1\0");
    walk.page(PageId::Extensions);
    let fx = walk.w.act(Action::Run(STEAM_ADDON.into()));
    assert!(fed(&fx).is_none(), "{fx:?}");
    assert!(matches!(fx.first(), Some(Effect::Toast(_))), "{fx:?}");
    walk.look();
    let row = walk.row(PageId::Extensions, STEAM_ADDON);
    assert_eq!(row.word, "A game is running");
    walk.pc.delete(game);
    walk.pc.file("/proc/43/cmdline", "/usr/bin/steam\0");
    walk.pc.file(
        ".local/share/Steam/steamapps/appmanifest_1.acf",
        "\"StateFlags\"  \"1048576\"\n",
    );
    walk.look();
    let row = walk.row(PageId::Extensions, STEAM_ADDON);
    assert_eq!(row.word, "Steam is downloading");
}

#[test]
fn a_steam_in_another_language_gets_no_add_on() {
    let pc = ready(demo::half());
    pc.file(".steam/registry.vdf", "\"language\"  \"german\"\n");
    let mut walk = Walk::new(pc);
    let view = walk.page(PageId::Extensions);
    assert_eq!(switches(&view).len(), 4);
    let row = walk.row(PageId::Extensions, STEAM_ADDON);
    assert_eq!(row.word, "English Steam only");
}

#[test]
fn one_that_cannot_run_here_says_why() {
    let pc = ready(demo::half());
    pc.unfit(PRESENTMON, "glibc 2.43");
    pc.unfit(LUDUSAVI, "gtk 3");
    let mut walk = Walk::new(pc);
    let row = walk.row(PageId::Extensions, LUDUSAVI);
    assert!(row.why.contains("from Flathub"), "{}", row.why);
    let row = walk.row(PageId::Extensions, PRESENTMON);
    assert_eq!(row.word, "Does not run here");
    assert!(row.why.contains("glibc 2.43"), "{}", row.why);
    assert_eq!(row.command, None);
}

#[test]
fn a_damaged_part_is_named_at_the_end_and_fetched_again() {
    let pc = demo::done();
    pc.part(SCSKILLER, "1.2.0-1", Word::Damaged("a.so is gone".into()));
    pc.part(DOWNLOADS, "1.37.0-3", Word::Broken("no answer".into()));
    let mut walk = Walk::new(pc);
    for (id, line) in [
        (SCSKILLER, format!("{RUN} scskiller")),
        (DOWNLOADS, format!("{RUN} downloads")),
    ] {
        let row = walk.row(PageId::Finish, id);
        assert_eq!(row.command.as_deref(), Some(line.as_str()));
        assert!(row.why.ends_with("Run installs it again."), "{}", row.why);
    }
    let row = walk.row(PageId::Extensions, SCSKILLER);
    assert_eq!(row.word, "Damaged");
    let line = walk.run(PageId::Finish, SCSKILLER).unwrap();
    walk.carry_out(&line, 0);
    assert!(walk.find(PageId::Finish, SCSKILLER).is_none());
}

/// The same check as in Foyer's Updates: somebody else's program of that name is not ours, and one the user built is.
#[test]
fn another_program_of_the_same_name_is_told_apart() {
    let pc = ready(demo::half());
    pc.part(PRESENTMON, "2.0", Word::Other);
    pc.part(LUDUSAVI, "0.33.0", Word::Own);
    let mut walk = Walk::new(pc);
    let row = walk.row(PageId::Extensions, PRESENTMON);
    assert_eq!(row.word, "A different one is here");
    assert!(row.why.contains("goes beside it"), "{}", row.why);
    assert!(row.command.is_some());
    let row = walk.row(PageId::Extensions, LUDUSAVI);
    assert_eq!(row.state, State::Ready);
}

#[test]
fn the_recorder_needs_the_package_for_its_rights() {
    // the fetched one alone cannot read the screen
    let pc = ready(demo::half());
    pc.fetched(RECORDER);
    let row = Walk::new(pc).row(PageId::Recording, "record.ours");
    assert!(row.command.unwrap().starts_with("sudo pacman -U "));
    let row = Walk::new(demo::ubuntu()).row(PageId::Recording, "record.ours");
    assert_eq!(row.word, "Does not run here");
    assert!(row.why.contains("glibc 2.43"), "{}", row.why);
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

#[test]
fn a_button_that_waits_says_for_what() {
    let pc = ready(demo::half());
    // pacman was cut off once: what Foyer needs of the system waits for page 1, further down on the page
    pc.file("/var/lib/pacman/db.lck", "");
    pc.file("/proc/1/cmdline", "/sbin/init\0");
    let mut walk = Walk::new(pc);
    all(&mut walk, PageId::Lutris, "");
    let view = walk.page(PageId::Lutris);
    assert!(!view.footer.primary_enabled);
    assert_eq!(view.footer.note, "Still needed: Proton launcher.");
}
