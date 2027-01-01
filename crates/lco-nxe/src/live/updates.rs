//! Foyer updates itself (docs/updates.md): the Settings page "updates" (Theme API `Forms`), its questions (`Dialog`) and
//! notices (`Toasts`), and the look and the download beside the window. What is fetched, checked and exchanged is
//! `lco_update`'s, the words are `updates_words`'. SPDX-License-Identifier: GPL-3.0-only
use super::updates_words::{self as words, Busy, Place, Said, View, Wrong};
use super::*;
use lco_core::notices::Told;
use lco_update::Version;
use lco_update::fetch::{Net, Source, Trouble};
use lco_update::index::Index;
use lco_update::job::{self, Step};
use lco_update::place::{Image, Kind, Places, same_file};
use lco_update::state::{AGAIN, Failed, Named, Next, State, Store, Why, Work};
use lco_update::swap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{SystemTime, UNIX_EPOCH};

/// The dialogs: a new version is out, the way back, and one that only tells something.
pub(super) const ASK: &str = "update";
pub(super) const ASK_BACK: &str = "update-back";
const TELL: &str = "update-told";

/// The first look comes so many seconds after the start, the next question whether one is due a minute later.
const FIRST: u32 = 20;
/// Nothing is said while the console still opens.
const OPENED: u32 = 8;
/// Something is said or asked when somebody is there and not in the middle of something: so long after the last press.
const THERE: std::ops::RangeInclusive<u64> = 3..=60;
/// How often the page is told how far a download is.
const TELLS: Duration = Duration::from_millis(250);

pub(super) struct Updates {
    /// how this copy got onto the PC: that says whether it can change itself
    kind: Kind,
    /// the file it runs from: `lco_base::installed::running`
    runs: PathBuf,
    here: Version,
    /// when the program that runs, or its AppImage, was put there
    since: Option<SystemTime>,
    store: RefCell<Store>,
    ticks: Cell<u32>,
    /// what runs beside the window, and its number: what a stopped one still sends does not count
    busy: Cell<Busy>,
    run: Cell<u64>,
    stop: RefCell<Arc<AtomicBool>>,
    /// one thing at a time: also a stopped one has to end first
    worker: RefCell<Option<JoinHandle<()>>>,
    /// "Check for updates" was pressed
    asked: Cell<bool>,
    /// there may be files nobody needs any more
    untidy: Cell<bool>,
    wrong: RefCell<Option<Wrong>>,
    /// a download that failed is not gone on with before that
    rests: Cell<Option<Instant>>,
    /// a notice that waits for a good moment
    note: RefCell<Option<String>>,
    restarts: Cell<bool>,
}

impl Updates {
    /// `trial`: a test run, which looks at nothing and writes nothing.
    pub(super) fn new(version: &str, trial: bool) -> Updates {
        let places = Places::from_env();
        let kind = match lco_core::self_exe::path() {
            _ if trial => Kind::Home,
            Some(exe) => Kind::of(&exe, places.as_ref()),
            None => Kind::Other,
        };
        Updates::of(places, kind, lco_base::installed::running(), version, trial)
    }

    fn of(
        places: Option<Places>,
        kind: Kind,
        runs: PathBuf,
        version: &str,
        trial: bool,
    ) -> Updates {
        let store = match &places {
            Some(p) if kind.updates() && !trial => Store::open(p),
            // another copy keeps nothing: what is written there is the home copy's
            _ => Store::dry(
                &places.unwrap_or_else(|| Places::new(Path::new("/"), Path::new("/"))),
                State::default(),
            ),
        };
        let since = std::fs::metadata(&runs).and_then(|m| m.modified());
        Updates {
            kind,
            runs,
            // the test pictures stay the same from version to version
            here: match Version::parse(version) {
                Ok(v) if !trial => v,
                _ => Version::new(0, 1, 0),
            },
            since: since.ok().filter(|_| !trial),
            store: RefCell::new(store),
            ticks: Cell::new(0),
            busy: Cell::new(Busy::No),
            run: Cell::new(0),
            stop: Default::default(),
            worker: Default::default(),
            asked: Cell::new(false),
            untidy: Cell::new(!trial),
            wrong: Default::default(),
            rests: Cell::new(None),
            note: Default::default(),
            restarts: Cell::new(false),
        }
    }

    /// The version that runs.
    pub(super) fn here(&self) -> &Version {
        &self.here
    }

    /// What lies where this copy was started from.
    fn place(&self, trial: bool) -> Place {
        let places = &self.store.borrow().places;
        let there = places.program();
        if trial || !self.kind.updates() || same_file(&self.runs, &there) {
            return Place::Itself;
        }
        let image = places.image.as_ref();
        if image.map_or_else(|| there.exists(), Image::starts) {
            Place::Another
        } else if image.is_some()
            && !there.exists()
            && lco_base::installed::lies_at(&self.runs).is_some()
        {
            Place::Moved
        } else {
            Place::Gone
        }
    }

    #[cfg(test)]
    pub(super) fn asks(&self) -> bool {
        self.offer().is_some()
    }

    /// The version to ask about; none for a copy that cannot update itself.
    fn offer(&self) -> Option<Index> {
        let s = self.store.borrow();
        // a copy that was put in by hand may be newer than its number says
        let by_hand = (self.since.filter(|_| s.state.about.is_none()))
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs());
        let i = s.state.ask(&self.here, by_hand).cloned();
        i.filter(|_| self.kind.updates())
    }
}

/// The clock of what is remembered. The words use the one the picture net can stop.
fn unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// A fault in there is an answer like any other: the page must not wait for ever.
fn guarded<T>(f: impl FnOnce() -> Result<T, Trouble>) -> Result<T, Trouble> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f))
        .unwrap_or_else(|_| Err(Trouble::Broken("the updater failed".into())))
}

impl Live {
    pub(super) fn updates_view<R>(&self, f: impl FnOnce(&View) -> R) -> R {
        let u = &self.updates;
        let place = u.place(self.trial);
        let (store, wrong) = (u.store.borrow(), u.wrong.borrow());
        f(&View {
            kind: u.kind,
            here: &u.here,
            since: u.since,
            state: &store.state,
            busy: u.busy.get(),
            wrong: wrong.as_ref(),
            game: !self.safe_ok(),
            place,
            half: !self.trial && u.kind.updates() && swap::waits(&store.places),
            now: lco_core::captures::clock(),
        })
    }

    /// The settings. What was seen at another address than theirs does not count any more.
    fn updates_config(&self) -> lco_core::config::Config {
        let c = self.shared.share_config();
        let new = {
            let mut s = self.updates.store.borrow_mut();
            s.state.looks_at(c.update_from.trim())
        };
        if new {
            self.updates_drop();
            self.updates.rests.set(None);
        }
        c
    }

    /// What stands behind "Foyer" in the list.
    pub(super) fn updates_summary(&self) -> String {
        self.updates_config();
        self.updates_view(|v| v.summary())
    }

    // ---- Settings -> Updates -> Foyer
    pub(super) fn updates_page(&self) -> Vec<Value> {
        let c = self.updates_config();
        let (buttons, facts, foot) = self.updates_view(|v| (v.rows(), v.facts(), v.foot()));
        let mut l: Vec<Value> = buttons
            .iter()
            .map(|r| {
                self.row(
                    r.id,
                    "button",
                    &r.label,
                    &[("help", s(&r.help)), ("enabled", b(r.on))],
                )
            })
            .collect();
        l.push(self.row(
            "updates-auto",
            "toggle",
            "Check every day",
            &[
                ("flag", b(c.update_look)),
                (
                    "help",
                    s("Foyer checks once a day for a new version. Nothing is downloaded until you say so."),
                ),
            ],
        ));
        let mut t = self.told.borrow_mut();
        for (label, value) in facts {
            t.fact(label, &value);
        }
        if !c.update_from.trim().is_empty() {
            match Source::parse(&c.update_from) {
                Ok(f) => t.fact("Comes from", &words::comes_from(&f)),
                Err(e) => t.bad("Comes from", &e),
            }
        }
        t.foot = foot.into();
        l
    }

    /// The page follows what happens while it is open.
    fn updates_show(&self) {
        if self.top().route == "settings"
            && matches!(self.form_now().0, "updates-foyer" | super::parts::LIST)
            && !self.on_layout()
            && !self.on_launch()
            && !self.on_ext()
        {
            self.show_form();
        }
        post(|h| h.update_page_sync());
    }

    pub(super) fn updates_auto(self: &Rc<Live>, on: bool) {
        if !self.shared.share_edit(|c| c.update_look = on) {
            self.toast("It could not be saved.");
        }
    }

    /// A press of one of the page's buttons. False: it is none of them.
    pub(super) fn updates_press(self: &Rc<Live>, id: &str) -> bool {
        let u = &self.updates;
        match id {
            words::LOOK => {
                u.asked.set(true);
                self.updates_go_on();
            }
            words::NOW => {}
            words::GET => self.updates_want(),
            words::STOP => self.updates_stop(),
            words::RESTART => self.updates_leave(),
            words::BACK => self.updates_back_ask(),
            words::NEWS => {
                let news = self.updates_view(|v| {
                    v.news()
                        .map(|(v, t)| (format!("New in {v}"), t.to_string()))
                });
                if let Some((title, text)) = news {
                    self.updates_dialog(TELL, &title, &text, &["OK"]);
                }
            }
            _ => return false,
        }
        // somebody uses the page: the start is over, nothing has to wait for that
        u.ticks.set(u.ticks.get().max(FIRST));
        true
    }

    /// A question whose second button leaves everything as it is, or, with one button, something to read. Neither has a
    /// dangerous one.
    pub(super) fn updates_dialog(
        self: &Rc<Live>,
        id: &str,
        title: &str,
        body: &str,
        buttons: &[&str],
    ) {
        let last = buttons.len() as f64 - 1.0;
        self.dialog_shows(
            id,
            &[
                (
                    "kind",
                    s(if buttons.len() > 1 { "confirm" } else { "info" }),
                ),
                ("title", s(title)),
                ("body", s(body)),
                ("buttons", rows(buttons.iter().map(|t| s(t)).collect())),
                ("default-index", n(last)),
                ("danger-index", n(-1.0)),
                ("cancel-index", n(last)),
                ("progress", n(-1.0)),
            ],
        );
    }

    // ---- beside the window
    /// Once a second.
    pub(super) fn updates_tick(self: &Rc<Live>) {
        let u = &self.updates;
        if self.trial {
            return;
        }
        let t = u.ticks.get().saturating_add(1);
        u.ticks.set(t);
        if t == 1 {
            self.updates_config();
        }
        if !self.safe_ok() {
            // the line and the disk are the game's: a download goes on after it
            if matches!(u.busy.get(), Busy::Fetching(_) | Busy::Checking) {
                u.stop.borrow().store(true, Ordering::Relaxed);
            }
            if u.asked.get() {
                self.updates_go_on();
            }
            return;
        }
        // what may come by itself is not asked about: it is fetched, and goes in when Foyer starts the next time
        if t >= FIRST
            && u.place(self.trial) == Place::Itself
            && self.shared.share_config().component_auto
            && u.offer().is_some()
        {
            self.updates_want();
        }
        if t >= OPENED {
            self.updates_talk();
        }
        let more = u.asked.get() || u.untidy.get() || u.store.borrow().state.wanted;
        if t % 60 == FIRST || (t > FIRST && more) {
            self.updates_go_on();
        }
    }

    /// Begin what is due, when nothing runs.
    fn updates_go_on(self: &Rc<Live>) {
        let u = &self.updates;
        // a look somebody asked for is a few hundred bytes: a game does not notice it
        let may = self.safe_ok() || u.asked.get();
        if self.trial
            || !may
            || u.busy.get() != Busy::No
            || u.worker.borrow().as_ref().is_some_and(|w| !w.is_finished())
        {
            return;
        }
        let c = self.updates_config();
        let rests = u.rests.get().is_some_and(|t| t > Instant::now());
        let work = match u.asked.take() {
            true => Some(Work::Look),
            false => {
                let s = u.store.borrow();
                s.state.work(&u.here, c.update_look, rests, unix())
            }
        };
        let Some(work) = work else {
            if u.untidy.take() {
                let store = u.store.borrow().clone();
                self.updates_run(move |_| store.prune());
            }
            return;
        };
        let from = match Source::parse(&c.update_from) {
            Ok(f) => f,
            // the page shows it in full
            Err(e) => return self.updates_looked(u.run.get(), Err(Trouble::Broken(e))),
        };
        let found = u.store.borrow().state.found.clone();
        match (work, found) {
            (Work::Get, Some(index)) => self.updates_get(from, index),
            _ => {
                u.busy.set(Busy::Looking);
                self.updates_run(move |run| {
                    let r = guarded(|| Net::default().index(&from));
                    post(move |h| h.updates_looked(run, r));
                });
            }
        }
        self.updates_show();
    }

    fn updates_run(&self, work: impl FnOnce(u64) + Send + 'static) {
        let u = &self.updates;
        let run = u.run.get() + 1;
        u.run.set(run);
        let made = std::thread::Builder::new().name("lco-update".into());
        match made.spawn(move || work(run)) {
            Ok(h) => *u.worker.borrow_mut() = Some(h),
            Err(e) => {
                tracing::warn!("updates: no thread: {e}");
                u.busy.set(Busy::No);
                self.updates_rest();
            }
        }
    }

    /// Nothing is fetched for a while.
    fn updates_rest(&self) {
        let until = Instant::now() + Duration::from_secs(AGAIN);
        self.updates.rests.set(Some(until));
    }

    /// The answer of run `run` is here. False: it was stopped, its answer does not count.
    fn updates_ends(&self, run: u64) -> bool {
        let u = &self.updates;
        let ours = run == u.run.get();
        if ours {
            u.busy.set(Busy::No);
        }
        ours
    }

    fn updates_looked(self: &Rc<Live>, run: u64, r: Result<Index, Trouble>) {
        if !self.updates_ends(run) {
            return;
        }
        let u = &self.updates;
        {
            let mut s = u.store.borrow_mut();
            let found = match r {
                Ok(i) => Ok(Some(i)),
                Err(Trouble::Nothing) => Ok(None),
                Err(e) => Err(e),
            };
            match found {
                Ok(found) => {
                    match &found {
                        Some(i) => tracing::info!("updates: the newest version is {}", i.version),
                        None => tracing::info!("updates: no version is published"),
                    }
                    s.state.seen(found, &u.here, unix());
                    u.wrong.take();
                    u.rests.set(None);
                }
                Err(why) => {
                    tracing::warn!("updates: the look failed: {why:?}");
                    s.state.tried = unix();
                    self.updates_rest();
                    *u.wrong.borrow_mut() = Some(Wrong {
                        get: false,
                        why,
                        there: 0,
                    });
                }
            }
            s.save();
        }
        self.updates_show();
    }

    /// "Update to X": from here on it is fetched until it is there, or until somebody stops it.
    pub(super) fn updates_want(self: &Rc<Live>) {
        let u = &self.updates;
        // the page says what happened
        if u.place(self.trial) != Place::Itself {
            return self.updates_show();
        }
        {
            let mut s = u.store.borrow_mut();
            // what is planned from here on belongs to what is installed now
            s.bind();
            let Some(v) = s.state.offer(&u.here).map(|i| i.version.clone()) else {
                return;
            };
            s.state.quiet = Some(v);
            s.state.failed = None;
            s.state.wanted = true;
            s.save();
        }
        // what was not there, or was not what the list says, may be right in the list of today
        if let Some(Trouble::Gone | Trouble::Nothing | Trouble::Broken(_)) =
            u.wrong.take().map(|w| w.why)
        {
            u.asked.set(true);
        }
        u.rests.set(None);
        self.updates_go_on();
        self.updates_show();
    }

    fn updates_get(self: &Rc<Live>, from: Source, index: Index) {
        let u = &self.updates;
        let stop = Arc::new(AtomicBool::new(false));
        *u.stop.borrow_mut() = stop.clone();
        let store = u.store.borrow().clone();
        u.untidy.set(false);
        u.busy.set(Busy::Fetching(0));
        tracing::info!("updates: fetching {} from {}", index.version, from.label());
        self.updates_run(move |run| {
            let mut last: Option<Instant> = None;
            let mut tell = |s: Step| {
                if s != Step::Checking && last.is_some_and(|t| t.elapsed() < TELLS) {
                    return;
                }
                last = Some(Instant::now());
                post(move |h| h.updates_step(run, s));
            };
            let r = guarded(|| {
                // first the room of what nobody needs any more
                store.prune();
                let net = Net::default();
                job::get(&net, &from, &index, &store.places, &stop, &mut tell)
            });
            post(move |h| h.updates_got(run, index.version, r));
        });
    }

    fn updates_step(&self, run: u64, step: Step) {
        let u = &self.updates;
        if run != u.run.get() {
            return;
        }
        let was = self.updates_view(|v| v.rows());
        u.busy.set(match step {
            Step::Fetching(n) => Busy::Fetching(n),
            Step::Checking => Busy::Checking,
        });
        if self.updates_view(|v| v.rows()) != was {
            self.updates_show();
        }
    }

    fn updates_got(self: &Rc<Live>, run: u64, v: Version, r: Result<Named, Trouble>) {
        let u = &self.updates;
        let there = match u.busy.get() {
            Busy::Fetching(n) => n,
            _ => 0,
        };
        if !self.updates_ends(run) {
            return;
        }
        u.untidy.set(true);
        let gone = u.place(self.trial) == Place::Gone;
        match r {
            Ok(set) => {
                let mut s = u.store.borrow_mut();
                // another build was put in while it came: that one may be the newer one, and nobody wanted this one over it
                let same = s.bind();
                s.state.wanted = false;
                if same {
                    tracing::info!("updates: {v} is ready");
                    s.state.next = Some(Next::update(set));
                    // the page tells that there is nothing to put it into
                    *u.note.borrow_mut() = (!gone).then(|| words::ready(&v));
                } else {
                    tracing::info!("updates: {v} is not put over the build that was installed");
                }
                s.save();
            }
            // a game began: it goes on later
            Err(Trouble::Stopped) => {}
            Err(why) => {
                tracing::warn!("updates: {v} was not fetched: {why:?}");
                let again = matches!(why, Trouble::Offline | Trouble::Cut | Trouble::Status(_));
                {
                    let mut s = u.store.borrow_mut();
                    s.state.wanted = again;
                    if let Trouble::Unfit(_) = why {
                        s.state.failed = Some(Failed {
                            version: v.clone(),
                            why: Why::Unfit,
                        });
                    }
                    s.save();
                }
                if again {
                    self.updates_rest();
                } else {
                    *u.note.borrow_mut() = Some(words::not_fetched(&v));
                }
                *u.wrong.borrow_mut() = Some(Wrong {
                    get: true,
                    why,
                    there,
                });
            }
        }
        self.updates_show();
    }

    /// What runs beside the window is to end, and what it still sends does not count.
    fn updates_drop(&self) {
        let u = &self.updates;
        u.stop.borrow().store(true, Ordering::Relaxed);
        u.run.set(u.run.get() + 1);
        u.busy.set(Busy::No);
        u.wrong.take();
        u.untidy.set(true);
    }

    fn updates_stop(self: &Rc<Live>) {
        self.updates_drop();
        {
            let mut s = self.updates.store.borrow_mut();
            s.state.wanted = false;
            s.save();
        }
        self.updates_show();
    }

    // ---- what is said and asked
    /// Is somebody there, not in the middle of something, and nothing in the way of a question?
    pub(super) fn quiet_moment(&self) -> bool {
        // the test pictures wait for nobody
        let there = self.trial || THERE.contains(&self.last_input.get().elapsed().as_secs());
        there && !self.attract_on() && !self.intro_on() && self.attract_may()
    }

    /// Say what waits to be said, or ask, when the console is in front with nothing open and no game.
    fn updates_talk(self: &Rc<Live>) {
        let u = &self.updates;
        let say = u.store.borrow().state.say.is_some();
        if !say && u.offer().is_none() && u.note.borrow().is_none() {
            return;
        }
        if !self.quiet_moment() {
            return;
        }
        if say {
            let said = {
                let mut s = u.store.borrow_mut();
                let said = s.state.say.take().map(|x| {
                    let kept = s.places.updates().join("changed");
                    words::said(&x, &downloads::dir_text(&kept))
                });
                s.save();
                said
            };
            match said {
                Some(Said::Notice(t)) => self.tell(&t, Told::of("ok", "Update", &t)),
                Some(Said::Dialog { title, body }) => {
                    self.updates_dialog(TELL, &title, &body, &["OK"]);
                }
                None => {}
            }
            return;
        }
        let note = u.note.take();
        if let Some(t) = note {
            self.tell(&t, Told::of("info", "Update", &t));
            return;
        }
        let top = self.top();
        if top.route == "home" && top.page.is_empty() && u.place(self.trial) == Place::Itself {
            self.updates_ask();
        }
    }

    /// "Later": this version is not asked about again. The page goes on offering it.
    pub(super) fn updates_later(&self) {
        let u = &self.updates;
        let mut s = u.store.borrow_mut();
        let v = s.state.offer(&u.here).map(|i| i.version.clone());
        if let Some(v) = v.filter(|v| s.state.quiet.as_ref() != Some(v)) {
            s.state.quiet = Some(v);
            s.save();
        }
    }

    /// "Update by itself" was switched on: what is out is fetched, also a version that was put off, but not one that failed here.
    pub(super) fn updates_take(self: &Rc<Live>) {
        let u = &self.updates;
        let fits = {
            let s = &u.store.borrow().state;
            s.next.is_none()
                && !s.wanted
                && (s.offer(&u.here))
                    .is_some_and(|i| s.failed.as_ref().is_none_or(|f| f.version != i.version))
        };
        if fits && !self.trial && u.kind.updates() {
            self.updates_want();
        }
    }

    /// The question about a new version. It counts as asked once it is shown: whatever takes it away, the page still offers
    /// that version.
    fn updates_ask(self: &Rc<Live>) {
        let u = &self.updates;
        let Some(i) = u.offer() else { return };
        let q = {
            let mut s = u.store.borrow_mut();
            s.state.quiet = Some(i.version.clone());
            s.save();
            let size = s.state.package(&i).map_or(0, |p| p.size);
            words::question(&i, size, &u.here)
        };
        self.sound("open");
        self.updates_dialog(ASK, &q.0, &q.1, &["Update now", "Later"]);
    }

    /// "Update now" in the question: the page is not open, so a notice says that it began.
    pub(super) fn updates_yes(self: &Rc<Live>) {
        self.updates_want();
        let v = {
            let s = &self.updates.store.borrow().state;
            s.quiet.clone().filter(|_| s.wanted)
        };
        if let Some(v) = v {
            self.toast(&format!("Downloading Foyer {v}"));
        }
    }

    fn updates_back_ask(self: &Rc<Live>) {
        let db = self.updates.store.borrow().state.previous.clone();
        let missing = db
            .zip(self.state_db_path())
            .and_then(|(p, f)| lco_state::step_back::missing_since(&f, p.db));
        let q = self.updates_view(|v| v.back_question(missing));
        if let Some((title, body, button)) = q {
            self.ask(ASK_BACK, &title, &body, &[button, "Stay"]);
        }
    }

    pub(super) fn updates_back_yes(self: &Rc<Live>) {
        let planned = {
            let u = &self.updates;
            let mut s = u.store.borrow_mut();
            s.bind();
            s.state.next = s.state.previous.clone().map(|set| {
                // the newer of the two is on trial again, as any update
                if set.version.cmp_precedence(&u.here).is_gt() {
                    Next::update(set)
                } else {
                    Next::back(set)
                }
            });
            s.state.next.is_some()
        };
        if planned {
            self.updates_leave();
        } else {
            self.refuse("That version is not kept any more.");
            self.updates_show();
        }
    }

    // ---- the console starts again
    /// The window closes and the program starts anew; what waits goes in then (`lco_update::start`).
    fn updates_leave(self: &Rc<Live>) {
        let u = &self.updates;
        if self.leaving.get() || u.restarts.get() {
            return;
        }
        if self.trial {
            self.toast("A test run does not restart.");
            return;
        }
        if !self.safe_ok() {
            return self.updates_stays("Close the game first.");
        }
        if !u.store.borrow_mut().save_now() {
            return self.updates_stays("It could not be saved.");
        }
        u.restarts.set(true);
        self.cover_then(None, |l| {
            if l.safe_ok() {
                l.leaving.set(true);
                let _ = slint::quit_event_loop();
            } else {
                l.updates.restarts.set(false);
                l.cover_off();
                l.updates_stays("Close the game first.");
            }
        });
    }

    /// Close the window and start the program again as it is: what is read at the start is another one now.
    pub(super) fn start_anew(self: &Rc<Live>) {
        let u = &self.updates;
        if self.leaving.get() || u.restarts.get() {
            return;
        }
        if self.trial {
            self.toast("A test run does not restart.");
            return;
        }
        if !self.safe_ok() {
            return self.refuse("Close the game first.");
        }
        u.restarts.set(true);
        self.cover_then(None, |l| {
            if l.safe_ok() {
                l.leaving.set(true);
                let _ = slint::quit_event_loop();
            } else {
                l.updates.restarts.set(false);
                l.cover_off();
                l.refuse("Close the game first.");
            }
        });
    }

    /// It does not start again now. The version of before is not kept for later: it would come as a surprise.
    fn updates_stays(self: &Rc<Live>, why: &str) {
        {
            let mut s = self.updates.store.borrow_mut();
            let State { next, previous, .. } = &mut s.state;
            next.take_if(|n| previous.as_ref() == Some(&n.set));
            s.save();
        }
        self.refuse(why);
        self.updates_show();
    }

    /// Was "Restart now" or "Go back" what ended the loop?
    pub(crate) fn update_restarts(&self) -> bool {
        self.updates.restarts.get()
    }

    /// The window has drawn for a while: a new version has proved itself.
    pub(crate) fn update_runs(&self) {
        let u = &self.updates;
        let mut s = u.store.borrow_mut();
        if let Some(say) = s.state.trial_passed() {
            tracing::info!("updates: {} runs", u.here);
            s.state.say = Some(say);
            s.save();
            u.untidy.set(true);
        }
    }

    /// The window was closed before that: nothing was shown to be wrong, so this start of a new version does not count.
    pub(crate) fn update_left(&self) {
        let mut s = self.updates.store.borrow_mut();
        if s.state.trial.is_some() {
            s.state.trial_open();
            s.save_now();
        }
    }
}

impl Live {
    /// A step of the picture walk, "updates NAME": the page in a state that takes a server or a real update to get to.
    pub(crate) fn step_updates(self: &Rc<Live>, what: &str) {
        if !self.trial {
            return;
        }
        let u = &self.updates;
        u.busy.set(match what {
            "looking" => Busy::Looking,
            "fetching" => Busy::Fetching(43 << 20),
            "checking" => Busy::Checking,
            _ => Busy::No,
        });
        let i = words::sample();
        let set = |version: Version| Named {
            id: String::new(),
            version,
            db: lco_state::db::LATEST,
            time: i.time,
        };
        let clock = lco_core::captures::clock().duration_since(UNIX_EPOCH);
        let state = State {
            looked: clock.map_or(0, |d| d.as_secs() - 3600),
            found: (what != "none").then(|| Index {
                // longer than the page, with headings
                notes: match what {
                    "long" => words::SAMPLE_PAGE.into(),
                    _ => i.notes.clone(),
                },
                ..i.clone()
            }),
            wanted: matches!(what, "fetching" | "checking"),
            next: (what == "ready").then(|| Next::update(set(i.version.clone()))),
            previous: (what == "back").then(|| set(Version::new(0, 0, 9))),
            ..State::default()
        };
        u.store.borrow_mut().state = state;
        *u.wrong.borrow_mut() = (what == "room").then_some(Wrong {
            get: true,
            why: Trouble::Room(300 << 20),
            there: 0,
        });
        self.updates_show();
        match what {
            "ask" => self.updates_ask(),
            "undone" => {
                u.store.borrow_mut().state.say = Some(lco_update::state::Say::Undone {
                    version: i.version.to_string(),
                    back: u.here.to_string(),
                });
                self.updates_talk();
            }
            _ => {}
        }
    }
}

#[cfg(test)]
#[path = "updates_tests.rs"]
mod tests;
