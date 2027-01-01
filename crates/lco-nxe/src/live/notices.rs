//! What comes by itself (Theme API 1.49): a download that ended, a mod put in its place, a controller, a capture, a thing earned. NXE and
//! every theme without `[notices]` in its theme.toml hear of it as they always did: one line, one after the other's back. A theme with the
//! table has a list of them (`Toasts.history`, the words are `lco_core::notices`'), pop-ups with a head and a picture that wait for each
//! other, over a running game too when it asks for that, and Do not disturb. SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_core::friend_notes::MESSAGE;
use lco_core::guide_pictures::Shape;
use lco_core::notices::{self as nt, Ask, Book, Told};
use std::collections::VecDeque;

/// So long after one is gone the next one comes.
const BETWEEN: Duration = Duration::from_millis(400);
/// Somebody else has the place: it is looked at again after this.
const LOOK: Duration = Duration::from_millis(700);
/// So many wait for their turn; what comes on top of them is in the list only.
const WAIT_MOST: usize = 4;
/// The same where there is no list.
const WAIT_ALL: usize = 20;
/// The sound of a theme for a thing that was earned; without one it is the sound of every notice.
const AWARD: &str = "award";

/// How a notice comes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Comes {
    /// by itself: it is kept in the list, and pops up unless the user wants to be left alone
    News,
    /// by a press: kept, and it pops up always
    Answer,
    /// by itself, and it is over in a moment (a controller that connects): nobody looks for it in the list
    Passing,
    /// that too, but the user has to know it now (the battery of the controller runs out)
    Urgent,
}

#[derive(Default)]
pub(super) struct Notices {
    book: RefCell<Book>,
    /// the words for the times, as they were put last
    when: RefCell<Vec<String>>,
    /// they pop up one after the other
    waiting: RefCell<VecDeque<Told>>,
    timer: Timer,
    /// a notice stands until then, whoever sent it
    pub(super) until: Cell<Option<Instant>>,
}

impl Live {
    /// The theme has a list for what comes by itself.
    pub(super) fn notices_on(&self) -> bool {
        self.theme_id.is_some() && self.toml.get("notices").is_some_and(|v| v.is_table())
    }

    fn notices_flag(&self, k: &str) -> bool {
        self.notices_on() && self.table("notices").get(k).and_then(|v| v.as_bool()) == Some(true)
    }

    /// A notice comes over a running game, too, when an overlay is there for it.
    pub(super) fn notices_over(&self) -> bool {
        self.notices_flag("over_games") || !self.notices_on()
    }

    /// The theme tells of things that were earned.
    pub(super) fn awards_on(&self) -> bool {
        self.notices_flag("awards")
    }

    /// The user wants to be left alone: nothing pops up by itself.
    pub(super) fn notices_quiet(&self) -> bool {
        self.notices_on() && self.notices.book.borrow().quiet
    }

    /// 1.57: how long a notice stands over a game: as the theme says (`[notices] seconds`), else `ms`.
    pub(super) fn over_ms(&self, ms: u64) -> u64 {
        let said = self
            .notices_on()
            .then(|| self.table("notices").get("seconds")?.as_integer())
            .flatten();
        match said {
            Some(s @ 1..) => s.min(60) as u64 * 1000,
            _ => ms,
        }
    }

    /// 1.57: the sound of a notice over a game that is in no list, for a theme that wants one.
    pub(super) fn over_sound(&self, kind: &str) {
        if self.notices_flag("sound")
            && !self.notices_quiet()
            && let Some(slot) = self.notice_slot(kind)
        {
            self.sound_over(slot);
        }
    }

    /// Something came by itself. `plain` is the one line it is in NXE.
    pub(super) fn tell(self: &Rc<Live>, plain: &str, t: Told) {
        self.tell_as(plain, "info", t);
    }

    /// [`Live::tell`] of what NXE has a kind for, too.
    pub(super) fn tell_as(self: &Rc<Live>, plain: &str, kind: &str, t: Told) {
        if self.notices_on() {
            self.notice_came(t, Comes::News);
        } else {
            self.toast_as(plain, kind);
        }
    }

    /// Only for a theme with a list: it goes into the list and pops up, as `how` says.
    pub(super) fn notice_came(self: &Rc<Live>, t: Told, how: Comes) {
        // what is told of a game has the game's picture
        let picture = t.picture.clone().or_else(|| self.small_of(&t.key));
        let t = Told {
            at: lco_base::clock::now(),
            picture,
            ..t
        };
        if matches!(how, Comes::News | Comes::Answer) {
            self.notices.book.borrow_mut().tell(t.clone());
            self.notices_changed();
        }
        if matches!(how, Comes::News | Comes::Passing) && self.notices_quiet() {
            return;
        }
        self.notice_queue(t);
    }

    /// It pops up when its turn comes. What NXE tells about a friend comes here directly: it has no list, but two messages wait for each
    /// other there, too.
    pub(super) fn notice_queue(self: &Rc<Live>, t: Told) {
        {
            let mut w = self.notices.waiting.borrow_mut();
            // of one friend the newest message waits, the others are in the chat it leads to
            if t.kind == MESSAGE
                && !t.key.is_empty()
                && let Some(x) = w.iter_mut().find(|x| x.kind == t.kind && x.key == t.key)
            {
                *x = t;
                return;
            }
            // (NXE has no list: there more of them wait)
            let most = match self.notices_on() {
                true => WAIT_MOST,
                false => WAIT_ALL,
            };
            if w.len() >= most {
                // (no words: the log may be shown to somebody)
                tracing::debug!("notices: one of the kind {:?} is in the list only", t.kind);
                return;
            }
            w.push_back(t);
        }
        self.notice_next();
    }

    /// A step of the picture walk: a notice somebody made up, "kind|head|text[|picture]".
    pub(crate) fn step_notice(self: &Rc<Live>, t: &str) {
        let w: Vec<&str> = t.trim().split('|').collect();
        let at = |i: usize| w.get(i).copied().unwrap_or_default().trim();
        let picture = Some(at(3)).filter(|p| !p.is_empty()).map(PathBuf::from);
        let t = Told::of(at(0), at(1), at(2));
        self.tell(at(2), Told { picture, ..t });
    }

    /// A capture was saved by a press: it is in the list, and the answer to the press has its picture.
    pub(super) fn capture_told(self: &Rc<Live>, game: &str, words: &str, file: &Path) {
        // (and a guide with cards has its pictures from the first frame)
        let sizes = self.guide_sizes();
        for size in [sizes.card, sizes.wide].into_iter().flatten() {
            self.made_picture(file, Shape::of(Some(size)));
        }
        self.notice_came(Told::capture(game, words, file), Comes::Answer);
    }

    /// The next one pops up, when nothing else stands there: another notice, or one with an Undo on it.
    pub(super) fn notice_next(self: &Rc<Live>) {
        let n = &self.notices;
        if n.waiting.borrow().is_empty() {
            return;
        }
        let stands = n
            .until
            .get()
            .and_then(|t| t.checked_duration_since(Instant::now()));
        if let Some(d) = stands {
            self.notice_later(d + BETWEEN);
            return;
        }
        if self.org_undo.borrow().is_some() {
            self.notice_later(LOOK);
            return;
        }
        let Some(t) = n.waiting.borrow_mut().pop_front() else {
            return;
        };
        // its picture is there before it is
        let shape = self.notice_shape();
        if let Some((p, shape)) = t.picture.clone().zip(shape)
            && self.card_store().there(&p, shape).is_none()
        {
            let store = self.card_store().clone();
            let made = std::thread::Builder::new()
                .name("lco-notice-art".into())
                .spawn(move || {
                    let _ = store.make(&p, shape);
                    post(move |h| h.notice_show(&t));
                });
            if let Err(e) = made {
                tracing::warn!("notices: no worker: {e}");
            }
            // (nothing overtakes it)
            n.until.set(Some(Instant::now() + LOOK));
            return;
        }
        self.notice_show(&t);
    }

    fn notice_later(&self, d: Duration) {
        self.notices.timer.start(TimerMode::SingleShot, d, || {
            if let Some(h) = LIVE.with_borrow(std::rc::Weak::upgrade) {
                h.notice_next();
            }
        });
    }

    /// Over the game in front when the theme wants that and an overlay stands there, else in the console.
    fn notice_show(self: &Rc<Live>, t: &Told) {
        let ms = self.over_ms(self.ms("toast_ms", 5000));
        let over = !self.focused.get()
            && self.notices_over()
            && self.notice_standing(&t.notice(ms as u32));
        if over {
            let until = Instant::now() + Duration::from_millis(ms);
            self.notices.until.set(Some(until));
            // (a theme that asks for the sounds minds do not disturb, for what pops up under it too)
            let hushed = self.notices_flag("sound") && self.notices_quiet();
            if let Some(slot) = self.notice_slot(&t.kind).filter(|_| !hushed) {
                self.sound_over(slot);
            }
        } else {
            self.toast_told(t, "");
            // 1.60: a message, or something else about a friend: the guide button opens it while it stands
            if t.action.starts_with("friends.") {
                self.notice_leads(&t.action, &t.key);
            }
        }
        self.notice_next();
    }

    /// The sound of a notice of this kind: none for a song (it would be heard over the song), nor for a capture, which has its own. What
    /// went wrong sounds like it in a theme of its own: NXE has the sound, but its notices are silent.
    pub(super) fn notice_slot(&self, kind: &str) -> Option<&'static str> {
        match kind {
            "music" | nt::CAPTURE => None,
            nt::AWARD if self.has_sound(AWARD) => Some(AWARD),
            "error" if self.theme_id.is_some() && self.has_sound("error") => Some("error"),
            _ => self.has_sound("toast").then_some("toast"),
        }
    }

    fn notice_shape(&self) -> Option<Shape> {
        let sizes = self.guide_sizes();
        sizes.notice.map(|n| sizes.game(n))
    }

    /// The picture of a notice as large as the theme draws it; it comes a moment later when it is not made yet.
    pub(super) fn notice_picture(&self, file: Option<&Path>) -> Option<Image> {
        self.made_picture(file?, self.notice_shape()?)
    }

    /// The user did something with the list, here or in the guide over a game (which tells of its captures this way, too).
    pub(super) fn notices_ask(self: &Rc<Live>, a: Ask) {
        if !self.notices_on() {
            return;
        }
        self.notices.book.borrow_mut().answer(&a);
        if let Ask::Quiet(on) = a {
            if on {
                self.notices.waiting.borrow_mut().clear();
            }
            self.keep_in(&self.notices_at(), "quiet", Some(toml::Value::Boolean(on)));
        }
        self.notices_changed();
    }

    /// Where settings.toml keeps what the user said about them, for this theme.
    fn notices_at(&self) -> Vec<String> {
        let id = self.theme_id.clone().unwrap_or_default();
        vec!["themes".into(), id, "notices".into()]
    }

    /// A theme is shown: Do not disturb is as the user left it. (The file still has the list of a console before this one.)
    pub(super) fn notices_start(self: &Rc<Live>) {
        if !self.notices_on() {
            return;
        }
        let quiet = self.kept_in(&self.notices_at(), "quiet");
        self.notices.book.borrow_mut().quiet = quiet == Some(toml::Value::Boolean(true));
        self.notices_changed();
    }

    /// Once a second: "5 min ago" goes on.
    pub(super) fn notices_tick(&self) {
        if self.notices_on() && *self.notices.when.borrow() != self.notices_words() {
            self.notices_put();
        }
    }

    fn notices_words(&self) -> Vec<String> {
        let now = lco_base::clock::now();
        let b = self.notices.book.borrow();
        b.list.iter().map(|t| nt::when_text(t.at, now)).collect()
    }

    /// The list is another one: the theme has it, and so has the guide over a game.
    fn notices_changed(&self) {
        self.notices_put();
        if self.trial {
            return;
        }
        if let Err(e) = self.notices.book.borrow().write(&nt::path()) {
            tracing::warn!("overlay: the notices were not written: {e}");
        }
    }

    /// `Toasts.history`, `unseen` and `quiet`.
    pub(super) fn notices_put(&self) {
        if !self.notices_on() {
            return;
        }
        let when = self.notices_words();
        let book = self.notices.book.borrow().clone();
        let l = book.list.iter().zip(&when).map(|(t, when)| {
            let picture = self.notice_picture(t.picture.as_deref());
            self.made(
                "toast",
                &[
                    ("id", s(&t.id)),
                    ("text", s(&t.text)),
                    ("shown", s(&t.text)),
                    ("kind", s(&t.kind)),
                    ("progress", n(-1.0)),
                    ("head", s(&t.head)),
                    ("has-picture", b(picture.is_some())),
                    ("picture", Value::Image(picture.unwrap_or_else(clear))),
                    ("when-text", s(when)),
                    ("action", s(&t.action)),
                    ("key", s(&t.key)),
                    ("battery-bars", n(-1.0)),
                ],
            )
        });
        self.put("Toasts", "history", rows(l.collect()));
        self.put("Toasts", "unseen", n(book.unseen as f64));
        self.put("Toasts", "quiet", b(book.quiet));
        *self.notices.when.borrow_mut() = when;
    }
}

#[cfg(test)]
#[path = "notices_tests.rs"]
mod tests;
