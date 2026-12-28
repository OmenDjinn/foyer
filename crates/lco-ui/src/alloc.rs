//! The allocator: jemalloc for the whole process, Rust and the C and C++ libraries alike (Skia, the GPU driver,
//! fontconfig: the override feature replaces the C library's `malloc`), set up so that freed memory goes back to the
//! system within about a second. Measured against glibc's malloc on 2026-12-20 (research/ram-plan-2026-12-20.md, runs
//! `je2-*`): 50 to 160 MB less PSS (the most on the Games channel, where glibc kept the pictures of a key burst until
//! 5 s after the last press), the theme compile about 60 ms faster and frames a little faster.
//!
//! A build without the `jemalloc` feature (`cargo build --no-default-features -p lco-ui`, for heaptrack, which follows
//! glibc's malloc) keeps the system allocator and glibc's `malloc_trim`.
//! SPDX-License-Identifier: GPL-3.0-only

#[cfg(feature = "jemalloc")]
mod imp {
    use std::ffi::{CStr, c_char, c_void};
    // the jemalloc-sys crate must be named in the program for its malloc to replace the C library's (override feature)
    use tikv_jemalloc_sys as _;

    #[global_allocator]
    static GLOBAL: tikv_jemallocator::Jemalloc = tikv_jemallocator::Jemalloc;

    /// A C string pointer that can live in a `static`.
    #[repr(transparent)]
    pub struct Conf(*const c_char);
    // SAFETY: it points to a 'static string that nothing writes
    unsafe impl Sync for Conf {}

    /// jemalloc's built-in options, read once at its first allocation (`MALLOC_CONF` in the environment is read after
    /// them and wins). A background thread returns freed pages after 1 s (`dirty_decay_ms`), straight to the system
    /// (`muzzy_decay_ms` 0: no lazy MADV_FREE stage that would still count as resident), from 2 arenas (the default,
    /// 4 per CPU, keeps more free memory spread over arenas nobody uses).
    #[unsafe(export_name = "malloc_conf")]
    pub static MALLOC_CONF: Conf =
        Conf(c"background_thread:true,dirty_decay_ms:1000,muzzy_decay_ms:0,narenas:2".as_ptr());

    /// Every arena's free pages back to the system now (`arena.<MALLCTL_ARENAS_ALL>.purge`).
    pub fn purge() {
        // SAFETY: a command without values: no old or new value pointers are passed
        unsafe {
            tikv_jemalloc_sys::mallctl(
                c"arena.4096.purge".as_ptr(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                0,
            );
        }
    }

    /// One value of jemalloc's `opt.*` / `version` names, `T` being its C type (`v` is only the starting value).
    fn read<T>(name: &CStr, mut v: T) -> Option<T> {
        let mut len = std::mem::size_of::<T>();
        // SAFETY: `v` is a T and `len` its size, as mallctl expects for a read of a T-typed name
        let rc = unsafe {
            tikv_jemalloc_sys::mallctl(
                name.as_ptr(),
                (&raw mut v).cast::<c_void>(),
                &raw mut len,
                std::ptr::null_mut(),
                0,
            )
        };
        (rc == 0).then_some(v)
    }

    /// The settings jemalloc took, for the log: proof that the built-in options above were read.
    pub fn describe() -> String {
        // a value that cannot be read shows as "?", never as a plausible default
        let shown = |v: Option<String>| v.unwrap_or_else(|| "?".into());
        let version = shown(
            read(c"version", std::ptr::null::<c_char>())
                .filter(|p| !p.is_null())
                // SAFETY: jemalloc's version name is a 'static NUL-terminated string
                .map(|p| unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()),
        );
        let narenas = shown(read(c"opt.narenas", 0u32).map(|n| n.to_string()));
        let background =
            shown(read(c"background_thread", false).map(|b| if b { "on" } else { "off" }.into()));
        let dirty = shown(read(c"opt.dirty_decay_ms", 0isize).map(|n| n.to_string()));
        let muzzy = shown(read(c"opt.muzzy_decay_ms", 0isize).map(|n| n.to_string()));
        format!(
            "jemalloc {version}: {narenas} arenas, background thread {background}, dirty decay {dirty} ms, muzzy decay {muzzy} ms"
        )
    }
}

/// Make the app's trims ([`lco_themes::heap::trim`]) purge jemalloc's arenas instead of calling glibc's
/// `malloc_trim`. Called at the start, before any thread trims; silent (the log goes to stdout, which `--version`
/// and the command-line entries use).
pub fn install() {
    #[cfg(feature = "jemalloc")]
    lco_themes::heap::set_trim(imp::purge);
}

/// Which allocator runs and with which settings, for the start's log line.
pub fn describe() -> String {
    #[cfg(feature = "jemalloc")]
    return imp::describe();
    #[cfg(not(feature = "jemalloc"))]
    return "the system's malloc".into();
}

#[cfg(all(test, feature = "jemalloc"))]
mod tests {
    #[test]
    fn jemalloc_runs_with_the_built_in_options() {
        let d = super::imp::describe();
        assert!(d.starts_with("jemalloc 5."), "{d}");
        // MALLOC_CONF in the environment (or /etc/malloc.conf) is read after the built-in options and wins
        if std::env::var_os("MALLOC_CONF").is_some()
            || std::path::Path::new("/etc/malloc.conf").exists()
        {
            return;
        }
        assert!(d.contains(": 2 arenas,"), "{d}");
        assert!(d.contains("dirty decay 1000 ms, muzzy decay 0 ms"), "{d}");
    }

    #[test]
    fn purge_runs() {
        // a big block freed, then purged: nothing to see but that the command is accepted
        drop(vec![1u8; 8 << 20]);
        super::imp::purge();
    }
}
