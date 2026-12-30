//! Graphics cards nothing runs, what counts as an update, what holds Finish back: on made-up PCs.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use lco_setup::demo::{self, Fake};
use lco_setup::facts::Facts;
use lco_setup::host::{Host, Pc};
use lco_setup::model::*;
use lco_setup::wizard::Wizard;
use std::sync::Arc;

const LIBRARY: &str = "/usr/lib/libGLX_nvidia.so.0";
const RUNNING: &str = "/proc/driver/nvidia/version";
const STARTED: u64 = 1_700_000_000;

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
    fn look(&mut self) {
        let facts = Facts::gather(self.pc.as_ref());
        self.w.facts(facts);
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
    /// Installs our Lutris: the line ends with `code`, after the terminal printed `said`.
    fn install_lutris(&mut self, code: i32, said: &str) {
        self.page(PageId::Lutris);
        let typed = self.w.act(Action::RunAll);
        let line = typed.iter().find_map(|e| match e {
            Effect::Feed(l) => Some(l.clone()),
            _ => None,
        });
        self.w.ended(code);
        self.w.printed(&format!(
            "$ {}\n{said}\n$",
            line.expect("nothing was typed")
        ));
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

/// An NVIDIA card on the bus with nothing running it, so that the system shows no card at all.
fn idle_card(pc: &Fake, number: &str) {
    pc.delete("/sys/class/drm");
    pc.delete(RUNNING);
    let at = "/sys/bus/pci/devices/0000:01:00.0";
    pc.file(&format!("{at}/class"), "0x030000\n");
    pc.file(&format!("{at}/vendor"), "0x10de\n");
    pc.file(&format!("{at}/device"), number);
    // its sound part
    pc.file("/sys/bus/pci/devices/0000:01:00.1/class", "0x040300\n");
    pc.file("/sys/bus/pci/devices/0000:01:00.1/vendor", "0x10de\n");
}

/// Plain Arch, up to date, with that card.
fn arch() -> Fake {
    let pc = demo::done();
    pc.file("/etc/os-release", "NAME=\"Arch Linux\"\nID=arch\n");
    pc.file("/usr/lib/modules/6.0.0/pkgbase", "linux-zen\n");
    pc.file("/proc/stat", &format!("cpu 1 2\nbtime {STARTED}\n"));
    idle_card(&pc, "0x2c05\n");
    pc
}

fn installed_at(pc: &Fake, package: &str, seconds: u64) {
    pc.file(
        &format!("/var/lib/pacman/local/{package}/desc"),
        &format!("%NAME%\nx\n\n%INSTALLDATE%\n{seconds}\n\n%PACKAGER%\nx\n"),
    );
}

#[test]
fn a_card_without_any_driver_is_seen_on_the_bus() {
    let pc = arch();
    pc.delete(LIBRARY);
    let mut walk = Walk::new(pc);
    let row = walk.row(PageId::YourPc, "pc.nvidia");
    assert_eq!(row.word, "By hand");
    assert!(row.why.contains("nvidia-open-dkms, linux-zen-headers"));
    let lead = walk.page(PageId::YourPc).lead;
    assert!(!lead.contains("is ready"), "{lead}");
}

#[test]
fn a_card_given_to_a_virtual_machine_is_not_this_systems() {
    for driver in ["vfio-pci", "pci-stub"] {
        let pc = arch();
        pc.delete(LIBRARY);
        pc.file(&format!("/sys/bus/pci/drivers/{driver}/0000:01:00.0"), "");
        let mut walk = Walk::new(pc);
        assert!(walk.find(PageId::YourPc, "pc.nvidia").is_none(), "{driver}");
    }
}

#[test]
fn a_driver_that_does_not_run_after_a_restart_is_said() {
    let pc = arch();
    installed_at(&pc, "nvidia-utils-595.80-1", STARTED - 60);
    let mut walk = Walk::new(pc);
    let row = walk.row(PageId::YourPc, "pc.nvidia");
    assert_eq!(row.word, "By hand");
    assert!(
        row.why.starts_with("It is installed but does not run."),
        "{}",
        row.why
    );
    assert!(row.why.contains("linux-zen-headers"), "{}", row.why);
    assert!(
        walk.find(PageId::Finish, "end.restart").is_none(),
        "one more restart changes nothing"
    );
}

#[test]
fn a_driver_that_just_came_only_wants_a_restart() {
    // the driver itself, or the headers it was waiting for
    for fresh in ["nvidia-utils-595.80-1", "linux-zen-headers-6.0.0-1"] {
        let pc = arch();
        installed_at(&pc, "nvidia-utils-595.80-1", STARTED - 60);
        installed_at(&pc, fresh, STARTED + 60);
        let mut walk = Walk::new(pc);
        assert_eq!(
            walk.row(PageId::YourPc, "pc.nvidia").state,
            State::Ready,
            "{fresh}"
        );
        assert!(
            walk.find(PageId::Finish, "end.restart").is_some(),
            "{fresh}"
        );
    }
}

#[test]
fn a_laptops_sleeping_card_is_optional() {
    let pc = arch();
    installed_at(&pc, "nvidia-utils-595.80-1", STARTED - 60);
    pc.file("/sys/class/drm/card0/device/vendor", "0x8086\n");
    pc.file("/usr/lib/libvulkan_intel.so", "");
    pc.file("/usr/lib32/libvulkan_intel.so", "");
    let mut walk = Walk::new(pc);
    let row = walk.row(PageId::YourPc, "pc.nvidia");
    assert_eq!(row.word, "Optional");
    assert!(row.why.contains("other graphics chip"), "{}", row.why);
    // and the Intel chip is the one that records
    let row = walk.row(PageId::Recording, "record.intel");
    assert_eq!(row.word, "Needed to record");
}

#[test]
fn no_known_card_at_all_is_said() {
    let pc = demo::done();
    pc.delete("/sys/class/drm");
    let row = Walk::new(pc).row(PageId::YourPc, "pc.graphics");
    assert_eq!(row.word, "Not found");
    let mut walk = Walk::new(demo::done());
    assert!(walk.find(PageId::YourPc, "pc.graphics").is_none());
}

#[test]
fn an_upgrade_that_was_called_off_does_not_count_for_a_later_install() {
    let row = |log: &str| {
        let pc = demo::done();
        pc.no_program(&["checkupdates"]);
        pc.no_answer("checkupdates");
        pc.file("/var/log/pacman.log", log);
        Walk::new(pc).row(PageId::YourPc, "pc.updates")
    };
    // far ahead, so that it is within the last day on any day
    let at = "[2999-01-01T10:00:00+0000]";
    let up = format!(
        "{at} [PACMAN] Running 'pacman -Syu'\n{at} [PACMAN] starting full system upgrade\n"
    );
    let done = format!("{at} [ALPM] transaction started\n{at} [ALPM] transaction completed\n");
    let other = format!("{at} [PACMAN] Running 'pacman -S mpv'\n{done}");
    assert_eq!(row(&format!("{up}{done}{other}")).state, State::Ready);
    assert_ne!(row(&format!("{up}{other}")).state, State::Ready);
}

#[test]
fn a_presentmon_that_is_not_ours_is_not_called_ours() {
    let pc = demo::done();
    pc.delete("/var/lib/pacman/local/foyer-presentmon-0.1.0-2");
    let mut walk = Walk::new(pc);
    // one built by the user, in no package
    assert_eq!(walk.row(PageId::PresentMon, "pm.ours").state, State::Ready);
    walk.pc.package(&["presentmon-linux 0.1.0-1"]);
    walk.look();
    let row = walk.row(PageId::PresentMon, "pm.ours");
    assert_ne!(row.state, State::Ready);
    assert!(row.why.contains("remove presentmon-linux"), "{}", row.why);
}

/// An update of Foyer does not bring its packages: that is for the wizard. So it must not call an older one ready because it runs.
#[test]
fn an_older_package_of_ours_is_offered_again() {
    let of = [
        (
            PageId::Recording,
            "record.ours",
            "foyer-recorder",
            "6.2.2-3",
        ),
        (PageId::Extras, "x.aria2", "foyer-aria2", "1.37.0-2"),
        (
            PageId::Saves,
            "saves.ludusavi",
            "foyer-ludusavi",
            "0.32.2-1",
        ),
        (PageId::Extras, "x.covers", "foyer-steamgrid", "0.3.0-4"),
        (PageId::PresentMon, "pm.ours", "foyer-presentmon", "0.1.0-2"),
        (PageId::Lutris, "lutris.ours", "foyer-lutris", "0.5.23-3"),
        (
            PageId::Controllers,
            "pads.inputplumber",
            "foyer-inputplumber",
            "0.85.0-3",
        ),
    ];
    for (page, id, name, now) in of {
        let mut walk = Walk::new(demo::done());
        assert_eq!(walk.row(page, id).state, State::Ready, "{name} {now}");
        let (version, release) = now.rsplit_once('-').unwrap();
        let before = release.parse::<u32>().unwrap() - 1;
        let before = format!("{version}-{before}");
        walk.pc.behind(name, now, &before);
        walk.look();
        let row = walk.row(page, id);
        assert_ne!(row.state, State::Ready, "{name} {before}");
        let line = row.command.unwrap_or_default();
        assert!(line.contains("pacman -U"), "{name}: {line}");
        assert!(line.contains(&format!("{name}-{now}")), "{name}: {line}");
        // and one that is newer than ours is left alone
        walk.pc.behind(name, &before, &format!("{version}-99"));
        walk.look();
        assert_eq!(walk.row(page, id).state, State::Ready, "{name} -99");
    }
}

/// A PC whose user `kim` is in the groups given, without nano.
fn without_nano(groups: &str) -> Fake {
    let pc = demo::fresh();
    pc.answer("id -un", 0, "kim\n");
    pc.answer("id -nG", 0, groups);
    pc.delete("/var/lib/pacman/local/nano-8.7-1/desc");
    pc
}

#[test]
fn the_line_for_administrator_rights_brings_the_editor_it_opens() {
    let line = |pc: Fake| Walk::new(pc).row(PageId::YourPc, "pc.sudo");
    let row = line(without_nano("kim users"));
    assert_eq!(
        row.command.as_deref(),
        Some("su - -c \"pacman -S --needed nano && usermod -aG wheel kim && EDITOR=nano visudo\"")
    );
    assert!(row.why.contains("installs nano, adds you"), "{}", row.why);
    let pc = without_nano("kim users");
    pc.no_program(&["sudo"]);
    let row = line(pc);
    assert_eq!(
        row.command.as_deref(),
        Some(
            "su - -c \"pacman -S --needed sudo nano && usermod -aG wheel kim && EDITOR=nano visudo\""
        )
    );
}

// what holds Finish back

fn missing(walk: &mut Walk) -> Vec<String> {
    let rows = rows(&walk.page(PageId::Finish)).into_iter();
    rows.filter(|r| r.id == "end.missing")
        .map(|r| r.why)
        .collect()
}

#[test]
fn opening_lutris_once_needs_no_updates_first() {
    let pc = demo::done();
    pc.answer("checkupdates", 0, "linux 1 -> 2\n");
    pc.delete(".local/share/lutris/pga.db");
    let mut walk = Walk::new(pc);
    assert_eq!(missing(&mut walk), ["Missing: Open Lutris once."]);
    let view = format!("{:?}", walk.page(PageId::Finish));
    assert!(view.contains("System updates are waiting."), "{view}");
}

#[test]
fn a_pc_that_has_everything_needs_no_sudo() {
    let pc = demo::done();
    pc.no_program(&["sudo"]);
    assert!(missing(&mut Walk::new(pc)).is_empty());
    let pc = demo::fresh();
    pc.no_program(&["sudo"]);
    let why = missing(&mut Walk::new(pc)).join(" ");
    assert!(why.contains("sudo"), "{why}");
}

#[test]
fn off_arch_the_foot_of_the_lutris_page_says_what_is_missing() {
    let foot = |version: &str, opened: bool| {
        let pc = demo::ubuntu();
        pc.program(&["lutris"]);
        pc.answer("lutris --version", 0, &format!("lutris-{version}\n"));
        if opened {
            pc.file(".local/share/lutris/pga.db", "");
        }
        Walk::new(pc).page(PageId::Lutris).footer.note
    };
    assert_eq!(foot("0.5.23", true), "");
    assert_eq!(
        foot("0.5.23", false),
        "Foyer shows no games until Lutris has been opened once."
    );
    let why = foot("0.5.14", true);
    assert!(why.ends_with("0.5.17 or newer is there."), "{why}");
}

// what the terminal said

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

/// A PC with everything on page 1 done and nothing after it.
fn page_1_done() -> Fake {
    let pc = demo::fresh();
    pc.answer("id -un", 0, "kim\n");
    pc.answer("id -nG", 0, "kim wheel\n");
    pc.up_to_date();
    pc
}

#[test]
fn a_conflict_after_a_404_is_not_called_a_missing_download() {
    for (said, gone) in [(CONFLICT, false), (GONE, true)] {
        let mut walk = Walk::new(page_1_done());
        walk.install_lutris(1, said);
        let foot = format!("{:?}", walk.w.terminal());
        assert_eq!(foot.contains("no longer there"), gone, "{foot}");
    }
}

#[test]
fn once_sudo_works_page_1_stops_warning() {
    const REFUSED: &str = "kim is not in the sudoers file.";
    let mut walk = Walk::new(page_1_done());
    walk.install_lutris(1, REFUSED);
    assert!(walk.find(PageId::YourPc, "pc.sudo").is_some());
    // the user let sudo in, and the next command got through
    walk.install_lutris(0, "");
    assert!(walk.find(PageId::YourPc, "pc.sudo").is_none());

    walk.install_lutris(1, REFUSED);
    walk.w.act(Action::Check);
    walk.look();
    assert!(walk.find(PageId::YourPc, "pc.sudo").is_none());
}

// one word, and the end of a long file

#[test]
fn the_only_card_being_intel_its_driver_is_not_called_optional() {
    let pc = demo::fresh();
    pc.up_to_date();
    pc.file("/sys/class/drm/card1/device/vendor", "0x8086\n");
    let row = Walk::new(pc).row(PageId::Recording, "record.intel");
    assert_eq!(row.word, "Needed to record");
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
