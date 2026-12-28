use super::*;
use rodio::mixer::{MixerSource, mixer};
use std::num::NonZero;

fn data(f: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data")
        .join(f)
}

/// The mixer of an output at 48 kHz, stereo, and the end its callback pulls samples from.
fn output() -> (Mixer, MixerSource) {
    mixer(NonZero::new(2).unwrap(), NonZero::new(48_000).unwrap())
}

/// Pull `d` of sound as the callback does; the loudest sample of each 5 ms.
fn pull(m: &mut MixerSource, d: Duration) -> Vec<f32> {
    let n = (d.as_secs_f64() * 48_000.0) as usize * 2;
    let all: Vec<f32> = (0..n).map(|_| m.next().unwrap_or(0.0)).collect();
    all.chunks(480)
        .map(|c| c.iter().fold(0f32, |a, b| a.max(b.abs())))
        .collect()
}

const MS: Duration = Duration::from_millis(1);

/// A source that panics at sample `at` (or when asked for its channels after it).
struct Breaks {
    n: u32,
    at: u32,
    in_channels: bool,
}
impl Iterator for Breaks {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        self.n += 1;
        assert!(self.n < self.at || self.in_channels, "a broken frame");
        Some(0.5)
    }
}
impl Source for Breaks {
    fn current_span_len(&self) -> Option<usize> {
        Some(1152)
    }
    fn channels(&self) -> ChannelCount {
        assert!(self.n < self.at, "no channels");
        NonZero::new(2).unwrap()
    }
    fn sample_rate(&self) -> SampleRate {
        NonZero::new(44_100).unwrap()
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

#[test]
fn a_pass_ends_where_its_decoder_panics() {
    for in_channels in [false, true] {
        let src = Breaks {
            n: 0,
            at: 1000,
            in_channels,
        };
        let heard = Arc::new(Heard::default());
        let mut p = Pass::new(src, Duration::ZERO, heard.clone()).unwrap();
        assert_eq!(p.current_span_len(), Some(1152));
        assert_eq!(p.by_ref().count(), 999, "up to the broken frame");
        assert_eq!(p.next(), None, "and nothing after it");
        assert_eq!(p.current_span_len(), Some(0), "it is exhausted");
        assert_eq!((p.channels().get(), p.sample_rate().get()), (2, 44_100));
        assert_eq!(heard.samples.load(Ordering::Relaxed), 999);
    }
    // a source that panics before its first sample is no pass at all
    let src = Breaks {
        n: 9,
        at: 1,
        in_channels: true,
    };
    assert!(Pass::new(src, Duration::ZERO, Arc::new(Heard::default())).is_err());
}

#[test]
fn a_cut_off_mp3_is_no_song() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("cut.mp3");
    let whole = std::fs::read(data("tone.mp3")).unwrap();
    std::fs::write(&p, &whole[..300]).unwrap();
    let (m, _out) = output();
    for looped in [false, true] {
        let s = Song::start(&m, &p, looped, Duration::ZERO, 1.0);
        assert!(s.is_err_and(|e| e.starts_with("panic: ")));
    }
}

/// A song of 300 ms loops on without a gap, through passes built while it plays.
#[test]
fn a_loop_has_no_gap() {
    let (m, mut out) = output();
    // tone.wav has no padding at its ends, so a gap can only come from the loop
    let mut s = Song::start(&m, &data("tone.wav"), true, Duration::ZERO, 1.0).unwrap();
    assert!(s.player.len() >= 4, "a second ahead: {}", s.player.len());
    pull(&mut out, 100 * MS);
    for i in 0..20 {
        let loud = pull(&mut out, 250 * MS);
        let quiet = loud.iter().filter(|l| **l < 0.05).count();
        assert!(quiet <= 1, "a gap in step {i}: {loud:?}");
        assert!(!s.finished());
        s.tick();
        assert!(s.pos() < 320 * MS, "the place in the pass: {:?}", s.pos());
    }
}

/// Review p6a-rv-safety-1: a looped song cut while it plays ends; it never panics in the callback.
#[test]
fn a_song_cut_while_it_plays_ends() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("song.mp3");
    std::fs::copy(data("tone.mp3"), &p).unwrap();
    let (m, mut out) = output();
    let mut s = Song::start(&m, &p, true, Duration::ZERO, 1.0).unwrap();
    for _ in 0..4 {
        pull(&mut out, 250 * MS);
        s.tick();
        assert!(!s.finished(), "a whole file loops on");
    }
    // cut in place, as a copy over it does
    std::fs::OpenOptions::new()
        .write(true)
        .open(&p)
        .unwrap()
        .set_len(300)
        .unwrap();
    let mut steps = 0;
    while !s.finished() {
        pull(&mut out, 250 * MS);
        s.tick();
        steps += 1;
        assert!(steps < 40, "a loop on a broken file ends");
    }
    assert!(s.over);
    // a file that is gone ends the loop as well
    std::fs::copy(data("tone.mp3"), &p).unwrap();
    let mut s = Song::start(&m, &p, true, Duration::ZERO, 1.0).unwrap();
    std::fs::remove_file(&p).unwrap();
    for _ in 0..20 {
        pull(&mut out, 250 * MS);
        s.tick();
    }
    assert!(s.over && s.finished(), "a removed file ends the loop");
}

/// A wav with no samples has a decoder that plays nothing: a loop of it ends instead of queueing
/// passes for ever.
#[test]
fn a_loop_without_a_sample_ends() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("empty.wav");
    let mut w = std::fs::read(data("tone.wav")).unwrap();
    let at = w.windows(4).position(|x| x == b"data").unwrap();
    w.truncate(at + 4);
    w.extend_from_slice(&0u32.to_le_bytes());
    let riff = (w.len() - 8) as u32;
    w[4..8].copy_from_slice(&riff.to_le_bytes());
    std::fs::write(&p, &w).unwrap();
    let (m, mut out) = output();
    let mut s = Song::start(&m, &p, true, Duration::ZERO, 1.0).expect("it has a decoder");
    for _ in 0..3 {
        pull(&mut out, 250 * MS);
        s.tick();
    }
    assert!(s.over && s.finished());
}

#[test]
fn a_song_starts_from_its_place_and_knows_it() {
    let (m, mut out) = output();
    // 5 s of sound: from 3 s on, 2 s are left
    let s = Song::start(&m, &data("long.ogg"), false, Duration::from_secs(3), 1.0).unwrap();
    assert_eq!(s.pos(), Duration::from_secs(3));
    pull(&mut out, Duration::from_secs(1));
    let p = s.pos();
    assert!(
        p > 3900 * MS && p < 4100 * MS,
        "one second later it is at 4 s: {p:?}"
    );
    assert!(!s.finished());
    pull(&mut out, Duration::from_millis(1200));
    assert!(s.finished(), "its end");
    // a place past its end is its end: it finishes at once
    let s = Song::start(&m, &data("long.ogg"), false, Duration::from_secs(60), 1.0).unwrap();
    pull(&mut out, 200 * MS);
    assert!(s.finished());
}
