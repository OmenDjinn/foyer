//! The official extension Spotify (docs/components.md): it hears the player on this computer and tells it what Foyer's buttons mean.
//! Foyer starts it and talks with it over its input and output; it ends when Foyer does. SPDX-License-Identifier: GPL-3.0-only

mod mpris;

use lco_link::{Voice, serve};
use lco_spotify::{Ask, INTERFACE, VERSION};
use std::sync::Arc;

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--version") {
        println!("foyer-spotify {VERSION}");
        return;
    }
    let voice = Voice::default();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Ask>();
    let v = voice.clone();
    let said = Arc::new(move |n| {
        if let Ok(n) = serde_json::to_value(&n) {
            v.say(&n);
        }
    });
    let bus = std::thread::Builder::new().name("bus".into());
    let made = bus.stack_size(1 << 20).spawn(move || {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build();
        let rt = rt.expect("a runtime");
        rt.block_on(async {
            let player = mpris::start(said);
            while let Some(a) = rx.recv().await {
                match a {
                    Ask::Tell(t) => player.tell(t),
                    Ask::Lists => player.lists(),
                    Ask::Songs(l) => player.songs(l),
                }
            }
        });
    });
    if let Err(e) = made {
        eprintln!("foyer-spotify: {e}");
        std::process::exit(1);
    }
    let (a, b) = INTERFACE;
    serve(&voice, &format!("{a}.{b}"), VERSION, |v| {
        // (what a later Foyer asks and this one does not know is nothing to it)
        if let Ok(a) = serde_json::from_value(v) {
            let _ = tx.send(a);
        }
    });
}
