//! Pages 1 to 6: the PC, Lutris, Steam, its add-on, the overlay and the controllers.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use super::{Cmd, Ctx, Entry, Page, Step, quote};
use crate::facts::{Gpu, USES, Updates};
use crate::model::*;

const PARU_AUR: &str = "https://aur.archlinux.org/packages/paru-bin";

pub(super) fn your_pc(ctx: &Ctx) -> Page {
    let f = ctx.facts;
    let s = &f.system;
    let mut needs: Vec<Step> = Vec::new();
    let mut ready: Vec<Step> = Vec::new();
    let mut push = |step: Step| {
        if step.ready { &mut ready } else { &mut needs }.push(step);
    };
    let waiting = matches!(s.updates, Updates::Waiting(_));

    if s.arch {
        let why = "Installing on an out of date system can break it, so this comes first.";
        let mut step = Step::new("pc.updates", "System updates", why, false)
            .required()
            .cmd(Cmd::First("sudo pacman -Syu".into()));
        match s.updates {
            Updates::Waiting(n) => step.word = Some(format!("{n} waiting")),
            Updates::None => step.ready = true,
            Updates::NotChecked if ctx.notes.updated => step.ready = true,
            // nothing to say either way: offered, and nothing waits for it
            Updates::NotChecked => {
                step.required = false;
                step.all = false;
                step.word = Some("Not checked".into());
                step.why = "Could not check for updates. Update first to be safe.".into();
            }
        }
        push(step);
    } else {
        push(
            Step::new(
                "pc.system",
                &s.name,
                "Foyer Setup installs things only on Arch and CachyOS so far.",
                false,
            )
            .unavailable("Not supported yet"),
        );
    }

    if s.arch {
        let why = "Installs community packages. Needed only for the Steam add-on.";
        let name = format!("AUR helper ({})", s.aur.unwrap_or("paru"));
        let step = Step::new("pc.aur", &name, why, s.aur.is_some());
        push(if s.cachyos {
            ctx.repo(step, &["paru"]).after(waiting, "updates")
        } else if step.ready {
            step
        } else {
            step.hand()
                .button("Open page", Action::OpenUrl(PARU_AUR.into()))
        });
    }

    let session = if s.wayland { " on Wayland" } else { "" };
    let name = format!("{}{session}", s.desktop_name());
    let step = if s.old_plasma {
        Step::new(
            "pc.desktop",
            "KDE Plasma 5",
            "Foyer needs KDE Plasma 6 or newer. Many things do not work here.",
            false,
        )
        .unavailable("Too old")
    } else if s.wayland && s.kde {
        Step::new("pc.desktop", &name, "Your desktop", true).one_line()
    } else if !s.wayland {
        Step::new("pc.desktop", &name, "Foyer needs a Wayland session.", false)
            .required()
            .hand()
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
        let no_driver = *gpu == Gpu::Nvidia && s.no_driver;
        let mut step = Step::new(id, name, "64 and 32-bit", missing.is_empty() && !no_driver);
        // what is not checked cannot be counted as missing at the end
        step.required = s.arch;
        push(if step.ready {
            step.one_line()
        } else if !s.arch {
            let mut step = step.unavailable("Not checked here");
            step.why = "Games need both the 64 and the 32-bit driver.".into();
            step
        } else if no_driver {
            let mut step = step.hand();
            step.why = "Install the NVIDIA driver with your system's own tool first.".into();
            step
        } else {
            // Arch has the older NVIDIA branches only in the community's lists
            let older = |p: &&str| p.starts_with("lib32-nvidia-") && *p != "lib32-nvidia-utils";
            let mut step = if !s.cachyos && missing.iter().any(older) {
                ctx.aur(step, &missing)
            } else {
                ctx.repo(step, &missing)
            };
            step.why = "Games need both the 64 and the 32-bit driver.".into();
            step.after(waiting, "updates")
                .after(!s.multilib, "32-bit packages")
        });
    }

    if s.arch {
        let step = Step::new(
            "pc.multilib",
            "32-bit packages",
            "The multilib list is on",
            s.multilib,
        )
        .required();
        push(if s.multilib {
            step.one_line()
        } else {
            let mut step = step;
            step.why = "Steam and many games need the multilib list.".into();
            if s.multilib_commented {
                step.cmd(Cmd::First(
                    "sudo sed -i '/^#\\[multilib\\]$/,/^#Include/ s/^#//' /etc/pacman.conf && sudo pacman -Syu"
                        .into(),
                ))
            } else {
                step.why = "Add the multilib list to /etc/pacman.conf, then update.".into();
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

    // what cannot be done here is not a thing to do, and what is optional is not "needed"
    let (away, needs): (Vec<Step>, Vec<Step>) =
        needs.into_iter().partition(|s| s.unavailable.is_some());
    let (needs, optional): (Vec<Step>, Vec<Step>) = needs.into_iter().partition(|s| s.required);
    let lead = match needs.len() {
        _ if !s.arch => "Foyer Setup cannot install packages on this system.".to_owned(),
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
    Page::titled(
        "Your PC",
        &format!("Foyer Setup checked what is already here.\n{lead}"),
    )
    .block(Some("Needs doing"), entries(needs))
    .block(Some("Optional"), entries(optional))
    .block(Some("Not on this PC"), entries(away))
    .block(Some("Already ready"), entries(ready))
}

pub(super) fn lutris(ctx: &Ctx) -> Page {
    let f = ctx.facts;
    let l = &f.lutris;
    let ours = f.ours_current("foyer-lutris");
    // a Lutris newer than ours is never replaced by an older one
    let newer = f.lutris_newer();
    let arch = f.system.arch;
    let replacing = !ours && !newer && arch;

    let closed = Step::new(
        "lutris.closed",
        "Lutris is closed",
        "So it can be replaced",
        !replacing || !l.running,
    )
    .required()
    .one_line();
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
        "The lower-memory build that Foyer needs.",
        ours,
    )
    .required();
    let step = if newer {
        let mut s = step.unavailable("Newer Lutris here");
        s.required = false;
        s.why = "Yours is newer than ours, so it is left alone. Foyer works with it and uses more memory.".into();
        s
    } else {
        ctx.ours(step, "foyer-lutris")
            .after(!f.system.multilib && f.system.arch, "32-bit packages")
            .after(replacing && l.running, "Lutris to be closed")
    };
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
        opened = if arch || ours || newer {
            opened
                .hand()
                .after(!ours && !newer, "our Lutris")
                .button("Open Lutris", Action::Start("lutris.open".into()))
        } else {
            opened.unavailable("Only on Arch and CachyOS so far")
        };
    }

    let mut steps: Vec<Entry> = vec![step.into(), umu.into(), opened.into()];
    // where nothing is replaced, nothing is closed, copied or renamed
    if arch || ours || newer {
        steps.splice(0..0, [closed.into(), copy.into()]);
    }
    if l.hiding.is_some() && (arch || ours || newer) {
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
        .after(replacing, "our Lutris");
        steps.insert(3, s.into());
    }
    if l.flatpak {
        steps.push(
            Item::Text(
                "The Flatpak Lutris is not used by Foyer. Games added there do not show.".into(),
            )
            .into(),
        );
    }

    let unmet: Vec<&str> = USES
        .iter()
        .copied()
        .chain(["yt-dlp"])
        .filter(|p| f.unmet.iter().any(|u| u == p))
        .collect();
    let mut uses = Step::new(
        "lutris.uses",
        "Programs Foyer uses",
        "Video, sound and the other parts Foyer runs.",
        unmet.is_empty() && f.system.arch,
    )
    .required();
    if uses.ready {
        uses = uses.one_line();
    } else if f.system.arch {
        uses = uses.cmd(Cmd::Repo(unmet.iter().map(|p| (*p).to_owned()).collect()));
    } else {
        uses = uses.unavailable("Only on Arch and CachyOS so far");
    }

    let wine = Step::new(
        "lutris.wine",
        "Wine and tools",
        "For games that do not use Proton.",
        f.programs.wine && f.has("winetricks"),
    )
    .not_in_all();
    let mut extra: Vec<Entry> = vec![uses.into(), ctx.repo(wine, &["wine", "winetricks"]).into()];
    if f.system.cachyos {
        let proton = Step::new(
            "lutris.proton",
            "CachyOS Proton",
            "A Proton build tuned for this system.",
            f.has("proton-cachyos-slr"),
        )
        .not_in_all();
        extra.push(ctx.repo(proton, &["proton-cachyos-slr"]).into());
    }

    let mut page = Page::titled(
        "Lutris",
        "Foyer reads your games from Lutris and starts them through it.",
    )
    .note(
        "Why ours",
        "It uses less memory: its window 85 MB down to 66 MB, its helper for each running game 15.3 MB down to 6.1 MB.",
    );
    if newer {
        page = page.note(
            "What changes",
            "Nothing is replaced. Your newer Lutris stays.",
        );
    } else if arch {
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
        page = page
            .note(
                "What changes",
                "It replaces the Lutris you have. Your games, library and settings stay, and a copy of the library is saved first. If pacman asks to remove lutris, answer y.",
            )
            .note("To undo", &undo);
    }
    let mut page = page
        .block(Some("Steps"), steps)
        .block(Some("Also needed"), extra);
    page.kicker = ", required";
    page.footer_note =
        "Required. Foyer cannot show or start games without it, so there is no skip.".into();
    page
}

pub(super) fn steam(ctx: &Ctx) -> Page {
    let f = ctx.facts;
    let s = &f.steam;
    let graphics = f.system.no_driver || !f.system.graphics_missing.is_empty();
    let mut steam = Step::new(
        "steam.steam",
        "Steam",
        "Installed and signed in",
        s.installed && s.signed_in,
    )
    .required();
    if !s.installed {
        steam.why = "Install it, then sign in once.".into();
        steam = ctx
            .repo(steam, &["steam"])
            .after(!f.system.multilib && f.system.arch, "32-bit packages")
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
    // nothing on the PC tells whether the switch is off
    let home = Step::new(
        "steam.home",
        "Free the Home button",
        "In Steam, open Settings, Controller, and turn off \u{201c}Guide button focuses Steam\u{201d}.",
        false,
    )
    .hand()
    .button("Open Steam", Action::Start("steam.home".into()))
    .after(!s.installed, "Steam");
    let reclaim = SwitchView {
        id: "reclaim".into(),
        name: "Give back Steam's memory while you play".into(),
        why: "Steam went from 1.8 GB to 0.7 GB with a game running on our test PC. Nothing is installed.".into(),
        on: ctx.on("reclaim", ctx.config.steam_reclaim),
        enabled: true,
    };
    Page::titled(
        "Steam",
        "Foyer shows your Steam games and starts them through Steam.",
    )
    .block(Some("Checked"), checked)
    .block(Some("Needs you"), vec![home.into()])
    .block(Some("Your choice"), vec![Item::Switch(reclaim).into()])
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
        ctx.aur(mill, &["millennium"]).after(!s.ran, "Steam")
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
    let mut plugin = Step::new(
        "addon.plugin",
        "Foyer's add-on",
        "The part Foyer talks to",
        installed,
    );
    if !installed {
        plugin.why = "The part Foyer talks to. Steam restarts to load it.".into();
        match installer(ctx) {
            Some(line) => plugin = plugin.line(line),
            None => plugin = plugin.unavailable("Not from this folder"),
        }
        if let Some(Cmd::Line { stop, .. }) = &mut plugin.cmd {
            *stop = false;
        }
        plugin = plugin.after(!loaded, "Steam").after(!a.jq, "jq");
        if f.game_running || s.downloading {
            let word = if f.game_running {
                "A game is running"
            } else {
                "Steam is downloading"
            };
            plugin = plugin.unavailable(word);
        }
    }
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
    rows.push(plugin.into());
    rows.push(check.into());
    if s.language.as_deref().is_some_and(|l| l != "english") {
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
        "Answers Steam's licence and shader windows from your controller, and carries frame limits to Steam games.",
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
    } else if !f.has("steam-devices") {
        access.why =
            "Foyer cannot read your controller yet. Unplug it and plug it in after this.".into();
        ctx.repo(access, &["steam-devices"])
            .after(!f.system.multilib && f.system.arch, "32-bit packages")
    } else {
        let mut a = access.hand();
        a.why = "Unplug the controller and plug it in again, then press Check again.".into();
        a
    };
    let mut checked: Vec<Entry> = vec![access.into()];
    if p.bluetooth {
        let have = f.has("bluez") && f.has("bluez-utils");
        let mut bt =
            Step::new("pads.bluetooth", "Bluetooth", "On", have && p.bluetooth_on).not_in_all();
        bt = if bt.ready {
            bt.one_line()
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
            if f.has("inputplumber") && f.system.arch {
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
    let headers = p.headers_missing.clone();
    // a driver built on this PC is not there until the kernel's headers are too
    let dkms = |mut step: Step, package: &str| -> Step {
        step.ready &= headers.is_none();
        if step.ready {
            return step;
        }
        let mut list = vec![package];
        list.extend(headers.as_deref());
        if f.system.cachyos {
            ctx.repo(step, &list)
        } else {
            ctx.aur(step, &list)
        }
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
