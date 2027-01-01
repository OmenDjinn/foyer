//! What differs between the systems Foyer Setup installs on. Everything else is as on Arch.
//! Read in each system's own package lists and packages, December 2026.
//!
//! SPDX-License-Identifier: GPL-3.0-only

#[derive(Debug)]
pub struct Distro {
    /// `ID` in `/etc/os-release`. A relative that only says `ID_LIKE=arch` is not this system.
    pub id: &'static str,
    /// Tried on a real PC.
    pub tested: bool,
    /// Brings the system up to date.
    pub update: &'static str,
    /// The AUR helper in the system's own lists.
    pub helper: Option<&'static str>,
    /// Packages that Arch has only in the AUR and that are in this system's own lists.
    pub lists: &'static [&'static str],
}

pub static ARCH: Distro = Distro {
    id: "arch",
    tested: true,
    update: "sudo pacman -Syu --noconfirm",
    helper: None,
    lists: &[],
};

static OTHERS: [Distro; 4] = [
    Distro {
        id: "cachyos",
        tested: true,
        helper: Some("paru"),
        lists: &[
            "paru",
            "brave-origin-bin",
            "proton-cachyos-slr",
            "xpadneo-dkms",
            "xone-dkms",
        ],
        ..ARCH
    },
    Distro {
        id: "endeavouros",
        tested: false,
        helper: Some("paru"),
        lists: &["paru"],
        ..ARCH
    },
    Distro {
        id: "garuda",
        tested: false,
        // it updates Garuda's own keys and mirror lists first, then runs pacman
        update: "garuda-update",
        helper: Some("paru"),
        lists: &[
            "paru",
            "brave-origin-bin",
            "millennium",
            "xpadneo-dkms",
            "xone-dkms",
        ],
        ..ARCH
    },
    Distro {
        id: "manjaro",
        tested: false,
        helper: Some("yay"),
        lists: &["yay"],
        ..ARCH
    },
];

/// `None`: Foyer Setup does not install on that system.
pub fn of(id: &str) -> Option<&'static Distro> {
    if id == ARCH.id {
        return Some(&ARCH);
    }
    OTHERS.iter().find(|d| d.id == id)
}

impl Default for &'static Distro {
    fn default() -> Self {
        &ARCH
    }
}
