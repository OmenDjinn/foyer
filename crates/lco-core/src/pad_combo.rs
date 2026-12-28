//! The in-game overlay button (the console's "Home button"): the pad buttons a combo is made of,
//! their names in `config.toml` (`overlay_buttons = "guide"`, `"back+start"`, ...) and the timings
//! the console and the overlay share.
//!
//! A tap of the combo while a game is in front opens the overlay; holding it [`HOLD`] brings the
//! console to the front. The overlay (`lutris-console --overlay`) exits with [`EXIT_TO_CONSOLE`]
//! when the combo was held while it was open.

use std::time::Duration;

/// Holding the combo this long means "go to the console" instead of "open the overlay".
pub const HOLD: Duration = Duration::from_millis(600);

/// Exit code of `lutris-console --overlay` that asks the console to come to the front.
pub const EXIT_TO_CONSOLE: i32 = 10;

/// The combo used when the setting is empty or names no known button.
pub const DEFAULT_COMBO: &str = "guide";

/// The choices of the Settings row: (value, label). Any other `+`-separated combo can be written in
/// `config.toml` by hand.
pub const PRESETS: &[(&str, &str)] = &[
    ("guide", "Home button"),
    ("back+start", "Select + Start"),
    ("ls+rs", "L3 + R3"),
    ("back+guide", "Select + Home"),
    ("start+lb+rb", "LB + RB + Start"),
];

/// The glyph set of `Input.pad-family` and `Input.glyph-set` for a pad: "playstation" for a Sony
/// pad, else "xbox". The one place that names the two values; the NXE console host and the overlay
/// process both fill the contract's `Input` members through it (a Nintendo pad has no glyph set of
/// its own in NXE and shows the Xbox letters).
pub fn glyph_set(playstation: bool) -> &'static str {
    if playstation { "playstation" } else { "xbox" }
}

/// The two-valued `Input.glyph-set` for a pad-family value the host may set on `Input.pad-family`
/// ("xbox", "playstation", "playstation-swapped", "nintendo", "universal"): "playstation" stays
/// "playstation", every other value (and any unknown one) reads "xbox", because the old property
/// only knows those two.
pub fn glyph_set_for(family: &str) -> &'static str {
    if family == "playstation" {
        "playstation"
    } else {
        "xbox"
    }
}

/// One pad button, in the Xbox layout's names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[allow(missing_docs)]
pub enum PadButton {
    A,
    B,
    X,
    Y,
    Back,
    Start,
    Guide,
    Lb,
    Rb,
    Lt,
    Rt,
    Ls,
    Rs,
    Up,
    Down,
    Left,
    Right,
}

impl PadButton {
    /// Every button.
    pub const ALL: [PadButton; 17] = [
        PadButton::A,
        PadButton::B,
        PadButton::X,
        PadButton::Y,
        PadButton::Back,
        PadButton::Start,
        PadButton::Guide,
        PadButton::Lb,
        PadButton::Rb,
        PadButton::Lt,
        PadButton::Rt,
        PadButton::Ls,
        PadButton::Rs,
        PadButton::Up,
        PadButton::Down,
        PadButton::Left,
        PadButton::Right,
    ];

    /// The name written in `config.toml`.
    pub fn name(self) -> &'static str {
        match self {
            PadButton::A => "a",
            PadButton::B => "b",
            PadButton::X => "x",
            PadButton::Y => "y",
            PadButton::Back => "back",
            PadButton::Start => "start",
            PadButton::Guide => "guide",
            PadButton::Lb => "lb",
            PadButton::Rb => "rb",
            PadButton::Lt => "lt",
            PadButton::Rt => "rt",
            PadButton::Ls => "ls",
            PadButton::Rs => "rs",
            PadButton::Up => "up",
            PadButton::Down => "down",
            PadButton::Left => "left",
            PadButton::Right => "right",
        }
    }

    /// The name shown to the user.
    pub fn label(self) -> &'static str {
        match self {
            PadButton::A => "A",
            PadButton::B => "B",
            PadButton::X => "X",
            PadButton::Y => "Y",
            PadButton::Back => "Select",
            PadButton::Start => "Start",
            PadButton::Guide => "Home",
            PadButton::Lb => "LB",
            PadButton::Rb => "RB",
            PadButton::Lt => "LT",
            PadButton::Rt => "RT",
            PadButton::Ls => "L3",
            PadButton::Rs => "R3",
            PadButton::Up => "Up",
            PadButton::Down => "Down",
            PadButton::Left => "Left",
            PadButton::Right => "Right",
        }
    }

    /// The name on the pad with this key ("vvvv:pppp@..."; empty or unknown: an Xbox-style pad). One
    /// table for the console and the overlay. A Sony pad gets its own names; Back is Share on a
    /// DualShock 4 and Create on a DualSense.
    pub fn label_for(self, key: &str) -> &'static str {
        let hex = |r: std::ops::Range<usize>| key.get(r).map(|s| s.to_ascii_lowercase());
        if hex(0..4).as_deref() != Some("054c") {
            return self.label();
        }
        let ds4 = matches!(hex(5..9).as_deref(), Some("05c4" | "09cc" | "0ba0"));
        match self {
            PadButton::A => "Cross",
            PadButton::B => "Circle",
            PadButton::X => "Square",
            PadButton::Y => "Triangle",
            PadButton::Lb => "L1",
            PadButton::Rb => "R1",
            PadButton::Lt => "L2",
            PadButton::Rt => "R2",
            PadButton::Back if ds4 => "Share",
            PadButton::Back => "Create",
            PadButton::Start => "Options",
            other => other.label(),
        }
    }

    /// A name or one of its aliases (any case): `select`/`view`/`share` for Back, `menu`/`options`
    /// for Start, `home`/`ps`/`xbox`/`mode` for Guide, `l1`/`r1`/`l2`/`r2`/`l3`/`r3`, `dpup`, ...
    pub fn parse(s: &str) -> Option<PadButton> {
        let s = s.trim().to_ascii_lowercase();
        let s = s
            .strip_prefix("dpad")
            .or_else(|| s.strip_prefix("dp"))
            .unwrap_or(&s)
            .to_string();
        Some(match s.as_str() {
            "a" | "south" | "cross" => PadButton::A,
            "b" | "east" | "circle" => PadButton::B,
            "x" | "west" | "square" => PadButton::X,
            "y" | "north" | "triangle" => PadButton::Y,
            "back" | "select" | "view" | "share" => PadButton::Back,
            "start" | "menu" | "options" => PadButton::Start,
            "guide" | "home" | "ps" | "xbox" | "mode" => PadButton::Guide,
            "lb" | "l1" => PadButton::Lb,
            "rb" | "r1" => PadButton::Rb,
            "lt" | "l2" => PadButton::Lt,
            "rt" | "r2" => PadButton::Rt,
            "ls" | "l3" => PadButton::Ls,
            "rs" | "r3" => PadButton::Rs,
            "up" => PadButton::Up,
            "down" => PadButton::Down,
            "left" => PadButton::Left,
            "right" => PadButton::Right,
            _ => return None,
        })
    }
}

/// The buttons of a combo such as `"back+start"`: sorted, without repeats. Unknown names are
/// skipped; a combo with no known button is the default, Guide alone.
pub fn parse_combo(s: &str) -> Vec<PadButton> {
    let mut v: Vec<PadButton> = s.split('+').filter_map(PadButton::parse).collect();
    v.sort();
    v.dedup();
    if v.is_empty() {
        v.push(PadButton::Guide);
    }
    v
}

/// The combo written back in its canonical form (`"back+start"`).
pub fn combo_value(c: &[PadButton]) -> String {
    c.iter().map(|b| b.name()).collect::<Vec<_>>().join("+")
}

/// The combo as the user reads it: the preset's label, else `"Select + Start"`.
pub fn combo_label(c: &[PadButton]) -> String {
    let v = combo_value(c);
    PRESETS
        .iter()
        .find(|(k, _)| *k == v)
        .map(|(_, l)| l.to_string())
        .unwrap_or_else(|| c.iter().map(|b| b.label()).collect::<Vec<_>>().join(" + "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glyph_set_for_knows_the_five_families() {
        assert_eq!(glyph_set_for("playstation"), "playstation");
        for f in [
            "xbox",
            "playstation-swapped",
            "nintendo",
            "universal",
            "",
            "zzz",
        ] {
            assert_eq!(glyph_set_for(f), "xbox");
        }
    }

    #[test]
    fn combos_parse_with_aliases_and_fall_back_to_guide() {
        assert_eq!(
            parse_combo("start+select"),
            vec![PadButton::Back, PadButton::Start]
        );
        assert_eq!(parse_combo("HOME"), vec![PadButton::Guide]);
        assert_eq!(parse_combo(""), vec![PadButton::Guide]);
        assert_eq!(parse_combo("nonsense"), vec![PadButton::Guide]);
        assert_eq!(combo_value(&parse_combo("r3 + l3")), "ls+rs");
        assert_eq!(combo_label(&parse_combo("back+start")), "Select + Start");
        assert_eq!(combo_label(&parse_combo("a+b")), "A + B");
        for (k, _) in PRESETS {
            assert_eq!(combo_value(&parse_combo(k)), *k, "preset {k} is canonical");
        }
    }
}
