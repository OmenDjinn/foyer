//! The second review: one test for each change, on made-up PCs.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use lco_setup::demo::{self, Fake};
use lco_setup::facts::Facts;
use lco_setup::model::*;
use lco_setup::wizard::Wizard;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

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
    /// Presses "Install all missing" on a page: the line typed.
    fn install(&mut self, page: PageId) -> String {
        self.page(page);
        let fx = self.w.act(Action::RunAll);
        fx.iter()
            .find_map(|e| match e {
                Effect::Feed(l) => Some(l.clone()),
                _ => None,
            })
            .expect("nothing was typed")
    }
    /// The line ends with `code`, after the terminal printed `said`.
    fn end(&mut self, line: &str, code: i32, said: &str) {
        self.w.ended(code);
        self.w
            .printed(&format!("Checked your PC\n$ {line}\n{said}\n$"));
        self.look();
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

/// A PC whose user is `kim`, in the groups given.
fn kim(groups: &str) -> Fake {
    let pc = demo::fresh();
    pc.answer("id -un", 0, "kim\n");
    pc.answer("id -nG", 0, groups);
    pc
}

// 1: administrator rights

#[test]
fn without_sudo_every_step_is_on_a_line_to_copy() {
    let pc = kim("kim users");
    pc.no_program(&["sudo"]);
    let row = Walk::new(pc).row(PageId::YourPc, "pc.sudo");
    assert_eq!(
        row.command.as_deref(),
        Some("su - -c \"pacman -S --needed sudo && usermod -aG wheel kim && EDITOR=nano visudo\"")
    );
    assert!(row.copy_only);
    assert!(row.why.contains("%wheel ALL=(ALL:ALL) ALL"), "{}", row.why);
    assert!(row.why.contains("sign out"), "{}", row.why);
    assert!(!row.why.contains("looks after"), "{}", row.why);
}

#[test]
fn somebody_in_wheel_only_gets_the_visudo_step() {
    let pc = kim("kim wheel");
    pc.no_program(&["sudo"]);
    let row = Walk::new(pc).row(PageId::YourPc, "pc.sudo");
    assert_eq!(
        row.command.as_deref(),
        Some("su - -c \"pacman -S --needed sudo && EDITOR=nano visudo\"")
    );
}

#[test]
fn a_refusal_by_sudo_says_what_to_type_and_page_1_keeps_the_line() {
    let pc = kim("kim wheel");
    pc.up_to_date();
    let mut walk = Walk::new(pc);
    assert!(walk.find(PageId::YourPc, "pc.sudo").is_none());
    let line = walk.install(PageId::Lutris);
    walk.end(&line, 1, "kim is not in the sudoers file.");
    let said = walk.w.terminal().text;
    assert!(said.contains("EDITOR=nano visudo"), "{said}");
    assert!(!said.contains("looks after"), "{said}");
    let row = walk.row(PageId::YourPc, "pc.sudo");
    assert_eq!(
        row.command.as_deref(),
        Some("su - -c \"EDITOR=nano visudo\"")
    );
    assert!(row.copy_only);
}

// 2 and 3: waiting updates, and a program that cannot start

fn text(view: &PageView) -> String {
    format!("{view:?}")
}

#[test]
fn waiting_updates_alone_do_not_hold_setup_back() {
    let pc = demo::done();
    pc.answer("checkupdates", 0, "linux 1 -> 2\nmesa 1 -> 2\n");
    let mut walk = Walk::new(pc);
    assert_eq!(walk.row(PageId::YourPc, "pc.updates").word, "2 waiting");
    let view = walk.page(PageId::Finish);
    assert_ne!(view.title, "Not ready yet");
    assert!(walk.find(PageId::Finish, "end.missing").is_none());
    assert!(text(&view).contains("System updates are waiting."));
    assert!(
        walk.pc
            .text(".local/share/lutris-console/setup-done")
            .is_some()
    );
}

#[test]
fn waiting_updates_count_while_something_is_to_be_installed() {
    let mut walk = Walk::new(demo::fresh());
    let why = walk.row(PageId::Finish, "end.missing").why;
    assert!(why.contains("System updates"), "{why}");
    assert!(!text(&walk.page(PageId::Finish)).contains("are waiting."));
}

#[test]
fn a_program_that_cannot_be_helped_by_updates_says_what_is_lost() {
    let recorder = "/usr/lib/lutris-console/gsr/gpu-screen-recorder";
    let pc = demo::done();
    pc.answer(&format!("{recorder} --version"), 127, "");
    let mut walk = Walk::new(pc);
    let row = walk.row(PageId::Recording, "record.ours");
    assert_eq!(row.word, "Does not start");
    assert!(row.why.contains("Foyer works without it"), "{}", row.why);
    assert!(row.why.contains("nothing is recorded"), "{}", row.why);
    assert!(!row.why.contains("System updates"), "{}", row.why);
}

// 4 and 5: an upgrade done elsewhere, and page 1's own words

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

/// `checkupdates` is not there, and pacman's log ends with an upgrade `hours` ago.
fn upgraded(hours: u64, end: &str) -> Walk {
    let pc = demo::done();
    pc.no_program(&["checkupdates"]);
    pc.no_answer("checkupdates");
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    let at = stamp(now.as_secs() - hours * 3600);
    pc.file(
        "/var/log/pacman.log",
        &format!("[{at}] [PACMAN] starting full system upgrade\n[{at}] {end}\n"),
    );
    Walk::new(pc)
}

#[test]
fn a_full_upgrade_in_pacmans_log_counts() {
    let mut walk = upgraded(2, "[ALPM] transaction completed");
    assert!(
        walk.find(PageId::YourPc, "pc.updates")
            .is_some_and(|r| r.state == State::Ready)
    );
    for (hours, end) in [(30, "[ALPM] transaction completed"), (2, "[ALPM] error")] {
        let why = upgraded(hours, end).row(PageId::YourPc, "pc.updates").why;
        assert!(why.contains("nothing was new"), "{why}");
    }
}

#[test]
fn page_1_does_not_say_ready_while_the_rights_row_warns() {
    let pc = demo::done();
    pc.answer("id -nG", 0, "kim video\n");
    let view = Walk::new(pc).page(PageId::YourPc);
    assert!(!view.lead.contains("is ready"), "{}", view.lead);
}

#[test]
fn a_lutris_row_waiting_for_page_1_leads_there() {
    let mut walk = Walk::new(demo::fresh());
    let waiting: Vec<RowView> = rows(&walk.page(PageId::Lutris))
        .into_iter()
        .filter(|r| r.word.contains("System updates"))
        .collect();
    assert!(!waiting.is_empty());
    for row in waiting {
        let go = Action::Go(PageId::YourPc);
        assert!(row.buttons.iter().any(|b| b.action == go), "{row:?}");
    }
}

// 6: lines that point into the mounted image

#[test]
fn keep_foyer_runs_the_file_itself() {
    let row = Walk::new(demo::fresh()).row(PageId::Finish, "end.keep");
    let line = row.command.expect("no line");
    assert!(line.ends_with("Foyer.AppImage --install"), "{line}");
    assert!(!line.contains(".mount_"), "{line}");
}

#[test]
fn a_line_out_of_the_image_has_no_copy() {
    let row = Walk::new(demo::fresh()).row(PageId::ScsKiller, "scsk.ours");
    assert!(row.command.is_some() && row.no_copy, "{row:?}");
}

// 7: the Intel video driver

/// A made-up PC with an Intel chip as its only graphics.
fn only_intel() -> Fake {
    let pc = demo::fresh();
    pc.up_to_date();
    pc.file("/sys/class/drm/card1/device/vendor", "0x8086\n");
    pc
}

#[test]
fn with_only_intel_the_driver_is_needed_and_the_test_waits_for_it() {
    let mut walk = Walk::new(only_intel());
    let driver = walk.row(PageId::Recording, "record.intel");
    assert!(driver.why.contains("2015 and newer"), "{}", driver.why);
    let line = walk.install(PageId::Recording);
    assert!(line.contains("intel-media-driver"), "{line}");
    let test = walk.row(PageId::Recording, "record.test");
    assert!(test.word.contains("Waiting"), "{test:?}");
}

#[test]
fn beside_another_card_the_intel_driver_is_optional() {
    let pc = demo::done();
    pc.file("/sys/class/drm/card2/device/vendor", "0x8086\n");
    pc.file("/sys/class/drm/card2/device/class", "0x030000\n");
    let mut walk = Walk::new(pc);
    let driver = walk.row(PageId::Recording, "record.intel");
    assert_eq!(driver.state, State::Optional, "{driver:?}");
    assert!(driver.why.starts_with("Needed only when"), "{}", driver.why);
    assert!(walk.find(PageId::Finish, "end.record").is_none());
}

// 8: the test tool of PresentMon

#[test]
fn vulkan_tools_is_a_row_of_its_own_and_the_test_has_no_sudo() {
    let pc = demo::done();
    pc.no_program(&["vkcube"]);
    pc.delete(".cache/foyer-setup/presentmon.csv");
    let mut walk = Walk::new(pc);
    let tools = walk.row(PageId::PresentMon, "pm.tools");
    assert_eq!(
        tools.command.as_deref(),
        Some("sudo pacman -S --needed vulkan-tools")
    );
    let test = walk.row(PageId::PresentMon, "pm.test");
    assert!(test.command.is_none_or(|c| !c.contains("sudo")));
}

// 9: not Arch

/// Kubuntu with every part there but Lutris not opened yet: nothing to install, one thing to do.
#[test]
fn off_arch_what_can_be_done_by_hand_is_not_unsupported() {
    let pc = demo::ubuntu();
    pc.delete(".local/share/lutris/pga.db");
    let mut walk = Walk::new(pc);
    let view = text(&walk.page(PageId::Finish));
    assert!(view.contains("Not ready yet"), "{view}");
    assert!(view.contains("Still to do by hand: "), "{view}");
    assert!(!view.contains("Not supported here yet"), "{view}");
}

#[test]
fn off_arch_without_a_recorder_the_switch_is_off_and_says_why() {
    let pc = demo::ubuntu();
    let view = text(&Walk::new(pc).page(PageId::Recording));
    assert!(view.contains("There is no recorder here"), "{view}");
    assert!(view.contains("enabled: false"), "{view}");
}

#[test]
fn the_foot_names_the_button_only_where_there_is_one() {
    let pc = demo::ubuntu();
    let mut walk = Walk::new(pc);
    walk.page(PageId::YourPc);
    let foot = walk.w.terminal().text;
    assert!(!foot.contains("Install all missing"), "{foot}");
}

// 10: a config.toml that cannot be read

#[test]
fn a_config_that_cannot_be_read_is_said_once_and_can_be_left_out() {
    const PATH: &str = "~/.config/lutris-console/config.toml";
    let pc = demo::done();
    pc.file(".config/lutris-console/config.toml", "not toml [");
    let mut walk = Walk::new(pc);
    walk.page(PageId::Behave);
    let foot = walk.w.terminal().text;
    assert!(foot.starts_with("Not saved: "), "{foot}");
    assert!(foot.contains(PATH), "{foot}");

    walk.w.act(Action::Switch("focus".into(), false));
    let first = format!("{:?}", walk.w.act(Action::Next));
    assert!(first.contains(PATH), "{first}");
    walk.page(PageId::Behave);
    let again = format!("{:?}", walk.w.act(Action::Next));
    assert!(!again.contains("Toast"), "{again}");
    let rail = format!("{:?}", walk.w.spine());
    let end = text(&walk.page(PageId::Finish));
    assert!(end.contains("Leave them out"), "{end}");
    assert!(rail.contains("page: Behave, mark: Number"), "{rail}");

    walk.w.act(Action::LeaveOut);
    let open = format!("{:?}", walk.w.act(Action::OpenFoyer));
    assert!(!open.contains("Not saved"), "{open}");
}

// 13: a 404 that pacman got past

#[test]
fn a_404_that_pacman_got_past_is_not_the_reason() {
    let mut walk = Walk::new(only_intel());
    let line = walk.install(PageId::Recording);
    let said = "error: failed retrieving file 'x' from mirror : The requested URL returned error: 404\n\
                (1/1) checking keys\n(1/1) checking integrity\n(1/1) loading files\n(1/1) checking conflicts\n\
                (1/1) installing aria2\nerror: a hook did not run";
    walk.end(&line, 1, said);
    let foot = format!("{:?}", walk.w.terminal());
    assert!(!foot.contains("no longer there"), "{foot}");
}
