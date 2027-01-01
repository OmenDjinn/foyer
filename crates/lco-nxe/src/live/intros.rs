//! The intro: a video of the user's own before the console comes. Its page in the settings opens the folder the videos lie in
//! (`lco_media::intros`). There was a store of Steam Deck players' intros until 0.3.0; what was downloaded from it still plays.
//! SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::film::Film;
use lco_media::intros::{self, Intro};

/// What plays at the start.
pub(super) const MODES: [(&str, &str, &str); 3] = [
    ("off", "Off", "The console starts at once."),
    ("one", "One I choose", "The intro you choose below."),
    (
        "shuffle",
        "Shuffle my intros",
        "Another of your intros each time, not the same twice in a row.",
    ),
];
/// Without a first frame this long, it does not play.
const FIRST: Duration = Duration::from_secs(4);
/// The folder is looked at again when its page is drawn, at most this often.
const AGAIN: Duration = Duration::from_secs(2);

#[derive(Default)]
pub(super) struct Intros {
    film: RefCell<Option<Film>>,
    /// which playing it is: a frame or the end of one before is not heard
    time: Cell<u64>,
    /// its sound, waiting for the first frame
    wanted: RefCell<Option<PathBuf>>,
    /// its sound, heard now
    sound: RefCell<Option<PathBuf>>,
    /// the console's own start waits for its end
    then_start: Cell<bool>,
    /// it ends if it does not begin, or goes on too long
    timer: Timer,
    /// the folder is being looked at, and since when
    looks: Cell<bool>,
    looked: Cell<Option<Instant>>,
}

impl Live {
    fn intro_root(&self) -> PathBuf {
        self.home.join("intros")
    }
    fn intro_word(&self, k: &str) -> Option<String> {
        self.set
            .borrow()
            .get(k)
            .and_then(|v| v.as_str())
            .map(str::to_string)
    }
    pub(super) fn intro_mode(&self) -> &'static str {
        let w = self.intro_word("intro-mode");
        MODES
            .iter()
            .find(|m| Some(m.0) == w.as_deref())
            .map_or("off", |m| m.0)
    }
    fn intro_sound_on(&self) -> bool {
        self.set
            .borrow()
            .get("intro-sound")
            .and_then(|v| v.as_bool())
            != Some(false)
    }
    /// At the start: what is new in the folder is made ready. What the store of an earlier Foyer kept goes.
    pub(super) fn intro_set(self: &Rc<Live>, facts: &Path) {
        let old = ["intro-store", "intro-pictures"].map(|n| facts.with_file_name(n));
        let _ = std::thread::Builder::new()
            .name("nxe-intro-old".into())
            .spawn(move || old.map(|d| std::fs::remove_dir_all(d).is_ok()));
        self.intro_look();
    }
    /// Looks at the folder, on a thread of its own: a new video takes a second or two.
    fn intro_look(&self) {
        if self.intros.looks.replace(true) {
            return;
        }
        self.intros.looked.set(Some(Instant::now()));
        let root = self.intro_root();
        let t = std::thread::Builder::new().name("nxe-intros".into());
        let r = t.spawn(move || {
            let other = intros::look(&root);
            post(move |h| h.intro_looked(other));
        });
        if r.is_err() {
            self.intros.looks.set(false);
        }
    }
    fn intro_looked(&self, other: bool) {
        self.intros.looks.set(false);
        if other && self.on_form("intro") {
            self.show_form();
        }
    }
    /// The user comes back from the folder.
    pub(super) fn intro_again(&self) {
        if self.on_form("intro") {
            self.intro_look();
        }
    }

    // ---- the playing
    /// At the start: an intro plays, and the console's own start waits for it. False: none plays.
    pub fn intro_start(self: &Rc<Live>) -> bool {
        let mode = self.intro_mode();
        if mode == "off" {
            return false;
        }
        let l = intros::installed(&self.intro_root());
        let chosen = self.intro_word("intro-pick").unwrap_or_default();
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |d| d.as_nanos() as u64);
        let Some(i) = intros::pick(&l, mode, &chosen, seed).cloned() else {
            return false;
        };
        if mode == "shuffle" {
            // not the same twice in a row
            self.keep("intro-pick", toml::Value::String(i.id.clone()));
        }
        self.intro_play(&i, true)
    }
    pub(super) fn intro_on(&self) -> bool {
        self.intros.film.borrow().is_some()
    }
    /// The sound of the intro, while it is heard.
    pub(super) fn intro_sound(&self) -> Option<PathBuf> {
        self.intros.sound.borrow().clone()
    }
    fn intro_play(self: &Rc<Live>, i: &Intro, start: bool) -> bool {
        let time = self.intros.time.get() + 1;
        self.intros.time.set(time);
        let film = Film::once(
            &i.video,
            1920,
            move |p, free| {
                post(move |h| {
                    h.intro_frame(time, p);
                    free();
                })
            },
            move || post(move |h| h.intro_ended(time)),
        );
        let f = match film {
            Ok(f) => f,
            Err(e) => {
                tracing::warn!("intro {}: {e}", i.id);
                return false;
            }
        };
        tracing::info!("intro {} plays", i.id);
        *self.intros.film.borrow_mut() = Some(f);
        *self.intros.wanted.borrow_mut() = i.sound.clone().filter(|_| self.intro_sound_on());
        self.intros.then_start.set(start);
        self.put("Intro", "ready", b(false));
        self.put("Intro", "active", b(true));
        // the music stops at once: the intro's sound comes with its first frame
        self.music_play();
        let longest = Duration::from_secs_f64(i.secs.clamp(1.0, intros::LONGEST) + 5.0);
        let me = Rc::downgrade(self);
        self.intros
            .timer
            .start(TimerMode::SingleShot, FIRST, move || {
                let Some(h) = me.upgrade() else { return };
                if h.intros.time.get() != time {
                    return;
                }
                if h.get("Intro", "ready") != b(true) {
                    tracing::warn!("the intro shows nothing: it ends");
                    h.intro_finish();
                    return;
                }
                // it has begun: only the whole of it is waited for now
                let me = Rc::downgrade(&h);
                h.intros
                    .timer
                    .start(TimerMode::SingleShot, longest, move || {
                        if let Some(h) = me.upgrade()
                            && h.intros.time.get() == time
                        {
                            h.intro_finish();
                        }
                    });
            });
        true
    }
    fn intro_frame(&self, time: u64, p: SharedPixelBuffer<slint::Rgb8Pixel>) {
        if self.intros.time.get() != time || !self.intro_on() {
            return;
        }
        let aspect = f64::from(p.width()) / f64::from(p.height().max(1));
        self.put("Intro", "frame", Value::Image(Image::from_rgb8(p)));
        if self.get("Intro", "ready") != b(true) {
            self.put("Intro", "aspect", n(aspect));
            self.put("Intro", "ready", b(true));
            let w = self.intros.wanted.borrow_mut().take();
            *self.intros.sound.borrow_mut() = w;
            self.music_play();
        }
    }
    fn intro_ended(self: &Rc<Live>, time: u64) {
        if self.intros.time.get() == time {
            self.intro_finish();
        }
    }
    /// Any key ends it.
    pub(super) fn intro_skip(self: &Rc<Live>) {
        if self.intro_on() {
            self.intro_finish();
        }
    }
    fn intro_finish(self: &Rc<Live>) {
        self.intros.time.set(self.intros.time.get() + 1);
        self.intros.timer.stop();
        let film = self.intros.film.borrow_mut().take();
        drop(film);
        self.intros.wanted.borrow_mut().take();
        self.intros.sound.borrow_mut().take();
        self.put("Intro", "active", b(false));
        self.put("Intro", "ready", b(false));
        self.music_play();
        if self.intros.then_start.replace(false) {
            self.start_clock(true);
            self.focus();
        }
    }

    // ---- its page of the settings
    pub(super) fn intro_summary(&self) -> String {
        let k = intros::installed(&self.intro_root()).len();
        let mine = match k {
            0 => "no intros yet".to_string(),
            1 => "1 intro".to_string(),
            k => format!("{k} intros"),
        };
        let m = MODES
            .iter()
            .find(|m| m.0 == self.intro_mode())
            .map_or("Off", |m| m.1);
        format!("{m}, {mine}")
    }
    pub(super) fn intro_page(&self) -> Vec<Value> {
        // (what is found that way draws the page anew)
        if self.intros.looked.get().is_none_or(|t| t.elapsed() > AGAIN) {
            self.intro_look();
        }
        let mine = intros::installed(&self.intro_root());
        let at = MODES
            .iter()
            .position(|m| m.0 == self.intro_mode())
            .unwrap_or(0);
        let mut l = vec![self.pick(
            "intro-mode",
            "Startup intro",
            &MODES,
            at,
            "A video before the console comes. Any key ends it.",
        )];
        if !mine.is_empty() {
            let chosen = self.intro_word("intro-pick").unwrap_or_default();
            let at = mine.iter().position(|i| i.id == chosen).unwrap_or(0);
            let names: Vec<(String, String)> = mine
                .iter()
                .map(|i| (i.id.clone(), i.title.clone()))
                .collect();
            l.push(self.row(
                "intro-pick",
                "choice",
                "Intro",
                &[
                    ("choices", self.choices(&names)),
                    ("selected", n(at as f64)),
                    ("text", s(&names[at].1)),
                    ("help", s("The one that plays when One I choose is on.")),
                ],
            ));
            l.push(self.row(
                "intro-sound",
                "toggle",
                "Intro sound",
                &[
                    ("flag", b(self.intro_sound_on())),
                    ("help", s("At the loudness of the background music.")),
                ],
            ));
            l.push(self.row(
                "intro-watch",
                "button",
                "Watch it now",
                &[("help", s("The one chosen above, as it plays at the start."))],
            ));
        }
        l.push(self.row(
            "intro-folder",
            "button",
            "Open the intro folder",
            &[(
                "help",
                s("Put your own videos into it: mp4, webm, mkv, mov, m4v, avi or ogv, five minutes at most. They show up here by themselves."),
            )],
        ));
        let refused = intros::refused(&self.intro_root());
        let (label, t) = match refused.first() {
            Some((name, why)) if refused.len() == 1 => ("Not used", format!("{name}: {why}")),
            Some((name, why)) => (
                "Not used",
                format!("{name}: {why} And {} more.", refused.len() - 1),
            ),
            None if mine.is_empty() => (
                "Your intros",
                "None yet. Put a video into the folder and come back.".to_string(),
            ),
            None => return l,
        };
        l.push(self.row("intro-from", "info", label, &[("text", s(&t))]));
        l
    }
    pub(super) fn intro_choose_row(self: &Rc<Live>, id: &str, i: usize) {
        match id {
            "intro-mode" => {
                let m = MODES[i.min(MODES.len() - 1)].0;
                if m != "off" && intros::installed(&self.intro_root()).is_empty() {
                    self.toast("Put a video into the intro folder first.");
                    return;
                }
                self.keep("intro-mode", toml::Value::String(m.into()));
            }
            "intro-pick" => {
                if let Some(x) = intros::installed(&self.intro_root()).get(i) {
                    self.keep("intro-pick", toml::Value::String(x.id.clone()));
                }
            }
            _ => {}
        }
    }
    pub(super) fn intro_flag(&self, id: &str, on: bool) -> bool {
        if id != "intro-sound" {
            return false;
        }
        self.keep(id, toml::Value::Boolean(on));
        true
    }
    /// A button of its page. False: it is none of them.
    pub(super) fn intro_press(self: &Rc<Live>, id: &str) -> bool {
        match id {
            "intro-folder" => {
                let root = self.intro_root();
                if let Err(e) = std::fs::create_dir_all(&root) {
                    self.refuse(&format!("The folder could not be made.\n{e}"));
                    return true;
                }
                self.accept();
                if !self.trial {
                    open(&root);
                    self.toast("The folder is open on your desktop. Put your videos into it.");
                }
            }
            "intro-watch" => {
                let l = intros::installed(&self.intro_root());
                let chosen = self.intro_word("intro-pick").unwrap_or_default();
                match intros::pick(&l, "one", &chosen, 0).cloned() {
                    Some(i) if self.intro_play(&i, false) => self.accept(),
                    _ => self.refuse("It cannot be played."),
                }
            }
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::live::own_theme_tests::rig;

    fn page(l: &Live) -> Vec<(String, String)> {
        let of = |v: &Value, k| text(&field(v, k));
        l.intro_page()
            .iter()
            .map(|r| (of(r, "id"), of(r, "text")))
            .collect()
    }

    #[test]
    fn its_page_leads_to_the_folder_and_shows_what_lies_in_it() {
        let r = rig(false);
        let l = &r.live;
        // (no look on a thread meanwhile: the test looks itself)
        l.intros.looks.set(true);
        let root = l.intro_root();
        let ids = |p: &[(String, String)]| p.iter().map(|x| x.0.clone()).collect::<Vec<_>>();
        assert_eq!(ids(&page(l)), ["intro-mode", "intro-folder", "intro-from"]);
        assert!(page(l)[2].1.starts_with("None yet."));
        // without a video there is nothing to switch on
        l.intro_choose_row("intro-mode", 1);
        assert_eq!(l.intro_mode(), "off");
        assert!(!root.exists() && l.intro_press("intro-folder") && root.is_dir());
        // one that an earlier Foyer downloaded
        std::fs::create_dir_all(root.join("Epm87")).unwrap();
        std::fs::write(root.join("Epm87/intro.webm"), "a video").unwrap();
        std::fs::write(
            root.join("Epm87/intro.toml"),
            "title = \"Waves\"\nsecs = 9.0\n",
        )
        .unwrap();
        let p = page(l);
        let all = [
            "intro-mode",
            "intro-pick",
            "intro-sound",
            "intro-watch",
            "intro-folder",
        ];
        assert_eq!(ids(&p), all);
        assert_eq!(p[1].1, "Waves");
        l.intro_choose_row("intro-mode", 1);
        assert_eq!(l.intro_mode(), "one");
        // a file that is no video is named, with the reason
        std::fs::write(root.join("notes.mp4"), "no video").unwrap();
        assert!(intros::look(&root));
        let p = page(l);
        assert_eq!(p.last().unwrap().0, "intro-from");
        assert!(p.last().unwrap().1.starts_with("notes.mp4: "), "{p:?}");
    }

    #[test]
    fn what_the_store_kept_goes() {
        let r = rig(false);
        let l = &r.live;
        l.intros.looks.set(true);
        let cache = l.home.join("cache");
        for d in ["intro-store", "intro-pictures", "music-covers"] {
            std::fs::create_dir_all(cache.join(d)).unwrap();
        }
        l.intro_set(&cache.join("facts"));
        let t = Instant::now();
        while cache.join("intro-pictures").exists() && t.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(!cache.join("intro-store").exists() && !cache.join("intro-pictures").exists());
        assert!(cache.join("music-covers").exists());
    }
}
