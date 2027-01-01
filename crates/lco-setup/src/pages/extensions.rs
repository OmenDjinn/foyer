//! The official extensions, all on one page: each with a switch, fetched when the button is pressed.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use super::{Cmd, Ctx, Entry, Page, Step};
use crate::model::*;
use lco_parts::check::Word;
use lco_parts::list::Section;
use lco_parts::parts::{KNOWN, Known, LUDUSAVI, SCSKILLER, SPOTIFY, STEAM_ADDON};

pub(super) fn all() -> impl Iterator<Item = &'static Known> {
    KNOWN.iter().filter(|k| k.section == Section::Extension)
}

/// The id of its switch.
pub(super) fn switch_of(id: &str) -> String {
    format!("ext.{id}")
}

/// The add-on only knows the words of the English Steam.
fn foreign(ctx: &Ctx) -> bool {
    let language = ctx.facts.steam.language.as_deref();
    language.is_some_and(|l| l != "english")
}

/// What there is to know once it is there.
fn hint(k: &Known) -> &'static str {
    match k.id {
        LUDUSAVI => {
            "Switch it on in Foyer: Settings, Save backups. Your cloud is set up in Ludusavi's own window, under Other."
        }
        SPOTIFY => "Its tile is in the Media channel. Sign in once in the Spotify app.",
        SCSKILLER => {
            "Its page is Shaders. The first time it downloads a compression library of its own."
        }
        _ => k.summary,
    }
}

/// What has to be there before it, from the system's lists. Only what is missing.
fn before(ctx: &Ctx, k: &Known) -> Vec<Step> {
    let f = ctx.facts;
    match k.id {
        SCSKILLER if !f.programs.fuse3 => {
            let fuse = Step::new("ext.fuse", "fuse3", "Starts SCSKiller.", false);
            vec![ctx.repo(fuse, &["fuse3"])]
        }
        LUDUSAVI if !f.programs.rclone => {
            let why = "Reaches your cloud, when you switch smart sync on.";
            let rclone = Step::new("ext.rclone", "rclone", why, false);
            vec![ctx.repo(rclone, &["rclone"])]
        }
        SPOTIFY if !f.programs.spotify => {
            let why = "Plays the music. Foyer's part shows it and steers it.";
            let app = Step::new("ext.spotify-app", "The Spotify app", why, false);
            vec![ctx.repo(app, &["spotify-launcher"])]
        }
        STEAM_ADDON => {
            let mut rows = Vec::new();
            if !f.steam.ran {
                let ran = Step::new(
                    "ext.ran",
                    "Start Steam once",
                    "It makes its folders then.",
                    false,
                );
                rows.push(
                    ran.hand()
                        .button("Open Steam", Action::Start("ext.ran".into())),
                );
            }
            if !f.addon.millennium {
                let why = "Loads add-ons into Steam. Built on your PC, this can take a while.";
                let mill = Step::new("ext.millennium", "Millennium", why, false);
                rows.push(
                    ctx.extra(mill, &["millennium"])
                        .after(!f.steam.ran, "Steam"),
                );
            } else if !f.addon.settings {
                let why = "Millennium writes its settings when Steam starts with it.";
                let start = Step::new("ext.start", "Start Steam with Millennium", why, false);
                rows.push(
                    start
                        .hand()
                        .button("Open Steam", Action::Start("ext.start".into())),
                );
            }
            rows
        }
        _ => Vec::new(),
    }
}

/// Restarting Steam under a game or a download would stop it.
fn steam_first(ctx: &Ctx, step: Step) -> Step {
    let f = ctx.facts;
    if step.ready {
        return step;
    }
    let mut step = step.after(!f.addon.millennium, "Millennium");
    step = step.after(!f.addon.settings, "Steam");
    if f.game_running {
        step.unavailable("A game is running")
    } else if f.steam.downloading {
        step.unavailable("Steam is downloading")
    } else {
        step
    }
}

pub(super) fn extensions(ctx: &Ctx) -> Page {
    let f = ctx.facts;
    let mut here: Vec<Entry> = Vec::new();
    let mut more: Vec<Entry> = Vec::new();
    let mut addon = false;
    for k in all() {
        let Some(v) = f.parts.view(k.id) else {
            continue;
        };
        let missing = v.report.word == Word::Missing;
        let steam = k.id == STEAM_ADDON;
        // it has nowhere to go
        if steam && missing && !f.steam.installed {
            continue;
        }
        let mut step = ctx.part(Step::new(k.id, k.name, k.summary, false), k.id);
        if step.ready {
            step.why = hint(k).into();
            here.push(step.into());
            continue;
        }
        if steam {
            step = match foreign(ctx) {
                true => step.unavailable("English Steam only"),
                false => steam_first(ctx, step),
            };
            // (its text says "waits for Steam": the command closes it and starts it again)
            if matches!(v.report.word, Word::Later(_)) {
                step.why = "It is here. Run restarts Steam, which then reads it.".into();
            }
        }
        // something of it is here and not in order
        if !missing {
            here.push(step.into());
            continue;
        }
        if step.unavailable.is_some() && !(steam && !foreign(ctx)) {
            if k.id == LUDUSAVI {
                step.why += " The normal Ludusavi, from Flathub, works in Foyer too.";
            }
            more.push(step.into());
            continue;
        }
        addon |= steam;
        let id = switch_of(k.id);
        let on = ctx.on(&id, false);
        more.push(
            Item::Switch(SwitchView {
                id,
                name: k.name.into(),
                why: k.summary.into(),
                on,
                enabled: true,
            })
            .into(),
        );
        if on {
            more.extend(before(ctx, k).into_iter().map(Entry::from));
            step.name = format!("Install {}", k.name);
            step.why = match (&v.aside, steam) {
                (Some(_), _) => "It came with Foyer, so nothing is downloaded.",
                (None, true) => "Fetched from the internet and checked. Steam restarts to load it.",
                (None, false) => "Fetched from the internet and checked. No password is needed.",
            }
            .into();
            more.push(step.into());
        }
    }
    let mut page = Page::titled(
        "Extensions",
        "Switch on what you want. Foyer works without them, and you can add or remove each one later in Foyer: Settings, Extensions.",
    );
    if addon {
        page = page.note(
            "The Steam add-on",
            "It changes the Steam program through Millennium, and a Steam update can break it. It works with Steam in English. If you use the Millennium add-on global_launch_options, it is switched off.",
        );
    }
    page = page
        .block(Some("You can add"), more)
        .block(Some("Already here"), here);
    page.kicker = ", optional";
    page.wanted = page.steps().iter().any(|s| s.runnable());
    page
}

/// Was one switched on here that is not there?
pub(super) fn chosen(ctx: &Ctx) -> bool {
    all().any(|k| ctx.on(&switch_of(k.id), false) && !ctx.facts.parts.usable(k.id))
}

/// Is this command one that restarts Steam?
pub(crate) fn restarts_steam(cmd: &Cmd) -> bool {
    matches!(cmd, Cmd::Parts { ids, .. } if ids.contains(&STEAM_ADDON))
}
