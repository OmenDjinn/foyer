//! What is known of a game beside what Lutris says: the same lookups and the same cache the extensions have, with the
//! pages of sources.rs. Everything is asked for and unpacked off the window's thread, and only the newest wish counts.
//! SPDX-License-Identifier: GPL-3.0-only
pub mod beat;
pub mod disk;
pub mod feeds;
pub mod files;
pub mod net;
pub mod news;
pub mod sources;
pub mod trailer;
pub mod tube;
pub mod tune;

use lco_details::Set;
pub use lco_details::text;
use lco_ext::broker::{Transport, UreqTransport};
use lco_ext::cache::{Cache, Lookup};
use lco_ext::metadata::{GameMeta, Options, get_game};
use lco_ext::registry::{FieldRegistry, GameRef, MetadataSource, SourceError};
use slint::{Rgba8Pixel, SharedPixelBuffer};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Condvar, LazyLock, Mutex};

/// A desk with one letter on it: a newer one takes the place of the last, and who works on that is told to stop.
pub struct Desk<J> {
    inner: Arc<Inner<J>>,
}

struct Inner<J> {
    state: Mutex<(Option<(J, Arc<AtomicBool>)>, bool)>,
    /// of the one that is worked on
    cancel: Mutex<Arc<AtomicBool>>,
    wake: Condvar,
}

impl<J: Send + 'static> Desk<J> {
    pub fn new(name: &str, mut work: impl FnMut(J, &AtomicBool) + Send + 'static) -> Desk<J> {
        let inner = Arc::new(Inner {
            state: Mutex::new((None, false)),
            cancel: Mutex::default(),
            wake: Condvar::new(),
        });
        let i = inner.clone();
        std::thread::Builder::new()
            .name(name.into())
            .spawn(move || {
                loop {
                    let (job, stop) = {
                        let mut s = i.state.lock().unwrap_or_else(|e| e.into_inner());
                        loop {
                            if s.1 {
                                return;
                            }
                            if let Some(j) = s.0.take() {
                                break j;
                            }
                            s = i.wake.wait(s).unwrap_or_else(|e| e.into_inner());
                        }
                    };
                    work(job, &stop);
                }
            })
            .map_err(|e| tracing::warn!("{name}: {e}"))
            .ok();
        Desk { inner }
    }
    pub fn put(&self, job: J) {
        let stop = Arc::new(AtomicBool::new(false));
        let mut s = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
        self.stop_with(stop.clone());
        s.0 = Some((job, stop));
        self.inner.wake.notify_one();
    }
    pub fn clear(&self) {
        let mut s = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
        s.0 = None;
        self.stop_with(Arc::default());
    }
    fn stop_with(&self, next: Arc<AtomicBool>) {
        let mut c = self.inner.cancel.lock().unwrap_or_else(|e| e.into_inner());
        c.store(true, SeqCst);
        *c = next;
    }
}

impl<J> Drop for Desk<J> {
    fn drop(&mut self) {
        let mut s = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
        s.1 = true;
        s.0 = None;
        let c = self.inner.cancel.lock().unwrap_or_else(|e| e.into_inner());
        c.store(true, SeqCst);
        self.inner.wake.notify_one();
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Want {
    /// a picture, no larger than this
    Picture { url: String, w: u32, h: u32 },
    /// a video: only the file
    Video { url: String },
    /// the file of the first of these that can be had, for later; nothing is said of it
    Keep { urls: Vec<String> },
}

struct InfoJob {
    game: GameRef,
    network: bool,
}

struct SizeJob {
    place: disk::Place,
    all: Vec<disk::Place>,
}

/// Whether the sound of a game's trailer plays while its theme is not here.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StandIn {
    #[default]
    No,
    /// of a trailer that is known already
    Known,
    /// the stores may be asked for one
    Ask,
}

struct TuneJob {
    game: GameRef,
    place: disk::Place,
    network: bool,
    stand: StandIn,
}

/// the music of every game, one after the other
struct AllJob {
    games: Vec<(GameRef, disk::Place)>,
    network: bool,
    stand: StandIn,
}

/// between two games looked for outside: nobody is asked too often
const BETWEEN: std::time::Duration = std::time::Duration::from_secs(4);

struct FilmJob {
    no: u64,
    url: String,
    network: bool,
}

/// a trailer that did not come is not asked for again so soon
const AGAIN: std::time::Duration = std::time::Duration::from_secs(30 * 60);

struct FilesJob {
    wants: Vec<Want>,
    network: bool,
}

pub enum Said {
    /// `done`: no more will come
    Meta {
        key: String,
        meta: Box<GameMeta>,
        done: bool,
    },
    Live {
        key: String,
        players: Option<u64>,
        news: Vec<news::Item>,
    },
    /// the last word on a game
    Done {
        key: String,
    },
    Size {
        key: String,
        size: Option<disk::Size>,
    },
    Picture {
        url: String,
        size: (u32, u32),
        picture: Option<SharedPixelBuffer<Rgba8Pixel>>,
    },
    Video {
        url: String,
        file: Option<PathBuf>,
    },
    /// the music of a game: a song or a folder of songs
    Tune {
        key: String,
        file: Option<PathBuf>,
    },
    /// the user's keys of IGDB: taken, refused, or nobody could be asked
    Keys(Option<bool>),
}

pub struct Facts {
    info: Desk<InfoJob>,
    size: Desk<SizeJob>,
    files: Desk<FilesJob>,
    film: Desk<FilmJob>,
    tune: Desk<TuneJob>,
    tunes_all: Desk<AllJob>,
    /// the trailer that is being fetched
    filming: Arc<Mutex<(u64, String)>>,
    keys: Desk<()>,
    /// the user lets the Xbox store be asked
    xbox: Arc<AtomicBool>,
    /// a test asks nobody but the stand-ins it names
    may_ask: bool,
    kept: Kept,
}

/// What is kept of a game on this computer, for a worker thread: it reads files, and asks nobody.
#[derive(Clone)]
pub struct Kept {
    known: Shared,
    media: PathBuf,
}

impl Kept {
    /// What the game is about, as its page says it, from what is on the disk; "" when nobody was asked yet.
    pub fn about(&self, game: &GameRef) -> String {
        let meta = self.known.look(game, false, &AtomicBool::new(false));
        let failed = Default::default();
        crate::page::Known {
            meta: &meta,
            players: None,
            size: None,
            failed: &failed,
        }
        .text("short_description")
    }

    /// The newest `most` of its news, each with its picture on the disk, as the game's page shows them.
    pub fn news(&self, game: &GameRef, most: usize) -> Vec<(news::Item, Option<PathBuf>)> {
        let info: &Info = &self.known;
        let meta = info.look(game, false, &AtomicBool::new(false));
        let id = meta.ids.get("steam_appid").and_then(|i| sources::appid(i));
        let mut l = id
            .map(|i| news::news(&info.asker, &info.cache, &i, false))
            .unwrap_or_default();
        if l.is_empty() {
            l = feeds::kept(&info.cache, &game.name);
        }
        l.truncate(most);
        let failed = Default::default();
        let shots = crate::page::Known {
            meta: &meta,
            players: None,
            size: None,
            failed: &failed,
        }
        .shots();
        let have = |url: &str| (!url.is_empty()).then(|| files::have(&self.media, url))?;
        l.into_iter()
            .enumerate()
            .map(|(at, i)| {
                // the papers' own pictures are not taken: one of the game
                let shot = || {
                    let own = crate::page::stand_in(&shots, at).filter(|_| feeds::outside(&i));
                    own.and_then(|u| have(&small(u)))
                };
                let picture = have(&i.image).or_else(shot);
                (i, picture)
            })
            .collect()
    }
}

/// The number Steam knows the game by, when Lutris has it.
fn ids(runner: &str, service: &str, id: &str) -> BTreeMap<String, String> {
    let mut m = BTreeMap::new();
    if (runner == "steam" || service == "steam")
        && let Some(i) = sources::appid(id)
    {
        m.insert("steam_appid".into(), i);
    }
    m
}

/// What is said of a game to others: its name, and its number or name there. Never where it lies.
pub fn game(key: &str, name: &str, slug: &str, runner: &str, service: &str, id: &str) -> GameRef {
    GameRef {
        key: key.into(),
        name: name.into(),
        slug: slug.into(),
        runner: runner.into(),
        installed: true,
        ids: ids(runner, service, id),
        ..GameRef::default()
    }
}

struct Info {
    asker: Arc<sources::Asker>,
    cache: Arc<Cache>,
    reg: FieldRegistry,
    /// the user lets the Xbox store be asked
    xbox: Arc<AtomicBool>,
    /// the version of the part `details` that was used last, with its sources
    now: Mutex<Option<Sources>>,
}

type Sources = (Arc<Set>, Vec<Arc<dyn MetadataSource>>);

/// Opened by the first who needs it, off the window's thread: its cache may have to be cleaned up first.
type Shared = Arc<LazyLock<Info, Box<dyn FnOnce() -> Info + Send>>>;

/// The sound of a game's trailer, for a game whose theme is not here. Without `net`: only when it was taken before.
fn stand_in(
    info: &Shared,
    media: &Path,
    bench: &str,
    net: Option<&net::Net>,
    how: StandIn,
    game: &GameRef,
    stop: &AtomicBool,
) -> Option<PathBuf> {
    if how == StandIn::No {
        return None;
    }
    tune::stood(media, game).or_else(|| {
        let net = net?;
        let m = info.look(game, how == StandIn::Ask, stop);
        if stop.load(SeqCst) {
            return None;
        }
        let made = tune::stand(media, bench, net, game, &crate::page::trailers(&m), stop);
        made.map_err(|e| tracing::info!("the sound of a trailer, {}: {e}", game.name))
            .ok()
    })
}

impl Info {
    /// The pages of the version in use. What another version read is read again when it is looked at the next time; until then it
    /// is shown.
    fn sources(&self) -> Sources {
        let set = Set::current();
        let mut now = self.now.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(n) = now.as_ref().filter(|n| Arc::ptr_eq(&n.0, &set)) {
            return n.clone();
        }
        let (at, t) = (("nxe.details", 1, "version"), sources::now());
        let was = match self.cache.get(at.0, at.1, at.2, "", "", t) {
            Lookup::Fresh(v) | Lookup::Stale(v) => v.as_str().map(str::to_string),
            _ => None,
        };
        if was.as_deref() != Some(&set.version) {
            if was.is_some() {
                for s in &set.sources {
                    self.cache.answers_are_old(&s.id);
                }
            }
            let v = serde_json::json!(set.version);
            let year = 365 * sources::DAY;
            self.cache.put_ok(at.0, at.1, at.2, "", "", &v, year, t);
        }
        let all = sources::all(&set, &self.asker, &self.xbox);
        now.insert((set, all)).clone()
    }
    /// Those that answer soon; of the others what they said before.
    fn quick(&self) -> Vec<Arc<dyn MetadataSource>> {
        let (set, all) = self.sources();
        all.iter().map(|s| sources::unhurried(&set, s)).collect()
    }
    fn look(&self, g: &GameRef, network: bool, stop: &AtomicBool) -> GameMeta {
        self.look_at(&self.sources().1, g, network, stop)
    }
    fn look_at(
        &self,
        sources: &[Arc<dyn MetadataSource>],
        g: &GameRef,
        network: bool,
        stop: &AtomicBool,
    ) -> GameMeta {
        let now = sources::now();
        let opts = Options { network, now };
        let mut m = get_game(sources, &self.cache, &self.reg, g, &[], opts, Some(stop));
        beat::believe(&mut m, now);
        m
    }
    /// The year a game came out: Lutris', else the one the pages told; `ask`: they may be asked when they have not told yet.
    fn year(&self, g: &GameRef, ask: bool, stop: &AtomicBool) -> Option<i32> {
        let of = |m: GameMeta| {
            let d = m.fields.get("release_date")?.value.as_str()?;
            d.get(..4)?.parse().ok()
        };
        g.year
            .or_else(|| of(self.look(g, false, stop)))
            .or_else(|| {
                if !ask {
                    return None;
                }
                // Wikidata may take its time: the others are enough
                of(self.look_at(&self.quick(), g, true, stop))
            })
    }
    /// How many play it and what is new. False when it was told to stop.
    fn live(&self, key: &str, id: &str, stop: &AtomicBool, said: &dyn Fn(Said)) -> bool {
        let tell = |players, news| {
            said(Said::Live {
                key: key.into(),
                players,
                news,
            })
        };
        let players = news::players(&self.asker, &self.cache, id);
        if stop.load(SeqCst) {
            return false;
        }
        tell(players, news::news(&self.asker, &self.cache, id, false));
        let news = news::news(&self.asker, &self.cache, id, true);
        if stop.load(SeqCst) {
            return false;
        }
        tell(players, news);
        true
    }
    /// What others write of it, when the makers' own page has nothing. False when it was told to stop.
    fn press(&self, g: &GameRef, stop: &AtomicBool, said: &dyn Fn(Said)) -> bool {
        let tell = |news: Vec<news::Item>| {
            if !news.is_empty() {
                said(Said::Live {
                    key: g.key.clone(),
                    players: None,
                    news,
                });
            }
        };
        let halt = || stop.load(SeqCst);
        tell(feeds::kept(&self.cache, &g.name));
        let l = feeds::news(&self.asker, &self.cache, &g.name, &halt, &tell);
        if halt() {
            return false;
        }
        tell(l);
        true
    }
    fn work(&self, j: &InfoJob, stop: &AtomicBool, said: &dyn Fn(Said)) {
        let key = || j.game.key.clone();
        let first = self.look(&j.game, false, stop);
        let steam = |m: &GameMeta| m.ids.get("steam_appid").and_then(|i| sources::appid(i));
        let id = steam(&first);
        said(Said::Meta {
            key: key(),
            meta: Box::new(first),
            done: !j.network,
        });
        let old = |i: &str| news::news(&self.asker, &self.cache, i, false);
        let mut news = id.as_deref().map(old).unwrap_or_default();
        if news.is_empty() {
            news = feeds::kept(&self.cache, &j.game.name);
        }
        if id.is_some() || !news.is_empty() {
            said(Said::Live {
                key: key(),
                players: None,
                news,
            });
        }
        if j.network {
            // Wikidata may take its time: what the others know is told before it
            let m = self.look_at(&self.quick(), &j.game, true, stop);
            if stop.load(SeqCst) {
                return;
            }
            let early = steam(&m).or(id);
            said(Said::Meta {
                key: key(),
                meta: Box::new(m),
                done: false,
            });
            if let Some(i) = &early
                && !self.live(&j.game.key, i, stop, said)
            {
                return;
            }
            let m = self.look(&j.game, true, stop);
            if stop.load(SeqCst) {
                return;
            }
            let late = steam(&m);
            said(Said::Meta {
                key: key(),
                meta: Box::new(m),
                done: true,
            });
            if let Some(i) = &late
                && early.as_ref() != Some(i)
                && !self.live(&j.game.key, i, stop, said)
            {
                return;
            }
            let none = late.or(early).is_none_or(|i| old(&i).is_empty());
            if none && !self.press(&j.game, stop, said) {
                return;
            }
        }
        said(Said::Done { key: key() });
    }
}

fn picture(p: &Path, w: u32, h: u32) -> Result<SharedPixelBuffer<Rgba8Pixel>, String> {
    let mut i = crate::heroes::decode(p)?;
    if i.width() > w || i.height() > h {
        i = i.resize(w, h, image::imageops::FilterType::Triangle);
    }
    let i = i.into_rgba8();
    Ok(SharedPixelBuffer::clone_from_slice(
        i.as_raw(),
        i.width(),
        i.height(),
    ))
}

impl Facts {
    /// `said` is called on other threads.
    pub fn new(
        dir: PathBuf,
        roots: disk::Roots,
        keys: PathBuf,
        trial: bool,
        said: impl Fn(Said) + Send + Sync + 'static,
    ) -> Facts {
        let over = lco_ext::host::net_override_from(&|k| std::env::var(k).ok());
        let may_ask = !trial || !over.is_empty();
        // other programs do not know where they would have to ask instead
        let tools = !trial && over.is_empty() || std::env::var_os("NXE_TRAILER_TOOLS").is_some();
        Facts::with(
            dir,
            roots,
            keys,
            Arc::new(UreqTransport::new(over)),
            may_ask,
            tools,
            said,
        )
    }
    fn with(
        dir: PathBuf,
        roots: disk::Roots,
        keys: PathBuf,
        transport: Arc<dyn Transport>,
        may_ask: bool,
        tools: bool,
        said: impl Fn(Said) + Send + Sync + 'static,
    ) -> Facts {
        let said = Arc::new(said);
        let net = Arc::new(net::Net::new(transport));
        let media = dir.join("media");
        let all = media.clone();
        let (n, s, file) = (net.clone(), said.clone(), keys.clone());
        let keys_desk = Desk::new("nxe-facts-keys", move |(), _: &AtomicBool| {
            let Some((id, secret)) = sources::secrets(&file) else {
                return;
            };
            s(Said::Keys(match sources::new_token(&n, &id, &secret) {
                Ok(_) => Some(true),
                Err(SourceError::Unauthorized(_)) => Some(false),
                Err(_) => None,
            }));
        });
        let (n, s) = (net.clone(), said.clone());
        let xbox: Arc<AtomicBool> = Arc::default();
        let store = xbox.clone();
        let known: Shared = Arc::new(LazyLock::new(Box::new(move || {
            let _ = std::fs::create_dir_all(&dir);
            let cache = Cache::open(&dir.join("cache.db")).or_else(|e| {
                tracing::warn!("the facts of games are not kept: {e}");
                Cache::open_memory()
            });
            let cache = Arc::new(cache.expect("a cache in memory"));
            let _ = cache.prune(sources::now());
            Info {
                asker: Arc::new(sources::Asker::new(n, Some(cache.clone()), Some(keys))),
                cache,
                reg: FieldRegistry::new(),
                xbox: store,
                now: Mutex::default(),
            }
        })));
        let i = known.clone();
        let info = Desk::new("nxe-facts", move |j: InfoJob, stop: &AtomicBool| {
            i.work(&j, stop, &*s);
        });
        let (n, s, place, roots2) = (net.clone(), said.clone(), media.clone(), roots.clone());
        let i = known.clone();
        let mut bad: HashMap<String, std::time::Instant> = HashMap::new();
        let mut silent: HashMap<String, std::time::Instant> = HashMap::new();
        let tune = Desk::new("nxe-facts-tune", move |j: TuneJob, stop: &AtomicBool| {
            let key = j.game.key.clone();
            let all = j.network.then_some(&*n);
            let may = |b: &HashMap<String, std::time::Instant>| {
                all.filter(|_| b.get(&key).is_none_or(|t| t.elapsed() > AGAIN))
            };
            let net = may(&bad);
            let file = tune::get(
                &place,
                "tune-made",
                net,
                tools,
                &j.game,
                || i.year(&j.game, j.stand == StandIn::Ask, stop),
                &j.place,
                &roots2,
                stop,
            );
            if stop.load(SeqCst) {
                return;
            }
            // when YouTube rests that is no fault of this game
            if let Err(e) = &file
                && net.is_some()
                && !tube::refusal(e)
            {
                tracing::info!("the music of a game, {}: {e}", j.game.name);
                bad.insert(key.clone(), std::time::Instant::now());
            }
            let file = file.ok().or_else(|| {
                let net = may(&silent).filter(|_| tools);
                let f = stand_in(&i, &place, "tune-made", net, j.stand, &j.game, stop);
                if f.is_none() && net.is_some() && j.stand != StandIn::No {
                    silent.insert(key.clone(), std::time::Instant::now());
                }
                f
            });
            if stop.load(SeqCst) {
                return;
            }
            s(Said::Tune { key, file });
        });
        let (n, s, place, roots3) = (net.clone(), said.clone(), media.clone(), roots.clone());
        let i = known.clone();
        let tunes_all = Desk::new("nxe-facts-tunes", move |j: AllJob, stop: &AtomicBool| {
            tune::prune(&place);
            let net = j.network.then_some(&*n).filter(|_| tools);
            let rest = |d: std::time::Duration| {
                let t = std::time::Instant::now();
                // a pause of hours is not looked at ten times a second
                let nap = if d.as_secs() > 60 { 1000 } else { 100 };
                while t.elapsed() < d && !stop.load(SeqCst) {
                    std::thread::sleep(std::time::Duration::from_millis(nap));
                }
            };
            let tell = |g: GameRef, f: PathBuf| {
                s(Said::Tune {
                    key: g.key,
                    file: Some(f),
                });
            };
            let (all, mut had, mut came, mut missed) = (j.games.len(), 0, 0, 0);
            let mut games = j.games;
            loop {
                // those YouTube was not asked for, or refused
                let mut later = vec![];
                for (game, at) in games {
                    if stop.load(SeqCst) {
                        return;
                    }
                    if let Some(f) = tune::here(&place, &game, &at, &roots3) {
                        had += 1;
                        tell(game, f);
                        continue;
                    }
                    if net.is_some() && !tune::missed(&place, &game) {
                        let file = loop {
                            if tube::left(&place) > 0 {
                                break Err(tube::RESTS.to_string());
                            }
                            let file = tune::get(
                                &place,
                                "tune-all",
                                net,
                                tools,
                                &game,
                                || i.year(&game, j.stand == StandIn::Ask, stop),
                                &at,
                                &roots3,
                                stop,
                            );
                            if stop.load(SeqCst) {
                                return;
                            }
                            rest(BETWEEN);
                            // no network: the same game later, and it is not taken as missing
                            match &file {
                                Err(e) if tune::not_now(e) => {
                                    tracing::info!("game themes wait: {e}");
                                    rest(AGAIN / 6);
                                    if stop.load(SeqCst) {
                                        return;
                                    }
                                }
                                _ => break file,
                            }
                        };
                        match file {
                            Ok(f) => {
                                came += 1;
                                tell(game, f);
                                continue;
                            }
                            Err(e) if tube::refusal(&e) => later.push((game.clone(), at)),
                            Err(e) => {
                                tracing::info!("the music of a game, {}: {e}", game.name);
                                tune::miss(&place, &game);
                                missed += 1;
                            }
                        }
                    }
                    if let Some(f) = stand_in(&i, &place, "tune-all", net, j.stand, &game, stop) {
                        tell(game, f);
                    }
                }
                tracing::info!(
                    "game themes: {all} games, {had} here, {came} found now, {missed} not found, {} wait for YouTube",
                    later.len()
                );
                if later.is_empty() {
                    return;
                }
                loop {
                    let left = tube::left(&place);
                    if left == 0 {
                        break;
                    }
                    rest(std::time::Duration::from_secs(left + 1));
                    if stop.load(SeqCst) {
                        return;
                    }
                }
                games = later;
            }
        });
        let s = said.clone();
        let size = Desk::new("nxe-size", move |j: SizeJob, _: &AtomicBool| {
            s(Said::Size {
                size: disk::size(&j.place, &j.all, &roots),
                key: j.place.key,
            });
        });
        let (n, s, place) = (net.clone(), said.clone(), media.clone());
        let filming: Arc<Mutex<(u64, String)>> = Arc::default();
        let now = filming.clone();
        let mut bad: HashMap<String, std::time::Instant> = HashMap::new();
        let film = Desk::new("nxe-facts-trailer", move |j: FilmJob, stop: &AtomicBool| {
            let net = j.network.then_some(&*n);
            let net = net.filter(|_| bad.get(&j.url).is_none_or(|t| t.elapsed() > AGAIN));
            let file = trailer::get(&place, net, tools, &j.url, stop);
            if stop.load(SeqCst) {
                return;
            }
            if let Err(e) = &file {
                tracing::info!("a trailer, {}: {e}", j.url);
                if net.is_some() && !tube::refusal(e) {
                    bad.insert(j.url.clone(), std::time::Instant::now());
                }
            }
            {
                let mut f = now.lock().unwrap_or_else(|e| e.into_inner());
                if f.0 == j.no {
                    f.1.clear();
                }
            }
            s(Said::Video {
                url: j.url,
                file: file.ok(),
            });
        });
        let s = said.clone();
        let mut pruned = false;
        let files = Desk::new("nxe-facts-files", move |j: FilesJob, stop: &AtomicBool| {
            if !pruned {
                files::prune(&media);
                pruned = true;
            }
            let net = j.network.then_some(&*net);
            for w in j.wants {
                if stop.load(SeqCst) {
                    return;
                }
                s(match w {
                    Want::Picture { url, w, h } => {
                        let made = files::get(&media, net, "screenshot", &url)
                            .and_then(|p| picture(&p, w, h))
                            .map_err(|e| tracing::debug!("a picture of a game: {e}"));
                        Said::Picture {
                            url,
                            size: (w, h),
                            picture: made.ok(),
                        }
                    }
                    Want::Keep { urls } => {
                        for url in urls {
                            if stop.load(SeqCst) {
                                return;
                            }
                            match files::get(&media, net, "screenshot", &url) {
                                Ok(_) => break,
                                Err(e) => tracing::debug!("a picture of a game for later: {e}"),
                            }
                        }
                        continue;
                    }
                    // it has a desk of its own
                    Want::Video { .. } => continue,
                });
            }
        });
        Facts {
            info,
            size,
            files,
            film,
            tune,
            tunes_all,
            filming,
            keys: keys_desk,
            xbox,
            may_ask,
            kept: Kept { known, media: all },
        }
    }
    /// What is kept of a game, to be read on another thread.
    pub fn kept(&self) -> Kept {
        self.kept.clone()
    }
    /// All of a game; `online`: the user allows the pages to be asked.
    pub fn ask(&self, game: GameRef, place: disk::Place, all: Vec<disk::Place>, online: bool) {
        self.info.put(InfoJob {
            game,
            network: online && self.may_ask,
        });
        self.size.put(SizeJob { place, all });
    }
    /// Whether the Xbox store may be asked for the trailers of games Steam does not have. Off until this says so.
    pub fn xbox(&self, on: bool) {
        self.xbox.store(on, SeqCst);
    }
    /// What the disk has of a game. Nobody is asked.
    pub fn look(&self, game: GameRef) {
        self.info.put(InfoJob {
            game,
            network: false,
        });
    }
    /// The pictures and videos that are missing, the ones that matter most first. They take the place of those asked for before.
    pub fn fetch(&self, wants: Vec<Want>, online: bool) {
        let network = online && self.may_ask;
        let (films, wants): (Vec<_>, Vec<_>) = wants
            .into_iter()
            .partition(|w| matches!(w, Want::Video { .. }));
        if let Some(Want::Video { url }) = films.into_iter().next() {
            let mut f = self.filming.lock().unwrap_or_else(|e| e.into_inner());
            // it takes its time, and is not begun anew
            if f.1 != url {
                *f = (f.0 + 1, url.clone());
                let no = f.0;
                drop(f);
                self.film.put(FilmJob { no, url, network });
            }
        }
        if !wants.is_empty() {
            self.files.put(FilesJob { wants, network });
        }
    }
    /// The music of a game; `online`: it may be looked for outside; `stand`: what plays when there is none. The game
    /// before it is no longer looked after.
    pub fn tune(&self, game: GameRef, place: disk::Place, online: bool, stand: StandIn) {
        let network = online && self.may_ask;
        self.tune.put(TuneJob {
            game,
            place,
            network,
            stand,
        });
    }
    /// The music of all these games, the ones that are not here yet looked for outside when `online`, one by one in the
    /// background. It takes the place of the list given before.
    pub fn tunes_all(&self, games: Vec<(GameRef, disk::Place)>, online: bool, stand: StandIn) {
        let network = online && self.may_ask;
        self.tunes_all.put(AllJob {
            games,
            network,
            stand,
        });
    }
    /// The music of all games is no longer looked for: a game runs, or the user turned it off.
    pub fn tunes_all_stop(&self) {
        self.tunes_all.clear();
    }
    /// Whether IGDB takes the user's keys. False when nobody may be asked.
    pub fn check_keys(&self, online: bool) -> bool {
        let may = online && self.may_ask;
        if may {
            self.keys.put(());
        }
        may
    }
    /// The page was left.
    pub fn stop(&self) {
        self.info.clear();
        self.size.clear();
        self.files.clear();
        self.film.clear();
        self.filming
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .1
            .clear();
    }
}

/// The address of the largest version of a screenshot: on Steam the picture as it was given, often 4K.
pub fn large(url: &str) -> String {
    match url.starts_with("https://shared.akamai.steamstatic.com/store_item_assets/") {
        true => url.replacen(".1920x1080.", ".", 1),
        false => url.to_string(),
    }
}

/// The address of a smaller version of a screenshot.
pub fn small(url: &str) -> String {
    url.replace(".1920x1080.", ".600x338.")
        .replace("/t_720p/", "/t_screenshot_med/")
        .replace("/t_1080p/", "/t_screenshot_med/")
}

#[cfg(test)]
#[path = "facts_tests.rs"]
mod tests;
