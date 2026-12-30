//! What the mock does when the theme calls back, and the scripted keys and pointer events it plays
//! into a window.

use super::*;

/// One step of a golden state's `script` (spec 10.3): a key or a pointer event, dispatched to the
/// window exactly as the app's own input reaches a theme.
#[derive(Debug, Clone, PartialEq)]
pub enum ScriptStep {
    /// press and release; `name` is how the script wrote it (the mock log uses it)
    Key { name: String, text: String },
    /// typed text, one key press and release per character
    Text(String),
    /// `move`, `press`, `release`, `click` (press and release) or `rclick` (right button), at
    /// window pixels
    Pointer { what: String, x: f32, y: f32 },
}

/// The key names a script may use: Slint keys and the pad names the app's router maps to them
/// (`crates/lco-ui/src/router.rs`: A Return, B Escape, X F2, Y F3, LB PageUp, RB PageDown,
/// Start Menu, Select F4, LT Home, RT End; the main menu (Guide) is F1 as in the snapshot driver).
fn script_key(name: &str) -> Option<String> {
    use slint::platform::Key;
    let k = match name {
        "Up" => Key::UpArrow,
        "Down" => Key::DownArrow,
        "Left" => Key::LeftArrow,
        "Right" => Key::RightArrow,
        "Return" | "A" => Key::Return,
        "Escape" | "B" => Key::Escape,
        "X" | "F2" => Key::F2,
        "Y" | "F3" => Key::F3,
        "LB" | "PageUp" => Key::PageUp,
        "RB" | "PageDown" => Key::PageDown,
        "Start" | "Menu" => Key::Menu,
        "Select" | "F4" => Key::F4,
        "LT" | "Home" => Key::Home,
        "RT" | "End" => Key::End,
        "Guide" | "F1" => Key::F1,
        "Tab" => Key::Tab,
        "Backtab" => Key::Backtab,
        "Space" => Key::Space,
        "Backspace" => Key::Backspace,
        "Delete" => Key::Delete,
        "F10" => Key::F10,
        _ => return None,
    };
    Some(slint::SharedString::from(k).to_string())
}

/// Parse a script: steps separated by spaces. `Down`, `Down*39` (repeat 1 to 500 times),
/// `text:abc`, `move:X,Y`, `press:X,Y`, `release:X,Y`, `click:X,Y`, `rclick:X,Y`.
pub fn parse_script(s: &str) -> Result<Vec<ScriptStep>, String> {
    let mut out = vec![];
    for tok in s.split_whitespace() {
        if let Some(t) = tok.strip_prefix("text:") {
            if t.is_empty() {
                return Err("script: text: needs some text".into());
            }
            out.push(ScriptStep::Text(t.to_string()));
            continue;
        }
        if let Some((what, at)) = tok.split_once(':') {
            if !matches!(what, "move" | "press" | "release" | "click" | "rclick") {
                return Err(format!("script: unknown step '{tok}'"));
            }
            let (x, y) = at
                .split_once(',')
                .and_then(|(x, y)| Some((x.parse::<f32>().ok()?, y.parse::<f32>().ok()?)))
                .filter(|(x, y)| x.is_finite() && y.is_finite() && *x >= 0.0 && *y >= 0.0)
                .ok_or(format!("script: '{tok}' needs X,Y in window pixels"))?;
            out.push(ScriptStep::Pointer {
                what: what.to_string(),
                x,
                y,
            });
            continue;
        }
        let (name, times) = match tok.split_once('*') {
            Some((n, t)) => (
                n,
                t.parse::<usize>()
                    .ok()
                    .filter(|t| (1..=500).contains(t))
                    .ok_or(format!("script: '{tok}': repeat 1 to 500 times"))?,
            ),
            None => (tok, 1),
        };
        let text = script_key(name).ok_or(format!("script: unknown key '{name}'"))?;
        for _ in 0..times {
            out.push(ScriptStep::Key {
                name: name.to_string(),
                text: text.clone(),
            });
        }
    }
    Ok(out)
}

impl MockApp {
    /// Send one script step to `w` (the window the theme lives in: the instance's own window in
    /// the tests, the host window under `lco-theme dev`), as the app's input would, and note it
    /// in the log first. No borrow is held while the theme reacts.
    pub fn inject(&self, w: &slint::Window, step: &ScriptStep) {
        match step {
            ScriptStep::Key { name, text } => {
                self.log(format!("key {name}"));
                w.dispatch_event(WindowEvent::KeyPressed {
                    text: text.as_str().into(),
                });
                w.dispatch_event(WindowEvent::KeyReleased {
                    text: text.as_str().into(),
                });
            }
            ScriptStep::Text(t) => {
                self.log(format!("text {t}"));
                for c in t.chars() {
                    let text: slint::SharedString = c.to_string().into();
                    w.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
                    w.dispatch_event(WindowEvent::KeyReleased { text });
                }
            }
            ScriptStep::Pointer { what, x, y } => {
                self.log(format!("pointer {what} {x},{y}"));
                let position = LogicalPosition::new(*x, *y);
                let button = if what == "rclick" {
                    PointerEventButton::Right
                } else {
                    PointerEventButton::Left
                };
                w.dispatch_event(WindowEvent::PointerMoved { position });
                if matches!(what.as_str(), "press" | "click" | "rclick") {
                    w.dispatch_event(WindowEvent::PointerPressed { position, button });
                }
                if matches!(what.as_str(), "release" | "click" | "rclick") {
                    w.dispatch_event(WindowEvent::PointerReleased { position, button });
                }
            }
        }
    }

    /// Wire a fresh instance: properties, state, and a callback for every callback of every global.
    pub fn wire(self: &Rc<Self>, inst: &ComponentInstance) {
        self.wires.set(self.wires.get() + 1);
        self.pushed.borrow_mut().clear();
        self.populate(inst);
        self.dynamic(inst);
        *self.current.borrow_mut() = Some(inst.as_weak());
        let def = inst.definition();
        for g in def.globals().collect::<Vec<_>>() {
            let Some(cbs) = def.global_callbacks(&g) else {
                continue;
            };
            for cb in cbs.collect::<Vec<_>>() {
                let me = self.clone();
                let (gname, cname) = (g.clone(), cb.clone());
                let _ = inst.set_global_callback(&g, &cb, move |args: &[Value]| {
                    me.on_callback(&gname, &cname, args)
                });
            }
        }
    }

    fn on_callback(&self, g: &str, cb: &str, args: &[Value]) -> Value {
        let arg_s = |i: usize| -> String {
            match args.get(i) {
                Some(Value::String(x)) => x.to_string(),
                Some(Value::Number(x)) => format!("{x}"),
                Some(Value::Bool(x)) => format!("{x}"),
                _ => String::new(),
            }
        };
        // pure callbacks first: they run during rendering and must not log
        match (g, cb) {
            ("Lco", "icon") if self.flags.get().no_glyph && arg_s(0).starts_with("runner-") => {
                return Value::Image(Image::default());
            }
            ("Lco", "asset" | "icon") => {
                let name = arg_s(0);
                let img = self.art(&name);
                // no art folders (conformance, `check`): a slot gets a sized placeholder, so a
                // layout that depends on the image size is measured with one (r22-CC-8). With
                // folders (`lco-theme dev`) a slot nobody has stays empty, as in the app.
                if img.size().width == 0
                    && self.art_dirs.borrow().is_empty()
                    && Self::safe_art(&name)
                {
                    return Value::Image(px(name.len() as u32, 64, 64));
                }
                return Value::Image(img);
            }
            ("Lco", "tr") => return s(&arg_s(0)),
            // 1.9: what a full app answers (the mock lists every feature, `organizing` too in the rig)
            ("Lco", "has") => {
                let f = arg_s(0);
                return b(vocab::DEFAULT_FEATURES.contains(&f.as_str()) || f == "organizing");
            }
            // 1.9: the mock's art is the theme's own (a slot nobody has: "")
            ("Lco", "asset-source") => {
                let name = arg_s(0);
                let own = self.art_dirs.borrow().is_empty() || self.art(&name).size().width > 0;
                return s(if own && Self::safe_art(&name) {
                    "theme"
                } else {
                    ""
                });
            }
            ("Lco", "font") => return s(""),
            // 1.9: no [params] to read in the mock: the neutral answer of each kind
            ("Params", "color-of") => {
                return Value::Brush(slint::Brush::SolidColor(Color::from_argb_u8(0, 0, 0, 0)));
            }
            ("Params", "num-of") => return n(0.0),
            ("Params", "flag-of") => return b(false),
            ("Params", "text-of") => return s(""),
            // 1.10: no pages with their own live list in the mock: nothing is on a deck; two choices for a select
            ("Decks", "find") => return n(0.0),
            ("Params", "options-of") => {
                return ApiSchema::model(vec![
                    self.choice("a", "First", true),
                    self.choice("b", "Second", false),
                ]);
            }
            // one fixed place for every logo; `own` when a file name is given
            ("LogoPlaces", "place-of") => {
                let own = !arg_s(0).is_empty();
                return self
                    .sc("LogoPlace")
                    .set("x", 0.25)
                    .set("y", 0.7)
                    .set("size", 1.0)
                    .set("set", true)
                    .set("own", own)
                    .set("pin", 0)
                    .set("ax", 0.5)
                    .set("ay", 0.5)
                    .build();
            }
            // a neutral grey for every token, as the app answers it
            ("Lco", "token-color") => {
                return Value::Brush(slint::Brush::SolidColor(Color::from_rgb_u8(128, 128, 128)));
            }
            // a figure: an outline-sized placeholder, see-through nowhere (the app draws the real one)
            ("Avatar", "frame-of") => {
                let h = match args.get(3) {
                    Some(Value::Number(h)) => h.clamp(0.0, 2160.0) as u32,
                    _ => 0,
                };
                if h == 0 {
                    return Value::Image(Image::default());
                }
                let w = if arg_s(2) == "head" {
                    h
                } else {
                    ((h as f32) * 0.44).max(1.0) as u32
                };
                return Value::Image(px(arg_s(1).len() as u32 + 40, w, h));
            }
            ("ThemeStore", "get") => return s(""),
            ("Nav", "recall") => return n(0.0),
            // 1.21: the logo editor's frame and size change come every frame of a drag: not logged; a size always changes
            ("LogoEditor", "frame") => return Value::Void,
            ("LogoEditor", "grow") => return b(true),
            ("Library", "find-index") => {
                return n(self.view_find(&arg_s(0)).map(|i| i as f64).unwrap_or(-1.0));
            }
            _ => {}
        }
        self.log(format!(
            "{g}.{cb}({})",
            (0..args.len()).map(arg_s).collect::<Vec<_>>().join(", ")
        ));
        // 1.21: the mock has no drill-down of its own, as the Hub has none: A and B leave the cursor where it is
        if g == "Forms" && matches!(cb, "press" | "back") {
            return n(-1.0);
        }
        let mut changed = true;
        // the app's `Hub::go`: a new page on the stack, every layer closed
        let go = |route: &str, params: &str| {
            let mut st = self.state.borrow_mut();
            st.route = route.to_string();
            st.route_params = params.to_string();
            let e = (st.route.clone(), st.route_params.clone());
            st.stack.push(e);
            st.layer = "none".into();
            st.layer_params.clear();
            st.menu_target = None;
        };
        // the Status submenu over the open game menu (6.1; `Actions.open-sub`)
        let open_sub = |id: &str| {
            let mut st = self.state.borrow_mut();
            if id == "game.status" && st.layer == "context-menu" {
                st.layer = "submenu".into();
                st.layer_params = id.to_string();
                true
            } else {
                false
            }
        };
        let close_top = || {
            let mut st = self.state.borrow_mut();
            if st.layer == "submenu" {
                // B closes the submenu, then the menu (6.1)
                st.layer = "context-menu".into();
                st.layer_params = st.menu_target.clone().unwrap_or_default();
            } else {
                st.layer = "none".into();
                st.layer_params.clear();
            }
        };
        match (g, cb) {
            ("Nav", "go") => go(&arg_s(0), &arg_s(1)),
            ("Nav", "back") if self.state.borrow().layer == "submenu" => close_top(),
            ("Nav", "back") => {
                let mut st = self.state.borrow_mut();
                if st.layer != "none" {
                    st.layer = "none".into();
                    st.layer_params.clear();
                } else if st.stack.len() > 1 {
                    st.stack.pop();
                    let (r, p) = st.stack.last().cloned().unwrap();
                    st.route = r;
                    st.route_params = p;
                }
            }
            // a menu with no rows never opens (spec 6.1): the Undo menu ("") without a pending
            // undo, and the menu of a built-in tab (All, Favourites, Recent), as the app does
            ("Nav", "open-layer")
                if arg_s(0) == "context-menu" && self.menu_rows_for(&arg_s(1)) == Some(0) =>
            {
                changed = false;
            }
            ("Nav", "open-layer") => {
                let mut st = self.state.borrow_mut();
                st.layer = arg_s(0);
                st.layer_params = arg_s(1);
                st.menu_target = (st.layer == "context-menu").then(|| arg_s(1));
            }
            ("Nav", "close-layer") | ("Actions", "close") => close_top(),
            ("Actions", "open-sub") => changed = open_sub(&arg_s(0)),
            ("Dialog", "tick") => {
                self.state.borrow_mut().dialog_ticked = Some(arg_s(0) == "true");
            }
            ("Dialog", "respond")
            | ("Dialog", "cancel")
            | ("Picker", "cancel")
            | ("TextEntry", "cancel") => {
                let mut st = self.state.borrow_mut();
                st.layer = "none".into();
                st.layer_params.clear();
            }
            ("Library", "select") => {
                self.state.borrow_mut().selected =
                    arg_s(0).parse::<f64>().unwrap_or(0.0).max(0.0) as usize
            }
            ("Library", "select-key") | ("Library", "select-in") => {
                let key = arg_s(if cb == "select-in" { 1 } else { 0 });
                if let Some(i) = self.view_find(&key) {
                    self.state.borrow_mut().selected = i;
                }
            }
            ("Library", "select-tab") => {
                let i = arg_s(0).parse::<f64>().unwrap_or(0.0).max(0.0) as usize;
                if i < self.tab_ids.len() {
                    self.set_active_tab(i);
                }
            }
            ("Library", "select-tab-id") => {
                let id = arg_s(0);
                if let Some(i) = self.tab_ids.iter().position(|t| *t == id) {
                    self.set_active_tab(i);
                }
            }
            ("Forms", "set-page") => {
                let last = self.form_page_ids(self.form_game()).len() - 1;
                self.state.borrow_mut().form_page = arg_s(0)
                    .parse::<f64>()
                    .unwrap_or(0.0)
                    .clamp(0.0, last as f64)
                    as usize
            }
            ("Forms", "set-page-id") => {
                let id = arg_s(0);
                let ids = self.form_page_ids(self.form_game());
                // 1.21: ">" and "<" go one page on or back, clamped, no wrap
                let at = self.state.borrow().form_page as i32;
                let to = match id.as_str() {
                    ">" => at + 1,
                    "<" => at - 1,
                    _ => ids.iter().position(|p| *p == id).map_or(-1, |i| i as i32),
                };
                if to >= 0 && (to as usize) < ids.len() {
                    self.state.borrow_mut().form_page = to as usize;
                }
            }
            // the main menu's places (6.6: "Hidden games (n)" and "Categories" go to their page
            // and close the menu, like Library and Home); Power opens its menu
            ("Actions", "invoke") if arg_s(0).starts_with("nav.") => match arg_s(0).as_str() {
                "nav.home" => go("home", ""),
                "nav.library" => go("library", ""),
                "nav.categories" => go("categories", ""),
                "nav.hidden" => go("hidden", ""),
                "nav.settings" => go("settings", ""),
                "nav.power" => {
                    let mut st = self.state.borrow_mut();
                    st.layer = "power".into();
                    st.layer_params.clear();
                }
                _ => changed = false,
            },
            ("Actions", "invoke") if arg_s(0) == "game.properties" => go("properties", &arg_s(1)),
            // a widget that invokes the Status row instead of calling open-sub gets the same
            ("Actions", "invoke") if arg_s(0) == "game.status" => changed = open_sub("game.status"),
            // 6.6: A on Hide or Unhide closes the whole menu at once, as Play and Stop do (the
            // app's `close_layers`); the write runs later. A status of the submenu writes at
            // once too (6.9) and closes both menus.
            ("Actions", "invoke")
                if matches!(
                    arg_s(0).as_str(),
                    "game.hide" | "game.unhide" | "game.play" | "game.stop"
                ) || arg_s(0).starts_with("status.") =>
            {
                let mut st = self.state.borrow_mut();
                st.layer = "none".into();
                st.layer_params.clear();
                st.menu_target = None;
            }
            ("Actions", "invoke") if arg_s(0) == "game.favourite" || cb == "toggle-favourite" => {
                self.toggle_fav(&arg_s(1))
            }
            ("Library", "toggle-favourite") => self.toggle_fav(&arg_s(0)),
            _ => changed = false,
        }
        if changed {
            self.refresh();
        }
        Value::Void
    }

    /// Replace one row in place (late data): the model is shared by every instance.
    fn toggle_fav(&self, key: &str) {
        if let Some(i) = (0..self.len())
            .find(|i| self.game_at(*i).and_then(|v| Self::key_of(&v)).as_deref() == Some(key))
        {
            let row = self.game_row(i, &px(i as u32 % 6, 64, 36), true);
            self.games.set_row_data(i, row);
            let mut st = self.state.borrow_mut();
            st.toggled_favourites.push(key.to_string());
            st.toggled_favourites_len = st.toggled_favourites.len();
        }
    }
}
