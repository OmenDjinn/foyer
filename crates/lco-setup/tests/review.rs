//! One test for each fault the review found, on made-up PCs.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use lco_setup::demo::{self, Fake};
use lco_setup::facts::Facts;
use lco_setup::model::*;
use lco_setup::wizard::Wizard;
use std::sync::Arc;

const APP_LOCK: &str = ".local/share/lutris-console/app.lock";
const CONFIG: &str = ".config/lutris-console/config.toml";
const DONE_MARK: &str = ".local/share/lutris-console/setup-done";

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
    fn line(&mut self, page: PageId, id: &str) -> String {
        self.row(page, id).command.unwrap_or_default()
    }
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

fn note(view: &PageView, head: &str) -> String {
    view.notes
        .iter()
        .find(|n| n.0 == head)
        .map(|n| n.1.clone())
        .unwrap_or_default()
}

fn switch(view: &PageView, id: &str) -> SwitchView {
    items(view)
        .into_iter()
        .find_map(|i| match i {
            Item::Switch(s) if s.id == id => Some(s),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no switch {id}"))
}

fn all_text(view: &PageView) -> String {
    format!("{view:?}")
}

#[test]
fn a_test_measurement_ends_by_itself() {
    let pc = demo::done();
    pc.delete(".cache/foyer-setup/presentmon.csv");
    let row = Walk::new(pc).row(PageId::PresentMon, "pm.test");
    let line = row.command.clone().unwrap_or_default();
    assert!(
        line.contains("--terminate_after_timed --terminate_on_proc_exit"),
        "{row:?}"
    );
}

#[test]
fn a_kept_copy_is_never_written_over() {
    let pc = demo::half();
    pc.file(".local/bin/SCSKiller-x86_64.AppImage", "my own build of it");
    let mut walk = Walk::new(pc);
    let line = walk.line(PageId::ScsKiller, "scsk.ours");
    assert!(line.contains("mv --backup=numbered"), "{line}");
    let pc = demo::done();
    pc.file(".local/bin/lutris", "#!/bin/sh");
    let row = Walk::new(pc).row(PageId::Lutris, "lutris.hidden");
    let line = row.command.unwrap_or_default();
    assert!(line.starts_with("mv --backup=numbered "), "{line}");
}

#[test]
fn a_copy_elsewhere_still_keeps_the_one_in_the_way() {
    let pc = demo::fresh();
    pc.file("Applications/SCSKiller-1.0.AppImage", "someone's own");
    let line = Walk::new(pc).line(PageId::ScsKiller, "scsk.ours");
    assert!(
        line.starts_with("test ! -e ~/.local/bin/SCSKiller"),
        "{line}"
    );
}

#[test]
fn nothing_is_offered_that_another_scskiller_would_hide() {
    let pc = demo::fresh();
    pc.program(&["scskiller"]);
    let row = Walk::new(pc).row(PageId::ScsKiller, "scsk.ours");
    assert_eq!(row.command, None, "{row:?}");
    assert!(row.why.contains("is used first"), "{}", row.why);
}

#[test]
fn drivers_built_here_come_with_the_kernel_headers() {
    let pc = demo::fresh();
    pc.file("/etc/os-release", "PRETTY_NAME=\"Arch Linux\"\nID=arch\n");
    pc.delete("/usr/lib/modules/6.0.0");
    pc.file("/usr/lib/modules/6.0.0/pkgbase", "linux\n");
    pc.up_to_date();
    let line = Walk::new(pc).line(PageId::Controllers, "pads.xone");
    assert!(line.contains("xone-dkms linux-headers"), "{line}");
}

#[test]
fn a_newer_lutris_is_not_offered_our_artwork() {
    let pc = demo::half();
    pc.delete("/var/lib/pacman/local/lutris-0.5.22-1");
    pc.package(&["lutris 0.5.99-1"]);
    let mut walk = Walk::new(pc);
    let row = walk.row(PageId::Extras, "x.covers");
    assert_eq!(row.command, None, "{row:?}");
    assert!(row.word.contains("Needs our Lutris"), "{row:?}");
    let page = walk.page(PageId::Lutris);
    assert!(note(&page, "To undo").is_empty());
}

#[test]
fn looking_at_a_page_writes_no_setting() {
    let mut walk = Walk::new(demo::fresh());
    walk.page(PageId::Recording);
    walk.page(PageId::Steam);
    let text = walk.pc.text(CONFIG).unwrap_or_default();
    assert!(!text.contains("share_recording"), "{text}");
    let mut walk = Walk::new(demo::fresh());
    walk.page(PageId::Finish);
    walk.w.act(Action::OpenFoyer);
    let text = walk.pc.text(CONFIG).unwrap_or_default();
    assert!(!text.contains("share_recording"), "{text}");
}

#[test]
fn the_done_mark_waits_for_something_to_be_done() {
    let mut walk = Walk::new(demo::fresh());
    walk.page(PageId::Finish);
    assert_eq!(walk.pc.text(DONE_MARK), None);
    walk.w.act(Action::OpenFoyer);
    assert!(walk.pc.text(DONE_MARK).is_some());

    let mut walk = Walk::new(demo::done());
    walk.page(PageId::Finish);
    assert!(walk.pc.text(DONE_MARK).is_some());
}

#[test]
fn foyer_started_a_moment_ago_is_noticed() {
    let mut walk = Walk::new(demo::done());
    walk.page(PageId::Behave);
    walk.w.act(Action::Switch("online".into(), false));
    let before = walk.pc.text(CONFIG);
    walk.pc.lock(APP_LOCK);
    let fx = walk.w.act(Action::Next);
    assert!(matches!(fx.first(), Some(Effect::Toast(_))), "{fx:?}");
    assert_eq!(walk.pc.text(CONFIG), before);
}

#[test]
fn choices_that_wait_for_foyer_are_listed_and_saved_later() {
    let mut walk = Walk::new(demo::done());
    walk.pc.lock(APP_LOCK);
    walk.look();
    walk.page(PageId::Behave);
    walk.w.act(Action::Switch("online".into(), false));
    walk.w.act(Action::Next);
    walk.w.act(Action::Next);
    let row = walk.row(PageId::Finish, "end.unsaved");
    assert!(row.why.contains("How Foyer behaves"), "{}", row.why);
}

#[test]
fn a_file_that_cannot_be_read_is_left_alone_and_modes_are_kept() {
    let pc = demo::done();
    pc.file(CONFIG, "show_hidden = false\n");
    pc.chmod(CONFIG, 0o600);
    let mut walk = Walk::new(pc);
    walk.page(PageId::Behave);
    walk.w.act(Action::Switch("online".into(), true));
    walk.w.act(Action::Next);
    let written = walk.pc.written();
    let (_, mode) = written
        .iter()
        .find(|(p, _)| p.ends_with("lutris-console/config.toml"))
        .expect("saved");
    assert_eq!(*mode, 0o600);

    let pc = demo::done();
    pc.file(CONFIG, "name = \"\u{fffd}\"\n");
    let mut walk = Walk::new(pc);
    walk.page(PageId::Behave);
    walk.w.act(Action::Switch("online".into(), true));
    walk.w.act(Action::Next);
    assert_eq!(walk.pc.text(CONFIG).unwrap(), "name = \"\u{fffd}\"\n");
}

#[test]
fn the_add_on_is_not_installed_under_a_game() {
    let pc = demo::half();
    pc.up_to_date();
    let mut walk = Walk::new(pc);
    walk.page(PageId::Controllers);
    let Some(line) = walk
        .find(PageId::Controllers, "pads.inputplumber")
        .and_then(|r| r.command)
    else {
        panic!("no line");
    };
    // the game starts after the last look
    walk.pc
        .file("/proc/42/cmdline", "reaper\0SteamLaunch\0AppId=1\0");
    let fx = walk.w.act(Action::Run("pads.inputplumber".into()));
    assert!(!fx.contains(&Effect::Feed(line)), "{fx:?}");
    assert!(matches!(fx.first(), Some(Effect::Toast(_))), "{fx:?}");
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
    for word in ["desktop", "KDE", "NVIDIA", "multilib", "14 waiting", "paru"] {
        assert!(text.contains(word), "{word}: {text}");
    }
    assert!(said(w.facts(Facts::gather(pc.as_ref()))).is_none());
}

#[test]
fn without_steam_foyer_is_still_ready() {
    let pc = demo::done();
    pc.delete("/var/lib/pacman/local/steam-1.0.0-1");
    pc.delete(".local/share/Steam");
    let mut walk = Walk::new(pc);
    // the program is still in the made-up PATH only when the package says so
    let page = walk.page(PageId::Finish);
    assert!(!page.title.contains("Not ready"), "{}", page.title);
}

#[test]
fn another_distribution_gets_no_pacman_words() {
    let mut walk = Walk::new(demo::ubuntu());
    let page = walk.page(PageId::YourPc);
    assert!(
        page.lead.contains("cannot install packages on this system"),
        "{}",
        page.lead
    );
    assert!(
        page.blocks
            .iter()
            .all(|b| b.heading.as_deref() != Some("Needs doing")),
        "{page:?}"
    );
    for id in PAGES {
        let page = walk.page(id);
        for r in rows(&page) {
            assert_eq!(
                r.command.as_deref().filter(|c| c.contains("pacman")),
                None,
                "{id:?}"
            );
            assert!(!r.why.contains("pacman"), "{id:?}: {}", r.why);
        }
        let notes = format!("{:?}", page.notes);
        assert!(!notes.contains("pacman"), "{id:?}: {notes}");
    }
    assert!(walk.find(PageId::Lutris, "lutris.hidden").is_none());
}

#[test]
fn another_arch_like_system_is_not_arch() {
    let pc = demo::fresh();
    pc.file(
        "/etc/os-release",
        "PRETTY_NAME=\"BlackArch Linux\"\nID=blackarch\nID_LIKE=arch\n",
    );
    let mut walk = Walk::new(pc);
    let page = walk.page(PageId::YourPc);
    assert!(
        page.lead.contains("cannot install packages"),
        "{}",
        page.lead
    );
}

#[test]
fn the_appimage_can_be_told_how_to_undo_lutris() {
    let page = Walk::new(demo::half()).page(PageId::Lutris);
    let undo = note(&page, "To undo");
    assert!(undo.contains("sudo pacman -S lutris"), "{undo}");
    let page = Walk::new(demo::done()).page(PageId::Lutris);
    let undo = note(&page, "To undo");
    assert!(undo.contains("sudo pacman -R foyer-steamgrid"), "{undo}");
}

#[test]
fn the_recording_switch_says_what_it_will_cost() {
    let pc = demo::done();
    pc.file(CONFIG, "share_recording = true\nshare_keep_minutes = 15\n");
    let s = switch(&Walk::new(pc).page(PageId::Recording), "record");
    assert_eq!(s.name, "Always keep the last 15 minutes");
    assert!(s.why.contains("disk"), "{}", s.why);
}

#[test]
fn ready_is_said_once_and_missing_things_are_named() {
    let mut walk = Walk::new(demo::done());
    for (page, id) in [
        (PageId::Saves, "saves.ludusavi"),
        (PageId::Extras, "x.brave"),
        (PageId::Extras, "x.aria2"),
    ] {
        assert_ne!(walk.row(page, id).why, "Ready", "{id}");
    }
    let text = all_text(&Walk::new(demo::fresh()).page(PageId::Finish));
    assert!(text.contains("Missing: "), "{text}");
}

#[test]
fn the_controllers_page_does_not_claim_a_controller() {
    let lead = Walk::new(demo::fresh()).page(PageId::Controllers).lead;
    assert!(lead.starts_with("No controller is plugged in."), "{lead}");
}

#[test]
fn what_the_add_on_changes_is_said_truly() {
    let page = Walk::new(demo::half()).page(PageId::SteamAddon);
    let changes = note(&page, "What changes");
    assert!(changes.contains("global_launch_options"), "{changes}");
}

#[test]
fn changes_are_saved_however_the_page_is_left() {
    let mut walk = Walk::new(demo::done());
    walk.page(PageId::Behave);
    walk.w.act(Action::Switch("online".into(), false));
    walk.page(PageId::Finish);
    let text = walk.pc.text(CONFIG).unwrap();
    assert!(text.contains("online_details = false"), "{text}");
}

#[test]
fn foyer_is_not_opened_over_a_running_command() {
    let pc = demo::half();
    pc.up_to_date();
    let mut walk = Walk::new(pc);
    walk.page(PageId::Lutris);
    let fx = walk.w.act(Action::Run("lutris.ours".into()));
    assert!(fx.iter().any(|e| matches!(e, Effect::Feed(_))), "{fx:?}");
    let fx = walk.w.act(Action::OpenFoyer);
    assert!(!fx.contains(&Effect::Quit), "{fx:?}");
}

#[test]
fn a_copied_command_leaves_a_copy_of_the_library_too() {
    let mut walk = Walk::new(demo::half());
    walk.page(PageId::Lutris);
    walk.w.act(Action::Copy("lutris.ours".into()));
    let written = walk.pc.written();
    let kept = walk
        .pc
        .text(".local/share/lutris-console/backups/pga.db.before-setup");
    assert!(kept.is_some(), "{written:?}");
}

#[test]
fn a_desktop_that_cannot_draw_is_offered_no_overlay() {
    let mut w = Walk::new(demo::gnome());
    let page = w.page(PageId::Overlay);
    assert_eq!(page.footer.primary.label, "Continue");
    assert!(!format!("{page:?}").contains("Use the overlay"));
    let end = format!("{:?}", w.page(PageId::Finish));
    assert!(end.contains("Not on this desktop"));
}

#[test]
fn what_is_not_checked_is_not_called_missing() {
    let mut w = Walk::new(demo::ubuntu());
    let page = w.page(PageId::Finish);
    // Lutris can be installed by hand there, so it is not "Not supported here yet"
    assert_eq!(page.title, "Not ready yet");
    let end = format!("{page:?}");
    assert!(!end.contains("Missing: NVIDIA driver"));
    assert!(!end.contains("Missing: ."));
}

#[test]
fn an_old_plasma_is_named() {
    let on = |version: &str| {
        let mut pc = demo::fresh();
        pc.env.insert("KDE_SESSION_VERSION".into(), version.into());
        let row = Walk::new(pc).row(PageId::YourPc, "pc.desktop");
        (row.name, row.why)
    };
    assert_eq!(on("6"), on("7"));
    let (name, why) = on("5");
    assert_eq!(name, "KDE Plasma 5");
    assert!(why.contains("Plasma 6 or newer"), "{why}");
}

#[test]
fn the_sound_tools_row_says_ready_once() {
    let mut w = Walk::new(demo::done());
    let row = w.row(PageId::Extras, "x.sound");
    assert_eq!(row.why, "For the volume controls and screenshots.");
}

#[test]
fn skipping_recording_means_nothing_is_recorded() {
    // switched on, then skipped
    let mut t = Walk::new(demo::fresh());
    t.w.act(Action::Go(PageId::Recording));
    t.w.act(Action::Switch("record".into(), true));
    t.w.act(Action::Skip);
    let config = || t.pc.text(CONFIG).unwrap_or_default();
    assert!(!config().contains("share_recording"), "{}", config());
    t.w.act(Action::Go(PageId::Finish));
    t.w.act(Action::OpenFoyer);
    assert!(!config().contains("share_recording"), "{}", config());
}

#[test]
fn a_screen_unplugged_since_is_not_written() {
    let mut t = Walk::new(demo::done());
    let before = t.pc.text(CONFIG);
    t.w.act(Action::Go(PageId::Behave));
    t.w.act(Action::Pick("screen".into(), 1));
    t.pc.delete("/sys/class/drm/card1-DP-1");
    t.look();
    t.w.act(Action::Next);
    assert_eq!(t.pc.text(CONFIG), before);
}

#[test]
fn a_part_that_is_there_cannot_be_skipped() {
    // "Foyer will not record anything" and the like would not be true then
    let mut t = Walk::new(demo::done());
    for id in [
        PageId::Recording,
        PageId::PresentMon,
        PageId::ScsKiller,
        PageId::SteamAddon,
    ] {
        assert!(!t.page(id).footer.skip, "{id:?}");
    }
    assert!(Walk::new(demo::fresh()).page(PageId::Recording).footer.skip);
}

#[test]
fn only_what_is_installed_can_be_opened() {
    for pc in [demo::fresh(), demo::half(), demo::gnome(), demo::ubuntu()] {
        let mut t = Walk::new(pc);
        for id in PAGES {
            for r in rows(&t.page(id)) {
                let opens = r
                    .buttons
                    .iter()
                    .any(|b| matches!(b.action, Action::Start(_)));
                assert!(!(opens && r.state == State::Waiting), "{}", r.id);
            }
        }
    }
}

#[test]
fn the_terminal_names_the_button_that_is_there() {
    let mut t = Walk::new(demo::fresh());
    for id in PAGES {
        let label = t.page(id).footer.primary.label;
        let text = t.w.terminal().text;
        for words in ["Install all missing", "Install"] {
            if text.contains(&format!("Press Run or {words}.")) {
                assert_eq!(label, words, "{id:?}");
            }
        }
    }
}

#[test]
fn the_last_page_tells_presentmon_from_the_add_on() {
    let mut t = Walk::new(demo::fresh());
    assert!(t.find(PageId::Finish, "end.pm").is_some());
    let mut facts = Facts::gather(t.pc.as_ref());
    facts.programs.presentmon = true;
    facts.programs.presentmon_layer = true;
    t.w.facts(facts);
    assert_eq!(t.row(PageId::PresentMon, "pm.ours").state, State::Ready);
    assert!(t.find(PageId::Finish, "end.pm").is_none());
    assert!(t.find(PageId::Finish, "end.addon").is_some());
}

#[test]
fn an_unreadable_controller_is_named_on_the_last_page() {
    let pc = demo::done();
    let facts = {
        let mut f = Facts::gather(&pc);
        assert!(!f.pads.names.is_empty());
        f.pads.readable = false;
        f
    };
    let mut w = Wizard::new(Arc::new(pc));
    w.facts(facts);
    w.act(Action::Go(PageId::Finish));
    let view = w.view();
    assert_eq!(view.title, "Almost ready to play");
    assert!(rows(&view).iter().any(|r| r.id == "end.pads"));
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
}

/// The add-on's starter tells itself by its first comment, which once was looked for in other words: the wizard then
/// offered to rename it away.
#[test]
fn the_artwork_add_on_hides_no_lutris() {
    let mut walk = Walk::new(demo::done());
    assert!(walk.find(PageId::Lutris, "lutris.hidden").is_none());
    assert_eq!(walk.row(PageId::Extras, "x.covers").state, State::Ready);
    // what its uninstaller leaves behind
    walk.pc.file(
        ".local/bin/lutris",
        "#!/bin/sh\n# lutris-steamgrid wrapper (pass-through kept for Steam shortcuts)\nexec /usr/bin/lutris \"$@\"\n",
    );
    walk.look();
    assert!(walk.find(PageId::Lutris, "lutris.hidden").is_none());
    assert_ne!(walk.row(PageId::Extras, "x.covers").state, State::Ready);
}

#[test]
fn steam_is_found_where_debian_puts_it() {
    let pc = demo::ubuntu();
    pc.program(&["steam"]);
    pc.file(".steam/steam/steamapps/appmanifest_1.acf", "");
    pc.file(
        ".steam/steam/config/loginusers.vdf",
        "\"AccountName\"  \"player\"\n",
    );
    let row = Walk::new(pc).row(PageId::Steam, "steam.steam");
    assert_eq!(row.state, State::Ready, "{row:?}");
}

/// An older NVIDIA branch has a 32-bit package of its own; the usual one would want to take the driver away.
#[test]
fn an_older_nvidia_driver_gets_its_own_32_bit_part() {
    let pc = demo::fresh();
    pc.package(&["nvidia-470xx-utils 470.256.02-1"]);
    pc.answer("checkupdates", 2, "");
    let mut walk = Walk::new(pc);
    let line = walk.line(PageId::YourPc, "pc.nvidia");
    assert!(line.starts_with("sudo pacman -S "), "{line}");
    assert!(line.ends_with(" lib32-nvidia-470xx-utils"), "{line}");
    // Arch has it in the community's lists only
    walk.pc
        .file("/etc/os-release", "PRETTY_NAME=\"Arch Linux\"\nID=arch\n");
    walk.look();
    let line = walk.line(PageId::YourPc, "pc.nvidia");
    assert!(line.starts_with("paru -S "), "{line}");
    assert!(line.ends_with(" lib32-nvidia-470xx-utils"), "{line}");
}

#[test]
fn a_left_over_lock_is_a_row_and_a_busy_one_is_not() {
    let pc = demo::half();
    pc.file("/var/lib/pacman/db.lck", "");
    pc.file("/proc/1/cmdline", "/sbin/init\0");
    let mut walk = Walk::new(pc);
    let lock = walk.row(PageId::YourPc, "pc.lock");
    assert_eq!(lock.state, State::Missing);
    assert_eq!(
        lock.command.as_deref(),
        Some("sudo rm /var/lib/pacman/db.lck")
    );
    // nothing is installed over it, the update included
    assert_eq!(walk.row(PageId::YourPc, "pc.updates").state, State::Waiting);
    assert_eq!(walk.row(PageId::Lutris, "lutris.ours").command, None);
    let fx = walk.w.act(Action::Go(PageId::YourPc));
    assert!(fx.is_empty(), "{fx:?}");
    let fx = walk.w.act(Action::RunAll);
    assert!(
        fx.contains(&Effect::Feed("sudo rm /var/lib/pacman/db.lck".into())),
        "{fx:?}"
    );

    // another package program is at work: nothing to clean up
    let pc = demo::half();
    pc.file("/var/lib/pacman/db.lck", "");
    pc.file("/proc/1/cmdline", "/sbin/init\0");
    pc.file("/proc/77/cmdline", "pacman\0-Syu\0");
    let mut walk = Walk::new(pc);
    assert!(walk.find(PageId::YourPc, "pc.lock").is_none());

    // a system that hides other users' processes: nobody can say that none runs
    let pc = demo::half();
    pc.file("/var/lib/pacman/db.lck", "");
    let mut walk = Walk::new(pc);
    assert!(walk.find(PageId::YourPc, "pc.lock").is_none());
}

#[test]
fn a_pc_without_sudo_or_rights_is_told_so() {
    let pc = demo::half();
    pc.no_program(&["sudo"]);
    let mut walk = Walk::new(pc);
    let row = walk.row(PageId::YourPc, "pc.sudo");
    assert_eq!((row.state, row.word.as_str()), (State::Hand, "Missing"));
    assert!(row.why.contains("As root"), "{}", row.why);
    assert!(
        walk.row(PageId::Finish, "end.missing").why.contains("sudo"),
        "the last page names it"
    );

    let pc = demo::half();
    pc.answer("id -nG", 0, "tester video\n");
    let mut walk = Walk::new(pc);
    let row = walk.row(PageId::YourPc, "pc.sudo");
    assert_eq!(row.state, State::Hand);
    assert!(row.why.contains("group wheel"), "{}", row.why);

    let pc = demo::half();
    pc.answer("id -nG", 0, "tester wheel\n");
    assert!(Walk::new(pc).find(PageId::YourPc, "pc.sudo").is_none());
}

#[test]
fn nothing_is_installed_on_a_pc_nobody_knows_to_be_up_to_date() {
    let pc = demo::half();
    pc.no_answer("checkupdates");
    let mut walk = Walk::new(pc);
    let row = walk.row(PageId::YourPc, "pc.updates");
    assert_eq!(
        (row.state, row.word.as_str()),
        (State::Missing, "Not checked")
    );
    let lutris = walk.row(PageId::Lutris, "lutris.ours");
    assert_eq!(
        (lutris.state, lutris.word.as_str()),
        (State::Waiting, "Waiting for System updates")
    );
    // updated from here: that counts, also where nobody can check
    walk.page(PageId::YourPc);
    walk.w.act(Action::RunAll);
    walk.w.ended(0);
    walk.look();
    assert_eq!(walk.row(PageId::YourPc, "pc.updates").state, State::Ready);
    assert!(
        walk.line(PageId::Lutris, "lutris.ours")
            .starts_with("sudo pacman -U")
    );
}

#[test]
fn packages_the_user_holds_back_are_no_updates() {
    let pc = demo::half();
    pc.answer(
        "checkupdates",
        0,
        "linux 6.1-1 -> 6.2-1 [ignored]\nnvidia-utils 1-1 -> 2-1 [ignored]\n",
    );
    let mut walk = Walk::new(pc);
    assert_eq!(walk.row(PageId::YourPc, "pc.updates").state, State::Ready);
}
