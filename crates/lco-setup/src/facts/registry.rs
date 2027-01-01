//! A look at the compositor's list of interfaces, for when `wayland-info` is not installed.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use std::os::unix::net::UnixStream;
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_registry;
use wayland_client::{Connection, Dispatch, QueueHandle};

struct Look;

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Look {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

/// The names of the interfaces offered on this socket.
pub(crate) fn read(stream: UnixStream) -> Option<Vec<String>> {
    let conn = Connection::from_socket(stream).ok()?;
    let (globals, _queue) = registry_queue_init::<Look>(&conn).ok()?;
    Some(
        globals
            .contents()
            .with_list(|list| list.iter().map(|g| g.interface.clone()).collect()),
    )
}
