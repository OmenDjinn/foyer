//! The music of the console: an ambient piece, and the music of the game in front. SPDX-License-Identifier: GPL-3.0-only
use super::access::number;
use super::*;
use crate::facts::{Said as Told, StandIn, tune};
use lco_audio::chain::{MusicChain, Source, songs_in};
use lco_audio::engine::MusicReq;

/// who runs along the row does not hear the beginning of everything
const REST: Duration = Duration::from_millis(700);
/// only for a game one stays at is something fetched
const STAY: Duration = Duration::from_millis(1800);
/// a place on a page that has music of its own is heard once the cursor stays there: who only comes by does not start it
const SETTLE: Duration = Duration::from_millis(1200);
/// and on a page that has just come once it has found its place
const ARRIVE: Duration = Duration::from_millis(250);
/// NXE's one piece; another theme names its own in `[audio.music]`
const AMBIENT: &str = "assets/music/home.ogg";
/// the music of all games is looked for once the console has settled
const WARM: Duration = Duration::from_secs(20);
/// how long what the theme's folders were found to hold is taken for true while the same is asked (a test changes them at once)
const LOOKED: Duration = Duration::from_secs(if cfg!(test) { 0 } else { 10 });

/// What the music of the page in front depends on.
#[derive(PartialEq)]
struct Ask {
    chain: MusicChain,
    place: Option<String>,
    route: String,
    key: String,
    one_each: bool,
}

impl Ask {
    /// The file or folder to be heard: this reads the folders.
    fn look(&self) -> Option<PathBuf> {
        let Ask {
            chain,
            place,
            route,
            key,
            one_each,
        } = self;
        if let Some(place) = place {
            match chain.own(place) {
                // each game has one of them for itself; where no game is in front the page's music goes on
                Some(Source::Folder(dir)) if *one_each => {
                    if !key.is_empty() {
                        return one_of(songs_in(&dir), key);
                    }
                }
                Some(Source::Folder(p) | Source::File(p)) => return Some(p),
                // silence there
                None if chain.entries.get(place).is_some_and(String::is_empty) => return None,
                None => {}
            }
        }
        match chain.resolve(route)? {
            // 1.49: on its page every game has one of them for itself, the same each time
            Source::Folder(dir) if *one_each && matches!(route.as_str(), "game" | "details") => {
                one_of(songs_in(&dir), key)
            }
            Source::Folder(p) | Source::File(p) => Some(p),
        }
    }
}

#[derive(Default)]
pub(super) struct Music {
    /// the game in front, and since when
    key: RefCell<String>,
    since: Cell<Option<Instant>>,
    /// what has been found of a game (`None`: there is nothing)
    found: RefCell<HashMap<String, Option<PathBuf>>>,
    /// the game whose music is asked for, and whether outside too
    asked: RefCell<(String, bool)>,
    /// what was sent last
    playing: RefCell<Option<(Option<PathBuf>, i64)>>,
    timer: Timer,
    /// 1.49: the place on the page the cursor is at (`route/zone`), and the one it stays at
    at: RefCell<String>,
    place: RefCell<String>,
    settle: Timer,
    /// something else plays on this computer, as Spotify
    other: Cell<bool>,
    /// a clip plays in the guide's Share tab
    held: Cell<bool>,
    /// what the theme's folders held when they were last looked at, and for what
    looked: RefCell<Option<(Instant, Ask, Option<PathBuf>)>>,
    /// something lies over the page, and the music has stepped back
    under: Cell<bool>,
    /// the music of how many games is being looked for in the background, and what stands in (`None`: of none)
    all: Cell<Option<(usize, StandIn)>>,
    born: Cell<Option<Instant>>,
}

/// The one of these songs that belongs to the game `key`; any one while there is no game.
fn one_of(mut songs: Vec<PathBuf>, key: &str) -> Option<PathBuf> {
    // (FNV-1a: the same in every version, unlike the hasher of the standard library)
    let h = key.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    let i = (!songs.is_empty()).then(|| h % songs.len() as u64)?;
    Some(songs.swap_remove(i as usize))
}

impl Live {
    fn music_flag(&self, k: &str, or: bool) -> bool {
        self.set
            .borrow()
            .get(k)
            .and_then(|v| v.as_bool())
            .unwrap_or(or)
    }
    pub(super) fn music_on(&self) -> bool {
        self.music_flag("music", true)
    }
    pub(super) fn tunes_on(&self) -> bool {
        self.music_flag("game-themes", true)
    }
    /// Off until somebody asks for it: it searches YouTube for every game of the library, by name and year.
    pub(super) fn tunes_online(&self) -> bool {
        self.music_flag("game-themes-online", false)
    }
    fn tunes_stand(&self) -> bool {
        self.music_flag("game-themes-trailer", true)
    }
    /// What plays for a game whose theme was not found: the sound of its trailer, when the user wants that. The stores
    /// are asked for a trailer only with Online details.
    fn stand_in(&self) -> StandIn {
        match (
            self.tunes_online() && self.tunes_stand(),
            self.page_online(),
        ) {
            (false, _) => StandIn::No,
            (true, false) => StandIn::Known,
            (true, true) => StandIn::Ask,
        }
    }
    /// Another choice of what plays for a game: all of it is looked at anew.
    pub(super) fn tunes_anew(&self) {
        let m = &self.music;
        m.found.borrow_mut().clear();
        *m.asked.borrow_mut() = Default::default();
        if m.all.take().is_some()
            && let Some(f) = self.page.facts.get()
        {
            f.tunes_all_stop();
        }
        self.music_rest(false);
        self.music_play();
    }
    pub(super) fn music_volume(&self) -> i64 {
        let v = self
            .set
            .borrow()
            .get("music-volume")
            .and_then(|v| v.as_integer());
        v.unwrap_or(50).clamp(0, 100)
    }
    /// Other music plays or has stopped: ours makes room for it.
    pub(super) fn music_other(&self, on: bool) {
        if self.music.other.replace(on) != on {
            self.music_play();
        }
    }
    /// A clip of the Share tab plays, or no longer: ours waits for it. The user's setting stays.
    pub(super) fn music_held(&self, on: bool) {
        if self.music.held.replace(on) != on {
            self.music_play();
        }
    }
    /// The console goes in so long a time: the music is gone by then.
    pub(super) fn music_goes(&self, over: Duration) {
        let now = self
            .music
            .playing
            .borrow()
            .as_ref()
            .and_then(|p| p.0.clone());
        if let Some(p) = now {
            let source = if p.is_dir() {
                Source::Folder(p)
            } else {
                Source::File(p)
            };
            self.audio.send(Cmd::Music(Some(MusicReq {
                fade_out: over,
                ..self.music_req(source)
            })));
        }
        self.music_held(true);
    }
    /// It stays after all.
    pub(super) fn music_goes_on(&self) {
        self.music_held(self.gallery.holds.get() || self.captures.holds.get());
    }
    /// The piece asked of the sound thread last (`None`: silence), for a test.
    #[cfg(test)]
    pub(super) fn music_asked(&self) -> Option<PathBuf> {
        self.music
            .playing
            .borrow()
            .as_ref()
            .and_then(|p| p.0.clone())
    }
    /// This game is in front now, for a test.
    #[cfg(test)]
    pub(super) fn music_of(&self, key: &str) {
        *self.music.key.borrow_mut() = key.into();
    }
    /// The music has stepped back, for a test.
    #[cfg(test)]
    pub(super) fn music_is_under(&self) -> bool {
        self.music.under.get()
    }
    /// 1.49: the cursor came to this place of the page in front (`route/zone`). The music named for it (`[audio.music]`) begins once
    /// the cursor stays, on another page almost at once; until then what is heard goes on.
    pub(super) fn music_at(&self, place: &str) {
        let m = &self.music;
        if self.theme_id.is_none() || *m.at.borrow() == place {
            return;
        }
        let was = m.at.replace(place.into());
        let same = was.split('/').next() == place.split('/').next();
        // (a page that has just come goes on finding its place)
        let came = m.settle.running() && m.settle.interval() == ARRIVE;
        let wait = if same && !came { SETTLE } else { ARRIVE };
        m.settle.start(TimerMode::SingleShot, wait, || {
            if let Some(h) = LIVE.with_borrow(std::rc::Weak::upgrade) {
                h.music_settle();
            }
        });
    }
    pub(super) fn music_settle(&self) {
        let m = &self.music;
        m.settle.stop();
        let at = m.at.borrow().clone();
        if m.place.replace(at.clone()) != at {
            self.music_play();
        }
    }
    /// The game whose music is heard here: the one in front of a row, or the one whose page is open.
    fn music_game(&self) -> String {
        let top = self.top();
        if matches!(top.route.as_str(), "game" | "details") {
            return top.params;
        }
        let Some((_, it, i)) = self.front_row() else {
            return String::new();
        };
        Live::hero_of(&it, i).map_or(String::new(), |id| {
            let l = self.rows.borrow();
            l.iter()
                .find(|r| r.id == id)
                .map_or(String::new(), |r| r.key.clone())
        })
    }
    /// Is another game in front?
    pub(super) fn music_look(&self) {
        let key = self.music_game();
        if *self.music.key.borrow() == key {
            return;
        }
        *self.music.key.borrow_mut() = key;
        self.music.since.set(Some(Instant::now()));
        self.music.timer.start(TimerMode::SingleShot, REST, || {
            if let Some(h) = LIVE.with_borrow(std::rc::Weak::upgrade) {
                h.music_rest(false);
                h.music_play();
            }
        });
    }
    /// The music of every game in the library is fetched ahead, while no game runs.
    fn music_all(&self) {
        let m = &self.music;
        let born = m.born.get().unwrap_or_else(Instant::now);
        m.born.set(Some(born));
        let Some(f) = self.page.facts.get().filter(|_| born.elapsed() >= WARM) else {
            return;
        };
        let free = self.running_keys().is_empty() && self.launching.borrow().is_none();
        if !(free && self.tunes_on() && self.tunes_online()) {
            if m.all.take().is_some() {
                f.tunes_all_stop();
            }
            return;
        }
        let rows = self.rows.borrow();
        let now = Some((rows.len(), self.stand_in()));
        if m.all.replace(now) == now {
            return;
        }
        let own = self.home.join("my-files/music/games");
        let mut l: Vec<_> = rows
            .iter()
            .filter(|r| tune::own(&own, &r.slug).is_none())
            .collect();
        // what is played comes first
        l.sort_by_key(|r| {
            (
                r.hidden,
                std::cmp::Reverse(r.last.unwrap_or(0)),
                r.sort_name.to_lowercase(),
            )
        });
        let games = l.into_iter().map(|r| (page::game_of(r), page::place(r)));
        f.tunes_all(games.collect(), true, self.stand_in());
    }
    /// once a second
    pub(super) fn music_tick(&self) {
        self.music_all();
        self.music_look();
        if self.music.timer.running() {
            return;
        }
        let stayed = self.music.since.get().is_some_and(|t| t.elapsed() >= STAY);
        if stayed && self.tunes_online() {
            self.music_rest(true);
        }
        self.music_play();
    }
    /// The music of the game in front is looked for, once.
    fn music_rest(&self, online: bool) {
        let key = self.music.key.borrow().clone();
        if key.is_empty() || !self.tunes_on() || !self.focused.get() {
            return;
        }
        let own = self.music_own(&key);
        if own.is_some() {
            self.music.found.borrow_mut().insert(key, own);
            return;
        }
        let known = self.music.found.borrow().get(&key).cloned();
        let here = matches!(&known, Some(Some(p)) if p.exists());
        if here || (known.is_some() && !online) {
            return;
        }
        if *self.music.asked.borrow() == (key.clone(), online) {
            return;
        }
        let rows = self.rows.borrow();
        if let Some(r) = rows.iter().find(|r| r.key == key)
            && let Some(f) = self.page.facts.get()
        {
            *self.music.asked.borrow_mut() = (key, online);
            f.tune(page::game_of(r), page::place(r), online, self.stand_in());
        }
    }
    fn music_own(&self, key: &str) -> Option<PathBuf> {
        let l = self.rows.borrow();
        let r = l.iter().find(|r| r.key == key)?;
        tune::own(&self.home.join("my-files/music/games"), &r.slug)
    }
    pub(super) fn music_told(&self, t: &Told) {
        if let Told::Tune { key, file } = t {
            self.music
                .found
                .borrow_mut()
                .insert(key.clone(), file.clone());
            self.music_play();
        }
    }
    /// The theme's own music for the page in front: a file or a folder. A theme of the Theme API says it in `[audio.music]`, by route or
    /// for every other route (`default`); at each of the two steps what the user put into `user-assets/<id>/music` goes first. A place
    /// on the page may have its own before them (1.49, `route/zone`).
    pub(super) fn music_of_theme(&self) -> Option<PathBuf> {
        if self.theme_id.is_none() {
            // NXE's: `my-files/music/home`
            let own = self.mine.join("music");
            let own = ["ogg", "mp3", "flac", "wav"].map(|e| own.join(format!("home.{e}")));
            let own = own.into_iter().find(|p| p.is_file());
            return Some(own.unwrap_or_else(|| self.look.join(AMBIENT)));
        }
        let audio = self.table("audio");
        let entries = audio.get("music").and_then(|v| v.as_table());
        let chain = MusicChain {
            user_dir: Some(self.mine.clone()),
            theme_dir: self.look.clone(),
            entries: entries
                .into_iter()
                .flatten()
                .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
                .collect(),
        };
        let ask = Ask {
            place: self.music_here(),
            route: self.top().route,
            key: self.music.key.borrow().clone(),
            one_each: audio.get("one_each").and_then(|v| v.as_bool()) == Some(true),
            chain,
        };
        let mut last = self.music.looked.borrow_mut();
        if let Some((at, was, found)) = &*last
            && *was == ask
            && at.elapsed() < LOOKED
        {
            return found.clone();
        }
        // on a thread of its own: the app's UI thread must not look for sound files (`ban_lookups_here`)
        let found = std::thread::scope(|s| s.spawn(|| ask.look()).join()).unwrap_or(None);
        *last = Some((Instant::now(), ask, found.clone()));
        found
    }
    /// The place on the page in front the cursor stays at.
    fn music_here(&self) -> Option<String> {
        let place = self.music.place.borrow();
        let (route, zone) = place.split_once('/')?;
        (route == self.top().route && !zone.is_empty()).then(|| place.clone())
    }
    /// 1.49: does the theme want silence on the page in front (`splash = ""` in `[audio.music]`)? A game's own tune is silent there too.
    fn music_silent(&self) -> bool {
        let audio = self.table("audio");
        let named = |at: &str| {
            let v = audio.get("music").and_then(|m| m.get(at));
            v.and_then(|v| v.as_str()).map(str::to_string)
        };
        let here = self.music_here().and_then(|p| named(&p));
        let here = here.or_else(|| named(&self.top().route));
        self.theme_id.is_some() && here.as_deref() == Some("")
    }
    /// 1.49: the music of a theme that says how far (`[audio] duck_to`) steps back while the guide, a question or the power menu lies
    /// over the page. NXE's goes on as it is.
    pub(super) fn music_duck(&self) {
        let over = |l: &str| matches!(l, "main-menu" | "dialog" | "power");
        let on = self.duck_to().is_some() && self.layers.borrow().iter().any(|l| over(&l.0));
        if self.music.under.replace(on) != on {
            self.audio.send(Cmd::Duck(on));
        }
    }
    fn duck_to(&self) -> Option<f32> {
        self.theme_id.as_ref()?;
        let to = number(self.table("audio").get("duck_to")?)?;
        Some(to.clamp(0.0, 1.0) as f32)
    }
    /// How a piece comes and goes: as NXE has it, or as the theme says in `[audio]`.
    pub(super) fn music_req(&self, source: Source) -> MusicReq {
        let req = MusicReq {
            keep: true,
            ..MusicReq::new(source)
        };
        if self.theme_id.is_none() {
            return MusicReq {
                fade_in: Duration::from_millis(1600),
                fade_out: Duration::from_millis(700),
                ..req
            };
        }
        let audio = self.table("audio");
        let ms = |k: &str, or: Duration| {
            let v = audio.get(k).and_then(|v| v.as_integer());
            v.map_or(or, |v| Duration::from_millis(v.clamp(0, 20_000) as u64))
        };
        MusicReq {
            fade_in: ms("fade_in_ms", req.fade_in),
            fade_out: ms("fade_out_ms", req.fade_out),
            duck_to: self.duck_to().unwrap_or(req.duck_to),
            crossfade: audio.get("crossfade").and_then(|v| v.as_bool()) == Some(true),
            ..req
        }
    }
    /// What should be heard now; only a change is sent.
    pub(super) fn music_play(&self) {
        let m = &self.music;
        let volume = self.music_volume();
        let mut want = None;
        if volume > 0 && !m.other.get() && !m.held.get() && !self.attract_black_now() {
            if self.tunes_on() && !self.attract_on() && !self.music_silent() {
                want = m.found.borrow().get(&*m.key.borrow()).cloned().flatten();
            }
            if want.is_none() && self.music_on() {
                want = match m.settle.running() {
                    // on the way to another place: what is heard stays until it is clear where to
                    true => m.playing.borrow().as_ref().and_then(|p| p.0.clone()),
                    false => self.music_of_theme(),
                };
            }
        }
        // the intro: its own sound, or none
        let intro = self.intro_on();
        if intro {
            want = self
                .intro_sound()
                .filter(|_| volume > 0 && !m.other.get() && !m.held.get());
        }
        let now = (want, volume);
        let was = m.playing.replace(Some(now.clone()));
        if was.as_ref() == Some(&now) {
            return;
        }
        if was.map(|w| w.1) != Some(volume) {
            let g = lco_audio::gain(volume as f32);
            self.audio.send(Cmd::MusicGain(g));
        }
        self.audio.send(Cmd::Music(now.0.map(|p| {
            let source = if p.is_dir() {
                Source::Folder(p)
            } else {
                Source::File(p)
            };
            if intro {
                // with the picture, from its beginning
                return MusicReq {
                    fade_in: Duration::ZERO,
                    fade_out: Duration::from_millis(300),
                    keep: false,
                    ..MusicReq::new(source)
                };
            }
            self.music_req(source)
        })));
    }
    /// When a new song of Spotify is said: "always", "free" (while no game runs) or "never".
    pub(super) fn song_notice(&self) -> String {
        let v = self
            .set
            .borrow()
            .get("song-notice")
            .and_then(|v| v.as_str())
            .map(str::to_string);
        v.filter(|v| SONG.iter().any(|x| x.0 == v))
            .unwrap_or_else(|| "always".into())
    }
    pub(super) fn sounds_on(&self) -> bool {
        self.set.borrow().get("sounds").and_then(|v| v.as_bool()) != Some(false)
    }
    /// 0: off, 1: only the user's own files, 2: online too.
    fn themes_mode(&self) -> usize {
        match (self.tunes_on(), self.tunes_online()) {
            (false, _) => 0,
            (true, false) => 1,
            (true, true) => 2,
        }
    }
    fn own_themes(&self) -> usize {
        let dir = self.home.join("my-files/music/games");
        std::fs::read_dir(dir).map_or(0, |d| d.flatten().count())
    }
    /// What a page of the sound is set to, in a few words.
    pub(super) fn sound_summary(&self, id: &str) -> String {
        let on = |b: bool| if b { "On" } else { "Off" };
        match id {
            "sound-console" => {
                format!("{}, volume {} %", on(self.sounds_on()), self.volume())
            }
            "sound-music" => format!("{}, volume {} %", on(self.music_on()), self.music_volume()),
            "sound-themes" => THEMES[self.themes_mode()].1.into(),
            "sound-spotify" if !self.spotify_there() => "Not installed".into(),
            "sound-spotify" => {
                let w = self.song_notice();
                let n = SONG.iter().find(|x| x.0 == w).map_or("", |x| x.1);
                format!("New song notice: {}", n.to_lowercase())
            }
            _ => String::new(),
        }
    }
    pub(super) fn pick(
        &self,
        id: &str,
        label: &str,
        l: &[(&str, &str, &str)],
        at: usize,
        help: &str,
    ) -> Value {
        self.row(
            id,
            "choice",
            label,
            &[
                ("choices", self.choices_d(l)),
                ("selected", n(at as f64)),
                ("text", s(l.get(at).map_or("", |x| x.1))),
                ("help", s(help)),
            ],
        )
    }
    pub(super) fn slider(&self, id: &str, label: &str, v: f64, help: &str) -> Value {
        self.row(
            id,
            "slider",
            label,
            &[
                ("num", n(v)),
                ("min", n(0.0)),
                ("max", n(100.0)),
                ("step", n(5.0)),
                ("unit", s(" %")),
                ("help", s(help)),
            ],
        )
    }
    pub(super) fn sound_page(&self, id: &str) -> Vec<Value> {
        let button =
            |id: &str, label: &str, help: &str| self.row(id, "button", label, &[("help", s(help))]);
        let info = |id: &str, label: &str, t: &str| self.row(id, "info", label, &[("text", s(t))]);
        let flag = |id: &str, label: &str, on: bool, help: &str| {
            self.row(id, "toggle", label, &[("flag", b(on)), ("help", s(help))])
        };
        match id {
            "sound-console" => vec![
                self.slider(
                    "volume",
                    "Volume",
                    self.volume(),
                    "Of the console's own sounds. Left and right change it.",
                ),
                button(
                    "sound-test",
                    "Play a sound",
                    "So that you hear how loud they are.",
                ),
                flag(
                    "sounds",
                    "Sounds",
                    self.sounds_on(),
                    "The sounds of steps, pages, menus and notices. Music and games are not touched.",
                ),
            ],
            "sound-music" => {
                let own = self.music_of_theme();
                let own = own.is_some_and(|p| p.starts_with(&self.mine));
                let what = match (self.theme_id.is_some(), own) {
                    (false, true) => "Your own: Your files, music, home.",
                    (false, false) => {
                        "The console's calm piece. Put a file named home.ogg, .mp3, .flac or .wav in Your files, music to hear your own."
                    }
                    (true, true) => "Your own: Your files, music.",
                    (true, false) => {
                        "The theme's own music. Put .ogg, .mp3, .flac or .wav files in Your files, music to hear your own."
                    }
                };
                vec![
                    info("music-what", "What plays", what),
                    self.slider(
                        "music-volume",
                        "Music volume",
                        self.music_volume() as f64,
                        "Of the background music and the games' themes. Left and right change it.",
                    ),
                    button(
                        "music-folder",
                        "Open your files",
                        "Where your own music goes.",
                    ),
                    flag(
                        "music",
                        "Background music",
                        self.music_on(),
                        "Music behind the dashboard. It stops while a game runs or other music plays.",
                    ),
                ]
            }
            "sound-themes" => {
                let k = self.own_themes();
                let t = format!(
                    "{k} of your own. A file named like the game's Lutris slug in Your files, music, games plays in place of one found online."
                );
                vec![
                    self.pick(
                        "game-themes-mode",
                        "Game themes",
                        &THEMES,
                        self.themes_mode(),
                        "The music of the game you stop at.",
                    ),
                    self.row(
                        "game-themes-trailer",
                        "toggle",
                        "Trailer sound as a stand-in",
                        &[
                            ("flag", b(self.tunes_stand())),
                            ("enabled", b(self.tunes_on() && self.tunes_online())),
                            (
                                "help",
                                s("While no theme of a game is found online, the sound of its trailer plays, voices and all. The real theme takes its place when it comes."),
                            ),
                        ],
                    ),
                    info("themes-own", "Your themes", &t),
                    button(
                        "themes-folder",
                        "Open your themes",
                        "Your files, music, games.",
                    ),
                ]
            }
            "sound-spotify" if !self.spotify_there() => vec![self.row(
                parts::NEEDS_SPOTIFY,
                "button",
                "Spotify in Foyer",
                &[
                    ("text", s("Extensions")),
                    ("help", s("It is an extension: the song that plays, your playlists, and the player on your controller.")),
                ],
            )],
            "sound-spotify" => {
                let w = self.song_notice();
                let at = SONG.iter().position(|x| x.0 == w).unwrap_or(0);
                vec![self.pick(
                    "song-notice",
                    "New song notice",
                    &SONG,
                    at,
                    "A little notice with the song, when another one begins.",
                )]
            }
            _ => vec![],
        }
    }
    pub(super) fn sound_choose(self: &Rc<Live>, id: &str, i: usize) {
        match id {
            "game-themes-mode" => {
                self.keep("game-themes", toml::Value::Boolean(i > 0));
                self.keep("game-themes-online", toml::Value::Boolean(i > 1));
                self.tunes_anew();
            }
            "song-notice" => self.keep(id, toml::Value::String(SONG[i.min(2)].0.into())),
            _ => {}
        }
    }
    /// A button of the pages of the sound. False: it is none of them.
    pub(super) fn sound_press(self: &Rc<Live>, id: &str) -> bool {
        match id {
            "sound-test" => self.sound("accept"),
            "music-folder" | "themes-folder" => {
                // the games' tunes are the same in every theme, the music behind the menus is the theme's
                let games = self.home.join("my-files/music/games");
                let _ = std::fs::create_dir_all(&games);
                let p = if id == "music-folder" {
                    self.mine.join("music")
                } else {
                    games
                };
                let _ = std::fs::create_dir_all(&p);
                if !self.trial {
                    open(&p);
                    self.toast("The folder is open on your desktop.");
                }
            }
            _ => return false,
        }
        true
    }
}

const THEMES: [(&str, &str, &str); 3] = [
    ("off", "Off", "No game's music plays."),
    (
        "own",
        "Your files only",
        "Only the themes you put in Your files, music, games.",
    ),
    (
        "online",
        "Your files and online",
        "The main theme of every game in your library is fetched ahead, on YouTube by the game's name and year, two minutes each. It waits while a game runs, and for some hours when YouTube refuses.",
    ),
];
const SONG: [(&str, &str, &str); 3] = [
    ("always", "Always", "Each time another song begins."),
    ("free", "Only when no game runs", "Not while you play."),
    (
        "never",
        "Never",
        "No notice; the Spotify page still shows the song.",
    ),
];
