//! Route stack and layer stack. Rust owns both (spec 5.1): a theme only asks (`Nav.go`,
//! `Nav.back`, `Nav.open-layer`, `Nav.close-layer`), and after a theme swap the state is simply
//! pushed again, so route, layer and remembered positions survive.
//!
//! Pure logic, no Slint.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// Pages of the vocabulary (spec section 4).
pub const ROUTES: &[&str] = &[
    "home",
    "library",
    "collection",
    "hidden",
    "game",
    "details",
    "search",
    "settings",
    "properties",
    "extensions",
    "theme-picker",
    "categories",
    "discovery",
    "stats",
    "achievements",
    "reader",
    "attract",
    "splash",
    "theme-builder",
    "credits",
    "panel",
    "pictures",
];

/// Layers of the vocabulary. `toast` is not a layer.
pub const LAYERS: &[&str] = &[
    "main-menu",
    "context-menu",
    "submenu",
    "add-to-category",
    "power",
    "dialog",
    "picker",
    "osk",
    "text-entry",
    "filter",
    "pause",
    "logo",
];

/// Routes this app version can fill. Everything else of [`ROUTES`] is refused with
/// `Unavailable` (spec section 4, "Filled in").
pub const REACHABLE_ROUTES: &[&str] = &[
    "home",
    "library",
    "collection",
    "hidden",
    "game",
    "details",
    "search",
    "settings",
    "properties",
    "extensions",
    "theme-picker",
    "splash",
    "panel",
    "categories",
];

/// Layers this app version can fill; the Hub does not open `pause` yet. `logo` is the logo editor (E3-2b.1).
pub const REACHABLE_LAYERS: &[&str] = &[
    "main-menu",
    "context-menu",
    "submenu",
    "add-to-category",
    "power",
    "dialog",
    "picker",
    "osk",
    "text-entry",
    "filter",
    "logo",
];

/// Layers that are menus: opening one closes the other menus (and a submenu).
const MENUS: &[&str] = &["main-menu", "context-menu", "power", "pause", "submenu"];

/// Deepest page stack.
pub const MAX_DEPTH: usize = 32;
/// Deepest layer stack. Exactly the most that can be open at once (a menu, its sub-menu and the
/// seven layers that are not menus, `logo` among them), so opening can never be refused for depth today.
pub const MAX_LAYERS: usize = 9;

/// How the last change happened, for transition animation (`Nav.action`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NavAction {
    /// Nothing changed yet.
    #[default]
    None,
    /// A page was pushed.
    Push,
    /// A page was popped.
    Pop,
    /// The top page was replaced.
    Replace,
    /// The stack was reset to a root.
    Root,
}

impl NavAction {
    /// The string a theme sees.
    pub fn as_str(self) -> &'static str {
        match self {
            NavAction::None => "none",
            NavAction::Push => "push",
            NavAction::Pop => "pop",
            NavAction::Replace => "replace",
            NavAction::Root => "root",
        }
    }
}

/// Why a request was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavError {
    /// Not in the vocabulary.
    UnknownRoute(String),
    /// Not in the vocabulary.
    UnknownLayer(String),
    /// In the vocabulary, but this app version cannot show it yet.
    Unavailable(String),
    /// The stack is full.
    TooDeep,
}

impl std::fmt::Display for NavError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NavError::UnknownRoute(r) => write!(f, "'{r}' is not a route of theme API 1"),
            NavError::UnknownLayer(l) => write!(f, "'{l}' is not a layer of theme API 1"),
            NavError::Unavailable(r) => write!(f, "'{r}' is not available in this version"),
            NavError::TooDeep => write!(f, "navigation is too deep"),
        }
    }
}

/// What `back()` did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Back {
    /// The top layer closed.
    LayerClosed(String),
    /// The page stack popped.
    Popped,
    /// Already at the root with no layer: nothing to do (the host may open the main menu).
    AtRoot,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    id: String,
    params: String,
    /// the page of the route (`Nav.page`, 1.21): a page the route's theme swaps inside; "" on the plain routes
    page: String,
}

/// The place the theme left, kept while its exit animation plays (`Nav.leaving*`, P7).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Leaving {
    /// `Nav.leaving`
    pub route: String,
    /// `Nav.leaving-params`
    pub params: String,
    /// `Nav.leaving-page`
    pub page: String,
}

/// What `Nav.*` properties hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavView {
    /// `Nav.route`
    pub route: String,
    /// `Nav.params`
    pub params: String,
    /// `Nav.previous-route`
    pub previous_route: String,
    /// `Nav.action`
    pub action: &'static str,
    /// `Nav.stack-depth`
    pub stack_depth: i32,
    /// `Nav.can-back`
    pub can_back: bool,
    /// `Nav.layer` (`none` when empty)
    pub layer: String,
    /// `Nav.layer-params`
    pub layer_params: String,
    /// `Nav.page`
    pub page: String,
    /// `Nav.focus-gen`: counts the changes of place, so a theme takes the keyboard focus again
    pub focus_gen: i32,
    /// the place left while its exit plays (empty when none)
    pub leaving: Leaving,
}

/// The navigation state.
#[derive(Debug, Clone)]
pub struct NavState {
    pages: Vec<Entry>,
    layers: Vec<Entry>,
    previous: String,
    action: NavAction,
    memory: Rc<RefCell<HashMap<String, i32>>>,
    /// `(screen, view)` to the game key and the index last remembered there
    key_memory: HashMap<(String, String), (String, i32)>,
    available: Option<HashSet<String>>,
    available_layers: Option<HashSet<String>>,
    focus_gen: i32,
    leaving: Option<Leaving>,
    /// counts the places left, so the host knows a new exit began
    leave_serial: u32,
    /// how long an exit plays, in ms (the host sets it from the theme's `leave_ms` and the motion scale)
    leave_ms: u32,
}

impl Default for NavState {
    fn default() -> NavState {
        NavState::new()
    }
}

impl NavState {
    /// Starts on `home`.
    pub fn new() -> NavState {
        NavState {
            pages: vec![Entry {
                id: "home".into(),
                params: String::new(),
                page: String::new(),
            }],
            layers: Vec::new(),
            previous: String::new(),
            action: NavAction::None,
            memory: Rc::default(),
            key_memory: HashMap::new(),
            available: Some(REACHABLE_ROUTES.iter().map(|s| s.to_string()).collect()),
            available_layers: Some(REACHABLE_LAYERS.iter().map(|s| s.to_string()).collect()),
            focus_gen: 0,
            leaving: None,
            leave_serial: 0,
            leave_ms: 0,
        }
    }

    /// How long a left place stays in `Nav.leaving*`, in ms (0: it does not).
    pub fn set_leave_ms(&mut self, ms: u32) {
        self.leave_ms = ms;
    }

    /// How long an exit plays.
    pub fn leave_ms(&self) -> u32 {
        self.leave_ms
    }

    /// The exit is over: `Nav.leaving*` go empty.
    pub fn clear_leaving(&mut self) {
        self.leaving = None;
    }

    /// Is an exit playing? With a number that changes at every new one.
    pub fn leaving_now(&self) -> Option<u32> {
        self.leaving.as_ref().map(|_| self.leave_serial)
    }

    fn place(&self) -> (String, String, String) {
        let t = self.top();
        (t.id.clone(), t.params.clone(), t.page.clone())
    }

    /// The host asks the theme to take its keys again (a game came back, a launch was given up).
    pub fn retake_focus(&mut self) {
        self.bump_focus();
    }

    /// `Nav.focus-gen` rises: a theme takes its keys again (a layer came or went, a place changed).
    fn bump_focus(&mut self) {
        self.focus_gen = self.focus_gen.wrapping_add(1).max(0);
    }

    /// A change of place: the focus generation counts it, and the place left stays for its exit.
    fn moved(&mut self, old: (String, String, String)) {
        if self.place() == old {
            return;
        }
        self.bump_focus();
        if self.leave_ms > 0 {
            self.leaving = Some(Leaving {
                route: old.0,
                params: old.1,
                page: old.2,
            });
            self.leave_serial = self.leave_serial.wrapping_add(1);
        }
    }

    /// Restrict which layers can be opened. `None` = every layer of the vocabulary.
    #[cfg(any(test, feature = "test-support"))]
    pub fn set_available_layers<I: IntoIterator<Item = String>>(&mut self, layers: Option<I>) {
        self.available_layers = layers.map(|r| r.into_iter().collect());
    }

    /// Restrict which routes can be opened. The default is [`REACHABLE_ROUTES`]; `None` = all.
    #[cfg(any(test, feature = "test-support"))]
    pub fn set_available<I: IntoIterator<Item = String>>(&mut self, routes: Option<I>) {
        self.available = routes.map(|r| r.into_iter().collect());
    }

    /// Is this route in the vocabulary and shown by this app?
    pub fn check_route(&self, route: &str) -> Result<(), NavError> {
        if !ROUTES.contains(&route) {
            return Err(NavError::UnknownRoute(route.to_string()));
        }
        if let Some(a) = &self.available
            && !a.contains(route)
        {
            return Err(NavError::Unavailable(route.to_string()));
        }
        Ok(())
    }

    fn top(&self) -> &Entry {
        self.pages.last().expect("the page stack is never empty")
    }

    /// Open a page on top. Going to the page that is already on top replaces its params (except
    /// a page of the Categories page, below); going to a page that is already in the stack with
    /// the same params pops back to it (no loops).
    pub fn go(&mut self, route: &str, params: &str) -> Result<(), NavError> {
        self.go_page(route, params, "")
    }

    /// `go` to a page of a route (`Nav.open-page`): the page is part of the place, so the same route with another page
    /// replaces the top.
    pub fn go_page(&mut self, route: &str, params: &str, page: &str) -> Result<(), NavError> {
        let old = self.place();
        let r = self.go_inner(route, params, page);
        self.moved(old);
        r
    }

    fn go_inner(&mut self, route: &str, params: &str, page: &str) -> Result<(), NavError> {
        self.check_route(route)?;
        let target = Entry {
            id: route.to_string(),
            params: params.to_string(),
            page: page.to_string(),
        };
        if *self.top() == target {
            return Ok(());
        }
        // D51: the Categories page and its own pages (organizer, rule editor) are one route with
        // params. A page opened from the Categories page goes on top of it, so B returns to it
        // (6.6); the Categories page asked for again from one of them is the one below it.
        let categories_page = route == "categories"
            && self.top().id == route
            && (self.top().params.is_empty() || self.pages.contains(&target));
        if self.top().id == route && !categories_page {
            self.previous = self.top().id.clone();
            *self.pages.last_mut().expect("never empty") = target;
            self.action = NavAction::Replace;
            return Ok(());
        }
        if let Some(i) = self.pages.iter().position(|e| *e == target) {
            self.previous = self.top().id.clone();
            self.pages.truncate(i + 1);
            self.action = NavAction::Pop;
            return Ok(());
        }
        if self.pages.len() >= MAX_DEPTH {
            return Err(NavError::TooDeep);
        }
        self.previous = self.top().id.clone();
        self.pages.push(target);
        self.action = NavAction::Push;
        Ok(())
    }

    /// Reset the stack to one page (a root destination: Home, Library).
    pub fn go_root(&mut self, route: &str, params: &str) -> Result<(), NavError> {
        self.go_root_page(route, params, "")
    }

    /// `go_root` onto a page of the theme's own on the route ("" is the route itself).
    pub fn go_root_page(&mut self, route: &str, params: &str, page: &str) -> Result<(), NavError> {
        self.check_route(route)?;
        let old = self.place();
        self.previous = self.top().id.clone();
        self.pages.clear();
        self.pages.push(Entry {
            id: route.to_string(),
            params: params.to_string(),
            page: page.to_string(),
        });
        self.action = NavAction::Root;
        self.moved(old);
        Ok(())
    }

    /// Pop the top layer if any, else the page.
    pub fn back(&mut self) -> Back {
        if let Some(l) = self.layers.pop() {
            self.action = NavAction::None;
            self.bump_focus();
            return Back::LayerClosed(l.id);
        }
        if self.pages.len() > 1 {
            let old = self.place();
            self.previous = self.top().id.clone();
            self.pages.pop();
            self.action = NavAction::Pop;
            self.moved(old);
            return Back::Popped;
        }
        Back::AtRoot
    }

    /// Open a layer. Re-opening an open layer moves it to the top with the new params. Menus are
    /// exclusive (opening the main menu closes the context menu and so on); `submenu` keeps its
    /// parent menu below it.
    pub fn open_layer(&mut self, layer: &str, params: &str) -> Result<(), NavError> {
        if !LAYERS.contains(&layer) {
            return Err(NavError::UnknownLayer(layer.to_string()));
        }
        if let Some(a) = &self.available_layers
            && !a.contains(layer)
        {
            return Err(NavError::Unavailable(layer.to_string()));
        }
        self.layers.retain(|l| l.id != layer);
        if MENUS.contains(&layer) && layer != "submenu" {
            self.layers.retain(|l| !MENUS.contains(&l.id.as_str()));
        }
        if self.layers.len() >= MAX_LAYERS {
            return Err(NavError::TooDeep);
        }
        self.layers.push(Entry {
            id: layer.to_string(),
            params: params.to_string(),
            page: String::new(),
        });
        self.action = NavAction::None;
        self.bump_focus();
        Ok(())
    }

    /// How many layers are open.
    pub fn layers_len(&self) -> usize {
        self.layers.len()
    }

    /// How many pages are on the stack (1 on a root page).
    pub fn depth(&self) -> usize {
        self.pages.len()
    }

    /// Close the top layer; returns its id.
    pub fn close_layer(&mut self) -> Option<String> {
        let l = self.layers.pop().map(|l| l.id);
        if l.is_some() {
            self.bump_focus();
        }
        l
    }

    /// Close one named layer wherever it is (a dialog answered while a keyboard is above it).
    pub fn close_named(&mut self, layer: &str) -> bool {
        let n = self.layers.len();
        self.layers.retain(|l| l.id != layer);
        let gone = self.layers.len() != n;
        if gone {
            self.bump_focus();
        }
        gone
    }

    /// Close every layer; returns the closed ids, top first, so the owner can clean up for each.
    pub fn close_all_layers(&mut self) -> Vec<String> {
        let mut out: Vec<String> = self.layers.drain(..).map(|l| l.id).collect();
        out.reverse();
        if !out.is_empty() {
            self.bump_focus();
        }
        out
    }

    /// Ids of the open layers, bottom first.
    pub fn layer_ids(&self) -> Vec<String> {
        self.layers.iter().map(|l| l.id.clone()).collect()
    }

    /// Id of the top layer.
    pub fn top_layer(&self) -> Option<&str> {
        self.layers.last().map(|l| l.id.as_str())
    }

    /// Is this layer open anywhere in the stack?
    pub fn has_layer(&self, layer: &str) -> bool {
        self.layers.iter().any(|l| l.id == layer)
    }

    /// Current page id.
    pub fn route(&self) -> &str {
        &self.top().id
    }

    /// The theme's own page on the route ("" is the route itself).
    pub fn page(&self) -> &str {
        &self.top().page
    }

    /// Current page params.
    pub fn params(&self) -> &str {
        &self.top().params
    }

    /// Remember a selection index for a screen id.
    pub fn remember(&mut self, screen: &str, index: i32) {
        if index >= 0 {
            self.memory.borrow_mut().insert(screen.to_string(), index);
        }
    }

    /// Remember the game at `index` for a screen and the view it shows (the all tab, a
    /// collection, the hidden list). The key is what recall follows when the list changes.
    pub fn remember_key(&mut self, screen: &str, view: &str, key: &str, index: i32) {
        if index >= 0 {
            self.key_memory.insert(
                (screen.to_string(), view.to_string()),
                (key.to_string(), index),
            );
        }
    }

    /// Where the remembered place of `(screen, view)` is in `keys` (the list as it is now): the
    /// remembered game if it is still there, else the remembered index clamped to the list, 0
    /// for an empty list or nothing remembered. The index memory the theme's pure `Nav.recall`
    /// reads is updated to the answer, so both agree.
    #[cfg(any(test, feature = "test-support"))]
    pub fn resolve(&mut self, screen: &str, view: &str, keys: &[&str]) -> i32 {
        self.resolve_by(screen, view, keys.len(), &|key| {
            keys.iter().position(|k| *k == key)
        })
    }

    /// `NavState::resolve` over a list of `len` games where `pos` finds a key (the view
    /// list's positions: nothing is searched).
    pub fn resolve_by(
        &mut self,
        screen: &str,
        view: &str,
        len: usize,
        pos: &dyn Fn(&str) -> Option<usize>,
    ) -> i32 {
        let Some((key, index)) = self
            .key_memory
            .get(&(screen.to_string(), view.to_string()))
            .cloned()
        else {
            return (self.recall(screen).max(0) as usize).min(len.saturating_sub(1)) as i32;
        };
        let at = pos(&key).map_or_else(
            || (index.max(0) as usize).min(len.saturating_sub(1)) as i32,
            |p| p as i32,
        );
        self.memory.borrow_mut().insert(screen.to_string(), at);
        if let Some(e) = self
            .key_memory
            .get_mut(&(screen.to_string(), view.to_string()))
        {
            e.1 = at;
        }
        at
    }

    /// The remembered index, 0 when none (so a theme can use it directly).
    pub fn recall(&self, screen: &str) -> i32 {
        self.memory.borrow().get(screen).copied().unwrap_or(0)
    }

    /// Was something remembered for this screen?
    pub fn has_memory(&self, screen: &str) -> bool {
        self.memory.borrow().contains_key(screen)
    }

    /// The game remembered for `(screen, view)` and its index (tests).
    #[cfg(any(test, feature = "test-support"))]
    pub fn remembered(&self, screen: &str, view: &str) -> Option<(String, i32)> {
        self.key_memory
            .get(&(screen.to_string(), view.to_string()))
            .cloned()
    }

    /// The shared memory table, so the pure `Nav.recall` callback can answer without the host.
    pub fn memory_handle(&self) -> Rc<RefCell<HashMap<String, i32>>> {
        self.memory.clone()
    }

    /// The values of the `Nav` properties.
    pub fn view(&self) -> NavView {
        let top = self.top();
        let layer = self.layers.last();
        NavView {
            route: top.id.clone(),
            params: top.params.clone(),
            previous_route: self.previous.clone(),
            action: self.action.as_str(),
            stack_depth: self.pages.len() as i32,
            can_back: !self.layers.is_empty() || self.pages.len() > 1,
            layer: layer.map(|l| l.id.clone()).unwrap_or_else(|| "none".into()),
            layer_params: layer.map(|l| l.params.clone()).unwrap_or_default(),
            page: top.page.clone(),
            focus_gen: self.focus_gen,
            leaving: self.leaving.clone().unwrap_or_default(),
        }
    }
}

#[cfg(test)]
#[path = "nav_tests.rs"]
mod tests;
