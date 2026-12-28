//! Core badges of a game. Which badges exist is decided here (and later by rules and extensions);
//! a theme only decides how they look. Keys: not-installed, favourite, hidden, running, new,
//! completed, achievements, update. Any other key is an extension's and is drawn generically.

use super::mirror::Badge;

/// What the core badges are made from.
#[derive(Debug, Clone, Copy, Default)]
pub struct Flags {
    /// The game is not installed (shows a "Not installed" badge). Stored this way round so a
    /// `Flags` built with `..Default::default()` is an installed game.
    pub not_installed: bool,
    /// Favourite.
    pub favourite: bool,
    /// Hidden from the library.
    pub hidden: bool,
    /// Running now.
    pub running: bool,
    /// Added recently and never played.
    pub is_new: bool,
    /// Marked completed.
    pub completed: bool,
    /// An update is available.
    pub update: bool,
    /// Unlocked and total achievements, when a source gave them.
    pub achievements: Option<(u32, u32)>,
}

/// The badges in display order: running, update, new, favourite, completed, achievements,
/// hidden, not installed.
pub fn core_badges(f: &Flags) -> Vec<Badge> {
    let mut v = Vec::new();
    if f.running {
        v.push(Badge::new("running", "Running", "status", "good"));
    }
    if f.update {
        v.push(Badge::new("update", "Update", "flag", "warn"));
    }
    if f.is_new {
        v.push(Badge::new("new", "New", "flag", "good"));
    }
    if f.favourite {
        v.push(Badge::new("favourite", "Favourite", "status", "accent"));
    }
    if f.completed {
        let mut b = Badge::new("completed", "Completed", "status", "good");
        b.progress = 1.0;
        v.push(b);
    }
    if let Some((got, total)) = f.achievements
        && total > 0
    {
        let mut b = Badge::new("achievements", "Achievements", "count", "neutral");
        b.value = format!("{got}/{total}");
        b.progress = (got.min(total) as f32) / total as f32;
        v.push(b);
    }
    if f.hidden {
        v.push(Badge::new("hidden", "Hidden", "status", "neutral"));
    }
    if f.not_installed {
        v.push(Badge::new(
            "not-installed",
            "Not installed",
            "status",
            "warn",
        ));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(f: &Flags) -> Vec<String> {
        core_badges(f).into_iter().map(|b| b.key).collect()
    }

    #[test]
    fn an_ordinary_installed_game_has_no_badges() {
        assert!(
            core_badges(&Flags {
                ..Default::default()
            })
            .is_empty()
        );
    }

    #[test]
    fn a_patch_built_with_defaults_is_an_installed_game() {
        let f = Flags {
            favourite: true,
            ..Default::default()
        };
        assert_eq!(keys(&f), ["favourite"], "no Not installed badge");
        assert_eq!(keys(&Flags::default()), Vec::<String>::new());
    }

    #[test]
    fn order_is_fixed() {
        let f = Flags {
            not_installed: true,
            favourite: true,
            hidden: true,
            running: true,
            is_new: true,
            completed: true,
            update: true,
            achievements: Some((1, 4)),
        };
        assert_eq!(
            keys(&f),
            [
                "running",
                "update",
                "new",
                "favourite",
                "completed",
                "achievements",
                "hidden",
                "not-installed"
            ]
        );
    }

    #[test]
    fn achievements_show_counts_and_never_a_made_up_zero_total() {
        let b = core_badges(&Flags {
            achievements: Some((3, 12)),
            ..Default::default()
        });
        assert_eq!(b[0].value, "3/12");
        assert!((b[0].progress - 0.25).abs() < 1e-6);
        assert!(
            core_badges(&Flags {
                achievements: Some((0, 0)),
                ..Default::default()
            })
            .is_empty(),
            "no total = no badge"
        );
        let b = core_badges(&Flags {
            achievements: Some((9, 4)),
            ..Default::default()
        });
        assert_eq!(b[0].progress, 1.0, "clamped");
    }

    #[test]
    fn badges_without_progress_say_so() {
        let b = core_badges(&Flags {
            favourite: true,
            ..Default::default()
        });
        assert_eq!(b[0].progress, -1.0);
    }
}
