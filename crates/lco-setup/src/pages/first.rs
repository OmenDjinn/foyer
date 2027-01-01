//! The first page: what came with Foyer, and what this PC still needs. One button sees to all of it.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use super::{Cmd, Ctx, Entry, Page, Step, switch};
use crate::facts::{Lock, System, Tool};
use crate::model::*;
use lco_parts::check::Word;
use lco_parts::list::Section;
use lco_parts::parts::{
    BROWSER, CONTROLLERS, IRIS, KNOWN, LUMEN, LUTRIS_BASE, NXE, RECORDER, STEAMINPUT,
};

/// Brave's own installer, for the systems it has packages for: it adds their list and installs the browser from there, so the system
/// keeps it up to date.
const BRAVE: &str = "(curl -fsS https://dl.brave.com/install.sh || wget -qO- https://dl.brave.com/install.sh) | FLAVOR=origin sh";
/// The Steam Input fix does nothing before this.
const TIMER: &str = "systemctl --user enable --now steaminput-shim.timer";

/// The list of 32-bit packages, which Arch and its relatives keep apart.
fn multilib(ctx: &Ctx) -> Option<Step> {
    let s = &ctx.facts.system;
    if !s.arch || s.multilib {
        return None;
    }
    let step = Step::new(
        "pc.multilib",
        "32-bit packages",
        "Steam and many games need the multilib list.",
        false,
    )
    .required();
    Some(if s.multilib_commented {
        step.word("Off")
            .cmd(Cmd::First(format!(
                "sudo sed -i '/^#\\[multilib\\]$/,/^#Include/ s/^#//' /etc/pacman.conf && {}",
                s.distro.update
            )))
            .after(s.lock == Lock::Left, "the old lock")
    } else {
        let why = format!(
            "Add the [multilib] lines to /etc/pacman.conf, then run {}.",
            s.distro.update
        );
        step.hand().why(&why)
    })
}

/// Only said where something is wrong with it.
fn desktop(s: &System) -> Option<Step> {
    let name = s.desktop_name();
    let step = |name: &str, why: &str| Some(Step::new("pc.desktop", name, why, false));
    if s.tested_desktop() {
        None
    } else if s.old_plasma {
        let why = "Foyer needs KDE Plasma 6 or newer. Update your system to get it.";
        step("KDE Plasma 5", why).map(|s| s.unavailable("Too old"))
    } else if !s.wayland {
        let why = "Log out, pick the Wayland session on the login screen, then log in again.";
        step(&format!("{name} without Wayland"), why).map(|s| s.hand().required())
    } else {
        let why = "Foyer is made for KDE Plasma. Some things do not work here.";
        step(&name, why).map(|s| s.unavailable("Not tested"))
    }
}

/// Foyer's own parts: what stands in the card, and the rows for what is still to be done.
struct Own {
    /// By name, in the card.
    here: Vec<String>,
    rows: Vec<Step>,
    /// All of them are in this file: nothing is fetched.
    packed: bool,
    /// The controller service, while it is not in.
    service: Option<Step>,
}

fn own(ctx: &Ctx) -> Own {
    let f = ctx.facts;
    let mut here: Vec<String> = Vec::new();
    let mut rows = Vec::new();
    let mut ids = Vec::new();
    let mut service = None;
    let (mut themes, mut left) = (0, 0);
    for k in KNOWN.iter().filter(|k| k.section == Section::Core) {
        let Some(v) = f.parts.view(k.id) else {
            continue;
        };
        let theme = [NXE, LUMEN, IRIS].contains(&k.id);
        let there = v.report.usable() || v.packed;
        match k.id {
            _ if !there => {}
            // the one is said with Lutris, the other with the browser itself
            LUTRIS_BASE | BROWSER => {}
            _ if theme => themes += 1,
            _ => here.push(k.name.into()),
        }
        // Lutris brings it along, and our package of Lutris needs none
        if k.id == LUTRIS_BASE && v.report.word == Word::Missing {
            continue;
        }
        if k.id == CONTROLLERS {
            let step = ctx.part(Step::new("pc.controllers", k.name, k.summary, false), k.id);
            service = (!step.ready).then_some(step);
            continue;
        }
        // (somebody's own build counts, the normal one of the system does not)
        let ours = f.parts.ours(k.id);
        if k.id == RECORDER && ours {
            if !f.programs.screen_helper {
                let why = "It may read the screen for your clips and screenshots. That is a right only your system can give.";
                let step = Step::new(k.id, k.name, why, false).word("Needs a right");
                rows.push(ctx.install(step, vec![k.id], None));
            }
            continue;
        }
        if ours {
            continue;
        }
        let step = ctx.part(Step::new(k.id, k.name, k.summary, false).required(), k.id);
        if step.runnable() && !matches!(v.report.word, Word::Damaged(_) | Word::Broken(_)) {
            ids.push(k.id);
            left += usize::from(!v.packed);
        } else {
            rows.push(step);
        }
    }
    if themes > 0 {
        here.push(match themes {
            3 => "Three themes".into(),
            1 => "One theme".into(),
            n => format!("{n} themes"),
        });
    }
    // somebody who knows Foyer has chosen already, here or in its settings
    let fix = !f.had_foyer
        && !f.pads.steam_only_on
        && (f.parts.ours(STEAMINPUT) || ids.contains(&STEAMINPUT));
    if !ids.is_empty() || fix {
        let why = match left {
            0 => "They are in this file already and go into your home folder.",
            _ => "Foyer fetches them, checks them and puts them into your home folder.",
        };
        let step = Step::new("pc.parts", "Foyer's own parts", why, false)
            .required()
            .word("Not in place yet");
        let then = fix.then_some(TIMER);
        rows.insert(
            0,
            match ids.is_empty() {
                // only the switch is left
                true => step.cmd(Cmd::Line {
                    line: TIMER.into(),
                    root: false,
                }),
                false => ctx.install(step, ids, then),
            },
        );
    }
    Own {
        here,
        rows,
        packed: left == 0,
        service,
    }
}

/// What the PC itself lacks.
fn system(ctx: &Ctx) -> Vec<Step> {
    let f = ctx.facts;
    let s = &f.system;
    let mut out: Vec<Step> = Vec::new();
    out.extend(desktop(s));
    out.extend(multilib(ctx));
    if !f.unmet.is_empty() {
        let names: Vec<&str> = f.unmet.iter().map(String::as_str).collect();
        let why = "Small programs for sound, extensions and pictures of the screen.";
        let word = format!("{} missing", names.len());
        let step = Step::new("pc.programs", "Helper programs", why, false).word(&word);
        out.push(ctx.repo(step, &names));
    }
    if !f.programs.brave {
        let why = "Foyer opens the web and YouTube in it.";
        let step = Step::new("pc.brave", "Brave Origin", why, false).word("Not installed");
        out.push(match s.arch {
            true => ctx.extra(step, &["brave-origin-bin"]),
            false => step.root(BRAVE),
        });
    }
    if f.steam.installed && !s.locale_utf8 {
        let step = Step::new(
            "pc.locale",
            "Language files",
            "Steam can crash without them.",
            false,
        );
        out.push(if s.arch && s.locale_commented {
            step.root(
                "sudo sed -i 's/^#en_US.UTF-8 UTF-8/en_US.UTF-8 UTF-8/' /etc/locale.gen && sudo locale-gen",
            )
        } else {
            step.hand()
                .why("Steam can crash without them. Add the en_US.UTF-8 language to your system.")
        });
    }
    out
}

/// Steam is the user's choice: Foyer works without it.
fn steam(ctx: &Ctx) -> Option<Step> {
    let f = ctx.facts;
    let s = &f.steam;
    if s.installed && s.signed_in {
        return None;
    }
    let step = Step::new("pc.steam", "Steam", "", false).alone();
    Some(if s.installed {
        step.hand()
            .word("Not signed in")
            .why("Sign in once, so that Foyer can show and start your Steam games.")
            .button("Open Steam", Action::OpenSteam)
    } else if f.system.arch {
        ctx.repo(step, &["steam"])
            .after(!f.system.multilib, "32-bit packages")
            .why("Only for games you have there. Sign in once after installing it.")
    } else {
        step.hand().word("Optional").why(
            "Only for games you have there. Install it the way your system does that, then sign in once.",
        )
    })
}

pub(super) fn your_pc(ctx: &Ctx) -> Page {
    let f = ctx.facts;
    let s = &f.system;
    let own = own(ctx);
    let mut rows = system(ctx);
    // the card above names what comes out of this file: no row for it beside what the system lacks
    let plain = |r: &Step| r.id == "pc.parts" && !rows.is_empty() && own.packed;
    let parts = own.rows.into_iter().map(|r| match plain(&r) {
        true => r.quiet(),
        false => r,
    });
    let parts: Vec<Step> = parts.collect();
    rows.extend(parts);

    let mut choice: Vec<Entry> = Vec::new();
    let mut service = None;
    if let Some(step) = own.service {
        // two programs that change what a controller says get in each other's way, and the service of the system goes on with what it
        // has until somebody asks for ours
        let others = &f.pads.remappers;
        let word = f.parts.view(CONTROLLERS).map(|v| &v.report.word);
        let theirs = word == Some(&Word::Spare);
        let on = ctx.on("controllers", others.is_empty() && !theirs);
        let why = match others.first() {
            None if theirs => "Your system has the normal InputPlumber. Foyer's own adds layouts per game, gyro and player order.".to_owned(),
            None => "Button layouts, gyro and player order. It runs as a service of your system: that is what the password is for.".to_owned(),
            Some(o) => format!(
                "Button layouts, gyro and player order. You use {o}, which changes controllers too. Use only one of them."
            ),
        };
        if step.unavailable.is_some() {
            choice.push(step.why(&why).into());
        } else {
            choice.push(switch(
                "controllers",
                "Foyer's controller service",
                &why,
                on,
            ));
            service = on.then(|| match f.game_running {
                true => step.unavailable("A game is running").quiet(),
                false => step.quiet(),
            });
        }
    }
    rows.extend(service);
    let mut rows = ctx.with_the_basics(rows);
    let service = rows.iter().position(|r| r.id == "pc.controllers");
    choice.extend(service.map(|at| rows.remove(at).into()));
    choice.extend(steam(ctx).map(Entry::from));

    let button: Vec<&Step> = (rows.iter())
        .chain(choice.iter().filter_map(|e| match e {
            Entry::Step(s) => Some(s),
            Entry::Item(_) => None,
        }))
        .filter(|s| s.all && s.to_come().is_some())
        .collect();
    let password = button
        .iter()
        .any(|s| s.cmd.as_ref().is_some_and(Cmd::as_root));
    let lead = match button.len() {
        0 if rows.iter().any(|r| r.required) => "Some things are left for you to do.",
        0 if rows.is_empty() => "Everything Foyer needs is here.",
        0 => "Foyer has done what it can here. Some things are left for you.",
        _ if password => "One button gets this PC ready. It asks for your password once.",
        _ => "One button gets this PC ready.",
    };
    // said where nobody has tried it on a real PC
    let untried = match s.tool {
        Tool::Pacman if s.distro.tested => None,
        Tool::Unknown => Some(format!(
            "Foyer does not know how to install on {}. What is missing is for you to install.",
            s.name
        )),
        _ => Some(format!(
            "Nobody has set Foyer up on a real PC with {} yet. It should work the same way.",
            s.name
        )),
    };
    let heading = match f.appimage {
        Some(_) => "Already in this file",
        None => "Already here",
    };
    let mut page = Page::titled("Your PC", lead);
    if let Some(text) = untried {
        page = page.note("Not tested", &text);
    }
    if !own.here.is_empty() {
        page = page.block(None, vec![Item::Card(heading.into(), own.here).into()]);
    }
    page = page
        .block(
            Some("What your system still needs"),
            rows.into_iter().map(Entry::from).collect(),
        )
        .block(Some("Your choice"), choice);
    page.all = "Get this PC ready";
    page
}

/// The rows that come before the others and are nothing by themselves.
const BEFORE: [&str; 4] = ["pc.updates", "pc.lock", "pc.sudo", "pc.aur"];

/// What is still to do on the first page: the rows Foyer needs, or, `all` of them, also those it only does less without.
pub(super) fn left(ctx: &Ctx, all: bool) -> Vec<Step> {
    let page = your_pc(ctx);
    let steps = page.steps().into_iter();
    steps
        .filter(|s| !s.ready && !BEFORE.contains(&s.id))
        .filter(|s| s.required || all && s.to_come().is_some() && s.all)
        .cloned()
        .collect()
}

pub(crate) fn how_many_missing(ctx: &Ctx) -> usize {
    left(ctx, false).len()
}
