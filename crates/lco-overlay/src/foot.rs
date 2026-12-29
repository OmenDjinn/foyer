//! `GuideMenu.foot` (Theme API 1.53) over a game: the game that runs, with how long it has been running and its picture, for a
//! theme that names the picture's size (`[overlay.pictures] foot`). The words are [`lco_core::guide_cards`]'s.
//! SPDX-License-Identifier: GPL-3.0-only
use crate::cards::Art;
use crate::globals::{self, Data, Pictures};
use lco_core::guide_cards::{self as gc, Card};
use lco_core::guide_pictures::Shape;
use slint_interpreter::ComponentInstance;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// The line with the time is looked at this often while the guide is up.
const EVERY: Duration = Duration::from_secs(1);
/// And the thread that makes the picture this often while it works.
const SOON: Duration = Duration::from_millis(40);

/// The file of its picture and the shape it is drawn in: the wide one, else a square as high as that.
type Source = Option<(PathBuf, Shape)>;

fn sources(data: &Data, (w, h): (u32, u32)) -> (Source, Source) {
    // the icon of an app is no picture for a card
    if data.running.as_ref().is_none_or(globals::is_app) {
        return (None, None);
    }
    let wide = data.running_wide.clone().filter(|p| p.is_file());
    let square = data.running_file.clone().filter(|_| wide.is_none());
    (
        square.map(|p| (p, Shape::Fill(h, h))),
        wide.map(|p| (p, Shape::Fill(w, h))),
    )
}

/// All of it at once, the pictures made where they are needed (a preview, which may also lose its game).
pub(crate) fn draw(ui: &ComponentInstance, data: &Data, pics: &Pictures) {
    let Some((size, game)) = pics.sizes.foot.zip(data.running.as_ref()) else {
        globals::set_foot(ui, Card::default(), None, None);
        return;
    };
    let (square, wide) = sources(data, size);
    let drawn = |s: Source| s.and_then(|(p, s)| globals::drawn(&p, s));
    let for_s = data.running_for.map(|d| d.as_secs() as i64);
    let card = globals::wished_foot(gc::foot_playing(game, for_s));
    globals::set_foot(ui, card, drawn(square), drawn(wide));
}

/// The foot card of the overlay's loop: its picture is made on a thread, and its line follows the clock.
pub(crate) struct Foot {
    game: lco_core::guide::RunningFacts,
    /// how long the game had been running, and when that was
    since: Option<(Duration, Instant)>,
    square: Source,
    wide: Source,
    art: Art,
    /// what the theme has, and which of the two pictures
    shown: Option<(Card, bool, bool)>,
    looked: Instant,
}

impl Foot {
    /// `None`: the theme names no size for it, or no game runs.
    pub(crate) fn new(data: &Data, pics: Pictures, now: Instant) -> Option<Foot> {
        let (size, game) = pics.sizes.foot.zip(data.running.clone())?;
        let (square, wide) = sources(data, size);
        Some(Foot {
            game,
            since: data.running_for.map(|d| (d, now)),
            square,
            wide,
            art: Art::new(pics),
            shown: None,
            looked: now,
        })
    }

    /// The card as it reads at `now`.
    fn card(&self, now: Instant) -> Card {
        let for_s = self
            .since
            .map(|(d, at)| (d + now.saturating_duration_since(at)).as_secs() as i64);
        globals::wished_foot(gc::foot_playing(&self.game, for_s))
    }

    /// Writes what changed of `GuideMenu.foot`.
    pub(crate) fn write(&mut self, ui: &ComponentInstance, now: Instant) {
        self.art.tick();
        self.looked = now;
        let card = self.card(now);
        let mut made = |s: &Source| s.as_ref().and_then(|(p, s)| self.art.one(p, *s, true));
        let (picture, wide) = (made(&self.square), made(&self.wide));
        let new = (card, picture.is_some(), wide.is_some());
        if self.shown.as_ref() != Some(&new) {
            globals::set_foot(ui, new.0.clone(), picture, wide);
            self.shown = Some(new);
        }
    }

    /// When the loop has to come back for it.
    pub(crate) fn wake(&self, now: Instant) -> Instant {
        let next = self.looked + EVERY;
        if self.art.busy() {
            next.min(now + SOON)
        } else {
            next
        }
    }
}

#[cfg(test)]
#[path = "foot_tests.rs"]
mod tests;
