//! The overlay's sounds: it has no audio, the console plays them. A slot name goes to the console's
//! socket as one datagram, never blocking; a sound that cannot be sent is dropped.
//! SPDX-License-Identifier: GPL-3.0-only
use lco_core::guide_sound::{self, SoundSender};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

static SENDER: OnceLock<Option<SoundSender>> = OnceLock::new();
static SOFT: AtomicBool = AtomicBool::new(false);

/// The real overlay process asks for its sounds to go out (previews and tests do not: they would
/// play on the machine's console).
pub fn enable() {
    SENDER.get_or_init(|| SoundSender::to(guide_sound::sound_path()));
}

/// From now on the sounds are softer (a clip with sound plays in the Share tab), or as loud as ever again.
pub fn soft(on: bool) {
    SOFT.store(on, Ordering::Relaxed);
}

/// Play this slot (the console's own sound of it), if the sounds are on.
pub fn play(slot: &str) {
    if let Some(Some(s)) = SENDER.get() {
        let _ = if SOFT.load(Ordering::Relaxed) {
            s.send_soft(slot)
        } else {
            s.send(slot)
        };
    }
}

/// Tells the console that the controller layouts were saved. Without this word it finds out within a second.
pub fn layouts_saved() {
    if let Some(Some(s)) = SENDER.get() {
        let _ = s.send_layouts_saved();
    }
}

/// Tells the console that it comes next: it lets the game's picture go dark behind this overlay (1.51).
pub fn console_next() {
    if let Some(Some(s)) = SENDER.get() {
        let _ = s.send_console_next();
    }
}

/// Tells the console what the user did with the list of notices, or what there is for it (1.49).
pub fn ask(a: &lco_core::notices::Ask) {
    if let Some(Some(s)) = SENDER.get()
        && !s.send_ask(a)
    {
        tracing::debug!("notices: the console did not get {a:?}");
    }
}

/// Hands a press on the card of the song to the console, which has the music player (1.49).
pub fn press(id: &str) {
    if let Some(Some(s)) = SENDER.get()
        && !s.send_press(id)
    {
        tracing::debug!("music: the console did not get {id:?}");
    }
}

/// Sends a command to the web browser through the console (it owns the link to the browser's
/// helper). False when it could not be sent (no console socket, or a preview).
pub fn send_web(cmd: &lco_core::browser::link::Cmd) -> bool {
    matches!(SENDER.get(), Some(Some(s)) if s.send_web(cmd))
}
