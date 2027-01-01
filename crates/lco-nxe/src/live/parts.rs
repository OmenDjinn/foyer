//! The parts of Foyer that have versions of their own (docs/components.md): their pages in Settings › Updates and in the
//! Extensions, and the look and the downloads beside the window. What is known, checked and exchanged is `lco_parts`', and so are
//! the rows of a page. SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_parts::fits::Facts;
use lco_parts::job::{self, From, Step};
use lco_parts::list::{List, Section};
use lco_parts::page::{self, Busy, Do, For, View};
use lco_parts::parts::{
    CONTROLLERS, DOWNLOADS, KNOWN, Known, LUDUSAVI, LUTRIS, LUTRIS_BASE, PICTURES, PRESENTMON,
    RECORDER, SCSKILLER, SPOTIFY, STEAM_ADDON, STEAMINPUT, is_theme, known,
};
use lco_parts::store::{Dirs, Store};
use lco_parts::{details, words};
use lco_update::fetch::{Net, Trouble};
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// The Settings page that lists Foyer and its parts.
pub(super) const LIST: &str = "updates";
const LUTRIS_BASE_PAGE: &str = "part-lutris-base";
/// `part-recorder`: the page of a part in that list.
const PAGE: &str = "part-";
/// The page of the first theme in that list: they stand under a heading of their own.
pub(super) const FIRST_THEME: &str = "part-nxe";
/// Before the name of a part that stands in the list of extensions.
const EXT: &str = "official:";
/// Before what a row of a part's page does.
const ROW: &str = "part:";

/// The rows of the list that are no page.
const LOOK: &str = "parts-look";
const AUTO: &str = "parts-auto";
const RESET: &str = "parts-reset";
const COPY: &str = "parts-copy";

pub(super) const ASK_REMOVE: &str = "part-remove";
pub(super) const ASK_RESET: &str = "parts-reset";
/// before Steam is closed for its add-on
pub(super) const ASK_STEAM: &str = "part-steam";
/// before the desktop asks for the password
pub(super) const ASK_ROOT: &str = "part-password";
const TELL: &str = "part-told";
/// The row of something that needs the add-on in Steam.
pub(super) const NEEDS_ADDON: &str = "needs-steam-addon";
/// The same for what hears Spotify.
pub(super) const NEEDS_SPOTIFY: &str = "needs-spotify";

/// The first look comes so many seconds after the start, after the one for Foyer itself, and the next question whether one is due
/// an hour later.
const FIRST: u32 = 40;
const HOUR: u32 = 3600;
/// What a new Foyer brings goes in so many seconds after the start: the first picture comes before it.
const BRING: u32 = 3;
const DAY: u64 = 86_400;
/// How often a page is told how far a download is.
const TELLS: Duration = Duration::from_millis(250);
/// What was seen of the parts counts so long.
const FRESH: Duration = Duration::from_secs(60);

type Id = &'static str;
type Views = BTreeMap<Id, View>;

/// What the worker does next.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Todo {
    /// read the list; `asked`: somebody waits for the answer
    Look {
        asked: bool,
    },
    /// put in what this Foyer brings in its file
    Bring,
    /// look at every part again; `Some`: say how this one is
    Check(Option<Id>),
    /// fetch this version and use it
    Get {
        id: Id,
        version: String,
    },
    /// the one that came with Foyer, of an extension that was not wanted until now
    Aside(Id),
    Back(Id),
    /// ours, or the user's own
    Prefer(Id, bool),
    Remove(Id),
    /// close Steam, so that its add-on can be exchanged
    Restart(Id),
    Reset,
    /// it did its work
    Worked(Id),
    /// it did not; the reason
    Failed(Id, String),
    Copy,
}

impl Todo {
    /// The part whose page says that it goes on.
    fn id(&self) -> Option<Id> {
        match self {
            Todo::Get { id, .. }
            | Todo::Aside(id)
            | Todo::Back(id)
            | Todo::Prefer(id, _)
            | Todo::Remove(id)
            | Todo::Restart(id) => Some(id),
            _ => None,
        }
    }

    /// It changes files, which waits for the end of a game.
    fn waits(&self) -> bool {
        self.id().is_some()
            || matches!(
                self,
                Todo::Reset | Todo::Bring | Todo::Look { asked: false }
            )
    }
}

/// What came of it.
#[derive(Default)]
struct Done {
    views: Option<Views>,
    wrong: Option<Trouble>,
    /// one sentence for the one who asked
    say: Option<String>,
    /// newer versions nobody was told of yet
    news: Vec<(Id, String)>,
    /// text for the clipboard
    copy: Option<String>,
    /// a part went back by itself
    back: Option<Id>,
    /// these came with this Foyer and are used now
    brought: Vec<Id>,
    /// Steam ran and was closed: it is started again
    steam: bool,
}

impl Done {
    /// The part did not do its work: does the version before come back?
    fn back(&mut self, s: &mut Store, k: &'static Known, why: &str, broken: bool, facts: &Facts) {
        let Some(c) = s.failed(k, why, broken, facts) else {
            return;
        };
        let (from, to) = (c.from, c.to);
        tracing::warn!("parts: {} goes back from {from:?} to {to:?}: {why}", k.id);
        self.back = Some(k.id);
        self.say = Some(format!(
            "{} {} did not work. {} is used again.",
            k.name,
            from.unwrap_or_default(),
            to.unwrap_or_else(|| "The one before".into())
        ));
    }
}

#[derive(Default)]
pub(super) struct Parts {
    /// `None`: a test run, which reads and writes nothing
    dirs: Option<Dirs>,
    version: String,
    kind: &'static str,
    /// what is known of each part; empty until they were looked at
    views: RefCell<Views>,
    seen: Cell<Option<Instant>>,
    now: RefCell<Option<Todo>>,
    busy: Cell<Busy>,
    todo: RefCell<VecDeque<Todo>>,
    stop: RefCell<Arc<AtomicBool>>,
    /// a game began while something was fetched
    held: Cell<bool>,
    wrong: RefCell<BTreeMap<Id, String>>,
    /// why the list could not be read
    list: RefCell<String>,
    ticks: Cell<u32>,
    /// these did their work since the start
    good: RefCell<BTreeSet<Id>>,
    /// the one the open question is about
    removing: Cell<Option<Id>>,
    /// whether the add-on in Steam is installed and switched on, and when that was looked at
    addon: Cell<Option<(Instant, bool)>>,
    /// what the answer lets go on
    rooted: RefCell<Option<Todo>>,
    notes: RefCell<VecDeque<String>>,
    /// these are doing something now: another version would come in between
    at_work: RefCell<BTreeSet<Id>>,
}

impl Parts {
    pub(super) fn new(version: &str, trial: bool) -> Parts {
        Parts {
            dirs: Dirs::from_env().filter(|_| !trial),
            version: version.into(),
            kind: if trial { "" } else { kind() },
            views: RefCell::new(if trial { sample("") } else { Views::new() }),
            ..Parts::default()
        }
    }

    fn busy_with(&self, id: Id, game: bool) -> Busy {
        if self.now.borrow().as_ref().and_then(Todo::id) == Some(id) {
            return match self.busy.get() {
                Busy::No => Busy::Checking,
                b => b,
            };
        }
        match self.todo.borrow().iter().any(|t| t.id() == Some(id)) {
            true if game => Busy::Waiting(For::Game),
            true if self.at_work.borrow().contains(&id) => Busy::Waiting(For::Itself),
            true => Busy::Waiting(For::Turn),
            false => Busy::No,
        }
    }

    /// The first one that may go on now.
    fn next(&self, game: bool) -> Option<Todo> {
        let mut l = self.todo.borrow_mut();
        let work = self.at_work.borrow();
        let held = |t: &Todo| t.id().is_some_and(|id| work.contains(id));
        let i = l.iter().position(|t| !(game && t.waits() || held(t)))?;
        l.remove(i)
    }

    fn add(&self, t: Todo) {
        let mut l = self.todo.borrow_mut();
        if !l.contains(&t) && self.now.borrow().as_ref() != Some(&t) {
            l.push_back(t);
        }
    }
}

/// How this copy got onto the PC.
fn kind() -> &'static str {
    use lco_update::place::{Kind, Places};
    let kind = lco_core::self_exe::path().map(|e| Kind::of(&e, Places::from_env().as_ref()));
    words::kind(kind.unwrap_or(Kind::Other))
}

/// What the worker needs.
struct Work {
    dirs: Dirs,
    version: String,
    kind: &'static str,
    from: Result<From, String>,
    stop: Arc<AtomicBool>,
}

impl Work {
    fn views(s: &Store, f: &Facts) -> Views {
        KNOWN.iter().map(|k| (k.id, View::of(s, k, f))).collect()
    }

    fn run(self, todo: &Todo) -> Done {
        let keys = self.from.as_ref().map_or(vec![], |f| f.keys.clone());
        let mut d = Done::default();
        let facts = Facts::gather(&self.version, &self.dirs.system);
        let mut s = Store::open(self.dirs, &keys);
        // only this one takes the password, and only when somebody has just asked for it
        s.ask = todo.id() == Some(CONTROLLERS) || *todo == Todo::Reset;
        let refused = |e: String| match todo.id() {
            Some(CONTROLLERS) => Trouble::Unused(e),
            _ => Trouble::Disk(e),
        };
        s.catch_up();
        match todo {
            Todo::Look { asked } => {
                // its timer runs beside Foyer, so once an hour somebody has to ask how that goes
                if let Some(k) = known(STEAMINPUT).filter(|k| s.current(k.id).is_some()) {
                    match lco_parts::timer_says() {
                        Some(Ok(())) => s.worked(k),
                        Some(Err(e)) => d.back(&mut s, k, &e, false, &facts),
                        None => {}
                    }
                }
                if !asked && s.state.looked + DAY > job::now() {
                    if d.back.is_some() {
                        d.views = Some(Self::views(&s, &facts));
                    }
                    return d;
                }
                let r = (self.from.map_err(Trouble::Broken))
                    .and_then(|f| job::look(&mut s, &Net::default(), &f));
                match r {
                    // nothing is published there yet: that is no fault
                    Ok(()) | Err(Trouble::Nothing) => {}
                    Err(e) => {
                        tracing::warn!("parts: the look failed: {e:?}");
                        d.wrong = Some(e);
                    }
                }
                let v = Self::views(&s, &facts);
                for (id, v) in &v {
                    if let Some(r) = v.newer()
                        && s.tell(id, &r.version)
                    {
                        d.news.push((id, r.version.clone()));
                    }
                }
                d.views = Some(v);
            }
            Todo::Bring => {
                d.brought = job::bring(&mut s, &facts, &self.stop);
                if !d.brought.is_empty() {
                    d.views = Some(Self::views(&s, &facts));
                }
            }
            Todo::Check(id) => {
                let v = Self::views(&s, &facts);
                d.say = id
                    .and_then(|id| Some((known(id)?, v.get(id)?)))
                    .map(|(k, v)| match v.report.usable() {
                        true => format!("{} works.", k.name),
                        false => format!("{}: {}.", k.name, words::state(&v.report.word)),
                    });
                d.views = Some(v);
            }
            Todo::Get { id, version } => {
                let k = known(id).expect("a part of the table");
                let r = s.release(id, version).cloned();
                let mut last: Option<Instant> = None;
                let all = |r: &lco_parts::list::Release| {
                    s.build(r, k, &facts).map_or(0, |b| b.package.size)
                };
                let size = r.as_ref().map_or(0, all);
                let mut tell = |t: Step| {
                    if t != Step::Checking && last.is_some_and(|t| t.elapsed() < TELLS) {
                        return;
                    }
                    last = Some(Instant::now());
                    let b = match t {
                        Step::Fetching(n) => Busy::Fetching(n, size),
                        Step::Checking => Busy::Checking,
                    };
                    post(move |h| h.parts_step(b));
                };
                let got = match (r, self.from) {
                    (_, Err(e)) => Err(Trouble::Broken(e)),
                    (None, _) => Err(Trouble::Gone),
                    (Some(r), Ok(f)) => {
                        // one of the user's own is set aside only for this one
                        let own = s.outside(k).is_some_and(|o| {
                            o.origin == lco_parts::outside::Origin::Own && s.current(id).is_none()
                        });
                        let net = Net::default();
                        job::get(&mut s, &net, &f, k, &r, &facts, &self.stop, &mut tell).and_then(
                            |()| match own {
                                true => s.prefer(k, true, &facts).map_err(refused),
                                false => Ok(()),
                            },
                        )
                    }
                };
                match got {
                    Ok(()) => d.say = Some(format!("{} {version} is installed.", k.name)),
                    Err(e) => d.wrong = Some(e),
                }
                d.views = Some(Self::views(&s, &facts));
            }
            Todo::Aside(id) => {
                let k = known(id).expect("a part of the table");
                match s.take_aside(k, &facts) {
                    Ok(()) => d.say = Some(format!("{} is installed.", k.name)),
                    Err(e) => d.wrong = Some(refused(e)),
                }
                d.views = Some(Self::views(&s, &facts));
            }
            Todo::Back(id) => {
                let k = known(id).expect("a part of the table");
                match s.back(k, &facts) {
                    Ok(v) => d.say = Some(format!("{} {v} is used again.", k.name)),
                    Err(e) => d.wrong = Some(refused(e)),
                }
                d.views = Some(Self::views(&s, &facts));
            }
            Todo::Prefer(id, ours) => {
                let k = known(id).expect("a part of the table");
                d.wrong = s.prefer(k, *ours, &facts).err().map(refused);
                d.views = Some(Self::views(&s, &facts));
            }
            Todo::Restart(_) => {
                match lco_parts::steam::close(&s.dirs) {
                    Ok(ran) => {
                        d.steam = ran;
                        s.catch_up();
                    }
                    Err(e) => d.wrong = Some(Trouble::Unused(e)),
                }
                d.views = Some(Self::views(&s, &facts));
            }
            Todo::Remove(id) => {
                let k = known(id).expect("a part of the table");
                // (somebody was told that Steam closes for it)
                let closed = match *id {
                    STEAM_ADDON => lco_parts::steam::close(&s.dirs),
                    _ => Ok(false),
                };
                d.steam = matches!(closed, Ok(true));
                let refused = |e: String| match *id {
                    STEAM_ADDON => Trouble::Unused(e),
                    _ => refused(e),
                };
                match closed.and_then(|_| job::remove(&mut s, k)) {
                    Ok(()) => d.say = Some(format!("{} is removed.", k.name)),
                    Err(e) => d.wrong = Some(refused(e)),
                }
                d.views = Some(Self::views(&s, &facts));
            }
            Todo::Reset => {
                d.say = Some(match s.reset(&facts).is_empty() {
                    true => "The parts that came with Foyer are in use already.".into(),
                    false => "The parts that came with Foyer are used again.".into(),
                });
                d.wrong = s.refused.take().map(Trouble::Unused);
                d.views = Some(Self::views(&s, &facts));
            }
            Todo::Worked(id) => s.worked(known(id).expect("a part of the table")),
            Todo::Failed(id, why) => {
                let k = known(id).expect("a part of the table");
                // does it start at all? then it may have failed for another reason
                let at = s.dirs.part(id).join(lco_base::parts::CURRENT);
                let at = at.join(lco_base::parts::TREE).join(k.program);
                let broken = at.exists() && lco_parts::check::starts(k, &at, None).is_err();
                d.back(&mut s, k, why, broken, &facts);
                if d.back.is_some() {
                    d.views = Some(Self::views(&s, &facts));
                }
            }
            Todo::Copy => d.copy = Some(details::text(&s, &facts, self.kind)),
        }
        d
    }
}

impl Live {
    // ---- beside the window
    /// Once a second.
    pub(super) fn parts_tick(self: &Rc<Live>) {
        let p = &self.parts;
        if p.dirs.is_none() {
            return;
        }
        let t = p.ticks.get().saturating_add(1);
        p.ticks.set(t);
        let game = !self.safe_ok();
        if game && matches!(p.busy.get(), Busy::Fetching(..)) {
            // the line and the disk are the game's: the download goes on after it
            p.held.set(true);
            p.stop.borrow().store(true, Ordering::Relaxed);
        }
        self.pictures_told();
        if t == BRING {
            p.add(Todo::Bring);
        }
        if t % HOUR == FIRST && !game && self.shared.share_config().update_look {
            p.add(Todo::Look { asked: false });
        }
        if !p.notes.borrow().is_empty() && self.quiet_moment() {
            let note = p.notes.borrow_mut().pop_front();
            if let Some(t) = note {
                self.toast(&t);
            }
        }
        self.parts_go_on();
    }

    fn parts_do(self: &Rc<Live>, t: Todo) {
        self.parts.add(t);
        self.parts_go_on();
    }

    /// Begin the next thing, when nothing runs.
    fn parts_go_on(self: &Rc<Live>) {
        let p = &self.parts;
        *p.at_work.borrow_mut() = self.parts_at_work();
        let Some(dirs) = p.dirs.clone().filter(|_| p.now.borrow().is_none()) else {
            return;
        };
        let Some(todo) = p.next(!self.safe_ok()) else {
            return;
        };
        let c = self.shared.share_config();
        let stop = Arc::new(AtomicBool::new(false));
        *p.stop.borrow_mut() = stop.clone();
        p.held.set(false);
        let work = Work {
            dirs,
            version: p.version.clone(),
            kind: p.kind,
            from: From::new(&c.component_from, &c.component_key, c.component_test_list),
            stop,
        };
        if let Some(id) = todo.id() {
            p.wrong.borrow_mut().remove(id);
        }
        *p.now.borrow_mut() = Some(todo.clone());
        let made = std::thread::Builder::new().name("lco-parts".into());
        let made = made.spawn(move || {
            let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work.run(&todo)));
            let done = done.unwrap_or_else(|_| Done {
                wrong: Some(Trouble::Broken("the updater failed".into())),
                ..Done::default()
            });
            post(move |h| h.parts_done(done));
        });
        if let Err(e) = made {
            tracing::warn!("parts: no thread: {e}");
            p.now.take();
        }
        self.parts_show();
    }

    /// The parts that Foyer has at work right now.
    fn parts_at_work(&self) -> BTreeSet<Id> {
        let mut l = BTreeSet::new();
        if self.shaders_at_work() {
            l.insert(SCSKILLER);
        }
        // (its window is asked for, so only when somebody wants to know)
        let wanted = |id| self.parts.todo.borrow().iter().any(|t| t.id() == Some(id));
        if wanted(LUDUSAVI) && self.saves_at_work() {
            l.insert(LUDUSAVI);
        }
        if (wanted(LUTRIS) || wanted(LUTRIS_BASE)) && lco_parts::check::lutris_runs() {
            l.extend([LUTRIS, LUTRIS_BASE]);
        }
        l
    }

    fn parts_step(self: &Rc<Live>, b: Busy) {
        self.parts.busy.set(b);
        self.parts_show();
    }

    fn parts_done(self: &Rc<Live>, d: Done) {
        let p = &self.parts;
        p.busy.set(Busy::No);
        let todo = p.now.take();
        if let Some(mut v) = d.views {
            self.themes_still_old(&mut v);
            *p.views.borrow_mut() = v;
            p.seen.set(Some(Instant::now()));
        }
        let look = matches!(todo, Some(Todo::Look { .. }));
        if look {
            *p.list.borrow_mut() = d.wrong.as_ref().map_or(String::new(), words::trouble);
        }
        match (&d.wrong, &todo) {
            // it goes on after the game
            (Some(Trouble::Stopped), Some(t)) if p.held.get() => {
                p.todo.borrow_mut().push_front(t.clone());
            }
            (Some(Trouble::Stopped), _) => {}
            (Some(e), Some(t)) => {
                tracing::warn!("parts: {t:?}: {e:?}");
                if let Some(id) = t.id() {
                    let say = words::trouble_of(e, self.part_there(id));
                    p.wrong.borrow_mut().insert(id, say);
                    if let Some(k) = known(id).filter(|_| !self.parts_open(id)) {
                        let say = format!("{} was not updated. Settings has the reason.", k.name);
                        p.notes.borrow_mut().push_back(say);
                    }
                } else if t == &(Todo::Look { asked: true }) && !self.on_update_page() {
                    self.toast(&words::trouble(e));
                }
            }
            (None, Some(Todo::Look { asked: true })) => {
                let none = p.views.borrow().values().all(|v| v.newer().is_none());
                if none && !self.on_update_page() {
                    self.toast("All parts are up to date.");
                }
            }
            _ => {}
        }
        if let Some(t) = d.say {
            match todo
                .as_ref()
                .and_then(Todo::id)
                .is_some_and(|id| self.parts_open(id))
            {
                // (the page "updates" shows it)
                true if self.on_update_page() => {}
                true => self.toast(&t),
                false => p.notes.borrow_mut().push_back(t),
            }
        }
        if let Some(t) = d.copy {
            self.parts_copied(&t);
        }
        let auto = self.shared.share_config().component_auto;
        // one notice for all of them: one press takes them in
        let new: Vec<_> = (d.news.into_iter())
            .filter(|(id, _)| !auto || *id == CONTROLLERS)
            .filter_map(|(id, version)| Some((known(id)?.name, version)))
            .collect();
        let say = match &new[..] {
            _ if self.on_update_page() => None,
            [] => None,
            [(name, version)] => Some(format!("{name} {version} is available")),
            l => Some(format!("{} updates are available", l.len())),
        };
        if let Some(t) = say {
            let t = format!("{t} (Settings \u{203a} Updates).");
            p.notes.borrow_mut().push_back(t);
        }
        if look && auto {
            self.parts_all();
        }
        if match todo {
            Some(Todo::Worked(_) | Todo::Check(_) | Todo::Look { .. } | Todo::Copy) => false,
            Some(Todo::Bring) => !d.brought.is_empty(),
            _ => true,
        } {
            p.good.borrow_mut().clear();
            self.parts_changed();
        }
        if d.steam {
            // its own start, as before a game: the desktop's would give it another place
            if let Err(e) = self.steam_again() {
                tracing::warn!("parts: Steam was not started again: {e}");
                self.toast("Steam could not be started again.");
            }
        }
        if d.back == Some(RECORDER) || matches!(todo, Some(Todo::Get { id: RECORDER, .. })) {
            self.share_try_again();
        }
        let other = match todo {
            Some(Todo::Get { id, .. } | Todo::Back(id) | Todo::Prefer(id, _)) => id == DOWNLOADS,
            t => {
                t == Some(Todo::Reset)
                    || d.back == Some(DOWNLOADS)
                    || d.brought.contains(&DOWNLOADS)
            }
        };
        if other && d.wrong.is_none() {
            self.downloads_other_engine();
        }
        self.parts_show();
        self.parts_go_on();
    }

    /// What the page "updates" says of the parts.
    pub(super) fn parts_told(&self) -> super::update_page_words::Parts {
        use super::update_page_words::{Job, Part};
        use lco_parts::check::Word;
        let p = &self.parts;
        let views = p.views.borrow();
        let waits: Vec<Id> = p.todo.borrow().iter().filter_map(Todo::id).collect();
        let now = p.now.borrow().as_ref().and_then(Todo::id);
        let job = (now.or(waits.first().copied())).and_then(|id| {
            Some(Job {
                name: known(id)?.name,
                busy: self.part_busy(id),
                more: waits.len() - usize::from(now.is_none()),
            })
        });
        // the page says that Foyer's restart is left: that is so of a theme, not of a program of which an old one runs
        let old = views.iter().filter_map(|(id, v)| {
            let k = known(id).filter(|k| is_theme(k))?;
            (v.report.word == Word::StillOld && v.newer().is_none()).then(|| Part {
                name: k.name,
                version: v.report.version.clone().unwrap_or_default(),
                notes: v.now.as_ref().map_or_else(String::new, |r| r.notes.clone()),
                size: 0,
            })
        });
        let list = p.list.borrow();
        let wrong = p.wrong.borrow();
        let wrong = (wrong.iter())
            .filter_map(|(id, t)| Some(format!("{}: {t}", known(id)?.name)))
            .chain((!list.is_empty()).then(|| format!("The parts could not be checked. {list}")));
        super::update_page_words::Parts {
            new: (views.iter())
                .filter_map(|(id, v)| {
                    let r = v.newer()?;
                    Some(Part {
                        name: known(id)?.name,
                        version: r.version.clone(),
                        notes: r.notes.clone(),
                        size: page::bytes(r),
                    })
                })
                .collect(),
            asks: views.get(CONTROLLERS).is_some_and(|v| v.newer().is_some()),
            looking: matches!(*p.now.borrow(), Some(Todo::Look { asked: true }))
                || p.todo.borrow().contains(&Todo::Look { asked: true }),
            job,
            wrong: wrong.collect(),
            old: old.collect(),
        }
    }

    /// "Update now": every part that is newer, also the one that asks for a password.
    pub(super) fn parts_all_asked(self: &Rc<Live>) {
        self.parts_all();
        let root = (self.parts.views.borrow().get(CONTROLLERS))
            .and_then(|v| Some(v.newer()?.version.clone()));
        self.parts_go_on();
        if let Some(version) = root {
            self.part_begin(Todo::Get {
                id: CONTROLLERS,
                version,
            });
        }
    }

    /// "Stop": what is fetched, and what waits behind it.
    pub(super) fn parts_stop(self: &Rc<Live>) {
        let p = &self.parts;
        p.todo
            .borrow_mut()
            .retain(|t| !matches!(t, Todo::Get { .. }));
        if matches!(*p.now.borrow(), Some(Todo::Get { .. })) {
            p.held.set(false);
            p.stop.borrow().store(true, Ordering::Relaxed);
        }
        self.parts_show();
    }

    /// "Check for updates": Foyer and all parts.
    pub(super) fn parts_look_asked(self: &Rc<Live>) {
        self.updates_press(super::updates_words::LOOK);
        self.parts_do(Todo::Look { asked: true });
    }

    pub(super) fn parts_auto_flag(self: &Rc<Live>, on: bool) {
        self.parts_auto(AUTO, on);
    }

    /// Every update that can be installed without a question.
    fn parts_all(self: &Rc<Live>) {
        // in the order of the table: what another one needs comes first
        let views = self.parts.views.borrow();
        let l: Vec<Todo> = (KNOWN.iter().filter(|k| k.id != CONTROLLERS))
            .filter_map(|k| {
                Some(Todo::Get {
                    id: k.id,
                    version: views.get(k.id)?.newer()?.version.clone(),
                })
            })
            .collect();
        drop(views);
        l.into_iter().for_each(|t| self.parts.add(t));
    }

    /// Another version is used, or none: what goes by that looks again.
    fn parts_changed(self: &Rc<Live>) {
        self.parts.addon.set(None);
        self.put("Frames", "available", b(presentmon::available()));
        self.friends_second();
        self.shaders_look_again();
        self.saves_look_again();
        self.spotify_look_again();
        self.lutris_look_again();
        self.pictures_look_again();
        self.put_features();
        self.channels();
    }

    /// The add-on in Steam is installed and switched on. What needs it is off until then, on every page and in every theme
    /// (docs/components.md): this is the one answer.
    pub(super) fn has_addon(&self) -> bool {
        let p = &self.parts;
        if self.trial {
            return self.part_there(STEAM_ADDON);
        }
        match p.addon.get() {
            Some((at, has)) if at.elapsed() < Duration::from_secs(3) => has,
            _ => {
                let has = lco_core::steam_start::plugin_expected();
                p.addon.set(Some((Instant::now(), has)));
                has
            }
        }
    }

    /// As far as its pages know. (Before they were looked at: no.)
    pub(super) fn part_there(&self, id: Id) -> bool {
        self.parts.views.borrow().get(id).is_some_and(View::there)
    }

    /// The row that stands where something needs the add-on. A leads to its page.
    pub(super) fn needs_addon_row(&self, label: &str, help: &str) -> Value {
        self.row(
            NEEDS_ADDON,
            "button",
            label,
            &[("text", s("Extensions")), ("help", s(help))],
        )
    }

    /// Steam is about to be started: what waited for its end is put in now.
    pub(super) fn addon_before_steam(&self) {
        if let Some(d) = self.parts.dirs.clone() {
            Store::open(d, &[]).catch_up();
            self.parts.addon.set(None);
        }
    }

    /// The next game is started with the Lutris that is in use now. Its helper is looked for at every call.
    fn lutris_look_again(&self) {
        if self.parts.dirs.is_some() {
            *self.launcher.borrow_mut() = Launcher::resolve("").map_err(|e| e.to_string());
        }
    }

    /// So is the next picture asked for.
    fn pictures_look_again(&self) {
        let front = self.front_cover.from.get();
        let all = [
            &self.heroes,
            &self.covers,
            &self.squares,
            &self.logos,
            &self.wides,
        ];
        for h in all.iter().filter_map(|h| h.get()).chain(front) {
            h.again();
        }
    }

    /// How the program of the pictures did since the last look.
    fn pictures_told(self: &Rc<Live>) {
        match crate::heroes::told() {
            Some(Ok(())) => self.parts_worked(PICTURES),
            Some(Err(e)) => self.parts_failed(PICTURES, &e),
            None => {}
        }
    }

    /// A theme that was exchanged is on the screen until Foyer starts again.
    fn themes_still_old(&self, l: &mut Views) {
        use lco_parts::check::Word;
        let real = |p: &Path| p.canonicalize().ok();
        for (id, v) in l.iter_mut() {
            let mine = [&self.look, &self.dir];
            let mine = mine
                .iter()
                .find(|d| d.file_name().is_some_and(|n| n == *id));
            let now = v.report.path.as_deref().and_then(Path::parent);
            if let (Some(mine), Some(now), Word::Ready) = (mine, now, &v.report.word)
                && known(id).is_some_and(is_theme)
                && real(mine) != real(now)
            {
                v.report.word = Word::StillOld;
            }
        }
    }

    /// The window has drawn for a while: the theme on it is good.
    pub(crate) fn theme_worked(self: &Rc<Live>) {
        let id = self.look.file_name().and_then(|n| n.to_str());
        if let Some(k) = id.and_then(known).filter(|k| is_theme(k)) {
            self.parts_worked(k.id);
        }
    }

    /// The part did its work with what is in use now.
    pub(super) fn parts_worked(self: &Rc<Live>, id: Id) {
        let p = &self.parts;
        if p.dirs.is_some() && p.good.borrow_mut().insert(id) {
            self.parts_do(Todo::Worked(id));
        }
    }

    /// It did not. A version that is new here goes back to the one before after that happened twice.
    pub(super) fn parts_failed(self: &Rc<Live>, id: Id, why: &str) {
        if self.parts.dirs.is_some() {
            self.parts_do(Todo::Failed(id, why.into()));
        }
    }

    // ---- Settings › Updates
    /// The page of this part, or of all of them, is open.
    fn parts_open(&self, id: Id) -> bool {
        self.on_update_page()
            || self.on_form(LIST)
            || self.on_form(&format!("{PAGE}{id}"))
            || self.on_part_ext() == Some(id)
    }

    /// The pages follow what happens while they are open.
    fn parts_show(self: &Rc<Live>) {
        if let Some(id) = self.on_part_ext() {
            self.parts_ext_form(id);
        } else if self.top().route == "settings"
            && !self.on_layout()
            && !self.on_launch()
            && ([LIST, super::friends::FORM, "overlay"]
                .iter()
                .any(|p| self.on_form(p))
                || part_of(self.form_now().0).is_some())
        {
            self.show_form();
        } else if self.top().route == "extensions" {
            self.ext_put();
        }
        post(|h| h.update_page_sync());
    }

    /// A page of theirs is drawn: what is known may be old.
    pub(super) fn parts_look_again(&self) {
        let old = self.parts.seen.get().is_none_or(|t| t.elapsed() > FRESH);
        if old && self.parts.dirs.is_some() {
            self.parts.add(Todo::Check(None));
            // (it begins with the next tick, or at once: the page is being drawn now)
            post(|h| h.parts_go_on());
        }
    }

    fn part_busy(&self, id: Id) -> Busy {
        self.parts.busy_with(id, !self.safe_ok())
    }

    /// What stands at the right of its name in the list.
    pub(super) fn parts_summary(&self, page: &str) -> String {
        self.parts_look_again();
        match part_of(page) {
            Some(k) => page::summary(self.parts.views.borrow().get(k.id), self.part_busy(k.id)),
            None => self.updates_summary(),
        }
    }

    /// Does this page of the settings stand in the list? What Foyer's own Lutris runs on is left out where the Lutris is
    /// another one (that of the system, or a build of the user's): nothing is missing there.
    pub(super) fn part_listed(&self, page: &str) -> bool {
        if page != LUTRIS_BASE_PAGE {
            return true;
        }
        let views = self.parts.views.borrow();
        let other = (views.get(LUTRIS)).is_some_and(|v| v.report.origin.is_some());
        let none = (views.get(LUTRIS_BASE))
            .is_some_and(|v| v.report.word == lco_parts::check::Word::Missing);
        !(other && none)
    }

    /// The rows under Foyer and its parts.
    pub(super) fn parts_list_rows(&self) -> Vec<Value> {
        let c = self.shared.share_config();
        let looks = matches!(*self.parts.now.borrow(), Some(Todo::Look { asked: true }));
        // (the page "updates" has these two)
        let page = self.update_page_there();
        let mut l = vec![self.row(
            LOOK,
            "button",
            if looks { "Checking..." } else { "Check for updates" },
            &[
                ("help", s("Looks for a new version of Foyer and of each of its parts. Nothing is installed until you say so.")),
                ("enabled", b(!looks)),
            ],
        )];
        l.push(self.row(
            AUTO,
            "toggle",
            "Install updates by themselves",
            &[
                ("flag", b(c.component_auto)),
                ("help", s(super::update_page_words::BY_ITSELF)),
            ],
        ));
        if page {
            l.clear();
        }
        l.push(self.row(
            RESET,
            "button",
            "Use the parts that came with Foyer",
            &[("help", s("For when an update did harm. A newer version than those of today is offered again."))],
        ));
        l.push(self.row(
            COPY,
            "button",
            "Copy details",
            &[("help", s("The versions of Foyer and of all parts, for a bug report. Nothing about you or your games is in it."))],
        ));
        let mut t = self.told.borrow_mut();
        t.title = if page {
            "Versions and repair"
        } else {
            "Updates"
        }
        .into();
        let foot = match page {
            true => {
                "One update takes care of all of this. Here each part has its version, its news and the way back to the version before."
            }
            false => {
                "Foyer, its parts and its themes are updated one by one. Extensions are updated on their own page."
            }
        };
        let wrong = self.parts.list.borrow();
        t.foot = match wrong.is_empty() {
            true => foot.into(),
            false => format!("{wrong}\n\n{foot}"),
        };
        l
    }

    /// The rows of the page of a part, and what stands beside them.
    fn part_rows(&self, k: &Known) -> Vec<Value> {
        self.parts_look_again();
        let views = self.parts.views.borrow();
        let Some(v) = views.get(k.id) else {
            self.told.borrow_mut().foot = k.summary.into();
            return vec![self.row(
                "part:now",
                "button",
                "Looking at it...",
                &[("enabled", b(false))],
            )];
        };
        {
            let mut t = self.told.borrow_mut();
            for (label, value, bad) in page::facts(v) {
                match bad {
                    true => t.bad(label, &value),
                    false => t.fact(label, &value),
                }
            }
            t.foot = page::foot(
                k,
                v,
                self.parts.wrong.borrow().get(k.id).map(String::as_str),
            );
        }
        page::rows(k, v, self.part_busy(k.id))
            .iter()
            .map(|r| {
                let id = format!("{ROW}{}", r.act.word());
                let on = r.act != Do::Nothing;
                let more = [
                    ("help", s(&r.help)),
                    ("text", s(&r.text)),
                    ("enabled", b(on)),
                ];
                self.row(&id, "button", &r.label, &more)
            })
            .collect()
    }

    pub(super) fn part_page(&self, page: &str) -> Vec<Value> {
        part_of(page).map_or(vec![], |k| self.part_rows(k))
    }

    pub(super) fn parts_auto(self: &Rc<Live>, id: &str, on: bool) -> bool {
        if id != AUTO {
            return false;
        }
        if !self.shared.share_edit(|c| c.component_auto = on) {
            self.toast("It could not be saved.");
        } else if on {
            self.parts_all();
            self.parts_go_on();
        }
        true
    }

    /// A press of a row of theirs. False: it is none of them.
    pub(super) fn parts_press(self: &Rc<Live>, id: &str) -> bool {
        match id {
            NEEDS_ADDON => self.parts_point_to(STEAM_ADDON),
            NEEDS_SPOTIFY => self.parts_point_to(SPOTIFY),
            LOOK => self.parts_look_asked(),
            RESET => self.updates_dialog(
                ASK_RESET,
                "Use the parts that came with Foyer?",
                "The updates of its parts are set aside until there are newer ones. Your settings, clips and extensions stay as they are.",
                &["Use them", "Cancel"],
            ),
            COPY => self.parts_do(Todo::Copy),
            _ => {
                let on_ext = self.on_part_ext();
                let part = on_ext.or(part_of(self.form_now().0).map(|k| k.id));
                let (Some(id), Some(what)) = (part, id.strip_prefix(ROW)) else {
                    return false;
                };
                self.part_does(id, what);
            }
        }
        true
    }

    fn part_does(self: &Rc<Live>, id: Id, what: &str) {
        let Some(k) = known(id) else { return };
        let act = {
            let views = self.parts.views.borrow();
            let Some(v) = views.get(id) else { return };
            let rows = page::rows(k, v, self.part_busy(id));
            rows.into_iter().map(|r| r.act).find(|a| a.word() == what)
        };
        match act {
            Some(Do::Get(version)) => self.part_begin(Todo::Get { id, version }),
            Some(Do::Aside) => self.part_begin(Todo::Aside(id)),
            Some(Do::Stop) => {
                let mine = self.parts.now.borrow().as_ref().and_then(Todo::id) == Some(id);
                if mine {
                    self.parts.stop.borrow().store(true, Ordering::Relaxed);
                }
                self.parts.todo.borrow_mut().retain(|t| t.id() != Some(id));
                self.parts_show();
            }
            Some(Do::News) => {
                let r = {
                    let views = self.parts.views.borrow();
                    let v = views.get(id);
                    v.and_then(|v| v.offer.fits.clone().or(v.now.clone()))
                };
                if let Some(r) = r {
                    let title = format!("New in {} {}", k.name, r.version);
                    self.updates_dialog(TELL, &title, &r.notes, &["OK"]);
                }
            }
            Some(Do::Back) => self.part_begin(Todo::Back(id)),
            Some(Do::Own) => self.part_begin(Todo::Prefer(id, false)),
            Some(Do::Ours) => self.part_begin(Todo::Prefer(id, true)),
            Some(Do::Check) => self.parts_do(Todo::Check(Some(id))),
            Some(Do::Remove) => self.part_ask_remove(id),
            Some(Do::Restart) if is_theme(k) => self.start_anew(),
            Some(Do::Restart) => self.updates_dialog(
                ASK_STEAM,
                "Restart Steam?",
                "Steam closes, the add-on is put in, and Steam starts again. Downloads in Steam go on afterwards.",
                &["Restart", "Cancel"],
            ),
            Some(Do::Nothing) | None => {}
        }
    }

    /// Whoever changes the service of the controllers hears first what comes: a window of the desktop, which takes a keyboard.
    fn part_begin(self: &Rc<Live>, t: Todo) {
        if t.id() != Some(CONTROLLERS) {
            return self.parts_do(t);
        }
        *self.parts.rooted.borrow_mut() = Some(t);
        self.updates_dialog(
            ASK_ROOT,
            "Change the controller service?",
            "It belongs to the system, so your desktop asks for your password. You need a keyboard for that. Controllers stop for a moment while the service starts again. When it does not start, the version of now comes back by itself.",
            &["Go on", "Cancel"],
        );
    }

    fn part_ask_remove(self: &Rc<Live>, id: Id) {
        let Some(k) = known(id) else { return };
        self.parts.removing.set(Some(id));
        let mut body = format!(
            "{} then stop working. What you set, recorded and backed up stays, and you can install it again at any time.",
            k.without
        );
        if id == STEAM_ADDON && !self.trial && lco_core::steam_start::steam_running() {
            body.push_str(" Steam closes for it and starts again.");
        }
        self.ask(
            ASK_REMOVE,
            &format!("Remove {}?", k.name),
            &body,
            &["Remove", "Cancel"],
        );
    }

    pub(super) fn parts_answered(self: &Rc<Live>, id: &str, yes: bool) {
        match id {
            ASK_REMOVE => {
                let part = self.parts.removing.take();
                if let Some(id) = part.filter(|_| yes) {
                    self.parts_do(Todo::Remove(id));
                }
            }
            ASK_STEAM => {
                if yes {
                    self.parts_do(Todo::Restart(STEAM_ADDON));
                }
            }
            ASK_ROOT => {
                let t = self.parts.rooted.take();
                if let Some(t) = t.filter(|_| yes) {
                    self.parts_do(t);
                }
            }
            _ if yes => self.parts_do(Todo::Reset),
            _ => {}
        }
    }

    fn parts_copied(self: &Rc<Live>, t: &str) {
        let Some(c) = self.c.upgrade() else { return };
        i_slint_core::window::WindowInner::from_pub(c.window())
            .context()
            .platform()
            .set_clipboard_text(t, i_slint_core::platform::Clipboard::DefaultClipboard);
        self.toast("Copied. Paste it into your report.");
    }

    // ---- the page of the extensions
    /// Is the page of an official extension in front? Which one.
    pub(super) fn on_part_ext(&self) -> Option<Id> {
        let t = self.top();
        (t.route == "properties")
            .then(|| ext_params(&t.params))
            .flatten()
    }

    /// The official extensions as they stand in the list: always, also when they are not installed.
    pub(super) fn parts_ext_rows(&self) -> Vec<lco_api::mirror::ExtensionInfo> {
        self.parts_look_again();
        let views = self.parts.views.borrow();
        (KNOWN.iter().filter(|k| k.section == Section::Extension))
            .map(|k| {
                let v = views.get(k.id);
                let there = v.is_some_and(View::there);
                let summary = page::summary(v, self.part_busy(k.id));
                let error = v.filter(|v| v.there() && !v.report.usable());
                lco_api::mirror::ExtensionInfo {
                    id: format!("{EXT}{}", k.id),
                    name: k.name.into(),
                    version: v
                        .filter(|_| there)
                        .and_then(|v| v.report.version.clone())
                        .unwrap_or_default(),
                    author: "Foyer".into(),
                    summary: k.summary.into(),
                    state: if there { "running" } else { "disabled" }.into(),
                    enabled: v.is_some_and(|v| v.report.usable()),
                    has_settings: true,
                    removable: v.is_some_and(|v| there && v.goes),
                    attention: v
                        .and_then(View::newer)
                        .map_or(String::new(), |r| format!("{} is available", r.version)),
                    error: error.map_or(String::new(), |v| words::why(&v.report.word)),
                    state_text: v.map_or(String::new(), |v| words::state(&v.report.word).into()),
                    second_line: summary,
                    details: v.map_or(k.summary.into(), |v| page::foot(k, v, None)),
                    title_text: k.name.into(),
                    official: true,
                    action: "open".into(),
                    action_text: "Open".into(),
                    ..Default::default()
                }
            })
            .collect()
    }

    /// A, or X, on an official extension: its page. False: it is another one.
    pub(super) fn parts_ext_open(self: &Rc<Live>, ext: &str) -> bool {
        let Some(id) = ext_of(ext) else { return false };
        self.sound("page-in");
        self.go("properties", &format!("ext:{EXT}{id}"), "");
        true
    }

    /// Something that needs this extension points to its page.
    pub(super) fn parts_point_to(self: &Rc<Live>, id: Id) {
        self.parts_ext_open(&format!("{EXT}{id}"));
    }

    pub(super) fn parts_ext_remove(self: &Rc<Live>, ext: &str) -> bool {
        let Some(id) = ext_of(ext) else { return false };
        self.part_ask_remove(id);
        true
    }

    /// `ext:official:presentmon` is a page there is.
    pub(super) fn parts_ext_ready(params: &str) -> bool {
        ext_params(params).is_some()
    }

    pub(super) fn parts_ext_form(&self, id: Id) {
        let Some(k) = known(id) else { return };
        let l = self.part_rows(k);
        let form = self.made(
            "form",
            &[
                ("id", s(&format!("properties:ext:{EXT}{id}"))),
                ("title", s(k.name)),
                ("subtitle", s("Official extension")),
                ("page-icons", rows(vec![s("")])),
                ("pages", rows(vec![s("Extension")])),
                ("page", n(0.0)),
                ("page-ids", rows(vec![s("ext")])),
                ("rows", rows(l)),
                ("dirty", b(false)),
                ("save-label", s("")),
                ("can-save", b(false)),
            ],
        );
        self.form_current(form);
    }

    /// The pages as they are while something happens, for the test pictures: `parts new`, `parts missing`, `parts fetching` ...
    pub(crate) fn step_parts(self: &Rc<Live>, what: &str) {
        if !self.trial {
            return;
        }
        let p = &self.parts;
        *p.views.borrow_mut() = sample(what);
        p.seen.set(Some(Instant::now()));
        let get = |id| Todo::Get {
            id,
            version: "9".into(),
        };
        p.todo.borrow_mut().clear();
        *p.now.borrow_mut() = (what == "fetching").then(|| get(PRESENTMON));
        p.busy.set(match what {
            "fetching" => Busy::Fetching(2_300_000, 4_800_000),
            _ => Busy::No,
        });
        p.wrong.borrow_mut().clear();
        if what == "wrong" {
            let t = words::trouble(&Trouble::Offline);
            p.wrong.borrow_mut().insert(PRESENTMON, t);
        }
        self.channels();
        self.parts_show();
    }
}

/// The part of a page of the settings.
fn part_of(page: &str) -> Option<&'static Known> {
    known(page.strip_prefix(PAGE)?)
}

/// The part of an entry of the extensions.
fn ext_of(ext: &str) -> Option<Id> {
    let k = known(ext.strip_prefix(EXT)?)?;
    (k.section == Section::Extension).then_some(k.id)
}

/// The part of a place `ext:official:presentmon`.
pub(super) fn ext_params(params: &str) -> Option<Id> {
    ext_of(params.strip_prefix("ext:")?)
}

/// What the test pictures show.
fn sample(what: &str) -> Views {
    use lco_parts::check::{Report, Word};
    use lco_parts::outside::Origin;
    use lco_parts::store::Offer;
    let list = List::parse(include_bytes!("parts_sample.json")).expect("the sample is a list");
    let mut l = Views::new();
    for k in &KNOWN {
        let all = &list.components[k.id].releases;
        let (new, old) = (&all[0], &all[1]);
        let missing = what == "missing" && k.section == Section::Extension;
        let newer = matches!(what, "new" | "fetching" | "wrong" | "missing");
        let core = k.section == Section::Core;
        let word = match what {
            _ if missing => Word::Missing,
            "damaged" => Word::Damaged(k.program.into()),
            _ => Word::Ready,
        };
        let used = if newer { old } else { new };
        l.insert(
            k.id,
            View {
                report: Report {
                    word,
                    version: (!missing).then(|| used.version.clone()),
                    based_on: used.based_on.clone(),
                    path: None,
                    origin: (core && newer).then_some(Origin::Foyer),
                },
                offer: Offer {
                    fits: newer.then(|| new.clone()),
                    not: None,
                    ..Offer::default()
                },
                before: (what == "back").then(|| old.version.clone()),
                now: (!missing).then(|| used.clone()),
                own: false,
                ours: false,
                goes: !missing && !core,
                aside: (missing && k.id == SPOTIFY).then(|| old.version.clone()),
                failed: None,
                service: k.id == CONTROLLERS,
                packed: false,
            },
        );
    }
    l
}

#[cfg(test)]
#[path = "parts_tests.rs"]
mod tests;
