//! Steam's friends as a page of Foyer (Theme API 1.60, `Friends`; the card: 1.63): the list, the conversations, the requests, one open
//! chat, and which key does what. The console and the overlay over a game use the same [`Friends`]; each asks the add-on
//! for itself ([`crate::social`]). What a stopped pop-up says is in [`crate::friend_notes`].
//!
//! Nothing here writes to anybody: [`Friends::send`] is called with what the user typed and sent, and the other orders are
//! keys they pressed. No toolkit in here. SPDX-License-Identifier: GPL-3.0-only

use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::captures;
use crate::notices;
use crate::social::{Done, From, Line, Note, Outbox, Person, Reader, Social, Wants};
use crate::steam_bridge::{self, BridgeState, now_ms};
use crate::ui_words::tr;

#[path = "friends_play.rs"]
mod play;
pub use play::{Card, Into, Way};

/// A message is at most so long.
pub const MOST: usize = 1000;
/// Two messages this far apart have the time between them, in seconds.
const PAUSE_S: i64 = 15 * 60;
/// A pop-up older than this is not shown any more, in ms.
const STALE_MS: u64 = 10_000;
/// What the user sent right before Foyer ends is waited for so long.
const LAST_ORDER: Duration = Duration::from_millis(1200);
/// Steam started this short ago: its add-on may still come.
pub const START_WAIT: Duration = Duration::from_secs(60);
/// The add-on hears that the user types at most so often, in ms.
const TYPING_MS: u64 = 2000;

/// How it stands with Steam.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Steam {
    /// The user does not want any of this.
    Off,
    /// It does not run.
    #[default]
    Closed,
    /// It runs, and its add-on has not said anything yet.
    Starting,
    /// It runs without the add-on.
    Without,
    /// The add-on is from before it knew friends.
    Old,
    /// All is there.
    There,
}

impl Steam {
    /// From what is known: the user wants it, what the add-on wrote last, whether Steam runs and for how long that is known.
    pub fn of(
        wanted: bool,
        bridge: Option<&BridgeState>,
        now_ms: u64,
        runs: bool,
        since: Duration,
    ) -> Steam {
        if !wanted {
            return Steam::Off;
        }
        match bridge.filter(|b| steam_bridge::alive(b, now_ms)) {
            Some(b) if b.social.is_some() => Steam::There,
            Some(_) => Steam::Old,
            None if !runs => Steam::Closed,
            None if since < START_WAIT => Steam::Starting,
            None => Steam::Without,
        }
    }
}

/// Where the friends are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// On a page of the console.
    Page,
    /// In the guide.
    Guide,
}

/// A part of the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    /// Everybody.
    #[default]
    People,
    /// The conversations.
    Chats,
    /// Who wants to be a friend.
    Requests,
}

/// The tabs, in order.
pub const TABS: [Tab; 3] = [Tab::People, Tab::Chats, Tab::Requests];

impl Tab {
    /// `Friends.tab-kinds`.
    pub fn kind(self) -> &'static str {
        match self {
            Tab::People => "friends",
            Tab::Chats => "messages",
            Tab::Requests => "requests",
        }
    }

    /// The one of this kind.
    pub fn named(kind: &str) -> Option<Tab> {
        TABS.into_iter().find(|t| t.kind() == kind)
    }

    /// `Friends.tabs`.
    pub fn label(self) -> String {
        tr(match self {
            Tab::People => "Friends",
            Tab::Chats => "Messages",
            Tab::Requests => "Requests",
        })
    }
}

/// One line of a list.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Row {
    /// The Steam id.
    pub id: String,
    /// What the user calls them.
    pub name: String,
    /// "playing", "online", "busy", "away", "offline".
    pub state: &'static str,
    /// What they do, or when they were here last; of a conversation what was said last.
    pub line: String,
    /// What the game says of it.
    pub detail: String,
    /// The game they play.
    pub game: String,
    /// Its number in Steam, 0 for none.
    pub app: u32,
    /// Steam's hash of the picture.
    pub face: String,
    /// So many messages from them were not read.
    pub unread: u32,
    /// They type now.
    pub typing: bool,
    /// The user can go into their game.
    pub joins: bool,
    /// They asked the user into it.
    pub invites: bool,
    /// One of the user's favourites in Steam.
    pub favourite: bool,
    /// When the last message came.
    pub when: String,
    /// The part of the list it is in: "online", "offline", "".
    pub section: &'static str,
    /// The heading of that part, on its first line only.
    pub heading: String,
    /// "Invited", "Asked to play along", "Plays along": the user asked them into the game that runs.
    pub asked: String,
}

/// One message as it is read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Said {
    /// Tells it apart.
    pub id: String,
    /// The user wrote it.
    pub mine: bool,
    /// The words.
    pub text: String,
    /// "21:04".
    pub clock: String,
    /// "Today 21:04" over the first one after a pause, else "".
    pub when: String,
    /// The first of several by the same one.
    pub first: bool,
    /// "sent", "sending", "failed".
    pub state: &'static str,
}

/// What a theme draws.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct View {
    /// Where: "page", "guide", "" = nowhere.
    pub place: &'static str,
    /// "ready", "off", "closed", "starting", "missing", "old", "loading", "offline", "signed-out", "blocked".
    pub state: &'static str,
    /// Why there is no list, "" when there is one.
    pub state_text: String,
    /// What A does about it, "" = nothing.
    pub state_action: String,
    /// The user.
    pub me: Row,
    /// So many friends are there now.
    pub online: usize,
    /// "Online: 2".
    pub online_text: String,
    /// So many messages were not read.
    pub unread: u32,
    /// So many want to be friends.
    pub requests: usize,
    /// The words of the tabs, and what stands beside each ("" = nothing).
    pub tabs: Vec<(Tab, String, String)>,
    /// The one in front.
    pub tab: usize,
    /// Its list.
    pub rows: Vec<Row>,
    /// The line the cursor is on, -1 = none.
    pub cursor: i32,
    /// "3 of 25", "" without a list.
    pub count_text: String,
    /// What stands there when the list has nothing in it.
    pub empty_text: String,
    /// The friend whose chat is open; an empty id = none.
    pub chat: Row,
    /// The messages, the oldest first.
    pub lines: Vec<Said>,
    /// "loading", "ready".
    pub chat_state: &'static str,
    /// What stands in a chat without messages.
    pub chat_empty: String,
    /// There are older messages.
    pub chat_more: bool,
    /// So many steps up from the newest one.
    pub scroll: i32,
    /// What was typed and not sent.
    pub draft: String,
    /// "Ann is typing", "Ann invites you to Portal 2", else "".
    pub chat_note: String,
    /// What the keys do: the glyph and its word.
    pub hints: Vec<(&'static str, String)>,
    /// The card about playing with a friend, over the list or the chat.
    pub card: Option<Card>,
}

/// What came of a key, for the host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    /// Nothing.
    None,
    /// The cursor moved.
    Moved,
    /// Another tab.
    Turned,
    /// Something opened.
    Opened,
    /// One step back.
    Back,
    /// B on the list: whoever shows it takes it away.
    Leave,
    /// The user did something the add-on now does.
    Ordered,
    /// It cannot be done: these words say why.
    Refused(String),
    /// The keyboard is wanted for a message.
    Write {
        /// The friend.
        who: String,
        /// Their name.
        name: String,
        /// What was typed before.
        text: String,
    },
    /// The menu of this friend is wanted.
    Menu(String),
    /// Into the game of a friend.
    Join(Into),
    /// Steam is wanted.
    StartSteam,
    /// The page of the add-on is wanted.
    Setup,
    /// The switch of all this is wanted.
    Settings,
}

/// What a look at the files found.
#[derive(Debug, Default)]
pub struct Tick {
    /// [`Friends::view`] is another one.
    pub changed: bool,
    /// The pop-ups that were stopped since the last look.
    pub notes: Vec<Note>,
    /// What came of the user's orders: words for what went wrong.
    pub wrong: Vec<String>,
    /// And for what was done, where nothing else shows it.
    pub told: Vec<String>,
    /// The joins that ended ([`Friends::join_now`]): the order, and why it was not done in words ("" = it was).
    pub joined: Vec<(String, String)>,
}

/// A message on its way.
#[derive(Debug)]
struct Sending {
    n: String,
    who: String,
    text: String,
    at: i64,
}

/// The friends of one process.
#[derive(Debug)]
pub struct Friends {
    reader: Option<Reader>,
    out: Option<Outbox>,
    steam: Steam,
    now: Social,
    place: Option<Place>,
    /// see [`Friends::set_behind`]
    behind: bool,
    /// the cards of a line of the page (in the guide it is always one)
    columns: usize,
    /// the host has a menu for a friend
    menus: bool,
    /// a game runs, in which somebody may play along
    minds: bool,
    /// the theme draws the card about playing together
    cards: bool,
    takes: Vec<&'static str>,
    pads: bool,
    tab: Tab,
    /// the friend and the line the cursor is on, for each tab
    at: [(String, usize); 3],
    chat: String,
    /// the card about playing with this friend is open, and where its cursor is
    card: Option<play::Open>,
    older: u32,
    scroll: i32,
    room: i32,
    drafts: BTreeMap<String, String>,
    sending: Vec<Sending>,
    typed: u64,
    /// notes up to this one were seen, of this start of Steam
    heard: (String, u64),
    since_ms: u64,
}

impl Friends {
    /// Of the files in `dir` ([`crate::social::dir`]); without one there are never any friends.
    pub fn new(dir: Option<&Path>, from: From) -> Friends {
        Friends {
            reader: dir.map(Reader::new),
            out: dir.map(|d| Outbox::new(d, from)),
            steam: Steam::default(),
            now: Social::default(),
            place: None,
            behind: false,
            columns: 1,
            menus: false,
            minds: false,
            cards: true,
            takes: vec![],
            pads: false,
            tab: Tab::People,
            at: Default::default(),
            chat: String::new(),
            card: None,
            older: 0,
            scroll: 0,
            room: 0,
            drafts: BTreeMap::new(),
            sending: vec![],
            typed: 0,
            heard: Default::default(),
            since_ms: now_ms(),
        }
    }

    /// The host has a menu for a friend: Start opens it.
    pub fn with_menus(mut self) -> Friends {
        self.menus = true;
        self
    }

    /// A game runs here: whether a friend plays along in it has to be known, also when nothing else is wanted of Steam.
    pub fn mind(&mut self, on: bool) {
        self.minds = on;
    }

    /// Whether the theme draws the card about playing together (Theme API 1.63): one that does not must not lose its keys to it.
    pub fn set_cards(&mut self, on: bool) {
        self.cards = on;
    }

    /// The page has so many cards beside each other.
    pub fn set_columns(&mut self, n: usize) {
        self.columns = n.max(1);
    }

    /// How it stands with Steam now. True: it is another way than before.
    pub fn set_steam(&mut self, s: Steam) -> bool {
        let s = if self.reader.is_none() && s == Steam::There {
            Steam::Without
        } else {
            s
        };
        std::mem::replace(&mut self.steam, s) != s
    }

    /// How it stands with Steam.
    pub fn steam(&self) -> Steam {
        self.steam
    }

    /// Foyer draws these kinds of Steam's pop-ups from now on.
    pub fn take(&mut self, kinds: Vec<&'static str>) {
        self.takes = kinds;
    }

    /// Whether Steam keeps quiet about a controller that came or went.
    pub fn take_pads(&mut self, on: bool) {
        self.pads = on;
    }

    /// Everything the add-on said last.
    pub fn social(&self) -> &Social {
        &self.now
    }

    // ---- where it is shown

    /// It is shown here now, on this tab (`None`: the one it was on), or with this chat open.
    pub fn show(&mut self, place: Place, tab: Option<Tab>, chat: &str) {
        self.place = Some(place);
        self.leave_chat();
        if let Some(t) = tab {
            self.tab = t;
        }
        if !chat.is_empty() {
            self.open_chat(chat);
        }
    }

    /// It is not shown any more.
    pub fn hide(&mut self) {
        self.place = None;
        self.leave_chat();
    }

    /// Where it is shown.
    pub fn place(&self) -> Option<Place> {
        self.place
    }

    fn open_chat(&mut self, id: &str) {
        self.chat = id.into();
        self.older = 0;
        self.scroll = 0;
        self.room = 0;
        self.typed = 0;
        if let Some(i) = self.rows(self.tab).iter().position(|r| r.id == id) {
            self.at[self.tab as usize] = (id.into(), i);
        }
    }

    fn leave_chat(&mut self) {
        self.card = None;
        self.chat.clear();
        self.typed = 0;
    }

    /// The friend whose chat is open, "" = none.
    pub fn chat(&self) -> &str {
        &self.chat
    }

    // ---- the files

    fn wants(&self) -> Wants {
        let there = self.steam == Steam::There;
        let shown = there && self.place.is_some();
        let seen = shown && !self.behind;
        Wants {
            takes: if there { self.takes.clone() } else { vec![] },
            pads: there && self.pads,
            minds: there && self.minds,
            watch: shown,
            chats: shown && self.tab == Tab::Chats,
            // (a chat that nobody looks at does not count as read, and what comes in it pops up)
            open: if seen {
                self.chat.clone()
            } else {
                String::new()
            },
            older: if seen { self.older } else { 0 },
            typing: if seen { self.typed } else { 0 },
        }
    }

    /// Looks at what the add-on wrote and says what is wanted of it.
    pub fn tick(&mut self, now: Instant) -> Tick {
        let mut t = Tick::default();
        let wants = self.wants();
        let (Some(reader), Some(out)) = (&mut self.reader, &mut self.out) else {
            return t;
        };
        if let Some(s) = reader.look() {
            t.notes = news(&s, &mut self.heard, self.since_ms, now_ms());
            t.changed = true;
            let was = std::mem::replace(&mut self.now, s);
            // (the open chat keeps its lines while it is behind another window)
            if self.behind && !self.now.open.iter().any(|o| o.id == self.chat) {
                let chat = was.open.into_iter().find(|o| o.id == self.chat);
                self.now.open.extend(chat);
            }
        }
        let done = out.settle(&self.now.acks, now_ms());
        out.want(wants);
        out.beat(now);
        for d in done {
            t.changed = true;
            let wrong = self.ended(&d);
            if d.order.what == "join" {
                let id = d.order.id().to_string();
                t.joined.push((id, wrong.unwrap_or_default()));
            } else if let Some(w) = wrong {
                t.wrong.push(w);
            } else {
                let told = self.done_words(d.order.what, &d.order.who);
                t.told.extend((!told.is_empty()).then_some(told));
            }
        }
        if t.changed {
            self.settle_cursors();
            self.settle_card();
        }
        t
    }

    /// When [`Friends::tick`] has to run next to keep what is wanted; `None`: nothing is.
    pub fn next(&self, now: Instant) -> Option<Instant> {
        self.out.as_ref()?.next(now)
    }

    /// The user gave an order the add-on has not answered yet.
    pub fn ordered(&self) -> bool {
        self.out.as_ref().is_some_and(|o| !o.orders().is_empty())
    }

    /// Another window is in front of the one they are in: nobody reads the open chat.
    pub fn set_behind(&mut self, behind: bool) {
        self.behind = behind;
    }

    /// Nothing is wanted of the add-on any more: Steam shows its own pop-ups again at once. What the user sent right before is still
    /// waited for, for a moment.
    pub fn stop(&mut self) {
        self.takes.clear();
        self.pads = false;
        self.hide();
        let until = Instant::now() + LAST_ORDER;
        while self.ordered() && self.steam == Steam::There && Instant::now() < until {
            self.tick(Instant::now());
            std::thread::sleep(Duration::from_millis(40));
        }
        if let Some(o) = &mut self.out {
            o.want(Wants::default());
            o.stop();
        }
    }

    fn ended(&mut self, d: &Done) -> Option<String> {
        let o = &d.order;
        let sent = self.sending.iter().position(|s| s.n == o.id());
        if let Some(i) = sent {
            let s = self.sending.remove(i);
            // what was not sent is there again when the user writes the next time
            if !d.why.is_empty() {
                self.drafts.entry(s.who).or_insert(s.text);
            }
        }
        (!d.why.is_empty()).then(|| wrong(o.what, &d.why, &self.name_of(&o.who)))
    }

    fn order(&mut self, what: &'static str, who: &str, text: &str) -> Option<String> {
        self.out.as_mut().map(|o| o.order(what, who, text))
    }

    // ---- the lists

    fn person(&self, id: &str) -> Option<&Person> {
        self.now.friends.iter().find(|p| p.id == id)
    }

    /// What the user calls this friend.
    pub fn name_of(&self, id: &str) -> String {
        let l = self.now.friends.iter().chain(&self.now.requests);
        l.into_iter()
            .find(|p| p.id == id)
            .map(|p| p.called().to_string())
            .unwrap_or_default()
    }

    /// The line of this friend, wherever it is shown.
    pub fn row_of(&self, id: &str) -> Option<Row> {
        self.person(id).map(|p| self.row(p))
    }

    fn row(&self, p: &Person) -> Row {
        let chat = self.now.chats.iter().find(|c| c.id == p.id);
        let state = state_of(p);
        Row {
            id: p.id.clone(),
            name: p.called().into(),
            state,
            line: line_of(p, state, lco_base::clock::now()),
            detail: if state == "playing" {
                p.line.trim().into()
            } else {
                String::new()
            },
            game: if state == "playing" {
                p.game.clone()
            } else {
                String::new()
            },
            app: if state == "playing" { p.app } else { 0 },
            face: p.pic.clone(),
            unread: chat.map_or(0, |c| c.unread),
            typing: chat.is_some_and(|c| c.typing),
            joins: p.join && state == "playing",
            invites: self.now.invites.iter().any(|i| i.id == p.id),
            favourite: p.fav,
            asked: self.asked_text(&p.id),
            ..Row::default()
        }
    }

    /// Everybody: who is there first, each part with its favourites first, but before them who asks the user into a game. In the first part
    /// those who play come before the others, in the second one who was here last.
    pub fn people(&self) -> Vec<Row> {
        let mut l: Vec<(&Person, Row)> =
            self.now.friends.iter().map(|p| (p, self.row(p))).collect();
        let rank = |s: &str| match s {
            "playing" => 0,
            "online" => 1,
            "busy" => 2,
            "away" => 3,
            _ => 4,
        };
        l.sort_by_cached_key(|(p, r)| {
            let off = r.state == "offline";
            (
                off,
                !r.invites,
                !p.fav,
                rank(r.state),
                Reverse(if off { p.seen } else { 0 }),
                r.name.to_lowercase(),
                p.id.clone(),
            )
        });
        let online = l.iter().filter(|(_, r)| r.state != "offline").count();
        let all = l.len();
        l.into_iter()
            .enumerate()
            .map(|(i, (_, r))| {
                let on = i < online;
                let heading = match i {
                    0 if on => counted("Online", online),
                    _ if i == online => counted("Offline", all - online),
                    _ => String::new(),
                };
                Row {
                    section: if on { "online" } else { "offline" },
                    heading,
                    ..r
                }
            })
            .collect()
    }

    fn chats(&self) -> Vec<Row> {
        let now = lco_base::clock::now();
        let mut l: Vec<_> = self
            .now
            .chats
            .iter()
            .filter(|c| c.at > 0 || c.unread > 0)
            .filter_map(|c| Some((c, self.person(&c.id)?)))
            .collect();
        l.sort_by_key(|(c, _)| (c.unread == 0, Reverse(c.at)));
        l.into_iter()
            .map(|(c, p)| {
                let said = plain(&c.said, &|a| self.game_of(a));
                let said = said.split_whitespace().collect::<Vec<_>>().join(" ");
                let line = match (c.typing, c.mine, said.is_empty()) {
                    (true, ..) => tr("Is typing"),
                    (_, _, true) => String::new(),
                    (_, true, _) => format!("{} {said}", tr("You:")),
                    _ => said,
                };
                let when = match c.at {
                    1.. => notices::when_text(c.at, now),
                    _ => String::new(),
                };
                // (what they do in their game says nothing about a message)
                Row {
                    line,
                    when,
                    detail: String::new(),
                    ..self.row(p)
                }
            })
            .collect()
    }

    fn requests(&self) -> Vec<Row> {
        self.now
            .requests
            .iter()
            .map(|p| Row {
                state: "offline",
                line: tr("Wants to be your friend"),
                ..Row {
                    id: p.id.clone(),
                    name: p.called().into(),
                    face: p.pic.clone(),
                    ..Row::default()
                }
            })
            .collect()
    }

    /// The list of a tab; none while the add-on has none.
    pub fn rows(&self, tab: Tab) -> Vec<Row> {
        if self.state() != "ready" {
            return vec![];
        }
        match tab {
            Tab::People => self.people(),
            Tab::Chats => self.chats(),
            Tab::Requests => self.requests(),
        }
    }

    fn game_of(&self, app: u32) -> Option<String> {
        let p = self.now.friends.iter().filter(|p| p.app == app);
        let i = self.now.invites.iter().filter(|i| i.app == app);
        p.map(|p| &p.game)
            .chain(i.map(|i| &i.game))
            .chain(
                self.now
                    .play
                    .iter()
                    .filter(|p| p.app == app)
                    .map(|p| &p.game),
            )
            .find(|g| !g.is_empty())
            .cloned()
    }

    /// The line the cursor is on: the one of the same friend, else the place where they were.
    fn cursor(&self, rows: &[Row]) -> Option<usize> {
        let (id, at) = &self.at[self.tab as usize];
        rows.iter()
            .position(|r| r.id == *id)
            .or_else(|| (!rows.is_empty()).then(|| (*at).min(rows.len() - 1)))
    }

    /// The lists are others: each cursor stands on its friend, or where they were.
    fn settle_cursors(&mut self) {
        for t in TABS {
            let rows = self.rows(t);
            let at = &mut self.at[t as usize];
            if let Some(i) = rows.iter().position(|r| r.id == at.0) {
                at.1 = i;
            } else if !rows.is_empty() {
                let i = at.1.min(rows.len() - 1);
                *at = (rows[i].id.clone(), i);
            }
        }
    }

    fn state(&self) -> &'static str {
        match self.steam {
            Steam::Off => "off",
            Steam::Closed => "closed",
            Steam::Starting => "starting",
            Steam::Without => "missing",
            Steam::Old => "old",
            Steam::There => match self.now.state.as_str() {
                "ready" => "ready",
                "offline" => "offline",
                "signed-out" => "signed-out",
                "blocked" => "blocked",
                _ => "loading",
            },
        }
    }

    /// So many messages were not read, and so many ask to be friends.
    pub fn waiting(&self) -> (u32, usize) {
        if self.state() != "ready" {
            return (0, 0);
        }
        let known = |c: &&crate::social::Chat| self.person(&c.id).is_some();
        let unread = self.now.chats.iter().filter(known).map(|c| c.unread).sum();
        (unread, self.now.requests.len())
    }

    /// So many friends are there now; `None` while that is not known.
    pub fn online(&self) -> Option<usize> {
        let on = |p: &&Person| state_of(p) != "offline";
        (self.state() == "ready").then(|| self.now.friends.iter().filter(on).count())
    }

    /// All of it, for a theme.
    pub fn view(&self) -> View {
        let state = self.state();
        let (state_text, state_action) = state_words(state);
        let rows = self.rows(self.tab);
        let cursor = self.cursor(&rows);
        let online = self.online().unwrap_or(0);
        let (unread, requests) = self.waiting();
        let badge = |n: usize| if n > 0 { n.to_string() } else { String::new() };
        let tabs = TABS
            .into_iter()
            .map(|t| {
                let n = match t {
                    Tab::People => online,
                    Tab::Chats => unread as usize,
                    Tab::Requests => requests,
                };
                (t, t.label(), badge(n))
            })
            .collect();
        let empty = match self.tab {
            _ if state != "ready" || !rows.is_empty() => "",
            Tab::People => "Your friends on Steam show up here.",
            Tab::Chats => "No messages yet. Choose a friend to write to them.",
            Tab::Requests => "Nobody waits for an answer.",
        };
        let me = &self.now.me;
        let mut v = View {
            place: match self.place {
                Some(Place::Page) => "page",
                Some(Place::Guide) => "guide",
                None => "",
            },
            state,
            state_text,
            state_action,
            me: Row {
                id: me.id.clone(),
                name: me.called().into(),
                state: state_of(me),
                line: match me.is.as_str() {
                    "invisible" => tr("Invisible"),
                    _ => line_of(me, state_of(me), 0),
                },
                face: me.pic.clone(),
                ..Row::default()
            },
            online,
            online_text: if state == "ready" {
                counted("Online", online)
            } else {
                String::new()
            },
            unread,
            requests,
            tabs,
            tab: self.tab as usize,
            count_text: cursor.map_or(String::new(), |c| {
                format!("{} {} {}", c + 1, tr("of"), rows.len())
            }),
            cursor: cursor.map_or(-1, |c| c as i32),
            empty_text: if empty.is_empty() {
                String::new()
            } else {
                tr(empty)
            },
            draft: self.drafts.get(&self.chat).cloned().unwrap_or_default(),
            scroll: self.scroll,
            ..View::default()
        };
        if state == "ready"
            && let Some(r) = self.row_of(&self.chat)
        {
            self.chat_view(&mut v, r);
        }
        v.card = self.card_view().filter(|_| state == "ready");
        v.hints = self.hints(&v, cursor.map(|c| &rows[c]));
        v.rows = rows;
        v
    }

    fn chat_view(&self, v: &mut View, r: Row) {
        let open = self.now.open.iter().find(|o| o.id == r.id);
        v.chat_more = open.is_some_and(|o| o.more);
        v.lines = said(
            open.map_or(&[][..], |o| &o.lines),
            &|a| self.game_of(a),
            SystemTime::now(),
        );
        for s in self.sending.iter().filter(|s| s.who == r.id) {
            let first = v.lines.last().is_none_or(|l| !l.mine);
            v.lines.push(Said {
                id: s.n.clone(),
                mine: true,
                text: s.text.clone(),
                clock: clock_of(s.at),
                when: String::new(),
                first,
                state: "sending",
            });
        }
        v.chat_state = if open.is_some_and(|o| o.ready) || !v.lines.is_empty() {
            "ready"
        } else {
            "loading"
        };
        if v.lines.is_empty() {
            v.chat_empty = match v.chat_state {
                "ready" => format!("{} {}.", tr("This is the start of your chat with"), r.name),
                _ => tr("Reading your messages..."),
            };
        }
        v.chat_note = if r.typing {
            format!("{} {}", r.name, tr("is typing"))
        } else if r.invites {
            let i = self.now.invites.iter().find(|i| i.id == r.id);
            invited(
                &r.name,
                i.map_or("", |i| &i.game),
                i.is_some_and(|i| i.stream),
            )
        } else {
            String::new()
        };
        v.chat = r;
    }

    fn hints(&self, v: &View, at: Option<&Row>) -> Vec<(&'static str, String)> {
        let mut h: Vec<(&'static str, &str)> = vec![];
        let state = v.state_action.as_str();
        if v.state != "ready" {
            if !state.is_empty() {
                h.push(("a", state));
            }
        } else if v.card.is_some() {
            h.push(("a", "Choose"));
        } else if !v.chat.id.is_empty() {
            h.push(("a", "Write"));
            if self.cards && !self.ways(&v.chat.id).is_empty() {
                h.push(("x", "Invite"));
            }
            if v.chat.invites || v.chat.joins {
                h.push(("y", "Join"));
            }
        } else if let Some(r) = at {
            match self.tab {
                Tab::Requests => {
                    h.push(("a", "Accept"));
                    h.push(("x", "Ignore"));
                }
                _ => {
                    h.push(("a", "Open the chat"));
                    if self.cards && !self.ways(&r.id).is_empty() {
                        h.push(("x", "Invite"));
                    }
                    if r.invites || r.joins {
                        h.push(("y", "Join"));
                    }
                }
            }
        }
        let on_somebody = !v.chat.id.is_empty() || (at.is_some() && self.tab != Tab::Requests);
        if self.menus && v.state == "ready" && v.card.is_none() && on_somebody {
            h.push(("start", "Options"));
        }
        h.push(("b", "Back"));
        h.into_iter().map(|(g, w)| (g, tr(w))).collect()
    }

    // ---- the keys

    /// A key: "up", "down", "left", "right", "lb", "rb", "activate", "secondary", "tertiary", "start", "back".
    pub fn key(&mut self, key: &str) -> Effect {
        if self.place.is_none() {
            return Effect::None;
        }
        if self.state() != "ready" {
            return match key {
                "back" => Effect::Leave,
                "activate" => self.help(),
                _ => Effect::None,
            };
        }
        if self.card.is_some() {
            return self.card_key(key);
        }
        if !self.chat.is_empty() {
            return self.chat_key(key);
        }
        let rows = self.rows(self.tab);
        let at = self.cursor(&rows);
        let row = at.map(|i| &rows[i]);
        match (key, row) {
            ("lb", _) => self.turn(-1),
            ("rb", _) => self.turn(1),
            ("back", _) => Effect::Leave,
            ("up" | "down" | "left" | "right", Some(_)) => {
                let columns = match self.place {
                    Some(Place::Page) => self.columns,
                    _ => 1,
                };
                match step(key, at.unwrap_or(0), rows.len(), columns) {
                    Some(i) => {
                        self.at[self.tab as usize] = (rows[i].id.clone(), i);
                        Effect::Moved
                    }
                    None => Effect::None,
                }
            }
            ("activate", Some(r)) if self.tab == Tab::Requests => {
                self.order("accept", &r.id, "");
                Effect::Ordered
            }
            ("secondary", Some(r)) if self.tab == Tab::Requests => {
                self.order("ignore", &r.id, "");
                Effect::Ordered
            }
            ("activate", Some(r)) => {
                let id = r.id.clone();
                self.open_chat(&id);
                Effect::Opened
            }
            ("secondary", Some(r)) => {
                let r = r.clone();
                self.ask(&r)
            }
            ("tertiary", Some(r)) if self.tab != Tab::Requests => self.join(&r.id),
            ("start", Some(r)) if self.menus && self.tab != Tab::Requests => {
                Effect::Menu(r.id.clone())
            }
            _ => Effect::None,
        }
    }

    fn chat_key(&mut self, key: &str) -> Effect {
        let id = self.chat.clone();
        match key {
            "back" => {
                self.leave_chat();
                Effect::Back
            }
            "activate" => Effect::Write {
                name: self.name_of(&id),
                text: self.drafts.get(&id).cloned().unwrap_or_default(),
                who: id,
            },
            "secondary" => match self.row_of(&id) {
                Some(r) => self.ask(&r),
                None => Effect::None,
            },
            "tertiary" => self.join(&id),
            "start" if self.menus => Effect::Menu(id),
            "up" => {
                if self.scroll < self.room {
                    self.scroll += 1;
                    return Effect::Moved;
                }
                let open = self.now.open.iter().find(|o| o.id == id);
                if open.is_some_and(|o| o.more && !o.loading) {
                    self.older += 1;
                }
                Effect::None
            }
            "down" if self.scroll > 0 => {
                self.scroll -= 1;
                Effect::Moved
            }
            _ => Effect::None,
        }
    }

    /// A on what stands there instead of a list.
    fn help(&mut self) -> Effect {
        match self.state() {
            "off" => Effect::Settings,
            "closed" => Effect::StartSteam,
            "missing" | "old" => Effect::Setup,
            "signed-out" => {
                self.order("status", "", "online");
                Effect::Ordered
            }
            _ => Effect::None,
        }
    }

    /// The next tab, or the one before.
    pub fn turn(&mut self, by: i32) -> Effect {
        let to = self.tab as i32 + by;
        self.to_tab(to)
    }

    /// This tab.
    pub fn to_tab(&mut self, to: i32) -> Effect {
        let Some(t) = usize::try_from(to).ok().and_then(|i| TABS.get(i)) else {
            return Effect::None;
        };
        if *t == self.tab && self.chat.is_empty() && self.card.is_none() {
            return Effect::None;
        }
        self.tab = *t;
        self.leave_chat();
        self.settle_cursors();
        Effect::Turned
    }

    /// A pointer: the cursor goes to this line.
    pub fn select(&mut self, i: i32) -> Effect {
        let rows = self.rows(self.tab);
        let Some((i, r)) = usize::try_from(i)
            .ok()
            .and_then(|i| Some((i, rows.get(i)?)))
        else {
            return Effect::None;
        };
        if self.cursor(&rows) == Some(i) {
            return Effect::None;
        }
        self.at[self.tab as usize] = (r.id.clone(), i);
        Effect::Moved
    }

    /// The theme says how far the open chat can be moved up.
    pub fn set_room(&mut self, steps: i32) -> bool {
        self.room = steps.max(0);
        let to = self.scroll.min(self.room);
        std::mem::replace(&mut self.scroll, to) != to
    }

    // ---- what the user does with a friend

    /// This chat is opened, wherever the friends are shown now.
    pub fn talk_to(&mut self, id: &str) -> Effect {
        if self.person(id).is_none() {
            return Effect::Refused(tr("They are not on your friends list any more."));
        }
        self.open_chat(id);
        Effect::Opened
    }

    /// How the user is seen by others: "online", "away", "invisible", "offline".
    pub fn be(&mut self, status: &str) -> Effect {
        self.order("status", "", status);
        Effect::Ordered
    }

    /// Steam's own window for this chat (voice, pictures).
    pub fn in_steam(&mut self, id: &str) -> Effect {
        self.order("steam-chat", id, "");
        Effect::Ordered
    }

    /// One of Steam's pop-ups as a test.
    pub fn try_out(&mut self, name: &str) {
        self.order("try", "", name);
    }

    /// The user types a message to this friend: they see that in Steam, and what was typed is kept.
    pub fn typing(&mut self, who: &str, text: &str) {
        let had = self.drafts.get(who).map_or("", |d| d.as_str());
        if had == text {
            return;
        }
        if text.is_empty() {
            self.drafts.remove(who);
        } else {
            self.drafts.insert(who.into(), text.into());
            let now = now_ms();
            if self.chat == who && now.saturating_sub(self.typed) >= TYPING_MS {
                self.typed = now;
            }
        }
    }

    /// The user sends this. False: there is nothing to send, or nobody.
    pub fn send(&mut self, who: &str, text: &str) -> bool {
        let text = text.trim();
        if text.is_empty() || self.person(who).is_none() {
            return false;
        }
        let Some(n) = self.order("send", who, text) else {
            return false;
        };
        self.drafts.remove(who);
        self.typed = 0;
        self.scroll = 0;
        self.sending.push(Sending {
            n,
            who: who.into(),
            text: text.into(),
            at: lco_base::clock::now(),
        });
        true
    }

    /// The menu of a friend: the id, the words, and whether it is the one that counts now.
    pub fn menu(&self, id: &str) -> Vec<(String, String, bool)> {
        let Some(r) = self.row_of(id) else {
            return vec![];
        };
        let row = |id: &str, w: &str, on: bool| (format!("friend.{id}"), tr(w), on);
        let mut l = vec![];
        if self.chat != id {
            l.push(row("chat", "Open the chat", false));
        }
        if r.joins || r.invites {
            l.push(row("join", "Join their game", false));
        }
        for w in self.ways(id) {
            l.push((format!("friend.{}", w.id), w.label, false));
        }
        l.push(row("steam", "Open the chat in Steam", false));
        let is = self.now.me.is.as_str();
        for (s, w) in [
            ("online", "Appear online"),
            ("away", "Appear away"),
            ("invisible", "Appear invisible"),
        ] {
            l.push(row(&format!("status.{s}"), w, is == s));
        }
        l
    }
}

/// The pop-ups in `s` that were not heard of yet and are fresh.
fn news(s: &Social, heard: &mut (String, u64), since_ms: u64, now_ms: u64) -> Vec<Note> {
    if heard.0 != s.boot {
        *heard = (s.boot.clone(), 0);
    }
    let from = heard.1;
    let l: Vec<Note> = s.notes.iter().filter(|n| n.n > from).cloned().collect();
    heard.1 = l.iter().map(|n| n.n).max().unwrap_or(from);
    l.into_iter()
        .filter(|n| n.at >= since_ms && now_ms.saturating_sub(n.at) < STALE_MS)
        .collect()
}

/// Where a key leads from `at` in a list of `n` with `columns` beside each other.
fn step(key: &str, at: usize, n: usize, columns: usize) -> Option<usize> {
    let to = match key {
        "left" if columns > 1 && !at.is_multiple_of(columns) => at - 1,
        "right" if columns > 1 && at % columns + 1 < columns => at + 1,
        "up" => at.checked_sub(columns)?,
        // (the last line may be a short one)
        "down" if at / columns < (n - 1) / columns => (at + columns).min(n - 1),
        _ => return None,
    };
    (to < n).then_some(to)
}

fn state_of(p: &Person) -> &'static str {
    match p.is.as_str() {
        "" | "offline" => "offline",
        _ if p.app != 0 || !p.game.is_empty() => "playing",
        "busy" => "busy",
        "away" | "snooze" => "away",
        _ => "online",
    }
}

/// "Online: 2".
fn counted(word: &str, n: usize) -> String {
    format!("{}: {n}", tr(word))
}

/// What somebody does, or when they were here last. `now` = 0: that is not wanted.
fn line_of(p: &Person, state: &str, now: i64) -> String {
    match state {
        "playing" if p.game.is_empty() => tr("In a game"),
        "playing" => p.game.clone(),
        "online" => tr("Online"),
        "busy" => tr("Busy"),
        "away" => tr("Away"),
        _ if p.seen <= 0 || now <= 0 => tr("Offline"),
        // (the time stays together where a theme has two lines for it)
        _ => format!(
            "{} {}",
            tr("Last online"),
            crate::nexus::ago_text(p.seen, now).replace(' ', "\u{a0}")
        ),
    }
}

/// Why there is no list, and what A does about it.
fn state_words(state: &str) -> (String, String) {
    let (text, action) = match state {
        "off" => ("Steam friends are switched off.", "Settings"),
        "closed" => ("Steam is not running.", "Start Steam"),
        "starting" => ("Steam is starting...", ""),
        "missing" => ("Foyer's add-on in Steam does not answer.", "Extensions"),
        "old" => ("Foyer's add-on in Steam is too old for this.", "Extensions"),
        "loading" => ("Reading your friends list...", ""),
        "offline" => ("Steam has no connection.", ""),
        "signed-out" => ("You are offline in Friends & Chat.", "Go online"),
        "blocked" => ("Steam's family settings lock the friends list.", ""),
        _ => ("", ""),
    };
    let word = |s: &str| if s.is_empty() { String::new() } else { tr(s) };
    (word(text), word(action))
}

/// "Ann invites you to Portal 2"; `stream`: into the one that runs on their PC.
pub(crate) fn invited(name: &str, game: &str, stream: bool) -> String {
    format!("{name} {}", invites(game, stream))
}

/// "invites you to Portal 2".
pub(crate) fn invites(game: &str, stream: bool) -> String {
    match (game, stream) {
        ("", false) => tr("invites you to a game"),
        (g, false) => format!("{} {g}", tr("invites you to")),
        ("", true) => tr("asks you to play along on their PC"),
        (g, true) => format!("{} {g}", tr("asks you to play along on their PC:")),
    }
}

/// Why an order was not done.
fn wrong(what: &str, why: &str, name: &str) -> String {
    let who = if name.is_empty() {
        tr("They")
    } else {
        name.into()
    };
    let head = match what {
        "send" => tr("Your message was not sent."),
        "join" => tr("You could not join."),
        "invite" | "stream" => format!("{who} {}", tr("was not invited.")),
        "unstream" => tr("The invitation still stands."),
        "accept" | "ignore" => tr("The request was not answered."),
        "status" => tr("Your status is as it was."),
        _ => tr("That did not work."),
    };
    let because = match why {
        "late" | "not-ready" => tr("Steam did not answer."),
        "not-friends" | "nobody" => format!("{who} {}", tr("is not on your friends list.")),
        "not-open" => format!("{who} {}", tr("is not in a game you can join.")),
        "ask" => format!("{who} {}", tr("has to invite you first.")),
        "refused" => tr("Steam refused it."),
        "not-installed" => tr("The game is not installed on this PC."),
        "country" => tr("This game cannot be played over the internet where you are."),
        "offline" => format!("{who} {}", tr("is offline.")),
        "no-game" => tr("The game does not run any more."),
        "no-invites" => tr("The game does not let friends in now."),
        "no-stream" => tr("Steam cannot send this game over the internet."),
        "elsewhere" => tr("Friends still play along in another game."),
        _ => String::new(),
    };
    format!("{head} {because}").trim_end().into()
}

fn time(s: i64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(s.max(0) as u64)
}

/// "21:04".
fn clock_of(at: i64) -> String {
    // (the time of today is a word and the clock)
    let t = captures::when_text(time(at), time(at));
    t.rsplit(' ').next().unwrap_or_default().into()
}

/// The lines of a chat as they are read.
fn said(l: &[Line], game: &dyn Fn(u32) -> Option<String>, now: SystemTime) -> Vec<Said> {
    let mut before: Option<&Line> = None;
    let mut out = Vec::with_capacity(l.len());
    for x in l {
        let text = plain(&x.text, game);
        if text.is_empty() {
            continue;
        }
        let apart = before.is_none_or(|b| x.at - b.at >= PAUSE_S);
        out.push(Said {
            id: x.id.clone(),
            mine: x.mine,
            text,
            clock: clock_of(x.at),
            when: if apart && x.at > 0 {
                captures::when_text(time(x.at), now)
            } else {
                String::new()
            },
            first: apart || before.is_none_or(|b| b.mine != x.mine),
            state: match x.is.as_str() {
                "sending" => "sending",
                "failed" => "failed",
                _ => "sent",
            },
        });
        before = Some(x);
    }
    out
}

/// Steam's codes in a message as plain words. A square bracket the writer typed is `\[` in there; `game` knows the names of
/// games.
pub fn plain(raw: &str, game: &dyn Fn(u32) -> Option<String>) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(i) = rest.find(['[', '\\']) {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        if let Some(r) = rest.strip_prefix('\\') {
            let mut c = r.chars();
            match c.next() {
                Some(x @ ('[' | ']' | '\\')) => {
                    out.push(x);
                    rest = c.as_str();
                }
                _ => {
                    out.push('\\');
                    rest = r;
                }
            }
            continue;
        }
        match code(rest, game) {
            Some((words, after)) => {
                out.push_str(&words);
                rest = after;
            }
            None => {
                out.push('[');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out.trim().into()
}

/// The code `s` begins with: its words, and what follows it. `None`: it is no code of Steam's.
fn code<'a>(s: &'a str, game: &dyn Fn(u32) -> Option<String>) -> Option<(String, &'a str)> {
    let end = s.find(']')?;
    let (head, after) = (&s[1..end], &s[end + 1..]);
    let name = head
        .split([' ', '='])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    if let Some(n) = name.strip_prefix('/') {
        // (one that closes what was opened before)
        return is_code(n).then(|| (String::new(), after));
    }
    if !is_code(&name) {
        return None;
    }
    // what stands between it and its end, and what comes after that
    let inside = || {
        let close = format!("[/{name}]");
        let at = after.to_ascii_lowercase().find(&close)?;
        Some((&after[..at], &after[at + close.len()..]))
    };
    let (body, next) = inside().unwrap_or(("", after));
    let app = value(head, "appid")
        .and_then(|a| a.parse().ok())
        .unwrap_or(0);
    let words = match name.as_str() {
        "emoticon" => format!(":{}:", body.trim_matches(':')),
        "sticker" => tr("(sticker)"),
        "roomeffect" => tr("(effect)"),
        "img" | "imgur" | "giphy" | "tenor" | "image" => tr("(picture)"),
        "video" | "youtube" | "dynamicstore" if body.starts_with("http") => body.into(),
        "video" | "youtube" => tr("(video)"),
        "tradeoffer" => tr("(trade offer)"),
        "gameinvite" if value(head, "remoteplay").is_some_and(|v| !v.is_empty()) => {
            match game(app) {
                Some(g) => format!("{} {g}", tr("Play along on my PC:")),
                None => tr("Play along on my PC"),
            }
        }
        "gameinvite" | "lobbyinvite" | "invite" => match game(app) {
            Some(g) => format!("{} {g}", tr("I invite you to")),
            None => tr("I invite you to a game"),
        },
        "url" | "og" | "ogimage" | "store" | "dynamicstore" => {
            let link = head
                .split_once('=')
                .map_or("", |(_, l)| l.trim_matches(['"', '\'']));
            let link = value(head, "url").unwrap_or(link);
            let words = plain(body, game);
            if words.is_empty() { link.into() } else { words }
        }
        // bold, a quote and the like: what is in it is read on
        _ => return Some((String::new(), after)),
    };
    Some((words, next))
}

/// `name="value"` or `name=value` of a code.
fn value<'a>(head: &'a str, name: &str) -> Option<&'a str> {
    head.split_whitespace().find_map(|w| {
        let (k, v) = w.split_once('=')?;
        k.eq_ignore_ascii_case(name)
            .then(|| v.trim_matches(['"', '\'']))
    })
}

fn is_code(name: &str) -> bool {
    matches!(
        name,
        "emoticon"
            | "sticker"
            | "roomeffect"
            | "img"
            | "imgur"
            | "giphy"
            | "tenor"
            | "image"
            | "video"
            | "youtube"
            | "dynamicstore"
            | "tradeoffer"
            | "gameinvite"
            | "lobbyinvite"
            | "invite"
            | "url"
            | "og"
            | "ogimage"
            | "store"
            | "b"
            | "i"
            | "u"
            | "strike"
            | "h1"
            | "h2"
            | "h3"
            | "quote"
            | "code"
            | "pre"
            | "spoiler"
            | "me"
            | "random"
            | "flip"
            | "list"
            | "olist"
            | "noparse"
            | "tweet"
            | "table"
            | "tr"
            | "td"
            | "th"
            | "hr"
            | "mention"
            | "broadcast"
    )
}

#[cfg(test)]
#[path = "friends_tests.rs"]
mod tests;
