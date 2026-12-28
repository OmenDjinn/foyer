//! A UI sound decoded once into memory (spec 3.5: "Decoded once into memory").

use crate::chain::SoundSrc;
use crate::guard::guarded;
use crate::synth;
use rodio::Source;
use std::sync::Arc;
use std::time::Duration;

/// The longest UI sound kept in memory; a longer file is cut here (the checker warns above 3 s).
pub const MAX_CLIP: Duration = Duration::from_secs(5);

/// Interleaved samples with their layout.
#[derive(Debug, Clone, PartialEq)]
pub struct Clip {
    /// Interleaved f32 samples.
    pub samples: Arc<[f32]>,
    /// Channels (1 or more).
    pub channels: u16,
    /// Frames per second.
    pub rate: u32,
}

impl Clip {
    /// Its length.
    pub fn duration(&self) -> Duration {
        let frames = self.samples.len() as u64 / u64::from(self.channels.max(1));
        Duration::from_micros(frames * 1_000_000 / u64::from(self.rate.max(1)))
    }

    /// Decode a file (any format of [`crate::probe`]), at most [`MAX_CLIP`] long.
    pub fn from_file(path: &std::path::Path) -> Result<Clip, String> {
        // refuses opus and anything that is not one of the four formats before rodio sees it
        crate::probe::format_of(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let f = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
        guarded(|| Clip::decode(f))
            .and_then(|r| r)
            .map_err(|e| format!("{}: {e}", path.display()))
    }

    fn decode(f: std::fs::File) -> Result<Clip, String> {
        let d = rodio::Decoder::try_from(f).map_err(|e| e.to_string())?;
        let channels = d.channels().get();
        let rate = d.sample_rate().get();
        let max = (MAX_CLIP.as_secs_f64() * f64::from(rate) * f64::from(channels)) as usize;
        let samples: Vec<f32> = d.take(max).collect();
        if samples.is_empty() {
            return Err("no samples".into());
        }
        Ok(Clip {
            samples: samples.into(),
            channels,
            rate,
        })
    }

    /// A preset's render of a slot.
    pub fn synth(p: synth::Preset, slot: &str) -> Clip {
        Clip {
            samples: synth::render(p, slot).into(),
            channels: 1,
            rate: synth::RATE,
        }
    }

    /// The clip of a sound source.
    pub fn load(src: &SoundSrc) -> Result<Clip, String> {
        match src {
            SoundSrc::File(p) => Clip::from_file(p),
            SoundSrc::Synth(p, slot) => Ok(Clip::synth(*p, slot)),
        }
    }
}
