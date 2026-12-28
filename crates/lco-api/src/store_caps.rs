//! The caps of a theme's `ThemeStore` (phase 6a, spec 3.5): at most 256 keys per theme, 256 bytes per key and
//! 4096 bytes per value. The API host applies them the moment a theme calls `ThemeStore.set`, and the saved
//! keys pass through them when they are read; the rest of the store (load, debounce, writes) is
//! `crate::theme_store` in the app.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};

/// Keys per theme.
pub const MAX_KEYS: usize = 256;
/// Bytes per key.
pub const MAX_KEY: usize = 256;
/// Bytes per value.
pub const MAX_VALUE: usize = 4096;
/// A refusal was logged since the last load (one line, not one per refused write).
static REFUSAL_SAID: AtomicBool = AtomicBool::new(false);

/// Put `key` in the store when the caps allow it; false (and one log line per load) when not. Called by the
/// API host the moment a theme calls `ThemeStore.set`, so a refused value is never seen by `ThemeStore.get`
/// either.
pub fn admit(map: &mut HashMap<String, String>, key: &str, value: &str) -> bool {
    let fits = key.len() <= MAX_KEY
        && value.len() <= MAX_VALUE
        && (map.contains_key(key) || map.len() < MAX_KEYS);
    if fits {
        map.insert(key.to_string(), value.to_string());
    } else if !REFUSAL_SAID.swap(true, Ordering::SeqCst) {
        let shown: String = key.chars().take(60).collect();
        tracing::warn!(
            "ThemeStore key '{shown}' refused: a theme keeps at most {MAX_KEYS} keys of at most {MAX_KEY} bytes, \
             with values of at most {MAX_VALUE} bytes"
        );
    }
    fits
}

/// The store was loaded again: the next refusal is logged again.
pub fn loaded() {
    REFUSAL_SAID.store(false, Ordering::SeqCst);
}
