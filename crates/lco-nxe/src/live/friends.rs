//! The user's friends on Steam (Theme API 1.60, `Friends`; the card about playing together 1.63), and what Foyer says in place of Steam's own pop-ups. What is shown, in which
//! order, in which words and what a key does is `lco_core::friends`'; the words of the notices are `lco_core::friend_notes`'. Here is
//! when Steam's add-on is asked (`docs/steam-friends.md`), where the list is shown and how a message is written.
//!
//! Nothing goes to anybody that the user did not type and send. SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_api::mirror::{ChatLine, Choice, Friend, Hint};
use lco_api::services::FriendsState;
use lco_core::friend_notes::{self as words, Group, How, Notice, Own, TAKES};
use lco_core::friends::{self as core, Effect, Friends, Place as Where, Steam, Tab};
use lco_core::social::{self, From, Note};
use lco_core::steam_bridge as bridge;
use lco_core::ui_words::tr;

/// The page of the route "home".
pub(super) const PAGE: &str = "friends";
/// Its page in the settings.
pub(super) const FORM: &str = "steam-friends";
/// `GuidePages.sub` while they are shown in the guide.
const SUB: &str = "friends";
/// The menu of a friend: this and the Steam id.
pub(super) const MENU: &str = "friend:";
/// `TextEntry.owner` while a message is written: this and the Steam id.
pub(super) const CHAT: &str = "chat:";

/// The add-on's file is looked at so often while Foyer is there to show what is in it.
const BEAT: Duration = Duration::from_millis(300);
/// Whether Steam runs at all is looked at so often, and only where somebody can see the answer.
const RUNS: Duration = Duration::from_secs(5);
/// The list is given back so long after it was left: it is still on its way out.
const GONE: Duration = Duration::from_millis(900);
/// A row of friends on Home is made anew at most so often.
const ROW: Duration = Duration::from_secs(10);
/// So many stand in it.
const ROW_MOST: usize = 40;
/// Steam's word about a capture comes so soon after Foyer made one: it is the same one.
const OWN_CAPTURE: Duration = Duration::from_secs(6);

/// What the row on Home shows of a friend: the id, the name, how it is with them, what they do, and what was not read.
type Shown = (String, String, &'static str, String, u32);

#[derive(Default)]
pub(super) struct Host {
    core: RefCell<Option<Friends>>,
    timer: Timer,
    ticking: Cell<bool>,
    /// whether Steam ran at the last look, and since when it does without its add-on
    looked: Cell<Option<(Instant, bool)>>,
    since: Cell<Option<Instant>>,
    /// the page is in front of the stack of places
    entered: Cell<bool>,
    /// they are shown in the guide, and the guide came up for nothing else
    guide: Cell<bool>,
    lent: Cell<bool>,
    /// what the theme has
    last: RefCell<FriendsState>,
    gone: Timer,
    pub(super) faces: friends_art::Faces,
    /// Foyer saved a capture then
    pub(super) captured: Cell<Option<Instant>>,
    /// the row on Home as it was made last, and when
    row: RefCell<Option<Vec<Shown>>>,
    row_at: Cell<Option<Instant>>,
    /// pop-ups of Steam and what went wrong, not said yet
    told: RefCell<(Vec<Note>, Vec<String>)>,
    /// what was done, not said yet, and the joins that ended
    done: RefCell<(Vec<String>, Vec<(String, String)>)>,
    /// somebody plays along on this PC ([`Live::friends_along`])
    along: Cell<bool>,
    /// the next start of this game leads into the game of that friend: Steam is asked for it in place of Lutris
    joining: RefCell<Option<(String, String)>>,
    /// Steam was asked so: the order, and the game it starts
    joins: RefCell<Vec<(String, String)>>,
    /// the notice that stands now leads there: the action, its key, and until when
    leads: RefCell<Option<(String, String, Instant)>>,
}

fn is_page(p: &Place) -> bool {
    p.route == "home" && p.page == PAGE
}

/// What a place asks for: the tab and the chat.
fn asked(what: &str) -> (Option<Tab>, &str) {
    match what.strip_prefix(CHAT) {
        Some(id) => (None, id),
        None => (Some(Tab::named(what).unwrap_or_default()), ""),
    }
}

impl Live {
    // ---- whether there are any

    /// The folder of the add-on's files. A trial has its own or none: it never sees the user's friends.
    fn friends_dir(&self) -> Option<PathBuf> {
        match (&self.steam.own, self.trial) {
            (Some(d), _) => Some(d.clone()),
            (None, true) => None,
            (None, false) => social::dir(),
        }
    }

    /// The user wants them, this PC has Steam, and the theme has a place for them.
    pub(super) fn friends_there(&self) -> bool {
        self.shared.steam_friends()
            && self.toml.get("friends").is_some_and(|v| v.is_table())
            && self.friends_dir().is_some()
            && self.has_addon()
            // (a folder that stands in for the add-on's is that Steam, and it is there once somebody made it)
            && (self.steam.own.as_ref()).map_or_else(|| self.steam_here(), |d| d.is_dir())
    }

    /// Steam is on this PC (as a program of its own: the add-on goes into that one only).
    pub(super) fn steam_here(&self) -> bool {
        thread_local!(static HERE: OnceCell<bool> = const { OnceCell::new() });
        HERE.with(|h| {
            *h.get_or_init(|| {
                std::env::var_os("PATH")
                    .is_some_and(|p| std::env::split_paths(&p).any(|d| d.join("steam").is_file()))
            })
        })
    }

    fn friends_flag(&self, k: &str) -> bool {
        self.table("friends").get(k).and_then(|v| v.as_bool()) != Some(false)
    }

    pub(super) fn with_friends<T>(&self, f: impl FnOnce(&mut Friends) -> T) -> Option<T> {
        self.friends.core.borrow_mut().as_mut().map(f)
    }

    // ---- when Steam's add-on is asked

    /// Before the window is up: what Foyer takes over is said at once, not with the first second. (Without the folder of
    /// the files no add-on was there so far: nobody has to be told.)
    pub(super) fn friends_first(self: &Rc<Live>) {
        if self.friends_dir().is_some_and(|d| d.is_dir()) {
            self.friends_second();
            self.friends_beat();
        }
    }

    /// Once a second, and at once when the window came or went.
    pub(super) fn friends_second(self: &Rc<Live>) {
        self.friends_watch();
        if !self.friends.ticking.get() {
            self.friends_beat();
        }
        self.friends_row_look();
    }

    /// How it stands with Steam, and what is wanted of its add-on.
    fn friends_watch(&self) {
        if self.friends.core.borrow().is_none() {
            let Some(dir) = self.friends_dir() else {
                return;
            };
            let mut f = Friends::new(Some(&dir), From::Console).with_menus();
            f.set_columns(self.friends_columns());
            f.set_cards(crate::apitheme::api_of(&self.toml) >= (1, 63));
            *self.friends.core.borrow_mut() = Some(f);
            self.friends_sync();
        }
        let steam = self.friends_steam();
        let behind = !self.focused.get();
        let other = self.with_friends(|f| {
            f.set_behind(behind);
            f.set_steam(steam)
        }) == Some(true);
        self.friends_pace();
        if other {
            self.friends_sync();
        }
    }

    /// How it stands with Steam.
    fn friends_steam(&self) -> Steam {
        let wanted = self.has_addon() && (self.friends_there() || self.shared.steam_notices());
        let state = wanted
            .then(|| bridge::read_state(&self.steam.dir))
            .flatten();
        let now = bridge::now_ms();
        let h = &self.friends;
        let runs = if state.as_ref().is_some_and(|b| bridge::alive(b, now)) {
            h.since.set(None);
            true
        } else {
            let runs = self.friends_steam_runs();
            let since = h.since.get().or_else(|| Some(Instant::now()));
            h.since.set(since.filter(|_| runs));
            runs
        };
        let since = h.since.get().map(|t| t.elapsed()).unwrap_or_default();
        Steam::of(wanted, state.as_ref(), now, runs, since)
    }

    /// Steam runs. It is looked for only where its answer is seen.
    fn friends_steam_runs(&self) -> bool {
        let h = &self.friends;
        let seen = self.focused.get()
            && (self.with_friends(|f| f.place().is_some()) == Some(true)
                || h.row.borrow().is_some());
        if self.trial || !seen {
            return false;
        }
        match h.looked.get() {
            Some((at, runs)) if at.elapsed() < RUNS => runs,
            _ => {
                let runs = lco_core::steam_start::steam_running();
                h.looked.set(Some((Instant::now(), runs)));
                runs
            }
        }
    }

    /// Foyer says what Steam would pop up while it is in front, or while a game it started runs and an overlay is there to say it.
    fn friends_pace(&self) {
        let h = &self.friends;
        let over = !self.running.borrow().is_empty() && self.overlay_tells() && self.notices_over();
        let awake = self.focused.get() || over;
        let says = self.shared.steam_notices();
        let minds = (self.running.borrow().iter()).any(|g| g.is_running() && !g.is_app());
        let there = self.with_friends(|f| {
            f.mind(minds);
            let there = f.steam() == Steam::There;
            let takes = if there && awake && says {
                TAKES.to_vec()
            } else {
                vec![]
            };
            f.take(takes);
            // (Foyer tells of its controllers itself, and is often open on another screen than the one in use)
            f.take_pads(there && says);
            there
        });
        let on = awake && there == Some(true);
        if h.ticking.replace(on) == on {
            return;
        }
        if on {
            h.timer.start(slint::TimerMode::Repeated, BEAT, || {
                if let Some(h) = LIVE.with_borrow(std::rc::Weak::upgrade) {
                    h.friends_beat();
                }
            });
        } else {
            h.timer.stop();
        }
    }

    /// The window came to the front or left it.
    pub(super) fn friends_focus(self: &Rc<Live>) {
        self.friends.looked.set(None);
        if self.friends.core.borrow().is_some() {
            self.friends_second();
            // what is wanted from now on is known to the add-on at once
            self.friends_beat();
        }
    }

    /// [`Live::friends_look`], and what it brought is said.
    fn friends_beat(self: &Rc<Live>) {
        self.friends_look();
        let along = self.with_friends(|f| f.along()) == Some(true);
        if self.friends.along.replace(along) != along {
            self.halt_sync();
        }
        let (notes, wrong) = std::mem::take(&mut *self.friends.told.borrow_mut());
        for n in &notes {
            self.friends_note(n);
        }
        for w in &wrong {
            self.toast_as(w, "error");
        }
        let (told, joined) = std::mem::take(&mut *self.friends.done.borrow_mut());
        for w in &told {
            self.toast_as(w, "friend");
        }
        for (order, why) in &joined {
            self.friends_joined(order, why);
        }
    }

    /// Looks at the add-on's file, and says what is wanted of it.
    fn friends_look(&self) {
        let Some(t) = self.with_friends(|f| f.tick(Instant::now())) else {
            return;
        };
        {
            let mut told = self.friends.told.borrow_mut();
            told.0.extend(t.notes);
            told.1.extend(t.wrong);
            let mut done = self.friends.done.borrow_mut();
            done.0.extend(t.told);
            done.1.extend(t.joined);
        }
        if t.changed {
            self.faces_ahead();
        }
        if t.changed || self.friends.faces.came.replace(false) {
            self.friends_sync();
        }
    }

    /// The console ends: Steam shows its own pop-ups again.
    pub(crate) fn friends_stop(&self) {
        self.friends.timer.stop();
        self.with_friends(|f| f.stop());
    }

    // ---- what Steam would have popped up

    fn friends_note(self: &Rc<Live>, n: &Note) {
        let h = &self.friends;
        let own = Own {
            capture: h.captured.get().is_some_and(|t| t.elapsed() < OWN_CAPTURE),
        };
        let wanted = |g: Group| self.shared.steam_says(g);
        let game = |app: u32| self.key_of_steam(app).map(|k| self.name_of(&k));
        let Some(mut n) = words::notice(n, own, &wanted, &game) else {
            tracing::debug!(
                "friends: a pop-up of Steam ({}) is in its list only",
                n.kind
            );
            return;
        };
        // no names and no words: the log may be shown to somebody
        tracing::info!("friends: Foyer says a pop-up of Steam ({})", n.told.kind);
        if !self.friends_there() {
            n.told.action.clear();
            n.told.key.clear();
        }
        self.friends_say_with(n);
    }

    pub(super) fn friends_say(self: &Rc<Live>, n: &Notice, file: Option<PathBuf>) {
        let mut t = n.told.clone();
        t.picture = file;
        if self.notices_on() {
            let how = match n.how {
                How::Kept => notices::Comes::News,
                How::Passing => notices::Comes::Passing,
            };
            self.notice_came(t, how);
            return;
        }
        // NXE: one line, and it is in no list
        t.head.clear();
        t.text.clone_from(&n.line);
        self.notice_queue(t);
    }

    /// The notice that stands in the console now leads there: the guide button opens it while it stands.
    pub(super) fn notice_leads(&self, action: &str, key: &str) {
        let until = Instant::now() + Duration::from_millis(self.ms("toast_ms", 5000));
        *self.friends.leads.borrow_mut() =
            (!action.is_empty()).then(|| (action.into(), key.into(), until));
    }

    /// The guide was asked for while a message, or something else about a friend, stands there: it opens on that. False: none does.
    pub(super) fn notice_followed(self: &Rc<Live>) -> bool {
        let leads = self.friends.leads.borrow_mut().take();
        let Some((action, key, _)) = leads.filter(|l| l.2 > Instant::now()) else {
            return false;
        };
        self.friends_invoke(&action, &key)
    }

    /// The game of the library that Steam knows by this number.
    pub(super) fn key_of_steam(&self, app: u32) -> Option<String> {
        let id = app.to_string();
        let l = self.rows.borrow();
        l.iter()
            .find(|r| app > 0 && r.appid == id && (r.runner == "steam" || r.service == "steam"))
            .map(|r| r.key.clone())
    }

    // ---- where they are shown

    /// "" (the friends), "messages", "requests" or "chat:<Steam id>": on the page, or in the guide when that is up or the theme has no
    /// page for them.
    pub(super) fn friends_open(self: &Rc<Live>, what: &str) {
        if !self.friends_there() {
            self.refuse("Your friends on Steam are not shown here.");
            return;
        }
        let up = self.friends_guide_up();
        if self.friends_flag("guide") && (up || !self.friends_flag("page")) {
            if up {
                self.accept();
                // what lies over the guide (a menu) goes
                while self
                    .layers
                    .borrow()
                    .last()
                    .is_some_and(|l| l.0 != "main-menu")
                {
                    self.close_layer();
                }
            } else {
                self.open_layer("main-menu", "");
            }
            self.order_close();
            let h = &self.friends;
            if !h.guide.replace(true) {
                h.lent.set(!up);
            }
            self.friends_show(Where::Guide, what);
            self.put("GuidePages", "heading", s(&tr("Friends")));
            self.put("GuidePages", "sub", s(SUB));
            self.poll();
        } else if is_page(&self.top()) {
            self.accept();
            self.close_layers();
            self.friends_show(Where::Page, what);
        } else {
            self.accept();
            self.go("home", what, PAGE);
        }
    }

    fn friends_guide_up(&self) -> bool {
        self.layers.borrow().iter().any(|l| l.0 == "main-menu")
    }

    fn friends_show(&self, place: Where, what: &str) {
        let h = &self.friends;
        h.gone.stop();
        h.looked.set(None);
        let (tab, chat) = asked(what);
        self.with_friends(|f| f.show(place, tab, chat));
        self.friends_watch();
        self.friends_look();
        self.friends_sync();
    }

    fn friends_hide(&self) {
        self.with_friends(|f| f.hide());
        self.friends_sync();
        self.friends.gone.start(TimerMode::SingleShot, GONE, || {
            if let Some(h) = LIVE.with_borrow(std::rc::Weak::upgrade) {
                h.friends_left();
            }
        });
    }

    /// They are gone from the screen: the list and its pictures are given back.
    fn friends_left(&self) {
        if self.with_friends(|f| f.place().is_some()) == Some(true) {
            return;
        }
        self.faces_drop();
        let mut l = self.friends.last.borrow().clone();
        l.items.clear();
        l.lines.clear();
        l.cursor = -1;
        l.chat = Friend::default();
        l.me.picture = Image::default();
        l.me.has_picture = false;
        self.friends_put(l);
    }

    /// The places changed.
    pub(super) fn friends_gate(&self) {
        let top = self.top();
        let front = is_page(&top);
        if self.friends.entered.replace(front) == front {
            return;
        }
        if front {
            self.friends_show(Where::Page, &top.params);
        } else if self.with_friends(|f| f.place() == Some(Where::Page)) == Some(true) {
            self.friends_hide();
        }
    }

    /// The layers changed: they do not outlive the guide they are shown in.
    pub(super) fn friends_layer_gate(&self) {
        if self.friends.guide.get() && !self.friends_guide_up() {
            self.friends_guide_close();
        }
    }

    fn friends_guide_close(&self) {
        let h = &self.friends;
        if !h.guide.replace(false) {
            return;
        }
        h.lent.set(false);
        self.put("GuidePages", "sub", s(""));
        if is_page(&self.top()) {
            // the page is still under the guide
            self.friends_show(Where::Page, "");
        } else {
            self.friends_hide();
        }
    }

    // ---- what the theme has of it

    fn friend_of(&self, r: &core::Row) -> Friend {
        let picture = self.face_of(&r.face);
        Friend {
            id: r.id.clone(),
            name: r.name.clone(),
            state: r.state.into(),
            line: r.line.clone(),
            detail: r.detail.clone(),
            has_picture: picture.is_some(),
            picture: picture.unwrap_or_default(),
            initial: lco_core::guide::initial(&r.name),
            figure_id: if r.id.is_empty() {
                String::new()
            } else {
                words::figure_of(&r.id)
            },
            unread: r.unread as i32,
            typing: r.typing,
            joins: r.joins,
            invites: r.invites,
            favourite: r.favourite,
            when_text: r.when.clone(),
            section: r.section.into(),
            heading: r.heading.clone(),
            asked: r.asked.clone(),
        }
    }

    /// Everything about them is given to the theme; what is as it was costs nothing.
    pub(super) fn friends_sync(&self) {
        let Some(v) = self.with_friends(|f| f.view()) else {
            return;
        };
        let was = {
            let l = self.friends.last.borrow();
            (l.available, l.online, l.unread, l.requests)
        };
        let shown = !v.place.is_empty();
        if shown {
            let faces = [&v.me, &v.chat]
                .into_iter()
                .chain(&v.rows)
                .map(|r| r.face.as_str());
            self.faces_want(faces, v.cursor.max(0) as usize);
        }
        let mut l = self.friends.last.borrow().clone();
        l.available = self.friends_there();
        l.place = v.place.into();
        l.state = v.state.into();
        l.state_text = v.state_text.clone();
        l.state_action = v.state_action.clone();
        l.online = v.online as i32;
        l.online_text = v.online_text.clone();
        l.unread = v.unread as i32;
        l.requests = v.requests as i32;
        l.columns = self.friends_columns() as i32;
        l.write_text = tr("Write a message");
        // (what is on its way out keeps what it shows)
        if shown {
            l.me = self.friend_of(&v.me);
            l.tabs = v.tabs.iter().map(|t| t.1.clone()).collect();
            l.tab_notes = v.tabs.iter().map(|t| t.2.clone()).collect();
            l.tab_kinds = v.tabs.iter().map(|t| t.0.kind().into()).collect();
            l.tab = v.tab as i32;
            l.items = v.rows.iter().map(|r| self.friend_of(r)).collect();
            l.cursor = v.cursor;
            l.position_text = v.count_text.clone();
            l.empty_text = v.empty_text.clone();
            l.chat_open = !v.chat.id.is_empty();
            l.chat = self.friend_of(&v.chat);
            l.lines = v.lines.iter().map(line_of).collect();
            l.chat_state = v.chat_state.into();
            l.chat_empty = v.chat_empty.clone();
            l.chat_more = v.chat_more;
            l.chat_note = v.chat_note.clone();
            l.chat_scroll = v.scroll;
            l.draft = v.draft.clone();
            let pad = text(&self.get("Input", "pad-family"));
            l.hints = v.hints.iter().map(|h| hint_of(h, &pad)).collect();
            l.asking = v.card.is_some();
            // (one on its way out keeps what it shows)
            if let Some(c) = &v.card {
                l.ask_title.clone_from(&c.title);
                l.ask_text.clone_from(&c.text);
                l.ask_rows = c.ways.iter().map(way_of).collect();
                l.ask_cursor = c.cursor;
            }
        }
        let now = (l.available, l.online, l.unread, l.requests);
        self.friends_put(l);
        if now != was {
            self.main_rows();
        }
        if shown {
            self.poll();
        }
    }

    fn friends_put(&self, l: FriendsState) {
        if *self.friends.last.borrow() == l {
            return;
        }
        *self.friends.last.borrow_mut() = l.clone();
        self.spike.friends_state(l);
    }

    fn friends_columns(&self) -> usize {
        let n = self
            .table("friends")
            .get("columns")
            .and_then(|v| v.as_integer());
        n.unwrap_or(1).clamp(1, 8) as usize
    }

    /// What the guide's rows say of them: so many are there, and so many messages and requests wait. `None`: the guide has no such rows.
    pub(super) fn friends_brief(&self) -> Option<lco_core::guide::FriendsBrief> {
        if !self.friends_there() || !self.friends_flag("guide") {
            return None;
        }
        let f = self.friends.core.borrow();
        let (unread, requests) = f.as_ref().map(Friends::waiting).unwrap_or_default();
        Some(lco_core::guide::FriendsBrief {
            online: f.as_ref().and_then(Friends::online),
            waiting: unread as usize + requests,
            alone: !self.friends_flag("messages"),
        })
    }

    /// The keys under the page, or under the guide while they are shown there.
    pub(super) fn friends_prompts(&self, guide: bool) -> Option<Vec<(String, String)>> {
        let f = self.friends.core.borrow();
        let want = match guide {
            true => Where::Guide,
            false => Where::Page,
        };
        let v = f.as_ref().filter(|f| f.place() == Some(want))?.view();
        Some(v.hints.into_iter().map(|(g, w)| (g.into(), w)).collect())
    }

    // ---- the row on Home

    /// The friends of a row `friends` of a channel: who is there first.
    fn friends_row(&self) -> Vec<Shown> {
        let f = self.friends.core.borrow();
        let l = f.as_ref().map(Friends::people).unwrap_or_default();
        l.into_iter()
            .take(ROW_MOST)
            .map(|r| (r.id, r.name, r.state, r.line, r.unread))
            .collect()
    }

    /// The items of such a row; what is said when there is nobody.
    pub(super) fn friends_items(&self) -> Vec<Value> {
        let row = if self.friends_there() {
            self.friends_row()
        } else {
            return vec![];
        };
        let h = &self.friends;
        *h.row.borrow_mut() = Some(row.clone());
        h.row_at.set(Some(Instant::now()));
        if row.is_empty() {
            let v = self.with_friends(|f| f.view()).unwrap_or_default();
            let (label, detail) = match (v.state_text.is_empty(), v.state_action.is_empty()) {
                (true, _) => (tr("Friends"), v.empty_text),
                (_, true) => (tr("Friends"), v.state_text),
                _ => (v.state_action, v.state_text),
            };
            return vec![self.panel(
                &format!("page:{PAGE}"),
                "page",
                &label,
                &[("detail", s(&detail))],
            )];
        }
        row.iter()
            .map(|(id, name, state, line, unread)| {
                self.panel(
                    &format!("{MENU}{id}"),
                    "friend",
                    name,
                    &[
                        ("detail", s(line)),
                        ("state", s(state)),
                        ("figure-id", s(&words::figure_of(id))),
                        ("count", n(f64::from(*unread))),
                        ("has-count", b(*unread > 0)),
                    ],
                )
            })
            .collect()
    }

    /// A channel shows them, and they are others now: it is made anew, not too often.
    fn friends_row_look(&self) {
        let h = &self.friends;
        let Some(was) = h.row.borrow().clone() else {
            return;
        };
        let now = self.friends_row();
        let waited = h.row_at.get().is_none_or(|t| t.elapsed() >= ROW);
        // (the first ones do not wait, nor do the last ones)
        if now != was && (waited || was.is_empty() != now.is_empty()) {
            self.channels();
        }
    }

    // ---- the keys

    /// `Friends.key(...)`.
    pub(super) fn friends_key(self: &Rc<Live>, key: &str) {
        let e = self.with_friends(|f| f.key(key));
        self.friends_did(e.unwrap_or(Effect::None));
    }

    /// `GuidePages.key(...)`: they are a page of the guide, whose keys a theme hands over without a look at which one it is.
    pub(super) fn guide_page_key(self: &Rc<Live>, key: &str) {
        match self.friends.guide.get() {
            true => self.friends_key(key),
            false => self.order_key(key),
        }
    }

    /// `Friends.select(i)`: the pointer.
    pub(super) fn friends_select(self: &Rc<Live>, i: i32) {
        let e = self.with_friends(|f| f.select(i));
        self.friends_did(e.unwrap_or(Effect::None));
    }

    /// `Friends.set-tab(i)`.
    pub(super) fn friends_tab(self: &Rc<Live>, i: i32) {
        let e = self.with_friends(|f| f.to_tab(i));
        self.friends_did(e.unwrap_or(Effect::None));
    }

    /// `Friends.act(what)`.
    pub(super) fn friends_act(self: &Rc<Live>, what: &str) {
        match what {
            "open" => self.friends_key("activate"),
            "back" => self.friends_key("back"),
            "refresh" => self.friends_beat(),
            _ => {
                let Some(i) = what.strip_prefix("way:").and_then(|i| i.parse().ok()) else {
                    return;
                };
                let e = self.with_friends(|f| f.choose_way(i));
                self.friends_did(e.unwrap_or(Effect::None));
            }
        }
    }

    /// `Friends.chat-room(steps)`.
    pub(super) fn friends_room(&self, steps: i32) {
        if self.with_friends(|f| f.set_room(steps)) == Some(true) {
            self.friends_sync();
        }
    }

    fn friends_did(self: &Rc<Live>, e: Effect) {
        match e {
            Effect::None => return,
            Effect::Moved | Effect::Turned => self.sound("list-click"),
            Effect::Opened | Effect::Ordered => self.accept(),
            Effect::Back => self.sound("back"),
            Effect::Leave => return self.friends_leave(),
            Effect::Refused(why) => return self.refuse(&why),
            Effect::Write { who, name, text } => return self.friends_write(&who, &name, &text),
            Effect::Join(to) => return self.friends_join(&to),
            Effect::Menu(id) => {
                return self.open_layer("context-menu", &format!("{MENU}{id}"));
            }
            Effect::StartSteam => return self.friends_start_steam(),
            // its page says how it is and what can be done
            Effect::Setup => return self.parts_point_to(lco_parts::parts::STEAM_ADDON),
            Effect::Settings => {
                self.accept();
                self.close_layers();
                return self.go("settings", FORM, "");
            }
        }
        self.friends_beat();
        self.friends_sync();
    }

    /// B on the list.
    fn friends_leave(self: &Rc<Live>) {
        if !self.friends.guide.get() {
            self.back_pressed();
        } else if self.friends.lent.get() {
            // the guide came up for them only
            self.sound("close");
            self.close_layers();
        } else {
            self.sound("back");
            self.friends_guide_close();
            self.poll();
        }
    }

    fn friends_start_steam(self: &Rc<Live>) {
        if let Err(e) = self.steam_again() {
            tracing::warn!("friends: Steam was not started: {e}");
            self.refuse("Steam could not be started.");
            return;
        }
        self.accept();
        self.friends.looked.set(Some((Instant::now(), true)));
        self.friends_second();
    }

    // ---- into the game of a friend

    /// The overlay asks for it: the user chose this friend over a game.
    pub(super) fn friends_join_who(self: &Rc<Live>, who: &str) {
        let e = self.with_friends(|f| f.join(who));
        self.friends_did(e.unwrap_or(Effect::None));
    }

    /// Into the game of a friend. One of the library is started like any other, with its page and the way to call it off, only that Steam is
    /// asked for it and not Lutris, because Steam alone knows where the friend plays. One that runs already is joined in it. What is in no
    /// library, or runs on the friend's PC, is Steam's alone.
    fn friends_join(self: &Rc<Live>, to: &core::Into) {
        let key = (self.key_of_steam(to.app))
            .filter(|k| !to.stream && self.steam_game_of(k).through_steam);
        let runs = |k: &String| self.running_keys().contains(k);
        if let Some(k) = key.as_ref().filter(|k| !runs(k)) {
            if self.launching.borrow().is_some() {
                return self.refuse("Another game is starting.");
            }
            return self.launch_to(k, Some(&to.who));
        }
        if self
            .with_friends(|f| f.join_now(&to.who))
            .flatten()
            .is_none()
        {
            return self.refuse("You could not join. Steam does not answer.");
        }
        self.accept();
        self.friends_beat();
        self.friends_sync();
        if let Some(k) = &key {
            return self.return_to_game(Some(k));
        }
        let says = match (to.stream, to.game.as_str()) {
            (true, _) => format!("{} {}.", tr("Steam connects you with"), to.name),
            (false, "") => format!("{} {}.", tr("Steam takes you to"), to.name),
            (false, g) => format!("{} {}: {g}.", tr("Steam takes you to"), to.name),
        };
        self.toast_as(&says, "friend");
    }

    /// Somebody plays along on this PC over the internet: what stands still here stands still for them.
    pub(super) fn friends_along(&self) -> bool {
        self.friends.along.get()
    }

    /// The next start of this game leads into the game of `who`; `None`: it is a start like any other.
    pub(super) fn friends_start_joins(&self, key: &str, who: Option<&str>) {
        *self.friends.joining.borrow_mut() = who.map(|w| (key.into(), w.into()));
    }

    /// This start leads into the game of a friend: Steam is asked for that now. `None`: it does not.
    pub(super) fn friends_start_join(&self, key: &str) -> Option<Result<(), String>> {
        let (_, who) = self.friends.joining.borrow_mut().take_if(|j| j.0 == key)?;
        let order = self.with_friends(|f| f.join_now(&who)).flatten();
        // (it goes out now, not with the next look)
        self.friends_look();
        Some(match order {
            Some(o) => {
                self.friends.joins.borrow_mut().push((o, key.into()));
                Ok(())
            }
            None => Err(tr("Steam does not answer.")),
        })
    }

    /// Steam did what it was asked, or said why not.
    fn friends_joined(self: &Rc<Live>, order: &str, why: &str) {
        let start = {
            let mut l = self.friends.joins.borrow_mut();
            l.iter().position(|j| j.0 == order).map(|i| l.remove(i).1)
        };
        match start {
            Some(key) if why.is_empty() => self.start_ended(&key, Some(0), false),
            Some(key) => self.start_fails(&key, why, false),
            None if why.is_empty() => {}
            None => self.toast_as(why, "error"),
        }
    }

    // ---- a message

    fn friends_write(self: &Rc<Live>, who: &str, name: &str, text: &str) {
        let v: Vec<char> = text.chars().collect();
        self.put(
            "TextEntry",
            "title",
            s(&format!("{} {name}", tr("Message to"))),
        );
        self.put(
            "TextEntry",
            "hint",
            s(&tr("It is sent when you choose Send.")),
        );
        self.type_in(
            "osk",
            Entry {
                owner: format!("{CHAT}{who}"),
                cursor: v.len(),
                shift: v.is_empty(),
                value: v,
                page: "alpha",
            },
        );
    }

    /// A message is being written.
    pub(super) fn writes_message(&self) -> bool {
        let e = self.entry.borrow();
        e.as_ref().is_some_and(|e| e.owner.starts_with(CHAT))
    }

    /// A letter came or went: the friend sees that the user types, and what is typed is kept.
    pub(super) fn friends_typing(&self) {
        let e = self.entry.borrow();
        let Some((who, e)) = e
            .as_ref()
            .and_then(|e| Some((e.owner.strip_prefix(CHAT)?, e)))
        else {
            return;
        };
        let text: String = e.value.iter().collect();
        self.with_friends(|f| f.typing(who, &text));
    }

    /// The user sends what they wrote.
    pub(super) fn friends_typed(self: &Rc<Live>, who: &str, text: &str) {
        let sent = self.with_friends(|f| {
            if text.trim().is_empty() {
                f.typing(who, "");
                return None;
            }
            Some(f.send(who, text))
        });
        match sent.flatten() {
            Some(false) => {
                self.with_friends(|f| f.typing(who, text));
                self.refuse("Your message was not sent: Steam does not answer.");
            }
            Some(true) => self.sound("accept-layer"),
            None => self.sound("close"),
        }
        self.close_layer();
        self.friends_beat();
        self.friends_sync();
    }

    // ---- the menu of a friend, and what leads here

    pub(super) fn friends_menu(&self, id: &str) -> bool {
        let Some((l, name)) = self.with_friends(|f| (f.menu(id), f.name_of(id))) else {
            return false;
        };
        if l.is_empty() {
            return false;
        }
        let icon = |id: &str| match id {
            "friend.chat" => "edit",
            "friend.join" => "play",
            "friend.invite" => "user-plus",
            "friend.stream" => "stream",
            "friend.unstream" => "close",
            "friend.steam" => "open",
            _ => "user",
        };
        let l = l
            .iter()
            .map(|(id, label, on)| {
                // how the user is seen themselves stands apart from what is about the friend
                let group = if id.starts_with("friend.status.") {
                    "status"
                } else {
                    ""
                };
                let row = self.act(id, label, icon(id));
                with(&row, &[("checked", b(*on)), ("group", s(group))])
            })
            .collect();
        self.put("Actions", "menu", rows(l));
        self.put("Actions", "menu-title", s(&name));
        self.put("Actions", "menu-target-kind", s("friend"));
        self.put("Actions", "menu-target-id", s(id));
        self.put("Actions", "menu-depth", n(1.0));
        self.menu_subtitle();
        true
    }

    /// False: `id` is nothing about friends.
    pub(super) fn friends_invoke(self: &Rc<Live>, id: &str, target: &str) -> bool {
        match id {
            lco_core::guide::FRIENDS => self.friends_open(""),
            // (with nobody's message to read, but somebody who wants to be a friend: that)
            lco_core::guide::MESSAGES => {
                let only_asks = self
                    .with_friends(|f| f.waiting())
                    .is_some_and(|w| w.0 == 0 && w.1 > 0);
                self.friends_open(if only_asks { "requests" } else { "messages" });
            }
            words::REQUESTS => self.friends_open("requests"),
            words::CHAT => self.friends_open(&format!("{CHAT}{target}")),
            _ => {
                let Some(what) = id.strip_prefix("friend.") else {
                    return false;
                };
                self.close_layer();
                let e = self.with_friends(|f| match what {
                    "chat" => f.talk_to(target),
                    "join" => f.join(target),
                    "steam" => f.in_steam(target),
                    "invite" | "stream" | "unstream" => f.go(what, target),
                    _ => match what.strip_prefix("status.") {
                        Some(w) => f.be(w),
                        None => Effect::None,
                    },
                });
                self.friends_did(e.unwrap_or(Effect::None));
            }
        }
        true
    }

    // ---- the settings

    /// The page "Steam friends".
    pub(super) fn friends_page(&self) -> Vec<Value> {
        let has = self.has_addon();
        let says = self.shared.steam_notices();
        let v = self.with_friends(|f| f.view()).unwrap_or_default();
        {
            let mut t = self.told.borrow_mut();
            t.title = "Steam".into();
            match v.state {
                "ready" => {
                    t.fact("Friends", &v.online_text);
                    t.fact("You", &v.me.line);
                }
                _ if !has => t.fact("Friends", "Off"),
                _ => t.fact("Friends", v.state_text.trim_end_matches(['.'])),
            }
            t.foot = "Foyer reads your friends from the Steam on this PC and sends only what you write. Nothing goes anywhere else.".into();
        }
        let toggle = |id: &str, label: &str, on: bool, can: bool, help: &str| {
            let (on, can) = (on && has, can && has);
            self.row(
                id,
                "toggle",
                label,
                &[("flag", b(on)), ("enabled", b(can)), ("help", s(help))],
            )
        };
        let mut l = vec![];
        if !has {
            l.push(self.needs_addon_row(
                "Needs the Steam add-on",
                "Friends, messages and Steam's notifications come from an official extension that is not installed. What you set here is kept.",
            ));
        }
        l.push(toggle(
            "steam-friends",
            "Friends and messages",
            self.shared.steam_friends(),
            true,
            "Your Steam friends are in Foyer: who is there, what they play, and your messages with them.",
        ));
        if v.state == "ready" {
            let is = self.with_friends(|f| f.social().me.is.clone());
            let at = STATUS.iter().position(|w| Some(w.0) == is.as_deref());
            let c: Vec<(String, String)> = STATUS
                .iter()
                .map(|(i, t)| ((*i).to_string(), tr(t)))
                .collect();
            l.push(self.row(
                "steam-status",
                "choice",
                "How friends see you",
                &[
                    ("choices", self.choices(&c)),
                    ("selected", n(at.unwrap_or(0) as f64)),
                    ("text", s(&c[at.unwrap_or(0)].1)),
                    (
                        "help",
                        s("The same as in Steam's own Friends & Chat. It is changed there, too."),
                    ),
                ],
            ));
        }
        l.push(toggle(
            "steam-notices",
            "Steam's notifications in Foyer",
            says,
            true,
            "While Foyer is in front, or a game you started here runs, Foyer shows what Steam would pop up, in its own look. \
             On the desktop Steam shows its own, but not when a controller comes or goes. All of them stay in Steam's list.",
        ));
        for g in Group::ALL {
            let (label, help) = said_of(g);
            let id = format!("{SAYS}{}", g.name());
            l.push(toggle(
                &id,
                label,
                says && self.shared.steam_says(g),
                says,
                help,
            ));
        }
        l.push(self.row(
            "steam-try",
            "button",
            "Show a test",
            &[
                ("enabled", b(says && v.state == "ready")),
                (
                    "help",
                    s("Steam makes a notification as if a friend wrote to you, and Foyer shows it. Nobody gets a message."),
                ),
            ],
        ));
        l
    }

    /// One of its switches. False: `id` is none.
    pub(super) fn friends_setting(self: &Rc<Live>, id: &str, on: bool) -> bool {
        let saved = match id {
            "steam-friends" => self.shared.set_steam_friends(on),
            "steam-notices" => self.shared.set_steam_notices(on),
            _ => {
                let Some(g) = id
                    .strip_prefix(SAYS)
                    .and_then(|n| Group::ALL.into_iter().find(|g| g.name() == n))
                else {
                    return false;
                };
                self.shared.set_steam_says(g, on)
            }
        };
        if !saved {
            self.toast("It could not be saved.");
        }
        self.friends_second();
        self.friends_sync();
        if id == "steam-friends" {
            self.channels();
            self.main_rows();
        }
        true
    }

    /// "How friends see you". False: `id` is not that.
    pub(super) fn friends_choose(self: &Rc<Live>, id: &str, i: usize) -> bool {
        if id != "steam-status" {
            return false;
        }
        if let Some((w, _)) = STATUS.get(i) {
            self.with_friends(|f| f.be(w));
            self.friends_beat();
        }
        true
    }

    /// "Show a test". False: `id` is not that.
    pub(super) fn friends_press(self: &Rc<Live>, id: &str) -> bool {
        if id != "steam-try" {
            return false;
        }
        self.accept();
        self.with_friends(|f| f.try_out("message"));
        self.friends_beat();
        true
    }
}

/// How the user is seen, in Steam's words and in Foyer's.
const STATUS: [(&str, &str); 3] = [
    ("online", "Online"),
    ("away", "Away"),
    ("invisible", "Invisible"),
];
/// The switch of a group of notices: this and its name.
const SAYS: &str = "steam-says-";

fn said_of(g: Group) -> (&'static str, &'static str) {
    match g {
        Group::Messages => (
            "Messages and invitations",
            "Somebody writes to you, calls you, invites you to a game or wants to be your friend.",
        ),
        Group::People => (
            "Friends who start to play",
            "Which of them you hear of is set in Steam, under Friends & Chat.",
        ),
        Group::Awards => ("Achievements", "What you unlock in a Steam game."),
        Group::Downloads => ("Downloads", "A game or an update is ready."),
        Group::Rest => (
            "Everything else",
            "Gifts, trades, cloud saves that differ, your Steam family, and what Steam itself has to say.",
        ),
    }
}

fn line_of(l: &core::Said) -> ChatLine {
    ChatLine {
        id: l.id.clone(),
        mine: l.mine,
        text: l.text.clone(),
        clock: l.clock.clone(),
        when_text: l.when.clone(),
        first: l.first,
        state: l.state.into(),
    }
}

/// A way of the card.
fn way_of(w: &core::Way) -> Choice {
    Choice {
        detail: w.detail.clone(),
        icon: w.icon().into(),
        ..Choice::new(w.id, &w.label)
    }
}

fn hint_of(h: &(&'static str, String), pad: &str) -> Hint {
    Hint {
        glyph: h.0.into(),
        label: h.1.clone(),
        enabled: true,
        face: lco_core::ui_words::hint_face(pad, h.0).into(),
    }
}

#[cfg(test)]
#[path = "friends_tests.rs"]
mod tests;
