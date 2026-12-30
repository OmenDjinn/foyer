//! Pages 1 to 6: the PC, Lutris, Steam, its add-on, the overlay and the controllers.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use super::{Cmd, Ctx, Entry, Page, Step, quote};
use crate::facts::bundle::vercmp;
use crate::facts::{Gpu, LUTRIS_MIN, Lock, Lutris, Sudo, System, USES, Updates};
use crate::model::*;
use crate::shell;

const PARU_AUR: &str = "https://aur.archlinux.org/packages/paru-bin";
const SUDO_WIKI: &str = "https://wiki.archlinux.org/title/Sudo";
const NVIDIA_WIKI: &str = "https://wiki.archlinux.org/title/NVIDIA";
/// Built in a fresh folder, in brackets so that the terminal stays where it was.
const PARU_BUILD: &str = "sudo pacman -S --needed base-devel git && (d=$(mktemp -d) && git clone https://aur.archlinux.org/paru-bin.git \"$d\" && cd \"$d\" && makepkg -si)";

/// What to install for an NVIDIA card that has no driver. The wizard runs nothing for it.
fn driver_why(s: &System) -> String {
    if let Some(own) = s.distro.driver
        && s.nvidia_device
            .is_none_or(|card| card >= s.distro.driver_from)
    {
        return own.into();
    }
    match (s.nvidia_device, s.kernel.as_deref()) {
        (None, _) => "See the NVIDIA page for the driver your card needs, then restart.".into(),
        // before Turing the open driver does not work
        (Some(card), _) if card < 0x1e00 => {
            "This card needs an older NVIDIA driver from the community packages (AUR).".into()
        }
        (_, Some("linux")) => {
            "Install nvidia-open, nvidia-utils and lib32-nvidia-utils, then restart.".into()
        }
        (_, kernel) => {
            let headers = kernel.map_or_else(
                || "your kernel's headers".to_owned(),
                |k| format!("{k}-headers"),
            );
            format!(
                "Install nvidia-open-dkms, {headers}, nvidia-utils and lib32-nvidia-utils, then restart."
            )
        }
    }
}

pub(super) fn your_pc(ctx: &Ctx) -> Page {
    let f = ctx.facts;
    let s = &f.system;
    let mut needs: Vec<Step> = Vec::new();
    let mut ready: Vec<Step> = Vec::new();
    let mut push = |step: Step| {
        if step.ready { &mut ready } else { &mut needs }.push(step);
    };

    if s.arch {
        let missing = s.sudo == Sudo::Missing;
        if s.sudo != Sudo::Ready || ctx.sudo_refused {
            let (line, how) = shell::sudo_fix(ctx.facts.rights(), !missing);
            let (name, why) = if missing {
                ("sudo", "Installing needs sudo, and this PC has none.")
            } else if ctx.sudo_refused {
                ("Administrator rights", "sudo turned your account away.")
            } else {
                (
                    "Administrator rights",
                    "You are not in the group wheel, so installing may be refused.",
                )
            };
            let mut step = Step::new(
                "pc.sudo",
                name,
                &format!("{why} As root: copy the line into a terminal. {how}"),
                false,
            )
            .hand()
            .line(line)
            .copy_only()
            .button("Open page", Action::OpenUrl(SUDO_WIKI.into()));
            if missing {
                step = step.required().word("Missing");
            }
            push(step);
        }
        if s.lock == Lock::Left {
            // before the update: pacman does nothing while it is there
            push(
                Step::new(
                    "pc.lock",
                    "Left-over package lock",
                    "An earlier install was cut off, and pacman waits for it for ever. No package program is running now.",
                    false,
                )
                .required()
                .cmd(Cmd::First("sudo rm /var/lib/pacman/db.lck".into())),
            );
        }
        let why = "Installing on an out of date system can break it, so this comes first.";
        let mut step = Step::new("pc.updates", "System updates", why, false)
            .required()
            .cmd(Cmd::First(s.distro.update.into()));
        match s.updates {
            _ if !ctx.update_first() => step.ready = true,
            Updates::Waiting(n) => step.word = Some(format!("{n} waiting")),
            _ => {
                step.word = Some("Not checked".into());
                step.why = "This PC cannot tell whether updates are waiting. Installing on an out of date system can break it, so update first. Press Run here, also when you have just updated and nothing was new.".into();
            }
        }
        push(step.after(s.lock == Lock::Left, "the old lock"));
    } else {
        push(
            Step::new(
                "pc.system",
                &s.name,
                "Foyer Setup cannot install here. It checks your PC and tells you what to install.",
                false,
            )
            .unavailable("Check only"),
        );
    }

    if s.arch {
        let why = "Needed for the Steam add-on, Brave Origin, some controller drivers and older NVIDIA drivers.";
        let name = format!("AUR helper ({})", s.helper());
        let step = Step::new("pc.aur", &name, why, s.aur.is_some());
        push(if step.ready {
            step
        } else if let Some(helper) = s.distro.helper {
            ctx.repo(step, &[helper])
        } else {
            step.cmd(Cmd::Line {
                line: PARU_BUILD.into(),
                // a package is installed at the end
                stop: false,
            })
            .not_in_all()
            .after(s.lock == Lock::Left, "the old lock")
            .after(ctx.update_first(), "System updates")
            .button("Open page", Action::OpenUrl(PARU_AUR.into()))
        });
    }

    let session = if s.wayland { " on Wayland" } else { "" };
    let name = format!("{}{session}", s.desktop_name());
    let step = if s.old_plasma {
        Step::new(
            "pc.desktop",
            "KDE Plasma 5",
            "Foyer needs KDE Plasma 6 or newer. Update your system to get it.",
            false,
        )
        .unavailable("Too old")
    } else if s.wayland && s.kde {
        Step::new("pc.desktop", &name, "Your desktop", true).one_line()
    } else if !s.wayland {
        let why = "Log out, pick the Wayland session on the login screen, then log in again.";
        Step::new("pc.desktop", &name, why, false).required().hand()
    } else {
        Step::new(
            "pc.desktop",
            &name,
            "Foyer is made for KDE Plasma. Some things do not work here.",
            false,
        )
        .unavailable("Not tested")
    };
    push(step);

    for gpu in &s.gpus {
        let (id, name) = match gpu {
            Gpu::Nvidia => ("pc.nvidia", "NVIDIA driver"),
            Gpu::Amd => ("pc.amd", "AMD graphics"),
            Gpu::Intel => ("pc.intel", "Intel graphics"),
        };
        let prefix = match gpu {
            Gpu::Nvidia => "nvidia",
            Gpu::Amd => "radeon",
            Gpu::Intel => "intel",
        };
        let missing: Vec<&str> = s
            .graphics_missing
            .iter()
            .map(String::as_str)
            .filter(|p| p.contains(prefix))
            .collect();
        let stopped = *gpu == Gpu::Nvidia && s.driver_stopped;
        let no_driver = stopped || *gpu == Gpu::Nvidia && s.no_driver;
        let mut step = Step::new(id, name, "64 and 32-bit", missing.is_empty() && !no_driver);
        // what is not checked cannot be counted as missing at the end
        step.required = s.arch && !(no_driver && s.spare_graphics);
        push(if step.ready {
            step.one_line()
        } else if !s.arch {
            let mut step = step.unavailable("Not checked here");
            step.why = "Games need both the 64 and the 32-bit driver.".into();
            step
        } else if no_driver {
            let mut step = step
                .hand()
                .button("Open page", Action::OpenUrl(NVIDIA_WIKI.into()));
            step.why = driver_why(s);
            if stopped {
                step.why = format!("It is installed but does not run. {}", step.why);
            }
            if s.spare_graphics {
                step.why = format!("Games can use your other graphics chip. {}", step.why);
                step = step.word("Optional");
            }
            step
        } else {
            // Arch has the older NVIDIA branches only in the community's lists
            let older = |p: &&str| p.starts_with("lib32-nvidia-") && *p != "lib32-nvidia-utils";
            let mut step = if !s.distro.old_drivers && missing.iter().any(older) {
                ctx.aur(step, &missing)
            } else {
                ctx.repo(step, &missing)
            };
            step.why = "Games need both the 64 and the 32-bit driver.".into();
            step.after(ctx.update_first(), "System updates")
                .after(!s.multilib, "32-bit packages")
        });
    }

    if s.arch && s.gpus.is_empty() {
        push(
            Step::new(
                "pc.graphics",
                "Graphics card",
                "No NVIDIA, AMD or Intel card was found. Most games need one.",
                false,
            )
            .hand()
            .word("Not found"),
        );
    }

    if s.arch {
        let step = Step::new(
            "pc.multilib",
            "32-bit packages",
            "The multilib list is on",
            s.multilib,
        )
        .required();
        let step = step.after(!s.multilib && s.lock == Lock::Left, "the old lock");
        push(if s.multilib {
            step.one_line()
        } else {
            let mut step = step;
            step.why = "Steam and many games need the multilib list.".into();
            if s.multilib_commented {
                step.cmd(Cmd::First(format!(
                    "sudo sed -i '/^#\\[multilib\\]$/,/^#Include/ s/^#//' /etc/pacman.conf && {}",
                    s.distro.update
                )))
            } else {
                step.why = format!(
                    "Add the [multilib] lines to /etc/pacman.conf, then run {}.",
                    s.distro.update
                );
                step.hand()
            }
        });
    }

    if !s.swap {
        push(
            Step::new(
                "pc.swap",
                "Swap",
                "This PC has none. Games can close when memory runs out.",
                false,
            )
            .hand(),
        );
    }
    if let Some(v) = &s.flatpak_nvidia {
        let step = Step::new(
            "pc.flatpak",
            "Flatpak NVIDIA driver",
            "Flatpak games stop with an error until it matches.",
            false,
        )
        .line(format!(
            "flatpak install flathub org.freedesktop.Platform.GL.nvidia-{v} org.freedesktop.Platform.GL32.nvidia-{v}"
        ));
        push(step);
    }

    let parts = ctx.updates();
    // what cannot be done here is not a thing to do, and what is optional is not "needed"
    let (away, needs): (Vec<Step>, Vec<Step>) =
        needs.into_iter().partition(|s| s.unavailable.is_some());
    let (needs, optional): (Vec<Step>, Vec<Step>) = needs.into_iter().partition(|s| s.required);
    let lead = match needs.len() {
        _ if !s.arch => "Foyer Setup cannot install packages on this system.".to_owned(),
        0 if !s.tested_desktop() => {
            "Nothing from your PC is missing, but Foyer was only tried on KDE Plasma 6.".to_owned()
        }
        0 if ctx.facts.lutris.games == Some(0) => {
            "Nothing from your PC is missing. Lutris has no games yet.".to_owned()
        }
        // no "ready" while a row warns that installing may be refused
        0 if s.sudo != Sudo::Ready || ctx.sudo_refused => {
            "Nothing from your PC is missing. See the row about administrator rights.".to_owned()
        }
        0 if !parts.is_empty() => {
            "Nothing from your PC is missing. Some parts of Foyer have an update.".to_owned()
        }
        0 => "Everything Foyer needs from your PC is ready.".to_owned(),
        1 => "One thing needs doing before anything is installed.".to_owned(),
        n => {
            let n = ["Two", "Three", "Four", "Five", "Six"]
                .get(n - 2)
                .map_or_else(|| n.to_string(), |w| (*w).to_owned());
            format!("{n} things need doing before anything is installed.")
        }
    };
    let entries = |v: Vec<Step>| v.into_iter().map(Entry::Step).collect::<Vec<_>>();
    // said first, and only where it is so
    let untried = (s.arch && !s.distro.tested).then(|| {
        Step::new(
            "pc.system",
            &s.name,
            "Foyer Setup is tested on Arch and CachyOS. It should work the same way here, but nobody has tried it on a real PC yet.",
            false,
        )
        .hand()
        .word("Not tested")
    });
    Page::titled(
        "Your PC",
        &format!("Foyer Setup checked what is already here.\n{lead}"),
    )
    .block(Some("Your system"), entries(untried.into_iter().collect()))
    .block(Some("Needs doing"), entries(needs))
    .block(Some("Newer versions"), entries(parts))
    .block(Some("Optional"), entries(optional))
    .block(Some("Not on this PC"), entries(away))
    .block(Some("Already ready"), entries(ready))
}

/// An empty library looks like a broken Foyer: say where games come from.
fn add_games(l: &Lutris) -> Option<Step> {
    (l.library && l.games == Some(0)).then(|| {
        Step::new(
            "lutris.games",
            "Add your games",
            "In Lutris, + at the top left adds a game. For Steam games, click Steam on the left, then Reload.",
            false,
        )
        .hand()
        .word("Optional")
        .not_in_all()
        .after(l.program.is_none(), "Lutris")
        .button("Open Lutris", Action::Start("lutris.games".into()))
    })
}

/// What a row may wait for that only page 1 sets right.
const ON_PAGE_1: [&str; 5] = [
    "the old lock",
    "System updates",
    "32-bit packages",
    "the graphics driver",
    "the AUR helper",
];

fn lutris_page(
    rows: Vec<(Option<&str>, Vec<Entry>)>,
    notes: &[(&str, String)],
    foot: String,
) -> Page {
    let mut page = Page::titled(
        "Lutris",
        "Foyer reads your games from Lutris and starts them through it.",
    );
    for (head, text) in notes {
        page = page.note(head, text);
    }
    for (head, mut items) in rows {
        for item in &mut items {
            if let Entry::Step(s) = item
                && s.wait.as_deref().is_some_and(|w| ON_PAGE_1.contains(&w))
            {
                let go = Action::Go(PageId::YourPc);
                s.buttons.push(ButtonView {
                    label: "Go to page 1".into(),
                    action: go,
                });
            }
        }
        page = page.block(head, items);
    }
    page.kicker = ", required";
    page.footer_note = foot;
    page
}

const WHAT_LUTRIS_IS: &str = "Lutris keeps your games. Foyer shows and starts them.";

/// Off Arch nothing is installed: what is really there is checked, and what is missing is named.
fn lutris_elsewhere(ctx: &Ctx) -> Page {
    let f = ctx.facts;
    let l = &f.lutris;
    let version = l.version.as_deref();
    let good = version.is_some_and(|v| vercmp(v, LUTRIS_MIN) != std::cmp::Ordering::Less);
    let name = format!("Lutris {LUTRIS_MIN} or newer");
    let app = "with your system's own software app.";
    let row = Step::new("lutris.system", &name, "", good).required();
    let row = if good {
        let mut s = row.one_line();
        s.why = format!("You have {}.", version.unwrap_or_default());
        s
    } else {
        let mut s = row.hand().word("Missing");
        s.why = match version {
            Some(v) => {
                s.word = Some("Too old".into());
                format!("You have {v}. Install {LUTRIS_MIN} or newer {app}")
            }
            None if l.program.is_some() => {
                s.word = Some("Not checked".into());
                format!("Its version could not be read. Foyer needs {LUTRIS_MIN} or newer.")
            }
            None if l.flatpak => {
                format!("Foyer cannot use the Flatpak Lutris. Install the normal one {app}")
            }
            None => format!("Install Lutris {LUTRIS_MIN} or newer {app}"),
        };
        s
    };
    let opened = Step::new(
        "lutris.open",
        "Open Lutris once",
        "Its first start",
        l.library,
    )
    .required();
    let opened = if opened.ready {
        let mut s = opened.one_line();
        s.why = "Done".into();
        s
    } else {
        opened
            .hand()
            .after(!good, "Lutris")
            .button("Open Lutris", Action::Start("lutris.open".into()))
    };
    let foot = if !good {
        format!("Foyer shows no games until Lutris {LUTRIS_MIN} or newer is there.")
    } else if !l.library {
        "Foyer shows no games until Lutris has been opened once.".to_owned()
    } else {
        String::new()
    };
    let mut steps: Vec<Entry> = vec![row.into(), opened.into()];
    steps.extend(add_games(l).map(Entry::from));
    if l.flatpak && l.program.is_some() {
        steps.push(flatpak_text());
    }
    let p = &f.programs;
    let missing: Vec<&str> = [
        ("ffmpeg", p.ffmpeg),
        ("mpv", p.mpv),
        ("yt-dlp", p.yt_dlp),
        ("bubblewrap", p.bwrap),
    ]
    .into_iter()
    .filter_map(|(name, there)| (!there).then_some(name))
    .collect();
    let uses = Step::new(
        "lutris.uses",
        "Programs Foyer uses",
        "For trailers, clips and extensions.",
        missing.is_empty(),
    )
    .not_in_all();
    let uses = if uses.ready {
        uses.one_line()
    } else {
        let mut s = uses.hand().word("Optional");
        s.why = format!(
            "For trailers, clips and extensions. Install {} {app}",
            missing.join(", ")
        );
        s
    };
    lutris_page(
        vec![
            (Some("Steps"), steps),
            (Some("Also useful"), vec![uses.into()]),
        ],
        &[("What changes", WHAT_LUTRIS_IS.into())],
        foot,
    )
}

fn flatpak_text() -> Entry {
    Item::Text("The Flatpak Lutris is not used by Foyer. Games added there do not show.".into())
        .into()
}

pub(super) fn lutris(ctx: &Ctx) -> Page {
    let f = ctx.facts;
    if !f.system.arch {
        return lutris_elsewhere(ctx);
    }
    let l = &f.lutris;
    let ours = f.ours_current("foyer-lutris");
    // a Lutris newer than ours is never replaced by an older one
    let newer = f.lutris_newer();
    let replacing = !ours && !newer;
    // Foyer runs with the normal one as well: ours is recommended, and only needed where there is none
    let works = f.lutris_works();

    // without a Lutris here there is nothing to replace
    let installed = ["lutris", "lutris-git", "foyer-lutris"]
        .iter()
        .any(|p| f.has(p));
    let closed = Step::new(
        "lutris.closed",
        "Lutris is closed",
        match installed {
            true => "So it can be replaced",
            false => "Nothing to close",
        },
        !replacing || !l.running,
    )
    .one_line();
    let closed = if works { closed } else { closed.required() };
    let closed = if closed.ready {
        closed
    } else {
        let mut s = closed.hand();
        s.one_line = false;
        s.why = "Close Lutris, then press Check again.".into();
        s
    };
    let copied = !replacing || !l.library || l.backup;
    let mut copy = Step::new(
        "lutris.copy",
        "Library copied",
        "Saved before any change",
        copied,
    )
    .one_line();
    if !l.library {
        copy.why = "Nothing to copy yet".into();
    } else if !copied {
        copy.wait = Some("Our Lutris".into());
        copy.word = Some("Saved first".into());
    }
    let step = Step::new(
        "lutris.ours",
        "Our Lutris",
        match works || ours {
            true => "Recommended. Made for Foyer, uses less memory.",
            false => {
                "Recommended. Made for Foyer, uses less memory. Foyer needs this one or the normal one."
            }
        },
        ours,
    );
    let step = if newer {
        let mut s = step.unavailable("Newer Lutris here");
        s.why = "Yours is newer than ours, so it is left alone. Foyer works with it and uses more memory.".into();
        s
    } else {
        let step = ctx
            .ours(step, "foyer-lutris")
            .after(!f.system.multilib, "32-bit packages")
            .after(replacing && l.running, "Lutris to be closed");
        match works {
            true if !step.older && step.wait.is_none() => step.word("Recommended"),
            true => step,
            false => step.required(),
        }
    };
    // for who does not want ours; with any Lutris here there is nothing to choose
    let normal = (!installed).then(|| {
        let s = Step::new(
            "lutris.normal",
            "The normal Lutris instead",
            "The one from your system's own lists. Foyer works with it and uses more memory.",
            false,
        )
        .not_in_all();
        ctx.repo(s, &["lutris"])
            .after(!f.system.multilib, "32-bit packages")
    });
    let umu = Step::new(
        "lutris.umu",
        "Proton launcher",
        "Runs Windows games",
        f.has("umu-launcher"),
    )
    .required();
    let umu = if umu.ready {
        umu.one_line()
    } else {
        ctx.repo(umu, &["umu-launcher"])
            .after(!f.system.multilib, "32-bit packages")
    };
    let mut opened = Step::new(
        "lutris.open",
        "Open Lutris once",
        "Its first start",
        l.library,
    )
    .required();
    if opened.ready {
        opened.why = "Done".into();
        opened = opened.one_line();
    } else {
        opened = opened
            .hand()
            .after(!works, "Lutris")
            .button("Open Lutris", Action::Start("lutris.open".into()));
    }

    let mut steps: Vec<Entry> = vec![closed.into(), copy.into(), step.into()];
    steps.extend(normal.map(Entry::from));
    steps.extend([umu.into(), opened.into()]);
    steps.extend(add_games(l).map(Entry::from));
    if l.hiding.is_some() {
        let s = Step::new(
            "lutris.hidden",
            "Old Lutris in your home folder",
            "~/.local/bin/lutris starts instead of the installed one. This renames it.",
            false,
        )
        .required()
        .not_in_all()
        // an earlier copy of this name is numbered, not written over
        .line("mv --backup=numbered ~/.local/bin/lutris ~/.local/bin/lutris.before-foyer")
        .after(!works, "Lutris");
        steps.insert(3, s.into());
    }
    if l.flatpak {
        steps.push(flatpak_text());
    }

    // a yt-dlp of the user's own counts
    let unmet: Vec<&str> = USES
        .iter()
        .copied()
        .chain((!f.programs.yt_dlp).then_some("yt-dlp"))
        .filter(|p| f.unmet.iter().any(|u| u == p))
        .collect();
    let uses = Step::new(
        "lutris.uses",
        "Programs Foyer uses",
        "Video, sound and the other parts Foyer runs.",
        unmet.is_empty(),
    )
    .required();
    let uses = if uses.ready {
        uses.one_line()
    } else {
        ctx.repo(uses, &unmet)
    };

    let wine = Step::new(
        "lutris.wine",
        "Wine and tools",
        "For games that do not use Proton.",
        f.programs.wine && f.has("winetricks"),
    )
    .not_in_all();
    let mut extra: Vec<Entry> = vec![uses.into(), ctx.repo(wine, &["wine", "winetricks"]).into()];
    if f.system.distro.id == "cachyos" {
        let proton = Step::new(
            "lutris.proton",
            "CachyOS Proton",
            "A Proton build tuned for this system.",
            f.has("proton-cachyos-slr"),
        )
        .not_in_all();
        extra.push(ctx.repo(proton, &["proton-cachyos-slr"]).into());
    }

    let why = "It uses less memory: its window 85 MB down to 66 MB, its helper for each running game 15.3 MB down to 6.1 MB.";
    let mut notes: Vec<(&str, String)> = vec![("Why ours", why.into())];
    let theirs = ["lutris", "lutris-git"].into_iter().find(|p| f.has(p));
    if newer {
        notes.push((
            "What changes",
            "Nothing is replaced. Your newer Lutris stays.".into(),
        ));
    } else if theirs.is_none() && !f.has("foyer-lutris") {
        // nothing to replace and nothing to put back
        let mut what = WHAT_LUTRIS_IS.to_owned();
        if l.library {
            what.push_str(
                " Your games, library and settings stay, and a copy of the library is saved first.",
            );
        }
        notes.push(("What changes", what));
    } else {
        let undo = if f.appimage.is_none() {
            "Put the normal Lutris back. Foyer is removed with it.".to_owned()
        } else {
            // pacman will not take our Lutris away from under the artwork package
            let first = if f.has("foyer-steamgrid") {
                "sudo pacman -R foyer-steamgrid, then "
            } else {
                ""
            };
            format!(
                "Run {first}sudo pacman -S lutris and answer y when pacman asks to remove foyer-lutris. Foyer then uses the normal Lutris, with more memory."
            )
        };
        let old = theirs.unwrap_or("lutris");
        notes.push((
            "What changes",
            format!("It replaces the Lutris you have. Your games, library and settings stay, and a copy of the library is saved first. If pacman asks to remove {old}, answer y."),
        ));
        notes.push(("To undo", undo));
    }
    let ours_left = works && replacing && f.bundle.contains_key("foyer-lutris");
    let foot = match ours_left {
        true => "Foyer works with the Lutris you have. Ours is recommended.",
        false => {
            "Required. Foyer cannot show or start games without a Lutris, so there is no skip."
        }
    };
    let mut page = lutris_page(
        vec![(Some("Steps"), steps), (Some("Also needed"), extra)],
        &notes,
        foot.into(),
    );
    // only what is recommended is left: that can be left out
    let left = page.steps().iter().any(|s| s.required && !s.ready);
    if ours_left && !left {
        page.skip_text = Some("Foyer uses the Lutris you have, with more memory.");
    }
    page
}

pub(super) fn steam(ctx: &Ctx) -> Page {
    let f = ctx.facts;
    let s = &f.steam;
    let graphics =
        !f.system.spare_graphics && (f.system.no_driver || !f.system.graphics_missing.is_empty());
    let mut steam = Step::new(
        "steam.steam",
        "Steam",
        "Installed and signed in",
        s.installed && s.signed_in,
    )
    .required();
    if !s.installed && !f.system.arch {
        steam.why = "Install Steam with your system's own software app, then sign in once.".into();
        steam = steam.hand().word("Missing");
    } else if !s.installed {
        steam.why = "Install it, then sign in once.".into();
        steam = ctx
            .repo(steam, &["steam"])
            .after(!f.system.multilib, "32-bit packages")
            .after(graphics, "the graphics driver");
    } else if !s.signed_in {
        steam.why = "Open Steam and sign in.".into();
        steam = steam
            .hand()
            .button("Open Steam", Action::Start("steam.steam".into()));
    } else {
        steam = steam.one_line();
    }
    let mut language = Step::new(
        "steam.locale",
        "Language files",
        "Steam can crash without them",
        f.system.locale_utf8,
    )
    .required();
    language = if language.ready {
        language.one_line()
    } else if f.system.arch && f.system.locale_commented {
        language.line(
            "sudo sed -i 's/^#en_US.UTF-8 UTF-8/en_US.UTF-8 UTF-8/' /etc/locale.gen && sudo locale-gen",
        )
    } else {
        let mut l = language.hand();
        l.why = "Add the en_US.UTF-8 language to your system.".into();
        l
    };
    let mut checked: Vec<Entry> = vec![steam.into(), language.into()];
    if s.flatpak {
        checked.push(
            Item::Text("The Flatpak Steam is not supported. Foyer uses the normal one.".into())
                .into(),
        );
    }
    // nothing on the PC tells whether the switch is off, so it is a tip and not a row
    let home = Item::Text(
        "To keep the Home button for Foyer: in Steam, open Settings, Controller, and turn off \u{201c}Guide button focuses Steam\u{201d}.".into(),
    );
    let reclaim = SwitchView {
        id: "reclaim".into(),
        name: "Give back Steam's memory while you play".into(),
        why: "Steam went from 1.8 GB to 0.7 GB with a game running on our test PC. Nothing is installed.".into(),
        on: ctx.on("reclaim", ctx.config.steam_reclaim),
        enabled: true,
    };
    let mut page = Page::titled(
        "Steam",
        "Foyer shows your Steam games and starts them through Steam.",
    )
    .block(Some("Checked"), checked)
    .block(Some("Good to know"), vec![home.into()])
    .block(Some("Your choice"), vec![Item::Switch(reclaim).into()]);
    page.kicker = ", optional";
    page.skip_text = Some("Steam games cannot be played in Foyer.");
    page
}

/// The add-on's installer, as it comes with the image or with the package.
fn installer(ctx: &Ctx) -> Option<String> {
    Some(match &ctx.facts.image {
        Some(image) => {
            let run = quote(image.join("AppRun").to_str()?)?;
            format!("{run} --steam-addon --restart")
        }
        None => "/usr/share/lutris-console/scripts/install-steam-plugin.sh --restart".into(),
    })
}

/// The row that puts the add-on into Steam, or a newer one in the place of the one there. Page 1 shows it as well when it is an update.
fn plugin(ctx: &Ctx, id: &'static str) -> Step {
    let f = ctx.facts;
    let a = &f.addon;
    let installed = a.files && a.enabled;
    let mut step = Step::new(
        id,
        "Foyer's add-on",
        "The part Foyer talks to",
        installed && !a.older,
    );
    if step.ready {
        return step;
    }
    step.older = installed;
    step.why = if step.older {
        "This Foyer comes with a newer one. Steam restarts to load it."
    } else {
        "The part Foyer talks to. Steam restarts to load it."
    }
    .into();
    step = match installer(ctx) {
        Some(line) => step.cmd(Cmd::Line { line, stop: false }),
        None => step.unavailable("Not from this folder"),
    };
    step = step
        .after(!(a.millennium && a.settings), "Steam")
        .after(!a.jq, "jq");
    if f.game_running || f.steam.downloading {
        step = step.unavailable(if f.game_running {
            "A game is running"
        } else {
            "Steam is downloading"
        });
    }
    // it only knows the words of the English Steam
    if foreign(ctx) {
        step.unavailable = Some("English Steam only".into());
    }
    step
}

fn foreign(ctx: &Ctx) -> bool {
    let language = ctx.facts.steam.language.as_deref();
    language.is_some_and(|l| l != "english")
}

/// The add-on in Steam is not the one that came with this Foyer, and Foyer's own update leaves it as it is. Where something else has to
/// come first (Millennium was taken out, or jq), its own page says so: page 1 could not do anything about it.
pub(super) fn newer_addon(ctx: &Ctx) -> Option<Step> {
    if ctx.notes.skips(PageId::SteamAddon) || foreign(ctx) {
        return None;
    }
    let mut step = plugin(ctx, "pc.addon");
    step.name = "Steam add-on".into();
    (step.older && step.wait.is_none()).then_some(step)
}

pub(super) fn addon(ctx: &Ctx) -> Page {
    let f = ctx.facts;
    let a = &f.addon;
    let s = &f.steam;
    let ran = Step::new(
        "addon.ran",
        "Steam has run once",
        "Its folders exist",
        s.ran,
    );
    let ran = if ran.ready {
        ran.one_line()
    } else {
        ran.hand()
            .after(!s.installed, "Steam")
            .button("Open Steam", Action::Start("addon.ran".into()))
    };
    let mill = Step::new(
        "addon.millennium",
        "Millennium",
        "Loads Steam add-ons. Built on your PC, this can take a while.",
        a.millennium,
    );
    let mill = if mill.ready {
        mill
    } else {
        ctx.extra(mill, &["millennium"]).after(!s.ran, "Steam")
    };
    let loaded = a.millennium && a.settings;
    let start = Step::new(
        "addon.start",
        "Start Steam once",
        "Loads Millennium",
        loaded,
    );
    let start = if start.ready {
        start.one_line()
    } else {
        start
            .hand()
            .after(!a.millennium, "Millennium")
            .button("Open Steam", Action::Start("addon.start".into()))
    };
    let installed = a.files && a.enabled;
    let check = Step::new(
        "addon.check",
        "Check that it answers",
        "A quick test",
        a.answers,
    )
    .not_in_all();
    let check = if check.ready {
        check
    } else {
        let mut c = check.after(!installed, "the add-on").hand();
        if installed {
            c.why = "Start Steam, then press Check again.".into();
            c = c.button("Open Steam", Action::Start("addon.check".into()));
        }
        c
    };
    let mut rows: Vec<Entry> = vec![ran.into(), mill.into(), start.into()];
    if !a.jq {
        let jq = Step::new("addon.jq", "jq", "The add-on's installer needs it.", false);
        rows.push(ctx.repo(jq, &["jq"]).into());
    }
    rows.push(plugin(ctx, "addon.plugin").into());
    rows.push(check.into());
    if foreign(ctx) {
        for e in &mut rows {
            if let Entry::Step(step) = e
                && !step.ready
            {
                step.unavailable = Some("English Steam only".into());
            }
        }
    }
    let mut page = Page::titled(
        "Steam add-on",
        "Answers Steam's licence, shader and launch option windows from your controller, and carries frame limits to Steam games.",
    )
    .note(
        "What changes",
        "It changes the Steam program, and a Steam update can break it. It works with Steam in English. If you use the Millennium add-on global_launch_options, it is switched off.",
    )
    .note(
        "If you skip it",
        "You need a mouse for those windows, and PresentMon will not work for Steam games.",
    )
    .block(None, rows);
    page.kicker = ", optional";
    page.skip_text = Some("Nothing is added to Steam.");
    page
}

pub(super) fn overlay(ctx: &Ctx) -> Page {
    let s = &ctx.facts.system;
    let picked = ctx.choice("overlay", usize::from(!ctx.config.in_game_overlay));
    let cards = PickView {
        id: "overlay".into(),
        name: String::new(),
        why: String::new(),
        options: vec![
            (
                "use".into(),
                "Use the overlay".into(),
                "Home opens it on top of your game.".into(),
            ),
            (
                "off".into(),
                "Leave it off".into(),
                "Home opens Foyer instead. In-game notices and radial menus go too.".into(),
            ),
        ],
        picked,
        list: false,
    };
    let test = PadTestView {
        home: true,
        running: ctx.pad_running == Some(true),
        text: if !ctx.pad_heard.is_empty() && ctx.pad_running == Some(true) {
            ctx.pad_heard.to_owned()
        } else if ctx.pad_running == Some(true) {
            "Press Home on your controller now.".into()
        } else {
            "Checks that your controller's Home button is seen.".into()
        },
    };
    let mut items: Vec<Entry> = vec![Item::OverlayPicture.into()];
    let cannot_draw = s.layer_shell == Some(false);
    if cannot_draw {
        items.push(
            Step::new(
                "overlay.layer",
                "Drawing over games",
                "This desktop does not let a program draw over a game. Home opens Foyer instead.",
                false,
            )
            .unavailable("Not on this desktop")
            .into(),
        );
    }
    // no choice where only one can work
    if !cannot_draw {
        items.push(Item::Cards(cards).into());
    }
    items.push(Item::PadTest(test).into());
    let mut page = Page::titled(
        "In-game overlay",
        "Press Home while playing for volume, controllers, sharing and quitting.",
    )
    .note(
        "It needs",
        "Small window scripts while Foyer runs, and permission to read your controller. Nothing is changed for good.",
    )
    .block(None, items);
    if !cannot_draw {
        page.kicker = ", your choice";
        page.go_on = Some(if picked == 0 {
            "Continue with overlay"
        } else {
            "Continue without it"
        });
    }
    page
}

/// Games that take controllers from Steam alone. It changes the folder of a game, so it is never part of a button for more than this.
fn steam_only(ctx: &Ctx) -> Step {
    const OURS: &str = "foyer-steaminput";
    let p = &ctx.facts.pads;
    let have = ctx.facts.good(OURS, p.steam_only);
    let mut step = Step::new(
        "pads.steam-only",
        super::STEAM_ONLY,
        "This game takes controllers only from Steam, and can ignore yours. The fix puts a small file into the game's folder. Games with anti-cheat are left alone.",
        have && p.steam_only_on,
    )
    .not_in_all();
    if step.ready {
        step.why = "It works from the next start of the game. In Steam, switch Steam Input off for the game: Properties, Controller.".into();
        step
    } else if have {
        step.line("systemctl --user enable --now steaminput-shim.timer")
            .word("Off")
    } else {
        ctx.ours(step, OURS)
    }
}

pub(super) fn controllers(ctx: &Ctx) -> Page {
    let f = ctx.facts;
    let p = &f.pads;
    let some = !p.names.is_empty();
    let mut access = Step::new(
        "pads.access",
        "Controller access",
        "Foyer can read it",
        some && p.readable,
    )
    .required();
    access = if access.ready {
        access.one_line()
    } else if !some {
        let mut a = access.hand().word("None plugged in");
        a.why = "Plug in or pair a controller, then press Check again.".into();
        a
    } else if !f.system.arch {
        let mut a = access.hand();
        a.why = "Plug the controller in again. If that does not help, install your system's Steam controller rules.".into();
        a
    } else if !f.has("steam-devices") {
        access.why =
            "Foyer cannot read your controller yet. Unplug it and plug it in after this.".into();
        ctx.repo(access, &["steam-devices"])
            .after(!f.system.multilib, "32-bit packages")
    } else {
        let mut a = access.hand();
        a.why = "Unplug the controller and plug it in again, then press Check again.".into();
        a
    };
    let mut checked: Vec<Entry> = vec![access.into()];
    if p.bluetooth {
        // off Arch there is no package database: whether it is on is all that can be seen
        let have = if f.system.arch {
            f.has("bluez") && f.has("bluez-utils")
        } else {
            p.bluetooth_on
        };
        let mut bt =
            Step::new("pads.bluetooth", "Bluetooth", "On", have && p.bluetooth_on).not_in_all();
        bt = if bt.ready {
            bt.one_line()
        } else if !f.system.arch {
            bt.why = "Turn Bluetooth on in your system's settings, then press Check again.".into();
            bt.hand()
        } else if !have {
            bt.why = "For wireless controllers.".into();
            ctx.repo(bt, &["bluez", "bluez-utils"])
        } else {
            bt.why = "It is installed and off.".into();
            bt.line("sudo systemctl enable --now bluetooth")
        };
        checked.push(bt.into());
    }
    let running = ctx.pad_running == Some(false);
    checked.push(
        Item::PadTest(PadTestView {
            home: false,
            running,
            text: if running && !ctx.pad_heard.is_empty() {
                ctx.pad_heard.to_owned()
            } else if running {
                "Press any button on each controller now.".into()
            } else {
                "Press a button on each one to see that Foyer hears it.".into()
            },
        })
        .into(),
    );

    if !f.system.arch {
        // nothing of the optional parts can be installed or checked from here
        let lead = match (some, p.readable) {
            (false, _) => "No controller is plugged in.",
            (true, false) => {
                "Foyer cannot read your controller yet. The first row says what to do."
            }
            (true, true) => "Your controller already works in Foyer.",
        };
        return Page::titled("Controllers", lead).block(Some("Checked"), checked);
    }
    let mut optional: Vec<Entry> = Vec::new();
    let enabled = p.ip_running && p.ip_enabled;
    let current = f.ours_current("foyer-inputplumber");
    let mut ip = Step::new(
        "pads.inputplumber",
        "Our InputPlumber",
        "Button layouts, radial menus, gyro, stick calibration and player order. It takes over every controller, so layouts you made in Steam can stop matching.",
        current && enabled,
    )
    .not_in_all();
    if !ip.ready {
        if current {
            ip = ip
                .line("sudo systemctl enable --now inputplumber")
                .word("Off");
        } else {
            ip = ctx.ours(ip, "foyer-inputplumber");
            if let Some((theirs, ours)) = f.inputplumber_newer() {
                ip.why.push_str(&format!(
                    " Yours ({theirs}) is newer than the one ours is made from ({ours}): ours does not know controllers and handhelds that were added since."
                ));
            }
            if f.has("inputplumber") {
                ip.why
                    .push_str(" If pacman asks to remove inputplumber, answer y.");
            }
        }
        if !p.remappers.is_empty() {
            ip.why = format!(
                "{} also remaps controllers. Turn it off first, then press Check again.",
                p.remappers.join(" and ")
            );
            ip = ip.after(true, "the other remapper");
        }
        if f.game_running {
            ip = ip.unavailable("A game is running");
        }
    }
    optional.push(ip.into());
    optional.push(steam_only(ctx).into());
    let headers = p.headers_missing.clone();
    // a driver built on this PC is not there until the kernel's headers are too
    let dkms = |mut step: Step, package: &str| -> Step {
        step.ready &= headers.is_none();
        if step.ready {
            return step;
        }
        let mut list = vec![package];
        list.extend(headers.as_deref());
        ctx.extra(step, &list)
    };
    if p.bluetooth {
        let step = Step::new(
            "pads.xpadneo",
            "Xbox controllers over Bluetooth",
            "Adds vibration and battery level for wireless Xbox controllers.",
            f.has("xpadneo-dkms"),
        )
        .not_in_all();
        optional.push(dkms(step, "xpadneo-dkms").into());
    }
    let xone = Step::new(
        "pads.xone",
        "Xbox wireless adapter",
        "Only if you use Microsoft's USB adapter.",
        f.has("xone-dkms"),
    )
    .not_in_all();
    optional.push(dkms(xone, "xone-dkms").into());

    let lead = if !some {
        "No controller is plugged in. These add more once one is."
    } else if !p.readable {
        "Foyer cannot read your controller yet. The first row says what to do."
    } else {
        "Your controller already works in Foyer. These add more."
    };
    Page::titled("Controllers", lead)
        .block(Some("Checked"), checked)
        .block(Some("Optional"), optional)
}
