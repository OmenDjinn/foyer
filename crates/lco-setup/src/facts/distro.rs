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
    /// The same for the drivers of older NVIDIA cards.
    pub old_drivers: bool,
    pub brave: &'static str,
    /// What to say when an NVIDIA card has no driver, where the system has a tool of its own.
    pub driver: Option<&'static str>,
    /// The oldest card (PCI number) that tool installs NVIDIA's driver for.
    pub driver_from: u32,
}

pub static ARCH: Distro = Distro {
    id: "arch",
    tested: true,
    update: "sudo pacman -Syu",
    helper: None,
    lists: &[],
    old_drivers: false,
    brave: "brave-bin",
    driver: None,
    driver_from: 0,
};

static OTHERS: [Distro; 4] = [
    Distro {
        id: "cachyos",
        tested: true,
        helper: Some("paru"),
        lists: &[
            "paru",
            "brave-bin",
            "proton-cachyos-slr",
            "xpadneo-dkms",
            "xone-dkms",
        ],
        old_drivers: true,
        driver: Some(
            "Use CachyOS's own hardware tool (chwd) to install the NVIDIA driver, then restart.",
        ),
        ..ARCH
    },
    Distro {
        id: "endeavouros",
        tested: false,
        helper: Some("paru"),
        lists: &["paru"],
        driver: Some("Run nvidia-inst --32, EndeavourOS's own driver tool, then restart."),
        // older cards get the free nouveau driver from it
        driver_from: 0x1e00,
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
            "brave-bin",
            "millennium",
            "xpadneo-dkms",
            "xone-dkms",
        ],
        old_drivers: true,
        driver: Some(
            "Run sudo garuda-hardware-tool --nonfree, Garuda Linux's own driver tool, then restart.",
        ),
        // nothing for cards before Maxwell
        driver_from: 0x1340,
        ..ARCH
    },
    Distro {
        id: "manjaro",
        tested: false,
        helper: Some("yay"),
        lists: &["yay", "brave-browser"],
        old_drivers: true,
        brave: "brave-browser",
        // `nvidia-open` is no package here: pacman would take the older 580 driver for that name
        driver: Some(
            "In Manjaro Settings Manager, open Hardware Configuration and choose Auto Install Proprietary Driver, then restart.",
        ),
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
