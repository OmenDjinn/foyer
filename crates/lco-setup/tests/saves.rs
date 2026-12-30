//! The page that asks for our Ludusavi, the one Foyer uses for the saves of all games. On made-up PCs.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use lco_setup::demo::{self, Fake};
use lco_setup::facts::Facts;
use lco_setup::model::*;
use lco_setup::wizard::Wizard;
use std::sync::Arc;

const LINE: &str = "sudo pacman -U ~/.cache/foyer-setup/foyer-ludusavi-0.32.2-1-x86_64.pkg.tar.zst";
const PACKAGE: &str =
    "/tmp/.mount_Foyer/usr/share/foyer-setup/packages/foyer-ludusavi-0.32.2-1-x86_64.pkg.tar.zst";
const APP: &str = ".local/share/flatpak/app/com.github.mtkennerly.ludusavi/current";
const SETTINGS: &str = ".config/lutris-console/saves.toml";

struct Walk {
    pc: Arc<Fake>,
    w: Wizard,
}

impl Walk {
    fn new(pc: Fake) -> Walk {
        let pc = Arc::new(pc);
        let mut walk = Walk {
            w: Wizard::new(pc.clone()),
            pc,
        };
        walk.look();
        walk
    }
    fn look(&mut self) {
        let facts = Facts::gather(self.pc.as_ref());
        self.w.facts(facts);
    }
    fn page(&mut self, id: PageId) -> PageView {
        self.w.act(Action::Go(id));
        self.w.view()
    }
    fn row(&mut self) -> RowView {
        let row = rows(&self.page(PageId::Saves)).into_iter();
        let mut row = row.filter(|r| r.id == "saves.ludusavi");
        row.next().expect("the row")
    }
    /// The last page's row about it.
    fn left_out(&mut self) -> Option<RowView> {
        let l = rows(&self.page(PageId::Finish));
        l.into_iter().find(|r| r.id == "end.saves")
    }
    /// What pacman does with our package.
    fn install(&mut self) {
        self.pc.package(&["foyer-ludusavi 0.32.2-1"]);
        self.pc.program(&["ludusavi-smartsync"]);
        self.look();
    }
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

/// Everything a page says, rows aside.
fn said(view: &PageView) -> String {
    let mut out = view.lead.clone();
    for (head, text) in &view.notes {
        out += &format!("\n{head}: {text}");
    }
    for i in view.blocks.iter().flat_map(|b| &b.items) {
        if let Item::Text(t) = i {
            out += &format!("\n{t}");
        }
    }
    out
}

/// A CachyOS that is up to date, without any Ludusavi.
fn new_pc() -> Fake {
    let pc = demo::fresh();
    pc.up_to_date();
    pc
}

/// The same with the Ludusavi from Flathub.
fn with_flathubs() -> Fake {
    let pc = new_pc();
    pc.program(&["flatpak"]);
    pc.file(APP, "");
    pc
}

#[test]
fn it_asks_for_ours_on_a_page_of_its_own() {
    let mut walk = Walk::new(new_pc());
    let view = walk.page(PageId::Saves);
    assert_eq!(view.title, "Save backups");
    assert_eq!(view.kicker, "Page 10 of 13, optional");
    let row = walk.row();
    assert_eq!(row.name, "Ludusavi Smart Sync");
    assert_eq!(row.state, State::Optional);
    assert_eq!(row.command.as_deref(), Some(LINE));
    // one press installs it, and one leaves it out
    assert_eq!(view.footer.primary.label, "Install");
    assert_eq!(view.footer.primary.action, Action::RunAll);
    assert!(view.footer.skip && view.footer.primary_enabled);
    let t = said(&view);
    assert!(t.contains("the same backups on all your PCs"), "{t}");
    // (Foyer begins with Ludusavi's own place)
    assert!(!t.contains("Where your backups are"), "{t}");
    assert!(t.contains("Foyer uses it for all your games."), "{t}");
    assert!(t.contains("If you skip it: Your saved games are not copied."));

    // the last page has it among what is not there, and leads back
    let left = walk.left_out().expect("a row");
    assert_eq!(left.why, "Your saved games are not copied.");
    assert_eq!(left.word, "Not set up");
    assert_eq!(left.buttons[0].action, Action::Go(PageId::Saves));

    walk.install();
    let row = walk.row();
    assert_eq!((row.state, row.command), (State::Ready, None));
    assert_eq!(
        row.why,
        "Switch save backups on in Foyer: Settings, Save backups."
    );
    let view = walk.page(PageId::Saves);
    assert_eq!(view.footer.primary.action, Action::Next);
    assert!(!said(&view).contains("If you skip it"));
    assert!(walk.left_out().is_none());
}

#[test]
fn skipping_it_is_kept_and_said_at_the_end() {
    let mut walk = Walk::new(new_pc());
    walk.page(PageId::Saves);
    walk.w.act(Action::Skip);
    let view = walk.page(PageId::Saves);
    assert_eq!(
        view.skipped.as_deref(),
        Some("Your saved games are not copied.")
    );
    assert_eq!(walk.left_out().expect("a row").word, "Skipped");
    // an older wizard knew pages 1 to 9 by the same numbers
    assert_eq!(PageId::ScsKiller.number(), 9);
    assert_eq!(PageId::Saves.number(), 10);
}

/// The one from Flathub works, but it is not the one for Foyer.
#[test]
fn another_ludusavi_is_no_reason_not_to_ask() {
    let mut walk = Walk::new(with_flathubs());
    let row = walk.row();
    assert_eq!(row.state, State::Optional, "{row:?}");
    assert_eq!(row.command.as_deref(), Some(LINE));
    let cost = "Foyer goes on with the Ludusavi you have, without smart sync.";
    let t = said(&walk.page(PageId::Saves));
    assert!(t.contains("Ours goes on with its settings"), "{t}");
    assert!(t.contains(&format!("If you skip it: {cost}")), "{t}");
    assert_eq!(walk.left_out().expect("a row").why, cost);

    walk.install();
    assert_eq!(walk.row().state, State::Ready);
    // the settings may go with it, and Foyer takes them over when it starts
    let t = said(&walk.page(PageId::Saves));
    assert!(
        t.contains("Start Foyer once: it takes over what you set"),
        "{t}"
    );
    walk.pc.file(
        SETTINGS,
        "on = true\nplace = \"ludusavi\"\nown-build = true\n",
    );
    walk.look();
    let t = said(&walk.page(PageId::Saves));
    assert!(
        t.contains("Foyer does not use the Ludusavi from Flathub any more. You can remove it.")
    );
    assert!(!t.contains("The one you have"), "{t}");
    walk.pc.delete(".local/share/flatpak/app");
    walk.look();
    let t = said(&walk.page(PageId::Saves));
    assert!(!t.contains("Flathub") && !t.contains("remove"), "{t}");

    // the distribution's shares the settings
    let pc = new_pc();
    pc.program(&["ludusavi"]);
    let mut walk = Walk::new(pc);
    assert_eq!(walk.row().command.as_deref(), Some(LINE));
    walk.install();
    let t = said(&walk.page(PageId::Saves));
    assert!(
        t.contains("Your other Ludusavi has the same settings."),
        "{t}"
    );
}

/// Foyer goes on with the settings of the distribution's then, not with those of the one from Flathub.
#[test]
fn with_two_others_it_is_said_whose_settings_go_on() {
    let pc = with_flathubs();
    pc.program(&["ludusavi"]);
    let mut walk = Walk::new(pc);
    walk.install();
    let t = said(&walk.page(PageId::Saves));
    assert!(
        t.contains("it goes on with the settings of your distribution's Ludusavi or, if that has none, of the one from Flathub."),
        "{t}"
    );
    assert!(!t.contains("it takes over what you set"), "{t}");
    walk.pc.file(SETTINGS, "on = true\nown-build = true\n");
    walk.look();
    let t = said(&walk.page(PageId::Saves));
    assert!(
        t.contains("Foyer does not use the Ludusavi from Flathub any more."),
        "{t}"
    );
}

#[test]
fn one_that_the_user_built_is_ours_too() {
    let pc = new_pc();
    pc.file(".local/bin/ludusavi-smartsync", "");
    pc.answer(
        &format!(
            "{} --version",
            Fake::home_path(".local/bin/ludusavi-smartsync").display()
        ),
        0,
        "ludusavi 0.32.2",
    );
    let mut walk = Walk::new(pc);
    assert_eq!(walk.row().state, State::Ready);
    assert!(walk.left_out().is_none());
}

#[test]
fn whoever_has_them_on_already_is_not_told_to_switch_them_on() {
    let pc = demo::done();
    pc.file(SETTINGS, "on = true\nplace = \"ludusavi\"\n");
    assert_eq!(Walk::new(pc).row().why, "Foyer uses it for all your games.");
    for t in ["on = false\n", "on = \"true\"\n", "on = tr", ""] {
        let pc = demo::done();
        pc.file(SETTINGS, t);
        let why = Walk::new(pc).row().why;
        assert!(why.starts_with("Switch save backups on"), "{t}: {why}");
    }
}

/// Whoever wants smart sync has to know that it does not take backups that Foyer keeps in another place.
#[test]
fn backups_that_no_cloud_takes_along_are_named() {
    let named = |t: &str| {
        let pc = demo::done();
        pc.file(SETTINGS, t);
        said(&Walk::new(pc).page(PageId::Saves)).contains("Where your backups are: ")
    };
    assert!(named("on = true\nplace = \"console\"\n"));
    assert!(named("on = true\nplace = \"own\"\nfolder = \"~/x\"\n"));
    assert!(named("on = true\n"));
    assert!(!named("on = true\nplace = \"ludusavi\"\n"));
}

#[test]
fn an_older_one_of_ours_is_updated() {
    let pc = demo::done();
    pc.behind("foyer-ludusavi", "0.32.2-1", "0.32.1-1");
    let mut walk = Walk::new(pc);
    let row = walk.row();
    assert_eq!(
        (row.word.as_str(), row.command.as_deref()),
        ("Update", Some(LINE))
    );
    let view = walk.page(PageId::Saves);
    assert_eq!(view.footer.primary.label, "Update");
    let t = said(&view);
    assert!(t.contains("If you skip it: Foyer goes on with the Ludusavi you have."));
    // it is there: nothing is missing
    assert!(walk.left_out().is_none());
    // page 1 brings it with the others
    let first = rows(&walk.page(PageId::YourPc));
    let parts = first.iter().find(|r| r.id == "pc.parts").expect("the row");
    let line = parts.command.as_deref().unwrap_or("");
    assert!(line.contains("foyer-ludusavi-0.32.2-1"), "{line}");
}

#[test]
fn one_that_does_not_start_copies_nothing() {
    let pc = demo::done();
    pc.answer("ludusavi-smartsync --version", 127, "");
    // Foyer asks ours all the same, so the other one is no help
    pc.file(APP, "");
    let mut walk = Walk::new(pc);
    let row = walk.row();
    assert_eq!(row.word, "Does not start");
    assert!(row.why.contains("but copies no saves"), "{}", row.why);
    let left = walk.left_out().expect("a row");
    assert_eq!(left.why, "Your saved games are not copied.");
}

/// Where our packages cannot be installed, the normal one is good enough.
#[test]
fn elsewhere_it_is_the_one_from_flathub() {
    let pc = demo::ubuntu();
    pc.program(&["flatpak"]);
    let mut walk = Walk::new(pc);
    let row = walk.row();
    assert_eq!(
        (row.name.as_str(), row.state),
        ("Ludusavi", State::Optional)
    );
    let line = row.command.expect("a line");
    assert!(line.ends_with("flatpak install --user flathub com.github.mtkennerly.ludusavi"));
    let t = said(&walk.page(PageId::Saves));
    assert!(t.contains("It cannot be installed here yet"), "{t}");
    assert!(!t.contains("Why ours"), "{t}");
    walk.pc.file(APP, "");
    walk.look();
    assert_eq!(walk.row().state, State::Ready);
    assert!(walk.left_out().is_none());

    // no Flatpak, and nothing to run
    let mut walk = Walk::new(demo::ubuntu());
    assert_eq!(walk.row().word, "Not on this system yet");
    assert!(walk.left_out().expect("a row").buttons.is_empty());

    // an Arch whose Foyer came without our package
    let pc = with_flathubs();
    pc.delete(PACKAGE);
    assert_eq!(Walk::new(pc).row().state, State::Ready);
    let pc = new_pc();
    pc.delete(PACKAGE);
    let row = Walk::new(pc).row();
    assert_eq!(
        row.command.as_deref(),
        Some("sudo pacman -S --needed flatpak")
    );
}
