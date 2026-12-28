//! A notification of the desktop, for what has to be said when no window of ours is there to say it.

use crate::activate::es;
use crate::bus;
use std::collections::HashMap;
use std::time::Duration;
use zbus::zvariant::Value;

/// The desktop answers in milliseconds; whoever says something here is about to end.
const LIMIT: Duration = Duration::from_secs(3);

/// Shows `title` and `text` in the desktop's own way. Blocking: never call it from the Slint thread.
pub fn say(title: &str, text: &str) -> Result<(), String> {
    let (title, text) = (title.to_string(), text.to_string());
    bus::block_within(LIMIT, async move {
        let c = zbus::Connection::session().await.map_err(es)?;
        let hints: HashMap<&str, Value<'_>> =
            HashMap::from([("desktop-entry", Value::from("org.lutrisconsole.Console"))]);
        let none: &[&str] = &[];
        c.call_method(
            Some("org.freedesktop.Notifications"),
            "/org/freedesktop/Notifications",
            Some("org.freedesktop.Notifications"),
            "Notify",
            // the program, what it replaces, the icon, the words, no buttons, and for as long as usual
            &(
                "Foyer",
                0u32,
                "org.lutrisconsole.Console",
                title,
                text,
                none,
                hints,
                -1i32,
            ),
        )
        .await
        .map_err(es)?;
        Ok(())
    })
}
