//! Spotify: the tile on the dashboard and its page. The player itself is another program, and what hears it is the official extension
//! `spotify` (`lco_spotify`, docs/components.md): without it none of this is there. SPDX-License-Identifier: GPL-3.0-only
use super::channels::finish_item;
use super::*;
use lco_core::guide_cards::{self as gc, Card, SongFact, SongTime};
use lco_ext::broker::UreqTransport;
use lco_media::{
    facts::{files, net::Net},
    heroes,
};
use lco_parts::parts::{SPOTIFY, known};
use lco_parts::store::{Dirs, program};
use lco_spotify::{Again, ENV_BUS, Fake, List, News, Now, Player, Remote, Song, Tell};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
    mpsc,
};

/// the sides of the pictures: over the tile and on the page; in the list
const BIG: u32 = 420;
const SMALL: u32 = 96;
/// LB and RB are for songs, LT and RT go this far in one
const STEP: f64 = 10.0;
/// the loudness the user chose is shown this long, while the player catches up
const CHOSEN: Duration = Duration::from_millis(1500);

/// Which bus is listened to: nobody's, the user's own, or the one with this address.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Hear {
    Nobody,
    Session,
    Own(String),
}

/// In a test run or a trial only the bus that is named for it.
fn hear(get: &dyn Fn(&str) -> Option<String>) -> Hear {
    let own = get(ENV_BUS).filter(|a| !a.is_empty());
    if lco_desktop::fakes_required_with(get) && !(own.is_some() && lco_desktop::sandboxed_with(get))
    {
        return Hear::Nobody;
    }
    own.map_or(Hear::Session, Hear::Own)
}

/// The program of the extension that is in use. `None`: it is not installed.
fn in_use() -> Option<PathBuf> {
    program(&Dirs::from_env()?, known(SPOTIFY)?)
}

/// It gets the way to the bus, and nothing else of Foyer's surroundings.
fn dress(c: &mut std::process::Command, own: Option<&str>) {
    c.env_clear();
    for k in ["DBUS_SESSION_BUS_ADDRESS", "XDG_RUNTIME_DIR"] {
        if let Some(v) = std::env::var_os(k) {
            c.env(k, v);
        }
    }
    if let Some(a) = own {
        c.env(ENV_BUS, a);
    }
}

#[derive(Default)]
pub(super) struct Spotify {
    /// the extension is installed
    there: Cell<bool>,
    player: std::cell::OnceCell<Box<dyn Player>>,
    now: RefCell<Option<Box<Now>>>,
    lists: RefCell<Vec<List>>,
    /// the player was asked for its lists
    asking: Cell<bool>,
    /// the cover of the song, by its address
    cover: RefCell<(String, Option<Image>)>,
    /// and its file, for the card of the guide
    cover_file: RefCell<Option<PathBuf>>,
    /// the pictures are fetched on a thread of their own; small ones only while their rows are shown
    wants: std::cell::OnceCell<mpsc::Sender<(String, u32, usize)>>,
    /// which rows are shown: a small picture of rows shown before is not fetched
    shown: Arc<AtomicUsize>,
    /// the pictures of the rows that are shown, by row
    rows: RefCell<Vec<String>>,
    /// the playlist that is open, with its songs
    open: RefCell<Option<Open>>,
    dir: std::cell::OnceCell<PathBuf>,
    model: RefCell<Rc<VecModel<Value>>>,
    timer: Timer,
    /// the loudness the user chose, and when
    chosen: Cell<Option<(f64, Instant)>>,
    /// the song that was last told of; `None` until the player was first heard
    told: RefCell<Option<String>>,
}

/// A playlist that was opened.
struct Open {
    list: List,
    /// `None`: Spotify keeps them back
    songs: Option<Vec<Song>>,
    /// they are on their way
    waiting: bool,
}

/// "3:07"
fn clock(d: Duration) -> String {
    format!("{}:{:02}", d.as_secs() / 60, d.as_secs() % 60)
}
fn about(l: &List) -> String {
    let songs = match l.tracks {
        0 => String::new(),
        1 => "1 song".into(),
        n => format!("{n} songs"),
    };
    let of: Vec<&str> = [songs.as_str(), l.owner.as_str()]
        .into_iter()
        .filter(|t| !t.is_empty())
        .collect();
    of.join("   \u{b7}   ")
}
/// "Somebody  ·  3:07"
fn song_about(x: &Song) -> String {
    let of: Vec<String> = [x.artist.clone(), clock(x.length)]
        .into_iter()
        .filter(|t| !t.is_empty() && t != "0:00")
        .collect();
    of.join("   \u{b7}   ")
}
/// "A song  ·  Somebody"
fn song_line(n: &Now) -> String {
    match n.artist.as_str() {
        "" => n.title.clone(),
        a => format!("{}   \u{b7}   {a}", n.title),
    }
}
/// A square picture of it and its file, or nothing: a song without its cover is no fault.
fn cover(
    dir: &Path,
    net: Option<&Net>,
    url: &str,
    side: u32,
) -> Result<(data::Pixels, PathBuf), String> {
    let file = match url.strip_prefix("file://") {
        Some(p) => PathBuf::from(p),
        None => files::get(dir, net, "screenshot", url)?,
    };
    let i = heroes::decode(&file)?;
    let i = i
        .resize_to_fill(side, side, image::imageops::FilterType::Triangle)
        .into_rgba8();
    let p = data::Pixels {
        w: side,
        h: side,
        px: i.into_raw(),
    };
    Ok((p, file))
}

/// What [`Live::spotify_do`] calls the press of a row of the song's card.
fn song_word(id: &str) -> Option<&'static str> {
    match gc::music_id(id)? {
        gc::MUSIC_TOGGLE => Some("toggle"),
        gc::MUSIC_NEXT => Some("next"),
        gc::MUSIC_PREVIOUS => Some("previous"),
        _ => None,
    }
}

impl Live {
    pub(super) fn spotify_set(&self, dir: PathBuf) {
        let _ = self.spotify.dir.set(dir);
        let env = lco_desktop::env_for(self.trial);
        let said = Arc::new(|news| post(move |h| h.spotify_news(news)));
        let own = match hear(&env) {
            Hear::Nobody => {
                let _ = self.spotify.player.set(Box::new(Fake::new(said)));
                return;
            }
            Hear::Session => None,
            Hear::Own(a) => Some(a),
        };
        self.spotify.there.set(in_use().is_some());
        let health = Arc::new(|r: Result<(), String>| {
            post(move |h| match r {
                Ok(()) => h.parts_worked(SPOTIFY),
                Err(why) => h.parts_failed(SPOTIFY, &why),
            })
        });
        let p = Remote::new(in_use, move |c| dress(c, own.as_deref()), said, health);
        let _ = self.spotify.player.set(Box::new(p));
    }
    /// The extension is installed: only then there is a tile, a page and a card.
    pub(super) fn spotify_there(&self) -> bool {
        match self.trial {
            true => self.part_there(SPOTIFY),
            false => self.spotify.there.get(),
        }
    }
    /// Another version of it is in use, or none.
    pub(super) fn spotify_look_again(&self) {
        if !self.trial {
            self.spotify.there.set(in_use().is_some());
        }
        if let Some(p) = self.spotify.player.get() {
            p.again();
        }
    }
    fn spotify_want(&self, url: &str, side: u32) {
        let shown = self.spotify.shown.clone();
        let tx = self.spotify.wants.get_or_init(|| {
            let (tx, rx) = mpsc::channel::<(String, u32, usize)>();
            let dir = self.spotify.dir.get().cloned().unwrap_or_default();
            let over = lco_ext::host::net_override_from(&|k| std::env::var(k).ok());
            let net = (!self.trial || !over.is_empty())
                .then(|| Net::new(std::sync::Arc::new(UreqTransport::new(over))));
            let _ = std::thread::Builder::new()
                .name("nxe-covers".into())
                .spawn(move || {
                    while let Ok((url, side, rows)) = rx.recv() {
                        // a playlist of many songs was left before all its covers came
                        if side == SMALL && rows != shown.load(Ordering::Relaxed) {
                            continue;
                        }
                        match cover(&dir, net.as_ref(), &url, side) {
                            Ok((p, file)) => post(move |h| h.spotify_cover(&url, side, &p, file)),
                            Err(e) => tracing::info!("no cover: {e}"),
                        }
                        files::prune(&dir);
                    }
                });
            tx
        });
        let _ = tx.send((url.into(), side, self.spotify.shown.load(Ordering::Relaxed)));
    }
    fn spotify_cover(self: &Rc<Live>, url: &str, side: u32, p: &data::Pixels, file: PathBuf) {
        let img = image_of(p);
        if side == BIG {
            let mut c = self.spotify.cover.borrow_mut();
            if c.0 != url {
                return;
            }
            c.1 = Some(img);
            drop(c);
            *self.spotify.cover_file.borrow_mut() = Some(file);
            self.cards_moved();
            return self.spotify_show();
        }
        let m = self.spotify.model.borrow().clone();
        let mut edited = false;
        for (i, u) in self.spotify.rows.borrow().iter().enumerate() {
            if u == url
                && let Some(r) = m.row_data(i)
            {
                let it = [("image", Value::Image(img.clone())), ("has-image", b(true))];
                m.set_row_data(i, with(&r, &it));
                edited = true;
            }
        }
        // E3-5a: the host holds its own copy of the rows: the edit above reaches it as a put
        if edited {
            self.spike
                .music_items_again(&Value::Model(m.clone().into()));
        }
    }
    fn spotify_news(self: &Rc<Live>, news: News) {
        match news {
            News::Now(now) => {
                self.music_other(now.as_ref().is_some_and(|n| n.playing));
                let lists = now.as_ref().is_some_and(|n| n.lists);
                let art = now.as_ref().map_or(String::new(), |n| n.art.clone());
                let new = art != self.spotify.cover.borrow().0;
                if new {
                    *self.spotify.cover.borrow_mut() = (art.clone(), None);
                    *self.spotify.cover_file.borrow_mut() = None;
                }
                self.spotify_new_song(now.as_deref());
                *self.spotify.now.borrow_mut() = now;
                self.cards_moved();
                if new && !art.is_empty() {
                    self.spotify_want(&art, BIG);
                }
                if !lists {
                    self.spotify_lists(vec![]);
                }
                self.spotify_show();
                if lists && self.spotify_here() && self.spotify.lists.borrow().is_empty() {
                    self.spotify_ask();
                }
            }
            News::Lists(l) => {
                self.spotify.asking.set(false);
                self.put("Music", "busy", b(false));
                self.spotify_lists(l);
            }
            News::Songs(list, songs) => self.spotify_songs(&list, songs),
            News::Failed(e) => {
                tracing::info!("the music player: {e}");
                self.put("Music", "busy", b(false));
                let waiting = self
                    .spotify
                    .open
                    .borrow_mut()
                    .as_mut()
                    .filter(|o| o.waiting)
                    .map(|o| {
                        o.waiting = false;
                    });
                if waiting.is_some() {
                    self.spotify_open_rows();
                    self.refuse("The songs of this playlist could not be fetched.");
                } else if !self.spotify.asking.replace(false) {
                    self.refuse("The music player could not do that.");
                }
            }
        }
    }
    /// A little notice when another song begins, say in a list that plays by itself. Not for the song that was
    /// already playing when the program started, nor where the song is in sight.
    fn spotify_new_song(self: &Rc<Live>, now: Option<&Now>) {
        let mut told = self.spotify.told.borrow_mut();
        let Some(before) = told.as_ref() else {
            *told = Some(now.map_or(String::new(), |n| n.track.clone()));
            return;
        };
        let Some(n) = now.filter(|n| n.playing && !n.track.is_empty() && n.track != *before) else {
            return;
        };
        *told = Some(n.track.clone());
        drop(told);
        let when = self.song_notice();
        let free = when == "free" && self.running_keys().is_empty();
        if !self.song_seen() && (when == "always" || free) {
            self.toast_as(&song_line(n), "music");
        }
    }
    /// The song is in sight: on its page, or (1.49) on the card of the guide that is up, here or over a game.
    fn song_seen(&self) -> bool {
        let guide = || self.layers.borrow().iter().any(|l| l.0 == "main-menu");
        self.spotify_here()
            || (self.cards_on() && (self.overlay_up() || guide()))
            || (self.theme_id.is_some() && self.spotify_in_front())
    }
    fn spotify_lists(&self, l: Vec<List>) {
        if l == *self.spotify.lists.borrow() {
            return;
        }
        let open = self
            .spotify
            .open
            .borrow()
            .as_ref()
            .map(|o| o.list.uri.clone());
        let still = open.is_some_and(|u| l.iter().any(|x| x.uri == u));
        *self.spotify.lists.borrow_mut() = l;
        if !still {
            self.spotify_close();
        }
    }
    /// The rows of the list on the right: name, what it is, the address of its picture.
    fn spotify_rows(&self, rows: Vec<(String, String, String)>) {
        let m: Vec<Value> = rows
            .iter()
            .map(|x| {
                self.made(
                    "music-item",
                    &[
                        ("label", s(&x.0)),
                        ("detail", s(&x.1)),
                        ("has-image", b(false)),
                    ],
                )
            })
            .collect();
        let m = Rc::new(VecModel::from(m));
        self.put("Music", "items", Value::Model(m.clone().into()));
        *self.spotify.model.borrow_mut() = m;
        self.spotify.shown.fetch_add(1, Ordering::Relaxed);
        let urls: Vec<String> = rows.into_iter().map(|x| x.2).collect();
        let mut asked = std::collections::HashSet::new();
        for u in urls.iter().filter(|u| !u.is_empty()) {
            if asked.insert(u.as_str()) {
                self.spotify_want(u, SMALL);
            }
        }
        *self.spotify.rows.borrow_mut() = urls;
    }
    /// Back to the playlists.
    fn spotify_close(&self) {
        *self.spotify.open.borrow_mut() = None;
        self.put("Music", "opened", s(""));
        let rows = self
            .spotify
            .lists
            .borrow()
            .iter()
            .map(|x| (x.name.clone(), about(x), x.image.clone()))
            .collect();
        self.spotify_rows(rows);
    }
    /// A playlist shows "Play all" and its songs; they are asked for.
    fn spotify_open(&self, i: usize) {
        let Some(list) = self.spotify.lists.borrow().get(i).cloned() else {
            return;
        };
        let uri = list.uri.clone();
        self.put("Music", "opened", s(&list.name));
        *self.spotify.open.borrow_mut() = Some(Open {
            list,
            songs: Some(vec![]),
            waiting: true,
        });
        self.spotify_open_rows();
        if let Some(p) = self.spotify.player.get() {
            self.put("Music", "busy", b(true));
            p.songs(&uri);
        }
    }
    fn spotify_songs(&self, list: &str, songs: Option<Vec<Song>>) {
        let mut open = self.spotify.open.borrow_mut();
        let Some(o) = open.as_mut().filter(|o| o.list.uri == list) else {
            return;
        };
        o.songs = songs;
        o.waiting = false;
        drop(open);
        self.put("Music", "busy", b(false));
        self.spotify_open_rows();
    }
    fn spotify_open_rows(&self) {
        let open = self.spotify.open.borrow();
        let Some(o) = open.as_ref() else {
            return;
        };
        let note = match &o.songs {
            _ if o.waiting => about(&o.list),
            None => "Songs are listed for your own playlists only".into(),
            Some(l) if l.is_empty() => "No songs could be fetched".into(),
            // what was fetched, which a very long playlist cuts short
            Some(l) => about(&List {
                tracks: l.len() as _,
                ..o.list.clone()
            }),
        };
        let mut rows = vec![("Play all".to_string(), note, o.list.image.clone())];
        if let Some(l) = &o.songs {
            rows.extend(
                l.iter()
                    .map(|x| (x.name.clone(), song_about(x), x.image.clone())),
            );
        }
        drop(open);
        self.spotify_rows(rows);
    }
    /// 1.49: how far the song is that is loaded.
    pub(super) fn song_time(&self) -> SongTime {
        let now = self.spotify.now.borrow();
        now.as_ref().map_or_else(SongTime::default, |n| SongTime {
            at_ms: n.at().as_millis() as u64,
            seen_ms: gc::clock_ms(),
            length_ms: n.length.as_millis() as u64,
            playing: n.playing,
        })
    }
    /// 1.49, once a second: the song goes on in the guide that is up here (the one over a game works it out by itself).
    pub(super) fn song_tick(&self) {
        let t = self.song_time();
        let guide = || self.layers.borrow().iter().any(|l| l.0 == "main-menu");
        if !t.playing || !self.cards_on() || !guide() {
            return;
        }
        let Value::Model(m) = self.get("GuideMenu", "cards") else {
            return;
        };
        let mut l: Vec<Value> = m.iter().collect();
        let song = l.iter_mut().find(|c| text(&field(c, "kind")) == gc::MUSIC);
        if let Some(c) = song {
            *c = with(c, &[("progress", n(t.part(t.seen_ms) as f64))]);
            self.put("GuideMenu", "cards", rows(l));
        }
    }
    /// 1.49: the card of the song that is loaded, for the guide.
    pub(super) fn song_card(&self) -> Option<Card> {
        let now = self.spotify.now.borrow();
        let n = now.as_ref().filter(|n| !n.track.is_empty())?;
        gc::song(SongFact {
            player: "Spotify".into(),
            title: n.title.clone(),
            artist: n.artist.clone(),
            album: n.album.clone(),
            time: self.song_time(),
            picture: self.spotify.cover_file.borrow().clone(),
        })
    }
    /// 1.49: a press on that card, here or in the guide over a game: the player does it, and the guide stays. False: it is none of it.
    pub(super) fn song_press(self: &Rc<Live>, id: &str) -> bool {
        let Some(what) = song_word(id) else {
            return false;
        };
        self.spotify_do(what, 0.0);
        true
    }
    fn spotify_here(&self) -> bool {
        let top = self.top();
        top.route == "home" && top.page == "spotify"
    }
    /// The dashboard stands on its tile. In a theme of its own the page under it names the song (1.49).
    fn spotify_in_front(&self) -> bool {
        self.layers.borrow().is_empty()
            && self
                .front_row()
                .and_then(|(_, items, at)| items.row_data(at))
                .is_some_and(|i| text(&field(&i, "id")) == "spotify")
    }
    fn spotify_ask(&self) {
        let lists = self.spotify.now.borrow().as_ref().is_some_and(|n| n.lists);
        if let Some(p) = self.spotify.player.get()
            && lists
            && !self.spotify.asking.replace(true)
        {
            self.put("Music", "busy", b(self.spotify.lists.borrow().is_empty()));
            p.lists();
        }
    }
    /// What the tile says and shows: label, detail, picture. In a theme of its own (1.49) it keeps the program's name, the song stands
    /// in the line under it, and it says what the player can be asked to do.
    fn spotify_tile(&self) -> Vec<(&'static str, Value)> {
        let now = self.spotify.now.borrow();
        let img = self.spotify.cover.borrow().1.clone();
        let song = now.as_ref().filter(|n| !n.track.is_empty());
        let own = self.theme_id.is_some();
        let (label, detail) = match song {
            Some(n) if own => ("Spotify".into(), song_line(n)),
            Some(n) if n.playing => (n.title.clone(), n.artist.clone()),
            Some(n) => (n.title.clone(), "Paused".into()),
            None => ("Spotify".into(), String::new()),
        };
        // (NXE has always taken a song of that very name for no song)
        let has = img.is_some() && song.is_some() && (own || label != "Spotify");
        let mut tile = vec![
            ("label", s(&label)),
            ("detail", s(&detail)),
            ("has-art", b(has)),
            ("art", Value::Image(img.unwrap_or_else(clear))),
        ];
        if own {
            let list = media_icons::player_actions(song.map(|n| n.playing));
            let list = media_icons::actions(&self.made("action", &[]), &list);
            tile.push(("actions", list));
        }
        tile
    }
    pub(super) fn spotify_panel(&self) -> Value {
        let mut more = self.spotify_tile();
        more.push(("art-full", b(true)));
        self.panel("spotify", "action", "Spotify", &more)
    }
    /// The tile and the page as the player is now. Only the one tile changes: the row stays where it is.
    fn spotify_show(self: &Rc<Live>) {
        if let Value::Model(l) = self.get("Channels", "list") {
            let mut edited = false;
            for ch in l.iter() {
                let Value::Model(items) = field(&ch, "items") else {
                    continue;
                };
                for i in 0..items.row_count() {
                    if let Some(it) = items.row_data(i)
                        && text(&field(&it, "id")) == "spotify"
                    {
                        items.set_row_data(i, finish_item(&with(&it, &self.spotify_tile())));
                        edited = true;
                    }
                }
            }
            // the typed host's copy of the list no longer equals the screen
            if edited {
                self.spike.channels_edited();
            }
        }
        let now = self.spotify.now.borrow().clone();
        let n_ = now.as_deref().cloned().unwrap_or_default();
        let img = self.spotify.cover.borrow().1.clone();
        self.put("Music", "there", b(now.is_some()));
        self.put("Music", "playing", b(n_.playing));
        self.put("Music", "song", b(!n_.track.is_empty()));
        self.put("Music", "title", s(&n_.title));
        self.put("Music", "artist", s(&n_.artist));
        self.put("Music", "album", s(&n_.album));
        self.put("Music", "shuffled", b(n_.shuffle));
        self.put("Music", "lists-available", b(n_.lists));
        let again = match n_.again {
            Again::None => 0.0,
            Again::List => 1.0,
            Again::Track => 2.0,
        };
        self.put("Music", "again", n(again));
        let chosen = self.spotify.chosen.get().filter(|c| c.1.elapsed() < CHOSEN);
        self.put("Music", "has-volume", b(n_.volume.is_some()));
        self.put(
            "Music",
            "volume",
            n(chosen.map(|c| c.0).or(n_.volume).unwrap_or(0.0)),
        );
        self.put("Music", "has-cover", b(img.is_some()));
        self.put("Music", "cover", Value::Image(img.unwrap_or_else(clear)));
        self.spotify_time();
    }
    /// How far the song is, as long as someone looks at it.
    fn spotify_time(self: &Rc<Live>) {
        let now = self.spotify.now.borrow().clone();
        let (at, full) = now
            .as_ref()
            .map_or_else(Default::default, |x| (x.at(), x.length));
        self.put("Music", "at", s(&clock(at)));
        self.put("Music", "full", s(&clock(full)));
        let part = at.as_secs_f64() / full.as_secs_f64().max(1.0);
        self.put("Music", "part", n(part.clamp(0.0, 1.0)));
        let t = &self.spotify.timer;
        if !self.spotify_here() || !now.is_some_and(|x| x.playing) {
            t.stop();
        } else if !t.running() {
            let h = Rc::downgrade(self);
            let every = Duration::from_millis(500);
            t.start(slint::TimerMode::Repeated, every, move || {
                if let Some(h) = h.upgrade() {
                    h.spotify_time();
                }
            });
        }
    }
    fn spotify_tell(self: &Rc<Live>, what: impl FnOnce(&Now) -> Tell) {
        let now = self.spotify.now.borrow().clone();
        match (now, self.spotify.player.get()) {
            (Some(x), Some(p)) => p.tell(what(&x)),
            _ => self.refuse("No Spotify player is running."),
        }
    }
    pub(super) fn spotify_do(self: &Rc<Live>, what: &str, by: f64) {
        match what {
            "opened" => {
                // the page begins at the playlists
                if self.spotify.open.borrow().is_some() {
                    self.spotify_close();
                }
                self.spotify_show();
                self.spotify_ask();
            }
            "toggle" => self.spotify_tell(|_| Tell::Toggle),
            "next" => self.spotify_tell(|_| Tell::Next),
            "previous" => self.spotify_tell(|_| Tell::Previous),
            "shuffle" => self.spotify_tell(|x| Tell::Shuffle(!x.shuffle)),
            "repeat" => self.spotify_tell(|x| {
                Tell::Repeat(match x.again {
                    Again::None => Again::List,
                    Again::List => Again::Track,
                    Again::Track => Again::None,
                })
            }),
            "seek" => self.spotify_tell(|x| {
                let to = (x.at().as_secs_f64() + by.signum() * STEP).max(0.0);
                Tell::Seek(Duration::from_secs_f64(to).min(x.length))
            }),
            "volume" => {
                let v = (by * 20.0).round() / 20.0;
                let v = v.clamp(0.0, 1.0);
                if self
                    .spotify
                    .now
                    .borrow()
                    .as_ref()
                    .is_some_and(|x| x.volume.is_some())
                {
                    self.spotify.chosen.set(Some((v, Instant::now())));
                    self.spotify_show();
                    self.spotify_tell(|_| Tell::Volume(v));
                }
            }
            // a playlist opens; in it the first row plays it all, a song plays it from there
            "play" => {
                let i = by.max(0.0) as usize;
                let tell = self.spotify.open.borrow().as_ref().map(|o| match i {
                    0 => Some(Tell::Play(o.list.uri.clone())),
                    _ => o
                        .songs
                        .as_ref()
                        .and_then(|l| l.get(i - 1))
                        .map(|x| Tell::PlayAt(o.list.uri.clone(), x.uri.clone())),
                });
                match tell {
                    Some(Some(t)) => {
                        self.accept();
                        self.spotify_tell(|_| t);
                    }
                    Some(None) => {}
                    None => {
                        self.accept();
                        self.spotify_open(i);
                    }
                }
            }
            "close" => {
                if self.spotify.open.borrow().is_some() {
                    self.spotify_close();
                    self.put("Music", "busy", b(false));
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_trial_or_a_test_run_never_hears_the_bus_of_the_user() {
        use lco_desktop::{ENV_SANDBOX_MARKER, ENV_TEST_MODE, env_for};
        let env = |set: &'static [(&str, &str)]| {
            move |k: &str| {
                let v = set.iter().find(|(n, _)| *n == k)?;
                Some(v.1.to_string())
            }
        };
        assert_eq!(hear(&env(&[])), Hear::Session);
        assert_eq!(hear(&env(&[(ENV_TEST_MODE, "1")])), Hear::Nobody);
        // a bus is named, but nothing says that this is a sandbox
        let named = env(&[(ENV_TEST_MODE, "1"), (ENV_BUS, "unix:path=/x")]);
        assert_eq!(hear(&named), Hear::Nobody);
        // the hidden runs: a home of their own and a bus of their own
        let hidden = env(&[
            (ENV_TEST_MODE, "1"),
            (ENV_SANDBOX_MARKER, "/a/fx"),
            ("HOME", "/a/fx/home"),
            (ENV_BUS, "unix:path=/x"),
        ]);
        assert_eq!(hear(&hidden), Hear::Own("unix:path=/x".into()));
        // what a unit test gives: a trial, and nothing set
        assert_eq!(hear(&env_for(true)), Hear::Nobody);
    }
    #[test]
    fn times_and_lists_in_words() {
        assert_eq!(clock(Duration::from_secs(187)), "3:07");
        let l = List {
            uri: String::new(),
            name: "x".into(),
            owner: "Me".into(),
            tracks: 1,
            image: String::new(),
            liked: false,
        };
        assert_eq!(about(&l), "1 song   \u{b7}   Me");
        let mut x = Song {
            uri: String::new(),
            name: "x".into(),
            artist: "Somebody".into(),
            length: Duration::from_secs(61),
            image: String::new(),
        };
        assert_eq!(song_about(&x), "Somebody   \u{b7}   1:01");
        x.artist.clear();
        x.length = Duration::ZERO;
        assert_eq!(song_about(&x), "");
        let mut n = Now {
            title: "A song".into(),
            ..Now::default()
        };
        assert_eq!(song_line(&n), "A song");
        n.artist = "Somebody".into();
        assert_eq!(song_line(&n), "A song   \u{b7}   Somebody");
    }
    #[test]
    fn a_cover_is_square() {
        let d = std::env::temp_dir().join(format!("nxe-cover-{}", std::process::id()));
        std::fs::create_dir_all(&d).expect("a folder");
        let f = d.join("a.png");
        image::RgbImage::new(30, 10).save(&f).expect("a picture");
        let (p, file) = cover(&d, None, &format!("file://{}", f.display()), 8).expect("a cover");
        assert_eq!((p.w, p.h, p.px.len()), (8, 8, 256));
        assert_eq!(file, f);
        // without a net nothing is fetched
        assert!(cover(&d, None, "https://i.scdn.co/image/x", 8).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// 1.49: the tile of a theme of its own is the program, with the song under its name; NXE's is the song.
    #[test]
    fn the_tile_keeps_the_programs_name_in_a_theme_of_its_own() {
        use crate::live::own_theme_tests::{Rig, rig};
        let song = |r: &Rig| {
            r.live.spotify_news(now("Low Tide", false));
            let v = r.live.spotify_tile();
            let of = |k: &str| v.iter().find(|f| f.0 == k).map(|f| f.1.clone());
            let ids = match of("actions") {
                Some(Value::Model(l)) => l.iter().map(|a| text(&field(&a, "label"))).collect(),
                _ => vec![],
            };
            (
                text(&of("label").unwrap()),
                text(&of("detail").unwrap()),
                ids,
            )
        };
        let (label, detail, can) = song(&rig(true));
        assert_eq!(
            (label.as_str(), detail.as_str()),
            ("Spotify", "Low Tide   \u{b7}   The Example Band")
        );
        assert_eq!(can, ["Play", "Next song"]);
        let (label, detail, can) = song(&rig(false));
        assert_eq!((label.as_str(), detail.as_str()), ("Low Tide", "Paused"));
        assert!(can.is_empty());
    }

    /// 1.49: the page under the tile names the song, so no notice says it once more.
    #[test]
    fn no_notice_of_a_song_the_dashboard_shows() {
        use crate::live::own_theme_tests::rig_with;
        let row = "[[channel]]\nid = \"media\"\nlabel = \"Media\"\nitems = [\"spotify\", \"page:gallery\"]\n";
        let r = rig_with(true, row);
        let l = &r.live;
        let told = || match r.get("Toasts", "items") {
            Value::Model(m) => m
                .iter()
                .filter(|t| text(&field(t, "kind")) == "music")
                .count(),
            _ => 0,
        };
        l.go("home", "", "");
        l.channels();
        let media = l.channel_ids().0.iter().position(|c| c == "media");
        l.select(media.expect("the channel") as i64, 0);
        l.front(0);
        l.spotify_news(now("Low Tide", true));
        l.spotify_news(now("Kite", true));
        assert_eq!(told(), 0);
        l.front(1);
        l.spotify_news(now("Lantern Street", true));
        assert_eq!(told(), 1);
    }

    fn now(title: &str, playing: bool) -> News {
        News::Now(Some(Box::new(Now {
            playing,
            track: format!("t:{title}"),
            title: title.into(),
            artist: "The Example Band".into(),
            art: "https://covers.example/1".into(),
            length: Duration::from_secs(100),
            position: Duration::from_secs(25),
            ..Now::default()
        })))
    }

    #[test]
    fn the_guide_has_a_card_of_the_song_and_its_rows_steer_the_player() {
        use crate::live::own_theme_tests::rig;
        let r = rig(true);
        let l = &r.live;
        let cards = || -> Vec<(String, String)> {
            let Value::Model(m) = r.get("GuideMenu", "cards") else {
                return vec![];
            };
            m.iter()
                .map(|c| (text(&field(&c, "kind")), text(&field(&c, "title"))))
                .filter(|c| c.0 == gc::MUSIC)
                .collect()
        };
        let song = |t: &str| vec![(gc::MUSIC.to_string(), t.to_string())];
        l.open_layer("main-menu", "");
        assert!(cards().is_empty(), "no player, no card");
        l.spotify_news(now("Low Tide", true));
        assert_eq!(cards(), song("Low Tide"));
        // its cover comes a moment later, and goes with the song
        let file = r.path("cover.png");
        image::RgbImage::new(8, 8).save(&file).expect("a picture");
        let p = data::Pixels {
            w: 1,
            h: 1,
            px: vec![0; 4],
        };
        l.spotify_cover("https://covers.example/1", BIG, &p, file.clone());
        assert_eq!(l.song_card().unwrap().picture, Some(file.clone()));
        l.spotify_cover("https://covers.example/other", BIG, &p, "/x".into());
        assert_eq!(l.song_card().unwrap().picture, Some(file));
        // the time line goes on, without the card being made again
        let part = || -> Vec<f64> {
            let Value::Model(m) = r.get("GuideMenu", "cards") else {
                return vec![];
            };
            m.iter()
                .filter(|c| text(&field(c, "kind")) == gc::MUSIC)
                .map(|c| num(&field(&c, "progress")))
                .collect()
        };
        assert_eq!(part(), [0.25]);
        let later = l.spotify.now.borrow_mut().take().map(|mut n| {
            n.position = Duration::from_secs(50);
            n
        });
        *l.spotify.now.borrow_mut() = later;
        l.song_tick();
        assert_eq!((cards(), part()), (song("Low Tide"), vec![0.5]));
        // another song begins: the guide shows it, no notice does; once the guide is closed one does
        let told = || -> Vec<String> {
            let Value::Model(m) = r.get("Toasts", "items") else {
                return vec![];
            };
            let l = m.iter().filter(|t| text(&field(t, "kind")) == "music");
            l.map(|t| text(&field(&t, "text"))).collect()
        };
        l.spotify_news(now("Lantern Street", true));
        assert_eq!(cards(), song("Lantern Street"));
        assert!(told().is_empty(), "{:?}", told());
        l.close_layers();
        l.spotify_news(now("Kite", true));
        assert_eq!(told(), ["Kite   \u{b7}   The Example Band"]);
        l.open_layer("main-menu", "");
        assert_eq!(cards(), song("Kite"));
        // a press on it: the guide is still there
        let c = l.song_card().unwrap();
        let words: Vec<_> = c.rows.iter().filter_map(|x| song_word(&x.id)).collect();
        assert_eq!(words, ["toggle", "next", "previous"]);
        for x in &c.rows {
            l.invoke(&x.id, "");
        }
        assert!(l.layers.borrow().iter().any(|l| l.0 == "main-menu"));
        // what is no press on it is left to the others
        assert!(!l.song_press("nav.home"));
        // the next song is on the same card; without a player it goes
        l.spotify_news(now("High Water", false));
        assert_eq!(cards(), song("High Water"));
        l.spotify_news(News::Now(None));
        assert!(cards().is_empty());
    }
}
