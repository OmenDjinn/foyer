//! Is the screen that shows the console off or locked? (phase 6a, spec 3.5 "Idle"; gaps #30)
//!
//! The screens are off when the output that shows the window
//! * reports a DPMS mode other than On (KWin's `org_kde_kwin_dpms`, read through `wayland-client` and
//!   `wayland-protocols-plasma`),
//! * is gone, or was replaced by an output with a single 640x480 mode (the NVIDIA placeholder that
//!   appears when a monitor is switched off),
//! * or the lock screen is up (`org.freedesktop.ScreenSaver.GetActive` and `ActiveChanged`).
//!
//! It only reads: it never sets a DPMS mode, never changes an output and never runs `kscreen-doctor`
//! (whose exit code says nothing about success). [`FileScreens`] is the fake: `LCO_SCREENS_FAKE=<file>`
//! holding `on` or `off`.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Env var: use the fake source with this file (`on` or `off`).
pub const ENV_SCREENS_FAKE: &str = "LCO_SCREENS_FAKE";

/// Called with the new answer (true: off) when it changes, from the source's own thread.
pub type OnChange = Arc<dyn Fn(bool) + Send + Sync>;

/// A screens-off source.
pub trait ScreensOff: Send + Sync {
    /// True when the screen that shows the window is off or locked.
    fn off(&self) -> bool;
    /// The output (wl_output name, e.g. `DP-1`) that shows the window; `None` when unknown.
    fn set_window_output(&self, name: Option<String>);
}

/// A DPMS mode of `org_kde_kwin_dpms`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dpms {
    /// 0
    On,
    /// 1
    Standby,
    /// 2
    Suspend,
    /// 3
    Off,
}

impl Dpms {
    /// From the protocol's value (unknown values count as On: never "off" on a guess).
    pub fn from_raw(v: u32) -> Dpms {
        match v {
            1 => Dpms::Standby,
            2 => Dpms::Suspend,
            3 => Dpms::Off,
            _ => Dpms::On,
        }
    }
}

/// An output event, in the order the compositor sends them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutputEvent {
    /// A wl_output global appeared (its registry name).
    Added(u32),
    /// Its name (`wl_output.name`, version 4).
    Name(u32, String),
    /// One of its modes.
    Mode(u32, i32, i32),
    /// Its DPMS mode.
    Dpms(u32, Dpms),
    /// The global was removed.
    Removed(u32),
    /// The first round trip is done: from now on a missing output is really gone.
    Synced,
}

#[derive(Debug, Default, Clone)]
struct Out {
    name: Option<String>,
    modes: Vec<(i32, i32)>,
    dpms: Option<Dpms>,
}

/// What is known of the outputs.
#[derive(Debug, Default, Clone)]
pub struct Outputs {
    map: BTreeMap<u32, Out>,
    synced: bool,
}

/// The NVIDIA placeholder's only mode.
pub const PLACEHOLDER: (i32, i32) = (640, 480);

impl Outputs {
    /// Apply one event.
    pub fn apply(&mut self, e: OutputEvent) {
        match e {
            OutputEvent::Added(id) => {
                self.map.insert(id, Out::default());
            }
            OutputEvent::Name(id, n) => self.map.entry(id).or_default().name = Some(n),
            OutputEvent::Mode(id, w, h) => {
                let o = self.map.entry(id).or_default();
                if !o.modes.contains(&(w, h)) {
                    o.modes.push((w, h));
                }
            }
            OutputEvent::Dpms(id, d) => self.map.entry(id).or_default().dpms = Some(d),
            OutputEvent::Removed(id) => {
                self.map.remove(&id);
            }
            OutputEvent::Synced => self.synced = true,
        }
    }

    fn out_off(o: &Out) -> bool {
        o.modes == [PLACEHOLDER] || o.dpms.is_some_and(|d| d != Dpms::On)
    }

    /// Is the output named `window` off? Gone (after the first round trip), the placeholder, or a DPMS
    /// mode other than On. With no name, off when every output is off (or none is left). Other
    /// outputs never change the answer for a named one.
    pub fn off(&self, window: Option<&str>) -> bool {
        if !self.synced {
            return false;
        }
        match window {
            Some(n) => {
                // the newest global of that name (a replacement output gets a new registry name)
                match self
                    .map
                    .iter()
                    .rev()
                    .find(|(_, o)| o.name.as_deref() == Some(n))
                {
                    Some((_, o)) => Self::out_off(o),
                    None => true,
                }
            }
            None => self.map.values().all(Self::out_off),
        }
    }
}

// ---- the fake --------------------------------------------------------------------------------

/// The fake source: a file that holds `on` or `off`, read every 250 ms on its own thread.
pub struct FileScreens {
    off: Arc<AtomicBool>,
}

fn read_off(p: &std::path::Path) -> bool {
    std::fs::read_to_string(p).is_ok_and(|t| t.trim() == "off")
}

impl FileScreens {
    /// Watch `path`; `on_change` is called when the answer changes.
    pub fn start(path: std::path::PathBuf, on_change: OnChange) -> Arc<FileScreens> {
        let off = Arc::new(AtomicBool::new(read_off(&path)));
        let me = Arc::new(FileScreens { off: off.clone() });
        let weak = Arc::downgrade(&me);
        let _ = std::thread::Builder::new()
            .name("lco-screens-fake".into())
            .spawn(move || {
                while weak.upgrade().is_some() {
                    std::thread::sleep(Duration::from_millis(250));
                    let now = read_off(&path);
                    if off.swap(now, Ordering::SeqCst) != now {
                        on_change(now);
                    }
                }
            });
        me
    }
}

impl ScreensOff for FileScreens {
    fn off(&self) -> bool {
        self.off.load(Ordering::SeqCst)
    }
    fn set_window_output(&self, _name: Option<String>) {}
}

/// A source that is always "on" (tests and runs without a session).
pub struct NeverOff;
impl ScreensOff for NeverOff {
    fn off(&self) -> bool {
        false
    }
    fn set_window_output(&self, _name: Option<String>) {}
}

// ---- the real source -------------------------------------------------------------------------

/// The KDE source: DPMS and outputs from Wayland, the lock screen from D-Bus.
pub struct KdeScreens {
    outputs: Arc<Mutex<Outputs>>,
    window: Mutex<Option<String>>,
    locked: Arc<AtomicBool>,
    last: AtomicBool,
    on_change: OnChange,
}

impl KdeScreens {
    /// Start both watches (each on its own thread or task). A watch that cannot start leaves its part
    /// "on": the console is never idled on a guess.
    pub fn start(window: Option<String>, on_change: OnChange) -> Arc<KdeScreens> {
        let me = Arc::new(KdeScreens {
            outputs: Arc::new(Mutex::new(Outputs::default())),
            window: Mutex::new(window),
            locked: Arc::new(AtomicBool::new(false)),
            last: AtomicBool::new(false),
            on_change,
        });
        let w = Arc::downgrade(&me);
        let poke: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            if let Some(m) = w.upgrade() {
                m.recheck();
            }
        });
        wayland::spawn(me.outputs.clone(), poke.clone());
        watch_lock(None, me.locked.clone(), poke);
        me
    }

    fn recheck(&self) {
        let now = self.off();
        if self.last.swap(now, Ordering::SeqCst) != now {
            (self.on_change)(now);
        }
    }
}

impl ScreensOff for KdeScreens {
    fn off(&self) -> bool {
        let w = self.window.lock().unwrap().clone();
        self.locked.load(Ordering::SeqCst) || self.outputs.lock().unwrap().off(w.as_deref())
    }
    fn set_window_output(&self, name: Option<String>) {
        *self.window.lock().unwrap() = name;
        self.recheck();
    }
}

/// The source this process uses: the fake file when `LCO_SCREENS_FAKE` is set, nothing when desktop
/// fakes are required (test mode, sandbox) without it, else the KDE source.
pub fn start(window: Option<String>, on_change: OnChange) -> Arc<dyn ScreensOff> {
    start_with(&|k| std::env::var(k).ok(), window, on_change)
}

/// [`start`] with the environment given.
pub fn start_with(
    get: &dyn Fn(&str) -> Option<String>,
    window: Option<String>,
    on_change: OnChange,
) -> Arc<dyn ScreensOff> {
    if let Some(f) = get(ENV_SCREENS_FAKE).filter(|v| !v.is_empty()) {
        return FileScreens::start(f.into(), on_change);
    }
    if crate::fakes_required_with(get) {
        return Arc::new(NeverOff);
    }
    KdeScreens::start(window, on_change)
}

// ---- the lock screen -------------------------------------------------------------------------

#[zbus::proxy(
    interface = "org.freedesktop.ScreenSaver",
    default_service = "org.freedesktop.ScreenSaver",
    default_path = "/org/freedesktop/ScreenSaver"
)]
trait ScreenSaver {
    #[zbus(name = "GetActive")]
    fn get_active(&self) -> zbus::Result<bool>;
    #[zbus(signal, name = "ActiveChanged")]
    fn active_changed(&self, active: bool) -> zbus::Result<()>;
}

/// `GetActive` on `conn`: is the lock screen up?
pub async fn lock_active(conn: &zbus::Connection) -> Result<bool, String> {
    let p = ScreenSaverProxy::new(conn)
        .await
        .map_err(|e| e.to_string())?;
    p.get_active().await.map_err(|e| e.to_string())
}

/// Keep `locked` up to date from `GetActive` and `ActiveChanged` on `conn` (the session bus when
/// `None`), calling `poke` after each change. Runs on the crate's D-Bus runtime; a bus that cannot be
/// reached leaves `locked` false and logs once.
pub fn watch_lock(
    conn: Option<zbus::Connection>,
    locked: Arc<AtomicBool>,
    poke: Arc<dyn Fn() + Send + Sync>,
) {
    use futures_util::StreamExt;
    crate::bus::spawn(async move {
        let conn = match conn {
            Some(c) => c,
            None => match zbus::Connection::session().await {
                Ok(c) => c,
                Err(e) => {
                    tracing::info!("screens: no session bus ({e}): the lock screen is not watched");
                    return;
                }
            },
        };
        let p = match ScreenSaverProxy::new(&conn).await {
            Ok(p) => p,
            Err(e) => {
                tracing::info!("screens: no ScreenSaver proxy ({e})");
                return;
            }
        };
        // subscribe before the first read, so a change between the two is not lost
        let stream = p.receive_active_changed().await;
        match p.get_active().await {
            Ok(a) => {
                locked.store(a, Ordering::SeqCst);
                poke();
            }
            Err(e) => {
                tracing::info!("screens: GetActive failed ({e}): the lock screen counts as off")
            }
        }
        let Ok(mut stream) = stream else { return };
        while let Some(sig) = stream.next().await {
            if let Ok(a) = sig.args() {
                locked.store(a.active, Ordering::SeqCst);
                poke();
            }
        }
    });
}

// ---- Wayland ---------------------------------------------------------------------------------

mod wayland {
    use super::{Dpms, OutputEvent, Outputs};
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};
    use wayland_client::protocol::{wl_output, wl_registry};
    use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle};
    use wayland_protocols_plasma::dpms::client::{org_kde_kwin_dpms, org_kde_kwin_dpms_manager};

    pub(super) struct State {
        pub outputs: Arc<Mutex<Outputs>>,
        pub poke: Arc<dyn Fn() + Send + Sync>,
        mgr: Option<org_kde_kwin_dpms_manager::OrgKdeKwinDpmsManager>,
        bound: HashMap<u32, wl_output::WlOutput>,
        dpms: HashMap<u32, org_kde_kwin_dpms::OrgKdeKwinDpms>,
    }

    impl State {
        fn ev(&self, e: OutputEvent) {
            self.outputs.lock().unwrap().apply(e);
            (self.poke)();
        }
        fn watch_dpms(&mut self, id: u32, qh: &QueueHandle<State>) {
            if let (Some(m), Some(o)) = (&self.mgr, self.bound.get(&id))
                && !self.dpms.contains_key(&id)
            {
                self.dpms.insert(id, m.get(o, qh, id));
            }
        }
    }

    impl Dispatch<wl_registry::WlRegistry, ()> for State {
        fn event(
            st: &mut Self,
            reg: &wl_registry::WlRegistry,
            event: wl_registry::Event,
            _: &(),
            _: &Connection,
            qh: &QueueHandle<Self>,
        ) {
            match event {
                wl_registry::Event::Global {
                    name,
                    interface,
                    version,
                } => {
                    if interface == "wl_output" {
                        let o: wl_output::WlOutput = reg.bind(name, version.min(4), qh, name);
                        st.bound.insert(name, o);
                        st.ev(OutputEvent::Added(name));
                        st.watch_dpms(name, qh);
                    } else if interface == "org_kde_kwin_dpms_manager" {
                        st.mgr = Some(reg.bind(name, 1, qh, ()));
                        let ids: Vec<u32> = st.bound.keys().copied().collect();
                        for id in ids {
                            st.watch_dpms(id, qh);
                        }
                    }
                }
                wl_registry::Event::GlobalRemove { name } => {
                    if let Some(o) = st.bound.remove(&name) {
                        if let Some(d) = st.dpms.remove(&name) {
                            d.release();
                        }
                        if o.version() >= 3 {
                            o.release();
                        }
                        st.ev(OutputEvent::Removed(name));
                    }
                }
                _ => {}
            }
        }
    }

    impl Dispatch<wl_output::WlOutput, u32> for State {
        fn event(
            st: &mut Self,
            _: &wl_output::WlOutput,
            event: wl_output::Event,
            id: &u32,
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            match event {
                wl_output::Event::Mode { width, height, .. } => {
                    st.ev(OutputEvent::Mode(*id, width, height))
                }
                wl_output::Event::Name { name } => st.ev(OutputEvent::Name(*id, name)),
                _ => {}
            }
        }
    }

    impl Dispatch<org_kde_kwin_dpms_manager::OrgKdeKwinDpmsManager, ()> for State {
        fn event(
            _: &mut Self,
            _: &org_kde_kwin_dpms_manager::OrgKdeKwinDpmsManager,
            _: org_kde_kwin_dpms_manager::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }

    impl Dispatch<org_kde_kwin_dpms::OrgKdeKwinDpms, u32> for State {
        fn event(
            st: &mut Self,
            _: &org_kde_kwin_dpms::OrgKdeKwinDpms,
            event: org_kde_kwin_dpms::Event,
            id: &u32,
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            if let org_kde_kwin_dpms::Event::Mode { mode } = event {
                st.ev(OutputEvent::Dpms(*id, Dpms::from_raw(mode)));
            }
        }
    }

    /// Connect to the session's compositor and dispatch its output and DPMS events on a thread of its
    /// own until the connection ends. No Wayland session: nothing is watched (logged once).
    pub(super) fn spawn(outputs: Arc<Mutex<Outputs>>, poke: Arc<dyn Fn() + Send + Sync>) {
        let r = std::thread::Builder::new()
            .name("lco-screens".into())
            .spawn(move || {
                let conn = match Connection::connect_to_env() {
                    Ok(c) => c,
                    Err(e) => {
                        tracing::info!("screens: no Wayland connection ({e}): DPMS is not watched");
                        return;
                    }
                };
                let mut q: EventQueue<State> = conn.new_event_queue();
                let qh = q.handle();
                let _reg = conn.display().get_registry(&qh, ());
                let mut st = State {
                    outputs,
                    poke,
                    mgr: None,
                    bound: HashMap::new(),
                    dpms: HashMap::new(),
                };
                // the globals, then their first events
                for _ in 0..2 {
                    if let Err(e) = q.roundtrip(&mut st) {
                        tracing::info!("screens: Wayland round trip failed ({e})");
                        return;
                    }
                }
                if st.mgr.is_none() {
                    tracing::info!("screens: the compositor has no org_kde_kwin_dpms_manager: DPMS is not watched");
                }
                st.ev(OutputEvent::Synced);
                loop {
                    if let Err(e) = q.blocking_dispatch(&mut st) {
                        tracing::info!("screens: the Wayland connection ended ({e})");
                        return;
                    }
                }
            });
        if let Err(e) = r {
            tracing::warn!("screens: cannot start the Wayland watch: {e}");
        }
    }
}
