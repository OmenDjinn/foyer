//! Part A of the fixes: the PC, Lutris, Steam and controllers, on made-up PCs.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use lco_setup::demo::{self, Fake};
use lco_setup::facts::Facts;
use lco_setup::model::*;
use lco_setup::wizard::Wizard;
use std::sync::Arc;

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

fn text(view: &PageView) -> String {
    format!("{view:?}")
}

fn words(view: &PageView) -> String {
    let mut out = format!("{} {} {:?}", view.title, view.lead, view.notes);
    for i in items(view) {
        match i {
            Item::Row(r) => {
                out += &format!("\n{} | {} | {} {:?}", r.name, r.why, r.word, r.command)
            }
            Item::Text(t) => out += &format!("\n{t}"),
            _ => {}
        }
    }
    out
}

/// Ubuntu with a Lutris on PATH that says this version.
fn ubuntu_with(version: &str) -> Fake {
    let pc = demo::ubuntu();
    pc.program(&["lutris"]);
    pc.answer("lutris --version", 0, &format!("lutris-{version}\n"));
    pc
}

// 1
#[test]
fn off_arch_lutris_page_says_what_to_install_without_commands() {
    let mut w = Walk::new(demo::ubuntu());
    let row = w.row(PageId::Lutris, "lutris.system");
    assert_eq!(row.word, "Missing");
    assert!(
        row.why.contains("0.5.17") && row.why.contains("software app"),
        "{}",
        row.why
    );
    let page = w.page(PageId::Lutris);
    let said = words(&page);
    for bad in ["pacman", "umu", "sudo", "Only on Arch"] {
        assert!(!said.contains(bad), "{bad}: {said}");
    }
    // Foyer's own parts go into the home folder, on every system
    let foyer = |c: &String| c.contains("--components install ");
    assert!(rows(&page).iter().flat_map(|r| &r.command).all(foyer));
    assert_eq!(
        w.row(PageId::Lutris, "lutris.ours").word,
        "Waiting for Lutris"
    );
    let row = w.row(PageId::Lutris, "pads.inputplumber");
    assert_eq!(row.word, "Not on this system yet");
    let uses = w.row(PageId::Lutris, "lutris.uses");
    for name in ["ffmpeg", "mpv", "yt-dlp", "bubblewrap"] {
        assert!(uses.why.contains(name), "{}", uses.why);
    }
}

#[test]
fn off_arch_a_good_lutris_is_ready_and_nothing_required_is_missing() {
    let pc = ubuntu_with("0.5.19");
    pc.file(".local/share/lutris/pga.db", "x");
    pc.games_in_lutris(2);
    pc.program(&["ffmpeg", "mpv", "yt-dlp"]);
    pc.file("/usr/bin/bwrap", "");
    let mut w = Walk::new(pc);
    for id in ["lutris.system", "lutris.open", "lutris.uses"] {
        assert_eq!(w.row(PageId::Lutris, id).word, "Ready", "{id}");
    }
    assert!(w.find(PageId::Lutris, "lutris.games").is_none());
    assert!(!text(&w.page(PageId::Finish)).contains("Missing: "));
}

#[test]
fn off_arch_old_or_flatpak_lutris_is_not_enough() {
    let mut w = Walk::new(ubuntu_with("0.5.14"));
    let row = w.row(PageId::Lutris, "lutris.system");
    assert_eq!(row.word, "Too old");
    assert!(
        row.why.contains("0.5.14") && row.why.contains("0.5.17"),
        "{}",
        row.why
    );
    assert!(w.row(PageId::Lutris, "lutris.open").buttons.is_empty());

    let pc = demo::ubuntu();
    pc.file(".var/app/net.lutris.Lutris/data/x", "");
    let row = Walk::new(pc).row(PageId::Lutris, "lutris.system");
    assert_eq!(row.word, "Missing");
    assert!(row.why.contains("Flatpak"), "{}", row.why);
}

#[test]
fn off_arch_page_one_says_what_the_wizard_does_there() {
    let row = Walk::new(demo::ubuntu()).row(PageId::YourPc, "pc.system");
    assert_ne!(row.word, "Not supported yet");
    assert!(row.why.contains("tells you what to install"), "{}", row.why);
}

#[test]
fn off_arch_bluetooth_controllers_and_steam_have_a_next_step() {
    let pc = demo::ubuntu();
    pc.no_program(&["steam"]);
    let mut w = Walk::new(pc);
    let steam = w.row(PageId::Steam, "steam.steam");
    assert!(steam.why.contains("software app"), "{}", steam.why);
    assert!(!words(&w.page(PageId::Controllers)).contains("Only on Arch"));
}

// 2
#[test]
fn programs_and_millennium_are_seen_without_the_package_database() {
    let pc = demo::ubuntu();
    pc.program(&["yt-dlp", "wpctl", "spectacle"]);
    pc.file("/usr/lib/millennium/libmillennium_x86.so", "");
    let f = Facts::gather(&pc);
    assert!(f.programs.yt_dlp && f.programs.wpctl && f.programs.spectacle);
    assert!(f.addon.millennium);

    let mut w = Walk::new(pc);
    for id in ["x.ytdlp", "x.sound"] {
        let row = w.row(PageId::Extras, id);
        assert!(row.state == State::Ready, "{row:?}");
    }
}

#[test]
fn on_arch_a_yt_dlp_of_your_own_is_not_installed_again() {
    let pc = demo::fresh();
    pc.up_to_date();
    pc.answer("pacman -T", 127, "yt-dlp\nmpv\n");
    pc.program(&["yt-dlp"]);
    let line = Walk::new(pc).line(PageId::Lutris, "lutris.uses");
    assert!(line.contains("mpv") && !line.contains("yt-dlp"), "{line}");
}

// 3 and 4
fn card(device: &str) -> Fake {
    let pc = demo::fresh();
    pc.up_to_date();
    pc.delete("/usr/lib/libGLX_nvidia.so.0");
    pc.file("/sys/class/drm/card1/device/device", device);
    pc.file("/usr/lib/modules/6.0.0/pkgbase", "linux\n");
    pc.file("/etc/os-release", "NAME=\"Arch Linux\"\nID=arch\n");
    pc
}

#[test]
fn a_missing_nvidia_driver_names_the_packages() {
    let row = Walk::new(card("0x2484\n")).row(PageId::YourPc, "pc.nvidia");
    for word in ["nvidia-open,", "nvidia-utils", "lib32-nvidia-utils"] {
        assert!(row.why.contains(word), "{}", row.why);
    }
    assert!(row.command.is_none());
    assert!(
        row.buttons
            .iter()
            .any(|b| b.action == Action::OpenUrl("https://wiki.archlinux.org/title/NVIDIA".into()))
    );

    let pc = card("0x2484\n");
    pc.file("/usr/lib/modules/6.0.0/pkgbase", "linux-zen\n");
    let why = Walk::new(pc).row(PageId::YourPc, "pc.nvidia").why;
    assert!(
        why.contains("nvidia-open-dkms") && why.contains("linux-zen-headers"),
        "{why}"
    );

    let why = Walk::new(card("0x1b80\n"))
        .row(PageId::YourPc, "pc.nvidia")
        .why;
    assert!(
        why.contains("older") && !why.contains("nvidia-open"),
        "{why}"
    );

    let pc = card("0x2484\n");
    pc.file("/etc/os-release", "NAME=\"CachyOS\"\nID=cachyos\n");
    let why = Walk::new(pc).row(PageId::YourPc, "pc.nvidia").why;
    assert!(why.contains("chwd"), "{why}");
}

#[test]
fn a_second_complete_graphics_chip_makes_the_nvidia_driver_optional() {
    let pc = card("0x2484\n");
    let mut w = Walk::new(pc);
    assert_eq!(w.row(PageId::YourPc, "pc.nvidia").word, "By hand");
    assert_eq!(
        w.row(PageId::Steam, "steam.steam").word,
        "Waiting for the graphics driver"
    );

    let pc = card("0x2484\n");
    pc.file("/sys/class/drm/card0/device/vendor", "0x8086\n");
    pc.file("/usr/lib/libvulkan_intel.so", "");
    pc.file("/usr/lib32/libvulkan_intel.so", "");
    let mut w = Walk::new(pc);
    assert_eq!(w.row(PageId::YourPc, "pc.nvidia").word, "Optional");
    assert!(w.line(PageId::Steam, "steam.steam").contains("steam"));
}

// 5
#[test]
fn the_aur_helper_says_what_needs_it_and_can_be_built() {
    let pc = demo::gnome();
    pc.up_to_date();
    pc.no_program(&["paru"]);
    let mut w = Walk::new(pc);
    let row = w.row(PageId::YourPc, "pc.aur");
    for word in ["Steam add-on", "Brave", "controller", "NVIDIA"] {
        assert!(row.why.contains(word), "{}", row.why);
    }
    let line = row.command.unwrap();
    let base = line.find("base-devel git").expect("base-devel first");
    let build = line.find("makepkg -si").expect("makepkg");
    assert!(base < build);
    assert!(line.contains("mktemp -d") && line.contains("paru-bin"));
    assert!(line.contains("(d=") && line.ends_with(')'), "{line}");
    assert!(!line.contains("--noconfirm") && !line.contains("-Sy"));
    assert!(
        row.buttons
            .iter()
            .any(|b| matches!(b.action, Action::OpenUrl(_)))
    );
}

// 6
#[test]
fn steam_is_optional_and_can_be_skipped() {
    let mut w = Walk::new(demo::fresh());
    let page = w.page(PageId::Steam);
    assert!(page.kicker.ends_with(", optional"), "{}", page.kicker);
    assert!(page.footer.skip);
    w.w.act(Action::Skip);
    let page = w.w.view();
    assert_eq!(
        page.skipped.as_deref(),
        Some("Steam games cannot be played in Foyer.")
    );
}

#[test]
fn no_lutris_is_replaced_and_the_library_is_copied_where_there_is_one() {
    let page = Walk::new(demo::fresh()).page(PageId::Lutris);
    let changes = note(&page, "What changes");
    assert!(changes.starts_with("No Lutris is replaced."), "{changes}");
    assert!(!changes.contains("copy"), "{changes}");

    let page = Walk::new(demo::half()).page(PageId::Lutris);
    let changes = note(&page, "What changes");
    assert!(
        changes.contains("A copy of your library is saved first."),
        "{changes}"
    );
}

#[test]
fn lutris_git_is_treated_like_lutris() {
    let pc = demo::fresh();
    pc.up_to_date();
    pc.package(&["lutris-git 0.5.19.r1-1"]);
    let mut w = Walk::new(pc);
    assert_eq!(w.row(PageId::Lutris, "lutris.system").state, State::Ready);
    assert!(w.row(PageId::Lutris, "lutris.ours").command.is_some());
}

/// The normal service is the one thing that ours takes the place of.
#[test]
fn a_normal_inputplumber_is_replaced_and_that_is_said_before() {
    let mut w = Walk::new(demo::normal());
    let page = w.page(PageId::Lutris);
    assert!(note(&page, "Your InputPlumber").contains("answer y"));
    w.w.act(Action::Run("pads.inputplumber".into()));
    let asked = format!("{:?}", w.w.terminal());
    assert!(asked.contains("remove inputplumber"), "{asked}");
    // not where it is left out
    let mut w = Walk::new(demo::normal());
    w.page(PageId::Lutris);
    w.w.act(Action::Switch("ip".into(), false));
    let page = w.page(PageId::Lutris);
    assert!(note(&page, "Your InputPlumber").is_empty());
    assert!(w.find(PageId::Lutris, "pads.inputplumber").is_none());
}

// 8
#[test]
fn the_home_button_tip_is_a_text_not_a_row() {
    let mut w = Walk::new(demo::done());
    assert!(w.find(PageId::Steam, "steam.home").is_none());
    let page = w.page(PageId::Steam);
    assert!(
        items(&page)
            .iter()
            .any(|i| matches!(i, Item::Text(t) if t.contains("Home button")))
    );
}

// 9
#[test]
fn an_empty_library_says_how_games_get_in() {
    let pc = demo::done();
    pc.games_in_lutris(0);
    let mut w = Walk::new(pc);
    let row = w.row(PageId::Lutris, "lutris.games");
    assert_eq!(row.word, "Optional");
    assert!(
        row.why.contains('+') && row.why.contains("Reload"),
        "{}",
        row.why
    );
    assert!(row.buttons.iter().any(|b| b.label == "Open Lutris"));
    assert!(
        Walk::new(demo::half())
            .find(PageId::Lutris, "lutris.games")
            .is_none()
    );
}

// 10
#[test]
fn every_package_row_of_mine_waits_for_the_lock_and_updates() {
    let pc = demo::fresh();
    pc.answer("pacman -T", 127, "mpv\n");
    let mut w = Walk::new(pc);
    assert_eq!(
        w.row(PageId::Lutris, "lutris.uses").word,
        "Waiting for System updates"
    );
    let pc = demo::gnome();
    pc.no_program(&["paru"]);
    pc.file("/var/lib/pacman/db.lck", "");
    // a lock is only called old where all processes can be seen
    pc.file("/proc/1/cmdline", "/sbin/init\0");
    let mut w = Walk::new(pc);
    for (page, id) in [(PageId::YourPc, "pc.multilib"), (PageId::YourPc, "pc.aur")] {
        assert_eq!(w.row(page, id).word, "Waiting for the old lock", "{id}");
    }
}

// 11
#[test]
fn ours_is_offered_beside_a_newer_inputplumber_too_and_says_what_it_lacks() {
    let row = |theirs: &str| {
        let pc = demo::fresh();
        pc.up_to_date();
        pc.package(&[theirs]);
        Walk::new(pc).row(PageId::Lutris, "pads.inputplumber")
    };
    // Arch's, and CachyOS's with a release number of two parts
    for (package, version) in [
        ("inputplumber 0.86.0-1", "0.86.0"),
        ("inputplumber 0.86.0-1.1", "0.86.0"),
        ("inputplumber 1.2.0-1", "1.2.0"),
    ] {
        let row = row(package);
        // it is the user's choice, and nothing Foyer cannot do without
        assert_eq!(row.state, State::Optional, "{package}");
        let line = row.command.unwrap_or_default();
        assert!(line.contains("pacman -U"), "{package}: {line}");
        assert!(line.contains("foyer-inputplumber-0.85.0"), "{line}");
        let said = format!("Yours ({version}) is newer than the one ours is made from (0.85.0)");
        assert!(row.why.contains(&said), "{}", row.why);
    }
    // one that is as old as ours lacks nothing
    let same = row("inputplumber 0.85.0-9");
    assert!(same.command.is_some());
    assert!(!same.why.contains("newer"), "{}", same.why);
}
