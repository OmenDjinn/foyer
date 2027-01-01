//! The PresentMon page of the launch options: the layer's variables as rows. Each row writes through `var_put` and
//! `var_back`, so Save (a game) and the autosave (the global ones) work as for any variable. SPDX-License-Identifier: GPL-3.0-only
use super::*;
pub(super) use lco_services::launch::pm::*;

impl Live {
    /// The rows of the page. `pm-missing` is there whatever the state.
    pub(super) fn launch_presentmon(&self, o: &Open) -> Vec<Value> {
        let l = &o.vars;
        let installed = lco_media::presentmon::layer_installed();
        let shown = row_ids(installed, l);
        let mut out = vec![];
        let from = |names: &[&str]| -> Vec<(&'static str, Value)> {
            let mine: Vec<&Var> = l
                .iter()
                .filter(|v| names.contains(&v.name.as_str()))
                .collect();
            let above = mine.iter().find(|v| v.from_above() && !v.value.is_empty());
            let mut f = vec![
                ("dirty", b(dlss_changed(l, names))),
                ("inherited", b(above.is_some())),
                ("inherited-from", s(above.map_or("", |v| v.source.as_str()))),
            ];
            if mine.iter().any(|v| v.goes() && v.inherited.is_some()) {
                f.push(("badge", s("The usual one, once it is saved")));
            }
            f
        };
        if !installed {
            out.push(self.row(
                "pm-missing",
                "button",
                "Install PresentMon",
                &[
                    ("text", s("Extensions")),
                    ("help", s("PresentMon limits and measures the frame rate of a game. It is an official extension that is not installed.")),
                ],
            ));
        } else {
            let mut f = from(&[LAYER]);
            f.push(("flag", b(on(l))));
            f.push((
                "help",
                s("Measures every frame, can limit the frame rate and draws its overlay in Vulkan, DXVK and VKD3D games."),
            ));
            out.push(self.row("pm-on", "toggle", "PresentMon", &f));
        }
        if shown.contains(&"pm-s-cap") {
            let c = cap(l);
            out.push(self.row("pm-s-cap", "section", "Frame limit", &[]));
            let names: Vec<(String, String)> = CAPS
                .iter()
                .enumerate()
                .map(|(i, t)| (i.to_string(), t.to_string()))
                .collect();
            let mut f = from(&[CAP]);
            f.extend([
                ("choices", self.choices(&names)),
                ("selected", n(c as f64)),
                ("text", s(CAPS[c])),
                (
                    "help",
                    s("Holds the game to a frame rate. Auto stays just under the highest rate of a variable refresh screen."),
                ),
            ]);
            out.push(self.row("pm-cap", "choice", "Frame limit", &f));
            if shown.contains(&"pm-fps") {
                if let Some(v) = fps(l) {
                    remember(v);
                }
                let v = start_fps(l);
                let mut f = from(&[CAP]);
                f.extend([
                    ("num", n(v as f64)),
                    ("min", n(1.0)),
                    ("max", n(10000.0)),
                    ("step", n(1.0)),
                    ("unit", s(" fps")),
                    ("placeholder", s("type")),
                    (
                        "help",
                        s("Left and right step through the usual rates; A types an exact one."),
                    ),
                ]);
                out.push(self.row("pm-fps", "number", "Limit to", &f));
            }
            if shown.contains(&"pm-sync") {
                let names: Vec<(String, String)> = SYNCS
                    .iter()
                    .map(|x| (x.0.to_string(), x.1.to_string()))
                    .collect();
                let i = sync(l);
                let mut f = from(&[PLACE]);
                f.extend([
                    ("choices", self.choices(&names)),
                    ("selected", n(i as f64)),
                    ("text", s(SYNCS[i].1)),
                    (
                        "help",
                        s("When the game waits for the limit. Async waits at once and has the least latency; the others wait on the screen's clock and give more even frame times."),
                    ),
                ]);
                out.push(self.row("pm-sync", "choice", "Sync", &f));
                let mut f = from(&[REFLEX]);
                f.extend([
                    ("flag", b(reflex(l))),
                    (
                        "help",
                        s("Reflex is used only with async or back edge sync; front edge and predictive never use it."),
                    ),
                ]);
                out.push(self.row(
                    "pm-reflex",
                    "toggle",
                    "Use the game's Reflex when it has it",
                    &f,
                ));
                let g = gap(l);
                let mut f = from(&[GAP]);
                f.extend([
                    ("num", n(g.unwrap_or(0) as f64)),
                    ("min", n(0.0)),
                    ("max", n(GAP_MAX as f64)),
                    ("step", n(GAP_STEP as f64)),
                    ("unit", s(" \u{b5}s")),
                    (
                        "text",
                        s(&g.map_or("Default".into(), |g| format!("{g} \u{b5}s"))),
                    ),
                    ("placeholder", s("type")),
                    (
                        "help",
                        s("Time left for the compositor before the screen's refresh. Default is no gap (0); leave it there unless frames miss refreshes."),
                    ),
                ]);
                out.push(self.row("pm-gap", "number", "Compositor gap", &f));
                let names: Vec<(String, String)> = FGS
                    .iter()
                    .map(|x| (x.0.to_string(), x.1.to_string()))
                    .collect();
                let i = fg(l);
                let mut f = from(&[FG]);
                f.extend([
                    ("choices", self.choices(&names)),
                    ("selected", n(i as f64)),
                    ("text", s(FGS[i].1)),
                    (
                        "help",
                        s("The limit is the rate on the screen: the game renders at the limit divided by this. Auto counts it from the game's Reflex calls. Smooth Motion and lsfg-vk cannot be counted: set their number here."),
                    ),
                ]);
                out.push(self.row("pm-fg", "choice", "Frame generation", &f));
                if shown.contains(&"pm-fg-layer") {
                    let names: Vec<(String, String)> = FG_LAYERS
                        .iter()
                        .map(|x| (x.0.to_string(), x.1.to_string()))
                        .collect();
                    let i = fg_layer(l);
                    let mut f = from(&[FG_LAYER]);
                    f.extend([
                        ("choices", self.choices(&names)),
                        ("selected", n(i as f64)),
                        ("text", s(FG_LAYERS[i].1)),
                        (
                            "help",
                            s("Where the frame generator runs. Auto finds out from the game's Reflex calls. In a game without Reflex choose it, or the limit may not be applied. Smooth Motion and lsfg-vk run after PresentMon, FSR 3 before it on its own thread."),
                        ),
                    ]);
                    out.push(self.row("pm-fg-layer", "choice", "Generator", &f));
                }
                out.push(self.row(
                    "pm-dxvk",
                    "readonly",
                    "Latency of the wait",
                    &[
                        ("text", s("About a frame with V-Sync off")),
                        (
                        "help",
                        s("In DXVK and VKD3D games with V-Sync off the wait adds about a frame of latency (measured: +9 ms at 100 fps); with V-Sync on it costs nothing."),
                    ),
                    ],
                ));
            }
            out.push(self.row("pm-s-overlay", "section", "Overlay", &[]));
            let mut f = from(&[OVERLAY]);
            f.extend([
                ("flag", b(overlay(l))),
                (
                    "help",
                    s("The frame rate and frame times, drawn over the game. Off: they start hidden, and PresentMon in the guide shows them while the game runs."),
                ),
            ]);
            out.push(self.row(
                "pm-overlay",
                "toggle",
                "Show the overlay from the start",
                &f,
            ));
            let names: Vec<(String, String)> = CORNERS
                .iter()
                .map(|x| (x.0.to_string(), x.1.to_string()))
                .collect();
            let i = corner(l);
            let mut f = from(&[CORNER]);
            f.extend([
                ("choices", self.choices(&names)),
                ("selected", n(i as f64)),
                ("text", s(CORNERS[i].1)),
                ("help", s("Where the overlay sits on the screen.")),
            ]);
            out.push(self.row("pm-corner", "choice", "Corner", &f));
            let x = scale(l);
            let mut f = from(&[SCALE]);
            f.extend([
                ("num", n(x.unwrap_or(0.0))),
                ("min", n(SCALE_MIN)),
                ("max", n(SCALE_MAX)),
                ("step", n(0.25)),
                ("text", s(&scale_text(x))),
                (
                    "help",
                    s("How big the overlay is. Automatic follows the size of the game's picture."),
                ),
            ]);
            out.push(self.row("pm-scale", "number", "Size", &f));
            out.push(self.row("pm-s-record", "section", "Recording", &[]));
            let mut f = from(&[RECORD]);
            f.extend([
                ("flag", b(record(l))),
                (
                    "help",
                    s("Each time the game runs, its frames are saved to ~/Documents/PresentMon (about 60 MB an hour at 60 fps)."),
                ),
            ]);
            out.push(self.row("pm-record", "toggle", "Record play sessions", &f));
        }
        out
    }
    /// Left or right on a row of the page. False: not one of its rows.
    pub(in crate::live) fn launch_step(self: &Rc<Live>, id: &str, d: f64) -> bool {
        if !matches!(id, "pm-fps" | "pm-gap" | "pm-scale") {
            return false;
        }
        let d = d.signum();
        if d == 0.0 {
            return true;
        }
        self.sound("list-click");
        self.launch_change(|o| {
            let l = &mut o.vars;
            match id {
                "pm-fps" => {
                    let now = start_fps(l);
                    fps_set(l, fps_step(now, d));
                }
                "pm-gap" => gap_set(l, gap_step(gap(l), d)),
                _ => scale_set(l, scale_step(scale(l), d)),
            }
        });
        true
    }
    /// A on a row of the page. False: not one of its rows.
    pub(super) fn launch_pm_press(self: &Rc<Live>, id: &str) -> bool {
        match id {
            "pm-missing" => {
                self.parts_point_to(lco_parts::parts::PRESENTMON);
                true
            }
            "pm-fps" | "pm-gap" => {
                let (title, hint, value) = {
                    let open = self.launching_with.open.borrow();
                    let Some(o) = open.as_ref() else { return true };
                    match id {
                        "pm-fps" => (
                            "Limit to",
                            "A whole number of frames per second, 1 to 10000",
                            fps(&o.vars).map(|n| n.to_string()).unwrap_or_default(),
                        ),
                        _ => (
                            "Compositor gap",
                            "Microseconds, 0 to 3000. Empty: Default",
                            gap(&o.vars).map(|n| n.to_string()).unwrap_or_default(),
                        ),
                    }
                };
                let value: Vec<char> = value.chars().collect();
                self.put("TextEntry", "title", s(title));
                self.put("TextEntry", "hint", s(hint));
                self.type_in(
                    "text-entry",
                    Entry {
                        owner: format!("form:{id}"),
                        cursor: value.len(),
                        value,
                        shift: false,
                        page: "alpha",
                    },
                );
                true
            }
            _ => false,
        }
    }
    /// A text typed for a row of the page. `None`: not one of its rows.
    pub(super) fn launch_pm_typed(&self, id: &str, typed: &str) -> Option<Result<(), String>> {
        if !matches!(id, "pm-fps" | "pm-gap") {
            return None;
        }
        let t = typed.trim();
        let r = match (id, t.is_empty()) {
            ("pm-gap", true) => Ok(None),
            ("pm-fps", true) => Err("Enter a whole number.".to_string()),
            _ => typed_number(id, t).map(Some),
        };
        let r = r.map(|v| {
            if let Some(o) = self.launching_with.open.borrow_mut().as_mut() {
                match (id, v) {
                    ("pm-fps", Some(n)) => fps_set(&mut o.vars, n),
                    _ => gap_set(&mut o.vars, v),
                }
            }
        });
        Some(r)
    }
}
