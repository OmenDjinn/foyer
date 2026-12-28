//! Which thread is the UI thread (spec 9: the UI thread never touches a database, a file, a process
//! or a lock that can wait). `main` marks its thread with [`mark_ui`] once, before the window is
//! built; work that may block (the identity scan, `Hub::make_identity`) asserts in a debug build
//! that it does not run there. A marked thread must not look for sound files either
//! (`lco_audio::chain::ban_lookups_here`). Unit tests do not mark their threads, except the ones that check
//! the assertions (`ui_identity_off_ui_thread`, the one below).
//!
//! The spec names this `lco_core::thread::mark_ui`; it lives here until the owners of `lco-state`
//! and `lco-core` take it (both need it for their own `debug_assert!`s, and only `lco-base` is a
//! crate that both depend on; see the record of ui-m1).

use std::cell::Cell;

thread_local! {
    static UI: Cell<bool> = const { Cell::new(false) };
}

/// This thread is the UI thread (called by `main` only).
pub fn mark_ui() {
    UI.with(|u| u.set(true));
    lco_audio::chain::ban_lookups_here();
}

/// Is this the thread that [`mark_ui`] marked?
#[cfg(test)]
pub fn is_ui() -> bool {
    UI.with(|u| u.get())
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_the_marked_thread_is_the_ui_thread() {
        assert!(!super::is_ui(), "a test thread is not marked");
        let other = std::thread::spawn(|| {
            super::mark_ui();
            super::is_ui()
        });
        assert!(other.join().unwrap(), "the marked thread is");
        assert!(!super::is_ui(), "the mark is per thread");
    }

    /// The UI thread never looks for a sound file (review p6a-rv-safety-5): in a debug build the app fails
    /// when it does.
    #[cfg(debug_assertions)]
    #[test]
    fn the_marked_thread_cannot_look_for_sound_files() {
        let look = || lco_audio::chain::songs_in(std::path::Path::new("/nowhere"));
        assert!(std::thread::spawn(look).join().is_ok());
        let marked = std::thread::spawn(move || {
            super::mark_ui();
            look()
        });
        assert!(marked.join().is_err());
    }
}
