//! The mock data of the `Frames` global (theme API 1.12, PresentMon): a full Captures-style page, so a theme author
//! sees every part of it in `lco-theme dev`: five sessions of two games (the newest one is being recorded), five tiles, a VRR
//! panel with its scale, a frame-time chart of 120 points, a 20-bar histogram, warnings and a two-session comparison
//! (filled, but `comparing` is false: the page shows the one session; a theme flips between them with the picks).

use super::*;

/// A frame-time line as Path commands in a 1000 x 1000 box (y 0 at the top): `points` samples of `base_ms` plus a
/// wobble and a spike now and then, on a scale of 0 to `top_ms`.
fn line(points: usize, base_ms: f64, wobble: f64, phase: f64, top_ms: f64) -> String {
    let mut out = String::new();
    for i in 0..points {
        let x = 1000.0 * i as f64 / (points - 1) as f64;
        let t = i as f64;
        let mut ms =
            base_ms + wobble * (t * 0.7 + phase).sin() + 0.5 * wobble * (t * 2.3 + phase).cos();
        if i % 37 == 20 {
            ms += 6.0 * wobble;
        }
        let y = 1000.0 - 1000.0 * (ms / top_ms).clamp(0.0, 1.0);
        out.push_str(&format!(
            "{} {x:.1} {y:.1} ",
            if i == 0 { "M" } else { "L" }
        ));
    }
    out.trim_end().to_string()
}

impl MockApp {
    fn frame_ticks(&self, ticks: &[(f32, &str)]) -> Value {
        ApiSchema::model(
            ticks
                .iter()
                .map(|(at, text)| {
                    self.sc("FrameTick")
                        .set("at", *at)
                        .set("text", *text)
                        .build()
                })
                .collect(),
        )
    }

    /// Set every property of the `Frames` global (once per instance, called by `populate`).
    pub(super) fn populate_frames(&self, inst: &ComponentInstance) {
        let sg = |p: &str, v: Value| self.set(inst, "Frames", p, v);
        let session = |title: &str,
                       when: &str,
                       len: &str,
                       fps: &str,
                       limit: &str,
                       size: &str,
                       picked,
                       live,
                       level: i32,
                       game: i32| {
            self.sc("FrameSession")
                .set("title", title)
                .set("when", when)
                .set("length", len)
                .set("fps", fps)
                .set("limit", limit)
                .set("size", size)
                .set("picked", picked)
                .set("live", live)
                .set("art", px(3, 36, 36))
                .set("has-art", true)
                .set(
                    "initial",
                    title
                        .chars()
                        .next()
                        .map(|c| c.to_uppercase().to_string())
                        .unwrap_or_default(),
                )
                .set("level", level)
                .set("key", (game + 1).to_string())
                .set("game", game)
                .set("second", format!("{when}\u{2009}\u{b7}\u{2009}{len}"))
                .set("fps-text", if fps.is_empty() { "\u{2013}" } else { fps })
                .set("tile", px(3, 36, 36))
                .build()
        };
        let tile =
            |id: &str, label: &str, value: &str, unit: &str, sub: &str, level: i32, meter: f32| {
                self.sc("FrameTile")
                    .set("id", id)
                    .set("label", label)
                    .set("value", value)
                    .set("unit", unit)
                    .set("sub", sub)
                    .set("level", level)
                    .set("meter", meter)
                    .build()
            };
        let strs = |v: &[&str]| -> Value { v.to_vec().into_value() };
        let ints =
            |v: &[i32]| -> Value { ApiSchema::model(v.iter().map(|x| n(*x as f64)).collect()) };
        sg("available", b(true));
        sg("title", s("2 games \u{b7} 5 sessions"));
        sg("subtitle", s("5 sessions in ~/Documents/PresentMon"));
        sg("empty-text", s("No recordings yet"));
        sg(
            "sessions",
            ApiSchema::model(vec![
                session(
                    "Mock Game",
                    "Now",
                    "02:31",
                    "138",
                    "141 fps, front edge",
                    "1.1 MB",
                    false,
                    true,
                    -1,
                    0,
                ),
                session(
                    "Mock Game",
                    "Today 21:14",
                    "12:04",
                    "141",
                    "141 fps, front edge",
                    "4.2 MB",
                    false,
                    false,
                    0,
                    0,
                ),
                session(
                    "Mock Game",
                    "3 Dec 21:14",
                    "31:40",
                    "96",
                    "",
                    "10.9 MB",
                    false,
                    false,
                    1,
                    0,
                ),
                session(
                    "Mock Game",
                    "1 Dec 18:02",
                    "",
                    "",
                    "",
                    "812 KB",
                    false,
                    false,
                    -1,
                    0,
                ),
                session(
                    "Other Game",
                    "30 Nov 20:40",
                    "05:12",
                    "58",
                    "",
                    "2.0 MB",
                    false,
                    false,
                    1,
                    1,
                ),
            ]),
        );
        // two games: the four sessions of "Mock Game" (the newest is being recorded, so the one in front is the second),
        // then the one of "Other Game"
        let game = |title: &str,
                    count: i32,
                    first: i32,
                    front: i32,
                    when: &str,
                    fps: &str,
                    level: i32,
                    live| {
            self.sc("FrameGame")
                .set("title", title)
                .set("key", (first.min(1) + 1).to_string())
                .set("art", px(3, 36, 36))
                .set("has-art", true)
                .set(
                    "initial",
                    title
                        .chars()
                        .next()
                        .map(|c| c.to_uppercase().to_string())
                        .unwrap_or_default(),
                )
                .set("count", count)
                .set("first", first)
                .set("front", front)
                .set("when", when)
                .set("fps", fps)
                .set("level", level)
                .set("live", live)
                .set("picked", 0)
                .set(
                    "second",
                    format!("{count} sessions\u{2009}\u{b7}\u{2009}{when}"),
                )
                .set("fps-text", if fps.is_empty() { "\u{2013}" } else { fps })
                .set(
                    "header",
                    format!("{title}\u{2002}\u{b7}\u{2002}{count} sessions"),
                )
                .set("tile", px(3, 36, 36))
                .build()
        };
        sg(
            "games",
            ApiSchema::model(vec![
                game("Mock Game", 4, 0, 1, "Now", "141", 0, true),
                game("Other Game", 1, 4, 4, "30 Nov 20:40", "58", 1, false),
            ]),
        );
        sg("selected", n(1.0));
        // 1.21: the second game is open, the cursor on its second session
        sg("open-game", n(1.0));
        sg("cursor-row", n(1.0));
        sg("loading", b(false));
        sg("note", s(""));
        sg("heading", s("Mock Game"));
        sg(
            "detail",
            s(
                "pmcap-MockGame.exe-261211-211406.csv  ·  Vulkan  ·  Hardware: Independent Flip  ·  102 031 frames in 12:04",
            ),
        );
        sg(
            "tiles",
            ApiSchema::model(vec![
                tile(
                    "average",
                    "AVERAGE",
                    "141",
                    "fps",
                    "7.09 ms per frame",
                    0,
                    -1.0,
                ),
                tile("low", "1% LOW", "112", "fps", "8.93 ms per frame", 0, 0.79),
                tile("p99", "99th PERCENTILE", "9.21", "ms", "108 fps", 1, 0.77),
                tile("slowest", "SLOWEST FRAME", "38.4", "ms", "26 fps", 2, 0.18),
                tile(
                    "displayed",
                    "DISPLAYED",
                    "99.4",
                    "%",
                    "of the frames reached the screen",
                    0,
                    0.994,
                ),
            ]),
        );
        // the VRR panel and its scale
        sg("vrr-shown", b(true));
        sg("vrr-label", s("VRR REFRESH RATE (MEDIAN)"));
        sg("vrr-rate", s("141"));
        sg("vrr-unit", s("Hz"));
        sg("vrr-swing", s("±4"));
        sg("vrr-verdict", s("stable"));
        sg("vrr-level", n(0.0));
        sg("vrr-scale-shown", b(true));
        sg("vrr-low", n(0.82));
        sg("vrr-high", n(0.97));
        sg("vrr-at", n(0.9));
        sg("vrr-scale-low", s("48 (floor)"));
        sg("vrr-scale-high", s("144 (max)"));
        sg("vrr-headline", s("The refresh rate follows the game"));
        sg(
            "vrr-explanation",
            s(
                "The display changed its refresh rate in step with the frame rate, within a few hertz.",
            ),
        );
        sg(
            "vrr-detail",
            s("Between 137 and 145 Hz for 96% of the time."),
        );
        sg(
            "vrr-source",
            s(
                "Worked out from the times between display changes; a recording does not say whether VRR was on.",
            ),
        );
        // the chart: two lines (presents, display changes), ticks, a histogram
        sg("chart-title", s("Frame times (ms)"));
        sg("chart-frames", s(&line(120, 7.0, 0.8, 0.0, 20.0)));
        sg("chart-display", s(&line(120, 7.1, 0.5, 1.3, 20.0)));
        sg(
            "chart-area",
            s(&format!(
                "M0 1000 L{} L1000 1000 Z",
                line(120, 7.0, 0.8, 0.0, 20.0).trim_start_matches('M')
            )),
        );
        sg(
            "chart-legend",
            strs(&["Between presents", "Between display changes"]),
        );
        sg(
            "chart-y",
            self.frame_ticks(&[
                (0.0, "0"),
                (0.25, "5"),
                (0.5, "10"),
                (0.75, "15"),
                (1.0, "20"),
            ]),
        );
        sg(
            "chart-x",
            self.frame_ticks(&[
                (0.0, "0:00"),
                (0.25, "3:01"),
                (0.5, "6:02"),
                (0.75, "9:03"),
                (1.0, "12:04"),
            ]),
        );
        sg("histogram-title", s("Distribution"));
        let bars: Vec<f32> = (0..20)
            .map(|i| {
                let d = (i as f32 - 6.0) / 3.0;
                ((-d * d / 2.0).exp() + 0.04 * (i % 3) as f32).min(1.0)
            })
            .collect();
        sg("histogram", bars.into_value());
        sg(
            "histogram-x",
            self.frame_ticks(&[
                (0.0, "0 ms"),
                (0.25, "5"),
                (0.5, "10"),
                (0.75, "15"),
                (1.0, "20+"),
            ]),
        );
        sg(
            "warnings",
            strs(&[
                "The recording has 6 frames longer than 30 ms.",
                "Frame generation was on: the figures count the frames the game made, not the ones it showed.",
            ]),
        );
        // the comparison of two sessions (not shown until `comparing`)
        sg("has-hero", b(true));
        sg("hero", px(5, 64, 36).into());
        sg("verdict", s("Smooth"));
        sg("verdict-level", n(0.0));
        sg(
            "meta",
            strs(&[
                "Today 21:14",
                "12:04",
                "141 fps, front edge",
                "Hardware: Independent Flip",
            ]),
        );
        sg("comparing", b(false));
        sg("compare-title", s("Comparing 2 captures"));
        sg("compare-heads", strs(&["Today 21:14", "3 Dec 21:14"]));
        let row = |id: &str,
                   label: &str,
                   values: &[&str],
                   deltas: &[&str],
                   better: &[i32],
                   bars: &[f32]| {
            self.sc("FrameCompareRow")
                .set("id", id)
                .set("label", label)
                .set("values", values.to_vec())
                .set("deltas", deltas.to_vec())
                .set("better", ints(better))
                .set("bars", bars.to_vec())
                .build()
        };
        sg(
            "compare",
            ApiSchema::model(vec![
                row(
                    "avg-fps",
                    "Average frame rate",
                    &["141", "96"],
                    &["", "\u{2212}32 %"],
                    &[0, -1],
                    &[1.0, 0.68],
                ),
                row(
                    "low1",
                    "1% low",
                    &["112", "71"],
                    &["", "\u{2212}37 %"],
                    &[0, -1],
                    &[1.0, 0.63],
                ),
                row(
                    "p99",
                    "99th percentile",
                    &["9.21 ms", "14.1 ms"],
                    &["", "+53 %"],
                    &[0, -1],
                    &[0.65, 1.0],
                ),
                row(
                    "slowest",
                    "Slowest frame",
                    &["38.4 ms", "52.0 ms"],
                    &["", "+35 %"],
                    &[0, -1],
                    &[0.74, 1.0],
                ),
            ]),
        );
        sg(
            "compare-paths",
            vec![
                line(120, 7.0, 0.8, 0.0, 20.0),
                line(120, 10.4, 1.6, 2.0, 20.0),
            ]
            .into_value(),
        );
    }
}
