//! Page 2: everything Foyer needs to show and start games, with one button: Lutris, Foyer's parts that go with it, and the service for
//! the controllers.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use super::{Ctx, Entry, IP, IP_ROW, Page, Step, quote};
use crate::facts::bundle::vercmp;
use crate::facts::{LUTRIS_MIN, Lutris, USES};
use crate::model::*;
use lco_parts::parts::{CONTROLLERS, DOWNLOADS, LUTRIS, PICTURES};

/// The switch of the controller service.
const IP_SWITCH: &str = "ip";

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

/// The page out of its rows. `works`: a Lutris is there that Foyer can use.
fn page(ctx: &Ctx, rows: Vec<(Option<&str>, Vec<Entry>)>, works: bool, foot: String) -> Page {
    let mut page = Page::titled(
        "Lutris",
        "Foyer reads your games from Lutris and starts them through it. One button sets up all of this page.",
    )
    .note(
        "Why ours",
        "It uses less memory: its window 85 MB down to 66 MB, its helper for each running game 15.3 MB down to 6.1 MB.",
    );
    let copies = match ctx.facts.lutris.library {
        true => " A copy of your library is saved first.",
        false => "",
    };
    page = page.note(
        "What changes",
        &format!("No Lutris is replaced. Ours lies beside the one of your system, in your home folder, and Foyer uses it. Both show the same games.{copies}"),
    );
    if page_replaces(ctx) {
        page = page.note(
            "Your InputPlumber",
            "Ours takes the place of the inputplumber you have. If pacman asks to remove it, answer y.",
        );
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
    let steps = page.steps();
    let wanted = steps.iter().any(|s| s.all && s.runnable());
    let needed = steps.iter().any(|s| s.required && !s.ready);
    page.wanted = wanted;
    page.footer_note = foot;
    // only what is recommended is left: that can wait
    if works && wanted && !needed {
        page.skip_text =
            Some("Foyer goes on with what is here. You can add the rest later, here or in Foyer.");
    }
    page
}

/// Our Lutris and what belongs around it: the library is copied before, and its first start makes one where there is none. `works`:
/// the Lutris of the system can do what ours needs.
fn ours(ctx: &Ctx, works: bool) -> (Step, Step, Step) {
    let l = &ctx.facts.lutris;
    let have = ctx.facts.parts.ours(LUTRIS);
    let step = Step::new(
        "lutris.ours",
        "Our Lutris",
        "Recommended. Made for Foyer, uses less memory.",
        have,
    );
    let step = if have {
        step
    } else if ctx.facts.lutris_newer() {
        let mut s = step.unavailable("Newer Lutris here");
        s.why = "Yours is newer than ours, so ours stays away from its library. Foyer works with yours and uses more memory.".into();
        s
    } else {
        let mut s = ctx.part(step, LUTRIS).after(!works, "Lutris");
        if works && s.unavailable.is_none() && ctx.facts.parts.usable(LUTRIS) {
            // the normal one is there and works: no more is to be said
            s.why = "Recommended. Made for Foyer, uses less memory.".into();
            s.word = Some("Recommended".into());
        }
        s
    };
    let copied = have || !l.library || l.backup || step.unavailable.is_some();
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
        copy.wait = Some("our Lutris".into());
        copy.word = Some("Saved first".into());
    }
    let mut open = Step::new(
        "lutris.open",
        "Lutris's first start",
        "It makes your library. No window opens.",
        l.library,
    )
    .required();
    if open.ready {
        open.why = "Done".into();
        open = open.one_line();
    } else {
        let fetched = ctx.facts.parts.fetched(LUTRIS).and(l.program.as_deref());
        let program = fetched
            .and_then(|p| quote(p.to_str()?))
            .unwrap_or_else(|| "lutris".into());
        open = open
            .line(format!("{program} --list-games"))
            .after(!works, "Lutris");
    }
    (copy, step, open)
}

/// The two parts that every page with games or files uses.
fn beside(ctx: &Ctx, works: bool) -> Vec<Entry> {
    [
        (
            "lutris.downloads",
            "Downloads",
            "Fetches files for Foyer.",
            DOWNLOADS,
        ),
        (
            "lutris.pictures",
            "Game pictures",
            "Finds covers and logos for your games.",
            PICTURES,
        ),
    ]
    .map(|(row, name, why, id)| {
        let mut s = ctx.part(Step::new(row, name, why, false), id);
        if ctx.facts.parts.usable(id) && !s.ready {
            // the one of the system will do
            s.why = why.into();
            s.word = Some("Recommended".into());
        }
        // it is tried together with a Lutris
        s.after(id == PICTURES && !works, "Lutris").into()
    })
    .into()
}

/// Ours is still to come, and the normal one is here.
fn page_replaces(ctx: &Ctx) -> bool {
    ctx.facts.has("inputplumber")
        && ctx.facts.system.arch
        && ctx.on(IP_SWITCH, true)
        && !ctx.facts.parts.ours(CONTROLLERS)
}

/// The service for the controllers. It is part of the button unless it is switched off, or cannot run here.
fn controllers(ctx: &Ctx) -> Vec<Entry> {
    const NAME: &str = "Our InputPlumber";
    const DOES: &str = "Button layouts, radial menus, gyro, stick calibration and player order.";
    let f = ctx.facts;
    let p = &f.pads;
    let have = f.parts.ours(CONTROLLERS) || f.ours_current(IP);
    let mut step = Step::new(IP_ROW, NAME, DOES, have && p.ip_running && p.ip_enabled);
    if step.ready {
        return vec![step.into()];
    }
    if !f.system.arch {
        step = step.unavailable("Not on this system yet");
        step.why = format!("{DOES} Without it your controllers work in Foyer as they do now.");
        return vec![step.into()];
    }
    let on = ctx.on(IP_SWITCH, true);
    let mut list: Vec<Entry> = vec![
        Item::Switch(SwitchView {
            id: IP_SWITCH.into(),
            name: "Controller support".into(),
            why: format!(
                "{DOES} It takes over every controller, so layouts you made in Steam can stop matching."
            ),
            on,
            enabled: true,
        })
        .into(),
    ];
    if !on {
        return list;
    }
    if have {
        step.why = "It is installed and off.".into();
        step = step
            .line("sudo systemctl enable --now inputplumber")
            .word("Off");
    } else {
        step.why = "A service of your system, so it needs your password.".into();
        step = ctx.ours(step, IP);
        if let Some((theirs, ours)) = f.inputplumber_newer() {
            step.why.push_str(&format!(
                " Yours ({theirs}) is newer than the one ours is made from ({ours}): ours does not know controllers and handhelds that were added since."
            ));
        }
    }
    if !p.remappers.is_empty() {
        step.why = format!(
            "{} also remaps controllers. Turn it off first, then press Check again.",
            p.remappers.join(" and ")
        );
        step = step.after(true, "the other remapper");
    }
    if f.game_running {
        step = step.unavailable("A game is running");
    }
    list.push(step.into());
    list
}

fn flatpak_text() -> Entry {
    Item::Text("The Flatpak Lutris is not used by Foyer. Games added there do not show.".into())
        .into()
}

/// Off Arch no package is installed: what is really there is checked, and what is missing is named.
fn elsewhere(ctx: &Ctx) -> Page {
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
    let foot = if !good {
        format!("Foyer shows no games until Lutris {LUTRIS_MIN} or newer is there.")
    } else if !l.library {
        "Foyer shows no games until Lutris has been started once.".to_owned()
    } else {
        String::new()
    };
    let (copy, ours, open) = ours(ctx, good);
    let mut steps: Vec<Entry> = vec![row.into(), copy.into(), ours.into(), open.into()];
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
    let mut also = beside(ctx, good);
    also.push(uses.into());
    page(
        ctx,
        vec![
            (Some("Lutris"), steps),
            (Some("Also useful"), also),
            (Some("Controllers"), controllers(ctx)),
        ],
        good,
        foot,
    )
}

pub(super) fn lutris(ctx: &Ctx) -> Page {
    let f = ctx.facts;
    if !f.system.arch {
        return elsewhere(ctx);
    }
    let l = &f.lutris;
    let works = f.lutris_works();
    let multilib = !f.system.multilib;
    let mut system = Step::new(
        "lutris.system",
        "Lutris",
        "Starts your games, and brings what our own needs.",
        works,
    )
    .required();
    system = if works {
        system.why = "Installed".into();
        system.one_line()
    } else {
        ctx.repo(system, &["lutris"])
            .after(multilib, "32-bit packages")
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
            .after(multilib, "32-bit packages")
    };
    let (copy, ours, open) = ours(ctx, works);
    let recommended = ours.runnable();
    let mut steps: Vec<Entry> = vec![
        system.into(),
        umu.into(),
        copy.into(),
        ours.into(),
        open.into(),
    ];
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
        steps.insert(2, s.into());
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
    let mut also: Vec<Entry> = vec![uses.into()];
    also.extend(beside(ctx, works));

    let wine = Step::new(
        "lutris.wine",
        "Wine and tools",
        "For games that do not use Proton.",
        f.programs.wine && f.has("winetricks"),
    )
    .not_in_all();
    let mut extra: Vec<Entry> = vec![ctx.repo(wine, &["wine", "winetricks"]).into()];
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

    let foot = match (works, recommended) {
        (false, _) => {
            "Required. Foyer cannot show or start games without a Lutris, so there is no skip."
        }
        (true, true) => "Foyer works with the Lutris you have. Ours is recommended.",
        (true, false) => "",
    };
    page(
        ctx,
        vec![
            (Some("Lutris"), steps),
            (Some("Also needed"), also),
            (Some("Controllers"), controllers(ctx)),
            (Some("Optional"), extra),
        ],
        works,
        foot.into(),
    )
}
