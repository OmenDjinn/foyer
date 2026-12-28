//! The overlay's surface: a wlr-layer-shell surface on the Overlay layer (the one layer KWin draws
//! above a fullscreen game), anchored to every edge of one output, with no keyboard focus so the game
//! keeps it (Wine games minimise when they lose it). Slint's software renderer draws into wl_shm;
//! plain sRGB, which KWin shows at the SDR white level when the output is in HDR.
//!
//! The renderer keeps its picture in one canvas (`RepaintBufferType::ReusedBuffer`: it paints only
//! what changed) and only the damaged rectangles go to a wl_shm buffer. Up to [`BUFFERS`] buffers
//! take turns, so each remembers what it lacks ([`Tracker`]); a buffer the compositor still holds is
//! never written to. Pixels no item draws stay transparent. Connecting and showing are apart: a
//! waiting overlay is connected but has no surface.

use slint::platform::software_renderer::{
    MinimalSoftwareWindow, PhysicalRegion, PremultipliedRgbaColor, RepaintBufferType, TargetPixel,
};
use slint::platform::{PointerEventButton, WindowAdapter, WindowEvent};
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState, Region},
    delegate_compositor, delegate_layer, delegate_output, delegate_pointer, delegate_registry,
    delegate_seat, delegate_shm,
    output::{OutputHandler, OutputState},
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{
        Capability, SeatHandler, SeatState,
        pointer::{PointerEvent, PointerEventKind, PointerHandler},
    },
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
use wayland_client::{
    Connection, EventQueue, QueueHandle,
    globals::registry_queue_init,
    protocol::{wl_output, wl_pointer, wl_seat, wl_shm, wl_surface},
};

/// One pixel of a wl_shm ARGB8888 buffer (little endian: B, G, R, A), premultiplied.
#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(crate) struct Bgra {
    pub b: u8,
    pub g: u8,
    pub r: u8,
    pub a: u8,
}

impl TargetPixel for Bgra {
    fn blend(&mut self, c: PremultipliedRgbaColor) {
        let k = (u8::MAX - c.alpha) as u16;
        self.r = (self.r as u16 * k / 255) as u8 + c.red;
        self.g = (self.g as u16 * k / 255) as u8 + c.green;
        self.b = (self.b as u16 * k / 255) as u8 + c.blue;
        self.a = (self.a as u16 * k / 255) as u8 + c.alpha;
    }
    fn from_rgb(r: u8, g: u8, b: u8) -> Self {
        Bgra { b, g, r, a: 255 }
    }
    fn background() -> Self {
        Bgra {
            b: 0,
            g: 0,
            r: 0,
            a: 0,
        }
    }
}

/// The Slint platform of the overlay process: one window, drawn by us.
pub(crate) struct Platform {
    window: Rc<MinimalSoftwareWindow>,
    start: std::time::Instant,
}

impl slint::platform::Platform for Platform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.window.clone())
    }
    fn duration_since_start(&self) -> std::time::Duration {
        self.start.elapsed()
    }
}

/// Make the window and set it as the platform of this thread (once per thread).
pub(crate) fn install_platform() -> anyhow::Result<Rc<MinimalSoftwareWindow>> {
    // the renderer paints into one canvas that lives on, and says what it changed
    let window = MinimalSoftwareWindow::new(RepaintBufferType::ReusedBuffer);
    slint::platform::set_platform(Box::new(Platform {
        window: window.clone(),
        start: std::time::Instant::now(),
    }))
    .map_err(|e| anyhow::anyhow!("slint platform: {e}"))?;
    Ok(window)
}

/// A rectangle of the buffer, in pixels.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    fn union(self, o: Rect) -> Rect {
        let (x0, y0) = (self.x.min(o.x), self.y.min(o.y));
        let (x1, y1) = (
            (self.x + self.w).max(o.x + o.w),
            (self.y + self.h).max(o.y + o.h),
        );
        Rect {
            x: x0,
            y: y0,
            w: x1 - x0,
            h: y1 - y0,
        }
    }

    /// Inside `0..w` x `0..h`; `None` when nothing is left.
    fn clip(self, w: i32, h: i32) -> Option<Rect> {
        let (x0, y0) = (self.x.max(0), self.y.max(0));
        let (x1, y1) = ((self.x + self.w).min(w), (self.y + self.h).min(h));
        (x1 > x0 && y1 > y0).then_some(Rect {
            x: x0,
            y: y0,
            w: x1 - x0,
            h: y1 - y0,
        })
    }
}

/// The rectangles of what the renderer painted.
pub(crate) fn region_rects(r: &PhysicalRegion) -> Vec<Rect> {
    r.iter()
        .map(|(p, s)| Rect {
            x: p.x,
            y: p.y,
            w: s.width as i32,
            h: s.height as i32,
        })
        .collect()
}

/// More rectangles than this are kept as their bounding box.
const MAX_RECTS: usize = 8;

fn add_rect(list: &mut Vec<Rect>, r: Rect) {
    list.push(r);
    if list.len() > MAX_RECTS {
        let all = list.iter().copied().reduce(Rect::union).unwrap_or(r);
        list.clear();
        list.push(all);
    }
}

/// What each wl_shm buffer lacks: a buffer written two frames ago does not have the last frame.
#[derive(Default)]
pub(crate) struct Tracker {
    stale: Vec<Vec<Rect>>,
}

impl Tracker {
    /// A new buffer lacks everything.
    pub fn new_buffer(&mut self, full: Rect) -> usize {
        self.stale.push(vec![full]);
        self.stale.len() - 1
    }

    /// The frame changed these rectangles: every buffer lacks them now.
    pub fn damage(&mut self, rects: &[Rect]) {
        for s in &mut self.stale {
            for r in rects {
                add_rect(s, *r);
            }
        }
    }

    /// The rectangles buffer `i` must be given before it is shown; it lacks nothing afterwards.
    pub fn take(&mut self, i: usize) -> Vec<Rect> {
        std::mem::take(&mut self.stale[i])
    }

    pub fn clear(&mut self) {
        self.stale.clear();
    }
}

/// Copy the rectangles from the canvas to a buffer of the same size (pixels of `w` per row).
pub(crate) fn copy_rects(src: &[Bgra], dst: &mut [u8], w: i32, h: i32, rects: &[Rect]) {
    // SAFETY: Bgra is four u8 (align 1, no padding)
    let src = unsafe { std::slice::from_raw_parts(src.as_ptr().cast::<u8>(), src.len() * 4) };
    for r in rects.iter().filter_map(|r| r.clip(w, h)) {
        let n = r.w as usize * 4;
        for row in r.y..r.y + r.h {
            let o = (row as usize * w as usize + r.x as usize) * 4;
            dst[o..o + n].copy_from_slice(&src[o..o + n]);
        }
    }
}

/// How many wl_shm buffers take turns.
const BUFFERS: usize = 3;

/// The Wayland side: connection, layer surface, pointer, shm.
pub struct Surface {
    pub conn: Connection,
    pub queue: EventQueue<State>,
    pub state: State,
    layer_shell: LayerShell,
}

pub struct State {
    registry: RegistryState,
    seat: SeatState,
    outputs: OutputState,
    compositor: CompositorState,
    shm: Shm,
    pool: SlotPool,
    layer: Option<LayerSurface>,
    pointer: Option<wl_pointer::WlPointer>,
    pub window: Rc<MinimalSoftwareWindow>,
    width: u32,
    height: u32,
    scale: i32,
    pub configured: bool,
    frame_pending: bool,
    /// when the frame that is pending was sent
    frame_sent: Option<std::time::Instant>,
    hidden: bool,
    pub closed: bool,
    /// what the renderer keeps: the whole picture
    canvas: Vec<Bgra>,
    bufs: Vec<Buffer>,
    tracker: Tracker,
    /// painted, not on the way to the compositor yet
    pending: Vec<Rect>,
    /// how many frames were sent (the idle test reads it)
    pub frames: u64,
}

impl Surface {
    /// Connect and install the Slint platform; no surface yet (see [`Surface::show`]).
    pub fn connect() -> anyhow::Result<Surface> {
        let conn = Connection::connect_to_env()?;
        let (globals, mut queue) = registry_queue_init::<State>(&conn)?;
        let qh = queue.handle();
        let compositor = CompositorState::bind(&globals, &qh)?;
        let layer_shell = LayerShell::bind(&globals, &qh)?;
        let shm = Shm::bind(&globals, &qh)?;
        let registry = RegistryState::new(&globals);
        let seat = SeatState::new(&globals, &qh);
        let outputs = OutputState::new(&globals, &qh);
        let window = install_platform()?;
        let pool = SlotPool::new(4096, &shm)?;
        let mut state = State {
            registry,
            seat,
            outputs,
            compositor,
            shm,
            pool,
            layer: None,
            pointer: None,
            window,
            width: 0,
            height: 0,
            scale: 1,
            configured: false,
            frame_pending: false,
            frame_sent: None,
            hidden: false,
            closed: false,
            canvas: Vec::new(),
            bufs: Vec::new(),
            tracker: Tracker::default(),
            pending: Vec::new(),
            frames: 0,
        };
        // the outputs' names arrive with this round trip
        queue.roundtrip(&mut state)?;
        Ok(Surface {
            conn,
            queue,
            state,
            layer_shell,
        })
    }

    /// Make the surface on `output` (by name; the compositor's choice when `None` or not found).
    /// Returns once it has its size.
    pub fn show(&mut self, output: Option<&str>) -> anyhow::Result<()> {
        let qh = self.queue.handle();
        let state = &mut self.state;
        let (wl_out, scale) = match output {
            Some(name) => state
                .outputs
                .outputs()
                .find_map(|o| {
                    let info = state.outputs.info(&o)?;
                    (info.name.as_deref() == Some(name)).then_some((o, info.scale_factor))
                })
                .map_or((None, 1), |(o, s)| (Some(o), s)),
            None => (None, 1),
        };
        if output.is_some() && wl_out.is_none() {
            tracing::warn!("overlay: output {output:?} not found, the compositor chooses");
        }
        let layer = self.layer_shell.create_layer_surface(
            &qh,
            state.compositor.create_surface(&qh),
            Layer::Overlay,
            Some(NAMESPACE),
            wl_out.as_ref(),
        );
        layer.set_anchor(Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
        layer.set_exclusive_zone(-1);
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        layer.set_size(0, 0);
        let scale = scale.max(1);
        layer.wl_surface().set_buffer_scale(scale);
        layer.commit();
        state.layer = Some(layer);
        // shown again after a close at another scale: the picture of the old one does not fit
        if scale != state.scale {
            state.width = 0;
            state.height = 0;
        }
        state.scale = scale;
        state.hidden = false;
        while !self.state.configured {
            if self.state.closed {
                anyhow::bail!("the compositor closed the overlay before showing it");
            }
            self.queue.blocking_dispatch(&mut self.state)?;
        }
        Ok(())
    }

    /// The window's size in pixels (what the renderer draws), once shown.
    pub fn size(&self) -> (u32, u32) {
        (
            self.state.width * self.state.scale as u32,
            self.state.height * self.state.scale as u32,
        )
    }

    /// Block until Wayland or one of `fds` has something, or `timeout` passes. Dispatches Wayland
    /// events; returns the fds of `fds` that are readable.
    pub fn wait(
        &mut self,
        fds: &[i32],
        timeout: Option<std::time::Duration>,
    ) -> anyhow::Result<Vec<i32>> {
        self.queue.dispatch_pending(&mut self.state)?;
        self.conn.flush()?;
        let mut ready = Vec::new();
        let guard = match self.queue.prepare_read() {
            Some(g) => g,
            None => {
                self.queue.dispatch_pending(&mut self.state)?;
                return Ok(ready);
            }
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
        let ms = timeout.map_or(-1, |d| {
            // round up: a wake 0.4 ms early would spin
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

    /// Draw if Slint wants to and the compositor is ready for a frame; true when something was painted.
    pub fn draw(&mut self) -> bool {
        let qh = self.queue.handle();
        let painted = self.state.draw(&qh);
        let _ = self.conn.flush();
        painted
    }

    /// Whether a frame is on its way to the compositor (drawing again waits for it).
    pub fn frame_pending(&self) -> bool {
        self.state.waiting()
    }

    /// When a frame callback that did not come stops holding the next frame back (a game in full screen may never send
    /// it): the animation then goes on, and a half-open panel is not left standing.
    pub fn stall_at(&self) -> Option<std::time::Instant> {
        self.state
            .frame_pending
            .then(|| self.state.frame_sent.map(|t| t + FRAME_STALL))
            .flatten()
    }

    /// Something is painted and no buffer was free to take it: try again soon.
    pub fn needs_flush(&self) -> bool {
        !self.state.pending.is_empty() && !self.state.waiting()
    }

    /// Let the pointer through the shown surface to what is under it (a notice that only shows):
    /// an empty input region. A new [`show`](Self::show) takes clicks again.
    pub fn pass_clicks(&mut self) {
        let Some(l) = &self.state.layer else { return };
        match Region::new(&self.state.compositor) {
            Ok(r) => {
                l.wl_surface().set_input_region(Some(r.wl_region()));
                l.wl_surface().commit();
            }
            Err(e) => tracing::warn!("overlay: no input region ({e}), the notice takes clicks"),
        }
        let _ = self.conn.flush();
    }

    /// Take the surface away, so a later [`show`](Self::show) makes a new one (the standby
    /// overlay after a notice). The renderer's picture stays: Slint paints only what changes, so
    /// the new surface is given all of it in its first frame. (Another size on the next show
    /// starts a new picture anyway.)
    pub fn close(&mut self) {
        let s = &mut self.state;
        s.layer = None;
        s.configured = false;
        s.bufs.clear();
        s.tracker.clear();
        s.pending.clear();
        let (w, h) = (
            (s.width * s.scale as u32) as i32,
            (s.height * s.scale as u32) as i32,
        );
        if w > 0 && h > 0 {
            s.pending.push(Rect { x: 0, y: 0, w, h });
        }
        s.frame_pending = false;
        s.frame_sent = None;
        s.hidden = false;
        let _ = self.conn.flush();
    }

    /// Take the surface off the screen at once (the process may live on, e.g. while a quit finishes).
    pub fn hide(&mut self) {
        self.state.hidden = true;
        if let Some(l) = &self.state.layer {
            let s = l.wl_surface();
            s.attach(None, 0, 0);
            s.commit();
        }
        let _ = self.conn.flush();
    }
}

/// The layer surface's namespace. KWin takes the window's type from it, and any name it does not know is a normal
/// window: its Scale effect then grew the whole overlay from 80 % of the screen, with the game bright around the
/// edges. No effect animates a "utility" window, so the overlay is as big as the screen from its first frame and only
/// the theme moves. Its place above the game comes from the layer, not from the type.
const NAMESPACE: &str = "utility";

/// How long a frame callback is waited for before the next frame goes out without it.
const FRAME_STALL: std::time::Duration = std::time::Duration::from_millis(250);

impl State {
    /// A frame is on its way to the compositor and has not been answered for less than `FRAME_STALL`.
    fn waiting(&self) -> bool {
        self.frame_pending && self.frame_sent.is_none_or(|t| t.elapsed() < FRAME_STALL)
    }

    fn draw(&mut self, qh: &QueueHandle<State>) -> bool {
        if self.layer.is_none()
            || self.hidden
            || !self.configured
            || self.width == 0
            || self.waiting()
        {
            return false;
        }
        let mut painted = false;
        let w = (self.width * self.scale as u32) as usize;
        if self.pending.is_empty() {
            let State {
                window,
                canvas,
                tracker,
                pending,
                ..
            } = self;
            window.draw_if_needed(|renderer| {
                painted = true;
                let region = renderer.render(canvas, w);
                let rects = region_rects(&region);
                tracker.damage(&rects);
                for r in rects {
                    add_rect(pending, r);
                }
            });
        }
        if !self.pending.is_empty() {
            self.flush(qh);
        }
        painted
    }

    /// Give a free buffer what it lacks and show it. When the compositor holds all of them, what
    /// was painted waits in `pending`.
    fn flush(&mut self, qh: &QueueHandle<State>) {
        let (w, h) = (
            (self.width * self.scale as u32) as i32,
            (self.height * self.scale as u32) as i32,
        );
        let State {
            pool,
            bufs,
            tracker,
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
            match pool.create_buffer(w, h, w * 4, wl_shm::Format::Argb8888) {
                Ok((b, _)) => {
                    bufs.push(b);
                    let i = tracker.new_buffer(Rect { x: 0, y: 0, w, h });
                    debug_assert_eq!(i, bufs.len() - 1);
                    at = Some(i);
                }
                Err(e) => {
                    tracing::error!("overlay: no shm buffer: {e}");
                    return;
                }
            }
        }
        let Some(i) = at else { return };
        let rects = tracker.take(i);
        if let Some(dst) = bufs[i].canvas(pool) {
            copy_rects(canvas, dst, w, h, &rects);
        }
        let s = layer.wl_surface();
        for r in pending.drain(..) {
            if let Some(r) = r.clip(w, h) {
                s.damage_buffer(r.x, r.y, r.w, r.h);
            }
        }
        s.frame(qh, s.clone());
        if bufs[i].attach_to(s).is_ok() {
            layer.commit();
            *frame_pending = true;
            *frame_sent = Some(std::time::Instant::now());
            *frames += 1;
        }
    }

    fn resize(&mut self, w: u32, h: u32) {
        if (w, h) == (self.width, self.height) {
            return;
        }
        self.width = w;
        self.height = h;
        let (pw, ph) = (w * self.scale as u32, h * self.scale as u32);
        // new size: new buffers and a canvas of transparent pixels; the renderer paints it all
        self.bufs.clear();
        self.tracker.clear();
        self.pending.clear();
        self.canvas = vec![Bgra::default(); pw as usize * ph as usize];
        self.window.dispatch_event(WindowEvent::ScaleFactorChanged {
            scale_factor: self.scale as f32,
        });
        self.window.set_size(slint::PhysicalSize::new(pw, ph));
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
        self.resize(c.new_size.0.max(1), c.new_size.1.max(1));
        self.configured = true;
    }
}

impl SeatHandler for State {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seat
    }
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
    fn new_capability(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        seat: wl_seat::WlSeat,
        c: Capability,
    ) {
        if c == Capability::Pointer && self.pointer.is_none() {
            self.pointer = self.seat.get_pointer(qh, &seat).ok();
        }
    }
    fn remove_capability(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: wl_seat::WlSeat,
        c: Capability,
    ) {
        if c == Capability::Pointer
            && let Some(p) = self.pointer.take()
        {
            p.release();
        }
    }
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

impl PointerHandler for State {
    fn pointer_frame(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_pointer::WlPointer,
        events: &[PointerEvent],
    ) {
        for e in events {
            if self.layer.as_ref().map(|l| l.wl_surface()) != Some(&e.surface) {
                continue;
            }
            let position = slint::LogicalPosition::new(e.position.0 as f32, e.position.1 as f32);
            let ev = match e.kind {
                PointerEventKind::Enter { .. } | PointerEventKind::Motion { .. } => {
                    WindowEvent::PointerMoved { position }
                }
                PointerEventKind::Leave { .. } => WindowEvent::PointerExited,
                PointerEventKind::Press { button: 0x110, .. } => WindowEvent::PointerPressed {
                    position,
                    button: PointerEventButton::Left,
                },
                PointerEventKind::Release { button: 0x110, .. } => WindowEvent::PointerReleased {
                    position,
                    button: PointerEventButton::Left,
                },
                _ => continue,
            };
            self.window.dispatch_event(ev);
        }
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
    registry_handlers![OutputState, SeatState];
}

delegate_compositor!(State);
delegate_output!(State);
delegate_shm!(State);
delegate_seat!(State);
delegate_pointer!(State);
delegate_layer!(State);
delegate_registry!(State);

#[cfg(test)]
mod tests {
    use super::*;

    fn r(x: i32, y: i32, w: i32, h: i32) -> Rect {
        Rect { x, y, w, h }
    }

    #[test]
    fn rect_union_and_clip() {
        assert_eq!(r(0, 0, 10, 10).union(r(20, 5, 10, 10)), r(0, 0, 30, 15));
        assert_eq!(r(-5, -5, 10, 10).clip(100, 100), Some(r(0, 0, 5, 5)));
        assert_eq!(r(95, 95, 10, 10).clip(100, 100), Some(r(95, 95, 5, 5)));
        assert_eq!(r(200, 0, 10, 10).clip(100, 100), None);
    }

    #[test]
    fn a_new_buffer_lacks_everything_then_only_the_damage() {
        let full = r(0, 0, 100, 100);
        let mut t = Tracker::default();
        let a = t.new_buffer(full);
        assert_eq!(t.take(a), vec![full]);
        assert!(t.take(a).is_empty());
        let b = t.new_buffer(full);
        t.damage(&[r(1, 1, 2, 2)]);
        // a lacks the damage; b lacks everything plus the damage
        assert_eq!(t.take(a), vec![r(1, 1, 2, 2)]);
        assert_eq!(t.take(b).len(), 2);
        // a frame shown on b: a still lacks it, b does not
        t.damage(&[r(5, 5, 1, 1)]);
        assert_eq!(t.take(b), vec![r(5, 5, 1, 1)]);
        assert_eq!(t.take(a), vec![r(5, 5, 1, 1)]);
    }

    #[test]
    fn too_many_rects_become_their_bounding_box() {
        let mut t = Tracker::default();
        let a = t.new_buffer(r(0, 0, 1, 1));
        t.take(a);
        let many: Vec<Rect> = (0..20).map(|i| r(i * 10, 0, 5, 5)).collect();
        t.damage(&many);
        let got = t.take(a);
        assert!(got.len() <= MAX_RECTS);
        let (x0, x1) = (
            got.iter().map(|g| g.x).min().unwrap(),
            got.iter().map(|g| g.x + g.w).max().unwrap(),
        );
        assert!(x0 == 0 && x1 >= 195, "everything stays covered");
    }

    #[test]
    fn copy_rects_copies_only_the_rectangles() {
        let (w, h) = (8, 4);
        let src: Vec<Bgra> = (0..w * h)
            .map(|i| Bgra {
                b: i as u8 + 1,
                g: 1,
                r: 1,
                a: 1,
            })
            .collect();
        let mut dst = vec![0u8; (w * h * 4) as usize];
        copy_rects(&src, &mut dst, w, h, &[r(2, 1, 3, 2), r(-4, 3, 6, 5)]);
        for y in 0..h {
            for x in 0..w {
                let inside =
                    (2..5).contains(&x) && (1..3).contains(&y) || (0..2).contains(&x) && y == 3;
                let v = dst[((y * w + x) * 4) as usize];
                assert_eq!(v != 0, inside, "pixel {x},{y}");
            }
        }
    }
}
