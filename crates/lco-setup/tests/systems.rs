//! EndeavourOS, Garuda and Manjaro: the same buttons as on Arch, with what differs there, on made-up PCs.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use lco_setup::demo::{self, Fake};
use lco_setup::facts::Facts;
use lco_setup::model::*;
use lco_setup::wizard::Wizard;
use std::sync::Arc;

const THREE: [(&str, &str); 3] = [
    ("endeavouros", "EndeavourOS"),
    ("garuda", "Garuda Linux"),
    ("manjaro", "Manjaro Linux"),
];

/// The new PC of the demo, as one of these systems.
fn on(id: &str, name: &str) -> Fake {
    let pc = demo::fresh();
    pc.file(
        "/etc/os-release",
        &format!("PRETTY_NAME=\"{name}\"\nID={id}\nID_LIKE=arch\n"),
    );
    pc
}

fn walk(pc: Fake) -> Wizard {
    let pc = Arc::new(pc);
    let mut w = Wizard::new(pc.clone());
    w.facts(Facts::gather(pc.as_ref()));
    w
}

fn page(w: &mut Wizard, id: PageId) -> PageView {
    w.act(Action::Go(id));
    w.view()
}

fn rows(view: &PageView) -> Vec<RowView> {
    fn add(items: &[Item], out: &mut Vec<RowView>) {
        for item in items {
            match item {
                Item::Row(r) => out.push(r.clone()),
                Item::Fold(f) => add(&f.items, out),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    for b in &view.blocks {
        add(&b.items, &mut out);
    }
    out
}

fn find(w: &mut Wizard, p: PageId, id: &str) -> Option<RowView> {
    rows(&page(w, p)).into_iter().find(|r| r.id == id)
}

fn row(w: &mut Wizard, p: PageId, id: &str) -> RowView {
    find(w, p, id).unwrap_or_else(|| panic!("no row {id} on {p:?}"))
}

fn line(w: &mut Wizard, p: PageId, id: &str) -> String {
    row(w, p, id).command.unwrap_or_default()
}

/// Every command on every page.
fn commands(w: &mut Wizard) -> String {
    let mut out = String::new();
    for id in PAGES {
        for r in rows(&page(w, id)) {
            out.push_str(r.command.as_deref().unwrap_or(""));
            out.push('\n');
        }
    }
    out
}

#[test]
fn the_three_get_the_same_rows_and_buttons_as_arch() {
    let mut arch = walk(on("arch", "Arch Linux"));
    for (id, name) in THREE {
        let mut w = walk(on(id, name));
        for p in [PageId::Lutris, PageId::Recording, PageId::PresentMon] {
            let (theirs, ours) = (page(&mut arch, p), page(&mut w, p));
            let ids = |v: &PageView| rows(v).iter().map(|r| r.id.clone()).collect::<Vec<_>>();
            assert_eq!(ids(&theirs), ids(&ours), "{name} {p:?}");
            assert_eq!(
                theirs.footer.primary.label, ours.footer.primary.label,
                "{name} {p:?}"
            );
        }
        let ours = row(&mut w, PageId::Lutris, "lutris.ours");
        let theirs = row(&mut arch, PageId::Lutris, "lutris.ours");
        assert_eq!(ours.command, theirs.command, "{name}");
        assert_eq!(ours.word, theirs.word, "{name}");
    }
}

#[test]
fn page_one_says_that_nobody_has_tried_it_there() {
    for (id, name) in THREE {
        let mut w = walk(on(id, name));
        let view = page(&mut w, PageId::YourPc);
        assert_eq!(view.blocks[0].heading.as_deref(), Some("Your system"));
        let said = row(&mut w, PageId::YourPc, "pc.system");
        assert_eq!(
            (said.name.as_str(), said.word.as_str()),
            (name, "Not tested")
        );
        assert!(said.why.contains("nobody has tried it"), "{}", said.why);
        // it is no thing to do: nothing to press, and it is not counted
        assert!(said.buttons.is_empty() && said.command.is_none());
        assert!(!view.lead.contains("cannot install"), "{}", view.lead);
    }
    for (id, name) in [("arch", "Arch Linux"), ("cachyos", "CachyOS")] {
        let mut w = walk(on(id, name));
        assert!(
            find(&mut w, PageId::YourPc, "pc.system").is_none(),
            "{name}"
        );
    }
}

#[test]
fn a_relative_that_was_not_looked_at_stays_check_only() {
    for id in ["steamos", "blackarch", "artix"] {
        let mut w = walk(on(id, id));
        let view = page(&mut w, PageId::YourPc);
        assert!(view.lead.contains("cannot install packages"), "{id}");
        // what needs no package manager may still be offered
        let said = commands(&mut w);
        assert!(
            !said.contains("pacman") && !said.contains("paru"),
            "{id}: {said}"
        );
    }
}

#[test]
fn garuda_is_updated_with_its_own_command() {
    for (id, name) in THREE {
        let want = if id == "garuda" {
            "garuda-update"
        } else {
            "sudo pacman -Syu"
        };
        let pc = on(id, name);
        pc.file("/etc/pacman.conf", "[core]\n#[multilib]\n#Include = x\n");
        let mut w = walk(pc);
        assert_eq!(line(&mut w, PageId::YourPc, "pc.updates"), want, "{name}");
        let multilib = line(&mut w, PageId::YourPc, "pc.multilib");
        assert!(multilib.ends_with(&format!("&& {want}")), "{multilib}");
    }
}

#[test]
fn an_aur_helper_comes_from_the_systems_own_lists() {
    for (id, name, helper) in [
        ("endeavouros", "EndeavourOS", "paru"),
        ("garuda", "Garuda Linux", "paru"),
        // its lists have no paru, and paru built for Arch need not start there
        ("manjaro", "Manjaro Linux", "yay"),
    ] {
        let pc = on(id, name);
        pc.no_program(&["paru"]);
        pc.up_to_date();
        let mut w = walk(pc);
        let r = row(&mut w, PageId::YourPc, "pc.aur");
        assert_eq!(r.name, format!("AUR helper ({helper})"), "{name}");
        let command = r.command.unwrap_or_default();
        assert!(
            command.starts_with("sudo pacman -S") && command.ends_with(helper),
            "{command}"
        );
    }
}

#[test]
fn brave_and_controller_drivers_are_asked_for_under_the_names_each_system_has() {
    let web = |id: &str| {
        let pc = on(id, id);
        pc.up_to_date();
        let mut w = walk(pc);
        line(&mut w, PageId::Extras, "x.brave")
    };
    // not in its lists: through the helper
    assert!(
        web("endeavouros").starts_with("paru -S"),
        "{}",
        web("endeavouros")
    );
    assert!(web("endeavouros").ends_with("brave-origin-bin"));
    assert!(
        web("garuda").starts_with("sudo pacman -S"),
        "{}",
        web("garuda")
    );
    assert!(web("garuda").ends_with("brave-origin-bin"));
    // it has the regular Brave only
    assert!(web("manjaro").starts_with("paru -S"), "{}", web("manjaro"));
    assert!(web("manjaro").ends_with("brave-origin-bin"));

    let xone = |id: &str| {
        let pc = on(id, id);
        pc.up_to_date();
        let mut w = walk(pc);
        line(&mut w, PageId::Controllers, "pads.xone")
    };
    assert!(
        xone("garuda").starts_with("sudo pacman -S"),
        "{}",
        xone("garuda")
    );
    assert!(!xone("endeavouros").starts_with("sudo pacman"));
    assert!(
        !xone("manjaro").starts_with("sudo pacman"),
        "{}",
        xone("manjaro")
    );
}

#[test]
fn an_nvidia_card_without_a_driver_is_sent_to_the_systems_own_tool() {
    let why = |id: &str, card: &str| {
        let pc = on(id, id);
        pc.delete("/usr/lib/libGLX_nvidia.so.0");
        pc.delete("/proc/driver/nvidia/version");
        pc.file("/sys/class/drm/card1/device/device", card);
        pc.file("/proc/sys/kernel/osrelease", "6.18.1-1-MANJARO\n");
        pc.file("/usr/lib/modules/6.18.1-1-MANJARO/pkgbase", "linux618\n");
        let mut w = walk(pc);
        row(&mut w, PageId::YourPc, "pc.nvidia").why
    };
    let new = "0x2684\n";
    assert!(why("endeavouros", new).contains("nvidia-inst --32"));
    assert!(why("garuda", new).contains("garuda-hardware-tool --nonfree"));
    assert!(why("manjaro", new).contains("Hardware Configuration"));
    for id in ["endeavouros", "garuda", "manjaro"] {
        // on Manjaro these names are other packages, or none
        let said = why(id, new);
        assert!(
            !said.contains("nvidia-open") && !said.contains("linux-headers"),
            "{said}"
        );
    }
    // a card the tool gives no NVIDIA driver
    let kepler = "0x1180\n";
    assert!(why("endeavouros", "0x1b80\n").contains("older NVIDIA driver"));
    assert!(why("garuda", "0x1b80\n").contains("garuda-hardware-tool"));
    assert!(why("garuda", kepler).contains("older NVIDIA driver"));
}

#[test]
fn the_32_bit_part_of_an_older_driver_comes_from_the_lists_where_they_have_it() {
    let ask = |id: &str| {
        let pc = on(id, id);
        pc.package(&["nvidia-580xx-utils 580.1-1"]);
        pc.up_to_date();
        let mut w = walk(pc);
        line(&mut w, PageId::YourPc, "pc.nvidia")
    };
    for id in ["garuda", "manjaro"] {
        let command = ask(id);
        assert!(command.starts_with("sudo pacman -S"), "{id}: {command}");
        assert!(command.ends_with("lib32-nvidia-580xx-utils"), "{command}");
    }
    let command = ask("endeavouros");
    assert!(command.starts_with("paru -S"), "{command}");
}

#[test]
fn the_old_brave_can_go_once_brave_origin_is_here() {
    let pc = demo::done();
    assert!(
        rows(&page(&mut walk(demo::done()), PageId::Extras))
            .iter()
            .all(|r| r.id != "x.brave-old"),
        "nothing to remove"
    );
    pc.package(&["brave-bin 1:1.101.63-1"]);
    pc.program(&["brave"]);
    let mut w = walk(pc);
    let r = row(&mut w, PageId::Extras, "x.brave-old");
    assert_eq!(r.command.as_deref(), Some("sudo pacman -R brave-bin"));
    assert!(!r.why.contains("You use it yourself"), "{}", r.why);

    // the user's own profile in it is said
    let pc = demo::done();
    pc.package(&["brave-bin 1:1.101.63-1"]);
    pc.file(".config/BraveSoftware/Brave-Browser/Local State", "{}");
    let r = row(&mut walk(pc), PageId::Extras, "x.brave-old");
    assert!(r.why.contains("You use it yourself"), "{}", r.why);

    // the regular Brave is no browser for Foyer, and does not go before the other one came
    let mut w = walk(demo::normal());
    assert_ne!(row(&mut w, PageId::Extras, "x.brave").state, State::Ready);
    let r = row(&mut w, PageId::Extras, "x.brave-old");
    assert_eq!(
        (r.state, r.word.as_str()),
        (State::Waiting, "Waiting for Brave Origin")
    );
}

#[test]
fn our_lutris_is_recommended_and_a_normal_one_will_do() {
    // a normal one is here: ours is offered with everything else, and can be left out
    let mut w = walk(demo::normal());
    let r = row(&mut w, PageId::Lutris, "lutris.ours");
    assert_eq!(
        (r.state, r.word.as_str()),
        (State::Optional, "Recommended"),
        "{r:?}"
    );
    let view = page(&mut w, PageId::Lutris);
    assert!(rows(&view).iter().all(|r| r.id != "lutris.normal"));
    assert_eq!(view.footer.primary.label, "Install all missing");
    assert!(view.footer.skip, "{:?}", view.footer);
    w.act(Action::Skip);
    let view = page(&mut w, PageId::Lutris);
    assert_eq!(view.footer.primary.label, "Continue");
    assert!(view.footer.primary_enabled);
    let end = page(&mut w, PageId::Finish);
    assert!(
        !rows(&end).iter().any(|r| r.why.contains("Our Lutris")),
        "Foyer needs nothing more"
    );

    // none at all: one of the two is needed, ours by the button for all
    let pc = demo::fresh();
    pc.up_to_date();
    let mut w = walk(pc);
    let r = row(&mut w, PageId::Lutris, "lutris.ours");
    assert_eq!((r.state, r.word.as_str()), (State::Missing, "Missing"));
    assert!(r.why.starts_with("Recommended."), "{}", r.why);
    let r = row(&mut w, PageId::Lutris, "lutris.normal");
    assert_eq!(r.state, State::Optional);
    assert_eq!(r.command.as_deref(), Some("sudo pacman -S --needed lutris"));
    assert!(!page(&mut w, PageId::Lutris).footer.skip);

    // the normal one was taken: that is enough, and ours is still offered
    let pc = demo::fresh();
    pc.up_to_date();
    pc.package(&["lutris 0.5.23-2"]);
    pc.program(&["lutris"]);
    let r = row(&mut walk(pc), PageId::Lutris, "lutris.ours");
    assert_eq!(r.word, "Recommended");

    // too old for Foyer
    let pc = demo::half();
    pc.up_to_date();
    pc.delete("/var/lib/pacman/local/lutris-0.5.22-1");
    pc.package(&["lutris 0.5.14-1"]);
    let r = row(&mut walk(pc), PageId::Lutris, "lutris.ours");
    assert_eq!(r.state, State::Missing);
}
