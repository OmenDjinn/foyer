//! Is a Lutris window open? The session-bus half of the detector of D55 (spec 6.2, 4.6): a running Lutris
//! GUI owns the well-known name `net.lutris.Lutris` (`L/gui/application.py:71`, a `Gtk.Application`), for
//! `/usr/bin/lutris`, the user's `lutris-steamgrid` wrapper and a Flatpak alike.
//!
//! The call is the read-only `NameHasOwner` of the bus daemon: it asks the bus, never Lutris, and sends
//! nothing to any other name. It is blocking (a short timeout): call it from a worker thread, never from
//! the Slint thread. `lco_core::lutris_probe` puts it together with the `/proc` scan that is used when
//! the bus cannot be reached.

use crate::activate::es;
use crate::bus;
use std::time::Duration;

/// The bus name a running Lutris GUI owns.
pub const LUTRIS_BUS_NAME: &str = "net.lutris.Lutris";

/// The name the window of the Lutris that Foyer uses has: its own one (`lco_base::parts::own_lutris`) has a name of its own, and an open
/// window of the system's Lutris works on another library.
pub fn bus_name() -> &'static str {
    match lco_base::parts::own_lutris() {
        Some(_) => lco_base::parts::OWN_LUTRIS_NAME,
        None => LUTRIS_BUS_NAME,
    }
}

/// Limit for one probe. The bus answers in milliseconds; a dead bus must not hold the 5 s probe tick.
pub const PROBE_TIMEOUT: Duration = Duration::from_secs(2);

/// Does [`bus_name`] have an owner on the session bus of this process (`DBUS_SESSION_BUS_ADDRESS`,
/// else `$XDG_RUNTIME_DIR/bus`)? `Err` when the bus cannot be reached: the caller then scans `/proc`.
pub fn lutris_on_session_bus() -> Result<bool, String> {
    bus::block_within(PROBE_TIMEOUT, async {
        let c = zbus::Connection::session().await.map_err(es)?;
        has_owner(&c, bus_name()).await
    })
}

/// Does `name` have an owner on the bus at `address` (a `unix:path=...` address)? `Err` when the bus
/// cannot be reached. The tests use it on a private bus; the console uses [`lutris_on_session_bus`].
pub fn name_has_owner_at(address: &str, name: &str) -> Result<bool, String> {
    bus::block_within(PROBE_TIMEOUT, async {
        let c = zbus::connection::Builder::address(address)
            .map_err(es)?
            .build()
            .await
            .map_err(es)?;
        has_owner(&c, name).await
    })
}

async fn has_owner(c: &zbus::Connection, name: &str) -> Result<bool, String> {
    let name = zbus::names::BusName::try_from(name).map_err(es)?;
    let proxy = zbus::fdo::DBusProxy::new(c).await.map_err(es)?;
    proxy.name_has_owner(name).await.map_err(es)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unreachable_bus_is_an_error_not_a_no() {
        // a socket that does not exist: the caller must fall back to the /proc scan, so this is Err
        let dir = tempfile::tempdir().unwrap();
        let addr = format!("unix:path={}", dir.path().join("none.sock").display());
        assert!(name_has_owner_at(&addr, LUTRIS_BUS_NAME).is_err());
    }

    #[test]
    fn a_bad_name_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let addr = format!("unix:path={}", dir.path().join("none.sock").display());
        assert!(name_has_owner_at(&addr, "not a bus name").is_err());
    }
}
