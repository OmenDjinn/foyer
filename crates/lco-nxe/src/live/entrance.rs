//! The way from one look to another, and to the version an update brings. The program starts again for it, and a cover over the
//! screen hides that ([`lco_desktop::entrance`]); what is on it is the `[entrance]` of the look that comes (1.54).
//!
//! The console that ends covers the screen first and goes once nothing of it is seen any more ([`Live::cover_then`]). The one
//! that starts draws itself behind the cover, lets it go, and begins its own start with that ([`Live::entrance_waits`]).
//! Where nothing can cover the screen the console changes as it did before 1.54.
use super::*;
use lco_desktop::curtain::Place;
use lco_desktop::entrance::{self, Scene, Sign};
use lco_themes::manifest::EntranceSpec;

/// The press is heard and seen before the window goes, when nothing covers it.
const PRESS: Duration = Duration::from_millis(180);
/// How long the old look takes to go, as designed.
const COMES: Duration = Duration::from_millis(420);
/// How long the cover takes to go when the look does not say it.
const GOES: u32 = 450;
/// Nothing covers the screen in this time: the console goes all the same.
const NO_COVER: Duration = Duration::from_millis(1600);
/// The new console has not drawn itself in this time: the cover goes all the same.
const NO_PICTURE: Duration = Duration::from_secs(4);
/// How many frames the new console draws behind the cover: when the second is drawn, the first was on the screen.
const FRAMES: u32 = 2;
/// And the desktop lets a new window grow or fade in, which nobody has to see either.
const SETTLES: Duration = Duration::from_millis(260);
/// How many frames it draws of its start before the cover goes: the look hears of the start after the first.
const BEGUN: u32 = 3;
/// They are not drawn in this time: the cover goes all the same.
const NO_START: Duration = Duration::from_millis(300);
/// Foyer's sign, for a look that says nothing.
const SIGN: f32 = 190.0;

type Then = Box<dyn FnOnce(&Rc<Live>)>;

/// Where the console is on that way.
#[derive(Default)]
pub(super) struct Entrance {
    /// the program that covers the screen; nothing: it is not covered (the console in a window, a test)
    program: RefCell<Option<PathBuf>>,
    /// which way this is: a late word about an earlier one says nothing
    way: Cell<u64>,
    then: RefCell<Option<Then>>,
    /// the frames to draw behind the cover of the console before this one, and whether its start has begun
    frames: Cell<Option<(u32, bool)>>,
    timer: Timer,
}

/// What is on the cover: the entrance of the theme in that folder.
fn scene(of: Option<(&Path, &EntranceSpec)>, output: String, motion: f64) -> Scene {
    let motion = motion.clamp(0.0, 2.0);
    let ms = |ms: u32| (f64::from(ms) * motion) as u64;
    let part = |c: &str, i: usize| {
        let hex = c.get(1 + 2 * i..3 + 2 * i);
        hex.and_then(|h| u8::from_str_radix(h, 16).ok())
            .unwrap_or_default()
    };
    let (dir, spec) = of.unzip();
    let color = spec.and_then(|e| e.color.as_deref()).unwrap_or_default();
    let dir = dir.unwrap_or(Path::new(""));
    let signs = match spec {
        None => vec![Sign {
            file: None,
            size: SIGN,
            breathes: 0.25,
            to: None,
        }],
        Some(e) => (e.picture.iter())
            .map(|p| Sign {
                file: Some(dir.join(&p.file)),
                size: p.size,
                breathes: p.breathe,
                to: p.to.map(|t| Place {
                    left: t.left,
                    right: t.right,
                    down: t.down,
                    size: t.size,
                }),
            })
            .collect(),
    };
    Scene {
        output,
        color: [part(color, 0), part(color, 1), part(color, 2)],
        signs,
        comes: ms(COMES.as_millis() as u32),
        goes: ms(spec.and_then(|e| e.out_ms).unwrap_or(GOES)),
        still: motion == 0.0,
    }
}

impl Live {
    /// This program can cover the screen its window fills.
    pub(crate) fn entrance_with(&self, program: Option<PathBuf>) {
        *self.entrance.program.borrow_mut() = program;
    }

    /// The entrance of the look with that id, or of the one that is shown.
    fn entrance_of(&self, id: Option<&str>) -> Scene {
        let dir = match id {
            None => Some(self.look.clone()),
            Some("nxe") => Some(self.dir.clone()),
            Some(id) => {
                let roots = lco_themes::ThemeRoots::from_env();
                roots.locate(id).map(|l| l.dir)
            }
        };
        let kept = |key: &str| {
            let at = match id.or(self.theme_id.as_deref()) {
                None | Some("nxe") => vec!["params".into()],
                Some(id) => vec!["themes".into(), id.into(), "params".into()],
            };
            Some(self.kept_in(&at, key)?.as_str()?.to_string())
        };
        let of = dir.and_then(|d| {
            let m = lco_themes::manifest::load(&d, "").manifest?;
            Some((d, m.entrance_with(kept)?))
        });
        let of = of.as_ref().map(|(d, e)| (d.as_path(), e));
        scene(of, self.own_screen(), self.motion())
    }

    /// Cover the screen with the entrance of that look (`None`: the one that is shown), then do `f`; soon in any case, also when
    /// nothing can cover it. Asked for again before that, only the last one counts.
    pub(super) fn cover_then(
        self: &Rc<Live>,
        id: Option<&str>,
        f: impl FnOnce(&Rc<Live>) + 'static,
    ) {
        let e = &self.entrance;
        let way = e.way.get() + 1;
        e.way.set(way);
        *e.then.borrow_mut() = Some(Box::new(f));
        let covers = self.cover(way, id);
        self.covered_in(way, if covers { NO_COVER } else { PRESS });
    }

    fn covered_in(self: &Rc<Live>, way: u64, time: Duration) {
        let me = Rc::downgrade(self);
        let t = &self.entrance.timer;
        t.start(TimerMode::SingleShot, time, move || {
            if let Some(h) = me.upgrade() {
                h.is_covered(way);
            }
        });
    }

    /// Does something cover the screen now?
    fn cover(&self, way: u64, id: Option<&str>) -> bool {
        let program = self.entrance.program.borrow().clone();
        let Some(program) = program else { return false };
        let scene = self.entrance_of(id);
        let told = move |covered: bool| {
            post(move |h| {
                if covered {
                    h.is_covered(way);
                } else if h.entrance.way.get() == way {
                    tracing::info!("the entrance: this desktop shows none");
                    h.covered_in(way, PRESS);
                }
            })
        };
        if let Err(e) = entrance::begin(&program, &scene, told) {
            tracing::warn!("the entrance: {e}");
            return false;
        }
        self.music_goes(Duration::from_millis(scene.comes));
        true
    }

    fn is_covered(self: &Rc<Live>, way: u64) {
        let e = &self.entrance;
        let then = (e.way.get() == way).then(|| e.then.take()).flatten();
        if let Some(f) = then {
            e.timer.stop();
            f(self);
        }
    }

    /// The console stays: the cover goes, and what waited for it is not done.
    pub(super) fn cover_off(&self) {
        let e = &self.entrance;
        e.way.set(e.way.get() + 1);
        e.timer.stop();
        e.then.take();
        entrance::lift();
        self.music_goes_on();
    }

    /// Did the console before this one cover the screen? Then this one draws itself behind that first, and its start, which is
    /// seen as the cover goes, waits for it.
    pub(crate) fn entrance_waits(self: &Rc<Live>) -> bool {
        if !entrance::is_held() {
            return false;
        }
        self.entrance.frames.set(Some((FRAMES, false)));
        self.entrance_in(NO_PICTURE, |h| {
            tracing::warn!("the entrance: nothing was drawn in time");
            h.entrance_begins();
        });
        true
    }

    /// The window has drawn a frame. Called for every one, from inside the drawing.
    pub(crate) fn entrance_drawn(&self) {
        let Some((left, begun)) = self.entrance.frames.get() else {
            return;
        };
        if left > 1 {
            self.entrance.frames.set(Some((left - 1, begun)));
            self.draw_once();
            return;
        }
        self.entrance.frames.set(None);
        post(move |h| match begun {
            false => h.entrance_in(SETTLES, Live::entrance_begins),
            true => h.entrance_goes(),
        });
    }

    fn entrance_in(self: &Rc<Live>, time: Duration, f: fn(&Rc<Live>)) {
        let me = Rc::downgrade(self);
        let t = &self.entrance.timer;
        t.start(TimerMode::SingleShot, time, move || {
            if let Some(h) = me.upgrade() {
                f(&h);
            }
        });
    }

    /// The start of this console begins, still behind the cover.
    fn entrance_begins(self: &Rc<Live>) {
        self.put("Lco", "entering", b(self.motion() > 0.0));
        self.start_clock(true);
        self.entrance.frames.set(Some((BEGUN, true)));
        self.entrance_in(NO_START, Live::entrance_goes);
        self.draw_once();
    }

    fn entrance_goes(self: &Rc<Live>) {
        self.entrance.frames.set(None);
        let over = Duration::from_millis(self.entrance_of(None).goes);
        entrance::lift();
        self.entrance_in(over, |h| h.put("Lco", "entering", b(false)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(text: &str) -> EntranceSpec {
        toml::from_str(text).unwrap()
    }

    #[test]
    fn the_cover_is_the_entrance_of_the_look_that_comes() {
        let e = spec(
            r##"
            color = "#04070a"
            out_ms = 650
            [[picture]]
            file = "assets/glow.png"
            size = 620
            breathe = 0.35
            [[picture]]
            file = "assets/ball.png"
            size = 240
            to = { right = 184, down = 411, size = 96 }
            "##,
        );
        let s = scene(Some((Path::new("/t/look"), &e)), "DP-2".into(), 1.0);
        assert_eq!((s.color, s.comes, s.goes), ([4, 7, 10], 420, 650));
        assert!(s.output == "DP-2" && !s.still);
        let [glow, ball] = &s.signs[..] else { panic!() };
        assert_eq!(
            glow.file.as_deref(),
            Some(Path::new("/t/look/assets/glow.png"))
        );
        assert_eq!((glow.size, glow.breathes, glow.to), (620.0, 0.35, None));
        assert_eq!(
            ball.to,
            Some(Place {
                left: None,
                right: Some(184.0),
                down: 411.0,
                size: 96.0
            })
        );
        // a table without pictures is a colour
        assert!(
            scene(Some((Path::new("/t"), &spec(""))), String::new(), 1.0)
                .signs
                .is_empty()
        );
        // a look that says nothing: Foyer's sign on black
        let s = scene(None, String::new(), 1.0);
        assert_eq!((s.color, s.goes, s.signs.len()), ([0; 3], 450, 1));
        assert_eq!(s.signs[0].file, None);
        // slower, and with movement off at once
        let s = scene(Some((Path::new("/t"), &e)), String::new(), 1.5);
        assert_eq!((s.comes, s.goes, s.still), (630, 975, false));
        let s = scene(Some((Path::new("/t"), &e)), String::new(), 0.0);
        assert_eq!((s.comes, s.goes, s.still), (0, 0, true));
    }

    /// 1.57: as the user has set that look up.
    #[test]
    fn the_cover_knows_what_is_chosen_in_the_look() {
        let r = crate::live::own_theme_tests::rig_with(
            true,
            r##"
            [entrance]
            color = "#ebebeb"
            [[param]]
            key = "ground"
            label = "Ground"
            kind = "select"
            default = "white"
            options = [{ id = "white", label = "White" }, { id = "black", label = "Black", entrance = { color = "#1f1f1f" } }]
            [[param]]
            key = "night"
            label = "Dark mode"
            kind = "toggle"
            default = false
            entrance = { color = "#0a0a0a" }
            "##,
        );
        assert_eq!(r.live.entrance_of(None).color, [235; 3]);
        r.say("Params", "set", &["ground", "black"]);
        assert_eq!(r.live.entrance_of(None).color, [31; 3]);
        r.say("Params", "set", &["night", "true"]);
        assert_eq!(r.live.entrance_of(None).color, [10; 3]);
        r.say("Params", "set", &["night", "false"]);
        assert_eq!(r.live.entrance_of(None).color, [31; 3]);
    }
}
