use super::*;

const HEAD: &str = "Filename\t\t\t\tType\t\tSize\t\tUsed\t\tPriority\n";

fn swaps(lines: &[&str]) -> Result<(), No> {
    zram_first(&format!("{HEAD}{}\n", lines.join("\n")))
}

#[test]
fn only_zram_with_room_is_written_to() {
    // this PC: zram first, the disk only when it is full
    let zram = "/dev/zram0   partition\t32505852\t1048576\t100";
    let disk = "/dev/nvme1n1p4   partition\t16777212\t0\t-1";
    assert_eq!(swaps(&[zram, disk]), Ok(()));
    assert_eq!(swaps(&[disk, zram]), Ok(()));
    assert_eq!(swaps(&[]), Err(No::NotZram(String::new())));
    assert_eq!(swaps(&[disk]), Err(No::NotZram("/dev/nvme1n1p4".into())));
    // a disk or a file in front of it, or in turns with it
    let file = "/swap/swapfile file\t8388604\t0\t100";
    assert_eq!(
        swaps(&[zram, file]),
        Err(No::NotZram("/swap/swapfile".into()))
    );
    let ahead = "/dev/sda2 partition\t8388604\t0\t200";
    assert_eq!(swaps(&[zram, ahead]), Err(No::NotZram("/dev/sda2".into())));
    // nearly full: 1 GB less 4 kB
    let full = "/dev/zram0 partition\t4194304\t3145732\t100";
    assert_eq!(swaps(&[full, disk]), Err(No::Full((1 << 30) - 4096)));
    // two of them together have the room
    let half = "/dev/zram1 partition\t4194304\t3145732\t100";
    assert_eq!(swaps(&[full, half]), Ok(()));
    // a line of another shape is not taken for a swap
    assert_eq!(swaps(&["what is this"]), Err(No::NotZram(String::new())));
    for (no, words) in [
        (No::NotZram(String::new()), "there is no swap"),
        (
            No::NotZram("/dev/sda2".into()),
            "the first swap is /dev/sda2, not zram",
        ),
        (No::Full(512 << 20), "zram has only 512 MB of room"),
    ] {
        assert_eq!(no.to_string(), words);
    }
}

#[test]
fn the_ranges_are_the_private_memory_of_no_file() {
    let maps = "\
55d0c0000000-55d0c4000000 r-xp 00000000 00:1f 4711                       /home/u/.local/bin/lutris-console
55d0c5000000-55d0c5021000 rw-p 00000000 00:00 0                          [heap]
7f0000000000-7f0000200000 rw-p 00000000 00:00 0
7f0000200000-7f0000300000 ---p 00000000 00:00 0
7f0000300000-7f0000400000 rw-s 00000000 00:01 2050                       /memfd:wayland-shm (deleted)
7f0000400000-7f0000500000 rw-s 00000000 00:01 0
7f0000500000-7f0000600000 rw-p 00000000 00:06 1043                       /dev/nvidiactl
7f0000600000-7f0000700000 r--p 00000000 00:00 0                          [anon:jemalloc]
7f0000700000-7f0a00700000 rw-p 00000000 00:00 0
7ffc00000000-7ffc00021000 rw-p 00000000 00:00 0                          [stack]
7ffc000f0000-7ffc000f4000 r--p 00000000 00:00 0                          [vvar]
ffffffffff600000-ffffffffff601000 --xp 00000000 00:00 0                  [vsyscall]
";
    assert_eq!(
        ranges(maps),
        [
            0x55d0c5000000..0x55d0c5021000,
            0x7f0000000000..0x7f0000200000,
            0x7f0000600000..0x7f0000700000,
        ]
    );
    assert!(ranges("nothing of the kind\n\n12-zz rw-p 0 0 0").is_empty());
}

/// From where to where each range goes.
fn ends(l: impl IntoIterator<Item = Range<usize>>) -> Vec<(usize, usize)> {
    l.into_iter().map(|r| (r.start, r.end)).collect()
}

#[test]
fn the_pieces_end_at_the_boundaries() {
    let l = |r, size| ends(pieces(r, size));
    assert_eq!(l(0..0, 8), []);
    assert_eq!(l(3..3, 8), []);
    assert_eq!(l(0..8, 8), [(0, 8)]);
    assert_eq!(l(3..20, 8), [(3, 8), (8, 16), (16, 20)]);
    assert_eq!(l(8..9, 8), [(8, 9)]);
}

#[test]
fn only_what_lies_in_swap_is_read_in() {
    let (s, r, n) = (SWAPPED, PRESENT, 0);
    let runs = |l: &[u64]| ends(super::runs(l));
    assert_eq!(runs(&[]), []);
    assert_eq!(runs(&[n, r, n, r]), []);
    assert_eq!(runs(&[s, s, s]), [(0, 3)]);
    // over pages in RAM, never over one that was not used, and it ends with the last one in swap
    assert_eq!(runs(&[r, s, r, r, s, r, n]), [(1, 5)]);
    assert_eq!(runs(&[s, n, s, r, n, r, s]), [(0, 1), (2, 3), (6, 7)]);
    // the guard page of a stack is no memory
    let g = SWAPPED | GUARD;
    assert_eq!(runs(&[g, n, s, g, s]), [(2, 3), (4, 5)]);
}

#[test]
fn the_kernels_numbers_are_read() {
    let t = "Name:\tx\nVmSwap:\t     2048 kB\nRssAnon:\t  1024 kB\n";
    assert_eq!(value(t, "VmSwap:"), Some(2 << 20));
    assert_eq!(value(t, "RssAnon:"), Some(1 << 20));
    assert_eq!(value(t, "RssFile:"), None);
    assert!(sizes().0 > 0);
}

/// Private memory of a test's own, on a boundary of 2 MB, half of it never used.
struct Memory(*mut libc::c_void, usize, Range<usize>);

const HALF: usize = 8 << 20;

impl Memory {
    /// `size` bytes, none used yet.
    fn unused(size: usize) -> Memory {
        let len = size + HUGE;
        // SAFETY: a new mapping
        let p = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                len,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_PRIVATE | libc::MAP_ANONYMOUS | libc::MAP_NORESERVE,
                -1,
                0,
            )
        };
        assert_ne!(p, libc::MAP_FAILED);
        let from = (p as usize).next_multiple_of(HUGE);
        Memory(p, len, from..from + size)
    }
    fn new() -> Memory {
        let m = Memory::unused(2 * HALF);
        let from = m.2.start;
        // no huge pages: they would use the other half too
        // SAFETY: our own mapping, and nobody else knows its first half yet
        unsafe {
            libc::madvise(from as *mut _, 2 * HALF, libc::MADV_NOHUGEPAGE);
            for (i, w) in std::slice::from_raw_parts_mut(from as *mut u64, HALF / 8)
                .iter_mut()
                .enumerate()
            {
                *w = i as u64 ^ 0x5bd1_e995;
            }
        }
        m
    }
    fn whole(&self) -> bool {
        // SAFETY: our own mapping, written once in `new`
        unsafe { std::slice::from_raw_parts(self.2.start as *const u64, HALF / 8) }
            .iter()
            .enumerate()
            .all(|(i, w)| *w == i as u64 ^ 0x5bd1_e995)
    }
    /// Its pages in swap and in RAM.
    fn pages(&self) -> (usize, usize) {
        let page = page();
        let mut raw = vec![0u8; self.2.len() / page * 8];
        std::fs::File::open("/proc/self/pagemap")
            .unwrap()
            .read_exact_at(&mut raw, (self.2.start / page * 8) as u64)
            .unwrap();
        let count = |bit| {
            raw.as_chunks()
                .0
                .iter()
                .filter(|e| u64::from_ne_bytes(**e) & bit != 0)
                .count()
        };
        (count(SWAPPED), count(PRESENT))
    }
}

impl Drop for Memory {
    fn drop(&mut self) {
        // SAFETY: the mapping of `new`
        unsafe { libc::munmap(self.0, self.1) };
    }
}

#[test]
fn memory_goes_out_and_comes_back_as_it_was() {
    if let Err(no) = ready() {
        eprintln!("not tested here: {no}");
        return;
    }
    let (m, mover) = (Memory::new(), Mover::new());
    let l = [m.2.clone()];
    let all = HALF / page();
    assert_eq!(m.pages(), (0, all));
    // while another test starts a program, its child shares this process's memory until the exec, and the kernel leaves
    // shared pages where they are: so a few tries
    let mut now = (0, all);
    for _ in 0..20 {
        assert!(!mover.out(&l, mover.asked()).ended);
        now = m.pages();
        if now.0 >= all * 9 / 10 {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let (swap, ram) = now;
    if swap == 0 {
        eprintln!("not tested here: this process may not use the swap");
        return;
    }
    // the kernel may leave a page where it is, not many
    assert!(swap >= all * 9 / 10, "{swap} of {all} pages moved");
    assert_eq!(swap + ram, all);
    // back: all of it, and not a page of the half that was never used
    let bytes = mover.back(&l, 3, mover.ask());
    assert_eq!(bytes, (swap * page()) as u64);
    assert_eq!(m.pages(), (0, all));
    assert!(m.whole());
    // nothing is left to do
    assert_eq!(mover.back(&l, 3, mover.ask()), 0);
    // a page that is used comes back without being asked for
    mover.out(&l, mover.asked());
    assert!(m.whole());
    assert_eq!(m.pages(), (0, all));
}

#[test]
fn asking_it_back_ends_what_is_on_its_way() {
    if ready().is_err() {
        return;
    }
    let (m, mover) = (Memory::new(), Mover::new());
    let l = [m.2.clone()];
    let all = HALF / page();
    // asked back between the decision and the first call: nothing goes out
    let since = mover.asked();
    let early = mover.ask();
    assert!(mover.out(&l, since).ended);
    assert_eq!(m.pages(), (0, all));
    // a second one asks before the first has begun: the first leaves it to the second
    mover.out(&l, mover.asked());
    if m.pages().0 == 0 {
        return;
    }
    let late = mover.ask();
    assert_eq!(mover.back(&l, 2, early), 0);
    assert!(mover.back(&l, 2, late) > 0);
    assert_eq!(m.pages(), (0, all));
    // and in the middle of it: the rest between two calls ends at once
    let since = mover.asked();
    std::thread::scope(|s| {
        let out = s.spawn(|| mover.out(&l, since));
        std::thread::sleep(Duration::from_millis(5));
        let t = Instant::now();
        mover.back(&l, 2, mover.ask());
        assert!(t.elapsed() < Duration::from_secs(2));
        out.join().unwrap();
    });
    assert_eq!(m.pages(), (0, all));
    assert!(m.whole());
}

/// Every other huge page of 64 loses all but its first and last 4 kB, as when an allocator gives back what is free.
#[test]
fn the_kernel_frees_the_holes_in_huge_pages() {
    const COUNT: usize = 64;
    // huge pages of the whole system that are held for a part of them
    let held = || -> Option<i64> {
        let t =
            "/sys/kernel/mm/transparent_hugepage/hugepages-2048kB/stats/nr_anon_partially_mapped";
        std::fs::read_to_string(t).ok()?.trim().parse().ok()
    };
    // huge pages in full use in the mapping that holds `at`
    let whole = |at: usize| -> usize {
        let smaps = std::fs::read_to_string("/proc/self/smaps").unwrap();
        let mut here = false;
        for l in smaps.lines() {
            let range = l.split(' ').next().and_then(|r| r.split_once('-'));
            if let Some((Ok(a), Ok(b))) =
                range.map(|(a, b)| (usize::from_str_radix(a, 16), usize::from_str_radix(b, 16)))
            {
                here = (a..b).contains(&at);
            } else if let Some(n) = value(l, "AnonHugePages:").filter(|_| here) {
                return n as usize / HUGE;
            }
        }
        0
    };
    if held().is_none() {
        eprintln!("not tested here: this kernel does not count huge pages with holes");
        return;
    }
    // other programs move the system's number as well, and the kernel may have no huge page to give: so a few tries
    let mut seen = Vec::new();
    for _ in 0..8 {
        let m = Memory::unused(COUNT * HUGE);
        let word = |huge: usize, page: usize| (m.2.start + huge * HUGE + page * 4096) as *mut usize;
        // SAFETY: our own mapping, and nobody else knows it
        unsafe {
            libc::madvise(m.2.start as *mut _, m.2.len(), libc::MADV_HUGEPAGE);
            for i in 0..COUNT * 512 {
                *word(i / 512, i % 512) = i + 1;
            }
        }
        if whole(m.2.start) != COUNT {
            continue;
        }
        let before = held().unwrap();
        for i in (0..COUNT).step_by(2) {
            // SAFETY: as above; these pages are not read again but to see that they are empty
            unsafe { libc::madvise(word(i, 1).cast(), 510 * 4096, libc::MADV_DONTNEED) };
        }
        let holes = held().unwrap() - before;
        split(std::slice::from_ref(&m.2));
        let left = held().unwrap() - before;
        let others = whole(m.2.start);
        // nothing lost what it held
        for i in 0..COUNT * 512 {
            let gone = i / 512 % 2 == 0 && !matches!(i % 512, 0 | 511);
            // SAFETY: as above
            assert_eq!(
                unsafe { *word(i / 512, i % 512) },
                if gone { 0 } else { i + 1 }
            );
        }
        // 32 with holes, then none, and the other 32 as they were
        if holes >= 24 && holes - left >= 24 && others == COUNT / 2 {
            return;
        }
        seen.push((holes, left, others));
    }
    if seen.is_empty() {
        eprintln!("not tested here: the kernel gives no huge pages");
        return;
    }
    panic!("huge pages with holes, those left, and those without: {seen:?}");
}

#[test]
fn the_overlays_two_words_are_free_signals() {
    let (rest, wake) = (Word::Rest.signal(), Word::Wake.signal());
    assert_ne!(rest, wake);
    for s in [rest, wake] {
        assert!(s > libc::SIGRTMIN() && s <= libc::SIGRTMAX());
    }
}

#[test]
fn reading_in_leaves_most_of_the_cpu_alone() {
    // on any machine; the calm way never on more threads than the other
    assert!((1..=6).contains(&threads()));
    assert!((1..=2).contains(&threads().min(CALM)));
    // a press is as often as not a chord in the middle of a game: the overlay takes the calm way
    let src = include_str!("own_memory.rs");
    let listen = &src[src.find("pub fn listen()").expect("listen")..];
    assert!(listen.contains("bring_back_calmly();") && !listen.contains("bring_back();"));
}
