//! The last page: what is left to do, and how Foyer behaves.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use super::{Cmd, Ctx, Entry, Page, Step, first, quote, switch};
use crate::facts::KEPT;
use crate::model::*;
use std::path::Path;

const AWAY: [(&str, &str, &str); 3] = [
    (
        "pause",
        "Pause",
        "Can hang some games and drop online matches.",
    ),
    ("mute", "Mute", "The game keeps running without sound."),
    ("keep", "Keep running", "The game keeps running with sound."),
];

/// The values of the "When you leave a game" pick, in order.
pub(crate) fn away_value(picked: usize) -> &'static str {
    AWAY.get(picked).map_or("pause", |a| a.0)
}

/// The line that keeps this file on the PC.
pub(crate) fn keep_command(file: &Path) -> Option<Cmd> {
    // the file itself, not the mounted image
    let run = quote(file.to_str()?)?;
    Some(Cmd::Line {
        line: format!("{run} --install"),
        root: false,
    })
}

/// Does "Open Foyer" have to keep the file first?
pub(crate) fn keeps(ctx: &Ctx) -> bool {
    can_keep(ctx) && !ctx.facts.kept && ctx.on("keep", true)
}

fn can_keep(ctx: &Ctx) -> bool {
    let file = ctx.facts.appimage.as_deref();
    ctx.facts.image.is_some() && file.and_then(keep_command).is_some()
}

/// What is not done yet, or cannot be by itself.
fn needs(ctx: &Ctx, missing: bool, restart: bool) -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::new();
    let names: Vec<String> = first::left(ctx, true).into_iter().map(|s| s.name).collect();
    if !names.is_empty() {
        let why = format!("Not done yet: {}.", names.join(", "));
        let mut step = Step::new("end.missing", PageId::YourPc.name(), &why, false)
            .hand()
            .word("To do")
            .button("Go there", Action::Go(PageId::YourPc));
        step.required = missing;
        out.push(step.into());
    }
    if !ctx.unsaved.is_empty() {
        let pages = PAGES.iter().filter(|p| ctx.unsaved.contains_key(p));
        let pages: Vec<&str> = pages.map(|p| p.name()).collect();
        let why = format!(
            "{} Waiting: {}.",
            crate::wizard::waiting(ctx.unsaved),
            pages.join(", ")
        );
        out.push(
            Step::new("end.unsaved", "Choices not saved", &why, false)
                .hand()
                .word("To do")
                .button("Leave them out", Action::LeaveOut)
                .into(),
        );
    }
    if restart {
        let why = "One restart is needed before playing.";
        out.push(
            Step::new("end.restart", "Restart your PC", why, false)
                .hand()
                .word("To do")
                .button("Restart now", Action::Restart)
                .into(),
        );
    }
    out
}

pub(super) fn finish(ctx: &Ctx) -> Page {
    let f = ctx.facts;
    let c = ctx.config;
    let missing = first::how_many_missing(ctx) > 0;
    let restart = f.system.restart;
    let (title, lead) = if missing {
        (
            "Not ready yet",
            "Some things Foyer needs are still missing.",
        )
    } else if restart {
        (
            "Almost ready to play",
            "Foyer is set up. Restart your PC once before you play.",
        )
    } else if !f.system.tested_desktop() {
        (
            "Foyer is set up",
            "Foyer was only tried on KDE Plasma 6 with Wayland.",
        )
    } else {
        ("Ready to play", "Foyer is set up.")
    };

    let set = AWAY.iter().position(|a| a.0 == c.game_while_away);
    let picked = ctx.choice("away", set.unwrap_or(0)).min(AWAY.len() - 1);
    let away = PickView {
        id: "away".into(),
        name: "When you leave a game".into(),
        why: AWAY[picked].2.into(),
        options: AWAY.iter().map(|a| (a.0.into(), a.1.into())).collect(),
        picked,
    };
    let mut behave = vec![
        Item::Pick(away).into(),
        switch(
            "focus",
            "Come back when a game ends",
            "Foyer moves to the front by itself.",
            ctx.on("focus", c.take_focus),
        ),
        switch(
            "login",
            "Start Foyer when you sign in",
            "Opens by itself after your PC starts.",
            ctx.on("login", f.autostart),
        ),
    ];
    let mut page = Page::titled(title, lead);
    if can_keep(ctx) && !f.kept {
        behave.push(switch(
            "keep",
            "Keep Foyer on this PC",
            "Copies the file to your Applications folder and adds it to the menu.",
            ctx.on("keep", true),
        ));
    } else if f.kept {
        page.footer_note = format!("Foyer is in the app menu, and its file in ~/{KEPT}.");
    }
    page.block(Some("Needs you"), needs(ctx, missing, restart))
        .block(Some("How Foyer behaves"), behave)
}
