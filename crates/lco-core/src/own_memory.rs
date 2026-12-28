//! This process's own memory while something else has the screen, a game most of all
//! (`research/gameplay-ram-options.md`, chosen 2026-12-26).
//!
//! The console keeps about 330 MB of private memory (the compiled theme, the pictures, the graphics driver's) that
//! nothing reads while it is behind a game, and the waiting in-game overlay about 40 MB. [`move_out`] asks the kernel to
//! move it to compressed memory (zram), about five to one. [`bring_back`] reads it in again on several threads when the
//! player is on the way back, so that the frames find it in place ([`bring_back_calmly`]: on two, while something else
//! draws); what Linux swapped out by itself, in a game that needed the memory, comes in by the same calls.
//!
//! Both are plain `madvise` calls on the process's own memory (`MADV_PAGEOUT`, `MADV_POPULATE_READ`): they need no
//! right and change no content, and a page that is used meanwhile comes back by itself. Nothing is moved unless the swap
//! that the kernel writes to first is zram ([`ready`]): from a disk the way back would be slow.
//!
//! And at any time: [`free_holes`] lets the kernel free what the process gave back of its huge pages.
//!
//! The overlay is a process of its own and moves its own memory, at the console's word ([`Word`], [`listen`]).
//! SPDX-License-Identifier: GPL-3.0-only

use std::ops::Range;
use std::os::unix::fs::FileExt;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::memory_log;

/// One call covers at most this much, about a millisecond's work: another thread of this process that maps or unmaps
/// memory waits for the call to end.
const CHUNK: usize = 256 << 10;
/// After so much work the thread that moves memory out rests...
const SLICE: Duration = Duration::from_millis(3);
/// ... for this many times as long as it worked: the CPU is the game's.
const RESTS: u32 = 2;
/// The priority of that thread (nice). Not the lowest: a call that waits for a CPU holds up the threads that map memory.
const NICE: i32 = 10;
/// The threads that read memory in take it in parts of this size.
const WINDOW: usize = 4 << 20;
/// The zram must have this much room left (bytes).
const ROOM: u64 = 1 << 30;
/// A huge page of the kernel.
const HUGE: usize = 2 << 20;
/// A mapping larger than this is an address range somebody reserved, not memory that is used.
const RESERVED: usize = 8 << 30;

/// Why nothing is moved out on this machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum No {
    /// The kernel does not know the two calls (Linux 5.14 has both).
    Kernel,
    /// The kernel would write to this swap first, and it is not zram (empty: there is no swap).
    NotZram(String),
    /// The zram has only this much room left (bytes).
    Full(u64),
    /// `/proc/swaps` could not be read.
    Unreadable(String),
}

impl std::fmt::Display for No {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            No::Kernel => write!(f, "this kernel cannot do it"),
            No::NotZram(s) if s.is_empty() => write!(f, "there is no swap"),
            No::NotZram(s) => write!(f, "the first swap is {s}, not zram"),
            No::Full(n) => write!(f, "zram has only {} MB of room", n >> 20),
            No::Unreadable(e) => write!(f, "/proc/swaps: {e}"),
        }
    }
}

/// Is the swap that the kernel writes to first zram, with room? `swaps`: the text of `/proc/swaps`.
fn zram_first(swaps: &str) -> Result<(), No> {
    // Filename  Type  Size  Used  Priority (sizes in KiB)
    let l: Vec<(&str, u64, i64)> = swaps
        .lines()
        .skip(1)
        .filter_map(|l| {
            let w: Vec<&str> = l.split_whitespace().collect();
            let [name, _, size, used, priority] = w[..] else {
                return None;
            };
            let free = size.parse::<u64>().ok()?.checked_sub(used.parse().ok()?)?;
            Some((name, free << 10, priority.parse().ok()?))
        })
        .collect();
    let Some(top) = l.iter().map(|s| s.2).max() else {
        return Err(No::NotZram(String::new()));
    };
    // swaps of the same priority are written to in turns
    let first = || l.iter().filter(|s| s.2 == top);
    if let Some(s) = first().find(|s| !s.0.starts_with("/dev/zram")) {
        return Err(No::NotZram(s.0.to_string()));
    }
    let room = first().map(|s| s.1).sum();
    if room < ROOM {
        Err(No::Full(room))
    } else {
        Ok(())
    }
}

/// May this process move its memory out here and now?
pub fn ready() -> Result<(), No> {
    // SAFETY: a call for no bytes touches no memory; it only says whether the kernel knows the advice
    let knows = |advice| unsafe { libc::madvise(std::ptr::null_mut(), 0, advice) == 0 };
    if !knows(libc::MADV_PAGEOUT) || !knows(libc::MADV_POPULATE_READ) {
        return Err(No::Kernel);
    }
    let swaps =
        std::fs::read_to_string("/proc/swaps").map_err(|e| No::Unreadable(e.to_string()))?;
    zram_first(&swaps)
}

/// A value in kB of `/proc/self/status` or `/proc/meminfo` (`RssAnon:`), in bytes.
pub(crate) fn value(text: &str, key: &str) -> Option<u64> {
    let v = text.lines().find_map(|l| l.strip_prefix(key))?;
    Some(v.split_whitespace().next()?.parse::<u64>().ok()? << 10)
}

/// This process's private memory in RAM, and how much of its memory lies in swap (bytes).
fn sizes() -> (u64, u64) {
    let t = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let v = |key| value(&t, key).unwrap_or(0);
    (v("RssAnon:"), v("VmSwap:"))
}

/// The process's own memory in the text of `/proc/self/maps`: private, readable, and of no file. The first thread's
/// stack and the kernel's own pages have a name and stay.
fn ranges(maps: &str) -> Vec<Range<usize>> {
    maps.lines()
        .filter_map(|l| {
            // 7f12a000-7f12c000 rw-p 00000000 00:00 0    [heap]
            let mut w = l.split_ascii_whitespace();
            let (from, to) = w.next()?.split_once('-')?;
            let perms = w.next()?.as_bytes();
            let inode = w.nth(2)?;
            let name = w.next().unwrap_or("");
            let own = perms.first() == Some(&b'r')
                && perms.get(3) == Some(&b'p')
                && inode == "0"
                && (name.is_empty() || name == "[heap]" || name.starts_with("[anon"));
            let r = usize::from_str_radix(from, 16).ok()?..usize::from_str_radix(to, 16).ok()?;
            (own && !r.is_empty() && r.len() <= RESERVED).then_some(r)
        })
        .collect()
}

/// [`ranges`] of this process as it is now.
fn here() -> Vec<Range<usize>> {
    ranges(&std::fs::read_to_string("/proc/self/maps").unwrap_or_default())
}

/// `r` in pieces of at most `size` bytes, none across a boundary of it.
fn pieces(r: Range<usize>, size: usize) -> impl Iterator<Item = Range<usize>> {
    let mut at = r.start;
    std::iter::from_fn(move || {
        let from = at;
        at = ((from / size + 1) * size).min(r.end);
        (from < r.end).then_some(from..at)
    })
}

/// A page's entry in `/proc/self/pagemap` says: it lies in swap.
const SWAPPED: u64 = 1 << 62;
/// It is in RAM.
const PRESENT: u64 = 1 << 63;
/// It guards the end of a stack, says a newer kernel (with the bit of a page in swap): reading it fails.
const GUARD: u64 = 1 << 58;

fn swapped(e: u64) -> bool {
    e & (SWAPPED | GUARD) == SWAPPED
}

/// The runs of pages to read in: from a page in swap to the last one before a page that was never used (reading that one
/// would map a page of zeros for nothing) or that guards a stack. Pages in RAM in between cost nothing.
fn runs(entries: &[u64]) -> Vec<Range<usize>> {
    let mut out: Vec<Range<usize>> = Vec::new();
    // the last run may still grow
    let mut open = false;
    for (i, e) in entries.iter().enumerate() {
        if swapped(*e) {
            match out.last_mut().filter(|_| open) {
                Some(r) => r.end = i + 1,
                None => out.push(i..i + 1),
            }
            open = true;
        } else if e & PRESENT == 0 {
            open = false;
        }
    }
    out
}

fn page() -> usize {
    // SAFETY: sysconf only reads a constant of the system
    usize::try_from(unsafe { libc::sysconf(libc::_SC_PAGESIZE) }).unwrap_or(4096)
}

/// Tell the kernel what is to become of this process's memory in `r`: [`libc::MADV_PAGEOUT`],
/// [`libc::MADV_POPULATE_READ`] or [`libc::MADV_COLD`], nothing else.
fn advise(r: &Range<usize>, advice: i32) {
    // SAFETY: none of them changes what the memory holds, and nobody has to hold off from it meanwhile. What cannot be
    // moved or split (a driver has it pinned) stays as it is, and where another thread unmapped it the call gives an
    // error; what another thread mapped there since is this process's memory as well
    unsafe { libc::madvise(r.start as *mut libc::c_void, r.len(), advice) };
}

/// Does the kernel make huge pages of any memory by itself?
fn makes_huge_pages() -> bool {
    std::fs::read_to_string("/sys/kernel/mm/transparent_hugepage/enabled")
        .is_ok_and(|t| t.contains("[always]"))
}

/// Let the kernel free what this process gave back of its huge pages. It makes large memory of pages of 2 MB by itself,
/// which is quicker, and keeps such a page whole while any part of it is used, until memory runs short: 180 MB that
/// counted as used in the console at rest, in no figure of the process (measured 2026-12-27,
/// `research/gameplay-ram-options.md`). Told that a page with such holes is cold, it splits it and frees them. A page
/// in full use stays huge; it and all else is marked cold until it is used again, and nothing loses what it holds.
///
/// For a thread that nobody waits for, right after the allocator gave its free pages back: 20 ms for 400 MB, the
/// longest call 0.3 ms. Returns how long the longest one took.
pub fn free_holes() -> Duration {
    if makes_huge_pages() {
        split(&here())
    } else {
        Duration::ZERO
    }
}

/// [`free_holes`] in `l`.
fn split(l: &[Range<usize>]) -> Duration {
    // a call for a whole huge page leaves it whole, one for a part of it would split it
    l.iter()
        .cloned()
        .flat_map(|r| pieces(r, HUGE))
        .map(|p| {
            let t = Instant::now();
            advise(&p, libc::MADV_COLD);
            t.elapsed()
        })
        .max()
        .unwrap_or_default()
}

fn locked<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What a move out did.
#[derive(Debug, Default)]
struct Moved {
    /// from the first call to the last, with the rests
    took: Duration,
    /// the longest call
    longest: Duration,
    /// the memory was asked back before it was through
    ended: bool,
}

/// Moves memory out and back, one at a time. Asking it back ends the move that is on its way, out or back.
#[derive(Debug)]
struct Mover {
    /// held by the one that moves
    turn: Mutex<()>,
    /// how often the memory was asked back
    asked: Mutex<u64>,
    /// wakes a move out from its rest
    call: Condvar,
}

impl Mover {
    const fn new() -> Mover {
        Mover {
            turn: Mutex::new(()),
            asked: Mutex::new(0),
            call: Condvar::new(),
        }
    }

    /// How often the memory was asked back so far.
    fn asked(&self) -> u64 {
        *locked(&self.asked)
    }

    /// The memory is wanted: ends what is on its way (within a call), for the [`back`](Self::back) with this number.
    fn ask(&self) -> u64 {
        let mut n = locked(&self.asked);
        *n += 1;
        self.call.notify_all();
        *n
    }

    /// Move `l` out, unless and until it is asked back; `since`: what [`asked`](Self::asked) said when it was decided.
    fn out(&self, l: &[Range<usize>], since: u64) -> Moved {
        let _turn = locked(&self.turn);
        let mut m = Moved::default();
        let t = Instant::now();
        let mut worked = Duration::ZERO;
        for p in l.iter().cloned().flat_map(|r| pieces(r, CHUNK)) {
            if self.asked() != since {
                m.ended = true;
                break;
            }
            let c = Instant::now();
            advise(&p, libc::MADV_PAGEOUT);
            let took = c.elapsed();
            m.longest = m.longest.max(took);
            worked += took;
            if worked >= SLICE {
                let n = locked(&self.asked);
                let rest = std::mem::take(&mut worked) * RESTS;
                drop(self.call.wait_timeout_while(n, rest, |n| *n == since));
            }
        }
        m.took = t.elapsed();
        m
    }

    /// Read in what of `l` lies in swap, on `threads` threads; how many bytes that was. `mine`: the number
    /// [`ask`](Self::ask) gave; a later one ends this one and does the rest.
    fn back(&self, l: &[Range<usize>], threads: usize, mine: u64) -> u64 {
        let _turn = locked(&self.turn);
        let page = page();
        let windows: Vec<Range<usize>> =
            l.iter().cloned().flat_map(|r| pieces(r, WINDOW)).collect();
        let (next, bytes) = (AtomicUsize::new(0), AtomicU64::new(0));
        let work = || {
            let Ok(file) = std::fs::File::open("/proc/self/pagemap") else {
                return;
            };
            let mut raw = vec![0u8; WINDOW / page * 8];
            while let Some(w) = windows.get(next.fetch_add(1, Ordering::Relaxed)) {
                if self.asked() != mine {
                    return;
                }
                // what is no longer mapped reads as never used
                let raw = &mut raw[..w.len() / page * 8];
                if file
                    .read_exact_at(raw, (w.start / page) as u64 * 8)
                    .is_err()
                {
                    continue;
                }
                let entries: Vec<u64> = raw
                    .as_chunks()
                    .0
                    .iter()
                    .map(|e| u64::from_ne_bytes(*e))
                    .collect();
                for r in runs(&entries) {
                    let at = w.start + r.start * page..w.start + r.end * page;
                    for p in pieces(at, CHUNK) {
                        advise(&p, libc::MADV_POPULATE_READ);
                    }
                }
                let n = entries.iter().filter(|e| swapped(**e)).count();
                bytes.fetch_add((n * page) as u64, Ordering::Relaxed);
            }
        };
        std::thread::scope(|s| {
            for _ in 1..threads {
                // without the thread the others do its share
                let _ = std::thread::Builder::new()
                    .name("lco-memory".into())
                    .spawn_scoped(s, work);
            }
            work();
        });
        bytes.into_inner()
    }
}

/// The one of this process.
static OWN: Mover = Mover::new();
/// The private memory that stayed in RAM after the last [`move_out`]; 0: none was moved yet.
static LEFT: AtomicU64 = AtomicU64::new(0);

fn mb(bytes: u64) -> u64 {
    bytes >> 20
}

/// For the log, and for the record of the memory when there is one.
fn say(text: &str) {
    tracing::info!("{text}");
    memory_log::line(text);
}

fn spawn(name: &str, job: impl FnOnce() + Send + 'static) {
    if let Err(e) = std::thread::Builder::new().name(name.into()).spawn(job) {
        // it stays where it is; what is used comes in by itself
        tracing::warn!("own memory: no thread: {e}");
    }
}

/// Start to move this process's private memory to zram, on a thread that works a third of the time (300 MB take about
/// three seconds). Nothing happens where [`ready`] says no. [`bring_back`] ends it.
pub fn move_out() {
    let since = OWN.asked();
    spawn("lco-memory-out", move || {
        if let Err(no) = ready() {
            say(&format!("own memory: it stays in RAM: {no}"));
            return;
        }
        // SAFETY: plain integers; on Linux 0 is the calling thread alone
        unsafe { libc::setpriority(libc::PRIO_PROCESS, 0, NICE) };
        let (before, _) = sizes();
        let m = OWN.out(&here(), since);
        let (after, swap) = sizes();
        LEFT.store(after, Ordering::Relaxed);
        say(&format!(
            "own memory: {} MB in RAM before, {} MB after, {} MB in swap; {:.1} s, the longest call {:.1} ms{}",
            mb(before),
            mb(after),
            mb(swap),
            m.took.as_secs_f64(),
            m.longest.as_secs_f64() * 1000.0,
            if m.ended { "; it was asked back" } else { "" }
        ));
    });
}

/// Since the last [`move_out`], more than `by` bytes have come back by themselves.
pub fn grown(by: u64) -> bool {
    let left = LEFT.load(Ordering::Relaxed);
    left > 0 && sizes().0 > left + by
}

/// How many threads read memory in that somebody waits for: half of the CPU's, six at most.
fn threads() -> usize {
    std::thread::available_parallelism().map_or(1, |n| (n.get() / 2).clamp(1, 6))
}

/// And when nobody does yet, but something else draws meanwhile.
const CALM: usize = 2;

/// Read everything of this process that lies in zram in again, on threads of its own (300 MB take less than a tenth of
/// a second); returns at once. With nothing in swap this is one look at `/proc`. When memory is so short that something
/// else would have to go for it, or the swap is on a disk, it stays, and what is used comes in by itself.
pub fn bring_back() {
    back_on(threads());
}

/// [`bring_back`] on two threads, for something else that draws meanwhile (300 MB take about a fifth of a second). A
/// [`bring_back`] that comes before it is through does the rest.
pub fn bring_back_calmly() {
    back_on(threads().min(CALM));
}

fn back_on(threads: usize) {
    let mine = OWN.ask();
    spawn("lco-memory", move || {
        let (_, swap) = sizes();
        if swap == 0 {
            return;
        }
        // from a disk only what is used, as ever: all of it at once would hold up the game's own reading
        match ready() {
            Ok(()) | Err(No::Full(_)) => {}
            Err(_) => return,
        }
        let free = std::fs::read_to_string("/proc/meminfo")
            .ok()
            .and_then(|t| value(&t, "MemAvailable:"));
        if free.is_some_and(|f| f / 4 < swap) {
            say(&format!(
                "own memory: {} MB stay in swap, memory is short",
                mb(swap)
            ));
            return;
        }
        let t = Instant::now();
        let bytes = OWN.back(&here(), threads, mine);
        say(&format!(
            "own memory: {} MB of {} MB in swap read in again in {:.0} ms",
            mb(bytes),
            mb(swap),
            t.elapsed().as_secs_f64() * 1000.0
        ));
    });
}

/// What the console says to its waiting overlay about that process's memory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Word {
    /// Nobody asked for the console or the overlay for a while: [`move_out`].
    Rest,
    /// The overlay may show in a moment, its button went down: [`bring_back_calmly`]. It is small enough to be back
    /// before the button comes up, and as often as not the press is a chord in the middle of a game.
    Wake,
}

impl Word {
    /// The signal that says it. Its default is the end of the process: only for one that [`listen`]s, or that was
    /// started with it blocked and will.
    pub fn signal(self) -> i32 {
        libc::SIGRTMIN()
            + match self {
                Word::Rest => 1,
                Word::Wake => 2,
            }
    }
}

/// Follow the console's [`Word`]s on a thread of its own, as long as the process lives. For the first thread, before it
/// starts another: from here on every new one has the two signals blocked, so that they wait for this one.
pub fn listen() {
    // SAFETY: plain signal calls on a set of our own
    let set = unsafe {
        let mut set: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        libc::sigaddset(&mut set, Word::Rest.signal());
        libc::sigaddset(&mut set, Word::Wake.signal());
        libc::pthread_sigmask(libc::SIG_BLOCK, &set, std::ptr::null_mut());
        set
    };
    spawn("lco-memory-word", move || {
        loop {
            // SAFETY: `set` is ours, and what else is known of the signal is not asked for
            let got = unsafe { libc::sigwaitinfo(&set, std::ptr::null_mut()) };
            if got == Word::Rest.signal() {
                move_out();
            } else if got == Word::Wake.signal() {
                bring_back_calmly();
            } else if std::io::Error::last_os_error().raw_os_error() != Some(libc::EINTR) {
                return;
            }
        }
    });
}

#[cfg(test)]
#[path = "own_memory_tests.rs"]
mod tests;
