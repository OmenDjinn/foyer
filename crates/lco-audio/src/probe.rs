//! What a sound or music file is, for `lco-theme check` (spec 3.4): wav, ogg (Vorbis), flac and mp3 are
//! accepted; Opus (also inside an Ogg file) and anything else are refused; the length is reported so
//! the checker can warn about a UI sound longer than 3 s.
//!
//! The format comes from the file's first bytes, not its name; then the file is decoded with rodio to
//! prove it plays and to measure it. A file whose decoder panics does not decode ([`crate::guard`]).

use crate::guard::guarded;
use rodio::Source;
use std::io::Read;
use std::path::Path;
use std::time::Duration;

/// An accepted format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// RIFF WAVE.
    Wav,
    /// Ogg Vorbis.
    Ogg,
    /// FLAC.
    Flac,
    /// MPEG layer 3.
    Mp3,
}

impl Format {
    /// Lower-case name.
    pub fn name(self) -> &'static str {
        match self {
            Format::Wav => "wav",
            Format::Ogg => "ogg",
            Format::Flac => "flac",
            Format::Mp3 => "mp3",
        }
    }
}

/// What [`probe`] found.
#[derive(Debug, Clone, PartialEq)]
pub struct Probe {
    /// The format.
    pub format: Format,
    /// The length; with `exact` false it is a lower bound (decoding stopped at [`COUNT_LIMIT`]).
    pub duration: Duration,
    /// Whether `duration` is the whole length.
    pub exact: bool,
}

/// Why a file was refused.
#[derive(Debug, Clone, PartialEq)]
pub enum ProbeError {
    /// It does not exist or cannot be read.
    Missing(String),
    /// A format we do not play; the text names it (`opus`, `unknown`).
    Unsupported(String),
    /// It looks like an accepted format but does not decode.
    Broken(String),
}

impl std::fmt::Display for ProbeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ProbeError::Missing(m) => write!(f, "cannot read: {m}"),
            ProbeError::Unsupported(w) => {
                write!(f, "format {w} is not supported (wav, ogg, flac, mp3)")
            }
            ProbeError::Broken(m) => write!(f, "does not decode: {m}"),
        }
    }
}

/// Decoding to measure a file without a length in its header stops here.
pub const COUNT_LIMIT: Duration = Duration::from_secs(30);

/// The format the first bytes say, or the refused one's name.
pub fn sniff(head: &[u8]) -> Result<Format, String> {
    if head.len() >= 12 && &head[0..4] == b"RIFF" && &head[8..12] == b"WAVE" {
        return Ok(Format::Wav);
    }
    if head.starts_with(b"fLaC") {
        return Ok(Format::Flac);
    }
    if head.starts_with(b"OggS") {
        // the first page's first packet: after the 27-byte header and the segment table
        let segs = head.get(26).copied().unwrap_or(0) as usize;
        let body = head.get(27 + segs..).unwrap_or(&[]);
        if body.starts_with(b"\x01vorbis") {
            return Ok(Format::Ogg);
        }
        if body.starts_with(b"OpusHead") {
            return Err("opus".into());
        }
        if body.starts_with(b"\x7fFLAC") {
            return Err("ogg-flac".into());
        }
        return Err("ogg (not vorbis)".into());
    }
    if head.starts_with(b"OpusHead") {
        return Err("opus".into());
    }
    if head.starts_with(b"ID3")
        || (head.len() >= 2 && head[0] == 0xFF && head[1] & 0xE0 == 0xE0 && head[1] & 0x06 == 0x02)
    {
        // an ID3 tag, or an MPEG frame sync with layer bits 01 (layer 3)
        return Ok(Format::Mp3);
    }
    Err("unknown".into())
}

/// The format of `path` by its first bytes.
pub fn format_of(path: &Path) -> Result<Format, ProbeError> {
    let mut head = [0u8; 512];
    let n = std::fs::File::open(path)
        .and_then(|mut f| f.read(&mut head))
        .map_err(|e| ProbeError::Missing(format!("{}: {e}", path.display())))?;
    sniff(&head[..n]).map_err(ProbeError::Unsupported)
}

/// Format and length of `path`.
pub fn probe(path: &Path) -> Result<Probe, ProbeError> {
    let format = format_of(path)?;
    let f = std::fs::File::open(path).map_err(|e| ProbeError::Missing(e.to_string()))?;
    guarded(|| measure(f, format)).map_err(ProbeError::Broken)?
}

/// Decode `f` to prove it plays, and measure it.
fn measure(f: std::fs::File, format: Format) -> Result<Probe, ProbeError> {
    let d = rodio::Decoder::try_from(f).map_err(|e| ProbeError::Broken(e.to_string()))?;
    let (ch, rate) = (
        u64::from(d.channels().get()),
        u64::from(d.sample_rate().get()),
    );
    if let Some(t) = d.total_duration()
        && t > Duration::ZERO
    {
        return Ok(Probe {
            format,
            duration: t,
            exact: true,
        });
    }
    let cap = (COUNT_LIMIT.as_secs() * rate * ch) as usize;
    let mut count = 0usize;
    for _ in d.take(cap + 1) {
        count += 1;
    }
    if count == 0 {
        return Err(ProbeError::Broken("no samples".into()));
    }
    let frames = (count.min(cap) as u64) / ch.max(1);
    Ok(Probe {
        format,
        duration: Duration::from_micros(frames * 1_000_000 / rate.max(1)),
        exact: count <= cap,
    })
}
