//! What stands between the theme and the machine: the navigation, the library, the controller, sounds, Lutris, the avatars.
//! A stand-in for the app, for trying the NXE theme before the app has it. Lutris' data is read; only favourites, categories and hidden games are written (organize.rs). SPDX-License-Identifier: GPL-3.0-only
use crate::avatar_host::{Asked, AvatarHost, list, push};
use crate::data::{self, Row};
use crate::heroes::{Ask, Cover, Heroes, Kind, Program, Said, find_program};
use crate::organize;
use lco_audio::{
    Audio, Cmd,
    chain::{MusicChain, SoundChain, ThemeAudio},
};
use lco_avatar::bridge::Todo;
use lco_avatar::host::Asker;
use lco_avatar::look::Stage;
use lco_core::categories::{Flag, Writer};
use lco_core::guide_menu::MORE_ROW;
use lco_core::guide_pictures::square_covers;
use lco_core::guide_sound::CAPTURE;
use lco_core::launch::Launcher;
use lco_core::paths::LutrisPaths;
use lco_core::tracker::{RunningGame, SteamPhase, Tracker, TrackerConfig, TrackerEvent};
use lco_desktop::layout_apply;
use lco_input::repeat::Repeater;
use lco_input::{Dir, PadEvent};
use lco_parts::parts::LUTRIS;
use slint::platform::{Key, WindowEvent};
use slint::{
    Color, Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, Timer, TimerMode,
    VecModel,
};
use slint_interpreter::{ComponentHandle, ComponentInstance, Struct, Value, Weak};
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

mod access;
mod answers;
mod arrival;
mod art;
mod attract;
mod avatars;
mod batteries;
mod brave_swap;
mod calib;
mod call_off;
mod captures;
mod channels;
mod chords;
mod collage;
mod collections;
mod comes_back;
mod controller;
mod downloads;
mod e3spike;
mod entrance;
mod ext;
mod ext_bridge;
mod ext_form;
mod favourites;
mod forms;
mod friends;
mod friends_art;
mod front_cover;
mod gallery;
mod guide_cards;
mod guide_menu;
mod halt;
mod heap;
mod hero;
mod hidden_page;
mod home_tile;
mod hot;
mod idle;
mod intros;
mod launch;
mod layout;
mod nexus;
mod notices;
pub(crate) use layout::release_pads;
mod logo;
mod logo_edit;
mod lutris_page;
mod media_icons;
mod memory_log;
mod modes;
mod modman;
mod mods;
mod mods_menu;
mod music;
mod order;
mod org;
mod overlay;
mod own_memory;
mod own_pictures;
mod pads;
mod page;
mod parts;
mod played;
mod playing;
mod power;
mod presentmon;
mod quit;
mod reclaim;
mod saves;
mod saves_page;
mod search;
mod shaders;
mod shaders_game;
mod shaders_words;
mod share;
mod shared;
mod side;
mod spotify;
mod start_page;
mod starts;
mod steam;
mod tester;
mod theme_page;
mod under;
mod unlocks;
mod update_page;
mod update_page_words;
mod updates;
mod updates_words;
mod web;
use call_off::Again;
use lco_services::start_page::StartPage;
use start_page::SLOW;

const ME: Asker = Asker::Window(1);
/// What NXE announces always. "saves" comes with Ludusavi (`features`): since theme API 1.14 NXE fills `Saves`.
const FEATURES: [&str; 7] = [
    "space", "audio", "avatar", "overlay", "music", "online", "artwork",
];

/// What NXE announces: its own, PresentMon when it is there to be used, the graphics modes when it keeps them, and the
/// save backups when Ludusavi is there (1.14).
fn features(modes: bool, saves: bool, overlay: bool) -> Vec<&'static str> {
    let mut v = FEATURES.to_vec();
    if !overlay {
        v.retain(|f| *f != "overlay");
    }
    if saves {
        v.push("saves");
    }
    if presentmon::available() {
        v.push("presentmon");
    }
    if shaders::available() {
        v.push("shaders");
    }
    if modes {
        v.push("modes");
    }
    if share::program().is_some() {
        v.push("share");
    }
    // 1.30: the download queue is always there (its page says when the engine is not)
    v.push("downloads");
    // 1.31: Nexus Mods is always there (its page says what it needs)
    v.push("nexus");
    // 1.38: so is the page of a game's mods (it opens when a mod manager looks after the game)
    v.push("mods");
    v
}

#[derive(Clone, Default, PartialEq, Debug)]
struct Place {
    route: String,
    params: String,
    page: String,
}

#[derive(Clone, PartialEq, Debug)]
enum View {
    All,
    Recent,
    Favourites,
    Category(String),
    Source(String),
    Hidden,
}

// the text being typed on the keyboard (shared with the in-game overlay)
use lco_core::osk::Entry;

/// the list of categories of a game, while it is open
struct Chosen {
    id: i64,
    key: String,
    name: String,
    /// a category stays in the list when its last game leaves it
    names: Vec<String>,
}

/// What a launch does before anything else
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum First {
    /// Lutris was asked.
    Nothing,
    /// Steam has to start.
    Steam,
    /// Everybody gets an Xbox controller.
    Pads,
}

struct Launching {
    key: String,
    since: Instant,
    seen: bool,
    away: bool,
    /// Steam works on this launch (its group is [`SteamPhase::Launching`]): the launch does not
    /// time out, the splash says what Steam does
    steam: bool,
    /// Steam worked on this launch at some time: a launch that times out says so on the splash
    steamed: bool,
    /// the game's Steam appid: from its library row (a Steam game), else from its Steam group
    appid: Option<u32>,
    /// the Steam bridge shows Steam at work on `appid` (it may update the game after a running Steam
    /// took the launch over, with no group of the console's left): the launch does not time out
    busy: bool,
    /// this launch and no other: a Steam start that ends late only goes on with the launch it was for
    token: u64,
    /// the console still waits for the Steam it started, Lutris is not asked yet: the splash says
    /// "Starting Steam..." (or that Steam waits for a sign-in), and the "still starting" hint (which
    /// counts from the call of Lutris) and the launch timeout stay off
    steam_wait: bool,
    /// Lutris has the game, and has not said that it cannot start it: it may come
    asked: bool,
    /// the Lutris that was asked has ended
    lutris_ended: bool,
    /// once the game runs: whether its start page still waits for its window
    page: Option<StartPage>,
}

/// So long after its start script has ended an app's browser is seen, or it is not there.
const APP_COMES: Duration = Duration::from_secs(5);

/// The next [`Launching::token`].
fn next_launch_token() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

pub struct Live {
    c: Weak<ComponentInstance>,
    home: PathBuf,
    /// the folder of NXE, whatever theme is shown
    dir: PathBuf,
    /// the folder of the theme that is shown: its sounds, signs, pictures and music (`dir` for NXE)
    look: PathBuf,
    /// what the user puts in place of the theme's own files: `my-files` for NXE, `user-assets/<id>` for another theme
    mine: PathBuf,
    files: PathBuf,
    themes: Vec<crate::ThemeRow>,
    /// 9b.2: the id of the API theme that is shown; `None`: NXE's own scene
    theme_id: Option<String>,
    version: String,
    /// the theme that was chosen: the console starts again with it
    wanted: RefCell<Option<String>>,
    /// the choice has ended the loop: no later press changes it any more
    leaving: Cell<bool>,
    /// the manifest of the theme that is shown (`manifest.rs`)
    toml: toml::Table,
    /// the parameters a theme of the Theme API declares itself: their values are kept for it alone. None for NXE
    own_params: BTreeSet<String>,
    /// the names the theme has a sound for
    sound_names: BTreeSet<String>,
    blank: BTreeMap<String, Value>,
    stack: RefCell<Vec<Place>>,
    /// something was written on a game's page: the place behind it shows what was before
    behind_old: Cell<bool>,
    /// what the pages under the one in front stood on (`under.rs`)
    under: under::Under,
    layers: RefCell<Vec<(String, String)>>,
    memory: RefCell<HashMap<String, i32>>,
    /// 1.21: the cards of the figures page as last put (`Avatar.cards`), and the expression each place's figure shows (LB/RB in the editor)
    figure_cards: RefCell<Vec<lco_core::avatar_page::FigureCard>>,
    faces: RefCell<HashMap<String, i32>>,
    pictures: RefCell<HashMap<String, Image>>,
    last_hints: RefCell<String>,
    leave_timer: RefCell<Option<Timer>>,
    /// a route change that waits for the answer to "Leave without saving?" of the Rules editor: the stack it makes and
    /// its action (E3-5f.1)
    rules_leave: RefCell<lco_org::LeaveGate<(Vec<Place>, String)>>,
    toast_timer: RefCell<Option<Timer>>,
    /// the Undo the toast on screen offers after an organize write (E3-5e.4)
    pub(crate) org_undo: RefCell<Option<lco_org::OrgUndoSpec>>,
    /// what the pending Undo puts back ("Playlist Trial one added"): the last row of the context menu reads "Undo: <what>"
    pub(crate) org_undo_what: RefCell<String>,
    /// `ToastItem.serial`: rises with every toast
    toast_serial: Cell<i32>,
    /// what came by itself (`notices.rs`)
    notices: notices::Notices,
    /// the sound that was played last, and when
    heard: RefCell<Option<(String, Instant)>>,
    /// 1.21: the facts of the profile as the host made them, and where the profile block's turn stands in them
    facts: RefCell<Vec<Value>>,
    fact_at: Cell<usize>,
    start_timer: RefCell<Option<Timer>>,
    down_timer: RefCell<Option<Timer>>,
    timers: RefCell<Vec<Timer>>,
    repeat: RefCell<Repeater>,
    repeat_timer: Timer,
    /// the right stick as a direction pad, while a small menu of the guide is open (1.39)
    menu_nav: RefCell<lco_input::deadzone::StickNav>,
    set: RefCell<toml::Table>,
    shared: shared::Shared,
    rows: RefCell<Vec<Row>>,
    #[allow(clippy::type_complexity)]
    art: RefCell<BTreeMap<i64, (Option<Image>, Image, bool)>>,
    values: RefCell<BTreeMap<String, Value>>,
    view: RefCell<View>,
    /// the ids of `Library.tabs`, in order
    tabs: RefCell<Vec<String>>,
    sort: RefCell<(String, bool)>,
    group: RefCell<String>,
    /// 1.21: the games of each group of `Library.groups`, for `Library.selected-row`
    row_lens: RefCell<Vec<usize>>,
    /// 1.53: `Library.side` (`side.rs`)
    side: side::Side,
    /// the group and the place in it a row was chosen at (`Library.select-row`)
    group_at: Cell<Option<(usize, usize)>>,
    selected: RefCell<String>,
    entry: RefCell<Option<Entry>>,
    /// what the keyboard's rows were made for: page, shift
    osk: Cell<Option<(&'static str, bool)>>,
    dialog: RefCell<String>,
    /// the past creation the box "Remove this avatar?" is about
    forgetting: RefCell<String>,
    form: Cell<usize>,
    /// where the shown form stands inside (API 1.21 `Form.level`): the page's rows or the list of pages, a row's choices
    form_state: Cell<lco_core::form_level::State>,
    avatar: OnceCell<Rc<AvatarHost>>,
    audio: Audio,
    paths: LutrisPaths,
    /// `None`: nothing of Lutris' can be written
    writer: Option<Writer>,
    writing: Cell<bool>,
    chosen: RefCell<Option<Chosen>>,
    /// the collection the Collections page edits: it stays in the list while it has no games
    coll: RefCell<Option<String>>,
    /// the game menu shows SteamGrid, Save backups, Hide game ... under "More options"
    menu_more: Cell<bool>,
    /// the game that was chosen before the menu of a game came up (`menu_gone`)
    menu_before: RefCell<Option<String>>,
    /// those rows, for the small menu they are in since 1.39 (`guide_menu.rs`)
    menu_under: RefCell<Vec<Value>>,
    /// Search was asked for by the in-game overlay: closing it with B shows that overlay again (see search.rs)
    search_back: Cell<bool>,
    launcher: RefCell<Result<Launcher, String>>,
    tracker: RefCell<Option<Tracker>>,
    running: RefCell<Vec<RunningGame>>,
    /// Steam games whose game process is not there yet (Steam starts, updates the game or asks):
    /// not running games, the launch splash stays for them ([`SteamPhase::Launching`])
    steam_starting: RefCell<Vec<RunningGame>>,
    /// the pids of the last games that ended, for the console's raise when the overlay closes after
    /// them ([`Mode::IfIdle`](lco_desktop::activate::Mode::IfIdle) treats their windows as idle)
    ended: RefCell<Vec<u32>>,
    /// the running game paused or muted while the guide or the console is in front
    halt: halt::Halt,
    /// 1.51: the way from a game to the console
    arrival: arrival::Arrival,
    /// the way to another look (`entrance.rs`)
    entrance: entrance::Entrance,
    /// Home after a game
    comes_back: comes_back::ComesBack,
    launching: RefCell<Option<Launching>>,
    coming: RefCell<Vec<playing::Coming>>,
    /// the launches that were called off after Lutris had been asked
    called_off: RefCell<Vec<call_off::CalledOff>>,
    /// the games that were quit from the guide, until nothing is left of them
    quits: quit::Quits,
    call_off_timer: Timer,
    /// what the tracker said last, with the games of those launches
    tracker_said: RefCell<Vec<RunningGame>>,
    /// the games that ran a moment ago, by key
    ran: RefCell<Vec<String>>,
    /// what the console knows better than Lutris about when a game was played, by its id
    played: RefCell<HashMap<i64, played::Seen>>,
    library_timer: Timer,
    focused: Cell<bool>,
    pad: Cell<bool>,
    connected_pads: Cell<usize>,
    last_input: Cell<Instant>,
    trial: bool,
    /// reads the battery and the network now and then
    machine: RefCell<lco_desktop::machine::Watch>,
    trial_games: RefCell<Vec<(String, Instant)>>,
    quiet: Cell<bool>,
    stage: Cell<Stage>,
    stopping: RefCell<String>,
    heroes: OnceCell<Heroes>,
    /// the large covers, and their folder
    covers: OnceCell<Heroes>,
    covers_dir: PathBuf,
    /// the square covers, and their folder: the small pictures of the games are made of them
    squares: OnceCell<Heroes>,
    squares_dir: PathBuf,
    /// the theme shows the games as squares (1.50, `[covers] shape`): they are its covers, too
    square: bool,
    /// what the theme wants of the guide's rows (1.53, `[guide]`)
    wishes: lco_core::guide_menu::Wishes,
    /// the rows are made anew after some have come
    covers_timer: Timer,
    /// the game whose wide picture is to stand behind the horizon, 0 = none
    hero: Cell<i64>,
    /// the one that was shown last
    hero_shown: Cell<i64>,
    /// its logo does not lie on it
    hero_bare: Cell<bool>,
    /// unpacked ones, the newest last
    hero_kept: RefCell<Vec<(i64, Image)>>,
    hero_timer: Timer,
    hero_late: Timer,
    hero_told: Cell<bool>,
    /// the logos that lie on those pictures, as `hero_shown` and `hero_kept`
    logos: OnceCell<Heroes>,
    home_tile: home_tile::HomeTile,
    /// the upright cover of the game in front (1.56, `[pictures] front`)
    front_cover: front_cover::FrontCover,
    logo_shown: Cell<i64>,
    /// the game whose logo is being put somewhere else, 0 = none
    logo_edit: Cell<i64>,
    /// the places as they were when the editor opened: the game's own and the one of all games
    logo_was: Cell<Option<(Option<logo::LogoBox>, logo::LogoBox)>>,
    logo_kept: RefCell<Vec<(i64, Image)>>,
    /// 1.21: the logo editor's draft while the page is open, and the theme's layout it was last told
    logo_draft: Cell<Option<lco_core::logo_draft::Draft>>,
    logo_frame: Cell<Option<lco_core::logo_draft::Frame>>,
    /// the wide covers; the game in front, 0 = none
    wides: OnceCell<Heroes>,
    wide: Cell<i64>,
    /// unpacked ones with their marks, the newest last
    wide_kept: RefCell<Vec<(i64, String, Image)>>,
    /// End 3 typed layer: the only path (E3-5d.2), every write and callback goes through it
    spike: e3spike::Spike,
    /// what stands in the three slots of `WideCovers`: the game, its mark and its place in the row
    wide_slots: RefCell<lco_core::wide_slots::WideSlots>,
    wide_timer: Timer,
    art_menu: art::Art,
    collage: collage::Collage,
    page: page::Page,
    saves: saves::Saves,
    modes: modes::Modes,
    /// what the form being built tells and that cannot be chosen (forms::Told)
    told: RefCell<forms::Told>,
    launching_with: launch::Launch,
    layout: layout::Lay,
    /// the controller settings pages (see pads.rs)
    pads: pads::Host,
    chords: RefCell<chords::Driver>,
    /// the hold of a chord that runs after a time (Guide + Y turns the controller off)
    chord_timer: Timer,
    order: order::Host,
    tester: tester::Host,
    /// 1.26: the stick calibration wizard
    calib: calib::Host,
    attract: attract::Attract,
    heap: heap::Heap,
    music: music::Music,
    power: power::Power,
    ext: ext::Ext,
    steam: steam::Steam,
    spotify: spotify::Spotify,
    intros: intros::Intros,
    presentmon: presentmon::PresentMon,
    /// Steam's memory while a game runs
    reclaim: reclaim::Reclaim,
    /// the console's own memory while it is behind a game or a window
    own_memory: own_memory::OwnMemory,
    /// a record of it over hours, when somebody asked for one
    memory_log: memory_log::MemoryLog,
    shaders: shaders::Shaders,
    /// 1.30: the download queue
    downloads: downloads::Downloads,
    /// 1.31: Nexus Mods
    nexus: nexus::Nexus,
    /// 1.38: a game's mods as a list
    modman: modman::ModMan,
    /// 1.40: a game's Mods menu (Browse and Manage)
    mods_menu: mods_menu::ModsMenu,
    /// 1.33: the Mods slot of a game's page and a mod manager's page
    mods: mods::Mods,
    overlay: overlay::Overlay,
    guide_menu: guide_menu::GuideMenu,
    guide_cards: guide_cards::GuideCards,
    /// 1.35: the hot settings of the guide (the volume, the brightness, the running game's volume)
    hot: hot::Hot,
    share: share::Share,
    /// the Share tab's captures and grown preview
    captures: captures::Captures,
    gallery: gallery::Gallery,
    backups: saves_page::SavesPage,
    /// 1.54: the settings page "Hidden games", and Steam's list
    hidden_page: hidden_page::HiddenPage,
    lutris_page: lutris_page::LutrisPage,
    update_page: update_page::UpdatePage,
    friends: friends::Host,
    /// what of the avatar editor has to be earned
    unlocks: unlocks::Unlocks,
    updates: updates::Updates,
    parts: parts::Parts,
    brave: brave_swap::BraveSwap,
    /// E3-5e.3: the filter's brain; made when the filter layer opens, dropped when nothing needs it
    org: RefCell<Option<Box<org::OrgSlot>>>,
    /// the brain is running (a `show_view` that arrives meanwhile asks for one more round)
    org_in: Cell<bool>,
    org_again: Cell<bool>,
    /// the brain went with the library's page: the list stands as it left it until that page comes back
    org_left: Cell<bool>,
    /// counts the library reads (the engine asks again when the games changed)
    org_gen: Cell<u64>,
    /// E3-5e.3b: a scan of the games' identities runs now (one at a time), and one more is wanted after it
    org_scan_on: Cell<bool>,
    org_scan_more: Cell<bool>,
}

thread_local! { static LIVE: RefCell<std::rc::Weak<Live>> = const { RefCell::new(std::rc::Weak::new()) }; }
/// from any thread
pub fn post(f: impl FnOnce(&Rc<Live>) + Send + 'static) {
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(l) = LIVE.with_borrow(std::rc::Weak::upgrade) {
            f(&l);
        }
    });
}

fn s(v: &str) -> Value {
    Value::String(v.into())
}
fn n(v: f64) -> Value {
    Value::Number(v)
}
fn b(v: bool) -> Value {
    Value::Bool(v)
}
fn text(v: &Value) -> String {
    if let Value::String(t) = v {
        t.to_string()
    } else {
        String::new()
    }
}
fn num(v: &Value) -> f64 {
    if let Value::Number(t) = v { *t } else { 0.0 }
}
fn rows(v: Vec<Value>) -> Value {
    Value::Model(ModelRc::new(VecModel::from(v)))
}
fn field(v: &Value, k: &str) -> Value {
    if let Value::Struct(t) = v {
        t.get_field(k).cloned().unwrap_or(Value::Void)
    } else {
        Value::Void
    }
}
fn with(v: &Value, f: &[(&str, Value)]) -> Value {
    let Value::Struct(t) = v else {
        return v.clone();
    };
    let mut t: Struct = t.clone();
    for (k, x) in f {
        if t.get_field(k).is_none() {
            tracing::warn!("a struct has no field {k}");
        }
        t.set_field((*k).into(), x.clone());
    }
    Value::Struct(t)
}
/// key, text, state and number of each fact
fn fact_tuples(v: &[Value]) -> Vec<(String, String, String, f64)> {
    v.iter()
        .map(|f| {
            (
                text(&field(f, "key")),
                text(&field(f, "text")),
                text(&field(f, "state")),
                num(&field(f, "num")),
            )
        })
        .collect()
}
fn fact_list(v: &[(String, String, String, f64)]) -> Vec<lco_core::profile_page::Fact<'_>> {
    v.iter()
        .map(|(key, text, state, num)| lco_core::profile_page::Fact {
            key,
            text,
            state,
            num: *num,
        })
        .collect()
}
fn arg(a: &[Value], i: usize) -> Value {
    a.get(i).cloned().unwrap_or(Value::Void)
}
fn color(t: &str) -> Color {
    let h = t.trim_start_matches('#');
    let p = |i: usize| u8::from_str_radix(h.get(i..i + 2).unwrap_or("ff"), 16).unwrap_or(0);
    Color::from_argb_u8(if h.len() >= 8 { p(6) } else { 255 }, p(0), p(2), p(4))
}
fn clear() -> Image {
    Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::new(1, 1))
}
fn image_of(p: &data::Pixels) -> Image {
    Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
        &p.px, p.w, p.h,
    ))
}
fn images(a: &data::Art) -> (Option<Image>, Image, bool) {
    (
        a.cover.as_ref().map(image_of),
        image_of(&a.tile),
        a.generated,
    )
}
fn ask_of(r: &Row) -> Ask {
    Ask {
        id: r.id,
        slug: r.slug.clone(),
        name: r.name.clone(),
        service: r.service.clone(),
        appid: r.appid.clone(),
        cover: None,
    }
}
fn load(p: &Path) -> Option<Image> {
    if !p.is_file() {
        return None;
    }
    if p.extension().is_some_and(|e| e == "svg") {
        return Image::load_from_path(p).ok();
    }
    let i = image::open(p).ok()?.to_rgba8();
    let (w, h) = i.dimensions();
    Some(Image::from_rgba8(
        SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(i.as_raw(), w, h),
    ))
}
fn games_text(n: usize) -> String {
    if n == 1 {
        "1 game".into()
    } else {
        format!("{n} games")
    }
}
/// The first letter of a name, in capitals: what the round picture of the profile shows.
fn initial_of(name: &str) -> String {
    name.chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_default()
}
fn str_of(t: &toml::Table, k: &str) -> String {
    t.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string()
}

/// What choosing a theme on the Themes page does (9b.2). `running` is the API theme that is shown, `None` for NXE.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum SwitchChoice {
    /// the theme that is already shown
    Same,
    /// not in the list any more
    Gone,
    /// a game runs or starts
    Busy,
    /// the window closes and the console starts again with it
    To,
}

pub(crate) fn switch_choice(
    running: Option<&str>,
    installed: &[&str],
    id: &str,
    busy: bool,
) -> SwitchChoice {
    if id == running.unwrap_or("nxe") {
        SwitchChoice::Same
    } else if id != "nxe" && !installed.contains(&id) {
        SwitchChoice::Gone
    } else if busy {
        SwitchChoice::Busy
    } else {
        SwitchChoice::To
    }
}

/// What `run()` hands to `Live::attach`: where the theme and the user's files lie, the other themes to choose, the folders of the
/// pictures and facts, and what may be written.
pub struct Start {
    pub home: PathBuf,
    pub files: PathBuf,
    /// the folder of NXE itself; `None`: `nxe/` in `files`
    pub nxe: Option<PathBuf>,
    pub themes: Vec<crate::ThemeRow>,
    /// the id of the API theme that is shown (its folder's name); `None`: NXE's own scene
    pub theme_id: Option<String>,
    /// the folder of that theme: its own `theme.toml`, sounds, signs and pictures are used; `None`: NXE's
    pub theme_dir: Option<PathBuf>,
    pub version: String,
    pub trial: bool,
    /// writes favourites, categories and hidden games; `None`: these cannot be changed
    pub writer: Option<Writer>,
    /// the folder of the wide pictures, and where the program that fetches them may write a log
    pub heroes: PathBuf,
    pub covers: PathBuf,
    pub logos: PathBuf,
    pub wide: PathBuf,
    pub choose: PathBuf,
    pub helper_cache: PathBuf,
    pub facts: PathBuf,
    pub config: PathBuf,
    pub launch: Option<std::sync::Arc<crate::LaunchSetup>>,
}

/// The kinds `Live::made` is called with, and the `Blanks` member (@lco/api.slint) that holds the empty struct of each.
pub(crate) const BLANK_KINDS: [(&str, &str); 48] = [
    ("game", "game"),
    ("detail", "game-detail"),
    ("media", "media-set"),
    ("field", "field"),
    ("collection", "collection"),
    ("section", "section"),
    ("choice", "choice"),
    ("item", "channel-item"),
    ("channel", "channel"),
    ("action", "action-item"),
    ("row", "form-row"),
    ("form", "form"),
    ("running", "running-info"),
    ("splash", "splash-info"),
    ("toast", "toast-item"),
    ("hint", "hint"),
    ("dialog", "dialog-spec"),
    ("theme", "theme-info"),
    ("slot", "drop-slot"),
    ("key", "osk-key"),
    ("keys", "osk-row"),
    ("param", "param"),
    ("art", "art-item"),
    ("card", "deck-card"),
    ("deck", "deck-item"),
    ("news", "news-item"),
    ("media-item", "media-item"),
    ("music-item", "music-item"),
    ("pad-item", "pad-item"),
    ("frame-session", "frame-session"),
    ("frame-game", "frame-game"),
    ("frame-tile", "frame-tile"),
    ("frame-tick", "frame-tick"),
    ("frame-compare", "frame-compare-row"),
    ("graphics-mode", "graphics-mode"),
    ("form-fact", "form-fact"),
    ("guide-row", "guide-row"),
    ("save-backup", "save-backup"),
    ("library-row", "library-row"),
    ("avatar-card", "avatar-card"),
    ("avatar-edit-card", "avatar-edit-card"),
    ("download-item", "download-item"),
    ("nexus-mod", "nexus-mod"),
    ("nexus-file", "nexus-file"),
    ("nexus-fact", "nexus-fact"),
    ("mod-item", "mod-item"),
    ("mods-row", "mods-row"),
    ("attract-layer", "attract-layer"),
];

impl Live {
    fn c(&self) -> Option<ComponentInstance> {
        self.c.upgrade()
    }
    fn get(&self, g: &str, p: &str) -> Value {
        // E3-5b.2b part 2: the members typed through the shell family are read from the typed copy (the instance may not have
        // the last send yet)
        if let Some(v) = self.spike.held_shell_value(g, p) {
            return v;
        }
        self.c()
            .and_then(|c| c.get_global_property(g, p).ok())
            .unwrap_or(Value::Void)
    }
    /// The number Live counts up (`Scenery` and `Params` revisions, `Decks.revision`): the typed layer's own copy (the
    /// instance may not have the last write yet), else what the instance says.
    pub(super) fn count_of(&self, g: &str, p: &str) -> f64 {
        self.spike
            .held_count(g, p)
            .map_or_else(|| num(&self.get(g, p)), f64::from)
    }
    pub(crate) fn put(&self, g: &str, p: &str, v: Value) {
        // E3-4a/5a: every member goes out as typed state; a put with no typed route is dropped and said (E3-5d.2: no string
        // write any more). What Live works out from a put (the music's words, the guide's tabs) still follows.
        // 1.21: the splash's sentence is the host's, worked out from what the splash says whenever it is set (E3-5b.2: before
        // the typed host takes the put, so a taken splash and dialog carry `line` and `progress-text` too)
        let v = if g == "Session" && p == "splash" {
            let line = lco_core::ui_words::splash_line(
                &text(&field(&v, "message")),
                field(&v, "slow") == b(true),
                field(&v, "active") == b(true),
            );
            with(&v, &[("line", s(&line))])
        } else if g == "Dialog" && p == "spec" {
            // 1.21: the percent of a job
            let pr = num(&field(&v, "progress")) as f32;
            let w = lco_core::ui_words::dialog_progress_text(pr);
            with(&v, &[("progress-text", s(&w))])
        } else {
            v
        };
        let taken = self.spike.take(g, p, &v);
        if !taken {
            self.spike.dropped(g, p);
        }
        // 1.21: the words that go with the music volume and with the player's lists
        if g == "Music" && p == "volume" {
            let w = lco_core::ui_words::music_volume_text(num(&v) as f32);
            self.put("Music", "volume-text", s(&w));
        } else if g == "Music" && (p == "artist" || p == "album") {
            // 1.22: the artist and the album in one line (taken: the typed state has them, the instance may not yet)
            let (artist, album) = if taken {
                self.spike.music_pair()
            } else {
                (
                    text(&if p == "artist" {
                        v.clone()
                    } else {
                        self.get("Music", "artist")
                    }),
                    text(&if p == "album" {
                        v.clone()
                    } else {
                        self.get("Music", "album")
                    }),
                )
            };
            self.put(
                "Music",
                "byline",
                s(&lco_core::ui_words::music_byline(&artist, &album)),
            );
        } else if g == "Music" && p == "lists-available" {
            let w = lco_core::ui_words::music_empty_text(v == b(true));
            self.put("Music", "empty-text", s(&w));
        }
        // 1.21: the guide's lists follow the rows, the profile's name and the library's title
        if Self::guide_menu_watches(g, p) {
            self.guide_menu();
        }
    }
    fn made(&self, kind: &str, f: &[(&str, Value)]) -> Value {
        with(self.blank.get(kind).unwrap_or(&Value::Void), f)
    }
    fn table(&self, k: &str) -> toml::Table {
        self.toml
            .get(k)
            .and_then(|v| v.as_table())
            .cloned()
            .unwrap_or_default()
    }
    /// The theme shows the games as squares: `Game.cover` and what the guide shows are square (1.50).
    fn square_covers(&self) -> bool {
        self.square
    }
    /// Which covers the theme shows: what there is to choose from on the page of a game's pictures.
    fn shows_covers(&self) -> crate::choose::Covers {
        use crate::choose::Covers;
        match (self.square, front_cover::wanted(&self.toml)) {
            (false, _) => Covers::Lutris,
            (true, false) => Covers::Square,
            (true, true) => Covers::SquareAndUpright,
        }
    }
    /// The `[[k]]` of theme.toml. One with `enabled = false` (1.54) is kept there and is not to be seen anywhere.
    fn list(&self, k: &str) -> Vec<toml::Table> {
        let all = self.toml.get(k).and_then(|v| v.as_array());
        let on = |t: &&toml::Table| t.get("enabled").and_then(|v| v.as_bool()) != Some(false);
        let all = all.into_iter().flatten().filter_map(|v| v.as_table());
        all.filter(on).cloned().collect()
    }
    fn ms(&self, k: &str, d: i64) -> u64 {
        self.chosen_ms(k)
            .or_else(|| self.table("motion").get(k).and_then(|v| v.as_integer()))
            .unwrap_or(d)
            .max(0) as u64
    }
    /// 1.53: the time `k` of an option of a `[[param]]` that is chosen and has times of its own (`motion`)
    fn chosen_ms(&self, k: &str) -> Option<i64> {
        let selects = self.list("param").into_iter();
        selects
            .filter(|p| str_of(p, "kind") == "select")
            .find_map(|p| {
                let timed: Vec<&toml::Table> = p
                    .get("options")?
                    .as_array()?
                    .iter()
                    .filter_map(|o| o.as_table())
                    .filter(|o| o.contains_key("motion"))
                    .collect();
                if timed.is_empty() {
                    return None;
                }
                let chosen = self.param(&p).2;
                timed
                    .into_iter()
                    .find(|o| str_of(o, "id") == chosen)?
                    .get("motion")?
                    .get(k)?
                    .as_integer()
            })
    }
    fn motion(&self) -> f64 {
        self.set
            .borrow()
            .get("motion")
            .and_then(|v| v.as_float())
            .unwrap_or(1.0)
    }
    fn pages(&self) -> Vec<String> {
        self.table("screens")
            .get("pages")
            .and_then(|v| v.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn attach(
        c: &ComponentInstance,
        globals: &[(String, Vec<String>)],
        at: &Start,
        w: f64,
        h: f64,
    ) -> Rc<Live> {
        let (home, dir) = (at.home.as_path(), at.nxe.clone());
        let dir = dir.unwrap_or_else(|| at.files.join("nxe"));
        let dir = dir.as_path();
        let manifest = |d: &Path| -> toml::Table {
            std::fs::read_to_string(d.join("theme.toml"))
                .ok()
                .and_then(|t| {
                    toml::from_str(&t)
                        .map_err(|e| tracing::error!("theme.toml: {e}"))
                        .ok()
                })
                .unwrap_or_default()
        };
        let toml = manifest(dir);
        let (toml, own_params, look, mine) = match &at.theme_dir {
            None => (toml, BTreeSet::new(), dir.into(), home.join("my-files")),
            Some(t) => {
                let m = crate::manifest::of_theme(manifest(t), t, &toml, dir);
                let id = at.theme_id.as_deref().unwrap_or_default();
                let all = home.parent().unwrap_or(home).join("user-assets");
                (m.toml, m.own_params, t.clone(), all.join(id))
            }
        };
        let set: toml::Table = std::fs::read_to_string(home.join("settings.toml"))
            .ok()
            .and_then(|t| toml::from_str(&t).ok())
            .unwrap_or_default();
        let trial = at.trial || std::env::var_os("NXE_TRIAL").is_some();
        let config_write = !trial || std::env::var_os("LCO_EXT_NET_OVERRIDE").is_some();
        let mut blank = BTreeMap::new();
        // the call sites say `made("item")`; `Blanks` names the structs in kebab case: (kind used here, Blanks name)
        for (k, name) in BLANK_KINDS {
            if let Ok(v) = c.get_global_property("Blanks", name) {
                blank.insert(k.to_string(), v);
            }
        }
        // the three wide covers: empty slots, which `wide_put` fills one by one
        // (put once `live` stands, so the typed layer can take it: E3-5b.1)
        let wide_blank = c
            .get_global_property("Blanks", "wide-cover")
            .ok()
            .map(|slot| with(&slot, &[("at", n(-1.0))]));
        let input = toml
            .get("input")
            .and_then(|v| v.as_table())
            .cloned()
            .unwrap_or_default();
        let rep = |k: &str, d: i64| {
            Duration::from_millis(input.get(k).and_then(|v| v.as_integer()).unwrap_or(d) as u64)
        };
        // what is read and what is written are the same files
        let writer = at.writer.clone();
        let paths = writer
            .as_ref()
            .map_or_else(LutrisPaths::discover, |w| w.paths.clone());
        let audio = Audio::start(lco_audio::AudioConfig::from_env(Some(home)));
        let launcher = RefCell::new(Launcher::resolve("").map_err(|e| e.to_string()));
        let front = front_cover::wanted(&toml);
        let own = own_pictures::Folders::of(at, square_covers(&toml), front);
        let live = Rc::new(Live {
            c: c.as_weak(),
            home: home.into(),
            dir: dir.into(),
            look,
            mine,
            files: at.files.clone(),
            themes: at.themes.clone(),
            theme_id: at.theme_id.clone(),
            version: at.version.clone(),
            wanted: Default::default(),
            leaving: Cell::new(false),
            sound_names: crate::manifest::sound_names(&toml),
            squares: OnceCell::new(),
            squares_dir: own.squares.clone(),
            square: square_covers(&toml),
            wishes: lco_core::guide_menu::Wishes::of_theme(&toml),
            toml,
            own_params,
            blank,
            behind_old: Cell::new(false),
            under: Default::default(),
            stack: RefCell::new(vec![Place {
                route: "home".into(),
                ..Default::default()
            }]),
            layers: Default::default(),
            memory: Default::default(),
            figure_cards: Default::default(),
            faces: Default::default(),
            pictures: Default::default(),
            last_hints: Default::default(),
            leave_timer: Default::default(),
            rules_leave: Default::default(),
            toast_timer: Default::default(),
            org_undo: Default::default(),
            org_undo_what: Default::default(),
            toast_serial: Cell::new(0),
            notices: Default::default(),
            heard: RefCell::new(None),
            facts: RefCell::new(vec![]),
            fact_at: Cell::new(0),
            start_timer: Default::default(),
            down_timer: Default::default(),
            timers: Default::default(),
            repeat: RefCell::new(Repeater::with_timing(
                rep("repeat_delay_ms", 400),
                rep("repeat_ms", 200),
            )),
            repeat_timer: Timer::default(),
            menu_nav: RefCell::new(lco_input::deadzone::StickNav::new()),
            set: RefCell::new(set),
            shared: shared::Shared::new(&at.config, config_write),
            rows: Default::default(),
            art: Default::default(),
            values: Default::default(),
            view: RefCell::new(View::All),
            tabs: Default::default(),
            sort: RefCell::new(("name".into(), false)),
            group: RefCell::new("none".into()),
            row_lens: Default::default(),
            side: side::Side::new(at.wide.clone()),
            group_at: Default::default(),
            selected: Default::default(),
            entry: Default::default(),
            osk: Cell::new(None),
            dialog: Default::default(),
            forgetting: Default::default(),
            form: Cell::new(0),
            form_state: Cell::new(Default::default()),
            avatar: OnceCell::new(),
            audio,
            paths,
            writer,
            writing: Cell::new(false),
            chosen: Default::default(),
            coll: Default::default(),
            menu_more: Default::default(),
            menu_before: Default::default(),
            menu_under: Default::default(),
            search_back: Default::default(),
            launcher,
            tracker: Default::default(),
            running: Default::default(),
            steam_starting: Default::default(),
            ended: Default::default(),
            halt: Default::default(),
            arrival: Default::default(),
            entrance: Default::default(),
            comes_back: Default::default(),
            launching: Default::default(),
            coming: Default::default(),
            called_off: Default::default(),
            quits: Default::default(),
            call_off_timer: Timer::default(),
            tracker_said: Default::default(),
            ran: Default::default(),
            played: Default::default(),
            library_timer: Timer::default(),
            focused: Cell::new(true),
            pad: Cell::new(false),
            connected_pads: Cell::new(0),
            last_input: Cell::new(Instant::now()),
            trial,
            machine: Default::default(),
            trial_games: Default::default(),
            quiet: Cell::new(true),
            stage: Cell::new(Stage::default()),
            stopping: Default::default(),
            heroes: OnceCell::new(),
            covers: OnceCell::new(),
            covers_dir: own.covers.clone(),
            covers_timer: Timer::default(),
            hero: Cell::new(0),
            hero_shown: Cell::new(0),
            hero_bare: Cell::new(false),
            hero_kept: Default::default(),
            hero_timer: Timer::default(),
            hero_late: Timer::default(),
            hero_told: Cell::new(false),
            logos: OnceCell::new(),
            home_tile: Default::default(),
            front_cover: Default::default(),
            logo_shown: Cell::new(0),
            logo_edit: Cell::new(0),
            logo_was: Cell::new(None),
            logo_kept: Default::default(),
            logo_draft: Cell::new(None),
            logo_frame: Cell::new(None),
            wides: OnceCell::new(),
            wide: Cell::new(0),
            wide_kept: Default::default(),
            spike: e3spike::Spike::new(c),
            wide_slots: Default::default(),
            wide_timer: Timer::default(),
            art_menu: Default::default(),
            collage: collage::Collage::new(at.wide.clone()),
            page: Default::default(),
            saves: Default::default(),
            modes: Default::default(),
            told: Default::default(),
            launching_with: Default::default(),
            layout: Default::default(),
            pads: Default::default(),
            chords: Default::default(),
            chord_timer: Timer::default(),
            order: Default::default(),
            tester: Default::default(),
            calib: Default::default(),
            attract: Default::default(),
            heap: Default::default(),
            music: Default::default(),
            power: Default::default(),
            ext: Default::default(),
            steam: Default::default(),
            spotify: Default::default(),
            intros: Default::default(),
            presentmon: Default::default(),
            reclaim: Default::default(),
            own_memory: Default::default(),
            memory_log: Default::default(),
            shaders: Default::default(),
            downloads: Default::default(),
            nexus: Default::default(),
            modman: Default::default(),
            mods_menu: Default::default(),
            mods: Default::default(),
            overlay: Default::default(),
            guide_menu: Default::default(),
            guide_cards: Default::default(),
            hot: Default::default(),
            share: Default::default(),
            captures: Default::default(),
            gallery: Default::default(),
            backups: Default::default(),
            hidden_page: Default::default(),
            lutris_page: Default::default(),
            update_page: Default::default(),
            friends: Default::default(),
            unlocks: Default::default(),
            updates: updates::Updates::new(&at.version, trial),
            parts: parts::Parts::new(&at.version, trial),
            brave: Default::default(),
            org: Default::default(),
            org_in: Default::default(),
            org_again: Default::default(),
            org_left: Default::default(),
            org_gen: Default::default(),
            org_scan_on: Default::default(),
            org_scan_more: Default::default(),
        });
        LIVE.set(Rc::downgrade(&live));
        if let Some(slot) = wide_blank {
            live.put("WideCovers", "items", rows(vec![slot; 3]));
        }
        live.sound_listen();
        if !trial {
            halt::start();
            lco_desktop::layout_sets::set_overlay_on(live.shared.overlay_on());
            // asked on a thread: until the answer is here the desktop counts as able
            lco_desktop::layer_shell::ask(|a| post(move |h| h.overlay_desktop(a)));
        }
        let program = std::env::var_os("LCO_HEROES")
            .map(PathBuf::from)
            .or_else(|| {
                (!live.trial)
                    .then(|| {
                        let path = std::env::var("PATH").unwrap_or_default();
                        crate::heroes::of_part().or_else(|| find_program(&path))
                    })
                    .flatten()
            })
            .map(|path| Program {
                path,
                follow: !live.trial && std::env::var_os("LCO_HEROES").is_none(),
                cache: Some(at.helper_cache.clone()),
                look: None,
            });
        // for what the theme has of its own: all but the covers of Lutris
        let of_theme = program.clone().map(|p| own.program(p));
        if let Some(p) = &of_theme {
            let dirs = crate::choose::Dirs {
                thumbs: at.choose.clone(),
                heroes: own.heroes.clone(),
                logos: own.logos.clone(),
                squares: live.squares_dir.clone(),
                uprights: own.covers.clone(),
                covers: live.shows_covers(),
                originals: live.paths.cache_dir.join("steamgrid"),
            };
            live.art_menu.set(dirs, p.clone());
        }
        live.put("Artwork", "available", b(live.has_art()));
        live.put("Online", "available", b(true));
        live.put("Online", "trailers", b(true));
        live.put("Frames", "available", b(presentmon::available()));
        // the host of extensions starts when its page opens (`ext.rs`): until then the page says none are installed
        live.put(
            "Extensions",
            "empty-text",
            s(&lco_core::ui_words::extensions_empty_text("", "on")),
        );
        // nothing leads to the achievements page today: its one sentence
        live.put(
            "Achievements",
            "empty-text",
            s(&lco_core::ui_words::achievements_empty_text()),
        );
        live.put(
            "Achievements",
            "summary",
            s(&lco_core::ui_words::achievements_summary(0, 0)),
        );
        // a recorder left by a console that was killed
        if !trial {
            lco_media::presentmon::recorder::reap_stale_recorders();
        }
        let of_covers = if live.square_covers() {
            of_theme.clone()
        } else {
            program.clone()
        };
        let _ = live.covers.set(Heroes::new(
            Kind::Cover {
                originals: live.paths.cache_dir.join("steamgrid"),
                squares: live.square_covers(),
                any: front,
            },
            own.covers.clone(),
            of_covers.clone(),
            |id, said| post(move |h| h.cover_said(id, said)),
        ));
        if front {
            live.front_from(Heroes::new(
                Kind::Upright {
                    originals: live.paths.cache_dir.join("steamgrid"),
                },
                own.covers.clone(),
                of_covers,
                |id, said| post(move |h| h.front_said(id, said)),
            ));
        }
        let _ = live.squares.set(Heroes::new(
            Kind::Square,
            own.squares.clone(),
            of_theme.clone(),
            |id, said| post(move |h| h.square_said(id, said)),
        ));
        live.home_keeps(own.heroes.with_file_name("home-tile"));
        let _ = live.heroes.set(Heroes::new(
            Kind::Hero,
            own.heroes.clone(),
            of_theme.clone(),
            |id, said| post(move |h| h.hero_said(id, said)),
        ));
        let _ = live.logos.set(Heroes::new(
            Kind::Logo,
            own.logos.clone(),
            of_theme,
            |id, said| post(move |h| h.logo_said(id, said)),
        ));
        let _ = live.wides.set(Heroes::new(
            Kind::Wide {
                originals: live.paths.cache_dir.join("steamgrid"),
            },
            at.wide.clone(),
            program,
            |id, said| post(move |h| h.wide_said(id, said)),
        ));
        let moved = live.shared.take_over(&mut live.set.borrow_mut());
        if moved {
            live.save();
        }
        live.page_set(at.facts.clone());
        live.saves_set(
            at.helper_cache.parent().unwrap_or(&at.helper_cache),
            live.trial,
        );
        live.modes_set(
            at.helper_cache.parent().unwrap_or(&at.helper_cache),
            live.trial,
        );
        live.put("Modes", "available", b(live.modes_kept()));
        live.saves_fill();
        live.launch_set(at.launch.clone());
        live.spotify_set(at.facts.with_file_name("music-covers"));
        // The controller order and use/ignore picked in the overlay, put back whenever InputPlumber
        // (re)starts or adopts a pad. Once per process: a theme reload comes through here again.
        // Not in a trial: its controllers are made up, and the user's are not its business.
        if !trial {
            static KEEP_PADS: std::sync::Once = std::sync::Once::new();
            KEEP_PADS.call_once(lco_desktop::inputplumber::keep);
            lco_desktop::gyro::start();
        }
        live.intro_set(&at.facts);
        for (g, l) in globals {
            for cb in l {
                let (g2, cb2) = (g.clone(), cb.clone());
                let _ = c.set_global_callback(g, cb, move |_| {
                    tracing::debug!("{g2}.{cb2}: not in NXE yet");
                    Value::Void
                });
            }
        }
        live.answers(c);
        e3spike::Spike::install(&live, c);
        live.size(w, h);
        live.sounds();
        live.read_library();
        live.tokens();
        live.fixed();
        live.notices_start();
        live.push_place("none");
        live
    }

    pub fn size(self: &Rc<Live>, w: f64, h: f64) {
        if w < 10.0 || h < 10.0 {
            return;
        }
        self.put("Lco", "screen-w", n(w));
        self.put("Lco", "screen-h", n(h));
        self.put("Lco", "scale", n(h / 1080.0));
        self.put("Params", "aspect", n(w / h));
        let d = self.table("design");
        let i = |k: &str, e: i64| d.get(k).and_then(|v| v.as_integer()).unwrap_or(e) as f64;
        self.put("Lco", "design-height", n(i("height", 1080)));
        self.put("Lco", "design-width", n(i("width", 0)));
        self.captures_size(w, h);
        // (goes by the pixel of the design)
        self.gallery_size(w, h);
        self.put("Lco", "api-minor", n(lco_themes::vocab::API_MINOR as f64));
        self.put("Lco", "app-version", s(&self.version));
        self.put_features();
        self.tokens();
        self.home_sized();
    }
    /// `Lco.features` as it is now.
    fn put_features(&self) {
        let f = features(
            self.modes_kept(),
            self.saves_there(),
            self.shared.overlay_on(),
        );
        self.put("Lco", "features", rows(f.iter().map(|v| s(v)).collect()));
    }
    fn px(&self) -> f64 {
        let (w, h, dw, dh) = (
            num(&self.get("Lco", "screen-w")),
            num(&self.get("Lco", "screen-h")),
            num(&self.get("Lco", "design-width")),
            num(&self.get("Lco", "design-height")),
        );
        if dw > 0.0 {
            (h / dh).min(w / dw)
        } else {
            h / dh
        }
    }
    fn family(&self, v: &str) -> String {
        let Some(id) = v.strip_prefix("slot:") else {
            return v.into();
        };
        self.list("slot")
            .iter()
            .find(|t| str_of(t, "id") == id)
            .map(|t| str_of(t, "fallback"))
            .unwrap_or_default()
    }
    fn tokens(&self) {
        let px = self.px();
        for (k, v) in self.table("tokens") {
            let f = v.as_float().unwrap_or(v.as_integer().unwrap_or(0) as f64);
            let val = match (&v, k.as_str()) {
                (toml::Value::String(t), _) if t.starts_with('#') => Value::Brush(color(t).into()),
                (toml::Value::String(t), _) => s(&self.family(t)),
                (_, "weight" | "weight-strong" | "weight-title" | "lift") => n(f),
                _ => n(f * px),
            };
            self.put("Tokens", &k, val);
        }
        for k in ["focus_curve", "panel_curve", "page_curve"] {
            if let Some(v) = self.table("motion").get(k).and_then(|v| v.as_str()) {
                self.put("Motion", &k.replace('_', "-"), s(v));
            }
        }
        let m = self.motion();
        self.put("Motion", "scale", n(m));
        self.put("Motion", "reduced", b(m == 0.0));
        self.put("Themes", "motion-scale", n(m));
        self.put(
            "Themes",
            "motion-scale-text",
            s(&lco_core::ui_words::motion_scale_text(m)),
        );
        self.text_size_put();
        self.params();
        self.put(
            "Themes",
            "slots",
            rows(
                self.list("slot")
                    .iter()
                    .map(|t| {
                        let id = str_of(t, "id");
                        let kind = str_of(t, "kind");
                        let ext = if kind == "font" {
                            "ttf"
                        } else if kind == "sound" {
                            "wav"
                        } else {
                            "png"
                        };
                        self.made(
                            "slot",
                            &[
                                ("id", s(&id)),
                                ("kind", s(&kind)),
                                ("label", s(&str_of(t, "label"))),
                                ("help", s(&str_of(t, "help"))),
                                ("size", s(&str_of(t, "size"))),
                                ("state", s(&self.slot_state(&id))),
                                ("file", s(&format!("{id}.{ext}"))),
                            ],
                        )
                    })
                    .collect(),
            ),
        );
        self.put(
            "Themes",
            "active-id",
            s(self.theme_id.as_deref().unwrap_or("nxe")),
        );
    }
    /// The `Motion` times as the theme and the chosen options have them.
    fn times(&self) {
        for (k, d) in [
            ("focus_ms", 150),
            ("move_ms", 200),
            ("panel_ms", 200),
            ("page_ms", 300),
            ("leave_ms", 0),
            ("stagger_ms", 100),
            ("hero_ms", 500),
        ] {
            self.put("Motion", &k.replace('_', "-"), n(self.ms(k, d) as f64));
        }
    }
    fn params(&self) {
        // 1.53: before the values, so the theme that reads a new one already has its times
        self.times();
        let items = self
            .list("param")
            .iter()
            .map(|p| {
                let (k, kind, d) = self.param(p);
                self.made(
                    "param",
                    &[
                        ("key", s(&k)),
                        ("kind", s(&kind)),
                        ("text", s(&d)),
                        ("num", n(d.parse().unwrap_or(0.0))),
                        ("flag", b(d == "true")),
                        ("color", Value::Brush(color(&d).into())),
                    ],
                )
            })
            .collect();
        self.put("Params", "items", rows(items));
        self.put(
            "Params",
            "revision",
            n(self.count_of("Params", "revision") + 1.0),
        );
        // 1.21: the `fact` and `motto` parameters say which fact turns and what the bubble says
        self.profile_page();
    }
    /// key, kind and value of a parameter
    fn param(&self, p: &toml::Table) -> (String, String, String) {
        let d = p
            .get("default")
            .map(|v| match v {
                toml::Value::String(t) => t.clone(),
                v => v.to_string(),
            })
            .unwrap_or_default();
        let key = str_of(p, "key");
        let d = self
            .kept("params", &key)
            .or_else(|| self.kept_before(p, &key))
            .unwrap_or(d);
        let d = self.shared.value(&key, d);
        (key, str_of(p, "kind"), d)
    }
    /// The choices (id, label) of the select parameter `key`; none for a key that is not one.
    fn option_ids(&self, key: &str) -> Vec<(String, String)> {
        self.list("param")
            .iter()
            .find(|p| str_of(p, "key") == key && str_of(p, "kind") == "select")
            .map(|p| self.options(p))
            .unwrap_or_default()
    }
    /// Can the setting `key` of the theme stand at `id`?
    fn offers(&self, key: &str, id: &str) -> bool {
        let switch = |p: &toml::Table| str_of(p, "key") == key && str_of(p, "kind") == "toggle";
        self.option_ids(key).iter().any(|(o, _)| o == id)
            || (matches!(id, "true" | "false") && self.list("param").iter().any(switch))
    }
    /// the ids the `backdrop` parameter offers
    fn backdrop_ids(&self) -> Vec<String> {
        self.list("param")
            .iter()
            .filter(|p| str_of(p, "key") == "backdrop")
            .flat_map(|p| self.options(p))
            .map(|(id, _)| id)
            .collect()
    }
    fn value(&self, key: &str) -> Option<String> {
        self.list("param")
            .iter()
            .find(|p| str_of(p, "key") == key)
            .map(|p| self.param(p).2)
    }
    /// Where settings.toml keeps a word of the theme that is shown: `[params]` and `[store]` are NXE's, and what the console does is
    /// in `[params]` too, for every theme; what a theme of the Theme API declares or stores itself is in `[themes.<id>.params]` and
    /// `[themes.<id>.store]`.
    fn kept_at(&self, what: &str, k: &str) -> Vec<String> {
        match &self.theme_id {
            Some(id) if what == "store" || self.own_params.contains(k) => {
                vec!["themes".into(), id.clone(), what.into()]
            }
            _ => vec![what.into()],
        }
    }
    fn kept(&self, what: &str, k: &str) -> Option<String> {
        self.kept_in(&self.kept_at(what, k), k)?
            .as_str()
            .map(String::from)
    }
    /// 1.56: what the theme kept in `ThemeStore` under the key of a select parameter that nobody has set yet: one of its choices, or the
    /// number of one, from 0. The theme has made a setting of something it asked for in its own way before.
    fn kept_before(&self, p: &toml::Table, k: &str) -> Option<String> {
        let was = self.kept("store", k)?;
        if str_of(p, "kind") != "select" {
            return None;
        }
        let ids: Vec<String> = self.options(p).into_iter().map(|o| o.0).collect();
        let nth = was.parse::<usize>().ok().and_then(|i| ids.get(i));
        ids.iter().find(|id| **id == was).or(nth).cloned()
    }
    fn keep_word(&self, what: &str, k: &str, v: &str) {
        self.keep_in(
            &self.kept_at(what, k),
            k,
            Some(toml::Value::String(v.into())),
        );
    }
    /// What settings.toml has under these tables.
    fn kept_in(&self, at: &[String], k: &str) -> Option<toml::Value> {
        let set = self.set.borrow();
        let mut t = &*set;
        for part in at {
            t = t.get(part)?.as_table()?;
        }
        t.get(k).cloned()
    }
    /// Keeps a value under these tables; `None` takes it away.
    fn keep_in(&self, at: &[String], k: &str, v: Option<toml::Value>) {
        {
            let mut set = self.set.borrow_mut();
            let mut t = &mut *set;
            for part in at {
                let e = t
                    .entry(part.clone())
                    .or_insert_with(|| toml::Value::Table(Default::default()));
                // something else of that name is no table of words: it is not written over
                let Some(e) = e.as_table_mut() else { return };
                t = e;
            }
            match v {
                Some(v) => {
                    t.insert(k.into(), v);
                }
                None => {
                    t.remove(k);
                }
            }
        }
        self.save();
    }
    fn keep(&self, k: &str, v: toml::Value) {
        self.set.borrow_mut().insert(k.into(), v);
        self.save();
    }
    fn set_param(self: &Rc<Live>, k: &str, v: &str) {
        if !self.shared.set(k, v) {
            self.toast("It could not be saved.");
            return;
        }
        self.keep_word("params", k, v);
        self.params();
        self.channels();
        self.main_rows();
        self.gates();
        self.hero_look();
        self.page_settings();
    }
    fn save(&self) {
        let t = toml::to_string(&*self.set.borrow()).unwrap_or_default();
        let p = self.home.join("settings.toml");
        let tmp = self.home.join("settings.toml.new");
        if std::fs::write(&tmp, t)
            .and_then(|()| std::fs::rename(&tmp, &p))
            .is_err()
        {
            tracing::warn!("settings not saved");
        }
    }

    // ---- files: the theme's, and the user's own in place of them
    fn user_file(&self, id: &str) -> Option<PathBuf> {
        ["png", "jpg", "jpeg", "webp", "svg"]
            .iter()
            .map(|e| self.mine.join(format!("{id}.{e}")))
            .find(|p| p.is_file())
    }
    fn slot_file(&self, id: &str) -> Option<PathBuf> {
        if let Some(p) = self.user_file(id) {
            return Some(p);
        }
        let t = self
            .list("slot")
            .into_iter()
            .find(|t| str_of(t, "id") == id);
        let rel = t
            .as_ref()
            .map(|t| str_of(t, "fallback"))
            .filter(|f| !f.is_empty())
            .or_else(|| {
                self.table("assets")
                    .get(id)
                    .and_then(|v| v.as_str())
                    .map(String::from)
            })
            .or_else(|| (t.is_none() && id.contains('.')).then(|| id.to_string()))?;
        let p = self.look.join(rel);
        p.is_file().then_some(p)
    }
    /// The sign `k`: the theme's own, else NXE's, else the one every theme can have.
    fn icon_file(&self, k: &str) -> Option<PathBuf> {
        let f = format!("icons/{k}.svg");
        [&self.look, &self.dir, &self.files.join("lib/base")]
            .into_iter()
            .map(|d| d.join(&f))
            .find(|p| p.is_file())
    }
    fn slot_state(&self, id: &str) -> String {
        if self.user_file(id).is_some() {
            "user"
        } else if self.slot_file(id).is_some() {
            "theme"
        } else {
            "none"
        }
        .into()
    }
    /// `source-<id>`: the one-colour emblem of a source from the user's own Lutris (its runtime icons), for the theme to tint.
    /// Read where Lutris keeps it, never shipped; none when Lutris has no one-colour emblem of it.
    fn emblem(&self, k: &str) -> Option<Image> {
        let id = k.strip_prefix("source-")?;
        if id.is_empty()
            || !id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            return None;
        }
        load(&self.paths.data_dir.join(format!(
            "runtime/icons/hicolor/symbolic/apps/{id}-symbolic.svg"
        )))
    }
    fn picture(&self, key: &str, make: impl FnOnce() -> Option<Image>) -> Option<Image> {
        if let Some(i) = self.pictures.borrow().get(key) {
            return Some(i.clone());
        }
        let i = make()?;
        self.pictures.borrow_mut().insert(key.into(), i.clone());
        Some(i)
    }
    fn sounds(&self) {
        let mut map: BTreeMap<String, String> = self
            .table("sounds")
            .into_iter()
            .filter_map(|(k, v)| Some((k, v.as_str()?.to_string())))
            .collect();
        for t in self.list("slot") {
            if str_of(&t, "kind") == "sound" {
                map.entry(str_of(&t, "id"))
                    .or_insert(str_of(&t, "fallback"));
            }
        }
        let synth = str_of(&self.table("audio"), "ui_synth");
        self.audio.send(Cmd::Theme(Box::new(ThemeAudio {
            sounds: SoundChain {
                user_dir: Some(self.mine.clone()),
                themes: vec![(self.look.clone(), map)],
                synth: lco_audio::synth::Preset::parse(&synth).unwrap_or(None),
            },
            music: MusicChain::default(),
            fade_in: None,
            fade_out: None,
            duck_to: None,
            crossfade: false,
        })));
    }
    fn volume(&self) -> f64 {
        self.set
            .borrow()
            .get("volume")
            .and_then(|v| v.as_integer())
            .unwrap_or(85) as f64
    }
    fn sound(&self, slot: &str) {
        self.sound_at(slot, self.sound_part());
    }
    /// The part of their loudness the console's own sounds have: softly while a clip of the Share tab plays with its
    /// own sound.
    fn sound_part(&self) -> f32 {
        if self.captures.holds.get() || self.gallery.holds.get() {
            lco_core::guide_sound::SOFT
        } else {
            1.0
        }
    }
    /// [`Self::sound`] at a part of its loudness (`guide_sound::SOFT` while a clip plays in the Share tab).
    fn sound_at(&self, slot: &str, part: f32) {
        if self.quiet.get()
            || self.set.borrow().get("sounds").and_then(|v| v.as_bool()) == Some(false)
        {
            return;
        }
        // (NXE's lists sound as they always did)
        if self.theme_id.is_some() && SAID.contains(&slot) && self.heard_lately(&CHOSEN, ONE_PRESS)
        {
            return;
        }
        // what was pressed has a voice of its own, and that was heard: the choice itself is silent, and so is what comes with it
        let voiced = self.voiced(slot);
        *self.heard.borrow_mut() = Some((slot.to_string(), Instant::now()));
        if voiced {
            return;
        }
        self.audio.send(Cmd::Ui {
            slot: crate::manifest::sound_slot(slot, &self.sound_names).into(),
            gain: lco_audio::gain(self.volume() as f32) * part,
        });
    }
    /// The sound of a notice over the game in front, where the console is silent otherwise.
    fn sound_over(&self, slot: &str) {
        if self.quiet.get() || !self.sounds_on() {
            return;
        }
        *self.heard.borrow_mut() = Some((slot.to_string(), Instant::now()));
        self.audio.send(Cmd::Over {
            slot: crate::manifest::sound_slot(slot, &self.sound_names).into(),
            gain: lco_audio::gain(self.volume() as f32),
        });
    }
    /// Another tab of a page the console steps itself.
    fn tab_sound(&self) {
        let own = self.theme_id.is_some() && self.has_sound("tab");
        self.sound(if own { "tab" } else { "list-click" });
    }
    /// The theme has a sound of this name.
    fn has_sound(&self, slot: &str) -> bool {
        self.sound_names.contains(slot)
    }
    /// The last sound was one of these, and not longer ago than this.
    fn heard_lately(&self, of: &[&str], within: Duration) -> bool {
        let last = self.heard.borrow();
        last.as_ref()
            .is_some_and(|(k, at)| of.contains(&k.as_str()) && at.elapsed() < within)
    }
    /// This is the sound of a choice, or of what opens with it, and what was chosen has said it already with a voice of its own
    /// ([`VOICE`]).
    fn voiced(&self, slot: &str) -> bool {
        let last = self.heard.borrow();
        self.theme_id.is_some()
            && matches!(slot, "accept" | "accept-layer" | "open" | "page-in")
            && last
                .as_ref()
                .is_some_and(|(k, at)| k.starts_with(VOICE) && at.elapsed() < WITH_A_PRESS)
    }
    /// A theme of its own has sounded for this press before it asked for something: the panel that comes, or the way back to it.
    fn theme_said(&self) -> bool {
        self.theme_id.is_some() && self.heard_lately(&SAID, ONE_PRESS)
    }
    /// A notice comes. It is heard when it comes by itself, not with a press that was heard already, and not while something else is
    /// in front. NXE has no sound for it.
    fn toast_sound(&self, kind: &str) {
        let answers = self.heard_lately(&ANSWERS, WITH_A_PRESS);
        if let Some(slot) = self
            .notice_slot(kind)
            .filter(|_| !answers && self.focused.get())
        {
            self.sound(slot);
        }
    }
    /// A picture or a clip was saved from the Share tab: silent, but for a theme with a sound for it.
    pub(super) fn capture_sound(&self) {
        if self.has_sound(CAPTURE) {
            self.sound(CAPTURE);
        }
    }
    /// what A sounds like here
    fn accept(&self) {
        self.sound(if self.layers.borrow().is_empty() {
            "accept"
        } else {
            "accept-layer"
        });
    }
    fn refuse(self: &Rc<Live>, t: &str) {
        self.sound("error");
        match self.theme_id {
            None => self.toast(t),
            // (what is shown is not NXE)
            Some(_) => self.toast(&t.replace(" in NXE yet", " yet")),
        }
    }

    // ---- what never changes
    fn fixed(self: &Rc<Live>) {
        let name = lco_desktop::account_name().unwrap_or_default();
        let name = self
            .set
            .borrow()
            .get("name")
            .and_then(|v| v.as_str())
            .map(String::from)
            .filter(|t| !t.is_empty())
            .unwrap_or(name);
        let initial = initial_of(&name);
        self.put("Profile", "name", s(&name));
        self.put("Profile", "initial", s(&initial));
        self.put("System", "user-name", s(&name));
        self.put("System", "user-initial", s(&initial));
        self.put("Input", "last-device", s("pad"));
        self.put(
            "Picker",
            "empty-text",
            s(&lco_core::ui_words::tr(lco_core::ui_words::EMPTY_TEXT)),
        );
        self.page_empty_note();
        self.search_words();
        self.library_words();
        self.put_pad_family(false);
        self.pads_family_refresh();
        // the public `Pads` global from the start, not only once a controller page opens
        self.pads_refresh();
        self.idle_start();
        self.batteries_start();
        let mut l = vec![self.made(
            "theme",
            &[
                ("id", s("nxe")),
                ("name", s("NXE")),
                ("author", s("OmenDjinn")),
                ("version", s(&self.version)),
                ("license", s("GPL-3.0-only")),
                ("status", s("ok")),
                ("active", b(self.theme_id.is_none())),
                ("has-params", b(true)),
                (
                    "preview",
                    Value::Image(load(&self.dir.join("preview.png")).unwrap_or_else(clear)),
                ),
                ("has-preview", b(self.dir.join("preview.png").is_file())),
            ],
        )];
        for t in &self.themes {
            let pic = t.preview.as_deref().and_then(load);
            l.push(self.made(
                "theme",
                &[
                    ("id", s(&t.id)),
                    ("name", s(&t.name)),
                    ("author", s(&t.author)),
                    ("version", s(&t.version)),
                    ("license", s(&t.license)),
                    ("status", s("ok")),
                    ("active", b(self.theme_id.as_deref() == Some(t.id.as_str()))),
                    ("user", b(t.user)),
                    // the settings pages hold the settings of the theme in front, so only that one can be asked for its own
                    (
                        "has-params",
                        b(self.theme_id.as_deref() == Some(t.id.as_str())
                            && self.own_params_page().is_some()),
                    ),
                    ("has-preview", b(pic.is_some())),
                    ("preview", Value::Image(pic.unwrap_or_else(clear))),
                ],
            ));
        }
        // 1.21: the picker's cursor starts on the active theme; the console has no diagnostics of a theme to show
        let active: Vec<bool> = l.iter().map(|v| field(v, "active") == b(true)).collect();
        self.put(
            "Themes",
            "active-index",
            n(lco_core::profile_page::active_theme_index(&active) as f64),
        );
        self.put("Themes", "active-messages", rows(vec![]));
        self.put("Themes", "installed", rows(l));
        self.put_plain_sorts();
        self.power_start();
        self.steam_start();
        // Steam's add-on hears at once which pop-ups are Foyer's: a controller's receiver may start anew within two seconds
        self.friends_first();
        self.channels();
        self.main_rows();
        self.clock();
        let me = Rc::downgrade(self);
        self.repeated(Duration::from_secs(1), move || {
            if let Some(h) = me.upgrade() {
                h.clock();
                h.machine();
                h.watch();
            }
        });
        let me = Rc::downgrade(self);
        self.repeated(Duration::from_millis(40), move || {
            if let Some(h) = me.upgrade()
                && h.focused.get()
            {
                h.poll();
            }
        });
    }
    fn repeated(&self, d: Duration, f: impl FnMut() + 'static) {
        let t = Timer::default();
        t.start(TimerMode::Repeated, d, f);
        self.timers.borrow_mut().push(t);
    }
    /// `System`'s battery and network (1.57), read every ten seconds off this thread.
    fn machine(&self) {
        // a trial shows nothing of the computer it runs on, but the same on every one
        if self.trial {
            self.put("System", "net-kind", s("wifi"));
            self.put("System", "net-level", n(3.0));
            return;
        }
        // beside a game nothing is read (the signal of a Wi-Fi may have to be asked of a program)
        if !self.focused.get() {
            return;
        }
        let Some(m) = self.machine.borrow_mut().tick(Instant::now()) else {
            return;
        };
        // (what did not change is not sent)
        self.put("System", "battery-pct", n(f64::from(m.battery_pct)));
        self.put("System", "charging", b(m.charging));
        self.put("System", "net-ok", b(m.net_ok()));
        self.put("System", "net-kind", s(m.net_kind));
        self.put("System", "net-level", n(f64::from(m.net_level)));
    }
    fn clock(&self) {
        let (y, mo, d, h, m) = data::local(data::now());
        let t = format!(
            "{}:{m:02} {}",
            if h % 12 == 0 { 12 } else { h % 12 },
            if h < 12 { "AM" } else { "PM" }
        );
        if text(&self.get("System", "time-text")) != t {
            self.put("System", "time-text", s(&t));
        }
        // 1.9: the clock above is a 12 hour one, so the flag says so; the date reads like the overlay's ("Monday, December 8")
        self.put("System", "clock-24h", Value::Bool(false));
        let date = format!(
            "{}, {} {d}",
            data::weekday_name(y, mo, d),
            data::month_name(mo)
        );
        if text(&self.get("System", "date-text")) != date {
            self.put("System", "date-text", s(&date));
        }
    }
    /// another theme was chosen: the window closes and the console starts again with it
    fn take_theme(self: &Rc<Live>, id: &str) {
        // the loop is ending with the choice that was made: a late press cannot turn it into a plain quit
        if self.leaving.get() {
            return;
        }
        let ids: Vec<&str> = self.themes.iter().map(|t| t.id.as_str()).collect();
        let busy = !self.safe_ok();
        match switch_choice(self.theme_id.as_deref(), &ids, id, busy) {
            // the press names what is shown (or nothing that is there, or a game runs): an earlier pick that is still
            // waiting for its timer is cancelled, so the timer does not quit into it
            SwitchChoice::Same => {
                self.keep_theme();
                self.accept();
                return;
            }
            SwitchChoice::Gone => {
                self.keep_theme();
                self.refuse("This theme is not there any more.");
                return;
            }
            SwitchChoice::Busy => {
                self.keep_theme();
                self.refuse("Close the game first, then change the theme.");
                return;
            }
            SwitchChoice::To => {}
        }
        self.accept();
        // a second press while the first one is on its way changes the choice, and what covers the screen with it
        if self.wanted.replace(Some(id.into())).as_deref() == Some(id) {
            return;
        }
        // the old look goes dark first; a game that started in the meantime keeps the console
        self.cover_then(Some(id), |l| {
            if l.switch_timer_fired() {
                let _ = slint::quit_event_loop();
            }
        });
    }
    /// No other theme is wanted (any more): what covers the screen for it goes.
    fn keep_theme(&self) {
        if self.wanted.take().is_some() {
            self.cover_off();
        }
    }
    /// The screen is covered for a choice: does the loop end? Only when a choice is still wanted and no game runs or starts. A
    /// cleared `wanted` never ends the run (it would be `Ended::Quit`, the console closing).
    pub(crate) fn switch_timer_fired(self: &Rc<Live>) -> bool {
        if self.wanted.borrow().is_none() {
            return false;
        }
        if !self.safe_ok() {
            self.keep_theme();
            self.refuse("Close the game first, then change the theme.");
            return false;
        }
        self.leaving.set(true);
        true
    }
    /// No game runs or starts: the pad's safe-mode chord may open the safe screen.
    pub fn safe_ok(&self) -> bool {
        self.running_keys().is_empty() && self.launching.borrow().is_none()
    }
    /// The pad chord counts: no game runs or starts and the console window has the focus.
    pub fn chord_ok(&self) -> bool {
        self.safe_ok() && self.focused.get()
    }
    pub fn wanted(&self) -> Option<String> {
        self.wanted.borrow().clone()
    }
    pub fn say(self: &Rc<Live>, t: &str) {
        self.toast(t);
    }
    fn act(&self, id: &str, label: &str, icon: &str) -> Value {
        self.made(
            "action",
            &[
                ("id", s(id)),
                ("label", s(label)),
                ("icon", s(icon)),
                ("group", s("main")),
                ("enabled", b(true)),
            ],
        )
    }
    /// What the guide's rows need to know about the running games; in the trial build, the fake ones.
    ///
    /// Only games the console tracks by library id count. A running group that matches no library
    /// game (`game_id` None) has no tile, no key in `values`, no row in `Session.running` and no
    /// "game is running" state, so offering Return/Quit for it would act on a game the rest of the
    /// console cannot show (and the stop dialog would have no name to ask with). Safer to keep the
    /// guide in step with `Session.has-running`: no rows for it.
    fn guide_facts(&self) -> lco_core::guide::GuideFacts {
        use lco_core::guide::{GuideFacts, RunningFacts};
        if self.trial {
            let g = self.trial_games.borrow();
            let running = g.last().map(|(key, ..)| RunningFacts {
                uuid: Default::default(),
                name: lco_core::apps::by_key(key)
                    .map_or_else(|| self.name_of(key), |a| a.label.to_owned()),
                id: key.clone(),
                can_stop: true,
            });
            return GuideFacts {
                running,
                running_count: g.len(),
                cards: self.cards_on(),
                friends: self.friends_brief(),
                ..Default::default()
            };
        }
        let l = self.running.borrow();
        let known: Vec<_> = l
            .iter()
            .filter(|g| g.game_id.is_some() || g.is_app())
            .collect();
        GuideFacts {
            running: known.last().map(|g| RunningFacts::of(g)),
            running_count: known.len(),
            cards: self.cards_on(),
            friends: self.friends_brief(),
            ..Default::default()
        }
    }
    fn main_rows(&self) {
        let facts = self.guide_facts();
        let l = main_row_specs(&facts)
            .into_iter()
            .map(|r| {
                self.made(
                    "action",
                    &[
                        ("id", s(&r.id)),
                        ("label", s(&r.label)),
                        ("icon", s(&r.icon)),
                        ("group", s("main")),
                        ("enabled", b(r.enabled)),
                        ("hint", s(&r.hint)),
                    ],
                )
            })
            .collect();
        self.put("Actions", "main", rows(l));
    }

    // ---- the library
    /// `Library.sorts` of the plain list (put at the start; the filter brain's own list goes away again with the brain)
    fn put_plain_sorts(&self) {
        self.put(
            "Library",
            "sorts",
            rows(
                [
                    ("name", "Name"),
                    ("last_played", "Last played"),
                    ("playtime", "Playtime"),
                ]
                .iter()
                .map(|(i, l)| {
                    self.made(
                        "choice",
                        &[("id", s(i)), ("label", s(l)), ("enabled", b(true))],
                    )
                })
                .collect(),
            ),
        );
    }
    /// 1.21: the words of the library list that a theme used to work out (`Library.view-count-text`, `filter-summary`,
    /// `empty-text`, `empty-action-label`), written wherever the view changes
    fn library_words(&self) {
        use lco_core::ui_words as w;
        let title = text(&self.get("Library", "view-title"));
        let total = match self.get("Library", "total") {
            Value::Number(x) => x as i64,
            _ => 0,
        };
        let reason = text(&self.get("Library", "empty-reason"));
        let note = text(&self.get("Library", "empty-note"));
        let action = text(&self.get("Library", "empty-action"));
        self.put(
            "Library",
            "view-count-text",
            s(&w::view_count_text(&title, total)),
        );
        self.put("Library", "filter-summary", s(""));
        self.put(
            "Library",
            "empty-text",
            s(&w::library_empty_text(&reason, &note)),
        );
        self.put(
            "Library",
            "empty-action-label",
            s(&w::empty_action_label(&action)),
        );
    }
    fn read_library(&self) {
        let have: BTreeSet<i64> = self.art.borrow().keys().copied().collect();
        // (a trial shows the same on every PC)
        let steam = if self.trial {
            vec![]
        } else {
            lco_core::steam_names::home_roots()
        };
        let from = data::Covers {
            large: &self.covers_dir,
            squares: &self.squares_dir,
            square: self.square_covers(),
            steam: &steam,
        };
        match data::load(&self.paths, from, &have) {
            Ok((mut l, games)) => {
                self.played_into(&mut l);
                for r in l.iter_mut().rev() {
                    if let (Some(c), Some(covers)) = (r.no_large.take(), self.covers.get()) {
                        let cover = Some(c);
                        covers.ask(Ask { cover, ..ask_of(r) }, true);
                    }
                    if let (true, Some(squares)) = (r.no_square, self.squares.get()) {
                        squares.ask(ask_of(r), true);
                    }
                    if let Some(a) = r.art.take() {
                        self.art.borrow_mut().insert(r.id, images(&a));
                    }
                }
                let was = self.rows.replace(l);
                self.org_library_read(&was);
                self.overlay_library(&games);
                let dir = self.paths.settings_dir().join("games");
                let games = lco_services::steam::with_appids(games, &|config| {
                    (!config.is_empty()).then(|| dir.join(format!("{config}.yml")))
                });
                if let Some(t) = self.tracker.borrow().as_ref() {
                    t.set_games(games);
                } else if !self.trial {
                    let (tx, rx) = std::sync::mpsc::channel();
                    // the bridge tells a Steam launch that ended from one in progress
                    let cfg = TrackerConfig {
                        steam_bridge: Some(self.steam.dir.clone()),
                        ..TrackerConfig::default()
                    };
                    *self.tracker.borrow_mut() = Some(Tracker::spawn(cfg, games, tx));
                    std::thread::spawn(move || {
                        while let Ok(TrackerEvent::Running(l)) = rx.recv() {
                            post(move |h| h.tracked(l));
                        }
                    });
                }
            }
            Err(e) => {
                tracing::error!("{e}");
            }
        }
        self.remake();
        // a game may be hidden now: neither the tile "Performance" nor the panel of the captures goes on naming or showing it
        self.presentmon.tile.take();
        self.gallery_quiet();
        self.unlocks_again();
        self.hidden_again();
    }
    /// 1.21: what the profile page used to work out in the theme: the fact in turn, the two bars, the bubble, the rows
    fn profile_page(&self) {
        use lco_core::profile_page as pp;
        self.profile_fact();
        let facts = self.facts.borrow().clone();
        let tuples = fact_tuples(&facts);
        let f = fact_list(&tuples);
        let bars = pp::bars(&f)
            .iter()
            .map(|x| {
                self.made(
                    "field",
                    &[
                        ("key", s(x.key)),
                        ("label", s(&x.label)),
                        ("kind", s("progress")),
                        ("state", s("value")),
                        ("text", s(&x.text)),
                        ("progress", n(f64::from(x.progress))),
                    ],
                )
            })
            .collect();
        self.put("Profile", "bars", rows(bars));
        let running = self.running_name();
        self.put(
            "Profile",
            "says",
            s(&pp::says(
                running.as_deref(),
                &self.value("motto").unwrap_or_default(),
            )),
        );
        let last = self.last_name();
        let rows_ = pp::profile_rows(running.as_deref(), last.as_deref())
            .iter()
            .map(|r| {
                self.made(
                    "action",
                    &[
                        ("id", s(r.id)),
                        ("label", s(&r.label)),
                        ("hint", s(&r.value)),
                        ("enabled", b(r.enabled)),
                    ],
                )
            })
            .collect();
        self.put("Profile", "rows", rows(rows_));
    }
    /// `Profile.fact` and `fact-several`: the fact in turn (the only part a turn changes)
    fn profile_fact(&self) {
        use lco_core::profile_page as pp;
        let facts = self.facts.borrow().clone();
        let tuples = fact_tuples(&facts);
        let f = fact_list(&tuples);
        let only = self.value("fact").unwrap_or_default();
        let at = self.fact_at.get();
        let shown = pp::fact_now(&f, &only, at);
        self.put(
            "Profile",
            "fact",
            match shown.and_then(|i| facts.get(i)) {
                Some(v) => v.clone(),
                None => self.made("field", &[]),
            },
        );
        self.put(
            "Profile",
            "fact-several",
            b(pp::fact_several(&f, &only, at)),
        );
        // 1.41: the same fact in words
        self.put(
            "Profile",
            "fact-line",
            s(&shown
                .and_then(|i| f.get(i))
                .map(pp::fact_line)
                .unwrap_or_default()),
        );
    }
    /// 1.41 `Profile.card`: the lines of a small card about the user
    fn profile_card(&self) {
        let facts = self.facts.borrow().clone();
        let tuples = fact_tuples(&facts);
        let lines = lco_core::profile_page::card(&fact_list(&tuples));
        self.put(
            "Profile",
            "card",
            rows(
                lines
                    .iter()
                    .map(|l| {
                        self.made(
                            "field",
                            &[
                                ("key", s(l.key)),
                                ("kind", s("text")),
                                ("state", s("value")),
                                ("text", s(&l.value)),
                                ("secondary", s(&l.word)),
                                ("progress", n(-1.0)),
                            ],
                        )
                    })
                    .collect(),
            ),
        );
    }
    /// the name of the game that runs first, when one does
    fn running_name(&self) -> Option<String> {
        (self.get("Session", "has-running") == b(true))
            .then(|| text(&field(&self.get("Session", "primary"), "name")))
    }
    /// the name of the game played last, when there is one
    fn last_name(&self) -> Option<String> {
        (self.get("Profile", "has-last") == b(true))
            .then(|| text(&field(&self.get("Profile", "last"), "name")))
    }
    /// the profile block turned half way: on to the next fact
    fn fact_turn(&self) {
        let facts = self.facts.borrow().clone();
        let tuples = fact_tuples(&facts);
        let f = fact_list(&tuples);
        let only = self.value("fact").unwrap_or_default();
        self.fact_at.set(lco_core::profile_page::fact_after(
            &f,
            &only,
            self.fact_at.get(),
        ));
        self.profile_fact();
    }
    /// A on the first row of the profile page: back to the game that runs, else the one played last
    fn profile_continue(self: &Rc<Live>) {
        use lco_core::profile_page::{Continue, continue_with};
        let key = |g: &str, p: &str| text(&field(&self.get(g, p), "key"));
        let running =
            (self.get("Session", "has-running") == b(true)).then(|| key("Session", "primary"));
        let last = (self.get("Profile", "has-last") == b(true)).then(|| key("Profile", "last"));
        match continue_with(running.as_deref(), last.as_deref()) {
            Continue::Focus(k) => self.return_to_game(Some(&k)),
            Continue::Launch(k) => self.launch(&k),
            Continue::Nothing => {}
        }
    }
    /// the facts of the profile: games, installed, playtime, last played, favourites, longest
    fn fact_values(&self, shown: &[&Row], recent: &[&Row]) -> Vec<Value> {
        let fact = |k: &str, label: &str, t: String, x: f64, second: &str| {
            self.made(
                "field",
                &[
                    ("key", s(k)),
                    ("label", s(label)),
                    ("kind", s("text")),
                    ("state", s(if t.is_empty() { "unknown" } else { "value" })),
                    ("text", s(&t)),
                    ("num", n(x)),
                    ("secondary", s(second)),
                    ("progress", n(-1.0)),
                ],
            )
        };
        let all: i64 = shown.iter().map(|r| r.seconds).sum();
        let long = shown.iter().max_by_key(|r| r.seconds);
        let mut facts = vec![
            fact(
                "games",
                "Games",
                shown.len().to_string(),
                shown.len() as f64,
                "",
            ),
            fact(
                "installed",
                "Installed",
                shown.len().to_string(),
                shown.len() as f64,
                "",
            ),
            fact(
                "playtime",
                "Playtime",
                data::hours_text(all),
                all as f64,
                "",
            ),
        ];
        if let Some(r) = recent.first() {
            facts.push(fact(
                "last-played",
                "Last played",
                data::played_text(r.last).replacen("Played ", "", 1),
                r.last.unwrap_or(0) as f64,
                &r.name,
            ));
        }
        let fav = shown.iter().filter(|r| r.favourite).count();
        facts.push(fact(
            "favourites",
            "Favourites",
            fav.to_string(),
            fav as f64,
            "",
        ));
        if let Some(r) = long {
            facts.push(fact(
                "longest",
                "Longest",
                data::hours_text(r.seconds),
                r.seconds as f64,
                &r.name,
            ));
        }
        facts
    }
    /// every row anew: after the library was read, or when a game starts or ends
    fn remake(&self) {
        let running: Vec<String> = self.running_keys();
        let facts_now = {
            let l = self.rows.borrow();
            let shown: Vec<&Row> = l.iter().filter(|r| !r.hidden).collect();
            let mut recent: Vec<&Row> =
                shown.iter().copied().filter(|r| r.last.is_some()).collect();
            recent.sort_by_key(|r| std::cmp::Reverse(r.last));
            self.fact_values(&shown, &recent)
        };
        // 1.21: the totals a game's bars on the profile page are drawn against
        let tuples = fact_tuples(&facts_now);
        let totals = {
            let f = fact_list(&tuples);
            lco_core::profile_page::Totals::of(&f)
        };
        let mut m = BTreeMap::new();
        for r in self.rows.borrow().iter() {
            let art = self.art.borrow().get(&r.id).cloned();
            let (cover, tile, generated) = art.unwrap_or((None, clear(), true));
            let hours = data::hours_text(r.seconds);
            let run = running.contains(&r.key);
            let played = data::played_text(r.last);
            let subtitle = if hours.is_empty() {
                r.runner_label.clone()
            } else {
                format!("{}, {hours}", r.runner_label)
            };
            let v = self.made(
                "game",
                &[
                    ("key", s(&r.key)),
                    ("name", s(&r.name)),
                    ("sort-name", s(&r.sort_name)),
                    ("slug", s(&r.slug)),
                    ("runner", s(&r.runner)),
                    ("runner-label", s(&r.runner_label)),
                    ("platform", s(&r.platform)),
                    (
                        "store",
                        s(if r.source == r.runner { "" } else { &r.source }),
                    ),
                    ("state", s(if run { "running" } else { "installed" })),
                    ("installed", b(true)),
                    ("running", b(run)),
                    ("favourite", b(r.favourite)),
                    ("hidden", b(r.hidden)),
                    ("is-new", b(r.new)),
                    ("playtime-s", n(r.seconds as f64)),
                    ("last-played-s", n(r.last.unwrap_or(0) as f64)),
                    ("playtime-text", s(&hours)),
                    ("last-played-text", s(&played)),
                    ("has-cover", b(cover.is_some())),
                    ("cover", Value::Image(cover.unwrap_or_else(clear))),
                    ("tile", Value::Image(tile)),
                    ("tile-generated", b(generated)),
                    ("progress", n(-1.0)),
                    ("subtitle", s(&subtitle)),
                    // 1.21: what the theme worked out of the row
                    (
                        "second-line",
                        s(&lco_core::ui_words::game_second_line(
                            r.seconds,
                            &r.runner_label,
                            &subtitle,
                        )),
                    ),
                    ("hours-text", s(&lco_core::ui_words::hours_text(r.seconds))),
                    ("playtime-part", n(f64::from(totals.part(r.seconds as f32)))),
                    (
                        "playtime-share",
                        n(f64::from(totals.share(r.seconds as f32))),
                    ),
                    (
                        "playtime-share-text",
                        s(&totals.share_text(r.seconds as f32)),
                    ),
                    ("last-text", s(&lco_core::ui_words::game_last_text(&played))),
                    // 1.22: the lines under the cover
                    (
                        "side-lines",
                        s(&lco_core::ui_words::game_side_lines(
                            &r.runner_label,
                            &hours,
                            &lco_core::ui_words::game_last_text(&played),
                        )),
                    ),
                    (
                        "played-line",
                        s(&lco_core::ui_words::game_played_line(
                            &hours,
                            &lco_core::ui_words::hours_text(r.seconds),
                        )),
                    ),
                ],
            );
            m.insert(r.key.clone(), v);
        }
        *self.values.borrow_mut() = m;
        let game = |r: &Row| self.values.borrow().get(&r.key).cloned();
        let l = self.rows.borrow();
        let shown: Vec<&Row> = l.iter().filter(|r| !r.hidden).collect();
        let mut recent: Vec<&Row> = shown.iter().copied().filter(|r| r.last.is_some()).collect();
        recent.sort_by_key(|r| std::cmp::Reverse(r.last));
        self.put(
            "Library",
            "recent",
            rows(recent.iter().take(20).filter_map(|r| game(r)).collect()),
        );
        self.put(
            "Library",
            "favourites",
            rows(
                shown
                    .iter()
                    .filter(|r| r.favourite)
                    .filter_map(|r| game(r))
                    .collect(),
            ),
        );
        self.put("Library", "total", n(shown.len() as f64));
        self.library_words();
        self.put(
            "Library",
            "hidden-count",
            n(l.iter().filter(|r| r.hidden).count() as f64),
        );
        let last = running
            .first()
            .and_then(|k| l.iter().find(|r| r.key == *k))
            .or(recent.first().copied());
        self.put("Profile", "has-last", b(last.is_some()));
        if let Some(v) = last.and_then(game) {
            self.put("Profile", "last", v);
        }
        let facts = facts_now;
        let fav = shown.iter().filter(|r| r.favourite).count();
        // the two lines of the profile panel, said from the same facts
        let said: Vec<(String, String, String)> = facts
            .iter()
            .map(|f| {
                (
                    text(&field(f, "key")),
                    text(&field(f, "text")),
                    text(&field(f, "state")),
                )
            })
            .collect();
        let said: Vec<(&str, &str, &str)> = said
            .iter()
            .map(|(k, t, st)| (k.as_str(), t.as_str(), st.as_str()))
            .collect();
        let (games_line, last_line) = lco_core::ui_words::profile_lines(&said);
        self.put("Profile", "games-line", s(&games_line));
        self.put("Profile", "last-line", s(&last_line));
        // 1.22: the first fact as one line
        let first = facts
            .first()
            .map(|f| (text(&field(f, "label")), text(&field(f, "text"))));
        self.put(
            "Profile",
            "first-fact-line",
            s(&lco_core::ui_words::profile_fact_line(
                first.as_ref().map(|(l, t)| (l.as_str(), t.as_str())),
            )),
        );
        *self.facts.borrow_mut() = facts.clone();
        self.put("Profile", "facts", rows(facts));
        self.profile_card();
        self.avatar_cards();
        self.profile_page();
        let mut col: Vec<Value> = vec![];
        let mut add = |id: String, name: String, kind: &str, count: usize| {
            col.push(self.made(
                "collection",
                &[
                    ("id", s(&id)),
                    ("name", s(&name)),
                    ("kind", s(kind)),
                    ("count", n(count as f64)),
                    ("has-count", b(true)),
                    // 1.21: the count and the kind of the collection as words
                    (
                        "count-text",
                        s(&lco_core::ui_words::count_or_dash(count as i64, true)),
                    ),
                    (
                        "kind-text",
                        s(&lco_core::ui_words::collection_kind_text(kind, false)),
                    ),
                    // 1.22: the side panel's text
                    (
                        "side-text",
                        s(&lco_core::ui_words::collection_side_text(
                            &lco_core::ui_words::collection_kind_text(kind, false),
                            &lco_core::ui_words::count_or_dash(count as i64, true),
                            "",
                        )),
                    ),
                    // 1.21: a list of hidden games with no game is not to be opened
                    (
                        "enabled",
                        b(lco_core::ui_words::collection_enabled(kind, count)),
                    ),
                ],
            ))
        };
        add("all".into(), "All games".into(), "all", shown.len());
        add(
            "recent".into(),
            "Recently played".into(),
            "recent",
            recent.len(),
        );
        add("favourites".into(), "Favourites".into(), "favourites", fav);
        for (c, k) in self.categories(&shown) {
            add(format!("cat:{c}"), c, "category", k);
        }
        for (id, label, k) in self.sources(&shown) {
            add(format!("source:{id}"), label, "source", k);
        }
        let hid = l.iter().filter(|r| r.hidden).count();
        if hid > 0 {
            add("hidden".into(), "Hidden games".into(), "hidden", hid);
        }
        // the tab strip of a library page: all games, what was played, the favourites and the user's own categories
        let tabs: Vec<Value> = col
            .iter()
            .filter(|c| {
                let k = text(&field(c, "kind"));
                matches!(k.as_str(), "all" | "recent" | "favourites" | "category")
            })
            .cloned()
            .collect();
        *self.tabs.borrow_mut() = tabs.iter().map(|c| text(&field(c, "id"))).collect();
        self.put("Library", "tabs", rows(tabs));
        // 1.21: what a list of collections shows (the Hub shows them all, whatever is a tab)
        self.put("Library", "collection-list", rows(col.clone()));
        self.put("Library", "collections", rows(col));
        drop(l);
        self.show_view();
        let k = self.selected.borrow().clone();
        if !k.is_empty() {
            self.choose(&k);
        }
    }
    fn categories(&self, l: &[&Row]) -> Vec<(String, usize)> {
        let mut m: BTreeMap<String, usize> = BTreeMap::new();
        for r in l {
            for c in &r.categories {
                *m.entry(c.clone()).or_default() += 1;
            }
        }
        m.into_iter().collect()
    }
    fn sources(&self, l: &[&Row]) -> Vec<(String, String, usize)> {
        let mut m: BTreeMap<String, (String, usize)> = BTreeMap::new();
        for r in l {
            let e = m
                .entry(r.source.clone())
                .or_insert((r.source_label.clone(), 0));
            e.1 += 1;
        }
        m.into_iter().map(|(k, (l, c))| (k, l, c)).collect()
    }
    fn in_view(&self, r: &Row, v: &View) -> bool {
        match v {
            View::All => !r.hidden,
            View::Recent => !r.hidden && r.last.is_some(),
            View::Favourites => !r.hidden && r.favourite,
            View::Category(c) => !r.hidden && r.categories.contains(c),
            View::Source(x) => !r.hidden && r.source == *x,
            View::Hidden => r.hidden,
        }
    }
    fn sorted<'a>(&self, l: Vec<&'a Row>) -> Vec<&'a Row> {
        let mut l = l;
        let (by, desc) = self.sort.borrow().clone();
        match by.as_str() {
            "last_played" => l.sort_by_key(|r| (std::cmp::Reverse(r.last), r.sort_name.clone())),
            "playtime" => l.sort_by_key(|r| (std::cmp::Reverse(r.seconds), r.sort_name.clone())),
            _ => l.sort_by(|a, b| a.sort_name.cmp(&b.sort_name)),
        }
        if desc {
            l.reverse();
        }
        l
    }
    /// the list page: `Library.games` in the order and the groups that are chosen
    fn show_view(&self) {
        // the filter's brain, when there is one, answers for the view (and calls `show_view_with` itself)
        if self.org.borrow().is_some() || self.org_in.get() {
            if self.org_in.get() {
                self.org_again.set(true);
                return;
            }
            if let Some(h) = LIVE.with_borrow(std::rc::Weak::upgrade)
                && org::LiveOrg::rebuild(&h)
            {
                return;
            }
        }
        self.show_view_with(None);
    }
    /// The list page; `eng` is the filter brain's answer (its order, its groups, whether it puts the sort words).
    /// Returns how many games are shown.
    fn show_view_with(&self, eng: Option<&org::ViewOrg>) -> usize {
        self.org_left.set(false);
        let v = self.view.borrow().clone();
        let l = self.rows.borrow();
        let mut of: Vec<&Row> = l.iter().filter(|r| self.in_view(r, &v)).collect();
        let engined = eng.and_then(|e| e.eng.as_ref());
        if v == View::Recent {
            of.sort_by_key(|r| std::cmp::Reverse(r.last));
            if let Some(only) = engined.and_then(|e| e.only.as_ref()) {
                of.retain(|r| only.contains(&r.key));
            }
        } else if let Some(order) = engined.and_then(|e| e.order.as_ref()) {
            let by_key: HashMap<&str, &Row> = of.iter().map(|r| (r.key.as_str(), *r)).collect();
            of = order
                .iter()
                .filter_map(|k| by_key.get(k.as_str()).copied())
                .collect();
        } else {
            of = self.sorted(of);
        }
        let own_words = eng.is_none_or(|e| e.own_words);
        let group = self.group.borrow().clone();
        let by = |r: &Row| match group.as_str() {
            "runner" => r.runner_label.clone(),
            "source" => r.source_label.clone(),
            "platform" => r.platform.clone(),
            _ => String::new(),
        };
        // the sections: (id, title, games counted, games shown)
        let mut sects: Vec<(String, String, usize, Vec<&Row>)> = Vec::new();
        if let Some(secs) = engined.and_then(|e| e.sections.as_ref()) {
            let by_key: HashMap<&str, &Row> = l.iter().map(|r| (r.key.as_str(), r)).collect();
            for sc in secs {
                let g: Vec<&Row> = sc
                    .keys
                    .iter()
                    .filter_map(|k| by_key.get(k.as_str()).copied())
                    .collect();
                sects.push((sc.id.clone(), sc.title.clone(), sc.count, g));
            }
            let mut seen = std::collections::HashSet::new();
            of = sects.iter().flat_map(|s| s.3.iter().copied()).collect();
            of.retain(|r| seen.insert(r.key.as_str()));
        } else if group != "none" && engined.is_none() {
            let mut groups: BTreeMap<String, Vec<&Row>> = BTreeMap::new();
            for r in &of {
                groups.entry(by(r)).or_default().push(r);
            }
            of = groups.values().flatten().copied().collect();
            for (t, g) in groups {
                let title = if t.is_empty() {
                    "Other".to_string()
                } else {
                    t.clone()
                };
                sects.push((t, title, g.len(), g));
            }
        }
        let counted = match engined {
            Some(e) if e.sections.is_some() => e.grouped,
            _ => of.len(),
        };
        let game = |r: &Row| self.values.borrow().get(&r.key).cloned();
        let (id, title, kind) = Self::view_facts(&v);
        self.put("Library", "view-id", s(&id));
        let tab = self.tabs.borrow().iter().position(|t| *t == id);
        self.put("Library", "active-tab", n(tab.map_or(-1.0, |i| i as f64)));
        self.put("Library", "view-title", s(&title));
        self.put("Library", "view-kind", s(kind));
        self.put("Library", "view-subtitle", s(&games_text(counted)));
        self.put(
            "Library",
            "empty-reason",
            s(if !of.is_empty() {
                ""
            } else {
                match v {
                    View::Favourites => "no-favourites",
                    View::Category(_) => "empty-category",
                    View::Hidden => "no-hidden",
                    _ => "no-games",
                }
            }),
        );
        self.library_words();
        // games without an identity are not in the engine's list: say so, not "Lutris has no games yet"
        if of.is_empty()
            && engined.is_some()
            && eng.is_some_and(|e| e.unknown > 0)
            && text(&self.get("Library", "empty-reason")) == "no-games"
        {
            self.put("Library", "empty-text", s(org::NOT_IN_FILTER_YET));
        }
        let (so, desc) = self.sort.borrow().clone();
        if own_words {
            self.put("Library", "sort", s(&so));
            self.put("Library", "sort-desc", b(desc));
            // 1.22: the direction word, and the rows the sort and group pickers stand on
            self.put(
                "Library",
                "sort-dir-text",
                s(&lco_core::ui_words::sort_dir_text(desc)),
            );
            self.put(
                "Library",
                "sort-index",
                n(f64::from(lco_core::ui_words::index_of_id(
                    &["name", "last_played", "playtime"],
                    &so,
                ))),
            );
            self.put(
                "Library",
                "group-index",
                n(f64::from(lco_core::ui_words::group_index(
                    &["none", "runner", "source", "platform"],
                    &group,
                ))),
            );
            self.put("Library", "group-by", s(&group));
            self.put(
                "Library",
                "group-modes",
                rows(
                    [
                        ("none", "No groups"),
                        ("runner", "Runner"),
                        ("source", "Source"),
                        ("platform", "Platform"),
                    ]
                    .iter()
                    .map(|(i, t)| {
                        self.made(
                            "choice",
                            &[
                                ("id", s(i)),
                                ("label", s(t)),
                                ("enabled", b(true)),
                                ("checked", b(*i == group)),
                            ],
                        )
                    })
                    .collect(),
                ),
            );
        }
        self.put(
            "Library",
            "groups",
            rows(
                sects
                    .iter()
                    .map(|(t, title, count, g)| {
                        self.made(
                            "section",
                            &[
                                ("id", s(t)),
                                ("title", s(title)),
                                ("count", n(*count as f64)),
                                (
                                    "count-text",
                                    s(&lco_core::ui_words::count_or_dash(*count as i64, true)),
                                ),
                                ("games", rows(g.iter().filter_map(|r| game(r)).collect())),
                            ],
                        )
                    })
                    .collect(),
            ),
        );
        self.put(
            "Library",
            "games",
            rows(of.iter().filter_map(|r| game(r)).collect()),
        );
        // 1.21: the rows of the games list (once per view), and where the selection stands
        let lens: Vec<usize> = sects.iter().map(|s| s.3.len()).collect();
        self.put_rows(&lens, of.len());
        let key = self.selected.borrow().clone();
        let i = of.iter().position(|r| r.key == key).unwrap_or(0);
        let first = of.get(i).map(|r| r.key.clone());
        let shown = of.len();
        drop(l);
        match first {
            Some(k) => self.choose(&k),
            None => self.put_selected_row(),
        }
        shown
    }
    /// The list a collection's id names; one nobody knows is all games.
    fn view_of(id: &str) -> View {
        match id.split_once(':') {
            Some(("cat", c)) => View::Category(c.into()),
            Some(("source", x)) => View::Source(x.into()),
            _ => match id {
                "recent" => View::Recent,
                "favourites" => View::Favourites,
                "hidden" => View::Hidden,
                _ => View::All,
            },
        }
    }
    /// `Library.select-tab-id` and `select-tab`: another list in the place of this one. No page is opened, nothing is heard (the theme
    /// plays its own sound for a tab), and an id that is no tab does nothing.
    fn show_tab(&self, id: &str) {
        let v = Self::view_of(id);
        if *self.view.borrow() == v || !self.tabs.borrow().iter().any(|t| t == id) {
            return;
        }
        *self.view.borrow_mut() = v;
        self.selected.borrow_mut().clear();
        self.show_view();
    }
    /// (id, title, kind) of a view
    fn view_facts(v: &View) -> (String, String, &'static str) {
        match v {
            View::All => ("all".into(), "All games".to_string(), "all"),
            View::Recent => ("recent".into(), "Recently played".into(), "recent"),
            View::Favourites => ("favourites".into(), "Favourites".into(), "favourites"),
            View::Category(c) => (format!("cat:{c}"), c.clone(), "category"),
            View::Source(x) => (format!("source:{x}"), data::label_of(x), "source"),
            View::Hidden => ("hidden".into(), "Hidden games".into(), "hidden"),
        }
    }
    /// 1.21: `Library.rows` for groups of these sizes (none = an ungrouped list of `games_len` games)
    fn put_rows(&self, lens: &[usize], games_len: usize) {
        let made: Vec<Value> = lco_core::ui_words::library_rows(lens, games_len)
            .into_iter()
            .map(|r| {
                self.made(
                    "library-row",
                    &[
                        ("heading", b(r.heading)),
                        ("group", n(r.group as f64)),
                        ("at", n(r.at as f64)),
                    ],
                )
            })
            .collect();
        *self.row_lens.borrow_mut() = lens.to_vec();
        self.put("Library", "rows", rows(made));
        self.put_selected_row();
    }
    /// 1.21: `Library.selected-row`, from the selection indexes the host keeps
    fn put_selected_row(&self) {
        let int = |p: &str| num(&self.get("Library", p)) as i64;
        let r = lco_core::ui_words::selected_row(
            &self.row_lens.borrow(),
            int("selected-index"),
            int("selected-section-index"),
            int("selected-in-section"),
        );
        self.put("Library", "selected-row", n(r as f64));
    }
    /// 1.21: `Library.select-row(i)`: what the theme's `took` did, decided here
    fn select_row(&self, i: i64) {
        use lco_core::ui_words::{LibRow, RowPick, row_pick};
        let lens = self.row_lens.borrow().clone();
        let games = match self.get("Library", "games") {
            Value::Model(m) => m.row_count(),
            _ => 0,
        };
        let r: Option<LibRow> = usize::try_from(i)
            .ok()
            .and_then(|i| lco_core::ui_words::library_row_at(&lens, games, i));
        match row_pick(r) {
            RowPick::Nothing => {
                // a group's name stands there: the column is about no game
                self.side.heading.set(true);
                self.side_look(false);
            }
            RowPick::Game(i) => self.choose_at(i),
            RowPick::InGroup { group, at } => {
                if let Value::Model(m) = self.get("Library", "groups")
                    && let Some(sec) = m.row_data(group)
                    && let Value::Model(g) = field(&sec, "games")
                    && let Some(game) = g.row_data(at)
                {
                    let k = text(&field(&game, "key"));
                    self.group_at.set(Some((group, at)));
                    self.choose(&k);
                }
            }
        }
    }
    /// 1.21: `Library.activate-collection(id)`: A on a collection
    fn activate_collection(self: &Rc<Live>, id: &str) {
        use lco_core::ui_words::{Activation, activate_collection};
        let (mut kind, mut count) = (String::new(), 0usize);
        if let Value::Model(m) = self.get("Library", "collections")
            && let Some(c) = m.iter().find(|c| text(&field(c, "id")) == id)
        {
            kind = text(&field(&c, "kind"));
            count = num(&field(&c, "count")) as usize;
        }
        match activate_collection(&kind, count) {
            Activation::Nothing => {}
            Activation::HiddenPage => {
                self.accept();
                self.go("hidden", "", "");
            }
            Activation::Open => {
                self.accept();
                self.open_collection(id);
            }
        }
    }
    fn index_of(&self, key: &str) -> Option<usize> {
        if let Value::Model(m) = self.get("Library", "games") {
            m.iter().position(|g| text(&field(&g, "key")) == key)
        } else {
            None
        }
    }
    fn choose_at(&self, i: usize) {
        if let Value::Model(m) = self.get("Library", "games")
            && let Some(g) = m.row_data(i)
        {
            let k = text(&field(&g, "key"));
            self.choose(&k);
        }
    }
    /// the selected game, with all that is known of it
    fn choose(&self, key: &str) {
        let Some(g) = self.values.borrow().get(key).cloned() else {
            return;
        };
        let same = *self.selected.borrow() == key;
        *self.selected.borrow_mut() = key.into();
        if let Some(i) = self.index_of(key) {
            self.put("Library", "selected-index", n(i as f64));
        }
        self.place_in_groups(key);
        self.put_selected_row();
        self.side.heading.set(false);
        self.side_look(false);
        if !self.rows.borrow().iter().any(|r| r.key == key) {
            return;
        }
        let sp = &self.spike;
        // worked out under the borrow, sent after it is let go (the sets run `changed` handlers)
        let (d, lib) = {
            let l = self.rows.borrow();
            match l.iter().find(|r| r.key == key) {
                Some(r) => {
                    // the page already holds this game's full view (`page_fill`): the library-only view would
                    // overwrite its tiles, lists and lines
                    let full = self.page_is_of(key);
                    (
                        Some(e3spike::Spike::detail_of(r, &g, &self.page_field_data(key))),
                        (!full).then(|| e3spike::library_page(&l, r)),
                    )
                }
                None => (None, None),
            }
        };
        if let Some(mut d) = d {
            // the page's wide picture, logo and screenshots, as `dress` adds them: a game whose pictures
            // are already here gets no `page_art` to put them back
            let (hero, logo, shots) = self.page_media(key);
            e3spike::dress(&mut d, hero, logo, shots);
            sp.selected(d);
        }
        self.page_chosen(key, lib);
        self.menu_subtitle();
        let run = field(&g, "running") == b(true);
        // everything else that can be done with it is in Options
        let play = lco_core::ui_words::play_label(run);
        let acts: Vec<Value> = [
            self.act("game.play", play, "play"),
            self.act("game.menu", "Options", "options"),
        ]
        .iter()
        .enumerate()
        .map(|(at, a)| {
            with(
                a,
                &[("group", s(lco_core::ui_words::game_action_group(at)))],
            )
        })
        .collect();
        let _ = same;
        self.put("Actions", "game", rows(acts));
        // 1.21: the lines of the dashboard's game tile
        let playtime_s = match field(&g, "playtime-s") {
            Value::Number(x) => x as i64,
            _ => 0,
        };
        self.put(
            "GamePage",
            "start-line",
            s(&lco_core::ui_words::start_line(
                play,
                &text(&field(&g, "name")),
            )),
        );
        // 1.49: the word on the button itself
        let word = lco_core::ui_words::play_word(run, self.played(key));
        self.put("GamePage", "play-label", s(word));
        self.put(
            "GamePage",
            "start-second",
            s(&lco_core::ui_words::start_second(
                playtime_s,
                &text(&field(&g, "playtime-text")),
                &text(&field(&g, "last-text")),
            )),
        );
    }
    /// Whether the game has been played before.
    fn played(&self, key: &str) -> bool {
        let l = self.rows.borrow();
        l.iter().any(|r| r.key == key && r.last.is_some())
    }
    /// `Library.selected-section` and its kin: where this game stands in the groups of the list in front; "" and -1 where it has none.
    fn place_in_groups(&self, key: &str) {
        let at = self.group_place(key);
        let id = at.as_ref().map_or(String::new(), |a| a.0.clone());
        let place = |i: Option<usize>| n(i.map_or(-1.0, |i| i as f64));
        self.put("Library", "selected-section", s(&id));
        let of = |f: fn(&(String, usize, usize)) -> usize| place(at.as_ref().map(f));
        self.put("Library", "selected-section-index", of(|a| a.1));
        self.put("Library", "selected-in-section", of(|a| a.2));
    }
    /// The id of the group, its number and the place in it. A game may be in several groups: the one it was chosen in
    /// ([`Self::select_row`]) as long as it stands in it (at any place: a sorting moves it), else the first.
    fn group_place(&self, key: &str) -> Option<(String, usize, usize)> {
        let Value::Model(m) = self.get("Library", "groups") else {
            return None;
        };
        let place = |k: usize, i: Option<usize>| {
            let sec = m.row_data(k)?;
            let Value::Model(g) = field(&sec, "games") else {
                return None;
            };
            let is = |i: &usize| {
                g.row_data(*i)
                    .is_some_and(|x| text(&field(&x, "key")) == key)
            };
            let i = match i {
                Some(i) => Some(i).filter(is),
                None => (0..g.row_count()).find(is),
            }?;
            Some((text(&field(&sec, "id")), k, i))
        };
        let chosen = self.group_at.get();
        chosen
            .and_then(|(k, i)| place(k, Some(i)).or_else(|| place(k, None)))
            .or_else(|| (0..m.row_count()).find_map(|k| place(k, None)))
    }
    fn open_collection(self: &Rc<Live>, id: &str) {
        *self.view.borrow_mut() = Self::view_of(id);
        self.selected.borrow_mut().clear();
        self.show_view();
        self.go(
            if id == "hidden" {
                "hidden"
            } else {
                "collection"
            },
            id,
            "",
        );
    }

    // ---- ways
    fn top(&self) -> Place {
        self.stack.borrow().last().cloned().unwrap_or_default()
    }
    fn push_place(&self, action: &str) {
        let (p, depth) = (self.top(), self.stack.borrow().len());
        self.put("Nav", "action", s(action));
        self.put("Nav", "stack-depth", n(depth as f64));
        self.put("Nav", "can-back", b(depth > 1));
        self.put("Nav", "params", s(&p.params));
        self.put("Nav", "page", s(&p.page));
        self.put("Nav", "route", s(&p.route));
    }
    fn change(self: &Rc<Live>, f: impl FnOnce(&mut Vec<Place>), action: &str) {
        let old = self.top();
        let mut next = self.stack.borrow().clone();
        f(&mut next);
        let new = next.last().cloned().unwrap_or_default();
        // a route change that does not come from B (a Guide jump, Home) never drops a dirty Rules editor unasked
        if new != old && !self.org_rules_may_leave(&old, &new, &next, action) {
            return;
        }
        *self.stack.borrow_mut() = next;
        self.under_prune();
        if self.top() == old {
            return;
        }
        self.org_route();
        self.gallery_gate();
        self.backups_gate();
        self.friends_gate();
        self.update_page_gate();
        self.launch_inline_off();
        self.ext_form_off();
        // a screen of the settings or the properties that comes anew (another route than the one before) stands on its list
        let fresh = matches!(self.top().route.as_str(), "settings" | "properties")
            && self.top().route != old.route;
        self.form_direct_sync(fresh);
        let ms = self.ms("leave_ms", 0) as f64 * self.motion();
        if ms > 0.0 {
            self.put("Nav", "leaving", s(&old.route));
            self.put("Nav", "leaving-params", s(&old.params));
            self.put("Nav", "leaving-page", s(&old.page));
            let me = Rc::downgrade(self);
            let t = Timer::default();
            t.start(
                TimerMode::SingleShot,
                Duration::from_millis(ms as u64),
                move || {
                    if let Some(h) = me.upgrade() {
                        for k in ["leaving", "leaving-params", "leaving-page"] {
                            h.put("Nav", k, s(""));
                        }
                        h.art_left();
                        h.page_left();
                        h.gallery_left();
                        h.backups_left();
                        h.side_left();
                    }
                },
            );
            *self.leave_timer.borrow_mut() = Some(t);
        } else {
            self.art_left();
            self.page_left();
            self.gallery_left();
            self.backups_left();
            self.side_left();
        }
        if old.page == "editor" {
            self.form_close();
        }
        self.put("Nav", "previous-route", s(&old.route));
        // the settings and the properties swap their page by the form alone (theme.slint `layout-form`): the component that
        // comes stands at once, it has nothing to wait for (see form_current). Every other route keeps its way: the pages of
        // home are other components with a departure to wait for, a game after a game is one component that is not remounted.
        let new = self.top();
        let same = matches!(old.route.as_str(), "settings" | "properties")
            && old.route == new.route
            && old.page == new.page
            && matches!(action, "push" | "pop");
        self.push_place(if same { "replace" } else { action });
        // back on the Mods menu (from Extensions, or from another game's menu): who looks after the game's mods may have
        // changed, and Browse may show the mods of the other game
        if action == "pop"
            && new.route == "home"
            && new.page == "nexus"
            && !self.mods_menu_is_flat()
        {
            self.nexus_open(&new.params);
        }
        self.hero_look();
        self.page_turn();
        self.film_look();
        let other = old.route != self.top().route || old.page != self.top().page;
        if other {
            self.side.heading.set(false);
            self.list_chooses();
        }
        self.focus();
        if other {
            // after the page took the keys: some say only then which game is in front
            self.side_look(true);
        }
        self.poll();
    }
    pub fn focus(&self) {
        self.put(
            "Nav",
            "focus-gen",
            n(self.count_of("Nav", "focus-gen") + 1.0),
        );
        if let Some(c) = self.c() {
            let _ = c.invoke("lco-focus", &[]);
        }
    }
    /// tests (`NXE_STEPS`): straight to a place, as a guide action would
    pub fn step_go(self: &Rc<Live>, route: &str, params: &str, page: &str) {
        match route {
            "launch-global" => self.launch_open_global_direct(),
            // a game's launch options, as its menu opens them: "go launch-game 2"
            "launch-game" => {
                self.choose(params);
                self.launch_open(params);
            }
            // the controller layout of a game, as its menu opens it
            "layout-game" => self.layout_open(params),
            // the Controller layouts form from the Settings list: the global profiles, never a game's left over
            "settings" if params == "controller-layouts" => self.layout_profiles_open_global(),
            "presentmon" => self.go("home", params, "presentmon"),
            "shaders" if shaders::available() => self.go("home", params, "shaders"),
            // the page of what is missing
            "shaders" => self.parts_point_to(lco_parts::parts::SCSKILLER),
            "downloads" => self.go("home", params, "downloads"),
            "gallery" => self.go("home", params, "gallery"),
            "saves" if self.saves_there() => self.go("home", params, "saves"),
            "saves" => self.saves_open(),
            // 1.60: "go friends", "go friends messages", "go friends chat:<id>"
            "friends" => self.friends_open(params),
            // 1.64
            "updates" if self.update_page_there() => self.go("home", "", update_page::PAGE),
            "updates" => self.go("settings", parts::LIST, ""),
            "nexus" => self.go("home", params, "nexus"),
            _ => self.go(route, params, page),
        }
    }
    fn go(self: &Rc<Live>, route: &str, params: &str, page: &str) {
        if route == "settings" && params == "saves" && !self.saves_there() {
            return self.saves_open();
        }
        // before a form of the settings is chosen below
        self.under_note();
        match route {
            "game" | "details" => self.choose(params),
            "hidden" => {
                *self.view.borrow_mut() = View::Hidden;
                self.selected.borrow_mut().clear();
                self.show_view();
            }
            "settings" => {
                // Settings over the launch options shown inside it is the same place: `change` would not close them
                self.launch_inline_off();
                self.pads_entering(params);
                self.update_page_settings(params);
                self.form.set(form_at(params).unwrap_or(0));
                // drawn before its place is pushed: what is still on top (an editor, the launch options) must not
                // draw its own form in its stead
                self.layout.opening.set(true);
                self.show_form();
                self.layout.opening.set(false);
            }
            "pictures" => {
                self.choose(params);
                self.art_open(params);
            }
            "properties" if params.starts_with("layout:") && self.layout_ready(params) => {
                self.layout_show()
            }
            "properties" if self.launch_ready(params) => self.launch_show(),
            "properties" if self.ext_page_ready(params) => self.ext_form_open(params),
            "home" if page == "presentmon" => self.frames_fill(params),
            "home" if page == "shaders" => self.shaders_open(),
            "home" if page == "downloads" => self.downloads_open(),
            "home" if page == "nexus" => self.nexus_open(params),
            // 1.42: the page opens when its place is on the stack (`gallery_gate`); 1.54: so does that of the save backups
            "home" if page == "gallery" || page == "saves" => {}
            // 1.60: and that of the friends (`friends_gate`)
            "home" if page == friends::PAGE => {}
            // 1.64: and that of the updates (`update_page_gate`)
            "home" if page == update_page::PAGE => {}
            // 1.38: a game's mods as a list, after `modman_open` said whose
            "home" if page == "mods" && !self.modman_ready(params) => {
                self.refuse("Open the mods from the page of their game.");
                return;
            }
            // a theme's library page has the lists as tabs (`Library.tabs`) and begins on all games; NXE's shows the list that was open last
            "library"
                if self.theme_id.is_some() && text(&self.get("Nav", "route")) != "library" =>
            {
                *self.view.borrow_mut() = View::All;
                self.selected.borrow_mut().clear();
                self.show_view();
            }
            "home" | "library" | "collection" | "search" | "theme-picker" | "splash" => {}
            "extensions" => self.ext_show(params),
            // 1.33: a mod manager's page, after the host fetched it (`Panels.page`)
            "panel" if self.mods_panel_ready(params) => {}
            _ => {
                self.refuse("This page does not work in NXE yet.");
                return;
            }
        }
        let p = Place {
            route: route.into(),
            params: params.into(),
            page: page.into(),
        };
        if !self.layers.borrow().is_empty() {
            self.search_back.set(false);
            self.layers.borrow_mut().clear();
            // the page that comes has chosen its own game
            self.menu_before.take();
            self.push_layer();
        }
        if route == "home" && page.is_empty() {
            self.change(
                |st| {
                    st.clear();
                    st.push(p)
                },
                "root",
            )
        } else {
            self.change(
                |st| {
                    // the page that is in front already (another profile in the open editor) is one step of B, not two
                    if st.last() != Some(&p) {
                        st.push(p)
                    }
                },
                "push",
            )
        }
    }
    /// B came back to a page of the "properties" route: its own rows again, for a page of the settings opened on top of
    /// it left its own. False: what it showed is gone (another profile was opened since, an extension was left).
    fn properties_again(&self) -> bool {
        let t = self.top();
        if t.params.starts_with("layout:") {
            let ready = self.layout_ready(&t.params);
            if ready {
                self.layout_show();
            }
            ready
        } else if t.params.starts_with("ext:") {
            let ready = self.on_ext();
            if ready {
                self.ext_form_show();
            }
            ready
        } else {
            let ready = self.launch_ready(&t.params);
            if ready {
                self.launch_show();
            }
            ready
        }
    }
    fn back(self: &Rc<Live>) {
        self.back_to_its_game();
        self.back_to_a_list();
        self.change(
            |st| {
                if st.len() > 1 {
                    st.pop();
                }
            },
            "pop",
        );
        // settings opened on top of a page of the settings left their own rows behind
        // and a page opened from the settings (the global launch options) left its own: the settings come back on the entry it was opened from
        self.under_rebind();
        let top = self.top();
        if top.route == "settings" {
            // the form they were left on, whatever other settings were opened on top since
            if let Some(i) = self.under_form() {
                self.form.set(i);
            }
            self.pads_back_to(Some(self.form_now().0));
            self.show_form();
        } else {
            self.pads_back_to(None);
            if top.route == "properties" && !self.properties_again() {
                self.back();
                return;
            }
        }
        if !self.on_game() && self.behind_old.replace(false) {
            self.settle();
        }
    }
    /// B leads to the page of a game, and another game was chosen meanwhile (its page was opened from the guide): the page is about its own
    /// game again.
    fn back_to_its_game(&self) {
        let under = {
            let st = self.stack.borrow();
            st.len().checked_sub(2).map(|i| st[i].clone())
        };
        let Some(p) = under.filter(|p| matches!(p.route.as_str(), "game" | "details")) else {
            return;
        };
        let other = *self.selected.borrow() != p.params;
        if other {
            self.choose(&p.params);
        }
    }
    /// B leads to the library, and the collection it showed is gone (deleted, or its last game was taken out on the page of the
    /// collections): it shows all games, not a list without a tab.
    fn back_to_a_list(&self) {
        let under = {
            let st = self.stack.borrow();
            st.len().checked_sub(2).map(|i| st[i].route.clone())
        };
        let gone = match &*self.view.borrow() {
            View::Category(c) => {
                let id = format!("cat:{c}");
                !self.tabs.borrow().contains(&id)
            }
            _ => false,
        };
        if gone && under.as_deref() == Some("library") {
            *self.view.borrow_mut() = View::All;
            self.selected.borrow_mut().clear();
            self.show_view();
        }
    }
    fn back_pressed(self: &Rc<Live>) {
        if self.more_back() {
            // the game's menu stays
        } else if self.layers.borrow().is_empty() {
            if self.launch_inline() {
                if self.launch_may_leave() {
                    self.sound("back");
                    self.launch_close();
                }
            } else if self.stack.borrow().len() > 1 && (self.on_layout() || self.launch_may_leave())
            {
                self.sound("back");
                // B on the Rules editor goes through the brain's guard: a dirty rule asks first
                if !self.org_rules_back() {
                    self.back();
                }
            }
        } else {
            self.sound(if self.layers.borrow().len() > 1 {
                "back-layer"
            } else {
                "close"
            });
            self.close_layer();
        }
    }
    fn open_layer(self: &Rc<Live>, l: &str, p: &str) {
        match l {
            "context-menu" if p.starts_with("category:") => {
                if !self.coll_menu(p) {
                    return;
                }
            }
            "context-menu" if p.starts_with(friends::MENU) => {
                if !self.friends_menu(&p[friends::MENU.len()..]) {
                    return;
                }
            }
            "context-menu" => {
                if self.layers.borrow().last().is_none_or(|x| x.0 != l) {
                    self.menu_more.set(false);
                    if !self.hot_is_flat() {
                        // 1.39: one small menu at a time, and the game's menu lies over the guide's
                        self.guide_menu_close();
                    }
                }
                let was = self.selected.borrow().clone();
                if !self.context_menu(p) {
                    return;
                }
                self.menu_before.borrow_mut().get_or_insert(was);
                self.mods_options(p);
                self.starts_look(&self.selected.borrow());
            }
            "submenu" if p.starts_with(saves::MENU) => {
                if !self.saves_menu(&p[saves::MENU.len()..]) {
                    return;
                }
            }
            "submenu" if p.starts_with(modes::MENU) => {
                if !self.modes_menu(&p[modes::MENU.len()..]) {
                    return;
                }
            }
            "submenu" if p.starts_with(starts::MENU) => {
                if !self.starts_menu(&p[starts::MENU.len()..]) {
                    return;
                }
            }
            "submenu" if p.starts_with(modman::MENU) => {
                if !self.modman_menu(&p[modman::MENU.len()..]) {
                    return;
                }
            }
            "submenu" if p.starts_with(nexus::MENU) => {
                if !self.nexus_menu(&p[nexus::MENU.len()..]) {
                    return;
                }
            }
            "submenu" => {
                let m = organize::pictures_menu();
                self.menu("SteamGrid", p, 2, &m);
            }
            "main-menu" => {
                self.put("Actions", "menu-depth", n(0.0));
            }
            "logo" => {
                if !self.logo_open(p) {
                    return;
                }
            }
            "power" | "dialog" | "osk" | "text-entry" | "add-to-category" => {}
            // E3-5e.3: the filter layer (the brain is made here, filled once the layer stands)
            "filter" => {
                if !self.org_make() {
                    return;
                }
            }
            _ => {
                self.refuse("This does not work in NXE yet.");
                return;
            }
        }
        if self.layers.borrow().last().is_some_and(|x| x.0 == l) {
            return;
        }
        self.sound("open");
        self.layers.borrow_mut().push((l.into(), p.into()));
        self.push_layer();
        if l == "main-menu" {
            // the guide shows the recorder's time: ask now and keep asking while it is up
            self.share_wake();
            // 1.35: and the hot settings (the volume may have been changed since the guide was last up)
            self.hot_wake();
            // 1.49: how long the game runs, and what there is to tell
            self.running_times();
            self.cards_put();
            self.foot_open();
        }
        if l == "filter" {
            self.org_opened();
        }
    }
    /// A pending Undo is on offer: the spec and its words (the toast says the same; the menu row reads "Undo: <what>").
    pub(super) fn org_undo_set(&self, spec: lco_org::OrgUndoSpec, what: &str) {
        *self.org_undo.borrow_mut() = Some(spec);
        *self.org_undo_what.borrow_mut() = what.to_string();
        self.menu_undo_sync();
    }
    /// The pending Undo is over (pressed, timed out, another toast): its menu row goes with it.
    pub(super) fn org_undo_clear(&self) {
        if self.org_undo.borrow_mut().take().is_some() {
            self.org_undo_what.borrow_mut().clear();
            self.menu_undo_sync();
        }
    }
    /// The last row of the context menu while an Undo is pending (the pad's way to the toast's Undo, 6.6).
    fn undo_row(&self) -> Option<Value> {
        self.org_undo.borrow().as_ref()?;
        let what = self.org_undo_what.borrow();
        Some(with(
            &self.act("undo", &lco_core::ui_words::undo_row_label(&what), "undo"),
            &[("group", s("undo"))],
        ))
    }
    /// An open context menu gets, or loses, its Undo row at once.
    fn menu_undo_sync(&self) {
        if self
            .layers
            .borrow()
            .last()
            .is_none_or(|l| l.0 != "context-menu")
        {
            return;
        }
        let Value::Model(m) = self.get("Actions", "menu") else {
            return;
        };
        // only the last row changes, on the model the menu already shows: the cursor stays where it is
        if let Some(vm) = m.as_any().downcast_ref::<VecModel<Value>>() {
            let n = vm.row_count();
            let has = n > 0
                && vm
                    .row_data(n - 1)
                    .is_some_and(|a| text(&field(&a, "id")) == "undo");
            match (has, self.undo_row()) {
                (true, Some(row)) => vm.set_row_data(n - 1, row),
                (true, None) => {
                    vm.remove(n - 1);
                }
                (false, Some(row)) => vm.push(row),
                (false, None) => {}
            }
            return;
        }
        let mut v: Vec<Value> = m
            .iter()
            .filter(|a| text(&field(a, "id")) != "undo")
            .collect();
        v.extend(self.undo_row());
        self.put("Actions", "menu", rows(v));
    }
    fn context_menu(&self, p: &str) -> bool {
        let key = if p.is_empty() {
            self.selected.borrow().clone()
        } else {
            p.to_string()
        };
        let Some(g) = self.values.borrow().get(&key).cloned() else {
            return false;
        };
        self.choose(&key);
        let cats = self.categories_of(&key);
        let mods = self.mods_on(&key);
        let mut m = organize::menu(&organize::Facts {
            running: field(&g, "running") == b(true),
            favourite: field(&g, "favourite") == b(true),
            hidden: field(&g, "hidden") == b(true),
            categories: cats.len(),
            in_category: self.category_here().is_some_and(|c| cats.contains(&c)),
            pictures: self.has_art(),
            saves: self.saves_there(),
            online: self.page_seen(&key) && !self.page_online(),
            launch: self.launch_there(&key),
            controllers: true,
            modes: self.modes_there(&key),
            start_with: self.starts_hint(&key),
            // only a game a mod manager extension looks after that is switched on. 1.40: one row, the menu with Browse and Manage; an
            // older theme has the two pages
            nexus: self.mods_menu_is_flat() && mods,
            mods: if self.mods_menu_is_flat() {
                self.mods_has(&key)
            } else {
                mods
            },
        });
        if let Some(r) = m.iter_mut().find(|r| r.id == "ext.mods") {
            r.hint = self.mods_hint(&key);
        }
        // 1.49: in a theme of its own the menu says what the button says (GamePage.play-label); NXE has no such button
        if self.theme_id.is_some()
            && let Some(r) = m.iter_mut().find(|r| r.id == "game.play")
        {
            r.label =
                lco_core::ui_words::play_word(field(&g, "running") == b(true), self.played(&key));
        }
        self.layout_warm();
        if let Some(said) = self.layout_no_ip()
            && let Some(r) = m.iter_mut().find(|r| r.id == "game.controllers")
        {
            r.hint = said.into();
        }
        self.more_rows(&mut m);
        self.menu(&text(&field(&g, "name")), &key, 1, &m);
        true
    }
    /// SteamGrid, Save backups, Launch options, Hide game ... go under one "More options" row: into its small menu (1.39,
    /// `more_menu`), or in place for a theme older than that
    fn more_rows(&self, m: &mut Vec<organize::MenuRow>) {
        let Some((at, mut under)) = organize::under_more(m, &MORE) else {
            return;
        };
        let flat = self.hot_is_flat();
        let open = self.menu_more.get();
        let more = organize::MenuRow {
            id: MORE_ROW,
            label: "More options",
            hint: match (flat, open) {
                (false, _) => "",
                (true, true) => "\u{2212}",
                (true, false) => "+",
            }
            .into(),
            icon: "more",
        };
        m.insert(at, more);
        if !flat {
            *self.menu_under.borrow_mut() = under.iter().map(|r| self.menu_row(r)).collect();
        } else if open {
            m.splice(at + 1..at + 1, under.drain(..));
        }
    }
    fn menu_row(&self, r: &organize::MenuRow) -> Value {
        let row = with(&self.act(r.id, r.label, r.icon), &[("hint", s(&r.hint))]);
        if r.id == MORE_ROW && !self.hot_is_flat() {
            with(&row, &[("has-submenu", b(true)), ("group", s("menu"))])
        } else {
            row
        }
    }
    fn menu(&self, title: &str, key: &str, depth: u8, m: &[organize::MenuRow]) {
        let mut m: Vec<Value> = m.iter().map(|r| self.menu_row(r)).collect();
        m.extend(self.undo_row());
        self.put("Actions", "menu", rows(m));
        self.put("Actions", "menu-title", s(title));
        self.put("Actions", "menu-target-kind", s("game"));
        self.put("Actions", "menu-target-id", s(key));
        self.put("Actions", "menu-depth", n(depth.into()));
        self.menu_subtitle();
    }
    /// `Choice.shown` of a row of the list of games (Add to category): the count, the detail or an em dash on a real row
    pub(super) fn choice_shown(&self, c: &Value) -> Value {
        let line = lco_core::ui_words::choice_shown(
            field(c, "has-count") == b(true),
            num(&field(c, "count")) as i64,
            &text(&field(c, "detail")),
            text(&field(c, "id")) != "new",
        );
        with(c, &[("shown", s(&line))])
    }
    /// `Actions.menu-subtitle`: the open menu's line under its title, the subtitle of the game in front when the menu is about it
    pub(super) fn menu_subtitle(&self) {
        let sel = field(&self.get("Library", "selected"), "game");
        let line = lco_core::ui_words::menu_subtitle(
            &text(&self.get("Actions", "menu-target-kind")),
            &text(&self.get("Actions", "menu-target-id")),
            &text(&field(&sel, "key")),
            &text(&field(&sel, "subtitle")),
        );
        self.put("Actions", "menu-subtitle", s(&line));
    }
    fn close_layer(&self) {
        let gone = self.layers.borrow_mut().pop();
        let top = self.layers.borrow().last().map(|l| l.0.clone());
        // the menu it was opened from has the same rows to itself again (a list that is not about a game, "Games in ...", has no key)
        if let Some((l, key)) = gone
            && (l == "submenu" || l == "add-to-category" && !key.is_empty())
            && top.as_deref() == Some("context-menu")
        {
            let of = |m| key.strip_prefix(m);
            let of = of(saves::MENU).or(of(modes::MENU)).or(of(starts::MENU));
            self.context_menu(of.unwrap_or(&key));
        }
        self.menu_gone();
        self.push_layer();
    }
    /// The menu of a game chose its game, and gives back what was chosen before: opened from the guide it is mostly of another game than
    /// the place behind it (Home with a game in front, or a game's page) shows. What was picked in it goes by the menu's key.
    fn menu_gone(&self) {
        if self.layers.borrow().iter().any(|l| l.0 == "context-menu") {
            return;
        }
        let Some(was) = self.menu_before.take() else {
            return;
        };
        if *self.selected.borrow() != was {
            // the menu goes with its words
            let line = self.get("Actions", "menu-subtitle");
            self.choose(&was);
            self.put("Actions", "menu-subtitle", line);
        }
    }
    fn close_layers(&self) {
        // whatever closes the layers also ends a Search that was to lead back to the overlay
        self.search_back.set(false);
        if !self.layers.borrow().is_empty() {
            self.layers.borrow_mut().clear();
            self.menu_gone();
            self.push_layer();
        }
    }
    fn push_layer(&self) {
        let (l, p) = self
            .layers
            .borrow()
            .last()
            .cloned()
            .unwrap_or(("none".into(), String::new()));
        self.put("Nav", "layer-params", s(&p));
        self.put("Nav", "layer", s(&l));
        self.music_duck();
        idle::set_guide_open(l != "none");
        self.order_sync(&l);
        self.put("Dialog", "open", b(l == "dialog"));
        self.put("TextEntry", "active", b(l == "osk" || l == "text-entry"));
        self.org_settle();
        if !self.layers.borrow().iter().any(|l| l.0 == "logo") {
            self.logo_end();
        }
        self.captures_gate();
        self.gallery_gate();
        self.guide_menu_gate();
        self.friends_layer_gate();
        self.more_gate();
        self.focus();
        self.poll();
    }

    fn activate(self: &Rc<Live>, id: &str) {
        if id.is_empty() {
            return;
        }
        let (a, k) = id.split_once(':').unwrap_or((id, ""));
        // a group with no panel (Select in Games opens Sources) still opens
        let kind = self
            .item(id)
            .map(|i| text(&field(&i, "kind")))
            .unwrap_or_else(|| {
                if a == "group" {
                    a.into()
                } else {
                    String::new()
                }
            });
        match (kind.as_str(), a) {
            ("last", _) if k.is_empty() => {
                self.accept();
                self.go("library", "", "")
            }
            ("last", _) => self.launch(k),
            // an app starts at once: it has no page of its own
            ("app", _) => self.launch(id),
            ("game", _) => {
                self.accept();
                self.go("game", k, "")
            }
            ("group", _) if k == "categories" => {
                self.accept();
                self.coll_open();
            }
            ("group", _) => {
                if self.groups(k).is_empty() {
                    self.refuse(if k == "sources" {
                        "No games to sort by source yet."
                    } else {
                        "Lutris has no collections yet."
                    });
                } else {
                    self.accept();
                    self.open_group(k, "");
                }
            }
            ("category", _) => {
                self.accept();
                self.open_group("categories", k)
            }
            ("source", _) => {
                self.accept();
                self.open_group("sources", k)
            }
            ("figure", _) => {
                self.accept();
                self.take_avatar(&[s(k)]);
            }
            ("tip", _) => {
                let act = self
                    .list("tip")
                    .iter()
                    .find(|t| str_of(t, "id") == k)
                    .map(|t| str_of(t, "action"))
                    .unwrap_or_default();
                if act.is_empty() {
                    return;
                }
                if act == "sources" && self.groups("sources").is_empty() {
                    self.refuse("No games to sort by source yet.");
                    return;
                }
                // an app of the Apps channel starts as its own panel does (launch says yes or no itself)
                if act.starts_with("app:") {
                    self.launch(&act);
                    return;
                }
                self.accept();
                if act == "page:saves" {
                    self.saves_open()
                } else if act == "page:intros" {
                    // (the tip of an older NXE)
                    self.go("settings", "intro", "")
                } else if let Some(p) = act.strip_prefix("page:") {
                    self.go("home", "", p)
                } else if act == "settings" {
                    self.go("settings", "", "")
                } else if act == "settings:launch" {
                    self.launch_open_global_direct()
                } else if let Some(f) = act.strip_prefix("settings:") {
                    self.go("settings", f, "")
                } else if act == "search" {
                    self.search("")
                } else if act == "themes" {
                    self.go("theme-picker", "", "")
                } else if act == "guide" {
                    self.guide()
                } else if act == "power" {
                    self.open_layer("power", "")
                } else if act == "collections" {
                    self.coll_open()
                } else if act == "sources" {
                    self.open_group("sources", "")
                } else if act == "library" {
                    self.go("library", "", "")
                } else if act == "filter" {
                    // the library, its filter over it
                    self.go("library", "", "");
                    self.open_layer("filter", "")
                } else if act == "hidden" {
                    self.open_collection("hidden")
                } else if act == "hide-welcome" {
                    self.hide_welcome_ask()
                }
            }
            // 1.60: a friend on Home: their chat
            ("friend", _) => self.friends_open(&format!("{}{k}", friends::CHAT)),
            (_, "page") if k == friends::PAGE => self.friends_open(""),
            (_, "page") if k == "hidden" => {
                self.accept();
                self.open_collection("hidden")
            }
            // the recorded sessions of every game (the page is entered from here and from nowhere else)
            (_, "page") if k == "presentmon" => {
                self.accept();
                self.go("home", "", "presentmon")
            }
            (_, "page") if k == "shaders" => {
                self.accept();
                self.go("home", "", "shaders")
            }
            (_, "page") if k == "downloads" => {
                self.accept();
                self.go("home", "", "downloads")
            }
            (_, "page") if k == "nexus" => {
                self.accept();
                self.go("home", "", "nexus")
            }
            (_, "page") if k == "gallery" => {
                self.accept();
                self.go("home", "", "gallery")
            }
            (_, "page") if k == "saves" => {
                self.accept();
                self.saves_open()
            }
            (_, "page") => {
                self.accept();
                self.go(k, "", "")
            }
            (_, "profile") => {
                self.accept();
                self.go("home", "", "profile")
            }
            (_, "settings") => {
                self.accept();
                self.go("settings", "", "")
            }
            (_, "themes") => {
                self.accept();
                self.go("theme-picker", "", "")
            }
            (_, "spotify") => {
                self.accept();
                self.go("home", "", "spotify");
                self.spotify_do("opened", 0.0)
            }
            (_, "search") => {
                self.accept();
                self.search("");
            }
            (_, "power") => self.open_layer("power", ""),
            _ => {}
        }
    }
    /// 1.21: is `id` an action the game list shows greyed? `Actions.invoke` of it does nothing, so a theme need not test
    /// `enabled`. Only the theme's own `Actions.invoke` asks: a menu row (`invoke-menu`, `invoke-on`) is not a row of the game
    /// list, even when it has the same id.
    fn game_action_greyed(&self, id: &str) -> bool {
        let Value::Model(m) = self.get("Actions", "game") else {
            return false;
        };
        let list: Vec<(String, bool)> = m
            .iter()
            .map(|a| (text(&field(&a, "id")), field(&a, "enabled") != b(false)))
            .collect();
        let list: Vec<(&str, bool)> = list.iter().map(|(i, e)| (i.as_str(), *e)).collect();
        lco_core::ui_words::invoke_refused(&list, id)
    }
    fn invoke(self: &Rc<Live>, id: &str, target: &str) {
        // a row of a small menu of the guide: the menu closes, and the game it is about is the one of its card
        let of_card = self.guide_menu_ran(id);
        let target = match &of_card {
            Some(key) if target.is_empty() => key.as_str(),
            _ => target,
        };
        let key = if target.is_empty() {
            self.selected.borrow().clone()
        } else {
            target.to_string()
        };
        match id {
            // what an empty list offers (`Library.empty-action`)
            "library.clear-filters" => {
                self.accept();
                self.org_do(lco_org::clear_filters);
            }
            "game.properties" => self.launch_open(&key),
            "game.controllers" => self.layout_open(&key),
            "undo" => {
                self.close_layers();
                self.org_undo_run();
            }
            MORE_ROW if !self.hot_is_flat() => self.more_press(),
            MORE_ROW => {
                self.menu_more.set(!self.menu_more.get());
                self.sound("list-click");
                self.context_menu(&key);
            }
            "game.play" => {
                self.close_layers();
                if self.running_keys().contains(&key) {
                    tracing::info!("back to the game: {key}, running {:?}", self.running_keys());
                    self.return_to_game(Some(&key));
                } else {
                    self.launch(&key);
                }
            }
            "game.stop" => self.ask_stop(&key),
            "game.details" => {
                self.accept();
                self.go("details", &key, "")
            }
            "game.favourite" => self.set_flag(&key, Flag::Favorite),
            "game.hide" | "game.unhide" => self.set_flag(&key, Flag::Hidden),
            "game.categories" => self.open_categories(&key),
            "coll.pick" | "coll.show" | "coll.games" | "coll.rename" | "coll.delete"
            | "coll.new" => self.coll_do(id, target),
            "game.remove-from-category" => self.leave_category(&key),
            "game.steamgrid" => self.open_layer("submenu", &key),
            "game.saves" => self.open_layer("submenu", &format!("{}{key}", saves::MENU)),
            "game.modes" => self.open_layer("submenu", &format!("{}{key}", modes::MENU)),
            "game.start-with" => self.open_layer("submenu", &format!("{}{key}", starts::MENU)),
            "game.mods" => self.nexus_for_game(&key),
            "ext.mods" => self.mods_open(&key),
            "game.menu" => self.open_layer("context-menu", &key),
            "game.online" => {
                self.accept();
                self.close_layers();
                self.set_param("online-info", "true");
                self.toast(
                    "Online details are on. Settings, Customization, Game page turns them off.",
                );
            }
            "art.browse" => {
                self.accept();
                self.go("pictures", &key, "")
            }
            "art.logo" => {
                self.close_layers();
                self.open_layer("logo", &key)
            }
            "art.auto" | "art.reset" => {
                let (want, t) = match id {
                    "art.auto" => (crate::choose::Want::Auto, "Replacing the pictures of"),
                    _ => (
                        crate::choose::Want::Reset(None),
                        "Putting back the pictures of",
                    ),
                };
                let name = self.name_of(&key);
                self.close_layers();
                if self.art_change(&key, want) {
                    self.sound("accept");
                    self.toast(&format!("{t} {name}..."));
                }
            }
            "nav.resume" => self.resume(),
            "nav.quit-game" => {
                if let Some((id, name)) = quit_target(&self.guide_facts()) {
                    self.accept();
                    self.ask_stop_named(&id, &name);
                }
            }
            "nav.home" => {
                self.accept();
                self.close_layers();
                self.go("home", "", "");
                // the route reset leaves the channel the last visit had; Home means the start channel
                let start = num(&self.get("Channels", "start")) as i64;
                let count = self.channel_ids().0.len() as i64;
                if (0..count).contains(&start) {
                    tracing::info!("home row: channel {start}");
                    self.select(start, -1);
                }
            }
            "nav.library" => {
                self.accept();
                self.go("library", "", "")
            }
            // 1.49: what a card of the guide leads to; its Share part is a page of its own here
            lco_core::guide_cards::OPEN_GAME => {
                if target.is_empty() {
                    return;
                }
                // (a notice outlives its game)
                match self.game_key(target) {
                    Some(k) => {
                        self.accept();
                        self.go("game", &k, "")
                    }
                    None => self.refuse("That game was not found."),
                }
            }
            lco_core::guide_cards::OPEN_DOWNLOADS => {
                self.accept();
                self.go("home", "", "downloads")
            }
            lco_core::guide_cards::OPEN_SHARE => self.invoke("nav.captures", ""),
            // 1.49: the card of the song, in the guide that is up
            id if lco_core::guide_cards::music_id(id).is_some() => {
                self.accept();
                self.song_press(id);
            }
            "nav.search" => {
                self.accept();
                // from the guide the guide stays under the keyboard: B shows it again where it was
                if !search::guide_is_top(&self.layers.borrow()) {
                    self.close_layers();
                }
                self.search("")
            }
            "nav.profile" => {
                self.accept();
                self.go("home", "", "profile")
            }
            "nav.figures" => {
                self.accept();
                self.go("home", "", "figures")
            }
            "nav.themes" => {
                self.accept();
                self.go("theme-picker", "", "")
            }
            "nav.settings" => {
                self.accept();
                self.go("settings", "", "")
            }
            // no guide row leads here (that would change the guide's pictures): the id is for the themes that list it
            "nav.extensions" => {
                self.accept();
                self.go("extensions", "", "")
            }
            // the guide's Controllers tab (the rows are never greyed here: the pages say what
            // InputPlumber does). Controller order is the shared order sub-page (`order.rs`), Controller settings is the
            // console's own pages, Controller layout the buttons page like a game's.
            "nav.controller-order" | "nav.controllers" => self.order_open(),
            "nav.controller-settings" => {
                self.accept();
                self.go("settings", "pads", "")
            }
            "nav.layout" => {
                self.accept();
                self.layout_profiles_open_global()
            }
            "nav.power" => self.open_layer("power", ""),
            "power.quit" => {
                self.accept();
                self.close_layers();
                // a stick calibration in the middle of measuring: its stick's zones go back before the console goes
                self.calib_abandon();
                if self.trial {
                    tracing::info!("quit was asked for");
                } else {
                    let _ = slint::quit_event_loop();
                }
            }
            // 1.60: `nav.friends`, `friends.chat`, `friend.join` ...
            id if self.friends_invoke(id, target) => {}
            id if self.power_invoke(id) => {}
            // 1.39, 1.53: A on what opens a small menu of the guide
            id if self.guide_menu_press(id) => {}
            // 1.35: A on a hot row of the guide (the Volume row is muted; the others have nothing for A)
            id if self.hot_press(id) => {}
            id if self.share_invoke(id) => {}
            id if self.saves_invoke(id, &key) => {}
            id if self.modes_invoke(id, &key) => {}
            id if self.starts_invoke(id, &key) => {}
            id if self.nexus_invoke(id, &key) => {}
            id if id.starts_with("modman.") => self.modman_menu_do(id),
            _ => {}
        }
    }

    // ---- games
    fn running_keys(&self) -> Vec<String> {
        // (a trial has pretend games, its tests also some of the tracker's)
        let pretend = self.trial_games.borrow();
        let running = self.running.borrow();
        let keys = pretend.iter().map(|g| g.0.clone());
        keys.chain(running.iter().filter_map(running_key)).collect()
    }
    fn launch(self: &Rc<Live>, key: &str) {
        self.launch_to(key, None);
    }
    /// `join`: into the game of this friend on Steam.
    fn launch_to(self: &Rc<Live>, key: &str, join: Option<&str>) {
        // an app of the Apps channel ("app:<id>") is no tile of the library
        let app = lco_core::apps::by_key(key);
        let g = self.values.borrow().get(key).cloned();
        if app.is_none() && g.is_none() {
            return;
        }
        if self.running_keys().contains(&key.to_string()) {
            self.return_to_game(Some(key));
            return;
        }
        if self.launching.borrow().is_some() {
            return;
        }
        if self.saves_back(key) {
            self.refuse("Its saves are being put back. Try again in a moment.");
            return;
        }
        // an update of Foyer changed the browser it runs in, and that one is not here yet
        if app.is_some() && self.brave_blocks() {
            self.nexus.open_url.borrow_mut().take();
            return;
        }
        let name = match app {
            Some(a) => a.label.to_string(),
            None => text(&field(&g.unwrap_or(Value::Void), "name")),
        };
        let token = next_launch_token();
        // a Steam game while Steam is closed: Steam is started clean first, the game once it answers
        let mut steam_first = false;
        // a game that only knows Xbox controllers: everybody gets one first
        let mut pads_first = false;
        let game = self.steam_game_of(key);
        self.friends_start_joins(key, join);
        // it was called off a moment ago, and is wanted again
        let again = match self.called_off_again(key) {
            // it was quit just now, and is still ending
            Again::New if self.is_quit(key) => Again::Wait,
            again => again,
        };
        let started = if self.trial || again != Again::New {
            Ok(())
        } else if let Some(a) = app {
            // 1.31: a page of Nexus Mods the browser opens at (a free member's download)
            start_app(a, key, self.nexus.open_url.borrow_mut().take().as_deref())
        } else {
            self.launch_ask(key, token, &game).map(|first| {
                steam_first = first == First::Steam;
                pads_first = first == First::Pads;
            })
        };
        let asked = !steam_first && !pads_first && again != Again::Wait;
        // (nobody was asked now: the one that was called off is still on its way, and Steam takes it to the friend)
        let started = started.and_then(|()| match asked {
            true => self.friends_start_join(key).unwrap_or(Ok(())),
            false => Ok(()),
        });
        if let Err(e) = started {
            self.refuse(&format!("{name} could not be started.\n{e}"));
            return;
        }
        self.sound("launch");
        // the layouts follow the game once its window has the focus
        // (a game without a stable id leaves the owner of the running ones alone)
        if let Some(id) = self.stable_of(key) {
            layout_apply::set_game(Some(id));
            lco_desktop::gyro::wake();
        }
        self.close_layers();
        self.choose(key);
        self.put(
            "Session",
            "splash",
            self.made(
                "splash",
                &[
                    ("active", b(true)),
                    ("key", s(key)),
                    ("name", s(&name)),
                    ("status", s("starting")),
                    ("can-cancel", b(true)),
                    (
                        "message",
                        s(if steam_first {
                            steam::STARTING_STEAM
                        } else {
                            ""
                        }),
                    ),
                ],
            ),
        );
        if let Ok(id) = key.parse() {
            self.start_art(id);
            // what is missing comes in a moment
            self.hero_ask(id, true);
        }
        *self.launching.borrow_mut() = Some(Launching {
            key: key.into(),
            since: Instant::now(),
            seen: false,
            away: false,
            steam: false,
            steamed: false,
            appid: game.appid,
            busy: false,
            token,
            steam_wait: steam_first,
            asked,
            lutris_ended: matches!(again, Again::OnItsWay { lutris_ended: true }),
            page: None,
        });
        if app.is_none() {
            self.game_comes(key, token, asked);
        }
        if pads_first {
            self.ask_in_time(key, token);
        }
        self.film_end();
        if let Some(v) = self.avatar.get() {
            v.game_starts();
        }
        if let Some(t) = self.tracker.borrow().as_ref() {
            t.poke();
        }
        self.under_note();
        self.change(
            |st| {
                st.push(Place {
                    route: "splash".into(),
                    params: key.into(),
                    page: String::new(),
                })
            },
            "push",
        );
        if matches!(again, Again::OnItsWay { .. }) {
            // Steam may be at work on it: its page says so
            self.look_at_tracked(key);
        }
    }
    /// Lutris is asked for the game now, unless something else comes first.
    fn launch_ask(
        self: &Rc<Live>,
        key: &str,
        token: u64,
        game: &steam::SteamGame,
    ) -> Result<First, String> {
        let l = &self.launcher.borrow().clone()?;
        // a virtual pad whose real pad is gone would be player 1 in the game
        lco_desktop::inputplumber::drop_orphans_now();
        let steam_first = match self.steam_plan(game) {
            (steam::FirstStep::StartAndWait, _) => self.steam_first(l, key, token, None),
            (steam::FirstStep::WaitOnly, own) => self.steam_first(l, key, token, own),
            (steam::FirstStep::CallLutris, _) => false,
        };
        if steam_first {
            return Ok(First::Steam);
        }
        if self.is_xbox_only(&[key.to_owned()]) {
            return Ok(First::Pads);
        }
        self.ask_lutris(l, key).map(|()| First::Nothing)
    }
    /// The launch that waited for the end of the one before, which was called off or quit
    fn launch_goes_on(self: &Rc<Live>, key: &str) {
        let waits = |l: &&Launching| l.key == key && !l.asked && !l.steam_wait;
        let Some(token) = self
            .launching
            .borrow()
            .as_ref()
            .filter(waits)
            .map(|l| l.token)
        else {
            return;
        };
        let started = match lco_core::apps::by_key(key) {
            _ if self.trial => Ok(First::Nothing),
            Some(a) => start_app(a, key, None).map(|()| First::Nothing),
            None => self.launch_ask(key, token, &self.steam_game_of(key)),
        };
        match started {
            Err(e) => self.launch_fails(key, &e),
            Ok(First::Pads) => self.ask_in_time(key, token),
            Ok(first) => {
                if let Some(l) = self.launching.borrow_mut().as_mut() {
                    l.since = Instant::now();
                    l.asked = first == First::Nothing;
                    l.steam_wait = first == First::Steam;
                }
                if first == First::Steam {
                    let sp = self.get("Session", "splash");
                    let says = with(&sp, &[("message", s(steam::STARTING_STEAM))]);
                    self.put("Session", "splash", says);
                }
            }
        }
    }
    /// A game that does not run has no say over the controllers: they go back to the latest one that does, else to none.
    fn pads_go_back(self: &Rc<Live>, key: &str) {
        let Some(id) = self.stable_of(key) else {
            return;
        };
        let left: Vec<(String, Option<String>)> = self
            .running_keys()
            .into_iter()
            .map(|k| {
                let st = self.stable_of(&k);
                (k, st)
            })
            .collect();
        let heir = layout::heir_after(&left, key);
        self.layout_reconcile(move |a| {
            if a.game.as_deref() == Some(id.as_str()) {
                a.game = heir;
            }
        });
    }
    /// The start script of an app's browser ended. It gives 0 whatever became of the browser, so one that is not seen a
    /// moment later did not start. (It may be there: one that still runs takes over what is asked of it.)
    fn app_ended(self: &Rc<Live>, key: &str, code: Option<i32>) {
        self.lutris_ended(key, code);
        let waits = |l: &Launching| (l.key == key && !l.seen).then_some(l.token);
        let token = self.launching.borrow().as_ref().and_then(waits);
        let Some(token) = token.filter(|_| code == Some(0)) else {
            return;
        };
        let (me, key) = (Rc::downgrade(self), key.to_string());
        slint::Timer::single_shot(APP_COMES, move || {
            let Some(h) = me.upgrade() else { return };
            let waits = |l: &Launching| l.token == token && !l.seen;
            if h.launching.borrow().as_ref().is_some_and(waits) {
                h.lutris_ended(&key, None);
            }
        });
    }
    fn lutris_ended(self: &Rc<Live>, key: &str, code: Option<i32>) {
        self.start_ended(key, code, true);
    }
    /// Who was asked to start it is done with that: Lutris, or Steam alone.
    fn start_ended(self: &Rc<Live>, key: &str, code: Option<i32>, by_lutris: bool) {
        let who = if by_lutris { "lutris" } else { "steam" };
        tracing::info!("{who} ended: {code:?}");
        if self.called_off_lutris(key, code) | self.quit_lutris(key) {
            return;
        }
        if code == Some(0) && by_lutris {
            self.parts_worked(LUTRIS);
        }
        if let Some(t) = self.tracker.borrow().as_ref() {
            t.poke();
        }
        if code != Some(0) {
            self.game_does_not_come(key);
        }
        let mut launching = self.launching.borrow_mut();
        let launch = launching.as_mut().filter(|l| l.key == key && !l.seen);
        let is_launch = launch.is_some();
        if let Some(l) = launch {
            l.lutris_ended = true;
            l.asked &= code == Some(0);
        }
        drop(launching);
        if !is_launch && !self.running_keys().iter().any(|k| k == key) {
            self.library_after_lutris();
        }
        let failed = self
            .launching
            .borrow()
            .as_ref()
            .is_some_and(|l| l.key == key && !l.seen)
            && code != Some(0);
        let message = match lco_core::apps::by_key(key) {
            Some(a) => format!("{} could not be started. Press B to go back.", a.label),
            None => "Lutris could not start it. Press B to go back.".to_string(),
        };
        if failed {
            if by_lutris {
                self.parts_failed(
                    LUTRIS,
                    &format!("it ended with {code:?} instead of starting a game"),
                );
            }
            self.pads_go_back(key);
            let sp = self.get("Session", "splash");
            self.put(
                "Session",
                "splash",
                with(&sp, &[("failed", b(true)), ("message", s(&message))]),
            );
        }
    }
    fn tracked(self: &Rc<Live>, l: Vec<RunningGame>) {
        let l = self.without_called_off(l);
        let l = self.without_quit(l);
        let names = |l: &[RunningGame]| l.iter().map(|g| g.name.clone()).collect::<Vec<_>>();
        // a Steam group with no game process yet is Steam at work (starting, updating, asking),
        // not the game: the Steam client must never be taken for a running game
        let (starting, l): (Vec<_>, Vec<_>) = l
            .into_iter()
            .partition(|g| g.steam == Some(SteamPhase::Launching));
        let was_nothing =
            self.running.borrow().is_empty() && self.steam_starting.borrow().is_empty();
        if self.quit_there() && was_nothing && l.is_empty() && starting.is_empty() {
            // the end of a game that was quit: everybody took it for ended before
            return self.quit_look();
        }
        if starting.is_empty() {
            tracing::info!("running games: {:?}", names(&l));
        } else {
            tracing::info!(
                "running games: {:?}, steam prepares: {:?}",
                names(&l),
                names(&starting)
            );
        }
        self.steam_wait(&starting, &l);
        *self.steam_starting.borrow_mut() = starting;
        let ended = if l.is_empty() {
            let old = self.running.borrow();
            let pids: Vec<u32> = old.iter().flat_map(|g| g.pids.iter().copied()).collect();
            (!old.is_empty()).then_some(pids)
        } else {
            None
        };
        *self.running.borrow_mut() = l;
        // the console is next: its memory first
        if ended.is_some() {
            self.memory_back();
        }
        self.games_changed();
        self.playing_tick();
        if !self.trial {
            // the first list too: what a console that ended before its game left behind
            lco_desktop::hot::tidy_overlays();
        }
        if let Some(pids) = ended {
            self.ended.replace(pids.clone());
            self.back_after_game(pids);
        }
        self.quit_look();
    }
    /// The tracker only speaks up when something changes: what it said last is looked at again.
    fn tracked_again(self: &Rc<Live>) {
        let l = self.tracker_said.borrow().clone();
        self.tracked(l);
    }
    fn games_changed(self: &Rc<Live>) {
        self.layout_games();
        let keys = self.running_keys();
        let mut ended = self.ran.replace(keys.clone());
        ended.retain(|k| !keys.contains(k));
        let is_ended = !ended.is_empty();
        ended.retain(|k| !self.is_called_off(k));
        // called off just after its start: the user is somewhere already
        let is_unwanted = is_ended && ended.is_empty();
        if !ended.is_empty() {
            // Lutris writes it down in a moment. The rows made below have to know it now
            self.played_now(&ended);
            self.library_after_game();
        }
        let list = self.running_list();
        let was = self.get("Session", "has-running") == b(true);
        let now = !list.is_empty();
        self.put(
            "Session",
            "primary",
            self.primary_of(&list)
                .cloned()
                .unwrap_or(self.made("running", &[])),
        );
        // (one that was quit may still write to its files: `quit_is_gone` comes back here for them)
        let there = self.keys_there();
        self.saves_after(&there);
        self.pm_after(&there);
        self.reclaim_after();
        // a mod file that waited for the end of its game goes in now
        if !self.quit_goes_on() {
            self.modman_due();
        }
        // nothing may be changed while the game runs: the page in front says so, and takes it back at its end
        if was != now && self.modman_here() {
            self.modman_look();
        }
        self.put("Session", "running", rows(list));
        self.put("Session", "has-running", b(now));
        self.audio.send(Cmd::Game(now));
        self.start_page_begins(&keys);
        if was && !now {
            self.read_library();
        }
        self.remake();
        self.channels();
        self.main_rows();
        // a guide that is up: the card of what runs comes and goes with it (1.49)
        self.cards_moved();
        self.hero_look();
        self.gates();
        self.film_look();
        // a launch still on its way (Steam prepares it) keeps its splash when another game ends
        let pending = self.launching.borrow().as_ref().is_some_and(|l| !l.seen);
        if was && !now && !pending && !is_unwanted {
            self.returned();
        } else if now && !was && self.top().route != "splash" && self.focused.get() {
            self.toast("A game is running.");
        }
        self.overlay_standby_sync();
        self.halt_sync();
    }
    /// `Session.running` as it is now.
    fn running_list(&self) -> Vec<Value> {
        if self.trial {
            let keys = self.running_keys();
            return keys.iter().map(|k| self.running_row(k, true)).collect();
        }
        self.running
            .borrow()
            .iter()
            .filter_map(|r| Some(self.running_row(&running_key(r)?, r.can_stop)))
            .collect()
    }
    fn running_row(&self, key: &str, can_stop: bool) -> Value {
        let g = self
            .values
            .borrow()
            .get(key)
            .cloned()
            .unwrap_or(Value::Void);
        // an app has no tile: its name, and a picture the theme makes (1.49: a theme of its own gets the program's icon)
        let app = lco_core::apps::by_key(key);
        let icon = app.and_then(|_| media_icons::own(key));
        let name = match app {
            Some(a) => a.label.to_string(),
            None => text(&field(&g, "name")),
        };
        self.made(
            "running",
            &[
                ("key", s(key)),
                ("name", s(&name)),
                (
                    "tile",
                    match (&icon, field(&g, "tile")) {
                        (Some(i), _) => Value::Image(i.clone()),
                        (None, Value::Void) => Value::Image(clear()),
                        (None, v) => v,
                    },
                ),
                (
                    "tile-generated",
                    b(icon.is_none() && (app.is_some() || field(&g, "tile-generated") == b(true))),
                ),
                ("state", s("running")),
                (
                    "uptime-text",
                    s(&guide_cards::uptime(self.running_for(key))),
                ),
                ("can-stop", b(can_stop)),
            ],
        )
    }
    /// once a second: what becomes of a launch; whether anybody is there
    fn watch(self: &Rc<Live>) {
        if self.trial {
            let mut due = false;
            self.trial_games.borrow_mut().retain(|g| {
                let on = g.1.elapsed() < Duration::from_secs(7);
                due |= !on;
                on
            });
            if due {
                self.games_changed();
            }
        }
        let (mut begin, mut slow) = (None, false);
        if let Some(l) = self.launching.borrow_mut().as_mut() {
            let t = l.since.elapsed().as_secs();
            if self.trial && t >= 4 && !l.seen {
                begin = Some(l.key.clone());
            }
            if t >= 15 && !l.seen && !l.steam && !l.busy && !l.steam_wait {
                slow = true;
            }
            // its processes are there, and still no window
            slow |= !l.away && l.page.as_ref().is_some_and(|p| p.age() >= SLOW);
            // (the games of a trial have no windows)
            l.away |= self.trial && l.seen;
        }
        if let Some(k) = begin {
            self.trial_games.borrow_mut().push((k, Instant::now()));
            self.games_changed();
        }
        if slow {
            let sp = self.get("Session", "splash");
            if field(&sp, "slow") != b(true) && field(&sp, "active") == b(true) {
                self.put("Session", "splash", with(&sp, &[("slow", b(true))]));
            }
        }
        self.start_page_look();
        if !self.trial {
            self.steam_launch_tick();
        }
        // a launch that never came; one Steam prepares does not time out (Steam tells when it gives up)
        let late = self
            .launching
            .borrow()
            .as_ref()
            // a wait for Steam ends by itself (a sign-in may take longer)
            .filter(|l| {
                l.since.elapsed().as_secs() > 180 && !l.seen && !l.steam && !l.busy && !l.steam_wait
            })
            .map(|l| l.steamed);
        match late {
            Some(true) => self.steam_gave_up(),
            // (while its page is up B still calls it off: Lutris may be fetching what it needs)
            Some(false) if self.top().route != "splash" => {
                *self.launching.borrow_mut() = None;
            }
            _ => {}
        }
        self.attract_tick();
        self.music_tick();
        self.song_tick();
        self.notices_tick();
        self.unlocks_news();
        self.heap_tick();
        self.reclaim_tick();
        self.memory_tick();
        self.memory_log_tick();
        self.playing_tick();
        self.shaders_tick();
        // 1.30: the download manager starts with the first tick (a thread; the engine only with the first download)
        self.downloads_start();
        self.share_leftovers();
        self.gallery_start();
        self.hidden_tick();
        self.lutris_tick();
        self.friends_second();
        self.updates_tick();
        self.parts_tick();
        self.update_page_sync();
        self.brave_tick();
        let idle = self.attract_on()
            || !self.focused.get()
            || self.last_input.get().elapsed() > Duration::from_secs(300);
        if self.get("Motion", "idle") != b(idle) {
            self.put("Motion", "idle", b(idle));
            self.gates();
        }
    }
    pub(crate) fn leave_splash(self: &Rc<Live>, action: &str) {
        if self.top().route != "splash" {
            return;
        }
        {
            let mut st = self.stack.borrow_mut();
            st.clear();
            st.push(Place {
                route: "home".into(),
                ..Default::default()
            });
        }
        self.under_prune();
        self.put("Nav", "previous-route", s("splash"));
        self.push_place(action);
        self.page_left();
        // the game Home still looks at (1.49)
        self.page_turn();
        self.focus();
        self.poll();
    }
    /// the last game has ended
    fn returned(self: &Rc<Live>) {
        self.shaders_after_game();
        *self.launching.borrow_mut() = None;
        self.put("Session", "splash", self.made("splash", &[]));
        self.comes_back_end();
        if let Some(v) = self.avatar.get() {
            v.back_from_a_long_game();
        }
    }
    /// The way back from a game leads Home. `plays`: Home comes in as after the start; else it stands there already
    fn home_comes(self: &Rc<Live>, plays: bool) {
        self.close_layers();
        self.put("Lco", "returning", b(true));
        self.start_clock(plays);
        {
            let mut st = self.stack.borrow_mut();
            st.clear();
            st.push(Place {
                route: "home".into(),
                ..Default::default()
            });
        }
        self.under_prune();
        self.put("Nav", "previous-route", s("splash"));
        self.push_place("root");
        self.page_left();
        self.page_turn();
        self.focus();
        self.poll();
    }
    /// Lco.starting for as long as the start is played (or only `returning`, when there is nothing to play)
    pub fn start_clock(self: &Rc<Live>, plays: bool) {
        self.put("Lco", "starting", b(plays));
        let me = Rc::downgrade(self);
        let t = Timer::default();
        t.start(
            TimerMode::SingleShot,
            Duration::from_millis(
                (self.ms("start_ms", 2100) as f64 * self.motion().max(0.1)) as u64,
            ),
            move || {
                if let Some(h) = me.upgrade() {
                    h.start_is_over();
                }
            },
        );
        *self.start_timer.borrow_mut() = Some(t);
    }
    fn start_is_over(&self) {
        self.put("Lco", "starting", b(false));
        self.put("Lco", "returning", b(false));
    }
    fn ask_stop(self: &Rc<Live>, key: &str) {
        let name = text(&field(
            &self
                .values
                .borrow()
                .get(key)
                .cloned()
                .unwrap_or(Value::Void),
            "name",
        ));
        // a key that is not a tile (the running list knows it by uuid): the running game's own name,
        // never an appid, and no name at all when the tracker had only the neutral one
        let name = if name.is_empty() {
            find_running(&self.running.borrow(), key)
                .map(|r| r.name.clone())
                .filter(|n| !lco_core::steam_names::is_placeholder(n))
                // an app is no tile in the library: its own label
                .or_else(|| lco_core::apps::by_key(key).map(|a| a.label.to_owned()))
                .unwrap_or_default()
        } else {
            name
        };
        self.ask_stop_named(key, &name);
    }
    /// The one confirm of stopping a game or closing an app (Stop in a game's menu, Quit game in the guide): see
    /// `lco_core::guide::stop_confirm`.
    fn ask_stop_named(self: &Rc<Live>, key: &str, name: &str) {
        *self.stopping.borrow_mut() = key.into();
        // an app of the Apps channel is closed, a game stopped (theme API 1.15 `DialogSpec.subject-kind`)
        let kind = lco_core::guide::subject_kind(key);
        let (_, body, buttons) = lco_core::guide::stop_confirm(kind);
        // the spec names the game (a theme with a plain dialog screen shows this title); the NXE dialog screen shows the fixed
        // "Stop the game?" / "Close the app?" over the panel instead and draws the name inside it
        let title = lco_core::guide::stop_title(kind, name);
        // the game stands in the panel: its name and its picture
        let shown = match (name.is_empty(), kind) {
            (false, _) => name,
            (true, lco_core::guide::SUBJECT_APP) => "App",
            (true, _) => lco_core::steam_names::FALLBACK_NAME,
        };
        let picture = self.game_picture(key, || {
            find_running(&self.running.borrow(), key).and_then(|r| r.steam_appid)
        });
        self.ask_with("stop", &title, body, &buttons, Some((shown, kind, picture)));
    }
    /// The picture that stands for a game or an app in a question: its tile (`None` for one that is only generated: the dialog screen
    /// draws a letter then). A Steam game on no shelf has no tile: Steam's own cached cover of `appid` stands in.
    fn game_picture(&self, key: &str, appid: impl FnOnce() -> Option<u32>) -> Option<Value> {
        let game = self.values.borrow().get(key).cloned();
        let game = game.unwrap_or(Value::Void);
        let tile = field(&game, "tile");
        if matches!(tile, Value::Image(_)) && field(&game, "tile-generated") != b(true) {
            return Some(tile);
        }
        appid()
            .and_then(lco_core::steam_names::cover)
            .and_then(|p| load(&p))
            // 1.49: an app has its program's icon, in a theme of its own
            .or_else(|| media_icons::own(key))
            .map(Value::Image)
    }
    /// The `subject-` fields of a question's spec: what it is about, its kind ("game" | "app") and its picture (when it has one).
    fn subject(
        &self,
        name: &str,
        kind: &str,
        picture: Option<Value>,
    ) -> Vec<(&'static str, Value)> {
        // only a name without a picture gets its initial
        let initial = if picture.is_some() {
            String::new()
        } else {
            lco_core::guide::initial(name)
        };
        let mut f = vec![
            ("subject-name", s(name)),
            ("subject-kind", s(kind)),
            ("subject-initial", s(&initial)),
            ("subject-has-picture", b(picture.is_some())),
        ];
        f.extend(picture.map(|p| ("subject-picture", p)));
        f
    }
    fn ask(self: &Rc<Live>, id: &str, title: &str, body: &str, buttons: &[&str]) {
        self.ask_with(id, title, body, buttons, None);
    }
    /// `ask` for a question about one thing: its name, its kind and its picture ([`Self::subject`]).
    fn ask_with(
        self: &Rc<Live>,
        id: &str,
        title: &str,
        body: &str,
        buttons: &[&str],
        subject: Option<(&str, &str, Option<Value>)>,
    ) {
        let mut f = vec![
            ("kind", s("confirm")),
            ("title", s(title)),
            ("body", s(body)),
            ("buttons", rows(buttons.iter().map(|t| s(t)).collect())),
            ("default-index", n(CONFIRM_CANCEL as f64)),
            ("danger-index", n(CONFIRM_YES as f64)),
            ("cancel-index", n(CONFIRM_CANCEL as f64)),
            ("progress", n(-1.0)),
            (
                "confirm",
                b(lco_core::ui_words::dialog_confirm(id, buttons.len())),
            ),
        ];
        if let Some((name, kind, picture)) = subject {
            f.extend(self.subject(name, kind, picture));
        }
        self.dialog_shows(id, &f);
    }
    /// The dialog `id` with these fields of its spec comes up; `answered` gets the button.
    fn dialog_shows(self: &Rc<Live>, id: &str, f: &[(&str, Value)]) {
        if id != captures::ASK {
            // another question takes the place of the captures' one: that is a no
            self.captures_answer(false);
        }
        if id != gallery::ASK {
            self.gallery_answer(false);
        }
        *self.dialog.borrow_mut() = id.into();
        let spec = with(&self.made("dialog", f), &[("id", s(id))]);
        self.put("Dialog", "spec", spec);
        self.open_layer("dialog", "");
    }
    /// Stop the game this key names (library id or uuid), without asking: the question was answered here. (The guide over a
    /// game asks itself: `quit_game`.)
    pub(super) fn stop_game(self: &Rc<Live>, key: &str) {
        if self.trial {
            self.trial_games.borrow_mut().retain(|g| g.0 != key);
            self.games_changed();
            return;
        }
        if let Some(r) = find_running(&self.running.borrow(), key).cloned() {
            let name = r.name.clone();
            let _ = lco_core::stop::spawn_stop(r, Default::default(), move |o| {
                post(move |h| {
                    h.toast(&o.toast(&name));
                    if let Some(t) = h.tracker.borrow().as_ref() {
                        t.poke();
                    }
                })
            });
        }
    }
    fn answered(self: &Rc<Live>, i: i64) {
        let id = std::mem::take(&mut *self.dialog.borrow_mut());
        let yes = match id.as_str() {
            saves_page::DELETE => self.backups_goes(i),
            steam::START => self.steam_starts_at(i),
            lutris_page::ASK_GONE => i < 2,
            _ => i == CONFIRM_YES,
        };
        self.sound(if yes { "accept-layer" } else { "back-layer" });
        if id == captures::ASK {
            // before the layer closes, which would take it for a no
            self.captures_answer(i == CONFIRM_YES);
        }
        if id == gallery::ASK {
            self.gallery_answer(i == CONFIRM_YES);
        }
        self.close_layer();
        match id.as_str() {
            "avatar" => {
                if let Some(v) = self.avatar.get() {
                    v.answer(i == CONFIRM_YES);
                }
            }
            "avatar-forget" => {
                let id = std::mem::take(&mut *self.forgetting.borrow_mut());
                if let (true, Some(v)) = (i == CONFIRM_YES, self.avatar.get()) {
                    v.with(|b, now| b.forget(&id, now));
                }
            }
            "preset-delete" => self.org_delete_answered(i == CONFIRM_YES),
            "rules-ask" => self.org_rules_answered(i == CONFIRM_YES),
            "shaders-driver" if i == CONFIRM_YES => self.shaders_driver_answered(),
            "shaders-clear" => self.shaders_clear_answered(i == CONFIRM_YES),
            "saves" if i == CONFIRM_YES => self.saves_restore(),
            saves_page::ASK if i == CONFIRM_YES => self.backups_restore(),
            saves_page::DELETE => self.backups_dropped(i),
            "modes-replace" | "modes-remove" if i == CONFIRM_YES => self.modes_yes(&id),
            "coll-delete" if i == CONFIRM_YES => self.coll_delete(),
            "presentmon-trash" if i == CONFIRM_YES => self.frames_trash(),
            "hide-welcome" if i == CONFIRM_YES => self.hide_welcome(),
            "power" if i == CONFIRM_YES => self.power_yes(),
            updates::ASK if i == CONFIRM_YES => self.updates_yes(),
            updates::ASK_BACK if i == CONFIRM_YES => self.updates_back_yes(),
            parts::ASK_REMOVE | parts::ASK_RESET | parts::ASK_ROOT | parts::ASK_STEAM => {
                self.parts_answered(&id, i == CONFIRM_YES)
            }
            brave_swap::ASK => self.brave_answered(i),
            lutris_page::ASK_SYNC | lutris_page::ASK_GONE | lutris_page::ASK_IMPORT => {
                self.lutris_answered(&id, i)
            }
            "nexus-game" => self.nexus_game_answered(i),
            modman::ASK if i == CONFIRM_YES => self.modman_remove_yes(),
            "ext-consent" | "ext-remove" | "ext-command" => {
                self.ext_answered(&id, i == CONFIRM_YES)
            }
            "steam-eula" | "steam-shaders" | steam::START => self.steam_answered(i),
            "layout-reset" if i == CONFIRM_YES => self.layout_reset_yes(),
            "layout-delete" if i == CONFIRM_YES => self.layout_delete_yes(),
            "profile-delete" if i == CONFIRM_YES => self.layout_profile_delete_yes(),
            "profile-reset" if i == CONFIRM_YES => self.layout_profile_reset_yes(),
            "stop" if i == CONFIRM_YES => {
                let key = self.stopping.borrow().clone();
                self.close_layers();
                self.stop_game(&key);
            }
            _ => {}
        }
    }

    // ---- prompts and notices
    pub fn poll(&self) {
        // E3-5b.2b: the typed layer's own copy (a send held in `pending` is not on the instance yet);
        // `zone` is the theme's and is always asked of the instance
        let word = |p: &str| {
            self.spike
                .held_nav_word(p)
                .unwrap_or_else(|| text(&self.get("Nav", p)))
        };
        let (route, page, layer, zone) = (
            word("route"),
            word("page"),
            word("layer"),
            text(&self.get("Nav", "zone")),
        );
        // the layout pages save at once and read-only ones change nothing: their prompts differ
        let lay = self.on_layout() && layer == "none";
        let ro = lay && self.layout_read_only();
        // the controller test keeps B (a button to try there): only a hold of it leaves (`tester_hold`)
        let test =
            (layer == "none" || layer.is_empty()) && self.pads_page_now() == Some("pad-test");
        let pad = self.pad.get();
        // the guide's Controller order page: its prompts are the keys of the row under the cursor
        let order = if layer == "main-menu" {
            self.friends_prompts(true).or_else(|| self.order_prompts())
        } else {
            None
        };
        let message = self.writes_message();
        let order_key = order.as_ref().map_or(String::new(), |v| format!("{v:?}"));
        // a game's page of the Shaders page: what A, X and Y do there changes with the game, its tab and its queue state
        // the Mods menu is alike: its words change with the tab and the row in front
        let shaders = match page.as_str() {
            _ if layer != "none" && !layer.is_empty() => None,
            "shaders" => self.shaders_prompts(),
            "downloads" => self.downloads_prompts(),
            "nexus" => self.mods_prompts(zone == "tabs"),
            "gallery" => self.gallery_prompts(zone == "tabs"),
            "saves" => self.backups_prompts(),
            // (the list at the left of the page has the words of tabs)
            friends::PAGE if zone != "tabs" => self.friends_prompts(false),
            update_page::PAGE => Some(self.update_page_prompts()),
            _ => None,
        };
        let shaders_key = shaders.as_ref().map_or(String::new(), |v| format!("{v:?}"));
        let key = format!(
            "{route}/{page}/{layer}/{zone}/{lay}{ro}{test}{pad}{message}{order_key}{shaders_key}"
        );
        if *self.last_hints.borrow() == key {
            return;
        }
        *self.last_hints.borrow_mut() = key;
        // 1.49: a place on the page may have music of its own; under a layer the page's place counts
        if layer == "none" || layer.is_empty() {
            let under = if page.is_empty() { &zone } else { &page };
            self.music_at(&format!("{route}/{under}"));
        }
        let table = self.table("hints");
        let names = if layer != "none" && !layer.is_empty() {
            vec![format!("{layer}/{zone}"), zone.clone(), layer.clone()]
        } else if !page.is_empty() {
            vec![format!("{route}/{page}/{zone}")]
        } else {
            vec![format!("{route}/{zone}"), zone.clone(), route.clone()]
        };
        let mine = names
            .iter()
            .find_map(|k| table.get(k))
            .and_then(|v| v.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|t| {
                        Some((
                            t.get("key")?.as_str()?.to_string(),
                            t.get("label")?.as_str()?.to_string(),
                        ))
                    })
                    .collect::<Vec<_>>()
            });
        // (the Settings pages keep their `x` for the same reason: the shared layout is read only in a game)
        let mine = if order.is_some() {
            order
        } else if shaders.is_some() {
            shaders
        } else if lay && layout_zone_filtered(&zone) {
            mine.map(|v| layout_hints(v, ro, zone == "props-rows"))
        } else if test {
            // a key of the keyboard still leaves at once: it is not what is tried
            let label = if pad { "Hold to go back" } else { "Back" };
            Some(vec![("b".to_string(), label.to_string())])
        } else if message {
            // the key that is done with it sends it
            let send = |(k, l): (String, String)| match k.as_str() {
                "start" => (k, lco_core::ui_words::tr("Send")),
                _ => (k, l),
            };
            mine.map(|v| v.into_iter().map(send).collect())
        } else {
            mine
        };
        let own = || -> Vec<(String, String)> {
            let l: &[(&str, &str)] = match (layer.as_str(), route.as_str()) {
                ("osk" | "text-entry", _) => &[
                    ("a", "Type"),
                    ("x", "Backspace"),
                    ("y", "Space"),
                    ("start", "Done"),
                    ("b", "Cancel"),
                ],
                ("dialog", _) => &[("a", "Select"), ("b", "Cancel")],
                ("none" | "", "home") if page.is_empty() => &[("a", "Select")],
                ("none" | "", "splash") => &[],
                ("none" | "", _) => &[("a", "Select"), ("b", "Back")],
                _ => &[("a", "Select"), ("b", "Close")],
            };
            l.iter()
                .map(|(a, t)| (a.to_string(), t.to_string()))
                .collect()
        };
        let family = text(&self.get("Input", "pad-family"));
        self.put(
            "Input",
            "hints",
            rows(
                mine.unwrap_or_else(own)
                    .iter()
                    .map(|(g, t)| {
                        self.made(
                            "hint",
                            &[
                                ("glyph", s(g)),
                                ("label", s(t)),
                                ("enabled", b(true)),
                                ("face", s(lco_core::ui_words::hint_face(&family, g))),
                            ],
                        )
                    })
                    .collect(),
            ),
        );
    }
    pub fn toast(self: &Rc<Live>, t: &str) {
        self.toast_as(t, "info");
    }
    /// A notice of a kind of its own: "music" shows the song's cover in its round sign.
    pub fn toast_as(self: &Rc<Live>, t: &str, kind: &str) {
        self.toast_with(t, kind, "");
    }

    /// A notice with a word on it that acts when pressed (`Toasts.activate`), e.g. "Undo".
    pub fn toast_with(self: &Rc<Live>, t: &str, kind: &str, action_label: &str) {
        // (a new song comes by itself, too, but is no news for the list)
        if kind == "music" && self.notices_quiet() {
            return;
        }
        let t = lco_core::notices::Told {
            text: t.into(),
            kind: kind.into(),
            ..Default::default()
        };
        self.toast_told(&t, action_label);
    }

    /// The notice of the console, with its head and its picture (1.49).
    fn toast_told(self: &Rc<Live>, t: &lco_core::notices::Told, action_label: &str) {
        if action_label.is_empty() {
            self.org_undo_clear();
        }
        self.toast_sound(&t.kind);
        let picture = self.notice_picture(t.picture.as_deref());
        let ms = self.ms("toast_ms", 5000);
        let until = Instant::now() + Duration::from_millis(ms);
        self.notices.until.set(Some(until));
        let serial = self.toast_serial.get().saturating_add(1);
        self.toast_serial.set(serial);
        self.put(
            "Toasts",
            "items",
            rows(vec![self.made(
                "toast",
                &[
                    ("id", s("toast:1")),
                    ("text", s(&t.text)),
                    ("kind", s(&t.kind)),
                    ("ms", n(ms as f64)),
                    ("progress", n(-1.0)),
                    ("shown", s(&lco_core::ui_words::toast_shown(&t.text, -1.0))),
                    ("serial", n(f64::from(serial))),
                    ("pinned", b(lco_core::ui_words::toast_pinned("toast:1"))),
                    ("action-label", s(action_label)),
                    ("head", s(&t.head)),
                    ("has-picture", b(picture.is_some())),
                    ("picture", Value::Image(picture.unwrap_or_else(clear))),
                    (
                        "battery-bars",
                        n(t.charge.map_or(-1.0, |c| f64::from(c.bars))),
                    ),
                    ("charging", b(t.charge.is_some_and(|c| c.charging))),
                ],
            )]),
        );
        let me = Rc::downgrade(self);
        let timer = Timer::default();
        timer.start(
            TimerMode::SingleShot,
            Duration::from_millis(ms),
            move || {
                if let Some(h) = me.upgrade() {
                    h.org_undo_clear();
                    h.put("Toasts", "items", rows(vec![]));
                }
            },
        );
        *self.toast_timer.borrow_mut() = Some(timer);
    }

    /// The prompts have their `face` letters again: the pad family changed under the line.
    fn hint_faces(&self, family: &str) {
        let Value::Model(m) = self.get("Input", "hints") else {
            return;
        };
        let now: Vec<Value> = (0..m.row_count())
            .filter_map(|i| m.row_data(i))
            .map(|h| {
                let g = text(&field(&h, "glyph"));
                with(
                    &h,
                    &[("face", s(lco_core::ui_words::hint_face(family, &g)))],
                )
            })
            .collect();
        if now
            .iter()
            .zip((0..m.row_count()).filter_map(|i| m.row_data(i)))
            .any(|(a, b)| field(a, "face") != field(&b, "face"))
        {
            self.put("Input", "hints", rows(now));
        }
    }
    /// `Input.pad-family` and `Input.glyph-set` of the pad that came last: the same function the
    /// overlay process fills them with (`lco_core::pad_combo::glyph_set`).
    ///
    /// The family is that of the pad that came last (`lco_desktop::inputplumber::prompt_family`:
    /// universal glyphs, the Nintendo layout, Sony or not), else of the first pad with a choice of its
    /// own, else the old two-valued one of `playstation`.
    fn put_pad_family(&self, playstation: bool) {
        self.pads_ps(playstation);
        let fallback = lco_core::pad_combo::glyph_set(playstation);
        let family = self.pads.family(fallback);
        self.put("Input", "pad-family", s(&family));
        self.hint_faces(&family);
        self.put(
            "Input",
            "glyph-set",
            s(lco_core::pad_combo::glyph_set_for(&family)),
        );
    }
}

/// the longest text an entry takes
fn most(owner: &str) -> usize {
    match owner {
        "form:saves-folder" => 240,
        // a line beside a backup
        saves_page::NOTE => 60,
        o if o.starts_with(friends::CHAT) => lco_core::friends::MOST,
        // a Nexus Mods API key (a long base64 text)
        "form:nexus-key" => 400,
        "form:pad-name" | "form:lay-name" | "form:profile-name" => 24,
        o if o.starts_with(modes::MENU) => lco_media::modes::NAME_MOST,
        // a slice label: layout.rs keeps 16
        "form:lay-label" => 16,
        o if o.starts_with("form:ludu-") => 400,
        // the value of an extension's setting: a command line, a path, a key
        o if o.starts_with("form:x:") => 2000,
        // a command line or a value of Lutris' launch options
        o if ["form:lo:", "form:val:", "form:env-add"]
            .iter()
            .any(|p| o.starts_with(p)) =>
        {
            2000
        }
        _ => 60,
    }
}
/// The collection of the favourites. Lutris keeps this name to itself, so no category of the user has it.
const FAVOURITES: &str = "favorite";
/// What a press sounds like: a notice that comes with it is not heard as well.
const ANSWERS: [&str; 9] = [
    "accept",
    "accept-layer",
    "back",
    "back-layer",
    "close",
    "error",
    "favourite",
    "launch",
    CAPTURE,
];
/// So soon after it a notice belongs to a press.
const WITH_A_PRESS: Duration = Duration::from_millis(600);
/// One press is one sound: a list that closes because something was chosen in it, and the page or the panel that comes with the
/// choice ([`SAID`]), are not heard on top of it ([`CHOSEN`]).
const CHOSEN: [&str; 6] = [
    "accept",
    "accept-layer",
    "error",
    "favourite",
    "launch",
    "open",
];
/// 1.57: how the id of a sound `[[slot]]` begins that is the voice of one thing (a round button that sounds like what it opens). It is
/// the whole sound of its press: the console's own `accept`, `open` or `page-in` that follows it is not heard on top of it.
const VOICE: &str = "voice-";
/// What a theme says for a press that opens a panel or a page of its own, or leads back to one ([`Live::theme_said`]).
const SAID: [&str; 5] = ["back", "back-layer", "close", "open", "page-in"];
/// The sounds of one press come in one go; two presses are never so close.
const ONE_PRESS: Duration = Duration::from_millis(30);
/// games under the search field while one types
const SEARCH_PICKS: usize = 4;
/// What goes under "More options" on a game's menu, in this order.
const MORE: [&str; 7] = [
    "game.steamgrid",
    "game.saves",
    "game.modes",
    "game.controllers",
    "game.start-with",
    "game.properties",
    "game.hide",
];

/// The settings: id, name, and the list it stands in. A page that other pages stand in holds them: A on it opens its list, B
/// comes back. The editor's avatar is in none, and the save backups are not in the list of the settings either: they have a page among the
/// tools, and their settings open from there, on a page of their own.
const FORMS: [(&str, &str, &str); 64] = [
    ("profile", "Profile", ""),
    ("customization", "Customization", ""),
    // (only for a theme that has something for it: `Live::access_there`)
    (access::PAGE, access::SECTION, ""),
    ("sound", "Sound", ""),
    ("saves", "Save backups", "tools"),
    (lutris_page::PAGE, "Lutris", ""),
    (hidden_page::PAGE, "Hidden games", ""),
    ("controllers", "Controllers", ""),
    ("overlay", "Overlay options", ""),
    (friends::FORM, "Steam friends", ""),
    ("captures", "Captures", ""),
    ("downloads", "Downloads", ""),
    ("nexus", "Nexus Mods", ""),
    ("updates", "Updates", ""),
    ("about", "About NXE", ""),
    ("dashboard", "Dashboard", "customization"),
    ("game-page", "Game page", "customization"),
    ("attract", "Attract mode", "customization"),
    ("motion", "Movement", "customization"),
    ("intro", "Startup intro", "customization"),
    // (only where there is another one: `Live::theme_page_there`)
    (theme_page::PAGE, "Theme", "customization"),
    ("sound-console", "Console sounds", "sound"),
    ("sound-music", "Background music", "sound"),
    ("sound-themes", "Game themes", "sound"),
    ("sound-spotify", "Spotify", "sound"),
    ("saves-home", "Backups", "saves"),
    ("saves-backup", "Where and how many", "saves"),
    ("saves-sources", "Where games are found", "saves"),
    ("saves-games", "Left out of backups", "saves"),
    ("saves-redirect", "Redirects", "saves"),
    ("saves-custom", "Games Ludusavi does not know", "saves"),
    ("saves-cloud", "Cloud", "saves"),
    ("controller-layouts", "Controller layouts", "controllers"),
    ("controllers-layout", "Layout", "controllers"),
    ("controllers-buttons", "Buttons", "controllers"),
    ("controllers-dpad", "D-pad", "controllers"),
    ("controllers-triggers", "Triggers", "controllers"),
    ("controllers-sticks", "Joysticks", "controllers"),
    ("controllers-gyro", "Gyro", "controllers"),
    ("controllers-menus", "Virtual menus", "controllers"),
    // the pages of "Controller settings": they open from a button, one on top of the other (pads.rs)
    ("pads", "Controller settings", "controllers"),
    ("pads-adv", "Advanced settings", "pads"),
    ("pad-detail", "Controller", "pads"),
    ("pads-chords", "Guide button chords", "pads-adv"),
    ("pad-test", "Test device inputs", "pad-detail"),
    ("pad-calib", "Calibration", "pad-detail"),
    ("pad-zones", "Advanced settings", "pad-calib"),
    // Foyer itself, and the parts of it that are updated on their own (parts.rs)
    ("updates-foyer", "Foyer", "updates"),
    ("part-recorder", "Recorder", "updates"),
    ("part-downloads", "Downloader", "updates"),
    ("part-lutris", "Lutris", "updates"),
    ("part-lutris-base", "Lutris base", "updates"),
    ("part-pictures", "Game pictures", "updates"),
    ("part-controllers", "Controllers", "updates"),
    ("part-steaminput", "Steam Input fix", "updates"),
    ("part-mpv", "mpv", "updates"),
    ("part-yt-dlp", "yt-dlp", "updates"),
    ("part-browser", "Web browser", "updates"),
    ("part-details", "Game details", "updates"),
    (parts::FIRST_THEME, "NXE", "updates"),
    ("part-lumen", "Lumen", "updates"),
    ("part-iris", "Iris", "updates"),
    // (they open from a row of the page "Lutris")
    ("launch", "Global launch options", "options"),
    ("avatar", "Avatar", "avatar"),
];
fn form_at(id: &str) -> Option<usize> {
    FORMS.iter().position(|f| f.0 == id)
}
/// Do other pages stand in it?
fn holds(id: &str) -> bool {
    FORMS.iter().any(|f| f.2 == id && f.0 != id)
}

fn open(p: &Path) {
    let _ = std::process::Command::new("xdg-open")
        .arg(p)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

/// The answers of a confirm dialog (`Live::ask`): the first button is the dangerous yes, the last is
/// Cancel, the default and the answer of B. Same order as `lco_core::guide::quit_confirm`.
const CONFIRM_YES: i64 = 0;
const CONFIRM_CANCEL: i64 = 1;

/// One row of the user tab as the guide shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct MainRow {
    id: String,
    label: String,
    icon: String,
    enabled: bool,
    hint: String,
}

/// The rows of `Actions.main`: the session rows of this context first (main-menu.slint keeps the
/// order of Actions.main), then the app's own. The console is never the overlay here, so the
/// context is "console" or "console with a game". Only the guide reads this list, and it sorts it
/// into its tabs by id (Player: Home, Quick launch, Profile, Controllers; System: Settings, then the power rows). The
/// Game library, avatars and themes pages are not rows of the guide; their actions (`nav.library`, `nav.figures`,
/// `nav.themes`) still work, and so do the ids of the three rows the Controllers tab had (Theme API 1.27 replaced them by the
/// one `nav.controllers` row). That row is always enabled here: its page says what InputPlumber is doing.
fn main_row_specs(facts: &lco_core::guide::GuideFacts) -> Vec<MainRow> {
    use lco_core::guide::{GuideContext, guide_rows};
    let ctx = GuideContext::of(facts.running.is_some(), false);
    let mut l: Vec<MainRow> = guide_rows(ctx, facts)
        .session
        .into_iter()
        .map(|r| MainRow {
            id: r.id,
            label: r.label,
            icon: r.icon,
            enabled: r.enabled,
            hint: r.hint.unwrap_or_default(),
        })
        .collect();
    for (id, label, icon) in [
        ("nav.home", "Home", "home"),
        ("nav.profile", "Profile", "user"),
        (lco_core::guide::CONTROLLERS, "Controllers", "pad"),
        ("nav.settings", "Settings", "settings"),
        ("nav.power", "Power", "power"),
    ] {
        l.push(MainRow {
            id: id.into(),
            label: label.into(),
            icon: icon.into(),
            enabled: true,
            hint: String::new(),
        });
        // 1.60: the friends and what they wrote, right after Home
        if let Some(f) = facts.friends.filter(|_| id == "nav.home") {
            l.extend(f.rows().into_iter().map(|(id, label, icon, hint)| MainRow {
                id: id.into(),
                label,
                icon: icon.into(),
                enabled: true,
                hint,
            }));
        }
    }
    l
}

/// What "Quit game" would stop: (key, name) of the newest game, only if we may stop it.
fn quit_target(facts: &lco_core::guide::GuideFacts) -> Option<(String, String)> {
    facts
        .running
        .as_ref()
        .filter(|g| g.can_stop)
        .map(|g| (g.id.clone(), g.name.clone()))
}

/// The running group a stop key names: its library id (decimal) or its uuid.
/// The key a running group has in the console: a game's Lutris id, an app's "app:<id>"; none for a game Lutris does not know.
fn running_key(r: &RunningGame) -> Option<String> {
    r.game_id
        .map(|i| i.to_string())
        .or_else(|| r.is_app().then(|| r.uuid.clone()))
}

/// Starts an app of the Apps channel in its own browser profile; its end comes back as `app_ended`.
/// The program Brave starts as the browser helper's host: this one, by the path it was started
/// from (after an install that path names the new build, which is the one to start).
fn host_exe() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let s = exe.to_str()?;
    Some(PathBuf::from(s.strip_suffix(" (deleted)").unwrap_or(s)))
}

fn start_app(a: &lco_core::apps::App, key: &str, at: Option<&str>) -> Result<(), String> {
    use lco_core::apps;
    let browser = apps::browser().ok_or_else(|| apps::MISSING_TEXT.to_string())?;
    // (all of this start is one version of its files, whatever is installed meanwhile)
    let set = lco_web::Set::current();
    let dir =
        apps::apps_dir().ok_or_else(|| "There is no folder for the apps' data.".to_string())?;
    let profile = apps::profile_dir(&dir, a.id);
    apps::seed_profile(&set, &profile, apps::downloads_dir().as_deref())
        .map_err(|e| e.to_string())?;
    // the web browser gets the helper: its extension, the host's manifest (Brave starts this
    // program to carry its messages) and the console's socket
    let ext = if a.helper {
        let ext = lco_core::browser::ext_dir(&dir);
        lco_core::browser::write_extension(&set, &ext).map_err(|e| e.to_string())?;
        match (lco_core::browser::host_manifest_dir(), host_exe()) {
            (Some(d), Some(exe)) => {
                if let Err(e) = lco_core::browser::write_host_manifest(&d, &exe) {
                    tracing::warn!("browser helper: no host manifest in {}: {e}", d.display());
                }
            }
            _ => tracing::warn!("browser helper: no place for the host manifest"),
        }
        lco_core::browser::remove_old_host_manifest();
        web::ensure();
        web::expect(&set);
        Some(ext)
    } else {
        None
    };
    let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
    let k = key.to_string();
    let argv = apps::argv_at(&set, a, &profile, ext.as_deref(), wayland, at);
    lco_core::launch::launch_app(&browser, &argv, move |code| {
        post(move |h| h.app_ended(&k, code))
    })
    .map(|_| ())
    .map_err(|e| e.to_string())
}

fn find_running<'a>(l: &'a [RunningGame], key: &str) -> Option<&'a RunningGame> {
    l.iter()
        .find(|r| r.game_id.map(|i| i.to_string()).as_deref() == Some(key) || r.uuid == key)
}

/// The prompts of a game's layout page: nothing is saved by hand, and a read-only one has no reset. LB and RB
/// turn its pages while the rows are in front (not on the list of pages).
/// The zones whose legend loses `x` (and `start`) when the layout shown is read only.
fn layout_zone_filtered(zone: &str) -> bool {
    matches!(
        zone,
        "props-pages" | "props-rows" | "layout-side" | "layout-rows"
    )
}

fn layout_hints(v: Vec<(String, String)>, read_only: bool, rows: bool) -> Vec<(String, String)> {
    let mut v: Vec<_> = v
        .into_iter()
        .filter(|(k, _)| k != "start" && !(read_only && k == "x"))
        .collect();
    if rows {
        let at = v
            .iter()
            .position(|(k, _)| k == "b")
            .map_or(v.len(), |i| i + 1);
        v.insert(at, ("lb+rb".into(), "Page".into()));
    }
    v
}

#[cfg(test)]
mod layout_hint_tests {
    use super::{layout_hints, layout_zone_filtered};

    fn h(l: &[(&str, &str)]) -> Vec<(String, String)> {
        l.iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect()
    }

    #[test]
    fn a_layout_page_has_no_save_and_a_read_only_one_no_reset() {
        let all = h(&[
            ("a", "Select"),
            ("b", "Back"),
            ("x", "Reset"),
            ("start", "Save"),
        ]);
        assert_eq!(
            layout_hints(all.clone(), false, false),
            h(&[("a", "Select"), ("b", "Back"), ("x", "Reset")])
        );
        assert_eq!(
            layout_hints(all.clone(), true, false),
            h(&[("a", "Select"), ("b", "Back")])
        );
        // the rows turn their pages with LB and RB
        assert_eq!(
            layout_hints(all, false, true),
            h(&[
                ("a", "Select"),
                ("b", "Back"),
                ("lb+rb", "Page"),
                ("x", "Reset")
            ])
        );
    }

    #[test]
    fn the_layout_zones_lose_x_when_read_only_and_keep_the_toml_entries() {
        let rows = h(&[
            ("a", "Change"),
            ("x", "Options"),
            ("b", "Back"),
            ("lb+rb", "Category"),
        ]);
        assert_eq!(
            layout_hints(rows.clone(), true, false),
            h(&[("a", "Change"), ("b", "Back"), ("lb+rb", "Category")])
        );
        assert_eq!(layout_hints(rows.clone(), false, false), rows);
        // the theme's table has the four zones on both routes, with these keys and labels
        let toml: toml::Table = include_str!("../../../nxe/nxe/theme.toml").parse().unwrap();
        let want: [(&str, &[(&str, &str)]); 6] = [
            (
                "layout-side",
                &[("a", "Select"), ("b", "Back"), ("lb+rb", "Category")],
            ),
            (
                "layout-rows",
                &[
                    ("a", "Change"),
                    ("x", "Options"),
                    ("b", "Back"),
                    ("lb+rb", "Category"),
                ],
            ),
            (
                "layout-pick",
                &[
                    ("a", "Select"),
                    ("y", "Together"),
                    ("lb+rb", "Tab"),
                    ("b", "Cancel"),
                ],
            ),
            ("layout-pick-keys", &[("a", "Select"), ("b", "Cancel")]),
            ("layout-list", &[("a", "Select"), ("b", "Cancel")]),
            ("layout-gear", &[("a", "Select"), ("b", "Close")]),
        ];
        for route in ["settings", "properties"] {
            for (zone, keys) in want {
                let k = format!("{route}/{zone}");
                let a = toml["hints"][&k]
                    .as_array()
                    .unwrap_or_else(|| panic!("{k}"));
                let got: Vec<(String, String)> = a
                    .iter()
                    .map(|t| {
                        (
                            t["key"].as_str().unwrap().to_string(),
                            t["label"].as_str().unwrap().to_string(),
                        )
                    })
                    .collect();
                assert_eq!(got, h(keys), "{k}");
                // read only: the sidebar and the rows lose x, the lists keep theirs
                let shown = if layout_zone_filtered(zone) {
                    layout_hints(got.clone(), true, false)
                } else {
                    got.clone()
                };
                assert!(!shown.iter().any(|(k, _)| k == "x"), "{k}");
                assert_eq!(
                    layout_zone_filtered(zone),
                    zone.ends_with("side") || zone.ends_with("rows")
                );
            }
        }
    }
}

#[cfg(test)]
mod guide_row_tests {
    use super::*;
    use lco_core::guide::{self, GuideFacts, RunningFacts};

    fn ids(l: &[MainRow]) -> Vec<&str> {
        l.iter().map(|r| r.id.as_str()).collect()
    }
    fn facts(can_stop: bool, count: usize) -> GuideFacts {
        GuideFacts {
            running: Some(RunningFacts {
                uuid: Default::default(),
                id: "7".into(),
                name: "Halo".into(),
                can_stop,
            }),
            running_count: count,
            ..Default::default()
        }
    }
    fn rg(id: Option<i64>, uuid: &str) -> RunningGame {
        RunningGame {
            uuid: uuid.into(),
            game_id: id,
            name: "G".into(),
            wrapper_pid: 1,
            pids: vec![1],
            starts: Default::default(),
            can_stop: true,
            ..Default::default()
        }
    }
    const REST: [&str; 5] = [
        "nav.home",
        "nav.profile",
        "nav.controllers",
        "nav.settings",
        "nav.power",
    ];

    #[test]
    fn console_without_a_game_has_only_the_app_rows() {
        let l = main_row_specs(&GuideFacts::default());
        assert_eq!(ids(&l), REST);
        assert!(l.iter().all(|r| r.enabled && r.hint.is_empty()));
    }

    #[test]
    fn console_with_a_game_gets_return_and_quit_first() {
        let l = main_row_specs(&facts(true, 1));
        assert_eq!(&ids(&l)[..3], [guide::RESUME, guide::QUIT_GAME, "nav.home"]);
        assert_eq!(ids(&l)[2..], REST);
        assert!(l[..2].iter().all(|r| r.enabled && r.hint.is_empty()));
        assert_eq!(
            (l[0].icon.as_str(), l[1].icon.as_str()),
            ("play-last", "stop")
        );
    }

    #[test]
    fn a_steam_game_can_be_quit_like_any_other() {
        let l = main_row_specs(&facts(true, 1));
        assert!(l[0].enabled && l[1].enabled);
        assert!(l[1].hint.is_empty());
        assert_eq!(l[1].icon, "stop");
    }

    #[test]
    fn several_games_name_the_newest_on_both_rows() {
        let l = main_row_specs(&facts(true, 2));
        assert_eq!((l[0].hint.as_str(), l[1].hint.as_str()), ("Halo", "Halo"));
    }

    #[test]
    fn the_friends_and_their_messages_follow_home() {
        let of = |online, waiting| GuideFacts {
            friends: Some(guide::FriendsBrief {
                online,
                waiting,
                alone: false,
            }),
            ..Default::default()
        };
        let l = main_row_specs(&of(Some(2), 1));
        assert_eq!(ids(&l)[..3], ["nav.home", guide::FRIENDS, guide::MESSAGES]);
        assert_eq!(ids(&l)[3..], REST[1..]);
        assert_eq!(
            (l[1].hint.as_str(), l[2].hint.as_str()),
            ("2 online", "1 new")
        );
        // nobody is there, or it is not known: no number
        let l = main_row_specs(&of(None, 0));
        assert!(l.iter().all(|r| r.hint.is_empty()));
        // a guide without the row of the messages
        let mut f = of(Some(2), 1);
        f.friends.as_mut().unwrap().alone = true;
        let l = main_row_specs(&f);
        assert_eq!(ids(&l)[..2], ["nav.home", guide::FRIENDS]);
        assert_eq!(ids(&l)[2..], REST[1..]);
        assert_eq!(l[1].hint, "1 new");
    }

    #[test]
    fn rows_come_and_go_with_the_game() {
        let before = main_row_specs(&GuideFacts::default());
        let during = main_row_specs(&facts(true, 1));
        assert_eq!(during.len(), before.len() + 2);
        let (b, d): (Vec<_>, Vec<_>) = (
            before.iter().map(|r| r.id.clone()).collect(),
            during.iter().map(|r| r.id.clone()).collect(),
        );
        // a cursor on Profile follows it down, and back up
        assert_eq!(guide::cursor_after(&b, &d, 1), 3);
        assert_eq!(guide::cursor_after(&d, &b, 3), 1);
    }

    #[test]
    fn quit_game_asks_for_the_newest_game_and_never_for_a_steam_one() {
        assert_eq!(
            quit_target(&facts(true, 1)),
            Some(("7".into(), "Halo".into()))
        );
        assert_eq!(quit_target(&facts(false, 1)), None);
        assert_eq!(quit_target(&GuideFacts::default()), None);
    }

    #[test]
    fn the_confirm_is_stop_then_cancel_at_the_named_indexes() {
        let (title, _, b) = guide::quit_confirm();
        assert_eq!(title, "Stop the game?");
        assert_eq!(b[CONFIRM_YES as usize], "Stop");
        assert_eq!(b[CONFIRM_CANCEL as usize], "Cancel");
        assert_eq!(b.len() as i64, CONFIRM_CANCEL + 1);
        // an app's question has its first choice at the same index
        let (title, _, b) = guide::stop_confirm(guide::SUBJECT_APP);
        assert_eq!(title, "Close the app?");
        assert_eq!(b[CONFIRM_YES as usize], "Close");
        assert_eq!(b[CONFIRM_CANCEL as usize], "Cancel");
    }

    #[test]
    fn the_stop_key_finds_a_game_by_id_or_uuid() {
        let l = [rg(Some(3), "u-3"), rg(None, "u-x"), rg(Some(7), "u-7")];
        assert_eq!(find_running(&l, "7").map(|r| r.uuid.as_str()), Some("u-7"));
        assert_eq!(
            find_running(&l, "u-x").map(|r| r.uuid.as_str()),
            Some("u-x")
        );
        assert!(find_running(&l, "9").is_none());
    }
}

#[cfg(test)]
mod hidden_played_tests;
#[cfg(test)]
mod own_theme_tests;

#[cfg(test)]
mod switch_tests {
    use super::{SwitchChoice::*, switch_choice};

    #[test]
    fn picking_nxe_from_an_api_theme_switches_and_the_running_theme_only_accepts() {
        let ids = ["mine", "another"];
        // NXE runs: NXE is the same, another theme switches
        assert_eq!(switch_choice(None, &ids, "nxe", false), Same);
        assert_eq!(switch_choice(None, &ids, "mine", false), To);
        // an API theme runs: NXE is a switch, the running theme is the same, the other one switches
        assert_eq!(switch_choice(Some("mine"), &ids, "nxe", false), To);
        assert_eq!(switch_choice(Some("mine"), &ids, "mine", false), Same);
        assert_eq!(switch_choice(Some("mine"), &ids, "another", false), To);
        // gone, and a game in the way (also for NXE)
        assert_eq!(switch_choice(Some("mine"), &ids, "deleted", false), Gone);
        assert_eq!(switch_choice(Some("mine"), &ids, "nxe", true), Busy);
        assert_eq!(switch_choice(None, &ids, "mine", true), Busy);
        // the same press twice gives the same answer both times
        assert_eq!(switch_choice(None, &ids, "mine", false), To);
    }
}
