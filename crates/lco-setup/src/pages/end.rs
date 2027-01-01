//! The last page: what is left to do, what was skipped and what that costs, and what is ready.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use super::{Cmd, Ctx, Entry, Page, Step, extensions, page, quote, rest};
use crate::facts::Updates;
use crate::model::*;
use lco_parts::check::Word;
use lco_parts::parts::KNOWN;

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
    missing(ctx).is_empty()
}

pub(crate) fn how_many_missing(ctx: &Ctx) -> usize {
    missing(ctx).iter().map(|(_, left)| left.len()).sum()
}

/// Waiting updates, an old lock and a missing sudo are only in the way of installing.
const BEFORE_INSTALLING: [&str; 3] = ["pc.updates", "pc.lock", "pc.sudo"];

/// What is needed and installs nothing.
const NO_PACKAGE: [&str; 3] = ["pc.desktop", "lutris.open", "lutris.hidden"];

/// The required rows that hold Foyer up, by page.
fn missing(ctx: &Ctx) -> Vec<(PageId, Vec<Step>)> {
    let mut rows: Vec<(PageId, Vec<Step>)> = Vec::new();
    for id in NEEDED {
        let page = page(ctx, id);
        let left = page.steps().into_iter().filter(|s| s.required && !s.ready);
        rows.push((id, left.cloned().collect()));
    }
    if !to_install(&rows) {
        for (_, left) in &mut rows {
            left.retain(|s| !BEFORE_INSTALLING.contains(&s.id));
        }
    }
    rows.retain(|(_, left)| !left.is_empty());
    rows
}

/// Is one of these rows a package that is still to come?
fn to_install(rows: &[(PageId, Vec<Step>)]) -> bool {
    let mut steps = rows.iter().flat_map(|(_, left)| left);
    steps.any(|s| !BEFORE_INSTALLING.contains(&s.id) && !NO_PACKAGE.contains(&s.id))
}

/// The one line about what only installing would have to wait for.
fn waiting_line(ctx: &Ctx) -> Option<&'static str> {
    let page = page(ctx, PageId::YourPc);
    let left = |id: &str| page.steps().iter().any(|s| s.id == id && !s.ready);
    if left("pc.updates") {
        Some(match ctx.facts.system.updates {
            Updates::Waiting(_) => "System updates are waiting.",
            _ => "System updates may be waiting.",
        })
    } else if left("pc.lock") {
        Some("An old package lock is left over. Page 1 shows how to remove it.")
    } else {
        None
    }
}

/// The rows of a page Foyer needs that are not ready, by name.
fn lacking(rows: &[Step]) -> String {
    let names: Vec<&str> = rows.iter().map(|s| s.name.as_str()).collect();
    format!("Missing: {}.", names.join(", "))
}

/// Not there yet, and the user can see to it on its page.
fn can_be_done(s: &Step) -> bool {
    !s.ready
        && s.unavailable.is_none()
        && s.wait.is_none()
        && (s.hand || s.cmd.is_some() || !s.buttons.is_empty() || !s.fields.is_empty())
}

/// The required rows that are missing, when every one of them can be done by hand.
fn by_hand(missing: &[(PageId, Vec<Step>)]) -> Option<String> {
    let mut names = Vec::new();
    for s in missing.iter().flat_map(|(_, rows)| rows) {
        // a waiting row follows from one that is looked at here
        if s.wait.is_none() && !BEFORE_INSTALLING.contains(&s.id) {
            if !can_be_done(s) {
                return None;
            }
            names.push(s.name.clone());
        }
    }
    (!names.is_empty()).then(|| names.join(", "))
}

/// A row that leads to its page. Where nothing can be installed there is a button only if something can be done
/// there by hand.
fn set_up(ctx: &Ctx, step: Step, page: PageId) -> Step {
    let step = step.not_in_all();
    if ctx.facts.system.arch
        || page == PageId::Overlay
        || super::page(ctx, page).steps().into_iter().any(can_be_done)
    {
        step.button("Set up", Action::Go(page))
    } else {
        step
    }
}

pub(super) fn finish(ctx: &Ctx) -> Page {
    let f = ctx.facts;
    let restart = f.system.restart
        || (!ctx.notes.restart_boot.is_empty() && ctx.notes.restart_boot == f.system.boot_id);
    let missing = missing(ctx);
    let no_lutris = missing.iter().any(|(id, _)| *id == PageId::Lutris);

    let mut needs: Vec<Entry> = Vec::new();
    for (id, rows) in &missing {
        let s = Step::new("end.missing", id.name(), &lacking(rows), false).required();
        needs.push(set_up(ctx, s, *id).into());
    }
    if !ctx.unsaved.is_empty() {
        let pages: Vec<&str> = PAGES
            .iter()
            .filter(|p| ctx.unsaved.contains_key(p))
            .map(|p| p.name())
            .collect();
        let why = format!(
            "{} Waiting: {}.",
            crate::wizard::waiting(ctx.unsaved),
            pages.join(", ")
        );
        needs.push(
            Step::new("end.unsaved", "Choices not saved", &why, false)
                .hand()
                .word("To do")
                .not_in_all()
                .button("Leave them out", Action::LeaveOut)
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
    // whatever page it is on, and also where it is on none: it is there and not right
    for k in KNOWN {
        let word = f.parts.view(k.id).map(|v| &v.report.word);
        if matches!(word, Some(Word::Damaged(_) | Word::Broken(_))) {
            let s = Step::new(k.id, k.name, k.summary, false).not_in_all();
            needs.push(ctx.part(s, k.id).into());
        }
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
    let no_games = f.lutris.games == Some(0) && !no_lutris;
    if no_games {
        needs.push(
            Step::new(
                "end.games",
                "Your games",
                "Add games in Lutris. For Steam's, open Steam there and press Reload; your profile and game details must be public.",
                false,
            )
            .hand()
            .word("To do")
            .not_in_all()
            .button("Open Lutris", Action::Start("lutris.games".into()))
            .into(),
        );
    }

    let mut off: Vec<Entry> = Vec::new();
    if !f.steamgrid_key {
        // optional: nothing that needs doing
        let mut s = Step::new(
            "end.key",
            "Artwork key",
            "Games without art from Lutris stay plain without a free SteamGridDB key.",
            false,
        )
        .not_in_all()
        .button("Add it", Action::Go(PageId::Extras));
        s.skipped = Some("No key".into());
        off.push(s.into());
    }
    let mut ready: Vec<String> = Vec::new();
    if !no_lutris {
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
    let skipped = ctx.notes.skips(PageId::Recording);
    if !skipped && complete(ctx, PageId::Recording) {
        ready.push(PageId::Recording.name().into());
    } else {
        let mut s = Step::new(
            "end.record",
            PageId::Recording.name(),
            "No clips or Share tab in Foyer.",
            false,
        );
        s.skipped = Some(if skipped { "Skipped" } else { "Not set up" }.into());
        off.push(set_up(ctx, s, PageId::Recording).into());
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
    let (here, away): (Vec<_>, Vec<_>) = extensions::all()
        .filter(|k| f.parts.view(k.id).is_some())
        .partition(|k| f.parts.usable(k.id));
    ready.extend(here.iter().map(|k| k.name.to_owned()));
    if !away.is_empty() {
        let names: Vec<&str> = away.iter().map(|k| k.name).collect();
        let mut s = Step::new(
            "end.extensions",
            PageId::Extensions.name(),
            &format!(
                "Not added: {}. You can add each one any time, here or in Foyer: Settings, Extensions.",
                names.join(", ")
            ),
            false,
        );
        // one that was asked for and is not there is something else than one nobody wants
        let asked = extensions::chosen(ctx);
        s.skipped = Some(if asked { "Not installed" } else { "Optional" }.into());
        off.push(set_up(ctx, s, PageId::Extensions).into());
    }

    let mut keep: Vec<Entry> = Vec::new();
    if f.image.is_some()
        && let Some(cmd) = f.appimage.as_deref().and_then(rest::keep_command)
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

    let todo = (!f.system.arch).then(|| by_hand(&missing)).flatten();
    let todo_lead = todo.as_ref().map(|t| format!("Still to do by hand: {t}."));
    let (title, lead) = if let Some(lead) = &todo_lead {
        ("Not ready yet", lead.as_str())
    } else if !missing.is_empty() && !f.system.arch {
        (
            "Not supported here yet",
            "Foyer Setup cannot install its parts on this system yet. You can open Foyer, but some things will not work.",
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
    } else if !f.system.tested_desktop() {
        (
            "Foyer is set up",
            "Foyer was only tried on KDE Plasma 6 with Wayland.",
        )
    } else if no_games {
        (
            "Ready, but no games yet",
            "Foyer is set up. Add a game before you play.",
        )
    } else {
        ("Ready to play", "Foyer is set up.")
    };
    let mut names: Vec<Entry> = Vec::new();
    if !ready.is_empty() {
        names.push(Item::Names(ready).into());
    }
    // starting the file opens Foyer once the setup is done, so the way back is named in full
    let file = f
        .appimage
        .as_ref()
        .filter(|_| !f.kept)
        .and_then(|a| quote(a.to_str()?));
    if let Some(file) = &file {
        keep.push(
            Step::new(
                "end.again",
                "To open this again",
                "Run this line. Keeping Foyer also adds Foyer Setup to the menu.",
                false,
            )
            .hand()
            .word("For later")
            .not_in_all()
            .cmd(Cmd::Line {
                line: format!("{file} --setup"),
                stop: true,
            })
            .into(),
        );
    }
    let again = match (&f.appimage, f.kept) {
        (Some(_), false) => "To open this again, start the Foyer file with --setup after it.",
        (Some(_), true) => {
            "To open this again, use Foyer Setup in the menu. Removing Foyer takes its own parts and extensions along. Lutris, Steam and the packages of your system stay.\nTo remove it, run: ~/Applications/Foyer.AppImage --uninstall"
        }
        (None, _) => "To open this again, use Foyer Setup in the menu.",
    };
    if file.is_none() {
        keep.push(Item::Text(again.into()).into());
    }
    let quiet: Vec<Entry> = waiting_line(ctx)
        .filter(|_| !to_install(&missing))
        .map(|l| Item::Text(l.into()).into())
        .into_iter()
        .collect();
    Page::titled(title, lead)
        .block(Some("Needs you"), needs)
        .block(None, quiet)
        .block(Some("Skipped or off"), off)
        .block(Some("Set up"), names)
        .block(f.appimage.is_some().then_some("This file"), keep)
}
