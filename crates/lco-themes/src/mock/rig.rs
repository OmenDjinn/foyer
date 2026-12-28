//! The test rig: a theme driven through the mock on the testing backend.

use super::*;

/// A theme driven through the mock on the testing backend the way the app drives it (spec 7.3,
/// 10.4: `probe_input_contract` and `probe_params_pages`): real `KeyPressed`/`KeyReleased` and
/// pointer events go into the instance's window through [`MockApp::inject`], every callback the
/// theme makes lands in the mock log, and `Nav.zone`, the mock's state and the accessible labels
/// of 7.3 ("Tab: ", "Menu: ", "Row: ", "Toast: ") are read back. The mock plays the 1.2 app:
/// `Lco.features` has `organizing`, so a theme uses the id callbacks of 7.1.
pub struct MockRig {
    pub theme: String,
    /// hidden, so freed, when the rig goes
    pub inst: crate::headless::Shown<ComponentInstance>,
    pub app: Rc<MockApp>,
    pub schema: Rc<ApiSchema>,
}

/// One element found by its accessible label: top-left corner and size, in window pixels.
pub type Found = (LogicalPosition, slint::LogicalSize);

impl MockRig {
    /// Compile `<themes>/<theme>` (its library `<themes>/lco`), wire the mock of `case` and show it
    /// at 1280 x 720 on the testing backend (installed on this thread if it is not yet).
    pub fn open(themes: &std::path::Path, theme: &str, case: MockCase) -> Result<MockRig, String> {
        let roots = crate::ThemeRoots::new(vec![themes.to_path_buf()]);
        Self::open_in(&roots, &themes.join(theme), case)
    }

    /// Compile the theme in the folder `dir` against `roots` (its parent and the library resolved
    /// from the built-in folders, as for a theme in the user folder; phase 6a `look_input_contract`
    /// loads each look from a copy there), then as [`MockRig::open`].
    pub fn open_in(
        roots: &crate::ThemeRoots,
        dir: &std::path::Path,
        case: MockCase,
    ) -> Result<MockRig, String> {
        crate::headless::try_init()?;
        let theme = dir
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let theme = theme.as_str();
        let a = crate::analyze(roots, dir, &crate::CheckOptions::default());
        let aspects = a
            .manifest
            .as_ref()
            .map(|m| m.design.aspects.clone())
            .unwrap_or_default();
        let def = a.def.ok_or_else(|| {
            format!(
                "{theme} does not compile: {:?}",
                a.report.errors().map(|d| d.to_string()).collect::<Vec<_>>()
            )
        })?;
        let schema = Rc::new(ApiSchema::load(&roots.api_slint())?);
        let inst = def.create().map_err(|e| format!("{theme}: {e}"))?;
        let app = MockApp::new(schema.clone(), case);
        app.set_screen(1280, 720);
        app.set_aspects(aspects);
        app.wire(&inst);
        inst.window().set_size(slint::PhysicalSize::new(1280, 720));
        let inst = crate::headless::Shown::new(inst).map_err(|e| format!("{theme}: {e}"))?;
        let r = MockRig {
            theme: theme.to_string(),
            inst,
            app,
            schema,
        };
        let mut features: Vec<&str> = vocab::DEFAULT_FEATURES.to_vec();
        features.push("organizing");
        r.set("Lco", "features", features.into_value());
        Self::settle();
        r.focus();
        r.app.take_log();
        Ok(r)
    }

    /// Run timers and animations for 600 ms of mock time (scrolls of 120 to 220 ms settle).
    pub fn settle() {
        for _ in 0..10 {
            crate::headless::advance(60);
        }
    }

    /// The host's idle flag (`Motion.idle`, API 1.4) on or off, then settle.
    pub fn idle(&self, on: bool) {
        self.app.set_idle(on);
        Self::settle();
    }

    /// `lco-focus()`, as the app calls it on a new page or layer.
    pub fn focus(&self) {
        let _ = self.inst.invoke("lco-focus", &[]);
        Self::settle();
    }

    /// Show a page the way `lco-theme dev` does (route, params, layer, layer params), give it the
    /// focus and clear the log.
    pub fn page(&self, route: &str, params: &str, layer: &str, layer_params: &str) {
        self.app.set_page(route, params, layer, layer_params);
        Self::settle();
        self.focus();
        self.app.take_log();
    }

    /// Set one global property (a test's own data) and let it settle.
    pub fn set(&self, g: &str, p: &str, v: Value) {
        if let Err(e) = self.inst.set_global_property(g, p, v) {
            panic!("{}: {g}.{p}: {e:?}", self.theme);
        }
        Self::settle();
    }

    /// A flat view (the mock groups the library by runner in every case).
    pub fn flat(&self) {
        self.set("Library", "group-by", s("none"));
        self.set("Library", "groups", ApiSchema::model(vec![]));
    }

    /// Send keys and pointer steps written as a golden state's script (`Down Return`, `RB*3`,
    /// `text:ab`, `rclick:10,20`), each followed by 600 ms of mock time. Nothing calls
    /// `lco-focus()` after a step (the app also calls it when the route or layer changed), so a
    /// theme must give the focus back by itself when a layer closes: stricter than the app.
    pub fn press(&self, script: &str) {
        let steps = parse_script(script).unwrap_or_else(|e| panic!("{e}"));
        for st in &steps {
            self.app.inject(self.inst.window(), st);
            Self::settle();
        }
    }

    /// A pointer step at a point (`move`, `press`, `release`, `click`, `rclick`).
    pub fn pointer(&self, what: &str, at: LogicalPosition) {
        self.app.inject(
            self.inst.window(),
            &ScriptStep::Pointer {
                what: what.to_string(),
                x: at.x.max(0.0),
                y: at.y.max(0.0),
            },
        );
        Self::settle();
    }

    /// What the theme wrote into `Nav.zone`.
    pub fn zone(&self) -> String {
        match self.inst.get_global_property("Nav", "zone") {
            Ok(Value::String(z)) => z.to_string(),
            v => panic!("{}: Nav.zone {v:?}", self.theme),
        }
    }

    /// The theme's callbacks since the last call (`Global.callback(args)`; the injected steps'
    /// own `key ...` and `pointer ...` lines are left out).
    pub fn calls(&self) -> Vec<String> {
        self.app
            .take_log()
            .into_iter()
            .filter(|l| {
                !l.starts_with("key ") && !l.starts_with("pointer ") && !l.starts_with("text ")
            })
            .collect()
    }

    /// The visible elements labelled `label` (accessible label), in window coordinates.
    pub fn labelled(&self, label: &str) -> Vec<Found> {
        i_slint_backend_testing::ElementHandle::find_by_accessible_label(&*self.inst, label)
            .filter(|e| e.computed_opacity() > 0.0 && e.size().width > 0.0)
            .map(|e| (e.absolute_position(), e.size()))
            .collect()
    }

    /// The pointer areas of the game tiles in reading order: every `TouchArea` larger than
    /// 60 x 80 (a tile; no theme draws a label on one). The first is the tile of game 0.
    pub fn tiles(&self) -> Vec<Found> {
        let mut v: Vec<Found> = i_slint_backend_testing::ElementHandle::find_by_element_type_name(
            &*self.inst,
            "TouchArea",
        )
        .filter(|e| e.size().width > 60.0 && e.size().height > 80.0 && e.computed_opacity() > 0.0)
        .map(|e| (e.absolute_position(), e.size()))
        .collect();
        v.sort_by(|a, b| {
            (a.0.y.round(), a.0.x)
                .partial_cmp(&(b.0.y.round(), b.0.x))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        v.dedup_by(|a, b| (a.0.x - b.0.x).abs() < 1.0 && (a.0.y - b.0.y).abs() < 1.0);
        v
    }

    /// The centre of an element.
    pub fn centre(f: &Found) -> LogicalPosition {
        LogicalPosition::new(f.0.x + f.1.width / 2.0, f.0.y + f.1.height / 2.0)
    }

    /// The key of the game at `i` of the view the mock shows (the library, or the hidden games).
    pub fn key_at(&self, i: usize) -> String {
        let route = self.app.state().route.clone();
        let g = if route == "hidden" {
            self.app.hidden_games.row_data(i)
        } else {
            self.app.game_at(i)
        };
        g.and_then(|v| MockApp::key_of(&v))
            .unwrap_or_else(|| panic!("{}: no game {i} on {route}", self.theme))
    }
}
