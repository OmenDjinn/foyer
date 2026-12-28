//! The captures of the Share tab over a game (Theme API 1.34): the strip, the grown preview, the Save gameplay
//! dropdown and what the overlay's loop needs from them (when to wake, when to repaint, when to turn its own sounds
//! down). The work is [`ShareTab`]'s. No surface and no pad in here, so it runs without a screen.
//! SPDX-License-Identifier: GPL-3.0-only
use crate::globals::{self, CapturesWriter};
use crate::sound;
use lco_core::captures::clock;
use lco_core::share::Menu;
use lco_core::share_tab::trim::TrimView;
use lco_core::share_tab::{Effect, ShareTab, View};
use slint_interpreter::ComponentInstance;
use std::time::{Duration, Instant};

/// A repaint this dear, on average, and the clip is shown at [`SLOW_FRAME`]: a frame of a 60 fps clip lasts 16.7 ms, and
/// the player and the pads want some of it.
const DEAR: Duration = Duration::from_millis(15);
/// The time the average is taken over.
const WINDOW: Duration = Duration::from_millis(500);
/// 30 frames a second.
const SLOW_FRAME: Duration = Duration::from_millis(33);
/// A preview grows in 200 ms, and until it is there every repaint is the whole window: not counted.
const SETTLE: Duration = Duration::from_millis(300);

/// What the repaints of the running clip cost.
#[derive(Default)]
struct Pace {
    /// the capture that is measured, "" none
    id: String,
    /// its first repaint
    first: Option<Instant>,
    /// every repaint of it: their sum and number
    all: (Duration, u32),
    /// the same for the half second that is running, and when it began
    window: (Duration, u32, Option<Instant>),
    slow: bool,
}

impl Pace {
    fn add(&mut self, cost: Duration, now: Instant) {
        if now.duration_since(*self.first.get_or_insert(now)) < SETTLE {
            return;
        }
        self.all = (self.all.0 + cost, self.all.1 + 1);
        let start = *self.window.2.get_or_insert(now);
        self.window.0 += cost;
        self.window.1 += 1;
        if now.duration_since(start) >= WINDOW {
            self.slow |= self.window.0 / self.window.1 > DEAR;
            self.window = Default::default();
        }
    }

    /// The preview that was measured is gone: its line for the log, when it played at all.
    fn end(&mut self) -> Option<String> {
        let (sum, n) = self.all;
        let slow = self.slow;
        *self = Pace::default();
        (n > 0).then(|| {
            format!(
                "preview repaint {:.1} ms on average over {n} frames{}",
                sum.as_secs_f64() * 1000.0 / f64::from(n),
                if slow { ", shown at 30 fps" } else { "" }
            )
        })
    }
}

/// The captures of one overlay.
pub struct Gallery {
    tab: ShareTab,
    writer: CapturesWriter,
    /// what `Captures` was last given, and the `Share` rows with the dropdown as it was
    written: Option<View>,
    rows: Option<(bool, Menu)>,
    /// a new frame waits to be written
    frame: bool,
    /// the Share tab is in front
    front: bool,
    /// the sounds are turned down
    soft: bool,
    /// the tab was last looked at
    ticked: Option<Instant>,
    pace: Pace,
}

impl Gallery {
    pub fn new(tab: ShareTab) -> Gallery {
        Gallery {
            tab,
            writer: CapturesWriter::default(),
            written: None,
            rows: None,
            frame: false,
            front: false,
            soft: false,
            ticked: None,
            pace: Pace::default(),
        }
    }

    /// The Share tab came to the front, or left it: the folders are read, or the preview and dropdown close.
    pub fn set_front(&mut self, front: bool) {
        if std::mem::replace(&mut self.front, front) == front {
            return;
        }
        if front {
            self.tab.show();
        } else {
            self.tab.leave();
        }
        self.quieten();
    }

    /// A capture is grown.
    pub fn grown(&self) -> bool {
        !self.tab.view(clock()).preview_id.is_empty()
    }

    /// A "Delete this?" waits for its answer.
    pub fn asking(&self) -> bool {
        self.tab.asking()
    }

    /// B belongs to the theme: it closes the preview or the dropdown, not the guide.
    pub fn holds_back(&self) -> bool {
        self.tab.drop_is_open() || self.grown()
    }

    /// `GuideMenu.share-drop`, and "toggle" for the row "Save gameplay".
    pub fn share_drop(&mut self, what: &str) {
        self.tab.share_drop(what);
        self.quieten();
    }

    /// `Captures.nudge`.
    pub fn nudge(&mut self, by: i32) {
        self.tab.nudge(by);
        self.quieten();
    }

    /// `Captures.act`; the caller does what the effect says.
    pub fn act(&mut self, what: &str) -> Effect {
        let effect = self.tab.act(what, clock());
        self.quieten();
        effect
    }

    /// A Share row runs: the preview and the dropdown are not in the picture.
    pub fn row_runs(&mut self) {
        self.tab.row_runs();
        self.quieten();
    }

    /// The guide is no longer up to be used (closing, a pad lost, a quit under way): an open question is answered
    /// "cancel", the preview stops.
    pub fn away(&mut self) {
        self.act("cancel");
        self.row_runs();
        self.set_front(false);
    }

    /// A capture was put away: the strip reads the folders again (when it is shown).
    pub fn refresh(&mut self) {
        self.tab.refresh();
    }

    /// The size of the next preview ([`lco_core::share_tab::pip_size`]).
    pub fn set_size(&mut self, size: (u32, u32)) {
        self.tab.set_size(size);
    }

    /// The sounds are turned down, as [`crate::sound::soft`] was last told.
    pub fn soft(&self) -> bool {
        self.soft
    }

    fn quieten(&mut self) {
        let soft = self.tab.holds_music();
        if std::mem::replace(&mut self.soft, soft) != soft {
            sound::soft(soft);
        }
    }

    /// Takes in what the threads and the player did; the notice to show, if any, and whether it is good news. A slow
    /// preview is looked at 30 times a second however often the loop runs.
    pub fn tick(&mut self, now: Instant) -> Option<(String, bool)> {
        if self.pace.slow
            && self
                .ticked
                .is_some_and(|t| now.duration_since(t) < SLOW_FRAME)
        {
            return None;
        }
        self.ticked = Some(now);
        let tick = self.tab.tick(now);
        self.frame |= tick.frame;
        self.quieten();
        tick.said
    }

    /// When the loop has to wake for the tab; None when nothing runs.
    pub fn wake(&self, now: Instant) -> Option<Instant> {
        let every = self.tab.every()?;
        let every = if self.pace.slow {
            every.max(SLOW_FRAME)
        } else {
            every
        };
        // counted from the last look, not from now: a repaint in between is part of the time
        Some(self.ticked.map_or(now + every, |t| (t + every).max(now)))
    }

    /// Writes what changed: the rows of the tab (`menu` is the host's, None keeps them) and `Captures`. A new frame or
    /// a moved bar writes only those, so the strip is not built again for every frame.
    pub fn write(&mut self, ui: &ComponentInstance, menu: Option<&Menu>) {
        if let Some(menu) = menu {
            let open = !self.tab.options(menu).is_empty();
            if self
                .rows
                .as_ref()
                .is_none_or(|(o, m)| (*o, m) != (open, menu))
            {
                globals::set_share(ui, menu, open);
                self.rows = Some((open, menu.clone()));
            }
        }
        // never shown: nothing to say (and nothing to work out on every turn of the loop)
        if !self.front && self.written.is_none() {
            return;
        }
        let view = self.tab.view(clock());
        if view.preview_id != self.pace.id {
            if let Some(line) = self.pace.end() {
                tracing::info!("overlay: {line}");
            }
            self.pace.id.clone_from(&view.preview_id);
        }
        let frame = std::mem::take(&mut self.frame);
        match &self.written {
            Some(old) if *old == view && !frame => return,
            Some(old) if still(old) == still(&view) => {
                self.writer.moved(ui, &view, self.tab.picture());
            }
            _ => self.writer.write(ui, &view, self.tab.picture()),
        }
        self.written = Some(view);
    }

    /// The window was repainted and it took `cost`.
    pub fn drew(&mut self, cost: Duration, now: Instant) {
        if self
            .written
            .as_ref()
            .is_some_and(|v| v.preview_state == "playing")
        {
            self.pace.add(cost, now);
        }
    }

    /// The running clip was found too dear to repaint at 60 frames a second.
    pub fn slow(&self) -> bool {
        self.pace.slow
    }
}

impl Drop for Gallery {
    fn drop(&mut self) {
        if let Some(line) = self.pace.end() {
            tracing::info!("overlay: {line}");
        }
        if self.soft {
            sound::soft(false);
        }
    }
}

/// The view without what moves while a clip plays.
fn still(v: &View) -> View {
    View {
        preview_state: "",
        preview_has_image: false,
        preview_progress: 0.0,
        preview_time_text: String::new(),
        preview_at_start: false,
        preview_at_end: false,
        // (its words count along with the clip)
        trim: TrimView {
            state: v.trim.state,
            strip: v.trim.strip.clone(),
            ..TrimView::default()
        },
        ..v.clone()
    }
}

/// The size of the preview's frames in a window of `w` by `h` real pixels. The guide is 16:9 inside it, so a window
/// that is taller than that draws a smaller box and must not be sent the large frames.
pub fn frame_size((w, h): (u32, u32)) -> (u32, u32) {
    lco_core::share_tab::pip_size(h.min(w * 9 / 16))
}

#[cfg(test)]
mod tests {
    use super::frame_size;

    #[test]
    fn a_tall_window_gets_the_small_frames() {
        assert_eq!(frame_size((1920, 1080)), (1440, 810));
        assert_eq!(frame_size((2560, 1440)), (1920, 1080));
        assert_eq!(frame_size((1440, 2560)), (1076, 606));
    }
}
