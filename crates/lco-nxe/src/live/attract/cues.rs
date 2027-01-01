//! How one game gives way to the next in attract mode, and what OLED mode leaves on the screen: only the plan, without the
//! doing, so that it can be tested without a screen. SPDX-License-Identifier: GPL-3.0-only
use std::time::Duration;

/// the change that begins by itself: the pictures blend for so long
pub(super) const BLEND: u64 = 1200;
/// the one the user asks for with a press
pub(super) const QUICK: u64 = 400;
/// what still blends when the user presses is brought to its end in so long
pub(super) const HASTE: u64 = 200;
/// the black is full after so long, in every theme
const TO_BLACK: u64 = 600;
/// a trailer needs so long until its first picture is there
const SPIN_UP: u64 = 500;
/// a game without a trailer stands for so long
pub(super) const PICTURE: Duration = Duration::from_secs(14);
/// a short trailer runs again, whole, until a game had at least so long
const SHORTEST: f64 = 12.0;
/// of the user's own trailer, which may be of any length, no more is shown
pub(super) const LONGEST: Duration = Duration::from_secs(30);
/// OLED mode "corners": the name and the clock are seen for so long
const GLANCE: Duration = Duration::from_secs(6);
/// the two keys are shown for so long
const KEYS: Duration = Duration::from_secs(8);

/// The setting "Between games".
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) enum How {
    /// one trailer runs over into the next
    Blend,
    /// the next game's artwork comes first, then its trailer
    #[default]
    Artwork,
    /// a short black between two games
    Black,
}
impl How {
    pub fn of(word: &str) -> How {
        match word {
            "blend" => How::Blend,
            "black" => How::Black,
            _ => How::Artwork,
        }
    }
    /// The artwork is in front: its trailer may begin after so long. Where the artwork is only there because the trailer was
    /// late, that is soon.
    pub fn film_after(self) -> Duration {
        Duration::from_millis(match self {
            How::Artwork => 3600 - SPIN_UP + 200,
            How::Blend | How::Black => 1500,
        })
    }
    /// After so long of a trailer that lasts `whole` the change begins: the trailer reaches its end just as it is gone.
    pub fn turn_after(self, whole: Duration) -> Duration {
        let lead = Duration::from_millis(match self {
            How::Blend => BLEND + SPIN_UP + 200,
            How::Artwork => BLEND + 200,
            How::Black => TO_BLACK + 100,
        });
        whole.min(LONGEST).saturating_sub(lead)
    }
}

/// So often a trailer of this length runs, always whole.
pub(super) fn runs(length: Duration) -> u32 {
    let s = length.as_secs_f64().max(1.0);
    (SHORTEST / s).ceil().clamp(1.0, 12.0) as u32
}

/// One thing that happens in a change.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Cue {
    /// the game's artwork goes into the layer behind
    Art,
    /// its trailer begins in the layer behind
    Film,
    /// Nothing goes on before the trailer's first picture is there. Does none come, the artwork takes its place (`true`), or
    /// all stays as it is.
    Wait(bool),
    /// the layer behind comes to the front, in so many milliseconds
    Flip(u64),
    /// the name comes or goes, in so many milliseconds
    Name(bool, u64),
    /// the words are the next game's from here on
    Words,
    /// black over all of it
    Black(bool),
    /// what is behind is let go
    Clear,
}

/// Each cue, and how many milliseconds after the one before it.
pub(super) type Plan = Vec<(u64, Cue)>;

/// The first game: nothing is there before it.
pub(super) fn first() -> Plan {
    vec![
        (0, Cue::Art),
        (0, Cue::Flip(0)),
        (0, Cue::Words),
        (0, Cue::Name(true, 0)),
    ]
}
/// From one game to the next. `film`: its trailer is there already.
pub(super) fn change(how: How, film: bool) -> Plan {
    let mut l = vec![];
    // a trailer that is there is shown at once, except where the artwork is to come first
    let film = film && how != How::Artwork;
    let behind = |at: u64, l: &mut Plan| {
        if film {
            l.extend([(at, Cue::Film), (0, Cue::Wait(true))]);
        } else {
            l.push((at, Cue::Art));
        }
    };
    if how == How::Black {
        l.extend([(0, Cue::Name(false, 450)), (0, Cue::Black(true))]);
        behind(TO_BLACK + 50, &mut l);
        l.extend([
            (0, Cue::Flip(0)),
            (0, Cue::Words),
            (0, Cue::Clear),
            (0, Cue::Black(false)),
            (400, Cue::Name(true, 700)),
        ]);
        return l;
    }
    behind(0, &mut l);
    l.extend([
        (0, Cue::Flip(BLEND)),
        (0, Cue::Name(false, 450)),
        (500, Cue::Words),
        (250, Cue::Name(true, 700)),
        (BLEND - 650, Cue::Clear),
    ]);
    l
}
/// The user wants another game: quickly, and its artwork first, whatever the setting says.
pub(super) fn by_hand() -> Plan {
    vec![
        (0, Cue::Art),
        (0, Cue::Flip(QUICK)),
        (0, Cue::Black(false)),
        (0, Cue::Name(false, 200)),
        (250, Cue::Words),
        (0, Cue::Name(true, 300)),
        (QUICK - 150, Cue::Clear),
    ]
}
/// The user wants another game in the middle of a change: the blend is over in `left` milliseconds, then the layer behind is free. With
/// `words` the name is not yet that of the game in front.
pub(super) fn make_way(left: u64, words: bool) -> Plan {
    let mut l = vec![(0, Cue::Name(false, HASTE))];
    // not a picture of the blend may be missing
    let over = if left > 0 { left + 50 } else { 0 };
    if words {
        l.extend([(over.max(HASTE), Cue::Words), (0, Cue::Clear)]);
    } else {
        l.push((over, Cue::Clear));
    }
    l
}
/// The trailer of the game whose artwork is in front.
pub(super) fn trailer() -> Plan {
    vec![
        (0, Cue::Film),
        (0, Cue::Wait(false)),
        (0, Cue::Flip(BLEND)),
        (BLEND + 100, Cue::Clear),
    ]
}

/// The setting "OLED mode".
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) enum Oled {
    Off,
    /// the name and the clock are seen for a moment, each time in other corners
    Corners,
    /// they are always there, dim, and never stand still
    #[default]
    Dim,
    /// only the pictures
    Nothing,
}
impl Oled {
    pub fn of(word: &str) -> Oled {
        match word {
            "off" => Oled::Off,
            "corners" => Oled::Corners,
            "none" => Oled::Nothing,
            _ => Oled::Dim,
        }
    }
    /// The name and the clock change their corners with every game.
    pub fn swaps(self) -> bool {
        matches!(self, Oled::Corners | Oled::Dim)
    }
}

/// How it stands with the words, as the change has them.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(super) struct Words {
    /// the change lets the name be seen
    pub name: bool,
    /// ... and it comes or goes in so many milliseconds
    pub ms: u64,
    pub black: bool,
    /// since the words are this game's
    pub since: Duration,
    /// so many games were named before this one
    pub games: u32,
    /// since attract mode began, or the user asked for another game
    pub run: Duration,
    /// since it began
    pub whole: Duration,
}
/// What is seen beside the pictures.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Seen {
    pub name: bool,
    pub ms: u64,
    pub clock: bool,
    pub shade: bool,
    pub keys: bool,
    pub swapped: bool,
    pub light: f32,
    /// how far the words are from their place, in parts of the screen's width and height
    pub drift: (f32, f32),
    /// and how long the way there takes
    pub drift_ms: u64,
}
impl Oled {
    pub fn seen(self, w: &Words) -> Seen {
        let mut s = Seen {
            name: w.name,
            ms: w.ms,
            clock: !w.black,
            shade: true,
            keys: w.since < KEYS && w.name,
            swapped: self.swaps() && w.games % 2 == 1,
            light: 1.0,
            drift: spot(w),
            drift_ms: 2000,
        };
        match self {
            Oled::Off => {}
            Oled::Corners => {
                let lit = w.name && w.since < GLANCE;
                if w.name && !lit {
                    s.ms = 1200;
                }
                (s.name, s.clock, s.shade) = (lit, lit, lit);
                s.keys = lit && w.run < KEYS;
            }
            Oled::Dim => {
                // the clock goes to its other corner with the name
                s.clock = w.name;
                s.keys = w.name && w.run < KEYS;
                s.light = 0.45;
                s.drift = wander(w.whole);
                s.drift_ms = 1000;
            }
            Oled::Nothing => {
                (s.name, s.clock, s.shade, s.keys) = (false, false, false, false);
                s.drift = (0.0, 0.0);
            }
        }
        s
    }
}
/// Nothing bright keeps its place: a few steps aside with every game, and every 20 seconds besides.
fn spot(w: &Words) -> (f32, f32) {
    let beat = u64::from(w.games) + w.since.as_secs() / 20;
    let (x, y) = [(0.0, 0.0), (36.0, 24.0), (12.0, 44.0), (48.0, 12.0)][(beat % 4) as usize];
    (x / 1920.0, y / 1080.0)
}
/// To and fro, 5 of 1920 across and 3 of 1080 upwards a second. The two ways do not take equally long, so the words come along another
/// line each time.
fn wander(run: Duration) -> (f32, f32) {
    let way = |speed: u64, room: u64| {
        let at = (run.as_secs() * speed) % (2 * room);
        at.min(2 * room - at) as f32
    };
    (way(5, 260) / 1920.0, way(3, 151) / 1080.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [How; 3] = [How::Blend, How::Artwork, How::Black];
    fn secs(s: f64) -> Duration {
        Duration::from_secs_f64(s)
    }
    fn at(l: &Plan, c: Cue) -> u64 {
        let i = l.iter().position(|x| x.1 == c).expect("it is in the plan");
        l[..=i].iter().map(|x| x.0).sum()
    }
    fn has(l: &Plan, c: Cue) -> bool {
        l.iter().any(|x| x.1 == c)
    }

    #[test]
    fn the_words_of_the_settings() {
        assert_eq!(How::of("artwork"), How::Artwork);
        assert_eq!(How::of("blend"), How::Blend);
        assert_eq!(How::of("black"), How::Black);
        assert_eq!(How::of(""), How::default());
        assert_eq!(Oled::of("off"), Oled::Off);
        assert_eq!(Oled::of("corners"), Oled::Corners);
        assert_eq!(Oled::of("dim"), Oled::Dim);
        assert_eq!(Oled::of("none"), Oled::Nothing);
        assert_eq!(Oled::of(""), Oled::default());
    }

    /// The fault this was made for: the game before was taken away first, and its wallpaper was seen again.
    #[test]
    fn nothing_is_let_go_while_it_is_seen() {
        for how in ALL {
            for film in [false, true] {
                let l = change(how, film);
                let (mut flipped, mut black) = (None, None);
                let mut t = 0;
                for (d, c) in &l {
                    t += d;
                    match c {
                        Cue::Flip(ms) => flipped = Some(t + ms),
                        Cue::Black(true) => black = Some(t + TO_BLACK),
                        Cue::Clear => assert!(t >= flipped.expect("flipped first"), "{how:?}"),
                        _ => {}
                    }
                    if *c == Cue::Flip(0) {
                        assert!(t >= black.expect("under the black"), "{how:?}");
                    }
                }
                assert!(has(&l, Cue::Clear) && flipped.is_some());
            }
        }
    }

    #[test]
    fn the_name_is_never_changed_while_it_is_seen() {
        for l in [
            change(How::Blend, true),
            change(How::Blend, false),
            change(How::Artwork, true),
            change(How::Black, true),
            change(How::Black, false),
            by_hand(),
        ] {
            let mut gone = None;
            let mut t = 0;
            for (d, c) in l {
                t += d;
                match c {
                    Cue::Name(false, ms) => gone = Some(t + ms),
                    Cue::Words => assert!(t >= gone.take().expect("it goes first")),
                    _ => {}
                }
            }
            assert_eq!(gone, None, "the words changed");
        }
    }

    #[test]
    fn only_the_blend_and_the_black_go_from_trailer_to_trailer() {
        assert!(has(&change(How::Blend, true), Cue::Film));
        assert!(has(&change(How::Black, true), Cue::Film));
        assert!(!has(&change(How::Artwork, true), Cue::Film));
        for how in ALL {
            let l = change(how, false);
            assert!(has(&l, Cue::Art) && !has(&l, Cue::Film));
        }
        // the trailer of a change that finds none has its artwork in its place
        assert!(has(&change(How::Blend, true), Cue::Wait(true)));
        assert!(has(&trailer(), Cue::Wait(false)));
    }

    #[test]
    fn black_is_over_before_the_name_comes() {
        let l = change(How::Black, true);
        assert!(at(&l, Cue::Film) >= at(&l, Cue::Black(true)) + TO_BLACK);
        assert!(at(&l, Cue::Black(false)) < at(&l, Cue::Name(true, 700)));
        assert!(!has(&change(How::Blend, true), Cue::Black(true)));
    }

    #[test]
    fn a_press_is_answered_in_half_a_second() {
        let whole: u64 = by_hand().iter().map(|x| x.0).sum();
        assert!(whole <= 550, "{whole}");
        assert!(whole >= QUICK);
    }

    #[test]
    fn a_trailer_runs_whole_and_ends_as_it_is_gone() {
        assert_eq!(runs(secs(20.0)), 1);
        assert_eq!(runs(secs(15.0)), 1);
        assert_eq!(runs(secs(8.0)), 2);
        assert_eq!(runs(secs(6.0)), 2);
        assert_eq!(runs(secs(0.1)), 12);
        for how in ALL {
            let t = how.turn_after(secs(20.0));
            assert!(t < secs(20.0) && t > secs(17.0), "{how:?} {t:?}");
            // two minutes of the user's own are not sat through
            assert!(how.turn_after(secs(120.0)) < LONGEST);
            assert_eq!(how.turn_after(secs(0.2)), Duration::ZERO);
        }
        // the one before is still running when it is covered
        assert!(How::Artwork.turn_after(secs(20.0)) + Duration::from_millis(BLEND) < secs(20.0));
    }

    #[test]
    fn a_press_in_the_middle_of_a_change_is_answered_too() {
        // the blend is brought to its end, and only then the layer behind is let go
        for words in [false, true] {
            let l = make_way(HASTE, words);
            assert_eq!(l[0], (0, Cue::Name(false, HASTE)));
            assert!(at(&l, Cue::Clear) > HASTE, "{l:?}");
            // the next game's picture begins to come in half a second at the most
            assert!(l.iter().map(|x| x.0).sum::<u64>() <= 300, "{l:?}");
            assert_eq!(has(&l, Cue::Words), words);
            assert!(!words || at(&l, Cue::Words) >= HASTE);
        }
        // nothing blends: at once
        assert_eq!(make_way(0, false).iter().map(|x| x.0).sum::<u64>(), 0);
        // and the black of a change that was broken off goes
        assert!(has(&by_hand(), Cue::Black(false)));
    }

    fn words(name: bool, since: f64, games: u32, run: f64) -> Words {
        Words {
            name,
            ms: 700,
            since: secs(since),
            games,
            run: secs(run),
            whole: secs(run),
            ..Words::default()
        }
    }

    #[test]
    fn off_is_as_it_was() {
        let s = Oled::Off.seen(&words(true, 3.0, 5, 90.0));
        assert!(s.name && s.clock && s.shade && s.keys && !s.swapped);
        assert_eq!(s.light, 1.0);
        assert!(!Oled::Off.seen(&words(true, 9.0, 5, 90.0)).keys);
        // the clock stays while the names change, and goes with the black
        assert!(Oled::Off.seen(&words(false, 3.0, 5, 90.0)).clock);
        let black = Words {
            black: true,
            ..words(false, 3.0, 5, 90.0)
        };
        assert!(!Oled::Off.seen(&black).clock);
        // a few steps aside after 20 seconds
        let a = Oled::Off.seen(&words(true, 3.0, 0, 3.0)).drift;
        let b = Oled::Off.seen(&words(true, 23.0, 0, 23.0)).drift;
        assert_ne!(a, b);
    }

    #[test]
    fn corners_are_seen_for_a_moment_and_never_twice_in_the_same_place() {
        let s = Oled::Corners.seen(&words(true, 3.0, 0, 3.0));
        assert!(s.name && s.clock && s.shade && s.keys && !s.swapped);
        let s = Oled::Corners.seen(&words(true, 7.0, 0, 7.0));
        assert!(!s.name && !s.clock && !s.shade && !s.keys);
        assert_eq!(s.ms, 1200, "slowly");
        let s = Oled::Corners.seen(&words(true, 3.0, 1, 40.0));
        assert!(s.name && s.swapped && !s.keys);
    }

    #[test]
    fn dim_is_dim_and_never_stands_still() {
        let mut was = None;
        for t in 0..3600 {
            let s = Oled::Dim.seen(&words(true, 3.0, 0, f64::from(t)));
            assert!(s.name && s.clock && s.light < 0.5);
            let (x, y) = s.drift;
            assert!((0.0..=0.136).contains(&x) && (0.0..=0.14).contains(&y));
            assert_ne!(Some(s.drift), was, "at {t}");
            // never far at once
            if let Some((a, b)) = was {
                assert!((x - a).abs() < 0.003 && (y - b).abs() < 0.003, "at {t}");
            }
            was = Some(s.drift);
        }
        // both go to their other corners, unseen
        let s = Oled::Dim.seen(&words(false, 3.0, 1, 40.0));
        assert!(!s.name && !s.clock && s.swapped);
    }

    #[test]
    fn nothing_is_nothing() {
        let s = Oled::Nothing.seen(&words(true, 1.0, 0, 1.0));
        assert!(!s.name && !s.clock && !s.shade && !s.keys);
    }
}
