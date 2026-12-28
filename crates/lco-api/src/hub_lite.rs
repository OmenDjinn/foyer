//! A minimal stand-in for the app's Hub, used by the widget, geometry and theme-fix tests and by
//! the `api_gallery` example. It is NOT the real Hub: `hub.rs` is the real one and has its own unit tests
//! and scripted end-to-end runs. This one owns just enough Rust state of the API (route and layer
//! stacks, text entry, forms, actions, games) to drive the widgets of the test theme, and pushes
//! the state back through the fillers. The widget tests built on it prove the widgets and the
//! contract plumbing only, not the behaviour of the application.

use super::actions::{ActionRegistry, Ctx, Scope};
use super::events::ApiEvent;
use super::fill::ApiState;
use super::forms::{FormState, Rule, Val};
use super::host::{ApiHost, Sink};
use super::mock::{self, Case};
use super::nav::{Back, NavState};
use super::textentry::{Outcome, TextEntry};
use std::rc::Rc;

/// The test double of the app.
pub struct HubLite {
    /// the host that owns pushed values
    pub host: ApiHost,
    /// route and layer stacks
    pub nav: NavState,
    /// keyboard model
    pub te: TextEntry,
    /// everything a theme reads
    pub state: ApiState,
    /// the settings form being edited
    pub form: FormState,
    /// core + extension actions
    pub reg: ActionRegistry,
    /// the case the mock data came from
    pub case: Case,
    /// what the app was asked to do that has no model here ("launch g1-...", "toggle-hidden ...")
    pub requests: Vec<String>,
    /// every event seen, oldest first
    pub seen: Vec<ApiEvent>,
}

impl HubLite {
    /// A hub with mock data of `case` and `n` games.
    pub fn new(case: Case, n: usize) -> HubLite {
        let (state, nav, te) = mock::state(case, n);
        let mut form = FormState::new("settings", "Settings", &["General", "Display"]);
        form.toggle(0, "show-hidden", "Show hidden games", false)
            .choice(
                0,
                "sort",
                "Sort",
                &[("name", "Name"), ("played", "Last played")],
                0,
            )
            .text(
                0,
                "opts",
                "Launch options",
                "text",
                "",
                "e.g. %command%",
                Rule::None,
            )
            .secret(0, "api-key", "API key", false)
            .number(1, "scale", "UI scale", false, 1.0, 0.5, 2.0, 0.25, "x");
        let mut host = ApiHost::new();
        host.set_nav_memory(nav.memory_handle());
        let mut h = HubLite {
            host,
            nav,
            te,
            state,
            form,
            reg: ActionRegistry::with_core(),
            case,
            requests: vec![],
            seen: vec![],
        };
        h.refresh();
        h
    }

    /// Bind a theme instance (a first load or a swap) and push everything.
    pub fn attach(&mut self, sink: Rc<dyn Sink>) {
        self.host.attach(sink);
        self.refresh();
    }

    fn selected_ctx(&self) -> Ctx {
        let sel = &self.state.library.selected.game;
        Ctx {
            has_game: self.state.library.has_selected,
            installed: sel.installed,
            running: sel.running,
            can_stop: true,
            favourite: sel.favourite,
            hidden: sel.hidden,
            categories: Some(0),
            any_running: !self.state.session.running.is_empty(),
            playing_name: self.state.session.primary.name.clone(),
            starting: String::new(),
            hidden_count: self.state.library.hidden_count.max(0) as usize,
            lutris: self.state.library.has_selected,
            stale: false,
            category_view: self.state.library.view_kind == "category",
            organizing: false,
        }
    }

    /// Rebuild what depends on state and push all of it.
    pub fn refresh(&mut self) {
        let ctx = self.selected_ctx();
        self.state.actions.game = self.reg.resolve(Scope::Game, &ctx);
        self.state.actions.menu = self.reg.resolve(Scope::Game, &ctx);
        self.state.actions.main = self.reg.resolve(Scope::Main, &ctx);
        self.state.actions.menu_title = self.state.library.selected.game.name.clone();
        self.state.form = self.form.to_form();
        self.state
            .nav_roots
            .iter_mut()
            .for_each(|r| r.active = r.route == self.nav.route());
        self.state.push(&mut self.host, &self.nav, &self.te);
    }

    fn select_index(&mut self, i: usize) {
        if let Some(g) = self.state.library.games.get(i).cloned() {
            self.state.library.selected_index = i as i32;
            self.state.library.selected = mock::detail(self.case, &g);
            self.state.library.has_selected = true;
        }
    }

    fn select_key(&mut self, key: &str) {
        let found = self.state.library.games.iter().position(|g| g.key == key);
        if let Some(i) = found {
            self.select_index(i);
        } else if let Some(g) = self
            .state
            .library
            .recent
            .iter()
            .chain(&self.state.search.results)
            .find(|g| g.key == key)
            .cloned()
        {
            self.state.library.selected = mock::detail(self.case, &g);
            self.state.library.has_selected = true;
        }
    }

    /// Drain the theme's callbacks, react, and push the new state. Returns the events handled.
    pub fn pump(&mut self) -> Vec<ApiEvent> {
        let mut all = Vec::new();
        loop {
            let evs = self.host.drain_events();
            if evs.is_empty() {
                break;
            }
            for e in evs {
                self.react(&e);
                self.seen.push(e.clone());
                all.push(e);
            }
            self.refresh();
        }
        all
    }

    fn open_text(&mut self, row: &str) {
        if let Some(spec) = self.form.text_target(row) {
            self.te.open(spec);
            let _ = self.nav.open_layer("osk", row);
        }
    }

    fn react(&mut self, e: &ApiEvent) {
        use ApiEvent as E;
        match e {
            E::NavGo { route, params } => {
                if route == "game" {
                    self.select_key(params);
                }
                let _ = self.nav.go(route, params);
            }
            E::NavBack {} => {
                if let Back::AtRoot = self.nav.back() {
                    self.requests.push("main-menu".into());
                }
            }
            E::NavOpenLayer { layer, params } => {
                let _ = self.nav.open_layer(layer, params);
            }
            E::NavCloseLayer {} => {
                self.nav.close_layer();
            }
            E::NavRemember { screen, index } => self.nav.remember(screen, *index),
            E::LibrarySelect { index } => self.select_index((*index).max(0) as usize),
            E::LibrarySelectKey { key } => self.select_key(key),
            E::LibraryCycleSort {} => self.requests.push("cycle-sort".into()),
            E::LibraryToggleFavourite { key } => {
                self.requests.push(format!("toggle-favourite {key}"))
            }
            E::SessionLaunch { key, .. } => self.requests.push(format!("launch {key}")),
            E::SearchBegin { text } => {
                self.te.open(super::textentry::OpenSpec {
                    owner: "search".into(),
                    title: "Search".into(),
                    value: text.clone(),
                    ..Default::default()
                });
                let _ = self.nav.go("search", "");
                let _ = self.nav.open_layer("osk", "search");
            }
            E::SearchCancel {} => {
                self.nav.back();
            }
            E::ActionsInvoke { id, key } => match id.as_str() {
                "game.play" => self.requests.push(format!("launch {key}")),
                "game.favourite" => self.requests.push(format!("toggle-favourite {key}")),
                "game.categories" => {
                    self.state.modal.picker_open = true;
                    let _ = self.nav.open_layer("picker", "");
                }
                "nav.settings" => {
                    self.nav.close_all_layers();
                    let _ = self.nav.go("settings", "");
                }
                "nav.library" => {
                    self.nav.close_all_layers();
                    let _ = self.nav.go_root("library", "");
                }
                "nav.home" => {
                    self.nav.close_all_layers();
                    let _ = self.nav.go_root("home", "");
                }
                "nav.power" => {
                    let _ = self.nav.open_layer("power", "");
                }
                "power.shutdown" => {
                    self.state.modal.dialog_open = true;
                    let _ = self.nav.open_layer("dialog", "shutdown");
                }
                other => {
                    self.requests.push(format!("action {other} {key}"));
                    self.nav.close_layer();
                }
            },
            E::DialogRespond { index } => {
                self.state.modal.dialog_open = false;
                self.nav.close_named("dialog");
                self.requests.push(format!("dialog {index}"));
            }
            E::PickerCancel {} | E::PickerDone {} => {
                self.state.modal.picker_open = false;
                self.nav.close_named("picker");
            }
            E::PickerToggle { index } => {
                if let Some(c) = self.state.modal.picker_items.get_mut(*index as usize) {
                    c.checked = !c.checked;
                }
            }
            E::FormsActivate { row } => self.open_text(row),
            E::FormsSetFlag { row, on } => {
                self.form.set_flag(row, *on);
            }
            E::FormsStep { row, dir } => {
                self.form.step(row, *dir);
            }
            E::FormsSetPage { page } => self.form.set_page(*page),
            E::FormsSave {} => {
                self.form.save();
            }
            E::FormsRevert {} => {
                self.form.revert();
            }
            E::TextEntryPress { action } => {
                let o = self.te.press(action);
                self.after_text(o);
            }
            E::TextEntryType { text } => {
                let o = self.te.type_text(text);
                self.after_text(o);
            }
            E::TextEntryCommit {} => {
                let o = self.te.commit();
                self.after_text(o);
            }
            E::TextEntryCancel {} => {
                let o = self.te.cancel();
                self.after_text(o);
            }
            E::TextEntryClear {} => {
                self.te.clear();
            }
            E::TextEntryMoveCursor { delta } => self.te.move_cursor(*delta),
            _ => {}
        }
    }

    fn after_text(&mut self, o: Outcome) {
        match o {
            Outcome::Committed { owner, value } => {
                if let Some(row) = owner.strip_prefix("form:") {
                    if let Some(c) = self.form.commit_text(row, &value) {
                        self.requests.push(format!(
                            "form {row} = {}",
                            match c.value {
                                Val::Text(t) if row == "api-key" =>
                                    format!("<secret {} chars>", t.chars().count()),
                                Val::Text(t) => t,
                                v => format!("{v:?}"),
                            }
                        ));
                    }
                } else if owner == "search" {
                    self.state.search.query = value;
                }
                self.nav.close_named("osk");
            }
            Outcome::Cancelled { .. } => {
                self.nav.close_named("osk");
            }
            Outcome::Edited => {
                if self.te.owner() == "search" {
                    self.state.search.query = self.te.value();
                }
            }
            Outcome::None => {}
        }
    }
}
