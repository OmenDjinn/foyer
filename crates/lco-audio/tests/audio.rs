//! The `audio_*` tests of docs/phase6a-spec.md section 5: the engine on a fake clock with the fake
//! output, the thread with a failing device, the fixture rule, the probe and the synth presets. No test
//! opens a real audio device.

use lco_audio::backend::{Backend, Clock, FakeBackend, FakeClock, FakeState, Lost};
use lco_audio::chain::{MusicChain, SoundChain, SoundSrc, Source, ThemeAudio};
use lco_audio::engine::{Cmd, Engine, EventLog, MusicReq, Shuffle};
use lco_audio::{Format, Preset, ProbeError, probe};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const MS: Duration = Duration::from_millis(1);

fn data(f: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data")
        .join(f)
}

/// The engine on a fake clock and the fake output.
struct Rig {
    e: Engine<FakeBackend>,
    clock: Arc<FakeClock>,
    st: Arc<Mutex<FakeState>>,
    log: Arc<Mutex<Vec<String>>>,
    lengths: Arc<Mutex<std::collections::HashMap<PathBuf, Duration>>>,
    /// what an output reports about itself
    reports: Receiver<Cmd>,
}

impl Rig {
    fn new() -> Rig {
        Self::with(FakeBackend::new)
    }
    fn with(make: impl FnOnce(Arc<dyn Clock>) -> FakeBackend) -> Rig {
        let clock = FakeClock::new();
        let b = make(clock.clone());
        let (st, lengths) = (b.state(), b.lengths());
        let (log, lines) = EventLog::memory();
        let mut e = Engine::new(b, log);
        let (tx, reports) = channel();
        e.report_lost_to(tx);
        e.handle(pop(), Duration::ZERO);
        Rig {
            e,
            clock,
            st,
            log: lines,
            lengths,
            reports,
        }
    }
    /// The output that is open reports that it is dead; the number of commands that gave.
    fn lose(&mut self, why: &str) -> usize {
        let l = self.st.lock().unwrap().lost.clone().expect("an open call");
        l.report(why);
        let mut n = 0;
        while let Ok(c) = self.reports.try_recv() {
            n += 1;
            let now = self.now();
            self.e.turn(Some(c), now);
        }
        n
    }
    /// What the engine thread does without a command: sleep until the time the engine names, then run.
    /// Until `d` has passed or the engine names no time; how often it woke.
    fn sleep(&mut self, d: Duration) -> u32 {
        let end = self.now() + d;
        let mut n = 0;
        while let Some(w) = self.e.next_wake(self.now()) {
            if self.now() + w > end {
                break;
            }
            self.clock.advance(w.max(MS));
            let now = self.now();
            self.e.turn(None, now);
            n += 1;
        }
        self.clock.set(end.max(self.now()));
        n
    }
    fn now(&self) -> Duration {
        self.clock.now()
    }
    fn cmd(&mut self, c: Cmd) {
        let now = self.now();
        self.e.handle(c, now);
    }
    /// What the engine thread does: run at every 16 ms tick for `d`.
    fn run(&mut self, d: Duration) {
        let end = self.now() + d;
        while self.now() < end {
            self.clock.advance(16 * MS);
            let now = self.now();
            self.e.update(now);
        }
    }
    fn log(&self) -> Vec<String> {
        self.log.lock().unwrap().clone()
    }
    fn ops(&self) -> Vec<String> {
        self.st.lock().unwrap().ops.clone()
    }
    fn gain(&self) -> f32 {
        self.st.lock().unwrap().gain
    }
}

/// A folder of `n` songs (empty files with an .ogg name) whose lengths the fake output uses.
fn folder(r: &Rig, dir: &Path, name: &str, n: usize, len: Duration) -> PathBuf {
    let d = dir.join(name);
    std::fs::create_dir_all(&d).unwrap();
    for i in 0..n {
        let p = d.join(format!("song{i:02}.ogg"));
        std::fs::write(&p, b"").unwrap();
        r.lengths.lock().unwrap().insert(p, len);
    }
    d
}

fn music(src: Source) -> Cmd {
    Cmd::Music(Some(MusicReq::new(src)))
}

/// A theme without a file of its own, with the synth preset pop.
fn pop() -> Cmd {
    Cmd::Theme(Box::new(ThemeAudio {
        sounds: SoundChain {
            synth: Some(Preset::Pop),
            ..Default::default()
        },
        ..Default::default()
    }))
}

fn ui(slot: &str) -> Cmd {
    Cmd::Ui {
        slot: slot.into(),
        gain: 0.42,
    }
}

#[test]
fn audio_volume_curve() {
    assert_eq!(lco_audio::gain(0.0), 0.0, "0 is silent");
    assert!((lco_audio::gain(100.0) - 1.0).abs() < 1e-6);
    assert!((lco_audio::gain(85.0) - 0.4217).abs() < 0.001, "85 is 0.42");
    assert!((lco_audio::gain(80.0) - 0.3162).abs() < 0.001, "80 is 0.32");
    for v in 1..=100 {
        let want = 10f64.powf((f64::from(v) - 100.0) / 40.0) as f32;
        let got = lco_audio::gain(v as f32);
        assert!((got - want).abs() < 1e-5, "v {v}: {got} != {want}");
    }
    assert!(lco_audio::gain(1.0) > 0.0, "1 is quiet, not silent");
}

#[test]
fn audio_shuffle_no_repeat() {
    let songs: Vec<PathBuf> = (0..10)
        .map(|i| PathBuf::from(format!("/m/{i}.ogg")))
        .collect();
    for seed in [1u64, 7, 12345, 0xdead_beef] {
        let mut s = Shuffle::new(seed);
        let mut last: Vec<PathBuf> = vec![];
        let mut seen = std::collections::HashSet::new();
        for i in 0..2000 {
            let p = s.pick(&songs).unwrap();
            assert!(
                !last.iter().rev().take(4).any(|x| x == &p),
                "seed {seed} pick {i}: {} repeats within the last 4 played {last:?}",
                p.display()
            );
            seen.insert(p.clone());
            last.push(p);
        }
        assert_eq!(seen.len(), 10, "every song is played");
    }
    // one song: it plays again and again
    let one = vec![PathBuf::from("/m/only.ogg")];
    let mut s = Shuffle::new(3);
    for _ in 0..5 {
        assert_eq!(s.pick(&one), Some(one[0].clone()));
    }
    assert_eq!(s.pick(&[]), None);
}

#[test]
fn audio_fallback_chain() {
    let d = tempfile::tempdir().unwrap();
    let user = d.path().join("user-assets/t");
    let theme = d.path().join("themes/t");
    let put = |p: PathBuf| {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, b"x").unwrap();
        p
    };
    let l1 = put(user.join("music/library/u.ogg"))
        .parent()
        .unwrap()
        .to_path_buf();
    let l2 = put(theme.join("music/lib.ogg"));
    let l3 = user.join("music");
    put(l3.join("any.mp3"));
    let l4 = put(theme.join("music/default/d.flac"))
        .parent()
        .unwrap()
        .to_path_buf();
    let mut entries = BTreeMap::new();
    entries.insert("library".to_string(), "music/lib.ogg".to_string());
    entries.insert("default".to_string(), "music/default".to_string());
    let c = MusicChain {
        user_dir: Some(user.clone()),
        theme_dir: theme.clone(),
        entries: entries.clone(),
    };
    assert_eq!(
        c.levels("library"),
        vec![l1.clone(), l2.clone(), l3.clone(), l4.clone()]
    );
    assert_eq!(c.resolve("library"), Some(Source::Folder(l1.clone())));
    std::fs::remove_dir_all(&l1).unwrap();
    assert_eq!(c.resolve("library"), Some(Source::File(l2.clone())));
    std::fs::remove_file(&l2).unwrap();
    assert_eq!(
        c.resolve("library"),
        Some(Source::Folder(l3.clone())),
        "your music folder before the theme's default"
    );
    std::fs::remove_file(l3.join("any.mp3")).unwrap();
    assert_eq!(c.resolve("library"), Some(Source::Folder(l4.clone())));
    // a route with no entry of its own: your route folder, then your music folder, then default
    assert_eq!(
        c.levels("home"),
        vec![user.join("music/home"), l3.clone(), l4.clone()]
    );
    std::fs::remove_dir_all(&l4).unwrap();
    assert_eq!(c.resolve("library"), None, "nothing left: silence");
    // missing levels never panic: no user folder, no entries, paths that do not exist, a text file
    let bare = MusicChain {
        user_dir: None,
        theme_dir: d.path().join("nowhere"),
        entries: BTreeMap::new(),
    };
    assert!(bare.levels("home").is_empty());
    assert_eq!(bare.resolve("home"), None);
    put(theme.join("notes.txt"));
    let mut e2 = BTreeMap::new();
    e2.insert("home".to_string(), "notes.txt".to_string());
    e2.insert("default".to_string(), "missing/folder".to_string());
    let odd = MusicChain {
        user_dir: Some(d.path().join("no-user")),
        theme_dir: theme.clone(),
        entries: e2,
    };
    assert_eq!(odd.resolve("home"), None);
    // "" is silence on that route, whatever the default is, but for what the user put there for it
    let song = put(theme.join("music/all.ogg"));
    put(user.join("music/any.ogg"));
    let quiet = MusicChain {
        user_dir: Some(user.clone()),
        theme_dir: theme.clone(),
        entries: [("splash", ""), ("default", "music/all.ogg")]
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .into(),
    };
    assert_eq!(quiet.levels("splash"), vec![user.join("music/splash")]);
    assert_eq!(quiet.resolve("splash"), None);
    assert_eq!(quiet.levels("home").last(), Some(&song));
    // a place on a page: the user's own folder for it, then the theme's entry; nothing of the page or of all others
    let mut c = quiet.clone();
    assert_eq!(c.own("home/primary"), None);
    c.entries
        .insert("home/primary".into(), "music/hub.ogg".into());
    assert_eq!(c.own("home/primary"), None, "no such file");
    let hub = put(c.theme_dir.join("music/hub.ogg"));
    assert_eq!(c.own("home/primary"), Some(Source::File(hub)));
    let own = put(user.join("music/home/primary/mine.ogg"));
    let own = own.parent().unwrap().to_path_buf();
    assert_eq!(c.own("home/primary"), Some(Source::Folder(own)));
    c.entries.insert("home/top".into(), String::new());
    assert_eq!(c.own("home/top"), None);
    put(user.join("music/splash/a.ogg"));
    assert_eq!(
        quiet.resolve("splash"),
        Some(Source::Folder(user.join("music/splash")))
    );
    // UI sounds: your file first, then the theme, then a parent, then the preset, else nothing
    let s_user = put(user.join("sounds/move.wav"));
    let s_theme = put(theme.join("sfx/move.ogg"));
    let parent = d.path().join("themes/base");
    let s_parent = put(parent.join("sfx/back.ogg"));
    let map = |k: &str, v: &str| BTreeMap::from([(k.to_string(), v.to_string())]);
    let sc = SoundChain {
        user_dir: Some(user.clone()),
        themes: vec![
            (theme.clone(), map("move", "sfx/move.ogg")),
            (parent.clone(), map("back", "sfx/back.ogg")),
        ],
        synth: Some(Preset::Tick),
    };
    assert_eq!(sc.resolve("move"), Some(SoundSrc::File(s_user.clone())));
    std::fs::remove_file(&s_user).unwrap();
    assert_eq!(sc.resolve("move"), Some(SoundSrc::File(s_theme)));
    assert_eq!(sc.resolve("back"), Some(SoundSrc::File(s_parent)));
    assert_eq!(
        sc.resolve("open"),
        Some(SoundSrc::Synth(Preset::Tick, "open".into()))
    );
    let none = SoundChain {
        synth: None,
        ..sc.clone()
    };
    assert_eq!(none.resolve("open"), None);
}

#[test]
fn audio_same_source_continues() {
    let d = tempfile::tempdir().unwrap();
    let mut r = Rig::new();
    let a = folder(&r, d.path(), "a", 3, Duration::from_secs(600));
    let b = folder(&r, d.path(), "b", 3, Duration::from_secs(600));
    r.cmd(music(Source::Folder(a.clone())));
    r.run(1200 * MS);
    assert!((r.gain() - 1.0).abs() < 1e-4, "faded in: {}", r.gain());
    let ops_before = r.ops();
    // another route with the same source: nothing restarts, the gain stays
    r.cmd(music(Source::Folder(a.clone())));
    r.run(500 * MS);
    assert_eq!(r.ops(), ops_before, "the same source keeps playing");
    assert!((r.gain() - 1.0).abs() < 1e-4);
    // a new source: 500 ms out, then the new one 1000 ms in
    let t0 = r.now();
    r.cmd(music(Source::Folder(b.clone())));
    r.run(250 * MS);
    let mid = r.gain();
    assert!(
        (0.4..0.6).contains(&mid),
        "half way out after 250 ms: {mid}"
    );
    r.run(300 * MS);
    let ops = r.ops();
    let stop = ops
        .iter()
        .rposition(|o| o == "stop")
        .expect("the old song stops");
    assert!(
        ops[stop + 1..].iter().any(|o| o.starts_with("play song")),
        "the new one plays: {ops:?}"
    );
    r.run(1100 * MS);
    let after: Vec<(Duration, f32)> =
        r.st.lock()
            .unwrap()
            .gains
            .iter()
            .copied()
            .filter(|(t, _)| *t > t0 + 500 * MS)
            .collect();
    let first_new = after.first().map(|x| x.0).unwrap();
    let g = |dt: u64| {
        after
            .iter()
            .rev()
            .find(|(t, _)| *t <= first_new + Duration::from_millis(dt))
            .map(|x| x.1)
            .unwrap()
    };
    assert!(g(0) < 0.05, "the new source starts silent: {}", g(0));
    assert!(
        (g(500) - 0.5).abs() < 0.06,
        "half way in after 500 ms: {}",
        g(500)
    );
    assert!(
        (g(1000) - 1.0).abs() < 0.03,
        "in after 1000 ms: {}",
        g(1000)
    );
    let log = r.log();
    assert_eq!(
        log.iter().filter(|l| l.starts_with("music start")).count(),
        1,
        "{log:?}"
    );
    assert!(
        log.contains(&format!("music change {}", b.display())),
        "{log:?}"
    );
}

#[test]
fn audio_file_loops_folder_advances() {
    let d = tempfile::tempdir().unwrap();
    let mut r = Rig::new();
    let file = d.path().join("theme.ogg");
    std::fs::write(&file, b"").unwrap();
    r.lengths
        .lock()
        .unwrap()
        .insert(file.clone(), Duration::from_secs(2));
    r.cmd(music(Source::File(file.clone())));
    r.run(Duration::from_secs(7));
    let ops = r.ops();
    assert!(
        ops.contains(&"play theme.ogg looped at 0".to_string()),
        "a file is played looped: {ops:?}"
    );
    assert!(
        !ops.contains(&"stop".to_string()),
        "a file never stops at its end: {ops:?}"
    );
    assert_eq!(
        r.st.lock().unwrap().song.as_deref(),
        Some(file.as_path()),
        "still playing after 3 lengths"
    );
    assert!(r.e.music_gain().is_some_and(|g| g > 0.99));
    // a folder: each song plays once, then another one (never the same twice in a row)
    let mut r = Rig::new();
    let f = folder(&r, d.path(), "f", 3, Duration::from_secs(2));
    r.cmd(music(Source::Folder(f)));
    r.run(Duration::from_secs(21));
    let plays: Vec<String> = r
        .ops()
        .into_iter()
        .filter(|o| o.starts_with("play "))
        .collect();
    assert!(plays.len() >= 10, "a new song every 2 s: {plays:?}");
    for w in plays.windows(2) {
        assert!(
            w[0].ends_with("once at 0"),
            "a folder's song plays once: {}",
            w[0]
        );
        assert_ne!(w[0], w[1], "the same song twice in a row: {plays:?}");
    }
}

#[test]
fn audio_fades_from_manifest() {
    let d = tempfile::tempdir().unwrap();
    let mut r = Rig::new();
    let f = folder(&r, d.path(), "f", 2, Duration::from_secs(600));
    let req = MusicReq {
        source: Source::Folder(f),
        fade_in: Duration::from_millis(2000),
        fade_out: Duration::from_millis(800),
        duck_to: 0.25,
        keep: false,
        crossfade: false,
    };
    r.cmd(Cmd::MusicGain(lco_audio::gain(100.0)));
    let t0 = r.now();
    r.cmd(Cmd::Music(Some(req)));
    r.run(Duration::from_millis(2600));
    let check =
        |gains: &[(Duration, f32)], t0: Duration, model: &dyn Fn(f32) -> f32, len_ms: f32| {
            let mut n = 0;
            for (t, g) in gains {
                let ms = t.saturating_sub(t0).as_secs_f32() * 1000.0;
                if ms > len_ms + 100.0 {
                    continue;
                }
                let want = model(ms);
                assert!(
                    (g - want).abs() <= 0.05,
                    "at {ms} ms: gain {g}, the envelope says {want}"
                );
                n += 1;
            }
            assert!(n >= 20, "the envelope was sampled {n} times");
        };
    let gains = r.st.lock().unwrap().gains.clone();
    let fade_in: Vec<_> = gains.into_iter().filter(|(t, _)| *t >= t0).collect();
    check(&fade_in, t0, &|ms| (ms / 2000.0).min(1.0), 2000.0);
    // out: the route has no music now
    r.st.lock().unwrap().gains.clear();
    let t1 = r.now();
    r.cmd(Cmd::Music(None));
    r.run(Duration::from_millis(1000));
    let gains = r.st.lock().unwrap().gains.clone();
    check(&gains, t1, &|ms| (1.0 - ms / 800.0).max(0.0), 800.0);
    let ops = r.ops();
    assert_eq!(ops.last().map(String::as_str), Some("stop"), "{ops:?}");
}

/// `n` files that are pieces of music of ten minutes.
fn pieces(r: &Rig, dir: &Path, n: usize) -> Vec<PathBuf> {
    let d = folder(r, dir, "pieces", n, Duration::from_secs(600));
    (0..n).map(|i| d.join(format!("song{i:02}.ogg"))).collect()
}

/// A piece that comes in while the one before goes out, over two seconds.
fn crossing(p: &Path) -> Cmd {
    Cmd::Music(Some(MusicReq {
        fade_in: Duration::from_millis(2000),
        fade_out: Duration::from_millis(800),
        keep: true,
        crossfade: true,
        ..MusicReq::new(Source::File(p.to_path_buf()))
    }))
}

/// Only the names of the files in what the fake output was asked.
fn asked(r: &Rig) -> String {
    let skip = |o: &String| o.starts_with("open") || o.starts_with("ui ");
    let ops: Vec<_> = r.ops().into_iter().filter(|o| !skip(o)).collect();
    ops.join(", ")
}

/// The gain of the song in front and of the one beside it.
fn heard(r: &Rig) -> (f32, f32) {
    let s = r.st.lock().unwrap();
    (s.gain, s.beside_gains.last().map_or(0.0, |g| g.1))
}

/// `[audio] crossfade`: both pieces are heard while they change places, and together they are as loud as one.
#[test]
fn a_crossfade_has_no_gap() {
    let d = tempfile::tempdir().unwrap();
    let mut r = Rig::new();
    let p = pieces(&r, d.path(), 2);
    r.cmd(Cmd::MusicGain(1.0));
    r.cmd(crossing(&p[0]));
    r.run(3000 * MS);
    assert_eq!(r.gain(), 1.0);
    r.st.lock().unwrap().gains.clear();
    let t = r.now();
    r.cmd(crossing(&p[1]));
    r.run(1900 * MS);
    {
        let s = r.st.lock().unwrap();
        assert_eq!(
            (&s.song, &s.beside),
            (&Some(p[1].clone()), &Some(p[0].clone()))
        );
        let mut n = 0;
        for (at, old) in &s.beside_gains {
            let new = s.gains.iter().rfind(|(a, _)| a <= at).unwrap().1;
            let k = (*at - t).as_secs_f32() / 2.0;
            assert!(
                (old * old + new * new - 1.0).abs() < 0.02,
                "at {k}: {old} {new}"
            );
            assert!((new * new - k).abs() < 0.02, "at {k}: {new}");
            n += 1;
        }
        assert!(n > 100, "looked at {n} times");
    }
    r.run(200 * MS);
    assert_eq!(r.gain(), 1.0);
    assert_eq!(
        asked(&r),
        "play song00.ogg looped at 0, aside, play song01.ogg looped at 0, beside stop"
    );
    let log = r.log().join("\n");
    let (a, b) = (p[0].display(), p[1].display());
    assert_eq!(log, format!("music start {a}\nmusic change {b} over {a}"));
    // nothing is left to do but to look for the song's end
    assert_eq!(r.e.next_wake(r.now()), Some(lco_audio::engine::SONG_CHECK));
}

/// Home, a game and back at once: the first piece turns round where it is, it does not start a second time.
#[test]
fn the_piece_that_goes_out_comes_back() {
    let d = tempfile::tempdir().unwrap();
    let mut r = Rig::new();
    let p = pieces(&r, d.path(), 2);
    r.cmd(Cmd::MusicGain(1.0));
    r.cmd(crossing(&p[0]));
    r.run(3000 * MS);
    r.cmd(crossing(&p[1]));
    r.run(1000 * MS);
    let before = heard(&r);
    r.cmd(crossing(&p[0]));
    r.run(32 * MS);
    let (back, going) = heard(&r);
    let after = (going, back);
    assert!(
        (before.0 - after.0).abs() < 0.03 && (before.1 - after.1).abs() < 0.03,
        "each goes on from where it was: {before:?} {after:?}"
    );
    r.run(2100 * MS);
    assert_eq!(r.gain(), 1.0);
    assert_eq!(
        asked(&r),
        "play song00.ogg looped at 0, aside, play song01.ogg looped at 0, aside, beside stop"
    );
    let pos = r.e.backend().music_pos();
    assert!(pos > 6000 * MS, "it never stopped: {pos:?}");
}

/// A third piece before the first one is gone waits for the second to fade; nothing is ever cut off while it is heard.
#[test]
fn a_third_piece_waits_its_turn() {
    let d = tempfile::tempdir().unwrap();
    let mut r = Rig::new();
    let p = pieces(&r, d.path(), 3);
    r.cmd(Cmd::MusicGain(1.0));
    r.cmd(crossing(&p[0]));
    r.run(3000 * MS);
    r.cmd(crossing(&p[1]));
    r.run(500 * MS);
    r.cmd(crossing(&p[2]));
    let mut last = (0.0, 0.0);
    let mut seen = r.ops().len();
    for _ in 0..200 {
        r.run(16 * MS);
        let s = r.st.lock().unwrap();
        for o in &s.ops[seen..] {
            // what a song was heard with last, before it went
            match o.as_str() {
                "stop" => assert!(last.0 < 0.05, "the second: {last:?}"),
                "beside stop" => assert!(last.1 < 0.15, "the first: {last:?}"),
                _ => {}
            }
        }
        seen = s.ops.len();
        last = (s.gain, s.beside_gains.last().unwrap().1);
    }
    assert_eq!(
        asked(&r),
        "play song00.ogg looped at 0, aside, play song01.ogg looped at 0, stop, play song02.ogg looped at 0, beside stop"
    );
    assert_eq!(r.gain(), 1.0);
    // ... and the first again, while it is still on its way out
    let mut r = Rig::new();
    let p = pieces(&r, d.path(), 3);
    r.cmd(Cmd::MusicGain(1.0));
    r.cmd(crossing(&p[0]));
    r.run(3000 * MS);
    r.cmd(crossing(&p[1]));
    r.run(200 * MS);
    r.cmd(crossing(&p[2]));
    r.run(300 * MS);
    r.cmd(crossing(&p[0]));
    r.run(3000 * MS);
    assert_eq!(
        asked(&r),
        "play song00.ogg looped at 0, aside, play song01.ogg looped at 0, stop, aside"
    );
    assert_eq!(r.gain(), 1.0);
}

/// A piece that does not say so (the sound of an intro) goes by its own fade; a game stops both; a dead output drops the one that
/// was going.
#[test]
fn a_crossfade_ends_where_it_must() {
    let d = tempfile::tempdir().unwrap();
    let start = |r: &mut Rig| {
        let p = pieces(r, d.path(), 2);
        r.cmd(Cmd::MusicGain(1.0));
        r.cmd(crossing(&p[0]));
        r.run(3000 * MS);
        p
    };
    let mut r = Rig::new();
    let p = start(&mut r);
    r.cmd(music(Source::File(p[1].clone())));
    r.run(1000 * MS);
    assert_eq!(
        asked(&r),
        "play song00.ogg looped at 0, stop, play song01.ogg looped at 0"
    );
    // a game comes to the front
    let mut r = Rig::new();
    let p = start(&mut r);
    r.cmd(crossing(&p[1]));
    r.run(500 * MS);
    r.cmd(Cmd::Game(true));
    r.cmd(Cmd::Active(false));
    let s = r.st.lock().unwrap().clone();
    assert_eq!((s.song, s.beside), (None, None), "{:?}", s.ops);
    // the window goes to the back: the one fades out and waits, the other is gone
    let mut r = Rig::new();
    let p = start(&mut r);
    r.cmd(crossing(&p[1]));
    r.run(500 * MS);
    r.cmd(Cmd::Active(false));
    r.run(2500 * MS);
    let s = r.st.lock().unwrap().clone();
    assert_eq!(
        (s.song, s.beside, s.paused),
        (Some(p[1].clone()), None, true)
    );
    // the output dies: the new one comes back on the next one, the old one is not missed
    let mut r = Rig::new();
    let p = start(&mut r);
    r.cmd(crossing(&p[1]));
    r.run(500 * MS);
    assert_eq!(r.lose("gone"), 1);
    r.sleep(5000 * MS);
    let s = r.st.lock().unwrap().clone();
    assert_eq!(
        (s.song, s.beside),
        (Some(p[1].clone()), None),
        "{:?}",
        s.ops
    );
    assert_eq!(r.gain(), 1.0);
}

#[test]
fn audio_keeps_the_place() {
    let d = tempfile::tempdir().unwrap();
    let mut r = Rig::new();
    let a = folder(&r, d.path(), "a", 1, Duration::from_secs(160)).join("song00.ogg");
    let b = folder(&r, d.path(), "b", 1, Duration::from_secs(160)).join("song00.ogg");
    let keep = |p: &PathBuf| {
        Cmd::Music(Some(MusicReq {
            keep: true,
            ..MusicReq::new(Source::File(p.clone()))
        }))
    };
    for (p, secs) in [(&a, 30), (&b, 10), (&a, 5)] {
        r.cmd(keep(p));
        r.run(Duration::from_secs(secs));
    }
    r.cmd(Cmd::Music(None));
    r.run(Duration::from_secs(5));
    r.cmd(keep(&a));
    r.run(Duration::from_secs(1));
    let plays: Vec<String> = r
        .ops()
        .into_iter()
        .filter(|o| o.starts_with("play "))
        .collect();
    assert_eq!(plays.len(), 4, "{plays:?}");
    let at = |i: usize| {
        let t = plays[i].rsplit(' ').next().unwrap();
        t.parse::<u64>().unwrap()
    };
    let t: Vec<u64> = (0..4).map(at).collect();
    assert!(t[0] == 0 && t[1] == 0, "both begin: {plays:?}");
    assert!((29_000..33_000).contains(&t[2]), "it goes on: {plays:?}");
    assert!(
        (33_000..39_000).contains(&t[3]),
        "after a silence too: {plays:?}"
    );
}

#[test]
fn audio_ui_throttle() {
    let mut r = Rig::new();
    r.cmd(ui("move"));
    r.clock.advance(30 * MS);
    r.cmd(ui("move"));
    assert_eq!(
        r.st.lock().unwrap().ui.len(),
        1,
        "one slot twice within 50 ms plays once"
    );
    r.clock.advance(19 * MS);
    r.cmd(ui("move"));
    assert_eq!(
        r.st.lock().unwrap().ui.len(),
        1,
        "49 ms after the first: still dropped"
    );
    r.clock.advance(11 * MS);
    r.cmd(ui("move"));
    assert_eq!(
        r.st.lock().unwrap().ui.len(),
        2,
        "60 ms after the first it plays"
    );
    r.clock.advance(10 * MS);
    r.cmd(ui("scroll"));
    assert_eq!(
        r.st.lock().unwrap().ui.len(),
        3,
        "another slot 10 ms later plays too"
    );
    assert_eq!(r.log(), vec!["ui move", "ui move", "ui scroll"]);
    // a sound the output does not take is not logged as played
    r.st.lock().unwrap().full = true;
    r.cmd(ui("back"));
    assert_eq!(r.log().len(), 3, "{:?}", r.log());
}

#[test]
fn audio_gates() {
    let d = tempfile::tempdir().unwrap();
    let mut r = Rig::new();
    let f = folder(&r, d.path(), "f", 3, Duration::from_secs(600));
    let src = f.display().to_string();
    r.cmd(music(Source::Folder(f.clone())));
    r.run(1100 * MS);
    assert!(r.gain() > 0.99);
    // the window is not active: fade out, then pause
    r.cmd(Cmd::Active(false));
    r.run(600 * MS);
    {
        let s = r.st.lock().unwrap();
        assert!(s.paused, "paused while inactive: {:?}", s.ops);
        assert!(s.gain < 1e-4, "silent while inactive: {}", s.gain);
    }
    let n_ops = r.ops().len();
    r.run(Duration::from_secs(5));
    assert_eq!(r.ops().len(), n_ops, "nothing plays while inactive");
    r.cmd(Cmd::Active(true));
    r.run(1100 * MS);
    {
        let s = r.st.lock().unwrap();
        assert!(!s.paused && s.gain > 0.99, "resumed: {:?}", s.ops);
    }
    // a game starts while the console is in front: it is heard as before
    r.cmd(Cmd::Game(true));
    r.run(Duration::from_secs(1));
    assert!(
        r.st.lock().unwrap().song.is_some(),
        "music plays while the console is in front of a game"
    );
    let ui_before = r.st.lock().unwrap().ui.len();
    r.cmd(ui("accept"));
    assert_eq!(
        r.st.lock().unwrap().ui.len(),
        ui_before + 1,
        "UI sounds play while the console is in front of a game"
    );
    // the game takes the focus: stop at once; a UI sound is dropped
    r.cmd(Cmd::Active(false));
    r.run(Duration::from_secs(1));
    assert_eq!(r.st.lock().unwrap().song, None, "stopped for the game");
    let ui_before = r.st.lock().unwrap().ui.len();
    r.run(100 * MS);
    r.cmd(ui("accept"));
    assert_eq!(
        r.st.lock().unwrap().ui.len(),
        ui_before,
        "no UI sound during a game"
    );
    // the overlay is open over the game: its sounds pass, the music stays off
    r.cmd(Cmd::Overlay(true));
    r.run(100 * MS);
    r.cmd(ui("accept"));
    assert_eq!(
        r.st.lock().unwrap().ui.len(),
        ui_before + 1,
        "UI sounds of the overlay pass"
    );
    r.run(Duration::from_secs(2));
    assert_eq!(
        r.st.lock().unwrap().song,
        None,
        "no music under the overlay"
    );
    r.cmd(Cmd::Overlay(false));
    r.run(100 * MS);
    r.cmd(ui("accept"));
    assert_eq!(
        r.st.lock().unwrap().ui.len(),
        ui_before + 1,
        "dropped again once the overlay is closed"
    );
    // a notice over the game is heard all the same
    r.run(100 * MS);
    r.cmd(Cmd::Over {
        slot: "toast".into(),
        gain: 0.42,
    });
    assert_eq!(
        r.st.lock().unwrap().ui.len(),
        ui_before + 2,
        "a notice passes"
    );
    // the console comes back in front of the running game: sounds and music again
    r.cmd(Cmd::Active(true));
    r.run(1100 * MS);
    assert!(
        r.st.lock().unwrap().song.is_some(),
        "music after the console came back"
    );
    r.cmd(Cmd::Active(false));
    r.run(Duration::from_secs(1));
    assert_eq!(r.st.lock().unwrap().song, None);
    r.cmd(Cmd::Active(true));
    r.cmd(Cmd::Game(false));
    r.run(1100 * MS);
    assert!(
        r.st.lock().unwrap().song.is_some(),
        "it starts again after the game"
    );
    // the game ends while the window is not active: it starts only when the window is active again
    r.cmd(Cmd::Game(true));
    r.cmd(Cmd::Active(false));
    r.cmd(Cmd::Game(false));
    r.run(Duration::from_secs(1));
    assert_eq!(
        r.st.lock().unwrap().song,
        None,
        "inactive after the game: still silent"
    );
    r.cmd(Cmd::Active(true));
    r.run(Duration::from_secs(1));
    assert!(r.st.lock().unwrap().song.is_some());
    let log = r.log();
    let want = [
        format!("music start {src}"),
        format!("music pause {src}"),
        format!("music resume {src}"),
        format!("music stop {src}"),
        format!("music start {src}"),
        format!("music stop {src}"),
        format!("music start {src}"),
        format!("music stop {src}"),
        format!("music start {src}"),
    ];
    let got: Vec<&String> = log.iter().filter(|l| l.starts_with("music")).collect();
    assert_eq!(got, want.iter().collect::<Vec<_>>());
}

#[test]
fn audio_lazy_open_and_close() {
    let d = tempfile::tempdir().unwrap();
    let mut r = Rig::new();
    r.cmd(Cmd::Music(None));
    r.cmd(Cmd::Active(true));
    r.cmd(Cmd::Game(false));
    r.cmd(Cmd::MusicGain(0.32));
    r.run(Duration::from_secs(2));
    assert_eq!(
        r.st.lock().unwrap().open_calls,
        0,
        "no stream before the first sound"
    );
    assert_eq!(
        r.e.next_wake(r.now()),
        None,
        "nothing to wake for while silent and closed"
    );
    r.cmd(ui("move"));
    assert!(
        r.st.lock().unwrap().open,
        "the first sound opens the stream"
    );
    let t_end = r.now() + Duration::from_millis(r.st.lock().unwrap().ui[0] as u64);
    // the engine thread wakes at the deadline the engine names
    let wake = r.e.next_wake(r.now()).expect("a deadline while open");
    assert!(wake <= Duration::from_secs(46), "{wake:?}");
    r.clock.set(t_end + Duration::from_secs(45) - 100 * MS);
    r.e.update(r.now());
    assert!(
        r.st.lock().unwrap().open,
        "still open just before 45 s of silence"
    );
    r.clock.set(t_end + Duration::from_secs(45) + MS);
    r.e.update(r.now());
    assert!(
        !r.st.lock().unwrap().open,
        "closed 45 s after the last sound"
    );
    // paused music counts as silence; resuming opens again and goes on from where it was
    let f = folder(&r, d.path(), "f", 1, Duration::from_secs(600));
    r.cmd(music(Source::Folder(f)));
    r.run(Duration::from_secs(3));
    r.cmd(Cmd::Active(false));
    r.run(Duration::from_secs(1));
    assert!(r.st.lock().unwrap().paused);
    r.run(Duration::from_secs(44));
    assert!(r.st.lock().unwrap().open, "paused for 44 s: open");
    r.run(Duration::from_secs(2));
    assert!(!r.st.lock().unwrap().open, "paused for 46 s: closed");
    r.cmd(Cmd::Active(true));
    assert!(r.st.lock().unwrap().open);
    let last_play = r
        .ops()
        .into_iter()
        .rfind(|o| o.starts_with("play "))
        .unwrap();
    let at: u64 = last_play.rsplit(' ').next().unwrap().parse().unwrap();
    assert!(
        (3000..4100).contains(&at),
        "resumed where it was paused: {last_play}"
    );
}

/// An output whose open panics.
struct Panicky(u32);
impl Backend for Panicky {
    fn open(&mut self, _l: Lost) -> Result<(), String> {
        self.0 += 1;
        panic!("no host");
    }
    fn close(&mut self) {}
    fn play_ui(&mut self, _c: &Arc<lco_audio::clip::Clip>, _g: f32) -> bool {
        true
    }
    fn music_play(&mut self, _s: &Path, _l: bool, _a: Duration) -> Result<(), String> {
        Ok(())
    }
    fn music_gain(&mut self, _g: f32) {}
    fn music_pause(&mut self) {}
    fn music_resume(&mut self) {}
    fn music_stop(&mut self) {}
    fn music_aside(&mut self) {}
    fn beside_gain(&mut self, _g: f32) {}
    fn beside_stop(&mut self) {}
    fn music_pos(&self) -> Duration {
        Duration::ZERO
    }
    fn music_finished(&self) -> bool {
        false
    }
}

/// Wait (at most 10 s) until the file has a line for which `f` holds.
fn wait_line(p: &Path, f: impl Fn(&str) -> bool) -> Vec<String> {
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        let lines: Vec<String> = std::fs::read_to_string(p)
            .unwrap_or_default()
            .lines()
            .map(String::from)
            .collect();
        if lines.iter().any(|l| f(l)) || Instant::now() > end {
            return lines;
        }
        std::thread::yield_now();
    }
}

#[test]
fn audio_no_device_silent() {
    // the engine: a failing device is tried once, logged once, and silence follows
    let d = tempfile::tempdir().unwrap();
    let mut r = Rig::with(|c| FakeBackend::failing(c, "no such device"));
    let f = folder(&r, d.path(), "f", 2, Duration::from_secs(600));
    for slot in ["move", "accept", "back", "move"] {
        r.cmd(ui(slot));
        r.clock.advance(100 * MS);
    }
    r.cmd(music(Source::Folder(f)));
    r.run(Duration::from_secs(5));
    assert_eq!(
        r.st.lock().unwrap().open_calls,
        1,
        "one try in the first minute"
    );
    assert_eq!(r.log(), vec!["error no output device: no such device"]);
    r.run(Duration::from_secs(60));
    r.cmd(ui("move"));
    assert!(r.st.lock().unwrap().open_calls >= 2, "tried again later");
    assert_eq!(r.log().len(), 1, "but logged only once: {:?}", r.log());
    // a panicking backend: no panic out of the engine
    let (log, lines) = EventLog::memory();
    let mut e = Engine::new(Panicky(0), log);
    e.handle(pop(), Duration::ZERO);
    e.handle(ui("move"), Duration::ZERO);
    e.handle(ui("open"), Duration::from_secs(1));
    assert_eq!(lines.lock().unwrap().len(), 1);
    assert!(lines.lock().unwrap()[0].starts_with("error no output device"));
    // the thread: sends never block, one line, and it still answers afterwards
    let logf = d.path().join("audio.log");
    let a = lco_audio::Audio::start_with(
        lco_audio::Kind::Fake,
        Some(logf.clone()),
        Box::new(|| {
            Box::new(FakeBackend::failing(
                Arc::new(lco_audio::backend::WallClock::new()),
                "gone",
            ))
        }),
    );
    a.send(pop());
    let t = Instant::now();
    for _ in 0..50 {
        a.send(ui("move"));
        a.send(Cmd::Music(None));
    }
    assert!(
        t.elapsed() < Duration::from_millis(200),
        "sending must not block: {:?}",
        t.elapsed()
    );
    let lines = wait_line(&logf, |l| l.starts_with("error "));
    assert_eq!(lines, vec!["error no output device: gone"]);
    drop(a);
}

#[test]
fn audio_fixture_forces_fake() {
    let d = tempfile::tempdir().unwrap();
    let data = d.path().join("data/lutris-console");
    std::fs::create_dir_all(&data).unwrap();
    // without the marker the environment decides (so the check below can tell the two apart)
    assert_eq!(
        lco_audio::choose(Some("real"), Some(&data)),
        lco_audio::Kind::Real
    );
    assert_eq!(
        lco_audio::choose(Some("fake"), Some(&data)),
        lco_audio::Kind::Fake
    );
    std::fs::write(d.path().join(lco_audio::MARKER), "fixture\n").unwrap();
    let kind = lco_audio::choose(Some("real"), Some(&data));
    assert_eq!(
        kind,
        lco_audio::Kind::Fake,
        "the marker wins over LCO_AUDIO=real"
    );
    assert_eq!(lco_audio::choose(None, Some(&data)), lco_audio::Kind::Fake);
    let logf = d.path().join("audio.log");
    let before = lco_audio::backend::real_device_requests();
    let a = lco_audio::Audio::start(lco_audio::AudioConfig {
        kind,
        log: Some(logf.clone()),
    });
    assert_eq!(a.kind(), lco_audio::Kind::Fake);
    a.send(pop());
    a.send(ui("move"));
    let lines = wait_line(&logf, |l| l == "ui move");
    assert_eq!(lines, vec!["ui move"], "the fake played it");
    assert_eq!(
        lco_audio::backend::real_device_requests(),
        before,
        "no real device was asked for"
    );
}

#[test]
fn audio_formats() {
    for (f, fmt) in [
        ("tone.wav", Format::Wav),
        ("tone.ogg", Format::Ogg),
        ("tone.flac", Format::Flac),
        ("tone.mp3", Format::Mp3),
    ] {
        let p = probe(&data(f)).unwrap_or_else(|e| panic!("{f}: {e}"));
        assert_eq!(p.format, fmt, "{f}");
        let ms = p.duration.as_millis();
        assert!((250..=400).contains(&ms), "{f}: {ms} ms, want about 300");
    }
    for f in ["tone.opus", "tone-opus.ogg"] {
        assert_eq!(
            probe(&data(f)),
            Err(ProbeError::Unsupported("opus".into())),
            "{f}"
        );
    }
    let d = tempfile::tempdir().unwrap();
    let txt = d.path().join("readme.ogg");
    std::fs::write(&txt, "not a sound, only text\n").unwrap();
    assert!(
        matches!(probe(&txt), Err(ProbeError::Unsupported(_))),
        "a text file"
    );
    assert!(matches!(
        probe(&d.path().join("missing.wav")),
        Err(ProbeError::Missing(_))
    ));
    let long = probe(&data("long.ogg")).unwrap();
    assert!(
        long.duration >= Duration::from_millis(4900),
        "5 s reported: {:?}",
        long.duration
    );
    // a clip is decoded once from any accepted format; an opus file is refused there too
    let c = lco_audio::clip::Clip::from_file(&data("tone.flac")).unwrap();
    assert!(c.duration() >= Duration::from_millis(250));
    assert!(lco_audio::clip::Clip::from_file(&data("tone-opus.ogg")).is_err());
    // the first bytes decide: an mp3 behind other bytes is refused, though the decoder would find it
    let mut junk = b"not a frame, only text ".to_vec();
    junk.extend(std::fs::read(data("tone.mp3")).unwrap());
    let p = d.path().join("junk.mp3");
    std::fs::write(&p, &junk).unwrap();
    assert_eq!(probe(&p), Err(ProbeError::Unsupported("unknown".into())));
    assert!(lco_audio::clip::Clip::from_file(&p).is_err());
}

#[test]
fn audio_synth_presets() {
    let max_peak = 10f32.powf(-1.0 / 20.0); // -1 dBFS
    for slot in lco_audio::SLOTS {
        let mut renders = vec![];
        for p in Preset::ALL {
            let s = lco_audio::synth::render(p, slot);
            let ms = s.len() as f32 * 1000.0 / lco_audio::synth::RATE as f32;
            let peak = s.iter().fold(0f32, |m, x| m.max(x.abs()));
            let rms = (s.iter().map(|x| x * x).sum::<f32>() / s.len().max(1) as f32).sqrt();
            assert!(
                rms > 0.01 && peak > 0.1,
                "{} {slot}: silent (peak {peak}, rms {rms})",
                p.name()
            );
            assert!(ms <= 400.0, "{} {slot}: {ms} ms", p.name());
            assert!(
                peak <= max_peak,
                "{} {slot}: peak {peak} above -1 dBFS",
                p.name()
            );
            renders.push((p, s));
        }
        for i in 0..renders.len() {
            for j in i + 1..renders.len() {
                assert_ne!(
                    renders[i].1, renders[j].1,
                    "{slot}: {:?} and {:?} render the same",
                    renders[i].0, renders[j].0
                );
            }
        }
    }
    // `none` makes no sound: no source, so the engine is never asked
    assert_eq!(Preset::parse("none"), Ok(None));
    let chain = SoundChain {
        user_dir: None,
        themes: vec![],
        synth: Preset::parse("none").unwrap(),
    };
    for slot in lco_audio::SLOTS {
        assert_eq!(chain.resolve(slot), None, "none plays {slot}");
    }
}

#[test]
fn audio_duck_ramp() {
    let d = tempfile::tempdir().unwrap();
    let mut r = Rig::new();
    let f = folder(&r, d.path(), "f", 2, Duration::from_secs(600));
    r.cmd(music(Source::Folder(f)));
    r.run(1100 * MS);
    let t0 = r.now();
    r.cmd(Cmd::Duck(true));
    let mut prev = r.e.duck_factor(t0);
    assert!((prev - 1.0).abs() < 1e-6);
    while r.now() < t0 + 300 * MS {
        r.run(16 * MS);
        let now = r.now();
        let v = r.e.duck_factor(now);
        assert!(
            (prev - v).abs() <= 0.06,
            "a 16 ms step of {} at {:?}",
            prev - v,
            now - t0
        );
        assert!(
            (r.gain() - v).abs() < 1e-3,
            "the music follows the duck: {} vs {v}",
            r.gain()
        );
        prev = v;
    }
    assert!(
        (r.e.duck_factor(t0 + 300 * MS) - 0.25).abs() < 1e-6,
        "duck_to within 300 ms"
    );
    assert!((r.gain() - 0.25).abs() < 1e-3);
    r.cmd(Cmd::Duck(false));
    r.run(320 * MS);
    assert!((r.gain() - 1.0).abs() < 1e-3, "back up after the video");
}

/// A song held at gain 0 (ducked to 0, or a volume of 0) longer than the close delay lets the output
/// close; it comes back, from where it was, once it can be heard again.
#[test]
fn a_song_held_silent_past_the_close_delay_comes_back() {
    let d = tempfile::tempdir().unwrap();
    let mut r = Rig::new();
    let f = folder(&r, d.path(), "f", 1, Duration::from_secs(600));
    let mut req = MusicReq::new(Source::Folder(f));
    req.duck_to = 0.0;
    r.cmd(Cmd::MusicGain(1.0));
    r.cmd(Cmd::Active(true));
    r.cmd(Cmd::Music(Some(req)));
    r.run(1100 * MS);
    assert!(r.gain() > 0.99);
    let resumed_from = |r: &Rig| -> u64 {
        let last = r
            .ops()
            .into_iter()
            .rfind(|o| o.starts_with("play "))
            .unwrap();
        last.rsplit(' ').next().unwrap().parse().unwrap()
    };
    // ducked to 0 for 50 s: nothing is heard, the output closes
    r.cmd(Cmd::Duck(true));
    r.run(Duration::from_secs(50));
    assert!(!r.st.lock().unwrap().open, "closed while silent");
    r.cmd(Cmd::Duck(false));
    r.run(400 * MS);
    {
        let s = r.st.lock().unwrap();
        assert!(s.open, "the output opens again: {:?}", s.ops);
        assert!(s.song.is_some() && !s.paused, "the song plays: {:?}", s.ops);
        assert!(s.gain > 0.99, "at full gain: {}", s.gain);
    }
    // from where it stood when the output closed: 1.1 s, the 300 ms duck, then 45 s unheard
    let at = resumed_from(&r);
    assert!((46_000..47_000).contains(&at), "from where it was: {at} ms");
    // the same with the volume at 0 for 50 s
    r.cmd(Cmd::MusicGain(0.0));
    r.run(Duration::from_secs(50));
    assert!(!r.st.lock().unwrap().open, "closed at volume 0");
    r.cmd(Cmd::MusicGain(0.32));
    r.run(100 * MS);
    let s = r.st.lock().unwrap();
    assert!(s.open && s.song.is_some(), "volume up: {:?}", s.ops);
    assert!((s.gain - 0.32).abs() < 1e-3, "{}", s.gain);
}

/// The first `n` bytes of `tone.mp3` as a file of its own: an mp3 that ends inside its first frames makes
/// the decoder panic (rodio 0.23 on symphonia 0.5.5 divides by zero).
fn cut_mp3(dir: &Path, name: &str, n: usize) -> PathBuf {
    let whole = std::fs::read(data("tone.mp3")).unwrap();
    assert!(n < whole.len());
    let p = dir.join(name);
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(&p, &whole[..n]).unwrap();
    p
}

/// Review p6a-rv-safety-1: a file whose decoder panics is a file that does not play.
#[test]
fn a_cut_off_mp3_does_not_decode_and_does_not_panic() {
    let d = tempfile::tempdir().unwrap();
    let mut broken = 0;
    for n in [230, 260, 300, 320] {
        let p = cut_mp3(d.path(), &format!("cut{n}.mp3"), n);
        match probe(&p) {
            Err(ProbeError::Broken(_)) => broken += 1,
            other => panic!("{n} bytes: {other:?}"),
        }
        let clip = lco_audio::clip::Clip::from_file(&p);
        assert!(clip.is_err(), "{n} bytes: {clip:?}");
    }
    assert_eq!(broken, 4);
    // every cut length ends in an answer, whatever it is
    for n in 1..1000 {
        let p = cut_mp3(d.path(), "any.mp3", n);
        let _ = probe(&p);
        let _ = lco_audio::clip::Clip::from_file(&p);
    }
}

/// Review p6a-rv-safety-1: a music folder whose only song is such a file leaves the sound thread alive:
/// there is no music, and UI sounds still play.
#[test]
fn a_folder_of_a_cut_off_mp3_leaves_the_sound_thread_alive() {
    let d = tempfile::tempdir().unwrap();
    let folder = d.path().join("music");
    cut_mp3(&folder, "only.mp3", 300);
    let logf = d.path().join("audio.log");
    let a = lco_audio::Audio::start(lco_audio::AudioConfig {
        kind: lco_audio::Kind::Fake,
        log: Some(logf.clone()),
    });
    a.send(pop());
    a.send(music(Source::Folder(folder)));
    a.send(ui("move"));
    let lines = wait_line(&logf, |l| l == "ui move");
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(
        lines[0].starts_with("error ") && lines[0].contains("only.mp3 does not play: "),
        "one line for the song: {lines:?}"
    );
    assert_eq!(lines[1], "ui move", "the sound after the broken song");
}

/// The fake output, but its first UI sounds (`panics`), music starts (`music_panics`) or ticks of a
/// playing song (`tick_panics`) panic (a backend or a decoder that breaks).
struct Fragile {
    fake: FakeBackend,
    panics: u32,
    music_panics: u32,
    tick_panics: u32,
}
impl Backend for Fragile {
    fn open(&mut self, l: Lost) -> Result<(), String> {
        self.fake.open(l)
    }
    fn close(&mut self) {
        self.fake.close();
    }
    fn play_ui(&mut self, c: &Arc<lco_audio::clip::Clip>, g: f32) -> bool {
        if self.panics > 0 {
            self.panics -= 1;
            panic!("broken output");
        }
        self.fake.play_ui(c, g)
    }
    fn music_play(&mut self, s: &Path, l: bool, a: Duration) -> Result<(), String> {
        if self.music_panics > 0 {
            self.music_panics -= 1;
            panic!("broken output");
        }
        self.fake.music_play(s, l, a)
    }
    fn music_gain(&mut self, g: f32) {
        self.fake.music_gain(g);
    }
    fn music_pause(&mut self) {
        self.fake.music_pause();
    }
    fn music_resume(&mut self) {
        self.fake.music_resume();
    }
    fn music_stop(&mut self) {
        self.fake.music_stop();
    }
    fn music_aside(&mut self) {
        self.fake.music_aside();
    }
    fn beside_gain(&mut self, g: f32) {
        self.fake.beside_gain(g);
    }
    fn beside_stop(&mut self) {
        self.fake.beside_stop();
    }
    fn music_tick(&mut self) {
        if self.tick_panics > 0 {
            self.tick_panics -= 1;
            panic!("broken decoder");
        }
        self.fake.music_tick();
    }
    fn music_pos(&self) -> Duration {
        self.fake.music_pos()
    }
    fn music_finished(&self) -> bool {
        self.fake.music_finished()
    }
}

/// Review p6a-rv-safety-1: a panic in a turn of the engine is caught, said once, and sound goes on from a
/// clean start.
#[test]
fn a_panic_in_the_engine_is_caught_and_sound_goes_on() {
    let d = tempfile::tempdir().unwrap();
    let song = d.path().join("theme.ogg");
    std::fs::write(&song, b"").unwrap();
    let clock = FakeClock::new();
    let fake = FakeBackend::new(clock.clone());
    let (st, lengths) = (fake.state(), fake.lengths());
    lengths
        .lock()
        .unwrap()
        .insert(song.clone(), Duration::from_secs(600));
    let (log, lines) = EventLog::memory();
    let mut e = Engine::new(
        Fragile {
            fake,
            panics: 2,
            music_panics: 0,
            tick_panics: 0,
        },
        log,
    );
    e.handle(pop(), Duration::ZERO);
    let mut turn = |c: Option<Cmd>, dt: Duration| {
        clock.advance(dt);
        e.turn(c, clock.now());
        (
            st.lock().unwrap().clone(),
            std::mem::take(&mut *lines.lock().unwrap()),
        )
    };
    let (s, l) = turn(Some(music(Source::File(song.clone()))), MS);
    assert!(s.open && s.song.is_some());
    assert_eq!(l, vec![format!("music start {}", song.display())]);
    // the sound panics: the output and the song are dropped, one line
    let (s, l) = turn(Some(ui("move")), 100 * MS);
    assert!(!s.open && s.song.is_none(), "{:?}", s.ops);
    assert_eq!(l, vec!["error started over: panic: broken output"]);
    // the second sound panics too, so the output opened again at once; then it stays closed for a minute
    let (s, l) = turn(Some(ui("open")), 100 * MS);
    assert!(!s.open && s.opens == 2, "{:?}", s.ops);
    assert_eq!(l, vec!["error started over: panic: broken output"]);
    let (s, l) = turn(Some(ui("accept")), Duration::from_secs(50));
    assert_eq!((s.opens, l), (2, vec![]), "within the minute: silent");
    // after it, sound and music are back
    let (s, l) = turn(Some(ui("back")), Duration::from_secs(11));
    assert!(s.open && s.song.is_some(), "{:?}", s.ops);
    assert_eq!(
        l,
        vec![
            "ui back".to_string(),
            format!("music start {}", song.display())
        ]
    );
}

/// The same on the thread: it answers after a panic.
#[test]
fn the_sound_thread_outlives_a_panic() {
    let d = tempfile::tempdir().unwrap();
    let logf = d.path().join("audio.log");
    let a = lco_audio::Audio::start_with(
        lco_audio::Kind::Fake,
        Some(logf.clone()),
        Box::new(|| {
            Box::new(Fragile {
                fake: FakeBackend::new(Arc::new(lco_audio::backend::WallClock::new())),
                panics: 1,
                music_panics: 0,
                tick_panics: 0,
            })
        }),
    );
    a.send(pop());
    a.send(ui("move"));
    let lines = wait_line(&logf, |l| l.starts_with("error "));
    assert_eq!(lines, vec!["error started over: panic: broken output"]);
    a.send(ui("open"));
    let lines = wait_line(&logf, |l| l == "ui open");
    assert_eq!(lines.last().map(String::as_str), Some("ui open"));
}

/// A source that does not play is tried again after a minute, at the next command: a song that was being
/// copied when it was first tried, for example.
#[test]
fn a_source_that_did_not_play_is_tried_again_later() {
    let d = tempfile::tempdir().unwrap();
    let mut r = Rig::new();
    let song = d.path().join("theme.mp3");
    std::fs::write(&song, b"").unwrap();
    r.cmd(music(Source::File(song.clone())));
    assert_eq!(r.st.lock().unwrap().song, None, "an empty file");
    let whole = std::fs::read(data("tone.mp3")).unwrap();
    std::fs::write(&song, &whole).unwrap();
    r.run(Duration::from_secs(59));
    r.cmd(ui("move"));
    assert_eq!(r.st.lock().unwrap().song, None, "not within the minute");
    r.run(Duration::from_secs(2));
    r.cmd(ui("move"));
    assert_eq!(r.st.lock().unwrap().song.as_deref(), Some(song.as_path()));
    // a file that stays broken is named in the log once, however often it is tried
    let bad = cut_mp3(d.path(), "bad.mp3", 300);
    r.cmd(music(Source::File(bad.clone())));
    for _ in 0..5 {
        r.run(Duration::from_secs(61));
        r.cmd(ui("move"));
    }
    assert_eq!(r.st.lock().unwrap().song, None);
    let named = |r: &Rig| {
        let l = r.log();
        l.iter().filter(|l| l.contains("bad.mp3 does not")).count()
    };
    assert_eq!(named(&r), 1, "{:?}", r.log());
}

/// A wav whose sound has no samples: it has a decoder, and nothing to play.
#[test]
fn a_sound_without_a_sample_does_not_play() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("move.wav");
    let mut w = std::fs::read(data("tone.wav")).unwrap();
    let at = w.windows(4).position(|x| x == b"data").unwrap();
    w.truncate(at + 4);
    w.extend_from_slice(&0u32.to_le_bytes());
    let riff = (w.len() - 8) as u32;
    w[4..8].copy_from_slice(&riff.to_le_bytes());
    std::fs::write(&p, &w).unwrap();
    assert_eq!(probe(&p), Err(ProbeError::Broken("no samples".into())));
    assert!(lco_audio::clip::Clip::from_file(&p).is_err());
    // the engine says so once and plays nothing
    let mut r = Rig::new();
    r.cmd(Cmd::Theme(Box::new(ThemeAudio {
        sounds: SoundChain {
            themes: vec![(
                d.path().to_path_buf(),
                BTreeMap::from([("move".to_string(), "move.wav".to_string())]),
            )],
            ..Default::default()
        },
        ..Default::default()
    })));
    for _ in 0..3 {
        r.cmd(ui("move"));
        r.run(100 * MS);
    }
    assert_eq!(
        r.log(),
        vec![format!(
            "error the sound for move does not play: {}: no samples",
            p.display()
        )]
    );
    assert!(r.st.lock().unwrap().ui.is_empty());
}

/// A looped song is kept going from the engine's updates: at least one tick in every quarter of a second,
/// as long as it plays.
#[test]
fn a_playing_song_is_ticked() {
    let d = tempfile::tempdir().unwrap();
    let mut r = Rig::new();
    let song = d.path().join("theme.ogg");
    std::fs::write(&song, b"").unwrap();
    r.lengths
        .lock()
        .unwrap()
        .insert(song.clone(), Duration::from_secs(60));
    r.cmd(music(Source::File(song)));
    r.run(1100 * MS);
    // as the thread does: sleep until the time the engine names
    let ticks = |r: &Rig| r.st.lock().unwrap().ticks;
    let mut t = ticks(&r);
    for _ in 0..40 {
        let wake = r.e.next_wake(r.now()).expect("a time while a song plays");
        assert!(wake <= Duration::from_millis(250), "{wake:?}");
        r.clock.advance(wake);
        let now = r.now();
        r.e.turn(None, now);
        assert!(ticks(&r) > t, "a tick at every wake");
        t = ticks(&r);
    }
    // paused: no ticks and no wakes for them
    r.cmd(Cmd::Active(false));
    r.run(600 * MS);
    let t = ticks(&r);
    r.run(Duration::from_secs(2));
    assert_eq!(ticks(&r), t);
}

/// A looped song of 600 s that plays at full gain, 5 s into it.
fn playing(d: &Path) -> (Rig, PathBuf) {
    let mut r = Rig::new();
    let song = d.join("theme.ogg");
    std::fs::write(&song, b"").unwrap();
    r.lengths
        .lock()
        .unwrap()
        .insert(song.clone(), Duration::from_secs(600));
    r.cmd(music(Source::File(song.clone())));
    r.run(Duration::from_secs(5));
    assert!(r.gain() > 0.99);
    (r, song)
}

/// Where the last song was started from, in ms.
fn last_play_at(r: &Rig) -> u64 {
    let ops = r.ops();
    let last = ops.iter().rfind(|o| o.starts_with("play ")).unwrap();
    last.rsplit(' ').next().unwrap().parse().unwrap()
}

/// Review p6a-rv-safety-2: an output that dies while it is open (PipeWire restarts) is closed and opened
/// again a little later, and the song goes on from its place.
#[test]
fn a_lost_output_is_opened_again_and_the_song_goes_on() {
    let d = tempfile::tempdir().unwrap();
    let (mut r, song) = playing(d.path());
    assert_eq!(r.lose("server error"), 1);
    assert_eq!(r.lose("server error"), 0, "one report per open");
    {
        let s = r.st.lock().unwrap();
        assert!(!s.open && s.song.is_none(), "{:?}", s.ops);
    }
    let started = format!("music start {}", song.display());
    let lost = "error output lost: server error".to_string();
    assert_eq!(r.log(), vec![started.clone(), lost.clone()]);
    // a sound right after it opens nothing and is not logged as played
    r.cmd(ui("move"));
    assert_eq!(r.st.lock().unwrap().open_calls, 1);
    // the engine names the time by itself, with no command
    let wake = r.e.next_wake(r.now()).expect("music waits for the output");
    assert!(wake > Duration::from_millis(2500) && wake <= Duration::from_secs(3));
    r.sleep(Duration::from_millis(3100));
    {
        let s = r.st.lock().unwrap();
        assert!(s.open && s.opens == 2, "{:?}", s.ops);
        assert!(s.song.is_some() && s.gain > 0.99, "{:?}", s.ops);
    }
    let at = last_play_at(&r);
    assert!((4900..5200).contains(&at), "from its place: {at} ms");
    r.cmd(ui("open"));
    assert_eq!(r.log(), vec![started, lost, "ui open".to_string()]);
    // a late report about the first output counts for nothing
    for open in [0, 1] {
        r.cmd(Cmd::Lost {
            open,
            why: "late".into(),
        });
    }
    assert!(r.st.lock().unwrap().open);
    assert_eq!(r.log().len(), 3);
    // it dies again within a minute: the next try comes a minute later, not every 3 s
    assert_eq!(r.lose("again"), 1);
    r.sleep(Duration::from_secs(58));
    r.cmd(ui("move"));
    assert_eq!(r.st.lock().unwrap().opens, 2);
    r.sleep(Duration::from_secs(3));
    let s = r.st.lock().unwrap();
    assert!(s.opens == 3 && s.song.is_some(), "{:?}", s.ops);
}

#[test]
fn a_lost_output_with_no_music_opens_at_the_next_sound() {
    let mut r = Rig::new();
    r.cmd(ui("move"));
    assert_eq!(r.lose("device gone"), 1);
    assert_eq!(
        r.e.next_wake(r.now()),
        None,
        "silent and closed: nothing to wake for"
    );
    r.clock.advance(Duration::from_secs(1));
    r.cmd(ui("move"));
    assert_eq!(r.st.lock().unwrap().open_calls, 1);
    r.clock.advance(Duration::from_millis(2100));
    r.cmd(ui("back"));
    assert_eq!(r.st.lock().unwrap().opens, 2);
    assert_eq!(
        r.log(),
        vec!["ui move", "error output lost: device gone", "ui back"]
    );
}

#[test]
fn a_song_paused_when_the_output_was_lost_resumes_later() {
    let d = tempfile::tempdir().unwrap();
    let (mut r, song) = playing(d.path());
    r.cmd(Cmd::Active(false));
    r.run(600 * MS);
    let at = r.e.backend().music_pos().as_millis() as u64;
    assert_eq!(r.lose("server error"), 1);
    assert_eq!(r.e.next_wake(r.now()), None, "paused: nothing to wake for");
    r.clock.advance(Duration::from_secs(1));
    r.cmd(Cmd::Active(true));
    assert_eq!(r.st.lock().unwrap().opens, 1, "too early");
    r.sleep(Duration::from_secs(4));
    assert!(r.st.lock().unwrap().song.is_some());
    assert_eq!(last_play_at(&r), at, "from where it was paused");
    assert_eq!(
        r.log().last(),
        Some(&format!("music resume {}", song.display()))
    );
}

/// The device is still missing when it is opened again: one line, then a try every minute, with no key
/// pressed; and never a wake-up after another while nothing can be done.
#[test]
fn an_output_that_stays_away_is_tried_every_minute() {
    let d = tempfile::tempdir().unwrap();
    let (mut r, _) = playing(d.path());
    r.st.lock().unwrap().fail_open = Some("no such device".into());
    assert_eq!(r.lose("device gone"), 1);
    let wakes = r.sleep(Duration::from_secs(150));
    let s = r.st.lock().unwrap().clone();
    assert_eq!(s.open_calls, 4, "at 0, 3, 63 and 123 s");
    assert!(wakes < 10, "{wakes} wake-ups");
    let errors: Vec<String> = r
        .log()
        .into_iter()
        .filter(|l| l.starts_with("error"))
        .collect();
    assert_eq!(
        errors,
        vec![
            "error output lost: device gone",
            "error no output device: no such device"
        ]
    );
    r.st.lock().unwrap().fail_open = None;
    r.sleep(Duration::from_secs(60));
    assert!(r.st.lock().unwrap().song.is_some(), "it is back by itself");
    // music at volume 0 does not wait for the output: no wake-up after the first one
    r.cmd(Cmd::MusicGain(0.0));
    r.clock.advance(Duration::from_secs(120));
    assert_eq!(r.lose("device gone"), 1);
    let wakes = r.sleep(Duration::from_secs(600));
    assert!(wakes <= 1, "{wakes} wake-ups for nothing");
    assert!(!r.st.lock().unwrap().open);
    r.cmd(Cmd::MusicGain(0.5));
    assert!(
        r.st.lock().unwrap().song.is_some(),
        "heard again: it is opened"
    );
    // a source that has nothing to play, with the output closed for a minute: no wake-ups either
    let empty = d.path().join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let mut r = Rig::with(|c| FakeBackend::failing(c, "none"));
    r.cmd(ui("move"));
    r.cmd(music(Source::Folder(empty)));
    let wakes = r.sleep(Duration::from_secs(600));
    assert!(wakes <= 2, "{wakes} wake-ups for nothing");
}

/// The same on the thread: a report from another thread reaches the engine.
#[test]
fn the_sound_thread_hears_of_a_lost_output() {
    let d = tempfile::tempdir().unwrap();
    let logf = d.path().join("audio.log");
    let fake = FakeBackend::new(Arc::new(lco_audio::backend::WallClock::new()));
    let st = fake.state();
    let a = lco_audio::Audio::start_with(
        lco_audio::Kind::Fake,
        Some(logf.clone()),
        Box::new(move || Box::new(fake)),
    );
    a.send(pop());
    a.send(ui("move"));
    wait_line(&logf, |l| l == "ui move");
    let lost = st.lock().unwrap().lost.clone().unwrap();
    std::thread::spawn(move || lost.report("server gone"))
        .join()
        .unwrap();
    let lines = wait_line(&logf, |l| l.starts_with("error "));
    assert_eq!(lines, vec!["ui move", "error output lost: server gone"]);
    assert!(!st.lock().unwrap().open);
}

/// A song that breaks while it plays (cut, or being copied over) ends the music after one more try, not a
/// row of them; it is tried again a minute later.
#[test]
fn a_song_that_broke_while_it_played_is_tried_once() {
    let d = tempfile::tempdir().unwrap();
    let mut r = Rig::new();
    let f = folder(&r, d.path(), "f", 1, Duration::from_secs(5));
    r.cmd(music(Source::Folder(f.clone())));
    r.run(Duration::from_secs(1));
    // its length is asked of the file from now on, and the file is cut
    r.lengths.lock().unwrap().clear();
    let whole = std::fs::read(data("tone.mp3")).unwrap();
    std::fs::write(f.join("song00.ogg"), &whole[..300]).unwrap();
    r.sleep(Duration::from_secs(10));
    let calls = |r: &Rig| r.st.lock().unwrap().play_calls;
    assert_eq!(calls(&r), 2, "the start and one try at its end");
    assert_eq!(r.st.lock().unwrap().song, None);
    r.sleep(Duration::from_secs(60));
    std::fs::write(f.join("song00.ogg"), &whole).unwrap();
    r.cmd(ui("move"));
    assert_eq!(calls(&r), 3);
    assert!(r.st.lock().unwrap().song.is_some());
}

/// A theme folder with sound files, the user's own files for it, and the chain the UI thread hands over.
struct ThemeDirs {
    d: tempfile::TempDir,
}

impl ThemeDirs {
    fn new() -> ThemeDirs {
        ThemeDirs {
            d: tempfile::tempdir().unwrap(),
        }
    }
    /// Put a copy of a test file there (an empty one for "").
    fn put(&self, rel: &str, from: &str) -> PathBuf {
        let p = self.d.path().join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        match from {
            "" => std::fs::write(&p, b"").unwrap(),
            f => {
                std::fs::copy(data(f), &p).unwrap();
            }
        }
        p
    }
    fn audio(&self) -> ThemeAudio {
        let (user, theme) = (self.d.path().join("user"), self.d.path().join("theme"));
        ThemeAudio {
            sounds: SoundChain {
                user_dir: Some(user.clone()),
                themes: vec![(
                    theme.clone(),
                    BTreeMap::from([("move".to_string(), "move.wav".to_string())]),
                )],
                synth: None,
            },
            music: MusicChain {
                user_dir: Some(user),
                theme_dir: theme,
                entries: BTreeMap::from([("home".to_string(), "home.ogg".to_string())]),
            },
            fade_in: Some(200 * MS),
            fade_out: Some(100 * MS),
            duck_to: Some(0.5),
            crossfade: false,
        }
    }
}

/// Review p6a-rv-safety-5: the engine finds the sound of a slot and the music of a route itself, keeps
/// the answers for 5 s, and drops them when the theme changes.
#[test]
fn the_engine_finds_a_theme_s_sounds_and_music_itself() {
    let t = ThemeDirs::new();
    let mut r = Rig::new();
    r.cmd(Cmd::Theme(Box::new(t.audio())));
    let log = |r: &Rig| std::mem::take(&mut *r.log.lock().unwrap());
    // nothing is there: nothing plays and no output is opened
    r.cmd(ui("move"));
    r.cmd(Cmd::Route(Some("home".into())));
    assert_eq!(r.st.lock().unwrap().open_calls, 0);
    // files that come are found once the answer is old, not at every press
    t.put("theme/move.wav", "tone.wav");
    let home = t.put("theme/home.ogg", "tone.ogg");
    r.run(Duration::from_millis(4900));
    r.cmd(ui("move"));
    r.cmd(Cmd::Route(Some("home".into())));
    assert_eq!(log(&r), Vec::<String>::new(), "4.9 s later");
    r.run(200 * MS);
    r.cmd(ui("move"));
    r.cmd(Cmd::Route(Some("home".into())));
    assert_eq!(
        log(&r),
        vec![
            "ui move".to_string(),
            format!("music start {}", home.display())
        ]
    );
    // with the theme's own fades: 200 ms in
    r.run(220 * MS);
    assert!((r.gain() - 1.0).abs() < 1e-4, "{}", r.gain());
    r.cmd(Cmd::Duck(true));
    r.run(320 * MS);
    assert!((r.gain() - 0.5).abs() < 1e-4, "ducked to {}", r.gain());
    r.cmd(Cmd::Duck(false));
    r.run(320 * MS);
    // another route is looked up at once: the theme names no music for it
    r.cmd(Cmd::Route(Some("library".into())));
    r.run(120 * MS);
    assert_eq!(log(&r), vec![format!("music stop {}", home.display())]);
    // the user's own folder for it wins once the answer is old
    let own = t.put("user/music/library/a.ogg", "tone.ogg");
    let own = own.parent().unwrap().display().to_string();
    r.run(Duration::from_secs(5));
    r.cmd(Cmd::Route(Some("library".into())));
    assert_eq!(log(&r), vec![format!("music start {own}")]);
    // no route, no music
    r.cmd(Cmd::Route(None));
    r.run(120 * MS);
    assert_eq!(log(&r), vec![format!("music stop {own}")]);
    // a theme in use again is looked up afresh, without the wait
    r.cmd(ui("move"));
    r.run(60 * MS);
    std::fs::remove_file(t.d.path().join("theme/move.wav")).unwrap();
    r.cmd(ui("move"));
    assert_eq!(log(&r), vec!["ui move", "ui move"], "kept");
    r.run(60 * MS);
    r.cmd(Cmd::Theme(Box::new(t.audio())));
    r.cmd(ui("move"));
    assert_eq!(log(&r), Vec::<String>::new());
    // a game runs, the console is not in front: no lookup and no sound
    r.cmd(Cmd::Game(true));
    r.cmd(Cmd::Active(false));
    t.put("user/sounds/back.ogg", "tone.ogg");
    r.cmd(ui("back"));
    r.cmd(Cmd::Game(false));
    r.cmd(Cmd::Active(true));
    r.cmd(ui("back"));
    assert_eq!(log(&r), vec!["ui back"]);
}

/// With nothing to play, the lookups leave nothing to wake up for.
#[test]
fn a_silent_theme_wakes_nothing() {
    let t = ThemeDirs::new();
    let mut r = Rig::new();
    r.cmd(Cmd::Theme(Box::new(t.audio())));
    r.cmd(ui("move"));
    r.cmd(Cmd::Route(Some("home".into())));
    assert_eq!(r.e.next_wake(r.now()), None);
}

/// A thread that must not look for sound files (the app's UI thread) fails when it does.
#[cfg(debug_assertions)]
#[test]
fn a_banned_thread_cannot_look_for_sound_files() {
    let t = ThemeDirs::new();
    let a = t.audio();
    let song = t.put("theme/home.ogg", "");
    let all: [&(dyn Fn() + Sync); 4] = [
        &|| drop(a.sounds.resolve("move")),
        &|| drop(a.music.resolve("home")),
        &|| drop(lco_audio::chain::songs_in(t.d.path())),
        &|| drop(lco_audio::chain::as_source(&song)),
    ];
    for (i, look) in all.iter().enumerate() {
        std::thread::scope(|s| {
            assert!(s.spawn(look).join().is_ok(), "{i}: a free thread");
            let banned = s.spawn(|| {
                lco_audio::chain::ban_lookups_here();
                look()
            });
            assert!(banned.join().is_err(), "{i}: a banned one");
        });
    }
}

/// A music start that crashes when a game ends is tried again after `RETRY_OPEN` by the engine itself:
/// the thread sleeps on its commands while `next_wake` names no time, and after a game no command
/// may come for a long while.
#[test]
fn a_music_start_that_crashed_is_tried_again_without_a_command() {
    let d = tempfile::tempdir().unwrap();
    let song = d.path().join("t.ogg");
    std::fs::write(&song, b"").unwrap();
    let clock = FakeClock::new();
    let fake = FakeBackend::new(clock.clone());
    fake.lengths()
        .lock()
        .unwrap()
        .insert(song.clone(), Duration::from_secs(600));
    let st = fake.state();
    let (log, _lines) = EventLog::memory();
    let mut e = Engine::new(
        Fragile {
            fake,
            panics: 0,
            music_panics: 1,
            tick_panics: 0,
        },
        log,
    );
    let mut t = Duration::ZERO;
    e.turn(Some(pop()), t);
    e.turn(Some(Cmd::Game(true)), t);
    e.turn(Some(Cmd::Active(false)), t);
    e.turn(Some(music(Source::File(song))), t);
    t += Duration::from_secs(120);
    e.turn(Some(Cmd::Game(false)), t);
    e.turn(Some(Cmd::Active(true)), t); // the start panics: the engine starts over
    assert_eq!(st.lock().unwrap().song, None);
    // the thread: sleep until the time the engine names, no command
    let mut wakes = 0;
    while let Some(w) = e.next_wake(t) {
        if wakes > 50 || st.lock().unwrap().song.is_some() {
            break;
        }
        t += w.max(MS);
        clock.set(t);
        e.turn(None, t);
        wakes += 1;
    }
    assert!(
        st.lock().unwrap().song.is_some(),
        "the music is back by itself ({wakes} wake-ups)"
    );
    assert!(t <= Duration::from_secs(120 + 61), "{t:?}");
}

/// A song that crashes every time, at its start or while it plays, is tried again by itself only
/// `CRASH_RETRIES` times; then the engine sleeps until a command. A command still plays it.
#[test]
fn a_music_start_that_always_crashes_stops_being_tried() {
    for (music_panics, tick_panics) in [(1000, 0), (0, 1000)] {
        let d = tempfile::tempdir().unwrap();
        let song = d.path().join("t.ogg");
        std::fs::write(&song, b"").unwrap();
        let clock = FakeClock::new();
        let fake = FakeBackend::new(clock.clone());
        fake.lengths()
            .lock()
            .unwrap()
            .insert(song.clone(), Duration::from_secs(600));
        let (log, lines) = EventLog::memory();
        let mut e = Engine::new(
            Fragile {
                fake,
                panics: 0,
                music_panics,
                tick_panics,
            },
            log,
        );
        let mut t = Duration::ZERO;
        e.turn(Some(pop()), t);
        e.turn(Some(music(Source::File(song.clone()))), t);
        let mut wakes = 0;
        while let Some(w) = e.next_wake(t) {
            assert!(wakes < 100_000, "the engine never stops waking");
            t += w.max(MS);
            clock.set(t);
            e.turn(None, t);
            wakes += 1;
        }
        let crashes = || {
            lines
                .lock()
                .unwrap()
                .iter()
                .filter(|l| l.contains("error started over"))
                .count()
        };
        assert_eq!(
            crashes(),
            1 + lco_audio::engine::CRASH_RETRIES as usize,
            "the first crash and the retries ({music_panics}, {tick_panics})"
        );
        // a command later is a new try
        t += Duration::from_secs(3600);
        clock.set(t);
        e.turn(Some(music(Source::File(song))), t);
        for _ in 0..20 {
            t += Duration::from_millis(100);
            clock.set(t);
            e.turn(None, t);
        }
        assert_eq!(crashes(), 2 + lco_audio::engine::CRASH_RETRIES as usize);
    }
}
