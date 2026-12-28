//! A song in the real output: decoders built on the engine thread and queued in a rodio player.
//!
//! * What the output's callback pulls samples from ([`Pass`]) ends where its decoder panics
//!   ([`crate::guard`]): a panic must not reach the callback.
//! * A loop is not rodio's `LoopedDecoder`, which builds its next decoder inside the callback. Every pass
//!   is a decoder of its own, built here and queued while the one before it plays ([`Song::tick`]), so the
//!   loop has no gap. When the file no longer plays (it was cut or removed meanwhile), the loop ends after
//!   the passes that are queued.
//! * A start in the middle of a song seeks the decoder before it is queued. rodio's `Player::try_seek`
//!   waits for the callback, which a dead output never calls.

use crate::guard::guarded;
use rodio::mixer::Mixer;
use rodio::source::SeekError;
use rodio::{ChannelCount, Player, SampleRate, Source};
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

/// A loop keeps at least this much sound queued: four times the engine's song check.
const AHEAD: Duration = Duration::from_secs(1);
/// Passes a loop keeps queued at most, the one that plays included (each holds an open file).
const MAX_PASSES: u32 = 16;

type FileDecoder = rodio::Decoder<BufReader<File>>;

/// A decoder on `path`; an error, or its panic, means that the file does not play.
fn decoder(path: &Path) -> Result<FileDecoder, String> {
    let f = File::open(path).map_err(|e| e.to_string())?;
    guarded(|| rodio::Decoder::try_from(f))?.map_err(|e| e.to_string())
}

/// What the passes of a song tell the engine thread.
#[derive(Default)]
struct Heard {
    /// where the pass that plays is, in microseconds from the song's start
    pos: AtomicU64,
    /// samples pulled by the output, of all passes together
    samples: AtomicU64,
}

/// One pass of a song, as the output sees it: it can end, it cannot panic.
struct Pass<S> {
    /// `None` once it ended
    src: Option<S>,
    channels: ChannelCount,
    rate: SampleRate,
    span: Option<usize>,
    total: Option<Duration>,
    heard: Arc<Heard>,
    /// microseconds up to the last change of rate or channels, and the samples since
    base: u64,
    since: u64,
}

impl<S: Source> Pass<S> {
    /// `src` stands at `at` already.
    fn new(src: S, at: Duration, heard: Arc<Heard>) -> Result<Pass<S>, String> {
        let (channels, rate, span, total) = guarded(|| {
            (
                src.channels(),
                src.sample_rate(),
                src.current_span_len(),
                src.total_duration(),
            )
        })?;
        Ok(Pass {
            src: Some(src),
            channels,
            rate,
            span,
            total,
            heard,
            base: at.as_micros() as u64,
            since: 0,
        })
    }

    fn pos(&self) -> u64 {
        let per_s = u64::from(self.rate.get()) * u64::from(self.channels.get());
        self.base + self.since * 1_000_000 / per_s
    }

    fn end(&mut self) -> Option<f32> {
        if let Some(s) = self.src.take() {
            let _ = guarded(move || drop(s));
        }
        self.span = Some(0);
        None
    }
}

impl<S: Source> Iterator for Pass<S> {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        let src = self.src.as_mut()?;
        let got = guarded(|| {
            (
                src.next(),
                src.channels(),
                src.sample_rate(),
                src.current_span_len(),
            )
        });
        let Ok((Some(sample), channels, rate, span)) = got else {
            return self.end();
        };
        if (channels, rate) != (self.channels, self.rate) {
            self.base = self.pos();
            self.since = 0;
            (self.channels, self.rate) = (channels, rate);
        }
        self.span = span;
        if self.since.is_multiple_of(256) {
            self.heard.pos.store(self.pos(), Ordering::Relaxed);
        }
        self.since += 1;
        self.heard.samples.fetch_add(1, Ordering::Relaxed);
        Some(sample)
    }
}

impl<S: Source> Source for Pass<S> {
    fn current_span_len(&self) -> Option<usize> {
        self.span
    }
    fn channels(&self) -> ChannelCount {
        self.channels
    }
    fn sample_rate(&self) -> SampleRate {
        self.rate
    }
    fn total_duration(&self) -> Option<Duration> {
        self.total
    }
    fn try_seek(&mut self, _: Duration) -> Result<(), SeekError> {
        Err(SeekError::NotSupported {
            underlying_source: "a pass of a song",
        })
    }
}

/// A song that plays through a mixer. Dropping it stops it.
pub(crate) struct Song {
    player: Player,
    path: PathBuf,
    looped: bool,
    heard: Arc<Heard>,
    /// passes a loop keeps queued
    ahead: usize,
    /// the samples heard when the last pass was queued
    heard_then: u64,
    /// the loop cannot go on
    over: bool,
}

impl Song {
    /// Play `path` from `at` (a place past its end is its end; one that cannot be reached is its start).
    pub(crate) fn start(
        mixer: &Mixer,
        path: &Path,
        looped: bool,
        at: Duration,
        gain: f32,
    ) -> Result<Song, String> {
        let mut dec = decoder(path)?;
        let mut from = at;
        if at > Duration::ZERO && !matches!(guarded(|| dec.try_seek(at)), Ok(Ok(()))) {
            dec = decoder(path)?;
            from = Duration::ZERO;
        }
        let heard = Arc::new(Heard::default());
        heard.pos.store(from.as_micros() as u64, Ordering::Relaxed);
        let first = Pass::new(dec, from, heard.clone())?;
        let ahead = match first.total {
            // the one that plays, and as many more as fill AHEAD
            Some(t) if !t.is_zero() => (AHEAD.as_micros() / t.as_micros().max(1)) as u32 + 2,
            _ => 4,
        };
        let player = Player::connect_new(mixer);
        player.set_volume(gain);
        player.append(first);
        let mut s = Song {
            player,
            path: path.to_path_buf(),
            looped,
            heard,
            ahead: ahead.min(MAX_PASSES) as usize,
            heard_then: 0,
            over: false,
        };
        s.fill();
        Ok(s)
    }

    /// Queue the passes that are missing.
    fn fill(&mut self) {
        while self.looped && !self.over && self.player.len() < self.ahead {
            let next =
                decoder(&self.path).and_then(|d| Pass::new(d, Duration::ZERO, self.heard.clone()));
            match next {
                Ok(p) => self.player.append(p),
                Err(e) => {
                    tracing::warn!("audio: {} does not play any more: {e}", self.path.display());
                    self.over = true;
                }
            }
        }
    }

    /// Keep a loop going; the engine calls this at least every quarter of a second.
    pub(crate) fn tick(&mut self) {
        if !self.looped || self.over || self.player.len() >= self.ahead {
            return;
        }
        // a pass ended since the last look; when nothing was heard meanwhile, the file is empty now
        let heard = self.heard.samples.load(Ordering::Relaxed);
        if heard == self.heard_then {
            tracing::warn!("audio: {} has no sound in it", self.path.display());
            self.over = true;
            return;
        }
        self.heard_then = heard;
        self.fill();
    }

    pub(crate) fn volume(&self, g: f32) {
        self.player.set_volume(g);
    }
    pub(crate) fn pause(&self) {
        self.player.pause();
    }
    pub(crate) fn resume(&self) {
        self.player.play();
    }
    /// Where it is (in the pass that plays).
    pub(crate) fn pos(&self) -> Duration {
        Duration::from_micros(self.heard.pos.load(Ordering::Relaxed))
    }
    /// Everything that was queued has played.
    pub(crate) fn finished(&self) -> bool {
        self.player.empty()
    }
}

#[cfg(test)]
#[path = "song_tests.rs"]
mod tests;
