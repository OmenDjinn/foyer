//! The second page: the official extensions, each with a switch, and the games of the system's Lutris. All of it can wait.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use super::{Ctx, Entry, Page, Step, switch};
use crate::facts::Tool;
use crate::model::*;
use lco_parts::check::Word;
use lco_parts::list::Section;
use lco_parts::parts::{KNOWN, Known, LUDUSAVI, PRESENTMON, SCSKILLER, SPOTIFY, STEAM_ADDON};

/// The add-on only knows the words of the English Steam.
fn foreign(ctx: &Ctx) -> bool {
    let language = ctx.facts.steam.language.as_deref();
    language.is_some_and(|l| l != "english")
}

/// One line on what it does.
fn what(k: &Known) -> &'static str {
    match k.id {
        PRESENTMON => "Limits and measures the frame rate of a game.",
        SCSKILLER => "Prepares a game's shaders, so that it stutters less the first time.",
        LUDUSAVI => "Backs up the saves of your games.",
        SPOTIFY => "Shows the song that plays and your playlists.",
        STEAM_ADDON => "Steam's questions, friends and launch options inside Foyer.",
        _ => k.summary,
    }
}

/// Where to find it once it is there.
fn hint(k: &Known) -> &'static str {
    match k.id {
        PRESENTMON => "In the launch options of a game, and in the guide while you play.",
        LUDUSAVI => "In Foyer: Tools, Save backups.",
        SPOTIFY => "Its tile is in Foyer's Media. Sign in once in the Spotify app.",
        SCSKILLER => "In Foyer: Shaders. The first time it fetches a compression library.",
        STEAM_ADDON => "It works from the next start of Steam.",
        _ => k.summary,
    }
}

/// What has to be there before it. Only what is missing.
fn before(ctx: &Ctx, k: &Known) -> Vec<Step> {
    let f = ctx.facts;
    match k.id {
        SCSKILLER if !f.programs.fuse3 => {
            let fuse = Step::new("ext.fuse", "fuse3", "Starts SCSKiller.", false);
            vec![ctx.repo(fuse, &["fuse3"]).quiet()]
        }
        LUDUSAVI if !f.programs.rclone => {
            let why = "Reaches your cloud, when you want your saves there too.";
            let rclone = Step::new("ext.rclone", "rclone", why, false);
            vec![ctx.repo(rclone, &["rclone"]).quiet()]
        }
        SPOTIFY if !f.programs.spotify => {
            let why = "Plays the music. Foyer shows it and steers it.";
            let app = Step::new("ext.spotify-app", "The Spotify app", why, false);
            vec![if f.system.tool == Tool::Pacman {
                ctx.repo(app, &["spotify-launcher"]).quiet()
            } else {
                app.hand()
                    .word("By hand")
                    .why("Plays the music. Install it from your system's software app.")
            }]
        }
        STEAM_ADDON => {
            let mut rows = Vec::new();
            if !f.steam.ran {
                let why = "It makes its folders then.";
                let ran = Step::new("ext.ran", "Start Steam once", why, false);
                rows.push(ran.hand().button("Open Steam", Action::OpenSteam));
            }
            if !f.addon.millennium {
                let why = "Loads add-ons into Steam. Built on your PC, this can take a while.";
                let mill = Step::new("ext.millennium", "Millennium", why, false);
                rows.push(if f.system.tool == Tool::Pacman {
                    ctx.extra(mill, &["millennium"])
                        .after(!f.steam.ran, "Steam")
                        .quiet()
                } else {
                    let why = "Loads add-ons into Steam. Install it as its page says.";
                    mill.hand().why(why).button(
                        "Open page",
                        Action::OpenUrl("https://docs.steambrew.app/users/installing".into()),
                    )
                });
            } else if !f.addon.settings {
                let why = "Millennium writes its settings when Steam starts with it.";
                let start = Step::new("ext.start", "Start Steam with Millennium", why, false);
                rows.push(start.hand().button("Open Steam", Action::OpenSteam));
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
    let step = step
        .after(!f.addon.millennium, "Millennium")
        .after(!f.addon.settings, "Steam");
    if f.game_running {
        step.unavailable("A game is running")
    } else if f.steam.downloading {
        step.unavailable("Steam is downloading")
    } else {
        step
    }
}

pub(super) fn extras(ctx: &Ctx) -> Page {
    let f = ctx.facts;
    // each with what belongs to it; the rows that are only commands stand under the switch they are for
    let mut list: Vec<Entry> = Vec::new();
    let mut addon = false;
    for k in KNOWN.iter().filter(|k| k.section == Section::Extension) {
        let Some(v) = f.parts.view(k.id) else {
            continue;
        };
        let missing = v.report.word == Word::Missing;
        let steam = k.id == STEAM_ADDON;
        // it has nowhere to go
        if steam && missing && !f.steam.installed {
            continue;
        }
        let mut step = ctx.part(Step::new(k.id, k.name, what(k), false), k.id);
        if step.ready {
            list.push(step.why(hint(k)).into());
            continue;
        }
        if steam {
            step = match foreign(ctx) {
                true => step.unavailable("English Steam only"),
                false => steam_first(ctx, step),
            };
            // (its text says "waits for Steam": the command closes it and starts it again)
            if matches!(v.report.word, Word::Later(_)) {
                step.why = "It is here. Steam is started again and then reads it.".into();
            }
        }
        // something of it is here and not in order
        if !missing {
            list.push(step.into());
            continue;
        }
        if step.unavailable.is_some() && !(steam && !foreign(ctx)) {
            if k.id == LUDUSAVI {
                step.why += " The normal Ludusavi, from Flathub, works in Foyer too.";
            }
            list.push(step.into());
            continue;
        }
        let id = format!("ext.{}", k.id);
        let on = ctx.on(&id, false);
        list.push(switch(&id, k.name, what(k), on));
        if on {
            addon |= steam;
            list.extend(before(ctx, k).into_iter().map(Entry::from));
            step.name = format!("Install {}", k.name);
            step.why = match (v.aside.is_some() || v.packed, steam) {
                (true, _) => "It came with Foyer, so nothing is downloaded.",
                (_, true) => "Fetched from the internet and checked. Steam restarts to load it.",
                _ => "Fetched from the internet and checked.",
            }
            .into();
            list.push(step.quiet().into());
        }
    }
    let steps: Vec<Step> = (list.iter())
        .filter_map(|e| match e {
            Entry::Step(s) => Some(s.clone()),
            Entry::Item(_) => None,
        })
        .collect();
    let many = steps.len();
    // what they all wait for, above them
    let first = ctx.with_the_basics(steps);
    let first = first[..first.len() - many].iter().cloned();

    let mut page = Page::titled(
        "Extras",
        "Switch on what you want. You can add or remove each one later in Foyer: Tools, Extensions.",
    );
    if addon {
        page = page.note(
            "The Steam add-on",
            "It changes the Steam program through Millennium, and a Steam update can break it. It works with Steam in English. If you use the Millennium add-on global_launch_options, it is switched off.",
        );
    }
    let mut games = Vec::new();
    if let Some(n) = f.their_games.filter(|n| *n > 0) {
        let n = match n {
            1 => "1 game is".to_owned(),
            n => format!("{n} games are"),
        };
        games.push(switch(
            "sync",
            "Bring the games of your Lutris",
            &format!(
                "{n} in the Lutris of your system. Foyer has its own, and this keeps the two the same. No game file is moved."
            ),
            ctx.on("sync", ctx.config.lutris_sync),
        ));
    }
    page = page
        .block(Some("Comes first"), first.map(Entry::from).collect())
        .block(Some("Your games"), games)
        .block(Some("Extensions"), list);
    page.kicker = ", optional";
    page.all = "Add and continue";
    page
}
