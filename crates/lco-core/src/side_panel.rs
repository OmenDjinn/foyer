//! `Library.side` (Theme API 1.53), what stands beside a list about the game in front: which picture is the best there
//! is, and the words of the facts under it. The files and the pictures are the host's (`lco-nxe` `live/side.rs`).

use crate::ui_words::{hours_text, tr};

/// A picture of a game, as far as it is here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Have {
    /// not on the disk
    No,
    /// on the disk, being made to size
    Coming,
    /// made, ready to be shown
    Ready,
}

/// `SideGame.kind`, best first: the wide cover with the title in it, the wide background (only together with a logo),
/// the upright cover, the square tile, else the tile made of the name. "" while a better one than all that is here
/// is being made.
pub fn side_kind(wide: Have, hero: Have, logo: Have, cover: bool, generated: bool) -> &'static str {
    let both = match (hero, logo) {
        (Have::No, _) | (_, Have::No) => Have::No,
        (Have::Ready, Have::Ready) => Have::Ready,
        _ => Have::Coming,
    };
    match (wide, both) {
        (Have::Ready, _) => "wide",
        (Have::Coming, _) => "",
        (_, Have::Ready) => "hero",
        (_, Have::Coming) => "",
        _ if cover => "cover",
        _ if !generated => "tile",
        _ => "name",
    }
}

/// "Played yesterday" as the value beside "Last played": "Yesterday"; a game never played says "Never".
pub fn side_last(played_text: &str) -> String {
    if played_text.is_empty() {
        return tr("Never");
    }
    let t = played_text.strip_prefix("Played ").unwrap_or(played_text);
    let mut c = t.chars();
    let first: String = c.next().into_iter().flat_map(char::to_uppercase).collect();
    tr(&format!("{first}{}", c.as_str()))
}

/// `SideGame.facts` as (key, label, value), in their order; one that is not known is left out.
pub fn side_facts(
    played_text: &str,
    seconds: i64,
    runner: &str,
    platform: &str,
    size: &str,
) -> Vec<(&'static str, String, String)> {
    let time = if seconds < 30 {
        String::new()
    } else {
        hours_text(seconds)
    };
    [
        ("last-played", "Last played", side_last(played_text)),
        ("playtime", "Time played", time),
        ("runner", "Runs with", runner.to_string()),
        ("platform", "Platform", platform.to_string()),
        ("size", "Size", size.to_string()),
    ]
    .into_iter()
    .filter(|f| !f.2.is_empty())
    .map(|(k, l, v)| (k, tr(l), v))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::Have::{Coming, No, Ready};
    use super::*;

    #[test]
    fn the_best_picture_there_is() {
        assert_eq!(side_kind(Ready, Ready, Ready, true, false), "wide");
        assert_eq!(side_kind(No, Ready, Ready, true, false), "hero");
        // a background without a logo says nothing about the game
        assert_eq!(side_kind(No, Ready, No, true, false), "cover");
        assert_eq!(side_kind(No, No, Ready, false, false), "tile");
        assert_eq!(side_kind(No, No, No, false, true), "name");
    }

    #[test]
    fn a_better_one_on_its_way_is_waited_for() {
        assert_eq!(side_kind(Coming, Ready, Ready, true, false), "");
        assert_eq!(side_kind(No, Ready, Coming, true, false), "");
        // one that is not on the disk is not waited for
        assert_eq!(side_kind(No, Coming, No, true, false), "cover");
    }

    #[test]
    fn the_facts_in_order_and_without_the_unknown() {
        let all = side_facts("Played yesterday", 43_200, "Wine", "Windows", "58.3 GB");
        let said: Vec<_> = all
            .iter()
            .map(|f| (f.0, f.1.as_str(), f.2.as_str()))
            .collect();
        assert_eq!(
            said,
            [
                ("last-played", "Last played", "Yesterday"),
                ("playtime", "Time played", "12 h"),
                ("runner", "Runs with", "Wine"),
                ("platform", "Platform", "Windows"),
                ("size", "Size", "58.3 GB"),
            ]
        );
        let none = side_facts("", 0, "", "", "");
        assert_eq!(none.len(), 1);
        assert_eq!(none[0].2, "Never");
    }

    #[test]
    fn when_it_was_last_played() {
        assert_eq!(side_last("Played 3 days ago"), "3 days ago");
        assert_eq!(side_last("Played today"), "Today");
        assert_eq!(side_last("Played in March 2025"), "In March 2025");
    }
}
