//! The curtain: a black sheet over one whole screen, above every window (a game in full screen too), that comes and goes
//! softly. The way from a game to the console goes under it: the game's picture goes dark, the two windows change places
//! where nobody sees it, and the console comes out of the black.
//!
//! Nothing of the game is read, so its colours stay what they are to the last frame (HDR too), and neither window is
//! touched. It is one pixel, stretched (`wp_viewporter`), on the overlay layer (`zwlr_layer_shell_v1`), with a connection
//! and a thread of its own for as long as it hangs. It takes no key and no click, goes with the process, and is never there
//! for longer than [`LIMIT`], whatever its owner forgets. A desktop that cannot do it says so ([`Told::Cannot`]).

use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState, Region},
    delegate_compositor, delegate_layer, delegate_output, delegate_registry, delegate_shm,
    output::{OutputHandler, OutputState},
    reexports::protocols::wp::viewporter::client::{
        wp_viewport::{self, WpViewport},
        wp_viewporter::{self, WpViewporter},
    },
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    shell::{
        WaylandSurface,
        wlr_layer::{
            Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
            LayerSurfaceConfigure,
        },
    },
    shm::{Shm, ShmHandler, slot::SlotPool},
};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use wayland_client::{
    Connection, Dispatch, QueueHandle,
    globals::registry_queue_init,
    protocol::{wl_output, wl_shm, wl_surface},
};

/// The longest a curtain hangs: one that nobody lifted by then lifts itself.
pub const LIMIT: Duration = Duration::from_secs(4);
/// How softly it does that.
const OWN_LIFT: Duration = Duration::from_millis(250);
/// How long a frame callback is waited for before the next step goes out without it (a game in full screen may keep the
/// compositor from sending any).
const STALL: Duration = Duration::from_millis(20);
/// KWin takes the kind of window from this name, and none of its effects animates a "utility" one (as the overlay's).
const NAMESPACE: &str = "utility";

/// What the curtain tells its owner, on its own thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Told {
    /// The screen is black.
    Black,
    /// It is gone: it was lifted, or it hung for [`LIMIT`].
    Gone,
    /// There is none: this desktop cannot do it, or something failed.
    Cannot,
}

/// A curtain that hangs or is coming down. Dropping it takes it away at once.
pub struct Curtain {
    lift: Arc<Mutex<Option<Duration>>>,
    wake: Arc<OwnedFd>,
}

impl Curtain {
    /// Lay it over the screen `output` (the compositor chooses when it is empty or not there), black after `fade`.
    /// `told` hears [`Told::Black`] once and then [`Told::Gone`], or [`Told::Cannot`]. `None`: there is no thread for it.
    pub fn lower(
        output: &str,
        fade: Duration,
        told: impl Fn(Told) + Send + 'static,
    ) -> Option<Curtain> {
        // SAFETY: eventfd(2) with no pointers; the result is checked before it is owned
        let wake = unsafe {
            let fd = libc::eventfd(0, libc::EFD_CLOEXEC | libc::EFD_NONBLOCK);
            (fd >= 0).then(|| Arc::new(OwnedFd::from_raw_fd(fd)))
        }?;
        let lift = Arc::new(Mutex::new(None));
        let (output, l, w) = (output.to_string(), lift.clone(), wake.clone());
        std::thread::Builder::new()
            .name("lco-curtain".into())
            .spawn(move || match hang(&output, fade, &l, &w, &told) {
                Ok(()) => told(Told::Gone),
                Err(e) => {
                    tracing::info!("curtain: {e}");
                    told(Told::Cannot);
                }
            })
            .ok()?;
        Some(Curtain { lift, wake })
    }

    /// Take it away within `fade`.
    pub fn lift(self, fade: Duration) {
        self.order(fade);
    }

    /// The first word counts.
    fn order(&self, fade: Duration) {
        self.lift
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get_or_insert(fade);
        let one = 1u64.to_ne_bytes();
        // SAFETY: eight bytes into an eventfd this struct holds open
        unsafe { libc::write(self.wake.as_raw_fd(), one.as_ptr().cast(), one.len()) };
    }
}

impl Drop for Curtain {
    fn drop(&mut self) {
        self.order(Duration::ZERO);
    }
}

/// What is left of the light when the last step to black is due. It goes by the same share with every frame until then, which
/// looks even; a curve that ends slowly in numbers looks as if it hurried at the end.
const LAST_LIGHT: f32 = 0.08;

/// How dark it is: to black evenly, and away again fast at first and then ever slower.
#[derive(Debug, Clone, Copy)]
struct Fade {
    from: f32,
    to: f32,
    at: Instant,
    over: Duration,
}

impl Fade {
    fn level(&self, now: Instant) -> f32 {
        let gone = now.saturating_duration_since(self.at);
        if gone >= self.over {
            return self.to;
        }
        let p = gone.as_secs_f32() / self.over.as_secs_f32();
        let left = if self.to > self.from {
            (LAST_LIGHT.powf(p) - LAST_LIGHT) / (1.0 - LAST_LIGHT)
        } else {
            (1.0 - p) * (1.0 - p)
        };
        self.to + (self.from - self.to) * left
    }

    /// From where it is now to nothing. One that never got dark needs no time for it.
    fn lifted(&self, now: Instant, over: Duration) -> Fade {
        let from = self.level(now);
        Fade {
            from,
            to: 0.0,
            at: now,
            over: over.mul_f32(from),
        }
    }
}

/// The pixel for a level: black with that much of it (`Argb8888`, little endian; black needs no premultiplying).
fn pixel(level: f32) -> [u8; 4] {
    [0, 0, 0, (level.clamp(0.0, 1.0) * 255.0).round() as u8]
}

struct State {
    registry: RegistryState,
    outputs: OutputState,
    shm: Shm,
    size: Option<(u32, u32)>,
    /// a frame callback is on its way
    pending: bool,
    closed: bool,
}

/// The life of one curtain: until it is lifted, the compositor closes it, or [`LIMIT`].
fn hang(
    output: &str,
    fade: Duration,
    order: &Mutex<Option<Duration>>,
    wake: &OwnedFd,
    told: &dyn Fn(Told),
) -> Result<(), String> {
    let e = |what: &'static str| move |e: &dyn std::fmt::Display| format!("{what} ({e})");
    let conn = Connection::connect_to_env().map_err(|x| e("no Wayland")(&x))?;
    let (globals, mut queue) =
        registry_queue_init::<State>(&conn).map_err(|x| e("no registry")(&x))?;
    let qh = queue.handle();
    let compositor = CompositorState::bind(&globals, &qh).map_err(|x| e("no compositor")(&x))?;
    let layers = LayerShell::bind(&globals, &qh).map_err(|x| e("no layer shell")(&x))?;
    let shm = Shm::bind(&globals, &qh).map_err(|x| e("no shared memory")(&x))?;
    let porter: WpViewporter = globals
        .bind(&qh, 1..=1, ())
        .map_err(|x| e("no viewporter")(&x))?;
    let mut pool = SlotPool::new(64, &shm).map_err(|x| e("no buffers")(&x))?;
    let mut st = State {
        registry: RegistryState::new(&globals),
        outputs: OutputState::new(&globals, &qh),
        shm,
        size: None,
        pending: false,
        closed: false,
    };
    // the outputs' names come with this
    queue.roundtrip(&mut st).map_err(|x| e("no answer")(&x))?;
    let on = st.outputs.outputs().find(|o| {
        let info = st.outputs.info(o);
        !output.is_empty() && info.and_then(|i| i.name).as_deref() == Some(output)
    });
    let sheet = layers.create_layer_surface(
        &qh,
        compositor.create_surface(&qh),
        Layer::Overlay,
        Some(NAMESPACE),
        on.as_ref(),
    );
    sheet.set_anchor(Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
    sheet.set_exclusive_zone(-1);
    sheet.set_keyboard_interactivity(KeyboardInteractivity::None);
    sheet.set_size(0, 0);
    let surface = sheet.wl_surface().clone();
    let hole = Region::new(&compositor).map_err(|x| e("no region")(&x))?;
    surface.set_input_region(Some(hole.wl_region()));
    let port = porter.get_viewport(&surface, &qh, ());
    sheet.commit();

    let born = Instant::now();
    let mut shade: Option<Fade> = None;
    let (mut lifting, mut black) = (false, false);
    let (mut shown, mut sent) = (None::<f32>, born);
    loop {
        queue
            .dispatch_pending(&mut st)
            .map_err(|x| e("the connection broke")(&x))?;
        if st.closed {
            return Ok(());
        }
        let now = Instant::now();
        let word = *order.lock().unwrap_or_else(|e| e.into_inner());
        let word = word.or_else(|| (now >= born + LIMIT).then_some(OWN_LIFT));
        let free = !st.pending || now >= sent + STALL;
        // how long there is nothing to do, unless something is said
        let mut rest = (born + LIMIT).saturating_duration_since(now);
        match (st.size, word) {
            (None, Some(_)) => return Ok(()),
            (None, None) => {}
            (Some((w, h)), word) => {
                let f = shade.get_or_insert(Fade {
                    from: 0.0,
                    to: 1.0,
                    at: now,
                    over: fade,
                });
                if let Some(over) = word
                    && !lifting
                {
                    lifting = true;
                    *f = f.lifted(now, over);
                }
                let level = f.level(now);
                if lifting && level <= 0.0 {
                    return Ok(());
                }
                if shown != Some(level) && free {
                    let (buffer, bytes) = pool
                        .create_buffer(1, 1, 4, wl_shm::Format::Argb8888)
                        .map_err(|x| e("no buffer")(&x))?;
                    bytes[..4].copy_from_slice(&pixel(level));
                    port.set_destination(w as i32, h as i32);
                    surface.damage_buffer(0, 0, 1, 1);
                    surface.frame(&qh, surface.clone());
                    buffer.attach_to(&surface).map_err(|x| e("no buffer")(&x))?;
                    surface.commit();
                    st.pending = true;
                    (shown, sent) = (Some(level), now);
                } else if shown == Some(1.0) && free && !black {
                    black = true;
                    told(Told::Black);
                }
                if shown != Some(f.to) || (!black && !lifting) {
                    rest = (sent + STALL).saturating_duration_since(now);
                }
            }
        }
        conn.flush().map_err(|x| e("the connection broke")(&x))?;
        wait(&mut queue, wake, rest)?;
    }
}

/// Until the compositor or the owner says something, or `rest` is over.
fn wait(
    queue: &mut wayland_client::EventQueue<State>,
    wake: &OwnedFd,
    rest: Duration,
) -> Result<(), String> {
    // (events are here already: they are dispatched first)
    let Some(guard) = queue.prepare_read() else {
        return Ok(());
    };
    let fd = |fd: i32| libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    };
    let mut p = [fd(guard.connection_fd().as_raw_fd()), fd(wake.as_raw_fd())];
    let ms = rest.as_micros().div_ceil(1000).min(i32::MAX as u128) as i32;
    // SAFETY: p is a valid array of two pollfd, both open for the length of the call
    let n = unsafe { libc::poll(p.as_mut_ptr(), p.len() as _, ms) };
    if n > 0 && p[0].revents != 0 {
        guard
            .read()
            .map_err(|x| format!("the connection broke ({x})"))?;
    }
    if n > 0 && p[1].revents != 0 {
        let mut said = [0u8; 8];
        // SAFETY: eight bytes from an eventfd, which never blocks
        unsafe { libc::read(wake.as_raw_fd(), said.as_mut_ptr().cast(), said.len()) };
    }
    Ok(())
}

impl CompositorHandler for State {
    fn scale_factor_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: i32,
    ) {
    }
    fn transform_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: wl_output::Transform,
    ) {
    }
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: u32) {
        self.pending = false;
    }
    fn surface_enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
    fn surface_leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
}

impl LayerShellHandler for State {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface) {
        self.closed = true;
    }
    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &LayerSurface,
        c: LayerSurfaceConfigure,
        _: u32,
    ) {
        self.size = Some((c.new_size.0.max(1), c.new_size.1.max(1)));
    }
}

impl OutputHandler for State {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

impl ShmHandler for State {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl ProvidesRegistryState for State {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState];
}

/// Neither of the two says anything.
macro_rules! silent {
    ($($t:ty, $e:ty);*) => {$(
        impl Dispatch<$t, ()> for State {
            fn event(_: &mut Self, _: &$t, _: $e, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
        }
    )*};
}
silent!(WpViewporter, wp_viewporter::Event; WpViewport, wp_viewport::Event);

delegate_compositor!(State);
delegate_output!(State);
delegate_shm!(State);
delegate_layer!(State);
delegate_registry!(State);

#[cfg(test)]
mod tests {
    use super::*;

    const MS: Duration = Duration::from_millis(1);

    #[test]
    fn it_gets_dark_and_light_softly_and_ends_where_it_should() {
        let at = Instant::now();
        let down = Fade {
            from: 0.0,
            to: 1.0,
            at,
            over: 150 * MS,
        };
        assert_eq!(down.level(at), 0.0);
        let l: Vec<f32> = (0..=15).map(|i| down.level(at + i * 10 * MS)).collect();
        assert!(l.windows(2).all(|w| w[0] < w[1]), "{l:?}");
        assert_eq!((l[15], down.level(at + 9000 * MS)), (1.0, 1.0));
        // evenly: in the first two thirds no 10 ms take a much larger share of the light than others
        let share = |w: &[f32]| (w[1] - w[0]) / (1.0 - w[0]);
        let s: Vec<f32> = l[..11].windows(2).map(share).collect();
        assert!(s.iter().all(|x| (0.14..0.28).contains(x)), "{s:?}");
        let up = down.lifted(at + 200 * MS, 220 * MS);
        assert_eq!((up.from, up.to, up.over), (1.0, 0.0, 220 * MS));
        assert_eq!(up.level(at + 420 * MS), 0.0);
        // no time at all: at once
        let cut = Fade {
            over: Duration::ZERO,
            ..down
        };
        assert_eq!(cut.level(at), 1.0);
    }

    #[test]
    fn lifted_half_way_it_goes_on_from_there_and_faster() {
        let at = Instant::now();
        let down = Fade {
            from: 0.0,
            to: 1.0,
            at,
            over: 100 * MS,
        };
        let up = down.lifted(at + 50 * MS, 200 * MS);
        assert!((0.7..0.85).contains(&up.from), "{}", up.from);
        assert!((140 * MS..170 * MS).contains(&up.over), "{:?}", up.over);
        assert_eq!(up.level(at + 50 * MS), up.from, "no jump");
        assert_eq!(down.lifted(at, 200 * MS).level(at), 0.0);
    }

    #[test]
    fn the_pixel_is_black_with_so_much_of_it() {
        assert_eq!(pixel(0.0), [0, 0, 0, 0]);
        assert_eq!(pixel(0.5), [0, 0, 0, 128]);
        assert_eq!(pixel(7.0), [0, 0, 0, 255]);
    }

    #[test]
    fn the_first_word_counts() {
        let c = Curtain {
            lift: Arc::default(),
            // SAFETY: as in `lower`
            wake: Arc::new(unsafe { OwnedFd::from_raw_fd(libc::eventfd(0, libc::EFD_CLOEXEC)) }),
        };
        let l = c.lift.clone();
        c.lift(200 * MS);
        assert_eq!(*l.lock().unwrap(), Some(200 * MS), "not what the drop says");
    }
}
