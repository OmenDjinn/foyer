//! The radial overlay's own Wayland surface (the guide's `crate::surface` is not touched): a wlr-layer-shell
//! surface on the Overlay layer with no anchor, so the compositor centres it on the output, as large as the menu
//! (`size` times the output's shorter side). It takes no keyboard (`KeyboardInteractivity::None`), has an EMPTY input
//! region set before the first commit, and the process binds no seat at all, so no pointer ever reaches it and
//! every click goes through to the game. The surface exists only while a menu is open: [`Surface::hide`]
//! destroys it, so nothing of ours is in the compositor while idle. Pixels come from the Slint software renderer
//! into wl_shm buffers; the pixel type, the window and the damage rectangles are the guide's, called not copied.
//! SPDX-License-Identifier: GPL-3.0-only

use crate::surface::{Bgra, Rect, copy_rects, region_rects};
use slint::platform::WindowEvent;
use slint::platform::software_renderer::MinimalSoftwareWindow;
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState, Region},
    delegate_compositor, delegate_layer, delegate_output, delegate_registry, delegate_shm,
    output::{OutputHandler, OutputState},
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    shell::{
        WaylandSurface,
        wlr_layer::{
            Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
            LayerSurfaceConfigure,
        },
    },
    shm::{
        Shm, ShmHandler,
        slot::{Buffer, SlotPool},
    },
};
use std::rc::Rc;
use std::time::{Duration, Instant};
use wayland_client::{
    Connection, EventQueue, QueueHandle,
    globals::registry_queue_init,
    protocol::{wl_output, wl_shm, wl_surface},
};

/// The layer-shell namespace (what a compositor rule can match on).
pub const NAMESPACE: &str = "lutris-console-radial";
/// How many wl_shm buffers take turns.
const BUFFERS: usize = 3;
/// How long a frame callback is waited for before the next frame goes out without it.
const FRAME_STALL: Duration = Duration::from_millis(250);
/// How long [`Surface::show`] waits for the compositor's configure.
const CONFIGURE_WAIT: Duration = Duration::from_secs(2);

/// The size in output pixels of a menu of `frac` of the output's shorter side (`w` x `h` logical).
pub fn side_for(frac: f32, w: i32, h: i32) -> u32 {
    let short = w.min(h).max(1) as f32;
    ((frac.clamp(0.1, 1.0) * short).round() as u32).clamp(48.min(short as u32), short as u32)
}

pub struct Surface {
    conn: Connection,
    queue: EventQueue<State>,
    state: State,
    layer_shell: LayerShell,
}

struct State {
    registry: RegistryState,
    outputs: OutputState,
    compositor: CompositorState,
    shm: Shm,
    pool: SlotPool,
    layer: Option<LayerSurface>,
    window: Rc<MinimalSoftwareWindow>,
    /// logical side of the surface and its buffer scale
    side: u32,
    scale: i32,
    configured: bool,
    /// the compositor took the surface away (the output went)
    closed: bool,
    frame_pending: bool,
    frame_sent: Option<Instant>,
    canvas: Vec<Bgra>,
    bufs: Vec<Buffer>,
    /// painted, not committed yet
    pending: Option<Rect>,
    /// frames committed (tests and the idle check read it)
    frames: u64,
}

impl Surface {
    /// Connect and bind what the surface needs. No surface yet, no seat. `window` is the Slint window the
    /// view draws in (the platform of this thread).
    pub fn connect(window: Rc<MinimalSoftwareWindow>) -> anyhow::Result<Surface> {
        let conn = Connection::connect_to_env()?;
        let (globals, mut queue) = registry_queue_init::<State>(&conn)?;
        let qh = queue.handle();
        let compositor = CompositorState::bind(&globals, &qh)?;
        let layer_shell = LayerShell::bind(&globals, &qh)?;
        let shm = Shm::bind(&globals, &qh)?;
        let pool = SlotPool::new(4096, &shm)?;
        let mut state = State {
            registry: RegistryState::new(&globals),
            outputs: OutputState::new(&globals, &qh),
            compositor,
            shm,
            pool,
            layer: None,
            window,
            side: 0,
            scale: 1,
            configured: false,
            closed: false,
            frame_pending: false,
            frame_sent: None,
            canvas: Vec::new(),
            bufs: Vec::new(),
            pending: None,
            frames: 0,
        };
        // the outputs' names and sizes arrive with this round trip
        queue.roundtrip(&mut state)?;
        Ok(Surface {
            conn,
            queue,
            state,
            layer_shell,
        })
    }

    /// The compositor took the surface away.
    pub fn was_closed(&self) -> bool {
        self.state.closed
    }

    /// The logical size of the output called `name`, else of the first output, with its scale.
    fn output_size(
        &self,
        name: Option<&str>,
    ) -> Option<(wl_output::WlOutput, (i32, i32), i32, bool)> {
        let st = &self.state.outputs;
        let items = st.outputs().filter_map(|o| {
            let info = st.info(&o)?;
            let scale = info.scale_factor.max(1);
            let size = info.logical_size.or_else(|| {
                info.modes
                    .iter()
                    .find(|m| m.current)
                    .map(|m| (m.dimensions.0 / scale, m.dimensions.1 / scale))
            });
            Some((o, size, scale, info.name.clone()))
        });
        pick_output(items, name)
    }

    /// Map the menu: a surface of `frac` of the shorter side of the output called `output` (the first output
    /// when it is not known or not found), centred. Returns once the compositor has configured it. A surface
    /// that is already up is taken down first.
    pub fn show(&mut self, output: Option<&str>, frac: f32) -> anyhow::Result<u32> {
        self.hide();
        let qh = self.queue.handle();
        let found = self.output_size(output);
        if output.is_some() && !found.as_ref().is_some_and(|f| f.3) {
            tracing::warn!("radial: output {output:?} not found, the compositor chooses");
        }
        let (wl_out, (ow, oh), scale) = match &found {
            Some((o, size, scale, hit)) => ((*hit).then_some(o.clone()), *size, *scale),
            None => (None, (1920, 1080), 1),
        };
        let side = side_for(frac, ow, oh);
        let state = &mut self.state;
        let surface = state.compositor.create_surface(&qh);
        let layer = self.layer_shell.create_layer_surface(
            &qh,
            surface,
            Layer::Overlay,
            Some(NAMESPACE),
            wl_out.as_ref(),
        );
        layer.set_anchor(Anchor::empty());
        layer.set_exclusive_zone(-1);
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        layer.set_size(side, side);
        // click-through: an empty input region, set before the first commit
        let region = Region::new(&state.compositor)?;
        layer
            .wl_surface()
            .set_input_region(Some(region.wl_region()));
        layer.wl_surface().set_buffer_scale(scale);
        layer.commit();
        drop(region);
        state.layer = Some(layer);
        state.scale = scale;
        state.side = side;
        state.configured = false;
        state.closed = false;
        let until = Instant::now() + CONFIGURE_WAIT;
        while !self.state.configured {
            if self.state.closed {
                self.hide();
                anyhow::bail!("the compositor closed the radial menu before showing it");
            }
            if Instant::now() >= until {
                self.hide();
                anyhow::bail!("the compositor did not configure the radial menu");
            }
            self.wait(&[], Some(Duration::from_millis(50)))?;
        }
        Ok(side)
    }

    /// Unmap: the surface is destroyed (a buffer-less commit would leave the role in the compositor).
    pub fn hide(&mut self) {
        let s = &mut self.state;
        if let Some(l) = s.layer.take() {
            let wl = l.wl_surface();
            wl.attach(None, 0, 0);
            wl.commit();
            drop(l);
        }
        s.configured = false;
        s.frame_pending = false;
        s.frame_sent = None;
        s.bufs.clear();
        s.pending = None;
        let _ = self.conn.flush();
    }

    /// Block until Wayland or one of `fds` has something, or `timeout` passes; dispatches Wayland events and
    /// returns the fds of `fds` that are readable.
    pub fn wait(&mut self, fds: &[i32], timeout: Option<Duration>) -> anyhow::Result<Vec<i32>> {
        self.queue.dispatch_pending(&mut self.state)?;
        self.conn.flush()?;
        let mut ready = Vec::new();
        let Some(guard) = self.queue.prepare_read() else {
            self.queue.dispatch_pending(&mut self.state)?;
            return Ok(ready);
        };
        use std::os::fd::AsRawFd;
        let mut p: Vec<libc::pollfd> = std::iter::once(guard.connection_fd().as_raw_fd())
            .chain(fds.iter().copied())
            .map(|fd| libc::pollfd {
                fd,
                events: libc::POLLIN,
                revents: 0,
            })
            .collect();
        // round up: a wake 0.4 ms early would spin
        let ms = timeout.map_or(-1, |d| {
            d.as_micros().div_ceil(1000).min(i32::MAX as u128) as i32
        });
        // SAFETY: p is a valid array of pollfd
        let n = unsafe { libc::poll(p.as_mut_ptr(), p.len() as _, ms) };
        if n > 0 && p[0].revents & libc::POLLIN != 0 {
            guard.read()?;
        } else {
            drop(guard);
        }
        if n > 0 {
            ready.extend(p[1..].iter().filter(|x| x.revents != 0).map(|x| x.fd));
        }
        self.queue.dispatch_pending(&mut self.state)?;
        Ok(ready)
    }

    /// Paint what Slint wants painted and commit it, when the compositor is ready for a frame.
    pub fn draw(&mut self) {
        let qh = self.queue.handle();
        self.state.draw(&qh);
        let _ = self.conn.flush();
    }

    /// Painted but not committed (no free buffer, or the last frame is not answered): look again soon.
    pub fn needs_flush(&self) -> bool {
        self.state.pending.is_some()
    }

    /// When a frame callback that did not come stops holding the next frame back.
    pub fn stall_at(&self) -> Option<Instant> {
        self.state
            .frame_pending
            .then(|| self.state.frame_sent.map(|t| t + FRAME_STALL))
            .flatten()
    }
}

impl State {
    fn waiting(&self) -> bool {
        self.frame_pending && self.frame_sent.is_none_or(|t| t.elapsed() < FRAME_STALL)
    }

    fn draw(&mut self, qh: &QueueHandle<State>) {
        if self.layer.is_none() || !self.configured || self.side == 0 || self.waiting() {
            return;
        }
        let w = (self.side * self.scale as u32) as usize;
        if self.pending.is_none() {
            let State {
                window,
                canvas,
                pending,
                ..
            } = self;
            window.draw_if_needed(|renderer| {
                let region = renderer.render(canvas, w);
                *pending = region_rects(&region).into_iter().reduce(|a, b| {
                    let (x0, y0) = (a.x.min(b.x), a.y.min(b.y));
                    let (x1, y1) = ((a.x + a.w).max(b.x + b.w), (a.y + a.h).max(b.y + b.h));
                    Rect {
                        x: x0,
                        y: y0,
                        w: x1 - x0,
                        h: y1 - y0,
                    }
                });
            });
        }
        if self.pending.is_some() {
            self.flush(qh);
        }
    }

    /// Copy the whole canvas into a free buffer (it is small) and show it.
    fn flush(&mut self, qh: &QueueHandle<State>) {
        let px = (self.side * self.scale as u32) as i32;
        let State {
            pool,
            bufs,
            canvas,
            layer,
            pending,
            frame_pending,
            frame_sent,
            frames,
            ..
        } = self;
        let Some(layer) = layer.as_ref() else { return };
        let mut at = (0..bufs.len()).find(|i| bufs[*i].canvas(pool).is_some());
        if at.is_none() && bufs.len() < BUFFERS {
            match pool.create_buffer(px, px, px * 4, wl_shm::Format::Argb8888) {
                Ok((b, _)) => {
                    bufs.push(b);
                    at = Some(bufs.len() - 1);
                }
                Err(e) => {
                    tracing::error!("radial: no shm buffer: {e}");
                    return;
                }
            }
        }
        let Some(i) = at else { return };
        let full = Rect {
            x: 0,
            y: 0,
            w: px,
            h: px,
        };
        if let Some(dst) = bufs[i].canvas(pool) {
            copy_rects(canvas, dst, px, px, &[full]);
        }
        let s = layer.wl_surface();
        if let Some(r) = pending.take() {
            s.damage_buffer(r.x, r.y, r.w, r.h);
        }
        s.frame(qh, s.clone());
        if bufs[i].attach_to(s).is_ok() {
            layer.commit();
            *frame_pending = true;
            *frame_sent = Some(Instant::now());
            *frames += 1;
        }
    }

    fn resize(&mut self, side: u32) {
        let px = (side * self.scale as u32) as usize;
        self.side = side;
        self.bufs.clear();
        self.pending = None;
        self.canvas = vec![Bgra::default(); px * px];
        self.window.dispatch_event(WindowEvent::ScaleFactorChanged {
            scale_factor: self.scale as f32,
        });
        self.window
            .set_size(slint::PhysicalSize::new(px as u32, px as u32));
        self.window.request_redraw();
    }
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
        self.frame_pending = false;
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

impl OutputHandler for State {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

impl LayerShellHandler for State {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface) {
        if Some(layer) == self.layer.as_ref() {
            self.closed = true;
        }
    }
    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        layer: &LayerSurface,
        c: LayerSurfaceConfigure,
        _: u32,
    ) {
        if Some(layer) != self.layer.as_ref() {
            return;
        }
        // the compositor may give another size than asked (a square that fits); the view follows it
        let side = if c.new_size.0 > 0 {
            c.new_size.0
        } else {
            self.side
        };
        self.resize(side.max(1));
        self.configured = true;
    }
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

delegate_compositor!(State);
delegate_output!(State);
/// The output called `name` (hit = true), else the first one. An output without a known size (just announced,
/// or switched off) is skipped, it never hides the ones after it.
fn pick_output<T>(
    items: impl IntoIterator<Item = (T, Option<(i32, i32)>, i32, Option<String>)>,
    name: Option<&str>,
) -> Option<(T, (i32, i32), i32, bool)> {
    let mut first = None;
    for (o, size, scale, oname) in items {
        let Some(size) = size else { continue };
        let hit = name.is_some() && oname.as_deref() == name;
        let got = (o, size, scale, hit);
        if hit {
            return Some(got);
        }
        first.get_or_insert(got);
    }
    first
}

delegate_shm!(State);
delegate_layer!(State);
delegate_registry!(State);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_side_is_a_fraction_of_the_shorter_side() {
        assert_eq!(side_for(0.4, 1920, 1080), 432);
        assert_eq!(side_for(0.4, 1080, 1920), 432);
        assert_eq!(side_for(0.5, 2560, 1440), 720);
        assert_eq!(side_for(1.0, 1920, 1080), 1080);
        // out of range fractions are held in range, a tiny output still gets a surface
        assert_eq!(side_for(7.0, 1920, 1080), 1080);
        assert_eq!(side_for(0.0, 1920, 1080), 108);
        assert_eq!(side_for(0.4, 0, 0), 1);
        assert!(side_for(0.4, 100, 100) >= 40);
    }

    #[test]
    fn an_output_without_a_size_does_not_hide_the_named_one() {
        let outs = vec![
            ("a", None, 1, Some("HDMI-1".to_string())),
            ("b", Some((1920, 1080)), 1, Some("DP-2".to_string())),
            ("c", Some((2560, 1440)), 1, Some("DP-1".to_string())),
        ];
        let got = pick_output(outs.clone(), Some("DP-1")).unwrap();
        assert_eq!((got.0, got.1, got.3), ("c", (2560, 1440), true));
        // not found: the first one that has a size
        let got = pick_output(outs.clone(), Some("nope")).unwrap();
        assert_eq!((got.0, got.3), ("b", false));
        assert!(pick_output(vec![("a", None, 1, None)], None).is_none());
    }
}
