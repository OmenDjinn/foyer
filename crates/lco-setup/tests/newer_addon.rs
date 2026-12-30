//! After an update of Foyer: the add-on in Steam is still the old one, and only the wizard renews it. On made-up PCs.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use lco_setup::demo::{self, Fake, PLUGINS};
use lco_setup::facts::Facts;
use lco_setup::model::*;
use lco_setup::wizard::Wizard;
use std::path::Path;
use std::sync::Arc;

const LINE: &str = "/tmp/.mount_Foyer/AppRun --steam-addon --restart";
const OURS: &str = "/tmp/.mount_Foyer/usr/share/lutris-console/steam-plugin";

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
    fn row(&mut self, page: PageId, id: &str) -> Option<RowView> {
        rows(&self.page(page)).into_iter().find(|r| r.id == id)
    }
    fn mark(&self, page: PageId) -> Mark {
        let spine = self.w.spine();
        spine.iter().find(|e| e.page == page).unwrap().mark
    }
    fn offered(&mut self) -> bool {
        self.row(PageId::YourPc, "pc.addon").is_some()
    }
    /// Presses the page's main button.
    fn press(&mut self) -> Option<String> {
        let action = self.w.view().footer.primary.action;
        fed(&self.w.act(action))
    }
    fn ended(&mut self, line: &str, code: i32) -> Option<String> {
        self.w.ended(code);
        self.w.printed(&format!("$ {line}\n$"));
        fed(&self.look())
    }
}

fn fed(effects: &[Effect]) -> Option<String> {
    effects.iter().find_map(|e| match e {
        Effect::Feed(line) => Some(line.clone()),
        _ => None,
    })
}

fn rows(view: &PageView) -> Vec<RowView> {
    let items = view.blocks.iter().flat_map(|b| b.items.iter().cloned());
    items
        .filter_map(|i| match i {
            Item::Row(r) => Some(r),
            _ => None,
        })
        .collect()
}

fn names(view: &PageView) -> Vec<String> {
    let items = view.blocks.iter().flat_map(|b| b.items.iter().cloned());
    items
        .filter_map(|i| match i {
            Item::Names(n) => Some(n),
            _ => None,
        })
        .flatten()
        .collect()
}

/// A PC where everything is set up, with this version of the add-on.
fn with(version: &str) -> Fake {
    let pc = demo::done();
    pc.addon(PLUGINS, version);
    pc
}

#[test]
fn one_press_on_page_one_brings_the_newer_addon() {
    let mut walk = Walk::new(with("0.1.0"));
    let row = walk.row(PageId::YourPc, "pc.addon").expect("no row");
    assert_eq!(row.name, "Steam add-on");
    assert_eq!((row.state, row.word.as_str()), (State::Optional, "Update"));
    assert!(row.why.contains("Steam restarts"), "{}", row.why);
    assert_eq!(row.command.as_deref(), Some(LINE));
    let view = walk.w.view();
    assert!(view.lead.contains("have an update"), "{}", view.lead);
    assert_eq!(view.footer.primary.label, "Update");
    assert_eq!(walk.mark(PageId::YourPc), Mark::Number);
    assert_eq!(walk.mark(PageId::SteamAddon), Mark::Number);

    assert_eq!(walk.press().as_deref(), Some(LINE));
    walk.pc.addon(PLUGINS, "0.2.0");
    assert_eq!(walk.ended(LINE, 0), None);
    assert_eq!(walk.w.terminal().head, "Finished");
    assert!(!walk.offered());
    assert_eq!(walk.w.view().footer.primary.label, "Continue");
    assert_eq!(walk.mark(PageId::YourPc), Mark::Done);
}

#[test]
fn the_same_press_brings_the_packages_and_the_addon_and_nothing_else() {
    let mut walk = Walk::new(demo::updated());
    // something optional that also has a command on this page
    let other = walk.row(PageId::YourPc, "pc.flatpak").expect("no row");
    assert!(other.command.is_some());
    let first = walk.press().expect("nothing was typed");
    assert!(first.starts_with("sudo pacman -U "), "{first}");
    walk.pc.behind("foyer-presentmon", "0.1.0-1", "0.1.0-2");
    walk.pc.behind("foyer-steamgrid", "0.3.0-3", "0.3.0-4");
    assert_eq!(walk.ended(&first, 0).as_deref(), Some(LINE));
    walk.pc.addon(PLUGINS, "0.2.0");
    assert_eq!(walk.ended(LINE, 0), None);
    assert_eq!(walk.w.view().footer.primary.label, "Continue");
}

#[test]
fn packages_that_failed_do_not_restart_steam() {
    let mut walk = Walk::new(demo::updated());
    walk.page(PageId::YourPc);
    let first = walk.press().expect("nothing was typed");
    assert_eq!(walk.ended(&first, 1), None);
    // and an add-on that failed says so
    let mut walk = Walk::new(with("0.1.0"));
    walk.page(PageId::YourPc);
    walk.press().expect("nothing was typed");
    assert_eq!(walk.ended(LINE, 1), None);
    let row = walk.row(PageId::YourPc, "pc.addon").unwrap();
    assert_eq!(row.word, "Did not work");
}

/// The version stood still through many changes, so the files are compared.
#[test]
fn other_files_are_older_and_a_higher_version_is_not() {
    assert!(!Walk::new(with("0.2.0")).offered());
    let there = format!("{PLUGINS}/lutris-console");
    for file in ["backend/main.lua", ".millennium/Dist/index.js"] {
        let pc = with("0.2.0");
        pc.file(&format!("{there}/{file}"), "another one");
        assert!(Walk::new(pc).offered(), "{file}");
        let pc = with("0.2.0");
        pc.delete(&format!("{there}/{file}"));
        assert!(Walk::new(pc).offered(), "no {file}");
    }
    // what only the user's copy has is nothing to renew
    let pc = with("0.2.0");
    pc.file(&format!("{there}/notes.txt"), "mine");
    assert!(!Walk::new(pc).offered());
    for newer in ["0.2.1", "0.10.0", "1.0.0"] {
        assert!(!Walk::new(with(newer)).offered(), "{newer}");
    }
    // one that does not say which it is
    let pc = with("0.1.0");
    pc.file(&format!("{there}/plugin.json"), "{}");
    assert!(Walk::new(pc).offered());
}

#[test]
fn it_is_not_offered_where_it_is_not_in_use() {
    // never installed
    for pc in [demo::fresh(), demo::half(), demo::ubuntu()] {
        assert!(!Walk::new(pc).offered());
    }
    // switched off in Millennium
    let pc = with("0.1.0");
    pc.file(
        ".config/millennium/config.json",
        "{\"plugins\":{\"enabledPlugins\":[]}}",
    );
    let mut walk = Walk::new(pc);
    assert!(!walk.offered());
    let view = walk.page(PageId::SteamAddon);
    assert_eq!(view.footer.primary.label, "Install");
    // a build that brings none
    let pc = with("0.1.0");
    pc.delete(OURS);
    assert!(!Walk::new(pc).offered());
    // Millennium or jq was taken out since: its own page says what comes first, page 1 has nothing to press
    let pc = with("0.1.0");
    pc.delete("/var/lib/pacman/local/millennium-2.0-1");
    let mut walk = Walk::new(pc);
    assert!(!walk.offered());
    assert!(walk.row(PageId::Finish, "end.parts").is_none());
    let row = walk.row(PageId::SteamAddon, "addon.plugin").unwrap();
    assert_eq!(row.word, "Waiting for Steam");
    let pc = with("0.1.0");
    pc.no_program(&["jq"]);
    let mut walk = Walk::new(pc);
    assert!(!walk.offered());
    let row = walk.row(PageId::SteamAddon, "addon.jq").unwrap();
    assert_eq!(row.command.as_deref(), Some("sudo pacman -S --needed jq"));
    // the user passed the page over
    let mut walk = Walk::new(with("0.1.0"));
    walk.page(PageId::SteamAddon);
    walk.w.act(Action::Skip);
    assert!(!walk.offered());
    assert!(walk.row(PageId::Finish, "end.parts").is_none());
}

#[test]
fn a_game_holds_it_up_and_system_updates_do_not() {
    let pc = with("0.1.0");
    pc.answer("checkupdates", 0, "mesa 1-1 -> 1-2\n");
    let mut walk = Walk::new(pc);
    let row = walk.row(PageId::YourPc, "pc.addon").unwrap();
    assert_eq!((row.state, row.word.as_str()), (State::Optional, "Update"));
    assert_eq!(row.command.as_deref(), Some(LINE));
    // it is no package, so its own Run works at once
    let said = walk.w.act(Action::Run("pc.addon".into()));
    assert_eq!(fed(&said).as_deref(), Some(LINE));

    let mut walk = Walk::new(with("0.1.0"));
    walk.page(PageId::YourPc);
    // started since the last look
    walk.pc.file(
        "/proc/77/cmdline",
        "/home/a/.local/share/Steam/ubuntu12_32/reaper\0SteamLaunch\0AppId=620\0--\0game\0",
    );
    assert_eq!(walk.press(), None);
    walk.look();
    let row = walk.row(PageId::YourPc, "pc.addon").unwrap();
    assert_eq!(
        (row.state, row.word.as_str()),
        (State::Unavailable, "A game is running")
    );
    assert_eq!(walk.w.view().footer.primary.label, "Continue");
}

#[test]
fn its_own_page_and_the_last_one_say_update_too() {
    let mut walk = Walk::new(with("0.1.0"));
    let row = walk.row(PageId::SteamAddon, "addon.plugin").unwrap();
    assert_eq!((row.state, row.word.as_str()), (State::Optional, "Update"));
    assert_eq!(row.command.as_deref(), Some(LINE));
    let view = walk.page(PageId::SteamAddon);
    assert_eq!(view.footer.primary.label, "Update");

    let view = walk.page(PageId::Finish);
    assert_eq!(view.title, "Ready to play");
    // it is there and works
    assert!(names(&view).iter().any(|n| n == "Steam add-on"));
    let list = rows(&view);
    assert!(!list.iter().any(|r| r.id == "end.addon"));
    let row = list.iter().find(|r| r.id == "end.parts").expect("no row");
    assert_eq!(
        (row.name.as_str(), row.word.as_str()),
        ("Steam add-on", "Update")
    );
    let there = row.buttons.first().map(|b| b.action.clone());
    assert_eq!(there, Some(Action::Go(PageId::YourPc)));
    // with a package beside it
    let row = Walk::new(demo::updated()).row(PageId::Finish, "end.parts");
    assert_eq!(
        row.unwrap().name,
        "PresentMon, Artwork inside Lutris, Steam add-on"
    );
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
