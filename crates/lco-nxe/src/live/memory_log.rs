//! What the console adds to the record of its memory over hours of real use (`lco_core::memory_log`, off unless its file
//! is there): a line a minute that says where the console was, how its frames came and how soon the first one came after
//! a game, and what each trim gave back.
//! SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_core::memory_log::{self as log, Group};

/// From one line to the next.
const EVERY: Duration = Duration::from_secs(60);
/// A frame that comes so long after the one before, while something moves, is a stutter one can see (60 Hz: 17 ms).
const LATE: Duration = Duration::from_millis(25);
/// So long without one is no stutter any more: the screen was off, or the console hung. Told by itself.
const PAUSE: Duration = Duration::from_secs(2);

/// What the console keeps for this.
#[derive(Default)]
pub(super) struct MemoryLog {
    /// the file was there at the last look
    on: Cell<bool>,
    looked: Cell<Option<Instant>>,
    frames: Cell<Frames>,
}

/// How the frames came since the last line, while the console was in front. Pure, so that it is tested without a window.
#[derive(Debug, Default, Clone, Copy)]
struct Frames {
    /// the last one began
    began: Option<Instant>,
    /// something moved in it: the next one was due at once
    moving: bool,
    n: u32,
    late: u32,
    /// the longest from one to the next while something moved, and the longest [`PAUSE`]
    gap: Duration,
    pause: Duration,
    /// drawing them took so long, all together and at most
    drew: Duration,
    longest: Duration,
    /// the console came to the front and has not drawn yet
    came: Option<Instant>,
    /// how long that took at most
    back: Duration,
}

impl Frames {
    /// The console came to the front, or left it: no frame was due in between.
    fn focus(&mut self, on: bool, now: Instant) {
        self.began = None;
        self.came = on.then_some(now);
    }

    fn begins(&mut self, now: Instant) {
        if let Some(last) = self.began.replace(now)
            && self.moving
        {
            let gap = now - last;
            if gap > PAUSE {
                self.pause = self.pause.max(gap);
            } else {
                self.gap = self.gap.max(gap);
                self.late += u32::from(gap > LATE);
            }
        }
    }

    fn ends(&mut self, now: Instant, moving: bool) {
        let Some(began) = self.began else { return };
        self.moving = moving;
        self.n += 1;
        self.drew += now - began;
        self.longest = self.longest.max(now - began);
        if let Some(t) = self.came.take() {
            self.back = self.back.max(now - t);
        }
    }

    /// The numbers for a line; they start anew.
    fn told(&mut self) -> String {
        let ms = |d: Duration| d.as_secs_f64() * 1000.0;
        let f = std::mem::take(self);
        (self.began, self.moving, self.came) = (f.began, f.moving, f.came);
        let mut s = format!(
            "frames={} late={} gap={:.0} draw={:.2} longest={:.1}",
            f.n,
            f.late,
            ms(f.gap),
            ms(f.drew) / f64::from(f.n.max(1)),
            ms(f.longest)
        );
        for (name, d) in [("pause", f.pause), ("back", f.back)] {
            if !d.is_zero() {
                s += &format!(" {name}={:.0}", ms(d));
            }
        }
        s
    }
}

/// The group's memory before a trim, when there is a record.
pub(super) fn group() -> Option<Group> {
    log::on().then(Group::now).flatten()
}

/// What a trim gave back since `before`: how long it took, the holes in huge pages after it, and the longest call.
pub(super) fn trimmed(before: Option<Group>, trim: Duration, holes: Duration, longest: Duration) {
    let Some((a, b)) = before.zip(group()) else {
        return;
    };
    let ms = |d: Duration| d.as_secs_f64() * 1000.0;
    log::line(&format!(
        "trim held={} unused={} held-after={} unused-after={} trim={:.1} holes={:.1} longest={:.2}",
        a.held >> 20,
        a.unused >> 20,
        b.held >> 20,
        b.unused >> 20,
        ms(trim),
        ms(holes),
        ms(longest)
    ));
}

impl Live {
    /// Once a second (from `watch`): every minute a line, and a look whether there is still a record to write.
    pub(super) fn memory_log_tick(&self) {
        let (m, now) = (&self.memory_log, Instant::now());
        if m.looked
            .get()
            .is_some_and(|t| now < t + self.memory_log_every())
        {
            return;
        }
        m.looked.set(Some(now));
        let on = log::look(lco_desktop::pad_power::state_dir);
        let begins = on && !m.on.get();
        m.on.set(on);
        if begins || !on {
            // what came before the record is not part of it
            m.frames.take();
        }
        if !on {
            return;
        }
        let (words, trial) = (self.memory_log_words(), u8::from(self.trial));
        // looking and writing take some milliseconds, and the disk may be busy: not on this thread. Without a thread
        // this line is missing
        let _ = std::thread::Builder::new()
            .name("nxe-memory-log".into())
            .spawn(move || {
                if begins {
                    log::line(&format!("start trial={trial} {}", log::program()));
                } else {
                    log::line(&format!("minute {words} {}", log::figures()));
                }
            });
    }

    /// The console ends: what came since the last line, and that it ended by itself. Nothing is drawn any more.
    pub(crate) fn memory_log_end(&self) {
        if self.memory_log.on.get() {
            let words = self.memory_log_words();
            log::line(&format!("minute {words} {}", log::figures()));
            log::line("end");
        }
    }

    /// Where the console is, and its frames since the last time this was asked.
    fn memory_log_words(&self) -> String {
        let mut frames = self.memory_log.frames.get();
        let told = frames.told();
        self.memory_log.frames.set(frames);
        format!(
            "front={} game={} attract={} idle={} {told}",
            u8::from(self.focused.get()),
            u8::from(self.a_game_runs()),
            u8::from(self.attract_on()),
            self.last_input.get().elapsed().as_secs()
        )
    }

    /// [`EVERY`], unless a test says how many seconds.
    fn memory_log_every(&self) -> Duration {
        let test = || {
            std::env::var("NXE_MEMORY_LOG_SECONDS")
                .ok()?
                .parse()
                .ok()
                .map(Duration::from_secs)
        };
        self.trial.then(test).flatten().unwrap_or(EVERY)
    }

    /// Are the frames counted now?
    pub(crate) fn frames_are_logged(&self) -> bool {
        self.memory_log.on.get() && self.focused.get()
    }

    /// The console starts to draw a frame...
    pub(crate) fn frame_begins(&self) {
        let mut f = self.memory_log.frames.get();
        f.begins(Instant::now());
        self.memory_log.frames.set(f);
    }

    /// ... and has drawn it; `moving`: an animation goes on.
    pub(crate) fn frame_ends(&self, moving: bool) {
        let mut f = self.memory_log.frames.get();
        f.ends(Instant::now(), moving);
        self.memory_log.frames.set(f);
    }

    pub(super) fn memory_log_focus(&self, on: bool) {
        let mut f = self.memory_log.frames.get();
        f.focus(on, Instant::now());
        self.memory_log.frames.set(f);
    }
}

#[cfg(test)]
#[path = "memory_log_tests.rs"]
mod tests;
