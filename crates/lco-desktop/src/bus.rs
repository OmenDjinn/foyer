//! Blocking access to D-Bus: one private, lazily started tokio runtime with a single worker
//! thread drives every zbus connection. Nothing here runs unless a real call is made, so a process
//! that only uses the fakes never starts a thread or opens a socket.
//!
//! `block` must be called from a plain thread (the app's worker threads), never from inside a
//! tokio runtime and never from the Slint thread.

use std::future::Future;
use std::sync::OnceLock;
use std::time::Duration;
use tokio::runtime::{Builder, Runtime};

/// Limit for one bus call. KWin and logind answer in milliseconds; this only bounds a dead bus.
pub(crate) const CALL_TIMEOUT: Duration = Duration::from_secs(10);

fn runtime() -> &'static Runtime {
    static RT: OnceLock<Runtime> = OnceLock::new();
    RT.get_or_init(|| {
        Builder::new_multi_thread()
            .worker_threads(1)
            .thread_name("lco-dbus")
            .enable_all()
            .build()
            .expect("tokio runtime")
    })
}

/// The error text of [`block_interactive`] when nobody answered in time. The request may still run.
pub(crate) const NO_ANSWER: &str = "no answer yet";

/// Limit for a call that may wait for the user (polkit asks for a password on Suspend, PowerOff and
/// Reboot with `interactive = true`).
pub(crate) const INTERACTIVE_TIMEOUT: Duration = Duration::from_secs(120);

/// Run `f` on the D-Bus runtime without waiting for it (a request that must outlive the caller's
/// wait; see `RealPower::perform`).
pub(crate) fn spawn(f: impl Future<Output = ()> + Send + 'static) {
    runtime().spawn(f);
}

/// Run `f` to completion on the D-Bus runtime, with [`CALL_TIMEOUT`].
pub(crate) fn block<T>(f: impl Future<Output = Result<T, String>>) -> Result<T, String> {
    block_for(CALL_TIMEOUT, "timed out waiting for D-Bus", f)
}

/// Like [`block`] with a shorter limit (a read that must not hold a periodic probe, `lutris`).
pub(crate) fn block_within<T>(
    limit: Duration,
    f: impl Future<Output = Result<T, String>>,
) -> Result<T, String> {
    block_for(limit, "timed out waiting for D-Bus", f)
}

/// Like [`block`] for a call that can wait for an authentication prompt, for at most `limit`
/// ([`INTERACTIVE_TIMEOUT`] in the app; tests give a short one).
pub(crate) fn block_interactive<T>(
    limit: Duration,
    f: impl Future<Output = Result<T, String>>,
) -> Result<T, String> {
    block_for(limit, NO_ANSWER, f)
}

fn block_for<T>(
    limit: Duration,
    on_timeout: &str,
    f: impl Future<Output = Result<T, String>>,
) -> Result<T, String> {
    runtime().block_on(async {
        tokio::time::timeout(limit, f)
            .await
            .unwrap_or_else(|_| Err(on_timeout.to_owned()))
    })
}
