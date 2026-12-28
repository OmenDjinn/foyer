//! The last page: what is left to do, what was skipped and what that costs, and what is ready.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use super::{Ctx, Entry, Page, Step, page, rest};
use crate::model::*;

/// The optional parts and what is lost without each.
const PARTS: [(PageId, &str, &str); 4] = [
    (
        PageId::ScsKiller,
        "end.scsk",
        "First runs of a game may stutter more.",
    ),
    (
        PageId::Recording,
        "end.record",
        "No clips or Share tab in Foyer.",
    ),
    (
        PageId::PresentMon,
        "end.pm",
        "Frame times and limits are hidden.",
    ),
    (
        PageId::SteamAddon,
        "end.addon",
        "Steam windows need a mouse. PresentMon will not work for Steam games.",
    ),
];

/// Everything the page cannot do without is there.
fn complete(ctx: &Ctx, id: PageId) -> bool {
    let page = page(ctx, id);
    let steps = page.steps();
    let needed: Vec<_> = steps.iter().filter(|s| s.required).collect();
    if needed.is_empty() && !NEEDED.contains(&id) {
        // an optional part counts when all of its installing is done, tests aside
        steps.iter().filter(|s| s.all).all(|s| s.ready)
    } else {
        needed.iter().all(|s| s.ready)
    }
}

/// What Foyer cannot do without. Steam is not among them: Foyer runs without it.
const NEEDED: [PageId; 2] = [PageId::YourPc, PageId::Lutris];

pub(crate) fn nothing_required_missing(ctx: &Ctx) -> bool {
    NEEDED.into_iter().all(|id| complete(ctx, id))
}

/// The rows of a page Foyer needs that are not ready, by name.
fn lacking(ctx: &Ctx, id: PageId) -> String {
    let page = page(ctx, id);
    let names: Vec<&str> = page
        .steps()
        .iter()
        .filter(|s| s.required && !s.ready)
        .map(|s| s.name.as_str())
        .collect();
    format!("Missing: {}.", names.join(", "))
}

/// A row that leads to its page. Where nothing can be installed there is no button to set a part up.
fn set_up(ctx: &Ctx, step: Step, page: PageId) -> Step {
    let step = step.not_in_all();
    if ctx.facts.system.arch || page == PageId::Overlay {
        step.button("Set up", Action::Go(page))
    } else {
        step
    }
}

pub(super) fn finish(ctx: &Ctx) -> Page {
    let f = ctx.facts;
    let restart = f.system.restart
        || (!ctx.notes.restart_boot.is_empty() && ctx.notes.restart_boot == f.system.boot_id);
    let missing: Vec<PageId> = NEEDED
        .into_iter()
        .filter(|id| !complete(ctx, *id))
        .collect();

    let mut needs: Vec<Entry> = Vec::new();
    for id in &missing {
        let s = Step::new("end.missing", id.name(), &lacking(ctx, *id), false).required();
        needs.push(set_up(ctx, s, *id).into());
    }
    if !ctx.unsaved.is_empty() {
        let pages: Vec<&str> = PAGES
            .iter()
            .filter(|p| ctx.unsaved.contains(p))
            .map(|p| p.name())
            .collect();
        let why = format!(
            "Foyer is running. Close it before you press Open Foyer. Waiting: {}.",
            pages.join(", ")
        );
        needs.push(
            Step::new("end.unsaved", "Choices not saved", &why, false)
                .hand()
                .word("To do")
                .not_in_all()
                .into(),
        );
    }
    if restart {
        needs.push(
            Step::new(
                "end.restart",
                "Restart your PC",
                "One restart is needed before playing.",
                false,
            )
            .hand()
            .word("To do")
            .not_in_all()
            .button("Restart now", Action::Restart)
            .into(),
        );
    }
    let unread = !f.pads.names.is_empty() && !f.pads.readable;
    if unread {
        let s = Step::new(
            "end.pads",
            PageId::Controllers.name(),
            "Foyer cannot read your controller yet.",
            false,
        );
        needs.push(set_up(ctx, s.hand().word("To do"), PageId::Controllers).into());
    }
    if !f.steamgrid_key {
        needs.push(
            Step::new(
                "end.key",
                "Artwork key",
                "Covers stay plain until you add a free SteamGridDB key.",
                false,
            )
            .hand()
            .not_in_all()
            .button("Add it", Action::Go(PageId::Extras))
            .into(),
        );
    }

    let mut off: Vec<Entry> = Vec::new();
    let mut ready: Vec<String> = Vec::new();
    if !missing.contains(&PageId::Lutris) {
        ready.push(PageId::Lutris.name().into());
    }
    if complete(ctx, PageId::Steam) {
        ready.push(PageId::Steam.name().into());
    } else {
        let mut s = Step::new(
            "end.steam",
            PageId::Steam.name(),
            "Steam games cannot be played in Foyer.",
            false,
        );
        s.skipped = Some("Not set up".into());
        off.push(set_up(ctx, s, PageId::Steam).into());
    }
    // the first of the two cards is "on"
    let overlay = ctx.choice("overlay", usize::from(!ctx.config.in_game_overlay)) == 0;
    for (id, row, cost) in PARTS {
        let skipped = ctx.notes.skips(id);
        if !skipped && complete(ctx, id) {
            ready.push(id.name().into());
            continue;
        }
        let mut s = Step::new(row, id.name(), cost, false);
        s.skipped = Some(if skipped { "Skipped" } else { "Not set up" }.into());
        off.push(set_up(ctx, s, id).into());
    }
    if f.system.layer_shell == Some(false) {
        let mut s = Step::new(
            "end.overlay",
            PageId::Overlay.name(),
            "Home opens Foyer instead.",
            false,
        );
        s.skipped = Some("Not on this desktop".into());
        off.push(s.not_in_all().into());
    } else if overlay {
        ready.push(PageId::Overlay.name().into());
    } else {
        let mut s = Step::new(
            "end.overlay",
            PageId::Overlay.name(),
            "Home opens Foyer instead.",
            false,
        );
        s.skipped = Some("Off".into());
        off.push(set_up(ctx, s, PageId::Overlay).into());
    }
    if complete(ctx, PageId::Controllers) {
        ready.push(PageId::Controllers.name().into());
    }
    ready.sort_by_key(|n| PAGES.iter().position(|p| p.name() == n));

    let mut keep: Vec<Entry> = Vec::new();
    if f.appimage.is_some()
        && let Some(cmd) = f.image.as_deref().and_then(rest::keep_command)
    {
        let mut s = Step::new(
            "end.keep",
            "Keep Foyer on this PC",
            "Copies the Foyer file to your Applications folder and adds it to the menu.",
            f.kept,
        )
        .not_in_all();
        if !s.ready {
            s = s.cmd(cmd);
        }
        keep.push(s.into());
    }

    let (title, lead) = if !missing.is_empty() && !f.system.arch {
        (
            "Not supported here yet",
            "Foyer Setup can install its parts only on Arch and CachyOS so far. You can open Foyer, but some things will not work.",
        )
    } else if !missing.is_empty() {
        (
            "Not ready yet",
            "Some things Foyer needs are still missing.",
        )
    } else if restart {
        (
            "Almost ready to play",
            "Foyer is set up. Restart your PC once before you play.",
        )
    } else if unread {
        (
            "Almost ready to play",
            "Foyer is set up, but it cannot read your controller yet.",
        )
    } else {
        ("Ready to play", "Foyer is set up.")
    };
    let mut names: Vec<Entry> = Vec::new();
    if !ready.is_empty() {
        names.push(Item::Names(ready).into());
    }
    let again = match (&f.appimage, f.kept) {
        (Some(_), false) => {
            "To open this again, start the Foyer file. Keeping Foyer also adds Foyer Setup to the menu."
        }
        (Some(_), true) => {
            "To open this again, use Foyer Setup in the menu. Removing Foyer leaves Lutris, the Steam add-on and the other packages in place.\nTo remove it, run: ~/Applications/Foyer.AppImage --uninstall"
        }
        (None, _) => "To open this again, use Foyer Setup in the menu.",
    };
    keep.push(Item::Text(again.into()).into());
    Page::titled(title, lead)
        .block(Some("Needs you"), needs)
        .block(Some("Skipped or off"), off)
        .block(Some("Set up"), names)
        .block(f.appimage.is_some().then_some("This file"), keep)
}
