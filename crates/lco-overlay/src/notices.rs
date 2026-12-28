//! What came by itself (Theme API 1.49, `Toasts.history`) in the guide over a game, for a theme with `[notices]`: the console's list
//! ([`Book`], read from its file while the guide is up) and what the user does with it here, which the console is told.
//! SPDX-License-Identifier: GPL-3.0-only
use crate::cards::Art;
use crate::globals::{self, Pictures};
use lco_core::captures;
use lco_core::guide_pictures::Shape;
use lco_core::notices::{self, Ask, Book};
use slint_interpreter::ComponentInstance;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The console's file is looked at this often.
const EVERY: Duration = Duration::from_secs(1);
/// And the thread that makes the pictures this often while it works.
const SOON: Duration = Duration::from_millis(40);
/// So many have their picture from the first frame on when it was made before: more do not fit on a screen.
const AT_ONCE: usize = 8;

pub struct Notices {
    file: PathBuf,
    /// when the console wrote what is held
    stamp: Option<SystemTime>,
    looked: Instant,
    book: Book,
    /// the words for the times, as they were written last
    when: Vec<String>,
    /// something may have changed since the last write
    stale: bool,
    size: Option<Shape>,
    art: Art,
}

impl Notices {
    /// For the guide that opens now. `file` is the console's.
    pub fn new(file: PathBuf, pics: Pictures, now: Instant) -> Notices {
        let mut n = Notices {
            file,
            stamp: None,
            looked: now,
            book: Book::default(),
            when: Vec::new(),
            stale: true,
            size: pics.sizes.notice.map(|(w, h)| Shape::Fill(w, h)),
            art: Art::new(pics),
        };
        n.read();
        n
    }

    /// The console's file, when it was written since the last look.
    fn read(&mut self) {
        let at = std::fs::metadata(&self.file)
            .and_then(|m| m.modified())
            .ok();
        if at.is_none() || at == self.stamp {
            return;
        }
        self.stamp = at;
        let book = Book::read(&self.file);
        self.stale |= book != self.book;
        self.book = book;
    }

    /// The user did this, or a capture was saved here: it shows at once, and the console is told.
    pub fn answer(&mut self, a: &Ask) {
        self.book.answer(a);
        self.stale = true;
        crate::sound::ask(a);
    }

    /// Takes in what the thread made, and what the console wrote.
    pub fn tick(&mut self, now: Instant) {
        self.stale |= self.art.tick();
        if now.saturating_duration_since(self.looked) >= EVERY {
            self.looked = now;
            self.read();
            self.stale |= self.words() != self.when;
        }
    }

    /// When the loop has to come back for them.
    pub fn wake(&self, now: Instant) -> Instant {
        let next = self.looked + EVERY;
        if self.art.busy() {
            next.min(now + SOON)
        } else {
            next
        }
    }

    fn words(&self) -> Vec<String> {
        let now = captures::clock()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64);
        let l = self.book.list.iter();
        l.map(|t| notices::when_text(t.at, now)).collect()
    }

    /// Writes `Toasts.history`, `unseen` and `quiet` when something changed.
    pub fn write(&mut self, ui: &ComponentInstance) {
        if !std::mem::take(&mut self.stale) {
            return;
        }
        self.when = self.words();
        let mut rows = Vec::with_capacity(self.book.list.len());
        for (i, (t, when)) in self.book.list.iter().zip(&self.when).enumerate() {
            let picture = self
                .size
                .zip(t.picture.as_deref())
                .and_then(|(s, p)| self.art.one(p, s, i < AT_ONCE));
            rows.push(globals::told_value(t, when, picture));
        }
        globals::set_told(ui, rows, self.book.unseen, self.book.quiet);
    }
}
