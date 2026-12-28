//! The radial menu's picture: `nxe/nxe/screens/radial.slint` (the same component the console's layout editor
//! previews) compiled with slint-interpreter inside a transparent window, and the properties the host sets.
//! The file is embedded with `include_str!`, so the overlay needs no theme folder. SPDX-License-Identifier: GPL-3.0-only

use super::proto::Menu;
use crate::surface::{self, Bgra};
use lco_themes::loader::block_on;
use slint::platform::software_renderer::MinimalSoftwareWindow;
use slint::{ModelRc, SharedString, VecModel};
use slint_interpreter::{Compiler, ComponentHandle, ComponentInstance, DiagnosticLevel, Value};
use std::rc::Rc;

/// The component's file; the console theme imports the same file as `screens/radial.slint`.
const RADIAL: &str = include_str!("../../../../nxe/nxe/screens/radial.slint");

/// The window around the view: it fills the surface and draws nothing else.
const WINDOW: &str = r#"
export component RadialWindow inherits Window {
    background: transparent;
    in property <[string]> labels;
    in property <int> selected: -1;
    in property <string> menu-title;
    in property <bool> center-cancel: true;
    in property <float> alpha: 0.9;
    in property <float> appear: 1.0;
    in property <bool> fired: false;
    RadialView {
        width: parent.width;
        height: parent.height;
        labels: root.labels;
        selected: root.selected;
        title: root.menu-title;
        center-cancel: root.center-cancel;
        alpha: root.alpha;
        appear: root.appear;
        fired: root.fired;
    }
}
"#;

/// The compiled view. Needs the Slint platform of this thread ([`surface::install_platform`]) first.
pub struct View {
    ui: ComponentInstance,
}

impl View {
    pub fn new() -> Result<View, String> {
        let src = format!("{RADIAL}\n{WINDOW}");
        let r = block_on(Compiler::default().build_from_source(src, "radial-window.slint".into()));
        let mut bad = Vec::new();
        for d in r.diagnostics() {
            if d.level() == DiagnosticLevel::Error {
                bad.push(d.to_string());
            }
        }
        if !bad.is_empty() {
            return Err(format!("radial view does not compile: {}", bad.join("; ")));
        }
        let ui = r
            .component("RadialWindow")
            .ok_or("radial view: no RadialWindow")?
            .create()
            .map_err(|e| e.to_string())?;
        ui.show().map_err(|e| e.to_string())?;
        Ok(View { ui })
    }

    fn set(&self, name: &str, v: Value) {
        if let Err(e) = self.ui.set_property(name, v) {
            tracing::warn!("radial view: {name}: {e}");
        }
    }

    /// The menu's slices, name and look (nothing selected, nothing fired).
    pub fn set_menu(&self, m: &Menu) {
        let labels: Vec<Value> = m
            .labels
            .iter()
            .map(|l| Value::String(SharedString::from(l.as_str())))
            .collect();
        self.set(
            "labels",
            Value::Model(ModelRc::from(Rc::new(VecModel::from(labels)))),
        );
        self.set(
            "menu-title",
            Value::String(SharedString::from(m.name.as_str())),
        );
        self.set("center-cancel", Value::Bool(m.center_cancel));
        self.set("alpha", Value::Number(f64::from(m.opacity)));
        self.set("selected", Value::Number(-1.0));
        self.set("fired", Value::Bool(false));
    }

    pub fn set_selected(&self, i: Option<usize>) {
        self.set("selected", Value::Number(i.map_or(-1.0, |i| i as f64)));
    }

    pub fn set_appear(&self, a: f32) {
        self.set("appear", Value::Number(f64::from(a)));
    }

    pub fn set_fired(&self, f: bool) {
        self.set("fired", Value::Bool(f));
    }
}

/// The view drawn without Wayland, for the render tests: the same window, renderer and pixel type as the real
/// surface, into memory.
#[doc(hidden)]
pub struct Headless {
    window: Rc<MinimalSoftwareWindow>,
    view: View,
    canvas: Vec<Bgra>,
    side: u32,
}

#[doc(hidden)]
impl Headless {
    /// A square view of `side` pixels. Once per thread.
    pub fn new(side: u32) -> Result<Headless, String> {
        let window = surface::install_platform().map_err(|e| e.to_string())?;
        let view = View::new()?;
        window.set_size(slint::PhysicalSize::new(side, side));
        Ok(Headless {
            window,
            view,
            canvas: vec![Bgra::default(); (side * side) as usize],
            side,
        })
    }

    /// Show a menu: `labels`, the centre `title`, which slice is selected, and whether it flashes.
    pub fn set(&self, labels: &[&str], title: &str, selected: Option<usize>, fired: bool) {
        self.view.set_menu(&Menu {
            name: title.into(),
            labels: labels.iter().map(|s| s.to_string()).collect(),
            center_cancel: true,
            size: 0.4,
            opacity: 1.0,
        });
        self.view.set_selected(selected);
        self.view.set_fired(fired);
    }

    /// The fade-in progress, 0 to 1.
    pub fn set_appear(&self, a: f32) {
        self.view.set_appear(a);
    }

    /// Paint what changed into the canvas, which lives on as in the real surface, and return all of it as
    /// `[r, g, b, a]` (premultiplied), row by row.
    pub fn render(&mut self) -> Vec<[u8; 4]> {
        let (canvas, side) = (&mut self.canvas, self.side as usize);
        self.window.draw_if_needed(|r| {
            r.render(canvas, side);
        });
        self.canvas.iter().map(|p| [p.r, p.g, p.b, p.a]).collect()
    }
}
