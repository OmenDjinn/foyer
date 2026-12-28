//! The D-Bus side of the worker (the [`GyroBus`] trait and the real bus) and the per-pad state machine over it.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

use lco_gyro::{Engine, Out, Sample};

use super::Status;
use super::pure::{Coalescer, GATE_OFF, STICK_Y_SIGN, engine_config, gate_args};
use crate::inputplumber::{COMPOSITE_IFACE, DEST, Pad};
use crate::layout::GyroCfg;

/// One call to the patched InputPlumber.
#[derive(Debug, Clone, PartialEq)]
pub enum Call {
    /// `SetGyroGate`: when the gyro is on (the mode of `gate_args`, 0 is off) and the button that holds it.
    Gate {
        /// 0 off, 1 always, 2 while the button is held, 3 toggled by the button.
        mode: u8,
        /// The InputPlumber name of the button; empty for off and always.
        button: String,
    },
    /// `SetRightStickOffset`: the gyro's push on the right stick.
    Offset {
        /// Horizontal part.
        x: f64,
        /// Vertical part.
        y: f64,
    },
    /// `AddMouseMotion`: a mouse movement of the gyro.
    Mouse {
        /// Horizontal part.
        dx: f64,
        /// Vertical part.
        dy: f64,
    },
}

/// The bus as the worker needs it. Blocking, called from the worker thread.
pub trait GyroBus: Send {
    /// The unique name that owns InputPlumber's bus name: a change means it restarted.
    fn owner(&self) -> Result<String, String>;
    /// The composite object at `path` has the gyro methods (by introspection).
    fn has_methods(&self, path: &str) -> Result<bool, String>;
    /// `reply`: wait for the answer so a refusal (polkit, unknown method) comes back as `Err`; without it
    /// the message is only sent.
    fn send(&self, path: &str, call: &Call, reply: bool) -> Result<(), String>;
}

pub(super) struct RealBus {
    conn: std::sync::Arc<tokio::sync::OnceCell<zbus::Connection>>,
    proxies: Mutex<HashMap<String, zbus::Proxy<'static>>>,
}

impl RealBus {
    pub(super) fn new() -> RealBus {
        RealBus {
            conn: Default::default(),
            proxies: Mutex::new(HashMap::new()),
        }
    }

    async fn connection(&self) -> Result<zbus::Connection, String> {
        self.conn
            .get_or_try_init(|| async { zbus::Connection::system().await })
            .await
            .cloned()
            .map_err(|e| format!("no system bus: {e}"))
    }

    async fn proxy(&self, path: &str) -> Result<zbus::Proxy<'static>, String> {
        if let Some(p) = self
            .proxies
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(path)
        {
            return Ok(p.clone());
        }
        let c = self.connection().await?;
        let p = zbus::Proxy::new(&c, DEST, path.to_owned(), COMPOSITE_IFACE)
            .await
            .map_err(|e| e.to_string())?;
        self.proxies
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(path.to_owned(), p.clone());
        Ok(p)
    }
}

impl GyroBus for RealBus {
    fn owner(&self) -> Result<String, String> {
        crate::bus::block(async {
            let c = self.connection().await?;
            let d = zbus::fdo::DBusProxy::new(&c)
                .await
                .map_err(|e| e.to_string())?;
            let name = zbus::names::BusName::try_from(DEST).map_err(|e| e.to_string())?;
            d.get_name_owner(name)
                .await
                .map(|o| o.to_string())
                .map_err(|e| format!("InputPlumber is not running: {e}"))
        })
    }

    fn has_methods(&self, path: &str) -> Result<bool, String> {
        crate::bus::block(async {
            let p = self.proxy(path).await?;
            let xml = p.introspect().await.map_err(|e| e.to_string())?;
            Ok(["SetGyroGate", "SetRightStickOffset", "AddMouseMotion"]
                .iter()
                .all(|m| xml.contains(&format!("name=\"{m}\""))))
        })
    }

    fn send(&self, path: &str, call: &Call, reply: bool) -> Result<(), String> {
        crate::bus::block(async {
            let p = self.proxy(path).await?;
            let r = match call {
                Call::Gate { mode, button } => {
                    let body = (*mode, button.as_str());
                    if reply {
                        p.call_method("SetGyroGate", &body).await.map(drop)
                    } else {
                        p.call_noreply("SetGyroGate", &body).await
                    }
                }
                Call::Offset { x, y } => {
                    if reply {
                        p.call_method("SetRightStickOffset", &(*x, *y))
                            .await
                            .map(drop)
                    } else {
                        p.call_noreply("SetRightStickOffset", &(*x, *y)).await
                    }
                }
                Call::Mouse { dx, dy } => {
                    if reply {
                        p.call_method("AddMouseMotion", &(*dx, *dy)).await.map(drop)
                    } else {
                        p.call_noreply("AddMouseMotion", &(*dx, *dy)).await
                    }
                }
            };
            r.map_err(|e| e.to_string())
        })
    }
}

// ---------------------------------------------------------------------------------------------
// The state machine

struct Run {
    path: String,
    cfg: GyroCfg,
    engine: Engine,
    out: Coalescer,
    /// What InputPlumber's gate was last set to (`None`: never, or lost).
    gate_sent: Option<(u8, String)>,
    /// The gyro is on for this pad (a game wants it).
    active: bool,
    /// The first call has been answered (polkit seen).
    replied: bool,
    /// InputPlumber refused the first call: nothing is sent until the config or composite changes.
    dead: bool,
    warned: bool,
}

impl Run {
    fn new(path: &str, cfg: &GyroCfg) -> Run {
        Run {
            path: path.to_owned(),
            cfg: cfg.clone(),
            engine: Engine::new(engine_config(cfg)),
            out: Coalescer::default(),
            gate_sent: None,
            active: false,
            replied: false,
            dead: false,
            warned: false,
        }
    }
}

/// Everything the worker decides, with the bus behind [`GyroBus`].
pub(crate) struct Core<B: GyroBus> {
    bus: B,
    owner: Option<String>,
    patched: Option<bool>,
    /// A failed introspection is not tried again before this time.
    probe_retry: Option<std::time::Instant>,
    runs: HashMap<String, Run>,
    pub status: Status,
}

/// How long a failed introspection waits before the next try.
const PROBE_BACKOFF: std::time::Duration = std::time::Duration::from_secs(5);

/// Sends one call; logs the first failure of a run.
fn send<B: GyroBus>(bus: &B, run: &mut Run, call: &Call, reply: bool) -> Result<(), String> {
    let r = bus.send(&run.path, call, reply);
    if let Err(e) = &r
        && !reply
        && !run.warned
    {
        run.warned = true;
        tracing::warn!("gyro: {call:?} not sent: {e}");
    }
    r
}

impl<B: GyroBus> Core<B> {
    pub fn new(bus: B) -> Core<B> {
        Core {
            bus,
            owner: None,
            patched: None,
            probe_retry: None,
            runs: HashMap::new(),
            status: Status::default(),
        }
    }

    /// InputPlumber restarted (or went): everything it knew is gone, so is what we sent.
    pub fn check_owner(&mut self) {
        // A failed read says nothing about who owns the name: keep what we know.
        let Ok(now) = self.bus.owner().map(Some) else {
            return;
        };
        if now != self.owner {
            if self.owner.is_some() {
                tracing::info!("gyro: InputPlumber changed, gate and settings will be sent again");
            }
            self.runs.clear();
            self.patched = None;
            self.probe_retry = None;
            self.status.patched_ip = None;
            self.status.error = None;
            self.owner = now;
        }
    }

    /// Finds out once whether InputPlumber has the methods, for the UI status.
    pub fn probe(&mut self, path: &str) {
        if self.patched.is_some()
            || self
                .probe_retry
                .is_some_and(|t| std::time::Instant::now() < t)
        {
            return;
        }
        match self.bus.has_methods(path) {
            Ok(b) => {
                self.patched = Some(b);
                self.status.patched_ip = Some(b);
                if !b {
                    tracing::info!(
                        "gyro: this InputPlumber has no gyro methods (needs the patched one)"
                    );
                }
            }
            Err(e) => {
                tracing::debug!("gyro: introspection failed: {e}");
                self.probe_retry = Some(std::time::Instant::now() + PROBE_BACKOFF);
            }
        }
    }

    pub fn any_active(&self) -> bool {
        self.runs.values().any(|r| r.active)
    }

    /// The pad `key` needs its motion node read now.
    pub fn listening(&self, key: &str) -> bool {
        self.runs.get(key).is_some_and(|r| r.active && !r.dead)
    }

    /// Brings every pad with a motion sensor to what `want` says: activation sends the gate once, a
    /// change of the layout's gyro config updates the engine (and the gate when it changed), no wish
    /// zeroes the offset and switches the gate off. Idempotent; cheap when nothing changed.
    pub fn apply(
        &mut self,
        pads: &[Pad],
        motion: &HashSet<String>,
        want: &dyn Fn(&Pad, usize) -> Option<GyroCfg>,
    ) {
        let mut seen: HashSet<&str> = HashSet::new();
        for (slot, pad) in pads.iter().enumerate() {
            if !motion.contains(&pad.key) {
                continue;
            }
            seen.insert(pad.key.as_str());
            match pad.on.then(|| want(pad, slot)).flatten() {
                Some(cfg) => self.activate(pad, &cfg),
                None => self.deactivate(&pad.key),
            }
        }
        // A pad that went: switch it off (offset zero, gate off) before forgetting it.
        let gone: Vec<String> = self
            .runs
            .keys()
            .filter(|k| !seen.contains(k.as_str()))
            .cloned()
            .collect();
        for k in gone {
            self.deactivate(&k);
            self.runs.remove(&k);
        }
        self.status.motion_pads = pads
            .iter()
            .filter(|p| motion.contains(&p.key))
            .map(|p| p.key.clone())
            .collect();
    }

    fn activate(&mut self, pad: &Pad, cfg: &GyroCfg) {
        self.probe(&pad.path);
        if self.patched != Some(true) {
            return;
        }
        let bus = &self.bus;
        let run = self
            .runs
            .entry(pad.key.clone())
            .or_insert_with(|| Run::new(&pad.path, cfg));
        if run.path != pad.path {
            // the composite was re-created: its gate is the default again
            *run = Run::new(&pad.path, cfg);
        }
        if run.cfg != *cfg {
            let was = run.cfg.mode;
            run.cfg = cfg.clone();
            run.engine.set_config(engine_config(cfg));
            if run.dead {
                self.status.error = None;
            }
            run.dead = false;
            if was != cfg.mode && run.out.zero().is_some() {
                let _ = send(bus, run, &Call::Offset { x: 0.0, y: 0.0 }, false);
            }
        }
        if run.dead {
            return;
        }
        run.active = true;
        let gate = gate_args(&cfg.enable);
        if run.gate_sent.as_ref() == Some(&gate) {
            return;
        }
        let reply = !run.replied;
        let call = Call::Gate {
            mode: gate.0,
            button: gate.1.clone(),
        };
        match send(bus, run, &call, reply) {
            Ok(()) => {
                run.replied |= reply;
                run.gate_sent = Some(gate);
                if reply {
                    self.status.error = None;
                }
            }
            Err(e) if reply => {
                tracing::warn!("gyro: InputPlumber refused SetGyroGate: {e}");
                run.dead = true;
                run.active = false;
                self.status.error = Some(e);
            }
            Err(_) => {}
        }
    }

    fn deactivate(&mut self, key: &str) {
        let bus = &self.bus;
        let Some(run) = self.runs.get_mut(key) else {
            return;
        };
        let was_active = run.active;
        run.active = false;
        if run.dead {
            return;
        }
        if run.out.zero().is_some() {
            let _ = send(bus, run, &Call::Offset { x: 0.0, y: 0.0 }, false);
        }
        let off = (GATE_OFF.0, GATE_OFF.1.to_owned());
        if (was_active || run.gate_sent.is_some()) && run.gate_sent.as_ref() != Some(&off) {
            let call = Call::Gate {
                mode: off.0,
                button: String::new(),
            };
            if send(bus, run, &call, false).is_ok() {
                run.gate_sent = Some(off);
            }
        }
    }

    /// One motion sample of pad `key` at time `now` (seconds, any epoch).
    pub fn feed(&mut self, key: &str, s: Sample, now: f64) {
        let bus = &self.bus;
        let Some(run) = self.runs.get_mut(key) else {
            return;
        };
        if !run.active || run.dead {
            return;
        }
        match run.engine.feed(s) {
            Out::Mouse { dx, dy } => {
                if let Some((x, y)) = run.out.mouse(now, i64::from(dx), i64::from(dy)) {
                    let _ = send(
                        bus,
                        run,
                        &Call::Mouse {
                            dx: x as f64,
                            dy: y as f64,
                        },
                        false,
                    );
                }
            }
            Out::Stick { x, y } => {
                if let Some((x, y)) = run.out.stick(now, x, y) {
                    let call = Call::Offset {
                        x: f64::from(x),
                        y: STICK_Y_SIGN * f64::from(y),
                    };
                    let _ = send(bus, run, &call, false);
                }
            }
            Out::None => {}
        }
    }
}
