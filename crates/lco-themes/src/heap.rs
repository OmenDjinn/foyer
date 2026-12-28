//! Giving freed memory back to the system.
//!
//! glibc keeps what a program frees in the arena it came from, and hands a new thread whatever arena
//! is free at that moment. Compiling a theme leaves about 60 MB of free blocks behind (release
//! build), and every switch compiles on a thread of its own: after 20 switches of the running app
//! 1 GB lay in 16 arenas, used by nothing (measured hidden, p6a-memleak). `malloc_trim(0)` returns
//! the whole free pages of every arena.
//!
//! A program with an allocator of its own sets what a trim does with [`set_trim`]: lutris-console
//! runs jemalloc and purges its arenas instead (crates/lco-ui/src/alloc.rs).

use std::sync::OnceLock;

/// What [`trim`] calls instead of glibc's `malloc_trim`, once a program set it.
static TRIM: OnceLock<fn()> = OnceLock::new();

/// Let the program's own allocator do the trims: [`trim`] calls `f` from now on instead of glibc's
/// `malloc_trim(0)`. Set once, at the start, before any thread trims; a second call changes nothing.
pub fn set_trim(f: fn()) {
    let _ = TRIM.set(f);
}

/// Hand the allocator's free pages back to the system: what [`set_trim`] set, else glibc's
/// `malloc_trim(0)` (a no-op where the C library is not glibc). glibc's takes 2 to 4 ms in the
/// running app after a compile and holds each arena's lock while it works on it, so it is called
/// on worker threads only (and by the standby overlay before it waits, when nothing is shown yet).
pub fn trim() {
    if let Some(f) = TRIM.get() {
        f();
        return;
    }
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    // SAFETY: malloc_trim takes no pointers; it walks glibc's own free lists under the arenas'
    // locks and only returns pages no allocation uses
    unsafe {
        libc::malloc_trim(0);
    }
}

/// [`trim`] with one debug line that says how long it took; `what` left the free memory behind.
pub fn trim_after(what: &str) {
    let t = std::time::Instant::now();
    trim();
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    tracing::debug!("heap trim after {what}: {ms:.1} ms");
}
