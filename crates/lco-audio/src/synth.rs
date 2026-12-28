//! Four built-in UI sound presets, rendered in our own code (no sound file ships, spec 4 and D-1).
//!
//! Every slot is a short pattern of notes (a blip, a two-note step up or down, a sweep, a chord); a
//! preset decides the voice: `pop` a sine with a quick pitch drop, `soft` a rounded tone an octave
//! lower with slow edges, `tick` a short bright click, `chime` a bell with inharmonic partials. Each
//! render is mono at [`RATE`], at most [`MAX_MS`] long and peaks at [`PEAK`] (-3 dBFS).

/// Sample rate of the rendered sounds.
pub const RATE: u32 = 48_000;
/// The longest render (ms).
pub const MAX_MS: u32 = 380;
/// The peak of every render (about -3 dBFS).
pub const PEAK: f32 = 0.7;

/// A built-in voice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Preset {
    /// A bubble-like pop.
    Pop,
    /// A soft, low, rounded tone.
    Soft,
    /// A short bright tick.
    Tick,
    /// A small bell.
    Chime,
}

impl Preset {
    /// Every preset.
    pub const ALL: [Preset; 4] = [Preset::Pop, Preset::Soft, Preset::Tick, Preset::Chime];

    /// `none` is `Ok(None)`; an unknown name is an error.
    pub fn parse(s: &str) -> Result<Option<Preset>, String> {
        Ok(Some(match s {
            "none" | "" => return Ok(None),
            "pop" => Preset::Pop,
            "soft" => Preset::Soft,
            "tick" => Preset::Tick,
            "chime" => Preset::Chime,
            o => {
                return Err(format!(
                    "unknown ui_synth preset '{o}' (none, pop, soft, tick, chime)"
                ));
            }
        }))
    }

    /// The manifest name.
    pub fn name(self) -> &'static str {
        match self {
            Preset::Pop => "pop",
            Preset::Soft => "soft",
            Preset::Tick => "tick",
            Preset::Chime => "chime",
        }
    }
}

/// One note: frequency at its start and at its end (a sweep when they differ), start and length in ms.
#[derive(Clone, Copy)]
struct Note {
    f0: f32,
    f1: f32,
    at: f32,
    len: f32,
}

const fn n(f: f32, at: f32, len: f32) -> Note {
    Note {
        f0: f,
        f1: f,
        at,
        len,
    }
}

fn pattern(slot: &str) -> Vec<Note> {
    match slot {
        "move" => vec![n(880.0, 0.0, 45.0)],
        "scroll" => vec![n(660.0, 0.0, 30.0)],
        "accept" => vec![n(660.0, 0.0, 60.0), n(990.0, 55.0, 90.0)],
        "back" => vec![n(784.0, 0.0, 60.0), n(523.0, 55.0, 90.0)],
        "open" => vec![Note {
            f0: 440.0,
            f1: 880.0,
            at: 0.0,
            len: 120.0,
        }],
        "close" => vec![Note {
            f0: 880.0,
            f1: 440.0,
            at: 0.0,
            len: 120.0,
        }],
        "error" => vec![n(196.0, 0.0, 90.0), n(185.0, 110.0, 140.0)],
        "toast" => vec![n(1046.0, 0.0, 80.0), n(1318.0, 70.0, 160.0)],
        "launch" => vec![
            n(523.0, 0.0, 80.0),
            n(659.0, 70.0, 80.0),
            n(784.0, 140.0, 200.0),
        ],
        "favourite" => vec![n(1318.0, 0.0, 60.0), n(1760.0, 50.0, 120.0)],
        // a slot the API does not know: one neutral blip
        _ => vec![n(700.0, 0.0, 50.0)],
    }
}

/// A small deterministic noise source (an LCG), for the tick's click.
struct Lcg(u32);
impl Lcg {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / (1u32 << 23) as f32 - 1.0
    }
}

/// Render `slot` with preset `p`: mono samples at [`RATE`].
pub fn render(p: Preset, slot: &str) -> Vec<f32> {
    let notes = pattern(slot);
    // per preset: pitch factor, length factor, attack (ms), decay time constant as a share of the note
    let (pitch, stretch, attack_ms, decay): (f32, f32, f32, f32) = match p {
        Preset::Pop => (1.0, 1.0, 1.0, 0.35),
        Preset::Soft => (0.5, 1.3, 12.0, 0.6),
        Preset::Tick => (2.0, 0.5, 0.3, 0.15),
        Preset::Chime => (1.0, 1.6, 2.0, 0.8),
    };
    let end_ms = notes
        .iter()
        .map(|nt| nt.at * stretch.min(1.2) + nt.len * stretch)
        .fold(0.0, f32::max)
        .min(MAX_MS as f32);
    let len = (end_ms * RATE as f32 / 1000.0) as usize;
    let mut out = vec![0f32; len];
    let mut noise = Lcg(0x5eed_u32.wrapping_add(slot.len() as u32));
    for nt in &notes {
        let start = (nt.at * stretch.min(1.2) * RATE as f32 / 1000.0) as usize;
        let dur_s = nt.len * stretch / 1000.0;
        let count = ((dur_s * RATE as f32) as usize).min(len.saturating_sub(start));
        let tau = (dur_s * decay).max(0.002);
        let mut phase = 0f32;
        for i in 0..count {
            let t = i as f32 / RATE as f32;
            let mut f = (nt.f0 + (nt.f1 - nt.f0) * (t / dur_s)) * pitch;
            if p == Preset::Pop {
                // the pop: the pitch starts high and falls in the first few ms
                f *= 1.0 + 0.6 * (-t / 0.008).exp();
            }
            phase += std::f32::consts::TAU * f / RATE as f32;
            let s = match p {
                Preset::Pop => phase.sin(),
                Preset::Soft => phase.sin() + 0.12 * (3.0 * phase).sin(),
                Preset::Tick => {
                    let sq = if phase.sin() >= 0.0 { 1.0 } else { -1.0 };
                    0.6 * sq + 0.4 * noise.next() * (-t / 0.003).exp()
                }
                Preset::Chime => {
                    phase.sin() + 0.5 * (2.76 * phase).sin() + 0.25 * (5.4 * phase).sin()
                }
            };
            let att = (t * 1000.0 / attack_ms).min(1.0);
            // a 4 ms fade at the note's end keeps the cut silent
            let rel = ((dur_s - t) * 1000.0 / 4.0).clamp(0.0, 1.0);
            let env = att * (-t / tau).exp() * rel;
            out[start + i] += s * env;
        }
    }
    let peak = out.iter().fold(0f32, |m, s| m.max(s.abs()));
    if peak > 0.0 {
        for s in &mut out {
            *s *= PEAK / peak;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_names() {
        assert_eq!(Preset::parse("none"), Ok(None));
        assert_eq!(Preset::parse("chime"), Ok(Some(Preset::Chime)));
        assert!(Preset::parse("beep").is_err());
        for p in Preset::ALL {
            assert_eq!(Preset::parse(p.name()), Ok(Some(p)));
        }
    }
}
