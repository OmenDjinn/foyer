//! EndeavourOS, Garuda and Manjaro: the same page as on Arch, with what differs there. Ubuntu and Fedora: their own commands, and
//! the same parts. On made-up PCs.
//!
//! SPDX-License-Identifier: GPL-3.0-only

mod common;

use common::*;
use lco_setup::demo::{self, Fake};
use lco_setup::model::*;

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

fn line(pc: Fake, id: &str) -> String {
    Walk::open(pc).line(PageId::YourPc, id)
}

/// Every command on every page, with every switch on.
fn commands(pc: Fake) -> Vec<String> {
    let mut walk = Walk::open(pc);
    let mut out = Vec::new();
    for page in PAGES {
        for s in switches(&walk.page(page)) {
            walk.w.act(Action::Switch(s.id, true));
        }
        out.extend(rows(&walk.w.view()).into_iter().filter_map(|r| r.command));
    }
    out
}

#[test]
fn the_three_get_the_same_rows_and_buttons_as_arch() {
    let mut arch = Walk::open(on("arch", "Arch Linux"));
    for (id, name) in THREE {
        let mut walk = Walk::open(on(id, name));
        for p in PAGES {
            let (theirs, ours) = (arch.page(p), walk.page(p));
            assert_eq!(ids(&theirs), ids(&ours), "{name} {p:?}");
            assert_eq!(theirs.footer, ours.footer, "{name} {p:?}");
        }
    }
}

#[test]
fn a_relative_that_was_not_looked_at_gets_no_command_of_pacmans() {
    for id in ["steamos", "blackarch", "artix"] {
        let pc = on(id, id);
        pc.no_program(&["apt-get", "dnf"]);
        for l in commands(pc) {
            assert!(!l.contains("pacman") && !l.contains("paru"), "{id}: {l}");
        }
        // the packages are named, for the user to install
        let pc = on(id, id);
        let row = Walk::new(pc).row(PageId::YourPc, "pc.programs");
        assert!(row.why.contains("bubblewrap"), "{id}: {}", row.why);
    }
}

#[test]
fn garuda_is_updated_with_its_own_command() {
    for (id, name) in THREE {
        let want = match id {
            "garuda" => "garuda-update",
            _ => "sudo pacman -Syu --noconfirm",
        };
        let pc = on(id, name);
        pc.file("/etc/pacman.conf", "[core]\n#[multilib]\n#Include = x\n");
        let mut walk = Walk::open(pc);
        let line = walk.line(PageId::YourPc, "pc.updates");
        assert!(line.starts_with(want), "{name}: {line}");
        let multilib = walk.line(PageId::YourPc, "pc.multilib");
        assert!(multilib.ends_with(&format!("&& {line}")), "{multilib}");
    }
}

#[test]
fn an_aur_helper_comes_from_the_systems_own_lists() {
    for (id, helper) in [
        ("endeavouros", "paru"),
        // its lists have no paru, and paru built for Arch need not start there
        ("manjaro", "yay"),
    ] {
        let pc = ready(on(id, id));
        pc.no_program(&["paru"]);
        let mut walk = Walk::open(pc);
        // the browser is what it is for
        let row = walk.row(PageId::YourPc, "pc.aur");
        assert_eq!(row.name, format!("AUR helper ({helper})"), "{id}");
        let command = row.command.unwrap();
        assert!(
            command.starts_with("sudo pacman -S") && command.ends_with(helper),
            "{command}"
        );
        let lines = walk.press(PageId::YourPc, "");
        assert!(
            lines.iter().any(|l| l.starts_with(helper)),
            "{id}: {lines:#?}"
        );
        assert!(walk.find(PageId::YourPc, "pc.brave").is_none(), "{id}");
    }
    // nothing from there is wanted: no helper is asked for
    let pc = ready(on("endeavouros", "EndeavourOS"));
    pc.no_program(&["paru"]);
    pc.program(&["brave-origin"]);
    assert!(Walk::open(pc).find(PageId::YourPc, "pc.aur").is_none());
}

#[test]
fn brave_origin_is_asked_for_where_each_system_has_it() {
    let web = |id: &str| line(ready(on(id, id)), "pc.brave");
    for (id, with) in [
        ("cachyos", "sudo pacman -S"),
        ("garuda", "sudo pacman -S"),
        // not in their lists: through the helper (Manjaro has the regular Brave only)
        ("endeavouros", "paru -S"),
        ("manjaro", "paru -S"),
        ("arch", "paru -S"),
    ] {
        let line = web(id);
        assert!(line.starts_with(with), "{id}: {line}");
        assert!(line.ends_with("brave-origin-bin"), "{id}: {line}");
    }
}

// not Arch

/// The Kubuntu of the demo without the small programs or a browser.
fn bare_ubuntu() -> Fake {
    let pc = demo::ubuntu();
    pc.no_program(&["bwrap", "brave-origin"]);
    pc
}

#[test]
fn on_ubuntu_one_press_does_it_too() {
    let pc = bare_ubuntu();
    let mut walk = Walk::open(pc);
    for id in PAGES {
        let said = format!("{:?}", walk.page(id));
        assert!(
            !said.contains("pacman") && !said.contains("multilib"),
            "{id:?}"
        );
    }
    let lines = walk.press(PageId::YourPc, "");
    let has = |what: &str| lines.iter().any(|l| l.contains(what));
    assert!(has("sudo apt-get install -y "), "{lines:#?}");
    assert!(has("FLAVOR=origin"), "{lines:#?}");
    assert!(
        has(&format!("{RUN} recorder downloads lutris")),
        "{lines:#?}"
    );
    assert!(
        walk.find(PageId::YourPc, "pc.parts").is_none(),
        "{:?}",
        walk.w.view()
    );
    assert!(walk.find(PageId::YourPc, "pc.brave").is_none());
}

#[test]
fn on_fedora_the_packages_have_their_own_names() {
    let pc = bare_ubuntu();
    pc.no_program(&["apt-get"]);
    pc.program(&["dnf"]);
    pc.file(
        "/etc/os-release",
        "PRETTY_NAME=\"Fedora Linux 45 (KDE Plasma)\"\nID=fedora\n",
    );
    let all = commands(pc).join("\n");
    assert!(all.contains("sudo dnf install -y "), "{all}");
    assert!(!all.contains("apt-get") && !all.contains("pacman"), "{all}");
}

#[test]
fn without_sudos_group_ubuntu_gets_its_own_line() {
    let pc = bare_ubuntu();
    pc.answer("id -un", 0, "kim\n");
    pc.answer("id -nG", 0, "kim users\n");
    let row = Walk::new(pc).row(PageId::YourPc, "pc.sudo");
    assert_eq!(
        row.command.as_deref(),
        Some("su - -c \"usermod -aG sudo kim\"")
    );
    assert!(!row.why.contains("wheel"), "{}", row.why);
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
    assert!(Walk::new(pc).find(PageId::YourPc, "pc.steam").is_none());
}
