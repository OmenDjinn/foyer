//! When YouTube says no: it is left alone for a while, longer each time, also over a restart.
//! SPDX-License-Identifier: GPL-3.0-only
use std::path::{Path, PathBuf};

/// the first pause, and the longest (hours): 1, 2, 4, 8, 16, 24
const LONGEST: u64 = 24;
const HOUR: u64 = 3600;
/// what is said when it is not asked at all
pub const RESTS: &str = "YouTube is left alone for a while: it took us for a bot";

fn file(media: &Path) -> PathBuf {
    media.join("youtube-rest")
}

fn now() -> u64 {
    crate::data::now().max(0) as u64
}

/// Is this YouTube's no to whoever asks, and not to one video? One that wants an age is only that video.
pub fn refusal(said: &str) -> bool {
    let s = said.to_lowercase();
    said.contains(RESTS)
        || lco_details::Set::current()
            .tube
            .refusals
            .iter()
            .any(|w| s.contains(w.as_str()))
}

/// Until when it rests, and how many hours that pause is.
fn kept(media: &Path) -> Option<(u64, u64)> {
    let t = std::fs::read_to_string(file(media)).ok()?;
    let (until, hours) = t.trim().split_once('\t')?;
    Some((until.parse().ok()?, hours.parse().ok()?))
}

fn left_at(media: &Path, now: u64) -> u64 {
    // one that lies further ahead than any pause was written under a wrong clock
    kept(media)
        .map(|(until, _)| until.saturating_sub(now))
        .filter(|s| *s <= LONGEST * HOUR)
        .unwrap_or(0)
}

/// How many seconds it is still left alone; 0: it may be asked.
pub fn left(media: &Path) -> u64 {
    left_at(media, now())
}

fn refused_at(media: &Path, now: u64) {
    // two that were on their way at once are one no
    if left_at(media, now) > 0 {
        return;
    }
    let hours = kept(media).map_or(1, |(_, h)| (h * 2).clamp(1, LONGEST));
    tracing::info!("YouTube says no: it is asked again in {hours} h");
    let _ = std::fs::create_dir_all(media);
    let _ = std::fs::write(file(media), format!("{}\t{hours}\n", now + hours * HOUR));
}

/// It said no.
pub fn refused(media: &Path) {
    refused_at(media, now());
}

/// It gave something: the next no begins with a short pause again.
pub fn gave(media: &Path) {
    let _ = std::fs::remove_file(file(media));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_no_to_everything_is_a_refusal() {
        // as it is written there, with its own apostrophe
        assert!(refusal(
            "ERROR: [youtube] x: Sign in to confirm you’re not a bot. This helps protect our community."
        ));
        assert!(refusal("HTTP Error 429: Too Many Requests"));
        assert!(refusal(RESTS));
        assert!(!refusal(
            "ERROR: [youtube] x: Sign in to confirm your age. This video may be inappropriate"
        ));
        assert!(!refusal("ERROR: [youtube] x: Video unavailable"));
    }

    #[test]
    fn each_no_makes_the_pause_longer_until_something_comes() {
        let d = std::env::temp_dir().join(format!("lco-tube-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        assert_eq!(left_at(&d, 1000), 0);
        let mut at = 1000;
        for hours in [1, 2, 4, 8, 16, 24, 24] {
            refused_at(&d, at);
            assert_eq!(left_at(&d, at), hours * HOUR);
            // a second one on its way at the same time
            refused_at(&d, at + 5);
            assert_eq!(left_at(&d, at + 5), hours * HOUR - 5);
            at += hours * HOUR;
            assert_eq!(left_at(&d, at), 0);
        }
        gave(&d);
        refused_at(&d, at);
        assert_eq!(left_at(&d, at), HOUR);
        // a clock that was wrong, and a file that is no longer whole
        assert_eq!(left_at(&d, at - 48 * HOUR), 0);
        std::fs::write(file(&d), "x").unwrap();
        assert_eq!(left_at(&d, at), 0);
        let _ = std::fs::remove_dir_all(&d);
    }
}
