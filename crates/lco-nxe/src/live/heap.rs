//! Giving freed memory back to the system when nobody is pressing anything. The theme compiler's trees (about 90 MB
//! once the theme is built, read by nothing) are dropped a slice at a time, under a millisecond each, between frames
//! soon after the start; whole at once when the window is not in front. The allocator keeps some of what the program
//! frees (those trees, pictures that went out of the caches); the trim (`lco_themes::heap::trim`: a purge of jemalloc's
//! arenas in lutris-console, which also returns pages by itself after a second, else glibc's `malloc_trim(0)`) hands
//! the free pages back, and the kernel frees what it holds of them in huge pages (`lco_core::own_memory::free_holes`).
//! It runs on a thread of its own and only after 5 s without a press, so it never stands in the way of a move.
//! While a game has the screen, the pictures kept for the games beside the one in front go too, and so do the textures
//! Skia keeps on the GPU that nothing holds (that video memory is the game's); they are asked for and uploaded again
//! when the window is back in front.
//! SPDX-License-Identifier: GPL-3.0-only
use super::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// so long after the last press
const QUIET: Duration = Duration::from_secs(5);
/// so long without a press, and the screen is not watched (attract mode is off)
const UNSEEN: Duration = Duration::from_secs(300);
/// without a press, again when the memory grew by so much since (pictures of attract mode)
const GROWN: u64 = 32 * 1024 * 1024;
/// a slice of the compiler's trees holds this thread at most about this long (one element or syntax node at least)
const SLICE: Duration = Duration::from_micros(500);
/// between two slices
const PACE: Duration = Duration::from_millis(20);
/// so long with the window not in front (a game has the screen): the pictures of the games beside the one in front go,
/// and the textures Skia keeps on the GPU that nothing holds
const AWAY: Duration = Duration::from_secs(8);

#[derive(Default)]
pub(super) struct Heap {
    /// the press the last trim came after
    after: Cell<Option<Instant>>,
    /// resident memory right after it was asked for
    rss: Cell<u64>,
    busy: Arc<AtomicBool>,
    /// the compiler's trees are gone
    freed: Cell<bool>,
    /// drops them a slice at a time
    slicer: Timer,
    /// slices so far: how many, their time together, the longest
    slices: Cell<(u32, Duration, Duration)>,
    /// since when the window is not in front
    away: Cell<Option<Instant>>,
    /// the neighbours' pictures and Skia's free textures are gone (asked for again when the window is in front)
    pruned: Cell<bool>,
}

/// This process's resident memory in bytes, from `/proc/self/statm`.
fn rss() -> Option<u64> {
    let text = std::fs::read_to_string("/proc/self/statm").ok()?;
    let pages: u64 = text.split_whitespace().nth(1)?.parse().ok()?;
    // SAFETY: sysconf only reads a constant of the system
    let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
    Some(pages * u64::try_from(page).ok()?)
}

impl Live {
    /// Every second: trim once after each burst of presses (and the first time after the start), or when the memory
    /// grew a lot while nobody pressed.
    pub(super) fn heap_tick(&self) {
        let h = &self.heap;
        let last = self.last_input.get();
        // the theme compiler's trees: in slices between frames, or at once (about 20 ms) while nobody looks
        let unseen = !self.focused.get() || (last.elapsed() > UNSEEN && !self.attract_on());
        if !h.freed.get() {
            if unseen {
                h.freed.set(true);
                h.slicer.stop();
                if slint_interpreter::free_compiler_trees() {
                    h.after.set(None);
                }
            } else if !h.slicer.running() {
                h.slicer.start(TimerMode::Repeated, PACE, || {
                    if let Some(l) = LIVE.with_borrow(std::rc::Weak::upgrade) {
                        l.heap_slice();
                    }
                });
            }
        }
        // the pictures of the games beside the one in front (35 MB and more): not while a game has the screen
        if self.focused.get() {
            h.away.set(None);
            if h.pruned.replace(false) {
                self.hero_back();
            }
        } else {
            let since = h.away.get().unwrap_or_else(|| {
                let t = Instant::now();
                h.away.set(Some(t));
                t
            });
            if !h.pruned.get() && since.elapsed() >= AWAY {
                h.pruned.set(true);
                self.hero_prune();
                h.after.set(None);
                // what Skia keeps on the GPU and nothing holds goes too (up to 256 MB at rest): the game gets that video
                // memory, and the first frames back upload what they show again
                let (before, after) =
                    i_slint_renderer_skia::wgpu_30_surface::purge_gpu_while_away();
                if before > 0 {
                    tracing::info!(
                        "Skia's GPU cache emptied while away: it held {} MiB, keeps {} MiB",
                        before >> 20,
                        after >> 20
                    );
                } else {
                    tracing::debug!("Skia's GPU cache: no window surface to empty while away");
                }
            }
        }
        if last.elapsed() < QUIET || h.busy.load(Ordering::Relaxed) {
            return;
        }
        let now = rss().unwrap_or(0);
        if h.after.get() == Some(last) && now < h.rss.get() + GROWN {
            return;
        }
        h.after.set(Some(last));
        h.busy.store(true, Ordering::Relaxed);
        let busy = h.busy.clone();
        let spawned = std::thread::Builder::new()
            .name("nxe-trim".into())
            .spawn(move || {
                let before = memory_log::group();
                let t = Instant::now();
                lco_themes::heap::trim();
                let trimmed = t.elapsed();
                let longest = lco_core::own_memory::free_holes();
                let holes = t.elapsed() - trimmed;
                tracing::debug!(
                    "heap trim: {:.1} ms, and {:.1} ms for the holes in huge pages",
                    trimmed.as_secs_f64() * 1000.0,
                    holes.as_secs_f64() * 1000.0
                );
                memory_log::trimmed(before, trimmed, holes, longest);
                busy.store(false, Ordering::Relaxed);
            });
        if spawned.is_err() {
            h.busy.store(false, Ordering::Relaxed);
        }
        // what it will be after the trim is not known yet: the next growth is measured from before it
        h.rss.set(now);
    }
    /// Every 20 ms until they are gone: a slice of the compiler's trees.
    fn heap_slice(&self) {
        let h = &self.heap;
        let t = Instant::now();
        let more = slint_interpreter::free_some_compiler_trees(SLICE);
        let took = t.elapsed();
        let (n, total, longest) = h.slices.get();
        h.slices.set((n + 1, total + took, longest.max(took)));
        if more {
            return;
        }
        h.slicer.stop();
        h.freed.set(true);
        // their pages go back to the system with the next trim
        h.after.set(None);
        let (n, total, longest) = h.slices.get();
        tracing::info!(
            "compiler trees freed in {n} slices: {:.1} ms in all, the longest {:.2} ms",
            total.as_secs_f64() * 1000.0,
            longest.as_secs_f64() * 1000.0
        );
    }
}
