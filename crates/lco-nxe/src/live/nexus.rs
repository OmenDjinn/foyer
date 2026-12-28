//! Nexus Mods (Theme API 1.31 `Nexus`): the pages Browse, Mod and Files for one game, the key and whose it is, the match
//! of a library game to a Nexus page (asked once, kept), the Settings page "nexus", the System blade, and the hand-off of a
//! download to the queue (1.30) or of a page to the browser. The requests are `lco_media::nexus`'s and the words
//! `lco_core::nexus`'s; this file keeps the state and decides. Three worker threads keep the UI thread free: the API
//! one holds the client and the key, the pictures one fetches and scales tiles, the keyring one reads and writes the key
//! (a locked wallet may hold it for a while). Nothing here ever puts the key in a log line, a toast or an address.
//! SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_core::downloads as dl;
use lco_core::nexus as nx;
use lco_ext::broker::UreqTransport;
use lco_ext::registry::SourceError;
use lco_ext::secrets::SecretStore;
use lco_media::facts::{files, net::Net};
use lco_media::nexus::{
    Account, CannedWire, Client, FileList, FileRow, Game, Links, LiveWire, ModPage, ModRow, Page,
    Query, Wire, best_match,
};
use lco_services::downloads::{AddRequest, Cmd};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, mpsc};
use std::time::Instant;

/// Pictures are asked for this many rows around the one in front; farther ones are let go.
const NEAR: usize = 16;
/// A list tile's picture and the big one of the Mod page (the site's are 16:9).
const TILE: (u32, u32) = (240, 135);
const BIG: (u32, u32) = (640, 360);
/// A picture wider or taller than this is not decoded (a decode is of the whole image before the scale).
const PICTURE_MOST: u32 = 4096;
/// The pictures folder's cap: the oldest go past it.
const ART_MOST: u64 = 150 << 20;
/// 1.33: an extension's call waits for the keyring at most this long (the bridge gives up then) and at most this many wait.
const EXT_WAIT: Duration = Duration::from_secs(40);
const EXT_PENDING_MOST: usize = 16;
/// The same nxm link again within this long is one press of the site's button.
const NXM_AGAIN: Duration = Duration::from_secs(5);
/// An endorsement made from here counts as the site's state for this long (its own answer lags by a cache).
const ENDORSED_FRESH: Duration = Duration::from_secs(600);
/// The canned answers of a trial run (the picture net): a folder of files, see `lco_media::nexus::CannedWire`.
const CANNED_ENV: &str = "LCO_NEXUS_CANNED";
/// The submenu's prefix (Start on the Browse page).
pub(super) const MENU: &str = "nexus:";
/// How long the keyring worker waits for the store to come up before it reads the key.
const KEYRING_WAIT: Duration = Duration::from_secs(4);
/// The orders Y turns through on the Search tab.
const SORTS: [(&str, &str, &str); 4] = [
    ("downloads", "desc", "Most downloaded first"),
    ("endorsements", "desc", "Most endorsed first"),
    ("new", "desc", "Newest first"),
    ("updated", "desc", "Last updated first"),
];
const NO_KEY: &str = "Files need an API key: Settings \u{2192} Nexus Mods.";
const NOT_MATCHED: &str = "This game has not been found on Nexus Mods yet.";
const NO_GAME: &str = "Open the page of a game that has a mod manager and choose Mods. Its mods are then listed here.";
const NO_WORKER: &str = "Nexus Mods is not available in this run.";
/// a download whose link has run out, of somebody who has to press the site's button for a new one
const SITE_AGAIN: &str = "its link has expired; trying again opens the site for a new one";

/// The API worker's jobs: the client and the key live on its thread.
enum ApiJob {
    /// the key the keyring gave (None: none); the client uses it from here on
    UseKey(Option<String>),
    /// whose key it is
    Account,
    Games {
        key: String,
        name: String,
    },
    List {
        round: u64,
        domain: String,
        tab: nx::Tab,
        query: String,
        sort: Option<(&'static str, &'static str)>,
        adult: bool,
        cursor: Option<String>,
    },
    Mod {
        round: u64,
        domain: String,
        game_id: String,
        row: ModRow,
    },
    Files {
        round: u64,
        mod_id: String,
    },
    Link {
        domain: String,
        file: FileRow,
        mod_game_id: String,
        mod_name: String,
        game_name: String,
        art: String,
    },
    /// 1.32: a free member's link, with the site's download key from the `nxm://` link the page fired
    FreeLink {
        link: nx::NxmLink,
        file_name: String,
        mod_name: String,
        game_name: String,
        art: String,
    },
    /// a download of the queue needs a new link: the old one ran out, or was refused
    LinkAgain {
        id: String,
        domain: String,
        file_id: String,
    },
    /// 1.32: the site's endorsement state of the mod in front (the Mod page's round)
    Endorsement {
        round: u64,
        domain: String,
        game_id: String,
    },
    /// 1.32: endorse the mod
    Endorse {
        domain: String,
        game_id: String,
        version: String,
    },
    /// 1.33 (extension protocol 1.2): a `host.nexus.*` call for an extension, answered on its own channel
    Ext {
        what: String,
        p: ext_bridge::NexusParams,
        reply: mpsc::SyncSender<Result<serde_json::Value, lco_ext::host::WorkError>>,
    },
}

/// The pictures worker's jobs. `key` is the cache key (the mod's page number, "big:" + it for the Mod page's picture).
struct PicJob {
    key: String,
    url: String,
    big: bool,
}

/// The keyring worker's jobs.
enum KeyJob {
    Read,
    /// keep (Some) or drop (None)
    Write(Option<String>),
}

enum Done {
    KeyRead(Result<Option<String>, String>),
    /// Ok(true): kept; Ok(false): removed
    KeySet(Result<bool, String>),
    Account {
        has_key: bool,
        result: Result<Option<Account>, String>,
    },
    Games(String, String, Result<Vec<Game>, String>),
    List(u64, bool, Result<Page, String>),
    Mod(u64, Result<ModPage, String>),
    Files(u64, Result<FileList, String>),
    Link {
        domain: String,
        mod_game_id: String,
        file_game_id: String,
        /// the name for the queue; "" lets the engine name the file
        name: String,
        mod_name: String,
        game_name: String,
        art: String,
        /// a free member's download: the browser that fired the link is closed once the queue has it
        free: bool,
        result: Result<Links, String>,
    },
    /// Err: why, and whether it is worth asking again
    LinkAgain(String, Result<Links, (String, bool)>),
    Picture(String, bool, Result<data::Pixels, String>),
    Endorsement(u64, Result<String, String>),
    Endorsed {
        domain: String,
        game_id: String,
        result: Result<(), String>,
    },
}

struct Workers {
    api: mpsc::Sender<ApiJob>,
    pics: mpsc::Sender<PicJob>,
    /// None in a trial run and when the answers are canned: the keyring is never touched then
    keys: Option<mpsc::Sender<KeyJob>>,
}

/// The game a page is about and the candidates the last lookup found for it.
#[derive(Default)]
struct Asked {
    key: String,
    name: String,
    games: Vec<Game>,
    /// the candidate the question is about
    at: usize,
}

#[derive(Default)]
pub(super) struct Nexus {
    workers: OnceCell<Option<Workers>>,
    /// request rounds, one per page: a late answer of an older round is dropped (and only that page's flags move)
    list_round: Cell<u64>,
    mod_round: Cell<u64>,
    files_round: Cell<u64>,
    /// "" until opened; "browse" | "mod" | "files"
    pub(super) page: RefCell<String>,
    /// the library game the pages are about ("" = none or a walk's)
    key: RefCell<String>,
    domain: RefCell<String>,
    game_name: RefCell<String>,
    pub(super) tab: Cell<i32>,
    query: RefCell<String>,
    /// the Search tab's order, an index into `SORTS`
    sort: Cell<usize>,
    rows: RefCell<Vec<ModRow>>,
    model: RefCell<Option<Rc<VecModel<Value>>>>,
    next: RefCell<Option<String>>,
    total: Cell<Option<u64>>,
    cursor: Cell<i32>,
    loading: Cell<bool>,
    loading_more: Cell<bool>,
    failed: RefCell<String>,
    /// a list was asked for at least once for this game and tab
    asked_list: Cell<bool>,
    modp: RefCell<Option<ModPage>>,
    /// the list row the Mod page was opened from (its words stand in until the page comes)
    mod_row: RefCell<Option<ModRow>>,
    mod_loading: Cell<bool>,
    mod_failed: RefCell<String>,
    files: RefCell<Vec<FileRow>>,
    /// the rows of the Files page: the file's index, None for a head
    file_rows: RefCell<Vec<Option<usize>>>,
    file_cursor: Cell<i32>,
    files_loading: Cell<bool>,
    files_failed: RefCell<String>,
    /// the site asked to wait before every file was fetched
    files_partial: Cell<bool>,
    account: RefCell<Option<Account>>,
    has_key: Cell<bool>,
    account_trouble: RefCell<String>,
    /// the workers answered about the key once
    account_known: Cell<bool>,
    account_asked: Cell<bool>,
    /// a key on its way to the keyring: the API worker takes it once the keyring has it
    pending_key: RefCell<Option<String>>,
    pics: RefCell<HashMap<String, Image>>,
    waiting: RefCell<HashSet<String>>,
    /// pictures that could not be had: not asked for again until the list is reset
    pics_failed: RefCell<HashSet<String>>,
    /// the Mod page's big picture: (the mod's page number, the picture)
    big: RefCell<Option<(String, Image)>>,
    asked: RefCell<Option<Asked>>,
    /// 1.33: `host.nexus.*` calls of extensions that came before the keyring answered about the key, with when they
    /// came (sent to the worker then, or answered; at most `EXT_PENDING_MOST`, none older than the bridge waits)
    ext_pending: RefCell<Vec<(Instant, ApiJob)>>,
    /// the candidates the last lookup found, with the library game they were found for (Start: another game)
    candidates: RefCell<(String, Vec<Game>)>,
    /// a page the browser opens at its start (the free member's download)
    pub(super) open_url: RefCell<Option<String>>,
    /// file versions put in the queue this session: their game-scoped id -> the word on the row
    queued: RefCell<HashMap<String, &'static str>>,
    /// file versions whose link is being asked
    linking: RefCell<HashSet<String>>,
    /// 1.32: the site's endorsement state of the mod in front: (domain, page number, "Endorsed" | "Abstained" |
    /// "Undecided" | "")
    endorse: RefCell<Option<(String, String, String)>>,
    endorsing: Cell<bool>,
    /// 1.32: mods endorsed from here ("domain/mod") and when: the site's answer lags by its cache for a while
    endorsed_here: RefCell<HashMap<String, Instant>>,
    /// 1.32: when the mod in front was downloaded here (unix seconds), as the config remembers it; read once per Mod page
    mod_downloaded: Cell<Option<i64>>,
    /// downloads of the queue a new link was asked for
    relinking: RefCell<HashSet<String>>,
    /// the download that was tried again before anybody knew whose account it is
    retried: RefCell<Option<String>>,
    /// a press of the site's button that came before the key was read; never logged
    nxm_held: RefCell<Option<String>>,
    /// 1.32: a fingerprint of the last nxm link taken and when (the link itself is not kept)
    nxm_last: RefCell<Option<(u64, Instant)>>,
}

/// A wire for a trial run with no canned answers: every request says so.
struct NoWire;

impl Wire for NoWire {
    fn call(
        &self,
        _method: &str,
        _url: &str,
        _headers: &[(&str, &str)],
        _body: Option<&str>,
    ) -> Result<serde_json::Value, SourceError> {
        Err(SourceError::Unavailable("no network in a trial run".into()))
    }
}

/// Where the pictures are kept: beside the apps' data, in a folder of their own (pruned at the start and every so often).
fn art_dir() -> PathBuf {
    lco_core::apps::apps_dir()
        .and_then(|d| d.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
                .join(".local/share/lutris-console")
        })
        .join("nexus-art")
}

/// The site's trouble in the console's words.
fn words(e: &SourceError, has_key: bool) -> String {
    match e {
        SourceError::NotFound => "Nexus Mods has no such page.".into(),
        SourceError::Unauthorized(_) if !has_key => "Nexus Mods asks for an API key.".into(),
        SourceError::Unauthorized(_) => "The key was refused by Nexus Mods.".into(),
        SourceError::RateLimited(Some(s)) => format!("Nexus Mods asks to wait {s} s."),
        SourceError::RateLimited(None) => "Nexus Mods asks to wait a while.".into(),
        SourceError::Unavailable(w) => format!("Nexus Mods did not answer ({w})."),
        SourceError::Denied(w) => format!("The address is not allowed ({w})."),
        SourceError::Crashed(w) | SourceError::Other(w) => w.clone(),
        SourceError::Cancelled => "The request was stopped.".into(),
    }
}

/// Why there is no new link for a download, as its row says it.
fn link_words(e: &SourceError) -> String {
    match e {
        SourceError::NotFound => "the file is not on Nexus Mods any more".into(),
        SourceError::Unauthorized(_) => SITE_AGAIN.into(),
        SourceError::RateLimited(_) => "Nexus Mods is too busy".into(),
        _ => "Nexus Mods did not answer".into(),
    }
}

/// Until when a link works (unix seconds): what the site says, else a little less than the four hours it gives.
fn works_until(said: &str, now: i64) -> i64 {
    nx::parse_time(said)
        .filter(|t| *t > now + 60)
        .unwrap_or(now + 3 * 3600 + 1800)
}

/// A picture, scaled to `size`. `local_ok`: a `file://` address is read from disk (the canned answers of a trial); a live
/// answer's addresses go through the console's net and its allowlist only.
fn picture(
    dir: &Path,
    net: Option<&Net>,
    at: &str,
    size: (u32, u32),
    local_ok: bool,
) -> Result<data::Pixels, String> {
    let file = match at.strip_prefix("file://") {
        Some(p) if local_ok => PathBuf::from(p),
        Some(_) => return Err("a local address in a live answer".into()),
        None => files::get(dir, net, "screenshot", at)?,
    };
    let (w, h) = image::ImageReader::open(&file)
        .map_err(|e| e.to_string())?
        .with_guessed_format()
        .map_err(|e| e.to_string())?
        .into_dimensions()
        .map_err(|e| e.to_string())?;
    if w > PICTURE_MOST || h > PICTURE_MOST {
        return Err(format!("picture too large ({w}x{h})"));
    }
    let i = lco_media::heroes::decode(&file)?
        .resize_to_fill(size.0, size.1, image::imageops::FilterType::Triangle)
        .into_rgba8();
    Ok(data::Pixels {
        w: i.width(),
        h: i.height(),
        px: i.into_raw(),
    })
}

/// The key as the store has it; Err when the store cannot be asked.
fn read_key(store: &dyn SecretStore) -> Result<Option<String>, String> {
    let until = Instant::now() + KEYRING_WAIT;
    while !store.available() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(100));
    }
    if !store.available() {
        return Err("The keyring is not available: the key could not be read.".into());
    }
    store
        .get(nx::KEY_NS, nx::KEY_NAME)
        .map_err(|e| format!("The keyring did not answer: {e}"))
}

/// The API worker: the client and the key live here, off the UI thread.
fn api_worker(rx: mpsc::Receiver<ApiJob>, canned: Option<PathBuf>, live: bool) {
    let over = lco_ext::host::net_override_from(&|k| std::env::var(k).ok());
    let mut client = match &canned {
        Some(dir) => {
            let mut c = Client::new(Arc::new(CannedWire::new(dir)));
            c.set_key(Some("canned"));
            c
        }
        None if live => Client::new(Arc::new(LiveWire(Net::new(Arc::new(UreqTransport::new(
            over,
        )))))),
        None => Client::new(Arc::new(NoWire)),
    };
    let account = |client: &Client| -> Done {
        if !client.has_key() {
            return Done::Account {
                has_key: false,
                result: Ok(None),
            };
        }
        Done::Account {
            has_key: true,
            result: client.account().map(Some).map_err(|e| words(&e, true)),
        }
    };
    for j in rx {
        match j {
            ApiJob::UseKey(k) => client.set_key(k.as_deref()),
            ApiJob::Account => {
                let d = account(&client);
                post(move |l| l.nexus_done(d));
            }
            ApiJob::Games { key, name } => {
                let r = client
                    .find_games(&name)
                    .map_err(|e| words(&e, client.has_key()));
                post(move |l| l.nexus_done(Done::Games(key, name, r)));
            }
            ApiJob::List {
                round,
                domain,
                tab,
                query,
                sort,
                adult,
                cursor,
            } => {
                let append = cursor.is_some();
                let r = if tab == nx::Tab::Trending {
                    // the site's own feed; it leaves adult and unpublished mods out by itself
                    client.trending(&domain).map(|mods| Page {
                        total: Some(mods.len() as u64),
                        mods,
                        next: None,
                    })
                } else {
                    client.search(&Query {
                        domain,
                        text: query,
                        sort,
                        adult,
                        cursor,
                    })
                };
                let r = r.map_err(|e| words(&e, client.has_key()));
                post(move |l| l.nexus_done(Done::List(round, append, r)));
            }
            ApiJob::Mod {
                round,
                domain,
                game_id,
                row,
            } => {
                let r = client
                    .mod_page(&domain, &game_id)
                    .map(|mut p| {
                        p.fill_from(&row);
                        p
                    })
                    .map_err(|e| words(&e, client.has_key()));
                post(move |l| l.nexus_done(Done::Mod(round, r)));
            }
            ApiJob::Files { round, mod_id } => {
                let r = client
                    .files(&mod_id)
                    .map_err(|e| words(&e, client.has_key()));
                post(move |l| l.nexus_done(Done::Files(round, r)));
            }
            ApiJob::Link {
                domain,
                file,
                mod_game_id,
                mod_name,
                game_name,
                art,
            } => {
                let result = client
                    .download_links(&domain, &file.game_id)
                    .map_err(|e| match e {
                        SourceError::Unauthorized(_) => {
                            "Nexus Mods refused the link (the key, or a membership that is not Premium)."
                                .to_string()
                        }
                        e => words(&e, client.has_key()),
                    });
                let name = [file.name.as_str(), file.file_name.as_str()]
                    .into_iter()
                    .find(|n| !n.trim().is_empty())
                    .unwrap_or("Nexus Mods file")
                    .to_string();
                post(move |l| {
                    l.nexus_done(Done::Link {
                        domain,
                        mod_game_id,
                        file_game_id: file.game_id,
                        name,
                        mod_name,
                        game_name,
                        art,
                        free: false,
                        result,
                    })
                });
            }
            ApiJob::FreeLink {
                link,
                file_name,
                mod_name,
                game_name,
                art,
            } => {
                let expires = link.expires.to_string();
                let result = client
                    .download_links_with(&link.domain, &link.file_id, Some((&link.key, &expires)))
                    .map_err(|e| words(&e, client.has_key()));
                post(move |l| {
                    l.nexus_done(Done::Link {
                        domain: link.domain,
                        mod_game_id: link.mod_id,
                        file_game_id: link.file_id,
                        name: file_name,
                        mod_name,
                        game_name,
                        art,
                        free: true,
                        result,
                    })
                });
            }
            ApiJob::LinkAgain {
                id,
                domain,
                file_id,
            } => {
                let r = client.download_links(&domain, &file_id).map_err(|e| {
                    let later = match &e {
                        // a "no" of the site stays one; no answer at all may be the line
                        SourceError::Unavailable(w) => !w.starts_with("answer 4"),
                        e => matches!(e, SourceError::RateLimited(_)),
                    };
                    (link_words(&e), later)
                });
                post(move |l| l.nexus_done(Done::LinkAgain(id, r)));
            }
            ApiJob::Ext { what, p, reply } => {
                let has_key = client.has_key();
                let r = ext_bridge::nexus_call(&client, &what, &p).map_err(|e| match e {
                    // the site's wait goes through as -32003 with the seconds, so the extension can back off
                    SourceError::RateLimited(after) => {
                        lco_ext::host::WorkError::RateLimited(after, words(&e, has_key))
                    }
                    _ => lco_ext::host::WorkError::Unavailable(words(&e, has_key)),
                });
                let _ = reply.send(r);
            }
            ApiJob::Endorsement {
                round,
                domain,
                game_id,
            } => {
                let r = client
                    .endorsement(&domain, &game_id)
                    .map_err(|e| words(&e, client.has_key()));
                post(move |l| l.nexus_done(Done::Endorsement(round, r)));
            }
            ApiJob::Endorse {
                domain,
                game_id,
                version,
            } => {
                let result = client
                    .endorse(&domain, &game_id, &version)
                    .map_err(|e| words(&e, client.has_key()));
                post(move |l| {
                    l.nexus_done(Done::Endorsed {
                        domain,
                        game_id,
                        result,
                    })
                });
            }
        }
    }
}

/// The file of a mod's picture that was shown before. Nothing is fetched.
pub(super) fn kept_picture(url: &str) -> Option<PathBuf> {
    files::get(&art_dir(), None, "screenshot", url).ok()
}

/// The pictures worker: fetches (or reads) and scales, one at a time, off the UI thread.
fn pic_worker(rx: mpsc::Receiver<PicJob>, net: Option<Net>, art: PathBuf, local_ok: bool) {
    files::prune_to(&art, ART_MOST);
    let mut count = 0u32;
    for PicJob { key, url, big } in rx {
        let r = picture(
            &art,
            net.as_ref(),
            &url,
            if big { BIG } else { TILE },
            local_ok,
        );
        post(move |l| l.nexus_done(Done::Picture(key, big, r)));
        count += 1;
        if count % 50 == 0 {
            files::prune_to(&art, ART_MOST);
        }
    }
}

/// The keyring worker: the only place the key is read or written; a locked wallet holds this thread, not the console.
fn key_worker(rx: mpsc::Receiver<KeyJob>, store: Arc<dyn SecretStore>) {
    for j in rx {
        match j {
            KeyJob::Read => {
                let r = read_key(store.as_ref());
                post(move |l| l.nexus_done(Done::KeyRead(r)));
            }
            KeyJob::Write(Some(k)) => {
                let r = store
                    .set(nx::KEY_NS, nx::KEY_NAME, &k)
                    .map(|()| true)
                    .map_err(|e| format!("The key could not be kept in the keyring: {e}"));
                post(move |l| l.nexus_done(Done::KeySet(r)));
            }
            KeyJob::Write(None) => {
                // a key that was never kept: nothing to remove
                if let Err(e) = store.delete(nx::KEY_NS, nx::KEY_NAME) {
                    tracing::debug!("nexus: key delete: {e}");
                }
                post(move |l| l.nexus_done(Done::KeySet(Ok(false))));
            }
        }
    }
}

/// A game's mapping as the config keeps it: "domain\tname".
fn split_mapping(v: &str) -> Option<(String, String)> {
    let (d, n) = v.split_once('\t')?;
    (!d.is_empty()).then(|| (d.to_string(), n.to_string()))
}

impl Live {
    /// The three workers, started once. None when a thread could not be started.
    fn nexus_workers(&self) -> Option<&Workers> {
        self.nexus
            .workers
            .get_or_init(|| {
                let canned = std::env::var_os(CANNED_ENV)
                    .map(PathBuf::from)
                    .filter(|p| p.is_dir());
                let over = lco_ext::host::net_override_from(&|k| std::env::var(k).ok());
                let live = canned.is_none() && (!self.trial || !over.is_empty());
                let local_ok = canned.is_some() || self.trial;
                let art = art_dir();
                let _ = std::fs::create_dir_all(&art);
                let (api_tx, api_rx) = mpsc::channel::<ApiJob>();
                let (pic_tx, pic_rx) = mpsc::channel::<PicJob>();
                let spawn = |name: &str, f: Box<dyn FnOnce() + Send>| {
                    std::thread::Builder::new()
                        .name(name.into())
                        .spawn(f)
                        .map_err(|e| tracing::warn!("nexus: no {name} worker: {e}"))
                        .is_ok()
                };
                let canned2 = canned.clone();
                if !spawn(
                    "nxe-nexus",
                    Box::new(move || api_worker(api_rx, canned2, live)),
                ) {
                    return None;
                }
                let pics_net = live.then(|| Net::new(Arc::new(UreqTransport::new(over))));
                if !spawn(
                    "nxe-nexus-pics",
                    Box::new(move || pic_worker(pic_rx, pics_net, art, local_ok)),
                ) {
                    return None;
                }
                // a trial never touches the user's keyring
                let keys = (!self.trial && canned.is_none()).then(|| {
                    let (key_tx, key_rx) = mpsc::channel::<KeyJob>();
                    let store: Arc<dyn SecretStore> =
                        lco_ext::secret_service::SecretServiceStore::session();
                    spawn(
                        "nxe-nexus-keys",
                        Box::new(move || key_worker(key_rx, store)),
                    )
                    .then_some(key_tx)
                });
                Some(Workers {
                    api: api_tx,
                    pics: pic_tx,
                    keys: keys.flatten(),
                })
            })
            .as_ref()
    }
    /// A job for the API worker; false when there is none (the caller then shows the trouble).
    fn nexus_api(&self, j: ApiJob) -> bool {
        self.nexus_workers().is_some_and(|w| w.api.send(j).is_ok())
    }
    /// 1.33 (extension protocol 1.2): a `host.nexus.*` call for an extension, checked by `ext_bridge`: to the API worker,
    /// or kept until the keyring has answered about the key (the first use), so the first call does not fail for want of
    /// a key that is there. The worker answers on `reply`; a reply that is dropped tells the bridge "not available".
    pub(super) fn nexus_ext_call(
        self: &Rc<Live>,
        what: String,
        p: ext_bridge::NexusParams,
        reply: mpsc::SyncSender<Result<serde_json::Value, lco_ext::host::WorkError>>,
    ) -> Result<(), lco_ext::host::WorkError> {
        self.nexus_account_ask();
        let j = ApiJob::Ext { what, p, reply };
        if !self.nexus.account_known.get() {
            let mut q = self.nexus.ext_pending.borrow_mut();
            q.retain(|(t, _)| t.elapsed() < EXT_WAIT);
            if q.len() >= EXT_PENDING_MOST {
                return Err(lco_ext::host::WorkError::Unavailable(
                    "the console is still checking its Nexus Mods key: ask again in a moment"
                        .into(),
                ));
            }
            q.push((Instant::now(), j));
            return Ok(());
        }
        if self.nexus_api(j) {
            Ok(())
        } else {
            Err(lco_ext::host::WorkError::Unavailable(NO_WORKER.into()))
        }
    }
    /// 1.33: the extensions' calls that waited for the keyring: to the worker now that the key is known (`why` None),
    /// else answered with the trouble (the bridge is told at once instead of waiting its 40 s). A call older than the
    /// bridge waits is dropped: nobody listens any more.
    fn nexus_ext_flush(&self, why: Option<&str>) {
        let pending: Vec<(Instant, ApiJob)> =
            std::mem::take(&mut *self.nexus.ext_pending.borrow_mut());
        for (t, j) in pending {
            if t.elapsed() >= EXT_WAIT {
                continue;
            }
            match why {
                None => match j {
                    ApiJob::LinkAgain { id, .. } if self.nexus_is_free() => {
                        let r = Err((SITE_AGAIN.to_string(), false));
                        post(move |l| l.nexus_done(Done::LinkAgain(id, r)));
                    }
                    j => {
                        let _ = self.nexus_api(j);
                    }
                },
                Some(w) => {
                    if let ApiJob::Ext { reply, .. } = j {
                        let _ = reply.send(Err(lco_ext::host::WorkError::Unavailable(w.into())));
                    } else if let ApiJob::LinkAgain { id, .. } = j {
                        let r = Err((w.to_string(), false));
                        post(move |l| l.nexus_done(Done::LinkAgain(id, r)));
                    }
                }
            }
        }
        // and the press of the site's button
        if let Some(url) = self.nexus.nxm_held.borrow_mut().take() {
            post(move |l| l.nexus_nxm(url));
        }
    }
    fn nexus_pic(&self, j: PicJob) -> bool {
        self.nexus_workers().is_some_and(|w| w.pics.send(j).is_ok())
    }
    /// Whose key it is, asked once (and again after the key changes): the keyring first, then the site.
    fn nexus_account_ask(&self) {
        if self.nexus.account_asked.replace(true) {
            return;
        }
        let keys = self.nexus_workers().and_then(|w| w.keys.clone());
        let sent = match keys {
            Some(k) => k.send(KeyJob::Read).is_ok(),
            None => self.nexus_api(ApiJob::Account),
        };
        if !sent {
            self.nexus.account_known.set(true);
            *self.nexus.account_trouble.borrow_mut() = NO_WORKER.into();
            self.nexus_ext_flush(Some(NO_WORKER));
        }
    }
    /// The Settings page "nexus" is the form in front.
    fn nexus_form_shown(&self) -> bool {
        self.top().route == "settings" && self.form_now().0 == "nexus"
    }
    fn nexus_now(&self) -> i64 {
        lco_base::clock::now()
    }
    pub(super) fn nexus_adult(&self) -> bool {
        self.shared.share_config().nexus_adult
    }
    /// The game's page on Nexus Mods as the config keeps it (asked and confirmed once).
    pub(super) fn nexus_mapping(&self, key: &str) -> Option<(String, String)> {
        self.shared
            .share_config()
            .nexus_games
            .get(key)
            .and_then(|v| split_mapping(v))
    }

    /// The library game a Nexus game stands for: the one in front, else one that was mapped to it ("" = none).
    fn nexus_key_of(&self, domain: &str) -> String {
        let nx = &self.nexus;
        if *nx.domain.borrow() == domain && !nx.key.borrow().is_empty() {
            return nx.key.borrow().clone();
        }
        self.shared
            .share_config()
            .nexus_games
            .iter()
            .find(|(_, v)| split_mapping(v).is_some_and(|(d, _)| d == domain))
            .map(|(k, _)| k.clone())
            .unwrap_or_default()
    }

    // ---- opening
    /// The page is reached: `params` is the library game's key ("" = what was shown last, or the last game used).
    pub(super) fn nexus_open(self: &Rc<Live>, params: &str) {
        let nx = &self.nexus;
        // 1.40: with a game the page is that game's Mods menu
        self.mods_menu_enter(params);
        self.nexus_account_ask();
        // a file downloaded here may belong to a mod manager: it has to be known by then
        self.mods_host_wake();
        let key = if params.is_empty() {
            if !nx.domain.borrow().is_empty() {
                String::new()
            } else {
                self.shared.share_config().nexus_last
            }
        } else {
            params.to_string()
        };
        if !key.is_empty()
            && let Some((domain, name)) = self.nexus_mapping(&key)
        {
            let same = *nx.domain.borrow() == domain;
            // another copy of the same game keeps the lists, but not the mod page that was open
            if nx.key.replace(key.clone()) != key {
                *nx.page.borrow_mut() = "browse".into();
            }
            *nx.domain.borrow_mut() = domain;
            *nx.game_name.borrow_mut() = name;
            if !same {
                self.nexus_reset_lists();
                nx.tab.set(0);
                nx.query.borrow_mut().clear();
            }
            let _ = self.shared.share_edit(|c| c.nexus_last = key.clone());
        } else if self.mods_menu_on() && *nx.key.borrow() != key {
            // a game nobody has found on Nexus Mods yet: never the mods of the game before it
            *nx.key.borrow_mut() = key.clone();
            nx.domain.borrow_mut().clear();
            nx.game_name.borrow_mut().clear();
            self.nexus_reset_lists();
            nx.tab.set(0);
            nx.query.borrow_mut().clear();
        }
        if nx.page.borrow().is_empty() || nx.domain.borrow().is_empty() {
            *nx.page.borrow_mut() = "browse".into();
        }
        if !nx.domain.borrow().is_empty() && nx.rows.borrow().is_empty() && !nx.loading.get() {
            self.nexus_list(true);
        }
        self.nexus_push();
    }
    /// Everything of the lists and pages goes (a new game, a new mapping): pending answers are dropped by their rounds.
    fn nexus_reset_lists(&self) {
        let nx = &self.nexus;
        nx.rows.borrow_mut().clear();
        *nx.model.borrow_mut() = None;
        *nx.next.borrow_mut() = None;
        nx.total.set(None);
        nx.cursor.set(-1);
        nx.loading.set(false);
        nx.loading_more.set(false);
        nx.failed.borrow_mut().clear();
        nx.asked_list.set(false);
        *nx.modp.borrow_mut() = None;
        *nx.mod_row.borrow_mut() = None;
        nx.mod_loading.set(false);
        nx.mod_failed.borrow_mut().clear();
        nx.files.borrow_mut().clear();
        nx.file_rows.borrow_mut().clear();
        nx.file_cursor.set(-1);
        nx.files_loading.set(false);
        nx.files_failed.borrow_mut().clear();
        nx.files_partial.set(false);
        nx.pics.borrow_mut().clear();
        nx.waiting.borrow_mut().clear();
        nx.pics_failed.borrow_mut().clear();
        *nx.big.borrow_mut() = None;
        *nx.endorse.borrow_mut() = None;
        nx.mod_downloaded.set(None);
        *nx.page.borrow_mut() = "browse".into();
        for r in [&nx.list_round, &nx.mod_round, &nx.files_round] {
            r.set(r.get() + 1);
        }
    }
    /// "Find mods on Nexus" on a game's page: its Nexus page when it is known, else the lookup and the question.
    pub(super) fn nexus_for_game(self: &Rc<Live>, key: &str) {
        if key.is_empty() {
            return;
        }
        if self.nexus_mapping(key).is_some() {
            self.go("home", key, "nexus");
            self.mods_menu_show(false);
            return;
        }
        let name = self
            .values
            .borrow()
            .get(key)
            .map(|g| text(&field(g, "name")))
            .unwrap_or_default();
        if name.is_empty() {
            self.toast("The game has no name to look up.");
            return;
        }
        self.nexus_account_ask();
        if self.nexus_api(ApiJob::Games {
            key: key.to_string(),
            name: name.clone(),
        }) {
            self.toast(&format!("Looking up {name} on Nexus Mods\u{2026}"));
        } else {
            self.toast(NO_WORKER);
        }
    }
    /// The question about a candidate: a confirm dialog, answered in `nexus_game_answered`.
    fn nexus_ask_game(self: &Rc<Live>, a: Asked) {
        let Some(g) = a.games.get(a.at) else {
            return;
        };
        let exact = nx::plain_name(&g.name) == nx::plain_name(&a.name)
            || nx::plain_name(&g.name)
                == nx::plain_name(&lco_media::facts::text::short_name(&a.name));
        let mods = lco_core::ui_words::plain_count_or_dash(g.mods as i64, true);
        let body = if exact {
            format!(
                "Nexus Mods has pages for \u{201c}{}\u{201d} ({mods} mods). Use them for {}?",
                g.name, a.name
            )
        } else {
            format!(
                "The closest name on Nexus Mods is \u{201c}{}\u{201d} ({mods} mods). Use its pages for {}?",
                g.name, a.name
            )
        };
        let more = a.games.len() > 1;
        *self.nexus.asked.borrow_mut() = Some(a);
        let buttons: &[&str] = if more {
            &["Use it", "Another game", "Cancel"]
        } else {
            &["Use it", "Cancel"]
        };
        self.ask("nexus-game", "Find mods on Nexus", &body, buttons);
    }
    /// The answer: 0 = use it, 1 = another candidate (when the question offered one), else nothing.
    pub(super) fn nexus_game_answered(self: &Rc<Live>, i: i64) {
        let Some(mut a) = self.nexus.asked.borrow_mut().take() else {
            return;
        };
        if i == CONFIRM_YES {
            let Some(g) = a.games.get(a.at).cloned() else {
                return;
            };
            let key = a.key.clone();
            let v = format!("{}\t{}", g.domain, g.name);
            *self.nexus.candidates.borrow_mut() = (a.key.clone(), a.games.clone());
            if !self.shared.share_edit(|c| {
                c.nexus_games.insert(key.clone(), v.clone());
                c.nexus_last = key.clone();
            }) {
                self.toast("The choice could not be saved; it holds until the console closes.");
            }
            // a mapping that changed: the old game's lists go
            if *self.nexus.key.borrow() == a.key {
                self.nexus_reset_lists();
                self.nexus.domain.borrow_mut().clear();
            }
            self.go("home", &a.key, "nexus");
            self.mods_menu_show(false);
        } else if i == 1 && a.games.len() > 1 {
            a.at = (a.at + 1) % a.games.len();
            self.nexus_ask_game(a);
        }
    }

    // ---- the list
    fn nexus_sort(&self, tab: nx::Tab) -> Option<(&'static str, &'static str)> {
        match tab {
            nx::Tab::Search => {
                let s = SORTS[self.nexus.sort.get() % SORTS.len()];
                Some((s.0, s.1))
            }
            t => t.sort(),
        }
    }
    fn nexus_sort_text(&self, tab: nx::Tab) -> &'static str {
        match tab {
            nx::Tab::Search => SORTS[self.nexus.sort.get() % SORTS.len()].2,
            t => t.sort_text(),
        }
    }
    /// Ask for the list: the first page (`reset`) or the next one. A reset drops whatever list answer is in flight.
    fn nexus_list(self: &Rc<Live>, reset: bool) {
        let nx = &self.nexus;
        let domain = nx.domain.borrow().clone();
        if domain.is_empty() {
            return;
        }
        let tab = nx::Tab::at(nx.tab.get());
        let cursor = if reset {
            None
        } else {
            nx.next.borrow().clone()
        };
        if !reset && (cursor.is_none() || nx.loading_more.get() || nx.loading.get()) {
            return;
        }
        if reset {
            nx.rows.borrow_mut().clear();
            *nx.model.borrow_mut() = None;
            *nx.next.borrow_mut() = None;
            nx.total.set(None);
            nx.cursor.set(-1);
            nx.failed.borrow_mut().clear();
            nx.waiting.borrow_mut().clear();
            nx.pics_failed.borrow_mut().clear();
            nx.loading_more.set(false);
        }
        // a new round: an answer still on its way for the old list is dropped
        nx.list_round.set(nx.list_round.get() + 1);
        nx.asked_list.set(true);
        let query = if tab == nx::Tab::Search {
            nx.query.borrow().clone()
        } else {
            String::new()
        };
        if tab == nx::Tab::Search && query.trim().is_empty() {
            // no words yet: the tab waits for X
            nx.loading.set(false);
            self.nexus_push();
            return;
        }
        if reset {
            nx.loading.set(true);
        } else {
            nx.loading_more.set(true);
        }
        let sent = self.nexus_api(ApiJob::List {
            round: nx.list_round.get(),
            domain,
            tab,
            query,
            sort: self.nexus_sort(tab),
            adult: self.nexus_adult(),
            cursor,
        });
        if !sent {
            nx.loading.set(false);
            nx.loading_more.set(false);
            *nx.failed.borrow_mut() = NO_WORKER.into();
        }
        self.nexus_push();
    }
    fn nexus_model(&self) -> Rc<VecModel<Value>> {
        let mut m = self.nexus.model.borrow_mut();
        m.get_or_insert_with(|| Rc::new(VecModel::default()))
            .clone()
    }
    fn nexus_mod_value(&self, m: &ModRow, tab: nx::Tab, now: i64) -> Value {
        let created = nx::when_text("new", &m.created, now);
        let updated = nx::when_text("updated", &m.updated, now);
        let w = nx::ModWords {
            endorsements: m.endorsements,
            downloads: m.downloads,
            created: created.clone(),
            updated: updated.clone(),
        };
        let when = if !updated.is_empty() {
            updated
        } else {
            created
        };
        let initial = m
            .name
            .chars()
            .find(|c| c.is_alphanumeric())
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_default();
        let art = self.nexus.pics.borrow().get(&m.game_id).cloned();
        let mut f = vec![
            ("id", s(&m.id)),
            ("game-id", s(&m.game_id)),
            ("name", s(&m.name)),
            (
                "by",
                s(&if m.author.is_empty() {
                    String::new()
                } else {
                    format!("by {}", m.author)
                }),
            ),
            ("summary", s(&nx::short(&nx::plain_text(&m.summary), 300))),
            ("category", s(&m.category)),
            ("version", s(&m.version)),
            (
                "stats-text",
                s(&nx::stats_text(m.endorsements, m.downloads)),
            ),
            ("size-text", s(&nx::kb_text(m.size_kb))),
            ("when-text", s(&when)),
            ("side-text", s(&tab.side(&w))),
            ("adult", b(m.adult)),
            ("has-art", b(art.is_some())),
            ("initial", s(&initial)),
            ("tile-generated", b(false)),
        ];
        if let Some(i) = art {
            f.push(("art", Value::Image(i)));
        }
        self.made("nexus-mod", &f)
    }
    /// Pictures for the rows around `at`; farther ones are let go; ones that failed are not asked again.
    fn nexus_seen_rows(self: &Rc<Live>, at: usize) {
        let nx = &self.nexus;
        let rows = nx.rows.borrow();
        if rows.is_empty() {
            return;
        }
        let near = at.saturating_sub(NEAR / 2)..(at + NEAR).min(rows.len());
        let model = self.nexus_model();
        let mut pics = nx.pics.borrow_mut();
        let mut waiting = nx.waiting.borrow_mut();
        let failed = nx.pics_failed.borrow();
        let mut changed = false;
        for (k, m) in rows.iter().enumerate() {
            if near.contains(&k) {
                if !pics.contains_key(&m.game_id)
                    && !m.thumbnail.is_empty()
                    && !failed.contains(&m.game_id)
                    && !waiting.contains(&m.game_id)
                {
                    let sent = self.nexus_pic(PicJob {
                        key: m.game_id.clone(),
                        url: m.thumbnail.clone(),
                        big: false,
                    });
                    if sent {
                        waiting.insert(m.game_id.clone());
                    }
                }
            } else if (k + 2 * NEAR < at || k > at + 2 * NEAR)
                && pics.remove(&m.game_id).is_some()
                && let Some(v) = model.row_data(k)
            {
                model.set_row_data(
                    k,
                    with(
                        &v,
                        &[
                            ("art", Value::Image(Image::default())),
                            ("has-art", b(false)),
                        ],
                    ),
                );
                changed = true;
            }
        }
        if changed {
            self.nexus_resend();
        }
    }
    /// A model edited in place is unseen by the typed layer until it is taken again.
    fn nexus_resend(&self) {
        let v = Value::Model(ModelRc::from(self.nexus_model()));
        self.spike.take("Nexus", "mods", &v);
    }

    // ---- what the workers brought
    fn nexus_done(self: &Rc<Live>, d: Done) {
        let nx = &self.nexus;
        match d {
            Done::KeyRead(r) => match r {
                Ok(k) => {
                    let sent = self.nexus_api(ApiJob::UseKey(k)) && self.nexus_api(ApiJob::Account);
                    if !sent {
                        nx.account_known.set(true);
                        *nx.account_trouble.borrow_mut() = NO_WORKER.into();
                        self.nexus_ext_flush(Some(NO_WORKER));
                        self.nexus_push();
                    }
                }
                Err(w) => {
                    nx.account_known.set(true);
                    nx.has_key.set(false);
                    *nx.account.borrow_mut() = None;
                    self.nexus_ext_flush(Some(&w));
                    *nx.account_trouble.borrow_mut() = w;
                    if self.nexus_form_shown() {
                        self.show_form();
                    }
                    self.nexus_push();
                }
            },
            Done::Account { has_key, result } => {
                nx.has_key.set(has_key);
                nx.account_known.set(true);
                match result {
                    Ok(a) => {
                        *nx.account.borrow_mut() = a;
                        nx.account_trouble.borrow_mut().clear();
                    }
                    Err(w) => {
                        *nx.account.borrow_mut() = None;
                        *nx.account_trouble.borrow_mut() = w;
                    }
                }
                // 1.33: the extensions' calls that waited for the key go to the worker now
                self.nexus_ext_flush(None);
                if self.nexus_form_shown() {
                    self.show_form();
                }
                self.nexus_push();
                self.channels();
            }
            Done::KeySet(r) => {
                match r {
                    Ok(kept) => {
                        self.toast(if kept {
                            "The key is kept in the keyring. Checking it\u{2026}"
                        } else {
                            "The key was removed."
                        });
                        // the API worker takes the new key and says whose it is
                        let k = if kept {
                            nx.pending_key.borrow_mut().take()
                        } else {
                            nx.pending_key.borrow_mut().take();
                            None
                        };
                        nx.account_known.set(false);
                        nx.account_asked.set(true);
                        if !(self.nexus_api(ApiJob::UseKey(k)) && self.nexus_api(ApiJob::Account)) {
                            nx.account_known.set(true);
                            *nx.account_trouble.borrow_mut() = NO_WORKER.into();
                            self.nexus_ext_flush(Some(NO_WORKER));
                        }
                    }
                    Err(w) => {
                        // the old key stands: the account words settle again
                        nx.pending_key.borrow_mut().take();
                        nx.account_known.set(true);
                        self.nexus_ext_flush(Some(&w));
                        self.toast(&w);
                    }
                }
                if self.nexus_form_shown() {
                    self.show_form();
                }
                self.nexus_push();
            }
            Done::Games(key, name, r) => {
                // a question already open stands; the answer for another game waits for the next press
                if nx.asked.borrow().is_some() {
                    return;
                }
                match r {
                    Ok(games) if games.is_empty() => {
                        self.toast(&format!("Nexus Mods has no page for {name}."));
                    }
                    Ok(games) => {
                        let at = best_match(&name, &games).unwrap_or(0);
                        *nx.candidates.borrow_mut() = (key.clone(), games.clone());
                        self.nexus_ask_game(Asked {
                            key,
                            name,
                            games,
                            at,
                        });
                    }
                    Err(w) => self.toast(&w),
                }
            }
            Done::List(round, append, r) => {
                if round != nx.list_round.get() {
                    return;
                }
                nx.loading.set(false);
                nx.loading_more.set(false);
                match r {
                    Ok(page) => {
                        let tab = nx::Tab::at(nx.tab.get());
                        let now = self.nexus_now();
                        let model = self.nexus_model();
                        if !append {
                            nx.rows.borrow_mut().clear();
                            model.set_vec(vec![]);
                        }
                        {
                            let mut rows = nx.rows.borrow_mut();
                            let had: HashSet<String> =
                                rows.iter().map(|m| m.game_id.clone()).collect();
                            for m in page.mods {
                                if had.contains(&m.game_id) {
                                    continue;
                                }
                                model.push(self.nexus_mod_value(&m, tab, now));
                                rows.push(m);
                            }
                        }
                        *nx.next.borrow_mut() = page.next;
                        if page.total.is_some() {
                            nx.total.set(page.total);
                        }
                        nx.failed.borrow_mut().clear();
                        let count = nx.rows.borrow().len();
                        if nx.cursor.get() < 0 && count > 0 {
                            nx.cursor.set(0);
                        }
                        if count > 0 {
                            let at = nx.cursor.get().max(0) as usize;
                            self.nexus_seen_rows(at.min(count - 1));
                        }
                    }
                    Err(w) => {
                        if nx.rows.borrow().is_empty() {
                            *nx.failed.borrow_mut() = w;
                        } else {
                            self.toast(&w);
                        }
                    }
                }
                self.nexus_push();
            }
            Done::Mod(round, r) => {
                if round != nx.mod_round.get() {
                    return;
                }
                nx.mod_loading.set(false);
                match r {
                    Ok(p) => {
                        let key = format!("big:{}", p.row.game_id);
                        if !p.picture.is_empty()
                            && !nx.pics_failed.borrow().contains(&key)
                            && !nx.waiting.borrow().contains(&key)
                            && self.nexus_pic(PicJob {
                                key: key.clone(),
                                url: p.picture.clone(),
                                big: true,
                            })
                        {
                            nx.waiting.borrow_mut().insert(key);
                        }
                        // the site's endorsement state of it, for the Options row (only with a key: v1 needs one)
                        *nx.endorse.borrow_mut() = None;
                        nx.mod_downloaded
                            .set(self.nexus_downloaded_at(&p.row.domain, &p.row.game_id));
                        if nx.has_key.get() {
                            self.nexus_api(ApiJob::Endorsement {
                                round,
                                domain: p.row.domain.clone(),
                                game_id: p.row.game_id.clone(),
                            });
                        }
                        *nx.modp.borrow_mut() = Some(p);
                        nx.mod_failed.borrow_mut().clear();
                    }
                    Err(w) => *nx.mod_failed.borrow_mut() = w,
                }
                self.nexus_push();
            }
            Done::Endorsement(round, r) => {
                if round != nx.mod_round.get() {
                    return;
                }
                let of = nx
                    .modp
                    .borrow()
                    .as_ref()
                    .map(|p| (p.row.domain.clone(), p.row.game_id.clone()));
                let Some((domain, id)) = of else { return };
                match r {
                    Ok(mut status) => {
                        // endorsed from here a moment ago: the site's answer lags by its cache
                        let fresh = nx
                            .endorsed_here
                            .borrow()
                            .get(&format!("{domain}/{id}"))
                            .is_some_and(|t| t.elapsed() < ENDORSED_FRESH);
                        if status != "Endorsed" && fresh {
                            status = "Endorsed".into();
                        }
                        *nx.endorse.borrow_mut() = Some((domain, id, status));
                    }
                    Err(w) => tracing::debug!("nexus endorsement state: {w}"),
                }
                self.nexus_push();
                self.nexus_menu_refresh();
            }
            Done::Endorsed {
                domain,
                game_id,
                result,
            } => {
                nx.endorsing.set(false);
                let in_front = nx
                    .modp
                    .borrow()
                    .as_ref()
                    .is_some_and(|p| p.row.domain == domain && p.row.game_id == game_id);
                let endorsed = match &result {
                    Ok(()) => true,
                    Err(w) => w == lco_media::nexus::ALREADY_ENDORSED,
                };
                if endorsed {
                    let mut here = nx.endorsed_here.borrow_mut();
                    here.retain(|_, t| t.elapsed() < ENDORSED_FRESH);
                    here.insert(format!("{domain}/{game_id}"), Instant::now());
                    if in_front {
                        *nx.endorse.borrow_mut() = Some((domain, game_id, "Endorsed".into()));
                    }
                }
                match result {
                    Ok(()) => self.toast("Endorsed. The mod's author sees it."),
                    Err(w) => self.toast(&w),
                }
                self.nexus_push();
                self.nexus_menu_refresh();
            }
            Done::Files(round, r) => {
                if round != nx.files_round.get() {
                    return;
                }
                nx.files_loading.set(false);
                match r {
                    Ok(list) => {
                        nx.files_failed.borrow_mut().clear();
                        nx.files_partial.set(list.partial);
                        self.nexus_set_files(list.rows);
                    }
                    Err(w) => *nx.files_failed.borrow_mut() = w,
                }
                self.nexus_push();
            }
            Done::Link {
                domain,
                mod_game_id,
                file_game_id,
                name,
                mod_name,
                game_name,
                art,
                free,
                result,
            } => {
                nx.linking.borrow_mut().remove(&file_game_id);
                match result {
                    Ok(l) => match l.links.first() {
                        Some((_, url)) => {
                            let expires = works_until(&l.expires, self.nexus_now());
                            // the queue has it, unfinished: it goes on with this link, in its own row and file
                            let had = self.downloads_records().into_iter().find(|r| {
                                r.state != dl::State::Done
                                    && r.nexus
                                        .as_ref()
                                        .is_some_and(|f| f.same_file(&domain, &file_game_id))
                            });
                            let name = had.as_ref().map_or(name, |r| r.name.clone());
                            let from = modman::FromNexus {
                                key: self.nexus_key_of(&domain),
                                file: name.clone(),
                                name: mod_name.clone(),
                                version: nx
                                    .files
                                    .borrow()
                                    .iter()
                                    .find(|f| f.game_id == file_game_id)
                                    .map(|f| f.version.clone())
                                    .unwrap_or_default(),
                                mod_id: mod_game_id.parse().unwrap_or(0),
                                file_id: file_game_id.parse().unwrap_or(0),
                            };
                            let mut req = AddRequest {
                                url: url.clone(),
                                name,
                                detail: format!("{mod_name} \u{b7} Nexus Mods"),
                                sub_dir: if game_name.is_empty() {
                                    "Nexus Mods".into()
                                } else {
                                    game_name
                                },
                                file_name: String::new(),
                                headers: vec![],
                                art,
                                owner: String::new(),
                                nexus: Some(dl::NexusFile {
                                    domain: domain.clone(),
                                    mod_id: mod_game_id.clone(),
                                    file_id: file_game_id.clone(),
                                    expires,
                                }),
                                ..Default::default()
                            };
                            // a game whose mods an extension looks after: the file goes into the game by itself
                            if had.as_ref().is_none_or(|r| !r.owner.is_empty()) {
                                self.modman_claim(&mut req, from);
                            }
                            match had {
                                Some(r) => {
                                    self.toast(&format!("{} goes on downloading", req.name));
                                    self.downloads_send(Cmd::Link {
                                        id: r.id.clone(),
                                        url: req.url,
                                        expires,
                                    });
                                    // who presses the button wants it now
                                    self.downloads_send(Cmd::Resume(r.id));
                                }
                                None => self.downloads_add(req),
                            }
                            nx.queued
                                .borrow_mut()
                                .insert(file_game_id.clone(), "queued");
                            // the site's button was pressed in the browser: its job is done
                            if free {
                                let key = lco_core::apps::key("browser");
                                if self.running_keys().contains(&key) {
                                    self.stop_game(&key);
                                }
                            }
                        }
                        None => {
                            self.toast("Nexus Mods gave no link for the file.");
                            self.nexus_nxm_forget(free);
                        }
                    },
                    Err(w) => {
                        self.toast(&w);
                        self.nexus_nxm_forget(free);
                    }
                }
                self.nexus_push();
            }
            Done::LinkAgain(id, r) => {
                nx.relinking.borrow_mut().remove(&id);
                // "Retry" was pressed before the account was known: this is what it does for one without Premium
                let pressed = nx.retried.borrow_mut().take_if(|r| *r == id).is_some();
                if pressed && r.is_err() && self.nexus_is_free() {
                    let rs = self.downloads_records();
                    if let Some(f) = rs.into_iter().find(|r| r.id == id).and_then(|r| r.nexus) {
                        self.nexus_open_site(nx::file_url(&f.domain, &f.mod_id, &f.file_id));
                    }
                }
                let link = r.and_then(|l| match l.links.into_iter().next() {
                    Some((_, url)) => Ok((url, works_until(&l.expires, self.nexus_now()))),
                    None => Err(("Nexus Mods gave no link for the file".into(), false)),
                });
                self.downloads_send(match link {
                    Ok((url, expires)) => Cmd::Link { id, url, expires },
                    Err((words, later)) => Cmd::NoLink { id, words, later },
                });
            }
            Done::Picture(key, big, r) => {
                nx.waiting.borrow_mut().remove(&key);
                let p = match r {
                    Ok(p) => p,
                    Err(e) => {
                        nx.pics_failed.borrow_mut().insert(key.clone());
                        tracing::debug!("nexus picture {key}: {e}");
                        return;
                    }
                };
                let i = image_of(&p);
                if big {
                    let id = key.strip_prefix("big:").unwrap_or(&key).to_string();
                    let same = nx
                        .modp
                        .borrow()
                        .as_ref()
                        .is_some_and(|m| m.row.game_id == id);
                    if same {
                        *nx.big.borrow_mut() = Some((id, i));
                        self.nexus_push();
                    }
                    return;
                }
                let k = nx.rows.borrow().iter().position(|m| m.game_id == key);
                let Some(k) = k else { return };
                nx.pics.borrow_mut().insert(key.clone(), i.clone());
                let model = self.nexus_model();
                if let Some(v) = model.row_data(k) {
                    model.set_row_data(
                        k,
                        with(&v, &[("art", Value::Image(i)), ("has-art", b(true))]),
                    );
                }
                self.nexus_resend();
                // the mod in front shows its picture at the right too
                let in_front = nx.cursor.get() == k as i32
                    || nx
                        .mod_row
                        .borrow()
                        .as_ref()
                        .is_some_and(|m| m.game_id == key);
                if in_front {
                    self.nexus_push();
                }
            }
        }
    }
    fn nexus_set_files(&self, files: Vec<FileRow>) {
        let nx = &self.nexus;
        let mut rows: Vec<Option<usize>> = vec![];
        let mut head = "";
        for (i, f) in files.iter().enumerate() {
            let (h, _) = nx::category_words(&f.category);
            if h != head {
                head = h;
                rows.push(None);
            }
            rows.push(Some(i));
        }
        let first = rows
            .iter()
            .position(Option::is_some)
            .map_or(-1, |i| i as i32);
        nx.file_cursor.set(first);
        *nx.files.borrow_mut() = files;
        *nx.file_rows.borrow_mut() = rows;
    }

    // ---- the pages' words
    fn nexus_file_value(&self, f: &FileRow, now: i64, premium: bool) -> Value {
        let size = nx::bytes_text(f.size);
        let when = nx::when_text("uploaded", &f.uploaded, now);
        let queued = self.nexus.queued.borrow().get(&f.game_id).copied();
        let side = match queued {
            Some(w) => w.to_string(),
            None => {
                let ago = when.strip_prefix("uploaded ").unwrap_or(&when);
                match (size.is_empty(), ago.is_empty()) {
                    (false, false) => format!("{size} \u{b7} {ago}"),
                    (false, true) => size.clone(),
                    (true, false) => ago.to_string(),
                    (true, true) => String::new(),
                }
            }
        };
        let mut detail = nx::short(&nx::plain_text(&f.description), 400);
        let mut note = |line: &str| {
            detail = if detail.is_empty() {
                line.to_string()
            } else {
                format!("{detail}\n\n{line}")
            };
        };
        if !f.cleared {
            note("The site has quarantined this file: it cannot be downloaded.");
        } else {
            if matches!(f.scan.as_str(), "pending" | "unverified") {
                note("The site has not finished checking this file.");
            }
            if !f.manager_ok && premium {
                note("The uploader asks for a download from the site.");
            }
        }
        self.made(
            "nexus-file",
            &[
                ("kind", s("file")),
                ("id", s(&f.game_id)),
                ("name", s(&f.name)),
                ("version", s(&f.version)),
                ("category", s(nx::category_word(&f.category))),
                ("size-text", s(&size)),
                ("when-text", s(&when)),
                ("detail", s(&detail)),
                ("side-text", s(&side)),
                ("number-text", s("")),
                ("primary", b(f.primary)),
                ("state", s(queued.unwrap_or(""))),
            ],
        )
    }
    fn nexus_file_head(&self, head: &str, count: usize) -> Value {
        self.made(
            "nexus-file",
            &[
                ("kind", s("head")),
                ("name", s(head)),
                ("number-text", s(&count.to_string())),
            ],
        )
    }
    fn nexus_files_values(&self) -> Vec<Value> {
        let nx = &self.nexus;
        let files = nx.files.borrow();
        let now = self.nexus_now();
        let premium = self.nexus_premium();
        let mut out = vec![];
        for r in nx.file_rows.borrow().iter() {
            match r {
                Some(i) => out.push(self.nexus_file_value(&files[*i], now, premium)),
                None => {
                    // the head of the kind the next file has, with the count of that kind
                    let next = nx
                        .file_rows
                        .borrow()
                        .iter()
                        .skip(out.len() + 1)
                        .find_map(|x| *x);
                    let Some(next) = next else { continue };
                    let (head, _) = nx::category_words(&files[next].category);
                    let count = files
                        .iter()
                        .filter(|f| nx::category_words(&f.category).0 == head)
                        .count();
                    out.push(self.nexus_file_head(head, count));
                }
            }
        }
        out
    }
    fn nexus_premium(&self) -> bool {
        self.nexus
            .account
            .borrow()
            .as_ref()
            .is_some_and(|a| a.premium)
    }
    fn nexus_account_line(&self) -> String {
        let nx = &self.nexus;
        if !nx.account_known.get() {
            return if nx.account_asked.get() {
                "Checking the key\u{2026}".into()
            } else {
                String::new()
            };
        }
        let a = nx.account.borrow();
        nx::account_line(
            a.as_ref().map(|a| a.name.as_str()),
            a.as_ref().is_some_and(|a| a.premium),
            &nx.account_trouble.borrow(),
        )
    }
    fn nexus_facts(&self, p: &ModPage, now: i64) -> Vec<Value> {
        let r = &p.row;
        let mut l: Vec<(&str, String)> = vec![];
        if !r.category.is_empty() {
            l.push(("Category", r.category.clone()));
        }
        if !r.version.is_empty() {
            l.push(("Version", r.version.clone()));
        }
        if !r.author.is_empty() {
            l.push(("By", r.author.clone()));
        }
        if !p.uploader.is_empty() && p.uploader != r.author {
            l.push(("Uploaded by", p.uploader.clone()));
        }
        if let Some(t) = nx::parse_time(&r.created) {
            l.push(("Uploaded", nx::ago_text(t, now)));
        }
        if let Some(t) = nx::parse_time(&r.updated) {
            l.push(("Updated", nx::ago_text(t, now)));
        }
        if r.endorsements > 0 {
            l.push((
                "Endorsements",
                lco_core::ui_words::plain_count_or_dash(r.endorsements as i64, true),
            ));
        }
        if r.downloads > 0 {
            l.push((
                "Downloads",
                lco_core::ui_words::plain_count_or_dash(r.downloads as i64, true),
            ));
        }
        if p.unique_downloads > 0 {
            l.push((
                "Unique downloads",
                lco_core::ui_words::plain_count_or_dash(p.unique_downloads as i64, true),
            ));
        }
        if !nx::kb_text(r.size_kb).is_empty() {
            l.push(("Size", nx::kb_text(r.size_kb)));
        }
        if !p.status.is_empty() && p.status != "published" {
            l.push(("Status", p.status.clone()));
        }
        l.truncate(8);
        l.iter()
            .map(|(k, v)| self.made("nexus-fact", &[("label", s(k)), ("value", s(v))]))
            .collect()
    }
    /// Put every member of `Nexus`.
    pub(super) fn nexus_push(self: &Rc<Live>) {
        let nx = &self.nexus;
        let now = self.nexus_now();
        let page = nx.page.borrow().clone();
        let page = if page.is_empty() {
            "browse".to_string()
        } else {
            page
        };
        let domain = nx.domain.borrow().clone();
        let game = nx.game_name.borrow().clone();
        let tab = nx::Tab::at(nx.tab.get());
        let rows_n = nx.rows.borrow().len();
        let has_key = nx.has_key.get();
        let premium = self.nexus_premium();
        let mod_row: Option<ModRow> = nx
            .modp
            .borrow()
            .as_ref()
            .map(|p| p.row.clone())
            .or_else(|| nx.mod_row.borrow().clone());
        let cursor_row: Option<ModRow> = {
            let rows = nx.rows.borrow();
            usize::try_from(nx.cursor.get())
                .ok()
                .and_then(|i| rows.get(i).cloned())
        };
        // the state and the words that go with it
        let (state, state_text) = match page.as_str() {
            "mod" => {
                let f = nx.mod_failed.borrow();
                if !f.is_empty() {
                    ("failed", f.clone())
                } else if nx.mod_loading.get() {
                    ("loading", String::new())
                } else {
                    ("ok", String::new())
                }
            }
            "files" => {
                let f = nx.files_failed.borrow();
                if !f.is_empty() {
                    ("failed", f.clone())
                } else if nx.files_loading.get() {
                    ("loading", String::new())
                } else if nx.files.borrow().is_empty() {
                    ("empty", String::new())
                } else {
                    ("ok", String::new())
                }
            }
            _ => {
                let f = nx.failed.borrow();
                if domain.is_empty() {
                    ("empty", String::new())
                } else if !f.is_empty() && rows_n == 0 {
                    ("failed", f.clone())
                } else if nx.loading.get() && rows_n == 0 {
                    ("loading", String::new())
                } else if rows_n == 0 && nx.asked_list.get() {
                    ("empty", String::new())
                } else if rows_n == 0 {
                    ("", String::new())
                } else {
                    ("ok", String::new())
                }
            }
        };
        let unmatched = domain.is_empty() && self.mods_menu_on();
        let empty_text = if unmatched {
            NOT_MATCHED.to_string()
        } else if domain.is_empty() {
            NO_GAME.to_string()
        } else if page == "files" {
            "The mod has no files that can be downloaded.".to_string()
        } else if tab == nx::Tab::Search && nx.query.borrow().trim().is_empty() {
            "Press X and type what to search for.".to_string()
        } else if tab == nx::Tab::Search {
            format!(
                "Nothing found for \u{201c}{}\u{201d}.",
                nx.query.borrow().trim()
            )
        } else {
            format!("No mods on Nexus Mods for {game} yet.")
        };
        let title = match page.as_str() {
            "mod" => mod_row.as_ref().map(|m| m.name.clone()).unwrap_or_default(),
            "files" => format!(
                "Files of {}",
                mod_row.as_ref().map(|m| m.name.clone()).unwrap_or_default()
            ),
            _ if domain.is_empty() => "Nexus Mods".to_string(),
            _ => format!("Mods for {game}"),
        };
        let subtitle = match page.as_str() {
            "mod" | "files" => {
                let m = mod_row.as_ref();
                let by = m.map(|m| m.author.clone()).unwrap_or_default();
                let cat = m.map(|m| m.category.clone()).unwrap_or_default();
                [
                    if by.is_empty() {
                        String::new()
                    } else {
                        format!("by {by}")
                    },
                    cat,
                    game.clone(),
                ]
                .into_iter()
                .filter(|x| !x.is_empty())
                .collect::<Vec<_>>()
                .join(" \u{b7} ")
            }
            _ if domain.is_empty() => String::new(),
            _ => format!("Nexus Mods \u{b7} {domain}"),
        };
        let count_text = match (page.as_str(), nx.total.get(), rows_n) {
            ("browse", _, 0) => String::new(),
            ("browse", Some(t), _) if tab == nx::Tab::Search => format!("{t} found"),
            ("browse", Some(t), _) if tab == nx::Tab::Trending => format!("{t} trending"),
            ("browse", Some(t), _) => format!("{t} mods"),
            ("browse", None, n) => format!("{n} mods"),
            _ => String::new(),
        };
        let position_text = if rows_n > 0 && nx.cursor.get() >= 0 {
            format!(
                "{} of {}",
                nx.cursor.get() + 1,
                nx.total.get().unwrap_or(rows_n as u64).max(rows_n as u64)
            )
        } else {
            String::new()
        };
        let file_in_front: Option<FileRow> = {
            let files = nx.files.borrow();
            let rows = nx.file_rows.borrow();
            usize::try_from(nx.file_cursor.get())
                .ok()
                .and_then(|i| rows.get(i).copied().flatten())
                .and_then(|i| files.get(i).cloned())
        };
        let files_n = nx.file_rows.borrow().iter().filter(|r| r.is_some()).count();
        let file_position_text = match (&file_in_front, nx.file_cursor.get()) {
            (Some(_), c) if c >= 0 => {
                let n = nx.file_rows.borrow()[..c as usize]
                    .iter()
                    .filter(|r| r.is_some())
                    .count()
                    + 1;
                format!("{n} of {files_n}")
            }
            _ => String::new(),
        };
        let mut files_note = if !has_key {
            NO_KEY.to_string()
        } else if premium {
            "Premium: downloads start here and show on the Downloads page.".to_string()
        } else {
            "Free member: A opens the file's page in the browser, where its button starts the download.".to_string()
        };
        if nx.files_partial.get() {
            files_note = format!(
                "The site asked to wait: not every file is listed yet (B, then A lists them again).\n{files_note}"
            );
        }
        let mod_note = match mod_row.as_ref() {
            Some(m) if m.adult => "Adult content".to_string(),
            _ if !has_key && nx.account_known.get() => NO_KEY.to_string(),
            _ => String::new(),
        };
        let act_text = match page.as_str() {
            "mod" => {
                if nx.modp.borrow().is_some() {
                    "Files"
                } else {
                    ""
                }
            }
            "files" => match &file_in_front {
                Some(f) if !f.cleared => "",
                Some(f) if premium && f.manager_ok => {
                    if nx.linking.borrow().contains(&f.game_id) {
                        ""
                    } else if nx.queued.borrow().contains_key(&f.game_id) {
                        "Download again"
                    } else {
                        "Download"
                    }
                }
                Some(_) => "Open on the site",
                None => "",
            },
            _ => {
                if unmatched {
                    "Find it"
                } else if cursor_row.is_some() {
                    "Open"
                } else {
                    ""
                }
            }
        };
        let x_text = match page.as_str() {
            "mod" | "files" => {
                if mod_row.is_some() {
                    "Open on the site"
                } else {
                    ""
                }
            }
            _ if domain.is_empty() => "",
            _ => "Search",
        };
        let y_text = if page == "browse" && tab == nx::Tab::Search && rows_n > 0 {
            "Sort"
        } else {
            ""
        };
        let start_text = if (page == "browse" && !domain.is_empty())
            || (page == "mod" && nx.modp.borrow().is_some())
        {
            "Options"
        } else {
            ""
        };
        let endorse_text = match mod_row.as_ref() {
            Some(m) if has_key && page == "mod" => nx::endorse_words(
                &self.nexus_endorse_status(&m.domain, &m.game_id),
                nx.mod_downloaded.get(),
                now,
            ),
            _ => String::new(),
        };
        let mod_value = match mod_row.as_ref() {
            Some(m) => {
                let mut v = self.nexus_mod_value(m, tab, now);
                if let Some(p) = nx.modp.borrow().as_ref() {
                    v = with(
                        &v,
                        &[(
                            "summary",
                            s(&nx::short(&nx::plain_text(&p.row.summary), 300)),
                        )],
                    );
                }
                v
            }
            None => self.made("nexus-mod", &[]),
        };
        let (mod_art, mod_has_art) = {
            let big = nx.big.borrow();
            match (&*big, mod_row.as_ref()) {
                (Some((id, i)), Some(m)) if *id == m.game_id => (i.clone(), true),
                (_, Some(m)) => match nx.pics.borrow().get(&m.game_id) {
                    Some(i) => (i.clone(), true),
                    None => (Image::default(), false),
                },
                _ => (Image::default(), false),
            }
        };
        let (mod_text, mod_facts, mod_tags) = match nx.modp.borrow().as_ref() {
            Some(p) => (
                nx::plain_text(&p.description),
                self.nexus_facts(p, now),
                p.tags.join(" \u{b7} "),
            ),
            None => (
                mod_row
                    .as_ref()
                    .map(|m| nx::plain_text(&m.summary))
                    .unwrap_or_default(),
                vec![],
                String::new(),
            ),
        };
        let (adult_text, key_text) = (
            if self.nexus_adult() {
                "Adult mods shown"
            } else {
                "Adult mods hidden"
            },
            if has_key { "Key entered" } else { "No key" },
        );
        let put = |m: &str, v: Value| self.put("Nexus", m, v);
        put("available", b(true));
        put("state", s(state));
        put("state-text", s(&state_text));
        put("page", s(&page));
        put("title", s(&title));
        put("subtitle", s(&subtitle));
        put("account-line", s(&self.nexus_account_line()));
        put("signed-in", b(nx.account.borrow().is_some()));
        put("premium", b(premium));
        put("game-domain", s(&domain));
        put("game-name", s(&game));
        put(
            "tabs",
            Value::Model(ModelRc::from(Rc::new(VecModel::from(
                nx::TABS.iter().map(|t| s(t)).collect::<Vec<_>>(),
            )))),
        );
        put("tab", n(f64::from(nx.tab.get())));
        put("query", s(nx.query.borrow().trim()));
        put("sort-text", s(self.nexus_sort_text(tab)));
        put("mods", Value::Model(ModelRc::from(self.nexus_model())));
        put("cursor", n(f64::from(nx.cursor.get())));
        put("position-text", s(&position_text));
        put("count-text", s(&count_text));
        put("loading-more", b(nx.loading_more.get()));
        put("empty-text", s(&empty_text));
        put("mod", mod_value);
        put("mod-art", Value::Image(mod_art));
        put("mod-has-art", b(mod_has_art));
        put("mod-text", s(&mod_text));
        put("mod-facts", rows(mod_facts));
        put("mod-tags", s(&mod_tags));
        put("mod-note", s(&mod_note));
        put("files", rows(self.nexus_files_values()));
        put("file-cursor", n(f64::from(nx.file_cursor.get())));
        put("file-position-text", s(&file_position_text));
        put("files-note", s(&files_note));
        put("act-text", s(act_text));
        put("x-text", s(x_text));
        put("y-text", s(y_text));
        put("start-text", s(start_text));
        self.mods_menu_browse_words([act_text, x_text, y_text, start_text]);
        put("adult-text", s(adult_text));
        put("key-text", s(key_text));
        put("endorse-text", s(&endorse_text));
        self.mods_menu_push();
    }
    /// The site's endorsement state of a mod, when it is the one asked about ("" otherwise).
    fn nexus_endorse_status(&self, domain: &str, game_id: &str) -> String {
        self.nexus
            .endorse
            .borrow()
            .as_ref()
            .filter(|(d, id, _)| d == domain && id == game_id)
            .map(|(_, _, st)| st.clone())
            .unwrap_or_default()
    }
    /// The Options menu of the Mod page, made again while it is open (the endorsement state or a download arrived).
    fn nexus_menu_refresh(&self) {
        let open = self
            .layers
            .borrow()
            .last()
            .is_some_and(|l| l.0 == "submenu" && l.1.starts_with(MENU));
        if open && self.nexus.page.borrow().as_str() == "mod" {
            self.nexus_mod_menu();
        }
    }
    /// A free member's link came to nothing: the next press of the site's button is taken again at once.
    fn nexus_nxm_forget(&self, free: bool) {
        if free {
            *self.nexus.nxm_last.borrow_mut() = None;
        }
    }
    /// The account cannot get a link by itself: the site's button has to be pressed for each.
    fn nexus_is_free(&self) -> bool {
        let nx = &self.nexus;
        nx.account_known.get()
            && (!nx.has_key.get() || nx.account.borrow().as_ref().is_some_and(|a| !a.premium))
    }
    /// Downloads of the queue whose link has run out get a new one, each asked for once.
    pub(super) fn nexus_links_wanted(self: &Rc<Live>) {
        let mut wanted: Vec<(String, dl::NexusFile)> = (self.downloads_records().into_iter())
            .filter(|r| r.wants_link)
            .filter_map(|r| Some((r.id, r.nexus?)))
            .collect();
        {
            let mut asked = self.nexus.relinking.borrow_mut();
            asked.retain(|id| wanted.iter().any(|(w, _)| w == id));
            wanted.retain(|(id, _)| asked.insert(id.clone()));
        }
        if wanted.is_empty() {
            return;
        }
        self.nexus_account_ask();
        for (id, f) in wanted {
            let j = ApiJob::LinkAgain {
                id: id.clone(),
                domain: f.domain,
                file_id: f.file_id,
            };
            let no = if self.nexus_is_free() {
                SITE_AGAIN
            } else if !self.nexus.account_known.get() {
                // the key is still being read (the console just started)
                self.nexus
                    .ext_pending
                    .borrow_mut()
                    .push((Instant::now(), j));
                continue;
            } else if self.nexus_api(j) {
                continue;
            } else {
                NO_WORKER
            };
            let r = Err((no.to_string(), false));
            post(move |l| l.nexus_done(Done::LinkAgain(id, r)));
        }
    }
    /// A download that is tried again needs a link only the site's button gives: its page opens, and the press goes on
    /// with that very download (`Done::Link`). False: it goes another way.
    pub(super) fn nexus_opens_site_for(self: &Rc<Live>, r: &dl::Record) -> bool {
        let Some(f) = r.nexus.as_ref() else {
            return false;
        };
        let expired = !f.link_works(self.nexus_now());
        let known = self.nexus.account_known.get();
        *self.nexus.retried.borrow_mut() = (expired && !known).then(|| r.id.clone());
        // (the row said so: the site told, whatever is known of the account here)
        let opens = expired && (self.nexus_is_free() || r.error == SITE_AGAIN);
        if opens {
            self.nexus_open_site(nx::file_url(&f.domain, &f.mod_id, &f.file_id));
        }
        opens
    }
    /// When a mod's download finished here (unix seconds), as the config remembers it.
    fn nexus_downloaded_at(&self, domain: &str, game_id: &str) -> Option<i64> {
        self.shared
            .share_config()
            .nexus_downloaded
            .get(&format!("{domain}/{game_id}"))
            .and_then(|t| t.parse().ok())
    }
    /// A file of Nexus Mods was downloaded well: the endorse wait starts now.
    pub(super) fn nexus_download_done(&self, f: &dl::NexusFile) {
        let key = format!("{}/{}", f.domain, f.mod_id);
        let now_s = self.nexus_now();
        let now = now_s.to_string();
        // the mod in front: its row reads the wait from now on
        let in_front = self
            .nexus
            .modp
            .borrow()
            .as_ref()
            .is_some_and(|p| format!("{}/{}", p.row.domain, p.row.game_id) == key);
        if in_front {
            self.nexus.mod_downloaded.set(Some(now_s));
            self.nexus_menu_refresh();
        }
        let _ = self.shared.share_edit(|c| {
            c.nexus_downloaded.insert(key.clone(), now.clone());
            // the table stays small: the oldest go past 200 mods
            while c.nexus_downloaded.len() > 200 {
                let oldest = c
                    .nexus_downloaded
                    .iter()
                    .min_by_key(|(_, t)| t.parse::<i64>().unwrap_or(0))
                    .map(|(k, _)| k.clone());
                match oldest {
                    Some(k) => {
                        c.nexus_downloaded.remove(&k);
                    }
                    None => break,
                }
            }
        });
    }
    /// 1.32: the page fired an `nxm://` link (a free member pressed the site's "mod manager download" button): the
    /// site's download key goes to the API, the file to the queue, and the browser closes. The link is never logged.
    pub(super) fn nexus_nxm(self: &Rc<Live>, url: String) {
        let nx = &self.nexus;
        // the same press seen twice (the page's click and the navigation) is one download; only a fingerprint is kept
        let print = {
            use std::hash::{Hash, Hasher};
            let mut h = std::hash::DefaultHasher::new();
            url.hash(&mut h);
            h.finish()
        };
        if nx
            .nxm_last
            .borrow()
            .as_ref()
            .is_some_and(|(p, at)| *p == print && at.elapsed() < NXM_AGAIN)
        {
            return;
        }
        let link = match nx::parse_nxm(&url) {
            Ok(l) => l,
            Err(w) => {
                self.toast(w);
                return;
            }
        };
        if link.expires < self.nexus_now() {
            self.toast("The site's download link has expired: press its button again.");
            return;
        }
        if !nx.account_known.get() {
            // nothing asked for the key yet (the console just started): the press waits for it
            *nx.nxm_held.borrow_mut() = Some(url);
            self.nexus_account_ask();
            return;
        }
        drop(url);
        if !nx.has_key.get() {
            self.toast(
                "Downloads from the site need your API key: Settings \u{2192} Nexus Mods, then press the button again.",
            );
            return;
        }
        // only a game whose mods were opened from here (the helper passes on the site's own links alone; a link for
        // another game is not taken either)
        let known = *nx.domain.borrow() == link.domain
            || !self.nexus_key_of(&link.domain).is_empty()
            || self.downloads_records().iter().any(|r| {
                let f = r.nexus.as_ref();
                f.is_some_and(|f| f.same_file(&link.domain, &link.file_id))
            });
        if !known {
            self.toast(
                "The link is for a game whose mods were not opened here: open them from the game's page first.",
            );
            return;
        }
        if !nx.linking.borrow_mut().insert(link.file_id.clone()) {
            return;
        }
        *nx.nxm_last.borrow_mut() = Some((print, Instant::now()));
        // the names, when the pages here are about this very mod; else the file's number (the engine names the file)
        let same_mod: Option<ModRow> = nx
            .modp
            .borrow()
            .as_ref()
            .map(|p| p.row.clone())
            .or_else(|| nx.mod_row.borrow().clone())
            .filter(|m| m.domain == link.domain && m.game_id == link.mod_id);
        let file_name = same_mod
            .as_ref()
            .and_then(|_| {
                nx.files
                    .borrow()
                    .iter()
                    .find(|f| f.game_id == link.file_id)
                    .map(|f| {
                        if f.name.trim().is_empty() {
                            f.file_name.clone()
                        } else {
                            f.name.clone()
                        }
                    })
            })
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(|| format!("File {}", link.file_id));
        let mod_name = same_mod
            .as_ref()
            .map(|m| m.name.clone())
            .unwrap_or_else(|| format!("Mod {}", link.mod_id));
        let art = same_mod
            .as_ref()
            .map(|m| m.thumbnail.clone())
            .unwrap_or_default();
        let game_name = if *nx.domain.borrow() == link.domain {
            nx.game_name.borrow().clone()
        } else {
            String::new()
        };
        let file_id = link.file_id.clone();
        if self.nexus_api(ApiJob::FreeLink {
            link,
            file_name,
            mod_name,
            game_name,
            art,
        }) {
            self.toast("Taking the download from Nexus Mods\u{2026}");
        } else {
            nx.linking.borrow_mut().remove(&file_id);
            self.toast(NO_WORKER);
        }
        self.nexus_push();
    }
    /// The System blade's line.
    pub(super) fn nexus_blade(&self) -> String {
        let nx = &self.nexus;
        if nx.account_known.get() {
            let a = nx.account.borrow();
            if let Some(a) = a.as_ref() {
                return if a.premium {
                    format!("{} \u{b7} Premium", a.name)
                } else {
                    format!("{} \u{b7} browse and download mods", a.name)
                };
            }
        }
        let last = self.shared.share_config().nexus_last;
        if let Some((_, name)) = self.nexus_mapping(&last) {
            return format!("Mods for {name}");
        }
        "Browse and download mods".into()
    }

    // ---- what the theme asks
    pub(super) fn nexus_refresh(self: &Rc<Live>) {
        self.nexus_account_ask();
        let nx = &self.nexus;
        if nx.page.borrow().as_str() == "browse"
            && !nx.domain.borrow().is_empty()
            && nx.rows.borrow().is_empty()
            && !nx.loading.get()
            && !nx.asked_list.get()
        {
            self.nexus_list(true);
        }
        self.nexus_push();
    }
    pub(super) fn nexus_select(self: &Rc<Live>, i: i64) {
        let nx = &self.nexus;
        let count = nx.rows.borrow().len();
        if i < 0 || i as usize >= count {
            return;
        }
        nx.cursor.set(i as i32);
        self.nexus_seen_rows(i as usize);
        // the end of what is loaded is near: the next page comes
        if i as usize + 8 >= count && nx.next.borrow().is_some() {
            self.nexus_list(false);
        }
        self.nexus_push();
    }
    pub(super) fn nexus_select_file(self: &Rc<Live>, i: i64) {
        let nx = &self.nexus;
        let rows = nx.file_rows.borrow().clone();
        if i < 0 || i as usize >= rows.len() {
            return;
        }
        // a head is no row to stand on: the next file is
        let at = (i as usize..rows.len())
            .find(|k| rows[*k].is_some())
            .or_else(|| (0..i as usize).rev().find(|k| rows[*k].is_some()));
        if let Some(at) = at {
            nx.file_cursor.set(at as i32);
        }
        self.nexus_push();
    }
    pub(super) fn nexus_set_tab(self: &Rc<Live>, i: i64) {
        let n = nx::TABS.len() as i64;
        let i = ((i % n) + n) % n;
        if i as i32 == self.nexus.tab.get() && !self.nexus.rows.borrow().is_empty() {
            return;
        }
        self.nexus.tab.set(i as i32);
        self.nexus.asked_list.set(false);
        self.nexus_list(true);
        self.nexus_push();
    }
    pub(super) fn nexus_search(self: &Rc<Live>, words: &str) {
        let nx = &self.nexus;
        *nx.query.borrow_mut() = words.trim().to_string();
        nx.tab.set(nx::Tab::Search.index());
        nx.asked_list.set(false);
        self.nexus_list(true);
        self.nexus_push();
    }
    /// A key or a verb from the theme.
    pub(super) fn nexus_act(self: &Rc<Live>, what: &str) {
        let page = self.nexus.page.borrow().clone();
        match what {
            "act" => match page.as_str() {
                "mod" => self.nexus_open_files(),
                "files" => self.nexus_file_act(),
                _ if self.nexus.domain.borrow().is_empty() && self.mods_menu_on() => {
                    let key = self.nexus.key.borrow().clone();
                    self.accept();
                    self.nexus_for_game(&key);
                }
                _ => self.nexus_open_mod(),
            },
            "open" => self.nexus_open_mod(),
            "files" => self.nexus_open_files(),
            "download" => self.nexus_file_act(),
            "x" => match page.as_str() {
                "mod" | "files" => self.nexus_open_site(self.nexus_mod_url()),
                _ => self.nexus_search_ask(),
            },
            "search" => self.nexus_search_ask(),
            "site" => self.nexus_open_site(if page == "browse" {
                self.nexus_game_url()
            } else {
                self.nexus_mod_url()
            }),
            "y" | "sort" => {
                let nx = &self.nexus;
                if page == "browse" && nx::Tab::at(nx.tab.get()) == nx::Tab::Search {
                    nx.sort.set((nx.sort.get() + 1) % SORTS.len());
                    nx.asked_list.set(false);
                    self.nexus_list(true);
                }
            }
            "start" => {
                let open = (page == "browse" && !self.nexus.domain.borrow().is_empty())
                    || (page == "mod" && self.nexus.modp.borrow().is_some());
                if open {
                    let key = self.nexus.key.borrow().clone();
                    self.open_layer("submenu", &format!("{MENU}{key}"));
                }
            }
            "tab:next" => self.nexus_set_tab(i64::from(self.nexus.tab.get()) + 1),
            "tab:back" => self.nexus_set_tab(i64::from(self.nexus.tab.get()) - 1),
            "more" => self.nexus_list(false),
            // 1.32: the Endorse row and "Look again" of the Mod page, as a theme may send them straight
            "endorse" => {
                if page == "mod" {
                    self.nexus_endorse();
                }
            }
            "reload" => {
                if page == "mod" {
                    let row = self.nexus.mod_row.borrow().clone();
                    if let Some(row) = row {
                        self.nexus_reopen_mod(row);
                    }
                }
            }
            "back" => {
                let nx = &self.nexus;
                match page.as_str() {
                    "files" => {
                        *nx.page.borrow_mut() = "mod".into();
                        nx.files_round.set(nx.files_round.get() + 1);
                        nx.files_loading.set(false);
                        self.nexus_push();
                    }
                    "mod" => {
                        *nx.page.borrow_mut() = "browse".into();
                        nx.mod_round.set(nx.mod_round.get() + 1);
                        nx.mod_loading.set(false);
                        self.nexus_push();
                    }
                    _ => {}
                }
            }
            other => tracing::debug!("nexus: unknown act {other}"),
        }
    }
    fn nexus_mod_url(&self) -> String {
        let nx = &self.nexus;
        let row = nx
            .modp
            .borrow()
            .as_ref()
            .map(|p| p.row.clone())
            .or_else(|| nx.mod_row.borrow().clone());
        match row {
            Some(m) => nx::mod_url(&m.domain, &m.game_id),
            None => self.nexus_game_url(),
        }
    }
    fn nexus_game_url(&self) -> String {
        format!(
            "https://www.nexusmods.com/games/{}",
            self.nexus.domain.borrow()
        )
    }
    fn nexus_open_mod(self: &Rc<Live>) {
        let row = {
            let rows = self.nexus.rows.borrow();
            usize::try_from(self.nexus.cursor.get())
                .ok()
                .and_then(|i| rows.get(i).cloned())
        };
        let Some(row) = row else { return };
        self.nexus_reopen_mod(row);
    }
    /// The Mod page of `row`, asked for afresh (its files and pictures go).
    fn nexus_reopen_mod(self: &Rc<Live>, row: ModRow) {
        let nx = &self.nexus;
        *nx.page.borrow_mut() = "mod".into();
        *nx.modp.borrow_mut() = None;
        nx.mod_failed.borrow_mut().clear();
        *nx.big.borrow_mut() = None;
        nx.files.borrow_mut().clear();
        nx.file_rows.borrow_mut().clear();
        nx.file_cursor.set(-1);
        nx.files_failed.borrow_mut().clear();
        nx.files_partial.set(false);
        nx.files_round.set(nx.files_round.get() + 1);
        nx.files_loading.set(false);
        nx.mod_round.set(nx.mod_round.get() + 1);
        *nx.mod_row.borrow_mut() = Some(row.clone());
        let sent = self.nexus_api(ApiJob::Mod {
            round: nx.mod_round.get(),
            domain: row.domain.clone(),
            game_id: row.game_id.clone(),
            row,
        });
        if sent {
            nx.mod_loading.set(true);
        } else {
            *nx.mod_failed.borrow_mut() = NO_WORKER.into();
        }
        self.nexus_push();
    }
    fn nexus_open_files(self: &Rc<Live>) {
        let nx = &self.nexus;
        let Some(p) = nx.modp.borrow().clone() else {
            return;
        };
        if !nx.has_key.get() {
            self.toast(NO_KEY);
            return;
        }
        *nx.page.borrow_mut() = "files".into();
        if nx.files.borrow().is_empty() && !nx.files_loading.get() {
            nx.files_failed.borrow_mut().clear();
            nx.files_round.set(nx.files_round.get() + 1);
            let sent = self.nexus_api(ApiJob::Files {
                round: nx.files_round.get(),
                mod_id: p.row.id.clone(),
            });
            if sent {
                nx.files_loading.set(true);
            } else {
                *nx.files_failed.borrow_mut() = NO_WORKER.into();
            }
        }
        self.nexus_push();
    }
    /// A on a file: the link for a Premium member (into the queue), the site for anyone else.
    fn nexus_file_act(self: &Rc<Live>) {
        let nx = &self.nexus;
        let file = {
            let files = nx.files.borrow();
            let rows = nx.file_rows.borrow();
            usize::try_from(nx.file_cursor.get())
                .ok()
                .and_then(|i| rows.get(i).copied().flatten())
                .and_then(|i| files.get(i).cloned())
        };
        let Some(file) = file else { return };
        if !file.cleared {
            self.toast("The site has quarantined this file.");
            return;
        }
        let Some(p) = nx.modp.borrow().clone() else {
            return;
        };
        if self.nexus_premium() && file.manager_ok {
            if !nx.linking.borrow_mut().insert(file.game_id.clone()) {
                return;
            }
            let sent = self.nexus_api(ApiJob::Link {
                domain: p.row.domain.clone(),
                file: file.clone(),
                mod_game_id: p.row.game_id.clone(),
                mod_name: p.row.name.clone(),
                game_name: nx.game_name.borrow().clone(),
                art: p.row.thumbnail.clone(),
            });
            if !sent {
                nx.linking.borrow_mut().remove(&file.game_id);
                self.toast(NO_WORKER);
            }
            self.nexus_push();
        } else {
            self.nexus_open_site(nx::file_url(&p.row.domain, &p.row.game_id, &file.game_id));
        }
    }
    /// X on Browse: the pad keyboard for the words to search for.
    fn nexus_search_ask(self: &Rc<Live>) {
        if self.nexus.domain.borrow().is_empty() {
            return;
        }
        let v: Vec<char> = self.nexus.query.borrow().chars().collect();
        self.put("TextEntry", "title", s("Search Nexus Mods"));
        self.put(
            "TextEntry",
            "hint",
            s(&format!(
                "Mods for {}: a name or a few words",
                self.nexus.game_name.borrow()
            )),
        );
        self.type_in(
            "text-entry",
            Entry {
                owner: "nexus-search".into(),
                cursor: v.len(),
                value: v,
                shift: false,
                page: "alpha",
            },
        );
    }
    /// What was typed for an owner of this page's: the search words, or the key (checked, then kept by the workers).
    pub(super) fn nexus_typed(self: &Rc<Live>, owner: &str, v: &str) -> Result<(), String> {
        match owner {
            "nexus-search" => {
                self.nexus_search(v);
                Ok(())
            }
            "form:nexus-key" => {
                // nothing typed removes the key (the row's help says so); anything else must look like one
                let k = v.trim();
                if !k.is_empty() {
                    nx::key_looks_right(k).map_err(str::to_string)?;
                }
                if self.trial {
                    return Ok(());
                }
                let keys = self.nexus_workers().and_then(|w| w.keys.clone());
                let Some(keys) = keys else {
                    return Err("The keyring is not available in this run.".into());
                };
                let nx = &self.nexus;
                let key = (!k.is_empty()).then(|| k.to_string());
                *nx.pending_key.borrow_mut() = key.clone();
                nx.account_known.set(false);
                nx.account_asked.set(true);
                if keys.send(KeyJob::Write(key)).is_err() {
                    nx.account_known.set(true);
                    self.nexus_ext_flush(Some("The keyring worker is not running."));
                    return Err("The keyring worker is not running.".into());
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }
    /// The page of the site in the console's browser (the Apps channel's): a new tab when it runs, else it starts there.
    pub(super) fn nexus_open_site(self: &Rc<Live>, url: String) {
        if self.trial {
            self.toast("The browser does not open in a trial run.");
            return;
        }
        if lco_core::apps::find("browser").is_none() || lco_core::apps::browser().is_none() {
            self.toast(lco_core::apps::MISSING_TEXT);
            return;
        }
        let key = lco_core::apps::key("browser");
        if self.running_keys().contains(&key) {
            // a running browser takes the page as a tab; a page kept for a cold start would open at the wrong time
            if !web::send(&lco_core::browser::link::Cmd::TabNew {
                url: Some(url.clone()),
            }) {
                self.toast("The browser did not take the page.");
            }
        } else {
            *self.nexus.open_url.borrow_mut() = Some(url);
        }
        self.launch(&key);
    }

    // ---- the menu (Start on Browse) and its rows
    pub(super) fn nexus_menu(&self, _key: &str) -> bool {
        let nx = &self.nexus;
        if nx.domain.borrow().is_empty() {
            return false;
        }
        if nx.page.borrow().as_str() == "mod" {
            return self.nexus_mod_menu();
        }
        let game = nx.game_name.borrow().clone();
        let mut l = vec![];
        let other = self.act(
            "nexus.other",
            &format!("Another Nexus page for {game}"),
            "swap",
        );
        let count = {
            let c = nx.candidates.borrow();
            if c.0 == *nx.key.borrow() {
                c.1.len()
            } else {
                0
            }
        };
        l.push(with(
            &other,
            &[(
                "hint",
                s(&if count > 1 {
                    format!("{count} pages have a name like it")
                } else {
                    "looks the name up again".to_string()
                }),
            )],
        ));
        l.push(self.act(
            "nexus.adult",
            if self.nexus_adult() {
                "Hide adult mods"
            } else {
                "Show adult mods"
            },
            "eye",
        ));
        l.push(self.act("nexus.refresh", "Look again", "refresh"));
        l.push(self.act("nexus.site", "Open on the site", "source-web"));
        l.push(self.act(
            "nexus.key",
            if nx.has_key.get() {
                "Change the API key"
            } else {
                "Enter an API key"
            },
            "settings",
        ));
        self.put("Actions", "menu", rows(l));
        self.put("Actions", "menu-title", s("Nexus Mods"));
        self.put("Actions", "menu-target-kind", s("game"));
        self.put("Actions", "menu-target-id", s(&nx.key.borrow()));
        self.put("Actions", "menu-depth", n(2.0));
        self.menu_subtitle();
        true
    }
    /// 1.32: Start on the Mod page: endorse, the files, the site, a fresh look.
    fn nexus_mod_menu(&self) -> bool {
        let nx = &self.nexus;
        let Some(p) = nx.modp.borrow().clone() else {
            return false;
        };
        let now = self.nexus_now();
        let status = self.nexus_endorse_status(&p.row.domain, &p.row.game_id);
        let downloaded = nx.mod_downloaded.get();
        let words = nx::endorse_words(&status, downloaded, now);
        let (label, hint) = if !nx.has_key.get() {
            (
                "Endorse",
                "needs an API key (Settings, Nexus Mods)".to_string(),
            )
        } else if words == "Endorsed" {
            ("Endorsed", "you endorsed this mod".to_string())
        } else if let Some(left) = words.strip_prefix("Endorse in ") {
            ("Endorse", format!("{left} to go after the download"))
        } else if downloaded.is_some() {
            ("Endorse", "thank the author".to_string())
        } else {
            ("Endorse", "15 min after a download".to_string())
        };
        let mut l = vec![];
        l.push(with(
            &self.act("nexus.endorse", label, "star"),
            &[("hint", s(&hint))],
        ));
        if nx.has_key.get() {
            l.push(self.act("nexus.files", "Files", "folder"));
        }
        l.push(self.act("nexus.site", "Open on the site", "source-web"));
        l.push(self.act("nexus.reload", "Look again", "refresh"));
        self.put("Actions", "menu", rows(l));
        self.put("Actions", "menu-title", s(&p.row.name));
        self.put("Actions", "menu-target-kind", s("game"));
        self.put("Actions", "menu-target-id", s(&nx.key.borrow()));
        self.put("Actions", "menu-depth", n(2.0));
        self.menu_subtitle();
        true
    }
    /// 1.32: the Endorse row: the site's rule is checked here first (a download, then 15 minutes), then asked.
    fn nexus_endorse(self: &Rc<Live>) {
        let nx = &self.nexus;
        let Some(p) = nx.modp.borrow().clone() else {
            return;
        };
        if !nx.has_key.get() {
            self.toast(NO_KEY);
            return;
        }
        let status = self.nexus_endorse_status(&p.row.domain, &p.row.game_id);
        if status == "Endorsed" {
            self.toast(lco_media::nexus::ALREADY_ENDORSED);
            return;
        }
        let words = nx::endorse_words(&status, nx.mod_downloaded.get(), self.nexus_now());
        if let Some(left) = words.strip_prefix("Endorse in ") {
            self.toast(&format!(
                "Nexus Mods allows it 15 minutes after the download: {left} to go."
            ));
            return;
        }
        if nx.endorsing.replace(true) {
            return;
        }
        if self.nexus_api(ApiJob::Endorse {
            domain: p.row.domain.clone(),
            game_id: p.row.game_id.clone(),
            version: p.row.version.clone(),
        }) {
            self.toast("Endorsing\u{2026}");
        } else {
            nx.endorsing.set(false);
            self.toast(NO_WORKER);
        }
    }
    /// A row of the menu, or "game.mods" of a game's Options. False: none of these.
    pub(super) fn nexus_invoke(self: &Rc<Live>, id: &str, key: &str) -> bool {
        match id {
            "nexus.endorse" => {
                self.close_layer();
                self.nexus_endorse();
            }
            "nexus.files" => {
                self.close_layer();
                self.nexus_open_files();
            }
            "nexus.reload" => {
                self.close_layer();
                let row = self.nexus.mod_row.borrow().clone();
                if let Some(row) = row {
                    self.nexus_reopen_mod(row);
                }
            }
            "game.mods" => {
                self.close_layer();
                self.nexus_for_game(key);
            }
            "nexus.other" => {
                self.close_layer();
                let nx = &self.nexus;
                let (key, name) = (nx.key.borrow().clone(), nx.game_name.borrow().clone());
                // the candidates count only when they were found for this very game
                let games = {
                    let c = nx.candidates.borrow();
                    if !key.is_empty() && c.0 == key {
                        c.1.clone()
                    } else {
                        vec![]
                    }
                };
                if games.len() > 1 {
                    let here = games
                        .iter()
                        .position(|g| g.domain == *nx.domain.borrow())
                        .unwrap_or(0);
                    let at = (here + 1) % games.len();
                    self.nexus_ask_game(Asked {
                        key,
                        name,
                        games,
                        at,
                    });
                } else if !key.is_empty() {
                    let lib_name = self
                        .values
                        .borrow()
                        .get(&key)
                        .map(|g| text(&field(g, "name")))
                        .unwrap_or(name);
                    if self.nexus_api(ApiJob::Games {
                        key,
                        name: lib_name.clone(),
                    }) {
                        self.toast(&format!("Looking up {lib_name} on Nexus Mods\u{2026}"));
                    } else {
                        self.toast(NO_WORKER);
                    }
                } else {
                    self.toast("This list came from a walk, not from a library game.");
                }
            }
            "nexus.adult" => {
                self.close_layer();
                let on = !self.nexus_adult();
                let _ = self.shared.share_edit(|c| c.nexus_adult = on);
                self.toast(if on {
                    "Adult mods are shown."
                } else {
                    "Adult mods are hidden."
                });
                self.nexus.asked_list.set(false);
                self.nexus_list(true);
                self.nexus_push();
            }
            "nexus.refresh" => {
                self.close_layer();
                self.nexus.asked_list.set(false);
                self.nexus_list(true);
            }
            "nexus.site" => {
                self.close_layer();
                let url = if self.nexus.page.borrow().as_str() == "browse" {
                    self.nexus_game_url()
                } else {
                    self.nexus_mod_url()
                };
                self.nexus_open_site(url);
            }
            "nexus.key" => {
                self.close_layer();
                self.go("settings", "nexus", "");
            }
            _ => return false,
        }
        true
    }

    // ---- the Settings page "nexus"
    pub(super) fn nexus_page(&self) -> Vec<Value> {
        self.nexus_account_ask();
        let nx = &self.nexus;
        let mut out = vec![];
        let state = if nx.has_key.get() {
            "Entered"
        } else if nx.account_known.get() {
            "Not entered"
        } else {
            "Checking\u{2026}"
        };
        out.push(self.row(
            "nexus-key",
            "text",
            "API key",
            &[
                ("text", s(state)),
                (
                    "help",
                    s("Your personal key from nexusmods.com: your avatar, Settings, API keys. It is kept in the system keyring and sent to Nexus Mods only. Ctrl+V pastes. Enter nothing to remove it."),
                ),
            ],
        ));
        let adult = self.nexus_adult();
        let l = vec![
            ("hide".to_string(), "Hidden".to_string()),
            ("show".to_string(), "Shown".to_string()),
        ];
        out.push(self.row(
            "nexus-adult",
            "choice",
            "Adult mods",
            &[
                ("choices", self.choices(&l)),
                ("selected", n(if adult { 1.0 } else { 0.0 })),
                ("text", s(if adult { "Shown" } else { "Hidden" })),
                (
                    "help",
                    s("Mods the site marks as adult. Hidden unless you choose otherwise."),
                ),
            ],
        ));
        {
            let mut t = self.told.borrow_mut();
            let line = self.nexus_account_line();
            if !line.is_empty() {
                t.fact("Account", &line);
            }
            let a = nx.account.borrow();
            if let Some(a) = a.as_ref() {
                t.fact(
                    "Membership",
                    if a.premium {
                        "Premium: downloads start in the console"
                    } else if a.supporter {
                        "Supporter: downloads open on the site"
                    } else {
                        "Free: downloads open on the site"
                    },
                );
            }
            let last = self.shared.share_config().nexus_last;
            if let Some((_, name)) = self.nexus_mapping(&last) {
                t.fact("Last game", &name);
            }
            t.foot = format!(
                "Browse from the page of a game that has a mod manager, under Mods. {}",
                self.queue_where()
            );
        }
        out
    }
    pub(super) fn nexus_choose(self: &Rc<Live>, id: &str, i: usize) {
        if id != "nexus-adult" {
            return;
        }
        let on = i == 1;
        if self.shared.share_edit(|c| c.nexus_adult = on) {
            self.show_form();
            if !self.nexus.domain.borrow().is_empty() {
                self.nexus.asked_list.set(false);
                self.nexus_list(true);
            }
            self.nexus_push();
        }
    }

    /// The walk's "nexus DOMAIN NAME" step: the pages for a game without a library tile (the canned answers of a trial).
    pub(crate) fn step_nexus(self: &Rc<Live>, domain: &str, name: &str) {
        if domain.is_empty() {
            return;
        }
        let nx = &self.nexus;
        self.nexus_reset_lists();
        nx.key.borrow_mut().clear();
        *nx.domain.borrow_mut() = domain.to_string();
        *nx.game_name.borrow_mut() = if name.is_empty() {
            domain.to_string()
        } else {
            name.to_string()
        };
        nx.tab.set(0);
        self.go("home", "", "nexus");
    }
}

#[cfg(test)]
mod link_tests {
    use super::*;

    #[test]
    fn a_link_works_as_long_as_the_site_says_or_a_little_less_than_four_hours() {
        let now = 1_797_213_600; // 2026-12-14T02:00:00Z
        assert_eq!(works_until("2026-12-14T05:00:00Z", now), now + 3 * 3600);
        for odd in ["", "soon", "2026-12-14T01:00:00Z"] {
            let t = works_until(odd, now);
            assert!(
                t > now + 3 * 3600 && t < now + 4 * 3600,
                "{odd}: {}",
                t - now
            );
        }
    }

    #[test]
    fn why_there_is_no_new_link_never_quotes_an_address() {
        for e in [
            SourceError::NotFound,
            SourceError::Unauthorized("https://x/?key=K".into()),
            SourceError::RateLimited(Some(60)),
            SourceError::Unavailable("https://x/?key=K".into()),
            SourceError::Other("https://x/?key=K".into()),
        ] {
            assert!(!link_words(&e).contains("key="), "{e:?}");
        }
    }
}
