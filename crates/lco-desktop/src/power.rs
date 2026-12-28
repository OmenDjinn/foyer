//! Power and session actions: Sleep, Restart, Shut down, Log out.
//!
//! "Exit console" is not here: it just quits the Slint loop.
//!
//! Real backend ([`RealPower`]):
//! * Sleep: system bus `org.freedesktop.login1 /org/freedesktop/login1 Manager.Suspend(true)`.
//! * Restart: session bus `org.kde.Shutdown /Shutdown logoutAndReboot()`, fallback logind `Reboot(true)`.
//! * Shut down: `org.kde.Shutdown logoutAndShutdown()`, fallback logind `PowerOff(true)`.
//! * Log out: `org.kde.Shutdown logout()`.
//! * Availability: logind `CanSuspend/CanReboot/CanPowerOff`; log out is always available when the
//!   KDE service exists. Never call `org.kde.LogoutPrompt` (the console has its own confirmation).
//! * Blocked: decided BEFORE the action from logind's own `Can*` answer. Real logind (systemd 262,
//!   checked with `systemd-inhibit --what=shutdown --mode=block`) answers `inhibited` when the
//!   user's own app holds a block inhibitor, and `yes` for a delay inhibitor. Other users' block
//!   inhibitors give `inhibitor-blocked` (`challenge-inhibitor-blocked` with a prompt). All of them
//!   are [`Avail::Blocked`]: the menu entry stays enabled, pressing it gives
//!   [`PowerError::Blocked`], and nothing is sent.
//! * One action at a time: while a request waits for an answer (a polkit prompt), a second one is
//!   refused with [`PowerError::Busy`]; a wait that ran out is [`PowerError::NoAnswer`], which says
//!   the request may still run (it is not reported as a failure).
//!
//! Safety: [`select_backend`] returns [`FakePower`] when [`crate::fakes_required`] is true and never
//! opens a bus then. Real calls block: run them on a worker thread.

use std::sync::Mutex;

use crate::activate::es;

/// A power or session action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PowerAction {
    /// Suspend to RAM.
    Sleep,
    /// Close the session and reboot.
    Restart,
    /// Close the session and power off.
    ShutDown,
    /// Close the session only.
    LogOut,
}

impl PowerAction {
    /// All actions in menu order.
    pub const ALL: [PowerAction; 4] = [
        PowerAction::Sleep,
        PowerAction::Restart,
        PowerAction::ShutDown,
        PowerAction::LogOut,
    ];

    /// Menu label.
    pub fn label(self) -> &'static str {
        match self {
            PowerAction::Sleep => "Sleep",
            PowerAction::Restart => "Restart",
            PowerAction::ShutDown => "Shut down",
            PowerAction::LogOut => "Log out",
        }
    }
}

/// logind's `Can*` answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Avail {
    /// Allowed now.
    Yes,
    /// Allowed after authentication (polkit prompt).
    Challenge,
    /// An app holds a block inhibitor. The entry stays usable; performing it gives
    /// [`PowerError::Blocked`] without sending anything.
    Blocked,
    /// Not allowed (policy).
    No,
    /// Not supported on this machine.
    Na,
}

impl Avail {
    /// Parse logind's string (`yes`, `challenge`, `no`, `na`, `inhibited`, `challenge-inhibited`,
    /// `inhibitor-blocked`, `challenge-inhibitor-blocked`). Every `*inhibited` and
    /// `*inhibitor-blocked` form is [`Avail::Blocked`] (a block inhibitor; a delay inhibitor leaves
    /// the answer `yes`). Unknown strings are `No`.
    pub fn parse(s: &str) -> Avail {
        match s {
            "yes" => Avail::Yes,
            "challenge" => Avail::Challenge,
            "inhibited"
            | "challenge-inhibited"
            | "inhibitor-blocked"
            | "challenge-inhibitor-blocked" => Avail::Blocked,
            "na" => Avail::Na,
            _ => Avail::No,
        }
    }

    /// Show the menu entry enabled?
    pub fn usable(self) -> bool {
        matches!(self, Avail::Yes | Avail::Challenge | Avail::Blocked)
    }
}

/// Why an action failed. The text is shown in a toast.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PowerError {
    /// No backend (no bus, or sandbox).
    #[error("power actions are not available here")]
    Unavailable,
    /// An application holds an inhibitor lock that blocks the action. Do not retry.
    #[error("an app is blocking this")]
    Blocked,
    /// A power request is still waiting for an answer; this one was not sent.
    #[error("another power request is still waiting")]
    Busy,
    /// No answer yet (the authorization prompt is still open, or the bus is slow). The request
    /// may still run, so this is not a failure: the UI shows a waiting state.
    #[error("no answer yet; the request may still run")]
    NoAnswer,
    /// D-Bus or logind returned an error.
    #[error("{0}")]
    Failed(String),
}

/// Power backend. Blocking: call from a worker thread, never the Slint thread.
pub trait PowerBackend: Send + Sync {
    /// Can this action run now?
    fn available(&self, a: PowerAction) -> Result<Avail, PowerError>;
    /// Run it. Returns once the request was accepted (the session may then end).
    fn perform(&self, a: PowerAction) -> Result<(), PowerError>;
    /// True for the fake (the UI shows nothing special; tests assert on it).
    fn is_fake(&self) -> bool {
        false
    }
}

/// Logging no-op used in test mode. Always `Avail::Yes`. Records every action.
#[derive(Default)]
pub struct FakePower {
    log: Mutex<Vec<PowerAction>>,
}

impl FakePower {
    /// Empty fake.
    pub fn new() -> FakePower {
        FakePower::default()
    }
    /// Actions performed so far, oldest first.
    pub fn performed(&self) -> Vec<PowerAction> {
        self.log.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

impl PowerBackend for FakePower {
    fn available(&self, _a: PowerAction) -> Result<Avail, PowerError> {
        Ok(Avail::Yes)
    }
    fn perform(&self, a: PowerAction) -> Result<(), PowerError> {
        tracing::info!("power: {a:?} (fake, nothing done)");
        self.log.lock().unwrap_or_else(|e| e.into_inner()).push(a);
        Ok(())
    }
    fn is_fake(&self) -> bool {
        true
    }
}

/// Used when the real backend cannot connect: everything is `Na`, nothing runs.
pub struct UnavailablePower;

impl PowerBackend for UnavailablePower {
    fn available(&self, _a: PowerAction) -> Result<Avail, PowerError> {
        Ok(Avail::Na)
    }
    fn perform(&self, _a: PowerAction) -> Result<(), PowerError> {
        Err(PowerError::Unavailable)
    }
}

#[zbus::proxy(
    interface = "org.freedesktop.login1.Manager",
    default_service = "org.freedesktop.login1",
    default_path = "/org/freedesktop/login1"
)]
trait Login1 {
    #[zbus(name = "Suspend")]
    fn suspend(&self, interactive: bool) -> zbus::Result<()>;
    #[zbus(name = "Reboot")]
    fn reboot(&self, interactive: bool) -> zbus::Result<()>;
    #[zbus(name = "PowerOff")]
    fn power_off(&self, interactive: bool) -> zbus::Result<()>;
    #[zbus(name = "CanSuspend")]
    fn can_suspend(&self) -> zbus::Result<String>;
    #[zbus(name = "CanReboot")]
    fn can_reboot(&self) -> zbus::Result<String>;
    #[zbus(name = "CanPowerOff")]
    fn can_power_off(&self) -> zbus::Result<String>;
}

// KDE's methods are lowerCamelCase, unlike the PascalCase zbus would derive.
#[zbus::proxy(
    interface = "org.kde.Shutdown",
    default_service = "org.kde.Shutdown",
    default_path = "/Shutdown"
)]
trait KdeShutdown {
    #[zbus(name = "logout")]
    fn logout(&self) -> zbus::Result<()>;
    #[zbus(name = "logoutAndShutdown")]
    fn logout_and_shutdown(&self) -> zbus::Result<()>;
    #[zbus(name = "logoutAndReboot")]
    fn logout_and_reboot(&self) -> zbus::Result<()>;
}

/// The real backend (logind plus KDE). Constructing it is the only place a bus is opened.
/// Never built in tests, hidden runs or test mode (see [`select_backend_with`]); its code paths are
/// tested against stand-in services on a private bus via [`RealPower::with_connections`].
pub struct RealPower {
    system: zbus::Connection,
    session: zbus::Connection,
    /// A request is on the bus and has not ended (its task lives on the D-Bus runtime, so a
    /// timeout on the caller's side does not clear this: r21-TP-3).
    pending: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// How long one request may wait for an answer.
    interactive_timeout: std::time::Duration,
    /// How long the task may keep the pending flag set. A call that never returns (a polkit
    /// prompt left open, a wedged service) must not make every later request Busy for good.
    task_cap: std::time::Duration,
}

/// The longest a power request task may hold the pending flag (r21-TP-3).
pub const TASK_CAP: std::time::Duration = std::time::Duration::from_secs(10 * 60);

static CONNECT_ATTEMPTS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// How many times [`RealPower::connect`] was called in this process (tests assert 0 in test mode).
pub fn connect_attempts() -> usize {
    CONNECT_ATTEMPTS.load(std::sync::atomic::Ordering::SeqCst)
}

fn fail(e: impl std::fmt::Display) -> PowerError {
    let m = e.to_string();
    if m.to_lowercase().contains("inhibit") {
        PowerError::Blocked
    } else {
        PowerError::Failed(m)
    }
}

impl RealPower {
    /// Connect to the system bus and the session bus. Acts on nothing.
    /// `Err` when either bus is unreachable.
    pub fn connect() -> Result<RealPower, PowerError> {
        CONNECT_ATTEMPTS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let (system, session) = crate::bus::block(async {
            let sys = zbus::Connection::system().await.map_err(es)?;
            let ses = zbus::Connection::session().await.map_err(es)?;
            Ok((sys, ses))
        })
        .map_err(PowerError::Failed)?;
        Ok(RealPower::with_connections(system, session))
    }

    /// Use these two connections (tests: a private bus with stand-in services; never a real bus).
    pub fn with_connections(system: zbus::Connection, session: zbus::Connection) -> RealPower {
        RealPower {
            system,
            session,
            pending: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            interactive_timeout: crate::bus::INTERACTIVE_TIMEOUT,
            task_cap: TASK_CAP,
        }
    }

    /// Give a request task this long instead of [`TASK_CAP`] (tests: a stand-in that never answers).
    pub fn with_task_cap(mut self, t: std::time::Duration) -> RealPower {
        self.task_cap = t;
        self
    }

    /// Wait for an answer this long instead of 2 minutes (tests: a stand-in that holds a call).
    pub fn with_interactive_timeout(mut self, t: std::time::Duration) -> RealPower {
        self.interactive_timeout = t;
        self
    }

    /// Is a request still on the bus (the caller may have stopped waiting for it)?
    pub fn is_pending(&self) -> bool {
        self.pending.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// A second handle on the same connections and the same pending flag, for the task.
    fn light_clone(&self) -> RealPower {
        RealPower {
            system: self.system.clone(),
            session: self.session.clone(),
            pending: self.pending.clone(),
            interactive_timeout: self.interactive_timeout,
            task_cap: self.task_cap,
        }
    }

    async fn kde_present(&self) -> bool {
        let Ok(dbus) = zbus::fdo::DBusProxy::new(&self.session).await else {
            return false;
        };
        let Ok(name) = zbus::names::BusName::try_from("org.kde.Shutdown") else {
            return false;
        };
        dbus.name_has_owner(name.clone()).await.unwrap_or(false)
            || dbus
                .list_activatable_names()
                .await
                .is_ok_and(|v| v.iter().any(|n| n.as_str() == "org.kde.Shutdown"))
    }

    /// logind's raw `Can*` string; `None` for log out (not a logind action).
    async fn logind_can_raw(&self, a: PowerAction) -> Result<Option<String>, String> {
        let p = Login1Proxy::new(&self.system).await.map_err(es)?;
        let s = match a {
            PowerAction::Sleep => p.can_suspend().await,
            PowerAction::Restart => p.can_reboot().await,
            PowerAction::ShutDown => p.can_power_off().await,
            PowerAction::LogOut => return Ok(None),
        }
        .map_err(es)?;
        Ok(Some(s))
    }

    async fn logind_can(&self, a: PowerAction) -> Result<Avail, String> {
        Ok(self
            .logind_can_raw(a)
            .await?
            .map_or(Avail::Yes, |s| Avail::parse(&s)))
    }
}

impl PowerBackend for RealPower {
    fn available(&self, a: PowerAction) -> Result<Avail, PowerError> {
        crate::bus::block(async {
            if a == PowerAction::LogOut {
                return Ok(if self.kde_present().await {
                    Avail::Yes
                } else {
                    Avail::Na
                });
            }
            self.logind_can(a).await
        })
        .map_err(PowerError::Failed)
    }

    fn perform(&self, a: PowerAction) -> Result<(), PowerError> {
        // one request at a time: a second press while a polkit prompt is open must not queue
        // another action behind it
        struct Pending(std::sync::Arc<std::sync::atomic::AtomicBool>);
        impl Drop for Pending {
            fn drop(&mut self) {
                self.0.store(false, std::sync::atomic::Ordering::SeqCst);
            }
        }
        if self.pending.swap(true, std::sync::atomic::Ordering::SeqCst) {
            return Err(PowerError::Busy);
        }
        let guard = Pending(self.pending.clone());
        // The request runs as a task on the D-Bus runtime and keeps `pending` set until it ends:
        // the wait below may give up (NoAnswer, "the request may still run"), but the call is
        // still on the bus, so a second request stays Busy until the first one answers.
        let me = self.light_clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        crate::bus::spawn(async move {
            // the cap ends the task, which drops the call and clears `pending` (the guard)
            let r = match tokio::time::timeout(me.task_cap, me.perform_inner(a)).await {
                Ok(r) => r,
                Err(_) => {
                    tracing::warn!(?a, cap = ?me.task_cap, "power request never answered; giving it up");
                    Err(crate::bus::NO_ANSWER.to_owned())
                }
            };
            // the request has ended: clear `pending` before the caller has the answer, or a
            // request made right after that answer can still see it and be refused as Busy
            drop(guard);
            let _ = tx.send(r);
        });
        // Result<Result<..>>: the outer layer is the timeout wrapper's String error.
        crate::bus::block_interactive(self.interactive_timeout, async {
            rx.await
                .unwrap_or_else(|_| Err("the request ended without an answer".to_owned()))
        })
        .map_err(|e| {
            if e == crate::bus::NO_ANSWER {
                PowerError::NoAnswer
            } else {
                PowerError::Failed(e)
            }
        })?
    }
}

impl RealPower {
    async fn perform_inner(&self, a: PowerAction) -> Result<Result<(), PowerError>, String> {
        // an inhibitor that blocks the action shows in logind's own answer
        if let Some(s) = self.logind_can_raw(a).await.ok().flatten()
            && is_inhibitor_blocked(&s)
        {
            return Ok(Err(PowerError::Blocked));
        }
        Ok(match a {
            PowerAction::Sleep => {
                let p = Login1Proxy::new(&self.system).await.map_err(es)?;
                p.suspend(true).await.map_err(fail)
            }
            PowerAction::LogOut => {
                let p = KdeShutdownProxy::new(&self.session).await.map_err(es)?;
                p.logout().await.map_err(fail)
            }
            PowerAction::Restart | PowerAction::ShutDown => {
                let reboot = a == PowerAction::Restart;
                let kde = if self.kde_present().await {
                    let p = KdeShutdownProxy::new(&self.session).await.map_err(es)?;
                    Some(if reboot {
                        p.logout_and_reboot().await.map_err(fail)
                    } else {
                        p.logout_and_shutdown().await.map_err(fail)
                    })
                } else {
                    None
                };
                match kde {
                    Some(Ok(())) => Ok(()),
                    Some(Err(PowerError::Blocked)) => Err(PowerError::Blocked),
                    other => {
                        if let Some(Err(e)) = other {
                            tracing::warn!("org.kde.Shutdown failed ({e}); trying logind");
                        }
                        // interactive: polkit may prompt
                        let p = Login1Proxy::new(&self.system).await.map_err(es)?;
                        if reboot {
                            p.reboot(true).await.map_err(fail)
                        } else {
                            p.power_off(true).await.map_err(fail)
                        }
                    }
                }
            }
        })
    }
}

/// Does logind's `Can*` answer say a block inhibitor stops the action (`inhibited` and
/// `inhibitor-blocked` forms)?
pub fn is_inhibitor_blocked(s: &str) -> bool {
    Avail::parse(s) == Avail::Blocked
}

/// Choose the backend once at startup. Fakes when [`crate::fakes_required_with`] says so (the real
/// backend is then never constructed); otherwise the real one, or [`UnavailablePower`] if it cannot connect.
pub fn select_backend_with(get: &dyn Fn(&str) -> Option<String>) -> Box<dyn PowerBackend> {
    if crate::fakes_required_with(get) {
        return Box::new(FakePower::new());
    }
    match RealPower::connect() {
        Ok(r) => Box::new(r),
        Err(e) => {
            tracing::warn!("power backend unavailable: {e}");
            Box::new(UnavailablePower)
        }
    }
}

/// [`select_backend_with`] on the real environment.
pub fn select_backend() -> Box<dyn PowerBackend> {
    select_backend_with(&|k| std::env::var(k).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mode_gives_fake_and_never_connects() {
        // proves the real backend is not built: no bus is opened and nothing is connected.
        let b = select_backend_with(&|k| (k == crate::ENV_TEST_MODE).then(|| "1".into()));
        assert!(b.is_fake());
        b.perform(PowerAction::ShutDown).unwrap();
        assert_eq!(
            connect_attempts(),
            0,
            "the real backend must not even connect"
        );
    }

    #[test]
    fn sandbox_marker_gives_fake() {
        let b = select_backend_with(&|k| (k == crate::ENV_SANDBOX_MARKER).then(|| "/f".into()));
        assert!(b.is_fake());
        assert_eq!(connect_attempts(), 0);
    }

    #[test]
    fn fake_records_in_order() {
        let f = FakePower::new();
        f.perform(PowerAction::Sleep).unwrap();
        f.perform(PowerAction::LogOut).unwrap();
        assert_eq!(f.performed(), vec![PowerAction::Sleep, PowerAction::LogOut]);
        assert_eq!(f.available(PowerAction::Restart), Ok(Avail::Yes));
    }

    #[test]
    fn unavailable_refuses() {
        assert_eq!(
            UnavailablePower.perform(PowerAction::Sleep),
            Err(PowerError::Unavailable)
        );
        assert!(
            !UnavailablePower
                .available(PowerAction::Sleep)
                .unwrap()
                .usable()
        );
    }

    #[test]
    fn blocked_is_decided_from_logind_answers() {
        // `inhibited` is what real logind returned for a same-user block inhibitor
        assert!(is_inhibitor_blocked("inhibited"));
        assert!(is_inhibitor_blocked("challenge-inhibited"));
        assert!(is_inhibitor_blocked("inhibitor-blocked"));
        assert!(is_inhibitor_blocked("challenge-inhibitor-blocked"));
        assert!(!is_inhibitor_blocked("yes"));
        assert!(!is_inhibitor_blocked("challenge"));
        assert!(!is_inhibitor_blocked("no"));
    }

    #[test]
    fn avail_parse() {
        assert_eq!(Avail::parse("yes"), Avail::Yes);
        assert_eq!(Avail::parse("challenge"), Avail::Challenge);
        assert_eq!(Avail::parse("na"), Avail::Na);
        assert_eq!(Avail::parse("inhibited"), Avail::Blocked);
        assert_eq!(Avail::parse("inhibitor-blocked"), Avail::Blocked);
        assert_eq!(Avail::parse("what"), Avail::No);
        assert!(
            Avail::Blocked.usable(),
            "the entry stays enabled; pressing it says why"
        );
    }
}
