//! The way from a game to the console. The sound comes with the press, the game's picture goes dark
//! ([`lco_desktop::curtain`]), the console's window comes to the front where nobody sees it, and once it has drawn itself
//! there it comes out of the black. A theme with `[motion] arrive_ms` does that its own way (`Lco.arriving`, 1.51); over
//! any other one the black fades away. Where the desktop has no curtain only the theme's part is left.
//!
//! Whatever goes wrong ends in what there was before: the console in front with nothing over it. The curtain belongs to
//! this process, goes by itself after a while, and nothing is ever done to the game's window or to the console's.
use super::*;
use lco_core::guide_sound::HOME;
use lco_desktop::curtain::{Curtain, Told};

/// How long the game's picture takes to go dark, as designed (the guide stays in front of it for as long).
const DARK: Duration = lco_core::guide_sound::GOES_DARK;
/// How long the black takes to go away over a theme that has no way in of its own.
const LIGHT: Duration = Duration::from_millis(220);
/// The console did not come in this time: the black goes, whatever is under it. (The window is asked for twice in it.)
const GIVE_UP: Duration = Duration::from_millis(2500);
/// How many frames the console draws in front before the black goes. The first may still be on its way to the screen when
/// it is drawn; the second is drawn when that one was there.
const FRAMES: u32 = 2;

/// What `Lco.arriving` says.
const IS_DARK: &str = "dark";
const COMES_IN: &str = "in";

type Then = Box<dyn FnOnce(&Rc<Live>)>;

/// Where the console is on that way.
#[derive(Default)]
pub(super) struct Arrival {
    /// it is on the way, until it has come in
    on: Cell<bool>,
    /// which way this is: a late word about an earlier one says nothing
    way: Cell<u64>,
    curtain: RefCell<Option<Curtain>>,
    /// nothing of the game is seen any more, or there is nothing that could hide it
    black: Cell<bool>,
    waiting: RefCell<Vec<Then>>,
    /// the frames drawn since the console is in front, while they count
    frames: Cell<Option<u32>>,
    timer: Timer,
}

/// `[motion] arrive_ms` of a theme, when it has a way in of its own.
fn own_way(motion: &toml::Table) -> Option<Duration> {
    let ms = motion.get("arrive_ms")?.as_integer()?;
    (ms > 0).then(|| Duration::from_millis(ms.min(3000) as u64))
}

impl Live {
    /// The sound of the way home, over the game, when a button leads there. (A choice in the guide has sounded already.)
    pub(super) fn home_sound(&self) {
        if !self.trial && !self.focused.get() && !self.running.borrow().is_empty() {
            self.sound_over(HOME);
        }
    }

    /// The game is left for the console now: it goes dark as soon as it stands still (a clip shows nothing of it).
    /// Nothing when that is under way, or when the console is in front.
    pub(super) fn leave_game(self: &Rc<Live>) {
        let a = &self.arrival;
        if self.trial || a.on.get() || self.focused.get() || self.running.borrow().is_empty() {
            return;
        }
        a.on.set(true);
        a.way.set(a.way.get() + 1);
        a.black.set(false);
        a.frames.set(None);
        let me = Rc::downgrade(self);
        a.timer.start(TimerMode::SingleShot, GIVE_UP, move || {
            if let Some(h) = me.upgrade() {
                tracing::info!("the way home: the console did not come in time");
                h.arrival_no_more();
            }
        });
        let way = a.way.get();
        self.halt_then(move |h| {
            if h.arrival.on.get() && h.arrival.way.get() == way {
                h.curtain_down();
            }
        });
    }

    fn curtain_down(self: &Rc<Live>) {
        let motion = self.motion();
        if motion <= 0.0 {
            return self.is_black();
        }
        if self.arrive_time().is_some() {
            self.put("Lco", "arriving", s(IS_DARK));
        }
        let way = self.arrival.way.get();
        let c = Curtain::lower(&self.own_screen(), DARK.mul_f64(motion), move |w| {
            post(move |h| h.curtain_told(way, w));
        });
        let none = c.is_none();
        *self.arrival.curtain.borrow_mut() = c;
        if none {
            self.is_black();
        }
    }

    /// The screen the console's window is on, else the one it is set to.
    pub(super) fn own_screen(&self) -> String {
        use slint::winit_030::WinitWindowAccessor;
        self.c()
            .and_then(|c| {
                c.window()
                    .with_winit_window(|w: &slint::winit_030::winit::window::Window| {
                        w.current_monitor().and_then(|m| m.name())
                    })
            })
            .flatten()
            .unwrap_or_else(|| self.shared.output())
    }

    /// The theme's own way in, as designed; `None` also under reduced motion.
    fn arrive_time(&self) -> Option<Duration> {
        (self.motion() > 0.0)
            .then(|| own_way(&self.table("motion")))
            .flatten()
    }

    fn curtain_told(self: &Rc<Live>, way: u64, what: Told) {
        let a = &self.arrival;
        if !a.on.get() || a.way.get() != way {
            return;
        }
        if what != Told::Black {
            a.curtain.borrow_mut().take();
        }
        if !a.black.get() {
            self.is_black();
        }
    }

    fn is_black(self: &Rc<Live>) {
        self.arrival.black.set(true);
        for f in self.arrival.waiting.take() {
            f(self);
        }
    }

    /// Run `f` when nothing of the game is seen any more: at once when the console is not on its way.
    pub(super) fn when_black(self: &Rc<Live>, f: impl FnOnce(&Rc<Live>) + 'static) {
        let a = &self.arrival;
        if a.on.get() && !a.black.get() {
            a.waiting.borrow_mut().push(Box::new(f));
        } else {
            f(self);
        }
    }

    /// The window has the focus, or lost it.
    pub(super) fn arrival_focus(self: &Rc<Live>, on: bool) {
        if !self.arrival.on.get() {
            return;
        }
        if on && !self.arrival.black.get() {
            // it is there before the game has gone dark (which has just ended, say): there is nothing to hide any more
            return self.arrival_no_more();
        }
        self.arrival.frames.set(on.then_some(0));
        if on {
            self.draw_once();
        }
    }

    /// The way ends early, but the console was asked for: what waits for the black is done all the same.
    fn arrival_no_more(self: &Rc<Live>) {
        self.is_black();
        self.arrival_over();
    }

    pub(super) fn draw_once(&self) {
        if let Some(c) = self.c() {
            c.window().request_redraw();
        }
    }

    /// The window has drawn a frame. Called for every one, from inside the drawing.
    pub(crate) fn arrival_drawn(&self) {
        let Some(n) = self.arrival.frames.get() else {
            return;
        };
        if n + 1 < FRAMES {
            self.arrival.frames.set(Some(n + 1));
            self.draw_once();
        } else {
            self.arrival.frames.set(None);
            post(Live::come_in);
        }
    }

    /// The console stands behind the black, drawn: it comes out of it.
    fn come_in(self: &Rc<Live>) {
        let a = &self.arrival;
        if !a.on.get() || !a.black.get() {
            return;
        }
        let Some(time) = self.arrive_time() else {
            return self.arrival_over();
        };
        self.put("Lco", "arriving", s(COMES_IN));
        // (the theme draws the black itself now)
        if let Some(c) = a.curtain.take() {
            c.lift(Duration::ZERO);
        }
        let me = Rc::downgrade(self);
        a.timer.start(
            TimerMode::SingleShot,
            time.mul_f64(self.motion()),
            move || {
                if let Some(h) = me.upgrade() {
                    h.arrival_over();
                }
            },
        );
    }

    /// The way is over, wherever it ended: what is still black goes.
    pub(super) fn arrival_over(self: &Rc<Live>) {
        let a = &self.arrival;
        if !a.on.replace(false) {
            return;
        }
        a.timer.stop();
        a.frames.set(None);
        a.waiting.borrow_mut().clear();
        if let Some(c) = a.curtain.take() {
            c.lift(LIGHT.mul_f64(self.motion()));
        }
        self.put("Lco", "arriving", s(""));
        // back in the game, or the console did not come: a game that was quit is ended all the same, and Home is there
        self.quit_due();
        self.home_comes_late();
    }

    pub(super) fn is_on_its_way(&self) -> bool {
        self.arrival.on.get()
    }
}

#[cfg(test)]
#[path = "arrival_tests.rs"]
mod tests;
