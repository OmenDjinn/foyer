use super::*;
use rodio::mixer::{MixerSource, mixer};
use std::num::NonZero;

const MS: Duration = Duration::from_millis(1);

fn data(f: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data")
        .join(f)
}

/// The real output without a device: the test pulls the samples as cpal's callback does.
fn real() -> (RealBackend, MixerSource) {
    let (m, out) = mixer(NonZero::new(2).unwrap(), NonZero::new(48_000).unwrap());
    let mut b = RealBackend::new();
    b.out = Some(Output {
        mixer: m,
        sounds: Default::default(),
        _sink: None,
    });
    (b, out)
}

/// The loudest sample of the next `d` of sound.
fn peak(out: &mut MixerSource, d: Duration) -> f32 {
    let n = (d.as_secs_f64() * 48_000.0) as usize * 2;
    (0..n).fold(0f32, |m, _| m.max(out.next().unwrap_or(0.0).abs()))
}

#[test]
fn the_real_output_plays_a_song_on_its_mixer() {
    let (mut b, mut out) = real();
    assert!(!b.music_finished() && b.music_pos().is_zero(), "no song");
    b.music_gain(0.5);
    b.music_play(&data("tone.wav"), true, Duration::ZERO)
        .unwrap();
    let half = peak(&mut out, 200 * MS);
    b.music_gain(1.0);
    peak(&mut out, 50 * MS);
    let full = peak(&mut out, 40 * MS);
    assert!(
        (full / half - 2.0).abs() < 0.2,
        "the gain: {half} then {full}"
    );
    // paused: silence, and it stays where it is
    b.music_pause();
    peak(&mut out, 50 * MS);
    let at = b.music_pos();
    assert_eq!(peak(&mut out, 500 * MS), 0.0, "paused");
    assert_eq!(b.music_pos(), at);
    b.music_resume();
    assert!(peak(&mut out, 100 * MS) > 0.1, "it goes on");
    assert_ne!(b.music_pos(), at);
    // the ticks keep the loop going far past the file's 300 ms
    for _ in 0..12 {
        b.music_tick();
        assert!(peak(&mut out, 250 * MS) > 0.1);
    }
    b.music_stop();
    peak(&mut out, 50 * MS);
    assert_eq!(peak(&mut out, 100 * MS), 0.0, "stopped");
    // a song that plays once ends
    b.music_play(&data("tone.wav"), false, Duration::ZERO)
        .unwrap();
    assert!(peak(&mut out, 200 * MS) > 0.1);
    assert!(!b.music_finished());
    peak(&mut out, 200 * MS);
    assert!(b.music_finished());
    // the next one replaces it; closed, nothing plays and nothing is accepted
    b.music_play(&data("tone.ogg"), true, 100 * MS).unwrap();
    assert!(!b.music_finished());
    assert_eq!(b.music_pos(), 100 * MS);
    b.close();
    assert!(b.music_play(&data("tone.wav"), true, MS).is_err());
}

/// Two songs change places: the one beside goes on where it is, at its own gain, and its loop goes on too.
#[test]
fn a_song_goes_on_beside_the_next_one() {
    let (mut b, mut out) = real();
    b.music_gain(1.0);
    b.music_play(&data("tone.wav"), true, Duration::ZERO)
        .unwrap();
    let one = peak(&mut out, 200 * MS);
    b.music_aside();
    assert!(
        !b.music_finished() && b.music_pos().is_zero(),
        "no song in front"
    );
    b.music_gain(0.0);
    b.music_play(&data("tone.wav"), true, Duration::ZERO)
        .unwrap();
    // far past the end of the file: the ticks keep both going
    for _ in 0..8 {
        b.music_tick();
        let p = peak(&mut out, 250 * MS);
        assert!(
            (p / one - 1.0).abs() < 0.1,
            "only the one beside: {p} {one}"
        );
    }
    // half and half, then only the one in front
    b.beside_gain(0.5);
    peak(&mut out, 50 * MS);
    let half = peak(&mut out, 100 * MS);
    assert!((half / one - 0.5).abs() < 0.1, "{half} {one}");
    b.beside_stop();
    peak(&mut out, 50 * MS);
    assert_eq!(peak(&mut out, 100 * MS), 0.0, "the one in front is at 0");
    b.music_gain(1.0);
    peak(&mut out, 50 * MS);
    assert!(peak(&mut out, 100 * MS) > 0.1, "it is there");
    // closed: neither is left
    b.music_aside();
    b.close();
    peak(&mut out, 50 * MS);
    assert_eq!(peak(&mut out, 100 * MS), 0.0, "closed");
}

#[test]
fn a_ui_sound_plays_over_the_song_at_its_gain() {
    let (mut b, mut out) = real();
    let clip = Arc::new(Clip::from_file(&data("tone.wav")).unwrap());
    assert!(b.play_ui(&clip, 0.5));
    let half = peak(&mut out, 100 * MS);
    peak(&mut out, 400 * MS);
    assert!(b.play_ui(&clip, 1.0));
    let full = peak(&mut out, 100 * MS);
    assert!(
        half > 0.05 && (full / half - 2.0).abs() < 0.1,
        "{half} {full}"
    );
    peak(&mut out, 400 * MS);
    assert_eq!(peak(&mut out, 100 * MS), 0.0, "it ends");
    assert_eq!(Arc::strong_count(&clip), 1, "and lets go of its samples");
    b.close();
    assert!(!b.play_ui(&clip, 1.0), "closed: nothing is taken");
}

/// Review p6a-rv-safety-2: an output that pulls nothing any more keeps a few sounds, not all, and none
/// of them is a copy of the samples.
#[test]
fn a_stuck_output_takes_few_sounds_and_copies_none() {
    let (mut b, mut out) = real();
    let clip = Arc::new(Clip::from_file(&data("tone.wav")).unwrap());
    let taken = (0..400).filter(|_| b.play_ui(&clip, 1.0)).count();
    assert_eq!(taken, MAX_SOUNDS);
    assert_eq!(Arc::strong_count(&clip), MAX_SOUNDS + 1);
    assert_eq!(Arc::strong_count(&clip.samples), 1, "no copy of the clip");
    // it pulls again: the sounds end and there is room for the next ones
    peak(&mut out, 500 * MS);
    assert_eq!(Arc::strong_count(&clip), 1);
    assert!(b.play_ui(&clip, 1.0));
    // a clip without a layout is not played
    let odd = Arc::new(Clip {
        samples: clip.samples.clone(),
        channels: 0,
        rate: 48_000,
    });
    assert!(!b.play_ui(&odd, 1.0));
}

#[test]
fn another_device_is_taken_only_until_the_default_one_worked() {
    let gone = || Err::<u8, _>("gone".to_string());
    let mut worked = false;
    // a system without a default output: the first other one
    assert_eq!(pick(&mut worked, gone, || Some(2)), Ok(2));
    assert_eq!(pick(&mut worked, gone, || None), Err("gone".into()));
    assert!(!worked);
    assert_eq!(pick(&mut worked, || Ok(1), || Some(2)), Ok(1));
    // it worked once: no other one is looked at any more
    let never = || -> Option<u8> { panic!("another device was taken") };
    assert_eq!(pick(&mut worked, gone, never), Err("gone".into()));
    assert_eq!(pick(&mut worked, || Ok(1), never), Ok(1));
}

#[test]
fn a_stream_s_end_is_reported_and_a_glitch_is_not() {
    use cpal::{Error, ErrorKind as K};
    let check = |kind: K, times: u32| {
        let (tx, rx) = std::sync::mpsc::channel();
        let w = Watch::new(&Lost::new(Some(tx), 7));
        w.arm().unwrap();
        let mut cb = w.callback();
        for _ in 0..times {
            cb(Error::with_message(kind, "it broke"));
        }
        rx.try_iter().collect::<Vec<Cmd>>()
    };
    let lost = vec![Cmd::Lost {
        open: 7,
        why: "it broke".into(),
    }];
    for dead in [
        K::DeviceNotAvailable,
        K::StreamInvalidated,
        K::HostUnavailable,
    ] {
        assert_eq!(check(dead, 3), lost, "{dead:?}");
    }
    for fine in [K::Xrun, K::RealtimeDenied, K::DeviceChanged] {
        assert_eq!(check(fine, 100), vec![], "{fine:?}");
    }
    assert_eq!(check(K::BackendError, MAX_ODD_ERRORS - 1), vec![]);
    assert_eq!(check(K::BackendError, MAX_ODD_ERRORS + 5), lost);
    // before it is the open output, an end is an open that failed and no report
    let (tx, rx) = std::sync::mpsc::channel();
    let w = Watch::new(&Lost::new(Some(tx), 1));
    w.error(&Error::new(K::StreamInvalidated));
    assert!(w.arm().is_err());
    assert_eq!(rx.try_iter().count(), 0);
}
